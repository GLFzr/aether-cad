//! WP-K9 / register R24 — the tolerance report on the **product** surface (contract v3.7 D20.1/D20.5).
//!
//! The kernel criteria (`crates/aether-kernel/tests/wp_k9_tolerance.rs`) prove the combination rules
//! and the sewing accounting. This file proves the other half: the shipped `/api/evaluate` snapshot
//! — the object the workbench and any script reads — actually **carries** the tolerance report, and
//! that what it carries is derived from the operation chain rather than written as a constant.
//!
//! The three lie-classes these tests exist to catch:
//!
//! 1. the field is absent / `null` on a backend-produced snapshot;
//! 2. the field is a constant that never propagates (a box and a box-minus-step would both say
//!    `1e-9`), which [`tolerance_propagates_through_a_boolean_step_on_the_product_path`] rejects;
//! 3. the reported source does not follow the handle's owning backend
//!    ([`box_stays_analytic_owned_in_the_occt_build`] and
//!    [`occt_owned_body_reports_precision_confusion`], both `--features occt`).
//!
//! These are the same numbers the Gate-S draft
//! `docs/evidence/waves/WP-K9/gate_s_cases_draft.json` asserts through the HTTP driver.
#![cfg_attr(not(feature = "occt"), allow(dead_code))]

use aether_app::server::LiveAppBackend;
use serde_json::Value;

/// Plain analytic box — the box primitive is analytic-first in both builds (contract D16 #1).
const BOX_SOURCE: &str = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";
/// A box with one real boolean cut, written the way the frozen models write it (the pipeline is
/// attached to the declaration, as in `docs/evidence/deep_test/models/iso_b2_pocket.aether`):
/// snapshot 0 = box, 1 = the extruded tool, 2 = the boolean result.
const BOX_WITH_POCKET_SOURCE: &str = concat!(
    "let pocket = extrude(width = 20.0mm, depth = 20.0mm, distance = 60.0mm, ",
    "origin = [10mm, 10mm, -5mm], normal = [0mm, 0mm, 1mm]);
",
    "let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm) ",
    "|> boolean_subtract(tool = pocket);"
);
/// A body forced onto the OCCT backend by a true rolling-ball fillet (contract D16 #11). It is shipped
/// as a fixture so the Gate-S draft and this test read the very same model.
const OCCT_OWNED_SOURCE: &str = include_str!("../../../docs/evidence/waves/WP-K9/fixtures/wp_k9_fillet_box.aether");

/// `POST /api/evaluate` and return the parsed JSON body.
fn evaluate(source: &str) -> Value {
    let backend = LiveAppBackend::new();
    let (status, content_type, body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        serde_json::to_vec(&serde_json::json!({ "source_code": source }))
            .unwrap()
            .as_slice(),
    );
    assert_eq!(
        status,
        200,
        "/api/evaluate must answer 200 for a valid model; body: {}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(content_type, "application/json");
    serde_json::from_slice::<Value>(&body)
        .unwrap_or_else(|error| panic!("/api/evaluate answered a non-JSON body: {error}"))
}

fn snapshot_tolerance(body: &Value, step: usize) -> Value {
    let snapshot = body["snapshots"]
        .get(step)
        .unwrap_or_else(|| panic!("the evaluate response has no snapshot {step}: {body}"));
    snapshot
        .get("tolerances")
        .unwrap_or_else(|| panic!("snapshot {step} carries no `tolerances` report (contract v3.7 D20.1): {snapshot}"))
        .clone()
}

fn as_f64(value: &Value, what: &str) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{what} must be a number, got {value}"))
}

#[test]
fn tolerance_is_reported_on_the_evaluate_snapshot() {
    let body = evaluate(BOX_SOURCE);
    let tolerance = snapshot_tolerance(&body, 0);
    // Contract v3.7 D20.4: the analytic closed-form pipeline reports 1e-9 mm.
    assert_eq!(
        as_f64(&tolerance["solid_tolerance_mm"], "solid_tolerance_mm"),
        1e-9,
        "the analytic backend must report its documented 1e-9 mm tolerance: {tolerance}"
    );
    assert_eq!(
        as_f64(&tolerance["max_entity_tolerance_mm"], "max_entity_tolerance_mm"),
        1e-9
    );
    assert_eq!(tolerance["tolerance_source"], "analytic_exact");
    assert!(
        tolerance["note"].is_null(),
        "a complete report must not carry a note: {tolerance}"
    );
    // The rule statement is a human-readable sentence, not an empty string.
    let rule = tolerance["rule"].as_str().expect("rule must be a string");
    assert!(
        rule.contains("1.000e-9"),
        "the rule must quote the measured value: {rule}"
    );
    // The report may not disturb the delivery: the box still measures 400000 mm^3.
    let volume = as_f64(&body["snapshots"][0]["volume_after_mm3"], "volume_after_mm3");
    assert!(
        (volume - 400_000.0).abs() < 1e-6,
        "volume must stay 400000 mm^3, got {volume}"
    );
}

#[test]
fn tolerance_propagates_through_a_boolean_step_on_the_product_path() {
    let body = evaluate(BOX_WITH_POCKET_SOURCE);
    let first = snapshot_tolerance(&body, 0);
    let second = snapshot_tolerance(&body, 2);
    assert_eq!(first["tolerance_source"], "analytic_exact");
    assert_eq!(as_f64(&first["solid_tolerance_mm"], "step 0 tolerance"), 1e-9);
    // Contract v3.7 D20.2.1: max(base, tool) + 1e-9 = 2e-9, with the propagated source. This is the
    // assertion a "constant written on every snapshot" implementation cannot pass.
    assert_eq!(
        as_f64(&second["solid_tolerance_mm"], "step 2 (boolean) tolerance"),
        2e-9,
        "a boolean step must report max(1e-9, 1e-9) + 1e-9 = 2e-9, not a constant: {second}"
    );
    assert_eq!(second["tolerance_source"], "propagated_boolean");
    assert!(
        as_f64(&second["solid_tolerance_mm"], "step 2 (boolean) tolerance")
            > as_f64(&first["solid_tolerance_mm"], "step 0 tolerance"),
        "the boolean step's tolerance must grow by one round-off step"
    );
}

#[test]
fn tolerance_report_does_not_disturb_the_delivery() {
    let body = evaluate(BOX_SOURCE);
    let snapshot = &body["snapshots"][0];
    // The additive field must not change any delivered number (this is the regression guard for the
    // whole work package: the tolerance model is reporting, not remodelling).
    assert!(snapshot["is_watertight"].as_bool().unwrap_or(false));
    let volume = as_f64(&snapshot["volume_after_mm3"], "volume_after_mm3");
    assert!((volume - 400_000.0).abs() < 1e-6);
    let bbox_max = snapshot["bbox_max_mm"].as_array().expect("bbox_max_mm");
    assert_eq!(bbox_max.len(), 3);
    assert!((as_f64(&bbox_max[0], "bbox_x") - 100.0).abs() < 1e-9);
    // Every face/edge metadata row is still emitted; the tolerance report is a sibling, not a
    // replacement.
    assert!(!snapshot["faces"].as_array().expect("faces").is_empty());
    assert!(!snapshot["edges"].as_array().expect("edges").is_empty());
}

#[cfg(feature = "occt")]
#[test]
fn box_stays_analytic_owned_in_the_occt_build() {
    // Contract D16 R1: routing follows the *handle*, not the build. A plain box is analytic-first in
    // both builds, so the OCCT build must still report the analytic 1e-9 — an implementation that
    // switches the reported tolerance on the build-wide feature flag would fail here.
    let body = evaluate(BOX_SOURCE);
    let tolerance = snapshot_tolerance(&body, 0);
    assert_eq!(
        tolerance["tolerance_source"], "analytic_exact",
        "a plain box is analytic-owned even when the product build links OCCT: {tolerance}"
    );
    assert_eq!(as_f64(&tolerance["solid_tolerance_mm"], "solid_tolerance_mm"), 1e-9);
}

#[cfg(feature = "occt")]
#[test]
fn occt_owned_body_reports_precision_confusion() {
    let body = evaluate(OCCT_OWNED_SOURCE);
    let count = body["snapshots"].as_array().expect("snapshots").len();
    assert_eq!(
        count, 2,
        "the shipped fillet fixture must be exactly two steps (box, fillet); the Gate-S draft pins step_index 1"
    );
    let last = count - 1;
    assert_eq!(last, 1);
    // Step 0 is the analytic box: it must stay analytic_exact (the fillet is what moves ownership).
    let box_tolerance = snapshot_tolerance(&body, 0);
    assert_eq!(box_tolerance["tolerance_source"], "analytic_exact");
    assert_eq!(as_f64(&box_tolerance["solid_tolerance_mm"], "step 0 tolerance"), 1e-9);
    let tolerance = snapshot_tolerance(&body, last);
    assert_eq!(
        tolerance["tolerance_source"], "occt_default",
        "an OCCT-owned body (a true fillet) must report the OCCT default: {tolerance}"
    );
    assert_eq!(
        as_f64(&tolerance["solid_tolerance_mm"], "solid_tolerance_mm"),
        1e-7,
        "OCCT's Precision::Confusion is 1e-7 mm: {tolerance}"
    );
    // The per-entity lists are empty *on purpose* and the note names the limitation (contract v3.7
    // D20.4). Reporting a made-up per-face number, or reporting 1e-7 without saying that it is only
    // a body-level figure, both fail here.
    assert!(tolerance["face_tolerances"]
        .as_array()
        .expect("face_tolerances")
        .is_empty());
    assert!(tolerance["edge_tolerances"]
        .as_array()
        .expect("edge_tolerances")
        .is_empty());
    let note = tolerance["note"]
        .as_str()
        .unwrap_or_else(|| panic!("the OCCT report must state its limitation in `note`: {tolerance}"));
    assert!(
        note.contains("BRep_Tool::Tolerance"),
        "note must name the real limitation: {note}"
    );
}

/// The Gate-S corpus draft (`docs/evidence/waves/WP-K9/gate_s_cases_draft.json`) asserts the numbers
/// of the shipped fixture `docs/evidence/waves/WP-K9/fixtures/wp_k9_pocket.aether` through the HTTP
/// driver. This test measures them on the same product path, so the draft cannot drift from the
/// code: the box and the extruded tool are analytic (1e-9 mm), and the boolean result must report the
/// propagated `max(1e-9, 1e-9) + 1e-9 = 2e-9 mm` rather than a constant.
#[test]
fn shipped_pocket_fixture_reports_the_boolean_rule() {
    let source = include_str!("../../../docs/evidence/waves/WP-K9/fixtures/wp_k9_pocket.aether");
    let body = evaluate(source);
    let snapshots = body["snapshots"].as_array().expect("snapshots");
    assert_eq!(snapshots.len(), 3, "the fixture is a three-step model");
    let expected = [1e-9, 1e-9, 2e-9];
    for (index, want) in expected.iter().enumerate() {
        let tolerance = snapshot_tolerance(&body, index);
        let got = as_f64(&tolerance["solid_tolerance_mm"], "solid_tolerance_mm");
        assert!(
            (got - want).abs() < 1e-21,
            "snapshot {index} must report {want:.1e} mm, got {got:.3e} (source {})",
            tolerance["tolerance_source"]
        );
        let want_source = if index < 2 {
            "analytic_exact"
        } else {
            "propagated_boolean"
        };
        assert_eq!(tolerance["tolerance_source"], want_source, "snapshot {index} source");
    }
}
