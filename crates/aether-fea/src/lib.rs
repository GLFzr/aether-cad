//! `aether-fea` — tetrahedral mesh generation and linear-elastic finite element analysis over
//! AETHER-CAD B-Rep tessellations (NEXT_ROUND_PLAN_V3 §4.5 WP-I9, tier 3).
//!
//! See `docs/evidence/waves/WP-I9/REPORT.md` for the measured evidence and the honest boundary
//! list. The crate is organised as:
//!
//! * [`axis`] — the principal-axis conventions shared by mesher, solver and benchmark;
//! * [`tri_mesh`] — closed oriented surface mesh welded from the kernel's tessellation;
//! * [`tet_mesh`] — tetrahedral mesh and its measured quality;
//! * [`mesher`] — prismatic tetrahedral mesh generation;
//! * [`fem`] — linear-elastic finite element solver;
//! * [`benchmark`] — the cantilever convergence benchmark and its measured report.

pub mod axis;
pub mod benchmark;
pub mod error;
pub mod fem;
pub mod mesher;
pub mod tet_mesh;
pub mod tri_mesh;

pub use axis::Axis;
pub use benchmark::{
    run_cantilever_benchmark, CantileverLevel, CantileverLevelReport, CantileverReport, CantileverSpec,
};
pub use error::{FeaError, FeaResult};
pub use fem::{
    solve_linear_static, solve_linear_static_quadratic, von_mises_mpa, BoundaryConditions, FeaSolution,
    LinearElasticMaterial, Load, Plane, QuadraticTetMesh,
};
pub use mesher::{mesh_prismatic, MeshOptions, PrismMeshReport};
pub use tet_mesh::{MeshQuality, TetMesh};
pub use tri_mesh::{TriMesh, DEFAULT_WELD_TOLERANCE_MM};
