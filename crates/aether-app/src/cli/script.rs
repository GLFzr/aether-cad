//! W10.5 — `script <file.json>`: several CLI commands in one process against one [`CliContext`].
//!
//! Scope (`docs/CLI_PLAN.md` §4.6, D-CLI-4 step 2): the listed commands run **in order, inside this
//! process**, through one [`CliContext`] — therefore against one kernel workspace. That shared state
//! is the whole reason the command exists: `anchors add …` then `anchors list`, `import step` then
//! `audit`, or a sweep over one evaluated source all need the effect of one command to be visible to
//! the next, which two separate `aether-app` processes cannot deliver (each would build its own
//! backend, D-CLI-4). Scripts are *not* a resident daemon: the workspace dies with the process.
//!
//! The rules this module implements, each one an explicit decision:
//!
//! * **One document on stdout.** The script's own envelope is the only thing written to process
//!   stdout; every command's result travels inside `data.results` as the **standard** envelope
//!   [`super::outcome_envelope`] builds, so a reader never has to learn a second shape (a nested
//!   envelope and the one-shot envelope for the same command are deep-equal — asserted in
//!   `tests/wp_w10_cli_script.rs`).
//! * **Stop or keep going, never both by accident.** The default stops at the first non-zero exit
//!   code and reports `failed_at` = that index; `--keep-going` runs every command and still reports
//!   the **first** failure index. `stopped_early` is `true` only when a failure actually left
//!   commands unexecuted — a failure on the last command stopped nothing.
//! * **The exit code is the failure's, verbatim** (§5.3: 0/2/3/4/5), taken from the first failing
//!   command, so a shell or an AI sees the same failure class it would see one-shot.
//! * **A failed script is not `ok`.** A run whose first failing command exited non-zero answers
//!   `ok:false` with that command's own sentence embedded in `error.reason` and the complete report
//!   in `data`. Reporting `ok:true` beside a non-zero exit code would be exactly the
//!   success-that-did-not-happen the honesty rules forbid (`D-CLI-6`).
//! * **No recursion.** An entry whose command word is `script` is a usage error *for that entry*
//!   (exit 2) and the dispatcher is never re-entered, so a self-referential file cannot nest and
//!   cannot hang.
//! * **No raw channel.** A command that would write bytes to stdout (`snapshot --stdout`, human
//!   `help`) cannot be carried inside a JSON report, so that entry becomes a usage error naming the
//!   alternative (`--out <path>`, `help --json`) instead of being silently dropped or base64-glued
//!   into a field that is not part of the envelope.
//!
//! Accepted file shapes (all three, a bad file is usage/exit 2 quoting [`SHAPE_HINT`]):
//!
//! ```json
//! {"commands": [["anchors", "add", "--id", "a1", "…"], ["anchors", "list"]]}
//! [["eval", "--source", "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);"]]
//! [{"command": "eval", "args": ["--source", "…"]}]
//! ```

#![allow(clippy::result_large_err)]

use std::path::Path;

use serde_json::{json, Value};

use super::{
    dispatch_with_context, outcome_envelope, outcome_exit_code, CliContext, CliOutcome, CommandSpec, Invocation,
};

pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "script",
        summary: "Run several CLI commands in one process against one kernel workspace (so one command's state is visible to the next), in file order. Stops at the first non-zero exit unless --keep-going; the process exit code is the first failing command's code and data.results holds one standard envelope per command.",
        usage: "aether-app script <file.json> [--keep-going] [--json|--pretty|--compact]",
        flags: &["keep-going", "json", "pretty", "compact"],
        phase: 5,
    },
];

/// The accepted file shapes in one sentence an AI can act on; every shape rejection quotes it.
const SHAPE_HINT: &str = "the accepted shapes are {\"commands\": [[\"eval\", \"--source\", \"…\"], …]} (an \
     object whose `commands` is a list of argv arrays), a bare array [[\"eval\", \"…\"], …], or the same list \
     with object items {\"command\": \"eval\", \"args\": [\"--source\", \"…\"]}; each argv starts with its command \
     word (`anchors`, `eval`, …) and never with `script`";

pub(super) fn dispatch(command: &str, inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    match command {
        "script" => script(inv, ctx),
        other => CliOutcome::usage(format!("command '{other}' is not implemented by the script module")),
    }
}

// ---------------------------------------------------------------------------
// script — the command
// ---------------------------------------------------------------------------

/// One command read out of the script file: the command word plus the tokens that follow it.
///
/// `tokens` deliberately excludes the command word, because that is exactly the split
/// [`Invocation::from_tokens`] wants; keeping the word separate is also what makes the recursion
/// check a string comparison instead of a look at `tokens[0]`.
struct ScriptCommand {
    command: String,
    tokens: Vec<String>,
}

fn script(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let Some(path) = inv.positional(0) else {
        return CliOutcome::usage(
            "script needs a file: `aether-app script <file.json> [--keep-going]` (the commands live in the \
             file, not on the command line)",
        );
    };
    if inv.positionals.len() > 1 {
        return CliOutcome::usage(format!(
            "script takes exactly one file, but got {} ({:?}): put every command inside the JSON file",
            inv.positionals.len(),
            inv.positionals
        ));
    }

    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        // §5.3 lists a non-existent file under *usage* (exit 2): the caller pointed at a wrong path,
        // which needs a different fix from "the disk failed" (exit 5).
        Err(error) => return CliOutcome::usage(format!("cannot read the script file `{path}`: {error}")),
    };
    let document: Value = match serde_json::from_str(&text) {
        Ok(document) => document,
        Err(error) => {
            return CliOutcome::usage(format!("`{path}` is not valid JSON ({error}); {SHAPE_HINT}"));
        }
    };
    let commands = match parse_commands(&document) {
        Ok(commands) => commands,
        Err(outcome) => return outcome,
    };

    let keep_going = inv.has("keep-going");
    let mut results: Vec<Value> = Vec::with_capacity(commands.len());
    let mut executed = 0usize;
    let mut first_failure: Option<(usize, CliOutcome)> = None;

    for (index, entry) in commands.iter().enumerate() {
        let outcome = run_one(entry, ctx);
        let code = outcome_exit_code(&outcome);
        results.push(outcome_envelope(&entry.command, &outcome));
        executed += 1;
        if code != 0 {
            if first_failure.is_none() {
                first_failure = Some((index, outcome));
            }
            if !keep_going {
                break;
            }
        }
    }

    // Only a failure that left commands unexecuted "stopped early": failing on the last command ran
    // the whole file, and `--keep-going` never leaves anything behind.
    let stopped_early = first_failure.is_some() && !keep_going && executed < commands.len();
    let report = json!({
        "script": file_name(path),
        "executed": executed,
        "failed_at": first_failure.as_ref().map(|(index, _)| *index),
        "stopped_early": stopped_early,
        "results": results,
    });

    match first_failure {
        None => CliOutcome::ok(report),
        Some((index, failure)) => {
            // The failing command's own code, kind, status and sentence are the script's answer: a
            // wrapper must not re-classify (a kernel refusal stays exit 3, a usage error stays 2).
            let sentence = failure
                .reason
                .clone()
                .unwrap_or_else(|| "the command failed without reporting a reason".to_string());
            CliOutcome {
                status: failure.status,
                view: None,
                data: report,
                kind: failure.kind,
                reason: Some(format!(
                    "script command #{index} (`{}`) exited with code {}; its own sentence follows verbatim: \
                     {sentence}",
                    commands[index].command,
                    outcome_exit_code(&failure)
                )),
                detail: failure.detail.clone(),
                binary: None,
            }
        }
    }
}

/// Run one entry: refuse recursion and the raw channel, then route it exactly as a one-shot call.
///
/// The routing is [`super::dispatch_with_context`] itself — the same function `run` calls — so a
/// scripted command cannot behave differently from the same command typed by hand.
fn run_one(entry: &ScriptCommand, ctx: &mut CliContext) -> CliOutcome {
    if entry.command == "script" {
        return CliOutcome::usage(
            "script cannot run `script`: a script may not invoke itself (no recursion), so this entry is a \
             usage error; list the nested commands in the same file instead",
        );
    }
    let invocation = Invocation::from_tokens(&entry.command, &entry.tokens);
    let outcome = dispatch_with_context(&invocation, ctx);
    if outcome.binary.is_some() {
        // `snapshot --stdout` writes raw mesh bytes and bare `help` writes human text: neither is a
        // JSON payload, and the report has no field for one.
        return CliOutcome::usage(format!(
            "`{}` writes raw bytes to stdout (a `--stdout` binary payload, or the human `help` text), which a \
             JSON script report cannot carry: use `{} --out <path>`, or `help --json` for the machine-readable \
             catalogue",
            entry.command, entry.command
        ));
    }
    outcome
}

/// The script's name in the report: the file name, or the path itself when it names no file part.
fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

// ---------------------------------------------------------------------------
// Shape parsing
// ---------------------------------------------------------------------------

/// Read the command list out of the parsed document (object with `commands`, or a bare array).
fn parse_commands(document: &Value) -> Result<Vec<ScriptCommand>, CliOutcome> {
    let items = match document {
        Value::Array(items) => items,
        Value::Object(map) => match map.get("commands") {
            Some(Value::Array(items)) => items,
            Some(other) => {
                return Err(CliOutcome::usage(format!(
                    "`commands` must be an array of argv arrays, but it is {}; {SHAPE_HINT}",
                    kind_name(other)
                )))
            }
            None => {
                return Err(CliOutcome::usage(format!(
                    "the script object has no `commands` array (keys present: {}); {SHAPE_HINT}",
                    key_list(map)
                )))
            }
        },
        other => {
            return Err(CliOutcome::usage(format!(
                "the script file must hold an object with a `commands` array, or a bare array of argv arrays, \
                 but it holds {}; {SHAPE_HINT}",
                kind_name(other)
            )))
        }
    };

    let mut commands = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        commands.push(parse_command(index, item)?);
    }
    Ok(commands)
}

/// Read one entry: an argv array, or the object form `{"command": …, "args": […]}`.
fn parse_command(index: usize, item: &Value) -> Result<ScriptCommand, CliOutcome> {
    match item {
        Value::Array(tokens) => argv(index, tokens),
        Value::Object(map) => {
            let Some(Value::String(command)) = map.get("command") else {
                return Err(CliOutcome::usage(format!(
                    "command #{index} is an object without a string `command` field; expected \
                     {{\"command\": \"eval\", \"args\": [\"--source\", \"…\"]}}"
                )));
            };
            let args: &[Value] = match map.get("args") {
                None | Some(Value::Null) => &[],
                Some(Value::Array(args)) => args,
                Some(other) => {
                    return Err(CliOutcome::usage(format!(
                        "command #{index} (`{command}`) has `args` = {}, but args must be an array of strings",
                        kind_name(other)
                    )))
                }
            };
            let mut tokens = Vec::with_capacity(args.len() + 1);
            tokens.push(Value::String(command.clone()));
            tokens.extend(args.iter().cloned());
            argv(index, &tokens)
        }
        other => Err(CliOutcome::usage(format!(
            "command #{index} is {}, not an argv array or a {{\"command\", \"args\"}} object; {SHAPE_HINT}",
            kind_name(other)
        ))),
    }
}

/// Turn one argv into a command word plus its tokens.
///
/// JSON scalars are accepted as tokens (`[\"snapshot\", 0, \"--out\", \"mesh.bin\"]` is the same argv a
/// shell would build); a nested array or object is refused, because `--flag value` is two tokens and
/// `--flag=[…]` is JSON that belongs inside `--source`/`--table`, not on the command line.
fn argv(index: usize, tokens: &[Value]) -> Result<ScriptCommand, CliOutcome> {
    let mut strings: Vec<String> = Vec::with_capacity(tokens.len());
    for (position, token) in tokens.iter().enumerate() {
        match token {
            Value::String(text) => strings.push(text.clone()),
            Value::Number(number) => strings.push(number.to_string()),
            Value::Bool(flag) => strings.push(flag.to_string()),
            other => {
                return Err(CliOutcome::usage(format!(
                    "command #{index} token #{position} is {}; argv tokens must be strings (or numbers/booleans \
                     — `--flag value` is written as two tokens)",
                    kind_name(other)
                )))
            }
        }
    }

    let Some(command) = strings.first() else {
        return Err(CliOutcome::usage(format!(
            "command #{index} is an empty argv array: the first token must be the command word"
        )));
    };
    if command.trim().is_empty() {
        return Err(CliOutcome::usage(format!(
            "command #{index} has an empty command word: the first token must name a command (run `help --json` \
             for the list)"
        )));
    }
    let command = command.clone();
    strings.remove(0);
    Ok(ScriptCommand {
        command,
        tokens: strings,
    })
}

/// A JSON value's shape, for a message that says what was found instead of what was expected.
fn kind_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// The object's own keys, so "no `commands` array" also says what the file *did* carry.
fn key_list(map: &serde_json::Map<String, Value>) -> String {
    if map.is_empty() {
        return "none".to_string();
    }
    map.keys().cloned().collect::<Vec<_>>().join(", ")
}
