//! WP-K6 (M11 subset): contract v3.2 surface — `ConstructiveOpKind::Transform` and the kernel
//! guards that the DSL grammar cannot express (NaN / infinite arguments, zero-length axis).
//!
//! This file is intentionally separate from `wp_k6_transforms.rs`: the criterion tests there must
//! be runnable (and red) on the **pre-implementation** commit without the contract symbols, which
//! is what `docs/evidence/waves/WP-K6/proven_red.json` records.

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

const BOX_VOLUME_MM3: f64 = 100.0 * 80.0 * 50.0;

fn assert_rel(actual: f64, expected: f64, tol: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let rel = (actual - expected).abs() / scale;
    assert!(
        rel <= tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, rel={rel:.3e} > {tol:.1e}"
    );
}

/// All three transform operators must be classified as `ConstructiveOpKind::Transform` (contract
/// v3.2) and keep their DSL operator name as the step's feature name.
#[test]
fn transform_steps_are_classified_as_transform() {
    let cases = [
        ("translate", "|> translate(dx = 1.0mm, dy = 2.0mm, dz = 3.0mm)"),
        ("rotate", "|> rotate(axis = \"x\", angle = 45deg)"),
        ("scale", "|> scale(factor = 1.5)"),
    ];
    for (name, step) in cases {
        let source = format!("let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    {step};\n");
        let ast = parse_aether_module(&source).expect("source parses");
        let kernel = HybridGeometryKernel::new();
        let mut evaluator = IncrementalDagEvaluator::new();
        let report = evaluator.evaluate(&ast, &kernel).expect("source evaluates");
        assert_eq!(report.snapshots.len(), 2, "box + {name} must produce two snapshots");
        let last = report.snapshots.last().expect("at least one step");
        assert_eq!(
            last.op_kind,
            ConstructiveOpKind::Transform,
            "the `{name}` step must be classified as ConstructiveOpKind::Transform"
        );
        assert_eq!(last.feature_name, name, "the step must keep the DSL operator name");
    }
}

/// Kernel-level guards: NaN / infinite arguments must be `Err`, never NaN geometry. These call the
/// trait directly because the DSL grammar cannot spell NaN.
#[test]
fn non_finite_kernel_arguments_are_errors() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");

    let nan_delta = kernel
        .translate_solid(handle, [f64::NAN, 0.0, 0.0], "translate-nan")
        .expect_err("a NaN translation delta must be refused");
    assert!(nan_delta.to_lowercase().contains("finite"), "got: {nan_delta}");

    let nan_angle = kernel
        .rotate_solid(handle, [0.0, 0.0, 1.0], f64::NAN, "rotate-nan")
        .expect_err("a NaN rotation angle must be refused");
    assert!(nan_angle.to_lowercase().contains("finite"), "got: {nan_angle}");

    let zero_axis = kernel
        .rotate_solid(handle, [0.0, 0.0, 0.0], 90.0, "rotate-zero-axis")
        .expect_err("a zero-length rotation axis must be refused");
    assert!(zero_axis.to_lowercase().contains("axis"), "got: {zero_axis}");

    let nan_factor = kernel
        .scale_solid(handle, f64::NAN, "scale-nan")
        .expect_err("a NaN scale factor must be refused");
    assert!(nan_factor.to_lowercase().contains("factor"), "got: {nan_factor}");

    // The base handle is untouched by all refused calls.
    let metrics = kernel.solid_metrics(handle).expect("base metrics");
    assert_rel(
        metrics.volume_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "the base solid must be unchanged",
    );
}
