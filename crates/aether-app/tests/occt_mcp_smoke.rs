#![cfg(feature = "occt")]
//! T5.5 end-to-end smoke test: the MCP workspace really drives the OCCT-aware `AutoKernel`.
//!
//! This is the takeover gate demanded by `PLAN_REVIEW_2.md` S1. Before T5.5 the workspace kernel
//! was a concrete `HybridGeometryKernel` and every MCP tool/export took the analytic `BRepSolid`
//! directly, so `AutoKernel` could have been delivered and never used by any product path. The
//! test below goes through the **real product entry points** only — `/api/evaluate` ->
//! `/api/snapshot/1/binary` -> `/api/export/stp` — and proves three things:
//!
//! 1. the final handle of a pipeline with a true fillet is **OCCT-owned** (`AutoKernel::backend_of`
//!    is a diagnostic accessor, contract D10: callers must not branch on it to build geometry);
//! 2. the mesh snapshot channel (`solid_mesh`) is non-empty for that OCCT-owned handle;
//! 3. the STEP export goes through the trait's `write_step` (contract D16 #19) and is a real
//!    `MANIFOLD_SOLID_BREP`, not a faceted approximation.
//!
//! The second test pins the explicit-refusal side: analytic-only export channels (IGES / HLR)
//! cannot be produced from an `AutoKernel` handle because `AutoKernel` keeps the analytic table
//! private (contract D10). They must surface as an explicit error with the kernel's reason, never
//! as an empty 200 response.

use aether_app::commands::BinaryMeshPacketHeader;
use aether_app::server::LiveAppBackend;
use aether_kernel::auto_kernel::BackendKind;
use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard};

/// Serialises the two smoke tests inside this binary.
///
/// OCCT's process-global initialisation is not safe to run from two threads at once: with the
/// default multi-threaded test harness the two tests below raced and the process aborted with
/// `STATUS_HEAP_CORRUPTION` (0xc0000374). The product kernel is a single-threaded component, so
/// the smoke tests take this lock instead of running OCCT concurrently.
static OCCT_SMOKE_LOCK: Mutex<()> = Mutex::new(());

fn occt_smoke_lock() -> MutexGuard<'static, ()> {
    OCCT_SMOKE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `box` + a true rolling-ball fillet. The fillet is OCCT-first (contract D16 #11), so the final
/// handle is owned by the OCCT backend; box alone would stay analytic-owned.
const FILLET_SOURCE: &str = r#"
let body = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 2.0mm);
"#;

/// Independent upper bound on the volume removed by the four fillets.
///
/// `axis_max(+Z)` selects the four top-face edges (2 x 100 mm and 2 x 80 mm), and each isolated
/// quarter-round removes `L * (r^2 - pi*r^2/4)`. The fillets meet at the four top corners, where
/// they overlap, so the real removal is **strictly below** this independent sum — that inequality
/// is the physical invariant asserted below, not a "measured == expected" value.
/// Derived from the same formula as `aether-kernel-occt/tests/fatal_defects.rs`; the measured
/// value is recorded in `docs/evidence/T5.5.log`.
const INDEPENDENT_REMOVAL_MM3: f64 =
    2.0 * 100.0 * (4.0 - std::f64::consts::PI) + 2.0 * 80.0 * (4.0 - std::f64::consts::PI);
/// `100 x 80 x 50` box volume.
const BOX_VOLUME_MM3: f64 = 400_000.0;

#[test]
fn occt_workspace_routes_snapshot_and_step_export_through_the_autokernel() {
    let _serial = occt_smoke_lock();
    let backend = LiveAppBackend::new();

    // 1) Evaluate through the same HTTP endpoint the workbench uses.
    let (eval_status, _, eval_body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        json!({ "source_code": FILLET_SOURCE }).to_string().as_bytes(),
    );
    assert_eq!(
        eval_status,
        200,
        "/api/evaluate failed: {}",
        String::from_utf8_lossy(&eval_body)
    );
    let evaluation: Value = serde_json::from_slice(&eval_body).expect("/api/evaluate must return JSON");
    let snapshots = evaluation["snapshots"].as_array().expect("snapshots array");
    assert_eq!(
        snapshots.len(),
        2,
        "box + fillet must yield two constructive snapshots: {evaluation}"
    );
    assert!(
        !snapshots[1]["main_solid_mesh"]["positions"]
            .as_array()
            .expect("main_solid_mesh.positions array")
            .is_empty(),
        "the fillet snapshot must carry a real mesh, got: {}",
        snapshots[1]["main_solid_mesh"]
    );

    // 2) The final handle must be owned by the OCCT backend: that is the T5.5 takeover.
    let (handle, final_backend) = {
        let server = backend.mcp.lock().expect("MCP state lock");
        let handle = server
            .state
            .last_final_handle
            .expect("a successful evaluation must produce a final handle");
        (handle, server.state.kernel.backend_of(handle))
    };
    assert_eq!(
        final_backend,
        Some(BackendKind::Occt),
        "the workspace kernel must route the true fillet to OCCT (contract D16 #11); handle {handle} \
         belonged to {final_backend:?}"
    );

    // 3) The zero-copy snapshot channel must carry the OCCT tessellation, not an empty packet.
    let (bin_status, bin_ct, bin_body) = backend.dispatch_http("GET", "/api/snapshot/1/binary", b"");
    assert_eq!(bin_status, 200, "GET /api/snapshot/1/binary failed");
    assert_eq!(bin_ct, "application/octet-stream");
    assert!(
        bin_body.len() >= std::mem::size_of::<BinaryMeshPacketHeader>(),
        "binary packet must at least contain its 64-byte header, got {} bytes",
        bin_body.len()
    );
    let header: &BinaryMeshPacketHeader = bytemuck::from_bytes(&bin_body[0..64]);
    assert_eq!(header.magic, 0x41455448, "binary packet magic");
    assert_eq!(header.step_index, 1, "the fillet is step 1");
    assert!(
        header.vertex_count > 0,
        "the OCCT mesh channel must be non-empty: {header:?}"
    );
    assert!(
        header.triangle_count > 0,
        "the OCCT mesh channel must carry triangles: {header:?}"
    );
    println!(
        "[T5.5] GET /api/snapshot/1/binary -> 200 ({bin_ct}, {} bytes, {} vertices, {} triangles)",
        bin_body.len(),
        header.vertex_count,
        header.triangle_count
    );

    // 4) STEP export through the trait's write_step; OCCT is the export authority (D16 #19).
    let (stp_status, _, stp_body) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"SmokeFillet"}"#);
    assert_eq!(
        stp_status,
        200,
        "POST /api/export/stp failed: {}",
        String::from_utf8_lossy(&stp_body)
    );
    let step_text = String::from_utf8_lossy(&stp_body);
    assert!(!step_text.is_empty(), "STEP export must not be empty");
    assert!(
        step_text.contains("MANIFOLD_SOLID_BREP"),
        "OCCT STEP export must contain MANIFOLD_SOLID_BREP (first 400 bytes: {:?})",
        &step_text[..step_text.len().min(400)]
    );
    assert!(
        !step_text.contains("FACETED_BREP"),
        "a true OCCT fillet must not be exported as a faceted B-Rep"
    );
    println!("[T5.5] POST /api/export/stp -> 200 ({} bytes)", stp_body.len());

    // 5) Independent invariant: the true fillet removed material, and the removed volume is
    //    bounded above by the sum of four isolated quarter-prisms (corner overlap can only lower
    //    it). This catches both a silent no-op (removed == 0) and a grossly wrong rounding.
    let volume_after = snapshots[1]["volume_after_mm3"]
        .as_f64()
        .expect("volume_after_mm3 number");
    let removed = BOX_VOLUME_MM3 - volume_after;
    assert!(
        removed > 0.5 * INDEPENDENT_REMOVAL_MM3,
        "the fillet must remove at least half of the independent quarter-prism volume \
         ({INDEPENDENT_REMOVAL_MM3:.6} mm3), removed {removed:.6} mm3 (volume_after {volume_after:.6})"
    );
    assert!(
        removed <= INDEPENDENT_REMOVAL_MM3 + 1.0e-6,
        "corner overlaps can only reduce the removed volume; removed {removed:.6} mm3 > independent \
         upper bound {INDEPENDENT_REMOVAL_MM3:.6} mm3"
    );
    println!(
        "[T5.5] filleted volume = {volume_after:.9} mm3 (removed {removed:.9} mm3; independent \
         quarter-prism upper bound {INDEPENDENT_REMOVAL_MM3:.9} mm3)"
    );
}

#[test]
fn occt_mode_reports_analytic_only_export_channels_as_explicit_errors() {
    let _serial = occt_smoke_lock();
    let backend = LiveAppBackend::new();
    let (eval_status, _, eval_body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        json!({ "source_code": FILLET_SOURCE }).to_string().as_bytes(),
    );
    assert_eq!(eval_status, 200, "{}", String::from_utf8_lossy(&eval_body));

    // WP-18.2 / M17 (chartered capability release, **not** a relaxed expectation): HLR and IGES no
    // longer need an *analytic* B-Rep for an OCCT-owned handle. The handle's own exact B-Rep is
    // rebuilt from OCCT's STEP payload and the channels run on it, so the endpoints must now deliver
    // real geometry. The assertions below are stricter than the old 501 check: each channel has to
    // carry the exact entities the claim is about (SVG curves, DXF curve entities, IGES 126/128/144).
    for export_kind in ["hlr_svg", "hlr_dxf", "igs"] {
        let path = format!("/api/export/{export_kind}");
        let (status, content_type, body) = backend.dispatch_http("POST", &path, b"{}");
        assert_eq!(
            status,
            200,
            "POST {path} must now deliver the exact channel, got {status}: {}",
            String::from_utf8_lossy(&body)
        );
        assert!(
            !body.is_empty(),
            "POST {path} must carry bytes; an empty 200 would be the silent failure S01 forbids"
        );
        let text = String::from_utf8(body.clone()).expect("both channels are ASCII text");
        match export_kind {
            "hlr_svg" => {
                assert_eq!(content_type, "image/svg+xml", "POST {path}");
                assert!(text.contains("<svg"), "the HLR export must be SVG: {path}");
                // A true curved projection, not a straight-line approximation: the filleted body's
                // arcs/bore appear as conic elements or SVG `A` commands.
                let curved =
                    text.matches("<circle").count() + text.matches("<ellipse").count() + text.matches(" A").count();
                assert!(
                    curved > 0,
                    "the HLR SVG must contain real curved geometry (<circle>/<ellipse>/A command), got none"
                );
            }
            "hlr_dxf" => {
                assert_eq!(content_type, "text/plain", "POST {path}");
                assert!(text.contains("SECTION"), "the HLR export must be a DXF: {path}");
                let curved = text.matches("\nCIRCLE\n").count()
                    + text.matches("\nELLIPSE\n").count()
                    + text.matches("\nARC\n").count();
                assert!(
                    curved > 0,
                    "the HLR DXF must carry real CIRCLE/ELLIPSE/ARC entities, got none"
                );
            }
            _ => {
                assert_eq!(content_type, "text/plain", "POST {path}");
                assert!(
                    text.starts_with("ISO-10303-21;") || text.contains("IGES"),
                    "not an IGES file"
                );
                // The exact dialect: type 126 curves, 128 surfaces and 144 trims, read from the
                // directory-entry records themselves (not from a count the exporter told us).
                let mut types = Vec::new();
                let mut first_of_pair = true;
                for line in text.lines() {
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
            }
        }
        println!("[T5.5] POST {path} -> 200 ({} bytes)", body.len());
    }
}
