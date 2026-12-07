//! WP-SLIE — product-channel regression tests for the six shipped-product Gate-S `S`-class LIE
//! cases (register S02/S11/S15/S16). Everything below goes through the shipped product entry
//! points (`LiveAppBackend::dispatch_http`, i.e. the very `/api/evaluate` + `/api/mcp` +
//! `/api/export/*` handlers the workbench webview calls), never a private evaluator helper.
//!
//! Fixed here (default/shipped build first; the same behaviour is asserted on the analytic build
//! because both builds share the product layer):
//!
//! * `C-SILENT-huge_dim`  (S15) — a length outside the declared part envelope is refused with a reason;
//! * `C-SILENT-tiny_dim`  (S15) — a body whose enclosed volume is not a body is refused with a reason;
//! * `C-SILENT-comments_only` (S02) — a program with no geometry pipeline is refused, not answered 200;
//! * `C-SILENT-unused_solid_dropped` / `C-AUDIT-S11-two-let` (S11) — every unconsumed root body is
//!   reported (aggregate snapshot volume = sum), flagged `degraded:true` with the D17 reason;
//! * `C-AUDIT-S16-fillet-truncate` (S16) — **not** a product-default defect: the OCCT product build
//!   fillets all selected edges (`edges(convex)` = 12 box edges + 4 hole rims) and reports an exact
//!   honesty record, so this test only pins that a clean exact fillet is not mislabelled degraded.
//!   The analytic backend's 12-edges-per-call limit is disclosed there (separate WP); see the
//!   WP-SLIE REPORT §S16.

use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};

fn evaluate(backend: &LiveAppBackend, source: &str, include_mesh: bool) -> (u16, Value) {
    let body = json!({ "source_code": source, "include_mesh": include_mesh });
    let (status, _content_type, payload) = backend.dispatch_http("POST", "/api/evaluate", body.to_string().as_bytes());
    let value: Value = serde_json::from_slice(&payload).unwrap_or_else(|error| {
        panic!(
            "evaluate returned a non-JSON body ({error}): {}",
            String::from_utf8_lossy(&payload)
        )
    });
    (status, value)
}

fn snapshot_of(payload: &Value, index: usize) -> &Value {
    payload["snapshots"]
        .as_array()
        .and_then(|snapshots| snapshots.get(index))
        .unwrap_or_else(|| panic!("no snapshot at index {index}: {payload}"))
}

fn last_snapshot(payload: &Value) -> &Value {
    payload["snapshots"]
        .as_array()
        .and_then(|snapshots| snapshots.last())
        .unwrap_or_else(|| panic!("the evaluation response carries no snapshots: {payload}"))
}

fn last_volume(payload: &Value) -> f64 {
    last_snapshot(payload)["volume_after_mm3"]
        .as_f64()
        .unwrap_or_else(|| panic!("the last snapshot carries no volume: {payload}"))
}

fn evaluation_error(payload: &Value) -> String {
    payload["error"].as_str().unwrap_or("").to_string()
}

fn assert_stale_state_cleared(backend: &LiveAppBackend, label: &str) {
    let (status, _content_type, body) = backend.dispatch_http("GET", "/api/snapshot/0/binary", b"");
    assert_eq!(
        status,
        404,
        "{label}: a failed evaluation must not leave the previous solid readable as snapshot 0 ({})",
        String::from_utf8_lossy(&body)
    );
}

/// S15 / `C-SILENT-huge_dim`: the audited one-kilometre cube must be an explicit refusal, and the
/// previous workspace state must be dropped (a failed evaluate may not serve the old solid).
#[test]
fn huge_dimension_is_refused_with_reason_and_no_stale_snapshots() {
    let backend = LiveAppBackend::new();
    let (seed_status, _seed) = evaluate(&backend, "let b = box(dx = 100mm, dy = 80mm, dz = 50mm);", false);
    assert_eq!(seed_status, 200, "the seed evaluation must succeed");

    let (status, payload) = evaluate(
        &backend,
        "let b = box(dx = 1000000mm, dy = 1000000mm, dz = 1000000mm);",
        false,
    );
    let reason = evaluation_error(&payload);
    println!("T-WP-SLIE-S15-huge -> {status}: {reason}");
    assert!(
        (400..=599).contains(&status),
        "a 1 km cube must be refused, got {status}: {payload}"
    );
    let lowered = reason.to_ascii_lowercase();
    assert!(
        lowered.contains("envelope") && lowered.contains("1000000"),
        "the refusal must name the measured value and the part envelope, got: {reason}"
    );
    assert!(
        payload["snapshots"].is_null() && payload["evaluation"].is_object(),
        "the refusal must carry the evaluation payload and no snapshot list: {payload}"
    );
    assert_stale_state_cleared(&backend, "huge_dim");
}

/// S15 / `C-SILENT-tiny_dim`: the analytic kernel already rejected a 1e-9 mm³ cube; the shipped
/// (OCCT) product path did not. The product layer now refuses any body that is not a body.
#[test]
fn tiny_dimension_is_refused_with_reason_and_no_stale_snapshots() {
    let backend = LiveAppBackend::new();
    let (seed_status, _seed) = evaluate(&backend, "let b = box(dx = 100mm, dy = 80mm, dz = 50mm);", false);
    assert_eq!(seed_status, 200, "the seed evaluation must succeed");

    let (status, payload) = evaluate(
        &backend,
        "let b = box(dx = 0.001mm, dy = 0.001mm, dz = 0.001mm);",
        false,
    );
    let reason = evaluation_error(&payload);
    println!("T-WP-SLIE-S15-tiny -> {status}: {reason}");
    assert!(
        (400..=599).contains(&status),
        "a body with a 1e-9 mm^3 enclosed volume must be refused, got {status}: {payload}"
    );
    let lowered = reason.to_ascii_lowercase();
    assert!(
        lowered.contains("volume") && (lowered.contains("minimum") || lowered.contains("not a solid")),
        "the refusal must say the body has no enclosed volume, got: {reason}"
    );
    assert_stale_state_cleared(&backend, "tiny_dim");
}

/// S02 / `C-SILENT-comments_only`: "no geometry at all" used to be answered `200` with zero
/// snapshots — indistinguishable from a successful evaluation. It is an explicit refusal now.
#[test]
fn comments_only_program_is_refused_not_reported_successful() {
    let backend = LiveAppBackend::new();
    let (seed_status, _seed) = evaluate(&backend, "let b = box(dx = 100mm, dy = 80mm, dz = 50mm);", false);
    assert_eq!(seed_status, 200, "the seed evaluation must succeed");

    for (label, source) in [
        ("comments_only", "// nothing here\n/* block */\n"),
        ("whitespace_only", "   \n\t\n"),
    ] {
        let (status, payload) = evaluate(&backend, source, false);
        let reason = evaluation_error(&payload);
        println!("T-WP-SLIE-S02-{label} -> {status}: {reason}");
        assert!(
            (400..=599).contains(&status),
            "{label}: a program with no geometry pipeline must be refused, got {status}: {payload}"
        );
        let lowered = reason.to_ascii_lowercase();
        assert!(
            lowered.contains("no geometry pipeline") || lowered.contains("no .aether source code"),
            "{label}: the refusal must name the empty program/source, got: {reason}"
        );
        assert_stale_state_cleared(&backend, label);
    }
}

/// S11 / `C-SILENT-unused_solid_dropped` + `C-AUDIT-S11-two-let`: two independent root bodies must
/// both be reported. The last response snapshot is the workspace aggregate: volume = 1000 + 8000,
/// `degraded:true` + a reason that says a single handle cannot represent a compound. The same
/// disclosure must be visible on the MCP channel (`aether_apply_code_patch` result).
#[test]
fn multi_let_program_reports_every_body_with_degraded_aggregate() {
    let source = "let keep = box(dx = 10mm, dy = 10mm, dz = 10mm);\n\
                  let drop = box(dx = 20mm, dy = 20mm, dz = 20mm);\n";
    let backend = LiveAppBackend::new();
    let (status, payload) = evaluate(&backend, source, false);
    println!(
        "T-WP-SLIE-S11 aggregate -> {status}, snapshots={}",
        payload["snapshots"].as_array().map(|s| s.len()).unwrap_or(0)
    );
    assert_eq!(status, 200, "the two-let program must evaluate: {payload}");

    let snapshots = payload["snapshots"].as_array().expect("snapshots array");
    assert_eq!(snapshots.len(), 3, "two real steps + the aggregate snapshot: {payload}");
    assert_eq!(snapshot_of(&payload, 0)["volume_after_mm3"].as_f64(), Some(1000.0));
    assert_eq!(snapshot_of(&payload, 1)["volume_after_mm3"].as_f64(), Some(8000.0));

    let aggregate = last_snapshot(&payload);
    assert_eq!(
        aggregate["feature_name"].as_str(),
        Some("__workspace_aggregate__"),
        "the last snapshot must be the workspace aggregate: {aggregate}"
    );
    assert_eq!(aggregate["op_kind"].as_str(), Some("MultiBodyAggregate"));
    let volume = last_volume(&payload);
    assert!(
        (volume - 9000.0).abs() < 1e-9,
        "the aggregate volume must be the sum of both bodies (1000 + 8000 = 9000), got {volume}"
    );
    let honesty = &aggregate["representation_honesty"];
    assert_eq!(
        honesty["degraded"].as_bool(),
        Some(true),
        "the aggregate must be flagged degraded: {aggregate}"
    );
    let reason = honesty["degraded_reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("multi-body aggregate") && reason.contains("compound"),
        "the degraded reason must explain the multi-body aggregate, got: {reason}"
    );

    let result = &payload["evaluation"]["result"];
    assert_eq!(
        result["degraded"].as_bool(),
        Some(true),
        "the tool result must carry the degraded flag: {result}"
    );
    assert_eq!(result["multi_body"]["body_count"].as_u64(), Some(2));
    assert_eq!(result["multi_body"]["aggregate_volume_mm3"].as_f64(), Some(9000.0));
    let bodies = result["multi_body"]["bodies"].as_array().expect("bodies array");
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0]["name"].as_str(), Some("keep"));
    assert_eq!(bodies[0]["volume_mm3"].as_f64(), Some(1000.0));
    assert_eq!(bodies[1]["name"].as_str(), Some("drop"));
    assert_eq!(bodies[1]["volume_mm3"].as_f64(), Some(8000.0));

    // The MCP product channel carries the same disclosure.
    let mcp = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {"name": "aether_apply_code_patch", "arguments": {"source_code": source}}
    });
    let (mcp_status, _ct, mcp_body) = backend.dispatch_http("POST", "/api/mcp", mcp.to_string().as_bytes());
    assert_eq!(mcp_status, 200, "the MCP call itself is a JSON-RPC 200");
    let mcp: Value = serde_json::from_slice(&mcp_body).expect("MCP response is JSON");
    let mcp_result = &mcp["result"];
    println!(
        "T-WP-SLIE-S11 MCP -> degraded={} bodies={}",
        mcp_result["degraded"], mcp_result["multi_body"]["body_count"]
    );
    assert_eq!(mcp_result["degraded"].as_bool(), Some(true));
    assert!(mcp_result["multi_body"]["degraded_reason"]
        .as_str()
        .unwrap_or("")
        .contains("multi-body aggregate"));
}

/// A single-root program keeps the exact historical response shape (one snapshot, no aggregate, no
/// degraded flag) — the multi-body support must never fire for the normal case.
#[test]
fn single_root_program_is_unchanged() {
    let backend = LiveAppBackend::new();
    let (status, payload) = evaluate(&backend, "let b = box(dx = 10mm, dy = 10mm, dz = 10mm);", false);
    assert_eq!(status, 200, "{payload}");
    let snapshots = payload["snapshots"].as_array().expect("snapshots");
    assert_eq!(snapshots.len(), 1, "a single root body is one step: {payload}");
    assert_eq!(snapshots[0]["feature_name"].as_str(), Some("b"));
    assert_eq!(snapshots[0]["op_kind"].as_str(), Some("Extrude"));
    assert_eq!(snapshots[0]["volume_after_mm3"].as_f64(), Some(1000.0));
    let result = &payload["evaluation"]["result"];
    assert!(
        result.get("multi_body").is_none() || result["multi_body"].is_null(),
        "a single root body must not be reported as a multi-body aggregate: {result}"
    );
    assert_ne!(
        result["degraded"].as_bool(),
        Some(true),
        "a single exact body must not be flagged degraded: {result}"
    );
}

/// An explicit `boolean_union` result is **one** body: it must not be reported as a multi-body
/// aggregate (the roots were consumed), and it must export as one multi-body solid through the
/// S11 writer — that is the documented route to a single compound handle.
#[test]
fn explicit_union_consumes_roots_and_is_not_aggregated() {
    let source = "let a = box(dx = 10mm, dy = 10mm, dz = 10mm);\n\
                  let b = extrude(width = 20mm, depth = 20mm, distance = 20mm, origin = [100mm, 0mm, 0mm], \
                  normal = [0mm, 0mm, 1mm]);\n\
                  let both = boolean_union(base = a, tool = b);";
    let backend = LiveAppBackend::new();
    let (status, payload) = evaluate(&backend, source, false);
    assert_eq!(status, 200, "the union program must evaluate: {payload}");
    let snapshots = payload["snapshots"].as_array().expect("snapshots");
    assert_eq!(snapshots.len(), 3, "two bodies + the union step: {payload}");
    assert_eq!(snapshots[2]["op_kind"].as_str(), Some("BooleanUnion"));
    assert!(
        payload["evaluation"]["result"].get("multi_body").is_none()
            || payload["evaluation"]["result"]["multi_body"].is_null(),
        "an explicit union is a single body and must not be aggregated: {}",
        payload["evaluation"]["result"]
    );
    let volume = last_volume(&payload);
    assert!(
        (volume - 9000.0).abs() < 1e-6,
        "the disjoint union volume must be 1000 + 8000 = 9000, got {volume}"
    );

    let (stp_status, _ct, stp_body) =
        backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"UnionProbe"}"#);
    assert_eq!(stp_status, 200, "the union body must export STEP");
    let stp = String::from_utf8_lossy(&stp_body);
    assert!(stp.contains("ISO-10303-21;"), "STEP must be a Part 21 file");
    if !cfg!(feature = "occt") {
        // The analytic back end is the one this test can pin byte-shape on (the OCCT build's STEP
        // channel is OCCT's own writer, contract D16 #19): the disjoint union is written as TWO
        // CLOSED_SHELL solids by the WP-S11 multi-body writer, not one silently merged shell.
        let closed_shells = stp.matches("CLOSED_SHELL").count();
        assert!(
            closed_shells >= 2,
            "the disjoint union STEP must carry one CLOSED_SHELL per body (>= 2), got {closed_shells}"
        );
    }
    println!("T-WP-SLIE-S11 union export -> {stp_status} ({} bytes)", stp_body.len());
}

/// The aggregate's single-handle export is **disclosed, not silent**: the evaluate response carries
/// `degraded:true` + the reason naming the last body that exports/measurements serve, and the export
/// still serves that last body (a compound handle does not exist; `boolean_union` is the documented
/// route asserted by `explicit_union_consumes_roots_and_is_not_aggregated`).
#[test]
fn aggregate_export_is_disclosed_not_silent() {
    let source = "let keep = box(dx = 10mm, dy = 10mm, dz = 10mm);\n\
                  let drop = box(dx = 20mm, dy = 20mm, dz = 20mm);\n";
    let backend = LiveAppBackend::new();
    let (status, payload) = evaluate(&backend, source, false);
    assert_eq!(status, 200, "{payload}");
    let reason = payload["evaluation"]["result"]["multi_body"]["degraded_reason"]
        .as_str()
        .unwrap_or("");
    assert!(
        reason.contains("exports") && reason.contains("last body"),
        "the aggregate reason must disclose which body single-handle exports serve: {reason}"
    );
    let (stp_status, _ct, stp_body) =
        backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"AggregateProbe"}"#);
    assert_eq!(
        stp_status, 200,
        "the aggregate workspace still exports the last body (documented single-handle limitation)"
    );
    let stp = String::from_utf8_lossy(&stp_body);
    assert!(stp.contains("ISO-10303-21;"));
}

/// S16 / `C-AUDIT-S16-fillet-truncate`: on the **shipped product default build** the audited source
/// does not truncate — all 16 convex edges (12 box + 4 hole rims) are filleted as exact B-Rep
/// (sphere/torus patches), honesty stays `exact`, and the fillet result is verifiably a real fillet.
/// This test pins the product behaviour so the LIE case's expectation is not "fixed" by inventing a
/// degradation: a clean exact fillet must **not** be mislabelled `degraded`.
#[test]
fn s16_clean_fillet_on_product_default_is_exact_and_not_mislabelled() {
    let source = "let b = box(dx = 100mm, dy = 80mm, dz = 50mm)\n\
        |> drill_hole(center = [30mm, 40mm, 0mm], diameter = 12mm, depth = 50mm)\n\
        |> drill_hole(center = [70mm, 40mm, 0mm], diameter = 12mm, depth = 50mm)\n\
        |> fillet(target = edges(convex), radius = 2mm);";
    let backend = LiveAppBackend::new();
    let (status, payload) = evaluate(&backend, source, false);
    assert_eq!(status, 200, "the audited fillet model must evaluate: {payload}");
    let snapshots = payload["snapshots"].as_array().expect("snapshots");
    assert_eq!(snapshots.len(), 4, "box + 2 drills + fillet: {payload}");
    let fillet = last_snapshot(&payload);
    assert_eq!(fillet["op_kind"].as_str(), Some("Fillet"));
    let before = snapshot_of(&payload, 2)["volume_after_mm3"].as_f64().unwrap();
    let after = fillet["volume_after_mm3"].as_f64().unwrap();
    assert!(
        after < before,
        "a convex fillet only removes material: {before} -> {after}"
    );
    // The fillet request must have been measured by the product audit (radius identity verified).
    let checks = payload["evaluation"]["result"]["fillet_checks"]
        .as_array()
        .expect("fillet_checks array");
    assert_eq!(checks.len(), 1, "one fillet request must be audited: {checks:?}");
    assert_eq!(checks[0]["status"].as_str(), Some("verified"));
    // On the pure-Rust analytic build the same source skips the four hole-rim fillets (12-edge
    // per-call bevel limit) and therefore MUST disclose the degradation; the OCCT product build
    // fillets all 16 and stays exact. Either way the honesty field must be present.
    let honesty = &fillet["representation_honesty"];
    assert!(
        honesty.is_object(),
        "the fillet snapshot must carry D17 honesty: {fillet}"
    );
    if cfg!(feature = "occt") {
        assert_eq!(
            honesty["degraded"].as_bool(),
            Some(false),
            "the OCCT build completes all 16 convex edges; a clean exact result must not be \
             mislabelled degraded: {honesty}"
        );
    } else {
        assert_eq!(
            honesty["degraded"].as_bool(),
            Some(true),
            "the analytic build skips the 4 hole-rim edges and must disclose it: {honesty}"
        );
    }
}
