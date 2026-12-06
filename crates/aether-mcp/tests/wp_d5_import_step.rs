//! WP-D5 / M04: `aether_import_step` MCP tool surface.
//!
//! The MCP tool is the second product entry of the import capability (the first is
//! `POST /api/import/stp`, covered by `crates/aether-app/tests/wp_d5_step_import.rs`). These tests
//! drive the shipped dispatcher (`aether_mcp::tools::dispatch_mcp_tool`) directly, so every value
//! asserted below is exactly what an MCP JSON-RPC client receives.
//!
//! What is pinned here:
//!
//! * the success payload carries the imported handle plus volume / bbox / face-edge topology and the
//!   five D17 representation-honesty fields (`representation`, `degraded`, `degraded_reason`,
//!   `accuracy`, `schema`), with `schema` read from the payload's own `FILE_SCHEMA`;
//! * an unreadable payload is an **error** (never `supported: true`, never a handle, never an empty
//!   part), and it does not disturb the workspace;
//! * a malformed argument set is an explicit `supported: false` refusal with a reason and a hint,
//!   and exactly one payload form (`path` / `step_base64` / `step_text`) must be supplied;
//! * a successful import becomes the workspace's active body (and clears a previous program's
//!   constructive snapshots, so no tool can mix the two);
//! * **a non-OCCT build refuses the import with `supported: false`** instead of silently returning
//!   the analytic parser's wrong body for third-party STEP (review C1; proven red by
//!   [`non_occt_import_refuses_or_routes_to_occt`], which also measures the analytic parser's
//!   wrong volume directly). The success-path tests are therefore `#[cfg(feature = "occt")]`.

use std::path::Path;

use aether_contracts::GeometryKernelTrait;
use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use base64::Engine as _;
use serde_json::{json, Value};

/// Our own STEP export for a `100 x 80 x 50` box: the in-memory authority of the round-trip test.
fn own_step_export(state: &mut McpWorkspaceState, dx: f64, dy: f64, dz: f64) -> (u64, Vec<u8>, f64) {
    let handle = state
        .kernel
        .create_box(dx, dy, dz, "wp_d5_import_step")
        .expect("creating a box must succeed");
    let volume = state.kernel.solid_metrics(handle).expect("box metrics").volume_mm3;
    let bytes = state.kernel.write_step(handle).expect("our writer must export the box");
    (handle, bytes, volume)
}

fn call_import(state: &mut McpWorkspaceState, args: &Value) -> Result<Value, String> {
    dispatch_mcp_tool(state, "aether_import_step", args)
}

/// Success path: handle + measured geometry + topology + D17 five fields, all from one call.
#[test]
#[cfg(feature = "occt")]
fn mcp_import_step_reports_handle_metrics_and_d17_fields() {
    let mut export_state = McpWorkspaceState::default();
    let (_, step, source_volume) = own_step_export(&mut export_state, 100.0, 80.0, 50.0);
    assert!(
        String::from_utf8_lossy(&step).starts_with("ISO-10303-21"),
        "the writer must produce ISO 10303-21 text"
    );

    let mut state = McpWorkspaceState::default();
    let result = call_import(
        &mut state,
        &json!({ "step_base64": base64::engine::general_purpose::STANDARD.encode(&step) }),
    )
    .expect("a readable STEP payload must dispatch, not error");

    assert_eq!(result["supported"], true, "import must be supported: {result}");
    assert_eq!(result["status"], "ok", "{result}");
    assert_eq!(result["tool"], "aether_import_step");
    let handle = result["handle"]
        .as_u64()
        .expect("an import must return a numeric handle");
    assert!(handle > 0, "handle must be a real kernel handle");
    assert_eq!(
        state.last_final_handle,
        Some(handle),
        "the default import must activate the body"
    );
    assert_eq!(result["activated"], true);

    for field in ["representation", "degraded", "degraded_reason", "accuracy", "schema"] {
        assert!(
            result.get(field).is_some(),
            "the import result must carry the D17 field `{field}`: {result}"
        );
    }
    assert_eq!(result["schema"], "AP242", "our own export declares AP242 (WP0.3/S12)");
    assert_eq!(
        result["schema_declaration"].as_str().map(|text| text.contains("AP242")),
        Some(true)
    );
    assert_eq!(result["representation"], "MANIFOLD_SOLID_BREP");
    assert_eq!(result["degraded"], false);
    assert!(result["degraded_reason"].is_null());
    assert_eq!(result["accuracy"]["kind"], "EXACT");
    assert_eq!(result["accuracy"]["unit"], "DIMENSIONLESS");

    let volume = result["volume_mm3"].as_f64().expect("volume_mm3");
    let relative = (volume - source_volume).abs() / source_volume;
    println!(
        "[WP-D5] MCP import: source volume {source_volume:.9} mm^3, imported {volume:.9} mm^3, rel {relative:.3e}"
    );
    assert!(relative <= 1e-6, "MCP import volume drift {relative:.3e} > 1e-6");
    assert_eq!(result["face_count"].as_u64(), Some(6), "a box has 6 faces");
    assert_eq!(result["edge_count"].as_u64(), Some(12), "a box has 12 edges");
    assert_eq!(result["is_watertight"], true, "an exact box B-Rep is watertight");
    let bbox_min = result["bbox_min_mm"].as_array().expect("bbox_min_mm");
    let bbox_max = result["bbox_max_mm"].as_array().expect("bbox_max_mm");
    assert!((bbox_max[0].as_f64().unwrap() - bbox_min[0].as_f64().unwrap() - 100.0).abs() < 1e-6);
    assert!((bbox_max[1].as_f64().unwrap() - bbox_min[1].as_f64().unwrap() - 80.0).abs() < 1e-6);
    assert!((bbox_max[2].as_f64().unwrap() - bbox_min[2].as_f64().unwrap() - 50.0).abs() < 1e-6);
}

/// Unreadable payloads are errors with a reason — never a fabricated success or empty part.
#[test]
#[cfg(feature = "occt")]
fn mcp_unreadable_import_is_an_error_not_an_empty_part() {
    let mut state = McpWorkspaceState::default();

    // Positive control: the tool itself must exist and accept a readable STEP payload before its
    // refusals mean anything (on the WP-D5 baseline the tool does not exist, so this line is red).
    let mut export_state = McpWorkspaceState::default();
    let (_, step, _) = own_step_export(&mut export_state, 20.0, 20.0, 20.0);
    let control = call_import(
        &mut state,
        &json!({ "step_base64": base64::engine::general_purpose::STANDARD.encode(&step), "activate": false }),
    )
    .expect("the import tool must exist and accept a readable STEP payload");
    assert_eq!(control["supported"], true, "{control}");
    assert_eq!(
        state.last_final_handle, None,
        "activate=false must not set an active body"
    );
    assert!(state.snapshots.is_empty());

    let mut garbage = String::from(
        "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));\nENDSEC;\nDATA;\n",
    );
    garbage.push_str("#1=THIS_IS_NOT_A_VALID_STEP_ENTITY;\nENDSEC;\nEND-ISO-10303-21;\n");
    let cases: Vec<(&str, Value)> = vec![
        (
            "no FILE_SCHEMA declaration",
            json!({ "step_text": "this is not a STEP file" }),
        ),
        (
            "schema declared but no solid",
            json!({
                "step_text": "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n"
            }),
        ),
        ("invalid entities", json!({ "step_text": garbage })),
    ];
    for (label, args) in cases {
        match call_import(&mut state, &args) {
            Err(reason) => {
                assert!(
                    !reason.trim().is_empty(),
                    "`{label}` must carry a non-empty error reason"
                );
                println!("[WP-D5] MCP unreadable import `{label}` -> Err: {reason}");
            }
            Ok(value) => {
                assert_ne!(
                    value["supported"], true,
                    "`{label}` must not be reported as a successful import: {value}"
                );
                assert!(
                    value["reason"].as_str().map(|reason| !reason.trim().is_empty()) == Some(true),
                    "`{label}` must explain the refusal: {value}"
                );
            }
        }
        // Whatever the error shape, nothing may be left in the workspace.
        assert_eq!(
            state.last_final_handle, None,
            "`{label}` must not leave an active body behind"
        );
        assert!(state.snapshots.is_empty(), "`{label}` must not create snapshots");
    }
}

/// Argument handling: exactly one of `path` / `step_base64` / `step_text`; a bad argument set is an
/// explicit refusal with a reason + actionable hint, not a JSON-RPC crash.
#[test]
fn mcp_import_argument_forms_are_explicit_and_exactly_one() {
    let mut state = McpWorkspaceState::default();
    let refusals: Vec<(&str, Value)> = vec![
        ("no payload", json!({})),
        ("two payloads", json!({ "path": "a.stp", "step_text": "ISO-10303-21;" })),
        (
            "three payloads",
            json!({ "path": "a.stp", "step_base64": "AA==", "step_text": "x" }),
        ),
        ("missing path", json!({ "path": "G:/wp-d5/does-not-exist.stp" })),
        ("invalid base64", json!({ "step_base64": "!!!!not-base64!!!!" })),
    ];
    for (label, args) in refusals {
        let result = call_import(&mut state, &args)
            .unwrap_or_else(|error| panic!("`{label}` must be an explicit refusal, not a JSON-RPC error: {error}"));
        assert_eq!(result["supported"], false, "`{label}` must be unsupported: {result}");
        assert_eq!(result["status"], "unsupported");
        assert!(
            result["reason"].as_str().map(|reason| !reason.trim().is_empty()) == Some(true),
            "`{label}` must carry a reason: {result}"
        );
        assert!(
            result["hint"].as_str().map(|hint| !hint.trim().is_empty()) == Some(true),
            "`{label}` must carry an actionable hint: {result}"
        );
        assert_eq!(state.last_final_handle, None, "`{label}` must not import anything");
    }

    // One valid payload form is resolved after the refusals. What the build then does with it is
    // build-specific: an OCCT build imports it; a non-OCCT build refuses it honestly (review C1).
    let mut export_state = McpWorkspaceState::default();
    let (_, step, volume) = own_step_export(&mut export_state, 40.0, 40.0, 40.0);
    let result = call_import(
        &mut state,
        &json!({ "step_text": String::from_utf8_lossy(&step).into_owned() }),
    )
    .expect("a text-form payload must dispatch");
    #[cfg(feature = "occt")]
    {
        assert_eq!(result["supported"], true, "{result}");
        let imported_volume = result["volume_mm3"].as_f64().expect("volume");
        assert!((imported_volume - volume).abs() / volume <= 1e-6);
    }
    #[cfg(not(feature = "occt"))]
    {
        let _ = volume;
        assert_eq!(
            result["supported"], false,
            "a non-OCCT build must refuse the import: {result}"
        );
        assert_eq!(result["status"], "unsupported");
        assert!(
            result["reason"].as_str().map(|reason| reason.contains("OCCT build")) == Some(true),
            "the refusal must name the missing OCCT build: {result}"
        );
    }
}

/// Review C1 (must-fix): in a build without the OCCT backend, `aether_import_step` must **refuse**
/// the import instead of returning the analytic parser's body as a success.
///
/// The test first proves why: the analytic parser (the only reader in this build) **accepts** the
/// committed third-party NIST `nist_ctc_04` sample and returns a body whose volume is +19.8 % away
/// from the CATIA V5 reference (it silently rebuilds an approximating body, no degradation marker).
/// The pre-review tool reported exactly that body as `supported: true / degraded: false` — the LIE
/// this fix removes. The fixed tool must answer `supported: false` with a reason naming the OCCT
/// build, and it must not hand out a handle or activate a body.
#[test]
#[cfg(not(feature = "occt"))]
fn non_occt_import_refuses_or_routes_to_occt() {
    // Committed third-party sample + its independent CATIA V5 reference volume
    // (docs/evidence/waves/WP-D5/nist_samples/reference_volumes.json).
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/evidence/waves/WP-D5/nist_samples/nist_ctc_04_asme1_ap242-e1.stp");
    let bytes = std::fs::read(&path).expect("the committed NIST sample must be readable");
    let catia_volume = 17_519_779.486_6_f64;

    // 1) The hazard this fix removes: the analytic parser accepts the third-party file and returns
    //    a body that is nowhere near the real one (measured +19.8 %), with no degradation marker.
    let mut state = McpWorkspaceState::default();
    let analytic_handle = state
        .kernel
        .read_step(&bytes)
        .expect("the analytic parser accepts this third-party file (that is the hazard)");
    let analytic_volume = state
        .kernel
        .solid_metrics(analytic_handle)
        .expect("the analytic body is measurable")
        .volume_mm3;
    let analytic_relative = (analytic_volume - catia_volume).abs() / catia_volume;
    assert!(
        analytic_relative > 1e-2,
        "the analytic parser must be measurably wrong on this sample for the test to mean anything:          volume {analytic_volume} vs CATIA {catia_volume}, relative {analytic_relative:.3e}"
    );
    println!(
        "[WP-D5] non-OCCT hazard: analytic parser accepts nist_ctc_04 with volume {analytic_volume:.6} \
         vs CATIA {catia_volume:.6} (relative {analytic_relative:.3e})"
    );

    // 2) The fixed product entry must refuse — not report that wrong body as a success.
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let result = call_import(&mut state, &json!({ "step_base64": encoded })).expect("the tool must answer, not crash");
    assert_eq!(
        result["supported"], false,
        "a non-OCCT build must not report an analytic body as a successful third-party import: {result}"
    );
    assert_eq!(result["status"], "unsupported");
    let reason = result["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("OCCT build"),
        "the refusal must say the OCCT build is required: {result}"
    );
    assert!(
        reason.contains("analytic"),
        "the refusal must say the analytic parser is not the import authority: {result}"
    );
    assert!(
        result["hint"].as_str().map(|hint| !hint.trim().is_empty()) == Some(true),
        "the refusal must carry an actionable hint: {result}"
    );
    assert!(
        result.get("handle").is_none(),
        "a refusal must not hand out a handle: {result}"
    );
    assert_eq!(
        state.last_final_handle, None,
        "a refused import must not activate a body"
    );
}

/// A successful import becomes the active body and clears a previous program's constructive state.
#[test]
#[cfg(feature = "occt")]
fn mcp_import_activates_and_clears_previous_program() {
    let mut state = McpWorkspaceState::default();
    let applied = dispatch_mcp_tool(
        &mut state,
        "aether_apply_code_patch",
        &json!({ "source_code": "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);" }),
    )
    .expect("apply_code_patch must dispatch");
    assert_eq!(applied["supported"], true, "{applied}");
    assert_eq!(state.snapshots.len(), 1, "one feature, one snapshot");
    let previous_handle = state.last_final_handle.expect("the program must produce a handle");

    let mut export_state = McpWorkspaceState::default();
    let (_, step, _) = own_step_export(&mut export_state, 40.0, 40.0, 40.0);
    let result = call_import(
        &mut state,
        &json!({ "step_base64": base64::engine::general_purpose::STANDARD.encode(&step) }),
    )
    .expect("import must dispatch");
    assert_eq!(result["supported"], true, "{result}");
    let imported_handle = result["handle"].as_u64().expect("handle");
    assert_ne!(imported_handle, previous_handle, "the import must be a new handle");
    assert_eq!(state.last_final_handle, Some(imported_handle));
    assert!(
        state.snapshots.is_empty(),
        "the previous program's snapshots must be cleared (a stale constructive timeline next to an \
         imported body is a mixed state no tool could describe honestly)"
    );
    assert!(state.source_code.is_empty());
    assert_eq!(result["activated"], true);
}

/// Third-party file import through the MCP tool (the app-level file is covered in
/// `aether-app/tests/wp_d5_step_import.rs`; this pins that the MCP `path` form reads a real NIST
/// sample and lands in the real B-Rep).
#[test]
#[cfg(feature = "occt")]
fn mcp_import_reads_a_nist_third_party_file_by_path() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/evidence/waves/WP-D5/nist_samples/nist_ctc_03_asme1_ap242-e2.stp");
    let mut state = McpWorkspaceState::default();
    let result = call_import(&mut state, &json!({ "path": path.to_string_lossy() }))
        .expect("a committed NIST sample must import");
    assert_eq!(result["supported"], true, "{result}");
    assert_eq!(result["schema"], "AP242");
    assert_eq!(result["representation"], "MANIFOLD_SOLID_BREP");
    let volume = result["volume_mm3"].as_f64().expect("volume");
    // CATIA V5 reference for this file (docs/evidence/waves/WP-D5/raw/catia_reference_measurements.json).
    let reference = 332_122.901_5_f64;
    let relative = (volume - reference).abs() / reference;
    assert!(
        relative <= 1e-5,
        "MCP path import volume {volume} vs CATIA {reference}, rel {relative:.3e}"
    );
    assert!(result["face_count"].as_u64().unwrap_or(0) > 0);
    assert!(result["edge_count"].as_u64().unwrap_or(0) > 0);
}
