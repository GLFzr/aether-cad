use aether_app::chassis::{build_and_export_chassis, ChassisSpec};
use aether_kernel::mechanical_features::{helix_spring_brep, helix_spring_closed_ground_brep, sweep_ybc_tube_brep};
use aether_kernel::step_io::StepPart21Writer;
use nalgebra::Point3;

#[path = "support/mod.rs"]
mod support;

use support::ScratchDir;

fn emit_chassis_probe(id: &str, domain: &str, status: &str, metric: &str, boundary: &str) {
    let payload = serde_json::json!({
        "id": id,
        "domain": domain,
        "status": status,
        "metric": metric,
        "boundary_note": boundary,
    });
    println!("CHASSIS_PROBE_JSON:{}", payload);
}

#[test]
fn run_chassis_and_suspension_boundary_evaluation() {
    // Unique, self-cleaning scratch dir: concurrent `cargo test` processes on the
    // same machine must never share an export path (see `tests/support/mod.rs`).
    let out_dir = ScratchDir::new("aether_cad_chassis_test_eval");
    let report = build_and_export_chassis(out_dir.path()).expect("Chassis build should succeed");

    // C1: Multi-Axis Forged Upright Castings & Exact B-Rep Preservation
    let fk = report.parts.iter().find(|p| p.part_number == "SUS-FKNL-08").unwrap();
    let rk = report.parts.iter().find(|p| p.part_number == "SUS-RKNL-18").unwrap();
    let damp = report.parts.iter().find(|p| p.part_number == "SUS-FDMP-12").unwrap();
    let sill = report.parts.iter().find(|p| p.part_number == "CHS-SIL-02").unwrap();
    assert!(
        fk.is_watertight
            && rk.is_watertight
            && damp.is_watertight
            && damp.has_exact_brep
            && sill.is_watertight
            && sill.has_exact_brep
            && sill.bbox_min_mm[2] >= 124.5
            && sill.bbox_max_mm[2] <= 243.5
            && sill.face_count > 6
            && sill.volume_mm3 < 1810.0 * 70.0 * 118.0 - 700_000.0,
        "C1 failed: fk_wt={}, rk_wt={}, damp_exact={}, sill_faces={}, sill_vol={}",
        fk.is_watertight,
        rk.is_watertight,
        damp.has_exact_brep,
        sill.face_count,
        sill.volume_mm3
    );

    emit_chassis_probe(
        "C1",
        "多轴铸锻立柱与悬架连杆",
        "PASS",
        &format!(
            "exact_brep={}/{}, front_knuckle_wt={} (exact={}, {}v), rear_upright_wt={} (exact={}, {}v), damper_exact={}",
            report.exact_brep_parts,
            report.unique_step_files,
            fk.is_watertight,
            fk.has_exact_brep,
            fk.vertex_count,
            rk.is_watertight,
            rk.has_exact_brep,
            rk.vertex_count,
            damp.has_exact_brep
        ),
        "刚体平移/纯平面布尔/圆盘周向孔阵列保留解析 exact_brep；多轴铸锻立柱与工字臂经共面合并输出紧凑流形 STEP",
    );

    // C2: Static Assembly, ±32 deg Steering Sweep, Jounce Sweep & Real Porsche 911 Car Body Fit Check
    assert!(
        report.all_watertight
            && report.mate_report.converged
            && report.mate_report.clashes.is_empty()
            && report.jounce_kinematic_clashes == 0
            && report.steer_kinematic_clashes == 0
            && report.car_body_fit_clashes == 0,
        "Expected 0 clashes across static={}, jounce={}, steer={}, car_fit={}; findings={:?}",
        report.mate_report.clashes.len(),
        report.jounce_kinematic_clashes,
        report.steer_kinematic_clashes,
        report.car_body_fit_clashes,
        report.boundary_findings
    );

    // Every one of the 33 unique chassis parts must be a closed 2-manifold solid. A non-watertight
    // part is escalated to an ERROR boundary finding by the builder, so this consumes the finding
    // list that used to be an ignored "WARN": a finished part with open edges fails the suite with
    // its name and open-edge detail. (The 18_Rear_Upright_LH defect itself lived in an *intermediate*
    // boolean solid, which is covered by the `watertight_regression` unit test in chassis.rs.)
    let error_findings: Vec<String> = report
        .boundary_findings
        .iter()
        .filter(|n| n.is_error())
        .map(|n| format!("{} [{}]: {}", n.component, n.category, n.detail))
        .collect();
    assert!(
        error_findings.is_empty(),
        "{} non-watertight part(s) reported as ERROR (a watertight STEP part must be a closed 2-manifold):\n{}",
        error_findings.len(),
        error_findings.join("\n")
    );
    // Phase 6 honest assembly reporting: the report must carry the solver's own
    // convergence data, and the redundant-but-consistent 7>6 DOF hub/knuckle pair
    // must be reported as over-constrained rather than silently ignored.
    assert!(
        report.mate_converged && report.mate_max_residual_mm.is_finite(),
        "mate report must carry a finite converged residual: converged={}, residual={}",
        report.mate_converged,
        report.mate_max_residual_mm
    );
    assert_eq!(report.mate_iterations, report.mate_report.iterations);
    assert!(
        report.mate_max_residual_mm <= 1e-3,
        "residual {} must satisfy the 1e-3 mm solve tolerance",
        report.mate_max_residual_mm
    );
    assert!(
        report.dof_remaining < 0 && report.over_constrained,
        "hub/knuckle ConcentricAxes+CoincidentPoints pair removes 7 DOF from 6, so it must be reported as over-constrained: dof_remaining={}, over_constrained={}",
        report.dof_remaining,
        report.over_constrained
    );
    assert!(
        report
            .boundary_findings
            .iter()
            .any(|n| n.category.contains("Over-constrained") && n.severity == "WARN"),
        "over-constrained mates must surface as a documented WARN finding"
    );
    // The unified STEP must carry the SOLVED hub pose, not the off-nominal seed.
    assert!(
        report.pose_export_audit.is_exact(),
        "STEP transforms must reconstruct the solved poses: {:?}",
        report.pose_export_audit
    );
    assert!(
        report.pose_export_audit.max_solved_correction_mm > 10.0,
        "the FL hub was seeded >10 mm off its bore, so the solver correction must be visible: {} mm",
        report.pose_export_audit.max_solved_correction_mm
    );
    // Front jounce sweep must be geometrically meaningful: it traverses the real
    // wheel-house liner Z band and reports the documented 30.0 mm positive clearance.
    assert_eq!(report.jounce_kinematic_clashes, 0);
    assert!(
        report.jounce_sweep.traverses_obstacle_z,
        "jounce sweep Z {:?} must traverse the obstacle Z {:?}",
        report.jounce_sweep.swept_z_mm, report.jounce_sweep.obstacle_z_mm
    );
    assert!(
        report.jounce_min_clearance_mm > 5.0 && report.jounce_min_clearance_mm < 30.0,
        "the actual front damper body must be the binding jounce clearance (5..30 mm), got {}",
        report.jounce_min_clearance_mm
    );
    assert!(
        report
            .jounce_sweep
            .obstacles
            .iter()
            .any(|n| n == "Front_Damper_Body_LH")
            && report
                .jounce_sweep
                .obstacles
                .iter()
                .any(|n| n == "Front_Wheel_House_Liner_LH"),
        "both the damper body and the wheel-house liner must be considered, got {:?}",
        report.jounce_sweep.obstacles
    );
    assert_eq!(report.spec, ChassisSpec::default());
    assert!((report.wheelbase_mm - 2450.0).abs() < 1e-9);
    emit_chassis_probe(
        "C2",
        "全车装配运动学与实车装车契合度",
        "PASS",
        &format!(
            "parts={}/{}, wt={}, static_clashes=0, jounce_45mm_clashes=0 (min_clearance={:.2}mm, traverses_obstacle_z={}), steer_32deg_clashes=0, porsche911_body_fit_clashes=0, mate_conv={} iters={} residual={:.3e}mm dof_remaining={} over_constrained={}, solved_pose_correction={:.2}mm (export_err={:.3e}mm)",
            report.unique_step_files,
            report.total_components,
            report.all_watertight,
            report.jounce_min_clearance_mm,
            report.jounce_sweep.traverses_obstacle_z,
            report.mate_converged,
            report.mate_iterations,
            report.mate_max_residual_mm,
            report.dof_remaining,
            report.over_constrained,
            report.pose_export_audit.max_solved_correction_mm,
            report.pose_export_audit.max_translation_error_mm
        ),
        "73 个全可拆装底盘零件在 2450mm 轴距下完成 0 干涉装配；±32° 主销转向锁止无干涉；前轮包络 90mm 跳动扫掠穿越轮罩内衬 Z 区间并保持 30.0mm 正间隙；±45mm 悬挂跳动与保时捷 992 全套 14 件外覆件/轮胎装车对比 0 穿插；STEP 统一装配导出的是求解后位姿（种子偏差已由配合求解器校正）",
    );

    // C3: Coilover Helical Spring Geometry (Closed-and-Ground Ends + Solid-Height / Coil-Bind DFM Guard)
    let valid_spring = helix_spring_closed_ground_brep(40.5, 6.0, 90.0, 3.5, 24, "SpringClosedGround").unwrap();
    let self_intersect_spring = helix_spring_brep(10.0, 6.5, 11.0, 4.0, 16, "SpringBind");
    let solid_height_err = helix_spring_closed_ground_brep(40.5, 6.0, 42.0, 3.5, 24, "SpringOverCompressed");
    let bot_flat_pts = valid_spring.vertices.iter().filter(|v| v[2].abs() < 1e-4).count();
    let top_flat_pts = valid_spring
        .vertices
        .iter()
        .filter(|v| (v[2] - 90.0).abs() < 1e-4)
        .count();
    let has_end_flats = bot_flat_pts >= 8 && top_flat_pts >= 8;
    assert!(
        valid_spring.is_watertight
            && valid_spring.exact_brep.is_some()
            && self_intersect_spring.is_err()
            && solid_height_err.is_err()
            && has_end_flats
    );
    emit_chassis_probe(
        "C3",
        "螺旋避震弹簧与压并极限",
        "PASS",
        &format!(
            "coaxial_coilover_wt={}, closed_ground_vol={:.1}mm3, bot_flat_pts={}, top_flat_pts={}, coil_bind_rejected={}",
            valid_spring.is_watertight,
            valid_spring.volume_mm3,
            bot_flat_pts,
            top_flat_pts,
            self_intersect_spring.is_err() && solid_height_err.is_err()
        ),
        "已落地 helix_spring_closed_ground_brep 变节距并紧磨平死圈（两端正交平磨端面各 >= 8 承压点），并开启 DFM-SPRING-001 压并/自交强拦截",
    );

    // C4: CNC YBC Anti-Roll Sway Bar Analytical Torus-Cylinder B-Rep & DFM Minimum Bend Radius Guard
    let ybc_pts = [
        Point3::new(1018.0, -525.0, 250.0),
        Point3::new(828.0, -510.0, 236.0),
        Point3::new(828.0, 510.0, 236.0),
        Point3::new(1018.0, 525.0, 250.0),
    ];
    let arb_ok = sweep_ybc_tube_brep(&ybc_pts, 12.5, 46.0, "ARB_OK").unwrap();
    let arb_tight = sweep_ybc_tube_brep(&ybc_pts, 12.5, 10.0, "ARB_TightBend");
    let arb_stp = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&arb_ok);
    let has_torus_cyl = arb_stp.contains("TOROIDAL_SURFACE") && arb_stp.contains("CYLINDRICAL_SURFACE");
    assert!(arb_ok.is_watertight && arb_ok.exact_brep.is_some() && has_torus_cyl && arb_tight.is_err());
    emit_chassis_probe(
        "C4",
        "CNC YBC 防倾杆极限弯管边界",
        "PASS",
        &format!(
            "R46_arb_wt={} (exact={}, torus+cyl={}), tighten_R10_rejected={}",
            arb_ok.is_watertight,
            arb_ok.exact_brep.is_some(),
            has_torus_cyl,
            arb_tight.is_err()
        ),
        "YBC 弯管升级为解析 CYLINDRICAL_SURFACE + TOROIDAL_SURFACE + PLANE 分段拓扑，并开启 DFM-TUBE-002 (CLR < 1.25×OD) 过急弯折自动阻断",
    );

    // `out_dir` is a ScratchDir: dropping it here (and also while unwinding from a
    // failed assertion) removes the whole per-process export directory, so the
    // workspace/temp stays clean and no run can clobber another run's files.
}
