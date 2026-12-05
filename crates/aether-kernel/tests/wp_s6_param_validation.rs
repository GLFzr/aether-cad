//! WP-S6 (S07/S15): kernel-layer parameter validation.
//!
//! The DSL evaluator refuses invalid parameters before they reach the kernel, but
//! the kernel trait is the public API of this crate and is called directly by
//! other crates and by the OCCT bridge, so it must also refuse them itself:
//!
//! * S15 — a primitive with a negative/zero extent used to produce a
//!   negative-volume solid (or a silent `Ok`) instead of an `Err`.
//! * S07 — `apply_chamfer` used to silently shrink an oversized chamfer distance
//!   to `max_safe * 0.95` and report success.

use aether_contracts::{
    EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::tessellator::HybridGeometryKernel;

fn top_convex_edges() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::AxisExtreme {
                axis: [0.0, 0.0, 1.0],
                top_k: 4,
            },
        ]),
    }
}

/// S15: the analytic kernel's primitive entry points must refuse a negative or zero
/// extent instead of building a negative-volume / degenerate solid.
#[test]
fn kernel_primitive_negative_or_zero_extent_is_error() {
    let kernel = HybridGeometryKernel::new();
    for (dx, dy, dz) in [(-100.0, 80.0, 50.0), (100.0, 80.0, 0.0), (0.0, 0.0, 0.0)] {
        let error = kernel
            .create_box(dx, dy, dz, "invalid_box")
            .expect_err("a non-positive box extent must be an explicit error");
        assert!(
            error.to_lowercase().contains("box") || error.contains("extent") || error.contains("positive"),
            "the kernel error must explain the violated domain, got: {error}"
        );
    }
    let error = kernel
        .create_cylinder(0.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "zero_radius")
        .expect_err("a zero cylinder radius must be an explicit error");
    assert!(
        error.contains("radius") || error.to_lowercase().contains("positive"),
        "the kernel error must name the radius domain, got: {error}"
    );

    // Regression: a legal box still reports its exact analytic volume.
    let handle = kernel
        .create_box(100.0, 80.0, 50.0, "legal_box")
        .expect("a positive box must still build");
    let metrics = kernel.solid_metrics(handle).expect("metrics");
    assert!(
        (metrics.volume_mm3 - 400_000.0).abs() < 1e-6,
        "legal box volume must stay 400000 mm^3, got {}",
        metrics.volume_mm3
    );
}

/// S07: an oversized chamfer distance used to be silently clamped to
/// `0.95 * max_safe`; it must be an explicit error that reports both the request
/// and the supported limit.
#[test]
fn chamfer_safe_d_silent_shrink_is_error() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel
        .create_box(100.0, 80.0, 50.0, "chamfer_base")
        .expect("the base box must build");

    // On this box the analytic safe limit is 0.95 * 0.98 * min adjacent face span
    // (= 46.55 mm for the top edges). 48 mm used to be shrunk to 46.55 mm silently.
    let error = kernel
        .apply_chamfer(base, &top_convex_edges(), 48.0, "oversized_chamfer")
        .expect_err("an oversized chamfer distance must be an explicit error");
    assert!(
        error.contains("48"),
        "the error must report the requested distance, got: {error}"
    );
    assert!(
        error.to_lowercase().contains("max")
            || error.to_lowercase().contains("limit")
            || error.to_lowercase().contains("exceed"),
        "the error must report the supported maximum, got: {error}"
    );

    // Regression: a chamfer inside the limit still removes material as before.
    let handle = kernel
        .apply_chamfer(base, &top_convex_edges(), 2.0, "legal_chamfer")
        .expect("a chamfer inside the safe limit must still succeed");
    let metrics = kernel.solid_metrics(handle).expect("metrics");
    assert!(
        metrics.volume_mm3 < 400_000.0,
        "a legal chamfer must still remove material, got volume {}",
        metrics.volume_mm3
    );
}

/// S15 (public kernel trait): the analytic backend's `create_cylinder` used to accept a negative
/// height and return a watertight solid whose signed volume was negative (`create_cylinder(10,
/// -50, ..)` -> Ok, `signed_vol=-15643.45`). Unlike OCCT it has no reverse-direction convention, so
/// a negative height is a silent wrong part and must be an explicit error.
#[test]
fn negative_cylinder_height_is_error() {
    let kernel = HybridGeometryKernel::new();
    for height in [-50.0, 0.0] {
        let error = kernel
            .create_cylinder(10.0, height, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "invalid_cylinder")
            .expect_err("a non-positive cylinder height must be an explicit error");
        assert!(
            error.contains("height") && (error.contains("positive") || error.contains("non-positive")),
            "the error must name the height domain, got: {error}"
        );
    }

    // Regression: a positive cylinder still reports its exact analytic volume.
    let handle = kernel
        .create_cylinder(10.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "legal_cylinder")
        .expect("a positive cylinder must still build");
    let metrics = kernel.solid_metrics(handle).expect("metrics");
    let expected = std::f64::consts::PI * 100.0 * 50.0;
    assert!(
        (metrics.volume_mm3 - expected).abs() <= 1e-6 * expected,
        "positive cylinder volume must stay {expected}, got {}",
        metrics.volume_mm3
    );
}
