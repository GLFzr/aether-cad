use serde_json::{json, Value};
use std::io::{BufRead, Write};

use crate::tools::{dispatch_mcp_tool, list_24_mcp_tools, McpWorkspaceState};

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
                let tools: Vec<Value> = list_24_mcp_tools()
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

#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::{ConstructiveOpKind, ConstructiveStepSnapshot, SourceSpanContract, TessellatedSolidContract};

    #[test]
    fn test_mcp_24_tools_schema_and_dispatch() {
        let mut srv = AetherMcpServer::new();
        let list_resp = srv
            .handle_jsonrpc_request(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .unwrap();
        let tools = list_resp["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 24, "Must expose exactly 24 MCP tools");

        // Apply a valid script first
        let apply = srv
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "aether_apply_code_patch",
                    "arguments": {
                        "source_code": "@param(group=\"B\", min=10mm, max=200mm)\nparam w = 100.0mm;\nlet p = box(dx = w, dy = 80.0mm, dz = 50.0mm);"
                    }
                }
            }))
            .unwrap();
        assert!(apply.get("result").is_some());

        for (idx, t) in tools.iter().enumerate() {
            let tname = t["name"].as_str().unwrap();
            assert!(t["inputSchema"]["type"] == "object");
            let call = srv
                .handle_jsonrpc_request(&json!({
                    "jsonrpc": "2.0",
                    "id": 100 + idx,
                    "method": "tools/call",
                    "params": { "name": tname, "arguments": {} }
                }))
                .unwrap();
            assert!(
                call.get("result").is_some(),
                "Tool {} failed: {:?}",
                tname,
                call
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
        }];
        let audit = srv
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": "aether_audit_geometry_health", "arguments": {} }
            }))
            .unwrap();
        let issues = audit["result"]["issues"].as_array().unwrap();
        assert!(issues.iter().any(|i| i["code"] == "ERR_NO_OP_BOOLEAN"));
        assert!(issues[0]["suggested_fix"].as_str().unwrap().contains("25.0 mm"));

        // 2. Test fillet degradation + self-healing loop
        let src = "let plate = box(dx = 100.0mm, dy = 80.0mm, dz = 6.0mm)\n    |> fillet(target = edges(convex), radius = 12.0mm);";
        let _ = srv.handle_jsonrpc_request(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "aether_apply_code_patch", "arguments": { "source_code": src } }
        }));
        assert!(srv.state.snapshots[1].healing_warning.is_some());

        let heal = srv
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "aether_trigger_self_healing_loop", "arguments": {} }
            }))
            .unwrap();
        assert_eq!(heal["result"]["patches_applied"].as_u64().unwrap(), 1);
        assert!(srv.state.snapshots[1].healing_warning.is_none());
    }
}
