//! WP-S6 (S07/S08/S14): parameter-validation honesty on the DSL surface.
//!
//! These tests pin the rule that an out-of-range or unsupported parameter is an
//! explicit `Err`, never a silently clamped / degraded solid:
//!
//! * S07 — `pattern_circular(count > 32)` and `linear_pattern(count_x/count_y > 16)`
//!   used to be silently clamped (`evaluator.rs` `.clamp(...)`).
//! * S15 — negative or zero primitive dimensions used to build a negative-volume
//!   solid and report success.
//! * S14 — `drill_hole(thread = "M8")` used to emit a plain 9 mm clearance hole
//!   while claiming success.
//!
//! Every test also proves the *valid* neighbouring input still evaluates, so the
//! fix cannot pass by refusing everything.

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

fn evaluate_script(source: &str) -> Result<(), String> {
    let ast = parse_aether_module(source).map_err(|d| format!("parse error: {d}"))?;
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator.evaluate(&ast, &kernel).map(|_| ())
}

fn expect_error(source: &str, what: &str) -> String {
    match evaluate_script(source) {
        Ok(()) => panic!("{what} must be an explicit error, but the evaluation reported success"),
        Err(error) => error,
    }
}

/// S07: `pattern_circular` must refuse a count above its documented maximum
/// instead of silently clamping 48 to 32.
#[test]
fn pattern_count_over_32_is_error() {
    let source = r#"
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 10.0mm)
    |> pattern_circular(count = 48, pcd = 60.0mm, hole_diam = 6.0mm, depth = 12.0mm);
"#;
    let error = expect_error(source, "pattern_circular(count = 48)");
    assert!(
        error.to_lowercase().contains("count"),
        "the error must name the offending argument, got: {error}"
    );
    assert!(
        error.contains("48"),
        "the error must report the requested count, got: {error}"
    );
    assert!(
        error.contains("32"),
        "the error must report the supported maximum, got: {error}"
    );

    // The same geometry at the documented maximum is still valid: the fix must not
    // reject legal patterns.
    let legal = r#"
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 10.0mm)
    |> pattern_circular(count = 32, pcd = 60.0mm, hole_diam = 6.0mm, depth = 12.0mm);
"#;
    evaluate_script(legal).expect("pattern_circular(count = 32) is within the documented maximum and must evaluate");
}

/// S07: `linear_pattern` used to clamp a requested count of 100000 down to 16.
#[test]
fn linear_pattern_count_over_16_is_error() {
    let source = r#"
let plate = box(dx = 200.0mm, dy = 200.0mm, dz = 20.0mm)
    |> linear_pattern(count_x = 100000, count_y = 1, spacing_x = 25.0mm, spacing_y = 25.0mm, hole_diam = 6.0mm, depth = 30.0mm);
"#;
    let error = expect_error(source, "linear_pattern(count_x = 100000)");
    assert!(
        error.to_lowercase().contains("count"),
        "the error must name the offending argument, got: {error}"
    );
    assert!(
        error.contains("100000"),
        "the error must report the requested count, got: {error}"
    );
    assert!(
        error.contains("16"),
        "the error must report the supported maximum, got: {error}"
    );

    let legal = r#"
let plate = box(dx = 200.0mm, dy = 200.0mm, dz = 20.0mm)
    |> linear_pattern(count_x = 16, count_y = 1, spacing_x = 25.0mm, spacing_y = 25.0mm, hole_diam = 6.0mm, depth = 30.0mm);
"#;
    evaluate_script(legal).expect("linear_pattern(count_x = 16) is within the documented maximum and must evaluate");
}

/// S15: negative and zero primitive dimensions must be explicit errors at both
/// layers — the DSL evaluator (argument validation) and the kernel primitives
/// (defence in depth for direct kernel callers).
#[test]
fn negative_dimension_is_error() {
    // ---- evaluator layer: the DSL must refuse the dimension before the kernel sees it.
    let error = expect_error(
        r#"let b = box(dx = -100.0mm, dy = 80.0mm, dz = 50.0mm);"#,
        "box(dx = -100mm)",
    );
    assert!(
        error.contains("dx") || error.contains("box"),
        "the evaluator error must name the primitive/argument, got: {error}"
    );
    assert!(
        error.to_lowercase().contains("positive") || error.contains("> 0"),
        "the evaluator error must state the domain requirement, got: {error}"
    );

    let error = expect_error(
        r#"let c = cylinder(radius = -5.0mm, height = 50.0mm);"#,
        "cylinder(radius = -5mm)",
    );
    assert!(
        error.contains("radius") || error.contains("cylinder"),
        "the evaluator error must name the primitive/argument, got: {error}"
    );

    // zero is not a legal size either (a degenerate solid must not report success).
    let error = expect_error(r#"let b = box(dx = 0.0mm, dy = 80.0mm, dz = 50.0mm);"#, "box(dx = 0mm)");
    assert!(
        error.contains("dx") || error.contains("box"),
        "the zero-dimension error must name the primitive/argument, got: {error}"
    );

    // ---- kernel layer: direct primitive entry points refuse a negative extent.
    let kernel = HybridGeometryKernel::new();
    let error = kernel
        .create_box(-100.0, 80.0, 50.0, "negative_box")
        .expect_err("the analytic kernel must refuse a negative box extent");
    assert!(
        error.contains("-100") || error.contains("dx"),
        "the kernel error must report the offending extent, got: {error}"
    );
    let error = kernel
        .create_cylinder(-5.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "negative_radius")
        .expect_err("the analytic kernel must refuse a negative cylinder radius");
    assert!(
        error.contains("-5") || error.contains("radius"),
        "the kernel error must report the offending radius, got: {error}"
    );

    // ---- regression: positive dimensions still build the expected solid volume.
    let handle = kernel
        .create_box(100.0, 80.0, 50.0, "positive_box")
        .expect("a positive box must still build");
    let metrics = kernel.solid_metrics(handle).expect("metrics");
    assert!(
        (metrics.volume_mm3 - 400_000.0).abs() < 1e-6,
        "positive box volume must stay 400000 mm^3, got {}",
        metrics.volume_mm3
    );
}

/// S14: `thread = "M8"` used to silently degrade to a plain 9 mm clearance hole.
/// It must be an explicit error that names the requested thread and points at the
/// supported modelling route (plain hole + drawing annotation).
#[test]
fn thread_is_rejected_with_hint() {
    let source = r#"
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 20.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], thread = "M8", depth = 25.0mm);
"#;
    let error = expect_error(source, r#"drill_hole(thread = "M8")"#);
    assert!(
        error.to_lowercase().contains("thread"),
        "the error must name the unsupported `thread` semantics, got: {error}"
    );
    assert!(
        error.contains("M8"),
        "the error must report the requested thread, got: {error}"
    );
    assert!(
        error.to_lowercase().contains("not implemented") || error.to_lowercase().contains("plain hole"),
        "the error must hint at the supported alternative (plain hole + annotation), got: {error}"
    );

    // The plain-hole route (what the hint points at) must keep working unchanged.
    let legal = r#"
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 20.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 8.0mm, depth = 25.0mm);
"#;
    evaluate_script(legal).expect("a plain drill_hole without `thread` must keep evaluating");
}

// ---------------------------------------------------------------------------
// S08: non-geometric input validation (unit, duplicate param, @param bounds,
// non-ASCII identifiers).
// ---------------------------------------------------------------------------

/// S08: an unknown unit suffix used to fall through to "dimensionless", which the
/// evaluator then treated as millimetres — a silent unit conversion (`10furlong`
/// became a 10 mm box). It must be a parse error that names the suffix.
#[test]
fn unknown_unit_is_error() {
    let diagnostics = parse_aether_module(r#"let b = box(dx = 10furlong, dy = 10mm, dz = 10mm);"#)
        .expect_err("an unknown unit suffix must be a parse error");
    let error = format!("{diagnostics}");
    assert!(
        error.contains("furlong"),
        "the error must name the unknown suffix, got: {error}"
    );
    assert!(
        error.to_lowercase().contains("unit"),
        "the error must say the problem is the unit suffix, got: {error}"
    );

    // Regression: known units and unitless numbers remain legal.
    parse_aether_module(r#"let b = box(dx = 10mm, dy = 2cm, dz = 0.5m);"#)
        .expect("known unit suffixes must still parse");
    parse_aether_module(r#"let b = box(dx = 10, dy = 10, dz = 10);"#)
        .expect("numbers without a unit suffix must still parse");
}

/// S08: a duplicate `param` name used to overwrite the earlier definition silently.
#[test]
fn duplicate_param_is_error() {
    let source = r#"
@param(group = "G", min = 1mm, max = 100mm) param w = 10.0mm;
@param(group = "G", min = 1mm, max = 100mm) param w = 20.0mm;
let b = box(dx = w, dy = 10mm, dz = 10mm);
"#;
    let error = expect_error(source, "a duplicate @param name");
    assert!(
        error.contains("'w'") || error.contains(" w "),
        "the error must name the duplicated parameter, got: {error}"
    );
    assert!(
        error.to_lowercase().contains("duplicate") || error.to_lowercase().contains("unique"),
        "the error must explain the uniquess requirement, got: {error}"
    );
}

/// S08: `@param(min = ..., max = ...)` bounds were exported to the UI but never
/// enforced by the evaluator; an out-of-range default (or a UI rewrite past the
/// declared bound) must now be an explicit error.
#[test]
fn param_bounds_enforced() {
    let above_max = r#"
@param(group = "G", min = 10mm, max = 20mm) param w = 50.0mm;
let b = box(dx = w, dy = 10mm, dz = 10mm);
"#;
    let error = expect_error(above_max, "@param w default above max");
    assert!(
        error.contains("'w'") || error.contains(" w"),
        "the error must name the out-of-range parameter, got: {error}"
    );
    assert!(
        error.contains("50"),
        "the error must report the offending value, got: {error}"
    );
    assert!(
        error.to_lowercase().contains("outside")
            || error.to_lowercase().contains("range")
            || error.to_lowercase().contains("bound"),
        "the error must explain the declared bound, got: {error}"
    );

    let below_min = r#"
@param(group = "G", min = 10mm, max = 20mm) param w = 5.0mm;
let b = box(dx = w, dy = 10mm, dz = 10mm);
"#;
    let error = expect_error(below_min, "@param w default below min");
    assert!(
        error.contains("5"),
        "the error must report the offending value, got: {error}"
    );

    // Regression: an in-range default still evaluates.
    let legal = r#"
@param(group = "G", min = 10mm, max = 20mm) param w = 15.0mm;
let b = box(dx = w, dy = 10mm, dz = 10mm);
"#;
    evaluate_script(legal).expect("an in-range @param default must keep evaluating");
}

/// S08: identifiers must be ASCII; a non-ASCII character outside comments/strings
/// used to surface as a generic "Unexpected character" with a raw byte and no rule.
#[test]
fn non_ascii_ident_is_error() {
    let diagnostics = parse_aether_module("let 零件 = box(dx = 10mm, dy = 10mm, dz = 10mm);")
        .expect_err("a non-ASCII identifier must be rejected");
    let error = format!("{diagnostics}");
    assert!(
        error.contains("零件"),
        "the error must name the offending non-ASCII character, got: {error}"
    );
    assert!(
        error.to_lowercase().contains("ascii"),
        "the error must state the ASCII-only identifier rule, got: {error}"
    );

    // Regression: non-ASCII text in comments and strings stays legal.
    parse_aether_module("// 中文注释必须继续合法\nlet b = box(dx = 10mm, dy = 10mm, dz = 10mm);")
        .expect("non-ASCII comments must stay legal");
}
