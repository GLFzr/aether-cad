//! Tetrahedral mesh generation from a closed triangle surface mesh.
//!
//! The mesher is deliberately scoped to the shape family this round can make *provably* correct
//! meshes for: **prismatic solids along a principal axis**. The surface mesh must decompose into
//! two planar caps perpendicular to one world axis plus planar lateral triangles whose projection
//! along that axis is a line segment on a cross-section boundary edge. The cross-section
//! triangulation is taken from the cap tessellation itself (so the cross-section is exactly the
//! delivered B-Rep face triangulation, not an invented polygon), uniformly red-refined, extruded
//! in layers, and every triangular prism is split into tetrahedra that conform across all prism
//! faces.
//!
//! A surface that is not of this family is an explicit [`crate::FeaError::UnsupportedGeometry`]
//! naming the axis and the measured reason; it is never silently approximated by a box.

mod prism;

pub use prism::{mesh_prismatic, PrismMeshReport};

use crate::tri_mesh::DEFAULT_WELD_TOLERANCE_MM;

/// Meshing controls.
///
/// `refinement_levels` is the number of uniform red refinements applied to the *cross-section*
/// triangulation (each level quadruples its triangle count; it does **not** touch the input
/// surface mesh), and `layers` is the number of prism layers along the extrusion axis.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshOptions {
    /// Cross-section red-refinement levels (0 keeps the cap tessellation as delivered).
    pub refinement_levels: u32,
    /// Layers along the extrusion axis (1 = a single layer, both caps kept as delivered).
    pub layers: u32,
    /// Tolerance used to weld duplicate `f32` tessellation vertices, in mm.
    pub weld_tolerance_mm: f64,
}

impl Default for MeshOptions {
    fn default() -> Self {
        Self {
            refinement_levels: 0,
            layers: 1,
            weld_tolerance_mm: DEFAULT_WELD_TOLERANCE_MM,
        }
    }
}

impl MeshOptions {
    /// Options with the given refinement and layer counts and the default weld tolerance.
    pub fn new(refinement_levels: u32, layers: u32) -> Self {
        Self {
            refinement_levels,
            layers,
            ..Self::default()
        }
    }

    /// Overrides the weld tolerance (mm) used when converting the tessellation.
    pub fn with_weld_tolerance_mm(mut self, tolerance_mm: f64) -> Self {
        self.weld_tolerance_mm = tolerance_mm;
        self
    }
}
