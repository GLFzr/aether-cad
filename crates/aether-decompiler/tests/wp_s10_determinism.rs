//! WP-S10 — deterministic decompiler output.
//!
//! The AAG recogniser used to walk `HashMap`s directly, so the recognised feature order (and the
//! emitted `.aether` DSL, including which duplicate `hole_diam_1` declaration won) changed with the
//! per-process hash seed. That made the silent-overwrite rebuild volume fluctuate between
//! `718,036.47 mm^3` and `722,196.91 mm^3`. Recognition now walks sorted keys; this test pins the
//! byte-identical output across repeated runs and the resulting stable rebuild volume.

use aether_contracts::ConstructiveStepSnapshot;
use aether_decompiler::aag::AttributedAdjacencyGraph;
use aether_decompiler::codegen::generate_aether_dsl;
use aether_decompiler::recognizer::FeatureRecognizer;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

/// Stable rebuild volume of the audited bracket decompilation after the deterministic ordering
/// fix, on the post-WP-S3 merged kernel (the convexity fix makes the bracket's closed pocket
/// recognisable, so the emitted DSL additionally subtracts the 60x40x10 mm pocket tool).
///
/// History: on the pre-WP-S3 kernel the same model fluctuated between 718,036.47 and
/// 722,196.91 mm^3 run-to-run (HashMap iteration order picked which duplicate `hole_diam_1`
/// declaration won) and the pocket was not recognised at all; both changes are recorded in
/// docs/evidence/baseline_changes/ledger.jsonl (WP-S10 entries).
const STABLE_BRACKET_REBUILD_VOLUME_MM3: f64 = 694_036.466_879;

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

/// Full decompile path (AAG build + recognition + codegen) for one snapshot.
fn decompile(snapshot: &ConstructiveStepSnapshot, part_name: &str) -> String {
    let mut aag = AttributedAdjacencyGraph::from_contracts(&snapshot.faces, &snapshot.edges);
    let features = FeatureRecognizer::recognize_features(&mut aag);
    generate_aether_dsl(part_name, &features)
}

#[test]
fn decompiler_output_is_byte_identical_across_runs() {
    let snapshot = evaluate_source(include_str!(
        "../../../docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether"
    ));

    let runs: Vec<String> = (0..3).map(|_| decompile(&snapshot, "bracket")).collect();
    assert_eq!(
        runs[0], runs[1],
        "repeated recognition of the same snapshot must emit the same DSL bytes"
    );
    assert_eq!(
        runs[0], runs[2],
        "repeated recognition of the same snapshot must emit the same DSL bytes"
    );

    // The audited N8 duplicate is still present and now stable: exactly two `hole_diam_1` params.
    assert_eq!(
        runs[0].matches("param hole_diam_1 =").count(),
        2,
        "the deterministic ordering must not silently drop the duplicate evidence"
    );

    // Before the ordering fix this volume flipped between two values across processes (on the
    // pre-merge kernel: 718,036.47 / 722,196.91 mm^3). Sorted key order makes the same duplicate
    // declaration win every time, so the silent-overwrite rebuild volume is a stable pinned value.
    let rebuild_volume = reconstruct_volume(&runs[0]).expect("the emitted DSL still evaluates");
    println!(
        "deterministic bracket rebuild volume = {rebuild_volume:.6} mm^3 (source {:.6} mm^3, error {:+.4}%)",
        snapshot.volume_after_mm3,
        (rebuild_volume - snapshot.volume_after_mm3) / snapshot.volume_after_mm3 * 100.0
    );
    assert!(
        (rebuild_volume - STABLE_BRACKET_REBUILD_VOLUME_MM3).abs() < 0.01,
        "the duplicate-overwrite rebuild volume must be the pinned stable value {}, got {rebuild_volume:.6}",
        STABLE_BRACKET_REBUILD_VOLUME_MM3
    );
}
