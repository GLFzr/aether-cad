//! WP-I2 / M09 / R56 — tolerance as a first-class model citizen at the shipped MCP surface.
//!
//! These tests drive the product tool dispatcher (`dispatch_mcp_tool`), so the assertions pin the
//! user-visible payloads rather than an internal helper:
//!
//! * `tolerance_participates_in_dfm` — a narrow band produces a DFM finding naming the parameter,
//!   a wide band does not, and a worst-case clearance stack-up is answered from the same snapshot;
//! * `step_pmi_entities_count` — an AP242 export of a tolerance/GD&T model carries countable PMI
//!   entities whose values equal the model's tolerance, while a nominal-only model carries none.

use aether_contracts::StepSchema;
use aether_kernel::step_parser::StepPart21Parser;
use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};

fn dispatch(state: &mut McpWorkspaceState, tool: &str, arguments: Value) -> Value {
    dispatch_mcp_tool(state, tool, &arguments).expect("MCP tool must dispatch")
}

fn apply(state: &mut McpWorkspaceState, source: &str) -> Value {
    let result = dispatch(state, "aether_apply_code_patch", json!({ "source_code": source }));
    assert_eq!(result["supported"], true, "failed to evaluate the fixture: {result}");
    result
}

fn dfm(state: &mut McpWorkspaceState, process: &str, extra: Value) -> Value {
    let mut arguments = json!({ "process": process });
    if let Some(object) = arguments.as_object_mut() {
        for (key, value) in extra.as_object().cloned().unwrap_or_default() {
            object.insert(key, value);
        }
    }
    dispatch(state, "aether_check_dfm_manufacturability", arguments)
}

fn export_bundle(state: &mut McpWorkspaceState, part_name: &str) -> Value {
    let result = dispatch(
        state,
        "aether_export_manufacturing_bundle",
        json!({ "part_name": part_name, "use_ap242": true }),
    );
    assert_eq!(result["supported"], true, "bundle export must succeed: {result}");
    result
}

fn tolerance_findings(payload: &Value) -> &[Value] {
    payload["tolerance_violations"]
        .as_array()
        .map(Vec::as_slice)
        .expect("the DFM payload must carry the tolerance findings list")
}

const NARROW_BORE_SOURCE: &str = "@param(group = \"Bore\", min = 1mm, max = 30mm)\n\
param bore_d: mm = 10.0mm +-0.001mm;\n\
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    \
|> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore_d, depth = 50.0mm);";

const WIDE_BORE_SOURCE: &str = "@param(group = \"Bore\", min = 1mm, max = 30mm)\n\
param bore_d: mm = 10.0mm +-0.2mm;\n\
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    \
|> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore_d, depth = 50.0mm);";

const NOMINAL_BORE_SOURCE: &str = "@param(group = \"Bore\", min = 1mm, max = 30mm)\n\
param bore_d: mm = 10.0mm;\n\
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    \
|> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore_d, depth = 50.0mm);";

/// The register-M09 defect was "the ± tolerance is metadata that participates in nothing". This is
/// the DFM half: a ±0.001 mm bore is a high-precision feature the normal process cannot hold, a
/// ±0.2 mm band is fine, and a nominal-only parameter is "no requirement" (no finding).
#[test]
fn tolerance_participates_in_dfm() {
    // 1. Narrow band: a real DFM finding naming the parameter and its band.
    let mut state = McpWorkspaceState::default();
    apply(&mut state, NARROW_BORE_SOURCE);
    let narrow = dfm(&mut state, "Cnc3Axis", json!({}));
    let findings = tolerance_findings(&narrow);
    assert_eq!(
        findings.len(),
        1,
        "one narrow tolerance must produce one finding: {narrow}"
    );
    assert_eq!(findings[0]["code"], "DFM-TOL-002");
    assert_eq!(findings[0]["severity"], "ERROR");
    let message = findings[0]["message"].as_str().expect("finding message");
    assert!(
        message.contains("bore_d"),
        "the finding must name the parameter: {message}"
    );
    assert!(message.contains("±0.001"), "the finding must state the band: {message}");
    assert!(
        message.contains("grinding") || message.contains("EDM"),
        "the finding must name the special process required: {message}"
    );
    // The finding is part of the combined DFM verdict, not a side channel.
    assert!(narrow["violation_count"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(
        narrow["tolerance_count"], 1,
        "the snapshot row for the toleranced parameter"
    );
    assert_eq!(narrow["tolerance_policy"]["process"], "Cnc3Axis");
    assert_eq!(narrow["tolerance_policy"]["error_below_band_mm"], 0.02);

    // 2. Wide band: no tolerance finding (the process holds it).
    let mut wide_state = McpWorkspaceState::default();
    apply(&mut wide_state, WIDE_BORE_SOURCE);
    let wide = dfm(&mut wide_state, "Cnc3Axis", json!({}));
    assert!(
        tolerance_findings(&wide).is_empty(),
        "a ±0.2 mm band must not produce a tolerance finding: {wide}"
    );
    assert_eq!(
        wide["tolerance_count"], 1,
        "the band is still part of the model snapshot"
    );

    // 3. No tolerance: no row, no finding (not a zero-width band).
    let mut nominal_state = McpWorkspaceState::default();
    apply(&mut nominal_state, NOMINAL_BORE_SOURCE);
    let nominal = dfm(&mut nominal_state, "Cnc3Axis", json!({}));
    assert!(tolerance_findings(&nominal).is_empty());
    assert_eq!(nominal["tolerance_count"], 0);
    assert_eq!(nominal["tolerances"].as_array().map(Vec::len), Some(0));

    // 4. Gate-S draft `C-AUDIT-M09-dfm-tol-fast` fixture: a plain box (no geometric DFM findings)
    //    whose only tolerated parameter is unused by the geometry still gets exactly the
    //    tolerance finding — the band participates in DFM independent of the feature it qualifies.
    let gate_fixture = "@param(group = \"Bore\", min = 1mm, max = 30mm) param bore_d: mm = 10.0mm +-0.001mm;\n\
                        let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";
    let mut gate_state = McpWorkspaceState::default();
    apply(&mut gate_state, gate_fixture);
    let gate = dfm(&mut gate_state, "Cnc3Axis", json!({}));
    assert_eq!(
        gate["violation_count"], 1,
        "a plain box plus one ±0.001 band must produce exactly the tolerance finding: {gate}"
    );
    assert_eq!(tolerance_findings(&gate).len(), 1);
    assert_eq!(tolerance_findings(&gate)[0]["code"], "DFM-TOL-002");
}

/// Worst-case clearance stack-up through the same DFM tool: at the tolerance extremes two features
/// that clear nominally can interfere.
#[test]
fn worst_case_clearance_is_answered_from_the_tolerance_snapshot() {
    let source = "@param(group = \"Fit\", min = 1mm, max = 30mm) param hole_d: mm = 10.00mm +-0.02mm;\n\
                  @param(group = \"Fit\", min = 1mm, max = 30mm) param shaft_d: mm = 9.99mm +-0.015mm;\n\
                  let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";
    let mut state = McpWorkspaceState::default();
    apply(&mut state, source);
    let payload = dfm(
        &mut state,
        "Cnc3Axis",
        json!({
            "worst_case_clearance": {
                "nominal_mm": 0.01,
                "contributions": [
                    { "name": "hole_d", "sign": 1.0 },
                    { "name": "shaft_d", "sign": -1.0 }
                ]
            }
        }),
    );
    let stack = &payload["worst_case_clearance"];
    assert_eq!(
        stack["interference_possible"], true,
        "worst case must be reported: {payload}"
    );
    let min = stack["min_clearance_mm"].as_f64().expect("min clearance");
    assert!((min + 0.025).abs() < 1e-12, "min clearance was {min}");
    let max = stack["max_clearance_mm"].as_f64().expect("max clearance");
    assert!((max - 0.045).abs() < 1e-12, "max clearance was {max}");
    assert!(
        stack["method"].as_str().unwrap_or("").contains("worst-case"),
        "the method statement must say this is a worst-case (not statistical) stack-up"
    );

    // A contribution whose parameter carries no tolerance is refused instead of assumed exact.
    let mut state = McpWorkspaceState::default();
    apply(
        &mut state,
        "param hole_d: mm = 10.0mm +-0.02mm;\nlet b = box(dx = 10.0mm, dy = 10.0mm, dz = 10.0mm);",
    );
    let refusal = dfm(
        &mut state,
        "Cnc3Axis",
        json!({
            "worst_case_clearance": {
                "nominal_mm": 0.1,
                "contributions": [ { "name": "ghost", "sign": 1.0 } ]
            }
        }),
    );
    assert_eq!(
        refusal["supported"], false,
        "an untoleranced contribution must be refused"
    );
    assert!(refusal["reason"].as_str().unwrap_or("").contains("ghost"));
}

/// The inspection plan (parameter / nominal / upper / lower / method) is part of the model
/// introspection payload, and the measurement method follows the band width.
#[test]
fn inspection_plan_is_exposed_by_the_model_snapshot() {
    let source = "@param(group = \"Bore\") param bore_d: mm = 24.0mm +-0.001mm;\n\
                  @param(group = \"Body\") param length: mm = 100.0mm +-0.2mm;\n\
                  let b = box(dx = length, dy = 80.0mm, dz = 50.0mm);";
    let mut state = McpWorkspaceState::default();
    apply(&mut state, source);
    let inspected = dispatch(&mut state, "aether_inspect_ast_and_params", json!({}));
    assert_eq!(inspected["tolerance_model"]["parameter_count"], 2);
    let rows = inspected["inspection_plan"].as_array().expect("inspection plan rows");
    assert_eq!(rows.len(), 2);
    let narrow = rows
        .iter()
        .find(|row| row["parameter"] == "bore_d")
        .expect("the narrow parameter row");
    assert_eq!(narrow["tolerance_band"], "±0.001");
    assert_eq!(narrow["upper_limit"], 24.001);
    assert_eq!(narrow["lower_limit"], 23.999);
    assert!(narrow["inspection_method"].as_str().unwrap_or("").contains("CMM"));
    let wide = rows
        .iter()
        .find(|row| row["parameter"] == "length")
        .expect("the wide parameter row");
    assert!(wide["inspection_method"].as_str().unwrap_or("").contains("steel rule"));
    // The PMI side of the snapshot is visible too (2 dimensional sizes for 2 tolerated params).
    assert_eq!(inspected["pmi"]["entity_count"], 2);
}

const PMI_SOURCE: &str = "@param(group = \"Bore\", min = 20mm, max = 30mm)\n\
param bore_d: mm = 24.0mm +-0.021mm;\n\
@datum(letter = \"A\");\n\
@geometric_tolerance(kind = \"FLATNESS\", zone = 0.05mm, datum = \"A\");\n\
let valve = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";

/// The register-M09 STEP half: the tolerance/GD&T model must reach the exported AP242 file as
/// countable PMI entities whose values equal the model's tolerance — and a nominal-only model must
/// carry none.
#[test]
fn step_pmi_entities_count() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, PMI_SOURCE);
    let bundle = export_bundle(&mut state, "WP-I2-PMI");
    let stp = bundle["bundle"]["stp"].as_str().expect("STEP text");
    assert_eq!(
        aether_contracts::step_file_schema(stp.as_bytes()).expect("FILE_SCHEMA"),
        StepSchema::Ap242,
        "PMI is AP242 semantics; the export must still declare AP242"
    );
    let pmi = &bundle["pmi"];
    let entity_count = pmi["entity_count"].as_u64().expect("PMI entity count");
    assert!(entity_count >= 1, "the AP242 file must carry PMI entities, got {pmi}");
    assert_eq!(pmi["datum_features"], 1, "one @datum tag -> one DATUM_FEATURE: {pmi}");
    assert_eq!(
        pmi["geometric_tolerances"], 1,
        "one @geometric_tolerance -> one GEOMETRIC_TOLERANCE: {pmi}"
    );
    assert_eq!(
        pmi["dimensional_sizes"], 1,
        "one tolerated @param -> one DIMENSIONAL_SIZE: {pmi}"
    );
    assert!(
        pmi["entities"]
            .as_array()
            .map(|entities| entities.iter().any(|entity| entity == "dimensional_size:bore_d"))
            .unwrap_or(false),
        "the PMI entities must name the source parameter: {pmi}"
    );
    assert!(
        stp.contains("DIMENSIONAL_SIZE_WITH_PATH('bore_d'"),
        "parameter-named dimensional size"
    );
    assert!(
        stp.contains("GEOMETRIC_TOLERANCE('FLATNESS'"),
        "GD&T tag as a geometric tolerance"
    );
    assert!(stp.contains("DATUM_FEATURE('A'"), "datum tag as a datum feature");

    // B1 (review WP-I2): entity counting is not enough — the shipped AP242 entity graph must be
    // closed (every `#N` reference defined), otherwise a strict reader drops the GD&T entity.
    let graph = aether_kernel::step_io::check_step_entity_graph(stp).expect("STEP entity graph");
    println!("[WP-I2 B1] product STEP entity graph: {graph:?}");
    assert!(
        graph.undefined_references.is_empty(),
        "the exported AP242 payload has dangling entity references: {:?}",
        graph.undefined_references
    );

    // The values correspond to the model tolerance, verified by reading the file back.
    let reparsed = StepPart21Parser::parse_stp_to_solid(stp).expect("the exported AP242 payload must parse");
    let dimensional_sizes = reparsed
        .pmi_annotations
        .iter()
        .filter(|annotation| {
            matches!(
                annotation,
                aether_kernel::exact_brep::StepPmiAnnotation::DimensionalSizeWithTolerance { .. }
            )
        })
        .count();
    assert_eq!(dimensional_sizes, 1);
    let bore = reparsed
        .pmi_annotations
        .iter()
        .find_map(|annotation| match annotation {
            aether_kernel::exact_brep::StepPmiAnnotation::DimensionalSizeWithTolerance {
                name,
                nominal_mm,
                upper_dev_mm,
                lower_dev_mm,
                ..
            } if name == "bore_d" => Some((*nominal_mm, *upper_dev_mm, *lower_dev_mm)),
            _ => None,
        })
        .expect("the bore dimensional size must round-trip");
    assert!((bore.0 - 24.0).abs() < 1e-9, "nominal: {}", bore.0);
    assert!((bore.1 - 0.021).abs() < 1e-9, "upper deviation: {}", bore.1);
    assert!((bore.2 + 0.021).abs() < 1e-9, "lower deviation: {}", bore.2);
    // B1: the GD&T tolerance zone must read back as the written 0.05 mm (it read back as 0.0 when
    // the measure entity id was dangling).
    let zone = reparsed
        .pmi_annotations
        .iter()
        .find_map(|annotation| match annotation {
            aether_kernel::exact_brep::StepPmiAnnotation::GeometricTolerance { tolerance_zone_mm, .. } => {
                Some(*tolerance_zone_mm)
            }
            _ => None,
        })
        .expect("the FLATNESS geometric tolerance must round-trip");
    println!("[WP-I2 B1] GD&T zone read back from the product STEP = {zone} mm");
    assert!(
        (zone - 0.05).abs() <= 0.05 * 1e-12,
        "the GD&T tolerance zone must read back as 0.05 mm, got {zone}"
    );

    // A nominal-only model must not get a fabricated PMI entity (action 3).
    let mut nominal_state = McpWorkspaceState::default();
    apply(
        &mut nominal_state,
        "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);",
    );
    let plain = export_bundle(&mut nominal_state, "WP-I2-NO-PMI");
    assert_eq!(
        plain["pmi"]["entity_count"], 0,
        "a nominal-only model must carry no PMI: {}",
        plain["pmi"]
    );
    let plain_stp = plain["bundle"]["stp"].as_str().expect("STEP text");
    assert!(!plain_stp.contains("DIMENSIONAL_SIZE_WITH_PATH"));
    assert!(!plain_stp.contains("GEOMETRIC_TOLERANCE("));
    assert!(!plain_stp.contains("DATUM_FEATURE("));
}

/// The bundle's parametric drawing channel carries the model tolerance band in the DXF dimension
/// text (the HTTP `/api/export/drawing_dxf` channel is WP-D4's and cannot take a tolerance argument
/// without touching `aether-app`, which is outside this work package's scope).
#[test]
fn bundle_drawing_carries_tolerance() {
    let source = "@param(group = \"Body\", min = 80mm, max = 120mm) param L: mm = 100.0mm +-0.02mm;\n\
                  let b = box(dx = L, dy = 80.0mm, dz = 50.0mm);";
    let mut state = McpWorkspaceState::default();
    apply(&mut state, source);
    let bundle = export_bundle(&mut state, "WP-I2-TOL-PLATE");
    let drawing = &bundle["drawing"];
    assert_eq!(
        drawing["available"], true,
        "the drawing channel must be available: {drawing}"
    );
    assert_eq!(drawing["dimension_count"], 1);
    assert_eq!(drawing["tolerance_dimension_count"], 1);
    assert_eq!(drawing["dimensions"][0]["label"], "L");
    assert_eq!(drawing["dimensions"][0]["tolerance"], "±0.02");
    let dxf = bundle["bundle"]["drawing_dxf"].as_str().expect("drawing DXF");
    assert!(
        dxf.contains("100 %%p0.02"),
        "the DXF dimension text must carry the tolerance band"
    );
}

/// An invalid tolerance is refused by the patch entry point (task WP-I2 action 3): a non-finite
/// band and an upper-below-lower band both fail instead of being silently ignored.
#[test]
fn invalid_tolerance_is_rejected_by_apply() {
    let digits = "9".repeat(400);
    let non_finite = format!(
        "@param(group = \"Bore\") param bore_d: mm = 24.0mm +-{digits}mm;\n\
         let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);"
    );
    let mut state = McpWorkspaceState::default();
    let error = dispatch_mcp_tool(
        &mut state,
        "aether_apply_code_patch",
        &json!({ "source_code": non_finite }),
    )
    .expect_err("a non-finite tolerance must fail the patch");
    assert!(error.contains("not finite"), "unexpected error: {error}");

    let inverted = "@param(upper_tol = 0.01mm, lower_tol = 0.02mm) param bore_d: mm = 24.0mm;\n\
                    let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";
    let mut state = McpWorkspaceState::default();
    let error = dispatch_mcp_tool(
        &mut state,
        "aether_apply_code_patch",
        &json!({ "source_code": inverted }),
    )
    .expect_err("upper < lower must fail the patch");
    assert!(error.contains("upper deviation"), "unexpected error: {error}");

    // And a valid unilateral band is accepted (not over-rejected).
    let mut state = McpWorkspaceState::default();
    let applied = dispatch(
        &mut state,
        "aether_apply_code_patch",
        json!({ "source_code": "@param(upper_tol = 0.021mm, lower_tol = 0.0mm) param bore_d: mm = 24.0mm;\nlet b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);" }),
    );
    assert_eq!(applied["supported"], true, "a valid unilateral band must be accepted");
}
