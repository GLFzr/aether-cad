//! WP-K6 (M11 subset): `rotate_solid` / `scale_solid` on the OCCT backend (contract v3.2 D11
//! #21/#22).
//!
//! **Tolerance split (Lead decision D-017 Q4)**: the OCCT path measures volumes through GProp and
//! rebuilds topology through `BRepBuilderAPI_Transform`, so its assertions are held to rel `1e-6`.
//! The analytic path (see `crates/aether-lang/tests/wp_k6_transforms.rs`) is held to `1e-12`; the
//! OCCT tolerance is a documented backend numeric difference, **not** a relaxation of the analytic
//! criterion.
//!
//! Bounding boxes on this backend are the tolerance-inflated loose box (contract D12), so bbox
//! assertions use an absolute mm tolerance instead of a relative one.
#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_kernel_occt::OcctKernel;

/// `100 x 80 x 50` box volume.
const BOX_VOLUME_MM3: f64 = 100.0 * 80.0 * 50.0;
/// Relative tolerance for the OCCT path (GProp / `BRepBuilderAPI_Transform` numeric difference).
const REL_TOL: f64 = 1e-6;
/// Absolute tolerance for the loose bounding box (contract D12).
const BBOX_TOL_MM: f64 = 1e-3;
/// Density used for the mass check (Q5: volume × 7850, independent of the unmerged WP-D1 channel).
const STEEL_DENSITY_KG_PER_M3: f64 = 7850.0;

fn assert_rel(actual: f64, expected: f64, tol: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let rel = (actual - expected).abs() / scale;
    assert!(
        rel <= tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, rel={rel:.3e} > {tol:.1e}"
    );
}

fn assert_near(actual: f64, expected: f64, abs_tol: f64, what: &str) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= abs_tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, |diff|={diff:.3e} > {abs_tol:.1e}"
    );
}

fn box_metrics(kernel: &OcctKernel, handle: u64) -> aether_contracts::SolidMetricsContract {
    kernel.solid_metrics(handle).expect("solid metrics must be available")
}

#[test]
fn occt_rotate_preserves_volume() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");

    // 90° about +Z: (x, y, z) -> (-y, x, z). The body is rotated, not scaled: volume unchanged.
    let rotated = kernel
        .rotate_solid(handle, [0.0, 0.0, 1.0], 90.0, "rotate-z90")
        .expect("OCCT rotate_solid must be implemented (contract v3.2 D11 #21)");
    let metrics = box_metrics(&kernel, rotated);
    assert_rel(
        metrics.volume_mm3,
        BOX_VOLUME_MM3,
        REL_TOL,
        "OCCT volume after 90 deg rotation",
    );
    assert_near(metrics.bbox_min_mm[0], -80.0, BBOX_TOL_MM, "OCCT rotated bbox_min x");
    assert_near(metrics.bbox_min_mm[1], 0.0, BBOX_TOL_MM, "OCCT rotated bbox_min y");
    assert_near(metrics.bbox_max_mm[0], 0.0, BBOX_TOL_MM, "OCCT rotated bbox_max x");
    assert_near(metrics.bbox_max_mm[1], 100.0, BBOX_TOL_MM, "OCCT rotated bbox_max y");
    assert_near(metrics.bbox_max_mm[2], 50.0, BBOX_TOL_MM, "OCCT rotated bbox_max z");

    // An arbitrary angle is still an isometry.
    let arbitrary = kernel
        .rotate_solid(handle, [0.0, 0.0, 1.0], 37.0, "rotate-z37")
        .expect("OCCT arbitrary-angle rotation must be implemented");
    assert_rel(
        box_metrics(&kernel, arbitrary).volume_mm3,
        BOX_VOLUME_MM3,
        REL_TOL,
        "OCCT volume after 37 deg rotation",
    );

    // The source handle is untouched: features add a version, they do not consume the base.
    assert_rel(
        box_metrics(&kernel, handle).volume_mm3,
        BOX_VOLUME_MM3,
        REL_TOL,
        "OCCT base volume after rotate_solid",
    );
    println!(
        "occt rotate: 90deg volume={:.9} bbox=[{:?}..{:?}], 37deg volume={:.9}",
        metrics.volume_mm3,
        metrics.bbox_min_mm,
        metrics.bbox_max_mm,
        box_metrics(&kernel, arbitrary).volume_mm3
    );
}

#[test]
fn occt_scale_sets_bbox_and_volume() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");

    let doubled = kernel
        .scale_solid(handle, 2.0, "scale-x2")
        .expect("OCCT scale_solid must be implemented (contract v3.2 D11 #22)");
    let metrics = box_metrics(&kernel, doubled);
    // Scaling about the world origin: the min corner stays at the origin, the max corner doubles.
    for (axis, value) in metrics.bbox_min_mm.iter().enumerate() {
        assert_near(
            *value,
            0.0,
            BBOX_TOL_MM,
            &format!("OCCT scaled bbox_min[{axis}] stays at the origin"),
        );
    }
    assert_near(metrics.bbox_max_mm[0], 200.0, BBOX_TOL_MM, "OCCT scaled bbox_max x");
    assert_near(metrics.bbox_max_mm[1], 160.0, BBOX_TOL_MM, "OCCT scaled bbox_max y");
    assert_near(metrics.bbox_max_mm[2], 100.0, BBOX_TOL_MM, "OCCT scaled bbox_max z");
    assert_rel(
        metrics.volume_mm3,
        8.0 * BOX_VOLUME_MM3,
        REL_TOL,
        "OCCT volume under factor 2",
    );
    assert_rel(
        metrics.surface_area_mm2,
        4.0 * 2.0 * (100.0 * 80.0 + 100.0 * 50.0 + 80.0 * 50.0),
        REL_TOL,
        "OCCT area under factor 2",
    );
    let mass_kg = metrics.volume_mm3 * 1e-9 * STEEL_DENSITY_KG_PER_M3;
    assert_rel(mass_kg, 25.12, REL_TOL, "OCCT mass under factor 2 (volume x 7850)");

    // Half scale works in the other direction.
    let halved = kernel.scale_solid(handle, 0.5, "scale-x0p5").expect("OCCT half scale");
    assert_rel(
        box_metrics(&kernel, halved).volume_mm3,
        0.125 * BOX_VOLUME_MM3,
        REL_TOL,
        "OCCT volume under factor 0.5",
    );
    println!(
        "occt scale: volume={:.9} (x{:.6}) area={:.9} bbox_max={:?} mass={:.6} kg",
        metrics.volume_mm3,
        metrics.volume_mm3 / BOX_VOLUME_MM3,
        metrics.surface_area_mm2,
        metrics.bbox_max_mm,
        mass_kg
    );
}

#[test]
fn occt_invalid_transform_arguments_are_errors() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");

    for factor in [0.0, -2.0] {
        let error = kernel
            .scale_solid(handle, factor, "scale-invalid")
            .expect_err("a zero/negative OCCT scale factor must be refused");
        assert!(error.to_lowercase().contains("factor"), "got: {error}");
    }
    let nan_factor = kernel
        .scale_solid(handle, f64::NAN, "scale-nan")
        .expect_err("a NaN OCCT scale factor must be refused");
    assert!(nan_factor.to_lowercase().contains("factor"), "got: {nan_factor}");

    let nan_angle = kernel
        .rotate_solid(handle, [0.0, 0.0, 1.0], f64::NAN, "rotate-nan")
        .expect_err("a NaN OCCT rotation angle must be refused");
    assert!(nan_angle.to_lowercase().contains("finite"), "got: {nan_angle}");
    let zero_axis = kernel
        .rotate_solid(handle, [0.0, 0.0, 0.0], 90.0, "rotate-zero-axis")
        .expect_err("a zero-length OCCT rotation axis must be refused");
    assert!(zero_axis.to_lowercase().contains("axis"), "got: {zero_axis}");
    let nan_axis = kernel
        .rotate_solid(handle, [f64::NAN, 0.0, 0.0], 90.0, "rotate-nan-axis")
        .expect_err("a non-finite OCCT rotation axis must be refused");
    assert!(nan_axis.to_lowercase().contains("axis"), "got: {nan_axis}");

    // The base handle is untouched by the refused calls.
    assert_rel(
        box_metrics(&kernel, handle).volume_mm3,
        BOX_VOLUME_MM3,
        REL_TOL,
        "OCCT base volume after refusals",
    );
}
