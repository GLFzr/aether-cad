//! W10.1 — the CLI-first command surface (`aether-app <command> [options]`).
//!
//! Decisions this module implements (`docs/CLI_PLAN.md` §3, D-CLI-1..6):
//!
//! * **D-CLI-1 — one binary.** Subcommands live in this crate next to the legacy flags. `main.rs`
//!   sniffs `argv[1]` for a known command word *before* it looks at any `--flag`; a word that starts
//!   with `-` can never be a subcommand, so `--serve/--ui/--open/--mcp-stdio/--build-*` keep their
//!   exact old behaviour.
//! * **D-CLI-2 — in-process dispatch, no loopback HTTP.** Every command calls
//!   [`LiveAppBackend::dispatch_http`] directly: no port, no network stack, and the CLI answers from
//!   the *same function* the WebUI/HTTP path uses, so the two surfaces cannot drift.
//! * **D-CLI-3 — envelope around the kernel's own response.** [`CliOutcome::data`] is the kernel
//!   bytes parsed into JSON and otherwise untouched. The envelope adds only
//!   `ok/schema_version/command/status[/view]`. `steps` is the one deliberate exception and says so
//!   with `view: "projection"`.
//! * **D-CLI-4 — one backend per process.** [`CliContext`] builds its [`LiveAppBackend`] lazily, so
//!   `help`/`version` never pay for a kernel instance.
//! * **D-CLI-6 — honesty rules.** A refusal is reported as a refusal: `ok:false`, a non-zero exit
//!   code, and the kernel's own sentence verbatim in `error.reason`. Nothing that did not happen is
//!   reported as success, and `--out` never leaves a half-written file behind ([`write_atomic`]).
//!
//! Output discipline: stdout carries **exactly one JSON document** (`serde_json::to_vec`, or
//! `to_vec_pretty` + one trailing newline for `--pretty`). The only raw-stdout exceptions are the
//! `--out/--stdout` binary channel and `help <cmd>` human text, both of which travel through
//! [`CliOutcome::binary`] with their own content type. Human progress/warnings go to stderr.

use std::collections::BTreeMap;
use std::io::Write;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::server::LiveAppBackend;

pub mod ai;
pub mod delivery;
/// WP-19.1: `aether edit` — the lossless source-rewriting command (`edit.deleteFeature`).
pub mod edit;
pub mod kernel;
/// WP-19.1: the `--live` / `--session <pid>` / `--headless` transport and the session discovery that
/// feeds it.
pub mod live;
pub mod script;
pub mod selection;
/// WP-19.1: `aether ui <subcommand>` — read and drive the running workbench's surface.
pub mod ui;

/// JSON envelope schema version (`docs/CLI_PLAN.md` §5). Additive fields do not bump it; removing a
/// field or changing its meaning must bump the major.
pub const SCHEMA_VERSION: &str = "1.0";

/// Long/short flag names that never consume the following token.
///
/// Everything else follows one rule (documented in [`Invocation::from_tokens`]): a long flag that is
/// not listed here takes the next token as its value when that token exists and does not start with
/// `-`. Later W10 modules that need a new *boolean* flag must extend this list; value-taking flags
/// need no registration, and `--name=value` is always unambiguous.
const BOOLEAN_FLAGS: &[&str] = &[
    "all",
    "close",
    "compact",
    "debug",
    "disable",
    "dry-run",
    "force",
    "headless",
    "help",
    "json",
    "keep-going",
    "live",
    "mesh",
    "no-mesh",
    "open",
    "pretty",
    "quiet",
    "schema",
    "stdout",
    "ui",
    "verbose",
    "version",
];

/// Monotonic per-process counter that keeps concurrent [`write_atomic`] calls on the same
/// destination from picking the same temporary name.
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

// ---------------------------------------------------------------------------
// Invocation: one parse of `argv[1..]`
// ---------------------------------------------------------------------------

/// One parsed command line: the command word, its positional arguments and its flags.
///
/// Flags are stored without their leading dashes (`--source` → `"source"`, `-h` → `"help"`), in a
/// [`BTreeMap`] so iteration is deterministic (handy for `--script` in W10.5 and for tests).
#[derive(Debug, Clone, Default)]
pub struct Invocation {
    pub command: String,
    pub positionals: Vec<String>,
    pub flags: BTreeMap<String, Vec<String>>,
    pub pretty: bool,
}

impl Invocation {
    /// Parse the tokens that follow the command word.
    ///
    /// The rules, in order, for each token:
    /// 1. `--` ends option parsing: every later token is positional.
    /// 2. `--name=value` → flag `name` with that one value (repeatable; values accumulate).
    /// 3. `--name` → a flag that takes the next token as its value **iff** `name` is not in
    ///    [`BOOLEAN_FLAGS`] and the next token neither starts with `-` nor is a flag — the single
    ///    exception being a bare `-`, which is the documented stdin spelling (`--source -`).
    ///    Otherwise it is a presence-only flag.
    /// 4. `-x` (any length, single dash, not a number) → flag `x`, with `-h`/`-V` normalised to
    ///    `help`/`version`. A *negative number* such as `-1` stays positional, so
    ///    `snapshot -1` reaches the command's own integer check instead of being read as a flag.
    /// 5. Anything else is positional.
    ///
    /// `pretty` is `--pretty` unless `--compact` is also present: at most one of the two may decide
    /// the wire form, and the AI-facing compact form wins.
    pub fn from_tokens(command: &str, tokens: &[String]) -> Self {
        let mut positionals = Vec::new();
        let mut flags: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut index = 0usize;

        while let Some(token) = tokens.get(index) {
            index += 1;

            if token == "--" {
                positionals.extend(tokens[index..].iter().cloned());
                break;
            }

            if let Some(rest) = token.strip_prefix("--") {
                if rest.is_empty() {
                    positionals.push(token.clone());
                    continue;
                }
                let (name, attached) = match rest.split_once('=') {
                    Some((name, value)) => (name, Some(value.to_string())),
                    None => (rest, None),
                };
                let value = match attached {
                    Some(value) => Some(value),
                    None => {
                        // A bare `-` is a value, not a flag: `--source -` is the documented stdin
                        // spelling. Every other `-…` token is the next flag.
                        let next_is_value = !BOOLEAN_FLAGS.contains(&name)
                            && tokens
                                .get(index)
                                .is_some_and(|next| next == "-" || !next.starts_with('-'));
                        if next_is_value {
                            index += 1;
                            tokens.get(index - 1).cloned()
                        } else {
                            None
                        }
                    }
                };
                let slot = flags.entry(name.to_string()).or_default();
                if let Some(value) = value {
                    slot.push(value);
                }
                continue;
            }

            if let Some(rest) = token.strip_prefix('-') {
                if !rest.is_empty() && rest.parse::<f64>().is_err() {
                    let name = match rest {
                        "h" => "help",
                        "V" => "version",
                        other => other,
                    };
                    flags.entry(name.to_string()).or_default();
                    continue;
                }
            }

            positionals.push(token.clone());
        }

        let pretty = flags.contains_key("pretty") && !flags.contains_key("compact");
        Self {
            command: command.to_string(),
            positionals,
            flags,
            pretty,
        }
    }

    /// Whether the flag was written at all (with or without a value).
    pub fn has(&self, name: &str) -> bool {
        self.flags.contains_key(name)
    }

    /// The first value attached to `name` (`--out a --out b` → `a`).
    pub fn value(&self, name: &str) -> Option<&str> {
        self.flags
            .get(name)
            .and_then(|values| values.first())
            .map(String::as_str)
    }

    /// Every value attached to `name`, in command-line order.
    pub fn values(&self, name: &str) -> &[String] {
        match self.flags.get(name) {
            Some(values) => values,
            None => &[],
        }
    }

    /// The n-th positional argument (0-based).
    pub fn positional(&self, index: usize) -> Option<&str> {
        self.positionals.get(index).map(String::as_str)
    }
}

// ---------------------------------------------------------------------------
// Outcome: what a command produced
// ---------------------------------------------------------------------------

/// Which of the five exit-code classes a command landed in (`docs/CLI_PLAN.md` §5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutKind {
    /// 2xx and a real result.
    Ok,
    /// The caller asked for something that cannot be interpreted: exit 2.
    Usage,
    /// The kernel refused the request (4xx / explicit `refused`): exit 3.
    Refused,
    /// The kernel faulted (5xx / panic / unencodable response): exit 4.
    Kernel,
    /// Reading or writing a file/stdin failed: exit 5.
    Io,
}

impl OutKind {
    /// The `error.kind` string of the failure envelope.
    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Usage => "usage",
            Self::Refused => "refused",
            Self::Kernel => "kernel",
            Self::Io => "io",
        }
    }

    /// The stable process exit code (§5.3 — a frozen API).
    fn exit_code(self) -> i32 {
        match self {
            Self::Ok => 0,
            Self::Usage => 2,
            Self::Refused => 3,
            Self::Kernel => 4,
            Self::Io => 5,
        }
    }
}

/// One command's result, before it is turned into the JSON envelope.
///
/// `data` is always the kernel's own response (or `Value::Null` when there is none). A failure keeps
/// it too, because dropping the kernel body would hide the evidence behind the refusal.
#[derive(Debug, Clone)]
pub struct CliOutcome {
    pub status: u16,
    pub view: Option<&'static str>,
    pub data: Value,
    pub kind: OutKind,
    pub reason: Option<String>,
    pub detail: Option<String>,
    /// Raw stdout payload (binary mesh or `help` human text) plus its content type. When set, the
    /// JSON envelope is *not* written: stdout carries these bytes only.
    pub binary: Option<(Vec<u8>, &'static str)>,
}

impl CliOutcome {
    /// A successful result with the kernel's HTTP status 200.
    pub fn ok(data: Value) -> Self {
        Self {
            status: 200,
            view: None,
            data,
            kind: OutKind::Ok,
            reason: None,
            detail: None,
            binary: None,
        }
    }

    /// A successful result that keeps the kernel's own 2xx status.
    pub fn ok_status(status: u16, data: Value) -> Self {
        Self {
            status,
            ..Self::ok(data)
        }
    }

    /// A derived view over the kernel response (currently only `steps`).
    pub fn projection(data: Value) -> Self {
        Self {
            view: Some("projection"),
            ..Self::ok(data)
        }
    }

    /// The kernel refused: exit 3, `error.reason` holds the kernel's own sentence.
    pub fn refused(status: u16, reason: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            status,
            view: None,
            data: Value::Null,
            kind: OutKind::Refused,
            reason: Some(reason.into()),
            detail,
            binary: None,
        }
    }

    /// The invocation itself is wrong (unknown command, missing/exclusive arguments): exit 2.
    pub fn usage(reason: impl Into<String>) -> Self {
        Self {
            status: 400,
            kind: OutKind::Usage,
            ..Self::refused(400, reason, None)
        }
    }

    /// Reading or writing a file failed: exit 5.
    pub fn io(reason: impl Into<String>) -> Self {
        Self {
            status: 500,
            kind: OutKind::Io,
            ..Self::refused(500, reason, None)
        }
    }

    /// The kernel (or the boundary around it) faulted: exit 4.
    pub fn kernel(reason: impl Into<String>) -> Self {
        Self {
            status: 500,
            kind: OutKind::Kernel,
            ..Self::refused(500, reason, None)
        }
    }
}

// ---------------------------------------------------------------------------
// Context: one lazily built backend
// ---------------------------------------------------------------------------

/// The per-process command context. The [`LiveAppBackend`] is built on first use so `help` and
/// `version` answer without instantiating a kernel (D-CLI-4: one backend per process, no daemon).
#[derive(Default)]
pub struct CliContext {
    backend: Option<LiveAppBackend>,
}

impl CliContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// The process's one backend, constructed on first call.
    pub fn backend(&mut self) -> &LiveAppBackend {
        self.backend.get_or_insert_with(LiveAppBackend::new)
    }
}

// ---------------------------------------------------------------------------
// Command catalogue
// ---------------------------------------------------------------------------

/// One command's self-description (`help --json` is generated from these, so the catalogue can
/// never disagree with the dispatcher: an entry without an implementation is a defect, and an
/// implementation without an entry is invisible to an AI caller).
#[derive(Debug, Clone, Copy)]
pub struct CommandSpec {
    pub name: &'static str,
    pub summary: &'static str,
    pub usage: &'static str,
    pub flags: &'static [&'static str],
    /// Delivery phase from `docs/CLI_PLAN.md` §4/§9 (`1` = W10.1 kernel skeleton).
    pub phase: u8,
}

/// The commands implemented in this file (`help`/`version` are static, so they need no kernel).
const CORE_COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "help",
        summary: "Describe the CLI surface: human-readable text, or --json for the machine-readable command list.",
        usage: "aether-app help [<command>] [--json] [--pretty|--compact]",
        flags: &["json", "pretty", "compact"],
        phase: 1,
    },
    CommandSpec {
        name: "version",
        summary: "Report the binary version and the JSON envelope schema version (AI discovery).",
        usage: "aether-app version [--json] [--pretty|--compact]",
        flags: &["json", "pretty", "compact"],
        phase: 1,
    },
];

/// A submodule's dispatcher: `(command, invocation, context) -> outcome`.
type ModuleDispatch = fn(&str, &Invocation, &mut CliContext) -> CliOutcome;

/// The W10 module table. Every module is called through this table even while its `COMMANDS` is
/// empty, so a later agent only has to fill in its own file: the router here is already wired.
///
/// WP-19.1 appended `edit` (the source rewriter, `edit.deleteFeature`) and `ui` (the surface command
/// family). Both are ordinary entries: the router needed no special case, only two more rows.
fn module_registry() -> [(&'static [CommandSpec], ModuleDispatch); 6] {
    [
        (delivery::COMMANDS, delivery::dispatch),
        (ai::COMMANDS, ai::dispatch),
        (selection::COMMANDS, selection::dispatch),
        (script::COMMANDS, script::dispatch),
        (edit::COMMANDS, edit::dispatch),
        (ui::COMMANDS, ui::dispatch),
    ]
}

/// Every command this binary knows, sorted by name with duplicates removed (first definition wins:
/// core, then `kernel`, then the W10 module table).
pub fn commands() -> Vec<&'static CommandSpec> {
    let mut specs: Vec<&'static CommandSpec> = Vec::new();
    specs.extend(CORE_COMMANDS.iter());
    specs.extend(kernel::COMMANDS.iter());
    for (module_commands, _) in module_registry() {
        specs.extend(module_commands.iter());
    }
    specs.sort_by_key(|spec| spec.name);
    specs.dedup_by_key(|spec| spec.name);
    specs
}

/// Whether `word` names a CLI subcommand. `main.rs` uses this to decide whether `argv[1]` is a
/// subcommand or a legacy flag; a word starting with `-` is never even asked about.
pub fn is_cli_command(word: &str) -> bool {
    commands().iter().any(|spec| spec.name == word)
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

/// Route one invocation. Core commands come first, then the kernel commands, then the W10 module
/// table; anything else is a usage error that names the commands that *do* exist.
fn dispatch(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let command = inv.command.as_str();

    match command {
        "help" => return help(inv),
        "version" => return version(),
        _ => {}
    }
    // WP-19.1: the live transport intercepts the commands that read or mutate the *session's*
    // workspace (`eval`/`edit`/`rollback`/`export`/`health`) **before** the in-process modules see
    // them. Everything not on that list keeps the in-process path unchanged, which is what
    // `headless_eval_never_touches_a_running_hub` guards.
    if let Some(outcome) = live::maybe_dispatch(command, inv, ctx) {
        return outcome;
    }
    if kernel::COMMANDS.iter().any(|spec| spec.name == command) {
        return kernel::dispatch(command, inv, ctx);
    }
    for (module_commands, dispatch_module) in module_registry() {
        if module_commands.iter().any(|spec| spec.name == command) {
            return dispatch_module(command, inv, ctx);
        }
    }

    let known = commands().iter().map(|spec| spec.name).collect::<Vec<_>>().join(", ");
    CliOutcome::usage(format!(
        "unknown command '{command}'; known commands: {known} (run `help --json` for the machine-readable list)"
    ))
}

/// `help [<command>] [--json]`: the self-description an AI caller starts from.
///
/// Bare `help` / `help <command>` writes human text (this is the one command a human types by hand);
/// `--json` writes the same catalogue inside the standard envelope.
fn help(inv: &Invocation) -> CliOutcome {
    let requested = inv.positional(0);
    let selected: Vec<&'static CommandSpec> = match requested {
        Some(name) => {
            let matches: Vec<&'static CommandSpec> = commands().into_iter().filter(|spec| spec.name == name).collect();
            if matches.is_empty() {
                return CliOutcome::usage(format!(
                    "help has no entry for '{name}'; run `help --json` to list every command"
                ));
            }
            matches
        }
        None => commands(),
    };

    if inv.has("json") {
        let entries: Vec<Value> = selected
            .iter()
            .map(|spec| {
                serde_json::json!({
                    "name": spec.name,
                    "summary": spec.summary,
                    "usage": spec.usage,
                    "flags": spec.flags,
                    "phase": spec.phase,
                })
            })
            .collect();
        return CliOutcome::ok(serde_json::json!({
            "schema_version": SCHEMA_VERSION,
            "commands": entries,
        }));
    }

    let mut text = format!(
        "aether-app {} — AETHER-CAD command line (schema_version {SCHEMA_VERSION})\n\
         Commands are addressed as `aether-app <command> [options]`; every command writes one JSON \
         document to stdout (`--pretty` for humans) and returns 0/2/3/4/5 for \
         ok/usage/refused/kernel-fault/io.\n",
        env!("CARGO_PKG_VERSION")
    );
    for spec in &selected {
        text.push_str(&format!(
            "\n  {}\n      {}\n      usage: {}\n      flags: {}\n      phase: {}\n",
            spec.name,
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

/// `version`: the two version numbers an AI needs to pin a contract against.
fn version() -> CliOutcome {
    CliOutcome::ok(serde_json::json!({
        "name": "aether-app",
        "version": env!("CARGO_PKG_VERSION"),
        "schema_version": SCHEMA_VERSION,
    }))
}

// ---------------------------------------------------------------------------
// Public helpers shared with the W10 modules
// ---------------------------------------------------------------------------

/// Lowercase hexadecimal SHA-256 of `bytes`, reusing the crate's dependency-free implementation
/// (`crate::sha256`, the same one the WP-I5 UI integrity table uses).
pub fn sha256_hex(bytes: &[u8]) -> String {
    crate::sha256::hex(bytes)
}

/// Route one already-parsed invocation against a caller-held [`CliContext`] (W10.5 `script`).
///
/// `script` runs several commands **inside one process** so they share the kernel workspace — that
/// is the whole point (`anchors add` then `anchors list`, a parameter sweep, an import then an
/// audit). It therefore needs exactly the routing a one-shot `run` uses, minus process-level I/O.
pub fn dispatch_with_context(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    dispatch(inv, ctx)
}

/// The process exit code a single outcome would produce (0/2/3/4/5).
pub fn outcome_exit_code(outcome: &CliOutcome) -> i32 {
    outcome.kind.exit_code()
}

/// The documented envelope for one outcome as a value — the same shape `run` writes, so a
/// multi-command `script` report stays byte-for-byte understandable next to a one-shot call.
pub fn outcome_envelope(command: &str, outcome: &CliOutcome) -> Value {
    if outcome.kind == OutKind::Ok {
        let mut value = serde_json::json!({
            "ok": true,
            "schema_version": SCHEMA_VERSION,
            "command": command,
            "status": outcome.status,
            "data": outcome.data.clone(),
        });
        if let Some(view) = outcome.view {
            value["view"] = Value::from(view);
        }
        return value;
    }

    let mut value = serde_json::json!({
        "ok": false,
        "schema_version": SCHEMA_VERSION,
        "command": command,
        "status": outcome.status,
        "error": {
            "kind": outcome.kind.as_str(),
            "reason": outcome
                .reason
                .clone()
                .unwrap_or_else(|| "the command failed without reporting a reason".to_string()),
            "detail": outcome.detail.clone(),
        },
    });
    if !outcome.data.is_null() {
        value["data"] = outcome.data.clone();
    }
    value
}

/// Write `bytes` to `path` atomically: a unique temporary file in the **same directory**
/// (`.tmp-<pid>-<counter>-<file name>`), then one rename over the destination.
///
/// Why: `--out` must never leave a half-written file that a later reader would mistake for a real
/// artifact (D-CLI-6). A failure at any step removes the temporary file and returns the error, so a
/// non-zero exit code always means "the destination was not replaced".
///
/// The parent directory is *not* created: a missing directory is reported as an IO error (exit 5)
/// instead of being silently conjured, so the caller learns that it pointed at a wrong path.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let directory: PathBuf = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let Some(file_name) = path.file_name() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("`{}` names no file to write", path.display()),
        ));
    };
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = directory.join(format!(
        ".tmp-{}-{sequence}-{}",
        std::process::id(),
        file_name.to_string_lossy()
    ));

    let written = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(error) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

/// Read the AetherScript source a command was given: `--file <path>`, `--source "<dsl>"`, or
/// `--source -` for stdin. Exactly one of them; asking for two is a usage error, never a silent
/// preference for one of them.
///
/// `--file` that cannot be read is a *usage* error (exit 2 — §5.3 lists a non-existent file under
/// usage), while a failure to read stdin is an IO error (exit 5).
// The `Err` type is the outcome itself, because a source that cannot be read *is* a finished
// command result (usage or io) with its own exit code — not a separate error taxonomy. Clippy sees a
// large `Err` variant (~144 bytes); that is the price of the frozen W10.1 signature, and boxing it
// would change the API every later module codes against.
#[allow(clippy::result_large_err)]
pub fn read_source(inv: &Invocation) -> Result<String, CliOutcome> {
    match (inv.value("file"), inv.value("source")) {
        (Some(_), Some(_)) => Err(CliOutcome::usage(
            "--file and --source are mutually exclusive: pass exactly one of them (`--source -` reads stdin)",
        )),
        (Some(path), None) => std::fs::read_to_string(path)
            .map_err(|error| CliOutcome::usage(format!("cannot read --file `{path}`: {error}"))),
        (None, Some("-")) => {
            let mut source = String::new();
            match std::io::Read::read_to_string(&mut std::io::stdin(), &mut source) {
                Ok(_) => Ok(source),
                Err(error) => Err(CliOutcome::io(format!(
                    "cannot read the AetherScript source from stdin: {error}"
                ))),
            }
        }
        (None, Some(source)) => Ok(source.to_string()),
        (None, None) => Err(CliOutcome::usage(
            "no AetherScript source: pass --source \"<dsl>\", --source - (stdin), or --file <path>",
        )),
    }
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// Run one CLI invocation against the real process stdout/stderr and return the exit code.
pub fn run(args: &[String]) -> i32 {
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();
    run_with_io(args, &mut out, &mut err)
}

/// Testable core of [`run`]: identical behaviour, injected writers.
///
/// A panic anywhere below becomes a `kind: "kernel"` failure with exit code 4 — the CLI never
/// reports a crash as success, and stdout still carries exactly one JSON document.
pub fn run_with_io(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    match std::panic::catch_unwind(AssertUnwindSafe(|| execute(args, stdout, stderr))) {
        Ok(code) => code,
        Err(payload) => {
            let message = panic_message(payload.as_ref());
            let _ = writeln!(stderr, "aether-app cli: internal error: {message}");
            let pretty = args.iter().any(|argument| argument == "--pretty")
                && !args.iter().any(|argument| argument == "--compact");
            let outcome = CliOutcome {
                detail: Some("panic caught at the CLI boundary; no result was reported as success".to_string()),
                ..CliOutcome::kernel(message)
            };
            let command = args.first().map_or("", String::as_str);
            finish(stdout, stderr, command, &outcome, pretty)
        }
    }
}

fn execute(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let Some(command) = args.first() else {
        let outcome = CliOutcome::usage("missing command; run `help --json` for the command list");
        return finish(stdout, stderr, "", &outcome, false);
    };
    let invocation = Invocation::from_tokens(command, &args[1..]);
    let mut context = CliContext::new();
    let outcome = dispatch(&invocation, &mut context);
    finish(stdout, stderr, &invocation.command, &outcome, invocation.pretty)
}

/// Serialise one outcome and write it to stdout. Returns the process exit code.
fn finish(stdout: &mut dyn Write, stderr: &mut dyn Write, command: &str, outcome: &CliOutcome, pretty: bool) -> i32 {
    // Raw channel: binary mesh, or `help` human text. Exactly one of these or the JSON envelope.
    if let Some((bytes, _content_type)) = &outcome.binary {
        return match stdout.write_all(bytes).and_then(|()| stdout.flush()) {
            Ok(()) => outcome.kind.exit_code(),
            Err(error) => {
                let _ = writeln!(stderr, "aether-app cli: cannot write to stdout: {error}");
                OutKind::Io.exit_code()
            }
        };
    }

    let encoded = match outcome.kind {
        OutKind::Ok => serialize(
            &SuccessEnvelope {
                ok: true,
                schema_version: SCHEMA_VERSION,
                command,
                status: outcome.status,
                view: outcome.view,
                data: &outcome.data,
            },
            pretty,
        ),
        _ => serialize(
            &FailureEnvelope {
                ok: false,
                schema_version: SCHEMA_VERSION,
                command,
                status: outcome.status,
                error: ErrorBody {
                    kind: outcome.kind.as_str(),
                    reason: outcome
                        .reason
                        .as_deref()
                        .unwrap_or("the command failed without reporting a reason"),
                    detail: outcome.detail.as_deref(),
                },
                data: if outcome.data.is_null() {
                    None
                } else {
                    Some(&outcome.data)
                },
            },
            pretty,
        ),
    };

    let bytes = match encoded {
        Ok(bytes) => bytes,
        Err(error) => {
            let _ = writeln!(stderr, "aether-app cli: cannot encode the JSON envelope: {error}");
            let command = serde_json::to_string(command).unwrap_or_else(|_| "\"\"".to_string());
            let raw = format!(
                "{{\"ok\":false,\"schema_version\":\"{SCHEMA_VERSION}\",\"command\":{command},\
                 \"status\":500,\"error\":{{\"kind\":\"kernel\",\
                 \"reason\":\"the CLI could not encode the JSON envelope\"}}}}"
            );
            let _ = stdout.write_all(raw.as_bytes());
            let _ = stdout.flush();
            return OutKind::Kernel.exit_code();
        }
    };

    match stdout.write_all(&bytes).and_then(|()| stdout.flush()) {
        Ok(()) => outcome.kind.exit_code(),
        Err(error) => {
            let _ = writeln!(stderr, "aether-app cli: cannot write to stdout: {error}");
            OutKind::Io.exit_code()
        }
    }
}

fn serialize<T: serde::Serialize>(value: &T, pretty: bool) -> Result<Vec<u8>, serde_json::Error> {
    if pretty {
        // One trailing newline so a human's prompt starts on its own line; `serde_json` already
        // produced the indented body.
        let mut bytes = serde_json::to_vec_pretty(value)?;
        bytes.push(b'\n');
        Ok(bytes)
    } else {
        serde_json::to_vec(value)
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    "the CLI panicked with a payload that is neither &str nor String".to_string()
}

// ---------------------------------------------------------------------------
// Envelopes (§5.1 / §5.2) — explicit structs so the documented field order survives serialisation
// (serde_json's default `Map` is key-sorted, which would scramble a hand-written `json!` object).
// ---------------------------------------------------------------------------

#[derive(serde::Serialize)]
struct SuccessEnvelope<'a> {
    ok: bool,
    schema_version: &'static str,
    command: &'a str,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    view: Option<&'static str>,
    data: &'a Value,
}

#[derive(serde::Serialize)]
struct FailureEnvelope<'a> {
    ok: bool,
    schema_version: &'static str,
    command: &'a str,
    status: u16,
    error: ErrorBody<'a>,
    /// The kernel's own response, kept verbatim when it has one (never a rewritten summary).
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<&'a Value>,
}

#[derive(serde::Serialize)]
struct ErrorBody<'a> {
    kind: &'static str,
    reason: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<&'a str>,
}
