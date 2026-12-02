use aether_mcp::server::AetherMcpServer;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use crate::commands::{pack_snapshot_to_binary_buffer, strip_snapshot_mesh_arrays};

pub struct LiveAppBackend {
    pub mcp: Arc<Mutex<AetherMcpServer>>,
}

impl Default for LiveAppBackend {
    fn default() -> Self {
        Self {
            mcp: Arc::new(Mutex::new(AetherMcpServer::new())),
        }
    }
}

impl LiveAppBackend {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handle an HTTP request in-memory (testable without opening a socket) and return `(status, content_type, body)`.
    pub fn dispatch_http(&self, method: &str, path: &str, body: &[u8]) -> (u16, &'static str, Vec<u8>) {
        if method == "OPTIONS" {
            return (204, "text/plain", Vec::new());
        }

        let mut srv = self.mcp.lock().unwrap();
        match (method, path) {
            ("GET", "/api/health") => {
                let payload = json!({ "status": "ok", "kernel": "AETHER-KERNEL-L6" });
                (200, "application/json", serde_json::to_vec(&payload).unwrap())
            }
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
                // Default `true`: every existing caller keeps receiving the full mesh.
                // `false` drops the heavy tessellation arrays (the client then pulls
                // each step from `/api/snapshot/:i/binary` on demand).
                let include_mesh = req_json.get("include_mesh").and_then(Value::as_bool).unwrap_or(true);
                let resp = srv.handle_jsonrpc_request(&json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "tools/call",
                    "params": {
                        "name": "aether_apply_code_patch",
                        "arguments": { "source_code": source }
                    }
                }));
                let params = srv
                    .handle_jsonrpc_request(&json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "tools/call",
                        "params": { "name": "aether_inspect_ast_and_params", "arguments": {} }
                    }))
                    .and_then(|v| v["result"]["params"].as_array().cloned())
                    .unwrap_or_default();

                let lightweight = if include_mesh {
                    None
                } else {
                    let mut snapshots = srv.state.snapshots.clone();
                    strip_snapshot_mesh_arrays(&mut snapshots);
                    Some(snapshots)
                };
                let out = match lightweight {
                    Some(snapshots) => json!({
                        "snapshots": snapshots,
                        "parameters": params,
                        "evaluation": resp
                    }),
                    None => json!({
                        "snapshots": srv.state.snapshots,
                        "parameters": params,
                        "evaluation": resp
                    }),
                };
                (200, "application/json", serde_json::to_vec(&out).unwrap())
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
                let bundle = &resp["result"]["bundle"];
                let (ct, data) = match kind {
                    "stp" | "step" => ("text/plain", bundle["stp"].as_str().unwrap_or("").as_bytes().to_vec()),
                    "igs" | "iges" => ("text/plain", bundle["igs"].as_str().unwrap_or("").as_bytes().to_vec()),
                    "dxf" => (
                        "text/plain",
                        bundle["sheetmetal_dxf"].as_str().unwrap_or("").as_bytes().to_vec(),
                    ),
                    "hlr_dxf" => (
                        "text/plain",
                        bundle["hlr_dxf"].as_str().unwrap_or("").as_bytes().to_vec(),
                    ),
                    "hlr_svg" => (
                        "image/svg+xml",
                        bundle["hlr_svg"].as_str().unwrap_or("").as_bytes().to_vec(),
                    ),
                    "stl" => ("text/plain", bundle["stl"].as_str().unwrap_or("").as_bytes().to_vec()),
                    _ => return (400, "application/json", b"{\"error\":\"Unknown export kind\"}".to_vec()),
                };
                (200, ct, data)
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
                (200, "application/json", serde_json::to_vec(&resp).unwrap())
            }
            _ => (404, "application/json", b"{\"error\":\"Not found\"}".to_vec()),
        }
    }

    pub fn serve_blocking(self, addr: &str) -> std::io::Result<()> {
        let listener = TcpListener::bind(addr)?;
        println!("AETHER-CAD Live Kernel Server listening on http://{}", addr);
        let shared = Arc::new(self);
        for stream in listener.incoming().flatten() {
            let backend = Arc::clone(&shared);
            std::thread::spawn(move || handle_tcp_connection(stream, backend));
        }
        Ok(())
    }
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

fn read_http_request<R: Read>(
    stream: &mut R,
) -> Result<(String, String, Option<String>, Vec<u8>), (u16, &'static str)> {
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

    Ok((method, path, origin, body))
}

fn format_cors_headers(origin: Option<&str>) -> String {
    match origin {
        Some(orig) if is_allowed_local_origin(orig) => format!(
            "Access-Control-Allow-Origin: {}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\n",
            orig
        ),
        _ => "Vary: Origin\r\n".to_string(),
    }
}

fn handle_tcp_connection(mut stream: TcpStream, backend: Arc<LiveAppBackend>) {
    let (status, ct, resp_body, origin) = match read_http_request(&mut stream) {
        Ok((method, path, origin, body_bytes)) => {
            let (st, ct, body) = backend.dispatch_http(&method, &path, &body_bytes);
            (st, ct, body, origin)
        }
        Err((st, msg)) => (st, "application/json", msg.as_bytes().to_vec(), None),
    };
    let status_text = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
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
    let _ = stream.write_all(&resp_body);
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
}
