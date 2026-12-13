//! Sparse block assembly of the global finite-element matrices.
//!
//! The matrix is stored as a **block CSR** over mesh nodes: row `i` holds one dense block for every
//! node `j` that shares a tetrahedron with `i` (and for `j = i`). The block layout is generic:
//!
//! * [`BlockDof::Vector3`] stores one `3×3` block per node pair — the natural layout for a
//!   3-DOF-per-node displacement field. It keeps each nonzero exactly once, gives the Jacobi
//!   preconditioner for free and makes the matrix-vector product a tight triple loop with no
//!   indirection inside the inner block. **This is the path the linear-elastic solver has always
//!   used, and its arithmetic is unchanged** (the `wp24_1_csr_invariance` test pins every output
//!   bit to the pre-generalization baseline);
//! * [`BlockDof::Scalar`] stores one `1×1` block per node pair — a scalar field such as nodal
//!   temperature. Conduction (`K = Σ_e k·V_e·∇Nᵀ∇N`) and consistent capacity
//!   (`C = Σ_e ρc·V_e·∫N_aN_b`) are assembled on the *same* node adjacency, so a transient system
//!   `C/Δt + K` can be formed by adding two matrices whose sparsity patterns are identical, and the
//!   same preconditioned conjugate-gradient solver is reused for both block sizes.

use crate::error::{FeaError, FeaResult};
use crate::fem::element::{elasticity_matrix, element_stiffness, gradients_and_volume};
use crate::tet_mesh::TetMesh;
use crate::tri_mesh::dot;

/// Number of degrees of freedom carried by one CSR block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockDof {
    /// One scalar degree of freedom per node (heat conduction, capacity).
    Scalar,
    /// Three displacement degrees of freedom per node (linear elasticity).
    Vector3,
}

impl BlockDof {
    /// Side length of the dense block (`1` or `3`).
    pub(crate) fn size(self) -> usize {
        match self {
            BlockDof::Scalar => 1,
            BlockDof::Vector3 => 3,
        }
    }
}

/// Global block-sparse matrix and the node adjacency it is built on.
pub(crate) struct BlockSparseMatrix {
    block_dof: BlockDof,
    node_count: usize,
    neighbors: Vec<Vec<u32>>,
    row_ptr: Vec<u32>,
    /// Dense blocks, row-major inside each block, in CSR order.
    blocks: Vec<f64>,
    /// Main diagonal, `block_dof.size()` entries per node.
    diagonal: Vec<f64>,
    /// Number of dense blocks (= scalar nonzeros / `block_dof.size()`).
    nonzeros: usize,
}

impl BlockSparseMatrix {
    /// Assembles `K = Σ_e V_e B_eᵀ D B_e` for the given material matrix `d` (3×3 blocks).
    pub fn build(mesh: &TetMesh, d: &[[f64; 6]; 6]) -> FeaResult<Self> {
        let node_count = mesh.node_count();
        let neighbors = node_adjacency(mesh);
        let row_ptr = row_offsets(&neighbors);
        let nonzeros = row_ptr[node_count] as usize;
        let mut blocks = vec![0.0f64; nonzeros * 9];
        for (element_index, t) in mesh.tets().iter().enumerate() {
            let nodes = mesh.nodes();
            let p = [
                nodes[t[0] as usize],
                nodes[t[1] as usize],
                nodes[t[2] as usize],
                nodes[t[3] as usize],
            ];
            let Some((grads, volume)) = gradients_and_volume(p) else {
                return Err(FeaError::DegenerateMesh(format!(
                    "element {element_index} has a non-positive Jacobian during stiffness assembly"
                )));
            };
            let k = element_stiffness(&grads, volume, d);
            for local_a in 0..4 {
                let global_a = t[local_a] as usize;
                for local_b in 0..4 {
                    let global_b = t[local_b] as usize;
                    let block_index = block_position(&neighbors, &row_ptr, global_a, global_b).ok_or_else(|| {
                        FeaError::DegenerateMesh(format!(
                            "node-pair ({global_a}, {global_b}) of element {element_index} has no \
                             adjacency block; the tetrahedral mesh is not conforming"
                        ))
                    })?;
                    let base = block_index * 9;
                    for r in 0..3 {
                        for c in 0..3 {
                            blocks[base + r * 3 + c] += k[3 * local_a + r][3 * local_b + c];
                        }
                    }
                }
            }
        }
        Ok(Self::from_flat(node_count, BlockDof::Vector3, neighbors, blocks))
    }

    /// Builds the matrix from a completed node-adjacency list and 3×3 block values.
    ///
    /// `neighbors[i]` must be sorted and contain `i` itself with one block per neighbour; this is
    /// the layout both the linear-tet and the quadratic-tet assembly produce.
    pub(crate) fn from_parts(node_count: usize, neighbors: Vec<Vec<u32>>, blocks: Vec<[[f64; 3]; 3]>) -> Self {
        let mut flat = Vec::with_capacity(blocks.len() * 9);
        for block in &blocks {
            for row in block {
                flat.extend_from_slice(row);
            }
        }
        Self::from_flat(node_count, BlockDof::Vector3, neighbors, flat)
    }

    /// Assembles the scalar conduction matrix `K_ab = Σ_e k·V_e·(∇N_a · ∇N_b)` (1×1 blocks).
    ///
    /// `conductivity` is in `W/(mm·K)` when the geometry is in mm, so `K·T` is a heat rate in W.
    pub(crate) fn build_scalar_conduction(mesh: &TetMesh, conductivity: f64) -> FeaResult<Self> {
        Self::assemble_scalar(mesh, |grads, volume, a, b| {
            conductivity * volume * dot(grads[a], grads[b])
        })
    }

    /// Assembles the scalar **consistent** capacity matrix `C_ab = Σ_e ρc·V_e·∫ N_a N_b` (1×1
    /// blocks), with the exact linear-tet barycentric integrals `∫N_aN_b = V/20·(1+δ_ab)`.
    ///
    /// `rho_c` is the volumetric heat capacity in `J/(mm³·K)`. The consistent matrix is symmetric
    /// positive definite and has the same sparsity as the conduction matrix, which is what makes
    /// the implicit system `C/Δt + K` a single block-CSR add.
    pub(crate) fn build_scalar_capacity(mesh: &TetMesh, rho_c: f64) -> FeaResult<Self> {
        Self::assemble_scalar(mesh, |_grads, volume, a, b| {
            let barycentric = if a == b { 0.1 } else { 0.05 };
            rho_c * volume * barycentric
        })
    }

    /// Shared scalar assembly: `A_ab = Σ_e value(∇N, V_e, a, b)`.
    fn assemble_scalar<F>(mesh: &TetMesh, mut value: F) -> FeaResult<Self>
    where
        F: FnMut(&[[f64; 3]; 4], f64, usize, usize) -> f64,
    {
        let node_count = mesh.node_count();
        let neighbors = node_adjacency(mesh);
        let row_ptr = row_offsets(&neighbors);
        let nonzeros = row_ptr[node_count] as usize;
        let mut blocks = vec![0.0f64; nonzeros];
        for (element_index, t) in mesh.tets().iter().enumerate() {
            let nodes = mesh.nodes();
            let p = [
                nodes[t[0] as usize],
                nodes[t[1] as usize],
                nodes[t[2] as usize],
                nodes[t[3] as usize],
            ];
            let Some((grads, volume)) = gradients_and_volume(p) else {
                return Err(FeaError::DegenerateMesh(format!(
                    "element {element_index} has a non-positive Jacobian during scalar assembly"
                )));
            };
            for (local_a, &global_a) in t.iter().enumerate() {
                for (local_b, &global_b) in t.iter().enumerate() {
                    let global_a = global_a as usize;
                    let global_b = global_b as usize;
                    let block_index = block_position(&neighbors, &row_ptr, global_a, global_b).ok_or_else(|| {
                        FeaError::DegenerateMesh(format!(
                            "node-pair ({global_a}, {global_b}) of element {element_index} has no \
                             adjacency block; the tetrahedral mesh is not conforming"
                        ))
                    })?;
                    blocks[block_index] += value(&grads, volume, local_a, local_b);
                }
            }
        }
        Ok(Self::from_flat(node_count, BlockDof::Scalar, neighbors, blocks))
    }

    /// Builds the matrix from a completed adjacency list and flat block values.
    fn from_flat(node_count: usize, block_dof: BlockDof, neighbors: Vec<Vec<u32>>, blocks: Vec<f64>) -> Self {
        let row_ptr = row_offsets(&neighbors);
        let nonzeros = row_ptr[node_count] as usize;
        let block = block_dof.size();
        debug_assert_eq!(nonzeros * block * block, blocks.len());
        let mut diagonal = vec![0.0f64; block * node_count];
        for i in 0..node_count {
            if let Some(pos) = block_position(&neighbors, &row_ptr, i, i) {
                for k in 0..block {
                    diagonal[block * i + k] = blocks[pos * block * block + k * block + k];
                }
            }
        }
        Self {
            block_dof,
            node_count,
            neighbors,
            row_ptr,
            blocks,
            diagonal,
            nonzeros,
        }
    }

    /// Degrees of freedom of this matrix (`block_dof.size() × node_count`).
    pub fn dof_count(&self) -> usize {
        self.block_dof.size() * self.node_count
    }

    /// Number of scalar nonzeros (`block_dof.size()² × block_nonzeros`).
    pub fn scalar_nonzeros(&self) -> usize {
        let block = self.block_dof.size();
        self.nonzeros * block * block
    }

    /// Diagonal of the assembled matrix (`block_dof.size() × node_count` entries).
    pub fn diagonal(&self) -> &[f64] {
        &self.diagonal
    }

    /// Computes `y = A · x`.
    pub fn matvec(&self, x: &[f64], y: &mut [f64]) {
        debug_assert_eq!(x.len(), self.dof_count());
        debug_assert_eq!(y.len(), self.dof_count());
        y.fill(0.0);
        match self.block_dof {
            BlockDof::Vector3 => {
                for i in 0..self.node_count {
                    let row_start = self.row_ptr[i] as usize;
                    let row_end = self.row_ptr[i + 1] as usize;
                    let mut acc = [0.0f64; 3];
                    for (block_index, &j) in self.neighbors[i].iter().enumerate() {
                        let base = (row_start + block_index) * 9;
                        let j3 = 3 * j as usize;
                        let x0 = x[j3];
                        let x1 = x[j3 + 1];
                        let x2 = x[j3 + 2];
                        acc[0] += self.blocks[base] * x0 + self.blocks[base + 1] * x1 + self.blocks[base + 2] * x2;
                        acc[1] += self.blocks[base + 3] * x0 + self.blocks[base + 4] * x1 + self.blocks[base + 5] * x2;
                        acc[2] += self.blocks[base + 6] * x0 + self.blocks[base + 7] * x1 + self.blocks[base + 8] * x2;
                    }
                    debug_assert!(row_end > row_start);
                    let i3 = 3 * i;
                    y[i3] += acc[0];
                    y[i3 + 1] += acc[1];
                    y[i3 + 2] += acc[2];
                }
            }
            BlockDof::Scalar => {
                for (i, output) in y.iter_mut().enumerate() {
                    let row_start = self.row_ptr[i] as usize;
                    let mut acc = 0.0f64;
                    for (block_index, &j) in self.neighbors[i].iter().enumerate() {
                        acc += self.blocks[row_start + block_index] * x[j as usize];
                    }
                    *output += acc;
                }
            }
        }
    }

    /// Adds `scale × other` into `self`, requiring the two matrices to share one sparsity pattern.
    ///
    /// This is how the implicit-transient system `C/Δt + K` is formed: both matrices are assembled
    /// on the same tetrahedral adjacency, so the addition never changes the structure.
    pub(crate) fn add_scaled(&mut self, other: &Self, scale: f64) -> FeaResult<()> {
        if self.block_dof != other.block_dof
            || self.node_count != other.node_count
            || self.row_ptr != other.row_ptr
            || self.neighbors != other.neighbors
            || self.blocks.len() != other.blocks.len()
        {
            return Err(FeaError::InvalidInput(
                "cannot add two block-sparse matrices with different block sizes or sparsity patterns".into(),
            ));
        }
        for (target, source) in self.blocks.iter_mut().zip(&other.blocks) {
            *target += scale * source;
        }
        let block = self.block_dof.size();
        for i in 0..self.node_count {
            if let Some(pos) = block_position(&self.neighbors, &self.row_ptr, i, i) {
                for k in 0..block {
                    self.diagonal[block * i + k] = self.blocks[pos * block * block + k * block + k];
                }
            }
        }
        Ok(())
    }

    /// Convenience: assembles the material matrix from `(E, ν)` and builds the stiffness matrix.
    pub fn build_isotropic(mesh: &TetMesh, young_modulus_mpa: f64, poisson_ratio: f64) -> FeaResult<Self> {
        let d = elasticity_matrix(young_modulus_mpa, poisson_ratio);
        Self::build(mesh, &d)
    }
}

/// Sorted node adjacency of a tetrahedral mesh, with `i` itself present in row `i`.
fn node_adjacency(mesh: &TetMesh) -> Vec<Vec<u32>> {
    let node_count = mesh.node_count();
    let mut neighbors: Vec<Vec<u32>> = vec![Vec::new(); node_count];
    for t in mesh.tets() {
        for a in 0..4 {
            for b in 0..4 {
                if a != b {
                    neighbors[t[a] as usize].push(t[b]);
                }
            }
        }
    }
    for list in neighbors.iter_mut() {
        list.sort_unstable();
        list.dedup();
    }
    for (i, list) in neighbors.iter_mut().enumerate() {
        if let Err(pos) = list.binary_search(&(i as u32)) {
            list.insert(pos, i as u32);
        }
    }
    neighbors
}

/// CSR row offsets of a node adjacency.
fn row_offsets(neighbors: &[Vec<u32>]) -> Vec<u32> {
    let mut row_ptr = vec![0u32; neighbors.len() + 1];
    for (i, list) in neighbors.iter().enumerate() {
        row_ptr[i + 1] = row_ptr[i] + list.len() as u32;
    }
    row_ptr
}

pub(crate) fn block_position(neighbors: &[Vec<u32>], row_ptr: &[u32], row: usize, col: usize) -> Option<usize> {
    let list = &neighbors[row];
    let local = list.binary_search(&(col as u32)).ok()?;
    Some(row_ptr[row] as usize + local)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fem::element::{element_stiffness, gradients_and_volume};
    use crate::tet_mesh::TetMesh;

    fn unit_tet() -> TetMesh {
        TetMesh::from_raw(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            vec![[0, 1, 2, 3]],
        )
        .expect("unit tet")
    }

    fn kuhn_box() -> TetMesh {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [20.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [20.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
            [20.0, 0.0, 10.0],
            [0.0, 10.0, 10.0],
            [20.0, 10.0, 10.0],
        ];
        let tets = vec![
            [0, 1, 3, 7],
            [0, 1, 5, 7],
            [0, 2, 3, 7],
            [0, 2, 6, 7],
            [0, 4, 5, 7],
            [0, 4, 6, 7],
        ];
        TetMesh::from_raw(corners, tets).expect("Kuhn box")
    }

    #[test]
    fn scalar_conduction_of_one_tet_matches_the_closed_form() {
        let mesh = unit_tet();
        let conductivity = 2.5;
        let matrix = BlockSparseMatrix::build_scalar_conduction(&mesh, conductivity).expect("conduction");
        assert_eq!(matrix.block_dof, BlockDof::Scalar);
        assert_eq!(matrix.dof_count(), 4);
        let (grads, volume) =
            gradients_and_volume([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
                .expect("gradients");
        let mut x = vec![1.0, 0.0, 0.0, 0.0];
        let mut y = vec![0.0; 4];
        matrix.matvec(&x, &mut y);
        for b in 0..4 {
            let expected = conductivity * volume * dot(grads[0], grads[b]);
            assert!((y[b] - expected).abs() < 1.0e-15, "K[0][{b}] = {} vs {expected}", y[b]);
        }
        // Row sums vanish: a constant temperature field carries no heat.
        x = vec![1.0; 4];
        matrix.matvec(&x, &mut y);
        for value in &y {
            assert!(value.abs() < 1.0e-15, "row sum {value}");
        }
        assert_eq!(matrix.scalar_nonzeros(), 16);
    }

    #[test]
    fn scalar_capacity_has_the_consistent_row_sum() {
        let mesh = unit_tet();
        let rho_c = 3.0;
        let capacity = BlockSparseMatrix::build_scalar_capacity(&mesh, rho_c).expect("capacity");
        let volume = 1.0 / 6.0;
        let ones = vec![1.0; 4];
        let mut row_sums = vec![0.0; 4];
        capacity.matvec(&ones, &mut row_sums);
        for sum in &row_sums {
            assert!(
                (sum - rho_c * volume / 4.0).abs() < 1.0e-15,
                "row sum {sum} vs {}",
                rho_c * volume / 4.0
            );
        }
        // Symmetric and positive on a non-constant field.
        let x = vec![1.0, -1.0, 0.5, 0.25];
        let mut y = vec![0.0; 4];
        capacity.matvec(&x, &mut y);
        let energy: f64 = x.iter().zip(&y).map(|(a, b)| a * b).sum();
        assert!(energy > 0.0, "capacity energy {energy}");
    }

    #[test]
    fn three_by_three_assembly_matches_a_dense_reference() {
        let mesh = kuhn_box();
        let young = 210_000.0;
        let nu = 0.3;
        let d = elasticity_matrix(young, nu);
        let matrix = BlockSparseMatrix::build(&mesh, &d).expect("stiffness");
        assert_eq!(matrix.block_dof, BlockDof::Vector3);

        // Independent dense assembly: same element order, same local (a, b, r, c) order.
        let node_count = mesh.node_count();
        let ndof = 3 * node_count;
        let mut dense = vec![0.0f64; ndof * ndof];
        for t in mesh.tets() {
            let p = [
                mesh.nodes()[t[0] as usize],
                mesh.nodes()[t[1] as usize],
                mesh.nodes()[t[2] as usize],
                mesh.nodes()[t[3] as usize],
            ];
            let (grads, volume) = gradients_and_volume(p).expect("gradients");
            let k = element_stiffness(&grads, volume, &d);
            for a in 0..4 {
                for b in 0..4 {
                    for r in 0..3 {
                        for c in 0..3 {
                            let row = 3 * t[a] as usize + r;
                            let col = 3 * t[b] as usize + c;
                            dense[row * ndof + col] += k[3 * a + r][3 * b + c];
                        }
                    }
                }
            }
        }
        // Diagonal is accumulated in exactly the same order, so it must be bit-identical.
        for i in 0..ndof {
            assert_eq!(
                matrix.diagonal()[i].to_bits(),
                dense[i * ndof + i].to_bits(),
                "diagonal entry {i} is not bit-identical to the dense reference"
            );
        }
        // Matrix-vector product against the dense reference (different summation grouping, so the
        // comparison is a relative tolerance; the bit-exact pin is the integration test).
        let mut x = vec![0.0f64; ndof];
        for (i, value) in x.iter_mut().enumerate() {
            *value = ((i * 37 + 11) % 101) as f64 / 101.0 - 0.5;
        }
        let mut y = vec![0.0f64; ndof];
        matrix.matvec(&x, &mut y);
        let mut scale = 0.0f64;
        for i in 0..ndof {
            let mut reference = 0.0;
            for j in 0..ndof {
                reference += dense[i * ndof + j] * x[j];
            }
            scale = scale.max(reference.abs());
            assert!(
                (y[i] - reference).abs() <= 1.0e-12 * scale.max(1.0),
                "y[{i}] = {} vs dense {reference}",
                y[i]
            );
        }
    }

    #[test]
    fn add_scaled_requires_one_sparsity_pattern() {
        let mesh = kuhn_box();
        let mut stiffness = BlockSparseMatrix::build_isotropic(&mesh, 210_000.0, 0.3).expect("stiffness");
        let capacity = BlockSparseMatrix::build_scalar_capacity(&mesh, 1.0).expect("capacity");
        let error = stiffness.add_scaled(&capacity, 2.0).expect_err("block sizes differ");
        assert!(matches!(error, FeaError::InvalidInput(_)), "{error:?}");

        let mut other = BlockSparseMatrix::build_scalar_conduction(&mesh, 1.0).expect("conduction");
        let capacity = BlockSparseMatrix::build_scalar_capacity(&mesh, 4.0).expect("capacity");
        let before: Vec<f64> = (0..other.dof_count()).map(|i| other.diagonal()[i]).collect();
        other.add_scaled(&capacity, 0.5).expect("same structure");
        for (i, before) in before.iter().enumerate() {
            assert!(other.diagonal()[i] > *before, "diagonal {i} did not grow");
        }
        assert_eq!(other.scalar_nonzeros(), capacity.scalar_nonzeros());
    }
}
