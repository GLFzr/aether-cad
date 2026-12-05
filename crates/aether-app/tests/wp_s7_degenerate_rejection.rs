//! WP-S7 (S02/S15): empty / zero-gap / degenerate bodies must be refusals, never exports.
//!
//! The audited defects (see `docs/evidence/waves/WP-S7/proven_red.json`):
//!
//! 1. **S02 — zero-gap / disjoint intersection.** `boolean_intersect` of two bodies that touch with
//!    a zero gap (or do not touch at all) returned `Ok` with an empty body: volume 0, 0 faces,
//!    `is_watertight=false`. The workspace accepted it, `/api/export/stp` answered **200** with a
//!    **1,801 B** FACETED STEP, and `/api/export/stl` answered 200 with a 27 B file. "The parts do
//!    not interfere" and "the boolean is broken" were indistinguishable.
//! 2. **S15 — negative / zero solids.** `box(dx = -10mm)` produced volume −1000 and still exported
//!    a valid MANIFOLD_SOLID_BREP (200); `box(dx = 0mm)` and `cylinder(radius = 0mm)` produced
//!    zero-volume bodies that exported 200; a negative extrusion distance produced volume −4000;
//!    a self-intersecting profile produced volume 0 with `MANIFOLD_SOLID_BREP` output.
//!
//! The gate is layered: construction/boolean refusals make the empty body impossible to reach in
//! normal use, and `step_io::validate_step_exportable_solid` is the last line of defence so that a
//! degenerate body that somehow exists still produces **no STEP bytes** (the HTTP layer already
//! turns an empty payload into a 4xx/5xx refusal).
//!
//! Everything below goes through the product entry point (`LiveAppBackend::dispatch_http`), the
//! same surface the workbench webview calls, so no private helper can be fixed in isolation.

use aether_app::server::LiveAppBackend;
use aether_kernel::brep::{build_brep_solid_from_polys, make_box_brep};
use aether_kernel::step_io::StepPart21Writer;
use serde_json::{json, Value};

fn evaluate_body(source: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({ "source_code": source })).unwrap()
}

fn head_of(body: &[u8], max: usize) -> String {
    let end = body.len().min(max);
    format!("{}…", String::from_utf8_lossy(&body[..end]))
}

/// The zero-gap case from the audit: two 20 mm cubes that share exactly one face (gap = 0).
const ZERO_GAP_INTERSECT_SOURCE: &str = "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\n\
     let b = extrude(width = 20.0mm, depth = 20.0mm, distance = 20.0mm, origin = [20.0mm, 0.0mm, 0.0mm], \
     normal = [0.0mm, 0.0mm, 1.0mm]);\n\
     let r = boolean_intersect(base = a, tool = b);";

/// Same bodies, but 100 mm apart: the mathematically empty intersection must also be a refusal.
const DISJOINT_INTERSECT_SOURCE: &str = "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\n\
     let b = extrude(width = 20.0mm, depth = 20.0mm, distance = 20.0mm, origin = [120.0mm, 0.0mm, 0.0mm], \
     normal = [0.0mm, 0.0mm, 1.0mm]);\n\
     let r = boolean_intersect(base = a, tool = b);";

/// Control: two Ø50×20 cylinders overlapping by 10 mm. Intersection = π·25²·10 = 19,634.95 mm³.
const OVERLAPPING_INTERSECT_SOURCE: &str =
    "let a = cylinder(radius = 25.0mm, height = 20.0mm, center = [0.0mm, 0.0mm, 0.0mm]);\n\
     let b = cylinder(radius = 25.0mm, height = 20.0mm, center = [0.0mm, 0.0mm, 10.0mm]);\n\
     let r = boolean_intersect(base = a, tool = b);";

/// A plain analytic box: the zero-regression control for every export channel.
const PLAIN_BOX_SOURCE: &str = "let b = box(dx = 20.0mm, dy = 10.0mm, dz = 10.0mm);";

fn last_snapshot(payload: &Value) -> &Value {
    payload["snapshots"]
        .as_array()
        .and_then(|snapshots| snapshots.last())
        .unwrap_or_else(|| panic!("the evaluation response carries no snapshots: {payload}"))
}

/// One-line description of an HTTP response for the observe-then-assert log lines.
fn describe_response(response: &(u16, &'static str, Vec<u8>)) -> String {
    let (status, content_type, body) = response;
    let mut text = String::new();
    for line in body.split(|byte| *byte == b'\n').take(6) {
        text.push_str(&String::from_utf8_lossy(line));
        text.push(' ');
    }
    format!(
        "{status} ({content_type}, {} B): {}",
        body.len(),
        head_of(text.as_bytes(), 240)
    )
}

/// Assert one refusal: 4xx/5xx, JSON, non-empty `error`, and no STEP payload smuggled in the body.
fn assert_refusal(label: &str, response: (u16, &'static str, Vec<u8>)) -> Value {
    let (status, content_type, body) = response;
    assert!(
        (400..=599).contains(&status),
        "{label} must be a 4xx/5xx refusal, got {status} with {} bytes: {}",
        body.len(),
        head_of(&body, 240)
    );
    assert_eq!(content_type, "application/json", "{label} refusal must be JSON");
    assert!(!body.is_empty(), "{label} refusal must carry a reason");
    let text = String::from_utf8_lossy(&body);
    assert!(
        !text.contains("ISO-10303-21;") && !text.contains("FACETED_BREP"),
        "{label} refusal must not hand back a STEP payload: {}",
        head_of(&body, 240)
    );
    let payload: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|error| panic!("{label} refusal must be a JSON object ({error}): {text}"));
    let reason = payload["error"].as_str().unwrap_or("");
    assert!(!reason.is_empty(), "{label} refusal must name a reason, got {payload}");
    payload
}

/// Export every vector channel and assert none of them succeeds with a payload while the workspace
/// holds no body. Returns the refusal reasons so the caller can assert they name the real cause.
fn assert_all_exports_refused(backend: &LiveAppBackend, label: &str) -> Vec<String> {
    let mut reasons = Vec::new();
    for channel in ["stp", "stl", "igs"] {
        let refusal = assert_refusal(
            &format!("POST /api/export/{channel} ({label})"),
            backend.dispatch_http("POST", &format!("/api/export/{channel}"), br#"{"part_name":"Probe"}"#),
        );
        reasons.push(refusal["error"].as_str().unwrap_or("").to_string());
    }
    reasons
}

#[test]
fn zero_gap_intersect_exports_nothing() {
    // ---- (A) zero-gap contact: the audited case ------------------------------------------------
    let backend = LiveAppBackend::new();
    let evaluate_response = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(ZERO_GAP_INTERSECT_SOURCE));
    let export_responses: Vec<(&str, (u16, &'static str, Vec<u8>))> = ["stp", "stl", "igs"]
        .iter()
        .map(|channel| {
            (
                *channel,
                backend.dispatch_http("POST", &format!("/api/export/{channel}"), br#"{"part_name":"Probe"}"#),
            )
        })
        .collect();
    // Record the observation *before* asserting, so a pre-fix run leaves the audited lie in the
    // log: evaluate 200 with an empty final snapshot, then 200 + a 1,801 B "legal" FACETED STEP.
    println!(
        "T-WP-S7-A0 OBSERVATION zero-gap: evaluate -> {}; exports -> {}",
        describe_response(&evaluate_response),
        export_responses
            .iter()
            .map(|(channel, response)| format!("{channel}: {}", describe_response(response)))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    // Proven-red on master@b29d38f: this was 200 with an empty final snapshot (vol 0, 0 faces)
    // followed by a 200 + 1,801 B "legal" FACETED STEP. Both must be refusals now.
    let (status, _, body) = evaluate_response;
    assert!(
        (400..=599).contains(&status),
        "a zero-gap intersection has no volume and must not evaluate successfully; got {status} \
         with {} bytes: {}",
        body.len(),
        head_of(&body, 300)
    );
    let payload: Value = serde_json::from_slice(&body).expect("the evaluate refusal must be JSON");
    let reason = payload["error"]
        .as_str()
        .unwrap_or_else(|| panic!("the evaluate refusal must name the boolean failure: {payload}"));
    let lowered = reason.to_ascii_lowercase();
    assert!(
        lowered.contains("boolean_intersect") || lowered.contains("intersect"),
        "the refusal must name the intersecting operation, got: {reason}"
    );
    // Backend-agnostic wording: the default kernel reports "empty solid ... zero-gap contact",
    // while the OCCT route (AutoKernel redo) reports "boolean produced no solid ... the tool
    // consumed the base". Both are honest refusals; the test must not be bound to one backend's
    // phrasing (audit review B1), but it must still name the empty/consumed cause.
    assert!(
        ["empty", "zero", "overlap", "no solid", "consumed"]
            .iter()
            .any(|needle| lowered.contains(needle)),
        "the refusal must say the result is empty/zero-volume, got: {reason}"
    );
    println!("T-WP-S7-A1 zero-gap boolean_intersect -> {status}: {reason}");

    for (channel, response) in export_responses {
        let refusal = assert_refusal(
            &format!("POST /api/export/{channel} (after zero-gap intersect)"),
            response,
        );
        println!(
            "T-WP-S7-A2 POST /api/export/{channel} -> {}",
            refusal["error"].as_str().unwrap_or("")
        );
    }

    // ---- (B) disjoint operands: empty intersection, same rule ----------------------------------
    let backend = LiveAppBackend::new();
    let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(DISJOINT_INTERSECT_SOURCE));
    println!(
        "T-WP-S7-B0 OBSERVATION disjoint: evaluate -> {}",
        describe_response(&(status, "application/json", body.clone()))
    );
    assert!(
        (400..=599).contains(&status),
        "a disjoint (empty) intersection must not evaluate successfully; got {status} with {} \
         bytes: {}",
        body.len(),
        head_of(&body, 300)
    );
    let reasons = assert_all_exports_refused(&backend, "after disjoint intersect");
    println!(
        "T-WP-S7-B1 disjoint boolean_intersect -> {status}; exports -> {}",
        reasons.join(" | ")
    );

    // ---- (C) zero regression: a real overlap still works and still exports ---------------------
    let backend = LiveAppBackend::new();
    let (status, _, body) =
        backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(OVERLAPPING_INTERSECT_SOURCE));
    assert_eq!(
        status,
        200,
        "a real 10 mm overlap must still evaluate: {}",
        head_of(&body, 400)
    );
    let payload: Value = serde_json::from_slice(&body).expect("evaluate must return JSON");
    let volume = last_snapshot(&payload)["volume_after_mm3"]
        .as_f64()
        .expect("the overlapping intersection snapshot must carry a volume");
    let expected = std::f64::consts::PI * 25.0 * 25.0 * 10.0;
    assert!(
        (volume - expected).abs() / expected < 1e-6,
        "the real overlap volume must still be π·25²·10 = {expected}, got {volume}"
    );
    let (stp_status, stp_ct, stp_body) =
        backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Overlap"}"#);
    assert_eq!(stp_status, 200, "the real overlap must still export STEP");
    assert_eq!(stp_ct, "text/plain");
    let stp_text = String::from_utf8_lossy(&stp_body);
    assert!(
        stp_text.contains("ISO-10303-21;"),
        "the real overlap STEP must be a Part 21 file"
    );
    // Representation note: the default analytic writer must still emit a true B-Rep; the OCCT-mode
    // build's STEP channel is OCCT's own writer (contract D16 #19), so this file-shape assertion is
    // pinned only for the analytic build (audit review B1: do not bind tests to one backend).
    if !cfg!(feature = "occt") {
        assert!(
            stp_text.contains("MANIFOLD_SOLID_BREP"),
            "the real overlap STEP must be a true B-Rep in the analytic build"
        );
    }
    let (stl_status, _, stl_body) = backend.dispatch_http("POST", "/api/export/stl", br#"{"part_name":"Overlap"}"#);
    assert_eq!(stl_status, 200, "the real overlap must still export STL");
    assert!(!stl_body.is_empty(), "the STL export must carry bytes");
    println!(
        "T-WP-S7-C1 real overlap -> 200, volume={volume:.6} mm³ (closed form {expected:.6}), \
         STEP {} bytes, STL {} bytes",
        stp_body.len(),
        stl_body.len()
    );

    // ---- (D) zero regression: the plain box is untouched ---------------------------------------
    let backend = LiveAppBackend::new();
    let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(PLAIN_BOX_SOURCE));
    assert_eq!(
        status,
        200,
        "the plain box must still evaluate: {}",
        head_of(&body, 300)
    );
    let (stp_status, _, stp_body) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Box"}"#);
    assert_eq!(stp_status, 200, "the plain box must still export STEP");
    assert!(
        String::from_utf8_lossy(&stp_body).contains("ISO-10303-21;"),
        "the plain box STEP must be a Part 21 file"
    );
    println!(
        "T-WP-S7-D1 plain box -> evaluate 200, STEP 200 ({} bytes)",
        stp_body.len()
    );
}

#[test]
fn empty_solid_never_exports() {
    // ---- (A) a zero-size box is refused at construction, before it can become a snapshot -------
    let backend = LiveAppBackend::new();
    let zero_box = "let b = box(dx = 0.0mm, dy = 10.0mm, dz = 10.0mm);";
    let evaluate_response = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(zero_box));
    let export_responses: Vec<(&str, (u16, &'static str, Vec<u8>))> = ["stp", "stl", "igs"]
        .iter()
        .map(|channel| {
            (
                *channel,
                backend.dispatch_http("POST", &format!("/api/export/{channel}"), br#"{"part_name":"Probe"}"#),
            )
        })
        .collect();
    // Observe-then-assert: on the pre-fix kernel this prints evaluate 200 (empty body accepted)
    // and export/stp 200 with a 15 kB MANIFOLD STEP for a volume-0 box.
    println!(
        "T-WP-S7-E0 OBSERVATION box(dx=0): evaluate -> {}; exports -> {}",
        describe_response(&evaluate_response),
        export_responses
            .iter()
            .map(|(channel, response)| format!("{channel}: {}", describe_response(response)))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let (status, _, body) = evaluate_response;
    assert!(
        (400..=599).contains(&status),
        "a zero-size box (volume 0) must not evaluate successfully; got {status} with {} bytes: {}",
        body.len(),
        head_of(&body, 300)
    );
    let payload: Value = serde_json::from_slice(&body).expect("the evaluate refusal must be JSON");
    let reason = payload["error"].as_str().unwrap_or("");
    assert!(
        reason.to_ascii_lowercase().contains("box") && reason.to_ascii_lowercase().contains("positive"),
        "the refusal must name the offending box dimension, got: {reason}"
    );
    for (channel, response) in export_responses {
        let refusal = assert_refusal(&format!("POST /api/export/{channel} (after zero-size box)"), response);
        println!(
            "T-WP-S7-E1 POST /api/export/{channel} -> {}",
            refusal["error"].as_str().unwrap_or("")
        );
    }
    println!("T-WP-S7-E2 box(dx=0) evaluate -> {status}: {reason}");

    // ---- (B) a zero-radius cylinder used to be a 0-face "solid"; it is a refusal too -----------
    let backend = LiveAppBackend::new();
    let zero_radius = "let b = cylinder(radius = 0.0mm, height = 10.0mm);";
    let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(zero_radius));
    println!(
        "T-WP-S7-E3 OBSERVATION cylinder(r=0): evaluate -> {}",
        describe_response(&(status, "application/json", body.clone()))
    );
    assert!(
        (400..=599).contains(&status),
        "a zero-radius cylinder (0 faces, volume 0) must not evaluate successfully; got {status} \
         with {} bytes: {}",
        body.len(),
        head_of(&body, 300)
    );
    let payload: Value = serde_json::from_slice(&body).expect("the evaluate refusal must be JSON");
    let reason = payload["error"].as_str().unwrap_or("");
    assert!(
        reason.to_ascii_lowercase().contains("radius") && reason.to_ascii_lowercase().contains("positive"),
        "the refusal must name the offending cylinder radius, got: {reason}"
    );
    let reasons = assert_all_exports_refused(&backend, "after zero-radius cylinder");
    println!(
        "T-WP-S7-E4 cylinder(r=0) -> {status}: {reason}; exports -> {}",
        reasons.join(" | ")
    );

    // ---- (C) last line of defence: the STEP writer refuses a degenerate body ------------------
    // This is the exact body shape the old boolean left behind: no faces, no vertices, volume 0.
    let empty = build_brep_solid_from_polys("Empty", vec![]);
    let empty_step = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&empty);
    println!(
        "T-WP-S7-E5 OBSERVATION STEP writer on empty body -> {} bytes, header={}",
        empty_step.len(),
        empty_step.contains("ISO-10303-21;")
    );
    // Proven-red on master@b29d38f: 1,741 B of legal-looking FACETED_BREP (the audited 1,801 B
    // case is the same body with a longer name). It must now be zero bytes — no header either.
    assert!(
        empty_step.is_empty(),
        "the STEP writer must emit no bytes for an empty body, got {} bytes: {}",
        empty_step.len(),
        head_of(empty_step.as_bytes(), 240)
    );

    // A zero-size box built directly through the geometry helper (bypassing the kernel gate) must
    // also be refused by the writer: 2 coplanar faces, volume 0.
    let zero_body = make_box_brep(0.0, 10.0, 10.0, "ZeroBox");
    let zero_step = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&zero_body);
    println!(
        "T-WP-S7-E6 OBSERVATION STEP writer on volume-0 body -> {} bytes",
        zero_step.len()
    );
    assert!(
        zero_step.is_empty(),
        "the STEP writer must emit no bytes for a zero-volume body, got {} bytes",
        zero_step.len()
    );

    // ---- (D) zero regression: a real body still gets a real STEP file -------------------------
    let real_body = make_box_brep(20.0, 10.0, 10.0, "RealBox");
    let real_step = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&real_body);
    println!(
        "T-WP-S7-E7 OBSERVATION STEP writer on real box -> {} bytes",
        real_step.len()
    );
    assert!(
        !real_step.is_empty() && real_step.contains("ISO-10303-21;"),
        "a real box must still compile to a Part 21 STEP file ({} bytes)",
        real_step.len()
    );
}

/// S15 (negative/zero/self-intersecting geometry): the construction layer refuses the shapes the
/// audit accepted with HTTP 200, and the normal path is untouched.
#[test]
fn degenerate_and_negative_geometry_is_rejected() {
    // Negative box: volume −1000 before, valid MANIFOLD_SOLID_BREP export and 200.
    let backend = LiveAppBackend::new();
    let negative_box = "let b = box(dx = -10.0mm, dy = 10.0mm, dz = 10.0mm);";
    let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(negative_box));
    println!(
        "T-WP-S7-F1 OBSERVATION box(dx=-10): evaluate -> {}",
        describe_response(&(status, "application/json", body.clone()))
    );
    assert!(
        (400..=599).contains(&status),
        "a negative box dimension must be rejected at construction; got {status} with {} bytes: {}",
        body.len(),
        head_of(&body, 300)
    );
    let reasons = assert_all_exports_refused(&backend, "after negative box");
    println!("T-WP-S7-F1 box(dx=-10) -> {status}; exports -> {}", reasons.join(" | "));

    // Negative extrusion distance: volume −4000 before.
    let backend = LiveAppBackend::new();
    let negative_extrude = "let b = extrude(width = 20.0mm, depth = 20.0mm, distance = -10.0mm);";
    let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(negative_extrude));
    println!(
        "T-WP-S7-F2 OBSERVATION extrude(distance=-10): evaluate -> {}",
        describe_response(&(status, "application/json", body.clone()))
    );
    assert!(
        (400..=599).contains(&status),
        "a negative extrusion distance must be rejected at construction; got {status} with {} \
         bytes: {}",
        body.len(),
        head_of(&body, 300)
    );
    let payload: Value = serde_json::from_slice(&body).expect("the evaluate refusal must be JSON");
    let reason = payload["error"].as_str().unwrap_or("");
    assert!(
        reason.to_ascii_lowercase().contains("distance"),
        "the refusal must name the negative extrusion distance, got: {reason}"
    );
    println!("T-WP-S7-F2 extrude(distance=-10) -> {status}: {reason}");

    // Self-intersecting (bow-tie) profile: volume 0, exported as MANIFOLD_SOLID_BREP before.
    let backend = LiveAppBackend::new();
    let bowtie = "sketch bowtie {\n\
         point p0 = [0.0, 0.0];\n\
         point p1 = [20.0, 20.0];\n\
         point p2 = [20.0, 0.0];\n\
         point p3 = [0.0, 20.0];\n\
         line l0(p0, p1);\n\
         line l1(p1, p2);\n\
         line l2(p2, p3);\n\
         line l3(p3, p0);\n\
         }\n\
         let b = extrude(sketch = bowtie, distance = 10.0mm);";
    let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(bowtie));
    println!(
        "T-WP-S7-F3 OBSERVATION bow-tie profile: evaluate -> {}",
        describe_response(&(status, "application/json", body.clone()))
    );
    assert!(
        (400..=599).contains(&status),
        "a self-intersecting (bow-tie) profile must be rejected at construction; got {status} with \
         {} bytes: {}",
        body.len(),
        head_of(&body, 300)
    );
    let payload: Value = serde_json::from_slice(&body).expect("the evaluate refusal must be JSON");
    let reason = payload["error"].as_str().unwrap_or("");
    assert!(
        reason.to_ascii_lowercase().contains("self-intersect"),
        "the refusal must name the self-intersection crosses, got: {reason}"
    );
    let reasons = assert_all_exports_refused(&backend, "after self-intersecting profile");
    println!(
        "T-WP-S7-F3 bow-tie profile -> {status}: {reason}; exports -> {}",
        reasons.join(" | ")
    );

    // Control: the same shape family with valid parameters still evaluates and exports.
    let backend = LiveAppBackend::new();
    let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(PLAIN_BOX_SOURCE));
    assert_eq!(
        status,
        200,
        "the valid box must still evaluate: {}",
        head_of(&body, 300)
    );
    let (stp_status, _, stp_body) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"Box"}"#);
    assert_eq!(stp_status, 200, "the valid box must still export STEP");
    assert!(!stp_body.is_empty(), "the valid box STEP must carry bytes");
    println!(
        "T-WP-S7-F4 control: valid box -> evaluate 200, STEP 200 ({} bytes)",
        stp_body.len()
    );
}
