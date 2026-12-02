use std::collections::HashMap;

use aether_contracts::TessellatedSolidContract;
use nalgebra::{Matrix3, Vector2, Vector3};

use crate::brep::BRepSolid;

/// Signed Distance Field (SDF) and metamaterial lattice evaluator (Gyroid, SchwarzP).
#[derive(Debug, Clone, Copy)]
pub enum LatticeKind {
    Gyroid,
    SchwarzP,
}

pub fn eval_tpms_sdf(kind: LatticeKind, pt: Vector3<f64>, cell_size_mm: f64, wall_thickness_mm: f64) -> f64 {
    let k = std::f64::consts::TAU / cell_size_mm.max(0.5);
    let x = pt.x * k;
    let y = pt.y * k;
    let z = pt.z * k;
    let field = match kind {
        LatticeKind::Gyroid => x.sin() * y.cos() + y.sin() * z.cos() + z.sin() * x.cos(),
        LatticeKind::SchwarzP => x.cos() + y.cos() + z.cos(),
    };
    field.abs() - (wall_thickness_mm * k * 0.5)
}

/// Smooth polynomial union (smin) for organic SDF blending.
pub fn smooth_union_sdf(d1: f64, d2: f64, k: f64) -> f64 {
    let h = (0.5 + 0.5 * (d2 - d1) / k.max(1e-6)).clamp(0.0, 1.0);
    d2 * (1.0 - h) + d1 * h - k * h * (1.0 - h)
}

fn box_sdf_from_bounds(bmin: Vector3<f64>, bmax: Vector3<f64>, pt: Vector3<f64>) -> f64 {
    let center = (bmin + bmax) * 0.5;
    let half = (bmax - bmin) * 0.5;
    let q = (pt - center).abs() - half;
    let outside = Vector3::new(q.x.max(0.0), q.y.max(0.0), q.z.max(0.0)).norm();
    outside + q.x.max(q.y.max(q.z)).min(0.0)
}

/// Evaluate approximate SDF to a BRepSolid bounding box / faces (negative inside, positive outside).
pub fn eval_brep_box_sdf(solid: &BRepSolid, pt: Vector3<f64>) -> f64 {
    box_sdf_from_bounds(Vector3::from(solid.bbox_min), Vector3::from(solid.bbox_max), pt)
}

// ============================================================================
// Analytic signed-distance primitives
// ============================================================================

/// Exact analytic signed-distance shape used to validate mesh-based SDF evaluation.
///
/// Distances are in millimetres, negative inside, positive outside, and are exact
/// (Euclidean) distances to the shape boundary, unlike the bounding-box approximation
/// in [`eval_brep_box_sdf`].
#[derive(Debug, Clone, Copy)]
pub enum AnalyticSdf {
    Box {
        center: Vector3<f64>,
        half_extents: Vector3<f64>,
    },
    Sphere {
        center: Vector3<f64>,
        radius: f64,
    },
    Cylinder {
        center: Vector3<f64>,
        axis: Vector3<f64>,
        radius: f64,
        half_height: f64,
    },
}

/// Exact analytic signed distance for box / sphere / capped-cylinder primitives.
pub fn eval_analytic_sdf(shape: &AnalyticSdf, pt: Vector3<f64>) -> f64 {
    match *shape {
        AnalyticSdf::Box { center, half_extents } => {
            let q = (pt - center).abs() - half_extents;
            let outside = Vector3::new(q.x.max(0.0), q.y.max(0.0), q.z.max(0.0)).norm();
            outside + q.x.max(q.y.max(q.z)).min(0.0)
        }
        AnalyticSdf::Sphere { center, radius } => (pt - center).norm() - radius,
        AnalyticSdf::Cylinder {
            center,
            axis,
            radius,
            half_height,
        } => {
            let axis = axis.try_normalize(1e-12).unwrap_or_else(Vector3::z);
            let rel = pt - center;
            let axial = rel.dot(&axis);
            let radial = (rel - axis * axial).norm();
            let d = Vector2::new(radial - radius, axial.abs() - half_height);
            d.x.max(d.y).min(0.0) + Vector2::new(d.x.max(0.0), d.y.max(0.0)).norm()
        }
    }
}

// ============================================================================
// Mesh signed distance: BVH over B-Rep triangles (closest point + ray parity)
// ============================================================================

/// Fixed, deliberately irrational (non-axis-aligned) ray direction of the parity sign test.
const PARITY_RAY_DIR: [f64; 3] = [0.1234567891, 0.3141592653, -0.2718281828];
/// Fixed sub-micrometre origin jitter that keeps the parity ray off exact mesh edges/vertices.
const PARITY_RAY_JITTER: [f64; 3] = [1.234567e-7, -7.654321e-7, 3.456789e-7];
/// Maximum number of triangles stored in one BVH leaf.
const BVH_LEAF_TRIANGLES: usize = 4;
/// Relative tolerance used to weld ray hits that land on shared triangle edges/vertices.
const RAY_HIT_WELD_STEPS: f64 = 1e-6;

/// Triangle stored by the mesh SDF acceleration structure.
#[derive(Debug, Clone, Copy)]
struct SdfTriangle {
    a: Vector3<f64>,
    b: Vector3<f64>,
    c: Vector3<f64>,
}

impl SdfTriangle {
    fn centroid(&self) -> Vector3<f64> {
        (self.a + self.b + self.c) / 3.0
    }

    fn bounds(&self) -> (Vector3<f64>, Vector3<f64>) {
        let bmin = self.a.inf(&self.b).inf(&self.c);
        let bmax = self.a.sup(&self.b).sup(&self.c);
        (bmin, bmax)
    }

    fn closest_point(&self, pt: Vector3<f64>) -> Vector3<f64> {
        closest_point_on_triangle(pt, self.a, self.b, self.c)
    }
}

/// Flat BVH node; `count == 0` marks an internal node whose children are `left`/`right`.
#[derive(Debug, Clone, Copy)]
struct BvhNode {
    bmin: Vector3<f64>,
    bmax: Vector3<f64>,
    /// First slot in [`BrepMeshDistanceIndex::order`] (leaves only).
    start: u32,
    /// Number of triangles in this leaf (`0` for internal nodes).
    count: u32,
    left: u32,
    right: u32,
}

/// BVH-accelerated signed-distance query against a [`BRepSolid`] triangle mesh.
///
/// Build the index once and reuse it for many queries; this is what
/// [`generate_lattice_infill_mesh`] does. Building it per sample would be unusably slow.
///
/// * unsigned distance = exact Euclidean distance to the nearest mesh triangle
///   (point-triangle distance, not vertex distance),
/// * sign = parity of ray/mesh crossings along a fixed, non-axis-aligned direction
///   (even = outside, odd = inside). Ray hits that land on shared edges/vertices are
///   welded by intersection parameter before the parity is taken.
#[derive(Debug, Clone)]
pub struct BrepMeshDistanceIndex {
    triangles: Vec<SdfTriangle>,
    order: Vec<u32>,
    nodes: Vec<BvhNode>,
    bbox_min: Vector3<f64>,
    bbox_max: Vector3<f64>,
    ray_dir: Vector3<f64>,
    ray_jitter: Vector3<f64>,
}

impl BrepMeshDistanceIndex {
    /// Build the BVH once from the solid's face triangles.
    pub fn new(solid: &BRepSolid) -> Self {
        let mut triangles = Vec::new();
        for face in &solid.faces {
            for indices in &face.triangles {
                let (Some(&ia), Some(&ib), Some(&ic)) = (indices.first(), indices.get(1), indices.get(2)) else {
                    continue;
                };
                if ia >= solid.vertices.len() || ib >= solid.vertices.len() || ic >= solid.vertices.len() {
                    continue;
                }
                let a = Vector3::from(solid.vertices[ia]);
                let b = Vector3::from(solid.vertices[ib]);
                let c = Vector3::from(solid.vertices[ic]);
                if (b - a).cross(&(c - a)).norm() <= 1e-14 {
                    continue;
                }
                triangles.push(SdfTriangle { a, b, c });
            }
        }

        let (bbox_min, bbox_max) = if triangles.is_empty() {
            (Vector3::from(solid.bbox_min), Vector3::from(solid.bbox_max))
        } else {
            let mut bmin = Vector3::repeat(f64::INFINITY);
            let mut bmax = Vector3::repeat(f64::NEG_INFINITY);
            for tri in &triangles {
                let (tmin, tmax) = tri.bounds();
                bmin = bmin.inf(&tmin);
                bmax = bmax.sup(&tmax);
            }
            (bmin, bmax)
        };

        let mut nodes = Vec::new();
        let mut order: Vec<u32> = Vec::new();
        if !triangles.is_empty() {
            let centroids: Vec<Vector3<f64>> = triangles.iter().map(SdfTriangle::centroid).collect();
            order = (0..triangles.len() as u32).collect();
            nodes.reserve(triangles.len() * 2);
            build_bvh_node(&triangles, &centroids, &mut order, 0, &mut nodes);
        }

        Self {
            triangles,
            order,
            nodes,
            bbox_min,
            bbox_max,
            ray_dir: Vector3::from(PARITY_RAY_DIR).normalize(),
            ray_jitter: Vector3::from(PARITY_RAY_JITTER),
        }
    }

    /// Number of non-degenerate triangles held by the index.
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Number of BVH nodes (0 for an empty mesh).
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// True when the solid carries no usable triangle (the queries then fall back to the exact AABB box SDF).
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// Exact unsigned distance from `pt` to the nearest mesh triangle.
    pub fn unsigned_distance(&self, pt: Vector3<f64>) -> f64 {
        if self.nodes.is_empty() {
            return box_sdf_from_bounds(self.bbox_min, self.bbox_max, pt).abs();
        }
        let mut best_sq = f64::INFINITY;
        let mut stack = [u32::MAX; 64];
        let mut depth = 0usize;
        stack[depth] = 0;
        depth += 1;
        while depth > 0 {
            depth -= 1;
            let node = &self.nodes[stack[depth] as usize];
            if box_distance_sq(node, &pt) >= best_sq {
                continue;
            }
            if node.count > 0 {
                let end = node.start as usize + node.count as usize;
                for slot in node.start as usize..end {
                    let tri = &self.triangles[self.order[slot] as usize];
                    let closest = tri.closest_point(pt);
                    let dist_sq = (pt - closest).norm_squared();
                    if dist_sq < best_sq {
                        best_sq = dist_sq;
                    }
                }
            } else {
                stack[depth] = node.left;
                depth += 1;
                stack[depth] = node.right;
                depth += 1;
            }
        }
        best_sq.sqrt()
    }

    /// True when `pt` is inside the closed mesh by the ray-parity test.
    pub fn is_inside(&self, pt: Vector3<f64>) -> bool {
        if self.nodes.is_empty() {
            return box_sdf_from_bounds(self.bbox_min, self.bbox_max, pt) < 0.0;
        }
        self.count_ray_crossings(pt + self.ray_jitter) % 2 == 1
    }

    /// Signed Euclidean distance to the mesh: negative inside, positive outside.
    pub fn signed_distance(&self, pt: Vector3<f64>) -> f64 {
        let unsigned = self.unsigned_distance(pt);
        if self.is_inside(pt) {
            -unsigned
        } else {
            unsigned
        }
    }

    /// Number of forward ray/triangle crossings (edge/vertex double hits welded by parameter).
    fn count_ray_crossings(&self, origin: Vector3<f64>) -> usize {
        let dir = self.ray_dir;
        let mut hits: Vec<f64> = Vec::new();
        let mut stack = [u32::MAX; 64];
        let mut depth = 0usize;
        stack[depth] = 0;
        depth += 1;
        while depth > 0 {
            depth -= 1;
            let node = &self.nodes[stack[depth] as usize];
            if !ray_box_intersects(node, &origin, &dir) {
                continue;
            }
            if node.count > 0 {
                let end = node.start as usize + node.count as usize;
                for slot in node.start as usize..end {
                    let tri = &self.triangles[self.order[slot] as usize];
                    if let Some(t) = ray_triangle_parameter(origin, dir, tri) {
                        hits.push(t);
                    }
                }
            } else {
                stack[depth] = node.left;
                depth += 1;
                stack[depth] = node.right;
                depth += 1;
            }
        }
        hits.sort_by(|a, b| a.total_cmp(b));
        let mut unique = 0usize;
        let mut previous = f64::NEG_INFINITY;
        for t in hits {
            if t - previous > RAY_HIT_WELD_STEPS * (1.0 + t.abs()) {
                unique += 1;
                previous = t;
            }
        }
        unique
    }
}

fn build_bvh_node(
    triangles: &[SdfTriangle],
    centroids: &[Vector3<f64>],
    slots: &mut [u32],
    slot_offset: usize,
    nodes: &mut Vec<BvhNode>,
) -> u32 {
    let mut bmin = Vector3::repeat(f64::INFINITY);
    let mut bmax = Vector3::repeat(f64::NEG_INFINITY);
    for &slot in slots.iter() {
        let (tmin, tmax) = triangles[slot as usize].bounds();
        bmin = bmin.inf(&tmin);
        bmax = bmax.sup(&tmax);
    }
    let node_index = nodes.len() as u32;
    nodes.push(BvhNode {
        bmin,
        bmax,
        start: slot_offset as u32,
        count: slots.len() as u32,
        left: 0,
        right: 0,
    });
    if slots.len() <= BVH_LEAF_TRIANGLES {
        return node_index;
    }
    let extent = bmax - bmin;
    let axis = if extent.x >= extent.y && extent.x >= extent.z {
        0
    } else if extent.y >= extent.z {
        1
    } else {
        2
    };
    slots.sort_unstable_by(|a, b| centroids[*a as usize][axis].total_cmp(&centroids[*b as usize][axis]));
    let mid = slots.len() / 2;
    let (lower, upper) = slots.split_at_mut(mid);
    let left = build_bvh_node(triangles, centroids, lower, slot_offset, nodes);
    let right = build_bvh_node(triangles, centroids, upper, slot_offset + mid, nodes);
    let parent = &mut nodes[node_index as usize];
    parent.count = 0;
    parent.left = left;
    parent.right = right;
    node_index
}

fn box_distance_sq(node: &BvhNode, pt: &Vector3<f64>) -> f64 {
    let dx = (node.bmin.x - pt.x).max(pt.x - node.bmax.x).max(0.0);
    let dy = (node.bmin.y - pt.y).max(pt.y - node.bmax.y).max(0.0);
    let dz = (node.bmin.z - pt.z).max(pt.z - node.bmax.z).max(0.0);
    dx * dx + dy * dy + dz * dz
}

fn ray_box_intersects(node: &BvhNode, origin: &Vector3<f64>, dir: &Vector3<f64>) -> bool {
    let mut t_enter = 0.0f64;
    let mut t_exit = f64::INFINITY;
    let corners = [
        (origin.x, dir.x, node.bmin.x, node.bmax.x),
        (origin.y, dir.y, node.bmin.y, node.bmax.y),
        (origin.z, dir.z, node.bmin.z, node.bmax.z),
    ];
    for (origin_axis, dir_axis, bmin, bmax) in corners {
        if dir_axis.abs() < 1e-15 {
            if origin_axis < bmin || origin_axis > bmax {
                return false;
            }
        } else {
            let inv = 1.0 / dir_axis;
            let t1 = (bmin - origin_axis) * inv;
            let t2 = (bmax - origin_axis) * inv;
            let (near, far) = if t1 <= t2 { (t1, t2) } else { (t2, t1) };
            t_enter = t_enter.max(near);
            t_exit = t_exit.min(far);
            if t_enter > t_exit {
                return false;
            }
        }
    }
    true
}

/// Möller-Trumbore forward ray/triangle intersection parameter, if any.
fn ray_triangle_parameter(origin: Vector3<f64>, dir: Vector3<f64>, tri: &SdfTriangle) -> Option<f64> {
    let edge1_x = tri.b.x - tri.a.x;
    let edge1_y = tri.b.y - tri.a.y;
    let edge1_z = tri.b.z - tri.a.z;
    let edge2_x = tri.c.x - tri.a.x;
    let edge2_y = tri.c.y - tri.a.y;
    let edge2_z = tri.c.z - tri.a.z;
    let pvec_x = dir.y * edge2_z - dir.z * edge2_y;
    let pvec_y = dir.z * edge2_x - dir.x * edge2_z;
    let pvec_z = dir.x * edge2_y - dir.y * edge2_x;
    let det = edge1_x * pvec_x + edge1_y * pvec_y + edge1_z * pvec_z;
    if det.abs() < 1e-12 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec_x = origin.x - tri.a.x;
    let tvec_y = origin.y - tri.a.y;
    let tvec_z = origin.z - tri.a.z;
    let u = (tvec_x * pvec_x + tvec_y * pvec_y + tvec_z * pvec_z) * inv_det;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return None;
    }
    let qvec_x = tvec_y * edge1_z - tvec_z * edge1_y;
    let qvec_y = tvec_z * edge1_x - tvec_x * edge1_z;
    let qvec_z = tvec_x * edge1_y - tvec_y * edge1_x;
    let v = (dir.x * qvec_x + dir.y * qvec_y + dir.z * qvec_z) * inv_det;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return None;
    }
    let t = (edge2_x * qvec_x + edge2_y * qvec_y + edge2_z * qvec_z) * inv_det;
    if t > 1e-9 {
        Some(t)
    } else {
        None
    }
}

/// Closest point on triangle `(a, b, c)` to `pt` (Ericson, Real-Time Collision Detection §5.1.5).
///
/// Scalar implementation on purpose: this is the innermost loop of the BVH query and
/// nalgebra's `Vector3` operators are not inlined in debug builds.
#[allow(clippy::too_many_lines)]
fn closest_point_on_triangle(pt: Vector3<f64>, a: Vector3<f64>, b: Vector3<f64>, c: Vector3<f64>) -> Vector3<f64> {
    let ab_x = b.x - a.x;
    let ab_y = b.y - a.y;
    let ab_z = b.z - a.z;
    let ac_x = c.x - a.x;
    let ac_y = c.y - a.y;
    let ac_z = c.z - a.z;
    let ap_x = pt.x - a.x;
    let ap_y = pt.y - a.y;
    let ap_z = pt.z - a.z;
    let d1 = ab_x * ap_x + ab_y * ap_y + ab_z * ap_z;
    let d2 = ac_x * ap_x + ac_y * ap_y + ac_z * ap_z;
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp_x = pt.x - b.x;
    let bp_y = pt.y - b.y;
    let bp_z = pt.z - b.z;
    let d3 = ab_x * bp_x + ab_y * bp_y + ab_z * bp_z;
    let d4 = ac_x * bp_x + ac_y * bp_y + ac_z * bp_z;
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return Vector3::new(a.x + ab_x * v, a.y + ab_y * v, a.z + ab_z * v);
    }
    let cp_x = pt.x - c.x;
    let cp_y = pt.y - c.y;
    let cp_z = pt.z - c.z;
    let d5 = ab_x * cp_x + ab_y * cp_y + ab_z * cp_z;
    let d6 = ac_x * cp_x + ac_y * cp_y + ac_z * cp_z;
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return Vector3::new(a.x + ac_x * w, a.y + ac_y * w, a.z + ac_z * w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Vector3::new(b.x + (c.x - b.x) * w, b.y + (c.y - b.y) * w, b.z + (c.z - b.z) * w);
    }
    let denom = va + vb + vc;
    if !denom.is_finite() || denom.abs() < 1e-300 {
        return a;
    }
    let inv = 1.0 / denom;
    let v = vb * inv;
    let w = vc * inv;
    Vector3::new(
        a.x + ab_x * v + ac_x * w,
        a.y + ab_y * v + ac_y * w,
        a.z + ab_z * v + ac_z * w,
    )
}

/// Genuine signed distance from `pt` to the `solid` boundary: exact triangle distance
/// plus ray-parity inside/outside classification. Builds a BVH for the single query;
/// use [`BrepMeshDistanceIndex`] for many samples.
pub fn eval_brep_mesh_sdf(solid: &BRepSolid, pt: Vector3<f64>) -> f64 {
    BrepMeshDistanceIndex::new(solid).signed_distance(pt)
}

/// Reference brute-force implementation (no BVH) of [`eval_brep_mesh_sdf`].
///
/// Exposed so tests can prove that the BVH acceleration does not change results:
/// identical triangle set, identical ray direction and identical parity arithmetic.
pub fn eval_brep_mesh_sdf_brute_force(solid: &BRepSolid, pt: Vector3<f64>) -> f64 {
    let mut triangles = Vec::new();
    for face in &solid.faces {
        for indices in &face.triangles {
            let (Some(&ia), Some(&ib), Some(&ic)) = (indices.first(), indices.get(1), indices.get(2)) else {
                continue;
            };
            if ia >= solid.vertices.len() || ib >= solid.vertices.len() || ic >= solid.vertices.len() {
                continue;
            }
            let a = Vector3::from(solid.vertices[ia]);
            let b = Vector3::from(solid.vertices[ib]);
            let c = Vector3::from(solid.vertices[ic]);
            if (b - a).cross(&(c - a)).norm() <= 1e-14 {
                continue;
            }
            triangles.push(SdfTriangle { a, b, c });
        }
    }
    if triangles.is_empty() {
        return box_sdf_from_bounds(Vector3::from(solid.bbox_min), Vector3::from(solid.bbox_max), pt);
    }
    let mut best_sq = f64::INFINITY;
    for tri in &triangles {
        let closest = tri.closest_point(pt);
        let dist_sq = (pt - closest).norm_squared();
        if dist_sq < best_sq {
            best_sq = dist_sq;
        }
    }
    let dir = Vector3::from(PARITY_RAY_DIR).normalize();
    let origin = pt + Vector3::from(PARITY_RAY_JITTER);
    let mut hits: Vec<f64> = triangles
        .iter()
        .filter_map(|tri| ray_triangle_parameter(origin, dir, tri))
        .collect();
    hits.sort_by(|a, b| a.total_cmp(b));
    let mut unique = 0usize;
    let mut previous = f64::NEG_INFINITY;
    for t in hits {
        if t - previous > RAY_HIT_WELD_STEPS * (1.0 + t.abs()) {
            unique += 1;
            previous = t;
        }
    }
    let unsigned = best_sq.sqrt();
    if unique % 2 == 1 {
        -unsigned
    } else {
        unsigned
    }
}

// ============================================================================
// Triangle-mesh connectivity statistics (index-based closedness / manifold check)
// ============================================================================

/// Count triangles that do not assemble into a closed, consistently oriented 2-manifold.
///
/// Returns `(boundary_edges, non_manifold_edges, misoriented_edges)` computed purely from
/// the triangle index buffer (the triangle-only counterpart of
/// `brep::validate_triangle_mesh_manifold`, which takes `BRepFace`s and is therefore not
/// applicable to raw extracted meshes):
/// * `boundary_edges` - index edges referenced by exactly one triangle,
/// * `non_manifold_edges` - index edges referenced by more than two triangles,
/// * `misoriented_edges` - manifold edges whose two half-edges do not run in opposite directions.
pub fn triangle_mesh_manifold_stats(indices: &[u32]) -> (usize, usize, usize) {
    let mut edges: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::new();
    for tri in indices.as_chunks::<3>().0 {
        for k in 0..3 {
            let a = tri[k];
            let b = tri[(k + 1) % 3];
            if a == b {
                continue;
            }
            let key = if a < b { (a, b) } else { (b, a) };
            edges.entry(key).or_default().push((a, b));
        }
    }
    let mut boundary = 0usize;
    let mut non_manifold = 0usize;
    let mut misoriented = 0usize;
    for incident in edges.values() {
        match incident.len() {
            1 => boundary += 1,
            2 => {
                if incident[0].0 != incident[1].1 || incident[0].1 != incident[1].0 {
                    misoriented += 1;
                }
            }
            _ => non_manifold += 1,
        }
    }
    (boundary, non_manifold, misoriented)
}

// ============================================================================
// Surface Nets extraction (shared-vertex dual contouring)
// ============================================================================

/// Corner offsets of a voxel cell in `(i, j, k)` node space.
const CELL_CORNER_OFFSETS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];
/// The 12 cell edges as pairs of [`CELL_CORNER_OFFSETS`] indices.
const CELL_EDGE_CORNERS: [[usize; 2]; 12] = [
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7],
    [0, 2],
    [1, 3],
    [4, 6],
    [5, 7],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

fn grid_index(n: usize, i: usize, j: usize, k: usize) -> usize {
    (i * n + j) * n + k
}

fn node_position(bmin: Vector3<f64>, step: Vector3<f64>, node: [usize; 3]) -> Vector3<f64> {
    bmin + Vector3::new(
        (node[0] as f64 - 1.0) * step.x,
        (node[1] as f64 - 1.0) * step.y,
        (node[2] as f64 - 1.0) * step.z,
    )
}

/// Central-difference SDF gradient estimated directly from the sampled node values.
///
/// The stencil is clamped at the padded grid border, so this never indexes out of bounds
/// even if a caller ever supplies a loose bounding box.
fn grid_gradient(values: &[f64], n: usize, step: Vector3<f64>, node: [usize; 3]) -> Vector3<f64> {
    let mut gradient = Vector3::zeros();
    for axis in 0..3 {
        let lo = node[axis].saturating_sub(1);
        let hi = (node[axis] + 1).min(n - 1);
        if hi == lo {
            continue;
        }
        let mut node_lo = node;
        node_lo[axis] = lo;
        let mut node_hi = node;
        node_hi[axis] = hi;
        let delta = values[grid_index(n, node_hi[0], node_hi[1], node_hi[2])]
            - values[grid_index(n, node_lo[0], node_lo[1], node_lo[2])];
        let span = (hi - lo) as f64 * step[axis];
        gradient[axis] = delta / span;
    }
    gradient
}

/// Accumulates shared-vertex surface nets geometry.
struct SurfaceNetBuilder {
    positions: Vec<f32>,
    normals: Vec<f32>,
    dist_to_intersection: Vec<f32>,
    indices: Vec<u32>,
    triangle_face_ids: Vec<u32>,
}

impl SurfaceNetBuilder {
    fn new(vertex_capacity: usize, index_capacity: usize) -> Self {
        Self {
            positions: Vec::with_capacity(vertex_capacity * 3),
            normals: Vec::with_capacity(vertex_capacity * 3),
            dist_to_intersection: Vec::with_capacity(vertex_capacity),
            indices: Vec::with_capacity(index_capacity),
            triangle_face_ids: Vec::with_capacity(index_capacity / 3),
        }
    }

    fn push_vertex(&mut self, position: Vector3<f64>, normal: Vector3<f64>, dist_to_intersection: f32) -> u32 {
        let index = (self.positions.len() / 3) as u32;
        self.positions.push(position.x as f32);
        self.positions.push(position.y as f32);
        self.positions.push(position.z as f32);
        self.normals.push(normal.x as f32);
        self.normals.push(normal.y as f32);
        self.normals.push(normal.z as f32);
        self.dist_to_intersection.push(dist_to_intersection);
        index
    }

    /// Emit one quad (two triangles) with the given outward-consistent winding.
    fn emit_quad(&mut self, quad: [u32; 4]) {
        let [a, b, c, d] = quad;
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
        // One lattice body: every triangle belongs to face id 1, as in the legacy voxel path.
        self.triangle_face_ids.push(1);
        self.triangle_face_ids.push(1);
    }
}

/// Extract a watertight closed 2-manifold lattice mesh with shared-vertex Surface Nets.
///
/// Algorithm:
/// 1. sample `max(envelope_sdf, tpms_sdf)` on a `(resolution + 3)^3` node grid with one
///    padding cell on every side (the padding layer is strictly outside the envelope, so the
///    extracted surface can never touch the grid border),
/// 2. emit exactly one vertex per sign-changing cell. The vertex is placed by a QEF
///    (plane-fit of the edge-interpolated zero crossings, i.e. dual-contouring QEF, with
///    Tikhonov regularisation towards the crossing centroid). If the QEF solution leaves the
///    cell neighbourhood (mixed envelope/lattice normals at junction cells) the crossing
///    centroid is used instead, so vertices are never clamped onto a cell wall,
/// 3. emit one quad per sign-changing grid edge, connecting the four cells around that edge
///    and indexing the shared cell vertices (this is what makes the mesh closed: every quad
///    edge is shared by exactly two quads because every interior grid face contributes exactly
///    the sign changes around it),
/// 4. per-vertex normals are central differences of the SDF at the final vertex position and
///    `dist_to_intersection` is the distance from that vertex to the nearest interpolated
///    zero crossing of its cell (never a constant).
///
/// The public signature and `resolution.clamp(8, 48)` semantics are unchanged.
pub fn generate_lattice_infill_mesh(
    envelope: &BRepSolid,
    kind: LatticeKind,
    cell_size_mm: f64,
    wall_thickness_mm: f64,
    resolution: usize,
) -> TessellatedSolidContract {
    let res = resolution.clamp(8, 48);
    let bmin = Vector3::from(envelope.bbox_min);
    let bmax = Vector3::from(envelope.bbox_max);
    let extent = bmax - bmin;
    let step = Vector3::new(extent.x / res as f64, extent.y / res as f64, extent.z / res as f64);
    if !extent.iter().all(|v| v.is_finite()) || step.x <= 0.0 || step.y <= 0.0 || step.z <= 0.0 {
        return TessellatedSolidContract {
            positions: vec![],
            normals: vec![],
            dist_to_intersection: vec![],
            indices: vec![],
            triangle_face_ids: vec![],
            edge_polylines: vec![],
        };
    }

    let mesh_sdf = BrepMeshDistanceIndex::new(envelope);
    let field = |pt: Vector3<f64>| -> f64 {
        mesh_sdf
            .signed_distance(pt)
            .max(eval_tpms_sdf(kind, pt, cell_size_mm, wall_thickness_mm))
    };

    // One padding layer on each side: node 0 sits at bmin - step, node n-1 at bmax + step.
    let n = res + 3;
    let n_cells = n - 1;
    let mut values = vec![0.0f64; n * n * n];
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let pt = node_position(bmin, step, [i, j, k]);
                values[grid_index(n, i, j, k)] = field(pt);
            }
        }
    }

    let mut cell_vertex = vec![u32::MAX; n_cells * n_cells * n_cells];
    let cell_index = |i: usize, j: usize, k: usize| (i * n_cells + j) * n_cells + k;
    let mut builder = SurfaceNetBuilder::new(n_cells * n_cells, n_cells * n_cells * 8);
    let eps = 0.25 * step.x.min(step.y).min(step.z);

    for ci in 0..n_cells {
        for cj in 0..n_cells {
            for ck in 0..n_cells {
                let mut corner_nodes = [[0usize; 3]; 8];
                let mut corner_values = [0.0f64; 8];
                let mut inside_corners = 0usize;
                for (corner, offset) in CELL_CORNER_OFFSETS.iter().enumerate() {
                    let node = [ci + offset[0], cj + offset[1], ck + offset[2]];
                    corner_nodes[corner] = node;
                    let value = values[grid_index(n, node[0], node[1], node[2])];
                    corner_values[corner] = value;
                    if value < 0.0 {
                        inside_corners += 1;
                    }
                }
                if inside_corners == 0 || inside_corners == 8 {
                    continue;
                }

                // Dual-contouring QEF: fit a point to the planes of the interpolated crossings.
                let mut ata = Matrix3::zeros();
                let mut atb = Vector3::zeros();
                let mut crossing_sum = Vector3::zeros();
                let mut normal_sum = Vector3::zeros();
                let mut crossings: Vec<Vector3<f64>> = Vec::with_capacity(12);
                for [corner_a, corner_b] in CELL_EDGE_CORNERS {
                    let value_a = corner_values[corner_a];
                    let value_b = corner_values[corner_b];
                    if (value_a < 0.0) == (value_b < 0.0) {
                        continue;
                    }
                    let denom = value_a - value_b;
                    if denom.abs() < f64::MIN_POSITIVE {
                        continue;
                    }
                    let t = (value_a / denom).clamp(0.0, 1.0);
                    let point_a = node_position(bmin, step, corner_nodes[corner_a]);
                    let point_b = node_position(bmin, step, corner_nodes[corner_b]);
                    let crossing = point_a + (point_b - point_a) * t;
                    let gradient_a = grid_gradient(&values, n, step, corner_nodes[corner_a]);
                    let gradient_b = grid_gradient(&values, n, step, corner_nodes[corner_b]);
                    if let Some(normal) = (gradient_a + gradient_b).try_normalize(1e-12) {
                        atb += normal * normal.dot(&crossing);
                        ata += normal * normal.transpose();
                        normal_sum += normal;
                    }
                    crossing_sum += crossing;
                    crossings.push(crossing);
                }
                if crossings.is_empty() {
                    continue;
                }

                let count = crossings.len() as f64;
                let mass_point = crossing_sum / count;
                let trace = ata[(0, 0)] + ata[(1, 1)] + ata[(2, 2)];
                let lambda = (trace * 1e-3).max(1e-9);
                let regularized = ata + Matrix3::identity() * lambda;
                let rhs = atb + mass_point * lambda;
                let solution = regularized.lu().solve(&rhs).unwrap_or(mass_point);
                let cell_min = node_position(bmin, step, [ci, cj, ck]);
                let cell_max = cell_min + step;
                // A QEF built from mixed normals (envelope/lattice junction cells) can drift far
                // away from the cell. Clamping such a solution would smear flat axis-aligned
                // triangles onto the cell walls, so fall back to the crossing centroid instead.
                let cell_diagonal = (step.x * step.x + step.y * step.y + step.z * step.z).sqrt();
                let plausible = solution.iter().all(|value| value.is_finite())
                    && solution.x >= cell_min.x - 0.5 * step.x
                    && solution.x <= cell_max.x + 0.5 * step.x
                    && solution.y >= cell_min.y - 0.5 * step.y
                    && solution.y <= cell_max.y + 0.5 * step.y
                    && solution.z >= cell_min.z - 0.5 * step.z
                    && solution.z <= cell_max.z + 0.5 * step.z
                    && (solution - mass_point).norm() <= cell_diagonal;
                let vertex = if plausible { solution } else { mass_point };

                // Normals are the SDF gradient (central differences of the actual field) at the vertex.
                let gradient = Vector3::new(
                    (field(vertex + Vector3::x() * eps) - field(vertex - Vector3::x() * eps)) / (2.0 * eps),
                    (field(vertex + Vector3::y() * eps) - field(vertex - Vector3::y() * eps)) / (2.0 * eps),
                    (field(vertex + Vector3::z() * eps) - field(vertex - Vector3::z() * eps)) / (2.0 * eps),
                );
                let normal = gradient
                    .try_normalize(1e-12)
                    .or_else(|| normal_sum.try_normalize(1e-12))
                    .unwrap_or_else(Vector3::z);
                let dist = crossings
                    .iter()
                    .map(|crossing| (vertex - *crossing).norm())
                    .fold(f64::INFINITY, f64::min) as f32;
                let vertex_index = builder.push_vertex(vertex, normal, dist);
                cell_vertex[cell_index(ci, cj, ck)] = vertex_index;
            }
        }
    }

    // One quad per sign-changing grid edge, shared by the four cells around that edge.
    let mut missing_cell_vertices = 0usize;
    let mut emit_shared_quad = |edge_is_inside: bool, cells: [[usize; 3]; 4]| {
        let mut quad = [u32::MAX; 4];
        for (slot, cell) in cells.iter().enumerate() {
            let vertex = cell_vertex[cell_index(cell[0], cell[1], cell[2])];
            if vertex == u32::MAX {
                missing_cell_vertices += 1;
                return;
            }
            quad[slot] = vertex;
        }
        if !edge_is_inside {
            quad.reverse();
        }
        builder.emit_quad(quad);
    };

    for i in 0..n - 1 {
        for j in 1..n - 1 {
            for k in 1..n - 1 {
                let value_a = values[grid_index(n, i, j, k)];
                let value_b = values[grid_index(n, i + 1, j, k)];
                if (value_a < 0.0) == (value_b < 0.0) {
                    continue;
                }
                emit_shared_quad(
                    value_a < 0.0,
                    [[i, j - 1, k - 1], [i, j, k - 1], [i, j, k], [i, j - 1, k]],
                );
            }
        }
    }
    for i in 1..n - 1 {
        for j in 0..n - 1 {
            for k in 1..n - 1 {
                let value_a = values[grid_index(n, i, j, k)];
                let value_b = values[grid_index(n, i, j + 1, k)];
                if (value_a < 0.0) == (value_b < 0.0) {
                    continue;
                }
                emit_shared_quad(
                    value_a < 0.0,
                    [[i - 1, j, k - 1], [i - 1, j, k], [i, j, k], [i, j, k - 1]],
                );
            }
        }
    }
    for i in 1..n - 1 {
        for j in 1..n - 1 {
            for k in 0..n - 1 {
                let value_a = values[grid_index(n, i, j, k)];
                let value_b = values[grid_index(n, i, j, k + 1)];
                if (value_a < 0.0) == (value_b < 0.0) {
                    continue;
                }
                emit_shared_quad(
                    value_a < 0.0,
                    [[i - 1, j - 1, k], [i, j - 1, k], [i, j, k], [i - 1, j, k]],
                );
            }
        }
    }
    drop(emit_shared_quad);
    debug_assert_eq!(
        missing_cell_vertices, 0,
        "surface nets emitted a quad whose adjacent cells carry no vertex"
    );

    TessellatedSolidContract {
        positions: builder.positions,
        normals: builder.normals,
        dist_to_intersection: builder.dist_to_intersection,
        indices: builder.indices,
        triangle_face_ids: builder.triangle_face_ids,
        edge_polylines: vec![],
    }
}

// ============================================================================
// Legacy voxel-wall extraction (kept for A/B comparison in tests)
// ============================================================================

/// Pre-T13a voxel-wall extraction: four axis-aligned boundary quads per inside cell that
/// touches an outside neighbour, hard-coded axis normals and a constant `dist_to_intersection`
/// of `1.0`. This is the staircase "体素方块" baseline and exists only so tests can prove the
/// Surface Nets replacement is strictly better; new code must use
/// [`generate_lattice_infill_mesh`].
#[doc(hidden)]
pub fn generate_lattice_infill_mesh_voxel_legacy(
    envelope: &BRepSolid,
    kind: LatticeKind,
    cell_size_mm: f64,
    wall_thickness_mm: f64,
    resolution: usize,
) -> TessellatedSolidContract {
    let res = resolution.clamp(8, 48);
    let bmin = Vector3::from(envelope.bbox_min);
    let bmax = Vector3::from(envelope.bbox_max);
    let step = (bmax - bmin) / (res as f64);

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut dist_to_intersection = Vec::new();
    let mut indices = Vec::new();
    let mut triangle_face_ids = Vec::new();

    let eval = |p: Vector3<f64>| -> f64 {
        let env_d = eval_brep_box_sdf(envelope, p);
        let lat_d = eval_tpms_sdf(kind, p, cell_size_mm, wall_thickness_mm);
        env_d.max(lat_d)
    };

    // Emit surface quads for active boundary cells where sdf < 0 transitions to sdf >= 0
    let mut vals = vec![vec![vec![0.0; res + 1]; res + 1]; res + 1];
    for (i, plane) in vals.iter_mut().enumerate() {
        for (j, row) in plane.iter_mut().enumerate() {
            for (k, cell) in row.iter_mut().enumerate() {
                let p = bmin + Vector3::new(i as f64 * step.x, j as f64 * step.y, k as f64 * step.z);
                *cell = eval(p);
            }
        }
    }

    let dirs: [([isize; 3], [f32; 3], [[f64; 3]; 4]); 6] = [
        (
            [-1, 0, 0],
            [-1.0, 0.0, 0.0],
            [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]],
        ),
        (
            [1, 0, 0],
            [1.0, 0.0, 0.0],
            [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]],
        ),
        (
            [0, -1, 0],
            [0.0, -1.0, 0.0],
            [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
        ),
        (
            [0, 1, 0],
            [0.0, 1.0, 0.0],
            [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]],
        ),
        (
            [0, 0, -1],
            [0.0, 0.0, -1.0],
            [[0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., 0.]],
        ),
        (
            [0, 0, 1],
            [0.0, 0.0, 1.0],
            [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]],
        ),
    ];

    for i in 0..res {
        for j in 0..res {
            for k in 0..res {
                if vals[i][j][k] >= 0.0 {
                    continue;
                }
                for &(offset, n, quad) in &dirs {
                    let ni = i as isize + offset[0];
                    let nj = j as isize + offset[1];
                    let nk = k as isize + offset[2];
                    let neighbor_outside = ni < 0
                        || nj < 0
                        || nk < 0
                        || ni >= res as isize
                        || nj >= res as isize
                        || nk >= res as isize
                        || vals[ni as usize][nj as usize][nk as usize] >= 0.0;
                    if neighbor_outside {
                        let base = (positions.len() / 3) as u32;
                        for q in quad {
                            let pt = bmin
                                + Vector3::new(
                                    (i as f64 + q[0]) * step.x,
                                    (j as f64 + q[1]) * step.y,
                                    (k as f64 + q[2]) * step.z,
                                );
                            positions.push(pt.x as f32);
                            positions.push(pt.y as f32);
                            positions.push(pt.z as f32);
                            normals.push(n[0]);
                            normals.push(n[1]);
                            normals.push(n[2]);
                            dist_to_intersection.push(1.0);
                        }
                        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                        triangle_face_ids.push(1);
                        triangle_face_ids.push(1);
                    }
                }
            }
        }
    }

    TessellatedSolidContract {
        positions,
        normals,
        dist_to_intersection,
        indices,
        triangle_face_ids,
        edge_polylines: vec![],
    }
}
