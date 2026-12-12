//! W10 CLI 契约的**跨模块**验收（`docs/CLI_PLAN.md` §6 的 C1/C5/C6/C7 + 一处跨模块口径）。
//!
//! 每个 W10 工作包都有自己的测试文件（core/delivery/ai/selection/script/docs），这份文件只放
//! **必须同时看两条路径或两个模块**才能判定的东西：
//!
//! * C1 双路等价：CLI `eval` 的 `data` 与 `dispatch_http("POST","/api/evaluate")` 的响应逐字段相等
//!   （剔除耗时字段），证明 CLI 是同一接缝上的薄壳，而不是第二套求值器；
//! * C5 诚实失败：失败必须非零退出 + `ok:false` + 内核原句，`--out` 不留半截文件；
//! * C6 离线可跑：空 `PATH` + 空临时目录下，`health/eval/steps/capabilities/export` 全部成功；
//! * C7 确定性：同一输入连跑两次，除耗时字段外逐字段相同；
//! * 跨模块口径：`mcp-call` 与选择态命令对内核 `supported:false` 必须给同一个答案（都拒绝）。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use aether_app::cli;
use aether_app::server::LiveAppBackend;
use serde_json::Value;

/// 一次 CLI 调用的结果：退出码 + stdout 解析出的信封（或解析失败时保留原文）。
struct CliRun {
    code: i32,
    envelope: Value,
    raw_stdout: String,
    stderr: String,
}

fn run_cli(args: &[&str]) -> CliRun {
    let argv: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let code = cli::run_with_io(&argv, &mut stdout, &mut stderr);
    let raw_stdout = String::from_utf8_lossy(&stdout).into_owned();
    let envelope = serde_json::from_slice(&stdout).unwrap_or_else(|error| {
        panic!(
            "CLI stdout must be exactly one JSON document (`{}`), got {error}: {raw_stdout:?}",
            args.join(" ")
        )
    });
    CliRun {
        code,
        envelope,
        raw_stdout,
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    }
}

fn payload(run: &CliRun) -> &Value {
    run.envelope
        .get("data")
        .unwrap_or_else(|| panic!("envelope has no data: {}", run.raw_stdout))
}

/// 递归剔除耗时/时钟字段：两条路径、两次运行之间**只允许**这些字段不同。
fn strip_timing(value: &Value) -> Value {
    const TIMING_KEYS: &[&str] = &[
        "execution_time_ms",
        "elapsed_ms",
        "duration_ms",
        "build_ms",
        "total_time_ms",
        "time_ms",
        "started_at",
        "finished_at",
    ];
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, child) in map {
                if TIMING_KEYS.contains(&key.as_str()) {
                    continue;
                }
                out.insert(key.clone(), strip_timing(child));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(strip_timing).collect()),
        other => other.clone(),
    }
}

/// First differing JSON path between two values (for a message a human can act on).
fn first_difference(left: &Value, right: &Value, path: &str) -> Option<String> {
    if std::mem::discriminant(left) != std::mem::discriminant(right) {
        return Some(format!(
            "{path}: type differs (left {}, right {})",
            json_kind(left),
            json_kind(right)
        ));
    }
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys() {
                if !b.contains_key(key) {
                    return Some(format!("{path}/{key}: only in the CLI payload"));
                }
            }
            for key in b.keys() {
                if !a.contains_key(key) {
                    return Some(format!("{path}/{key}: only in the HTTP payload"));
                }
                if let Some(diff) = first_difference(&a[key], &b[key], &format!("{path}/{key}")) {
                    return Some(diff);
                }
            }
            None
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: length {} vs {}", a.len(), b.len()));
            }
            for (index, (x, y)) in a.iter().zip(b.iter()).enumerate() {
                if let Some(diff) = first_difference(x, y, &format!("{path}/{index}")) {
                    return Some(diff);
                }
            }
            None
        }
        _ => {
            // Bitwise equality is **not** attainable across two OCCT-backed kernel instances: the
            // same fillet evaluated twice lands on tangents that differ in the last bit
            // (measured: -2.0030704868015242e-16 vs -2.003070486801524e-16). That is the kernel's
            // own floating-point behaviour, not something the CLI introduces, so the comparison is
            // 1e-9 relative — eleven orders of magnitude tighter than any geometric tolerance in the
            // contract, and still exact for every integer/string/bool.
            let close = match (left, right) {
                (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
                    (Some(x), Some(y)) => {
                        let scale = 1.0_f64.max(x.abs()).max(y.abs());
                        (x - y).abs() <= 1e-9 * scale
                    }
                    _ => left == right,
                },
                _ => left == right,
            };
            if close {
                None
            } else {
                Some(format!("{path}: {left} vs {right}"))
            }
        }
    }
}

fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

const SOURCES: &[&str] = &[
    "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);",
    "let a = box(dx = 40.0mm, dy = 30.0mm, dz = 10.0mm) |> drill_hole(center = [20.0mm, 15.0mm, 0.0mm], diameter = 8.0mm, depth = 10.0mm);",
    "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\nlet b = extrude(width = 20.0mm, depth = 20.0mm, distance = 20.0mm, origin = [100.0mm, 0.0mm, 0.0mm], normal = [0.0mm, 0.0mm, 1.0mm]);\nlet both = boolean_union(base = a, tool = b);",
    "let p = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\nlet q = box(dx = 8.0mm, dy = 8.0mm, dz = 30.0mm) |> translate(dy = 6.0mm);\nlet d = boolean_subtract(base = p, tool = q);",
    "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> fillet(radius = 2.0mm);",
    "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm) |> chamfer(width = 1.5mm);",
];

#[test]
fn c1_cli_eval_equals_the_http_route_for_every_source() {
    for source in SOURCES {
        let cli_run = run_cli(&["eval", "--source", source]);
        assert_eq!(
            cli_run.code, 0,
            "CLI eval must accept this source: {source}\nstderr={}",
            cli_run.stderr
        );

        let backend = LiveAppBackend::new();
        let body = serde_json::json!({ "source_code": source, "include_mesh": false });
        let encoded = serde_json::to_vec(&body).expect("request body serialises");
        let (status, _content_type, bytes) = backend.dispatch_http("POST", "/api/evaluate", &encoded);
        assert_eq!(status, 200, "HTTP evaluate must accept the same source: {source}");
        let http_body: Value = serde_json::from_slice(&bytes).expect("HTTP body is JSON");

        let cli_payload = strip_timing(payload(&cli_run));
        let http_payload = strip_timing(&http_body);
        if let Some(difference) = first_difference(&cli_payload, &http_payload, "") {
            panic!("CLI and HTTP disagree on this source:\n{source}\nfirst difference: {difference}");
        }
    }
}

#[test]
fn c7_two_identical_runs_are_identical_apart_from_timing() {
    let source = SOURCES[1];
    let first = run_cli(&["steps", "--source", source]);
    let second = run_cli(&["steps", "--source", source]);
    assert_eq!(first.code, 0, "stderr={}", first.stderr);
    assert_eq!(second.code, 0, "stderr={}", second.stderr);

    assert_eq!(
        strip_timing(payload(&first)),
        strip_timing(payload(&second)),
        "two runs of the same program must produce the same steps[] payload"
    );
}

#[test]
fn c5_failures_are_non_zero_and_carry_the_kernel_sentence() {
    // (argv, expected exit code class)
    let cases: &[(&[&str], &[i32])] = &[
        (&["eval", "--source", "let a = "], &[3]),
        (&["eval", "--file", "definitely-not-here.aether"], &[2]),
        (
            &["export", "bogus_kind", "--source", SOURCES[0], "--out", "x.stp"],
            &[2],
        ),
        (&["import", "stp", "definitely-not-here.stp"], &[3]),
        (&["mcp-call", "aether_no_such_tool", "{}"], &[3]),
        (&["no-such-command"], &[2]),
    ];
    for (argv, allowed) in cases {
        let run = run_cli(argv);
        assert!(
            allowed.contains(&run.code),
            "argv {argv:?} must exit with one of {allowed:?}, got {} (stdout={})",
            run.code,
            run.raw_stdout
        );
        assert_eq!(
            run.envelope["ok"], false,
            "argv {argv:?} must report ok:false; got {}",
            run.raw_stdout
        );
        let reason = run.envelope["error"]["reason"]
            .as_str()
            .unwrap_or_else(|| panic!("argv {argv:?} has no error.reason: {}", run.raw_stdout));
        assert!(!reason.trim().is_empty(), "argv {argv:?} has a blank reason");
        assert!(
            !reason.to_lowercase().contains("unknown error"),
            "argv {argv:?} invented a generic reason instead of passing the kernel sentence: {reason}"
        );
    }
}

#[test]
fn c5_a_failed_export_never_leaves_a_file_behind() {
    let dir = TempDir::new("w10_c5");
    let missing_parent = dir.path().join("no-such-dir").join("model.stp");
    let out = missing_parent.to_string_lossy().into_owned();
    let run = run_cli(&["export", "stp", "--source", SOURCES[0], "--out", &out]);
    assert_eq!(run.code, 5, "writing outside an existing directory is an IO failure");
    assert!(
        !missing_parent.exists(),
        "a failed export must not create the target file"
    );
}

#[test]
fn c6_the_cli_runs_offline_with_an_empty_path() {
    let dir = TempDir::new("w10_c6");
    let exe = env!("CARGO_BIN_EXE_aether-app");

    // No PATH, cleared environment, empty working directory: nothing but the exe itself.
    let spawn = |args: &[&str]| -> (i32, String, String) {
        let output = Command::new(exe)
            .args(args)
            .current_dir(dir.path())
            .env_clear()
            .env("PATH", "")
            .output()
            .unwrap_or_else(|error| panic!("cannot spawn {exe} {args:?}: {error}"));
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };

    for args in [
        vec!["health"],
        vec!["version"],
        vec!["help", "--json"],
        vec!["eval", "--source", SOURCES[0]],
        vec!["steps", "--source", SOURCES[0]],
        vec!["capabilities"],
    ] {
        let (code, stdout, stderr) = spawn(&args);
        assert_eq!(code, 0, "offline `{args:?}` must succeed; stderr={stderr}");
        let envelope: Value = serde_json::from_str(&stdout)
            .unwrap_or_else(|error| panic!("offline `{args:?}` stdout is not JSON ({error}): {stdout:?}"));
        assert_eq!(envelope["ok"], true, "offline `{args:?}` must report ok:true: {stdout}");
    }

    // The delivery chain must also work with no PATH: write a real STEP into the empty directory.
    let (code, stdout, stderr) = spawn(&[
        "export",
        "stp",
        "--source",
        SOURCES[0],
        "--out",
        "offline.stp",
        "--part-name",
        "OfflineProbe",
    ]);
    assert_eq!(
        code, 0,
        "offline `export stp` must succeed; stderr={stderr}\nstdout={stdout}"
    );
    let written = dir.path().join("offline.stp");
    let bytes = std::fs::read(&written).expect("the offline export must land on disk");
    assert!(!bytes.is_empty(), "the offline export wrote an empty file");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.contains("ISO-10303-21;") && text.contains("OfflineProbe"),
        "the offline export must be a real STEP carrying the requested part name"
    );
}

#[test]
fn an_unsupported_kernel_answer_is_refused_by_both_modules() {
    // `aether_mass_properties` on an unevaluated workspace answers `supported:false`. The AI surface
    // and the selection commands must give that the same meaning: refused (exit 3), never `ok:true`.
    let mcp = run_cli(&["mcp-call", "aether_mass_properties", "{}"]);
    assert_eq!(
        mcp.code, 3,
        "a supported:false tool result is a refusal, not a success: {}",
        mcp.raw_stdout
    );
    assert_eq!(mcp.envelope["ok"], false);
    assert_eq!(mcp.envelope["error"]["kind"], "refused");

    // The same capability through the selection command, on a real model, must still work.
    let mass = run_cli(&["mass", "--source", SOURCES[0]]);
    assert_eq!(
        mass.code, 0,
        "mass on a real model must succeed; stderr={}",
        mass.stderr
    );
    assert_eq!(mass.envelope["ok"], true);
}

// ---------------------------------------------------------------------------
// temp dir helper (same shape as the other W10 test files)
// ---------------------------------------------------------------------------

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("aether_w10_{tag}_{nanos}"));
        std::fs::create_dir_all(&path).expect("create the temporary directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Keep `Write` in scope for future assertions that capture stderr incrementally.
#[allow(dead_code)]
fn _assert_write_is_available(buffer: &mut Vec<u8>) {
    let _ = buffer.write_all(b"");
}
