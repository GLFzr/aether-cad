//! SEVENTH AUDIT PROBE BATCH — is the exported trimmed-cylinder face missing its trim loops?
//!
//! cargo test -p aether-app --test audit_probe7 -- --nocapture --test-threads=1

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::exact_brep::{ExactManifoldSolidBRep, ExactSurface3D};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use serde_json::json;

fn cylinder_face_layout(exact: &ExactManifoldSolidBRep) -> serde_json::Value {
    let mut out = Vec::new();
    for f in exact.faces.values() {
        if matches!(f.surface, ExactSurface3D::Cylindrical { .. }) {
            let loops: Vec<serde_json::Value> = f
                .bounds
                .iter()
                .map(|l| {
                    json!({
                        "outer": l.is_outer_bound,
                        "coedges": l.coedges.len()
                    })
                })
                .collect();
            out.push(json!({
                "face_id": f.id,
                "loop_count": f.bounds.len(),
                "loops": loops
            }));
        }
    }
    json!(out)
}

#[test]
fn audit_probe_matrix_7() {
    println!("\n=========== PROBE 7: trimmed-cylinder export integrity ===========\n");

    // rebuild the pocket-into-bore body
    let k = HybridGeometryKernel::new();
    let b = k.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let c = k.create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore").unwrap();
    let h1 = k.boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore").unwrap();
    let p = k.create_box(30.0, 30.0, 10.0, "pocket").unwrap();
    let pm = k.translate_solid(p, [20.0, 10.0, 40.0], "pm").unwrap();
    let h2 = k.boolean_op(h1, pm, ConstructiveOpKind::BooleanSubtract, "pocket").unwrap();
    let s = k.get_solid(h2).unwrap();
    let in_layout = s
        .solid
        .exact_brep
        .as_ref()
        .map(cylinder_face_layout)
        .unwrap_or(json!(null));

    let mut w = StepPart21Writer::new(false);
    let stp = w.compile_brep_solid_to_stp_string(&s.solid);
    std::fs::write("tmp_probe7_pocket_into_bore.stp", &stp).ok();
    let parsed = StepPart21Parser::parse_stp_to_solid(&stp).ok();
    let out_layout = parsed.as_ref().map(cylinder_face_layout).unwrap_or(json!(null));

    // how many ADVANCED_FACE carry the cylinder surface in the text, and how many bounds do they have
    let face_outer_bounds = stp.matches("FACE_OUTER_BOUND").count();
    let face_bounds = stp.matches("FACE_BOUND").count();

    // analytic target: 400000 - pi*144*50 - (9000 - quarter*10)
    let quarter = std::f64::consts::PI * 144.0 / 4.0;
    let analytic = 400000.0 - std::f64::consts::PI * 144.0 * 50.0 - 9000.0 + quarter * 10.0;

    println!(
        "AUDIT_PROBE {}",
        json!({
            "id": "G1_trimmed_cylinder_export",
            "verdict": "measured",
            "metric": {
                "analytic_vol": analytic,
                "in_process_reported": s.solid.volume_mm3,
                "in_process_cylinder_faces": in_layout,
                "parsed_cylinder_faces": out_layout,
                "step_FACE_OUTER_BOUND": face_outer_bounds,
                "step_FACE_BOUND": face_bounds,
                "step_cyl_surface": stp.matches("CYLINDRICAL_SURFACE").count(),
                "step_edge_curve": stp.matches("EDGE_CURVE").count(),
                "step_circle": stp.matches("CIRCLE(").count(),
                "step_bspline_curve": stp.matches("B_SPLINE_CURVE_WITH_KNOTS").count(),
                "step_pcurve": stp.matches("PCURVE").count(),
                "step_bytes": stp.len()
            },
            "note": "the exported CYLINDRICAL_SURFACE must carry one outer bound + one inner bound \
                     (the pocket notch) if the trim is complete; compare in-process vs re-parsed loops"
        })
    );
}
