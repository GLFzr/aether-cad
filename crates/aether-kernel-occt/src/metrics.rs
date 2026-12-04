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

#[cfg(test)]
mod watertight_shell_cases {
    //! The two shelled boundary cases behind the watertight proxy (contract D6.1).
    //!
    //! Shelling is T3's feature operation and is not reachable through the public
    //! `GeometryKernelTrait` yet, so these unit tests build the shelled bodies directly with
    //! `cadrum::Solid::shell` and hand them to the kernel through the crate-internal handle table.
    //!
    //! `shell(t, faces)` grows **outward** for `t > 0` and **inward** for `t < 0` (contract D4.1),
    //! so a 2 mm inward wall on a 100 x 80 x 50 box is `shell(-2.0, ...)`.

    use aether_contracts::{GeometryKernelTrait, SolidMetricsContract};
    use cadrum::{DVec3, Solid};

    use crate::OcctKernel;

    /// 100 x 80 x 50 box, 2 mm inward wall, open at z = 50:
    /// 400000 - (100-4)(80-4)(50-2) = 400000 - 350208.
    const OPEN_TOP_VOLUME_MM3: f64 = 49_792.0;
    /// Same box, 2 mm inward wall, closed all round: 400000 - (100-4)(80-4)(50-4).
    const SEALED_VOLUME_MM3: f64 = 64_384.0;

    /// Relative tolerance for the analytic shell volumes (contract D4.2 asks for 1e-9).
    const REL_TOL: f64 = 1e-9;
    /// Absolute tolerance for the (tolerance-inflated) bounding box (contract D12).
    const BBOX_TOL_MM: f64 = 1e-5;

    fn assert_rel_eq(actual: f64, expected: f64, what: &str) {
        let relative = (actual - expected).abs() / expected.abs();
        assert!(
            relative < REL_TOL,
            "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {REL_TOL:.1e}"
        );
    }

    fn assert_bbox_unchanged(metrics: &SolidMetricsContract) {
        for (axis, expected) in [100.0_f64, 80.0, 50.0].into_iter().enumerate() {
            assert!(
                metrics.bbox_min_mm[axis].abs() <= BBOX_TOL_MM,
                "an inward shell must keep bbox_min[{axis}] at 0, got {:.9}",
                metrics.bbox_min_mm[axis]
            );
            assert!(
                (metrics.bbox_max_mm[axis] - expected).abs() <= BBOX_TOL_MM,
                "an inward shell must keep bbox_max[{axis}] at {expected}, got {:.9}",
                metrics.bbox_max_mm[axis]
            );
        }
    }

    #[test]
    fn an_open_top_shell_is_watertight() {
        let cube = Solid::cube(DVec3::ZERO, DVec3::new(100.0, 80.0, 50.0));
        // `Face` has no `Clone` and must not outlive the solid it was borrowed from, so the top
        // face is borrowed and consumed inside this expression (contract D1).
        let top = cube
            .iter_face()
            .find(|face| (face.center().z - 50.0).abs() < 1e-9)
            .expect("the box must expose its z = 50 face");
        let shelled = cube
            .shell(-2.0, [top])
            .expect("inward 2 mm shell of a 100x80x50 box with an open top");

        let kernel = OcctKernel::new();
        let handle = kernel.insert_new(shelled);
        let metrics = kernel.solid_metrics(handle).unwrap();
        println!(
            "[T2] open-top shell volume_mm3 = {:.15e}, is_watertight = {}",
            metrics.volume_mm3, metrics.is_watertight
        );
        assert_rel_eq(metrics.volume_mm3, OPEN_TOP_VOLUME_MM3, "open-top shell volume_mm3");
        assert_bbox_unchanged(&metrics);
        assert!(
            metrics.is_watertight,
            "an open-top shell is still exactly one closed shell, so the proxy must say true"
        );
    }

    #[test]
    fn a_sealed_shell_reports_a_false_negative() {
        let cube = Solid::cube(DVec3::ZERO, DVec3::new(100.0, 80.0, 50.0));
        // No opening: cadrum builds the outer shell plus a reversed inner shell and makes a single
        // solid out of both (OCCT permits multi-shell solids).
        let sealed = cube
            .shell(-2.0, std::iter::empty())
            .expect("inward 2 mm shell of a sealed 100x80x50 box");

        let kernel = OcctKernel::new();
        let handle = kernel.insert_new(sealed);
        let metrics = kernel.solid_metrics(handle).unwrap();
        println!(
            "[T2] sealed shell volume_mm3 = {:.15e}, is_watertight = {}",
            metrics.volume_mm3, metrics.is_watertight
        );
        assert_rel_eq(metrics.volume_mm3, SEALED_VOLUME_MM3, "sealed shell volume_mm3");
        assert_bbox_unchanged(&metrics);
        // KNOWN FALSE NEGATIVE, declared in `solid_metrics` above and in contract D6.1: the body
        // really is watertight (a valid solid with an inner cavity), but `sew` sees two shells and
        // fails, so the single-shell proxy reports `false`. This is the documented limit of the
        // proxy, NOT a bug to work around here; the authoritative gate is the STEP round-trip
        // (contract D6.2).
        assert!(
            !metrics.is_watertight,
            "the single closed-shell proxy is expected to hit its documented false negative on a \
             sealed (multi-shell) body"
        );
    }
}
