//! WP-S10 — MCP-level decompile honesty (`aether_decompile_step_to_dsl`).
//!
//! The MCP tool used to return the legacy `generate_aether_dsl -> String` payload as an
//! unqualified success, so a caller could not tell an exact reverse-engineering result from one
//! whose re-evaluated volume is +49% wrong, and duplicate generated parameter names were never
//! surfaced. The tool now re-evaluates the emitted DSL through the same workspace kernel family
//! and reports `lossy`/`degraded` plus the real error, or returns an MCP `unsupported` result
//! instead of a fake success.

use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};

/// Audited DEEP_TEST N8 exact-volume reference shaft. On the merged (post-WP-S3) kernel the
/// decompiled DSL recognises the keyway as a pocket and rebuilds ~183,092 mm³ against
/// 123,344.08 mm³ (~+48.4% in the default build; see [`REBUILD_PINS`] for the measured per-backend
/// values). The pre-WP-S3 audit value was 183,732.39 mm³ (+48.9%), and the shift is recorded in
/// docs/evidence/baseline_changes/ledger.jsonl (WP-S10 entries).
const SHAFT: &str = include_str!("../../../docs/evidence/deep_test/models/s01b_shaft_ref.aether");
/// Audited DEEP_TEST N8 bracket: the recognised feature set collides on `hole_diam_1`.
const BRACKET: &str = include_str!("../../../docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether");

/// Measured reconstruction pins for the audited s01b shaft, one per workspace backend.
///
/// The MCP tool verifies the emitted DSL on a private `WorkspaceKernel` (never on the caller's
/// state). The default build uses the analytic `HybridGeometryKernel`; `--features occt` uses
/// `AutoKernel`, which routes some of the emitted operations through OCCT and therefore rebuilds
/// the *same* DSL with a slightly different volume (larger by 1,459.27 mm³, i.e. +1.18 percentage
/// points of loss). Both entries are real measured values from this repository:
///
/// * analytic pair: `cargo test -j 1 -p aether-mcp --test wp_s10_mcp_decompile -- --nocapture`
/// * OCCT pair: `cargo test -j 1 -p aether-mcp --features occt --test wp_s10_mcp_decompile -- --nocapture`
///
/// The assertion below accepts exactly one measured pair and requires the volume and the
/// percentage to belong to the same backend; the 0.1% lossy threshold itself is unchanged.
const REBUILD_PINS: &[(&str, f64, f64)] = &[
    (
        "analytic HybridGeometryKernel (default build)",
        183_092.389_831_207_14,
        48.440_355_216_170_84,
    ),
    (
        "OCCT AutoKernel (--features occt)",
        184_551.659_374_967_97,
        49.623_443_653_826_26,
    ),
];

fn evaluate(state: &mut McpWorkspaceState, source: &str) -> Value {
    let result = dispatch_mcp_tool(state, "aether_apply_code_patch", &json!({ "source_code": source }))
        .expect("aether_apply_code_patch dispatches");
    assert_eq!(result["supported"], true, "the fixture must evaluate: {result}");
    result
}

fn decompile(state: &mut McpWorkspaceState, part_name: &str) -> Value {
    dispatch_mcp_tool(
        state,
        "aether_decompile_step_to_dsl",
        &json!({ "part_name": part_name }),
    )
    .expect("aether_decompile_step_to_dsl dispatches")
}

#[test]
fn mcp_decompile_reports_lossy() {
    let mut state = McpWorkspaceState::default();
    evaluate(&mut state, SHAFT);
    let result = decompile(&mut state, "shaft");
    println!(
        "{}",
        serde_json::to_string_pretty(&result).expect("tool result serializes")
    );

    assert_eq!(result["tool"], "aether_decompile_step_to_dsl");
    assert_eq!(
        result["supported"], true,
        "a lossy result is still a performed computation: {result}"
    );
    assert_eq!(result["status"], "ok");

    // The honest fields: the round trip is labelled lossy/degraded and carries the real error.
    assert_eq!(
        result["lossy"], true,
        "a +48.44% rebuild must be reported as lossy: {result}"
    );
    assert_eq!(
        result["degraded"], true,
        "a lossy round trip must be flagged degraded: {result}"
    );
    assert!(
        result["degraded_reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "a degraded result must explain why: {result}"
    );
    let error_percent = result["volume_error_percent"]
        .as_f64()
        .expect("volume_error_percent must be a number");
    let error_mm3 = result["volume_error_mm3"]
        .as_f64()
        .expect("volume_error_mm3 must be a number");
    assert!(
        error_percent > 0.1,
        "measured error must exceed the 0.1% threshold, got {error_percent:+.6}%"
    );
    assert!(
        error_percent > 40.0,
        "the audited DEEP_TEST N8 shaft round trip is far above the threshold on every backend, got {error_percent:+.6}%"
    );
    assert!(
        error_mm3 > 0.0,
        "the reported error must be a real positive mm^3 value, got {error_mm3}"
    );
    let reconstructed = result["reconstructed_volume_mm3"]
        .as_f64()
        .expect("reconstructed_volume_mm3 must be a number");
    // Backend-robust pin: the same DSL is re-evaluated by the analytic kernel in the default build
    // and by the OCCT-routed AutoKernel under `--features occt`, so accept exactly one measured
    // (volume, percent) pair. The tolerance is far smaller than the analytic/OCCT gap (1,459 mm³ /
    // 1.18 percentage points), so a wrong backend or a regression cannot slip through.
    let matched_pin = REBUILD_PINS.iter().find(|(_, volume, percent)| {
        (reconstructed - volume).abs() / volume < 1e-3 && (error_percent - percent).abs() < 0.01
    });
    match matched_pin {
        Some((backend, _, _)) => println!(
            "matched backend pin: {backend} (reconstructed {reconstructed:.6} mm^3, error {error_percent:+.6}%)"
        ),
        None => panic!(
            "the measured pair (reconstructed {reconstructed:.6} mm^3, error {error_percent:+.6}%) does not match \
             any measured backend pin: {REBUILD_PINS:?}"
        ),
    }
    let (_, pinned_volume, pinned_percent) = matched_pin.expect("checked above");
    let expected_error_mm3 = *pinned_volume
        - result["source_volume_mm3"]
            .as_f64()
            .expect("source_volume_mm3 must be a number");
    assert!(
        (error_mm3 - expected_error_mm3).abs() < 1e-3,
        "the reported mm^3 error must agree with the matched backend pin: expected {expected_error_mm3:+.6}, got {error_mm3:+.6} (pin {pinned_percent:+.6}%)"
    );
    assert!(
        result["reconstructed_volume_mm3"].as_f64().is_some_and(|v| v > 0.0),
        "the reconstructed volume must be reported: {result}"
    );
    assert_eq!(
        result["lossy_threshold_percent"], 0.1,
        "the reporting threshold must be visible in the payload"
    );
    assert!(
        result["dsl"].as_str().is_some_and(|dsl| dsl.contains("|>")),
        "a lossy result must still carry the emitted DSL: {result}"
    );
}

#[test]
fn mcp_decompile_duplicate_params_is_refused() {
    let mut state = McpWorkspaceState::default();
    evaluate(&mut state, BRACKET);
    let result = decompile(&mut state, "bracket");
    println!(
        "{}",
        serde_json::to_string_pretty(&result).expect("tool result serializes")
    );

    assert_eq!(
        result["supported"], false,
        "the bracket cannot be decompiled soundly, so no success may be fabricated: {result}"
    );
    assert_eq!(
        result["status"], "unsupported",
        "the MCP convention is an explicit refusal: {result}"
    );
    let reason = result["reason"]
        .as_str()
        .expect("an unsupported result must carry a reason");
    assert!(
        reason.contains("hole_diam"),
        "the refusal must name the colliding parameter: {reason}"
    );
    assert!(
        result.get("dsl").is_none(),
        "an unsupported result must not carry a fabricated DSL: {result}"
    );
    assert!(
        result.get("lossy").is_none(),
        "an unsupported result must not carry a fabricated lossy verdict: {result}"
    );
}
