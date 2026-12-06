//! WP-K7: DSL exposure of the closed analytic surface primitives (contract v3.5 D18).
//!
//! `sphere(radius)`, `cone(r1, r2, height)` and `torus(major_radius, minor_radius)` are user
//! reachable language primitives (register R21: "user-reachable surface expression"), and their
//! placement arguments (`center` / `axis`) are honoured. Illegal parameters are surfaced as an
//! evaluation error naming the offending argument instead of building a degenerate body.

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::{EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::parse_aether_module;

const REL: f64 = 1e-6;

fn assert_rel(actual: f64, expected: f64, tol: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let rel = (actual - expected).abs() / scale;
    assert!(
        rel <= tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, rel={rel:.3e} > {tol:.1e}"
    );
}

fn evaluate(source: &str) -> (HybridGeometryKernel, EvaluationReport) {
    let ast = parse_aether_module(source).expect("the source must parse");
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect("the source must evaluate");
    (kernel, report)
}

fn final_volume_mm3(kernel: &HybridGeometryKernel, report: &EvaluationReport) -> f64 {
    let handle = report.final_handle.expect("the pipeline must emit a final solid");
    kernel.solid_metrics(handle).expect("solid metrics").volume_mm3
}

#[test]
fn dsl_exposes_sphere_cone_torus() {
    // sphere
    let (kernel, report) = evaluate("let ball = sphere(radius = 30.0mm);");
    let volume = final_volume_mm3(&kernel, &report);
    assert_rel(
        volume,
        4.0 / 3.0 * std::f64::consts::PI * 27000.0,
        REL,
        "DSL sphere(radius = 30mm) volume",
    );
    let handle = report.final_handle.expect("sphere handle");
    let snapshot = kernel
        .export_snapshot(
            handle,
            0,
            "ball",
            aether_contracts::ConstructiveOpKind::SurfacePrimitive,
            aether_contracts::SourceSpanContract::default(),
        )
        .expect("sphere snapshot");
    assert_eq!(snapshot.op_kind, aether_contracts::ConstructiveOpKind::SurfacePrimitive);

    // cone (frustum, translated off the origin)
    let (kernel, report) =
        evaluate("let funnel = cone(r1 = 20.0mm, r2 = 12.0mm, height = 50.0mm, center = [10.0mm, -20.0mm, 30.0mm]);");
    let volume = final_volume_mm3(&kernel, &report);
    assert_rel(
        volume,
        std::f64::consts::PI * 50.0 * (400.0 + 240.0 + 144.0) / 3.0,
        REL,
        "DSL cone(r1=20, r2=12, h=50) volume",
    );

    // torus
    let (kernel, report) = evaluate("let ring = torus(major_radius = 40.0mm, minor_radius = 10.0mm);");
    let volume = final_volume_mm3(&kernel, &report);
    assert_rel(
        volume,
        2.0 * std::f64::consts::PI * std::f64::consts::PI * 40.0 * 100.0,
        REL,
        "DSL torus(R=40, r=10) volume",
    );
}

#[test]
fn dsl_rejects_illegal_surface_primitive_parameters() {
    let cases = [
        ("let bad = sphere(radius = -10.0mm);", "radius"),
        ("let bad = sphere(radius = 0.0mm);", "radius"),
        ("let bad = cone(r1 = 0.0mm, r2 = 5.0mm, height = 10.0mm);", "r1"),
        ("let bad = cone(r1 = 5.0mm, r2 = -1.0mm, height = 10.0mm);", "r2"),
        ("let bad = cone(r1 = 5.0mm, r2 = 5.0mm, height = 0.0mm);", "height"),
        (
            "let bad = torus(major_radius = 10.0mm, minor_radius = 10.0mm);",
            "minor_radius",
        ),
    ];
    for (source, expected_argument) in cases {
        let ast = parse_aether_module(source).expect("the source must parse");
        let kernel = HybridGeometryKernel::new();
        let mut evaluator = IncrementalDagEvaluator::new();
        let error = evaluator
            .evaluate(&ast, &kernel)
            .expect_err(&format!("{source} must be refused"));
        assert!(
            error.contains(expected_argument),
            "the refusal for `{source}` must name `{expected_argument}`, got: {error}"
        );
    }
}
