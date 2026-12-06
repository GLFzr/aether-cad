//! WP-K8: the `--no-default-features` build of this crate has **no** OCCT behind it.
//!
//! Contract v3.6 D19.4: the NURBS control-net entry points must then refuse explicitly. Returning
//! a default value, or silently degrading to a sampled/faceted stand-in, would be exactly the LIE
//! contract D17 forbids. This test only exists in the shell build; run it with
//!
//! ```text
//! cargo test -p aether-kernel-occt --no-default-features
//! ```
#![cfg(not(feature = "occt"))]

use aether_contracts::{GeometryKernelTrait, NurbsPatchInput};
use aether_kernel_occt::OcctKernel;

/// A tiny valid planar net; validation passes, so the refusal must come from the missing backend.
fn planar_net<'a>(
    points: &'a [[f64; 3]],
    knots: &'a [f64],
) -> NurbsPatchInput<'a> {
    NurbsPatchInput {
        control_points: points,
        nu: 2,
        nv: 2,
        degree_u: 1,
        degree_v: 1,
        knots_u: knots,
        knots_v: knots,
        weights: None,
    }
}

#[test]
fn occt_shell_rejects_nurbs_without_feature() {
    let kernel = OcctKernel::new();
    let points = [[0.0, 0.0, 0.0], [0.0, 50.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]];
    let knots = [0.0, 0.0, 1.0, 1.0];
    let net = planar_net(&points, &knots);
    let patch_error = kernel
        .nurbs_patch(&net, 4.0, "shell")
        .expect_err("a kernel built without the occt feature must refuse nurbs_patch");
    assert!(
        patch_error.contains("built without occt feature"),
        "the shell refusal must say the feature is absent, got: {patch_error}"
    );
    let solid_error = kernel
        .nurbs_surface_solid(&net, "shell")
        .expect_err("a kernel built without the occt feature must refuse nurbs_surface_solid");
    assert!(
        solid_error.contains("built without occt feature"),
        "the shell refusal must say the feature is absent, got: {solid_error}"
    );
    println!("shell nurbs_patch -> {patch_error}");
    println!("shell nurbs_surface_solid -> {solid_error}");
}
