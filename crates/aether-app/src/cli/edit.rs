//! WP-19.1 — `aether edit`: the source-rewriting command that closes `edit.deleteFeature`.
//!
//! ## What it does
//!
//! `docs/cli_parity.json` carried `edit.deleteFeature` as **deferred** with the note "CLI 尚未提供源码
//! 编辑命令——缺一个 `edit`/`rewrite` 子命令". This is that subcommand. Every operation is a
//! [`aether_lang::rewriter::BidirectionalAstRewriter`] byte-splice: comments, blank lines,
//! indentation and the statements that were not touched come back byte-identical.
//!
//! ## Two transports, one meaning
//!
//! * **headless (default)** — the rewrite happens in this process and the new source is printed (and
//!   written with `--out`). Nothing is evaluated: `edit` is a *source* operation, and evaluating a
//!   program whose only purpose was to be handed to another process would be wasted kernel time. The
//!   rewriter's own `validated` verdict travels in the envelope.
//! * **live (`--live` / `AETHER_LIVE=1`)** — the rewrite is done by the running session
//!   (`POST /api/edit`), which then **evaluates** the result, updates the document, broadcasts a
//!   `doc_updated` event and pushes one entry on the unified Undo stack. That is what makes
//!   `aether --live edit …` undoable by the GUI's `Ctrl+Z` and by `aether ui undo`.
//!
//! The headless path does not push a transaction because there is no session to push it to — and
//! saying so in the envelope (`undoable: false`) is cheaper than pretending otherwise.

// The frozen W10 envelope (`CliOutcome`) is ~144 bytes and is the *result* type of every command
// failure, so a `Result<_, CliOutcome>` triggers `result_large_err` (the same allowance the existing
// `cli::read_source` carries). Boxing it would change the API every module codes against.
#![allow(clippy::result_large_err)]

use serde_json::{json, Value};

use super::live::{self, LiveTarget};
use super::{read_source, write_atomic, CliContext, CliOutcome, CommandSpec, Invocation};

pub(super) const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "edit",
    summary: "Rewrite the AetherScript source losslessly (delete-feature / suppress / unsuppress / set-arg / set-param / reorder). Headless: print or --out the new source. With --live: the running session applies, re-evaluates and records it on the shared undo stack.",
    usage: "aether-app edit <op> [args] (--source \"<dsl>\" | --source - | --file <path>) [--out <path>] [--live] [--pretty|--compact]",
    flags: &[
        "source", "file", "out", "live", "headless", "session", "pretty", "compact",
    ],
    phase: 5,
}];

/// The operations `help` advertises and the dispatcher accepts.
const OPERATIONS: &[&str] = &[
    "delete-feature",
    "suppress",
    "unsuppress",
    "set-arg",
    "set-param",
    "reorder",
];

pub(super) fn dispatch(command: &str, inv: &Invocation, _ctx: &mut CliContext) -> CliOutcome {
    if command != "edit" {
        return CliOutcome::usage(format!("command '{command}' is not implemented by the edit module"));
    }
    if live::wants_live(inv) {
        return live_edit(inv);
    }
    headless_edit(inv)
}

/// One parsed edit request: the operation and the numbers/names it needs.
struct EditRequest {
    op: &'static str,
    /// The kebab-case `op` the HTTP route also accepts.
    body: Value,
    label: String,
}

fn parse_request(inv: &Invocation) -> Result<EditRequest, CliOutcome> {
    let Some(op) = inv.positional(0) else {
        return Err(CliOutcome::usage(format!(
            "edit needs an operation: `aether-app edit <op> …`; operations: {}",
            OPERATIONS.join(", ")
        )));
    };
    let canonical: &'static str = match op {
        "delete-feature" | "deleteFeature" => "delete-feature",
        "suppress" => "suppress",
        "unsuppress" => "unsuppress",
        "set-arg" | "setArgument" => "set-arg",
        "set-param" | "setParameter" => "set-param",
        "reorder" => "reorder",
        other => {
            return Err(CliOutcome::usage(format!(
                "'{other}' is not an edit operation; operations: {}",
                OPERATIONS.join(", ")
            )))
        }
    };
    let step = |index: usize| -> Result<u64, CliOutcome> {
        let Some(raw) = inv.positional(index) else {
            return Err(CliOutcome::usage(format!(
                "`edit {canonical}` needs a step index: `aether-app edit {canonical} <step> …` \
                 (the 0-based constructive step index, as `steps` lists them)"
            )));
        };
        raw.parse::<u64>().map_err(|_| {
            CliOutcome::usage(format!(
                "step index '{raw}' is not a non-negative integer (it is the 0-based index of a \
                 constructive step, as `steps` lists them)"
            ))
        })
    };
    let number = |index: usize, what: &str| -> Result<f64, CliOutcome> {
        let Some(raw) = inv.positional(index) else {
            return Err(CliOutcome::usage(format!(
                "`edit {canonical}` needs {what}: `aether-app edit {canonical} … <{what}>`"
            )));
        };
        raw.parse::<f64>().map_err(|_| {
            CliOutcome::usage(format!(
                "{what} '{raw}' is not a number (millimetres for lengths, degrees for angles)"
            ))
        })
    };
    let text = |index: usize, what: &str| -> Result<String, CliOutcome> {
        inv.positional(index)
            .map(str::to_string)
            .ok_or_else(|| CliOutcome::usage(format!("`edit {canonical}` needs {what}")))
    };

    let (body, label) = match canonical {
        "delete-feature" => {
            let step = step(1)?;
            (
                json!({ "op": canonical, "step": step }),
                format!("edit delete-feature {step}"),
            )
        }
        "suppress" | "unsuppress" => {
            let step = step(1)?;
            (
                json!({ "op": canonical, "step": step }),
                format!("edit {canonical} {step}"),
            )
        }
        "set-arg" => {
            let step = step(1)?;
            let name = text(2, "an argument name")?;
            let value = number(3, "a value")?;
            (
                json!({ "op": canonical, "step": step, "name": name, "value": value }),
                format!("edit set-arg {step}.{name}={value}"),
            )
        }
        "set-param" => {
            let name = text(1, "a parameter name")?;
            let value = number(2, "a value")?;
            (
                json!({ "op": canonical, "name": name, "value": value }),
                format!("edit set-param {name}={value}"),
            )
        }
        _ => {
            let var = text(1, "a pipeline variable name")?;
            let Some(order) = inv.positional(2) else {
                return Err(CliOutcome::usage(
                    "`edit reorder` needs a permutation of the step indexes, e.g. \
                     `aether-app edit reorder valve 1,0`",
                ));
            };
            let mut parsed: Vec<u64> = Vec::new();
            for entry in order.split(',') {
                let entry = entry.trim();
                parsed.push(entry.parse::<u64>().map_err(|_| {
                    CliOutcome::usage(format!(
                        "'{entry}' in the reorder permutation is not a non-negative integer"
                    ))
                })?);
            }
            (
                json!({ "op": canonical, "var": var, "order": parsed }),
                format!("edit reorder {var} {order}"),
            )
        }
    };
    Ok(EditRequest {
        op: canonical,
        body,
        label,
    })
}

/// The headless branch: rewrite here, print/write the result, never touch a running session.
fn headless_edit(inv: &Invocation) -> CliOutcome {
    let request = match parse_request(inv) {
        Ok(request) => request,
        Err(outcome) => return outcome,
    };
    let source = match read_source(inv) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };
    let module = match aether_lang::parser::parse_aether_module(&source) {
        Ok(module) => module,
        Err(error) => {
            return CliOutcome::refused(
                422,
                format!("the program to edit does not parse, so no edit can be described on it: {error}"),
                None,
            )
        }
    };
    let (rewritten, validated) = match apply(&request.body, &source, &module) {
        Ok(applied) => applied,
        Err((status, reason)) => return CliOutcome::refused(status, reason, Some(request.label.clone())),
    };

    if let Some(path) = inv.value("out").map(std::path::PathBuf::from) {
        if let Err(error) = write_atomic(&path, rewritten.as_bytes()) {
            return CliOutcome::io(format!("cannot write `{}`: {error}", path.display()));
        }
    }
    CliOutcome::ok(json!({
        "op": request.op,
        "label": request.label,
        "source_code": rewritten,
        "bytes_before": source.len(),
        "bytes_after": rewritten.len(),
        "rewriter_validated": validated,
        "validated_note": "headless: the rewrite was re-parsed by the rewriter itself; it was NOT evaluated \
                          (that is what a live session does)",
        "undoable": false,
        "out": inv.value("out"),
    }))
}

/// The live branch: the running session applies the edit, re-evaluates it, and records it.
///
/// With no `--source`/`--file` the **session's own document** is edited — that is the whole point of
/// live mode (`aether --live edit delete-feature 1` operates on what the human has open). A source
/// given explicitly is forwarded and becomes the edit's input.
pub(super) fn live_edit(inv: &Invocation) -> CliOutcome {
    let request = match parse_request(inv) {
        Ok(request) => request,
        Err(outcome) => return outcome,
    };
    let source = if inv.value("file").is_some() || inv.value("source").is_some() {
        match read_source(inv) {
            Ok(source) => Some(source),
            Err(outcome) => return outcome,
        }
    } else {
        None
    };
    let target: LiveTarget = match live::discover(live::requested_pid(inv)) {
        Ok(target) => target,
        Err(reason) => return CliOutcome::refused(503, reason, Some(request.label.clone())),
    };
    let mut body = request.body.clone();
    if let Some(source) = source {
        body["source_code"] = json!(source);
    }
    body["origin"] = json!("cli");
    body["label"] = json!(request.label);
    if let Some(doc) = inv.value("doc") {
        body["doc_id"] = json!(doc);
    }
    let encoded = serde_json::to_vec(&body).unwrap_or_default();
    match live::call_json(&target, "POST", "/api/edit", &encoded) {
        Ok((status, answer)) if (200..300).contains(&status) => {
            let mut data = answer.get("data").cloned().unwrap_or(Value::Null);
            data["undoable"] = json!(true);
            data["session"] = json!(target.describe());
            if let (Some(path), Some(rewritten)) = (
                inv.value("out").map(std::path::PathBuf::from),
                data.get("source_code").and_then(Value::as_str),
            ) {
                if let Err(error) = write_atomic(&path, rewritten.as_bytes()) {
                    return CliOutcome::io(format!("cannot write `{}`: {error}", path.display()));
                }
            }
            CliOutcome::ok_status(status, data)
        }
        Ok((status, answer)) => CliOutcome::refused(
            status,
            answer
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("the session refused the edit without an error sentence")
                .to_string(),
            Some(request.label),
        ),
        Err(reason) => CliOutcome::kernel(reason),
    }
}

/// Apply one operation to `source`, returning the new source and the rewriter's `validated` verdict.
///
/// Shared by the headless branch and — through the HTTP route — by the live one, so the two
/// transports cannot disagree about what an operation means.
fn apply(body: &Value, source: &str, module: &aether_lang::ast::ModuleAst) -> Result<(String, bool), (u16, String)> {
    use aether_lang::rewriter::BidirectionalAstRewriter as Rewriter;
    let op = body.get("op").and_then(Value::as_str).unwrap_or_default();
    let step = || body.get("step").and_then(Value::as_u64).unwrap_or(0) as usize;
    match op {
        "delete-feature" => Rewriter::delete_feature_step(source, module, step())
            .map(|source| (source, true))
            .map_err(|reason| (409, reason)),
        "suppress" => Rewriter::suppress_feature_step(source, module, step())
            .map(|source| (source, true))
            .map_err(|reason| (409, reason)),
        "unsuppress" => Rewriter::unsuppress_feature_step(source, module, step())
            .map(|source| (source, true))
            .map_err(|reason| (409, reason)),
        "set-arg" => {
            let name = body.get("name").and_then(Value::as_str).unwrap_or_default();
            let value = body.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
            Rewriter::rewrite_step_argument_checked(source, module, step(), name, value)
                .map(|outcome| (outcome.source, outcome.validated))
                .map_err(|reason| (409, reason))
        }
        "set-param" => {
            let name = body.get("name").and_then(Value::as_str).unwrap_or_default();
            let value = body.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
            Rewriter::rewrite_param_value_checked(source, module, name, value)
                .map(|outcome| (outcome.source, outcome.validated))
                .map_err(|reason| (409, reason))
        }
        "reorder" => {
            let var = body.get("var").and_then(Value::as_str).unwrap_or_default();
            let order: Vec<usize> = body
                .get("order")
                .and_then(Value::as_array)
                .map(|entries| {
                    entries
                        .iter()
                        .filter_map(|entry| entry.as_u64())
                        .map(|index| index as usize)
                        .collect()
                })
                .unwrap_or_default();
            Rewriter::reorder_feature_steps(source, module, var, &order)
                .map(|source| (source, true))
                .map_err(|reason| (409, reason))
        }
        other => Err((400, format!("'{other}' is not an edit operation"))),
    }
}
