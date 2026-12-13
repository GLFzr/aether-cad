//! WP-19.1 — the real-time control bus: `SessionHub`, SSE, UI command/ack, unified undo/redo,
//! `aether --live`, `aether edit`, `aether ui`.
//!
//! Product criteria (`docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md`, WP-19.1):
//!
//! * `GET /api/session/events` is a real `text/event-stream` that pushes `doc_updated`,
//!   `snapshot_ready`, `ui_command` (with a `cmd_id`) and `job_progress`;
//! * `POST /api/ui/command` blocks for a **real** `POST /api/ui/ack` from the GUI client and the
//!   ack's reported UI mirror lands in `GET /api/ui/state`;
//! * a CLI `edit` (through `POST /api/edit`) can be undone by `ui undo` — both go through the same
//!   Rust transaction stack;
//! * `POST /api/sketch/solve` answers in **< 10 ms**;
//! * `/api/health` stays **< 5 ms** while a job is queued;
//! * `aether --live eval` is a *different process* that reaches the running session hub, and the
//!   running hub's SSE stream carries the resulting event.
//!
//! Everything here talks to the product entries the workbench webview talks to: raw loopback HTTP
//! against `LiveAppBackend::serve_blocking`, and the packaged `aether-app` binary for the CLI side.
//! No private helper is called, and every assertion reads real bytes off a socket (SSE frames and
//! ack receipts) instead of "the function returned Ok".
//!
//! ## Proven-red
//!
//! On the WP-19.1 baseline (`master @ d31ecfe`) every probe in this file is red for the same two
//! reasons the plan names: `server.rs` has no SSE/UI control route (each `dispatch_http` probe
//! below answers `404 {"error":"Not found"}`), and `aether eval` is a fresh process that cannot see
//! a running `serve` at all. `docs/evidence/waves/WP-19.1/proven_red.json` records the run.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/// A two-step constructive program: `step 0` is the base box, `step 1` is the drilled bore.
/// `edit delete-feature 1` therefore has exactly one step to remove, and `ui undo` has exactly one
/// source string to restore.
const TWO_STEP_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)\n    \
     |> drill_hole(center = [10.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm);";

/// The same program with the bore removed — what `edit delete-feature 1` must produce.
const ONE_STEP_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);";

fn body_json(value: Value) -> Vec<u8> {
    serde_json::to_vec(&value).expect("serialise the request body")
}

fn body_text(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap_or_else(|error| {
        panic!(
            "response body must be JSON ({error}); body={}",
            String::from_utf8_lossy(bytes)
        )
    })
}

/// A scratch directory that removes itself (same shape as `tests/support/mod.rs`, inlined so this
/// suite has no cross-file coupling).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("{}-{}-{}-{}", tag, std::process::id(), nanos, seq));
        std::fs::create_dir_all(&path).expect("create the scratch directory");
        Self(path)
    }

    /// The session-discovery file this test points the hub and the CLI at.
    ///
    /// `AETHER_SESSION_FILE` is the documented override for `~/.aether/sessions/active.json`; tests
    /// use it so a developer's real desktop session is never touched.
    fn session_file(&self) -> PathBuf {
        self.0.join("active.json")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Serialises the tests in this file.
///
/// `AETHER_SESSION_FILE` is process-global (that is what makes it a usable override for the CLI), and
/// two hubs with different discovery paths cannot coexist in one process without racing on it. The
/// suite is also the only place in the project that starts several servers, so it keeps that
/// property local: every test holds this guard for its whole body, which makes the run order
/// irrelevant instead of relying on the harness being told `--test-threads=1`.
fn env_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A free loopback port: bind ephemeral, read the assigned port, release it.
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind an ephemeral port");
    let port = listener.local_addr().expect("local_addr").port();
    drop(listener);
    port
}

/// Poll `127.0.0.1:<port>` until the accept loop answers, or fail with a real message.
fn wait_for_port(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the hub never started listening on 127.0.0.1:{port}");
}

/// Read one whole HTTP/1.1 response (status, headers, body) from a connection.
fn read_response(stream: &mut TcpStream) -> (u16, String, Vec<u8>) {
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .expect("set the read timeout");
    let mut raw: Vec<u8> = Vec::with_capacity(8192);
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        let read = stream.read(&mut chunk).expect("read the response head");
        assert!(read > 0, "the connection closed before the response head arrived");
        raw.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&raw[..head_end]).to_string();
    let status: u16 = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_else(|| panic!("unparsable status line: {head}"));
    let content_length = head
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);
    let mut body = raw[head_end + 4..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk).expect("read the response body");
        assert!(read > 0, "the connection closed before the body was complete");
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(content_length);
    (status, head, body)
}

/// One raw loopback request. `headers` carries the `X-Aether-Token` when the route needs it.
fn request(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> (u16, String, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to the hub");
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    head.push_str("Content-Type: application/json\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).expect("write the request head");
    if !body.is_empty() {
        stream.write_all(body).expect("write the request body");
    }
    stream.flush().expect("flush the request");
    read_response(&mut stream)
}

/// Wait for the session record to appear.
///
/// The listener is connectable from `TcpListener::bind`, which happens **before** the record is
/// written (bind → publish → accept), so a test that connected and immediately read the file would
/// race the writer. The wait is on the file, not on the socket, so it cannot pass early.
fn wait_for_session_file(path: &Path) -> Value {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if path.exists() {
            return read_session_file(path);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    read_session_file(path)
}

/// The session-discovery record the hub publishes.
fn read_session_file(path: &Path) -> Value {
    let raw = std::fs::read_to_string(path).unwrap_or_else(|error| {
        panic!(
            "the session hub must publish its discovery record at {} ({error}); \
             `aether --live` has nothing to discover otherwise",
            path.display()
        )
    });
    serde_json::from_str(&raw).unwrap_or_else(|error| panic!("{} must be JSON ({error}): {raw}", path.display()))
}

/// The hub token out of the discovery record.
fn session_token(record: &Value) -> String {
    record["token"]
        .as_str()
        .unwrap_or_else(|| panic!("the discovery record must carry a `token`: {record}"))
        .to_string()
}

// ---------------------------------------------------------------------------
// A live hub on a real socket
// ---------------------------------------------------------------------------

/// A `LiveAppBackend` serving the real accept loop on a private loopback port.
///
/// The accept loop is intentionally leaked (it is a blocking `for stream in listener.incoming()`);
/// the test process exits when the last test finishes, which is what a daemon-shaped server needs.
struct LiveHub {
    port: u16,
    token: String,
    session_file: PathBuf,
    _scratch: Scratch,
}

impl LiveHub {
    /// Start the product HTTP server with its session-discovery file pointed at a scratch path.
    fn start() -> Self {
        let scratch = Scratch::new("wp19-1-hub");
        let session_file = scratch.session_file();
        std::env::set_var("AETHER_SESSION_FILE", &session_file);

        let port = free_port();
        let backend = LiveAppBackend::new();
        std::thread::spawn(move || {
            let _ = backend.serve_blocking(&format!("127.0.0.1:{port}"));
        });
        wait_for_port(port);

        let record = wait_for_session_file(&session_file);
        assert_eq!(
            record["port"].as_u64(),
            Some(port as u64),
            "the discovery record must publish the port the listener actually bound: {record}"
        );
        assert!(
            record["pid"].as_u64().is_some(),
            "the discovery record must publish the pid: {record}"
        );
        assert!(
            record["started_at"].as_u64().is_some(),
            "the discovery record must publish started_at: {record}"
        );
        let token = session_token(&record);
        assert!(
            token.len() >= 16,
            "the per-session token must not be a placeholder: {token:?}"
        );

        Self {
            port,
            token,
            session_file,
            _scratch: scratch,
        }
    }

    fn auth(&self) -> Vec<(&str, &str)> {
        vec![("X-Aether-Token", self.token.as_str())]
    }

    fn evaluate(&self, source: &str) -> (u16, Value) {
        let (status, _, body) = request(
            self.port,
            "POST",
            "/api/evaluate",
            &self.auth(),
            &body_json(json!({ "source_code": source, "include_mesh": false })),
        );
        (status, body_text(&body))
    }

    /// Open the SSE stream and return the response head plus the socket, so a test can read the
    /// frames the hub pushes afterwards.
    fn open_events(&self) -> (String, TcpStream) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).expect("connect for SSE");
        let head = format!(
            "GET /api/session/events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: text/event-stream\r\n\
             X-Aether-Token: {}\r\n\r\n",
            self.port, self.token
        );
        stream.write_all(head.as_bytes()).expect("write the SSE request");
        stream.flush().expect("flush the SSE request");
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .expect("set the SSE read timeout");

        let mut raw: Vec<u8> = Vec::with_capacity(4096);
        let mut chunk = [0u8; 4096];
        let head_end = loop {
            if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
                break position;
            }
            let read = stream.read(&mut chunk).expect("read the SSE response head");
            assert!(read > 0, "the SSE connection closed before its head arrived");
            raw.extend_from_slice(&chunk[..read]);
        };
        let response_head = String::from_utf8_lossy(&raw[..head_end]).to_string();
        (response_head, stream)
    }
}

/// Read SSE frames off `stream` until `predicate` accepts the accumulated text, or the deadline
/// expires. Returns everything read (the caller asserts on the bytes it actually saw).
fn read_events_until(stream: &mut TcpStream, label: &str, predicate: impl Fn(&str) -> bool) -> String {
    read_events_for(stream, label, Duration::from_secs(20), predicate)
}

/// [`read_events_until`] with an explicit window, for the "nothing must arrive" controls.
fn read_events_for(stream: &mut TcpStream, label: &str, window: Duration, predicate: impl Fn(&str) -> bool) -> String {
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .expect("set the SSE read timeout");
    let mut text = String::new();
    let mut chunk = [0u8; 4096];
    let deadline = Instant::now() + window;
    while Instant::now() < deadline {
        if predicate(&text) {
            return text;
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => text.push_str(&String::from_utf8_lossy(&chunk[..read])),
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue
            }
            Err(error) => panic!("reading {label} failed after {} bytes: {error}", text.len()),
        }
    }
    text
}

/// The `data:` payloads of every SSE frame in `text`.
fn sse_data_payloads(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .filter_map(|payload| serde_json::from_str::<Value>(payload.trim()).ok())
        .collect()
}

/// The `cmd_id` of the first `ui_command` frame in `text`.
fn first_ui_command(text: &str) -> Option<Value> {
    sse_data_payloads(text)
        .into_iter()
        .find(|event| event["type"] == Value::String("ui_command".to_string()))
}

// ---------------------------------------------------------------------------
// 1. SSE: the stream exists, is an event-stream, and carries doc_updated
// ---------------------------------------------------------------------------

/// The control surface must exist at all. This is the in-process half of the proven-red evidence:
/// on the baseline every one of these routes falls through `server.rs`'s `_ => (404, …)` arm, which
/// is exactly what `docs/evidence/waves/WP-19.1/proven_red.json` records.
///
/// The stream route answers a bodiless `200 text/event-stream` through the in-memory dispatcher
/// (frames only exist on a real socket — see `session_events_is_a_real_event_stream_and_pushes_doc_updated`),
/// so `dispatch_http` stays a truthful single-request answer for C1's in-process path.
#[test]
fn the_control_routes_exist_in_the_in_process_dispatch() {
    let _serial = env_guard();
    let backend = LiveAppBackend::new();
    let probes: &[(&str, &str, &[u8])] = &[
        ("GET", "/api/session", b""),
        ("GET", "/api/session/state", b""),
        ("GET", "/api/session/history", b""),
        ("GET", "/api/session/events", b""),
        ("GET", "/api/ui/state", b""),
        ("POST", "/api/ui/state", br#"{"stage":"sketch"}"#),
        (
            "POST",
            "/api/sketch/solve",
            br#"{"points":[{"name":"a","x":0.0,"y":0.0}]}"#,
        ),
        ("POST", "/api/edit", br#"{"op":"delete-feature","step":1}"#),
    ];
    let mut missing: Vec<String> = Vec::new();
    for (method, path, body) in probes {
        let (status, _, _) = backend.dispatch_http(method, path, body);
        // 401 is the *right* answer for a headerless call to a guarded route: it proves the route
        // exists and that the token is a real door. Only 404 means "this route is not there".
        if status == 404 {
            missing.push(format!("{method} {path} -> 404"));
        }
        assert_ne!(status, 500, "{method} {path} must not fault on the control surface");
    }
    assert!(
        missing.is_empty(),
        "WP-19.1 routes missing from dispatch_http: {missing:?}"
    );
    let (events_status, events_content_type, _) = backend.dispatch_http("GET", "/api/session/events", b"");
    assert_eq!(
        events_status, 401,
        "a headerless SSE probe must be refused by the token door, not answered"
    );
    assert_eq!(
        events_content_type, "application/json",
        "a refused probe is a JSON error, not a stream"
    );

    // The token is a real door, but it must never be required on `/api/health`: C1–C8 and the
    // shipped workbench depend on that route staying exactly as it was. (The 401 side is exercised
    // over a real socket in `every_session_gets_its_own_token`.)
    let (health_status, _, _) = backend.dispatch_http("GET", "/api/health", b"");
    assert_eq!(health_status, 200, "the token must never be required on /api/health");
}

/// `GET /api/session/events` must be a real `text/event-stream`, and an evaluation on the same hub
/// must arrive on it as a `doc_updated` event. Proven-red: the baseline answers
/// `404 {"error":"Not found"}` because `server.rs` has no SSE route at all.
#[test]
fn session_events_is_a_real_event_stream_and_pushes_doc_updated() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (head, mut events) = hub.open_events();

    assert!(
        head.starts_with("HTTP/1.1 200"),
        "GET /api/session/events must answer 200, got:\n{head}"
    );
    assert!(
        head.to_ascii_lowercase().contains("content-type: text/event-stream"),
        "the SSE route must answer `Content-Type: text/event-stream`, got:\n{head}"
    );
    // A live stream cannot declare a length: the browser's EventSource reads until the socket dies.
    assert!(
        !head.to_ascii_lowercase().contains("content-length"),
        "an event stream must not carry Content-Length, got:\n{head}"
    );

    let (status, evaluated) = hub.evaluate(TWO_STEP_SOURCE);
    assert_eq!(status, 200, "the seed evaluation must succeed: {evaluated}");

    let text = read_events_until(&mut events, "the doc_updated event", |accumulated| {
        accumulated.contains("event: doc_updated")
    });
    assert!(
        text.contains("event: doc_updated"),
        "the SSE stream must frame the event name (`event: doc_updated`), got:\n{text}"
    );
    let payloads = sse_data_payloads(&text);
    let doc_updated = payloads
        .iter()
        .find(|payload| payload["type"] == Value::String("doc_updated".to_string()))
        .unwrap_or_else(|| panic!("no doc_updated payload in:\n{text}"));
    assert_eq!(
        doc_updated["source_code"],
        Value::String(TWO_STEP_SOURCE.to_string()),
        "doc_updated must carry the document's new source so the GUI can refresh: {doc_updated}"
    );
    assert_eq!(
        doc_updated["step_count"].as_u64(),
        Some(2),
        "doc_updated must report the evaluated step count: {doc_updated}"
    );
    assert!(
        doc_updated["doc_id"].as_str().is_some(),
        "doc_updated must name the document it belongs to: {doc_updated}"
    );
    println!(
        "[evidence] SSE frame head: {}",
        text.lines()
            .filter(|line| line.starts_with("event: ") || line.starts_with("id: "))
            .collect::<Vec<_>>()
            .join(" | ")
    );
}

// ---------------------------------------------------------------------------
// 2. UI command ⇒ real ack ⇒ /api/ui/state
// ---------------------------------------------------------------------------

/// `POST /api/ui/command` blocks until a real client acks it. The ack's UI mirror is what
/// `GET /api/ui/state` then reports. Proven-red: both routes are `404` on the baseline.
#[test]
fn ui_camera_command_waits_for_a_real_client_ack_and_updates_ui_state() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (head, mut events) = hub.open_events();
    assert!(head.starts_with("HTTP/1.1 200"), "SSE must be up first:\n{head}");

    // The CLI side: `aether ui camera --view iso`. It blocks on the ack, so it runs on its own
    // thread while this one plays the GUI.
    let port = hub.port;
    let token = hub.token.clone();
    let command_thread = std::thread::spawn(move || {
        request(
            port,
            "POST",
            "/api/ui/command",
            &[("X-Aether-Token", token.as_str())],
            &body_json(json!({
                "kind": "camera",
                "view": "iso",
                "wait_ms": 5000
            })),
        )
    });

    // Match the SSE **frame name**, not the word: the `session_ready` greeting legitimately mentions
    // `ui_command` in its hint, and a substring test would accept the greeting as an event.
    let text = read_events_until(&mut events, "the ui_command frame", |accumulated| {
        accumulated.contains("event: ui_command")
    });
    let command = first_ui_command(&text).unwrap_or_else(|| panic!("no ui_command frame in:\n{text}"));
    assert_eq!(
        command["command"]["kind"],
        Value::String("camera".to_string()),
        "the ui_command frame must forward the requested kind: {command}"
    );
    assert_eq!(
        command["command"]["view"],
        Value::String("iso".to_string()),
        "the ui_command frame must forward the requested view: {command}"
    );
    let cmd_id = command["cmd_id"]
        .as_str()
        .unwrap_or_else(|| panic!("every ui_command needs a cmd_id: {command}"))
        .to_string();
    println!(
        "[evidence] ui_command frame: cmd_id={cmd_id} command={}",
        command["command"]
    );
    assert!(
        !cmd_id.is_empty(),
        "the cmd_id must identify the command so the ack can be matched: {command}"
    );

    // The GUI acks with the *real* post-execution mirror.
    let (ack_status, _, ack_body) = request(
        hub.port,
        "POST",
        "/api/ui/ack",
        &hub.auth(),
        &body_json(json!({
            "cmd_id": cmd_id,
            "executed": true,
            "ui_state": {
                "camera_pose": { "view": "iso", "position": [1.0, 1.0, 1.0], "target": [0.0, 0.0, 0.0] },
                "display_style": "shaded_edges",
                "stage": "modeling",
                "active_tab": "default",
                "selected_tnp_ids": ["face:1", "edge:2"],
                "sketch_dof": 0,
                "open_panels": ["feature-tree", "inspector"]
            }
        })),
    );
    assert_eq!(
        ack_status,
        200,
        "the ack must be accepted: {}",
        String::from_utf8_lossy(&ack_body)
    );

    let (status, _, body) = command_thread.join().expect("the command thread must not panic");
    assert_eq!(
        status,
        200,
        "a UI command that a real client executed must answer 200, got {status}: {}",
        String::from_utf8_lossy(&body)
    );
    let receipt = body_text(&body);
    assert_eq!(
        receipt["data"]["ack"]["cmd_id"],
        Value::String(cmd_id.clone()),
        "the receipt must be the matching client ack: {receipt}"
    );
    assert_eq!(
        receipt["data"]["ack"]["executed"],
        Value::Bool(true),
        "the receipt must report what the client actually did: {receipt}"
    );

    println!(
        "[evidence] ui/command receipt: ack.cmd_id={} ack.executed={} ui_state.camera_pose.view={}",
        receipt["data"]["ack"]["cmd_id"],
        receipt["data"]["ack"]["executed"],
        receipt["data"]["ui_state"]["camera_pose"]["view"]
    );

    // …and the mirror the client reported is now the hub's mirror.
    let (state_status, _, state_body) = request(hub.port, "GET", "/api/ui/state", &hub.auth(), b"");
    assert_eq!(state_status, 200, "GET /api/ui/state must answer 200");
    let state = body_text(&state_body);
    assert_eq!(
        state["data"]["ui_state"]["camera_pose"]["view"],
        Value::String("iso".to_string()),
        "the acked camera pose must be visible in /api/ui/state: {state}"
    );
    assert_eq!(
        state["data"]["ui_state"]["selected_tnp_ids"],
        json!(["face:1", "edge:2"]),
        "the acked TNP selection must be visible in /api/ui/state: {state}"
    );
}

/// A command nobody acks must fail with an explicit timeout instead of hanging or pretending to
/// have executed. The plan fixes the bound at 5 s.
#[test]
fn ui_command_without_ack_times_out_with_an_explicit_error() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (head, _events) = hub.open_events();
    assert!(head.starts_with("HTTP/1.1 200"), "SSE must be up first:\n{head}");

    let started = Instant::now();
    let (status, _, body) = request(
        hub.port,
        "POST",
        "/api/ui/command",
        &hub.auth(),
        &body_json(json!({ "kind": "camera", "view": "top", "wait_ms": 300 })),
    );
    let elapsed = started.elapsed();
    assert_eq!(
        status,
        504,
        "an unacked UI command must answer 504 (gateway timeout), got {status}: {}",
        String::from_utf8_lossy(&body)
    );
    let payload = body_text(&body);
    let reason = payload["error"].as_str().unwrap_or_default();
    assert!(
        reason.contains("ack") || reason.contains("timeout"),
        "the refusal must name the missing ack and the timeout: {payload}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the honouring of wait_ms means the caller is not blocked for the full 5 s: {:?}",
        elapsed
    );
}

// ---------------------------------------------------------------------------
// 3. Unified undo/redo: a CLI edit is undone by `ui undo`
// ---------------------------------------------------------------------------

/// `POST /api/edit` rewrites the document; `ui undo` restores it. Both mutate the **one** Rust
/// stack, so the GUI's `Ctrl+Z` and the CLI's `ui undo` cannot disagree.
#[test]
fn cli_edit_is_rolled_back_by_ui_undo_through_the_shared_stack() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (status, seed) = hub.evaluate(TWO_STEP_SOURCE);
    assert_eq!(status, 200, "seed evaluation must succeed: {seed}");

    let (edit_status, _, edit_body) = request(
        hub.port,
        "POST",
        "/api/edit",
        &hub.auth(),
        &body_json(json!({ "op": "delete-feature", "step": 1 })),
    );
    assert_eq!(
        edit_status,
        200,
        "POST /api/edit delete-feature 1 must succeed, got {edit_status}: {}",
        String::from_utf8_lossy(&edit_body)
    );
    let edited = body_text(&edit_body);
    assert_eq!(
        edited["data"]["source_code"],
        Value::String(ONE_STEP_SOURCE.to_string()),
        "the rewrite must be lossless (the bore statement is gone, the base statement is byte-identical): {edited}"
    );
    assert_eq!(
        edited["data"]["validated"],
        Value::Bool(true),
        "the rewritten source must have been re-evaluated: {edited}"
    );
    assert_eq!(
        edited["data"]["step_count"].as_u64(),
        Some(1),
        "the document must now hold the re-evaluated timeline: {edited}"
    );
    assert_eq!(
        edited["data"]["undo_depth"].as_u64(),
        Some(1),
        "the edit must have pushed exactly one transaction: {edited}"
    );

    // `aether ui undo` — a hub-side operation, no GUI needed: the stack is Rust's.
    let (undo_status, _, undo_body) = request(
        hub.port,
        "POST",
        "/api/ui/command",
        &hub.auth(),
        &body_json(json!({ "kind": "undo", "wait_ms": 5000 })),
    );
    assert_eq!(
        undo_status,
        200,
        "ui undo must succeed, got {undo_status}: {}",
        String::from_utf8_lossy(&undo_body)
    );
    let undone = body_text(&undo_body);
    assert_eq!(
        undone["data"]["source_code"],
        Value::String(TWO_STEP_SOURCE.to_string()),
        "ui undo must restore the pre-edit source: {undone}"
    );
    assert_eq!(
        undone["data"]["step_count"].as_u64(),
        Some(2),
        "ui undo must restore the pre-edit timeline: {undone}"
    );
    assert_eq!(
        undone["data"]["undo_depth"].as_u64(),
        Some(0),
        "the stack popped: {undone}"
    );
    assert_eq!(
        undone["data"]["redo_depth"].as_u64(),
        Some(1),
        "redo has the entry: {undone}"
    );

    // …and redo puts it back, so the pair is symmetric.
    let (redo_status, _, redo_body) = request(
        hub.port,
        "POST",
        "/api/ui/command",
        &hub.auth(),
        &body_json(json!({ "kind": "redo", "wait_ms": 5000 })),
    );
    assert_eq!(
        redo_status,
        200,
        "ui redo must succeed: {}",
        String::from_utf8_lossy(&redo_body)
    );
    let redone = body_text(&redo_body);
    assert_eq!(
        redone["data"]["source_code"],
        Value::String(ONE_STEP_SOURCE.to_string()),
        "ui redo must re-apply the edit: {redone}"
    );
}

// ---------------------------------------------------------------------------
// 4. /api/sketch/solve — the WP-20.2 solver behind the real HTTP door, under 10 ms
// ---------------------------------------------------------------------------

/// A 4-bar sketch: four lines, four coincidences, one horizontal, one distance. It converges.
fn sketch_request() -> Value {
    json!({
        "name": "wp19_1_sketch",
        "points": [
            { "name": "a", "x": 0.0, "y": 0.0, "fixed": true },
            { "name": "b", "x": 40.0, "y": 2.0 },
            { "name": "c", "x": 42.0, "y": 30.0 },
            { "name": "d", "x": 1.0, "y": 31.0 }
        ],
        "lines": [
            { "name": "ab", "p1": "a", "p2": "b" },
            { "name": "bc", "p1": "b", "p2": "c" },
            { "name": "cd", "p1": "c", "p2": "d" },
            { "name": "da", "p1": "d", "p2": "a" }
        ],
        "constraints": [
            { "type": "horizontal", "args": ["ab"] },
            { "type": "distance", "args": ["a", "b"], "value": 40.0 },
            { "type": "vertical", "args": ["bc"] },
            { "type": "distance", "args": ["b", "c"], "value": 30.0 }
        ]
    })
}

/// `POST /api/sketch/solve` must answer through the real solver in **< 10 ms** (plan criterion),
/// and must pass the solver's own verdict through instead of inventing one.
#[test]
fn sketch_solve_answers_under_ten_milliseconds() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let body = body_json(sketch_request());

    // One warm-up call so the measurement is not dominated by first-touch page faults.
    let (warm_status, _, _) = request(hub.port, "POST", "/api/sketch/solve", &hub.auth(), &body);
    assert_eq!(warm_status, 200, "a warmed sketch solve must answer 200");

    let mut samples: Vec<Duration> = Vec::new();
    let mut last = Value::Null;
    for _ in 0..20 {
        let started = Instant::now();
        let (status, _, solved_body) = request(hub.port, "POST", "/api/sketch/solve", &hub.auth(), &body);
        samples.push(started.elapsed());
        assert_eq!(status, 200, "POST /api/sketch/solve must answer 200");
        last = body_text(&solved_body);
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    let worst = *samples.last().expect("at least one sample");
    // The route must not invent a verdict: whatever the solver said about this sketch is what a
    // caller gets. `ok` is the solver's own contract (`converged` or `under_constrained`); the raw
    // `status`/`dof`/`max_residual` travel with it so a UI can show "2 free DOF" instead of a
    // fabricated "converged".
    assert_eq!(
        last["data"]["ok"],
        Value::Bool(true),
        "the solver's own verdict must be passed through: {last}"
    );
    let status = last["data"]["status"].as_str().unwrap_or_default();
    assert!(
        matches!(status, "converged" | "under_constrained"),
        "the solver may only report a real verdict, got '{status}': {last}"
    );
    assert!(
        last["data"]["max_residual"].as_f64().unwrap_or(f64::INFINITY) < 1e-6,
        "a solved sketch has a tiny residual: {last}"
    );
    assert_eq!(
        last["data"]["solver"],
        Value::String("aether_lang::sketch::solve_sketch_json".to_string()),
        "the route must name the solver that answered: {last}"
    );
    println!(
        "[evidence] POST /api/sketch/solve: {} samples, median {median:?}, p95 {:?}, worst {worst:?}; solver-internal elapsed_us = {}",
        samples.len(),
        samples[(samples.len() * 95) / 100],
        last["data"]["elapsed_us"]
    );
    // 10 ms is the plan's bound for the *solver*, measured here end to end over loopback HTTP.
    assert!(
        median < Duration::from_millis(10),
        "POST /api/sketch/solve median {median:?} must stay under 10 ms (worst {worst:?})"
    );
}

// ---------------------------------------------------------------------------
// 5. JobManager: /api/health stays under 5 ms while a job is queued
// ---------------------------------------------------------------------------

/// A queued evaluation must not sit on the server's coarse lock: `/api/health` has to keep answering
/// in < 5 ms while the job runs (plan criterion for `jobs.rs`).
#[test]
fn health_stays_under_five_milliseconds_while_a_job_runs() {
    let _serial = env_guard();
    let hub = LiveHub::start();

    // `--repeat`: the same program evaluated 12 times inside one job, so the job is long enough to
    // be observed without depending on how fast this machine happens to be.
    let (queue_status, _, queue_body) = request(
        hub.port,
        "POST",
        "/api/jobs",
        &hub.auth(),
        &body_json(json!({
            "kind": "evaluate",
            "source_code": TWO_STEP_SOURCE,
            "repeat": 12
        })),
    );
    assert_eq!(
        queue_status,
        202,
        "queueing a job must answer 202, got {queue_status}: {}",
        String::from_utf8_lossy(&queue_body)
    );
    let queued = body_text(&queue_body);
    let job_id = queued["data"]["job_id"]
        .as_str()
        .unwrap_or_else(|| panic!("a queued job must be named: {queued}"))
        .to_string();

    let mut samples: Vec<Duration> = Vec::new();
    for _ in 0..20 {
        let started = Instant::now();
        let (status, _, health) = request(hub.port, "GET", "/api/health", &[], b"");
        samples.push(started.elapsed());
        assert_eq!(
            status,
            200,
            "GET /api/health must answer 200: {}",
            String::from_utf8_lossy(&health)
        );
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    let worst = *samples.last().expect("at least one sample");
    println!(
        "[evidence] GET /api/health while a job is queued: {} samples, median {median:?}, p95 {:?}, worst {worst:?}",
        samples.len(),
        samples[(samples.len() * 95) / 100],
    );
    assert!(
        median < Duration::from_millis(5),
        "GET /api/health median {median:?} must stay under 5 ms while a job is queued (worst {worst:?})"
    );

    // The job itself is observable and finishes: no fire-and-forget success.
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let (status, _, body) = request(hub.port, "GET", &format!("/api/jobs/{job_id}"), &hub.auth(), b"");
        assert_eq!(status, 200, "GET /api/jobs/{{id}} must answer 200");
        let job = body_text(&body);
        match job["data"]["state"].as_str() {
            Some("completed") => break,
            Some("failed") => panic!("the queued evaluation must not fail: {job}"),
            Some(_) => {}
            None => panic!("a job record must carry its state: {job}"),
        }
        assert!(Instant::now() < deadline, "the queued job never completed: {job}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

// ---------------------------------------------------------------------------
// 6. The real CLI: `aether --live` reaches the running hub
// ---------------------------------------------------------------------------

/// Run the packaged binary with the discovery file this test prepared.
fn run_cli(session_file: &Path, args: &[&str]) -> (i32, String, String) {
    let exe = env!("CARGO_BIN_EXE_aether-app");
    let output = Command::new(exe)
        .args(args)
        .env("AETHER_SESSION_FILE", session_file)
        .stdin(Stdio::null())
        .output()
        .expect("run the packaged aether-app binary");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

/// `aether --live eval` is a **separate process**: it must reach the running hub over HTTP (the
/// hub is the one that owns the token) and its evaluation must show up on the hub's SSE stream.
///
/// Proven-red: the baseline binary has no `--live` transport at all, so this process evaluates in
/// its own private workspace — nothing arrives on the hub.
#[test]
fn live_eval_reaches_the_running_hub_and_is_pushed_over_sse() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (head, mut events) = hub.open_events();
    assert!(head.starts_with("HTTP/1.1 200"), "SSE must be up first:\n{head}");

    let (code, stdout, stderr) = run_cli(&hub.session_file, &["--live", "eval", "--source", TWO_STEP_SOURCE]);
    assert_eq!(
        code, 0,
        "aether --live eval must succeed against the running hub; stdout={stdout} stderr={stderr}"
    );
    let envelope: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("`--live eval` must write one JSON envelope ({error}): {stdout}"));
    assert_eq!(
        envelope["ok"],
        Value::Bool(true),
        "the envelope must report success: {envelope}"
    );
    assert_eq!(
        envelope["data"]["snapshots"].as_array().map(|steps| steps.len()),
        Some(2),
        "the hub — not the CLI process — must have produced the two-step timeline: {envelope}"
    );

    let text = read_events_until(
        &mut events,
        "the doc_updated frame from the CLI evaluation",
        |accumulated| accumulated.contains("event: doc_updated"),
    );
    assert!(
        text.contains("event: doc_updated"),
        "the CLI evaluation must be broadcast to the GUI, got:\n{text}"
    );
}

/// The full double-layer loop: `aether --live edit` rewrites the hub's document, `aether --live
/// ui undo` takes it back.
#[test]
fn live_edit_and_live_ui_undo_close_the_loop_across_processes() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (status, seed) = hub.evaluate(TWO_STEP_SOURCE);
    assert_eq!(status, 200, "seed evaluation must succeed: {seed}");

    let (code, stdout, stderr) = run_cli(&hub.session_file, &["--live", "edit", "delete-feature", "1"]);
    assert_eq!(
        code, 0,
        "aether --live edit delete-feature 1 must succeed; stdout={stdout} stderr={stderr}"
    );
    let edited: Value = serde_json::from_str(&stdout).expect("edit must write one JSON envelope");
    assert_eq!(
        edited["ok"],
        Value::Bool(true),
        "the edit envelope must report success: {edited}"
    );
    assert_eq!(
        edited["data"]["source_code"],
        Value::String(ONE_STEP_SOURCE.to_string()),
        "the edit must be a lossless byte-splice: {edited}"
    );

    let (undo_code, undo_stdout, undo_stderr) = run_cli(&hub.session_file, &["--live", "ui", "undo"]);
    assert_eq!(
        undo_code, 0,
        "aether --live ui undo must succeed; stdout={undo_stdout} stderr={undo_stderr}"
    );
    let undone: Value = serde_json::from_str(&undo_stdout).expect("ui undo must write one JSON envelope");
    assert_eq!(
        undone["data"]["source_code"],
        Value::String(TWO_STEP_SOURCE.to_string()),
        "the CLI edit must be undone by the CLI ui undo through the shared Rust stack: {undone}"
    );

    // The hub really holds the restored document (not just the CLI's echo).
    let (state_status, _, state_body) = request(hub.port, "GET", "/api/session/state", &hub.auth(), b"");
    assert_eq!(state_status, 200, "GET /api/session/state must answer 200");
    let state = body_text(&state_body);
    assert_eq!(
        state["data"]["documents"][0]["source_code"],
        Value::String(TWO_STEP_SOURCE.to_string()),
        "the hub's document must be the restored source: {state}"
    );
}

/// `aether --live ui camera --view iso` must reach a real client's ack and print that receipt.
#[test]
fn live_ui_camera_prints_the_real_client_ack() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (head, mut events) = hub.open_events();
    assert!(head.starts_with("HTTP/1.1 200"), "SSE must be up first:\n{head}");

    let session_file = hub.session_file.clone();
    let cli_thread = std::thread::spawn(move || run_cli(&session_file, &["--live", "ui", "camera", "--view", "iso"]));

    // Match the SSE **frame name**, not the word: the `session_ready` greeting legitimately mentions
    // `ui_command` in its hint, and a substring test would accept the greeting as an event.
    let text = read_events_until(&mut events, "the ui_command frame", |accumulated| {
        accumulated.contains("event: ui_command")
    });
    let command = first_ui_command(&text).unwrap_or_else(|| panic!("no ui_command frame in:\n{text}"));
    let cmd_id = command["cmd_id"].as_str().expect("cmd_id").to_string();

    let (ack_status, _, ack_body) = request(
        hub.port,
        "POST",
        "/api/ui/ack",
        &hub.auth(),
        &body_json(json!({
            "cmd_id": cmd_id,
            "executed": true,
            "ui_state": {
                "camera_pose": { "view": "iso", "position": [2.0, 2.0, 2.0], "target": [0.0, 0.0, 0.0] },
                "display_style": "shaded",
                "stage": "modeling",
                "active_tab": "default",
                "selected_tnp_ids": [],
                "sketch_dof": 0,
                "open_panels": []
            }
        })),
    );
    assert_eq!(
        ack_status,
        200,
        "the ack must be accepted: {}",
        String::from_utf8_lossy(&ack_body)
    );

    let (code, stdout, stderr) = cli_thread.join().expect("the CLI thread must not panic");
    assert_eq!(
        code, 0,
        "aether --live ui camera --view iso must succeed; stdout={stdout} stderr={stderr}"
    );
    let envelope: Value = serde_json::from_str(&stdout).expect("ui camera must write one JSON envelope");
    assert_eq!(
        envelope["data"]["ack"]["cmd_id"],
        Value::String(command["cmd_id"].as_str().unwrap().to_string()),
        "the CLI must print the real ack it received: {envelope}"
    );
    assert_eq!(
        envelope["data"]["ui_state"]["camera_pose"]["view"],
        Value::String("iso".to_string()),
        "the receipt must carry the mirror the client reported: {envelope}"
    );

    let (_, _, state_body) = request(hub.port, "GET", "/api/ui/state", &hub.auth(), b"");
    let state = body_text(&state_body);
    assert_eq!(
        state["data"]["ui_state"]["camera_pose"]["view"],
        Value::String("iso".to_string()),
        "the acked view must be the hub's mirror: {state}"
    );
}

// ---------------------------------------------------------------------------
// 6b. The other two forwarded commands: `--live rollback` and `--live export`
// ---------------------------------------------------------------------------

/// `--live rollback` and `--live export` go to the **session's** kernel, not to a private one.
///
/// That distinction is the whole command: a `rollback` that truncated a local timeline would report a
/// workspace the GUI never sees, and an `export` from a local kernel would ship a file the session
/// knows nothing about. Both are checked against the session's own state afterwards.
#[test]
fn live_rollback_and_live_export_run_on_the_sessions_kernel() {
    let _serial = env_guard();
    let hub = LiveHub::start();

    // 1) rollback: cut the two-step timeline back to the base solid, in the session.
    let (code, stdout, stderr) = run_cli(
        &hub.session_file,
        &["--live", "rollback", "0", "--source", TWO_STEP_SOURCE],
    );
    assert_eq!(
        code, 0,
        "aether --live rollback 0 must succeed; stdout={stdout} stderr={stderr}"
    );
    let rolled: Value = serde_json::from_str(&stdout).expect("rollback must write one JSON envelope");
    assert_eq!(
        rolled["ok"],
        Value::Bool(true),
        "the rollback envelope must report success: {rolled}"
    );
    assert_eq!(
        rolled["data"]["rolled_back"],
        Value::Bool(true),
        "rolling back to step 0 of a two-step chain must truncate it: {rolled}"
    );
    let (_, _, state_body) = request(hub.port, "GET", "/api/session/state", &hub.auth(), b"");
    let state = body_text(&state_body);
    assert_eq!(
        state["data"]["documents"][0]["step_count"].as_u64(),
        Some(1),
        "the session's document must be the truncated one, not a private copy: {state}"
    );

    // 2) export: the STEP bytes come out of the session and are written through `--out`.
    let scratch = Scratch::new("wp19-1-export");
    let destination = scratch.0.join("live_box.stp");
    let (export_code, export_stdout, export_stderr) = run_cli(
        &hub.session_file,
        &[
            "--live",
            "export",
            "stp",
            "--source",
            ONE_STEP_SOURCE,
            "--out",
            &destination.display().to_string(),
        ],
    );
    assert_eq!(
        export_code, 0,
        "aether --live export stp must succeed; stdout={export_stdout} stderr={export_stderr}"
    );
    let exported: Value = serde_json::from_str(&export_stdout).expect("export must write one JSON envelope");
    let bytes = std::fs::read(&destination).expect("the export must have written --out");
    assert!(
        bytes.len() > 100,
        "the STEP artifact must be a real file, got {} bytes",
        bytes.len()
    );
    assert_eq!(
        exported["data"]["bytes"].as_u64(),
        Some(bytes.len() as u64),
        "the receipt must report the bytes it really wrote: {exported}"
    );
    assert_eq!(
        exported["data"]["sha256"],
        Value::String(aether_app::sha256::hex(&bytes)),
        "the receipt's sha256 must be the file's: {exported}"
    );
    println!(
        "[evidence] live export stp: {} bytes, sha256 {} (session {})",
        bytes.len(),
        aether_app::sha256::hex(&bytes),
        exported["data"]["session"].as_str().unwrap_or("?")
    );

    // 3) the exported file is the *session's* current solid: it carries the truncated document.
    let (_, _, after_body) = request(hub.port, "GET", "/api/session/state", &hub.auth(), b"");
    let after = body_text(&after_body);
    assert_eq!(
        after["data"]["documents"][0]["source_code"],
        Value::String(ONE_STEP_SOURCE.to_string()),
        "the export evaluated its program in the session, so the document is that program: {after}"
    );
}

// ---------------------------------------------------------------------------
// 7. The default mode is untouched: no `--live` means no session at all
// ---------------------------------------------------------------------------

/// The strongest contract in the project: a plain `aether <cmd>` (no `--live`, no
/// `AETHER_LIVE=1`) must stay a **process-local** evaluation. It must not discover the hub, must not
/// stamp the hub's document, and must not push anything onto its SSE stream.
#[test]
fn headless_eval_never_touches_a_running_hub() {
    let _serial = env_guard();
    let hub = LiveHub::start();
    let (head, mut events) = hub.open_events();
    assert!(head.starts_with("HTTP/1.1 200"), "SSE must be up first:\n{head}");

    let (code, stdout, stderr) = run_cli(&hub.session_file, &["eval", "--source", ONE_STEP_SOURCE]);
    assert_eq!(
        code, 0,
        "a plain `eval` must still succeed; stdout={stdout} stderr={stderr}"
    );
    let envelope: Value = serde_json::from_str(&stdout).expect("eval must write one JSON envelope");
    assert_eq!(
        envelope["ok"],
        Value::Bool(true),
        "the headless envelope must be unchanged: {envelope}"
    );

    // Nothing may arrive on the hub's stream: give a misbehaving implementation a full second.
    let text = read_events_for(&mut events, "any unexpected frame", Duration::from_secs(1), |_| false);
    let payloads = sse_data_payloads(&text);
    assert!(
        payloads
            .iter()
            .all(|payload| payload["type"] != Value::String("doc_updated".to_string())),
        "a headless evaluation must not be broadcast to a running GUI, got:\n{text}"
    );

    // …and the hub's document is still empty, so the CLI ran in its own process.
    let (state_status, _, state_body) = request(hub.port, "GET", "/api/session/state", &hub.auth(), b"");
    assert_eq!(state_status, 200);
    let state = body_text(&state_body);
    assert_eq!(
        state["data"]["documents"].as_array().map(Vec::len),
        Some(0),
        "a headless evaluation must not create a document in the running hub: {state}"
    );

    drop(events);
}

/// `aether-app --serve 0` must bind an ephemeral port and publish the port it really bound, so an
/// external CLI can discover it. Proven-red: the baseline writes no session file at all.
#[test]
fn serve_zero_publishes_the_ephemeral_port_it_bound() {
    let _serial = env_guard();
    let scratch = Scratch::new("wp19-1-serve-zero");
    let session_file = scratch.session_file();
    let exe = env!("CARGO_BIN_EXE_aether-app");
    let mut child: Child = Command::new(exe)
        .args(["--serve", "0"])
        .env("AETHER_SESSION_FILE", &session_file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn `aether-app --serve 0`");

    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && !session_file.exists() {
        std::thread::sleep(Duration::from_millis(50));
    }
    let record = read_session_file(&session_file);
    let port = record["port"].as_u64().expect("the record must publish a port") as u16;
    assert_ne!(
        port, 0,
        "the published port must be the bound one, not the requested 0: {record}"
    );
    assert_eq!(
        record["pid"].as_u64(),
        Some(u64::from(child.id())),
        "the record must name the serving process: {record}"
    );

    wait_for_port(port);
    let (status, _, body) = request(port, "GET", "/api/health", &[], b"");
    assert_eq!(
        status,
        200,
        "the ephemeral port must really serve: {}",
        String::from_utf8_lossy(&body)
    );

    // A killed process runs no destructors, so the *honest* guarantee is the consumer's: a record
    // that points at nothing must be reported as stale and cleaned up, never trusted.
    let _ = child.kill();
    let _ = child.wait();
    let (code, stdout, stderr) = run_cli(&session_file, &["--live", "ui", "state"]);
    assert_ne!(
        code, 0,
        "`aether --live` against a killed session must fail; stdout={stdout} stderr={stderr}"
    );
    assert!(
        stderr.contains("stale") || stdout.contains("stale") || stdout.contains("not listening"),
        "the failure must name the stale session; stdout={stdout} stderr={stderr}"
    );
    assert!(
        !session_file.exists(),
        "a stale session record must be removed so the next call reports 'no session' ({})",
        session_file.display()
    );
}

/// The token is per session, not a constant: two hubs must not share one.
#[test]
fn every_session_gets_its_own_token() {
    let _serial = env_guard();
    let first = LiveHub::start();
    let second = LiveHub::start();
    assert_ne!(
        first.token, second.token,
        "the X-Aether-Token must be generated per session, not baked into the binary"
    );

    // A wrong token is refused, so the token is a real door and not decoration.
    let (status, _, body) = request(
        second.port,
        "GET",
        "/api/session/state",
        &[("X-Aether-Token", first.token.as_str())],
        b"",
    );
    assert_eq!(
        status,
        401,
        "a request carrying another session's token must be refused, got {status}: {}",
        String::from_utf8_lossy(&body)
    );
}
