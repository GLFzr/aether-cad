use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, SurfaceTypeTag,
    TessellatedSolidContract,
};
use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use crate::exact_brep::ExactManifoldSolidBRep;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AnalyticalSurface {
    Plane {
        origin: [f64; 3],
        normal: [f64; 3],
    },
    Cylinder {
        origin: [f64; 3],
        axis: [f64; 3],
        radius: f64,
    },
    Cone {
        origin: [f64; 3],
        axis: [f64; 3],
        radius: f64,
        semi_angle_deg: f64,
    },
    Sphere {
        center: [f64; 3],
        radius: f64,
    },
    Torus {
        center: [f64; 3],
        axis: [f64; 3],
        major_radius: f64,
        minor_radius: f64,
    },
    NurbsPatch,
}

impl AnalyticalSurface {
    pub fn kind_tag(&self) -> SurfaceTypeTag {
        match self {
            Self::Plane { .. } => SurfaceTypeTag::Plane,
            Self::Cylinder { .. } => SurfaceTypeTag::Cylinder,
            Self::Cone { .. } => SurfaceTypeTag::Cone,
            Self::Sphere { .. } => SurfaceTypeTag::Sphere,
            Self::Torus { .. } => SurfaceTypeTag::Torus,
            Self::NurbsPatch => SurfaceTypeTag::NurbsFreeform,
        }
    }

    /// The surface normal at `(u, v)` for the parameterisation used by the surface types that
    /// carry one (WP-K7, contract v3.5 D18).
    ///
    /// * `Sphere { center, radius }`: `u` = azimuth about world +Z, `v` = elevation;
    ///   the outward unit normal is `(p - center)/radius`, i.e. exactly radial.
    /// * `Cone { origin, axis, radius, semi_angle_deg }`: `u` = azimuth about `axis`,
    ///   `v` = axial offset from `origin`; the outward unit normal is
    ///   `cos(alpha)*radial - sin(alpha)*axis_unit` with `alpha = semi_angle_deg` in radians.
    /// * `Torus { center, axis, major_radius, minor_radius }`: `u` = angle about `axis`
    ///   (starting from an arbitrary but deterministic reference), `v` = angle about the tube;
    ///   the outward unit normal is `cos(v)*radial + sin(v)*axis_unit`.
    /// * `Cylinder`: `cos(0)*radial` case of the cone convention.
    /// * `Plane`: the stored normal (parameterisation-independent).
    /// * `NurbsPatch`: `None` — a free-form patch has no closed-form normal here, and inventing
    ///   one would be a LIE (the NURBS evaluator owns that channel).
    pub fn normal_at(&self, u: f64, v: f64) -> Option<[f64; 3]> {
        match self {
            Self::Plane { normal, .. } => {
                let n = Vector3::from(*normal);
                Some(
                    if n.norm_squared() > 1e-24 {
                        n.normalize()
                    } else {
                        Vector3::z()
                    }
                    .into(),
                )
            }
            Self::Cylinder { axis, .. } => {
                let ax = unit_or_z(*axis);
                let radial = radial_at(ax, u);
                Some(radial.normalize().into())
            }
            Self::Cone {
                axis, semi_angle_deg, ..
            } => {
                let ax = unit_or_z(*axis);
                let radial = radial_at(ax, u).normalize();
                let a = semi_angle_deg.to_radians();
                Some((radial * a.cos() - ax * a.sin()).normalize().into())
            }
            Self::Sphere { center, radius } => {
                let c = Vector3::from(*center);
                let dir = Vector3::new(u.cos() * v.cos(), u.sin() * v.cos(), v.sin());
                let p = c + dir * *radius;
                Some((p - c).normalize().into())
            }
            Self::Torus { axis, .. } => {
                let ax = unit_or_z(*axis);
                let radial = radial_at(ax, u).normalize();
                Some((radial * v.cos() + ax * v.sin()).normalize().into())
            }
            Self::NurbsPatch => None,
        }
    }

    /// Gaussian curvature `K` (1/mm²) at `(u, v)` where a closed form exists for the parameter
    /// domains documented on [`Self::normal_at`] (WP-K7, contract v3.5 D18).
    ///
    /// * sphere: `1/R²`; cylinder/cone: `0` (developable); plane: `0`;
    /// * torus: `cos(v) / (r*(R + r*cos v))` — positive on the outer half, negative inside the ring;
    /// * `NurbsPatch`: `None` (the NURBS differential evaluator owns that channel).
    pub fn gaussian_curvature_at(&self, _u: f64, v: f64) -> Option<f64> {
        match self {
            Self::Plane { .. } | Self::Cylinder { .. } | Self::Cone { .. } => Some(0.0),
            Self::Sphere { radius, .. } => Some(1.0 / (radius * radius)),
            Self::Torus {
                major_radius,
                minor_radius,
                ..
            } => {
                let denom = minor_radius * (major_radius + minor_radius * v.cos());
                if denom.abs() < 1e-12 {
                    None
                } else {
                    Some(v.cos() / denom)
                }
            }
            Self::NurbsPatch => None,
        }
    }

    /// Principal curvatures `[k_min, k_max]` (1/mm) at `(u, v)` where a closed form exists.
    ///
    /// * sphere: `[1/R, 1/R]`; cylinder: `[0, 1/R]`;
    /// * cone at axial offset `v`: `[0, cos(alpha)/r(v)]` with `r(v) = radius + v*tan(alpha)`;
    /// * torus: `[cos(v)/(R + r*cos v), 1/r]`.
    pub fn principal_curvatures_at(&self, _u: f64, v: f64) -> Option<[f64; 2]> {
        match self {
            Self::Plane { .. } => Some([0.0, 0.0]),
            Self::Cylinder { radius, .. } => Some([0.0, 1.0 / radius.abs().max(1e-12)]),
            Self::Cone {
                radius, semi_angle_deg, ..
            } => {
                let a = semi_angle_deg.to_radians();
                let rv = radius + v * a.tan();
                if rv.abs() < 1e-12 {
                    return None;
                }
                Some([0.0, a.cos() / rv])
            }
            Self::Sphere { radius, .. } => {
                let k = 1.0 / radius.abs().max(1e-12);
                Some([k, k])
            }
            Self::Torus {
                major_radius,
                minor_radius,
                ..
            } => {
                let denom = major_radius + minor_radius * v.cos();
                if denom.abs() < 1e-12 {
                    return None;
                }
                Some([v.cos() / denom, 1.0 / minor_radius.abs().max(1e-12)])
            }
            Self::NurbsPatch => None,
        }
    }
}

/// Unit `axis` or world +Z for a zero-length axis (the documented fallback of the primitives).
fn unit_or_z(axis: [f64; 3]) -> Vector3<f64> {
    let v = Vector3::from(axis);
    if v.norm_squared() > 1e-24 {
        v.normalize()
    } else {
        Vector3::z()
    }
}

/// Deterministic radial direction at azimuth `u` about `axis` (same 0.9 hint rule the primitive
/// constructors use, so `u = 0` is a reproducible reference direction).
fn radial_at(axis: Vector3<f64>, u: f64) -> Vector3<f64> {
    let hint = if axis.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
    let x = (hint - axis * hint.dot(&axis)).normalize();
    let y = axis.cross(&x).normalize();
    x * u.cos() + y * u.sin()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BRepFace {
    pub face_id: u32,
    pub surface: AnalyticalSurface,
    pub triangles: Vec<[usize; 3]>,
    pub normal: [f64; 3],
    pub centroid: [f64; 3],
    pub area_mm2: f64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub provenance_feature: String,
    pub is_inner_cavity: bool,
    pub cylinder_radius_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BRepEdge {
    pub edge_id: u32,
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub midpoint: [f64; 3],
    pub tangent: [f64; 3],
    pub length_mm: f64,
    pub dihedral_angle_deg: f64,
    pub convexity: EdgeConvexityTag,
    pub adjacent_face_ids: Vec<u32>,
}

// ============================================================================
// Request-level wall-clock budget scoping (WP-18.4, registers R02 / R03)
// ============================================================================
//
// `WP-K3` delivered the library-level budget in `aether-kernel-occt::budget`, but nothing in the
// product ever entered one: `/api/evaluate` accepted a request and ran it to completion, so a heavy
// `.aether` program could not be bounded by the caller at all (register R02 "request-level budget
// not wired end to end").
//
// The product path is `server.rs` → MCP `aether_apply_code_patch` → `aether-lang` evaluator →
// kernel feature calls. The evaluator and the MCP server are outside this WP's write scope, so the
// deadline is carried *beside* them: `server.rs` enters a [`RequestDeadlineGuard`] for the request,
// and every geometry entry point consults [`request_deadline`] / [`check_request_deadline`] at its
// own stage boundaries. A guard is `Drop`-based, so a request can never leave a stale deadline
// behind for the next one.
//
// Scope: thread-local. The product evaluates in-process on the thread that served the HTTP request,
// and OCCT work must not be moved to another thread (handover hard boundary #5: concurrent OCCT FFI
// calls are a recorded access violation). A budget entered on one thread therefore cannot leak into
// an unrelated evaluation on another, which is exactly the isolation wanted.

thread_local! {
    /// Absolute deadline of the request currently being served on this thread, if any.
    static REQUEST_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Prefix every budget-expiry message starts with.
///
/// It is the same string as `aether_kernel_occt::budget::BUDGET_EXCEEDED_PREFIX`, deliberately: a
/// caller that classifies timeouts by prefix must not have to know which layer produced the error.
pub const REQUEST_BUDGET_EXCEEDED_PREFIX: &str = "request budget exceeded";

/// Scoped entry point for a request-level deadline; clears it again on drop.
///
/// ```ignore
/// let budget = RequestDeadlineGuard::start(Duration::from_millis(1_500));
/// let outcome = evaluate(...);                   // consults the deadline at feature boundaries
/// let elapsed_ms = budget.elapsed_ms();
/// ```
pub struct RequestDeadlineGuard {
    previous: Option<Instant>,
    deadline: Instant,
    started: Instant,
}

impl RequestDeadlineGuard {
    /// Enters a guard whose deadline is `budget` from now.
    pub fn start(budget: Duration) -> Self {
        let started = Instant::now();
        Self::enter_at(started + budget, started)
    }

    /// Enters a guard with an absolute `deadline`.
    pub fn enter_at(deadline: Instant, started: Instant) -> Self {
        let previous = REQUEST_DEADLINE.with(|cell| cell.replace(Some(deadline)));
        Self {
            previous,
            deadline,
            started,
        }
    }

    /// The absolute deadline this guard installed.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Wall-clock milliseconds spent since the guard was entered.
    pub fn elapsed_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    /// True when the deadline has already passed.
    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

impl Drop for RequestDeadlineGuard {
    fn drop(&mut self) {
        REQUEST_DEADLINE.with(|cell| cell.set(self.previous));
    }
}

/// The deadline installed by the innermost [`RequestDeadlineGuard`] on this thread.
pub fn request_deadline() -> Option<Instant> {
    REQUEST_DEADLINE.with(|cell| cell.get())
}

/// Refuses `operation` when this thread's request deadline has already passed.
///
/// `stage` names the work that was about to start and appears verbatim in the error text, so a
/// timeout says *where* the request ran out of time instead of just that it did.
pub fn check_request_deadline(operation: &str, stage: &str) -> Result<(), String> {
    match request_deadline() {
        Some(deadline) if Instant::now() >= deadline => Err(format!(
            "{operation}: {REQUEST_BUDGET_EXCEEDED_PREFIX}: the request's wall-clock deadline passed \
             before {stage}; the work is abandoned instead of running the rest of an over-budget \
             request (R03)"
        )),
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BRepSolid {
    pub name: String,
    pub vertices: Vec<[f64; 3]>,
    pub faces: Vec<BRepFace>,
    pub edges: Vec<BRepEdge>,
    pub exact_brep: Option<ExactManifoldSolidBRep>,
    pub volume_mm3: f64,
    pub surface_area_mm2: f64,
    pub center_of_mass: [f64; 3],
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub is_watertight: bool,
}

/// Internal polygon representation for exact plane-splitting BSP boolean CSG.
#[derive(Debug, Clone)]
pub struct CsgPoly {
    pub verts: Vec<Vector3<f64>>,
    pub normal: Vector3<f64>,
    pub surface: AnalyticalSurface,
    pub provenance_feature: String,
    pub is_inner_cavity: bool,
    pub group_key: u64,
}

impl CsgPoly {
    pub fn plane_d(&self) -> f64 {
        self.normal.dot(&self.verts[0])
    }

    pub fn flipped(&self) -> Self {
        let mut v = self.verts.clone();
        v.reverse();
        Self {
            verts: v,
            normal: -self.normal,
            surface: self.surface.clone(),
            provenance_feature: self.provenance_feature.clone(),
            is_inner_cavity: !self.is_inner_cavity,
            group_key: self.group_key,
        }
    }

    pub fn area(&self) -> f64 {
        if self.verts.len() < 3 {
            return 0.0;
        }
        let v0 = self.verts[0];
        let mut acc = Vector3::zeros();
        for i in 1..(self.verts.len() - 1) {
            acc += (self.verts[i] - v0).cross(&(self.verts[i + 1] - v0));
        }
        0.5 * acc.norm()
    }
}

#[derive(Debug, Clone)]
struct BspNode {
    normal: Vector3<f64>,
    d: f64,
    _coplanar: Vec<CsgPoly>,
    front: Option<Box<BspNode>>,
    back: Option<Box<BspNode>>,
}

const BSP_EPS: f64 = 1e-4;

fn classify_point(n: &Vector3<f64>, d: f64, p: &Vector3<f64>) -> i8 {
    let t = n.dot(p) - d;
    if t < -BSP_EPS {
        -1
    } else if t > BSP_EPS {
        1
    } else {
        0
    }
}

fn split_polygon(
    n: &Vector3<f64>,
    d: f64,
    poly: &CsgPoly,
    coplanar_front: &mut Vec<CsgPoly>,
    coplanar_back: &mut Vec<CsgPoly>,
    front: &mut Vec<CsgPoly>,
    back: &mut Vec<CsgPoly>,
) {
    let mut poly_type = 0i8;
    let mut types = Vec::with_capacity(poly.verts.len());
    for v in &poly.verts {
        let t = classify_point(n, d, v);
        poly_type |= if t == 1 {
            1
        } else if t == -1 {
            2
        } else {
            0
        };
        types.push(t);
    }

    match poly_type {
        0 => {
            if n.dot(&poly.normal) > 0.0 {
                coplanar_front.push(poly.clone());
            } else {
                coplanar_back.push(poly.clone());
            }
        }
        1 => front.push(poly.clone()),
        2 => back.push(poly.clone()),
        _ => {
            let mut f_verts = Vec::new();
            let mut b_verts = Vec::new();
            let len = poly.verts.len();
            for i in 0..len {
                let j = (i + 1) % len;
                let ti = types[i];
                let tj = types[j];
                let vi = poly.verts[i];
                let vj = poly.verts[j];
                if ti != -1 {
                    f_verts.push(vi);
                }
                if ti != 1 {
                    b_verts.push(vi);
                }
                if (ti == 1 && tj == -1) || (ti == -1 && tj == 1) {
                    let denom = n.dot(&(vj - vi));
                    let t = if denom.abs() > 1e-14 {
                        ((d - n.dot(&vi)) / denom).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    let interp = vi + (vj - vi) * t;
                    f_verts.push(interp);
                    b_verts.push(interp);
                }
            }
            if f_verts.len() >= 3 {
                let mut fp = poly.clone();
                fp.verts = dedup_poly_verts(f_verts);
                if fp.verts.len() >= 3 && fp.area() > 1e-10 {
                    front.push(fp);
                }
            }
            if b_verts.len() >= 3 {
                let mut bp = poly.clone();
                bp.verts = dedup_poly_verts(b_verts);
                if bp.verts.len() >= 3 && bp.area() > 1e-10 {
                    back.push(bp);
                }
            }
        }
    }
}

fn dedup_poly_verts(verts: Vec<Vector3<f64>>) -> Vec<Vector3<f64>> {
    let mut out: Vec<Vector3<f64>> = Vec::with_capacity(verts.len());
    for v in verts {
        if let Some(last) = out.last() {
            if (*last - v).norm() < 1e-7 {
                continue;
            }
        }
        out.push(v);
    }
    if out.len() >= 2 && (out[0] - *out.last().unwrap()).norm() < 1e-7 {
        out.pop();
    }
    out
}

impl BspNode {
    fn build(mut polys: Vec<CsgPoly>) -> Option<Box<Self>> {
        if polys.is_empty() {
            return None;
        }
        // Pick a balanced splitter (prefer axis-aligned / large polygon near middle)
        let pivot_idx = polys.len() / 2;
        let pivot = polys.swap_remove(pivot_idx);
        let normal = pivot.normal;
        let d = pivot.plane_d();
        let mut coplanar = vec![pivot];
        let mut front = Vec::new();
        let mut back = Vec::new();

        for p in polys {
            let mut coplanar_opp = Vec::new();
            split_polygon(&normal, d, &p, &mut coplanar, &mut coplanar_opp, &mut front, &mut back);
            coplanar.extend(coplanar_opp);
        }

        Some(Box::new(Self {
            normal,
            d,
            _coplanar: coplanar,
            front: Self::build(front),
            back: Self::build(back),
        }))
    }

    /// Standard BSP `clipPolygons` keeping polygons OUTSIDE this BSP (`front` + `coplanar_front`).
    fn clip_outside(&self, polys: &[CsgPoly]) -> Vec<CsgPoly> {
        if polys.is_empty() {
            return Vec::new();
        }
        let mut front = Vec::new();
        let mut back = Vec::new();
        let mut cf = Vec::new();
        let mut cb = Vec::new();

        for p in polys {
            split_polygon(&self.normal, self.d, p, &mut cf, &mut cb, &mut front, &mut back);
        }
        front.extend(cf);
        back.extend(cb);

        let mut f_out = if front.is_empty() {
            Vec::new()
        } else if let Some(ref fn_node) = self.front {
            fn_node.clip_outside(&front)
        } else {
            front
        };

        if !back.is_empty() {
            if let Some(ref bn_node) = self.back {
                f_out.extend(bn_node.clip_outside(&back));
            }
        }

        f_out
    }
}

pub fn solid_to_csg_polys(solid: &BRepSolid) -> Vec<CsgPoly> {
    let mut polys = Vec::new();
    for (idx, face) in solid.faces.iter().enumerate() {
        let gkey = stable_group_key(&face.provenance_feature, &face.surface, idx as u64);
        for tri in &face.triangles {
            let v0 = Vector3::from(solid.vertices[tri[0]]);
            let v1 = Vector3::from(solid.vertices[tri[1]]);
            let v2 = Vector3::from(solid.vertices[tri[2]]);
            let cross = (v1 - v0).cross(&(v2 - v0));
            if cross.norm_squared() < 1e-16 {
                continue;
            }
            polys.push(CsgPoly {
                verts: vec![v0, v1, v2],
                normal: cross.normalize(),
                surface: face.surface.clone(),
                provenance_feature: face.provenance_feature.clone(),
                is_inner_cavity: face.is_inner_cavity,
                group_key: gkey,
            });
        }
    }
    polys
}

pub fn stable_group_key_pub(tag: &str, surf: &AnalyticalSurface, fallback: u64) -> u64 {
    stable_group_key(tag, surf, fallback)
}

fn stable_group_key(tag: &str, surf: &AnalyticalSurface, fallback: u64) -> u64 {
    let mut h: u64 = 14695981039346656037;
    let mix_u64 = |h: &mut u64, v: u64| {
        for b in v.to_le_bytes() {
            *h ^= b as u64;
            *h = h.wrapping_mul(1099511628211);
        }
    };
    for b in tag.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    mix_u64(&mut h, 0xFF);
    let kind_byte = match surf {
        AnalyticalSurface::Plane { normal, origin } => {
            let d = normal[0] * origin[0] + normal[1] * origin[1] + normal[2] * origin[2];
            let qn = [
                (normal[0] * 1000.0).round() as i64,
                (normal[1] * 1000.0).round() as i64,
                (normal[2] * 1000.0).round() as i64,
                (d * 1000.0).round() as i64,
            ];
            for val in qn {
                mix_u64(&mut h, val as u64);
            }
            1u64
        }
        AnalyticalSurface::Cylinder { origin, axis, radius } => {
            for val in [
                (origin[0] * 1000.0).round() as i64,
                (origin[1] * 1000.0).round() as i64,
                (origin[2] * 1000.0).round() as i64,
                (axis[0] * 1000.0).round() as i64,
                (axis[1] * 1000.0).round() as i64,
                (axis[2] * 1000.0).round() as i64,
                (radius * 1000.0).round() as i64,
            ] {
                mix_u64(&mut h, val as u64);
            }
            2u64
        }
        AnalyticalSurface::Cone {
            origin,
            axis,
            radius,
            semi_angle_deg,
        } => {
            for val in [
                (origin[0] * 1000.0).round() as i64,
                (origin[1] * 1000.0).round() as i64,
                (origin[2] * 1000.0).round() as i64,
                (axis[0] * 1000.0).round() as i64,
                (axis[1] * 1000.0).round() as i64,
                (axis[2] * 1000.0).round() as i64,
                (radius * 1000.0).round() as i64,
                (semi_angle_deg * 1000.0).round() as i64,
            ] {
                mix_u64(&mut h, val as u64);
            }
            4u64
        }
        _ => {
            mix_u64(&mut h, fallback);
            3u64
        }
    };
    h ^= kind_byte;
    // SplitMix64 finalizer to eliminate structured symmetry collisions
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58476d1ce4e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d049bb133111eb);
    h ^= h >> 31;
    h
}

/// Spatial welding tolerance for vertex interning, in millimetres.
///
/// The BSP boolean computes one and the same topological corner from several different
/// polygon/plane pairs; on mm-scale parts those results can disagree by ~1e-5 mm (observed on
/// `18_Rear_Upright_LH`, where a plane/bore-wall seam corner came out twice, 5.0e-5 mm apart).
/// Interning such a pair as two vertices leaves the seam topologically open (unpaired triangle
/// half-edges) even though the surface is geometrically closed, so the tolerance must sit well
/// above that disagreement and well below any real feature: 1e-4 mm = 0.1 um is five orders of
/// magnitude below the smallest bore radius (10 mm) in this project.
const VERTEX_WELD_TOL_MM: f64 = 1e-4;

/// Largest magnitude, in millimetres, a welded vertex coordinate may have.
///
/// Quantisation multiplies by `1 / VERTEX_WELD_TOL_MM = 1e4` and stores the result in an `i64`, so
/// the representable range ends at ~9.2e14 mm. The bound is deliberately six orders of magnitude
/// below that: no real part is a billion kilometres across, and staying far from the edge keeps
/// `bucket + 1` (the ±1 neighbour sweep in [`intern_vertex`]) provably inside `i64`.
const QUANTIZED_COORD_LIMIT_MM: f64 = 1.0e12;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct QuantizedVertex(i64, i64, i64);

impl QuantizedVertex {
    /// Quantises one vertex position for the weld table, or refuses it.
    ///
    /// `WP-18.4`: this used to be infallible and returned `i64` buckets for whatever it was given.
    /// A `NaN`/`±inf` coordinate (the analytic shell offset of a body that already carries inverted
    /// void faces produces them — "shell of a shell", `WP-K10` REVIEW P4) saturated the `as i64`
    /// cast to `i64::MAX`, and the very next `q.0 + 1` in [`intern_vertex`]'s neighbour sweep then
    /// overflowed: a **debug panic** that aborted the whole evaluation instead of returning `Err`.
    /// Refusing the coordinate here turns that into a normal, attributable error.
    fn from_vec(v: &Vector3<f64>) -> Result<Self, String> {
        // One bucket per weld tolerance, so a +-1 bucket sweep finds every candidate that can
        // possibly be within VERTEX_WELD_TOL_MM.
        const SCALE: f64 = 1.0 / VERTEX_WELD_TOL_MM;
        for (axis, coordinate) in [("x", v.x), ("y", v.y), ("z", v.z)] {
            if !coordinate.is_finite() {
                return Err(format!(
                    "vertex {axis} coordinate is not finite ({coordinate}); the polygon cannot be welded \
                     into a B-Rep (a non-finite offset vertex means the source geometry itself is \
                     undefined here)"
                ));
            }
            if coordinate.abs() > QUANTIZED_COORD_LIMIT_MM {
                return Err(format!(
                    "vertex {axis} coordinate {coordinate} mm exceeds the {QUANTIZED_COORD_LIMIT_MM} mm \
                     representable extent of the B-Rep weld table"
                ));
            }
        }
        Ok(Self(
            (v.x * SCALE).floor() as i64,
            (v.y * SCALE).floor() as i64,
            (v.z * SCALE).floor() as i64,
        ))
    }
}

fn intern_vertex(
    vert_map: &mut HashMap<QuantizedVertex, Vec<usize>>,
    vertices: &mut Vec<[f64; 3]>,
    v: &Vector3<f64>,
) -> Result<usize, String> {
    let weld_tol_sq = VERTEX_WELD_TOL_MM * VERTEX_WELD_TOL_MM;
    let q = QuantizedVertex::from_vec(v)?;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let nq = QuantizedVertex(q.0 + dx, q.1 + dy, q.2 + dz);
                if let Some(bucket) = vert_map.get(&nq) {
                    for &idx in bucket {
                        let ex = vertices[idx];
                        let ddx = ex[0] - v.x;
                        let ddy = ex[1] - v.y;
                        let ddz = ex[2] - v.z;
                        if ddx * ddx + ddy * ddy + ddz * ddz <= weld_tol_sq {
                            return Ok(idx);
                        }
                    }
                }
            }
        }
    }
    let idx = vertices.len();
    vertices.push([v.x, v.y, v.z]);
    vert_map.entry(q).or_default().push(idx);
    Ok(idx)
}

/// Builds a `BRepSolid` from polygons, reporting *why* it cannot instead of panicking.
///
/// The only failure that reaches this function is a non-finite (or absurdly large) polygon vertex
/// — most importantly the `NaN`/`±inf` offset vertex the analytic shell produces for a body that
/// is already a shell (`WP-18.4`, `WP-K10` REVIEW P4). Callers that can answer with an `Err`
/// (every boolean and every shell path) should use this function; the infallible
/// [`build_brep_solid_from_polys`] stays for the constructors whose input is finite by
/// construction.
pub fn try_build_brep_solid_from_polys(name: &str, polys: Vec<CsgPoly>) -> Result<BRepSolid, String> {
    let mut vert_map: HashMap<QuantizedVertex, Vec<usize>> = HashMap::new();
    let mut vertices: Vec<[f64; 3]> = Vec::new();

    // First pass: intern all polygon vertices so we can split T-junction edges cleanly
    let mut raw_poly_indices: Vec<(CsgPoly, Vec<usize>)> = Vec::with_capacity(polys.len());
    for p in polys {
        if p.verts.len() >= 3 && p.area() > 1e-9 {
            let p_indices: Vec<usize> = p
                .verts
                .iter()
                .map(|v| intern_vertex(&mut vert_map, &mut vertices, v))
                .map(|r| r.map_err(|reason| format!("{name}: {reason}")))
                .collect::<Result<_, String>>()?;
            raw_poly_indices.push((p, p_indices));
        }
    }

    // Heal T-junctions using a spatial voxel grid (cell = 5.0 mm) to avoid O(P * V) full scans
    let cell_sz = 5.0_f64;
    let inv_cell = 1.0 / cell_sz;
    let mut v_grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::with_capacity(vertices.len());
    for (c, vc) in vertices.iter().enumerate() {
        let key = (
            (vc[0] * inv_cell).floor() as i64,
            (vc[1] * inv_cell).floor() as i64,
            (vc[2] * inv_cell).floor() as i64,
        );
        v_grid.entry(key).or_default().push(c);
    }

    let mut directed_edge_counts: HashMap<(usize, usize), usize> = HashMap::with_capacity(raw_poly_indices.len() * 4);
    for (_p, p_idx) in &raw_poly_indices {
        let len = p_idx.len();
        for i in 0..len {
            let a = p_idx[i];
            let b = p_idx[(i + 1) % len];
            if a != b {
                *directed_edge_counts.entry((a, b)).or_insert(0) += 1;
            }
        }
    }

    for (_p, p_idx) in &mut raw_poly_indices {
        let mut healed = Vec::with_capacity(p_idx.len());
        let len = p_idx.len();
        for i in 0..len {
            let a = p_idx[i];
            let b = p_idx[(i + 1) % len];
            healed.push(a);
            if a == b {
                continue;
            }
            let fwd_cnt = directed_edge_counts.get(&(a, b)).copied().unwrap_or(0);
            let rev_cnt = directed_edge_counts.get(&(b, a)).copied().unwrap_or(0);
            if rev_cnt > 0 && fwd_cnt == rev_cnt {
                continue;
            }
            let pa = Vector3::from(vertices[a]);
            let pb = Vector3::from(vertices[b]);
            let ab = pb - pa;
            let len_sq = ab.norm_squared();
            if len_sq < 1e-12 {
                continue;
            }
            let min_x = pa.x.min(pb.x) - 1e-4;
            let max_x = pa.x.max(pb.x) + 1e-4;
            let min_y = pa.y.min(pb.y) - 1e-4;
            let max_y = pa.y.max(pb.y) + 1e-4;
            let min_z = pa.z.min(pb.z) - 1e-4;
            let max_z = pa.z.max(pb.z) + 1e-4;

            let cx0 = (min_x * inv_cell).floor() as i64;
            let cx1 = (max_x * inv_cell).floor() as i64;
            let cy0 = (min_y * inv_cell).floor() as i64;
            let cy1 = (max_y * inv_cell).floor() as i64;
            let cz0 = (min_z * inv_cell).floor() as i64;
            let cz1 = (max_z * inv_cell).floor() as i64;

            let n_cells = ((cx1 - cx0 + 1) * (cy1 - cy0 + 1) * (cz1 - cz0 + 1)) as usize;
            let mut mid_pts: Vec<(f64, usize)> = Vec::new();
            let mut check_cand = |c: usize| {
                if c == a || c == b || p_idx.contains(&c) {
                    return;
                }
                let vc = vertices[c];
                if vc[0] < min_x || vc[0] > max_x || vc[1] < min_y || vc[1] > max_y || vc[2] < min_z || vc[2] > max_z {
                    return;
                }
                let pc = Vector3::from(vc);
                let ac = pc - pa;
                let t = ac.dot(&ab) / len_sq;
                if t > 1e-5 && t < 1.0 - 1e-5 {
                    let proj = pa + ab * t;
                    if (pc - proj).norm() < 1e-4 {
                        mid_pts.push((t, c));
                    }
                }
            };

            if n_cells <= 256 {
                for cx in cx0..=cx1 {
                    for cy in cy0..=cy1 {
                        for cz in cz0..=cz1 {
                            if let Some(bucket) = v_grid.get(&(cx, cy, cz)) {
                                for &c in bucket {
                                    check_cand(c);
                                }
                            }
                        }
                    }
                }
            } else {
                for c in 0..vertices.len() {
                    check_cand(c);
                }
            }

            mid_pts.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
            for (_, c) in mid_pts {
                if healed.last().copied() != Some(c) {
                    healed.push(c);
                }
            }
        }
        *p_idx = healed;
    }

    // Group polygons by group_key so coplanar/co-cylindrical facets become logical BRepFaces
    let mut groups: BTreeMap<u64, Vec<(CsgPoly, Vec<usize>)>> = BTreeMap::new();
    for (p, p_idx) in raw_poly_indices {
        groups.entry(p.group_key).or_default().push((p, p_idx));
    }

    let mut faces = Vec::new();
    let mut edge_adj: HashMap<(usize, usize), Vec<(u32, Vector3<f64>, usize, usize)>> = HashMap::new();
    let mut seen_tris: std::collections::HashSet<[usize; 3]> =
        std::collections::HashSet::with_capacity(vertices.len() * 2);

    for (idx, (_gk, g_polys)) in groups.into_iter().enumerate() {
        let face_id = (idx + 1) as u32;
        let first = &g_polys[0].0;
        let mut tris = Vec::new();
        let mut area_sum = 0.0;
        let mut centroid_acc = Vector3::zeros();
        let mut normal_acc = Vector3::zeros();
        let mut f_min = [f64::INFINITY; 3];
        let mut f_max = [f64::NEG_INFINITY; 3];

        for (p, p_indices) in &g_polys {
            if p_indices.len() < 3 {
                continue;
            }
            let plen_f = p_indices.len();
            // Deduplicate consecutive identical indices and collapse cyclic a -> b -> a backtrack spurs
            let mut clean_idx = Vec::with_capacity(plen_f);
            for &vi in p_indices {
                if clean_idx.last().copied() != Some(vi) {
                    clean_idx.push(vi);
                }
            }
            loop {
                if clean_idx.len() > 1 && clean_idx.first() == clean_idx.last() {
                    clean_idx.pop();
                    continue;
                }
                let m = clean_idx.len();
                if m < 3 {
                    break;
                }
                if let Some(pos) = (0..m).find(|&i| clean_idx[(i + m - 1) % m] == clean_idx[(i + 1) % m]) {
                    clean_idx.remove(pos);
                    continue;
                }
                break;
            }
            if clean_idx.len() < 3 {
                continue;
            }
            let mut tri_list: Vec<[usize; 3]> = Vec::new();
            let mut used_clean_fan = false;
            if clean_idx.len() == 3 {
                tri_list.push([clean_idx[0], clean_idx[1], clean_idx[2]]);
                used_clean_fan = true;
            } else {
                // Try rotating fan anchor to an existing corner so every triangle is non-degenerate and positively oriented
                for cand in 0..clean_idx.len() {
                    let i0 = clean_idx[cand];
                    let v0 = Vector3::from(vertices[i0]);
                    let mut all_ok = true;
                    for step in 1..(clean_idx.len() - 1) {
                        let i1 = clean_idx[(cand + step) % clean_idx.len()];
                        let i2 = clean_idx[(cand + step + 1) % clean_idx.len()];
                        let v1 = Vector3::from(vertices[i1]);
                        let v2 = Vector3::from(vertices[i2]);
                        let cr = (v1 - v0).cross(&(v2 - v0));
                        if cr.norm_squared() < 1e-14 || cr.dot(&p.normal) <= 0.0 {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok {
                        for step in 1..(clean_idx.len() - 1) {
                            tri_list.push([
                                i0,
                                clean_idx[(cand + step) % clean_idx.len()],
                                clean_idx[(cand + step + 1) % clean_idx.len()],
                            ]);
                        }
                        used_clean_fan = true;
                        break;
                    }
                }
            }
            if !used_clean_fan {
                if let Some(ec_tris) = ear_clip_3d_polygon(&clean_idx, &vertices, &p.normal) {
                    tri_list = ec_tris;
                } else {
                    let mut c_acc = Vector3::zeros();
                    for &vi in &clean_idx {
                        c_acc += Vector3::from(vertices[vi]);
                    }
                    let c_pt = c_acc / (clean_idx.len() as f64);
                    let c_idx = intern_vertex(&mut vert_map, &mut vertices, &c_pt)?;
                    for k in 0..clean_idx.len() {
                        let i1 = clean_idx[k];
                        let i2 = clean_idx[(k + 1) % clean_idx.len()];
                        if c_idx != i1 && i1 != i2 && i2 != c_idx {
                            tri_list.push([c_idx, i1, i2]);
                        }
                    }
                }
            }

            let mut emitted_any = false;
            for [i0, i1, i2] in tri_list {
                if i0 == i1 || i1 == i2 || i2 == i0 {
                    continue;
                }
                let v0 = Vector3::from(vertices[i0]);
                let v1 = Vector3::from(vertices[i1]);
                let v2 = Vector3::from(vertices[i2]);
                let cross = (v1 - v0).cross(&(v2 - v0));
                let tri_area = 0.5 * cross.norm();
                let mut key = [i0, i1, i2];
                key.sort_unstable();
                if !seen_tris.insert(key) {
                    continue;
                }
                tris.push([i0, i1, i2]);
                emitted_any = true;
                area_sum += tri_area;
                centroid_acc += ((v0 + v1 + v2) / 3.0) * tri_area;
                normal_acc += cross;
            }
            if !emitted_any {
                continue;
            }
            for &vi in p_indices {
                let pt = vertices[vi];
                for ax in 0..3 {
                    f_min[ax] = f_min[ax].min(pt[ax]);
                    f_max[ax] = f_max[ax].max(pt[ax]);
                }
            }

            // Register polygon boundary edges for topological edge extraction
            let plen = p_indices.len();
            for k in 0..plen {
                let a = p_indices[k];
                let b = p_indices[(k + 1) % plen];
                if a == b {
                    continue;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                edge_adj.entry(key).or_default().push((face_id, p.normal, a, b));
            }
        }

        if tris.is_empty() || area_sum < 1e-9 {
            continue;
        }
        let centroid = centroid_acc / area_sum;
        let normal = if normal_acc.norm_squared() > 1e-16 {
            normal_acc.normalize()
        } else {
            first.normal
        };
        let cyl_r = match first.surface {
            AnalyticalSurface::Cylinder { radius, .. } => Some(radius),
            _ => None,
        };

        faces.push(BRepFace {
            face_id,
            surface: first.surface.clone(),
            triangles: tris,
            normal: [normal.x, normal.y, normal.z],
            centroid: [centroid.x, centroid.y, centroid.z],
            area_mm2: area_sum,
            bbox_min: f_min,
            bbox_max: f_max,
            provenance_feature: first.provenance_feature.clone(),
            is_inner_cavity: first.is_inner_cavity,
            cylinder_radius_mm: cyl_r,
        });
    }

    // Build BRepEdges between distinct faces + compute dihedral angles
    let mut edges = Vec::new();
    let mut boundary_edge_count = 0usize;
    let mut non_manifold_edge_count = 0usize;
    let mut edge_id_counter = 1u32;

    // Group edges shared between the same pair of faces
    let mut sorted_keys: Vec<(usize, usize)> = edge_adj.keys().copied().collect();
    sorted_keys.sort();

    for key in sorted_keys {
        let adj = &edge_adj[&key];
        // Collect distinct faces touching this edge
        let mut distinct_faces: Vec<(u32, Vector3<f64>, usize, usize)> = Vec::new();
        for item in adj {
            if !distinct_faces.iter().any(|x| x.0 == item.0) {
                distinct_faces.push(*item);
            }
        }
        if adj.len() == 1 {
            boundary_edge_count += 1;
        } else if adj.len() > 2 {
            non_manifold_edge_count += 1;
        }
        if distinct_faces.len() < 2 {
            // Internal tessellation edge inside same logical face (skip unless boundary)
            if adj.len() == 1 {
                let (fid, _n, a, b) = adj[0];
                let pa = Vector3::from(vertices[a]);
                let pb = Vector3::from(vertices[b]);
                let diff = pb - pa;
                let len = diff.norm();
                if len > 1e-7 {
                    edges.push(BRepEdge {
                        edge_id: edge_id_counter,
                        start: vertices[a],
                        end: vertices[b],
                        midpoint: [(pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5, (pa.z + pb.z) * 0.5],
                        tangent: [diff.x / len, diff.y / len, diff.z / len],
                        length_mm: len,
                        dihedral_angle_deg: 180.0,
                        convexity: EdgeConvexityTag::SmoothTangent,
                        adjacent_face_ids: vec![fid],
                    });
                    edge_id_counter += 1;
                }
            }
            continue;
        }

        let (f1, n1, a1, b1) = distinct_faces[0];
        let (f2, n2, _, _) = distinct_faces[1];
        let pa = Vector3::from(vertices[a1]);
        let pb = Vector3::from(vertices[b1]);
        let diff = pb - pa;
        let len = diff.norm();
        if len < 1e-7 {
            continue;
        }
        let t = diff / len;
        // `(a1, b1)` is the first adjacent polygon's own boundary direction, i.e. the direction in
        // which face 1 traverses this edge (its winding is CCW w.r.t. its outward normal `n1`). This
        // is exactly the "left of travel" invariant the exterior-dihedral sign needs: with that `t`,
        // `n1 x t` is the in-plane direction **into face 1**, so `n2 . (n1 x t) < 0` means face 1
        // turns toward face 2's material side => exterior dihedral > 180 => Convex. Do NOT replace
        // this `t` with an arbitrary curve tangent — the exact-B-Rep path
        // (`exact_tessellator.rs`) has to reconstruct the same direction from
        // `TopoOrientedCoEdge::orientation` for exactly this reason (WP-S3 / audit A02 / E45).
        let b1_inward = n1.cross(&t);
        let dot_n = n1.dot(&n2).clamp(-1.0, 1.0);
        let bend = dot_n.acos().to_degrees();
        // Exterior dihedral angle: >180 is Convex, <180 is Concave
        let dihedral_deg = if n2.dot(&b1_inward) < 0.0 {
            180.0 + bend
        } else {
            180.0 - bend
        };
        let convexity = if dihedral_deg > 180.5 {
            EdgeConvexityTag::Convex
        } else if dihedral_deg < 179.5 {
            EdgeConvexityTag::Concave
        } else {
            EdgeConvexityTag::SmoothTangent
        };

        edges.push(BRepEdge {
            edge_id: edge_id_counter,
            start: vertices[a1],
            end: vertices[b1],
            midpoint: [(pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5, (pa.z + pb.z) * 0.5],
            tangent: [t.x, t.y, t.z],
            length_mm: len,
            dihedral_angle_deg: dihedral_deg,
            convexity,
            adjacent_face_ids: vec![f1, f2],
        });
        edge_id_counter += 1;
    }

    let (vol, area, com, bmin, bmax) = compute_mass_properties(&vertices, &faces);
    let (tri_boundary, tri_non_manifold, tri_misoriented) = validate_triangle_mesh_manifold(&faces);
    if tri_boundary > 0 || tri_non_manifold > 0 || tri_misoriented > 0 || vol <= 0.0 {
        eprintln!(
            "Watertight warning on '{}': tri_boundary={}, tri_non_manifold={}, tri_misoriented={}, poly_boundary={}, poly_non_manifold={}, signed_vol={:.2}, {} faces, {} verts",
            name,
            tri_boundary,
            tri_non_manifold,
            tri_misoriented,
            boundary_edge_count,
            non_manifold_edge_count,
            vol,
            faces.len(),
            vertices.len()
        );
    }
    let is_watertight =
        tri_boundary == 0 && tri_non_manifold == 0 && tri_misoriented == 0 && !faces.is_empty() && vol > 0.0;

    Ok(BRepSolid {
        name: name.to_string(),
        vertices,
        faces,
        edges,
        exact_brep: None,
        volume_mm3: vol,
        surface_area_mm2: area,
        center_of_mass: com,
        bbox_min: bmin,
        bbox_max: bmax,
        is_watertight,
    })
}

/// Infallible wrapper over [`try_build_brep_solid_from_polys`].
///
/// Kept because most callers are constructors whose polygons are finite by construction (boxes,
/// extrusions, revolved profiles), and because the signature is used across the kernel's public
/// surface. It is **not** a place to hide a failure: a polygon set that cannot be welded yields the
/// degenerate empty solid below, which is `is_watertight == false` with zero volume, so every
/// caller's existing watertight/volume gate rejects it. Paths that must report the reason (booleans,
/// shells) call [`try_build_brep_solid_from_polys`] directly instead (`WP-18.4`).
pub fn build_brep_solid_from_polys(name: &str, polys: Vec<CsgPoly>) -> BRepSolid {
    match try_build_brep_solid_from_polys(name, polys) {
        Ok(solid) => solid,
        Err(reason) => {
            eprintln!("B-Rep construction refused '{name}': {reason}");
            degenerate_brep_solid(&format!("{name} [refused: {reason}]"))
        }
    }
}

/// The empty, non-watertight `BRepSolid` that stands in for a refused polygon set.
fn degenerate_brep_solid(name: &str) -> BRepSolid {
    BRepSolid {
        name: name.to_string(),
        vertices: Vec::new(),
        faces: Vec::new(),
        edges: Vec::new(),
        exact_brep: None,
        volume_mm3: 0.0,
        surface_area_mm2: 0.0,
        center_of_mass: [0.0, 0.0, 0.0],
        bbox_min: [0.0, 0.0, 0.0],
        bbox_max: [0.0, 0.0, 0.0],
        is_watertight: false,
    }
}

/// One defective triangle-mesh edge, reported by [`diagnose_triangle_mesh_open_edges`].
///
/// The counters returned by [`validate_triangle_mesh_manifold`] are exactly the number of
/// diagnostics this struct enumerates; both are produced by the same adjacency walk, so they
/// cannot drift apart.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenEdgeDiagnostic {
    /// `"boundary"` (1 half-edge), `"non_manifold"` (>2 half-edges) or `"misoriented"`
    /// (exactly 2 half-edges that run in the same direction).
    pub kind: String,
    /// Orientation of the first observed half-edge (`start -> end`).
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub start_vertex: usize,
    pub end_vertex: usize,
    /// Number of half-edges found on this undirected edge.
    pub adjacency_count: usize,
    /// One entry per half-edge occurrence, in face-iteration order.
    pub face_ids: Vec<u32>,
    /// `provenance_feature` of each owning face, aligned with `face_ids`.
    pub provenance_features: Vec<String>,
    /// Analytic surface of each owning face, aligned with `face_ids`.
    pub surface_kinds: Vec<String>,
}

/// Compact analytic-surface label for an open-edge diagnostic.
fn open_edge_surface_label(face: &BRepFace) -> String {
    match &face.surface {
        AnalyticalSurface::Plane { normal, .. } => {
            format!("plane(n=[{:.4}, {:.4}, {:.4}])", normal[0], normal[1], normal[2])
        }
        AnalyticalSurface::Cylinder { axis, radius, .. } => format!(
            "cylinder(r={:.4}, axis=[{:.4}, {:.4}, {:.4}])",
            radius, axis[0], axis[1], axis[2]
        ),
        AnalyticalSurface::Cone { semi_angle_deg, .. } => format!("cone(semi_angle={:.4}deg)", semi_angle_deg),
        AnalyticalSurface::Sphere { radius, .. } => format!("sphere(r={:.4})", radius),
        _ => format!("{:?}", face.surface.kind_tag()),
    }
}

impl std::fmt::Display for OpenEdgeDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} edge v{} [{:.6}, {:.6}, {:.6}] -> v{} [{:.6}, {:.6}, {:.6}] ({:.6} mm): {} half-edge(s), faces {:?} {:?}, provenance {:?}",
            self.kind,
            self.start_vertex,
            self.start[0],
            self.start[1],
            self.start[2],
            self.end_vertex,
            self.end[0],
            self.end[1],
            self.end[2],
            (Vector3::from(self.end) - Vector3::from(self.start)).norm(),
            self.adjacency_count,
            self.face_ids,
            self.surface_kinds,
            self.provenance_features
        )
    }
}

/// A single observed triangle half-edge: the owning face id plus its directed endpoint pair.
#[derive(Debug, Clone, Copy)]
struct TriHalfEdge {
    face_id: u32,
    a: usize,
    b: usize,
}

/// Topological defect class of one undirected triangle edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TriEdgeDefect {
    Boundary,
    NonManifold,
    Misoriented,
}

impl TriEdgeDefect {
    fn as_str(self) -> &'static str {
        match self {
            Self::Boundary => "boundary",
            Self::NonManifold => "non_manifold",
            Self::Misoriented => "misoriented",
        }
    }
}

/// Bucket every non-degenerate triangle half-edge by its undirected vertex pair.
/// Degenerate edges (`a == b`) are ignored, matching the historical validator behaviour.
fn triangle_edge_adjacency(faces: &[BRepFace]) -> HashMap<(usize, usize), Vec<TriHalfEdge>> {
    let mut tri_edges: HashMap<(usize, usize), Vec<TriHalfEdge>> = HashMap::new();
    for face in faces {
        for tri in &face.triangles {
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                if a == b {
                    continue;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                tri_edges.entry(key).or_default().push(TriHalfEdge {
                    face_id: face.face_id,
                    a,
                    b,
                });
            }
        }
    }
    tri_edges
}

/// The one classification rule shared by the validator and the diagnostic reporter.
fn classify_tri_edge(adj: &[TriHalfEdge]) -> Option<TriEdgeDefect> {
    if adj.len() == 1 {
        Some(TriEdgeDefect::Boundary)
    } else if adj.len() > 2 {
        Some(TriEdgeDefect::NonManifold)
    } else if adj[0].a != adj[1].b || adj[0].b != adj[1].a {
        Some(TriEdgeDefect::Misoriented)
    } else {
        None
    }
}

/// Validate closed oriented 2-manifold invariants directly on emitted triangle faces:
/// every undirected triangle edge must appear exactly twice with opposite half-edge directions.
pub fn validate_triangle_mesh_manifold(faces: &[BRepFace]) -> (usize, usize, usize) {
    let tri_edges = triangle_edge_adjacency(faces);
    let mut boundary = 0usize;
    let mut non_manifold = 0usize;
    let mut misoriented = 0usize;
    for adj in tri_edges.values() {
        match classify_tri_edge(adj) {
            Some(TriEdgeDefect::Boundary) => boundary += 1,
            Some(TriEdgeDefect::NonManifold) => non_manifold += 1,
            Some(TriEdgeDefect::Misoriented) => misoriented += 1,
            None => {}
        }
    }
    (boundary, non_manifold, misoriented)
}

/// Enumerate every defective triangle-mesh edge of `solid` with world coordinates and the
/// faces/provenance features that produced it.
///
/// The returned vector covers exactly the union of the three counters reported by
/// [`validate_triangle_mesh_manifold`]: `diagnose(..).len() == boundary + non_manifold +
/// misoriented`. Diagnostics are sorted by `(start_vertex, end_vertex)` for reproducible output.
pub fn diagnose_triangle_mesh_open_edges(solid: &BRepSolid) -> Vec<OpenEdgeDiagnostic> {
    let tri_edges = triangle_edge_adjacency(&solid.faces);
    let mut face_by_id: HashMap<u32, &BRepFace> = HashMap::with_capacity(solid.faces.len());
    for face in &solid.faces {
        face_by_id.entry(face.face_id).or_insert(face);
    }

    let mut keys: Vec<(usize, usize)> = tri_edges.keys().copied().collect();
    keys.sort_unstable();

    let mut out = Vec::new();
    for key in keys {
        let adj = &tri_edges[&key];
        let Some(defect) = classify_tri_edge(adj) else {
            continue;
        };
        let first = adj[0];
        let start = solid.vertices.get(first.a).copied().unwrap_or([f64::NAN; 3]);
        let end = solid.vertices.get(first.b).copied().unwrap_or([f64::NAN; 3]);
        let face_ids: Vec<u32> = adj.iter().map(|h| h.face_id).collect();
        let provenance_features: Vec<String> = adj
            .iter()
            .map(|h| {
                face_by_id
                    .get(&h.face_id)
                    .map(|f| f.provenance_feature.clone())
                    .unwrap_or_default()
            })
            .collect();
        let surface_kinds: Vec<String> = adj
            .iter()
            .map(|h| {
                face_by_id
                    .get(&h.face_id)
                    .map(|f| open_edge_surface_label(f))
                    .unwrap_or_default()
            })
            .collect();
        out.push(OpenEdgeDiagnostic {
            kind: defect.as_str().to_string(),
            start,
            end,
            start_vertex: first.a,
            end_vertex: first.b,
            adjacency_count: adj.len(),
            face_ids,
            provenance_features,
            surface_kinds,
        });
    }
    out
}

fn ear_clip_3d_polygon(idx: &[usize], vertices: &[[f64; 3]], normal: &Vector3<f64>) -> Option<Vec<[usize; 3]>> {
    if idx.len() < 3 {
        return None;
    }
    let n = normal.try_normalize(1e-12)?;
    let hint = if n.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
    let ax_x = (hint - n * hint.dot(&n)).normalize();
    let ax_y = n.cross(&ax_x).normalize();

    let pts2: Vec<[f64; 2]> = idx
        .iter()
        .map(|&vi| {
            let v = Vector3::from(vertices[vi]);
            [v.dot(&ax_x), v.dot(&ax_y)]
        })
        .collect();
    let cross2 = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| -> f64 {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let mut rem: Vec<(usize, [f64; 2])> = idx.iter().copied().zip(pts2).collect();
    let mut tris = Vec::with_capacity(idx.len().saturating_sub(2));
    let mut guard = 0usize;
    let max_guard = idx.len() * idx.len() + 16;
    while rem.len() > 3 && guard < max_guard {
        guard += 1;
        let m = rem.len();
        let mut clipped = false;
        for i in 0..m {
            let ip = (i + m - 1) % m;
            let inx = (i + 1) % m;
            let a = rem[ip].1;
            let b = rem[i].1;
            let c = rem[inx].1;
            if cross2(a, b, c) <= 1e-12 {
                continue;
            }
            let mut blocked = false;
            for (k, item) in rem.iter().enumerate() {
                if k == ip || k == i || k == inx {
                    continue;
                }
                let p = item.1;
                if ((p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2)) < 1e-16
                    || ((p[0] - b[0]).powi(2) + (p[1] - b[1]).powi(2)) < 1e-16
                    || ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)) < 1e-16
                {
                    continue;
                }
                if cross2(a, b, p) >= -1e-12 && cross2(b, c, p) >= -1e-12 && cross2(c, a, p) >= -1e-12 {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                tris.push([rem[ip].0, rem[i].0, rem[inx].0]);
                rem.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            return None;
        }
    }
    if rem.len() == 3 {
        tris.push([rem[0].0, rem[1].0, rem[2].0]);
    }
    Some(tris)
}

/// Divergence Theorem mass properties over closed triangle surface mesh.
pub fn compute_mass_properties(vertices: &[[f64; 3]], faces: &[BRepFace]) -> (f64, f64, [f64; 3], [f64; 3], [f64; 3]) {
    let mut vol6 = 0.0;
    let mut area_sum = 0.0;
    let mut weighted_com = Vector3::zeros();
    let mut bmin = [f64::INFINITY; 3];
    let mut bmax = [f64::NEG_INFINITY; 3];

    for v in vertices {
        for ax in 0..3 {
            bmin[ax] = bmin[ax].min(v[ax]);
            bmax[ax] = bmax[ax].max(v[ax]);
        }
    }
    if vertices.is_empty() {
        bmin = [0.0; 3];
        bmax = [0.0; 3];
    }

    for face in faces {
        for tri in &face.triangles {
            let v0 = Vector3::from(vertices[tri[0]]);
            let v1 = Vector3::from(vertices[tri[1]]);
            let v2 = Vector3::from(vertices[tri[2]]);
            let signed_vol6 = v0.dot(&v1.cross(&v2));
            vol6 += signed_vol6;
            weighted_com += (v0 + v1 + v2) * (signed_vol6 / 4.0);
            area_sum += 0.5 * (v1 - v0).cross(&(v2 - v0)).norm();
        }
    }

    let vol = vol6 / 6.0;
    let com = if vol6.abs() > 1e-12 {
        let c = weighted_com / vol6;
        [c.x, c.y, c.z]
    } else {
        [0.0, 0.0, 0.0]
    };

    (vol, area_sum, com, bmin, bmax)
}

/// Resolution of the coordinate quantisation used by [`BRepFingerprint`]: 1e-6 mm = 1 nm.
///
/// A fingerprint must be insensitive to *representation* choices that carry no geometry with them
/// (vertex emission order, face-id assignment, triangle fan anchor) and sensitive to every real
/// geometric difference. Rounding at 1 nm is three orders of magnitude below the kernel's own
/// `VERTEX_WELD_TOL_MM` (1e-4 mm), so two topologically distinct solids can never collapse into
/// the same fingerprint, and two copies of the same solid can never differ.
pub const FINGERPRINT_QUANTUM_MM: f64 = 1e-6;

/// Deterministic fingerprint of a [`BRepSolid`]'s *geometry*.
///
/// This is the reproducibility instrument for the kernel: two builds of the same input must
/// produce identical fingerprints, to the last bit of [`volume_mm3`](Self::volume_mm3) and to the
/// last quantised coordinate. It deliberately ignores everything that is legitimately allowed to
/// differ between two geometrically identical builds — vertex order, face-id numbering, triangle
/// emission order — and keeps everything that is not.
///
/// * `vertex_hash` / `face_hash` are order-invariant (sorted before hashing), so they answer "same
///   shape?".
/// * `ordered_vertex_hash` is order-sensitive, so it answers "same representation?" — useful when a
///   change in count has to be told apart from a reshuffle.
///
/// The hashes are FNV-1a over the quantised coordinates, not cryptographic: they are a change
/// detector, not a security primitive.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BRepFingerprint {
    /// Signed volume in mm^3, bit-exact (`f64::to_bits` is part of [`Self::matches`]).
    pub volume_mm3: f64,
    pub vertex_count: usize,
    pub face_count: usize,
    pub edge_count: usize,
    /// Closed-manifold verdict of the mesh. A determinism fix must never buy stability by
    /// degrading this, so it is part of the identity, not a separately-reported extra.
    pub is_watertight: bool,
    /// FNV-1a over the *sorted* quantised vertex coordinates.
    pub vertex_hash: u64,
    /// FNV-1a over the quantised vertex coordinates in emission order.
    pub ordered_vertex_hash: u64,
    /// FNV-1a over the *sorted* per-face (centroid, triangle count) pairs.
    pub face_hash: u64,
}

impl BRepFingerprint {
    /// True when two fingerprints describe the same solid: same bit-exact volume, same counts and
    /// same order-invariant geometry hashes.
    pub fn matches(&self, other: &Self) -> bool {
        self.volume_mm3.to_bits() == other.volume_mm3.to_bits()
            && self.vertex_count == other.vertex_count
            && self.face_count == other.face_count
            && self.edge_count == other.edge_count
            && self.is_watertight == other.is_watertight
            && self.vertex_hash == other.vertex_hash
            && self.face_hash == other.face_hash
    }

    /// One-line stable rendering, for gate logs and failure messages.
    pub fn summary(&self) -> String {
        format!(
            "vol={:.17e} v={} f={} e={} wt={} vh={:016x} fh={:016x} ovh={:016x}",
            self.volume_mm3,
            self.vertex_count,
            self.face_count,
            self.edge_count,
            self.is_watertight,
            self.vertex_hash,
            self.face_hash,
            self.ordered_vertex_hash
        )
    }
}

fn fnv1a(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

fn fnv1a_u64(h: u64, v: u64) -> u64 {
    fnv1a(h, &v.to_le_bytes())
}

/// Quantise one coordinate to `FINGERPRINT_QUANTUM_MM` (nanometre) units.
///
/// `round()` rather than `floor()` so the quantisation grid is symmetric about the origin and a
/// coordinate that sits exactly on a grid line cannot be nudged into the neighbouring cell by a
/// last-bit `+ - * /` difference: every workspace coordinate here is an exact multiple of 1e-6 mm
/// far more often than not.
fn quantise_mm(v: f64) -> i64 {
    if !v.is_finite() {
        // NaN / inf must not silently hash as 0.
        return if v.is_nan() {
            i64::MIN
        } else if v > 0.0 {
            i64::MAX
        } else {
            i64::MIN + 1
        };
    }
    (v / FINGERPRINT_QUANTUM_MM).round() as i64
}

/// Compute the deterministic [`BRepFingerprint`] of `solid`.
pub fn brep_fingerprint(solid: &BRepSolid) -> BRepFingerprint {
    let mut ordered = 0u64;
    let mut triples: Vec<[i64; 3]> = Vec::with_capacity(solid.vertices.len());
    for v in &solid.vertices {
        let q = [quantise_mm(v[0]), quantise_mm(v[1]), quantise_mm(v[2])];
        triples.push(q);
        for c in q {
            ordered = fnv1a_u64(ordered, c as u64);
        }
    }
    let mut sorted = triples.clone();
    sorted.sort_unstable();
    let mut vertex_hash = 0xcbf2_9ce4_8422_2325;
    for q in &sorted {
        for c in q {
            vertex_hash = fnv1a_u64(vertex_hash, *c as u64);
        }
    }

    let mut faces: Vec<([i64; 3], usize)> = Vec::with_capacity(solid.faces.len());
    for f in &solid.faces {
        faces.push((
            [
                quantise_mm(f.centroid[0]),
                quantise_mm(f.centroid[1]),
                quantise_mm(f.centroid[2]),
            ],
            f.triangles.len(),
        ));
    }
    faces.sort_unstable();
    let mut face_hash = 0xcbf2_9ce4_8422_2325;
    for (c, n) in &faces {
        for v in c {
            face_hash = fnv1a_u64(face_hash, *v as u64);
        }
        face_hash = fnv1a_u64(face_hash, *n as u64);
    }

    BRepFingerprint {
        volume_mm3: solid.volume_mm3,
        vertex_count: solid.vertices.len(),
        face_count: solid.faces.len(),
        edge_count: solid.edges.len(),
        is_watertight: solid.is_watertight,
        vertex_hash,
        ordered_vertex_hash: ordered,
        face_hash,
    }
}

/// Deterministic fingerprint of an [`ExactManifoldSolidBRep`]'s *topology and exact geometry*.
///
/// [`BRepFingerprint`] covers the tessellated solid; this covers the exact B-Rep itself, so a
/// coalescing step that scrambles face/loop/vertex *numbering* without changing the mesh is still
/// caught, and so is any change in the analytic surfaces. Sorting before hashing makes it invariant
/// to topology-id assignment while still committing to every id-independent fact.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExactBRepFingerprint {
    pub vertex_count: usize,
    pub edge_count: usize,
    pub face_count: usize,
    pub loop_count: usize,
    pub coedge_count: usize,
    /// `false` if the exact shell fails its own closed-2-manifold audit.
    pub closed_manifold: bool,
    /// FNV-1a over the *sorted* quantised vertex points.
    pub vertex_hash: u64,
    /// FNV-1a over the *sorted* per-face descriptors (surface kind, sense, loop/coedge sizes).
    pub face_hash: u64,
    /// FNV-1a over the per-face *ordered* coedge (edge id, orientation) sequence — catches loop
    /// rotation/reflection, which is a representation change the sorted hash above cannot see.
    pub loop_hash: u64,
}

impl ExactBRepFingerprint {
    pub fn matches(&self, other: &Self) -> bool {
        self.vertex_count == other.vertex_count
            && self.edge_count == other.edge_count
            && self.face_count == other.face_count
            && self.loop_count == other.loop_count
            && self.coedge_count == other.coedge_count
            && self.closed_manifold == other.closed_manifold
            && self.vertex_hash == other.vertex_hash
            && self.face_hash == other.face_hash
            && self.loop_hash == other.loop_hash
    }

    pub fn summary(&self) -> String {
        format!(
            "v={} e={} f={} loops={} coedges={} closed={} vh={:016x} fh={:016x} lh={:016x}",
            self.vertex_count,
            self.edge_count,
            self.face_count,
            self.loop_count,
            self.coedge_count,
            self.closed_manifold,
            self.vertex_hash,
            self.face_hash,
            self.loop_hash
        )
    }
}

/// One-byte tag for the exact surface variant, part of the face descriptor hash.
fn exact_surface_kind(s: &crate::exact_brep::ExactSurface3D) -> u8 {
    use crate::exact_brep::ExactSurface3D as S;
    match s {
        S::Plane { .. } => 0,
        S::Cylindrical { .. } => 1,
        S::Conical { .. } => 2,
        S::Spherical { .. } => 3,
        S::Toroidal { .. } => 4,
        S::BSplineSurfaceWithKnots { .. } => 5,
    }
}

/// Compute the deterministic [`ExactBRepFingerprint`] of `brep`.
pub fn exact_brep_fingerprint(brep: &ExactManifoldSolidBRep) -> ExactBRepFingerprint {
    let mut points: Vec<[i64; 3]> = brep
        .vertices
        .values()
        .map(|v| [quantise_mm(v.point.x), quantise_mm(v.point.y), quantise_mm(v.point.z)])
        .collect();
    let vertex_count = points.len();
    points.sort_unstable();
    let mut vertex_hash = 0xcbf2_9ce4_8422_2325;
    for q in &points {
        for c in q {
            vertex_hash = fnv1a_u64(vertex_hash, *c as u64);
        }
    }

    let mut descriptors: Vec<(u8, bool, usize, usize)> = Vec::with_capacity(brep.faces.len());
    let mut loop_hash = 0xcbf2_9ce4_8422_2325;
    let mut loop_count = 0usize;
    let mut coedge_count = 0usize;
    for face in brep.faces.values() {
        descriptors.push((
            exact_surface_kind(&face.surface),
            face.same_sense,
            face.bounds.len(),
            face.bounds.iter().map(|b| b.coedges.len()).sum(),
        ));
        for lp in &face.bounds {
            loop_count += 1;
            coedge_count += lp.coedges.len();
            loop_hash = fnv1a_u64(loop_hash, lp.id as u64);
            loop_hash = fnv1a_u64(loop_hash, lp.is_outer_bound as u64);
            for ce in &lp.coedges {
                loop_hash = fnv1a_u64(loop_hash, ce.edge_id as u64);
                loop_hash = fnv1a_u64(loop_hash, ce.orientation as u64);
            }
        }
    }
    descriptors.sort_unstable();
    let mut face_hash = 0xcbf2_9ce4_8422_2325;
    for (kind, sense, loops, coedges) in &descriptors {
        for v in [*kind as u64, *sense as u64, *loops as u64, *coedges as u64] {
            face_hash = fnv1a_u64(face_hash, v);
        }
    }

    ExactBRepFingerprint {
        vertex_count,
        edge_count: brep.edges.len(),
        face_count: brep.faces.len(),
        loop_count,
        coedge_count,
        closed_manifold: brep.outer_shell.is_closed && brep.validate_closed_manifold().is_ok(),
        vertex_hash,
        face_hash,
        loop_hash,
    }
}

pub fn make_box_brep(dx: f64, dy: f64, dz: f64, feature_tag: &str) -> BRepSolid {
    let exact = ExactManifoldSolidBRep::make_exact_box(dx, dy, dz, feature_tag, feature_tag);
    let pts = [
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(dx, 0.0, 0.0),
        Vector3::new(dx, dy, 0.0),
        Vector3::new(0.0, dy, 0.0),
        Vector3::new(0.0, 0.0, dz),
        Vector3::new(dx, 0.0, dz),
        Vector3::new(dx, dy, dz),
        Vector3::new(0.0, dy, dz),
    ];
    let quads: [([usize; 4], [f64; 3]); 6] = [
        ([0, 3, 2, 1], [0.0, 0.0, -1.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
        ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
        ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
        ([3, 0, 4, 7], [-1.0, 0.0, 0.0]),
    ];
    let mut polys = Vec::new();
    for (idx, (q, n)) in quads.iter().enumerate() {
        let surf = AnalyticalSurface::Plane {
            origin: [pts[q[0]].x, pts[q[0]].y, pts[q[0]].z],
            normal: *n,
        };
        polys.push(CsgPoly {
            verts: q.iter().map(|&i| pts[i]).collect(),
            normal: Vector3::from(*n),
            surface: surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: stable_group_key(feature_tag, &surf, idx as u64),
        });
    }
    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    solid.exact_brep = Some(exact);
    solid
}

pub fn make_cylinder_brep(radius: f64, height: f64, center: [f64; 3], axis: [f64; 3], feature_tag: &str) -> BRepSolid {
    let ax_raw = Vector3::from(axis);
    let z = if ax_raw.norm_squared() > 1e-16 {
        ax_raw.normalize()
    } else {
        Vector3::z()
    };
    let hint = if z.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
    let x = (hint - z * hint.dot(&z)).normalize();
    let y = z.cross(&x).normalize();
    let base = Vector3::from(center);

    let placement = crate::exact_brep::Axis2Placement3D::new(Point3::from(base), z, x);
    let exact = ExactManifoldSolidBRep::make_exact_cylinder(radius, height, placement, feature_tag, feature_tag);

    let segs = 40usize;
    let mut bot_ring = Vec::with_capacity(segs);
    let mut top_ring = Vec::with_capacity(segs);
    for i in 0..segs {
        let theta = std::f64::consts::TAU * (i as f64) / (segs as f64);
        let radial = (x * theta.cos() + y * theta.sin()) * radius;
        bot_ring.push(base + radial);
        top_ring.push(base + radial + z * height);
    }

    let mut polys = Vec::new();
    let cyl_surf = AnalyticalSurface::Cylinder {
        origin: center,
        axis: [z.x, z.y, z.z],
        radius,
    };
    let cyl_gk = stable_group_key(feature_tag, &cyl_surf, 1);

    for i in 0..segs {
        let j = (i + 1) % segs;
        let v0 = bot_ring[i];
        let v1 = bot_ring[j];
        let v2 = top_ring[j];
        let v3 = top_ring[i];
        let n = (v1 - v0).cross(&(v2 - v0)).normalize();
        polys.push(CsgPoly {
            verts: vec![v0, v1, v2, v3],
            normal: n,
            surface: cyl_surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: cyl_gk,
        });
    }

    // Bottom cap (reversed winding -> normal -z)
    let bot_surf = AnalyticalSurface::Plane {
        origin: center,
        normal: [-z.x, -z.y, -z.z],
    };
    let mut bot_verts = bot_ring;
    bot_verts.reverse();
    polys.push(CsgPoly {
        verts: bot_verts,
        normal: -z,
        surface: bot_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &bot_surf, 2),
    });

    // Top cap (CCW -> normal +z)
    let top_c = base + z * height;
    let top_surf = AnalyticalSurface::Plane {
        origin: [top_c.x, top_c.y, top_c.z],
        normal: [z.x, z.y, z.z],
    };
    polys.push(CsgPoly {
        verts: top_ring,
        normal: z,
        surface: top_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &top_surf, 3),
    });

    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    if solid.is_watertight {
        solid.volume_mm3 = std::f64::consts::PI * radius * radius * height.abs();
    }
    solid.exact_brep = Some(exact);
    solid
}

/// Build the analytic **sphere** primitive (WP-K7, contract v3.5 D18 #1).
///
/// The returned [`BRepSolid`] is a *faceted* body (one face per latitude band, each carrying the
/// exact `AnalyticalSurface::Sphere` descriptor and a real radial representative normal) whose
/// volume/surface area are the closed forms of the sphere they represent:
/// `V = 4/3*pi*R^3`, `A = 4*pi*R^2`. It deliberately carries **no** `exact_brep`: a full sphere
/// has two degenerate poles and therefore no closed 2-manifold topology in the Dual-Domain
/// representation this kernel validates (a tolerant STEP reader still reconstructs the ball from
/// the faceted shell, and the snapshot reports the degradation per contract D17).
///
/// The UV grid is **adaptive**: the latitude/longitude step is chosen so the chord sagitta
/// `R*(1 - cos(step/2))` stays within [`crate::exact_tessellator::EXACT_TESSELLATION_CHORD_TOL_MM`]
/// (0.05 mm), which is the accuracy the D17 honesty record declares for a faceted delivery
/// (Lead review P1-2). The step is capped so a pathological radius cannot explode the mesh; the
/// cap is documented here and the measured deviation is pinned by the `sphere_delivery_*` test.
/// The body is built directly (vertices + triangles + per-band faces) instead of going through the
/// polygon-soup T-junction healer, so the finer grid stays cheap.
pub fn make_sphere_brep(radius: f64, center: [f64; 3], feature_tag: &str) -> BRepSolid {
    let tol = crate::exact_tessellator::EXACT_TESSELLATION_CHORD_TOL_MM;
    let r = radius;
    let c = Vector3::from(center);
    // A triangle edge between adjacent grid points spans up to `sqrt(2)*step` in angle (u and v
    // steps add in quadrature on the unit sphere), and its chord sagitta is R*(1-cos(theta/2)).
    // Choose `step` so even that worst-case diagonal stays within the declared chord tolerance.
    let chord_step = if r > tol {
        std::f64::consts::SQRT_2 * (1.0 - tol / r).acos()
    } else {
        std::f64::consts::TAU
    };
    // Secondary quality bound: a chord tolerance alone is a poor volume approximation for a small
    // radius (0.05 mm on a 1 mm ball is 5% of R). Cap the angular step as well so the delivered mesh
    // volume tracks the exact closed form to a few 1e-3 relative for every radius, which is what the
    // trend assertion in `sphere_delivery_accuracy_claim_is_met` pins. This is a delivery-quality
    // choice; the D17 accuracy claim itself remains the 0.05 mm chord bound.
    let step = chord_step.min(0.09);
    let n_lat = (std::f64::consts::PI / step).ceil().clamp(12.0, 256.0) as usize;
    let n_lon = (std::f64::consts::TAU / step).ceil().clamp(24.0, 512.0) as usize;

    // Vertex layout: index 0 = south pole, then interior latitude rings (lat = 1..n_lat), then the
    // north pole. `ring(lat, lon)` is only valid for 1 <= lat <= n_lat - 1.
    let mut vertices: Vec<[f64; 3]> = Vec::with_capacity(2 + (n_lat - 1) * n_lon);
    vertices.push([c.x, c.y, c.z - r]);
    let ring_index = |lat: usize, lon: usize| -> usize { 1 + (lat - 1) * n_lon + lon };
    let ring_point = |lat: usize, lon: usize| -> Vector3<f64> {
        let v = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (lat as f64) / (n_lat as f64);
        let u = std::f64::consts::TAU * (lon as f64) / (n_lon as f64);
        c + Vector3::new(u.cos() * v.cos(), u.sin() * v.cos(), v.sin()) * r
    };
    for lat in 1..n_lat {
        for lon in 0..n_lon {
            let p = ring_point(lat, lon);
            vertices.push([p.x, p.y, p.z]);
        }
    }
    let north_index = vertices.len();
    vertices.push([c.x, c.y, c.z + r]);

    let surf = AnalyticalSurface::Sphere { center, radius };
    let mut faces = Vec::with_capacity(n_lat);
    for band in 0..n_lat {
        let first = faces.len();
        let mut triangles: Vec<[usize; 3]> = Vec::with_capacity(n_lon * 2);
        for lon in 0..n_lon {
            let lon1 = (lon + 1) % n_lon;
            if band == 0 {
                // South pole fan. Winding is the mirror of the north fan so the shared ring edges
                // run in opposite directions and the mesh stays 2-manifold.
                triangles.push([0, ring_index(1, lon1), ring_index(1, lon)]);
            } else if band == n_lat - 1 {
                triangles.push([ring_index(n_lat - 1, lon), ring_index(n_lat - 1, lon1), north_index]);
            } else {
                let a = ring_index(band, lon);
                let b = ring_index(band, lon1);
                let d = ring_index(band + 1, lon1);
                let e = ring_index(band + 1, lon);
                triangles.push([a, b, d]);
                triangles.push([a, d, e]);
            }
        }
        // Representative normal: the radial direction at the first triangle's centroid — a real
        // point of the face. The centroid of a full latitude ring lies on the axis, so deriving the
        // normal from the face centroid would degenerate to +/-Z (not radial anywhere but a pole).
        let first_tri = triangles[0];
        let tri_centroid = (Vector3::from(vertices[first_tri[0]])
            + Vector3::from(vertices[first_tri[1]])
            + Vector3::from(vertices[first_tri[2]]))
            / 3.0;
        let normal = (tri_centroid - c).normalize();
        let mut area_sum = 0.0;
        let mut centroid_acc = Vector3::zeros();
        let mut f_min = [f64::INFINITY; 3];
        let mut f_max = [f64::NEG_INFINITY; 3];
        for tri in &triangles {
            let p0 = Vector3::from(vertices[tri[0]]);
            let p1 = Vector3::from(vertices[tri[1]]);
            let p2 = Vector3::from(vertices[tri[2]]);
            let area = 0.5 * (p1 - p0).cross(&(p2 - p0)).norm();
            area_sum += area;
            centroid_acc += (p0 + p1 + p2) / 3.0 * area;
            for p in [p0, p1, p2] {
                for axis in 0..3 {
                    f_min[axis] = f_min[axis].min(p[axis]);
                    f_max[axis] = f_max[axis].max(p[axis]);
                }
            }
        }
        faces.push(BRepFace {
            face_id: (first + 1) as u32,
            surface: surf.clone(),
            triangles,
            normal: [normal.x, normal.y, normal.z],
            centroid: (centroid_acc / area_sum).into(),
            area_mm2: area_sum,
            bbox_min: f_min,
            bbox_max: f_max,
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            cylinder_radius_mm: None,
        });
    }

    // Exact closed forms of the represented surface. The mesh is the *delivery* representation;
    // the volume of the analytic surface it stands for is exact, and the snapshot marks the body as
    // a faceted representation of the analytic sphere (contract D17). The UV grid above keeps the
    // delivered triangles within the declared 0.05 mm chord tolerance.
    let (boundary, non_manifold, misoriented) = validate_triangle_mesh_manifold(&faces);
    let is_watertight = !faces.is_empty() && boundary == 0 && non_manifold == 0 && misoriented == 0;
    BRepSolid {
        name: feature_tag.to_string(),
        vertices,
        faces,
        edges: Vec::new(),
        exact_brep: None,
        volume_mm3: 4.0 / 3.0 * std::f64::consts::PI * r * r * r,
        surface_area_mm2: 4.0 * std::f64::consts::PI * r * r,
        center_of_mass: center,
        bbox_min: [center[0] - r, center[1] - r, center[2] - r],
        bbox_max: [center[0] + r, center[1] + r, center[2] + r],
        is_watertight,
    }
}

/// Build the analytic **cone / frustum** primitive (WP-K7, contract v3.5 D18 #2).
///
/// `center` is the **base** circle centre and the top circle (radius `r2`) is at
/// `center + axis_unit*height`; `r2 == 0` builds the apex cone. The exact Dual-Domain B-Rep
/// (`ExactManifoldSolidBRep::make_exact_cone`) is tessellated by the shared exact tessellator, so
/// the volume is the Gauss boundary integral of the analytic surface — `pi*h*(r1^2 + r1*r2 +
/// r2^2)/3` — not a mesh approximation, and the STEP export writes `CONICAL_SURFACE`.
pub fn make_cone_brep(
    r1: f64,
    r2: f64,
    height: f64,
    center: [f64; 3],
    axis: [f64; 3],
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if r2 <= 1e-12 {
        return make_apex_cone_brep(r1, height, center, axis, feature_tag);
    }
    let placement = primitive_placement(center, axis)?;
    let exact = ExactManifoldSolidBRep::make_exact_cone(r1, r2, height, placement, feature_tag, feature_tag);
    let mut solid = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact);
    refresh_surface_primitive_face_normals(&mut solid);
    Ok(solid)
}

/// Apex cone (`r2 == 0`) as a faceted body (WP-K7, contract v3.5 D18 #2).
///
/// The exact Dual-Domain representation of a frustum needs a closed top loop; at the apex that
/// loop degenerates to a point and the resulting parameter polygon is not a simple rectangle the
/// tessellator can integrate. The apex cone is therefore delivered as a faceted body — one
/// `AnalyticalSurface::Cone` sector face per longitude step, with the exact normal direction
/// available from [`AnalyticalSurface::normal_at`] — whose volume and lateral area are the closed
/// forms of the represented surface (`V = pi*h*r1^2/3`, lateral area `pi*r1*sqrt(r1^2+h^2)`).
/// It carries no `exact_brep`, so the snapshot/STEP layers report the degradation honestly (D17).
pub fn make_apex_cone_brep(
    r1: f64,
    height: f64,
    center: [f64; 3],
    axis: [f64; 3],
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    // The delivered fan must honour the 0.05 mm chord tolerance the faceted D17 record declares,
    // so the sector count follows the base circle's sagitta `r1*(1 - cos(pi/n))` (Lead review P1-2
    // fixes the same class for the sphere; the apex cone is the other faceted primitive).
    let tol = crate::exact_tessellator::EXACT_TESSELLATION_CHORD_TOL_MM;
    let step = if r1 > tol {
        2.0 * (1.0 - tol / r1).acos()
    } else {
        std::f64::consts::TAU
    };
    let n_lon = (std::f64::consts::TAU / step).ceil().clamp(48.0, 512.0) as usize;
    let placement = primitive_placement(center, axis)?;
    let c = placement.location.coords;
    let z = placement.axis_z;
    let x = placement.ref_direction_x;
    let y = placement.axis_y();
    let apex = c + z * height;
    let ring = |lon: usize| -> Vector3<f64> {
        let u = std::f64::consts::TAU * (lon as f64) / (n_lon as f64);
        c + (x * u.cos() + y * u.sin()) * r1
    };
    let surf = AnalyticalSurface::Cone {
        origin: [c.x, c.y, c.z],
        axis: [z.x, z.y, z.z],
        radius: r1,
        semi_angle_deg: (-r1 / height).atan().to_degrees(),
    };
    let mut polys = Vec::with_capacity(n_lon);
    for lon in 0..n_lon {
        let b0 = ring(lon);
        let b1 = ring((lon + 1) % n_lon);
        // Real facet normal of the lateral fan triangle (outward: the winding is b0 -> b1 -> apex).
        let normal = (b1 - b0).cross(&(apex - b0)).try_normalize(1e-12).unwrap_or(z);
        polys.push(CsgPoly {
            verts: vec![b0, b1, apex],
            normal,
            surface: surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: stable_group_key(feature_tag, &surf, lon as u64),
        });
    }
    // Base disk, one face (facing -axis).
    let base_surf = AnalyticalSurface::Plane {
        origin: [c.x, c.y, c.z],
        normal: [-z.x, -z.y, -z.z],
    };
    polys.push(CsgPoly {
        verts: (0..n_lon).rev().map(ring).collect(),
        normal: -z,
        surface: base_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &base_surf, 0),
    });

    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    solid.volume_mm3 = std::f64::consts::PI * r1 * r1 * height / 3.0;
    solid.surface_area_mm2 =
        std::f64::consts::PI * r1 * (r1 * r1 + height * height).sqrt() + std::f64::consts::PI * r1 * r1;
    // Centroid of a solid right cone is 1/4 of the height above the base, measured **along the
    // request axis** (Lead review P1-1: a hard-coded `+Z` shift silently reported the wrong centroid
    // for every non-Z axis and contradicted the OCCT backend).
    let com = c + z * (height * 0.25);
    solid.center_of_mass = [com.x, com.y, com.z];
    Ok(solid)
}

/// Build the analytic **torus** primitive (WP-K7, contract v3.5 D18 #3).
///
/// Exact Dual-Domain B-Rep (genus 1, one `TOROIDAL_SURFACE` face); the volume is the Gauss boundary
/// integral of the analytic torus — `2*pi^2*R*r^2` — and the STEP export writes `TOROIDAL_SURFACE`.
pub fn make_torus_brep(
    major_radius: f64,
    minor_radius: f64,
    center: [f64; 3],
    axis: [f64; 3],
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let placement = primitive_placement(center, axis)?;
    let exact =
        ExactManifoldSolidBRep::make_exact_torus(major_radius, minor_radius, placement, feature_tag, feature_tag);
    let mut solid = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact);
    refresh_surface_primitive_face_normals(&mut solid);
    Ok(solid)
}

/// Replace the representative normal of a full-ring cone/torus face with a **real** unit normal
/// of the analytic surface it represents (WP-K7, contract v3.5 D18).
///
/// The generic exact tessellator derives a face normal from the summed triangle cross products.
/// For a closed ring (a cone sleeve, the single torus face) those radial components cancel, so the
/// stored normal degenerates to the axis direction — a direction that is not even tangent to the
/// surface and would mislead every normal-consuming channel (G1 continuity, render shading, normal
/// selectors). For a surface primitive the honest representative is the analytic normal at one
/// real vertex of the face, so that is what is stored here. Planar caps are left untouched.
fn refresh_surface_primitive_face_normals(solid: &mut BRepSolid) {
    let BRepSolid { faces, vertices, .. } = solid;
    for face in faces.iter_mut() {
        let Some([a, _, _]) = face.triangles.first().copied() else {
            continue;
        };
        let Some(&p) = vertices.get(a) else { continue };
        let p = Vector3::from(p);
        let normal = match &face.surface {
            AnalyticalSurface::Cone {
                origin,
                axis,
                semi_angle_deg,
                ..
            } => {
                let ax = unit_or_z(*axis);
                let d = p - Vector3::from(*origin);
                let axial = d.dot(&ax);
                let radial_vec = d - ax * axial;
                if radial_vec.norm_squared() < 1e-18 {
                    continue;
                }
                let radial_unit = radial_vec.normalize();
                let alpha = semi_angle_deg.to_radians();
                (radial_unit * alpha.cos() - ax * alpha.sin()).normalize()
            }
            AnalyticalSurface::Torus {
                center,
                axis,
                major_radius,
                minor_radius,
            } => {
                let ax = unit_or_z(*axis);
                let d = p - Vector3::from(*center);
                let axial = d.dot(&ax);
                let radial_vec = d - ax * axial;
                if radial_vec.norm_squared() < 1e-18 {
                    continue;
                }
                let cos_v = (radial_vec.norm() - major_radius) / minor_radius;
                let sin_v = axial / minor_radius;
                let v_angle = sin_v.atan2(cos_v);
                (radial_vec.normalize() * v_angle.cos() + ax * v_angle.sin()).normalize()
            }
            _ => continue,
        };
        face.normal = [normal.x, normal.y, normal.z];
    }
}

/// The deterministic local frame the cone/torus constructors use: a unit `axis` and a `+X`
/// reference direction.
///
/// A zero-length axis is an explicit `Err` (contract v3.5.1 erratum / Lead review P1-3): the trait
/// documentation, the appendix and both backends agree that a solid of revolution needs a non-zero
/// axis, instead of silently substituting `+Z`.
fn primitive_placement(center: [f64; 3], axis: [f64; 3]) -> Result<crate::exact_brep::Axis2Placement3D, String> {
    let ax_raw = Vector3::from(axis);
    if ax_raw.norm_squared() <= 1e-24 {
        return Err(format!(
            "surface primitive: axis {axis:?} is zero-length; a solid of revolution needs a non-zero              axis direction (contract v3.5.1 D18.1)"
        ));
    }
    let z = ax_raw.normalize();
    Ok(crate::exact_brep::Axis2Placement3D::new(
        Point3::from(Vector3::from(center)),
        z,
        Vector3::x(),
    ))
}

/// Extrude a 2D polygon along `plane_normal` using the same right-handed local frame
/// `(x, y = z × x, z = normalize(plane_normal))` as `extrude_polygon_exact`.
pub fn extrude_polygon_brep(
    pts_2d: &[[f64; 2]],
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
    distance: f64,
    draft_deg: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if pts_2d.len() < 3 {
        return Err("Extrude polygon requires at least 3 points".into());
    }
    let z = Vector3::from(plane_normal).normalize();
    let hint = if z.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
    let x = (hint - z * hint.dot(&z)).normalize();
    let y = z.cross(&x).normalize();
    let orig = Vector3::from(plane_origin);

    // Ensure CCW order in 2D
    let mut signed_area = 0.0;
    for i in 0..pts_2d.len() {
        let j = (i + 1) % pts_2d.len();
        signed_area += pts_2d[i][0] * pts_2d[j][1] - pts_2d[j][0] * pts_2d[i][1];
    }
    let mut ordered = pts_2d.to_vec();
    if signed_area < 0.0 {
        ordered.reverse();
    }

    let draft_offset = distance * draft_deg.to_radians().tan();
    let n_pts = ordered.len();
    let mut bot_3d = Vec::with_capacity(n_pts);
    let mut top_3d = Vec::with_capacity(n_pts);

    for i in 0..n_pts {
        let p = ordered[i];
        let p_prev = ordered[(i + n_pts - 1) % n_pts];
        let p_next = ordered[(i + 1) % n_pts];
        // A01: inset each *face* by `draft_offset` and use the intersection of the two offset edge
        // lines. The previous code walked the vertex along the corner bisector by `draft_offset`,
        // which inset each face by only `draft_offset * sin(theta/2)` (`/ sqrt(2)` at 90 deg) and
        // made the measured draft angle `atan(tan(alpha) / sqrt(2))`.
        let inset = crate::exact_features::inset_polygon_vertex_by_face_normals(p, p_prev, p_next, draft_offset);

        let b = orig + x * p[0] + y * p[1];
        let t = orig + x * inset[0] + y * inset[1] + z * distance;
        bot_3d.push(b);
        top_3d.push(t);
    }

    let mut polys = Vec::new();
    let bot_surf = AnalyticalSurface::Plane {
        origin: plane_origin,
        normal: [-z.x, -z.y, -z.z],
    };
    let mut bot_rev = bot_3d.clone();
    bot_rev.reverse();
    polys.push(CsgPoly {
        verts: bot_rev,
        normal: -z,
        surface: bot_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &bot_surf, 1),
    });

    let top_o = orig + z * distance;
    let top_surf = AnalyticalSurface::Plane {
        origin: [top_o.x, top_o.y, top_o.z],
        normal: [z.x, z.y, z.z],
    };
    polys.push(CsgPoly {
        verts: top_3d.clone(),
        normal: z,
        surface: top_surf.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key(feature_tag, &top_surf, 2),
    });

    for i in 0..n_pts {
        let j = (i + 1) % n_pts;
        let v0 = bot_3d[i];
        let v1 = bot_3d[j];
        let v2 = top_3d[j];
        let v3 = top_3d[i];
        let n = (v1 - v0).cross(&(v2 - v0)).normalize();
        let surf = AnalyticalSurface::Plane {
            origin: [v0.x, v0.y, v0.z],
            normal: [n.x, n.y, n.z],
        };
        polys.push(CsgPoly {
            verts: vec![v0, v1, v2, v3],
            normal: n,
            surface: surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: stable_group_key(feature_tag, &surf, 10 + i as u64),
        });
    }

    try_build_brep_solid_from_polys(feature_tag, polys)
}

fn invert_polys(polys: &[CsgPoly]) -> Vec<CsgPoly> {
    polys.iter().map(|p| p.flipped()).collect()
}

fn csg_union_polys(a_polys: &[CsgPoly], b_polys: &[CsgPoly]) -> Option<Vec<CsgPoly>> {
    let bsp_a = BspNode::build(a_polys.to_vec())?;
    let bsp_b = BspNode::build(b_polys.to_vec())?;
    let a_out = bsp_b.clip_outside(a_polys);
    let b1 = bsp_a.clip_outside(b_polys);
    let b2 = invert_polys(&bsp_a.clip_outside(&invert_polys(&b1)));
    let mut all = a_out;
    all.extend(b2);
    Some(all)
}

fn poly_overlaps_aabb(poly: &CsgPoly, bmin: [f64; 3], bmax: [f64; 3], pad: f64) -> bool {
    let mut pmin = [f64::INFINITY; 3];
    let mut pmax = [f64::NEG_INFINITY; 3];
    for v in &poly.verts {
        for ax in 0..3 {
            pmin[ax] = pmin[ax].min(v[ax]);
            pmax[ax] = pmax[ax].max(v[ax]);
        }
    }
    pmax[0] >= bmin[0] - pad
        && pmin[0] <= bmax[0] + pad
        && pmax[1] >= bmin[1] - pad
        && pmin[1] <= bmax[1] + pad
        && pmax[2] >= bmin[2] - pad
        && pmin[2] <= bmax[2] + pad
}

/// Perform exact BSP CSG Boolean operation and return `(result_solid, optional_ghost_solid)`.
pub fn boolean_brep(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
) -> Result<(BRepSolid, Option<BRepSolid>), String> {
    boolean_brep_fast(base, tool, op, feature_tag, true)
}

/// Diagnostic provenance of a CSG boolean operation (T13b Exact-First pipeline).
#[derive(Debug, Clone)]
pub struct BooleanDiagnostics {
    pub used_exact_brep: bool,
    pub fallback_reason: Option<String>,
}

/// Fast CSG Boolean variant preserving `ExactManifoldSolidBRep` when exact B-Rep rules apply,
/// allowing internal callers (fillet/chamfer/shell) to skip computing the visualization ghost solid.
pub fn boolean_brep_fast(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
    with_ghost: bool,
) -> Result<(BRepSolid, Option<BRepSolid>), String> {
    let (solid, ghost, _diag) = boolean_brep_with_diagnostics(base, tool, op, feature_tag, with_ghost)?;
    Ok((solid, ghost))
}

/// Reproducibility tracing: `AETHER_TRACE_FP=1` prints an order-invariant geometric fingerprint
/// for the operands and the result of every CSG boolean, so two builds can be diffed to the exact
/// operation where they diverge. Read once, so the cost is a single `getenv` per process.
fn trace_fingerprints() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("AETHER_TRACE_FP").is_ok())
}

fn trace_fp_out(enable: bool, tag: &str, op: ConstructiveOpKind, path: &str, solid: &BRepSolid) {
    if enable {
        eprintln!(
            "[fp] out tag={} op={:?} path={} {}",
            tag,
            op,
            path,
            brep_fingerprint(solid).summary()
        );
    }
}

/// Exact-First CSG Boolean (T13b):
/// 1. Attempts direct analytical exact boolean without BSP when supported;
/// 2. Otherwise runs BSP once and attempts exact dual-domain re-attribution (`coalesce_solid_to_exact_brep_result`
///    for pure planar operands, `coalesce_solid_to_analytic_exact_brep` for curved/multi-axis operands);
/// 3. When exact B-Rep succeeds and its tessellation is closed-manifold watertight, replaces the BSP
///    mesh/volume with the exact tessellation so geometry and volume are single-source;
/// 4. On fallback, explicitly clears `exact_brep = None` and returns a structured `fallback_reason`.
pub fn boolean_brep_with_diagnostics(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
    with_ghost: bool,
) -> Result<(BRepSolid, Option<BRepSolid>, BooleanDiagnostics), String> {
    // WP-18.4 / R03: the request-level deadline is honoured at every boolean boundary, so an
    // over-budget request stops here instead of paying for another BSP pass.
    check_request_deadline("boolean_brep_fast", "the BSP boolean")?;
    let trace = std::env::var("AETHER_TRACE_EXACT").is_ok();
    let fp_trace = trace_fingerprints();
    let mut direct_err: Option<String> = None;
    if fp_trace {
        eprintln!(
            "[fp] in  tag={} op={:?} base[{}] tool[{}]",
            feature_tag,
            op,
            brep_fingerprint(base).summary(),
            brep_fingerprint(tool).summary()
        );
    }

    if let (Some(ea), Some(eb)) = (&base.exact_brep, &tool.exact_brep) {
        match crate::exact_boolean::try_direct_analytic_exact_boolean(ea, eb, op, feature_tag) {
            Ok((exact_res, exact_ghost)) if !exact_res.faces.is_empty() => {
                let exact_solid = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact_res);
                let (b_cnt, nm_cnt, mo_cnt) = validate_triangle_mesh_manifold(&exact_solid.faces);
                if exact_solid.is_watertight && b_cnt == 0 && nm_cnt == 0 && mo_cnt == 0 {
                    let ghost = if with_ghost {
                        if let Some(eg) = exact_ghost {
                            Some(crate::exact_tessellator::tessellate_exact_brep_to_solid(&eg))
                        } else {
                            boolean_brep_bsp(base, tool, op, feature_tag, true)?.1
                        }
                    } else {
                        None
                    };
                    if trace {
                        eprintln!("[exact-first] tag={} op={:?} -> direct_exact OK", feature_tag, op);
                    }
                    trace_fp_out(fp_trace, feature_tag, op, "direct_exact", &exact_solid);
                    return Ok((
                        exact_solid,
                        ghost,
                        BooleanDiagnostics {
                            used_exact_brep: true,
                            fallback_reason: None,
                        },
                    ));
                }
                direct_err = Some(format!(
                    "ERR_DIRECT_EXACT_TESSELLATION_NON_MANIFOLD: tri=({},{},{})",
                    b_cnt, nm_cnt, mo_cnt
                ));
            }
            Ok(_) => {
                direct_err = Some("ERR_DIRECT_EXACT_EMPTY_FACES".into());
            }
            Err(e) => {
                direct_err = Some(e);
            }
        }
    }

    let (mut res_solid, ghost) = boolean_brep_bsp(base, tool, op, feature_tag, with_ghost)?;
    let fallback_reason = if let (Some(ea), Some(eb)) = (&base.exact_brep, &tool.exact_brep) {
        let exact_attempt = if crate::exact_boolean::is_pure_planar_exact_brep(ea)
            && crate::exact_boolean::is_pure_planar_exact_brep(eb)
        {
            match crate::exact_boolean::coalesce_solid_to_exact_brep_result(&res_solid, feature_tag) {
                Ok(ex) if !ex.faces.is_empty() => {
                    let es = crate::exact_tessellator::tessellate_exact_brep_to_solid(&ex);
                    let (b, nm, mo) = validate_triangle_mesh_manifold(&es.faces);
                    if es.is_watertight && b == 0 && nm == 0 && mo == 0 {
                        Ok(ex)
                    } else {
                        crate::exact_boolean::coalesce_solid_to_analytic_exact_brep(&res_solid, feature_tag)
                    }
                }
                _ => crate::exact_boolean::coalesce_solid_to_analytic_exact_brep(&res_solid, feature_tag),
            }
        } else {
            crate::exact_boolean::coalesce_solid_to_analytic_exact_brep(&res_solid, feature_tag)
        };
        match exact_attempt {
            Ok(exact_res) if !exact_res.faces.is_empty() => {
                let exact_solid = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact_res);
                let (b_cnt, nm_cnt, mo_cnt) = validate_triangle_mesh_manifold(&exact_solid.faces);
                if exact_solid.is_watertight && b_cnt == 0 && nm_cnt == 0 && mo_cnt == 0 {
                    if trace {
                        eprintln!(
                            "[exact-first] tag={} op={:?} -> coalesce OK ({} faces)",
                            feature_tag,
                            op,
                            exact_res.faces.len()
                        );
                    }
                    trace_fp_out(fp_trace, feature_tag, op, "coalesce", &exact_solid);
                    return Ok((
                        exact_solid,
                        ghost,
                        BooleanDiagnostics {
                            used_exact_brep: true,
                            fallback_reason: None,
                        },
                    ));
                }
                res_solid.exact_brep = None;
                Some(format!(
                    "ERR_EXACT_TESSELLATION_NON_MANIFOLD: tri=({},{},{})",
                    b_cnt, nm_cnt, mo_cnt
                ))
            }
            Ok(_) => {
                res_solid.exact_brep = None;
                Some("ERR_EXACT_COALESCE_EMPTY_FACES".into())
            }
            Err(e) => {
                res_solid.exact_brep = None;
                Some(format!("ERR_EXACT_COALESCE_FALLBACK: {e}"))
            }
        }
    } else {
        res_solid.exact_brep = None;
        let _ = direct_err;
        Some("ERR_OPERAND_MISSING_EXACT_BREP: base or tool lacks exact_brep".into())
    };

    if trace {
        eprintln!(
            "[exact-first] tag={} op={:?} -> FALLBACK: {}",
            feature_tag,
            op,
            fallback_reason.as_deref().unwrap_or("unknown")
        );
    }
    trace_fp_out(fp_trace, feature_tag, op, "fallback_bsp", &res_solid);
    Ok((
        res_solid,
        ghost,
        BooleanDiagnostics {
            used_exact_brep: false,
            fallback_reason,
        },
    ))
}

/// Pure BSP CSG Boolean engine (never recurses into `exact_boolean`).
pub(crate) fn boolean_brep_bsp(
    base: &BRepSolid,
    tool: &BRepSolid,
    op: ConstructiveOpKind,
    feature_tag: &str,
    with_ghost: bool,
) -> Result<(BRepSolid, Option<BRepSolid>), String> {
    let a_polys = solid_to_csg_polys(base);
    let mut b_polys = solid_to_csg_polys(tool);
    for p in &mut b_polys {
        p.provenance_feature = feature_tag.to_string();
        p.group_key = stable_group_key(feature_tag, &p.surface, p.group_key);
    }

    match op {
        ConstructiveOpKind::BooleanSubtract => {
            // Preserve polygons of base strictly disjoint from tool's AABB untouched so localized
            // cutters (drills, fillets, chamfers) do not fragment unrelated curved surfaces.
            let mut a_near = Vec::with_capacity(a_polys.len());
            let mut a_far = Vec::new();
            for p in &a_polys {
                if poly_overlaps_aabb(p, tool.bbox_min, tool.bbox_max, 1e-2) {
                    a_near.push(p.clone());
                } else {
                    a_far.push(p.clone());
                }
            }
            let a_near_inv = invert_polys(&a_near);
            // Build bsp_a_inv from the full closed base solid so tool clipping never encounters an
            // unclosed surface patch (which could leave outside fragments unclipped), while keeping
            // a_far polygons untouched to avoid fragmenting unrelated curved surfaces.
            let a_inv = invert_polys(&a_polys);
            let bsp_a_inv = BspNode::build(a_inv).ok_or("Base solid empty")?;
            let bsp_b = BspNode::build(b_polys.clone()).ok_or("Tool solid empty")?;

            let a_near_inv_out = bsp_b.clip_outside(&a_near_inv);
            let b1 = bsp_a_inv.clip_outside(&b_polys);
            let b2 = invert_polys(&bsp_a_inv.clip_outside(&invert_polys(&b1)));

            let mut res_polys = a_far;
            res_polys.extend(invert_polys(&a_near_inv_out));
            for p in &b2 {
                let mut fp = p.flipped();
                fp.is_inner_cavity = true;
                fp.provenance_feature = feature_tag.to_string();
                res_polys.push(fp);
            }

            let ghost_solid = if with_ghost {
                let a_inv = invert_polys(&a_polys);
                let b_inv = invert_polys(&b_polys);
                let ghost_polys = csg_union_polys(&a_inv, &b_inv)
                    .map(|u| invert_polys(&u))
                    .unwrap_or_default();
                if !ghost_polys.is_empty() {
                    let gs = try_build_brep_solid_from_polys(&format!("{}_ghost", feature_tag), ghost_polys)?;
                    if gs.volume_mm3 > 1e-6 {
                        Some(gs)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

            let res_solid = try_build_brep_solid_from_polys(feature_tag, res_polys)?;
            Ok((res_solid, ghost_solid))
        }
        ConstructiveOpKind::BooleanUnion => {
            let mut a_near = Vec::with_capacity(a_polys.len());
            let mut a_far = Vec::new();
            for p in &a_polys {
                if poly_overlaps_aabb(p, tool.bbox_min, tool.bbox_max, 2.0) {
                    a_near.push(p.clone());
                } else {
                    a_far.push(p.clone());
                }
            }
            if a_near.is_empty() {
                let mut res_polys = a_far;
                res_polys.extend(b_polys.clone());
                let res_solid = try_build_brep_solid_from_polys(feature_tag, res_polys)?;
                let ghost = try_build_brep_solid_from_polys(&format!("{}_ghost", feature_tag), b_polys)?;
                return Ok((res_solid, Some(ghost)));
            }
            let bsp_a_full = BspNode::build(a_polys.clone()).ok_or("Base solid empty")?;
            let bsp_b = BspNode::build(b_polys.clone()).ok_or("Tool solid empty")?;
            let a_near_out = bsp_b.clip_outside(&a_near);
            let b1 = bsp_a_full.clip_outside(&b_polys);
            let b2 = invert_polys(&bsp_a_full.clip_outside(&invert_polys(&b1)));
            let mut res_polys = a_far;
            res_polys.extend(a_near_out);
            res_polys.extend(b2);
            let res_solid = try_build_brep_solid_from_polys(feature_tag, res_polys)?;
            let ghost = try_build_brep_solid_from_polys(&format!("{}_ghost", feature_tag), b_polys)?;
            Ok((res_solid, Some(ghost)))
        }
        ConstructiveOpKind::BooleanIntersect => {
            let a_inv = invert_polys(&a_polys);
            let b_inv = invert_polys(&b_polys);
            let res_polys = csg_union_polys(&a_inv, &b_inv)
                .map(|u| invert_polys(&u))
                .ok_or("Intersection empty")?;
            let res_solid = try_build_brep_solid_from_polys(feature_tag, res_polys)?;
            Ok((res_solid, None))
        }
        _ => Err(format!("Unsupported boolean op: {:?}", op)),
    }
}

pub fn to_face_metadata(faces: &[BRepFace]) -> Vec<FaceMetadataContract> {
    faces
        .iter()
        .map(|f| FaceMetadataContract {
            face_id: f.face_id,
            surface_kind: f.surface.kind_tag(),
            area_mm2: f.area_mm2,
            centroid_mm: f.centroid,
            normal: f.normal,
            bbox_min_mm: f.bbox_min,
            bbox_max_mm: f.bbox_max,
            provenance_feature: f.provenance_feature.clone(),
            is_inner_cavity: f.is_inner_cavity,
            cylinder_radius_mm: f.cylinder_radius_mm,
            persistent_id: None,
        })
        .collect()
}

pub fn to_edge_metadata(edges: &[BRepEdge]) -> Vec<EdgeMetadataContract> {
    edges
        .iter()
        .map(|e| EdgeMetadataContract {
            edge_id: e.edge_id,
            length_mm: e.length_mm,
            midpoint_mm: e.midpoint,
            tangent: e.tangent,
            dihedral_angle_deg: e.dihedral_angle_deg,
            convexity: e.convexity,
            adjacent_face_ids: e.adjacent_face_ids.clone(),
            persistent_id: None,
        })
        .collect()
}

/// One connected shell (body) of a possibly multi-body solid, as the face ids it is made of.
///
/// A `BRepSolid` may legitimately carry several disjoint bodies — the union of two disjoint `let`
/// solids is the canonical case (register S11). ISO 10303-21 cannot express a shell that is not
/// connected: every body has to be serialised as its own `CLOSED_SHELL` inside its own
/// `MANIFOLD_SOLID_BREP`, so the STEP writer consumes this partition instead of dumping every face
/// into a single shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPartition {
    /// Face ids of this body, ascending — the order the STEP writer emits the faces in.
    pub face_ids: Vec<u32>,
}

impl ShellPartition {
    /// Number of faces in the body.
    pub fn face_count(&self) -> usize {
        self.face_ids.len()
    }
}

/// Union-find over face positions (`0..n`).
struct ShellUnionFind {
    parent: Vec<usize>,
}

impl ShellUnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut i: usize) -> usize {
        while self.parent[i] != i {
            self.parent[i] = self.parent[self.parent[i]];
            i = self.parent[i];
        }
        i
    }

    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

/// Group face positions by the `links` buckets that connect them, then return one ascending
/// `Vec<usize>` per connected component, components ordered by their smallest face position.
///
/// Deterministic on purpose: the STEP entity order must not depend on hash-map iteration, so the
/// callers build `links` from ordered maps and the components are sorted by face id afterwards.
fn shell_components_from_links(len: usize, links: impl IntoIterator<Item = Vec<usize>>) -> Vec<Vec<usize>> {
    let mut uf = ShellUnionFind::new(len);
    for faces in links {
        for pair in faces.windows(2) {
            uf.union(pair[0], pair[1]);
        }
    }
    let mut bodies: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for position in 0..len {
        let root = uf.find(position);
        bodies.entry(root).or_default().push(position);
    }
    let mut components: Vec<Vec<usize>> = bodies.into_values().collect();
    for component in &mut components {
        component.sort_unstable();
    }
    components.sort_by_key(|component| component.first().copied().unwrap_or(usize::MAX));
    components
}

/// Partition an exact B-Rep into its connected shells (bodies) with a union-find over shared
/// vertices and edges (register S11).
///
/// Two faces belong to the same body when they share an **edge** (the standard manifold-shell
/// adjacency) **or** a **vertex** (two sub-shapes that meet at a point are still one connected
/// body). Faces that share neither form separate bodies. A single-body solid yields exactly one
/// partition holding every face, so the single-body STEP path is unchanged.
///
/// The partition is *derived* from the topology the model already carries (`faces`/`edges`); it is
/// deliberately not stored beside `outer_shell`, so the two cannot drift apart.
pub fn partition_exact_brep_shells(exact: &ExactManifoldSolidBRep) -> Vec<ShellPartition> {
    let face_ids: Vec<u32> = exact.faces.keys().copied().collect();
    let position: HashMap<u32, usize> = face_ids.iter().enumerate().map(|(i, &fid)| (fid, i)).collect();
    // Ordered maps keep the union-find input deterministic across runs.
    let mut edge_faces: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut vertex_faces: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (&fid, face) in &exact.faces {
        let fi = position[&fid];
        for lp in &face.bounds {
            for ce in &lp.coedges {
                edge_faces.entry(ce.edge_id).or_default().push(fi);
                if let Some(edge) = exact.edges.get(&ce.edge_id) {
                    vertex_faces.entry(edge.start_vertex_id).or_default().push(fi);
                    vertex_faces.entry(edge.end_vertex_id).or_default().push(fi);
                }
            }
        }
    }
    let links = edge_faces.into_values().chain(vertex_faces.into_values());
    shell_components_from_links(face_ids.len(), links)
        .into_iter()
        .map(|positions| ShellPartition {
            face_ids: positions.into_iter().map(|p| face_ids[p]).collect(),
        })
        .collect()
}

/// Partition a triangulated `BRepSolid` into connected bodies by shared mesh vertex index.
///
/// Used by the `FACETED_BREP` writer: its faces are triangles over the solid's shared vertex array,
/// so two faces sharing a vertex are connected exactly like two B-Rep faces sharing an edge.
/// Returns positions into `solid.faces` (ascending per body, bodies ordered by first position); a
/// single-body solid returns one partition with every position, keeping the existing faceted output
/// byte-identical.
pub fn partition_faceted_brep_bodies(solid: &BRepSolid) -> Vec<Vec<usize>> {
    let mut vertex_faces: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (fi, face) in solid.faces.iter().enumerate() {
        for triangle in &face.triangles {
            for &vertex in triangle {
                vertex_faces.entry(vertex).or_default().push(fi);
            }
        }
    }
    shell_components_from_links(solid.faces.len(), vertex_faces.into_values())
}

pub fn tessellate_brep_solid(solid: &BRepSolid) -> TessellatedSolidContract {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut triangle_face_ids = Vec::new();

    // Collect intersection edge points (edges whose adjacent faces have different provenance_feature)
    let mut feature_map = HashMap::new();
    for f in &solid.faces {
        feature_map.insert(f.face_id, f.provenance_feature.as_str());
    }
    let mut intersection_pts: Vec<Vector3<f64>> = Vec::new();
    for e in &solid.edges {
        if e.adjacent_face_ids.len() >= 2 {
            let p0 = feature_map.get(&e.adjacent_face_ids[0]).copied();
            let p1 = feature_map.get(&e.adjacent_face_ids[1]).copied();
            if p0 != p1 {
                intersection_pts.push(Vector3::from(e.start));
                intersection_pts.push(Vector3::from(e.midpoint));
                intersection_pts.push(Vector3::from(e.end));
            }
        }
    }

    let mut dist_to_intersection = Vec::new();
    for face in &solid.faces {
        for tri in &face.triangles {
            let v0 = Vector3::from(solid.vertices[tri[0]]);
            let v1 = Vector3::from(solid.vertices[tri[1]]);
            let v2 = Vector3::from(solid.vertices[tri[2]]);
            let fn_vec = (v1 - v0)
                .cross(&(v2 - v0))
                .try_normalize(1e-12)
                .unwrap_or_else(|| Vector3::from(face.normal));

            let base_v = (positions.len() / 3) as u32;
            for v in [v0, v1, v2] {
                positions.push(v.x as f32);
                positions.push(v.y as f32);
                positions.push(v.z as f32);
                normals.push(fn_vec.x as f32);
                normals.push(fn_vec.y as f32);
                normals.push(fn_vec.z as f32);
                let d = if intersection_pts.is_empty() {
                    999.0f32
                } else {
                    intersection_pts
                        .iter()
                        .map(|ip| (v - *ip).norm())
                        .fold(f64::INFINITY, f64::min) as f32
                };
                dist_to_intersection.push(d);
            }
            indices.push(base_v);
            indices.push(base_v + 1);
            indices.push(base_v + 2);
            triangle_face_ids.push(face.face_id);
        }
    }

    let mut edge_polylines = Vec::with_capacity(solid.edges.len() * 7);
    for e in &solid.edges {
        edge_polylines.push(e.start[0] as f32);
        edge_polylines.push(e.start[1] as f32);
        edge_polylines.push(e.start[2] as f32);
        edge_polylines.push(e.end[0] as f32);
        edge_polylines.push(e.end[1] as f32);
        edge_polylines.push(e.end[2] as f32);
        edge_polylines.push(e.edge_id as f32);
    }

    TessellatedSolidContract {
        positions,
        normals,
        dist_to_intersection,
        indices,
        triangle_face_ids,
        edge_polylines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_knuckle_carrier_union_and_shutline_split_are_watertight() {
        let box_raw = make_box_brep(88.0, 45.0, 200.0, "kn");
        let kn0 = crate::exact_features::translate_brep_solid(&box_raw, [-44.0, -22.5, -108.0], "kn");
        let carrier = make_cylinder_brep(56.0, 46.0, [0.0, -23.0, 0.0], [0.0, 1.0, 0.0], "carrier");
        let kn1 = boolean_brep_fast(&kn0, &carrier, ConstructiveOpKind::BooleanUnion, "kn", false)
            .unwrap()
            .0;
        let neck_raw = make_box_brep(52.0, 66.0, 68.0, "neck");
        let neck = crate::exact_features::translate_brep_solid(&neck_raw, [-26.0, -4.0, 24.0], "neck");
        let kn = boolean_brep_fast(&kn1, &neck, ConstructiveOpKind::BooleanUnion, "kn", false)
            .unwrap()
            .0;
        assert!(kn1.is_watertight);
        assert!(kn.is_watertight);

        let sections = vec![
            vec![
                [0.0, -20.0, 0.0],
                [0.0, 20.0, 0.0],
                [0.0, 18.0, 30.0],
                [0.0, -18.0, 30.0],
            ],
            vec![
                [60.0, -25.0, 2.0],
                [60.0, 25.0, 2.0],
                [60.0, 22.0, 38.0],
                [60.0, -22.0, 38.0],
            ],
            vec![
                [120.0, -22.0, 4.0],
                [120.0, 22.0, 4.0],
                [120.0, 19.0, 34.0],
                [120.0, -19.0, 34.0],
            ],
        ];
        let guide_rails = vec![vec![[0.0, 0.0, 30.0], [60.0, 0.0, 44.0], [120.0, 0.0, 34.0]]];
        let guided = crate::class_a_surf::loft_with_guide_curves(&sections, &guide_rails, "guided_body").unwrap();
        let split = crate::class_a_surf::split_solid_along_x_shutline(&guided, 60.0, 2.5, "front_fender", "door_shell")
            .unwrap();
        assert!(split.negative_side.is_watertight);
        assert!(split.positive_side.is_watertight);

        let sill_rect = [[0.0, -118.0], [1810.0, -118.0], [1810.0, 0.0], [0.0, 0.0]];
        let sill_exact = crate::exact_boolean::extrude_polygon_exact(
            &sill_rect,
            [1295.0, -35.0, 125.0],
            [0.0, 1.0, 0.0],
            70.0,
            0.0,
            "Rocker_Sill",
        )
        .unwrap();
        let sill0 = crate::exact_tessellator::tessellate_exact_brep_to_solid(&sill_exact);
        let hole = make_cylinder_brep(24.0, 90.0, [1445.0, -45.0, 184.0], [0.0, 1.0, 0.0], "Sill_Hole");
        let sill1 = boolean_brep_fast(
            &sill0,
            &hole,
            ConstructiveOpKind::BooleanSubtract,
            "Sill_Lighten_0",
            false,
        )
        .unwrap()
        .0;
        assert!(sill0.is_watertight);
        assert!(hole.is_watertight);
        assert!(sill1.is_watertight);
    }

    #[test]
    fn test_exact_kernel_and_step_volume_consistency() {
        // 1. Cylindrical primitive matches exact PI * r^2 * h
        let cyl = make_cylinder_brep(12.5, 40.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "CylExact");
        assert!(cyl.is_watertight);
        let cyl_exact = std::f64::consts::PI * 12.5 * 12.5 * 40.0;
        assert!((cyl.volume_mm3 - cyl_exact).abs() < 1e-6);

        let mut solid_ex = cyl.exact_brep.as_ref().unwrap();
        solid_ex.validate_strict_three_curve_consistency(1e-7).unwrap();

        // 2. Analytic blisk (11_HPC) matches CATIA STEP volume (2,817,238.60 mm^3) within 0.1%
        let hpc = crate::mechanical_features::build_exact_blisk_brep(
            135.0,
            190.0,
            285.0,
            46.0,
            12,
            44.0,
            24.0,
            48.0,
            "11_HPC_Rotor_Disk_Stage",
        )
        .unwrap();
        assert!(hpc.is_watertight);
        hpc.exact_brep
            .as_ref()
            .unwrap()
            .validate_strict_three_curve_consistency(1e-4)
            .unwrap();
        assert!(((hpc.volume_mm3 - 2_817_238.60) / 2_817_238.60).abs() < 0.001);

        // 3. Stator ring (05_OGV) matches CATIA STEP volume (17,830,601.77 mm^3) within 0.1%
        let ogv = crate::mechanical_features::build_exact_stator_ring_brep(
            348.0,
            392.0,
            768.0,
            210.0,
            240.0,
            8,
            85.0,
            "05_Bypass_OGV_Stator_Ring",
        )
        .unwrap();
        assert!(ogv.is_watertight);
        let ogv_ex = ogv.exact_brep.as_ref().unwrap();
        ogv_ex.validate_strict_three_curve_consistency(1e-4).unwrap();
        let ogv_tex = crate::exact_tessellator::tessellate_exact_brep_to_solid(ogv_ex);
        assert!(ogv_tex.is_watertight);
        assert!(((ogv.volume_mm3 - 17_830_601.77) / 17_830_601.77).abs() < 0.001);
        assert!(((ogv.volume_mm3 - ogv_tex.volume_mm3) / ogv.volume_mm3).abs() < 1e-6);

        // 4. YBC manifold tube preserves exact Torus+Cylinder STEP tessellation & volume
        let tube = crate::mechanical_features::sweep_ybc_tube_brep(
            &[
                nalgebra::Point3::new(0.0, 0.0, 0.0),
                nalgebra::Point3::new(0.0, 0.0, 145.0),
                nalgebra::Point3::new(140.0, 0.0, 145.0),
                nalgebra::Point3::new(140.0, 110.0, 290.0),
                nalgebra::Point3::new(260.0, 110.0, 290.0),
            ],
            8.5,
            32.0,
            "24_Fuel_Manifold_Tube_YBC",
        )
        .unwrap();
        assert!(tube.is_watertight);
        let tube_ex = tube.exact_brep.as_ref().unwrap();
        assert_eq!(tube_ex.validate_closed_manifold().unwrap(), 0);
        tube_ex.validate_strict_three_curve_consistency(1e-4).unwrap();
        let tube_tex = crate::exact_tessellator::tessellate_exact_brep_to_solid(tube_ex);
        assert!(tube_tex.is_watertight);
        assert!(((tube.volume_mm3 - tube_tex.volume_mm3) / tube.volume_mm3).abs() < 1e-6);

        // 5. Brake rotor preserves all 10 vent holes in exact_brep (4 base + 10 hole faces = 14)
        let mut rotor = crate::exact_features::revolve_profile_brep(
            &[[52.0, -14.0], [175.0, -14.0], [175.0, 14.0], [52.0, 14.0]],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            360.0,
            "30_Brake_Rotor_Slotted",
        )
        .unwrap();
        let expected_rev = std::f64::consts::PI * (175.0 * 175.0 - 52.0 * 52.0) * 28.0;
        assert!((rotor.volume_mm3 - expected_rev).abs() < 1e-4);
        for k in 0..10 {
            let ang = std::f64::consts::TAU * (k as f64 / 10.0);
            let hole = make_cylinder_brep(
                7.5,
                38.0,
                [130.0 * ang.cos(), -19.0, 130.0 * ang.sin()],
                [0.0, 1.0, 0.0],
                "Rotor_Vent_Hole",
            );
            rotor = boolean_brep_fast(
                &rotor,
                &hole,
                ConstructiveOpKind::BooleanSubtract,
                "Rotor_Vent_Hole",
                false,
            )
            .unwrap()
            .0;
        }
        assert!(rotor.is_watertight);
        assert_eq!(rotor.exact_brep.as_ref().map(|e| e.faces.len()), Some(14));
        rotor
            .exact_brep
            .as_ref()
            .unwrap()
            .validate_strict_three_curve_consistency(1e-4)
            .unwrap();

        // 6. Twisted fan blade kernel volume equals exact NURBS tessellation volume
        let fan = crate::mechanical_features::twisted_airfoil_blade_brep(
            182.0,
            756.0,
            142.0,
            205.0,
            0.045,
            0.085,
            14.0,
            56.0,
            36.0,
            16.0,
            true,
            "03_Fan_Blade_Twisted_Ti",
        )
        .unwrap();
        assert!(fan.is_watertight);
        solid_ex = fan.exact_brep.as_ref().unwrap();
        solid_ex.validate_strict_three_curve_consistency(1e-4).unwrap();
        let fan_tex = crate::exact_tessellator::tessellate_exact_brep_to_solid(solid_ex);
        assert!(fan_tex.is_watertight);
        assert!(((fan.volume_mm3 - fan_tex.volume_mm3) / fan.volume_mm3).abs() < 1e-6);

        // 7. Thickened Class-A bucket seat matches CATIA STEP volume (11,250,018.18 mm^3) within 0.1%
        let seat_u_secs = vec![
            vec![
                [0.0, -210.0, 35.0],
                [0.0, -135.0, 5.0],
                [0.0, 0.0, 0.0],
                [0.0, 135.0, 5.0],
                [0.0, 210.0, 35.0],
            ],
            vec![
                [220.0, -205.0, 45.0],
                [220.0, -135.0, 12.0],
                [220.0, 0.0, 8.0],
                [220.0, 135.0, 12.0],
                [220.0, 205.0, 45.0],
            ],
            vec![
                [420.0, -200.0, 85.0],
                [420.0, -135.0, 45.0],
                [420.0, 0.0, 40.0],
                [420.0, 135.0, 45.0],
                [420.0, 200.0, 85.0],
            ],
            vec![
                [505.0, -195.0, 310.0],
                [495.0, -125.0, 310.0],
                [490.0, 0.0, 310.0],
                [495.0, 125.0, 310.0],
                [505.0, 195.0, 310.0],
            ],
            vec![
                [580.0, -145.0, 585.0],
                [575.0, -85.0, 585.0],
                [570.0, 0.0, 585.0],
                [575.0, 85.0, 585.0],
                [580.0, 145.0, 585.0],
            ],
        ];
        let seat_sheet = crate::class_a_surf::GsdSurfaceSheet::from_loft_sections("Seat", &seat_u_secs, 3, 3).unwrap();
        let seat = crate::class_a_surf::exact_thicken_sheet_to_solid(&seat_sheet, 28.0, 18, 18, "seat").unwrap();
        assert!(seat.is_watertight);
        seat.exact_brep
            .as_ref()
            .unwrap()
            .validate_strict_three_curve_consistency(1e-2)
            .unwrap();
        assert!(((seat.volume_mm3 - 11_250_018.18) / 11_250_018.18).abs() < 0.001);
    }

    /// `diagnose_triangle_mesh_open_edges` must enumerate exactly the defects the three
    /// manifold counters count - on an intact solid, a solid with a hole and a solid with a
    /// flipped triangle. This is the drift guard between the two public functions.
    #[test]
    fn test_diagnose_open_edges_matches_manifold_counters() {
        let cube = make_box_brep(10.0, 20.0, 30.0, "diagnose_cube");

        // Intact cube: no defects, diagnostics empty.
        let (b, nm, mo) = validate_triangle_mesh_manifold(&cube.faces);
        assert_eq!((b, nm, mo), (0, 0, 0), "intact cube must be a closed 2-manifold");
        assert!(cube.is_watertight);
        assert!(diagnose_triangle_mesh_open_edges(&cube).is_empty());

        // Deliberately broken: remove one triangle -> exactly three boundary edges.
        let mut holed = cube.clone();
        let face_idx = holed
            .faces
            .iter()
            .position(|f| f.triangles.len() >= 2)
            .expect("cube face with at least two triangles");
        holed.faces[face_idx].triangles.remove(0);
        let (b, nm, mo) = validate_triangle_mesh_manifold(&holed.faces);
        assert_eq!(
            (b, nm, mo),
            (3, 0, 0),
            "dropping one triangle must leave exactly three boundary edges"
        );
        let diags = diagnose_triangle_mesh_open_edges(&holed);
        assert_eq!(
            diags.len(),
            b + nm + mo,
            "diagnostics must enumerate exactly the validator counters"
        );
        assert_eq!(diags.len(), 3);
        for d in &diags {
            assert_eq!(d.kind, "boundary");
            assert_eq!(d.adjacency_count, 1);
            // A surviving half-edge is owned by the face that lost its partner triangle.
            assert_eq!(d.face_ids.len(), 1);
            let owner = holed
                .faces
                .iter()
                .find(|f| f.face_id == d.face_ids[0])
                .expect("diagnostic face id must exist in the solid");
            assert_eq!(d.provenance_features, vec![owner.provenance_feature.clone()]);
            // Auto-deref to &BRepFace for the surface label comparison.
            assert_eq!(d.surface_kinds.len(), 1);
            assert_eq!(d.surface_kinds[0], open_edge_surface_label(owner));
            assert_ne!(d.start, d.end, "diagnostic endpoints must be distinct");
            assert!(d.start.iter().chain(d.end.iter()).all(|c| c.is_finite()));
        }

        // Deliberately broken in a second way: flip one triangle in place -> misoriented edges.
        let mut flipped = cube.clone();
        flipped.faces[face_idx].triangles[0].swap(1, 2);
        let (b, nm, mo) = validate_triangle_mesh_manifold(&flipped.faces);
        assert_eq!((b, nm), (0, 0), "flipping a triangle must not change edge counts");
        assert!(mo > 0, "flipping a triangle must be reported as misoriented");
        let diags = diagnose_triangle_mesh_open_edges(&flipped);
        assert_eq!(
            diags.len(),
            b + nm + mo,
            "diagnostics must enumerate exactly the validator counters"
        );
        assert_eq!(diags.iter().filter(|d| d.kind == "misoriented").count(), mo);
        for d in diags.iter().filter(|d| d.kind == "misoriented") {
            assert_eq!(d.adjacency_count, 2);
            assert_eq!(d.face_ids.len(), 2);
            assert_eq!(d.provenance_features.len(), 2);
            assert_eq!(d.surface_kinds.len(), 2);
            assert!(d.surface_kinds.iter().all(|s| !s.is_empty()));
        }
    }
}
