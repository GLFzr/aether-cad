//! FOURTH AUDIT PROBE BATCH — isolating the export/placement and pocket-volume anomalies.
//!
//! cargo test -p aether-app --test audit_probe4 -- --nocapture --test-threads=1

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::{AnalyticalSurface, BRepSolid};
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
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
fn census(s: &BRepSolid) -> serde_json::Value {
    let mut m = std::collections::BTreeMap::new();
    for f in &s.faces {
        let k = match f.surface {
            AnalyticalSurface::Plane { .. } => "plane",
            AnalyticalSurface::Cylinder { .. } => "cylinder",
            AnalyticalSurface::Cone { .. } => "cone",
            AnalyticalSurface::Sphere { .. } => "sphere",
            AnalyticalSurface::Torus { .. } => "torus",
            AnalyticalSurface::NurbsPatch => "nurbs",
        };
        *m.entry(k).or_insert(0) += 1;
    }
    json!(m)
}
fn rt(solid: &BRepSolid) -> (String, Option<String>, f64) {
    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(solid);
    match StepPart21Parser::parse_stp_to_solid(&stp) {
        Ok(e) => (stp, None, tessellate_exact_brep_to_solid(&e).volume_mm3),
        Err(e) => (stp, Some(e), f64::NAN),
    }
}

#[test]
fn audit_probe_matrix_4() {
    println!("\n=========== AUDIT PROBE MATRIX 4 (isolation) ===========\n");

    // D1: box minus a translated box (plain rectangular pocket)
    probe("D1_pocket_volume", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let p = k.create_box(30.0, 30.0, 10.0, "pocket").unwrap();
        let pm = k.translate_solid(p, [20.0, 10.0, 40.0], "pm").unwrap();
        let h = k.boolean_op(b, pm, ConstructiveOpKind::BooleanSubtract, "pocket").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 400000.0 - 9000.0;
        let (stp, perr, rtv) = rt(&s.solid);
        (
            if (s.solid.volume_mm3 - analytic).abs() / analytic < 1e-6 { "works" } else { "BROKEN" }.to_string(),
            json!({"reported": s.solid.volume_mm3, "analytic": analytic,
                   "err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "mesh": mesh_volume(&s.solid),
                   "faces": s.solid.faces.len(), "census": census(&s.solid),
                   "has_exact": s.solid.exact_brep.is_some(),
                   "roundtrip_vol": rtv,
                   "roundtrip_err_pct": (rtv - analytic).abs() / analytic * 100.0,
                   "step_manifold": stp.matches("MANIFOLD_SOLID_BREP").count(),
                   "step_faceted": stp.matches("FACETED_BREP").count(),
                   "parse_error": perr}),
            "box minus a translated 30x30x10 box pocket: is a plain rectangular pocket cut exactly?".into(),
        )
    });

    // D2: does a world placement survive a single-part STEP export?
    probe("D2_placement_export", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(10.0, 10.0, 10.0, "b").unwrap();
        let m = k.translate_solid(b, [2500.0, -1300.0, 400.0], "placed").unwrap();
        let s = k.get_solid(m).unwrap();
        // bbox of the solid as the kernel knows it
        let mut mn = [f64::INFINITY; 3];
        let mut mx = [f64::NEG_INFINITY; 3];
        for v in &s.solid.vertices {
            for i in 0..3 {
                mn[i] = mn[i].min(v[i]);
                mx[i] = mx[i].max(v[i]);
            }
        }
        let (stp, perr, _) = rt(&s.solid);
        let has_translation = stp.contains("2500") || stp.contains("2.5E+03") || stp.contains("2.5E+3") || stp.contains("2500.0");
        let has_1300 = stp.contains("1300") || stp.contains("-1.3E+03") || stp.contains("-1300.0");
        (
            if has_translation { "works" } else { "BROKEN" }.to_string(),
            json!({"kernel_bbox_min": mn, "kernel_bbox_max": mx,
                   "step_contains_x2500": has_translation, "step_contains_y_1300": has_1300,
                   "step_bytes": stp.len(), "parse_error": perr,
                   "note": "if the exported file puts the part back at the origin, every assembly \
                            placement must be re-applied by the consumer"}),
            "translate a part to (2500,-1300,400) and export a single-part STEP".into(),
        )
    });

    // D3: two disjoint boxes union (non-touching union)
    probe("D3_disjoint_union", || {
        let k = HybridGeometryKernel::new();
        let a = k.create_box(10.0, 10.0, 10.0, "a").unwrap();
        let b = k.create_box(10.0, 10.0, 10.0, "b").unwrap();
        let bm = k.translate_solid(b, [50.0, 0.0, 0.0], "bm").unwrap();
        let h = k.boolean_op(a, bm, ConstructiveOpKind::BooleanUnion, "u").unwrap();
        let s = k.get_solid(h).unwrap();
        (
            if s.solid.is_watertight && (s.solid.volume_mm3 - 2000.0).abs() < 1.0 { "works-with-caveats" }
            else { "broken" }.to_string(),
            json!({"reported": s.solid.volume_mm3, "expected": 2000.0,
                   "watertight": s.solid.is_watertight, "faces": s.solid.faces.len(),
                   "shells": s.solid.exact_brep.as_ref().map(|e| 1 + e.void_shells.len())}),
            "union of two boxes that do not touch: a single solid cannot represent it in one shell".into(),
        )
    });

    // D4: oblique / wedge tool through a face
    probe("D4_oblique_tool", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        // vertical wedge (triangle prism) cutting a notch at 45 deg
        let tri = [[0.0, 0.0], [20.0, 0.0], [0.0, 20.0]];
        let w = k
            .extrude_polygon(&tri, [50.0, 40.0, -1.0], [0.0, 0.0, 1.0], 52.0, 0.0, "wedge")
            .unwrap();
        let h = k.boolean_op(b, w, ConstructiveOpKind::BooleanSubtract, "notch").unwrap();
        let s = k.get_solid(h).unwrap();
        let notch = 20.0 * 20.0 / 2.0 * 50.0;
        let analytic = 400000.0 - notch;
        let (stp, perr, rtv) = rt(&s.solid);
        (
            if (s.solid.volume_mm3 - analytic).abs() / analytic < 1e-5 { "works" } else { "caveat" }.to_string(),
            json!({"reported": s.solid.volume_mm3, "analytic": analytic,
                   "err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "watertight": s.solid.is_watertight, "faces": s.solid.faces.len(),
                   "census": census(&s.solid), "has_exact": s.solid.exact_brep.is_some(),
                   "roundtrip_vol": rtv, "parse_error": perr,
                   "step_faceted": stp.matches("FACETED_BREP").count()}),
            "subtract a triangular prism (45 deg notch) from a box".into(),
        )
    });

    // D5: fillet on a cylindrical (bore rim) edge
    probe("D5_fillet_on_curved_edge", || {
        use aether_contracts::{SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let before = k.get_solid(h).unwrap().solid.volume_mm3;
        // select the two circular edges on the top face (z = 50)
        let sel = SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::And(vec![
                SemanticPredicateContract::WithinSphere { center: [50.0, 40.0, 50.0], radius_mm: 50.0 },
                SemanticPredicateContract::EdgeConvexity(aether_contracts::EdgeConvexityTag::Concave),
            ]),
        };
        let ids = k.query_selector(h, &sel).unwrap();
        let (hf, warn) = k.apply_fillet(h, &sel, 2.0, "rim_fillet").unwrap();
        let s = k.get_solid(hf).unwrap();
        (
            if ids.is_empty() { "broken" } else { "works-with-caveats" }.to_string(),
            json!({"selected_edges": ids.len(),
                   "vol_before": before, "vol_after": s.solid.volume_mm3,
                   "changed": (before - s.solid.volume_mm3).abs() > 1.0,
                   "warning": warn.as_ref().map(|w| w.reason.clone()),
                   "faces": s.solid.faces.len(), "census": census(&s.solid),
                   "watertight": s.solid.is_watertight}),
            "fillet the concave rim where the bore meets the top face (rolling-ball on a curved edge)".into(),
        )
    });

    // D6: circular pattern of holes through the DSL
    probe("D6_dsl_pattern", || {
        let src = r#"
param n = 8.0;
let flange = cylinder(radius = 60.0mm, height = 10.0mm) |> drill_hole(center = [0.0mm, 0.0mm, 0.0mm], diameter = 40.0mm, depth = 10.0mm);
let bolted = flange |> pattern_circular(center = [0.0mm, 0.0mm, 0.0mm], radius = 45.0mm, count = n, hole_diam = 6.0mm);
"#;
        use aether_lang::parser::parse_aether_module;
        match parse_aether_module(src) {
            Ok(m) => {
                let mut ev = aether_lang::evaluator::IncrementalDagEvaluator::new();
                let kernel = HybridGeometryKernel::new();
                let t = Instant::now();
                let rep = ev.evaluate(&m, &kernel);
                let dt = t.elapsed().as_secs_f64();
                match rep {
                    Ok(r) => {
                        let (vol, wt) = r
                            .final_handle
                            .and_then(|h| kernel.get_solid(h).ok())
                            .map(|s| (s.solid.volume_mm3, s.solid.is_watertight))
                            .unwrap_or((f64::NAN, false));
                        (
                            "measured".to_string(),
                            json!({"elapsed_s": dt, "steps": r.snapshots.len(),
                                   "kernel_calls": r.kernel_calls, "vol": vol, "watertight": wt}),
                            "DSL circular bolt pattern: 8 holes on a PCD".into(),
                        )
                    }
                    Err(e) => ("broken".to_string(), json!({"eval_error": e}), "pattern eval".into()),
                }
            }
            Err(d) => ("broken".to_string(), json!({"parse_error": d.message}), "pattern parse".into()),
        }
    });

    // D7: sphere/cone/torus primitives via the public trait
    probe("D7_missing_primitives", || {
        // There is no create_sphere / create_cone / create_torus on the trait; the closest
        // is revolve_profile. Check what a partial revolve (90 deg) produces.
        let k = HybridGeometryKernel::new();
        let prof = vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];
        let h = k.revolve_profile(&prof, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0, "quarter").unwrap();
        let s = k.get_solid(h).unwrap();
        (
            "measured".to_string(),
            json!({"quarter_revolve_vol": s.solid.volume_mm3,
                   "analytic_quarter_of_cylinder": std::f64::consts::PI * 400.0 * 20.0 / 4.0,
                   "watertight": s.solid.is_watertight, "census": census(&s.solid),
                   "note": "no sphere/cone/torus primitive exists on GeometryKernelTrait; partial revolve is the only route"}),
            "can a user make a sphere, cone or torus? (there is no such primitive in the trait)".into(),
        )
    });
}
