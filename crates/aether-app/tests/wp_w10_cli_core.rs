//! W10.1 — the CLI-first skeleton must be honest, machine-readable and stable.
//!
//! Every test drives the *shipped* entry point `aether_app::cli::run_with_io` with in-memory
//! `Vec<u8>` writers, so what is asserted here is exactly what a process writes to stdout/stderr:
//!
//! * stdout is one JSON document per call (`help <cmd>` human text and `--out`/`--stdout` binary
//!   being the two documented exceptions, both covered below);
//! * the envelope carries `ok/schema_version/command/status`, the kernel's response in `data`, and
//!   a failure is never dressed up as a success;
//! * exit codes are the frozen §5.3 API: 0 ok, 2 usage, 3 kernel refusal, 4 kernel fault, 5 io.
//!
//! The kernel sentence in test `syntax_error_is_refused_with_the_kernel_sentence_verbatim` is not
//! hardcoded: the test reads the same refusal straight from `LiveAppBackend::dispatch_http` and
//! demands byte equality, which is the only way to prove the CLI neither re-words nor truncates it.

use serde_json::Value;

use aether_app::cli;
use aether_app::server::LiveAppBackend;

/// Smallest program the shipped DSL accepts. The named form is the honest one: `box(1, 2, 3)` parses
/// (the parser names positional arguments `arg0..`), but `dx/dy/dz` then silently fall back to their
/// 100/80/50 mm defaults — so every fixture here spells the arguments out.
const ONE_STEP_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);";

/// A real two-step constructive program (`server.rs`'s own `TWO_STEP_SOURCE` fixture): the evaluator
/// writes one snapshot per pipeline stage, so `snapshots` holds exactly two entries.
const TWO_STEP_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)\n    \
     |> drill_hole(center = [10.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm);";

/// A program the compiler must reject: the call is never closed.
const BROKEN_SOURCE: &str = "let base = box(dx = 20.0mm";

struct Run {
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

impl Run {
    /// stdout as the one JSON document it is contractually required to be.
    fn json(&self) -> Value {
        serde_json::from_slice(&self.stdout).unwrap_or_else(|error| {
            panic!(
                "stdout must be one JSON document ({error}); got {:?} (stderr: {:?})",
                String::from_utf8_lossy(&self.stdout),
                self.stderr
            )
        })
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
}

fn invoke(args: &[&str]) -> Run {
    let owned: Vec<String> = args.iter().map(|argument| argument.to_string()).collect();
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let code = cli::run_with_io(&owned, &mut stdout, &mut stderr);
    Run {
        code,
        stdout,
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    }
}

// ---------------------------------------------------------------------------
// 1. discovery
// ---------------------------------------------------------------------------

#[test]
fn help_json_lists_the_phase1_commands() {
    let run = invoke(&["help", "--json"]);
    assert_eq!(run.code, 0, "help --json must succeed; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["command"], Value::String("help".to_string()));
    assert_eq!(
        envelope["schema_version"],
        Value::String(cli::SCHEMA_VERSION.to_string())
    );

    let data = &envelope["data"];
    assert_eq!(
        data["schema_version"],
        Value::String(cli::SCHEMA_VERSION.to_string()),
        "the payload repeats the schema version so it survives being piped alone"
    );
    let commands = data["commands"]
        .as_array()
        .unwrap_or_else(|| panic!("help --json must carry data.commands[]; got {data}"));
    let names: Vec<&str> = commands.iter().filter_map(|entry| entry["name"].as_str()).collect();
    for expected in ["eval", "steps", "health", "snapshot", "help", "version"] {
        assert!(
            names.contains(&expected),
            "help --json must announce '{expected}'; it announced {names:?}"
        );
    }
    for entry in commands {
        for field in ["name", "summary", "usage", "flags", "phase"] {
            assert!(
                !entry[field].is_null(),
                "every command spec needs '{field}'; entry={entry}"
            );
        }
        // `phase` is the CLI_PLAN phase number (1..=5), not a constant: W10.1 ships phase 1, W10.2
        // phase 2, W10.3 phase 3 … A module that reports a phase outside the plan is a lie about
        // which milestone it belongs to, so the range is checked here and each module pins its own
        // exact number in its own test file.
        let phase = entry["phase"]
            .as_u64()
            .unwrap_or_else(|| panic!("phase must be a plan phase number; entry={entry}"));
        assert!(
            (1..=5).contains(&phase),
            "phase must be one of the CLI_PLAN milestone numbers 1..=5; entry={entry}"
        );
        // The six Phase-1 commands are this module's own contract and may never drift.
        if matches!(
            entry["name"].as_str(),
            Some("eval" | "steps" | "snapshot" | "health" | "help" | "version")
        ) {
            assert_eq!(
                entry["phase"],
                Value::from(1u8),
                "W10.1 ships phase 1 for its own commands; entry={entry}"
            );
        }
    }

    // The catalogue and the router must agree: everything announced is routed, and `is_cli_command`
    // (the `main.rs` sniff) says the same thing for the same words.
    for name in &names {
        assert!(
            cli::is_cli_command(name),
            "'{name}' is announced by `help --json` but `is_cli_command` denies it"
        );
    }
    assert!(!cli::is_cli_command("--serve"), "a flag is never a command");
    assert!(!cli::is_cli_command("bogus"));
}

/// The flag grammar later W10 modules code against. Pinned here because every one of them builds
/// `Invocation`s out of raw tokens through this parser.
#[test]
fn invocation_parsing_rules_are_pinned() {
    let tokens = |raw: &[&str]| -> Vec<String> { raw.iter().map(|token| token.to_string()).collect() };

    // `--source -` is stdin, not "a flag called `-`".
    let stdin = cli::Invocation::from_tokens("eval", &tokens(&["--source", "-"]));
    assert_eq!(stdin.value("source"), Some("-"));
    assert!(
        stdin.positionals.is_empty(),
        "the `-` belongs to --source, not to the positionals"
    );

    // Attached values, repeated values, and the presence-only flags.
    let flags = cli::Invocation::from_tokens(
        "export",
        &tokens(&[
            "--out=a.stp",
            "--part-name",
            "Bracket",
            "--faces",
            "2,7",
            "--faces",
            "9",
            "--json",
            "--mesh",
        ]),
    );
    assert_eq!(flags.value("out"), Some("a.stp"));
    assert_eq!(flags.value("part-name"), Some("Bracket"));
    assert_eq!(flags.values("faces"), ["2,7".to_string(), "9".to_string()]);
    assert_eq!(flags.value("faces"), Some("2,7"), "value() is the first one");
    assert!(flags.has("json"), "a listed boolean flag never eats a token");
    assert!(flags.has("mesh"));
    assert!(!flags.has("nope"));

    // `-h`/`-V` are the same flags as `--help`/`--version`; a negative number stays positional, so
    // `snapshot -1` reaches the command's own integer check.
    let shorts = cli::Invocation::from_tokens("snapshot", &tokens(&["-1", "-V"]));
    assert!(shorts.has("version"), "-V must normalise to 'version'");
    assert_eq!(shorts.positional(0), Some("-1"));
    assert!(cli::Invocation::from_tokens("eval", &tokens(&["-h"])).has("help"));

    // `--` ends option parsing; `--pretty` decides the wire form unless `--compact` is present.
    let after = cli::Invocation::from_tokens("script", &tokens(&["--", "--json", "-x"]));
    assert!(after.flags.is_empty(), "nothing after `--` is a flag");
    assert_eq!(after.positionals, ["--json".to_string(), "-x".to_string()]);
    assert!(cli::Invocation::from_tokens("version", &tokens(&["--pretty"])).pretty);
    assert!(
        !cli::Invocation::from_tokens("version", &tokens(&["--pretty", "--compact"])).pretty,
        "--compact wins, so the AI-facing form is never silently prettified"
    );
}

#[test]
fn version_reports_binary_and_schema_version() {
    let run = invoke(&["version"]);
    assert_eq!(run.code, 0, "version must succeed; stderr={}", run.stderr);
    let data = run.json()["data"].clone();
    assert_eq!(data["name"], Value::String("aether-app".to_string()));
    assert_eq!(
        data["version"],
        Value::String(env!("CARGO_PKG_VERSION").to_string()),
        "the reported version must be the version this binary was built from"
    );
    assert_eq!(data["schema_version"], Value::String(cli::SCHEMA_VERSION.to_string()));
}

// ---------------------------------------------------------------------------
// 2. the kernel passthrough
// ---------------------------------------------------------------------------

#[test]
fn health_reports_the_kernel_response_verbatim() {
    let run = invoke(&["health", "--json"]);
    assert_eq!(run.code, 0, "health must succeed; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["command"], Value::String("health".to_string()));
    assert_eq!(envelope["status"], Value::from(200u16));
    assert_eq!(
        envelope["data"]["status"],
        Value::String("ok".to_string()),
        "data must be the kernel's GET /api/health payload, unchanged"
    );
    assert!(
        envelope["data"]["kernel"].is_string(),
        "the kernel names itself in the health payload; got {}",
        envelope["data"]
    );

    // The same call through the kernel's own entry point, for the passthrough claim.
    let backend = LiveAppBackend::new();
    let (status, _content_type, body) = backend.dispatch_http("GET", "/api/health", b"");
    assert_eq!(status, 200);
    let kernel_payload: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        envelope["data"], kernel_payload,
        "the CLI must not rewrite the kernel's health payload"
    );
}

#[test]
fn eval_returns_the_kernel_snapshots() {
    let run = invoke(&["eval", "--source", TWO_STEP_SOURCE]);
    assert_eq!(
        run.code,
        0,
        "a valid program must evaluate; stdout={:?} stderr={}",
        run.text(),
        run.stderr
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["command"], Value::String("eval".to_string()));
    assert_eq!(envelope["status"], Value::from(200u16));
    assert!(
        envelope["view"].is_null(),
        "`eval` is the raw kernel answer, not a projection: {}",
        envelope["view"]
    );

    let data = &envelope["data"];
    let snapshots = data["snapshots"]
        .as_array()
        .unwrap_or_else(|| panic!("eval must carry data.snapshots[]; got {data}"));
    assert_eq!(
        snapshots.len(),
        2,
        "the two-stage pipeline yields two constructive snapshots; got {snapshots:?}"
    );
    assert_eq!(snapshots[0]["step_index"], Value::from(0u8));
    assert_eq!(snapshots[1]["step_index"], Value::from(1u8));
    assert_eq!(
        data["mesh_included"],
        Value::Bool(false),
        "`eval` omits the mesh by default (§5.4) — `snapshot` streams the binary"
    );
    assert!(
        snapshots[0]["main_solid_mesh"]["positions"]
            .as_array()
            .is_none_or(|positions| positions.is_empty()),
        "with include_mesh=false the tessellation arrays are stripped"
    );
    assert!(
        data["parameters"].is_array(),
        "the kernel's parameter list travels with the snapshots"
    );

    // `eval` is idempotent (§7.1 rule 4): the same source answers the same step count.
    let again = invoke(&["eval", "--source", TWO_STEP_SOURCE]);
    assert_eq!(again.code, 0);
    assert_eq!(again.json()["data"]["snapshots"].as_array().map(Vec::len), Some(2));
}

// ---------------------------------------------------------------------------
// 3. honest failures (usage / refusal / unknown)
// ---------------------------------------------------------------------------

#[test]
fn missing_source_file_is_a_usage_error() {
    let missing = std::env::temp_dir().join("aether-w10-does-not-exist.aether");
    let missing = missing.to_string_lossy().into_owned();
    let run = invoke(&["eval", "--file", &missing]);
    assert_eq!(run.code, 2, "a missing --file is a usage error (§5.3)");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["command"], Value::String("eval".to_string()));
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let reason = envelope["error"]["reason"]
        .as_str()
        .unwrap_or_else(|| panic!("a failure must explain itself: {envelope}"));
    assert!(
        reason.contains("--file"),
        "the reason must name the argument that was wrong; got {reason:?}"
    );

    // No source at all, and two mutually exclusive sources, are usage errors too.
    let none = invoke(&["eval"]);
    assert_eq!(none.code, 2);
    assert_eq!(none.json()["error"]["kind"], Value::String("usage".to_string()));

    let both = invoke(&["eval", "--source", ONE_STEP_SOURCE, "--file", &missing]);
    assert_eq!(both.code, 2, "--file + --source is never resolved by preference");
    assert_eq!(both.json()["error"]["kind"], Value::String("usage".to_string()));
}

#[test]
fn syntax_error_is_refused_with_the_kernel_sentence_verbatim() {
    let run = invoke(&["eval", "--source", BROKEN_SOURCE]);
    assert_eq!(
        run.code,
        3,
        "a kernel refusal exits 3, never 0; stdout={:?}",
        run.text()
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["status"], Value::from(422u16));
    assert_eq!(envelope["error"]["kind"], Value::String("refused".to_string()));
    assert_eq!(
        envelope["error"]["detail"],
        Value::String("stale_state_cleared=true".to_string()),
        "the 422 clears the stale workspace, and the CLI must say so"
    );

    // Ground truth: the very same program through the kernel's own HTTP entry point.
    let backend = LiveAppBackend::new();
    let body = serde_json::to_vec(&serde_json::json!({
        "source_code": BROKEN_SOURCE,
        "include_mesh": false,
    }))
    .unwrap();
    let (status, _content_type, kernel_body) = backend.dispatch_http("POST", "/api/evaluate", &body);
    assert_eq!(status, 422, "the fixture must be a real kernel refusal");
    let kernel_json: Value = serde_json::from_slice(&kernel_body).unwrap();
    let kernel_sentence = kernel_json["error"]
        .as_str()
        .unwrap_or_else(|| panic!("the 422 body must carry the kernel's sentence: {kernel_json}"));

    let reason = envelope["error"]["reason"].as_str().unwrap();
    assert_eq!(
        reason, kernel_sentence,
        "error.reason must be the kernel's sentence byte for byte — no re-wording, no prefix of our own"
    );
    assert!(
        reason.starts_with("Evaluation failed: "),
        "the kernel's own framing must survive; got {reason:?}"
    );
    assert!(
        reason.len() > "Evaluation failed: ".len(),
        "an empty diagnosis would make the refusal uncorrectable; got {reason:?}"
    );
    assert_eq!(
        envelope["data"], kernel_json,
        "the refusal keeps the kernel's full body in data instead of hiding it"
    );
}

#[test]
fn unknown_command_is_a_usage_error() {
    let run = invoke(&["bogus"]);
    assert_eq!(run.code, 2);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let reason = envelope["error"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("bogus"),
        "the reason must name the unknown command; got {reason:?}"
    );
    assert!(
        reason.contains("eval"),
        "the reason must list the commands that do exist; got {reason:?}"
    );

    // `help <unknown>` is a usage error as well, and `--pretty` shares the same envelope.
    let help = invoke(&["help", "bogus", "--pretty"]);
    assert_eq!(help.code, 2);
    assert_eq!(help.json()["error"]["kind"], Value::String("usage".to_string()));

    // No command word at all is the same class of error, not a crash.
    let empty = invoke(&[]);
    assert_eq!(empty.code, 2);
    assert_eq!(empty.json()["error"]["kind"], Value::String("usage".to_string()));
}

// ---------------------------------------------------------------------------
// 4. output discipline
// ---------------------------------------------------------------------------

#[test]
fn stdout_carries_exactly_one_json_document() {
    let run = invoke(&["health"]);
    assert_eq!(run.code, 0);

    // Exactly one document, with nothing before or after it: a `StreamDeserializer` answers the
    // second value (if any) as an error, and the byte offset must land on the final byte.
    let mut stream = serde_json::Deserializer::from_slice(&run.stdout).into_iter::<Value>();
    let first = stream.next();
    assert!(
        matches!(first, Some(Ok(_))),
        "stdout must start with JSON; got {:?}",
        run.text()
    );
    assert!(
        stream.next().is_none(),
        "stdout must hold exactly one JSON document; got {:?}",
        run.text()
    );
    assert_eq!(
        stream.byte_offset(),
        run.stdout.len(),
        "no bytes may follow the document (no banner, no trailing newline); got {:?}",
        run.text()
    );
    assert_eq!(run.stdout.first(), Some(&b'{'), "got {:?}", run.text());
    assert_eq!(run.stdout.last(), Some(&b'}'), "got {:?}", run.text());
    // The envelope's documented field order (§5.1) is part of what an AI reads first.
    let head = format!(
        "{{\"ok\":true,\"schema_version\":\"{}\",\"command\":\"health\",\"status\":200,\"data\":",
        cli::SCHEMA_VERSION
    );
    assert!(
        run.text().starts_with(&head),
        "the success envelope must open with {head:?}; got {:?}",
        run.text()
    );

    // The bare `help` human text is the documented exception; it must not pretend to be JSON.
    let human = invoke(&["help"]);
    assert_eq!(human.code, 0);
    assert!(
        serde_json::from_slice::<Value>(&human.stdout).is_err(),
        "`help` is human text by contract — it only becomes JSON with --json"
    );
    assert!(
        human.text().contains("aether-app"),
        "the human help must actually describe the binary; got {:?}",
        human.text()
    );
    assert!(
        human.text().contains("eval") && human.text().contains("snapshot"),
        "the human help must list the commands; got {:?}",
        human.text()
    );
}

#[test]
fn pretty_indents_and_compact_does_not() {
    let pretty = invoke(&["version", "--pretty"]);
    assert_eq!(pretty.code, 0);
    let pretty_text = pretty.text();
    assert!(
        pretty_text.contains('\n'),
        "--pretty must write more than one line; got {pretty_text:?}"
    );
    assert!(
        pretty_text.contains("\n  \""),
        "--pretty must indent the object; got {pretty_text:?}"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&pretty.stdout).unwrap(),
        pretty.json(),
        "--pretty still has to be one parseable JSON document"
    );

    let compact = invoke(&["version", "--compact"]);
    assert_eq!(compact.code, 0);
    assert!(
        !compact.stdout.contains(&b'\n'),
        "--compact must be a single line; got {:?}",
        compact.text()
    );
    // A key-order-insensitive equality: `Value` re-serialises through serde_json's sorted map, so the
    // wire order is checked separately (and deliberately, since the envelope order is part of the
    // contract an AI reads).
    assert_eq!(
        compact.json(),
        pretty.json(),
        "--pretty and --compact must carry the same document"
    );
    assert!(
        compact
            .text()
            .starts_with(&format!("{{\"ok\":true,\"schema_version\":\"{}\"", cli::SCHEMA_VERSION)),
        "--compact is the default wire form and keeps the documented field order; got {:?}",
        compact.text()
    );
    // `--compact` wins when both are given, so the AI-facing form is never silently prettified.
    let both = invoke(&["version", "--pretty", "--compact"]);
    assert!(!both.stdout.contains(&b'\n'), "got {:?}", both.text());
}

// ---------------------------------------------------------------------------
// 5. binary delivery (`snapshot`)
// ---------------------------------------------------------------------------

#[test]
fn snapshot_writes_the_binary_atomically_and_reports_sha256() {
    let directory = std::env::temp_dir().join(format!("aether-w10-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let target = directory.join("step-1.mesh");
    let target_text = target.to_string_lossy().into_owned();

    // A fresh process has no evaluated workspace, so `snapshot <n>` alone is the kernel's own 404
    // refusal (exit 3) — the CLI never pretends a step exists.
    let cold = invoke(&["snapshot", "0", "--out", &target_text]);
    assert_eq!(
        cold.code,
        3,
        "an unevaluated workspace must be the kernel's 404 refusal; stdout={:?}",
        cold.text()
    );
    assert_eq!(cold.json()["error"]["kind"], Value::String("refused".to_string()));
    assert!(
        !target.exists(),
        "a refused snapshot must not create the destination file"
    );

    // Phase 1 is one backend per process, so the program is evaluated by the same command.
    let warm = invoke(&["snapshot", "1", "--source", TWO_STEP_SOURCE, "--out", &target_text]);
    assert_eq!(
        warm.code,
        0,
        "snapshot 1 of a two-step program must exist; stdout={:?} stderr={}",
        warm.text(),
        warm.stderr
    );
    let envelope = warm.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["data"]["step"], Value::from(1u8));
    assert_eq!(
        envelope["data"]["out"],
        Value::String(target_text.clone()),
        "the report must name the file it wrote"
    );

    let written = std::fs::read(&target).expect("the snapshot bytes must be on disk");
    assert!(!written.is_empty(), "a real mesh packet is never empty");
    assert!(written.len() >= 64, "the packet carries the 64-byte AETH header");
    assert_eq!(
        u32::from_le_bytes(written[0..4].try_into().unwrap()),
        0x4145_5448,
        "the packet must start with the kernel's AETH magic (0x41455448, written as a native \
         little-endian u32, so the first bytes on disk read 'HTEA')"
    );
    assert_eq!(
        envelope["data"]["bytes"],
        Value::from(written.len() as u64),
        "the reported byte count must be the bytes on disk"
    );
    assert_eq!(
        envelope["data"]["sha256"].as_str(),
        Some(cli::sha256_hex(&written).as_str()),
        "the reported digest must be the digest of the bytes on disk"
    );

    // Atomic write: the temporary file is gone, and nothing else was left behind.
    let leftovers: Vec<String> = std::fs::read_dir(&directory)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "write_atomic must clean up its temporary file; leftovers={leftovers:?}"
    );

    // Re-running over an existing destination replaces it atomically instead of failing.
    let again = invoke(&["snapshot", "0", "--source", ONE_STEP_SOURCE, "--out", &target_text]);
    assert_eq!(again.code, 0, "an existing destination is replaced");
    assert_eq!(
        again.json()["data"]["sha256"].as_str(),
        Some(cli::sha256_hex(&std::fs::read(&target).unwrap()).as_str())
    );

    std::fs::remove_dir_all(&directory).ok();
}
