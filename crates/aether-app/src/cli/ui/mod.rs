//! WP-19.1 — the `aether ui <subcommand>` command family: drive the surface of a running workbench
//! from a terminal, and read back what the human is looking at.
//!
//! ## Why every subcommand needs a live session
//!
//! A UI command is about a *window*. There is no such thing as "set the camera of a process that has
//! no viewport", so this family never runs headless: without a discoverable session it refuses with
//! the file it looked at and how to start one. `--live` is accepted (and redundant) so a script can
//! spell its intent; `--headless` is a usage error, because it would ask for the impossible.
//!
//! ## The two kinds of subcommand
//!
//! | kind | subcommands | who executes it |
//! |---|---|---|
//! | read | `state` | nobody — the hub already holds the mirror |
//! | hub | `undo`, `redo` | the hub (it owns the transaction stack) |
//! | client | `camera`, `style`, `section`, `stage`, `panel`, `tab`, `select`, `exec`, `screenshot` | the GUI, via `ui_command` → `ui/ack` |
//!
//! A `client` subcommand that nothing acks is an explicit `504` (exit 4) naming the missing ack —
//! the CLI never reports "done" for something a window did not do.

// The frozen W10 envelope (`CliOutcome`) is ~144 bytes and is the *result* type of every command
// failure, so a `Result<_, CliOutcome>` triggers `result_large_err` (the same allowance the existing
// `cli::read_source` carries). Boxing it would change the API every module codes against.
#![allow(clippy::result_large_err)]

use serde_json::{json, Value};

use super::live::{self, LiveTarget};
use super::{write_atomic, CliContext, CliOutcome, CommandSpec, Invocation};

mod commands;

pub(super) const COMMANDS: &[CommandSpec] = &[CommandSpec {
    name: "ui",
    summary: "Drive/read the running workbench: state, camera, style, section, stage, panel, tab, select, exec, undo, redo, screenshot. Requires a live session (--session <pid> to pick one).",
    usage: "aether-app ui <subcommand> [args] [--session <pid>] [--pretty|--compact]",
    flags: &["session", "live", "headless", "out", "view", "position", "target", "axis", "offset", "pretty", "compact"],
    phase: 5,
}];

/// The subcommands `help` advertises and the dispatcher accepts.
const SUBCOMMANDS: &[&str] = &[
    "state",
    "camera",
    "style",
    "section",
    "stage",
    "panel",
    "tab",
    "select",
    "exec",
    "undo",
    "redo",
    "screenshot",
];

pub(super) fn dispatch(command: &str, inv: &Invocation, _ctx: &mut CliContext) -> CliOutcome {
    if command != "ui" {
        return CliOutcome::usage(format!("command '{command}' is not implemented by the ui module"));
    }
    if inv.has("headless") {
        return CliOutcome::usage(
            "`aether ui` drives a window, so it cannot run with --headless: there is no viewport to \
             address. Drop --headless (and start the workbench if it is not running).",
        );
    }
    let Some(subcommand) = inv.positional(0) else {
        return CliOutcome::usage(format!(
            "ui needs a subcommand: `aether-app ui <subcommand> …`; subcommands: {}",
            SUBCOMMANDS.join(", ")
        ));
    };
    if !SUBCOMMANDS.contains(&subcommand) {
        return CliOutcome::usage(format!(
            "'{subcommand}' is not a ui subcommand; subcommands: {}",
            SUBCOMMANDS.join(", ")
        ));
    }
    let target = match live::discover(live::requested_pid(inv)) {
        Ok(target) => target,
        Err(reason) => return CliOutcome::refused(503, reason, Some(format!("subcommand '{subcommand}'"))),
    };

    if subcommand == "state" {
        return match live::call_json(&target, "GET", "/api/ui/state", b"") {
            Ok((status, answer)) if (200..300).contains(&status) => {
                CliOutcome::ok_status(status, answer.get("data").cloned().unwrap_or(answer))
            }
            Ok((status, answer)) => CliOutcome::refused(
                status,
                answer
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("the session refused the state read")
                    .to_string(),
                Some(target.describe()),
            ),
            Err(reason) => CliOutcome::kernel(reason),
        };
    }

    let command_body = match commands::build(subcommand, inv) {
        Ok(body) => body,
        Err(outcome) => return outcome,
    };
    let encoded = serde_json::to_vec(&command_body).unwrap_or_default();
    match live::call_json(&target, "POST", "/api/ui/command", &encoded) {
        Ok((status, answer)) if (200..300).contains(&status) => {
            let data = answer.get("data").cloned().unwrap_or(Value::Null);
            if subcommand == "screenshot" {
                return finish_screenshot(inv, &target, data);
            }
            let mut data = data;
            data["session"] = json!(target.describe());
            CliOutcome::ok_status(status, data)
        }
        Ok((status, answer)) => CliOutcome::refused(
            status,
            answer
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("the session refused the ui command without an error sentence")
                .to_string(),
            Some(format!("subcommand '{subcommand}' via {}", target.describe())),
        ),
        Err(reason) => CliOutcome::kernel(reason),
    }
}

/// `ui screenshot --out <path>`: the GUI acks with a hex-encoded PNG, which is written atomically.
///
/// Hex rather than base64 because this crate carries no base64 dependency and inventing one would
/// add a crate for a transport detail. The refusal names the encoding the CLI asked for, so a client
/// that answers in another format is told what to send instead of being silently mis-decoded.
fn finish_screenshot(inv: &Invocation, target: &LiveTarget, data: Value) -> CliOutcome {
    let Some(hex) = data
        .get("ack")
        .and_then(|ack| ack.get("result"))
        .and_then(|result| result.get("png_hex"))
        .and_then(Value::as_str)
    else {
        return CliOutcome::refused(
            502,
            format!(
                "the client acked the screenshot but sent no `result.png_hex`; `ui screenshot` asks for \
                 {{\"kind\":\"screenshot\",\"encoding\":\"png_hex\"}} and needs the PNG bytes back as hex \
                 (client: {})",
                target.describe()
            ),
            Some("screenshot".to_string()),
        );
    };
    let bytes = match decode_hex(hex) {
        Ok(bytes) => bytes,
        Err(reason) => return CliOutcome::refused(502, format!("the acked PNG is not valid hex: {reason}"), None),
    };
    let Some(path) = inv.value("out").map(std::path::PathBuf::from) else {
        let mut outcome = CliOutcome::ok(json!({
            "bytes": bytes.len(),
            "sha256": super::sha256_hex(&bytes),
            "session": target.describe(),
        }));
        outcome.binary = Some((bytes, "image/png"));
        return outcome;
    };
    if let Err(error) = write_atomic(&path, &bytes) {
        return CliOutcome::io(format!("cannot write `{}`: {error}", path.display()));
    }
    CliOutcome::ok(json!({
        "path": path.display().to_string(),
        "bytes": bytes.len(),
        "sha256": super::sha256_hex(&bytes),
        "session": target.describe(),
    }))
}

fn decode_hex(text: &str) -> Result<Vec<u8>, String> {
    let digits = text.trim();
    if !digits.len().is_multiple_of(2) {
        return Err(format!("odd number of hex digits ({})", digits.len()));
    }
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    let raw = digits.as_bytes();
    let mut index = 0;
    while index < raw.len() {
        let high = (raw[index] as char)
            .to_digit(16)
            .ok_or_else(|| format!("'{}' is not a hex digit at offset {index}", raw[index] as char))?;
        let low = (raw[index + 1] as char).to_digit(16).ok_or_else(|| {
            format!(
                "'{}' is not a hex digit at offset {}",
                raw[index + 1] as char,
                index + 1
            )
        })?;
        bytes.push(((high << 4) | low) as u8);
        index += 2;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::decode_hex;

    #[test]
    fn hex_decoding_is_exact_and_refuses_garbage() {
        assert_eq!(
            decode_hex("89504e47").expect("a PNG magic"),
            vec![0x89, 0x50, 0x4e, 0x47]
        );
        assert_eq!(decode_hex("").expect("an empty payload"), Vec::<u8>::new());
        let odd = decode_hex("abc").expect_err("an odd digit count is not a byte string");
        assert!(odd.contains("odd"), "{odd}");
        let bad = decode_hex("zz").expect_err("a non-hex digit must be refused");
        assert!(bad.contains("'z'"), "{bad}");
    }
}
