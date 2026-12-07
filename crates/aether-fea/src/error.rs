//! Explicit error type for the FEA crate.
//!
//! WP-I9 honest-boundary policy: every capability this crate does not provide is an explicit
//! [`FeaError`] naming *what* was refused and *why*, never a silently empty/placeholder mesh,
//! never a zero stress, never a "converged" claim from a solver that did not converge. The
//! variants are deliberately distinguishable so callers (and the acceptance tests) can assert
//! *why* a refusal happened:
//!
//! * [`FeaError::InvalidInput`] — a caller-supplied parameter is malformed (empty mesh, bad
//!   index, non-finite coordinate, non-positive material constant, ...);
//! * [`FeaError::UnsupportedGeometry`] — a well-formed mesh whose *shape family* this crate does
//!   not tetrahedralise (currently: anything that is not a prismatic solid along a principal
//!   axis, e.g. a sphere or a tapered shaft);
//! * [`FeaError::MeshNotClosed`] — the surface mesh is not a closed oriented 2-manifold, so it
//!   does not bound a solid and no volume mesh can be built from it;
//! * [`FeaError::DegenerateMesh`] — a generated tetrahedron has non-positive volume / the
//!   tetrahedral mesh is not a conforming partition;
//! * [`FeaError::SingularSystem`] — the discrete system has unconstrained rigid-body modes;
//! * [`FeaError::SolverNotConverged`] — PCG hit the iteration budget without reaching the
//!   residual tolerance; the caller gets an error instead of an unconverged "result";
//! * [`FeaError::NotImplemented`] — an honest placeholder (used only by internal scaffolding,
//!   never by a shipped path).

use std::fmt;

/// Result alias used throughout the crate.
pub type FeaResult<T> = Result<T, FeaError>;

/// Explicit FEA error. See the module documentation for the honesty policy.
#[derive(Debug, Clone, PartialEq)]
pub enum FeaError {
    /// A caller-supplied parameter is invalid.
    InvalidInput(String),
    /// The geometry is well formed but is not a shape family this mesher supports.
    UnsupportedGeometry(String),
    /// The surface mesh is not a closed, consistently oriented 2-manifold.
    MeshNotClosed(String),
    /// A generated or supplied tetrahedral mesh is degenerate/non-conforming.
    DegenerateMesh(String),
    /// The finite-element system has unconstrained rigid-body modes.
    SingularSystem(String),
    /// The iterative solver did not reach its residual tolerance.
    SolverNotConverged {
        /// Iterations executed.
        iterations: usize,
        /// Final relative residual `||r|| / ||b||`.
        relative_residual: f64,
    },
    /// Internal scaffolding placeholder (never produced by a shipped code path).
    NotImplemented(&'static str),
}

impl fmt::Display for FeaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FeaError::InvalidInput(reason) => write!(f, "invalid FEA input: {reason}"),
            FeaError::UnsupportedGeometry(reason) => write!(f, "unsupported geometry for tetrahedral meshing: {reason}"),
            FeaError::MeshNotClosed(reason) => write!(f, "surface mesh is not a closed oriented 2-manifold: {reason}"),
            FeaError::DegenerateMesh(reason) => write!(f, "degenerate tetrahedral mesh: {reason}"),
            FeaError::SingularSystem(reason) => write!(f, "singular finite-element system: {reason}"),
            FeaError::SolverNotConverged {
                iterations,
                relative_residual,
            } => write!(
                f,
                "the iterative solver did not converge after {iterations} iterations (relative residual {relative_residual:.3e}); \
                 refusing to return an unconverged displacement field"
            ),
            FeaError::NotImplemented(what) => write!(f, "not implemented: {what}"),
        }
    }
}

impl std::error::Error for FeaError {}
