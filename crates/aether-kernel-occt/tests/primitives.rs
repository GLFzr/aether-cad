//! Exact primitive geometry on the OCCT backend (contract D16 #1/#2, D5, D12).
//!
//! Every expected number here is analytic, not "whatever OCCT returned": a box of
//! `100 x 80 x 50` has volume 400,000 mm³, area 34,000 mm², centroid (50, 40, 25) and — about the
//! world origin at unit density — `Ixx = m(b²+c²)/3`, `Iyy = m(a²+c²)/3`, `Izz = m(a²+b²)/3`.
//! Large tolerances are only used where the API is documented as approximate
//! (`bounding_box()` is a tolerance-inflated loose box, contract D12).
#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_kernel_occt::OcctKernel;

/// Relative tolerance for exact volumes (contract: 1e-12).
const REL_TOL: f64 = 1e-12;
/// Absolute tolerance, in mm, for the loose bounding box (contract D12).
const BBOX_TOL_MM: f64 = 1e-5;

fn assert_rel_eq(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

fn assert_bbox(actual_min: [f64; 3], actual_max: [f64; 3], expected_min: [f64; 3], expected_max: [f64; 3]) {
    for axis in 0..3 {
        assert!(
            (actual_min[axis] - expected_min[axis]).abs() <= BBOX_TOL_MM,
            "bbox_min[{axis}]: actual {:.9}, expected {:.9} (tolerance {BBOX_TOL_MM:.0e})",
            actual_min[axis],
            expected_min[axis]
        );
        assert!(
            (actual_max[axis] - expected_max[axis]).abs() <= BBOX_TOL_MM,
            "bbox_max[{axis}]: actual {:.9}, expected {:.9} (tolerance {BBOX_TOL_MM:.0e})",
            actual_max[axis],
            expected_max[axis]
        );
    }
}

#[test]
fn box_volume_is_exact() {
    // 100 x 80 x 50 box grown from the origin.
    let (a, b, c) = (100.0_f64, 80.0_f64, 50.0_f64);
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(a, b, c, "box").unwrap();
    let metrics = kernel.solid_metrics(handle).unwrap();

    assert_rel_eq(metrics.volume_mm3, 400_000.0, REL_TOL, "box volume_mm3");

    let expected_area = 2.0 * (a * b + a * c + b * c);
    assert_rel_eq(metrics.surface_area_mm2, expected_area, REL_TOL, "box surface_area_mm2");

    for (axis, expected) in [a / 2.0, b / 2.0, c / 2.0].into_iter().enumerate() {
        assert!(
            (metrics.centroid_mm[axis] - expected).abs() <= 1e-9,
            "centroid_mm[{axis}]: actual {:.12}, expected {expected:.12}",
            metrics.centroid_mm[axis]
        );
    }

    assert_bbox(metrics.bbox_min_mm, metrics.bbox_max_mm, [0.0, 0.0, 0.0], [a, b, c]);

    let inertia = metrics
        .inertia_world_origin_unit_density
        .expect("the OCCT backend must provide inertia (contract D5)");
    let mass = a * b * c;
    let expected_diagonal = [
        mass * (b * b + c * c) / 3.0, // Ixx = m(b^2 + c^2)/3 about the world origin
        mass * (a * a + c * c) / 3.0, // Iyy
        mass * (a * a + b * b) / 3.0, // Izz
    ];
    for (axis, expected) in expected_diagonal.into_iter().enumerate() {
        assert_rel_eq(
            inertia[axis][axis],
            expected,
            1e-9,
            &format!("inertia diagonal [{axis}][{axis}]"),
        );
    }

    assert!(metrics.is_watertight, "a closed box must sew into one closed shell");
}

#[test]
fn cylinder_volume_is_exact() {
    // r = 12, h = 50, base centre at the origin, axis +Z.
    let (radius, height) = (12.0_f64, 50.0_f64);
    let kernel = OcctKernel::new();
    let handle = kernel
        .create_cylinder(radius, height, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl")
        .unwrap();
    let metrics = kernel.solid_metrics(handle).unwrap();

    let expected_volume = std::f64::consts::PI * radius * radius * height;
    assert_rel_eq(metrics.volume_mm3, expected_volume, REL_TOL, "cylinder volume_mm3");
    assert_bbox(
        metrics.bbox_min_mm,
        metrics.bbox_max_mm,
        [-radius, -radius, 0.0],
        [radius, radius, height],
    );
}

#[test]
fn rotated_cylinder_is_placed_correctly() {
    // r = 5, h = 40, base centre at (100, 0, 0), axis +X: the base circle is the `center`, so the
    // solid spans x in [100, 140].
    let (radius, height) = (5.0_f64, 40.0_f64);
    let kernel = OcctKernel::new();
    let handle = kernel
        .create_cylinder(radius, height, [100.0, 0.0, 0.0], [1.0, 0.0, 0.0], "cyl-x")
        .unwrap();
    let metrics = kernel.solid_metrics(handle).unwrap();

    assert_bbox(
        metrics.bbox_min_mm,
        metrics.bbox_max_mm,
        [100.0, -radius, -radius],
        [100.0 + height, radius, radius],
    );

    let expected_volume = std::f64::consts::PI * radius * radius * height;
    assert_rel_eq(
        metrics.volume_mm3,
        expected_volume,
        REL_TOL,
        "rotated cylinder volume_mm3",
    );
}

/// S15: a non-positive box extent must be an explicit `Err` on the OCCT backend too.
///
/// `cadrum::Solid::cube` happily extrudes a negative extent (producing a negative-volume
/// solid) and OCCT raises on a zero extent, so the guard has to live in `create_box` before
/// the FFI call. The analytic backend enforces the same domain, so the two agree.
#[test]
fn negative_or_zero_box_extent_is_error() {
    let kernel = OcctKernel::new();
    for (dx, dy, dz) in [
        (-100.0, 80.0, 50.0),
        (100.0, -80.0, 50.0),
        (100.0, 80.0, -50.0),
        (0.0, 80.0, 50.0),
        (0.0, 0.0, 0.0),
    ] {
        let error = kernel
            .create_box(dx, dy, dz, "invalid_box")
            .expect_err("a non-positive box extent must be an explicit error");
        assert!(
            error.contains("create_box") && (error.contains("positive") || error.contains("extents")),
            "the error must name the primitive and the violated domain, got: {error}"
        );
    }

    // Regression: a legal box still reports its exact analytic volume.
    let handle = kernel.create_box(100.0, 80.0, 50.0, "legal_box").unwrap();
    let metrics = kernel.solid_metrics(handle).unwrap();
    assert_rel_eq(metrics.volume_mm3, 400_000.0, REL_TOL, "legal box volume_mm3");
}

/// S15/WP-S7: the OCCT backend refuses non-positive box/cylinder extents itself, before OCCT sees
/// them. A negative extent used to be accepted by OCCT as "extrude the other way" (`Solid::cube`
/// and the cylinder builder are happy with it), which made the same request succeed on the OCCT
/// fallback with a different body (audit finding S15: `box(dx = -10)` -> volume +1000).
#[test]
fn non_positive_extents_are_rejected_with_explicit_errors() {
    let kernel = OcctKernel::new();
    for (label, dx) in [("zero", 0.0_f64), ("negative", -10.0)] {
        let error = kernel
            .create_box(dx, 10.0, 10.0, "bad-box")
            .expect_err("a non-positive box extent must be an explicit error");
        let lowered = error.to_ascii_lowercase();
        assert!(
            lowered.contains("positive") && lowered.contains("extent"),
            "the box refusal must name the extent domain, got: {error}"
        );
        println!("T-WP-S7-OCCT-1 create_box dx={label} -> Err: {error}");
    }
    for (label, radius, height) in [
        ("zero radius", 0.0, 10.0),
        ("negative radius", -10.0, 10.0),
        ("zero height", 10.0, 0.0),
        ("negative height", 10.0, -10.0),
    ] {
        let error = kernel
            .create_cylinder(radius, height, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "bad-cylinder")
            .expect_err("a non-positive cylinder dimension must be an explicit error");
        let lowered = error.to_ascii_lowercase();
        assert!(
            lowered.contains("positive"),
            "the cylinder refusal must name the positive dimension domain, got: {error}"
        );
        println!("T-WP-S7-OCCT-2 create_cylinder {label} -> Err: {error}");
    }

    // Zero regression: positive extents still build the analytic volumes.
    let box_handle = kernel.create_box(10.0, 10.0, 10.0, "good-box").expect("a positive box");
    let metrics = kernel.solid_metrics(box_handle).unwrap();
    assert!(
        (metrics.volume_mm3 - 1000.0).abs() < 1e-9,
        "the positive box volume must stay 1000 mm^3, got {}",
        metrics.volume_mm3
    );
    let cyl_handle = kernel
        .create_cylinder(10.0, 10.0, [0.0; 3], [0.0, 0.0, 1.0], "good-cylinder")
        .expect("a positive cylinder");
    let metrics = kernel.solid_metrics(cyl_handle).unwrap();
    let expected = std::f64::consts::PI * 100.0 * 10.0;
    assert!(
        (metrics.volume_mm3 - expected).abs() / expected < 1e-12,
        "the positive cylinder volume must stay {expected}, got {}",
        metrics.volume_mm3
    );
    println!("T-WP-S7-OCCT-3 positive controls ok");
}
