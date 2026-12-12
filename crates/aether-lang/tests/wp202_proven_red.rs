//! WP-20.2 — Proven-Red: the audited `.aether` sketch-language losses, written so that they compile
//! against the **pre-fix** baseline as well.
//!
//! Every test here is deliberately expressed through APIs that already existed before this work
//! package (`parse_aether_module`, `IncrementalDagEvaluator::evaluate`, the `SketchItemAst`
//! `Constraint { scalar }` field), so "red before / green after" is a real behavioural comparison and
//! not a compile error. The baseline commit and the recorded output of each test are in
//! `docs/evidence/waves/WP-20.2/REPORT.md`.
//!
//! The four defect classes:
//!
//! | # | defect | test |
//! |---|--------|------|
//! | 1 | sketch coordinates lose their physical unit (`1in` -> `1.0` mm) | [`sketch_coordinate_units_are_not_dropped`] |
//! | 2 | a negative constraint scalar loses its sign (`-30` -> `+30`) | [`negative_constraint_scalar_keeps_its_sign`] |
//! | 3 | `@param(min = …)` silently ignores an expression bound | [`at_param_bound_expression_is_not_ignored`] |
//! | 4 | a sketch with no usable contour silently becomes a 100 x 80 mm rectangle | [`extrude_without_a_section_does_not_invent_a_100x80_rectangle`] |
//! | 5 | a ring section (circle + inner circle) is not a section at all | [`circle_and_hole_section_reaches_the_kernel`] |
//! | 6 | an over-constrained sketch is not reported (the solve result was dropped) | [`over_constrained_sketch_is_refused`] |

use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::{ModuleAst, SketchItemAst};
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

fn parse(source: &str) -> ModuleAst {
    parse_aether_module(source).unwrap_or_else(|error| panic!("the fixture must parse: {error}"))
}

fn evaluate(source: &str) -> Result<f64, String> {
    let ast = parse(source);
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator
        .evaluate(&ast, &kernel)
        .map(|report| {
            report
                .snapshots
                .last()
                .map(|snapshot| snapshot.volume_after_mm3)
                .unwrap_or(f64::NAN)
        })
        .map_err(|error| error.to_string())
}

fn assert_close(actual: f64, expected: f64, rel: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        relative <= rel,
        "{what}: got {actual:.12} vs expected {expected:.12} (relative error {relative:.3e} > {rel:.1e})"
    );
}

/// Defect 1 — the sketch parser read `TokenKind::Number { value, .. }` and threw the unit away, so a
/// 1 inch square became a 1 mm square: a 25.4x-too-small part with no diagnostic.
#[test]
fn sketch_coordinate_units_are_not_dropped() {
    let source = r#"
sketch sq {
    point p0 = [0.0, 0.0];
    point p1 = [1in, 0.0];
    point p2 = [1in, 1in];
    point p3 = [0.0, 1in];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
}
let b = extrude(sketch = sq, distance = 1in);
"#;
    let volume = evaluate(source).expect("a 1 inch square extruded 1 inch must evaluate");
    // 1 in = 25.4 mm exactly; the baseline produced 1.0 x 1.0 x 25.4 = 25.4 mm^3 (unit dropped).
    assert_close(volume, 25.4 * 25.4 * 25.4, 1e-12, "1in x 1in x 1in square");
}

/// Defect 2 — `distance(p0, p1, -30.0)` recorded `+30.0`: the `Minus` token fell through the
/// argument loop's catch-all arm and only the magnitude reached the solver.
#[test]
fn negative_constraint_scalar_keeps_its_sign() {
    let source = r#"
sketch s {
    point a = [0.0, 0.0] fixed;
    point b = [10.0, 0.0];
    point c = [0.0, 10.0];
    line l0(a, b);
    line l1(b, c);
    line l2(c, a);
    distance(a, b, -30.0);
}
let b = extrude(sketch = s, distance = 10.0mm);
"#;
    let ast = parse(source);
    let scalar = ast.sketches[0]
        .items
        .iter()
        .find_map(|item| match item {
            SketchItemAst::Constraint { kind, scalar, .. } if kind == "distance" => Some(*scalar),
            _ => None,
        })
        .flatten()
        .expect("the distance constraint must record its scalar");
    assert_eq!(
        scalar, -30.0,
        "a negative constraint literal must keep its sign; the baseline recorded +30.0"
    );
    // And the negative length must be refused by the feature instead of being solved as its
    // magnitude: a 30 mm distance is a real, different constraint.
    let error = evaluate(source).expect_err("a negative distance constraint must be refused");
    assert!(
        error.contains("-30"),
        "the refusal must name the written value, got: {error}"
    );
}

/// Defect 3 — `@param(min = base * 0.5)` was dropped: `min`/`max`/`step` only accepted a bare
/// `Expr::Number`, so an expression bound silently left the synthetic default in place
/// (`0.1 * default` / `3.0 * default`) while the model claimed a declared envelope.
#[test]
fn at_param_bound_expression_is_not_ignored() {
    let source = r#"
param base = 40.0mm;
@param(group = "Body", min = base * 0.5, max = base * 2.0) param width = 20.0mm;
let b = box(dx = width, dy = 20.0mm, dz = 10.0mm);
"#;
    let ast = parse(source);
    let width = ast
        .params
        .iter()
        .find(|p| p.name == "width")
        .expect("the width parameter must be declared");
    assert!(
        width.min_declared,
        "a declared @param(min = …) expression must mark the bound as declared"
    );
    assert_close(width.min, 20.0, 1e-12, "@param(min = base * 0.5) with base = 40mm");
    assert_close(width.max, 80.0, 1e-12, "@param(max = base * 2.0) with base = 40mm");
    // The synthetic defaults the baseline used were 20 * 0.1 = 2.0 and 20 * 3.0 = 60.0.
    assert!(
        (width.min - 2.0).abs() > 1e-9,
        "the synthetic 0.1x default must not survive an evaluated expression bound"
    );
}

/// Defect 4 — the audited 100 x 80 mm lie. `extrude` fell back to
/// `vec![[0,0],[w,0],[w,d],[0,d]]` with `width` defaulting to 100 and `depth` to 80 whenever the
/// `sketch` argument did not resolve, so a model with no usable section produced a 80 000 mm^3 block
/// nobody asked for.
#[test]
fn extrude_without_a_section_does_not_invent_a_100x80_rectangle() {
    let no_section = "let b = extrude(distance = 10.0mm);";
    let error = evaluate(no_section).expect_err("extrude without a section must be refused");
    assert!(
        error.contains("sketch") && error.contains("width"),
        "the refusal must say a section (sketch, or width+depth) is required, got: {error}"
    );
    assert!(
        !error.contains("80000"),
        "the refusal must not be a fabricated volume, got: {error}"
    );

    // The documented explicit rectangle form keeps working (it states both dimensions).
    let explicit = "let b = extrude(width = 20.0mm, depth = 20.0mm, distance = 10.0mm);";
    assert_close(
        evaluate(explicit).expect("an explicit width/depth rectangle is a documented form"),
        4000.0,
        1e-12,
        "extrude(width = 20, depth = 20, distance = 10)",
    );

    // An unknown sketch name must be reported as a sketch problem, not as an undefined identifier.
    let unknown = "let b = extrude(sketch = missing_profile, distance = 10.0mm);";
    let error = evaluate(unknown).expect_err("an unknown sketch name must be refused");
    assert!(
        error.contains("'missing_profile'") && error.contains("sketch"),
        "the refusal must name the sketch, got: {error}"
    );
}

/// Defect 5 — a ring section is a circle plus an inner circle. The baseline contour extractor only
/// understood polylines (`line_pairs.len() >= 3`), so a circle-only sketch produced no loop at all and
/// the extruded body never reached the kernel.
#[test]
fn circle_and_hole_section_reaches_the_kernel() {
    let source = r#"
sketch ring {
    point c = [0.0, 0.0] fixed;
    circle outer(c, 50.0) fixed;
    circle inner(c, 30.0) fixed;
}
let b = extrude(sketch = ring, distance = 10.0mm);
"#;
    let volume = evaluate(source).expect("a circle + inner circle section must extrude");
    let exact = std::f64::consts::PI * (50.0 * 50.0 - 30.0 * 30.0) * 10.0;
    assert_close(volume, exact, 1e-9, "ring section (exact annulus)");
}

/// Defect 6 — the solve result was discarded (`let _res = solver.solve(30, 1e-9);`), so a sketch whose
/// constraints contradict each other was extruded anyway.
#[test]
fn over_constrained_sketch_is_refused() {
    let source = r#"
sketch s {
    point a = [0.0, 0.0] fixed;
    point b = [10.0, 0.0];
    point c = [0.0, 10.0];
    line l0(a, b);
    line l1(b, c);
    line l2(c, a);
    distance(a, b, 30.0);
    distance(a, b, 40.0);
}
let b = extrude(sketch = s, distance = 10.0mm);
"#;
    let error = evaluate(source).expect_err("an over-constrained sketch must not be extruded");
    assert!(
        error.contains("over-constrained"),
        "the refusal must name the over-constraint, got: {error}"
    );
}
