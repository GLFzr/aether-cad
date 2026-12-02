use aether_contracts::{ConstructiveOpKind, EdgeConvexityTag, SelfHealingWarningContract, SemanticSelectorContract};
use nalgebra::{Point3, Vector3};
use std::collections::HashSet;

use crate::brep::{
    boolean_brep_fast, build_brep_solid_from_polys, solid_to_csg_polys, AnalyticalSurface, BRepEdge, BRepSolid, CsgPoly,
};
use crate::exact_brep::{Axis2Placement3D, ExactSurface3D};
use crate::selector::evaluate_selector;
use crate::ssi_fillet::RollingBallFilletSolver;

/// Apply fillet with 12-step binary search self-healing AND real geometric edge-arc trimming.
pub fn apply_fillet_with_self_healing(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    requested_radius_mm: f64,
    feature_tag: &str,
) -> Result<(BRepSolid, Option<SelfHealingWarningContract>), String> {
    let target_edge_ids = evaluate_selector(solid, selector)?;
    if target_edge_ids.is_empty() {
        return Ok((solid.clone(), None));
    }

    let edge_set: HashSet<u32> = target_edge_ids.iter().copied().collect();
    let max_safe_radius = estimate_max_safe_fillet_radius(solid, &edge_set);

    let (effective_r, warning) = if requested_radius_mm > max_safe_radius {
        let mut lo = 0.05_f64;
        let mut hi = requested_radius_mm;
        for _ in 0..12 {
            let mid = 0.5 * (lo + hi);
            if mid <= max_safe_radius {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let safe_r = (lo * 0.98).max(0.05);
        let warn = SelfHealingWarningContract {
            feature_name: feature_tag.to_string(),
            requested_value_mm: requested_radius_mm,
            fallback_value_mm: safe_r,
            reason: format!(
                "Requested fillet radius {:.2}mm exceeds geometric wall/face span ({:.2}mm); binary-search degraded to {:.2}mm",
                requested_radius_mm, max_safe_radius, safe_r
            ),
            offending_edge_ids: target_edge_ids.clone(),
            suggested_code_patch: format!("fillet(radius = {:.2}mm)", safe_r),
        };
        (safe_r, Some(warn))
    } else {
        (requested_radius_mm, None)
    };

    let filleted = build_chamfer_or_fillet_geometry(solid, &edge_set, effective_r, feature_tag, true)?;
    Ok((filleted, warning))
}

pub fn apply_chamfer_geometry(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    distance_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let target_edge_ids = evaluate_selector(solid, selector)?;
    if target_edge_ids.is_empty() {
        return Ok(solid.clone());
    }
    let edge_set: HashSet<u32> = target_edge_ids.iter().copied().collect();
    let max_safe = estimate_max_safe_fillet_radius(solid, &edge_set);
    let safe_d = distance_mm.min(max_safe * 0.95);
    build_chamfer_or_fillet_geometry(solid, &edge_set, safe_d, feature_tag, false)
}

fn estimate_max_safe_fillet_radius(solid: &BRepSolid, edge_set: &HashSet<u32>) -> f64 {
    let mut min_adj_span = f64::INFINITY;
    for e in &solid.edges {
        if !edge_set.contains(&e.edge_id) {
            continue;
        }
        for &fid in &e.adjacent_face_ids {
            if let Some(f) = solid.faces.iter().find(|fc| fc.face_id == fid) {
                let dx = (f.bbox_max[0] - f.bbox_min[0]).abs();
                let dy = (f.bbox_max[1] - f.bbox_min[1]).abs();
                let dz = (f.bbox_max[2] - f.bbox_min[2]).abs();
                let mut dims = [dx, dy, dz];
                dims.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let face_min_dim = dims.into_iter().find(|&d| d > 1e-4).unwrap_or(1.0);
                min_adj_span = min_adj_span.min(face_min_dim);
            }
        }
    }
    if min_adj_span.is_finite() {
        (min_adj_span * 0.98).max(0.1)
    } else {
        1.0
    }
}

/// Real geometric edge fillet/chamfer: constructs rolling-ball arc / chamfer cutter prisms
/// for selected convex edges and subtracts them cleanly from `solid` so adjacent faces trim
/// back to the contact rails and cylindrical/chamfer blend faces are spliced watertightly!
fn build_chamfer_or_fillet_geometry(
    solid: &BRepSolid,
    edge_set: &HashSet<u32>,
    radius_mm: f64,
    feature_tag: &str,
    is_fillet: bool,
) -> Result<BRepSolid, String> {
    let mut touched_edges: Vec<&BRepEdge> = solid
        .edges
        .iter()
        .filter(|e| {
            edge_set.contains(&e.edge_id)
                && e.convexity == EdgeConvexityTag::Convex
                && (e.dihedral_angle_deg - 180.0).abs() >= 15.0
                && e.length_mm >= 1e-3
                && e.adjacent_face_ids.len() >= 2
        })
        .collect();
    if touched_edges.is_empty() {
        return Ok(solid.clone());
    }

    // Prefer planar-planar structural edges (sorted longest first) so circular bore chords
    // don't drown out outer edges or cause excessive sequential BSP cuts.
    let planar_edges: Vec<&BRepEdge> = touched_edges
        .iter()
        .copied()
        .filter(|e| {
            let f1 = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[0]);
            let f2 = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[1]);
            matches!(
                (f1.map(|f| &f.surface), f2.map(|f| &f.surface)),
                (
                    Some(AnalyticalSurface::Plane { .. }),
                    Some(AnalyticalSurface::Plane { .. })
                )
            )
        })
        .collect();
    if !planar_edges.is_empty() {
        touched_edges = planar_edges;
    }
    touched_edges.sort_by(|a, b| b.length_mm.partial_cmp(&a.length_mm).unwrap());
    touched_edges.truncate(12);
    let mut cur = solid.clone();

    for e in touched_edges {
        let Some(f1) = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[0]) else {
            continue;
        };
        let Some(f2) = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[1]) else {
            continue;
        };

        let n1 = Vector3::from(f1.normal).normalize();
        let n2 = Vector3::from(f2.normal).normalize();
        if n1.dot(&n2) > 0.95 {
            continue;
        }

        let p0 = Vector3::from(e.start);
        let p1 = Vector3::from(e.end);
        // Rolling-ball section between the two supporting face planes. The certified spine, rails and
        // radius returned by `RollingBallFilletSolver` *are* the fillet geometry: they are consumed by
        // the cutter builder below, which emits the true rolling-ball arc instead of a bevel.
        let blend = if is_fillet {
            EdgeBlend::Fillet(RollingBallSection::solve(p0, p1, n1, n2, radius_mm))
        } else {
            EdgeBlend::Chamfer
        };
        if let Some(cutter) = build_edge_bevel_cutter(p0, p1, n1, n2, radius_mm, blend, feature_tag) {
            if let Ok((next_solid, _)) =
                boolean_brep_fast(&cur, &cutter, ConstructiveOpKind::BooleanSubtract, feature_tag, false)
            {
                if next_solid.is_watertight && next_solid.volume_mm3 > 1.0 {
                    cur = next_solid;
                }
            }
        }
    }

    Ok(cur)
}

/// How the cross-section of an edge cutter is generated.
enum EdgeBlend {
    /// Rolling-ball fillet: the circular arc of the ball, tangent to both faces. The certified solver
    /// section is consumed when available; `None` selects the analytic two-plane construction.
    Fillet(Option<RollingBallSection>),
    /// Plain chamfer/bevel: the two setback rails joined by a straight segment.
    Chamfer,
}

/// Certified rolling-ball fillet section for one straight edge, produced by [`RollingBallFilletSolver`].
///
/// For a fillet of radius `r` between two planar faces, the rolling-ball surface is the cylinder of
/// radius `r` about the ball-centre `spine`, tangent to face 1 at `rail1` and face 2 at `rail2`.
/// Solving for it directly (rather than recomputing a setback from the dihedral angle) is what makes
/// the emitted patch the true rolling-ball surface rather than a bevel approximation.
#[derive(Debug, Clone, Copy)]
struct RollingBallSection {
    spine: Vector3<f64>,
    rail1: Vector3<f64>,
    rail2: Vector3<f64>,
    radius: f64,
}

impl RollingBallSection {
    /// Solve the rolling-ball section between the two planar faces supporting edge `(p0, p1)` and
    /// *certify* it: both rails must lie exactly `radius` from the spine and exactly on their own
    /// supporting plane, and the section must not change along the edge.
    ///
    /// `None` means the solver could not certify the section; callers must then fall back to the
    /// analytic two-plane construction, so an unconverged solve can never silently shape the solid.
    fn solve(p0: Vector3<f64>, p1: Vector3<f64>, n1: Vector3<f64>, n2: Vector3<f64>, radius: f64) -> Option<Self> {
        let edge = p1 - p0;
        let t_dir = edge.try_normalize(1e-12)?;
        let pt0 = Point3::from(p0);
        let pt1 = Point3::from(p1);
        let s1 = ExactSurface3D::Plane {
            placement: Axis2Placement3D::new(pt0, n1, t_dir),
        };
        let s2 = ExactSurface3D::Plane {
            placement: Axis2Placement3D::new(pt0, n2, t_dir),
        };
        // sense -1: the ball centre lies on the material side of both faces (convex edge).
        let solved =
            RollingBallFilletSolver::solve_variable_radius_fillet(&s1, &s2, -1.0, -1.0, &[pt0, pt1], &[radius, radius])
                .ok()?;
        let first = solved.sections.first()?;
        let last = solved.sections.last()?;
        if (first.radius_mm - radius).abs() > 1e-9 || (last.radius_mm - radius).abs() > 1e-9 {
            return None;
        }
        let spine = first.spine_center.coords;
        let rail1 = first.contact_rail_1.coords;
        let rail2 = first.contact_rail_2.coords;
        // A constant radius on a straight edge implies a prismatic rolling ball: the section may only
        // translate along the edge. Anything else is variable radius *along* the edge, which the
        // constant-radius cutter emitted here cannot represent.
        let across_edge = |a: Vector3<f64>, b: Vector3<f64>| (b - a) - t_dir * (b - a).dot(&t_dir);
        if across_edge(spine, last.spine_center.coords).norm() > 1e-9
            || across_edge(rail1, last.contact_rail_1.coords).norm() > 1e-9
            || across_edge(rail2, last.contact_rail_2.coords).norm() > 1e-9
        {
            return None;
        }
        let tol = 1e-9;
        let ball_ok = ((rail1 - spine).norm() - radius).abs() <= tol && ((rail2 - spine).norm() - radius).abs() <= tol;
        let plane_ok = n1.dot(&(rail1 - p0)).abs() <= tol && n2.dot(&(rail2 - p0)).abs() <= tol;
        if !(ball_ok && plane_ok) {
            return None;
        }
        Some(Self {
            spine,
            rail1,
            rail2,
            radius,
        })
    }
}

/// Chordal tolerance (mm) of the tessellated rolling-ball arc: keeps the faceted fillet surface
/// within 0.002 mm of the analytic cylinder while staying coarse enough for the BSP cutter.
const FILLET_CHORD_TOL_MM: f64 = 0.002;
/// Never tessellate an arc into a bevel (>= 8 chords), never explode it for a huge radius.
const FILLET_MIN_ARC_SEGMENTS: usize = 8;
const FILLET_MAX_ARC_SEGMENTS: usize = 96;

/// Number of chords that keeps the rolling-ball arc within [`FILLET_CHORD_TOL_MM`] of the circle.
fn fillet_arc_segment_count(span_rad: f64, radius: f64) -> usize {
    if radius <= 0.0 || span_rad <= 1e-9 {
        return FILLET_MIN_ARC_SEGMENTS;
    }
    let half_angle = (1.0 - FILLET_CHORD_TOL_MM / radius).clamp(-1.0, 1.0).acos();
    if half_angle <= 1e-9 {
        return FILLET_MAX_ARC_SEGMENTS;
    }
    let steps = (span_rad / (2.0 * half_angle)).ceil();
    if !steps.is_finite() {
        return FILLET_MAX_ARC_SEGMENTS;
    }
    (steps as usize).clamp(FILLET_MIN_ARC_SEGMENTS, FILLET_MAX_ARC_SEGMENTS)
}

/// Circular interpolation between two unit vectors: the rolling-ball cross-section is a circular arc.
fn slerp_unit(a: Vector3<f64>, b: Vector3<f64>, t: f64) -> Vector3<f64> {
    let omega = a.dot(&b).clamp(-1.0, 1.0).acos();
    if omega < 1e-9 {
        return a;
    }
    let s = omega.sin();
    (a * ((1.0 - t) * omega).sin() + b * (t * omega).sin()) / s
}

/// Build a closed watertight cutter prism along edge `(p0, p1)` bounded by planes strictly outside
/// `n1`, `n2` at the apex `corner_out` and the blend face inside the material, so
/// `solid \ cutter` trims the edge back to the contact rails with star-triangulated end caps.
///
/// For [`EdgeBlend::Fillet`] the blend face is the rolling-ball arc: a cylinder of the ball radius
/// about the certified spine, sampled to [`FILLET_CHORD_TOL_MM`]. Its facets are tagged
/// [`AnalyticalSurface::Cylinder`] *with the spine as the axis point*, so the emitted patch is
/// analytically identifiable as the rolling-ball surface, not just shaped like one.
fn build_edge_bevel_cutter(
    p0: Vector3<f64>,
    p1: Vector3<f64>,
    n1: Vector3<f64>,
    n2: Vector3<f64>,
    r: f64,
    blend: EdgeBlend,
    tag: &str,
) -> Option<BRepSolid> {
    let is_fillet = match &blend {
        EdgeBlend::Fillet(_) => true,
        EdgeBlend::Chamfer => false,
    };
    let t = (p1 - p0).try_normalize(1e-12)?;
    let bis_out = (n1 + n2).try_normalize(1e-12)?;
    let bis_in = -bis_out;
    // In-plane directions pointing INTO each face from the edge
    let u1 = (n2 - n1 * n1.dot(&n2)).try_normalize(1e-12).map(|v| -v)?;
    let u2 = (n1 - n2 * n2.dot(&n1)).try_normalize(1e-12).map(|v| -v)?;

    let cos_theta = n1.dot(&n2).clamp(-0.99, 0.99);
    let theta = cos_theta.acos();
    let half_interior = (std::f64::consts::PI - theta) * 0.5;
    let setback = r / half_interior.tan().max(0.2);

    let ext = 0.5;
    let qa = p0 - t * ext;
    let qb = p1 + t * ext;

    // Cross-section profile as offsets from `p0` (the cutter is this profile swept along the edge).
    // Fillet: the arc of the rolling ball about its centre. Chamfer: the two setback rails joined by
    // a straight bevel.
    let (mut profile_pts, arc_segments, cyl_origin, ball_r) = match blend {
        EdgeBlend::Fillet(section) => {
            let (spine, dir1, dir2, ball_r) = match section {
                Some(s) => (
                    s.spine,
                    (s.rail1 - s.spine).try_normalize(1e-12)?,
                    (s.rail2 - s.spine).try_normalize(1e-12)?,
                    s.radius,
                ),
                None => {
                    // Analytic two-plane fallback for face pairs the solver cannot certify. The ball
                    // centre is r / sin(phi/2) inside the edge along the interior bisector, which puts
                    // the rails at r / tan(phi/2) == r * tan(bend/2): the exact rolling-ball offsets.
                    let center_dist = r / half_interior.sin().max(0.2);
                    let spine = p0 + bis_in * center_dist;
                    let rail1 = p0 + u1 * setback;
                    let rail2 = p0 + u2 * setback;
                    (
                        spine,
                        (rail1 - spine).try_normalize(1e-12)?,
                        (rail2 - spine).try_normalize(1e-12)?,
                        r,
                    )
                }
            };
            let span = dir1.dot(&dir2).clamp(-1.0, 1.0).acos();
            let steps = fillet_arc_segment_count(span, ball_r);
            let pts = (0..=steps)
                .map(|k| {
                    let frac = k as f64 / steps as f64;
                    spine + slerp_unit(dir1, dir2, frac) * ball_r - p0
                })
                .collect::<Vec<_>>();
            (pts, steps, spine, ball_r)
        }
        EdgeBlend::Chamfer => (vec![u1 * setback, u2 * setback], 0usize, p0, r),
    };

    // Extend the extreme profile points along their chord so no cutter vertex lands exactly on a
    // supporting face plane. The extension stays collinear with the first/last chord, so the cut
    // still begins exactly on the rail: the tangent-offset geometry is unchanged.
    let d_start = (profile_pts[0] - profile_pts[1]).try_normalize(1e-12).unwrap_or(u1);
    let d_end = (profile_pts[profile_pts.len() - 1] - profile_pts[profile_pts.len() - 2])
        .try_normalize(1e-12)
        .unwrap_or(u2);
    profile_pts[0] += d_start * 0.5;
    let last_i = profile_pts.len() - 1;
    profile_pts[last_i] += d_end * 0.5;

    let mut arc_pts = profile_pts;
    let corner_out = bis_out * (r * 0.75 + 0.8);

    // Orient arc_pts so corner_out -> arc_pts[0] -> ... -> arc_pts.last() is CCW around +t
    let e_test = (arc_pts[0] - corner_out).cross(&(arc_pts[arc_pts.len() - 1] - corner_out));
    if e_test.dot(&t) < 0.0 {
        arc_pts.reverse();
    }

    let mut profile = Vec::with_capacity(1 + arc_pts.len());
    profile.push(corner_out);
    profile.extend_from_slice(&arc_pts);

    let mut polys = Vec::new();
    // Explicit star-fan triangulation from corner_out guarantees non-inverted triangles even for concave arcs!
    for i in 0..(arc_pts.len() - 1) {
        let a0 = qa + arc_pts[i + 1];
        let a1 = qa + arc_pts[i];
        let ca = qa + corner_out;
        let cross0 = (a0 - ca).cross(&(a1 - ca));
        if cross0.norm_squared() > 1e-14 {
            let n_cap0 = cross0.normalize();
            polys.push(CsgPoly {
                verts: vec![ca, a0, a1],
                normal: n_cap0,
                surface: AnalyticalSurface::Plane {
                    origin: [ca.x, ca.y, ca.z],
                    normal: [n_cap0.x, n_cap0.y, n_cap0.z],
                },
                provenance_feature: tag.to_string(),
                is_inner_cavity: false,
                group_key: 8001,
            });
        }

        let b0 = qb + arc_pts[i];
        let b1 = qb + arc_pts[i + 1];
        let cb = qb + corner_out;
        let cross1 = (b0 - cb).cross(&(b1 - cb));
        if cross1.norm_squared() > 1e-14 {
            let n_cap1 = cross1.normalize();
            polys.push(CsgPoly {
                verts: vec![cb, b0, b1],
                normal: n_cap1,
                surface: AnalyticalSurface::Plane {
                    origin: [cb.x, cb.y, cb.z],
                    normal: [n_cap1.x, n_cap1.y, n_cap1.z],
                },
                provenance_feature: tag.to_string(),
                is_inner_cavity: false,
                group_key: 8002,
            });
        }
    }

    let n = profile.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let v0 = qa + profile[i];
        let v1 = qa + profile[j];
        let v2 = qb + profile[j];
        let v3 = qb + profile[i];
        let cross = (v1 - v0).cross(&(v2 - v0));
        if cross.norm_squared() < 1e-14 {
            continue;
        }
        let fn_vec = cross.normalize();
        let surf = if is_fillet && i >= 1 && i < 1 + arc_segments {
            AnalyticalSurface::Cylinder {
                origin: [cyl_origin.x, cyl_origin.y, cyl_origin.z],
                axis: [t.x, t.y, t.z],
                radius: ball_r,
            }
        } else {
            AnalyticalSurface::Plane {
                origin: [v0.x, v0.y, v0.z],
                normal: [fn_vec.x, fn_vec.y, fn_vec.z],
            }
        };
        polys.push(CsgPoly {
            verts: vec![v0, v1, v2, v3],
            normal: fn_vec,
            surface: surf,
            provenance_feature: tag.to_string(),
            is_inner_cavity: false,
            group_key: 8100 + i as u64,
        });
    }

    Some(build_brep_solid_from_polys(tag, polys))
}

/// Apply true geometric thin-wall shell operation. Supports BOTH simple solids (vertex-normal
/// inward offset core) AND holed/multi-cavity solids (outer envelope offset minus `r + thickness`
/// cylindrical bore protection sleeves -> watertight annular boss walls around every hole!).
pub fn apply_shell_with_self_healing(
    solid: &BRepSolid,
    open_faces: &SemanticSelectorContract,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if thickness_mm <= 0.05 {
        return Err("Shell thickness must be > 0.05 mm".into());
    }
    let open_ids: HashSet<u32> = evaluate_selector(solid, open_faces)?.into_iter().collect();

    // Preferred path: analytic constant-wall-thickness offset. Every vertex is placed at exactly
    // `thickness_mm` inside its incident analytic surfaces (plane / cylinder / sphere / cone), so the
    // wall thickness is exact rather than a facet-plane approximation, and inner cavities (bores) are
    // offset outwards by the same amount instead of being approximated by a bounding envelope.
    if let Some(core_polys) = build_analytic_inner_polys(solid, &open_ids, thickness_mm, feature_tag) {
        if open_ids.is_empty() {
            // Closed shell (no face removed): the result is the outer boundary plus the *inverted*
            // inner boundary. Both are closed manifolds, so the shell can be assembled directly --
            // no boolean, no trimming, and therefore none of the BSP robustness limits that a
            // cone-minus-cone subtraction hits. Signed volume adds up to outer - inner.
            let mut polys = solid_to_csg_polys(solid);
            polys.extend(core_polys.iter().map(|p| {
                let mut inner = p.flipped();
                inner.is_inner_cavity = true;
                inner.provenance_feature = feature_tag.to_string();
                inner
            }));
            let shelled = build_brep_solid_from_polys(feature_tag, polys);
            if shelled.is_watertight && shelled.volume_mm3 > 1.0 {
                return Ok(shelled);
            }
        }
        let core = build_brep_solid_from_polys(&format!("{}_core", feature_tag), core_polys);
        if core.is_watertight && core.volume_mm3 > 1.0 {
            if let Ok((shelled, _)) =
                boolean_brep_fast(solid, &core, ConstructiveOpKind::BooleanSubtract, feature_tag, false)
            {
                if shelled.is_watertight && shelled.volume_mm3 > 1.0 {
                    return Ok(shelled);
                }
            }
        }
    }

    // Honest fallback for surfaces without an analytic offset (torus / NURBS) and for inputs the
    // analytic offset cannot certify; this is the historical behaviour, unchanged.
    apply_shell_legacy(solid, &open_ids, thickness_mm, feature_tag)
}

/// Distance (mm) by which the cavity is extended through an *open* face.
///
/// The open face is not part of the wall: the inner cavity has to reach past it so the subtraction
/// actually opens the shell. One millimetre is far more than any tessellation/boolean tolerance and
/// is only ever used to extend, never to trim.
const SHELL_OPEN_EXTENSION_MM: f64 = 1.0;

/// Fixed-point passes for the per-vertex analytic offset solve (Kaczmarz over the incident offset
/// surfaces). One pass is exact for a single planar/cylindrical/spherical constraint; the budget
/// covers the rotational couplings of cones and multi-surface rim vertices.
const SHELL_OFFSET_ITERS: usize = 64;

/// Convergence tolerance (mm) of the per-vertex analytic offset solve.
const SHELL_OFFSET_TOL_MM: f64 = 1e-11;

/// One analytic offset constraint on a shell vertex: the vertex must end up at signed distance
/// `shift` from `surface`, positive on the material-outward side of that surface.
struct ShellOffsetConstraint {
    surface: AnalyticalSurface,
    shift: f64,
    /// Local material-outward normal (area-weighted triangle normal at this vertex, from the face's
    /// consistently wound triangles). It is what makes the sign of every analytic surface
    /// unambiguous: bores and outer walls share the same surface *type* but not the same side.
    normal_hint: Vector3<f64>,
}

/// Signed distance (mm) from `p` to an analytic surface plus the outward unit normal there, with
/// the sign positive on the side `normal_hint` points to (the material-outward side).
///
/// Only the surfaces this kernel can offset *analytically* are supported; anything else makes the
/// analytic shell fail and the caller fall back to the legacy path, honestly.
fn shell_signed_distance(
    surface: &AnalyticalSurface,
    normal_hint: &Vector3<f64>,
    p: Vector3<f64>,
) -> Option<(f64, Vector3<f64>)> {
    let orient = |n: Vector3<f64>| -> (f64, Vector3<f64>) {
        if n.dot(normal_hint) >= 0.0 {
            (1.0, n)
        } else {
            (-1.0, -n)
        }
    };
    match surface {
        AnalyticalSurface::Plane { origin, normal } => {
            let n = Vector3::from(*normal).try_normalize(1e-12)?;
            let (sign, n) = orient(n);
            Some((sign * (p - Vector3::from(*origin)).dot(&n), n))
        }
        AnalyticalSurface::Cylinder { origin, axis, radius } => {
            let ax = Vector3::from(*axis).try_normalize(1e-12)?;
            let d = p - Vector3::from(*origin);
            let perp = d - ax * d.dot(&ax);
            let rho = perp.norm();
            if rho < 1e-9 {
                return None;
            }
            let (sign, n) = orient(perp / rho);
            Some((sign * (rho - *radius), n))
        }
        AnalyticalSurface::Sphere { center, radius } => {
            let d = p - Vector3::from(*center);
            let len = d.norm();
            if len < 1e-9 {
                return None;
            }
            let (sign, n) = orient(d / len);
            Some((sign * (len - *radius), n))
        }
        AnalyticalSurface::Cone {
            origin,
            axis,
            radius,
            semi_angle_deg,
        } => {
            let u = Vector3::from(*axis).try_normalize(1e-12)?;
            let alpha = semi_angle_deg.to_radians();
            let tan_a = alpha.tan();
            if tan_a.abs() < 1e-9 {
                return None;
            }
            // Cone through `origin` with the given radius at that axial station: shift the apex back
            // along the axis so the surface expands along +axis at `tan(alpha)` per unit.
            let apex = Vector3::from(*origin) - u * (*radius / tan_a);
            let d = p - apex;
            let h = d.dot(&u);
            let perp = d - u * h;
            let rho = perp.norm();
            if rho < 1e-9 {
                return None;
            }
            // Outward normal of the cone as a surface (pointing away from the axis and back along it).
            let n_geom = (perp / rho) * alpha.cos() - u * alpha.sin();
            let (sign, n) = orient(n_geom);
            Some((sign * (rho * alpha.cos() - h * alpha.sin()), n))
        }
        // Torus / NURBS patches have no analytic constant-distance offset here.
        _ => None,
    }
}

/// Analytic parameters of the surface at signed distance `shift` from `surface`, with `sign` the
/// orientation of `surface` relative to the material (see [`shell_signed_distance`]).
fn shell_offset_surface(surface: &AnalyticalSurface, sign: f64, shift: f64) -> AnalyticalSurface {
    match surface {
        AnalyticalSurface::Plane { origin, normal } => {
            let n = Vector3::from(*normal).try_normalize(1e-12).unwrap_or(Vector3::z());
            let o = Vector3::from(*origin) + n * (sign * shift);
            AnalyticalSurface::Plane {
                origin: [o.x, o.y, o.z],
                normal: *normal,
            }
        }
        AnalyticalSurface::Cylinder { origin, axis, radius } => AnalyticalSurface::Cylinder {
            origin: *origin,
            axis: *axis,
            radius: radius + sign * shift,
        },
        AnalyticalSurface::Sphere { center, radius } => AnalyticalSurface::Sphere {
            center: *center,
            radius: radius + sign * shift,
        },
        AnalyticalSurface::Cone {
            origin,
            axis,
            radius,
            semi_angle_deg,
        } => {
            let cos_a = semi_angle_deg.to_radians().cos().max(1e-9);
            AnalyticalSurface::Cone {
                origin: *origin,
                axis: *axis,
                radius: radius + sign * shift / cos_a,
                semi_angle_deg: *semi_angle_deg,
            }
        }
        other => other.clone(),
    }
}

/// Solve one shell vertex: move it until every incident offset surface constraint is satisfied.
///
/// Each pass projects the point exactly onto one offset surface (plane/cylinder/sphere in one step,
/// cone by Newton); cyclic projection converges to the intersection of the offset surfaces, i.e. to
/// the vertex of the constant-wall-thickness inner shell.
fn shell_offset_vertex(start: Vector3<f64>, constraints: &[ShellOffsetConstraint]) -> Option<Vector3<f64>> {
    let mut q = start;
    for _ in 0..SHELL_OFFSET_ITERS {
        let mut worst = 0.0f64;
        for c in constraints {
            let (s, n) = shell_signed_distance(&c.surface, &c.normal_hint, q)?;
            let residual = s - c.shift;
            q -= n * residual;
            worst = worst.max(residual.abs());
        }
        if worst < SHELL_OFFSET_TOL_MM {
            break;
        }
    }
    Some(q)
}

/// Build the inner shell of `solid` analytically: every vertex is placed at distance `thickness_mm`
/// inside its incident faces, using the faces' *analytic* surfaces (plane / cylinder / sphere /
/// cone) instead of their facet planes. Returns the inner solid, to be subtracted from `solid`.
///
/// Fails (returns `None`) when the solid contains a surface this kernel cannot offset analytically,
/// or when the offset collapses/inverts — the caller then falls back to the legacy path.
fn build_analytic_inner_polys(
    solid: &BRepSolid,
    open_ids: &HashSet<u32>,
    thickness_mm: f64,
    feature_tag: &str,
) -> Option<Vec<CsgPoly>> {
    // Material-outward normal hint per (vertex, face), accumulated from the faces' wound triangles.
    let mut hints: Vec<Vec<(usize, Vector3<f64>)>> = vec![Vec::new(); solid.vertices.len()];
    for (fi, face) in solid.faces.iter().enumerate() {
        for tri in &face.triangles {
            let p0 = Vector3::from(solid.vertices[tri[0]]);
            let p1 = Vector3::from(solid.vertices[tri[1]]);
            let p2 = Vector3::from(solid.vertices[tri[2]]);
            let cross = (p1 - p0).cross(&(p2 - p0));
            if cross.norm_squared() < 1e-18 {
                continue;
            }
            for &vi in tri {
                match hints[vi].iter_mut().find(|(f, _)| *f == fi) {
                    Some((_, acc)) => *acc += cross,
                    None => hints[vi].push((fi, cross)),
                }
            }
        }
    }

    // Offset surface tag per face (the inner shell's faces really are the offset surfaces).
    let mut offset_surfaces: Vec<Option<AnalyticalSurface>> = vec![None; solid.faces.len()];
    let mut offset_verts = Vec::with_capacity(solid.vertices.len());
    for (vi, v) in solid.vertices.iter().enumerate() {
        let mut constraints = Vec::with_capacity(hints[vi].len());
        for (fi, acc) in &hints[vi] {
            let face = &solid.faces[*fi];
            let normal_hint = acc.try_normalize(1e-12)?;
            let shift = if open_ids.contains(&face.face_id) {
                SHELL_OPEN_EXTENSION_MM
            } else {
                -thickness_mm
            };
            if offset_surfaces[*fi].is_none() {
                let (_, n) = shell_signed_distance(&face.surface, &normal_hint, Vector3::from(*v))?;
                let sign = if n.dot(&normal_hint) >= 0.0 { 1.0 } else { -1.0 };
                offset_surfaces[*fi] = Some(shell_offset_surface(&face.surface, sign, shift));
            }
            constraints.push(ShellOffsetConstraint {
                surface: face.surface.clone(),
                shift,
                normal_hint,
            });
        }
        offset_verts.push(shell_offset_vertex(Vector3::from(*v), &constraints)?);
    }

    let mut core_polys = Vec::new();
    let mut orig_area = 0.0;
    let mut flipped_area = 0.0;
    for (fi, face) in solid.faces.iter().enumerate() {
        let surface = offset_surfaces[fi].clone().unwrap_or_else(|| face.surface.clone());
        for tri in &face.triangles {
            let p0 = Vector3::from(solid.vertices[tri[0]]);
            let p1 = Vector3::from(solid.vertices[tri[1]]);
            let p2 = Vector3::from(solid.vertices[tri[2]]);
            let orig_cross = (p1 - p0).cross(&(p2 - p0));
            let area = orig_cross.norm();
            if area < 1e-12 {
                continue;
            }
            orig_area += area;
            let v0 = offset_verts[tri[0]];
            let v1 = offset_verts[tri[1]];
            let v2 = offset_verts[tri[2]];
            let cross = (v1 - v0).cross(&(v2 - v0));
            if cross.norm_squared() < 1e-16 {
                continue;
            }
            if cross.dot(&orig_cross) <= 0.0 {
                flipped_area += area;
            }
            core_polys.push(CsgPoly {
                verts: vec![v0, v1, v2],
                normal: cross.normalize(),
                surface: surface.clone(),
                provenance_feature: format!("{}_core", feature_tag),
                is_inner_cavity: false,
                group_key: face.face_id as u64,
            });
        }
    }
    if orig_area <= 1e-9 || flipped_area > orig_area * 0.05 {
        return None;
    }
    Some(core_polys)
}

/// Legacy vertex-normal offset shell (fallback for surfaces without an analytic offset) and the
/// holed/cavity envelope path. Kept verbatim so unsupported inputs behave exactly as before.
fn apply_shell_legacy(
    solid: &BRepSolid,
    open_ids: &HashSet<u32>,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    // Check if solid contains internal bore/cavity faces; if so, offset outer envelope & protect sleeves
    let has_cavities = solid.faces.iter().any(|f| f.is_inner_cavity);
    if has_cavities {
        return apply_holed_shell(solid, open_ids, thickness_mm, feature_tag);
    }

    let mut vert_normals: Vec<Vec<(Vector3<f64>, f64)>> = vec![Vec::new(); solid.vertices.len()];
    for face in &solid.faces {
        let is_open = open_ids.contains(&face.face_id);
        let shift = if is_open { 1.0 } else { -thickness_mm };
        for tri in &face.triangles {
            let p0 = Vector3::from(solid.vertices[tri[0]]);
            let p1 = Vector3::from(solid.vertices[tri[1]]);
            let p2 = Vector3::from(solid.vertices[tri[2]]);
            let Some(n) = (p1 - p0).cross(&(p2 - p0)).try_normalize(1e-12) else {
                continue;
            };
            for &vi in tri {
                if !vert_normals[vi].iter().any(|(pn, _)| (pn.dot(&n) - 1.0).abs() < 1e-4) {
                    vert_normals[vi].push((n, shift));
                }
            }
        }
    }

    let mut offset_verts = Vec::with_capacity(solid.vertices.len());
    for (vi, v) in solid.vertices.iter().enumerate() {
        let p = Vector3::from(*v);
        let constraints = &vert_normals[vi];
        let mut delta = Vector3::zeros();
        for _ in 0..8 {
            for &(n, shift) in constraints {
                let err = n.dot(&delta) - shift;
                delta -= n * err;
            }
        }
        offset_verts.push(p + delta);
    }

    let mut core_polys = Vec::new();
    let mut orig_area = 0.0;
    let mut flipped_area = 0.0;
    for face in &solid.faces {
        for tri in &face.triangles {
            let p0 = Vector3::from(solid.vertices[tri[0]]);
            let p1 = Vector3::from(solid.vertices[tri[1]]);
            let p2 = Vector3::from(solid.vertices[tri[2]]);
            let orig_cross = (p1 - p0).cross(&(p2 - p0));
            let area = orig_cross.norm();
            if area < 1e-12 {
                continue;
            }
            orig_area += area;

            let v0 = offset_verts[tri[0]];
            let v1 = offset_verts[tri[1]];
            let v2 = offset_verts[tri[2]];
            let cross = (v1 - v0).cross(&(v2 - v0));
            if cross.norm_squared() < 1e-14 {
                continue;
            }
            if cross.dot(&orig_cross) <= 0.0 {
                flipped_area += area;
            }
            core_polys.push(CsgPoly {
                verts: vec![v0, v1, v2],
                normal: cross.normalize(),
                surface: face.surface.clone(),
                provenance_feature: format!("{}_core", feature_tag),
                is_inner_cavity: false,
                group_key: face.face_id as u64,
            });
        }
    }

    if orig_area <= 1e-9 || flipped_area > orig_area * 0.05 {
        return Err("Shell offset thickness collapsed or inverted solid interior".into());
    }

    let core_solid = build_brep_solid_from_polys(&format!("{}_core", feature_tag), core_polys);
    if !core_solid.is_watertight || core_solid.volume_mm3 < 1.0 {
        return Err("Shell offset thickness collapsed solid interior".into());
    }

    let (shelled, _) = boolean_brep_fast(
        solid,
        &core_solid,
        ConstructiveOpKind::BooleanSubtract,
        feature_tag,
        false,
    )?;
    if !shelled.is_watertight || shelled.volume_mm3 < 1.0 {
        return Err("Shell offset failed to produce a closed manifold cavity".into());
    }
    Ok(shelled)
}

fn apply_holed_shell(
    solid: &BRepSolid,
    open_ids: &HashSet<u32>,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    // Compute outer envelope inset along each cardinal direction (+/- X, +/- Y, +/- Z)
    let mut bmin = solid.bbox_min;
    let mut bmax = solid.bbox_max;
    let mut open_axes = [false; 6]; // -X,+X,-Y,+Y,-Z,+Z
    for face in &solid.faces {
        if !open_ids.contains(&face.face_id) {
            continue;
        }
        let n = Vector3::from(face.normal);
        if n.x < -0.8 {
            open_axes[0] = true;
        }
        if n.x > 0.8 {
            open_axes[1] = true;
        }
        if n.y < -0.8 {
            open_axes[2] = true;
        }
        if n.y > 0.8 {
            open_axes[3] = true;
        }
        if n.z < -0.8 {
            open_axes[4] = true;
        }
        if n.z > 0.8 {
            open_axes[5] = true;
        }
    }
    bmin[0] += if open_axes[0] { -1.0 } else { thickness_mm };
    bmax[0] -= if open_axes[1] { -1.0 } else { thickness_mm };
    bmin[1] += if open_axes[2] { -1.0 } else { thickness_mm };
    bmax[1] -= if open_axes[3] { -1.0 } else { thickness_mm };
    bmin[2] += if open_axes[4] { -1.0 } else { thickness_mm };
    bmax[2] -= if open_axes[5] { -1.0 } else { thickness_mm };

    let dx = bmax[0] - bmin[0];
    let dy = bmax[1] - bmin[1];
    let dz = bmax[2] - bmin[2];
    if dx <= 0.5 || dy <= 0.5 || dz <= 0.5 {
        return Err("Shell offset thickness collapsed solid interior".into());
    }

    let raw_box = crate::brep::make_box_brep(dx, dy, dz, &format!("{}_core_env", feature_tag));
    let mut core = crate::exact_features::translate_brep_solid(&raw_box, bmin, &format!("{}_core", feature_tag));

    // Subtract expanded sleeve cylinders (radius + thickness_mm) around every cylindrical bore cavity
    // so each through/blind hole retains a watertight `thickness_mm` sleeve boss wall!
    let max_span = (solid.bbox_max[0] - solid.bbox_min[0])
        .hypot(solid.bbox_max[1] - solid.bbox_min[1])
        .hypot(solid.bbox_max[2] - solid.bbox_min[2])
        + 20.0;
    let mut seen_bores: Vec<(Vector3<f64>, Vector3<f64>, f64)> = Vec::new();
    for face in &solid.faces {
        if !face.is_inner_cavity {
            continue;
        }
        if let AnalyticalSurface::Cylinder { origin, axis, radius } = face.surface {
            let ax = Vector3::from(axis).normalize();
            let orig = Vector3::from(origin);
            let dup = seen_bores.iter().any(|(po, pa, pr)| {
                (pr - radius).abs() < 1e-3
                    && pa.dot(&ax).abs() > 0.999
                    && ((*po - orig) - ax * (*po - orig).dot(&ax)).norm() < 1e-2
            });
            if dup {
                continue;
            }
            seen_bores.push((orig, ax, radius));
            let sleeve_r = radius + thickness_mm;
            let sleeve_origin = orig - ax * (max_span * 0.5);
            let sleeve = crate::brep::make_cylinder_brep(
                sleeve_r,
                max_span,
                [sleeve_origin.x, sleeve_origin.y, sleeve_origin.z],
                [ax.x, ax.y, ax.z],
                &format!("{}_sleeve", feature_tag),
            );
            let (cut_core, _) = boolean_brep_fast(
                &core,
                &sleeve,
                ConstructiveOpKind::BooleanSubtract,
                &format!("{}_core", feature_tag),
                false,
            )?;
            core = cut_core;
        }
    }

    if !core.is_watertight || core.volume_mm3 < 1.0 {
        return Err("Holed shell core collapsed after bore sleeve subtraction".into());
    }

    let (shelled, _) = boolean_brep_fast(solid, &core, ConstructiveOpKind::BooleanSubtract, feature_tag, false)?;
    Ok(shelled)
}
