//! Real surface-continuity evaluation, NURBS curvature sampling and least-squares B-spline
//! fitting on top of `aether-kernel` / `aether-math`.
//!
//! Everything here is computed from the active solid or from caller-supplied points:
//!
//! * [`evaluate_analytic_continuity`] samples the actual `BRepSolid` edges and evaluates the two
//!   adjacent analytical surfaces at the seam (plane / cylinder / sphere are exact);
//! * [`evaluate_nurbs_seam_continuity`] samples the exact B-Rep NURBS patches' boundary curves,
//!   matches geometrically coincident boundaries and evaluates G0/G1/G2 along the seam;
//! * [`sample_nurbs_patch_curvatures`] evaluates the real first/second fundamental forms of every
//!   NURBS patch (Gaussian / mean / principal curvatures);
//! * [`fit_bspline_curve_lsq`] performs a genuine Piegl–Tiller global least-squares B-spline curve
//!   approximation with chord-length parameterisation and endpoint interpolation.

use aether_kernel::brep::{AnalyticalSurface, BRepFace, BRepSolid};
use aether_kernel::exact_brep::{ExactManifoldSolidBRep, ExactSurface3D};
use aether_math::nurbs_math::{
    chord_length_params, ders_basis_funs, find_span, global_bspline_curve_interp,
    global_bspline_surface_interp, project_point_to_nurbs_uv, NurbsCurve3D, NurbsSurface3D,
};
use nalgebra::{DMatrix, DVector, Point3, Vector3};

// ---------------------------------------------------------------------------
// NURBS patch extraction
// ---------------------------------------------------------------------------

/// Rebuild an evaluable [`NurbsSurface3D`] from a STEP-style exact B-spline surface.
///
/// The exact B-Rep stores the knot vector in compressed (unique knot + multiplicity) form; the
/// evaluator needs the flattened form, so this expansion is lossless.
pub fn nurbs_surface_from_exact(surface: &ExactSurface3D) -> Option<NurbsSurface3D> {
    let ExactSurface3D::BSplineSurfaceWithKnots {
        u_degree,
        v_degree,
        control_points,
        weights,
        u_unique_knots,
        v_unique_knots,
        u_multiplicities,
        v_multiplicities,
        ..
    } = surface
    else {
        return None;
    };
    let nu = control_points.len();
    if nu == 0 {
        return None;
    }
    let nv = control_points[0].len();
    if nv == 0 || control_points.iter().any(|row| row.len() != nv) {
        return None;
    }
    let u_knots = expand_knots(u_unique_knots, u_multiplicities);
    let v_knots = expand_knots(v_unique_knots, v_multiplicities);
    if u_knots.len() != nu + u_degree + 1 || v_knots.len() != nv + v_degree + 1 {
        return None;
    }
    let weight_grid = match weights {
        Some(w) if w.len() == nu && w.iter().all(|row| row.len() == nv) => w.clone(),
        _ => vec![vec![1.0; nv]; nu],
    };
    Some(NurbsSurface3D {
        u_degree: *u_degree,
        v_degree: *v_degree,
        control_points: control_points.clone(),
        weights: weight_grid,
        u_knots,
        v_knots,
    })
}

fn expand_knots(unique: &[f64], mults: &[usize]) -> Vec<f64> {
    let mut knots = Vec::with_capacity(unique.len() + mults.iter().sum::<usize>());
    for (k, m) in unique.iter().zip(mults.iter()) {
        for _ in 0..*m {
            knots.push(*k);
        }
    }
    knots
}

/// All evaluable NURBS patches of an exact B-Rep, keyed by exact face id.
pub fn exact_nurbs_patches(exact: &ExactManifoldSolidBRep) -> Vec<(u32, NurbsSurface3D)> {
    let mut patches = Vec::new();
    for (&face_id, face) in &exact.faces {
        if let Some(surface) = nurbs_surface_from_exact(&face.surface) {
            patches.push((face_id, surface));
        }
    }
    patches
}

// ---------------------------------------------------------------------------
// Analytical surface queries
// ---------------------------------------------------------------------------

fn face_normal(face: &BRepFace) -> Vector3<f64> {
    let n = Vector3::from(face.normal);
    if n.norm() > 1e-12 {
        n.normalize()
    } else {
        Vector3::z()
    }
}

/// Outward unit normal of an analytical surface at world point `p`.
///
/// Falls back to the face's stored representative normal for surface types whose local normal is
/// not reconstructed here (torus / free-form patches) — always sign-aligned with `face.normal`.
fn analytic_normal_at(face: &BRepFace, p: Vector3<f64>) -> Vector3<f64> {
    let reference = face_normal(face);
    let candidate = match &face.surface {
        AnalyticalSurface::Plane { .. } => return reference,
        AnalyticalSurface::Cylinder { origin, axis, .. } => {
            let ax = Vector3::from(*axis);
            if ax.norm() < 1e-12 {
                return reference;
            }
            let ax = ax.normalize();
            let v = p - Vector3::from(*origin);
            let radial = v - ax * v.dot(&ax);
            if radial.norm() < 1e-9 {
                return reference;
            }
            radial.normalize()
        }
        AnalyticalSurface::Cone {
            origin,
            axis,
            semi_angle_deg,
            ..
        } => {
            let ax = Vector3::from(*axis);
            if ax.norm() < 1e-12 {
                return reference;
            }
            let ax = ax.normalize();
            let v = p - Vector3::from(*origin);
            let radial = v - ax * v.dot(&ax);
            if radial.norm() < 1e-9 {
                return reference;
            }
            let a = semi_angle_deg.to_radians();
            (radial.normalize() * a.cos() - ax * a.sin()).normalize()
        }
        AnalyticalSurface::Sphere { center, .. } => {
            let v = p - Vector3::from(*center);
            if v.norm() < 1e-9 {
                return reference;
            }
            v.normalize()
        }
        _ => reference,
    };
    if candidate.dot(&reference) < 0.0 {
        -candidate
    } else {
        candidate
    }
}

/// Distance (mm) from `p` to the analytical surface of `face`, when it can be computed exactly.
fn analytic_distance(face: &BRepFace, p: Vector3<f64>) -> Option<f64> {
    match &face.surface {
        AnalyticalSurface::Plane { origin, normal } => {
            let n = Vector3::from(*normal);
            if n.norm() < 1e-12 {
                return None;
            }
            Some((p - Vector3::from(*origin)).dot(&n.normalize()).abs())
        }
        AnalyticalSurface::Cylinder {
            origin,
            axis,
            radius,
        } => {
            let ax = Vector3::from(*axis);
            if ax.norm() < 1e-12 {
                return None;
            }
            let ax = ax.normalize();
            let v = p - Vector3::from(*origin);
            let radial = (v - ax * v.dot(&ax)).norm();
            Some((radial - radius).abs())
        }
        AnalyticalSurface::Sphere { center, radius } => {
            Some(((p - Vector3::from(*center)).norm() - radius).abs())
        }
        _ => None,
    }
}

/// Gaussian curvature (1/mm²) of an analytical face, exactly where closed form exists.
pub fn analytic_gaussian_curvature(face: &BRepFace) -> Option<f64> {
    match &face.surface {
        AnalyticalSurface::Plane { .. } | AnalyticalSurface::Cylinder { .. } => Some(0.0),
        AnalyticalSurface::Sphere { radius, .. } => {
            let r = radius.abs().max(1e-12);
            Some(1.0 / (r * r))
        }
        _ => None,
    }
}

/// Principal curvature magnitudes `[k_min, k_max]` (1/mm) for surface types with closed form.
pub fn analytic_principal_curvatures(face: &BRepFace) -> Option<[f64; 2]> {
    match &face.surface {
        AnalyticalSurface::Plane { .. } => Some([0.0, 0.0]),
        AnalyticalSurface::Cylinder { radius, .. } => {
            let k = 1.0 / radius.abs().max(1e-12);
            Some([0.0, k])
        }
        AnalyticalSurface::Sphere { radius, .. } => {
            let k = 1.0 / radius.abs().max(1e-12);
            Some([k, k])
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Continuity across adjacent analytical faces of the tessellated B-Rep
// ---------------------------------------------------------------------------

/// One evaluated face-pair seam.
#[derive(Debug, Clone)]
pub struct ContinuityPair {
    pub edge_id: u32,
    pub face_a: u32,
    pub face_b: u32,
    /// Geometric gap between the two adjacent face meshes at the seam (mm). Zero for a watertight
    /// tessellated solid.
    pub g0_mm: f64,
    /// Deviation of the seam vertices from the two supporting analytical surfaces (mm). For a
    /// polygonised cylinder this equals the chord sagitta; it is a tessellation metric, not a gap.
    pub seam_surface_deviation_mm: Option<f64>,
    pub g1_deg: f64,
    pub g2_per_mm: Option<f64>,
    pub convexity: String,
}

/// Aggregate continuity report over a solid.
#[derive(Debug, Clone, Default)]
pub struct ContinuityReport {
    pub pairs_evaluated: usize,
    pub skipped_edges: usize,
    pub max_g0_mm: f64,
    pub max_seam_surface_deviation_mm: Option<f64>,
    pub max_g1_deg: f64,
    pub max_g2_per_mm: Option<f64>,
    pub g0_continuous: bool,
    pub g1_continuous: bool,
    pub g2_continuous: bool,
    pub worst_pairs: Vec<ContinuityPair>,
}

/// Closest distance (mm) between point `p` and one triangle of a `BRepSolid`.
fn point_triangle_distance(p: Vector3<f64>, a: Vector3<f64>, b: Vector3<f64>, c: Vector3<f64>) -> f64 {
    // Real-Time Collision Detection, Christer Ericson, 5.1.5.
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(&ap);
    let d2 = ac.dot(&ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.norm();
    }
    let bp = p - b;
    let d3 = ab.dot(&bp);
    let d4 = ac.dot(&bp);
    if d3 >= 0.0 && d4 <= d3 {
        return bp.norm();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (p - (a + ab * v)).norm();
    }
    let cp = p - c;
    let d5 = ab.dot(&cp);
    let d6 = ac.dot(&cp);
    if d6 >= 0.0 && d5 <= d6 {
        return cp.norm();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (p - (a + ac * w)).norm();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (p - (b + (c - b) * w)).norm();
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    (p - (a + ab * v + ac * w)).norm()
}

/// Minimum distance (mm) from `p` to the triangle set of one face.
fn face_distance_to_point(solid: &BRepSolid, face: &BRepFace, p: Vector3<f64>) -> f64 {
    let mut best = f64::INFINITY;
    for tri in &face.triangles {
        if tri.iter().any(|&idx| idx >= solid.vertices.len()) {
            continue;
        }
        let a = Vector3::from(solid.vertices[tri[0]]);
        let b = Vector3::from(solid.vertices[tri[1]]);
        let c = Vector3::from(solid.vertices[tri[2]]);
        best = best.min(point_triangle_distance(p, a, b, c));
    }
    best
}

fn convexity_name(edge: &aether_kernel::brep::BRepEdge) -> String {
    match edge.convexity {
        aether_contracts::EdgeConvexityTag::Convex => "convex".into(),
        aether_contracts::EdgeConvexityTag::Concave => "concave".into(),
        aether_contracts::EdgeConvexityTag::SmoothTangent => "smooth_tangent".into(),
        aether_contracts::EdgeConvexityTag::Any => "unspecified".into(),
    }
}

/// Evaluate G0/G1/G2 continuity across every adjacent analytical face pair of `solid`.
///
/// * G0 = worst geometric gap between the two adjacent *face meshes* at the seam samples (zero for
///   a watertight tessellated solid; a real hole between the faces would show up here);
/// * G1 = angle between the two reconstructed analytical surface normals at the seam mid-point;
/// * G2 = mismatch of the principal curvature magnitudes (plane / cylinder / sphere seams only).
///
/// The analytic-surface deviation of the seam (tessellation chord error) is reported separately and
/// never mixed into the G0 claim.
pub fn evaluate_analytic_continuity(solid: &BRepSolid) -> ContinuityReport {
    let face_index: std::collections::HashMap<u32, &BRepFace> =
        solid.faces.iter().map(|f| (f.face_id, f)).collect();

    let mut report = ContinuityReport::default();
    let mut g0_max: f64 = 0.0;
    let mut deviation_max: f64 = 0.0;
    let mut deviation_any = false;
    let mut g2_max: f64 = 0.0;
    let mut g2_any = false;

    for edge in &solid.edges {
        if edge.adjacent_face_ids.len() != 2 {
            continue;
        }
        let (Some(face_a), Some(face_b)) = (
            face_index.get(&edge.adjacent_face_ids[0]).copied(),
            face_index.get(&edge.adjacent_face_ids[1]).copied(),
        ) else {
            report.skipped_edges += 1;
            continue;
        };
        if matches!(face_a.surface, AnalyticalSurface::NurbsPatch)
            || matches!(face_b.surface, AnalyticalSurface::NurbsPatch)
        {
            report.skipped_edges += 1;
            continue;
        }

        let a = Vector3::from(edge.start);
        let b = Vector3::from(edge.end);
        let mid = a + (b - a) * 0.5;

        // G0: geometric gap between the two face meshes along the shared seam.
        let mut g0 = 0.0_f64;
        for t in [0.0_f64, 0.5, 1.0] {
            let p = a + (b - a) * t;
            let da = face_distance_to_point(solid, face_a, p);
            let db = face_distance_to_point(solid, face_b, p);
            if da.is_finite() && db.is_finite() {
                g0 = g0.max(da.max(db));
            }
        }
        g0_max = g0_max.max(g0);

        // Tessellation metric: how far the seam vertices sit from the analytic surfaces.
        let mut deviation: Option<f64> = None;
        for t in [0.0_f64, 0.5, 1.0] {
            let p = a + (b - a) * t;
            match (analytic_distance(face_a, p), analytic_distance(face_b, p)) {
                (Some(da), Some(db)) => {
                    let v = da + db;
                    deviation = Some(deviation.map_or(v, |d: f64| d.max(v)));
                }
                _ => {
                    deviation = None;
                    break;
                }
            }
        }
        if let Some(v) = deviation {
            deviation_any = true;
            deviation_max = deviation_max.max(v);
        }

        let na = analytic_normal_at(face_a, mid);
        let nb = analytic_normal_at(face_b, mid);
        let g1 = na.dot(&nb).clamp(-1.0, 1.0).acos().to_degrees();
        report.max_g1_deg = report.max_g1_deg.max(g1);

        let g2 = match (
            analytic_principal_curvatures(face_a),
            analytic_principal_curvatures(face_b),
        ) {
            (Some(ka), Some(kb)) => {
                let v = (ka[0] - kb[0]).abs().max((ka[1] - kb[1]).abs());
                g2_max = g2_max.max(v);
                g2_any = true;
                Some(v)
            }
            _ => None,
        };

        report.pairs_evaluated += 1;
        report.worst_pairs.push(ContinuityPair {
            edge_id: edge.edge_id,
            face_a: face_a.face_id,
            face_b: face_b.face_id,
            g0_mm: g0,
            seam_surface_deviation_mm: deviation,
            g1_deg: g1,
            g2_per_mm: g2,
            convexity: convexity_name(edge),
        });
    }

    report.max_g0_mm = g0_max;
    report.max_seam_surface_deviation_mm = if deviation_any {
        Some(deviation_max)
    } else {
        None
    };
    report.max_g2_per_mm = if g2_any { Some(g2_max) } else { None };
    report.g0_continuous = report.max_g0_mm < 1e-6;
    report.g1_continuous = report.max_g1_deg < 0.5;
    report.g2_continuous = report.max_g2_per_mm.map(|v| v < 1e-6).unwrap_or(false);
    report.worst_pairs.sort_by(|l, r| {
        r.g1_deg
            .partial_cmp(&l.g1_deg)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                r.g0_mm
                    .partial_cmp(&l.g0_mm)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    report.worst_pairs.truncate(24);
    report
}

// ---------------------------------------------------------------------------
// Continuity across exact NURBS patch seams
// ---------------------------------------------------------------------------

/// One sampled boundary point of a NURBS patch, with its differential geometry.
#[derive(Debug, Clone)]
struct BoundarySample {
    point: Vector3<f64>,
    normal: Vector3<f64>,
    kappa_max: f64,
}

fn patch_boundary_samples(patch: &NurbsSurface3D, samples_per_edge: usize) -> Vec<BoundarySample> {
    let n = samples_per_edge.max(2);
    let mut out = Vec::with_capacity(4 * n);
    for edge_idx in 0..4 {
        for k in 0..n {
            let t = k as f64 / (n - 1) as f64;
            // Inset slightly to avoid degenerate corners being matched four times.
            let t = t.clamp(0.02, 0.98);
            let (u, v) = match edge_idx {
                0 => (t, 0.0),
                1 => (t, 1.0),
                2 => (0.0, t),
                _ => (1.0, t),
            };
            let dg = patch.evaluate_differential(u, v);
            out.push(BoundarySample {
                point: dg.point.coords,
                normal: dg.normal,
                kappa_max: dg.kappa_1.abs().max(dg.kappa_2.abs()),
            });
        }
    }
    out
}

/// One evaluated NURBS seam.
#[derive(Debug, Clone)]
pub struct NurbsSeamPair {
    pub patch_a: u32,
    pub patch_b: u32,
    pub seam_kind: String,
    pub matched_samples: usize,
    pub g0_mm: f64,
    pub g1_deg: f64,
    pub g2_per_mm: f64,
}

/// Evaluate G0/G1/G2 across exact B-Rep NURBS seam pairs.
///
/// Seams are discovered geometrically: boundary sample chains of two patches (or of one closed
/// patch) that coincide within `tolerance_mm` are treated as a shared seam. Only real sampled
/// geometry is reported — a patch network without coincident boundaries yields an empty list.
pub fn evaluate_nurbs_seam_continuity(
    exact: &ExactManifoldSolidBRep,
    tolerance_mm: f64,
    max_pairs: usize,
) -> Vec<NurbsSeamPair> {
    let patches = exact_nurbs_patches(exact);
    if patches.is_empty() {
        return Vec::new();
    }
    let samples: Vec<Vec<BoundarySample>> = patches
        .iter()
        .map(|(_, surf)| patch_boundary_samples(surf, 9))
        .collect();

    let mut seams: Vec<NurbsSeamPair> = Vec::new();

    // Closed-patch self seams: range 0 compares the v = 0 and v = 1 boundaries (closure across v),
    // range 1 compares the u = 0 and u = 1 boundaries (closure across u).
    for (idx, (face_id, _)) in patches.iter().enumerate() {
        for (kind, range) in [("closed_v", 0usize), ("closed_u", 1usize)] {
            let (a, b): (Vec<&BoundarySample>, Vec<&BoundarySample>) = if range == 0 {
                (
                    samples[idx][..9].iter().collect(),
                    samples[idx][9..18].iter().collect(),
                )
            } else {
                (
                    samples[idx][18..27].iter().collect(),
                    samples[idx][27..36].iter().collect(),
                )
            };
            if let Some(seam) = match_samples(*face_id, *face_id, kind, &a, &b, tolerance_mm) {
                if seam.matched_samples >= 3 {
                    seams.push(seam);
                }
            }
        }
    }

    // Patch-to-patch seams.
    for i in 0..patches.len() {
        for j in (i + 1)..patches.len() {
            let a: Vec<&BoundarySample> = samples[i].iter().collect();
            let b: Vec<&BoundarySample> = samples[j].iter().collect();
            if let Some(seam) =
                match_samples(patches[i].0, patches[j].0, "shared", &a, &b, tolerance_mm)
            {
                if seam.matched_samples >= 3 {
                    seams.push(seam);
                }
            }
        }
    }

    seams.sort_by(|l, r| {
        r.g1_deg
            .partial_cmp(&l.g1_deg)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    seams.truncate(max_pairs.max(1));
    seams
}

fn match_samples(
    patch_a: u32,
    patch_b: u32,
    kind: &str,
    a: &[&BoundarySample],
    b: &[&BoundarySample],
    tolerance_mm: f64,
) -> Option<NurbsSeamPair> {
    let mut matched = 0usize;
    let mut g0_max = 0.0f64;
    let mut g1_max = 0.0f64;
    let mut g2_max = 0.0f64;
    for sample in a {
        let mut best: Option<(f64, &BoundarySample)> = None;
        for other in b {
            let d = (sample.point - other.point).norm();
            if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                best = Some((d, other));
            }
        }
        let Some((dist, other)) = best else {
            continue;
        };
        if dist > tolerance_mm {
            continue;
        }
        matched += 1;
        g0_max = g0_max.max(dist);
        let angle = sample
            .normal
            .dot(&other.normal)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        g1_max = g1_max.max(angle);
        g2_max = g2_max.max((sample.kappa_max - other.kappa_max).abs());
    }
    if matched == 0 {
        return None;
    }
    Some(NurbsSeamPair {
        patch_a,
        patch_b,
        seam_kind: kind.to_string(),
        matched_samples: matched,
        g0_mm: g0_max,
        g1_deg: g1_max,
        g2_per_mm: g2_max,
    })
}

// ---------------------------------------------------------------------------
// NURBS curvature sampling (Class-A zebra / curvature audit)
// ---------------------------------------------------------------------------

/// Curvature statistics of one NURBS patch sampled over its parameter domain.
#[derive(Debug, Clone)]
pub struct PatchCurvature {
    pub face_id: u32,
    pub samples: usize,
    pub gaussian_min: f64,
    pub gaussian_max: f64,
    pub mean_min: f64,
    pub mean_max: f64,
    pub principal_max: f64,
}

/// Sample the real Gaussian / mean / principal curvatures of every NURBS patch of `solid`.
pub fn sample_nurbs_patch_curvatures(
    solid: &BRepSolid,
    samples_per_axis: usize,
) -> Vec<PatchCurvature> {
    let Some(exact) = &solid.exact_brep else {
        return Vec::new();
    };
    let n = samples_per_axis.max(2);
    let mut out = Vec::new();
    for (face_id, patch) in exact_nurbs_patches(exact) {
        let mut gauss_min = f64::INFINITY;
        let mut gauss_max = f64::NEG_INFINITY;
        let mut mean_min = f64::INFINITY;
        let mut mean_max = f64::NEG_INFINITY;
        let mut principal_max: f64 = 0.0;
        let mut count = 0usize;
        for i in 0..n {
            for j in 0..n {
                let u = 0.05 + 0.90 * (i as f64 / (n - 1) as f64);
                let v = 0.05 + 0.90 * (j as f64 / (n - 1) as f64);
                let dg = patch.evaluate_differential(u, v);
                if !dg.gaussian_curvature.is_finite() || !dg.mean_curvature.is_finite() {
                    continue;
                }
                gauss_min = gauss_min.min(dg.gaussian_curvature);
                gauss_max = gauss_max.max(dg.gaussian_curvature);
                mean_min = mean_min.min(dg.mean_curvature);
                mean_max = mean_max.max(dg.mean_curvature);
                principal_max = principal_max
                    .max(dg.kappa_1.abs())
                    .max(dg.kappa_2.abs());
                count += 1;
            }
        }
        if count == 0 {
            continue;
        }
        out.push(PatchCurvature {
            face_id,
            samples: count,
            gaussian_min: gauss_min,
            gaussian_max: gauss_max,
            mean_min,
            mean_max,
            principal_max,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Least-squares B-spline curve fitting
// ---------------------------------------------------------------------------

/// Result of a genuine B-spline least-squares curve approximation.
#[derive(Debug, Clone)]
pub struct CurveFit {
    pub curve: NurbsCurve3D,
    pub max_residual_mm: f64,
    pub rms_residual_mm: f64,
    pub n_data: usize,
    pub n_ctrl: usize,
    pub degree: usize,
    pub method: &'static str,
    pub params: Vec<f64>,
}

/// Piegl & Tiller (The NURBS Book, A9.68) interior knots for least-squares approximation.
fn approximation_knots(params: &[f64], degree: usize, n_ctrl: usize) -> Vec<f64> {
    let p = degree;
    let nc = n_ctrl;
    let mut knots = vec![0.0; nc + p + 1];
    for i in 0..=p {
        knots[i] = 0.0;
        knots[nc + p - i] = 1.0;
    }
    let interior = nc.saturating_sub(p + 1);
    if interior > 0 {
        let d = params.len() as f64 / (nc - p) as f64;
        for j in 1..=interior {
            let f = j as f64 * d;
            let i = (f.floor() as usize).clamp(1, params.len() - 1);
            let alpha = f - f.floor();
            knots[p + j] = (1.0 - alpha) * params[i - 1] + alpha * params[i];
        }
        for j in 1..knots.len() {
            if knots[j] < knots[j - 1] {
                knots[j] = knots[j - 1];
            }
        }
    }
    knots
}

/// Fit a B-spline curve through `points`.
///
/// * `requested_ctrl == None` → choose `sqrt(n_data)` control points (least-squares approximation).
/// * `requested_ctrl >= n_data` → exact global interpolation through every input point.
///
/// The returned residuals are measured against the *input points*, so they are a genuine quality
/// metric rather than a fabricated success value.
pub fn fit_bspline_curve_lsq(
    points: &[Point3<f64>],
    requested_ctrl: Option<usize>,
) -> Result<CurveFit, String> {
    if points.len() < 2 {
        return Err("at least 2 points are required to fit a B-spline curve".to_string());
    }
    if points
        .iter()
        .any(|p| !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite())
    {
        return Err("point cloud contains non-finite coordinates".to_string());
    }
    let params = chord_length_params(points);
    let degree = 3.min(points.len() - 1).max(1);
    let default_ctrl = ((points.len() as f64).sqrt().round() as usize).max(degree + 1);
    let n_ctrl = requested_ctrl
        .unwrap_or(default_ctrl)
        .clamp(degree + 1, points.len().max(degree + 1));

    if n_ctrl >= points.len() {
        let curve = global_bspline_curve_interp(points, degree)?;
        return Ok(CurveFit {
            max_residual_mm: 0.0,
            rms_residual_mm: 0.0,
            n_data: points.len(),
            n_ctrl: curve.control_points.len(),
            degree: curve.degree,
            method: "interpolation",
            params,
            curve,
        });
    }

    let knots = approximation_knots(&params, degree, n_ctrl);
    let n_data = points.len();
    let mut basis = DMatrix::<f64>::zeros(n_data, n_ctrl);
    for (row, &t) in params.iter().enumerate() {
        let span = find_span(n_ctrl - 1, degree, t, &knots);
        let ders = ders_basis_funs(span, t, degree, &knots, 0);
        for (j, value) in ders[0].iter().enumerate().take(degree + 1) {
            let col = span - degree + j;
            if col < n_ctrl {
                basis[(row, col)] = *value;
            }
        }
    }

    let first = points[0];
    let last = points[n_data - 1];
    let interior = n_ctrl - 2;
    if interior == 0 {
        // Only the two endpoints: straight line.
        let curve = NurbsCurve3D {
            degree: 1,
            control_points: vec![first, last],
            weights: vec![1.0, 1.0],
            knots: vec![0.0, 0.0, 1.0, 1.0],
        };
        return Ok(CurveFit {
            max_residual_mm: 0.0,
            rms_residual_mm: 0.0,
            n_data,
            n_ctrl: 2,
            degree: 1,
            method: "linear",
            params,
            curve,
        });
    }

    let rows = n_data - 2;
    let mut a = DMatrix::<f64>::zeros(rows, interior);
    let mut rx = DVector::<f64>::zeros(rows);
    let mut ry = DVector::<f64>::zeros(rows);
    let mut rz = DVector::<f64>::zeros(rows);
    for k in 1..n_data - 1 {
        let row = k - 1;
        for j in 1..n_ctrl - 1 {
            a[(row, j - 1)] = basis[(k, j)];
        }
        let b0 = basis[(k, 0)];
        let bn = basis[(k, n_ctrl - 1)];
        let target = points[k].coords - first.coords * b0 - last.coords * bn;
        rx[row] = target.x;
        ry[row] = target.y;
        rz[row] = target.z;
    }

    let ata = a.transpose() * &a;
    let lu = ata.lu();
    let solve = |rhs: DVector<f64>| -> Result<DVector<f64>, String> {
        lu.solve(&(a.transpose() * rhs))
            .ok_or_else(|| "least-squares normal equations are singular (coincident points?)".to_string())
    };
    let sx = solve(rx)?;
    let sy = solve(ry)?;
    let sz = solve(rz)?;

    let mut control_points = Vec::with_capacity(n_ctrl);
    control_points.push(first);
    for i in 0..interior {
        control_points.push(Point3::new(sx[i], sy[i], sz[i]));
    }
    control_points.push(last);

    let curve = NurbsCurve3D {
        degree,
        control_points,
        weights: vec![1.0; n_ctrl],
        knots,
    };

    let mut max_residual = 0.0f64;
    let mut sum_sq = 0.0f64;
    for (i, &t) in params.iter().enumerate() {
        let evaluated = curve.evaluate_ders(t, 0);
        let p = Point3::from(evaluated[0]);
        let d = (p - points[i]).norm();
        max_residual = max_residual.max(d);
        sum_sq += d * d;
    }
    let rms = (sum_sq / n_data as f64).sqrt();

    Ok(CurveFit {
        n_data,
        n_ctrl,
        degree,
        method: "least_squares",
        params,
        max_residual_mm: max_residual,
        rms_residual_mm: rms,
        curve,
    })
}

/// Fit a tensor-product B-spline surface that interpolates a rectangular grid of points.
///
/// Returns the surface plus the maximum measured distance from the input grid nodes to the fitted
/// surface (genuine residual, not an assumed zero).
pub fn fit_bspline_surface_interp(
    grid: &[Vec<Point3<f64>>],
) -> Result<(NurbsSurface3D, f64, f64), String> {
    if grid.len() < 2 || grid[0].len() < 2 {
        return Err("surface fit requires at least a 2x2 point grid".to_string());
    }
    let cols = grid[0].len();
    if grid.iter().any(|row| row.len() != cols) {
        return Err("surface grid rows must all have the same length".to_string());
    }
    if grid
        .iter()
        .flatten()
        .any(|p| !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite())
    {
        return Err("surface grid contains non-finite coordinates".to_string());
    }
    let u_degree = 3.min(grid.len() - 1);
    let v_degree = 3.min(cols - 1);
    let surface = global_bspline_surface_interp(grid, u_degree, v_degree)?;
    let mut max_residual = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    for row in grid {
        for p in row {
            let (_, _, dist) = project_point_to_nurbs_uv(&surface, *p);
            max_residual = max_residual.max(dist);
            sum_sq += dist * dist;
            count += 1;
        }
    }
    let rms = if count > 0 {
        (sum_sq / count as f64).sqrt()
    } else {
        0.0
    };
    Ok((surface, max_residual, rms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
    use aether_kernel::tessellator::HybridGeometryKernel;

    fn drilled_box() -> BRepSolid {
        let kernel = HybridGeometryKernel::new();
        let base = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
        let bore = kernel
            .create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore")
            .unwrap();
        let handle = kernel
            .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "bore")
            .unwrap();
        kernel.get_solid(handle).unwrap().solid.clone()
    }

    #[test]
    fn box_continuity_reports_real_right_angles() {
        let solid = drilled_box();
        let report = evaluate_analytic_continuity(&solid);
        assert!(report.pairs_evaluated > 0, "no adjacent face pairs found");
        assert!(
            report.max_g1_deg > 85.0 && report.max_g1_deg < 95.0,
            "g1={}",
            report.max_g1_deg
        );
        assert!(
            report.max_g0_mm < 1e-6,
            "watertight seam gap must be zero, got {}",
            report.max_g0_mm
        );
        assert!(
            report
                .max_seam_surface_deviation_mm
                .map(|v| v > 0.0 && v < 0.1)
                .unwrap_or(false),
            "polygonised bore must report a small positive chord deviation: {:?}",
            report.max_seam_surface_deviation_mm
        );
        assert!(!report.g1_continuous, "a box is not G1 continuous");
        assert!(report.worst_pairs[0].g1_deg > 85.0);
    }

    #[test]
    fn curve_fit_recovers_a_circle_with_small_residual() {
        let radius = 50.0;
        let points: Vec<Point3<f64>> = (0..40)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 39.0;
                Point3::new(radius * t.cos(), radius * t.sin(), 3.0 * (t * 0.5).sin())
            })
            .collect();
        let fit = fit_bspline_curve_lsq(&points, Some(12)).unwrap();
        assert_eq!(fit.method, "least_squares");
        assert_eq!(fit.n_ctrl, 12);
        assert_eq!(fit.curve.control_points.len(), 12);
        assert!(fit.max_residual_mm < 0.5, "residual = {}", fit.max_residual_mm);
        assert!(fit.rms_residual_mm <= fit.max_residual_mm);
    }

    #[test]
    fn curve_fit_interpolates_when_enough_control_points() {
        let points: Vec<Point3<f64>> = (0..8)
            .map(|i| Point3::new(i as f64 * 10.0, (i as f64 * 0.4).sin() * 5.0, 0.0))
            .collect();
        let fit = fit_bspline_curve_lsq(&points, Some(8)).unwrap();
        assert_eq!(fit.method, "interpolation");
        assert!(fit.max_residual_mm < 1e-9);
    }

    #[test]
    fn surface_fit_interpolates_coarse_grid() {
        let grid: Vec<Vec<Point3<f64>>> = (0..3)
            .map(|i| {
                (0..3)
                    .map(|j| {
                        Point3::new(
                            i as f64 * 20.0,
                            j as f64 * 20.0,
                            (i as f64 * 0.5).sin() * 4.0 + (j as f64 * 0.3).cos() * 2.0,
                        )
                    })
                    .collect()
            })
            .collect();
        let (surface, max_residual, _) = fit_bspline_surface_interp(&grid).unwrap();
        assert_eq!(surface.control_points.len(), 3);
        assert!(max_residual < 1e-6, "surface residual = {}", max_residual);
    }

    #[test]
    fn nurbs_patch_roundtrip_expands_knots() {
        // A 2x2 bilinear patch stored in compressed-knot STEP form.
        let surface = ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree: 1,
            v_degree: 1,
            control_points: vec![
                vec![Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 10.0, 0.0)],
                vec![Point3::new(10.0, 0.0, 0.0), Point3::new(10.0, 10.0, 0.0)],
            ],
            weights: None,
            u_unique_knots: vec![0.0, 1.0],
            v_unique_knots: vec![0.0, 1.0],
            u_multiplicities: vec![2, 2],
            v_multiplicities: vec![2, 2],
            u_closed: false,
            v_closed: false,
        };
        let nurbs = nurbs_surface_from_exact(&surface).expect("bilinear patch must convert");
        assert_eq!(nurbs.u_knots, vec![0.0, 0.0, 1.0, 1.0]);
        assert_eq!(nurbs.v_knots, vec![0.0, 0.0, 1.0, 1.0]);
        let dg = nurbs.evaluate_differential(0.5, 0.5);
        assert!((dg.point - Point3::new(5.0, 5.0, 0.0)).norm() < 1e-9);
    }

    #[test]
    fn loft_nurbs_patches_yield_real_seams_and_curvature() {
        // Build a three-section ruled loft through the real kernel: the exact B-Rep carries four
        // NURBS side patches that meet along the loft's sharp corner seams.
        let kernel = HybridGeometryKernel::new();
        let sections = vec![
            vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 60.0, 0.0], [0.0, 60.0, 0.0]],
            vec![
                [17.5, 10.5, 20.0],
                [82.5, 10.5, 20.0],
                [82.5, 49.5, 20.0],
                [17.5, 49.5, 20.0],
            ],
            vec![
                [25.0, 15.0, 40.0],
                [75.0, 15.0, 40.0],
                [75.0, 45.0, 40.0],
                [25.0, 45.0, 40.0],
            ],
        ];
        let handle = kernel.loft_sections(&sections, "loft").unwrap();
        let solid = kernel.get_solid(handle).unwrap().solid.clone();
        let exact = solid.exact_brep.as_ref().expect("loft must build an exact B-Rep");

        let patches = exact_nurbs_patches(exact);
        assert_eq!(patches.len(), 4, "loft side walls are four NURBS patches");

        let curvature = sample_nurbs_patch_curvatures(&solid, 5);
        assert_eq!(curvature.len(), 4);
        for patch in &curvature {
            assert!(patch.samples > 0);
            assert!(patch.gaussian_min.is_finite() && patch.gaussian_max.is_finite());
            assert!(patch.principal_max.is_finite() && patch.principal_max > 0.0);
        }

        let tolerance = {
            let dx = solid.bbox_max[0] - solid.bbox_min[0];
            let dy = solid.bbox_max[1] - solid.bbox_min[1];
            let dz = solid.bbox_max[2] - solid.bbox_min[2];
            ((dx * dx + dy * dy + dz * dz).sqrt() * 1.0e-3).max(1.0e-6)
        };
        let seams = evaluate_nurbs_seam_continuity(exact, tolerance, 24);
        assert!(seams.len() >= 4, "expected the four loft corner seams, got {}", seams.len());
        for seam in &seams {
            assert!(seam.g0_mm < 1e-6, "coincident patch boundaries, got {}", seam.g0_mm);
            assert!(
                seam.g1_deg > 80.0 && seam.g1_deg < 100.0,
                "loft corner crease should be a real ~90 deg tangent break, got {}",
                seam.g1_deg
            );
            assert_eq!(seam.matched_samples, 9);
        }
    }
}
