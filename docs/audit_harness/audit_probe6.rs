//! SIXTH AUDIT PROBE BATCH — is the geometry wrong or only the reported volume?
//!
//! cargo test -p aether-app --test audit_probe6 -- --nocapture --test-threads=1

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::BRepSolid;
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use nalgebra::Vector3;
use serde_json::json;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn emit(id: &str, verdict: &str, metric: serde_json::Value, note: &str) {
    println!(
        "AUDIT_PROBE {}",
        json!({"id": id, "verdict": verdict, "metric": metric, "note": note})
    );
}
fn probe<F: FnOnce() -> (String, serde_json::Value, String)>(id: &str, f: F) {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok((v, m, n)) => emit(id, &v, m, &n),
        Err(e) => {
            let msg = e
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| e.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".into());
            emit(id, "PANIC", json!({}), &msg);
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
fn roundtrip(solid: &BRepSolid) -> (BRepSolid, String) {
    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(solid);
    let back = StepPart21Parser::parse_stp_to_solid(&stp).unwrap();
    (tessellate_exact_brep_to_solid(&back), stp)
}

#[test]
fn audit_probe_matrix_6() {
    println!("\n=========== PROBE 6: geometry vs reported volume ===========\n");

    probe("F1_counterbore_dissect", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 30.0, "box").unwrap();
        let thru = k.create_cylinder(6.0, 30.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "thru").unwrap();
        let h1 = k.boolean_op(b, thru, ConstructiveOpKind::BooleanSubtract, "thru").unwrap();
        let cb = k.create_cylinder(11.0, 8.0, [50.0, 40.0, 22.0], [0.0, 0.0, 1.0], "cbore").unwrap();
        let h2 = k.boolean_op(h1, cb, ConstructiveOpKind::BooleanSubtract, "cbore").unwrap();
        let s = k.get_solid(h2).unwrap();
        let analytic = 240000.0 - std::f64::consts::PI * 36.0 * 30.0 - std::f64::consts::PI * 121.0 * 8.0;
        let (back, _stp) = roundtrip(&s.solid);
        (
            "measured".to_string(),
            json!({
                "analytic": analytic,
                "in_process_reported_vol": s.solid.volume_mm3,
                "in_process_mesh_vol": mesh_volume(&s.solid),
                "in_process_mesh_err_pct": (mesh_volume(&s.solid) - analytic).abs() / analytic * 100.0,
                "roundtrip_reported_vol": back.volume_mm3,
                "roundtrip_mesh_vol": mesh_volume(&back),
                "roundtrip_mesh_err_pct": (mesh_volume(&back) - analytic).abs() / analytic * 100.0,
                "in_process_faces": s.solid.faces.len(),
                "roundtrip_faces": back.faces.len()
            }),
            "counterbore: compare the kernel's analytic-volume figure against the triangle-mesh \
             volume before and after a STEP roundtrip".into(),
        )
    });

    probe("F2_pocket_into_bore_dissect", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h1 = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let p = k.create_box(30.0, 30.0, 10.0, "pocket").unwrap();
        let pm = k.translate_solid(p, [20.0, 10.0, 40.0], "pm").unwrap();
        let h2 = k.boolean_op(h1, pm, ConstructiveOpKind::BooleanSubtract, "pocket").unwrap();
        let s = k.get_solid(h2).unwrap();
        let quarter = std::f64::consts::PI * 144.0 / 4.0;
        let analytic = 400000.0 - std::f64::consts::PI * 144.0 * 50.0 - 9000.0 + quarter * 10.0;
        let (back, _stp) = roundtrip(&s.solid);
        (
            "measured".to_string(),
            json!({
                "analytic": analytic,
                "in_process_reported": s.solid.volume_mm3,
                "in_process_mesh": mesh_volume(&s.solid),
                "roundtrip_reported": back.volume_mm3,
                "roundtrip_mesh": mesh_volume(&back),
                "in_process_faces": s.solid.faces.len(),
                "roundtrip_faces": back.faces.len(),
                "in_process_exact_faces": s.solid.exact_brep.as_ref().map(|e| e.faces.len()),
                "delta_rt_reported_vs_inprocess": back.volume_mm3 - s.solid.volume_mm3
            }),
            "pocket across a bore: is the 1.6% roundtrip discrepancy present in the triangle mesh \
             (real geometry difference) or only in the analytic volume figure?".into(),
        )
    });

    probe("F3_bore_mesh_vs_reported", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let s = k.get_solid(h).unwrap();
        let analytic = 400000.0 - std::f64::consts::PI * 144.0 * 50.0;
        let (back, _stp) = roundtrip(&s.solid);
        (
            "measured".to_string(),
            json!({
                "analytic": analytic,
                "in_process_reported": s.solid.volume_mm3,
                "in_process_mesh": mesh_volume(&s.solid),
                "roundtrip_reported": back.volume_mm3,
                "roundtrip_mesh": mesh_volume(&back)
            }),
            "control: the plain vertical bore that already round-trips exactly".into(),
        )
    });
}
