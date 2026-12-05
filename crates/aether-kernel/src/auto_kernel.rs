//! `AutoKernel` — the single handle namespace and the ownership-based routing layer.
//!
//! Phase 15A has two kernels: the pure-Rust analytic [`HybridGeometryKernel`] (fast, exact
//! analytic B-Rep, but its "fillet" is a 2-facet prism approximation and it has no inertia, no
//! true watertight test and no export authority) and the OCCT-backed
//! [`OcctKernel`](aether_kernel_occt::OcctKernel) (true rolling-ball features, inertia, real STEP
//! I/O). `AutoKernel` is the only type the product talks to; its whole job is to send each of the
//! 20 [`GeometryKernelTrait`] methods to the backend that is authoritative for it and to keep the
//! two handle tables from ever being confused with each other.
//!
//! Contract `D16` (`docs/evidence/T15.0b_contract.md`) is the specification. The routing is **not**
//! "try analytic first, fall back to OCCT": for fillet / chamfer / shell that order would keep
//! shipping faceted approximations forever, because the analytic backend *succeeds* at them (see
//! `PLAN_REVIEW_2.md` S3). Three general rules precede the 20-row matrix:
//!
//! * **R1 — ownership first.** Every handle belongs to exactly one backend (contract D10). If any
//!   operand is OCCT-owned, the whole operation runs on OCCT; analytic operands are materialised
//!   there through the one-way STEP bridge first.
//! * **R2 — fallback needs an analytic base.** "OCCT failed, retry on the analytic backend" is only
//!   allowed when the base handle is analytic. An OCCT-owned base that fails is a failure — the
//!   bridge is one-way (contract D9), a feature result cannot be replayed on the analytic kernel.
//! * **R3 — every operation-level backend switch is recorded.** Each entry in [`AutoKernel::fallbacks`]
//!   names the feature, the two backends and the reason. The single exception is `read_step`, which
//!   is an entry point rather than a degradation (contract D16 #20). The OCCT-first features bridge
//!   their analytic base as part of their *designated primary route*, so a clean fillet records
//!   nothing; a clean boolean whose operands are analytic never touches OCCT at all.
//!
//! A [`FallbackRecord`] is a diagnostic, **not** a proof of correctness: it says a backend switch
//! happened and why, and the caller must still validate the returned geometry with its own
//! invariants (volume, watertightness, round-trip).
//!
//! # Handle namespace (contract D10)
//!
//! Both backends allocate their handles from `1` with an unrelated `AtomicU64`, and the trait hands
//! raw `u64`s around with no tag. `AutoKernel` is therefore the **only** handle allocator: the
//! values returned to callers come from [`AutoKernel::next_id`] and are mapped internally to a
//! [`BackendRef`]. Handing a backend handle to the outside would let `solid_metrics(1)` silently
//! answer for the wrong solid (`PLAN_REVIEW_2.md` S3). The private namespace also records the
//! pre-operation volume of every produced handle, which is what [`GeometryKernelTrait::export_snapshot`]
//! reports as `volume_before_mm3` for OCCT-owned handles (the OCCT handle table only owns shapes,
//! see `aether_kernel_occt::mesh` and contract D16 inference 3).
//!
//! # One-way bridge (contract D9)
//!
//! Analytic body → [`GeometryKernelTrait::write_step`] on the analytic backend → STEP text bytes →
//! [`GeometryKernelTrait::read_step`](crate::tessellator::HybridGeometryKernel) on **`OcctKernel`**.
//! The reverse direction is not implemented and must never be: cadrum's STEP export cannot be read
//! back by the analytic parser (it silently yields an empty solid, `R4_bridge.log`), and
//! `aether-kernel` must not depend on `cadrum` directly — every OCCT call stays behind
//! `aether-kernel-occt`'s trait implementation.
//!
//! # Known limitations
//!
//! * Every bridged intermediate OCCT handle stays in `OcctKernel`'s table: neither `aether-kernel-occt`
//!   nor this crate exposes a delete operation in Phase 15A, so a long product session accumulates
//!   one orphan solid per OCCT-first feature call on an analytic base. This is a memory cost, not a
//!   correctness issue (the orphans are never reachable through `AutoKernel`), and freeing them is
//!   a separate `aether-kernel-occt` task.
//! * The analytic-only methods (`extrude_polygon`, `revolve_profile`, `sweep_profile`,
//!   `loft_sections`) have no alternate backend in Phase 15A, so their failure records carry
//!   `from_backend == to_backend == Analytic`: the record answers "why did this fail", not "which
//!   backend ran it".

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract, GeometryKernelTrait,
    SelfHealingWarningContract, SemanticSelectorContract, SolidMetricsContract, SourceSpanContract,
    TessellatedSolidContract,
};
use aether_kernel_occt::OcctKernel;

use crate::tessellator::HybridGeometryKernel;

/// Relative tolerance of the duplicate-operand probe. Identical copies differ only by round-off.
const DUPLICATE_VOLUME_REL_TOL: f64 = 1e-9;
/// Absolute tolerance of the duplicate-operand bounding-box probe, in mm.
///
/// Contract D3.3 fixes the pair as "equal volume and equal bbox". The OCCT bounding box is a
/// tolerance-inflated loose box (contract D12), so identical geometry may differ in the last few
/// units of the last place; anything larger than this is a real size difference.
const DUPLICATE_BBOX_TOL_MM: f64 = 1e-6;
/// Below this relative draft angle the extrusion is treated as straight (matches the OCCT
/// backend's own `draft_deg.abs() > 1e-12` test in contract D8).
const DRAFT_EPSILON: f64 = 1e-12;

/// Which physical kernel owns a handle (contract D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    /// The pure-Rust analytic [`HybridGeometryKernel`].
    Analytic,
    /// The OpenCASCADE-backed [`OcctKernel`](aether_kernel_occt::OcctKernel).
    Occt,
}

/// The private mapping from an `AutoKernel` handle to a backend handle (contract D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendRef {
    /// Handle inside `HybridGeometryKernel`'s table.
    Analytic(u64),
    /// Handle inside `OcctKernel`'s table.
    Occt(u64),
}

/// Why an operation was routed to another backend (contract D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FallbackReason {
    /// The operation cannot run on the primary backend at all (no failure was observed).
    ///
    /// Used for the R1-forced transfer of an analytic operand into an OCCT boolean: the analytic
    /// backend cannot participate in an operation that has an OCCT operand.
    Unsupported,
    /// The primary backend returned `Err`; the message is that backend's own text.
    BackendError(String),
    /// The primary backend returned `Ok`, but the result failed an independent quality invariant
    /// (for example an analytic boolean that lost its exact B-Rep), so the operation was redone on
    /// the other backend.
    DegradedResult(String),
}

/// One recorded backend switch (contract D2).
///
/// `feature` names the trait method (`"apply_fillet"`, `"boolean_op"`, …; `"extrude_polygon(draft)"`
/// distinguishes the D8 case). See [`AutoKernel::fallbacks`] for the exact recording rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackRecord {
    pub feature: String,
    pub from_backend: BackendKind,
    pub to_backend: BackendKind,
    pub reason: FallbackReason,
}

/// Ownership-aware router between [`HybridGeometryKernel`] and [`OcctKernel`].
///
/// See the module documentation for the routing matrix, the one-way bridge and the handle
/// namespace. Construct it with [`AutoKernel::new`]; the type is `Send + Sync` (both backends and
/// every mutable table are behind a lock) so it is usable as the product kernel.
pub struct AutoKernel {
    analytic: HybridGeometryKernel,
    occt: OcctKernel,
    handles: Mutex<HashMap<u64, BackendRef>>,
    next_id: AtomicU64,
    fallbacks: Mutex<Vec<FallbackRecord>>,
    before_volumes: Mutex<HashMap<u64, f64>>,
}

impl Default for AutoKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoKernel {
    /// Creates an empty router with two fresh backends.
    pub fn new() -> Self {
        Self {
            analytic: HybridGeometryKernel::new(),
            occt: OcctKernel::new(),
            handles: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            fallbacks: Mutex::new(Vec::new()),
            before_volumes: Mutex::new(HashMap::new()),
        }
    }

    /// Returns a copy of every backend switch recorded so far, in operation order.
    ///
    /// The return type is `Vec` rather than a slice because the log lives behind a `Mutex`
    /// (contract D2: `&[..]` cannot be handed out from a `Mutex`). A record is **not** a success
    /// proof: the caller still has to validate the resulting geometry.
    pub fn fallbacks(&self) -> Vec<FallbackRecord> {
        self.fallback_log().clone()
    }

    /// Reports which backend owns `handle`, or `None` for an unknown handle.
    ///
    /// This is a diagnostic accessor (used by tests and by the evidence log): the trait itself
    /// never exposes backend identity, and callers must not branch on it to build geometry.
    pub fn backend_of(&self, handle: u64) -> Option<BackendKind> {
        self.handles().get(&handle).map(|reference| match reference {
            BackendRef::Analytic(_) => BackendKind::Analytic,
            BackendRef::Occt(_) => BackendKind::Occt,
        })
    }

    // ---- internal bookkeeping (contract D10) --------------------------------

    fn handles(&self) -> MutexGuard<'_, HashMap<u64, BackendRef>> {
        self.handles.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn fallback_log(&self) -> MutexGuard<'_, Vec<FallbackRecord>> {
        self.fallbacks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn before_volumes(&self) -> MutexGuard<'_, HashMap<u64, f64>> {
        self.before_volumes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Allocates the only kind of handle the outside world ever sees: an `AutoKernel` id.
    ///
    /// `volume_before_mm3` is the volume of the base solid the new version was derived from (0 for
    /// a primitive or an import). It feeds `export_snapshot`'s `volume_before_mm3` /
    /// `volume_delta_mm3` for OCCT-owned handles (contract D16 inference 3).
    fn alloc(&self, reference: BackendRef, volume_before_mm3: f64) -> u64 {
        let handle = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.handles().insert(handle, reference);
        self.before_volumes().insert(handle, volume_before_mm3);
        handle
    }

    fn resolve(&self, handle: u64) -> Result<BackendRef, String> {
        self.handles()
            .get(&handle)
            .copied()
            .ok_or_else(|| format!("Invalid AutoKernel solid handle {handle}"))
    }

    /// Appends one backend-switch record (contract D2/R3).
    ///
    /// `from_backend == to_backend` is used by the analytic-only methods: they have no alternate
    /// backend in Phase 15A, so the record is a failure diagnostic (see the module docs).
    fn record(&self, feature: &str, from_backend: BackendKind, to_backend: BackendKind, reason: FallbackReason) {
        self.fallback_log().push(FallbackRecord {
            feature: feature.to_string(),
            from_backend,
            to_backend,
            reason,
        });
    }

    /// Volume and bounding box of a handle, read from its **owning** backend (never borrowed).
    fn volume_and_bbox(&self, handle: u64) -> Result<(f64, [f64; 3], [f64; 3]), String> {
        match self.resolve(handle)? {
            BackendRef::Analytic(analytic) => {
                let state = self.analytic.get_solid(analytic)?;
                Ok((state.solid.volume_mm3, state.solid.bbox_min, state.solid.bbox_max))
            }
            BackendRef::Occt(occt) => {
                let metrics = self.occt.solid_metrics(occt)?;
                Ok((metrics.volume_mm3, metrics.bbox_min_mm, metrics.bbox_max_mm))
            }
        }
    }

    fn volume_of(&self, handle: u64) -> Result<f64, String> {
        self.volume_and_bbox(handle).map(|(volume, _, _)| volume)
    }

    /// True when the analytic result is a bit-identical clone of the base geometry.
    ///
    /// `healing.rs` returns `Ok(solid.clone())` for an empty selection (and for a selection with no
    /// machinable edge), and `apply_fillet` / `apply_shell` have no way to say "nothing matched".
    /// Contract D15.5 requires this router to recognise that outcome and turn it into an error
    /// instead of forwarding an unchanged body as a successful feature.
    fn analytic_result_is_unchanged(&self, base: u64, result: u64) -> Result<bool, String> {
        let base_state = self.analytic.get_solid(base)?;
        let result_state = self.analytic.get_solid(result)?;
        Ok(base_state.solid.volume_mm3 == result_state.solid.volume_mm3
            && base_state.solid.surface_area_mm2 == result_state.solid.surface_area_mm2
            && base_state.solid.bbox_min == result_state.solid.bbox_min
            && base_state.solid.bbox_max == result_state.solid.bbox_max)
    }

    /// Bridge: analytic body → STEP bytes → `OcctKernel::read_step` (contract D9, one-way).
    ///
    /// `context` only decorates the error text. The reverse direction deliberately does not exist.
    fn bridge_to_occt(&self, analytic_handle: u64, context: &str) -> Result<u64, String> {
        let step_bytes = self
            .analytic
            .write_step(analytic_handle)
            .map_err(|error| format!("{context}: the analytic -> OCCT bridge failed while writing STEP: {error}"))?;
        self.occt
            .read_step(&step_bytes)
            .map_err(|error| format!("{context}: the analytic -> OCCT bridge failed while reading STEP: {error}"))
    }

    /// True when both operands describe the same geometry (equal volume and loose bbox).
    ///
    /// This is the contract D3.3 de-duplication probe: `union(a, a)` must return the base geometry
    /// instead of exposing `OcctKernel`'s "duplicate solids" error. Equal volume plus an equal loose
    /// bbox is necessary but not sufficient (a box and a sphere can share both), which is exactly
    /// why it is only used for the union-with-itself case where the contract accepts it.
    fn operands_are_duplicate(&self, base_handle: u64, tool_handle: u64) -> Result<bool, String> {
        let (base_volume, base_min, base_max) = self.volume_and_bbox(base_handle)?;
        let (tool_volume, tool_min, tool_max) = self.volume_and_bbox(tool_handle)?;
        let scale = base_volume.abs().max(tool_volume.abs()).max(1.0);
        if (base_volume - tool_volume).abs() > DUPLICATE_VOLUME_REL_TOL * scale {
            return Ok(false);
        }
        Ok((0..3).all(|axis| {
            (base_min[axis] - tool_min[axis]).abs() <= DUPLICATE_BBOX_TOL_MM
                && (base_max[axis] - tool_max[axis]).abs() <= DUPLICATE_BBOX_TOL_MM
        }))
    }

    // ---- routing helpers for the 20-row matrix ------------------------------

    /// Contract D16 #5: a boolean whose two operands are analytic.
    ///
    /// The analytic exact boolean is the primary path; it is only accepted when the result keeps an
    /// exact B-Rep. `Err` and "`Ok` but faceted" both mean the operation is redone on OCCT with the
    /// operands bridged (R3 requires the record; the bridge itself is part of that switch).
    fn boolean_both_analytic(
        &self,
        base_analytic: u64,
        tool_analytic: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
        base_volume: f64,
    ) -> Result<u64, String> {
        let fallback_reason = match self.analytic.boolean_op(base_analytic, tool_analytic, op, feature_tag) {
            Ok(result) => {
                let exact = self.analytic.get_solid(result)?.solid.exact_brep.is_some();
                if exact {
                    return Ok(self.alloc(BackendRef::Analytic(result), base_volume));
                }
                FallbackReason::DegradedResult(format!(
                    "analytic boolean_op({op:?}) returned a faceted result without an exact B-Rep; \
                     redone on OCCT (contract D16 #5)"
                ))
            }
            Err(error) => FallbackReason::BackendError(error),
        };
        self.record("boolean_op", BackendKind::Analytic, BackendKind::Occt, fallback_reason);
        let occt_base = self.bridge_to_occt(base_analytic, "boolean_op")?;
        let occt_tool = self.bridge_to_occt(tool_analytic, "boolean_op")?;
        let result = self
            .occt
            .boolean_op(occt_base, occt_tool, op, feature_tag)
            .map_err(|error| format!("boolean_op: the OCCT redo failed: {error}"))?;
        Ok(self.alloc(BackendRef::Occt(result), base_volume))
    }

    /// Contract D16 #5 / R1: at least one operand is OCCT-owned, so the whole boolean runs on OCCT.
    ///
    /// Analytic operands are materialised on OCCT through the one-way bridge; each such transfer is
    /// recorded because the routing matrix's primary backend for `boolean_op` is the analytic one.
    fn boolean_with_occt(
        &self,
        base_ref: BackendRef,
        tool_ref: BackendRef,
        op: ConstructiveOpKind,
        feature_tag: &str,
        base_volume: f64,
    ) -> Result<u64, String> {
        let occt_base = match base_ref {
            BackendRef::Occt(handle) => handle,
            BackendRef::Analytic(handle) => {
                self.record(
                    "boolean_op",
                    BackendKind::Analytic,
                    BackendKind::Occt,
                    FallbackReason::Unsupported,
                );
                self.bridge_to_occt(handle, "boolean_op")?
            }
        };
        let occt_tool = match tool_ref {
            BackendRef::Occt(handle) => handle,
            BackendRef::Analytic(handle) => {
                self.record(
                    "boolean_op",
                    BackendKind::Analytic,
                    BackendKind::Occt,
                    FallbackReason::Unsupported,
                );
                self.bridge_to_occt(handle, "boolean_op")?
            }
        };
        let result = self
            .occt
            .boolean_op(occt_base, occt_tool, op, feature_tag)
            .map_err(|error| format!("boolean_op: the OCCT backend failed: {error}"))?;
        Ok(self.alloc(BackendRef::Occt(result), base_volume))
    }

    /// Contract D16 #20: the analytic parser is tried first, but only a real solid counts.
    ///
    /// `read_step` is an entry point, not a degradation, so no [`FallbackRecord`] is written; the
    /// returned handle simply belongs to the backend that actually produced a solid.
    fn read_step_analytic_first(&self, bytes: &[u8]) -> Result<u64, String> {
        let analytic_error = match self.analytic.read_step(bytes) {
            Ok(handle) => {
                let state = self.analytic.get_solid(handle)?;
                if state.solid.volume_mm3 > 0.0 && !state.solid.faces.is_empty() {
                    return Ok(self.alloc(BackendRef::Analytic(handle), 0.0));
                }
                format!(
                    "the analytic parser returned an empty solid (volume {}, {} faces), which contract D9 \
                     decision 3 rejects",
                    state.solid.volume_mm3,
                    state.solid.faces.len()
                )
            }
            Err(error) => error,
        };
        match self.occt.read_step(bytes) {
            Ok(handle) => Ok(self.alloc(BackendRef::Occt(handle), 0.0)),
            Err(occt_error) => Err(format!(
                "read_step failed on both backends: analytic: {analytic_error}; occt: {occt_error}"
            )),
        }
    }
}

impl GeometryKernelTrait for AutoKernel {
    // ---- row 1-2: analytic first, OCCT only when the analytic backend errors ----------

    fn create_box(&self, dx: f64, dy: f64, dz: f64, feature_tag: &str) -> Result<u64, String> {
        match self.analytic.create_box(dx, dy, dz, feature_tag) {
            Ok(handle) => Ok(self.alloc(BackendRef::Analytic(handle), 0.0)),
            Err(analytic_error) => {
                self.record(
                    "create_box",
                    BackendKind::Analytic,
                    BackendKind::Occt,
                    FallbackReason::BackendError(analytic_error),
                );
                let handle = self.occt.create_box(dx, dy, dz, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(handle), 0.0))
            }
        }
    }

    fn create_cylinder(
        &self,
        radius: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String> {
        match self.analytic.create_cylinder(radius, height, center, axis, feature_tag) {
            Ok(handle) => Ok(self.alloc(BackendRef::Analytic(handle), 0.0)),
            Err(analytic_error) => {
                self.record(
                    "create_cylinder",
                    BackendKind::Analytic,
                    BackendKind::Occt,
                    FallbackReason::BackendError(analytic_error),
                );
                let handle = self.occt.create_cylinder(radius, height, center, axis, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(handle), 0.0))
            }
        }
    }

    // ---- row 3-4: extrude_polygon is analytic-only (contract D8/D16) -----------------

    fn extrude_polygon(
        &self,
        pts_2d: &[[f64; 2]],
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        distance: f64,
        draft_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let feature = if draft_deg.abs() > DRAFT_EPSILON {
            "extrude_polygon(draft)"
        } else {
            "extrude_polygon"
        };
        match self
            .analytic
            .extrude_polygon(pts_2d, plane_origin, plane_normal, distance, draft_deg, feature_tag)
        {
            Ok(handle) => Ok(self.alloc(BackendRef::Analytic(handle), 0.0)),
            Err(error) => {
                // OCCT has no draft API (contract D8), and for draft == 0 a bridge would buy
                // nothing, so there is no fallback target at all: record why and fail.
                self.record(
                    feature,
                    BackendKind::Analytic,
                    BackendKind::Analytic,
                    FallbackReason::BackendError(error.clone()),
                );
                Err(error)
            }
        }
    }

    // ---- row 5: boolean_op -----------------------------------------------------------

    fn boolean_op(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let tool_ref = self.resolve(tool_handle)?;

        // Contract D3.3: de-duplicate *before* either backend sees the operands. union(a, a) is a
        // legitimate request whose answer is `a`; OCCT's BOPAlgo rejects a repeated operand, so
        // this router has to resolve it. Subtract/intersect are not covered by the contract rule
        // and are left to the backends.
        if op == ConstructiveOpKind::BooleanUnion && self.operands_are_duplicate(base_handle, tool_handle)? {
            return Ok(base_handle);
        }

        let base_volume = self.volume_of(base_handle)?;
        match (base_ref, tool_ref) {
            (BackendRef::Analytic(base_analytic), BackendRef::Analytic(tool_analytic)) => {
                self.boolean_both_analytic(base_analytic, tool_analytic, op, feature_tag, base_volume)
            }
            (base_ref, tool_ref) => self.boolean_with_occt(base_ref, tool_ref, op, feature_tag, base_volume),
        }
    }

    // ---- row 11: apply_fillet — OCCT first, analytic self-healing as a recorded fallback ----

    fn apply_fillet(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            // R2: an OCCT-owned base that fails is a failure. The analytic backend cannot replay an
            // OCCT feature result, and the bridge is one-way (contract D9).
            BackendRef::Occt(base_occt) => {
                let (result, _warning) = self.occt.apply_fillet(base_occt, selector, radius_mm, feature_tag)?;
                Ok((self.alloc(BackendRef::Occt(result), base_volume), None))
            }
            BackendRef::Analytic(base_analytic) => {
                // Contract D16 #11: OCCT is the designated primary backend for a true rolling-ball
                // fillet, so the analytic base is materialised on OCCT as part of the primary route
                // (not a fallback: a clean fillet records nothing).
                let bridged = self.bridge_to_occt(base_analytic, "apply_fillet")?;
                match self.occt.apply_fillet(bridged, selector, radius_mm, feature_tag) {
                    Ok((result, _warning)) => {
                        // Contract D15.1: an OCCT success never carries a self-healing warning.
                        Ok((self.alloc(BackendRef::Occt(result), base_volume), None))
                    }
                    Err(occt_error) => {
                        // Contract D15.2: only now (analytic base, OCCT failed) may the analytic
                        // self-healing run; its `Some(warning)` is passed through untouched and the
                        // switch is recorded as a BackendError (contract D15.2 / D16 #11).
                        self.record(
                            "apply_fillet",
                            BackendKind::Occt,
                            BackendKind::Analytic,
                            FallbackReason::BackendError(occt_error),
                        );
                        let (result, warning) =
                            self.analytic
                                .apply_fillet(base_analytic, selector, radius_mm, feature_tag)?;
                        if self.analytic_result_is_unchanged(base_analytic, result)? {
                            return Err(
                                "apply_fillet: the analytic fallback changed nothing (empty selection or no \
                                 machinable edge); refusing to report it as a successful fillet (contract D15.5)"
                                    .to_string(),
                            );
                        }
                        Ok((self.alloc(BackendRef::Analytic(result), base_volume), warning))
                    }
                }
            }
        }
    }

    // ---- row 12: apply_chamfer — OCCT first, deliberately no fallback ----------------

    fn apply_chamfer(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Occt(base_occt) => {
                let result = self.occt.apply_chamfer(base_occt, selector, distance_mm, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
            BackendRef::Analytic(base_analytic) => {
                let bridged = self.bridge_to_occt(base_analytic, "apply_chamfer")?;
                // Contract D15.4 / D16 #12: the analytic chamfer silently clamps an over-large
                // distance (`min(max_safe * 0.95)`) and cannot report it (`Result<u64, String>` has
                // no warning channel), so falling back would be a silent degradation. The OCCT
                // error is passed through untouched.
                let result = self.occt.apply_chamfer(bridged, selector, distance_mm, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
        }
    }

    // ---- row 6-8: analytic-only, no handle operand -----------------------------------

    fn revolve_profile(
        &self,
        profile_rz: &[[f64; 2]],
        axis_origin: [f64; 3],
        axis_dir: [f64; 3],
        angle_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        match self
            .analytic
            .revolve_profile(profile_rz, axis_origin, axis_dir, angle_deg, feature_tag)
        {
            Ok(handle) => Ok(self.alloc(BackendRef::Analytic(handle), 0.0)),
            Err(error) => {
                self.record(
                    "revolve_profile",
                    BackendKind::Analytic,
                    BackendKind::Analytic,
                    FallbackReason::BackendError(error.clone()),
                );
                Err(error)
            }
        }
    }

    fn sweep_profile(&self, profile_2d: &[[f64; 2]], path_3d: &[[f64; 3]], feature_tag: &str) -> Result<u64, String> {
        match self.analytic.sweep_profile(profile_2d, path_3d, feature_tag) {
            Ok(handle) => Ok(self.alloc(BackendRef::Analytic(handle), 0.0)),
            Err(error) => {
                self.record(
                    "sweep_profile",
                    BackendKind::Analytic,
                    BackendKind::Analytic,
                    FallbackReason::BackendError(error.clone()),
                );
                Err(error)
            }
        }
    }

    fn loft_sections(&self, sections: &[Vec<[f64; 3]>], feature_tag: &str) -> Result<u64, String> {
        match self.analytic.loft_sections(sections, feature_tag) {
            Ok(handle) => Ok(self.alloc(BackendRef::Analytic(handle), 0.0)),
            Err(error) => {
                self.record(
                    "loft_sections",
                    BackendKind::Analytic,
                    BackendKind::Analytic,
                    FallbackReason::BackendError(error.clone()),
                );
                Err(error)
            }
        }
    }

    // ---- row 9-10: follow the base handle (contract D16 R1) --------------------------

    fn mirror_solid(
        &self,
        base_handle: u64,
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        merge_union: bool,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Analytic(base_analytic) => {
                let result =
                    self.analytic
                        .mirror_solid(base_analytic, plane_origin, plane_normal, merge_union, feature_tag)?;
                Ok(self.alloc(BackendRef::Analytic(result), base_volume))
            }
            BackendRef::Occt(base_occt) => {
                let result = self
                    .occt
                    .mirror_solid(base_occt, plane_origin, plane_normal, merge_union, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
        }
    }

    fn translate_solid(&self, base_handle: u64, delta: [f64; 3], feature_tag: &str) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Analytic(base_analytic) => {
                let result = self.analytic.translate_solid(base_analytic, delta, feature_tag)?;
                Ok(self.alloc(BackendRef::Analytic(result), base_volume))
            }
            BackendRef::Occt(base_occt) => {
                let result = self.occt.translate_solid(base_occt, delta, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
        }
    }

    // ---- row 13: apply_shell — OCCT first, analytic shell as a recorded fallback ------

    fn apply_shell(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Occt(base_occt) => {
                let result = self
                    .occt
                    .apply_shell(base_occt, open_faces, thickness_mm, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
            BackendRef::Analytic(base_analytic) => {
                let bridged = self.bridge_to_occt(base_analytic, "apply_shell")?;
                match self.occt.apply_shell(bridged, open_faces, thickness_mm, feature_tag) {
                    Ok(result) => Ok(self.alloc(BackendRef::Occt(result), base_volume)),
                    Err(occt_error) => {
                        // A *deterministic geometry precondition* is not a backend limitation: if
                        // the request itself is impossible (e.g. an inward shell thicker than half
                        // the body), the analytic backend cannot satisfy it either — it only
                        // answers with a more misleading message ("thickness must be > 0.05 mm" for
                        // a request that is too *large*). OCCT reports exactly that case with a
                        // stable `apply_shell: impossible thickness: ` prefix, so surface it
                        // directly instead of degrading. A plain "changed nothing" answer is a
                        // different diagnosis and still falls back (contract D16 #13).
                        if occt_error.starts_with("apply_shell: impossible thickness: ") {
                            return Err(occt_error);
                        }
                        // Contract D16 #13: record the degradation before trying the analytic
                        // shell; an unchanged analytic result is an error, never `Ok(base)`.
                        self.record(
                            "apply_shell",
                            BackendKind::Occt,
                            BackendKind::Analytic,
                            FallbackReason::DegradedResult(occt_error),
                        );
                        let result = self
                            .analytic
                            .apply_shell(base_analytic, open_faces, thickness_mm, feature_tag)?;
                        if self.analytic_result_is_unchanged(base_analytic, result)? {
                            return Err(
                                "apply_shell: the analytic fallback changed nothing (empty selection or a \
                                 collapsed offset); refusing to report it as a successful shell (contract D15.5)"
                                    .to_string(),
                            );
                        }
                        Ok(self.alloc(BackendRef::Analytic(result), base_volume))
                    }
                }
            }
        }
    }

    // ---- row 14-19: follow the handle ------------------------------------------------

    fn query_selector(&self, handle: u64, selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
        match self.resolve(handle)? {
            BackendRef::Analytic(analytic) => self.analytic.query_selector(analytic, selector),
            BackendRef::Occt(occt) => self.occt.query_selector(occt, selector),
        }
    }

    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String> {
        match self.resolve(handle)? {
            // Contract D16 #15: the analytic backend tracks its own per-step before-volume.
            BackendRef::Analytic(analytic) => {
                self.analytic
                    .export_snapshot(analytic, step_index, feature_name, op_kind, span)
            }
            BackendRef::Occt(occt) => {
                let mut snapshot = self
                    .occt
                    .export_snapshot(occt, step_index, feature_name, op_kind, span)?;
                // The OCCT handle table only owns shapes, so its snapshot ships the documented
                // placeholder pair before=0/delta=after. Contract D16 inference 3 assigns the real
                // per-step record to `AutoKernel`; overwrite both fields from the private table.
                let before = {
                    let before_volumes = self.before_volumes();
                    before_volumes.get(&handle).copied().unwrap_or(0.0)
                };
                snapshot.volume_before_mm3 = before;
                snapshot.volume_delta_mm3 = snapshot.volume_after_mm3 - before;
                Ok(snapshot)
            }
        }
    }

    fn solid_metrics(&self, handle: u64) -> Result<SolidMetricsContract, String> {
        match self.resolve(handle)? {
            BackendRef::Analytic(analytic) => self.analytic.solid_metrics(analytic),
            BackendRef::Occt(occt) => self.occt.solid_metrics(occt),
        }
    }

    fn set_mass_density_kg_m3(&self, density_kg_m3: Option<f64>) -> Result<(), String> {
        // The material belongs to the workspace, not to one backend, so both tables get the same
        // value: whichever backend owns a handle later, its `export_snapshot` reads it back.
        self.analytic.set_mass_density_kg_m3(density_kg_m3)?;
        self.occt.set_mass_density_kg_m3(density_kg_m3)
    }

    fn mass_density_kg_m3(&self) -> Option<f64> {
        // Both are kept in sync by the setter above; the analytic answer is the canonical one
        // (it also exists in builds whose OCCT backend is compiled out).
        self.analytic.mass_density_kg_m3()
    }

    fn solid_mesh(&self, handle: u64) -> Result<TessellatedSolidContract, String> {
        match self.resolve(handle)? {
            BackendRef::Analytic(analytic) => self.analytic.solid_mesh(analytic),
            BackendRef::Occt(occt) => self.occt.solid_mesh(occt),
        }
    }

    fn face_metadata(&self, handle: u64) -> Result<Vec<FaceMetadataContract>, String> {
        match self.resolve(handle)? {
            BackendRef::Analytic(analytic) => self.analytic.face_metadata(analytic),
            BackendRef::Occt(occt) => self.occt.face_metadata(occt),
        }
    }

    fn edge_metadata(&self, handle: u64) -> Result<Vec<EdgeMetadataContract>, String> {
        match self.resolve(handle)? {
            BackendRef::Analytic(analytic) => self.analytic.edge_metadata(analytic),
            BackendRef::Occt(occt) => self.occt.edge_metadata(occt),
        }
    }

    fn write_step(&self, handle: u64) -> Result<Vec<u8>, String> {
        match self.resolve(handle)? {
            BackendRef::Analytic(analytic) => self.analytic.write_step(analytic),
            BackendRef::Occt(occt) => self.occt.write_step(occt),
        }
    }

    // ---- row 20: read_step — analytic first, OCCT as the entry fallback --------------

    fn read_step(&self, bytes: &[u8]) -> Result<u64, String> {
        self.read_step_analytic_first(bytes)
    }
}
