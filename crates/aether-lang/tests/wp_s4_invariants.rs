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
/// The two cases are caught by independent measured-evidence checks:
/// * the **volume band** (the authoritative refusal): R40 keeps a 40 mm annotation but its body is
///   cut open — it only removes 208,686.62 mm^3 where the closed form for 12 convex 90 deg edges
///   of R40 is 315,893.90 mm^3 (0.661x, below the 0.8x calibrated floor);
/// * the **newly produced blend radius** (R20's self-healing path actually produces R9.6).
///
/// The pre-build tangent-contact model is deliberately *not* the gate any more: it is only a
/// `report.warnings` diagnostic (see `convex_request_fit_diagnostic` in the evaluator), because
/// the straight-tangent model false-killed a legal fixture (a drilled-hole rim is a chain of chord
/// edges whose tangent lines can be closer than the contact width even though the curved strips
/// never meet). The measured numbers above are what refuse these two audited lies.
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
        r40.contains("measured material removal") && r40.contains("outside the accepted bounds"),
        "R40 must be refused on measured evidence (the volume band below the 0.8x calibrated \
         floor), got: {r40}"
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
        r20.contains("20") && r20.contains("newly produced blend radius"),
        "the R20 silent shrink must be refused on measured evidence (the radius the result \
         actually produced), got: {r20}"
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

    let report = verify_bevel_result(
        &kernel,
        "fillet",
        l_shape,
        result,
        &concave,
        2.0,
        "concave_fillet",
        false,
    )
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
    let error = verify_bevel_result(&kernel, "fillet", box_base, corrupted, &convex, 2.0, "fillet", false).expect_err(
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
    let report = verify_bevel_result(&kernel, "fillet", box_base, filleted, &convex, 2.0, "fillet-r2", false)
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

// ---------------------------------------------------------------------------
// Independent-review regressions (WP-S4 review round 2).
// ---------------------------------------------------------------------------

/// Review blocking 1: a fillet on the **vertical edges** of a thin plate is legal and must not be
/// rejected. The first invariant implementation compared a direction-agnostic face bbox span
/// against `2 * radius`; the side faces of a 400 x 300 x 20 plate have a 20 mm bbox extent (the
/// plate thickness, parallel to the edge!), so R12 was refused ("needs 24.000 mm") although both
/// backends build it (analytic dV = -3374.13, blend radius 12; OCCT dV = -2472.21).
#[test]
fn legit_vertical_edge_fillet_not_rejected() {
    let source = r#"let plate = box(dx = 400.0mm, dy = 300.0mm, dz = 20.0mm)
    |> fillet(target = edges(convex && parallel(+Z)), radius = 12.0mm);"#;
    let report = evaluate(source).expect(
        "a 12 mm fillet on the vertical edges of a 400 x 300 x 20 plate is geometrically legal \
         (the relevant face span is 300/400 mm perpendicular to the edge, not the 20 mm thickness) \
         and must not be rejected",
    );
    // The measurement report must reach the caller (review: `verify_bevel_result` used to be
    // discarded, so a check that could not be measured was invisible).
    assert_eq!(
        report.feature_invariants.len(),
        1,
        "the fillet step must surface exactly one invariant report"
    );
    let invariant = &report.feature_invariants[0];
    assert_eq!(invariant.op, "fillet");
    assert_eq!(invariant.selected_edge_count, 4, "four vertical edges");
    assert!(
        invariant
            .measured_blend_radii_mm
            .iter()
            .all(|radius| (radius - 12.0).abs() <= 1e-9 * 12.0),
        "the invariant report must carry the measured 12 mm blend radii, got {:?}",
        invariant.measured_blend_radii_mm
    );
    assert!(
        invariant.volume_bounds_mm3.is_some(),
        "a provably convex selection must be volume-checked, report: {invariant:?}"
    );
    let last = report.snapshots.last().expect("fillet snapshot");
    assert!(
        last.volume_delta_mm3 < 0.0,
        "the vertical-edge fillet must remove material, got delta {}",
        last.volume_delta_mm3
    );
    let mut radii: Vec<f64> = last
        .faces
        .iter()
        .filter(|face| face.provenance_feature == "fillet")
        .filter_map(|face| face.cylinder_radius_mm)
        .collect();
    radii.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        !radii.is_empty(),
        "the accepted vertical-edge fillet must expose measurable blend radii"
    );
    for radius in &radii {
        assert!(
            (radius - 12.0).abs() <= 1e-9 * 12.0,
            "the produced blend radius must be the requested 12 mm, got {radius} (all: {radii:?})"
        );
    }
}

/// Review blocking 2: chained fillets that both use the default feature tag must not compare the
/// earlier blend against the later request. `fillet(top, 6) |> fillet(bottom, 2)` must evaluate;
/// the old radius check collected every face tagged `fillet` and reported "blend radius 6 != 2".
#[test]
fn chained_fillet_different_radii_ok() {
    let source = r#"let box_body = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 6.0mm)
    |> fillet(target = edges(convex && axis_min(+Z)), radius = 2.0mm);"#;
    let report = evaluate(source).expect(
        "two chained fillets on different edges with different radii are a legal, common program; \
         the second feature must be measured against the faces it added, not against the first \
         feature's blend",
    );
    assert_eq!(report.snapshots.len(), 3, "box + two fillet steps");
    assert_eq!(
        report.feature_invariants.len(),
        2,
        "each fillet step must surface its own invariant report (chained features are judged on \
         the blend they added, not on the earlier one)"
    );
    assert_eq!(report.feature_invariants[0].measured_blend_radii_mm.len(), 4);
    assert!(
        report.feature_invariants[0]
            .measured_blend_radii_mm
            .iter()
            .all(|r| (r - 6.0).abs() <= 1e-9 * 6.0),
        "step 1 report must measure 6 mm blends, got {:?}",
        report.feature_invariants[0].measured_blend_radii_mm
    );
    assert!(
        report.feature_invariants[1]
            .measured_blend_radii_mm
            .iter()
            .any(|r| (r - 2.0).abs() <= 1e-9 * 2.0),
        "step 2 report must measure the newly added 2 mm blends, got {:?}",
        report.feature_invariants[1].measured_blend_radii_mm
    );
    let first = &report.snapshots[1];
    assert!(first.volume_delta_mm3 < 0.0, "the 6 mm fillet removes material");
    let mut first_radii: Vec<f64> = first
        .faces
        .iter()
        .filter(|face| face.provenance_feature == "fillet")
        .filter_map(|face| face.cylinder_radius_mm)
        .collect();
    first_radii.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let second = &report.snapshots[2];
    assert!(second.volume_delta_mm3 < 0.0, "the 2 mm fillet removes material");
    let mut second_radii: Vec<f64> = second
        .faces
        .iter()
        .filter(|face| face.provenance_feature == "fillet")
        .filter_map(|face| face.cylinder_radius_mm)
        .collect();
    second_radii.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        first_radii.iter().all(|r| (r - 6.0).abs() <= 1e-9 * 6.0),
        "the first step must have 6 mm blends, got {first_radii:?}"
    );
    assert!(
        second_radii.iter().any(|r| (r - 2.0).abs() <= 1e-9 * 2.0),
        "the second step must ADD 2 mm blends, got {second_radii:?}"
    );
}

/// Review F07 extension: a real concave rolling-ball fillet on a **10 mm thick** L-shaped part
/// with R6 is legal (the reflex corner fills by L*r^2*(1-pi/4) = 10*36*0.2146 = +77.2566 mm^3) and
/// must stay accepted on the OCCT path. The old direction-agnostic bound read the 10 mm
/// thickness as the limiting face span and refused it ("needs 12").
#[cfg(feature = "occt")]
#[test]
fn concave_fillet_on_L_shape_occt_ok() {
    use aether_kernel::auto_kernel::AutoKernel;

    let source = r#"
let leg_a = box(dx = 100.0mm, dy = 20.0mm, dz = 10.0mm);
let leg_b = box(dx = 20.0mm, dy = 100.0mm, dz = 10.0mm);
let l_shape = boolean_union(base = leg_a, tool = leg_b)
    |> fillet(target = edges(concave && parallel(+Z)), radius = 6.0mm);
"#;
    let ast = parse_aether_module(source).expect("parse");
    let kernel = AutoKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect(
        "a legal concave rolling-ball fillet (R6) on a 10 mm thick L-shape must keep evaluating; \
         the volume invariant and the contact diagnostic are F07-protected for concave selections",
    );
    let last = report.snapshots.last().expect("concave fillet snapshot");
    let gain = last.volume_delta_mm3;
    let expected = 10.0 * 6.0 * 6.0 * (1.0 - std::f64::consts::PI / 4.0);
    assert!(
        (gain - expected).abs() / expected < 1e-6,
        "concave fillet gain {gain} != analytic {expected} (before {}, after {})",
        last.volume_before_mm3,
        last.volume_after_mm3
    );
}

/// Review M1 / D-024: a kernel that reports a *partially applied* feature (success + warning,
/// allowed by contract D-024) must not be rejected by the closed-form magnitude bound, because
/// that bound cannot be calibrated against a partial application. The volume **direction** and the
/// measured blend radii stay enforced, and the report must say why the magnitude bound was
/// skipped, so the caller can see the coverage gap.
#[test]
fn degraded_success_skips_magnitude_bound_but_keeps_sign() {
    use aether_contracts::ConstructiveOpKind;

    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let convex = edges_all_of(EdgeConvexityTag::Convex);
    // A "chamfer result" that only removed a tiny 2x2x2 corner (8 mm^3) while the closed form for
    // a 10 mm chamfer on 12 convex edges is 46,000 mm^3: the magnitude bound must refuse it while
    // the kernel reports a full application ...
    let cutter = kernel.create_box(2.0, 2.0, 2.0, "cutter").unwrap();
    let partial = kernel
        .boolean_op(base, cutter, ConstructiveOpKind::BooleanSubtract, "partial-chamfer")
        .unwrap();
    let error = verify_bevel_result(&kernel, "chamfer", base, partial, &convex, 10.0, "chamfer", false)
        .expect_err("a full-application claim with a far too small removal must be refused");
    assert!(
        error.contains("measured material removal") && error.contains("outside the accepted bounds"),
        "the full-application case must fail on the magnitude bound, got: {error}"
    );

    // ... but when the kernel itself reports a partially applied / degraded feature, the magnitude
    // bound is skipped (only direction + radius remain) and the skip is recorded.
    let report = verify_bevel_result(&kernel, "chamfer", base, partial, &convex, 10.0, "chamfer", true)
        .expect("a kernel-reported partial success must not be rejected by the magnitude bound");
    assert!(
        report.kernel_reported_degradation,
        "the report must record that the kernel reported a degraded success"
    );
    assert!(
        report.volume_bounds_mm3.is_none(),
        "the magnitude bound must be disabled for a degraded success"
    );
    let reason = report
        .volume_check_disabled_reason
        .as_deref()
        .expect("the disabled magnitude bound must explain itself");
    assert!(
        reason.contains("D17") && reason.contains("D-024"),
        "the reason must cite the partial-success contract decision, got: {reason}"
    );
    assert!(
        report.volume_delta_mm3 < 0.0,
        "the volume direction was still checked (a removal), got {}",
        report.volume_delta_mm3
    );

    // The direction check is never skipped: a degraded result that ADDED material is still refused.
    let material = kernel.create_box(2.0, 2.0, 2.0, "material").unwrap();
    let moved = kernel.translate_solid(material, [1000.0, 0.0, 0.0], "away").unwrap();
    let added = kernel
        .boolean_op(base, moved, ConstructiveOpKind::BooleanUnion, "added-material")
        .unwrap();
    let error = verify_bevel_result(&kernel, "chamfer", base, added, &convex, 10.0, "chamfer", true)
        .expect_err("even a degraded success may not add material");
    assert!(
        error.contains("may only remove material") || error.contains("gained"),
        "the direction check must stay enforced for degraded successes, got: {error}"
    );
}

/// Review round 2 / WP-S9 P1-prime interaction (generalised): a legal fillet on a **slanted**
/// face must not be refused by a face-width inference. The pre-build contact diagnostic measures
/// the span **in the face plane between the actual selected edge lines**, never with an
/// axis-aligned face-bbox projection: a slanted face's bbox is far narrower than the face (the
/// audited trapezoid side face is 1005 x 500 mm but only 100 mm across its bbox, the rhombus side
/// face 44.72 x 30 mm but 20 mm across its bbox). Both are legal builds (R51 / R13) whose measured
/// blend radius equals the request exactly; the contact diagnostic is only a warning, so what this
/// test pins is that neither the diagnostic nor the volume band refuses them.
#[test]
fn slanted_face_fillet_not_rejected() {
    let trapezoid = r#"
sketch trapezoid {
    point p0 = [0.0, 0.0];
    point p1 = [1000.0, 0.0];
    point p2 = [900.0, 1000.0];
    point p3 = [100.0, 1000.0];
    line e0(p0, p1);
    line e1(p1, p2);
    line e2(p2, p3);
    line e3(p3, p0);
}
let f = extrude(sketch = trapezoid, distance = 500.0mm)
    |> fillet(target = edges(convex), radius = 51.0mm);
"#;
    let rhombus = r#"
sketch rhombus {
    point p0 = [40.0, 40.0];
    point p1 = [20.0, 80.0];
    point p2 = [0.0, 40.0];
    point p3 = [20.0, 0.0];
    line e0(p0, p1);
    line e1(p1, p2);
    line e2(p2, p3);
    line e3(p3, p0);
}
let f = extrude(sketch = rhombus, distance = 30.0mm)
    |> fillet(target = edges(convex), radius = 13.0mm);
"#;
    for (label, source, requested) in [
        ("trapezoid R51", trapezoid, 51.0_f64),
        ("rhombus R13", rhombus, 13.0_f64),
    ] {
        let report = evaluate(source).unwrap_or_else(|error| {
            panic!(
                "{label}: a legal fillet on a slanted face must evaluate (the face plane span is \
                 the in-plane edge-line distance, not the axis-aligned bbox width); got: {error}"
            )
        });
        let last = report.snapshots.last().expect("fillet snapshot");
        assert!(last.volume_delta_mm3 < 0.0, "{label}: the fillet must remove material");
        let radii: Vec<f64> = last
            .faces
            .iter()
            .filter(|face| face.provenance_feature == "fillet")
            .filter_map(|face| face.cylinder_radius_mm)
            .collect();
        assert!(!radii.is_empty(), "{label}: the blend must be measurable");
        for radius in &radii {
            assert!(
                (radius - requested).abs() <= 1e-9 * requested,
                "{label}: measured blend radius {radius} != requested {requested}"
            );
        }
        assert_eq!(
            report.feature_invariants.len(),
            1,
            "{label}: the fit/radius report must be surfaced"
        );
        assert!(
            report.feature_invariants[0].volume_bounds_mm3.is_some(),
            "{label}: a provably convex selection must be volume-checked"
        );
    }
}
