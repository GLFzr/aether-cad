//! WP-20.1 审查收口（review follow-up）的 proven-red 探针。
//!
//! 这四个用例**只使用收口前就存在的公开 API**，因此在收口前可以编译、并按行为跑红：
//!
//! * `spline_degree_overflow_does_not_panic` — `add_spline` 的 `degree + 1` 在
//!   `degree = usize::MAX` 时算术溢出 panic（FIX-1）。
//! * `one_iteration_is_not_a_conflict` — 一致草图 `solve(1)` 迭代耗尽却报 `OverConstrained`（FIX-2）。
//! * `satisfied_duplicate_is_not_a_conflict` — 已满足的重复约束把整体状态顶成 `OverConstrained`（FIX-3）。
//! * `reported_residual_matches_stored_geometry` — 半径钳制发生在残差计算之后，
//!   `max_residual` 与落盘几何不一致（FIX-4）。
//!
//! 收口后它们全部转绿并留在树中作为回归。

use std::panic::{catch_unwind, AssertUnwindSafe};

use aether_math::sketch_solver::{CurveRef, PlanarSketchSolver, SketchConstraint, SketchSolveStatus};

/// 一致草图：两条等价的距离约束（100mm）+ 水平，起始点偏 5mm。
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
fn spline_degree_overflow_does_not_panic() {
    let mut solver = PlanarSketchSolver::default();
    let c0 = solver.add_point(0.0, 0.0, false);
    let c1 = solver.add_point(30.0, 10.0, false);
    let c2 = solver.add_point(60.0, -10.0, false);
    let c3 = solver.add_point(90.0, 0.0, false);

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        solver.add_spline(vec![c0, c1, c2, c3], usize::MAX, false)
    }));
    let result = outcome.expect("add_spline must not panic on an overflowing degree");
    assert!(
        result.is_err(),
        "a degree that overflows usize must be rejected, got {result:?}"
    );
}

#[test]
fn one_iteration_is_not_a_conflict() {
    let (mut solver, _) = consistent_redundant_sketch();

    let res = solver.solve(1, 1e-10);

    assert_ne!(
        res.status,
        SketchSolveStatus::OverConstrained,
        "an iteration budget of one must not be reported as a conflict: {res:?}"
    );
    assert!(
        res.max_residual > 1e-10,
        "one iteration cannot satisfy the sketch: {res:?}"
    );
    assert_eq!(res.iterations, 1, "res={res:?}");
}

#[test]
fn satisfied_duplicate_is_not_a_conflict() {
    let (mut solver, duplicate) = consistent_redundant_sketch();

    let res = solver.solve(40, 1e-10);

    assert_ne!(
        res.status,
        SketchSolveStatus::OverConstrained,
        "a satisfied duplicate must not be reported as a conflict: {res:?}"
    );
    assert!(
        res.redundant_constraints.contains(&duplicate),
        "the satisfied duplicate must still be reported as redundant: {res:?}"
    );
    assert!(res.conflicting_constraints.is_empty(), "res={res:?}");
}

#[test]
fn reported_residual_matches_stored_geometry() {
    let mut solver = PlanarSketchSolver::default();
    let circle_center = solver.add_point(0.0, 0.0, true);
    let arc_center = solver.add_point(60.0, 0.0, true);
    // A fixed negative radius is legal input; the solver clamps the free arc radius to |r| >= 1e-6.
    let circle = solver.add_circle(circle_center, -5.0, true);
    let arc = solver.add_arc(arc_center, 10.0, 0.0, std::f64::consts::PI);
    solver.add_constraint(SketchConstraint::EqualRadius {
        c1: CurveRef::Circle(circle),
        c2: CurveRef::Arc(arc),
    });

    let res = solver.solve(40, 1e-10);

    let stored = solver.arcs[arc].radius;
    let expected = (stored - solver.circles[circle].radius).abs();
    assert!(
        (res.max_residual - expected).abs() < 1e-9,
        "max_residual={} but the stored geometry gives {}",
        res.max_residual,
        expected
    );
}
