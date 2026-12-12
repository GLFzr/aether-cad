//! Contract v3 addenda (WP0.1) — machine-checkable form of `T15.0b_contract.md` §「Contract v3」.
//!
//! The normative prose lives in `docs/evidence/T15.0b_contract.md`; this module pins the same
//! three clauses as data and as pure decision helpers so that a test fails when a future change
//! drifts away from the frozen wording:
//!
//! | clause | what is frozen here | validation tests (`tests/contract_v3.rs`) |
//! |---|---|---|
//! | **D7.7 (v3 revision)** | [`edge_parallel`]: a non-straight edge is `Ok(false)`, a zero-length edge is still `Err` | `edge_parallel_curved_edge_is_false_not_error`, `edge_parallel_degenerate_edge_still_errs`, `edge_parallel_straight_edge_uses_bidirectional_tolerance` |
//! | **D10 (v3 clarification)** | [`diagnostics`]: the read-only diagnostic accessor surface (`fallbacks` / `backend_of` / `with_analytic_solid`) and its invariants | `read_only_diagnostic_accessors_do_not_change_kernel_state`, `analytic_accessor_is_scoped_and_refuses_occt_handles` |
//! | **D17 (new)** | [`honesty`]: [`RepresentationHonesty`] with `representation / degraded / degraded_reason / accuracy / schema` and its validation rules | `representation_honesty_requires_reason_when_degraded`, `representation_honesty_rejects_reason_without_degradation`, `faceted_representation_must_be_marked_degraded`, `accuracy_kind_value_and_unit_are_cross_validated`, `accuracy_percent_is_bounded_to_0_100`, `schema_must_match_step_file_schema`, `in_memory_result_must_not_claim_a_schema`, `representation_honesty_json_carries_the_five_contract_fields` |
//!
//! These types are **additive**: none of D1–D16 changes meaning because of this module. The v3
//! clause that supersedes an earlier sentence says so explicitly (`D7.7`'s `EdgeParallel` half;
//! its `NormalParallel` half is untouched).
//!
//! Scope note: this WP owns the *contract*, not the implementation. `EdgeParallel` in
//! `aether-kernel-occt` still returns `Err` on a curved edge and `AutoKernel` does not implement
//! [`diagnostics::KernelReadOnlyDiagnostics`] yet; wiring both backends to these helpers is
//! WP-K1 / WP-K3 work (see `docs/evidence/waves/WP0.1/REPORT.md` §5).

// ============================================================================
// D7.7 (v3 revision) — `EdgeParallel` on non-straight edges
// ============================================================================

pub mod edge_parallel {
    use serde::{Deserialize, Serialize};

    /// D7.7 (v3) revision: the three geometric classes `EdgeParallel` has to distinguish.
    ///
    /// The revision exists because the v2 wording made every curved edge an `Err`, and one closed
    /// circular edge therefore aborted a whole selector query (`register.json` R05). "Is this edge a
    /// straight line parallel to `axis`?" is **decidable** for a valid curved edge — the answer is
    /// `false` — so only *invalid* (zero-length) edges keep the `Err` escape hatch.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum EdgeStraightness {
        /// A straight segment: it has exactly one direction.
        Straight,
        /// A valid curved edge (circular arc, spline, seam): it has no single direction, so it is
        /// definitely **not** a straight line parallel to any axis.
        NonStraight,
        /// A zero-length / degenerate edge: its direction is undefined *and* the geometry is invalid.
        Degenerate,
    }

    /// D7.7 (v3) errors. Only the degenerate class produces one; the curved class is a plain
    /// `Ok(false)`.
    #[derive(Debug, Clone, PartialEq)]
    pub enum EdgeParallelContractError {
        /// The edge has zero length (or a zero tangent), so "parallel" is undefined. **Not**
        /// `Ok(false)`: silently dropping an invalid edge would hide a modelling defect.
        DegenerateEdge,
        /// The undirected angle passed by the caller is not a finite value in `[0, 180]` degrees.
        AngleOutOfRange { bidirectional_angle_deg: f64 },
        /// The angle tolerance is not a finite value in `[0, 90]` degrees.
        ToleranceOutOfRange { angle_tol_deg: f64 },
    }

    impl std::fmt::Display for EdgeParallelContractError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::DegenerateEdge => write!(
                    f,
                    "EdgeParallel: the edge is degenerate (zero length), so its direction is undefined \
                 (contract D7.7/v3); the selector must not silently drop it"
                ),
                Self::AngleOutOfRange {
                    bidirectional_angle_deg,
                } => write!(
                    f,
                    "EdgeParallel: the edge/axis angle {bidirectional_angle_deg} deg is not a finite value in [0, 180]"
                ),
                Self::ToleranceOutOfRange { angle_tol_deg } => write!(
                    f,
                    "EdgeParallel: the angle tolerance {angle_tol_deg} deg is not a finite value in [0, 90]"
                ),
            }
        }
    }

    impl std::error::Error for EdgeParallelContractError {}

    /// D7.7 (v3) decision rule for one edge, both backends must agree with this table:
    ///
    /// | `straightness` | result |
    /// |---|---|
    /// | [`EdgeStraightness::Straight`] | `Ok(angle <= angle_tol_deg)` |
    /// | [`EdgeStraightness::NonStraight`] | `Ok(false)` — never `Err` (the v2 text is superseded) |
    /// | [`EdgeStraightness::Degenerate`] | `Err(EdgeParallelContractError::DegenerateEdge)` |
    ///
    /// `bidirectional_angle_deg` is the **undirected** angle between the edge direction and `axis` in
    /// degrees, in `[0, 180]`; both backends compare edges bidirectionally (D7.7), so `170 deg` is
    /// reduced to `10 deg` before the tolerance test. `angle_tol_deg` is in `[0, 90]`.
    ///
    /// The angle arguments are only inspected for [`EdgeStraightness::Straight`]: a curved edge has no
    /// single direction, so a caller-supplied angle is meaningless and does not turn the `Ok(false)`
    /// into an `Err`.
    pub fn evaluate_edge_parallel(
        straightness: EdgeStraightness,
        bidirectional_angle_deg: f64,
        angle_tol_deg: f64,
    ) -> Result<bool, EdgeParallelContractError> {
        if straightness == EdgeStraightness::Degenerate {
            return Err(EdgeParallelContractError::DegenerateEdge);
        }
        if straightness == EdgeStraightness::NonStraight {
            return Ok(false);
        }
        if !bidirectional_angle_deg.is_finite() || !(0.0..=180.0).contains(&bidirectional_angle_deg) {
            return Err(EdgeParallelContractError::AngleOutOfRange {
                bidirectional_angle_deg,
            });
        }
        if !angle_tol_deg.is_finite() || !(0.0..=90.0).contains(&angle_tol_deg) {
            return Err(EdgeParallelContractError::ToleranceOutOfRange { angle_tol_deg });
        }
        let undirected = if bidirectional_angle_deg > 90.0 {
            180.0 - bidirectional_angle_deg
        } else {
            bidirectional_angle_deg
        };
        Ok(undirected <= angle_tol_deg)
    }
}

// ============================================================================
// D10 (v3 clarification) — read-only diagnostic accessors on `AutoKernel`
// ============================================================================

pub mod diagnostics {

    /// D10 (v3): the read-only diagnostic accessor surface `AutoKernel` must expose.
    ///
    /// D10 keeps the handle map private and keeps `AutoKernel` as the only handle allocator. The v3
    /// clarification adds the *only* sanctioned way to look into that map without changing routing:
    /// six analytic-only channels (IGES / HLR / section / continuity / curvature / SDF) need the
    /// analytic B-Rep of a handle, and re-routing or re-allocating for a read would be a routing bug
    /// (`FEASIBILITY_AUDIT.md` §C5; the six-channel acceptance is WP-K5's
    /// `six_channels_available_in_occt_mode`).
    ///
    /// # Invariants (violating any one of them is a contract breach)
    ///
    /// 1. **Read-only.** No accessor may insert, remove or rewrite entries of the handle map, the
    ///    `next_id` counter, the recorded pre-operation volumes or the fallback log; none may append a
    ///    [`FallbackRecord`](Self::FallbackRecord). Calling an accessor twice with the same input
    ///    returns the same answer (the fallback log itself is append-only elsewhere).
    /// 2. **Scoped analytic reads.** [`Self::with_analytic_solid`] hands the analytic solid to a
    ///    closure that runs while the kernel's lock is held; the reference cannot escape the closure
    ///    (the generic return type `R` cannot borrow from the argument) and the closure must not call
    ///    back into any writing method of the same kernel (that would self-deadlock).
    /// 3. **Never approximate an OCCT handle.** A handle owned by the OCCT backend has no analytic
    ///    representation (the bridge is one-way, D9), so it must answer `None` and the closure must
    ///    **not** run. `None` means "this handle has no analytic representation"; it must not be read
    ///    as "empty geometry", and it must never be replaced by a re-parsed approximation.
    /// 4. **`&self` only.** These accessors take `&self`; `AutoKernel` must not grow any other public
    ///    accessor that exposes the handle map. Adding one requires a new contract clause (v4).
    ///
    /// # Implementation note
    ///
    /// `aether-contracts` is kernel-agnostic, so the associated types stay open here. The concrete
    /// instantiations in `aether-kernel` are `Backend = BackendKind`, `FallbackRecord =
    /// FallbackRecord` (D2) and `AnalyticSolid = BRepSolid`; wiring them is WP-K3. The
    /// implementation must not rename or re-type the three methods while doing so.
    pub trait KernelReadOnlyDiagnostics {
        /// Backend that owns a handle (`Analytic` / `Occt` in `aether-kernel`).
        type Backend: Copy + Eq;
        /// One recorded backend switch (contract D2 `FallbackRecord`).
        type FallbackRecord;
        /// The analytic B-Rep type handed to the scoped closure (`BRepSolid` in `aether-kernel`).
        type AnalyticSolid;

        /// Returns a copy of every backend switch recorded so far, in operation order.
        ///
        /// `Vec` (not a slice) because the log lives behind a lock (contract D2). Read-only: the log
        /// must be identical before and after the call.
        fn fallbacks(&self) -> Vec<Self::FallbackRecord>;

        /// Reports which backend owns `handle`, or `None` for an unknown handle.
        ///
        /// Diagnostic only: callers must not branch on it to decide geometry, and it must not
        /// allocate a handle or move ownership.
        fn backend_of(&self, handle: u64) -> Option<Self::Backend>;

        /// Runs `f` on the analytic B-Rep of `handle` and returns its result.
        ///
        /// `None` — and `f` **not called** — for an OCCT-owned or unknown handle. The reference is
        /// only valid inside the closure (invariant 2), so the closure must copy out whatever it
        /// needs and must not call back into the same kernel's writing methods.
        fn with_analytic_solid<R>(&self, handle: u64, f: impl FnOnce(&Self::AnalyticSolid) -> R) -> Option<R>;

        /// Runs `f` on the **drafting** B-Rep of `handle` and returns its result.
        ///
        /// WP-18.2 (contract v4.0) / register M17. This is a *different* question from
        /// [`Self::with_analytic_solid`]: that one asks "does this handle already have an analytic
        /// solid?" (and must answer `None` for an OCCT-owned handle, invariant 3 — unchanged); this
        /// one asks "what exact geometry can be drafted from it?".
        ///
        /// * An analytic-owned handle answers with its own analytic solid — the same value
        ///   [`Self::with_analytic_solid`] hands out.
        /// * An OCCT-owned handle answers with the exact B-Rep reconstructed from the **backend's
        ///   own lossless STEP payload** (`GeometryKernelTrait::write_step` → the drafting layer's
        ///   ISO 10303-21 reader). That is the backend's own exact surfaces and curves, not a
        ///   re-tessellation and not a bounding-box stand-in, so invariant 3 ("never replace it by a
        ///   re-parsed approximation") holds: the payload is exact, not an approximation.
        /// * A handle whose reconstruction fails (mesh-only body, a payload the reader cannot
        ///   rebuild, a volume that disagrees with the owning backend's metrics) is `Err` with that
        ///   reason. It must never be replaced by a `None`, and `f` must not run on geometry the
        ///   caller was not told about.
        ///
        /// Invariants 1, 2 and 4 apply unchanged: read-only, `&self`, and the closure must not call
        /// back into a writing method of the same kernel. The default implementation is `Err` so
        /// every existing backend keeps compiling.
        fn with_drafting_solid<R>(
            &self,
            _handle: u64,
            _f: impl FnOnce(&Self::AnalyticSolid) -> R,
        ) -> Result<R, String> {
            Err("with_drafting_solid: this kernel has no drafting B-Rep channel (contract v4.0 WP-18.2)".into())
        }
    }
}

// ============================================================================
// D17 (new) — representation honesty of every geometry result
// ============================================================================

pub mod honesty {
    use serde::{Deserialize, Serialize};

    /// D17: what a geometry result's representation **actually is** (never what was requested).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum RepresentationKind {
        /// Closed-form analytic B-Rep from the analytic kernel: exact for prismatic/revolved parts.
        AnalyticExact,
        /// Exact B-Rep serialised as ISO 10303-42 `MANIFOLD_SOLID_BREP` / `BREP_WITH_VOIDS`.
        ManifoldSolidBrep,
        /// Faceted B-Rep (`FACETED_BREP`): planar facets approximating curved surfaces. **Must**
        /// carry `degraded: true` plus a reason (WP-S2 acceptance `faceted_step_marks_degraded`).
        FacetedBrep,
        /// Triangle mesh only (rendering/visualisation); no B-Rep topology.
        TriangleMesh,
        /// The producer cannot name the representation. **Must** carry `degraded: true`.
        Unknown,
    }

    /// D17: unit of an [`AccuracyContract`] value.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AccuracyUnit {
        /// An absolute length in millimetres (e.g. max chord deviation of a tessellation).
        Millimeter,
        /// A relative error in percent, `0..=100` (e.g. relative volume error).
        Percent,
        /// No numeric bound: used only by the `Exact` / `Unknown` kinds.
        Dimensionless,
    }

    /// D17: how well a result approximates the requested geometry.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    pub enum AccuracyKind {
        /// Closed-form / exact: no numerical error is claimed.
        Exact,
        /// A bounded approximation; [`AccuracyContract::value`] and `unit` carry the bound.
        Approximate,
        /// Not quantified: the producer does not know the error bound. Never report this as `Exact`.
        Unknown,
    }

    /// D17: the accuracy field of [`RepresentationHonesty`], with an explicit unit.
    ///
    /// Cross-validation rules (enforced by [`RepresentationHonesty::validate`]):
    ///
    /// * `Exact`     → `value == None`, `unit == Dimensionless`
    /// * `Approximate` → `value == Some(v)` with finite `v >= 0`, `unit` is `Millimeter` (no upper
    ///   bound) or `Percent` (**`0..=100`**, a relative error cannot exceed 100 %)
    /// * `Unknown`   → `value == None`, `unit == Dimensionless`
    ///
    /// A percent bound above `100` is a contract violation (`HonestyViolation::AccuracyPercentOutOfRange`),
    /// not a very large error: it means the number is not a percentage at all.
    ///
    /// Use [`AccuracyContract::exact`], [`AccuracyContract::approximate`] and
    /// [`AccuracyContract::unknown`] to build valid values.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct AccuracyContract {
        /// Which of the three accuracy kinds this is.
        pub kind: AccuracyKind,
        /// Error bound in `unit`; present iff `kind == Approximate`.
        pub value: Option<f64>,
        /// Unit of `value`; `Dimensionless` iff `value` is `None`.
        pub unit: AccuracyUnit,
    }

    impl AccuracyContract {
        /// Exact result: no numerical error claimed.
        pub fn exact() -> Self {
            Self {
                kind: AccuracyKind::Exact,
                value: None,
                unit: AccuracyUnit::Dimensionless,
            }
        }

        /// Bounded approximation: `value` in `unit` (millimetres or percent).
        pub fn approximate(value: f64, unit: AccuracyUnit) -> Self {
            Self {
                kind: AccuracyKind::Approximate,
                value: Some(value),
                unit,
            }
        }

        /// Unquantified accuracy: the producer does not know the bound.
        pub fn unknown() -> Self {
            Self {
                kind: AccuracyKind::Unknown,
                value: None,
                unit: AccuracyUnit::Dimensionless,
            }
        }
    }

    /// D17: an ISO 10303-21 `FILE_SCHEMA` classification.
    ///
    /// The tag describes the schema the **serialised file really declares**; it is never a guess.
    /// `aether-contracts` does not depend on the kernel or on cadrum, so classification is a token
    /// match on the declared schema text (AP242 / AP214 / AP203), not a STEP semantic parse.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub enum StepSchema {
        /// `CONFIG_CONTROL_DESIGN` (AP203).
        Ap203,
        /// `AUTOMOTIVE_DESIGN` (AP214, what the OCCT/cadrum writer emits today; register D01).
        Ap214,
        /// Any AP242 schema (`AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF`, `...DIS`, `...IS`).
        Ap242,
        /// A schema string this crate does not classify; preserved **verbatim**.
        Other(String),
    }

    impl StepSchema {
        /// Classifies one `FILE_SCHEMA` declaration body (the text between the first pair of quotes).
        ///
        /// The match is case-insensitive on the declared text: anything containing `AP242` is AP242,
        /// `AP214`/`AUTOMOTIVE_DESIGN` is AP214, `AP203`/`CONFIG_CONTROL_DESIGN` is AP203, and
        /// everything else is preserved verbatim in [`StepSchema::Other`] so a future schema is
        /// reported honestly instead of being rounded to a wrong tag.
        pub fn from_schema_text(schema_text: &str) -> Self {
            let trimmed = schema_text.trim();
            let upper = trimmed.to_ascii_uppercase();
            if upper.contains("AP242") {
                StepSchema::Ap242
            } else if upper.contains("AP214") || upper.contains("AUTOMOTIVE_DESIGN") {
                StepSchema::Ap214
            } else if upper.contains("AP203") || upper.contains("CONFIG_CONTROL_DESIGN") {
                StepSchema::Ap203
            } else {
                StepSchema::Other(trimmed.to_string())
            }
        }

        /// Short stable name: `"AP203"`, `"AP214"`, `"AP242"`, or the verbatim other text.
        pub fn as_str(&self) -> &str {
            match self {
                StepSchema::Ap203 => "AP203",
                StepSchema::Ap214 => "AP214",
                StepSchema::Ap242 => "AP242",
                StepSchema::Other(text) => text,
            }
        }
    }

    /// D17: the five contract field names, in normative order.
    ///
    /// `RepresentationHonesty` always serialises all five keys (`null` for "not applicable"), so a
    /// consumer can never mistake a missing key for `degraded == false`.
    pub const REPRESENTATION_HONESTY_FIELDS: [&str; 5] =
        ["representation", "degraded", "degraded_reason", "accuracy", "schema"];

    /// D17: the field name the snapshot structures must adopt when they integrate this contract
    /// (WP-S2 / WP-S12). This WP deliberately does **not** add the field to
    /// [`ConstructiveStepSnapshot`](crate::ConstructiveStepSnapshot): 7 of its 8 struct literals
    /// live in other crates that this WP must not touch.
    pub const SNAPSHOT_HONESTY_FIELD: &str = "representation_honesty";

    /// D17: representation honesty of one geometry result — the five mandatory fields.
    ///
    /// | field | type | meaning |
    /// |---|---|---|
    /// | `representation` | [`RepresentationKind`] | what the result **is**, not what was requested |
    /// | `degraded` | `bool` | `true` iff the result is knowingly worse than requested |
    /// | `degraded_reason` | `Option<String>` | **required** (non-blank, with measured/target numbers) iff `degraded`; `None` otherwise |
    /// | `accuracy` | [`AccuracyContract`] | error bound **with its unit** |
    /// | `schema` | `Option<StepSchema>` | schema the serialised file really declares; `None` for in-memory results |
    ///
    /// Validation rules:
    ///
    /// 1. `degraded == true` → `degraded_reason` is `Some` and not blank. (enforced by [`Self::validate`])
    /// 2. `degraded == false` → `degraded_reason` is `None` (a reason without a degradation is a
    ///    contradiction, not a harmless extra). (enforced by [`Self::validate`])
    /// 3. `representation == FacetedBrep` or `Unknown` → `degraded` is `true` (faceted output and an
    ///    unnamed representation are both a loss of the exact B-Rep; WP-S2's
    ///    `faceted_step_marks_degraded` pins the file case). (enforced by [`Self::validate`])
    /// 4. [`AccuracyContract`] cross-validation as documented on that type. (enforced by
    ///    [`Self::validate`])
    /// 5. **Schema honesty, in exactly one of two forms:**
    ///    * a **file-backed** result calls [`Self::validate_schema_against_step`]: `schema` must be
    ///      `Some` and equal to the `FILE_SCHEMA` the bytes declare;
    ///    * an **in-memory** result calls [`Self::validate_in_memory`]: `schema` must be `None`.
    ///      Claiming a schema with no bytes to verify it is `SchemaClaimedWithoutFile`, whether or
    ///      not the result is degraded — a schema tag is only honest when the file it names exists,
    ///      and there is no guessing or defaulting to AP242 in either form.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct RepresentationHonesty {
        /// What the result actually is.
        pub representation: RepresentationKind,
        /// `true` iff the result is knowingly worse than what was requested.
        pub degraded: bool,
        /// Why, with measured/target values; required iff `degraded`.
        pub degraded_reason: Option<String>,
        /// Error bound with its unit.
        pub accuracy: AccuracyContract,
        /// Schema the serialised file declares; `None` for in-memory results (D17 rule 5).
        pub schema: Option<StepSchema>,
    }

    /// D17: why a [`RepresentationHonesty`] value violates the contract.
    #[derive(Debug, Clone, PartialEq)]
    pub enum HonestyViolation {
        /// `degraded == true` without a reason.
        DegradedWithoutReason,
        /// `degraded == true` with a blank/whitespace-only reason.
        BlankDegradedReason,
        /// `degraded == false` but a reason is present.
        ReasonWithoutDegradation,
        /// A faceted representation that is not marked degraded.
        FacetedRepresentationNotDegraded,
        /// An unnamed representation that is not marked degraded.
        UnknownRepresentationNotDegraded,
        /// `kind` and `value` disagree (`Exact`/`Unknown` must have `None`, `Approximate` must have `Some`).
        AccuracyValueMismatch,
        /// The accuracy bound is not a finite, non-negative number.
        AccuracyValueOutOfRange { value: f64 },
        /// A `Percent` accuracy bound is outside `0..=100` (a relative error is a ratio, so values
        /// at or below `0` follow `AccuracyValueOutOfRange` and values above `100` land here).
        AccuracyPercentOutOfRange { value: f64 },
        /// `unit` does not fit `kind` (approximations are millimetres or percent; exact/unknown are dimensionless).
        AccuracyUnitMismatch,
        /// An **in-memory** result (no serialised file to verify against) claims a `schema`.
        SchemaClaimedWithoutFile,
        /// The result claims a serialised file but `schema` is `None`.
        SchemaMissingForStep,
        /// The claimed schema is not the schema the file declares.
        SchemaMismatch { claimed: StepSchema, actual: StepSchema },
        /// The STEP bytes contain no `FILE_SCHEMA` declaration.
        MissingSchemaDeclaration,
        /// The `FILE_SCHEMA` declaration could not be read as a schema text.
        UnparseableSchemaDeclaration(String),
    }

    impl std::fmt::Display for HonestyViolation {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::DegradedWithoutReason => write!(
                    f,
                    "representation honesty (D17): degraded == true requires a degraded_reason"
                ),
                Self::BlankDegradedReason => write!(
                    f,
                    "representation honesty (D17): degraded_reason must be non-blank and state what changed"
                ),
                Self::ReasonWithoutDegradation => write!(
                    f,
                    "representation honesty (D17): degraded_reason is set but degraded == false"
                ),
                Self::FacetedRepresentationNotDegraded => write!(
                    f,
                    "representation honesty (D17): FACETED_BREP results must be degraded: true with a reason"
                ),
                Self::UnknownRepresentationNotDegraded => write!(
                    f,
                    "representation honesty (D17): an Unknown representation must be degraded: true"
                ),
                Self::AccuracyValueMismatch => write!(
                    f,
                    "representation honesty (D17): accuracy value presence does not match its kind"
                ),
                Self::AccuracyValueOutOfRange { value } => write!(
                    f,
                    "representation honesty (D17): accuracy value {value} is not finite and non-negative"
                ),
                Self::AccuracyPercentOutOfRange { value } => write!(
                    f,
                    "representation honesty (D17): accuracy value {value} % is outside 0..=100"
                ),
                Self::AccuracyUnitMismatch => {
                    write!(f, "representation honesty (D17): accuracy unit does not match its kind")
                }
                Self::SchemaClaimedWithoutFile => write!(
                    f,
                    "representation honesty (D17): an in-memory result claims a schema but has no serialised file to verify it"
                ),
                Self::SchemaMissingForStep => write!(
                    f,
                    "representation honesty (D17): the result claims a STEP file but schema is None"
                ),
                Self::SchemaMismatch { claimed, actual } => write!(
                    f,
                    "representation honesty (D17): claimed schema {} but the file declares {}",
                    claimed.as_str(),
                    actual.as_str()
                ),
                Self::MissingSchemaDeclaration => write!(
                    f,
                    "representation honesty (D17): the STEP bytes contain no FILE_SCHEMA declaration"
                ),
                Self::UnparseableSchemaDeclaration(text) => write!(
                    f,
                    "representation honesty (D17): unreadable FILE_SCHEMA declaration: {text}"
                ),
            }
        }
    }

    impl std::error::Error for HonestyViolation {}

    impl RepresentationHonesty {
        /// A non-degraded result.
        pub fn exact(representation: RepresentationKind, accuracy: AccuracyContract) -> Self {
            Self {
                representation,
                degraded: false,
                degraded_reason: None,
                accuracy,
                schema: None,
            }
        }

        /// A degraded result; `reason` must be non-blank (D17 rule 1) and should state the measured
        /// and requested values.
        pub fn degraded(
            representation: RepresentationKind,
            accuracy: AccuracyContract,
            reason: impl Into<String>,
        ) -> Result<Self, HonestyViolation> {
            let reason = reason.into();
            if reason.trim().is_empty() {
                return Err(HonestyViolation::BlankDegradedReason);
            }
            Ok(Self {
                representation,
                degraded: true,
                degraded_reason: Some(reason),
                accuracy,
                schema: None,
            })
        }

        /// Structural validation (D17 rules 1–4). Does not inspect any file bytes — pair it with
        /// [`Self::validate_in_memory`] for a result without a file, or
        /// [`Self::validate_schema_against_step`] for a file-backed result (rule 5).
        pub fn validate(&self) -> Result<(), HonestyViolation> {
            match (&self.degraded, &self.degraded_reason) {
                (true, None) => return Err(HonestyViolation::DegradedWithoutReason),
                (true, Some(reason)) if reason.trim().is_empty() => return Err(HonestyViolation::BlankDegradedReason),
                (false, Some(_)) => return Err(HonestyViolation::ReasonWithoutDegradation),
                _ => {}
            }

            if !self.degraded {
                match self.representation {
                    RepresentationKind::FacetedBrep => return Err(HonestyViolation::FacetedRepresentationNotDegraded),
                    RepresentationKind::Unknown => return Err(HonestyViolation::UnknownRepresentationNotDegraded),
                    _ => {}
                }
            }

            match (self.accuracy.kind, self.accuracy.value) {
                (AccuracyKind::Approximate, Some(value)) => {
                    if !value.is_finite() || value < 0.0 {
                        return Err(HonestyViolation::AccuracyValueOutOfRange { value });
                    }
                    if !matches!(self.accuracy.unit, AccuracyUnit::Millimeter | AccuracyUnit::Percent) {
                        return Err(HonestyViolation::AccuracyUnitMismatch);
                    }
                    // A percent bound is a ratio: > 100 means the number was never a percentage.
                    if self.accuracy.unit == AccuracyUnit::Percent && value > 100.0 {
                        return Err(HonestyViolation::AccuracyPercentOutOfRange { value });
                    }
                }
                (AccuracyKind::Approximate, None) => return Err(HonestyViolation::AccuracyValueMismatch),
                (AccuracyKind::Exact | AccuracyKind::Unknown, Some(_)) => {
                    return Err(HonestyViolation::AccuracyValueMismatch)
                }
                (AccuracyKind::Exact | AccuracyKind::Unknown, None) => {
                    if self.accuracy.unit != AccuracyUnit::Dimensionless {
                        return Err(HonestyViolation::AccuracyUnitMismatch);
                    }
                }
            }

            Ok(())
        }

        /// D17 rule 5 (in-memory half): a result that carries **no** serialised file must not claim
        /// a schema.
        ///
        /// `schema == None` is required here whether or not the result is degraded: a schema tag
        /// without bytes cannot be verified, so claiming one is exactly the unverifiable statement
        /// D17 forbids. (This is the strict, self-consistent form of "a non-degraded result must not
        /// claim a schema" — degradation status does not make a claim verifiable.)
        pub fn validate_in_memory(&self) -> Result<(), HonestyViolation> {
            self.validate()?;
            if self.schema.is_some() {
                return Err(HonestyViolation::SchemaClaimedWithoutFile);
            }
            Ok(())
        }

        /// D17 rule 5 (file-backed half): the claimed `schema` must equal the schema the supplied
        /// STEP bytes really declare. `Err(SchemaMissingForStep)` when the result claims no file.
        pub fn validate_schema_against_step(&self, step_bytes: &[u8]) -> Result<(), HonestyViolation> {
            let claimed = self.schema.as_ref().ok_or(HonestyViolation::SchemaMissingForStep)?;
            let actual = step_file_schema(step_bytes)?;
            if claimed == &actual {
                Ok(())
            } else {
                Err(HonestyViolation::SchemaMismatch {
                    claimed: claimed.clone(),
                    actual,
                })
            }
        }
    }

    /// D17 rule 5 helper: reads the `FILE_SCHEMA` declaration of ISO 10303-21 bytes and classifies it.
    ///
    /// This is a deliberate token scan, **not** a STEP parser: it finds the first `FILE_SCHEMA`
    /// keyword, takes the first quoted string of that statement and hands it to
    /// [`StepSchema::from_schema_text`]. A missing or unreadable declaration is an `Err`, never a
    /// default (a guessed schema is exactly the D01 lie this clause forbids).
    pub fn step_file_schema(step_bytes: &[u8]) -> Result<StepSchema, HonestyViolation> {
        let text = String::from_utf8_lossy(step_bytes);
        let start =
            find_ascii_case_insensitive(&text, "FILE_SCHEMA").ok_or(HonestyViolation::MissingSchemaDeclaration)?;
        let rest = &text[start..];
        let statement_end = rest.find(';').unwrap_or(rest.len());
        let statement = &rest[..statement_end];
        let open_quote = statement
            .find('\'')
            .ok_or_else(|| HonestyViolation::UnparseableSchemaDeclaration(statement.to_string()))?;
        let after_open = &statement[open_quote + 1..];
        let close_quote = after_open
            .find('\'')
            .ok_or_else(|| HonestyViolation::UnparseableSchemaDeclaration(statement.to_string()))?;
        Ok(StepSchema::from_schema_text(&after_open[..close_quote]))
    }

    /// Case-insensitive ASCII substring search (only used for the ASCII `FILE_SCHEMA` keyword).
    fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
        let haystack = haystack.as_bytes();
        let needle = needle.as_bytes();
        if needle.is_empty() || haystack.len() < needle.len() {
            return None;
        }
        haystack
            .windows(needle.len())
            .position(|window| window.eq_ignore_ascii_case(needle))
    }
}
