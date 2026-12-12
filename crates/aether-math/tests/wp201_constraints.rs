//! WP-20.1 acceptance suite for the industrialised [`PlanarSketchSolver`].
//!
//! Covers the constraints added in WP-20.1 (arcs as live variables, angle, equal length/radius,
//! concentric, midpoint, point-on-curve, fix-x/fix-y, arc tangency, construction geometry,
//! splines) plus the two honesty requirements: explicit over-constraint reporting and
//! bounds-checked identifiers that never panic.

use aether_math::sketch_solver::{CurveRef, PlanarSketchSolver, SketchConstraint, SketchSolveError, SketchSolveStatus};

const EPS: f64 = 1e-6;

fn angle_deg(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    (ax * by - ay * bx).atan2(ax * bx + ay * by).to_degrees()
}

#[test]
fn arc_radius_solved_from_tangent_arc_line() {
    let mut solver = PlanarSketchSolver::default();
    let center = solver.add_point(0.0, 40.0, true);
    let left = solver.add_point(-50.0, 0.0, true);
    let right = solver.add_point(50.0, 0.0, true);
    let line = solver.add_line(left, right);
    let arc = solver.add_arc(center, 4.0, 0.0, std::f64::consts::PI);
    solver.add_constraint(SketchConstraint::TangentArcLine { arc, line });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
    assert_eq!(res.dof, 0, "the free arc radius is the only variable");
    assert!(
        (solver.arcs[arc].radius - 40.0).abs() < EPS,
        "arc radius = {}",
        solver.arcs[arc].radius
    );
}

#[test]
fn concentric_arc_follows_circle_center() {
    let mut solver = PlanarSketchSolver::default();
    let circle_center = solver.add_point(5.0, 5.0, false);
    let arc_center = solver.add_point(0.0, 0.0, false);
    solver.add_circle(circle_center, 10.0, true);
    solver.add_arc_with_radius_flag(arc_center, 10.0, 0.0, std::f64::consts::FRAC_PI_2, true);
    solver.add_constraint(SketchConstraint::FixX {
        point: circle_center,
        x: 10.0,
    });
    solver.add_constraint(SketchConstraint::FixY {
        point: circle_center,
        y: 20.0,
    });
    solver.add_constraint(SketchConstraint::Concentric {
        c1: CurveRef::Circle(0),
        c2: CurveRef::Arc(0),
    });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
    assert_eq!(res.dof, 0);
    assert!((solver.points[arc_center].x - 10.0).abs() < EPS);
    assert!((solver.points[arc_center].y - 20.0).abs() < EPS);
}

#[test]
fn equal_length_lines_match() {
    let mut solver = PlanarSketchSolver::default();
    let a0 = solver.add_point(0.0, 0.0, true);
    let a1 = solver.add_point(50.0, 5.0, false);
    let b0 = solver.add_point(0.0, 100.0, true);
    let b1 = solver.add_point(60.0, 110.0, false);
    let line_a = solver.add_line(a0, a1);
    let line_b = solver.add_line(b0, b1);
    solver.add_constraint(SketchConstraint::EqualLength {
        line1: line_a,
        line2: line_b,
    });
    solver.add_constraint(SketchConstraint::FixX { point: b1, x: 80.0 });
    solver.add_constraint(SketchConstraint::FixY { point: b1, y: 100.0 });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    let len_a = solver.points[a1].x.hypot(solver.points[a1].y);
    let len_b = (solver.points[b1].x - solver.points[b0].x).hypot(solver.points[b1].y - solver.points[b0].y);
    assert!((len_a - 80.0).abs() < EPS, "len_a={len_a}");
    assert!((len_a - len_b).abs() < EPS, "len_a={len_a} len_b={len_b}");
}

#[test]
fn angle_between_lines_hits_target_in_degrees() {
    let mut solver = PlanarSketchSolver::default();
    let origin = solver.add_point(0.0, 0.0, true);
    let tip = solver.add_point(30.0, 5.0, false);
    let axis_start = solver.add_point(0.0, 0.0, true);
    let axis_end = solver.add_point(0.0, 10.0, true);
    let line = solver.add_line(origin, tip);
    let axis = solver.add_line(axis_start, axis_end);
    solver.add_constraint(SketchConstraint::Angle {
        line1: line,
        line2: axis,
        angle_deg: 90.0,
    });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    let measured = angle_deg(
        solver.points[tip].x - solver.points[origin].x,
        solver.points[tip].y - solver.points[origin].y,
        solver.points[axis_end].x - solver.points[axis_start].x,
        solver.points[axis_end].y - solver.points[axis_start].y,
    );
    assert!((measured - 90.0).abs() < 1e-5, "measured={measured}");
}

#[test]
fn equal_radius_between_circle_and_arc() {
    let mut solver = PlanarSketchSolver::default();
    let circle_center = solver.add_point(0.0, 0.0, true);
    let arc_center = solver.add_point(60.0, 0.0, true);
    let circle = solver.add_circle(circle_center, 20.0, false);
    let arc = solver.add_arc(arc_center, 10.0, 0.0, std::f64::consts::PI);
    solver.add_constraint(SketchConstraint::EqualRadius {
        c1: CurveRef::Circle(circle),
        c2: CurveRef::Arc(arc),
    });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    assert_eq!(res.dof, 1);
    let delta = (solver.circles[circle].radius - solver.arcs[arc].radius).abs();
    assert!(
        delta < EPS,
        "circle={} arc={}",
        solver.circles[circle].radius,
        solver.arcs[arc].radius
    );
}

#[test]
fn midpoint_places_point_at_line_center() {
    let mut solver = PlanarSketchSolver::default();
    let a = solver.add_point(-50.0, 0.0, true);
    let b = solver.add_point(50.0, 0.0, true);
    let mid = solver.add_point(10.0, 20.0, false);
    let line = solver.add_line(a, b);
    solver.add_constraint(SketchConstraint::Midpoint { point: mid, line });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
    assert_eq!(res.dof, 0);
    assert!(solver.points[mid].x.abs() < EPS, "x={}", solver.points[mid].x);
    assert!(solver.points[mid].y.abs() < EPS, "y={}", solver.points[mid].y);
}

#[test]
fn point_on_circle_stays_on_radius() {
    let mut solver = PlanarSketchSolver::default();
    let center = solver.add_point(0.0, 0.0, true);
    let on_circle = solver.add_point(30.0, 0.0, false);
    let circle = solver.add_circle(center, 25.0, true);
    solver.add_constraint(SketchConstraint::PointOnCircle {
        point: on_circle,
        curve: CurveRef::Circle(circle),
    });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    let radius = solver.points[on_circle].x.hypot(solver.points[on_circle].y);
    assert!((radius - 25.0).abs() < EPS, "radius={radius}");
}

#[test]
fn point_on_line_removes_off_axis_offset() {
    let mut solver = PlanarSketchSolver::default();
    let a = solver.add_point(-50.0, 0.0, true);
    let b = solver.add_point(50.0, 0.0, true);
    let point = solver.add_point(10.0, 12.0, false);
    let line = solver.add_line(a, b);
    solver.add_constraint(SketchConstraint::PointOnLine { point, line });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    assert!(solver.points[point].y.abs() < EPS, "y={}", solver.points[point].y);
    assert!((solver.points[point].x - 10.0).abs() < EPS);
}

#[test]
fn fix_x_and_fix_y_pin_a_free_point() {
    let mut solver = PlanarSketchSolver::default();
    let point = solver.add_point(3.0, 4.0, false);
    solver.add_constraint(SketchConstraint::FixX { point, x: 10.0 });
    solver.add_constraint(SketchConstraint::FixY { point, y: -5.0 });

    let res = solver.solve(20, 1e-12);

    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
    assert_eq!(res.dof, 0);
    assert!((solver.points[point].x - 10.0).abs() < 1e-9);
    assert!((solver.points[point].y + 5.0).abs() < 1e-9);
}

#[test]
fn construction_geometry_is_flagged_and_still_solved() {
    let mut solver = PlanarSketchSolver::default();
    let origin = solver.add_point(0.0, 0.0, true);
    let free = solver.add_point(60.0, 4.0, false);
    let profile = solver.add_line(origin, free);
    let reference = solver.add_construction_line(origin, free);
    let circle = solver.add_construction_circle(origin, 5.0, true);
    let arc = solver.add_construction_arc(origin, 5.0, 0.0, std::f64::consts::PI);

    assert!(!solver.lines[profile].construction);
    assert!(solver.lines[reference].construction);
    assert!(solver.circles[circle].construction);
    assert!(solver.arcs[arc].construction);

    solver.add_constraint(SketchConstraint::Horizontal { line: reference });
    solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: origin,
        p2: free,
        dist: 100.0,
    });
    let res = solver.solve(40, 1e-10);

    // The only unconstrained variable is the free radius of the construction arc (same rule as
    // `add_arc`); construction geometry never adds a phantom variable of its own.
    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    assert_eq!(res.dof, 1, "res={res:?}");
    assert!((solver.points[free].x - 100.0).abs() < EPS);
    assert!(solver.points[free].y.abs() < EPS);
    // The construction flag survives solving.
    assert!(solver.lines[reference].construction);
}

#[test]
fn tangent_arc_arc_is_external_tangency() {
    let mut solver = PlanarSketchSolver::default();
    let center_a = solver.add_point(0.0, 0.0, true);
    let center_b = solver.add_point(100.0, 0.0, true);
    let arc_a = solver.add_arc(center_a, 20.0, 0.0, std::f64::consts::PI);
    let arc_b = solver.add_arc(center_b, 30.0, 0.0, std::f64::consts::PI);
    solver.add_constraint(SketchConstraint::TangentArcArc {
        arc1: arc_a,
        arc2: arc_b,
    });

    let res = solver.solve(40, 1e-10);

    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    let sum = solver.arcs[arc_a].radius + solver.arcs[arc_b].radius;
    assert!((sum - 100.0).abs() < EPS, "r1+r2={sum}");
}

#[test]
fn spline_control_points_are_validated_and_solved() {
    let mut solver = PlanarSketchSolver::default();
    let c0 = solver.add_point(0.0, 0.0, false);
    let c1 = solver.add_point(30.0, 10.0, false);
    let c2 = solver.add_point(60.0, -10.0, false);
    let c3 = solver.add_point(90.0, 0.0, false);

    let spline = solver
        .add_spline(vec![c0, c1, c2, c3], 3, false)
        .expect("a degree-3 spline with four control points is valid");
    assert_eq!(solver.splines[spline].control_point_ids.len(), 4);

    solver.add_constraint(SketchConstraint::FixX { point: c0, x: 5.0 });
    solver.add_constraint(SketchConstraint::FixY { point: c0, y: 7.0 });
    let res = solver.solve(20, 1e-12);
    assert_eq!(res.status, SketchSolveStatus::UnderConstrained, "res={res:?}");
    assert!((solver.points[c0].x - 5.0).abs() < 1e-9);
    assert!((solver.points[c0].y - 7.0).abs() < 1e-9);

    let too_few = solver.add_spline(vec![c0, c1], 3, false);
    assert!(matches!(too_few, Err(SketchSolveError::InvalidInput { .. })));
    let bad_id = solver.add_spline(vec![c0, c1, c2, 99], 3, false);
    assert!(matches!(
        bad_id,
        Err(SketchSolveError::PointOutOfRange { point: 99, .. })
    ));
}

#[test]
fn over_constraint_reports_conflicting_constraint_ids() {
    let mut solver = PlanarSketchSolver::default();
    let origin = solver.add_point(0.0, 0.0, true);
    let free = solver.add_point(90.0, 0.0, false);
    let line = solver.add_line(origin, free);
    let horizontal = solver.add_constraint(SketchConstraint::Horizontal { line });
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

    let res = solver
        .try_solve(40, 1e-10)
        .expect("an over-constrained sketch is not an input error");

    assert_eq!(res.status, SketchSolveStatus::OverConstrained, "res={res:?}");
    assert_eq!(res.dof, 0);
    assert!(res.conflicting_constraints.contains(&short), "res={res:?}");
    assert!(res.conflicting_constraints.contains(&long), "res={res:?}");
    assert!(!res.conflicting_constraints.contains(&horizontal), "res={res:?}");
    assert!(res.redundant_constraints.is_empty(), "res={res:?}");
    assert!(res.max_residual > 1.0, "res={res:?}");
}

#[test]
fn duplicate_constraint_is_reported_as_redundant() {
    let mut solver = PlanarSketchSolver::default();
    let origin = solver.add_point(0.0, 0.0, true);
    let free = solver.add_point(90.0, 3.0, false);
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

    let res = solver.solve(40, 1e-10);

    // FIX-3 (review follow-up): a duplicate that is *satisfied* is redundancy, not a conflict.
    // It must be reported, but it must not flip an otherwise converged sketch to OverConstrained.
    assert_eq!(res.status, SketchSolveStatus::Converged, "res={res:?}");
    assert!(res.redundant_constraints.contains(&duplicate), "res={res:?}");
    assert!(res.conflicting_constraints.is_empty(), "res={res:?}");
}

#[test]
fn fully_fixed_geometry_still_reports_violated_constraints() {
    let mut solver = PlanarSketchSolver::default();
    let a = solver.add_point(0.0, 0.0, true);
    let b = solver.add_point(10.0, 0.0, true);
    let violated = solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: a,
        p2: b,
        dist: 20.0,
    });

    let res = solver.solve(10, 1e-9);

    assert_eq!(res.status, SketchSolveStatus::OverConstrained, "res={res:?}");
    assert_eq!(res.dof, 0);
    assert_eq!(res.conflicting_constraints, vec![violated], "res={res:?}");
    assert!((res.max_residual - 10.0).abs() < 1e-9, "res={res:?}");
}

#[test]
fn try_solve_reports_structured_errors_for_bad_input() {
    // Out-of-range line id.
    let mut solver = PlanarSketchSolver::default();
    solver.add_constraint(SketchConstraint::Horizontal { line: 5 });
    assert!(matches!(
        solver.try_solve(10, 1e-9),
        Err(SketchSolveError::LineOutOfRange { line: 5, count: 0, .. })
    ));
    let res = solver.solve(10, 1e-9);
    assert_eq!(res.status, SketchSolveStatus::InvalidInput);
    assert!(res.max_residual.is_infinite());
    assert!(res.error.is_some());

    // Out-of-range point id.
    let mut solver = PlanarSketchSolver::default();
    let a = solver.add_point(0.0, 0.0, false);
    solver.add_constraint(SketchConstraint::Coincident { p1: a, p2: 9 });
    assert!(matches!(
        solver.try_solve(10, 1e-9),
        Err(SketchSolveError::PointOutOfRange { point: 9, .. })
    ));

    // Out-of-range circle id.
    let mut solver = PlanarSketchSolver::default();
    let p0 = solver.add_point(0.0, 0.0, true);
    let p1 = solver.add_point(10.0, 0.0, true);
    let line = solver.add_line(p0, p1);
    solver.add_constraint(SketchConstraint::TangentLineCircle { line, circle: 3 });
    assert!(matches!(
        solver.try_solve(10, 1e-9),
        Err(SketchSolveError::CircleOutOfRange { circle: 3, .. })
    ));

    // Out-of-range arc id.
    let mut solver = PlanarSketchSolver::default();
    solver.add_constraint(SketchConstraint::TangentArcArc { arc1: 0, arc2: 1 });
    assert!(matches!(
        solver.try_solve(10, 1e-9),
        Err(SketchSolveError::ArcOutOfRange { arc: 0, .. })
    ));

    // Non-finite parameter.
    let mut solver = PlanarSketchSolver::default();
    let p0 = solver.add_point(0.0, 0.0, true);
    let p1 = solver.add_point(10.0, 0.0, false);
    solver.add_constraint(SketchConstraint::DistancePointPoint {
        p1: p0,
        p2: p1,
        dist: f64::NAN,
    });
    assert!(matches!(
        solver.try_solve(10, 1e-9),
        Err(SketchSolveError::NonFiniteParameter { field, .. }) if field == "dist"
    ));

    // Invalid tolerance.
    let mut solver = PlanarSketchSolver::default();
    let p = solver.add_point(0.0, 0.0, false);
    solver.add_constraint(SketchConstraint::FixX { point: p, x: 1.0 });
    assert!(matches!(
        solver.try_solve(10, 0.0),
        Err(SketchSolveError::InvalidTolerance { .. })
    ));
}
