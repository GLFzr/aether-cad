use aether_contracts::{
    AccuracyContract, AccuracyUnit, ConstructiveOpKind, EdgeConvexityTag, RepresentationHonesty, RepresentationKind,
    SelfHealingWarningContract, SemanticSelectorContract,
};
use nalgebra::{Point3, Vector3};
use std::collections::HashSet;

use crate::brep::{
    boolean_brep_fast, build_brep_solid_from_polys, solid_to_csg_polys, try_build_brep_solid_from_polys,
    AnalyticalSurface, BRepEdge, BRepSolid, CsgPoly,
};
use crate::exact_brep::{Axis2Placement3D, ExactSurface3D};
use crate::selector::evaluate_selector;
use crate::ssi_fillet::RollingBallFilletSolver;

/// Hard cap on how many edges one bevel call may touch.
///
/// Before WP-S2 the shared bevel builder silently did `touched_edges.truncate(12)` (register S16):
/// a selector matching 24 edges reported success while only the first 12 were filleted. The cap is
/// now checked *before* any geometry is built, and an over-limit selection is an explicit `Err`
/// that names the edges it would have dropped — never a silent partial result.
pub const MAX_BEVEL_EDGES_PER_CALL: usize = 12;

/// Number of planar chord facets the analytic bevel builder uses to approximate the rolling-ball arc
/// of one edge (`arc_steps` in [`build_edge_bevel_cutter`]). The D17 accuracy bound is derived from
/// this: the analytic fillet is a *faceted* approximation, so it must say so.
pub const FILLET_ARC_FACETS_PER_EDGE: usize = 2;

const BEVEL_MIN_DIHEDRAL_DEVIATION_DEG: f64 = 15.0;
const BEVEL_MIN_EDGE_LENGTH_MM: f64 = 1e-3;

/// One selected edge the analytic bevel engine refused, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedEdge {
    pub edge_id: u32,
    pub reason: String,
}

/// One edge a bevel cut was really applied to, with the geometric facts of the profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppliedBevelEdge {
    pub edge_id: u32,
    /// Material angle the planar chord facets approximate, in degrees.
    pub arc_span_deg: f64,
    /// Largest distance between the true rolling-ball arc and the chord facet, in mm.
    pub chord_deviation_mm: f64,
}

/// D17 (表示诚实) report of one `apply_fillet` call.
///
/// `actual_radius_mm` is measured on the produced B-Rep (the radius of the blend face's cylindrical
/// annotation) and never echoes the requested radius; `honesty` carries the five D17 fields.
#[derive(Debug, Clone)]
pub struct FilletReport {
    pub requested_radius_mm: f64,
    /// Radius the produced blend face really has (register S05/S09: never the requested radius).
    pub actual_radius_mm: f64,
    pub max_safe_radius_mm: f64,
    pub applied_edge_ids: Vec<u32>,
    pub skipped_edges: Vec<SkippedEdge>,
    pub applied: Vec<AppliedBevelEdge>,
    pub warning: Option<SelfHealingWarningContract>,
    /// D17: the five-field representation-honesty record for the result.
    pub honesty: RepresentationHonesty,
}

/// Apply fillet with 12-step binary search self-healing AND real geometric edge-arc trimming, and
/// report what actually happened (D17 representation honesty, register S05/S09/S16).
///
/// Explicit failures instead of silent no-ops:
/// * the selector matches no edge → `Err`;
/// * no matched edge is machinable by the analytic bevel engine (concave/reflex edges are not) → `Err`
///   listing every edge and its reason, plus how to get a real concave fillet (the OCCT back end);
/// * more machinable edges than [`MAX_BEVEL_EDGES_PER_CALL`] → `Err` naming the edges that would
///   have been dropped (register S16) instead of truncating them;
/// * the blend build produces no blend face → `Err`.
pub fn apply_fillet_with_self_healing_report(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    requested_radius_mm: f64,
    feature_tag: &str,
) -> Result<(BRepSolid, FilletReport), String> {
    if !requested_radius_mm.is_finite() || requested_radius_mm <= 0.0 {
        return Err(format!(
            "apply_fillet: radius must be a finite positive length, got {requested_radius_mm}"
        ));
    }

    let selected = evaluate_selector(solid, selector)?;
    if selected.is_empty() {
        return Err(format!(
            "apply_fillet: the selector matched no edge on solid '{}', so nothing can be filleted; \
             refusing to return the untouched solid as a successful fillet (contract D15.5, register S09). \
             Suggestion: target at least one convex edge, e.g. edges(convex && axis_max(+Z)).",
            solid.name
        ));
    }

    let (ordered, skipped_edges) = classify_bevel_edges(solid, &selected);
    if ordered.is_empty() {
        let details = skipped_edges
            .iter()
            .map(|s| format!("edge {}: {}", s.edge_id, s.reason))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!(
            "apply_fillet: none of the {} selected edge(s) on solid '{}' can be filleted by the analytic \
             back end ({}); refusing to return the untouched solid as a successful fillet (register S09). \
             Suggestion: a concave/reflex (inward) fillet is a rolling-ball feature that the analytic beam-cut \
             engine does not implement — use the OCCT back end (`--features occt`), or remove the concave edges \
             from the selector.",
            selected.len(),
            solid.name,
            details
        ));
    }
    if ordered.len() > MAX_BEVEL_EDGES_PER_CALL {
        let dropped: Vec<String> = ordered[MAX_BEVEL_EDGES_PER_CALL..]
            .iter()
            .map(|id| id.to_string())
            .collect();
        return Err(format!(
            "apply_fillet: the selector matches {} machinable edges on solid '{}', which exceeds the per-call \
             limit of {}; filletting only the first {} would silently drop edges [{}] (register S16). \
             Suggestion: split the feature into several fillet calls with narrower selectors, e.g. \
             edges(convex && axis_max(+Z)) then edges(convex && axis_min(+Z)), or use \
             within_sphere(...) to work one region at a time.",
            ordered.len(),
            solid.name,
            MAX_BEVEL_EDGES_PER_CALL,
            MAX_BEVEL_EDGES_PER_CALL,
            dropped.join(", ")
        ));
    }

    let edge_set: HashSet<u32> = ordered.iter().copied().collect();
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
        (safe_r, Some(()))
    } else {
        (requested_radius_mm, None)
    };

    let (filleted, applied) = build_bevel_for_edge_ids(solid, &ordered, effective_r, feature_tag, true);
    if applied.is_empty() {
        return Err(format!(
            "apply_fillet: the blend builder produced no fillet face for any of the {} selected edge(s) on \
             solid '{}' (radius {:.3}mm); refusing to report a successful fillet",
            ordered.len(),
            solid.name,
            effective_r
        ));
    }

    // The D17 rule: the reported radius is what the produced geometry *has*, never what was asked for.
    let mut measured_radii: Vec<f64> = filleted
        .faces
        .iter()
        .filter(|f| f.provenance_feature == feature_tag)
        .filter_map(|f| f.cylinder_radius_mm)
        .filter(|r| r.is_finite() && *r > 0.0)
        .collect();
    measured_radii.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let actual_radius_mm = measured_radii.last().copied().ok_or_else(|| {
        format!(
            "apply_fillet: the blend build reported {} applied edge(s) but the resulting B-Rep has no \
             cylindrical blend face for feature '{}'; refusing to report an unverifiable radius",
            applied.len(),
            feature_tag
        )
    })?;

    let applied_edge_ids: Vec<u32> = applied.iter().map(|a| a.edge_id).collect();
    let max_chord_deviation = applied
        .iter()
        .map(|a| a.chord_deviation_mm)
        .fold(0.0_f64, f64::max)
        .max(0.0);

    let mut reason = format!(
        "analytic fillet fallback: the rolling-ball arc of every filleted edge is approximated by {} planar \
         chord facet(s) (max chord deviation {:.3} mm); actual blend radius {:.3} mm, requested {:.3} mm, max safe \
         {:.3} mm",
        FILLET_ARC_FACETS_PER_EDGE, max_chord_deviation, actual_radius_mm, requested_radius_mm, max_safe_radius
    );
    if effective_r < requested_radius_mm - 1e-12 {
        reason.push_str(&format!(
            "; the requested radius was reduced to the geometric wall/face span ({:.3} mm)",
            max_safe_radius
        ));
    }
    let not_filleted = selected.len() - applied_edge_ids.len();
    if not_filleted > 0 {
        reason.push_str(&format!(
            "; {} of {} selected edge(s) were not filleted (skipped ids: [{}])",
            not_filleted,
            selected.len(),
            skipped_edges
                .iter()
                .map(|s| s.edge_id.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    // D17 rule 2: a faceted blend surface is *not* the exact rolling-ball B-Rep, so the result is
    // degraded by construction and the bound is the chord deviation in millimetres (rule 3).
    let honesty = RepresentationHonesty::degraded(
        RepresentationKind::FacetedBrep,
        AccuracyContract::approximate(max_chord_deviation, AccuracyUnit::Millimeter),
        reason.clone(),
    )
    .map_err(|violation| format!("apply_fillet: cannot build a D17 honesty record: {violation}"))?;

    // Keep the legacy warning channel (contract D15.2) aligned with the measurement: `fallback_value_mm`
    // is the radius the geometry really has, not the radius the planner aimed for.
    let warning = warning.map(|()| SelfHealingWarningContract {
        feature_name: feature_tag.to_string(),
        requested_value_mm: requested_radius_mm,
        fallback_value_mm: actual_radius_mm,
        reason: reason.clone(),
        offending_edge_ids: applied_edge_ids.clone(),
        suggested_code_patch: format!("fillet(radius = {:.2}mm)", actual_radius_mm),
    });

    Ok((
        filleted,
        FilletReport {
            requested_radius_mm,
            actual_radius_mm,
            max_safe_radius_mm: max_safe_radius,
            applied_edge_ids,
            skipped_edges,
            applied,
            warning,
            honesty,
        },
    ))
}

/// Apply fillet with self-healing; the D17 honesty record is available via
/// [`apply_fillet_with_self_healing_report`].
pub fn apply_fillet_with_self_healing(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    requested_radius_mm: f64,
    feature_tag: &str,
) -> Result<(BRepSolid, Option<SelfHealingWarningContract>), String> {
    let (filleted, report) = apply_fillet_with_self_healing_report(solid, selector, requested_radius_mm, feature_tag)?;
    Ok((filleted, report.warning))
}

pub fn apply_chamfer_geometry(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    distance_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if !distance_mm.is_finite() || distance_mm <= 0.0 {
        return Err(format!(
            "apply_chamfer: distance must be a finite positive dimension, got {distance_mm}"
        ));
    }
    let target_edge_ids = evaluate_selector(solid, selector)?;
    if target_edge_ids.is_empty() {
        return Ok(solid.clone());
    }
    let edge_set: HashSet<u32> = target_edge_ids.iter().copied().collect();
    let max_safe = estimate_max_safe_fillet_radius(solid, &edge_set);
    let max_allowed = max_safe * 0.95;
    // S07: the chamfer used to be silently shrunk to `max_safe * 0.95`, which removes
    // less material than requested while reporting success. Refuse it instead.
    if distance_mm > max_allowed {
        return Err(format!(
            "apply_chamfer: requested distance {distance_mm:.3} mm exceeds the maximum safe chamfer distance \
             {max_allowed:.3} mm (95% of the adjacent face span {max_safe:.3} mm); refusing to silently shrink \
             the chamfer — request a distance <= {max_allowed:.3} mm"
        ));
    }
    build_chamfer_or_fillet_geometry(solid, &edge_set, distance_mm, feature_tag, false)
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

/// Reason text for an edge that is machinable but is not planar-planar, so the analytic bevel engine
/// prefers the planar-planar edges of the same selection (`None` is recorded when nothing is dropped).
pub const SKIP_REASON_NOT_PLANAR_PLANAR: &str =
    "not a planar-planar edge; the analytic bevel engine only cuts planar-planar edges, so this edge was not beveled";

/// The filter that used to live inline in the bevel loop: a machinable edge needs a convexity tag of
/// `Convex`, a dihedral angle at least [`BEVEL_MIN_DIHEDRAL_DEVIATION_DEG`] away from flat, a
/// non-degenerate length and two adjacent faces.
fn bevel_skip_reason(solid: &BRepSolid, edge: &BRepEdge) -> Option<String> {
    if edge.convexity != EdgeConvexityTag::Convex {
        return Some(format!(
            "not a convex edge (convexity {:?}); a concave/reflex fillet is a different feature",
            edge.convexity
        ));
    }
    if (edge.dihedral_angle_deg - 180.0).abs() < BEVEL_MIN_DIHEDRAL_DEVIATION_DEG {
        return Some(format!(
            "dihedral angle {:.3} deg is within {:.1} deg of flat, so there is no corner to bevel",
            edge.dihedral_angle_deg, BEVEL_MIN_DIHEDRAL_DEVIATION_DEG
        ));
    }
    if edge.length_mm < BEVEL_MIN_EDGE_LENGTH_MM {
        return Some(format!(
            "degenerate (zero-length) edge, length {:.6} mm",
            edge.length_mm
        ));
    }
    if edge.adjacent_face_ids.len() < 2 {
        return Some(format!(
            "edge only has {} adjacent face(s); a bevel needs two",
            edge.adjacent_face_ids.len()
        ));
    }
    let faces: Vec<&crate::brep::BRepFace> = edge
        .adjacent_face_ids
        .iter()
        .filter_map(|fid| solid.faces.iter().find(|f| f.face_id == *fid))
        .collect();
    if faces.len() < 2 {
        return Some("one of the adjacent faces is missing from the solid".to_string());
    }
    let n1 = Vector3::from(faces[0].normal).normalize();
    let n2 = Vector3::from(faces[1].normal).normalize();
    if n1.dot(&n2) > 0.95 {
        return Some(format!(
            "adjacent faces are nearly tangent (normal dot {:.4} > 0.95), so the bevel cutter would degenerate",
            n1.dot(&n2)
        ));
    }
    None
}

fn is_planar_planar(solid: &BRepSolid, edge: &BRepEdge) -> bool {
    let f1 = solid.faces.iter().find(|f| f.face_id == edge.adjacent_face_ids[0]);
    let f2 = solid.faces.iter().find(|f| f.face_id == edge.adjacent_face_ids[1]);
    matches!(
        (f1.map(|f| &f.surface), f2.map(|f| &f.surface)),
        (
            Some(AnalyticalSurface::Plane { .. }),
            Some(AnalyticalSurface::Plane { .. })
        )
    )
}

/// Partition the selector's edges into the ordered bevel list and the refused edges with a reason.
///
/// Order is the historical bevel order: planar-planar structural edges first (so circular bore chords
/// do not drown out outer edges or cause excessive sequential BSP cuts), longest first. No truncation
/// happens here — the caller decides, so an over-limit selection can be an explicit error (S16).
fn classify_bevel_edges(solid: &BRepSolid, selected: &[u32]) -> (Vec<u32>, Vec<SkippedEdge>) {
    let mut skipped: Vec<SkippedEdge> = Vec::new();
    let mut machinable: Vec<&BRepEdge> = Vec::new();
    for edge_id in selected {
        let Some(edge) = solid.edges.iter().find(|e| e.edge_id == *edge_id) else {
            skipped.push(SkippedEdge {
                edge_id: *edge_id,
                reason: "edge id is not present in this solid".to_string(),
            });
            continue;
        };
        match bevel_skip_reason(solid, edge) {
            Some(reason) => skipped.push(SkippedEdge {
                edge_id: *edge_id,
                reason,
            }),
            None => machinable.push(edge),
        }
    }

    let planar: Vec<&BRepEdge> = machinable
        .iter()
        .copied()
        .filter(|e| is_planar_planar(solid, e))
        .collect();
    let mut chosen: Vec<&BRepEdge> = if planar.is_empty() {
        machinable
    } else {
        let planar_ids: HashSet<u32> = planar.iter().map(|e| e.edge_id).collect();
        for edge in machinable.iter().filter(|e| !planar_ids.contains(&e.edge_id)) {
            skipped.push(SkippedEdge {
                edge_id: edge.edge_id,
                reason: SKIP_REASON_NOT_PLANAR_PLANAR.to_string(),
            });
        }
        planar
    };
    chosen.sort_by(|a, b| b.length_mm.partial_cmp(&a.length_mm).unwrap());
    (chosen.into_iter().map(|e| e.edge_id).collect(), skipped)
}

/// Real geometric edge fillet/chamfer: constructs rolling-ball arc / chamfer cutter prisms for the
/// given (already classified, ordered) edges and subtracts them cleanly from `solid` so adjacent faces
/// trim back to the contact rails and cylindrical/chamfer blend faces are spliced watertightly.
///
/// Returns the produced solid and one [`AppliedBevelEdge`] per edge the boolean really cut. An edge
/// whose cutter could not be built, or whose subtraction did not produce a watertight solid, is
/// *not* reported as applied — silence here used to be indistinguishable from success (register S05).
fn build_bevel_for_edge_ids(
    solid: &BRepSolid,
    ordered_edge_ids: &[u32],
    radius_mm: f64,
    feature_tag: &str,
    is_fillet: bool,
) -> (BRepSolid, Vec<AppliedBevelEdge>) {
    let mut cur = solid.clone();
    let mut applied: Vec<AppliedBevelEdge> = Vec::new();

    for edge_id in ordered_edge_ids {
        let Some(e) = solid.edges.iter().find(|e| e.edge_id == *edge_id) else {
            continue;
        };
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
        let t_dir = (p1 - p0).normalize();
        // Rolling-ball verification on analytical planes
        if is_fillet {
            let s1 = ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(p0), n1, t_dir),
            };
            let s2 = ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(p0), n2, t_dir),
            };
            let _ = RollingBallFilletSolver::solve_variable_radius_fillet(
                &s1,
                &s2,
                -1.0,
                -1.0,
                &[Point3::from(p0), Point3::from(p1)],
                &[radius_mm, radius_mm],
            );
        }

        if let Some(cutter) = build_edge_bevel_cutter(p0, p1, n1, n2, radius_mm, is_fillet, feature_tag) {
            if let Ok((next_solid, _)) =
                boolean_brep_fast(&cur, &cutter, ConstructiveOpKind::BooleanSubtract, feature_tag, false)
            {
                if next_solid.is_watertight && next_solid.volume_mm3 > 1.0 {
                    cur = next_solid;
                    let cos_theta = n1.dot(&n2).clamp(-0.99, 0.99);
                    // The arc spans the angle between the two tangency radii, which are parallel to the
                    // outward face normals `n1`/`n2`; that angle is `acos(n1·n2)`, i.e. exactly `theta`.
                    // (It is NOT `pi - theta`: using the supplement under-estimated the chord bound for
                    // obtuse normals / sharp convex corners and over-estimated it for the reverse case.)
                    let arc_span_rad = cos_theta.acos();
                    // `FILLET_ARC_FACETS_PER_EDGE` chords span the arc, so one chord subtends
                    // `arc_span / facets` and its sagitta is `r * (1 - cos(arc_span / (2 * facets)))`.
                    let half_chord_rad = arc_span_rad / (2.0 * FILLET_ARC_FACETS_PER_EDGE as f64);
                    applied.push(AppliedBevelEdge {
                        edge_id: *edge_id,
                        arc_span_deg: arc_span_rad.to_degrees(),
                        chord_deviation_mm: radius_mm * (1.0 - half_chord_rad.cos()),
                    });
                }
            }
        }
    }

    (cur, applied)
}

/// Shared entry point for the chamfer path (the fillet path uses
/// [`apply_fillet_with_self_healing_report`] so it can report a measured radius).
fn build_chamfer_or_fillet_geometry(
    solid: &BRepSolid,
    edge_set: &HashSet<u32>,
    radius_mm: f64,
    feature_tag: &str,
    is_fillet: bool,
) -> Result<BRepSolid, String> {
    let mut selected: Vec<u32> = edge_set.iter().copied().collect();
    selected.sort_unstable();
    let (ordered, _skipped) = classify_bevel_edges(solid, &selected);
    if ordered.is_empty() {
        return Ok(solid.clone());
    }
    if ordered.len() > MAX_BEVEL_EDGES_PER_CALL {
        let dropped: Vec<String> = ordered[MAX_BEVEL_EDGES_PER_CALL..]
            .iter()
            .map(|id| id.to_string())
            .collect();
        return Err(format!(
            "{}: the selector matches {} machinable edges on solid '{}', which exceeds the per-call limit of \
             {}; beveling only the first {} would silently drop edges [{}] (register S16). Suggestion: split the \
             feature into several calls with narrower selectors.",
            if is_fillet { "apply_fillet" } else { "apply_chamfer" },
            ordered.len(),
            solid.name,
            MAX_BEVEL_EDGES_PER_CALL,
            MAX_BEVEL_EDGES_PER_CALL,
            dropped.join(", ")
        ));
    }
    let (out, _applied) = build_bevel_for_edge_ids(solid, &ordered, radius_mm, feature_tag, is_fillet);
    Ok(out)
}

/// Build a closed watertight cutter prism along edge `(p0, p1)` bounded by planes strictly outside
/// `n1`, `n2` at the apex `corner_out` and the bevel/fillet-arc face inside the material, so
/// `solid \ cutter` trims the edge cleanly with star-triangulated end caps!
fn build_edge_bevel_cutter(
    p0: Vector3<f64>,
    p1: Vector3<f64>,
    n1: Vector3<f64>,
    n2: Vector3<f64>,
    r: f64,
    is_fillet: bool,
    tag: &str,
) -> Option<BRepSolid> {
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

    let arc_steps = if is_fillet { 2usize } else { 1usize };
    let rail1 = u1 * setback;
    let rail2 = u2 * setback;
    let mut arc_pts = Vec::with_capacity(arc_steps + 1);
    if is_fillet {
        let center_dist = r / half_interior.sin().max(0.2);
        let c_rel = bis_in * center_dist;
        let a1 = rail1 - c_rel;
        let a2 = rail2 - c_rel;
        for k in 0..=arc_steps {
            let frac = k as f64 / arc_steps as f64;
            arc_pts.push((a1 * (1.0 - frac) + a2 * frac).normalize() * r + c_rel);
        }
    } else {
        arc_pts.push(rail1);
        arc_pts.push(rail2);
    }

    // Extend the start/end bevel segments along their plane strictly outside faces 1 and 2
    // so no cutter edge lands right on the boundary face plane.
    let d_start = (arc_pts[0] - arc_pts[1]).try_normalize(1e-12).unwrap_or(u1);
    let d_end = (arc_pts[arc_pts.len() - 1] - arc_pts[arc_pts.len() - 2])
        .try_normalize(1e-12)
        .unwrap_or(u2);
    arc_pts[0] += d_start * 0.5;
    let last_i = arc_pts.len() - 1;
    arc_pts[last_i] += d_end * 0.5;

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
        let surf = if is_fillet && i >= 1 && i < 1 + arc_steps {
            AnalyticalSurface::Cylinder {
                origin: [p0.x, p0.y, p0.z],
                axis: [t.x, t.y, t.z],
                radius: r,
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

/// Apply true geometric thin-wall shell operation.
///
/// # Supported inputs
///
/// * bodies bounded by surfaces this kernel can offset analytically (plane / cylinder / sphere /
///   cone) — including bodies that already carry inner cavities (bores): both boundaries are offset
///   by exactly `thickness_mm`, the bore wall outwards and the outer wall inwards;
/// * bodies without cavities whose offset surfaces are not analytic (torus / NURBS), through the
///   legacy vertex-normal fallback.
///
/// # Refused inputs (`WP-18.4`)
///
/// * a thickness that cannot leave a cavity at all (per axis, open-face aware — `WP-K10` / F08);
/// * a body with inner cavity faces whose analytic offset the kernel cannot certify, i.e. the case
///   where the inner offset inverts. Until `WP-18.4` this fell through to a bounding-box envelope
///   ("holed shell") that fabricated a body instead of a shell; it is now an explicit `Err`. See
///   [`apply_shell_legacy`] for the measured numbers.
pub fn apply_shell_with_self_healing(
    solid: &BRepSolid,
    open_faces: &SemanticSelectorContract,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    // WP-18.4 / R03: refuse to start an analytic offset the request no longer has budget for.
    crate::brep::check_request_deadline("apply_shell", "the analytic constant-wall offset")?;
    if thickness_mm <= 0.05 {
        return Err("Shell thickness must be > 0.05 mm".into());
    }
    let open_ids: HashSet<u32> = evaluate_selector(solid, open_faces)?.into_iter().collect();

    // WP-K10 / D4: a request that cannot leave a cavity is a request error, not a geometry result.
    // This must be judged **per axis and open-face aware** (register F08): a removed face only needs
    // one wall of thickness `t` on its axis, a closed axis needs two (`2t`). A single global
    // `2t < min_extent` precondition falsely rejects legal open-top shells (the 100x80x50 box
    // legitimately takes t = 30/35/39: the open +Z axis only needs t < 50 while the closed y axis
    // needs 2t < 80), and a missing precondition lets a collapsing request silently return the
    // unchanged body (a 2 mm plate open-top shelled by t = 2/2.5 came back Ok at 16,000 mm^3).
    let mut open_axis = [false; 3];
    for face in &solid.faces {
        if !open_ids.contains(&face.face_id) {
            continue;
        }
        let normal = Vector3::from(face.normal);
        let axis = if normal.x.abs() >= normal.y.abs() && normal.x.abs() >= normal.z.abs() {
            0
        } else if normal.y.abs() >= normal.z.abs() {
            1
        } else {
            2
        };
        if normal[axis].abs() > 0.8 {
            open_axis[axis] = true;
        }
    }
    for (axis, &axis_is_open) in open_axis.iter().enumerate() {
        let extent = solid.bbox_max[axis] - solid.bbox_min[axis];
        if !extent.is_finite() || extent <= 0.0 {
            continue;
        }
        let walls = if axis_is_open { 1.0 } else { 2.0 };
        let needed = walls * thickness_mm;
        if needed >= extent - 1e-9 {
            return Err(format!(
                "shell: impossible thickness: a {thickness_mm:.6} mm inward shell cannot leave a cavity \
                 in this body (axis {axis} spans {extent:.6} mm, {walls:.0} side(s) offset, so the walls \
                 would need {needed:.6} mm of it); the inner offsets self-intersect and the shell \
                 collapses (contract D4.4)"
            ));
        }
    }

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
            // WP-18.4: `try_` rather than the infallible builder — a refused polygon set is an
            // `Err` for this request, not an empty body handed back as a success.
            let shelled = try_build_brep_solid_from_polys(feature_tag, polys)?;
            if shelled.is_watertight && shelled.volume_mm3 > 1.0 {
                return ensure_shell_removed_material(solid, shelled, thickness_mm, feature_tag);
            }
        }
        let core = try_build_brep_solid_from_polys(&format!("{}_core", feature_tag), core_polys)?;
        if core.is_watertight && core.volume_mm3 > 1.0 {
            if let Ok((shelled, _)) =
                boolean_brep_fast(solid, &core, ConstructiveOpKind::BooleanSubtract, feature_tag, false)
            {
                if shelled.is_watertight && shelled.volume_mm3 > 1.0 {
                    return ensure_shell_removed_material(solid, shelled, thickness_mm, feature_tag);
                }
            }
        }
    }

    // Honest fallback for surfaces without an analytic offset (torus / NURBS) and for inputs the
    // analytic offset cannot certify. A body with inner cavities is *refused* there instead of being
    // answered with a bounding-box envelope (`WP-18.4`, see `apply_shell_legacy`).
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
            // `orient` already returns the material-outward normal, so the signed distance is the
            // plain projection onto it. Multiplying by `sign` again inverted the distance whenever
            // the stored plane normal opposes the outward hint (a cap whose `same_sense` is false),
            // and the fixed-point solve then moved the vertex *away* from the offset plane on every
            // pass: the tube fixture's bottom-cap rim diverged to z = -2^64 after the 64 iterations
            // (WP-18.4, exposed once the direct analytic bore trim started producing those caps).
            let (_, n) = orient(n);
            Some(((p - Vector3::from(*origin)).dot(&n), n))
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

/// The *unoriented* geometric normal of an analytic surface at `p` (i.e. the surface's own normal
/// before it is oriented against the material side). Needed when a face's offset surface has to be
/// re-tagged: a bore cylinder's own normal points *into* the material, so the stored surface must be
/// offset outwards (radius + t), not inwards.
fn shell_surface_normal(surface: &AnalyticalSurface, p: Vector3<f64>) -> Option<Vector3<f64>> {
    match surface {
        AnalyticalSurface::Plane { normal, .. } => Vector3::from(*normal).try_normalize(1e-12),
        AnalyticalSurface::Cylinder { origin, axis, .. } => {
            let ax = Vector3::from(*axis).try_normalize(1e-12)?;
            let d = p - Vector3::from(*origin);
            let perp = d - ax * d.dot(&ax);
            perp.try_normalize(1e-12)
        }
        AnalyticalSurface::Sphere { center, .. } => (p - Vector3::from(*center)).try_normalize(1e-12),
        AnalyticalSurface::Cone {
            origin,
            axis,
            semi_angle_deg,
            ..
        } => {
            let u = Vector3::from(*axis).try_normalize(1e-12)?;
            let alpha = semi_angle_deg.to_radians();
            let d = p - Vector3::from(*origin);
            let h = d.dot(&u);
            let perp = d - u * h;
            let rho = perp.norm();
            if rho < 1e-9 {
                return None;
            }
            Some((perp / rho) * alpha.cos() - u * alpha.sin())
        }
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
                // The offset surface's *parameters* must come from the surface's own normal vs the
                // material-outward hint, not from `shell_signed_distance`'s already-oriented normal
                // (which is always within 90 deg of the hint). Getting this from the oriented normal
                // silently shrank every cavity cylinder by `t` instead of growing it (a Ø20 bore's
                // offset bore came out at radius 5 instead of 15, which the tessellated volume could
                // not see but the exact B-Rep attribution could not survive).
                let own_normal = shell_surface_normal(&face.surface, Vector3::from(*v))?;
                let sign = if own_normal.dot(&normal_hint) >= 0.0 { 1.0 } else { -1.0 };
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
    // WP-18.4: the offset solve can diverge on a body that is already a shell (the incident offset
    // surfaces have no common point any more), and a non-finite vertex would poison every later
    // B-Rep weld. Bail out here so the caller takes its (explicit) refusal path instead of building
    // a body full of NaN corners.
    if offset_verts
        .iter()
        .any(|v| !v.x.is_finite() || !v.y.is_finite() || !v.z.is_finite())
    {
        return None;
    }
    Some(core_polys)
}

/// Refuses a shell result that removed no material — a silent no-op dressed up as a success.
///
/// Contract D4.3 states the rule for the OCCT shell path ("a result whose volume did not change is a
/// silent no-op and becomes `Err`"); `WP-K10` applied the same reasoning to the analytic path's
/// infeasible-thickness requests. `WP-18.4` needs it for a third case: **shelling a body that is
/// already a shell whose walls are not thicker than `t`**. Every point of such a body is already
/// within `t` of its boundary, so the erosion is empty and the "shell" is the input itself —
/// geometrically consistent, but a caller cannot distinguish it from "the request did nothing".
///
/// Measured before this guard: a 100 x 80 x 50 block closed-shelled by 5 mm (148,000 mm^3), then
/// shelled again by 5 mm, answered `Ok` with exactly 148,000 mm^3 — the unchanged input.
///
/// The refusal names the measured volumes so the caller can see what happened, instead of having to
/// compare the result against its own input to notice that nothing moved.
fn ensure_shell_removed_material(
    solid: &BRepSolid,
    shelled: BRepSolid,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    // Relative slack of the "did anything happen" test. A real shell removes `t` times the wall
    // area, which is many orders of magnitude above this; only an exactly unchanged body trips it.
    const SHELL_NOOP_REL_TOL: f64 = 1e-9;
    let before = solid.volume_mm3;
    if shelled.volume_mm3 >= before * (1.0 - SHELL_NOOP_REL_TOL) {
        return Err(format!(
            "shell: the {thickness_mm:.6} mm inward shell removes no material from '{feature_tag}': the \
             result is {:.6} mm^3 against the input's {before:.6} mm^3, i.e. the body is the same. Every \
             point of this body is already within {thickness_mm:.6} mm of its boundary (it is itself a \
             shell of that wall thickness, or thinner), so the inward offset has nothing to remove and \
             returning the unchanged body would be a silent no-op (contract D4.3)",
            shelled.volume_mm3
        ));
    }
    Ok(shelled)
}

/// Legacy vertex-normal offset shell: the historical fallback for surfaces this kernel cannot
/// offset analytically (torus / NURBS).
///
/// # Why a body with inner cavities is refused here (`WP-18.4`)
///
/// The old fallback branched into `apply_holed_shell`, which replaced the body's **entire** inner
/// boundary with an axis-aligned bounding-box envelope minus a cylindrical sleeve per bore. That is
/// not a constant-wall-thickness shell: on a Ø40/Ø20 x 50 tube (10 mm wall) closed-shelled by 5 mm —
/// a request whose inner offset `r + t = 15` meets its outer offset `R − t = 15` and therefore leaves
/// nothing — it answered `Ok` with 38,463.891 mm³, i.e. 81.6 % of the 47,123.890 mm³ input, and with
/// `t = 6` it answered `Ok` with 44,203.829 mm³, *more* material for a thicker shell (`WP-K10` REVIEW
/// P2-2, register S05). The envelope was a silent lie about the geometry, and the same lie was
/// available to every cavity-bearing part whose analytic offset the kernel could not certify.
///
/// The honest answer for an uncertifiable cavity offset is therefore `Err`: the caller learns that
/// this thickness/body combination is not supported, instead of receiving a body that is neither the
/// input nor a shell.
fn apply_shell_legacy(
    solid: &BRepSolid,
    open_ids: &HashSet<u32>,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    // A body with inner cavity faces needs *both* boundaries offset (the bore wall moves outward by
    // `t`, the outer wall inward by `t`). The vertex-normal fallback cannot do that, and the old
    // bounding-box envelope shortcut fabricated a body instead. Refuse explicitly.
    let has_cavities = solid.faces.iter().any(|f| f.is_inner_cavity);
    if has_cavities {
        return Err(format!(
            "shell: the analytic constant-wall offset could not be certified for this body, and it \
             carries inner cavity faces, so the historical bounding-box envelope shortcut is not used \
             either (an axis-aligned envelope is not a constant-thickness shell: it silently returned a \
             non-shell body — WP-K10 REVIEW P2-2 / register S05). Reduce the thickness or simplify the \
             cavity; nothing was returned for '{feature_tag}' at t = {thickness_mm:.6} mm"
        ));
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

    // WP-18.4: report a refused polygon set as an `Err` (a non-finite offset vertex must not become
    // an empty body that the next watertight check would silently misread).
    let core_solid = try_build_brep_solid_from_polys(&format!("{}_core", feature_tag), core_polys)?;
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
    ensure_shell_removed_material(solid, shelled, thickness_mm, feature_tag)
}
