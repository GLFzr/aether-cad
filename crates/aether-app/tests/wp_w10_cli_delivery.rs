//! W10.2 — the delivery commands (`export` / `import` / `serve`) must deliver real bytes, or fail
//! loudly with the kernel's own reason.
//!
//! Every test drives the *shipped* entry point `aether_app::cli::run_with_io` with in-memory writers,
//! so what is asserted here is exactly what a process writes to stdout/stderr, and:
//!
//! * a successful export writes a real file whose SHA-256 is the one the envelope reports — and that
//!   digest is the **same** one the HTTP channel (`POST /api/evaluate` + `POST /api/export/stp`,
//!   in-process via `LiveAppBackend::dispatch_http`) produces for the same program (`CLI_PLAN` C2);
//! * an unknown kind/format is a usage error (exit 2) *before* the kernel is touched, while a kernel
//!   refusal (bad program, bad payload) exits 3 with the kernel's sentence verbatim and a kernel
//!   fault / unavailable channel exits 4 (`CLI_PLAN` §5.3, C5);
//! * a failed `--out` exits 5 and leaves **nothing** behind — no half-written file, no `.tmp-…`
//!   residue — because a truncated deliverable that later reads as a real artifact is exactly the
//!   silent lie the honesty rules forbid;
//! * `serve` is validated through its self-description and its argument errors only: it blocks
//!   forever, so no test opens a socket.
//!
//! The STEP writer stamps the **real** export instant into `FILE_NAME`
//! (`aether_kernel::step_io::step_export_timestamp`), so byte equality across two exports needs the
//! kernel's documented pin (`AETHER_STEP_TIMESTAMP`). The C2 gate pins it rather than comparing
//! "anything that is probably the same second", which would turn the gate into a coin flip; the CLI
//! itself never sets or fakes that variable.

// Importing third-party STEP is deliberately refused without OCCT (the analytic parser is not
#![cfg(feature = "occt")]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use aether_app::cli;
use aether_app::server::LiveAppBackend;

/// Smallest program the shipped DSL accepts, spelled with explicit named arguments (`box(1, 2, 3)`
/// parses, but `dx/dy/dz` then silently fall back to their 100/80/50 mm defaults).
const BOX_SOURCE: &str = "let base = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm);";

/// The box's exact volume: 20 × 20 × 10 mm.
const BOX_VOLUME_MM3: f64 = 4000.0;

/// A program the compiler must reject (the call is never closed).
const BROKEN_SOURCE: &str = "let a = ";

/// The part name both C2 paths must send, so the two exports differ only in which surface produced
/// them.
const PART_NAME: &str = "W10C2Bracket";

/// The kernel's documented byte-stability pin (`AETHER_STEP_TIMESTAMP`).
const PINNED_STEP_TIMESTAMP: &str = "2026-12-12T00:00:00";

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

/// A unique temp directory that removes itself. The name carries nanoseconds, so tests running in
/// parallel never share a directory; `create_dir_all` makes it exist so `--out` has a real parent.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("aether_w10_delivery_{tag}_{nanos}"));
        fs::create_dir_all(&path).unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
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

    /// `error.reason` of a failure envelope, with a readable panic when the envelope has none.
    fn reason(&self) -> String {
        let envelope = self.json();
        envelope["error"]["reason"]
            .as_str()
            .unwrap_or_else(|| panic!("a failure must explain itself: {envelope}"))
            .to_string()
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

/// Pin the STEP header stamp once per test process (see the module docs). `AETHER_STEP_TIMESTAMP` is
/// the kernel's own documented switch for byte-stable exports; nothing in the CLI sets it.
fn pin_step_timestamp() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| std::env::set_var("AETHER_STEP_TIMESTAMP", PINNED_STEP_TIMESTAMP));
}

/// `path` as the CLI receives it on its own command line.
fn arg_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

// ---------------------------------------------------------------------------
// 1. export writes real bytes
// ---------------------------------------------------------------------------

#[test]
fn export_stp_writes_a_real_file_and_reports_its_own_digest() {
    let dir = TempDir::new("stp");
    let out = dir.join("bracket.stp");
    let out_argument = arg_path(&out);

    let run = invoke(&["export", "stp", "--source", BOX_SOURCE, "--out", &out_argument]);
    assert_eq!(
        run.code,
        0,
        "a valid program must export; stdout={:?} stderr={:?}",
        run.text(),
        run.stderr
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["command"].as_str(), Some("export"));
    assert_eq!(envelope["status"].as_u64(), Some(200));

    let data = &envelope["data"];
    assert_eq!(data["kind"].as_str(), Some("stp"));
    assert_eq!(data["path"].as_str(), Some(out_argument.as_str()));
    assert!(
        data["part_name"].is_null(),
        "--part-name was omitted, so the envelope must report null instead of the kernel's own \
         default as if the caller had asked for it: {data}"
    );

    let bytes = read(&out);
    assert!(!bytes.is_empty(), "an export that wrote 0 bytes is not a deliverable");
    assert_eq!(
        data["bytes"].as_u64(),
        Some(bytes.len() as u64),
        "the reported byte count must be the file's real size"
    );
    assert_eq!(
        data["sha256"].as_str(),
        Some(cli::sha256_hex(&bytes).as_str()),
        "the reported digest must be the SHA-256 of the bytes that landed on disk"
    );

    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.starts_with("ISO-10303-21;"),
        "an .stp export must be an ISO 10303-21 exchange file; got {:?}",
        &text[..text.len().min(80)]
    );
    assert!(
        text.contains("FILE_SCHEMA"),
        "the exported STEP must declare its schema; header was {:?}",
        &text[..text.len().min(400)]
    );
}

#[test]
fn export_step_alias_and_stl_both_deliver_the_same_solid() {
    pin_step_timestamp();
    let dir = TempDir::new("alias");
    let stp = dir.join("alias.stp");
    let step = dir.join("alias.step");
    let stl = dir.join("alias.stl");

    for (kind, target) in [("stp", &stp), ("step", &step)] {
        let target = arg_path(target);
        let run = invoke(&[
            "export",
            kind,
            "--source",
            BOX_SOURCE,
            "--part-name",
            PART_NAME,
            "--out",
            &target,
        ]);
        assert_eq!(
            run.code,
            0,
            "{kind} export failed; stdout={:?} stderr={:?}",
            run.text(),
            run.stderr
        );
        assert_eq!(run.json()["data"]["part_name"].as_str(), Some(PART_NAME));
    }
    let stp_bytes = read(&stp);
    let step_bytes = read(&step);
    assert_eq!(
        cli::sha256_hex(&stp_bytes),
        cli::sha256_hex(&step_bytes),
        "`step` is an alias of `stp` in the kernel's route table, so the two channels must produce \
         the same artifact (pinned AETHER_STEP_TIMESTAMP={PINNED_STEP_TIMESTAMP})"
    );
    assert!(
        String::from_utf8_lossy(&stp_bytes).contains(PART_NAME),
        "--part-name must reach the kernel and land in the artifact, not be echoed back to us only"
    );

    let stl_argument = arg_path(&stl);
    let run = invoke(&["export", "stl", "--source", BOX_SOURCE, "--out", &stl_argument]);
    assert_eq!(
        run.code,
        0,
        "stl export failed; stdout={:?} stderr={:?}",
        run.text(),
        run.stderr
    );
    let stl_text = String::from_utf8_lossy(&read(&stl)).into_owned();
    assert!(
        stl_text.starts_with("solid "),
        "an .stl export must be an ASCII STL; got {:?}",
        &stl_text[..stl_text.len().min(80)]
    );
    assert!(
        stl_text.contains("facet normal") && stl_text.contains("endfacet"),
        "the STL must carry real facets, not an empty header"
    );
    assert_eq!(
        run.json()["data"]["bytes"].as_u64(),
        Some(stl_text.len() as u64),
        "the reported size must be the file's real size"
    );
}

#[test]
fn export_igs_and_hlr_dxf_really_deliver_their_channels() {
    // Not every kind in the route table is derivable from every body (see the sheet-metal `dxf` and
    // parametric `drawing_*` cases below), so the channels that *can* answer for a plain solid are
    // pinned here: an IGES/HLR export that silently returned an empty string would otherwise pass a
    // "file exists" check.
    let dir = TempDir::new("other_kinds");
    for (kind, marker) in [("igs", "AETHER-CAD"), ("hlr_dxf", "SECTION")] {
        let out = dir.join(&format!("channel.{kind}"));
        let run = invoke(&["export", kind, "--source", BOX_SOURCE, "--out", &arg_path(&out)]);
        assert_eq!(
            run.code,
            0,
            "{kind} export failed; stdout={:?} stderr={:?}",
            run.text(),
            run.stderr
        );
        let bytes = read(&out);
        assert!(!bytes.is_empty(), "the {kind} channel answered with 0 bytes");
        assert_eq!(
            run.json()["data"]["sha256"].as_str(),
            Some(cli::sha256_hex(&bytes).as_str()),
            "the {kind} digest must describe the file that landed on disk"
        );
        let text = String::from_utf8_lossy(&bytes).into_owned();
        assert!(
            text.contains(marker),
            "the {kind} payload must be that format (missing marker {marker:?}); got {:?}",
            &text[..text.len().min(120)]
        );
    }
}

// ---------------------------------------------------------------------------
// 2. C2 — CLI bytes == HTTP bytes
// ---------------------------------------------------------------------------

#[test]
fn cli_export_is_byte_identical_to_the_http_export() {
    pin_step_timestamp();
    let dir = TempDir::new("c2");
    let out = dir.join("c2.stp");
    let out_argument = arg_path(&out);

    let run = invoke(&[
        "export",
        "stp",
        "--source",
        BOX_SOURCE,
        "--part-name",
        PART_NAME,
        "--out",
        &out_argument,
    ]);
    assert_eq!(
        run.code,
        0,
        "the CLI export failed; stdout={:?} stderr={:?}",
        run.text(),
        run.stderr
    );
    let cli_bytes = read(&out);
    let cli_digest = run.json()["data"]["sha256"]
        .as_str()
        .unwrap_or_else(|| panic!("the export envelope must report a digest: {:?}", run.text()))
        .to_string();
    assert_eq!(cli_digest, cli::sha256_hex(&cli_bytes));

    // The other path: the shipped HTTP dispatcher, one backend, evaluate then export — exactly what
    // the WebUI/a real client does, minus the socket.
    let backend = LiveAppBackend::new();
    let evaluate_body = serde_json::to_vec(&serde_json::json!({ "source_code": BOX_SOURCE, "include_mesh": false }))
        .expect("the evaluate body must serialise");
    let (status, _content_type, evaluate_response) = backend.dispatch_http("POST", "/api/evaluate", &evaluate_body);
    assert_eq!(
        status,
        200,
        "the fixture must evaluate through the kernel: {}",
        String::from_utf8_lossy(&evaluate_response)
    );
    let export_body =
        serde_json::to_vec(&serde_json::json!({ "part_name": PART_NAME })).expect("the export body must serialise");
    let (status, _content_type, http_bytes) = backend.dispatch_http("POST", "/api/export/stp", &export_body);
    assert_eq!(
        status,
        200,
        "the fixture must export through the kernel: {}",
        String::from_utf8_lossy(&http_bytes)
    );

    let http_digest = cli::sha256_hex(&http_bytes);
    println!(
        "C2 export bytes: cli={} http={} bytes={}",
        &cli_digest[..16],
        &http_digest[..16],
        cli_bytes.len()
    );
    assert_eq!(
        cli_digest, http_digest,
        "C2: the CLI must hand back the kernel's own export bytes, not a re-rendered copy"
    );
    assert_eq!(
        cli_bytes, http_bytes,
        "C2: the two surfaces must produce the identical artifact, byte for byte"
    );
}

#[test]
fn export_to_stdout_carries_the_raw_artifact_and_no_envelope() {
    pin_step_timestamp();
    let dir = TempDir::new("stdout");
    let out = dir.join("stdout.stp");

    let file_run = invoke(&["export", "stp", "--source", BOX_SOURCE, "--out", &arg_path(&out)]);
    assert_eq!(file_run.code, 0, "the reference export failed: {}", file_run.stderr);
    let file_bytes = read(&out);

    let run = invoke(&["export", "stp", "--source", BOX_SOURCE, "--stdout"]);
    assert_eq!(
        run.code,
        0,
        "--stdout must succeed; stdout={:?} stderr={:?}",
        run.text(),
        run.stderr
    );
    assert!(
        run.stdout.starts_with(b"ISO-10303-21;"),
        "--stdout must carry the artifact, not the JSON envelope; got {:?}",
        String::from_utf8_lossy(&run.stdout[..run.stdout.len().min(80)])
    );
    assert_eq!(
        run.stdout, file_bytes,
        "--stdout and --out must deliver the same bytes for the same program"
    );
}

// ---------------------------------------------------------------------------
// 3. usage errors (before the kernel is touched)
// ---------------------------------------------------------------------------

#[test]
fn unknown_export_kind_and_unknown_import_format_are_usage_errors() {
    let run = invoke(&["export", "bogus_kind", "--source", BOX_SOURCE, "--out", "ignored.stp"]);
    assert_eq!(run.code, 2, "an unknown kind is a usage error, never a kernel call");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"].as_str(), Some("usage"));
    let reason = run.reason();
    assert!(
        reason.contains("bogus_kind"),
        "the reason must name the rejected kind; got {reason:?}"
    );
    assert!(
        reason.contains("stp"),
        "the reason must list the kinds that do exist; got {reason:?}"
    );
    assert!(
        !std::path::Path::new("ignored.stp").exists(),
        "a usage error must not leave a file behind"
    );

    let run = invoke(&["import", "bogus_fmt", "nowhere.stp"]);
    assert_eq!(run.code, 2);
    assert_eq!(run.json()["error"]["kind"].as_str(), Some("usage"));
    assert!(run.reason().contains("bogus_fmt"));

    // Missing positionals are the same class of error, not a panic and not a kernel call.
    assert_eq!(invoke(&["export"]).code, 2);
    assert_eq!(invoke(&["import"]).code, 2);
    assert_eq!(invoke(&["import", "stp"]).code, 2);

    // `--out` and `--stdout` cannot both decide where the bytes go.
    let both = invoke(&["export", "stp", "--source", BOX_SOURCE, "--out", "a.stp", "--stdout"]);
    assert_eq!(both.code, 2, "--out + --stdout is never resolved by preference");
    assert!(both.reason().contains("--stdout"));
}

// ---------------------------------------------------------------------------
// 4. honest failures (refusal / no residue)
// ---------------------------------------------------------------------------

#[test]
fn a_broken_program_is_refused_with_the_kernel_sentence() {
    let run = invoke(&["export", "stp", "--source", BROKEN_SOURCE]);
    assert_eq!(
        run.code,
        3,
        "a kernel refusal exits 3, never 0; stdout={:?}",
        run.text()
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"].as_str(), Some("refused"));
    assert_eq!(
        envelope["status"].as_u64(),
        Some(422),
        "the kernel's own status must survive"
    );

    // Ground truth: the same program through the kernel's HTTP entry point.
    let backend = LiveAppBackend::new();
    let body = serde_json::to_vec(&serde_json::json!({ "source_code": BROKEN_SOURCE, "include_mesh": false }))
        .expect("the evaluate body must serialise");
    let (status, _content_type, kernel_body) = backend.dispatch_http("POST", "/api/evaluate", &body);
    assert_eq!(status, 422, "the fixture must be a real kernel refusal");
    let kernel_json: Value = serde_json::from_slice(&kernel_body).expect("the refusal body must be JSON");
    let kernel_sentence = kernel_json["error"]
        .as_str()
        .unwrap_or_else(|| panic!("the 422 body must carry the kernel's sentence: {kernel_json}"));

    let reason = run.reason();
    assert_eq!(
        reason, kernel_sentence,
        "error.reason must be the kernel's sentence byte for byte — no re-wording, no prefix of ours"
    );
    assert!(
        reason.starts_with("Evaluation failed: "),
        "the kernel's own framing must survive; got {reason:?}"
    );
}

#[test]
fn a_failed_out_never_leaves_a_partial_or_temporary_file() {
    let dir = TempDir::new("noresidue");
    let missing_parent = dir.join("does-not-exist").join("a.stp");
    let missing_argument = arg_path(&missing_parent);

    let run = invoke(&["export", "stp", "--source", BOX_SOURCE, "--out", &missing_argument]);
    assert_eq!(
        run.code,
        5,
        "writing under a missing directory is an IO error (§5.3); stdout={:?}",
        run.text()
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"].as_str(), Some("io"));
    let reason = run.reason();
    assert!(
        reason.contains("does-not-exist") || reason.contains("a.stp"),
        "the reason must name the destination that failed; got {reason:?}"
    );
    assert!(
        !missing_parent.exists(),
        "a failed export must not create the path it could not write"
    );
    assert!(
        !dir.join("does-not-exist").exists(),
        "write_atomic must not conjure the missing parent directory"
    );

    // Second shape of the same failure: the destination is an existing *directory*, so the final
    // rename fails. The temporary file must be cleaned up, or a later reader would find a stray
    // `.tmp-…` next to real deliverables.
    let blocker = dir.join("blocked-dir");
    fs::create_dir_all(&blocker).expect("the blocker directory must exist");
    let run = invoke(&["export", "stp", "--source", BOX_SOURCE, "--out", &arg_path(&blocker)]);
    assert_eq!(run.code, 5, "renaming over a directory must fail as an IO error");
    assert_eq!(run.json()["error"]["kind"].as_str(), Some("io"));
    let residue: Vec<String> = fs::read_dir(dir.path())
        .expect("the temp dir must be readable")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".tmp-"))
        .collect();
    assert!(
        residue.is_empty(),
        "write_atomic must remove its temporary file on failure; residue: {residue:?}"
    );
}

#[test]
fn the_sheet_metal_dxf_channel_refuses_honestly_instead_of_writing_an_empty_file() {
    // `POST /api/export/dxf` is the sheet-metal flat pattern. The kernel reports that channel as
    // unavailable for every body (a solid carries no bend/thickness attributes), so the honest CLI
    // answer is the kernel's own refusal — not a 0-byte .dxf that a customer would mistake for a
    // drawing. This is the one documented export kind that cannot succeed on the current kernel.
    let dir = TempDir::new("dxf");
    let out = dir.join("flat.dxf");
    let run = invoke(&["export", "dxf", "--source", BOX_SOURCE, "--out", &arg_path(&out)]);
    assert_eq!(
        run.code,
        4,
        "an unavailable kernel channel is a kernel fault (5xx → exit 4, §5.3); stdout={:?}",
        run.text()
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"].as_str(), Some("kernel"));
    assert_eq!(
        envelope["status"].as_u64(),
        Some(501),
        "the kernel's own status must survive instead of being flattened to 500"
    );
    let reason = run.reason();
    assert!(
        reason.contains("sheet-metal"),
        "the reason must be the kernel's sentence about the missing flat pattern; got {reason:?}"
    );
    assert!(!out.exists(), "a refused export must not leave a file at --out");
}

// ---------------------------------------------------------------------------
// 5. import
// ---------------------------------------------------------------------------

#[test]
fn import_stp_activates_the_body_the_export_just_wrote() {
    let dir = TempDir::new("import");
    let out = dir.join("roundtrip.stp");
    let export = invoke(&["export", "stp", "--source", BOX_SOURCE, "--out", &arg_path(&out)]);
    assert_eq!(
        export.code, 0,
        "the export half of the round trip failed: {}",
        export.stderr
    );
    let exported_bytes = read(&out);

    let run = invoke(&["import", "stp", &arg_path(&out)]);
    assert_eq!(
        run.code,
        0,
        "importing our own export must succeed; stdout={:?} stderr={:?}",
        run.text(),
        run.stderr
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["command"].as_str(), Some("import"));
    let data = &envelope["data"];

    // The kernel's own response, verbatim: the activation flag, the measured body, the declared
    // schema. None of these are CLI-authored.
    assert_eq!(
        data["activated"],
        Value::Bool(true),
        "an import through this route replaces the workspace body and must say so: {data}"
    );
    assert_eq!(
        data["payload_bytes"].as_u64(),
        Some(exported_bytes.len() as u64),
        "the imported byte count must be the file's real size"
    );
    let volume = data["volume_mm3"]
        .as_f64()
        .unwrap_or_else(|| panic!("import must report the measured volume: {data}"));
    assert!(
        (volume - BOX_VOLUME_MM3).abs() / BOX_VOLUME_MM3 < 1e-6,
        "a 20x20x10 mm box must import to {BOX_VOLUME_MM3} mm^3 (relative tolerance 1e-6); got {volume}"
    );
    let declared = aether_contracts::step_file_schema(&exported_bytes)
        .expect("the exported STEP must declare a readable FILE_SCHEMA");
    assert_eq!(
        data["schema"].as_str(),
        Some(declared.as_str()),
        "the import must report the schema the file really declares, not the one we hoped for"
    );
    assert!(
        data.get("content").is_none(),
        "the HTTP channel drops the MCP text envelope; `data` must be the payload, not the wrapper: {data}"
    );
    assert_eq!(
        data["representation"].as_str(),
        Some("MANIFOLD_SOLID_BREP"),
        "an own-export round trip is an exact B-Rep import; got {data}"
    );
}

#[test]
fn import_of_a_text_file_and_of_a_missing_file_is_refused_with_a_reason() {
    let dir = TempDir::new("badstep");
    let text = dir.join("notes.stp");
    fs::write(&text, b"this is not a STEP file, it is a sentence\n").expect("the fixture must be writable");

    let run = invoke(&["import", "stp", &arg_path(&text)]);
    assert_eq!(
        run.code,
        3,
        "an unreadable payload is the kernel's refusal, not our guess; stdout={:?}",
        run.text()
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"].as_str(), Some("refused"));
    let reason = run.reason();
    assert!(
        !reason.trim().is_empty(),
        "a refusal without a reason would be uncorrectable"
    );
    assert!(
        reason.contains("STEP import failed"),
        "the kernel's own framing must survive; got {reason:?}"
    );

    // A path the kernel cannot read is the kernel's answer too (the CLI does not pre-guess it).
    let missing = dir.join("absent.stp");
    let run = invoke(&["import", "stp", &arg_path(&missing)]);
    assert_eq!(
        run.code,
        3,
        "a missing file is refused by the reader; stdout={:?}",
        run.text()
    );
    let reason = run.reason();
    assert!(
        reason.contains("could not be read") || reason.contains("absent.stp"),
        "the reason must name what failed; got {reason:?}"
    );
}

// ---------------------------------------------------------------------------
// 6. serve — self-description and argument validation only (it blocks forever)
// ---------------------------------------------------------------------------

#[test]
fn serve_documents_itself_and_rejects_a_bad_port() {
    let run = invoke(&["serve", "--help"]);
    assert_eq!(
        run.code, 0,
        "`serve --help` must answer without opening a socket; stderr={:?}",
        run.stderr
    );
    let text = run.text();
    assert!(
        text.contains("aether-app serve"),
        "`serve --help` must describe the command; got {text:?}"
    );
    assert!(
        text.contains("--port"),
        "`serve --help` must document --port; got {text:?}"
    );

    let run = invoke(&["serve", "--port", "abc"]);
    assert_eq!(run.code, 2, "a non-numeric port is a usage error");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"].as_str(), Some("usage"));
    let reason = run.reason();
    assert!(
        reason.contains("port") && reason.contains("abc"),
        "the reason must name the rejected port; got {reason:?}"
    );

    // Out of range is the same class of error (u16 cannot hold it), not a silent fallback to 7878.
    assert_eq!(invoke(&["serve", "--port", "70000"]).code, 2);
}

#[test]
fn help_json_announces_the_delivery_commands_from_the_same_table() {
    let run = invoke(&["help", "--json"]);
    assert_eq!(run.code, 0, "help --json must succeed; stderr={:?}", run.stderr);
    let commands = run.json()["data"]["commands"]
        .as_array()
        .unwrap_or_else(|| panic!("help --json must carry data.commands[]: {:?}", run.text()))
        .clone();

    for name in ["export", "import", "serve"] {
        let entry = commands
            .iter()
            .find(|entry| entry["name"].as_str() == Some(name))
            .unwrap_or_else(|| panic!("help --json must announce '{name}'"));
        assert_eq!(
            entry["phase"].as_u64(),
            Some(2),
            "'{name}' is a Phase-2 (W10.2) command per CLI_PLAN §4.3: {entry}"
        );
        assert!(
            entry["usage"].as_str().is_some_and(|usage| usage.contains(name)),
            "the announced usage must show how to call '{name}': {entry}"
        );
        assert!(
            entry["flags"].as_array().is_some_and(|flags| !flags.is_empty()),
            "every delivery command documents its flags: {entry}"
        );
        assert!(
            cli::is_cli_command(name),
            "'{name}' is announced but the `main.rs` sniff denies it"
        );
    }
}
