//! WP-S9: honesty of the geometry-health audit, the constructive timeline volume fields and the
//! DFM role split (register S12/S13).
//!
//! Every test drives the shipped MCP tool surface (`dispatch_mcp_tool`) with `.aether` source, so
//! the assertions pin the user-visible payloads, not an internal helper.

use aether_contracts::ConstructiveOpKind;
use aether_mcp::introspection::GeometryHealthAuditor;
use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};

fn dispatch(state: &mut McpWorkspaceState, tool: &str, arguments: Value) -> Value {
    dispatch_mcp_tool(state, tool, &arguments).expect("MCP tool must dispatch")
}

fn apply(state: &mut McpWorkspaceState, source: &str) -> Value {
    let result = dispatch(state, "aether_apply_code_patch", json!({ "source_code": source }));
    assert_eq!(result["supported"], true, "failed to evaluate the fixture: {result}");
    result
}

fn audit(state: &mut McpWorkspaceState) -> Value {
    dispatch(state, "aether_audit_geometry_health", json!({}))
}

fn dfm(state: &mut McpWorkspaceState, process: &str) -> Value {
    dispatch(
        state,
        "aether_check_dfm_manufacturability",
        json!({ "process": process }),
    )
}

fn rollback(state: &mut McpWorkspaceState, step_index: usize) -> Value {
    dispatch(state, "aether_rollback_to_feature", json!({ "step_index": step_index }))
}

fn issues(payload: &Value) -> &[Value] {
    payload["issues"]
        .as_array()
        .map(|issues| issues.as_slice())
        .expect("the audit payload must carry an issue list")
}

fn has_code(payload: &Value, code: &str) -> bool {
    issues(payload).iter().any(|issue| issue["code"] == code)
}

fn find_code<'a>(payload: &'a Value, code: &str) -> Option<&'a Value> {
    issues(payload).iter().find(|issue| issue["code"] == code)
}

fn fillet_check(payload: &Value, step_index: usize) -> Option<&Value> {
    payload["fillet_checks"]
        .as_array()?
        .iter()
        .find(|record| record["step_index"].as_u64() == Some(step_index as u64))
}

const R40_SOURCE: &str =
    "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> fillet(target = edges(convex), radius = 40.0mm);";

/// Register S12: `fillet(radius = 40mm)` on a 100x80x50 box is geometrically impossible, yet the
/// analytic engine returned success + `watertight = true` and the body lost 52.2% of its volume
/// (400,000 -> 191,313.377 mm^3). The health audit reported 0 issues.
///
/// The audit verdict now rests on geometric evidence recovered from the step's *request*:
/// * the measured blend radius must equal the requested radius (a silent shrink is an ERROR);
/// * for the `edges(convex)` selector the request must fit the input faces: a tangent contact sits
///   `r` mm from each beveled edge, so a face carrying two selected edges needs `2r <= span`.
///   The 50 mm side faces of the R40 box cannot hold `2 x 40 = 80 mm`, which is the proof that the
///   requested radius does not fit — the body was cut by an impossible fillet.
///
/// The bounding-box shift is kept as a WARNING hint only; it is not an error by itself (see the
/// polygon-extrusion regression below).
#[test]
fn health_audit_flags_52pct_shrink() {
    let mut state = McpWorkspaceState::default();
    let applied = match dispatch_mcp_tool(
        &mut state,
        "aether_apply_code_patch",
        &json!({ "source_code": R40_SOURCE }),
    ) {
        Ok(applied) => applied,
        Err(error) => {
            // WP-S4 (now merged) refuses the infeasible R40 fillet inside the evaluator. The MCP
            // convention for a failing tool call is a JSON-RPC error (WP-S1), and that refusal is
            // an equally honest resolution of register S12/S09: assert it names the request.
            assert!(
                error.contains("fillet") && (error.contains("radius") || error.contains("40")),
                "a refused R40 fillet must explain the radius, got: {error}"
            );
            return;
        }
    };
    // A structured refusal result is also accepted (older product shape / other refusals).
    if applied["supported"] != true {
        let reason = applied["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("fillet") && (reason.contains("radius") || reason.contains("cannot")),
            "a refused R40 fillet must explain the radius, got: {reason}"
        );
        return;
    }
    let fillet_snapshot = state
        .snapshots
        .iter()
        .find(|snapshot| snapshot.op_kind == ConstructiveOpKind::Fillet)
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
    let flagged = find_code(&audit_result, "ERR_FILLET_RADIUS_INFEASIBLE").unwrap_or_else(|| {
        panic!(
            "the infeasible R40 fillet must be flagged by the geometric fit check, got {:?} (register S12)",
            issues(&audit_result)
        )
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
        message.contains("tangent contact") && message.contains("40.000"),
        "the message must state the measured fit evidence, got: {message}"
    );

    // The bounding-box evidence is retained as a WARNING hint (never an ERROR of its own).
    let hint = find_code(&audit_result, "WARN_FILLET_BBOX_SHRINK")
        .expect("the bbox shift hint must still be reported for this body");
    assert_eq!(hint["severity"], "WARNING", "{hint}");
    assert!(
        !has_code(&audit_result, "ERR_FILLET_BBOX_SHRINK"),
        "the bbox shift must not be an ERROR code anymore: {audit_result}"
    );
    assert!(
        audit_result["issue_count"].as_u64().unwrap() >= 1,
        "a broken body must not be reported as 0 issues: {audit_result}"
    );

    // The explicit record shows which evidence decided, instead of a bare verdict.
    let record = fillet_check(&audit_result, fillet_step_index).expect("per-fillet check record");
    assert_eq!(record["status"], "error", "{record}");
    assert_eq!(
        record["radius_identity"], "pass",
        "R40 really has a 40mm blend: {record}"
    );
    assert_eq!(record["contact_span"], "infeasible", "{record}");
    assert_eq!(record["requested_radius_mm"].as_f64(), Some(40.0), "{record}");
    assert_eq!(record["measured_radius_mm"].as_f64(), Some(40.0), "{record}");

    // `aether_apply_code_patch` runs the same audit, so the finding is visible on the evaluation
    // result as well (this is what an agent reads right after modelling).
    let apply_issues = applied["health_issues"].as_array().expect("health_issues array");
    assert!(
        apply_issues
            .iter()
            .any(|issue| issue["code"] == "ERR_FILLET_RADIUS_INFEASIBLE"),
        "the evaluation result must carry the finding, got {apply_issues:?}"
    );

    // The other direction of honesty: a legal fillet with the *same* selector must not be flagged.
    let mut legal = McpWorkspaceState::default();
    apply(
        &mut legal,
        "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> fillet(target = edges(convex), radius = 2.0mm);",
    );
    let legal_audit = audit(&mut legal);
    assert!(
        !issues(&legal_audit).iter().any(|issue| issue["severity"] == "ERROR"),
        "a legal R2 fillet must not raise any ERROR, got {:?}",
        issues(&legal_audit)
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
        !issues(&cube_audit).iter().any(|issue| issue["severity"] == "ERROR"),
        "a legal 4.9mm fillet on a 10mm cube removes 48.7% of the volume but is valid, got {cube_audit}"
    );
}

/// P1 regression (independent review of the first WP-S9 round): a legal rolling-ball fillet on a
/// **polygonal extrusion** legitimately moves the solid's bounding box inward, because the bbox
/// X/Y extremes are sharp profile vertices that the fillet rounds off. The first round's
/// `ERR_FILLET_BBOX_SHRINK` criterion reported this legal body as an ERROR ("the requested radius
/// does not fit the body"), which is a false positive introduced by the audit itself.
///
/// The fixed criterion must verify the request geometrically (measured blend == requested, and the
/// contact span fits) and keep the bbox move as a WARNING hint only.
#[test]
fn legit_polygon_extrusion_fillet_not_flagged() {
    // Triangular profile 40 x 30, extruded 20 mm, all convex edges filleted R2.
    let source = r#"
sketch tri {
    point p0 = [0.0, 0.0];
    point p1 = [40.0, 0.0];
    point p2 = [20.0, 30.0];
    line e0(p0, p1);
    line e1(p1, p2);
    line e2(p2, p0);
}
let f = extrude(sketch = tri, distance = 20.0mm)
    |> fillet(target = edges(convex), radius = 2.0mm);
"#;
    let mut state = McpWorkspaceState::default();
    let applied = apply(&mut state, source);
    assert_eq!(
        applied["supported"], true,
        "the legal fillet body must evaluate: {applied}"
    );
    let fillet_snapshot = state
        .snapshots
        .iter()
        .find(|snapshot| snapshot.op_kind == ConstructiveOpKind::Fillet)
        .expect("the fixture must produce a Fillet snapshot");
    let fillet_step_index = fillet_snapshot.step_index;
    // Pin the exact situation that used to trip the false positive: a legitimate ~3% volume
    // removal and an inward bbox move (the bbox extremes are sharp vertices here).
    let removed = fillet_snapshot.volume_before_mm3 - fillet_snapshot.volume_after_mm3;
    let removed_fraction = removed / fillet_snapshot.volume_before_mm3;
    assert!(
        (removed_fraction - 0.03046).abs() < 5e-3,
        "the legal triangle fillet removes ~3.04% (got {:.5}); if this changed the regression no longer covers P1",
        removed_fraction
    );
    let bbox_shrank = (0..3).any(|axis| {
        (fillet_snapshot.bbox_min_mm[axis] - state.snapshots[0].bbox_min_mm[axis]) > 1e-3
            || (state.snapshots[0].bbox_max_mm[axis] - fillet_snapshot.bbox_max_mm[axis]) > 1e-3
    });
    assert!(
        bbox_shrank,
        "the fixture must reproduce the legitimate bbox shift that the old ERROR criterion flagged"
    );

    let audit_result = audit(&mut state);
    let audit_issues = issues(&audit_result);
    assert!(
        !audit_issues.iter().any(|issue| issue["severity"] == "ERROR"),
        "a legal polygon-extrusion fillet must not be an ERROR, got {audit_issues:?}"
    );
    assert!(
        !audit_issues
            .iter()
            .any(|issue| issue["code"].as_str().unwrap_or("").starts_with("ERR_")),
        "no ERR_* issue may be raised for the legal body, got {audit_issues:?}"
    );
    // The bbox move may still be reported, but only as a hint with WARNING severity.
    if let Some(hint) = find_code(&audit_result, "WARN_FILLET_BBOX_SHRINK") {
        assert_eq!(hint["severity"], "WARNING", "the bbox hint must stay a warning: {hint}");
    }
    let record = fillet_check(&audit_result, fillet_step_index).expect("per-fillet check record");
    assert_eq!(record["status"], "verified", "the request is verifiable: {record}");
    assert_eq!(record["radius_identity"], "pass", "{record}");
    assert_eq!(record["contact_span"], "pass", "{record}");
    assert_eq!(record["requested_radius_mm"].as_f64(), Some(2.0), "{record}");
    let measured = record["measured_radius_mm"].as_f64().expect("measured blend radius");
    assert!(
        (measured - 2.0).abs() < 1e-6,
        "the legal fillet really produced R2, got {measured}"
    );
}

/// Register S09 (same request-verification layer): a fillet whose requested radius the engine
/// reduced (R20 on an 8 mm plate -> 7.68 mm) must be reported — but exactly once.
///
/// Authoritative-severity policy: the engine's own `WARN_FILLET_DEGRADED` is the report for a
/// disclosed reduction, so the audit does not duplicate it with an ERROR; the per-fillet record
/// keeps `radius_identity: fail` / `status: degraded`. A *silent* reduction (no warning) is the
/// case that raises `ERR_FILLET_RADIUS_NOT_BUILT` (see the code path in `introspection.rs`).
#[test]
fn fillet_radius_reduction_is_flagged() {
    let source = "let housing = box(dx = 100.0mm, dy = 80.0mm, dz = 8.0mm)\n    |> fillet(target = edges(convex), radius = 20.0mm);";
    let mut state = McpWorkspaceState::default();
    let applied = match dispatch_mcp_tool(&mut state, "aether_apply_code_patch", &json!({ "source_code": source })) {
        Ok(applied) => applied,
        Err(error) => {
            // WP-S4 refuses the silent self-heal inside the evaluator (JSON-RPC error, WP-S1
            // convention); the refusal names the radius and resolves the same register entry.
            assert!(
                error.contains("radius") || error.contains("fillet"),
                "a refused degraded fillet must explain the radius, got: {error}"
            );
            return;
        }
    };
    let refused = applied["supported"] != true;
    if refused {
        // WP-S4 (in flight) refuses the silent self-heal inside the evaluator; the refusal must name
        // the radius and is an honest resolution of the same register entry.
        let reason = applied["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("radius") || reason.contains("fillet"),
            "a refused degraded fillet must explain the radius, got: {reason}"
        );
        return;
    }
    let audit_result = audit(&mut state);
    // The disclosed degradation is the authoritative report: one WARN, no duplicate ERROR.
    assert!(
        has_code(&audit_result, "WARN_FILLET_DEGRADED"),
        "the degradation warning must be preserved: {audit_result}"
    );
    assert!(
        !has_code(&audit_result, "ERR_FILLET_RADIUS_NOT_BUILT"),
        "a disclosed reduction must not be duplicated as an ERROR: {audit_result}"
    );
    assert!(
        !issues(&audit_result).iter().any(|issue| issue["severity"] == "ERROR"),
        "the disclosed degradation is a WARNING-severity report: {audit_result}"
    );
    let record = fillet_check(&audit_result, 1).expect("per-fillet check record");
    assert_eq!(record["status"], "degraded", "{record}");
    assert_eq!(record["radius_identity"], "fail", "{record}");
    let measured = record["measured_radius_mm"].as_f64().expect("measured radius");
    assert!(
        measured < 20.0 && measured > 0.0,
        "the measured blend must be below the request, got {measured}"
    );
}

/// P1′ regression (independent re-review of the round-2 fix): the request-fit proof must measure the
/// face width **in the face plane between the actual selected edge lines**, not a face-bbox
/// projection. The round-2 check used the smallest bbox extent of the face, which under-reports the
/// width of any slanted face:
/// * trapezoidal extrusion (bottom 1000, top 800, height 1000, extruded 500): the slanted side face
///   is 1005 x 500 mm, but its bbox is only 100 mm across, so a legal `r = 51` (2r = 102) was
///   reported as infeasible — even though the requested radius was measured at 51.000 mm with no
///   degradation warning;
/// * rhombus extrusion (diagonals 40 x 80, extruded 30, side 44.72 mm): the side face is
///   44.72 x 30 mm, but its bbox is 20 mm across, so a legal `r = 13` (2r = 26) was reported as
///   infeasible.
///
/// Both bodies are legal (0 ERROR) and must be `verified` by the in-plane parallel-edge-pair proof.
#[test]
fn slanted_face_fillet_not_flagged() {
    let trapezoid = r#"
sketch trapezoid {
    point p0 = [0.0, 0.0];
    point p1 = [1000.0, 0.0];
    point p2 = [900.0, 1000.0];
    point p3 = [100.0, 1000.0];
    line e0(p0, p1);
    line e1(p1, p2);
    line e2(p2, p3);
    line e3(p3, p0);
}
let f = extrude(sketch = trapezoid, distance = 500.0mm)
    |> fillet(target = edges(convex), radius = 51.0mm);
"#;
    assert_slanted_fillet_verified("trapezoid R51", trapezoid, 51.0);

    let rhombus = r#"
sketch rhombus {
    point p0 = [40.0, 40.0];
    point p1 = [20.0, 80.0];
    point p2 = [0.0, 40.0];
    point p3 = [20.0, 0.0];
    line e0(p0, p1);
    line e1(p1, p2);
    line e2(p2, p3);
    line e3(p3, p0);
}
let f = extrude(sketch = rhombus, distance = 30.0mm)
    |> fillet(target = edges(convex), radius = 13.0mm);
"#;
    assert_slanted_fillet_verified("rhombus R13", rhombus, 13.0);
}

fn assert_slanted_fillet_verified(label: &str, source: &str, expected_radius: f64) {
    let mut state = McpWorkspaceState::default();
    let applied = dispatch(&mut state, "aether_apply_code_patch", json!({ "source_code": source }));
    assert!(
        applied["supported"] == true,
        "{label}: a legal slanted-face fillet must evaluate, got {applied}"
    );
    let fillet_step_index = state
        .snapshots
        .iter()
        .find(|snapshot| snapshot.op_kind == ConstructiveOpKind::Fillet)
        .expect("the fixture must produce a Fillet snapshot")
        .step_index;
    let audit_result = audit(&mut state);
    let audit_issues = issues(&audit_result);
    assert!(
        !audit_issues.iter().any(|issue| issue["severity"] == "ERROR"),
        "{label}: a legal slanted-face fillet must not be an ERROR, got {audit_issues:?}"
    );
    assert!(
        !audit_issues
            .iter()
            .any(|issue| issue["code"].as_str().unwrap_or("").starts_with("ERR_")),
        "{label}: no ERR_* issue may be raised, got {audit_issues:?}"
    );
    let record =
        fillet_check(&audit_result, fillet_step_index).unwrap_or_else(|| panic!("{label}: per-fillet check record"));
    assert_eq!(record["status"], "verified", "{label}: {record}");
    assert_eq!(record["radius_identity"], "pass", "{label}: {record}");
    assert_eq!(record["contact_span"], "pass", "{label}: {record}");
    assert_eq!(
        record["requested_radius_mm"].as_f64(),
        Some(expected_radius),
        "{label}: {record}"
    );
    let measured = record["measured_radius_mm"]
        .as_f64()
        .unwrap_or_else(|| panic!("{label}: measured radius"));
    assert!(
        (measured - expected_radius).abs() < 1e-6,
        "{label}: the legal fillet really produced R{expected_radius}, got {measured}"
    );
}

/// S12 honesty rule for the audit's own coverage: when the audit cannot recover the fillet request
/// (the public `audit_timeline(&snapshots)` API has no AST context, e.g. a hand-assembled timeline),
/// the fillet must be reported as `UNKNOWN_FILLET_UNVERIFIED` — "could not check" must never be
/// presented as healthy. The request-aware MCP path verifies the same snapshots instead.
#[test]
fn unverifiable_fillet_is_reported_as_unknown() {
    let source =
        "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> fillet(target = edges(convex), radius = 2.0mm);";
    let mut state = McpWorkspaceState::default();
    apply(&mut state, source);

    // Context-free public API: the request is not available, so the verdict must be an explicit
    // unknown rather than an empty ("healthy") issue list.
    let context_free = GeometryHealthAuditor::audit_timeline(&state.snapshots);
    let unknown = context_free
        .iter()
        .find(|issue| issue.code == "UNKNOWN_FILLET_UNVERIFIED")
        .unwrap_or_else(|| panic!("an unverifiable fillet must be an explicit UNKNOWN, got {context_free:?}"));
    assert_eq!(unknown.severity, "UNKNOWN");
    assert!(
        unknown.message.contains("could not be verified"),
        "the unknown must state why: {}",
        unknown.message
    );

    // The shipped MCP path carries the request from the source and verifies it.
    let verified = audit(&mut state);
    assert!(
        !has_code(&verified, "UNKNOWN_FILLET_UNVERIFIED"),
        "the request-aware audit must verify a literal-radius fillet: {verified}"
    );
    let record = fillet_check(&verified, 1).expect("per-fillet check record");
    assert_eq!(record["status"], "verified", "{record}");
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
    assert!(
        !issues(&audit_result)
            .iter()
            .any(|issue| issue["severity"] == "ERROR" && issue["step_index"].as_u64() == Some(tool_step as u64)),
        "the groove tool body must not be reported with part errors, got {:?} (register S12)",
        issues(&audit_result)
    );
    assert!(
        !has_code(&audit_result, "ERR_CATASTROPHIC_OVERCUT"),
        "a construction tool body's own gutting boolean is not a catastrophic overcut: {audit_result}"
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
        dfm_tool["hint"].as_str().map(|hint| !hint.is_empty()) == Some(true),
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
