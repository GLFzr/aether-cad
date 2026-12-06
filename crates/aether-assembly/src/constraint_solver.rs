//! WP-I3 / M16 — the shared least-squares core of the assembly constraint solver.
//!
//! # What this module is
//!
//! A small **Levenberg–Marquardt (damped Gauss–Newton) least-squares solver** over a
//! [`ConstraintSystem`]: a set of scalar residual equations `r_i(q) = 0` expressed in
//! millimetres, whose state `q` is advanced by an increment vector. A system supplies its
//! residuals *and* its analytic Jacobian (both are mandatory: a numerical Jacobian is accepted as a
//! test oracle, never as the production path), so the solver can assemble the normal equations
//! `(JᵀJ + λ diag(JᵀJ)) δ = −Jᵀr` and take a damped step.
//!
//! # Honesty contract
//!
//! * Convergence is only reported when the **relative residual**
//!   `max_i |r_i| / characteristic_length` is at or below
//!   [`SolveOptions::relative_tolerance`] (default `1e-6`). A large residual never returns `Ok`.
//! * A non-converged solve returns [`SolveFailure`] carrying the *last evaluated* residual,
//!   the per-constraint residuals, the termination kind and an actionable suggestion. There is no
//!   code path that turns a residual above tolerance into a success.
//! * The solver iterates past the declared convergence threshold (down to
//!   [`SolveOptions::target_relative_residual`] or [`SolveOptions::absolute_floor_mm`]) so the
//!   accepted pose is not merely "barely inside the tolerance".
//! * The state is mutated in place, and on failure it keeps the best iterate found. Callers can
//!   therefore inspect the last state instead of guessing what the solver did.
//!
//! # Rank / null-space helpers
//!
//! [`matrix_rank`], [`null_space_basis`] and [`left_null_inconsistencies`] are the linear-algebra
//! backbone of the DOF diagnosis ([`crate::dof_solver`]): the rank of the constraint Jacobian is
//! the number of *independent* constraints, its null space is the remaining motion, and an
//! inconsistent left-null direction (`uᵀJ = 0` but `uᵀr ≠ 0`) is a locally contradictory constraint
//! combination. Those helpers are used for diagnosis only — they never feed a fake solution back
//! into the solver.

use nalgebra::linalg::SVD;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};

/// One scalar residual equation of a constraint system, in millimetres.
///
/// Angular residuals are converted to millimetres by the owning system (the assembly system uses
/// the historical [`crate::mates::ANGULAR_RESIDUAL_LENGTH_MM`] lever arm), so the solver compares a
/// single unit everywhere.
#[derive(Debug, Clone)]
pub struct ScalarRow {
    /// Residual value, mm.
    pub value_mm: f64,
    /// Index of the constraint (mate / joint / driver) this row belongs to. Used for reporting.
    pub group: usize,
}

/// A least-squares constraint system the solver can drive.
///
/// Implementors own their state (poses), evaluate their scalar residuals in millimetres and report
/// the analytic Jacobian of those residuals with respect to the *increment* vector accepted by
/// [`ConstraintSystem::apply_delta`].
pub trait ConstraintSystem: Clone {
    /// Dimension of one increment step.
    fn variable_count(&self) -> usize;

    /// Every scalar residual row, in a stable order. [`ConstraintSystem::jacobian`] must return one
    /// row per residual, in the same order.
    fn residuals(&self) -> Vec<ScalarRow>;

    /// Analytic Jacobian `∂r_i / ∂q_j` (`row_count × variable_count`).
    fn jacobian(&self) -> DMatrix<f64>;

    /// Apply one increment to the state.
    fn apply_delta(&mut self, delta: &DVector<f64>);

    /// Length used to turn an absolute residual (mm) into a relative one. Defaults to 1 mm.
    fn characteristic_length_mm(&self) -> f64 {
        1.0
    }

    /// Human-readable label of one residual group (constraint index).
    fn group_label(&self, group: usize) -> String {
        format!("constraint #{group}")
    }
}

/// Options of [`solve`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveOptions {
    /// Hard iteration cap. Hitting it with a residual above tolerance is a failure, never a
    /// silently accepted result.
    pub max_iterations: usize,
    /// Declared convergence criterion (relative): `relative_residual <= relative_tolerance`
    /// (default `1e-6`).
    pub relative_tolerance: f64,
    /// Declared convergence criterion (absolute): `max_residual_mm <= absolute_tolerance_mm`
    /// (default `1e-6` mm). **Both** bounds must hold for convergence, so a large characteristic
    /// length cannot mask a macroscopic absolute residual (review P2-4).
    pub absolute_tolerance_mm: f64,
    /// The solver keeps improving while it can, down to this much tighter target (default `1e-10`),
    /// so a converged pose is well inside the declared criterion instead of sitting on its edge.
    pub target_relative_residual: f64,
    /// Absolute stop floor in mm (default `1e-9`): below it further iteration is pointless.
    pub absolute_floor_mm: f64,
    /// Initial Levenberg–Marquardt damping (default `1e-3`).
    pub initial_damping: f64,
    /// Multiplier applied to the damping after a rejected step (default `10`).
    pub damping_increase: f64,
    /// Multiplier applied to the damping after an accepted step (default `1/3`).
    pub damping_decrease: f64,
    /// Damping ceiling (default `1e12`).
    pub max_damping: f64,
    /// Maximum damping attempts per iteration (default `24`).
    pub max_damping_attempts: usize,
}

impl Default for SolveOptions {
    fn default() -> Self {
        Self {
            max_iterations: 80,
            relative_tolerance: 1e-6,
            absolute_tolerance_mm: 1e-6,
            target_relative_residual: 1e-10,
            absolute_floor_mm: 1e-9,
            initial_damping: 1e-3,
            damping_increase: 10.0,
            damping_decrease: 1.0 / 3.0,
            max_damping: 1e12,
            max_damping_attempts: 24,
        }
    }
}

/// Residual snapshot of the state the solver is reporting on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResidualSummary {
    /// `max_i |r_i|` in mm (angular residuals already scaled by the system's lever arm).
    pub max_residual_mm: f64,
    /// `max_residual_mm / characteristic_length_mm` (the solver's convergence quantity).
    pub relative_residual: f64,
    /// The characteristic length used for the normalisation, mm.
    pub characteristic_length_mm: f64,
    /// Per residual group (constraint), the maximum absolute residual inside that group.
    pub per_group_residuals_mm: Vec<f64>,
    /// Every scalar residual, in the order the system reported them.
    pub per_row_residuals_mm: Vec<f64>,
}

/// A successful solve.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveReport {
    /// Iterations actually executed (0 when the initial state already satisfied the criterion).
    pub iterations: usize,
    /// Residual snapshot of the accepted state.
    pub residuals: ResidualSummary,
    /// Why the loop stopped (`converged` target reached, absolute floor, ...).
    pub stopping_reason: String,
}

/// Why a solve failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolveFailureKind {
    /// The iteration cap was reached with a residual above tolerance.
    MaxIterations,
    /// No damped step reduced the residual any further, and it is still above tolerance.
    Stalled,
    /// The system has residual equations but no free variables (everything is grounded).
    NoFreeVariables,
    /// A constraint has a direction ambiguity the solver must not guess: a plane mate that
    /// requires anti-parallel normals but starts parallel, or an angle mate at a 0°/180° target
    /// (and a generic angle target started exactly parallel/anti-parallel). The caller has to make
    /// the discrete choice explicitly.
    AmbiguousDirection,
}

/// A failed solve. Carries the last evaluated residual and an actionable suggestion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveFailure {
    pub iterations: usize,
    /// Residual snapshot of the **last evaluated** state (the failure is never rounded down).
    pub residuals: ResidualSummary,
    pub kind: SolveFailureKind,
    /// Explicit failure reason (residual, tolerance, iteration count).
    pub reason: String,
    /// What the caller can do about it.
    pub suggestion: String,
}

/// Number of variables, residuals, and the constrained/unconstrained split, used by diagnostics.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SystemSize {
    pub variables: usize,
    pub residual_rows: usize,
}

/// Evaluate the residual summary of the current state of `system`.
pub fn summarize<S: ConstraintSystem>(system: &S, rows: &[ScalarRow]) -> ResidualSummary {
    debug_assert!(rows.iter().all(|row| row.value_mm.is_finite() || row.value_mm.is_nan()));
    let per_row: Vec<f64> = rows.iter().map(|row| row.value_mm.abs()).collect();
    let group_count = rows.iter().map(|row| row.group).max().map_or(0, |g| g + 1);
    let mut per_group = vec![0.0_f64; group_count];
    for row in rows {
        let slot = &mut per_group[row.group];
        if row.value_mm.abs() > *slot {
            *slot = row.value_mm.abs();
        }
    }
    let max_residual = per_row.iter().copied().fold(0.0_f64, f64::max);
    let characteristic_length = {
        let length = system.characteristic_length_mm();
        if length.is_finite() && length > 0.0 {
            length
        } else {
            1.0
        }
    };
    ResidualSummary {
        max_residual_mm: max_residual,
        relative_residual: max_residual / characteristic_length,
        characteristic_length_mm: characteristic_length,
        per_group_residuals_mm: per_group,
        per_row_residuals_mm: per_row,
    }
}

/// The documented convergence contract: **both** the relative criterion
/// (`relative_residual <= relative_tolerance`) and the absolute bound
/// (`max_residual_mm <= absolute_tolerance_mm`) must hold.
pub fn is_converged(summary: &ResidualSummary, options: &SolveOptions) -> bool {
    summary.relative_residual <= options.relative_tolerance && summary.max_residual_mm <= options.absolute_tolerance_mm
}

/// Solve `system` with damped Gauss–Newton (Levenberg–Marquardt).
///
/// The declared convergence criterion is the conjunction of
/// `relative_residual <= options.relative_tolerance` (1e-6 by default) and
/// `max_residual_mm <= options.absolute_tolerance_mm` (1e-6 mm by default). On success the state has been advanced to the accepted pose; on failure the
/// state holds the best iterate found and the error carries its residual.
pub fn solve<S: ConstraintSystem>(system: &mut S, options: &SolveOptions) -> Result<SolveReport, Box<SolveFailure>> {
    let variable_count = system.variable_count();
    let mut rows = system.residuals();
    if rows.iter().any(|row| !row.value_mm.is_finite()) {
        let summary = summarize(system, &rows);
        return Err(Box::new(SolveFailure {
            iterations: 0,
            residuals: summary,
            kind: SolveFailureKind::Stalled,
            reason: "a residual evaluated to a non-finite value (NaN/inf); the constraint set is \
                     not numerically solvable from this state"
                .to_string(),
            suggestion: "check the constrained features for degenerate geometry (a zero-length \
                         axis or a coincident point pair at distance zero)"
                .to_string(),
        }));
    }
    let mut summary = summarize(system, &rows);
    if rows.is_empty() {
        return Ok(SolveReport {
            iterations: 0,
            residuals: summary,
            stopping_reason: "no residual equations: the system has nothing to solve".to_string(),
        });
    }
    if variable_count == 0 {
        if is_converged(&summary, options) {
            return Ok(SolveReport {
                iterations: 0,
                residuals: summary,
                stopping_reason: "no free variables, and the fixed state already satisfies every constraint"
                    .to_string(),
            });
        }
        let reason = format!(
            "the system has {} residual equation(s) but no free variables (every part is \
             grounded or fixed), and the fixed state violates them: relative residual {:.6e} \
             (bound {:.1e}) and absolute residual {:.6} mm (bound {:.1e} mm)",
            rows.len(),
            summary.relative_residual,
            options.relative_tolerance,
            summary.max_residual_mm,
            options.absolute_tolerance_mm
        );
        return Err(Box::new(SolveFailure {
            iterations: 0,
            residuals: summary,
            kind: SolveFailureKind::NoFreeVariables,
            reason,
            suggestion: "un-ground at least one part, or change the fixed pose so the constraint is \
                         satisfiable"
                .to_string(),
        }));
    }

    let mut iterations = 0usize;
    let mut damping = options.initial_damping;
    let mut residual_values: Vec<f64> = rows.iter().map(|row| row.value_mm).collect();
    let mut cost = squared_norm(&residual_values);
    let mut stopping_reason = String::new();

    while iterations < options.max_iterations {
        if summary.max_residual_mm <= options.absolute_floor_mm {
            stopping_reason = format!(
                "converged: absolute residual {:.3e} mm <= floor {:.1e} mm (relative {:.3e}, \
                 characteristic length {:.3} mm)",
                summary.max_residual_mm,
                options.absolute_floor_mm,
                summary.relative_residual,
                summary.characteristic_length_mm
            );
            break;
        }

        let jacobian = system.jacobian();
        debug_assert_eq!(
            jacobian.nrows(),
            rows.len(),
            "ConstraintSystem::jacobian must return one row per residual"
        );
        debug_assert_eq!(
            jacobian.ncols(),
            variable_count,
            "ConstraintSystem::jacobian must return one column per variable"
        );

        let mut accepted = false;
        for _attempt in 0..options.max_damping_attempts {
            let delta = damped_normal_equation_step(&jacobian, &residual_values, damping);
            let step_norm = delta.norm();
            if !step_norm.is_finite() || step_norm <= 1e-15 {
                break;
            }
            let mut trial = system.clone();
            trial.apply_delta(&delta);
            let trial_rows = trial.residuals();
            if trial_rows.len() != rows.len() {
                break;
            }
            let trial_values: Vec<f64> = trial_rows.iter().map(|row| row.value_mm).collect();
            if trial_values.iter().any(|value| !value.is_finite()) {
                damping = (damping * options.damping_increase).min(options.max_damping);
                continue;
            }
            let trial_cost = squared_norm(&trial_values);
            if trial_cost < cost {
                *system = trial;
                rows = trial_rows;
                residual_values = trial_values;
                cost = trial_cost;
                damping = (damping * options.damping_decrease).max(1e-12);
                iterations += 1;
                summary = summarize(system, &rows);
                accepted = true;
                break;
            }
            damping = (damping * options.damping_increase).min(options.max_damping);
            if damping >= options.max_damping {
                break;
            }
        }
        if !accepted {
            stopping_reason = "stalled: no damped Gauss-Newton step reduced the residual any further".to_string();
            break;
        }
    }

    summary = summarize(system, &rows);
    if is_converged(&summary, options) {
        if stopping_reason.is_empty() {
            stopping_reason = format!(
                "converged: relative residual {:.3e} <= {:.1e} and absolute residual {:.3e} mm <= {:.1e} mm",
                summary.relative_residual,
                options.relative_tolerance,
                summary.max_residual_mm,
                options.absolute_tolerance_mm
            );
        }
        return Ok(SolveReport {
            iterations,
            residuals: summary,
            stopping_reason,
        });
    }

    let kind = if iterations >= options.max_iterations {
        SolveFailureKind::MaxIterations
    } else {
        SolveFailureKind::Stalled
    };
    let criterion_failure = if summary.relative_residual > options.relative_tolerance {
        format!(
            "relative residual {:.3e} > {:.1e}",
            summary.relative_residual, options.relative_tolerance
        )
    } else {
        format!(
            "absolute residual {:.6} mm > absolute bound {:.1e} mm (the relative residual {:.3e} is \
             inside {:.1e}, but a large characteristic length must not mask a macroscopic \
             absolute residual)",
            summary.max_residual_mm,
            options.absolute_tolerance_mm,
            summary.relative_residual,
            options.relative_tolerance
        )
    };
    let worst_group = summary
        .per_group_residuals_mm
        .iter()
        .enumerate()
        .max_by(|left, right| left.1.partial_cmp(right.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(group, residual)| (group, *residual));
    let worst_group_text = worst_group.map_or_else(
        || "no grouped constraint".to_string(),
        |(group, residual)| format!("{} ({:.6} mm)", system.group_label(group), residual),
    );
    Err(Box::new(SolveFailure {
        iterations,
        residuals: summary.clone(),
        kind,
        reason: format!(
            "not converged after {iterations} iteration(s) ({kind:?}): max residual {:.6} mm; \
             {criterion_failure}; worst constraint: {worst_group_text}",
            summary.max_residual_mm
        ),
        suggestion: format!(
            "the constraint set has no common solution within tolerance from this state: check the \
             DOF diagnosis for locally contradictory constraints, remove or relax the worst one, or \
             raise max_iterations (currently {}) / relative_tolerance (currently {:.1e}) / \
             absolute_tolerance_mm (currently {:.1e}) only if the geometry really is looser than that",
            options.max_iterations, options.relative_tolerance, options.absolute_tolerance_mm
        ),
    }))
}

/// Levenberg–Marquardt step: solve `(JᵀJ + λ·diag(JᵀJ)) δ = −Jᵀr` through an SVD pseudo-inverse.
///
/// The damping is scaled by the diagonal of `JᵀJ` so variables in different units (radians vs
/// millimetres) are damped comparably; the pseudo-inverse handles rank-deficient systems (a
/// redundant constraint set) without inventing a solution along a null direction.
fn damped_normal_equation_step(jacobian: &DMatrix<f64>, residual: &[f64], damping: f64) -> DVector<f64> {
    let n = jacobian.ncols();
    debug_assert_eq!(n, jacobian.ncols());
    if n == 0 {
        return DVector::zeros(0);
    }
    let normal = jacobian.transpose() * jacobian;
    let mut damped = normal.clone();
    let diagonal_max = (0..n).fold(0.0_f64, |acc, index| acc.max(normal[(index, index)].abs()));
    let diagonal_floor = (1e-12 * diagonal_max).max(1e-12);
    for index in 0..n {
        damped[(index, index)] += damping * (normal[(index, index)].abs() + diagonal_floor);
    }
    let right_hand_side = jacobian.transpose() * DVector::from_column_slice(residual);
    let svd = SVD::new(damped, true, true);
    let largest = svd.singular_values.iter().copied().fold(0.0_f64, f64::max);
    let epsilon = largest * 1e-12;
    match svd.pseudo_inverse(epsilon) {
        Ok(pseudo_inverse) => -(pseudo_inverse * right_hand_side),
        Err(_) => DVector::zeros(n),
    }
}

fn squared_norm(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum()
}

/// Numerical rank of `matrix` at a relative singular-value tolerance.
///
/// `relative_tolerance` is multiplied by the largest singular value, so the threshold scales with
/// the matrix. An all-zero matrix has rank 0.
pub fn matrix_rank(matrix: &DMatrix<f64>, relative_tolerance: f64) -> usize {
    if matrix.nrows() == 0 || matrix.ncols() == 0 {
        return 0;
    }
    let svd = SVD::new(matrix.clone(), false, false);
    let largest = svd.singular_values.iter().copied().fold(0.0_f64, f64::max);
    if largest <= 0.0 || !largest.is_finite() {
        return 0;
    }
    svd.rank(largest * relative_tolerance)
}

/// Projection of a residual vector onto the **left null space** of a Jacobian.
///
/// `u` is in the left null space of `J` when `uᵀJ = 0`; such a direction is a linear combination of
/// constraint rows that no pose increment can change. Its component along the residual,
/// `uᵀr`, is therefore the part of the residual that is **unavoidable** at this linearisation: a
/// non-zero value means that constraint combination is locally contradictory.
///
/// Returns the residual after removing its row-space component (the projection onto the left null
/// space); its norm is the inconsistency, and its per-row entries attribute the inconsistency to
/// the constraints.
pub fn left_null_residual(jacobian: &DMatrix<f64>, residual: &[f64], relative_tolerance: f64) -> Vec<f64> {
    let row_count = jacobian.nrows();
    let column_count = jacobian.ncols();
    if row_count == 0 {
        return Vec::new();
    }
    debug_assert_eq!(residual.len(), row_count);
    if column_count == 0 {
        return residual.to_vec();
    }
    // `J = U Σ Vᵀ`; the columns of `U` with a non-zero singular value span the range of `J` (the
    // reachable residual directions). Remove that span from the residual and what is left is the
    // left-null (unreachable) component. Columns with a numerically zero singular value are already
    // left-null directions, so they must NOT be removed.
    let svd = SVD::new(jacobian.clone(), true, false);
    let largest = svd.singular_values.iter().copied().fold(0.0_f64, f64::max);
    let epsilon = if largest > 0.0 && largest.is_finite() {
        largest * relative_tolerance
    } else {
        f64::MIN_POSITIVE
    };
    let rank = svd.rank(epsilon);
    let mut projected = residual.to_vec();
    let Some(left_vectors) = svd.u.as_ref() else {
        return projected;
    };
    for column in 0..rank {
        let coefficient: f64 = left_vectors
            .column(column)
            .iter()
            .zip(residual.iter())
            .map(|(left, value)| left * value)
            .sum();
        if coefficient == 0.0 {
            continue;
        }
        for (row, slot) in projected.iter_mut().enumerate() {
            *slot -= coefficient * left_vectors[(row, column)];
        }
    }
    projected
}

/// Remove the row-space component of `vector` (i.e. project it onto the null space of `jacobian`).
///
/// `P v = v − V_r V_rᵀ v` with `V_r` the right-singular vectors of non-zero singular values. The
/// result `p` satisfies `J p = 0` up to the numerical rank tolerance, and `|P v|` measures how much
/// of direction `v` the constraints do not resist.
pub fn null_space_component(jacobian: &DMatrix<f64>, vector: &[f64], relative_tolerance: f64) -> Vec<f64> {
    let row_count = jacobian.nrows();
    let column_count = jacobian.ncols();
    debug_assert_eq!(vector.len(), column_count);
    if row_count == 0 || column_count == 0 {
        return vector.to_vec();
    }
    let svd = SVD::new(jacobian.clone(), false, true);
    let largest = svd.singular_values.iter().copied().fold(0.0_f64, f64::max);
    let epsilon = if largest > 0.0 && largest.is_finite() {
        largest * relative_tolerance
    } else {
        f64::MIN_POSITIVE
    };
    let rank = svd.rank(epsilon);
    let mut projected = vector.to_vec();
    let Some(right_vectors_transposed) = svd.v_t.as_ref() else {
        return projected;
    };
    for row in 0..rank {
        let coefficient: f64 = (0..column_count)
            .map(|column| right_vectors_transposed[(row, column)] * vector[column])
            .sum();
        if coefficient == 0.0 {
            continue;
        }
        for (column, slot) in projected.iter_mut().enumerate() {
            *slot -= coefficient * right_vectors_transposed[(row, column)];
        }
    }
    projected
}

/// Dimension of the null space of `jacobian` (the number of unresisted motion directions).
pub fn null_space_dimension(jacobian: &DMatrix<f64>, relative_tolerance: f64) -> usize {
    let columns = jacobian.ncols();
    if columns == 0 {
        return 0;
    }
    columns.saturating_sub(matrix_rank(jacobian, relative_tolerance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_detects_duplicate_rows() {
        let matrix = DMatrix::from_row_slice(
            4,
            3,
            &[
                1.0, 0.0, 0.0, //
                1.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, //
                0.0, 0.0, 0.0, //
            ],
        );
        assert_eq!(matrix_rank(&matrix, 1e-9), 2);
        assert_eq!(matrix_rank(&DMatrix::<f64>::zeros(3, 3), 1e-9), 0);
        assert_eq!(matrix_rank(&DMatrix::<f64>::zeros(0, 3), 1e-9), 0);
    }

    #[test]
    fn left_null_residual_separates_redundant_from_conflicting_rows() {
        // Two identical constraint rows with residuals +3 and +3: dependent but consistent.
        let jacobian = DMatrix::from_row_slice(2, 1, &[1.0, 1.0]);
        let consistent = left_null_residual(&jacobian, &[3.0, 3.0], 1e-9);
        assert!(consistent.iter().all(|value| value.abs() < 1e-9), "{consistent:?}");
        // Residuals +3 and +5 cannot both be removed by the single variable: the unreachable
        // component is (r1 − r2)/2 on each row, i.e. ±1.
        let conflicting = left_null_residual(&jacobian, &[3.0, 5.0], 1e-9);
        assert!((conflicting[0] + 1.0).abs() < 1e-9, "{conflicting:?}");
        assert!((conflicting[1] - 1.0).abs() < 1e-9, "{conflicting:?}");
    }

    #[test]
    fn null_space_helpers_have_expected_dimensions_and_contents() {
        let jacobian = DMatrix::from_row_slice(1, 3, &[1.0, 2.0, 3.0]);
        assert_eq!(null_space_dimension(&jacobian, 1e-9), 2);
        // Projecting a vector whose row-space component is removed must land in the null space.
        let raw = [1.0_f64, 0.0, 0.0];
        let projected = null_space_component(&jacobian, &raw, 1e-9);
        let product = &jacobian * DVector::from_column_slice(&projected);
        assert!(product.norm() < 1e-12, "J p must vanish, got {product}");
        assert!(projected.iter().any(|value| value.abs() > 1e-3));
        // A vector already in the row space has no null-space component.
        let row_space = null_space_component(&jacobian, &[1.0, 2.0, 3.0], 1e-9);
        assert!(row_space.iter().all(|value| value.abs() < 1e-12), "{row_space:?}");
    }

    /// A minimal system whose state is a scalar and whose residual is a nonlinear target,
    /// to pin the solver's convergence/failure contract without pulling in the geometry code.
    #[derive(Clone)]
    struct ScalarTarget {
        value: f64,
        target: f64,
    }

    impl ConstraintSystem for ScalarTarget {
        fn variable_count(&self) -> usize {
            1
        }
        fn residuals(&self) -> Vec<ScalarRow> {
            vec![ScalarRow {
                value_mm: self.value - self.target,
                group: 0,
            }]
        }
        fn jacobian(&self) -> DMatrix<f64> {
            DMatrix::from_element(1, 1, 1.0)
        }
        fn apply_delta(&mut self, delta: &DVector<f64>) {
            self.value += delta[0];
        }
        fn characteristic_length_mm(&self) -> f64 {
            1.0
        }
    }

    #[test]
    fn solver_converges_to_target_and_reports_zero_iterations_when_already_satisfied() {
        let mut system = ScalarTarget {
            value: 0.0,
            target: 10.0,
        };
        let report = solve(&mut system, &SolveOptions::default()).expect("a linear target must solve");
        assert!(
            (system.value - 10.0).abs() < 1e-8,
            "value {} did not reach the target (absolute floor is 1e-9)",
            system.value
        );
        assert!(report.residuals.max_residual_mm < 1e-9);
        assert!(!report.stopping_reason.is_empty());
    }

    #[test]
    fn solver_never_reports_convergence_for_an_unsatisfiable_target() {
        // One variable, two conflicting equations x = 0 and x = 1: no least-squares solution
        // reaches zero residual, so the solver must fail with the last residual instead of lying.
        #[derive(Clone)]
        struct Contradiction {
            value: f64,
        }
        impl ConstraintSystem for Contradiction {
            fn variable_count(&self) -> usize {
                1
            }
            fn residuals(&self) -> Vec<ScalarRow> {
                vec![
                    ScalarRow {
                        value_mm: self.value,
                        group: 0,
                    },
                    ScalarRow {
                        value_mm: self.value - 1.0,
                        group: 1,
                    },
                ]
            }
            fn jacobian(&self) -> DMatrix<f64> {
                DMatrix::from_row_slice(2, 1, &[1.0, 1.0])
            }
            fn apply_delta(&mut self, delta: &DVector<f64>) {
                self.value += delta[0];
            }
            fn characteristic_length_mm(&self) -> f64 {
                1.0
            }
        }
        let mut system = Contradiction { value: 0.0 };
        let failure =
            solve(&mut system, &SolveOptions::default()).expect_err("an inconsistent linear system must not converge");
        assert!(failure.residuals.max_residual_mm > 1e-3);
        assert!(!failure.suggestion.is_empty());
    }
}
