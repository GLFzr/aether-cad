//! WP-I8: DSL exposure of the true involute gear, helical sweep and metric thread (contract v3.7
//! D20).
//!
//! Register S3 asks for *user-reachable* gear/thread/helix geometry, so the three operators are
//! first-class language calls: `gear(module, teeth, pressure_angle, width, bore, profile_shift,
//! backlash)`, `helix(coil_radius, profile_radius, segments, pitch, turns, hand)` and
//! `thread(diameter, pitch, length, hand)`. The DSL only forwards the parameters; validation and
//! the true-B-Rep build live in the backend, which returns an explicit `Err` for a non-physical
//! specification (never a faceted flank or a plain cylinder).
//!
//! The OCCT product route (`AutoKernel`) is the only backend that can build these bodies, so the
//! positive tests are behind the `occt` feature; the analytic-refusal half lives in
//! `crates/aether-kernel/tests/wp_i8_gear_analytic.rs` (runs in both builds).

#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_kernel::auto_kernel::AutoKernel;
use aether_lang::evaluator::{EvaluationReport, IncrementalDagEvaluator};
use aether_lang::parser::parse_aether_module;

const REL_CRITERION: f64 = 1e-6;

fn assert_rel(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let relative = (actual - expected).abs() / scale;
    assert!(
        relative <= tolerance,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, relative={relative:.3e} > {tolerance:.1e}"
    );
}

fn evaluate(source: &str) -> (AutoKernel, EvaluationReport) {
    let ast = parse_aether_module(source).expect("the source must parse");
    let kernel = AutoKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect("the source must evaluate");
    (kernel, report)
}

fn final_volume_mm3(kernel: &AutoKernel, report: &EvaluationReport) -> f64 {
    let handle = report.final_handle.expect("the pipeline must emit a final solid");
    kernel.solid_metrics(handle).expect("solid metrics").volume_mm3
}

/// Independent closed form of the gear definition (full root disk plus one involute tooth region
/// per tooth, Green's theorem), for a standard unshifted gear with a 20° pressure angle.
fn standard_gear_volume(module_mm: f64, teeth: u32, face_width_mm: f64) -> f64 {
    let alpha = 20.0_f64.to_radians();
    let pitch = 0.5 * module_mm * f64::from(teeth);
    let base = pitch * alpha.cos();
    let tip = pitch + module_mm;
    let root = pitch - 1.25 * module_mm;
    let psi_base = std::f64::consts::FRAC_PI_4 / (0.5 * f64::from(teeth)) + (alpha.tan() - alpha);
    let i_of = |r: f64| {
        if r <= base {
            0.0
        } else {
            (r * r - base * base).powf(1.5) / (3.0 * base)
        }
    };
    let alpha_tip = (base / tip).acos();
    let theta_tip = psi_base - (alpha_tip.tan() - alpha_tip);
    let tooth_above_root = tip * tip * theta_tip + i_of(tip) - root * root * psi_base;
    let area = std::f64::consts::PI * root * root + f64::from(teeth) * tooth_above_root;
    area * face_width_mm
}

#[test]
fn dsl_exposes_involute_gear() {
    let (kernel, report) = evaluate(
        r#"
let part = gear(module = 2.0, teeth = 20, pressure_angle = 20.0, width = 10.0);
"#,
    );
    let expected = standard_gear_volume(2.0, 20, 10.0);
    let volume = final_volume_mm3(&kernel, &report);
    assert_rel(volume, expected, REL_CRITERION, "DSL gear volume");
    println!("DSL gear volume={volume:.9} expected={expected:.9}");
    assert_rel(
        volume,
        12261.056996095409,
        REL_CRITERION,
        "DSL gear vs frozen closed form",
    );
}

#[test]
fn dsl_exposes_helical_sweep() {
    let (kernel, report) = evaluate(
        r#"
let coil = helix(coil_radius = 20.0, profile_radius = 3.0, segments = 96, pitch = 10.0, turns = 3.0);
"#,
    );
    let segments = 96.0_f64;
    let polygon_area = 0.5 * segments * 3.0 * 3.0 * (2.0 * std::f64::consts::PI / segments).sin();
    let expected = 2.0 * std::f64::consts::PI * 3.0 * 20.0 * polygon_area;
    let volume = final_volume_mm3(&kernel, &report);
    assert_rel(volume, expected, REL_CRITERION, "DSL helical sweep volume");
    println!("DSL helix volume={volume:.9} expected={expected:.9}");

    // Left-handed sweep has the same volume (mirror image).
    let (left_kernel, left_report) = evaluate(
        r#"
let coil = helix(coil_radius = 20.0, profile_radius = 3.0, segments = 96, pitch = 10.0, turns = 3.0, hand = "left");
"#,
    );
    let left_volume = final_volume_mm3(&left_kernel, &left_report);
    assert_rel(left_volume, volume, 1e-9, "DSL helix handedness invariance");
}

#[test]
fn dsl_exposes_metric_thread() {
    let (kernel, report) = evaluate(
        r#"
let bolt = thread(diameter = 8.0, pitch = 1.25, length = 5.0);
"#,
    );
    let volume = final_volume_mm3(&kernel, &report);
    let plain = std::f64::consts::PI * 4.0 * 4.0 * 5.0;
    println!("DSL thread volume={volume:.9} plain cylinder={plain:.9}");
    assert!(
        (plain - volume) / plain > 0.05,
        "the DSL thread must be real helical geometry, not a plain cylinder"
    );
    // Not gated as a volume criterion (documented `not_covered`), only a wide sanity band.
    let naive_iso = {
        let pitch = 1.25_f64;
        let pitch_diameter = 8.0 - 0.649_519_052_838_329 * pitch;
        let inner = 0.5 * (8.0 - 1.082_531_754_730_548_3 * pitch);
        let outer = 4.0;
        let width = |r: f64| 0.5 * pitch + (pitch_diameter - 2.0 * r) / 3.0_f64.sqrt();
        let (wi, wo) = (width(inner), width(outer));
        let height = outer - inner;
        let area = 0.5 * (wi + wo) * height;
        let slope = (wo - wi) / height;
        let integral = wi * 0.5 * (outer * outer - inner * inner)
            + slope * ((outer.powi(3) - inner.powi(3)) / 3.0 - inner * (outer * outer - inner * inner) / 2.0);
        std::f64::consts::PI * inner * inner * 5.0 + 2.0 * std::f64::consts::PI * 4.0 * (integral / area) * area
    };
    assert_rel(volume, naive_iso, 2e-2, "DSL thread sanity band");
}

#[test]
fn dsl_rejects_bad_gear_specifications() {
    let ast = parse_aether_module(
        r#"
let part = gear(module = 2.0, teeth = 20.5, width = 10.0);
"#,
    )
    .expect("parses");
    let kernel = AutoKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let error = evaluator
        .evaluate(&ast, &kernel)
        .expect_err("a fractional tooth count must be refused");
    assert!(
        error.contains("teeth") && error.contains("whole"),
        "the refusal must name the integer requirement: {error}"
    );

    let ast = parse_aether_module(
        r#"
let part = gear(module = 2.0, teeth = 3, width = 10.0);
"#,
    )
    .expect("parses");
    let mut evaluator = IncrementalDagEvaluator::new();
    let error = evaluator
        .evaluate(&ast, &kernel)
        .expect_err("three teeth must be refused by the backend");
    assert!(error.contains("teeth"), "the refusal must name teeth: {error}");
}
