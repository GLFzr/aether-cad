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
//! # Bridge handle lifecycle (R04)
//!
//! Every OCCT-first feature on an analytic base materialises that base on OCCT through the one-way
//! STEP bridge. The bridged handle is an **intermediate**: it exists only for the duration of the
//! operation. Phase 15A leaked it — the OCCT handle table had no delete operation, so a long
//! product session accumulated one orphan `cadrum::Solid` per OCCT-first feature (register R04).
//! [`BridgedHandle`] is now an RAII guard: [`AutoKernel::bridge_to_occt`] returns it and
//! `OcctKernel::release_handle` runs in `Drop`, so the intermediate is freed on success, on error
//! and on a panic path alike. OCCT top-shapes are reference-counted, so releasing the input never
//! invalidates the feature result; the R04 tests measure the result volume *after* the release to
//! pin that down. [`AutoKernel::occt_live_handles`] exposes the table size for those tests.
//!
//! # Request budget and partial results (R02/R03)
//!
//! A product request is a chain of feature steps. [`AutoKernel::request`] starts a
//! [`BudgetedRequest`] with a wall-clock [`RequestBudget`] and a ledger of completed steps; the
//! deadline-aware methods ([`AutoKernel::apply_fillet_with_deadline`],
//! [`AutoKernel::apply_chamfer_with_deadline`], [`AutoKernel::apply_shell_with_deadline`],
//! [`AutoKernel::boolean_op_with_deadline`]) pass that deadline down to `OcctKernel`, which checks
//! it at every stage boundary it can (before the selector, before the expensive rolling-ball /
//! chamfer / shell / BOPAlgo call, before and inside the STEP bridge). When a step fails or the
//! budget runs out, the ledger keeps every completed handle and an explicit reason in
//! [`aether_kernel_occt::budget::RequestOutcome`] instead of returning a bare `Err` that discards
//! the work already done (R02). See the `aether-kernel-occt::budget` module for the honest
//! limitation: a single synchronous OCCT C++ call that has already started cannot be pre-empted.
//!
//! # Known limitations
//!
//! * The analytic-only methods (`extrude_polygon`, `revolve_profile`, `sweep_profile`,
//!   `loft_sections`) have no alternate backend in Phase 15A, so their failure records carry
//!   `from_backend == to_backend == Analytic`: the record answers "why did this fail", not "which
//!   backend ran it".

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use aether_contracts::contract_v3::diagnostics::KernelReadOnlyDiagnostics;
use aether_contracts::{
    AccuracyContract, ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract,
    GeometryKernelTrait, RepresentationHonesty, RepresentationKind, SelfHealingWarningContract,
    SemanticSelectorContract, SolidMetricsContract, SourceSpanContract, TessellatedSolidContract,
};
use aether_kernel_occt::budget::{check_deadline, BudgetedRequest, RequestBudget};
use aether_kernel_occt::OcctKernel;

use crate::brep::BRepSolid;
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

/// A bridged intermediate OCCT solid, released when it goes out of scope (R04).
///
/// Created only by [`AutoKernel::bridge_to_occt`]. The OCCT handle is an implementation detail of
/// the operation that ordered the bridge; `Drop` releases it through
/// [`OcctKernel::release_handle`], so the intermediate cannot outlive the operation on any path
/// (`?` early return, ordinary error, panic unwind).
///
/// The feature result stays valid after the input is released: OCCT `TopoDS_Shape` values are
/// reference-counted handles, so a result keeps every sub-shape it references alive. The R04 tests
/// read the result volume after the release to prove that on the real backend.
struct BridgedHandle<'kernel> {
    occt: &'kernel OcctKernel,
    handle: u64,
}

impl BridgedHandle<'_> {
    /// The OCCT handle of the bridged body (valid only while this guard is alive).
    fn handle(&self) -> u64 {
        self.handle
    }
}

impl Drop for BridgedHandle<'_> {
    fn drop(&mut self) {
        // `release_handle` is a no-op for an unknown handle, so a double drop can never turn
        // cleanup into a second panic.
        let _released = self.occt.release_handle(self.handle);
    }
}

/// A boolean operand: a caller-owned OCCT handle (never released) or a bridge intermediate that
/// must be released when the boolean ends (R04).
enum BooleanOperand<'kernel> {
    /// The handle belongs to the caller's `AutoKernel` namespace: `boolean_op` must not release it.
    Owned(u64),
    /// An intermediate created by the one-way bridge: released when the guard drops.
    Bridged(BridgedHandle<'kernel>),
}

impl BooleanOperand<'_> {
    fn handle(&self) -> u64 {
        match self {
            Self::Owned(handle) => *handle,
            Self::Bridged(bridged) => bridged.handle(),
        }
    }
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
    /// D-023/D17: per-handle degradation warnings produced by a feature call.
    ///
    /// The trait returns `Some(SelfHealingWarningContract)` out of band, but the snapshot for the
    /// resulting handle is built later (and, for OCCT-owned handles, by a backend that never sees
    /// the warning). This table is the router's memory of "this handle is a degraded result": it
    /// is read only by [`GeometryKernelTrait::export_snapshot`] while composing that handle's
    /// snapshot. It is **not** a public accessor and it never changes routing (contract D10 v3
    /// invariant 4); a handle that had no warning is absent, and an old entry is overwritten by a
    /// later feature applied on top of the same handle id only if that feature itself warns.
    warnings: Mutex<HashMap<u64, SelfHealingWarningContract>>,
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
            warnings: Mutex::new(HashMap::new()),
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

    /// Number of live solids in the OCCT backend's handle table.
    ///
    /// Diagnostic accessor only (contract D10 keeps both tables private). The R04 tests use it to
    /// prove that `n` OCCT-first features on an analytic base leave exactly `n` live OCCT solids —
    /// their results — and not `n` results plus `n` leaked bridge intermediates.
    pub fn occt_live_handles(&self) -> usize {
        self.occt.handle_count()
    }

    /// **Product STEP import entry (WP-D5 / M04–M05):** reads the payload with the **OCCT** reader
    /// and returns an OCCT-owned handle.
    ///
    /// [`GeometryKernelTrait::read_step`] keeps the contract D16 #20 policy — analytic parser
    /// first, OCCT on failure/empty — because that trait method also serves the in-process
    /// analytic → OCCT bridge (D9). That policy is **not safe for third-party STEP files**, which
    /// this entry exists for: the analytic `StepPart21Parser` does not refuse what it only partly
    /// understands. It silently rebuilds an approximating analytic body — measured on the NIST
    /// AP242 samples of `docs/evidence/waves/WP-D5` the volume error is **+0.083 %** on
    /// `nist_ctc_01` and **+19.8 %** on `nist_ctc_04`, and the import result carried no
    /// `degraded` flag — and it panics (`step_parser.rs:182`, index out of bounds) on the valid
    /// AP242 payload `nist_stc_06`. Both are silent-wrong-body / crash defects for an import
    /// product entry, so the entry asks the authoritative reader instead of trusting the fast
    /// path. The trait method's semantics are untouched (contract D16 #20 unchanged, no v4 clause
    /// required); this is an additive entry point, not a reclassification of `read_step`.
    ///
    /// The returned handle is owned by the OCCT backend, so every downstream channel follows the
    /// owner (contract D16 #16). Empty / multi-solid / degenerate payloads are refused by the OCCT
    /// reader itself (`aether_kernel_occt::io::read_step`, contract D9/D11 guards) — never turned
    /// into a handle.
    pub fn read_step_occt(&self, bytes: &[u8]) -> Result<u64, String> {
        let handle = self.occt.read_step(bytes)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    /// Starts a request under a wall-clock `budget` (R03).
    ///
    /// The returned `BudgetedRequest` owns the completed-step ledger and the deadline. Each step
    /// closure receives the absolute deadline so it can call the matching deadline-aware method
    /// ([`Self::apply_fillet_with_deadline`], [`Self::apply_chamfer_with_deadline`],
    /// [`Self::apply_shell_with_deadline`], [`Self::boolean_op_with_deadline`]); every such method
    /// passes the deadline down to `OcctKernel`'s stage checks.
    ///
    /// On a step failure — or when the budget runs out — the ledger keeps the handles of the steps
    /// that already completed and carries the explicit reason; it never turns the request into a
    /// bare `Err` that discards completed work (R02).
    pub fn request(&self, budget: RequestBudget) -> BudgetedRequest {
        BudgetedRequest::new(budget)
    }

    // ---- request-budget entry points (R03) ----------------------------------

    /// [`GeometryKernelTrait::boolean_op`] with a request wall-clock `deadline` (R03).
    pub fn boolean_op_with_deadline(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        self.boolean_op_impl(
            base_handle,
            tool_handle,
            op,
            feature_tag,
            deadline.or_else(crate::brep::request_deadline),
        )
    }

    /// [`GeometryKernelTrait::apply_fillet`] with a request wall-clock `deadline` (R03).
    pub fn apply_fillet_with_deadline(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        self.apply_fillet_impl(
            base_handle,
            selector,
            radius_mm,
            feature_tag,
            deadline.or_else(crate::brep::request_deadline),
        )
    }

    /// [`GeometryKernelTrait::apply_chamfer`] with a request wall-clock `deadline` (R03).
    pub fn apply_chamfer_with_deadline(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        self.apply_chamfer_impl(
            base_handle,
            selector,
            distance_mm,
            feature_tag,
            deadline.or_else(crate::brep::request_deadline),
        )
    }

    /// [`GeometryKernelTrait::apply_shell`] with a request wall-clock `deadline` (R03).
    pub fn apply_shell_with_deadline(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        self.apply_shell_impl(
            base_handle,
            open_faces,
            thickness_mm,
            feature_tag,
            deadline.or_else(crate::brep::request_deadline),
        )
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

    fn warning_log(&self) -> MutexGuard<'_, HashMap<u64, SelfHealingWarningContract>> {
        self.warnings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remembers the degradation warning a feature produced for `handle` (D-023 / contract D17).
    ///
    /// Only called from the feature paths that *return* a warning channel (`apply_fillet`); a
    /// `None` warning is a clean success and leaves no entry, so a stale warning can never be
    /// inherited by a later handle (handles are never reused: `next_id` is monotonic).
    fn record_feature_warning(&self, handle: u64, warning: Option<&SelfHealingWarningContract>) {
        match warning {
            Some(warning) => {
                self.warning_log().insert(handle, warning.clone());
            }
            None => {
                self.warning_log().remove(&handle);
            }
        }
    }

    /// The warning recorded for `handle`, if its producing feature reported a degradation.
    fn warning_of(&self, handle: u64) -> Option<SelfHealingWarningContract> {
        self.warning_log().get(&handle).cloned()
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
    ///
    /// Returns a [`BridgedHandle`]: the intermediate OCCT solid is released when the guard drops
    /// (R04). `deadline` is checked before the bridge pays for a STEP write/read (R03), and the
    /// STEP reader itself is deadline-aware.
    fn bridge_to_occt<'kernel>(
        &'kernel self,
        analytic_handle: u64,
        context: &str,
        deadline: Option<Instant>,
    ) -> Result<BridgedHandle<'kernel>, String> {
        // R03: refuse to start a bridge whose request budget is already spent.
        check_deadline(deadline, context, "the analytic -> OCCT STEP bridge")?;
        let step_bytes = self
            .analytic
            .write_step(analytic_handle)
            .map_err(|error| format!("{context}: the analytic -> OCCT bridge failed while writing STEP: {error}"))?;
        let handle = self
            .occt
            .read_step_with_deadline(&step_bytes, deadline)
            .map_err(|error| format!("{context}: the analytic -> OCCT bridge failed while reading STEP: {error}"))?;
        Ok(BridgedHandle {
            occt: &self.occt,
            handle,
        })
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
        deadline: Option<Instant>,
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
        // R04: both bridged operands are released when these guards drop, whichever `?` fires.
        let occt_base = self.bridge_to_occt(base_analytic, "boolean_op", deadline)?;
        let occt_tool = self.bridge_to_occt(tool_analytic, "boolean_op", deadline)?;
        let result = self
            .occt
            .boolean_op_with_deadline(occt_base.handle(), occt_tool.handle(), op, feature_tag, deadline)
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
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        // R04: an analytic operand is bridged and released when the boolean ends; a caller-owned
        // OCCT operand is never released by this method.
        let occt_base = match base_ref {
            BackendRef::Occt(handle) => BooleanOperand::Owned(handle),
            BackendRef::Analytic(handle) => {
                self.record(
                    "boolean_op",
                    BackendKind::Analytic,
                    BackendKind::Occt,
                    FallbackReason::Unsupported,
                );
                BooleanOperand::Bridged(self.bridge_to_occt(handle, "boolean_op", deadline)?)
            }
        };
        let occt_tool = match tool_ref {
            BackendRef::Occt(handle) => BooleanOperand::Owned(handle),
            BackendRef::Analytic(handle) => {
                self.record(
                    "boolean_op",
                    BackendKind::Analytic,
                    BackendKind::Occt,
                    FallbackReason::Unsupported,
                );
                BooleanOperand::Bridged(self.bridge_to_occt(handle, "boolean_op", deadline)?)
            }
        };
        let result = self
            .occt
            .boolean_op_with_deadline(occt_base.handle(), occt_tool.handle(), op, feature_tag, deadline)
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

    // ---- request-budget internals (R03) -------------------------------------
    //
    // These are the trait bodies with one extra parameter: a caller's absolute request deadline.
    // The trait methods below delegate with `None` (unchanged product semantics); the public
    // `*_with_deadline` methods hand the deadline of a `BudgetedRequest` step in.

    /// WP-K11 (M20): N-ary subtract over the ownership-routing kernel.
    ///
    /// Inherent (not a trait member: the contract is frozen). When the base and every tool are
    /// analytic-owned, the pure-Rust kernel folds the whole pattern into its exact B-Rep and
    /// tessellates once; any other ownership mix (or a failed fold) keeps the historical sequence
    /// of `boolean_op` calls, so routing/fallback records and results are unchanged there.
    ///
    /// `WP-18.4` adds the mirror image for the OCCT-owned family: base and **every** tool owned by
    /// `OcctKernel` go through `aether_kernel_occt::features::boolean_subtract_many`, i.e. one
    /// `BOPAlgo` pass for the whole pattern instead of one builder run per tool (`WP-K11` §5.3
    /// recorded that gap). A failed batch (operand duplicate, split body, invalid result) falls back
    /// to the same per-tool sequence, so this path can only be faster or equally correct.
    pub fn boolean_subtract_many(
        &self,
        base_handle: u64,
        tool_handles: &[u64],
        feature_tag: &str,
    ) -> Result<u64, String> {
        if tool_handles.is_empty() {
            return Ok(base_handle);
        }
        if let BackendRef::Analytic(analytic_base) = self.resolve(base_handle)? {
            let mut analytic_tools = Vec::with_capacity(tool_handles.len());
            let mut all_analytic = true;
            for &tool_handle in tool_handles {
                match self.resolve(tool_handle)? {
                    BackendRef::Analytic(handle) => analytic_tools.push(handle),
                    BackendRef::Occt(_) => {
                        all_analytic = false;
                        break;
                    }
                }
            }
            if all_analytic {
                let base_volume = self.volume_of(base_handle)?;
                if let Ok(result) = self
                    .analytic
                    .boolean_subtract_many(analytic_base, &analytic_tools, feature_tag)
                {
                    return Ok(self.alloc(BackendRef::Analytic(result), base_volume));
                }
            }
        }
        // WP-18.4: the OCCT-owned counterpart — one batched BOPAlgo pass for the whole pattern.
        if let BackendRef::Occt(occt_base) = self.resolve(base_handle)? {
            let mut occt_tools = Vec::with_capacity(tool_handles.len());
            let mut all_occt = true;
            for &tool_handle in tool_handles {
                match self.resolve(tool_handle)? {
                    BackendRef::Occt(handle) => occt_tools.push(handle),
                    BackendRef::Analytic(_) => {
                        all_occt = false;
                        break;
                    }
                }
            }
            if all_occt {
                let base_volume = self.volume_of(base_handle)?;
                if let Ok(result) = aether_kernel_occt::features::boolean_subtract_many(
                    &self.occt,
                    occt_base,
                    &occt_tools,
                    crate::brep::request_deadline(),
                ) {
                    return Ok(self.alloc(BackendRef::Occt(result), base_volume));
                }
            }
        }
        let mut handle = base_handle;
        for &tool_handle in tool_handles {
            handle = self.boolean_op(handle, tool_handle, ConstructiveOpKind::BooleanSubtract, feature_tag)?;
        }
        Ok(handle)
    }

    fn boolean_op_impl(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
        deadline: Option<Instant>,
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

        // R03: BOPAlgo on two real bodies is a long stage; refuse it when the request is over budget.
        check_deadline(deadline, "boolean_op", "the boolean operation")?;

        let base_volume = self.volume_of(base_handle)?;
        match (base_ref, tool_ref) {
            (BackendRef::Analytic(base_analytic), BackendRef::Analytic(tool_analytic)) => {
                self.boolean_both_analytic(base_analytic, tool_analytic, op, feature_tag, base_volume, deadline)
            }
            (base_ref, tool_ref) => self.boolean_with_occt(base_ref, tool_ref, op, feature_tag, base_volume, deadline),
        }
    }

    fn apply_fillet_impl(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            // R2: an OCCT-owned base that fails is a failure. The analytic backend cannot replay an
            // OCCT feature result, and the bridge is one-way (contract D9).
            //
            // D-023: the OCCT backend's warning channel is **not** discarded. WP-K4's per-edge
            // feasibility precheck reports a partially feasible request through exactly this
            // channel (the frozen trait signature has no other non-`Err` slot); swallowing it
            // would turn "some selected edges were skipped" into a silent full success, which is
            // the LIE D17 forbids.
            BackendRef::Occt(base_occt) => {
                let (result, warning) =
                    self.occt
                        .apply_fillet_with_deadline(base_occt, selector, radius_mm, feature_tag, deadline)?;
                let handle = self.alloc(BackendRef::Occt(result), base_volume);
                self.record_feature_warning(handle, warning.as_ref());
                Ok((handle, warning))
            }
            BackendRef::Analytic(base_analytic) => {
                // Contract D16 #11: OCCT is the designated primary backend for a true rolling-ball
                // fillet, so the analytic base is materialised on OCCT as part of the primary route
                // (not a fallback: a clean fillet records nothing).
                //
                // R04: `bridged` releases the intermediate when it drops; the result does not depend
                // on the input staying alive (OCCT shapes are reference-counted).
                let bridged = self.bridge_to_occt(base_analytic, "apply_fillet", deadline)?;
                match self
                    .occt
                    .apply_fillet_with_deadline(bridged.handle(), selector, radius_mm, feature_tag, deadline)
                {
                    Ok((result, warning)) => {
                        // Contract D15.1 (as corrected by the v3.4 appendix / D-024): a clean OCCT
                        // success carries no warning, but a **partially feasible** request does.
                        // The warning travels with the handle instead of being dropped.
                        drop(bridged);
                        let handle = self.alloc(BackendRef::Occt(result), base_volume);
                        self.record_feature_warning(handle, warning.as_ref());
                        Ok((handle, warning))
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
                                "apply_fillet: the analytic fallback changed nothing (empty selection or no                                  machinable edge); refusing to report it as a successful fillet (contract D15.5)"
                                    .to_string(),
                            );
                        }
                        let handle = self.alloc(BackendRef::Analytic(result), base_volume);
                        self.record_feature_warning(handle, warning.as_ref());
                        Ok((handle, warning))
                    }
                }
            }
        }
    }

    fn apply_chamfer_impl(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Occt(base_occt) => {
                let result =
                    self.occt
                        .apply_chamfer_with_deadline(base_occt, selector, distance_mm, feature_tag, deadline)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
            BackendRef::Analytic(base_analytic) => {
                let bridged = self.bridge_to_occt(base_analytic, "apply_chamfer", deadline)?;
                // Contract D15.4 / D16 #12: the analytic chamfer silently clamps an over-large
                // distance (`min(max_safe * 0.95)`) and cannot report it (`Result<u64, String>` has
                // no warning channel), so falling back would be a silent degradation. The OCCT
                // error is passed through untouched.
                let result = self.occt.apply_chamfer_with_deadline(
                    bridged.handle(),
                    selector,
                    distance_mm,
                    feature_tag,
                    deadline,
                )?;
                drop(bridged);
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
        }
    }
    fn apply_shell_impl(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        feature_tag: &str,
        deadline: Option<Instant>,
    ) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Occt(base_occt) => {
                let result =
                    self.occt
                        .apply_shell_with_deadline(base_occt, open_faces, thickness_mm, feature_tag, deadline)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
            BackendRef::Analytic(base_analytic) => {
                // R04: the bridge intermediate is released when `bridged` drops, on every path.
                let bridged = self.bridge_to_occt(base_analytic, "apply_shell", deadline)?;
                match self.occt.apply_shell_with_deadline(
                    bridged.handle(),
                    open_faces,
                    thickness_mm,
                    feature_tag,
                    deadline,
                ) {
                    Ok(result) => {
                        drop(bridged);
                        Ok(self.alloc(BackendRef::Occt(result), base_volume))
                    }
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
                                "apply_shell: the analytic fallback changed nothing (empty selection or a                                  collapsed offset); refusing to report it as a successful shell (contract D15.5)"
                                    .to_string(),
                            );
                        }
                        Ok(self.alloc(BackendRef::Analytic(result), base_volume))
                    }
                }
            }
        }
    }
}

impl GeometryKernelTrait for AutoKernel {
    // ---- row 1-2: analytic first, OCCT only when the analytic backend errors ----------

    fn create_box(&self, dx: f64, dy: f64, dz: f64, feature_tag: &str) -> Result<u64, String> {
        match self.analytic.create_box(dx, dy, dz, feature_tag) {
            Ok(handle) => Ok(self.alloc(BackendRef::Analytic(handle), 0.0)),
            Err(analytic_error) => {
                // S15/WP-S7: a validation refusal is not a backend-capability gap. Retrying on
                // OCCT cannot turn a non-positive extent into a valid solid, and before this guard
                // the retry *succeeded* on OCCT (`box(dx = -10)` -> 200 with volume +1000), which
                // masked the analytic refusal entirely. Return the refusal; no fallback is recorded
                // because no fallback was attempted.
                if crate::tessellator::is_invalid_argument(&analytic_error) {
                    return Err(crate::tessellator::invalid_argument_reason(&analytic_error));
                }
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
                // S15/WP-S7: same rule as `create_box` — a validation refusal must not be retried
                // on OCCT, or the OCCT backend's own convention (it accepts a signed height) would
                // turn the refusal into a successful, differently-shaped body.
                if crate::tessellator::is_invalid_argument(&analytic_error) {
                    return Err(crate::tessellator::invalid_argument_reason(&analytic_error));
                }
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

    // ---- Contract v3.5 (D18): surface primitives, OCCT-first in the product build (WP-K7) ----
    //
    // Lead review P3-1 (D-034): the product default build is OCCT (contract v3.4 D14 / WP-K5), so
    // the closed surface primitives must be true `MANIFOLD_SOLID_BREP` bodies there — the analytic
    // backend's sphere/apex-cone can only be delivered as a faceted (honestly degraded) body, and
    // that delivery is reserved for the pure-analytic build (`HybridGeometryKernel` directly,
    // i.e. `--no-default-features`), where `AutoKernel` does not even exist.
    //
    // These are no-operand constructors: there is no handle whose ownership could decide routing
    // (D16), so the product policy is the routing rule. OCCT is authoritative; the analytic
    // fallback is deliberately NOT taken here, because a silent downgrade to a faceted sphere
    // would make the product's representation depend on an OCCT failure. Parameter validation is
    // repeated by the OCCT backend before the FFI boundary, so an illegal request is still an
    // explicit `Err` and cannot abort the process.

    fn sphere_solid(&self, radius: f64, center: [f64; 3], feature_tag: &str) -> Result<u64, String> {
        let handle = self.occt.sphere_solid(radius, center, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    fn cone_solid(
        &self,
        r1: f64,
        r2: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String> {
        let handle = self.occt.cone_solid(r1, r2, height, center, axis, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    fn torus_solid(
        &self,
        major_radius: f64,
        minor_radius: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String> {
        let handle = self
            .occt
            .torus_solid(major_radius, minor_radius, center, axis, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    // ---- Contract v3.6 (D19): NURBS control-net input (WP-K8) ----------------
    //
    // NURBS patches are OCCT-only: there is no analytic representation for an arbitrary control
    // net, so the router hands the request straight to the OCCT backend. When the OCCT backend
    // cannot build the exact surface it returns `Err`; this router never degrades the request to a
    // faceted or sampled stand-in (contract D17 #3).
    fn nurbs_patch(
        &self,
        net: &aether_contracts::NurbsPatchInput<'_>,
        thickness_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let handle = self.occt.nurbs_patch(net, thickness_mm, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    fn nurbs_surface_solid(
        &self,
        net: &aether_contracts::NurbsPatchInput<'_>,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let handle = self.occt.nurbs_surface_solid(net, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    // ---- Contract v3.9 (D22): involute gears / helical sweeps / metric threads (WP-I8) ----
    //
    // True involute/helical geometry has no analytic representation in this crate (the analytic
    // kernel's `mechanical_features` gear is a faceted demo, not a true flank curve), so the
    // router hands these requests straight to the OCCT backend. When OCCT cannot build the true
    // B-Rep it returns `Err`; this router never substitutes a faceted approximation and never
    // turns a failed thread into a plain cylinder (contract D17 #3, register S3).
    fn involute_gear_solid(&self, spec: &aether_contracts::InvoluteGearSpec, feature_tag: &str) -> Result<u64, String> {
        let handle = self.occt.involute_gear_solid(spec, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    fn helical_solid(&self, spec: &aether_contracts::HelicalSweepSpec, feature_tag: &str) -> Result<u64, String> {
        let handle = self.occt.helical_solid(spec, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
    }

    fn metric_thread_solid(&self, spec: &aether_contracts::MetricThreadSpec, feature_tag: &str) -> Result<u64, String> {
        let handle = self.occt.metric_thread_solid(spec, feature_tag)?;
        Ok(self.alloc(BackendRef::Occt(handle), 0.0))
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
        self.boolean_op_impl(
            base_handle,
            tool_handle,
            op,
            feature_tag,
            crate::brep::request_deadline(),
        )
    }

    // ---- row 11: apply_fillet — OCCT first, analytic self-healing as a recorded fallback ----

    fn apply_fillet(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        self.apply_fillet_impl(
            base_handle,
            selector,
            radius_mm,
            feature_tag,
            crate::brep::request_deadline(),
        )
    }

    // ---- row 12: apply_chamfer — OCCT first, deliberately no fallback ----------------

    fn apply_chamfer(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        self.apply_chamfer_impl(
            base_handle,
            selector,
            distance_mm,
            feature_tag,
            crate::brep::request_deadline(),
        )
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

    // ---- WP-K9 / R24: tolerance system (contract v3.7 D20) -------------------------------
    //
    // Both members follow the handle's backend ownership (D16 R1): a tolerance report describes
    // the geometry it belongs to, and sewing operates on that geometry. No bridge is created and
    // no `FallbackRecord` is written — the operation does not exchange geometry between backends.

    fn tolerance_report(&self, handle: u64) -> Result<aether_contracts::ToleranceReportContract, String> {
        match *self
            .handles()
            .get(&handle)
            .ok_or_else(|| format!("Invalid solid handle {handle}"))?
        {
            BackendRef::Analytic(inner) => GeometryKernelTrait::tolerance_report(&self.analytic, inner),
            BackendRef::Occt(inner) => GeometryKernelTrait::tolerance_report(&self.occt, inner),
        }
    }

    fn sew_solid(
        &self,
        handle: u64,
        target_tolerance_mm: f64,
    ) -> Result<(u64, aether_contracts::SewReportContract), String> {
        let reference = self.resolve(handle)?;
        let volume = self.volume_of(handle)?;
        match reference {
            BackendRef::Analytic(inner) => {
                let (result, report) = GeometryKernelTrait::sew_solid(&self.analytic, inner, target_tolerance_mm)?;
                Ok((self.alloc(BackendRef::Analytic(result), volume), report))
            }
            BackendRef::Occt(inner) => {
                let (result, report) = GeometryKernelTrait::sew_solid(&self.occt, inner, target_tolerance_mm)?;
                Ok((self.alloc(BackendRef::Occt(result), volume), report))
            }
        }
    }

    // ---- contract v3.2 #21/#22: rotate/scale also follow the base handle (R1) -----------
    //
    // A transform does not exchange geometry, so the result keeps the base's backend ownership
    // and no bridge / fallback record is produced: an OCCT handle stays on OCCT (never replayed
    // on the analytic backend) and an analytic handle stays analytic.

    fn rotate_solid(&self, base_handle: u64, axis: [f64; 3], angle_deg: f64, feature_tag: &str) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Analytic(base_analytic) => {
                let result = self
                    .analytic
                    .rotate_solid(base_analytic, axis, angle_deg, feature_tag)?;
                Ok(self.alloc(BackendRef::Analytic(result), base_volume))
            }
            BackendRef::Occt(base_occt) => {
                let result = self.occt.rotate_solid(base_occt, axis, angle_deg, feature_tag)?;
                Ok(self.alloc(BackendRef::Occt(result), base_volume))
            }
        }
    }

    fn scale_solid(&self, base_handle: u64, factor: f64, feature_tag: &str) -> Result<u64, String> {
        let base_ref = self.resolve(base_handle)?;
        let base_volume = self.volume_of(base_handle)?;
        match base_ref {
            BackendRef::Analytic(base_analytic) => {
                let result = self.analytic.scale_solid(base_analytic, factor, feature_tag)?;
                Ok(self.alloc(BackendRef::Analytic(result), base_volume))
            }
            BackendRef::Occt(base_occt) => {
                let result = self.occt.scale_solid(base_occt, factor, feature_tag)?;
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
        self.apply_shell_impl(
            base_handle,
            open_faces,
            thickness_mm,
            feature_tag,
            crate::brep::request_deadline(),
        )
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
                let mut snapshot = self
                    .analytic
                    .export_snapshot(analytic, step_index, feature_name, op_kind, span)?;
                // D-023: the analytic fallback may have produced a self-healing warning on this
                // handle; its own snapshot already reads the stored warning, but the router's
                // record is authoritative when both exist (they are the same value here).
                if let Some(warning) = self.warning_of(handle) {
                    snapshot.healing_warning = Some(warning);
                }
                Ok(snapshot)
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
                // D-023 / contract D17: the OCCT backend's result is an exact B-Rep
                // (`MANIFOLD_SOLID_BREP`), but a feature that skipped part of its selection is a
                // **degraded** success and must say so in the snapshot itself — not only in a log.
                // The warning channel is the only place the OCCT feature reports the reduced
                // selection, so the two are joined here.
                let warning = self.warning_of(handle);
                snapshot.healing_warning = warning.clone();
                snapshot.representation_honesty = Some(match &warning {
                    None => {
                        RepresentationHonesty::exact(RepresentationKind::ManifoldSolidBrep, AccuracyContract::exact())
                    }
                    Some(warning) => {
                        let reason = format!(
                            "the {} result is degraded: requested {} mm, applied {} mm (measured); {}",
                            warning.feature_name, warning.requested_value_mm, warning.fallback_value_mm, warning.reason
                        );
                        RepresentationHonesty::degraded(
                            RepresentationKind::ManifoldSolidBrep,
                            AccuracyContract::exact(),
                            reason,
                        )
                        .unwrap_or_else(|_| {
                            RepresentationHonesty::exact(
                                RepresentationKind::ManifoldSolidBrep,
                                AccuracyContract::exact(),
                            )
                        })
                    }
                });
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

// ============================================================================
// Contract v3 D10 clarification — `AutoKernel`'s read-only diagnostic surface
// ============================================================================

/// The **only** sanctioned way to look into the private handle map (contract D10 v3).
///
/// The v3 clarification allows exactly three `&self` diagnostics and freezes four invariants:
///
/// 1. **Read-only** — none of the three inserts/removes/rewrites a handle, the `next_id` counter,
///    the recorded pre-operation volumes or the fallback log, and none appends a [`FallbackRecord`].
/// 2. **Scoped analytic reads** — `with_analytic_solid` runs the closure while it holds the
///    analytic table entry (an `Arc<StoredSolidState>` clone, so no kernel lock stays held while
///    user code runs); the closure cannot leak a borrow because the generic `R` has no lifetime
///    tie to the argument.
/// 3. **Never approximate an OCCT handle** — an OCCT-owned handle has no analytic representation
///    (the bridge is one-way, contract D9), so it answers `None` and the closure does **not** run.
///    `None` means "this handle has no analytic representation", not "empty geometry".
/// 4. **`&self` only** — `AutoKernel` grows no other public accessor that exposes the handle map.
///    [`AutoKernel::occt_live_handles`] returns a **count**, never a handle, and exists only so the
///    R04 tests can pin bridge convergence; it does not expose the map.
///
/// The concrete instantiations are fixed by the contract: `Backend = BackendKind`,
/// `FallbackRecord = FallbackRecord` (contract D2) and `AnalyticSolid = BRepSolid`.
impl KernelReadOnlyDiagnostics for AutoKernel {
    type Backend = crate::auto_kernel::BackendKind;
    type FallbackRecord = crate::auto_kernel::FallbackRecord;
    type AnalyticSolid = BRepSolid;

    fn fallbacks(&self) -> Vec<Self::FallbackRecord> {
        // Inherent method, not this trait method (would recurse).
        AutoKernel::fallbacks(self)
    }

    fn backend_of(&self, handle: u64) -> Option<Self::Backend> {
        AutoKernel::backend_of(self, handle)
    }

    fn with_analytic_solid<R>(&self, handle: u64, f: impl FnOnce(&Self::AnalyticSolid) -> R) -> Option<R> {
        // D10 v3 invariant 1: a read of the private map, no allocation and no routing side effect.
        let reference = *self.handles().get(&handle)?;
        match reference {
            // D10 v3 invariant 3: an OCCT-owned handle must answer `None` *without running `f`*.
            BackendRef::Occt(_) => None,
            // `get_solid` hands back an `Arc<StoredSolidState>` clone, so the reference handed to
            // `f` cannot outlive the closure (invariant 2) and no kernel lock is held across `f`.
            BackendRef::Analytic(analytic) => {
                let state = self.analytic.get_solid(analytic).ok()?;
                Some(f(&state.solid))
            }
        }
    }
}
