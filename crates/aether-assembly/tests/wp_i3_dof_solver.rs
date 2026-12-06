//! WP-I3 / M16 — acceptance tests of the assembly constraint solver and the DOF diagnosis.
//!
//! The three product claims of this work package are pinned here:
//!
//! * `dof_solver_converges_3parts` — a three-part assembly with known closed-form poses is solved
//!   from a deliberately wrong initial state; every mate residual must be below `1e-6` and both
//!   moving parts must land on the analytic pose to `1e-6` (translation in mm, rotation in rad).
//! * `dof_diagnosis_reports_degrees_of_freedom` — for a three-part assembly the diagnosis reports
//!   `18 = 6 + 6 + 6` total DOF, subtracts the six independent constraint equations and reports the
//!   analytic remaining DOF (`18 − 6 − 6 = 6`); a conflicting over-constrained assembly is reported
//!   with its conflict instead of being silently "solved".
//! * `dof_solver_reports_nonconvergence_instead_of_fake_convergence` — an inconsistent mate set
//!   returns `Err` with the last residual and a suggestion; it never returns `Ok` with a large
//!   residual.
//!
//! No assertion here is loosened by the implementation: the analytic poses are constructed with
//! `nalgebra` in the test, independent of the crate's solver.

use aether_assembly::constraint_solver::{SolveFailureKind, SolveOptions};
use aether_assembly::dof_solver::{diagnose_dof, solve_assembly, DofOptions};
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use nalgebra::{Isometry3, Translation3, Unit, UnitQuaternion, Vector3};

const TOL: f64 = 1e-6;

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

fn identity_part(name: &str, grounded: bool) -> AssemblyPartInstance {
    part(name, grounded, Isometry3::identity())
}

fn assert_pose_matches(actual: &Isometry3<f64>, expected: &Isometry3<f64>, what: &str) {
    let translation_error = (actual.translation.vector - expected.translation.vector).norm();
    assert!(
        translation_error <= TOL,
        "{what}: translation error {translation_error:e} mm > {TOL:e} (actual {:?}, expected {:?})",
        actual.translation.vector,
        expected.translation.vector
    );
    let rotation_error = actual.rotation.angle_to(&expected.rotation);
    assert!(
        rotation_error <= TOL,
        "{what}: rotation error {rotation_error:e} rad > {TOL:e}"
    );
}

/// The desired (analytic) pose of part B and C in the three-part witness.
fn desired_poses() -> (Isometry3<f64>, Isometry3<f64>) {
    let rotation_b = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(0.2, 0.3, 0.9)), 0.55);
    let pose_b = Isometry3::from_parts(Translation3::new(40.0, 25.0, 15.0), rotation_b);
    let rotation_c = UnitQuaternion::from_axis_angle(&Unit::new_normalize(Vector3::new(-0.4, 0.7, 0.2)), -0.75);
    let pose_c = Isometry3::from_parts(Translation3::new(95.0, 60.0, 5.0), rotation_c);
    (pose_b, pose_c)
}

/// Three non-collinear local points used to pin a rigid part by three point-coincidence mates.
const THREE_POINTS: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [25.0, 0.0, 0.0], [0.0, 20.0, 0.0]];

/// Grounded base + two fully located parts (three non-collinear point mates each).
///
/// Note that three point coincidences pin 6 DOF with 9 scalar equations: the assembly is
/// *consistent but equation-redundant*, which is exactly what the DOF diagnosis must disclose.
fn three_part_pinned_assembly() -> (AssemblyGraph, Isometry3<f64>, Isometry3<f64>) {
    let (pose_b, pose_c) = desired_poses();
    let mut graph = AssemblyGraph::default();
    graph.add_part(identity_part("BASE", true));
    graph.add_part(identity_part("LINK-B", false));
    graph.add_part(identity_part("LINK-C", false));

    // BASE (identity pose, grounded) → LINK-B: three point mates.
    for point in THREE_POINTS {
        let world = pose_b.transform_point(&nalgebra::Point3::from(point)).coords;
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 0,
            local_pt_a: [world.x, world.y, world.z],
            part_b: 1,
            local_pt_b: point,
        });
    }
    // LINK-B → LINK-C: three point mates, expressed in B's local frame.
    for point in THREE_POINTS {
        let world_c = pose_c.transform_point(&nalgebra::Point3::from(point)).coords;
        let local_b = pose_b.inverse_transform_point(&nalgebra::Point3::from(world_c)).coords;
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 1,
            local_pt_a: [local_b.x, local_b.y, local_b.z],
            part_b: 2,
            local_pt_b: point,
        });
    }
    (graph, pose_b, pose_c)
}

/// Completion criterion 1: a 3-part assembly converges to the analytic poses at residual < 1e-6.
#[test]
fn dof_solver_converges_3parts() {
    let (mut graph, pose_b, pose_c) = three_part_pinned_assembly();
    let options = SolveOptions::default();
    let dof_options = DofOptions::default();

    // The initial state is deliberately wrong: the parts sit at the origin with identity rotation.
    let initial = aether_assembly::dof_solver::measure_assembly_residuals(&graph);
    assert!(
        initial.max_residual_mm > 10.0,
        "the witness must start from a genuinely violated assembly, got max residual {} mm",
        initial.max_residual_mm
    );

    let report = solve_assembly(&mut graph, &options).expect("the three-part assembly is solvable");
    assert!(
        report.iterations >= 1,
        "a violated assembly must take at least one solver iteration"
    );
    assert!(
        report.residuals.relative_residual <= TOL,
        "declared convergence criterion relative residual {} > {TOL:e}",
        report.residuals.relative_residual
    );
    assert!(
        report.residuals.max_residual_mm <= TOL,
        "every mate residual must be below {TOL:e} mm, got {} mm",
        report.residuals.max_residual_mm
    );
    assert!(
        report
            .residuals
            .per_group_residuals_mm
            .iter()
            .all(|residual| *residual <= TOL),
        "per-mate residuals {:?} must all be <= {TOL:e} mm",
        report.residuals.per_group_residuals_mm
    );

    // Analitic poses: the solver must land on the constructed rigid poses of the moving parts.
    assert_pose_matches(&graph.parts[1].pose, &pose_b, "LINK-B solved pose");
    assert_pose_matches(&graph.parts[2].pose, &pose_c, "LINK-C solved pose");
    // The grounded base never moves.
    assert_pose_matches(&graph.parts[0].pose, &Isometry3::identity(), "grounded BASE pose");

    // Re-measuring the graph must agree with the solver's own report (no reporting drift).
    let re_measured = aether_assembly::dof_solver::measure_assembly_residuals(&graph);
    assert!(
        (re_measured.max_residual_mm - report.residuals.max_residual_mm).abs() <= TOL,
        "re-measured residual {} mm disagrees with the solver report {} mm",
        re_measured.max_residual_mm,
        report.residuals.max_residual_mm
    );

    // The solved configuration is fully determined (no remaining DOF) and conflict-free.
    let diagnosis = diagnose_dof(&graph, &dof_options);
    assert_eq!(
        diagnosis.remaining_dof, 0,
        "a three-point-pinned part has no remaining DOF"
    );
    assert!(
        diagnosis.conflicted_mates.is_empty(),
        "a consistent assembly must not report conflicting mates: {:?}",
        diagnosis.conflicted_mates
    );
}

/// Completion criterion 2: the DOF diagnosis reports 6+6+6 − constraints and finds the conflict.
#[test]
fn dof_diagnosis_reports_degrees_of_freedom() {
    let options = DofOptions::default();

    // ---- scenario A: three parts, one grounded, two independent point mates => 6 DOF left.
    let mut graph = AssemblyGraph::default();
    graph.add_part(identity_part("BASE", true));
    graph.add_part(identity_part("LINK-B", false));
    graph.add_part(identity_part("LINK-C", false));
    graph.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    graph.add_mate(MateConstraint::CoincidentPoints {
        part_a: 1,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 2,
        local_pt_b: [0.0, 0.0, 0.0],
    });

    let diagnosis = diagnose_dof(&graph, &options);
    assert_eq!(diagnosis.part_count, 3);
    assert_eq!(diagnosis.total_dof, 6 + 6 + 6, "three rigid parts have 18 DOF in space");
    assert_eq!(diagnosis.grounded_dof, 6, "one grounded part removes 6 DOF");
    assert_eq!(diagnosis.movable_dof, 12);
    assert_eq!(
        diagnosis.independent_constraints, 6,
        "two point coincidences are six independent scalar equations"
    );
    assert_eq!(
        diagnosis.remaining_dof,
        diagnosis.total_dof - diagnosis.grounded_dof - diagnosis.independent_constraints,
        "remaining DOF must equal 6+6+6 − ground − independent constraints"
    );
    assert_eq!(diagnosis.remaining_dof, 6, "two point mates leave 6 rotational DOF");
    assert!(diagnosis.under_constrained);
    assert!(!diagnosis.over_constrained);
    assert!(!diagnosis.exactly_constrained);
    assert!(diagnosis.conflicted_mates.is_empty());
    assert!(
        diagnosis.free_motion_parts.contains(&"LINK-B".to_string())
            && diagnosis.free_motion_parts.contains(&"LINK-C".to_string()),
        "both partially constrained links must be listed as still movable, got {:?}",
        diagnosis.free_motion_parts
    );
    assert_eq!(diagnosis.free_motion_dof, diagnosis.remaining_dof);

    // ---- scenario B: two distance mates demand 10 mm and 20 mm for the same point pair.
    let mut conflicting = AssemblyGraph::default();
    conflicting.add_part(identity_part("BASE", true));
    conflicting.add_part(identity_part("LINK-B", false));
    conflicting.add_part(identity_part("LINK-C", false));
    conflicting.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    conflicting.add_mate(MateConstraint::DistancePoints {
        part_a: 1,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 2,
        local_pt_b: [0.0, 0.0, 0.0],
        distance_mm: 10.0,
    });
    conflicting.add_mate(MateConstraint::DistancePoints {
        part_a: 1,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 2,
        local_pt_b: [0.0, 0.0, 0.0],
        distance_mm: 20.0,
    });

    let conflict_diagnosis = diagnose_dof(&conflicting, &options);
    assert!(
        conflict_diagnosis.over_constrained,
        "repeating the same point pair with two different distances is over-constrained"
    );
    assert!(
        conflict_diagnosis.redundancy >= 1,
        "redundancy must be at least one dependent equation, got {}",
        conflict_diagnosis.redundancy
    );
    assert!(
        conflict_diagnosis.redundant_mates.contains(&2),
        "the second distance mate is the dependent one, got {:?}",
        conflict_diagnosis.redundant_mates
    );
    let conflicted_indexes: Vec<usize> = conflict_diagnosis
        .conflicted_mates
        .iter()
        .map(|conflict| conflict.mate_index)
        .collect();
    assert!(
        conflicted_indexes.contains(&1) && conflicted_indexes.contains(&2),
        "both distance mates must be reported as conflicting, got {conflicted_indexes:?}"
    );
    assert!(
        conflict_diagnosis
            .conflicted_mates
            .iter()
            .all(|conflict| conflict.inconsistency_mm > TOL && !conflict.reason.is_empty()),
        "every conflict must carry its unavoidable residual and a reason: {:?}",
        conflict_diagnosis.conflicted_mates
    );

    // The solver must refuse the same assembly instead of faking convergence.
    let failure = solve_assembly(&mut conflicting, &SolveOptions::default())
        .expect_err("conflicting distance mates must not be solvable");
    assert!(
        failure.residuals.max_residual_mm > 1.0,
        "the failure must report the real residual, got {} mm",
        failure.residuals.max_residual_mm
    );
}

/// An inconsistent mate set returns `Err` with the last residual and a suggestion.
#[test]
fn dof_solver_reports_nonconvergence_instead_of_fake_convergence() {
    let mut graph = AssemblyGraph::default();
    graph.add_part(identity_part("BASE", true));
    graph.add_part(identity_part("LINK-B", false));
    graph.add_part(identity_part("LINK-C", false));
    graph.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    graph.add_mate(MateConstraint::DistancePoints {
        part_a: 1,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 2,
        local_pt_b: [0.0, 0.0, 0.0],
        distance_mm: 10.0,
    });
    graph.add_mate(MateConstraint::DistancePoints {
        part_a: 1,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 2,
        local_pt_b: [0.0, 0.0, 0.0],
        distance_mm: 20.0,
    });

    let failure = solve_assembly(&mut graph, &SolveOptions::default())
        .expect_err("an inconsistent mate set must not be reported as converged");
    assert!(
        failure.residuals.max_residual_mm > 1.0,
        "the last residual must be reported honestly (got {} mm)",
        failure.residuals.max_residual_mm
    );
    assert!(
        failure.residuals.relative_residual > 1e-6,
        "a failed solve must not claim the convergence threshold"
    );
    assert!(
        matches!(
            failure.kind,
            SolveFailureKind::MaxIterations | SolveFailureKind::Stalled
        ),
        "unexpected failure kind {:?}",
        failure.kind
    );
    assert!(!failure.reason.is_empty(), "a failure must explain itself");
    assert!(
        failure.suggestion.contains("constraint") || failure.suggestion.contains("mate"),
        "the suggestion must point at the constraint set, got: {}",
        failure.suggestion
    );
    assert_eq!(
        failure.residuals.per_group_residuals_mm.len(),
        3,
        "the failure must report one residual per mate"
    );
}

/// Two identical consistent mates: redundancy must be disclosed, but no conflict invented.
#[test]
fn duplicate_mate_is_redundant_but_not_conflicted() {
    let mut graph = AssemblyGraph::default();
    graph.add_part(identity_part("BASE", true));
    graph.add_part(identity_part("LINK", false));
    for _ in 0..2 {
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 0,
            local_pt_a: [0.0, 0.0, 0.0],
            part_b: 1,
            local_pt_b: [0.0, 0.0, 0.0],
        });
    }
    let diagnosis = diagnose_dof(&graph, &DofOptions::default());
    assert!(diagnosis.over_constrained, "a duplicate mate is over-constraining");
    assert!(
        diagnosis.redundant_mates.contains(&1),
        "the duplicate (second) mate must be listed as redundant, got {:?}",
        diagnosis.redundant_mates
    );
    assert!(
        diagnosis.conflicted_mates.is_empty(),
        "a consistent duplicate must not be reported as a conflict: {:?}",
        diagnosis.conflicted_mates
    );

    // The consistent duplicate still solves: the solver must not confuse redundancy with conflict.
    let report = solve_assembly(&mut graph, &SolveOptions::default())
        .expect("a consistent redundant assembly is still solvable");
    assert!(report.residuals.max_residual_mm <= TOL);
}

/// Grounded-only, violated assembly: no free variable to move, so the solver must say so.
#[test]
fn all_grounded_violated_mates_report_no_free_variables() {
    let mut graph = AssemblyGraph::default();
    graph.add_part(identity_part("FIXED-A", true));
    graph.add_part(identity_part("FIXED-B", true));
    graph.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [10.0, 0.0, 0.0],
    });
    let failure = solve_assembly(&mut graph, &SolveOptions::default())
        .expect_err("no part may move, so the violated mate cannot be solved");
    assert_eq!(failure.kind, SolveFailureKind::NoFreeVariables);
    assert!((failure.residuals.max_residual_mm - 10.0).abs() < 1e-9);
    let report = solve_assembly(&mut graph, &SolveOptions::default());
    assert!(report.is_err());
}
