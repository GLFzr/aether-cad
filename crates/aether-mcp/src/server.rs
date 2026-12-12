use serde_json::{json, Value};
use std::io::{BufRead, Write};

use crate::tools::{dispatch_mcp_tool, list_mcp_tools, McpWorkspaceState};

/// JSON-RPC 2.0 MCP Server supporting stdio streaming and direct message dispatch.
#[derive(Default)]
pub struct AetherMcpServer {
    pub state: McpWorkspaceState,
}

impl AetherMcpServer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle_jsonrpc_request(&mut self, req: &Value) -> Option<Value> {
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        if method == "notifications/initialized" {
            return None;
        }

        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "aether-cad-mcp",
                    "version": "1.0.0"
                }
            })),
            "tools/list" => {
                let tools: Vec<Value> = list_mcp_tools()
                    .into_iter()
                    .map(|t| {
                        json!({
                            "name": t.name,
                            "description": t.description,
                            "inputSchema": t.input_schema
                        })
                    })
                    .collect();
                Ok(json!({ "tools": tools }))
            }
            "tools/call" => {
                let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                dispatch_mcp_tool(&mut self.state, tool_name, &args)
            }
            "resources/list" => Ok(json!({
                "resources": [
                    { "uri": "aether://workspace/source.aether", "name": "Active AetherScript Source", "mimeType": "text/plain" },
                    { "uri": "aether://workspace/snapshots", "name": "4D Constructive Snapshots", "mimeType": "application/json" },
                    { "uri": "aether://workspace/spatial_anchors", "name": "User 3D Brush Spatial Anchors", "mimeType": "application/json" }
                ]
            })),
            "prompts/list" => Ok(json!({
                "prompts": [
                    { "name": "catia_parametric_part", "description": "CATIA-grade parametric solid modeling specification prompt" },
                    { "name": "class_a_gsd_g3_surface", "description": "Class-A GSD G3-continuous NURBS surfacing prompt" },
                    { "name": "step_dumb_solid_decompile", "description": "STEP dumb-solid AAG reverse-engineering prompt" }
                ]
            })),
            other => {
                return Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32601, "message": format!("Method not found: {}", other) }
                }));
            }
        };

        match result {
            Ok(res) => Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": res
            })),
            Err(err_msg) => Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32000, "message": err_msg }
            })),
        }
    }

    pub fn run_stdio_loop(&mut self) -> std::io::Result<()> {
        let stdin = std::io::stdin();
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        for line in stdin.lock().lines() {
            let l = line?;
            if l.trim().is_empty() {
                continue;
            }
            let Ok(val) = serde_json::from_str::<Value>(&l) else {
                continue;
            };
            if let Some(resp) = self.handle_jsonrpc_request(&val) {
                writeln!(out, "{}", serde_json::to_string(&resp).unwrap())?;
                out.flush()?;
            }
        }
        Ok(())
    }
}

// This suite pins the **analytic-backend workspace semantics** (analytic-only tools report
// `supported: true`, analytic `edge_metadata` sampling, analytic HLR/self-healing channels). Under
// `--features occt` the product path runs `AutoKernel`, where three of these tools correctly report
// `supported: false` with a reason and the OCCT edge-metadata channel has a known degenerate-edge
// defect; the assertions are therefore out of scope by design in OCCT mode, not relaxed. See
// `docs/evidence/T6.5_assertion_ownership.md` (T6.5) for the per-test ownership map.
#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::{
        ConstructiveOpKind, ConstructiveStepSnapshot, SelfHealingWarningContract, SourceSpanContract,
        TessellatedSolidContract,
    };
    // Used by the spatial-anchor round-trip in the tool menu test (which now runs in both builds).
    #[allow(unused_imports)]
    use aether_contracts::SpatialAnchorContract;
    use serde_json::{json, Value};

    /// The six tools the audit flagged as fabricated. On an empty workspace each must return an
    /// explicit `supported: false` result instead of invented geometry.
    ///
    /// `aether_get_spatial_anchors` used to be here; it is not a stub anymore. The workbench
    /// viewport now registers anchors through the HTTP channel (`POST /api/anchors`) into this
    /// server's state, so an empty list is a real answer (see the negative control below).
    const FORMER_STUB_TOOLS: [&str; 6] = [
        "aether_render_section_cut",
        "aether_fit_nurbs_from_point_cloud",
        "aether_evaluate_surface_continuity",
        "aether_run_fast_fea_static",
        "aether_search_standard_parts",
        "aether_check_dfm_manufacturability",
    ];

    const VALVE_SOURCE: &str = "@param(group = \"Body\", min = 40mm, max = 250mm)\n\
param length = 100.0mm;\n\
let valve = box(dx = length, dy = 80.0mm, dz = 50.0mm)\n    \
|> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 24.0mm, depth = 50.0mm);";

    fn flag(value: &Value) -> bool {
        value.as_bool() == Some(true)
    }

    fn list_tools(srv: &mut AetherMcpServer) -> Vec<Value> {
        srv.handle_jsonrpc_request(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .unwrap()["result"]["tools"]
            .as_array()
            .cloned()
            .unwrap()
    }

    fn call_tool(srv: &mut AetherMcpServer, name: &str, args: Value) -> Value {
        let resp = srv
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 9,
                "method": "tools/call",
                "params": { "name": name, "arguments": args }
            }))
            .unwrap();
        assert!(
            resp.get("error").is_none(),
            "{} returned a JSON-RPC error: {}",
            name,
            resp
        );
        resp["result"].clone()
    }

    fn apply_valve_source(srv: &mut AetherMcpServer) {
        let result = call_tool(srv, "aether_apply_code_patch", json!({ "source_code": VALVE_SOURCE }));
        assert!(flag(&result["supported"]), "apply failed: {}", result);
        assert_eq!(result["source"], "kernel");
        assert!(
            result["step_count"].as_u64().unwrap() >= 2,
            "expected a 2-step pipeline, got {}",
            result["step_count"]
        );
        assert!(result["health_issues"].is_array());
    }

    fn assert_unsupported(result: &Value, tool: &str) {
        assert_eq!(result["tool"], tool, "result must name its tool");
        assert!(!flag(&result["supported"]), "{} must be unsupported: {}", tool, result);
        assert_eq!(result["status"], "unsupported", "{} status", tool);
        assert!(
            result["reason"].as_str().map(|s| !s.is_empty()) == Some(true),
            "{} must explain why it is unsupported: {}",
            tool,
            result
        );
        assert!(
            result["hint"].as_str().map(|s| !s.is_empty()) == Some(true),
            "{} must carry an actionable hint: {}",
            tool,
            result
        );
        assert!(
            result.get("source").is_none(),
            "{} unsupported result must not claim a data source: {}",
            tool,
            result
        );
        assert_eq!(result["content"][0]["type"], "text");
    }

    #[test]
    fn test_mcp_tool_list_is_stable_and_structurally_valid() {
        let mut srv = AetherMcpServer::new();
        let tools = list_tools(&mut srv);
        assert_eq!(
            tools.len(),
            30,
            "must expose exactly 30 MCP tools (29 before WP-W10 added aether_check_interference)"
        );
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().expect("tool name")).collect();
        let unique: std::collections::HashSet<&str> = names.iter().copied().collect();
        assert_eq!(unique.len(), 30, "tool names must be unique");
        for tool in &tools {
            assert!(
                tool["description"].as_str().map(|d| !d.is_empty()) == Some(true),
                "tool {} has no description",
                tool["name"]
            );
            assert_eq!(tool["inputSchema"]["type"], "object");
            assert!(tool["inputSchema"]["properties"].is_object());
        }
        // Names are part of the public MCP contract and must not drift.
        let expected = [
            "aether_apply_code_patch",
            "aether_inspect_ast_and_params",
            "aether_rollback_to_feature",
            "aether_query_topology_selector",
            "aether_measure_spatial_distance",
            "aether_mass_properties",
            "aether_parameter_sweep",
            "aether_get_spatial_anchors",
            "aether_render_multiview_vlm_sheet",
            "aether_render_section_cut",
            "aether_audit_geometry_health",
            "aether_evaluate_surface_continuity",
            "aether_render_zebra_and_curvature",
            "aether_fit_nurbs_from_point_cloud",
            "aether_check_dfm_manufacturability",
            "aether_run_fast_fea_static",
            "aether_optimize_topology_sdf",
            "aether_assemble_kinematic_joint",
            "aether_simulate_mechanism_motion",
            "aether_search_standard_parts",
            "aether_decompile_step_to_dsl",
            "aether_export_manufacturing_bundle",
            "aether_play_constructive_animation",
            "aether_git_commit_3d_snapshot",
            "aether_git_visual_diff_branches",
            "aether_trigger_self_healing_loop",
            "aether_import_step",
            "aether_import_dxf",
            "aether_import_iges",
            "aether_check_interference",
        ];
        let expected_set: std::collections::HashSet<&str> = expected.iter().copied().collect();
        assert_eq!(unique, expected_set, "30 tool names must stay stable");
    }

    #[test]
    // WP-K5 (register M17): the analytic section/continuity/curvature channels are reachable in
    // the OCCT-mode build through the contract-v3 D10 read-only accessor for analytic-owned
    // handles, so this test now runs in **both** builds. The fixture (`VALVE_SOURCE`) is a box
    // with a drilled hole, which stays analytic-owned (contract D16 #1/#5).
    fn test_dispatch_17_real_tools_structure() {
        let mut srv = AetherMcpServer::new();
        apply_valve_source(&mut srv);

        // (tool, meaningful payload) for the 17 tools that carry a real implementation.
        let real_calls: Vec<(&str, Value)> = vec![
            ("aether_apply_code_patch", json!({ "source_code": VALVE_SOURCE })),
            ("aether_inspect_ast_and_params", json!({})),
            ("aether_rollback_to_feature", json!({ "step_index": 1 })),
            ("aether_query_topology_selector", json!({ "feature_name": "valve" })),
            (
                "aether_measure_spatial_distance",
                json!({ "point_a": [0.0, 0.0, 0.0], "point_b": [0.0, 5.0, 0.0] }),
            ),
            (
                "aether_render_multiview_vlm_sheet",
                json!({ "width": 256, "height": 256 }),
            ),
            ("aether_audit_geometry_health", json!({})),
            ("aether_render_zebra_and_curvature", json!({})),
            ("aether_optimize_topology_sdf", json!({ "cell_size_mm": 12.0 })),
            (
                "aether_assemble_kinematic_joint",
                json!({ "joint_kind": "Revolute", "body_name": "Link" }),
            ),
            (
                "aether_simulate_mechanism_motion",
                json!({ "steps": 12, "crank_len_mm": 40.0, "rod_len_mm": 120.0 }),
            ),
            ("aether_decompile_step_to_dsl", json!({ "part_name": "Valve" })),
            ("aether_export_manufacturing_bundle", json!({ "part_name": "Valve" })),
            (
                "aether_play_constructive_animation",
                json!({ "is_playing": false, "speed": 2.0 }),
            ),
            ("aether_git_commit_3d_snapshot", json!({ "branch": "main" })),
            ("aether_git_commit_3d_snapshot", json!({ "branch": "feature" })),
            (
                "aether_git_visual_diff_branches",
                json!({ "base_branch": "main", "head_branch": "feature" }),
            ),
            ("aether_trigger_self_healing_loop", json!({})),
        ];

        for (tool, args) in real_calls {
            let result = call_tool(&mut srv, tool, args);
            assert_eq!(result["tool"], tool);
            assert!(flag(&result["supported"]), "{} must be supported: {}", tool, result);
            assert_eq!(result["status"], "ok", "{} status", tool);
            assert!(
                result["source"].as_str().map(|s| !s.is_empty()) == Some(true),
                "{} must name its data source",
                tool
            );
            assert!(
                matches!(result["content"][0]["type"].as_str(), Some("text") | Some("image")),
                "{} returned malformed MCP content: {}",
                tool,
                result
            );

            match tool {
                "aether_apply_code_patch" => {
                    assert!(result["step_count"].as_u64().unwrap() >= 2);
                    assert!(result["kernel_calls"].as_u64().is_some());
                    assert!(result["health_issues"].is_array());
                }
                "aether_inspect_ast_and_params" => {
                    let params = result["params"].as_array().expect("params array");
                    assert!(!params.is_empty(), "the source declares a @param");
                    assert!(params[0]["name"].is_string());
                    assert!(result["feature_count"].as_u64().unwrap() >= 1);
                }
                "aether_rollback_to_feature" => {
                    // S07: an in-range step index rolls back exactly and is not reported as
                    // clamped; the out-of-range case is the explicit error covered by
                    // `rollback_out_of_range_is_error` below.
                    assert_eq!(result["requested_step_index"], 1);
                    assert_eq!(result["active_step_index"], 1);
                    assert_eq!(result["step_count"].as_u64().unwrap(), 2);
                    assert!(result["clamped"].as_bool() == Some(false));
                }
                "aether_query_topology_selector" => {
                    let ids = result["matched_ids"].as_array().expect("ids array");
                    assert_eq!(ids.len() as u64, result["matched_count"].as_u64().unwrap());
                }
                "aether_measure_spatial_distance" => {
                    let distance = result["distance_mm"].as_f64().unwrap();
                    assert!(
                        (distance - 5.0).abs() < 1e-12,
                        "axis-aligned 5 mm segment, got {}",
                        distance
                    );
                    assert!(flag(&result["axis_aligned"]));
                    assert_eq!(result["dominant_axis"], "y");
                }
                "aether_render_multiview_vlm_sheet" => {
                    assert_eq!(result["content"][0]["type"], "image");
                    assert_eq!(result["content"][0]["mimeType"], "image/png");
                    assert!(result["png_bytes"].as_u64().unwrap() > 500);
                }
                "aether_audit_geometry_health" => {
                    assert!(result["issues"].is_array());
                    assert!(result["snapshots_audited"].as_u64().unwrap() >= 1);
                }
                "aether_render_zebra_and_curvature" => {
                    assert!(result["nurbs_patches"].is_array());
                    assert!(!result["analytic_faces"].as_array().unwrap().is_empty());
                    assert!(!flag(&result["zebra"]["rasterized"]));
                    assert!(result["zebra"]["reason"].is_string());
                }
                "aether_optimize_topology_sdf" => {
                    assert_eq!(result["lattice_kind"], "Gyroid");
                    assert!(result["triangle_count"].as_u64().unwrap() > 0);
                    assert_eq!(result["cell_size_mm"].as_f64().unwrap(), 12.0);
                }
                "aether_assemble_kinematic_joint" => {
                    assert!(result["body_id"].as_u64().is_some());
                    assert_eq!(result["joint_kind"], "Revolute");
                    assert!(result["dof_spatial"].as_i64().is_some());
                    assert!(result["joint_count"].as_u64().unwrap() >= 1);
                }
                "aether_simulate_mechanism_motion" => {
                    let sim = &result["simulation"];
                    assert!(sim.is_object());
                    assert!(sim["slider_stroke_mm"].as_f64().is_some());
                    assert!(sim["clashes"].is_array());
                    assert_eq!(result["crank_len_mm"], 40.0);
                }
                "aether_decompile_step_to_dsl" => {
                    let dsl = result["dsl"].as_str().expect("dsl string");
                    assert!(dsl.contains("let "), "DSL should declare a feature: {}", dsl);
                    assert!(result["recognized_feature_count"].as_u64().is_some());
                }
                "aether_export_manufacturing_bundle" => {
                    let bundle = &result["bundle"];
                    let stp = bundle["stp"].as_str().expect("STEP string");
                    assert!(stp.contains("ISO-10303-21"), "STEP header missing");
                    assert!(bundle["hlr_svg"].as_str().unwrap().contains("<svg"));
                    assert!(bundle["top_view_dxf"].as_str().unwrap().contains("LINE"));
                    assert!(bundle["stl"].as_str().unwrap().starts_with("solid "));
                    assert!(!bundle["three_mf_base64"].as_str().unwrap().is_empty());
                    assert!(bundle["sheetmetal_dxf"].is_null());
                    assert!(result["unavailable"]["sheetmetal_dxf"].is_string());
                    // M26/WP-S12: this part is plane + cylinder only, so the analytic IGES writer now
                    // produces exact Type 190/192 entity records. The pre-WP-S12 behaviour (null
                    // payload + "no NURBS faces") was the register-M26 capability gap, so asserting
                    // emptiness here would pin a defect.
                    let igs = bundle["igs"].as_str().expect("IGES string");
                    assert!(!igs.is_empty(), "M26: a plane/cylinder part must produce IGES bytes");
                    assert!(
                        result["bundle_info"]["igs_entity_count"].as_u64().unwrap_or(0) > 0,
                        "M26: the bundle must report the IGES entity count it wrote: {}",
                        result["bundle_info"]
                    );
                    assert!(
                        result["unavailable"].get("igs").is_none(),
                        "M26: IGES must not be reported unavailable for a plane/cylinder part: {}",
                        result["unavailable"]
                    );
                }
                "aether_play_constructive_animation" => {
                    assert!(!flag(&result["is_playing"]));
                    assert_eq!(result["playback_speed"].as_f64().unwrap(), 2.0);
                }
                "aether_git_commit_3d_snapshot" => {
                    assert!(result["branch_count"].as_u64().unwrap() >= 1);
                    assert!(result["volume_after_mm3"].as_f64().unwrap() > 0.0);
                }
                "aether_git_visual_diff_branches" => {
                    assert!(result["diff"].is_object());
                    assert_eq!(result["base_branch"], "main");
                    assert_eq!(result["head_branch"], "feature");
                }
                "aether_trigger_self_healing_loop" => {
                    assert_eq!(result["patches_applied"], 0, "clean source needs no patch");
                    assert!(result["patched_source"].as_str().unwrap().contains("box("));
                }
                other => panic!("unasserted real tool {}", other),
            }
        }
    }

    #[test]
    fn test_former_stub_tools_are_unsupported_on_empty_workspace() {
        let mut srv = AetherMcpServer::new();
        let all_tools = list_tools(&mut srv);
        let all_names: std::collections::HashSet<String> = all_tools
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();

        // Every tool must answer on an empty workspace without a JSON-RPC error.
        let mut answered = std::collections::HashSet::new();
        for tool in &all_tools {
            let name = tool["name"].as_str().unwrap();
            let result = call_tool(&mut srv, name, json!({}));
            assert_eq!(result["tool"], name);
            assert!(result["supported"].is_boolean());
            assert!(result["content"][0]["text"].is_string());
            answered.insert(name.to_string());
        }
        assert_eq!(answered, all_names, "every advertised tool must dispatch");

        // The seven audited stubs must be explicitly unsupported, with no invented geometry.
        for tool in FORMER_STUB_TOOLS {
            let result = call_tool(&mut srv, tool, json!({}));
            assert_unsupported(&result, tool);
            for fabricated in [
                "area_mm2",
                "perimeter_mm",
                "control_points_mm",
                "max_residual_mm",
                "max_g1_deg",
                "max_von_mises_mpa",
                "min_safety_factor",
                "parts",
                "violations",
            ] {
                assert!(
                    result.get(fabricated).is_none(),
                    "{} fabricated '{}' on an empty workspace: {}",
                    tool,
                    fabricated,
                    result
                );
            }
        }

        // Spatial anchors are no longer an unsupported stub: the workbench viewport registers
        // anchors through `POST /api/anchors` into this server's state. With nothing registered
        // the honest answer is an empty, *supported* list — the negative control is that it
        // reports zero anchors and invents none.
        let anchors = call_tool(&mut srv, "aether_get_spatial_anchors", json!({}));
        assert!(
            flag(&anchors["supported"]),
            "anchors must answer honestly instead of being unsupported: {}",
            anchors
        );
        assert_eq!(anchors["status"], "ok");
        assert_eq!(anchors["source"], "workspace");
        assert_eq!(anchors["anchor_count"], 0);
        assert_eq!(anchors["anchors"].as_array().map(Vec::len), Some(0));

        // Former deterministic-mock fallback call sites must not silently succeed.
        for tool in [
            "aether_render_multiview_vlm_sheet",
            "aether_check_dfm_manufacturability",
            "aether_decompile_step_to_dsl",
            "aether_export_manufacturing_bundle",
            "aether_git_commit_3d_snapshot",
            "aether_git_visual_diff_branches",
        ] {
            let result = call_tool(&mut srv, tool, json!({}));
            assert_unsupported(&result, tool);
            assert!(
                result.get("bundle").is_none() && result.get("diff").is_none(),
                "{} returned mock-derived output: {}",
                tool,
                result
            );
        }
    }

    #[test]
    // WP-K5 (register M17): section / continuity / curvature are served from the analytic B-Rep
    // in the OCCT-mode build too (contract v3 D10 accessor), so this test runs in both builds.
    // WP-K4/D-027 note: the *fillet self-healing* part of the older scenario is no longer
    // reachable in the OCCT-mode product path (the per-edge precheck refuses before OCCT runs);
    // that path is covered by the kernel-level tests and by
    // `wp_k5_degradation_wiring::partial_fillet_*`, and the remaining assertions here do not
    // depend on it.
    fn test_former_stub_tools_compute_real_geometry_when_inputs_exist() {
        let mut srv = AetherMcpServer::new();
        apply_valve_source(&mut srv);

        // --- Section cut: box 100x80x50 with a 24 mm bore -> area = 8000 - pi*12^2.
        let cut = call_tool(&mut srv, "aether_render_section_cut", json!({ "section_z_mm": 25.0 }));
        assert!(flag(&cut["supported"]), "{}", cut);
        assert_eq!(cut["source"], "kernel");
        let area = cut["area_mm2"].as_f64().unwrap();
        let expected = 8000.0 - std::f64::consts::PI * 144.0;
        assert!(
            (area - expected).abs() / expected < 0.03,
            "section area {} is not the real box-minus-bore area {}",
            area,
            expected
        );
        assert_eq!(cut["contour_count"], 2);
        assert_eq!(cut["section_z_source"], "argument");
        assert!(cut["svg"].as_str().unwrap().contains("<path"));
        assert!(cut["perimeter_mm"].as_f64().unwrap() > 0.0);

        // A plane outside the solid must be refused, not answered with a placeholder.
        let miss = call_tool(&mut srv, "aether_render_section_cut", json!({ "section_z_mm": 500.0 }));
        assert_unsupported(&miss, "aether_render_section_cut");
        assert!(miss.get("area_mm2").is_none());

        // --- Surface continuity: real adjacent-face seams of the evaluated solid.
        let continuity = call_tool(&mut srv, "aether_evaluate_surface_continuity", json!({}));
        assert!(flag(&continuity["supported"]), "{}", continuity);
        let g1 = continuity["max_g1_deg"].as_f64().unwrap();
        assert!(
            (g1 - 90.0).abs() < 5.0,
            "flange-to-bore seam must be a real 90 degree crease, got {}",
            g1
        );
        assert!(continuity["max_g0_mm"].as_f64().unwrap() < 1e-6);
        assert!(!flag(&continuity["g1_continuous"]));
        assert!(!flag(&continuity["g3"]["evaluated"]));
        assert!(continuity["analytic"]["pairs_evaluated"].as_u64().unwrap() > 0);

        // --- Least-squares B-spline fit of a sampled helix.
        let points: Vec<Value> = (0..48)
            .map(|i| {
                let t = std::f64::consts::TAU * (i as f64) / 47.0;
                json!([50.0 * t.cos(), 50.0 * t.sin(), 5.0 * (2.0 * t).sin()])
            })
            .collect();
        let fit = call_tool(
            &mut srv,
            "aether_fit_nurbs_from_point_cloud",
            json!({ "points": points, "control_points": 12 }),
        );
        assert!(flag(&fit["supported"]), "{}", fit);
        assert_eq!(fit["fit_kind"], "least_squares");
        assert_eq!(fit["n_ctrl"], 12);
        assert_eq!(fit["control_points_mm"].as_array().unwrap().len(), 12);
        let residual = fit["max_residual_mm"].as_f64().unwrap();
        assert!(
            residual < 1.0,
            "fit residual {} is too large to be a real fit",
            residual
        );
        // degree 3 + 12 control points => at least 16 knots in a clamped vector.
        assert!(fit["knots"].as_array().unwrap().len() > 15);

        // Invalid point clouds must be refused.
        let bad_fit = call_tool(
            &mut srv,
            "aether_fit_nurbs_from_point_cloud",
            json!({ "points": [[0.0, 0.0, 0.0]] }),
        );
        assert_unsupported(&bad_fit, "aether_fit_nurbs_from_point_cloud");

        // --- FEA: real solve on the part envelope with caller-supplied material data.
        let fea = call_tool(
            &mut srv,
            "aether_run_fast_fea_static",
            json!({ "force_n": -1000.0, "youngs_modulus_mpa": 71700.0, "yield_strength_mpa": 503.0 }),
        );
        assert!(flag(&fea["supported"]), "{}", fea);
        assert!(fea.get("idealization").is_some());
        let grid = fea["voxel_grid"].as_array().unwrap();
        assert_eq!(grid.len(), 3);
        assert!(grid.iter().all(|v| v.as_u64().unwrap() >= 2));
        let vm = fea["max_von_mises_mpa"].as_f64().unwrap();
        let sf = fea["min_safety_factor"].as_f64().unwrap();
        assert!(vm > 0.0 && vm.is_finite());
        assert!(
            (sf - 503.0 / vm).abs() < 1e-6,
            "safety factor must be yield/stress, got {} vs {}",
            sf,
            503.0 / vm
        );
        assert_eq!(fea["inputs"]["force_n"], -1000.0);
        let missing = call_tool(&mut srv, "aether_run_fast_fea_static", json!({ "force_n": -10.0 }));
        assert_unsupported(&missing, "aether_run_fast_fea_static");

        // --- Standard parts: real catalogue rows with provenance and usable snippets.
        let parts = call_tool(&mut srv, "aether_search_standard_parts", json!({ "query": "M6" }));
        assert!(flag(&parts["supported"]), "{}", parts);
        assert_eq!(parts["source"], "catalog");
        let rows = parts["parts"].as_array().unwrap();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r["provenance"].as_str().is_some()));
        assert!(rows.iter().all(|r| r["dimensions_mm"].is_object()));
        assert!(rows.iter().all(|r| r["aether_code"].as_str().is_some()));
        assert!(
            rows.iter().any(|r| r["designation"].as_str().unwrap().contains("4762")),
            "M6 must match the ISO 4762 screw row"
        );
        let unknown = call_tool(
            &mut srv,
            "aether_search_standard_parts",
            json!({ "query": "zzz-not-a-part" }),
        );
        assert_unsupported(&unknown, "aether_search_standard_parts");

        // --- DFM: real audit of the evaluated snapshot.
        let dfm = call_tool(
            &mut srv,
            "aether_check_dfm_manufacturability",
            json!({ "process": "Cnc3Axis" }),
        );
        assert!(flag(&dfm["supported"]), "{}", dfm);
        assert_eq!(dfm["process"], "Cnc3Axis");
        assert!(dfm["violations"].is_array());
        let bad_process = call_tool(
            &mut srv,
            "aether_check_dfm_manufacturability",
            json!({ "process": "Teleportation" }),
        );
        assert_unsupported(&bad_process, "aether_check_dfm_manufacturability");

        // --- Spatial anchors: geometry alone must not fabricate anchors. The honest empty list
        // is supported because the producer channel exists (HTTP POST /api/anchors), and a
        // registered anchor must surface verbatim — this fails if the tool fakes support.
        let empty_anchors = call_tool(&mut srv, "aether_get_spatial_anchors", json!({}));
        assert!(flag(&empty_anchors["supported"]), "{}", empty_anchors);
        assert_eq!(empty_anchors["source"], "workspace");
        assert_eq!(empty_anchors["anchor_count"], 0);
        assert_eq!(empty_anchors["anchors"].as_array().map(Vec::len), Some(0));
        assert!(
            empty_anchors["content"][0]["text"]
                .as_str()
                .map(|text| text.contains("No spatial anchors"))
                == Some(true),
            "the empty state must say it is empty: {}",
            empty_anchors
        );

        srv.state.spatial_anchors.push(SpatialAnchorContract {
            anchor_id: "@SpatialAnchor_01".into(),
            target_feature_name: "main_servo_bore".into(),
            picked_face_ids: vec![7],
            picked_edge_ids: vec![],
            brush_stroke_world_pts: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
            local_normal: [0.0, 0.0, 1.0],
            inferred_semantic_selector: "faces(normal ~ +Z && from_feature(\"main_servo_bore\"))".into(),
            user_prompt_note: "3D Laser Brush Selection".into(),
        });
        let anchors = call_tool(&mut srv, "aether_get_spatial_anchors", json!({}));
        assert!(flag(&anchors["supported"]), "{}", anchors);
        assert_eq!(anchors["source"], "workspace");
        assert_eq!(anchors["anchor_count"], 1);
        assert_eq!(anchors["anchors"][0]["anchor_id"], "@SpatialAnchor_01");
        assert_eq!(anchors["anchors"][0]["picked_face_ids"], json!([7]));
        assert_eq!(
            anchors["anchors"][0]["inferred_semantic_selector"],
            "faces(normal ~ +Z && from_feature(\"main_servo_bore\"))"
        );
    }

    #[test]
    fn test_mock_derived_results_are_always_marked() {
        let mut srv = AetherMcpServer::new();

        // Silent fallback must be gone: no snapshot => explicit unsupported.
        let silent = call_tool(&mut srv, "aether_render_multiview_vlm_sheet", json!({}));
        assert_unsupported(&silent, "aether_render_multiview_vlm_sheet");

        // Explicit opt-in placeholder render is allowed, but must be marked.
        let mock = call_tool(
            &mut srv,
            "aether_render_multiview_vlm_sheet",
            json!({ "allow_mock": true, "width": 128, "height": 128 }),
        );
        assert!(flag(&mock["supported"]));
        assert_eq!(mock["source"], "mock");
        assert!(flag(&mock["degraded"]));
        assert_eq!(mock["status"], "degraded");
        assert!(
            mock["reason"].as_str().map(|s| !s.is_empty()) == Some(true),
            "mock result must explain itself: {}",
            mock
        );
        assert_eq!(mock["content"][0]["type"], "image");
        assert_eq!(mock["mock_kernel"], "DeterministicMockKernel");

        // Sweep every tool on an empty workspace: mock provenance is never silent, and no result
        // mixes `source: "mock"` with a clean `status: "ok"`.
        let tools = list_tools(&mut srv);
        for tool in &tools {
            let name = tool["name"].as_str().unwrap();
            let result = call_tool(&mut srv, name, json!({}));
            if result["source"].as_str() == Some("mock") {
                assert!(flag(&result["degraded"]), "{} leaked an unmarked mock", name);
                assert_eq!(result["status"], "degraded", "{}", name);
                assert!(result["reason"].as_str().is_some(), "{}", name);
            }
            assert!(
                !(flag(&result["supported"]) && result["source"] == "mock" && !flag(&result["degraded"])),
                "{} reported an unmarked mock success: {}",
                name,
                result
            );
        }
    }

    #[test]
    fn test_ai_mistake_noop_boolean_and_auto_heal() {
        let mut srv = AetherMcpServer::new();
        // 1. Simulate base Z=[0, 50] and misplaced drill at Z=120 (cuts air -> delta V == 0)
        srv.state.snapshots = vec![ConstructiveStepSnapshot {
            step_index: 1,
            feature_name: "bad_bore".into(),
            op_kind: ConstructiveOpKind::BooleanSubtract,
            source_span: SourceSpanContract::default(),
            volume_before_mm3: 400_000.0,
            volume_after_mm3: 400_000.0,
            volume_delta_mm3: 0.0,
            surface_area_mm2: 34_000.0,
            center_of_mass_mm: [50.0, 40.0, 25.0],
            bbox_min_mm: [0.0, 0.0, 0.0],
            bbox_max_mm: [100.0, 80.0, 50.0],
            is_watertight: true,
            execution_time_ms: 1.0,
            main_solid_mesh: TessellatedSolidContract::default(),
            ghost_tool_mesh: None,
            faces: vec![],
            edges: vec![],
            healing_warning: None,
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: None,
            density_source: None,
            representation_honesty: None,
            tolerances: None,
        }];
        let audit = call_tool(&mut srv, "aether_audit_geometry_health", json!({}));
        let issues = audit["issues"].as_array().unwrap();
        assert!(issues.iter().any(|i| i["code"] == "ERR_NO_OP_BOOLEAN"));
        assert!(issues[0]["suggested_fix"].as_str().unwrap().contains("25.0 mm"));

        // 2. WP-S4: an infeasible fillet radius is now refused by the evaluator-level geometric
        // invariant instead of being silently self-healed to a different radius and reported as a
        // success. The JSON-RPC answer must be an explicit error, not a degraded snapshot.
        let src = "let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 6.0mm)\n    |> fillet(target = edges(convex), radius = 12.0mm);";
        let refused = srv
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": { "name": "aether_apply_code_patch", "arguments": { "source_code": src } }
            }))
            .expect("a JSON-RPC answer");
        assert!(
            refused.get("result").is_none(),
            "an impossible fillet radius must not be reported as a successful patch: {refused}"
        );
        let message = refused["error"]["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("fillet")
                && (message.contains("cannot be built")
                    || message.contains("newly produced blend radius")
                    || message.contains("measured material removal")),
            "the refusal must name the feature and the measured/fit mismatch, got: {message}"
        );

        // 3. The self-healing loop itself stays covered with a *synthetic* healing warning whose
        // fallback radius is feasible (2 mm on this 6 mm plate): it must patch the source,
        // re-evaluate it successfully and clear the warning. (A real analytic self-heal target,
        // 0.98 * face span, is still above the geometric bound; that estimate belongs to WP-K4, so
        // the product loop cannot be driven by a real fillet warning until that is fixed.)
        srv.state.source_code = src.to_string();
        srv.state.snapshots = vec![ConstructiveStepSnapshot {
            step_index: 1,
            feature_name: "fillet".into(),
            op_kind: ConstructiveOpKind::Fillet,
            source_span: SourceSpanContract::default(),
            volume_before_mm3: 48_000.0,
            volume_after_mm3: 47_159.479718,
            volume_delta_mm3: -840.520282,
            surface_area_mm2: 30_400.0,
            center_of_mass_mm: [50.0, 40.0, 3.0],
            bbox_min_mm: [0.0, 0.0, 0.0],
            bbox_max_mm: [100.0, 80.0, 6.0],
            is_watertight: true,
            execution_time_ms: 1.0,
            main_solid_mesh: TessellatedSolidContract::default(),
            ghost_tool_mesh: None,
            faces: vec![],
            edges: vec![],
            healing_warning: Some(SelfHealingWarningContract {
                feature_name: "fillet".into(),
                requested_value_mm: 12.0,
                fallback_value_mm: 2.0,
                reason: "synthetic feasible fallback for the self-healing loop test".into(),
                offending_edge_ids: vec![],
                suggested_code_patch: "fillet(radius = 2.00mm)".into(),
            }),
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: None,
            density_source: None,
            representation_honesty: None,
            tolerances: None,
        }];
        let heal = call_tool(&mut srv, "aether_trigger_self_healing_loop", json!({}));
        assert_eq!(
            heal["patches_applied"].as_u64().unwrap(),
            1,
            "the loop must patch the one healing warning: {heal}"
        );
        // The patch must actually rewrite the *radius* argument to the warning's fallback value
        // (`rewrite_step_argument` formats it as `{:.3}{unit}`), and the re-evaluation must clear
        // the warning. This is the patched_source half the case_change_record claims.
        let patched = heal["patched_source"].as_str().expect("patched source text");
        assert!(
            patched.contains("radius = 2.000mm"),
            "the healing loop must rewrite the fillet radius to the warning's fallback 2 mm, got: {patched}"
        );
        assert!(
            !patched.contains("radius = 12.0mm"),
            "the infeasible 12 mm request must be gone after healing, got: {patched}"
        );
        assert!(
            srv.state.snapshots.iter().all(|snap| snap.healing_warning.is_none()),
            "after the loop re-evaluates the patched source no degraded snapshot may remain"
        );
    }

    #[test]
    // WP-K5 (register M17): the NURBS/analytic continuity and curvature channels are reachable in
    // the OCCT-mode build through the contract-v3 D10 read-only accessor; `loft_g3` is an
    // analytic-only operator (contract D16 #8), so its result is analytic-owned. Both builds run.
    fn test_loft_nurbs_continuity_and_curvature_are_real() {
        let mut srv = AetherMcpServer::new();
        let source = "let blended = loft_g3(width = 100.0mm, depth = 60.0mm, height = 40.0mm, taper = 0.65);";
        let applied = call_tool(&mut srv, "aether_apply_code_patch", json!({ "source_code": source }));
        assert!(flag(&applied["supported"]), "loft apply failed: {}", applied);
        assert!(applied["step_count"].as_u64().unwrap() >= 1);

        // A NURBS loft has only free-form faces, so analytic seam sampling reports nothing and the
        // geometric NURBS-patch seam path must carry the result instead.
        let continuity = call_tool(&mut srv, "aether_evaluate_surface_continuity", json!({}));
        assert!(flag(&continuity["supported"]), "{}", continuity);
        assert_eq!(continuity["analytic"]["pairs_evaluated"], 0);
        assert!(continuity["nurbs"]["patch_count"].as_u64().unwrap() >= 4);
        assert!(continuity["nurbs"]["seam_count"].as_u64().unwrap() >= 1);
        let seam = &continuity["nurbs"]["seams"][0];
        assert!(seam["g0_mm"].as_f64().unwrap() < 1e-6);
        assert!(seam["matched_samples"].as_u64().unwrap() >= 3);
        assert!(continuity["max_g1_deg"].as_f64().unwrap() > 1.0);

        // Curvature audit must sample the real NURBS patches, not report an empty list.
        let zebra = call_tool(&mut srv, "aether_render_zebra_and_curvature", json!({}));
        assert!(flag(&zebra["supported"]), "{}", zebra);
        assert!(zebra["nurbs_patch_count"].as_u64().unwrap() >= 4);
        let patch = &zebra["nurbs_patches"][0];
        assert!(patch["gaussian_curvature_min_per_mm2"].as_f64().is_some());
        assert!(
            patch["principal_curvature_max_per_mm"].as_f64().unwrap() > 0.0,
            "a curved patch must report a non-zero principal curvature"
        );
    }

    /// S07: `aether_rollback_to_feature` used to clamp an out-of-range `step_index` to the last
    /// step (`requested.min(last)`) and report success. It must be an explicit error that reports
    /// both the requested index and the supported range.
    #[test]
    fn rollback_out_of_range_is_error() {
        let mut srv = AetherMcpServer::new();
        apply_valve_source(&mut srv);
        let last = srv.state.snapshots.len() - 1;

        let result = call_tool(&mut srv, "aether_rollback_to_feature", json!({ "step_index": 9999 }));
        assert!(
            !flag(&result["supported"]),
            "an out-of-range rollback must be an explicit error, got: {}",
            result
        );
        assert_eq!(
            result["status"], "unsupported",
            "out-of-range rollback status: {}",
            result
        );
        let reason = result["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("9999"),
            "the error must report the requested step_index, got: {}",
            result
        );
        assert!(
            reason.contains(&format!("0..={last}")),
            "the error must report the supported range, got: {}",
            result
        );

        // An in-range request still rolls back exactly (no clamping).
        let ok = call_tool(&mut srv, "aether_rollback_to_feature", json!({ "step_index": 0 }));
        assert!(flag(&ok["supported"]), "an in-range rollback must still work: {}", ok);
        assert_eq!(ok["active_step_index"], 0);
    }
}
