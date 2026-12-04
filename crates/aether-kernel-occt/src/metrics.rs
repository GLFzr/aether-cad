//! Solid metrics for OCCT handles (contract D16 #16).
//!
//! Implemented once by T1 so that T2/T3/T4/T2m can call it directly from their own gates instead
//! of re-deriving mass properties.

use aether_contracts::SolidMetricsContract;
use cadrum::{DMat3, DVec3, Solid};

use crate::OcctKernel;

/// Volume, area, centroid, bounding box, inertia and the watertight proxy of `handle`.
///
/// * `inertia_world_origin_unit_density` comes from `Solid::inertia()`, which integrates about the
///   **world origin** at **unit density** (`mass = volume`) and already includes the
///   parallel-axis term (contract D5).
/// * `is_watertight` is `Solid::sew(iter_face(), 1e-6).is_ok()` — a single closed-shell proxy.
///   A body with an inner cavity sews into two shells, so it reports `false` even though it is
///   watertight: a known false negative, not a bug to "fix" here (contract D6).
pub(crate) fn solid_metrics(kernel: &OcctKernel, handle: u64) -> Result<SolidMetricsContract, String> {
    kernel.with_solid(handle, |solid| {
        let bbox = solid.bounding_box();
        SolidMetricsContract {
            volume_mm3: solid.volume(),
            surface_area_mm2: solid.area(),
            centroid_mm: to_array(solid.center()),
            bbox_min_mm: to_array(bbox[0]),
            bbox_max_mm: to_array(bbox[1]),
            inertia_world_origin_unit_density: Some(inertia_row_major(solid.inertia())),
            is_watertight: Solid::sew(solid.iter_face(), 1e-6).is_ok(),
        }
    })
}

fn to_array(v: DVec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// Converts glam's column-major `DMat3` into the contract's row-major `[[f64; 3]; 3]`.
///
/// The inertia tensor is symmetric, so the transpose is numerically identical; building the rows
/// explicitly keeps the documented `[row][col]` convention honest instead of relying on symmetry.
fn inertia_row_major(m: DMat3) -> [[f64; 3]; 3] {
    let cols = m.to_cols_array_2d(); // glam: first index is the column
    let mut rows = [[0.0_f64; 3]; 3];
    for (row, out_row) in rows.iter_mut().enumerate() {
        for (col, value) in out_row.iter_mut().enumerate() {
            *value = cols[col][row];
        }
    }
    rows
}
