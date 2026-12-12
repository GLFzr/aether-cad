//! W10.2 — the Phase-2 delivery commands: `export`, `import`, `serve`.
//!
//! Scope (`docs/CLI_PLAN.md` §4.3): the three commands that turn an evaluated program into a
//! deliverable and back again. Each one is a thin, honest shell around the shipped HTTP routes, so
//! the CLI and the WebUI/HTTP path answer from the same function (D-CLI-2) and cannot drift:
//!
//! * `export <kind>` — `read_source` → `POST /api/evaluate` (`include_mesh: false`) →
//!   `POST /api/export/<kind>` → the response body **is** the artifact. It is written through
//!   [`super::write_atomic`] (a temporary file in the same directory, then one rename), so a
//!   non-zero exit code always means "the destination was not replaced" — `--out` never leaves a
//!   half-written file that a later reader would mistake for a real export (D-CLI-6).
//! * `import <fmt> <path>` — one `POST /api/import/<fmt>` with `{"path": ...}`. `data` is the
//!   kernel's own response (`activated` / `summary` / volume / schema …), never rewritten.
//! * `serve` — the blocking HTTP + embedded-UI server on the legacy port (default 7878).
//!
//! Contract details this module owns:
//!
//! * an unknown export kind / import format is a **usage** error (exit 2) *before* the kernel is
//!   touched: the documented kind list is the CLI's own, so a typo must not become a kernel 400;
//! * a kernel answer that is not 2xx is transmitted unchanged: `error.reason` is the kernel's own
//!   sentence (§5.3: 4xx → exit 3 "refused", 5xx → exit 4 "kernel fault"), and the kernel's body is
//!   kept in `data` so the evidence behind the refusal is not thrown away;
//! * `data` for a successful export is `{kind, path, bytes, sha256, part_name, content_type}`;
//!   `part_name` is JSON `null` when `--part-name` was omitted (the kernel then applies its own
//!   default, which is *not* reported back as if the caller had asked for it), and `path` is `null`
//!   for `--stdout`, where stdout carries the raw bytes and **no** JSON envelope.
//!
//! `serve` is deliberately the one command with no automated end-to-end test: it blocks forever, so
//! tests assert its self-description and its argument validation instead of opening a socket.

use serde_json::{json, Value};

use crate::server::LiveAppBackend;

use super::{read_source, sha256_hex, write_atomic, CliContext, CliOutcome, CommandSpec, Invocation};

/// Every channel `POST /api/export/<kind>` serves (`crates/aether-app/src/server.rs`, the
/// `("/api/export/<kind>")` arm). The list lives here — not derived from the kernel — because a
/// kind outside it must be a usage error that names the valid kinds, not a kernel 400.
const EXPORT_KINDS: &[&str] = &[
    "stp",
    "step",
    "igs",
    "iges",
    "dxf",
    "hlr_dxf",
    "hlr_svg",
    "stl",
    "drawing_dxf",
    "drawing_svg",
];

/// Every route `POST /api/import/<fmt>` serves.
const IMPORT_FORMATS: &[&str] = &["stp", "step", "dxf", "iges", "igs"];

/// The port the web UI bundle bakes in at Vite build time (`VITE_BACKEND_URL`); `serve` defaults to
/// it so the packaged workbench works without any flags.
const DEFAULT_SERVE_PORT: u16 = 7878;

pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "export",
        summary: "Evaluate an AetherScript program, then export the active solid through POST /api/export/<kind> and write the bytes atomically to --out (or to --stdout). Reports kind/path/bytes/sha256/part_name.",
        usage: "aether-app export <kind> (--source \"<dsl>\" | --source - | --file <path>) (--out <path> | --stdout) [--part-name <n>] [--pretty|--compact]",
        flags: &["out", "stdout", "part-name", "source", "file", "json", "pretty", "compact"],
        phase: 2,
    },
    CommandSpec {
        name: "import",
        summary: "Import a STEP/DXF/IGES file through POST /api/import/<fmt> and return the kernel response verbatim (activated, summary, volume, schema …). A refused payload exits 3 with the kernel's own reason.",
        usage: "aether-app import <fmt> <path> [--pretty|--compact]",
        flags: &["json", "pretty", "compact"],
        phase: 2,
    },
    CommandSpec {
        name: "serve",
        summary: "Run the blocking HTTP kernel server plus the embedded Workbench UI on 127.0.0.1:<port> (default 7878). The legacy `--serve <port> [--ui] [--open]` form keeps working.",
        usage: "aether-app serve [--port <n>] [--ui] [--open]",
        flags: &["port", "ui", "open"],
        phase: 2,
    },
];

pub(super) fn dispatch(command: &str, inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let Some(spec) = COMMANDS.iter().find(|spec| spec.name == command) else {
        return CliOutcome::usage(format!("command '{command}' is not implemented by the delivery module"));
    };
    // `export --help` / `import --help` / `serve --help`: the same self-description `help <cmd>`
    // prints, so a caller that only knows the subcommand can still discover its flags.
    if inv.has("help") {
        return command_help(spec);
    }
    match command {
        "export" => export(inv, ctx),
        "import" => import(inv, ctx),
        "serve" => serve(inv),
        other => CliOutcome::usage(format!("command '{other}' is not implemented by the delivery module")),
    }
}

/// Human-readable self-description of one delivery command (`<command> --help`).
fn command_help(spec: &CommandSpec) -> CliOutcome {
    let text = format!(
        "aether-app {} — {}\n  usage: {}\n  flags: {}\n  phase: {}\n",
        spec.name,
        spec.summary,
        spec.usage,
        spec.flags
            .iter()
            .map(|flag| format!("--{flag}"))
            .collect::<Vec<_>>()
            .join(", "),
        spec.phase,
    );
    let mut outcome = CliOutcome::ok(Value::Null);
    outcome.binary = Some((text.into_bytes(), "text/plain; charset=utf-8"));
    outcome
}

// ---------------------------------------------------------------------------
// export
// ---------------------------------------------------------------------------

/// `export <kind>`: evaluate, export, write. Both steps run against **the same** [`CliContext`]
/// backend, which is what makes the export describe the program the caller just sent.
fn export(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let Some(kind) = inv.positional(0) else {
        return CliOutcome::usage(format!(
            "export needs a kind: `aether-app export <kind> ...`; kinds: {}",
            EXPORT_KINDS.join(", ")
        ));
    };
    if !EXPORT_KINDS.contains(&kind) {
        return CliOutcome::usage(format!(
            "'{kind}' is not an export kind the kernel serves; kinds: {}",
            EXPORT_KINDS.join(", ")
        ));
    }

    // `--part-name` without a value would silently fall back to the kernel default, which is
    // indistinguishable from "the caller asked for the default": reject the dangling flag instead.
    let part_name = if inv.has("part-name") {
        match inv.value("part-name") {
            Some(name) => Some(name),
            None => {
                return CliOutcome::usage(
                    "--part-name needs a value: `--part-name <name>` (omit the flag to use the kernel default)",
                )
            }
        }
    } else {
        None
    };

    // The program is required: `export` is a *one-shot* command (D-CLI-4), so without a source this
    // backend would hold no snapshots and the kernel's "nothing evaluated yet" 409 would describe a
    // state the caller never had a chance to reach.
    let source = match read_source(inv) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };

    // Evaluate first: a program the kernel rejects must be reported *as that rejection*, before any
    // destination argument is discussed. It is also the only order that makes
    // `export stp --source "let a = "` (no --out) report the syntax error rather than a usage error.
    if let Some(refusal) = evaluate(ctx, &source) {
        return refusal;
    }

    let to_stdout = inv.has("stdout");
    let destination = inv.value("out");
    if destination.is_some() && to_stdout {
        return CliOutcome::usage("--out and --stdout are mutually exclusive: pass exactly one of them");
    }
    if destination.is_none() && inv.has("out") {
        return CliOutcome::usage("--out needs a value: `aether-app export <kind> ... --out <path>`");
    }
    if destination.is_none() && !to_stdout {
        return CliOutcome::usage(
            "export needs a destination: `--out <path>` (or `--stdout` for the raw bytes on stdout)",
        );
    }

    // `part_name` is forwarded only when the caller asked for it; otherwise the body is `{}` and the
    // kernel applies its own default (`AetherPart`). Sending `"part_name": null` instead would look
    // like a caller decision in the request log.
    let request = match part_name {
        Some(name) => json!({ "part_name": name }),
        None => json!({}),
    };
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => return CliOutcome::kernel(format!("cannot encode the /api/export request body: {error}")),
    };

    let path = format!("/api/export/{kind}");
    let (status, content_type, bytes) = ctx.backend().dispatch_http("POST", &path, &body);
    if !(200..300).contains(&status) {
        // The kernel's own refusal (409 nothing evaluated / 501 channel unavailable / 502 export
        // tool failure). Transmitted unchanged, with its body kept in `data`.
        return interpret(status, &bytes);
    }
    if bytes.is_empty() {
        // `server.rs` already turns an empty channel into 501. If that ever changed, a 2xx with zero
        // bytes would be reported as a successful export of nothing — refuse instead.
        return CliOutcome::kernel(format!(
            "the kernel answered HTTP {status} for the {kind} channel with 0 bytes; a zero-byte export is not a \
             deliverable and is not reported as one"
        ));
    }

    let digest = sha256_hex(&bytes);
    let part_name_json = part_name.map_or(Value::Null, |name| Value::String(name.to_string()));
    if let Some(destination) = destination {
        let target = std::path::Path::new(destination);
        if let Err(error) = write_atomic(target, &bytes) {
            // `write_atomic` removed its temporary file: nothing was replaced, nothing was left over.
            return CliOutcome::io(format!("cannot write the {kind} export to `{destination}`: {error}"));
        }
        return CliOutcome::ok(json!({
            "kind": kind,
            "path": destination,
            "bytes": bytes.len(),
            "sha256": digest,
            "part_name": part_name_json,
            "content_type": content_type,
        }));
    }

    // `--stdout`: the JSON envelope is *not* written; stdout carries the artifact bytes only (§5.4).
    // `path` is null because no file was produced, and the envelope's `data` is still built so the
    // outcome describes itself for any caller that inspects it in-process.
    let mut outcome = CliOutcome::ok(json!({
        "kind": kind,
        "path": Value::Null,
        "bytes": bytes.len(),
        "sha256": digest,
        "part_name": part_name_json,
        "content_type": content_type,
    }));
    outcome.binary = Some((bytes, content_type));
    outcome
}

/// One `POST /api/evaluate` round trip (`include_mesh: false`: the export channels never need the
/// tessellation, and a 29-step mesh payload is tens of megabytes).
///
/// `None` = the program evaluated and the workspace now holds it. `Some(outcome)` is the finished
/// refusal, ready to be returned as-is.
fn evaluate(ctx: &mut CliContext, source: &str) -> Option<CliOutcome> {
    let request = json!({ "source_code": source, "include_mesh": false });
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => {
            return Some(CliOutcome::kernel(format!(
                "cannot encode the /api/evaluate request body: {error}"
            )))
        }
    };
    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", "/api/evaluate", &body);
    if (200..300).contains(&status) {
        return None;
    }
    Some(interpret(status, &response))
}

// ---------------------------------------------------------------------------
// import
// ---------------------------------------------------------------------------

/// `import <fmt> <path>`: one kernel round trip, `data` verbatim.
fn import(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let Some(fmt) = inv.positional(0) else {
        return CliOutcome::usage(format!(
            "import needs a format and a path: `aether-app import <fmt> <path>`; formats: {}",
            IMPORT_FORMATS.join(", ")
        ));
    };
    if !IMPORT_FORMATS.contains(&fmt) {
        return CliOutcome::usage(format!(
            "'{fmt}' is not an import format the kernel serves; formats: {}",
            IMPORT_FORMATS.join(", ")
        ));
    }
    let Some(path_argument) = inv.positional(1) else {
        return CliOutcome::usage(format!("import {fmt} needs a path: `aether-app import {fmt} <path>`"));
    };

    // The file is read by the *kernel*, not by the CLI: whether the path is readable and whether the
    // bytes are a valid payload are the kernel's answers to give, and they must reach the caller
    // verbatim (`error.reason`). Pre-checking existence here would replace a precise reader
    // diagnosis ("the STEP payload carries no readable FILE_SCHEMA declaration …") with a guess.
    let request = json!({ "path": path_argument });
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => return CliOutcome::kernel(format!("cannot encode the /api/import request body: {error}")),
    };
    let route = format!("/api/import/{fmt}");
    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", &route, &body);
    interpret(status, &response)
}

// ---------------------------------------------------------------------------
// serve
// ---------------------------------------------------------------------------

/// `serve [--port <n>] [--ui] [--open]`: the blocking HTTP + embedded-UI server.
///
/// This is the one command that keeps the legacy network surface (`docs/CLI_PLAN.md` D-CLI-2: `serve`
/// stays HTTP so the WebUI and external clients keep working). It blocks until the listener fails,
/// so its output is human-facing: the banners go to **stderr** to keep stdout clean for the one JSON
/// document the CLI contract reserves for it. (`serve_blocking` itself prints one startup line to
/// stdout — that is the legacy server's own announcement, not something this module can move.)
fn serve(inv: &Invocation) -> CliOutcome {
    let port = if inv.has("port") {
        let Some(raw_port) = inv.value("port") else {
            return CliOutcome::usage("--port needs a value: `aether-app serve --port <n>`");
        };
        match raw_port.parse::<u16>() {
            Ok(port) => port,
            Err(_) => {
                return CliOutcome::usage(format!(
                    "--port '{raw_port}' is not a TCP port (expected an integer in 0..=65535)"
                ))
            }
        }
    } else {
        DEFAULT_SERVE_PORT
    };

    let url = format!("http://127.0.0.1:{port}/");
    eprintln!("aether-app serve: AETHER-CAD kernel + embedded Workbench UI on {url} (blocking; Ctrl+C stops it)");
    if inv.has("ui") {
        // `--ui` is accepted for symmetry with the legacy spelling; the UI is already served at `/`.
        eprintln!("aether-app serve: --ui acknowledged — the Workbench UI is embedded in this binary at `/`");
    }
    if port != DEFAULT_SERVE_PORT {
        eprintln!(
            "aether-app serve: note — the prebuilt UI bundle bakes its API base as http://127.0.0.1:{DEFAULT_SERVE_PORT} \
             at Vite build time; on port {port} the UI loads but its kernel calls keep targeting {DEFAULT_SERVE_PORT}"
        );
    }
    if inv.has("open") {
        // Deliberately not implemented here: opening a browser belongs to the legacy
        // `--serve <port> --open` launcher (`apps/desktop-shell/`), and pretending to have opened one
        // would be exactly the kind of silent no-op the honesty rules forbid.
        eprintln!(
            "aether-app serve: --open has no effect here — automatic browser launch is only available through the \
             legacy `aether-app --serve {port} --open` form; open {url} yourself"
        );
    }

    match LiveAppBackend::new().serve_blocking(&format!("127.0.0.1:{port}")) {
        Ok(()) => CliOutcome::ok(json!({
            "port": port,
            "url": url,
            "stopped": true,
        })),
        Err(error) => CliOutcome::io(format!("the HTTP server could not serve 127.0.0.1:{port}: {error}")),
    }
}

// ---------------------------------------------------------------------------
// HTTP status → CLI outcome
// ---------------------------------------------------------------------------

/// Map one kernel answer onto the outcome contract (`docs/CLI_PLAN.md` §5.3).
///
/// * 2xx → `Ok` with the kernel's own JSON in `data`, untouched (`import` is the route that needs
///   this: its success payload *is* the answer);
/// * 4xx → `Refused` (exit 3): the caller asked for something the kernel will not do, and the
///   kernel's own sentence is the diagnosis;
/// * 5xx → `Kernel` (exit 4): the kernel faulted or a channel is unavailable, and the envelope
///   carries the kernel's real status (501/502 …) rather than flattening every fault to 500 — an AI
///   that cannot tell "this build has no flat-pattern channel" from "the kernel crashed" cannot pick
///   its next move;
/// * a body that is not JSON is a kernel fault — the CLI would have nothing honest to put in `data`.
///
/// The parsed body is kept in `data` in every case: dropping it would hide the evidence behind the
/// refusal (`server.rs` adds fields like `export`/`hint`/`unmatched_seeds`).
fn interpret(status: u16, body: &[u8]) -> CliOutcome {
    let value: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(error) => {
            let preview: String = String::from_utf8_lossy(body).chars().take(200).collect();
            return CliOutcome::kernel(format!(
                "the kernel answered HTTP {status} with a body that is not JSON ({error}); first bytes: {preview:?}"
            ));
        }
    };

    if (200..300).contains(&status) {
        return CliOutcome::ok_status(status, value);
    }

    let reason = kernel_reason(&value, body, status);
    if status >= 500 {
        let mut outcome = CliOutcome::kernel(reason);
        outcome.status = status;
        outcome.data = value;
        return outcome;
    }

    // `POST /api/evaluate` reports whether it dropped the previous program's snapshots; that changes
    // what the caller should do next, so it travels in `detail` (the §5.2 example pair).
    let detail = value
        .get("stale_state_cleared")
        .and_then(Value::as_bool)
        .map(|cleared| format!("stale_state_cleared={cleared}"));
    let mut outcome = CliOutcome::refused(status, reason, detail);
    outcome.data = value;
    outcome
}

/// The kernel's own reason sentence, copied verbatim: `error`, then `reason`, then the raw body.
/// Only a completely silent body gets a CLI-authored observation (which then says so).
fn kernel_reason(value: &Value, body: &[u8], status: u16) -> String {
    if let Some(reason) = value.get("error").and_then(Value::as_str) {
        return reason.to_string();
    }
    if let Some(reason) = value.get("reason").and_then(Value::as_str) {
        return reason.to_string();
    }
    let text = String::from_utf8_lossy(body).trim().to_string();
    if !text.is_empty() {
        return text;
    }
    format!("the kernel answered HTTP {status} with an empty body")
}
