//! WP-I2 (M09/R56) proven-red baseline probe — runs against **master `60db96a`** using only APIs
//! that exist there. Copied into `G:/newcad/.worktrees/WP-I2-red/crates/aether-mcp/tests/` for the
//! baseline run and deleted from the task branch afterwards (kept as evidence).
//!
//! Each `baseline_*` test asserts the corresponding WP-I2 acceptance criterion. On master every
//! one of them must fail, measuring the defect instead of describing it: the `±` tolerance is
//! parsed metadata that no consumer reads, and the STEP export is AP242 without a single PMI
//! entity (register M09: "±0.02 仅元数据；STEP 无 PMI 实体").

use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};

fn dispatch(state: &mut McpWorkspaceState, tool: &str, arguments: Value) -> Value {
    dispatch_mcp_tool(state, tool, &arguments).expect("MCP tool must dispatch")
}

fn apply(state: &mut McpWorkspaceState, source: &str) {
    let result = dispatch(state, "aether_apply_code_patch", json!({ "source_code": source }));
    assert_eq!(result["supported"], true, "the fixture must evaluate on master: {result}");
}

const NARROW_BORE_SOURCE: &str = "@param(group = \"Bore\", min = 1mm, max = 30mm)\n\
param bore_d: mm = 10.0mm +-0.001mm;\n\
let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    \
|> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore_d, depth = 50.0mm);";

const PMI_SOURCE: &str = "@param(group = \"Bore\", min = 20mm, max = 30mm)\n\
param bore_d: mm = 24.0mm +-0.021mm;\n\
@datum(letter = \"A\");\n\
@geometric_tolerance(kind = \"FLATNESS\", zone = 0.05mm, datum = \"A\");\n\
let valve = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";

#[test]
fn baseline_tolerance_participates_in_dfm() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, NARROW_BORE_SOURCE);
    let payload = dispatch(
        &mut state,
        "aether_check_dfm_manufacturability",
        json!({ "process": "Cnc3Axis" }),
    );
    let findings = payload
        .get("tolerance_violations")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    println!(
        "BASELINE tolerance_participates_in_dfm: the DFM payload carries no tolerance findings \
         ({findings}); its keys are {:?}. Master parses `+-0.001mm` into ParamDecl::tolerance_upper/\
         lower and no consumer ever reads it (register M09), so the DFM verdict is identical to a \
         nominal-only model.",
        payload.as_object().map(|object| object.keys().cloned().collect::<Vec<_>>())
    );
    assert!(
        findings >= 1,
        "baseline M09: a ±0.001 mm band does not participate in DFM ({findings} tolerance findings)"
    );
}

#[test]
fn baseline_step_pmi_entities_count() {
    let mut state = McpWorkspaceState::default();
    apply(&mut state, PMI_SOURCE);
    let payload = dispatch(
        &mut state,
        "aether_export_manufacturing_bundle",
        json!({ "part_name": "WP-I2-BASELINE", "use_ap242": true }),
    );
    assert_eq!(payload["supported"], true, "the bundle export must succeed on master: {payload}");
    let stp = payload["bundle"]["stp"].as_str().unwrap_or("");
    let count = ["DIMENSIONAL_SIZE_WITH_PATH", "GEOMETRIC_TOLERANCE", "DATUM_FEATURE"]
        .iter()
        .map(|entity| stp.matches(entity).count())
        .sum::<usize>();
    println!(
        "BASELINE step_pmi_entities_count: STEP bytes={} PMI entity-name occurrences={count} \
         (the file declares AP242 but carries no DIMENSIONAL_SIZE/GEOMETRIC_TOLERANCE/DATUM \
         entity; register M09 \"STEP 无 PMI 实体\")",
        stp.len()
    );
    assert!(
        count >= 1,
        "baseline M09: the exported AP242 file carries 0 PMI entities ({count}) although the model \
         declares a ±0.021 mm tolerance and a datum/GD&T annotation"
    );
}
