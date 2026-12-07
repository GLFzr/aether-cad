//! WP-I2 / M09 / R56 — tolerance as a first-class DFM / stack-up / inspection input.
//!
//! The three named acceptance criteria are pinned at the product surface in
//! `crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs`; this file pins the manufacturing-layer
//! behaviour the product surface delegates to, so a regression is localized instead of only being
//! visible through the MCP JSON payload.

use aether_assembly::dfm::{tolerance_capability, DfmAuditor, ManufacturingProcess};
use aether_assembly::tolerance::{inspection_plan, worst_case_clearance, ClearanceContribution};
use aether_lang::parser::parse_aether_module;
use aether_lang::tolerance::ToleranceModel;

fn model(source: &str) -> ToleranceModel {
    let module = parse_aether_module(source).expect("fixture must parse");
    ToleranceModel::from_module(&module).expect("fixture tolerance model must validate")
}

/// The task's DFM example: a hole with ±0.001 mm is a high-precision feature, a ±0.2 mm band on
/// the same model is not a finding.
#[test]
fn tolerance_participates_in_dfm_at_the_auditor() {
    let narrow = model(
        "@param(group = \"Bore\", min = 1mm, max = 30mm)\n\
         param bore_d: mm = 10.0mm +-0.001mm;",
    );
    let findings = DfmAuditor::audit_tolerance_feasibility(&narrow.parameters, ManufacturingProcess::Cnc3Axis);
    assert_eq!(findings.len(), 1, "expected one tolerance finding, got {findings:?}");
    assert_eq!(findings[0].code, "DFM-TOL-002");
    assert_eq!(findings[0].severity, "ERROR");
    assert!(
        findings[0].message.contains("bore_d") && findings[0].message.contains("±0.001"),
        "the finding must name the parameter and its band: {}",
        findings[0].message
    );
    assert!(
        findings[0].message.contains("grinding") || findings[0].message.contains("EDM"),
        "the finding must say which process is required: {}",
        findings[0].message
    );

    let wide = model("param bore_d: mm = 10.0mm +-0.2mm;");
    let findings = DfmAuditor::audit_tolerance_feasibility(&wide.parameters, ManufacturingProcess::Cnc3Axis);
    assert!(
        findings.is_empty(),
        "a wide tolerance must not produce a DFM finding: {findings:?}"
    );

    // A parameter with no tolerance is "no requirement" (not a zero-width band).
    let nominal = model("param bore_d: mm = 10.0mm;");
    assert!(DfmAuditor::audit_tolerance_feasibility(&nominal.parameters, ManufacturingProcess::Cnc3Axis).is_empty());

    // The process capability is documented, not hidden in a message: the thresholds are readable.
    let capability = tolerance_capability(ManufacturingProcess::Cnc3Axis);
    assert!(capability.error_below_band_mm < capability.warning_below_band_mm);
}

/// A precision-warning band (`0.04 mm` for ±0.02) is a WARNING; the narrowest band is an ERROR.
#[test]
fn tolerance_dfm_severity_follows_the_capability_threshold() {
    let precision = model("param d: mm = 10.0mm +-0.02mm;");
    let findings = DfmAuditor::audit_tolerance_feasibility(&precision.parameters, ManufacturingProcess::Cnc3Axis);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].code, "DFM-TOL-001");
    assert_eq!(findings[0].severity, "WARNING");
}

/// Worst-case plus/minus stack-up: the nominal clearance may look safe while the tolerance
/// extremes can interfere.
#[test]
fn worst_case_clearance_catches_tolerance_interference() {
    let model = model(
        "param hole_d: mm = 10.00mm +-0.02mm;\n\
         param shaft_d: mm = 9.99mm +-0.015mm;",
    );
    let contributions = vec![
        ClearanceContribution {
            name: "hole_d".into(),
            sign: 1.0,
        },
        ClearanceContribution {
            name: "shaft_d".into(),
            sign: -1.0,
        },
    ];
    let stack = worst_case_clearance(0.01, &model, &contributions).expect("worst-case stack-up");
    assert!(stack.interference_possible, "min clearance {}", stack.min_clearance_mm);
    assert!((stack.min_clearance_mm + 0.025).abs() < 1e-12);
    assert!((stack.max_clearance_mm - 0.045).abs() < 1e-12);
    assert!(
        stack.method.contains("worst-case"),
        "the method statement must say this is not a statistical stack-up: {}",
        stack.method
    );
}

/// The inspection plan is the parameter / nominal / upper / lower / method table the task asks
/// for, and the method follows the band width.
#[test]
fn inspection_plan_lists_nominal_and_method_per_parameter() {
    let model = model(
        "param wide: mm = 100.0mm +-0.2mm;\n\
         param narrow: mm = 10.0mm +-0.001mm;",
    );
    let plan = inspection_plan(&model);
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].parameter, "wide");
    assert_eq!(plan[0].tolerance_band, "±0.2");
    assert!(plan[0].inspection_method.contains("steel rule"));
    assert_eq!(plan[1].parameter, "narrow");
    assert_eq!(plan[1].tolerance_band, "±0.001");
    assert!(plan[1].inspection_method.contains("CMM"));
    assert_eq!(plan[1].cost_class, "high");
    assert!((plan[1].upper_limit - 10.001).abs() < 1e-12);
    assert!((plan[1].lower_limit - 9.999).abs() < 1e-12);
}
