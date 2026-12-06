#[cfg(feature = "occt")]
pub mod auto_kernel;
pub mod brep;
pub mod class_a_surf;
pub mod exact_boolean;
pub mod exact_brep;
pub mod exact_features;
pub mod exact_tessellator;
pub mod healing;
pub mod hlr_drafting;
pub mod iges_io;
pub mod mechanical_features;
pub mod mesh_3mf_stl;
pub mod persistent_id;
pub mod sdf;
pub mod selector;
pub mod sheetmetal;
pub mod ssi_fillet;
pub mod step_io;
pub mod step_parser;
pub mod tessellator;

// A07: the configurable facet chord tolerance and the report of what the delivered tessellation
// actually achieved. Re-exported so product layers (MCP delivery bundle, snapshots, tests) name
// the same type instead of re-declaring a float.
pub use exact_tessellator::{FacetTolerance, FacetToleranceReport};
