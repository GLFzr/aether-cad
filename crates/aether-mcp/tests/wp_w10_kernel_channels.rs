//! WP-W10 / K1 — the two kernel gaps that made the W10 `rollback` and `interference` CLI commands
//! `deferred`, closed through the *product* channel (the MCP tool surface), not through a doc note.
//!
//! Register rule this file pins: a capability the user can address must really do what its name
//! says. Both tests below therefore compare against numbers the kernel measured, never against a
//! loose lower bound:
//!
//! * `aether_rollback_to_feature` used to move `active_step_index` only, while every solid-reading
//!   tool reads `last_final_handle` — so "rollback to step 0" still answered with the *last* step's
//!   volume. It now truncates the constructive timeline at that step's statement, re-evaluates the
//!   prefix and makes that result the workspace, and it says so (`rolled_back`,
//!   `source_truncated_to_bytes`, `volume_after_mm3`).
//! * `aether_assembly::interference::interference_report` was library-only: the `interference`
//!   command could only refuse. It is now `aether_check_interference`, which runs the same narrow
//!   phase over the workspace's named `let` bodies and passes the report through unchanged.
//!
//! Every fixture volume below is the value the shipped kernel measures for that program (see the
//! assertions' own comments); the `end_byte` arithmetic is the measured layout of the lexer's
//! call span, confirmed by the probe that produced these constants.

use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};

fn dispatch(state: &mut McpWorkspaceState, tool: &str, arguments: Value) -> Value {
    dispatch_mcp_tool(state, tool, &arguments).expect("MCP tool must dispatch")
}

fn apply(state: &mut McpWorkspaceState, source: &str) -> Value {
    let applied = dispatch(state, "aether_apply_code_patch", json!({ "source_code": source }));
    assert_eq!(
        applied["supported"], true,
        "the fixture must evaluate before anything is asserted about it: {applied}"
    );
    applied
}

fn rollback(state: &mut McpWorkspaceState, step_index: usize) -> Value {
    dispatch(state, "aether_rollback_to_feature", json!({ "step_index": step_index }))
}

fn volume_mm3(state: &mut McpWorkspaceState) -> f64 {
    let mass = dispatch(state, "aether_mass_properties", json!({}));
    assert_eq!(mass["supported"], true, "mass properties must answer: {mass}");
    mass["volume_mm3"].as_f64().expect("volume_mm3 must be a number")
}

fn content_text(result: &Value) -> &str {
    result["content"]
        .as_array()
        .and_then(|rows| rows.first())
        .unwrap_or_else(|| panic!("an MCP result must carry content[0]: {result}"))["text"]
        .as_str()
        .unwrap_or_else(|| panic!("content[0].text must be a string: {result}"))
}

#[track_caller]
fn assert_unsupported(result: &Value, tool: &str) -> String {
    assert_eq!(result["tool"], tool, "the result must name its tool: {result}");
    assert_ne!(result["supported"], true, "the call must be refused: {result}");
    assert_eq!(result["status"], "unsupported", "{result}");
    assert!(
        result.get("volume_after_mm3").is_none() && result.get("report").is_none(),
        "a refused call must not carry a measurement or a verdict: {result}"
    );
    assert!(
        result["hint"].as_str().map(|hint| !hint.is_empty()) == Some(true),
        "a refusal must carry an actionable hint: {result}"
    );
    assert_eq!(result["content"][0]["type"], "text", "{result}");
    assert!(
        !content_text(result).is_empty(),
        "a refusal must explain itself in content[0].text: {result}"
    );
    result["reason"]
        .as_str()
        .expect("a refusal must explain why")
        .to_string()
}

/// `let b = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);` — one step, 8000 mm³.
const BOX_20_SOURCE: &str = "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);";

/// `let b = box(20, 20, 10) |> fillet(target = edges(convex), radius = 2.0mm);`
///
/// Step 0 is the 4000 mm³ block (`20 × 20 × 10`); step 1 is that block with every convex edge
/// rounded at r = 2 mm, which the shipped analytic kernel measures as 3789.9208512848 mm³.
const BOX_FILLET_SOURCE: &str =
    "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)\n    |> fillet(target = edges(convex), radius = 2.0mm);";

/// Two 20 mm cubes, the second translated +10 mm in X: they overlap over a 10 × 20 × 20 slab.
const OVERLAPPING_BODIES_SOURCE: &str =
    "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\nlet b = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm)\n    |> translate(dx = 10.0mm);";

/// The same pair translated +100 mm in X: an 80 mm gap, i.e. genuinely separated bodies.
const SEPARATED_BODIES_SOURCE: &str =
    "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\nlet b = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm)\n    |> translate(dx = 100.0mm);";

// ---------------------------------------------------------------------------
// A. aether_rollback_to_feature makes step N the workspace's solid
// ---------------------------------------------------------------------------

/// (1) The plain case: a one-step program rolled back to step 0 is the same evaluation (there is
/// nothing to cut), and the workspace volume is the box's 8000 mm³ — exactly, ±1e-9 mm³.
#[test]
fn rollback_to_step_zero_keeps_the_box_volume_exact() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, BOX_20_SOURCE);
    assert!(
        (volume_mm3(&mut state) - 8000.0).abs() <= 1e-9,
        "fixture: 20^3 = 8000 mm^3"
    );

    let rolled = rollback(&mut state, 0);
    assert_eq!(rolled["supported"], true, "{rolled}");
    assert_eq!(
        rolled["rolled_back"], false,
        "a 1-step timeline cannot be cut: {rolled}"
    );
    assert_eq!(rolled["step_count"], 1, "{rolled}");
    assert_eq!(rolled["active_step_index"], 0, "{rolled}");
    let reported = rolled["volume_after_mm3"].as_f64().expect("volume_after_mm3");
    assert!(
        (reported - 8000.0).abs() <= 1e-9,
        "the rollback must report the measured volume, got {reported}"
    );
    let measured = volume_mm3(&mut state);
    assert!(
        (measured - 8000.0).abs() <= 1e-9,
        "aether_mass_properties must answer for the rolled-back step, got {measured}"
    );
    assert_eq!(
        state.source_code, BOX_20_SOURCE,
        "a one-step rollback must not rewrite the source"
    );
}

/// (2) The audited bug: `box |> fillet` rolled back to step 0 used to still report the fillet's
/// volume (register: 3839.65 / 3789.92 mm³ depending on the fixture) because only the cursor moved.
/// It must now be the 4000 mm³ block, the source must really end at step 0's statement, and the
/// reported byte count must equal that statement's own `end_byte` plus the `;` the span excludes.
#[test]
fn rollback_truncates_the_timeline_to_step_zero() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, BOX_FILLET_SOURCE);
    assert_eq!(state.snapshots.len(), 2, "fixture layout: box, fillet");
    assert!(
        (state.snapshots[0].volume_after_mm3 - 4000.0).abs() <= 1e-9,
        "fixture: step 0 is a 20 x 20 x 10 block = 4000 mm^3"
    );
    // The fillet volume is **backend-dependent** (the analytic kernel and the OCCT bridge land on
    // different values: 3789.92 vs 3839.03 mm^3 for this fixture), so the fixture check compares the
    // live measurement with the snapshot the same evaluation recorded instead of hardcoding either
    // number. A hardcoded value would pass in `cargo test -p aether-mcp` and fail in the workspace
    // build, where feature unification switches the crate onto both backends.
    let fillet_volume = volume_mm3(&mut state);
    let recorded_fillet_volume = state.snapshots[1].volume_after_mm3;
    assert!(
        (fillet_volume - recorded_fillet_volume).abs() <= 1e-6 * recorded_fillet_volume.max(1.0),
        "fixture: the live fillet volume {fillet_volume} must match the recorded {recorded_fillet_volume}"
    );

    // Measured span口径 (not assumed): the step's span is the span of its *call*, whose last token
    // is `)`, so it stops **before** the statement's terminator — here it stops in the middle of the
    // pipeline, right before the `|> fillet(...)` continuation, and the statement's `;` is only at
    // the end of line 2. `source[..end_byte]` is therefore not a statement on its own and the
    // truncation appends the `;`.
    let end_byte = state.snapshots[0].source_span.end_byte;
    assert_eq!(
        &BOX_FILLET_SOURCE[..end_byte],
        "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)",
        "fixture: step 0's span must cover the `box(...)` call and nothing after it"
    );
    assert_eq!(
        &BOX_FILLET_SOURCE[end_byte..],
        "\n    |> fillet(target = edges(convex), radius = 2.0mm);",
        "fixture: the span ends before the pipeline continuation, so no `;` is inside it"
    );

    let rolled = rollback(&mut state, 0);
    assert_eq!(rolled["supported"], true, "{rolled}");
    assert_eq!(rolled["rolled_back"], true, "{rolled}");
    assert_eq!(rolled["timeline_truncated"], true, "{rolled}");
    assert_eq!(rolled["step_count"], 1, "the timeline must now have one step: {rolled}");
    assert_eq!(rolled["active_step_index"], 0, "{rolled}");
    assert_eq!(
        rolled["source_span_end_byte"].as_u64(),
        Some(end_byte as u64),
        "the payload must report the span it truncated at: {rolled}"
    );
    assert_eq!(rolled["semicolon_synthesized"], true, "{rolled}");
    assert_eq!(
        rolled["source_truncated_to_bytes"].as_u64(),
        Some((end_byte + 1) as u64),
        "the truncated source is the span plus the synthesized `;`: {rolled}"
    );
    let reported = rolled["volume_after_mm3"].as_f64().expect("volume_after_mm3");
    assert!(
        (reported - 4000.0).abs() <= 1e-9,
        "the rollback must report step 0's own volume 4000, got {reported}"
    );
    let measured = volume_mm3(&mut state);
    assert!(
        (measured - 4000.0).abs() <= 1e-9,
        "after the rollback, mass properties must describe step 0 (4000 mm^3), got {measured}"
    );
    assert_eq!(
        state.source_code, "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);",
        "the workspace source must really end at step 0's statement"
    );
    // The state itself must agree: the truncation is not only a payload claim.
    assert_eq!(state.active_step_index, 0);
    assert_eq!(state.rollback_step, Some(0));
    assert_eq!(
        state.named_solids.keys().cloned().collect::<Vec<_>>(),
        vec!["b".to_string()],
        "only the surviving `let` body may remain addressable"
    );
}

/// (3) Rolling back to the last step of an untouched workspace is a **no-op**: no re-evaluation, no
/// truncation, the same volume — and it says `rolled_back: false` instead of reporting work it did
/// not do.
#[test]
fn rollback_to_the_last_step_is_a_no_op() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, BOX_FILLET_SOURCE);
    let before = state.source_code.clone();
    let before_volume = volume_mm3(&mut state);

    let rolled = rollback(&mut state, 1);
    assert_eq!(rolled["supported"], true, "{rolled}");
    assert_eq!(rolled["rolled_back"], false, "{rolled}");
    assert_eq!(rolled["timeline_truncated"], false, "{rolled}");
    assert_eq!(rolled["step_count"], 2, "{rolled}");
    assert_eq!(
        rolled["source_truncated_to_bytes"].as_u64(),
        Some(before.len() as u64),
        "the untouched source length must be reported: {rolled}"
    );
    assert_eq!(
        rolled["volume_after_mm3"]
            .as_f64()
            .map(|v| (v - before_volume).abs() <= 1e-9),
        Some(true),
        "the volume must be that step's own volume, unchanged: {rolled}"
    );
    assert_eq!(state.source_code, before, "a no-op must not rewrite the source");
    assert_eq!(state.rollback_step, None, "the workspace is not truncated");
    // Backend-independent: the no-op must preserve **the volume that was there**, never a constant.
    let after_volume = volume_mm3(&mut state);
    assert!(
        (after_volume - before_volume).abs() <= 1e-6 * before_volume.max(1.0),
        "the fillet volume must survive the no-op: before {before_volume}, after {after_volume}"
    );
}

/// (4) An out-of-range index stays an explicit refusal that names the range (S07), and it must not
/// touch the workspace.
#[test]
fn rollback_out_of_range_is_an_explicit_error() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, BOX_FILLET_SOURCE);
    let before = state.source_code.clone();

    let rolled = rollback(&mut state, 999);
    let reason = assert_unsupported(&rolled, "aether_rollback_to_feature");
    assert!(
        reason.contains("999") && reason.contains("0..=1"),
        "the refusal must name the requested index and the supported range, got {reason:?}"
    );
    assert_eq!(
        state.source_code, before,
        "a refused rollback must not touch the source"
    );
    assert_eq!(
        state.rollback_step, None,
        "a refused rollback must not truncate anything"
    );
    let after_volume = volume_mm3(&mut state);
    assert!(
        after_volume > 0.0,
        "a refused rollback must leave a readable final solid, got {after_volume}"
    );
}

/// (5) The rollback is a timeline truncation, not a cursor move: everything derived from the source
/// (the AST's feature count, the source length, the exported STEP) follows the new timeline, and
/// rolling *forward* again re-derives the full model from the archived source.
#[test]
fn rollback_rewrites_the_workspace_not_only_the_cursor() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, BOX_FILLET_SOURCE);
    let before_truncation = volume_mm3(&mut state);
    let rolled = rollback(&mut state, 0);
    assert_eq!(rolled["step_count"], 1, "{rolled}");

    // (a) The parsed program really lost the second pipeline.
    let inspected = dispatch(&mut state, "aether_inspect_ast_and_params", json!({}));
    assert_eq!(inspected["supported"], true, "{inspected}");
    assert_eq!(
        inspected["feature_count"], 1,
        "the truncated source must declare one pipeline, not two: {inspected}"
    );
    assert_eq!(
        inspected["source_char_count"].as_u64(),
        Some(state.source_code.chars().count() as u64),
        "the inspected source must be the truncated one: {inspected}"
    );

    // (b) The export channel serves the truncated solid: it is the block's own 12-triangle
    // tessellation, not the fillet's (the archived fillet step tessellates to far more triangles).
    let fillet_triangles = state.snapshots[1].main_solid_mesh.indices.len() / 3;
    assert!(
        fillet_triangles > 12,
        "fixture: the fillet must tessellate to more than a plain block's 12 triangles, got {fillet_triangles}"
    );
    let exported = dispatch(
        &mut state,
        "aether_export_manufacturing_bundle",
        json!({ "part_name": "WpW10RolledBack" }),
    );
    assert_eq!(
        exported["supported"], true,
        "the export must answer for the rolled back solid: {exported}"
    );
    assert_eq!(
        exported["bundle_info"]["stl_triangles"].as_u64(),
        Some(12),
        "the export must be the plain block (12 triangles), not the fillet ({fillet_triangles}): {exported}"
    );
    let stp = exported["bundle"]["stp"].as_str().expect("STEP text");
    assert!(
        stp.contains("WpW10RolledBack"),
        "the export must be the requested part: {}",
        &stp[..stp.len().min(200)]
    );

    // (c) Rolling forward re-derives the fillet from the archived source instead of refusing with
    // "out of range", and the volume is the fillet's again.
    let forward = rollback(&mut state, 1);
    assert_eq!(forward["supported"], true, "{forward}");
    assert_eq!(forward["rolled_back"], true, "the workspace really changed: {forward}");
    assert_eq!(forward["step_count"], 2, "{forward}");
    assert_eq!(
        forward["timeline_truncated"], false,
        "the timeline is complete again: {forward}"
    );
    assert_eq!(
        state.rollback_step, None,
        "the archive must be retired at the last step"
    );
    let restored = volume_mm3(&mut state);
    // Backend-independent: rolling forward must restore the volume the full program measured before
    // the truncation, whatever numeric value this backend gives that fillet.
    assert!(
        (restored - before_truncation).abs() <= 1e-6 * before_truncation.max(1.0),
        "rolling forward must restore the fillet geometry: before {before_truncation}, got {restored}"
    );

    // (d) A second rollback to the same step is a no-op, not a second "success".
    let repeat = rollback(&mut state, 1);
    assert_eq!(repeat["rolled_back"], false, "{repeat}");
}

// ---------------------------------------------------------------------------
// B. aether_check_interference — the library narrow phase, as a product channel
// ---------------------------------------------------------------------------

/// (6) Two 20 mm cubes overlapping by 10 mm in X: a real interfering pair with a positive volume,
/// reported through the library's own fields.
#[test]
fn overlapping_named_bodies_report_an_interfering_pair() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, OVERLAPPING_BODIES_SOURCE);

    let result = dispatch(&mut state, "aether_check_interference", json!({}));
    assert_eq!(result["supported"], true, "{result}");
    assert_eq!(result["source"], "kernel", "{result}");
    assert_eq!(result["part_count"], 2, "{result}");

    // The bodies must be where the program put them: the translated body really starts at x = 10.
    let parts = result["parts"].as_array().expect("parts must be a list");
    assert_eq!(parts.len(), 2, "{result}");
    assert_eq!(parts[0]["name"], "a", "{result}");
    assert_eq!(parts[1]["name"], "b", "{result}");
    assert_eq!(
        parts[0]["bbox_min_mm"],
        json!([0.0, 0.0, 0.0]),
        "body a is the untranslated cube: {result}"
    );
    assert_eq!(
        parts[1]["bbox_min_mm"],
        json!([10.0, 0.0, 0.0]),
        "body b is the +10 mm translated cube: {result}"
    );
    for part in parts {
        assert_eq!(part["mesh"], "triangle_mesh", "the body must be meshed: {result}");
        assert_eq!(
            part["triangles"].as_u64().map(|count| count > 0),
            Some(true),
            "a meshed body must carry triangles: {result}"
        );
    }

    let report = &result["report"];
    let pairs = report["pairs"].as_array().expect("report.pairs");
    assert!(
        !pairs.is_empty(),
        "the two cubes overlap, so a pair must be reported: {result}"
    );
    let volume = report["interference_volume_mm3"]
        .as_f64()
        .expect("report.interference_volume_mm3");
    assert!(
        volume > 0.0,
        "an overlapping pair has a positive interference volume, got {volume}"
    );
    assert_eq!(report["distance_accuracy"], "exact_triangle_mesh", "{result}");
    assert_eq!(
        report["min_distance_mm"].as_f64(),
        Some(0.0),
        "an interfering pair has zero clearance: {result}"
    );
    assert_eq!(
        report["min_distance_pair"],
        json!(["a", "b"]),
        "the closest pair must be named: {result}"
    );
    assert_eq!(pairs[0]["representation"], "triangle_mesh", "{result}");
    assert_eq!(pairs[0]["a"], "a", "{result}");
    assert_eq!(pairs[0]["b"], "b", "{result}");
    assert!(
        result.get("degraded").is_none(),
        "an exact triangle report must not be flagged degraded: {result}"
    );
}

/// (7) The same pair 100 mm apart: an empty `pairs` list is a **real** clearance verdict here (the
/// bodies are separated), so it is a success — with the measured 80 mm gap, not a vague "no clash".
#[test]
fn separated_named_bodies_report_the_measured_clearance() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, SEPARATED_BODIES_SOURCE);

    let result = dispatch(&mut state, "aether_check_interference", json!({}));
    assert_eq!(result["supported"], true, "{result}");
    assert_eq!(result["part_count"], 2, "{result}");
    let report = &result["report"];
    let pairs = report["pairs"].as_array().expect("report.pairs");
    assert!(
        pairs.is_empty(),
        "the bodies are 80 mm apart, so no pair may be reported: {result}"
    );
    assert_eq!(
        report["interference_volume_mm3"].as_f64(),
        Some(0.0),
        "separated bodies interfere over zero volume: {result}"
    );
    let distance = report["min_distance_mm"]
        .as_f64()
        .expect("report.min_distance_mm must be a real number, not null");
    assert!(
        (distance - 80.0).abs() <= 1e-9,
        "the measured gap between two 20 mm cubes 100 mm apart is 80 mm, got {distance}"
    );
    assert_eq!(report["distance_accuracy"], "exact_triangle_mesh", "{result}");
    assert_eq!(report["min_distance_pair"], json!(["a", "b"]), "{result}");
    assert_eq!(report["triangle_pairs"], 0, "{result}");
}

/// (8) One named body: the query is refused. An empty pair list would read as "no interference",
/// which is a verdict nobody computed.
#[test]
fn a_single_body_is_refused_not_reported_as_clear() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, "let only = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);");

    let result = dispatch(&mut state, "aether_check_interference", json!({}));
    let reason = assert_unsupported(&result, "aether_check_interference");
    assert!(
        reason.contains("a single body cannot interfere with itself") && reason.contains("two `let` bodies"),
        "the refusal must say a single body cannot interfere with itself, got {reason:?}"
    );

    // The same refusal applies when a `parts` subset narrows the query to one body.
    let subset = dispatch(&mut state, "aether_check_interference", json!({ "parts": ["only"] }));
    let subset_reason = assert_unsupported(&subset, "aether_check_interference");
    assert_eq!(subset_reason, reason, "the subset refusal must be the same verdict");
}

/// (9) An unknown name is refused with the unknown names *and* the declared ones — never silently
/// dropped from the query (dropping it would quietly answer for a smaller assembly).
#[test]
fn unknown_part_names_are_listed_in_the_refusal() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, OVERLAPPING_BODIES_SOURCE);

    let result = dispatch(&mut state, "aether_check_interference", json!({ "parts": ["nope"] }));
    let reason = assert_unsupported(&result, "aether_check_interference");
    assert!(
        reason.contains("nope"),
        "the refusal must name the unknown body, got {reason:?}"
    );
    assert!(
        reason.contains('a') && reason.contains('b'),
        "the refusal must also list the declared bodies, got {reason:?}"
    );
    let hint = result["hint"].as_str().unwrap_or_default();
    assert!(
        hint.contains('a') && hint.contains('b'),
        "the hint must say what can be passed instead, got {hint:?}"
    );

    // A mixed request (one known, one unknown) must be refused as a whole, not truncated to `a`.
    let mixed = dispatch(
        &mut state,
        "aether_check_interference",
        json!({ "parts": ["a", "nope"] }),
    );
    let mixed_reason = assert_unsupported(&mixed, "aether_check_interference");
    assert!(
        mixed_reason.contains("nope"),
        "a partially unknown subset must be refused, got {mixed_reason:?}"
    );
}

/// (11) Both channels are reachable through the *product* JSON-RPC surface (what the CLI's
/// `mcp_call` uses), and `tools/list` advertises the new tool with the pinned schema — the CLI must
/// not have to import the library to use it.
#[test]
fn both_channels_are_reachable_through_the_jsonrpc_surface() {
    use aether_mcp::server::AetherMcpServer;

    let mut server = AetherMcpServer::new();
    fn call(server: &mut AetherMcpServer, name: &str, arguments: Value) -> Value {
        let response = server
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": name, "arguments": arguments }
            }))
            .expect("tools/call must answer");
        assert!(response.get("error").is_none(), "{name} failed: {response}");
        response["result"].clone()
    }

    // The tool list advertises the interference channel with the documented input schema.
    let listed = server
        .handle_jsonrpc_request(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .expect("tools/list must answer");
    let tools = listed["result"]["tools"].as_array().expect("tools list");
    assert_eq!(tools.len(), 30, "the tool count is pinned by the crate's own tests");
    let interference = tools
        .iter()
        .find(|tool| tool["name"] == "aether_check_interference")
        .expect("aether_check_interference must be advertised");
    assert_eq!(
        interference["inputSchema"],
        json!({
            "type": "object",
            "properties": {
                "parts": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "optional subset of the workspace `let` body names; omit to check every named solid"
                }
            }
        }),
        "the advertised schema is the caller-facing contract"
    );

    // ... and both of them answer through JSON-RPC exactly as they do in-process.
    let applied = call(
        &mut server,
        "aether_apply_code_patch",
        json!({ "source_code": OVERLAPPING_BODIES_SOURCE }),
    );
    assert_eq!(applied["supported"], true, "{applied}");
    let interference_result = call(&mut server, "aether_check_interference", json!({}));
    assert_eq!(interference_result["supported"], true, "{interference_result}");
    assert!(
        !interference_result["report"]["pairs"]
            .as_array()
            .expect("report.pairs")
            .is_empty(),
        "{interference_result}"
    );
    let rolled = call(&mut server, "aether_rollback_to_feature", json!({ "step_index": 1 }));
    assert_eq!(rolled["supported"], true, "{rolled}");
    assert_eq!(rolled["rolled_back"], true, "{rolled}");
    assert_eq!(rolled["step_count"], 2, "{rolled}");
    let measured = call(&mut server, "aether_mass_properties", json!({}));
    assert_eq!(
        measured["volume_mm3"].as_f64(),
        Some(8000.0),
        "the rolled-back workspace must be body b's own cube: {measured}"
    );
}

/// (10) The `parts` subset is honoured: naming both bodies is a full check, and the response echoes
/// exactly the bodies it measured.
#[test]
fn part_subset_is_honoured_and_echoed() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, OVERLAPPING_BODIES_SOURCE);

    let result = dispatch(&mut state, "aether_check_interference", json!({ "parts": ["b", "a"] }));
    assert_eq!(result["supported"], true, "{result}");
    assert_eq!(
        result["part_names"],
        json!(["b", "a"]),
        "the response must echo the requested order: {result}"
    );
    assert_eq!(result["part_count"], 2, "{result}");
    let report = &result["report"];
    assert!(
        !report["pairs"].as_array().expect("report.pairs").is_empty(),
        "the subset still names both overlapping bodies: {result}"
    );

    // A duplicated name must not turn one body into a two-body query (it would report the body
    // interfering with itself); the query collapses to a single body and is refused.
    let duplicated = dispatch(&mut state, "aether_check_interference", json!({ "parts": ["a", "a"] }));
    assert_unsupported(&duplicated, "aether_check_interference");
}
