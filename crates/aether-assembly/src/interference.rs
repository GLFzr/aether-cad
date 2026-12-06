//! Narrow-phase solid-to-solid interference and minimum-distance queries (M03 / P0-2).
//!
//! The historical detector in [`crate::mates`] only asked two questions of a triangle
//! pair: "does an *edge* of one triangle strictly pierce the *interior* of the other"
//! (`seg_strictly_pierces_tri`) and "is one whole mesh inside the other"
//! (`containment_depth`). Both questions are silent for the dominant industrial
//! interference shape — two parts whose faces are parallel and that interpenetrate:
//! the faces meet along shared boundary lines or are coplanar, no edge strictly
//! pierces a triangle interior, and the volumes still overlap by 1 mm or 50 mm.
//!
//! This module replaces that with a real narrow phase:
//!
//! 1. **BVH** — a median-split AABB tree is built over the triangles of each body, so
//!    only spatially adjacent triangle pairs are tested.
//! 2. **Triangle/triangle intersection** — a complete test: both plane-side interval
//!    overlap (transversal crossings, including the degenerate "the intersection
//!    segment lies on a triangle boundary" case) and the coplanar overlap case.
//! 3. **Volumetric confirmation** — the triangle test alone cannot distinguish a
//!    genuine interpenetration from tangential contact (a block resting on a step also
//!    has triangles whose planes meet). A pair is only reported when the sampled
//!    surface of one body is *strictly inside* the other, and that inside distance is
//!    the reported penetration depth. Contact therefore stays silent (depth 0) while a
//!    1 mm interpenetration reports depth 1 mm.
//! 4. **Whole-body containment** — a body wholly inside another one produces *no*
//!    triangle/triangle intersection at all (its surface never crosses the container's
//!    surface), so it is detected separately: AABB containment plus a ray-parity test
//!    that every sampled point of the inner mesh is inside the outer solid. Such a pair
//!    is reported with `containment = true`, `triangles = 0`, the containment margin as
//!    the depth, and the contained body's *exact* mesh volume as the interference volume.
//! 5. **Minimum distance** — exact triangle-to-triangle minimum distance
//!    (vertex/triangle + edge/edge candidates, zero when the meshes intersect),
//!    branch-and-bound pruned through the two BVHs. This is a face/surface distance,
//!    not a centre or bounding-box distance. A whole-body containment has no surface
//!    intersection, so the surface distance is the wall thickness; the assembly report
//!    reports **zero** clearance for it because the material overlaps.
//! 6. **Structured report** — [`InterferenceReport`] carries
//!    `{interference_volume_mm3, min_distance_mm, pairs:[{a, b, triangles, containment, ...}]}`.
//!
//! Honesty notes (see `docs/evidence/waves/WP-D3/REPORT.md`):
//! * `triangles` counts genuinely intersecting triangle pairs; it is never derived
//!   from bounding-box overlap. It is `0` for a whole-body containment (which has no
//!   surface intersection by definition) — `containment = true` is the evidence there.
//! * The interference volume of a pair is the contained body's exact mesh volume
//!   (divergence theorem) when one body is wholly contained in the other, and a
//!   deterministic stratified sample of the AABB intersection otherwise; `volume_method`
//!   says which, and the sampled value is exact whenever the AABB intersection is itself
//!   fully inside both bodies (as in the plate-overlap duty cases).
//! * The detection of a *thin* interpenetration relies on sampling the surface of the
//!   triangles that actually intersect (vertices + centroid). It is exact for the
//!   acceptance geometries (plates/cubes) but is a sampling criterion for arbitrary
//!   shapes, not a proof that every conceivable sliver is caught.
//! * Bodies without a triangle mesh fall back to a bounding-box result and are marked
//!   `representation = "bbox_only"` instead of being presented as narrow phase.

use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

/// One triangle with world-space vertices in millimetres.
pub type Tri = [[f64; 3]; 3];

/// Distance tolerance for the triangle/triangle predicate (mm). Geometry in this
/// workspace is millimetre-scale; the tolerance only absorbs floating-point round-off
/// on plane distances, it is not a contact allowance (contact rejection uses
/// [`CONTACT_EPS_MM`] on the *volumetric* depth).
const PLANE_EPS_MM: f64 = 1e-7;

/// A pair is only an interference when a sampled surface point of one body lies
/// strictly inside the other by more than this (mm). This is what separates
/// interpenetration from tangential contact.
const CONTACT_EPS_MM: f64 = 1e-6;

/// Upper bound on the number of intersecting triangle pairs counted for one body pair,
/// so that two huge overlapping meshes cannot stall the caller.
const MAX_INTERSECTING_PAIRS: usize = 50_000;

/// Upper bound on the triangles sampled per body when measuring penetration depth.
const MAX_DEPTH_SAMPLES: usize = 4_096;

/// Stratified samples per AABB axis for the interference-volume estimate.
const VOLUME_SAMPLES_PER_AXIS: usize = 16;

/// Maximum triangles per BVH leaf.
const LEAF_SIZE: usize = 4;

fn v3(p: [f64; 3]) -> Vector3<f64> {
    Vector3::new(p[0], p[1], p[2])
}

/// Axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Aabb {
    pub fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }

    pub fn from_tri(t: &Tri) -> Self {
        let mut bb = Self { min: t[0], max: t[0] };
        for p in &t[1..] {
            for (k, value) in p.iter().enumerate() {
                bb.min[k] = bb.min[k].min(*value);
                bb.max[k] = bb.max[k].max(*value);
            }
        }
        bb
    }

    pub fn union(&self, other: &Aabb) -> Aabb {
        let mut out = *self;
        for (k, value) in other.min.iter().enumerate() {
            out.min[k] = out.min[k].min(*value);
        }
        for (k, value) in other.max.iter().enumerate() {
            out.max[k] = out.max[k].max(*value);
        }
        out
    }

    pub fn center(&self) -> Vector3<f64> {
        Vector3::new(
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        )
    }

    /// Inclusive overlap test (a shared face/edge counts as overlapping).
    pub fn overlaps(&self, other: &Aabb) -> bool {
        (0..3).all(|k| self.min[k] <= other.max[k] + PLANE_EPS_MM && other.min[k] <= self.max[k] + PLANE_EPS_MM)
    }

    /// Euclidean distance between the two boxes (`0` when they overlap).
    pub fn distance(&self, other: &Aabb) -> f64 {
        let mut sum = 0.0;
        for k in 0..3 {
            let lo = (other.min[k] - self.max[k]).max(self.min[k] - other.max[k]).max(0.0);
            sum += lo * lo;
        }
        sum.sqrt()
    }

    /// Per-axis overlap; negative means separated on that axis.
    pub fn axis_overlap(&self, other: &Aabb) -> [f64; 3] {
        let mut out = [0.0; 3];
        for (k, slot) in out.iter_mut().enumerate() {
            *slot = self.max[k].min(other.max[k]) - self.min[k].max(other.min[k]);
        }
        out
    }

    pub fn intersection(&self, other: &Aabb) -> Option<Aabb> {
        let mut out = Aabb {
            min: [0.0; 3],
            max: [0.0; 3],
        };
        for k in 0..3 {
            out.min[k] = self.min[k].max(other.min[k]);
            out.max[k] = self.max[k].min(other.max[k]);
            if out.max[k] < out.min[k] {
                return None;
            }
        }
        Some(out)
    }

    pub fn volume(&self) -> f64 {
        let mut v = 1.0;
        for k in 0..3 {
            v *= (self.max[k] - self.min[k]).max(0.0);
        }
        v
    }
}

#[derive(Debug, Clone, Copy)]
struct Node {
    bounds: Aabb,
    left: u32,
    right: u32,
    start: u32,
    count: u32,
}

impl Node {
    fn is_leaf(&self) -> bool {
        self.count > 0
    }
}

/// Median-split AABB tree over a triangle list.
#[derive(Debug, Clone)]
pub struct TriBvh {
    tris: Vec<Tri>,
    order: Vec<u32>,
    nodes: Vec<Node>,
}

impl TriBvh {
    pub fn build(tris: &[Tri]) -> Self {
        let mut bvh = TriBvh {
            tris: tris.to_vec(),
            order: (0..tris.len() as u32).collect(),
            nodes: Vec::new(),
        };
        if !tris.is_empty() {
            let hi = tris.len();
            bvh.build_range(0, hi);
        }
        bvh
    }

    pub fn len(&self) -> usize {
        self.tris.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    pub fn triangle(&self, index: u32) -> &Tri {
        &self.tris[index as usize]
    }

    pub fn bounds(&self) -> Aabb {
        if self.nodes.is_empty() {
            Aabb::empty()
        } else {
            self.nodes[0].bounds
        }
    }

    fn build_range(&mut self, lo: usize, hi: usize) -> u32 {
        let mut bounds = Aabb::empty();
        for &idx in &self.order[lo..hi] {
            bounds = bounds.union(&Aabb::from_tri(&self.tris[idx as usize]));
        }
        let node_index = self.nodes.len() as u32;
        if hi - lo <= LEAF_SIZE {
            self.nodes.push(Node {
                bounds,
                left: u32::MAX,
                right: u32::MAX,
                start: lo as u32,
                count: (hi - lo) as u32,
            });
            return node_index;
        }

        let extent = [
            bounds.max[0] - bounds.min[0],
            bounds.max[1] - bounds.min[1],
            bounds.max[2] - bounds.min[2],
        ];
        let axis = (0..3)
            .max_by(|&a, &b| extent[a].partial_cmp(&extent[b]).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or(0);
        let mid = lo + (hi - lo) / 2;
        let tris = &self.tris;
        self.order[lo..hi].select_nth_unstable_by(mid - lo, |&a, &b| {
            let ca = triangle_centroid(&tris[a as usize])[axis];
            let cb = triangle_centroid(&tris[b as usize])[axis];
            ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
        });

        // Reserve this node before recursing so the parent index is stable.
        self.nodes.push(Node {
            bounds,
            left: u32::MAX,
            right: u32::MAX,
            start: 0,
            count: 0,
        });
        let left = self.build_range(lo, mid);
        let right = self.build_range(mid, hi);
        self.nodes[node_index as usize].left = left;
        self.nodes[node_index as usize].right = right;
        node_index
    }

    /// Exact unsigned distance from `pt` to the nearest stored triangle.
    pub fn unsigned_distance(&self, pt: Vector3<f64>) -> f64 {
        if self.nodes.is_empty() {
            return f64::INFINITY;
        }
        let mut best_sq = f64::INFINITY;
        let mut stack = vec![0u32];
        while let Some(index) = stack.pop() {
            let node = &self.nodes[index as usize];
            if aabb_distance_sq(&node.bounds, pt) >= best_sq {
                continue;
            }
            if node.is_leaf() {
                let end = node.start as usize + node.count as usize;
                for slot in node.start as usize..end {
                    let tri = &self.tris[self.order[slot] as usize];
                    let d_sq = point_tri_distance_sq(pt, tri);
                    if d_sq < best_sq {
                        best_sq = d_sq;
                    }
                }
            } else {
                stack.push(node.left);
                stack.push(node.right);
            }
        }
        best_sq.sqrt()
    }

    /// True when `pt` is inside the closed triangle mesh by ray parity.
    pub fn is_inside(&self, pt: Vector3<f64>) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        self.ray_crossings(pt) % 2 == 1
    }

    fn ray_crossings(&self, origin: Vector3<f64>) -> usize {
        // Deterministic, non-axis-aligned direction: components are incommensurable
        // with axis-aligned CAD geometry so the ray does not graze shared edges.
        let dir = Vector3::new(0.312_529_1, 0.540_237_7, 0.781_831_4).normalize();
        let mut hits: Vec<f64> = Vec::new();
        let mut stack = vec![0u32];
        while let Some(index) = stack.pop() {
            let node = &self.nodes[index as usize];
            if !ray_hits_box(&node.bounds, origin, dir) {
                continue;
            }
            if node.is_leaf() {
                let end = node.start as usize + node.count as usize;
                for slot in node.start as usize..end {
                    let tri = &self.tris[self.order[slot] as usize];
                    if let Some(t) = ray_tri_parameter(origin, dir, tri) {
                        hits.push(t);
                    }
                }
            } else {
                stack.push(node.left);
                stack.push(node.right);
            }
        }
        if hits.is_empty() {
            return 0;
        }
        hits.sort_by(|a, b| a.total_cmp(b));
        // Weld double hits on shared edges/vertices so a crossing through an edge is
        // counted once.
        let mut unique = 0usize;
        let mut previous = f64::NEG_INFINITY;
        for t in hits {
            let scale = 1.0 + t.abs();
            if t - previous > 1e-9 * scale {
                unique += 1;
                previous = t;
            }
        }
        unique
    }

    /// Signed distance to the closed mesh: negative inside, positive outside.
    /// A point exactly on the surface reports `0`.
    pub fn signed_distance(&self, pt: Vector3<f64>) -> f64 {
        let d = self.unsigned_distance(pt);
        if d <= CONTACT_EPS_MM {
            return d;
        }
        if self.is_inside(pt) {
            -d
        } else {
            d
        }
    }
}

fn triangle_centroid(t: &Tri) -> [f64; 3] {
    [
        (t[0][0] + t[1][0] + t[2][0]) / 3.0,
        (t[0][1] + t[1][1] + t[2][1]) / 3.0,
        (t[0][2] + t[1][2] + t[2][2]) / 3.0,
    ]
}

fn aabb_distance_sq(b: &Aabb, p: Vector3<f64>) -> f64 {
    let mut sum = 0.0;
    for (k, value) in [p.x, p.y, p.z].into_iter().enumerate() {
        let lo = b.min[k];
        let hi = b.max[k];
        let d = if value < lo {
            lo - value
        } else if value > hi {
            value - hi
        } else {
            0.0
        };
        sum += d * d;
    }
    sum
}

fn ray_hits_box(b: &Aabb, origin: Vector3<f64>, dir: Vector3<f64>) -> bool {
    let mut tmin = f64::NEG_INFINITY;
    let mut tmax = f64::INFINITY;
    for k in 0..3 {
        let o = origin[k];
        let d = dir[k];
        if d.abs() < 1e-15 {
            if o < b.min[k] || o > b.max[k] {
                return false;
            }
            continue;
        }
        let inv = 1.0 / d;
        let mut t1 = (b.min[k] - o) * inv;
        let mut t2 = (b.max[k] - o) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        tmin = tmin.max(t1);
        tmax = tmax.min(t2);
        if tmin > tmax {
            return false;
        }
    }
    tmax >= 0.0
}

fn ray_tri_parameter(origin: Vector3<f64>, dir: Vector3<f64>, tri: &Tri) -> Option<f64> {
    let a = v3(tri[0]);
    let e1 = v3(tri[1]) - a;
    let e2 = v3(tri[2]) - a;
    let h = dir.cross(&e2);
    let det = e1.dot(&h);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv_det = 1.0 / det;
    let s = origin - a;
    let u = inv_det * s.dot(&h);
    if !(-1e-12..=1.0 + 1e-12).contains(&u) {
        return None;
    }
    let q = s.cross(&e1);
    let v = inv_det * dir.dot(&q);
    if v < -1e-12 || u + v > 1.0 + 1e-12 {
        return None;
    }
    let t = inv_det * e2.dot(&q);
    if t > 1e-9 {
        Some(t)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Point / segment / triangle distances
// ---------------------------------------------------------------------------

/// Squared distance from a point to a triangle (Ericson, *Real-Time Collision
/// Detection*, closest-point-on-triangle).
pub fn point_tri_distance_sq(p: Vector3<f64>, tri: &Tri) -> f64 {
    let a = v3(tri[0]);
    let b = v3(tri[1]);
    let c = v3(tri[2]);
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(&ap);
    let d2 = ac.dot(&ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.norm_squared();
    }
    let bp = p - b;
    let d3 = ab.dot(&bp);
    let d4 = ac.dot(&bp);
    if d3 >= 0.0 && d4 <= d3 {
        return bp.norm_squared();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let closest = a + ab * v;
        return (p - closest).norm_squared();
    }
    let cp = p - c;
    let d5 = ab.dot(&cp);
    let d6 = ac.dot(&cp);
    if d6 >= 0.0 && d5 <= d6 {
        return cp.norm_squared();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let closest = a + ac * w;
        return (p - closest).norm_squared();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let closest = b + (c - b) * w;
        return (p - closest).norm_squared();
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let closest = a + ab * v + ac * w;
    (p - closest).norm_squared()
}

fn segment_segment_distance_sq(p1: Vector3<f64>, q1: Vector3<f64>, p2: Vector3<f64>, q2: Vector3<f64>) -> f64 {
    // Closest points between two segments (Ericson §5.1.9), including the
    // degenerate parallel case.
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.norm_squared();
    let e = d2.norm_squared();
    let f = d2.dot(&r);
    let (mut s, mut t);
    if a <= 1e-30 && e <= 1e-30 {
        return r.norm_squared();
    }
    if a <= 1e-30 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(&r);
        if e <= 1e-30 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(&d2);
            let denom = a * e - b * b;
            if denom.abs() > 1e-30 {
                s = ((b * f - c * e) / denom).clamp(0.0, 1.0);
            } else {
                s = 0.0;
            }
            t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
        }
    }
    let c1 = p1 + d1 * s;
    let c2 = p2 + d2 * t;
    (c1 - c2).norm_squared()
}

// ---------------------------------------------------------------------------
// Triangle / triangle predicate
// ---------------------------------------------------------------------------

fn tri_normal(tri: &Tri) -> Option<Vector3<f64>> {
    let n = (v3(tri[1]) - v3(tri[0])).cross(&(v3(tri[2]) - v3(tri[0])));
    let norm = n.norm();
    if norm <= 1e-14 {
        None
    } else {
        Some(n / norm)
    }
}

fn signed_plane_distance(tri: &Tri, plane_normal: Vector3<f64>, plane_point: Vector3<f64>) -> [f64; 3] {
    let mut out = [0.0; 3];
    for (k, p) in tri.iter().enumerate() {
        out[k] = plane_normal.dot(&(v3(*p) - plane_point));
    }
    out
}

/// Collect the points where a triangle meets a plane. Returns up to two distinct
/// points; `None` when the triangle does not cross or only touches the plane at a
/// single point (point contact is not an interpenetration).
fn triangle_plane_segment(
    tri: &Tri,
    normal: Vector3<f64>,
    point: Vector3<f64>,
) -> Option<(Vector3<f64>, Vector3<f64>)> {
    let v = [v3(tri[0]), v3(tri[1]), v3(tri[2])];
    let d = signed_plane_distance(tri, normal, point);
    let mut on_plane: Vec<Vector3<f64>> = Vec::new();
    for k in 0..3 {
        if d[k].abs() <= PLANE_EPS_MM {
            on_plane.push(v[k]);
        }
    }
    if on_plane.len() >= 2 {
        // An edge (or two vertices) lies in the plane: that is the intersection segment.
    } else {
        for k in 0..3 {
            let next = (k + 1) % 3;
            let (dk, dn) = (d[k], d[next]);
            if (dk > PLANE_EPS_MM && dn < -PLANE_EPS_MM) || (dk < -PLANE_EPS_MM && dn > PLANE_EPS_MM) {
                let t = dk / (dk - dn);
                on_plane.push(v[k] + (v[next] - v[k]) * t);
            }
        }
    }
    if on_plane.len() < 2 {
        return None;
    }
    // Keep the two extreme points along the line, discard float duplicates.
    let mut best = (on_plane[0], on_plane[0]);
    let mut best_d = -1.0;
    for i in 0..on_plane.len() {
        for j in (i + 1)..on_plane.len() {
            let dist = (on_plane[i] - on_plane[j]).norm();
            if dist > best_d {
                best_d = dist;
                best = (on_plane[i], on_plane[j]);
            }
        }
    }
    if best_d <= PLANE_EPS_MM {
        return None;
    }
    Some(best)
}

fn interval_on_line(a: Vector3<f64>, b: Vector3<f64>, dir: Vector3<f64>) -> (f64, f64) {
    let ta = dir.dot(&a);
    let tb = dir.dot(&b);
    if ta <= tb {
        (ta, tb)
    } else {
        (tb, ta)
    }
}

/// 2D overlap of two coplanar triangles, projected onto the plane orthogonal to
/// `normal` (dominant axis drop).
fn coplanar_2d_overlap(a: &Tri, b: &Tri, normal: Vector3<f64>) -> bool {
    let axis = {
        let abs = [normal.x.abs(), normal.y.abs(), normal.z.abs()];
        let mut axis = 0;
        for k in 1..3 {
            if abs[k] > abs[axis] {
                axis = k;
            }
        }
        axis
    };
    let project = |p: &[f64; 3]| -> [f64; 2] {
        match axis {
            0 => [p[1], p[2]],
            1 => [p[0], p[2]],
            _ => [p[0], p[1]],
        }
    };
    let pa: Vec<[f64; 2]> = a.iter().map(project).collect();
    let pb: Vec<[f64; 2]> = b.iter().map(project).collect();

    let cross = |o: [f64; 2], p: [f64; 2], q: [f64; 2]| -> f64 {
        (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
    };
    let segments_intersect = |p1: [f64; 2], p2: [f64; 2], q1: [f64; 2], q2: [f64; 2]| -> bool {
        let d1 = cross(q1, q2, p1);
        let d2 = cross(q1, q2, p2);
        let d3 = cross(p1, p2, q1);
        let d4 = cross(p1, p2, q2);
        ((d1 > PLANE_EPS_MM && d2 < -PLANE_EPS_MM) || (d1 < -PLANE_EPS_MM && d2 > PLANE_EPS_MM))
            && ((d3 > PLANE_EPS_MM && d4 < -PLANE_EPS_MM) || (d3 < -PLANE_EPS_MM && d4 > PLANE_EPS_MM))
    };
    let point_in_tri = |p: [f64; 2], t: &[[f64; 2]; 3]| -> bool {
        let d0 = cross(t[0], t[1], p);
        let d1 = cross(t[1], t[2], p);
        let d2 = cross(t[2], t[0], p);
        let has_neg = d0 < -PLANE_EPS_MM || d1 < -PLANE_EPS_MM || d2 < -PLANE_EPS_MM;
        let has_pos = d0 > PLANE_EPS_MM || d1 > PLANE_EPS_MM || d2 > PLANE_EPS_MM;
        !(has_neg && has_pos)
    };

    let ta = [pa[0], pa[1], pa[2]];
    let tb = [pb[0], pb[1], pb[2]];
    for i in 0..3 {
        for j in 0..3 {
            if segments_intersect(ta[i], ta[(i + 1) % 3], tb[j], tb[(j + 1) % 3]) {
                return true;
            }
        }
    }
    point_in_tri(ta[0], &tb) || point_in_tri(tb[0], &ta)
}

/// Complete triangle/triangle intersection test.
///
/// Returns `true` when the two closed triangles share more than a single point:
/// transversal crossings (including cases where the crossing segment lies on an
/// edge of one triangle) and coplanar overlaps both count. Single-point contact is
/// deliberately not an intersection here — the volumetric confirmation in
/// [`meshes_interfere`] is what decides interpenetration.
pub fn tri_tri_intersect(a: &Tri, b: &Tri) -> bool {
    let (Some(na), Some(nb)) = (tri_normal(a), tri_normal(b)) else {
        return false;
    };
    let pa = v3(a[0]);
    let pb = v3(b[0]);

    let db = signed_plane_distance(b, na, pa);
    let all_above = db.iter().all(|d| *d > PLANE_EPS_MM);
    let all_below = db.iter().all(|d| *d < -PLANE_EPS_MM);
    if all_above || all_below {
        return false;
    }
    let da = signed_plane_distance(a, nb, pb);
    let all_above = da.iter().all(|d| *d > PLANE_EPS_MM);
    let all_below = da.iter().all(|d| *d < -PLANE_EPS_MM);
    if all_above || all_below {
        return false;
    }

    let coplanar = db.iter().all(|d| d.abs() <= PLANE_EPS_MM) && da.iter().all(|d| d.abs() <= PLANE_EPS_MM);
    if coplanar {
        return coplanar_2d_overlap(a, b, na);
    }

    // Transversal case: clip both triangles against the other's plane and compare
    // the resulting segments along the planes' intersection line.
    let line_dir = na.cross(&nb);
    if line_dir.norm() <= 1e-12 {
        // Parallel planes that are not coplanar cannot intersect.
        return false;
    }
    let dir = line_dir.normalize();
    let (Some(seg_a), Some(seg_b)) = (triangle_plane_segment(a, nb, pb), triangle_plane_segment(b, na, pa)) else {
        return false;
    };
    let (a_lo, a_hi) = interval_on_line(seg_a.0, seg_a.1, dir);
    let (b_lo, b_hi) = interval_on_line(seg_b.0, seg_b.1, dir);
    let tol = 1e-7 * (1.0 + a_hi.abs().max(b_hi.abs()));
    a_lo <= b_hi + tol && b_lo <= a_hi + tol
}

/// Exact minimum distance between two triangles; `0.0` when they intersect.
pub fn tri_tri_distance(a: &Tri, b: &Tri) -> f64 {
    if tri_tri_intersect(a, b) {
        return 0.0;
    }
    let mut best_sq = f64::INFINITY;
    for vertex in a.iter() {
        let d = point_tri_distance_sq(v3(*vertex), b);
        if d < best_sq {
            best_sq = d;
        }
    }
    for vertex in b.iter() {
        let d = point_tri_distance_sq(v3(*vertex), a);
        if d < best_sq {
            best_sq = d;
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let d = segment_segment_distance_sq(v3(a[i]), v3(a[(i + 1) % 3]), v3(b[j]), v3(b[(j + 1) % 3]));
            if d < best_sq {
                best_sq = d;
            }
        }
    }
    best_sq.sqrt()
}

// ---------------------------------------------------------------------------
// Mesh-level queries
// ---------------------------------------------------------------------------

/// Number of intersecting triangle pairs plus the triangles that participate in
/// them (the surface region where the two bodies meet).
struct TriangleContacts {
    pairs: usize,
    tris_a: Vec<u32>,
    tris_b: Vec<u32>,
    capped: bool,
}

fn collect_contacts(ba: &TriBvh, bb: &TriBvh) -> TriangleContacts {
    let mut contacts = TriangleContacts {
        pairs: 0,
        tris_a: Vec::new(),
        tris_b: Vec::new(),
        capped: false,
    };
    if ba.is_empty() || bb.is_empty() {
        return contacts;
    }
    let mut mark_a = vec![false; ba.len()];
    let mut mark_b = vec![false; bb.len()];
    let mut stack: Vec<(u32, u32)> = vec![(0, 0)];
    while let Some((ia, ib)) = stack.pop() {
        let na = &ba.nodes[ia as usize];
        let nb = &bb.nodes[ib as usize];
        if !na.bounds.overlaps(&nb.bounds) {
            continue;
        }
        match (na.is_leaf(), nb.is_leaf()) {
            (true, true) => {
                let a_end = na.start as usize + na.count as usize;
                let b_end = nb.start as usize + nb.count as usize;
                for slot_a in na.start as usize..a_end {
                    let index_a = ba.order[slot_a];
                    let tri_a = ba.triangle(index_a);
                    for slot_b in nb.start as usize..b_end {
                        let index_b = bb.order[slot_b];
                        if !Aabb::from_tri(tri_a).overlaps(&Aabb::from_tri(bb.triangle(index_b))) {
                            continue;
                        }
                        if tri_tri_intersect(tri_a, bb.triangle(index_b)) {
                            contacts.pairs += 1;
                            mark_a[index_a as usize] = true;
                            mark_b[index_b as usize] = true;
                            if contacts.pairs >= MAX_INTERSECTING_PAIRS {
                                contacts.capped = true;
                                break;
                            }
                        }
                    }
                    if contacts.capped {
                        break;
                    }
                }
            }
            (true, false) => {
                stack.push((ia, nb.left));
                stack.push((ia, nb.right));
            }
            (false, true) => {
                stack.push((na.left, ib));
                stack.push((na.right, ib));
            }
            (false, false) => {
                stack.push((na.left, nb.left));
                stack.push((na.left, nb.right));
                stack.push((na.right, nb.left));
                stack.push((na.right, nb.right));
            }
        }
        if contacts.capped {
            break;
        }
    }
    contacts.tris_a = (0..mark_a.len() as u32).filter(|&i| mark_a[i as usize]).collect();
    contacts.tris_b = (0..mark_b.len() as u32).filter(|&i| mark_b[i as usize]).collect();
    contacts
}

fn triangle_samples(tri: &Tri) -> [Vector3<f64>; 4] {
    let a = v3(tri[0]);
    let b = v3(tri[1]);
    let c = v3(tri[2]);
    [a, b, c, (a + b + c) / 3.0]
}

/// Deepest sampled point of `from`'s surface that lies strictly inside the solid
/// `into`; the returned distance is the distance from that point to `into`'s surface.
fn deepest_penetration(from: &TriBvh, into: &TriBvh, candidate_tris: &[u32]) -> f64 {
    if candidate_tris.is_empty() {
        return 0.0;
    }
    let stride = (candidate_tris.len() / MAX_DEPTH_SAMPLES).max(1);
    let mut depth = 0.0_f64;
    for &index in candidate_tris.iter().step_by(stride) {
        for sample in triangle_samples(from.triangle(index)) {
            let signed = into.signed_distance(sample);
            if signed < -CONTACT_EPS_MM {
                depth = depth.max(-signed);
            }
            if depth > 1e6 {
                return depth;
            }
        }
    }
    depth
}

/// Signed volume of a closed triangle mesh by the divergence theorem.
pub fn mesh_volume(tris: &[Tri]) -> f64 {
    let mut sum = 0.0;
    for tri in tris {
        let a = v3(tri[0]);
        let b = v3(tri[1]);
        let c = v3(tri[2]);
        sum += a.dot(&b.cross(&c));
    }
    (sum / 6.0).abs()
}

fn sample_intersection_volume(ba: &TriBvh, bb: &TriBvh) -> f64 {
    let Some(overlap_box) = ba.bounds().intersection(&bb.bounds()) else {
        return 0.0;
    };
    let n = VOLUME_SAMPLES_PER_AXIS;
    let mut inside = 0usize;
    let mut total = 0usize;
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let p = Vector3::new(
                    overlap_box.min[0] + (overlap_box.max[0] - overlap_box.min[0]) * (i as f64 + 0.5) / n as f64,
                    overlap_box.min[1] + (overlap_box.max[1] - overlap_box.min[1]) * (j as f64 + 0.5) / n as f64,
                    overlap_box.min[2] + (overlap_box.max[2] - overlap_box.min[2]) * (k as f64 + 0.5) / n as f64,
                );
                total += 1;
                if ba.is_inside(p) && bb.is_inside(p) {
                    inside += 1;
                }
            }
        }
    }
    overlap_box.volume() * inside as f64 / total.max(1) as f64
}

fn aabb_contains(outer: &Aabb, inner: &Aabb) -> bool {
    (0..3).all(|k| inner.min[k] >= outer.min[k] - PLANE_EPS_MM && inner.max[k] <= outer.max[k] + PLANE_EPS_MM)
}

/// True when every sampled point of `inner`'s surface lies inside `outer`.
///
/// Sampling limitation (stated, not hidden): this is a *sampling* criterion — up to
/// [`MAX_DEPTH_SAMPLES`] triangles of the inner mesh are visited with a deterministic
/// stride and each contributes its 3 vertices + centroid; inside-ness is the fixed-
/// direction ray-parity test with parameter welding. A large or pathological mesh (a
/// thin protrusion carried by an unsampled triangle, a ray grazing a feature, extreme
/// coordinates) could in principle be mis-classified. The acceptance suite covers
/// boxes, concave L-shapes, hollow shells, rotated bodies and a 1e5 mm translation with
/// no false containment, but this is not an exhaustive proof.
fn mesh_contained(inner: &TriBvh, outer: &TriBvh) -> bool {
    if inner.is_empty() || outer.is_empty() {
        return false;
    }
    let stride = (inner.len() / MAX_DEPTH_SAMPLES).max(1);
    for index in (0..inner.len()).step_by(stride) {
        for sample in triangle_samples(inner.triangle(index as u32)) {
            if !outer.is_inside(sample) {
                return false;
            }
        }
    }
    true
}

/// How deeply the inner AABB sits inside the outer AABB (>= 0).
fn containment_margin(outer: &Aabb, inner: &Aabb) -> f64 {
    (0..3)
        .map(|k| (inner.min[k] - outer.min[k]).min(outer.max[k] - inner.max[k]))
        .fold(f64::INFINITY, f64::min)
        .max(0.0)
}

/// Whole-body containment probe: `Some((containment_margin_mm, exact_inner_volume_mm3))`
/// when one closed mesh lies entirely inside the other.
///
/// Containment produces no triangle/triangle intersection at all — the inner surface
/// never crosses the outer surface — so it has to be detected separately from the
/// surface narrow phase. The margin is measured on the world AABBs (the same value
/// `mates.rs` reports as the containment clash depth) and the volume is the contained
/// body's exact mesh volume (divergence theorem), because the overlap region is the
/// whole inner body.
fn containment_metrics(ba: &TriBvh, bb: &TriBvh) -> Option<(f64, f64)> {
    let (box_a, box_b) = (ba.bounds(), bb.bounds());
    if aabb_contains(&box_a, &box_b) && mesh_contained(bb, ba) {
        return Some((containment_margin(&box_a, &box_b), mesh_volume(&bb.tris)));
    }
    if aabb_contains(&box_b, &box_a) && mesh_contained(ba, bb) {
        return Some((containment_margin(&box_b, &box_a), mesh_volume(&ba.tris)));
    }
    None
}

/// Narrow-phase evaluation of one body pair.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairEvaluation {
    /// Number of genuinely intersecting triangle pairs.
    pub triangles: usize,
    /// True when the triangle-pair scan hit [`MAX_INTERSECTING_PAIRS`].
    pub triangles_capped: bool,
    /// True when one body lies wholly inside the other. Containment produces no
    /// surface intersection at all (`triangles == 0`); the volume is then the exact
    /// inner mesh volume and the depth is the containment margin.
    pub containment: bool,
    /// Deepest sampled surface point of one body found strictly inside the other (mm).
    /// For a containment this is the containment margin (the smallest distance from
    /// the contained body's bounding box to the container's bounding box).
    pub penetration_depth_mm: f64,
    /// Interference-volume estimate (mm^3).
    pub interference_volume_mm3: f64,
    pub volume_method: String,
}

/// Evaluate a body pair given already built BVHs. Returns `None` when the bodies do
/// not interpenetrate (separated, or only in tangential contact).
pub fn evaluate_pair_bvh(ba: &TriBvh, bb: &TriBvh) -> Option<PairEvaluation> {
    if ba.is_empty() || bb.is_empty() {
        return None;
    }
    let contacts = collect_contacts(ba, bb);
    if contacts.pairs == 0 {
        // No surface intersection: either the bodies are separated/contacting, or one
        // body lies wholly inside the other. Containment is still material overlap and
        // used to be dropped here silently (review blocker B1).
        //
        // NOTE (containment vs. contact): a body that is wholly inside *and* shares a
        // face/edge/corner with the container surface does have triangle contacts, so it
        // is reported by the surface branch below with `containment = false`. That is
        // deliberate: `containment = true` means "material overlap without any surface
        // intersection". The volume stays correct in both paths (the surface branch's
        // AABB-intersection sample equals the inner body volume when the inner body is
        // the whole AABB intersection), see the acceptance test
        // `contained_but_touching_is_reported_through_the_surface_branch`.
        let (depth, volume) = containment_metrics(ba, bb)?;
        return Some(PairEvaluation {
            triangles: 0,
            triangles_capped: false,
            containment: true,
            penetration_depth_mm: depth,
            interference_volume_mm3: volume,
            volume_method: "exact_inner_mesh_volume".to_string(),
        });
    }
    let depth = deepest_penetration(ba, bb, &contacts.tris_a).max(deepest_penetration(bb, ba, &contacts.tris_b));
    if depth <= CONTACT_EPS_MM {
        return None;
    }
    Some(PairEvaluation {
        triangles: contacts.pairs,
        triangles_capped: contacts.capped,
        containment: false,
        penetration_depth_mm: depth,
        interference_volume_mm3: sample_intersection_volume(ba, bb),
        volume_method: "stratified_aabb_sample".to_string(),
    })
}

/// Evaluate a body pair from raw triangle lists.
pub fn evaluate_pair(a: &[Tri], b: &[Tri]) -> Option<PairEvaluation> {
    evaluate_pair_bvh(&TriBvh::build(a), &TriBvh::build(b))
}

/// True when the two closed triangle meshes interpenetrate (volumetric overlap,
/// tangential contact excluded).
pub fn meshes_interfere(a: &[Tri], b: &[Tri]) -> bool {
    evaluate_pair(a, b).is_some()
}

/// Exact minimum distance between two triangle meshes (`0.0` when their surfaces
/// intersect).
///
/// Note this is a *surface* distance: for a whole-body containment the surfaces do not
/// intersect and the value is the wall thickness. The assembly-level
/// [`interference_report`] reports zero clearance for a contained pair because the
/// material overlaps; use [`evaluate_pair`] to see the `containment` flag.
pub fn mesh_min_distance_bvh(ba: &TriBvh, bb: &TriBvh) -> f64 {
    if ba.is_empty() || bb.is_empty() {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    let mut stack: Vec<(u32, u32)> = vec![(0, 0)];
    while let Some((ia, ib)) = stack.pop() {
        let na = &ba.nodes[ia as usize];
        let nb = &bb.nodes[ib as usize];
        if na.bounds.distance(&nb.bounds) >= best {
            continue;
        }
        match (na.is_leaf(), nb.is_leaf()) {
            (true, true) => {
                let a_end = na.start as usize + na.count as usize;
                let b_end = nb.start as usize + nb.count as usize;
                for slot_a in na.start as usize..a_end {
                    let tri_a = ba.triangle(ba.order[slot_a]);
                    for slot_b in nb.start as usize..b_end {
                        let d = tri_tri_distance(tri_a, bb.triangle(bb.order[slot_b]));
                        if d < best {
                            best = d;
                        }
                    }
                }
            }
            (true, false) => {
                // Visit the closer child first so the bound tightens sooner.
                let (l, r) = (nb.left, nb.right);
                if ba.nodes[ia as usize].bounds.distance(&bb.nodes[l as usize].bounds)
                    <= ba.nodes[ia as usize].bounds.distance(&bb.nodes[r as usize].bounds)
                {
                    stack.push((ia, r));
                    stack.push((ia, l));
                } else {
                    stack.push((ia, l));
                    stack.push((ia, r));
                }
            }
            (false, true) => {
                let (l, r) = (na.left, na.right);
                if bb.nodes[ib as usize].bounds.distance(&ba.nodes[l as usize].bounds)
                    <= bb.nodes[ib as usize].bounds.distance(&ba.nodes[r as usize].bounds)
                {
                    stack.push((r, ib));
                    stack.push((l, ib));
                } else {
                    stack.push((l, ib));
                    stack.push((r, ib));
                }
            }
            (false, false) => {
                stack.push((na.left, nb.left));
                stack.push((na.left, nb.right));
                stack.push((na.right, nb.left));
                stack.push((na.right, nb.right));
            }
        }
    }
    best
}

/// Exact minimum distance between two triangle meshes (`0.0` when they intersect).
pub fn mesh_min_distance(a: &[Tri], b: &[Tri]) -> f64 {
    mesh_min_distance_bvh(&TriBvh::build(a), &TriBvh::build(b))
}

// ---------------------------------------------------------------------------
// Structured assembly-level report
// ---------------------------------------------------------------------------

/// One body in an interference query: name, world-space triangle mesh and world AABB.
#[derive(Debug, Clone)]
pub struct PartMesh {
    pub name: String,
    pub triangles: Vec<Tri>,
    /// World-space AABB (used when the body carries no triangle mesh, and for the
    /// bounding-box broad phase).
    pub bounds: Aabb,
}

impl PartMesh {
    pub fn new(name: impl Into<String>, triangles: Vec<Tri>, bounds: Aabb) -> Self {
        Self {
            name: name.into(),
            triangles,
            bounds,
        }
    }

    fn mesh_bounds(&self) -> Aabb {
        if self.triangles.is_empty() {
            return self.bounds;
        }
        let mut bb = Aabb::empty();
        for tri in &self.triangles {
            bb = bb.union(&Aabb::from_tri(tri));
        }
        bb
    }
}

/// One interfering body pair in an [`InterferenceReport`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterferencePair {
    pub a: String,
    pub b: String,
    /// Intersecting triangle pairs found by the narrow phase (0 for `bbox_only` and
    /// for whole-body containment, where no surfaces intersect at all).
    pub triangles: usize,
    /// True when the triangle scan was capped (typo-scale overlaps only).
    pub triangles_capped: bool,
    /// True when one body lies wholly inside the other (material overlap without any
    /// surface intersection). The volume is then the exact inner mesh volume.
    #[serde(default)]
    pub containment: bool,
    /// Bounding-box penetration along the least overlapping axis (mm). This is an
    /// upper bound and is never the sole basis of the detection.
    pub aabb_overlap_mm: f64,
    /// Mesh penetration depth: deepest surface point of one body inside the other (mm);
    /// for a containment, the containment margin.
    pub penetration_depth_mm: f64,
    pub interference_volume_mm3: f64,
    pub volume_method: String,
    /// `"triangle_mesh"` for narrow-phase results, `"bbox_only"` when a body has no
    /// mesh (the historical fallback, labelled instead of silently trusted).
    pub representation: String,
}

/// Structured interference / clearance result for an assembly.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterferenceReport {
    /// Sum of the per-pair interference volumes (mm^3).
    pub interference_volume_mm3: f64,
    /// Exact triangle-level minimum gap over every body pair (mm); `0.0` when any
    /// pair interferes; `None` when there is no pair to measure.
    pub min_distance_mm: Option<f64>,
    /// Names of the closest pair (absent when the assembly has fewer than two bodies).
    pub min_distance_pair: Option<[String; 2]>,
    /// Every interfering pair, ordered by pair index. A pair is included when its
    /// surfaces interpenetrate *or* when one body is wholly contained in the other.
    pub pairs: Vec<InterferencePair>,
    /// Total intersecting triangle pairs counted over all body pairs.
    pub triangle_pairs: usize,
    /// `"exact_triangle_mesh"` when every body carried a mesh, otherwise
    /// `"partial_bbox_fallback"` (degraded, stated explicitly).
    pub distance_accuracy: String,
    pub method: String,
}

impl InterferenceReport {
    /// Minimum gap in mm, or `f64::INFINITY` when the assembly has no body pair.
    pub fn min_distance_or_infinity(&self) -> f64 {
        self.min_distance_mm.unwrap_or(f64::INFINITY)
    }
}

/// Run the narrow phase over every body pair.
pub fn interference_report(parts: &[PartMesh]) -> InterferenceReport {
    let bvhs: Vec<TriBvh> = parts.iter().map(|p| TriBvh::build(&p.triangles)).collect();
    let bounds: Vec<Aabb> = parts.iter().map(|p| p.mesh_bounds()).collect();
    let mut pairs: Vec<InterferencePair> = Vec::new();
    let mut min_distance = f64::INFINITY;
    let mut min_pair: Option<[String; 2]> = None;
    let mut triangle_pairs = 0usize;
    let mut all_meshes = parts.iter().all(|p| !p.triangles.is_empty());

    for i in 0..parts.len() {
        for j in (i + 1)..parts.len() {
            let overlap = bounds[i].axis_overlap(&bounds[j]);
            let min_pen = overlap.iter().copied().fold(f64::INFINITY, f64::min);
            let broad_phase = min_pen >= 0.0;

            if bvhs[i].is_empty() || bvhs[j].is_empty() {
                all_meshes = false;
                // Bounding-box fallback: reported as such, never as precise interference.
                if broad_phase && min_pen > CONTACT_EPS_MM {
                    let aabb_volume = bounds[i].intersection(&bounds[j]).map(|b| b.volume()).unwrap_or(0.0);
                    pairs.push(InterferencePair {
                        a: parts[i].name.clone(),
                        b: parts[j].name.clone(),
                        triangles: 0,
                        triangles_capped: false,
                        containment: false,
                        aabb_overlap_mm: min_pen,
                        penetration_depth_mm: min_pen,
                        interference_volume_mm3: aabb_volume,
                        volume_method: "bbox_intersection".to_string(),
                        representation: "bbox_only".to_string(),
                    });
                }
                let distance = bounds[i].distance(&bounds[j]);
                if distance < min_distance {
                    min_distance = distance;
                    min_pair = Some([parts[i].name.clone(), parts[j].name.clone()]);
                }
                continue;
            }

            // Evaluate interference first: an interfering pair (including a whole-body
            // containment, where the surfaces are 25 mm apart) has zero clearance, so the
            // surface-to-surface distance must not be used for its min_distance entry.
            let evaluation = evaluate_pair_bvh(&bvhs[i], &bvhs[j]);
            let distance = if evaluation.is_some() {
                0.0
            } else {
                mesh_min_distance_bvh(&bvhs[i], &bvhs[j])
            };
            if distance < min_distance {
                min_distance = distance;
                min_pair = Some([parts[i].name.clone(), parts[j].name.clone()]);
            }
            if let Some(evaluation) = evaluation {
                triangle_pairs += evaluation.triangles;
                pairs.push(InterferencePair {
                    a: parts[i].name.clone(),
                    b: parts[j].name.clone(),
                    triangles: evaluation.triangles,
                    triangles_capped: evaluation.triangles_capped,
                    containment: evaluation.containment,
                    aabb_overlap_mm: if min_pen.is_finite() { min_pen } else { 0.0 },
                    penetration_depth_mm: evaluation.penetration_depth_mm,
                    interference_volume_mm3: evaluation.interference_volume_mm3,
                    volume_method: evaluation.volume_method,
                    representation: "triangle_mesh".to_string(),
                });
            }
        }
    }

    // `f64::sum` of an empty iterator is -0.0 on this toolchain; normalise so a
    // clearance-only report prints and serialises `0.0` instead of `-0.0`.
    let mut interference_volume_mm3: f64 = pairs.iter().map(|p| p.interference_volume_mm3).sum();
    if interference_volume_mm3 == 0.0 {
        interference_volume_mm3 = 0.0;
    }

    InterferenceReport {
        interference_volume_mm3,
        min_distance_mm: if min_distance.is_finite() {
            Some(min_distance)
        } else {
            None
        },
        min_distance_pair: min_pair,
        pairs,
        triangle_pairs,
        distance_accuracy: if all_meshes {
            "exact_triangle_mesh".to_string()
        } else {
            "partial_bbox_fallback".to_string()
        },
        method: "bvh_triangle_narrow_phase".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Tri {
        [a, b, c]
    }

    /// Closed triangle mesh of an axis-aligned box, outward wound.
    fn box_mesh(min: [f64; 3], max: [f64; 3]) -> Vec<Tri> {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        let v = [
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ];
        vec![
            [v[0], v[2], v[1]],
            [v[0], v[3], v[2]],
            [v[4], v[5], v[6]],
            [v[4], v[6], v[7]],
            [v[0], v[1], v[5]],
            [v[0], v[5], v[4]],
            [v[1], v[2], v[6]],
            [v[1], v[6], v[5]],
            [v[2], v[3], v[7]],
            [v[2], v[7], v[6]],
            [v[3], v[0], v[4]],
            [v[3], v[4], v[7]],
        ]
    }

    fn part_mesh(name: &str, min: [f64; 3], max: [f64; 3]) -> PartMesh {
        PartMesh::new(name, box_mesh(min, max), Aabb { min, max })
    }

    #[test]
    fn tri_tri_intersect_detects_transversal_crossing() {
        // One triangle horizontal at z=0, one vertical through it -> they cross.
        let a = tri([-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]);
        let b = tri([0.0, -1.0, -1.0], [0.0, -1.0, 1.0], [0.0, 1.0, 0.0]);
        assert!(tri_tri_intersect(&a, &b));
        assert!(tri_tri_intersect(&b, &a), "the predicate must be symmetric");
        assert_eq!(tri_tri_distance(&a, &b), 0.0);
    }

    #[test]
    fn tri_tri_intersect_detects_coplanar_overlap() {
        let a = tri([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]);
        let b = tri([0.5, 0.5, 0.0], [2.5, 0.5, 0.0], [0.5, 2.5, 0.0]);
        assert!(tri_tri_intersect(&a, &b), "overlapping coplanar triangles intersect");

        let c = tri([5.0, 5.0, 0.0], [7.0, 5.0, 0.0], [5.0, 7.0, 0.0]);
        assert!(
            !tri_tri_intersect(&a, &c),
            "disjoint coplanar triangles must not intersect"
        );
    }

    #[test]
    fn tri_tri_intersect_rejects_parallel_separated() {
        let a = tri([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]);
        let b = tri([0.0, 0.0, 1.0], [2.0, 0.0, 1.0], [0.0, 2.0, 1.0]);
        assert!(!tri_tri_intersect(&a, &b));
        assert!((tri_tri_distance(&a, &b) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn tri_tri_intersect_detects_shared_boundary_segment() {
        // The shape that broke the old strict edge-piercing test: the triangles' planes
        // are perpendicular, the intersection segment lies on a boundary edge of one
        // triangle, and no edge strictly pierces the other triangle's interior.
        let a = tri([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 0.0, 10.0]);
        // `b` lies in the plane x = 5 and has the edge (5,0,0)-(5,0,10) on the plane
        // y = 0 of `a`; the two triangles share that whole segment.
        let b = tri([5.0, 0.0, 0.0], [5.0, 0.0, 10.0], [5.0, 10.0, 0.0]);
        assert!(
            tri_tri_intersect(&a, &b),
            "the shared boundary segment is an intersection"
        );
        assert_eq!(tri_tri_distance(&a, &b), 0.0);
        // A triangle that only touches the former at one point is not an intersection.
        let point_contact = tri([5.0, 0.0, 0.0], [5.0, 10.0, 0.0], [5.0, 10.0, 10.0]);
        assert!(
            !tri_tri_intersect(&a, &point_contact),
            "single-point contact is not an intersection"
        );
    }

    #[test]
    fn point_tri_distance_matches_analytic() {
        let t = tri([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]);
        // Above the interior.
        assert!((point_tri_distance_sq(Vector3::new(1.0, 1.0, 5.0), &t).sqrt() - 5.0).abs() < 1e-12);
        // Beyond a vertex.
        assert!((point_tri_distance_sq(Vector3::new(-3.0, -4.0, 0.0), &t).sqrt() - 5.0).abs() < 1e-12);
        // On the edge y = 10 - x.
        assert!(point_tri_distance_sq(Vector3::new(5.0, 5.0, 0.0), &t).sqrt() < 1e-12);
    }

    #[test]
    fn bvh_unsigned_distance_matches_brute_force() {
        let tris: Vec<Tri> = (0..8)
            .map(|i| {
                let x = i as f64 * 3.0;
                tri([x, 0.0, 0.0], [x + 2.0, 0.0, 0.0], [x + 1.0, 2.0, i as f64])
            })
            .collect();
        let bvh = TriBvh::build(&tris);
        for k in 0..20 {
            let p = Vector3::new(k as f64 * 1.1, -1.0 + (k % 3) as f64, 2.0 - k as f64 * 0.2);
            let mut brute = f64::INFINITY;
            for t in &tris {
                brute = brute.min(point_tri_distance_sq(p, t).sqrt());
            }
            let got = bvh.unsigned_distance(p);
            assert!((got - brute).abs() < 1e-9, "bvh {got} vs brute {brute} at {p:?}");
        }
    }

    #[test]
    fn mesh_volume_of_a_unit_cube_is_one() {
        assert!((mesh_volume(&box_mesh([0.0; 3], [1.0; 3])) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn meshes_interfere_distinguishes_contact_from_interpenetration() {
        let a = box_mesh([0.0; 3], [10.0; 3]);
        let touching = box_mesh([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]);
        let overlapping = box_mesh([9.0, 0.0, 0.0], [19.0, 10.0, 10.0]);
        let separated = box_mesh([12.5, 0.0, 0.0], [22.5, 10.0, 10.0]);

        assert!(!meshes_interfere(&a, &touching), "face contact is not interference");
        assert!(
            meshes_interfere(&a, &overlapping),
            "1 mm interpenetration must be interference"
        );
        assert!(!meshes_interfere(&a, &separated));
        assert!((mesh_min_distance(&a, &separated) - 2.5).abs() < 1e-12);
        assert_eq!(mesh_min_distance(&a, &touching), 0.0, "contact distance is zero");
    }

    #[test]
    fn containment_is_reported_with_the_exact_inner_volume() {
        // A wholly contained body has no triangle/triangle intersection at all; the
        // containment branch must still report it (review blocker B1).
        let report = interference_report(&[
            part_mesh("Outer", [0.0; 3], [100.0; 3]),
            part_mesh("Inner", [25.0; 3], [75.0; 3]),
        ]);
        assert_eq!(report.pairs.len(), 1);
        let pair = &report.pairs[0];
        assert!(pair.containment, "containment must be flagged");
        assert_eq!(pair.triangles, 0, "containment has no surface intersection");
        assert_eq!(pair.volume_method, "exact_inner_mesh_volume");
        assert!((pair.interference_volume_mm3 - 125_000.0).abs() < 1.0);
        assert!((pair.penetration_depth_mm - 25.0).abs() < 1e-6);
        assert_eq!(report.min_distance_mm, Some(0.0), "material overlaps => zero clearance");

        // Containment must not fire for separated bodies (10 mm face-to-face gap).
        let separated = interference_report(&[
            part_mesh("A", [0.0; 3], [10.0; 3]),
            part_mesh("B", [20.0, 0.0, 0.0], [30.0, 10.0, 10.0]),
        ]);
        assert!(separated.pairs.is_empty());
        assert_eq!(separated.min_distance_mm, Some(10.0));
    }

    #[test]
    fn interference_volume_is_exact_when_the_aabb_intersection_is_inside_both() {
        // Two 100 x 100 x 10 plates overlapping 1 mm: the AABB intersection is exactly
        // the overlap volume, so the stratified estimate is exact (10,000 mm^3).
        let report = interference_report(&[
            part_mesh("PlateA", [0.0, 0.0, 0.0], [100.0, 100.0, 10.0]),
            part_mesh("PlateB", [0.0, 0.0, 9.0], [100.0, 100.0, 19.0]),
        ]);
        assert_eq!(report.pairs.len(), 1);
        assert_eq!(report.pairs[0].volume_method, "stratified_aabb_sample");
        assert!((report.interference_volume_mm3 - 10_000.0).abs() <= 1.0);
    }
}
