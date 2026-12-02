//! EIGHTH AUDIT PROBE BATCH — assembly mates, clash detection, scale.
//!
//! cargo test -p aether-app --test audit_probe8 -- --nocapture --test-threads=1

use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use nalgebra::{Isometry3, Translation3};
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

fn part(name: &str, grounded: bool, mn: [f64; 3], mx: [f64; 3], translation: [f64; 3]) -> AssemblyPartInstance {
    AssemblyPartInstance {
        id: 0,
        name: name.into(),
        part_number: name.into(),
        is_grounded: grounded,
        pose: Isometry3::from_parts(Translation3::new(translation[0], translation[1], translation[2]), nalgebra::UnitQuaternion::identity()),
        local_bbox_min: mn,
        local_bbox_max: mx,
        local_triangles: box_tris(mn, mx),
    }
}

#[test]
fn audit_probe_matrix_8() {
    println!("\n=========== AUDIT PROBE MATRIX 8 (assembly) ===========\n");

    // H1: deliberate 1 mm interference must be found; 0.5 mm clearance must not
    probe("H1_interference", || {
        let mut g = AssemblyGraph::default();
        let a = g.add_part(part("A", true, [0.0, 0.0, 0.0], [100.0, 100.0, 100.0], [0.0, 0.0, 0.0]));
        // B at x = 99.5 -> 1.0 mm overlap in x with A's face (A spans 0..100, B spans 99..199)
        let b = g.add_part(part("B", false, [0.0, 0.0, 0.0], [100.0, 100.0, 100.0], [99.0, 0.0, 0.0]));
        let r_clash = g.solve_mates(10, 1e-3);
        let clashing = r_clash.clashes.iter().filter(|c| c.0 == "A" && c.1 == "B" || c.0 == "B" && c.1 == "A").count();

        // now move B to x = 100.5 -> 0.5 mm clearance
        let mut g2 = AssemblyGraph::default();
        let _a = g2.add_part(part("A", true, [0.0, 0.0, 0.0], [100.0, 100.0, 100.0], [0.0, 0.0, 0.0]));
        let _b = g2.add_part(part("B", false, [0.0, 0.0, 0.0], [100.0, 100.0, 100.0], [100.5, 0.0, 0.0]));
        let r_clear = g2.solve_mates(10, 1e-3);
        (
            if clashing == 1 && r_clear.clashes.is_empty() { "works" } else { "BROKEN" }.to_string(),
            json!({"with_1mm_overlap_clashes": r_clash.clashes, "with_0p5mm_gap_clashes": r_clear.clashes,
                   "a": a, "b": b}),
            "two 100 mm boxes: 1.0 mm interference vs 0.5 mm clearance".into(),
        )
    });

    // H2: rotated part interference (AABB overlap but no real interference)
    probe("H2_rotated_false_positive", || {
        let mut g = AssemblyGraph::default();
        let _a = g.add_part(part("A", true, [0.0, 0.0, 0.0], [10.0, 10.0, 10.0], [0.0, 0.0, 0.0]));
        // long thin bar rotated 45 deg about Z: its AABB overlaps A, but the bar itself may not
        let mut bar = part("Bar", false, [0.0, 0.0, 0.0], [60.0, 2.0, 2.0], [50.0, -30.0, 4.0]);
        bar.pose = Isometry3::from_parts(
            Translation3::new(50.0, -30.0, 4.0),
            nalgebra::UnitQuaternion::from_axis_angle(&nalgebra::Vector3::z_axis(), std::f64::consts::FRAC_PI_4),
        );
        let _b = g.add_part(bar);
        let r = g.solve_mates(5, 1e-3);
        (
            "measured".to_string(),
            json!({"clashes": r.clashes}),
            "rotated slender part near a box: does the narrow phase avoid an AABB false positive?".into(),
        )
    });

    // H3: three-part mate chain convergence
    probe("H3_mate_chain", || {
        let mut g = AssemblyGraph::default();
        let a = g.add_part(part("Base", true, [-20.0, -20.0, -10.0], [20.0, 20.0, 10.0], [0.0, 0.0, 0.0]));
        let b = g.add_part(part("Mid", false, [-10.0, -10.0, -5.0], [10.0, 10.0, 5.0], [100.0, 0.0, 0.0]));
        let c = g.add_part(part("Top", false, [-5.0, -5.0, -5.0], [5.0, 5.0, 5.0], [200.0, 100.0, 0.0]));
        // Base top face -> Mid bottom face coincident (distance 20)
        g.add_mate(MateConstraint::PlaneMateDistance {
            part_a: a,
            local_origin_a: [0.0, 0.0, 10.0],
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: b,
            local_origin_b: [0.0, 0.0, -5.0],
            local_normal_b: [0.0, 0.0, -1.0],
            distance_mm: 0.0,
        });
        // Mid top -> Top bottom
        g.add_mate(MateConstraint::PlaneMateDistance {
            part_a: b,
            local_origin_a: [0.0, 0.0, 5.0],
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: c,
            local_origin_b: [0.0, 0.0, -5.0],
            local_normal_b: [0.0, 0.0, -1.0],
            distance_mm: 0.0,
        });
        let t = Instant::now();
        let r = g.solve_mates(60, 1e-3);
        (
            if r.converged { "works" } else { "caveat" }.to_string(),
            json!({"converged": r.converged, "iterations": r.iterations,
                   "max_residual_mm": r.max_residual_mm, "elapsed_ms": t.elapsed().as_secs_f64()*1000.0,
                   "dof_remaining": r.dof_remaining, "over_constrained": r.over_constrained,
                   "unsolved": r.unsolved_parts, "reason": r.reason,
                   "per_mate": r.per_mate_residuals,
                   "solved_z": [g.parts[b].pose.translation.z, g.parts[c].pose.translation.z]}),
            "grounded base + two stacked parts, two plane-distance mates: 3-part chain".into(),
        )
    });

    // H4: over-constrained / conflicting mates
    probe("H4_conflicting_mates", || {
        let mut g = AssemblyGraph::default();
        let a = g.add_part(part("Base", true, [0.0, 0.0, 0.0], [10.0, 10.0, 10.0], [0.0, 0.0, 0.0]));
        let b = g.add_part(part("B", false, [0.0, 0.0, 0.0], [10.0, 10.0, 10.0], [50.0, 0.0, 0.0]));
        // two contradictory distance constraints on the same pair
        g.add_mate(MateConstraint::PlaneMateDistance { part_a: a, local_origin_a: [0.0,0.0,10.0], local_normal_a: [0.0,0.0,1.0],
            part_b: b, local_origin_b: [0.0,0.0,0.0], local_normal_b: [0.0,0.0,-1.0], distance_mm: 5.0 });
        g.add_mate(MateConstraint::PlaneMateDistance { part_a: a, local_origin_a: [0.0,0.0,10.0], local_normal_a: [0.0,0.0,1.0],
            part_b: b, local_origin_b: [0.0,0.0,0.0], local_normal_b: [0.0,0.0,-1.0], distance_mm: 8.0 });
        let r = g.solve_mates(50, 1e-3);
        (
            "measured".to_string(),
            json!({"converged": r.converged, "max_residual_mm": r.max_residual_mm,
                   "over_constrained": r.over_constrained, "dof_remaining": r.dof_remaining,
                   "reason": r.reason, "per_mate": r.per_mate_residuals,
                   "b_z": g.parts[b].pose.translation.z}),
            "two contradictory distance mates on the same pair: does the solver report a conflict?".into(),
        )
    });

    // H5: assembly scale — 200 parts chain
    probe("H5_assembly_scale", || {
        let mut g = AssemblyGraph::default();
        let n = 200usize;
        for i in 0..n {
            let p = part(
                &format!("P{}", i),
                i == 0,
                [-2.0, -2.0, -2.0],
                [2.0, 2.0, 2.0],
                [(i as f64) * 10.0, 0.0, 0.0],
            );
            g.add_part(p);
        }
        for i in 1..n {
            let d = if i == 1 { 8.0 } else { 10.0 };
            g.add_mate(MateConstraint::PlaneMateDistance {
                part_a: i - 1,
                local_origin_a: [2.0, 0.0, 0.0],
                local_normal_a: [1.0, 0.0, 0.0],
                part_b: i,
                local_origin_b: [-2.0, 0.0, 0.0],
                local_normal_b: [-1.0, 0.0, 0.0],
                distance_mm: d,
            });
        }
        let t = Instant::now();
        let r = g.solve_mates(200, 1e-3);
        (
            "measured".to_string(),
            json!({"parts": n, "mates": n-1, "elapsed_s": t.elapsed().as_secs_f64(),
                   "converged": r.converged, "iterations": r.iterations,
                   "max_residual_mm": r.max_residual_mm, "clash_count": r.clashes.len()}),
            "200-part / 199-mate chain: solver time and convergence".into(),
        )
    });

    // H6: kinematic crank-slider sweep
    probe("H6_kinematics", || {
        use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
        let mut m = MechanismAssembly::default();
        m.crank_len_mm = 40.0;
        m.rod_len_mm = 120.0;
        let p = |name: &str, mn: [f64; 3], mx: [f64; 3], o: [f64; 3], ground: bool| RigidBodyPart {
            id: 0,
            name: name.into(),
            is_ground: ground,
            bbox_local_min: mn,
            bbox_local_max: mx,
            world_origin: o,
        };
        m.add_body(p("Crank", [-40.0, -5.0, -2.0], [40.0, 5.0, 2.0], [0.0, 0.0, 0.0], true));
        m.add_body(p("Rod", [-60.0, -4.0, -2.0], [60.0, 4.0, 2.0], [0.0, 60.0, 0.0], false));
        m.add_body(p("Slider", [-10.0, -10.0, -10.0], [10.0, 10.0, 10.0], [0.0, 160.0, 0.0], false));
        m.add_body(p("Obstacle", [-30.0, -30.0, -12.0], [30.0, 30.0, 12.0], [0.0, 190.0, 0.0], true));
        m.add_joint(AssemblyJoint { id: 0, kind: JointKind::Revolute, body_a: 0, body_b: 1, anchor_local: [0.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0] });
        m.add_joint(AssemblyJoint { id: 0, kind: JointKind::Prismatic, body_a: 1, body_b: 2, anchor_local: [0.0, 120.0, 0.0], axis: [0.0, 1.0, 0.0] });
        let t = Instant::now();
        let r = m.step_crank_slider_and_detect_clash(360, 2);
        (
            "measured".to_string(),
            json!({"elapsed_ms": t.elapsed().as_secs_f64()*1000.0,
                   "dof_planar": r.dof_planar, "dof_spatial": r.dof_spatial,
                   "slider_stroke_mm": r.slider_stroke_mm,
                   "clash_count": r.clashes.len(),
                   "min_clearance_mm": r.min_clearance_mm,
                   "samples": r.slider_positions_mm.len()}),
            "crank-slider 360-step sweep with a grounded obstacle placed in the slider path".into(),
        )
    });
}
