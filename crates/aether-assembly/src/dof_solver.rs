//! WP-I3 / M16 — the 3D assembly constraint solver (damped Gauss–Newton over SE(3)) and the
//! degree-of-freedom (DOF) diagnosis built on its Jacobian.
//!
//! # What this module is
//!
//! * **Pose solver** ([`solve_assembly`] / [`AssemblyGraph::solve_constraints`]): every mate of
//!   [`MateConstraint`](crate::mates::MateConstraint) contributes scalar residual equations in
//!   millimetres (angular errors are converted with the historical
//!   [`crate::mates::ANGULAR_RESIDUAL_LENGTH_MM`] lever arm). Ungrounded parts carry a 6-DOF
//!   increment — a body-frame rotation plus a world-frame translation — and the shared
//!   [`crate::constraint_solver`] core minimises the residual with Levenberg–Marquardt. The
//!   Jacobian is **analytic** (see the unit tests: every mate kind's analytic Jacobian is checked
//!   against a central-difference oracle). The declared convergence criterion is the *relative*
//!   residual `max |r| / characteristic_length <= 1e-6`.
//! * **DOF diagnosis** ([`diagnose_dof`] / [`AssemblyGraph::diagnose_degrees_of_freedom`]): the rank
//!   of the constraint Jacobian is the number of independent constraints, its null space is the
//!   remaining (unconstrained) motion, dependent rows are redundancy (over-constraint) and a
//!   left-null direction with a non-zero residual combination is a locally contradictory
//!   (conflicting) constraint set. All of it is reported, per mate, with numbers.
//!
//! # Honesty contract
//!
//! * No fake convergence: [`solve_assembly`] returns `Err` with the last residual and an actionable
//!   suggestion whenever the relative residual stays above the declared tolerance. Nothing is
//!   silently translated to make the residual look satisfied.
//! * Grounded parts never move. If every part is grounded and the constraints are violated, the
//!   solver fails with [`SolveFailureKind::NoFreeVariables`](crate::constraint_solver::SolveFailureKind)
//!   instead of reporting a solution it could not have produced.
//! * The solver mutates the graph in place (accepted pose, or the best iterate on failure) so a
//!   caller can always inspect the state the numbers were computed from.

use std::collections::{BTreeMap, BTreeSet};

use nalgebra::{DMatrix, Isometry3, Matrix3, Point3, Translation3, UnitQuaternion, Vector3};
use serde::{Deserialize, Serialize};

use crate::constraint_solver::{
    left_null_residual, matrix_rank, null_space_component, null_space_dimension, solve, summarize, ConstraintSystem,
    ResidualSummary, ScalarRow, SolveFailure, SolveFailureKind, SolveOptions, SolveReport,
};
use crate::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint, ANGULAR_RESIDUAL_LENGTH_MM};

/// Direction vectors shorter than this are treated as the documented fallback axis (z), mirroring
/// `mates.rs::unit_or`.
const DIRECTION_EPSILON: f64 = 1e-12;

fn skew(vector: Vector3<f64>) -> Matrix3<f64> {
    Matrix3::new(
        0.0, -vector.z, vector.y, vector.z, 0.0, -vector.x, -vector.y, vector.x, 0.0,
    )
}

fn rotation_matrix(pose: &Isometry3<f64>) -> Matrix3<f64> {
    *pose.rotation.to_rotation_matrix().matrix()
}

fn world_point(part: &AssemblyPartInstance, local: [f64; 3]) -> Vector3<f64> {
    part.pose.transform_point(&Point3::from(local)).coords
}

fn unit_or(vector: Vector3<f64>, fallback: Vector3<f64>) -> Vector3<f64> {
    let norm = vector.norm();
    if norm > DIRECTION_EPSILON {
        vector / norm
    } else {
        fallback
    }
}

fn world_dir(part: &AssemblyPartInstance, local: [f64; 3]) -> Vector3<f64> {
    unit_or(part.pose.transform_vector(&Vector3::from(local)), Vector3::z())
}

/// `∂(world point)/∂(body-frame rotation increment)`: `−R [x]×` (3×3, mm/rad).
fn point_derivative(part: &AssemblyPartInstance, local: [f64; 3]) -> Matrix3<f64> {
    -rotation_matrix(&part.pose) * skew(Vector3::from(local))
}

/// `∂(world direction)/∂(body-frame rotation increment)`: `−R [u]×` (3×3, 1/rad).
fn direction_derivative(part: &AssemblyPartInstance, local: [f64; 3]) -> Matrix3<f64> {
    let vector = Vector3::from(local);
    if vector.norm() <= DIRECTION_EPSILON {
        // The direction fell back to the constant z axis, so it does not depend on the pose.
        return Matrix3::zeros();
    }
    -rotation_matrix(&part.pose) * skew(vector / vector.norm())
}

/// A gradient with respect to one part's 6-DOF increment `[δθx, δθy, δθz, δtx, δty, δtz]`.
type Gradient6 = [f64; 6];

fn grad6(rotation: Vector3<f64>, translation: Vector3<f64>) -> Gradient6 {
    [
        rotation.x,
        rotation.y,
        rotation.z,
        translation.x,
        translation.y,
        translation.z,
    ]
}

fn zero_translation() -> Vector3<f64> {
    Vector3::zeros()
}

/// One scalar mate residual together with the analytic gradient of every part it involves.
#[derive(Debug, Clone)]
struct MateRow {
    value_mm: f64,
    /// `(part index, gradient of this row w.r.t. that part's 6-DOF increment)`.
    gradients: Vec<(usize, Gradient6)>,
}

/// Convert one mate into its scalar residual rows and analytic gradients.
///
/// Formulations mirror `mates.rs` so the measured residual of an unsatisfied mate keeps the same
/// physical meaning as the WP-D2 satisfaction report:
/// * `CoincidentPoints` / `DistancePoints` — world-point coincidence / separation (mm).
/// * `ParallelAxes`, `CoincidentPlanes`, `PlaneMateDistance`, `ConcentricAxes` — a 3-row
///   `L·(a × b)` alignment block (rank 2, `L` = angular lever arm) plus the translational rows.
/// * `AngleBetweenPlanes` — `L·(angle − target)`; when the angle is singular (target at 0 or 180°)
///   it falls back to the 2-constraint cross-product form and the diagnosis reports rank 2.
fn mate_rows(mate: &MateConstraint, parts: &[AssemblyPartInstance]) -> Vec<MateRow> {
    match mate {
        MateConstraint::CoincidentPoints {
            part_a,
            local_pt_a,
            part_b,
            local_pt_b,
        } => {
            let point_a = world_point(&parts[*part_a], *local_pt_a);
            let point_b = world_point(&parts[*part_b], *local_pt_b);
            let derivative_a = point_derivative(&parts[*part_a], *local_pt_a);
            let derivative_b = point_derivative(&parts[*part_b], *local_pt_b);
            let mut rows = Vec::with_capacity(3);
            for axis in 0..3 {
                let mut unit = Vector3::zeros();
                unit[axis] = 1.0;
                // ∂(point_axis)/∂δθ_j is row `axis` of the point derivative, not a column.
                let rotation_a = derivative_a.row(axis).transpose().into_owned();
                let rotation_b = derivative_b.row(axis).transpose().into_owned();
                let gradient_a = grad6(rotation_a, unit);
                let gradient_b = grad6(-rotation_b, -unit);
                rows.push(MateRow {
                    value_mm: point_a[axis] - point_b[axis],
                    gradients: vec![(*part_a, gradient_a), (*part_b, gradient_b)],
                });
            }
            rows
        }
        MateConstraint::DistancePoints {
            part_a,
            local_pt_a,
            part_b,
            local_pt_b,
            distance_mm,
        } => {
            let point_a = world_point(&parts[*part_a], *local_pt_a);
            let point_b = world_point(&parts[*part_b], *local_pt_b);
            let delta = point_b - point_a;
            let distance = delta.norm();
            let direction = if distance > DIRECTION_EPSILON {
                delta / distance
            } else {
                Vector3::x()
            };
            let derivative_a = point_derivative(&parts[*part_a], *local_pt_a);
            let derivative_b = point_derivative(&parts[*part_b], *local_pt_b);
            let gradient_a = grad6(-(derivative_a.transpose() * direction), -direction);
            let gradient_b = grad6(derivative_b.transpose() * direction, direction);
            vec![MateRow {
                value_mm: distance - distance_mm,
                gradients: vec![(*part_a, gradient_a), (*part_b, gradient_b)],
            }]
        }
        MateConstraint::ParallelAxes {
            part_a,
            local_axis_a,
            part_b,
            local_axis_b,
        } => {
            let axis_a = world_dir(&parts[*part_a], *local_axis_a);
            let axis_b = world_dir(&parts[*part_b], *local_axis_b);
            let cross = axis_a.cross(&axis_b);
            let derivative_a = direction_derivative(&parts[*part_a], *local_axis_a);
            let derivative_b = direction_derivative(&parts[*part_b], *local_axis_b);
            let mut rows = Vec::with_capacity(3);
            for axis in 0..3 {
                let mut gradient_a = Vector3::zeros();
                let mut gradient_b = Vector3::zeros();
                for column in 0..3 {
                    let delta_a = derivative_a.column(column).into_owned();
                    let delta_b = derivative_b.column(column).into_owned();
                    gradient_a[column] = ANGULAR_RESIDUAL_LENGTH_MM * delta_a.cross(&axis_b)[axis];
                    gradient_b[column] = ANGULAR_RESIDUAL_LENGTH_MM * axis_a.cross(&delta_b)[axis];
                }
                rows.push(MateRow {
                    value_mm: ANGULAR_RESIDUAL_LENGTH_MM * cross[axis],
                    gradients: vec![
                        (*part_a, grad6(gradient_a, zero_translation())),
                        (*part_b, grad6(gradient_b, zero_translation())),
                    ],
                });
            }
            rows
        }
        MateConstraint::CoincidentPlanes {
            part_a,
            local_origin_a,
            local_normal_a,
            part_b,
            local_origin_b,
            local_normal_b,
        } => {
            let normal_a = world_dir(&parts[*part_a], *local_normal_a);
            let normal_b = world_dir(&parts[*part_b], *local_normal_b);
            let cross = normal_a.cross(&normal_b);
            let d_normal_a = direction_derivative(&parts[*part_a], *local_normal_a);
            let d_normal_b = direction_derivative(&parts[*part_b], *local_normal_b);
            let mut rows = Vec::with_capacity(4);
            for axis in 0..3 {
                let mut gradient_a = Vector3::zeros();
                let mut gradient_b = Vector3::zeros();
                for column in 0..3 {
                    let delta_a = d_normal_a.column(column).into_owned();
                    let delta_b = d_normal_b.column(column).into_owned();
                    gradient_a[column] = ANGULAR_RESIDUAL_LENGTH_MM * delta_a.cross(&normal_b)[axis];
                    gradient_b[column] = ANGULAR_RESIDUAL_LENGTH_MM * normal_a.cross(&delta_b)[axis];
                }
                rows.push(MateRow {
                    value_mm: ANGULAR_RESIDUAL_LENGTH_MM * cross[axis],
                    gradients: vec![
                        (*part_a, grad6(gradient_a, zero_translation())),
                        (*part_b, grad6(gradient_b, zero_translation())),
                    ],
                });
            }
            // Coplanarity: the two origins must lie on one plane.
            let origin_a = world_point(&parts[*part_a], *local_origin_a);
            let origin_b = world_point(&parts[*part_b], *local_origin_b);
            let offset = (origin_b - origin_a).dot(&normal_a);
            let d_origin_a = point_derivative(&parts[*part_a], *local_origin_a);
            let d_origin_b = point_derivative(&parts[*part_b], *local_origin_b);
            let mut gradient_a = Vector3::zeros();
            let mut gradient_b = Vector3::zeros();
            let separation = origin_b - origin_a;
            for column in 0..3 {
                let delta_a = d_origin_a.column(column).into_owned();
                let delta_b = d_origin_b.column(column).into_owned();
                gradient_a[column] = -normal_a.dot(&delta_a) + separation.dot(&d_normal_a.column(column).into_owned());
                gradient_b[column] = normal_a.dot(&delta_b);
            }
            rows.push(MateRow {
                value_mm: offset,
                gradients: vec![
                    (*part_a, grad6(gradient_a, -normal_a)),
                    (*part_b, grad6(gradient_b, normal_a)),
                ],
            });
            // Direction semantics (legacy `mates.rs`): the two normals must be *anti-parallel*
            // (dot = -1), not merely collinear. The cross-product block above cannot distinguish
            // +1 from -1; this row removes the +1 branch. It is stationary at the solution (dot is
            // an extremum there), so it adds cost without adding constraint rank.
            let direction_value = ANGULAR_RESIDUAL_LENGTH_MM * (1.0 + normal_a.dot(&normal_b));
            let mut direction_gradient_a = Vector3::zeros();
            let mut direction_gradient_b = Vector3::zeros();
            for column in 0..3 {
                let delta_a = d_normal_a.column(column).into_owned();
                let delta_b = d_normal_b.column(column).into_owned();
                direction_gradient_a[column] = ANGULAR_RESIDUAL_LENGTH_MM * delta_a.dot(&normal_b);
                direction_gradient_b[column] = ANGULAR_RESIDUAL_LENGTH_MM * normal_a.dot(&delta_b);
            }
            rows.push(MateRow {
                value_mm: direction_value,
                gradients: vec![
                    (*part_a, grad6(direction_gradient_a, zero_translation())),
                    (*part_b, grad6(direction_gradient_b, zero_translation())),
                ],
            });
            rows
        }
        MateConstraint::PlaneMateDistance {
            part_a,
            local_origin_a,
            local_normal_a,
            part_b,
            local_origin_b,
            local_normal_b,
            distance_mm,
        } => {
            // The offset mate is the coplanar mate with a non-zero separation along `normal_a`.
            let mut rows = mate_rows(
                &MateConstraint::CoincidentPlanes {
                    part_a: *part_a,
                    local_origin_a: *local_origin_a,
                    local_normal_a: *local_normal_a,
                    part_b: *part_b,
                    local_origin_b: *local_origin_b,
                    local_normal_b: *local_normal_b,
                },
                parts,
            );
            // Row layout: 0..=2 alignment block, 3 coplanarity offset, 4 anti-parallel direction.
            debug_assert_eq!(
                rows.len(),
                5,
                "plane-pair rows are cross x3 + coplanarity + anti-parallel direction"
            );
            if let Some(offset_row) = rows.get_mut(3) {
                offset_row.value_mm -= distance_mm;
            }
            rows
        }
        MateConstraint::ConcentricAxes {
            part_a,
            local_origin_a,
            local_axis_a,
            part_b,
            local_origin_b,
            local_axis_b,
        } => {
            let axis_a = world_dir(&parts[*part_a], *local_axis_a);
            let axis_b = world_dir(&parts[*part_b], *local_axis_b);
            let cross = axis_a.cross(&axis_b);
            let d_axis_a = direction_derivative(&parts[*part_a], *local_axis_a);
            let d_axis_b = direction_derivative(&parts[*part_b], *local_axis_b);
            let mut rows = Vec::with_capacity(6);
            for axis in 0..3 {
                let mut gradient_a = Vector3::zeros();
                let mut gradient_b = Vector3::zeros();
                for column in 0..3 {
                    let delta_a = d_axis_a.column(column).into_owned();
                    let delta_b = d_axis_b.column(column).into_owned();
                    gradient_a[column] = ANGULAR_RESIDUAL_LENGTH_MM * delta_a.cross(&axis_b)[axis];
                    gradient_b[column] = ANGULAR_RESIDUAL_LENGTH_MM * axis_a.cross(&delta_b)[axis];
                }
                rows.push(MateRow {
                    value_mm: ANGULAR_RESIDUAL_LENGTH_MM * cross[axis],
                    gradients: vec![
                        (*part_a, grad6(gradient_a, zero_translation())),
                        (*part_b, grad6(gradient_b, zero_translation())),
                    ],
                });
            }
            // Axis coincidence: the perpendicular component of (origin_a − origin_b) must vanish.
            let origin_a = world_point(&parts[*part_a], *local_origin_a);
            let origin_b = world_point(&parts[*part_b], *local_origin_b);
            let delta = origin_a - origin_b;
            let perpendicular = delta - axis_a * axis_a.dot(&delta);
            let axis_dot_delta = axis_a.dot(&delta);
            let d_origin_a = point_derivative(&parts[*part_a], *local_origin_a);
            let d_origin_b = point_derivative(&parts[*part_b], *local_origin_b);
            for axis in 0..3 {
                let mut gradient_a = Vector3::zeros();
                let mut gradient_b = Vector3::zeros();
                for column in 0..3 {
                    let d_delta_a = d_origin_a.column(column).into_owned();
                    let d_axis = d_axis_a.column(column).into_owned();
                    let projected = d_delta_a - axis_a * axis_a.dot(&d_delta_a);
                    gradient_a[column] = (projected - axis_dot_delta * d_axis - d_axis.dot(&delta) * axis_a)[axis];
                    let d_delta_b = -d_origin_b.column(column).into_owned();
                    let projected_b = d_delta_b - axis_a * axis_a.dot(&d_delta_b);
                    gradient_b[column] = projected_b[axis];
                }
                let mut translation_a = Vector3::zeros();
                let mut translation_b = Vector3::zeros();
                for column in 0..3 {
                    let mut unit = Vector3::zeros();
                    unit[column] = 1.0;
                    let projected = unit - axis_a * axis_a[column];
                    translation_a[column] = projected[axis];
                    translation_b[column] = -projected[axis];
                }
                rows.push(MateRow {
                    value_mm: perpendicular[axis],
                    gradients: vec![
                        (*part_a, grad6(gradient_a, translation_a)),
                        (*part_b, grad6(gradient_b, translation_b)),
                    ],
                });
            }
            rows
        }
        MateConstraint::AngleBetweenPlanes {
            part_a,
            local_normal_a,
            part_b,
            local_normal_b,
            angle_deg,
        } => {
            let normal_a = world_dir(&parts[*part_a], *local_normal_a);
            let normal_b = world_dir(&parts[*part_b], *local_normal_b);
            let cosine = normal_a.dot(&normal_b).clamp(-1.0, 1.0);
            let angle = cosine.acos();
            let target = angle_deg.to_radians().clamp(0.0, std::f64::consts::PI);
            let sine = (1.0 - cosine * cosine).sqrt();
            let d_normal_a = direction_derivative(&parts[*part_a], *local_normal_a);
            let d_normal_b = direction_derivative(&parts[*part_b], *local_normal_b);
            let target_singular = target <= ANGLE_SINGULAR_EPS || target >= std::f64::consts::PI - ANGLE_SINGULAR_EPS;
            if target_singular {
                // 0°/180° targets are *directional* relations (parallel / anti-parallel) that the
                // unsigned angle cannot express. The solver refuses such targets as ambiguous
                // before iterating; these rows keep the diagnosis residual honest (the direction
                // row is zero only on the required branch, 2L on the opposite one).
                let (sign, signed) = if target <= ANGLE_SINGULAR_EPS {
                    (-1.0, 1.0 - cosine)
                } else {
                    (1.0, 1.0 + cosine)
                };
                let cross = normal_a.cross(&normal_b);
                let mut rows = Vec::with_capacity(4);
                for axis in 0..3 {
                    let mut gradient_a = Vector3::zeros();
                    let mut gradient_b = Vector3::zeros();
                    for column in 0..3 {
                        let delta_a = d_normal_a.column(column).into_owned();
                        let delta_b = d_normal_b.column(column).into_owned();
                        gradient_a[column] = ANGULAR_RESIDUAL_LENGTH_MM * delta_a.cross(&normal_b)[axis];
                        gradient_b[column] = ANGULAR_RESIDUAL_LENGTH_MM * normal_a.cross(&delta_b)[axis];
                    }
                    rows.push(MateRow {
                        value_mm: ANGULAR_RESIDUAL_LENGTH_MM * cross[axis],
                        gradients: vec![
                            (*part_a, grad6(gradient_a, zero_translation())),
                            (*part_b, grad6(gradient_b, zero_translation())),
                        ],
                    });
                }
                let mut gradient_a = Vector3::zeros();
                let mut gradient_b = Vector3::zeros();
                for column in 0..3 {
                    let delta_a = d_normal_a.column(column).into_owned();
                    let delta_b = d_normal_b.column(column).into_owned();
                    gradient_a[column] = sign * ANGULAR_RESIDUAL_LENGTH_MM * delta_a.dot(&normal_b);
                    gradient_b[column] = sign * ANGULAR_RESIDUAL_LENGTH_MM * normal_a.dot(&delta_b);
                }
                rows.push(MateRow {
                    value_mm: ANGULAR_RESIDUAL_LENGTH_MM * signed,
                    gradients: vec![
                        (*part_a, grad6(gradient_a, zero_translation())),
                        (*part_b, grad6(gradient_b, zero_translation())),
                    ],
                });
                rows
            } else if sine > ANGLE_SINGULAR_EPS {
                let mut gradient_a = Vector3::zeros();
                let mut gradient_b = Vector3::zeros();
                for column in 0..3 {
                    let delta_a = d_normal_a.column(column).into_owned();
                    let delta_b = d_normal_b.column(column).into_owned();
                    gradient_a[column] = -ANGULAR_RESIDUAL_LENGTH_MM * normal_b.dot(&delta_a) / sine;
                    gradient_b[column] = -ANGULAR_RESIDUAL_LENGTH_MM * normal_a.dot(&delta_b) / sine;
                }
                vec![MateRow {
                    value_mm: ANGULAR_RESIDUAL_LENGTH_MM * (angle - target),
                    gradients: vec![
                        (*part_a, grad6(gradient_a, zero_translation())),
                        (*part_b, grad6(gradient_b, zero_translation())),
                    ],
                }]
            } else {
                // Generic target started exactly parallel/anti-parallel: the scalar angle residual
                // is stationary here (zero gradient). The solver refuses this state as ambiguous
                // before iterating; the honest scalar residual stops the diagnosis from calling the
                // configuration satisfied.
                vec![MateRow {
                    value_mm: ANGULAR_RESIDUAL_LENGTH_MM * (angle - target),
                    gradients: vec![
                        (*part_a, grad6(Vector3::zeros(), zero_translation())),
                        (*part_b, grad6(Vector3::zeros(), zero_translation())),
                    ],
                }]
            }
        }
    }
}

/// The assembly mate graph as a [`ConstraintSystem`]: ungrounded parts carry 6 variables each,
/// every mate contributes its rows in declaration order.
#[derive(Debug, Clone)]
pub struct AssemblyMateSystem {
    graph: AssemblyGraph,
    movable: Vec<usize>,
    variable_offset: Vec<Option<usize>>,
}

impl AssemblyMateSystem {
    /// Build the system over a copy of `graph` (the graph is not mutated by construction).
    pub fn new(graph: AssemblyGraph) -> Self {
        let mut variable_offset = vec![None; graph.parts.len()];
        let mut movable = Vec::new();
        for (index, part) in graph.parts.iter().enumerate() {
            if !part.is_grounded {
                variable_offset[index] = Some(movable.len() * 6);
                movable.push(index);
            }
        }
        Self {
            graph,
            movable,
            variable_offset,
        }
    }

    /// The graph state this system currently represents (after any applied increments).
    pub fn graph(&self) -> &AssemblyGraph {
        &self.graph
    }

    /// Consume the system and return the (possibly moved) graph.
    pub fn into_graph(self) -> AssemblyGraph {
        self.graph
    }

    /// Number of ungrounded parts (the parts that may move).
    pub fn movable_part_count(&self) -> usize {
        self.movable.len()
    }

    fn per_mate_rows(&self) -> Vec<Vec<MateRow>> {
        self.graph
            .mates
            .iter()
            .map(|mate| mate_rows(mate, &self.graph.parts))
            .collect()
    }

    fn characteristic_length(&self) -> f64 {
        let mut length = 1.0_f64;
        for part in &self.graph.parts {
            let diagonal = Vector3::from(part.local_bbox_max) - Vector3::from(part.local_bbox_min);
            let norm = diagonal.norm();
            if norm.is_finite() && norm > length {
                length = norm;
            }
        }
        length
    }
}

impl ConstraintSystem for AssemblyMateSystem {
    fn variable_count(&self) -> usize {
        self.movable.len() * 6
    }

    fn residuals(&self) -> Vec<ScalarRow> {
        let mut rows = Vec::new();
        for (mate_index, mate_row_list) in self.per_mate_rows().iter().enumerate() {
            for row in mate_row_list {
                rows.push(ScalarRow {
                    value_mm: row.value_mm,
                    group: mate_index,
                });
            }
        }
        rows
    }

    fn jacobian(&self) -> DMatrix<f64> {
        let per_mate_rows = self.per_mate_rows();
        let row_count: usize = per_mate_rows.iter().map(Vec::len).sum();
        let column_count = self.variable_count();
        let mut jacobian = DMatrix::zeros(row_count, column_count);
        let mut row_index = 0;
        for mate_rows in &per_mate_rows {
            for row in mate_rows {
                for (part, gradient) in &row.gradients {
                    if let Some(offset) = self.variable_offset[*part] {
                        for axis in 0..6 {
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
        for (movable_index, part_index) in self.movable.iter().enumerate() {
            let base = movable_index * 6;
            let rotation_increment = Vector3::new(delta[base], delta[base + 1], delta[base + 2]);
            let translation_increment = Vector3::new(delta[base + 3], delta[base + 4], delta[base + 5]);
            let part = &mut self.graph.parts[*part_index];
            // Body-frame rotation increment then world-frame translation increment:
            // p' = R exp(δθ) x + t + δt.
            part.pose.rotation *= UnitQuaternion::from_scaled_axis(rotation_increment);
            part.pose.translation = Translation3::from(part.pose.translation.vector + translation_increment);
        }
    }

    fn characteristic_length_mm(&self) -> f64 {
        self.characteristic_length()
    }

    fn group_label(&self, group: usize) -> String {
        match self.graph.mates.get(group) {
            Some(mate) => {
                let [a, b] = mate.part_indices();
                format!(
                    "mate #{} ({} between '{}' and '{}')",
                    group,
                    mate.kind_name(),
                    self.graph.parts[a].name,
                    self.graph.parts[b].name
                )
            }
            None => format!("mate #{group}"),
        }
    }
}

/// Threshold below which two normals are treated as exactly parallel/anti-parallel.
const PARALLEL_DOT_EPS: f64 = 1e-6;

/// Threshold below which the angle residual's gradient is considered singular.
const ANGLE_SINGULAR_EPS: f64 = 1e-9;

/// Detect constraints the solver must not silently guess (review P2-1 / P2-2).
fn detect_ambiguous_mates(graph: &AssemblyGraph) -> Option<(String, String)> {
    for (index, mate) in graph.mates.iter().enumerate() {
        match mate {
            MateConstraint::CoincidentPlanes {
                part_a,
                local_normal_a,
                part_b,
                local_normal_b,
                ..
            }
            | MateConstraint::PlaneMateDistance {
                part_a,
                local_normal_a,
                part_b,
                local_normal_b,
                ..
            } => {
                let normal_a = world_dir(&graph.parts[*part_a], *local_normal_a);
                let normal_b = world_dir(&graph.parts[*part_b], *local_normal_b);
                let dot = normal_a.dot(&normal_b);
                if dot > 1.0 - PARALLEL_DOT_EPS {
                    return Some((
                        format!(
                            "mate #{} ({}) is direction-ambiguous: the plane mate requires \
                             anti-parallel normals (legacy semantics, dot = -1) but the assembly \
                             starts with parallel normals (dot = {dot:.6}); the required 180° \
                             flip is a discrete choice the solver must not guess",
                            index,
                            mate.kind_name()
                        ),
                        "flip the part explicitly to the anti-parallel side and solve again, or \
                         model the intended relation with a parallel mate"
                            .to_string(),
                    ));
                }
            }
            MateConstraint::AngleBetweenPlanes {
                part_a,
                local_normal_a,
                part_b,
                local_normal_b,
                angle_deg,
            } => {
                let normal_a = world_dir(&graph.parts[*part_a], *local_normal_a);
                let normal_b = world_dir(&graph.parts[*part_b], *local_normal_b);
                let target = angle_deg.to_radians().clamp(0.0, std::f64::consts::PI);
                let sine = normal_a.cross(&normal_b).norm();
                if target <= ANGLE_SINGULAR_EPS || target >= std::f64::consts::PI - ANGLE_SINGULAR_EPS {
                    return Some((
                        format!(
                            "mate #{} (angle) target {:.6}° is a singular direction: at 0°/180° \
                             the unsigned angle residual cannot distinguish parallel from \
                             anti-parallel, so the request is ambiguous",
                            index, angle_deg
                        ),
                        "use a parallel or a coincident/offset plane mate for the 0°/180° \
                         relation, or request a target strictly between 0° and 180°"
                            .to_string(),
                    ));
                }
                if sine <= ANGLE_SINGULAR_EPS {
                    return Some((
                        format!(
                            "mate #{} (angle) is at a singular configuration: its normals are \
                             parallel or anti-parallel (|na×nb| = {sine:.3e}), where the scalar \
                             angle residual has a vanishing gradient and the target {:.6}° cannot \
                             be reached from this start",
                            index, angle_deg
                        ),
                        "rotate the part by a non-zero angle about an axis perpendicular to the \
                         normals before solving (use a non-singular initial pose)"
                            .to_string(),
                    ));
                }
            }
            _ => {}
        }
    }
    None
}

/// Solve every mate of `graph` in place.
///
/// On success the part poses hold the converged solution. On failure the poses hold the best
/// iterate found (the solver never moves parts back to a state that hides the residual) and the
/// returned [`SolveFailure`] carries the last residual, per-mate residuals and a suggestion.
///
/// The declared convergence criterion is the relative residual, default `1e-6`
/// ([`SolveOptions::relative_tolerance`]).
pub fn solve_assembly(graph: &mut AssemblyGraph, options: &SolveOptions) -> Result<SolveReport, Box<SolveFailure>> {
    let system = AssemblyMateSystem::new(graph.clone());
    if let Some((reason, suggestion)) = detect_ambiguous_mates(system.graph()) {
        let summary = summarize(&system, &system.residuals());
        return Err(Box::new(SolveFailure {
            iterations: 0,
            residuals: summary,
            kind: SolveFailureKind::AmbiguousDirection,
            reason,
            suggestion,
        }));
    }
    let mut system = system;
    let outcome = solve(&mut system, options);
    let solved = system.into_graph();
    graph.parts = solved.parts;
    outcome
}

/// Options of [`diagnose_dof`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DofOptions {
    /// Relative singular-value threshold used to decide linear dependence (default `1e-9`).
    pub rank_relative_tolerance: f64,
    /// A left-null residual combination above this many millimetres is reported as a conflict
    /// (default `1e-6` mm).
    pub conflict_tolerance_mm: f64,
    /// A mate whose measured residual is above this is reported as unresolved at the current pose
    /// (default `1e-3` mm, the documented mate tolerance).
    pub residual_tolerance_mm: f64,
}

impl Default for DofOptions {
    fn default() -> Self {
        Self {
            rank_relative_tolerance: 1e-9,
            conflict_tolerance_mm: 1e-6,
            residual_tolerance_mm: 1e-3,
        }
    }
}

/// One mate's contribution to the DOF diagnosis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateDofRow {
    pub mate_index: usize,
    pub kind: String,
    pub part_a: String,
    pub part_b: String,
    /// Measured residual at the state the diagnosis was taken on, mm.
    pub residual_mm: f64,
    /// Rank of this mate's own Jacobian block (its independent constraint count).
    pub independent_rank: usize,
    /// Increase of the cumulative Jacobian rank when this mate is added in declaration order.
    pub rank_added: usize,
    /// True when the mate adds no independent constraint (redundant / over-constraining).
    pub redundant: bool,
    /// True when the mate is unresolved at the current pose (residual above tolerance).
    pub unresolved: bool,
}

/// A locally contradictory constraint combination.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateConflict {
    pub mate_index: usize,
    pub kind: String,
    pub part_a: String,
    pub part_b: String,
    /// Magnitude of the residual combination the constraints cannot remove, mm.
    pub inconsistency_mm: f64,
    pub reason: String,
}

/// The degree-of-freedom diagnosis of an assembly at its current poses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DofDiagnosis {
    pub part_count: usize,
    pub grounded_part_count: usize,
    /// `6 × part_count`: the DOF of the unconstrained assembly.
    pub total_dof: usize,
    /// `6 × grounded_part_count`: DOF removed by grounding.
    pub grounded_dof: usize,
    /// DOF that can actually move (`total_dof − grounded_dof`).
    pub movable_dof: usize,
    /// Solver variables (= `movable_dof`).
    pub variable_count: usize,
    /// Scalar residual equations contributed by every mate.
    pub constraint_rows: usize,
    /// Rank of the constraint Jacobian: the independent constraint count (numerical, not Grübler).
    pub independent_constraints: usize,
    /// `Σ block ranks − global rank`: dependent equations that constrain nothing new.
    pub redundancy: usize,
    /// `movable_dof − independent_constraints`: the unconstrained DOF.
    pub remaining_dof: usize,
    /// Dimension of the Jacobian null space (must equal `remaining_dof`; reported to cross-check).
    pub free_motion_dof: usize,
    /// `remaining_dof > 0`.
    pub under_constrained: bool,
    /// `redundancy > 0` (some constraint adds no independent equation).
    pub over_constrained: bool,
    /// `remaining_dof == 0 && redundancy == 0` (a minimal, uniquely determined constraint set).
    pub exactly_constrained: bool,
    /// Residual above which a mate is reported `unresolved`.
    pub residual_tolerance_mm: f64,
    pub per_mate: Vec<MateDofRow>,
    /// Mates that add no independent constraint.
    pub redundant_mates: Vec<usize>,
    /// Mates participating in a locally contradictory constraint combination.
    pub conflicted_mates: Vec<MateConflict>,
    /// Mates whose measured residual is above `residual_tolerance_mm` at this pose.
    pub unresolved_mates: Vec<usize>,
    /// Parts that appear in at least one null-space direction (they can still move).
    pub free_motion_parts: Vec<String>,
    pub notes: Vec<String>,
}

/// Diagnose the DOF, over/under-constraint and conflicts of `graph` at its **current** poses.
///
/// This is a linear-algebra diagnosis of the constraint Jacobian. It does not move anything: call
/// [`solve_assembly`] first if the diagnosis should describe the converged configuration.
pub fn diagnose_dof(graph: &AssemblyGraph, options: &DofOptions) -> DofDiagnosis {
    let system = AssemblyMateSystem::new(graph.clone());
    let per_mate_rows = system.per_mate_rows();
    let variable_count = system.variable_count();
    let mut mate_row_ranges: Vec<(usize, usize)> = Vec::with_capacity(per_mate_rows.len());
    let mut total_rows = 0;
    for rows in &per_mate_rows {
        mate_row_ranges.push((total_rows, rows.len()));
        total_rows += rows.len();
    }

    // One Jacobian row per scalar mate row, using the same analytic gradients as the solver.
    let mut jacobian = DMatrix::zeros(total_rows, variable_count);
    let mut residual_values = Vec::with_capacity(total_rows);
    {
        let mut row_index = 0;
        for rows in &per_mate_rows {
            for row in rows {
                residual_values.push(row.value_mm);
                for (part, gradient) in &row.gradients {
                    if let Some(offset) = system.variable_offset[*part] {
                        for axis in 0..6 {
                            jacobian[(row_index, offset + axis)] += gradient[axis];
                        }
                    }
                }
                row_index += 1;
            }
        }
    }

    let rank_tolerance = options.rank_relative_tolerance.max(1e-15);
    let independent_constraints = matrix_rank(&jacobian, rank_tolerance);

    let total_dof = 6 * graph.parts.len();
    let grounded_part_count = graph.parts.iter().filter(|part| part.is_grounded).count();
    let grounded_dof = 6 * grounded_part_count;
    let movable_dof = total_dof.saturating_sub(grounded_dof);

    let mut per_mate = Vec::with_capacity(per_mate_rows.len());
    let mut redundant_mates = Vec::new();
    let mut sum_of_block_ranks = 0usize;
    let mut rank_before = 0usize;
    for (mate_index, (start, count)) in mate_row_ranges.iter().enumerate() {
        let mate = &graph.mates[mate_index];
        let [part_a, part_b] = mate.part_indices();
        let block = if *count == 0 {
            DMatrix::zeros(0, variable_count)
        } else {
            jacobian.rows(*start, *count).into_owned()
        };
        let block_rank = matrix_rank(&block, rank_tolerance);
        sum_of_block_ranks += block_rank;
        let cumulative = jacobian.rows(0, start + count).into_owned();
        let cumulative_rank = matrix_rank(&cumulative, rank_tolerance);
        let rank_added = cumulative_rank.saturating_sub(rank_before);
        rank_before = cumulative_rank;
        let residual_mm = per_mate_rows[mate_index]
            .iter()
            .map(|row| row.value_mm.abs())
            .fold(0.0_f64, f64::max);
        let redundant = *count > 0 && rank_added == 0;
        if redundant {
            redundant_mates.push(mate_index);
        }
        per_mate.push(MateDofRow {
            mate_index,
            kind: mate.kind_name().to_string(),
            part_a: graph.parts[part_a].name.clone(),
            part_b: graph.parts[part_b].name.clone(),
            residual_mm,
            independent_rank: block_rank,
            rank_added,
            redundant,
            unresolved: residual_mm > options.residual_tolerance_mm,
        });
    }

    let redundancy = sum_of_block_ranks.saturating_sub(independent_constraints);
    let remaining_dof = movable_dof.saturating_sub(independent_constraints);
    let free_motion_dof = null_space_dimension(&jacobian, rank_tolerance);

    // Which parts can still move? Project each part's unit coordinate direction onto the Jacobian
    // null space: a part with any non-vanishing null component is not fully restrained.
    let mut free_motion_parts = BTreeSet::new();
    for (movable_index, part_index) in system.movable.iter().enumerate() {
        for axis in 0..6 {
            let mut unit = vec![0.0_f64; variable_count];
            unit[movable_index * 6 + axis] = 1.0;
            let projected = null_space_component(&jacobian, &unit, rank_tolerance);
            let norm = projected.iter().map(|value| value * value).sum::<f64>().sqrt();
            if norm > 1e-6 {
                free_motion_parts.insert(*part_index);
                break;
            }
        }
    }
    let free_motion_parts: Vec<String> = free_motion_parts
        .into_iter()
        .map(|index| graph.parts[index].name.clone())
        .collect();

    // Conflicts: project the residual vector onto the Jacobian's left null space. That component
    // is the residual no pose increment can remove; a non-zero entry on a row means the constraint
    // behind it is locally contradictory with the rest. A conflict confined to one mate is that
    // mate's own rank-deficient row formulation, not an assembly conflict, so it is not reported.
    let mut row_to_mate = Vec::with_capacity(total_rows);
    for (mate_index, (_, count)) in mate_row_ranges.iter().enumerate() {
        for _ in 0..*count {
            row_to_mate.push(mate_index);
        }
    }
    let unreachable = left_null_residual(&jacobian, &residual_values, rank_tolerance);
    let mut conflicts: BTreeMap<usize, MateConflict> = BTreeMap::new();
    let mut conflicting_rows = BTreeSet::new();
    for (row_index, value) in unreachable.iter().enumerate() {
        if value.abs() <= options.conflict_tolerance_mm {
            continue;
        }
        conflicting_rows.insert(row_to_mate[row_index]);
    }
    if conflicting_rows.len() >= 2 {
        for row_index in 0..unreachable.len() {
            if unreachable[row_index].abs() <= options.conflict_tolerance_mm {
                continue;
            }
            let mate_index = row_to_mate[row_index];
            let mate = &graph.mates[mate_index];
            let [part_a, part_b] = mate.part_indices();
            let inconsistency = unreachable[row_index].abs();
            let entry = conflicts.entry(mate_index).or_insert_with(|| MateConflict {
                mate_index,
                kind: mate.kind_name().to_string(),
                part_a: graph.parts[part_a].name.clone(),
                part_b: graph.parts[part_b].name.clone(),
                inconsistency_mm: inconsistency,
                reason: format!(
                    "mate #{} ({}) is part of a linearly dependent constraint combination whose \
                     residuals cannot be driven to zero together: the combination leaves \
                     {:.6} mm of unavoidable residual",
                    mate_index,
                    mate.kind_name(),
                    inconsistency
                ),
            });
            entry.inconsistency_mm = entry.inconsistency_mm.max(inconsistency);
        }
    }
    let mut conflicted_mates: Vec<MateConflict> = conflicts.into_values().collect();
    conflicted_mates.sort_by_key(|conflict| conflict.mate_index);

    let unresolved_mates: Vec<usize> = per_mate
        .iter()
        .filter(|row| row.unresolved)
        .map(|row| row.mate_index)
        .collect();

    let mut notes = Vec::new();
    for (mate_index, mate) in graph.mates.iter().enumerate() {
        match mate {
            MateConstraint::CoincidentPlanes {
                part_a,
                local_normal_a,
                part_b,
                local_normal_b,
                ..
            }
            | MateConstraint::PlaneMateDistance {
                part_a,
                local_normal_a,
                part_b,
                local_normal_b,
                ..
            } => {
                let normal_a = world_dir(&graph.parts[*part_a], *local_normal_a);
                let normal_b = world_dir(&graph.parts[*part_b], *local_normal_b);
                let dot = normal_a.dot(&normal_b);
                if dot > 1.0 - PARALLEL_DOT_EPS {
                    notes.push(format!(
                        "mate #{mate_index} ({}) is direction-ambiguous: its normals are parallel \
                         (dot = {dot:.6}) but the plane mate requires anti-parallel normals \
                         (legacy semantics, dot = -1); the solver refuses this discrete 180° \
                         choice as AmbiguousDirection — flip the part or use a parallel mate",
                        mate.kind_name()
                    ));
                }
            }
            MateConstraint::AngleBetweenPlanes {
                part_a,
                local_normal_a,
                part_b,
                local_normal_b,
                angle_deg,
            } => {
                let normal_a = world_dir(&graph.parts[*part_a], *local_normal_a);
                let normal_b = world_dir(&graph.parts[*part_b], *local_normal_b);
                let target = angle_deg.to_radians().clamp(0.0, std::f64::consts::PI);
                let sine = normal_a.cross(&normal_b).norm();
                if target <= ANGLE_SINGULAR_EPS || target >= std::f64::consts::PI - ANGLE_SINGULAR_EPS {
                    notes.push(format!(
                        "mate #{mate_index} (angle) target {angle_deg:.6}° is a singular \
                         directional request: at 0°/180° the unsigned angle cannot distinguish \
                         parallel from anti-parallel; the solver refuses it as AmbiguousDirection"
                    ));
                } else if sine <= ANGLE_SINGULAR_EPS {
                    notes.push(format!(
                        "mate #{mate_index} (angle) is at a singular configuration (normals \
                         parallel or anti-parallel, |na×nb| = {sine:.3e}): the scalar angle \
                         residual has a vanishing gradient; the solver refuses this start as \
                         AmbiguousDirection"
                    ));
                }
            }
            _ => {}
        }
    }
    if grounded_dof > 0 {
        notes.push(format!(
            "{} part(s) are grounded: their 6 DOF each are removed by the fixture, not by a mate",
            grounded_part_count
        ));
    }
    if redundancy > 0 {
        notes.push(format!(
            "{redundancy} dependent equation(s) constrain nothing new (sum of per-mate ranks \
             {sum_of_block_ranks} vs global rank {independent_constraints}); the assembly is \
             over-constrained but not necessarily inconsistent"
        ));
    }
    if free_motion_dof != remaining_dof {
        notes.push(format!(
            "null-space dimension {free_motion_dof} differs from movable_dof − rank {remaining_dof}; \
             the constraint Jacobian is numerically rank-deficient"
        ));
    }
    if !conflicted_mates.is_empty() {
        notes.push(
            "conflicting constraints: no pose can satisfy every mate (the solver will report a \
             non-zero residual instead of claiming convergence)"
                .to_string(),
        );
    }

    DofDiagnosis {
        part_count: graph.parts.len(),
        grounded_part_count,
        total_dof,
        grounded_dof,
        movable_dof,
        variable_count,
        constraint_rows: total_rows,
        independent_constraints,
        redundancy,
        remaining_dof,
        free_motion_dof,
        under_constrained: remaining_dof > 0,
        over_constrained: redundancy > 0,
        exactly_constrained: remaining_dof == 0 && redundancy == 0 && conflicted_mates.is_empty(),
        residual_tolerance_mm: options.residual_tolerance_mm,
        per_mate,
        redundant_mates,
        conflicted_mates,
        unresolved_mates,
        free_motion_parts,
        notes,
    }
}

impl AssemblyGraph {
    /// Solve every mate in place (WP-I3 product entry on the assembly graph).
    ///
    /// See [`solve_assembly`] for the convergence and honesty contract.
    pub fn solve_constraints(&mut self, options: &SolveOptions) -> Result<SolveReport, Box<SolveFailure>> {
        solve_assembly(self, options)
    }

    /// Diagnose the DOF / over- and under-constraint / conflicts at the current poses.
    pub fn diagnose_degrees_of_freedom(&self, options: &DofOptions) -> DofDiagnosis {
        diagnose_dof(self, options)
    }
}

/// Residual summary of the current mate state, for callers that want the numbers without solving.
pub fn measure_assembly_residuals(graph: &AssemblyGraph) -> ResidualSummary {
    let system = AssemblyMateSystem::new(graph.clone());
    let rows = system.residuals();
    crate::constraint_solver::summarize(&system, &rows)
}

/// Central-difference Jacobian of any [`ConstraintSystem`], used by the unit tests as an oracle for
/// the analytic Jacobians. It is never used by the production solver path.
#[cfg(test)]
fn numeric_jacobian<S: ConstraintSystem>(system: &S, step: f64) -> DMatrix<f64> {
    let variables = system.variable_count();
    let base_rows = system.residuals();
    let mut jacobian = DMatrix::zeros(base_rows.len(), variables);
    for variable in 0..variables {
        let mut delta = nalgebra::DVector::zeros(variables);
        delta[variable] = step;
        let mut plus = system.clone();
        plus.apply_delta(&delta);
        let mut minus = system.clone();
        minus.apply_delta(&-delta.clone());
        let plus_rows = plus.residuals();
        let minus_rows = minus.residuals();
        for row in 0..base_rows.len() {
            jacobian[(row, variable)] = (plus_rows[row].value_mm - minus_rows[row].value_mm) / (2.0 * step);
        }
    }
    jacobian
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mates::AssemblyPartInstance;

    fn part(name: &str, grounded: bool, translation: [f64; 3], rotation_vector: [f64; 3]) -> AssemblyPartInstance {
        let axis = Vector3::from(rotation_vector);
        let rotation = if axis.norm() > 1e-12 {
            UnitQuaternion::from_axis_angle(&nalgebra::Unit::new_normalize(axis), axis.norm())
        } else {
            UnitQuaternion::identity()
        };
        AssemblyPartInstance {
            id: 0,
            name: name.to_string(),
            part_number: name.to_string(),
            is_grounded: grounded,
            pose: Isometry3::from_parts(Translation3::from(translation), rotation),
            local_bbox_min: [-10.0, -10.0, -10.0],
            local_bbox_max: [10.0, 10.0, 10.0],
            local_triangles: Vec::new(),
        }
    }

    fn all_mate_kinds_graph() -> AssemblyGraph {
        let mut graph = AssemblyGraph::default();
        graph.add_part(part("A", false, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]));
        graph.add_part(part("B", false, [10.0, 20.0, 30.0], [0.4, -0.6, 0.5]));
        graph.add_part(part("C", false, [-15.0, 5.0, 40.0], [0.2, 0.9, -0.3]));
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 0,
            local_pt_a: [3.0, -2.0, 5.0],
            part_b: 1,
            local_pt_b: [-4.0, 1.0, 2.0],
        });
        graph.add_mate(MateConstraint::DistancePoints {
            part_a: 0,
            local_pt_a: [1.0, 0.0, 0.0],
            part_b: 2,
            local_pt_b: [0.0, 2.0, 0.0],
            distance_mm: 37.0,
        });
        graph.add_mate(MateConstraint::ParallelAxes {
            part_a: 0,
            local_axis_a: [0.3, 0.4, 0.5],
            part_b: 1,
            local_axis_b: [0.0, 1.0, 0.2],
        });
        graph.add_mate(MateConstraint::CoincidentPlanes {
            part_a: 0,
            local_origin_a: [1.0, 2.0, 3.0],
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: 2,
            local_origin_b: [-1.0, 4.0, 2.0],
            local_normal_b: [0.2, 0.1, 0.9],
        });
        graph.add_mate(MateConstraint::PlaneMateDistance {
            part_a: 1,
            local_origin_a: [2.0, 0.0, 0.0],
            local_normal_a: [1.0, 0.1, 0.0],
            part_b: 2,
            local_origin_b: [0.0, -2.0, 0.0],
            local_normal_b: [0.9, 0.2, 0.1],
            distance_mm: 12.0,
        });
        graph.add_mate(MateConstraint::ConcentricAxes {
            part_a: 0,
            local_origin_a: [0.0, 0.0, 1.0],
            local_axis_a: [0.1, 0.2, 0.9],
            part_b: 1,
            local_origin_b: [1.0, 2.0, -1.0],
            local_axis_b: [0.3, -0.4, 0.8],
        });
        graph.add_mate(MateConstraint::AngleBetweenPlanes {
            part_a: 1,
            local_normal_a: [1.0, 0.0, 0.0],
            part_b: 2,
            local_normal_b: [0.0, 1.0, 0.0],
            angle_deg: 63.0,
        });
        graph
    }

    #[test]
    fn analytic_jacobian_matches_central_differences_for_every_mate_kind() {
        let graph = all_mate_kinds_graph();
        let system = AssemblyMateSystem::new(graph);
        let analytic = system.jacobian();
        let numeric = numeric_jacobian(&system, 1e-6);
        assert_eq!(analytic.nrows(), numeric.nrows());
        assert_eq!(analytic.ncols(), numeric.ncols());
        let mut max_difference = 0.0_f64;
        let mut max_entry = 0.0_f64;
        let mut worst = (0usize, 0usize, 0.0_f64, 0.0_f64);
        for row in 0..analytic.nrows() {
            for column in 0..analytic.ncols() {
                let expected = analytic[(row, column)];
                let observed = numeric[(row, column)];
                max_entry = max_entry.max(expected.abs());
                let difference = (expected - observed).abs();
                if difference > max_difference {
                    max_difference = difference;
                    worst = (row, column, expected, observed);
                }
            }
        }
        // The oracle itself has O(h²) truncation error, so this is a loose but meaningful bound:
        // a sign error or a missing term is orders of magnitude larger.
        let tolerance = 1e-6 * max_entry.max(1.0);
        assert!(
            max_difference <= tolerance,
            "analytic Jacobian differs from the central-difference oracle by {max_difference:e} \
             at row {} column {} (analytic {:.6}, numeric {:.6}); tolerance {tolerance:e}, \
             largest entry {max_entry:e}",
            worst.0,
            worst.1,
            worst.2,
            worst.3
        );
    }

    #[test]
    fn analytic_jacobian_matches_oracle_near_the_converged_configuration() {
        // The solve exercises the Jacobian where the residual is tiny; differentiating there is the
        // numerically hardest case, so check it explicitly on a solvable subset.
        let mut graph = AssemblyGraph::default();
        graph.add_part(part("GROUND", true, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]));
        graph.add_part(part("MOVING", false, [7.0, -3.0, 2.0], [0.1, 0.2, -0.1]));
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 0,
            local_pt_a: [10.0, 0.0, 0.0],
            part_b: 1,
            local_pt_b: [0.0, 0.0, 0.0],
        });
        graph.add_mate(MateConstraint::ParallelAxes {
            part_a: 0,
            local_axis_a: [0.0, 1.0, 0.0],
            part_b: 1,
            local_axis_b: [0.0, 1.0, 0.0],
        });
        graph.add_mate(MateConstraint::DistancePoints {
            part_a: 0,
            local_pt_a: [0.0, 0.0, 5.0],
            part_b: 1,
            local_pt_b: [0.0, 0.0, 5.0],
            distance_mm: 12.0,
        });
        let mut system = AssemblyMateSystem::new(graph);
        let report = crate::constraint_solver::solve(&mut system, &SolveOptions::default())
            .expect("the test fixture must be solvable");
        assert!(report.residuals.relative_residual <= 1e-6);
        let analytic = system.jacobian();
        let numeric = numeric_jacobian(&system, 1e-6);
        let mut max_difference = 0.0_f64;
        let mut max_entry = 0.0_f64;
        for row in 0..analytic.nrows() {
            for column in 0..analytic.ncols() {
                max_entry = max_entry.max(analytic[(row, column)].abs());
                max_difference = max_difference.max((analytic[(row, column)] - numeric[(row, column)]).abs());
            }
        }
        assert!(max_difference <= 1e-6 * max_entry.max(1.0));
    }

    #[test]
    fn grounded_parts_have_no_variables_and_are_not_moved() {
        let mut graph = AssemblyGraph::default();
        graph.add_part(part("GROUND", true, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]));
        graph.add_part(part("MOVING", false, [30.0, 0.0, 0.0], [0.0, 0.0, 0.0]));
        graph.add_mate(MateConstraint::CoincidentPoints {
            part_a: 0,
            local_pt_a: [0.0, 0.0, 0.0],
            part_b: 1,
            local_pt_b: [0.0, 0.0, 0.0],
        });
        let system = AssemblyMateSystem::new(graph.clone());
        assert_eq!(system.variable_count(), 6);
        let report = solve_assembly(&mut graph, &SolveOptions::default()).expect("solvable");
        assert!(report.residuals.relative_residual <= 1e-6);
        assert_eq!(graph.parts[0].pose.translation.vector, Vector3::zeros());
        assert!(graph.parts[1].pose.translation.vector.norm() < 1e-6);
    }
}
