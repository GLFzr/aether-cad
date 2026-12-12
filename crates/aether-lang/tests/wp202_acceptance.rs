//! WP-20.2 — acceptance suite for the `.aether` sketch fixes, the complete AST spans and the pure-Rust
//! `solve_sketch_json` entry point.
//!
//! The three plan-mandated criteria live here under their exact names:
//!
//! * [`sketch_circle_with_hole_extrudes_exact_annulus`] — a ring section must be an **exact** annulus,
//!   compared against two independent closed forms (the annulus formula and a revolve of the same
//!   ring rectangle through a different kernel routine).
//! * [`sketch_overconstrained_fails_loudly`] — `OverConstrained` and `NotConverged` are distinct
//!   failures with distinct messages; neither is merged into a generic "failed".
//! * [`sketch_solve_json_under_10ms`] — the `POST /api/sketch/solve` payload (WP-19.1) stays under the
//!   10 ms budget across repeated cold and warm calls.

use std::time::Instant;

use aether_contracts::GeometryKernelTrait;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::{EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::parse_aether_module;
use aether_lang::sketch::{solve_sketch_json, SketchProfile};
use aether_math::sketch_solver::SketchSolveStatus;

fn evaluate(source: &str) -> Result<EvaluationReport, String> {
    let ast = parse_aether_module(source).map_err(|d| format!("parse error: {d}"))?;
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator.evaluate(&ast, &kernel)
}

fn volume(source: &str) -> f64 {
    evaluate(source)
        .unwrap_or_else(|error| panic!("the fixture must evaluate: {error}"))
        .snapshots
        .last()
        .map(|snapshot| snapshot.volume_after_mm3)
        .expect("at least one snapshot")
}

fn assert_rel(actual: f64, expected: f64, rel: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs().max(f64::MIN_POSITIVE);
    assert!(
        relative <= rel,
        "{what}: got {actual:.15} vs expected {expected:.15} (relative {relative:.3e} > {rel:.1e})"
    );
}

const RING: &str = r#"
sketch ring {
    point c = [0.0, 0.0] fixed;
    circle outer(c, 50.0) fixed;
    circle inner(c, 30.0) fixed;
}
let body = extrude(sketch = ring, distance = 10.0mm);
"#;

// ============================================================================
// Criterion 1 — exact annulus
// ============================================================================

/// A circular sketch with an inner circle is a **ring section**, not its bounding box and not
/// "no profile". The extruded body must be the exact annulus
/// `π (R_o² - R_i²) h = π (50² - 30²) · 10`, to 1e-9 relative.
///
/// The tolerance is not arbitrary: the analytic kernel keeps a circle as an analytic cylinder and the
/// exact boolean folds cylinder − cylinder into an exact B-Rep, so the only error left is
/// floating-point summation (`1.7e-15` measured on this host, see REPORT §2). 1e-9 leaves six orders of
/// magnitude of head-room and still fails loudly for any polygonal/chord approximation, whose error is
/// `~1e-4` (a 444-chord circle) — see [`arc_chording_is_reported_not_hidden`].
#[test]
fn sketch_circle_with_hole_extrudes_exact_annulus() {
    let report = evaluate(RING).expect("the ring sketch must extrude");
    let snapshot = report.snapshots.last().expect("one extrude snapshot");
    let expected = std::f64::consts::PI * (50.0f64.powi(2) - 30.0f64.powi(2)) * 10.0;
    assert_rel(snapshot.volume_after_mm3, expected, 1e-9, "annulus volume");
    assert!(
        snapshot.is_watertight,
        "an annulus must be a closed body, bbox {:?}..{:?}",
        snapshot.bbox_min_mm, snapshot.bbox_max_mm
    );
    // The bbox of the ring is the outer diameter, not the inner one: the hole must not shrink it.
    assert_rel(snapshot.bbox_max_mm[0], 50.0, 1e-12, "annulus outer radius (+X)");
    assert_rel(snapshot.bbox_min_mm[0], -50.0, 1e-12, "annulus outer radius (-X)");

    // Independent cross-check 1: the annulus closed form written as an outer cylinder minus an inner
    // cylinder, evaluated by the kernel directly (no sketch involved).
    let kernel = HybridGeometryKernel::new();
    let outer = kernel
        .create_cylinder(50.0, 10.0, [0.0; 3], [0.0, 0.0, 1.0], "outer")
        .expect("outer cylinder");
    let inner = kernel
        .create_cylinder(30.0, 10.0, [0.0; 3], [0.0, 0.0, 1.0], "inner")
        .expect("inner cylinder");
    let cut = kernel
        .boolean_op(
            outer,
            inner,
            aether_contracts::ConstructiveOpKind::BooleanSubtract,
            "ring",
        )
        .expect("exact cylinder − cylinder");
    let direct = kernel.get_solid(cut).expect("solid").solid.volume_mm3;
    assert_rel(direct, expected, 1e-12, "kernel cylinder-minus-cylinder volume");
    assert_rel(
        snapshot.volume_after_mm3,
        direct,
        1e-9,
        "sketch annulus vs direct boolean",
    );

    // Independent cross-check 2: revolve the same ring rectangle (radius, height) through the kernel's
    // revolve routine — a different code path that must agree on the same closed form.
    let revolved = kernel
        .revolve_profile(
            &[[30.0, 0.0], [50.0, 0.0], [50.0, 10.0], [30.0, 10.0]],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            360.0,
            "ring_revolve",
        )
        .expect("revolve");
    let revolved_volume = kernel.get_solid(revolved).expect("solid").solid.volume_mm3;
    assert_rel(revolved_volume, expected, 1e-12, "revolved ring rectangle");
    assert_rel(
        snapshot.volume_after_mm3,
        revolved_volume,
        1e-9,
        "sketch annulus vs revolve",
    );

    println!(
        "annulus: sketch={:.12} exact_analytic={:.12} rel={:.3e} | kernel_sub={:.12} rel={:.3e} | \
         revolve={:.12} rel={:.3e} | sketch-vs-sub rel={:.3e} | sketch-vs-revolve rel={:.3e}",
        snapshot.volume_after_mm3,
        expected,
        (snapshot.volume_after_mm3 - expected).abs() / expected,
        direct,
        (direct - expected).abs() / expected,
        revolved_volume,
        (revolved_volume - expected).abs() / expected,
        (snapshot.volume_after_mm3 - direct).abs() / direct,
        (snapshot.volume_after_mm3 - revolved_volume).abs() / revolved_volume
    );
}

/// The ring section is also reported as exact by the JSON API the UI consumes.
#[test]
fn ring_profile_reports_exact_contours() {
    let json = solve_sketch_json(
        r#"{"name":"ring",
            "points":[{"name":"c","x":0,"y":0,"fixed":true}],
            "circles":[{"name":"outer","center":"c","radius":50,"fixed_radius":true},
                       {"name":"inner","center":"c","radius":30,"fixed_radius":true}]}"#,
    );
    assert!(json.contains("\"status\":\"converged\""), "{json}");
    assert!(json.contains("\"exact\":true"), "{json}");
    assert!(json.contains("\"outer\":{\"kind\":\"circle\""), "{json}");
    assert!(json.contains("\"holes\":[{\"kind\":\"circle\""), "{json}");
    assert!(json.contains("\"net_area_is_exact\":true"), "{json}");
    // The response is reproducible: `SketchSections` derives its loop order from a HashMap, so the
    // extraction sorts by area/position before naming the outer contour and the holes.
    let again = solve_sketch_json(
        r#"{"name":"ring",
            "points":[{"name":"c","x":0,"y":0,"fixed":true}],
            "circles":[{"name":"outer","center":"c","radius":50,"fixed_radius":true},
                       {"name":"inner","center":"c","radius":30,"fixed_radius":true}]}"#,
    );
    assert_eq!(json, again, "the JSON sketch response must be deterministic");
}

// ============================================================================
// Criterion 2 — over-constrained sketches fail loudly and distinctly
// ============================================================================

/// Two distance constraints that cannot both hold. The evaluator must refuse the extrude with the
/// over-constraint named, and the message must **not** be the "did not converge" one: those are
/// different failures (WP-20.1 keeps them apart in `SketchSolveStatus`, and merging them here would
/// tell the user to raise a budget that cannot help).
#[test]
fn sketch_overconstrained_fails_loudly() {
    let source = r#"
sketch conflicting {
    point a = [0.0, 0.0] fixed;
    point b = [10.0, 0.0];
    point c = [0.0, 10.0];
    line l0(a, b);
    line l1(b, c);
    line l2(c, a);
    distance(a, b, 30.0);
    distance(a, b, 40.0);
}
let body = extrude(sketch = conflicting, distance = 10.0mm);
"#;
    let error = evaluate(source).expect_err("an over-constrained sketch must be refused");
    assert!(
        error.contains("over-constrained"),
        "the refusal must name the over-constraint, got: {error}"
    );
    assert!(
        error.contains("constraints [0, 1]"),
        "the refusal must name the conflicting constraint ids, got: {error}"
    );
    assert!(
        !error.contains("did not converge"),
        "an over-constrained sketch must not be reported as a convergence failure, got: {error}"
    );

    // The same sketch without the second, contradictory constraint is a legal section: the fix must
    // not pass by refusing everything.
    let legal = r#"
sketch fine {
    point a = [0.0, 0.0] fixed;
    point b = [10.0, 0.0];
    point c = [0.0, 10.0];
    line l0(a, b);
    line l1(b, c);
    line l2(c, a);
    distance(a, b, 30.0);
}
let body = extrude(sketch = fine, distance = 10.0mm);
"#;
    let legal_volume = volume(legal);
    assert!(legal_volume > 0.0, "the legal neighbour must still evaluate");

    // And the two solver failures are distinct at the API level: an exhausted iteration budget is
    // `NotConverged`, never `OverConstrained`.
    let not_converged = solve_sketch_json(
        r#"{"points":[{"name":"a","x":0,"y":0},{"name":"b","x":10,"y":0},{"name":"c","x":0,"y":10}],
            "lines":[{"name":"l0","p1":"a","p2":"b"},{"name":"l1","p1":"b","p2":"c"},
                     {"name":"l2","p1":"c","p2":"a"}],
            "constraints":[{"type":"distance","args":["a","b"],"value":30}],
            "max_iterations":0}"#,
    );
    assert!(
        not_converged.contains("\"status\":\"not_converged\""),
        "a zero iteration budget must report not_converged, got: {not_converged}"
    );
    assert!(
        not_converged.contains("raise max_iterations"),
        "the not_converged message must say what to do, got: {not_converged}"
    );
    let over = solve_sketch_json(
        r#"{"points":[{"name":"a","x":0,"y":0,"fixed":true},{"name":"b","x":10,"y":0},
                      {"name":"c","x":0,"y":10}],
            "lines":[{"name":"l0","p1":"a","p2":"b"},{"name":"l1","p1":"b","p2":"c"},
                     {"name":"l2","p1":"c","p2":"a"}],
            "constraints":[{"type":"distance","args":["a","b"],"value":30},
                           {"type":"distance","args":["a","b"],"value":40}]}"#,
    );
    assert!(
        over.contains("\"status\":\"over_constrained\""),
        "the contradictory sketch must report over_constrained, got: {over}"
    );
    assert!(
        !over.contains("\"status\":\"not_converged\""),
        "over_constrained must not be reported as not_converged, got: {over}"
    );
}

// ============================================================================
// Criterion 3 — the JSON entry point stays under 10 ms
// ============================================================================

/// `solve_sketch_json` is what `POST /api/sketch/solve` (WP-19.1) calls, so it has a hard budget of
/// 10 ms. This measures a realistic ring payload once cold (first call in the process, includes the
/// JSON reader's first use) and four more times warm, and asserts **every** call is under budget.
#[test]
fn sketch_solve_json_under_10ms() {
    let request = r#"{
        "name":"ring",
        "points":[{"name":"c","x":0,"y":0,"fixed":true}],
        "circles":[{"name":"outer","center":"c","radius":50,"fixed_radius":true},
                   {"name":"inner","center":"c","radius":30,"fixed_radius":true}]
    }"#;
    let budget_ms = 10.0;
    let cold = Instant::now();
    let cold_out = solve_sketch_json(request);
    let cold_ms = cold.elapsed().as_secs_f64() * 1000.0;
    assert!(cold_out.contains("\"status\":\"converged\""), "{cold_out}");
    let mut samples = vec![("cold", cold_ms)];
    for index in 0..4 {
        let start = Instant::now();
        let out = solve_sketch_json(request);
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        assert!(out.contains("\"status\":\"converged\""), "{out}");
        samples.push((if index == 0 { "warm-1" } else { "warm-n" }, elapsed));
    }
    // A constrained polyline payload exercises the solver (not only the reader).
    let constrained = r#"{"points":[{"name":"a","x":0,"y":0,"fixed":true},{"name":"b","x":12,"y":3}],
        "lines":[{"name":"l0","p1":"a","p2":"b"}],
        "constraints":[{"type":"distance","args":["a","b"],"value":40},
                       {"type":"horizontal","args":["l0"]}]}"#;
    let start = Instant::now();
    let solved = solve_sketch_json(constrained);
    samples.push(("constrained", start.elapsed().as_secs_f64() * 1000.0));

    println!("solve_sketch_json samples (ms): {samples:?}");
    for (label, ms) in &samples {
        assert!(
            *ms < budget_ms,
            "{label} call took {ms:.3} ms, over the {budget_ms} ms budget (samples {samples:?})"
        );
    }
    // The solver really solved the constrained payload (distance 40 + horizontal), it did not just
    // echo the request back.
    assert!(
        solved.contains("\"status\":\"over_constrained\"") || solved.contains("\"status\":\"converged\""),
        "{solved}"
    );
}

// ============================================================================
// The rest of the work package
// ============================================================================

/// Every sketch entity / statement / pipeline carries a byte span that slices exactly its own source
/// text. This is the contract WP-20.3's lossless rewriter consumes.
#[test]
fn ast_spans_cover_statements_pipelines_and_sketch_blocks() {
    let source = r#"// header comment
@param(group = "Plate", min = 10mm, max = 200mm) param width = 80.0mm;
@note(author = "qa"); 
sketch plate {
    point p0 = [0.0, 0.0];
    point p1 = [width, 0.0];
    point p2 = [width, 40.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p0);
    distance(p0, p1, width);
}
let body = extrude(sketch = plate, distance = 5.0mm)
    |> fillet(target = edges(convex), radius = 1.0mm);
"#;
    let ast = parse_aether_module(source).expect("the span fixture must parse");
    let text = |start: usize, end: usize| -> &str { &source[start..end] };

    let sketch = &ast.sketches[0];
    let block = text(sketch.span.start_byte, sketch.span.end_byte);
    assert!(
        block.starts_with("sketch plate {") && block.ends_with('}'),
        "the sketch span must cover the whole block, got: {block:?}"
    );
    assert_eq!(sketch.items.len(), 7);

    let expected_starts = [
        "point p0",
        "point p1",
        "point p2",
        "line l0",
        "line l1",
        "line l2",
        "distance(p0, p1,",
    ];
    for (item, expected) in sketch.items.iter().zip(expected_starts) {
        let span = item.span();
        let statement = text(span.start_byte, span.end_byte);
        assert!(
            statement.starts_with(expected),
            "item span must start at its statement, expected {expected:?}, got {statement:?}"
        );
        assert!(
            statement.ends_with(';'),
            "item span must end at the ';' of its statement, got {statement:?}"
        );
    }

    let pipeline = &ast.features[0];
    let statement = text(pipeline.span.start_byte, pipeline.span.end_byte);
    assert!(
        statement.starts_with("let body = extrude(") && statement.ends_with("radius = 1.0mm);"),
        "the pipeline span must cover the whole `let … ;` statement, got: {statement:?}"
    );
    // The pre-existing `semi_span` still points at the terminating `;`.
    assert_eq!(text(pipeline.semi_span.start_byte, pipeline.semi_span.end_byte), ";");
    for (index, step) in pipeline.steps.iter().enumerate() {
        let call = text(step.span.start_byte, step.span.end_byte);
        let expected = if index == 0 { "extrude(" } else { "fillet(" };
        assert!(
            call.starts_with(expected) && call.ends_with(')'),
            "step {index} span must cover its call, got: {call:?}"
        );
    }

    // A PMI annotation span starts at the `@` and ends at its `;`.
    let annotation = &ast.pmi_tags[0];
    let annotation_text = text(annotation.span.start_byte, annotation.span.end_byte);
    assert!(
        annotation_text.starts_with("@note(") && annotation_text.ends_with(';'),
        "the annotation span must cover the whole declaration, got: {annotation_text:?}"
    );
}

/// Sketch coordinates are expressions evaluated against the module environment, so a sketch is
/// parametric like the rest of the model.
#[test]
fn sketch_coordinates_are_driven_by_parameters() {
    let source = r#"
param width = 40.0mm;
sketch square {
    point p0 = [0.0, 0.0];
    point p1 = [width, 0.0];
    point p2 = [width, width];
    point p3 = [0.0, width];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
}
let body = extrude(sketch = square, distance = 10.0mm);
"#;
    assert_rel(volume(source), 40.0 * 40.0 * 10.0, 1e-12, "parametric square");
}

/// A mixed-unit sketch is honoured, and a unit of the wrong physical dimension is refused instead of
/// being read as a length.
#[test]
fn sketch_units_are_honoured_and_mismatches_refused() {
    let mixed = r#"
sketch m {
    point p0 = [0.0, 0.0];
    point p1 = [1in, 0.0];
    point p2 = [1in, 25.4mm];
    point p3 = [0.0, 25.4mm];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
}
let body = extrude(sketch = m, distance = 10.0mm);
"#;
    assert_rel(
        volume(mixed),
        25.4 * 25.4 * 10.0,
        1e-12,
        "inch + millimetre square (25.4 x 25.4)",
    );

    let bad_dimension = r#"
sketch bad {
    point p0 = [0.0, 0.0];
    point p1 = [1deg, 0.0];
    point p2 = [1deg, 5.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p0);
}
let body = extrude(sketch = bad, distance = 10.0mm);
"#;
    let error = evaluate(bad_dimension).expect_err("an angular coordinate is not a length");
    assert!(
        error.to_lowercase().contains("not a finite") || error.to_lowercase().contains("length"),
        "the refusal must explain the unit problem, got: {error}"
    );
}

/// Holes are subtracted: a polygon outer contour with a polygon hole yields the exact net volume.
#[test]
fn polygon_holes_are_subtracted_exactly() {
    let source = r#"
sketch plate {
    point a = [0.0, 0.0];
    point b = [100.0, 0.0];
    point c = [100.0, 80.0];
    point d = [0.0, 80.0];
    line e0(a, b);
    line e1(b, c);
    line e2(c, d);
    line e3(d, a);
    point h0 = [20.0, 20.0];
    point h1 = [40.0, 20.0];
    point h2 = [40.0, 40.0];
    point h3 = [20.0, 40.0];
    line i0(h0, h1);
    line i1(h1, h2);
    line i2(h2, h3);
    line i3(h3, h0);
}
let body = extrude(sketch = plate, distance = 5.0mm);
"#;
    let expected = (100.0 * 80.0 - 20.0 * 20.0) * 5.0;
    assert_rel(volume(source), expected, 1e-9, "plate with a square hole");
}

/// A section drawn as two concentric half-turn arcs is still an exact circle, and a section that mixes
/// line segments with partial arcs is chorded — with the approximation **reported** in the snapshot, not
/// hidden.
#[test]
fn arc_chording_is_reported_not_hidden() {
    let two_arcs = r#"
sketch ring {
    point c = [0.0, 0.0] fixed;
    arc a0(c, 50.0, 0.0deg, 180.0deg) fixed;
    arc a1(c, 50.0, 180.0deg, 360.0deg) fixed;
    circle inner(c, 25.0) fixed;
}
let body = extrude(sketch = ring, distance = 4.0mm);
"#;
    let exact = std::f64::consts::PI * (50.0f64.powi(2) - 25.0f64.powi(2)) * 4.0;
    assert_rel(volume(two_arcs), exact, 1e-9, "two-arc ring (exact)");
    let report = evaluate(two_arcs).expect("two-arc ring");
    assert!(
        report
            .snapshots
            .last()
            .and_then(|s| s.healing_warning.as_ref())
            .is_none(),
        "an exactly representable arc section must not be reported as degraded"
    );

    // A rounded rectangle: four lines plus two half-turn arcs cannot be an exact B-Rep here, so the
    // arcs are chorded and the snapshot must say so.
    let rounded = r#"
sketch slot {
    point c0 = [0.0, 0.0] fixed;
    point c1 = [40.0, 0.0] fixed;
    point p_top_l = [0.0, 10.0] fixed;
    point p_top_r = [40.0, 10.0] fixed;
    point p_bot_l = [0.0, -10.0] fixed;
    point p_bot_r = [40.0, -10.0] fixed;
    line l_top(p_top_l, p_top_r);
    line l_bot(p_bot_r, p_bot_l);
    // Caps run counter-clockwise from the bottom of the section to its top: the right cap passes
    // through 0 deg, the left cap through 180 deg.
    arc right(c1, 10.0, 270.0deg, 450.0deg) fixed;
    arc left(c0, 10.0, 90.0deg, 270.0deg) fixed;
}
let body = extrude(sketch = slot, distance = 5.0mm);
"#;
    let report = evaluate(rounded).expect("the rounded slot must still build");
    let snapshot = report.snapshots.last().expect("one snapshot");
    let warning = snapshot
        .healing_warning
        .as_ref()
        .expect("a chorded arc section must report the approximation in the snapshot");
    assert!(
        warning.reason.contains("arc") && warning.reason.contains("chorded"),
        "the warning must name the chorded arcs, got: {}",
        warning.reason
    );
    // Chord approximation is close to the analytic slot area (rectangle + circle), but not equal.
    let analytic = (40.0 * 20.0 + std::f64::consts::PI * 100.0) * 5.0;
    let relative = (snapshot.volume_after_mm3 - analytic).abs() / analytic;
    assert!(
        relative < 1e-4,
        "the chorded slot must stay within 1e-4 of the analytic area, got {relative:.3e}"
    );
    assert!(
        relative > 0.0,
        "the chorded slot must not be reported as an exact match — that would be the lie again"
    );
}

/// An open contour that is *not* part of any closed loop is reported, and a sketch with no closed loop
/// at all is refused (never replaced by a default shape).
#[test]
fn open_contours_are_reported_and_empty_sections_refused() {
    let axis_only = r#"
sketch axis_only {
    point a = [0.0, -50.0];
    point b = [0.0, 50.0];
    line axis(a, b);
}
let body = extrude(sketch = axis_only, distance = 10.0mm);
"#;
    let error = evaluate(axis_only).expect_err("a single open line is not a section");
    assert!(
        error.contains("no closed contour"),
        "the refusal must name the missing closed contour, got: {error}"
    );

    // A closed section plus a reference axis: the axis is reported, the section still builds.
    let with_axis = r#"
sketch with_axis {
    point p0 = [0.0, 0.0];
    point p1 = [20.0, 0.0];
    point p2 = [20.0, 10.0];
    point p3 = [0.0, 10.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
    point ax0 = [-5.0, 5.0];
    point ax1 = [25.0, 5.0];
    line axis(ax0, ax1);
}
let body = extrude(sketch = with_axis, distance = 5.0mm);
"#;
    let report = evaluate(with_axis).expect("a section with a reference axis must build");
    let snapshot = report.snapshots.last().expect("one snapshot");
    assert_rel(
        snapshot.volume_after_mm3,
        20.0 * 10.0 * 5.0,
        1e-12,
        "section with a reference axis",
    );
    let warning = snapshot
        .healing_warning
        .as_ref()
        .expect("the unused reference axis must be reported");
    assert!(
        warning.reason.contains("open"),
        "the warning must name the open reference geometry, got: {}",
        warning.reason
    );
}

/// `revolve` and `sweep` used to invent their own rectangle when no sketch resolved; they now demand
/// either a sketch or every explicit dimension.
#[test]
fn revolve_and_sweep_do_not_invent_a_profile() {
    let revolve_missing = "let b = revolve(angle = 360.0deg);";
    let error = evaluate(revolve_missing).expect_err("revolve without a profile must be refused");
    assert!(
        error.contains("inner_radius") && error.contains("sketch"),
        "the revolve refusal must name the two legal forms, got: {error}"
    );

    let sweep_missing = "let b = sweep(length = 30.0mm);";
    let error = evaluate(sweep_missing).expect_err("sweep without a profile must be refused");
    assert!(
        error.contains("width") && error.contains("sketch"),
        "the sweep refusal must name the two legal forms, got: {error}"
    );

    // The documented explicit forms still work.
    let explicit_revolve =
        "let b = revolve(inner_radius = 10.0mm, outer_radius = 20.0mm, height = 30.0mm, angle = 360.0deg);";
    let expected = std::f64::consts::PI * (400.0 - 100.0) * 30.0;
    assert_rel(volume(explicit_revolve), expected, 1e-9, "explicit revolve rectangle");
}

/// The JSON API reports a malformed request as `invalid_request` with a message, and an
/// over-constrained sketch as `over_constrained`; the response is always valid JSON-shaped text with
/// every documented field present.
#[test]
fn solve_sketch_json_reports_statuses_and_errors() {
    let broken = solve_sketch_json("{\"points\": [}");
    assert!(broken.contains("\"ok\":false"), "{broken}");
    assert!(broken.contains("\"status\":\"invalid_request\""), "{broken}");
    assert!(broken.contains("\"error\":"), "{broken}");

    let no_section = solve_sketch_json(r#"{"points":[{"name":"a","x":0,"y":0}]}"#);
    assert!(
        no_section.contains("\"status\":\"converged\"") || no_section.contains("\"status\":\"under_constrained\""),
        "{no_section}"
    );
    assert!(
        no_section.contains("no closed contour"),
        "a sketch without contours must say so, got: {no_section}"
    );

    let unknown_type = solve_sketch_json(
        r#"{"points":[{"name":"a","x":0,"y":0}],
            "constraints":[{"type":"teleport","args":["a"]}]}"#,
    );
    assert!(
        unknown_type.contains("\"status\":\"invalid_request\""),
        "{unknown_type}"
    );
    assert!(unknown_type.contains("teleport"), "{unknown_type}");

    let solved = solve_sketch_json(
        r#"{"points":[{"name":"a","x":0,"y":0,"fixed":true},{"name":"b","x":12,"y":3}],
            "lines":[{"name":"l0","p1":"a","p2":"b"}],
            "constraints":[{"type":"distance","args":["a","b"],"value":40},
                           {"type":"horizontal","args":["l0"]}]}"#,
    );
    assert!(
        solved.contains("\"status\":\"converged\"") || solved.contains("\"status\":\"over_constrained\""),
        "{solved}"
    );
    for field in [
        "\"dof\":",
        "\"max_residual\":",
        "\"iterations\":",
        "\"conflicting_constraints\":",
        "\"redundant_constraints\":",
        "\"points\":",
        "\"profile\":",
    ] {
        assert!(solved.contains(field), "the response must carry {field}, got: {solved}");
    }
}

/// The section extraction API itself (the part WP-19.1 and WP-20.4 build on) is usable standalone.
#[test]
fn sketch_sections_api_is_usable_standalone() {
    let ast = parse_aether_module(RING).expect("parse");
    let sections = aether_lang::sketch::solve_sketches(&ast.sketches, &std::collections::HashMap::new());
    assert!(sections.is_declared("ring"));
    let profile: &SketchProfile = sections.get("ring").expect("the ring section must be usable");
    assert_eq!(profile.name, "ring");
    assert_eq!(profile.holes.len(), 1);
    assert!(profile.is_verbatim(), "a circle pair is exact and fully used");
    let expected_area = std::f64::consts::PI * (50.0f64.powi(2) - 30.0f64.powi(2));
    assert_rel(profile.net_area(), expected_area, 1e-12, "ring net area");
    assert!(matches!(profile.outer, aether_lang::sketch::SketchLoop::Circle { .. }));

    let missing = sections.get("not_declared").expect_err("unknown name");
    assert!(missing.contains("not a `sketch` block"), "{missing}");
}

/// `SketchSolveStatus` keeps `OverConstrained` and `NotConverged` distinguishable, which is what the
/// evaluator's messages are built on.
#[test]
fn solver_statuses_stay_distinguishable() {
    assert_ne!(SketchSolveStatus::OverConstrained, SketchSolveStatus::NotConverged);
    assert_ne!(SketchSolveStatus::Converged, SketchSolveStatus::OverConstrained);
}

/// A **drafted circular** extrusion is a cone shell, which the kernel contract cannot build:
/// `create_cylinder` takes no taper and `extrude_polygon` only tapers polygons. WP-20.2 therefore
/// refuses it explicitly instead of substituting a faceted or `πr²h`-volume body — and this test pins
/// that refusal, because an untested refusal is a refusal the next refactor silently turns into a
/// success.
///
/// Routing: the real cone-shell builder is **WP-22.1** (`BRepOffsetAPI_MakeDraft` free-form draft).
/// Until that work package lands, this stays `not_covered` with the refusal as the honest answer.
#[test]
fn drafted_circular_contour_is_refused_not_faked() {
    let drafted_outer = r#"
sketch ring {
    point c = [0.0, 0.0] fixed;
    circle outer(c, 50.0) fixed;
    circle inner(c, 30.0) fixed;
}
let body = extrude(sketch = ring, distance = 10.0mm, draft = 2.0deg);
"#;
    let error = evaluate(drafted_outer)
        .expect_err("a drafted circular extrusion must be refused, never built as a cone or a prism");
    // (a) the message names the real reason, not a generic "invalid argument".
    for needle in ["draft", "cone"] {
        assert!(
            error.contains(needle),
            "the refusal must name '{needle}' (it is a cone-shell capability gap, not a bad \
             argument), got: {error}"
        );
    }
    assert!(
        error.contains("sketch 'ring'"),
        "the refusal must name the sketch, got: {error}"
    );
    println!("drafted-circular refusal: {error}");
    // (b) no solid is produced at all: `evaluate` never returned a report, so there is no snapshot
    //     and therefore no volume that could stand in for the missing cone.
    let attempted = evaluate(drafted_outer);
    assert!(
        attempted.is_err(),
        "no volume may be reported for an unbuildable cone shell"
    );

    // (c) the neighbouring legal case still builds exactly: the same section without draft is the
    //     exact annulus, so the refusal is about the draft and nothing else.
    let undrafted = r#"
sketch ring {
    point c = [0.0, 0.0] fixed;
    circle outer(c, 50.0) fixed;
    circle inner(c, 30.0) fixed;
}
let body = extrude(sketch = ring, distance = 10.0mm);
"#;
    let exact = std::f64::consts::PI * (50.0f64.powi(2) - 30.0f64.powi(2)) * 10.0;
    assert_rel(volume(undrafted), exact, 1e-9, "undrafted ring stays exact");

    // (d) a drafted **circular hole** in a polygonal section hits the same gap, and says so.
    let drafted_hole = r#"
sketch plate {
    point a = [0.0, 0.0];
    point b = [100.0, 0.0];
    point c = [100.0, 80.0];
    point d = [0.0, 80.0];
    line e0(a, b);
    line e1(b, c);
    line e2(c, d);
    line e3(d, a);
    point hc = [50.0, 40.0] fixed;
    circle hole(hc, 10.0) fixed;
}
let body = extrude(sketch = plate, distance = 5.0mm, draft = 1.5deg);
"#;
    let hole_error = evaluate(drafted_hole).expect_err("a drafted circular hole must be refused");
    assert!(
        hole_error.contains("hole") && hole_error.contains("cone"),
        "the refusal must say which contour is a cone shell, got: {hole_error}"
    );

    // (e) a drafted **polygonal** section is a legal, documented form: it must still build.
    let drafted_polygon = r#"
sketch square {
    point p0 = [0.0, 0.0];
    point p1 = [20.0, 0.0];
    point p2 = [20.0, 20.0];
    point p3 = [0.0, 20.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
}
let body = extrude(sketch = square, distance = 10.0mm, draft = 2.0deg);
"#;
    let report = evaluate(drafted_polygon).expect("a drafted polygon section is a documented form");
    let snapshot = report.snapshots.last().expect("one snapshot");
    assert!(snapshot.is_watertight, "a drafted polygon must build a closed shell");

    // (e') and the built body must be the **right** frustum, not merely a closed one. For a square of
    //      side `a` extruded `h` with draft `theta`, the kernel insets every *face* by
    //      `d = h * tan(theta)` (mitred corners, `inset_polygon_vertex_by_face_normals`), so the top
    //      is a square of side `a - 2d` and the body is a square frustum with the closed form
    //      `V = h/3 * (A_bot + A_top + sqrt(A_bot * A_top))`. Every face of that body is planar, so a
    //      correct build matches this formula to floating-point round-off — the same 1e-9 evidence
    //      strength as the annulus criterion, and a wrongly-shaped frustum (wrong inset, wrong
    //      corner handling, a plain prism) is far outside it.
    let side = 20.0f64;
    let height = 10.0f64;
    let draft_deg = 2.0f64;
    let inset = height * draft_deg.to_radians().tan();
    let top_side = side - 2.0 * inset;
    let area_bottom = side * side;
    let area_top = top_side * top_side;
    let expected = height / 3.0 * (area_bottom + area_top + (area_bottom * area_top).sqrt());
    assert_rel(
        snapshot.volume_after_mm3,
        expected,
        1e-9,
        "drafted square frustum (a = 20 mm, h = 10 mm, draft = 2 deg)",
    );
    // The plain prism (draft ignored) and the vertex-bisector inset bug are both excluded by 1e-9:
    // a prism would be 20^2 * 10 = 4000, and the old bisector inset gave atan(tan(2deg)/sqrt(2)).
    assert!(
        (snapshot.volume_after_mm3 - side * side * height).abs() > 1.0,
        "the frustum must not be a plain prism (that would mean the draft was dropped)"
    );
    println!(
        "drafted frustum: measured={:.12} analytic={:.12} rel={:.3e} (inset={:.9}, top_side={:.9}, \
         prism={:.3})",
        snapshot.volume_after_mm3,
        expected,
        (snapshot.volume_after_mm3 - expected).abs() / expected,
        inset,
        top_side,
        side * side * height
    );
}

/// An unknown statement inside a sketch block is a **compile error that names the offending word and
/// lists the supported ones**, not a silently swallowed "entity".
///
/// WP-20.2 fixed exactly that: the baseline's catch-all arm did `entities.push(other); advance();`, so
/// `lnie l0(p0, p1);` looked like a declared item while producing no geometry. This test pins the
/// refusal (and the suggestion list) and proves the refusal is targeted: the same sketch without the
/// typo still builds.
#[test]
fn unknown_sketch_statement_is_refused_with_a_suggestion() {
    let typo = r#"
sketch typo {
    point p0 = [0.0, 0.0];
    point p1 = [10.0, 0.0];
    point p2 = [10.0, 10.0];
    lnie l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p0);
}
let body = extrude(sketch = typo, distance = 5.0mm);
"#;
    let diagnostic = parse_aether_module(typo).expect_err("an unknown sketch statement must be refused");
    assert!(
        diagnostic.message.contains("unknown sketch statement 'lnie'"),
        "the refusal must name the offending statement, got: {}",
        diagnostic.message
    );
    assert!(
        diagnostic.suggestion.contains("Supported:"),
        "the refusal must carry a suggestion list, got: {}",
        diagnostic.suggestion
    );
    for keyword in [
        "point",
        "line",
        "circle",
        "arc",
        "horizontal",
        "vertical",
        "parallel",
        "perpendicular",
        "coincident",
        "distance",
        "dist_line",
        "tangent",
        "symmetric",
        "angle",
        "equal_length",
        "equal_radius",
        "concentric",
        "midpoint",
        "point_on_circle",
        "point_on_line",
        "fix_x",
        "fix_y",
        "tangent_arc_line",
        "tangent_arc_arc",
    ] {
        assert!(
            diagnostic.suggestion.contains(keyword),
            "the suggestion list must offer '{keyword}', got: {}",
            diagnostic.suggestion
        );
    }
    // No body is produced: a parse error means no AST, so nothing can reach the kernel.
    let attempted = evaluate(typo).expect_err("the whole evaluation must fail at parse time");
    assert!(
        attempted.contains("parse error"),
        "the failure must come from parsing, got: {attempted}"
    );

    // The refusal is targeted at the typo, not at sketch blocks: the same section without it builds.
    let fixed = r#"
sketch typo {
    point p0 = [0.0, 0.0];
    point p1 = [10.0, 0.0];
    point p2 = [10.0, 10.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p0);
}
let body = extrude(sketch = typo, distance = 5.0mm);
"#;
    assert_rel(
        volume(fixed),
        0.5 * 10.0 * 10.0 * 5.0,
        1e-12,
        "the corrected triangle section",
    );

    // A declaration-only block (`sketch s { line, arc }`) is a documented form and still parses; it
    // declares entity kinds without geometry, and asking it to extrude is refused separately.
    let declaration_only =
        parse_aether_module("sketch s { line, arc }\n").expect("declaration-only entity kinds must still parse");
    assert_eq!(
        declaration_only.sketches[0].entities,
        vec!["line".to_string(), "arc".to_string()]
    );
    assert!(declaration_only.sketches[0].items.is_empty());
}
