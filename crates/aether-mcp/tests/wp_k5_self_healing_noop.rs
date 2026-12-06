#![cfg(feature = "occt")]
//! WP-K5 follow-up (review H1) — the self-healing loop must not report a **no-op** as an applied patch.
//!
//! `aether_trigger_self_healing_loop` used to count every warning as one applied patch as soon as
//! `BidirectionalAstRewriter::rewrite_step_argument` answered `Ok`, even when the rewritten source
//! was byte-identical to the input. WP-K4's per-edge fillet precheck creates exactly that case: a
//! **partially feasible** fillet succeeds while skipping some selected edges, and its degradation
//! warning carries `fallback_value_mm == requested_value_mm` (nothing was shrunk — the *selection*
//! was reduced). Rewriting `radius = 20.0mm` to `radius = 20.0mm` changes nothing, so the loop
//! answered "Applied 1 patch(es)", the audit still reported `WARN_FILLET_DEGRADED`, and the source
//! was untouched — a new "success without a change" LIE (review H1).
//!
//! The criterion below is the contract: a healing run that cannot change anything must be an
//! explicit `supported: false` no-op with a reason (never `status: ok` + `patches_applied > 0`), and
//! it must not rewrite the source.

use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::json;

/// `box` + ⌀10 through bore + a fillet over **every** convex edge at r = 20 mm.
///
/// The block's twelve outer edges fit r = 20 (adjacent face spans 50–80 mm ⇒ estimates ≈ 49–78 mm),
/// while both bore-rim circles only have the 10 mm cylindrical face (estimate ≈ 9.8 mm) and are
/// skipped by WP-K4's precheck. The OCCT feature therefore *partially* succeeds: the applied edges
/// really got the requested radius, and the degradation is the reduced selection — exactly the
/// warning shape whose `fallback_value_mm == requested_value_mm`.
const PARTIAL_FILLET_SOURCE: &str = r#"
let valve = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 10.0mm, depth = 50.0mm)
    |> fillet(target = edges(convex), radius = 20.0mm);
"#;

#[test]
fn self_healing_noop_is_not_reported_as_applied() {
    let mut state = McpWorkspaceState::default();
    let evaluated = dispatch_mcp_tool(
        &mut state,
        "aether_apply_code_patch",
        &json!({ "source_code": PARTIAL_FILLET_SOURCE }),
    )
    .expect("aether_apply_code_patch must dispatch");
    assert_eq!(
        evaluated["supported"], true,
        "the partial fillet must evaluate: {evaluated}"
    );

    // The fixture must really be the "partial fillet" shape: a warning whose fallback radius equals
    // the requested radius (a reduced *selection*, not a reduced radius).
    let warning = state
        .snapshots
        .iter()
        .filter_map(|snapshot| snapshot.healing_warning.clone())
        .next_back()
        .expect("the partial fillet must report a degradation warning (D-023 wiring)");
    assert_eq!(
        warning.requested_value_mm, 20.0,
        "fixture: the fillet was requested at 20 mm, got {warning:?}"
    );
    assert_eq!(
        warning.fallback_value_mm, warning.requested_value_mm,
        "fixture: a partially feasible fillet keeps the requested radius (the selection is reduced), \
         got {warning:?}"
    );
    let source_before = state.source_code.clone();

    let healed = dispatch_mcp_tool(&mut state, "aether_trigger_self_healing_loop", &json!({}))
        .expect("aether_trigger_self_healing_loop must dispatch");

    // (1) H1: no-op must never be reported as an applied patch, and must not claim success.
    // The explicit refusal does not carry a `patches_applied` number at all; a number >0 here (or a
    // success envelope) is exactly the lie this criterion pins.
    assert_eq!(
        healed["supported"].as_bool(),
        Some(false),
        "H1: a healing run that cannot change anything must be an explicit no-op, not a success: {healed}"
    );
    assert_eq!(healed["status"], "unsupported", "H1: no-op status: {healed}");
    assert_eq!(
        healed["patches_applied"],
        serde_json::Value::Null,
        "H1: a refused no-op must not claim any applied patch: {healed}"
    );
    let reason = healed["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("no-op") || reason.contains("unchanged") || reason.contains("cannot change"),
        "H1: the no-op must name why it changed nothing, got: {reason}"
    );

    // (2) The workspace must still be honest after the refusal: source untouched, warning still
    //     visible (the caller has to act on the *selection*, not on a radius number).
    assert_eq!(
        state.source_code, source_before,
        "H1: the no-op healing run must not rewrite the source"
    );
    assert!(
        state
            .snapshots
            .iter()
            .any(|snapshot| snapshot.healing_warning.is_some()),
        "H1: the degradation warning must still be reported after the no-op refusal"
    );

    // (3) A second run must behave identically (idempotent no-op, no accumulating fake patches).
    let again = dispatch_mcp_tool(&mut state, "aether_trigger_self_healing_loop", &json!({}))
        .expect("aether_trigger_self_healing_loop must dispatch");
    assert_eq!(again["supported"].as_bool(), Some(false), "H1: repeated no-op: {again}");
    assert_eq!(
        again["patches_applied"],
        serde_json::Value::Null,
        "H1: repeated no-op must not claim patches: {again}"
    );
}
