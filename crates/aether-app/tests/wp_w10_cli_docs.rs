//! W10.7 — C8: `docs/CLI.md` must describe the CLI the binary actually ships.
//!
//! `docs/CLI_PLAN.md` §6 defines C8 as "脚本比对 `--help --json` 与 `docs/CLI.md` 的命令/参数表 → 0 差异".
//! This suite is that check, and it is deliberately built so that **the document is the defendant**:
//!
//! * the command list, `usage` strings and exit-code table are read from the shipped code
//!   (`cli::commands()`, `cli::outcome_exit_code`) and from the real process exit codes of the real
//!   executable — never from a second hand-written list;
//! * a command that exists in `cli::commands()` but not in the table fails
//!   (`every_command_appears_in_the_table`);
//! * a command name the document mentions but the binary does not implement fails
//!   (`the_document_mentions_no_ghost_command`) — which is why the unimplemented `script` mode is
//!   described in `docs/CLI.md` §7 without ever being spelled as a command invocation;
//! * the parity numbers quoted in the document are compared against `docs/cli_parity.json` itself
//!   (`parity_summary_matches_the_matrix`), so growing the matrix forces a documentation update
//!   instead of silently making the prose stale.
//!
//! Nothing here asserts that the *code* is right. When a mismatch is found the only legal repair is
//! `docs/CLI.md` (the code and the plan are owned elsewhere); that is recorded in the test names and
//! in the failure messages.

use std::path::{Path, PathBuf};
use std::process::Command;

use aether_app::cli::{self, CliOutcome};

/// `docs/CLI.md`, resolved from this crate's manifest directory so the suite works from any cwd and
/// in CI (`CARGO_MANIFEST_DIR` is `crates/aether-app`).
fn docs_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("docs")
}

fn cli_doc() -> String {
    let path = docs_dir().join("CLI.md");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// The document with Markdown's table escaping undone, so a `usage` string copied into a table cell
/// (where `|` must be written `\|`) compares equal to the string the binary publishes.
fn unescaped(text: &str) -> String {
    text.replace("\\|", "|")
}

// ---------------------------------------------------------------------------
// 1. command coverage
// ---------------------------------------------------------------------------

#[test]
fn every_command_appears_in_the_table() {
    let doc = cli_doc();
    let mut missing: Vec<&str> = Vec::new();

    for spec in cli::commands() {
        // The canonical row shape: the command name in a code span as the table's first column.
        // This is stricter than "the name appears somewhere": a name that only shows up in prose
        // does not tell a reader its phase, flags or usage.
        let row = format!("| `{}` |", spec.name);
        let occurrences = doc.matches(&row).count();
        if occurrences != 1 {
            missing.push(spec.name);
        }
    }

    assert!(
        missing.is_empty(),
        "docs/CLI.md must carry exactly one `| `<name>` |` table row per command from cli::commands(); \
         missing or duplicated: {missing:?}"
    );

    // The document also states the command count in its header ("命令 **N** 条"). That sentence is the
    // one place a reader learns how big the surface is, and it is exactly what goes stale when a
    // command is added (W10.5's `script` did) — so it is bound to the catalogue here.
    let marker = "命令 **";
    let start = doc
        .find(marker)
        .unwrap_or_else(|| panic!("docs/CLI.md must state its command count as `命令 **N** 条`"))
        + marker.len();
    let rest = &doc[start..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let documented = digits
        .parse::<usize>()
        .unwrap_or_else(|error| panic!("cannot read the command count after `命令 **`: {error}"));
    assert!(
        rest[digits.len()..].starts_with("** 条"),
        "the command count must be written as `命令 **N** 条`; found `命令 **{rest}`"
    );
    assert_eq!(
        documented,
        cli::commands().len(),
        "docs/CLI.md says `命令 **{documented}** 条` but cli::commands() has {} entries: update the \
         header, the table and the section that describes the new/removed command",
        cli::commands().len()
    );
}

// ---------------------------------------------------------------------------
// 2. usage strings, verbatim and unique
// ---------------------------------------------------------------------------

#[test]
fn usage_strings_match_the_binary_verbatim_once_each() {
    let doc = unescaped(&cli_doc());
    let mut problems: Vec<String> = Vec::new();

    for spec in cli::commands() {
        let occurrences = doc.matches(spec.usage).count();
        if occurrences != 1 {
            problems.push(format!(
                "{}: usage appears {occurrences} time(s) in docs/CLI.md",
                spec.name
            ));
        }
    }

    assert!(
        problems.is_empty(),
        "every `help --json` usage string must appear exactly once in docs/CLI.md (copy it, do not paraphrase): \
         {problems:#?}"
    );
}

// ---------------------------------------------------------------------------
// 3. exit codes: the table, `OutKind`, and the real process
// ---------------------------------------------------------------------------

/// The documents' exit-code table as `kind -> code`, parsed from the rows the table publishes
/// (`| `0` | `ok` | …`), so the mapping is read from the prose instead of being restated here.
fn documented_exit_codes(doc: &str) -> std::collections::BTreeMap<String, i32> {
    let mut codes = std::collections::BTreeMap::new();
    for line in doc.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("| `") {
            continue;
        }
        let cells: Vec<&str> = trimmed.split('|').map(str::trim).collect();
        // `| `0` | `ok` | …` splits into ["", "`0`", "`ok`", …]; anything else is not an exit row.
        let (Some(code_cell), Some(kind_cell)) = (cells.get(1), cells.get(2)) else {
            continue;
        };
        let (Some(code_text), Some(kind_text)) = (code_cell.strip_prefix('`'), kind_cell.strip_prefix('`')) else {
            continue;
        };
        let (Some(code_text), Some(kind)) = (code_text.strip_suffix('`'), kind_text.strip_suffix('`')) else {
            continue;
        };
        if let Ok(code) = code_text.parse::<i32>() {
            codes.insert(kind.to_string(), code);
        }
    }
    codes
}

/// One run of the **shipped executable** (not `run_with_io`): the exit code asserted here is the
/// code a shell sees, which is what `docs/CLI.md` §4 promises.
struct ProcessRun {
    code: i32,
    stdout: String,
}

impl ProcessRun {
    fn envelope(&self) -> serde_json::Value {
        serde_json::from_str(&self.stdout).unwrap_or_else(|error| {
            panic!(
                "stdout must be exactly one JSON document ({error}); got {:?}",
                self.stdout
            )
        })
    }

    /// The `error.kind` the envelope reports, or `"ok"` for a successful run — the same vocabulary
    /// the exit-code table's middle column uses.
    fn kind(&self) -> String {
        let envelope = self.envelope();
        if envelope["ok"].as_bool() == Some(true) {
            return "ok".to_string();
        }
        envelope["error"]["kind"]
            .as_str()
            .unwrap_or_else(|| panic!("a failure envelope must carry error.kind; got {envelope}"))
            .to_string()
    }
}

fn run_exe(args: &[&str]) -> ProcessRun {
    let output = Command::new(env!("CARGO_BIN_EXE_aether-app"))
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("cannot run the built aether-app binary: {error}"));
    ProcessRun {
        // `std::process::exit` codes are what the OS reports; on Windows a code above 255 still
        // round-trips through `ExitStatus::code`, and every documented code is small.
        code: output
            .status
            .code()
            .unwrap_or_else(|| panic!("the process was terminated by a signal")),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
    }
}

/// A scratch directory under the OS temp dir that removes itself; the name carries pid + nanos so
/// concurrently running suites never collide.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("aether_w10_cli_docs_{tag}_{}_{nanos}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn exit_codes_in_the_table_match_out_kind_and_the_real_process() {
    let doc = cli_doc();
    let codes = documented_exit_codes(&doc);

    // (a) the table must publish all five classes, with the documented `error.kind` spelling.
    for (kind, expected) in [("ok", 0), ("usage", 2), ("refused", 3), ("kernel", 4), ("io", 5)] {
        assert_eq!(
            codes.get(kind).copied(),
            Some(expected),
            "docs/CLI.md §4 must publish `| `{expected}` | `{kind}` |`; parsed table: {codes:?}"
        );
    }

    // (b) `OutKind::exit_code()` — reached through the public helper — must produce exactly those
    // numbers, so the table can never drift from the enum it documents.
    assert_eq!(
        cli::outcome_exit_code(&CliOutcome::ok(serde_json::Value::Null)),
        codes["ok"]
    );
    assert_eq!(cli::outcome_exit_code(&CliOutcome::usage("x")), codes["usage"]);
    assert_eq!(
        cli::outcome_exit_code(&CliOutcome::refused(422, "x", None)),
        codes["refused"]
    );
    assert_eq!(cli::outcome_exit_code(&CliOutcome::kernel("x")), codes["kernel"]);
    assert_eq!(cli::outcome_exit_code(&CliOutcome::io("x")), codes["io"]);

    // (c) the real executable must land on the documented code for each class. Every case below is
    // a documented trigger from the table's "触发条件" column. The `kernel` case uses `export dxf`,
    // which docs/CLI.md §8.3 records as the one export channel the kernel never fills (no
    // sheet-metal thickness/bend attributes → 501): if that channel ever starts producing bytes, this
    // assertion and §8.3 both have to be rewritten, and this is where the stale copy is caught.
    let scratch = Scratch::new("exit");
    let box_source = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);";
    let missing_parent = scratch.0.join("missing").join("part.stp");
    let missing_parent_arg = missing_parent.to_string_lossy().into_owned();
    let dxf_out = scratch.0.join("flat.dxf");
    let dxf_out_arg = dxf_out.to_string_lossy().into_owned();

    let cases = [
        ("ok", vec!["health"]),
        ("usage", vec!["definitely-not-a-command"]),
        ("refused", vec!["eval", "--source", "let a = "]),
        (
            "kernel",
            vec!["export", "dxf", "--source", box_source, "--out", dxf_out_arg.as_str()],
        ),
        (
            "io",
            vec![
                "export",
                "stp",
                "--source",
                box_source,
                "--out",
                missing_parent_arg.as_str(),
            ],
        ),
    ];

    for (expected_kind, args) in cases {
        let run = run_exe(&args);
        let observed_kind = run.kind();
        assert_eq!(
            observed_kind,
            expected_kind,
            "`aether-app {}` must fail as `{expected_kind}`, otherwise the exit-code row it is meant to \
             document describes something else; envelope: {}",
            args.join(" "),
            run.stdout
        );
        assert_eq!(
            run.code,
            codes[expected_kind],
            "`aether-app {}` reported `error.kind:{observed_kind}` and must therefore exit {} \
             (docs/CLI.md §4), got {}",
            args.join(" "),
            codes[expected_kind],
            run.code
        );
    }

    // The refused export must not leave a file behind: the honest failure and the documented
    // `write_atomic` guarantee have to agree (docs/CLI.md §5).
    assert!(
        !missing_parent.exists() && !dxf_out.exists(),
        "a refused/failed --out must not create the destination (docs/CLI.md §5)"
    );
}

// ---------------------------------------------------------------------------
// 4. no ghost commands
// ---------------------------------------------------------------------------

#[test]
fn the_document_mentions_no_ghost_command() {
    let doc = cli_doc();
    let known: Vec<&str> = cli::commands().iter().map(|spec| spec.name).collect();
    let mut ghosts: Vec<String> = Vec::new();

    let bytes = doc.as_bytes();
    let needle = b"aether-app";
    let mut index = 0usize;
    while let Some(found) = find(&bytes[index..], needle) {
        let mut cursor = index + found + needle.len();
        index = cursor;
        // `aether-app.exe` names the same binary, so the word after it is checked too.
        if bytes[cursor..].starts_with(b".exe") {
            cursor += 4;
        }
        // A word is only a command if it starts with an ASCII letter: `aether-app --serve 7878`,
        // `aether-app <command>` and `aether-app` alone are not command invocations.
        let rest = &doc[cursor..];
        let word: String = rest
            .chars()
            .skip_while(|character| character.is_whitespace())
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '-' || *character == '_')
            .collect();
        if word.is_empty() || !word.starts_with(|character: char| character.is_ascii_alphabetic()) {
            continue;
        }
        if !known.contains(&word.as_str()) {
            ghosts.push(word);
        }
    }

    assert!(
        ghosts.is_empty(),
        "docs/CLI.md names command words the binary does not implement: {ghosts:?}. Known commands: {known:?}"
    );
}

/// Byte-level `find` (no extra dependency for one substring search).
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|window| window == needle)
}

// ---------------------------------------------------------------------------
// 5. parity numbers
// ---------------------------------------------------------------------------

#[test]
fn parity_summary_matches_the_matrix() {
    let doc = cli_doc();
    let matrix_path = docs_dir().join("cli_parity.json");
    let matrix_text = std::fs::read_to_string(&matrix_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", matrix_path.display()));
    let matrix: serde_json::Value = serde_json::from_str(&matrix_text)
        .unwrap_or_else(|error| panic!("{} must be JSON ({error})", matrix_path.display()));

    assert!(
        doc.contains("docs/cli_parity.json"),
        "docs/CLI.md must cite docs/cli_parity.json as the machine-readable parity matrix"
    );

    let summary = &matrix["summary"];
    let covered = summary["covered"].as_u64().expect("summary.covered must be a number");
    let not_applicable = summary["not_applicable"]
        .as_u64()
        .expect("summary.not_applicable must be a number");
    let deferred = summary["deferred"].as_u64().expect("summary.deferred must be a number");
    let static_commands = matrix["ui_static_commands"]
        .as_u64()
        .expect("ui_static_commands must be a number");
    let context_commands = matrix["context_commands"]
        .as_u64()
        .expect("context_commands must be a number");

    // The matrix's own arithmetic has to hold before the prose is compared against it.
    let entries = matrix["entries"].as_array().expect("entries must be an array").len() as u64;
    assert_eq!(
        covered + not_applicable + deferred,
        entries,
        "cli_parity.json: covered + not_applicable + deferred must equal entries.len()"
    );
    assert_eq!(
        entries,
        static_commands + context_commands,
        "cli_parity.json: entries.len() must equal ui_static_commands + context_commands (the documented C4 rule)"
    );

    for (label, value) in [
        ("covered", covered),
        ("not_applicable", not_applicable),
        ("deferred", deferred),
    ] {
        let expected = format!("{label} = {value}");
        assert!(
            doc.contains(&expected),
            "docs/CLI.md must state `{expected}` (its copy of docs/cli_parity.json's summary); \
             the matrix now reports: covered={covered}, not_applicable={not_applicable}, deferred={deferred}"
        );
    }

    let split = format!("`ui_static_commands` {static_commands} + `context_commands` {context_commands}");
    assert!(
        doc.contains(&split),
        "docs/CLI.md must explain the counting rule with the matrix's own numbers: {split}"
    );
}
