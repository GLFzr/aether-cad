//! Ten-node quadratic tetrahedral elements (a "C3D10" element) on top of a linear [`TetMesh`].
//!
//! Why both element types exist in this crate, stated honestly:
//!
//! * the 4-node constant-strain tet is the simplest correct linear element, but it is **stiff in
//!   bending**. The WP-I9 report measures that with the cantilever benchmark: on practical meshes
//!   the tip deflection is 5–20 % below the Euler–Bernoulli value and converges only slowly, which
//!   is a property of the element, not of the mesh generator;
//! * the 10-node quadratic tet has a linearly varying strain field, so it represents bending far
//!   better at the same element size. The cantilever acceptance criterion is therefore evaluated
//!   with this element (the mesh is still a tetrahedral mesh, and every mesh-quality metric is
//!   measured on the same linear tetrahedra).
//!
//! Geometry is **straight-sided**: the six mid-edge nodes of each element are placed at the edge
//! midpoints, so the isoparametric mapping is exactly the linear-tet mapping and the element
//! Jacobian is constant. The stiffness integral is evaluated with the standard four-point
//! tetrahedral Gauss rule; stresses are reported at the element centroid.

use crate::error::{FeaError, FeaResult};
use crate::fem::assembly::{block_position, BlockSparseMatrix};
use crate::fem::element::{elasticity_matrix, element_stress, gradients_and_volume, von_mises_mpa};
use crate::fem::solve::{pcg, PcgSettings};
use crate::fem::{BoundaryConditions, FeaSolution, LinearElasticMaterial, Load};
use crate::tet_mesh::TetMesh;
use std::collections::HashMap;

/// Nodes per quadratic tetrahedron (4 corners + 6 mid-edge nodes).
pub const QUADRATIC_TET_NODES: usize = 10;
/// Displacement degrees of freedom per quadratic tetrahedron.
pub const QUADRATIC_TET_DOF: usize = 30;

/// Quadratic mid-edge node index order: `(0,1), (0,2), (0,3), (1,2), (1,3), (2,3)`.
const MID_EDGES: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];

/// Four-point Gauss rule barycentric coordinates on the reference tetrahedron
/// (`a = 0.5854101966249685`, `b = 0.1381966011250105`, and its three permutations).
fn quadrature_points() -> [[f64; 4]; 4] {
    let b = 0.138_196_601_125_010_5;
    let a = 1.0 - 3.0 * b;
    [[a, b, b, b], [b, a, b, b], [b, b, a, b], [b, b, b, a]]
}

/// A ten-node quadratic tetrahedral mesh with straight-sided geometry.
#[derive(Debug, Clone)]
pub struct QuadraticTetMesh {
    /// Node positions: the linear mesh's corner nodes first, then one node per mesh edge.
    nodes: Vec<[f64; 3]>,
    /// Number of corner nodes (positions `[0, corner_count)`).
    corner_count: usize,
    /// Connectivity: four corner node ids followed by six mid-edge node ids.
    elements: Vec<[u32; QUADRATIC_TET_NODES]>,
    /// Boundary triangles of the underlying linear mesh (corner node ids).
    boundary_faces: Vec<[u32; 3]>,
    /// Mid-edge node id for each canonical edge `(min, max)`.
    mid_of_edge: HashMap<(u32, u32), u32>,
}

impl QuadraticTetMesh {
    /// Enriches a linear tetrahedral mesh with one mid-edge node per edge.
    pub fn from_linear(mesh: &TetMesh) -> FeaResult<Self> {
        if mesh.tet_count() == 0 || mesh.node_count() == 0 {
            return Err(FeaError::InvalidInput(
                "cannot build a quadratic mesh from an empty tet mesh".into(),
            ));
        }
        let corner_count = mesh.node_count();
        let mut nodes: Vec<[f64; 3]> = mesh.nodes().to_vec();
        let mut mid_of_edge: HashMap<(u32, u32), u32> = HashMap::with_capacity(mesh.tet_count() * 2);
        let mut elements: Vec<[u32; QUADRATIC_TET_NODES]> = Vec::with_capacity(mesh.tet_count());
        for t in mesh.tets() {
            let mut edge_nodes = [0u32; 6];
            for (slot, (a, b)) in MID_EDGES.iter().enumerate() {
                let i = t[*a];
                let j = t[*b];
                let key = if i < j { (i, j) } else { (j, i) };
                let id = match mid_of_edge.get(&key) {
                    Some(id) => *id,
                    None => {
                        let p0 = nodes[key.0 as usize];
                        let p1 = nodes[key.1 as usize];
                        let id = nodes.len() as u32;
                        nodes.push([(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5, (p0[2] + p1[2]) * 0.5]);
                        mid_of_edge.insert(key, id);
                        id
                    }
                };
                edge_nodes[slot] = id;
            }
            elements.push([
                t[0],
                t[1],
                t[2],
                t[3],
                edge_nodes[0],
                edge_nodes[1],
                edge_nodes[2],
                edge_nodes[3],
                edge_nodes[4],
                edge_nodes[5],
            ]);
        }
        let boundary_faces = mesh.boundary_faces();
        Ok(Self {
            nodes,
            corner_count,
            elements,
            boundary_faces,
            mid_of_edge,
        })
    }

    /// All node positions (corner nodes first, then mid-edge nodes), in mm.
    pub fn nodes(&self) -> &[[f64; 3]] {
        &self.nodes
    }

    /// Number of corner nodes of the underlying linear mesh.
    pub fn corner_count(&self) -> usize {
        self.corner_count
    }

    /// Total node count (corners + mid-edge nodes).
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Number of quadratic tetrahedra.
    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    /// Total displacement degrees of freedom.
    pub fn dof_count(&self) -> usize {
        3 * self.nodes.len()
    }

    /// Element connectivity (4 corner + 6 mid-edge node ids).
    pub fn elements(&self) -> &[[u32; QUADRATIC_TET_NODES]] {
        &self.elements
    }

    /// Boundary triangles of the underlying linear mesh (corner node ids).
    pub fn boundary_faces(&self) -> &[[u32; 3]] {
        &self.boundary_faces
    }

    /// Mid-edge node id of corner-node pair `(a, b)`, if that edge exists in the mesh.
    pub fn mid_node(&self, a: u32, b: u32) -> Option<u32> {
        let key = if a < b { (a, b) } else { (b, a) };
        self.mid_of_edge.get(&key).copied()
    }
}

/// Quadratic shape-function gradients `∇N_i` at barycentric coordinates `l`, given the four linear
/// shape-function gradients (constant over a straight-sided element).
fn quadratic_gradients(l: [f64; 4], linear_gradients: &[[f64; 3]; 4]) -> [[f64; 3]; QUADRATIC_TET_NODES] {
    // dN_i/dL_j for the ten shape functions.
    let mut dl = [[0.0f64; 4]; QUADRATIC_TET_NODES];
    for corner in 0..4 {
        // N_i = L_i (2 L_i - 1) => dN_i/dL_i = 4 L_i - 1.
        dl[corner][corner] = 4.0 * l[corner] - 1.0;
    }
    for (slot, (i, j)) in MID_EDGES.iter().enumerate() {
        // N = 4 L_i L_j => dN/dL_i = 4 L_j, dN/dL_j = 4 L_i.
        dl[4 + slot][*i] = 4.0 * l[*j];
        dl[4 + slot][*j] = 4.0 * l[*i];
    }
    let mut gradients = [[0.0f64; 3]; QUADRATIC_TET_NODES];
    for node in 0..QUADRATIC_TET_NODES {
        for component in 0..3 {
            let mut sum = 0.0;
            for basis in 0..4 {
                sum += dl[node][basis] * linear_gradients[basis][component];
            }
            gradients[node][component] = sum;
        }
    }
    gradients
}

/// Strain-displacement matrix `B` (6 × 30) for the given ten-node gradients.
fn strain_displacement(gradients: &[[f64; 3]; QUADRATIC_TET_NODES]) -> [[f64; QUADRATIC_TET_DOF]; 6] {
    let mut b = [[0.0f64; QUADRATIC_TET_DOF]; 6];
    for (node, g) in gradients.iter().enumerate() {
        let c = 3 * node;
        b[0][c] = g[0];
        b[1][c + 1] = g[1];
        b[2][c + 2] = g[2];
        b[3][c] = g[1];
        b[3][c + 1] = g[0];
        b[4][c + 1] = g[2];
        b[4][c + 2] = g[1];
        b[5][c] = g[2];
        b[5][c + 2] = g[0];
    }
    b
}

/// Element stiffness `K = Σ_q (V/4) Bᵀ D B` with the four-point rule.
fn element_stiffness(
    linear_gradients: &[[f64; 3]; 4],
    volume: f64,
    d: &[[f64; 6]; 6],
) -> [[f64; QUADRATIC_TET_DOF]; QUADRATIC_TET_DOF] {
    let mut k = [[0.0f64; QUADRATIC_TET_DOF]; QUADRATIC_TET_DOF];
    let weight = volume / 4.0;
    for l in quadrature_points() {
        let gradients = quadratic_gradients(l, linear_gradients);
        let b = strain_displacement(&gradients);
        let mut db = [[0.0f64; QUADRATIC_TET_DOF]; 6];
        for row in 0..6 {
            for col in 0..6 {
                let coefficient = d[row][col];
                if coefficient == 0.0 {
                    continue;
                }
                for dof in 0..QUADRATIC_TET_DOF {
                    db[row][dof] += coefficient * b[col][dof];
                }
            }
        }
        for i in 0..QUADRATIC_TET_DOF {
            for j in 0..QUADRATIC_TET_DOF {
                let mut sum = 0.0;
                for row in 0..6 {
                    sum += b[row][i] * db[row][j];
                }
                k[i][j] += weight * sum;
            }
        }
    }
    k
}

/// Assembles the global stiffness matrix of the quadratic mesh as the same 3×3-block CSR layout the
/// linear solver uses.
fn assemble(
    stiffness_of_element: &[[[f64; QUADRATIC_TET_DOF]; QUADRATIC_TET_DOF]],
    elements: &[[u32; QUADRATIC_TET_NODES]],
    node_count: usize,
) -> FeaResult<BlockSparseMatrix> {
    let mut neighbors: Vec<Vec<u32>> = vec![Vec::new(); node_count];
    for element in elements {
        for a in 0..QUADRATIC_TET_NODES {
            for b in 0..QUADRATIC_TET_NODES {
                neighbors[element[a] as usize].push(element[b]);
            }
        }
    }
    for list in neighbors.iter_mut() {
        list.sort_unstable();
        list.dedup();
    }
    let mut row_ptr = vec![0u32; node_count + 1];
    for i in 0..node_count {
        row_ptr[i + 1] = row_ptr[i] + neighbors[i].len() as u32;
        if neighbors[i].binary_search(&(i as u32)).is_err() {
            // Every node must have its own diagonal block; the element list always contains each
            // node together with itself, so this branch is a structural invariant check.
            return Err(FeaError::DegenerateMesh(format!(
                "quadratic tet mesh node {i} never appears in an element"
            )));
        }
    }
    let mut blocks = vec![[[0.0f64; 3]; 3]; row_ptr[node_count] as usize];
    for (element_index, element) in elements.iter().enumerate() {
        let k = &stiffness_of_element[element_index];
        for a in 0..QUADRATIC_TET_NODES {
            let row = element[a] as usize;
            for b in 0..QUADRATIC_TET_NODES {
                let col = element[b];
                let index = block_position(&neighbors, &row_ptr, row, col as usize).ok_or_else(|| {
                    FeaError::DegenerateMesh(format!(
                        "quadratic element {element_index} node pair ({row}, {col}) has no adjacency block"
                    ))
                })?;
                let block = &mut blocks[index];
                for r in 0..3 {
                    for c in 0..3 {
                        block[r][c] += k[3 * a + r][3 * b + c];
                    }
                }
            }
        }
    }
    Ok(BlockSparseMatrix::from_parts(node_count, neighbors, blocks))
}

/// Solves one linear-static problem with ten-node quadratic tetrahedra.
///
/// Loads and Dirichlet constraints are interpreted exactly as in
/// [`crate::fem::solve_linear_static`]: planes select nodes (corner **and** mid-edge nodes lying on
/// them), nodal forces are applied directly, and a surface traction is integrated consistently over
/// the quadratic boundary faces (for a uniform traction, the three corner nodes of each face get no
/// load and each of its three mid-edge nodes gets `t·A/3`, so the resultant is exactly `t·A`).
pub fn solve_linear_static_quadratic(
    mesh: &QuadraticTetMesh,
    material: &LinearElasticMaterial,
    bc: &BoundaryConditions,
) -> FeaResult<FeaSolution> {
    let material = LinearElasticMaterial::new(material.young_modulus_mpa, material.poisson_ratio)?;
    let node_count = mesh.node_count();
    let ndof = 3 * node_count;
    if node_count == 0 || mesh.element_count() == 0 {
        return Err(FeaError::InvalidInput("the quadratic tetrahedral mesh is empty".into()));
    }
    let d = elasticity_matrix(material.young_modulus_mpa, material.poisson_ratio);

    // Per-element linear geometry (constant Jacobian: straight-sided quadratic element).
    let mut linear_gradients: Vec<([[f64; 3]; 4], f64)> = Vec::with_capacity(mesh.element_count());
    let mut square_stiffness: Vec<[[f64; QUADRATIC_TET_DOF]; QUADRATIC_TET_DOF]> =
        Vec::with_capacity(mesh.element_count());
    for (index, element) in mesh.elements().iter().enumerate() {
        let p = [
            mesh.nodes()[element[0] as usize],
            mesh.nodes()[element[1] as usize],
            mesh.nodes()[element[2] as usize],
            mesh.nodes()[element[3] as usize],
        ];
        let Some((gradients, volume)) = gradients_and_volume(p) else {
            return Err(FeaError::DegenerateMesh(format!(
                "quadratic element {index} has a non-positive Jacobian"
            )));
        };
        square_stiffness.push(element_stiffness(&gradients, volume, &d));
        linear_gradients.push((gradients, volume));
    }
    let stiffness = assemble(&square_stiffness, mesh.elements(), node_count)?;
    let matrix_scalar_nonzeros = stiffness.scalar_nonzeros();

    // --- Dirichlet constraints -------------------------------------------------------------
    let mut fixed = vec![false; ndof];
    for (node, position) in mesh.nodes().iter().enumerate() {
        if bc.fixed.iter().any(|plane| plane.contains(*position)) {
            fixed[3 * node] = true;
            fixed[3 * node + 1] = true;
            fixed[3 * node + 2] = true;
        }
    }
    let fixed_dof_count = fixed.iter().filter(|f| **f).count();
    if fixed_dof_count == 0 {
        return Err(FeaError::SingularSystem(
            "no Dirichlet constraint selected any node; a free-free body has unconstrained rigid-body \
             modes, so the displacement field is not unique"
                .into(),
        ));
    }
    if fixed_dof_count < 6 {
        return Err(FeaError::SingularSystem(format!(
            "only {fixed_dof_count} displacement components are constrained; at least 6 are needed to \
             remove the three translations and three rotations of a rigid body"
        )));
    }

    // --- Loads ------------------------------------------------------------------------------
    let mut rhs = vec![0.0f64; ndof];
    let mut applied_load_n = [0.0f64; 3];
    let mut boundary_traction_area_mm2 = 0.0f64;
    for load in &bc.loads {
        match load {
            Load::NodalForce { node, force_n } => {
                if *node as usize >= node_count {
                    return Err(FeaError::InvalidInput(format!(
                        "nodal force references node {node} but the quadratic mesh has {node_count} nodes"
                    )));
                }
                if !force_n.iter().all(|v| v.is_finite()) {
                    return Err(FeaError::InvalidInput(format!(
                        "nodal force on node {node} is not finite: {force_n:?}"
                    )));
                }
                let base = 3 * *node as usize;
                rhs[base] += force_n[0];
                rhs[base + 1] += force_n[1];
                rhs[base + 2] += force_n[2];
                for k in 0..3 {
                    applied_load_n[k] += force_n[k];
                }
            }
            Load::SurfaceTraction { plane, traction_mpa } => {
                if !traction_mpa.iter().all(|v| v.is_finite()) {
                    return Err(FeaError::InvalidInput(format!(
                        "surface traction on the {plane:?} plane is not finite: {traction_mpa:?}"
                    )));
                }
                let mut selected_area = 0.0f64;
                for face in mesh.boundary_faces() {
                    let p = [
                        mesh.nodes()[face[0] as usize],
                        mesh.nodes()[face[1] as usize],
                        mesh.nodes()[face[2] as usize],
                    ];
                    if !(plane.contains(p[0]) && plane.contains(p[1]) && plane.contains(p[2])) {
                        continue;
                    }
                    let area = 0.5
                        * crate::tri_mesh::length(crate::tri_mesh::cross(
                            crate::tri_mesh::sub(p[1], p[0]),
                            crate::tri_mesh::sub(p[2], p[0]),
                        ));
                    if !area.is_finite() || area <= 0.0 {
                        continue;
                    }
                    selected_area += area;
                    // Consistent quadratic-triangle load for a uniform traction: corners get 0,
                    // each mid-edge node gets t*A/3 (sum over the three mids = t*A).
                    let nodal = [
                        traction_mpa[0] * area / 3.0,
                        traction_mpa[1] * area / 3.0,
                        traction_mpa[2] * area / 3.0,
                    ];
                    for (a, b) in [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])] {
                        let mid = mesh.mid_node(a, b).ok_or_else(|| {
                            FeaError::DegenerateMesh(format!(
                                "boundary face sister-edge ({a}, {b}) has no mid-edge node"
                            ))
                        })?;
                        let base = 3 * mid as usize;
                        rhs[base] += nodal[0];
                        rhs[base + 1] += nodal[1];
                        rhs[base + 2] += nodal[2];
                        for k in 0..3 {
                            applied_load_n[k] += nodal[k];
                        }
                    }
                }
                if selected_area <= 0.0 {
                    return Err(FeaError::InvalidInput(format!(
                        "surface traction on the {} plane at {} mm matched no boundary face of the \
                         quadratic mesh; a load that applies nothing is refused",
                        plane.axis, plane.offset_mm
                    )));
                }
                boundary_traction_area_mm2 += selected_area;
            }
        }
    }

    // --- Solve ------------------------------------------------------------------------------
    let outcome = pcg(&stiffness, &rhs, &fixed, &PcgSettings::default())?;
    let displacement = outcome.displacement;
    let mut stiffness_times_displacement = vec![0.0f64; ndof];
    stiffness.matvec(&displacement, &mut stiffness_times_displacement);
    let mut strain_energy_nmm = 0.0f64;
    for i in 0..ndof {
        strain_energy_nmm += 0.5 * displacement[i] * stiffness_times_displacement[i];
    }
    let mut reactions = vec![[0.0f64; 3]; node_count];
    let mut reaction_n = [0.0f64; 3];
    let mut max_free_equilibrium_residual_n = 0.0f64;
    for (node, reaction) in reactions.iter_mut().enumerate() {
        for (k, component) in reaction.iter_mut().enumerate() {
            let dof = 3 * node + k;
            let residual = stiffness_times_displacement[dof] - rhs[dof];
            *component = residual;
            if fixed[dof] {
                reaction_n[k] += residual;
            } else {
                max_free_equilibrium_residual_n = max_free_equilibrium_residual_n.max(residual.abs());
            }
        }
    }

    // --- Recover stresses at the element centroid -------------------------------------------
    let centroid = [0.25f64; 4];
    let mut strains = Vec::with_capacity(mesh.element_count());
    let mut stresses = Vec::with_capacity(mesh.element_count());
    let mut element_von_mises_mpa = Vec::with_capacity(mesh.element_count());
    let mut max_von_mises_mpa: f64 = 0.0;
    for (index, element) in mesh.elements().iter().enumerate() {
        let gradients = quadratic_gradients(centroid, &linear_gradients[index].0);
        let b = strain_displacement(&gradients);
        let mut u_local = [0.0f64; QUADRATIC_TET_DOF];
        for (local, &global) in element.iter().enumerate() {
            let base = 3 * global as usize;
            u_local[3 * local] = displacement[base];
            u_local[3 * local + 1] = displacement[base + 1];
            u_local[3 * local + 2] = displacement[base + 2];
        }
        let mut strain = [0.0f64; 6];
        for row in 0..6 {
            for col in 0..QUADRATIC_TET_DOF {
                strain[row] += b[row][col] * u_local[col];
            }
        }
        let stress = element_stress(&d, &strain);
        let vm = von_mises_mpa(&stress);
        max_von_mises_mpa = max_von_mises_mpa.max(vm);
        strains.push(strain);
        stresses.push(stress);
        element_von_mises_mpa.push(vm);
    }
    let displacements: Vec<[f64; 3]> = (0..node_count)
        .map(|node| {
            [
                displacement[3 * node],
                displacement[3 * node + 1],
                displacement[3 * node + 2],
            ]
        })
        .collect();
    Ok(FeaSolution {
        displacements,
        reactions,
        element_strain: strains,
        element_stress: stresses,
        element_von_mises_mpa,
        max_von_mises_mpa,
        strain_energy_nmm,
        iterations: outcome.iterations,
        relative_residual: outcome.relative_residual,
        fixed_dof_count,
        free_dof_count: ndof - fixed_dof_count,
        applied_load_n,
        reaction_n,
        max_free_equilibrium_residual_n,
        boundary_traction_area_mm2,
        matrix_scalar_nonzeros,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesher::{mesh_prismatic, MeshOptions};
    use crate::tri_mesh::TriMesh;

    fn box_surface(dx: f64, dy: f64, dz: f64) -> TriMesh {
        let corners = [
            [0.0, 0.0, 0.0],
            [dx, 0.0, 0.0],
            [dx, dy, 0.0],
            [0.0, dy, 0.0],
            [0.0, 0.0, dz],
            [dx, 0.0, dz],
            [dx, dy, dz],
            [0.0, dy, dz],
        ];
        let quads: [[u32; 4]; 6] = [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ];
        let mut triangles = Vec::new();
        for q in quads {
            triangles.push([q[0], q[1], q[2]]);
            triangles.push([q[0], q[2], q[3]]);
        }
        TriMesh::from_raw(corners.to_vec(), triangles).unwrap()
    }

    #[test]
    fn enrichment_places_mid_nodes_on_edge_midpoints_and_keeps_geometry() {
        let surface = box_surface(10.0, 10.0, 10.0);
        let (linear, _) = mesh_prismatic(&surface, &MeshOptions::new(0, 2)).unwrap();
        let quadratic = QuadraticTetMesh::from_linear(&linear).unwrap();
        assert_eq!(quadratic.corner_count(), linear.node_count());
        assert!(quadratic.node_count() > linear.node_count());
        for (a, b) in [(0u32, 1u32), (2, 3)] {
            if let Some(mid) = quadratic.mid_node(a, b) {
                let pa = linear.nodes()[a as usize];
                let pb = linear.nodes()[b as usize];
                let pm = quadratic.nodes()[mid as usize];
                for k in 0..3 {
                    assert!(((pa[k] + pb[k]) * 0.5 - pm[k]).abs() < 1.0e-15);
                }
            }
        }
    }

    #[test]
    fn quadratic_patch_test_reproduces_a_constant_strain_field() {
        let surface = box_surface(20.0, 10.0, 10.0);
        let (linear, _) = mesh_prismatic(&surface, &MeshOptions::new(1, 6)).unwrap();
        let mesh = QuadraticTetMesh::from_linear(&linear).unwrap();
        let d = elasticity_matrix(70_000.0, 0.33);
        let mut square: Vec<[[f64; QUADRATIC_TET_DOF]; QUADRATIC_TET_DOF]> = Vec::new();
        for element in mesh.elements() {
            let p = [
                mesh.nodes()[element[0] as usize],
                mesh.nodes()[element[1] as usize],
                mesh.nodes()[element[2] as usize],
                mesh.nodes()[element[3] as usize],
            ];
            let (gradients, volume) = gradients_and_volume(p).unwrap();
            square.push(element_stiffness(&gradients, volume, &d));
        }
        let stiffness = assemble(&square, mesh.elements(), mesh.node_count()).unwrap();
        let affine = [[1.0e-4, 2.0e-5, 0.0], [0.0, -0.4e-4, 3.0e-5], [0.0, 0.0, 0.15e-4]];
        let mut u = vec![0.0f64; 3 * mesh.node_count()];
        for (i, p) in mesh.nodes().iter().enumerate() {
            for r in 0..3 {
                u[3 * i + r] = affine[r][0] * p[0] + affine[r][1] * p[1] + affine[r][2] * p[2];
            }
        }
        let mut f = vec![0.0f64; u.len()];
        stiffness.matvec(&u, &mut f);
        let boundary = linear.boundary_node_mask();
        let scale = 70_000.0 * 1.0e-4 * 20.0 * 10.0 * 10.0;
        let mut worst = 0.0f64;
        for (i, on_boundary) in boundary.iter().enumerate() {
            if *on_boundary {
                continue;
            }
            for r in 0..3 {
                worst = worst.max(f[3 * i + r].abs());
            }
        }
        assert!(
            worst / scale < 1.0e-9,
            "quadratic patch-test residual {worst:.3e} (scale {scale:.3e})"
        );
    }

    #[test]
    fn quadratic_axial_bar_matches_hooke() {
        let surface = box_surface(100.0, 10.0, 10.0);
        let (linear, report) = mesh_prismatic(&surface, &MeshOptions::new(1, 8)).unwrap();
        let mesh = QuadraticTetMesh::from_linear(&linear).unwrap();
        let material = LinearElasticMaterial::new(210_000.0, 0.3).unwrap();
        let bc = BoundaryConditions::new()
            .with_fixed_plane(crate::fem::Plane::new(crate::axis::Axis::X, report.axial_min_mm, 1.0e-6).unwrap())
            .with_surface_traction(
                crate::fem::Plane::new(crate::axis::Axis::X, report.axial_max_mm, 1.0e-6).unwrap(),
                [10.0, 0.0, 0.0],
            );
        let solution = solve_linear_static_quadratic(&mesh, &material, &bc).unwrap();
        let mut sum = 0.0;
        let mut count = 0;
        for (i, p) in mesh.nodes().iter().enumerate() {
            if (p[0] - report.axial_max_mm).abs() < 1.0e-6 {
                sum += solution.displacements[i][0];
                count += 1;
            }
        }
        let mean = sum / count as f64;
        let expected = 1000.0 * 100.0 / (210_000.0 * 100.0);
        assert!(
            (mean - expected).abs() / expected < 0.01,
            "{mean:.6e} vs {expected:.6e}"
        );
        assert!((solution.applied_load_n[0] - 1000.0).abs() / 1000.0 < 1.0e-9);
    }
}
