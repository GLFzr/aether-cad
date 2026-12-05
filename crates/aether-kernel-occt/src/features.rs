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
//! * **An `Ok` from OCCT is still suspect** (handover §2.2 item 7, the same principle as contract
//!   D4.3's shell no-op check, applied to T3b / T5.5-review P3). A rolling-ball fillet or chamfer
//!   can self-intersect while OCCT still answers `Ok`: on a 100 x 80 x 6 plate with all twelve
//!   convex edges filleted by `r >= 3.5`, OCCT returned bodies of ~62,000-77,000 mm^3 (the plate
//!   is 48,000 mm^3), with a bounding box up to ~24 mm outside the plate and a broken single-shell
//!   watertight proxy. Both entry points therefore re-check every `Ok` with three measured
//!   invariants — see `ensure_feature_result_is_valid` — and refuse an invalid result with an
//!   `"invalid fillet result"` / `"invalid chamfer result"` error instead of forwarding it.
//! * **New handle per feature.** The base handle stays valid and unchanged; the result is stored
//!   under a fresh id (`insert_new`), matching the analytic kernel's "produce a new version" shape.

use std::time::Instant;

use aether_contracts::{EdgeConvexityTag, SelfHealingWarningContract, SemanticSelectorContract, TopologyDomain};
use cadrum::{DVec3, Edge, Face, Solid};

use crate::budget::check_deadline;
use crate::selector;
use crate::topology::FaceIndex;
use crate::OcctKernel;

/// Absolute tolerance, in mm, for the "an inward shell must not move the outer box" invariant.
const SHELL_BBOX_TOL_MM: f64 = 1e-5;

/// Relative volume change below which an `Ok` shell result counts as a silent no-op (contract D4.3).
const SHELL_NOOP_REL_TOL: f64 = 1e-6;

/// Smallest cavity extent, in mm, a shell must leave on **every** axis to be geometrically possible.
///
/// This only has to separate "there is a cavity" from "the offset collapsed"; it is not a quality
/// bar, so it is comfortably above `Precision::Confusion()` (1e-7 mm) yet far below any real wall.
const SHELL_MIN_CAVITY_MM: f64 = 1e-6;

/// Absolute tolerance, in mm, for "a fillet/chamfer keeps the input bounding box" (contract D12).
const FEATURE_BBOX_TOL_MM: f64 = 1e-5;

/// Relative volume tolerance for "a fillet/chamfer may only remove material" (T3b).
const FEATURE_VOLUME_REL_TOL: f64 = 1e-9;

/// Absolute volume slack, in mm^3, added to [`FEATURE_VOLUME_REL_TOL`] so rounding noise on a tiny
/// body cannot reject a legal feature. 1 mm^3 is ~2e-5 of the smallest fixture here and still three
/// orders of magnitude below the ~14,000+ mm^3 of material a self-intersecting fillet invents.
const FEATURE_VOLUME_ABS_TOL_MM3: f64 = 1e-6;

pub(crate) fn apply_fillet(
    kernel: &OcctKernel,
    base_handle: u64,
    selector: &SemanticSelectorContract,
    radius_mm: f64,
    deadline: Option<Instant>,
) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
    if !radius_mm.is_finite() || radius_mm <= 0.0 {
        return Err(format!("apply_fillet: radius must be finite and > 0, got {radius_mm}"));
    }
    // R03: do not start a feature whose request budget has already run out.
    check_deadline(deadline, "apply_fillet", "the input checks and selector resolution")?;
    let (input_volume, input_bbox, input_watertight, all_convex, filleted) = kernel.with_solid(
        base_handle,
        |solid| -> Result<(f64, [DVec3; 2], bool, bool, Solid), String> {
            let input_volume = solid.volume();
            let input_bbox = solid.bounding_box();
            let input_watertight = is_watertight(solid);
            // T4's semantic selector, evaluated on the very `Solid` the feature then modifies: the
            // returned `u64`s are `Edge::id()`s of this instance and must not leave the borrow
            // (contract D7.2/D1). An empty selection is already an `Err` (contract D15.5).
            let edge_ids = selector::resolve_edges(solid, selector)?;
            let all_convex = selection_is_all_convex(solid, &edge_ids);
            let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| edge_ids.contains(&edge.id())).collect();
            if edges.len() != edge_ids.len() {
                return Err(format!(
                    "apply_fillet: the selector resolved {} edge id(s) but only {} still exist on this \
                     solid; refusing to fillet a stale selection",
                    edge_ids.len(),
                    edges.len()
                ));
            }
            // R03: the rolling-ball call is the expensive stage; refuse it when the request
            // budget ran out while the selector was being resolved.
            check_deadline(deadline, "apply_fillet", "the rolling-ball fillet")?;
            let filleted = solid
                .fillet_edges(radius_mm, edges)
                .map_err(|error| error.to_string())?;
            Ok((input_volume, input_bbox, input_watertight, all_convex, filleted))
        },
    )??;
    // Handover §2.2 item 7: an `Ok` from OCCT is still suspect. A self-intersecting rolling ball is
    // reported as `Ok` with an invalid body; refuse it instead of forwarding it (T3b / P3).
    // The volume bound only applies to a provably convex selection — a concave fillet adds material.
    ensure_feature_result_is_valid(
        "fillet",
        input_volume,
        input_bbox,
        input_watertight,
        all_convex,
        &filleted,
    )?;
    // Contract D15.1: OCCT never self-heals, so a success carries no warning; a failure above has
    // already been passed through as the raw `Fillet failed: …` text.
    Ok((kernel.insert_new(filleted), None))
}

pub(crate) fn apply_chamfer(
    kernel: &OcctKernel,
    base_handle: u64,
    selector: &SemanticSelectorContract,
    distance_mm: f64,
    deadline: Option<Instant>,
) -> Result<u64, String> {
    if !distance_mm.is_finite() || distance_mm <= 0.0 {
        return Err(format!(
            "apply_chamfer: distance must be finite and > 0, got {distance_mm}"
        ));
    }
    // R03: do not start a feature whose request budget has already run out.
    check_deadline(deadline, "apply_chamfer", "the input checks and selector resolution")?;
    let (input_volume, input_bbox, input_watertight, all_convex, chamfered) = kernel.with_solid(
        base_handle,
        |solid| -> Result<(f64, [DVec3; 2], bool, bool, Solid), String> {
            let input_volume = solid.volume();
            let input_bbox = solid.bounding_box();
            let input_watertight = is_watertight(solid);
            // Same contract as `apply_fillet`: resolve on the instance being modified, inside the borrow.
            let edge_ids = selector::resolve_edges(solid, selector)?;
            let all_convex = selection_is_all_convex(solid, &edge_ids);
            let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| edge_ids.contains(&edge.id())).collect();
            if edges.len() != edge_ids.len() {
                return Err(format!(
                    "apply_chamfer: the selector resolved {} edge id(s) but only {} still exist on this \
                     solid; refusing to chamfer a stale selection",
                    edge_ids.len(),
                    edges.len()
                ));
            }
            // R03: the edge-blend call is the expensive stage; refuse it when the request budget
            // ran out while the selector was being resolved.
            check_deadline(deadline, "apply_chamfer", "the chamfer")?;
            let chamfered = solid
                .chamfer_edges(distance_mm, edges)
                .map_err(|error| error.to_string())?;
            Ok((input_volume, input_bbox, input_watertight, all_convex, chamfered))
        },
    )??;
    // Same "an Ok from OCCT is still suspect" invariant as the fillet (handover §2.2 item 7).
    ensure_feature_result_is_valid(
        "chamfer",
        input_volume,
        input_bbox,
        input_watertight,
        all_convex,
        &chamfered,
    )?;
    Ok(kernel.insert_new(chamfered))
}

/// The single-closed-shell watertight proxy of contract D6.1, on a borrowed solid.
///
/// Same expression as [`crate::metrics::solid_metrics`]: `sew(iter_face(), 1e-6)`. It is a proxy,
/// not a full watertightness definition; see contract D6.1 for its documented multi-shell false
/// negative.
fn is_watertight(solid: &Solid) -> bool {
    Solid::sew(solid.iter_face(), 1e-6).is_ok()
}

/// True only when **every** selected edge is provably convex.
///
/// The "a fillet may only remove material" invariant is a *convex-edge* fact: a concave fillet
/// fills the inside of a corner and therefore **adds** material (an L-shaped body's inner edge
/// grows). The DSL can select concave edges (`target = edges(concave)`), so the invariant must not
/// be applied blindly — that would silently turn a correct concave fillet into an `Err` (found by
/// the T3b review, 2026-12-05).
///
/// Anything not provably convex (concave, smooth/tangent, a seam edge the probe refuses, or the
/// probe disagreeing) returns `false`, which disables the volume invariant but keeps the
/// bbox/watertight invariants — those still hold for every fillet.
fn selection_is_all_convex(solid: &Solid, edge_ids: &[u64]) -> bool {
    !edge_ids.is_empty()
        && edge_ids.iter().all(|&id| {
            matches!(
                selector::probe_edge_convexity(solid, id),
                Ok(probe) if probe.measured == Some(EdgeConvexityTag::Convex)
            )
        })
}

/// Rejects an `Ok` fillet/chamfer whose own measured properties prove the geometry is invalid.
///
/// Handover §2.2 item 7 says every `Ok` from OCCT must be re-checked with an independent measured
/// invariant; contract D4.3 does exactly that for the silent no-op shell, and T3b applies the same
/// discipline to the two edge features. The measured defect (T5.5-review P3) is a rolling ball that
/// does not fit the available material: on a 100 x 80 x 6 plate with all twelve convex edges
/// filleted by `r >= 3.5`, OCCT answered `Ok` with a body of ~62,000-77,000 mm^3 (the plate is
/// 48,000 mm^3) whose bounding box sticks up to ~24 mm outside the plate and whose single-shell
/// watertight proxy is `false`.
///
/// The three invariants are:
///
/// 1. **No added material.** A fillet/chamfer of a convex edge only removes material, so
///    `result.volume() <= input_volume * (1 + 1e-9) + 1e-6`. (A fillet on a *concave* edge adds
///    material; that is outside this invariant's stated assumption, and outside every Phase 15A
///    product path, whose default selector is `edges(convex)`.)
/// 2. **No grown bounding box.** The result must stay inside the input box inflated by 1e-5 mm.
///    `Solid::bounding_box()` is a tolerance-inflated loose box (contract D12), so equality is
///    never safe and the tolerance is compared per side.
/// 3. **No watertight regression.** When the input is one closed shell, the result must still be
///    one: the same self-intersection breaks that shell. Inputs that already report `false` (the
///    documented multi-shell false negative, contract D6.1) are not compared, so the proxy's known
///    limitation cannot reject a legal feature.
///
/// `feature` is `"fillet"` or `"chamfer"` and appears verbatim in the error text.
fn ensure_feature_result_is_valid(
    feature: &str,
    input_volume: f64,
    input_bbox: [DVec3; 2],
    input_watertight: bool,
    volume_may_not_grow: bool,
    result: &Solid,
) -> Result<(), String> {
    let result_volume = result.volume();
    // Only a provably convex selection may not grow: a concave fillet/chamfer fills the inside of a
    // corner and legitimately adds material (see `selection_is_all_convex`).
    let volume_limit = input_volume * (1.0 + FEATURE_VOLUME_REL_TOL) + FEATURE_VOLUME_ABS_TOL_MM3;
    if volume_may_not_grow && (!result_volume.is_finite() || result_volume > volume_limit) {
        return Err(format!(
            "invalid {feature} result: measured volume {result_volume:.6} mm^3 against the input \
             volume {input_volume:.6} mm^3 (a {feature} of convex edges may only remove material); \
             OCCT returned Ok for a self-intersecting {feature}; refusing to accept it"
        ));
    }
    let result_bbox = result.bounding_box();
    for axis in 0..3 {
        let grew_low = result_bbox[0][axis] < input_bbox[0][axis] - FEATURE_BBOX_TOL_MM;
        let grew_high = result_bbox[1][axis] > input_bbox[1][axis] + FEATURE_BBOX_TOL_MM;
        if grew_low || grew_high {
            return Err(format!(
                "invalid {feature} result: the bounding box grew on axis {axis} \
                 ([{:.7}, {:.7}] mm -> [{:.7}, {:.7}] mm); OCCT returned Ok for a self-intersecting \
                 {feature}; refusing to accept it",
                input_bbox[0][axis], input_bbox[1][axis], result_bbox[0][axis], result_bbox[1][axis]
            ));
        }
    }
    if input_watertight && !is_watertight(result) {
        return Err(format!(
            "invalid {feature} result: the input is a single closed shell but the result is not, so \
             the {feature} broke the body; OCCT returned Ok for a self-intersecting {feature}; \
             refusing to accept it"
        ));
    }
    Ok(())
}

pub(crate) fn apply_shell(
    kernel: &OcctKernel,
    base_handle: u64,
    open_faces: &SemanticSelectorContract,
    thickness_mm: f64,
    deadline: Option<Instant>,
) -> Result<u64, String> {
    if !thickness_mm.is_finite() || thickness_mm == 0.0 {
        return Err(format!(
            "apply_shell: thickness must be finite and non-zero, got {thickness_mm}"
        ));
    }
    // R03: do not start a feature whose request budget has already run out.
    check_deadline(deadline, "apply_shell", "the input checks and face selection")?;
    // Contract D4.1: the project only ever wants an inward shell, and OCCT grows the body outward
    // for a positive thickness, so the sign is forced instead of trusting the caller.
    let signed_thickness = -thickness_mm.abs();

    let open_face_ids = resolve_face_ids(kernel, base_handle, open_faces)?;

    let (input_volume, input_bbox, open_axis, shelled) = kernel.with_solid(
        base_handle,
        |solid| -> Result<(f64, [DVec3; 2], [bool; 3], Solid), String> {
            let input_volume = solid.volume();
            let input_bbox = solid.bounding_box();
            let open = faces_by_dense_id(solid, &open_face_ids)?;
            // Which axes are *open* (a removed face lies on that axis). An open axis only needs one
            // wall of thickness |t|, a closed axis needs two.
            let mut open_axis = [false; 3];
            for face in &open {
                let (_, normal) = face.project(face.center());
                if !normal.is_finite() || normal.length() <= 1e-12 {
                    continue;
                }
                let n = normal.normalize();
                let axis = if n.x.abs() >= n.y.abs() && n.x.abs() >= n.z.abs() {
                    0
                } else if n.y.abs() >= n.z.abs() {
                    1
                } else {
                    2
                };
                open_axis[axis] = true;
            }
            // R03: the offset call is the expensive stage.
            check_deadline(deadline, "apply_shell", "the inward shell")?;
            let shelled = shell_core(solid, &open, signed_thickness).map_err(|error| error.to_string())?;
            Ok((input_volume, input_bbox, open_axis, shelled))
        },
    )??;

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

    // Invariant 3 (defect A, found by the T5.5 review): an *inward* shell of |t| must still leave a
    // cavity. OCCT does not enforce this: for a body that reached it through the one-way STEP bridge
    // it answers `Ok` with a **changed but nonsensical** volume (the T5.5 probe measured `Ok`
    // 349629.63 mm^3 for a 40 mm offset on a 100x80x50 box, i.e. a body whose walls would have to be
    // thicker than the part), which the no-op check above cannot see because the volume *did* move.
    //
    // The per-axis requirement depends on whether the axis is **open**:
    //   * a closed axis is offset from both sides  -> needs `2|t| < extent`;
    //   * an open axis has one face removed        -> needs `|t| < extent`.
    // Getting this wrong in the strict direction silently rejects legitimate open-top shells: an
    // open-top 100x80x50 box legitimately takes `t = 30/35/39` (cavity 40x20x20 … 60x60x38), and
    // only `t >= 40` really collapses (80 - 80 = 0 on the closed y axis). `Solid::bounding_box()` is
    // a **tolerance-inflated loose box** (contract D12), so the extents are shrunk by that tolerance
    // before the comparison — otherwise the 1e-7 inflation would let `t = 40` through on an 80 mm
    // axis and defect A would come back.
    //
    // Checked *after* the no-op guard so an untouched-input answer keeps its own diagnosis
    // ("changed nothing"); a direct OCCT box hits that branch first (contract D4.4), while a
    // bridged body — which does return a moved volume — lands here.
    let requested = signed_thickness.abs();
    for axis in 0..3 {
        let extent = (input_bbox[1][axis] - input_bbox[0][axis]) - 2.0 * SHELL_BBOX_TOL_MM;
        let margin = if open_axis[axis] { requested } else { 2.0 * requested };
        if extent.is_finite() && margin > extent - SHELL_MIN_CAVITY_MM {
            return Err(format!(
                "apply_shell: impossible thickness: a {requested:.6} mm inward shell cannot leave a \
                 cavity in this body (axis {axis} spans {extent:.6} mm, {} side(s) offset, so the \
                 walls would need {margin:.6} mm of it); OCCT returned Ok for a collapsed offset, \
                 refusing to accept it",
                if open_axis[axis] { 1 } else { 2 }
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

/// Resolves a `Faces`-domain selector to the dense, 1-based face ids of `handle` (contract D7.3).
///
/// **T4.5 addition, not delivered by T4.** T4 shipped the edge half of the resolver
/// (`selector::resolve_edges`) only, so `apply_shell` needs this face counterpart. It reuses
/// `selector::query_selector` — the exact function behind the public
/// `GeometryKernelTrait::query_selector` and therefore already the D7.3 dense-id view — and adds
/// only what that view does not promise: contract D15.5's "an empty selection is an `Err`", never
/// `Ok(vec![])`.
///
/// The returned values are dense indices, not `TopoShape` addresses, so they remain valid across
/// the second `with_solid` borrow that maps them to `&Face`; nothing mutates the handle between the
/// two calls.
fn resolve_face_ids(
    kernel: &OcctKernel,
    handle: u64,
    open_faces: &SemanticSelectorContract,
) -> Result<Vec<u32>, String> {
    if open_faces.domain != TopologyDomain::Faces {
        return Err(format!(
            "apply_shell: the selector domain is {:?}; shelling needs TopologyDomain::Faces",
            open_faces.domain
        ));
    }
    let dense_ids = selector::query_selector(kernel, handle, open_faces)?;
    if dense_ids.is_empty() {
        return Err(
            "apply_shell: the selector selected no faces on this solid, so there is no face to open \
             (contract D15.5)"
                .into(),
        );
    }
    Ok(dense_ids)
}

/// Maps dense face ids (contract D7.3) back to the `&Face` borrows of `solid` that they name.
///
/// `FaceIndex` numbers `iter_face()` in order, so dense id `i + 1` is the `i`-th face; both sides
/// are cross-checked against the index instead of trusting that ordering silently.
fn faces_by_dense_id<'a>(solid: &'a Solid, dense_ids: &[u32]) -> Result<Vec<&'a Face>, String> {
    let index = FaceIndex::from_solid(solid)?;
    let faces: Vec<&Face> = solid.iter_face().collect();
    let mut open: Vec<&Face> = Vec::with_capacity(dense_ids.len());
    for dense in dense_ids {
        let position = (*dense).checked_sub(1).map(|position| position as usize);
        let face = position.and_then(|position| faces.get(position)).ok_or_else(|| {
            format!(
                "apply_shell: dense face id {dense} is out of range for a solid with {} face(s)",
                faces.len()
            )
        })?;
        let indexed = index.u32_to_id(*dense);
        if indexed != Some(face.id()) {
            return Err(format!(
                "apply_shell: dense face id {dense} names {indexed:?} in the face index but {:#x} when \
                 enumerating the solid; the index and the body disagree",
                face.id()
            ));
        }
        open.push(face);
    }
    Ok(open)
}

#[cfg(test)]
mod tests {
    //! Unit tests that need the raw `cadrum::Solid` (the integration tests cannot reach
    //! `iter_face()` before T2m's `face_metadata` lands):
    //!
    //! * the sealed-body shell facts of contract D4.4 (`-2` → Ok, volume 64384; `-30` → Err),
    //! * the selector's geometric choice (one edge, endpoints `(0,0,50)`-`(0,80,50)`, length
    //!   80 mm) and the true-arc/chamfer face counts (6 → 7), which prove the operations really
    //!   run instead of returning the untouched base.

    use super::*;
    use aether_contracts::SemanticPredicateContract;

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
    fn semantic_selector_finds_the_80_mm_top_edge_and_true_features_add_a_face() {
        // T4.5 replaced the temporary picker with the real selector here too: this is the same
        // selector the integration tests hand to `apply_fillet`, so the unit test pins the
        // "exactly one edge" property of the production path, not of a geometric guess.
        let solid = sealed_box();
        let edge_selector = SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::And(vec![
                SemanticPredicateContract::EdgeParallel {
                    axis: [0.0, 1.0, 0.0],
                    angle_tol_deg: 0.5,
                },
                SemanticPredicateContract::WithinSphere {
                    center: [0.0, 40.0, 50.0],
                    radius_mm: 10.0,
                },
            ]),
        };
        let edge_ids = crate::selector::resolve_edges(&solid, &edge_selector)
            .expect("the real selector must resolve the one 80 mm top edge");
        assert_eq!(
            edge_ids.len(),
            1,
            "the selector must select exactly one edge, got {edge_ids:?}"
        );
        let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| edge_ids.contains(&edge.id())).collect();
        assert_eq!(
            edges.len(),
            1,
            "the resolved id must name exactly one edge of this solid"
        );
        let edge = edges[0];
        let (lower, upper) = if edge.start_point().y <= edge.end_point().y {
            (edge.start_point(), edge.end_point())
        } else {
            (edge.end_point(), edge.start_point())
        };
        assert!(
            (lower - DVec3::new(0.0, 0.0, 50.0)).length() <= 1e-6,
            "the selected edge must start at the (0,0,50) corner, got {lower:?}"
        );
        assert!(
            (upper - DVec3::new(0.0, 80.0, 50.0)).length() <= 1e-6,
            "the selected edge must end at the (0,80,50) corner, got {upper:?}"
        );
        let length = (upper - lower).length();
        assert!(
            (length - 80.0).abs() <= 1e-6,
            "the selected edge must be 80 mm long, got {length:.9}"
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
            "T4.5 unit selector: edge ids {edge_ids:?} endpoints {lower:?} -> {upper:?} length \
             {length:.9} mm; faces {faces_before} -> fillet {faces_after_fillet} / chamfer \
             {faces_after_chamfer}"
        );
    }
}
