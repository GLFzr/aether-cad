//! WP-20.3 — acceptance suite for the lossless bidirectional rewriter v2 and `.aether` DSL v2.
//!
//! The two plan-mandated criteria live here under their exact names:
//!
//! * [`ast_rewriter_delete_suppress_reorder_roundtrip`] — delete / suppress / reorder / upsert are
//!   **byte-lossless** outside the range they edit, and the *original -> rewrite -> parse again ->
//!   rewrite again* chain is a fixed point.
//! * [`dsl_v2_fn_for_if_import_and_cache_hits`] — scalar `let`, math calls, `if`/`else`, `for`,
//!   `fn` feature macros and `import` all really evaluate, and re-evaluating the same script hits
//!   the incremental DAG cache (`cache_hits > 0`).
//!
//! The dependency audit, the refusal of edits on macro-expanded steps, the sketch-block write-back
//! and the "a scalar binding follows a design-table override" honesty check follow below them.

use std::path::PathBuf;

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::{ModuleAst, PipelineCall};
use aether_lang::evaluator::{EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::{parse_aether_module, parse_aether_module_in_file};
use aether_lang::rewriter::BidirectionalAstRewriter as Rw;

// ---------------------------------------------------------------------------
// fixtures and helpers
// ---------------------------------------------------------------------------

#[path = "support/wp203_fixtures.rs"]
mod fixtures;

use fixtures::WORKSHOP;

/// The same sketch, unchanged: the edit is a no-op for the sketch, so only the *input* model's
/// health decides the verdict.
fn broken_sketch_block() -> &'static str {
    "sketch bad {\n    point p0 = [0.0, 0.0];\n    point p1 = [10.0, 0.0];\n    line l0(p0, p1);\n    distance(p0, p1, 10.0);\n    distance(p0, p1, 20.0);\n}"
}

fn parse(source: &str) -> ModuleAst {
    parse_aether_module(source).unwrap_or_else(|error| panic!("the fixture must parse: {error}"))
}

fn volume(report: &EvaluationReport) -> f64 {
    report
        .snapshots
        .last()
        .map(|snapshot| snapshot.volume_after_mm3)
        .expect("at least one snapshot")
}

fn evaluate(source: &str) -> EvaluationReport {
    let ast = parse(source);
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator
        .evaluate(&ast, &kernel)
        .unwrap_or_else(|error| panic!("the fixture must evaluate: {error}"))
}

/// The final volume of a source string (the rewriter's answers are source text, not reports).
fn volume_of(source: &str) -> f64 {
    volume(&evaluate(source))
}

fn assert_rel(actual: f64, expected: f64, rel: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        relative <= rel,
        "{what}: got {actual:.12} vs expected {expected:.12} (relative error {relative:.3e} > {rel:.1e})"
    );
}

fn steps(module: &ModuleAst, feature: usize) -> &[PipelineCall] {
    &module.features[feature].steps
}

/// `π r² h` for one through bore.
fn bore_removal(radius_mm: f64, height_mm: f64) -> f64 {
    std::f64::consts::PI * radius_mm.powi(2) * height_mm
}

fn scratch_dir() -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("wp203_acceptance_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

// ===========================================================================
// criterion 1 — the lossless rewriter
// ===========================================================================

/// Delete / suppress / reorder / upsert are byte-lossless, and the
/// *original -> rewrite -> parse -> rewrite again* chain reaches a fixed point.
#[test]
fn ast_rewriter_delete_suppress_reorder_roundtrip() {
    let source = WORKSHOP;
    let module = parse(source);
    assert_eq!(module.features.len(), 1, "fixture: one pipeline");
    assert_eq!(steps(&module, 0).len(), 4, "fixture: four steps");

    // ---- (1) delete a middle step -----------------------------------------
    let before_end = steps(&module, 0)[1].span.end_byte;
    let deleted = Rw::delete_feature_step(source, &module, 2).expect("deleting a leaf step must succeed");

    // The ONLY changed bytes are the deleted range: everything before the previous step's end and
    // everything after the deleted step's end is byte-identical.
    assert_eq!(
        &deleted[..before_end],
        &source[..before_end],
        "the region before the deleted step must be byte-identical"
    );
    // … and the following step's line is byte-identical to the original one.
    let marker = "\n    |> fillet";
    let deleted_tail = &deleted[deleted.find(marker).expect("the fillet step is still there")..];
    let original_tail = &source[source.find(marker).expect("the fillet step")..];
    assert_eq!(
        deleted_tail, original_tail,
        "the region after the deleted step must be byte-identical"
    );
    assert!(
        deleted.contains("depth = 20.0mm)   // bore"),
        "the trailing comment of the previous step must survive the delete: {deleted}"
    );
    assert!(
        !deleted.contains("diameter = 8.0mm"),
        "the deleted step's own text must be gone: {deleted}"
    );
    assert!(
        deleted.contains("\n    |> fillet("),
        "the next step keeps its own indentation: {deleted}"
    );
    assert!(
        deleted.contains("/* A block comment that a naive"),
        "the block comment must survive the delete"
    );
    assert!(
        deleted.contains("naive\n   re-printer"),
        "the block comment's line break must survive"
    );

    let after_delete = parse(&deleted);
    assert_eq!(steps(&after_delete, 0).len(), 3);
    // Deleting a step and suppressing it remove the same feature by two independent code paths, so
    // the two results must be the *same* solid — a stronger check than any hand-computed volume,
    // because it also proves the delete spliced the right bytes.
    let deleted_report = evaluate(&deleted);
    let deleted_by_suppression = Rw::suppress_feature_step(source, &module, 2).expect("suppress the same step");
    let suppressed_report = evaluate(&deleted_by_suppression);
    assert_eq!(deleted_report.snapshots.len(), 3, "three steps remain");
    assert_eq!(suppressed_report.snapshots.len(), 3);
    assert_rel(
        volume(&deleted_report),
        volume(&suppressed_report),
        1e-12,
        "deleting the 8 mm bore and suppressing it must build the same solid",
    );

    // ---- (2) suppress / unsuppress restores the original bytes -------------
    let suppressed = Rw::suppress_feature_step(source, &module, 3).expect("suppressing a non-base step must succeed");
    let fillet_suppressed = evaluate(&suppressed);
    assert_eq!(suppressed.len(), source.len() + 1);
    assert_eq!(
        suppressed.replacen('~', "", 1),
        source,
        "suppression may only add the `~` marker"
    );
    let suppressed_module = parse(&suppressed);
    assert!(steps(&suppressed_module, 0)[3].suppressed);
    assert_eq!(
        fillet_suppressed.snapshots.len(),
        3,
        "a suppressed step must not reach the kernel"
    );
    assert_rel(
        volume(&fillet_suppressed),
        120.0 * 90.0 * 20.0 - bore_removal(12.0, 20.0) - bore_removal(4.0, 20.0),
        1e-9,
        "a suppressed fillet must leave the drilled plate exactly as it was (no rounding at all)",
    );
    assert!(
        volume(&fillet_suppressed) > volume(&evaluate(source)),
        "the suppressed fillet must add back the material the fillet removed: {} vs {}",
        volume(&fillet_suppressed),
        volume(&evaluate(source))
    );

    let restored = Rw::unsuppress_feature_step(&suppressed, &suppressed_module, 3).expect("unsuppress must succeed");
    assert_eq!(restored, source, "suppress then unsuppress must restore every byte");
    assert_eq!(
        evaluate(&restored).snapshots.len(),
        4,
        "the un-suppressed fillet is back in the chain"
    );

    // ---- (3) reorder -------------------------------------------------------
    let reordered = Rw::reorder_feature_steps(source, &module, "plate", &[0, 2, 1, 3]).expect("reorder must succeed");
    let reordered_module = parse(&reordered);

    // Steps move, byte for byte …
    assert_eq!(
        reordered_module.features[0]
            .steps
            .iter()
            .map(|step| step.op_name.as_str())
            .collect::<Vec<_>>(),
        vec!["extrude", "drill_hole", "drill_hole", "fillet"],
    );
    let moved_diameter = |module: &ModuleAst, index: usize| -> f64 {
        let step = &steps(module, 0)[index];
        let arg = step
            .args
            .iter()
            .find(|a| a.name == "diameter")
            .expect("diameter argument");
        match &arg.value {
            aether_lang::ast::Expr::Number { value, .. } => *value,
            other => panic!("expected a numeric literal, got {other:?}"),
        }
    };
    assert_eq!(moved_diameter(&module, 1), 24.0, "fixture: step 1 was the 24 mm bore");
    assert_eq!(moved_diameter(&module, 2), 8.0, "fixture: step 2 was the 8 mm bore");
    assert_eq!(
        moved_diameter(&reordered_module, 1),
        8.0,
        "the 8 mm bore must now run first"
    );
    assert_eq!(moved_diameter(&reordered_module, 2), 24.0);

    // … and every span addresses exactly its own text again (span precision).
    for (index, expected) in [
        (0, "extrude(width = plate_len, depth = 90.0mm, distance = 20.0mm)"),
        (
            1,
            "drill_hole(center = [20.0mm, 20.0mm, 0.0mm], diameter = 8.0mm, depth = 20.0mm)",
        ),
        (
            2,
            "drill_hole(center = [60.0mm, 45.0mm, 0.0mm], diameter = 24.0mm, depth = 20.0mm)",
        ),
        (3, "fillet(target = edges(convex && axis_max(+Z)), radius = 3.0mm)"),
    ] {
        let span = steps(&reordered_module, 0)[index].span;
        assert_eq!(
            &reordered[span.start_byte..span.end_byte],
            expected,
            "step {index}: the span must address exactly that step's text"
        );
    }

    // Nothing outside the pipeline body moved, and all four steps still run in the new order.
    let body_start = steps(&module, 0)[0].span.start_byte;
    let body_end = steps(&module, 0)[3].span.end_byte;
    assert_eq!(&reordered[..body_start], &source[..body_start]);
    assert!(
        reordered.ends_with(&source[body_end..]),
        "the text after the pipeline body must be byte-identical"
    );
    let reordered_report = evaluate(&reordered);
    assert_eq!(reordered_report.snapshots.len(), 4);
    assert_rel(
        volume(&reordered_report),
        volume(&evaluate(source)),
        1e-12,
        "reordering two commuting bores must not lose a feature",
    );

    // ---- (4) fixed point: rewrite -> parse -> rewrite again ----------------
    let one = Rw::delete_feature_step(source, &module, 2).expect("delete");
    let one_module = parse(&one);
    let two = Rw::suppress_feature_step(&one, &one_module, 2).expect("suppress the fillet");
    let two_module = parse(&two);
    let three = Rw::unsuppress_feature_step(&two, &two_module, 2).expect("unsuppress it again");
    assert_eq!(three, one, "suppress+unsuppress round-trips through the parser exactly");

    // An upsert that writes the value that is already there is a no-op for every byte.
    let step = &steps(&one_module, 0)[2];
    let radius_arg = step.args.iter().find(|a| a.name == "radius").expect("radius argument");
    let radius_span = radius_arg.value.span();
    let radius = one[radius_span.start_byte..radius_span.end_byte].to_string();
    let four = Rw::upsert_feature_args(&one, &one_module, 2, &[("radius", radius.as_str())]).expect("upsert");
    assert_eq!(
        four, one,
        "re-writing an identical argument value must not move a single byte"
    );
}

// ===========================================================================
// criterion 2 — DSL v2 really evaluates, and the DAG cache really hits
// ===========================================================================

const POCKET_LIBRARY: &str = "\
// Imported macro library (WP-20.3).\n\
fn pad(len = 20.0mm, wid = 10.0mm, d = 4.0mm) = extrude(width = len, depth = wid, distance = d);\n\
";

/// scalar `let`, math calls, `if`/`else`, `for`, `fn` macros and `import` — evaluated for real, and
/// a second evaluation of the same script is served from the incremental DAG cache.
#[test]
fn dsl_v2_fn_for_if_import_and_cache_hits() {
    let dir = scratch_dir();
    let library = dir.join("pocket_lib.aether");
    std::fs::write(&library, POCKET_LIBRARY).expect("write the imported module");

    let source = format!(
        r#"// DSL v2 acceptance module
import "{}";

@param(group = "Body", min = 10mm, max = 100mm)
param body = 40.0mm;

let half = body * 0.5 + 2.0mm;              // 22 mm, evaluated against the live @param
let root = sqrt(half * half) * 1.0mm;       // 22 mm, a real math call
let flag = 3.0;                             // folds from a literal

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

    let module = parse_module_in_file(&source, &library);
    assert_eq!(module.imports.len(), 1, "the import must be recorded");
    assert!(
        module.macros.iter().any(|m| m.name == "pad"),
        "the imported `fn pad` must be available: {:?}",
        module.macros.iter().map(|m| m.name.clone()).collect::<Vec<_>>()
    );
    assert_eq!(
        module.features.iter().map(|f| f.var_name.as_str()).collect::<Vec<_>>(),
        vec!["base", "pin_0", "pin_1", "pin_2"],
        "`if` keeps one branch and `for` suffixes each iteration"
    );
    assert_eq!(module.scalars.len(), 3, "half, root and flag are scalar bindings");
    assert!(
        module.features[0].steps[0].macro_origin.is_some(),
        "the `base` pipeline is a macro expansion"
    );

    // ---- it really evaluates ------------------------------------------------
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let first = evaluator
        .evaluate(&module, &kernel)
        .expect("the DSL v2 module must evaluate");
    assert_eq!(first.snapshots.len(), 4, "one macro pipeline + three loop pipelines");
    assert_eq!(first.cache_hits, 0, "cold cache");
    assert_eq!(first.kernel_calls, 4);

    let base_volume = first.snapshots[0].volume_after_mm3;
    assert_rel(base_volume, 22.0 * 20.0 * 5.0, 1e-9, "macro + scalar let + math call");
    for (index, snapshot) in first.snapshots[1..].iter().enumerate() {
        let height = 1.0 + index as f64;
        assert_rel(snapshot.volume_after_mm3, 4.0 * 4.0 * height, 1e-9, "for-loop instance");
    }

    // ---- the incremental DAG cache hits on a repeated evaluation ------------
    let second = evaluator
        .evaluate(&module, &kernel)
        .expect("re-evaluating the same script must succeed");
    assert!(
        second.cache_hits > 0,
        "an unchanged script must be served from the cache, got cache_hits = {}",
        second.cache_hits
    );
    assert_eq!(second.cache_hits, 4, "every step is cache-served");
    assert_eq!(second.kernel_calls, 0, "an unchanged script must not touch the kernel");
    assert_eq!(
        second.snapshots[0].volume_after_mm3, base_volume,
        "the cached snapshot must be the same solid"
    );

    // ---- the scalar binding follows a design-table override -----------------
    // `half` reads `body`, so overriding `body` must move the macro geometry. A parse-time fold
    // would silently keep 22 mm here.
    let mut overrides = std::collections::HashMap::new();
    overrides.insert("body".to_string(), 60.0);
    let overridden = IncrementalDagEvaluator::new()
        .evaluate_with_overrides(&module, &kernel as &dyn GeometryKernelTrait, &overrides)
        .expect("the override must evaluate");
    assert_rel(
        overridden.snapshots[0].volume_after_mm3,
        (60.0 * 0.5 + 2.0) * 20.0 * 5.0,
        1e-9,
        "a scalar `let` must follow the override, not the declared default",
    );

    let _ = std::fs::remove_file(&library);
}

fn parse_module_in_file(source: &str, path: &std::path::Path) -> ModuleAst {
    // The library file sits in the scratch directory, so a relative import has to resolve against
    // the *source file's* directory: write the module next to the library and parse it from there.
    let module_path = path.with_file_name("model.aether");
    std::fs::write(&module_path, source).expect("write the model");
    parse_aether_module_in_file(source, &module_path)
        .unwrap_or_else(|error| panic!("the DSL v2 fixture must parse: {error}"))
}

// ===========================================================================
// dependency audit
// ===========================================================================

/// Deleting the base step of a chain is refused **and names the steps that consume it**.
#[test]
fn deleting_the_base_step_lists_the_downstream_consumers() {
    let module = parse(WORKSHOP);
    let error = Rw::delete_feature_step(WORKSHOP, &module, 0).expect_err("the base step of a chain cannot be deleted");
    assert!(error.contains("base solid"), "the reason must say why: {error}");
    for consumer in ["drill_hole", "fillet"] {
        assert!(
            error.contains(consumer),
            "the audit must name the downstream step '{consumer}': {error}"
        );
    }
    assert!(error.contains('3'), "three steps consume the base: {error}");
}

/// Deleting the only step of a pipeline removes the solid other statements reference — refused,
/// and every referencing statement is listed.
#[test]
fn deleting_a_referenced_pipeline_lists_its_referencers() {
    let source = "\
let Housing = extrude(width = 120.0mm, depth = 90.0mm, distance = 20.0mm);\n\
let Pocket = boolean_subtract(base = Housing, center = [60.0mm, 45.0mm, 0.0mm], diameter = 24.0mm, depth = 20.0mm);\n\
";
    let module = parse(source);
    let error = Rw::delete_feature_step(source, &module, 0)
        .expect_err("a pipeline consumed by a later boolean cannot be deleted");
    assert!(error.contains("Housing"), "the audit must name the pipeline: {error}");
    assert!(
        error.contains("Pocket") && error.contains("boolean_subtract") && error.contains("base"),
        "the audit must name the referencing step and the argument: {error}"
    );

    // The last step of the consuming pipeline is a leaf: deleting it is allowed and lossless.
    let deleted = Rw::delete_feature_step(source, &module, 1).expect("deleting a leaf step must succeed");
    assert!(deleted.contains("let Housing = extrude("));
    assert!(!deleted.contains("boolean_subtract"));
}

/// A suppressed step must not be the base of a chain.
#[test]
fn suppressing_the_base_step_is_refused() {
    let source = "\
let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm)\n\
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 1.0mm);\n\
let broken = ~extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm);\n";
    let error = parse_aether_module(source).expect_err("a suppressed base step must not parse");
    assert!(
        format!("{error}").contains("base solid"),
        "the diagnostic must explain the base-solid rule: {error}"
    );

    let ok = "\
let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm)\n\
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 1.0mm);\n";
    let module = parse(ok);
    let error = Rw::suppress_feature_step(ok, &module, 0).expect_err("suppressing the base must fail");
    assert!(
        error.contains("base solid"),
        "the rewriter must explain the same rule: {error}"
    );
}

/// A macro-expanded step has no source text of its own: every structural edit is refused by name.
#[test]
fn macro_expanded_steps_are_not_structurally_editable() {
    let source = "\
fn pad(len = 20.0mm, wid = 10.0mm, d = 4.0mm) = extrude(width = len, depth = wid, distance = d);\n\
let p = pad();\n\
let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm)\n\
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 1.0mm);\n";
    let module = parse(source);
    let error = Rw::suppress_feature_step(source, &module, 0).expect_err("an expanded step cannot be edited");
    assert!(error.contains("fn 'pad'"), "the refusal must name the macro: {error}");

    let forked = "\
for i in 2 {\n\
    let boss = extrude(width = 10.0mm, depth = 10.0mm, distance = 1.0mm + i * 1.0mm);\n\
}\n";
    let forked_module = parse(forked);
    let error =
        Rw::delete_feature_step(forked, &forked_module, 0).expect_err("a `for`-generated pipeline cannot be deleted");
    assert!(error.contains("for 'i'"), "the refusal must name the loop: {error}");
}

// ===========================================================================
// upsert
// ===========================================================================

#[test]
fn upsert_feature_args_replaces_adds_and_keeps_every_other_byte() {
    let source = "\
let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm)\n\
    |> drill_hole(center = [10.0mm, 5.0mm, 0.0mm], diameter = 4.0mm, depth = 5.0mm);\n";
    let module = parse(source);

    let replaced = Rw::upsert_feature_args(source, &module, 1, &[("diameter", "6.5mm")])
        .expect("replacing an existing argument must succeed");
    assert!(replaced.contains("diameter = 6.5mm"));
    assert!(!replaced.contains("diameter = 4.0mm"));
    assert_eq!(
        replaced.len(),
        source.len() + "6.5mm".len() - "4.0mm".len(),
        "only the value text may change"
    );
    assert_rel(
        volume(&evaluate(&replaced)),
        20.0 * 10.0 * 5.0 - bore_removal(3.25, 5.0),
        1e-9,
        "the new diameter must reach the kernel",
    );

    let added = Rw::upsert_feature_args(&replaced, &parse(&replaced), 1, &[("through", "1.0")])
        .expect("adding a new argument must succeed");
    assert!(added.contains("depth = 5.0mm, through = 1.0"), "got: {added}");
    assert!(parse(&added).features[0].steps[1]
        .args
        .iter()
        .any(|a| a.name == "through"));

    let created = Rw::upsert_feature_args(source, &module, 0, &[("draft", "2.0deg")])
        .expect("adding an argument to a step with an argument list must succeed");
    assert!(
        created.contains("distance = 5.0mm, draft = 2.0deg)"),
        "a new argument is appended after the last one: {created}"
    );

    // A step written without an argument list gets one.
    let bare = "let p = extrude;\n";
    let bare_module = parse(bare);
    let with_args = Rw::upsert_feature_args(bare, &bare_module, 0, &[("width", "20.0mm")])
        .expect("creating the argument list must succeed");
    assert_eq!(with_args, "let p = extrude(width = 20.0mm);\n");
}

// ===========================================================================
// sketch block write-back (the endpoint WP-19.1 exposes as POST /api/edit)
// ===========================================================================

#[test]
fn upsert_sketch_block_replaces_and_appends_losslessly() {
    let source = "\
// A plate with one sketch block.\n\
sketch plate {\n\
    point p0 = [0.0, 0.0] fixed;\n\
    point p1 = [40.0, 0.0];\n\
    line l0(p0, p1);\n\
}\n\
let body = extrude(sketch = plate, distance = 5.0mm);\n";
    let module = parse(source);
    assert_eq!(module.sketches.len(), 1);

    let new_block = "sketch plate {\n\
    point p0 = [0.0, 0.0] fixed;\n\
    point p1 = [60.0, 0.0];\n\
    point p2 = [60.0, 30.0];\n\
    point p3 = [0.0, 30.0];\n\
    line l0(p0, p1);\n\
    line l1(p1, p2);\n\
    line l2(p2, p3);\n\
    line l3(p3, p0);\n\
}";
    let replaced = Rw::upsert_sketch_block(source, &module, "plate", new_block).expect("replacing a sketch");
    assert!(
        replaced.starts_with("// A plate with one sketch block.\n"),
        "the header must survive"
    );
    assert!(replaced.contains("point p1 = [60.0, 0.0];"));
    assert!(replaced.ends_with("let body = extrude(sketch = plate, distance = 5.0mm);\n"));
    assert_eq!(parse(&replaced).sketches[0].items.len(), 8);
    assert_rel(
        volume(&evaluate(&replaced)),
        60.0 * 30.0 * 5.0,
        1e-9,
        "the new rectangle",
    );

    let appended = Rw::upsert_sketch_block(
        source,
        &module,
        "boss",
        "sketch boss {\n    point c0 = [20.0, 15.0];\n    circle c(c0, 6.0mm);\n}",
    )
    .expect("appending a sketch");
    assert!(
        appended.starts_with(source),
        "appending must not move a byte of the original source"
    );
    assert!(appended.contains("sketch boss {"));
    assert_eq!(parse(&appended).sketches.len(), 2);

    let wrong = Rw::upsert_sketch_block(source, &module, "plate", "sketch other { }");
    assert!(wrong.is_err(), "the block must declare the sketch it is written for");
}

// ===========================================================================
// honest refusals of the control flow that cannot be constant
// ===========================================================================

#[test]
fn control_flow_on_a_param_is_refused_instead_of_folded() {
    let source = "\
@param(group = \"Body\", min = 1mm, max = 100mm)\n\
param wall = 6.0mm;\n\
if wall > 5.0mm {\n\
    let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = wall);\n\
}\n";
    let error = parse_aether_module(source).expect_err("an `if` on a @param cannot be decided at parse time");
    let text = format!("{error}");
    // 1) the parameter is named, 2) it is identified *as* a @param, 3) the reason is the override.
    assert!(
        text.contains("wall"),
        "the diagnostic must name the parameter that cannot be folded: {text}"
    );
    assert!(
        text.contains("@param"),
        "the diagnostic must say the identifier is a @param, not just 'not constant': {text}"
    );
    assert!(
        text.contains("override"),
        "the diagnostic must explain that an override can change it: {text}"
    );

    // The same rule covers a `for` bound.
    let looped = "\
@param(group = \"Body\", min = 1, max = 10)\n\
param count = 3.0;\n\
for i in count {\n\
    let pin = extrude(width = 4.0mm, depth = 4.0mm, distance = 1.0mm);\n\
}\n";
    let loop_error = format!(
        "{}",
        parse_aether_module(looped).expect_err("a `for` bound on a @param cannot be decided at parse time")
    );
    assert!(
        loop_error.contains("count") && loop_error.contains("@param") && loop_error.contains("override"),
        "the `for` bound must be refused with the same precise reason: {loop_error}"
    );

    // The same condition on a literal scalar folds and the branch really reaches the kernel.
    let literal = "\
let wall = 6.0mm;\n\
if wall > 5.0mm {\n\
    let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = wall);\n\
} else {\n\
    let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 1.0mm);\n\
}\n";
    assert_rel(volume(&evaluate(literal)), 20.0 * 10.0 * 6.0, 1e-9, "the taken branch");
}

// ===========================================================================
// review F1 — a rewritten value must stay inside the declared envelope
// ===========================================================================

/// Review F1: `rewrite_param_value` used to round the *written* literal away from the declared
/// bound, so editing a `2.0in` parameter (declared `max = 100mm`) to exactly 100 mm wrote
/// `3.937008in` = 100.0000032 mm — a module that parsed but that the next evaluation refused.
#[test]
fn rewritten_value_stays_inside_the_declared_envelope() {
    let source = "\
@param(group = \"Body\", min = 10mm, max = 100mm)\n\
param len_in = 2.0in;\n\
let plate = extrude(width = len_in, depth = 40.0mm, distance = 5.0mm);\n";
    let module = parse(source);
    let rewritten = Rw::rewrite_param_value(source, &module, "len_in", 100.0)
        .expect("an edit to the declared maximum must be accepted (not pushed outside the envelope)");

    // The written literal must be readable back inside [min, max] — and the module must evaluate.
    let reparsed = parse(&rewritten);
    let written = reparsed.params[0].default_value;
    assert!(
        written <= reparsed.params[0].max + 1e-12,
        "the written value {written} in must not exceed the declared max {} in",
        reparsed.params[0].max
    );
    assert!(
        written >= reparsed.params[0].min - 1e-12,
        "the written value {written} in must not fall below the declared min {} in",
        reparsed.params[0].min
    );
    // One written inch costs at most 25.4 * 1e-6 mm of quantisation, so "as asked, inside the
    // envelope" is what is asserted here — not an exact millimetre (the DSL literal is in inches).
    let inch_quantum_mm = 25.4e-6;
    assert_rel(
        volume_of(&rewritten),
        100.0 * 40.0 * 5.0,
        1e-5,
        "the edited plate must still evaluate at (just inside) the declared maximum",
    );
    let max_volume_error = (volume_of(&rewritten) - 100.0 * 40.0 * 5.0).abs();
    assert!(
        max_volume_error <= 100.0 * 40.0 * inch_quantum_mm,
        "the written value must stay within one quantum of the request, off by {max_volume_error}"
    );

    // The minimum side is symmetric.
    let at_min = Rw::rewrite_param_value(source, &module, "len_in", 10.0).expect("an edit to the minimum");
    let min_written = parse(&at_min).params[0].default_value;
    assert!(
        min_written >= parse(&at_min).params[0].min - 1e-12,
        "the value written at the minimum must not fall below it: {min_written}"
    );
    assert_rel(
        volume_of(&at_min),
        10.0 * 40.0 * 5.0,
        1e-5,
        "the edit to the declared minimum",
    );

    // A value the envelope cannot hold is still clamped, and the result still evaluates.
    let over = Rw::rewrite_param_value(source, &module, "len_in", 500.0).expect("an out-of-range edit is clamped");
    assert_rel(
        volume_of(&over),
        100.0 * 40.0 * 5.0,
        1e-5,
        "the clamped edit must land on the maximum",
    );
}

/// The same guard on the other value-writing entry points: a value that would make the module
/// unevaluable is refused with an `Err` instead of being handed back.
#[test]
fn a_value_that_cannot_evaluate_is_refused_not_written() {
    let source = "\
let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm)\n\
    |> drill_hole(center = [10.0mm, 5.0mm, 0.0mm], diameter = 4.0mm, depth = 5.0mm);\n";
    let module = parse(source);
    // A hole larger than the part is a real kernel/envelope refusal: the rewrite must not write it.
    let error = Rw::upsert_feature_args(source, &module, 1, &[("diameter", "-4.0mm")])
        .expect_err("a negative diameter must not be written into the model");
    assert!(
        error.contains("does not evaluate") || error.contains("diameter"),
        "the refusal must say the written value cannot evaluate: {error}"
    );
    assert_eq!(
        parse_aether_module(source).map(|m| m.features.len()).unwrap(),
        1,
        "the model itself is unchanged"
    );

    // The positive control: a legal value goes through and evaluates.
    let ok = Rw::upsert_feature_args(source, &module, 1, &[("diameter", "6.0mm")]).expect("a legal diameter");
    assert_rel(
        volume_of(&ok),
        20.0 * 10.0 * 5.0 - bore_removal(3.0, 5.0),
        1e-9,
        "the legal diameter must reach the kernel",
    );
}

// ===========================================================================
// review F3 — `import` refuses what it cannot carry
// ===========================================================================

/// Review F3: an imported module that declares a sketch / feature pipeline used to lose those
/// declarations **silently**. The import is now refused and names the class and the declaration.
#[test]
fn import_refuses_declarations_it_cannot_carry() {
    let dir = scratch_dir();
    let library = dir.join("geometry_lib.aether");
    std::fs::write(
        &library,
        "\
// A library that carries geometry, not just macros.\n\
sketch lib_profile {\n\
    point p0 = [0.0, 0.0];\n\
    point p1 = [10.0, 0.0];\n\
    point p2 = [10.0, 5.0];\n\
    line l0(p0, p1);\n\
    line l1(p1, p2);\n\
    line l2(p2, p0);\n\
}\n\
let lib_body = extrude(width = 10.0mm, depth = 5.0mm, distance = 2.0mm);\n",
    )
    .expect("write the geometry library");
    let source = format!("import \"{}\";\n", library.display());
    let error = parse_aether_module(&source).expect_err("a geometry library cannot be imported in silence");
    let text = format!("{error}");
    assert!(
        text.contains("sketch") && text.contains("lib_profile"),
        "the refusal must name the sketch class and the sketch: {text}"
    );
    assert!(
        text.contains("feature pipeline") && text.contains("lib_body"),
        "the refusal must name the feature class and the pipeline: {text}"
    );
    assert!(
        text.contains("cannot carry"),
        "the refusal must say the declarations cannot be carried: {text}"
    );

    // A macro-only library still imports, and its macro really runs.
    let ok_library = dir.join("macro_lib.aether");
    std::fs::write(
        &ok_library,
        "let lib_scale = 2.0;\nfn stud(dia = 6.0mm) = extrude(width = dia, depth = dia, distance = 12.0mm * lib_scale);\n",
    )
    .expect("write the macro library");
    let ok_source = format!("import \"{}\";\nlet pin = stud(dia = 4.0mm);\n", ok_library.display());
    let module = parse(&ok_source);
    assert_eq!(module.imports.len(), 1);
    assert!(module.macros.iter().any(|m| m.name == "stud"));
    assert!(
        module.scalars.iter().any(|s| s.name == "lib_scale"),
        "a scalar binding from the library is importable too"
    );
    assert_rel(
        volume_of(&ok_source),
        4.0 * 4.0 * 24.0,
        1e-9,
        "the imported macro with an imported constant",
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Review closure ①: when the **input** module did not evaluate before the edit, the edit is still
/// accepted (someone else's old breakage is not this edit's fault) but the answer says so —
/// `validated == false` plus the reason. A healthy model answers `validated == true`.
#[test]
fn an_edit_on_a_model_that_never_evaluated_says_it_was_not_validated() {
    // Parses, and does not evaluate: `GhostPart` names no parameter and no emitted solid.
    let broken = "\
let Housing = extrude(width = 100.0mm, depth = 80.0mm, distance = 20.0mm);
let Pocket = boolean_subtract(base = GhostPart, center = [50.0mm, 40.0mm, 0.0mm], diameter = 10.0mm, depth = 20.0mm);
";
    let module = parse(broken);
    let outcome = Rw::rewrite_step_argument_checked(broken, &module, 0, "distance", 25.0)
        .expect("a legal edit on an already-broken model is still accepted");
    assert!(
        !outcome.validated,
        "an edit that could not be evaluated must say so, not report a bare success"
    );
    let note = outcome.validation_note.expect("the reason must travel with the answer");
    assert!(
        note.contains("did not evaluate") && note.contains("was not validated"),
        "the note must say the edit was not validated and why: {note}"
    );
    assert!(
        outcome.source.contains("distance = 25.000mm"),
        "the edit itself must really be in the returned source: {}",
        outcome.source
    );

    // The same shape of edit on a healthy model is validated.
    let healthy = "\
let Housing = extrude(width = 100.0mm, depth = 80.0mm, distance = 20.0mm);
";
    let healthy_module = parse(healthy);
    let good = Rw::rewrite_step_argument_checked(healthy, &healthy_module, 0, "distance", 25.0)
        .expect("a legal edit on a healthy model");
    assert!(good.validated, "a healthy model must be reported as validated");
    assert_eq!(good.validation_note, None);
    assert_rel(
        volume_of(&good.source),
        100.0 * 80.0 * 25.0,
        1e-9,
        "the validated edit really is in the model",
    );

    // `upsert_*` carry the same verdict.
    let noop =
        Rw::upsert_feature_args_checked(healthy, &healthy_module, 0, &[]).expect("an empty upsert is a no-op edit");
    assert!(noop.validated);
    assert_eq!(noop.source, healthy);

    let broken_sketch = "\
sketch bad {\n\
    point p0 = [0.0, 0.0];\n\
    point p1 = [10.0, 0.0];\n\
    line l0(p0, p1);\n\
    distance(p0, p1, 10.0);\n\
    distance(p0, p1, 20.0);\n\
}\n\
let body = extrude(sketch = bad, distance = 2.0mm);\n";
    let broken_module = parse(broken_sketch);
    let sketch_outcome = Rw::upsert_sketch_block_checked(broken_sketch, &broken_module, "bad", broken_sketch_block())
        .expect("an edit on an already-broken sketch model is accepted");
    assert!(
        !sketch_outcome.validated,
        "an over-constrained sketch model never evaluated, so the edit cannot be validated"
    );
}

/// Review closure ②: `import` refuses `@param` declarations too (not only sketches and pipelines).
#[test]
fn import_refuses_parameter_declarations() {
    let dir = scratch_dir();
    let library = dir.join("params_lib.aether");
    std::fs::write(
        &library,
        "@param(group = \"Lib\", min = 1mm, max = 10mm)\nparam lib_wall = 2.0mm;\n\
fn shell(d = lib_wall) = extrude(width = d, depth = 10.0mm, distance = 1.0mm);\n",
    )
    .expect("write the parameter library");
    let source = format!("import \"{}\";\nlet body = shell();\n", library.display());
    let error = format!(
        "{}",
        parse_aether_module(&source).expect_err("an imported @param cannot be carried")
    );
    assert!(
        error.contains("@param") && error.contains("lib_wall"),
        "the refusal must name the @param class and the parameter: {error}"
    );
    assert!(
        error.contains("cannot carry"),
        "the refusal must say the declaration cannot be carried: {error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unknown_math_function_is_refused_with_the_supported_list() {
    let source = "let p = extrude(width = sqrtt(4.0) * 1.0mm, depth = 10.0mm, distance = 5.0mm);\n";
    let module = parse(source);
    let kernel = HybridGeometryKernel::new();
    let error = IncrementalDagEvaluator::new()
        .evaluate(&module, &kernel)
        .expect_err("an unknown math function must be an error");
    assert!(error.contains("sqrtt"), "the error must name the function: {error}");
    assert!(
        error.contains("sqrt"),
        "the error must list the supported functions: {error}"
    );
}
