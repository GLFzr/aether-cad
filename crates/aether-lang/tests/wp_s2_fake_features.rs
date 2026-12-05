//! WP-S2 — register S10: a DSL operation that is declared in the grammar but **not implemented** must
//! be an explicit error.
//!
//! Before WP-S2 the evaluator had a catch-all "fake feature" arm: `route_tube_ybc`, `unfold_dxf` and
//! `export_stp` returned the *input solid unchanged* and reported success, and `sheetmetal_flange`
//! silently returned a plain box. A script using any of them looked like a successful, unchanged model —
//! exactly the "returns success but the result is wrong" class that V3 §0.3 makes a hard fail.

use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

/// Evaluate one module against a fresh analytic kernel; returns the evaluator error text.
fn evaluate(src: &str) -> Result<(), String> {
    let ast = parse_aether_module(src)
        .unwrap_or_else(|diagnostic| panic!("the fixture must parse; diagnostic: {diagnostic:?}\nsource:\n{src}"));
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator.evaluate(&ast, &kernel).map(|_report| ())
}

#[test]
fn fake_feature_is_rejected() {
    // Every fixture is the *smallest script that used to "succeed"* for that operation.
    let cases: [(&str, &str); 4] = [
        (
            "route_tube_ybc",
            "let body = box(dx = 40.0mm, dy = 30.0mm, dz = 10.0mm)\n    |> route_tube_ybc();",
        ),
        (
            "unfold_dxf",
            "let body = box(dx = 40.0mm, dy = 30.0mm, dz = 10.0mm)\n    |> unfold_dxf();",
        ),
        (
            "export_stp",
            "let body = box(dx = 40.0mm, dy = 30.0mm, dz = 10.0mm)\n    |> export_stp();",
        ),
        (
            "sheetmetal_flange",
            "let flange = sheetmetal_flange(length = 120.0mm, width = 80.0mm, thickness = 2.0mm);",
        ),
    ];

    let mut failures: Vec<String> = Vec::new();
    for (op_name, source) in cases {
        let error = match evaluate(source) {
            Ok(()) => {
                failures.push(format!(
                    "{op_name}: the evaluator reported success for an unimplemented operation (register S10)"
                ));
                continue;
            }
            Err(error) => error,
        };
        if !error.contains(op_name) {
            failures.push(format!("{op_name}: the error must name the operation, got: {error}"));
        }
        if !(error.contains("NOT IMPLEMENTED")
            || error.to_lowercase().contains("not implemented")
            || error.to_lowercase().contains("unsupported"))
        {
            failures.push(format!(
                "{op_name}: the error must say the feature is not implemented, got: {error}"
            ));
        }
        if !error.contains("Suggestion") {
            failures.push(format!(
                "{op_name}: an explicit refusal must suggest a working alternative, got: {error}"
            ));
        }
        println!("S10 {op_name} -> Err: {error}");
    }

    assert!(failures.is_empty(), "register S10 violations:\n{}", failures.join("\n"));

    // Non-regression: a real modelling operation with the same shape must still evaluate.
    evaluate(
        "let body = box(dx = 40.0mm, dy = 30.0mm, dz = 10.0mm)\n    |> chamfer(target = edges(convex), distance = 1.0mm);",
    )
    .expect("a real feature (chamfer on all 12 convex edges) must keep working");
}
