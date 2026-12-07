//! `aether-fea` — tetrahedral mesh generation and linear-elastic finite element analysis over
//! AETHER-CAD B-Rep tessellations (NEXT_ROUND_PLAN_V3 §4.5 WP-I9, tier 3).
//!
//! See `docs/evidence/waves/WP-I9/REPORT.md` for the measured evidence and the honest boundary
//! list. The crate is organised as:
//!
//! * [`tri_mesh`] — closed oriented surface mesh welded from the kernel's tessellation;
//! * [`tet_mesh`] — tetrahedral mesh and its measured quality;
//! * [`mesher`] — prismatic tetrahedral mesh generation (subsequent commit);
//! * [`fem`] — linear-elastic finite element solver (subsequent commit);
//! * [`benchmark`] — the cantilever convergence benchmark (subsequent commit).

pub mod error;
pub mod tet_mesh;
pub mod tri_mesh;

pub use error::{FeaError, FeaResult};
pub use tet_mesh::{MeshQuality, TetMesh};
pub use tri_mesh::{TriMesh, DEFAULT_WELD_TOLERANCE_MM};
