//! W10.3 — the AI tool surface: `capabilities`, `mcp-call`, `mcp-stdio` (`docs/CLI_PLAN.md` §4.4).
//!
//! Three rules decide everything in this module:
//!
//! * **One source of truth for the tool menu.** `capabilities` is generated from
//!   [`aether_mcp::tools::list_mcp_tools`] — the exact function the MCP `tools/list` answer is built
//!   from (`aether_mcp::server::AetherMcpServer::handle_jsonrpc_request`) — so the CLI cannot
//!   advertise a tool the MCP server does not serve, or miss one it does. A hand-written second list
//!   is a divergence waiting for the next added tool.
//! * **One code path per call.** `mcp-call` posts a real JSON-RPC `tools/call` frame to
//!   `POST /api/mcp` through `LiveAppBackend::dispatch_http` — the same route the WebUI and an HTTP
//!   MCP client use (D-CLI-2). The CLI adds no tool logic, no argument rewriting and no result
//!   reshaping: `data` is the JSON-RPC `result` object verbatim, and `mcp-stdio` is the MCP stdio
//!   transport itself (`AetherMcpServer::run_stdio_loop`), not a re-implementation of it.
//! * **Refusals stay refusals.** A JSON-RPC `error` (unknown tool, rejected arguments) and a result
//!   that marks itself `isError: true` are exit code 3 with the kernel's own sentence copied into
//!   `error.reason` (§5.3: "JSON-RPC 工具错误"). A *malformed command line* — unparseable JSON
//!   arguments, a missing tool name, both an inline payload and `--args-file` — is a usage error
//!   (exit 2) because nothing reached the kernel: calling that a refusal would tell an AI to change
//!   a tool argument that was never sent.
//!
//! The failure envelope's `status` field keeps the HTTP status the route *actually* returned. A
//! JSON-RPC-level refusal travels over HTTP 200, so such an envelope reads `ok:false, status:200,
//! error.kind:"refused"` — the truthful pair. The process exit code, not that field, decides what an
//! AI does next (§5.3).

use serde_json::{json, Value};

use aether_mcp::server::AetherMcpServer;
use aether_mcp::tools::list_mcp_tools;

use super::{CliContext, CliOutcome, CommandSpec, Invocation};

pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "capabilities",
        summary: "List the MCP tool menu (name + description, and input_schema with --schema). Generated from aether_mcp::tools::list_mcp_tools(), so it cannot drift from the MCP `tools/list` answer.",
        usage: "aether-app capabilities [--schema] [--json] [--help] [--pretty|--compact]",
        flags: &["schema", "json", "pretty", "compact", "help"],
        phase: 3,
    },
    CommandSpec {
        name: "mcp-call",
        summary: "Call one MCP tool through POST /api/mcp with a JSON-RPC tools/call frame; data is the JSON-RPC `result` verbatim. A JSON-RPC error or an isError result is exit 3 with the kernel's own sentence in error.reason; malformed arguments are exit 2.",
        usage: "aether-app mcp-call <tool> [json-args] [--args-file <path>] [--help] [--pretty|--compact]",
        flags: &["args-file", "json", "pretty", "compact", "help"],
        phase: 3,
    },
    CommandSpec {
        name: "mcp-stdio",
        summary: "Run the MCP stdio transport (aliases the legacy --mcp-stdio flag): AetherMcpServer::new().run_stdio_loop(), blocking until stdin reaches EOF.",
        usage: "aether-app mcp-stdio [--help]",
        flags: &["help", "pretty", "compact"],
        phase: 3,
    },
];

pub(super) fn dispatch(command: &str, inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    match command {
        "capabilities" => capabilities(inv),
        "mcp-call" => mcp_call(inv, ctx),
        "mcp-stdio" => mcp_stdio(inv),
        other => CliOutcome::usage(format!("command '{other}' is not implemented by the ai module")),
    }
}

// ---------------------------------------------------------------------------
// capabilities
// ---------------------------------------------------------------------------

/// `capabilities [--schema]`: the MCP tool menu, from the one function that owns it.
///
/// `--schema` adds `input_schema` per tool. Without it the payload stays small — an AI that only
/// needs to know *which* tools exist pays for names and descriptions, not for 29 JSON Schemas.
fn capabilities(inv: &Invocation) -> CliOutcome {
    if inv.has("help") {
        return self_help("capabilities");
    }
    let with_schema = inv.has("schema");

    let tools: Vec<Value> = list_mcp_tools()
        .into_iter()
        .map(|spec| {
            let mut entry = json!({ "name": spec.name, "description": spec.description });
            if with_schema {
                entry["input_schema"] = spec.input_schema;
            }
            entry
        })
        .collect();

    CliOutcome::ok(json!({
        // The count is measured from the list the caller receives, never from a constant: an
        // advertised 29 that disagrees with the emitted entries would be a fabricated fact.
        "tool_count": tools.len(),
        "schema_included": with_schema,
        "tools": tools,
    }))
}

// ---------------------------------------------------------------------------
// mcp-call
// ---------------------------------------------------------------------------

/// `mcp-call <tool> [json-args] [--args-file <path>]`: one JSON-RPC `tools/call` round trip.
fn mcp_call(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    if inv.has("help") {
        return self_help("mcp-call");
    }
    let Some(tool) = inv.positional(0) else {
        return CliOutcome::usage(
            "mcp-call needs a tool name: `aether-app mcp-call <tool> [json-args] [--args-file <path>]` \
             (run `aether-app capabilities` for the menu)",
        );
    };
    if tool.trim().is_empty() {
        return CliOutcome::usage("mcp-call was given an empty tool name; run `aether-app capabilities` for the menu");
    }
    if let Some(extra) = inv.positional(2) {
        return CliOutcome::usage(format!(
            "mcp-call takes at most two positional arguments (<tool> [json-args]); the third was '{extra}'"
        ));
    }

    let arguments = match (inv.positional(1), inv.value("args-file")) {
        (Some(_), Some(_)) => {
            return CliOutcome::usage(
                "an inline json-args payload and --args-file are mutually exclusive: pass exactly one of them",
            )
        }
        (Some(text), None) => match parse_arguments(text) {
            Ok(arguments) => arguments,
            Err(reason) => return CliOutcome::usage(reason),
        },
        (None, Some(path)) => match std::fs::read_to_string(path) {
            // A file that cannot be read is a *usage* error, matching `read_source`'s `--file`
            // handling (§5.3 lists a non-existent file under usage).
            Err(error) => return CliOutcome::usage(format!("cannot read --args-file `{path}`: {error}")),
            Ok(text) => match parse_arguments(&text) {
                Ok(arguments) => arguments,
                Err(reason) => return CliOutcome::usage(format!("--args-file `{path}`: {reason}")),
            },
        },
        // No payload at all is the documented empty argument object, not an implicit "use defaults
        // for everything you can think of": `{}` is what the MCP client would send.
        (None, None) => json!({}),
    };

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": tool, "arguments": arguments },
    });
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => return CliOutcome::kernel(format!("cannot encode the JSON-RPC tools/call frame: {error}")),
    };

    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", "/api/mcp", &body);
    interpret_jsonrpc(status, &response)
}

/// Parse the `json-args` payload (inline or from `--args-file`).
///
/// Valid JSON that is *not* an object is rejected: JSON-RPC 2.0 requires `params` to be a
/// structured value, and every tool in `list_mcp_tools()` declares an object `input_schema`. Passing
/// an array through would let the tool's own `args["x"]` indexing turn it into silent all-`null`
/// arguments — a wrong answer instead of a refusal.
fn parse_arguments(text: &str) -> Result<Value, String> {
    if text.trim().is_empty() {
        return Err("the json-args payload is empty; pass `{}` (or omit it) to call with no arguments".to_string());
    }
    let value: Value = serde_json::from_str(text).map_err(|error| format!("json-args is not valid JSON: {error}"))?;
    if !value.is_object() {
        return Err(format!(
            "json-args must be a JSON object (the MCP `arguments` value), got a JSON {}: {text}",
            json_kind(&value)
        ));
    }
    Ok(value)
}

/// The JSON type name of `value`, for an error sentence a human can act on.
fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Map one `POST /api/mcp` answer onto the CLI contract.
///
/// * a JSON-RPC `error` object → `Refused` (exit 3), `error.message` verbatim, code in `detail`;
/// * `result.isError == true` → `Refused` (exit 3), `content[0].text` verbatim (the tool's own
///   sentence); a result that marks itself broken but carries no text falls back to its compact
///   JSON, never to an invented message;
/// * any other `result` → `Ok` with the result object untouched;
/// * a non-2xx route answer keeps `kernel.rs`'s split: 4xx refused, 5xx kernel fault;
/// * a body that is not JSON, or one with neither `result` nor `error`, is a kernel fault (exit 4) —
///   the CLI would have nothing honest to put in `data`.
fn interpret_jsonrpc(status: u16, body: &[u8]) -> CliOutcome {
    let envelope: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(error) => {
            let preview: String = String::from_utf8_lossy(body).chars().take(200).collect();
            return CliOutcome::kernel(format!(
                "POST /api/mcp answered HTTP {status} with a body that is not JSON ({error}); \
                 first bytes: {preview:?}"
            ));
        }
    };

    if !(200..300).contains(&status) {
        // `POST /api/mcp` reports a request-level problem as `{"error": "<sentence>"}` (a string);
        // keep both spellings so this stays correct if the route ever returns an object.
        let reason = jsonrpc_sentence(&envelope).unwrap_or_else(|| {
            let text = String::from_utf8_lossy(body).trim().to_string();
            if text.is_empty() {
                format!("POST /api/mcp answered HTTP {status} with an empty body")
            } else {
                text
            }
        });
        if status >= 500 {
            let mut outcome = CliOutcome::kernel(reason);
            outcome.detail = Some(format!("kernel_status={status}"));
            return outcome;
        }
        let mut outcome = CliOutcome::refused(status, reason, Some(format!("kernel_status={status}")));
        outcome.data = envelope;
        return outcome;
    }

    if let Some(error) = envelope.get("error") {
        let reason = jsonrpc_sentence(&envelope).unwrap_or_else(|| error.to_string());
        let detail = error
            .get("code")
            .and_then(Value::as_i64)
            .map(|code| format!("jsonrpc_error_code={code}; http_status={status}"));
        let mut outcome = CliOutcome::refused(status, reason, detail);
        outcome.data = envelope;
        return outcome;
    }

    let Some(result) = envelope.get("result") else {
        return CliOutcome::kernel(format!(
            "the /api/mcp answer carried neither `result` nor `error`: {}",
            compact(&envelope)
        ));
    };

    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        let reason = result
            .get("content")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|item| item.get("text"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| compact(result));
        let mut outcome = CliOutcome::refused(
            status,
            reason,
            Some(format!("jsonrpc_result_is_error=true; http_status={status}")),
        );
        outcome.data = result.clone();
        return outcome;
    }

    // `supported: false` is the kernel saying "this build cannot do it" (the MCP tools use that flag
    // for library-only or unwired capabilities). Reporting it as `ok: true` would be exactly the
    // "returned success but did nothing" failure the CLI contract forbids — and it would contradict
    // the W10.4 selection commands, which already refuse the same answer. Exit code 3, kernel's own
    // sentence in `reason`.
    if result.get("supported").and_then(Value::as_bool) == Some(false) {
        let reason = result
            .get("reason")
            .and_then(Value::as_str)
            .or_else(|| result.get("message").and_then(Value::as_str))
            .map(str::to_string)
            .unwrap_or_else(|| format!("the kernel reported supported=false: {}", compact(result)));
        let mut outcome = CliOutcome::refused(
            status,
            reason,
            Some(format!("mcp_result_supported=false; http_status={status}")),
        );
        outcome.data = result.clone();
        return outcome;
    }

    CliOutcome::ok_status(status, result.clone())
}

/// The kernel's own refusal sentence inside a JSON-RPC envelope, if it carries one.
///
/// Both shapes occur: JSON-RPC `error.message` (tool refusals) and the route's flat
/// `{"error": "<sentence>"}` (a request-level problem, sent with HTTP 400).
fn jsonrpc_sentence(envelope: &Value) -> Option<String> {
    let error = envelope.get("error")?;
    if let Some(sentence) = error.get("message").and_then(Value::as_str) {
        return Some(sentence.to_string());
    }
    if let Some(sentence) = error.as_str() {
        return Some(sentence.to_string());
    }
    // Neither `error.message` nor a bare string: the object itself is the only honest evidence.
    Some(compact(error))
}

/// `value` as compact JSON (`Display` never fails and never allocates a second error path).
fn compact(value: &Value) -> String {
    value.to_string()
}

// ---------------------------------------------------------------------------
// mcp-stdio
// ---------------------------------------------------------------------------

/// `mcp-stdio`: the legacy `--mcp-stdio` flag as a subcommand word (§4.3 "给 AI 客户端直接接").
///
/// It is the transport itself — `AetherMcpServer::new().run_stdio_loop()` — so stdout carries
/// JSON-RPC responses, not a CLI envelope. After the loop ends (stdin EOF) the outcome deliberately
/// emits **zero bytes**: writing an envelope there would append non-protocol text to a stream an MCP
/// client was reading. The exit code is the honest result: 0 for a clean EOF, 5 for an IO failure.
fn mcp_stdio(inv: &Invocation) -> CliOutcome {
    if inv.has("help") {
        return self_help("mcp-stdio");
    }
    let mut server = AetherMcpServer::new();
    match server.run_stdio_loop() {
        Ok(()) => {
            let mut outcome = CliOutcome::ok(Value::Null);
            outcome.binary = Some((Vec::new(), "application/json"));
            outcome
        }
        Err(error) => CliOutcome::io(format!(
            "mcp-stdio: the stdio JSON-RPC loop ended with an IO error: {error}"
        )),
    }
}

// ---------------------------------------------------------------------------
// `--help` for the three commands above
// ---------------------------------------------------------------------------

/// `--help` for a command in this module: the same catalogue entry `help --json` publishes, as
/// human text on the raw stdout channel (the documented non-JSON exception, §5.4).
///
/// It is answered *before* any kernel work, so `mcp-stdio --help` can never start the blocking stdio
/// loop and `capabilities --help` never builds a backend.
fn self_help(command: &str) -> CliOutcome {
    let mut text = format!("aether-app {command}\n");
    if let Some(spec) = COMMANDS.iter().find(|spec| spec.name == command) {
        text.push_str(&format!(
            "\n  {}\n\n  usage: {}\n  flags: {}\n  phase: {}\n",
            spec.summary,
            spec.usage,
            spec.flags
                .iter()
                .map(|flag| format!("--{flag}"))
                .collect::<Vec<_>>()
                .join(", "),
            spec.phase,
        ));
    }
    let mut outcome = CliOutcome::ok(Value::Null);
    outcome.binary = Some((text.into_bytes(), "text/plain; charset=utf-8"));
    outcome
}
