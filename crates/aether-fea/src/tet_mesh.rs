//! Tetrahedral volume mesh (`TetMesh`) and its measured quality.
//!
//! Every metric this module reports is computed from the mesh itself, never assumed from the
//! meshing algorithm: total volume by the exact divergence theorem on each tetrahedron, the
//! minimum normalized element quality, the minimum interior dihedral angle, the boundary-face
//! census and the conformity check (every interior triangular face is shared by exactly two
//! tetrahedra in opposite orientations). The acceptance tests turn those numbers into
//! assertions, so "the mesh is fine" is a measurement, not a claim.

use crate::error::{FeaError, FeaResult};
use crate::tri_mesh::{cross, dot, length, length_sq, sub, TriMesh};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A linear tetrahedral mesh: shared nodes plus 4-node elements, all volumes positive.
#[derive(Debug, Clone, PartialEq)]
pub struct TetMesh {
    nodes: Vec<[f64; 3]>,
    tets: Vec<[u32; 4]>,
}

impl TetMesh {
    /// Builds a tetrahedral mesh from raw nodes and elements.
    ///
    /// Validates that indices are in range, that no element repeats a node, and that every
    /// element has a **positive** signed volume (elements wound inward are silently re-oriented,
    /// which is the standard convention for linear tets and changes neither stiffness nor
    /// strain); exactly zero-volume elements are refused because they make the element stiffness
    /// singular.
    pub fn from_raw(nodes: Vec<[f64; 3]>, tets: Vec<[u32; 4]>) -> FeaResult<Self> {
        if nodes.is_empty() {
            return Err(FeaError::DegenerateMesh("tetrahedral mesh has no nodes".into()));
        }
        if tets.is_empty() {
            return Err(FeaError::DegenerateMesh("tetrahedral mesh has no elements".into()));
        }
        for (i, p) in nodes.iter().enumerate() {
            if !p.iter().all(|v| v.is_finite()) {
                return Err(FeaError::InvalidInput(format!(
                    "tet-mesh node {i} is not finite: [{}, {}, {}]",
                    p[0], p[1], p[2]
                )));
            }
        }
        let n = nodes.len() as u32;
        let mut oriented: Vec<[u32; 4]> = Vec::with_capacity(tets.len());
        for (i, t) in tets.into_iter().enumerate() {
            for &node in &t {
                if node >= n {
                    return Err(FeaError::InvalidInput(format!(
                        "tetrahedron {i} references node {node} but the mesh has {n} nodes"
                    )));
                }
            }
            let mut sorted = t;
            sorted.sort_unstable();
            if sorted[0] == sorted[1] || sorted[1] == sorted[2] || sorted[2] == sorted[3] {
                return Err(FeaError::InvalidInput(format!(
                    "tetrahedron {i} repeats a node ({}, {}, {}, {}); it has no volume",
                    t[0], t[1], t[2], t[3]
                )));
            }
            let p = [
                nodes[t[0] as usize],
                nodes[t[1] as usize],
                nodes[t[2] as usize],
                nodes[t[3] as usize],
            ];
            let vol = tet_signed_volume(p);
            if vol == 0.0 || !vol.is_finite() {
                return Err(FeaError::DegenerateMesh(format!(
                    "tetrahedron {i} has zero or non-finite volume ({vol:.6e} mm³)"
                )));
            }
            let mut t = t;
            if vol < 0.0 {
                t.swap(2, 3);
            }
            oriented.push(t);
        }
        Ok(Self { nodes, tets: oriented })
    }

    /// Node coordinates in millimetres.
    pub fn nodes(&self) -> &[[f64; 3]] {
        &self.nodes
    }

    /// Element connectivity (4 node indices per element).
    pub fn tets(&self) -> &[[u32; 4]] {
        &self.tets
    }

    /// Number of nodes.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Number of tetrahedra.
    pub fn tet_count(&self) -> usize {
        self.tets.len()
    }

    /// Total degrees of freedom of a 3-DOF-per-node displacement field.
    pub fn dof_count(&self) -> usize {
        3 * self.nodes.len()
    }

    /// Signed volume of element `i` in mm³ (positive for a positively oriented element).
    pub fn tet_signed_volume(&self, i: usize) -> f64 {
        let t = self.tets[i];
        tet_signed_volume([
            self.nodes[t[0] as usize],
            self.nodes[t[1] as usize],
            self.nodes[t[2] as usize],
            self.nodes[t[3] as usize],
        ])
    }

    /// Sum of the element volumes in mm³.
    pub fn total_volume_mm3(&self) -> f64 {
        (0..self.tets.len()).map(|i| self.tet_signed_volume(i)).sum()
    }

    /// All triangular faces that appear exactly once in the mesh, i.e. the solid boundary.
    ///
    /// Faces are returned as node triples without a promised winding order; their *area* and
    /// node membership are what the load integrator and the boundary-node check consume.
    pub fn boundary_faces(&self) -> Vec<[u32; 3]> {
        let (boundary, _) = self.face_census();
        boundary
    }

    /// Marks the nodes that belong to at least one boundary face.
    pub fn boundary_node_mask(&self) -> Vec<bool> {
        let mut mask = vec![false; self.nodes.len()];
        for f in self.boundary_faces() {
            for &n in &f {
                mask[n as usize] = true;
            }
        }
        mask
    }

    /// Maximum distance between a boundary node and the input surface, in millimetres.
    ///
    /// This is the measured form of the acceptance criterion "boundary vertices lie on the solid
    /// within tolerance". Interior nodes are excluded because they are not supposed to touch the
    /// surface.
    pub fn max_boundary_node_surface_distance_mm(&self, surface: &TriMesh) -> f64 {
        let mask = self.boundary_node_mask();
        let mut worst: f64 = 0.0;
        for (i, on_boundary) in mask.iter().enumerate() {
            if *on_boundary {
                worst = worst.max(surface.distance_to_surface_mm(self.nodes[i]));
            }
        }
        worst
    }

    /// `true` when the mesh is a conforming tetrahedralization of a closed domain: every
    /// triangular face is either a boundary face (used once, with no opposite copy) or an interior
    /// face shared by exactly two elements in opposite orientation, and the boundary faces
    /// themselves close up (every boundary edge used twice in opposite directions). A duplicated
    /// face, a non-manifold face or a hanging boundary edge is a violation — the check fails
    /// closed instead of assuming the construction was correct.
    pub fn is_conforming(&self) -> bool {
        let (_, violations) = self.face_census();
        violations == 0
    }

    /// Measured mesh quality; see [`MeshQuality`].
    pub fn quality(&self) -> MeshQuality {
        let mut min_vol = f64::INFINITY;
        let mut max_vol = f64::NEG_INFINITY;
        let mut negative = 0usize;
        let mut zero = 0usize;
        let mut min_q = f64::INFINITY;
        let mut max_q = f64::NEG_INFINITY;
        let mut q_sum = 0.0;
        let mut min_dihedral = f64::INFINITY;
        let mut max_dihedral = f64::NEG_INFINITY;
        let mut total_volume = 0.0;
        for i in 0..self.tets.len() {
            let vol = self.tet_signed_volume(i);
            if vol < 0.0 {
                negative += 1;
            }
            if vol == 0.0 {
                zero += 1;
            }
            min_vol = min_vol.min(vol);
            max_vol = max_vol.max(vol);
            total_volume += vol;
            if vol > 0.0 {
                let q = normalized_tet_quality(self.nodes_of(i));
                min_q = min_q.min(q);
                max_q = max_q.max(q);
                q_sum += q;
                let (dihedral_min, dihedral_max) = tet_dihedral_extremes(self.nodes_of(i));
                min_dihedral = min_dihedral.min(dihedral_min);
                max_dihedral = max_dihedral.max(dihedral_max);
            }
        }
        let (boundary, nonconforming) = self.face_census();
        let mut boundary_area = 0.0;
        let mut boundary_nodes = vec![false; self.nodes.len()];
        for f in &boundary {
            let a = self.nodes[f[0] as usize];
            let b = self.nodes[f[1] as usize];
            let c = self.nodes[f[2] as usize];
            boundary_area += 0.5 * length(cross(sub(b, a), sub(c, a)));
            for &n in f {
                boundary_nodes[n as usize] = true;
            }
        }
        MeshQuality {
            node_count: self.nodes.len(),
            tet_count: self.tets.len(),
            total_volume_mm3: total_volume,
            min_tet_volume_mm3: if self.tets.is_empty() { 0.0 } else { min_vol },
            max_tet_volume_mm3: if self.tets.is_empty() { 0.0 } else { max_vol },
            negative_tet_count: negative,
            zero_tet_count: zero,
            min_normalized_quality: if self.tets.is_empty() { 0.0 } else { min_q },
            mean_normalized_quality: if self.tets.is_empty() {
                0.0
            } else {
                q_sum / self.tets.len() as f64
            },
            max_normalized_quality: if self.tets.is_empty() { 0.0 } else { max_q },
            min_dihedral_angle_deg: if self.tets.is_empty() {
                0.0
            } else {
                min_dihedral.to_degrees()
            },
            max_dihedral_angle_deg: if self.tets.is_empty() {
                0.0
            } else {
                max_dihedral.to_degrees()
            },
            boundary_face_count: boundary.len(),
            boundary_area_mm2: boundary_area,
            boundary_node_count: boundary_nodes.iter().filter(|b| **b).count(),
            nonconforming_face_count: nonconforming,
            is_conforming: nonconforming == 0,
        }
    }

    /// Face census: `(boundary faces, violation count)`.
    ///
    /// Faces are recorded in their outward orientation (for a positively oriented tet
    /// `(a,b,c,d)` those are `(b,c,d)`, `(a,d,c)`, `(a,b,d)`, `(a,c,b)`). A conforming closed mesh
    /// then has exactly: boundary faces with one outward copy and no reverse copy, interior faces
    /// with one outward and one reverse copy, and a boundary that is itself edge-closed.
    fn face_census(&self) -> (Vec<[u32; 3]>, usize) {
        let mut oriented: HashMap<[u32; 3], u32> = HashMap::with_capacity(self.tets.len() * 4);
        for t in &self.tets {
            let [a, b, c, d] = *t;
            for f in [[b, c, d], [a, d, c], [a, b, d], [a, c, b]] {
                *oriented.entry(f).or_insert(0) += 1;
            }
        }
        let mut boundary = Vec::new();
        let mut violations = 0usize;
        for (f, count) in &oriented {
            let rev = [f[0], f[2], f[1]];
            let reverse_count = oriented.get(&rev).copied().unwrap_or(0);
            if *count == 1 && reverse_count == 0 {
                boundary.push(*f);
            } else if *count == 1 && reverse_count == 1 {
                // interior face: exactly one outward copy on each side
            } else {
                violations += 1;
            }
        }
        // The boundary of a tetrahedralized solid must itself be a closed oriented surface.
        let mut boundary_edges: HashMap<(u32, u32), (u32, i32)> = HashMap::new();
        for f in &boundary {
            for k in 0..3 {
                let a = f[k];
                let b = f[(k + 1) % 3];
                let (key, sign) = if a < b { ((a, b), 1) } else { ((b, a), -1) };
                let e = boundary_edges.entry(key).or_insert((0, 0));
                e.0 += 1;
                e.1 += sign;
            }
        }
        violations += boundary_edges
            .values()
            .filter(|(count, sign)| *count != 2 || *sign != 0)
            .count();
        (boundary, violations)
    }

    fn nodes_of(&self, i: usize) -> [[f64; 3]; 4] {
        let t = self.tets[i];
        [
            self.nodes[t[0] as usize],
            self.nodes[t[1] as usize],
            self.nodes[t[2] as usize],
            self.nodes[t[3] as usize],
        ]
    }
}

/// Measured quality of a tetrahedral mesh.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeshQuality {
    /// Number of nodes.
    pub node_count: usize,
    /// Number of tetrahedra.
    pub tet_count: usize,
    /// Total volume in mm³ (sum of the positive element volumes).
    pub total_volume_mm3: f64,
    /// Smallest element volume in mm³.
    pub min_tet_volume_mm3: f64,
    /// Largest element volume in mm³.
    pub max_tet_volume_mm3: f64,
    /// Elements with a negative signed volume in the **stored, already normalized** mesh. This is
    /// a post-condition census, not an orientation-quality metric: [`TetMesh::from_raw`] re-orients
    /// every inward element (the standard convention for linear tets), so this count is 0 by
    /// construction and stays 0 unless a future constructor forgets to normalize. The meaningful
    /// generator invariants are `zero_tet_count`, `is_conforming` and `total_volume_mm3`.
    pub negative_tet_count: usize,
    /// Elements with exactly zero volume (must be 0; refused at construction).
    pub zero_tet_count: usize,
    /// Smallest normalized element quality (`6·√2·V / L_max³`, 1 for a regular tet).
    pub min_normalized_quality: f64,
    /// Mean normalized element quality.
    pub mean_normalized_quality: f64,
    /// Largest normalized element quality.
    pub max_normalized_quality: f64,
    /// Smallest interior dihedral angle in degrees (regular tet: 70.53°).
    pub min_dihedral_angle_deg: f64,
    /// Largest interior dihedral angle in degrees (regular tet: 70.53°).
    pub max_dihedral_angle_deg: f64,
    /// Number of triangular faces on the solid boundary.
    pub boundary_face_count: usize,
    /// Total boundary area in mm².
    pub boundary_area_mm2: f64,
    /// Number of nodes on the solid boundary.
    pub boundary_node_count: usize,
    /// Faces that break the conforming-partition invariant (must be 0).
    pub nonconforming_face_count: usize,
    /// `true` when every interior face is shared by exactly two elements in opposite orientation.
    pub is_conforming: bool,
}

/// Signed volume of the tetrahedron `[p0, p1, p2, p3]`, in mm³.
#[inline]
pub(crate) fn tet_signed_volume(p: [[f64; 3]; 4]) -> f64 {
    dot(sub(p[1], p[0]), cross(sub(p[2], p[0]), sub(p[3], p[0]))) / 6.0
}

/// Normalized tet quality in `(0, 1]`: `6·√2·V / L_max³` (1 for a regular tetrahedron).
fn normalized_tet_quality(p: [[f64; 3]; 4]) -> f64 {
    let vol = tet_signed_volume(p);
    if vol <= 0.0 {
        return 0.0;
    }
    let mut longest = 0.0f64;
    for i in 0..4 {
        for j in (i + 1)..4 {
            longest = longest.max(length_sq(sub(p[j], p[i])).sqrt());
        }
    }
    if longest == 0.0 {
        return 0.0;
    }
    6.0 * std::f64::consts::SQRT_2 * vol / (longest * longest * longest)
}

/// Smallest and largest interior dihedral angles of one tetrahedron, in radians.
///
/// Face `fi` is the face opposite vertex `fi`; its outward normal uses the same face order as
/// [`TetMesh::face_census`] for a positively oriented element. The interior dihedral angle on an
/// edge is `π − angle(n₁, n₂)` between the outward normals of the two faces sharing that edge
/// (70.53° for a regular tetrahedron).
fn tet_dihedral_extremes(p: [[f64; 3]; 4]) -> (f64, f64) {
    let faces: [[usize; 3]; 4] = [[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]];
    let mut normals = [[0.0f64; 3]; 4];
    for (fi, f) in faces.iter().enumerate() {
        let a = p[f[0]];
        let b = p[f[1]];
        let c = p[f[2]];
        let apex = p[fi];
        let mut n = cross(sub(b, a), sub(c, a));
        if dot(n, sub(apex, a)) > 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let len = length(n);
        if len > 0.0 {
            normals[fi] = [n[0] / len, n[1] / len, n[2] / len];
        }
    }
    let mut min_angle = f64::INFINITY;
    let mut max_angle = f64::NEG_INFINITY;
    for (i, j) in [(0usize, 1usize), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        // The two faces sharing edge (i,j) are the faces opposite the other two vertices.
        let mut faces_on_edge = [0usize; 2];
        let mut k = 0;
        for v in 0..4 {
            if v != i && v != j {
                faces_on_edge[k] = v;
                k += 1;
            }
        }
        let cos = dot(normals[faces_on_edge[0]], normals[faces_on_edge[1]]).clamp(-1.0, 1.0);
        let angle = std::f64::consts::PI - cos.acos();
        min_angle = min_angle.min(angle);
        max_angle = max_angle.max(angle);
    }
    (min_angle, max_angle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unit cube split into 6 Kuhn tetrahedra (regular-quality split of the unit cube) at a
    /// refined scale so the quality numbers are representative.
    fn cube_tet_mesh(n: usize) -> TetMesh {
        let h = 10.0;
        let mut nodes = Vec::new();
        let index = |x: usize, y: usize, z: usize| -> u32 { ((z * (n + 1) + y) * (n + 1) + x) as u32 };
        for k in 0..=n {
            for j in 0..=n {
                for i in 0..=n {
                    nodes.push([
                        h * i as f64 / n as f64,
                        h * j as f64 / n as f64,
                        h * k as f64 / n as f64,
                    ]);
                }
            }
        }
        let mut tets = Vec::new();
        for k in 0..n {
            for j in 0..n {
                for i in 0..n {
                    let v = [
                        index(i, j, k),
                        index(i + 1, j, k),
                        index(i, j + 1, k),
                        index(i + 1, j + 1, k),
                        index(i, j, k + 1),
                        index(i + 1, j, k + 1),
                        index(i, j + 1, k + 1),
                        index(i + 1, j + 1, k + 1),
                    ];
                    // Kuhn split using the canonical local order 0..7.
                    let idx = |a: usize| v[a];
                    for t in [
                        [idx(0), idx(1), idx(3), idx(7)],
                        [idx(0), idx(1), idx(5), idx(7)],
                        [idx(0), idx(2), idx(3), idx(7)],
                        [idx(0), idx(2), idx(6), idx(7)],
                        [idx(0), idx(4), idx(5), idx(7)],
                        [idx(0), idx(4), idx(6), idx(7)],
                    ] {
                        tets.push(t);
                    }
                }
            }
        }
        TetMesh::from_raw(nodes, tets).unwrap()
    }

    #[test]
    fn cube_mesh_volume_and_conformity_are_exact() {
        let mesh = cube_tet_mesh(2);
        let q = mesh.quality();
        assert!(
            (q.total_volume_mm3 - 1000.0).abs() < 1.0e-9,
            "volume {}",
            q.total_volume_mm3
        );
        assert_eq!(q.negative_tet_count, 0);
        assert_eq!(q.zero_tet_count, 0);
        assert!(q.is_conforming, "{} nonconforming faces", q.nonconforming_face_count);
        assert!(
            q.min_normalized_quality > 0.25,
            "min quality {}",
            q.min_normalized_quality
        );
        assert!(
            q.min_dihedral_angle_deg > 20.0,
            "min dihedral {}",
            q.min_dihedral_angle_deg
        );
        assert_eq!(
            q.boundary_face_count,
            6 * 2 * 2 * 2,
            "6 faces x n^2 squares x 2 tris, n = 2"
        );

        // Boundary area equals the outer cube surface exactly.
        assert!(
            (q.boundary_area_mm2 - 600.0).abs() < 1.0e-9,
            "boundary area {}",
            q.boundary_area_mm2
        );
    }

    #[test]
    fn zero_volume_and_repeated_node_tets_are_refused() {
        let err = TetMesh::from_raw(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
            vec![[0, 1, 2, 3]],
        )
        .unwrap_err();
        assert!(matches!(err, FeaError::DegenerateMesh(_)));
        assert!(err.to_string().contains("volume"), "{err}");

        let err = TetMesh::from_raw(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            vec![[0, 0, 2, 3]],
        )
        .unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)));
    }

    #[test]
    fn inward_oriented_tet_is_reoriented_not_silently_accepted() {
        let mesh = TetMesh::from_raw(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            vec![[0, 2, 1, 3]],
        )
        .unwrap();
        assert!(mesh.tet_signed_volume(0) > 0.0, "inward tet must be re-oriented");
        assert!((mesh.tet_signed_volume(0) - 1.0 / 6.0).abs() < 1.0e-15);
    }

    #[test]
    fn duplicate_face_orientation_breaks_conformity() {
        // Two tetrahedra that both list the face (0,1,3) in the same orientation: the two tets
        // overlap on that face instead of forming a partition. The census must flag it.
        let nodes = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.5, 0.5, 0.5],
        ];
        let tets = vec![[0, 1, 2, 3], [0, 1, 4, 3]];
        let mesh = TetMesh::from_raw(nodes, tets).unwrap();
        assert!(!mesh.is_conforming());
        assert!(mesh.quality().nonconforming_face_count > 0);
    }
}
