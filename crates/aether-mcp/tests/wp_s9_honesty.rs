//! WP-S9: honesty of the geometry-health audit, the constructive timeline volume fields and the
//! DFM role split (register S12/S13).
//!
//! Every test drives the shipped MCP tool surface (`dispatch_mcp_tool`) with `.aether` source, so
//! the assertions pin the user-visible payloads, not an internal helper.

use aether_contracts::ConstructiveOpKind;
use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};

fn apply(state: &mut McpWorkspaceState, source: &str) -> Value {
    let result = dispatch_mcp_tool(state, "aether_apply_code_patch", &json!({ "source_code": source }))
        .expect("aether_apply_code_patch must dispatch");
    assert_eq!(result["supported"], true, "failed to evaluate the fixture: {result}");
    result
}

fn audit(state: &mut McpWorkspaceState) -> Value {
    dispatch_mcp_tool(state, "aether_audit_geometry_health", &json!({}))
        .expect("aether_audit_geometry_health must dispatch")
}

fn dfm(state: &mut McpWorkspaceState, process: &str) -> Value {
    dispatch_mcp_tool(
        state,
        "aether_check_dfm_manufacturability",
        &json!({ "process": process }),
    )
    .expect("aether_check_dfm_manufacturability must dispatch")
}

fn rollback(state: &mut McpWorkspaceState, step_index: usize) -> Value {
    dispatch_mcp_tool(
        state,
        "aether_rollback_to_feature",
        &json!({ "step_index": step_index }),
    )
    .expect("aether_rollback_to_feature must dispatch")
}

const R40_SOURCE: &str =
    "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> fillet(target = edges(convex), radius = 40.0mm);";

/// Register S12: `fillet(radius = 40mm)` on a 100x80x50 box is geometrically impossible, yet the
/// analytic engine returned success + `watertight = true` and the body lost 52.2% of its volume
/// (400,000 -> 191,313.377 mm^3, bbox pulled in 6.213 mm on Y). The health audit reported 0 issues.
///
/// The invariant pinned here: a rolling-ball fillet is tangent to the faces it trims, so a valid
/// fillet cannot pull the solid's bounding box inward. Any inward bbox move on a Fillet step is
/// therefore proof that material was removed beyond the fillet's reach, and the audit must report
/// it as an error — not present the broken body as healthy.
#[test]
fn health_audit_flags_52pct_shrink() {
    let mut state = McpWorkspaceState::default();
    let applied = apply(&mut state, R40_SOURCE);
    // The body is still *produced* on this branch (turning the evaluator refusal on is WP-S4); the
    // audit is what must stop calling it healthy.
    let fillet_snapshot = state
        .snapshots
        .iter()
        .find(|s| s.op_kind == ConstructiveOpKind::Fillet)
        .expect("the fixture must produce a Fillet snapshot");
    let fillet_step_index = fillet_snapshot.step_index;
    let removed_fraction =
        (fillet_snapshot.volume_before_mm3 - fillet_snapshot.volume_after_mm3) / fillet_snapshot.volume_before_mm3;
    assert!(
        (removed_fraction - 0.521716).abs() < 1e-4,
        "the audited R40 body must lose 52.2% of its volume, got {:.6}",
        removed_fraction
    );

    let audit_result = audit(&mut state);
    assert_eq!(audit_result["supported"], true, "the audit ran: {audit_result}");
    let issues = audit_result["issues"]
        .as_array()
        .expect("the audit payload must carry an issue list");
    let flagged = issues
        .iter()
        .find(|issue| issue["code"] == "ERR_FILLET_BBOX_SHRINK")
        .unwrap_or_else(|| {
            panic!("the -52.2% R40 body must be flagged by the health audit, got {issues:?} (register S12)")
        });
    assert_eq!(
        flagged["severity"], "ERROR",
        "the wrong-body finding is an error: {flagged}"
    );
    assert_eq!(
        flagged["step_index"].as_u64(),
        Some(fillet_step_index as u64),
        "the finding must point at the fillet step: {flagged}"
    );
    let message = flagged["message"].as_str().expect("message text");
    assert!(
        message.contains("bounding box") && message.contains("52.2"),
        "the message must state the measured shrink evidence, got: {message}"
    );
    assert!(
        audit_result["issue_count"].as_u64().unwrap() >= 1,
        "a broken body must not be reported as 0 issues: {audit_result}"
    );
    // `aether_apply_code_patch` runs the same audit, so the finding is visible on the evaluation
    // result as well (this is what an agent reads right after modelling).
    let apply_issues = applied["health_issues"].as_array().expect("health_issues array");
    assert!(
        apply_issues
            .iter()
            .any(|issue| issue["code"] == "ERR_FILLET_BBOX_SHRINK"),
        "the evaluation result must carry the finding, got {apply_issues:?}"
    );

    // The other direction of honesty: a legal fillet with the *same* selector must not be flagged.
    // (Guarding the invariant against becoming a blanket "any fillet is broken" alarm.)
    let mut legal = McpWorkspaceState::default();
    apply(
        &mut legal,
        "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> fillet(target = edges(convex), radius = 2.0mm);",
    );
    let legal_audit = audit(&mut legal);
    let legal_issues = legal_audit["issues"].as_array().unwrap();
    assert!(
        !legal_issues
            .iter()
            .any(|issue| issue["code"] == "ERR_FILLET_BBOX_SHRINK"),
        "a legal R2 fillet preserves the bounding box and must pass, got {legal_issues:?}"
    );
    // A legal but very large fillet (48.7% of the volume, all 12 edges of a 10mm cube) is valid
    // geometry and must not be caught by a naive volume-fraction rule either.
    let mut rounded_cube = McpWorkspaceState::default();
    apply(
        &mut rounded_cube,
        "let c = box(dx = 10.0mm, dy = 10.0mm, dz = 10.0mm)\n    |> fillet(target = edges(convex), radius = 4.9mm);",
    );
    let cube_audit = audit(&mut rounded_cube);
    assert!(
        !cube_audit["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|issue| issue["code"] == "ERR_FILLET_BBOX_SHRINK"),
        "a legal 4.9mm fillet on a 10mm cube removes 48.7% of the volume but preserves the bbox, got {cube_audit}"
    );
}

/// Register S13: the constructive timeline reported `counterbore` dV as only the *second* internal
/// boolean (the counterbore pocket, 235.619 mm^3), dropping the through bore (392.699 mm^3). Every
/// consumer that reconciles the timeline (cost, mass, 3D git diff) under-counted the cut.
///
/// The invariant: `volume_before` is the volume of the solid the feature consumed, `volume_delta`
/// is `after - before`, and the measured removal must equal the closed-form cut volume of the whole
/// feature, through bore included.
#[test]
fn counterbore_volume_fields_agree() {
    let mut state = McpWorkspaceState::default();
    apply(
        &mut state,
        "let b = box(dx = 40.0mm, dy = 40.0mm, dz = 20.0mm)\n    |> counterbore(center = [20.0mm, 20.0mm, 0.0mm], cbore_diam = 10.0mm, cbore_depth = 4.0mm, bore_diam = 5.0mm, bore_depth = 20.0mm);",
    );
    assert_eq!(state.snapshots.len(), 2, "box + counterbore fixture");
    let plate = &state.snapshots[0];
    let counterbore = &state.snapshots[1];
    assert_eq!(counterbore.op_kind, ConstructiveOpKind::BooleanSubtract);
    assert_eq!(counterbore.feature_name, "counterbore");

    // The plate itself is exact in the analytic kernel: 40 x 40 x 20 = 32,000 mm^3.
    assert!(
        (plate.volume_after_mm3 - 32_000.0).abs() <= 1e-9 * 32_000.0,
        "plate volume must be 32,000 mm^3, got {:.9}",
        plate.volume_after_mm3
    );

    // S13 (a): `volume_before` is the step's real input volume, i.e. the previous step's output,
    // not the intermediate after the internal through-bore boolean.
    assert!(
        (counterbore.volume_before_mm3 - plate.volume_after_mm3).abs() <= 1e-9 * 32_000.0,
        "volume_before must equal the consuming solid's volume ({:.9}), got {:.9}",
        plate.volume_after_mm3,
        counterbore.volume_before_mm3
    );

    // S13 (b): the published fields are self-consistent.
    assert!(
        (counterbore.volume_delta_mm3 - (counterbore.volume_after_mm3 - counterbore.volume_before_mm3)).abs()
            <= 1e-9 * 32_000.0,
        "volume_delta must equal volume_after - volume_before, got {:.9} vs {:.9}",
        counterbore.volume_delta_mm3,
        counterbore.volume_after_mm3 - counterbore.volume_before_mm3
    );

    // S13 (c): the removal includes the through bore (r=2.5, depth 20) AND the counterbore pocket
    // annulus ((5^2 - 2.5^2) * 4). Removed = 628.3185307 mm^3; the audited bug reported 235.619.
    let through_bore = std::f64::consts::PI * 2.5_f64.powi(2) * 20.0;
    let counterbore_annulus = std::f64::consts::PI * (5.0_f64.powi(2) - 2.5_f64.powi(2)) * 4.0;
    let expected_removed = through_bore + counterbore_annulus;
    assert!(
        (expected_removed - 628.3185307179586).abs() < 1e-9,
        "fixture closed form sanity: {expected_removed}"
    );
    let measured_removed = counterbore.volume_before_mm3 - counterbore.volume_after_mm3;
    assert!(
        (measured_removed - expected_removed).abs() <= 1e-6 * expected_removed,
        "the counterbore removal must include the through bore: expected {expected_removed:.9} mm^3 \
         (through {through_bore:.9} + annulus {counterbore_annulus:.9}), measured {measured_removed:.9} mm^3"
    );
    assert!(
        (measured_removed - counterbore_annulus).abs() > 1.0,
        "the audited bug reported only the counterbore annulus ({counterbore_annulus:.3} mm^3); the \
         measured {measured_removed:.3} mm^3 must include the through bore"
    );
    assert!(
        (counterbore.volume_delta_mm3 + expected_removed).abs() <= 1e-6 * expected_removed,
        "volume_delta must be the negative whole-feature removal, got {:.9}",
        counterbore.volume_delta_mm3
    );
}

/// Register S13 (same field-accounting class, multi-cut feature): `pattern_circular` performs one
/// boolean per hole but the old timeline recorded only the *last* hole's ΔV (502.655 instead of
/// 3,015.929 mm^3 for six holes).
#[test]
fn pattern_volume_fields_cover_every_hole() {
    let mut state = McpWorkspaceState::default();
    apply(
        &mut state,
        "let b = box(dx = 100.0mm, dy = 100.0mm, dz = 10.0mm)\n    |> pattern_circular(count = 6, pcd = 60.0mm, hole_diam = 8.0mm, depth = 10.0mm);",
    );
    let plate = &state.snapshots[0];
    let pattern = &state.snapshots[1];
    assert_eq!(pattern.op_kind, ConstructiveOpKind::CircularPattern);
    let one_hole = std::f64::consts::PI * 4.0_f64.powi(2) * 10.0;
    let expected_removed = 6.0 * one_hole;
    assert!(
        (pattern.volume_before_mm3 - plate.volume_after_mm3).abs() <= 1e-9 * plate.volume_after_mm3,
        "volume_before must be the plate volume, got {:.9} vs {:.9}",
        pattern.volume_before_mm3,
        plate.volume_after_mm3
    );
    let measured_removed = pattern.volume_before_mm3 - pattern.volume_after_mm3;
    assert!(
        (measured_removed - expected_removed).abs() <= 1e-6 * expected_removed,
        "six pattern holes must all be counted: expected {expected_removed:.9} mm^3, measured {measured_removed:.9}"
    );
    assert!(
        (pattern.volume_delta_mm3 - (pattern.volume_after_mm3 - pattern.volume_before_mm3)).abs()
            <= 1e-9 * plate.volume_after_mm3,
        "pattern volume fields must agree"
    );
}

/// Register S12: the ring-shaped gasket-groove **tool body** (`ring = outer prism - inner prism`)
/// removes 97% of its own volume by construction. The audit reported that construction boolean as
/// `ERR_CATASTROPHIC_OVERCUT` — a false positive on a solid that is never a manufactured part.
///
/// The fix distinguishes the roles: the tool body is excluded from part-level volume heuristics
/// (and that exclusion is reported, never silent), the final part is still audited normally, and a
/// DFM audit aimed at the tool body refuses explicitly instead of returning false violations.
#[test]
fn dfm_no_false_positive_on_groove_tool() {
    // outer ring prism 180x110x2 minus inner 178x108x2 => ring volume 1,152 of 39,600 (97.1% cut).
    let source = r#"
let part = box(dx = 180.0mm, dy = 110.0mm, dz = 30.0mm);
let ring_o = box(dx = 180.0mm, dy = 110.0mm, dz = 2.0mm);
let ring_i = box(dx = 178.0mm, dy = 108.0mm, dz = 2.0mm);
let b_groove = boolean_subtract(base = ring_o, tool = ring_i);
let final = boolean_subtract(base = part, tool = b_groove);
"#;
    let mut state = McpWorkspaceState::default();
    apply(&mut state, source);

    let tool_step = state
        .snapshots
        .iter()
        .position(|snap| {
            snap.op_kind == ConstructiveOpKind::BooleanSubtract
                && snap.volume_before_mm3 > 1e-3
                && (snap.volume_before_mm3 - snap.volume_after_mm3) > 0.90 * snap.volume_before_mm3
        })
        .expect("the fixture must contain the >90%-removal groove tool construction step");
    assert_eq!(tool_step, 3, "fixture layout: part, ring_o, ring_i, b_groove, final");

    // 1. No part-health error may be attached to the tool-body step.
    let audit_result = audit(&mut state);
    let issues = audit_result["issues"].as_array().expect("issue list");
    assert!(
        !issues
            .iter()
            .any(|issue| issue["severity"] == "ERROR" && issue["step_index"].as_u64() == Some(tool_step as u64)),
        "the groove tool body must not be reported with part errors, got {issues:?} (register S12)"
    );
    assert!(
        !issues.iter().any(|issue| issue["code"] == "ERR_CATASTROPHIC_OVERCUT"),
        "a construction tool body's own gutting boolean is not a catastrophic overcut: {issues:?}"
    );
    // 2. The exclusion is explicit: the payload names the tool body and why it was not judged.
    let tool_steps = audit_result["tool_body_steps"]
        .as_array()
        .expect("the audit must expose which steps are construction tool bodies");
    assert!(
        tool_steps.iter().any(|step| step.as_u64() == Some(tool_step as u64)),
        "the groove tool construction step must be listed as a tool body, got {tool_steps:?}"
    );
    let not_audited = audit_result["not_audited_as_part"]
        .as_array()
        .expect("the audit must report what it did not judge as a part");
    let record = not_audited
        .iter()
        .find(|record| record["step_index"].as_u64() == Some(tool_step as u64))
        .expect("the tool body must have an explicit not-audited-as-part record");
    assert_eq!(record["role"], "construction_tool_body");
    let skipped = record["skipped_checks"].as_array().expect("skipped checks list");
    assert!(
        skipped.iter().any(|code| code == "ERR_CATASTROPHIC_OVERCUT"),
        "the skipped part-level check must be named, got {skipped:?}"
    );
    assert!(
        record["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("manufactured part"),
        "the record must explain the body is not a manufactured part: {record}"
    );

    // 3. DFM aimed at the tool body must refuse explicitly — not fabricate violations, and not
    //    return an empty list that reads as "healthy".
    let rolled = rollback(&mut state, tool_step);
    assert_eq!(rolled["supported"], true, "rollback to the tool body step: {rolled}");
    let dfm_tool = dfm(&mut state, "Cnc3Axis");
    assert_ne!(
        dfm_tool["supported"], true,
        "DFM must not present a construction tool body as an audited part: {dfm_tool}"
    );
    assert_eq!(dfm_tool["status"], "unsupported", "{dfm_tool}");
    let reason = dfm_tool["reason"].as_str().expect("the refusal must carry a reason");
    assert!(
        reason.contains("construction tool body") && reason.contains("manufactured part"),
        "the refusal must name the role and why: {reason}"
    );
    assert!(
        dfm_tool.get("violations").is_none(),
        "a refused DFM audit must not invent a violation list: {dfm_tool}"
    );
    assert!(
        dfm_tool["hint"].as_str().map(|h| !h.is_empty()) == Some(true),
        "{dfm_tool}"
    );

    // 4. The final part is still audited normally: the refusal is targeted, not a blanket refusal.
    let last = state.snapshots.len() - 1;
    rollback(&mut state, last);
    let dfm_final = dfm(&mut state, "Cnc3Axis");
    assert_eq!(
        dfm_final["supported"], true,
        "the final part must still get a DFM verdict: {dfm_final}"
    );
    assert_eq!(dfm_final["process"], "Cnc3Axis");
    assert!(dfm_final["violation_count"].is_u64(), "{dfm_final}");
}

/// S12 honesty rule: "could not audit" must never be reported as "healthy". Before the fix an
/// empty workspace answered the audit tool with `issue_count: 0`.
#[test]
fn empty_timeline_audit_is_explicitly_unsupported() {
    let mut state = McpWorkspaceState::default();
    let result = audit(&mut state);
    assert_ne!(
        result["supported"], true,
        "an empty audit must not claim support: {result}"
    );
    assert_eq!(result["status"], "unsupported", "{result}");
    let reason = result["reason"].as_str().expect("reason text");
    assert!(
        reason.contains("no evaluated") || reason.contains("timeline"),
        "the reason must say there was nothing to audit: {reason}"
    );
    assert!(
        result.get("issues").is_none(),
        "a refused audit must not carry an (empty) issue list: {result}"
    );
}
