//! WP-20.3 — Proven-Red: the audited rewriter-arithmetic lies and the missing DSL v2 statements,
//! written so that they compile against the **pre-fix** baseline as well.
//!
//! Every test here is expressed only through APIs that already existed before this work package
//! (`parse_aether_module`, `IncrementalDagEvaluator::evaluate`,
//! `BidirectionalAstRewriter::{rewrite_param_value, rewrite_step_argument, append_feature_pipe}`),
//! so "red before / green after" is a real behavioural comparison and not a compile error.
//!
//! | # | defect / missing capability | test |
//! |---|---|---|
//! | 1 | `rewrite_param_value` writes the millimetre number under an inch suffix (25.4x too big) | [`inch_parameter_rewrite_keeps_the_physical_length`] |
//! | 2 | `rewrite_step_argument` does the same for a `DirectLiteral` argument | [`inch_literal_argument_rewrite_keeps_the_physical_length`] |
//! | 3 | both clamp to the *synthetic* `@param` bounds a bare `param` never declared | [`undeclared_bounds_do_not_silently_clamp_an_edit`] |
//! | 4 | DSL v2 scalar `let` | [`scalar_let_binds_and_drives_a_feature`] |
//! | 5 | DSL v2 math / trig calls | [`math_calls_are_evaluated`] |
//! | 6 | DSL v2 `if` / `else` | [`if_else_selects_exactly_one_branch`] |
//! | 7 | DSL v2 `for` | [`for_emits_one_pipeline_per_iteration`] |
//! | 8 | DSL v2 `fn` feature macros | [`fn_macro_expands_into_real_feature_steps`] |
//! | 9 | DSL v2 `import` | [`import_pulls_a_module_into_the_current_one`] |
//! | 10 | suppressed pipeline steps (`|> ~fillet(...)`) | [`suppressed_pipe_step_is_kept_but_skipped`] |
//!
//! The new rewriter surface (`delete_feature_step` & friends) cannot appear here: those functions do
//! not exist on the baseline, so they are proven absent by a compile-time probe recorded in
//! `docs/evidence/waves/WP-20.3/acceptance_baseline_compile.log` instead (the same split WP-20.2
//! used).

use std::path::PathBuf;

use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::ModuleAst;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use aether_lang::rewriter::BidirectionalAstRewriter;

fn parse(source: &str) -> ModuleAst {
    parse_aether_module(source).unwrap_or_else(|error| panic!("the fixture must parse: {error}"))
}

fn volume_of(source: &str) -> f64 {
    let ast = parse(source);
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator
        .evaluate(&ast, &kernel)
        .unwrap_or_else(|error| panic!("the fixture must evaluate: {error}"));
    report
        .snapshots
        .last()
        .map(|snapshot| snapshot.volume_after_mm3)
        .expect("at least one snapshot")
}

fn snapshot_count(source: &str) -> usize {
    let ast = parse(source);
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator
        .evaluate(&ast, &kernel)
        .unwrap_or_else(|error| panic!("the fixture must evaluate: {error}"))
        .snapshots
        .len()
}

fn assert_close(actual: f64, expected: f64, rel: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        relative <= rel,
        "{what}: got {actual:.12} vs expected {expected:.12} (relative error {relative:.3e} > {rel:.1e})"
    );
}

/// A scratch `.aether` module on disk, for the `import` case. Absolute paths keep the test
/// independent of the harness working directory.
fn write_scratch_module(name: &str, body: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("wp203_proven_red_{}_{}.aether", name, std::process::id()));
    std::fs::write(&path, body).unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
    path
}

// ---------------------------------------------------------------------------
// 1-3: the bidirectional rewriter writes the wrong number
// ---------------------------------------------------------------------------

/// Defect 1 — `rewrite_param_value` formats the incoming value with the *parameter's* unit suffix
/// without converting into that unit. The GUI/CLI edit surface speaks millimetres, so editing a
/// `2.0in` parameter to 25.4 mm wrote `3.937in` (= 100 mm, the millimetre bound mis-read as inches).
#[test]
fn inch_parameter_rewrite_keeps_the_physical_length() {
    let source = r#"
@param(group = "Body", min = 10mm, max = 100mm)
param len_in = 2.0in;
let plate = extrude(width = len_in, depth = 40.0mm, distance = 5.0mm);
"#;
    let ast = parse(source);
    // The edit surface is millimetres: 25.4 mm is exactly one inch.
    let rewritten = BidirectionalAstRewriter::rewrite_param_value(source, &ast, "len_in", 25.4)
        .expect("rewriting a declared parameter must succeed");
    assert_close(
        volume_of(&rewritten),
        25.4 * 40.0 * 5.0,
        1e-9,
        "a 1 inch plate must stay 1 inch (25.4 mm) after the rewrite",
    );
}

/// Defect 2 — the same lie on the `DirectLiteral` path of `rewrite_step_argument`.
#[test]
fn inch_literal_argument_rewrite_keeps_the_physical_length() {
    let source = r#"
let plate = extrude(width = 2.0in, depth = 40.0mm, distance = 5.0mm);
"#;
    let ast = parse(source);
    let rewritten = BidirectionalAstRewriter::rewrite_step_argument(source, &ast, 0, "width", 25.4)
        .expect("rewriting a literal argument must succeed");
    assert_close(
        volume_of(&rewritten),
        25.4 * 40.0 * 5.0,
        1e-9,
        "a 1 inch literal must stay 1 inch (25.4 mm) after the rewrite",
    );
}

/// Defect 3 — a bare `param` has no declared envelope (`min_declared == false`), and `ast.rs`
/// documents those synthetic bounds as *UI hints only*. Both rewrite paths still clamped to them,
/// so an edit to 500 mm silently became 170 mm and the caller never learned its value was ignored.
#[test]
fn undeclared_bounds_do_not_silently_clamp_an_edit() {
    let source = r#"
param depth = 40.0mm;
let plate = extrude(width = 20.0mm, depth = depth, distance = 5.0mm);
"#;
    let ast = parse(source);
    assert!(
        !ast.params[0].max_declared,
        "the fixture must not declare an upper bound"
    );
    let rewritten = BidirectionalAstRewriter::rewrite_param_value(source, &ast, "depth", 500.0)
        .expect("rewriting a declared parameter must succeed");
    assert_close(
        volume_of(&rewritten),
        20.0 * 500.0 * 5.0,
        1e-9,
        "a value inside a synthetic (undeclared) hint bound must be written as asked",
    );
}

// ---------------------------------------------------------------------------
// 4-9: the DSL v2 statements the plan asks for
// ---------------------------------------------------------------------------

/// `let half = side * 0.5 + 2.0mm;` — a scalar binding, evaluated against the parameter
/// environment and re-used by a later feature argument.
#[test]
fn scalar_let_binds_and_drives_a_feature() {
    let source = r#"
@param(group = "Body", min = 5mm, max = 100mm)
param side = 20.0mm;
let half = side * 0.5 + 2.0mm;
let plate = extrude(width = half * 2.0, depth = 40.0mm, distance = 5.0mm);
"#;
    // half = 20 * 0.5 + 2 = 12 mm, width = 24 mm
    assert_close(volume_of(source), 24.0 * 40.0 * 5.0, 1e-9, "scalar let");
}

/// `sqrt`, `sin`/`cos` (degrees, the DSL's angle convention), `atan2`, `abs`, `min`/`max`, `pi`.
#[test]
fn math_calls_are_evaluated() {
    let source = r#"
let w = sqrt(400.0) * 1.0mm;
let h = (sin(30.0deg) * 2.0 + cos(60.0deg)) * 40.0mm;
let t = atan2(1.0, 1.0) * 180.0 / pi() / 9.0 * 1.0mm;
let plate = extrude(width = w, depth = h, distance = t);
"#;
    // w = 20 mm, h = (0.5 * 2 + 0.5) * 40 = 60 mm, t = 45deg / 9 = 5 mm
    assert_close(volume_of(source), 20.0 * 60.0 * 5.0, 1e-9, "math calls");
}

/// `if` / `else` over a compile-time constant condition keeps exactly one branch.
#[test]
fn if_else_selects_exactly_one_branch() {
    let source = r#"
let thick = 6.0mm;
if thick > 5.0mm {
    let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = thick);
} else {
    let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 1.0mm);
}
"#;
    assert_close(volume_of(source), 20.0 * 10.0 * 6.0, 1e-9, "if branch");
    assert_eq!(snapshot_count(source), 1, "exactly one branch may reach the kernel");
}

/// `for i in 3 { let boss = ...; }` emits one pipeline per iteration, with the loop variable
/// substituted and a per-iteration name suffix.
#[test]
fn for_emits_one_pipeline_per_iteration() {
    let source = r#"
for i in 3 {
    let boss = extrude(width = 10.0mm, depth = 10.0mm, distance = 1.0mm + i * 1.0mm);
}
"#;
    let ast = parse(source);
    let names: Vec<&str> = ast.features.iter().map(|f| f.var_name.as_str()).collect();
    assert_eq!(
        names,
        vec!["boss_0", "boss_1", "boss_2"],
        "one suffixed pipeline per iteration"
    );

    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect("the loop must evaluate");
    let volumes: Vec<f64> = report.snapshots.iter().map(|s| s.volume_after_mm3).collect();
    assert_eq!(volumes.len(), 3);
    for (index, volume) in volumes.iter().enumerate() {
        let height = 1.0 + index as f64;
        assert_close(*volume, 10.0 * 10.0 * height, 1e-9, "loop instance volume");
    }
}

/// `fn pad(len = …, wid = …, d = …) = extrude(…) ;` — a user-defined feature macro expands into
/// real pipeline steps at the call site.
#[test]
fn fn_macro_expands_into_real_feature_steps() {
    let source = r#"
fn pad(len = 20.0mm, wid = 10.0mm, d = 4.0mm) = extrude(width = len, depth = wid, distance = d);

let p = pad();
"#;
    assert_close(volume_of(source), 20.0 * 10.0 * 4.0, 1e-9, "macro defaults");

    let called = r#"
fn pad(len = 20.0mm, wid = 10.0mm, d = 4.0mm) = extrude(width = len, depth = wid, distance = d);

let p = pad(len = 30.0mm, d = 2.0mm);
"#;
    assert_close(volume_of(called), 30.0 * 10.0 * 2.0, 1e-9, "macro arguments");
}

/// `import "<path>";` pulls the macros of another module in, so the importing file can call them.
#[test]
fn import_pulls_a_module_into_the_current_one() {
    let library = r#"
fn stud(dia = 6.0mm, height = 10.0mm) = extrude(width = dia, depth = dia, distance = height);
"#;
    let path = write_scratch_module("lib", library);
    let source = format!(
        r#"
import "{}";
let pin = stud(dia = 8.0mm, height = 12.0mm);
"#,
        path.display()
    );
    assert_close(volume_of(&source), 8.0 * 8.0 * 12.0, 1e-9, "imported macro");
    let _ = std::fs::remove_file(&path);
}

// ---------------------------------------------------------------------------
// 10: suppression
// ---------------------------------------------------------------------------

/// `|> ~fillet(...)` keeps the step in the source but skips it at evaluation time. The positive
/// control (`|> fillet(...)`, same radius) proves the suppressed step really is a no-op rather than
/// a step the kernel happens to ignore.
#[test]
fn suppressed_pipe_step_is_kept_but_skipped() {
    let suppressed = r#"
let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm)
    |> ~fillet(target = edges(convex && axis_max(+Z)), radius = 1.0mm);
"#;
    assert_close(volume_of(suppressed), 20.0 * 10.0 * 5.0, 1e-12, "suppressed fillet");

    let live = r#"
let plate = extrude(width = 20.0mm, depth = 10.0mm, distance = 5.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 1.0mm);
"#;
    let live_volume = volume_of(live);
    assert!(
        live_volume < 20.0 * 10.0 * 5.0 - 0.5,
        "the un-suppressed fillet must really cut the corners: got {live_volume}"
    );
}
