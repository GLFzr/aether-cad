//! WP-K8: NURBS **control-net input** — `nurbs_patch` / `nurbs_surface_solid`
//! (contract v3.6 D19; register R21 "user-reachable free-form surface input").
//!
//! The three witness tests are the completion criteria:
//!
//! * [`nurbs_patch_volume_matches_reference`] — two independent volume oracles:
//!   1. a **planar** bilinear patch thickened by `thickness_mm` is a wall solid whose volume is
//!      exactly `area * thickness` (and whose surface area is `2*area + perimeter*thickness`);
//!      both are exact geometry, so the assertion is at relative 1e-9 (the residual is OCCT
//!      floating-point quadrature, measured at 0.0 in the bridge's own self-test);
//!   2. a **spherical** control net that is the *exact* rational quadratic representation of the
//!      sphere (`weights = 1` on the "corner" poles of every 90° arc and `sqrt(2)/2` on the arc
//!      mid-poles; see `exact_sphere_net`). Because the representation is exact, the reference
//!      `4/3*pi*r^3` is not an approximation target: the only error is numerical, so the same
//!      relative 1e-9 applies. (The net's control-polygon error is *not* part of this assertion —
//!      a coarse non-rational net would be an approximation and would need a derived error bound;
//!      the exact rational net avoids that discussion entirely.)
//! * [`nurbs_boolean_through_occt`] — two NURBS bodies, and a NURBS body against OCCT's box
//!   primitive (`OcctKernel::create_box`, a closed-form placement, not the analytic kernel),
//!   go through OCCT's B-Rep boolean and return a true solid whose volume matches the closed form
//!   of the intersection (lens of two spheres; half ball cut by a box).
//! * [`invalid_nurbs_input_is_error`] — every malformed control net is an explicit `Err`
//!   (control points < (degree+1)², wrong knot length, unclamped/unsorted knots, non-positive or
//!   wrongly sized weights, non-finite coordinates, non-positive thickness).
//!
//! Plus the honesty checks that make the above meaningful: the exported STEP really carries
//! `B_SPLINE_SURFACE` entities (the body is a true free-form B-Rep, never a faceted or interpolated
//! stand-in), and the analytic-only backend refuses the same requests instead of pretending.

#![cfg(feature = "occt")]

use aether_contracts::{GeometryKernelTrait, NurbsPatchInput};
use aether_kernel::auto_kernel::AutoKernel;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_kernel_occt::OcctKernel;

/// Relative tolerance for "the representation is exact, only numerics remain" assertions.
const REL_EXACT: f64 = 1e-9;
/// A boolean can only move the result boundary by OCCT's shape tolerance (1e-7 mm). The lens of two
/// 10 mm balls has an area of about 4*pi*r^2 = 1257 mm^2, so `|dV| <= A*delta = 1.26e-4 mm^3` ->
/// `1.26e-4 / 1309 = 9.6e-8` relative. The witness asserts 1e-7 (the derived bound) and prints the
/// observed value, which is ~1.6e-9.
const REL_BOOLEAN: f64 = 1e-7;

fn assert_rel(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let relative = (actual - expected).abs() / scale;
    assert!(
        relative <= tolerance,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, relative={relative:.3e} > {tolerance:.1e}"
    );
}

/// A 100 mm x 50 mm planar bilinear patch in the z = 0 plane, `+du x +dv` pointing to `+Z`.
///
/// Control net row-major (`u` outer, `v` inner): `(0,0,0) (0,50,0) (100,0,0) (100,50,0)`.
fn planar_net() -> (Vec<[f64; 3]>, Vec<f64>, Vec<f64>) {
    let points = vec![[0.0, 0.0, 0.0], [0.0, 50.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]];
    let knots_u = vec![0.0, 0.0, 1.0, 1.0];
    let knots_v = vec![0.0, 0.0, 1.0, 1.0];
    (points, knots_u, knots_v)
}

/// The **exact** rational quadratic representation of a sphere of `radius` about the origin.
///
/// * `u` (longitude): 9 poles, 8 spans of 45°, clamped knots `[0,1,2,3,4]` expanded. The poles at
///   even indices sit on the sphere; the "corner" poles between two 90° arcs sit at
///   `radius * sqrt(2)` and carry the weight `sqrt(2)/2` — that is the standard exact rational
///   quadratic quarter-arc construction.
/// * `v` (latitude): 5 poles from the north pole to the south pole through the equator, the exact
///   rational quadratic half-circle (`[1, sqrt(2)/2, 1, sqrt(2)/2, 1]` weights).
///
/// The tensor-product weights are the per-row/per-column products, which is exactly what makes the
/// surface `(r*cos u, r*sin u, z)` with `(r, z)` on the exact half circle: the sphere, not an
/// approximation of it. The first and last `u` columns coincide, so the clamped net is closed.
fn exact_sphere_net(radius: f64) -> (Vec<[f64; 3]>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let root2_over_2 = std::f64::consts::FRAC_1_SQRT_2;
    let weights_u = [
        1.0,
        root2_over_2,
        1.0,
        root2_over_2,
        1.0,
        root2_over_2,
        1.0,
        root2_over_2,
        1.0,
    ];
    let weights_v = [1.0, root2_over_2, 1.0, root2_over_2, 1.0];
    // Exact meridian half-circle control polygon in the (rho, z) plane: north pole -> equator ->
    // south pole. `rho` is the radius of that latitude circle, `z` its height.
    let meridian_rho = [0.0, radius, radius, radius, 0.0];
    let meridian_z = [radius, radius, 0.0, -radius, -radius];
    let mut points = Vec::with_capacity(9 * 5);
    let mut weights = Vec::with_capacity(9 * 5);
    let meridian = meridian_rho.iter().zip(meridian_z.iter());
    for (column, weight_u) in weights_u.iter().enumerate() {
        let theta = 2.0 * std::f64::consts::PI * column as f64 / 8.0;
        let corner_scale = if column % 2 == 0 { 1.0 } else { std::f64::consts::SQRT_2 };
        for ((rho0, z), weight_v) in meridian.clone().zip(weights_v.iter()) {
            let rho = corner_scale * rho0;
            points.push([rho * theta.cos(), rho * theta.sin(), *z]);
            weights.push(weight_u * weight_v);
        }
    }
    let knots_u = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0];
    let knots_v = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0];
    (points, weights, knots_u, knots_v)
}

fn sphere_volume(radius: f64) -> f64 {
    4.0 / 3.0 * std::f64::consts::PI * radius * radius * radius
}
fn sphere_area(radius: f64) -> f64 {
    4.0 * std::f64::consts::PI * radius * radius
}

fn net<'a>(
    control_points: &'a [[f64; 3]],
    nu: usize,
    nv: usize,
    degree_u: usize,
    degree_v: usize,
    knots_u: &'a [f64],
    knots_v: &'a [f64],
    weights: Option<&'a [f64]>,
) -> NurbsPatchInput<'a> {
    NurbsPatchInput {
        control_points,
        nu,
        nv,
        degree_u,
        degree_v,
        knots_u,
        knots_v,
        weights,
    }
}

/// `nurbs_patch_volume_matches_reference` — the required volume witness.
///
/// Case 1: planar patch 100 x 50 thickened by 4 mm -> 20 000 mm^3 exactly, wall area 11 200 mm^2.
/// Case 2: exact rational sphere r = 10 -> 4/3*pi*10^3 mm^3, area 4*pi*10^2 mm^2.
#[test]
fn nurbs_patch_volume_matches_reference() {
    let kernel = OcctKernel::new();

    // ---- Case 1: planar sheet, exact wall volume -------------------------------------------------
    let (points, knots_u, knots_v) = planar_net();
    let planar = net(&points, 2, 2, 1, 1, &knots_u, &knots_v, None);
    let handle = kernel
        .nurbs_patch(&planar, 4.0, "nurbs_planar_patch")
        .expect("planar NURBS patch should build a wall solid");
    let metrics = kernel.solid_metrics(handle).expect("planar NURBS patch metrics");
    assert_rel(
        metrics.volume_mm3,
        100.0 * 50.0 * 4.0,
        REL_EXACT,
        "planar NURBS wall volume",
    );
    assert_rel(
        metrics.surface_area_mm2,
        2.0 * 100.0 * 50.0 + 2.0 * (100.0 + 50.0) * 4.0,
        REL_EXACT,
        "planar NURBS wall surface area",
    );
    println!(
        "planar patch: volume={:.12} (ref 20000), area={:.12} (ref 11200)",
        metrics.volume_mm3, metrics.surface_area_mm2
    );
    // Contract v3.6 D19 #1: the wall grows on the `+du x +dv` side of the patch. For a bilinear net
    // with u along +X and v along +Y that side is +Z, so the material must occupy z in [0, 4] and
    // NOT [-4, 0]: the volume alone cannot tell the two sides apart, but the volume centroid can.
    // (OCCT's `MakeThickSolidBySimple` reports a conservative `Bnd_Box` that bulges past the wall by
    // the thickness — it is not used for this assertion; the centroid is a mass-property integral
    // over the wall itself.)
    let centroid = metrics.centroid_mm;
    assert!(
        (centroid[0] - 50.0).abs() <= 1e-6 && (centroid[1] - 25.0).abs() <= 1e-6,
        "the wall centroid must sit over the patch centre (50, 25) mm, got ({}, {}) mm",
        centroid[0],
        centroid[1]
    );
    assert!(
        (centroid[2] - 2.0).abs() <= 1e-6,
        "the wall must grow on the +du x +dv (+Z) side: the centroid of a 4 mm wall must be at \
         z = +2 mm, got z = {} mm (a wall on the -normal side would give z = -2 mm)",
        centroid[2]
    );

    // The exported body must be a true free-form B-Rep, not a faceted stand-in.
    let step = kernel.write_step(handle).expect("planar NURBS patch STEP export");
    let step_text = String::from_utf8_lossy(&step);
    assert!(
        step_text.contains("B_SPLINE_SURFACE"),
        "the NURBS patch STEP export must carry B_SPLINE_SURFACE entities; got entities: {}",
        step_text.lines().take(3).collect::<Vec<_>>().join(" | ")
    );
    assert!(
        !step_text.contains("FACETED_BREP"),
        "the NURBS patch must not be exported as a faceted B-Rep"
    );

    // ---- Case 2: exact rational sphere, exact enclosed volume -----------------------------------
    let (sphere_points, weights, sphere_knots_u, sphere_knots_v) = exact_sphere_net(10.0);
    let sphere = net(
        &sphere_points,
        9,
        5,
        2,
        2,
        &sphere_knots_u,
        &sphere_knots_v,
        Some(&weights),
    );
    let sphere_handle = kernel
        .nurbs_surface_solid(&sphere, "nurbs_sphere")
        .expect("closed NURBS sphere patch should build the ball");
    let sphere_metrics = kernel.solid_metrics(sphere_handle).expect("NURBS sphere metrics");
    assert_rel(
        sphere_metrics.volume_mm3,
        sphere_volume(10.0),
        REL_EXACT,
        "exact rational NURBS sphere volume",
    );
    assert_rel(
        sphere_metrics.surface_area_mm2,
        sphere_area(10.0),
        REL_EXACT,
        "exact rational NURBS sphere surface area",
    );
    // `Bnd_Box` inherits the face tolerance (~1e-7 mm), so the bbox is asserted on an absolute
    // 1e-6 mm budget rather than at the volume's relative 1e-9.
    for axis in 0..3 {
        let (low, high) = (sphere_metrics.bbox_min_mm[axis], sphere_metrics.bbox_max_mm[axis]);
        assert!(
            (low + 10.0).abs() <= 1e-6 && (high - 10.0).abs() <= 1e-6,
            "NURBS sphere bbox on axis {axis} should be [-10, 10] mm within 1e-6 mm, got [{low}, {high}]"
        );
    }
    println!(
        "exact rational sphere: volume={:.12} (ref {:.12}), area={:.12} (ref {:.12})",
        sphere_metrics.volume_mm3,
        sphere_volume(10.0),
        sphere_metrics.surface_area_mm2,
        sphere_area(10.0)
    );
    let sphere_step = kernel.write_step(sphere_handle).expect("NURBS sphere STEP export");
    let sphere_step_text = String::from_utf8_lossy(&sphere_step);
    assert!(
        sphere_step_text.contains("B_SPLINE_SURFACE"),
        "the NURBS sphere body must export B_SPLINE_SURFACE faces"
    );
    assert!(
        !sphere_step_text.contains("FACETED_BREP"),
        "the NURBS sphere body must not be exported as a faceted B-Rep"
    );

    // The product route (`AutoKernel`, OCCT-authoritative) must agree with the backend directly.
    let router = AutoKernel::new();
    let routed = router
        .nurbs_surface_solid(&sphere, "nurbs_sphere_routed")
        .expect("AutoKernel must route a NURBS patch to OCCT");
    let routed_metrics = router.solid_metrics(routed).expect("routed NURBS sphere metrics");
    assert_rel(
        routed_metrics.volume_mm3,
        sphere_metrics.volume_mm3,
        REL_EXACT,
        "AutoKernel vs OCCT NURBS sphere volume",
    );
}

/// `nurbs_boolean_through_occt` — NURBS-NURBS and NURBS-analytic booleans on true B-Reps.
#[test]
fn nurbs_boolean_through_occt() {
    let kernel = OcctKernel::new();
    let (points, weights, knots_u, knots_v) = exact_sphere_net(10.0);
    let sphere = net(&points, 9, 5, 2, 2, &knots_u, &knots_v, Some(&weights));

    // ---- NURBS x NURBS: two balls of radius 10 whose centres are 10 apart ----------------------
    let ball_a = kernel.nurbs_surface_solid(&sphere, "nurbs_ball_a").expect("ball A");
    let ball_b = kernel.nurbs_surface_solid(&sphere, "nurbs_ball_b").expect("ball B");
    let ball_b = kernel
        .translate_solid(ball_b, [10.0, 0.0, 0.0], "nurbs_ball_b_moved")
        .expect("translate NURBS ball");
    let lens = kernel
        .boolean_op(
            ball_a,
            ball_b,
            aether_contracts::ConstructiveOpKind::BooleanIntersect,
            "nurbs_lens",
        )
        .expect("NURBS-NURBS boolean must run on OCCT");
    let lens_metrics = kernel.solid_metrics(lens).expect("lens metrics");
    // Closed form of the intersection of two balls radius R whose centres are d apart:
    //   V = pi * (4R + d) * (2R - d)^2 / 12,  d = R = 10  ->  pi * 50 * 100 / 12.
    let radius = 10.0_f64;
    let distance = 10.0_f64;
    let lens_reference = std::f64::consts::PI * (4.0 * radius + distance) * (2.0 * radius - distance).powi(2) / 12.0;
    assert_rel(
        lens_metrics.volume_mm3,
        lens_reference,
        REL_BOOLEAN,
        "NURBS-NURBS lens volume",
    );
    println!(
        "NURBS x NURBS lens: volume={:.9} reference={:.9} relative={:.3e}",
        lens_metrics.volume_mm3,
        lens_reference,
        (lens_metrics.volume_mm3 - lens_reference).abs() / lens_reference
    );
    let lens_step = kernel.write_step(lens).expect("lens STEP export");
    let lens_step_text = String::from_utf8_lossy(&lens_step);
    assert!(
        lens_step_text.contains("B_SPLINE_SURFACE"),
        "the boolean result of two NURBS bodies must keep B_SPLINE_SURFACE faces"
    );
    assert!(
        !lens_step_text.contains("FACETED_BREP"),
        "the boolean result of two NURBS bodies must not contain a faceted B-Rep"
    );

    // ---- NURBS x OCCT box primitive: the ball at (10,10,10) cut by a 0..10 mm z-slab is a half ball
    let ball = kernel
        .nurbs_surface_solid(&sphere, "nurbs_ball_half")
        .expect("third NURBS ball");
    let ball = kernel
        .translate_solid(ball, [10.0, 10.0, 10.0], "nurbs_ball_half_moved")
        .expect("translate third NURBS ball");
    let slab = kernel
        .create_box(30.0, 30.0, 10.0, "occt_box_probe")
        .expect("OCCT box primitive");
    let half = kernel
        .boolean_op(
            ball,
            slab,
            aether_contracts::ConstructiveOpKind::BooleanIntersect,
            "nurbs_half_ball",
        )
        .expect("NURBS x OCCT-box boolean must run on OCCT");
    let half_metrics = kernel.solid_metrics(half).expect("half ball metrics");
    assert_rel(
        half_metrics.volume_mm3,
        0.5 * sphere_volume(radius),
        REL_BOOLEAN,
        "NURBS x OCCT-box half-ball volume",
    );
    println!(
        "NURBS x OCCT box half ball: volume={:.9} reference={:.9}",
        half_metrics.volume_mm3,
        0.5 * sphere_volume(radius)
    );
}

/// `invalid_nurbs_input_is_error` — malformed control nets are explicit `Err`, never repaired.
#[test]
fn invalid_nurbs_input_is_error() {
    let kernel = OcctKernel::new();
    let (points, knots_u, knots_v) = planar_net();
    let good = net(&points, 2, 2, 1, 1, &knots_u, &knots_v, None);

    // (1) fewer control points than (degree+1) in a direction: a degree-2 patch with 2 poles.
    let two_by_two = net(&points, 2, 2, 2, 1, &knots_u, &knots_v, None);
    let error = kernel
        .nurbs_patch(&two_by_two, 1.0, "bad")
        .expect_err("2 control points with degree 2 must be refused");
    assert!(
        error.contains("control points") && error.contains("degree"),
        "the refusal must name the control-point/degree mismatch, got: {error}"
    );
    println!("invalid (degree) -> {error}");

    // (2) wrong knot length (one value short of poles + degree + 1).
    let short_u = [0.0, 0.0, 1.0];
    let bad_knots = net(&points, 2, 2, 1, 1, &short_u, &knots_v, None);
    let error = kernel
        .nurbs_patch(&bad_knots, 1.0, "bad")
        .expect_err("a short knot vector must be refused");
    assert!(
        error.contains("knots_u") && error.contains("values"),
        "the refusal must name the knot-vector length rule, got: {error}"
    );
    println!("invalid (knot length) -> {error}");

    // (3) non-monotonic knots.
    let unsorted = [0.0, 1.0, 0.0, 1.0];
    let bad_knots = net(&points, 2, 2, 1, 1, &unsorted, &knots_v, None);
    let error = kernel
        .nurbs_patch(&bad_knots, 1.0, "bad")
        .expect_err("non-monotonic knots must be refused");
    assert!(
        error.contains("non-decreasing"),
        "expected the ordering rule, got: {error}"
    );
    println!("invalid (knot order) -> {error}");

    // (4) unclamped ends (multiplicity 1 instead of degree + 1).
    let unclamped = [0.0, 1.0, 2.0, 3.0];
    let bad_knots = net(&points, 2, 2, 1, 1, &unclamped, &knots_v, None);
    let error = kernel
        .nurbs_patch(&bad_knots, 1.0, "bad")
        .expect_err("an unclamped knot vector must be refused");
    assert!(
        error.contains("clamped"),
        "expected the clamped-form rule, got: {error}"
    );
    println!("invalid (unclamped) -> {error}");

    // (5) zero weight and (6) negative weight.
    for (label, weights) in [
        ("zero", vec![1.0, 1.0, 0.0, 1.0]),
        ("negative", vec![1.0, 1.0, -2.0, 1.0]),
    ] {
        let bad_weights = net(&points, 2, 2, 1, 1, &knots_u, &knots_v, Some(&weights));
        let error = kernel
            .nurbs_patch(&bad_weights, 1.0, "bad")
            .expect_err("a non-positive weight must be refused");
        assert!(
            error.contains("weight") && error.contains("> 0"),
            "the {label} weight refusal must name the positivity rule, got: {error}"
        );
        println!("invalid ({label} weight) -> {error}");
    }

    // (7) weights of the wrong length.
    let short_weights = vec![1.0, 1.0];
    let bad_weights = net(&points, 2, 2, 1, 1, &knots_u, &knots_v, Some(&short_weights));
    let error = kernel
        .nurbs_patch(&bad_weights, 1.0, "bad")
        .expect_err("a short weight vector must be refused");
    assert!(
        error.contains("weights") && error.contains("one value per control point"),
        "expected the weight-count rule, got: {error}"
    );
    println!("invalid (weight count) -> {error}");

    // (8) non-finite control point.
    let mut broken_points = points.clone();
    broken_points[1][2] = f64::NAN;
    let bad_points = net(&broken_points, 2, 2, 1, 1, &knots_u, &knots_v, None);
    let error = kernel
        .nurbs_patch(&bad_points, 1.0, "bad")
        .expect_err("a NaN control point must be refused");
    assert!(
        error.contains("finite"),
        "expected the finite-coordinate rule, got: {error}"
    );
    println!("invalid (NaN point) -> {error}");

    // (9) control-point count disagreeing with nu*nv.
    let too_many = vec![
        [0.0, 0.0, 0.0],
        [0.0, 50.0, 0.0],
        [100.0, 0.0, 0.0],
        [100.0, 50.0, 0.0],
        [1.0, 2.0, 3.0],
    ];
    let bad_net = net(&too_many, 3, 2, 1, 1, &knots_u, &knots_v, None);
    let error = kernel
        .nurbs_patch(&bad_net, 1.0, "bad")
        .expect_err("nu*nv mismatch must be refused");
    assert!(
        error.contains("control points are required"),
        "expected the count rule, got: {error}"
    );
    println!("invalid (nu*nv) -> {error}");

    // (10) non-positive thickness.
    for thickness in [0.0, -2.5] {
        let error = kernel
            .nurbs_patch(&good, thickness, "bad")
            .expect_err("a non-positive thickness must be refused");
        assert!(
            error.contains("thickness"),
            "the thickness refusal must name the parameter, got: {error}"
        );
        println!("invalid (thickness {thickness}) -> {error}");
    }

    // (11) a *non-closed* net cannot be a solid: the open planar net has free boundary edges.
    let error = kernel
        .nurbs_surface_solid(&good, "bad")
        .expect_err("an open patch must not be accepted as a closed solid");
    assert!(
        error.contains("not closed") || error.contains("free edges"),
        "expected the closure refusal, got: {error}"
    );
    println!("invalid (open net as solid) -> {error}");

    // (12) the analytic-only backend refuses instead of approximating.
    let analytic = HybridGeometryKernel::new();
    let error = analytic
        .nurbs_patch(&good, 1.0, "bad")
        .expect_err("the analytic backend must not implement NURBS");
    assert!(
        error.contains("unsupported"),
        "the analytic refusal must say unsupported, got: {error}"
    );
    let error = analytic
        .nurbs_surface_solid(&good, "bad")
        .expect_err("the analytic backend must not implement NURBS solids");
    assert!(
        error.contains("unsupported"),
        "analytic solid refusal must say unsupported, got: {error}"
    );
    println!("analytic backend -> {error}");
}
