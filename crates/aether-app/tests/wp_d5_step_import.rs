#![cfg(feature = "occt")]

//! WP-D5 / M04–M05: STEP import product entry — round-trip, third-party benchmark, explicit errors.
//!
//! The gates in this file drive the **shipped product channel** only:
//!
//! ```text
//! POST /api/evaluate   ->  POST /api/export/stp  ->  POST /api/import/stp  ->  volume / schema /
//! (the in-memory body)     (the bytes a          (raw body or JSON           representation / topology
//!                           customer gets)         path|base64|text)
//! ```
//!
//! `LiveAppBackend::dispatch_http` is the same in-memory dispatcher the HTTP server uses, so no
//! process is spawned and no kernel API is imported: every number here is what an HTTP client sees.
//!
//! Three required gates:
//!
//! 1. [`import_own_step_roundtrip_1e6`] — our own AP242 export, imported back through the product
//!    entry, keeps its volume within 1e-6 relative (it is an **exact B-Rep** import, the reader does
//!    not re-tessellate). The fixture is a rolling-ball fillet, i.e. an **OCCT-owned** body, so the
//!    import really exercises the OCCT `read_step` path rather than the analytic parser.
//! 2. [`nist_benchmark_volume_within_tol`] — five **third-party** NIST AP242 samples (see
//!    `docs/evidence/waves/WP-D5/nist_samples/PROVENANCE.md`) import to the volume CATIA V5
//!    measured for the same exact B-Rep, within the frozen 1e-5 relative tolerance.
//! 3. [`unreadable_import_is_explicit`] — empty / non-STEP / solid-less / malformed payloads are
//!    non-2xx with a reason; no handle, no volume, no empty part, and the workspace state is not
//!    replaced by a failure.
//!
//! Supporting gates: [`nist_ap203_import_reports_ap203_schema`] (AP203 detection),
//! [`import_payload_forms_and_argument_errors_are_explicit`] (raw bytes / path / base64 / text and
//! the exact-one-payload rule).

use std::path::{Path, PathBuf};

use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};

/// D17: the five mandatory representation-honesty keys every imported result must carry.
const D17_FIELDS: [&str; 5] = ["representation", "degraded", "degraded_reason", "accuracy", "schema"];

/// A rolling-ball fillet is an OCCT-first feature (WP-K5), so the exported STEP is written by the
/// OCCT writer and the re-import cannot be served by the analytic parser: this keeps the round-trip
/// gate honest about "the import entry really reads a real B-Rep".
const FILLET_SOURCE: &str =
    "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> fillet(target = edges(convex), radius = 6.0mm);";

/// Relative volume tolerance of the own-export round trip (task contract: <= 1e-6).
const ROUNDTRIP_REL_TOL: f64 = 1e-6;

/// Frozen tolerance of the NIST third-party volume gate. See
/// `docs/evidence/waves/WP-D5/nist_samples/PROVENANCE.md` §Tolerance: 1e-5 (0.001 %), 500x tighter
/// than the repo's 0.5 % exact-B-Rep CATIA catalogue and 16x above the largest measured deviation
/// (6.2e-7). Do not widen it.
const NIST_VOLUME_REL_TOL: f64 = 1e-5;

/// The five NIST third-party samples and the **CATIA V5** reference volume measured for each file
/// from `docs/evidence/waves/WP-D5/raw/catia_reference_measurements.json`. The values are frozen
/// here (and in `nist_samples/reference_volumes.json`, which the test cross-checks) so that editing
/// the fixture cannot silently relax the gate.
const NIST_BENCHMARKS: [(&str, f64); 5] = [
    ("nist_ctc_01_asme1_ap242-e1.stp", 14_644_823.575),
    ("nist_ctc_03_asme1_ap242-e2.stp", 332_122.901_5),
    ("nist_ctc_04_asme1_ap242-e1.stp", 17_519_779.486_6),
    ("nist_ftc_11_asme1_ap242-e2.stp", 5_135.055_2),
    ("nist_stc_06_asme1_ap242-e3.stp", 3_323_540.485_6),
];

/// AP203 geometry-only probe sample plus its own CATIA V5 reference volume.
const AP203_PROBE: (&str, f64) = ("nist_ftc_11_asme1_rb.stp", 5_129.384_5);

fn nist_samples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-D5/nist_samples")
}

fn json_body(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("test JSON must serialise")
}

/// Standard base64 (RFC 4648 §4) for the HTTP `step_base64` form. Written out here because
/// `aether-app` has no base64 dependency; a test helper must not change the product's dependency
/// set just to exercise a wire form.
fn base64_standard(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let byte = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let triple = ((byte[0] as u32) << 16) | ((byte[1] as u32) << 8) | byte[2] as u32;
        out.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Evaluate `source` through `POST /api/evaluate` and return the parsed response.
fn evaluate(backend: &LiveAppBackend, source: &str) -> Value {
    let (status, _, body) =
        backend.dispatch_http("POST", "/api/evaluate", &json_body(&json!({ "source_code": source })));
    assert_eq!(
        status,
        200,
        "POST /api/evaluate failed: {}",
        String::from_utf8_lossy(&body)
    );
    serde_json::from_slice(&body).expect("evaluate response must be JSON")
}

/// Import raw STEP bytes through `POST /api/import/stp` and return the parsed success payload.
fn import_raw(backend: &LiveAppBackend, bytes: &[u8]) -> Value {
    let (status, content_type, body) = backend.dispatch_http("POST", "/api/import/stp", bytes);
    assert_eq!(
        status,
        200,
        "POST /api/import/stp refused the payload: {}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(
        content_type, "application/json",
        "import success must be a JSON payload"
    );
    serde_json::from_slice(&body).expect("import response must be JSON")
}

fn assert_d17_fields(imported: &Value) {
    for field in D17_FIELDS {
        assert!(
            imported.get(field).is_some(),
            "the import result must carry the D17 field `{field}`: {imported}"
        );
    }
    let accuracy = &imported["accuracy"];
    assert!(
        accuracy["kind"].as_str().is_some(),
        "accuracy.kind must be present: {accuracy}"
    );
}

/// Gate 1/3: our own STEP export, imported back through the product entry, keeps its volume within
/// 1e-6 relative — and the imported result carries the D17 five fields with `schema = AP242` and a
/// non-degraded exact B-Rep representation.
#[test]
fn import_own_step_roundtrip_1e6() {
    let backend = LiveAppBackend::new();
    let evaluated = evaluate(&backend, FILLET_SOURCE);
    let snapshots = evaluated["snapshots"].as_array().expect("snapshots array");
    let before = snapshots
        .last()
        .expect("the fillet source must produce a snapshot")
        .get("volume_after_mm3")
        .and_then(Value::as_f64)
        .expect("final snapshot must carry volume_after_mm3");
    assert!(before > 0.0, "the source body must have positive volume");

    // The bytes a customer receives, through the product export channel.
    let (status, content_type, step) = backend.dispatch_http(
        "POST",
        "/api/export/stp",
        &json_body(&json!({ "part_name": "WP-D5-ROUNDTRIP" })),
    );
    assert_eq!(
        status,
        200,
        "POST /api/export/stp failed: {}",
        String::from_utf8_lossy(&step)
    );
    assert_eq!(content_type, "text/plain");
    assert!(
        step.starts_with(b"ISO-10303-21"),
        "the export must be ISO 10303-21 text, got prefix {:?}",
        &step[..step.len().min(32)]
    );

    // Import the very same bytes back (raw-body form: no re-encoding of an existing file).
    let imported = import_raw(&backend, &step);
    assert_d17_fields(&imported);
    assert_eq!(imported["schema"], "AP242", "our own writer declares AP242 (WP0.3/S12)");
    assert_eq!(
        imported["representation"], "MANIFOLD_SOLID_BREP",
        "an exact B-Rep import must be reported as MANIFOLD_SOLID_BREP, not Unknown/faceted"
    );
    assert_eq!(imported["degraded"], false, "an exact B-Rep round trip is not degraded");
    assert!(imported["degraded_reason"].is_null());
    let handle = imported["handle"]
        .as_u64()
        .expect("an import must return a numeric handle");
    assert!(handle > 0);

    let after = imported["volume_mm3"].as_f64().expect("import must report volume_mm3");
    let relative = (after - before).abs() / before.abs();
    println!("[WP-D5] own STEP roundtrip: before {before:.9} mm^3, after {after:.9} mm^3, relative {relative:.3e}");
    assert!(
        relative <= ROUNDTRIP_REL_TOL,
        "STEP round-trip volume drift {relative:.3e} > {ROUNDTRIP_REL_TOL:.1e} (before {before:.9}, after {after:.9})"
    );

    let faces = imported["face_count"].as_u64().expect("import must report face_count");
    assert!(
        faces > 6,
        "a filleted box has more than the 6 planar faces, got {faces}"
    );
    assert!(
        imported["edge_count"].as_u64().is_some(),
        "a successful fillet import must report an edge count: {imported}"
    );
    assert!(imported["is_watertight"].as_bool() == Some(true));

    // The imported body is now the active body; exporting it again is a real STEP file (this is the
    // difference between "a handle was returned" and "the product can deliver the imported body").
    let (status, _, exported_again) = backend.dispatch_http(
        "POST",
        "/api/export/stp",
        &json_body(&json!({ "part_name": "WP-D5-ROUNDTRIP-2" })),
    );
    assert_eq!(
        status,
        200,
        "re-exporting the imported body failed: {}",
        String::from_utf8_lossy(&exported_again)
    );
    let exported_again_text = String::from_utf8_lossy(&exported_again);
    assert!(exported_again_text.contains("MANIFOLD_SOLID_BREP"));
}

/// Gate 3/3: an unreadable STEP payload is an explicit non-2xx error with a reason — never a 200
/// with an empty part, and never a replacement of the current workspace body.
#[test]
fn unreadable_import_is_explicit() {
    let backend = LiveAppBackend::new();
    // Seed a real body so "the failed import did not replace the active part" is observable.
    let _ = evaluate(&backend, "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);");
    let seeded_handle = backend.mcp.lock().expect("MCP lock").state.last_final_handle;
    assert!(
        seeded_handle.is_some(),
        "the seed evaluation must produce an active handle"
    );

    let own_export = {
        let (status, _, step) = backend.dispatch_http(
            "POST",
            "/api/export/stp",
            &json_body(&json!({ "part_name": "WP-D5-TRUNCATED" })),
        );
        assert_eq!(status, 200);
        step
    };
    // Positive control: the entry itself must exist before its refusals mean anything. Without this
    // line the whole test would "pass" on a build whose router answers every unknown POST with 404.
    let valid_import = import_raw(&backend, &own_export);
    let control_handle = valid_import["handle"]
        .as_u64()
        .expect("the import entry must accept a valid STEP and return a handle");
    let truncated_own_export = own_export[..own_export.len().min(200)].to_vec();

    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty body", Vec::new()),
        ("plain text that is not ISO 10303-21", b"this is not a STEP file at all\n".to_vec()),
        (
            "STEP header that declares a schema but carries no solid",
            b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('empty','2026-12-06',(''),(''),'','','');\nFILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n".to_vec(),
        ),
        ("truncated own export", truncated_own_export),
        ("JSON without any payload field", json_body(&json!({ "part_name": "x" }))),
        (
            "JSON with two payload fields",
            json_body(&json!({ "path": "a.stp", "step_text": "ISO-10303-21;" })),
        ),
        ("JSON path that does not exist", json_body(&json!({ "path": "G:/does/not/exist.stp" }))),
        ("invalid JSON", b"{not-json".to_vec()),
    ];

    for (label, body) in cases {
        let (status, _, response) = backend.dispatch_http("POST", "/api/import/stp", &body);
        println!("[WP-D5] unreadable import case `{label}` -> HTTP {status}");
        assert!(
            (400..500).contains(&status),
            "`{label}` must be an explicit 4xx client/payload error, got {status}: {}",
            String::from_utf8_lossy(&response)
        );
        assert_ne!(
            status,
            404,
            "`{label}` must be refused by the import entry, not by the unknown-route fallback: {}",
            String::from_utf8_lossy(&response)
        );
        let payload: Value = serde_json::from_slice(&response)
            .unwrap_or_else(|error| panic!("`{label}` returned a non-JSON body: {error}"));
        let reason = payload["error"].as_str().unwrap_or("");
        assert!(
            !reason.trim().is_empty(),
            "`{label}` must carry an error reason: {payload}"
        );
        assert_ne!(
            reason, "Not found",
            "`{label}` reached no import entry at all: {payload}"
        );
        assert!(
            payload.get("handle").is_none() && payload.get("volume_mm3").is_none(),
            "`{label}` must not fabricate a handle/volume: {payload}"
        );
    }

    // No failed import may replace or clear the active body: it must still be **the exact handle
    // the positive-control import activated** (a handle that merely "exists" is not enough — a
    // refusal could clear or re-activate a different body and this assertion would miss it).
    let after_handle = backend.mcp.lock().expect("MCP lock").state.last_final_handle;
    assert_eq!(
        after_handle,
        Some(control_handle),
        "a refused import must leave the positive control's imported body untouched"
    );
    assert_ne!(
        Some(control_handle),
        seeded_handle,
        "the positive control import must have replaced the seeded body (otherwise the equality          above would also hold on a backend where imports are no-ops)"
    );
}

/// Gate 2/3: five **third-party NIST AP242** STEP files import to the volume the independent
/// CATIA V5 oracle measured for the same exact B-Rep, within the frozen 1e-5 relative tolerance,
/// with real topology reported.
#[test]
fn nist_benchmark_volume_within_tol() {
    let directory = nist_samples_dir();
    let fixture: Value = serde_json::from_str(
        &std::fs::read_to_string(directory.join("reference_volumes.json"))
            .expect("the NIST reference fixture must be committed"),
    )
    .expect("the NIST reference fixture must be valid JSON");

    // The fixture's tolerance and sample list must equal this test's frozen constants: editing the
    // fixture to relax the gate fails here (and vice versa).
    assert_eq!(
        fixture["tolerance"]["volume_rel_tol"].as_f64(),
        Some(NIST_VOLUME_REL_TOL),
        "the fixture tolerance must equal the test's frozen NIST_VOLUME_REL_TOL"
    );
    let fixture_samples = fixture["benchmark_samples"]
        .as_array()
        .expect("benchmark_samples must be an array");
    assert_eq!(
        fixture_samples.len(),
        NIST_BENCHMARKS.len(),
        "the benchmark must cover exactly the committed samples (>= 5)"
    );

    let backend = LiveAppBackend::new();
    let mut report_lines = Vec::new();
    for (index, (file, catia_volume)) in NIST_BENCHMARKS.iter().enumerate() {
        let fixture_row = &fixture_samples[index];
        assert_eq!(
            fixture_row["file"].as_str(),
            Some(*file),
            "fixture row {index} must be the sample the test imports"
        );
        assert_eq!(
            fixture_row["catia_volume_mm3"].as_f64(),
            Some(*catia_volume),
            "fixture row {index} CATIA volume must equal the frozen oracle (no silent oracle edits)"
        );

        let bytes = std::fs::read(directory.join(file))
            .unwrap_or_else(|error| panic!("committed NIST sample {file} is unreadable: {error}"));
        let imported = import_raw(&backend, &bytes);
        assert_d17_fields(&imported);
        assert_eq!(imported["schema"], "AP242", "{file}: NIST declares AP242");
        assert_eq!(
            imported["representation"], "MANIFOLD_SOLID_BREP",
            "{file}: the NIST file is an exact B-Rep (ADVANCED_FACE), so the import must not claim a faceted/unknown representation"
        );
        assert_eq!(
            imported["degraded"], false,
            "{file}: an exact B-Rep import is not degraded"
        );
        assert!(
            imported["activated"].as_bool() == Some(true),
            "{file}: a successful import must be the active body by default"
        );

        let volume = imported["volume_mm3"]
            .as_f64()
            .unwrap_or_else(|| panic!("{file}: import must report volume_mm3"));
        assert!(
            volume.is_finite() && volume > 0.0,
            "{file}: volume must be a positive number"
        );
        let relative = (volume - catia_volume).abs() / catia_volume.abs();
        assert!(
            relative <= NIST_VOLUME_REL_TOL,
            "{file}: imported volume {volume:.6} mm^3 vs CATIA V5 {catia_volume:.6} mm^3, \
             relative error {relative:.3e} > {NIST_VOLUME_REL_TOL:.1e}"
        );

        let faces = imported["face_count"]
            .as_u64()
            .unwrap_or_else(|| panic!("{file}: import must report face_count"));
        let edges = imported["edge_count"].as_u64().unwrap_or_else(|| {
            panic!(
                "{file}: import must report an edge count for this sample (a null means the edge channel failed): {imported}"
            )
        });
        assert!(faces > 0, "{file}: a successful import cannot have 0 faces");
        assert!(edges > 0, "{file}: a successful import cannot have 0 edges");
        let bbox_min = imported["bbox_min_mm"].as_array().expect("bbox_min_mm");
        let bbox_max = imported["bbox_max_mm"].as_array().expect("bbox_max_mm");
        for axis in 0..3 {
            assert!(
                bbox_max[axis].as_f64().unwrap() > bbox_min[axis].as_f64().unwrap(),
                "{file}: bbox must be non-degenerate on axis {axis}"
            );
        }

        report_lines.push(format!(
            "{file}: volume {volume:.6} mm^3 vs CATIA V5 {catia_volume:.6} mm^3 (rel {relative:.3e} <= 1e-5), \
             {faces} faces, {edges} edges, schema AP242, MANIFOLD_SOLID_BREP"
        ));
    }
    assert!(
        NIST_BENCHMARKS.len() >= 5,
        "the third-party benchmark must contain at least five samples"
    );
    println!(
        "[WP-D5] NIST third-party STEP benchmark ({} samples, CATIA V5 reference):\n  {}",
        NIST_BENCHMARKS.len(),
        report_lines.join("\n  ")
    );
}

/// Supporting: an AP203 geometry-only third-party export is classified `AP203` (not silently
/// reported as AP242) and its volume matches its own CATIA V5 reference.
#[test]
fn nist_ap203_import_reports_ap203_schema() {
    let (file, catia_volume) = AP203_PROBE;
    let bytes = std::fs::read(nist_samples_dir().join(file)).expect("the committed AP203 sample must be readable");
    let backend = LiveAppBackend::new();
    let imported = import_raw(&backend, &bytes);
    assert_eq!(
        imported["schema"], "AP203",
        "an AP203 file must be reported as AP203, never rounded to AP242 (D17 schema honesty)"
    );
    assert_eq!(imported["representation"], "MANIFOLD_SOLID_BREP");
    let volume = imported["volume_mm3"].as_f64().expect("volume_mm3");
    let relative = (volume - catia_volume).abs() / catia_volume.abs();
    println!("[WP-D5] AP203 probe: volume {volume:.6} mm^3 vs CATIA V5 {catia_volume:.6} (rel {relative:.3e})");
    assert!(
        relative <= NIST_VOLUME_REL_TOL,
        "AP203 probe volume {volume:.6} vs CATIA {catia_volume:.6}, rel {relative:.3e} > 1e-5"
    );
    assert!(imported["face_count"].as_u64().unwrap_or(0) > 0);
}

/// Supporting: every accepted payload form (raw bytes, JSON path, JSON base64, JSON text) imports
/// the same body to the same volume, and the exact-one-payload rule is explicit.
#[test]
fn import_payload_forms_and_argument_errors_are_explicit() {
    let backend = LiveAppBackend::new();
    // A fresh workspace has no active body, so the export must first be given one (a 409 there is
    // the WP-S1 honesty gate, not a failure of this test).
    let _ = evaluate(&backend, "let b = box(dx = 40.0mm, dy = 30.0mm, dz = 20.0mm);");
    let (status, _, step) = backend.dispatch_http(
        "POST",
        "/api/export/stp",
        &json_body(&json!({ "part_name": "WP-D5-FORMS" })),
    );
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&step));
    let expected_volume = {
        // A first import through the raw form gives the volume all other forms must reproduce.
        import_raw(&backend, &step)["volume_mm3"].as_f64().expect("volume")
    };

    let sample_path = nist_samples_dir().join(NIST_BENCHMARKS[0].0);
    let sample_bytes = std::fs::read(&sample_path).expect("NIST sample readable");
    let sample_volume = {
        let raw = import_raw(&backend, &sample_bytes);
        raw["volume_mm3"].as_f64().expect("volume")
    };
    let encoded = base64_standard(&sample_bytes);

    let forms: Vec<(&str, Vec<u8>)> = vec![
        (
            "JSON path",
            json_body(&json!({ "path": sample_path.to_string_lossy() })),
        ),
        ("JSON step_base64", json_body(&json!({ "step_base64": encoded }))),
        (
            "JSON step_text",
            json_body(&json!({ "step_text": String::from_utf8_lossy(&sample_bytes) })),
        ),
    ];
    for (label, body) in forms {
        let (status, content_type, response) = backend.dispatch_http("POST", "/api/import/stp", &body);
        assert_eq!(
            status,
            200,
            "{label} must import: {}",
            String::from_utf8_lossy(&response)
        );
        assert_eq!(content_type, "application/json");
        let payload: Value = serde_json::from_slice(&response).expect("JSON");
        let volume = payload["volume_mm3"].as_f64().expect("volume");
        let relative = (volume - sample_volume).abs() / sample_volume.abs();
        assert!(
            relative <= ROUNDTRIP_REL_TOL,
            "{label}: the same file must import to the same volume (got {volume}, expected {sample_volume})"
        );
        assert_eq!(payload["schema"], "AP242");
        assert!(
            payload["activated"].as_bool() == Some(true),
            "{label}: default activation"
        );
    }
    // The own-export raw-form volume is stable too (same dispatcher, no state leak between forms).
    let raw_again = import_raw(&backend, &step);
    let raw_volume = raw_again["volume_mm3"].as_f64().expect("volume");
    assert!(
        (raw_volume - expected_volume).abs() / expected_volume <= ROUNDTRIP_REL_TOL,
        "a repeated raw import must be deterministic"
    );

    // activate=false imports the body but must not replace the active body.
    let active_before = backend.mcp.lock().expect("lock").state.last_final_handle;
    let (status, _, response) = backend.dispatch_http(
        "POST",
        "/api/import/stp",
        &json_body(&json!({ "step_base64": base64_standard(&step), "activate": false })),
    );
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&response));
    let payload: Value = serde_json::from_slice(&response).expect("JSON");
    assert_eq!(payload["activated"], false);
    let active_after = backend.mcp.lock().expect("lock").state.last_final_handle;
    assert_eq!(
        active_after, active_before,
        "activate=false must not replace the active body"
    );
}

/// WP-18.3b regression: the two NIST samples that exposed the inner-cavity probe's `Err` must keep
/// importing through the shipped HTTP entry.
///
/// Before WP-18.3b, `POST /api/import/stp` answered **422** for these files because the metadata
/// channel's three-jittered-ray cavity probe refused a whole body when two of its three rays
/// disagreed on one face (`... the inner-cavity probe is undecided for face 16: 2 of 3 outward rays
/// meet the body again, 1/3 do not ...`). The cavity flag is now shell ownership (deterministic
/// topology, no probe), so the regression is pinned at the product channel: both files import, the
/// volume still matches the frozen CATIA reference, and the D17 honesty fields are present.
///
/// This test only *adds* coverage; no existing assertion in this file was changed.
#[test]
fn nist_samples_that_exposed_the_cavity_probe_still_import() {
    let backend = LiveAppBackend::new();
    for (sample, expected_volume) in NIST_BENCHMARKS.iter().take(2) {
        let path = nist_samples_dir().join(sample);
        let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{sample}: readable fixture: {error}"));
        let response = import_raw(&backend, &bytes);
        let volume = response["volume_mm3"]
            .as_f64()
            .unwrap_or_else(|| panic!("{sample}: imported volume must be a number: {response}"));
        let relative = (volume - expected_volume).abs() / expected_volume.abs();
        assert!(
            relative <= NIST_VOLUME_REL_TOL,
            "{sample}: imported volume {volume} vs CATIA reference {expected_volume} (relative {relative:e} > {NIST_VOLUME_REL_TOL:e})"
        );
        for field in D17_FIELDS {
            assert!(
                response.get(field).is_some(),
                "{sample}: the imported bundle must carry the D17 field `{field}`: {response}"
            );
        }
        println!("WP-18.3b NIST import {sample}: 200, volume {volume:.6} mm3");
    }
}
