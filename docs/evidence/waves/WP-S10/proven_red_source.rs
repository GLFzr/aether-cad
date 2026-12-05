//! TEMPORARY proven-red reproduction harness for WP-S10 (A09).
//!
//! This file is intentionally written against the **unfixed** public surface only
//! (`AttributedAdjacencyGraph`, `FeatureRecognizer`, `generate_aether_dsl`, plus the
//! `aether-lang` evaluator to measure the reconstruction). It must pass on the baseline
//! commit `0f8e5cc` and thereby *demonstrate* that the decompiler silently reports success
//! for a lossy reconstruction and silently emits duplicate parameter names.
//!
//! It is deleted before the WP-S10 commit; the raw run log is kept in
//! `docs/evidence/waves/WP-S10/proven_red_behavior_output.txt` and this source is copied to
//! `docs/evidence/waves/WP-S10/proven_red_source.rs`.

use aether_contracts::ConstructiveStepSnapshot;
use aether_decompiler::aag::AttributedAdjacencyGraph;
use aether_decompiler::codegen::generate_aether_dsl;
use aether_decompiler::recognizer::FeatureRecognizer;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

fn evaluate_source(source: &str) -> ConstructiveStepSnapshot {
    let ast = parse_aether_module(source).expect("diagnostic model parses");
    let kernel = HybridGeometryKernel::new();
    let mut eval = IncrementalDagEvaluator::new();
    let report = eval.evaluate(&ast, &kernel).expect("diagnostic model evaluates");
    report.snapshots.into_iter().last().expect("model produced a snapshot")
}

fn reconstruct_volume(dsl: &str) -> Result<f64, String> {
    let ast = parse_aether_module(dsl).map_err(|e| format!("decompiled DSL does not parse: {e}"))?;
    let kernel = HybridGeometryKernel::new();
    let mut eval = IncrementalDagEvaluator::new();
    let report = eval.evaluate(&ast, &kernel).map_err(|e| format!("decompiled DSL does not evaluate: {e}"))?;
    report
        .snapshots
        .last()
        .map(|s| s.volume_after_mm3)
        .ok_or_else(|| "decompiled DSL evaluated to no solid".to_string())
}

fn decompile(snapshot: &ConstructiveStepSnapshot, part_name: &str) -> (String, Vec<String>) {
    let mut aag = AttributedAdjacencyGraph::from_contracts(&snapshot.faces, &snapshot.edges);
    let features = FeatureRecognizer::recognize_features(&mut aag);
    let kinds: Vec<String> = features.iter().map(|f| format!("{f:?}").chars().take(48).collect()).collect();
    let dsl = generate_aether_dsl(part_name, &features);
    (dsl, kinds)
}

/// Extract declared parameter names from emitted DSL (`param <name> = ...;`).
fn declared_param_names(dsl: &str) -> Vec<String> {
    dsl.lines()
        .filter_map(|l| l.trim().strip_prefix("param "))
        .filter_map(|rest| rest.split('=').next())
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn defect_a_shaft_reconstruction_error_exceeds_0p1_percent_and_is_unmarked() {
    let snapshot = evaluate_source(include_str!(
        "../../../docs/evidence/deep_test/models/s01b_shaft_ref.aether"
    ));
    let (dsl, kinds) = decompile(&snapshot, "shaft");
    let reconstructed = reconstruct_volume(&dsl).expect("decompiled shaft DSL evaluates");
    let source_volume = snapshot.volume_after_mm3;
    let error_mm3 = reconstructed - source_volume;
    let error_pct = error_mm3 / source_volume * 100.0;

    println!("[defect A] shaft (s01b exact-volume reference) features = {kinds:?}");
    println!(
        "[defect A] source volume = {source_volume:.3} mm^3, reconstructed volume = {reconstructed:.3} mm^3, \
         error = {error_mm3:+.3} mm^3 ({error_pct:+.4}%)"
    );
    println!(
        "[defect A] legacy result surface = `generate_aether_dsl -> String`; no `lossy` flag and no \
         `volume_error_mm3` / `volume_error_percent` fields exist, so the caller is told 'Recognised N \
         feature(s) ... emitted .aether DSL' (MCP success text) for a {error_pct:+.2}% wrong solid"
    );

    assert!(
        error_pct.abs() > 0.1,
        "the audit (DEEP_TEST N8) expects a >0.1% shaft reconstruction error, measured {error_pct:+.4}%"
    );
    assert!(
        error_pct > 0.0,
        "expected the decompiled shaft to be larger than the source solid, measured {error_pct:+.4}%"
    );
}

#[test]
fn defect_b_bracket_emits_duplicate_parameter_names_silently() {
    let snapshot = evaluate_source(include_str!(
        "../../../docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether"
    ));
    let (dsl, kinds) = decompile(&snapshot, "bracket");
    let names = declared_param_names(&dsl);
    let mut duplicates: Vec<(String, usize)> = Vec::new();
    for (idx, name) in names.iter().enumerate() {
        if names[..idx].contains(name) {
            if let Some(entry) = duplicates.iter_mut().find(|(n, _)| n == name) {
                entry.1 += 1;
            } else {
                duplicates.push((name.clone(), 2));
            }
        }
    }

    println!("[defect B] bracket features = {kinds:?}");
    println!("[defect B] declared parameter names ({} declarations) = {names:?}", names.len());
    println!("[defect B] duplicate parameter names = {duplicates:?}");
    println!(
        "[defect B] `generate_aether_dsl` returned Ok (a plain String) with duplicates present; the \
         evaluator's parameter `HashMap::insert` silently keeps the last declaration, i.e. the earlier \
         {duplicates:?} declaration is silently overwritten"
    );

    assert!(
        !duplicates.is_empty(),
        "the audit (DEEP_TEST N8) expects the bracket decompile to contain duplicate parameter names"
    );
    assert!(
        duplicates.iter().any(|(n, c)| n.contains("hole_diam") && *c >= 2),
        "expected `hole_diam_1` to be declared twice, measured {duplicates:?}"
    );

    // What the silent overwrite actually costs: the evaluator keeps only the last
    // `param hole_diam_1 = ...;` declaration, so the rebuilt solid is not the decompiled feature
    // set. DEEP_TEST N8 measured 718,036.47 mm^3 against the 545,147.35 mm^3 source (+31.7%).
    let source_volume = snapshot.volume_after_mm3;
    match reconstruct_volume(&dsl) {
        Ok(reconstructed) => {
            let error_pct = (reconstructed - source_volume) / source_volume * 100.0;
            println!(
                "[defect B] bracket source volume = {source_volume:.3} mm^3, silently-rebuilt volume = \
                 {reconstructed:.3} mm^3, error = {:+.3} mm^3 ({error_pct:+.4}%); no error was raised \
                 for the duplicate parameter names",
                reconstructed - source_volume
            );
            assert!(
                error_pct > 0.1,
                "the DEEP_TEST N8 bracket rebuild is a >0.1% error, measured {error_pct:+.4}%"
            );
        }
        Err(reason) => println!(
            "[defect B] legacy bracket DSL does not evaluate ({reason}); the duplicate declarations are \
             still emitted with no error"
        ),
    }
}
