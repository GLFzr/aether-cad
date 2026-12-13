//! WP-19.1 — the `--live` transport: a CLI invocation that talks to a **running** session instead of
//! evaluating in its own process.
//!
//! ## The two modes, and why the default is the old one
//!
//! ```text
//!   aether <cmd>                  in-process, isolated. No port, no session, no discovery.
//!   aether --live <cmd>           HTTP + X-Aether-Token to the session found in active.json
//!   aether --headless <cmd>       explicitly the in-process mode (overrides AETHER_LIVE=1)
//!   AETHER_LIVE=1 aether <cmd>    same as --live, for scripts and for the GUI's built-in console
//!   aether --session <pid> ...    pick one session when several are open
//! ```
//!
//! The default is deliberately unchanged. `docs/CLI_PLAN.md` D-CLI-2 made the CLI a pure in-process
//! dispatch precisely so CI and the C1–C8 contract could be deterministic, and the plan's §0.5 keeps
//! that: a bare `aether eval` must **never** silently attach to the window a human has open. Live mode
//! is opt-in, and [`headless_eval_never_touches_a_running_hub`] (in `tests/wp19_1_live_bus.rs`) is the
//! tripwire that keeps it that way.
//!
//! ## Session discovery
//!
//! `~/.aether/sessions/active.json` (`AETHER_SESSION_FILE` overrides the path) holds
//! `{pid, port, token, started_at}`. [`discover`] refuses a record it cannot use — a stale file left
//! by a killed GUI must not send a caller to a dead port, and it must say so rather than time out.
//!
//! ## What the transport forwards
//!
//! Exactly the same HTTP call the in-process path would have made, only over a socket and with the
//! token. That is what makes `aether --live eval` and `aether eval` the *same* command with the same
//! envelope — the difference is only who keeps the workspace.

// The frozen W10 envelope (`CliOutcome`) is ~144 bytes and is the *result* type of every command
// failure, so a `Result<_, CliOutcome>` triggers `result_large_err` (the same allowance the existing
// `cli::read_source` carries). Boxing it would change the API every module codes against.
#![allow(clippy::result_large_err)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};

use super::{read_source, write_atomic, CliContext, CliOutcome, Invocation};

/// The commands the live transport serves. Everything else keeps its in-process behaviour (and stays
/// offline), because forwarding a command that has no effect on the session would only add latency.
const LIVE_COMMANDS: &[&str] = &["eval", "edit", "rollback", "export", "health"];

/// TCP budgets. The read timeout is generous because `POST /api/ui/command` legitimately blocks for
/// up to the 5 s ack bound, and a job poll may wait behind a busy session.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const IO_TIMEOUT: Duration = Duration::from_secs(60);

/// `127.0.0.1:<port>` as a `SocketAddr`.
///
/// `("127.0.0.1", port).into()` does not compile (`IpAddr: From<&str>` does not exist), and
/// resolving the literal through `to_socket_addrs` would make a loopback connect depend on the
/// platform's name resolution. The address is always the loopback v4 address.
fn loopback(port: u16) -> std::net::SocketAddr {
    std::net::SocketAddr::from(([127, 0, 0, 1], port))
}

/// One discovered session.
#[derive(Debug, Clone)]
pub(crate) struct LiveTarget {
    pub pid: u32,
    pub port: u16,
    pub token: String,
    pub started_at: u64,
}

impl LiveTarget {
    /// `pid N at 127.0.0.1:P (started <ms>)` — every receipt names the session it changed, so a
    /// caller that runs two workbenches can tell which one answered.
    pub(crate) fn describe(&self) -> String {
        format!(
            "pid {} at 127.0.0.1:{} (started {} ms after the epoch)",
            self.pid, self.port, self.started_at
        )
    }
}

/// `AETHER_SESSION_FILE`, else `~/.aether/sessions/active.json`.
pub(crate) fn session_file_path() -> Option<PathBuf> {
    crate::session_hub::default_session_file()
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

/// Read the session record and check that something is actually listening on it.
///
/// The liveness probe is the part that matters: a GUI that crashed (or was killed) leaves the file
/// behind, and a caller that trusted it would hang on `TcpStream::connect`. A record whose port does
/// not answer is reported as **stale** and removed, so the next attempt starts clean.
pub(crate) fn discover(requested_pid: Option<u32>) -> Result<LiveTarget, String> {
    let Some(path) = session_file_path() else {
        return Err(
            "no session file: neither AETHER_SESSION_FILE nor HOME/USERPROFILE is set, so there is \
             nothing to discover. Start the workbench (`aether-app --serve` or the desktop shell) first."
                .to_string(),
        );
    };
    let raw = std::fs::read_to_string(&path).map_err(|error| {
        format!(
            "no running session: {} could not be read ({error}). Start the workbench (`aether-app \
             --serve` or the desktop shell) and try again.",
            path.display()
        )
    })?;
    let record = crate::session_hub::parse_session_record(&raw)
        .map_err(|error| format!("the session record at {} is unusable: {error}", path.display()))?;
    let pid = record["pid"].as_u64().unwrap_or(0) as u32;
    let port = record["port"].as_u64().unwrap_or(0) as u16;
    let token = record["token"].as_str().unwrap_or_default().to_string();
    let started_at = record["started_at"].as_u64().unwrap_or(0);

    if let Some(wanted) = requested_pid {
        if wanted != pid {
            return Err(format!(
                "--session {wanted} does not match the recorded session (pid {pid} at 127.0.0.1:{port}); \
                 run `aether ui state` without --session to use the recorded one"
            ));
        }
    }

    match TcpStream::connect_timeout(&loopback(port), CONNECT_TIMEOUT) {
        Ok(_) => Ok(LiveTarget {
            pid,
            port,
            token,
            started_at,
        }),
        Err(error) => {
            // Stale record: remove it so the next caller gets "no session", not "stale session".
            let _ = std::fs::remove_file(&path);
            Err(format!(
                "the recorded session (pid {pid}, 127.0.0.1:{port}) is not listening ({error}); the \
                 record at {} was stale and has been removed. Start the workbench again.",
                path.display()
            ))
        }
    }
}

// ---------------------------------------------------------------------------
// Raw loopback HTTP
// ---------------------------------------------------------------------------

/// One request to the session. Errors name the transport failure, never a fabricated status.
pub(crate) fn call(target: &LiveTarget, method: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let mut stream = TcpStream::connect_timeout(&loopback(target.port), CONNECT_TIMEOUT)
        .map_err(|error| format!("cannot reach the session at 127.0.0.1:{}: {error}", target.port))?;
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|error| format!("cannot set the session read timeout: {error}"))?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|error| format!("cannot set the session write timeout: {error}"))?;

    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\
         X-Aether-Token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        target.port,
        target.token,
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .and_then(|()| stream.flush())
        .map_err(|error| format!("cannot send the request to the session: {error}"))?;

    let mut raw: Vec<u8> = Vec::with_capacity(8192);
    stream
        .read_to_end(&mut raw)
        .map_err(|error| format!("cannot read the session's answer: {error}"))?;

    let head_end = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| format!("the session answered without an HTTP head ({} bytes)", raw.len()))?;
    let response_head = String::from_utf8_lossy(&raw[..head_end]).to_string();
    let status: u16 = response_head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let mut response_body = raw[head_end + 4..].to_vec();
    // `Connection: close` means the body ends at EOF, but a `Content-Length` (every non-stream route)
    // is still honoured so a chatty middlebox cannot append anything.
    if let Some(length) = response_head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("content-length") {
            value.trim().parse::<usize>().ok()
        } else {
            None
        }
    }) {
        response_body.truncate(length);
    }
    Ok((status, response_body))
}

/// The JSON body of a successful session answer, or the failure the session reported.
pub(crate) fn call_json(target: &LiveTarget, method: &str, path: &str, body: &[u8]) -> Result<(u16, Value), String> {
    let (status, bytes) = call(target, method, path, body)?;
    if bytes.is_empty() {
        return Ok((status, Value::Null));
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(value) => Ok((status, value)),
        Err(error) => Err(format!(
            "the session's answer is not JSON ({error}): {}",
            String::from_utf8_lossy(&bytes)
        )),
    }
}

// ---------------------------------------------------------------------------
// Mode detection
// ---------------------------------------------------------------------------

/// Whether this invocation wants the live transport.
///
/// `--headless` wins over everything (it is the documented way to force the old behaviour), then
/// `--live`, then `AETHER_LIVE=1`. A value of `AETHER_LIVE` other than `1`/`true` never enables it,
/// so `AETHER_LIVE=0` in a shell profile cannot silently attach the CLI to a desktop window.
pub(crate) fn wants_live(inv: &Invocation) -> bool {
    if inv.has("headless") {
        return false;
    }
    if inv.has("live") {
        return true;
    }
    matches!(
        std::env::var("AETHER_LIVE").ok().as_deref(),
        Some("1") | Some("true") | Some("TRUE") | Some("yes")
    )
}

/// The `--session <pid>` value, if any.
pub(crate) fn requested_pid(inv: &Invocation) -> Option<u32> {
    inv.value("session").and_then(|raw| raw.parse::<u32>().ok())
}

/// Whether `command` is one the transport serves.
pub(crate) fn serves(command: &str) -> bool {
    LIVE_COMMANDS.contains(&command)
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

/// Route one invocation over the live transport, or `None` when this command keeps its in-process
/// behaviour.
pub(super) fn maybe_dispatch(command: &str, inv: &Invocation, _ctx: &mut CliContext) -> Option<CliOutcome> {
    if !serves(command) || !wants_live(inv) {
        return None;
    }
    Some(match command {
        "eval" => eval(inv),
        "health" => health(inv),
        "rollback" => rollback(inv),
        "export" => export(inv),
        "edit" => super::edit::live_edit(inv),
        _ => return None,
    })
}

fn target(inv: &Invocation) -> Result<LiveTarget, CliOutcome> {
    discover(requested_pid(inv)).map_err(|reason| {
        CliOutcome::refused(
            503,
            reason,
            Some("live mode was requested (--live / AETHER_LIVE=1) but no session answered".to_string()),
        )
    })
}

/// `eval`: the same request `POST /api/evaluate` takes, with `origin: "cli"` so the GUI's history says
/// who made the change.
fn eval(inv: &Invocation) -> CliOutcome {
    let source = match read_source(inv) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };
    let target = match target(inv) {
        Ok(target) => target,
        Err(outcome) => return outcome,
    };
    let mut request = json!({ "source_code": source, "origin": "cli" });
    if let Some(doc_id) = inv.value("doc") {
        request["doc_id"] = json!(doc_id);
    }
    match call_json(&target, "POST", "/api/evaluate", &serialize(&request)) {
        Ok((status, body)) => outcome_from_envelope(status, body, &target, "eval"),
        Err(reason) => CliOutcome::kernel(reason),
    }
}

/// `health`: forwarded as-is. In live mode the caller wants the **running** session's health, not a
/// fresh private kernel's.
fn health(inv: &Invocation) -> CliOutcome {
    let target = match target(inv) {
        Ok(target) => target,
        Err(outcome) => return outcome,
    };
    match call_json(&target, "GET", "/api/health", b"") {
        Ok((status, body)) => outcome_from_envelope(status, body, &target, "health"),
        Err(reason) => CliOutcome::kernel(reason),
    }
}

/// `rollback <step> [--source …]`: optionally evaluate the program first, then truncate the timeline.
///
/// The workspace that keeps the timeline is the **session's** kernel, so this is the one place where
/// "evaluate here, roll back there" would be a lie: both halves go to the same session.
fn rollback(inv: &Invocation) -> CliOutcome {
    let target = match target(inv) {
        Ok(target) => target,
        Err(outcome) => return outcome,
    };
    if inv.value("file").is_some() || inv.value("source").is_some() {
        let source = match read_source(inv) {
            Ok(source) => source,
            Err(outcome) => return outcome,
        };
        if let Err(outcome) = ensure_evaluated(&target, &source, "rollback") {
            return outcome;
        }
    }
    let Some(raw_step) = inv.positional(0).or_else(|| inv.value("step")) else {
        return CliOutcome::usage(
            "rollback needs a step index: `aether-app --live rollback <step> [--source \"<dsl>\" | --file <path>]`",
        );
    };
    let step: u64 = match raw_step.parse() {
        Ok(step) => step,
        Err(_) => {
            return CliOutcome::usage(format!(
                "step index '{raw_step}' is not a non-negative integer (it is the 0-based index of a \
                 constructive step, as `steps` lists them)"
            ))
        }
    };
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "aether_rollback_to_feature",
            "arguments": { "step_index": step }
        }
    });
    match call_json(&target, "POST", "/api/mcp", &serialize(&request)) {
        Ok((status, body)) => {
            if let Some(error) = body.get("error") {
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("the kernel's JSON-RPC error carried no message")
                    .to_string();
                return CliOutcome::refused(status, message, Some(format!("via {}", target.describe())));
            }
            let result = body.get("result").cloned().unwrap_or(Value::Null);
            CliOutcome::ok(result)
        }
        Err(reason) => CliOutcome::kernel(reason),
    }
}

/// `export <kind> --out <path>|--stdout`: evaluate in the session, then take the artifact from it.
fn export(inv: &Invocation) -> CliOutcome {
    let Some(kind) = inv.positional(0) else {
        return CliOutcome::usage(
            "export needs a kind: `aether-app --live export <kind> ...` (stp/step/igs/iges/stl/dxf/svg/…)",
        );
    };
    let to_stdout = inv.has("stdout");
    let destination = inv.value("out").map(PathBuf::from);
    if destination.is_some() && to_stdout {
        return CliOutcome::usage("--out and --stdout are mutually exclusive: pass exactly one of them");
    }
    if destination.is_none() && !to_stdout {
        return CliOutcome::usage(
            "export needs a destination: `--out <path>` (or `--stdout` for the raw bytes on stdout)",
        );
    }
    let source = match read_source(inv) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };
    let target = match target(inv) {
        Ok(target) => target,
        Err(outcome) => return outcome,
    };
    if let Err(outcome) = ensure_evaluated(&target, &source, "export") {
        return outcome;
    }

    let mut request = json!({});
    if let Some(part_name) = inv.value("part-name") {
        request["part_name"] = json!(part_name);
    }
    let path = format!("/api/export/{kind}");
    let (status, bytes) = match call(&target, "POST", &path, &serialize(&request)) {
        Ok(answer) => answer,
        Err(reason) => return CliOutcome::kernel(reason),
    };
    if !(200..300).contains(&status) {
        // The kernel's refusal is JSON; pass its sentence through instead of a bare status.
        let detail = serde_json::from_slice::<Value>(&bytes)
            .ok()
            .and_then(|value| {
                value
                    .get("error")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| value.get("unavailable").map(|value| value.to_string()))
            })
            .unwrap_or_else(|| String::from_utf8_lossy(&bytes).to_string());
        return CliOutcome::refused(status, detail, Some(format!("via {}", target.describe())));
    }

    let sha256 = super::sha256_hex(&bytes);
    if to_stdout {
        let mut outcome = CliOutcome::ok(json!({
            "kind": kind, "bytes": bytes.len(), "sha256": sha256, "destination": "stdout",
            "session": target.describe(),
        }));
        outcome.binary = Some((bytes, "application/octet-stream"));
        return outcome;
    }
    let destination = destination.expect("checked above");
    if let Err(error) = write_atomic(&destination, &bytes) {
        return CliOutcome::io(format!("cannot write `{}`: {error}", destination.display()));
    }
    CliOutcome::ok(json!({
        "kind": kind,
        "path": destination.display().to_string(),
        "bytes": bytes.len(),
        "sha256": sha256,
        "session": target.describe(),
    }))
}

/// Evaluate `source` in the session and report a refusal as that refusal.
fn ensure_evaluated(target: &LiveTarget, source: &str, command: &str) -> Result<(), CliOutcome> {
    let request = json!({ "source_code": source, "origin": "cli", "include_mesh": false });
    match call_json(target, "POST", "/api/evaluate", &serialize(&request)) {
        Ok((status, _body)) if (200..300).contains(&status) => Ok(()),
        Ok((status, body)) => Err(CliOutcome::refused(
            status,
            body.get("error")
                .and_then(Value::as_str)
                .unwrap_or("the session refused the program")
                .to_string(),
            Some(format!("{command} evaluated the program on {}", target.describe())),
        )),
        Err(reason) => Err(CliOutcome::kernel(reason)),
    }
}

/// Turn a session answer into the standard CLI envelope: 2xx is `ok`, everything else keeps the
/// session's own `error` sentence.
fn outcome_from_envelope(status: u16, body: Value, target: &LiveTarget, command: &str) -> CliOutcome {
    if (200..300).contains(&status) {
        let mut outcome = CliOutcome::ok_status(status, body);
        outcome.detail = Some(format!(
            "{command} executed by the live session ({})",
            target.describe()
        ));
        return outcome;
    }
    let reason = body
        .get("error")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("the session answered {status} without an error sentence"));
    CliOutcome::refused(status, reason, Some(format!("live session {}", target.describe())))
}

fn serialize(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Invocation;

    fn invocation(tokens: &[&str]) -> Invocation {
        let owned: Vec<String> = tokens.iter().map(|token| token.to_string()).collect();
        Invocation::from_tokens("eval", &owned)
    }

    /// The default mode is the old one. This is the single most important property of the transport:
    /// a bare `eval` must never attach to a human's desktop session.
    #[test]
    fn live_mode_is_opt_in_and_headless_wins() {
        let plain = invocation(&["--source", "let a = box(dx = 1.0mm);"]);
        assert!(!wants_live(&plain), "a plain invocation must stay in-process");

        let live = invocation(&["--live", "--source", "x"]);
        assert!(wants_live(&live), "--live opts in");

        let both = invocation(&["--live", "--headless", "--source", "x"]);
        assert!(!wants_live(&both), "--headless overrides --live");

        let explicit = invocation(&["--headless", "--source", "x"]);
        assert!(!wants_live(&explicit), "--headless forces the in-process mode");
    }

    #[test]
    fn only_the_forwarded_commands_use_the_transport() {
        for command in ["eval", "edit", "rollback", "export", "health"] {
            assert!(serves(command), "{command} must be forwarded in live mode");
        }
        // `steps`/`snapshot`/`plan`/`verify`/… stay in-process: forwarding them would add latency
        // without changing what the session learns.
        for command in ["steps", "snapshot", "version", "help", "script"] {
            assert!(!serves(command), "{command} must keep its in-process behaviour");
        }
    }

    #[test]
    fn the_session_file_path_honours_the_override() {
        let previous = std::env::var_os("AETHER_SESSION_FILE");
        std::env::set_var("AETHER_SESSION_FILE", "/tmp/aether-wp191-explicit.json");
        assert_eq!(
            session_file_path(),
            Some(PathBuf::from("/tmp/aether-wp191-explicit.json"))
        );
        match previous {
            Some(value) => std::env::set_var("AETHER_SESSION_FILE", value),
            None => std::env::remove_var("AETHER_SESSION_FILE"),
        }
    }

    #[test]
    fn discovery_reports_a_missing_session_as_a_missing_session() {
        let previous = std::env::var_os("AETHER_SESSION_FILE");
        let missing = std::env::temp_dir().join(format!("aether-wp191-missing-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&missing);
        std::env::set_var("AETHER_SESSION_FILE", &missing);
        let error = discover(None).expect_err("a missing record must be reported");
        assert!(error.contains("no running session"), "{error}");
        assert!(error.contains("--serve") || error.contains("workbench"), "{error}");
        match previous {
            Some(value) => std::env::set_var("AETHER_SESSION_FILE", value),
            None => std::env::remove_var("AETHER_SESSION_FILE"),
        }
    }

    #[test]
    fn a_record_for_a_dead_port_is_reported_as_stale_and_removed() {
        let previous = std::env::var_os("AETHER_SESSION_FILE");
        let path = std::env::temp_dir().join(format!("aether-wp191-stale-{}.json", std::process::id()));
        // Bind and immediately release a port, so nothing is listening on it.
        let port = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            listener.local_addr().expect("addr").port()
        };
        std::fs::write(
            &path,
            json!({ "pid": 999_999, "port": port, "token": "deadbeef", "started_at": 1 }).to_string(),
        )
        .expect("write the stale record");
        std::env::set_var("AETHER_SESSION_FILE", &path);
        let error = discover(None).expect_err("a dead port must be reported");
        assert!(error.contains("not listening"), "{error}");
        assert!(
            !path.exists(),
            "a stale record must be removed so the next call is honest"
        );
        match previous {
            Some(value) => std::env::set_var("AETHER_SESSION_FILE", value),
            None => std::env::remove_var("AETHER_SESSION_FILE"),
        }
    }

    #[test]
    fn a_mismatched_pid_is_refused_by_name() {
        let previous = std::env::var_os("AETHER_SESSION_FILE");
        let path = std::env::temp_dir().join(format!("aether-wp191-pid-{}.json", std::process::id()));
        std::fs::write(
            &path,
            json!({ "pid": 4321, "port": 1, "token": "t", "started_at": 1 }).to_string(),
        )
        .expect("write the record");
        std::env::set_var("AETHER_SESSION_FILE", &path);
        let error = discover(Some(1234)).expect_err("a different pid must be refused");
        assert!(error.contains("--session 1234"), "{error}");
        assert!(error.contains("pid 4321"), "{error}");
        match previous {
            Some(value) => std::env::set_var("AETHER_SESSION_FILE", value),
            None => std::env::remove_var("AETHER_SESSION_FILE"),
        }
    }
}
