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
//! * **WP-K4 (B5c) — per-edge fillet feasibility precheck.** The analytic back end estimates the
//!   largest safe rolling-ball radius from the adjacent face spans and refuses an impossible
//!   request (`aether-kernel/src/healing.rs`); the OCCT back end used to hand any radius straight
//!   to `BRepFilletAPI_MakeFillet`. That estimate is ported here (`estimate_max_safe_fillet_radius`)
//!   and applied **per edge**: an edge whose estimate is below the request is dropped from the
//!   call, a fully infeasible request is refused *before* OCCT runs (naming every offending dense
//!   edge id, its estimate and a suggested radius), and a partially feasible request fillets the
//!   legal edges and reports the skipped ones as a degradation — never as a silently shrunken
//!   radius or a silently shrunken selection.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use aether_contracts::{EdgeConvexityTag, SelfHealingWarningContract, SemanticSelectorContract, TopologyDomain};
use cadrum::{DVec3, Edge, Face, Solid, Tessellation};

use crate::budget::check_deadline;
use crate::selector;
use crate::topology::{EdgeIndex, FaceIndex};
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

/// Relative slack of the B5c per-edge feasibility comparison (WP-K4).
///
/// `fillet_r49_succeeds_and_r60_errors` pins r = 49 mm on a 50 mm face span; the analytic estimate
/// is `50 * 0.98 = 49`, and binary rounding must not turn an exactly-fitting request into a skip.
const FILLET_FEASIBILITY_REL_TOL: f64 = 1e-9;

/// The analytic estimator's safety factor: a rolling ball is called safe at 98% of the narrowest
/// adjacent face span.
const FILLET_SAFE_FRACTION: f64 = 0.98;

/// Floor of the estimator's per-edge estimate, in mm (the analytic back end clamps there too).
const MIN_SAFE_FILLET_RADIUS_MM: f64 = 0.1;

/// A face bounding-box extent at or below this many millimetres counts as degenerate (the face is
/// flat on that axis); the estimator then uses the next extent, exactly like the analytic back
/// end's face-bbox sweep.
const MIN_MEANINGFUL_FACE_EXTENT_MM: f64 = 1e-4;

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
    let run = kernel.with_solid(base_handle, |solid| -> Result<FilletRun, String> {
        let input_volume = solid.volume();
        let input_bbox = solid.bounding_box();
        let input_watertight = is_watertight(solid);
        // T4's semantic selector, evaluated on the very `Solid` the feature then modifies: the
        // returned `u64`s are `Edge::id()`s of this instance and must not leave the borrow
        // (contract D7.2/D1). An empty selection is already an `Err` (contract D15.5).
        let edge_ids = selector::resolve_edges(solid, selector)?;
        let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| edge_ids.contains(&edge.id())).collect();
        if edges.len() != edge_ids.len() {
            return Err(format!(
                "apply_fillet: the selector resolved {} edge id(s) but only {} still exist on this \
                     solid; refusing to fillet a stale selection",
                edge_ids.len(),
                edges.len()
            ));
        }
        // WP-K4 (B5c): per-edge feasibility precheck before the expensive rolling-ball call.
        // Edges that cannot take the requested radius are dropped from the call instead of
        // failing the whole request; a request no selected edge can take is refused with the
        // full per-edge diagnosis. See `plan_fillet_selection`.
        check_deadline(deadline, "apply_fillet", "the per-edge feasibility precheck")?;
        let plan = plan_fillet_selection(solid, &edge_ids, radius_mm)?;
        check_deadline(deadline, "apply_fillet", "the per-edge feasibility precheck")?;
        if plan.feasible_edge_ids.is_empty() {
            return Err(plan.report.failure_message());
        }
        let feasible: HashSet<u64> = plan.feasible_edge_ids.iter().copied().collect();
        let feasible_edges: Vec<&Edge> = edges
            .iter()
            .copied()
            .filter(|edge| feasible.contains(&edge.id()))
            .collect();
        if feasible_edges.len() != feasible.len() {
            return Err(format!(
                "apply_fillet: {} edge(s) passed the feasibility precheck but only {} still exist on \
                     this solid; refusing to fillet a stale selection",
                feasible.len(),
                feasible_edges.len()
            ));
        }
        // The volume invariant only applies to the edges that are really filleted: a skipped
        // concave edge must not change how the applied (convex) selection is judged.
        let all_convex = selection_is_all_convex(solid, &plan.feasible_edge_ids);
        // R03: the rolling-ball call is the expensive stage; refuse it when the request
        // budget ran out while the selector/precheck was running.
        check_deadline(deadline, "apply_fillet", "the rolling-ball fillet")?;
        let filleted = solid
            .fillet_edges(radius_mm, feasible_edges)
            .map_err(|error| error.to_string())?;
        Ok(FilletRun {
            input_volume,
            input_bbox,
            input_watertight,
            all_convex,
            filleted,
            plan,
        })
    })??;
    // Handover §2.2 item 7: an `Ok` from OCCT is still suspect. A self-intersecting rolling ball is
    // reported as `Ok` with an invalid body; refuse it instead of forwarding it (T3b / P3).
    // The volume bound only applies to a provably convex applied selection — a concave fillet adds
    // material.
    ensure_feature_result_is_valid(
        "fillet",
        run.input_volume,
        run.input_bbox,
        run.input_watertight,
        run.all_convex,
        &run.filleted,
    )?;
    // Contract D15.1: OCCT never self-heals, so a clean success carries no warning. A partially
    // feasible request is not clean: the edges the precheck dropped are reported through the only
    // non-`Err` result channel the frozen `GeometryKernelTrait::apply_fillet` signature exposes,
    // with the word `degraded` in `reason` and the skipped dense edge ids in `offending_edge_ids`.
    let warning = run.plan.partial_warning();
    Ok((kernel.insert_new(run.filleted), warning))
}

// ============================================================================
// WP-K4 (B5c): per-edge fillet feasibility precheck
// ============================================================================

/// One selected edge's estimated rolling-ball limit (WP-K4 / B5c).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilletEdgeFeasibility {
    /// Dense, 1-based edge id in the input solid's `iter_edge()` order (contract D7.3).
    pub edge_id: u32,
    /// The largest rolling-ball radius this edge is estimated to accept, in mm.
    pub max_safe_radius_mm: f64,
}

impl FilletEdgeFeasibility {
    /// True when `requested_radius_mm` fits this edge's estimate (with binary-rounding slack).
    fn accepts(&self, requested_radius_mm: f64) -> bool {
        requested_radius_mm <= self.max_safe_radius_mm * (1.0 + FILLET_FEASIBILITY_REL_TOL)
    }
}

/// The structured per-edge diagnosis of a fillet request (WP-K4 / B5c).
///
/// Produced by [`OcctKernel::preview_fillet_feasibility`] and carried by the refusal message of an
/// impossible request and by the degradation warning of a partially feasible one.
#[derive(Debug, Clone, PartialEq)]
pub struct FilletFeasibilityReport {
    /// The radius the caller asked for, in mm.
    pub requested_radius_mm: f64,
    /// Every selected edge with its own estimate, in selector order.
    pub edges: Vec<FilletEdgeFeasibility>,
    /// The edges whose estimate is below the request (a subset of `edges`), in selector order.
    pub skipped_edges: Vec<FilletEdgeFeasibility>,
    /// The largest radius every selected edge accepts: the minimum over `edges`, in mm.
    pub max_safe_radius_mm: f64,
    /// A request that fits every selected edge (`<= max_safe_radius_mm`), floored to 0.01 mm.
    pub suggested_radius_mm: f64,
}

impl FilletFeasibilityReport {
    /// The radius suggestion as a DSL patch, e.g. `fillet(radius = 5.88mm)`.
    pub fn suggestion_code(&self) -> String {
        format!("fillet(radius = {:.2}mm)", self.suggested_radius_mm)
    }

    /// One `edge N: max safe X mm` phrase per selected edge, in selector order.
    fn edge_diagnostics(&self) -> String {
        self.edges
            .iter()
            .map(|edge| format!("edge {}: max safe {:.3} mm", edge.edge_id, edge.max_safe_radius_mm))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The text of the all-infeasible refusal: why, every edge's estimate, and the suggestion.
    fn failure_message(&self) -> String {
        format!(
            "apply_fillet: Fillet feasibility precheck refused the whole selection: the requested radius \
             {:.3} mm exceeds the estimated max safe radius of every selected edge ({} edge(s)); per-edge \
             limits: {}; the largest radius every selected edge accepts is {:.3} mm; Suggestion: {} (or \
             split the feature into several calls with narrower selectors). No geometry was changed.",
            self.requested_radius_mm,
            self.edges.len(),
            self.edge_diagnostics(),
            self.max_safe_radius_mm,
            self.suggestion_code(),
        )
    }

    /// The D17-style degradation reason of a partially feasible request: measured vs requested for
    /// the skipped edges, never a claim that the request ran as asked.
    fn degradation_reason(&self) -> String {
        format!(
            "degraded: the requested fillet radius {:.3} mm is above the estimated max safe radius of {} \
             of {} selected edge(s); only the {} feasible edge(s) were filleted at the requested radius \
             and the rest were skipped (skipped edge ids: [{}]; per-edge limits: {}; the largest radius \
             every selected edge accepts is {:.3} mm). Suggestion: {} or fillet the skipped edges \
             separately with a narrower selector.",
            self.requested_radius_mm,
            self.skipped_edges.len(),
            self.edges.len(),
            self.edges.len() - self.skipped_edges.len(),
            self.skipped_edges
                .iter()
                .map(|edge| edge.edge_id.to_string())
                .collect::<Vec<_>>()
                .join(", "),
            self.edge_diagnostics(),
            self.max_safe_radius_mm,
            self.suggestion_code(),
        )
    }
}

impl OcctKernel {
    /// Runs the WP-K4 (B5c) per-edge fillet feasibility precheck **without changing geometry**.
    ///
    /// Same estimate as the precheck inside `GeometryKernelTrait::apply_fillet`: for every
    /// selected edge, the narrowest adjacent face span times 0.98. The returned report lists every
    /// edge's estimate, which edges the request would skip, the radius every edge accepts and a
    /// floored suggestion. Use it to plan a fillet before asking for one.
    pub fn preview_fillet_feasibility(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
    ) -> Result<FilletFeasibilityReport, String> {
        if !radius_mm.is_finite() || radius_mm <= 0.0 {
            return Err(format!(
                "preview_fillet_feasibility: radius must be finite and > 0, got {radius_mm}"
            ));
        }
        self.with_solid(base_handle, |solid| -> Result<FilletFeasibilityReport, String> {
            let edge_ids = selector::resolve_edges(solid, selector)?;
            Ok(plan_fillet_selection(solid, &edge_ids, radius_mm)?.report)
        })?
    }
}

/// One fillet request that survived the precheck, still inside the `with_solid` borrow.
struct FilletRun {
    input_volume: f64,
    input_bbox: [DVec3; 2],
    input_watertight: bool,
    /// True only when every edge that is actually filleted is provably convex.
    all_convex: bool,
    filleted: Solid,
    /// The precheck outcome; carries the skipped edges and their diagnosis.
    plan: FilletSelectionPlan,
}

/// What the precheck lets the rolling-ball call touch, plus the structured diagnosis.
struct FilletSelectionPlan {
    /// Raw `cadrum` edge ids the rolling ball may be applied to, in selector order.
    feasible_edge_ids: Vec<u64>,
    /// What the request may not touch and why.
    report: FilletFeasibilityReport,
}

impl FilletSelectionPlan {
    /// The degradation record of a partially feasible request, or `None` when nothing was skipped.
    fn partial_warning(&self) -> Option<SelfHealingWarningContract> {
        if self.report.skipped_edges.is_empty() {
            return None;
        }
        Some(SelfHealingWarningContract {
            feature_name: "fillet".to_string(),
            requested_value_mm: self.report.requested_radius_mm,
            // Nothing was shrunk: every applied edge really got the requested radius. The
            // degradation is the reduced selection, and `reason` states it as such.
            fallback_value_mm: self.report.requested_radius_mm,
            reason: self.report.degradation_reason(),
            offending_edge_ids: self.report.skipped_edges.iter().map(|edge| edge.edge_id).collect(),
            suggested_code_patch: self.report.suggestion_code(),
        })
    }
}

/// Decides which selected edges the requested radius may touch (WP-K4 / B5c).
fn plan_fillet_selection(
    solid: &Solid,
    edge_ids: &[u64],
    requested_radius_mm: f64,
) -> Result<FilletSelectionPlan, String> {
    let index = EdgeIndex::from_solid(solid)
        .map_err(|error| format!("fillet feasibility precheck: cannot build the dense edge index: {error}"))?;
    let estimates = estimate_max_safe_fillet_radius(solid, edge_ids);
    let mut edges = Vec::with_capacity(edge_ids.len());
    let mut feasible_edge_ids = Vec::with_capacity(edge_ids.len());
    let mut skipped_edges = Vec::new();
    for (raw_id, max_safe_radius_mm) in edge_ids.iter().copied().zip(estimates) {
        let edge_id = index.id_to_u32(raw_id).ok_or_else(|| {
            format!(
                "fillet feasibility precheck: edge {raw_id:#x} is selected but missing from the solid's \
                 dense edge index; refusing to guess which edge was measured"
            )
        })?;
        let feasibility = FilletEdgeFeasibility {
            edge_id,
            max_safe_radius_mm,
        };
        if feasibility.accepts(requested_radius_mm) {
            feasible_edge_ids.push(raw_id);
        } else {
            skipped_edges.push(feasibility);
        }
        edges.push(feasibility);
    }
    if edges.is_empty() {
        return Err("fillet feasibility precheck: the selection is empty, so no edge can be filleted".to_string());
    }
    let max_safe_radius_mm = edges
        .iter()
        .map(|edge| edge.max_safe_radius_mm)
        .fold(f64::INFINITY, f64::min);
    Ok(FilletSelectionPlan {
        feasible_edge_ids,
        report: FilletFeasibilityReport {
            requested_radius_mm,
            edges,
            skipped_edges,
            max_safe_radius_mm,
            suggested_radius_mm: floor_to_hundredth(max_safe_radius_mm),
        },
    })
}

/// `value` floored to 0.01 mm, so a suggestion can never round *up* past the safe radius.
fn floor_to_hundredth(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    (value * 100.0).floor() / 100.0
}

/// The analytic back end's `estimate_max_safe_fillet_radius` ported to OCCT (WP-K4 / B5c).
///
/// Source of truth: `aether-kernel/src/healing.rs::estimate_max_safe_fillet_radius`. For every
/// selected edge it takes the minimum over the adjacent faces of that face's smallest positive
/// bounding-box extent, scales it by 0.98 and clamps to 0.1 mm. The analytic back end reads the
/// stored `BRepFace` box; an OCCT face exposes no box, so the box is measured from the face's own
/// edge polylines (`approximation_segments`) — exact for a planar polygon's vertices, and following
/// a curved face's true extent to the chord tolerance.
fn estimate_max_safe_fillet_radius(solid: &Solid, edge_ids: &[u64]) -> Vec<f64> {
    let targets: HashSet<u64> = edge_ids.iter().copied().collect();
    // Only faces that own a selected edge matter; find them without touching geometry first.
    let mut adjacent_faces: Vec<(&Face, Vec<u64>)> = Vec::new();
    for face in solid.iter_face() {
        let mut hits: Vec<u64> = Vec::new();
        for edge in face.iter_edge() {
            let id = edge.id();
            if targets.contains(&id) && !hits.contains(&id) {
                hits.push(id);
            }
        }
        if !hits.is_empty() {
            adjacent_faces.push((face, hits));
        }
    }
    // One polyline box per edge, reused by every face that shares it.
    let mut edge_boxes: HashMap<u64, (DVec3, DVec3)> = HashMap::new();
    let mut spans: HashMap<u64, Vec<f64>> = HashMap::new();
    for (face, hits) in &adjacent_faces {
        let span = face_min_span_mm(face, &mut edge_boxes);
        for id in hits {
            spans.entry(*id).or_default().push(span);
        }
    }
    edge_ids
        .iter()
        .map(|id| {
            let Some(adjacent) = spans.get(id) else {
                // The analytic estimator's degenerate fallback: no face found, assume 1 mm.
                return 1.0;
            };
            let min_span = adjacent.iter().copied().fold(f64::INFINITY, f64::min);
            if min_span.is_finite() {
                (min_span * FILLET_SAFE_FRACTION).max(MIN_SAFE_FILLET_RADIUS_MM)
            } else {
                1.0
            }
        })
        .collect()
}

/// The smallest positive bounding-box extent of `face`, in mm (the estimator's face span).
fn face_min_span_mm(face: &Face, edge_boxes: &mut HashMap<u64, (DVec3, DVec3)>) -> f64 {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for edge in face.iter_edge() {
        let (edge_lo, edge_hi) = *edge_boxes.entry(edge.id()).or_insert_with(|| edge_polyline_box(edge));
        lo = lo.min(edge_lo);
        hi = hi.max(edge_hi);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return 1.0;
    }
    let mut dims = [(hi.x - lo.x).abs(), (hi.y - lo.y).abs(), (hi.z - lo.z).abs()];
    dims.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    dims.into_iter()
        .find(|dim| *dim > MIN_MEANINGFUL_FACE_EXTENT_MM)
        .unwrap_or(1.0)
}

/// The bounding box of an edge's polyline: endpoints plus the tessellated arc, in mm.
fn edge_polyline_box(edge: &Edge) -> (DVec3, DVec3) {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    let points = std::iter::once(edge.start_point())
        .chain(std::iter::once(edge.end_point()))
        .chain(edge.approximation_segments(Tessellation::default()));
    for point in points {
        if !point.is_finite() {
            continue;
        }
        lo = lo.min(point);
        hi = hi.max(point);
    }
    (lo, hi)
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

/// One single-pass `BOPAlgo` cut of **all** `tool_handles` out of `base_handle` (**WP-18.4**, R02/M20).
///
/// # Why a batch entry point
///
/// The product pattern features (`pattern_circular`, `linear_pattern`) cut N tools out of one base.
/// `OcctKernel`'s only cut is the two-operand `boolean_op`, so a 32-hole OCCT-owned part paid for 32
/// separate `BOPAlgo_CellsBuilder` runs — each one rebuilding the whole argument shape set, the
/// dominant cost of the M20 disc family on the OCCT path (`WP-K11` §5.3 records this as the
/// remaining not_covered item: "OCCT 侧 BOPAlgo 批量未实现").
///
/// This function submits the whole request to **one** `BOPAlgo_CellsBuilder::Perform()`: cadrum's
/// `Solid::boolean(solids, clauses)` takes the operands and a DIMACS-flat DNF expression, so
/// `base − t0 − t1 − … − tn` is the single clause `[+1, -2, -3, …]`, `0`. All pairwise
/// intersections are solved once, `RemoveInternalBoundaries()` walks the result once, and the
/// face-derivation history is relayed once — that is the parallelism this repository can use, since
/// running OCCT from several Rust threads concurrently is a recorded access violation
/// (`0xc0000005`, handover hard boundary #5) and cadrum's FFI surface does not expose
/// `BOPAlgo_Options::SetRunParallel`. The honest statement is therefore: **one batched pass, not
/// multiple threads**.
///
/// # Contract checks (an `Ok` from OCCT is still suspect)
///
/// The batch result must satisfy the same measured invariants
/// [`ensure_feature_result_is_valid`] applies to the edge features:
///
/// 1. exactly one solid comes back — a cut that splits the body into pieces is not representable as
///    one handle, and the caller must fall back to the sequential path;
/// 2. no added material (`volume(result) <= volume(base)`);
/// 3. no grown bounding box;
/// 4. no watertight regression when the base is a single closed shell.
///
/// Any violation is an `Err` carrying the measured numbers, never a silently accepted body.
///
/// # Operands are deep-copied
///
/// `Solid::boolean` needs every operand borrowed at once, and `OcctKernel`'s table only hands out
/// solids one (or two) at a time — `with_solid` / `with_two_solids` take the table lock for the
/// closure's lifetime, so N of them cannot be held simultaneously. The operands are therefore
/// `Solid::clone`d (an OCC `BRepBuilderAPI_Copy`, cheap next to a boolean) before the call. The base
/// and every tool handle stay valid and unchanged; the result goes to a fresh handle, exactly like
/// the two-operand entry point.
pub fn boolean_subtract_many(
    kernel: &OcctKernel,
    base_handle: u64,
    tool_handles: &[u64],
    deadline: Option<Instant>,
) -> Result<u64, String> {
    if tool_handles.is_empty() {
        // Nothing to cut is not an error: the request asks for the base unchanged. Mirrors
        // `AutoKernel::boolean_subtract_many`, which returns the base handle for an empty list.
        return Ok(base_handle);
    }
    check_deadline(deadline, "boolean_subtract_many", "the batched BOPAlgo cut")?;

    let base = kernel.clone_solid(base_handle)?;
    let mut tools: Vec<Solid> = Vec::with_capacity(tool_handles.len());
    for &handle in tool_handles {
        tools.push(kernel.clone_solid(handle)?);
    }

    let base_volume = base.volume();
    let base_bbox = base.bounding_box();
    let base_watertight = is_watertight(&base);

    // `base - t0 - t1 - ... - tn` is one DIMACS clause: `+1` keeps the base, every tool is `avoid`.
    let mut clauses: Vec<i64> = Vec::with_capacity(tools.len() + 2);
    clauses.push(1);
    for index in 0..tools.len() {
        clauses.push(-((index as i64) + 2));
    }
    clauses.push(0);

    let mut operands: Vec<&Solid> = Vec::with_capacity(tools.len() + 1);
    operands.push(&base);
    operands.extend(tools.iter());

    let mut parts = match Solid::boolean(operands, clauses).build_vec() {
        Ok(parts) => parts,
        Err(error) => {
            return Err(format!(
                "boolean_subtract_many: the batched cut of {} tools failed in BOPAlgo (cadrum: {error})",
                tools.len()
            ));
        }
    };
    if parts.len() != 1 {
        return Err(format!(
            "boolean_subtract_many: the batched cut of {} tools produced {} solids; one handle can only \
             carry one body, so the caller has to take the sequential path",
            tools.len(),
            parts.len()
        ));
    }
    let result = parts.pop().expect("length checked immediately above");

    let result_volume = result.volume();
    if !result_volume.is_finite()
        || result_volume > base_volume * (1.0 + FEATURE_VOLUME_REL_TOL) + FEATURE_VOLUME_ABS_TOL_MM3
    {
        return Err(format!(
            "boolean_subtract_many: invalid result: measured volume {result_volume:.6} mm^3 against the \
             input volume {base_volume:.6} mm^3 (a cut may only remove material)"
        ));
    }
    if result_volume <= 0.0 {
        return Err(format!(
            "boolean_subtract_many: the batched cut of {} tools removed the whole body (volume \
             {result_volume:.6} mm^3); refusing an empty result",
            tools.len()
        ));
    }
    let result_bbox = result.bounding_box();
    for axis in 0..3 {
        if result_bbox[0][axis] < base_bbox[0][axis] - FEATURE_BBOX_TOL_MM
            || result_bbox[1][axis] > base_bbox[1][axis] + FEATURE_BBOX_TOL_MM
        {
            return Err(format!(
                "boolean_subtract_many: invalid result: the bounding box grew on axis {axis} \
                 ([{:.7}, {:.7}] mm -> [{:.7}, {:.7}] mm); a cut may only remove material",
                base_bbox[0][axis], base_bbox[1][axis], result_bbox[0][axis], result_bbox[1][axis]
            ));
        }
    }
    if base_watertight && !is_watertight(&result) {
        return Err(format!(
            "boolean_subtract_many: invalid result: the base is a single closed shell but the batched \
             cut of {} tools is not; refusing to accept a broken body",
            tools.len()
        ));
    }

    Ok(kernel.insert_new(result))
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

    /// One `Solid::cylinder` of radius `r` height `h` standing on `z = 0` at `(x, y)`, 2 mm longer
    /// than the plate it cuts so it is a clean through bore.
    fn bore_at(x: f64, y: f64, r: f64, height: f64) -> Solid {
        Solid::cylinder(r, DVec3::new(0.0, 0.0, height + 4.0)).translate(DVec3::new(x, y, -2.0))
    }

    #[test]
    fn batched_cut_of_three_bores_matches_the_sequential_cut() {
        // WP-18.4 / M20: one BOPAlgo pass for all tools must equal three separate cuts.
        let _occt = crate::OcctProcessGuard::acquire();
        let kernel = OcctKernel::new();
        let plate = Solid::cube(DVec3::ZERO, DVec3::new(100.0, 80.0, 20.0));
        let base_volume = plate.volume();
        let base_handle = kernel.insert_new(plate);
        let tool_handles: Vec<u64> = [(20.0, 20.0), (50.0, 40.0), (80.0, 60.0)]
            .iter()
            .map(|&(x, y)| kernel.insert_new(bore_at(x, y, 5.0, 20.0)))
            .collect();

        let batched = boolean_subtract_many(&kernel, base_handle, &tool_handles, None)
            .expect("the batched cut of three bores must succeed");

        // Sequential reference: the same three cuts, one call each.
        let mut sequential = base_handle;
        for &tool in &tool_handles {
            sequential = crate::boolean::boolean_op(
                &kernel,
                sequential,
                tool,
                aether_contracts::ConstructiveOpKind::BooleanSubtract,
                None,
            )
            .expect("each sequential cut must succeed");
        }

        let batched_volume = kernel.with_solid(batched, |s| s.volume()).expect("batched volume");
        let sequential_volume = kernel
            .with_solid(sequential, |s| s.volume())
            .expect("sequential volume");
        // Closed form: plate minus three ⌀10 x 20 bores.
        let expected = base_volume - 3.0 * std::f64::consts::PI * 5.0f64.powi(2) * 20.0;
        let rel_batched = (batched_volume - expected).abs() / expected;
        let rel_between = (batched_volume - sequential_volume).abs() / expected;
        eprintln!(
            "WP-18.4 batched cut: {batched_volume:.6} mm^3 vs sequential {sequential_volume:.6} mm^3 vs \
             closed form {expected:.6} mm^3"
        );
        assert!(
            rel_batched < 1e-6,
            "the batched cut must remove exactly the three bores: {batched_volume:.6} mm^3 vs closed form \
             {expected:.6} mm^3 (relative error {rel_batched:.3e})"
        );
        assert!(
            rel_between < 1e-6,
            "the batched cut and the sequential cuts must agree: {batched_volume:.6} vs \
             {sequential_volume:.6} mm^3 (relative error {rel_between:.3e})"
        );
        assert!(
            kernel
                .with_solid(batched, super::is_watertight)
                .expect("batched watertight probe"),
            "the batched cut must stay watertight"
        );
    }

    #[test]
    fn batched_cut_with_an_empty_tool_list_returns_the_base_handle() {
        // "Cut nothing" is not an error: the answer is the base, under its own handle.
        let _occt = crate::OcctProcessGuard::acquire();
        let kernel = OcctKernel::new();
        let base = kernel.insert_new(Solid::cube(DVec3::ZERO, DVec3::new(10.0, 10.0, 10.0)));
        assert_eq!(
            boolean_subtract_many(&kernel, base, &[], None).expect("an empty tool list is not an error"),
            base,
            "an empty tool list must return the base handle unchanged"
        );
    }

    #[test]
    fn batched_cut_refuses_a_spent_request_budget() {
        // R03: the deadline is checked *before* the batch takes the operands, so an over-budget
        // request costs nothing.
        let _occt = crate::OcctProcessGuard::acquire();
        let kernel = OcctKernel::new();
        let base = kernel.insert_new(Solid::cube(DVec3::ZERO, DVec3::new(10.0, 10.0, 10.0)));
        let tool = kernel.insert_new(bore_at(5.0, 5.0, 1.0, 10.0));
        let spent = Some(Instant::now() - std::time::Duration::from_millis(1));
        let error = boolean_subtract_many(&kernel, base, &[tool], spent)
            .expect_err("a request whose budget is gone must be refused");
        assert!(
            error.contains(crate::budget::BUDGET_EXCEEDED_PREFIX),
            "the refusal must carry the budget marker; got: {error}"
        );
    }

    #[test]
    fn batched_cut_reports_an_unknown_handle() {
        let _occt = crate::OcctProcessGuard::acquire();
        let kernel = OcctKernel::new();
        let base = kernel.insert_new(Solid::cube(DVec3::ZERO, DVec3::new(10.0, 10.0, 10.0)));
        let error =
            boolean_subtract_many(&kernel, base, &[999_999], None).expect_err("an unknown tool handle must be refused");
        assert!(
            error.contains("999999"),
            "the refusal must name the offending handle; got: {error}"
        );
    }

    #[test]
    fn sealed_box_shell_with_two_mm_is_a_closed_hollow_body() {
        // Serialise against the other OCCT unit tests in this binary (see OcctProcessGuard).
        let _occt = crate::OcctProcessGuard::acquire();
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
        // Serialise against the other OCCT unit tests in this binary (see OcctProcessGuard).
        let _occt = crate::OcctProcessGuard::acquire();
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
        // Serialise against the other OCCT unit tests in this binary (see OcctProcessGuard).
        let _occt = crate::OcctProcessGuard::acquire();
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
