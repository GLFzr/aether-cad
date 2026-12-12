//! WP-20.1 proven-red probes.
//!
//! Every test in this file is written **against the pre-WP-20.1 public API only**, so the file
//! compiles on the baseline commit and fails on *behaviour* rather than on missing symbols:
//!
//! * `arc_radius_participates_as_a_solver_variable` — `Arc2D` is dead code today; a free arc
//!   radius adds no degree of freedom and the arc is never touched by the solver.
//! * `out_of_range_line_id_*` / `out_of_range_point_id_*` — raw slice indexing panics.
//! * `duplicate_constraint_is_not_silently_converged` — a redundant constraint is reported as
//!   `Converged` because the rank check only fires when the residual is large.
//!
//! They stay in the tree after the fix as regression tests.

use std::panic::{catch_unwind, AssertUnwindSafe};

use aether_math::sketch_solver::{PlanarSketchSolver, SketchConstraint, SketchSolveStatus};

#[test]
fn arc_radius_participates_as_a_solver_variable() {
    let mut solver = PlanarSketchSolver::default();
    let center = solver.add_point(50.0, 20.0, true);
    solver.add_arc(center, 12.5, 0.0, std::f64::consts::PI);

    let res = solver.solve(20, 1e-10);

    // A free arc radius is exactly one degree of freedom. Today the arc never enters the variable
    // map, so the solver reports a fully constrained sketch (dof = 0, Converged).
    assert_eq!(res.dof, 1, "a free arc radius must contribute one DOF, got {res:?}");
    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
}

#[test]
fn out_of_range_line_id_does_not_panic() {
    let mut solver = PlanarSketchSolver::default();
    let a = solver.add_point(0.0, 0.0, false);
    let b = solver.add_point(10.0, 3.0, false);
    solver.add_line(a, b);
    solver.add_constraint(SketchConstraint::Horizontal { line: 7 });

    let outcome = catch_unwind(AssertUnwindSafe(|| solver.solve(10, 1e-9)));
    let res = outcome.expect("solve must not panic on an out-of-range line id");
    assert_ne!(
        res.status,
        SketchSolveStatus::Converged,
        "an invalid sketch must never be reported as Converged: {res:?}"
    );
}

#[test]
fn out_of_range_point_id_does_not_panic() {
    let mut solver = PlanarSketchSolver::default();
    let a = solver.add_point(0.0, 0.0, false);
    let b = solver.add_point(10.0, 3.0, false);
    solver.add_constraint(SketchConstraint::Coincident { p1: a, p2: 42 });

    let outcome = catch_unwind(AssertUnwindSafe(|| solver.solve(10, 1e-9)));
    let res = outcome.expect("solve must not panic on an out-of-range point id");
    assert_ne!(
        res.status,
        SketchSolveStatus::Converged,
        "an invalid sketch must never be reported as Converged: {res:?}"
    );
    let _ = b;
}

#[test]
fn duplicate_constraint_is_not_silently_converged() {
    let mut solver = PlanarSketchSolver::default();
    let p0 = solver.add_point(0.0, 0.0, true);
    let p1 = solver.add_point(90.0, 3.0, false);
    let line = solver.add_line(p0, p1);
    solver.add_constraint(SketchConstraint::Horizontal { line });
    solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: p0,
        p2: p1,
        dist: 100.0,
    });
    solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: p0,
        p2: p1,
        dist: 100.0,
    });

    let res = solver.solve(30, 1e-10);

    // The sketch is over-defined (three equations, rank two). Today the solver only looks at the
    // residual, which is ~0, and reports Converged — a silent lie.
    assert_ne!(
        res.status,
        SketchSolveStatus::Converged,
        "a duplicated constraint must be reported as over-constrained: {res:?}"
    );
    assert_eq!(res.dof, 0, "res={res:?}");
}
