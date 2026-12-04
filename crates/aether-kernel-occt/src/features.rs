//! Fillet / chamfer / shell on OCCT solids — **owned by T3**.
//!
//! T3 implements these inside a single lock scope and a single `Solid` instance: an `Edge` must
//! never be cloned out of the borrow (a clone is a *foreign* edge and `fillet_edges` then fails
//! with `"MakeFillet did not complete"`). The edge/face is therefore always re-borrowed from the
//! solid that is being modified, inside `OcctKernel::with_solid` (contract D1).
//!
//! # Decisions implemented here
//!
//! * **D15.5 — no silent empty selection.** All three entry points return `Err` when the selector
//!   resolves to no usable edge/face. Returning `Ok(base)` would claim a feature that never ran.
//! * **D4 — inward shell only.** `apply_shell` always passes `-|thickness|` to OCCT (a positive
//!   thickness grows the body outward, contract D4.1). A sealed body is *not* an error by itself:
//!   OCCT happily produces a closed hollow body for `-2`. The real failure criterion is geometric
//!   collapse/self-intersection (`-30` on a 50 mm plate). Two independent invariants re-check every
//!   `Ok`: a result whose volume did not change is a silent no-op and becomes `Err`
//!   (`"changed nothing"`, contract D4.3), and an inward shell must not move the outer bounding box
//!   (tolerance `1e-5` mm, contract D4.2/D12).
//! * **D15.1 — no self-healing.** `apply_fillet` returns `(handle, None)` on success and passes
//!   OCCT's `Err` text through untouched; the analytic backend is the only one that heals.
//! * **New handle per feature.** The base handle stays valid and unchanged; the result is stored
//!   under a fresh id (`insert_new`), matching the analytic kernel's "produce a new version" shape.

use aether_contracts::{
    SelfHealingWarningContract, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use cadrum::{DVec3, Edge, Face, Solid, SurfaceKind, Tessellation};

use crate::OcctKernel;

/// Absolute tolerance, in mm, for "this endpoint is at the bounding-box corner" in the temporary
/// picker. OCCT's `bounding_box()` is a tolerance-inflated loose box (contract D12), hence `1e-6`
/// rather than an exact comparison.
const POSITION_TOL_MM: f64 = 1e-6;

/// Absolute tolerance, in mm, for the "an inward shell must not move the outer box" invariant.
const SHELL_BBOX_TOL_MM: f64 = 1e-5;

/// Relative volume change below which an `Ok` shell result counts as a silent no-op (contract D4.3).
const SHELL_NOOP_REL_TOL: f64 = 1e-6;

pub(crate) fn apply_fillet(
    kernel: &OcctKernel,
    base_handle: u64,
    selector: &SemanticSelectorContract,
    radius_mm: f64,
) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
    if !radius_mm.is_finite() || radius_mm <= 0.0 {
        return Err(format!("apply_fillet: radius must be finite and > 0, got {radius_mm}"));
    }
    let filleted = kernel.with_solid(base_handle, |solid| -> Result<Solid, String> {
        let edge_ids = temp_resolve_edges(solid, selector)?;
        let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| edge_ids.contains(&edge.id())).collect();
        if edges.is_empty() {
            return Err("apply_fillet: the selector matched no edges that still exist on the solid".into());
        }
        solid.fillet_edges(radius_mm, edges).map_err(|error| error.to_string())
    })??;
    // Contract D15.1: OCCT never self-heals, so a success carries no warning; a failure above has
    // already been passed through as the raw `Fillet failed: …` text.
    Ok((kernel.insert_new(filleted), None))
}

pub(crate) fn apply_chamfer(
    kernel: &OcctKernel,
    base_handle: u64,
    selector: &SemanticSelectorContract,
    distance_mm: f64,
) -> Result<u64, String> {
    if !distance_mm.is_finite() || distance_mm <= 0.0 {
        return Err(format!(
            "apply_chamfer: distance must be finite and > 0, got {distance_mm}"
        ));
    }
    let chamfered = kernel.with_solid(base_handle, |solid| -> Result<Solid, String> {
        let edge_ids = temp_resolve_edges(solid, selector)?;
        let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| edge_ids.contains(&edge.id())).collect();
        if edges.is_empty() {
            return Err("apply_chamfer: the selector matched no edges that still exist on the solid".into());
        }
        solid
            .chamfer_edges(distance_mm, edges)
            .map_err(|error| error.to_string())
    })??;
    Ok(kernel.insert_new(chamfered))
}

pub(crate) fn apply_shell(
    kernel: &OcctKernel,
    base_handle: u64,
    open_faces: &SemanticSelectorContract,
    thickness_mm: f64,
) -> Result<u64, String> {
    if !thickness_mm.is_finite() || thickness_mm == 0.0 {
        return Err(format!(
            "apply_shell: thickness must be finite and non-zero, got {thickness_mm}"
        ));
    }
    // Contract D4.1: the project only ever wants an inward shell, and OCCT grows the body outward
    // for a positive thickness, so the sign is forced instead of trusting the caller.
    let signed_thickness = -thickness_mm.abs();

    let (input_volume, input_bbox, shelled) =
        kernel.with_solid(base_handle, |solid| -> Result<(f64, [DVec3; 2], Solid), String> {
            let input_volume = solid.volume();
            let input_bbox = solid.bounding_box();
            let face_ids = temp_resolve_faces(solid, open_faces)?;
            let open: Vec<&Face> = solid.iter_face().filter(|face| face_ids.contains(&face.id())).collect();
            if open.is_empty() {
                return Err("apply_shell: the selector matched no faces that still exist on the solid".into());
            }
            let shelled = shell_core(solid, &open, signed_thickness).map_err(|error| error.to_string())?;
            Ok((input_volume, input_bbox, shelled))
        })??;

    // Invariant 1 (contract D4.3): OCCT can answer `Ok` with the untouched input body — a silent
    // no-op (`probe.log` §3: an open-top box with a -40 mm offset). Never forward that as success.
    let output_volume = shelled.volume();
    if (output_volume - input_volume).abs() / input_volume < SHELL_NOOP_REL_TOL {
        return Err(format!(
            "apply_shell: shell changed nothing; OCCT returned the original solid \
             (thickness {signed_thickness} mm, volume {input_volume:.6} mm^3)"
        ));
    }

    // Invariant 2 (contract D4.2/D12): an inward shell keeps the outer boundary where it was. A
    // moved bounding box means the offset grew the body instead of hollowing it.
    let output_bbox = shelled.bounding_box();
    for axis in 0..3 {
        let lower_moved = (output_bbox[0][axis] - input_bbox[0][axis]).abs();
        let upper_moved = (output_bbox[1][axis] - input_bbox[1][axis]).abs();
        if lower_moved > SHELL_BBOX_TOL_MM || upper_moved > SHELL_BBOX_TOL_MM {
            return Err(format!(
                "apply_shell: the inward shell changed the bounding box on axis {axis} \
                 ([{:.7}, {:.7}] -> [{:.7}, {:.7}]); refusing a shell that grew outward",
                input_bbox[0][axis], input_bbox[1][axis], output_bbox[0][axis], output_bbox[1][axis]
            ));
        }
    }

    Ok(kernel.insert_new(shelled))
}

/// The single OCCT call shared by `apply_shell` and the unit tests that pin the sealed-box facts.
///
/// `thickness` is passed through **signed**: `apply_shell` always hands over `-|t|`, while the
/// unit tests exercise OCCT's sealed-body branch with the raw negative value (contract D4.4).
pub(crate) fn shell_core(solid: &Solid, open_faces: &[&Face], thickness: f64) -> Result<Solid, cadrum::Error> {
    solid.shell(thickness, open_faces.iter().copied())
}

// ===========================================================================
// TEMP-SELECTOR: everything below replaces T4's semantic selector until T4.5.
//
// The plan's T4.5 brief deletes this whole section and calls
// `selector::resolve_edges(&solid, selector)` / `selector::resolve_faces(&solid, selector)`
// instead. Until then this code has exactly two jobs:
//
//   1. pick the same element the real selector will resolve to, deterministically (the
//      geometric rule documented on each `temp_pick_*` function), and
//   2. refuse — never guess — when a selector matches nothing or matches something other
//      than that element. Contract D15.5 makes "no usable selection" an `Err`; quietly
//      returning `Ok(base)` or picking a different edge would fake an acceptance number.
//
// Only the predicate subset the T3 tests need is evaluated. Anything else is an explicit
// `Err` pointing at T4.5 rather than a silently wrong selection.
// ===========================================================================

// TEMP-SELECTOR: T4.5 replaces this with `selector::resolve_edges(&solid, selector)`.
// Picks the unique edge on the top face (z = max_z) at x = min_x that runs along Y.
// For a 100x80x50 box that is the 80 mm edge (0,0,50)-(0,80,50); for a 100x100x50 plate
// it is the 100 mm edge (0,0,50)-(0,100,50). Deterministic, and it matches the geometry the
// real selector will pick in T4.5, so the asserted volumes do not change when it is replaced.
pub(crate) fn temp_pick_top_min_x_edge(solid: &Solid) -> Result<u64, String> {
    let [bbox_min, bbox_max] = solid.bounding_box();
    let mut matches: Vec<u64> = Vec::new();
    for edge in solid.iter_edge() {
        let start = edge.start_point();
        let end = edge.end_point();
        let on_the_top_west_corner = |point: DVec3| {
            (point.z - bbox_max.z).abs() <= POSITION_TOL_MM && (point.x - bbox_min.x).abs() <= POSITION_TOL_MM
        };
        if on_the_top_west_corner(start) && on_the_top_west_corner(end) && (end.y - start.y).abs() > POSITION_TOL_MM {
            matches.push(edge.id());
        }
    }
    match matches.len() {
        1 => Ok(matches.remove(0)),
        0 => Err(format!(
            "TEMP-SELECTOR: no edge has both endpoints on the top face (z = {:.6}) at x = {:.6} and runs \
             along Y; the temporary picker refuses to guess",
            bbox_max.z, bbox_min.x
        )),
        n => Err(format!(
            "TEMP-SELECTOR: {n} edges have both endpoints on the top face at x = min_x and run along Y; \
             the temporary picker refuses to guess"
        )),
    }
}

// TEMP-SELECTOR: T4.5 replaces this with `selector::resolve_faces(&solid, selector)`.
// Picks the unique face whose area-weighted centroid sits on the top plane (z = max_z).
// For an axis-aligned 100x80x50 box that is the 100x80 top face (centroid (50,40,50)); the
// side faces have centroid z = 25 and the bottom face z = 0.
pub(crate) fn temp_pick_top_face(solid: &Solid) -> Result<u64, String> {
    let [_, bbox_max] = solid.bounding_box();
    let mut matches: Vec<u64> = Vec::new();
    for face in solid.iter_face() {
        if (face.center().z - bbox_max.z).abs() <= POSITION_TOL_MM {
            matches.push(face.id());
        }
    }
    match matches.len() {
        1 => Ok(matches.remove(0)),
        0 => Err(format!(
            "TEMP-SELECTOR: no face centroid sits on the top plane (z = {:.6}); the temporary picker \
             refuses to guess",
            bbox_max.z
        )),
        n => Err(format!(
            "TEMP-SELECTOR: {n} face centroids sit on the top plane; the temporary picker refuses to guess"
        )),
    }
}

// TEMP-SELECTOR: T4.5 replaces this with `selector::resolve_edges(&solid, selector)`.
fn temp_resolve_edges(solid: &Solid, selector: &SemanticSelectorContract) -> Result<Vec<u64>, String> {
    if selector.domain != TopologyDomain::Edges {
        return Err(format!(
            "apply_fillet/apply_chamfer: the selector domain is {:?}; an edge feature needs \
             TopologyDomain::Edges",
            selector.domain
        ));
    }
    let mut hits: Vec<u64> = Vec::new();
    for edge in solid.iter_edge() {
        if temp_eval_edge_predicate(edge, &selector.predicate)? {
            hits.push(edge.id());
        }
    }
    if hits.is_empty() {
        return Err("the selector matched no edges; refusing to return the unmoved solid (contract D15.5)".into());
    }
    let picked = temp_pick_top_min_x_edge(solid)?;
    if hits.len() == 1 && hits[0] == picked {
        return Ok(vec![picked]);
    }
    Err(format!(
        "TEMP-SELECTOR: the temporary picker only supports a selector that resolves to exactly the \
         top/min-x Y edge (id {picked}); this selector matched {} edge(s) {hits:?}; T4.5 replaces this \
         with the real selector instead of guessing",
        hits.len()
    ))
}

// TEMP-SELECTOR: T4.5 replaces this with `selector::resolve_faces(&solid, selector)`.
fn temp_resolve_faces(solid: &Solid, selector: &SemanticSelectorContract) -> Result<Vec<u64>, String> {
    if selector.domain != TopologyDomain::Faces {
        return Err(format!(
            "apply_shell: the selector domain is {:?}; shelling needs TopologyDomain::Faces",
            selector.domain
        ));
    }
    let mut hits: Vec<u64> = Vec::new();
    for face in solid.iter_face() {
        if temp_eval_face_predicate(face, &selector.predicate)? {
            hits.push(face.id());
        }
    }
    if hits.is_empty() {
        return Err(
            "apply_shell: the selector matched no faces; refusing a silent closed shell or an unmoved \
             solid (contract D15.5)"
                .into(),
        );
    }
    let picked = temp_pick_top_face(solid)?;
    if hits.len() == 1 && hits[0] == picked {
        return Ok(vec![picked]);
    }
    Err(format!(
        "TEMP-SELECTOR: the temporary picker only supports a selector that resolves to exactly the \
         top face (id {picked}); this selector matched {} face(s) {hits:?}; T4.5 replaces this with \
         the real selector instead of guessing",
        hits.len()
    ))
}

// TEMP-SELECTOR: partial predicate evaluation for edges; T4.5 deletes it.
fn temp_eval_edge_predicate(edge: &Edge, predicate: &SemanticPredicateContract) -> Result<bool, String> {
    match predicate {
        SemanticPredicateContract::And(children) => {
            for child in children {
                if !temp_eval_edge_predicate(edge, child)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        SemanticPredicateContract::Or(children) => {
            for child in children {
                if temp_eval_edge_predicate(edge, child)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        SemanticPredicateContract::Not(child) => Ok(!temp_eval_edge_predicate(edge, child)?),
        SemanticPredicateContract::WithinSphere { center, radius_mm } => {
            Ok(temp_point_to_edge_distance(edge, *center) <= radius_mm.abs())
        }
        SemanticPredicateContract::EdgeParallel { axis, angle_tol_deg } => {
            temp_edge_parallel(edge, *axis, *angle_tol_deg)
        }
        other => Err(format!(
            "TEMP-SELECTOR: the temporary edge filter does not evaluate {other:?}; T4.5 replaces it \
             with the real selector instead of guessing"
        )),
    }
}

// TEMP-SELECTOR: partial predicate evaluation for faces; T4.5 deletes it.
fn temp_eval_face_predicate(face: &Face, predicate: &SemanticPredicateContract) -> Result<bool, String> {
    match predicate {
        SemanticPredicateContract::And(children) => {
            for child in children {
                if !temp_eval_face_predicate(face, child)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        SemanticPredicateContract::Or(children) => {
            for child in children {
                if temp_eval_face_predicate(face, child)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        SemanticPredicateContract::Not(child) => Ok(!temp_eval_face_predicate(face, child)?),
        SemanticPredicateContract::WithinSphere { center, radius_mm } => {
            let representative = face.center();
            let distance = (representative - DVec3::new(center[0], center[1], center[2])).length();
            Ok(distance <= radius_mm.abs())
        }
        SemanticPredicateContract::NormalParallel {
            dir,
            angle_tol_deg,
            bidirectional,
        } => temp_face_normal_parallel(face, *dir, *angle_tol_deg, *bidirectional),
        other => Err(format!(
            "TEMP-SELECTOR: the temporary face filter does not evaluate {other:?}; T4.5 replaces it \
             with the real selector instead of guessing"
        )),
    }
}

// TEMP-SELECTOR: part of the partial predicate evaluation above; T4.5 deletes it.
fn temp_face_normal_parallel(
    face: &Face,
    dir: [f64; 3],
    angle_tol_deg: f64,
    bidirectional: bool,
) -> Result<bool, String> {
    let surface = face.surface().ok_or_else(|| {
        "TEMP-SELECTOR: NormalParallel on a non-analytic (B-spline/offset) face is not evaluated; \
         refusing to guess"
            .to_string()
    })?;
    if !matches!(surface.kind, SurfaceKind::Plane) {
        return Err(format!(
            "TEMP-SELECTOR: NormalParallel is only defined for plane faces (contract D7.4), got {:?}",
            surface.kind
        ));
    }
    let normal = face.project(face.center()).1;
    if normal.length() <= 1e-12 {
        return Err("TEMP-SELECTOR: the face reports a degenerate normal; refusing to guess".into());
    }
    let axis = DVec3::new(dir[0], dir[1], dir[2]);
    if axis.length() <= 1e-12 {
        return Err("TEMP-SELECTOR: NormalParallel needs a non-zero direction".into());
    }
    let mut cosine = normal.normalize().dot(axis.normalize());
    if bidirectional {
        cosine = cosine.abs();
    }
    Ok(cosine >= angle_tol_deg.abs().clamp(0.0, 180.0).to_radians().cos())
}

// TEMP-SELECTOR: part of the partial predicate evaluation above; T4.5 deletes it.
fn temp_edge_parallel(edge: &Edge, axis: [f64; 3], angle_tol_deg: f64) -> Result<bool, String> {
    let chord = edge.end_point() - edge.start_point();
    if chord.length() <= 1e-9 {
        return Err("TEMP-SELECTOR: EdgeParallel on a closed or arc edge is ambiguous; refusing to guess".into());
    }
    // A curved edge has no single direction; its chord would be a lie, so detect it and refuse
    // (contract D7.7: "cannot decide" must not come back as `false`).
    let tangent = edge.start_tangent();
    if tangent.length() > 0.5 {
        let straightness = tangent.normalize().dot(chord.normalize()).abs();
        if straightness < 1.0 - 1e-6 {
            return Err(format!(
                "TEMP-SELECTOR: EdgeParallel on a curved edge is ambiguous (|tangent . chord| = \
                 {straightness:.6}); refusing to guess"
            ));
        }
    }
    let axis = DVec3::new(axis[0], axis[1], axis[2]);
    if axis.length() <= 1e-12 {
        return Err("TEMP-SELECTOR: EdgeParallel needs a non-zero axis".into());
    }
    let cosine = chord.normalize().dot(axis.normalize()).abs();
    Ok(cosine >= angle_tol_deg.abs().clamp(0.0, 180.0).to_radians().cos())
}

// TEMP-SELECTOR: part of the partial predicate evaluation above; T4.5 deletes it.
fn temp_point_to_edge_distance(edge: &Edge, center: [f64; 3]) -> f64 {
    let target = DVec3::new(center[0], center[1], center[2]);
    let points = edge.approximation_segments(Tessellation::default());
    if points.len() < 2 {
        // `GCPnts_TangentialDeflection` can return an empty polyline on failure; fall back to the
        // curve endpoints rather than pretending the edge is infinitely far away.
        return target
            .distance(edge.start_point())
            .min(target.distance(edge.end_point()));
    }
    points
        .windows(2)
        .map(|segment| temp_point_segment_distance(target, segment[0], segment[1]))
        .fold(f64::INFINITY, f64::min)
}

// TEMP-SELECTOR: part of the partial predicate evaluation above; T4.5 deletes it.
fn temp_point_segment_distance(point: DVec3, start: DVec3, end: DVec3) -> f64 {
    let segment = end - start;
    let length_squared = segment.length_squared();
    if length_squared <= f64::EPSILON {
        return point.distance(start);
    }
    let t = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    point.distance(start + segment * t)
}

#[cfg(test)]
mod tests {
    //! Unit tests that need the raw `cadrum::Solid` (the integration tests cannot reach
    //! `iter_face()` until T2m's `face_metadata` / T4's `query_selector` land):
    //!
    //! * the sealed-body shell facts of contract D4.4 (`-2` → Ok, volume 64384; `-30` → Err),
    //! * the temporary picker's geometric choice (one edge, endpoints `(0,0,50)`-`(0,80,50)`,
    //!   length 80 mm) and the true-arc/chamfer face counts (6 → 7), which prove the operations
    //!   really run instead of returning the untouched base.

    use super::*;

    fn sealed_box() -> Solid {
        Solid::cube(DVec3::ZERO, DVec3::new(100.0, 80.0, 50.0))
    }

    #[test]
    fn sealed_box_shell_with_two_mm_is_a_closed_hollow_body() {
        // Contract D4.4: "a sealed box always errors" is wrong. OCCT's empty-`open_faces` branch
        // builds an outer shell plus a reversed inner shell; -2 on a 100x80x50 box is a valid
        // 2 mm-wall closed hollow body: 400000 - 96*76*46 = 64384 mm^3.
        let solid = sealed_box();
        let no_open_faces: Vec<&Face> = Vec::new();
        let hollow = shell_core(&solid, &no_open_faces, -2.0).expect(
            "contract D4.4: a sealed 100x80x50 box with a 2 mm wall is a valid closed hollow body, \
             not an error",
        );
        let expected = 64_384.0;
        let relative = (hollow.volume() - expected).abs() / expected;
        assert!(
            relative < 1e-9,
            "sealed hollow volume: actual {:.9}, expected {expected:.9} (relative {relative:.3e})",
            hollow.volume()
        );
        eprintln!(
            "T3 sealed shell -2: volume={:.9} (expected {expected:.9})",
            hollow.volume()
        );
    }

    #[test]
    fn sealed_box_shell_with_thirty_mm_collapses() {
        // Contract D4.4: the failure criterion is geometric collapse, not "sealed". A 30 mm wall is
        // thicker than half of the 50 mm plate, so the two offsets self-intersect.
        let solid = sealed_box();
        let no_open_faces: Vec<&Face> = Vec::new();
        let error = shell_core(&solid, &no_open_faces, -30.0)
            .expect_err("contract D4.4: a 30 mm wall self-intersects a 50 mm plate (30 > 50/2), so it must fail");
        assert!(
            matches!(error, cadrum::Error::Shell(_)),
            "expected cadrum::Error::Shell, got {error:?}"
        );
        eprintln!("T3 sealed shell -30: {error}");
    }

    #[test]
    fn temporary_picker_finds_the_80_mm_top_edge_and_true_features_add_a_face() {
        let solid = sealed_box();
        let picked = temp_pick_top_min_x_edge(&solid).expect("the temporary picker must find exactly one edge");
        let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| edge.id() == picked).collect();
        assert_eq!(edges.len(), 1, "the picked id must resolve to exactly one edge");
        let edge = edges[0];
        let (lower, upper) = if edge.start_point().y <= edge.end_point().y {
            (edge.start_point(), edge.end_point())
        } else {
            (edge.end_point(), edge.start_point())
        };
        assert!(
            (lower - DVec3::new(0.0, 0.0, 50.0)).length() <= 1e-6,
            "the picked edge must start at the (0,0,50) corner, got {lower:?}"
        );
        assert!(
            (upper - DVec3::new(0.0, 80.0, 50.0)).length() <= 1e-6,
            "the picked edge must end at the (0,80,50) corner, got {upper:?}"
        );
        let length = (upper - lower).length();
        assert!(
            (length - 80.0).abs() <= 1e-6,
            "the picked edge must be 80 mm long, got {length:.9}"
        );

        let faces_before = solid.iter_face().count();
        assert_eq!(faces_before, 6, "a sealed box has six faces");

        // A true rolling-ball fillet replaces the sharp edge with one cylindrical face.
        let filleted = solid
            .fillet_edges(6.0, edges.iter().copied())
            .expect("a 6 mm fillet on the 80 mm edge must succeed");
        let faces_after_fillet = filleted.iter_face().count();
        assert_eq!(
            faces_after_fillet,
            faces_before + 1,
            "a true-arc fillet adds exactly one cylindrical face (6 -> 7)"
        );
        let removed = 80.0 * (6.0_f64.powi(2) - std::f64::consts::PI * 6.0_f64.powi(2) / 4.0);
        let volume_relative = (filleted.volume() - (400_000.0 - removed)).abs() / 400_000.0;
        assert!(
            volume_relative < 1e-6,
            "filleted volume: actual {:.9}, expected {:.9} (relative {volume_relative:.3e})",
            filleted.volume(),
            400_000.0 - removed
        );

        // A symmetric chamfer replaces the sharp edge with one planar face.
        let chamfered = solid
            .chamfer_edges(4.0, edges.iter().copied())
            .expect("a 4 mm chamfer on the 80 mm edge must succeed");
        let faces_after_chamfer = chamfered.iter_face().count();
        assert_eq!(
            faces_after_chamfer,
            faces_before + 1,
            "a chamfer replaces the sharp edge with exactly one planar face (6 -> 7)"
        );

        eprintln!(
            "T3 temporary picker: edge id {picked} endpoints {lower:?} -> {upper:?} length {length:.9} mm; \
             faces {faces_before} -> fillet {faces_after_fillet} / chamfer {faces_after_chamfer}"
        );
    }
}
