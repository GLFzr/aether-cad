//! WP-I3 / M16 — mechanism kinematics acceptance tests.
//!
//! Register **M16** ("机构运动学只有写死曲柄滑块，与用户零件无关"): the product must solve a
//! *user-defined* mechanism from a driver, not replay a hard-coded crank-slider. This file pins two
//! closed-form oracles:
//!
//! * `mechanism_kinematics_crank_rocker` — a Grashof crank-rocker four-bar
//!   (`a = 30, b = 120, c = 90, d = 140`) swept over a full crank revolution: the solved follower
//!   and coupler poses must match the closed form
//!   `φ = atan2(dy, dx) ± acos(K/r)`, `K = (dx² + dy² + c² − b²)/(2c)` to `1e-6` (mm / rad), and the
//!   joint residuals must stay below `1e-6`.
//! * `mechanism_kinematics_slider_crank_matches_closed_form` — a crank-slider with a prismatic
//!   slider joint: the slider position `x_s = a·cosθ + √(b² − a²sin²θ)` and the connecting-rod angle
//!   must match to `1e-6`.
//!
//! The closed forms are computed inside the test, independently of the crate's solver.

use aether_assembly::constraint_solver::{SolveFailureKind, SolveOptions};
use aether_assembly::mechanism::{MechanismDriver, PlanarBody, PlanarJoint, PlanarMechanism, PlanarPose};

const TOL: f64 = 1e-6;

/// Wrap an angle difference into `(-π, π]`.
fn wrap(angle: f64) -> f64 {
    let two_pi = std::f64::consts::TAU;
    let mut wrapped = (angle + std::f64::consts::PI).rem_euclid(two_pi) - std::f64::consts::PI;
    if wrapped <= -std::f64::consts::PI {
        wrapped += two_pi;
    }
    wrapped
}

fn assert_angle_close(actual: f64, expected: f64, what: &str) {
    let error = wrap(actual - expected).abs();
    assert!(
        error <= TOL,
        "{what}: angle error {error:e} rad > {TOL:e} (actual {actual}, expected {expected})"
    );
}

// Crank-rocker geometry: links a = crank, b = coupler, c = rocker, d = ground.
const A: f64 = 30.0;
const B: f64 = 120.0;
const C: f64 = 90.0;
const D: f64 = 140.0;

fn four_bar() -> PlanarMechanism {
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
    mechanism
}

/// Closed-form rocker angle candidates for crank angle `theta`.
///
/// `A = (a·cosθ, a·sinθ)`, `dx = A.x − d`, `dy = A.y`, `r = |(dx, dy)|`,
/// `K = (r² + c² − b²)/(2c)` and `φ = atan2(dy, dx) ± acos(K / r)`.
fn analytic_rocker_angles(theta: f64) -> [f64; 2] {
    let ax = A * theta.cos();
    let ay = A * theta.sin();
    let dx = ax - D;
    let dy = ay;
    let r = dx.hypot(dy);
    let k = (r * r + C * C - B * B) / (2.0 * C);
    let beta = (k / r).clamp(-1.0, 1.0).acos();
    let alpha = dy.atan2(dx);
    [alpha + beta, alpha - beta]
}

/// Completion criterion 3: driver angle → follower pose matches the analytic four-bar solution.
#[test]
fn mechanism_kinematics_crank_rocker() {
    let options = SolveOptions::default();
    let mechanism = four_bar();
    assert_eq!(mechanism.dof_without_drivers(), 1, "a four-bar loop has one mobility");
    assert_eq!(
        mechanism.planar_dof(),
        0,
        "the crank driver determines the configuration"
    );

    let angles_deg = [0.0_f64, 37.0, 90.0, 143.0, 180.0, 217.0, 270.0, 330.0, 359.0];
    let mut initial = mechanism.clone();
    let mut previous: Option<Vec<PlanarPose>> = None;
    let mut branch: Option<usize> = None;

    for angle_deg in angles_deg {
        if let Some(poses) = &previous {
            initial
                .set_poses(poses)
                .expect("the previous solution has one pose per body");
        }
        let theta = angle_deg.to_radians();
        let solution = initial
            .solve_at_driver_angle(0, theta, &options)
            .unwrap_or_else(|failure| {
                panic!(
                    "crank-rocker must solve at {angle_deg}°: {} (max residual {} mm)",
                    failure.failure.reason, failure.failure.residuals.max_residual_mm
                )
            });
        assert!(
            solution.report.residuals.relative_residual <= TOL,
            "at {angle_deg}°: relative residual {} > {TOL:e}",
            solution.report.residuals.relative_residual
        );
        assert!(
            solution.report.residuals.max_residual_mm <= TOL,
            "at {angle_deg}°: joint residual {} mm > {TOL:e}",
            solution.report.residuals.max_residual_mm
        );
        assert_eq!(solution.dof_without_drivers, 1);
        assert_eq!(solution.planar_dof, 0);

        // The crank must be exactly the driven pose (pin at the origin, driven rotation).
        let crank = solution.poses[1];
        assert!(
            crank.x.abs() <= TOL && crank.y.abs() <= TOL,
            "crank pin moved: {crank:?}"
        );
        assert_angle_close(crank.theta_rad, theta, "crank angle");

        // The follower angle must be one of the two closed-form branches; the branch is fixed by
        // the first solved configuration and must not switch during the sweep.
        let candidates = analytic_rocker_angles(theta);
        let actual_rocker = solution.poses[3];
        let chosen = match branch {
            None => {
                let first = wrap(actual_rocker.theta_rad - candidates[0]).abs();
                let second = wrap(actual_rocker.theta_rad - candidates[1]).abs();
                let selected = if first <= second { 0 } else { 1 };
                branch = Some(selected);
                selected
            }
            Some(selected) => selected,
        };
        let rocker_angle = candidates[chosen];
        assert_angle_close(actual_rocker.theta_rad, rocker_angle, "rocker angle");
        assert!(
            (actual_rocker.x - D).abs() <= TOL && actual_rocker.y.abs() <= TOL,
            "rocker ground pin moved: {actual_rocker:?}"
        );

        // Coupler: its local (0,0) sits on the crank pin A and its local (b,0) on the rocker pin B.
        let pin_a = (A * theta.cos(), A * theta.sin());
        let pin_b = (D + C * rocker_angle.cos(), C * rocker_angle.sin());
        let coupler_length = (pin_b.0 - pin_a.0).hypot(pin_b.1 - pin_a.1);
        assert!(
            (coupler_length - B).abs() <= TOL,
            "analytic oracle self-check failed: coupler {coupler_length} != {B}"
        );
        let coupler_angle = (pin_b.1 - pin_a.1).atan2(pin_b.0 - pin_a.0);
        let actual_coupler = solution.poses[2];
        assert!(
            (actual_coupler.x - pin_a.0).abs() <= TOL && (actual_coupler.y - pin_a.1).abs() <= TOL,
            "at {angle_deg}°: coupler position {:?} != analytic pin A {pin_a:?}",
            actual_coupler
        );
        assert_angle_close(actual_coupler.theta_rad, coupler_angle, "coupler angle");

        previous = Some(solution.poses);
    }
    assert!(branch.is_some(), "the sweep must have fixed an analytic branch");
}

// Crank-slider geometry: crank a = 40, connecting rod b = 160 (b > a so every angle is valid).
const SLIDER_A: f64 = 40.0;
const SLIDER_B: f64 = 160.0;

fn slider_crank() -> PlanarMechanism {
    let mut mechanism = PlanarMechanism::new("crank-slider");
    mechanism.add_body(PlanarBody::new("ground", true, PlanarPose::identity()));
    mechanism.add_body(PlanarBody::new("crank", false, PlanarPose::new(0.0, 0.0, 0.1)));
    mechanism.add_body(PlanarBody::new(
        "connecting-rod",
        false,
        PlanarPose::new(20.0, 10.0, 0.4),
    ));
    mechanism.add_body(PlanarBody::new("slider", false, PlanarPose::new(150.0, 0.0, 0.0)));
    mechanism.add_joint(PlanarJoint::Revolute {
        body_a: 0,
        anchor_a: [0.0, 0.0],
        body_b: 1,
        anchor_b: [0.0, 0.0],
    });
    mechanism.add_joint(PlanarJoint::Revolute {
        body_a: 1,
        anchor_a: [SLIDER_A, 0.0],
        body_b: 2,
        anchor_b: [0.0, 0.0],
    });
    mechanism.add_joint(PlanarJoint::Revolute {
        body_a: 2,
        anchor_a: [SLIDER_B, 0.0],
        body_b: 3,
        anchor_b: [0.0, 0.0],
    });
    // Slider joint to ground, along +x, with no relative rotation.
    mechanism.add_joint(PlanarJoint::Prismatic {
        body_a: 3,
        anchor_a: [0.0, 0.0],
        axis_a: [1.0, 0.0],
        body_b: 0,
        anchor_b: [0.0, 0.0],
        axis_b: [1.0, 0.0],
        relative_angle_rad: 0.0,
    });
    mechanism.add_driver(MechanismDriver::Rotation {
        body: 1,
        angle_rad: 0.0,
    });
    mechanism
}

/// A prismatic-joint mechanism solved against the analytic crank-slider closure.
#[test]
fn mechanism_kinematics_slider_crank_matches_closed_form() {
    let options = SolveOptions::default();
    let mechanism = slider_crank();
    // 3 movable bodies × 3 DOF − 3 revolute joints × 2 − 1 prismatic × 2 = 1 mobility.
    assert_eq!(mechanism.dof_without_drivers(), 1);
    assert_eq!(mechanism.planar_dof(), 0);

    let angles_deg = [0.0_f64, 45.0, 90.0, 180.0, 270.0, 315.0, 359.0];
    let mut initial = mechanism.clone();
    let mut previous: Option<Vec<PlanarPose>> = None;
    let mut branch: Option<f64> = None;

    for angle_deg in angles_deg {
        if let Some(poses) = &previous {
            initial.set_poses(poses).expect("one pose per body");
        }
        let theta = angle_deg.to_radians();
        let solution = initial
            .solve_at_driver_angle(0, theta, &options)
            .unwrap_or_else(|failure| panic!("crank-slider must solve at {angle_deg}°: {}", failure.failure.reason));
        assert!(
            solution.report.residuals.max_residual_mm <= TOL,
            "at {angle_deg}°: joint residual {} mm > {TOL:e}",
            solution.report.residuals.max_residual_mm
        );

        // Closed form: x_s = a·cosθ + σ·√(b² − a²sin²θ), σ = ±1 selects the slider branch.
        let pin = (SLIDER_A * theta.cos(), SLIDER_A * theta.sin());
        let root = (SLIDER_B * SLIDER_B - pin.1 * pin.1).max(0.0).sqrt();
        let sigma = *branch.get_or_insert_with(|| {
            // Choose the branch closest to the solved slider position; the assert below then pins
            // the branch for every further angle.
            let solved = solution.poses[3].x - pin.0;
            if solved >= 0.0 {
                1.0
            } else {
                -1.0
            }
        });
        let slider_x = pin.0 + sigma * root;
        let rod_angle = (-pin.1).atan2(sigma * root);

        let slider = solution.poses[3];
        assert!(
            (slider.x - slider_x).abs() <= TOL && slider.y.abs() <= TOL,
            "at {angle_deg}°: slider pose {slider:?} != analytic ({slider_x}, 0)"
        );
        assert_angle_close(slider.theta_rad, 0.0, "slider orientation (prismatic joint)");
        let rod = solution.poses[2];
        assert!(
            (rod.x - pin.0).abs() <= TOL && (rod.y - pin.1).abs() <= TOL,
            "at {angle_deg}°: rod pin {rod:?} != analytic {pin:?}"
        );
        assert_angle_close(rod.theta_rad, rod_angle, "connecting-rod angle");

        previous = Some(solution.poses);
    }
    assert!(branch.is_some());
}

/// A second independent driver on a 1-DOF loop is a genuine conflict and must fail loudly.
#[test]
fn mechanism_reports_conflicting_drivers_as_failure() {
    let mut mechanism = four_bar();
    mechanism.add_driver(MechanismDriver::Rotation {
        body: 3,
        angle_rad: 2.5,
    });
    assert_eq!(mechanism.dof_without_drivers(), 1);
    assert_eq!(mechanism.planar_dof(), -1, "two drivers over-determine a 1-DOF loop");
    let failure = mechanism
        .solve(&SolveOptions::default())
        .expect_err("two independent drivers cannot both be satisfied on a 1-DOF loop");
    assert!(
        failure.failure.residuals.max_residual_mm > 1e-3,
        "the failure must carry the real residual, got {} mm",
        failure.failure.residuals.max_residual_mm
    );
    assert!(
        matches!(
            failure.failure.kind,
            SolveFailureKind::MaxIterations | SolveFailureKind::Stalled
        ),
        "unexpected failure kind {:?}",
        failure.failure.kind
    );
    assert!(!failure.failure.suggestion.is_empty());
    // The last configuration is still reported (the caller can inspect what the solver reached).
    assert_eq!(failure.poses.len(), mechanism.bodies.len());
}
