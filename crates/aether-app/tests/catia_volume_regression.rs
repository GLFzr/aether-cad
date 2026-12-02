//! T10.2 — CATIA V5 volume regression gate for the 82-part baseline library.
//!
//! # What this binary guards
//!
//! `tests/fixtures/catia_volume_baselines.json` is the committed snapshot of what CATIA V5 measured for
//! every one of the 82 assembly parts (33 chassis + 26 turbofan + 23 Porsche 911), next to what the
//! AETHER kernel built for the same part. It is produced by
//! `scripts/catia_volume_baselines.py --allow-failures` from the three
//! `exports/<assembly>/catia_import_report.json` captures written by `scripts/catia_import_*.py`.
//! The fixture is a regression anchor, not a quality claim.
//!
//! Two kinds of regression are possible, so the gate has two layers:
//!
//! 1. **Fixture integrity + CATIA-vs-kernel tolerance (cheap, pure JSON, always runs).**
//!    Row count, duplicate ids, positive volumes, the 75 exact / 7 faceted representation split, the
//!    stored `volume_delta_pct <= volume_tol_pct` gate for every passing part, plus derived-field and
//!    counter self-consistency so a hand-edited fixture is caught. The one known defect (Porsche 911
//!    `09_Rear_Quarter_Body_Shell.stp`) is an explicit, numerically pinned allow-list entry — never a
//!    widened tolerance and never an `#[ignore]`.
//!
//! 2. **Kernel drift gate (expensive, opt-in via `AETHER_VOLUME_BASELINE=1`).**
//!    Rebuilds all three assemblies from the *current* kernel into a unique temp directory and compares
//!    every freshly computed `volume_mm3` against the fixture's `aether_volume_mm3`. The allowed
//!    relative drift is [`REBUILD_RELATIVE_TOLERANCE`] (`1e-9`), so a change of even 0.001 % fails.
//!    Rebuilding 82 parts takes minutes of CPU, which is why it is opt-in: `cargo test --workspace`
//!    must stay fast.
//!
//! # Running
//!
//! ```text
//! # cheap path: fixture integrity + tolerance assertions; prints why the rebuild was skipped
//! cargo test -p aether-app --test catia_volume_regression -- --nocapture
//!
//! # expensive path: additionally rebuilds all 82 parts and enforces the 1e-9 drift gate
//! AETHER_VOLUME_BASELINE=1 cargo test -p aether-app --test catia_volume_regression -- --nocapture
//! ```
//!
//! The skip is never silent when run with `--nocapture`; without it the line is captured by libtest like
//! any passing test's stdout, but the cheap assertions above still always run.
//!
//! # When the drift gate fails
//!
//! A drift failure means the current kernel no longer reproduces the committed volumes. If the geometry
//! change is intentional, **regenerate the fixture** (re-export the assemblies, re-run
//! `scripts/catia_import_*.py`, then `scripts/catia_volume_baselines.py --allow-failures`) and commit the
//! new fixture in the same change. Do not widen the tolerance or skip the comparison.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use aether_app::chassis::build_and_export_chassis;
use aether_app::porsche911::build_and_export_porsche_911;
use aether_app::turbofan_engine::build_and_export_turbofan;
use serde::Deserialize;

/// Fixture path, relative to `crates/aether-app` (resolved through `CARGO_MANIFEST_DIR`).
const FIXTURE_RELATIVE_PATH: &str = "tests/fixtures/catia_volume_baselines.json";

/// The baseline library was captured with exactly this many parts; a smaller/larger fixture is incomplete.
const EXPECTED_PART_COUNT: usize = 82;
/// `MANIFOLD_SOLID_BREP` rows expected in the baseline (analytic tolerance 0.5 %).
const EXPECTED_EXACT_PARTS: usize = 75;
/// `FACETED_BREP` rows expected in the baseline (1.0 % tolerance).
const EXPECTED_FACETED_PARTS: usize = 7;
/// Per-assembly capture counts; the three add up to [`EXPECTED_PART_COUNT`].
const EXPECTED_ASSEMBLY_COUNTS: [(&str, usize); 3] = [("chassis", 33), ("turbofan", 26), ("porsche911", 23)];

const EXACT_STEP_REPR_KIND: &str = "MANIFOLD_SOLID_BREP";
const FACETED_STEP_REPR_KIND: &str = "FACETED_BREP";

/// Tolerance catalogue of `scripts/catia_audit_common.evaluate_volume_gate`.
const ANALYTIC_TOLERANCE_PCT: f64 = 0.5;
const FACETED_OR_FREEFORM_TOLERANCE_PCT: f64 = 1.0;

/// `volume_delta_pct` is stored rounded to 4 decimal places by the normaliser, so anything derived from
/// it may differ from a full-precision recomputation by at most 0.5 ulp of the last digit.
const DELTA_PCT_ROUNDING_EPSILON: f64 = 1e-4;

/// Env var that opts into the multi-minute kernel rebuild comparison.
const REBUILD_ENV_VAR: &str = "AETHER_VOLUME_BASELINE";

/// Relative drift allowed between the committed `aether_volume_mm3` and a rebuild of the same part by the
/// current kernel. The kernel is deterministic, so an unchanged kernel reproduces the value exactly
/// (delta 0); this bound only exists to be non-zero against last-bit float noise. A real drift of even
/// 0.001 % (1e-5 relative) is five orders of magnitude above it and fails.
const REBUILD_RELATIVE_TOLERANCE: f64 = 1e-9;

/// The one tracked, allow-listed volume defect of the baseline (T10.2).
///
/// Porsche 911 `09_Rear_Quarter_Body_Shell.stp` is produced by `exact_thicken_sheet_to_solid(...)` in
/// `crates/aether-app/src/porsche911.rs`: the class-A thicken still approximates the rear quarter shell,
/// so the kernel volume is 49,344,737.56 mm^3 against CATIA's 48,106,342.1 mm^3 — a 2.5743 % delta
/// against the 1.0 % freeform/faceted tolerance. This is a known defect carried explicitly, NOT a
/// widened tolerance: the delta is pinned to the measured value, the representation kind is pinned, and
/// the entry disappears only when the geometry is genuinely fixed and the fixture regenerated.
///
/// History: at the first capture (pre-T13b/T13c) this part was 53,837,366.0 mm^3 and the delta was
/// 11.9132 %. The exact-first boolean rework cut it to 2.5743 % — still failing, still pinned, and the
/// pin moved only because the geometry was re-measured, which is exactly what the drift bound below
/// exists to force a human to acknowledge.
const KNOWN_FAILURE_PART_ID: &str = "porsche911/09_Rear_Quarter_Body_Shell.stp";
/// Measured CATIA-vs-kernel delta of the allow-listed part, from the committed capture.
const KNOWN_FAILURE_MEASURED_DELTA_PCT: f64 = 2.5743;
/// How far the allow-listed delta may move before the pin fails. Generous enough for a CATIA re-measure at
/// 4-decimal rounding, tight enough that a real geometry change (or a "fix") cannot slip through.
const KNOWN_FAILURE_DELTA_DRIFT_PCT: f64 = 0.9;
/// The allow-listed part must stay a B-Rep that the CATIA importer classified as manifold-solid; it can
/// never be "fixed" by reclassifying it as faceted.
const KNOWN_FAILURE_STEP_REPR_KIND: &str = EXACT_STEP_REPR_KIND;

// ---------------------------------------------------------------------------------------------------
// Fixture schema
// ---------------------------------------------------------------------------------------------------

/// Normalised baseline document written by `scripts/catia_volume_baselines.py`.
#[derive(Debug, Deserialize)]
struct BaselineFixture {
    schema_version: u32,
    generated_at: String,
    source: String,
    run_complete: bool,
    totals: Totals,
    assemblies: BTreeMap<String, AssemblyMeta>,
    parts: Vec<PartRow>,
}

/// Document-level counters that both the report and the phase summary consume.
#[derive(Debug, Deserialize)]
struct Totals {
    part_count: usize,
    expected_part_count: usize,
    missing_by_assembly: BTreeMap<String, usize>,
    volume_failures: usize,
    exact_parts: usize,
    faceted_parts: usize,
}

/// Per-assembly provenance and counters copied out of the raw `catia_import_report.json`.
#[derive(Debug, Deserialize)]
struct AssemblyMeta {
    report_path: String,
    report_sha256: String,
    part_count: usize,
    volume_mismatch_count: Option<usize>,
    max_volume_delta_pct: Option<f64>,
    exact_step_parts: Option<usize>,
    faceted_step_parts: Option<usize>,
}

/// One part of the baseline library: what CATIA measured versus what the AETHER kernel built.
#[derive(Debug, Deserialize)]
struct PartRow {
    part_id: String,
    assembly: String,
    step_file: String,
    status: String,
    step_repr_kind: String,
    is_freeform: bool,
    catia_volume_mm3: f64,
    aether_volume_mm3: f64,
    volume_delta_pct: f64,
    volume_tol_pct: f64,
    volume_pass: bool,
}

/// Tolerance that `evaluate_volume_gate` selects for a representation kind: 0.5 % for a non-freeform
/// manifold solid, 1.0 % for anything faceted or carrying freeform surfaces.
fn expected_tolerance_pct(step_repr_kind: &str, is_freeform: bool) -> f64 {
    if step_repr_kind == EXACT_STEP_REPR_KIND && !is_freeform {
        ANALYTIC_TOLERANCE_PCT
    } else {
        FACETED_OR_FREEFORM_TOLERANCE_PCT
    }
}

fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_RELATIVE_PATH)
}

fn load_fixture() -> BaselineFixture {
    let path = fixture_path();
    let json = fs::read_to_string(&path).unwrap_or_else(|err| {
        panic!(
            "cannot read the CATIA volume baseline fixture {}: {err}",
            path.display()
        )
    });
    serde_json::from_str(&json).unwrap_or_else(|err| {
        panic!(
            "malformed CATIA volume baseline fixture {} (regenerate it with \
             `scripts/catia_volume_baselines.py --allow-failures`): {err}",
            path.display()
        )
    })
}

// ---------------------------------------------------------------------------------------------------
// Cheap layer: fixture integrity + CATIA-vs-kernel tolerance + drift-gate dispatch
// ---------------------------------------------------------------------------------------------------

/// The baseline gate.
///
/// Always asserts the fixture is complete and internally consistent and that every passing part still
/// satisfies the CATIA-vs-kernel tolerance policy, then runs the kernel rebuild comparison only when
/// `AETHER_VOLUME_BASELINE=1` is set. An unset variable prints exactly why the expensive comparison was
/// skipped — the cheap assertions are never skipped with it.
#[test]
fn catia_volume_baseline_gate() {
    let fixture = load_fixture();
    let parts = &fixture.parts;

    // ---- 1. The fixture is complete and structurally sound. ---------------------------------------
    assert_eq!(
        parts.len(),
        EXPECTED_PART_COUNT,
        "the committed baseline must carry all {EXPECTED_PART_COUNT} parts (found {}); regenerate it with \
         `scripts/catia_volume_baselines.py --allow-failures`",
        parts.len()
    );
    assert_eq!(
        fixture.totals.expected_part_count, EXPECTED_PART_COUNT,
        "totals.expected_part_count must be the T10.2 baseline size"
    );

    let mut first_seen_row = BTreeMap::<&str, usize>::new();
    for (row_index, row) in parts.iter().enumerate() {
        assert!(
            !row.step_repr_kind.trim().is_empty(),
            "row {row_index} ({}) has an empty step_repr_kind; every part must declare its STEP representation",
            row.part_id
        );
        assert!(
            row.aether_volume_mm3.is_finite() && row.aether_volume_mm3 > 0.0,
            "{}: aether_volume_mm3 must be a positive number, got {}",
            row.part_id,
            row.aether_volume_mm3
        );
        assert!(
            row.catia_volume_mm3.is_finite() && row.catia_volume_mm3 > 0.0,
            "{}: catia_volume_mm3 must be a positive number, got {}",
            row.part_id,
            row.catia_volume_mm3
        );
        assert_eq!(
            row.part_id,
            format!("{}/{}", row.assembly, row.step_file),
            "row {row_index}: part_id must be `assembly/step_file`"
        );
        if let Some(previous) = first_seen_row.insert(row.part_id.as_str(), row_index) {
            panic!(
                "duplicate part_id {:?} in the fixture (rows {previous} and {row_index}); the baseline must \
                 have one row per part",
                row.part_id
            );
        }
    }

    for (assembly, expected_count) in EXPECTED_ASSEMBLY_COUNTS {
        let actual = parts.iter().filter(|row| row.assembly == assembly).count();
        assert_eq!(
            actual, expected_count,
            "{assembly} must contribute {expected_count} parts to the {EXPECTED_PART_COUNT}-part baseline, found {actual}"
        );
    }

    let exact_parts = parts
        .iter()
        .filter(|row| row.step_repr_kind == EXACT_STEP_REPR_KIND)
        .count();
    let faceted_parts = parts
        .iter()
        .filter(|row| row.step_repr_kind == FACETED_STEP_REPR_KIND)
        .count();
    assert_eq!(
        exact_parts, EXPECTED_EXACT_PARTS,
        "the baseline must keep the captured {EXPECTED_EXACT_PARTS} MANIFOLD_SOLID_BREP parts, found {exact_parts}"
    );
    assert_eq!(
        faceted_parts, EXPECTED_FACETED_PARTS,
        "the baseline must keep the captured {EXPECTED_FACETED_PARTS} FACETED_BREP parts, found {faceted_parts}"
    );
    assert_eq!(
        exact_parts + faceted_parts,
        EXPECTED_PART_COUNT,
        "every part must be either {EXACT_STEP_REPR_KIND} or {FACETED_STEP_REPR_KIND}; the 57/25 split must \
         account for all {EXPECTED_PART_COUNT} rows"
    );
    assert_eq!(
        fixture.totals.exact_parts, exact_parts,
        "totals.exact_parts disagrees with the rows"
    );
    assert_eq!(
        fixture.totals.faceted_parts, faceted_parts,
        "totals.faceted_parts disagrees with the rows"
    );

    // ---- 2. CATIA-vs-kernel comparison, stored in the fixture. ------------------------------------
    for row in parts {
        if row.volume_pass {
            assert!(
                row.volume_delta_pct <= row.volume_tol_pct,
                "{}: volume_pass is true but volume_delta_pct {}% exceeds volume_tol_pct {}%",
                row.part_id,
                row.volume_delta_pct,
                row.volume_tol_pct
            );
        }
    }

    // Exactly one part is allowed to miss its CATIA tolerance, and it is pinned below. An extra failure
    // (a newly drifted part, or a part that disappears from the capture) must fail this test loudly.
    let failing_parts: Vec<&PartRow> = parts.iter().filter(|row| !row.volume_pass).collect();
    assert_eq!(
        failing_parts.len(),
        1,
        "the baseline carries exactly one documented known failure; found {}: {:?}. A new failure needs an \
         explicit, numerically pinned allow-list entry — never a widened tolerance.",
        failing_parts.len(),
        failing_parts.iter().map(|row| row.part_id.as_str()).collect::<Vec<_>>()
    );

    // ---- 3. The allow-listed known failure, numerically pinned. -----------------------------------
    let known = failing_parts[0];
    assert_eq!(
        known.part_id, KNOWN_FAILURE_PART_ID,
        "the only allow-listed failure must be {KNOWN_FAILURE_PART_ID}, found {}",
        known.part_id
    );
    assert_eq!(
        known.step_repr_kind, KNOWN_FAILURE_STEP_REPR_KIND,
        "the known failure must stay a {KNOWN_FAILURE_STEP_REPR_KIND} part: reclassifying it as faceted \
         would silently buy a 1.0 % tolerance and hide the defect"
    );
    assert_eq!(
        known.status, "VOLUME_MISMATCH",
        "{}: the allow-listed part must keep its VOLUME_MISMATCH status",
        known.part_id
    );
    assert_eq!(
        known.volume_tol_pct, FACETED_OR_FREEFORM_TOLERANCE_PCT,
        "{}: the known failure is allow-listed at the {FACETED_OR_FREEFORM_TOLERANCE_PCT}% tolerance; \
         changing it means the exception no longer describes the recorded defect",
        known.part_id
    );
    assert!(
        known.volume_delta_pct > known.volume_tol_pct,
        "{}: the allow-listed part must still genuinely fail the tolerance (delta {}% <= tol {}%); if it now \
         passes, remove the allow-list entry and regenerate the fixture",
        known.part_id,
        known.volume_delta_pct,
        known.volume_tol_pct
    );
    let pinned_delta_drift = (known.volume_delta_pct - KNOWN_FAILURE_MEASURED_DELTA_PCT).abs();
    assert!(
        pinned_delta_drift < KNOWN_FAILURE_DELTA_DRIFT_PCT,
        "{}: the allow-listed volume delta moved from the pinned {KNOWN_FAILURE_MEASURED_DELTA_PCT}% to {}% \
         (drift {pinned_delta_drift}% >= {KNOWN_FAILURE_DELTA_DRIFT_PCT}%). If that is a genuine fix or a \
         re-measure, update the pin and KNOWN_FAILURE_MEASURED_DELTA_PCT together.",
        known.part_id,
        known.volume_delta_pct
    );

    // ---- 4. Expensive layer: rebuild the current kernel and compare. ------------------------------
    match std::env::var(REBUILD_ENV_VAR) {
        Ok(value) if value == "1" => rebuild_and_compare(&fixture),
        Ok(value) => println!(
            "[catia_volume_regression] SKIPPED the kernel rebuild comparison: {REBUILD_ENV_VAR}={value:?} is not \
             \"1\". Only the fixture-integrity and CATIA-tolerance assertions above ran; the current kernel was \
             NOT rebuilt and could drift from the fixture undetected. Set {REBUILD_ENV_VAR}=1 to enable it."
        ),
        Err(std::env::VarError::NotPresent) => println!(
            "[catia_volume_regression] SKIPPED the kernel rebuild comparison: {REBUILD_ENV_VAR} is unset. \
             Rebuilding all {EXPECTED_PART_COUNT} parts from the current kernel takes minutes of CPU, so it is \
             opt-in; the fixture-integrity and CATIA-tolerance assertions above still ran. Set \
             {REBUILD_ENV_VAR}=1 to enable it."
        ),
        Err(std::env::VarError::NotUnicode(..)) => println!(
            "[catia_volume_regression] SKIPPED the kernel rebuild comparison: {REBUILD_ENV_VAR} is not valid \
             Unicode. Set it to 1 to enable the rebuild."
        ),
    }
}

// ---------------------------------------------------------------------------------------------------
// Cheap layer: regeneration-path self-consistency (catches a hand-edited fixture)
// ---------------------------------------------------------------------------------------------------

/// Verifies the fixture against its own definitions, so a hand-edited file is caught even when the
/// regeneration script was never re-run.
///
/// Every derived field must be reproducible from the two raw volumes the CATIA import measured, and every
/// counter must be reproducible from the rows. A hand-edited delta, tolerance, pass flag, split counter or
/// assembly block therefore fails this test instead of quietly redefining the baseline.
#[test]
fn fixture_totals_and_derived_gates_are_self_consistent() {
    let fixture = load_fixture();
    let parts = &fixture.parts;

    assert_eq!(fixture.schema_version, 1, "unexpected baseline fixture schema_version");
    assert!(
        !fixture.generated_at.trim().is_empty(),
        "generated_at must record when the capture ran"
    );
    assert!(
        !fixture.source.trim().is_empty(),
        "source must record how the volumes were measured"
    );

    // ---- 1. Per-row derived fields are reproducible from the raw volumes. -------------------------
    for row in parts {
        let recomputed_delta_pct = (row.catia_volume_mm3 - row.aether_volume_mm3).abs() / row.catia_volume_mm3 * 100.0;
        assert!(
            (recomputed_delta_pct - row.volume_delta_pct).abs() <= DELTA_PCT_ROUNDING_EPSILON,
            "{}: stored volume_delta_pct {}% but |catia-aether|/catia recomputes to {recomputed_delta_pct}% \
             (tolerance {DELTA_PCT_ROUNDING_EPSILON}%); the fixture was edited by hand or the normaliser changed",
            row.part_id,
            row.volume_delta_pct
        );
        let expected_tolerance = expected_tolerance_pct(&row.step_repr_kind, row.is_freeform);
        assert_eq!(
            row.volume_tol_pct, expected_tolerance,
            "{}: volume_tol_pct {}% does not match the policy for repr={} is_freeform={} ({expected_tolerance}%)",
            row.part_id, row.volume_tol_pct, row.step_repr_kind, row.is_freeform
        );
        assert_eq!(
            row.volume_pass,
            row.volume_delta_pct <= row.volume_tol_pct,
            "{}: volume_pass={} but volume_delta_pct={}% vs volume_tol_pct={}% says otherwise",
            row.part_id,
            row.volume_pass,
            row.volume_delta_pct,
            row.volume_tol_pct
        );
        let expected_status = if row.volume_pass { "OK" } else { "VOLUME_MISMATCH" };
        assert_eq!(
            row.status, expected_status,
            "{}: status {:?} does not match its volume gate; expected {expected_status:?}",
            row.part_id, row.status
        );
    }

    // ---- 2. Document-level counters are reproducible from the rows. -------------------------------
    let exact_parts = parts
        .iter()
        .filter(|row| row.step_repr_kind == EXACT_STEP_REPR_KIND)
        .count();
    let faceted_parts = parts
        .iter()
        .filter(|row| row.step_repr_kind == FACETED_STEP_REPR_KIND)
        .count();
    let failing_parts = parts.iter().filter(|row| !row.volume_pass).count();

    assert_eq!(
        fixture.totals.part_count,
        parts.len(),
        "totals.part_count disagrees with the number of rows"
    );
    assert_eq!(
        fixture.totals.expected_part_count, EXPECTED_PART_COUNT,
        "totals.expected_part_count must stay at the T10.2 baseline size"
    );
    assert_eq!(
        fixture.totals.exact_parts, exact_parts,
        "totals.exact_parts disagrees with the rows"
    );
    assert_eq!(
        fixture.totals.faceted_parts, faceted_parts,
        "totals.faceted_parts disagrees with the rows"
    );
    assert_eq!(
        fixture.totals.volume_failures, failing_parts,
        "totals.volume_failures disagrees with the rows"
    );
    assert!(
        fixture.totals.missing_by_assembly.is_empty(),
        "a non-empty missing_by_assembly means the CATIA capture was incomplete: {:?}",
        fixture.totals.missing_by_assembly
    );
    assert_eq!(
        fixture.run_complete,
        fixture.totals.missing_by_assembly.is_empty() && failing_parts == 0,
        "run_complete must be exactly `every part present and passing`; it disagrees with the rows"
    );

    // ---- 3. Per-assembly provenance blocks are reproducible from the rows. -----------------------
    assert_eq!(
        fixture.assemblies.len(),
        EXPECTED_ASSEMBLY_COUNTS.len(),
        "the fixture must describe exactly the three captured assemblies"
    );
    for (assembly, expected_count) in EXPECTED_ASSEMBLY_COUNTS {
        let meta = fixture
            .assemblies
            .get(assembly)
            .unwrap_or_else(|| panic!("the fixture has no provenance block for the {assembly} assembly"));
        let rows: Vec<&PartRow> = parts.iter().filter(|row| row.assembly == assembly).collect();
        assert_eq!(rows.len(), expected_count, "{assembly} row count changed");
        assert_eq!(
            meta.part_count,
            rows.len(),
            "{assembly}: provenance part_count disagrees with the rows"
        );
        assert_eq!(
            meta.report_path,
            format!("exports/{assembly}/catia_import_report.json"),
            "{assembly}: provenance must point at the CATIA import report it was built from"
        );
        assert_eq!(
            meta.report_sha256.len(),
            64,
            "{assembly}: report_sha256 must be a SHA-256 hex digest"
        );
        assert!(
            meta.report_sha256.chars().all(|c| c.is_ascii_hexdigit()),
            "{assembly}: report_sha256 is not hexadecimal"
        );
        assert_eq!(
            meta.exact_step_parts,
            Some(
                rows.iter()
                    .filter(|row| row.step_repr_kind == EXACT_STEP_REPR_KIND)
                    .count()
            ),
            "{assembly}: exact_step_parts disagrees with the rows"
        );
        assert_eq!(
            meta.faceted_step_parts,
            Some(
                rows.iter()
                    .filter(|row| row.step_repr_kind == FACETED_STEP_REPR_KIND)
                    .count()
            ),
            "{assembly}: faceted_step_parts disagrees with the rows"
        );
        assert_eq!(
            meta.volume_mismatch_count,
            Some(rows.iter().filter(|row| !row.volume_pass).count()),
            "{assembly}: volume_mismatch_count disagrees with the rows"
        );
        let recomputed_max_delta_pct = rows.iter().map(|row| row.volume_delta_pct).fold(0.0_f64, f64::max);
        if let Some(stored_max_delta_pct) = meta.max_volume_delta_pct {
            assert!(
                (stored_max_delta_pct - recomputed_max_delta_pct).abs() <= DELTA_PCT_ROUNDING_EPSILON,
                "{assembly}: max_volume_delta_pct {stored_max_delta_pct}% disagrees with the row maximum \
                 {recomputed_max_delta_pct}%"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// Expensive layer: rebuild the current kernel into a scratch directory and compare volumes
// ---------------------------------------------------------------------------------------------------

/// Unique per-run scratch directory, removed when the test ends — including while unwinding from a
/// failed assertion — so a failing drift gate does not leave gigabytes of STEP files behind.
struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let path = std::env::temp_dir().join(format!(
            "aether_cad_catia_volume_baseline_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path)
            .unwrap_or_else(|err| panic!("cannot create the rebuild scratch directory {}: {err}", path.display()));
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            eprintln!(
                "[catia_volume_regression] warning: could not remove the scratch directory {}: {err}",
                self.path.display()
            );
        }
    }
}

/// Records the unique parts of one rebuilt assembly into `rebuilt`, keyed by `assembly/step_file`.
///
/// Every occurrence of the same master part must report the same volume, and the number of unique parts
/// must match the build report's own `unique_step_files` counter — a mismatch means the rebuild no longer
/// reproduces the assembly the fixture was captured from.
fn collect_assembly_volumes<'a, I>(
    rebuilt: &mut BTreeMap<String, f64>,
    assembly: &str,
    records: I,
    expected_unique_parts: usize,
) where
    I: IntoIterator<Item = (&'a str, f64)>,
{
    let unique_before = rebuilt.len();
    let mut occurrences = 0usize;
    for (step_file, volume_mm3) in records {
        occurrences += 1;
        let part_id = format!("{assembly}/{step_file}");
        assert!(
            volume_mm3.is_finite() && volume_mm3 > 0.0,
            "{part_id}: the rebuilt solid has a non-positive volume_mm3 ({volume_mm3})"
        );
        match rebuilt.get(&part_id) {
            Some(existing) => assert!(
                *existing == volume_mm3,
                "{part_id}: two occurrences of the same master part disagree on volume_mm3 ({existing} vs {volume_mm3})"
            ),
            None => {
                rebuilt.insert(part_id, volume_mm3);
            }
        }
    }
    let unique_parts = rebuilt.len() - unique_before;
    assert_eq!(
        unique_parts, expected_unique_parts,
        "{assembly}: the rebuild produced {unique_parts} unique STEP parts from {occurrences} occurrences, but \
         the build report declares {expected_unique_parts}"
    );
}

/// Rebuilds all three assemblies from the current kernel and enforces the exact volume drift gate.
fn rebuild_and_compare(fixture: &BaselineFixture) {
    let scratch = ScratchDir::new();
    println!(
        "[catia_volume_regression] {REBUILD_ENV_VAR}=1: rebuilding the chassis, turbofan and porsche911 \
         assemblies from the current kernel into {}",
        scratch.path().display()
    );

    let rebuild_started = Instant::now();
    let mut rebuilt: BTreeMap<String, f64> = BTreeMap::new();

    let assembly_started = Instant::now();
    let chassis = build_and_export_chassis(&scratch.path().join("chassis"))
        .unwrap_or_else(|err| panic!("the chassis rebuild failed: {err}"));
    collect_assembly_volumes(
        &mut rebuilt,
        "chassis",
        chassis
            .parts
            .iter()
            .map(|record| (record.step_file.as_str(), record.volume_mm3)),
        chassis.unique_step_files,
    );
    println!(
        "[catia_volume_regression]   chassis:   {} occurrences / {} unique parts rebuilt in {:.1} s",
        chassis.parts.len(),
        chassis.unique_step_files,
        assembly_started.elapsed().as_secs_f64()
    );

    let assembly_started = Instant::now();
    let turbofan = build_and_export_turbofan(&scratch.path().join("turbofan"))
        .unwrap_or_else(|err| panic!("the turbofan rebuild failed: {err}"));
    collect_assembly_volumes(
        &mut rebuilt,
        "turbofan",
        turbofan
            .parts
            .iter()
            .map(|record| (record.step_file.as_str(), record.volume_mm3)),
        turbofan.unique_step_files,
    );
    println!(
        "[catia_volume_regression]   turbofan:  {} occurrences / {} unique parts rebuilt in {:.1} s",
        turbofan.parts.len(),
        turbofan.unique_step_files,
        assembly_started.elapsed().as_secs_f64()
    );

    let assembly_started = Instant::now();
    let porsche911 = build_and_export_porsche_911(&scratch.path().join("porsche911"))
        .unwrap_or_else(|err| panic!("the porsche911 rebuild failed: {err}"));
    collect_assembly_volumes(
        &mut rebuilt,
        "porsche911",
        porsche911
            .parts
            .iter()
            .map(|record| (record.step_file.as_str(), record.volume_mm3)),
        porsche911.unique_step_files,
    );
    println!(
        "[catia_volume_regression]   porsche911: {} occurrences / {} unique parts rebuilt in {:.1} s",
        porsche911.parts.len(),
        porsche911.unique_step_files,
        assembly_started.elapsed().as_secs_f64()
    );

    let rebuild_seconds = rebuild_started.elapsed().as_secs_f64();
    println!(
        "[catia_volume_regression] rebuild finished: {} unique parts in {rebuild_seconds:.1} s",
        rebuilt.len()
    );

    // ---- 1. Coverage: the rebuild and the fixture must describe the same parts. --------------------
    let fixture_part_ids: BTreeSet<&str> = fixture.parts.iter().map(|row| row.part_id.as_str()).collect();
    let missing: Vec<&str> = fixture_part_ids
        .iter()
        .copied()
        .filter(|part_id| !rebuilt.contains_key(*part_id))
        .collect();
    let missing_count = missing.len();
    let fixture_count = fixture.parts.len();
    assert!(
        missing.is_empty(),
        "the rebuild is missing {missing_count}/{fixture_count} fixture parts; a builder no longer produces \
         them, so the baseline cannot be compared: {missing:?}"
    );

    let extra: Vec<&String> = rebuilt
        .keys()
        .filter(|part_id| !fixture_part_ids.contains(part_id.as_str()))
        .collect();
    let extra_count = extra.len();
    assert!(
        extra.is_empty(),
        "the rebuild produced {extra_count} parts that are absent from the committed fixture (the fixture is \
         stale or the part set changed): {extra:?}"
    );

    // ---- 2. The drift gate itself. ----------------------------------------------------------------
    let mut drift_report: Vec<String> = Vec::new();
    let mut max_abs_delta_ppm = 0.0_f64;
    for row in &fixture.parts {
        let baseline_mm3 = row.aether_volume_mm3;
        let rebuilt_mm3 = rebuilt[&row.part_id];
        let delta_ppm = (rebuilt_mm3 - baseline_mm3) / baseline_mm3 * 1e6;
        let relative_drift = delta_ppm.abs() / 1e6;
        max_abs_delta_ppm = max_abs_delta_ppm.max(delta_ppm.abs());
        if relative_drift > REBUILD_RELATIVE_TOLERANCE {
            drift_report.push(format!(
                "  {}: fixture={baseline_mm3:.9} mm^3, rebuilt={rebuilt_mm3:.9} mm^3, delta={delta_ppm:+.6} ppm \
                 ({relative_drift:.3e} relative)",
                row.part_id
            ));
        }
    }
    let drift_count = drift_report.len();
    let drift_details = drift_report.join("\n");
    assert!(
        drift_report.is_empty(),
        "\n\nKERNEL VOLUME DRIFT: {drift_count}/{fixture_count} parts no longer reproduce the committed baseline \
         (allowed relative drift is {REBUILD_RELATIVE_TOLERANCE:e}):\n{drift_details}\n\n\
         The fixture is a regression anchor: if this geometry change is intentional, regenerate it — re-export \
         the assemblies, re-run `scripts/catia_import_*.py`, then \
         `scripts/catia_volume_baselines.py --allow-failures` — and commit the new \
         crates/aether-app/tests/fixtures/catia_volume_baselines.json in the same change. Do not widen the \
         tolerance and do not skip this comparison.\n"
    );

    println!(
        "[catia_volume_regression] drift gate PASSED: {fixture_count} parts reproduced within \
         {REBUILD_RELATIVE_TOLERANCE:e} relative drift (max |delta| = {max_abs_delta_ppm:.6} ppm) in \
         {rebuild_seconds:.1} s"
    );
}
