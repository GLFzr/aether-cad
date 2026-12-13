//! WP-19.1 — the modular HTTP routes of the live session.
//!
//! ## Why the routes moved out of `server.rs`
//!
//! `server.rs` grew one `match` arm per endpoint and reached 2 100 lines. Phase 20–24 add five more
//! workbenches (sketch / drawing / surfacing / sheet metal / FEA), each of which needs its own
//! endpoints, so leaving them in one `match` guarantees a merge collision on every wave. This module
//! is the split: one file per feature, and one dispatcher that knows nothing about any of them.
//!
//! ```text
//!   server.rs            ── nit: parses the request, owns the legacy arms, hands our paths here
//!     routes/mod.rs      ── the only place that knows the list of feature modules
//!       routes/session.rs    SSE stream, session record, documents, history, jobs
//!       routes/ui.rs         the GUI mirror + command/ack round trip
//!       routes/edit.rs       POST /api/edit  (the WP-20.3 AST rewriter)
//!       routes/sketch.rs     POST /api/sketch/solve (the WP-20.2 solver)
//!       routes/assembly.rs   reserved — WP-23.1
//!       routes/drawing.rs    reserved — WP-21.3
//!       routes/sheetmetal.rs reserved — WP-24.x
//!       routes/fea.rs        reserved — WP-24.1
//!       routes/eval.rs       reserved — WP-18.5
//! ```
//!
//! ## The two rules this dispatcher enforces
//!
//! 1. **A route is either ours or it is not.** [`dispatch`] returns `None` for every path it does not
//!    own, so the legacy `server.rs` arms keep answering exactly as before — that is what keeps the
//!    C1–C8 contract intact while the surface grows.
//! 2. **The control surface is closed by default.** Every route in this module requires the
//!    per-session `X-Aether-Token`; a request without one (or with another session's) is a `401`.
//!    The pre-existing data routes (`/api/health`, `/api/evaluate`, `/api/export/*`, `/api/mcp`,
//!    `/api/import/*`, `/api/anchors`, …) are deliberately **not** wrapped: the shipped workbench
//!    bundle was built before this WP and sends no token, and C1–C8 compare two paths of the same
//!    route. Requiring a token there would be a silent breaking change dressed up as security, so the
//!    token guards the *new* surface and [`session::handle`] reports exactly which routes it covers.
//!
//! ## Status codes this module uses
//!
//! | code | meaning here |
//! |---|---|
//! | 200 | the request did what it said |
//! | 202 | the work was accepted into the job queue and is not finished |
//! | 400 | the request is uninterpretable (bad JSON, missing/contradictory fields) |
//! | 401 | missing or foreign `X-Aether-Token` |
//! | 404 | no such job id |
//! | 409 | the request contradicts the session state (e.g. an edit on an empty document) |
//! | 422 | the kernel refused the program; `error` holds its own sentence |
//! | 504 | a UI command was published but no client acked it inside the timeout |

use serde_json::{json, Value};

use crate::server::LiveAppBackend;
use crate::session_hub::{now_ms, DocCheckpoint, SessionHub, SnapshotRef, Transaction};

pub(crate) mod assembly;
pub(crate) mod drawing;
pub(crate) mod edit;
pub(crate) mod eval;
pub(crate) mod fea;
pub(crate) mod session;
pub(crate) mod sheetmetal;
pub(crate) mod sketch;
pub(crate) mod ui;

/// `(status, content-type, body)` — the same triple `LiveAppBackend::dispatch_http` returns.
pub(crate) type Response = (u16, &'static str, Vec<u8>);

/// One parsed request, in the shape a feature module needs.
///
/// `route` is the path with the query string removed, so a module can `match` on it without
/// re-parsing; `query` is kept because the SSE route has to accept `?token=` (a browser's
/// `EventSource` cannot set headers).
pub(crate) struct Request<'a> {
    pub method: &'a str,
    pub route: &'a str,
    pub query: &'a str,
    pub headers: &'a [(String, String)],
    pub body: &'a [u8],
}

impl Request<'_> {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The token this request carries: the `X-Aether-Token` header, or `?token=` for `EventSource`
    /// (which has no way to set a header at all).
    pub(crate) fn token(&self) -> Option<&str> {
        self.header("X-Aether-Token").or_else(|| self.query_param("token"))
    }

    pub(crate) fn query_param(&self, name: &str) -> Option<&str> {
        self.query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            (key == name).then_some(value)
        })
    }

    /// The body as JSON, or the 400 a caller deserves for an unparsable one.
    pub(crate) fn json(&self) -> Result<Value, Response> {
        if self.body.is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_slice(self.body).map_err(|error| {
            (
                400,
                "application/json",
                json!({ "error": format!("Invalid JSON body: {error}") })
                    .to_string()
                    .into_bytes(),
            )
        })
    }
}

/// Split `path` into `(route, query)`; the query is empty when there is no `?`.
pub(crate) fn split_path(path: &str) -> (&str, &str) {
    match path.split_once('?') {
        Some((route, query)) => (route, query),
        None => (path, ""),
    }
}

pub(crate) fn json_response(status: u16, payload: Value) -> Response {
    (
        status,
        "application/json",
        serde_json::to_vec(&payload).unwrap_or_default(),
    )
}

pub(crate) fn error_response(status: u16, message: impl Into<String>) -> Response {
    json_response(status, json!({ "error": message.into() }))
}

/// Whether this path belongs to the WP-19.1 control surface (and therefore needs the token).
pub(crate) fn owns(route: &str) -> bool {
    route == "/api/session"
        || route.starts_with("/api/session/")
        || route == "/api/ui"
        || route.starts_with("/api/ui/")
        || route == "/api/edit"
        || route == "/api/sketch/solve"
        || route == "/api/jobs"
        || route.starts_with("/api/jobs/")
}

/// The SSE route, which `handle_tcp_connection` must stream instead of answering once.
pub(crate) fn is_event_stream(route: &str) -> bool {
    route == "/api/session/events"
}

/// Route one request. `None` means "not ours" — `server.rs` keeps owning that path.
pub(crate) fn dispatch(backend: &LiveAppBackend, request: &Request<'_>) -> Option<Response> {
    if !owns(request.route) {
        return None;
    }
    // The control surface is closed by default.
    if !backend.hub.authorises(request.token()) {
        return Some(json_response(
            401,
            json!({
                "error": format!(
                    "missing or invalid X-Aether-Token; the live control surface requires the token this \
                     session published in {}",
                    backend
                        .hub
                        .session_file()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "<session file disabled>".to_string())
                ),
                "session_pid": backend.hub.pid(),
            }),
        ));
    }

    // A bodiless in-memory dispatch of the stream route: the endpoint exists and answers as an event
    // stream, but frames only travel on a real socket (see `handle_tcp_connection`).
    if is_event_stream(request.route) {
        return Some((200, "text/event-stream", Vec::new()));
    }

    for module in MODULES {
        if let Some(response) = module(backend, request) {
            return Some(response);
        }
    }
    Some(error_response(
        404,
        format!(
            "'{}' is a live control route but no handler claims it; see routes/mod.rs",
            request.route
        ),
    ))
}

/// The feature table. A new workbench appends its module here — nothing else in the dispatcher
/// changes, which is the whole point of the split.
type ModuleDispatch = fn(&LiveAppBackend, &Request<'_>) -> Option<Response>;

const MODULES: &[ModuleDispatch] = &[
    session::handle,
    ui::handle,
    edit::handle,
    sketch::handle,
    assembly::handle,
    drawing::handle,
    sheetmetal::handle,
    fea::handle,
    eval::handle,
];

// ---------------------------------------------------------------------------
// Applying a program: the one path every mutation goes through
// ---------------------------------------------------------------------------

/// What asking the kernel to evaluate a program produced.
pub(crate) struct Applied {
    pub source_code: String,
    pub snapshots: Vec<SnapshotRef>,
    pub evaluation: Value,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub doc_id: String,
    /// The transaction this change pushed, when the source really changed.
    pub transaction_pushed: bool,
}

impl Applied {
    pub fn to_json(&self) -> Value {
        json!({
            "doc_id": self.doc_id,
            "source_code": self.source_code,
            "step_count": self.snapshots.len(),
            "snapshots": self.snapshots.iter().map(SnapshotRef::to_json).collect::<Vec<_>>(),
            "undo_depth": self.undo_depth,
            "redo_depth": self.redo_depth,
            "transaction_pushed": self.transaction_pushed,
            "evaluation": self.evaluation,
        })
    }
}

/// The compact snapshot refs a document keeps (the heavy meshes stay in the kernel).
pub(crate) fn snapshot_refs(snapshots: &[aether_contracts::ConstructiveStepSnapshot]) -> Vec<SnapshotRef> {
    snapshots
        .iter()
        .map(|snapshot| SnapshotRef {
            step_index: snapshot.step_index,
            feature: snapshot.feature_name.clone(),
            op_kind: serde_json::to_value(snapshot.op_kind)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string))
                .unwrap_or_else(|| "Unknown".to_string()),
            volume_after_mm3: snapshot.volume_after_mm3,
            volume_delta_mm3: snapshot.volume_delta_mm3,
            watertight: snapshot.is_watertight,
        })
        .collect()
}

/// [`evaluate_with_kernel`] over an owned kernel handle, so a background job can call it from its own
/// thread without holding a borrow of the backend.
pub(crate) fn evaluate_with_kernel_arc(
    mcp: &std::sync::Arc<std::sync::Mutex<aether_mcp::server::AetherMcpServer>>,
    source: &str,
) -> Result<(Value, Vec<SnapshotRef>), String> {
    let mut srv = mcp.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let response = srv
        .handle_jsonrpc_request(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "aether_apply_code_patch",
                "arguments": { "source_code": source }
            }
        }))
        .unwrap_or(Value::Null);
    if let Some(reason) = crate::server::evaluation_failure_reason(Some(&response)) {
        return Err(reason);
    }
    Ok((response, snapshot_refs(&srv.state.snapshots)))
}

/// Refresh the hub's document after a **workspace-mutating** legacy route ran.
///
/// `POST /api/mcp` is the only door to several tools that rewrite the kernel workspace
/// (`aether_rollback_to_feature` truncates the program, `aether_apply_code_patch` replaces it).
/// Without this the hub would keep describing a document the kernel no longer holds — the exact
/// "two sources of truth" defect `SessionHub` was built to remove. It is called only when the
/// kernel's source really diverged, so a read-only tool call never bumps the document's generation
/// or puts an entry on the undo stack.
///
/// The recorded timeline is the **visible** one: while a rollback is active the kernel keeps the
/// whole last evaluation for addressability but `snapshots[..=rollback_step]` is what the workspace
/// really ends at (see `McpWorkspaceState::rollback_step`).
pub(crate) fn sync_from_workspace(
    hub: &SessionHub,
    doc_id: &str,
    source: &str,
    snapshots: &[aether_contracts::ConstructiveStepSnapshot],
    rollback_step: Option<usize>,
    origin: &str,
) {
    if source.trim().is_empty() {
        // An empty workspace is "no document", not "a document holding nothing".
        return;
    }
    let visible = match rollback_step {
        Some(step) if step + 1 < snapshots.len() => &snapshots[..=step],
        _ => snapshots,
    };
    let current = hub.ensure_document(doc_id);
    if current.source_code == source && current.snapshots.len() == visible.len() {
        return;
    }
    commit_evaluation(hub, doc_id, source, visible, origin);
}

/// Record an already-run evaluation as `doc_id`'s state.
///
/// Called by the legacy `POST /api/evaluate` arm, which owns its own kernel call (C1 compares that
/// arm's answer byte for byte, so it keeps its exact body). Everything after the kernel work —
/// document state, broadcast, history — goes through here so there is exactly one history.
///
/// **The first program a document ever holds is its origin, not an edit.** Undoing to "no source
/// at all" is not a state any caller can act on (it is indistinguishable from "this document was
/// never opened"), so it is not made undoable. Every later change is.
pub(crate) fn commit_evaluation(
    hub: &SessionHub,
    doc_id: &str,
    source: &str,
    snapshots: &[aether_contracts::ConstructiveStepSnapshot],
    origin: &str,
) {
    let before = DocCheckpoint::of(&hub.ensure_document(doc_id));
    let events = hub.record_evaluation(doc_id, source, snapshot_refs(snapshots), origin);
    for (name, payload) in events {
        hub.broadcast(name, payload);
    }
    let after = DocCheckpoint::of(&hub.ensure_document(doc_id));
    if !before.source_code.trim().is_empty() && before.source_code != after.source_code {
        hub.push_transaction(Transaction {
            label: format!("eval {doc_id}"),
            origin: origin.to_string(),
            doc_id: doc_id.to_string(),
            before,
            after,
        });
    }
}

/// Run `aether_apply_code_patch` on this backend's kernel and keep the whole snapshot list.
///
/// Returns the kernel's JSON-RPC response and the compact snapshot refs. A JSON-RPC error, an
/// explicit refusal or a transport failure is an `Err` carrying the kernel's **own sentence** — the
/// caller decides the HTTP status, this function never invents a success.
pub(crate) fn evaluate_with_kernel(
    backend: &LiveAppBackend,
    source: &str,
) -> Result<(Value, Vec<SnapshotRef>), String> {
    evaluate_with_kernel_arc(&backend.mcp, source)
}

/// Evaluate `source`, make it the document's state, broadcast the events, and push one transaction
/// when the source actually changed.
///
/// This is the single mutation path shared by `POST /api/evaluate`, `POST /api/edit` and
/// `ui undo`/`ui redo`. Having exactly one is what makes the unified Undo/Redo stack trustworthy: a
/// second path would be a second history.
pub(crate) fn apply_source(
    backend: &LiveAppBackend,
    hub: &SessionHub,
    doc_id: &str,
    source: &str,
    origin: &str,
    label: &str,
) -> Result<Applied, Response> {
    let before = DocCheckpoint::of(&hub.ensure_document(doc_id));
    let (evaluation, snapshots) = evaluate_with_kernel(backend, source)
        .map_err(|reason| error_response(422, format!("Evaluation failed: {reason}")))?;
    let events = hub.record_evaluation(doc_id, source, snapshots, origin);
    for (name, payload) in events {
        hub.broadcast(name, payload);
    }
    let after = DocCheckpoint::of(&hub.ensure_document(doc_id));
    // Same rule as `commit_evaluation`: the first program a document holds is its origin, so it is
    // not an undoable edit; a no-op rewrite is not an entry either.
    let source_changed = !before.source_code.trim().is_empty() && before.source_code != after.source_code;
    let transaction_pushed = if source_changed {
        hub.push_transaction(Transaction {
            label: label.to_string(),
            origin: origin.to_string(),
            doc_id: doc_id.to_string(),
            before,
            after: after.clone(),
        })
        .is_some()
    } else {
        false
    };
    Ok(Applied {
        source_code: after.source_code,
        snapshots: hub
            .document(doc_id)
            .map(|document| document.snapshots)
            .unwrap_or_default(),
        evaluation,
        undo_depth: hub.undo_depth(),
        redo_depth: hub.redo_depth(),
        doc_id: doc_id.to_string(),
        transaction_pushed,
    })
}

/// Restore one checkpoint (undo) or re-apply one (redo) and record the stack movement.
///
/// The stack entry only moves **after** the re-evaluation succeeded, so a restore the kernel refuses
/// leaves the history exactly where it was — an undo that silently ate the entry would lose work.
pub(crate) fn restore_checkpoint(
    backend: &LiveAppBackend,
    hub: &SessionHub,
    doc_id: &str,
    transaction: Transaction,
    direction: Direction,
) -> Result<Applied, Response> {
    let checkpoint = match direction {
        Direction::Undo => transaction.before.clone(),
        Direction::Redo => transaction.after.clone(),
    };
    let (evaluation, snapshots) = evaluate_with_kernel(backend, &checkpoint.source_code).map_err(|reason| {
        error_response(
            422,
            format!(
                "the {} could not be applied: the kernel refused the restored program — {reason}",
                direction.as_str()
            ),
        )
    })?;
    let events = hub.record_evaluation(doc_id, &checkpoint.source_code, snapshots, direction.as_str());
    for (name, payload) in events {
        hub.broadcast(name, payload);
    }
    match direction {
        Direction::Undo => hub.complete_undo(transaction),
        Direction::Redo => hub.complete_redo(transaction),
    };
    let after = DocCheckpoint::of(&hub.ensure_document(doc_id));
    Ok(Applied {
        source_code: after.source_code,
        snapshots: hub
            .document(doc_id)
            .map(|document| document.snapshots)
            .unwrap_or_default(),
        evaluation,
        undo_depth: hub.undo_depth(),
        redo_depth: hub.redo_depth(),
        doc_id: doc_id.to_string(),
        transaction_pushed: false,
    })
}

/// Which way a stack movement goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Undo,
    Redo,
}

impl Direction {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Undo => "undo",
            Self::Redo => "redo",
        }
    }
}

/// The document a request addresses (`doc_id`, defaulting to the hub's active document).
pub(crate) fn doc_id_of(hub: &SessionHub, body: &Value) -> String {
    body.get("doc_id")
        .and_then(Value::as_str)
        .filter(|doc_id| !doc_id.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| hub.active_doc_id())
}

/// Milliseconds since the session started — used by the receipts so a caller can tell a fresh
/// answer from a cached one without trusting a clock.
pub(crate) fn session_uptime_ms(hub: &SessionHub) -> u64 {
    now_ms().saturating_sub(hub.started_at_ms())
}
