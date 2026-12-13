//! WP-19.1 — the GUI's state mirror and the command/ack round trip.
//!
//! ## The two directions of the bus
//!
//! * **GUI → hub** (`POST /api/ui/state`): the client reports what the human is looking at — camera,
//!   display style, stage, active tab, the TNP ids that are selected, the live sketch DOF, which
//!   panels are open. `aether --live ui state` reads this record, which is how an AI learns which
//!   fillet face the human just clicked without a single screenshot.
//! * **hub → GUI** (`POST /api/ui/command`): a caller asks for a UI change. The hub mints a `cmd_id`,
//!   pushes a `ui_command` event, and **blocks** until `POST /api/ui/ack` arrives with that id. A
//!   command nobody acks is a `504` naming the missing ack — never a silent success.
//!
//! `undo` / `redo` are the deliberate exception: they are executed by the hub itself, because the
//! transaction stack lives in Rust ([`crate::session_hub`]). If the GUI owned the stack, `Ctrl+Z` and
//! `aether ui undo` would be two different histories and the plan's whole point would be lost.
//!
//! ## Who is trusted with what
//!
//! The ack carries the client's *post-execution* mirror, and the hub adopts it. The hub does not
//! second-guess a client's report of its own viewport (it has no other source), but it does require
//! the ack to name a command **it issued**, so an ack can never create state out of nothing.

use serde_json::{json, Value};

use super::{doc_id_of, error_response, json_response, restore_checkpoint, Direction, Request, Response};
use crate::server::LiveAppBackend;
use crate::session_hub::{default_session_file, ACK_TIMEOUT};

/// Command kinds the hub executes itself (no GUI needed). Everything else is forwarded.
const HUB_COMMANDS: &[&str] = &["undo", "redo", "state"];

pub(crate) fn handle(backend: &LiveAppBackend, request: &Request<'_>) -> Option<Response> {
    match (request.method, request.route) {
        ("GET", "/api/ui/state") => Some(ui_state(backend)),
        ("POST", "/api/ui/state") => Some(update_ui_state(backend, request)),
        ("POST", "/api/ui/command") => Some(run_command(backend, request)),
        ("POST", "/api/ui/ack") => Some(acknowledge(backend, request)),
        _ => None,
    }
}

/// `GET /api/ui/state`: the mirror, the last ack, and how many commands are waiting for one.
fn ui_state(backend: &LiveAppBackend) -> Response {
    json_response(
        200,
        json!({
            "data": {
                "ui_state": backend.hub.ui_state().to_json(),
                "last_ack": backend.hub.last_ack(),
                "pending_commands": backend.hub.pending_commands(),
                "doc_id": backend.hub.active_doc_id(),
            }
        }),
    )
}

/// `POST /api/ui/state`: the GUI reports its viewport. Keys that are absent keep their value.
fn update_ui_state(backend: &LiveAppBackend, request: &Request<'_>) -> Response {
    let body = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    // Accept both `{…ui fields…}` and the explicit `{"ui_state": {…}}` wrapper WP-19.2 may send.
    let patch = match body.get("ui_state") {
        Some(inner) => inner.clone(),
        None => body,
    };
    match backend.hub.set_ui_state(&patch) {
        Ok(mirror) => {
            backend.hub.broadcast(
                "ui_state_updated",
                json!({ "doc_id": backend.hub.active_doc_id(), "ui_state": mirror.to_json() }),
            );
            json_response(
                200,
                json!({
                    "data": {
                        "ui_state": mirror.to_json(),
                        "doc_id": backend.hub.active_doc_id(),
                    }
                }),
            )
        }
        Err(reason) => error_response(400, format!("the UI mirror was not updated: {reason}")),
    }
}

/// `POST /api/ui/command`: execute a hub command, or publish a UI command and wait for its ack.
fn run_command(backend: &LiveAppBackend, request: &Request<'_>) -> Response {
    let body = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    let Some(kind) = body.get("kind").and_then(Value::as_str) else {
        return error_response(
            400,
            "POST /api/ui/command needs a string field 'kind' (camera/style/section/stage/panel/tab/\
             select/exec/screenshot/undo/redo/state)",
        );
    };

    if HUB_COMMANDS.contains(&kind) {
        return run_hub_command(backend, kind, &body);
    }

    // Everything else is a real GUI action: publish it and block for the ack.
    let wait_ms = match body.get("wait_ms") {
        None | Some(Value::Null) => ACK_TIMEOUT.as_millis() as u64,
        Some(value) => match value.as_u64() {
            Some(ms) if ms > 0 => ms.min(ACK_TIMEOUT.as_millis() as u64),
            _ => {
                return error_response(
                    400,
                    format!(
                        "'wait_ms' must be a positive integer no larger than {} (the plan's ack bound)",
                        ACK_TIMEOUT.as_millis()
                    ),
                )
            }
        },
    };
    // `command` is the body minus the hub's own control keys: what the GUI receives must be exactly
    // what the caller asked for, not a paraphrase.
    let mut command = body.clone();
    if let Value::Object(fields) = &mut command {
        fields.remove("wait_ms");
        fields.remove("doc_id");
        fields.remove("origin");
    }
    let (cmd_id, receipt) = backend.hub.issue_ui_command();
    let doc_id = doc_id_of(&backend.hub, &body);
    backend.hub.broadcast(
        "ui_command",
        json!({
            "cmd_id": cmd_id,
            "doc_id": doc_id,
            "command": command,
            "ack_with": { "path": "/api/ui/ack", "fields": ["cmd_id", "executed", "ui_state"] },
            "wait_ms": wait_ms,
        }),
    );

    match receipt.recv_timeout(std::time::Duration::from_millis(wait_ms)) {
        Ok(ack) => json_response(
            200,
            json!({
                "data": {
                    "cmd_id": cmd_id,
                    "doc_id": doc_id,
                    "ack": ack,
                    "ui_state": backend.hub.ui_state().to_json(),
                }
            }),
        ),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            // Withdraw the waiter so a late ack cannot be mistaken for a successful one.
            backend.hub.cancel_ui_command(&cmd_id);
            error_response(
                504,
                format!(
                    "ui_command '{kind}' with cmd_id '{cmd_id}' was published to {} connected client(s) \
                     but no ack arrived within {wait_ms} ms; the command was NOT executed. Start the \
                     workbench ({}) or raise wait_ms (max {} ms).",
                    backend.hub.subscriber_count(),
                    default_session_file()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "<session file disabled>".to_string()),
                    ACK_TIMEOUT.as_millis()
                ),
            )
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            backend.hub.cancel_ui_command(&cmd_id);
            error_response(
                502,
                format!("ui_command '{kind}' with cmd_id '{cmd_id}' lost its ack channel before the client answered"),
            )
        }
    }
}

/// `undo` / `redo` / `state`: executed by the hub, because the hub owns the stack and the mirror.
fn run_hub_command(backend: &LiveAppBackend, kind: &str, body: &Value) -> Response {
    if kind == "state" {
        return json_response(
            200,
            json!({
                "data": {
                    "ui_state": backend.hub.ui_state().to_json(),
                    "doc_id": backend.hub.active_doc_id(),
                    "executed_by": "hub",
                    "undo_depth": backend.hub.undo_depth(),
                    "redo_depth": backend.hub.redo_depth(),
                }
            }),
        );
    }
    let doc_id = doc_id_of(&backend.hub, body);
    let (direction, taken) = match kind {
        "redo" => (Direction::Redo, backend.hub.take_redo(&doc_id)),
        _ => (Direction::Undo, backend.hub.take_undo(&doc_id)),
    };
    let transaction = match taken {
        Ok(transaction) => transaction,
        Err(reason) => return error_response(409, reason),
    };
    let label = transaction.label.clone();
    match restore_checkpoint(backend, &backend.hub, &doc_id, transaction, direction) {
        Ok(applied) => {
            let mut data = applied.to_json();
            data["executed_by"] = json!("hub");
            data["action"] = json!(direction.as_str());
            data["restored_transaction"] = json!(label);
            json_response(200, json!({ "data": data }))
        }
        Err(response) => response,
    }
}

/// `POST /api/ui/ack`: the GUI's receipt for one `ui_command`.
fn acknowledge(backend: &LiveAppBackend, request: &Request<'_>) -> Response {
    let body = match request.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    let Some(cmd_id) = body.get("cmd_id").and_then(Value::as_str) else {
        return error_response(
            400,
            "POST /api/ui/ack needs the string field 'cmd_id' the hub issued in the ui_command event",
        );
    };
    let executed = match body.get("executed") {
        None => {
            return error_response(
                400,
                "POST /api/ui/ack needs the boolean field 'executed': an ack must say what the client \
                 actually did, and 'no answer' is not the same as 'done'",
            )
        }
        Some(value) => match value.as_bool() {
            Some(executed) => executed,
            None => return error_response(400, "'executed' must be a boolean"),
        },
    };

    // Validate the mirror here so a malformed one is a 400 rather than a 409 "unknown cmd_id"; the
    // hub then adopts it, in the same lock that wakes the blocked caller
    // (`SessionHub::complete_ui_command`), so "the ack was accepted" and "the mirror is current" can
    // never be observed out of order.
    if let Some(mirror) = body.get("ui_state") {
        let mut probe = backend.hub.ui_state();
        if let Err(reason) = probe.merge(mirror) {
            return error_response(400, format!("the ack's ui_state was refused: {reason}"));
        }
    }
    let mut ack = body.clone();
    ack["acknowledged_at_ms"] = json!(crate::session_hub::now_ms());
    ack["executed"] = json!(executed);
    match backend.hub.complete_ui_command(cmd_id, &ack) {
        Ok(receipt) => {
            let state = backend.hub.ui_state().to_json();
            backend.hub.broadcast(
                "ui_state_updated",
                json!({ "doc_id": backend.hub.active_doc_id(), "ui_state": state }),
            );
            json_response(
                200,
                json!({
                    "data": {
                        "cmd_id": cmd_id,
                        "ack": receipt,
                        "ui_state": state,
                    }
                }),
            )
        }
        Err(reason) => error_response(409, reason),
    }
}
