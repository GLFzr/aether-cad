//! WP-S10 — decompiler honesty (register A09).
//!
//! The AAG decompiler is a lossy inverse of the forward modelling pipeline. These tests pin the
//! two honest-reporting requirements from V3 §4.2 WP-S10:
//!
//! * `decompile_reports_lossy_with_error` — a round trip whose re-evaluated volume error exceeds
//!   the 0.1 % threshold must be returned with `lossy: true` *and* the actual error in mm³ and %;
//! * `duplicate_param_name_is_error` — a generated module whose parameter names collide must be
//!   refused with an error that names the offending parameter, instead of silently emitting a
//!   module the evaluator would mis-read;
//! * `faithful_reconstruction_is_not_lossy` — the normal path stays honest: an exact round trip is
//!   reported as exact, and valid parameters still succeed.
//!
//! The evidence models come from `docs/evidence/deep_test/models/` (DEEP_TEST N8 used the same
//! stepped-shaft and bracket parts); the reconstruction is a real `aether-lang` evaluation of the
//! emitted DSL with the same `HybridGeometryKernel`, i.e. exactly what a caller does with the
//! decompiled module.

use std::cell::Cell;

use aether_contracts::ConstructiveStepSnapshot;
use aether_decompiler::honesty::{
    decompile_snapshot, decompile_snapshot_verified, DecompileError, LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT,
};
use aether_decompiler::recognizer::RecognizedFeature;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

/// Evaluate a `.aether` source module and return its final constructive snapshot.
fn evaluate_source(source: &str) -> ConstructiveStepSnapshot {
    let ast = parse_aether_module(source).expect("model parses");
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator.evaluate(&ast, &kernel).expect("model evaluates");
    report.snapshots.into_iter().last().expect("model produced a snapshot")
}

/// Evaluate the decompiled DSL and return the volume of the solid it rebuilds.
fn reconstruct_volume(dsl: &str) -> Result<f64, String> {
    let ast = parse_aether_module(dsl).map_err(|error| format!("decompiled DSL does not parse: {error}"))?;
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator
        .evaluate(&ast, &kernel)
        .map_err(|error| format!("decompiled DSL does not evaluate: {error}"))?;
    report
        .snapshots
        .last()
        .map(|snapshot| snapshot.volume_after_mm3)
        .ok_or_else(|| "decompiled DSL evaluated to no solid".to_string())
}

fn shaft_snapshot() -> ConstructiveStepSnapshot {
    // DEEP_TEST N8 used the exact-volume reference shaft; its audited round trip is 183,732.39 mm³
    // against 123,344.08 mm³ (+48.9 %), which is what the lossy assertion below pins.
    evaluate_source(include_str!(
        "../../../docs/evidence/deep_test/models/s01b_shaft_ref.aether"
    ))
}

fn bracket_snapshot() -> ConstructiveStepSnapshot {
    evaluate_source(include_str!(
        "../../../docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether"
    ))
}

#[test]
fn decompile_reports_lossy_with_error() {
    let snapshot = shaft_snapshot();
    assert!(
        snapshot.volume_after_mm3 > 0.0,
        "the shaft fixture must evaluate to a positive source volume"
    );

    let reconstruction_calls = Cell::new(0u32);
    let report = decompile_snapshot_verified("shaft", &snapshot, |dsl| {
        reconstruction_calls.set(reconstruction_calls.get() + 1);
        reconstruct_volume(dsl)
    })
    .expect("the shaft decompilation must succeed (it has no duplicate parameter names)");

    println!(
        "shaft round trip: source = {:.3} mm^3, reconstructed = {:.3} mm^3, error = {:+.3} mm^3 ({:+.4}%), \
         lossy = {}, threshold = {}%",
        report.source_volume_mm3,
        report.reconstructed_volume_mm3,
        report.volume_error_mm3,
        report.volume_error_percent,
        report.lossy,
        report.threshold_percent
    );

    // The honest verdict: the audited N8 case is a ~+49 % reconstruction, far above the 0.1 %
    // reporting threshold, so it must be labelled lossy and carry the real error numbers.
    assert_eq!(
        reconstruction_calls.get(),
        1,
        "the emitted DSL must actually be re-evaluated exactly once"
    );
    assert!(
        report.lossy,
        "a {:+.4}% volume error must be reported as lossy (threshold {}%)",
        report.volume_error_percent, report.threshold_percent
    );
    assert_eq!(report.threshold_percent, LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT);
    assert!(
        report.volume_error_percent > 0.1,
        "measured error must exceed the 0.1% threshold, got {:+.6}%",
        report.volume_error_percent
    );
    assert!(
        report.volume_error_percent > 40.0,
        "the audited DEEP_TEST N8 shaft case is a ~+48.9% reconstruction, got {:+.6}%",
        report.volume_error_percent
    );
    assert!(
        (report.volume_error_percent - 48.9592).abs() < 1.0,
        "the audited DEEP_TEST N8 shaft case rebuilds at +48.9%, got {:+.6}%",
        report.volume_error_percent
    );
    assert!(
        (report.reconstructed_volume_mm3 - 183_732.39).abs() / 183_732.39 < 0.005,
        "the audited N8 shaft rebuild volume is 183,732.39 mm^3, got {:.3} mm^3",
        report.reconstructed_volume_mm3
    );
    assert!(
        report.volume_error_mm3 > 0.0 && report.volume_error_mm3.is_finite(),
        "the reported error must be a real positive mm^3 value, got {:+.6}",
        report.volume_error_mm3
    );
    assert!(
        (report.absolute_volume_error_percent - report.volume_error_percent.abs()).abs() < 1e-12,
        "the absolute percentage error must agree with the signed percentage error"
    );
    assert_eq!(
        report.source_volume_mm3, snapshot.volume_after_mm3,
        "the report must carry the real source volume of the decompiled snapshot"
    );
    assert!(
        !report.dsl.is_empty() && report.dsl.contains("|>"),
        "the lossy report must still carry the emitted DSL"
    );
    // The decompiled module itself must stay duplicate-free even though it is lossy.
    let mut sorted = report.parameters.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        report.parameters.len(),
        "a returned decompilation must never contain duplicate parameter names: {:?}",
        report.parameters
    );
}

#[test]
fn duplicate_param_name_is_error() {
    // Root cause, constructed directly: a recognised circular hole pattern and a standalone
    // through hole both allocate the `hole_diam_<index>` family, and the two independent counters
    // collide at index 1. The evaluator would keep only the last `param hole_diam_1 = ...;`
    // declaration, silently changing the rebuilt solid.
    let colliding_features = vec![
        RecognizedFeature::CircularHolePattern {
            count: 4,
            pcd_mm: 222.036,
            hole_diameter_mm: 11.0,
            center: [100.0, 75.0, 0.0],
            axis: [0.0, 0.0, 1.0],
            depth_mm: 25.0,
        },
        RecognizedFeature::ThroughHole {
            center: [150.0, 30.0, 12.5],
            axis: [0.0, 0.0, 1.0],
            diameter_mm: 10.0,
            depth_mm: 25.0,
            face_id: 7,
        },
    ];
    let synthetic_error = aether_decompiler::codegen::try_generate_aether_dsl("part", &colliding_features)
        .expect_err("duplicate generated parameter names must be refused");
    match &synthetic_error {
        DecompileError::DuplicateParameter { name, occurrences } => {
            assert_eq!(
                name, "hole_diam_1",
                "the colliding parameter name must be reported verbatim"
            );
            assert_eq!(*occurrences, 2, "both colliding declarations must be counted");
        }
        other => panic!("expected a duplicate-parameter error, got {other:?}"),
    }
    assert!(
        synthetic_error.to_string().contains("hole_diam_1"),
        "the error message must name the duplicate parameter: {synthetic_error}"
    );

    // Evidence replay: the audited bracket part really triggers the collision (DEEP_TEST N8:
    // "出现重名参数 hole_diam_1 两次"), so the checked decompilation entry point must refuse it.
    let snapshot = bracket_snapshot();
    let error = decompile_snapshot("bracket", &snapshot)
        .expect_err("the bracket decompilation must be refused because of duplicate parameter names");
    match &error {
        DecompileError::DuplicateParameter { name, occurrences } => {
            assert!(
                name.contains("hole_diam"),
                "the reported duplicate must be one of the generated hole_diam parameters, got {name}"
            );
            assert!(*occurrences >= 2, "duplicates must be counted, got {occurrences}");
        }
        other => panic!("expected a duplicate-parameter error for the bracket, got {other:?}"),
    }
    assert!(
        error.to_string().contains("duplicate parameter name"),
        "the error must be self-describing: {error}"
    );

    // The verified entry point must also refuse before reconstructing anything.
    let reconstruction_calls = Cell::new(0u32);
    let verified = decompile_snapshot_verified("bracket", &snapshot, |dsl| {
        reconstruction_calls.set(reconstruction_calls.get() + 1);
        reconstruct_volume(dsl)
    });
    assert!(
        matches!(verified, Err(DecompileError::DuplicateParameter { .. })),
        "decompile_snapshot_verified must propagate the duplicate-parameter error"
    );
    assert_eq!(
        reconstruction_calls.get(),
        0,
        "no reconstruction may be attempted for a refused decompilation"
    );
}

#[test]
fn faithful_reconstruction_is_not_lossy() {
    // Normal path: a plain box is recognised exactly, so the round trip is exact and the result
    // must not be mislabelled as lossy just because the lossy machinery exists.
    let snapshot = evaluate_source("let block = box(dx = 100.0mm, dy = 80.0mm, dz = 20.0mm);");
    let report = decompile_snapshot_verified("block", &snapshot, reconstruct_volume)
        .expect("a box decompilation has no duplicate parameters");
    println!(
        "box round trip: source = {:.3} mm^3, reconstructed = {:.3} mm^3, error = {:+.6}% -> lossy = {}",
        report.source_volume_mm3, report.reconstructed_volume_mm3, report.volume_error_percent, report.lossy
    );
    assert!(
        !report.lossy,
        "an exact reconstruction must be reported as lossy=false, got {:+.6}%",
        report.volume_error_percent
    );
    assert!(
        report.absolute_volume_error_percent < LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT,
        "an exact box round trip must stay below the 0.1% threshold, got {:.6}%",
        report.absolute_volume_error_percent
    );
    assert_eq!(
        report.feature_count, 1,
        "a box must recognise exactly the base extrusion feature"
    );
    assert_eq!(
        report.parameters,
        vec![
            "base_length".to_string(),
            "base_width".to_string(),
            "base_height".to_string()
        ],
        "valid generated parameters must be accepted unchanged"
    );
}

#[test]
fn unverifiable_reconstruction_is_refused() {
    // A reconstruction that cannot run must never be certified as exact: no lossy/exact verdict
    // may be reported when the emitted DSL was not actually re-evaluated.
    let snapshot = evaluate_source("let block = box(dx = 100.0mm, dy = 80.0mm, dz = 20.0mm);");
    let error = decompile_snapshot_verified("block", &snapshot, |_dsl| Err("evaluator exploded".to_string()))
        .expect_err("a failed reconstruction must be refused");
    match error {
        DecompileError::Unverifiable { reason } => {
            assert!(
                reason.contains("evaluator exploded"),
                "the reconstruction failure reason must be kept: {reason}"
            );
        }
        other => panic!("expected an unverifiable error, got {other:?}"),
    }
}
