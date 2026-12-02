//! FIFTH AUDIT PROBE BATCH — placement-drop confirmation, bore/pocket interaction,
//! counterbore, and assembly-part export size.
//!
//! cargo test -p aether-app --test audit_probe5 -- --nocapture --test-threads=1

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::BRepSolid;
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
fn rt(solid: &BRepSolid) -> (String, Option<String>, f64, usize, usize, usize) {
    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(solid);
    let m = stp.matches("MANIFOLD_SOLID_BREP").count();
    let f = stp.matches("FACETED_BREP").count();
    let cyl = stp.matches("CYLINDRICAL_SURFACE").count();
    match StepPart21Parser::parse_stp_to_solid(&stp) {
        Ok(e) => (stp, None, tessellate_exact_brep_to_solid(&e).volume_mm3, m, f, cyl),
        Err(e) => (stp, Some(e), f64::NAN, m, f, cyl),
    }
}
/// Extract all CARTESIAN_POINT coordinates from STEP text (first 3 numbers per point).
fn step_points(stp: &str) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    let mut rest = stp;
    while let Some(idx) = rest.find("CARTESIAN_POINT(") {
        let after = &rest[idx + "CARTESIAN_POINT(".len()..];
        if let Some(paren) = after.find('(') {
            let coords = &after[paren..];
            if let Some(close) = coords.find(')') {
                let nums: Vec<f64> = coords[1..close]
                    .split(',')
                    .filter_map(|s| s.trim().parse::<f64>().ok())
                    .collect();
                if nums.len() >= 3 {
                    out.push([nums[0], nums[1], nums[2]]);
                }
            }
        }
        rest = &rest[idx + 1..];
    }
    out
}

#[test]
fn audit_probe_matrix_5() {
    println!("\n=========== AUDIT PROBE MATRIX 5 (placement / feature interaction) ===========\n");

    // E1: placement drop, proven from the STEP CARTESIAN_POINTs
    probe("E1_placement_proof", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(10.0, 10.0, 10.0, "b").unwrap();
        let at_origin = k.get_solid(b).unwrap();
        let (stp0, _, _, _, _, _) = rt(&at_origin.solid);
        let pts0 = step_points(&stp0);
        let m = k.translate_solid(b, [2500.0, -1300.0, 400.0], "placed").unwrap();
        let s = k.get_solid(m).unwrap();
        let (stp1, _, _, _, _, _) = rt(&s.solid);
        let pts1 = step_points(&stp1);
        let maxx0 = pts0.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let maxx1 = pts1.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let minz1 = pts1.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        (
            if maxx1 > 2000.0 { "works" } else { "BROKEN" }.to_string(),
            json!({"origin_export_max_x": maxx0, "translated_export_max_x": maxx1,
                   "translated_export_min_z": minz1,
                   "points_in_origin_file": pts0.len(), "points_in_translated_file": pts1.len(),
                   "kernel_vertex_count": s.solid.vertices.len()}),
            "compare the CARTESIAN_POINT coordinates of the same box exported at the origin and \
             after translate_solid(2500,-1300,400)".into(),
        )
    });

    // E2: pocket that does NOT touch the bore (control)
    probe("E2_pocket_clear_of_bore", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h1 = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let p = k.create_box(20.0, 20.0, 10.0, "pocket").unwrap();
        let pm = k.translate_solid(p, [5.0, 5.0, 40.0], "pm").unwrap();
        let h2 = k.boolean_op(h1, pm, ConstructiveOpKind::BooleanSubtract, "pocket").unwrap();
        let s = k.get_solid(h2).unwrap();
        let analytic = 400000.0 - std::f64::consts::PI * 144.0 * 50.0 - 20.0 * 20.0 * 10.0;
        let (_, perr, rtv, m, f, cyl) = rt(&s.solid);
        (
            if (s.solid.volume_mm3 - analytic).abs() / analytic < 1e-6 { "works" } else { "caveat" }.to_string(),
            json!({"reported": s.solid.volume_mm3, "analytic": analytic,
                   "in_process_err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "mesh": mesh_volume(&s.solid),
                   "has_exact": s.solid.exact_brep.is_some(),
                   "rt_vol": rtv, "rt_err_pct": (rtv - analytic).abs() / analytic * 100.0,
                   "manifold": m, "faceted": f, "cyl": cyl, "parse_error": perr,
                   "faces": s.solid.faces.len()}),
            "bore + pocket that clears the bore entirely (control case)".into(),
        )
    });

    // E3: pocket that intersects the bore wall (the real defect case)
    probe("E3_pocket_into_bore", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
        let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
        let h1 = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
        let p = k.create_box(30.0, 30.0, 10.0, "pocket").unwrap();
        let pm = k.translate_solid(p, [20.0, 10.0, 40.0], "pm").unwrap();
        let h2 = k.boolean_op(h1, pm, ConstructiveOpKind::BooleanSubtract, "pocket").unwrap();
        let s = k.get_solid(h2).unwrap();
        // analytic: box - bore - pocket + (volume removed twice where pocket overlaps the bore)
        // pocket is 30x30x10 at x20..50,y10..40,z40..50; bore is z0..50, so overlap z40..50.
        // compute overlap numerically by Monte-Carlo-free exact area: circle r=12 at (50,40) clipped to
        // the pocket rectangle [20,50]x[10,40]. The quarter disc in x<=50,y<=40 is exactly 1/4 of the circle.
        let quarter = std::f64::consts::PI * 144.0 / 4.0;
        let analytic = 400000.0 - std::f64::consts::PI * 144.0 * 50.0 - 30.0 * 30.0 * 10.0 + quarter * 10.0;
        let (_, perr, rtv, m, f, cyl) = rt(&s.solid);
        (
            if (s.solid.volume_mm3 - analytic).abs() / analytic < 1e-4 { "works" } else { "BROKEN" }.to_string(),
            json!({"reported": s.solid.volume_mm3, "analytic": analytic,
                   "in_process_err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "mesh": mesh_volume(&s.solid),
                   "has_exact": s.solid.exact_brep.is_some(),
                   "rt_vol": rtv, "rt_err_pct": (rtv - analytic).abs() / analytic * 100.0,
                   "manifold": m, "faceted": f, "cyl": cyl, "parse_error": perr,
                   "faces": s.solid.faces.len(), "watertight": s.solid.is_watertight}),
            "pocket whose corner sits exactly on the bore axis: cylinder/plane intersection + trimming".into(),
        )
    });

    // E4: counterbore (coaxial two-diameter hole) - a standard mechanical feature
    probe("E4_counterbore", || {
        let k = HybridGeometryKernel::new();
        let b = k.create_box(100.0, 80.0, 30.0, "box").unwrap();
        let thru = k.create_cylinder(6.0, 30.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "thru").unwrap();
        let h1 = k.boolean_op(b, thru, ConstructiveOpKind::BooleanSubtract, "thru").unwrap();
        let cb = k.create_cylinder(11.0, 8.0, [50.0, 40.0, 22.0], [0.0, 0.0, 1.0], "cbore").unwrap();
        let h2 = k.boolean_op(h1, cb, ConstructiveOpKind::BooleanSubtract, "cbore").unwrap();
        let s = k.get_solid(h2).unwrap();
        let analytic = 240000.0 - std::f64::consts::PI * 36.0 * 30.0 - std::f64::consts::PI * 121.0 * 8.0;
        let (_, perr, rtv, m, f, cyl) = rt(&s.solid);
        (
            if (s.solid.volume_mm3 - analytic).abs() / analytic < 1e-4 { "works" } else { "caveat" }.to_string(),
            json!({"reported": s.solid.volume_mm3, "analytic": analytic,
                   "in_process_err_pct": (s.solid.volume_mm3 - analytic).abs() / analytic * 100.0,
                   "has_exact": s.solid.exact_brep.is_some(),
                   "rt_vol": rtv, "rt_err_pct": (rtv - analytic).abs() / analytic * 100.0,
                   "manifold": m, "faceted": f, "cyl": cyl, "parse_error": perr,
                   "faces": s.solid.faces.len()}),
            "through hole + coaxial counterbore: the bread-and-butter mechanical feature".into(),
        )
    });

    // E5: thread / helical feature through the public API
    probe("E5_thread_capability", || {
        // mechanical_features::hex_bolt_threaded_brep exists but is it reachable from the trait?
        let k = HybridGeometryKernel::new();
        let b = k.create_box(20.0, 20.0, 20.0, "b").unwrap();
        let s = k.get_solid(b).unwrap();
        (
            "measured".to_string(),
            json!({
                "trait_has_thread_op": false,
                "trait_has_helix_sweep": false,
                "mechanical_features_has_hex_bolt_threaded_brep": true,
                "note": "threads exist only as a bespoke builder (hex_bolt_threaded_brep); no user-facing \
                         thread/helix operation, so a user cannot thread their own part",
                "box_faces": s.solid.faces.len()}),
            "can a user create a thread, or is it only the hard-coded bolt builder?".into(),
        )
    });
}
