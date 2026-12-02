//! Phase 6 app-layer wiring regression tests.
//!
//! These tests are deliberately cheap: they exercise the exact helper functions the
//! three `build_and_export_*` pipelines call (spec -> placements / geometry, solved
//! pose -> STEP transform, fan tip clearance, jounce clearance) instead of rebuilding
//! the full ~190 s chassis assembly. The expensive end-to-end assertions live in
//! `chassis_boundary_eval.rs`.

use aether_app::chassis::{
    build_front_jounce_mechanism, build_rocker_sill, chassis_wheel_end_placements, front_damper_body_lh_obstacle,
    front_wheel_house_liner_obstacle, run_front_jounce_clearance_sweep,
    run_front_jounce_clearance_sweep_with_obstacles, ChassisSpec, JounceObstacle, FRONT_JOUNCE_STROKE_MM,
    FRONT_TYRE_HALF_WIDTH_MM, FRONT_WHEEL_CENTER_LH_MM,
};
use aether_app::porsche911::{porsche_placements, PorscheSpec};
use aether_app::pose_export::{
    step_instances_from_solved_poses, step_transform_to_pose, PoseExportAudit, SolvedInstanceSpec, POSE_EXPORT_TOL_MM,
    POSE_EXPORT_TOL_RAD,
};
use aether_app::turbofan_engine::{
    build_fan_blade, centrifugal_tip_growth_mm, fan_blade_max_radius_mm, sweep_fan_tip_clearance, turbofan_placements,
    TurbofanSpec, FAN_TIP_CLEARANCE_NOMINAL_MM,
};
use aether_assembly::kinematics::RigidBodyPart;
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use aether_kernel::brep::{make_box_brep, BRepSolid};
use aether_kernel::exact_brep::ExactSurface3D;
use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};

fn exact_cylindrical_faces(solid: &BRepSolid) -> usize {
    solid
        .exact_brep
        .as_ref()
        .map(|eb| {
            eb.faces
                .values()
                .filter(|f| matches!(f.surface, ExactSurface3D::Cylindrical { .. }))
                .count()
        })
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// 1. Solved pose -> STEP transform wiring
// ---------------------------------------------------------------------------

#[test]
fn exported_step_transform_proves_solver_pose_not_placement_seed() {
    // Grounded base + free plate seeded far off a coincident-plane mate.
    let mut asm = AssemblyGraph::default();
    let base = asm.add_part(AssemblyPartInstance {
        id: 0,
        name: "Base".into(),
        part_number: "PN-BASE".into(),
        is_grounded: true,
        pose: Isometry3::identity(),
        local_bbox_min: [-20.0, -20.0, -2.0],
        local_bbox_max: [20.0, 20.0, 2.0],
        local_triangles: vec![],
    });
    let mut seed_pose = Isometry3::from_parts(
        Translation3::from([9.0, -14.0, 61.0]),
        UnitQuaternion::from_euler_angles(0.25, -0.4, 0.15),
    );
    seed_pose.rotation *= UnitQuaternion::from_axis_angle(&Vector3::z_axis(), 0.3);
    let plate = asm.add_part(AssemblyPartInstance {
        id: 0,
        name: "Plate".into(),
        part_number: "PN-PLATE".into(),
        is_grounded: false,
        pose: seed_pose,
        local_bbox_min: [-20.0, -20.0, -2.0],
        local_bbox_max: [20.0, 20.0, 2.0],
        local_triangles: vec![],
    });
    asm.add_mate(MateConstraint::CoincidentPlanes {
        part_a: base,
        local_origin_a: [0.0, 0.0, 2.0],
        local_normal_a: [0.0, 0.0, 1.0],
        part_b: plate,
        local_origin_b: [0.0, 0.0, 0.0],
        local_normal_b: [0.0, 0.0, 1.0],
    });
    let seeds = vec![asm.parts[base].pose, asm.parts[plate].pose];
    let report = asm.solve_mates(40, 1e-9);
    assert!(report.converged, "mate solve must converge: {:?}", report.reason);
    let solved = asm.parts[plate].pose;

    let solid = make_box_brep(40.0, 40.0, 4.0, "wiring_plate");
    let specs = [
        SolvedInstanceSpec {
            instance_name: "Base",
            part_number: "PN-BASE",
            solid: &solid,
            rgb: None,
        },
        SolvedInstanceSpec {
            instance_name: "Plate",
            part_number: "PN-PLATE",
            solid: &solid,
            rgb: None,
        },
    ];
    let (instances, audit): (_, PoseExportAudit) =
        step_instances_from_solved_poses(&asm, &seeds, &specs).expect("pose export must work");
    assert!(
        audit.is_exact(),
        "STEP transform must reconstruct the solved pose: translation_err={:.3e} mm, rotation_err={:.3e} rad",
        audit.max_translation_error_mm,
        audit.max_rotation_error_rad
    );
    assert!(
        audit.max_translation_error_mm <= POSE_EXPORT_TOL_MM && audit.max_rotation_error_rad <= POSE_EXPORT_TOL_RAD
    );
    assert!(
        audit.max_solved_correction_mm > 5.0,
        "fixture must force a real solver correction, got {:.3} mm",
        audit.max_solved_correction_mm
    );

    // Exported transform == solved pose (solution, not seed).
    assert_eq!(
        instances[1].translation_mm,
        [solved.translation.x, solved.translation.y, solved.translation.z]
    );
    let seed_translation = Vector3::from(seeds[1].translation.vector);
    assert!(
        (Vector3::from(instances[1].translation_mm) - seed_translation).norm() > 1.0,
        "export must not silently reuse the raw placement seed"
    );
    let rebuilt = step_transform_to_pose(instances[1].translation_mm, instances[1].rotation_deg);
    assert!(
        (rebuilt.rotation * solved.rotation.inverse()).angle() < POSE_EXPORT_TOL_RAD,
        "exported Euler angles must reconstruct the solved rotation"
    );
    assert!((rebuilt.translation.vector - solved.translation.vector).norm() < POSE_EXPORT_TOL_MM);
}

// ---------------------------------------------------------------------------
// 2. Chassis parametric spec -> geometry / placements
// ---------------------------------------------------------------------------

#[test]
fn chassis_sill_hole_count_and_radius_drive_exact_geometry() {
    let default_spec = ChassisSpec::default();
    let sill_default = build_rocker_sill(&default_spec).expect("default sill must build");
    let nominal_volume = default_spec.sill_length_mm * 70.0 * 118.0;
    let default_removed = nominal_volume - sill_default.volume_mm3;

    assert!(
        exact_cylindrical_faces(&sill_default) >= default_spec.sill_hole_count,
        "default sill must expose >= {} exact cylindrical bore faces, got {}",
        default_spec.sill_hole_count,
        exact_cylindrical_faces(&sill_default)
    );
    assert!(
        (sill_default.bbox_max[0] - (1295.0 + default_spec.sill_length_mm)).abs() < 1e-6,
        "sill extrusion length must follow sill_length_mm, bbox X max={}",
        sill_default.bbox_max[0]
    );

    let nine_spec = ChassisSpec {
        sill_hole_count: 9,
        ..default_spec
    };
    let sill_nine = build_rocker_sill(&nine_spec).expect("9-bore sill must build");
    let nine_faces = exact_cylindrical_faces(&sill_nine);
    assert!(
        nine_faces >= nine_spec.sill_hole_count,
        "sill_hole_count=9 must produce >= 9 exact cylindrical faces, got {nine_faces}"
    );
    assert!(
        nine_faces > exact_cylindrical_faces(&sill_default),
        "more bores must add exact cylindrical faces ({} vs {})",
        nine_faces,
        exact_cylindrical_faces(&sill_default)
    );
    assert!(
        sill_nine.volume_mm3 < sill_default.volume_mm3,
        "more bores must remove material: {} vs {}",
        sill_nine.volume_mm3,
        sill_default.volume_mm3
    );

    // Bore radius is threaded into the exact B-Rep: material removed scales with r^2.
    let wide_spec = ChassisSpec {
        sill_hole_radius_mm: 32.0,
        ..default_spec
    };
    let sill_wide = build_rocker_sill(&wide_spec).expect("wide-bore sill must build");
    let wide_removed = nominal_volume - sill_wide.volume_mm3;
    let expected_ratio = (32.0_f64 / 24.0).powi(2);
    let measured_ratio = wide_removed / default_removed;
    assert!(
        (measured_ratio - expected_ratio).abs() / expected_ratio < 0.03,
        "removed volume ratio {measured_ratio:.4} must follow (r2/r1)^2 = {expected_ratio:.4}"
    );

    // A longer sill must extend the body without changing its section height.
    let long_spec = ChassisSpec {
        sill_length_mm: 2100.0,
        ..default_spec
    };
    let sill_long = build_rocker_sill(&long_spec).expect("long sill must build");
    assert!((sill_long.bbox_max[0] - (1295.0 + 2100.0)).abs() < 1e-6);
    assert!(
        (sill_long.bbox_max[2] - sill_default.bbox_max[2]).abs() < 1e-6
            && (sill_long.bbox_min[2] - sill_default.bbox_min[2]).abs() < 1e-6,
        "sill length must not change the section Z band"
    );
}

#[test]
fn chassis_spec_wheelbase_and_tracks_drive_wheel_end_placements() {
    let default_spec = ChassisSpec::default();
    let placements = chassis_wheel_end_placements(&default_spec);
    assert_eq!(placements.len(), 18, "wheel-end table must keep all 18 occurrences");
    let find = |table: &[aether_app::chassis::ChassisPlacement], name: &str| -> [f64; 3] {
        table
            .iter()
            .find(|p| p.instance_name == name)
            .unwrap_or_else(|| panic!("missing wheel-end placement '{name}'"))
            .translation_mm
    };

    // Default spec reproduces the as-built 992 corner geometry.
    assert!((find(&placements, "Front_Knuckle_LH")[1] - (-660.0)).abs() < 1e-9);
    assert!((find(&placements, "Hub_Bearing_FL")[1] - (-714.0)).abs() < 1e-9);
    assert!((find(&placements, "Brake_Rotor_RL")[1] - (-735.0)).abs() < 1e-9);
    assert!((find(&placements, "Rear_Upright_LH")[0] - 3470.0).abs() < 1e-9);

    let longer = ChassisSpec {
        wheelbase_mm: 2600.0,
        ..default_spec
    };
    let long_placements = chassis_wheel_end_placements(&longer);
    assert!((find(&long_placements, "Rear_Upright_LH")[0] - 3620.0).abs() < 1e-9);
    assert!((find(&long_placements, "Hub_Bearing_RL")[0] - 3620.0).abs() < 1e-9);
    assert!((find(&long_placements, "Half_Shaft_CV_RL")[0] - 3620.0).abs() < 1e-9);
    assert!(
        (find(&long_placements, "Front_Knuckle_LH")[0] - 1020.0).abs() < 1e-9,
        "wheelbase must not move the front axle"
    );

    let wider = ChassisSpec {
        track_front_mm: 1620.0,
        track_rear_mm: 1600.0,
        ..default_spec
    };
    let wide_placements = chassis_wheel_end_placements(&wider);
    // Front hub |Y| = track/2 = 810; the hub bearing sits 76 mm inboard of the hub face.
    assert!((find(&wide_placements, "Hub_Bearing_FL")[1] - (-(810.0 - 76.0))).abs() < 1e-9);
    // Rear hub |Y| = 800; upright sits 145 mm inboard.
    assert!((find(&wide_placements, "Rear_Upright_LH")[1] - (-(800.0 - 145.0))).abs() < 1e-9);
    assert!(
        (find(&wide_placements, "Front_Knuckle_LH")[1] + 810.0 - 130.0).abs() < 1e-9,
        "front knuckle |Y| must follow track_front/2"
    );
}

// ---------------------------------------------------------------------------
// 3. Front jounce sweep is non-vacuous + negative control
// ---------------------------------------------------------------------------

#[test]
fn front_jounce_clearance_sweep_is_non_vacuous_with_negative_control() {
    let sweep = run_front_jounce_clearance_sweep().expect("jounce sweep must succeed");
    assert_eq!(sweep.clashes, 0, "nominal jounce sweep must not clash: {:?}", sweep);
    assert!(
        (sweep.min_clearance_mm - 30.0).abs() < 1e-6,
        "documented liner clearance is 30.0 mm, got {}",
        sweep.min_clearance_mm
    );
    assert!(
        (sweep.stroke_mm - FRONT_JOUNCE_STROKE_MM).abs() < 1e-6,
        "stroke {} must equal the 45 mm crank x2 travel",
        sweep.stroke_mm
    );
    assert!(
        sweep.traverses_obstacle_z,
        "sweep Z {:?} must traverse the obstacle Z {:?}",
        sweep.swept_z_mm, sweep.obstacle_z_mm
    );
    assert!(
        sweep.obstacles.iter().any(|n| n == "Front_Wheel_House_Liner_LH"),
        "liner must be one of the considered obstacles, got {:?}",
        sweep.obstacles
    );

    // NEGATIVE CONTROL: a blocker deliberately placed inside the swept wheel path
    // (30 mm further inboard than the real liner) must be detected.
    let (mut mech, wheel) = build_front_jounce_mechanism();
    mech.add_body(RigidBodyPart {
        id: 0,
        name: "Deliberate_Blocker".into(),
        is_ground: true,
        bbox_local_min: [1330.0, -900.0, 600.0],
        bbox_local_max: [1450.0, -700.0, 700.0],
        world_origin: [0.0; 3],
    });
    let sim = mech.step_crank_slider_and_detect_clash(180, wheel);
    assert!(
        !sim.clashes.is_empty(),
        "negative control: a blocker inside the swept path MUST be detected"
    );
    assert!(
        sim.clashes.iter().any(|c| c.body_b_name == "Deliberate_Blocker"),
        "blocker must be reported by name, got {:?}",
        sim.clashes.iter().map(|c| c.body_b_name.clone()).collect::<Vec<_>>()
    );
    assert_eq!(sim.min_clearance_mm, 0.0);
    assert_eq!(sim.dof_planar, sweep.dof_planar);
}

#[test]
fn jounce_sweep_with_real_damper_body_obstacle_is_the_binding_clearance() {
    let damper = front_damper_body_lh_obstacle();
    let liner = front_wheel_house_liner_obstacle();
    // The damper envelope derived from the actual strut placement must sit inside
    // the jounced tyre's Z band, overlap it in X, and be separated only in Y.
    assert!(
        damper.bbox_min[2] < 640.0 && damper.bbox_max[2] > 300.0,
        "damper body Z [{}, {}] must sit in the jounced tyre Z band",
        damper.bbox_min[2],
        damper.bbox_max[2]
    );
    assert!(damper.bbox_min[0] < FRONT_WHEEL_CENTER_LH_MM[0] + 340.0);
    assert!(damper.bbox_max[0] > FRONT_WHEEL_CENTER_LH_MM[0] - 340.0);

    let sweep = run_front_jounce_clearance_sweep_with_obstacles(std::slice::from_ref(&damper))
        .expect("jounce sweep with the real damper body must succeed");
    assert_eq!(sweep.clashes, 0, "nominal damper clearance must not clash");
    assert!(
        sweep.obstacles.iter().any(|n| n == "Front_Damper_Body_LH")
            && sweep.obstacles.iter().any(|n| n == "Front_Wheel_House_Liner_LH"),
        "both real obstacles must be considered, got {:?}",
        sweep.obstacles
    );
    // The binding clearance is the tyre-inner-sidewall -> damper-body Y gap.
    let tyre_inner_sidewall_y = FRONT_WHEEL_CENTER_LH_MM[1] + FRONT_TYRE_HALF_WIDTH_MM;
    let expected_gap = damper.bbox_min[1] - tyre_inner_sidewall_y;
    assert!(
        (sweep.min_clearance_mm - expected_gap).abs() < 1e-6,
        "reported clearance {} must equal the computed damper gap {} mm",
        sweep.min_clearance_mm,
        expected_gap
    );
    assert!(
        sweep.min_clearance_mm > 5.0
            && sweep.min_clearance_mm < liner.bbox_min[0] - (FRONT_WHEEL_CENTER_LH_MM[0] + 340.0),
        "damper body must be the binding (tighter) constraint: {} mm",
        sweep.min_clearance_mm
    );

    // An obstacle nowhere near the swept path must be rejected instead of
    // silently producing a meaningless clearance number.
    let far_away = JounceObstacle {
        name: "Far_Away_Obstacle".into(),
        bbox_min: [5000.0, 4000.0, 3000.0],
        bbox_max: [5100.0, 4100.0, 3100.0],
    };
    assert!(
        run_front_jounce_clearance_sweep_with_obstacles(&[far_away]).is_err(),
        "an obstacle 4 m away from the swept path must fail the proximity validation"
    );
}

// ---------------------------------------------------------------------------
// 4. Turbofan parametric spec -> geometry / placements / tip clearance
// ---------------------------------------------------------------------------

#[test]
fn turbofan_spec_threads_fan_diameter_and_blade_count() {
    let default_spec = TurbofanSpec::default();
    let default_blade = build_fan_blade(&default_spec).expect("default blade must build");
    assert!(
        (default_blade.bbox_max[2] - default_spec.fan_tip_radius_mm()).abs() < 1e-6,
        "default blade bbox tip radius {} must equal fan_diameter/2 {}",
        default_blade.bbox_max[2],
        default_spec.fan_tip_radius_mm()
    );

    let big_spec = TurbofanSpec {
        fan_diameter_mm: 1600.0,
        ..default_spec
    };
    let big_blade = build_fan_blade(&big_spec).expect("1600 mm fan blade must build");
    assert!(
        (big_blade.bbox_max[2] - 800.0).abs() < 1e-6,
        "fan_diameter=1600 must give a 800 mm tip radius, got {}",
        big_blade.bbox_max[2]
    );
    assert!(
        fan_blade_max_radius_mm(&big_blade) > fan_blade_max_radius_mm(&default_blade) + 40.0,
        "larger fan diameter must grow the measured geometric tip radius"
    );

    // blade_count -> fan blade occurrence count in the placement table.
    let default_placements = turbofan_placements(&default_spec);
    let blades_default = default_placements
        .iter()
        .filter(|p| p.part_number == "CFM-FBL-03")
        .count();
    assert_eq!(blades_default, default_spec.blade_count);
    // 104 occurrences: 2 nose/fan-hub + blades + 3 LPC + 1 OGV + 2 spools + 30 bearing
    // parts + 5 HPC + 2 cutaway cases + 12 injectors + 4 turbine rotors + 2 exhaust +
    // 1 nacelle + 4 gearbox/tower/gears + 2 tubes + 2 springs + 12 flange bolts.
    assert_eq!(
        default_placements.len(),
        104,
        "default occurrence table size must be unchanged by the parametric refactor"
    );

    let mut blade24 = default_spec;
    blade24.blade_count = 24;
    let placements24 = turbofan_placements(&blade24);
    let blades24 = placements24.iter().filter(|p| p.part_number == "CFM-FBL-03").count();
    assert_eq!(blades24, 24);
    assert_eq!(placements24.len(), default_placements.len() + 4);

    // Fan blade angles are spread evenly over 360 degrees for the configured count.
    let blade_angles: Vec<f64> = placements24
        .iter()
        .filter(|p| p.part_number == "CFM-FBL-03")
        .map(|p| p.rotation_deg[0])
        .collect();
    let pitch = 360.0 / 24.0;
    assert!((blade_angles[1] - blade_angles[0] - pitch).abs() < 1e-9);
    assert!((blade_angles[23] - 345.0).abs() < 1e-9);

    // Invalid specs must be rejected instead of silently building nonsense.
    assert!(TurbofanSpec {
        fan_diameter_mm: 10.0,
        ..default_spec
    }
    .validate()
    .is_err());
    assert!(TurbofanSpec {
        blade_count: 2,
        ..default_spec
    }
    .validate()
    .is_err());
}

#[test]
fn fan_tip_clearance_sweep_is_positive_by_default_and_detects_oversized_blade() {
    let spec = TurbofanSpec::default();
    let blade = build_fan_blade(&spec).expect("default blade must build");
    let tip_r = fan_blade_max_radius_mm(&blade);
    let root_r = blade.bbox_min[2].max(1.0);

    let sweep = sweep_fan_tip_clearance(spec.nacelle_inner_radius_mm(), tip_r, spec.blade_count, root_r, 72)
        .expect("nominal tip clearance sweep must run");
    assert_eq!(sweep.steps, 72);
    assert_eq!(sweep.clashes, 0, "nominal fan must clear the cowl: {sweep:?}");
    assert!(
        sweep.min_clearance_mm > 10.0,
        "nominal min tip clearance must be a documented positive value, got {}",
        sweep.min_clearance_mm
    );
    assert!(
        sweep.min_clearance_mm < FAN_TIP_CLEARANCE_NOMINAL_MM,
        "centrifugal growth + tolerance stack must eat into the nominal {} mm clearance, got {}",
        FAN_TIP_CLEARANCE_NOMINAL_MM,
        sweep.min_clearance_mm
    );
    assert!(
        sweep.centrifugal_growth_mm > 0.5 && sweep.centrifugal_growth_mm < 3.0,
        "Ti-6Al-4V centrifugal tip growth at N1 redline must be sub-mm..few-mm, got {}",
        sweep.centrifugal_growth_mm
    );
    // Growth must grow with tip speed: doubling rpm quadruples the growth.
    let g1 = centrifugal_tip_growth_mm(218.0, 756.0, 5384.0, 4430.0, 113.8e9);
    let g2 = centrifugal_tip_growth_mm(218.0, 756.0, 10768.0, 4430.0, 113.8e9);
    assert!((g2 / g1 - 4.0).abs() < 1e-6, "growth must scale with rpm^2");

    // An oversized blade (1600 mm fan tip) against the *nominal* 796 mm barrel MUST clash.
    let oversized_spec = TurbofanSpec {
        fan_diameter_mm: 1600.0,
        ..spec
    };
    let oversized_blade = build_fan_blade(&oversized_spec).expect("oversized blade must build");
    let oversized_sweep = sweep_fan_tip_clearance(
        spec.nacelle_inner_radius_mm(),
        fan_blade_max_radius_mm(&oversized_blade),
        20,
        oversized_blade.bbox_min[2].max(1.0),
        72,
    )
    .expect("oversized sweep must run");
    assert!(
        oversized_sweep.clashes > 0,
        "an oversized blade MUST report a clash, got {oversized_sweep:?}"
    );
    assert!(oversized_sweep.min_clearance_mm <= 0.0);

    // Degenerate inputs must be rejected.
    assert!(sweep_fan_tip_clearance(0.0, 756.0, 20, 218.0, 72).is_err());
    assert!(sweep_fan_tip_clearance(796.0, 756.0, 0, 218.0, 72).is_err());
}

// ---------------------------------------------------------------------------
// 5. Porsche parametric spec -> placements
// ---------------------------------------------------------------------------

#[test]
fn porsche_spec_threads_wheelbase_track_and_ride_height() {
    let default_spec = PorscheSpec::default();
    let default_placements = porsche_placements(&default_spec);
    assert_eq!(default_placements.len(), 37);
    let find = |table: &[aether_app::porsche911::PorschePlacement], name: &str| {
        table
            .iter()
            .find(|p| p.instance_name == name)
            .unwrap_or_else(|| panic!("missing Porsche placement '{name}'"))
            .clone()
    };

    // Default spec reproduces the as-built 992 packaging.
    assert!((find(&default_placements, "Tire_FL_20in").translation_mm[0] - 1020.0).abs() < 1e-9);
    assert!((find(&default_placements, "Tire_RL_21in").translation_mm[0] - 3470.0).abs() < 1e-9);
    assert!((find(&default_placements, "Tire_FL_20in").translation_mm[1] + 790.0).abs() < 1e-9);
    assert!((find(&default_placements, "Tire_RL_21in").translation_mm[1] + 785.0).abs() < 1e-9);

    // Wheelbase moves the rear axle (and rear-mounted occurrences) forward, never
    // the wheel/brake ground height.
    let longer_spec = PorscheSpec {
        wheelbase_mm: 2550.0,
        ..default_spec
    };
    let longer = porsche_placements(&longer_spec);
    assert!((find(&longer, "Tire_RL_21in").translation_mm[0] - 3570.0).abs() < 1e-9);
    assert!((find(&longer, "Tire_FL_20in").translation_mm[0] - 1020.0).abs() < 1e-9);
    assert!((find(&longer, "Flat6_Boxer_Engine").translation_mm[0] - 3780.0).abs() < 1e-9);
    assert!((find(&longer, "Rear_LED_Lightbar").translation_mm[0] - 4598.0).abs() < 1e-9);

    // Track widens both corners; the rear axle keeps its 10 mm staggered narrowing.
    let wider_spec = PorscheSpec {
        track_mm: 1600.0,
        ..default_spec
    };
    let wider = porsche_placements(&wider_spec);
    assert!((find(&wider, "Tire_FL_20in").translation_mm[1] + 800.0).abs() < 1e-9);
    assert!((find(&wider, "Tire_RL_21in").translation_mm[1] + 795.0).abs() < 1e-9);
    assert!((find(&wider, "Brake_Rotor_FL").translation_mm[1] + 750.0).abs() < 1e-9);

    // Ride height raises the body, not the wheels.
    let raised_spec = PorscheSpec {
        ride_height_mm: 145.0,
        ..default_spec
    };
    let raised = porsche_placements(&raised_spec);
    assert!((find(&raised, "Chassis_Monocoque").translation_mm[2] - 20.0).abs() < 1e-9);
    assert!((find(&raised, "Cabin_Greenhouse_Roof").translation_mm[2] - 20.0).abs() < 1e-9);
    assert!((find(&raised, "Tire_FL_20in").translation_mm[2] - 340.0).abs() < 1e-9);
    assert!((find(&raised, "Brake_Caliper_FL").translation_mm[2] - 480.0).abs() < 1e-9);
}
