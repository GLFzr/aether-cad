//! WP-K6 (M11 subset): DSL `translate` / `rotate` / `scale` on the analytic kernel.
//!
//! Contract v3.2 appendix (D11 #21/#22 + `ConstructiveOpKind::Transform`) pins the semantics:
//!
//! * `translate` — rigid translation; volume and watertightness unchanged, bbox/centroid move by Δ.
//! * `rotate` — rigid rotation about an axis through the **world origin**; angle in **degrees**;
//!   volume unchanged (rotation is an isometry).
//! * `scale` — uniform scaling about the **world origin**; bbox × factor, volume × factor³,
//!   mass × factor³ (density unchanged).
//!
//! Tolerance split (Lead decision D-017, Q4): the analytic path rebuilds the B-Rep from exact
//! polygons, so these assertions hold to rel 1e-12. The OCCT path is checked in its own crate with
//! rel 1e-6 (GProp / BRepBuilderAPI_Transform numeric difference); the analytic tolerance must
//! **never** be relaxed to the OCCT one to hide analytic error.
//!
//! Invalid input (0 / negative / non-finite scale, unknown axis, non-finite angle/delta) is an
//! explicit `Err`, never a silently ignored transform.

use aether_contracts::{GeometryKernelTrait, SolidMetricsContract};
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::{EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::parse_aether_module;

/// `100 x 80 x 50` mm box volume.
const BOX_VOLUME_MM3: f64 = 100.0 * 80.0 * 50.0;
/// Surface area of the `100 x 80 x 50` box: `2*(100*80 + 100*50 + 80*50)`.
const BOX_AREA_MM2: f64 = 2.0 * (100.0 * 80.0 + 100.0 * 50.0 + 80.0 * 50.0);
/// Density used by the mass check (Q5: volume × 7850, no dependency on the unmerged WP-D1 channel).
const STEEL_DENSITY_KG_PER_M3: f64 = 7850.0;

fn assert_rel(actual: f64, expected: f64, tol: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let rel = (actual - expected).abs() / scale;
    assert!(
        rel <= tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, rel={rel:.3e} > {tol:.1e}"
    );
}

fn assert_near(actual: f64, expected: f64, abs_tol: f64, what: &str) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= abs_tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, |diff|={diff:.3e} > {abs_tol:.1e}"
    );
}

fn evaluate(source: &str) -> (HybridGeometryKernel, EvaluationReport) {
    let ast = parse_aether_module(source).expect("the source must parse");
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect("the source must evaluate");
    (kernel, report)
}

fn final_metrics(kernel: &HybridGeometryKernel, report: &EvaluationReport) -> SolidMetricsContract {
    let handle = report.final_handle.expect("the pipeline must emit a final solid");
    kernel.solid_metrics(handle).expect("solid metrics must be available")
}

/// `translate`: the measured solid is the box moved by exactly Δ — same volume, bbox and centroid
/// shifted by Δ, still watertight.
#[test]
fn translate_then_measure_is_exact() {
    let source = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> translate(dx = 10.0mm, dy = 20.0mm, dz = 30.0mm);
"#;
    let (kernel, report) = evaluate(source);
    let metrics = final_metrics(&kernel, &report);

    assert_rel(
        metrics.volume_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "translated volume must be unchanged",
    );
    assert!(metrics.is_watertight, "a translated solid must stay watertight");
    let bbox_min = [10.0, 20.0, 30.0];
    let bbox_max = [110.0, 100.0, 80.0];
    for (axis, (lo, hi)) in bbox_min.iter().zip(bbox_max.iter()).enumerate() {
        assert_near(
            metrics.bbox_min_mm[axis],
            *lo,
            1e-9,
            &format!("translated bbox_min[{axis}]"),
        );
        assert_near(
            metrics.bbox_max_mm[axis],
            *hi,
            1e-9,
            &format!("translated bbox_max[{axis}]"),
        );
    }
    let centroid = [60.0, 60.0, 55.0];
    for (axis, expected) in centroid.iter().enumerate() {
        assert_near(
            metrics.centroid_mm[axis],
            *expected,
            1e-9,
            &format!("translated centroid[{axis}]"),
        );
    }
    // The transform step is classified as a transform, not as some unrelated feature.
    let last = report.snapshots.last().expect("at least one step");
    assert_eq!(
        format!("{:?}", last.op_kind),
        "Transform",
        "the translate step must be classified as ConstructiveOpKind::Transform"
    );
    assert_eq!(last.feature_name, "translate");
    println!(
        "translate: volume={:.9} bbox_min={:?} bbox_max={:?} centroid={:?}",
        metrics.volume_mm3, metrics.bbox_min_mm, metrics.bbox_max_mm, metrics.centroid_mm
    );
}

/// `translate` accepts positional arguments as well as the named form (the plan writes the
/// operator as `translate(dx, dy, dz)`); both must produce the same exact translation.
#[test]
fn translate_positional_arguments_match_named_arguments() {
    let positional = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> translate(10.0mm, 20.0mm, 30.0mm);
"#;
    let (kernel, report) = evaluate(positional);
    let metrics = final_metrics(&kernel, &report);
    assert_rel(metrics.volume_mm3, BOX_VOLUME_MM3, 1e-12, "positional translate volume");
    assert_near(metrics.bbox_min_mm[0], 10.0, 1e-9, "positional translate bbox_min x");
    assert_near(metrics.bbox_min_mm[1], 20.0, 1e-9, "positional translate bbox_min y");
    assert_near(metrics.bbox_min_mm[2], 30.0, 1e-9, "positional translate bbox_min z");
    assert_near(metrics.bbox_max_mm[0], 110.0, 1e-9, "positional translate bbox_max x");
}

/// `rotate`: rotation is an isometry, so the volume is preserved at exactly 90° (where the rotated
/// bbox is computable by hand) and at an arbitrary angle (37°). Axis names are case-insensitive.
#[test]
fn rotate_preserves_volume() {
    // 1. 90° about +Z: (x, y, z) -> (-y, x, z).
    let quarter = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> rotate(axis = "z", angle = 90deg);
"#;
    let (kernel, report) = evaluate(quarter);
    let metrics = final_metrics(&kernel, &report);
    assert_rel(
        metrics.volume_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "volume after a 90 deg rotation",
    );
    assert!(metrics.is_watertight, "a rotated solid must stay watertight");
    let bbox_min = [-80.0, 0.0, 0.0];
    let bbox_max = [0.0, 100.0, 50.0];
    for (axis, (lo, hi)) in bbox_min.iter().zip(bbox_max.iter()).enumerate() {
        assert_near(
            metrics.bbox_min_mm[axis],
            *lo,
            1e-9,
            &format!("rotated bbox_min[{axis}]"),
        );
        assert_near(
            metrics.bbox_max_mm[axis],
            *hi,
            1e-9,
            &format!("rotated bbox_max[{axis}]"),
        );
    }
    // Centroid rotates with the body: (50, 40, 25) -> (-40, 50, 25).
    let centroid = [-40.0, 50.0, 25.0];
    for (axis, expected) in centroid.iter().enumerate() {
        assert_near(
            metrics.centroid_mm[axis],
            *expected,
            1e-9,
            &format!("rotated centroid[{axis}]"),
        );
    }
    assert_eq!(
        format!("{:?}", report.snapshots.last().expect("last step").op_kind),
        "Transform",
        "the rotate step must be classified as ConstructiveOpKind::Transform"
    );

    // 2. An arbitrary angle is still an isometry: volume identical and the centroid's distance
    // from the rotation (z) axis is preserved.
    let arbitrary = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> rotate(axis = "z", angle = 37.0);
"#;
    let (kernel_arbitrary, report_arbitrary) = evaluate(arbitrary);
    let metrics_arbitrary = final_metrics(&kernel_arbitrary, &report_arbitrary);
    assert_rel(
        metrics_arbitrary.volume_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "volume after an arbitrary (37 deg) rotation",
    );
    let radius_before = (50.0_f64 * 50.0 + 40.0_f64 * 40.0).sqrt();
    let radius_after = (metrics_arbitrary.centroid_mm[0].powi(2) + metrics_arbitrary.centroid_mm[1].powi(2)).sqrt();
    assert_rel(
        radius_after,
        radius_before,
        1e-12,
        "centroid distance from the z axis is rotation-invariant",
    );

    // 3. Axis names are case-insensitive: 180° about "Z" mirrors x and y through the origin.
    let half_turn = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> rotate(axis = "Z", angle = 180.0);
"#;
    let (kernel_half, report_half) = evaluate(half_turn);
    let metrics_half = final_metrics(&kernel_half, &report_half);
    assert_rel(
        metrics_half.volume_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "volume after a 180 deg rotation",
    );
    assert_near(metrics_half.bbox_min_mm[0], -100.0, 1e-9, "180 deg bbox_min x");
    assert_near(metrics_half.bbox_min_mm[1], -80.0, 1e-9, "180 deg bbox_min y");
    assert_near(metrics_half.bbox_max_mm[2], 50.0, 1e-9, "180 deg bbox_max z");
    println!(
        "rotate: 90deg volume={:.9} bbox=[{:?}..{:?}]; 37deg volume={:.9}; 180deg volume={:.9}",
        metrics.volume_mm3,
        metrics.bbox_min_mm,
        metrics.bbox_max_mm,
        metrics_arbitrary.volume_mm3,
        metrics_half.volume_mm3
    );
}

/// `scale`: uniform scaling about the world origin multiplies bbox by the factor (component-wise,
/// including the min corner), volume and mass by factor³, and surface area by factor².
#[test]
fn scale_sets_bbox() {
    let doubled = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> scale(factor = 2.0);
"#;
    let (kernel, report) = evaluate(doubled);
    let metrics = final_metrics(&kernel, &report);
    let expected_bbox_max = [200.0, 160.0, 100.0];
    for (axis, expected_max) in expected_bbox_max.iter().enumerate() {
        // Scaling about the origin keeps the far corner fixed at the origin and doubles the max.
        assert_near(
            metrics.bbox_min_mm[axis],
            0.0,
            1e-9,
            &format!("scaled bbox_min[{axis}] must stay at the origin (scale is about the world origin)"),
        );
        assert_near(
            metrics.bbox_max_mm[axis],
            *expected_max,
            1e-9,
            &format!("scaled bbox_max[{axis}]"),
        );
    }
    assert_rel(metrics.volume_mm3, 8.0 * BOX_VOLUME_MM3, 1e-12, "volume under factor 2");
    assert_rel(
        metrics.surface_area_mm2,
        4.0 * BOX_AREA_MM2,
        1e-12,
        "area under factor 2",
    );
    for (axis, expected) in [100.0, 80.0, 50.0].iter().enumerate() {
        assert_near(
            metrics.centroid_mm[axis],
            *expected,
            1e-9,
            &format!("scaled centroid[{axis}]"),
        );
    }
    // Q5: mass is volume × 7850 kg/m³, so it scales with factor³ as well.
    let mass_kg = metrics.volume_mm3 * STEEL_DENSITY_KG_PER_MM3;
    let expected_mass_kg = 8.0 * BOX_VOLUME_MM3 * STEEL_DENSITY_KG_PER_MM3;
    assert_rel(mass_kg, expected_mass_kg, 1e-12, "mass under factor 2");
    assert_rel(mass_kg, 25.12, 1e-12, "mass of the scaled 100x80x50 steel box");
    assert_eq!(
        format!("{:?}", report.snapshots.last().expect("last step").op_kind),
        "Transform",
        "the scale step must be classified as ConstructiveOpKind::Transform"
    );

    // Half scale: the same relationship holds in the other direction.
    let halved = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> scale(factor = 0.5);
"#;
    let (kernel_half, report_half) = evaluate(halved);
    let metrics_half = final_metrics(&kernel_half, &report_half);
    assert_rel(
        metrics_half.volume_mm3,
        0.125 * BOX_VOLUME_MM3,
        1e-12,
        "volume under factor 0.5",
    );
    assert_near(metrics_half.bbox_max_mm[0], 50.0, 1e-9, "halved bbox_max x");
    assert_near(metrics_half.bbox_max_mm[1], 40.0, 1e-9, "halved bbox_max y");
    assert_near(metrics_half.bbox_max_mm[2], 25.0, 1e-9, "halved bbox_max z");
    println!(
        "scale: volume={:.9} (x{:.6}) area={:.9} bbox_max={:?} mass={:.6} kg",
        metrics.volume_mm3,
        metrics.volume_mm3 / BOX_VOLUME_MM3,
        metrics.surface_area_mm2,
        metrics.bbox_max_mm,
        mass_kg
    );
}

/// The density constant is per mm³ here, named so the mass arithmetic is auditable.
const STEEL_DENSITY_KG_PER_MM3: f64 = STEEL_DENSITY_KG_PER_M3 * 1e-9;

fn transform_error(source: &str, what: &str) -> String {
    let ast = parse_aether_module(source).expect("the source must parse (the error is semantic)");
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    match evaluator.evaluate(&ast, &kernel) {
        Ok(_) => panic!("{what} must be an explicit error, but the evaluation reported success"),
        Err(error) => error,
    }
}

/// `scale` must refuse a non-positive / non-finite factor instead of building a degenerate or
/// mirrored solid; the legal neighbouring factor still evaluates.
#[test]
fn non_positive_or_non_finite_scale_is_error() {
    for factor in ["0.0", "-2.0"] {
        let source =
            format!("let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> scale(factor = {factor});\n");
        let error = transform_error(&source, &format!("scale(factor = {factor})"));
        assert!(
            error.to_lowercase().contains("factor"),
            "the error must name the offending argument for {factor}, got: {error}"
        );
        let requested = format!("{}", factor.parse::<f64>().expect("test factor parses"));
        assert!(
            error.contains(&requested),
            "the error must report the requested factor {requested} for {factor}, got: {error}"
        );
    }
    // A legal factor still evaluates: the fix must not refuse every scale.
    let legal = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> scale(factor = 1.0);
"#;
    evaluate(legal);
}

/// `rotate` must refuse an axis that is not x/y/z (the Lead's Q2 decision) instead of silently
/// rotating about a default axis.
#[test]
fn unknown_rotation_axis_is_error() {
    let source = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> rotate(axis = "w", angle = 90.0);
"#;
    let error = transform_error(source, "rotate(axis = \"w\")");
    assert!(
        error.to_lowercase().contains("axis"),
        "the error must name the offending argument, got: {error}"
    );
    assert!(
        error.contains('w'),
        "the error must report the unknown axis, got: {error}"
    );
    // A zero rotation about a legal axis is a valid transform (not every rotate is an error).
    let legal = r#"
let block = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> rotate(axis = "x", angle = 0.0);
"#;
    evaluate(legal);
}

/// A transform step requires an existing solid: chaining it first must be a diagnostic, not a
/// panic and not a silently created solid.
#[test]
fn transform_without_a_solid_is_error() {
    let source = "let block = translate(dx = 1.0mm, dy = 0.0mm, dz = 0.0mm);";
    let error = transform_error(source, "translate() with no base solid");
    assert!(
        error.contains("translate") && error.to_lowercase().contains("solid"),
        "the diagnostic must say translate needs an existing solid, got: {error}"
    );
}

// Kernel-level guards (NaN / infinite arguments must be `Err`, never NaN geometry) and the
// `ConstructiveOpKind::Transform` classification live in `wp_k6_transforms_contract.rs`, because
// they reference the contract v3.2 symbols that this file's proven-red run must not require.
