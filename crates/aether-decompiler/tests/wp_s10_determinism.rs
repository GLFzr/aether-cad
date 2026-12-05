//! WP-S10 — deterministic decompiler output.
//!
//! The AAG recogniser used to walk `HashMap`s directly, so the recognised feature order (and the
//! emitted `.aether` DSL) changed with the per-process hash seed. Recognition now walks sorted
//! keys, so the same snapshot always produces the same result.
//!
//! Merge interaction with WP-S6: the evaluator now *rejects* duplicate parameter names
//! ("Duplicate parameter 'hole_diam_1': parameter names must be unique"), so a model whose
//! generated parameter names collide is not emitted as a DSL at all — the checked decompiler
//! returns `DuplicateParameter` deterministically. Determinism is therefore pinned twice:
//!
//! * the colliding bracket model produces an identical refusal on every run (no DSL, so no
//!   rebuild volume exists any more — the old `STABLE_BRACKET_REBUILD_VOLUME_MM3` pin was retired
//!   when WP-S6 made duplicate parameters an evaluator error; see
//!   `docs/evidence/baseline_changes/ledger.jsonl`);
//! * a unique-parameter model (the s01b shaft) produces byte-identical DSL that really
//!   re-evaluates to a stable measured volume.

use aether_contracts::ConstructiveStepSnapshot;
use aether_decompiler::aag::AttributedAdjacencyGraph;
use aether_decompiler::codegen::{generate_aether_dsl, try_generate_aether_dsl};
use aether_decompiler::honesty::DecompileError;
use aether_decompiler::recognizer::FeatureRecognizer;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

/// Stable rebuild volume of the s01b shaft decompilation on the merged kernel (unique generated
/// parameter names; the keyway is recognised as a pocket and emitted as a supported subtract tool).
const STABLE_SHAFT_REBUILD_VOLUME_MM3: f64 = 183_092.389831;

fn evaluate_source(source: &str) -> ConstructiveStepSnapshot {
    let ast = parse_aether_module(source).expect("model parses");
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect("model evaluates");
    report.snapshots.into_iter().last().expect("model produced a snapshot")
}

fn reconstruct_volume(dsl: &str) -> Result<f64, String> {
    let ast = parse_aether_module(dsl).map_err(|error| format!("decompiled DSL does not parse: {error}"))?;
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator
        .evaluate(&ast, &kernel)
        .map_err(|error| format!("decompiled DSL does not evaluate: {error}"))?;
    report
        .snapshots
        .last()
        .map(|snapshot| snapshot.volume_after_mm3)
        .ok_or_else(|| "decompiled DSL evaluated to no solid".to_string())
}

/// Recognition + checked codegen for one snapshot (the full deterministic decompile path).
fn checked_decompile(snapshot: &ConstructiveStepSnapshot, part_name: &str) -> Result<String, DecompileError> {
    let mut aag = AttributedAdjacencyGraph::from_contracts(&snapshot.faces, &snapshot.edges);
    let features = FeatureRecognizer::recognize_features(&mut aag);
    try_generate_aether_dsl(part_name, &features)
}

#[test]
fn decompiler_output_is_byte_identical_across_runs() {
    // (a) The colliding bracket model: with WP-S6 the evaluator requires unique parameter names, so
    // the checked decompiler must refuse instead of emitting an invalid module — and the refusal
    // itself must be deterministic.
    let bracket = evaluate_source(include_str!(
        "../../../docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether"
    ));
    let refusals: Vec<DecompileError> = (0..3)
        .map(|_| {
            checked_decompile(&bracket, "bracket")
                .expect_err("the duplicate-parameter bracket must not be emitted as a DSL")
        })
        .collect();
    assert_eq!(
        refusals[0], refusals[1],
        "the duplicate-parameter refusal must be identical on repeated runs"
    );
    assert_eq!(
        refusals[0], refusals[2],
        "the duplicate-parameter refusal must be identical on repeated runs"
    );
    match &refusals[0] {
        DecompileError::DuplicateParameter { name, occurrences } => {
            assert_eq!(name, "hole_diam_1", "the colliding parameter must be reported verbatim");
            assert_eq!(*occurrences, 2);
        }
        other => panic!("expected a duplicate-parameter refusal, got {other:?}"),
    }

    // The unchecked legacy entry point still emits the colliding module, but the strict evaluator
    // rejects it exactly as WP-S6 requires: this is why the checked path refuses it.
    let mut aag = AttributedAdjacencyGraph::from_contracts(&bracket.faces, &bracket.edges);
    let bracket_features = FeatureRecognizer::recognize_features(&mut aag);
    let legacy_dsl = generate_aether_dsl("bracket", &bracket_features);
    let legacy_error = reconstruct_volume(&legacy_dsl)
        .expect_err("the strict evaluator must reject duplicate parameter names in the legacy DSL");
    assert!(
        legacy_error.contains("Duplicate parameter 'hole_diam_1'"),
        "the evaluator must reject the legacy duplicate declaration, got: {legacy_error}"
    );

    // (b) A unique-parameter model: three runs must be byte-identical *and* really evaluable.
    let shaft = evaluate_source(include_str!(
        "../../../docs/evidence/deep_test/models/s01b_shaft_ref.aether"
    ));
    let dsls: Vec<String> = (0..3)
        .map(|_| checked_decompile(&shaft, "shaft").expect("the shaft has unique generated parameter names"))
        .collect();
    assert_eq!(
        dsls[0], dsls[1],
        "repeated recognition of the same snapshot must emit the same DSL bytes"
    );
    assert_eq!(
        dsls[0], dsls[2],
        "repeated recognition of the same snapshot must emit the same DSL bytes"
    );
    let volumes: Vec<f64> = dsls
        .iter()
        .map(|dsl| reconstruct_volume(dsl).expect("the emitted DSL must stay evaluable"))
        .collect();
    assert_eq!(volumes[0], volumes[1], "the re-evaluated volume must be deterministic");
    assert_eq!(volumes[0], volumes[2], "the re-evaluated volume must be deterministic");
    println!(
        "deterministic shaft rebuild volume = {:.6} mm^3 (source {:.6} mm^3, error {:+.4}%)",
        volumes[0],
        shaft.volume_after_mm3,
        (volumes[0] - shaft.volume_after_mm3) / shaft.volume_after_mm3 * 100.0
    );
    assert!(
        (volumes[0] - STABLE_SHAFT_REBUILD_VOLUME_MM3).abs() < 0.01,
        "the deterministic rebuild volume must be the pinned value {}, got {:.6}",
        STABLE_SHAFT_REBUILD_VOLUME_MM3,
        volumes[0]
    );
}
