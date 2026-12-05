//! WP-S4 (register S09 / A01 / A03): geometric invariants on the evaluator surface.
//!
//! The invariant layer lives in `aether_lang::evaluator` (not in the OCCT-only feature module), so
//! these tests run against the **default build** exactly like the product does. Each test pins one
//! of the three audited silent-error classes:
//!
//! * S09 — a fillet whose radius cannot fit the part is refused instead of "succeeding" with a
//!   body that lost half its volume (`R40` on a 100 x 80 x 50 plate: 191,313 mm^3, -52.2 %;
//!   `R20` on a 10 mm cube: 118.54 mm^3, -88 %).
//! * A03 — a de-material feature must not add material (the 2 mm chamfer on a bracket added
//!   +46.28 mm^3 in the deep test; the minimal reproducer below gains +9.03 mm^3).
//! * F07 — the same invariant must NOT kill a legal **concave** fillet, which legitimately adds
//!   material (+42.92 mm^3 on the audited L-shape, `L*(r^2 - pi*r^2/4)` for L = 50, r = 2).
//!
//! Every test also exercises the *accepted* neighbouring case, so none of them can pass by simply
//! refusing everything.

use aether_contracts::{
    EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::{verify_bevel_result, EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::parse_aether_module;

fn evaluate(source: &str) -> Result<EvaluationReport, String> {
    let ast = parse_aether_module(source).map_err(|d| format!("parse error: {d}"))?;
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    evaluator.evaluate(&ast, &kernel)
}

fn expect_error(source: &str, what: &str) -> String {
    match evaluate(source) {
        Ok(report) => panic!(
            "{what} must be an explicit error, but the evaluation reported success with {} \
             snapshot(s) and a final volume of {:?} mm^3",
            report.snapshots.len(),
            report.snapshots.last().map(|s| s.volume_after_mm3)
        ),
        Err(error) => error,
    }
}

fn edges_all_of(tag: EdgeConvexityTag) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(tag),
    }
}

// ---------------------------------------------------------------------------
// S09: a fillet must equal the request or be refused — never silently shrunk.
// ---------------------------------------------------------------------------

/// The audited R40/R20 silent-shrink cases must be explicit errors.
///
/// Baseline (master, product code without the invariant): both scripts returned `Ok` with a
/// broken body while claiming success —
/// * `box(100, 80, 50) |> fillet(radius = 40)`: volume 400,000 -> **191,313.377263** (-52.2 %),
///   `watertight = true`, no healing warning, every blend face annotated `radius = 40`;
/// * `box(10, 10, 10) |> fillet(radius = 20)`: volume 1,000 -> **118.536768** (-88.1 %), the
///   self-healing path silently replaced R20 by R9.6.
///
/// The invariant refuses the request because a rolling-ball contact of radius `x` consumes `x` of
/// each adjacent face and two selected edges on one face need `2x` across it: the 50 mm plate face
/// cannot host two 40 mm contacts (needs 80 mm) and the 10 mm cube cannot host two 20 mm contacts
/// (needs 40 mm).
#[test]
#[allow(non_snake_case)]
fn R40_fillet_is_error_not_silent_shrink() {
    let r40 = expect_error(
        r#"let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> fillet(target = edges(convex), radius = 40.0mm);"#,
        "fillet(radius = 40mm) on a 50 mm-thick plate",
    );
    assert!(
        r40.contains("fillet") && r40.contains("40"),
        "the error must name the feature and the requested radius, got: {r40}"
    );
    assert!(
        r40.contains("cannot be built") || r40.contains("tangent contact"),
        "the error must explain that the radius does not fit the faces, got: {r40}"
    );
    assert!(
        r40.contains("WP-S4") && r40.contains("S09"),
        "the error must cite the invariant/register entry it enforces, got: {r40}"
    );

    let r20 = expect_error(
        r#"let b = box(dx = 10.0mm, dy = 10.0mm, dz = 10.0mm)
    |> fillet(target = edges(convex), radius = 20.0mm);"#,
        "fillet(radius = 20mm) on a 10 mm cube",
    );
    assert!(
        r20.contains("20") && (r20.contains("cannot be built") || r20.contains("tangent contact")),
        "the R20 silent shrink must be an explicit fit error, got: {r20}"
    );

    // The fix must not refuse everything: legal radii on the very same body still evaluate, remove
    // material and keep the requested radius.
    for radius in [2.0_f64, 6.0, 10.0, 20.0] {
        let source = format!(
            "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    \
             |> fillet(target = edges(convex), radius = {radius}mm);"
        );
        let report = evaluate(&source).unwrap_or_else(|error| {
            panic!("fillet(radius = {radius}) is geometrically feasible on a 50 mm plate but failed: {error}")
        });
        let last = report.snapshots.last().expect("a fillet step snapshot");
        assert!(
            last.volume_delta_mm3 < 0.0,
            "fillet(radius = {radius}) must remove material, got delta {} mm^3",
            last.volume_delta_mm3
        );
        let mut measured: Vec<f64> = last
            .faces
            .iter()
            .filter(|face| face.provenance_feature == "fillet")
            .filter_map(|face| face.cylinder_radius_mm)
            .collect();
        measured.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(
            !measured.is_empty(),
            "the accepted fillet must expose measurable blend radii"
        );
        for actual in &measured {
            assert!(
                (actual - radius).abs() <= 1e-9 * radius,
                "fillet(radius = {radius}) reported success with a blend radius of {actual} mm \
                 (measured on the result), which is not the requested radius"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// A03: the volume change of a de-material feature must have the right sign.
// ---------------------------------------------------------------------------

/// A chamfer of convex edges that *adds* material is the audited A03 defect and must be refused.
///
/// Baseline (master): the bracket from `deep_test/models/s02_bracket.aether` gained
/// **+46.282602 mm^3** when 2 mm were requested on its vertical convex edges (the analytic
/// expected value is about -220 mm^3). The minimal reproducer below — a 200 x 150 x 25 plate with
/// two 36 mm lightening holes — gains **+9.034315 mm^3**. The invariant measures the volume change
/// on the result and refuses the positive sign for a provably convex selection.
#[test]
fn chamfer_volume_change_sign_is_correct() {
    let chamfer_with_holes = r#"
let lh1 = cylinder(radius = 18.0mm, height = 27.0mm, center = [55mm, 25mm, -1mm], axis = [0mm, 0mm, 1mm]);
let lh2 = cylinder(radius = 18.0mm, height = 27.0mm, center = [55mm, 125mm, -1mm], axis = [0mm, 0mm, 1mm]);
let plate = box(dx = 200.0mm, dy = 150.0mm, dz = 25.0mm)
    |> boolean_subtract(tool = lh1)
    |> boolean_subtract(tool = lh2)
    |> chamfer(target = edges(convex && parallel(+Z)), distance = 2.0mm);
"#;
    let error = expect_error(chamfer_with_holes, "a chamfer that adds material (A03)");
    assert!(
        error.contains("chamfer"),
        "the error must name the feature, got: {error}"
    );
    assert!(
        error.contains("only remove material") || error.contains("gained"),
        "the error must state the violated direction (a de-material feature may not add material), \
         got: {error}"
    );
    assert!(
        error.contains("A03") || error.contains("WP-S4"),
        "the error must cite the audited defect it enforces, got: {error}"
    );

    // Control: the same chamfer on the same plate *without* the lightening holes is a clean
    // removal and must still evaluate. 2 mm on four 25 mm vertical edges removes exactly
    // 4 * 25 * 2^2 / 2 = 200 mm^3.
    let clean = evaluate(
        r#"let plate = box(dx = 200.0mm, dy = 150.0mm, dz = 25.0mm)
    |> chamfer(target = edges(convex && parallel(+Z)), distance = 2.0mm);"#,
    )
    .expect("a chamfer that really removes material must keep evaluating");
    let last = clean.snapshots.last().expect("a chamfer step snapshot");
    assert!(
        (last.volume_delta_mm3 + 200.0).abs() < 1e-6,
        "the clean chamfer must remove exactly 200 mm^3, got {} mm^3",
        last.volume_delta_mm3
    );
}

// ---------------------------------------------------------------------------
// F07: the volume invariant must not kill a legal concave fillet.
// ---------------------------------------------------------------------------

/// A legal concave fillet adds material and must stay accepted (Phase 15A F07 regression guard).
///
/// The 15A invariant applied "a fillet may only remove material" unconditionally and rejected the
/// legal `edges(concave)` fillet on an L-shaped body, whose audited gain is
/// `L * (r^2 - pi*r^2/4) = 50 * (4 - pi) = +42.920367320510 mm^3` (r = 2, L = 50). The invariant
/// must switch the volume check off whenever any selected edge is not provably convex, and must
/// keep it on for provably convex selections — both directions are pinned here.
#[test]
fn invariant_does_not_kill_concave_fillet() {
    const CONCAVE_GAIN_MM3: f64 = 42.920367320510344;
    let kernel = HybridGeometryKernel::new();

    // L-shaped body: 100x30x50 unioned with 30x80x50 -> 225,000 mm^3 with a 50 mm reflex edge.
    let leg_a = kernel.create_box(100.0, 30.0, 50.0, "leg-a").expect("leg A");
    let leg_b = kernel.create_box(30.0, 80.0, 50.0, "leg-b").expect("leg B");
    let l_shape = kernel
        .boolean_op(leg_a, leg_b, aether_contracts::ConstructiveOpKind::BooleanUnion, "L")
        .expect("L-shaped union");
    let before = kernel.solid_metrics(l_shape).expect("L metrics").volume_mm3;
    assert!((before - 225_000.0).abs() < 1e-6, "L-shape volume {before}");

    let concave = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: aether_contracts::SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Concave),
    };
    let selected = kernel
        .query_selector(l_shape, &concave)
        .expect("the analytic L-shape exposes its concave edge(s)");
    assert!(
        !selected.is_empty(),
        "the F07 regression fixture needs at least one concave edge"
    );

    // The audited legal concave fillet result: the reflex corner fills in by +42.920367 mm^3.
    // Reproduce the *result volume* without needing an OCCT rolling-ball fillet: union the body
    // with a disjoint 42.920367 mm^3 box. The invariant only sees the measured before/after
    // volumes and the selection's convexity, which is exactly what F07 was about.
    let gain_box = kernel
        .create_box(CONCAVE_GAIN_MM3, 1.0, 1.0, "concave-gain")
        .expect("gain box");
    let moved = kernel
        .translate_solid(gain_box, [1000.0, 0.0, 0.0], "gain-box")
        .expect("translate the gain box away from the body");
    let result = kernel
        .boolean_op(
            l_shape,
            moved,
            aether_contracts::ConstructiveOpKind::BooleanUnion,
            "concave-fillet-result",
        )
        .expect("disjoint union");

    let report = verify_bevel_result(&kernel, "fillet", l_shape, result, &concave, 2.0, "concave_fillet")
        .expect("a legal concave fillet (gain +42.92 mm^3) must not be rejected by the volume invariant");
    assert!(
        !report.all_selected_edges_convex,
        "the F07 fixture must be classified as NOT provably convex"
    );
    assert!(
        report.volume_bounds_mm3.is_none(),
        "no volume bound may be imposed on a concave selection"
    );
    let reason = report
        .volume_check_disabled_reason
        .as_deref()
        .expect("the report must state why the volume check was disabled");
    assert!(
        reason.contains("concave") || reason.contains("F07"),
        "the disabled reason must name the F07 guard, got: {reason}"
    );
    assert!(
        (report.volume_delta_mm3 - CONCAVE_GAIN_MM3).abs() < 1e-6,
        "the measured gain must be +{CONCAVE_GAIN_MM3}, got {}",
        report.volume_delta_mm3
    );

    // Activation control: the very same "adds material" result on a provably convex selection is
    // refused. Without this half the test could pass with the volume invariant permanently off.
    let box_base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let convex = edges_all_of(EdgeConvexityTag::Convex);
    let gain_box2 = kernel
        .create_box(CONCAVE_GAIN_MM3, 1.0, 1.0, "material-gain")
        .expect("gain box");
    let moved2 = kernel
        .translate_solid(gain_box2, [1000.0, 0.0, 0.0], "gain-box")
        .expect("translate");
    let corrupted = kernel
        .boolean_op(
            box_base,
            moved2,
            aether_contracts::ConstructiveOpKind::BooleanUnion,
            "corrupted-fillet-result",
        )
        .expect("disjoint union");
    let error = verify_bevel_result(&kernel, "fillet", box_base, corrupted, &convex, 2.0, "fillet").expect_err(
        "a convex-edge fillet result that adds material must be refused (the volume invariant \
             must be active for provably convex selections)",
    );
    assert!(
        error.contains("only remove material") || error.contains("gained"),
        "the activation control must fail on the volume direction, got: {error}"
    );

    // And a real fillet on the same box must still be accepted with its measured removals.
    let (filleted, _warning) = kernel
        .apply_fillet(box_base, &convex, 2.0, "fillet-r2")
        .expect("a 2 mm fillet on a 100x80x50 box must build");
    let report = verify_bevel_result(&kernel, "fillet", box_base, filleted, &convex, 2.0, "fillet-r2")
        .expect("a real 2 mm convex fillet must be accepted");
    assert!(report.all_selected_edges_convex);
    assert!(
        report.volume_bounds_mm3.is_some(),
        "a provably convex fillet must be volume-checked"
    );
    assert!(report.volume_delta_mm3 < 0.0);
}

// ---------------------------------------------------------------------------
// OCCT half of F07: a real concave rolling-ball fillet must stay accepted.
// ---------------------------------------------------------------------------

/// End-to-end F07 proof on the backend that can actually build a concave fillet.
///
/// `cargo test -p aether-lang --features occt --test wp_s4_invariants` runs this; the default
/// build has no concave-fillet kernel (the analytic bevel engine explicitly refuses reflex edges),
/// so the default half above pins the invariant decision with the audited measured gain instead.
#[cfg(feature = "occt")]
#[test]
fn invariant_does_not_kill_concave_fillet_occt_end_to_end() {
    use aether_kernel::auto_kernel::AutoKernel;

    let source = r#"
let leg_a = box(dx = 100.0mm, dy = 30.0mm, dz = 50.0mm);
let leg_b = box(dx = 30.0mm, dy = 80.0mm, dz = 50.0mm);
let l_shape = boolean_union(base = leg_a, tool = leg_b)
    |> fillet(target = edges(concave && parallel(+Z)), radius = 2.0mm);
"#;
    let ast = parse_aether_module(source).expect("parse");
    let kernel = AutoKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator
        .evaluate(&ast, &kernel)
        .expect("a legal concave rolling-ball fillet must keep evaluating on OCCT");
    let last = report.snapshots.last().expect("concave fillet snapshot");
    let gain = last.volume_delta_mm3;
    let expected = 50.0 * (4.0 - std::f64::consts::PI);
    assert!(
        (gain - expected).abs() / expected < 1e-6,
        "concave fillet gain {gain} != analytic {expected} (before {}, after {})",
        last.volume_before_mm3,
        last.volume_after_mm3
    );
}
