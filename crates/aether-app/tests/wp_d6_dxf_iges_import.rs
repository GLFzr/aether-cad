//! WP-D6 / M05-M26: DXF and IGES drawing import through the **product channels**.
//!
//! ```text
//! POST /api/import/dxf   raw drawing bytes, or JSON {path | dxf_text | dxf_base64, …}
//! POST /api/import/igs   raw drawing bytes, or JSON {path | iges_text | iges_base64}
//! ```
//!
//! `LiveAppBackend::dispatch_http` is the same in-memory dispatcher the HTTP server uses, so no
//! process is spawned: every number here is what an HTTP client sees.
//!
//! The three required WP-D6 gates:
//!
//! 1. [`import_dxf_profile`] — a DXF (the product's **own** 2-D drawing export, and constructed
//!    fixtures) imports into closed profiles; loop count and area are exact to 1e-6 mm². The area is
//!    integrated in closed form over the drawing's lines and arcs, so a 200·π semicircle reports
//!    200·π and not the area of a chord polygon.
//! 2. [`import_iges_curves`] — an IGES file's type-110 lines and type-100 arcs are read, with the
//!    type-124 transformation matrix applied: the curve-entity counts and the resulting area are
//!    exactly the file's.
//! 3. [`unreadable_dxf_iges_is_explicit`] — a broken drawing (open chain, self-intersecting loop,
//!    unsupported entity, non-fixed-column IGES, surface-only IGES, empty body, wrong argument
//!    count) is a non-2xx with the reader's reason; it never returns 200 with a partial profile and
//!    never touches the workspace body.
//!
//! Supporting gates pin the honesty fields: [`drawing_import_does_not_replace_the_workspace_body`],
//! [`dxf_json_forms_and_argument_errors_are_explicit`] and
//! [`own_iges_export_is_refused_as_surface_only`] (AETHER-CAD's IGES writer emits exact surface
//! records, not curves — importing it as a drawing must say so instead of reporting a 0-curve
//! success).

use std::path::PathBuf;

use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};

/// Absolute 1e-6 mm², as the WP-D6 acceptance criterion states for the DXF profile area.
const AREA_TOL_MM2: f64 = 1e-6;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-D6/fixtures")
}

fn fixture(name: &str) -> Vec<u8> {
    let path = fixtures_dir().join(name);
    std::fs::read(&path)
        .unwrap_or_else(|error| panic!("fixture `{}` could not be read ({}): {error}", path.display(), name))
}

fn json_body(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("test JSON must serialise")
}

/// POST raw drawing bytes and require a JSON 200, returning the parsed payload.
fn import_drawing(backend: &LiveAppBackend, path: &str, bytes: &[u8]) -> Value {
    let (status, content_type, body) = backend.dispatch_http("POST", path, bytes);
    assert_eq!(
        status,
        200,
        "POST {path} refused the drawing: {}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(
        content_type, "application/json",
        "an import success must be a JSON payload"
    );
    serde_json::from_slice(&body).expect("the import response must be JSON")
}

/// POST a drawing and return `(status, content_type, body text)` for the refusal assertions.
fn refuse_drawing(backend: &LiveAppBackend, path: &str, bytes: &[u8]) -> (u16, String, String) {
    let (status, content_type, body) = backend.dispatch_http("POST", path, bytes);
    (
        status,
        content_type.to_string(),
        String::from_utf8_lossy(&body).into_owned(),
    )
}

/// [`refuse_drawing`] for a JSON request body.
fn lose_args(backend: &LiveAppBackend, path: &str, body: &[u8]) -> (u16, String) {
    let (status, _content_type, text) = refuse_drawing(backend, path, body);
    (status, text)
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

/// The product's own 2-D output for the active body: the TOP-view DXF this build writes.
///
/// This is the "import our own drawing" half of gate 1: the bytes come from
/// `aether_export_manufacturing_bundle` (the shipped bundle channel), not from a hand-written
/// string, so the round trip covers the writer and the reader together.
fn own_top_view_dxf(backend: &LiveAppBackend) -> String {
    let mut server = backend.mcp.lock().expect("MCP lock");
    let result = aether_mcp::tools::dispatch_mcp_tool(
        &mut server.state,
        "aether_export_manufacturing_bundle",
        &json!({ "part_name": "WP-D6-OWN-DXF" }),
    )
    .expect("aether_export_manufacturing_bundle must dispatch");
    assert_eq!(result["supported"], true, "the bundle must be available: {result}");
    result["bundle"]["top_view_dxf"]
        .as_str()
        .expect("the bundle must carry the TOP-view DXF")
        .to_string()
}

/// Gate 1/3: DXF import produces closed profiles with an exact loop count and area.
#[test]
fn import_dxf_profile() {
    let backend = LiveAppBackend::new();

    // ---- 1a. our own drawing export: a 100 x 80 x 50 box's TOP view is a 100 x 80 rectangle ----
    evaluate(&backend, "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);");
    let own_dxf = own_top_view_dxf(&backend);
    assert!(
        own_dxf.contains("LINE"),
        "the product's TOP-view DXF must carry LINE entities, got {} bytes",
        own_dxf.len()
    );
    let own = import_drawing(&backend, "/api/import/dxf", own_dxf.as_bytes());
    assert_eq!(own["format"], "DXF");
    assert_eq!(
        own["profile_count"], 1,
        "the TOP view of a box is one closed rectangle: {own}"
    );
    assert_eq!(own["region_count"], 1);
    assert_eq!(own["hole_count"], 0);
    let own_area = own["area_mm2"].as_f64().expect("the import must report area_mm2");
    assert!(
        (own_area - 8000.0).abs() <= AREA_TOL_MM2,
        "the box's TOP view area is 100 x 80 = 8000 mm^2, got {own_area}"
    );
    assert_eq!(own["bbox_min_mm"], json!([0.0, 0.0]));
    assert_eq!(own["bbox_max_mm"], json!([100.0, 80.0]));
    assert_eq!(own["extrusion_profile_count"], 1);
    // The TOP-view HLR writer emits each outline edge twice (the box's top and bottom face project
    // onto the same line). The reader counts a coincident curve once and reports how many it folded,
    // so "8 LINE records" and "1 closed rectangle" are both true and neither is hidden.
    assert_eq!(
        own["duplicate_segment_count"], 4,
        "the HLR TOP-view export duplicates the four outline edges: {own}"
    );
    assert_eq!(own["entity_record_count"], 8);
    assert_eq!(own["profile_representation"], "EXACT_LINE_AND_ARC_PROFILE");
    assert_eq!(own["degraded"], false, "an exact planar profile is not degraded: {own}");
    assert!(own["degraded_reason"].is_null());
    // The HLR TOP-view writer emits an `$ACADVER` header but no `$INSUNITS`, so the reader has no
    // declared unit to honour and must say it assumed millimetres instead of silently claiming one.
    assert_eq!(own["units_source"], "assumed_mm");
    assert_eq!(own["length_scale_to_mm"], 1.0);
    assert_eq!(
        own["workspace_effect"]
            .as_str()
            .map(|text| text.contains("does not allocate")),
        Some(true)
    );

    // ---- 1b. a plate with a hole: 2 loops, 1 region, 1 hole, area = 8000 - 100*pi ------------
    let plate = import_drawing(&backend, "/api/import/dxf", &fixture("plate_with_hole.dxf"));
    assert_eq!(plate["profile_count"], 2, "rectangle + circle: {plate}");
    assert_eq!(plate["region_count"], 1);
    assert_eq!(plate["hole_count"], 1);
    let plate_area = plate["area_mm2"].as_f64().expect("area_mm2");
    let expected_plate = 8000.0 - std::f64::consts::PI * 100.0;
    println!(
        "[WP-D6] plate-with-hole area {plate_area:.15} mm^2 vs closed form {expected_plate:.15} (delta {:.3e})",
        (plate_area - expected_plate).abs()
    );
    assert!(
        (plate_area - expected_plate).abs() <= AREA_TOL_MM2,
        "plate area {plate_area} != {expected_plate} (delta {:.3e} > 1e-6)",
        (plate_area - expected_plate).abs()
    );
    assert_eq!(plate["entity_counts"]["LINE"], 4);
    assert_eq!(plate["entity_counts"]["CIRCLE"], 1);
    // The fixture declares `$INSUNITS = 4` (millimetres): a *declared* unit, not an assumption.
    assert_eq!(plate["units_source"], "declared");
    assert_eq!(plate["insunits_code"], 4);
    assert_eq!(plate["source_units"], "millimeters");
    let loops = plate["loops"].as_array().expect("the loop table");
    assert_eq!(loops.len(), 2);
    assert_eq!(loops.iter().filter(|loop_| loop_["is_hole"] == true).count(), 1);
    let extrusion = plate["extrusion_profiles"].as_array().expect("the extrusion table");
    assert_eq!(extrusion.len(), 1);
    assert_eq!(extrusion[0]["hole_count"], 1);

    // ---- 1c. an ARC + LINE semicircle: the area is 200*pi, not a chord polygon's -------------
    let half_disc = import_drawing(&backend, "/api/import/dxf", &fixture("half_disc.dxf"));
    assert_eq!(half_disc["profile_count"], 1);
    assert_eq!(half_disc["entity_counts"]["ARC"], 1);
    let disc_area = half_disc["area_mm2"].as_f64().expect("area_mm2");
    let expected_disc = std::f64::consts::PI * 200.0;
    assert!(
        (disc_area - expected_disc).abs() <= AREA_TOL_MM2,
        "semicircle area {disc_area} != {expected_disc} (a chord polygon would under-report it)"
    );
    assert!(
        half_disc["arc_chord_total"].as_u64().unwrap_or(0) > 0,
        "the report must show the arcs were tessellated for the extrusion form: {half_disc}"
    );

    // ---- 1d. a closed LWPOLYLINE: area 1600 exactly ------------------------------------------
    let l_shape = import_drawing(&backend, "/api/import/dxf", &fixture("l_shape.dxf"));
    assert_eq!(l_shape["profile_count"], 1);
    assert_eq!(l_shape["entity_counts"]["LWPOLYLINE"], 1);
    assert_eq!(l_shape["area_mm2"], 1600.0);

    // ---- 1e. the JSON `dxf_text` form carries the same drawing -------------------------------
    let text = String::from_utf8(fixture("l_shape.dxf")).expect("the fixture is ASCII");
    let (status, _, body) = backend.dispatch_http(
        "POST",
        "/api/import/dxf",
        &json_body(&json!({ "dxf_text": text, "chord_tolerance_mm": 0.01 })),
    );
    assert_eq!(
        status,
        200,
        "the dxf_text form must import: {}",
        String::from_utf8_lossy(&body)
    );
    let via_text: Value = serde_json::from_slice(&body).expect("JSON");
    assert_eq!(via_text["area_mm2"], 1600.0);
    assert_eq!(via_text["chord_tolerance_mm"], 0.01);
}

/// Gate 2/3: IGES curve entities are read, transformed and counted.
#[test]
fn import_iges_curves() {
    let backend = LiveAppBackend::new();
    let report = import_drawing(&backend, "/api/import/igs", &fixture("rect_and_circle.igs"));

    assert_eq!(report["format"], "IGES");
    assert_eq!(
        report["curve_count"], 10,
        "8 type-110 lines + 2 type-100 arcs: {report}"
    );
    assert_eq!(report["line_count"], 8);
    assert_eq!(report["arc_count"], 2);
    assert_eq!(report["nurbs_curve_count"], 0);
    assert_eq!(report["transformation_count"], 1, "one type-124 matrix");
    assert_eq!(
        report["transformed_curve_count"], 4,
        "the four lines of the rectangle placed by the matrix"
    );
    assert_eq!(report["composite_curve_count"], 0);
    assert_eq!(report["not_converted_curve_count"], 0);

    // The matrix really moved the second rectangle. The top-level box is the 3D curve box; the 2D
    // profile box is reported separately so the two cannot be confused.
    assert_eq!(report["bbox_min_mm"], json!([-10.0, 0.0, 0.0]));
    assert_eq!(report["bbox_max_mm"], json!([300.0, 210.0, 0.0]));
    assert_eq!(report["profile_bbox_min_mm"], json!([-10.0, 0.0]));
    assert_eq!(report["profile_bbox_max_mm"], json!([300.0, 210.0]));

    // Two rectangles + one circle, all closed: 16000 + 100*pi mm^2.
    assert_eq!(report["closed_loop_count"], 3);
    assert_eq!(report["planar_profile_available"], true);
    assert_eq!(report["profile_count"], 3);
    let area = report["area_mm2"].as_f64().expect("area_mm2");
    let expected = 16000.0 + std::f64::consts::PI * 100.0;
    println!(
        "[WP-D6] IGES area {area:.15} mm^2 vs closed form {expected:.15} (delta {:.3e})",
        (area - expected).abs()
    );
    assert!(
        (area - expected).abs() <= AREA_TOL_MM2,
        "IGES area {area} != {expected} (delta {:.3e} > 1e-6)",
        (area - expected).abs()
    );
    assert_eq!(
        report["degraded"], false,
        "the fixture is exact and fully converted: {report}"
    );
    assert_eq!(
        report["workspace_effect"]
            .as_str()
            .map(|text| text.contains("does not allocate")),
        Some(true)
    );

    // The `iges_text` JSON form is the same import.
    let text = String::from_utf8(fixture("rect_and_circle.igs")).expect("the fixture is ASCII");
    let (status, _, body) = backend.dispatch_http("POST", "/api/import/igs", &json_body(&json!({ "iges_text": text })));
    assert_eq!(
        status,
        200,
        "the iges_text form must import: {}",
        String::from_utf8_lossy(&body)
    );
    let via_text: Value = serde_json::from_slice(&body).expect("JSON");
    assert_eq!(via_text["curve_count"], 10);

    // Our own IGES export is exact *surface* records (190/192/128), not curves: importing it as a
    // drawing must be an explicit refusal, never a 0-curve success.
    evaluate(&backend, "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);");
    let own_igs = {
        let mut server = backend.mcp.lock().expect("MCP lock");
        let result = aether_mcp::tools::dispatch_mcp_tool(
            &mut server.state,
            "aether_export_manufacturing_bundle",
            &json!({ "part_name": "WP-D6-OWN-IGS" }),
        )
        .expect("bundle must dispatch");
        result["bundle"]["igs"].as_str().unwrap_or("").to_string()
    };
    assert!(!own_igs.is_empty(), "the bundle must carry IGES bytes");
    let (status, _, body) = refuse_drawing(&backend, "/api/import/igs", own_igs.as_bytes());
    assert_eq!(status, 422, "a surface-only IGES must be refused, got {status}: {body}");
    assert!(
        body.contains("no supported curve"),
        "the refusal must say the file has no curves: {body}"
    );
}

/// Gate 3/3: a broken drawing is a non-2xx with the reader's reason, and never a partial profile.
#[test]
fn unreadable_dxf_iges_is_explicit() {
    let backend = LiveAppBackend::new();
    // Seed a real body so "the failed import did not replace the active part" is observable.
    evaluate(&backend, "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);");
    let seeded_handle = backend.mcp.lock().expect("MCP lock").state.last_final_handle;

    // ---- DXF refusals --------------------------------------------------------------------
    let cases: [(&str, &[u8], &str); 5] = [
        ("open chain", &fixture("open_chain.dxf"), "closed profile"),
        ("self-intersecting bow-tie", &fixture("bowtie.dxf"), "crosses itself"),
        ("garbage", &fixture("garbage.dxf"), "DXF"),
        ("empty body", b"", "empty body"),
        ("binary DXF", b"AutoCAD Binary DXF\r\n\x1a\x00rubbish", "binary DXF"),
    ];
    for (label, bytes, expected) in cases {
        let (status, content_type, body) = refuse_drawing(&backend, "/api/import/dxf", bytes);
        assert!(
            (400..=499).contains(&status),
            "the DXF {label} payload must be a client error, got {status}: {body}"
        );
        assert_eq!(content_type, "application/json", "a refusal must be a JSON payload");
        assert!(
            body.contains(expected),
            "the DXF {label} refusal must mention `{expected}`, got: {body}"
        );
        let parsed: Value = serde_json::from_slice(body.as_bytes()).expect("the refusal must be JSON");
        assert!(
            parsed["error"].as_str().map(|reason| !reason.is_empty()) == Some(true),
            "the DXF {label} refusal must carry a reason: {parsed}"
        );
        assert!(
            parsed.get("area_mm2").is_none() && parsed.get("profile_count").is_none(),
            "a refused import must not report geometry: {parsed}"
        );
    }

    // An unsupported geometric entity must be named, not skipped. The SPLINE record has to sit
    // *inside* the ENTITIES section, otherwise it would be outside the entity stream and the
    // drawing would import cleanly — which is a different case.
    let text = String::from_utf8(fixture("l_shape.dxf")).expect("ASCII");
    let spline_dxf = text.replace(
        "0\nENDSEC\n0\nEOF\n",
        "0\nSPLINE\n8\nOUTLINE\n10\n0.0\n20\n0.0\n0\nENDSEC\n0\nEOF\n",
    );
    assert_ne!(spline_dxf, text, "the SPLINE probe must actually be inserted");
    let (status, _, body) = refuse_drawing(&backend, "/api/import/dxf", spline_dxf.as_bytes());
    assert_eq!(status, 422, "an SPLINE must be refused: {body}");
    assert!(body.contains("SPLINE"), "the refusal must name SPLINE: {body}");

    // ---- IGES refusals -------------------------------------------------------------------
    let (status, _, body) = refuse_drawing(&backend, "/api/import/igs", &fixture("garbage.igs"));
    assert!(
        (400..=499).contains(&status),
        "a garbage IGES must be a client error: {body}"
    );
    assert!(body.contains("IGES"), "the refusal must say IGES: {body}");

    let (status, _, body) = refuse_drawing(&backend, "/api/import/igs", &fixture("surfaces_only.igs"));
    assert_eq!(status, 422, "a surface-only IGES must be refused: {body}");
    assert!(body.contains("no supported curve"), "surface refusal: {body}");

    let (status, _, body) = refuse_drawing(&backend, "/api/import/igs", b"");
    assert_eq!(status, 400, "an empty IGES body must be a request error: {body}");

    // ---- argument errors -----------------------------------------------------------------
    for (path, payload) in [
        ("/api/import/dxf", json!({})),
        ("/api/import/dxf", json!({ "dxf_text": "x", "path": "y" })),
        ("/api/import/igs", json!({ "nope": 1 })),
    ] {
        let (status, body) = lose_args(&backend, path, &json_body(&payload));
        assert_eq!(status, 400, "a bad argument set must be 400, got {status}: {body}");
        assert!(
            body.contains("exactly one"),
            "the argument error must say exactly one payload is needed: {body}"
        );
    }

    // Nothing above touched the workspace body.
    assert_eq!(
        backend.mcp.lock().expect("MCP lock").state.last_final_handle,
        seeded_handle,
        "a refused drawing import must not replace the active body"
    );
}

/// A **successful** drawing import must not replace the workspace's active solid either: it
/// produces a sketch profile, not a body.
#[test]
fn drawing_import_does_not_replace_the_workspace_body() {
    let backend = LiveAppBackend::new();
    evaluate(&backend, "let b = box(dx = 30.0mm, dy = 20.0mm, dz = 10.0mm);");
    let before = backend.mcp.lock().expect("MCP lock").state.last_final_handle;
    assert!(before.is_some(), "the box must have been evaluated");

    let report = import_drawing(&backend, "/api/import/dxf", &fixture("plate_with_hole.dxf"));
    assert_eq!(report["profile_count"], 2);
    assert_eq!(
        report["workspace_effect"],
        "none: a drawing import produces a sketch profile and does not allocate a solid handle or replace the active body"
    );
    let after = backend.mcp.lock().expect("MCP lock").state.last_final_handle;
    assert_eq!(after, before, "a drawing import must not change the active handle");

    // The workspace still exports the original box.
    let (status, _, step) = backend.dispatch_http(
        "POST",
        "/api/export/stp",
        &json_body(&json!({ "part_name": "WP-D6-AFTER-DXF" })),
    );
    assert_eq!(
        status,
        200,
        "the workspace body must still export: {}",
        String::from_utf8_lossy(&step)
    );
    assert!(!step.is_empty());
}

/// The DXF-only argument surface: tolerances reach the reader, a bad `layers` value is explicit, and
/// a file the process cannot read is an explicit unsupported refusal.
#[test]
fn dxf_json_forms_and_argument_errors_are_explicit() {
    let backend = LiveAppBackend::new();
    let refuse = |payload: &Value| {
        let (status, _content_type, body) = refuse_drawing(&backend, "/api/import/dxf", &json_body(payload));
        (status, body)
    };

    // A tighter endpoint tolerance must not silently glue a real gap shut.
    let text = String::from_utf8(fixture("open_chain.dxf")).expect("ASCII");
    let (status, body) = refuse(&json!({ "dxf_text": text, "endpoint_tolerance_mm": 1e-9 }));
    assert_eq!(status, 422, "an open chain stays refused at a tight tolerance: {body}");

    // A non-positive tolerance is an argument error, not a silent default.
    let (status, body) = refuse(&json!({ "dxf_text": "0\nEOF\n", "chord_tolerance_mm": 0.0 }));
    assert_eq!(status, 422, "a zero tolerance must be refused: {body}");
    assert!(
        body.contains("chord_tolerance_mm"),
        "the refusal must name the argument: {body}"
    );

    // An empty `layers` array would exclude every entity: explicit, not an empty profile.
    let text = String::from_utf8(fixture("l_shape.dxf")).expect("ASCII");
    let (status, body) = refuse(&json!({ "dxf_text": text, "layers": [] }));
    assert_eq!(status, 422, "an empty layer filter must be refused: {body}");
    assert!(body.contains("layers"), "layer refusal: {body}");

    // A layer filter that matches nothing leaves no geometry: explicit too.
    let (status, body) = refuse(&json!({ "dxf_text": text, "layers": ["NO_SUCH_LAYER"] }));
    assert_eq!(status, 422, "a filter that matches nothing must be refused: {body}");

    // A path the server cannot read is an argument-level refusal (unsupported), not a 500.
    let (status, body) = refuse(&json!({ "path": "definitely/not/a/real/drawing.dxf" }));
    assert_eq!(status, 422, "an unreadable path must be refused: {body}");
    assert!(
        body.contains("could not be read"),
        "the path refusal must say it could not be read: {body}"
    );
}

/// AETHER-CAD's own IGES export is exact surface records (types 190/192/128), so it carries no
/// curves; importing it as a drawing must refuse explicitly — and the refusal must name what the
/// file actually holds, because "0 curves imported successfully" is exactly the LIE this WP removes.
#[test]
fn own_iges_export_is_refused_as_surface_only() {
    let backend = LiveAppBackend::new();
    evaluate(&backend, "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);");
    let own_igs = {
        let mut server = backend.mcp.lock().expect("MCP lock");
        let result = aether_mcp::tools::dispatch_mcp_tool(
            &mut server.state,
            "aether_export_manufacturing_bundle",
            &json!({ "part_name": "WP-D6-IGS-REFUSAL" }),
        )
        .expect("bundle must dispatch");
        result["bundle"]["igs"].as_str().unwrap_or("").to_string()
    };
    assert!(!own_igs.is_empty(), "the product must produce IGES bytes for a box");
    let (status, _, body) = refuse_drawing(&backend, "/api/import/igs", own_igs.as_bytes());
    assert_eq!(status, 422, "a surface-only IGES must not import as a drawing: {body}");
    assert!(
        body.contains("no supported curve") && body.contains("190"),
        "the refusal must name the surface entity types the file actually carries: {body}"
    );
}
