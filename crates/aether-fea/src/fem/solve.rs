//! Jacobi-preconditioned conjugate gradients for the constrained linear-static system.
//!
//! The Dirichlet constraints are eliminated by *projection*: the search happens on the free
//! displacement subspace, and the operator applied to a free vector is the full stiffness matrix
//! times the vector with zeros in the constrained rows (the constrained columns are multiplied by
//! zero). This is algebraically identical to row/column elimination, keeps the operator symmetric
//! positive definite, and never mutates the assembled matrix.
//!
//! Failure is explicit: a non-positive diagonal, a non-positive `pᵀAp`, or a residual that does not
//! reach its tolerance is an [`FeaError`] — an unconverged displacement field is never returned.

use crate::error::{FeaError, FeaResult};
use crate::fem::assembly::BlockSparseMatrix;

/// Iterative-solver controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PcgSettings {
    /// Relative residual `||r|| / ||f||` at which the solve is accepted.
    pub tolerance: f64,
    /// Maximum number of iterations; hitting it is a [`FeaError::SolverNotConverged`].
    pub max_iterations: usize,
}

impl Default for PcgSettings {
    fn default() -> Self {
        Self {
            tolerance: 1.0e-11,
            max_iterations: 20_000,
        }
    }
}

/// Result of one PCG solve.
pub(crate) struct PcgOutcome {
    /// Displacement vector on **all** degrees of freedom (constrained entries are exactly 0).
    pub displacement: Vec<f64>,
    /// Iterations performed.
    pub iterations: usize,
    /// Final relative residual.
    pub relative_residual: f64,
}

/// Solves `A x = b` on the free degrees of freedom with the Jacobi-preconditioned conjugate-gradient
/// method.
pub(crate) fn pcg(
    a: &BlockSparseMatrix,
    rhs: &[f64],
    fixed: &[bool],
    settings: &PcgSettings,
) -> FeaResult<PcgOutcome> {
    let ndof = rhs.len();
    if fixed.len() != ndof {
        return Err(FeaError::InvalidInput(format!(
            "fixed-dof mask has {} entries but the system has {ndof} degrees of freedom",
            fixed.len()
        )));
    }
    let free: Vec<u32> = (0..ndof).filter(|dof| !fixed[*dof]).map(|dof| dof as u32).collect();
    let n_free = free.len();
    let mut displacement = vec![0.0f64; ndof];
    if n_free == 0 {
        return Ok(PcgOutcome {
            displacement,
            iterations: 0,
            relative_residual: 0.0,
        });
    }
    let diagonal = a.diagonal();
    let mut inverse_diagonal = Vec::with_capacity(n_free);
    for &dof in &free {
        let d = diagonal[dof as usize];
        if !d.is_finite() || !(d > 0.0) {
            return Err(FeaError::SingularSystem(format!(
                "the assembled stiffness diagonal at degree of freedom {dof} is {d} (not finite and \
                 positive); the constrained system is not positive definite"
            )));
        }
        inverse_diagonal.push(1.0 / d);
    }
    let mut residual: Vec<f64> = free.iter().map(|&dof| rhs[dof as usize]).collect();
    let rhs_norm = norm(&residual);
    if rhs_norm == 0.0 {
        return Ok(PcgOutcome {
            displacement,
            iterations: 0,
            relative_residual: 0.0,
        });
    }
    let mut z: Vec<f64> = residual
        .iter()
        .zip(&inverse_diagonal)
        .map(|(r, inv)| r * inv)
        .collect();
    let mut direction = z.clone();
    let mut rz = dot(&residual, &z);
    if !(rz > 0.0) {
        return Err(FeaError::SingularSystem(
            "the preconditioned residual of the constrained system is not positive; the Dirichlet \
             constraints do not remove all rigid-body modes"
                .into(),
        ));
    }
    let mut solution = vec![0.0f64; n_free];
    let mut full_direction = vec![0.0f64; ndof];
    let mut applied = vec![0.0f64; ndof];
    let mut iterations = 0usize;
    let mut relative_residual = 1.0f64;
    for iteration in 1..=settings.max_iterations {
        full_direction.fill(0.0);
        for (k, &dof) in free.iter().enumerate() {
            full_direction[dof as usize] = direction[k];
        }
        a.matvec(&full_direction, &mut applied);
        let mut pap = 0.0f64;
        for k in 0..n_free {
            pap += direction[k] * applied[free[k] as usize];
        }
        if !pap.is_finite() || !(pap > 0.0) {
            return Err(FeaError::SingularSystem(format!(
                "the search direction is not a descent direction ({pap:.6e}); the constrained system \
                 is not positive definite (the Dirichlet constraints are insufficient)"
            )));
        }
        let alpha = rz / pap;
        let mut residual_norm_sq = 0.0f64;
        for k in 0..n_free {
            solution[k] += alpha * direction[k];
            let updated = residual[k] - alpha * applied[free[k] as usize];
            residual[k] = updated;
            residual_norm_sq += updated * updated;
        }
        relative_residual = residual_norm_sq.sqrt() / rhs_norm;
        iterations = iteration;
        if relative_residual <= settings.tolerance {
            for (k, &dof) in free.iter().enumerate() {
                displacement[dof as usize] = solution[k];
            }
            return Ok(PcgOutcome {
                displacement,
                iterations,
                relative_residual,
            });
        }
        for k in 0..n_free {
            z[k] = residual[k] * inverse_diagonal[k];
        }
        let rz_new = dot(&residual, &z);
        if !(rz_new > 0.0) {
            return Err(FeaError::SingularSystem(
                "the preconditioned residual lost positivity during the solve; the constrained system \
                 is not positive definite"
                    .into(),
            ));
        }
        let beta = rz_new / rz;
        for k in 0..n_free {
            direction[k] = z[k] + beta * direction[k];
        }
        rz = rz_new;
    }
    Err(FeaError::SolverNotConverged {
        iterations,
        relative_residual,
    })
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}
