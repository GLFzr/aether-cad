//! W10.5 — `script` must run several commands in **one** process and share the kernel workspace.
//!
//! Every test drives the shipped entry point `aether_app::cli::run_with_io` with in-memory writers
//! and a real script file on disk, so what is asserted is exactly what a process does:
//!
//! * **one context, one workspace** — `anchors add` followed by `anchors list` in the same file sees
//!   the anchor the first command wrote; two separate processes could not (`D-CLI-4` step 2). This is
//!   the test that justifies the command's existence;
//! * **stop / keep going** — the default stops at the first non-zero exit and reports `failed_at`,
//!   `--keep-going` runs everything and still reports the *first* failure; `stopped_early` is true
//!   only when a failure really left commands unexecuted;
//! * **exit-code propagation** — the process exit code is the first failing command's code (0/2/3/4/5,
//!   §5.3), never a generic 1 and never 0 next to a failed entry;
//! * **honest refuses** — a malformed file, a missing file, a nested `script`, and a command that
//!   would write raw bytes to stdout are usage errors (exit 2) whose `reason` says what was expected;
//! * **envelope identity** — `results[0]` for a scripted `["version"]` is deep-equal to the envelope a
//!   one-shot `aether-app version` writes, which is the only way to prove the report reuses the
//!   standard shape instead of a second one.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use aether_app::cli;

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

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

/// A unique temp directory that removes itself; the name carries nanoseconds so parallel tests never
/// share one.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("aether_w10_script_{tag}_{nanos}"));
        fs::create_dir_all(&path).unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }

    /// Write `body` as `<name>` inside this directory and return the absolute path.
    fn write(&self, name: &str, body: &str) -> String {
        let path = self.0.join(name);
        fs::write(&path, body).unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        path.to_string_lossy().into_owned()
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A program the compiler must reject (`wp_w10_cli_core`'s fixture): the call is never closed.
const BROKEN_SOURCE: &str = "let a = ";

/// One box, spelled with named arguments (positional `box(1, 2, 3)` parses but falls back to the
/// 100/80/50 mm defaults, which would make a volume assertion meaningless).
const BOX_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);";

/// The box's exact volume: 20 × 20 × 10 mm.
const BOX_VOLUME_MM3: f64 = 4000.0;

/// The same block with every convex edge rounded: two constructive steps, so rolling back to step 0
/// is measurable (`step 0 = 4000 mm^3`, the full fillet measures 3839.032404983939 mm^3).
const FILLET_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)
         |> fillet(target = edges(convex), radius = 2.0mm);";

/// `[version, <syntax error>, version]` — the three-command shape the stop/keep-going tests share.
fn stop_and_keep_going_script(dir: &TempDir) -> String {
    let body = json!({
        "commands": [
            ["version"],
            ["eval", "--source", BROKEN_SOURCE],
            ["version"],
        ]
    });
    dir.write("stop.json", &body.to_string())
}

// ---------------------------------------------------------------------------
// 1. the reason the command exists: one context, one workspace
// ---------------------------------------------------------------------------

#[test]
fn one_process_shares_the_kernel_workspace_between_commands() {
    let dir = TempDir::new("shared");
    let body = json!({
        "commands": [
            [
                "anchors", "add",
                "--id", "@W10ScriptAnchor_01",
                "--feature", "box",
                "--faces", "2,7",
                "--normal", "0,0,1",
                "--note", "written by command #1, read by command #2",
            ],
            ["anchors", "list"],
        ]
    });
    let path = dir.write("shared.json", &body.to_string());

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 0, "both commands must succeed; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["command"], Value::String("script".to_string()));

    let data = &envelope["data"];
    assert_eq!(data["script"], Value::String("shared.json".to_string()));
    assert_eq!(data["executed"], Value::from(2u32));
    assert_eq!(data["failed_at"], Value::Null);
    assert_eq!(data["stopped_early"], Value::Bool(false));

    let results = data["results"].as_array().expect("results must be an array");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["ok"], Value::Bool(true));
    assert_eq!(results[0]["command"], Value::String("anchors".to_string()));
    assert_eq!(
        results[0]["status"],
        Value::from(201u32),
        "POST /api/anchors answers 201"
    );
    assert_eq!(results[1]["ok"], Value::Bool(true));

    // The proof of a shared workspace: the *second* command's payload carries the anchor the first
    // one registered. Two processes would leave this list empty, because each would build its own
    // backend (`McpWorkspaceState::spatial_anchors` lives in that backend).
    assert_eq!(
        results[1]["data"]["anchor_count"],
        Value::from(1u32),
        "anchors list must see the anchor command #0 added; results={results:?}"
    );
    assert_eq!(
        results[1]["data"]["anchors"][0]["anchor_id"],
        Value::String("@W10ScriptAnchor_01".to_string())
    );
}

// ---------------------------------------------------------------------------
// 2./3. stop at the first failure, or keep going
// ---------------------------------------------------------------------------

#[test]
fn the_default_stops_at_the_first_failure() {
    let dir = TempDir::new("stop");
    let path = stop_and_keep_going_script(&dir);

    let run = invoke(&["script", &path]);
    // `eval --source "let a = "` is a real kernel 422 (§5.3: kernel refusal → exit 3).
    assert_eq!(
        run.code,
        3,
        "the failing command's code is the process code; stdout={:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false), "a failed script is not `ok`");
    assert_eq!(envelope["error"]["kind"], Value::String("refused".to_string()));

    let data = &envelope["data"];
    assert_eq!(data["executed"], Value::from(2u32), "command #2 must not run");
    assert_eq!(data["failed_at"], Value::from(1u32));
    assert_eq!(data["stopped_early"], Value::Bool(true));
    let results = data["results"].as_array().expect("results must be an array");
    assert_eq!(results.len(), 2, "only the executed commands are reported");
    assert_eq!(results[0]["ok"], Value::Bool(true));
    assert_eq!(results[1]["ok"], Value::Bool(false));
    assert_eq!(results[1]["command"], Value::String("eval".to_string()));

    // The kernel's own sentence survives the wrapper (D-CLI-6: never re-worded away).
    let reason = envelope["error"]["reason"].as_str().expect("reason must be a string");
    assert!(
        reason.contains("command #1"),
        "reason must say which command failed: {reason}"
    );
    let nested = results[1]["error"]["reason"]
        .as_str()
        .expect("the nested envelope carries the kernel sentence");
    assert!(
        reason.contains(nested),
        "the script reason must embed the command's own sentence verbatim: reason={reason:?} nested={nested:?}"
    );
}

#[test]
fn keep_going_runs_every_command_and_still_reports_the_first_failure() {
    let dir = TempDir::new("keepgoing");
    let path = stop_and_keep_going_script(&dir);

    let run = invoke(&["script", &path, "--keep-going"]);
    assert_eq!(run.code, 3, "--keep-going changes what runs, not the exit class");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));

    let data = &envelope["data"];
    assert_eq!(data["executed"], Value::from(3u32));
    assert_eq!(data["failed_at"], Value::from(1u32), "the FIRST failure index");
    assert_eq!(data["stopped_early"], Value::Bool(false), "nothing was left unexecuted");
    let results = data["results"].as_array().expect("results must be an array");
    assert_eq!(results.len(), 3);
    assert_eq!(
        results[2]["ok"],
        Value::Bool(true),
        "the command after the failure still ran"
    );
}

#[test]
fn a_failure_on_the_last_command_stops_nothing() {
    let dir = TempDir::new("lastfail");
    let path = dir.write(
        "last.json",
        &json!({"commands": [["version"], ["eval", "--source", BROKEN_SOURCE]]}).to_string(),
    );

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 3);
    let envelope = run.json();
    let data = &envelope["data"];
    assert_eq!(data["executed"], Value::from(2u32));
    assert_eq!(data["failed_at"], Value::from(1u32));
    // The definition, stated as an assertion: the list ended, so nothing was skipped.
    assert_eq!(data["stopped_early"], Value::Bool(false));
}

// ---------------------------------------------------------------------------
// 4. exit-code propagation
// ---------------------------------------------------------------------------

#[test]
fn a_usage_failure_in_the_first_command_becomes_exit_2() {
    let dir = TempDir::new("usagefirst");
    let path = dir.write(
        "usage.json",
        &json!({"commands": [["no-such-command-w10"], ["version"]]}).to_string(),
    );

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 2, "a usage error stays exit 2 through the wrapper");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["status"], Value::from(400u32));
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let data = &envelope["data"];
    assert_eq!(data["executed"], Value::from(1u32));
    assert_eq!(data["failed_at"], Value::from(0u32));
    assert_eq!(data["stopped_early"], Value::Bool(true));
    assert_eq!(
        data["results"][0]["error"]["kind"],
        Value::String("usage".to_string()),
        "the nested envelope keeps its own kind"
    );
}

// ---------------------------------------------------------------------------
// 5./6. the file itself can be wrong
// ---------------------------------------------------------------------------

#[test]
fn a_malformed_script_file_names_the_expected_shape() {
    let dir = TempDir::new("badjson");
    let path = dir.write("bad.json", "{ this is not json ");

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 2, "a bad script file is a usage error, not a kernel fault");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let reason = envelope["error"]["reason"].as_str().expect("reason must be a string");
    assert!(
        reason.contains("is not valid JSON"),
        "reason must say what is wrong: {reason}"
    );
    assert!(
        reason.contains("commands") && reason.contains("argv"),
        "reason must state the expected shapes: {reason}"
    );
}

#[test]
fn a_missing_script_file_is_a_usage_error() {
    let dir = TempDir::new("missing");
    let path = dir.path().join("does-not-exist.json").to_string_lossy().into_owned();

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 2, "§5.3 lists a non-existent file under usage");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let reason = envelope["error"]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("cannot read the script file"),
        "reason must name the file it could not read: {reason}"
    );
}

#[test]
fn a_json_document_of_the_wrong_shape_is_a_usage_error() {
    let dir = TempDir::new("shape");
    let path = dir.write("shape.json", &json!({"steps": 3}).to_string());

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 2);
    let envelope = run.json();
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let reason = envelope["error"]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("no `commands` array") && reason.contains("steps"),
        "reason must name the missing key and the keys the file did have: {reason}"
    );
}

// ---------------------------------------------------------------------------
// 7. no recursion
// ---------------------------------------------------------------------------

#[test]
fn a_nested_script_entry_is_a_usage_error_and_never_recurses() {
    let dir = TempDir::new("recursion");
    // The file points at itself: if the guard were missing this call would never return.
    let path = dir.write("self.json", &json!({"commands": [["script", "self.json"]]}).to_string());

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 2, "recursion is refused as a usage error");
    let envelope = run.json();
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let data = &envelope["data"];
    assert_eq!(data["executed"], Value::from(1u32));
    assert_eq!(data["failed_at"], Value::from(0u32));
    let reason = data["results"][0]["error"]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("recursion"),
        "the entry's reason must name the recursion ban: {reason}"
    );
}

// ---------------------------------------------------------------------------
// 8. the empty script
// ---------------------------------------------------------------------------

#[test]
fn an_empty_command_list_succeeds_with_zero_executed() {
    let dir = TempDir::new("empty");
    let path = dir.write("empty.json", &json!({"commands": []}).to_string());

    let run = invoke(&["script", &path, "--pretty"]);
    assert_eq!(run.code, 0);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    let data = &envelope["data"];
    assert_eq!(data["executed"], Value::from(0u32));
    assert_eq!(data["failed_at"], Value::Null);
    assert_eq!(data["stopped_early"], Value::Bool(false));
    assert_eq!(data["results"], Value::Array(Vec::new()));
}

// ---------------------------------------------------------------------------
// 9. the envelope is the standard one, not a second shape
// ---------------------------------------------------------------------------

#[test]
fn a_scripted_envelope_is_deep_equal_to_the_one_shot_envelope() {
    let dir = TempDir::new("identity");
    let path = dir.write("one.json", &json!([["version"]]).to_string());

    let scripted = invoke(&["script", &path]);
    assert_eq!(scripted.code, 0);
    let one_shot = invoke(&["version"]);
    assert_eq!(one_shot.code, 0);

    let script_envelope = scripted.json();
    let direct = one_shot.json();
    assert_eq!(
        script_envelope["data"]["results"][0], direct,
        "a scripted command must produce the same envelope a one-shot call writes"
    );
}

// ---------------------------------------------------------------------------
// 10. the other accepted shapes, and the number-token rule
// ---------------------------------------------------------------------------

#[test]
fn object_items_and_number_tokens_are_accepted() {
    let dir = TempDir::new("objects");
    let path = dir.write(
        "objects.json",
        &json!([
            {"command": "version"},
            // A JSON number is a token: `rollback 0` must reach the command's own step check (and
            // then its documented refusal, exit 3) instead of being refused as a non-integer.
            {"command": "rollback", "args": [0]}
        ])
        .to_string(),
    );

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 3, "the second entry is the kernel's own refusal");
    let envelope = run.json();
    let results = envelope["data"]["results"]
        .as_array()
        .expect("results must be an array");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["ok"], Value::Bool(true));
    assert_eq!(results[0]["command"], Value::String("version".to_string()));
    assert_eq!(
        results[1]["error"]["kind"],
        Value::String("refused".to_string()),
        "`rollback 0` must reach the refusal, not a type complaint: {:?}",
        results[1]
    );
}

// ---------------------------------------------------------------------------
// 11. the raw channel cannot travel inside a JSON report
// ---------------------------------------------------------------------------

#[test]
fn a_raw_stdout_command_is_a_usage_error_inside_the_report() {
    let dir = TempDir::new("raw");
    // Bare `help` writes human text to stdout; a report has no field for raw bytes.
    let path = dir.write("raw.json", &json!([["help"]]).to_string());

    let run = invoke(&["script", &path]);
    assert_eq!(run.code, 2);
    let envelope = run.json();
    let reason = envelope["data"]["results"][0]["error"]["reason"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(
        reason.contains("--json"),
        "the reason must name the machine-readable alternative: {reason}"
    );
}

// ---------------------------------------------------------------------------
// 12. a real modelling program runs end to end inside one script
// ---------------------------------------------------------------------------

#[test]
fn a_modelling_program_can_be_evaluated_and_measured_in_one_script() {
    let dir = TempDir::new("modelling");
    let path = dir.write(
        "model.json",
        &json!({
            "commands": [
                ["eval", "--source", BOX_SOURCE],
                ["mass", "--source", BOX_SOURCE],
            ]
        })
        .to_string(),
    );

    let run = invoke(&["script", &path]);
    assert_eq!(
        run.code,
        0,
        "both commands must succeed; stdout={:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    let envelope = run.json();
    let results = envelope["data"]["results"]
        .as_array()
        .expect("results must be an array");
    assert_eq!(results[0]["ok"], Value::Bool(true));
    assert_eq!(
        results[0]["data"]["snapshots"].as_array().map(Vec::len),
        Some(1),
        "one box is one snapshot: {:?}",
        results[0]["data"]
    );

    // `mass` runs the same program in the *same* workspace and reports the box's own volume.
    assert_eq!(results[1]["ok"], Value::Bool(true), "{:?}", results[1]);
    let volume = results[1]["data"]["volume_mm3"]
        .as_f64()
        .unwrap_or_else(|| panic!("mass must report volume_mm3: {:?}", results[1]["data"]));
    assert!(
        (volume - BOX_VOLUME_MM3).abs() < 1.0e-6,
        "20x20x10 box must be {BOX_VOLUME_MM3} mm3, got {volume}"
    );
}

/// The end-to-end reason `script` exists: a rollback inside one process must change what the **next**
/// command measures. This is the case two separate processes cannot satisfy (each would start from an
/// empty workspace), so it is the strongest evidence that `rollback` truncates the workspace and not
/// just a cursor.
#[test]
fn a_rollback_inside_one_script_changes_what_the_next_command_measures() {
    let dir = TempDir::new("rollback");
    let path = dir.write(
        "rollback.json",
        &json!({
            "commands": [
                ["eval", "--source", FILLET_SOURCE],
                ["rollback", "0"],
                ["mass"],
            ]
        })
        .to_string(),
    );

    let run = invoke(&["script", &path]);
    assert_eq!(
        run.code,
        0,
        "all three commands must succeed; stdout={:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    let envelope = run.json();
    let results = envelope["data"]["results"]
        .as_array()
        .expect("results must be an array");
    assert_eq!(results.len(), 3);
    assert_eq!(results[0]["ok"], Value::Bool(true), "eval: {:?}", results[0]);
    assert_eq!(results[1]["ok"], Value::Bool(true), "rollback: {:?}", results[1]);
    assert_eq!(
        results[1]["data"]["rolled_back"],
        Value::Bool(true),
        "the workspace timeline must really be truncated: {:?}",
        results[1]["data"]
    );
    let volume = results[2]["data"]["volume_mm3"]
        .as_f64()
        .unwrap_or_else(|| panic!("mass must report volume_mm3: {:?}", results[2]["data"]));
    assert!(
        (volume - BOX_VOLUME_MM3).abs() < 1.0e-9,
        "after `rollback 0` the same process must measure step 0's {BOX_VOLUME_MM3} mm3, got {volume}"
    );
}
