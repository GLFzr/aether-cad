//! WP-I3 / M16 — generic planar mechanism kinematics on top of the shared constraint solver.
//!
//! # What this module is
//!
//! The register entry **M16** ("机构运动学只有写死曲柄滑块，与用户零件无关") is answered by a
//! *generic* planar mechanism model:
//!
//! * bodies carry a 2D pose `(x, y, θ)`;
//! * joints are `Revolute` (point coincidence), `Prismatic` (fixed relative rotation + sliding along
//!   a shared axis) or `Rigid` (point coincidence + fixed relative rotation);
//! * a **driver** fixes one body's rotation (the crank angle) or one body's angle only — the driver
//!   turns the under-determined mechanism into a determined configuration.
//!
//! [`PlanarMechanism::solve`] reuses the same damped Gauss–Newton core
//! ([`crate::constraint_solver::solve`]) as the 3D mate solver, so a driven mechanism inherits the
//! same honesty contract: the returned configuration satisfies every joint to the declared
//! relative tolerance (`1e-6`) or the call returns [`MechanismFailure`] with the last residual and
//! a suggestion. Nothing is "approximately placed" and reported as a solution.
//!
//! # Analytical example used as the acceptance oracle
//!
//! A crank-rocker four-bar (`a = 30`, `b = 120`, `c = 90`, ground `d = 140`; Grashof, crank
//! adjacent to the ground) has the closed form
//! `φ = atan2(dy, dx) ± acos(K / |(dx, dy)|)` with `dx = a·cosθ − d`, `dy = a·sinθ`,
//! `K = (dx² + dy² + c² − b²) / (2c)`, and the acceptance test compares the solved follower pose
//! against that closed form at every driver angle to `1e-6` (the solver never sees the formula).

use serde::{Deserialize, Serialize};

use crate::constraint_solver::{solve, ConstraintSystem, ScalarRow, SolveFailure, SolveOptions, SolveReport};
use crate::mates::ANGULAR_RESIDUAL_LENGTH_MM;

/// A 2D rigid-body pose: rotation about +z by `theta_rad`, then translation `(x, y)` (mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlanarPose {
    pub x: f64,
    pub y: f64,
    pub theta_rad: f64,
}

impl PlanarPose {
    pub fn new(x: f64, y: f64, theta_rad: f64) -> Self {
        Self { x, y, theta_rad }
    }

    pub fn identity() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    /// World position of a local point.
    pub fn point(&self, local: [f64; 2]) -> [f64; 2] {
        let (sin, cos) = self.theta_rad.sin_cos();
        [
            self.x + cos * local[0] - sin * local[1],
            self.y + sin * local[0] + cos * local[1],
        ]
    }

    /// World direction of a local direction (normalised; a zero direction falls back to +x).
    pub fn direction(&self, local: [f64; 2]) -> [f64; 2] {
        let norm = local[0].hypot(local[1]);
        if norm <= 1e-12 {
            return [1.0, 0.0];
        }
        let unit = [local[0] / norm, local[1] / norm];
        let (sin, cos) = self.theta_rad.sin_cos();
        [cos * unit[0] - sin * unit[1], sin * unit[0] + cos * unit[1]]
    }
}

/// One planar rigid body. A grounded body is the fixed frame and never moves.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanarBody {
    pub name: String,
    pub grounded: bool,
    pub pose: PlanarPose,
}

impl PlanarBody {
    pub fn new(name: &str, grounded: bool, pose: PlanarPose) -> Self {
        Self {
            name: name.to_string(),
            grounded,
            pose,
        }
    }
}

/// A planar joint between two bodies.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PlanarJoint {
    /// Pin joint: a point on each body coincides (2 equations).
    Revolute {
        body_a: usize,
        anchor_a: [f64; 2],
        body_b: usize,
        anchor_b: [f64; 2],
    },
    /// Sliding joint: the relative rotation is fixed at `relative_angle_rad` and the relative
    /// translation is perpendicular to the shared axis (2 equations).
    Prismatic {
        body_a: usize,
        anchor_a: [f64; 2],
        axis_a: [f64; 2],
        body_b: usize,
        anchor_b: [f64; 2],
        axis_b: [f64; 2],
        relative_angle_rad: f64,
    },
    /// Rigid joint: point coincidence plus fixed relative rotation (3 equations).
    Rigid {
        body_a: usize,
        anchor_a: [f64; 2],
        body_b: usize,
        anchor_b: [f64; 2],
    },
}

impl PlanarJoint {
    /// Number of scalar equations (planar DOF removed) the joint contributes.
    pub fn constraint_equations(&self) -> usize {
        match self {
            Self::Revolute { .. } => 2,
            Self::Prismatic { .. } => 2,
            Self::Rigid { .. } => 3,
        }
    }

    pub fn body_indices(&self) -> [usize; 2] {
        match self {
            Self::Revolute { body_a, body_b, .. }
            | Self::Prismatic { body_a, body_b, .. }
            | Self::Rigid { body_a, body_b, .. } => [*body_a, *body_b],
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Revolute { .. } => "revolute",
            Self::Prismatic { .. } => "prismatic",
            Self::Rigid { .. } => "rigid",
        }
    }
}

/// A mechanism driver: the motion input that determines the configuration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum MechanismDriver {
    /// The body's absolute rotation is fixed at `angle_rad`.
    Rotation { body: usize, angle_rad: f64 },
}

impl MechanismDriver {
    pub fn body(&self) -> usize {
        match self {
            Self::Rotation { body, .. } => *body,
        }
    }

    pub fn angle_rad(&self) -> Option<f64> {
        match self {
            Self::Rotation { angle_rad, .. } => Some(*angle_rad),
        }
    }
}

/// A generic planar mechanism: bodies, joints and drivers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanarMechanism {
    pub name: String,
    pub bodies: Vec<PlanarBody>,
    pub joints: Vec<PlanarJoint>,
    pub drivers: Vec<MechanismDriver>,
}

impl PlanarMechanism {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            bodies: Vec::new(),
            joints: Vec::new(),
            drivers: Vec::new(),
        }
    }

    pub fn add_body(&mut self, body: PlanarBody) -> usize {
        let index = self.bodies.len();
        self.bodies.push(body);
        index
    }

    pub fn add_joint(&mut self, joint: PlanarJoint) -> usize {
        let index = self.joints.len();
        self.joints.push(joint);
        index
    }

    pub fn add_driver(&mut self, driver: MechanismDriver) -> usize {
        let index = self.drivers.len();
        self.drivers.push(driver);
        index
    }

    /// Set the angle of one rotation driver, in radians.
    pub fn set_driver_angle(&mut self, driver_index: usize, angle_rad: f64) -> Result<(), String> {
        match self.drivers.get_mut(driver_index) {
            Some(MechanismDriver::Rotation { angle_rad: slot, .. }) => {
                *slot = angle_rad;
                Ok(())
            }
            None => Err(format!(
                "driver #{} does not exist (the mechanism has {} driver(s))",
                driver_index,
                self.drivers.len()
            )),
        }
    }

    /// Replace every body pose (e.g. to seed the next step of a sweep with the previous solution).
    pub fn set_poses(&mut self, poses: &[PlanarPose]) -> Result<(), String> {
        if poses.len() != self.bodies.len() {
            return Err(format!(
                "expected {} body pose(s), got {}",
                self.bodies.len(),
                poses.len()
            ));
        }
        for (body, pose) in self.bodies.iter_mut().zip(poses.iter()) {
            body.pose = *pose;
        }
        Ok(())
    }

    /// Grübler–Kutzbach planar mobility of the mechanism **without** its drivers:
    /// `F = 3·(movable bodies) − Σ joint equations`, where a joint between two grounded bodies
    /// constrains nothing.
    pub fn dof_without_drivers(&self) -> isize {
        let movable = self.bodies.iter().filter(|body| !body.grounded).count() as isize;
        let constraints: isize = self
            .joints
            .iter()
            .filter(|joint| {
                let [a, b] = joint.body_indices();
                !(self.bodies[a].grounded && self.bodies[b].grounded)
            })
            .map(|joint| joint.constraint_equations() as isize)
            .sum();
        3 * movable - constraints
    }

    /// Mobility including the drivers (one equation per driver).
    pub fn planar_dof(&self) -> isize {
        self.dof_without_drivers() - self.drivers.len() as isize
    }

    /// Solve the mechanism at its current driver angles.
    ///
    /// The returned configuration satisfies every joint and driver to the declared relative
    /// tolerance, or the call fails with the last residual (no fake convergence).
    pub fn solve(&self, options: &SolveOptions) -> Result<MechanismSolution, MechanismFailure> {
        let mut system = PlanarConstraintSystem::new(self.clone());
        let outcome = solve(&mut system, options);
        let solved = system.into_mechanism();
        let poses: Vec<PlanarPose> = solved.bodies.iter().map(|body| body.pose).collect();
        match outcome {
            Ok(report) => Ok(MechanismSolution {
                mechanism: solved,
                poses,
                report,
                dof_without_drivers: self.dof_without_drivers(),
                planar_dof: self.planar_dof(),
            }),
            Err(failure) => Err(MechanismFailure { failure, poses }),
        }
    }

    /// Solve the mechanism at one driver angle (convenience for kinematics sweeps).
    pub fn solve_at_driver_angle(
        &self,
        driver_index: usize,
        angle_rad: f64,
        options: &SolveOptions,
    ) -> Result<MechanismSolution, MechanismFailure> {
        let mut driven = self.clone();
        driven
            .set_driver_angle(driver_index, angle_rad)
            .expect("solve_at_driver_angle requires a valid rotation driver index");
        driven.solve(options)
    }
}

/// A solved mechanism configuration.
#[derive(Debug, Clone)]
pub struct MechanismSolution {
    /// The solved mechanism (bodies hold their converged poses, drivers hold the driven value).
    pub mechanism: PlanarMechanism,
    /// All body poses, indexed like [`PlanarMechanism::bodies`].
    pub poses: Vec<PlanarPose>,
    pub report: SolveReport,
    /// Grübler mobility before the drivers are applied.
    pub dof_without_drivers: isize,
    /// Grübler mobility after the drivers are applied (0 for a determined configuration).
    pub planar_dof: isize,
}

/// A failed mechanism solve: the error plus the last configuration the solver reached.
#[derive(Debug, Clone)]
pub struct MechanismFailure {
    pub failure: Box<SolveFailure>,
    pub poses: Vec<PlanarPose>,
}

/// One scalar planar joint/driver equation with analytic gradients.
#[derive(Debug, Clone)]
struct PlanarRow {
    value_mm: f64,
    /// `(body index, gradient w.r.t. [δx, δy, δθ])`.
    gradients: Vec<(usize, [f64; 3])>,
}

fn rotation_derivative(theta_rad: f64, local: [f64; 2]) -> [f64; 2] {
    // d/dθ [R(θ)·local] with R(θ) = [[cos, −sin], [sin, cos]].
    let (sin, cos) = theta_rad.sin_cos();
    [-sin * local[0] - cos * local[1], cos * local[0] - sin * local[1]]
}

fn joint_rows(joint: &PlanarJoint, bodies: &[PlanarBody]) -> Vec<PlanarRow> {
    let lever = ANGULAR_RESIDUAL_LENGTH_MM;
    match joint {
        PlanarJoint::Revolute {
            body_a,
            anchor_a,
            body_b,
            anchor_b,
        } => {
            let pose_a = bodies[*body_a].pose;
            let pose_b = bodies[*body_b].pose;
            let point_a = pose_a.point(*anchor_a);
            let point_b = pose_b.point(*anchor_b);
            let d_a = rotation_derivative(pose_a.theta_rad, *anchor_a);
            let d_b = rotation_derivative(pose_b.theta_rad, *anchor_b);
            let mut rows = Vec::with_capacity(2);
            for axis in 0..2 {
                let mut unit = [0.0_f64; 2];
                unit[axis] = 1.0;
                rows.push(PlanarRow {
                    value_mm: point_a[axis] - point_b[axis],
                    gradients: vec![
                        (*body_a, [unit[0], unit[1], d_a[axis]]),
                        (*body_b, [-unit[0], -unit[1], -d_b[axis]]),
                    ],
                });
            }
            rows
        }
        PlanarJoint::Rigid {
            body_a,
            anchor_a,
            body_b,
            anchor_b,
        } => {
            let mut rows = joint_rows(
                &PlanarJoint::Revolute {
                    body_a: *body_a,
                    anchor_a: *anchor_a,
                    body_b: *body_b,
                    anchor_b: *anchor_b,
                },
                bodies,
            );
            let theta_a = bodies[*body_a].pose.theta_rad;
            let theta_b = bodies[*body_b].pose.theta_rad;
            rows.push(PlanarRow {
                value_mm: lever * (theta_b - theta_a),
                gradients: vec![(*body_a, [0.0, 0.0, -lever]), (*body_b, [0.0, 0.0, lever])],
            });
            rows
        }
        PlanarJoint::Prismatic {
            body_a,
            anchor_a,
            axis_a,
            body_b,
            anchor_b,
            axis_b: _,
            relative_angle_rad,
        } => {
            let pose_a = bodies[*body_a].pose;
            let pose_b = bodies[*body_b].pose;
            let theta_a = pose_a.theta_rad;
            let theta_b = pose_b.theta_rad;
            let point_a = pose_a.point(*anchor_a);
            let point_b = pose_b.point(*anchor_b);
            let axis_world = pose_a.direction(*axis_a);
            // Perpendicular of the shared axis (2D).
            let normal = [-axis_world[1], axis_world[0]];
            let separation = [point_b[0] - point_a[0], point_b[1] - point_a[1]];
            let d_axis = rotation_derivative(theta_a, *axis_a);
            let d_normal = [-d_axis[1], d_axis[0]];
            let d_point_a = rotation_derivative(theta_a, *anchor_a);
            let d_point_b = rotation_derivative(theta_b, *anchor_b);
            let mut rows = Vec::with_capacity(2);
            // 1. The relative rotation is fixed.
            rows.push(PlanarRow {
                value_mm: lever * (theta_b - theta_a - relative_angle_rad),
                gradients: vec![(*body_a, [0.0, 0.0, -lever]), (*body_b, [0.0, 0.0, lever])],
            });
            // 2. The relative translation has no component perpendicular to the shared axis.
            let value = normal[0] * separation[0] + normal[1] * separation[1];
            let gradient_a_theta = d_normal[0] * separation[0] + d_normal[1] * separation[1]
                - (normal[0] * d_point_a[0] + normal[1] * d_point_a[1]);
            let gradient_b_theta = normal[0] * d_point_b[0] + normal[1] * d_point_b[1];
            rows.push(PlanarRow {
                value_mm: value,
                gradients: vec![
                    (*body_a, [-normal[0], -normal[1], gradient_a_theta]),
                    (*body_b, [normal[0], normal[1], gradient_b_theta]),
                ],
            });
            rows
        }
    }
}

/// The driver as one constraint-system group: a single row `lever · (θ_body − driver angle)`.
fn driver_rows(driver: &MechanismDriver, bodies: &[PlanarBody]) -> Vec<PlanarRow> {
    match driver {
        MechanismDriver::Rotation { body, angle_rad } => {
            let theta = bodies[*body].pose.theta_rad;
            vec![PlanarRow {
                value_mm: ANGULAR_RESIDUAL_LENGTH_MM * (theta - angle_rad),
                gradients: vec![(*body, [0.0, 0.0, ANGULAR_RESIDUAL_LENGTH_MM])],
            }]
        }
    }
}

/// The mechanism as a [`ConstraintSystem`]: every movable body carries `[x, y, θ]`.
#[derive(Debug, Clone)]
struct PlanarConstraintSystem {
    mechanism: PlanarMechanism,
    movable: Vec<usize>,
    variable_offset: Vec<Option<usize>>,
}

impl PlanarConstraintSystem {
    fn new(mechanism: PlanarMechanism) -> Self {
        let mut variable_offset = vec![None; mechanism.bodies.len()];
        let mut movable = Vec::new();
        for (index, body) in mechanism.bodies.iter().enumerate() {
            if !body.grounded {
                variable_offset[index] = Some(movable.len() * 3);
                movable.push(index);
            }
        }
        Self {
            mechanism,
            movable,
            variable_offset,
        }
    }

    fn into_mechanism(self) -> PlanarMechanism {
        self.mechanism
    }

    fn per_group_rows(&self) -> Vec<Vec<PlanarRow>> {
        let mut groups = Vec::with_capacity(self.mechanism.joints.len() + self.mechanism.drivers.len());
        for joint in &self.mechanism.joints {
            groups.push(joint_rows(joint, &self.mechanism.bodies));
        }
        for driver in &self.mechanism.drivers {
            groups.push(driver_rows(driver, &self.mechanism.bodies));
        }
        groups
    }

    fn characteristic_length(&self) -> f64 {
        let mut length = 1.0_f64;
        for joint in &self.mechanism.joints {
            let anchors: [[f64; 2]; 2] = match joint {
                PlanarJoint::Revolute { anchor_a, anchor_b, .. }
                | PlanarJoint::Prismatic { anchor_a, anchor_b, .. }
                | PlanarJoint::Rigid { anchor_a, anchor_b, .. } => [*anchor_a, *anchor_b],
            };
            for anchor in anchors {
                let norm = anchor[0].hypot(anchor[1]);
                if norm.is_finite() && norm > length {
                    length = norm;
                }
            }
            // Include the joint span so a mechanism whose anchors are all at the origin still has
            // a sensible characteristic length.
            let [body_a, body_b] = joint.body_indices();
            let pose_a = self.mechanism.bodies[body_a].pose;
            let pose_b = self.mechanism.bodies[body_b].pose;
            let span = (pose_b.x - pose_a.x).hypot(pose_b.y - pose_a.y);
            if span.is_finite() && span > length {
                length = span;
            }
        }
        for body in &self.mechanism.bodies {
            let norm = body.pose.x.hypot(body.pose.y);
            if norm.is_finite() && norm > length {
                length = norm;
            }
        }
        length
    }
}

impl ConstraintSystem for PlanarConstraintSystem {
    fn variable_count(&self) -> usize {
        self.movable.len() * 3
    }

    fn residuals(&self) -> Vec<ScalarRow> {
        let mut rows = Vec::new();
        for (group, group_rows_list) in self.per_group_rows().iter().enumerate() {
            for row in group_rows_list {
                rows.push(ScalarRow {
                    value_mm: row.value_mm,
                    group,
                });
            }
        }
        rows
    }

    fn jacobian(&self) -> nalgebra::DMatrix<f64> {
        let groups = self.per_group_rows();
        let row_count: usize = groups.iter().map(Vec::len).sum();
        let column_count = self.variable_count();
        let mut jacobian = nalgebra::DMatrix::zeros(row_count, column_count);
        let mut row_index = 0;
        for group_rows in &groups {
            for row in group_rows {
                for (body, gradient) in &row.gradients {
                    if let Some(offset) = self.variable_offset[*body] {
                        for axis in 0..3 {
                            jacobian[(row_index, offset + axis)] += gradient[axis];
                        }
                    }
                }
                row_index += 1;
            }
        }
        jacobian
    }

    fn apply_delta(&mut self, delta: &nalgebra::DVector<f64>) {
        for (movable_index, body_index) in self.movable.iter().enumerate() {
            let base = movable_index * 3;
            let body = &mut self.mechanism.bodies[*body_index];
            body.pose.x += delta[base];
            body.pose.y += delta[base + 1];
            body.pose.theta_rad += delta[base + 2];
        }
    }

    fn characteristic_length_mm(&self) -> f64 {
        self.characteristic_length()
    }

    fn group_label(&self, group: usize) -> String {
        let joint_count = self.mechanism.joints.len();
        if group < joint_count {
            let joint = &self.mechanism.joints[group];
            let [a, b] = joint.body_indices();
            format!(
                "joint #{} ({} between '{}' and '{}')",
                group,
                joint.kind_name(),
                self.mechanism.bodies[a].name,
                self.mechanism.bodies[b].name
            )
        } else {
            let driver_index = group - joint_count;
            match self.mechanism.drivers.get(driver_index) {
                Some(driver) => format!(
                    "driver #{} (rotation of '{}')",
                    driver_index,
                    self.mechanism.bodies[driver.body()].name
                ),
                None => format!("driver #{driver_index}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn four_bar() -> PlanarMechanism {
        // Crank-rocker: a = 30 (crank), b = 120 (coupler), c = 90 (rocker), d = 140 (ground).
        // Grashof: s + l = 30 + 140 <= 120 + 90 = 210, shortest link adjacent to ground.
        let mut mechanism = PlanarMechanism::new("four-bar");
        mechanism.add_body(PlanarBody::new("ground", true, PlanarPose::identity()));
        mechanism.add_body(PlanarBody::new("crank", false, PlanarPose::new(0.0, 0.0, 0.3)));
        mechanism.add_body(PlanarBody::new("coupler", false, PlanarPose::new(45.0, 12.0, 0.8)));
        mechanism.add_body(PlanarBody::new("rocker", false, PlanarPose::new(140.0, 0.0, 1.2)));
        mechanism.add_joint(PlanarJoint::Revolute {
            body_a: 0,
            anchor_a: [0.0, 0.0],
            body_b: 1,
            anchor_b: [0.0, 0.0],
        });
        mechanism.add_joint(PlanarJoint::Revolute {
            body_a: 1,
            anchor_a: [30.0, 0.0],
            body_b: 2,
            anchor_b: [0.0, 0.0],
        });
        mechanism.add_joint(PlanarJoint::Revolute {
            body_a: 2,
            anchor_a: [120.0, 0.0],
            body_b: 3,
            anchor_b: [90.0, 0.0],
        });
        mechanism.add_joint(PlanarJoint::Revolute {
            body_a: 3,
            anchor_a: [0.0, 0.0],
            body_b: 0,
            anchor_b: [140.0, 0.0],
        });
        mechanism.add_driver(MechanismDriver::Rotation {
            body: 1,
            angle_rad: 0.0,
        });
        mechanism
    }

    #[test]
    fn analytic_jacobian_matches_central_differences() {
        let mechanism = four_bar();
        let system = PlanarConstraintSystem::new(mechanism);
        let analytic = system.jacobian();
        let mut numeric = nalgebra::DMatrix::zeros(analytic.nrows(), analytic.ncols());
        let step = 1e-6;
        let base_rows = system.residuals();
        for variable in 0..analytic.ncols() {
            let mut delta = nalgebra::DVector::zeros(analytic.ncols());
            delta[variable] = step;
            let mut plus = system.clone();
            plus.apply_delta(&delta);
            let mut minus = system.clone();
            minus.apply_delta(&-delta);
            let plus_rows = plus.residuals();
            let minus_rows = minus.residuals();
            for row in 0..base_rows.len() {
                numeric[(row, variable)] = (plus_rows[row].value_mm - minus_rows[row].value_mm) / (2.0 * step);
            }
        }
        let mut max_difference = 0.0_f64;
        let mut max_entry = 0.0_f64;
        for row in 0..analytic.nrows() {
            for column in 0..analytic.ncols() {
                max_entry = max_entry.max(analytic[(row, column)].abs());
                max_difference = max_difference.max((analytic[(row, column)] - numeric[(row, column)]).abs());
            }
        }
        assert!(
            max_difference <= 1e-6 * max_entry.max(1.0),
            "planar analytic Jacobian differs by {max_difference:e} (largest entry {max_entry:e})"
        );
    }

    #[test]
    fn planar_dof_of_a_four_bar_is_one_before_and_zero_after_the_driver() {
        let mechanism = four_bar();
        assert_eq!(mechanism.dof_without_drivers(), 1);
        assert_eq!(mechanism.planar_dof(), 0);
    }

    #[test]
    fn unreachable_driver_angle_fails_instead_of_returning_a_pose() {
        // A rigid four-link loop with all four joints revolute has mobility 1; driving the crank
        // to a *second independent* angle over-determines it and must fail.
        let mut mechanism = four_bar();
        mechanism.add_driver(MechanismDriver::Rotation {
            body: 3,
            angle_rad: 2.5,
        });
        let failure = mechanism
            .solve(&SolveOptions::default())
            .expect_err("two independent drivers on a 1-DOF loop must be reported as unsatisfiable");
        assert!(failure.failure.residuals.max_residual_mm > 1e-3);
        assert!(!failure.failure.suggestion.is_empty());
    }
}
