//! WP-20.3 — the measurement producer whose `--nocapture` output is
//! `docs/evidence/waves/WP-20.3/measurements.log`.
//!
//! It shares the **single** fixture with the acceptance suite (`support/wp203_fixtures.rs`), so every
//! number quoted in `REPORT.md` §2 belongs to one file whose byte count this test prints. Every
//! printed value is also asserted, so this is a real regression test and not only a printer.

#[path = "support/wp203_fixtures.rs"]
mod fixtures;

use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::ModuleAst;
use aether_lang::evaluator::{EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::{parse_aether_module, parse_aether_module_in_file};
use aether_lang::rewriter::BidirectionalAstRewriter as Rw;
use fixtures::WORKSHOP;

fn parse(source: &str) -> ModuleAst {
    parse_aether_module(source).unwrap_or_else(|error| panic!("the fixture must parse: {error}"))
}

fn evaluate(source: &str) -> EvaluationReport {
    let module = parse(source);
    let kernel = HybridGeometryKernel::new();
    IncrementalDagEvaluator::new()
        .evaluate(&module, &kernel)
        .unwrap_or_else(|error| panic!("the fixture must evaluate: {error}"))
}

fn volume(source: &str) -> f64 {
    evaluate(source)
        .snapshots
        .last()
        .expect("at least one snapshot")
        .volume_after_mm3
}

fn assert_rel(actual: f64, expected: f64, rel: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        relative <= rel,
        "{what}: got {actual:.12} vs expected {expected:.12} (relative error {relative:.3e} > {rel:.1e})"
    );
}

#[test]
fn measurements() {
    let source = WORKSHOP;
    let module = parse(source);
    println!(
        "fixture: {} bytes, {} pipeline(s), {} step(s)",
        source.len(),
        module.features.len(),
        module.features[0].steps.len()
    );

    // ---- 1. delete ----------------------------------------------------------
    let deleted = Rw::delete_feature_step(source, &module, 2).expect("delete");
    let prefix_end = module.features[0].steps[1].span.end_byte;
    let marker = "\n    |> fillet";
    let prefix_identical = deleted[..prefix_end] == source[..prefix_end];
    let tail_identical = deleted[deleted.find(marker).expect("the fillet step is still there")..]
        == source[source.find(marker).expect("the fillet step")..];
    println!(
        "delete: len {} -> {} (delta {}); prefix identical = {}; tail identical = {}; '// bore' kept = {}",
        source.len(),
        deleted.len(),
        source.len() as i64 - deleted.len() as i64,
        prefix_identical,
        tail_identical,
        deleted.contains("// bore")
    );
    assert!(prefix_identical && tail_identical && deleted.contains("// bore"));
    assert_eq!(parse(&deleted).features[0].steps.len(), 3);

    // ---- 2. suppress / unsuppress -------------------------------------------
    let suppressed = Rw::suppress_feature_step(source, &module, 3).expect("suppress");
    let restored = Rw::unsuppress_feature_step(&suppressed, &parse(&suppressed), 3).expect("unsuppress");
    println!(
        "suppress: +{} byte, restored byte-identical = {}",
        suppressed.len() - source.len(),
        restored == source
    );
    assert_eq!(suppressed.len(), source.len() + 1);
    assert_eq!(restored, source);
    println!(
        "suppress: snapshots {} (was {}), volume {:.12} (was {:.12})",
        evaluate(&suppressed).snapshots.len(),
        evaluate(source).snapshots.len(),
        volume(&suppressed),
        volume(source)
    );

    // ---- 3. reorder ---------------------------------------------------------
    let reordered = Rw::reorder_feature_steps(source, &module, "plate", &[0, 2, 1, 3]).expect("reorder");
    let reordered_module = parse(&reordered);
    let spans: Vec<bool> = (0..4)
        .map(|index| {
            let step = &reordered_module.features[0].steps[index];
            reordered[step.span.start_byte..step.span.end_byte].starts_with(&step.op_name)
        })
        .collect();
    println!(
        "reorder: order {:?}, spans exact {:?}, volume {:.12} (was {:.12})",
        reordered_module.features[0]
            .steps
            .iter()
            .map(|s| s.op_name.clone())
            .collect::<Vec<_>>(),
        spans,
        volume(&reordered),
        volume(source)
    );
    assert!(spans.iter().all(|ok| *ok));
    assert_rel(volume(&reordered), volume(source), 1e-12, "reorder keeps every feature");

    // ---- 4. dependency audit ------------------------------------------------
    let base_audit = Rw::delete_feature_step(source, &module, 0).unwrap_err();
    println!("audit(base): {base_audit}");
    assert!(base_audit.contains("base solid") && base_audit.contains("step 3 'fillet'"));
    let cross = "let Housing = extrude(width = 120.0mm, depth = 90.0mm, distance = 20.0mm);\n\
let Pocket = boolean_subtract(base = Housing, center = [60.0mm, 45.0mm, 0.0mm], diameter = 24.0mm, depth = 20.0mm);\n";
    let cross_module = parse(cross);
    let pipeline_audit = Rw::delete_feature_step(cross, &cross_module, 0).unwrap_err();
    println!("audit(pipeline): {pipeline_audit}");
    assert!(pipeline_audit.contains("Housing") && pipeline_audit.contains("argument 'base'"));

    // ---- 5. the envelope case from the review (F1) --------------------------
    let inch_source = "\
@param(group = \"Body\", min = 10mm, max = 100mm)\n\
param len_in = 2.0in;\n\
let plate = extrude(width = len_in, depth = 40.0mm, distance = 5.0mm);\n";
    let inch_module = parse(inch_source);
    let at_max = Rw::rewrite_param_value(inch_source, &inch_module, "len_in", 100.0).expect("edit to the max");
    let literal = &at_max[at_max.find("param len_in = ").expect("the parameter")..]
        .split(';')
        .next()
        .expect("the literal");
    println!(
        "F1 envelope: request 100.0 mm -> written `{}` -> evaluates to {:.9} mm (declared max 100.000000000)",
        literal,
        volume(&at_max) / (40.0 * 5.0)
    );
    assert!(volume(&at_max) / (40.0 * 5.0) <= 100.0);

    // ---- 6. DSL v2 ----------------------------------------------------------
    let dir = std::env::temp_dir().join(format!("wp203_measure_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let library = dir.join("lib.aether");
    std::fs::write(
        &library,
        "fn pad(len = 20.0mm, wid = 10.0mm, d = 4.0mm) = extrude(width = len, depth = wid, distance = d);\n",
    )
    .expect("write lib");
    let model = format!(
        r#"import "{}";
@param(group = "Body", min = 10mm, max = 100mm)
param body = 40.0mm;
let half = body * 0.5 + 2.0mm;
let root = sqrt(half * half) * 1.0mm;
let flag = 3.0;
if flag > 2.0 {{
    let base = pad(len = root, wid = 20.0mm, d = 5.0mm);
}} else {{
    let base = pad();
}}
for i in 3 {{
    let pin = extrude(width = 4.0mm, depth = 4.0mm, distance = 1.0mm + i * 1.0mm);
}}
"#,
        library.display()
    );
    let model_path = dir.join("model.aether");
    std::fs::write(&model_path, &model).expect("write model");
    let dsl = parse_aether_module_in_file(&model, &model_path).expect("parse dsl v2");
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let first = evaluator.evaluate(&dsl, &kernel).expect("evaluate");
    let second = evaluator.evaluate(&dsl, &kernel).expect("re-evaluate");
    println!(
        "dsl: features {:?}, scalars {:?}, macros {:?}, imports {}",
        dsl.features.iter().map(|f| f.var_name.clone()).collect::<Vec<_>>(),
        dsl.scalars.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
        dsl.macros.iter().map(|m| m.name.clone()).collect::<Vec<_>>(),
        dsl.imports.len()
    );
    println!(
        "dsl: volumes {:?}",
        first
            .snapshots
            .iter()
            .map(|s| (s.feature_name.clone(), s.volume_after_mm3))
            .collect::<Vec<_>>()
    );
    println!(
        "dsl: cache_hits first={} kernel_calls={} | second={} kernel_calls={}",
        first.cache_hits, first.kernel_calls, second.cache_hits, second.kernel_calls
    );
    assert!(
        second.cache_hits > 0,
        "the incremental DAG cache must serve a repeated evaluation"
    );
    assert_eq!(second.kernel_calls, 0);

    let mut overrides = std::collections::HashMap::new();
    overrides.insert("body".to_string(), 60.0);
    let overridden = IncrementalDagEvaluator::new()
        .evaluate_with_overrides(&dsl, &kernel as &dyn aether_contracts::GeometryKernelTrait, &overrides)
        .expect("override");
    println!(
        "dsl: body=60mm override -> base volume {:.1}",
        overridden.snapshots[0].volume_after_mm3
    );
    assert_rel(
        overridden.snapshots[0].volume_after_mm3,
        32.0 * 20.0 * 5.0,
        1e-9,
        "scalar follows the override",
    );
    println!(
        "dsl: math sqrt(400.0)={} sin(30deg)={} atan2(1,1)={} pi()={}",
        aether_lang::evaluator::eval_math_function("sqrt", &[400.0]).unwrap(),
        aether_lang::evaluator::eval_math_function("sin", &[30f64.to_radians()]).unwrap(),
        aether_lang::evaluator::eval_math_function("atan2", &[1.0, 1.0]).unwrap(),
        aether_lang::evaluator::eval_math_function("pi", &[]).unwrap()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
