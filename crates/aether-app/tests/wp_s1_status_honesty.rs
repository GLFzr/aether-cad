//! WP-S1 (S01–S04): status codes and state honesty on the live HTTP surface.
//!
//! These three tests are the negative controls for the three lies found by the 16-category deep
//! test (see `docs/evidence/waves/WP-S1/proven_red.json`):
//!
//! 1. `POST /api/export/igs` answered `200` with a **0-byte** body for an ordinary analytic part
//!    (the IGES channel is unavailable there, and the `unavailable` reason was dropped). After
//!    WP-S12 (register M26) the **analytic** build's IGES writer really emits Type 190/192 entity
//!    records for a plane/cylinder part, so that build asserts a non-empty delivery; the
//!    OCCT-feature build still has no analytic B-Rep channel (contract D10) and asserts an explicit
//!    refusal. In both builds the "empty channel must be a loud refusal" control now uses the
//!    sheet-metal flat pattern (`/api/export/dxf`), which is still genuinely unavailable for a
//!    plain box.
//! 2. `POST /api/evaluate` answered `200` even when the JSON-RPC evaluation came back as an
//!    `error` (25/25 semantic and syntax errors were reported as HTTP success);
//! 3. after a failed evaluation the **previous** solid stayed exportable — `/api/export/stp`
//!    re-served the old 15 kB STEP and `/api/snapshot/0/binary` kept streaming the old mesh, so
//!    the caller was handed stale geometry as if it were the current program.
//!
//! They go through the exact product entry point the workbench webview calls
//! (`LiveAppBackend::dispatch_http`), so no private helper can be fixed in isolation.

use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};

/// A plain analytic box: plane-only faces, so the sheet-metal flat pattern is genuinely empty while
/// the STEP/IGES channels are real deliverables.
const BOX_SOURCE: &str = "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);";

/// Two-step pipeline (two constructive snapshots) used to prove stale state is dropped.
const TWO_STEP_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)\n    \
     |> drill_hole(center = [10.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm);";

/// Unclosed parenthesis: the parser rejects it, so `/api/evaluate` must not report success.
const INVALID_SOURCE: &str = "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm;";

fn evaluate_body(source: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({ "source_code": source })).unwrap()
}

/// Keep failure messages readable when a (lying) 200 response carries a 100 kB snapshot payload.
fn head_of(body: &[u8], max: usize) -> String {
    let end = body.len().min(max);
    format!("{}…", String::from_utf8_lossy(&body[..end]))
}

/// Assert one refusal: a 4xx/5xx status, a JSON content type, and a non-empty `error` string.
///
/// Returns the parsed payload so the caller can assert the reason names the real cause.
fn assert_refusal(label: &str, response: (u16, &'static str, Vec<u8>)) -> Value {
    let (status, content_type, body) = response;
    assert!(
        (400..=599).contains(&status),
        "{label} must be a 4xx/5xx refusal, got {status} with {} bytes: {}",
        body.len(),
        head_of(&body, 240)
    );
    assert_eq!(content_type, "application/json", "{label} refusal must be JSON");
    assert!(
        !body.is_empty(),
        "{label} refusal must carry a reason, not an empty body"
    );
    let payload: Value = serde_json::from_slice(&body).unwrap_or_else(|error| {
        panic!(
            "{label} refusal must be a JSON object, got {:?} ({error})",
            String::from_utf8_lossy(&body)
        )
    });
    let reason = payload["error"].as_str().unwrap_or("");
    assert!(!reason.is_empty(), "{label} refusal must name a reason, got {payload}");
    payload
}

// Historical test name kept for the WP-S1 test-name ledger (`export_igs_empty_payload_is_error` was
// its acceptance id): after WP-S12/register M26 the IGES channel really emits entity records for a
// plane/cylinder part, so the empty-payload control now lives on the still-empty sheet-metal DXF
// channel. The protection is unchanged — this test still fails if a channel answers 200 with 0 bytes.
#[test]
fn export_igs_empty_payload_is_error() {
    let backend = LiveAppBackend::new();

    // (i) Nothing evaluated yet: the export must refuse, not answer 200 + 0 bytes.
    let refusal = assert_refusal(
        "POST /api/export/igs with no evaluated solid",
        backend.dispatch_http("POST", "/api/export/igs", br#"{"part_name":"ProbeBox"}"#),
    );
    println!("T-WP-S1-A1 POST /api/export/igs (no solid) -> {}", refusal["error"]);

    // (ii) A normal analytic part evaluates fine, but its IGES payload is empty.
    let (eval_status, _, eval_body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(BOX_SOURCE));
    assert_eq!(
        eval_status,
        200,
        "seed evaluation failed: {}",
        String::from_utf8_lossy(&eval_body)
    );

    // (ii) A box is plane/cylinder geometry, so after WP-S12 (M26) the analytic build delivers real
    // IGES entity records: 200 + Directory-Entry lines, not 200 + 0 bytes and not "unavailable".
    // The OCCT-feature build still has no analytic B-Rep channel (contract D10; the channel belongs
    // to WP-K5), so the same request must stay an explicit refusal there — never a silent 0 bytes.
    #[cfg(not(feature = "occt"))]
    {
        let (igs_status, igs_ct, igs_body) =
            backend.dispatch_http("POST", "/api/export/igs", br#"{"part_name":"ProbeBox"}"#);
        assert_eq!(
            igs_status,
            200,
            "IGES export of an evaluated box must be a real 200 delivery after M26, got {}: {}",
            igs_status,
            String::from_utf8_lossy(&igs_body)
        );
        assert_eq!(igs_ct, "text/plain");
        let igs_text = String::from_utf8_lossy(&igs_body);
        let de_records = igs_text
            .lines()
            .filter(|line| line.len() == 80 && &line[72..73] == "D")
            .count();
        assert!(
            de_records >= 2,
            "M26: the IGES delivery must carry directory-entry records, got {de_records} in {} bytes",
            igs_body.len()
        );
        println!(
            "T-WP-S1-A2 POST /api/export/igs (box) -> 200 ({} bytes, {de_records} DE lines)",
            igs_body.len()
        );
    }
    #[cfg(feature = "occt")]
    {
        let refusal = assert_refusal(
            "POST /api/export/igs with the OCCT-mode kernel",
            backend.dispatch_http("POST", "/api/export/igs", br#"{"part_name":"ProbeBox"}"#),
        );
        let reason = refusal["error"].as_str().unwrap();
        assert!(
            reason.contains("analytic"),
            "the OCCT-mode IGES refusal must name the missing analytic B-Rep channel, got: {reason}"
        );
        println!("T-WP-S1-A2 POST /api/export/igs (occt build) -> 501 ({reason})");
    }

    // (ii-b) The S1 control that applies in every build: a channel that genuinely has no payload
    // must be a loud 4xx/5xx refusal carrying the kernel's reason, never a 200 with zero bytes.
    let refusal = assert_refusal(
        "POST /api/export/dxf with an empty sheet-metal payload",
        backend.dispatch_http("POST", "/api/export/dxf", br#"{"part_name":"ProbeBox"}"#),
    );
    let reason = refusal["error"].as_str().unwrap();
    let lowered = reason.to_ascii_lowercase();
    assert!(
        lowered.contains("sheet") || lowered.contains("flat pattern") || lowered.contains("bend"),
        "the empty-payload refusal must name the missing channel, got: {reason}"
    );
    println!("T-WP-S1-A2b POST /api/export/dxf (box) -> {}", refusal["error"]);

    // (iii) Success path must not regress: STEP export of the same part stays 200 + real bytes.
    let (stp_status, stp_ct, stp_body) =
        backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"ProbeBox"}"#);
    assert_eq!(stp_status, 200, "STEP export of an evaluated box must stay 200");
    assert_eq!(stp_ct, "text/plain");
    assert!(!stp_body.is_empty(), "STEP export must carry bytes");
    assert!(
        String::from_utf8_lossy(&stp_body).contains("ISO-10303-21;"),
        "STEP export must be a Part 21 file"
    );
    println!(
        "T-WP-S1-A3 POST /api/export/stp (box) -> 200 ({} bytes)",
        stp_body.len()
    );
}

#[test]
fn evaluate_failure_is_not_200() {
    let backend = LiveAppBackend::new();

    // A source that does not parse: the JSON-RPC answer is an error, so the HTTP answer must be
    // a refusal too — the workbench must not be told the program evaluated.
    let refusal = assert_refusal(
        "POST /api/evaluate with a source that does not parse",
        backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(INVALID_SOURCE)),
    );
    let reason = refusal["error"].as_str().unwrap();
    assert!(
        reason.to_ascii_lowercase().contains("evaluation"),
        "the refusal must say the evaluation failed, got: {reason}"
    );
    println!("T-WP-S1-B1 POST /api/evaluate (invalid) -> {}", refusal["error"]);

    // Control: a valid source right after the failure is still evaluated normally. The refusal
    // must not have poisoned the workspace.
    let (ok_status, _, ok_body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(TWO_STEP_SOURCE));
    assert_eq!(
        ok_status,
        200,
        "a valid evaluation after a failed one must still succeed: {}",
        String::from_utf8_lossy(&ok_body)
    );
    let parsed: Value = serde_json::from_slice(&ok_body).expect("evaluate must return JSON");
    assert_eq!(
        parsed["snapshots"].as_array().map(Vec::len),
        Some(2),
        "the two-step source must yield two constructive snapshots"
    );
    println!("T-WP-S1-B2 POST /api/evaluate (valid, after failure) -> 200 (2 snapshots)");
}

#[test]
fn stale_snapshot_not_exportable() {
    let backend = LiveAppBackend::new();

    // 1) Honest success first: evaluate, export STEP, stream the binary snapshot.
    let (eval_status, _, eval_body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(TWO_STEP_SOURCE));
    assert_eq!(
        eval_status,
        200,
        "seed evaluation failed: {}",
        String::from_utf8_lossy(&eval_body)
    );

    let (stp_status, stp_ct, stp_body) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Stale"}"#);
    assert_eq!(stp_status, 200, "STEP export before the failure must be 200");
    assert_eq!(stp_ct, "text/plain");
    let stale_step_bytes = stp_body.len();
    assert!(stale_step_bytes > 0, "STEP export before the failure must carry bytes");

    let (snap_status, snap_ct, snap_body) = backend.dispatch_http("GET", "/api/snapshot/0/binary", b"");
    assert_eq!(snap_status, 200, "binary snapshot before the failure must be 200");
    assert_eq!(snap_ct, "application/octet-stream");
    assert!(
        snap_body.len() >= 64,
        "binary snapshot before the failure must carry the AETH header"
    );
    println!(
        "T-WP-S1-C1 seed state: STEP {stale_step_bytes} bytes, snapshot0 {} bytes",
        snap_body.len()
    );

    // 2) The caller submits a program that cannot be evaluated. Record the answer now; the core
    //    of this test is what the workspace still hands out *after* that failure.
    let (failed_status, failed_ct, failed_body) =
        backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(INVALID_SOURCE));
    println!(
        "T-WP-S1-C2 POST /api/evaluate (invalid) -> {failed_status} ({failed_ct}, {} bytes): {}",
        failed_body.len(),
        head_of(&failed_body, 160)
    );

    // 3) The previous solid must be gone. Exporting it must refuse and must not hand back the
    //    old STEP bytes; the binary snapshot channel must not keep streaming the old mesh.
    let (stp_status_after, stp_ct_after, stp_body_after) =
        backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Stale"}"#);
    let stp_text_after = String::from_utf8_lossy(&stp_body_after);
    assert!(
        (400..=599).contains(&stp_status_after),
        "STEP export after a failed evaluation must be a refusal, got {stp_status_after} with \
         {} bytes (the stale solid is still exportable)",
        stp_body_after.len()
    );
    assert_eq!(
        stp_ct_after, "application/json",
        "the post-failure export must explain itself"
    );
    assert!(
        !stp_text_after.contains("ISO-10303-21;"),
        "the old STEP payload must not be served after the evaluation failed"
    );
    let export_error: Value = serde_json::from_slice(&stp_body_after).expect("the post-failure export must be JSON");
    assert!(
        !export_error["error"].as_str().unwrap_or("").is_empty(),
        "the post-failure export must name why nothing is exportable: {export_error}"
    );
    println!(
        "T-WP-S1-C3 POST /api/export/stp (after failure) -> {stp_status_after}: {}",
        export_error["error"]
    );

    let (snap_status_after, _, snap_body_after) = backend.dispatch_http("GET", "/api/snapshot/0/binary", b"");
    assert_ne!(
        snap_status_after,
        200,
        "the stale binary snapshot must not be served after the evaluation failed ({} bytes)",
        snap_body_after.len()
    );
    assert!(
        snap_body_after.len() < snap_body.len(),
        "the post-failure snapshot answer must not be the stale packet"
    );
    println!("T-WP-S1-C4 GET /api/snapshot/0/binary (after failure) -> {snap_status_after}");

    // 5) The failed evaluation itself must not have been reported as a success either (the
    //    detailed status-code contract is pinned by `evaluate_failure_is_not_200`; this keeps
    //    the whole stale-state scenario honest end to end).
    assert!(
        (400..=599).contains(&failed_status),
        "POST /api/evaluate with a source that does not parse must be a 4xx/5xx refusal, got \
         {failed_status} with {} bytes: {}",
        failed_body.len(),
        head_of(&failed_body, 240)
    );

    // 6) Recovery: a fresh successful evaluation re-arms the workspace (the refusal above is
    //    about the failed program, not a permanent poisoning of the backend).
    let (recover_status, _, recover_body) =
        backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(TWO_STEP_SOURCE));
    assert_eq!(
        recover_status,
        200,
        "a valid evaluation after the failed one must succeed: {}",
        String::from_utf8_lossy(&recover_body)
    );
    let (recovered_stp_status, _, recovered_stp) =
        backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Recovered"}"#);
    assert_eq!(recovered_stp_status, 200, "STEP export after recovery must be 200");
    assert!(!recovered_stp.is_empty(), "STEP export after recovery must carry bytes");
    println!(
        "T-WP-S1-C5 recovery: POST /api/evaluate -> 200, POST /api/export/stp -> 200 ({} bytes)",
        recovered_stp.len()
    );
}
