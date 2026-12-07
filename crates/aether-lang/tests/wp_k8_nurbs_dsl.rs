//! WP-K8: DSL exposure of NURBS control-net input (contract v3.6 D19).
//!
//! Register R21 asks for a **user-reachable** free-form surface expression, so the control net is a
//! first-class language argument: `points = [[x, y, z], ...]` (a list of 3-vectors), flat
//! `knots_u` / `knots_v` / `weights` lists, and the integer shape `nu` / `nv` / `degree_u` /
//! `degree_v`. `nurbs_patch` thickens an open net into a wall solid, `nurbs_surface` builds the
//! solid enclosed by a closed net.
//!
//! The OCCT product route (`AutoKernel`) is the only backend that can build these bodies, so the
//! whole file is behind the `occt` feature. The analytic-only backend refuses the same source
//! instead of approximating it.

#![cfg(feature = "occt")]

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::auto_kernel::AutoKernel;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::{EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::parse_aether_module;

/// Relative tolerance: both nets below are exact (planar bilinear / exact rational sphere), so the
/// residual is OCCT's floating-point quadrature only.
const REL: f64 = 1e-9;

fn assert_rel(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let relative = (actual - expected).abs() / scale;
    assert!(
        relative <= tolerance,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, relative={relative:.3e} > {tolerance:.1e}"
    );
}

fn evaluate(source: &str) -> (AutoKernel, EvaluationReport) {
    let ast = parse_aether_module(source).expect("the source must parse");
    let kernel = AutoKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect("the source must evaluate");
    (kernel, report)
}

fn final_volume_mm3(kernel: &AutoKernel, report: &EvaluationReport) -> f64 {
    let handle = report.final_handle.expect("the pipeline must emit a final solid");
    kernel.solid_metrics(handle).expect("solid metrics").volume_mm3
}

/// Renders the exact rational quadratic sphere control net (radius `radius`) as DSL source.
///
/// This is the same net the kernel-level witness uses: 9 x 5 poles, 4 x 2 spans, corner weights
/// `sqrt(2)/2` — the *exact* rational representation of the sphere (see contract v3.6 D19.2).
fn exact_sphere_dsl(radius: f64, variable: &str) -> String {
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
    let meridian_rho = [0.0, radius, radius, radius, 0.0];
    let meridian_z = [radius, radius, 0.0, -radius, -radius];
    let mut points = Vec::new();
    let mut weights = Vec::new();
    let meridian = meridian_rho.iter().zip(meridian_z.iter());
    for (column, weight_u) in weights_u.iter().enumerate() {
        let theta = 2.0 * std::f64::consts::PI * column as f64 / 8.0;
        let corner_scale = if column % 2 == 0 { 1.0 } else { std::f64::consts::SQRT_2 };
        for ((rho0, z), weight_v) in meridian.clone().zip(weights_v.iter()) {
            let rho = corner_scale * rho0;
            points.push(format!(
                "[{:.17}, {:.17}, {:.17}]",
                rho * theta.cos(),
                rho * theta.sin(),
                z
            ));
            weights.push(format!("{:.17}", weight_u * weight_v));
        }
    }
    format!(
        "let {variable} = nurbs_surface(points = [{}], nu = 9, nv = 5, degree_u = 2, degree_v = 2, \
         knots_u = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0], \
         knots_v = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0], weights = [{}]);",
        points.join(", "),
        weights.join(", ")
    )
}

/// `nurbs_patch` is reachable from the DSL: a 100 x 50 planar net thickened by 4 mm.
#[test]
fn dsl_exposes_nurbs_patch() {
    let source = "let sheet = nurbs_patch(\
        points = [[0.0, 0.0, 0.0], [0.0, 50.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]], \
        nu = 2, nv = 2, degree_u = 1, degree_v = 1, thickness = 4.0);";
    let (kernel, report) = evaluate(source);
    let volume = final_volume_mm3(&kernel, &report);
    assert_rel(volume, 100.0 * 50.0 * 4.0, REL, "DSL nurbs_patch volume");
    let handle = report.final_handle.expect("patch handle");
    let snapshot = kernel
        .export_snapshot(
            handle,
            0,
            "sheet",
            ConstructiveOpKind::NurbsPatch,
            aether_contracts::SourceSpanContract::default(),
        )
        .expect("nurbs patch snapshot");
    assert_eq!(snapshot.op_kind, ConstructiveOpKind::NurbsPatch);
}

/// `nurbs_surface` is reachable from the DSL: the exact rational sphere net encloses 4/3*pi*r^3.
#[test]
fn dsl_exposes_nurbs_surface() {
    let source = exact_sphere_dsl(10.0, "ball");
    let (kernel, report) = evaluate(&source);
    let volume = final_volume_mm3(&kernel, &report);
    assert_rel(
        volume,
        4.0 / 3.0 * std::f64::consts::PI * 1000.0,
        REL,
        "DSL nurbs_surface exact rational sphere volume",
    );
    let handle = report.final_handle.expect("sphere handle");
    let snapshot = kernel
        .export_snapshot(
            handle,
            0,
            "ball",
            ConstructiveOpKind::NurbsSurface,
            aether_contracts::SourceSpanContract::default(),
        )
        .expect("nurbs surface snapshot");
    assert_eq!(snapshot.op_kind, ConstructiveOpKind::NurbsSurface);
}

/// Malformed nets are evaluation errors, and the analytic-only kernel refuses the very same source.
#[test]
fn dsl_rejects_invalid_nurbs_net() {
    // One knot too few: the kernel's expanded-knot length rule surfaces as an evaluation error.
    let bad_knots = "let sheet = nurbs_patch(\
        points = [[0.0, 0.0, 0.0], [0.0, 50.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]], \
        nu = 2, nv = 2, degree_u = 1, degree_v = 1, knots_u = [0.0, 0.0, 1.0], thickness = 4.0);";
    let ast = parse_aether_module(bad_knots).expect("the source must parse");
    let kernel = AutoKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let error = evaluator
        .evaluate(&ast, &kernel)
        .expect_err("a short knot vector must fail the evaluation");
    assert!(
        error.contains("knots_u"),
        "the evaluation error must name the knot vector, got: {error}"
    );
    println!("DSL invalid knots -> {error}");

    // Non-positive thickness.
    let bad_thickness = "let sheet = nurbs_patch(\
        points = [[0.0, 0.0, 0.0], [0.0, 50.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]], \
        nu = 2, nv = 2, degree_u = 1, degree_v = 1, thickness = 0.0);";
    let ast = parse_aether_module(bad_thickness).expect("the source must parse");
    let error = evaluator
        .evaluate(&ast, &kernel)
        .expect_err("a zero thickness must fail the evaluation");
    assert!(
        error.contains("thickness"),
        "the evaluation error must name the thickness, got: {error}"
    );
    println!("DSL invalid thickness -> {error}");

    // The analytic-only backend must refuse the reachable source instead of approximating.
    let good = "let sheet = nurbs_patch(\
        points = [[0.0, 0.0, 0.0], [0.0, 50.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]], \
        nu = 2, nv = 2, degree_u = 1, degree_v = 1, thickness = 4.0);";
    let ast = parse_aether_module(good).expect("the source must parse");
    let analytic = HybridGeometryKernel::new();
    let mut analytic_evaluator = IncrementalDagEvaluator::new();
    let error = analytic_evaluator
        .evaluate(&ast, &analytic)
        .expect_err("the analytic backend must refuse the NURBS patch");
    assert!(
        error.contains("unsupported"),
        "the analytic refusal must say unsupported, got: {error}"
    );
    println!("DSL analytic refusal -> {error}");
}

/// The Gate-S draft model `nurbs_boolean_lens.aether` composes two NURBS bodies through the DSL
/// transform and boolean operators: two exact rational balls 10 mm apart intersect to the
/// closed-form lens volume. This keeps the draft case honest: if the composition broke, the draft
/// model would silently stop exercising the boolean.
#[test]
fn dsl_nurbs_boolean_composition() {
    let a = exact_sphere_dsl(10.0, "ball_a");
    let source = format!(
        "{a}\nlet ball_b = translate(base = ball_a, dx = 10.0mm);\n\
         let lens = boolean_intersect(base = ball_a, tool = ball_b);"
    );
    let (kernel, report) = evaluate(&source);
    let volume = final_volume_mm3(&kernel, &report);
    // pi*(4r+d)*(2r-d)^2/12 with r = d = 10.
    let reference = std::f64::consts::PI * 50.0 * 100.0 / 12.0;
    assert_rel(volume, reference, 1e-7, "DSL NURBS boolean lens volume");
    println!("DSL NURBS boolean lens: volume={volume:.9} reference={reference:.9}");
}
