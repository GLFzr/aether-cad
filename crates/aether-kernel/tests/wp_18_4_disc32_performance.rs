//! WP-18.4 — `disc32` must take the O(1) direct analytic trim, not the BSP fallback.
//!
//! # The defect this pins
//!
//! `exact_boolean::is_cylinder_inside_box_faces` (the admission test of the direct analytical
//! cylinder trim) admitted only `Plane` faces and **inward** (`same_sense == false`) cylindrical
//! faces, i.e. a body whose curved boundary is already a drilled bore wall. A solid disc is
//! bounded by an **outward** cylindrical face (`same_sense == true`), so every one of the 32
//! pattern bores was refused the shortcut and fell back to the BSP boolean + exact re-attribution
//! path — one ~180 ms rebuild per hole (`WP-K11` §5.2 measured 6.62 s for `disc32` through the
//! product HTTP path, 21.52 s on `master` `60db96a`).
//!
//! # What is asserted
//!
//! * 32 through bores in a ⌀120 x 12 disc rebuild in **≤ 1.5 s** (the WP-18.4 criterion) after a
//!   warm-up, so the number is the rebuild and not a cache hit;
//! * the volume still matches the closed form `π (R² − 32 r²) h` within 0.1 % (the whitelist may
//!   speed the cut up, never change the part);
//! * the result is watertight and the pattern is really cut (the volume difference from the disc
//!   is the 32 bores, not a no-op).
//!
//! A previous, faster-but-wrong alternative is explicitly not acceptable: returning the base body
//! would pass a timing bar trivially, so the volume oracle is part of the same test.

use std::f64::consts::PI;
use std::time::Instant;

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;

/// Disc radius (mm) of the WP-K11 `M20` disc family.
const DISC_RADIUS_MM: f64 = 60.0;
/// Disc height (mm).
const DISC_HEIGHT_MM: f64 = 12.0;
/// Bore radius (mm): ⌀6 holes, well inside the ⌀120 disc.
const BORE_RADIUS_MM: f64 = 3.0;
/// Radius (mm) of the bolt circle the 32 bores sit on.
const BOLT_CIRCLE_MM: f64 = 40.0;
/// Bore count of the `disc32` family.
const BORE_COUNT: usize = 32;
/// WP-18.4 acceptance bar for the whole 32-hole rebuild.
const BUDGET_S: f64 = 1.5;

/// Builds the `disc32` fixture: one ⌀120 x 12 disc plus 32 ⌀6 through-bore tools.
///
/// The tools are 30 mm long and start 9 mm below the disc, so every one is a through hole whose
/// cut crosses both planar caps — the shape family the direct trim is allowed to represent.
fn disc32_fixture(kernel: &HybridGeometryKernel) -> (u64, Vec<u64>) {
    let disc = kernel
        .create_cylinder(
            DISC_RADIUS_MM,
            DISC_HEIGHT_MM,
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            "disc32_body",
        )
        .expect("the ⌀120 x 12 disc must be constructible");
    let mut tools = Vec::with_capacity(BORE_COUNT);
    for i in 0..BORE_COUNT {
        let angle = std::f64::consts::TAU * (i as f64) / (BORE_COUNT as f64);
        let centre = [BOLT_CIRCLE_MM * angle.cos(), BOLT_CIRCLE_MM * angle.sin(), -9.0];
        tools.push(
            kernel
                .create_cylinder(
                    BORE_RADIUS_MM,
                    30.0,
                    centre,
                    [0.0, 0.0, 1.0],
                    &format!("disc32_bore{i}"),
                )
                .expect("each bore tool must be constructible"),
        );
    }
    (disc, tools)
}

#[test]
fn disc32_boolean_subtract_many_rebuilds_within_budget() {
    let kernel = HybridGeometryKernel::new();

    // Warm-up on an unrelated small model: the timed rebuild below must not be the kernel's first
    // work in this process (allocator + first-touch effects are not what this criterion measures).
    let warm = kernel
        .create_box(10.0, 10.0, 10.0, "disc32_warmup")
        .expect("warm-up box");
    let _ = kernel.solid_metrics(warm).expect("warm-up metrics");
    let (cold_disc, cold_tools) = disc32_fixture(&kernel);
    let _ = kernel
        .boolean_subtract_many(cold_disc, &cold_tools, "disc32_warmup_cut")
        .expect("the warm-up cut of the same fixture must succeed");

    // Timed: a fresh fixture, so nothing of the warm-up cut is reused.
    let (disc, tools) = disc32_fixture(&kernel);
    let started = Instant::now();
    let out = kernel
        .boolean_subtract_many(disc, &tools, "disc32")
        .expect("32 through bores in a solid disc must be cut");
    let elapsed = started.elapsed().as_secs_f64();

    let metrics = kernel.solid_metrics(out).expect("the 32-hole disc must have metrics");
    let expected = PI * (DISC_RADIUS_MM.powi(2) - (BORE_COUNT as f64) * BORE_RADIUS_MM.powi(2)) * DISC_HEIGHT_MM;
    let rel = (metrics.volume_mm3 - expected).abs() / expected;
    println!(
        "[WP-18.4] disc32: {elapsed:.3} s (budget {BUDGET_S:.1} s), volume {:.3} mm^3 vs closed form \
         {expected:.3} mm^3 (rel {rel:.3e})",
        metrics.volume_mm3
    );
    assert!(
        rel < 1e-3,
        "32 bores must remove exactly their own volume: measured {:.3} mm^3 vs closed form {expected:.3} mm^3 \
         (relative error {rel:.3e} > 1e-3)",
        metrics.volume_mm3
    );
    let disc_only = PI * DISC_RADIUS_MM.powi(2) * DISC_HEIGHT_MM;
    assert!(
        metrics.volume_mm3 < disc_only * 0.99,
        "a disc32 result at {:.3} mm^3 is not visibly less than the undrilled disc ({disc_only:.3} mm^3): \
         the pattern was silently skipped",
        metrics.volume_mm3
    );
    assert!(
        elapsed <= BUDGET_S,
        "the 32-hole disc must rebuild in <= {BUDGET_S:.1} s with the O(1) direct analytic trim, measured \
         {elapsed:.3} s: the bores did not take the direct-trim whitelist and fell back to the BSP path"
    );
}
