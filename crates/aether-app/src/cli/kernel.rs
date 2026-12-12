//! W10.1 — the Phase-1 kernel commands: `eval`, `steps`, `snapshot`, `health`.
//!
//! Every one of them is a thin, honest shell around one `LiveAppBackend::dispatch_http` route
//! (`docs/CLI_PLAN.md` §4.2): the CLI adds no geometry logic, so the CLI and the WebUI/HTTP path
//! answer from the same function. What this module *does* own is the contract:
//!
//! * the HTTP status decides the exit code (2xx → 0, 4xx → 3, 5xx → 4) and the failure envelope;
//! * `error.reason` is the kernel's own sentence, copied verbatim — never re-worded, never
//!   summarised, so an AI can act on it;
//! * `steps` is a *projection* and says so (`view: "projection"`). A field the kernel did not report
//!   stays JSON `null`: a fabricated default would be indistinguishable from a measured value.

use serde_json::{json, Value};

use super::{read_source, sha256_hex, write_atomic, CliContext, CliOutcome, CommandSpec, Invocation, OutKind};

pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "eval",
        summary: "Evaluate an AetherScript program and return the kernel response (snapshots, parameters, evaluation). The mesh is omitted unless --mesh: fetch it with `snapshot`.",
        usage: "aether-app eval (--source \"<dsl>\" | --source - | --file <path>) [--mesh] [--pretty|--compact]",
        flags: &["source", "file", "mesh", "no-mesh", "json", "pretty", "compact"],
        phase: 1,
    },
    CommandSpec {
        name: "steps",
        summary: "Evaluate, then project the constructive timeline: step_count, per-step feature/op_kind/volumes/watertight/warning/mass_kg, and the parameters.",
        usage: "aether-app steps (--source \"<dsl>\" | --source - | --file <path>) [--mesh] [--pretty|--compact]",
        flags: &["source", "file", "mesh", "no-mesh", "json", "pretty", "compact"],
        phase: 1,
    },
    CommandSpec {
        name: "snapshot",
        summary: "Write the binary mesh of one evaluated step to --out (or to --stdout) and report step/bytes/sha256/out. --source/--file evaluates the program first (Phase 1 has one backend per process).",
        usage: "aether-app snapshot <n> --out <path> [--source \"<dsl>\" | --file <path>] [--pretty|--compact]",
        flags: &["out", "stdout", "source", "file", "json", "pretty", "compact"],
        phase: 1,
    },
    CommandSpec {
        name: "health",
        summary: "Kernel self-check: GET /api/health, verbatim.",
        usage: "aether-app health [--json] [--pretty|--compact]",
        flags: &["json", "pretty", "compact"],
        phase: 1,
    },
];

pub(super) fn dispatch(command: &str, inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    match command {
        "eval" => eval(inv, ctx),
        "steps" => steps(inv, ctx),
        "snapshot" => snapshot(inv, ctx),
        "health" => health(ctx),
        other => CliOutcome::usage(format!("command '{other}' is not implemented by the kernel module")),
    }
}

// ---------------------------------------------------------------------------
// eval / steps
// ---------------------------------------------------------------------------

fn eval(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let source = match read_source(inv) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };
    evaluate(ctx, &source, include_mesh(inv))
}

fn steps(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let source = match read_source(inv) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };
    let evaluation = evaluate(ctx, &source, include_mesh(inv));
    if evaluation.kind != OutKind::Ok {
        return evaluation;
    }
    match project_steps(&evaluation.data) {
        Some(projection) => CliOutcome::projection(projection),
        // A 200 that carries no `snapshots` array is not "zero steps" — it is a response this
        // projection cannot honestly describe, so it fails as a kernel fault instead of guessing.
        None => CliOutcome::kernel(
            "the /api/evaluate response carried no `snapshots` array; refusing to project a step list the kernel never reported",
        ),
    }
}

/// `--mesh` asks for the tessellation arrays, `--no-mesh` keeps them out; the default is out
/// (§5.4: a 29-step mesh payload is ~19 MB, and `snapshot` streams the binary instead).
fn include_mesh(inv: &Invocation) -> bool {
    inv.has("mesh") && !inv.has("no-mesh")
}

/// One `POST /api/evaluate` round trip, mapped onto the CLI contract.
fn evaluate(ctx: &mut CliContext, source: &str, include_mesh: bool) -> CliOutcome {
    let request = json!({ "source_code": source, "include_mesh": include_mesh });
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => return CliOutcome::kernel(format!("cannot encode the /api/evaluate request body: {error}")),
    };
    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", "/api/evaluate", &body);
    interpret(status, &response)
}

/// Project the kernel's `snapshots[]` into the timeline an AI asks for.
///
/// `None` means the response had no `snapshots` array at all — the caller reports that as a kernel
/// fault rather than inventing an empty step list.
fn project_steps(data: &Value) -> Option<Value> {
    let snapshots = data.get("snapshots")?.as_array()?;
    let steps: Vec<Value> = snapshots.iter().map(project_step).collect();
    Some(json!({
        "step_count": steps.len(),
        "steps": steps,
        "parameters": data.get("parameters").cloned().unwrap_or(Value::Null),
    }))
}

fn project_step(snapshot: &Value) -> Value {
    json!({
        "index": field(snapshot, "step_index"),
        "feature": field(snapshot, "feature_name"),
        "op_kind": field(snapshot, "op_kind"),
        "volume_after_mm3": field(snapshot, "volume_after_mm3"),
        "volume_delta_mm3": field(snapshot, "volume_delta_mm3"),
        "watertight": field(snapshot, "is_watertight"),
        // The one warning surface a snapshot carries: a self-healing fallback (a fillet radius the
        // kernel had to shrink, etc.). No warning is `null`, not `""`.
        "warning": snapshot
            .get("healing_warning")
            .and_then(|warning| warning.get("reason"))
            .cloned()
            .unwrap_or(Value::Null),
        "mass_kg": field(snapshot, "mass_kg"),
    })
}

/// The kernel's own value for `name`, or JSON `null` when it did not report the field.
fn field(value: &Value, name: &str) -> Value {
    value.get(name).cloned().unwrap_or(Value::Null)
}

// ---------------------------------------------------------------------------
// snapshot
// ---------------------------------------------------------------------------

fn snapshot(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let destination = inv.value("out");
    let to_stdout = inv.has("stdout");
    if destination.is_some() && to_stdout {
        return CliOutcome::usage("--out and --stdout are mutually exclusive: pass exactly one of them");
    }

    let Some(raw_index) = inv.positional(0) else {
        return CliOutcome::usage("snapshot needs a step index: `aether-app snapshot <n> --out <path>`");
    };
    let step = match raw_index.parse::<usize>() {
        Ok(step) => step,
        Err(_) => return CliOutcome::usage(format!("step index '{raw_index}' is not a non-negative integer")),
    };

    // Phase 1 has one backend per process (D-CLI-4, no daemon): without evaluating something first
    // this backend holds no snapshots and the kernel would answer 404. When the caller supplies a
    // program we evaluate it here so `snapshot` is usable as a one-shot command; when it does not,
    // the kernel's own 404 refusal is passed through unchanged.
    if inv.has("source") || inv.has("file") {
        let source = match read_source(inv) {
            Ok(source) => source,
            Err(outcome) => return outcome,
        };
        let evaluation = evaluate(ctx, &source, include_mesh(inv));
        if evaluation.kind != OutKind::Ok {
            return evaluation;
        }
    }

    let path = format!("/api/snapshot/{step}/binary");
    let (status, content_type, bytes) = ctx.backend().dispatch_http("GET", &path, b"");
    if !(200..300).contains(&status) {
        return interpret(status, &bytes);
    }

    let digest = sha256_hex(&bytes);
    if let Some(destination) = destination {
        let target = std::path::Path::new(destination);
        if let Err(error) = write_atomic(target, &bytes) {
            return CliOutcome::io(format!("cannot write snapshot {step} to `{destination}`: {error}"));
        }
        return CliOutcome::ok(json!({
            "step": step,
            "bytes": bytes.len(),
            "sha256": digest,
            "out": destination,
        }));
    }
    if to_stdout {
        let mut outcome = CliOutcome::ok(json!({
            "step": step,
            "bytes": bytes.len(),
            "sha256": digest,
            "out": Value::Null,
        }));
        outcome.binary = Some((bytes, content_type));
        return outcome;
    }

    CliOutcome::usage(
        "snapshot needs `--out <path>` (or `--stdout`): stdout carries exactly one JSON document, \
         so raw mesh bytes are never mixed into it",
    )
}

// ---------------------------------------------------------------------------
// health
// ---------------------------------------------------------------------------

fn health(ctx: &mut CliContext) -> CliOutcome {
    let (status, _content_type, body) = ctx.backend().dispatch_http("GET", "/api/health", b"");
    interpret(status, &body)
}

// ---------------------------------------------------------------------------
// HTTP status → CLI outcome
// ---------------------------------------------------------------------------

/// Map one kernel HTTP answer onto the outcome contract.
///
/// * 2xx → `Ok` with the kernel's own JSON (`data` verbatim);
/// * 4xx → `Refused` (exit 3) with the kernel's sentence in `reason` and the body kept in `data`;
/// * 5xx → `Kernel` (exit 4) with the kernel's sentence and the real status in `detail`.
///
/// A non-JSON body is a kernel fault: the CLI would have nothing honest to put in `data`.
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
        // Keep the kernel's **real** 5xx code: 501 ("this channel is unavailable") is a different
        // fact from 500 ("the kernel crashed"), and the envelope `status` is the transport truth.
        // The exit code still says "kernel fault" (4). W10.2's delivery commands already report the
        // real code; this keeps both modules telling the same story.
        outcome.status = status;
        return outcome;
    }

    // `POST /api/evaluate` adds this fact to every refusal: the previous program's snapshots were
    // dropped, so the workspace no longer holds what it held before the call. It changes what an AI
    // should do next, so it travels in `detail` (§5.2 shows exactly this pair).
    let detail = value
        .get("stale_state_cleared")
        .and_then(Value::as_bool)
        .map(|cleared| format!("stale_state_cleared={cleared}"));
    let mut outcome = CliOutcome::refused(status, reason, detail);
    outcome.data = value;
    outcome
}

/// The kernel's own reason sentence. Never invented: `error` first, then `reason`, then the raw
/// body text; only a completely silent body gets a CLI-authored observation.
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
