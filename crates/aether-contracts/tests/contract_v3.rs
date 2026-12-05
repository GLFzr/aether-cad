//! Contract v3 (WP0.1) validation tests — `docs/evidence/T15.0b_contract.md` §「Contract v3」.
//!
//! Clause → test map (the same names are listed in the contract document and in
//! `docs/evidence/waves/WP0.1/REPORT.md`):
//!
//! * **D7.7 修订** — `edge_parallel_curved_edge_is_false_not_error`,
//!   `edge_parallel_degenerate_edge_still_errs`,
//!   `edge_parallel_straight_edge_uses_bidirectional_tolerance`
//! * **D10 澄清** — `read_only_diagnostic_accessors_do_not_change_kernel_state`,
//!   `analytic_accessor_is_scoped_and_refuses_occt_handles`
//! * **D17 表示诚实** — `representation_honesty_requires_reason_when_degraded`,
//!   `representation_honesty_rejects_reason_without_degradation`,
//!   `faceted_representation_must_be_marked_degraded`,
//!   `accuracy_kind_value_and_unit_are_cross_validated`,
//!   `accuracy_percent_is_bounded_to_0_100`,
//!   `schema_must_match_step_file_schema`,
//!   `in_memory_result_must_not_claim_a_schema`,
//!   `representation_honesty_json_carries_the_five_contract_fields`
//!
//! Scope note: these are contract-layer tests. The *product* side of D7.7 (both selector backends)
//! and D10 (the `AutoKernel` implementation) is deliberately out of this WP's write scope; that
//! alignment belongs to WP-K1 and WP-K3 and is recorded in `docs/evidence/waves/WP0.1/REPORT.md`
//! §5.

use std::cell::Cell;
use std::collections::BTreeMap;

use aether_contracts::{
    evaluate_edge_parallel, step_file_schema, AccuracyContract, AccuracyKind, AccuracyUnit, EdgeParallelContractError,
    EdgeStraightness, HonestyViolation, KernelReadOnlyDiagnostics, RepresentationHonesty, RepresentationKind,
    StepSchema, REPRESENTATION_HONESTY_FIELDS,
};

// ============================================================================
// D7.7 (v3 revision) — `EdgeParallel`: curved → Ok(false), zero-length → Err
// ============================================================================

/// D7.7 (v3): a valid curved edge is *decidably* not a straight line parallel to the axis, so it
/// is `Ok(false)` — never `Err`. This is the whole point of the revision: one closed circular rim
/// edge used to abort a complete selector query (register R05).
#[test]
fn edge_parallel_curved_edge_is_false_not_error() {
    for angle in [0.0_f64, 17.5, 90.0, 180.0] {
        assert_eq!(
            evaluate_edge_parallel(EdgeStraightness::NonStraight, angle, 1.0),
            Ok(false),
            "a curved edge must be Ok(false), not Err (angle {angle})"
        );
    }
    // The angle is meaningless for a curved edge: an undefined angle must not turn the answer
    // into an Err either (the straightness class decides first).
    assert_eq!(
        evaluate_edge_parallel(EdgeStraightness::NonStraight, f64::NAN, 1.0),
        Ok(false),
        "D7.7/v3 decides on the edge class before inspecting any angle"
    );
}

/// D7.7 (v3): the degenerate case is **not** revised — a zero-length edge still returns `Err`,
/// because silently excluding an invalid edge would hide a modelling defect (WP-K1 acceptance
/// `degenerate_edge_still_errs`).
#[test]
fn edge_parallel_degenerate_edge_still_errs() {
    assert_eq!(
        evaluate_edge_parallel(EdgeStraightness::Degenerate, 0.0, 1.0),
        Err(EdgeParallelContractError::DegenerateEdge)
    );
    // Still an Err even when the caller supplies an otherwise valid angle: the class decides.
    assert_eq!(
        evaluate_edge_parallel(EdgeStraightness::Degenerate, 12.0, 5.0),
        Err(EdgeParallelContractError::DegenerateEdge)
    );
}

/// D7.7 (v3): a straight edge keeps the v2 bidirectional tolerance semantics: the undirected
/// angle is reduced to `[0, 90]` before the comparison, and out-of-range inputs are `Err`.
#[test]
fn edge_parallel_straight_edge_uses_bidirectional_tolerance() {
    // 170 deg undirected == 10 deg to the reversed axis: parallel within a 10 deg tolerance.
    assert_eq!(
        evaluate_edge_parallel(EdgeStraightness::Straight, 170.0, 10.0),
        Ok(true)
    );
    assert_eq!(evaluate_edge_parallel(EdgeStraightness::Straight, 10.0, 10.0), Ok(true));
    assert_eq!(
        evaluate_edge_parallel(EdgeStraightness::Straight, 10.1, 10.0),
        Ok(false)
    );
    assert_eq!(evaluate_edge_parallel(EdgeStraightness::Straight, 0.0, 0.0), Ok(true));
    // Invalid tolerance / angle are contract errors, not silent `false`.
    assert_eq!(
        evaluate_edge_parallel(EdgeStraightness::Straight, 0.0, 90.5),
        Err(EdgeParallelContractError::ToleranceOutOfRange { angle_tol_deg: 90.5 })
    );
    assert_eq!(
        evaluate_edge_parallel(EdgeStraightness::Straight, 190.0, 10.0),
        Err(EdgeParallelContractError::AngleOutOfRange {
            bidirectional_angle_deg: 190.0
        })
    );
}

// ============================================================================
// D10 (v3 clarification) — read-only diagnostic accessors
// ============================================================================

/// Which physical kernel owns a handle, in the reference model below (the real enum is
/// `aether_kernel::auto_kernel::BackendKind`, contract D2/D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    Analytic,
    Occt,
}

/// Reference model of the D10 read-only accessor surface. It is deliberately a *model*: the real
/// `AutoKernel` lives in `aether-kernel`, which this WP must not modify, so the contract layer
/// pins the three rules (read-only / scoped / OCCT-refusing) on an implementation that can be
/// inspected.
#[derive(Default)]
struct MockDiagnosticsKernel {
    owners: BTreeMap<u64, Backend>,
    fallback_log: Vec<&'static str>,
    analytic_solid: String,
    reads: Cell<usize>,
    allocations: Cell<usize>,
}

impl MockDiagnosticsKernel {
    fn new() -> Self {
        let mut owners = BTreeMap::new();
        owners.insert(1, Backend::Analytic);
        owners.insert(2, Backend::Occt);
        Self {
            owners,
            fallback_log: vec!["create_box: analytic -> occt (BackendError)"],
            analytic_solid: "fixture-plate".to_string(),
            reads: Cell::new(0),
            allocations: Cell::new(0),
        }
    }

    /// A *writing* operation. The read-only accessors must never call anything like this.
    fn allocate_handle(&self) -> u64 {
        self.allocations.set(self.allocations.get() + 1);
        100
    }
}

impl KernelReadOnlyDiagnostics for MockDiagnosticsKernel {
    type Backend = Backend;
    type FallbackRecord = &'static str;
    type AnalyticSolid = String;

    fn fallbacks(&self) -> Vec<Self::FallbackRecord> {
        self.reads.set(self.reads.get() + 1);
        self.fallback_log.clone()
    }

    fn backend_of(&self, handle: u64) -> Option<Self::Backend> {
        self.reads.set(self.reads.get() + 1);
        self.owners.get(&handle).copied()
    }

    fn with_analytic_solid<R>(&self, handle: u64, f: impl FnOnce(&Self::AnalyticSolid) -> R) -> Option<R> {
        self.reads.set(self.reads.get() + 1);
        match self.owners.get(&handle) {
            Some(Backend::Analytic) => Some(f(&self.analytic_solid)),
            // D10 invariant 3: an OCCT-owned (or unknown) handle has no analytic representation;
            // the closure must NOT run and `None` must not be read as "empty geometry".
            _ => None,
        }
    }
}

/// D10 (v3) invariants 1 + 4: the three accessors take `&self`, are read-only (no handle
/// allocation, no ownership rewrite, no appended fallback record) and are repeatable.
#[test]
fn read_only_diagnostic_accessors_do_not_change_kernel_state() {
    let kernel = MockDiagnosticsKernel::new();
    let owners_before = kernel.owners.clone();
    let fallback_log_before = kernel.fallback_log.clone();

    let first_read = kernel.fallbacks();
    let second_read = kernel.fallbacks();
    assert_eq!(
        first_read, second_read,
        "fallbacks() must be repeatable and return a copy"
    );

    assert_eq!(kernel.backend_of(1), Some(Backend::Analytic));
    assert_eq!(kernel.backend_of(2), Some(Backend::Occt));
    assert_eq!(
        kernel.backend_of(7),
        None,
        "an unknown handle reports None, it is not allocated"
    );

    assert_eq!(
        kernel.with_analytic_solid(1, |solid| solid.len()),
        Some(kernel.analytic_solid.len())
    );

    // Invariant 1: no allocation and no handle-map / fallback-log rewrite caused by any read.
    assert_eq!(
        kernel.allocations.get(),
        0,
        "a read-only accessor must not allocate a handle"
    );
    assert_eq!(
        kernel.owners, owners_before,
        "a read-only accessor must not re-route a handle"
    );
    assert_eq!(
        kernel.fallback_log, fallback_log_before,
        "a read-only accessor must not log a switch"
    );

    // Control: the model's writing path is the only thing that advances the allocation counter.
    let _ = kernel.allocate_handle();
    assert_eq!(kernel.allocations.get(), 1);
    // 2x fallbacks + 3x backend_of + 1x with_analytic_solid.
    assert_eq!(
        kernel.reads.get(),
        6,
        "every accessor call was a read, and reads were counted"
    );
}

/// D10 (v3) invariants 2 + 3: the analytic read is closure-scoped and refuses non-analytic
/// handles — the closure must not run for an OCCT-owned or unknown handle.
#[test]
fn analytic_accessor_is_scoped_and_refuses_occt_handles() {
    let kernel = MockDiagnosticsKernel::new();
    let closure_calls = Cell::new(0usize);

    let analytic_read = kernel.with_analytic_solid(1, |solid| {
        closure_calls.set(closure_calls.get() + 1);
        solid.to_uppercase()
    });
    assert_eq!(analytic_read.as_deref(), Some("FIXTURE-PLATE"));
    assert_eq!(
        closure_calls.get(),
        1,
        "the closure runs exactly once for an analytic handle"
    );

    let occt_read = kernel.with_analytic_solid(2, |_| {
        closure_calls.set(closure_calls.get() + 1);
        "must not run"
    });
    assert!(
        occt_read.is_none(),
        "an OCCT-owned handle must answer None, never an approximation"
    );
    assert_eq!(
        closure_calls.get(),
        1,
        "the closure must not run for an OCCT-owned handle"
    );

    let unknown_read = kernel.with_analytic_solid(99, |_| {
        closure_calls.set(closure_calls.get() + 1);
        "must not run"
    });
    assert!(
        unknown_read.is_none(),
        "an unknown handle has no analytic representation"
    );
    assert_eq!(closure_calls.get(), 1, "the closure must not run for an unknown handle");
}

// ============================================================================
// D17 (new) — representation honesty: representation / degraded / reason / accuracy / schema
// ============================================================================

/// One minimal ISO 10303-21 header with the given `FILE_SCHEMA` declaration.
fn step_bytes_with_schema(schema_text: &str) -> Vec<u8> {
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('part.stp','2026-12-06',(''),(''),'','','');\n\
         FILE_SCHEMA(('{schema_text}'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n"
    )
    .into_bytes()
}

fn honesty_with_accuracy(accuracy: AccuracyContract) -> RepresentationHonesty {
    RepresentationHonesty::exact(RepresentationKind::AnalyticExact, accuracy)
}

/// D17 rules 1: `degraded == true` requires a non-blank reason; the constructor refuses the
/// blank case and `validate()` catches a hand-built reasonless value.
#[test]
fn representation_honesty_requires_reason_when_degraded() {
    let reasonless = RepresentationHonesty {
        representation: RepresentationKind::ManifoldSolidBrep,
        degraded: true,
        degraded_reason: None,
        accuracy: AccuracyContract::exact(),
        schema: None,
    };
    assert_eq!(reasonless.validate(), Err(HonestyViolation::DegradedWithoutReason));

    let blank = RepresentationHonesty {
        degraded_reason: Some("   ".to_string()),
        ..reasonless.clone()
    };
    assert_eq!(blank.validate(), Err(HonestyViolation::BlankDegradedReason));

    assert_eq!(
        RepresentationHonesty::degraded(RepresentationKind::ManifoldSolidBrep, AccuracyContract::exact(), "  ",),
        Err(HonestyViolation::BlankDegradedReason),
        "the constructor must reject a blank reason"
    );

    // WP-S2 evidence shape (`fillet_fallback_reports_actual_radius`): the reason states the
    // requested and measured values, not a generic "fell back".
    let proper = RepresentationHonesty::degraded(
        RepresentationKind::ManifoldSolidBrep,
        AccuracyContract::exact(),
        "fillet radius 6.0 fell back to 0.4889 (max safe 0.49)",
    )
    .expect("a non-blank reason is valid");
    assert_eq!(proper.validate(), Ok(()));
    assert_eq!(
        proper.degraded_reason.as_deref(),
        Some("fillet radius 6.0 fell back to 0.4889 (max safe 0.49)")
    );
}

/// D17 rule 2: a reason without a degradation is a contradiction, not a harmless extra.
#[test]
fn representation_honesty_rejects_reason_without_degradation() {
    let contradicted = RepresentationHonesty {
        degraded_reason: Some("nothing actually changed".to_string()),
        ..RepresentationHonesty::exact(RepresentationKind::AnalyticExact, AccuracyContract::exact())
    };
    assert_eq!(contradicted.validate(), Err(HonestyViolation::ReasonWithoutDegradation));
    assert_eq!(
        RepresentationHonesty::exact(RepresentationKind::AnalyticExact, AccuracyContract::exact()).validate(),
        Ok(())
    );
}

/// D17 rule 3: `FACETED_BREP` (and an unnamed representation) must be `degraded: true` with a
/// reason — the WP-S2 acceptance `faceted_step_marks_degraded` in contract form.
#[test]
fn faceted_representation_must_be_marked_degraded() {
    let unmarked = RepresentationHonesty::exact(
        RepresentationKind::FacetedBrep,
        AccuracyContract::approximate(0.02, AccuracyUnit::Millimeter),
    );
    assert_eq!(
        unmarked.validate(),
        Err(HonestyViolation::FacetedRepresentationNotDegraded)
    );

    let marked = RepresentationHonesty::degraded(
        RepresentationKind::FacetedBrep,
        AccuracyContract::approximate(0.02, AccuracyUnit::Millimeter),
        "curved faces tessellated at 0.02 mm chord deviation; STEP contains FACETED_BREP, not MANIFOLD_SOLID_BREP",
    )
    .expect("a faceted result with a reason is valid");
    assert_eq!(marked.validate(), Ok(()));

    let unnamed = RepresentationHonesty::exact(RepresentationKind::Unknown, AccuracyContract::unknown());
    assert_eq!(
        unnamed.validate(),
        Err(HonestyViolation::UnknownRepresentationNotDegraded)
    );
}

/// D17 rule 4: the accuracy field is typed and cross-validated — an approximate result must carry
/// a finite, non-negative value **and a unit**, while exact/unknown must say `Dimensionless`.
#[test]
fn accuracy_kind_value_and_unit_are_cross_validated() {
    // Valid encodings.
    assert_eq!(honesty_with_accuracy(AccuracyContract::exact()).validate(), Ok(()));
    assert_eq!(honesty_with_accuracy(AccuracyContract::unknown()).validate(), Ok(()));
    assert_eq!(
        honesty_with_accuracy(AccuracyContract::approximate(0.02, AccuracyUnit::Millimeter)).validate(),
        Ok(())
    );
    assert_eq!(
        honesty_with_accuracy(AccuracyContract::approximate(1.5, AccuracyUnit::Percent)).validate(),
        Ok(())
    );

    // An approximation without a unit is not honest: the unit is the point of the field.
    let missing_unit = AccuracyContract {
        kind: AccuracyKind::Approximate,
        value: Some(0.02),
        unit: AccuracyUnit::Dimensionless,
    };
    assert_eq!(
        honesty_with_accuracy(missing_unit).validate(),
        Err(HonestyViolation::AccuracyUnitMismatch)
    );

    // An approximation without a value claims less than it knows.
    let missing_value = AccuracyContract {
        kind: AccuracyKind::Approximate,
        value: None,
        unit: AccuracyUnit::Millimeter,
    };
    assert_eq!(
        honesty_with_accuracy(missing_value).validate(),
        Err(HonestyViolation::AccuracyValueMismatch)
    );

    // Negative / non-finite bounds are not bounds.
    assert_eq!(
        honesty_with_accuracy(AccuracyContract::approximate(-0.5, AccuracyUnit::Millimeter)).validate(),
        Err(HonestyViolation::AccuracyValueOutOfRange { value: -0.5 })
    );
    assert!(matches!(
        honesty_with_accuracy(AccuracyContract::approximate(f64::NAN, AccuracyUnit::Millimeter)).validate(),
        Err(HonestyViolation::AccuracyValueOutOfRange { value }) if value.is_nan()
    ));

    // "Exact" must not smuggle a number or a physical unit.
    assert_eq!(
        honesty_with_accuracy(AccuracyContract {
            kind: AccuracyKind::Exact,
            value: Some(0.0),
            unit: AccuracyUnit::Dimensionless,
        })
        .validate(),
        Err(HonestyViolation::AccuracyValueMismatch)
    );
    assert_eq!(
        honesty_with_accuracy(AccuracyContract {
            kind: AccuracyKind::Exact,
            value: None,
            unit: AccuracyUnit::Millimeter,
        })
        .validate(),
        Err(HonestyViolation::AccuracyUnitMismatch)
    );
}

/// D17 rule 4 (percent bound): a percent accuracy is a ratio, so only `0..=100` is valid. Values
/// above 100 are a contract violation, and the bound is only one-sided for `Millimeter` (a 250 mm
/// chord deviation is a bad result, not an invalid number).
#[test]
fn accuracy_percent_is_bounded_to_0_100() {
    assert_eq!(
        honesty_with_accuracy(AccuracyContract::approximate(0.0, AccuracyUnit::Percent)).validate(),
        Ok(())
    );
    assert_eq!(
        honesty_with_accuracy(AccuracyContract::approximate(100.0, AccuracyUnit::Percent)).validate(),
        Ok(())
    );

    for over in [100.000_001_f64, 100.5, 250.0] {
        assert_eq!(
            honesty_with_accuracy(AccuracyContract::approximate(over, AccuracyUnit::Percent)).validate(),
            Err(HonestyViolation::AccuracyPercentOutOfRange { value: over }),
            "percent bound {over} % must be rejected"
        );
    }
    // Non-finite stays in the generic "not a bound" violation (checked before the percent range).
    assert!(matches!(
        honesty_with_accuracy(AccuracyContract::approximate(f64::INFINITY, AccuracyUnit::Percent)).validate(),
        Err(HonestyViolation::AccuracyValueOutOfRange { value }) if value.is_infinite()
    ));
    // Millimetres are not capped at 100.
    assert_eq!(
        honesty_with_accuracy(AccuracyContract::approximate(250.0, AccuracyUnit::Millimeter)).validate(),
        Ok(())
    );
}

/// D17 rule 5: the claimed `schema` must equal the schema the STEP bytes really declare. This is
/// the machine-checkable half of the D01 fix (`bundle_reports_schema`, WP0.3/WP-S12): a header
/// rewritten to look like AP242 while the file is AP214 is exactly the lie D17 forbids.
#[test]
fn schema_must_match_step_file_schema() {
    let ap214_file = step_bytes_with_schema("AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }");
    let ap242_file = step_bytes_with_schema("AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }");
    assert_eq!(step_file_schema(&ap214_file), Ok(StepSchema::Ap214));
    assert_eq!(step_file_schema(&ap242_file), Ok(StepSchema::Ap242));

    let mut claimed = RepresentationHonesty::exact(RepresentationKind::ManifoldSolidBrep, AccuracyContract::exact());
    // A result with no serialised file must leave `schema` at None — no guessing.
    assert_eq!(
        claimed.validate_schema_against_step(&ap214_file),
        Err(HonestyViolation::SchemaMissingForStep)
    );
    claimed.schema = Some(StepSchema::Ap214);
    assert_eq!(claimed.validate_schema_against_step(&ap214_file), Ok(()));
    claimed.schema = Some(StepSchema::Ap242);
    assert_eq!(
        claimed.validate_schema_against_step(&ap214_file),
        Err(HonestyViolation::SchemaMismatch {
            claimed: StepSchema::Ap242,
            actual: StepSchema::Ap214,
        })
    );

    // A file without a FILE_SCHEMA declaration is an error, never a default.
    let no_schema = b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
    assert_eq!(
        step_file_schema(no_schema),
        Err(HonestyViolation::MissingSchemaDeclaration)
    );
}

/// D17 rule 5 (in-memory half): a result with no serialised file must leave `schema = None`.
/// Claiming a schema without bytes is unverifiable, so `validate_in_memory` rejects it whether or
/// not the result is degraded — a non-degraded result claiming "AP242" in memory is exactly the
/// unverifiable statement D17 forbids.
#[test]
fn in_memory_result_must_not_claim_a_schema() {
    let plain = RepresentationHonesty::exact(RepresentationKind::ManifoldSolidBrep, AccuracyContract::exact());
    assert_eq!(
        plain.validate_in_memory(),
        Ok(()),
        "schema: None is the valid in-memory encoding"
    );

    let degraded_ok = RepresentationHonesty::degraded(
        RepresentationKind::ManifoldSolidBrep,
        AccuracyContract::exact(),
        "fillet radius 6.0 fell back to 0.4889 (max safe 0.49)",
    )
    .expect("a degraded result with a reason is valid");
    assert_eq!(degraded_ok.validate_in_memory(), Ok(()));

    let mut non_degraded_claim = plain.clone();
    non_degraded_claim.schema = Some(StepSchema::Ap242);
    assert_eq!(
        non_degraded_claim.validate_in_memory(),
        Err(HonestyViolation::SchemaClaimedWithoutFile),
        "degraded == false must not claim a schema it cannot show"
    );
    assert_eq!(
        non_degraded_claim.validate(),
        Ok(()),
        "structural validation alone cannot see that no file exists — that is why validate_in_memory exists"
    );

    let mut degraded_claim = degraded_ok;
    degraded_claim.schema = Some(StepSchema::Ap214);
    assert_eq!(
        degraded_claim.validate_in_memory(),
        Err(HonestyViolation::SchemaClaimedWithoutFile),
        "degraded == true does not make an unverifiable schema claim acceptable"
    );
}

/// D17 field surface: the serialised object always carries exactly the five contract fields —
/// `null` marks "not applicable" so a consumer can never read a missing key as `degraded:false`,
/// and the JSON round-trips without losing the reason/accuracy/schema.
#[test]
fn representation_honesty_json_carries_the_five_contract_fields() {
    let honesty = RepresentationHonesty::degraded(
        RepresentationKind::FacetedBrep,
        AccuracyContract::approximate(0.02, AccuracyUnit::Millimeter),
        "curved faces tessellated at 0.02 mm chord deviation",
    )
    .expect("valid degraded result");

    let value = serde_json::to_value(&honesty).expect("RepresentationHonesty is serialisable");
    let object = value
        .as_object()
        .expect("a representation honesty value is a JSON object");
    assert_eq!(object.len(), 5, "D17 freezes exactly five fields: {object:?}");

    let mut actual: Vec<&str> = object.keys().map(|key| key.as_str()).collect();
    actual.sort_unstable();
    let mut expected = REPRESENTATION_HONESTY_FIELDS;
    expected.sort_unstable();
    assert_eq!(actual, expected, "field names drifted from the D17 contract");

    assert_eq!(object["representation"], "FACETED_BREP");
    assert_eq!(object["degraded"], true);
    assert_eq!(
        object["degraded_reason"],
        "curved faces tessellated at 0.02 mm chord deviation"
    );
    assert_eq!(object["accuracy"]["kind"], "APPROXIMATE");
    assert_eq!(object["accuracy"]["unit"], "MILLIMETER");
    assert_eq!(object["accuracy"]["value"], 0.02);
    assert!(
        object["schema"].is_null(),
        "an in-memory result carries schema: null, not a guess"
    );

    let roundtrip: RepresentationHonesty = serde_json::from_value(value).expect("the five-field object deserialises");
    assert_eq!(roundtrip, honesty);
}
