//! NINTH AUDIT PROBE BATCH — clash-detection isolation.
//!
//! cargo test -p aether-app --test audit_probe9 -- --nocapture --test-threads=1

use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};
use serde_json::json;

fn box_tris(mn: [f64; 3], mx: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
    let v = |i: usize| -> [f64; 3] {
        [
            if i & 1 == 0 { mn[0] } else { mx[0] },
            if i & 2 == 0 { mn[1] } else { mx[1] },
            if i & 4 == 0 { mn[2] } else { mx[2] },
        ]
    };
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [1, 3, 7, 5],
        [3, 2, 6, 7],
        [2, 0, 4, 6],
    ];
    let mut out = Vec::new();
    for q in quads {
        out.push([v(q[0]), v(q[1]), v(q[2])]);
        out.push([v(q[0]), v(q[2]), v(q[3])]);
    }
    out
}

fn part(name: &str, grounded: bool, mn: [f64; 3], mx: [f64; 3], t: [f64; 3], rot_deg: f64) -> AssemblyPartInstance {
    AssemblyPartInstance {
        id: 0,
        name: name.into(),
        part_number: name.into(),
        is_grounded: grounded,
        pose: Isometry3::from_parts(
            Translation3::new(t[0], t[1], t[2]),
            UnitQuaternion::from_axis_angle(&Vector3::z_axis(), rot_deg.to_radians()),
        ),
        local_bbox_min: mn,
        local_bbox_max: mx,
        local_triangles: box_tris(mn, mx),
    }
}

fn clash_case(label: &str, a_size: [f64; 3], b_off: [f64; 3], b_rot: f64) -> serde_json::Value {
    let mut g = AssemblyGraph::default();
    g.add_part(part("A", true, [0.0, 0.0, 0.0], a_size, [0.0, 0.0, 0.0], 0.0));
    g.add_part(part("B", false, [0.0, 0.0, 0.0], a_size, b_off, b_rot));
    let r = g.solve_mates(1, 1e-3);
    json!({
        "case": label,
        "clashes": r.clashes,
        "b_final_pose_t": [g.parts[1].pose.translation.x, g.parts[1].pose.translation.y, g.parts[1].pose.translation.z],
    })
}

#[test]
fn audit_probe_matrix_9() {
    println!("\n=========== PROBE 9: clash detection isolation ===========\n");
    let mut rows = Vec::new();
    // slab overlap: identical cross-section, 1 mm interference along x
    rows.push(clash_case("slab_1mm_x", [100.0, 100.0, 100.0], [99.0, 0.0, 0.0], 0.0));
    // slab overlap along y
    rows.push(clash_case("slab_1mm_y", [100.0, 100.0, 100.0], [0.0, 99.0, 0.0], 0.0));
    // corner overlap: 10 mm interference on all axes
    rows.push(clash_case("corner_10mm", [100.0, 100.0, 100.0], [90.0, 90.0, 90.0], 0.0));
    // deep overlap 50 mm
    rows.push(clash_case("deep_50mm", [100.0, 100.0, 100.0], [50.0, 50.0, 50.0], 0.0));
    // rotated: 45 deg box overlapping the corner
    rows.push(clash_case("rot45_corner", [100.0, 100.0, 100.0], [90.0, 90.0, 0.0], 45.0));
    // no interference control
    rows.push(clash_case("gap_0p5mm", [100.0, 100.0, 100.0], [100.5, 0.0, 0.0], 0.0));

    // mate on a separate graph to prove solve_mates still runs
    let mut g = AssemblyGraph::default();
    g.add_part(part("A", true, [0.0, 0.0, 0.0], [10.0, 10.0, 10.0], [0.0, 0.0, 0.0], 0.0));
    g.add_part(part("B", false, [0.0, 0.0, 0.0], [10.0, 10.0, 10.0], [50.0, 0.0, 0.0], 0.0));
    g.add_mate(MateConstraint::CoincidentPoints { part_a: 0, local_pt_a: [10.0, 5.0, 5.0], part_b: 1, local_pt_b: [0.0, 5.0, 5.0] });
    let mr = g.solve_mates(20, 1e-3);

    println!(
        "AUDIT_PROBE {}",
        json!({
            "id": "I1_clash_isolation",
            "verdict": "measured",
            "metric": {
                "cases": rows,
                "mate_control": {"converged": mr.converged, "residual": mr.max_residual_mm,
                                 "b_x_after": g.parts[1].pose.translation.x}
            },
            "note": "identical 100 mm boxes at various offsets; a correct interference detector must \
                     report slab_1mm_x/y (1 mm) and corner/deep overlaps and stay silent on gap_0p5mm"
        })
    );
}
