//! WP-K5 / M18 + M17 — the **default** build is the OCCT-backed product, and the six analytic
//! channels stay available in it.
//!
//! Register M18: the plan's goal said "OCCT must become the default" but no WP changed the default
//! feature, so the default product build kept shipping the analytic 2-facet "fillet". Register
//! M17: in the OCCT-mode build every analytic-only channel answered 501, so the two builds were
//! mutually exclusive. Both are pinned here through the **product entry points only**
//! (`LiveAppBackend::dispatch_http`), exactly as the workbench drives them.
//!
//! The three acceptance tests:
//!
//! * [`default_build_manifold_step_for_fillet`] — a filleted part exported from the *default*
//!   build (no `--features` flag) is a true `MANIFOLD_SOLID_BREP` with `ADVANCED_FACE` entities,
//!   never a `FACETED_BREP`;
//! * [`six_channels_available_in_occt_mode`] — IGES / HLR (SVG, DXF, top-view DXF) / planar
//!   section / G0–G2 continuity / curvature / SDF lattice all return real results on an
//!   analytic-owned handle in the OCCT-mode build instead of 501;
//! * [`occt_owned_handle_channel_refusal_is_explicit`] — the delegate half of the same wiring
//!   (contract v3.4 D10 + WP-18.2/M17): an OCCT-owned handle has **no** *analytic* representation, and
//!   `with_analytic_solid` still answers `None` for it — but the handle now owns an exact **drafting**
//!   B-Rep rebuilt from its own STEP payload, so the IGES and section channels must answer with real
//!   geometry (Type 126/128/144 records; an 8000 mm^2 / 360 mm mid-height section) instead of
//!   returning empty bytes. The function name is kept from the refusal era; the assertions are the
//!   post-WP-18.2 ones.

#![cfg_attr(not(feature = "occt"), allow(dead_code))]

use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard};

/// Serialises the tests in this binary: OCCT's process-global initialisation is not safe to run
/// from two threads at once (the same reason `occt_mcp_smoke.rs` takes a lock).
static OCCT_APP_LOCK: Mutex<()> = Mutex::new(());

fn app_lock() -> MutexGuard<'static, ()> {
    OCCT_APP_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `box` + a true rolling-ball fillet on the four top edges. The fillet is OCCT-first (contract
/// D16 #11), so the final handle is OCCT-owned and the STEP export is the OCCT authority.
const FILLET_SOURCE: &str = r#"
let body = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 2.0mm);
"#;

/// A plain box: every feature stays on the analytic backend (contract D16 #1), so the final handle
/// is analytic-owned even in the OCCT-mode build. That is the fixture on which the analytic-only
/// channels are supposed to work in both builds.
const BOX_SOURCE: &str = r#"
let body = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);
"#;

/// Evaluates `source` through `POST /api/evaluate` and returns the parsed response.
fn evaluate(backend: &LiveAppBackend, source: &str) -> Value {
    let (status, _, body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        json!({ "source_code": source }).to_string().as_bytes(),
    );
    assert_eq!(status, 200, "/api/evaluate failed: {}", String::from_utf8_lossy(&body));
    serde_json::from_slice(&body).expect("/api/evaluate must return JSON")
}

/// Calls one MCP tool through the product HTTP/JSON-RPC endpoint and returns the tool payload.
fn call_tool(backend: &LiveAppBackend, tool: &str, arguments: Value) -> Value {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": { "name": tool, "arguments": arguments }
    });
    let (status, _, body) = backend.dispatch_http("POST", "/api/mcp", request.to_string().as_bytes());
    assert_eq!(
        status, 200,
        "POST /api/mcp ({tool}) must answer 200 JSON-RPC, got {status}"
    );
    let response: Value = serde_json::from_slice(&body).expect("/api/mcp must return JSON");
    assert!(
        response.get("error").is_none(),
        "{tool} returned a JSON-RPC error: {response}"
    );
    response["result"].clone()
}

/// Asserts a tool result is a real success (not a mock, not an explicit refusal).
fn assert_supported(result: &Value, tool: &str) {
    assert_eq!(
        result["supported"], true,
        "{tool} must return a real result in the OCCT-mode build, got: {result}"
    );
    assert_eq!(result["status"], "ok", "{tool} status: {result}");
    assert_ne!(result["source"], "mock", "{tool} must not be mock-derived: {result}");
}

#[cfg(feature = "occt")]
#[test]
fn default_build_manifold_step_for_fillet() {
    let _serial = app_lock();
    let backend = LiveAppBackend::new();
    let evaluation = evaluate(&backend, FILLET_SOURCE);
    assert_eq!(
        evaluation["snapshots"].as_array().map(Vec::len),
        Some(2),
        "box + fillet must yield two constructive snapshots: {evaluation}"
    );

    // D-023: the fillet step's snapshot must already say it is a true B-Rep, not a faceted body.
    let fillet_snapshot = &evaluation["snapshots"][1];
    let honesty = &fillet_snapshot["representation_honesty"];
    assert_eq!(
        honesty["representation"], "MANIFOLD_SOLID_BREP",
        "the default build's fillet snapshot must declare the true B-Rep representation, got: {honesty}"
    );
    assert_eq!(honesty["degraded"], false, "a clean fillet is not degraded: {honesty}");

    // The export goes through the trait's `write_step` on the OCCT-owned handle (contract D16 #19).
    let (status, _, body) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"DefaultBuildFillet"}"#);
    assert_eq!(
        status,
        200,
        "POST /api/export/stp failed: {}",
        String::from_utf8_lossy(&body)
    );
    let step_text = String::from_utf8_lossy(&body);
    assert!(!step_text.is_empty(), "the STEP export must not be empty");
    assert!(
        step_text.contains("MANIFOLD_SOLID_BREP"),
        "the default build must export a true MANIFOLD_SOLID_BREP, got the first 400 bytes: {:?}",
        &step_text[..step_text.len().min(400)]
    );
    assert!(
        step_text.contains("ADVANCED_FACE"),
        "a true B-Rep STEP must contain ADVANCED_FACE entities, got the first 400 bytes: {:?}",
        &step_text[..step_text.len().min(400)]
    );
    assert!(
        !step_text.contains("FACETED_BREP"),
        "register M18: the default build must NOT export the analytic faceted approximation, got the \
         first 400 bytes: {:?}",
        &step_text[..step_text.len().min(400)]
    );
    println!(
        "[WP-K5] default build: POST /api/export/stp -> 200 ({} bytes, MANIFOLD_SOLID_BREP + ADVANCED_FACE)",
        body.len()
    );
}

/// OCCT-mode only: the analytic-only channels are exercised through the OCCT-mode workspace
/// kernel (the default product build). The analytic (`--no-default-features`) build has its own
/// direct analytic path, so this criterion only speaks about the OCCT-mode build.
#[cfg(feature = "occt")]
#[test]
fn six_channels_available_in_occt_mode() {
    let _serial = app_lock();
    let backend = LiveAppBackend::new();
    evaluate(&backend, BOX_SOURCE);

    // The fixture must really be analytic-owned for the analytic channels to have an input; the
    // OCCT-mode build keeps `box` on the analytic backend (contract D16 #1).
    #[cfg(feature = "occt")]
    {
        let server = backend.mcp.lock().expect("MCP state lock");
        let handle = server
            .state
            .last_final_handle
            .expect("a successful evaluation must produce a final handle");
        assert_eq!(
            server.state.kernel.backend_of(handle),
            Some(aether_kernel::auto_kernel::BackendKind::Analytic),
            "the box fixture must stay analytic-owned"
        );
    }

    // ---- channel 1: IGES (analytic type-190/192 records) --------------------------------
    let (igs_status, _, igs_body) = backend.dispatch_http("POST", "/api/export/igs", b"{}");
    assert_eq!(
        igs_status,
        200,
        "IGES must be available in the OCCT-mode build for an analytic-owned handle: {}",
        String::from_utf8_lossy(&igs_body)
    );
    let iges = String::from_utf8_lossy(&igs_body);
    assert!(!iges.is_empty(), "IGES export must not be empty");
    assert!(
        iges.contains("T0000001"),
        "a terminated IGES file ends with its S/G/D/P terminator record; got {} bytes",
        iges.len()
    );
    assert!(iges.contains("190"), "a box's planes are IGES type-190 surfaces");

    // ---- channel 2: HLR (SVG + DXF + top-view DXF) --------------------------------------
    let (svg_status, svg_ct, svg_body) = backend.dispatch_http("POST", "/api/export/hlr_svg", b"{}");
    assert_eq!(svg_status, 200, "HLR SVG: {}", String::from_utf8_lossy(&svg_body));
    assert_eq!(svg_ct, "image/svg+xml");
    let svg = String::from_utf8_lossy(&svg_body);
    assert!(svg.contains("<svg"), "HLR SVG must contain an <svg> root");
    let (hlr_dxf_status, _, hlr_dxf_body) = backend.dispatch_http("POST", "/api/export/hlr_dxf", b"{}");
    assert_eq!(
        hlr_dxf_status,
        200,
        "HLR DXF: {}",
        String::from_utf8_lossy(&hlr_dxf_body)
    );
    assert!(
        String::from_utf8_lossy(&hlr_dxf_body).contains("ENTITIES"),
        "HLR DXF must contain an ENTITIES section"
    );

    // ---- channel 3: planar section cut ---------------------------------------------------
    let section = call_tool(&backend, "aether_render_section_cut", json!({ "section_z_mm": 25.0 }));
    assert_supported(&section, "aether_render_section_cut");
    assert_eq!(
        section["contour_count"], 1,
        "a mid-height section of a box is one rectangle contour: {section}"
    );
    let area = section["area_mm2"].as_f64().expect("section area");
    assert!(
        (area - 8000.0).abs() < 1e-6,
        "the 100 x 80 box's section at z = 25 is exactly 8000 mm^2, got {area}"
    );

    // ---- channel 4: G0-G2 continuity -----------------------------------------------------
    let continuity = call_tool(&backend, "aether_evaluate_surface_continuity", json!({}));
    assert_supported(&continuity, "aether_evaluate_surface_continuity");
    let pairs = continuity["analytic"]["pairs_evaluated"].as_u64().unwrap_or(0);
    assert!(
        pairs >= 12,
        "a box has 12 face-pairs to evaluate for continuity, got {pairs}: {continuity}"
    );

    // ---- channel 5: curvature (numeric, zebra data) --------------------------------------
    let curvature = call_tool(&backend, "aether_render_zebra_and_curvature", json!({}));
    assert_supported(&curvature, "aether_render_zebra_and_curvature");
    let faces = curvature["analytic_faces"].as_array().map(Vec::len).unwrap_or(0);
    assert_eq!(
        faces, 6,
        "a box exposes 6 analytical faces to the curvature sampler: {curvature}"
    );

    // ---- channel 6: SDF lattice ----------------------------------------------------------
    let sdf = call_tool(
        &backend,
        "aether_optimize_topology_sdf",
        json!({ "cell_size_mm": 12.0 }),
    );
    assert_supported(&sdf, "aether_optimize_topology_sdf");
    let triangles = sdf["triangle_count"].as_u64().unwrap_or(0);
    assert!(
        triangles > 0,
        "the gyroid SDF lattice must produce triangles inside the box envelope: {sdf}"
    );
    println!(
        "[WP-K5] six channels in OCCT mode: IGES {} B / HLR SVG {} B / section area {area} mm^2 / {} continuity pair(s) / {} curvature face(s) / {} SDF triangle(s)",
        iges.len(),
        svg.len(),
        pairs,
        faces,
        triangles
    );
}

/// OCCT-mode only: the fixture must end on an OCCT-owned handle (the fillet is OCCT-first), which
/// only happens when the OCCT backend is compiled in.
///
/// WP-18.2 / M17 converted the *capability*, not the expectation: this function used to pin the
/// explicit 501 / `supported: false` refusals of the OCCT-owned handle. Both channels are now served
/// from the handle's own exact B-Rep (rebuilt from OCCT's STEP payload), so the assertions below ask
/// for the **geometry** instead — a real Type 126/128/144 IGES and a real section with an area and a
/// perimeter inside the solid's bounds. The function name is kept so the test identity does not
/// change; the report records the assertion diff.
#[cfg(feature = "occt")]
#[test]
fn occt_owned_handle_channel_refusal_is_explicit() {
    let _serial = app_lock();
    let backend = LiveAppBackend::new();
    evaluate(&backend, FILLET_SOURCE);

    // The fillet is OCCT-first (contract D16 #11), so the active handle is OCCT-owned. WP-18.2
    // gives that handle an exact drafting B-Rep, so the exact IGES dialect now answers for it.
    let (status, content_type, body) = backend.dispatch_http("POST", "/api/export/igs", b"{}");
    assert_eq!(
        status,
        200,
        "IGES on an OCCT-owned handle must now deliver the exact file, got {status}: {}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(content_type, "text/plain", "IGES is a text channel");
    let iges = String::from_utf8(body.clone()).expect("IGES 5.3 is ASCII");
    assert!(!iges.is_empty(), "an empty 200 would be the silent failure S01 forbids");
    let mut types = Vec::new();
    let mut first_of_pair = true;
    for line in iges.lines() {
        let is_directory = line.len() >= 73 && line.as_bytes()[72] == b'D';
        if !is_directory {
            continue;
        }
        if first_of_pair {
            if let Ok(code) = line[..8].trim().parse::<usize>() {
                types.push(code);
            }
        }
        first_of_pair = !first_of_pair;
    }
    for required in [126usize, 128, 144] {
        assert!(
            types.contains(&required),
            "the OCCT-handle IGES must carry Type {required} records, got {types:?}"
        );
    }
    // The crate's own reader must accept the file back (the WP-18.2 `igs` acceptance).
    let imported = aether_kernel::iges_import::import_iges_curves(&iges).expect("the IGES must re-parse");
    assert!(
        imported.nurbs_curve_count > 0,
        "the re-parsed IGES must carry real NURBS curves"
    );

    // The section channel runs on the same exact B-Rep: a 100 x 80 box cut at mid height has a
    // 8000 mm^2 rectangular section with a 360 mm perimeter (the R2 fillet is on the top edges, so
    // it does not reach z = 25).
    let section = call_tool(&backend, "aether_render_section_cut", json!({ "section_z_mm": 25.0 }));
    assert_eq!(
        section["supported"], true,
        "the section channel must now serve an OCCT-owned handle: {section}"
    );
    let area = section["area_mm2"].as_f64().expect("section area");
    let perimeter = section["perimeter_mm"].as_f64().expect("section perimeter");
    assert!(
        (area - 8000.0).abs() < 1e-6,
        "the 100x80 mid-height section is 8000 mm^2, got {area}"
    );
    assert!(
        (perimeter - 360.0).abs() < 1e-6,
        "the 100x80 mid-height section perimeter is 360 mm, got {perimeter}"
    );
    assert!(
        section["contour_count"].as_u64().unwrap_or(0) >= 1,
        "the section must carry at least one contour: {section}"
    );
    println!("[WP-K5] OCCT-owned handle: IGES {types:?}; section area {area} mm^2 / perimeter {perimeter} mm");
}
