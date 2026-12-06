//! WP-D2 P1 guard (review P1 / B1): the **single-part** product evaluation path must reject an
//! assembly module explicitly instead of returning a successful single-part result that silently
//! drops the `part(...)` / `mate(...)` declarations.
//!
//! Context: the parser now accepts top-level `part(...)`/`mate(...)` for the assembly entry
//! (`aether_assembly::assembly::build_assembly`). The legacy single-part path
//! (`/api/evaluate`, MCP `aether_apply_code_patch`, design tables) only evaluates `module.features`;
//! before this guard it returned `Ok` and the assembly declarations vanished — a new LIE, and a
//! regression against the pre-WP-D2 behaviour where the same input was a parse error.
//!
//! These witnesses are red before the guard (the `Ok` branch panics) and green after it.

use std::collections::HashMap;

use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

const PART_MODEL: &str = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
"#;

const MATE_MODEL: &str = r#"
let a = box(dx = 10mm, dy = 10mm, dz = 10mm);
part("A", solid = a);
part("B", solid = a, at = [0mm, 0mm, 40mm]);
mate("A", "B", type = "coincident");
"#;

/// The error of the single-part path must be machine-greppable and point at the assembly entry, so
/// a caller cannot mistake "assembly declarations ignored" for a successful single-part evaluation.
fn assert_assembly_refusal(error: &str, what: &str) {
    let lower = error.to_lowercase();
    assert!(
        lower.contains("assembly"),
        "{what}: the refusal must say that this is an assembly module and name the assembly entry, got: {error}"
    );
    assert!(
        lower.contains("part") || lower.contains("mate"),
        "{what}: the refusal must name the ignored declaration kind(s), got: {error}"
    );
    assert!(
        lower.contains("single-part") || lower.contains("requires the assembly entry"),
        "{what}: the refusal must say that the single-part path requires the assembly entry, got: {error}"
    );
}

#[test]
fn assembly_dsl_on_single_part_path_is_rejected() {
    let kernel = HybridGeometryKernel::new();
    for (model, what) in [
        (PART_MODEL, "part(...) model"),
        (MATE_MODEL, "part(...)+mate(...) model"),
    ] {
        let module = parse_aether_module(model).expect("the assembly DSL must parse");
        match IncrementalDagEvaluator::new().evaluate(&module, &kernel) {
            Ok(report) => panic!(
                "P1 LIE: the single-part evaluation path returned Ok for a {what} \
                 ({} snapshot(s), final_handle={:?}) and silently dropped the assembly declarations; \
                 it must return an explicit Err pointing at the assembly entry",
                report.snapshots.len(),
                report.final_handle
            ),
            Err(error) => assert_assembly_refusal(&error, what),
        }
    }
}

#[test]
fn assembly_dsl_with_overrides_is_rejected_too() {
    let kernel = HybridGeometryKernel::new();
    let module = parse_aether_module(PART_MODEL).expect("the assembly DSL must parse");
    match IncrementalDagEvaluator::new().evaluate_with_overrides(&module, &kernel, &HashMap::new()) {
        Ok(report) => panic!(
            "P1 LIE: evaluate_with_overrides returned Ok for a part(...) model \
             ({} snapshot(s)) and silently dropped the assembly declaration; the override path used by \
             design tables must refuse it as well",
            report.snapshots.len()
        ),
        Err(error) => assert_assembly_refusal(&error, "override path"),
    }
}

/// Control: a plain single-part module is still evaluated normally — the guard must not block the
/// existing product path.
#[test]
fn plain_single_part_model_still_evaluates_on_single_part_path() {
    let module = parse_aether_module("let a = box(dx = 10mm, dy = 10mm, dz = 10mm);").expect("plain model parses");
    assert!(
        module.parts.is_empty() && module.mates.is_empty(),
        "the plain model declares no assembly declarations"
    );
    let kernel = HybridGeometryKernel::new();
    let report = IncrementalDagEvaluator::new()
        .evaluate(&module, &kernel)
        .expect("a plain `let`-only model must keep evaluating on the single-part path");
    assert_eq!(report.snapshots.len(), 1, "the one box step is snapshotted");
    assert!(report.final_handle.is_some(), "the box solid handle is published");
}
