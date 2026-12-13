use aether_contracts::{GeometryKernelTrait, SpatialAnchorContract};
use aether_kernel::hlr_drafting::{AnalyticalHlrEngine, DimensionSeed, DrawingSpec};
use aether_mcp::server::AetherMcpServer;
use aether_mcp::tools::{dispatch_mcp_tool, McpWorkspaceState};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::commands::{pack_snapshot_to_binary_buffer, strip_snapshot_mesh_arrays};
use crate::jobs::JobManager;
use crate::session_hub::SessionHub;

/// The live HTTP server.
///
/// WP-19.1 split the one coarse state this type used to hold into three cooperating pieces:
///
/// * `mcp` — the kernel workspace. Still behind one mutex, because the kernel itself is
///   single-threaded, but no longer the *only* lock: `/api/health` and the whole session/UI control
///   surface answer **without** it (see [`Self::dispatch_http_with_headers`]).
/// * `hub` — the session ([`SessionHub`]): open documents, the unified Undo/Redo stack, the GUI's
///   mirror, the SSE subscribers and the pending UI commands. Shared behind an `Arc` because the
///   stream writer, the job threads and an undo issued from a different request all address the same
///   session.
/// * `jobs` — the asynchronous queue ([`JobManager`]), so a long evaluation never blocks a handler.
pub struct LiveAppBackend {
    pub mcp: Arc<Mutex<AetherMcpServer>>,
    pub hub: Arc<SessionHub>,
    pub jobs: JobManager,
}

impl Default for LiveAppBackend {
    fn default() -> Self {
        let hub = Arc::new(SessionHub::new());
        Self {
            mcp: Arc::new(Mutex::new(AetherMcpServer::new())),
            jobs: JobManager::new(Arc::clone(&hub)),
            hub,
        }
    }
}

impl LiveAppBackend {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handle an HTTP request in-memory (testable without opening a socket) and return `(status, content_type, body)`.
    pub fn dispatch_http(&self, method: &str, path: &str, body: &[u8]) -> (u16, &'static str, Vec<u8>) {
        self.dispatch_http_with_headers(method, path, &[], body)
    }

    /// [`Self::dispatch_http`] with the request's headers.
    ///
    /// The headers matter for exactly one reason (WP-19.1): the live control surface is guarded by
    /// the per-session `X-Aether-Token`, so a route that cannot see the header cannot authorise the
    /// caller. Every pre-existing route ignores them and answers exactly as before, which is what
    /// keeps C1's in-process path byte-identical to its over-HTTP path.
    pub fn dispatch_http_with_headers(
        &self,
        method: &str,
        path: &str,
        headers: &[(String, String)],
        body: &[u8],
    ) -> (u16, &'static str, Vec<u8>) {
        if method == "OPTIONS" {
            return (204, "text/plain", Vec::new());
        }

        // WP-I5: the Workbench UI is compiled into this binary (`build.rs` embeds
        // `apps/workbench-ui/dist`), so `aether-app --serve` hosts the whole workbench at `/`
        // offline — no Node, no Vite, no npm, no CDN. `/api/...` targets never match here.
        if let Some(response) = crate::ui::serve(method, path) {
            return response;
        }

        // ------------------------------------------------------------------
        // WP-19.1: everything below this line is answered WITHOUT the kernel lock.
        //
        // Two reasons, both measured:
        // 1. `jobs.rs` exists so a long evaluation does not block the GUI, and the plan's bound is
        //    `/api/health` < 5 ms *while a job runs*. Taking `self.mcp` first would make the health
        //    check wait for that job — the exact defect this WP removes.
        // 2. The session/UI surface never touches geometry: it reads and writes the hub.
        // ------------------------------------------------------------------
        let (route, query) = crate::routes::split_path(path);
        if let Some(response) = crate::routes::dispatch(
            self,
            &crate::routes::Request {
                method,
                route,
                query,
                headers,
                body,
            },
        ) {
            return response;
        }

        if method == "GET" && route == "/api/health" {
            let payload = json!({
                "status": "ok",
                "kernel": "AETHER-KERNEL-L6",
                // WP-19.1: the health answer now also says how much async work this session holds,
                // read from the job table (one short mutex, no kernel).
                "jobs_running": self.jobs.running(),
                "session_pid": self.hub.pid(),
            });
            return (200, "application/json", serde_json::to_vec(&payload).unwrap());
        }

        let mut srv = self.mcp.lock().unwrap();
        match (method, path) {
            ("POST", "/api/evaluate") => {
                let req_json: Value = match serde_json::from_slice(body) {
                    Ok(v) => v,
                    Err(e) => {
                        let msg = json!({ "error": format!("Invalid JSON body: {}", e) });
                        return (400, "application/json", serde_json::to_vec(&msg).unwrap());
                    }
                };
                let Some(source) = req_json.get("source_code").and_then(|v| v.as_str()) else {
                    return (
                        400,
                        "application/json",
                        b"{\"error\":\"Missing string field 'source_code'\"}".to_vec(),
                    );
                };
                let requested_include_mesh = req_json.get("include_mesh").and_then(Value::as_bool);
                // WP-18.4 (registers R02 / R03): the request-level wall-clock budget.
                //
                // `budget_ms` used to be accepted by nothing: the caller had no way to bound an
                // evaluation, and a heavy program always ran to completion. Two things happen now:
                //
                // 1. a scoped `RequestDeadlineGuard` is entered for the whole evaluation, and the
                //    kernel consults it at its feature boundaries (`boolean_brep_fast`,
                //    `apply_shell_with_self_healing`, every `AutoKernel` feature and the OCCT batch
                //    cut). An over-budget request therefore dies at the next feature boundary with a
                //    "request budget exceeded" error instead of finishing;
                // 2. the wall clock is **measured** either way, so a program that completed but
                //    overran is answered honestly (504 + the partial result + the measured numbers)
                //    rather than as a clean success.
                let requested_budget_ms = match req_json.get("budget_ms") {
                    None | Some(Value::Null) => None,
                    Some(value) => match value.as_f64() {
                        Some(ms) if ms.is_finite() && ms > 0.0 => Some(ms),
                        _ => {
                            let msg = json!({
                                "error": "Field 'budget_ms' must be a finite, positive number of                                           milliseconds",
                            });
                            return (400, "application/json", json_bytes(&msg));
                        }
                    },
                };
                let budget_guard = requested_budget_ms
                    .map(|ms| aether_kernel::brep::RequestDeadlineGuard::start(Duration::from_secs_f64(ms / 1000.0)));
                let resp = srv.handle_jsonrpc_request(&json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "tools/call",
                    "params": {
                        "name": "aether_apply_code_patch",
                        "arguments": { "source_code": source }
                    }
                }));
                // Measured outcome of the budget, taken before the guard is released below.
                let budget_used_ms = budget_guard.as_ref().map(|guard| guard.elapsed_ms());
                let budget_expired = budget_guard.as_ref().is_some_and(|guard| guard.is_expired());
                drop(budget_guard);
                // A JSON-RPC error (syntax / semantic / kernel failure) or an explicit refusal means
                // this workspace does NOT hold the program the caller just sent. Answering 200 would
                // claim a success that never happened, and leaving the previous snapshots in place
                // would then let the caller export or stream the *old* solid as if it were the
                // current program. Both are lies about state, so: refuse the request and drop the
                // now-stale workspace state (snapshots, final handle, loaded source).
                if let Some(reason) = evaluation_failure_reason(resp.as_ref()) {
                    srv.state.snapshots.clear();
                    srv.state.multi_body_aggregate = None;
                    srv.state.source_code.clear();
                    srv.state.last_final_handle = None;
                    srv.state.active_step_index = 0;
                    let mut payload = json!({
                        "error": format!("Evaluation failed: {}", reason),
                        "stale_state_cleared": true,
                        "evaluation": resp,
                    });
                    if let (Some(limit), Some(elapsed)) = (requested_budget_ms, budget_used_ms) {
                        let expired = budget_expired || elapsed > limit;
                        payload["budget_ms"] = json!(limit);
                        payload["elapsed_ms"] = json!(elapsed);
                        payload["budget_exceeded"] = json!(expired);
                    }
                    return (422, "application/json", json_bytes(&payload));
                }
                // WP-SLIE / register S11: a program with several unconsumed root bodies is a
                // multi-body workspace. The evaluator reports every root body and appends this
                // aggregate snapshot, whose volume is the sum of each body's own volume; the last
                // snapshot of the response is therefore never "only the last body". The aggregate
                // carries `representation_honesty.degraded = true` with the D17 reason, and the
                // `evaluation.result.multi_body` summary repeats it.
                let mut response_snapshots = srv.state.snapshots.clone();
                if let Some(aggregate) = &srv.state.multi_body_aggregate {
                    response_snapshots.push(aggregate.snapshot.clone());
                }
                let params = srv
                    .handle_jsonrpc_request(&json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "tools/call",
                        "params": { "name": "aether_inspect_ast_and_params", "arguments": {} }
                    }))
                    .and_then(|v| v["result"]["params"].as_array().cloned())
                    .unwrap_or_default();

                // WP-K11 (M20): `/api/evaluate` response budget, decided on the snapshots this
                // very request just produced.
                //
                // The historical default shipped every step's tessellation, which made a 29-step
                // chain answer with ~19 MB of JSON. The default stays mesh-bearing for ordinary
                // parts (so every existing caller that relied on it keeps working), but a scene
                // whose tessellation alone would exceed the 5 MB response budget gets the
                // metadata-only payload automatically: each step's mesh is still available from
                // `GET /api/snapshot/:i/binary`, and an explicit `"include_mesh": true` still
                // forces the full payload.
                let estimated_mesh_bytes = estimated_snapshot_mesh_json_bytes(&response_snapshots);
                let auto_omitted = requested_include_mesh.is_none()
                    && estimated_mesh_bytes + EVALUATE_RESPONSE_HEADROOM_BYTES > EVALUATE_RESPONSE_BUDGET_BYTES;
                let include_mesh = requested_include_mesh.unwrap_or(!auto_omitted);
                // WP-18.4 / register S09: a degraded result must not be packaged as a clean `ok`.
                //
                // A partially feasible fillet (`WP-K4` / contract D15.1 v3.4) succeeds with a
                // *reduced selection*: the snapshot carries `healing_warning` and
                // `representation_honesty.degraded = true` with the measured/requested values. Both
                // facts used to be reachable only by digging into one snapshot of the array, so a
                // caller that looked at the response status and `evaluation.error` saw a clean
                // success. The summary below lifts every such step to the top level, verbatim.
                let warning_summary = snapshot_honesty_summary(&response_snapshots);
                let mut out = if include_mesh {
                    json!({
                        "snapshots": response_snapshots,
                        "parameters": params,
                        "evaluation": resp,
                        "mesh_included": true,
                    })
                } else {
                    let mut snapshots = response_snapshots;
                    strip_snapshot_mesh_arrays(&mut snapshots);
                    let reason = if auto_omitted {
                        format!(
                            "the default response would carry ~{:.1} MB of tessellation arrays, over the                              {:.1} MB /api/evaluate response budget; the full mesh of any step is available                              from GET /api/snapshot/<step_index>/binary, and \"include_mesh\": true forces it",
                            estimated_mesh_bytes as f64 / (1024.0 * 1024.0),
                            EVALUATE_RESPONSE_BUDGET_BYTES as f64 / (1024.0 * 1024.0)
                        )
                    } else {
                        "the caller asked for include_mesh=false".to_string()
                    };
                    json!({
                        "snapshots": snapshots,
                        "parameters": params,
                        "evaluation": resp,
                        "mesh_included": false,
                        "mesh_omitted_reason": reason,
                        "mesh_hint": "GET /api/snapshot/<step_index>/binary returns the zero-copy binary                                       mesh of one step; POST /api/evaluate with \"include_mesh\": true returns                                       every step's arrays in JSON",
                    })
                };
                // Defensive: the estimate is conservative by design, but a payload that still broke
                // the budget after auto-omission would be a lie about the contract, so say so.
                if auto_omitted && out["mesh_included"] == json!(false) {
                    let bytes = serde_json::to_vec(&out).map(|v| v.len()).unwrap_or(0);
                    if bytes > EVALUATE_RESPONSE_BUDGET_BYTES {
                        out["response_budget_exceeded"] = json!(true);
                    }
                }
                // WP-18.4 / S09: the degradation summary travels with every successful evaluation, so
                // "no warnings" is stated positively instead of being implied by an absent field.
                out["degraded"] = json!(warning_summary.degraded);
                out["warning_count"] = json!(warning_summary.warnings.len());
                out["warnings"] = json!(warning_summary.warnings);

                // WP-18.4 / R02+R03: measured deadline control. The evaluation already finished, but
                // it finished *late*: answering 200 would claim the caller's budget was honoured.
                // The geometry is real, so the partial result is shipped with an explicit timeout
                // error and the measured numbers (R02 keeps completed work reachable).
                if let (Some(limit_ms), Some(elapsed_ms)) = (requested_budget_ms, budget_used_ms) {
                    out["budget_ms"] = json!(limit_ms);
                    out["elapsed_ms"] = json!(elapsed_ms);
                    let exceeded = budget_expired || elapsed_ms > limit_ms;
                    out["budget_exceeded"] = json!(exceeded);
                    if exceeded {
                        // A 504 must never be readable as a complete success: the caller's budget was
                        // not honoured, so the payload is flagged as a partial answer in the machine
                        // -readable sense (a reviewer or a client can branch on `partial` instead of
                        // having to parse `error`). What is present is stated exactly: the geometry
                        // did complete, so the snapshots/parameters/evaluation below are the real
                        // computed result of an over-budget request — not a truncated evaluation.
                        out["partial"] = json!(true);
                        out["partial_reason"] = json!(
                            "the evaluation completed after the request budget expired: snapshots, \
                             parameters and evaluation are the full computed result of this program, \
                             but the request itself did not honour budget_ms, so this answer is not a \
                             complete success"
                        );
                        out["error"] = json!(format!(
                            "Evaluation exceeded the request budget: budget_ms = {limit_ms:.3}, measured \
                             elapsed_ms = {elapsed_ms:.3}. The evaluation did complete, so its result is \
                             returned as the partial answer instead of being discarded (R02); the \
                             program itself is accepted in the workspace. Raise budget_ms to accept \
                             this latency, or simplify the program."
                        ));
                        return (504, "application/json", serde_json::to_vec(&out).unwrap());
                    }
                }
                // WP-19.1: this evaluation is now the session's document state, and it is
                // broadcast to every SSE subscriber. That is the whole point of the hub: a running
                // workbench (and a CLI in `--live`) sees an evaluation without polling, and the
                // change becomes an entry on the one Undo stack the GUI's Ctrl+Z also uses.
                //
                // The heavy tessellation arrays stay in the kernel; the hub keeps the step identity
                // and the volumes, which is all a tree/inspector needs and all an undo has to
                // remember (undo restores the *source* and re-evaluates it).
                let doc_id = req_json
                    .get("doc_id")
                    .and_then(Value::as_str)
                    .filter(|doc_id| !doc_id.is_empty())
                    .unwrap_or(crate::session_hub::DEFAULT_DOC_ID);
                let origin = req_json.get("origin").and_then(Value::as_str).unwrap_or("http");
                crate::routes::commit_evaluation(&self.hub, doc_id, source, &srv.state.snapshots, origin);
                (200, "application/json", serde_json::to_vec(&out).unwrap())
            }
            // ------------------------------------------------------------------
            // T11.3 spatial-anchor channel.
            //
            // `McpWorkspaceState.spatial_anchors` is the one canonical anchor list: the
            // workbench viewport writes it over HTTP, and the MCP tool
            // `aether_get_spatial_anchors` reads the very same vector. There is deliberately
            // no second store anywhere in this process.
            // ------------------------------------------------------------------
            ("GET", "/api/anchors") => {
                let payload = json!({
                    "anchors": srv.state.spatial_anchors,
                    "count": srv.state.spatial_anchors.len(),
                });
                (200, "application/json", json_bytes(&payload))
            }
            ("POST", "/api/anchors") => {
                let value: Value = match serde_json::from_slice(body) {
                    Ok(value) => value,
                    Err(error) => {
                        return (
                            400,
                            "application/json",
                            json_bytes(&json!({ "error": format!("Invalid JSON body: {}", error) })),
                        );
                    }
                };
                let anchor = match parse_spatial_anchor(&value) {
                    Ok(anchor) => anchor,
                    Err(message) => {
                        return (400, "application/json", json_bytes(&json!({ "error": message })));
                    }
                };
                // `anchor_id` is the identity: a duplicate is a conflict, never an overwrite.
                if let Some(existing) = srv
                    .state
                    .spatial_anchors
                    .iter()
                    .find(|candidate| candidate.anchor_id == anchor.anchor_id)
                {
                    let payload = json!({
                        "error": format!("Anchor '{}' already exists", existing.anchor_id),
                        "anchor_id": existing.anchor_id,
                    });
                    return (409, "application/json", json_bytes(&payload));
                }
                srv.state.spatial_anchors.push(anchor.clone());
                let payload = json!({
                    "anchor": anchor,
                    "count": srv.state.spatial_anchors.len(),
                });
                (201, "application/json", json_bytes(&payload))
            }
            ("DELETE", p) if p.starts_with("/api/anchors/") => {
                // `encodeURIComponent` writes '%40' for the '@' of `@SpatialAnchor_NN`, so the
                // path segment is percent-decoded before it is matched against the identity.
                let anchor_id = percent_decode_path_segment(p.trim_start_matches("/api/anchors/")).unwrap_or_default();
                let before = srv.state.spatial_anchors.len();
                srv.state.spatial_anchors.retain(|anchor| anchor.anchor_id != anchor_id);
                if srv.state.spatial_anchors.len() == before {
                    (
                        404,
                        "application/json",
                        json_bytes(&json!({ "error": "Anchor not found" })),
                    )
                } else {
                    let payload = json!({
                        "deleted": anchor_id,
                        "count": srv.state.spatial_anchors.len(),
                    });
                    (200, "application/json", json_bytes(&payload))
                }
            }
            ("GET", p) if p.starts_with("/api/snapshot/") && p.ends_with("/binary") => {
                let idx_str = p.trim_start_matches("/api/snapshot/").trim_end_matches("/binary");
                // A malformed index must 404: coercing it to 0 silently served the
                // wrong geometry, which is a lie about which step the caller asked for.
                let idx = match idx_str.parse::<usize>() {
                    Ok(idx) => idx,
                    Err(_) => return (404, "application/json", b"{\"error\":\"Snapshot not found\"}".to_vec()),
                };
                if let Some(snap) = srv.state.snapshots.get(idx) {
                    (200, "application/octet-stream", pack_snapshot_to_binary_buffer(snap))
                } else {
                    (404, "application/json", b"{\"error\":\"Snapshot not found\"}".to_vec())
                }
            }
            ("POST", p) if p.starts_with("/api/export/") => {
                let kind = p.trim_start_matches("/api/export/");
                // WP-D4 / M06: the parametric 2D drawing channel. Unlike the manufacturing bundle
                // it also needs the loaded *source* (the `@param` / sketch dimension source), so it
                // is served by the drafting layer directly: views + dimensions + title block +
                // section, with the DXF carrying native DIMENSION/TEXT entities.
                if kind == "drawing_dxf" || kind == "drawing_svg" {
                    return handle_drawing_export(&srv, kind, body);
                }
                // Validate the channel before the workspace is touched: an unknown kind is a
                // client error regardless of how much state the workspace holds.
                let (content_type, channel) = match kind {
                    "stp" | "step" => ("text/plain", "stp"),
                    "igs" | "iges" => ("text/plain", "igs"),
                    "dxf" => ("text/plain", "sheetmetal_dxf"),
                    "hlr_dxf" => ("text/plain", "hlr_dxf"),
                    "hlr_svg" => ("image/svg+xml", "hlr_svg"),
                    "stl" => ("text/plain", "stl"),
                    _ => return (400, "application/json", b"{\"error\":\"Unknown export kind\"}".to_vec()),
                };
                let req_json: Value = if body.is_empty() {
                    json!({})
                } else {
                    match serde_json::from_slice(body) {
                        Ok(v) => v,
                        Err(e) => {
                            let msg = json!({ "error": format!("Invalid JSON body: {}", e) });
                            return (400, "application/json", serde_json::to_vec(&msg).unwrap());
                        }
                    }
                };
                let part_name = req_json["part_name"].as_str().unwrap_or("AetherPart");
                let resp = srv
                    .handle_jsonrpc_request(&json!({
                        "jsonrpc": "2.0",
                        "id": 3,
                        "method": "tools/call",
                        "params": {
                            "name": "aether_export_manufacturing_bundle",
                            "arguments": { "part_name": part_name, "use_ap242": true }
                        }
                    }))
                    .unwrap_or_else(|| json!({}));
                // The export tool itself failed (JSON-RPC error): never answer 200 with no bytes.
                if let Some(error) = resp.get("error") {
                    let reason = error["message"]
                        .as_str()
                        .unwrap_or("the export tool failed without a reason");
                    let payload = json!({ "error": format!("Export failed: {}", reason), "export": kind });
                    return (502, "application/json", json_bytes(&payload));
                }
                let result = &resp["result"];
                if result.is_null() {
                    let payload = json!({
                        "error": "Export failed: the workspace returned no result",
                        "export": kind,
                    });
                    return (502, "application/json", json_bytes(&payload));
                }
                // An explicit refusal (e.g. nothing evaluated yet) is a state conflict, never a
                // silent success: hand the workspace's own reason to the caller.
                if result["supported"].as_bool() == Some(false) {
                    let reason = result["reason"]
                        .as_str()
                        .unwrap_or("the workspace cannot export the current solid");
                    let payload = json!({ "error": reason, "export": kind });
                    return (409, "application/json", json_bytes(&payload));
                }
                let data = result["bundle"][channel].as_str().unwrap_or("").as_bytes().to_vec();
                // An empty payload is a failed export in every build, not a success with zero
                // bytes. The channel may be unavailable for this kernel (IGES / HLR need the
                // analytic B-Rep; the sheet-metal flat pattern needs bend attributes) — the
                // kernel's own `unavailable` reason becomes the explicit HTTP error.
                if data.is_empty() {
                    let reason = result["unavailable"][channel]
                        .as_str()
                        .unwrap_or("the workspace kernel produced no bytes for this export channel");
                    let payload = json!({ "error": reason, "export": kind });
                    return (501, "application/json", json_bytes(&payload));
                }
                (200, content_type, data)
            }
            // WP-I10 / M10: design table + parameter sweep over the HTTP product channel.
            // The body is the `aether_parameter_sweep` argument object (`source_code`, `table` or
            // `ranges`, optional `density_kg_m3` / `max_configs`). A response with per-row `ok:
            // false` entries is still HTTP 200 — the batch ran and each bad row carries its own
            // explicit reason; only a request that cannot be honoured at all (empty table,
            // unknown parameter, malformed body) is a 4xx.
            ("POST", "/api/scan") => {
                let req_json: Value = match serde_json::from_slice(body) {
                    Ok(v) => v,
                    Err(e) => {
                        let msg = json!({ "error": format!("Invalid JSON body: {}", e) });
                        return (400, "application/json", json_bytes(&msg));
                    }
                };
                if !req_json.is_object() {
                    let msg = json!({
                        "error": "POST /api/scan expects a JSON object body: {\"source_code\": ..., \
                                  \"table\": ...} or {\"source_code\": ..., \"ranges\": ...}"
                    });
                    return (400, "application/json", json_bytes(&msg));
                }
                match dispatch_mcp_tool(&mut srv.state, "aether_parameter_sweep", &req_json) {
                    Err(reason) => {
                        let msg = json!({ "error": format!("Parameter sweep failed: {}", reason) });
                        (400, "application/json", json_bytes(&msg))
                    }
                    Ok(result) if result["supported"].as_bool() == Some(false) => {
                        let reason = result["reason"]
                            .as_str()
                            .unwrap_or("the parameter sweep cannot run on this request");
                        let hint = result["hint"].as_str().unwrap_or("");
                        let msg = json!({ "error": reason, "hint": hint });
                        (400, "application/json", json_bytes(&msg))
                    }
                    Ok(mut result) => {
                        // Drop the MCP text-content envelope; the HTTP channel returns the payload.
                        if let Some(map) = result.as_object_mut() {
                            map.remove("content");
                        }
                        (200, "application/json", json_bytes(&result))
                    }
                }
            }
            // WP-D4 / M06: metadata of the parametric drawing channel. The DXF is the deliverable;
            // this JSON face lets a caller verify (without re-parsing DXF) that every dimension was
            // matched to a measured 3D quantity and which source (`@param` / sketch) it came from.
            ("POST", "/api/drawing/summary") => match resolve_drawing_request(&srv.state, body) {
                Err((status, reason)) => (status, "application/json", json_bytes(&json!({ "error": reason }))),
                Ok(request) => {
                    let export = AnalyticalHlrEngine::export_drawing_dxf(&request.solid, &request.seeds, &request.spec);
                    let report = &export.dimension_report;
                    let dimensions: Vec<Value> = report
                        .dimensions
                        .iter()
                        .map(|d| {
                            json!({
                                "label": d.label,
                                "kind": d.kind,
                                "view": d.view,
                                "value_mm": d.value_mm,
                                "measured_value_mm": d.measured_value_mm,
                                "residual_mm": d.residual_mm,
                                "source": d.source,
                            })
                        })
                        .collect();
                    let payload = json!({
                        "supported": true,
                        "part_name": request.spec.part_name,
                        "material": request.spec.material,
                        "date": request.spec.date,
                        "drawing_number": request.spec.drawing_number,
                        "revision": request.spec.revision,
                        "scale_denominator": export.scale_denominator,
                        "view_count": export.view_count,
                        "section_present": export.section_present,
                        "section_offset_mm": export.section_offset_mm,
                        "dimension_count": report.dimensions.len(),
                        "dimensions": dimensions,
                        "unmatched_seeds": report.unmatched_seeds,
                        "match_tolerance_mm": report.tolerance_mm,
                        "skipped_sources": request.skipped_sources,
                        "dimension_source": "loaded source: @param declarations and planar-sketch distance constraints",
                        "verification": "every dimension equals an independently measured 3D quantity within match_tolerance_mm",
                    });
                    (200, "application/json", json_bytes(&payload))
                }
            },
            // WP-D5 / M04: STEP import product entry.
            //
            // Body forms:
            //   * raw ISO 10303-21 bytes — anything whose first non-whitespace byte is not `{`.
            //     The HTTP channel passes the body straight to the import entry, so a caller that
            //     already has the file (e.g. the bytes of `POST /api/export/stp`) does not have to
            //     base64-encode it;
            //   * a JSON object with exactly one of `path` / `step_base64` / `step_text`, plus the
            //     optional `activate` flag (default true).
            //
            // Success is 200 with the imported handle, volume, bbox, face/edge topology and the
            // D17 five-field representation honesty (schema verified against the payload's own
            // FILE_SCHEMA). A request-level problem is 400; an unreadable STEP payload is 422 with
            // the reader's reason. It is never 200 with an empty / invented part.
            ("POST", "/api/import/stp") | ("POST", "/api/import/step") => {
                let first = body
                    .iter()
                    .position(|byte| !byte.is_ascii_whitespace())
                    .unwrap_or(body.len());
                let trimmed = &body[first..];
                if trimmed.is_empty() {
                    let payload = json!({
                        "error": "POST /api/import/stp received an empty body: send the raw ISO 10303-21 \
                                  bytes, or a JSON object with exactly one of path / step_base64 / step_text"
                    });
                    return (400, "application/json", json_bytes(&payload));
                }
                let outcome = if trimmed[0] == b'{' {
                    let request: Value = match serde_json::from_slice(trimmed) {
                        Ok(value) => value,
                        Err(error) => {
                            let payload = json!({ "error": format!("Invalid JSON body: {}", error) });
                            return (400, "application/json", json_bytes(&payload));
                        }
                    };
                    if !request.is_object() {
                        let payload = json!({
                            "error": "POST /api/import/stp expects a JSON object with exactly one of path / \
                                      step_base64 / step_text, or raw ISO 10303-21 bytes as the body"
                        });
                        return (400, "application/json", json_bytes(&payload));
                    }
                    let supplied = ["path", "step_base64", "step_text"]
                        .iter()
                        .filter(|key| {
                            request
                                .get(**key)
                                .and_then(Value::as_str)
                                .map(|value| !value.trim().is_empty())
                                .unwrap_or(false)
                        })
                        .count();
                    if supplied != 1 {
                        let payload = json!({
                            "error": format!(
                                "POST /api/import/stp needs exactly one STEP payload field (path / step_base64 / \
                                 step_text); the JSON body supplied {supplied}"
                            )
                        });
                        return (400, "application/json", json_bytes(&payload));
                    }
                    dispatch_mcp_tool(&mut srv.state, "aether_import_step", &request)
                } else {
                    // The raw-body form is the import entry itself; imports always land in the real
                    // B-Rep and activate the body (same defaults as the MCP tool).
                    aether_mcp::tools::import_step_bytes(
                        &mut srv.state,
                        "aether_import_step",
                        trimmed,
                        "http-body",
                        true,
                    )
                };
                match outcome {
                    Err(reason) => {
                        let payload = json!({ "error": format!("STEP import failed: {}", reason) });
                        (422, "application/json", json_bytes(&payload))
                    }
                    Ok(result) if result["supported"].as_bool() == Some(false) => {
                        let reason = result["reason"].as_str().unwrap_or("the STEP payload was refused");
                        let hint = result["hint"].as_str().unwrap_or("");
                        let payload = json!({ "error": reason, "hint": hint });
                        (422, "application/json", json_bytes(&payload))
                    }
                    Ok(mut result) => {
                        // Drop the MCP text-content envelope; the HTTP channel returns the payload.
                        if let Some(map) = result.as_object_mut() {
                            map.remove("content");
                        }
                        (200, "application/json", json_bytes(&result))
                    }
                }
            }
            // WP-D6 / M05-M26: 2D drawing import product entry. A drawing import produces a
            // **sketch profile**, not a solid handle, so unlike `/api/import/stp` it never replaces
            // the workspace body — the response says so in `workspace_effect`.
            //
            // Body forms (both routes):
            //   * raw drawing bytes — anything whose first non-whitespace byte is not `{`;
            //   * a JSON object with exactly one of `path` / `<format>_text` / `<format>_base64`,
            //     plus the optional DXF tolerance/layer arguments.
            //
            // A request-level problem is 400; a drawing that cannot be turned into a profile
            // (open chain, self-intersection, unsupported entity, non-fixed-column IGES, …) is 422
            // with the reader's own reason. It is never 200 with a partial or invented profile.
            ("POST", "/api/import/dxf") => handle_drawing_import(&mut srv, body, DrawingFormat::Dxf),
            ("POST", "/api/import/igs") | ("POST", "/api/import/iges") => {
                handle_drawing_import(&mut srv, body, DrawingFormat::Iges)
            }
            ("POST", "/api/mcp") => {
                let req_json: Value = match serde_json::from_slice(body) {
                    Ok(v) => v,
                    Err(e) => {
                        let msg = json!({ "error": format!("Invalid JSON-RPC body: {}", e) });
                        return (400, "application/json", serde_json::to_vec(&msg).unwrap());
                    }
                };
                let resp = srv.handle_jsonrpc_request(&req_json).unwrap_or_else(|| json!({}));
                // WP-19.1: this door reaches workspace-mutating tools `aether_rollback_to_feature`
                // and `aether_apply_code_patch`. The hub is the session's single source of truth, so
                // it is refreshed here when the kernel's program really changed — otherwise
                // `GET /api/session/state` (and the GUI's file tree) would keep describing a document
                // the kernel no longer holds. Read-only tools change nothing, so nothing is recorded.
                let doc_id = crate::session_hub::DEFAULT_DOC_ID;
                crate::routes::sync_from_workspace(
                    &self.hub,
                    doc_id,
                    &srv.state.source_code,
                    &srv.state.snapshots,
                    srv.state.rollback_step,
                    "mcp",
                );
                (200, "application/json", serde_json::to_vec(&resp).unwrap())
            }
            _ => (404, "application/json", b"{\"error\":\"Not found\"}".to_vec()),
        }
    }

    pub fn serve_blocking(self, addr: &str) -> std::io::Result<()> {
        let shared = Arc::new(self);
        let (listener, _port) = shared.bind_and_publish(addr)?;
        for stream in listener.incoming().flatten() {
            let backend = Arc::clone(&shared);
            std::thread::spawn(move || handle_tcp_connection(stream, backend));
        }
        Ok(())
    }

    /// [`Self::serve_blocking`] on a background thread; returns the port the listener **really**
    /// bound.
    ///
    /// This is what makes `--serve 0` usable and what a Tauri shell (WP-19.3) will call: the caller
    /// asks for an ephemeral port and learns it here — the same number the session record publishes,
    /// so `aether --live` cannot end up talking to a different port than the one the GUI loads.
    pub fn serve_in_background(self: &Arc<Self>, addr: &str) -> std::io::Result<u16> {
        let (listener, port) = self.bind_and_publish(addr)?;
        let shared = Arc::clone(self);
        std::thread::Builder::new()
            .name(format!("aether-http-{port}"))
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let backend = Arc::clone(&shared);
                    std::thread::spawn(move || handle_tcp_connection(stream, backend));
                }
            })?;
        Ok(port)
    }

    /// Bind `addr`, publish the session discovery record, and state the real port on stdout.
    ///
    /// The record is written **after** the listener is bound, so a record can never name a port that
    /// nothing is listening on.
    fn bind_and_publish(&self, addr: &str) -> std::io::Result<(TcpListener, u16)> {
        let listener = TcpListener::bind(addr)?;
        let port = listener.local_addr()?.port();
        println!("AETHER-CAD Live Kernel Server listening on http://127.0.0.1:{port}");
        match self.hub.publish_session_file(port) {
            Ok(Some(path)) => println!(
                "aether session: pid={} port={} record={} (this is what `aether --live` discovers)",
                self.hub.pid(),
                port,
                path.display()
            ),
            Ok(None) => println!(
                "aether session: pid={} port={} (no session file: set HOME/AETHER_SESSION_FILE to publish one)",
                self.hub.pid(),
                port
            ),
            Err(error) => eprintln!(
                "warning: the session record could not be written ({error}); `aether --live` will not find \
                 this server, and the X-Aether-Token this session generated is still required by the \
                 control surface"
            ),
        }
        Ok((listener, port))
    }
}

/// Which 2D drawing format an HTTP import route speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrawingFormat {
    Dxf,
    Iges,
}

impl DrawingFormat {
    /// The MCP tool that answers for this format (the HTTP route is its product entry).
    fn tool(self) -> &'static str {
        match self {
            Self::Dxf => "aether_import_dxf",
            Self::Iges => "aether_import_iges",
        }
    }

    /// Format label used in the request and error messages.
    fn label(self) -> &'static str {
        match self {
            Self::Dxf => "DXF",
            Self::Iges => "IGES",
        }
    }

    /// JSON key carrying the drawing as inline text.
    fn text_key(self) -> &'static str {
        match self {
            Self::Dxf => "dxf_text",
            Self::Iges => "iges_text",
        }
    }

    /// JSON key carrying the drawing as base64 bytes.
    fn base64_key(self) -> &'static str {
        match self {
            Self::Dxf => "dxf_base64",
            Self::Iges => "iges_base64",
        }
    }
}

/// Shared HTTP entry for `POST /api/import/dxf` and `POST /api/import/igs`.
///
/// The raw-body form calls the same entry the MCP tool calls
/// ([`aether_mcp::tools::import_dxf_bytes`] / [`aether_mcp::tools::import_iges_bytes`]), so the
/// HTTP channel and the MCP channel can never disagree about what an imported drawing means.
fn handle_drawing_import(
    srv: &mut AetherMcpServer,
    body: &[u8],
    format: DrawingFormat,
) -> (u16, &'static str, Vec<u8>) {
    let first = body
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(body.len());
    let trimmed = &body[first..];
    let label = format.label();
    if trimmed.is_empty() {
        let payload = json!({
            "error": format!(
                "POST /api/import/{} received an empty body: send the raw {label} bytes, or a JSON object with                  exactly one of path / {} / {}",
                format.tool().rsplit('_').next().unwrap_or("dxf"),
                format.text_key(),
                format.base64_key()
            )
        });
        return (400, "application/json", json_bytes(&payload));
    }
    let outcome = if trimmed[0] == b'{' {
        let request: Value = match serde_json::from_slice(trimmed) {
            Ok(value) => value,
            Err(error) => {
                let payload = json!({ "error": format!("Invalid JSON body: {}", error) });
                return (400, "application/json", json_bytes(&payload));
            }
        };
        if !request.is_object() {
            let payload = json!({
                "error": format!(
                    "POST /api/import/{} expects a JSON object with exactly one of path / {} / {}, or raw {label}                      bytes as the body",
                    format.tool().rsplit('_').next().unwrap_or("dxf"),
                    format.text_key(),
                    format.base64_key()
                )
            });
            return (400, "application/json", json_bytes(&payload));
        }
        let supplied = ["path", format.text_key(), format.base64_key()]
            .iter()
            .filter(|key| {
                request
                    .get(**key)
                    .and_then(Value::as_str)
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false)
            })
            .count();
        if supplied != 1 {
            let payload = json!({
                "error": format!(
                    "POST /api/import/{} needs exactly one {label} payload field (path / {} / {}); the JSON body                      supplied {supplied}",
                    format.tool().rsplit('_').next().unwrap_or("dxf"),
                    format.text_key(),
                    format.base64_key()
                )
            });
            return (400, "application/json", json_bytes(&payload));
        }
        dispatch_mcp_tool(&mut srv.state, format.tool(), &request)
    } else {
        match format {
            DrawingFormat::Dxf => aether_mcp::tools::import_dxf_bytes(
                &mut srv.state,
                format.tool(),
                trimmed,
                "http-body",
                aether_kernel::profile2d::DEFAULT_ENDPOINT_TOLERANCE_MM,
                aether_kernel::profile2d::DEFAULT_CHORD_TOLERANCE_MM,
                None,
            ),
            DrawingFormat::Iges => {
                aether_mcp::tools::import_iges_bytes(&mut srv.state, format.tool(), trimmed, "http-body")
            }
        }
    };
    match outcome {
        Err(reason) => {
            let payload = json!({ "error": format!("{label} import failed: {}", reason) });
            (422, "application/json", json_bytes(&payload))
        }
        Ok(result) if result["supported"].as_bool() == Some(false) => {
            let reason = result["reason"].as_str().unwrap_or("the drawing payload was refused");
            let hint = result["hint"].as_str().unwrap_or("");
            let payload = json!({ "error": reason, "hint": hint });
            (422, "application/json", json_bytes(&payload))
        }
        Ok(mut result) => {
            // Drop the MCP text-content envelope; the HTTP channel returns the payload.
            if let Some(map) = result.as_object_mut() {
                map.remove("content");
            }
            (200, "application/json", json_bytes(&result))
        }
    }
}

/// Encode a JSON payload as an HTTP response body.
/// WP-K11 (M20): response budget of `POST /api/evaluate` (5 MB).
const EVALUATE_RESPONSE_BUDGET_BYTES: usize = 5 * 1024 * 1024;
/// Headroom left for the metadata (snapshots, faces, edges, parameters) + JSON framing when the
/// mesh is included by default: an ordinary part stays well under the 5 MB budget, while a heavy
/// multi-step scene is answered metadata-only.
const EVALUATE_RESPONSE_HEADROOM_BYTES: usize = 1024 * 1024;

/// WP-18.4 / register S09: the degradation facts of one evaluation, lifted to the response top level.
///
/// The snapshot of a partially feasible fillet already carries both faces of the truth
/// (`healing_warning` for the skipped edges, `representation_honesty.degraded` + reason for the
/// representation), but they sat inside one element of a `snapshots` array: a caller that checked
/// the HTTP status and `evaluation.error` saw a clean success. Packing that as `ok` is exactly the
/// lie S09 registers, so the summary is emitted unconditionally — `degraded: false` /
/// `warning_count: 0` is stated positively, never implied by a missing field.
struct SnapshotHonestySummary {
    /// `true` iff any step is degraded or carries a feature warning.
    degraded: bool,
    /// One entry per degraded / warning-carrying step, with the values the snapshot measured.
    warnings: Vec<Value>,
}

/// Collects [`SnapshotHonestySummary`] from the snapshots this request produced.
fn snapshot_honesty_summary(snapshots: &[aether_contracts::ConstructiveStepSnapshot]) -> SnapshotHonestySummary {
    let mut summary = SnapshotHonestySummary {
        degraded: false,
        warnings: Vec::new(),
    };
    for snapshot in snapshots {
        let honesty = snapshot.representation_honesty.as_ref();
        let honesty_degraded = honesty.is_some_and(|honesty| honesty.degraded);
        let warning = snapshot.healing_warning.as_ref();
        if warning.is_none() && !honesty_degraded {
            continue;
        }
        summary.degraded = true;
        summary.warnings.push(json!({
            "step_index": snapshot.step_index,
            "feature_name": snapshot.feature_name,
            "degraded": honesty_degraded,
            "representation": honesty.map(|honesty| json!(honesty.representation)),
            "reason": honesty.and_then(|honesty| honesty.degraded_reason.clone()),
            "healing_warning": warning.map(|warning| json!(warning)),
        }));
    }
    summary
}

/// Conservative JSON size of every tessellation array in `snapshots`.
///
/// Deliberately an over-estimate (16 bytes per f32, 12 bytes per u32, both above the widest
/// decimal form serde_json can emit) so the auto-omission threshold errs toward the metadata-only
/// payload rather than shipping an over-budget response.
fn estimated_snapshot_mesh_json_bytes(snapshots: &[aether_contracts::ConstructiveStepSnapshot]) -> usize {
    fn mesh_bytes(mesh: &aether_contracts::TessellatedSolidContract) -> usize {
        (mesh.positions.len() + mesh.normals.len() + mesh.dist_to_intersection.len() + mesh.edge_polylines.len()) * 16
            + (mesh.indices.len() + mesh.triangle_face_ids.len()) * 12
            + 256
    }
    snapshots
        .iter()
        .map(|snapshot| {
            mesh_bytes(&snapshot.main_solid_mesh) + snapshot.ghost_tool_mesh.as_ref().map(mesh_bytes).unwrap_or(0)
        })
        .sum()
}

fn json_bytes(payload: &Value) -> Vec<u8> {
    serde_json::to_vec(payload)
        .unwrap_or_else(|error| format!("{{\"error\":\"Failed to encode JSON response: {}\"}}", error).into_bytes())
}

/// Why an `aether_apply_code_patch` answer means the workspace holds no evaluated program.
///
/// `None` = the program really evaluated and `state.snapshots` is authoritative. `Some(reason)` =
/// the JSON-RPC call answered with an `error`, no `result`, or an explicit `supported: false`
/// refusal — in every such case the HTTP layer must not report success, and the previous snapshot
/// set is stale.
/// Why a JSON-RPC evaluation response is a failure (JSON-RPC error or an explicit refusal).
///
/// `pub(crate)` since WP-19.1: `routes/mod.rs` runs the same evaluation for `/api/edit`, `ui undo`
/// and the job queue, and all of them must read a failure the same way.
pub(crate) fn evaluation_failure_reason(response: Option<&Value>) -> Option<String> {
    let Some(response) = response else {
        return Some("the workspace kernel returned no JSON-RPC response".to_string());
    };
    if let Some(error) = response.get("error") {
        let message = error["message"]
            .as_str()
            .unwrap_or("evaluation failed without a reason");
        return Some(message.to_string());
    }
    let result = &response["result"];
    if result.is_null() {
        return Some("the workspace kernel returned no result".to_string());
    }
    if result["supported"].as_bool() == Some(false) {
        return Some(
            result["reason"]
                .as_str()
                .unwrap_or("the workspace refused the evaluation")
                .to_string(),
        );
    }
    None
}

// ---------------------------------------------------------------------------
// WP-D4 / M06: parametric 2D drawing export
// ---------------------------------------------------------------------------

/// The analytic `BRepSolid` of the active workspace handle.
///
/// In the OCCT-mode product build the handle may be OCCT-owned; contract D10 v3 says such a handle
/// has no *analytic* representation, but WP-18.2 / M17 gives it an exact **drafting** B-Rep rebuilt
/// from its own STEP payload, so the drawing channel serves every handle. A handle whose
/// reconstruction cannot be verified is an `Err` carrying that reason — the channel never draws an
/// approximation of the tessellation.
fn active_drawing_solid(state: &McpWorkspaceState) -> Result<aether_kernel::brep::BRepSolid, String> {
    let handle = state
        .last_final_handle
        .ok_or_else(|| "no evaluated solid is available to draw".to_string())?;
    #[cfg(feature = "occt")]
    {
        use aether_contracts::contract_v3::diagnostics::KernelReadOnlyDiagnostics;
        state
            .kernel
            .with_drafting_solid(handle, |solid| solid.clone())
            .map_err(|reason| format!("the exact drawing B-Rep of the active handle is unavailable: {reason}"))
    }
    #[cfg(not(feature = "occt"))]
    {
        state
            .kernel
            .get_solid(handle)
            .map(|stored| stored.solid.clone())
            .map_err(|error| format!("the workspace solid could not be read: {error}"))
    }
}

/// Convert a `PhysicalUnit`-annotated length to millimetres.
fn length_to_mm(value: f64, unit: aether_contracts::PhysicalUnit) -> Option<f64> {
    use aether_contracts::PhysicalUnit as U;
    match unit {
        U::Millimeter => Some(value),
        U::Centimeter => Some(value * 10.0),
        U::Meter => Some(value * 1000.0),
        U::Inch => Some(value * 25.4),
        _ => None,
    }
}

/// The dimension source of a drawing: `@param` values plus planar-sketch distance constraints.
///
/// This is the M06 "尺寸源定义": a drawing dimension is never a hand-written constant, it is a
/// model parameter (or a sketch constraint) whose value is later matched against a measured 3D
/// quantity. Sources that are not linear lengths (angles, pressures, …) are reported as skipped.
fn drawing_seeds_from_source(source: &str) -> Result<(Vec<DimensionSeed>, Vec<String>), String> {
    let module = aether_lang::parser::parse_aether_module(source)
        .map_err(|error| format!("cannot parse the loaded source for drawing dimensions: {:?}", error))?;
    let mut seeds = Vec::new();
    let mut skipped = Vec::new();
    for param in &module.params {
        match length_to_mm(param.default_value, param.unit) {
            Some(mm) if mm.is_finite() && mm > 0.0 => seeds.push(DimensionSeed::parameter(param.name.clone(), mm)),
            _ => skipped.push(format!(
                "parameter '{}' (unit {:?}) is not a linear length and has no drawing dimension",
                param.name, param.unit
            )),
        }
    }
    for sketch in &module.sketches {
        for (index, item) in sketch.items.iter().enumerate() {
            if let aether_lang::ast::SketchItemAst::Constraint {
                kind,
                scalar: Some(value),
                ..
            } = item
            {
                if kind == "distance" || kind == "dist_line" {
                    if value.is_finite() && *value > 0.0 {
                        seeds.push(DimensionSeed::sketch_distance(
                            format!("sketch:{}:{}", sketch.name, index),
                            *value,
                        ));
                    } else {
                        skipped.push(format!(
                            "sketch '{}' constraint #{} has a non-positive distance",
                            sketch.name, index
                        ));
                    }
                }
            }
        }
    }
    Ok((seeds, skipped))
}

struct DrawingRequest {
    solid: aether_kernel::brep::BRepSolid,
    seeds: Vec<DimensionSeed>,
    skipped_sources: Vec<String>,
    spec: DrawingSpec,
}

/// Resolve the workspace into everything a drawing needs, or an explicit HTTP error.
fn resolve_drawing_request(state: &McpWorkspaceState, body: &[u8]) -> Result<DrawingRequest, (u16, String)> {
    if state.last_final_handle.is_none() {
        return Err((
            409,
            "no evaluated solid is available to draw: call aether_apply_code_patch / POST /api/evaluate first"
                .to_string(),
        ));
    }
    let solid = match active_drawing_solid(state) {
        Ok(solid) => solid,
        Err(reason) => {
            return Err((
                409,
                format!("the 2D drawing needs the exact B-Rep of the active handle: {reason}"),
            ))
        }
    };
    let (seeds, skipped_sources) = drawing_seeds_from_source(&state.source_code).map_err(|reason| (409u16, reason))?;
    if seeds.is_empty() {
        return Err((
            409,
            "the loaded program declares no @param length and no planar-sketch distance constraint, so a \
             drawing would have to invent its dimensions; declare the dimension source first"
                .to_string(),
        ));
    }
    let request: Value = if body.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(body).map_err(|error| (400u16, format!("Invalid JSON body: {}", error)))?
    };
    let part_name = request["part_name"]
        .as_str()
        .map(str::to_string)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| {
            if solid.name.trim().is_empty() {
                "AetherPart".to_string()
            } else {
                solid.name.clone()
            }
        });
    let material =
        request["material"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| match state.kernel.mass_density_kg_m3() {
                Some(density) => format!("DENSITY {:.0} kg/m^3 (WORKSPACE ASSIGNMENT)", density),
                None => "UNSPECIFIED (DEFAULT STRUCTURAL STEEL 7850 kg/m^3 ASSUMED FOR MASS)".to_string(),
            });
    let spec = DrawingSpec {
        part_name,
        material,
        // A drawing never fabricates a date: an undated drawing says so instead of printing today.
        date: request["date"].as_str().unwrap_or("NOT SPECIFIED").to_string(),
        drawing_number: request["drawing_number"]
            .as_str()
            .unwrap_or("AETHER-DRAWING-001")
            .to_string(),
        revision: request["revision"].as_str().unwrap_or("A").to_string(),
        units: "mm".to_string(),
        section_axis: request["section_axis"].as_u64().unwrap_or(2).min(2) as usize,
        section_offset_mm: request["section_offset_mm"].as_f64(),
        include_iso: request["include_iso"].as_bool().unwrap_or(true),
    };
    Ok(DrawingRequest {
        solid,
        seeds,
        skipped_sources,
        spec,
    })
}

/// `POST /api/export/drawing_dxf` and `/api/export/drawing_svg`.
fn handle_drawing_export(srv: &AetherMcpServer, kind: &str, body: &[u8]) -> (u16, &'static str, Vec<u8>) {
    let request = match resolve_drawing_request(&srv.state, body) {
        Ok(request) => request,
        Err((status, reason)) => {
            return (
                status,
                "application/json",
                json_bytes(&json!({ "error": reason, "export": kind })),
            );
        }
    };
    let export = if kind == "drawing_svg" {
        AnalyticalHlrEngine::export_drawing_svg(&request.solid, &request.seeds, &request.spec)
    } else {
        AnalyticalHlrEngine::export_drawing_dxf(&request.solid, &request.seeds, &request.spec)
    };
    if export.dimension_report.dimensions.is_empty() {
        let payload = json!({
            "error": "none of the model source dimensions could be anchored to a measured 3D quantity; \
                      a drawing with invented dimensions is not exported",
            "export": kind,
            "unmatched_seeds": export.dimension_report.unmatched_seeds,
        });
        return (409, "application/json", json_bytes(&payload));
    }
    let content_type: &'static str = if kind == "drawing_svg" {
        "image/svg+xml"
    } else {
        "text/plain"
    };
    (200, content_type, export.text.into_bytes())
}

/// Decode one percent-encoded path segment (the subset `encodeURIComponent` emits).
fn percent_decode_path_segment(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = (bytes.get(index + 1).copied()? as char).to_digit(16)?;
            let low = (bytes.get(index + 2).copied()? as char).to_digit(16)?;
            decoded.push((high * 16 + low) as u8);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// Validate one wire anchor from the viewport before it enters the canonical store.
///
/// `SpatialAnchorContract` is the authority for the full shape; the explicit checks exist to
/// return an actionable 400 message (and to reject identities that are technically decodable
/// but meaningless) instead of serde's generic "missing field" text.
fn parse_spatial_anchor(value: &Value) -> Result<SpatialAnchorContract, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "Anchor body must be a JSON object".to_string())?;
    let anchor_id = object.get("anchor_id").and_then(Value::as_str).unwrap_or("");
    if anchor_id.trim().is_empty() {
        return Err("Anchor 'anchor_id' must be a non-empty string".to_string());
    }
    let target_feature = object.get("target_feature_name").and_then(Value::as_str).unwrap_or("");
    if target_feature.trim().is_empty() {
        return Err("Anchor 'target_feature_name' must be a non-empty string".to_string());
    }
    for field in ["picked_face_ids", "picked_edge_ids"] {
        match object.get(field) {
            Some(Value::Array(_)) => {}
            Some(_) => return Err(format!("Anchor '{}' must be an array", field)),
            None => return Err(format!("Anchor '{}' is required", field)),
        }
    }
    serde_json::from_value::<SpatialAnchorContract>(value.clone())
        .map_err(|error| format!("Anchor body does not match SpatialAnchorContract: {}", error))
}

const MAX_HEADER_BYTES: usize = 65536;
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

fn is_allowed_local_origin(origin: &str) -> bool {
    let rest = if let Some(r) = origin.strip_prefix("http://") {
        r
    } else if let Some(r) = origin.strip_prefix("https://") {
        r
    } else {
        return false;
    };
    let host_port = rest.split('/').next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1")
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

/// One parsed HTTP request, headers included.
///
/// WP-19.1 needs the headers (`X-Aether-Token`), which the older four-tuple return value dropped.
/// [`read_http_request`] keeps its exact old signature by delegating here, so the W10-era unit test
/// that destructures four values is untouched.
struct ParsedHttpRequest {
    method: String,
    path: String,
    origin: Option<String>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

/// The historical four-tuple wrapper, used by the W10-era unit test below and by nothing else
/// (the socket path needs the headers, so it calls [`read_http_request_full`]).
#[cfg(test)]
fn read_http_request<R: Read>(
    stream: &mut R,
) -> Result<(String, String, Option<String>, Vec<u8>), (u16, &'static str)> {
    read_http_request_full(stream).map(|request| (request.method, request.path, request.origin, request.body))
}

fn read_http_request_full<R: Read>(stream: &mut R) -> Result<ParsedHttpRequest, (u16, &'static str)> {
    let mut raw = Vec::with_capacity(8192);
    let mut tmp = [0u8; 8192];
    let header_end = loop {
        if let Some(pos) = find_header_end(&raw) {
            break pos;
        }
        if raw.len() >= MAX_HEADER_BYTES {
            return Err((431, "{\"error\":\"Request headers too large\"}"));
        }
        let n = stream
            .read(&mut tmp)
            .map_err(|_| (400, "{\"error\":\"Read failed\"}"))?;
        if n == 0 {
            return Err((400, "{\"error\":\"Incomplete HTTP request\"}"));
        }
        raw.extend_from_slice(&tmp[..n]);
    };

    let header_str = String::from_utf8_lossy(&raw[..header_end]);
    let mut lines = header_str.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let path = parts.next().unwrap_or("/").to_string();

    let mut content_length = 0usize;
    let mut origin: Option<String> = None;
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("content-length") {
                content_length = val
                    .parse::<usize>()
                    .map_err(|_| (400, "{\"error\":\"Invalid Content-Length\"}"))?;
            } else if key.eq_ignore_ascii_case("origin") {
                origin = Some(val.to_string());
            }
            headers.push((key.to_string(), val.to_string()));
        }
    }
    if content_length > MAX_BODY_BYTES {
        return Err((413, "{\"error\":\"Payload too large\"}"));
    }

    let body_start = header_end + 4;
    let mut body = Vec::with_capacity(content_length);
    if raw.len() > body_start {
        let already = (raw.len() - body_start).min(content_length);
        body.extend_from_slice(&raw[body_start..body_start + already]);
    }
    while body.len() < content_length {
        let need = (content_length - body.len()).min(tmp.len());
        let n = stream
            .read(&mut tmp[..need])
            .map_err(|_| (400, "{\"error\":\"Body read failed\"}"))?;
        if n == 0 {
            return Err((400, "{\"error\":\"Truncated HTTP body\"}"));
        }
        body.extend_from_slice(&tmp[..n]);
    }

    Ok(ParsedHttpRequest {
        method,
        path,
        origin,
        headers,
        body,
    })
}

fn format_cors_headers(origin: Option<&str>) -> String {
    match origin {
        Some(orig) if is_allowed_local_origin(orig) => format!(
            "Access-Control-Allow-Origin: {}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, POST, DELETE, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, X-Aether-Token\r\n",
            orig
        ),
        _ => "Vary: Origin\r\n".to_string(),
    }
}

fn handle_tcp_connection(mut stream: TcpStream, backend: Arc<LiveAppBackend>) {
    let parsed = read_http_request_full(&mut stream);

    // ------------------------------------------------------------------
    // WP-19.1: the SSE route is the one path that is not "one request, one answer".
    //
    // It writes its own head (no `Content-Length`, `Connection: close`, `text/event-stream`) and then
    // keeps pushing frames until the client disappears. Handling it here — before the generic
    // request/response path — is what keeps `dispatch_http` a pure function for C1 while still giving
    // the browser a real event stream on the same port.
    // ------------------------------------------------------------------
    if let Ok(request) = &parsed {
        let (route, query) = crate::routes::split_path(&request.path);
        if request.method == "GET" && crate::routes::is_event_stream(route) {
            let routed = crate::routes::Request {
                method: &request.method,
                route,
                query,
                headers: &request.headers,
                body: &request.body,
            };
            let _ = crate::routes::session::stream_events(&mut stream, &backend, &routed);
            return;
        }
    }

    // `HEAD` must send the same headers as `GET` (including the real `Content-Length`) without a
    // body; the UI handler returns the GET body for HEAD so the length stays honest.
    let (status, ct, resp_body, origin, is_head) = match parsed {
        Ok(request) => {
            let (st, ct, body) =
                backend.dispatch_http_with_headers(&request.method, &request.path, &request.headers, &request.body);
            let is_head = request.method == "HEAD";
            (st, ct, body, request.origin, is_head)
        }
        Err((st, msg)) => (st, "application/json", msg.as_bytes().to_vec(), None, false),
    };
    let status_text = match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        409 => "Conflict",
        413 => "Payload Too Large",
        422 => "Unprocessable Entity",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        _ => "Error",
    };
    let cors = format_cors_headers(origin.as_deref());
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
        status,
        status_text,
        ct,
        resp_body.len(),
        cors
    );
    let _ = stream.write_all(header.as_bytes());
    if !is_head {
        let _ = stream.write_all(&resp_body);
    }
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real two-step constructive evaluation (extruded box + drilled bore).
    /// The evaluator writes exactly one [`ConstructiveStepSnapshot`] per pipeline
    /// stage, so `state.snapshots` ends up with two entries.
    const TWO_STEP_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)\n    |> drill_hole(center = [10.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm);";

    fn evaluate_body(extra: Value) -> Vec<u8> {
        let mut request = json!({ "source_code": TWO_STEP_SOURCE });
        if let (Some(target), Some(extra_fields)) = (request.as_object_mut(), extra.as_object()) {
            for (key, value) in extra_fields {
                target.insert(key.clone(), value.clone());
            }
        }
        serde_json::to_vec(&request).unwrap()
    }

    /// WP-18.4 / R02+R03: `budget_ms` is a *measured* control, not a decoration.
    ///
    /// The three answers are pinned **deterministically**, each on its own fresh backend (a shared
    /// backend reuses the evaluator's DAG cache, which is exactly how the first version of this test
    /// managed to measure a 504 where the reviewer measured a 422):
    ///
    /// 1. a budget the caller can honour → `200` with `budget_ms`, `elapsed_ms`,
    ///    `budget_exceeded: false`;
    /// 2. a budget that is already gone, on a program with a boolean **checkpoint** (`drill_hole`)
    ///    → the kernel refuses mid-flight → `422` + `stale_state_cleared`, no `snapshots` (there is
    ///    no program state to hand back);
    /// 3. a budget that is already gone, on a program with **no** geometry checkpoint (a bare
    ///    `box`) → the evaluation completes and its result is shipped, but as an explicitly
    ///    **partial** answer: `504` + `partial: true` + `partial_reason` + `error` (R02 keeps the
    ///    completed work reachable; it must not masquerade as a full success);
    /// 4. a cold 48-hole pattern with `budget_ms = 1` → a checkpoint stops it early (`422`), instead
    ///    of running the whole pattern (measured 511–539 ms unbudgeted).
    #[test]
    fn test_evaluate_budget_ms_is_measured_and_enforced() {
        // (1) generous budget: the measurement is reported and the answer stays a success.
        let backend = LiveAppBackend::new();
        let (ok_status, _, ok_body) =
            backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(json!({ "budget_ms": 600000 })));
        assert_eq!(ok_status, 200, "a generous budget must not change the answer");
        let ok: Value = serde_json::from_slice(&ok_body).expect("evaluate must answer JSON");
        assert_eq!(ok["budget_ms"].as_f64(), Some(600000.0));
        assert!(
            ok["elapsed_ms"].as_f64().is_some(),
            "the wall clock must be measured: {ok}"
        );
        assert_eq!(ok["budget_exceeded"].as_bool(), Some(false));
        assert!(ok.get("partial").is_none(), "a clean success is not partial: {ok}");
        println!(
            "WP-18.4 budget: 200, budget_ms=600000, elapsed_ms={:.3}, budget_exceeded=false",
            ok["elapsed_ms"].as_f64().unwrap_or(-1.0)
        );

        // (2) spent budget + a program that hits a boolean checkpoint (`drill_hole`): the kernel
        // refuses mid-flight, so there is no evaluated program to hand back.
        let checkpointed = LiveAppBackend::new();
        let (spent_status, _, spent_body) = checkpointed.dispatch_http(
            "POST",
            "/api/evaluate",
            &evaluate_body(json!({ "budget_ms": 0.000001 })),
        );
        let spent: Value = serde_json::from_slice(&spent_body).expect("evaluate must answer JSON");
        assert_eq!(
            spent_status, 422,
            "a spent budget on a checkpointed program must be a mid-flight refusal: {spent}"
        );
        assert_eq!(spent["budget_exceeded"].as_bool(), Some(true), "{spent}");
        assert_eq!(
            spent["stale_state_cleared"].as_bool(),
            Some(true),
            "a refused evaluation leaves no program state: {spent}"
        );
        assert!(
            spent.get("snapshots").is_none(),
            "a mid-flight refusal has no geometry to ship: {spent}"
        );
        let spent_text = spent.to_string();
        assert!(
            spent_text.contains("request budget exceeded"),
            "the refusal must carry the budget marker from the kernel checkpoint: {spent_text}"
        );
        println!(
            "WP-18.4 budget: 422 for a spent budget on a checkpointed program (elapsed_ms={:?})",
            spent["elapsed_ms"].as_f64()
        );

        // (3) spent budget + a program with **no** geometry checkpoint (a bare box): the evaluation
        // completes, and the answer is an explicitly partial 504 — never a 200.
        let checkpoint_free = LiveAppBackend::new();
        let plain_box = "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";
        let (late_status, _, late_body) = checkpoint_free.dispatch_http(
            "POST",
            "/api/evaluate",
            &serde_json::to_vec(&json!({ "source_code": plain_box, "budget_ms": 0.000001 })).unwrap(),
        );
        let late: Value = serde_json::from_slice(&late_body).expect("evaluate must answer JSON");
        assert_eq!(
            late_status, 504,
            "a program with no checkpoint completes past the deadline, which must be answered as a \
             timeout with its result, not as a success: {late}"
        );
        assert_eq!(late["budget_exceeded"].as_bool(), Some(true), "{late}");
        assert_eq!(
            late["partial"].as_bool(),
            Some(true),
            "a 504 must flag its payload as a partial answer: {late}"
        );
        assert!(
            late["partial_reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("budget")),
            "the partial flag must say why: {late}"
        );
        assert!(
            late["error"].as_str().is_some_and(|error| error.contains("budget")),
            "504 must carry the timeout error: {late}"
        );
        // R02: the completed geometry travels with it, and it is the real program's volume.
        let late_snapshots = late["snapshots"]
            .as_array()
            .unwrap_or_else(|| panic!("R02: a completed-but-late evaluation ships its result: {late}"));
        assert_eq!(late_snapshots.len(), 1, "the one-step box program: {late}");
        let box_volume = late_snapshots[0]["volume_after_mm3"].as_f64().unwrap_or(-1.0);
        assert!(
            (box_volume - 400_000.0).abs() < 1e-6,
            "the shipped geometry must be the real 100x80x50 box (400000 mm^3), got {box_volume}"
        );
        println!(
            "WP-18.4 budget: 504 for a checkpoint-free program (elapsed_ms={:?}, partial={:?}, \
             volume={box_volume:.3})",
            late["elapsed_ms"].as_f64(),
            late["partial"].as_bool()
        );

        // (4) a budget crossed while a heavy pattern is being built: a checkpoint stops it early.
        let cold = LiveAppBackend::new();
        let heavy_source = "let plate = box(dx = 260.0mm, dy = 160.0mm, dz = 20.0mm)\n\
             \x20   |> linear_pattern(count_x = 12, count_y = 4, spacing_x = 20.0mm, spacing_y = 30.0mm,\n\
             \x20                     hole_diam = 5.0mm, origin = [20mm, 25mm, -1mm], depth = 22mm);";
        let (tight_status, _, tight_body) = cold.dispatch_http(
            "POST",
            "/api/evaluate",
            &serde_json::to_vec(&json!({ "source_code": heavy_source, "budget_ms": 1 })).unwrap(),
        );
        let tight: Value = serde_json::from_slice(&tight_body).expect("evaluate must answer JSON");
        assert_eq!(
            tight_status, 422,
            "the 48-hole pattern must be stopped by a checkpoint, not run to completion: {tight}"
        );
        assert_eq!(tight["budget_exceeded"].as_bool(), Some(true), "{tight}");
        assert!(
            tight.to_string().contains("request budget exceeded"),
            "the stop must name the budget: {tight}"
        );
        println!(
            "WP-18.4 budget: 422 for budget_ms=1 on a 48-hole pattern (elapsed_ms={:?})",
            tight["elapsed_ms"].as_f64()
        );
    }

    /// WP-18.4 / S09: a degraded step must be visible without digging into the snapshot array.
    #[test]
    fn test_evaluate_reports_degradation_at_the_top_level() {
        // A clean evaluation states "not degraded" positively.
        let backend = LiveAppBackend::new();
        let (status, _, body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(json!({})));
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        let clean: Value = serde_json::from_slice(&body).expect("evaluate must answer JSON");
        assert_eq!(
            clean["degraded"].as_bool(),
            Some(false),
            "a clean evaluation must say so positively: {clean}"
        );
        assert_eq!(clean["warning_count"].as_u64(), Some(0), "{clean}");
        assert_eq!(clean["warnings"].as_array().map(|w| w.len()), Some(0), "{clean}");

        // The summary itself: a partially feasible fillet's snapshot carries both faces of the
        // truth, and both must reach the top level *with the measured values*.
        let mut snapshot: aether_contracts::ConstructiveStepSnapshot = {
            let server = backend.mcp.lock().unwrap();
            server
                .state
                .snapshots
                .last()
                .expect("the seed evaluation must have snapshots")
                .clone()
        };
        snapshot.feature_name = "fillet".to_string();
        snapshot.healing_warning = Some(aether_contracts::SelfHealingWarningContract {
            feature_name: "fillet".to_string(),
            requested_value_mm: 20.0,
            fallback_value_mm: 9.8,
            reason: "degraded selection: 1 of 2 selected edges was skipped".to_string(),
            offending_edge_ids: vec![7],
            suggested_code_patch: "fillet(radius = 9.8mm)".to_string(),
        });
        let summary = snapshot_honesty_summary(&[snapshot]);
        assert!(summary.degraded, "a warning-carrying step is a degraded evaluation");
        assert_eq!(summary.warnings.len(), 1, "one degraded step -> one warning entry");
        let entry = &summary.warnings[0];
        assert_eq!(entry["feature_name"].as_str(), Some("fillet"));
        assert_eq!(
            entry["degraded"].as_bool(),
            Some(false),
            "the snapshot honesty field was absent"
        );
        assert_eq!(
            entry["healing_warning"]["requested_value_mm"].as_f64(),
            Some(20.0),
            "the warning must travel verbatim: {entry}"
        );
        println!("WP-18.4 S09 summary: {entry}");
    }

    #[test]
    fn test_snapshot_binary_endpoint_rejects_invalid_and_out_of_range_indices() {
        let backend = LiveAppBackend::new();
        let (seed_status, _, seed_body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(json!({})));
        assert_eq!(
            seed_status,
            200,
            "seed evaluation failed: {}",
            String::from_utf8_lossy(&seed_body)
        );
        assert_eq!(
            backend.mcp.lock().unwrap().state.snapshots.len(),
            2,
            "expected the two-step source to yield two constructive snapshots"
        );

        // A real index still streams the zero-copy packet with the "AETH" magic.
        let (ok_status, ok_ct, ok_body) = backend.dispatch_http("GET", "/api/snapshot/0/binary", b"");
        assert_eq!(ok_status, 200);
        assert_eq!(ok_ct, "application/octet-stream");
        assert!(ok_body.len() >= 64, "binary packet must include the 64-byte header");
        let magic = u32::from_le_bytes(ok_body[0..4].try_into().unwrap());
        assert_eq!(magic, 0x41455448, "packet must start with the AETH magic");
        println!(
            "T11.1a GET /api/snapshot/0/binary -> {ok_status} ({ok_ct}, {} bytes, magic=0x{magic:08x})",
            ok_body.len()
        );

        // Non-numeric, negative and out-of-range indices must 404 instead of being
        // coerced to step 0 (which silently served the wrong geometry).
        for bad_index in ["abc", "-1", "9999"] {
            let path = format!("/api/snapshot/{}/binary", bad_index);
            let (status, content_type, body) = backend.dispatch_http("GET", &path, b"");
            println!(
                "T11.1a GET {path} -> {status} ({content_type}) {}",
                String::from_utf8_lossy(&body)
            );
            assert_eq!(status, 404, "{path} must not serve a snapshot");
            assert_eq!(content_type, "application/json", "{path} must return a JSON error");
            let error: Value =
                serde_json::from_slice(&body).unwrap_or_else(|e| panic!("{path} returned a non-JSON body: {e}"));
            assert_eq!(error["error"].as_str(), Some("Snapshot not found"), "{path}: {error}");
        }
    }

    #[test]
    fn test_evaluate_include_mesh_false_strips_mesh_payload_but_keeps_metadata() {
        let backend = LiveAppBackend::new();

        let (full_status, _, full_body) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body(json!({})));
        assert_eq!(
            full_status,
            200,
            "default evaluate failed: {}",
            String::from_utf8_lossy(&full_body)
        );

        let (light_status, _, light_body) = backend.dispatch_http(
            "POST",
            "/api/evaluate",
            &evaluate_body(json!({ "include_mesh": false })),
        );
        assert_eq!(
            light_status,
            200,
            "include_mesh=false evaluate failed: {}",
            String::from_utf8_lossy(&light_body)
        );

        let full_json: Value = serde_json::from_slice(&full_body).unwrap();
        let light_json: Value = serde_json::from_slice(&light_body).unwrap();
        let full_snapshots = full_json["snapshots"].as_array().expect("snapshots array");
        let light_snapshots = light_json["snapshots"].as_array().expect("snapshots array");
        assert_eq!(full_snapshots.len(), 2, "two-step source must yield two snapshots");
        assert_eq!(
            light_snapshots.len(),
            full_snapshots.len(),
            "snapshot count must not change"
        );

        // The default stays mesh-bearing: no caller changes behaviour.
        assert!(
            !full_snapshots[0]["main_solid_mesh"]["positions"]
                .as_array()
                .expect("positions array")
                .is_empty(),
            "default /api/evaluate must still ship the heavy mesh"
        );

        for (full, light) in full_snapshots.iter().zip(light_snapshots) {
            // Metadata survives verbatim.
            assert_eq!(light["step_index"], full["step_index"]);
            assert_eq!(light["feature_name"], full["feature_name"]);
            assert_eq!(light["volume_after_mm3"], full["volume_after_mm3"]);
            assert_eq!(light["volume_before_mm3"], full["volume_before_mm3"]);
            assert_eq!(light["is_watertight"], full["is_watertight"]);

            // Every heavy array is emptied on the main solid.
            for key in ["main_solid_mesh"] {
                for array in [
                    "positions",
                    "normals",
                    "dist_to_intersection",
                    "indices",
                    "triangle_face_ids",
                    "edge_polylines",
                ] {
                    let light_len = light[key][array]
                        .as_array()
                        .unwrap_or_else(|| panic!("light {key}.{array} must still be an array"))
                        .len();
                    assert_eq!(light_len, 0, "light {key}.{array} must be emptied");
                    let full_len = full[key][array].as_array().map(|a| a.len()).unwrap_or(0);
                    assert!(full_len > 0, "full {key}.{array} must carry the source arrays");
                }
            }

            // The ghost tool mesh keeps its metadata slot but loses the arrays too.
            if !light["ghost_tool_mesh"].is_null() {
                for array in [
                    "positions",
                    "normals",
                    "dist_to_intersection",
                    "indices",
                    "triangle_face_ids",
                    "edge_polylines",
                ] {
                    let light_len = light["ghost_tool_mesh"][array]
                        .as_array()
                        .unwrap_or_else(|| panic!("light ghost_tool_mesh.{array} must still be an array"))
                        .len();
                    assert_eq!(light_len, 0, "light ghost_tool_mesh.{array} must be emptied");
                }
            }
        }

        // Payload size: the heavy tessellation arrays dominate, so dropping them must
        // remove the overwhelming majority of the JSON. Measured for this source:
        // ~169 kB (default) -> ~31 kB (lightweight), i.e. 5.5x smaller.
        //
        // A full 10x is *not* reachable for real geometry while the contract keeps
        // face/edge metadata: the retained `faces`/`edges` arrays alone are ~31 kB here
        // (the drilled bore alone contributes 106 edges), so `full = mesh + metadata`
        // caps the ratio at `1 + mesh/metadata`. Heavy multi-hole patterns do cross 10x
        // (24-hole circular pattern: 6.83 MB -> 0.68 MB = 10.0x) but take minutes of
        // exact-BREP boolean time, which is not acceptable in a unit test.
        println!(
            "T11.1a evaluate payload: include_mesh=true {} bytes, include_mesh=false {} bytes ({:.2}x smaller)",
            full_body.len(),
            light_body.len(),
            full_body.len() as f64 / light_body.len() as f64
        );
        assert!(
            full_body.len() >= 5 * light_body.len(),
            "include_mesh=false must shrink the payload by a large factor, got {} -> {} bytes",
            full_body.len(),
            light_body.len()
        );
        assert!(
            light_body.len() < full_body.len() / 2,
            "lightweight payload must be at most half of the default payload"
        );
    }

    #[test]
    fn test_invalid_json_returns_400_and_cors_restricts_origins() {
        let backend = LiveAppBackend::new();
        let (st_bad, _, body_bad) = backend.dispatch_http("POST", "/api/evaluate", b"{truncated");
        assert_eq!(st_bad, 400);
        assert!(String::from_utf8_lossy(&body_bad).contains("Invalid JSON"));

        let (st_missing, _, _) = backend.dispatch_http("POST", "/api/evaluate", b"{}");
        assert_eq!(st_missing, 400);

        let (st_mcp_bad, _, _) = backend.dispatch_http("POST", "/api/mcp", b"not-json");
        assert_eq!(st_mcp_bad, 400);

        assert!(is_allowed_local_origin("http://localhost:5173"));
        assert!(is_allowed_local_origin("http://127.0.0.1:7878"));
        assert!(!is_allowed_local_origin("https://evil.example"));
        assert!(!format_cors_headers(Some("https://evil.example")).contains("Access-Control-Allow-Origin"));
        assert!(!format_cors_headers(None).contains("*"));
    }

    #[test]
    fn test_fragmented_large_content_length_body_not_truncated() {
        struct ChunkedReader<'a> {
            data: &'a [u8],
            pos: usize,
            max_chunk: usize,
        }
        impl<'a> Read for ChunkedReader<'a> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.pos >= self.data.len() {
                    return Ok(0);
                }
                let take = (self.data.len() - self.pos).min(buf.len()).min(self.max_chunk);
                buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                self.pos += take;
                Ok(take)
            }
        }

        let pad = " ".repeat(80_000);
        let payload = serde_json::json!({
            "source_code": format!("{}let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);", pad)
        })
        .to_string();
        let raw_req = format!(
            "POST /api/evaluate HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://localhost:5173\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            payload.len(),
            payload
        );
        let mut reader = ChunkedReader {
            data: raw_req.as_bytes(),
            pos: 0,
            max_chunk: 512,
        };
        let (method, path, origin, body) = read_http_request(&mut reader).unwrap();
        assert_eq!(method, "POST");
        assert_eq!(path, "/api/evaluate");
        assert_eq!(origin.as_deref(), Some("http://localhost:5173"));
        assert_eq!(body.len(), payload.len());

        let backend = LiveAppBackend::new();
        let (status, _, resp_body) = backend.dispatch_http(&method, &path, &body);
        assert_eq!(status, 200);
        assert!(String::from_utf8_lossy(&resp_body).contains("\"snapshots\":[{"));
        let cors = format_cors_headers(origin.as_deref());
        assert!(cors.contains("Access-Control-Allow-Origin: http://localhost:5173"));
    }

    // ------------------------------------------------------------------
    // T11.3 spatial-anchor channel: viewport -> HTTP -> MCP workspace state
    // ------------------------------------------------------------------

    /// One complete `SpatialAnchorContract` exactly as the workbench viewport sends it.
    fn anchor_json(anchor_id: &str, target_feature_name: &str) -> Value {
        json!({
            "anchor_id": anchor_id,
            "target_feature_name": target_feature_name,
            "picked_face_ids": [7],
            "picked_edge_ids": [],
            "brush_stroke_world_pts": [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
            "local_normal": [0.0, 0.0, 1.0],
            "inferred_semantic_selector": "faces(normal ~ +Z && from_feature(\"main_servo_bore\"))",
            "user_prompt_note": "3D Laser Brush Selection"
        })
    }

    fn anchor_body(anchor_id: &str) -> Vec<u8> {
        json_body_of(&anchor_json(anchor_id, "main_servo_bore"))
    }

    fn json_body_of(payload: &Value) -> Vec<u8> {
        serde_json::to_vec(payload).unwrap()
    }

    #[test]
    fn test_anchor_channel_post_get_round_trip_feeds_the_mcp_tool() {
        let backend = LiveAppBackend::new();

        // Negative control first: with no POSTed anchor the HTTP surface must report an
        // honest empty list (not a 404 and not a fabricated entry).
        let (empty_status, empty_ct, empty_body) = backend.dispatch_http("GET", "/api/anchors", b"");
        assert_eq!(empty_status, 200, "GET /api/anchors on an empty workspace");
        assert_eq!(empty_ct, "application/json");
        let empty: Value = serde_json::from_slice(&empty_body).expect("GET /api/anchors must return JSON");
        assert_eq!(empty["count"], 0);
        assert_eq!(empty["anchors"].as_array().map(Vec::len), Some(0));

        // POST the viewport anchor.
        let (post_status, post_ct, post_body) =
            backend.dispatch_http("POST", "/api/anchors", &anchor_body("@SpatialAnchor_01"));
        assert_eq!(
            post_status,
            201,
            "POST /api/anchors must create the anchor: {}",
            String::from_utf8_lossy(&post_body)
        );
        assert_eq!(post_ct, "application/json");
        let stored: Value = serde_json::from_slice(&post_body).expect("POST must echo JSON");
        assert_eq!(stored["count"], 1);
        assert_eq!(stored["anchor"]["anchor_id"], "@SpatialAnchor_01");
        assert_eq!(stored["anchor"]["target_feature_name"], "main_servo_bore");
        assert_eq!(stored["anchor"]["picked_face_ids"], json!([7]));
        println!(
            "T11.3 POST /api/anchors -> {post_status} {}",
            String::from_utf8_lossy(&post_body)
        );

        // GET returns exactly what was stored.
        let (get_status, _, get_body) = backend.dispatch_http("GET", "/api/anchors", b"");
        assert_eq!(get_status, 200);
        let listed: Value = serde_json::from_slice(&get_body).expect("GET must return JSON");
        assert_eq!(listed["count"], 1);
        assert_eq!(listed["anchors"].as_array().map(Vec::len), Some(1));
        assert_eq!(listed["anchors"][0]["anchor_id"], "@SpatialAnchor_01");
        assert_eq!(
            listed["anchors"][0]["inferred_semantic_selector"],
            "faces(normal ~ +Z && from_feature(\"main_servo_bore\"))"
        );

        // Same canonical store, second consumer: the MCP tool must now be supported and
        // must return the POSTed anchor. This fails if the HTTP channel writes anywhere else.
        let mcp = backend
            .mcp
            .lock()
            .unwrap()
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 11,
                "method": "tools/call",
                "params": { "name": "aether_get_spatial_anchors", "arguments": {} }
            }))
            .expect("tools/call must answer");
        let result = &mcp["result"];
        assert_eq!(
            result["supported"], true,
            "a POSTed anchor must make aether_get_spatial_anchors supported: {result}"
        );
        assert_eq!(result["status"], "ok");
        assert_eq!(
            result["source"], "workspace",
            "anchors must come from the workspace store"
        );
        assert_eq!(result["anchor_count"], 1);
        assert_eq!(result["anchors"][0]["anchor_id"], "@SpatialAnchor_01");
        assert_eq!(result["anchors"][0]["picked_face_ids"], json!([7]));
        println!(
            "T11.3 aether_get_spatial_anchors after POST -> supported={} anchor_count={}",
            result["supported"], result["anchor_count"]
        );
    }

    #[test]
    fn test_anchor_channel_rejects_malformed_bodies_with_400_and_appends_nothing() {
        let backend = LiveAppBackend::new();
        let base = anchor_json("@SpatialAnchor_01", "main_servo_bore");
        let without = |key: &str| {
            let mut value = base.clone();
            value.as_object_mut().unwrap().remove(key);
            value
        };
        let mutate = |key: &str, replacement: Value| {
            let mut value = base.clone();
            value[key] = replacement;
            value
        };

        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("truncated JSON", b"{truncated".to_vec()),
            ("non-object JSON", b"[]".to_vec()),
            ("missing anchor_id", json_body_of(&without("anchor_id"))),
            ("empty anchor_id", json_body_of(&mutate("anchor_id", json!("")))),
            (
                "missing target_feature_name",
                json_body_of(&without("target_feature_name")),
            ),
            (
                "blank target_feature_name",
                json_body_of(&mutate("target_feature_name", json!("   "))),
            ),
            ("missing picked_face_ids", json_body_of(&without("picked_face_ids"))),
            (
                "non-array picked_edge_ids",
                json_body_of(&mutate("picked_edge_ids", json!("none"))),
            ),
            (
                "non-numeric face id",
                json_body_of(&mutate("picked_face_ids", json!(["seven"]))),
            ),
            (
                "missing brush_stroke_world_pts",
                json_body_of(&without("brush_stroke_world_pts")),
            ),
            ("missing local_normal", json_body_of(&without("local_normal"))),
        ];

        for (label, body) in cases {
            let (status, content_type, response) = backend.dispatch_http("POST", "/api/anchors", &body);
            assert_eq!(
                status,
                400,
                "{label} must be a 400 client error: {}",
                String::from_utf8_lossy(&response)
            );
            assert_eq!(content_type, "application/json", "{label}");
            let error: Value =
                serde_json::from_slice(&response).unwrap_or_else(|e| panic!("{label} returned non-JSON: {e}"));
            assert!(
                error["error"].as_str().map(|e| !e.is_empty()) == Some(true),
                "{label} must explain the rejection: {error}"
            );
        }

        // Rejected requests must not have grown the canonical store.
        assert!(
            backend.mcp.lock().unwrap().state.spatial_anchors.is_empty(),
            "malformed bodies must never be appended"
        );
    }

    #[test]
    fn test_anchor_channel_duplicate_id_returns_409_and_never_overwrites() {
        let backend = LiveAppBackend::new();
        let (first_status, _, first_body) =
            backend.dispatch_http("POST", "/api/anchors", &anchor_body("@SpatialAnchor_01"));
        assert_eq!(first_status, 201, "{}", String::from_utf8_lossy(&first_body));

        // Same identity, different payload: a conflict, and the stored anchor stays intact.
        let conflicting = anchor_json("@SpatialAnchor_01", "IMPOSTOR_FEATURE");
        let (status, content_type, body) = backend.dispatch_http("POST", "/api/anchors", &json_body_of(&conflicting));
        assert_eq!(
            status,
            409,
            "a duplicate anchor_id must be a conflict, not a silent overwrite: {}",
            String::from_utf8_lossy(&body)
        );
        assert_eq!(content_type, "application/json");
        let error: Value = serde_json::from_slice(&body).expect("409 must carry JSON");
        assert!(
            error["error"].as_str().map(|e| e.contains("@SpatialAnchor_01")) == Some(true),
            "409 must name the conflicting anchor: {error}"
        );

        let state = backend.mcp.lock().unwrap();
        assert_eq!(state.state.spatial_anchors.len(), 1, "duplicate must not append");
        assert_eq!(
            state.state.spatial_anchors[0].target_feature_name, "main_servo_bore",
            "the original anchor must not be overwritten"
        );
    }

    #[test]
    fn test_anchor_channel_delete_removes_one_and_404s_when_absent() {
        let backend = LiveAppBackend::new();
        assert_eq!(
            backend
                .dispatch_http("POST", "/api/anchors", &anchor_body("@SpatialAnchor_01"))
                .0,
            201
        );
        assert_eq!(
            backend
                .dispatch_http("POST", "/api/anchors", &anchor_body("@SpatialAnchor_02"))
                .0,
            201
        );

        let (status, content_type, body) = backend.dispatch_http("DELETE", "/api/anchors/@SpatialAnchor_01", b"");
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        assert_eq!(content_type, "application/json");
        let deleted: Value = serde_json::from_slice(&body).expect("DELETE must return JSON");
        assert_eq!(deleted["deleted"], "@SpatialAnchor_01");
        assert_eq!(deleted["count"], 1);

        // The UI encodes the id with encodeURIComponent: %40 must decode back to '@'.
        let (encoded_status, _, encoded_body) =
            backend.dispatch_http("DELETE", "/api/anchors/%40SpatialAnchor_02", b"");
        assert_eq!(encoded_status, 200, "{}", String::from_utf8_lossy(&encoded_body));
        assert_eq!(backend.mcp.lock().unwrap().state.spatial_anchors.len(), 0);

        // Deleting again is a 404: the channel must not pretend it deleted something.
        for path in ["/api/anchors/@SpatialAnchor_01", "/api/anchors/"] {
            let (missing_status, missing_ct, missing_body) = backend.dispatch_http("DELETE", path, b"");
            assert_eq!(missing_status, 404, "DELETE {path}");
            assert_eq!(missing_ct, "application/json");
            let error: Value = serde_json::from_slice(&missing_body).expect("404 must return JSON");
            assert_eq!(error["error"], "Anchor not found", "DELETE {path}");
        }

        // The MCP consumer sees the deletion; an empty list is honest, not a stale success.
        let mcp = backend
            .mcp
            .lock()
            .unwrap()
            .handle_jsonrpc_request(&json!({
                "jsonrpc": "2.0",
                "id": 12,
                "method": "tools/call",
                "params": { "name": "aether_get_spatial_anchors", "arguments": {} }
            }))
            .expect("tools/call must answer");
        assert_eq!(mcp["result"]["supported"], true);
        assert_eq!(mcp["result"]["anchor_count"], 0);

        // Unknown routes stay 404 rather than being swallowed by the anchor prefix.
        assert_eq!(backend.dispatch_http("DELETE", "/api/not-anchors", b"").0, 404);
    }

    /// WP-I10 / M10: `POST /api/scan` is the HTTP face of `aether_parameter_sweep`. One model,
    /// three design-table rows, closed-form box volume per row; a bad row is HTTP 200 with its own
    /// `ok: false` + reason (the batch ran), while a request that cannot be honoured is a 4xx.
    const SCAN_MODEL: &str = "@param(group = \"Body\", min = 10mm, max = 200mm)\n\
param w = 100.0mm;\n\
@param(group = \"Body\", min = 10mm, max = 200mm)\n\
param h = 50.0mm;\n\
let plate = box(dx = w, dy = 80.0mm, dz = h);";

    #[test]
    fn test_api_scan_returns_per_configuration_summaries() {
        let backend = LiveAppBackend::new();
        let body = serde_json::to_vec(&json!({
            "source_code": SCAN_MODEL,
            "density_kg_m3": 7850.0,
            "table": [
                {"w": 10.0, "h": 20.0},
                {"w": 20.0, "h": 40.0},
                {"w": 5.0, "h": 20.0},
            ],
        }))
        .unwrap();
        let (status, content_type, response) = backend.dispatch_http("POST", "/api/scan", &body);
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&response));
        assert_eq!(content_type, "application/json");
        let payload: Value = serde_json::from_slice(&response).expect("scan must return JSON");
        assert_eq!(payload["tool"], "aether_parameter_sweep");
        assert_eq!(payload["supported"], true);
        assert_eq!(payload["config_count"], 3);
        assert_eq!(payload["ok_count"], 2, "{}", payload);
        assert_eq!(payload["error_count"], 1, "{}", payload);
        assert_eq!(payload["mesh_included"], false, "a sweep must not ship tessellations");
        assert!(
            payload.get("content").is_none(),
            "the HTTP channel must not ship the MCP text envelope: {}",
            payload
        );

        let configs = payload["configs"].as_array().expect("configs");
        assert_eq!(configs.len(), 3);
        for (index, (w, h)) in [(10.0f64, 20.0f64), (20.0, 40.0)].iter().enumerate() {
            assert_eq!(configs[index]["ok"], true, "row {index}: {}", configs[index]);
            let expected = w * 80.0 * h;
            let volume = configs[index]["volume_mm3"].as_f64().expect("volume");
            assert!(
                (volume - expected).abs() / expected <= 1e-9,
                "row {index}: volume {volume} vs closed form {expected}"
            );
        }
        assert_eq!(
            configs[2]["ok"], false,
            "the below-min row must be an error: {}",
            configs[2]
        );
        assert!(
            configs[2]["error"].as_str().unwrap_or("").contains("'w'"),
            "the row error must name the parameter: {}",
            configs[2]
        );

        // The workspace state is untouched by a sweep: no source, no snapshots, no final handle.
        let state = backend.mcp.lock().unwrap();
        assert!(
            state.state.source_code.is_empty(),
            "a sweep must not load the source into the workspace"
        );
        assert!(
            state.state.snapshots.is_empty(),
            "a sweep must not leave snapshots in the workspace"
        );
        assert_eq!(state.state.last_final_handle, None);
    }

    #[test]
    fn test_api_scan_rejects_requests_it_cannot_honour() {
        let backend = LiveAppBackend::new();

        // Malformed JSON body.
        let (bad_json, bad_ct, bad_json_body) = backend.dispatch_http("POST", "/api/scan", b"{truncated");
        assert_eq!(bad_json, 400);
        assert_eq!(bad_ct, "application/json");
        let error: Value = serde_json::from_slice(&bad_json_body).expect("400 must return JSON");
        assert!(
            error["error"].as_str().unwrap_or("").contains("Invalid JSON"),
            "{}",
            error
        );

        // Non-object body.
        assert_eq!(backend.dispatch_http("POST", "/api/scan", b"[]").0, 400);

        // No model: an honest 400 (unsupported refusal), not an empty successful scan.
        let (no_model, _, no_model_body) =
            backend.dispatch_http("POST", "/api/scan", &json_body_of(&json!({"table": [{"w": 10.0}]})));
        assert_eq!(no_model, 400);
        let error: Value = serde_json::from_slice(&no_model_body).expect("400 must return JSON");
        assert!(!error["error"].as_str().unwrap_or("").is_empty(), "{}", error);

        // Empty table is a pre-sweep defect, not HTTP 200 with zero configurations.
        let (empty, _, empty_body) = backend.dispatch_http(
            "POST",
            "/api/scan",
            &json_body_of(&json!({"source_code": SCAN_MODEL, "table": []})),
        );
        assert_eq!(empty, 400);
        let error: Value = serde_json::from_slice(&empty_body).expect("400 must return JSON");
        assert!(error["error"].as_str().unwrap_or("").contains("empty"), "{}", error);

        // Unknown parameter name is a table-definition defect -> whole-call 400.
        let (unknown, _, unknown_body) = backend.dispatch_http(
            "POST",
            "/api/scan",
            &json_body_of(&json!({"source_code": SCAN_MODEL, "table": [{"bogus": 1.0}]})),
        );
        assert_eq!(unknown, 400);
        let error: Value = serde_json::from_slice(&unknown_body).expect("400 must return JSON");
        assert!(error["error"].as_str().unwrap_or("").contains("bogus"), "{}", error);
    }
}
