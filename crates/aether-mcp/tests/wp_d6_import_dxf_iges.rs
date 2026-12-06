//! WP-D6 / M05-M26: `aether_import_dxf` and `aether_import_iges` MCP tool surface.
//!
//! The MCP tools are the second product entry of the drawing-import capability (the first is
//! `POST /api/import/dxf` / `POST /api/import/igs`, covered by
//! `crates/aether-app/tests/wp_d6_dxf_iges_import.rs`). These tests drive the shipped dispatcher
//! (`aether_mcp::tools::dispatch_mcp_tool`) directly, so every value asserted below is exactly what
//! an MCP JSON-RPC client receives.
//!
//! What is pinned here:
//!
//! * the success payload counts the drawing's entities, reports the exact profile area, and says in
//!   `workspace_effect` that no solid handle was allocated (a drawing import is a sketch profile);
//! * all three payload forms (`path` / `*_text` / `*_base64`) reach the same reader;
//! * a malformed argument set is an explicit `supported: false` refusal with a reason and a hint, and
//!   exactly one payload form must be supplied;
//! * an unreadable drawing is an `Err` (never `supported: true`, never a partial profile);
//! * the DXF layer filter and both tolerances are honoured, and a bad value is refused rather than
//!   silently defaulted.

use std::path::PathBuf;

use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use base64::Engine as _;
use serde_json::{json, Value};

/// Absolute 1e-6 mm², as the WP-D6 acceptance criterion states.
const AREA_TOL_MM2: f64 = 1e-6;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-D6/fixtures")
}

fn fixture(name: &str) -> Vec<u8> {
    let path = fixtures_dir().join(name);
    std::fs::read(&path)
        .unwrap_or_else(|error| panic!("fixture `{}` could not be read ({}): {error}", path.display(), name))
}

fn call(state: &mut McpWorkspaceState, tool: &str, args: &Value) -> Result<Value, String> {
    dispatch_mcp_tool(state, tool, args)
}

/// The D17-style honesty envelope both drawing tools carry.
fn assert_honesty_envelope(result: &Value, tool: &str) {
    assert_eq!(result["supported"], true, "{tool}: {result}");
    assert_eq!(result["status"], "ok", "{tool}: {result}");
    assert_eq!(result["tool"], tool);
    assert_eq!(result["source"], "kernel");
    for field in ["profile_representation", "degraded", "degraded_reason", "accuracy"] {
        assert!(
            result.get(field).is_some(),
            "{tool} must carry the honesty field `{field}`: {result}"
        );
    }
    assert!(
        result["workspace_effect"]
            .as_str()
            .map(|text| text.contains("does not allocate"))
            == Some(true),
        "{tool} must state that no solid handle was allocated: {result}"
    );
}

#[test]
fn mcp_import_dxf_reports_exact_profile() {
    let mut state = McpWorkspaceState::default();
    let text = String::from_utf8(fixture("plate_with_hole.dxf")).expect("the fixture is ASCII");
    let result =
        call(&mut state, "aether_import_dxf", &json!({ "dxf_text": text })).expect("a well-formed DXF must import");
    assert_honesty_envelope(&result, "aether_import_dxf");

    assert_eq!(result["format"], "DXF");
    assert_eq!(result["payload_origin"], "text");
    assert_eq!(result["profile_count"], 2);
    assert_eq!(result["region_count"], 1);
    assert_eq!(result["hole_count"], 1);
    assert_eq!(result["entity_counts"]["LINE"], 4);
    assert_eq!(result["entity_counts"]["CIRCLE"], 1);
    assert_eq!(
        result["workspace_effect"]
            .as_str()
            .map(|t| t.contains("does not allocate")),
        Some(true)
    );
    assert_eq!(result["profile_representation"], "EXACT_LINE_AND_ARC_PROFILE");
    assert_eq!(result["degraded"], false);
    let area = result["area_mm2"].as_f64().expect("area_mm2");
    let expected = 8000.0 - std::f64::consts::PI * 100.0;
    assert!(
        (area - expected).abs() <= AREA_TOL_MM2,
        "plate area {area} != {expected} (delta {:.3e})",
        (area - expected).abs()
    );
    assert_eq!(result["loops"].as_array().map(Vec::len), Some(2));
    assert_eq!(result["extrusion_profiles"][0]["hole_count"], 1);

    // No solid handle is allocated by a drawing import (contract D10: only real bodies get handles).
    assert!(
        result.get("handle").is_none(),
        "a sketch profile must not report a solid handle: {result}"
    );
}

#[test]
fn mcp_import_iges_counts_curves_and_applies_transforms() {
    let mut state = McpWorkspaceState::default();
    let text = String::from_utf8(fixture("rect_and_circle.igs")).expect("the fixture is ASCII");
    let result =
        call(&mut state, "aether_import_iges", &json!({ "iges_text": text })).expect("a well-formed IGES must import");
    assert_honesty_envelope(&result, "aether_import_iges");

    assert_eq!(result["format"], "IGES");
    assert_eq!(result["curve_count"], 10);
    assert_eq!(result["line_count"], 8);
    assert_eq!(result["arc_count"], 2);
    assert_eq!(result["transformation_count"], 1);
    assert_eq!(result["transformed_curve_count"], 4);
    assert_eq!(result["closed_loop_count"], 3);
    let area = result["area_mm2"].as_f64().expect("area_mm2");
    let expected = 16000.0 + std::f64::consts::PI * 100.0;
    assert!(
        (area - expected).abs() <= AREA_TOL_MM2,
        "IGES area {area} != {expected} (delta {:.3e})",
        (area - expected).abs()
    );
    assert_eq!(result["degraded"], false);

    // A surface-only IGES is an explicit error, never a 0-curve success.
    let surfaces = String::from_utf8(fixture("surfaces_only.igs")).expect("ASCII");
    let error = call(&mut state, "aether_import_iges", &json!({ "iges_text": surfaces }))
        .expect_err("a surface-only IGES must be an error");
    assert!(error.contains("no supported curve"), "unexpected error: {error}");
    assert!(error.contains("128"), "the error must name the skipped type: {error}");
}

#[test]
fn payload_forms_and_argument_errors_are_explicit() {
    let mut state = McpWorkspaceState::default();
    let dxf = fixture("l_shape.dxf");
    let igs = fixture("rect_and_circle.igs");

    // base64 form
    let result = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "dxf_base64": base64::engine::general_purpose::STANDARD.encode(&dxf) }),
    )
    .expect("the base64 form must import");
    assert_eq!(result["payload_origin"], "base64");
    assert_eq!(result["area_mm2"], 1600.0);

    let result = call(
        &mut state,
        "aether_import_iges",
        &json!({ "iges_base64": base64::engine::general_purpose::STANDARD.encode(&igs) }),
    )
    .expect("the base64 form must import");
    assert_eq!(result["curve_count"], 10);

    // path form (the committed fixtures are on this host)
    let dxf_path = fixtures_dir().join("l_shape.dxf");
    let result = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "path": dxf_path.display().to_string() }),
    )
    .expect("the path form must import");
    assert_eq!(
        result["payload_origin"].as_str().map(|t| t.starts_with("file:")),
        Some(true)
    );
    assert_eq!(result["area_mm2"], 1600.0);

    // exactly one payload: none, two, or an invalid base64 are `supported: false` refusals
    let none = call(&mut state, "aether_import_dxf", &json!({})).expect("a refusal is Ok");
    assert_eq!(none["supported"], false);
    assert_eq!(none["status"], "unsupported");
    assert!(none["reason"].as_str().map(|reason| reason.contains("exactly one")) == Some(true));

    let two = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "dxf_text": "x", "path": "y" }),
    )
    .expect("a refusal is Ok");
    assert_eq!(two["supported"], false);
    assert!(two["hint"].as_str().map(|hint| !hint.is_empty()) == Some(true));

    let bad_base64 = call(
        &mut state,
        "aether_import_iges",
        &json!({ "iges_base64": "not base64 !!" }),
    )
    .expect("a refusal is Ok");
    assert_eq!(bad_base64["supported"], false);
    assert!(bad_base64["reason"].as_str().map(|r| r.contains("base64")) == Some(true));

    let missing = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "path": "definitely/not/a/real/drawing.dxf" }),
    )
    .expect("a refusal is Ok");
    assert_eq!(missing["supported"], false);
    assert!(missing["reason"].as_str().map(|r| r.contains("could not be read")) == Some(true));
}

#[test]
fn tolerances_and_layer_filter_reach_the_reader() {
    let mut state = McpWorkspaceState::default();
    let text = String::from_utf8(fixture("l_shape.dxf")).expect("ASCII");

    // A tighter chord tolerance is reported back, and the exact area does not move with it.
    let coarse = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "dxf_text": text, "chord_tolerance_mm": 0.5 }),
    )
    .expect("import");
    let fine = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "dxf_text": text, "chord_tolerance_mm": 0.001 }),
    )
    .expect("import");
    assert_eq!(
        coarse["area_mm2"], fine["area_mm2"],
        "the exact area must not depend on the chord tolerance"
    );
    assert_eq!(coarse["chord_tolerance_mm"], 0.5);
    assert_eq!(fine["chord_tolerance_mm"], 0.001);

    // Zero is not "use the default": it is refused.
    let zero = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "dxf_text": text, "chord_tolerance_mm": 0.0 }),
    )
    .expect("a refusal is Ok");
    assert_eq!(zero["supported"], false);
    assert!(zero["reason"].as_str().map(|r| r.contains("chord_tolerance_mm")) == Some(true));

    // A layer filter that matches nothing produces no geometry -> explicit error.
    let filtered = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "dxf_text": text, "layers": ["NO_SUCH_LAYER"] }),
    );
    assert!(filtered.is_err(), "a filter matching nothing must be an error");

    // An empty layer array is an argument refusal, not "read everything".
    let empty_layers = call(
        &mut state,
        "aether_import_dxf",
        &json!({ "dxf_text": text, "layers": [] }),
    )
    .expect("a refusal is Ok");
    assert_eq!(empty_layers["supported"], false);
}

#[test]
fn unreadable_drawings_are_errors_not_profiles() {
    let mut state = McpWorkspaceState::default();
    for (name, expected) in [
        ("open_chain.dxf", "closed profile"),
        ("bowtie.dxf", "crosses itself"),
        ("garbage.dxf", "DXF"),
        ("garbage.igs", "IGES"),
    ] {
        let text = String::from_utf8(fixture(name)).expect("ASCII");
        let tool = if name.ends_with(".dxf") {
            "aether_import_dxf"
        } else {
            "aether_import_iges"
        };
        let key = if name.ends_with(".dxf") {
            "dxf_text"
        } else {
            "iges_text"
        };
        let error = call(&mut state, tool, &json!({ key: text })).expect_err(name);
        assert!(
            error.contains(expected),
            "{name} refusal must mention `{expected}`, got: {error}"
        );
    }
}
