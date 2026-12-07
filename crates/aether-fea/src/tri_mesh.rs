//! Closed triangle surface mesh (`TriMesh`) — the geometric input of the tetrahedral mesher.
//!
//! WP-I9 consumes the **delivered tessellation** of a B-Rep solid
//! ([`aether_contracts::TessellatedSolidContract`], which is the same triangle stream the product
//! shows and exports), not the exact analytic surfaces. That is stated as an honest boundary in
//! the report: for curved B-Reps the tetrahedral mesh is a mesh *of the tessellated body*, and the
//! volume conservation check uses the tessellation's own enclosed volume as the reference.
//!
//! The contract mesh is a triangle soup whose positions are `f32` and whose vertices are
//! **duplicated per triangle** (each triangle carries its own three vertices so it can carry a
//! flat normal). This module welds those duplicates back into a shared-vertex indexed mesh with a
//! caller-supplied tolerance, then enforces the invariants the mesher and the FEM both rely on:
//! every undirected edge is used by exactly two triangles in opposite directions (a closed,
//! consistently oriented 2-manifold) and the enclosed signed volume is positive (outward normals).

use crate::error::{FeaError, FeaResult};
use aether_contracts::TessellatedSolidContract;
use std::collections::HashMap;

/// Default weld tolerance for `f32` tessellation streams, in millimetres.
///
/// The analytic B-Rep tessellator emits *bit-identical* `f32` duplicates for shared corners, so
/// the tolerance only has to absorb `f32` round-off of separately computed points (it is far
/// below any feature this kernel can build: the minimum solid volume gate is 1e-9 mm³).
pub const DEFAULT_WELD_TOLERANCE_MM: f64 = 1.0e-6;

/// A closed, consistently oriented triangle surface mesh (shared-vertex indexed).
#[derive(Debug, Clone, PartialEq)]
pub struct TriMesh {
    positions: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
}

impl TriMesh {
    /// Builds a mesh from raw `f64` positions and triangle indices, validating shape invariants.
    ///
    /// This constructor does **not** weld vertices and does **not** require the mesh to be closed;
    /// it only rejects inputs that cannot describe a surface (empty, non-finite, out-of-range or
    /// degenerate triangles). Call [`Self::validate_closed_and_oriented`] for the solid-mesh gate.
    pub fn from_raw(positions: Vec<[f64; 3]>, triangles: Vec<[u32; 3]>) -> FeaResult<Self> {
        if positions.is_empty() {
            return Err(FeaError::InvalidInput("triangle mesh has no vertices".into()));
        }
        if triangles.is_empty() {
            return Err(FeaError::InvalidInput("triangle mesh has no triangles".into()));
        }
        for (i, p) in positions.iter().enumerate() {
            if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
                return Err(FeaError::InvalidInput(format!(
                    "vertex {i} is not finite: [{}, {}, {}]",
                    p[0], p[1], p[2]
                )));
            }
        }
        let n = positions.len() as u32;
        for (i, t) in triangles.iter().enumerate() {
            for &vertex in t {
                if vertex >= n {
                    return Err(FeaError::InvalidInput(format!(
                        "triangle {i} references vertex {vertex} but the mesh has {n} vertices"
                    )));
                }
            }
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                return Err(FeaError::InvalidInput(format!(
                    "triangle {i} repeats a vertex index ({}, {}, {}); a degenerate triangle has no area",
                    t[0], t[1], t[2]
                )));
            }
            let a = positions[t[0] as usize];
            let b = positions[t[1] as usize];
            let c = positions[t[2] as usize];
            let area2 = cross(sub(b, a), sub(c, a));
            let norm = length(area2);
            if !norm.is_finite() || norm <= 0.0 {
                return Err(FeaError::InvalidInput(format!(
                    "triangle {i} is geometrically degenerate (zero area) at vertices [{}, {}, {}]",
                    t[0], t[1], t[2]
                )));
            }
        }
        Ok(Self { positions, triangles })
    }

    /// Converts the kernel's tessellation contract into a welded, indexed surface mesh.
    ///
    /// `weld_tolerance_mm` is the maximum distance between two vertex records that are considered
    /// the same geometric point; it must be finite and positive.
    pub fn from_tessellated_contract(contract: &TessellatedSolidContract, weld_tolerance_mm: f64) -> FeaResult<Self> {
        if !weld_tolerance_mm.is_finite() || weld_tolerance_mm <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "weld tolerance must be finite and > 0 mm, got {weld_tolerance_mm}"
            )));
        }
        if !contract.positions.len().is_multiple_of(3) {
            return Err(FeaError::InvalidInput(format!(
                "tessellation positions length {} is not a multiple of 3",
                contract.positions.len()
            )));
        }
        if !contract.indices.len().is_multiple_of(3) {
            return Err(FeaError::InvalidInput(format!(
                "tessellation index length {} is not a multiple of 3",
                contract.indices.len()
            )));
        }
        if contract.indices.is_empty() {
            return Err(FeaError::InvalidInput(
                "tessellation carries no triangles; there is no volume to mesh".into(),
            ));
        }
        let raw_count = contract.positions.len() / 3;
        let mut raw: Vec<[f64; 3]> = Vec::with_capacity(raw_count);
        for chunk in contract.positions.as_chunks::<3>().0 {
            raw.push([chunk[0] as f64, chunk[1] as f64, chunk[2] as f64]);
        }
        for (i, &idx) in contract.indices.iter().enumerate() {
            if idx as usize >= raw_count {
                return Err(FeaError::InvalidInput(format!(
                    "tessellation index {i} = {idx} is out of range for {raw_count} positions"
                )));
            }
        }
        let (welded, remap) = weld_positions(&raw, weld_tolerance_mm);
        let mut triangles: Vec<[u32; 3]> = Vec::with_capacity(contract.indices.len() / 3);
        for (i, chunk) in contract.indices.as_chunks::<3>().0.iter().enumerate() {
            let a = remap[chunk[0] as usize];
            let b = remap[chunk[1] as usize];
            let c = remap[chunk[2] as usize];
            if a == b || b == c || a == c {
                return Err(FeaError::InvalidInput(format!(
                    "tessellation triangle {i} collapses to a degenerate triangle after welding at \
                     {weld_tolerance_mm} mm (two of its corners are the same geometric point); \
                     the surface is not usable for a volume mesh"
                )));
            }
            triangles.push([a, b, c]);
        }
        let (positions, compact_remap) = compact_used_vertices(&welded, &triangles);
        let triangles = triangles
            .into_iter()
            .map(|t| {
                [
                    compact_remap[t[0] as usize],
                    compact_remap[t[1] as usize],
                    compact_remap[t[2] as usize],
                ]
            })
            .collect();
        Self::from_raw(positions, triangles)
    }

    /// Convenience wrapper around [`Self::from_tessellated_contract`] with
    /// [`DEFAULT_WELD_TOLERANCE_MM`].
    pub fn from_tessellated_contract_default(contract: &TessellatedSolidContract) -> FeaResult<Self> {
        Self::from_tessellated_contract(contract, DEFAULT_WELD_TOLERANCE_MM)
    }

    /// Shared vertex positions in millimetres.
    pub fn positions(&self) -> &[[f64; 3]] {
        &self.positions
    }

    /// Triangle vertex indices (counter-clockwise when viewed from outside for an outward mesh).
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Axis-aligned bounding box `[min, max]`.
    pub fn bbox(&self) -> [[f64; 3]; 2] {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        [lo, hi]
    }

    /// Total triangle area in mm².
    pub fn surface_area_mm2(&self) -> f64 {
        let mut area = 0.0;
        for t in &self.triangles {
            let a = self.positions[t[0] as usize];
            let b = self.positions[t[1] as usize];
            let c = self.positions[t[2] as usize];
            area += 0.5 * length(cross(sub(b, a), sub(c, a)));
        }
        area
    }

    /// Enclosed volume in mm³ computed with the divergence theorem (`Σ a·(b×c)/6`).
    ///
    /// For a closed, outward-oriented mesh this is positive and equals the volume of the enclosed
    /// solid (to round-off). For an open mesh the value is meaningless; call
    /// [`Self::validate_closed_and_oriented`] first.
    pub fn signed_volume_mm3(&self) -> f64 {
        let mut volume = 0.0;
        for t in &self.triangles {
            let a = self.positions[t[0] as usize];
            let b = self.positions[t[1] as usize];
            let c = self.positions[t[2] as usize];
            volume += dot(a, cross(b, c)) / 6.0;
        }
        volume
    }

    /// Number of undirected edges used by exactly one triangle (should be 0 for a closed mesh).
    pub fn boundary_edge_count(&self) -> usize {
        self.edge_tally()
            .into_iter()
            .filter(|(_, count, _, _)| *count == 1)
            .count()
    }

    /// Number of undirected edges used by more than two triangles (should be 0 for a manifold).
    pub fn non_manifold_edge_count(&self) -> usize {
        self.edge_tally()
            .into_iter()
            .filter(|(_, count, _, _)| *count > 2)
            .count()
    }

    /// Enforces the closed, consistently oriented 2-manifold invariant and outward orientation.
    ///
    /// This is the gate the tetrahedral mesher requires before it can treat the surface as the
    /// boundary of a solid: every undirected edge must be traversed by exactly two triangles with
    /// opposite traversal directions, and the enclosed signed volume must be positive.
    pub fn validate_closed_and_oriented(&self) -> FeaResult<()> {
        let tally = self.edge_tally();
        for (edge, count, oriented_sum, sample) in &tally {
            if *count > 2 {
                return Err(FeaError::MeshNotClosed(format!(
                    "edge ({}, {}) is used by {count} triangles (e.g. {sample}); the surface is non-manifold",
                    edge.0, edge.1
                )));
            }
            if *count == 1 {
                return Err(FeaError::MeshNotClosed(format!(
                    "edge ({}, {}) is used by only one triangle (e.g. {sample}); the surface has an open boundary",
                    edge.0, edge.1
                )));
            }
            if *oriented_sum != 0 {
                return Err(FeaError::MeshNotClosed(format!(
                    "edge ({}, {}) is traversed in the same direction by both adjacent triangles; \
                     the surface orientation is inconsistent (one adjacent triangle is flipped)",
                    edge.0, edge.1
                )));
            }
        }
        let volume = self.signed_volume_mm3();
        if !(volume.is_finite()) || volume <= 0.0 {
            return Err(FeaError::MeshNotClosed(format!(
                "the closed surface encloses a non-positive volume ({volume:.6} mm³); its triangles \
                 are wound inward, so the solid volume and the outward normal side are undefined"
            )));
        }
        if !self.positions.iter().all(|p| p.iter().all(|v| v.is_finite())) {
            return Err(FeaError::InvalidInput("mesh carries a non-finite vertex".into()));
        }
        Ok(())
    }

    /// Squared distance from `p` to one triangle (used by [`Self::distance_to_surface_mm`]).
    fn point_triangle_distance_sq(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
        // Ericson, "Real-Time Collision Detection", closest point on triangle.
        let ab = sub(b, a);
        let ac = sub(c, a);
        let ap = sub(p, a);
        let d1 = dot(ab, ap);
        let d2 = dot(ac, ap);
        if d1 <= 0.0 && d2 <= 0.0 {
            return length_sq(ap);
        }
        let bp = sub(p, b);
        let d3 = dot(ab, bp);
        let d4 = dot(ac, bp);
        if d3 >= 0.0 && d4 <= d3 {
            return length_sq(bp);
        }
        let vc = d1 * d4 - d3 * d2;
        if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            let v = d1 / (d1 - d3);
            let q = add(a, mul(ab, v));
            return length_sq(sub(p, q));
        }
        let cp = sub(p, c);
        let d5 = dot(ab, cp);
        let d6 = dot(ac, cp);
        if d6 >= 0.0 && d5 <= d6 {
            return length_sq(cp);
        }
        let vb = d5 * d2 - d1 * d6;
        if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            let w = d2 / (d2 - d6);
            let q = add(a, mul(ac, w));
            return length_sq(sub(p, q));
        }
        let va = d3 * d6 - d5 * d4;
        if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
            let q = add(b, mul(sub(c, b), w));
            return length_sq(sub(p, q));
        }
        let denom = 1.0 / (va + vb + vc);
        let v = vb * denom;
        let w = vc * denom;
        let q = add(add(a, mul(ab, v)), mul(ac, w));
        length_sq(sub(p, q))
    }

    /// Minimum distance from `p` to the mesh surface, in millimetres.
    ///
    /// Used by the acceptance tests to prove the mesher's boundary nodes really lie on the input
    /// solid's surface (criterion: "boundary vertices lie on the solid within tolerance").
    pub fn distance_to_surface_mm(&self, p: [f64; 3]) -> f64 {
        let mut best = f64::INFINITY;
        for t in &self.triangles {
            let d = Self::point_triangle_distance_sq(
                p,
                self.positions[t[0] as usize],
                self.positions[t[1] as usize],
                self.positions[t[2] as usize],
            );
            if d < best {
                best = d;
            }
        }
        best.sqrt()
    }

    /// Generalised winding number of `p` with respect to the mesh (Van Oosterom–Strackee solid
    /// angle sum divided by `4π`).
    ///
    /// For a closed outward-oriented mesh this is ~1 strictly inside, ~0 strictly outside and
    /// ~0.5 exactly on the surface. It is used to prove that interior tet-mesh nodes are inside
    /// the input solid (and that a conservative voxel mesh never leaves it).
    pub fn winding_number(&self, p: [f64; 3]) -> f64 {
        let mut total = 0.0;
        for t in &self.triangles {
            let a = self.positions[t[0] as usize];
            let b = self.positions[t[1] as usize];
            let c = self.positions[t[2] as usize];
            total += solid_angle(p, a, b, c);
        }
        total / (4.0 * std::f64::consts::PI)
    }

    /// `true` when `p` is inside the closed solid (winding number > 0.5).
    pub fn contains_point(&self, p: [f64; 3]) -> bool {
        self.winding_number(p) > 0.5
    }

    /// Undirected-edge tally: `(sorted edge, use count, signed orientation sum, sample triangle)`.
    fn edge_tally(&self) -> Vec<((u32, u32), u32, i32, usize)> {
        let mut map: HashMap<(u32, u32), (u32, i32, usize)> = HashMap::with_capacity(self.triangles.len() * 3);
        for (ti, t) in self.triangles.iter().enumerate() {
            for k in 0..3 {
                let a = t[k];
                let b = t[(k + 1) % 3];
                let (key, sign) = if a < b { ((a, b), 1) } else { ((b, a), -1) };
                let e = map.entry(key).or_insert((0, 0, ti));
                e.0 += 1;
                e.1 += sign;
            }
        }
        map.into_iter()
            .map(|(edge, (count, sign, sample))| (edge, count, sign, sample))
            .collect()
    }
}

/// Welds vertex records closer than `tolerance` into one shared vertex; returns the deduplicated
/// positions and the old-index → new-index map.
fn weld_positions(positions: &[[f64; 3]], tolerance: f64) -> (Vec<[f64; 3]>, Vec<u32>) {
    let inv = 1.0 / tolerance;
    // Each cell holds the target vertex ids whose representative lies in that cell; a neighbour
    // ring of ±1 cells is searched so two points either side of a cell boundary still weld.
    let mut cells: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let mut welded: Vec<[f64; 3]> = Vec::with_capacity(positions.len());
    let mut remap: Vec<u32> = Vec::with_capacity(positions.len());
    let tol_sq = tolerance * tolerance;
    for &p in positions {
        let key = (
            (p[0] * inv).round() as i64,
            (p[1] * inv).round() as i64,
            (p[2] * inv).round() as i64,
        );
        let mut found: Option<u32> = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(ids) = cells.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) {
                        for &id in ids {
                            let q = welded[id as usize];
                            if length_sq(sub(p, q)) <= tol_sq {
                                found = Some(id);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        let id = match found {
            Some(id) => id,
            None => {
                let id = welded.len() as u32;
                welded.push(p);
                cells.entry(key).or_default().push(id);
                id
            }
        };
        remap.push(id);
    }
    (welded, remap)
}

/// Drops vertices that no remapped triangle references (e.g. duplicate records) and returns the
/// compacted positions plus the old → new index map (`u32::MAX` for dropped vertices).
fn compact_used_vertices(positions: &[[f64; 3]], triangles: &[[u32; 3]]) -> (Vec<[f64; 3]>, Vec<u32>) {
    let mut used = vec![false; positions.len()];
    for t in triangles {
        for &i in t {
            used[i as usize] = true;
        }
    }
    let mut out = Vec::with_capacity(positions.len());
    let mut remap = vec![u32::MAX; positions.len()];
    for (i, &u) in used.iter().enumerate() {
        if u {
            remap[i] = out.len() as u32;
            out.push(positions[i]);
        }
    }
    (out, remap)
}

// ---------------------------------------------------------------------------
// Small fixed-size 3-vector helpers. The crate deliberately has no linear-algebra
// dependency: every operation here is O(10) floating-point ops on `[f64; 3]`, and a
// dependency would add nothing but compile time to the product gate.
// ---------------------------------------------------------------------------

#[inline]
pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(crate) fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(crate) fn mul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(crate) fn length_sq(a: [f64; 3]) -> f64 {
    dot(a, a)
}

#[inline]
pub(crate) fn length(a: [f64; 3]) -> f64 {
    length_sq(a).sqrt()
}

/// Van Oosterom–Strackee signed solid angle of triangle `(a, b, c)` seen from `p`, in steradians.
fn solid_angle(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let va = sub(a, p);
    let vb = sub(b, p);
    let vc = sub(c, p);
    let la = length(va);
    let lb = length(vb);
    let lc = length(vc);
    let denom = la * lb * lc + dot(va, vb) * lc + dot(vb, vc) * la + dot(vc, va) * lb;
    let numer = dot(va, cross(vb, vc));
    2.0 * numer.atan2(denom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::TessellatedSolidContract;

    fn unit_box_mesh() -> TriMesh {
        // 10 x 10 x 10 box centred at the origin, 12 triangles, outward oriented.
        let mut positions: Vec<[f64; 3]> = Vec::new();
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        let h = 5.0;
        let corners = [
            [-h, -h, -h],
            [h, -h, -h],
            [h, h, -h],
            [-h, h, -h],
            [-h, -h, h],
            [h, -h, h],
            [h, h, h],
            [-h, h, h],
        ];
        let quads: [[u32; 4]; 6] = [
            [0, 3, 2, 1], // -z
            [4, 5, 6, 7], // +z
            [0, 1, 5, 4], // -y
            [1, 2, 6, 5], // +x
            [2, 3, 7, 6], // +y
            [3, 0, 4, 7], // -x
        ];
        positions.extend(corners.iter().copied());
        for q in quads {
            triangles.push([q[0], q[1], q[2]]);
            triangles.push([q[0], q[2], q[3]]);
        }
        TriMesh::from_raw(positions, triangles).unwrap()
    }

    #[test]
    fn closed_box_validates_and_reports_volume() {
        let mesh = unit_box_mesh();
        mesh.validate_closed_and_oriented().unwrap();
        assert!(
            (mesh.signed_volume_mm3() - 1000.0).abs() < 1.0e-9,
            "volume {}",
            mesh.signed_volume_mm3()
        );
        assert!((mesh.surface_area_mm2() - 600.0).abs() < 1.0e-9);
        assert_eq!(mesh.boundary_edge_count(), 0);
        assert_eq!(mesh.non_manifold_edge_count(), 0);
        assert_eq!(mesh.triangle_count(), 12);
    }

    #[test]
    fn open_and_inward_meshes_are_explicitly_refused() {
        let mesh = unit_box_mesh();
        let mut triangles = mesh.triangles().to_vec();
        triangles.pop();
        let open = TriMesh::from_raw(mesh.positions().to_vec(), triangles).unwrap();
        let err = open.validate_closed_and_oriented().unwrap_err();
        assert!(
            matches!(err, FeaError::MeshNotClosed(_)),
            "expected MeshNotClosed, got {err:?}"
        );
        assert!(err.to_string().contains("open boundary"), "{err}");

        // Flip one triangle: the two adjacent edges are now traversed in the same direction.
        let mut triangles = mesh.triangles().to_vec();
        triangles[0].swap(1, 2);
        let flipped = TriMesh::from_raw(mesh.positions().to_vec(), triangles).unwrap();
        let err = flipped.validate_closed_and_oriented().unwrap_err();
        assert!(matches!(err, FeaError::MeshNotClosed(_)));
        assert!(err.to_string().contains("orientation"), "{err}");
    }

    #[test]
    fn contract_triangle_soup_is_welded_into_a_closed_mesh() {
        // Mimic the kernel's per-triangle duplicated f32 stream: 12 triangles, 36 vertices.
        let mesh = unit_box_mesh();
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        for t in mesh.triangles() {
            for &i in t {
                let p = mesh.positions()[i as usize];
                positions.push(p[0] as f32);
                positions.push(p[1] as f32);
                positions.push(p[2] as f32);
                indices.push((indices.len()) as u32);
            }
        }
        let contract = TessellatedSolidContract {
            positions,
            indices,
            ..Default::default()
        };
        let welded = TriMesh::from_tessellated_contract_default(&contract).unwrap();
        assert_eq!(
            welded.vertex_count(),
            8,
            "12 x 3 duplicated records must weld to 8 corners"
        );
        assert_eq!(welded.triangle_count(), 12);
        welded.validate_closed_and_oriented().unwrap();
        assert!((welded.signed_volume_mm3() - 1000.0).abs() < 1.0e-9);
    }

    #[test]
    fn winding_number_and_surface_distance_are_geometrically_correct() {
        let mesh = unit_box_mesh();
        assert!((mesh.winding_number([0.0, 0.0, 0.0]) - 1.0).abs() < 1.0e-12);
        assert!(mesh.winding_number([50.0, 0.0, 0.0]).abs() < 1.0e-12);
        assert!(mesh.contains_point([1.0, 2.0, 3.0]));
        assert!(!mesh.contains_point([9.0, 0.0, 0.0]));
        assert!(mesh.distance_to_surface_mm([5.0, 0.0, 0.0]).abs() < 1.0e-12);
        assert!((mesh.distance_to_surface_mm([7.0, 1.0, 0.0]) - 2.0).abs() < 1.0e-12);
    }

    #[test]
    fn empty_and_degenerate_inputs_are_explicitly_refused() {
        let err = TriMesh::from_raw(vec![], vec![]).unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)));
        let err =
            TriMesh::from_raw(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]], vec![[0, 1, 2]]).unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)));
        assert!(err.to_string().contains("degenerate"), "{err}");

        let err = TriMesh::from_tessellated_contract(
            &TessellatedSolidContract {
                positions: Vec::new(),
                indices: Vec::new(),
                ..Default::default()
            },
            1.0e-6,
        )
        .unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)));
    }
}
