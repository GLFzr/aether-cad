#![cfg(feature = "occt")]

//! Export round-trip gate (contract **D6.2**) — the permanent defence against "the body in the
//! STEP file is not the body in memory".
//!
//! Contract D6.1 only gives `is_watertight` as a single-closed-shell proxy (a known false negative
//! for multi-shell bodies, a known false positive for self-intersecting shells), so the *real*
//! export gate is the round trip fixed by contract D6.2:
//!
//! ```text
//! build -> solid_metrics().volume_mm3          the in-memory authority
//!       -> write_step                         the bytes a customer would receive
//!       -> read_step                          the bytes a customer would receive back
//!       -> solid_metrics().volume_mm3          what the file actually describes
//!       -> |after - before| / before < 1e-9    (1e-9, not 1e-6)
//! ```
//!
//! plus the representation rule: the STEP text must declare `MANIFOLD_SOLID_BREP` or
//! `BREP_WITH_VOIDS`, and must not declare `FACETED_BREP` unless the part is listed in
//! `tests/fixtures/faceted_whitelist.json` — which Phase 15A keeps as the empty list
//! `{"entries": []}`, asserted byte-for-byte below.
//!
//! **Why 1e-9 and not 1e-6.** The defect this gate exists for is a *wrong body*, not round-off:
//! the audited P0-1 incident exported the pre-shell parent, so a `49,792 mm^3` shell was written as
//! a `400,000 mm^3` block (relative difference 7.0; regression cover in
//! `aether-kernel/tests/shell_export_honesty.rs`). A wrong body is caught at any sane tolerance,
//! but 1e-6 would still admit a lossy re-representation; the contract fixed 1e-9, and every
//! combination below measures between 0 and 8.4e-11. The tolerance is used verbatim — no test in
//! this file widens it.
//!
//! **The fixtures are rebuilt in memory on every run.** There are no golden STEP files and no
//! golden volumes to go stale: the in-memory body is the authority, and the closed-form volume of
//! each fixture is asserted next to it, so the gate cannot "pass" by comparing two copies of the
//! same wrong number. This is what makes the gate permanent rather than a snapshot of today's
//! output.
//!
//! **What the gate catches** (every class has a negative control here):
//!
//! 1. **a different body exported** — the file describes the parent/pre-feature solid, or a
//!    silently-fallen-back approximation. [`the_gate_would_have_caught_the_un_shelled_export`]
//!    reproduces the real incident: the shelled body's own export passes the gate, the pre-shell
//!    parent's export is rejected at relative difference 7.0.
//! 2. **an unusable export** — `read_step` fails, or the re-imported solid has no readable
//!    metrics. "The file cannot be read back" is a gate failure, never a skip.
//! 3. **a faceted export** — the file is a triangulated approximation (`FACETED_BREP`) instead of
//!    a B-Rep. [`a_faceted_export_is_rejected_unless_whitelisted`] feeds the gate the old analytic
//!    (pre-OCCT) 2-facet fillet export, which really is `FACETED_BREP`, and shows it being
//!    rejected under the empty whitelist while a whitelist entry is the only thing that admits it.
//! 4. **a volume-losing export/reader** — any representation change that moves the volume past
//!    1e-9 relative, including a reader that silently drops geometry.
//!
//! **What it cannot prove:** A/B geometry beyond volume (a same-volume, differently-shaped body
//! would pass this gate; that is what the mesh/face assertions of the T3/T6.5 suites cover), nor
//! semantic validity to a third-party CAD system beyond what `read_step` itself re-reads.

use std::path::PathBuf;

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::auto_kernel::AutoKernel;
use aether_kernel::tessellator::HybridGeometryKernel;
use serde_json::Value;

/// Contract D6.2: relative volume tolerance of the export round trip. Fixed at 1e-9 — this constant
/// must not be widened (a 1e-6 gate would admit lossy re-representations), and it is also the
/// tolerance of the closed-form fixture volumes so there is only one tolerance in this file.
const ROUNDTRIP_REL_TOL: f64 = 1e-9;

/// `100 x 80 x 50` box volume, mm^3.
const BOX_VOLUME_MM3: f64 = 400_000.0;
/// Open `+Z` face, 2 mm inward shell: `400000 - 96*76*48`.
const SHELL_VOLUME_MM3: f64 = 49_792.0;
/// One 80 mm edge filleted r = 6 removes `L*(r^2 - pi*r^2/4) = 80*(36 - 9*pi)`.
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;
const FILLETED_BOX_VOLUME_MM3: f64 = BOX_VOLUME_MM3 - FILLET_REMOVED_MM3;
/// One 80 mm edge chamfered d = 4 removes `L*d^2/2 = 640`.
const CHAMFER_REMOVED_MM3: f64 = 640.0;
const CHAMFERED_BOX_VOLUME_MM3: f64 = BOX_VOLUME_MM3 - CHAMFER_REMOVED_MM3;
/// An r = 5 bore through the 50 mm z thickness removes `pi * r^2 * 50`.
const BORE_RADIUS_MM: f64 = 5.0;
const BORE_HEIGHT_MM: f64 = 50.0;
const BORED_BOX_VOLUME_MM3: f64 =
    BOX_VOLUME_MM3 - std::f64::consts::PI * BORE_RADIUS_MM * BORE_RADIUS_MM * BORE_HEIGHT_MM;
/// Shell then one 50 mm vertical edge filleted r = 1 removes `50*(r^2 - pi*r^2/4)`.
const SHELL_FILLET_VOLUME_MM3: f64 = SHELL_VOLUME_MM3 - 50.0 * (1.0 - std::f64::consts::PI / 4.0);

/// The six feature combinations contract D6.2 requires. `box-shell-fillet` is built in the
/// reachable order (shell, then a fillet that fits the 2 mm wall); see [`build_fixture`].
const FIXTURES: [&str; 6] = [
    "box",
    "box-bore",
    "box-shell",
    "box-fillet",
    "box-chamfer",
    "box-shell-fillet",
];

/// Asserts a relative difference and fails with the measured values, so no tolerance can be quietly
/// relaxed by a future edit: the number is printed on failure.
fn assert_rel_eq(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, \
         relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

/// Selects the `L` mm edge of the top face at `x = min_x` that runs along Y (the same fixture the
/// T3/T4/T5 feature tests use: `EdgeParallel` keeps the four Y-parallel edges, the 10 mm sphere
/// around the midpoint keeps exactly one).
fn top_edge_along_y(midpoint: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: midpoint,
                radius_mm: 10.0,
            },
        ]),
    }
}

/// Selects the open `+Z` face of a box (a plane whose outward normal is `+Z`).
fn top_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 0.5,
            bidirectional: false,
        },
    }
}

/// Selects the outer vertical edge closest to `center`: `EdgeParallel(+Z)` plus a 0.5 mm sphere so
/// the 2 mm-away inner cavity edge of a shelled box is not selected.
fn outer_vertical_edge_near(center: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 0.0, 1.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere { center, radius_mm: 0.5 },
        ]),
    }
}

/// Builds one fixture body from scratch and returns its kernel and handle.
///
/// `box-shell-fillet` is the one combination where the order is not free. Fillet-then-shell is
/// **not reachable** on this backend: OCCT's shell of the filleted body returns the original solid
/// and the backend correctly refuses it (`"shell changed nothing; OCCT returned the original
/// solid"`, contract D4.3), while shell-then-fillet with r = 6 does not fit a 2 mm wall
/// (`"radius=6 does not fit the local geometry"`). The reachable order is therefore shell first,
/// then a true r = 1 rolling-ball fillet on one 50 mm outer vertical edge — both features are real
/// OCCT features and both directions are recorded in `docs/evidence/T6.log`.
fn build_fixture(label: &str) -> (AutoKernel, u64) {
    let kernel = AutoKernel::new();
    let base = || {
        kernel
            .create_box(100.0, 80.0, 50.0, "box")
            .unwrap_or_else(|error| panic!("fixture `{label}`: the base box must build: {error}"))
    };

    let result = match label {
        "box" => Ok(base()),
        "box-bore" => {
            let tool = kernel
                .create_cylinder(
                    BORE_RADIUS_MM,
                    BORE_HEIGHT_MM + 10.0,
                    [50.0, 40.0, -5.0],
                    [0.0, 0.0, 1.0],
                    "bore-tool",
                )
                .unwrap_or_else(|error| panic!("fixture `{label}`: the bore tool must build: {error}"));
            kernel.boolean_op(base(), tool, ConstructiveOpKind::BooleanSubtract, "box-bore")
        }
        "box-shell" => kernel.apply_shell(base(), &top_face_selector(), 2.0, "shell-2mm"),
        "box-fillet" => kernel
            .apply_fillet(base(), &top_edge_along_y([0.0, 40.0, 50.0]), 6.0, "fillet-r6")
            .map(|(handle, _warning)| handle),
        "box-chamfer" => kernel.apply_chamfer(base(), &top_edge_along_y([0.0, 40.0, 50.0]), 4.0, "chamfer-4"),
        "box-shell-fillet" => {
            let shelled = kernel
                .apply_shell(base(), &top_face_selector(), 2.0, "shell-2mm")
                .unwrap_or_else(|error| panic!("fixture `{label}`: the shell must build: {error}"));
            kernel
                .apply_fillet(
                    shelled,
                    &outer_vertical_edge_near([0.0, 0.0, 25.0]),
                    1.0,
                    "fillet-r1-after-shell",
                )
                .map(|(handle, _warning)| handle)
        }
        other => panic!("unknown fixture `{other}`"),
    };
    let handle = result.unwrap_or_else(|error| panic!("fixture `{label}` could not be built: {error}"));
    assert!(
        kernel.fallbacks().is_empty(),
        "fixture `{label}` must be built on its designated primary route, not through a recorded \
         backend fallback: {:?}",
        kernel.fallbacks()
    );
    (kernel, handle)
}

/// Asserts the closed-form volume of a fixture before it is exported. This is what keeps the gate
/// from comparing two copies of the same degenerate body: the in-memory body is checked against
/// arithmetic, not against itself.
fn assert_fixture_volume(label: &str, volume_mm3: f64) {
    let (expected, rel_tol) = match label {
        "box" => (BOX_VOLUME_MM3, ROUNDTRIP_REL_TOL),
        "box-bore" => (BORED_BOX_VOLUME_MM3, ROUNDTRIP_REL_TOL),
        "box-shell" => (SHELL_VOLUME_MM3, ROUNDTRIP_REL_TOL),
        "box-fillet" => (FILLETED_BOX_VOLUME_MM3, ROUNDTRIP_REL_TOL),
        "box-chamfer" => (CHAMFERED_BOX_VOLUME_MM3, ROUNDTRIP_REL_TOL),
        "box-shell-fillet" => (SHELL_FILLET_VOLUME_MM3, ROUNDTRIP_REL_TOL),
        other => panic!("unknown fixture `{other}`"),
    };
    assert_rel_eq(
        volume_mm3,
        expected,
        rel_tol,
        &format!("fixture `{label}` volume before export"),
    );
}

/// The STEP representation tags contract D6.2 constrains.
#[derive(Debug, Clone, Copy, Default)]
struct BrepTags {
    manifold_solid_brep: bool,
    brep_with_voids: bool,
    faceted_brep: bool,
}

impl BrepTags {
    fn of(step_text: &str) -> Self {
        Self {
            manifold_solid_brep: step_text.contains("MANIFOLD_SOLID_BREP"),
            brep_with_voids: step_text.contains("BREP_WITH_VOIDS"),
            faceted_brep: step_text.contains("FACETED_BREP"),
        }
    }

    /// The representation half of the D6.2 gate. Returns every violated rule as a message.
    ///
    /// A payload is one representation or the other: a `FACETED_BREP` export is a triangulation, and
    /// contract D6.2 admits it only for a part named in the allow-list (which is why a whitelisted
    /// entry suppresses this rule instead of tripping the MANIFOLD rule instead). Everything that is
    /// not faceted must be a real B-Rep: `MANIFOLD_SOLID_BREP` or `BREP_WITH_VOIDS`.
    fn violations(self, label: &str, whitelist: &FacetedWhitelist) -> Vec<String> {
        let mut violations = Vec::new();
        if self.faceted_brep {
            if !whitelist.allows(label) {
                violations.push(format!(
                    "{label}: the STEP export declares FACETED_BREP and `{label}` is not listed in \
                     tests/fixtures/faceted_whitelist.json; a triangulated export is not a B-Rep \
                     export (contract D6.2)"
                ));
            }
        } else if !self.manifold_solid_brep && !self.brep_with_voids {
            violations.push(format!(
                "{label}: the STEP export declares neither MANIFOLD_SOLID_BREP nor BREP_WITH_VOIDS, \
                 so it is not a B-Rep solid export (contract D6.2)"
            ));
        }
        violations
    }
}

/// The `FACETED_BREP` allow-list (contract D6.2). Phase 15A ships it empty.
#[derive(Debug)]
struct FacetedWhitelist {
    entries: Vec<String>,
}

impl FacetedWhitelist {
    fn from_json(text: &str) -> Result<Self, String> {
        let value: Value =
            serde_json::from_str(text).map_err(|error| format!("the faceted whitelist is not valid JSON: {error}"))?;
        let entries = value
            .get("entries")
            .and_then(Value::as_array)
            .ok_or_else(|| "the faceted whitelist must be a JSON object with an `entries` array".to_string())?;
        let entries = entries
            .iter()
            .map(|entry| {
                entry
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("every faceted whitelist entry must be a string, got {entry}"))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self { entries })
    }

    fn allows(&self, label: &str) -> bool {
        self.entries.iter().any(|entry| entry == label)
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The whitelist lives next to the test suite, resolved from the crate manifest so the gate does
/// not depend on the process working directory.
fn faceted_whitelist_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/faceted_whitelist.json")
}

/// Reads and parses the allow-list; returns the raw text too so the empty-list rule can be asserted
/// byte-for-byte.
fn load_faceted_whitelist() -> (String, FacetedWhitelist) {
    let path = faceted_whitelist_path();
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let whitelist = FacetedWhitelist::from_json(&raw).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    (raw, whitelist)
}

/// One D6.2 gate run: the payload, what came back, and every rule it violated. `failures.is_empty()`
/// is the verdict — a non-empty list is a gate failure, never a warning to be ignored.
#[derive(Debug)]
struct ExportGateReport {
    label: String,
    step_bytes: usize,
    tags: BrepTags,
    expected_volume_mm3: f64,
    reimported_volume_mm3: Option<f64>,
    roundtrip_relative_error: Option<f64>,
    failures: Vec<String>,
}

impl ExportGateReport {
    fn failed_before_export(label: &str, expected_volume_mm3: f64, failure: String) -> Self {
        Self {
            label: label.to_string(),
            step_bytes: 0,
            tags: BrepTags::default(),
            expected_volume_mm3,
            reimported_volume_mm3: None,
            roundtrip_relative_error: None,
            failures: vec![failure],
        }
    }

    fn passed(&self) -> bool {
        self.failures.is_empty()
    }

    /// One line of evidence: every number the gate decided on.
    fn evidence_line(&self) -> String {
        let reimported = match self.reimported_volume_mm3 {
            Some(volume) => format!("{volume:.12}"),
            None => "unavailable".to_string(),
        };
        let relative = match self.roundtrip_relative_error {
            Some(error) => format!("{error:.3e}"),
            None => "unavailable".to_string(),
        };
        let verdict = if self.passed() { "PASS" } else { "FAIL" };
        format!(
            "[T6] {}: in_memory={:.12} mm3 reimported={reimported} mm3 relative_error={relative} \
             tolerance={ROUNDTRIP_REL_TOL:.1e} step_bytes={} manifold_solid_brep={} \
             brep_with_voids={} faceted_brep={} verdict={verdict}",
            self.label,
            self.expected_volume_mm3,
            self.step_bytes,
            self.tags.manifold_solid_brep,
            self.tags.brep_with_voids,
            self.tags.faceted_brep,
        )
    }
}

/// The D6.2 gate for an explicit STEP payload and the volume the caller believes it holds.
///
/// This is the whole gate: representation rule, `read_step` (a parse failure is a gate failure), the
/// re-imported volume, and the 1e-9 relative comparison against the in-memory authority.
fn check_step_payload(
    kernel: &AutoKernel,
    step_bytes: &[u8],
    expected_volume_mm3: f64,
    label: &str,
    whitelist: &FacetedWhitelist,
) -> ExportGateReport {
    let mut report = ExportGateReport {
        label: label.to_string(),
        step_bytes: step_bytes.len(),
        tags: BrepTags::default(),
        expected_volume_mm3,
        reimported_volume_mm3: None,
        roundtrip_relative_error: None,
        failures: Vec::new(),
    };

    if step_bytes.is_empty() {
        report.failures.push(format!(
            "{label}: the export produced 0 bytes; there is nothing to read back"
        ));
        return report;
    }
    let step_text = String::from_utf8_lossy(step_bytes);
    report.tags = BrepTags::of(&step_text);
    report.failures.extend(report.tags.violations(label, whitelist));

    if !expected_volume_mm3.is_finite() || expected_volume_mm3 <= 0.0 {
        report.failures.push(format!(
            "{label}: the in-memory volume is {expected_volume_mm3}, so there is no authority for \
             the round-trip comparison"
        ));
        return report;
    }

    match kernel.read_step(step_bytes) {
        Ok(reimported_handle) => match kernel.solid_metrics(reimported_handle) {
            Ok(metrics) => {
                let reimported = metrics.volume_mm3;
                report.reimported_volume_mm3 = Some(reimported);
                let relative = (reimported - expected_volume_mm3).abs() / expected_volume_mm3.abs();
                report.roundtrip_relative_error = Some(relative);
                if relative >= ROUNDTRIP_REL_TOL {
                    report.failures.push(format!(
                        "{label}: the STEP file does not describe the body that was exported: the \
                         read-back volume is {reimported:.12} mm3 but the in-memory volume is \
                         {expected_volume_mm3:.12} mm3 (relative difference {relative:.3e} >= \
                         {ROUNDTRIP_REL_TOL:.1e}, contract D6.2)"
                    ));
                }
            }
            Err(error) => report.failures.push(format!(
                "{label}: the re-imported solid has no readable metrics: {error}"
            )),
        },
        Err(error) => report.failures.push(format!(
            "{label}: read_step refused the exported STEP ({error}); an export that cannot be read \
             back is unusable (contract D6.2/D11)"
        )),
    }
    report
}

/// The D6.2 gate for an in-memory handle: its own `write_step` bytes are the payload and its own
/// `solid_metrics` volume is the authority.
fn gate_exported_handle(
    kernel: &AutoKernel,
    handle: u64,
    label: &str,
    whitelist: &FacetedWhitelist,
) -> ExportGateReport {
    let expected_volume_mm3 = match kernel.solid_metrics(handle) {
        Ok(metrics) => metrics.volume_mm3,
        Err(error) => {
            return ExportGateReport::failed_before_export(
                label,
                0.0,
                format!("{label}: the in-memory solid has no readable metrics: {error}"),
            )
        }
    };
    match kernel.write_step(handle) {
        Ok(step_bytes) => check_step_payload(kernel, &step_bytes, expected_volume_mm3, label, whitelist),
        Err(error) => ExportGateReport::failed_before_export(
            label,
            expected_volume_mm3,
            format!("{label}: write_step failed ({error}); there is no export to gate"),
        ),
    }
}

#[test]
fn every_feature_combination_roundtrips_within_1e_9() {
    // Contract D6.2, positive matrix: every feature combination the product can produce must
    // survive write_step -> read_step with < 1e-9 relative volume difference and a B-Rep
    // representation (no FACETED_BREP). A failure here means the export of a legitimate part is
    // not usable, which blocks the whole OCCT authority claim.
    let (_raw, whitelist) = load_faceted_whitelist();
    let mut measured: Vec<(&str, f64)> = Vec::new();

    for label in FIXTURES {
        let (kernel, handle) = build_fixture(label);
        let in_memory_volume_mm3 = kernel
            .solid_metrics(handle)
            .unwrap_or_else(|error| panic!("fixture `{label}`: in-memory metrics must exist: {error}"))
            .volume_mm3;
        assert_fixture_volume(label, in_memory_volume_mm3);

        let report = gate_exported_handle(&kernel, handle, label, &whitelist);
        println!("{}", report.evidence_line());
        assert!(
            report.passed(),
            "the D6.2 export round-trip gate rejected `{label}`:\n{report:#?}"
        );

        let relative = report
            .roundtrip_relative_error
            .expect("a passed gate must have measured a round-trip relative error");
        assert!(
            relative < ROUNDTRIP_REL_TOL,
            "`{label}`: the STEP round trip moved the volume by {relative:.3e} relative, which is \
             not below the contract D6.2 tolerance {ROUNDTRIP_REL_TOL:.1e}"
        );
        assert!(
            report.tags.manifold_solid_brep || report.tags.brep_with_voids,
            "`{label}`: the STEP export must declare MANIFOLD_SOLID_BREP or BREP_WITH_VOIDS, got \
             {:?}",
            report.tags
        );
        assert!(
            !report.tags.faceted_brep,
            "`{label}`: the STEP export is a FACETED_BREP triangulation, not a B-Rep (contract D6.2)"
        );
        measured.push((label, relative));
    }

    println!("[T6] six-combination round-trip relative errors: {measured:?}");
    assert_eq!(measured.len(), FIXTURES.len(), "every combination must be gated");
}

#[test]
fn the_gate_would_have_caught_the_un_shelled_export() {
    // Negative control for the audited P0-1 incident, executable: the in-memory body is a
    // 49,792 mm^3 open-top 2 mm shell, but the STEP payload handed to the gate is the *pre-shell
    // parent block* (400,000 mm^3). The gate must fail, and it must fail on the round-trip volume
    // rule — not incidentally on a parse error. Without this control the positive matrix would not
    // prove that the gate has any detection power at all.
    let (_raw, whitelist) = load_faceted_whitelist();
    let kernel = AutoKernel::new();
    let parent = kernel
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("the parent box must build");
    let shelled = kernel
        .apply_shell(parent, &top_face_selector(), 2.0, "shell-2mm")
        .expect("the 2 mm open-top shell must build");
    let shelled_volume_mm3 = kernel
        .solid_metrics(shelled)
        .expect("the shelled body must have metrics")
        .volume_mm3;
    assert_rel_eq(
        shelled_volume_mm3,
        SHELL_VOLUME_MM3,
        1e-9,
        "the shelled body volume is the in-memory authority of this negative control",
    );

    // Positive control first: the shelled body's own export does pass the same gate. The negative
    // control is only meaningful against a gate that accepts the correct file.
    let correct = gate_exported_handle(&kernel, shelled, "box-shell (correct export)", &whitelist);
    println!("{}", correct.evidence_line());
    assert!(
        correct.passed(),
        "the shelled body's own export must pass the gate:\n{correct:#?}"
    );

    // The accident: export the pre-shell parent instead.
    let un_shelled_step = kernel.write_step(parent).expect("the parent box must export");
    let accident = check_step_payload(
        &kernel,
        &un_shelled_step,
        shelled_volume_mm3,
        "box-shell (un-shelled export)",
        &whitelist,
    );
    println!("{}", accident.evidence_line());
    assert!(
        !accident.passed(),
        "the gate accepted the pre-shell parent's STEP as the export of the 49,792 mm^3 shell; the \
         D6.2 gate would not have caught the original P0-1 incident:\n{accident:#?}"
    );

    let relative = accident
        .roundtrip_relative_error
        .expect("the gate must have measured the round-trip volume of the substituted STEP");
    assert!(
        relative > ROUNDTRIP_REL_TOL,
        "the substituted export differs by {relative:.3e} relative, which does not exceed the \
         {ROUNDTRIP_REL_TOL:.1e} tolerance; this control proves nothing"
    );
    let reimported_volume_mm3 = accident
        .reimported_volume_mm3
        .expect("the gate must have imported the substituted STEP");
    assert_rel_eq(
        reimported_volume_mm3,
        BOX_VOLUME_MM3,
        1e-9,
        "the substituted STEP really describes the 400,000 mm^3 parent block (not some parse artefact)",
    );
    assert!(
        accident
            .failures
            .iter()
            .any(|failure| failure.contains("does not describe the body that was exported")),
        "the negative control must be caught by the round-trip volume rule, got: {:?}",
        accident.failures
    );
    println!(
        "[T6] negative control: shell in memory {shelled_volume_mm3:.12} mm3, un-shelled file \
         {reimported_volume_mm3:.12} mm3, relative difference {relative:.6} (> {ROUNDTRIP_REL_TOL:.1e}) \
         — caught"
    );
}

#[test]
fn a_faceted_export_is_rejected_unless_whitelisted() {
    // Contract D6.2, representation gate: a faceted export is a triangulation, not the B-Rep the
    // product claims to deliver. Phase 15A requires the allow-list to be the empty list, so every
    // one of the six combinations must export MANIFOLD_SOLID_BREP (or BREP_WITH_VOIDS) and no
    // FACETED_BREP, and the gate must reject a real FACETED_BREP payload.
    let (raw, whitelist) = load_faceted_whitelist();
    assert_eq!(
        raw, "{\"entries\": []}",
        "Phase 15A requires tests/fixtures/faceted_whitelist.json to be exactly the empty list \
         `{{\"entries\": []}}` (contract D6.2); adding entries is a contract change, not a test fix"
    );
    assert!(
        whitelist.is_empty(),
        "the parsed faceted whitelist must be empty in Phase 15A, got {whitelist:?}"
    );
    assert!(
        !whitelist.allows("box"),
        "the empty whitelist must not admit any part, got {whitelist:?}"
    );

    for label in FIXTURES {
        let (kernel, handle) = build_fixture(label);
        let step_bytes = kernel
            .write_step(handle)
            .unwrap_or_else(|error| panic!("fixture `{label}` must export: {error}"));
        let step_text = String::from_utf8_lossy(&step_bytes);
        let tags = BrepTags::of(&step_text);
        println!(
            "[T6] faceted-whitelist check `{label}`: step_bytes={} manifold_solid_brep={} \
             brep_with_voids={} faceted_brep={}",
            step_bytes.len(),
            tags.manifold_solid_brep,
            tags.brep_with_voids,
            tags.faceted_brep
        );
        assert!(
            tags.manifold_solid_brep || tags.brep_with_voids,
            "`{label}`: the STEP export must declare MANIFOLD_SOLID_BREP or BREP_WITH_VOIDS, got {tags:?}"
        );
        assert!(
            !tags.faceted_brep,
            "`{label}`: the STEP export contains FACETED_BREP; the whitelist is empty, so the gate \
             must reject it (contract D6.2)"
        );
        assert!(
            tags.violations(label, &whitelist).is_empty(),
            "`{label}`: the representation gate must pass under the empty whitelist, got {:?}",
            tags.violations(label, &whitelist)
        );

        // And the full gate agrees (the representation rule is one of its checks).
        let report = gate_exported_handle(&kernel, handle, label, &whitelist);
        assert!(
            report.passed(),
            "the D6.2 gate must accept `{label}` (it is a B-Rep export):\n{report:#?}"
        );
    }

    // The defect the whitelist exists for, as a real payload: before OCCT, the analytic backend's
    // "fillet" is a 2-facet prism approximation, so its export is an honest FACETED_BREP triangulation.
    // The gate must reject exactly that under the empty whitelist.
    let analytic = HybridGeometryKernel::new();
    let analytic_base = analytic
        .create_box(100.0, 80.0, 50.0, "analytic-box")
        .expect("the analytic box must build");
    let (analytic_fillet, warning) = analytic
        .apply_fillet(
            analytic_base,
            &top_edge_along_y([0.0, 40.0, 50.0]),
            6.0,
            "analytic-fillet",
        )
        .expect("the analytic 2-facet fillet must build");
    assert!(
        warning.is_none(),
        "a successful analytic fillet carries no self-healing warning, got {warning:?}"
    );
    let analytic_volume_mm3 = analytic
        .solid_metrics(analytic_fillet)
        .expect("the analytic fillet must have metrics")
        .volume_mm3;
    let analytic_step = analytic
        .write_step(analytic_fillet)
        .expect("the analytic fillet must export");
    let analytic_text = String::from_utf8_lossy(&analytic_step);
    let analytic_tags = BrepTags::of(&analytic_text);
    println!(
        "[T6] analytic (pre-OCCT) 2-facet fillet: volume={analytic_volume_mm3:.12} \
         step_bytes={} manifold_solid_brep={} brep_with_voids={} faceted_brep={}",
        analytic_step.len(),
        analytic_tags.manifold_solid_brep,
        analytic_tags.brep_with_voids,
        analytic_tags.faceted_brep
    );
    assert!(
        analytic_tags.faceted_brep,
        "control: the analytic 2-facet fillet must really export FACETED_BREP; otherwise this \
         negative control proves nothing (tags {analytic_tags:?})"
    );

    let reader = AutoKernel::new();
    let rejected = check_step_payload(
        &reader,
        &analytic_step,
        analytic_volume_mm3,
        "analytic-fillet",
        &whitelist,
    );
    println!("{}", rejected.evidence_line());
    assert!(
        !rejected.passed(),
        "the gate accepted an un-whitelisted FACETED_BREP export (contract D6.2):\n{rejected:#?}"
    );
    assert!(
        rejected.failures.iter().any(|failure| failure.contains("FACETED_BREP")),
        "the rejection must name the FACETED_BREP rule, got: {:?}",
        rejected.failures
    );

    // Whitelist semantics: an entry naming the part is the only thing that suppresses this rule —
    // and it admits only the part it names. (Built in memory: the fixture file itself stays empty.)
    let permissive = FacetedWhitelist::from_json(r#"{"entries": ["analytic-fillet"]}"#)
        .expect("an in-memory whitelist document must parse");
    assert!(
        analytic_tags.violations("analytic-fillet", &permissive).is_empty(),
        "a whitelisted label must no longer fail the FACETED_BREP rule, got {:?}",
        analytic_tags.violations("analytic-fillet", &permissive)
    );
    assert!(
        !analytic_tags.violations("box-shell-fillet", &permissive).is_empty(),
        "a whitelist entry must admit only the part it names, not every faceted export"
    );
}
