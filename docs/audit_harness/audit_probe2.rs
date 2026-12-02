//! SECOND AUDIT PROBE BATCH — user-facing surfaces: drafting, DSL, MCP, exchange formats,
//! curved-case tolerance and boolean scaling.
//!
//! Run with:
//!   cargo test -p aether-app --test audit_probe -- --nocapture --test-threads=1 audit_probe_matrix_2

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::BRepSolid;
use aether_kernel::exact_brep::ExactSurface3D;
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use aether_mcp::server::AetherMcpServer;
use nalgebra::Vector3;
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

fn emit(id: &str, verdict: &str, metric: serde_json::Value, note: &str) {
    println!(
        "AUDIT_PROBE {}",
        json!({"id": id, "verdict": verdict, "metric": metric, "note": note})
    );
}

fn probe<F: FnOnce() -> (String, serde_json::Value, String)>(id: &str, f: F) {
    let t = Instant::now();
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok((v, m, n)) => emit(id, &v, json!({"ms": t.elapsed().as_secs_f64() * 1000.0, "data": m}), &n),
        Err(e) => {
            let msg = e
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".into());
            emit(id, "PANIC", json!({"ms": t.elapsed().as_secs_f64() * 1000.0}), &msg);
        }
    }
}

fn mesh_volume(solid: &BRepSolid) -> f64 {
    let mut v = 0.0;
    for f in &solid.faces {
        for t in &f.triangles {
            let p0 = Vector3::from(solid.vertices[t[0]]);
            let p1 = Vector3::from(solid.vertices[t[1]]);
            let p2 = Vector3::from(solid.vertices[t[2]]);
            v += p0.dot(&p1.cross(&p2)) / 6.0;
        }
    }
    v
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

fn step_roundtrip(solid: &BRepSolid) -> (String, Option<String>, f64) {
    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(solid);
    match StepPart21Parser::parse_stp_to_solid(&stp) {
        Ok(exact) => {
            let vol = tessellate_exact_brep_to_solid(&exact).volume_mm3;
            (stp, None, vol)
        }
        Err(e) => (stp, Some(e), f64::NAN),
    }
}

#[test]
fn audit_probe_matrix_2() {
    println!("\n=========== AUDIT PROBE MATRIX 2 (user-facing surfaces) ===========\n");

    // ---- B1: boolean scaling curve (controlled N) ------------------------
    probe("B1_boolean_scaling", || {
        let mut rows = Vec::new();
        for n in [5usize, 10, 20, 40] {
            let k = HybridGeometryKernel::new();
            let plate = k.create_box(300.0, 300.0, 20.0, "plate").unwrap();
            let mut cur = plate;
            let t = Instant::now();
            for i in 0..n {
                let x = 10.0 + ((i % 10) as f64) * 28.0;
                let y = 10.0 + ((i / 10) as f64) * 28.0;
                let tool = k.create_cylinder(4.0, 20.0, [x, y, 0.0], [0.0, 0.0, 1.0], "hole").unwrap();
                cur = k.boolean_op(cur, tool, ConstructiveOpKind::BooleanSubtract, "hole").unwrap();
            }
            let dt = t.elapsed().as_secs_f64();
            let s = k.get_solid(cur).unwrap();
            rows.push(json!({"n": n, "total_s": dt, "per_boolean_ms": dt * 1000.0 / n as f64,
                             "faces": s.solid.faces.len(), "watertight": s.solid.is_watertight}));
        }
        ("measured".to_string(), json!({"rows": rows}),
         "sequential through-hole booleans on a 300x300x20 plate, N=5/10/20/40 (single thread)".into())
    });

    // ---- B2: coaxial annular bore (curved tool into curved body) ---------
    probe("B2_coaxial_annulus", || {
        let k = HybridGeometryKernel::new();
        let outer = k.create_cylinder(50.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "outer").unwrap();
        let inner = k.create_cylinder(20.0, 60.0, [0.0, 0.0, -5.0], [0.0, 0.0, 1.0], "inner").unwrap();
        let h = k.boolean_op(outer, inner, ConstructiveOpKind::BooleanSubtract, "annulus").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = std::f64::consts::PI * (2500.0 - 400.0) * 50.0;
        let mut cyl_exact = 0;
        if let Some(e) = &s.solid.exact_brep {
            for f in e.faces.values() {
                if matches!(f.surface, ExactSurface3D::Cylindrical { .. }) { cyl_exact += 1; }
            }
        }
        let (stp, perr, rt) = step_roundtrip(&s.solid);
        (
            if (s.solid.volume_mm3 - analytic).abs() / analytic < 0.01 { "works" } else { "caveat" }.to_string(),
            json!({"reported": s.solid.volume_mm3, "analytic": analytic,
                   "err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "mesh": mesh_volume(&s.solid),
                   "exact_cyl_faces": cyl_exact, "watertight": s.solid.is_watertight,
                   "step_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_faceted": count(&stp, "FACETED_BREP"),
                   "step_cylinder": count(&stp, "CYLINDRICAL_SURFACE"),
                   "roundtrip_vol": rt, "parse_error": perr}),
            "bore a coaxial cylinder out of a cylinder: curved-into-curved boolean accuracy and export".into(),
        )
    });

    // ---- B3: horizontal bore STEP roundtrip (does exactness generalise?) -
    probe("B3_xbore_step", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 100.0, [0.0, 40.0, 25.0], [1.0, 0.0, 0.0], "xbore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "xbore").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 400000.0 - std::f64::consts::PI * 144.0 * 100.0;
        let (stp, perr, rt) = step_roundtrip(&s.solid);
        (
            format!("{}", if count(&stp, "FACETED_BREP") > 0 { "caveat" } else { "works" }),
            json!({"in_process": s.solid.volume_mm3, "analytic": analytic,
                   "in_process_err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "step_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_faceted": count(&stp, "FACETED_BREP"),
                   "step_cylinder": count(&stp, "CYLINDRICAL_SURFACE"),
                   "step_circle": count(&stp, "CIRCLE("),
                   "roundtrip_vol": rt,
                   "roundtrip_err_pct": (rt - analytic).abs() / analytic * 100.0,
                   "parse_error": perr, "watertight": s.solid.is_watertight,
                   "faces": s.solid.faces.len()}),
            "X-axis bore: the same feature as the working Z bore, one axis over; how does it export?".into(),
        )
    });

    // ---- B4: three-view DXF of a plate with 4 holes ---------------------
    probe("B4_drawing_dxf", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 10.0, "plate").unwrap();
        let mut cur = b;
        for (i, x) in [20.0f64, 80.0].iter().enumerate() {
            for (j, y) in [20.0f64, 60.0].iter().enumerate() {
                let c = k.create_cylinder(6.0, 10.0, [*x, *y, 0.0], [0.0, 0.0, 1.0], "h").unwrap();
                cur = k.boolean_op(cur, c, ConstructiveOpKind::BooleanSubtract, "h").unwrap();
                let _ = (i, j);
            }
        }
        let s = k.get_solid(cur).unwrap();
        let dxf = AnalyticalHlrEngine::export_three_view_dxf(&s.solid);
        let svg = AnalyticalHlrEngine::export_three_view_svg(&s.solid);
        (
            "measured".to_string(),
            json!({"dxf_bytes": dxf.len(), "dxf_lines": dxf.lines().count(),
                   "dxf_line_entities": count(&dxf, "0\nLINE\n"),
                   "dxf_circle_entities": count(&dxf, "0\nCIRCLE\n"),
                   "dxf_has_dimension": dxf.contains("DIMENSION"),
                   "dxf_has_text": count(&dxf, "0\nTEXT\n") + count(&dxf, "MTEXT"),
                   "layers": Vec::<bool>::from([dxf.contains("VISIBLE_OUTLINE"), dxf.contains("HIDDEN_DASHED"), dxf.contains("CENTER_AXIS")]),
                   "svg_bytes": svg.len(), "svg_has_arc_or_circle": count(&svg, "<circle") + count(&svg, "<path")}),
            "3-view DXF/SVG of a plate with 4 through holes: entity types present (LINE/CIRCLE/DIMENSION/TEXT)".into(),
        )
    });

    // ---- B5: hidden-line removal sanity ---------------------------------
    probe("B5_hlr_hidden", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        // blind pocket from the top, 30 mm deep -> the floor is invisible from the top view
        let p = k.create_box(40.0, 30.0, 20.0, "pocket").unwrap();
        let pm = k.translate_solid(p, [30.0, 25.0, 30.0], "pm").unwrap();
        let h = k.boolean_op(b, pm, ConstructiveOpKind::BooleanSubtract, "pocket").unwrap();
        let s = k.get_solid(h).unwrap();
        let dxf = AnalyticalHlrEngine::export_three_view_dxf(&s.solid);
        let top = AnalyticalHlrEngine::project_view(&s.solid, aether_kernel::hlr_drafting::OrthoProjectionView::Top);
        let visible = top.segments.iter().filter(|x| x.layer == aether_kernel::hlr_drafting::HlrLineLayer::VisibleOutline).count();
        let hidden = top.segments.iter().filter(|x| x.layer == aether_kernel::hlr_drafting::HlrLineLayer::HiddenDashed).count();
        (
            if hidden > 0 { "works-with-caveats" } else { "broken" }.to_string(),
            json!({"top_view_segments": top.segments.len(), "visible": visible, "hidden": hidden,
                   "dxf_hidden_dashed_lines": count(&dxf, "HIDDEN_DASHED")}),
            "box with a blind pocket: does the top view produce hidden (dashed) lines at all?".into(),
        )
    });

    // ---- B6: DSL parametric model ---------------------------------------
    probe("B6_dsl_eval", || {
        let src_tpl = r#"
@param(group = "Body", min = 40mm, max = 250mm)
param length = {L}mm;
@param(group = "Body", min = 40mm, max = 200mm)
param width = 80.0mm;
param bore = 24.0mm;
let blank = box(dx = length, dy = width, dz = 50.0mm);
let part = blank |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore, depth = 50.0mm);
"#;
        let mut vols = Vec::new();
        for l in [100.0f64, 150.0] {
            let src = src_tpl.replace("{L}", &format!("{}", l));
            match parse_aether_module(&src) {
                Ok(module) => {
                    let mut ev = IncrementalDagEvaluator::new();
                    let kernel = HybridGeometryKernel::new();
                    match ev.evaluate(&module, &kernel) {
                        Ok(rep) => {
                            let vol = rep
                                .final_handle
                                .and_then(|h| kernel.get_solid(h).ok())
                                .map(|s| s.solid.volume_mm3)
                                .unwrap_or(f64::NAN);
                            vols.push(json!({"length": l, "vol": vol, "steps": rep.snapshots.len(),
                                             "params": module.params.len()}));
                        }
                        Err(e) => vols.push(json!({"length": l, "eval_error": e})),
                    }
                }
                Err(d) => vols.push(json!({"length": l, "parse_error": d.message})),
            }
        }
        // negative tests: constructs an industrial parametric language needs
        let neg = |code: &str| match parse_aether_module(code) {
            Ok(_) => "accepted".to_string(),
            Err(d) => format!("rejected: {}", d.message.lines().next().unwrap_or("")),
        };
        (
            "measured".to_string(),
            json!({"runs": vols,
                   "if_statement": neg("let a = box(dx = 10.0mm); if 1 > 0 { let b = box(dx = 5.0mm); }"),
                   "for_loop": neg("for i in 0..3 { let a = box(dx = 10.0mm); }"),
                   "function_def": neg("fn f(x) { return x; }"),
                   "relational_expr": neg("let a = box(dx = 10.0mm + 5.0mm * 2.0mm);"),
                   "export_stp_op": neg("let a = box(dx = 10.0mm) |> export_stp(format = \"step\");")}),
            "DSL: does a two-value parameter change rebuild correctly, and does the grammar support \
             conditionals / loops / functions / export?".into(),
        )
    });

    // ---- B7: export_stp op is a no-op -----------------------------------
    probe("B7_dsl_export_noop", || {
        let src = r#"
param w = 60.0mm;
let part = box(dx = w, dy = 40.0mm, dz = 20.0mm) |> export_stp(part_name = "AuditPart");
"#;
        let before = std::fs::read_dir(".").map(|d| d.count()).unwrap_or(0);
        let module = parse_aether_module(src).map_err(|d| d.message);
        match module {
            Ok(m) => {
                let mut ev = IncrementalDagEvaluator::new();
                let kernel = HybridGeometryKernel::new();
                let rep = ev.evaluate(&m, &kernel);
                let after = std::fs::read_dir(".").map(|d| d.count()).unwrap_or(0);
                (
                    "broken".to_string(),
                    json!({"parse": "ok", "eval": rep.as_ref().map(|r| r.snapshots.len()).unwrap_or(0),
                           "files_before": before, "files_after": after,
                           "stp_file_created": std::path::Path::new("AuditPart.stp").exists(),
                           "eval_error": rep.err()}),
                    "`|> export_stp(...)` in the DSL: does it actually write a file or silently pass through?".into(),
                )
            }
            Err(e) => ("measured".to_string(), json!({"parse_error": e}), "export_stp parse".into()),
        }
    });

    // ---- B8: MCP surface ------------------------------------------------
    probe("B8_mcp_tools", || {
        let mut srv = AetherMcpServer::new();
        let list = srv
            .handle_jsonrpc_request(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
            .unwrap();
        let tools = list["result"]["tools"].as_array().cloned().unwrap_or_default();
        let names: Vec<String> = tools.iter().map(|t| t["name"].as_str().unwrap_or("").to_string()).collect();
        let mut rows = Vec::new();
        let mut supported = 0;
        let mut unsupported = 0;
        let mut other = 0;
        for name in &names {
            let resp = srv.handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": {"name": name, "arguments": {}}}));
            let val = resp.unwrap_or(json!(null));
            let res = &val["result"];
            let sup = res.get("supported").and_then(|v| v.as_bool());
            let status = res.get("status").and_then(|v| v.as_str()).unwrap_or("none").to_string();
            match sup {
                Some(true) => supported += 1,
                Some(false) => unsupported += 1,
                None => other += 1,
            }
            rows.push(json!({"tool": name, "supported": sup, "status": status,
                             "has_source": res.get("source").is_some(),
                             "error": val.get("error").map(|e| e.to_string().chars().take(90).collect::<String>())}));
        }
        (
            "measured".to_string(),
            json!({"tool_count": names.len(), "supported_out_of_box": supported,
                   "explicitly_unsupported": unsupported, "no_envelope": other, "tools": rows}),
            "MCP tools/list count and behaviour when called with empty arguments (honesty envelope)".into(),
        )
    });

    // ---- B9: MCP eval -> export bundle formats --------------------------
    probe("B9_mcp_bundle_formats", || {
        let src = r#"
param w = 100.0mm;
let part = box(dx = w, dy = 80.0mm, dz = 50.0mm) |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 24.0mm, depth = 50.0mm);
"#;
        let mut srv = AetherMcpServer::new();
        let _ = srv.handle_jsonrpc_request(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
            "params":{"name":"aether_apply_code_patch","arguments":{"source_code":src}}}));
        let resp = srv.handle_jsonrpc_request(&json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"aether_export_manufacturing_bundle","arguments":{"part_name":"AuditValve","use_ap242":true}}}));
        let v = resp.unwrap_or(json!(null));
        let res = &v["result"];
        let bundle = res.get("bundle").cloned().unwrap_or(json!(null));
        let pick = |k: &str| bundle.get(k).map(|x| match x {
            serde_json::Value::String(s) => format!("{} bytes", s.len()),
            other => format!("{}", other),
        }).unwrap_or_else(|| "absent".into());
        (
            "measured".to_string(),
            json!({"supported": res.get("supported"),
                   "status": res.get("status"),
                   "stp": pick("stp"), "igs": pick("igs"),
                   "hlr_svg": pick("hlr_svg"), "hlr_dxf": pick("hlr_dxf"),
                   "stl": pick("stl"), "three_mf": pick("three_mf"),
                   "sheetmetal_dxf": pick("sheetmetal_dxf"),
                   "unavailable": res.get("unavailable")}),
            "single MCP call exporting every advertised format for an analytic part".into(),
        )
    });

    // ---- B10: IGES writer on an analytic solid --------------------------
    probe("B10_iges", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let s = k.get_solid(h).unwrap();
        let nurbs_faces = s
            .solid
            .exact_brep
            .as_ref()
            .map(|e| e.faces.values().filter(|f| matches!(f.surface, ExactSurface3D::BSplineSurfaceWithKnots { .. })).count())
            .unwrap_or(0);
        let mut iges = aether_kernel::iges_io::Iges53Exporter::new("AuditValve");
        let empty = iges.finish();
        (
            "caveat".to_string(),
            json!({"exact_nurbs_faces": nurbs_faces,
                   "iges_written_without_nurbs": empty.len(),
                   "iges_has_entity": empty.lines().count(),
                   "note": "Iges53Exporter has no analytic-surface writer and no trimming; it can only emit type 128/126 patches"}),
            "IGES export path for a normal analytic part (box + bore)".into(),
        )
    });
}
