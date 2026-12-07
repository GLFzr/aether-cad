//! WP-K9 (review round 1, suggestion S2): runtime tests for the **OCCT** half of the tolerance
//! surface — `tolerance_report` and `sew_solid` on `OcctKernel`.
//!
//! The first submission only *compiled* these two implementations; the product tests cover the
//! snapshot they feed but never called the OCCT members directly. These tests close that gap:
//!
//! * `occt_tolerance_report_is_body_level_precision_confusion` — contract v3.7 D20.4: the body
//!   level value is `Precision::Confusion() = 1e-7 mm`, the per-entity lists are empty **on
//!   purpose** (cadrum exposes no `BRep_Tool::Tolerance`) and the `note` names that limitation. An
//!   unknown handle is refused rather than answered with the backend default.
//! * `occt_sew_is_a_real_sew_and_states_what_it_cannot_measure` — contract v3.7 D20.3: sewing a
//!   closed box through `cadrum::Solid::sew` returns a **new** handle with the same volume, the
//!   report is validated, `Status::Sealed` is only claimed because OCCT itself reported one closed
//!   shell (contract D6), and — crucially — `accounting` says the per-gap numbers are unavailable
//!   instead of pretending the zeros mean "there was nothing to sew".
//! * `occt_sew_refuses_bad_targets` — invalid targets and unknown handles are `Err`, never a
//!   silent no-op.

#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_contracts::{SewStatusContract, ToleranceSourceContract};
use aether_kernel_occt::OcctKernel;

fn occt_box() -> (OcctKernel, u64) {
    let kernel = OcctKernel::new();
    let handle = kernel
        .create_box(100.0, 80.0, 50.0, "wp_k9_occt")
        .expect("OCCT must create a box");
    (kernel, handle)
}

#[test]
fn occt_tolerance_report_is_body_level_precision_confusion() {
    let (kernel, handle) = occt_box();
    let report = kernel
        .tolerance_report(handle)
        .expect("an OCCT-owned body must be able to report its tolerance");
    report.validate().expect("the report must satisfy contract D20.1");
    assert_eq!(
        report.solid_tolerance_mm, 1e-7,
        "OCCT's Precision::Confusion is 1e-7 mm"
    );
    assert_eq!(report.max_entity_tolerance_mm, 1e-7);
    assert_eq!(report.tolerance_source, ToleranceSourceContract::OcctDefault);
    assert!(
        report.face_tolerances.is_empty() && report.edge_tolerances.is_empty() && report.vertex_tolerances.is_empty(),
        "per-entity tolerances must be EMPTY, not fabricated: the cadrum bridge exposes no BRep_Tool::Tolerance"
    );
    let note = report
        .note
        .as_deref()
        .expect("the OCCT report must state its limitation in `note`");
    assert!(
        note.contains("BRep_Tool::Tolerance"),
        "the note must name the real limitation, got: {note}"
    );
    assert!(
        report.stored_topological_tolerance_mm.is_none(),
        "the OCCT bridge cannot read the stored topological record either"
    );
    // An unknown handle is refused: the backend must not answer "1e-7" for a body that does not exist.
    let error = kernel
        .tolerance_report(9_999)
        .expect_err("an unknown handle must be an error");
    assert!(error.contains("9999"), "the error must name the handle: {error}");
}

#[test]
fn occt_sew_is_a_real_sew_and_states_what_it_cannot_measure() {
    let (kernel, handle) = occt_box();
    let before = kernel.solid_metrics(handle).expect("box metrics").volume_mm3;
    let (sewn, report) = kernel
        .sew_solid(handle, 1e-6)
        .expect("sewing a closed box through OCCT must succeed");
    report.validate().expect("the report must satisfy contract D20.3");
    assert_ne!(sewn, handle, "sew_solid must return a NEW handle (contract D20.3.4)");
    assert_eq!(report.backend, "occt");
    assert_eq!(report.target_tolerance_mm, 1e-6);
    // `Sealed` is claimed because OCCT's own sewing operator reported one closed shell (contract D6);
    // it is not a guess.
    assert_eq!(report.status, SewStatusContract::Sealed);
    assert!(report.warning.is_none());
    // The bridge cannot count gaps: the four counters are structurally zero, and `accounting` is
    // what carries the honesty ("unavailable", not "there was nothing to sew").
    assert_eq!(report.gaps_found, 0);
    assert_eq!(report.gaps_absorbed, 0);
    assert_eq!(report.gaps_remaining, 0);
    assert_eq!(report.max_residual_mm, 0.0);
    assert!(
        report.accounting.starts_with("unavailable:"),
        "the OCCT report must declare its accounting unavailable, got: {}",
        report.accounting
    );
    assert!(
        report.accounting.contains("sewing diagnostics") || report.accounting.contains("cadrum"),
        "the accounting limitation must name its cause: {}",
        report.accounting
    );
    // The sewn body is the same solid: a closed box has no gap to absorb.
    let after = kernel.solid_metrics(sewn).expect("sewn metrics").volume_mm3;
    let rel = (after - before).abs() / before.max(1.0);
    assert!(
        rel < 1e-9,
        "sewing a closed box must preserve its volume, rel {rel:.3e}"
    );
}

#[test]
fn occt_refuses_to_sew_single_face_closed_bodies() {
    // OCCT's sewing operator needs boundary edges. A closed MULTI-face body (box: six faces) is
    // sewable, while a closed SINGLE-face body (sphere / torus) has no boundary edge at all and is
    // refused with the reason spelled out. This is the boundary the report states as a limit, so it
    // is pinned by a test instead of a prose claim.
    let kernel = OcctKernel::new();
    let box_handle = kernel
        .create_box(100.0, 80.0, 50.0, "k9_sew_box")
        .expect("OCCT must create a box");
    let (_, report) = kernel
        .sew_solid(box_handle, 1e-6)
        .expect("a six-face closed body is sewable");
    assert_eq!(report.status, SewStatusContract::Sealed);

    let sphere = kernel
        .sphere_solid(10.0, [0.0, 0.0, 0.0], "k9_sew_sphere")
        .expect("OCCT must create a sphere");
    let error = kernel
        .sew_solid(sphere, 1e-6)
        .expect_err("a single-face closed sphere has no boundary edge to sew and must be refused");
    assert!(
        error.contains("closed shell"),
        "the refusal must state the real reason (no closed shell from sewing), got: {error}"
    );

    let torus = kernel
        .torus_solid(20.0, 5.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "k9_sew_torus")
        .expect("OCCT must create a torus");
    assert!(
        kernel.sew_solid(torus, 1e-6).is_err(),
        "a single-face closed torus has no boundary edge to sew and must be refused"
    );
}

#[test]
fn occt_sew_refuses_bad_targets() {
    let (kernel, handle) = occt_box();
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 5.0] {
        assert!(
            kernel.sew_solid(handle, bad).is_err(),
            "sew_solid must refuse the invalid target {bad} instead of silently doing something else"
        );
    }
}

#[test]
fn occt_sew_refuses_unknown_handles() {
    let (kernel, _handle) = occt_box();
    let error = kernel
        .sew_solid(9_999, 1e-6)
        .expect_err("an unknown handle must be an error");
    assert!(error.contains("9999"), "the error must name the handle: {error}");
}
