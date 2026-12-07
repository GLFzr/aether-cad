#[cfg(feature = "occt")]
pub mod auto_kernel;
pub mod brep;
pub mod class_a_surf;
// WP-D6 / M05: 2D drawing import. `profile2d` is the format-independent chaining/area core shared
// by the DXF and IGES readers, so both formats agree on loop count, area and bbox by construction.
pub mod dxf_import;
pub mod exact_boolean;
pub mod exact_brep;
pub mod exact_features;
pub mod exact_tessellator;
pub mod healing;
pub mod hlr_drafting;
pub mod iges_import;
pub mod iges_io;
pub mod mechanical_features;
pub mod mesh_3mf_stl;
pub mod persistent_id;
pub mod profile2d;
pub mod sdf;
pub mod selector;
pub mod sheetmetal;
pub mod ssi_fillet;
pub mod step_io;
pub mod step_parser;
pub mod tessellator;
// WP-K9 / R24: global tolerance system (per-entity tolerances, documented combination rules,
// tolerance-parameterised boolean and sewing/healing). Tier 3.
pub mod tolerance;

// A07: the configurable facet chord tolerance and the report of what the delivered tessellation
// actually achieved. Re-exported so product layers (MCP delivery bundle, snapshots, tests) name
// the same type instead of re-declaring a float.
pub use exact_tessellator::{FacetTolerance, FacetToleranceReport};
