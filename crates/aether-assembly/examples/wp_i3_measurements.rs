//! WP-I3 measurement probe: prints the *actual* residuals and pose errors behind the three
//! acceptance witnesses, so the evidence directory carries measured numbers instead of only
//! "the assertion passed".
//!
//! Run with:
//! `cargo run -p aether-assembly --example wp_i3_measurements`
//!
//! Every printed value is re-derived from the public solver/mechanism/tree API; the example fails
//! loudly (panic) if any documented acceptance bound is violated, so a drift in the numbers cannot
//! be hidden by a fresh log.

use aether_assembly::constraint_solver::SolveOptions;
use aether_assembly::dof_solver::{diagnose_dof, solve_assembly, DofOptions};
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use aether_assembly::mechanism::{MechanismDriver, PlanarBody, PlanarJoint, PlanarMechanism, PlanarPose};
use aether_assembly::tree::{transform_translation, AssemblyTree};
use nalgebra::{Isometry3, Point3, Translation3, Unit, UnitQuaternion, Vector3};

fn part(name: &str, grounded: bool, pose: Isometry3<f64>) -> AssemblyPartInstance {
    AssemblyPartInstance {
        id: 0,
        name: name.to_string(),
        part_number: name.to_string(),
        is_grounded: grounded,
        pose,
        local_bbox_min: [-50.0, -50.0, -50.0],
        local_bbox_max: [50.0, 50.0, 50.0],
        local_triangles: Vec::new(),
    }
}

const POINTS: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [25.0, 0.0, 0.0], [0.0, 20.0, 0.0]];

fn three_part(pose_b: &Isometry3<f64>, pose_c: &Isometry3<f64>) -> AssemblyGraph {
    let mut graph = AssemblyGraph::default();
    graph.add_part(part("BASE", true, Isometry3::identity()));
    graph.add_part(part("LINK-B", false, Isometry3::identity()));
    graph.add_part(part("LINK-C", false, Isometry3::identity()));
    for point in POINTS {
        let world = pose_b.transform_point(&Point3::from(point)).coords;
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 0,
            local_pt_a: [world.x, world.y, world.z],
            part_b: 1,
            local_pt_b: point,
        });
    }
    for point in POINTS {
        let world_c = pose_c.transform_point(&Point3::from(point)).coords;
        let local_b = pose_b.inverse_transform_point(&Point3::from(world_c)).coords;
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 1,
            local_pt_a: [local_b.x, local_b.y, local_b.z],
            part_b: 2,
            local_pt_b: point,
        });
    }
    graph
}

fn desired_poses() -> (Isometry3<f64>, Isometry3<f64>) {
    let rotation_b = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.2, 0.3, 0.9)), 0.55);
    let pose_b = Isometry3::from_parts(Translation3::new(40.0, 25.0, 15.0), rotation_b);
    let rotation_c = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(-0.4, 0.7, 0.2)), -0.75);
    let pose_c = Isometry3::from_parts(Translation3::new(95.0, 60.0, 5.0), rotation_c);
    (pose_b, pose_c)
}

/// Wrap an angle difference into (-pi, pi].
fn wrap(angle: f64) -> f64 {
    let two_pi = std::f64::consts::TAU;
    let mut wrapped = (angle + std::f64::consts::PI).rem_euclid(two_pi) - std::f64::consts::PI;
    if wrapped <= -std::f64::consts::PI {
        wrapped += two_pi;
    }
    wrapped
}

fn main() {
    let options = SolveOptions::default();
    println!("== WP-I3 measurement probe (max residual / pose error, mm and rad) ==");

    // ---- 1. three-part assembly solver -------------------------------------------------------
    let (pose_b, pose_c) = desired_poses();
    let mut graph = three_part(&pose_b, &pose_c);
    let initial = aether_assembly::dof_solver::measure_assembly_residuals(&graph);
    let report = solve_assembly(&mut graph, &options).expect("three-part assembly must solve");
    let translation_error_b = (graph.parts[1].pose.translation.vector - pose_b.translation.vector).norm();
    let translation_error_c = (graph.parts[2].pose.translation.vector - pose_c.translation.vector).norm();
    let rotation_error_b = graph.parts[1].pose.rotation.angle_to(&pose_b.rotation);
    let rotation_error_c = graph.parts[2].pose.rotation.angle_to(&pose_c.rotation);
    println!("\n[1] dof_solver_converges_3parts");
    println!("    initial max residual      : {:.6e} mm", initial.max_residual_mm);
    println!("    solver iterations         : {}", report.iterations);
    println!(
        "    relative residual         : {:.6e}  (criterion 1e-6)",
        report.residuals.relative_residual
    );
    println!(
        "    max residual              : {:.6e} mm (criterion 1e-6)",
        report.residuals.max_residual_mm
    );
    println!(
        "    per-mate residuals (mm)   : {:?}",
        report.residuals.per_group_residuals_mm
    );
    println!("    LINK-B translation error  : {:.6e} mm", translation_error_b);
    println!("    LINK-B rotation error     : {:.6e} rad", rotation_error_b);
    println!("    LINK-C translation error  : {:.6e} mm", translation_error_c);
    println!("    LINK-C rotation error     : {:.6e} rad", rotation_error_c);
    assert!(report.residuals.relative_residual <= 1e-6);
    assert!(report.residuals.max_residual_mm <= 1e-6);
    assert!(translation_error_b <= 1e-6 && translation_error_c <= 1e-6);
    assert!(rotation_error_b <= 1e-6 && rotation_error_c <= 1e-6);

    // ---- 2. DOF diagnosis -------------------------------------------------------------------
    let diagnosis = diagnose_dof(&graph, &DofOptions::default());
    println!("\n[2] dof_diagnosis_reports_degrees_of_freedom (solved 3-part assembly)");
    println!("    total DOF                 : {}", diagnosis.total_dof);
    println!("    grounded DOF              : {}", diagnosis.grounded_dof);
    println!("    movable DOF               : {}", diagnosis.movable_dof);
    println!("    independent constraints   : {}", diagnosis.independent_constraints);
    println!("    redundancy                : {}", diagnosis.redundancy);
    println!("    remaining DOF             : {}", diagnosis.remaining_dof);
    println!("    free-motion DOF           : {}", diagnosis.free_motion_dof);
    println!(
        "    over/under constrained    : {}/{}",
        diagnosis.over_constrained, diagnosis.under_constrained
    );
    assert_eq!(diagnosis.remaining_dof, 0);
    assert!(diagnosis.conflicted_mates.is_empty());

    let mut partially_constrained = AssemblyGraph::default();
    partially_constrained.add_part(part("BASE", true, Isometry3::identity()));
    partially_constrained.add_part(part("LINK-B", false, Isometry3::identity()));
    partially_constrained.add_part(part("LINK-C", false, Isometry3::identity()));
    for (a, b) in [(0usize, 1usize), (1, 2)] {
        partially_constrained.add_mate(MateConstraint::CoincidentPoints {
            part_a: a,
            local_pt_a: [0.0, 0.0, 0.0],
            part_b: b,
            local_pt_b: [0.0, 0.0, 0.0],
        });
    }
    let partial = diagnose_dof(&partially_constrained, &DofOptions::default());
    println!("\n[2b] DOF diagnosis (three parts, one point mate per pair)");
    println!(
        "    18 total - 6 grounded - {} independent = {} remaining (expected 6)",
        partial.independent_constraints, partial.remaining_dof
    );
    println!("    under_constrained         : {}", partial.under_constrained);
    println!("    free-motion parts         : {:?}", partial.free_motion_parts);
    assert_eq!(partial.total_dof, 18);
    assert_eq!(partial.remaining_dof, 18 - 6 - 6);

    let mut conflicting = AssemblyGraph::default();
    conflicting.add_part(part("BASE", true, Isometry3::identity()));
    conflicting.add_part(part("LINK-B", false, Isometry3::identity()));
    conflicting.add_part(part("LINK-C", false, Isometry3::identity()));
    conflicting.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    for distance in [10.0, 20.0] {
        conflicting.add_mate(MateConstraint::DistancePoints {
            part_a: 1,
            local_pt_a: [0.0, 0.0, 0.0],
            part_b: 2,
            local_pt_b: [0.0, 0.0, 0.0],
            distance_mm: distance,
        });
    }
    let conflict = diagnose_dof(&conflicting, &DofOptions::default());
    println!("\n[2c] over-constrained conflict fixture");
    println!("    over_constrained          : {}", conflict.over_constrained);
    println!("    redundancy                : {}", conflict.redundancy);
    println!("    redundant mates           : {:?}", conflict.redundant_mates);
    println!(
        "    conflicted mates          : {:?}",
        conflict
            .conflicted_mates
            .iter()
            .map(|c| (c.mate_index, c.inconsistency_mm))
            .collect::<Vec<_>>()
    );
    assert!(conflict.over_constrained);
    assert!(conflict.conflicted_mates.len() >= 2);
    let failure = solve_assembly(&mut conflicting, &options).expect_err("conflicting mates must fail");
    println!(
        "    solve failure residual    : {:.6e} mm ({}), suggestion: {}",
        failure.residuals.max_residual_mm,
        failure.kind_string(),
        failure.suggestion.chars().take(60).collect::<String>()
    );
    assert!(failure.residuals.max_residual_mm > 1.0);

    // ---- 3. crank-rocker mechanism ----------------------------------------------------------
    const A: f64 = 30.0;
    const B: f64 = 120.0;
    const C: f64 = 90.0;
    const D: f64 = 140.0;
    let mut mechanism = PlanarMechanism::new("crank-rocker");
    mechanism.add_body(PlanarBody::new("ground", true, PlanarPose::identity()));
    mechanism.add_body(PlanarBody::new("crank", false, PlanarPose::new(0.0, 0.0, 0.2)));
    mechanism.add_body(PlanarBody::new("coupler", false, PlanarPose::new(35.0, 10.0, 0.7)));
    mechanism.add_body(PlanarBody::new("rocker", false, PlanarPose::new(D, 0.0, 1.1)));
    mechanism.add_joint(PlanarJoint::Revolute {
        body_a: 0,
        anchor_a: [0.0, 0.0],
        body_b: 1,
        anchor_b: [0.0, 0.0],
    });
    mechanism.add_joint(PlanarJoint::Revolute {
        body_a: 1,
        anchor_a: [A, 0.0],
        body_b: 2,
        anchor_b: [0.0, 0.0],
    });
    mechanism.add_joint(PlanarJoint::Revolute {
        body_a: 2,
        anchor_a: [B, 0.0],
        body_b: 3,
        anchor_b: [C, 0.0],
    });
    mechanism.add_joint(PlanarJoint::Revolute {
        body_a: 3,
        anchor_a: [0.0, 0.0],
        body_b: 0,
        anchor_b: [D, 0.0],
    });
    mechanism.add_driver(MechanismDriver::Rotation {
        body: 1,
        angle_rad: 0.0,
    });
    let mut initial_mechanism = mechanism.clone();
    let mut previous: Option<Vec<PlanarPose>> = None;
    let mut branch: Option<usize> = None;
    println!("\n[3] mechanism_kinematics_crank_rocker");
    println!("    driver(deg) | residual(mm) | rocker analytic(rad) | solved(rad) | abs error(rad)");
    for angle_deg in [0.0_f64, 37.0, 90.0, 143.0, 180.0, 217.0, 270.0, 330.0, 359.0] {
        if let Some(poses) = &previous {
            initial_mechanism.set_poses(poses).expect("one pose per body");
        }
        let theta = angle_deg.to_radians();
        let solution = initial_mechanism
            .solve_at_driver_angle(0, theta, &options)
            .expect("crank-rocker must solve");
        let candidates = {
            let ax = A * theta.cos();
            let ay = A * theta.sin();
            let dx = ax - D;
            let dy = ay;
            let r = dx.hypot(dy);
            let k = (r * r + C * C - B * B) / (2.0 * C);
            let beta = (k / r).clamp(-1.0, 1.0).acos();
            let alpha = dy.atan2(dx);
            [alpha + beta, alpha - beta]
        };
        let solved = solution.poses[3].theta_rad;
        let selected = *branch.get_or_insert_with(|| {
            if wrap(solved - candidates[0]).abs() <= wrap(solved - candidates[1]).abs() {
                0
            } else {
                1
            }
        });
        let analytic = candidates[selected];
        let error = wrap(solved - analytic).abs();
        println!(
            "    {:>10.1} | {:>11.3e} | {:>20.12} | {:>11.12} | {:.3e}",
            angle_deg, solution.report.residuals.max_residual_mm, analytic, solved, error
        );
        assert!(solution.report.residuals.max_residual_mm <= 1e-6);
        assert!(error <= 1e-6);
        previous = Some(solution.poses);
    }

    // ---- 4. review P2 regressions: direction semantics, singular angles, absolute bound ---------
    println!("\n[4] review P2-1: plane mate direction semantics (anti-parallel required)");
    let mut plane_graph = AssemblyGraph::default();
    plane_graph.add_part(part("BASE", true, Isometry3::identity()));
    plane_graph.add_part(part(
        "FLAP",
        false,
        Isometry3::from_parts(
            Translation3::new(0.0, 0.0, 20.0),
            UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::x()), 0.4),
        ),
    ));
    plane_graph.add_mate(MateConstraint::CoincidentPlanes {
        part_a: 0,
        local_origin_a: [0.0, 0.0, 50.0],
        local_normal_a: [0.0, 0.0, 1.0],
        part_b: 1,
        local_origin_b: [0.0, 0.0, 0.0],
        local_normal_b: [0.0, 0.0, 1.0],
    });
    let plane_report = solve_assembly(&mut plane_graph, &options).expect("anti-parallel flip must solve");
    let normal_dot = plane_graph.parts[0]
        .pose
        .transform_vector(&Vector3::z())
        .normalize()
        .dot(&plane_graph.parts[1].pose.transform_vector(&Vector3::z()).normalize());
    println!(
        "    tilted start (dot=+0.921) -> solved dot = {normal_dot:.9}, residual = {:.3e} mm, iterations = {}",
        plane_report.residuals.max_residual_mm, plane_report.iterations
    );
    assert!(
        normal_dot <= -0.999999,
        "plane mate must converge anti-parallel, got {normal_dot}"
    );

    let mut parallel_graph = AssemblyGraph::default();
    parallel_graph.add_part(part("BASE", true, Isometry3::identity()));
    parallel_graph.add_part(part("FLAP", false, Isometry3::identity()));
    parallel_graph.add_mate(MateConstraint::CoincidentPlanes {
        part_a: 0,
        local_origin_a: [0.0, 0.0, 50.0],
        local_normal_a: [0.0, 0.0, 1.0],
        part_b: 1,
        local_origin_b: [0.0, 0.0, 50.0],
        local_normal_b: [0.0, 0.0, 1.0],
    });
    let parallel_failure =
        solve_assembly(&mut parallel_graph, &options).expect_err("exact parallel start is ambiguous");
    println!(
        "    exact-parallel start      -> explicit {}: {}",
        parallel_failure.kind_string(),
        parallel_failure.reason.chars().take(96).collect::<String>()
    );

    println!("\n[5] review P2-2: angle mate singular targets");
    let mut angle_graph = AssemblyGraph::default();
    angle_graph.add_part(part("BASE", true, Isometry3::identity()));
    angle_graph.add_part(part(
        "FLAP",
        false,
        Isometry3::from_parts(
            Translation3::new(0.0, 0.0, 30.0),
            UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::x()), std::f64::consts::PI),
        ),
    ));
    angle_graph.add_mate(MateConstraint::AngleBetweenPlanes {
        part_a: 0,
        local_normal_a: [0.0, 0.0, 1.0],
        part_b: 1,
        local_normal_b: [0.0, 0.0, 1.0],
        angle_deg: 0.0,
    });
    let angle_failure = solve_assembly(&mut angle_graph, &options).expect_err("a 0 degree target is ambiguous");
    println!(
        "    0 deg target, anti start  -> explicit {}: {}",
        angle_failure.kind_string(),
        angle_failure.reason.chars().take(96).collect::<String>()
    );

    println!("\n[6] review P2-3: nested assembly-tree write-back (world vs parent-local)");
    let mut nested_graph = AssemblyGraph::default();
    nested_graph.add_part(part("BASE", true, Isometry3::identity()));
    nested_graph.add_part(part(
        "LINK",
        false,
        Isometry3::from_parts(Translation3::new(10.0, 0.0, 0.0), Default::default()),
    ));
    nested_graph.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [10.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    solve_assembly(&mut nested_graph, &options).expect("nested fixture must solve");
    let mut nested_tree = AssemblyTree::new_product("ASM-NESTED");
    let root = nested_tree.root_id();
    nested_tree
        .add_part(
            root,
            "BASE",
            Some("BASE-001"),
            aether_assembly::tree::identity_transform(),
        )
        .expect("base leaf");
    let frame = nested_tree
        .add_group(
            root,
            "FRAME",
            aether_assembly::tree::translation_transform([0.0, 0.0, 100.0]),
        )
        .expect("frame group");
    let link = nested_tree
        .add_part(
            frame,
            "LINK",
            Some("LINK-002"),
            aether_assembly::tree::identity_transform(),
        )
        .expect("link leaf");
    nested_tree.apply_assembly_poses(&nested_graph).expect("write-back");
    let nested_world = nested_tree.world_transform(link).expect("world");
    let nested_local = nested_tree.node(link).expect("node").local_transform;
    println!(
        "    solved world (10,0,0) -> leaf local {:?}, composed world {:?}",
        transform_translation(&nested_local),
        transform_translation(&nested_world)
    );
    let world = transform_translation(&nested_world);
    let local = transform_translation(&nested_local);
    assert!((world[0] - 10.0).abs() <= 1e-6 && world[2].abs() <= 1e-6);
    assert!((local[2] + 100.0).abs() <= 1e-6);

    println!("\n[7] review P2-4: absolute residual bound (relative criterion alone is not enough)");
    #[derive(Clone)]
    struct HugeScale {
        value: f64,
    }
    impl aether_assembly::constraint_solver::ConstraintSystem for HugeScale {
        fn variable_count(&self) -> usize {
            1
        }
        fn residuals(&self) -> Vec<aether_assembly::constraint_solver::ScalarRow> {
            vec![
                aether_assembly::constraint_solver::ScalarRow {
                    value_mm: self.value,
                    group: 0,
                },
                aether_assembly::constraint_solver::ScalarRow {
                    value_mm: self.value - 0.5,
                    group: 1,
                },
            ]
        }
        fn jacobian(&self) -> nalgebra::DMatrix<f64> {
            nalgebra::DMatrix::from_row_slice(2, 1, &[1.0, 1.0])
        }
        fn apply_delta(&mut self, delta: &nalgebra::DVector<f64>) {
            self.value += delta[0];
        }
        fn characteristic_length_mm(&self) -> f64 {
            1.0e6
        }
    }
    let mut huge = HugeScale { value: 0.0 };
    let huge_failure = aether_assembly::constraint_solver::solve(&mut huge, &options)
        .expect_err("relative 2.5e-7 must not mask a 0.25 mm absolute residual");
    println!(
        "    relative {:.3e} / absolute {:.6} mm -> {} (absolute bound {:.1e} mm enforced)",
        huge_failure.residuals.relative_residual,
        huge_failure.residuals.max_residual_mm,
        huge_failure.kind_string(),
        options.absolute_tolerance_mm
    );
    assert!(huge_failure.residuals.max_residual_mm > 0.1);
}

/// Tiny helper so the probe can print the failure kind without importing the enum publicly twice.
trait FailureKindText {
    fn kind_string(&self) -> String;
}

impl FailureKindText for aether_assembly::constraint_solver::SolveFailure {
    fn kind_string(&self) -> String {
        format!("{:?}", self.kind)
    }
}
