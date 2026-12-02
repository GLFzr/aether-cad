use aether_mcp::server::AetherMcpServer;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use crate::commands::pack_snapshot_to_binary_buffer;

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

                let out = json!({
                    "snapshots": srv.state.snapshots,
                    "parameters": params,
                    "evaluation": resp
                });
                (200, "application/json", serde_json::to_vec(&out).unwrap())
            }
            ("GET", p) if p.starts_with("/api/snapshot/") && p.ends_with("/binary") => {
                let idx_str = p.trim_start_matches("/api/snapshot/").trim_end_matches("/binary");
                let idx = idx_str.parse::<usize>().unwrap_or(0);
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
