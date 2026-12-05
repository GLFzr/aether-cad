//! WP-I10 / M10 — design tables and parameter sweeps (`aether_parameter_sweep`).
//!
//! The audited gap (register M10): "no DSL/design-table/sweep/config API at all; 18 APIs and not
//! one can drive multi-configuration evaluation". These tests pin the two required behaviours:
//!
//! 1. [`design_table_drives_5_configs`] — one model, five parameter groups, five *different*
//!    volumes, each checked against the closed-form box volume `dx * dy * dz`;
//! 2. [`parameter_sweep_reports_errors_per_row`] — a bad row is reported as that row's own error
//!    and the remaining rows still evaluate (one malformed configuration never aborts the batch).
//!
//! They are complemented by the range-expansion, unknown-name/empty-table and fresh-workspace
//! tests below, plus a **non-box** oracle ([`design_table_non_box_boolean_config_matches_closed_form`]):
//! a plain box's kernel volume coincides with its bbox product, so a bbox-derived implementation
//! would satisfy a box-only criterion. The through-hole part's closed-form volume
//! `w*60*50 - pi*10^2*50` differs from its bbox product by the whole hole volume, which pins the
//! number to a real kernel measurement. All of them go through the product entry point
//! (`aether_mcp::tools::dispatch_mcp_tool`) — never through a private kernel helper.

use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};

const TOOL: &str = "aether_parameter_sweep";

/// One box with two declared length parameters: volume = w * 80 * h (closed form), bbox
/// [0,0,0]..[w,80,h]. Declared bounds are 10mm..200mm for both, so overrides outside that range
/// must be refused by the S08 `@param` validation path.
const BOX_MODEL: &str = r#"
@param(group = "Body", min = 10mm, max = 200mm)
param w = 100.0mm;
@param(group = "Body", min = 10mm, max = 200mm)
param h = 50.0mm;
let plate = box(dx = w, dy = 80.0mm, dz = h);
"#;

/// Non-box model for the measurement-source oracle: a plate with a through bore. The hole is
/// concentric-free (center [50,30,0]) and stays inside every table row (w in 80..120), so the
/// closed-form volume is `w*60*50 - pi*10^2*50` for every configuration while the bbox product is
/// `w*60*50` — a bbox self-computation would be wrong by exactly the hole volume.
const HOLE_MODEL: &str = r#"
@param(group = "Body", min = 50mm, max = 150mm)
param w = 100.0mm;
let plate = box(dx = w, dy = 60.0mm, dz = 50.0mm)
    |> drill_hole(center = [50.0mm, 30.0mm, 0.0mm], diameter = 20.0mm, depth = 50.0mm);
"#;

fn sweep(args: Value) -> Value {
    let mut state = McpWorkspaceState::default();
    dispatch_mcp_tool(&mut state, TOOL, &args).expect("a valid sweep request must dispatch")
}

/// Closed-form volume of the BOX_MODEL box (mm^3).
fn closed_form_volume(w: f64, h: f64) -> f64 {
    w * 80.0 * h
}

/// Closed-form volume of one HOLE_MODEL plate (mm^3): plate minus through bore.
fn closed_form_hole_volume(w: f64) -> f64 {
    w * 60.0 * 50.0 - std::f64::consts::PI * 10.0 * 10.0 * 50.0
}

#[test]
fn design_table_drives_5_configs() {
    // Five configurations, all inside the declared 10..200 mm bounds, each with a distinct
    // closed-form volume so "5 configurations" cannot be satisfied by one cached result repeated
    // five times.
    let table = json!([
        {"w": 10.0, "h": 20.0},
        {"w": 20.0, "h": 40.0},
        {"w": 40.0, "h": 60.0},
        {"w": 80.0, "h": 100.0},
        {"w": 160.0, "h": 200.0},
    ]);
    let result = sweep(json!({
        "source_code": BOX_MODEL,
        "table": table,
        "density_kg_m3": 7850.0,
    }));

    assert_eq!(result["tool"], TOOL);
    assert_eq!(result["supported"], true, "{}", result);
    assert_eq!(result["status"], "ok");
    assert_eq!(
        result["source"], "kernel",
        "the numbers must come from the kernel: {result}"
    );
    assert_eq!(result["config_count"], 5);
    assert_eq!(result["ok_count"], 5, "every configuration must evaluate: {result}");
    assert_eq!(result["error_count"], 0);
    assert_eq!(
        result["distinct_volume_count"], 5,
        "five configurations -> five different volumes"
    );
    assert_eq!(result["mesh_included"], false, "a sweep must not ship tessellations");
    assert_eq!(result["param_names"], json!(["w", "h"]));

    let configs = result["configs"].as_array().expect("configs must be an array");
    assert_eq!(configs.len(), 5);
    let mut volumes: Vec<f64> = Vec::with_capacity(5);
    for (index, config) in configs.iter().enumerate() {
        assert_eq!(config["index"].as_u64(), Some(index as u64), "rows must be echoed 1:1");
        assert_eq!(config["ok"], true, "configuration {index} failed: {config}");
        assert_eq!(config["step_count"].as_u64(), Some(1), "one-step box model");

        let w = config["params"]["w"].as_f64().expect("w echo");
        let h = config["params"]["h"].as_f64().expect("h echo");
        let expected_volume = closed_form_volume(w, h);

        let volume = config["volume_mm3"].as_f64().expect("volume_mm3");
        let volume_rel_error = (volume - expected_volume).abs() / expected_volume;
        assert!(
            volume_rel_error <= 1e-9,
            "configuration {index} (w={w}, h={h}): volume {volume} vs closed form {expected_volume} \
             (rel error {volume_rel_error:e})"
        );

        let bbox_min = config["bbox_min_mm"].as_array().expect("bbox_min_mm");
        let bbox_max = config["bbox_max_mm"].as_array().expect("bbox_max_mm");
        for (axis, want) in [(0usize, w), (1, 80.0), (2, h)] {
            let got = bbox_max[axis].as_f64().expect("bbox component");
            assert!(
                (got - want).abs() <= 1e-6,
                "configuration {index} axis {axis}: bbox max {got} vs closed form {want}"
            );
        }
        for (axis, bound) in bbox_min.iter().enumerate() {
            let got = bound.as_f64().expect("bbox component");
            assert!(
                got.abs() <= 1e-6,
                "configuration {index}: bbox min axis {axis} should be 0, got {got}"
            );
        }

        // Mass = volume * density with the explicitly assigned material (WP-D1 channel).
        let mass = config["mass_kg"].as_f64().expect("mass_kg");
        let expected_mass = volume * 1e-9 * 7850.0;
        assert!(
            (mass - expected_mass).abs() / expected_mass <= 1e-12,
            "configuration {index}: mass {mass} kg vs closed form {expected_mass} kg"
        );
        assert_eq!(config["density_source"], "Assigned");
        volumes.push(volume);
    }

    // The five volumes must really differ, not just be reported as five rows.
    for i in 0..volumes.len() {
        for j in (i + 1)..volumes.len() {
            assert!(
                (volumes[i] - volumes[j]).abs() > 1.0,
                "volumes of configurations {i} and {j} are indistinguishable: {} vs {}",
                volumes[i],
                volumes[j]
            );
        }
    }
}

#[test]
fn parameter_sweep_reports_errors_per_row() {
    // Rows 1 (below min = 10mm) and 3 (above max = 200mm) are invalid. The batch must not crash:
    // each bad row carries its own error, and the good rows around it still evaluate.
    let table = json!([
        {"w": 10.0, "h": 20.0},  // ok
        {"w": 5.0, "h": 20.0},   // below the declared min
        {"w": 40.0, "h": 60.0},  // ok, after a bad row
        {"w": 500.0, "h": 60.0}, // above the declared max
    ]);
    let result = sweep(json!({ "source_code": BOX_MODEL, "table": table }));

    assert_eq!(result["supported"], true, "the batch itself must run: {result}");
    assert_eq!(result["status"], "ok");
    assert_eq!(result["config_count"], 4, "all four rows are reported");
    assert_eq!(result["ok_count"], 2, "the two valid rows must evaluate: {result}");
    assert_eq!(
        result["error_count"], 2,
        "the two invalid rows must be errors: {result}"
    );

    let configs = result["configs"].as_array().expect("configs");
    assert_eq!(configs.len(), 4);

    assert_eq!(configs[0]["ok"], true, "row 0 must evaluate: {}", configs[0]);
    let volume0 = configs[0]["volume_mm3"].as_f64().expect("volume");
    assert!((volume0 - closed_form_volume(10.0, 20.0)).abs() / volume0 <= 1e-9);

    assert_eq!(
        configs[1]["ok"], false,
        "row 1 is below the declared min: {}",
        configs[1]
    );
    let below = configs[1]["error"].as_str().expect("row 1 must carry a reason");
    assert!(
        below.contains("'w'"),
        "the error must name the offending parameter: {below}"
    );
    assert!(below.contains("min"), "the error must name the violated bound: {below}");
    assert!(
        below.contains("10"),
        "the error must quote the declared bound (10mm): {below}"
    );

    // The row after a bad row must still be evaluated — this is the "no whole-batch abort" pin.
    assert_eq!(
        configs[2]["ok"], true,
        "a bad row must not stop the following rows: {}",
        configs[2]
    );
    let volume2 = configs[2]["volume_mm3"].as_f64().expect("volume");
    assert!((volume2 - closed_form_volume(40.0, 60.0)).abs() / volume2 <= 1e-9);

    assert_eq!(
        configs[3]["ok"], false,
        "row 3 is above the declared max: {}",
        configs[3]
    );
    let above = configs[3]["error"].as_str().expect("row 3 must carry a reason");
    assert!(
        above.contains("'w'"),
        "the error must name the offending parameter: {above}"
    );
    assert!(above.contains("max"), "the error must name the violated bound: {above}");
}

#[test]
fn parameter_ranges_expand_to_a_cartesian_product() {
    // 2 values of w x 3 samples of h = 6 configurations, deterministic order (same order for two
    // identical calls) so a report can be diffed between runs.
    let args = json!({
        "source_code": BOX_MODEL,
        "ranges": { "w": [10.0, 20.0], "h": {"min": 10.0, "max": 30.0, "steps": 3} },
    });
    let first = sweep(args.clone());
    let second = sweep(args);
    assert_eq!(first["supported"], true, "{}", first);
    assert_eq!(first["config_count"], 6);
    assert_eq!(first["ok_count"], 6, "{}", first);
    assert_eq!(first["error_count"], 0);
    assert_eq!(first["encoding"], "ranges");
    // w*h pairs: 100,200,300 / 200,400,600 -> 5 distinct products.
    assert_eq!(first["distinct_volume_count"], 5);

    let mut params = Vec::new();
    for config in first["configs"].as_array().expect("configs") {
        assert_eq!(config["ok"], true, "{}", config);
        let w = config["params"]["w"].as_f64().expect("w");
        let h = config["params"]["h"].as_f64().expect("h");
        let expected = closed_form_volume(w, h);
        let volume = config["volume_mm3"].as_f64().expect("volume");
        assert!(
            (volume - expected).abs() / expected <= 1e-9,
            "w={w}, h={h}: volume {volume} vs closed form {expected}"
        );
        params.push((w, h));
    }
    assert_eq!(
        params,
        vec![
            (10.0, 10.0),
            (20.0, 10.0),
            (10.0, 20.0),
            (20.0, 20.0),
            (10.0, 30.0),
            (20.0, 30.0)
        ],
        "range expansion order must be deterministic"
    );

    // The two calls must be byte-identical (no cache-dependent reordering).
    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        serde_json::to_string(&second).unwrap(),
        "the same sweep must report the same payload twice"
    );
}

#[test]
fn unknown_parameter_and_empty_table_are_explicit_errors() {
    let mut state = McpWorkspaceState::default();

    // Unknown parameter name: a design-table column the model never declared would silently do
    // nothing, so it must be refused for the whole call (table-definition defect).
    let unknown = dispatch_mcp_tool(
        &mut state,
        TOOL,
        &json!({ "source_code": BOX_MODEL, "table": [{"w": 10.0, "h": 20.0, "bogus": 1.0}] }),
    )
    .expect_err("an unknown parameter name must be an error, not a silent no-op");
    assert!(
        unknown.contains("bogus"),
        "the error must name the unknown parameter: {unknown}"
    );
    assert!(
        unknown.contains("Declared parameters") && unknown.contains("w") && unknown.contains("h"),
        "the error must list the declared parameters: {unknown}"
    );

    // Empty table: a sweep of zero configurations is not a success.
    let empty = dispatch_mcp_tool(&mut state, TOOL, &json!({ "source_code": BOX_MODEL, "table": [] }))
        .expect_err("an empty design table must be an error");
    assert!(empty.contains("empty"), "the empty-table error must say so: {empty}");

    // An out-of-range *override* is refused by the S08 path even when it arrives through the
    // explicit override API (not only through the model's declared default).
    let out_of_range = dispatch_mcp_tool(
        &mut state,
        TOOL,
        &json!({ "source_code": BOX_MODEL, "table": [{"w": 10.0, "h": 2000.0}] }),
    )
    .expect("the batch request dispatches");
    assert_eq!(out_of_range["ok_count"], 0, "{}", out_of_range);
    assert_eq!(out_of_range["error_count"], 1);
    let reason = out_of_range["configs"][0]["error"].as_str().expect("row reason");
    assert!(reason.contains("'h'") && reason.contains("max"), "{reason}");

    // Both encodings at once is ambiguous, not merged.
    let ambiguous = dispatch_mcp_tool(
        &mut state,
        TOOL,
        &json!({ "source_code": BOX_MODEL, "table": [{"w": 10.0}], "ranges": {"w": [10.0]} }),
    )
    .expect_err("table and ranges are alternatives, not additive");
    assert!(ambiguous.contains("either"), "{ambiguous}");
}

#[test]
fn sweep_on_an_empty_workspace_is_an_honest_refusal() {
    // No source in the workspace and none in the request: supported=false with a hint, never an
    // invented sweep of zero geometry.
    let mut state = McpWorkspaceState::default();
    let result = dispatch_mcp_tool(&mut state, TOOL, &json!({ "table": [{"w": 10.0}] }))
        .expect("a missing model is a refusal, not a protocol error");
    assert_eq!(result["tool"], TOOL);
    assert_eq!(result["supported"], false, "{}", result);
    assert_eq!(result["status"], "unsupported");
    assert!(
        result["reason"].as_str().map(|r| !r.is_empty()) == Some(true),
        "the refusal must carry a reason: {}",
        result
    );
    assert!(
        result["hint"].as_str().map(|h| !h.is_empty()) == Some(true),
        "the refusal must carry an actionable hint: {}",
        result
    );
}

/// WP-I10 review ④-1: the box-only criterion above cannot distinguish "volume measured from the
/// kernel" from "volume computed from the bounding box" — for a plain box the two are equal, and
/// the reviewer's destructive experiment (replacing the reported volume with the bbox product)
/// stayed green. This configuration removes that ambiguity: the design table drives a **through
/// hole** part, whose closed-form volume `w*60*50 - pi*10^2*50` differs from the bbox product
/// `w*60*50` by the whole hole volume (15707.963267948966 mm^3, ~7% of the smallest row). A
/// bbox-derived or model-literal shortcut therefore fails this assertion by construction, while a
/// real kernel measurement passes it.
#[test]
fn design_table_non_box_boolean_config_matches_closed_form() {
    // Three widths, all inside the declared 50..150 mm bounds; the fixed hole (center x = 50mm,
    // radius 10mm) stays inside every row (40..60 < [0, w] for w >= 80).
    let table = json!([{"w": 80.0}, {"w": 100.0}, {"w": 120.0}]);
    let result = sweep(json!({
        "source_code": HOLE_MODEL,
        "table": table,
        "density_kg_m3": 7850.0,
    }));

    assert_eq!(result["supported"], true, "{}", result);
    assert_eq!(result["status"], "ok");
    assert_eq!(result["config_count"], 3);
    assert_eq!(
        result["ok_count"], 3,
        "every hole configuration must evaluate: {result}"
    );
    assert_eq!(result["error_count"], 0);
    assert_eq!(
        result["distinct_volume_count"], 3,
        "three widths -> three distinct hole volumes"
    );

    let configs = result["configs"].as_array().expect("configs");
    assert_eq!(configs.len(), 3);
    for (index, config) in configs.iter().enumerate() {
        assert_eq!(config["ok"], true, "configuration {index} failed: {config}");
        assert_eq!(
            config["step_count"].as_u64(),
            Some(2),
            "box + drill_hole is a two-step pipeline"
        );

        let w = config["params"]["w"].as_f64().expect("w echo");
        let hole_volume = std::f64::consts::PI * 10.0 * 10.0 * 50.0;
        let expected = closed_form_hole_volume(w);
        let volume = config["volume_mm3"].as_f64().expect("volume_mm3");
        let rel_error = (volume - expected).abs() / expected;
        assert!(
            rel_error <= 1e-9,
            "configuration {index} (w={w}): hole volume {volume} vs closed form {expected} \
             (rel error {rel_error:e})"
        );

        // The measurement-source pin: the reported volume must differ from the bbox product by
        // exactly the hole volume. A bbox self-computation, or any shortcut that ignores the
        // boolean subtraction, lands on the bbox product and fails here.
        let bbox_min = config["bbox_min_mm"].as_array().expect("bbox_min_mm");
        let bbox_max = config["bbox_max_mm"].as_array().expect("bbox_max_mm");
        let extents: Vec<f64> = (0..3)
            .map(|axis| {
                bbox_max[axis].as_f64().expect("bbox max component")
                    - bbox_min[axis].as_f64().expect("bbox min component")
            })
            .collect();
        let bbox_product = extents[0] * extents[1] * extents[2];
        let plate_volume = w * 60.0 * 50.0;
        assert!(
            (bbox_product - plate_volume).abs() <= 1e-6,
            "the bbox product of configuration {index} must be the full plate \
             ({bbox_product} vs {plate_volume})"
        );
        assert!(
            (bbox_product - volume - hole_volume).abs() <= 1e-6,
            "configuration {index}: kernel volume {volume} must differ from the bbox product \
             {bbox_product} by the hole volume {hole_volume} — a bbox-derived number cannot pass"
        );

        // Mass still follows the measured volume at the assigned density (WP-D1 channel).
        let mass = config["mass_kg"].as_f64().expect("mass_kg");
        let expected_mass = volume * 1e-9 * 7850.0;
        assert!(
            (mass - expected_mass).abs() / expected_mass <= 1e-12,
            "configuration {index}: mass {mass} kg vs {expected_mass} kg"
        );
    }
}
