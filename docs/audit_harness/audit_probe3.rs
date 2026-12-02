//! THIRD AUDIT PROBE BATCH — feature-to-export integrity, PMI, DSL parameterisation.
//!
//! cargo test -p aether-app --test audit_probe3 -- --nocapture --test-threads=1

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract,
    TopologyDomain,
};
use aether_kernel::brep::BRepSolid;
use aether_kernel::exact_brep::ExactSurface3D;
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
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
fn count(h: &str, n: &str) -> usize {
    h.matches(n).count()
}
fn rt(solid: &BRepSolid) -> (String, Option<String>, f64, serde_json::Value) {
    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(solid);
    match StepPart21Parser::parse_stp_to_solid(&stp) {
        Ok(exact) => {
            let back = tessellate_exact_brep_to_solid(&exact);
            let mut cyl = 0;
            let mut pl = 0;
            for f in exact.faces.values() {
                match &f.surface {
                    ExactSurface3D::Cylindrical { .. } => cyl += 1,
                    ExactSurface3D::Plane { .. } => pl += 1,
                    _ => {}
                }
            }
            (stp, None, back.volume_mm3, json!({"cyl": cyl, "plane": pl, "faces": exact.faces.len()}))
        }
        Err(e) => (stp, Some(e), f64::NAN, json!(null)),
    }
}
fn sel_within(c: [f64; 3], r: f64) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::WithinSphere { center: c, radius_mm: r },
    }
}

#[test]
fn audit_probe_matrix_3() {
    println!("\n=========== AUDIT PROBE MATRIX 3 (export integrity) ===========\n");

    // C1: fillet -> STEP. Is the 2-facet fillet exported as a CYLINDER (a lie) or as facets?
    probe("C1_fillet_step_integrity", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let sel = sel_within([50.0, 0.0, 50.0], 5.0);
        let (h, warn) = k.apply_fillet(b, &sel, 5.0, "fillet").unwrap();
        let s = k.get_solid(h).unwrap();
        let (stp, perr, rtv, census) = rt(&s.solid);
        let true_fillet = 400000.0 - 100.0 * 25.0 * (1.0 - std::f64::consts::PI / 4.0);
        let two_facet = 400000.0 - 100.0 * 25.0 * (1.0 - 1.0 / std::f64::consts::SQRT_2);
        (
            if (rtv - true_fillet).abs() / true_fillet < 0.0005 { "works" } else { "BROKEN" }.to_string(),
            json!({"in_process_vol": s.solid.volume_mm3,
                   "true_fillet_vol": true_fillet,
                   "two_facet_vol": two_facet,
                   "deviation_from_true_fillet_mm3": s.solid.volume_mm3 - true_fillet,
                   "warning": warn.is_some(),
                   "step_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_faceted": count(&stp, "FACETED_BREP"),
                   "step_cyl_surface": count(&stp, "CYLINDRICAL_SURFACE"),
                   "step_circle": count(&stp, "CIRCLE("),
                   "roundtrip_vol": rtv, "roundtrip_census": census, "parse_error": perr}),
            "fillet r=5 on a box edge, exported to STEP: is the file a true r=5 cylinder (correct), \
             the 2-facet approximation, or a lying CYLINDRICAL_SURFACE tag?".into(),
        )
    });

    // C2: chamfer -> STEP
    probe("C2_chamfer_step_integrity", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let sel = sel_within([50.0, 0.0, 50.0], 5.0);
        let h = k.apply_chamfer(b, &sel, 5.0, "chamfer").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 400000.0 - 100.0 * 25.0 / 2.0;
        let (stp, perr, rtv, census) = rt(&s.solid);
        (
            if (rtv - analytic).abs() / analytic < 0.0005 { "works" } else { "caveat" }.to_string(),
            json!({"in_process_vol": s.solid.volume_mm3, "analytic": analytic,
                   "step_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_faceted": count(&stp, "FACETED_BREP"),
                   "roundtrip_vol": rtv, "roundtrip_census": census, "parse_error": perr}),
            "chamfer 5 mm on a box edge -> STEP roundtrip".into(),
        )
    });

    // C3: shell -> STEP again, but check the *content* (faces/volume), and on a cylinder
    probe("C3_shell_step_cylinder", || {
        let k = HybridGeometryKernel::new();
        let c = k.create_cylinder(40.0, 60.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cup").unwrap();
        // open the top circular face
        let open = SemanticSelectorContract {
            domain: TopologyDomain::Faces,
            predicate: SemanticPredicateContract::AxisExtreme { axis: [0.0, 0.0, 1.0], top_k: 1 },
        };
        let h = k.apply_shell(c, &open, 3.0, "cup_shell").unwrap();
        let s = k.get_solid(h).unwrap();
        let rt_vol = s.solid.volume_mm3;
        let (stp, perr, rtv, census) = rt(&s.solid);
        (
            if (rtv - rt_vol).abs() / rt_vol.max(1.0) < 0.01 { "works" } else { "BROKEN" }.to_string(),
            json!({"shelled_in_process_vol": rt_vol, "roundtrip_vol": rtv,
                   "ratio": rtv / rt_vol.max(1.0),
                   "step_has_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "roundtrip_census": census, "parse_error": perr}),
            "shell a cylinder (3 mm, top open) then export: does the STEP describe the shell?".into(),
        )
    });

    // C4: boolean chain (bore + pocket) -> STEP at each stage
    probe("C4_stacked_features_export", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h1 = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let p = k.create_box(30.0, 30.0, 10.0, "pocket").unwrap();
        let pm = k.translate_solid(p, [20.0, 10.0, 40.0], "pm").unwrap();
        let h2 = k.boolean_op(h1, pm, ConstructiveOpKind::BooleanSubtract, "pocket").unwrap();
        let s = k.get_solid(h2).unwrap();
        let analytic = 400000.0 - std::f64::consts::PI * 144.0 * 50.0 - 30.0 * 30.0 * 10.0;
        let (stp, perr, rtv, census) = rt(&s.solid);
        (
            if (rtv - analytic).abs() / analytic < 0.0005 { "works" } else { "caveat" }.to_string(),
            json!({"in_process_vol": s.solid.volume_mm3, "analytic": analytic,
                   "in_process_err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "step_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_faceted": count(&stp, "FACETED_BREP"),
                   "roundtrip_vol": rtv,
                   "roundtrip_err_pct": (rtv - analytic).abs() / analytic * 100.0,
                   "roundtrip_census": census, "parse_error": perr}),
            "box -> vertical bore -> rectangular pocket, then STEP roundtrip".into(),
        )
    });

    // C5: translate a part far from the origin -> does the exported geometry move?
    probe("C5_translated_export", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(10.0, 10.0, 10.0, "b").unwrap();
        let m = k.translate_solid(b, [2500.0, -1300.0, 400.0], "placed").unwrap();
        let s = k.get_solid(m).unwrap();
        let (stp, perr, rtv, census) = rt(&s.solid);
        let bbox_ok = stp.contains("2500") || stp.contains("2.5E+3") || stp.contains("2500.0");
        (
            if (rtv - 1000.0).abs() < 1.0 && bbox_ok { "works" } else { "caveat" }.to_string(),
            json!({"in_process_vol": s.solid.volume_mm3, "roundtrip_vol": rtv,
                   "step_mentions_2500": bbox_ok, "roundtrip_census": census,
                   "parse_error": perr}),
            "translate a solid to a world assembly position and export it".into(),
        )
    });

    // C6: PMI annotation -> STEP
    probe("C6_pmi_export", || {
        // does any public API let a user attach PMI? check the exact-B-Rep builder surface
        let k = HybridGeometryKernel::new();
        let b = k.create_box(50.0, 50.0, 50.0, "b").unwrap();
        let s = k.get_solid(b).unwrap();
        let pmi_len = s.solid.exact_brep.as_ref().map(|e| e.pmi_annotations.len()).unwrap_or(0);
        let mut w = StepPart21Writer::new(true);
        let stp = w.compile_solid_to_stp_string(s.solid.exact_brep.as_ref().unwrap());
        (
            "measured".to_string(),
            json!({"pmi_on_kernel_box": pmi_len,
                   "step_has_datum_feature": count(&stp, "DATUM_FEATURE"),
                   "step_has_geometric_tolerance": count(&stp, "GEOMETRIC_TOLERANCE"),
                   "step_schema_ap242": stp.contains("AP242"),
                   "step_has_uncertainty": count(&stp, "UNCERTAINTY")}),
            "is there any path for a user to emit GD&T/PMI into the STEP file, and is it AP242 syntax?".into(),
        )
    });

    // C7: DSL parameterisation, correct syntax (single pipeline)
    probe("C7_dsl_param_rebuild", || {
        let mut runs = Vec::new();
        for l in [100.0f64, 150.0] {
            let src = format!(
                r#"
@param(group = "Body", min = 40mm, max = 250mm)
param length = {}mm;
param width = 80.0mm;
param bore = 24.0mm;
let part = box(dx = length, dy = width, dz = 50.0mm) |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore, depth = 50.0mm);
"#,
                l
            );
            match parse_aether_module(&src) {
                Ok(m) => {
                    let mut ev = IncrementalDagEvaluator::new();
                    let kernel = HybridGeometryKernel::new();
                    match ev.evaluate(&m, &kernel) {
                        Ok(rep) => {
                            let vol = rep
                                .final_handle
                                .and_then(|h| kernel.get_solid(h).ok())
                                .map(|s| s.solid.volume_mm3);
                            runs.push(json!({"length": l, "vol": vol, "steps": rep.snapshots.len(),
                                             "kernel_calls": rep.kernel_calls, "cache_hits": rep.cache_hits}));
                        }
                        Err(e) => runs.push(json!({"length": l, "eval_error": e})),
                    }
                }
                Err(d) => runs.push(json!({"length": l, "parse_error": d.message})),
            }
        }
        let expect_100 = 400000.0 - std::f64::consts::PI * 144.0 * 50.0;
        (
            "measured".to_string(),
            json!({"runs": runs, "expected_vol_at_100mm": expect_100,
                   "rebuilds_with_new_param": runs.len() == 2}),
            "same DSL source with two different param values -> two different volumes?".into(),
        )
    });

    // C8: DSL incremental reuse (change one param, does it rebuild all steps?)
    probe("C8_dsl_incremental", || {
        let src = |l: f64| {
            format!(
                r#"
param length = {}mm;
let part = box(dx = length, dy = 80.0mm, dz = 50.0mm) |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 24.0mm, depth = 50.0mm);
"#,
                l
            )
        };
        let mut ev = IncrementalDagEvaluator::new();
        let kernel = HybridGeometryKernel::new();
        let m1 = parse_aether_module(&src(100.0)).unwrap();
        let r1 = ev.evaluate(&m1, &kernel).unwrap();
        let m2 = parse_aether_module(&src(150.0)).unwrap();
        let r2 = ev.evaluate(&m2, &kernel).unwrap();
        (
            "measured".to_string(),
            json!({"first": {"kernel_calls": r1.kernel_calls, "cache_hits": r1.cache_hits},
                   "second": {"kernel_calls": r2.kernel_calls, "cache_hits": r2.cache_hits},
                   "cache_reused_across_param_edit": r2.cache_hits > 0}),
            "does the incremental DAG evaluator reuse any step when only a parameter changes?".into(),
        )
    });

    // C9: invalid (self-intersecting) solid -> STEP export
    probe("C9_invalid_solid_export", || {
        let k = HybridGeometryKernel::new();
        let bow = [[0.0, 0.0], [40.0, 40.0], [40.0, 0.0], [0.0, 40.0]];
        let h = k
            .extrude_polygon(&bow, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 20.0, 0.0, "bowtie")
            .unwrap();
        let s = k.get_solid(h).unwrap();
        let (stp, perr, rtv, census) = rt(&s.solid);
        (
            "broken".to_string(),
            json!({"in_process_watertight": s.solid.is_watertight,
                   "in_process_vol": s.solid.volume_mm3,
                   "step_bytes": stp.len(),
                   "step_manifold": count(&stp, "MANIFOLD_SOLID_BREP"),
                   "step_faceted": count(&stp, "FACETED_BREP"),
                   "roundtrip_vol": rtv, "roundtrip_census": census, "parse_error": perr}),
            "an invalid (non-watertight, zero-volume) solid still exports a STEP without complaint".into(),
        )
    });

    // C10: NURBS surface capability — can a user build a NURBS-faced solid at all?
    probe("C10_nurbs_access", || {
        // public API census from the crate roots that are reachable from aether-app
        let k = HybridGeometryKernel::new();
        let b = k.create_box(10.0, 10.0, 10.0, "b").unwrap();
        let s = k.get_solid(b).unwrap();
        // try: is there any kernel trait method that takes a control net?
        (
            "measured".to_string(),
            json!({
                "kernel_trait_ops": ["create_box","create_cylinder","extrude_polygon","boolean_op","apply_fillet",
                                     "apply_chamfer","revolve_profile","sweep_profile","loft_sections","mirror_solid",
                                     "translate_solid","apply_shell","query_selector","export_snapshot"],
                "loft_input_type": "Vec<Vec<[f64;3]>> (polyline sections only, no NURBS control net)",
                "box_faces": s.solid.faces.len(),
                "note": "aether_math exposes NurbsSurface3D but the GeometryKernelTrait surface has no NURBS/lofted-surface input; \
                         class_a_surf::exact_thicken_sheet_to_solid is the only NURBS-solid bridge, not reachable from a user model"
            }),
            "what the number of kernel-level primitives/ops is and whether NURBS surfacing is reachable".into(),
        )
    });
}
