//! WP-20.1 审查收口（FIX-1…FIX-4）的精确验收套件。
//!
//! 与 `wp201_review_red.rs`（收口前可编译的行为红）互补：本文件使用收口后新增的
//! `SketchSolveStatus::NotConverged` 与 `SketchSolveError::InvalidInput`，逐条锁定语义。

use aether_math::sketch_solver::{CurveRef, PlanarSketchSolver, SketchConstraint, SketchSolveError, SketchSolveStatus};

const TOL: f64 = 1e-10;

/// 一致但冗余的草图：水平 + 两条等价距离约束。
fn consistent_redundant_sketch() -> (PlanarSketchSolver, usize) {
    let mut solver = PlanarSketchSolver::default();
    let origin = solver.add_point(0.0, 0.0, true);
    let free = solver.add_point(95.0, 3.0, false);
    let line = solver.add_line(origin, free);
    solver.add_constraint(SketchConstraint::Horizontal { line });
    solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: origin,
        p2: free,
        dist: 100.0,
    });
    let duplicate = solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: origin,
        p2: free,
        dist: 100.0,
    });
    (solver, duplicate)
}

#[test]
fn fix1_spline_degree_validation_never_overflows() {
    let mut solver = PlanarSketchSolver::default();
    let c0 = solver.add_point(0.0, 0.0, false);
    let c1 = solver.add_point(30.0, 10.0, false);
    let c2 = solver.add_point(60.0, -10.0, false);
    let c3 = solver.add_point(90.0, 0.0, false);

    // `degree + 1` would overflow for usize::MAX.
    let overflow = solver.add_spline(vec![c0, c1, c2, c3], usize::MAX, false);
    assert!(matches!(overflow, Err(SketchSolveError::InvalidInput { .. })));

    // degree == 0.
    let zero = solver.add_spline(vec![c0], 0, false);
    assert!(matches!(zero, Err(SketchSolveError::InvalidInput { .. })));

    // degree + 1 exceeds the control point count without overflowing.
    let too_few = solver.add_spline(vec![c0, c1, c2, c3], 5, false);
    assert!(matches!(too_few, Err(SketchSolveError::InvalidInput { .. })));

    // A valid spline still registers, and a stored spline corrupted to an absurd degree is
    // rejected by `validate()` instead of panicking.
    let valid = solver.add_spline(vec![c0, c1, c2, c3], 3, false);
    assert_eq!(valid, Ok(0));
    solver.splines[0].degree = usize::MAX;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| solver.try_solve(10, TOL)));
    let err = outcome.expect("validate must not panic on an overflowing stored degree");
    assert!(matches!(err, Err(SketchSolveError::InvalidInput { .. })));
}

#[test]
fn fix2_iteration_budget_exhaustion_is_not_converged_and_not_a_conflict() {
    let (mut solver, _) = consistent_redundant_sketch();

    let res = solver.solve(1, TOL);

    assert_eq!(res.status, SketchSolveStatus::NotConverged, "res={res:?}");
    assert_eq!(res.iterations, 1, "res={res:?}");
    assert!(res.max_residual > TOL, "res={res:?}");
    assert!(res.conflicting_constraints.is_empty(), "res={res:?}");

    // The very same sketch converges with a real budget — it was never contradictory.
    let (mut same, _) = consistent_redundant_sketch();
    let converged = same.solve(40, TOL);
    assert_eq!(converged.status, SketchSolveStatus::Converged, "res={converged:?}");
}

#[test]
fn fix2_true_conflict_still_reports_over_constrained_with_one_iteration() {
    let mut solver = PlanarSketchSolver::default();
    let origin = solver.add_point(0.0, 0.0, true);
    let free = solver.add_point(90.0, 0.0, false);
    let line = solver.add_line(origin, free);
    let short = solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: origin,
        p2: free,
        dist: 100.0,
    });
    let long = solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: origin,
        p2: free,
        dist: 125.0,
    });
    let _ = line;

    let res = solver.solve(1, TOL);

    assert_eq!(res.status, SketchSolveStatus::OverConstrained, "res={res:?}");
    assert!(res.conflicting_constraints.contains(&short), "res={res:?}");
    assert!(res.conflicting_constraints.contains(&long), "res={res:?}");
    assert!(res.max_residual > 1.0, "res={res:?}");
}

#[test]
fn fix3_satisfied_redundancy_is_reported_but_not_fatal() {
    let (mut solver, duplicate) = consistent_redundant_sketch();

    let res = solver.solve(40, TOL);

    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
    assert_eq!(res.dof, 0, "res={res:?}");
    assert!(res.redundant_constraints.contains(&duplicate), "res={res:?}");
    assert!(res.conflicting_constraints.is_empty(), "res={res:?}");

    // Redundancy and conflict are reported through different fields and never merged.
    let mut conflicting = PlanarSketchSolver::default();
    let origin = conflicting.add_point(0.0, 0.0, true);
    let free = conflicting.add_point(90.0, 0.0, false);
    conflicting.add_line(origin, free);
    conflicting.add_constraint(SketchConstraint::DistancePointPoint {
        p1: origin,
        p2: free,
        dist: 100.0,
    });
    conflicting.add_constraint(SketchConstraint::DistancePointPoint {
        p1: origin,
        p2: free,
        dist: 125.0,
    });
    let conflict = conflicting.solve(40, TOL);
    assert_eq!(conflict.status, SketchSolveStatus::OverConstrained, "res={conflict:?}");
    assert!(!conflict.conflicting_constraints.is_empty(), "res={conflict:?}");
}

#[test]
fn fix4_reported_residual_is_computed_after_radius_clamping() {
    let mut solver = PlanarSketchSolver::default();
    let circle_center = solver.add_point(0.0, 0.0, true);
    let arc_center = solver.add_point(60.0, 0.0, true);
    let circle = solver.add_circle(circle_center, -5.0, true);
    let arc = solver.add_arc(arc_center, 10.0, 0.0, std::f64::consts::PI);
    solver.add_constraint(SketchConstraint::EqualRadius {
        c1: CurveRef::Circle(circle),
        c2: CurveRef::Arc(arc),
    });

    let res = solver.solve(40, TOL);

    // The stored arc radius is the clamped magnitude (|−5| = 5), so the residual that describes the
    // stored geometry is 10 — not the ~0 measured at the unclamped −5.
    assert!(
        (solver.arcs[arc].radius - 5.0).abs() < 1e-9,
        "r={}",
        solver.arcs[arc].radius
    );
    let expected = (solver.arcs[arc].radius - solver.circles[circle].radius).abs();
    assert!(
        (res.max_residual - expected).abs() < 1e-9,
        "max_residual={} but the stored geometry gives {expected}",
        res.max_residual
    );
    assert_eq!(res.status, SketchSolveStatus::NotConverged, "res={res:?}");
}
