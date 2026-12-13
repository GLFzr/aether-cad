//! WP-19.1 — the session stream, the session record, and the job queue's HTTP door.
//!
//! ## The stream
//!
//! `GET /api/session/events` is a plain `text/event-stream` over the same loopback port everything
//! else uses. It is the **only** push channel between the hub and the GUI, and it carries four event
//! types (`doc_updated`, `snapshot_ready`, `ui_command`, `job_progress`) plus a `session_ready`
//! greeting so a client can tell "attached" from "connected to nothing".
//!
//! Notes that are decisions, not accidents:
//!
//! * **`Connection: close` and no `Content-Length`.** The body is delimited by the socket closing,
//!   which is the one streaming framing a browser's `EventSource` accepts without chunked encodings.
//!   A `Content-Length` here would freeze the stream after N bytes.
//! * **A 2 s heartbeat comment (`: keep-alive`).** An idle stream that never writes is closed by
//!   Windows and by most proxies; the comment keeps it alive without inventing an event type the
//!   client would have to learn to ignore.
//! * **The token travels in `?token=` for this route.** `EventSource` cannot set a request header,
//!   so a header-only door would make the stream unusable from the very client it exists for. The
//!   header still works, and every other control route accepts only the header.
//!
//! ## The job queue
//!
//! `POST /api/jobs` answers `202` with a `job_id` and does the work on its own thread
//! ([`crate::jobs`]). `GET /api/jobs/<id>` is the polling door, and `job_progress` events are the
//! push door; both read the same record.

use std::io::Write;
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use super::{doc_id_of, error_response, json_response, session_uptime_ms, Request, Response};
use crate::server::LiveAppBackend;
use crate::session_hub::now_ms;

/// How long the writer waits for a new event before emitting a heartbeat comment.
const HEARTBEAT: Duration = Duration::from_secs(2);

pub(crate) fn handle(backend: &LiveAppBackend, request: &Request<'_>) -> Option<Response> {
    match (request.method, request.route) {
        ("GET", "/api/session") => Some(json_response(200, session_record(backend))),
        ("GET", "/api/session/state") => Some(json_response(200, session_state(backend))),
        ("GET", "/api/session/history") => Some(json_response(
            200,
            json!({
                "data": {
                    "history": backend.hub.history(50),
                    "doc_id": backend.hub.active_doc_id(),
                }
            }),
        )),
        ("GET", "/api/session/events") => {
            // Reached only through `dispatch_http` (the socket path streams before dispatching).
            Some((200, "text/event-stream", Vec::new()))
        }
        ("POST", "/api/jobs") => Some(submit_job(backend, request)),
        ("GET", "/api/jobs") => Some(json_response(200, json!({ "data": backend.jobs.list() }))),
        ("GET", route) if route.starts_with("/api/jobs/") => {
            let job_id = &route["/api/jobs/".len()..];
            match backend.jobs.get(job_id) {
                Some(record) => Some(json_response(200, json!({ "data": record.to_json() }))),
                None => Some(error_response(
                    404,
                    format!(
                        "no job '{job_id}' in this session; GET /api/jobs lists the jobs that were \
                         really submitted"
                    ),
                )),
            }
        }
        _ => None,
    }
}

/// `GET /api/session`: identity, capability counters, and which routes the token guards.
fn session_record(backend: &LiveAppBackend) -> Value {
    let mut record = backend.hub.session_record();
    record["uptime_ms"] = json!(session_uptime_ms(&backend.hub));
    record["session_file"] = json!(backend.hub.session_file().map(|path| path.display().to_string()));
    record["guarded_routes"] = json!([
        "GET /api/session",
        "GET /api/session/state",
        "GET /api/session/history",
        "GET /api/session/events",
        "GET /api/ui/state",
        "POST /api/ui/state",
        "POST /api/ui/command",
        "POST /api/ui/ack",
        "POST /api/edit",
        "POST /api/sketch/solve",
        "POST /api/jobs",
        "GET /api/jobs",
        "GET /api/jobs/<id>"
    ]);
    record["unguarded_routes_note"] = json!(
        "the pre-existing data routes (/api/health, /api/evaluate, /api/export/*, /api/mcp, \
         /api/import/*, /api/anchors, /api/snapshot/*/binary, /api/drawing/*) are unchanged by \
         WP-19.1 and still accept token-less requests, because the shipped workbench bundle and the \
         C1-C8 contract call them exactly that way"
    );
    json!({ "data": record })
}

/// `GET /api/session/state`: every open document, in tab order.
fn session_state(backend: &LiveAppBackend) -> Value {
    let documents: Vec<Value> = backend.hub.documents().iter().map(|doc| doc.to_json()).collect();
    json!({
        "data": {
            "active_doc_id": backend.hub.active_doc_id(),
            "documents": documents,
            "ui_state": backend.hub.ui_state().to_json(),
            "undo_depth": backend.hub.undo_depth(),
            "redo_depth": backend.hub.redo_depth(),
            "subscribers": backend.hub.subscriber_count(),
            "pending_commands": backend.hub.pending_commands(),
            "pid": backend.hub.pid(),
            "started_at": backend.hub.started_at_ms(),
        }
    })
}

/// `POST /api/jobs`: queue an asynchronous evaluation.
///
/// The only job kind implemented here is `"evaluate"` — the plan's example (a long FEA/mesh run is
/// WP-24.1's to add, and it reuses this queue). `repeat` evaluates the same program N times, which is
/// what makes a job observably long on a fast machine *without* inventing fake work: every iteration
/// is a real kernel evaluation whose result is kept.
fn submit_job(backend: &LiveAppBackend, request: &Request<'_>) -> Response {
    let body = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    let kind = body.get("kind").and_then(Value::as_str).unwrap_or("evaluate");
    if kind != "evaluate" {
        return error_response(
            400,
            format!(
                "job kind '{kind}' is not implemented; this session queues 'evaluate' jobs (the FEA \
                 and mesh queues arrive with WP-24.1 and reuse this same queue)"
            ),
        );
    }
    let Some(source) = body.get("source_code").and_then(Value::as_str) else {
        return error_response(
            400,
            "a queued evaluation needs a string field 'source_code' (the hub evaluates exactly what \
             you send, it never guesses a program)",
        );
    };
    let source = source.to_string();
    let repeat = match body.get("repeat") {
        None | Some(Value::Null) => 1u32,
        Some(value) => match value.as_u64() {
            Some(count) if (1..=1000).contains(&count) => count as u32,
            Some(count) => {
                return error_response(
                    400,
                    format!(
                        "'repeat' must be between 1 and 1000 (got {count}); a queued job is real work, not a busy loop"
                    ),
                )
            }
            None => return error_response(400, "'repeat' must be a positive integer"),
        },
    };
    let doc_id = doc_id_of(&backend.hub, &body);
    let origin = body.get("origin").and_then(Value::as_str).unwrap_or("http");
    let label = format!("evaluate x{repeat} into '{doc_id}'");

    let mcp = Arc::clone(&backend.mcp);
    let hub = Arc::clone(&backend.hub);
    let job_source = source.clone();
    let job_doc = doc_id.clone();
    let job_origin = origin.to_string();
    let job_label = label.clone();
    let job_id = backend.jobs.submit("evaluate", label.clone(), repeat, move |index| {
        let (evaluation, snapshots) = super::evaluate_with_kernel_arc(&mcp, &job_source)
            .map_err(|reason| format!("kernel refused the program: {reason}"))?;
        let events = hub.record_evaluation(&job_doc, &job_source, snapshots, &job_origin);
        for (name, payload) in events {
            hub.broadcast(name, payload);
        }
        Ok(json!({
            "iteration": index + 1,
            "doc_id": job_doc,
            "step_count": hub.document(&job_doc).map(|document| document.snapshots.len()).unwrap_or(0),
            "evaluation": evaluation,
        }))
    });

    json_response(
        202,
        json!({
            "data": {
                "job_id": job_id,
                "label": job_label,
                "total": repeat,
                "state": "queued",
                "doc_id": doc_id,
                "poll": format!("/api/jobs/{job_id}"),
                "stream": "/api/session/events",
            },
            "accepted_at_ms": now_ms(),
        }),
    )
}

// ---------------------------------------------------------------------------
// The stream, written by `handle_tcp_connection`
// ---------------------------------------------------------------------------

/// Write the SSE response head and then push events until the client goes away.
///
/// Returns the number of frames written (including heartbeats) so the caller can log a real number
/// instead of a bare `Ok(())`.
pub(crate) fn stream_events(
    stream: &mut TcpStream,
    backend: &LiveAppBackend,
    request: &Request<'_>,
) -> std::io::Result<u64> {
    if !backend.hub.authorises(request.token()) {
        let body = json!({
            "error": "missing or invalid X-Aether-Token; the event stream requires the token this \
                      session published (pass it as ?token= or as the X-Aether-Token header)",
        })
        .to_string();
        let head = format!(
            "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
             X-Aether-Token-Required: 1\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes())?;
        stream.write_all(body.as_bytes())?;
        stream.flush()?;
        return Ok(0);
    }

    // 200 with no `Content-Length`: the body is delimited by the socket, which is the framing
    // `EventSource` reads.
    let head = "HTTP/1.1 200 OK\r\n\
                Content-Type: text/event-stream\r\n\
                Cache-Control: no-cache, no-store, must-revalidate\r\n\
                Connection: close\r\n\
                X-Accel-Buffering: no\r\n\
                \r\n";
    stream.write_all(head.as_bytes())?;
    stream.flush()?;

    let (subscriber, receiver) = backend.hub.subscribe();
    let record = backend.hub.session_record();
    backend.hub.broadcast(
        "session_ready",
        json!({
            "pid": backend.hub.pid(),
            "started_at": backend.hub.started_at_ms(),
            "documents": record["documents"],
            "undo_depth": record["undo_depth"],
            "redo_depth": record["redo_depth"],
            "hint": "POST /api/ui/ack with the cmd_id of every ui_command you execute",
        }),
    );

    let mut frames: u64 = 0;
    loop {
        match receiver.recv_timeout(HEARTBEAT) {
            Ok(event) => {
                if stream.write_all(event.to_sse().as_bytes()).is_err() {
                    break;
                }
                frames += 1;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                // A comment line, not an event: the client does not have to know about it.
                if stream.write_all(b": keep-alive\n\n").is_err() {
                    break;
                }
                frames += 1;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if stream.flush().is_err() {
            break;
        }
    }
    backend.hub.unsubscribe(subscriber);
    Ok(frames)
}
