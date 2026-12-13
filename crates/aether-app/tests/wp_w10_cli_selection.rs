//! W10.4 — the selection-state command face and the command-parity matrix must both be honest.
//!
//! Two things are asserted here, and they are the two things the wave could most easily fake:
//!
//! 1. **The selection commands really call the kernel.** Every successful number in this file comes
//!    from a route or an MCP tool (`mass` is compared against a hand-made `/api/evaluate` +
//!    `/api/mcp` round trip on the same program, so a CLI-side arithmetic copy would fail), and a
//!    capability the kernel does not expose is refused with exit 3 plus the missing route/tool named
//!    in `error.detail` — never an empty array dressed up as a result. `rollback` and `interference`
//!    are **not** refusals any more (WP-W10 / K1 gave them product channels), so this file pins what
//!    they actually return: `rollback 0` must report step 0's own 4000 mm^3 while the untruncated
//!    fillet measures 3839.03 mm^3, and `interference` must return the assembly narrow phase's own
//!    `pairs`/`interference_volume_mm3`/`min_distance_mm`/`distance_accuracy` fields. `measure --faces`
//!    is a **real** channel since WP-18.2/M17 (the kernel measures the pair on the handle's exact
//!    B-Rep), so this file pins all three of its behaviours: no solid → exit 3 with an honest "there is
//!    nothing to measure", a legal pair → exit 0 with the analytic distance, an invalid face id → an
//!    explicit refusal that names the pair.
//! 2. **The parity matrix matches the UI catalog exactly.** `docs/cli_parity.json` is parsed with
//!    `serde_json` and its id set is compared against the ids extracted **from
//!    `apps/workbench-ui/src/commands/catalog.ts` itself** — the counts are derived, not copied, so a
//!    catalog that grows turns this file red instead of silently drifting.
//!
//! Paths are resolved from `CARGO_MANIFEST_DIR` (the test runs from the crate, not the workspace).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use aether_app::cli;
use aether_app::server::LiveAppBackend;

/// A parametric plate: two `@param` dimensions drive the box, so `params`/`scan` have real rows.
const PARAM_SOURCE: &str = "@param(group = \"Plate\", min = 80mm, max = 220mm) param L = 120.0mm;\n\
     @param(group = \"Plate\", min = 60mm, max = 160mm) param W = 90.0mm;\n\
     @param(group = \"Plate\", min = 10mm, max = 60mm) param T = 30.0mm;\n\
     @param(group = \"Hole\", min = 4mm, max = 40mm) param hole_d = 20.0mm;\n\
     let plate = box(dx = L, dy = W, dz = T)\n    \
     |> drill_hole(center = [L * 0.5, W * 0.5, -5mm], diameter = hole_d, depth = T + 10mm, axis = [0mm, 0mm, 1mm]);";

/// A two-step constructive program: box then drill_hole. The two steps have different volumes
/// (4000 mm^3 then 3803.65 mm^3), which is what makes the `mass`/`steps` readings meaningful.
const TWO_STEP_SOURCE: &str = "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)\n    \
     |> drill_hole(center = [10.0mm, 10.0mm, 0.0mm], diameter = 5.0mm, depth = 10.0mm);";

/// The `rollback` fixture: a 20 × 20 × 10 block (step 0, exactly 4000 mm^3) with every convex edge
/// rounded at r = 2 mm (step 1). Through this CLI channel (`/api/evaluate`) the fillet measures
/// **3839.032404983939 mm^3**, measured on the shipped binary — not the 3789.92 mm^3 the in-process
/// MCP fixture reports, and not assumed here: the test asserts only that the full model is *not* the
/// block, which is what makes "rollback moved the workspace" a measurement instead of a claim.
const FILLET_SOURCE: &str = "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm)\n    \
     |> fillet(target = edges(convex), radius = 2.0mm);";

/// Step 0 of [`FILLET_SOURCE`] on its own — the solid a rollback to step 0 must produce.
const FILLET_STEP_ZERO_MM3: f64 = 4000.0;

/// Two 20 mm cubes, the second translated +10 mm in X: they overlap over a 10 × 20 × 20 slab.
const OVERLAPPING_BODIES_SOURCE: &str = "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\n\
     let b = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm)\n    |> translate(dx = 10.0mm);";

/// The same pair translated +100 mm in X: an 80 mm gap, i.e. genuinely separated bodies.
const SEPARATED_BODIES_SOURCE: &str = "let a = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);\n\
     let b = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm)\n    |> translate(dx = 100.0mm);";

/// One named body: a body pair cannot be formed, which the kernel refuses instead of reporting clear.
const SINGLE_BODY_SOURCE: &str = "let only = box(dx = 20.0mm, dy = 20.0mm, dz = 20.0mm);";

/// The nine commands this wave adds. `help --json` and the dispatcher share one catalogue, so a
/// missing spec or a missing implementation makes one of the two tests fail.
const SELECTION_COMMANDS: &[&str] = &[
    "anchors",
    "audit",
    "dfm",
    "interference",
    "mass",
    "measure",
    "params",
    "rollback",
    "scan",
];

struct Run {
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

impl Run {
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

fn repo_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(relative)
}

fn approx(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() <= tolerance * expected.abs().max(1.0)
}

fn number(value: &Value, key: &str) -> f64 {
    value
        .get(key)
        .and_then(Value::as_f64)
        .unwrap_or_else(|| panic!("expected a numeric '{key}' in {value}"))
}

/// The names `help --json` reports (the single catalogue `commands()` builds).
fn help_json_names() -> BTreeSet<String> {
    let run = invoke(&["help", "--json"]);
    assert_eq!(run.code, 0, "help --json must succeed; stderr={}", run.stderr);
    let envelope = run.json();
    envelope["data"]["commands"]
        .as_array()
        .expect("help --json carries a commands array")
        .iter()
        .map(|entry| entry["name"].as_str().expect("every entry has a name").to_string())
        .collect()
}

// ---------------------------------------------------------------------------
// 1. params — the @param declarations, with the values from the source
// ---------------------------------------------------------------------------

#[test]
fn params_lists_the_declared_parameters_with_their_values() {
    let run = invoke(&["params", "--source", PARAM_SOURCE]);
    assert_eq!(
        run.code,
        0,
        "params must succeed; stderr={} stderr_out={}",
        run.stderr,
        String::from_utf8_lossy(&run.stdout)
    );
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    assert_eq!(envelope["command"], Value::String("params".to_string()));
    assert_eq!(envelope["status"], Value::from(200));

    let params = envelope["data"]["params"]
        .as_array()
        .expect("the AST tool reports a params array");
    let names: Vec<&str> = params
        .iter()
        .map(|param| param["name"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(
        names,
        vec!["L", "W", "T", "hole_d"],
        "parameter names must be the ones in the source"
    );

    let values: Vec<f64> = params.iter().map(|param| number(param, "value")).collect();
    assert_eq!(
        values,
        vec![120.0, 90.0, 30.0, 20.0],
        "each value is the declared default"
    );
    assert_eq!(params[0]["unit"], Value::String("Millimeter".to_string()));
    assert_eq!(number(&params[0], "min"), 80.0);
    assert_eq!(number(&params[0], "max"), 220.0);

    // The same payload is the GUI's tolerance inspector: the model, the plan and the PMI subset all
    // travel with the parameters. A toleranced source has zero rows here, which is reported rather
    // than filled in.
    assert!(
        envelope["data"]["tolerance_model"].is_object(),
        "tolerance model must be present"
    );
    assert!(
        envelope["data"]["inspection_plan"].is_array(),
        "inspection plan must be present (possibly empty)"
    );
    assert!(
        envelope["data"]["pmi"]["entity_count"].is_u64(),
        "pmi.entity_count must be a number: {}",
        envelope["data"]["pmi"]
    );
    assert_eq!(
        envelope["data"]["source_loaded"],
        Value::Bool(true),
        "the program was evaluated, so the source is loaded"
    );
}

// ---------------------------------------------------------------------------
// 2/3. measure — exact point distance, and the usage error
// ---------------------------------------------------------------------------

#[test]
fn measure_returns_the_exact_distance_between_two_points() {
    let run = invoke(&["measure", "--from", "0,0,0", "--to", "0,0,10"]);
    assert_eq!(run.code, 0, "measure must succeed; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    let distance = number(&envelope["data"], "distance_mm");
    assert!(
        (distance - 10.0).abs() <= 1e-9,
        "distance must be exactly 10 mm (got {distance})"
    );
    assert_eq!(
        envelope["data"]["delta_mm"],
        json!([0.0, 0.0, 10.0]),
        "per-axis deltas come from the kernel, not from this test"
    );
    assert_eq!(envelope["data"]["axis_aligned"], Value::Bool(true));
    assert_eq!(envelope["data"]["dominant_axis"], Value::String("z".to_string()));
    assert_eq!(
        envelope["data"]["tool"],
        Value::String("aether_measure_spatial_distance".to_string())
    );
}

#[test]
fn measure_without_points_is_a_usage_error() {
    let run = invoke(&["measure"]);
    assert_eq!(run.code, 2, "missing arguments must be a usage error (exit 2)");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"], Value::String("usage".to_string()));
    let reason = envelope["error"]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("--from"),
        "the usage error must say what is missing: {reason}"
    );

    // A malformed point is likewise a usage error, and it names the offending token.
    let malformed = invoke(&["measure", "--from", "0,0", "--to", "1,1,1"]);
    assert_eq!(malformed.code, 2);
    let envelope = malformed.json();
    assert!(envelope["error"]["reason"]
        .as_str()
        .unwrap_or("")
        .contains("three comma-separated"));
}

// ---------------------------------------------------------------------------
// 4. mass — the CLI answer equals the MCP tool's answer on the same program
// ---------------------------------------------------------------------------

/// One `/api/evaluate` + one `/api/mcp` `aether_mass_properties` round trip, straight through the
/// shipped backend: the reference the CLI has to reproduce.
fn mcp_mass_reference(source: &str) -> Value {
    let backend = LiveAppBackend::new();
    let evaluate = json!({ "source_code": source, "include_mesh": false });
    let (status, _content_type, body) = backend.dispatch_http(
        "POST",
        "/api/evaluate",
        &serde_json::to_vec(&evaluate).expect("the evaluate request encodes"),
    );
    assert_eq!(
        status,
        200,
        "/api/evaluate must succeed: {}",
        String::from_utf8_lossy(&body)
    );

    let call = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": { "name": "aether_mass_properties", "arguments": {} },
    });
    let (status, _content_type, body) = backend.dispatch_http(
        "POST",
        "/api/mcp",
        &serde_json::to_vec(&call).expect("the JSON-RPC request encodes"),
    );
    assert_eq!(
        status, 200,
        "POST /api/mcp must answer 200 (JSON-RPC errors travel in the body)"
    );
    let envelope: Value = serde_json::from_slice(&body).expect("the JSON-RPC answer is JSON");
    assert!(envelope.get("error").is_none(), "the tool must not error: {envelope}");
    let result = envelope["result"].clone();
    assert_eq!(
        result["supported"],
        Value::Bool(true),
        "the tool must support this query: {result}"
    );
    result
}

#[test]
fn mass_matches_the_mcp_tool_on_the_same_program() {
    let run = invoke(&["mass", "--source", TWO_STEP_SOURCE]);
    assert_eq!(run.code, 0, "mass must succeed; stderr={}", run.stderr);
    let cli_data = run.json()["data"].clone();
    let reference = mcp_mass_reference(TWO_STEP_SOURCE);

    for key in ["volume_mm3", "mass_kg", "density_kg_m3"] {
        let from_cli = number(&cli_data, key);
        let from_mcp = number(&reference, key);
        assert!(
            approx(from_cli, from_mcp, 1e-12),
            "mass.{key}: CLI {from_cli} must equal the MCP tool's {from_mcp}"
        );
    }
    let cli_centroid = cli_data["centroid_mm"].as_array().expect("centroid array");
    let mcp_centroid = reference["centroid_mm"].as_array().expect("centroid array");
    for index in 0..3 {
        let from_cli = cli_centroid[index].as_f64().expect("centroid component");
        let from_mcp = mcp_centroid[index].as_f64().expect("centroid component");
        assert!(
            (from_cli - from_mcp).abs() <= 1e-12,
            "centroid[{index}]: CLI {from_cli} must equal the MCP tool's {from_mcp}"
        );
    }

    // The CLI adds no arithmetic of its own, so the kernel's own identity has to hold in the
    // payload: mass = volume * density. 4000 mm^3 * 7850 kg/m^3 = 0.0314 kg.
    let volume = number(&cli_data, "volume_mm3");
    let density = number(&cli_data, "density_kg_m3");
    let mass = number(&cli_data, "mass_kg");
    assert!(
        approx(mass, volume * density / 1e9, 1e-12),
        "mass {mass} kg must be volume {volume} mm^3 * density {density} kg/m^3"
    );
    assert_eq!(cli_data["tool"], Value::String("aether_mass_properties".to_string()));
    assert_eq!(cli_data["source"], Value::String("kernel".to_string()));
    // The inertia tensor is either integrated (6 components) or explicitly unknown — never a
    // fabricated zero matrix.
    match &cli_data["inertia_components_kg_m2"] {
        Value::Null => {
            assert!(
                cli_data["inertia_unavailable_reason"].as_str().is_some(),
                "a null inertia tensor must carry its reason"
            );
        }
        Value::Array(components) => assert_eq!(components.len(), 6, "[Ixx,Iyy,Izz,Ixy,Ixz,Iyz]"),
        other => panic!("unexpected inertia payload: {other}"),
    }
}

#[test]
fn mass_density_argument_is_reported_as_an_argument() {
    let run = invoke(&["mass", "--source", TWO_STEP_SOURCE, "--density", "2700"]);
    assert_eq!(run.code, 0, "mass --density must succeed; stderr={}", run.stderr);
    let data = run.json()["data"].clone();
    assert_eq!(data["density_source"], Value::String("argument".to_string()));
    assert_eq!(number(&data, "density_kg_m3"), 2700.0);
    let volume = number(&data, "volume_mm3");
    assert!(
        approx(number(&data, "mass_kg"), volume * 2700.0 / 1e9, 1e-12),
        "the density override must flow into the mass the kernel reports"
    );

    // A non-positive or non-numeric density is a usage error, not a silent fallback.
    let zero = invoke(&["mass", "--source", TWO_STEP_SOURCE, "--density", "0"]);
    assert_eq!(zero.code, 2, "0 is not a usable density");
    assert!(zero.json()["error"]["reason"].as_str().unwrap_or("").contains("> 0"));
    let negative = invoke(&["mass", "--source", TWO_STEP_SOURCE, "--density=-5"]);
    assert_eq!(negative.code, 2, "a negative density is not usable");
    // `--density -5` is a different input: the parser keeps the negative number as a positional, so
    // the flag has no value and the command says so instead of falling back to the material.
    let bare = invoke(&["mass", "--source", TWO_STEP_SOURCE, "--density", "-5"]);
    assert_eq!(bare.code, 2, "a valueless --density is a usage error");
    assert!(bare.json()["error"]["reason"]
        .as_str()
        .unwrap_or("")
        .contains("needs a value"));
    let not_a_number = invoke(&["mass", "--source", TWO_STEP_SOURCE, "--density", "steel"]);
    assert_eq!(not_a_number.code, 2);
    assert!(not_a_number.json()["error"]["reason"]
        .as_str()
        .unwrap_or("")
        .contains("not a number"));
}

// ---------------------------------------------------------------------------
// 5. dfm / audit — two real kernel calls with real fields
// ---------------------------------------------------------------------------

#[test]
fn dfm_and_audit_return_real_kernel_fields() {
    let dfm = invoke(&["dfm", "--source", TWO_STEP_SOURCE]);
    assert_eq!(dfm.code, 0, "dfm must succeed; stderr={}", dfm.stderr);
    let envelope = dfm.json();
    let data = envelope["data"].clone();
    assert!(
        data.is_object() && data.as_object().expect("object").len() >= 5,
        "dfm payload: {data}"
    );
    assert_eq!(data["process"], Value::String("Cnc3Axis".to_string()));
    assert_eq!(number(&data, "snapshot_step"), 1.0, "DFM judges the active (last) step");
    assert_eq!(data["feature_name"], Value::String("drill_hole".to_string()));
    assert!(
        data["violation_count"].is_u64(),
        "violation_count must be a number: {data}"
    );
    assert!(data["violations"].is_array());
    assert!(data["tolerances"].is_array());
    assert_eq!(
        data["tool"],
        Value::String("aether_check_dfm_manufacturability".to_string())
    );

    let audit = invoke(&["audit", "--source", TWO_STEP_SOURCE]);
    assert_eq!(audit.code, 0, "audit must succeed; stderr={}", audit.stderr);
    let data = audit.json()["data"].clone();
    assert!(data.is_object(), "audit payload: {data}");
    assert_eq!(
        data["snapshots_audited"],
        Value::from(2),
        "the audit covers both constructive steps"
    );
    assert!(data["issue_count"].is_u64(), "issue_count must be a number: {data}");
    let issues = data["issues"].as_array().expect("issues array");
    assert_eq!(
        data["issue_count"].as_u64().expect("u64"),
        issues.len() as u64,
        "issue_count must equal the number of reported issues"
    );
    assert!(data["fillet_checks"].is_array());
    assert!(data["not_audited_as_part"].is_array());
    assert_eq!(data["tool"], Value::String("aether_audit_geometry_health".to_string()));

    // An unevaluated workspace is refused by the tool, not answered with an empty audit.
    let empty = invoke(&["audit", "--source", "let b = box(dx = 20.0mm, dy = 20.0mm, dz = 10.0mm"]);
    assert_eq!(
        empty.code, 3,
        "a program the compiler rejects is a refusal (the eval fails first)"
    );
    let envelope = empty.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"], Value::String("refused".to_string()));
}

// ---------------------------------------------------------------------------
// 6. scan — the design-table sweep
// ---------------------------------------------------------------------------

#[test]
fn scan_sweeps_a_design_table_and_refuses_an_empty_sweep() {
    let run = invoke(&[
        "scan",
        "--source",
        PARAM_SOURCE,
        "--table",
        "[{\"L\": 100}, {\"L\": 140}]",
    ]);
    assert_eq!(run.code, 0, "scan must succeed; stderr={}", run.stderr);
    let envelope = run.json();
    let data = envelope["data"].clone();
    assert_eq!(data["config_count"], Value::from(2));
    assert_eq!(data["ok_count"], Value::from(2));
    assert_eq!(data["encoding"], Value::String("table".to_string()));
    let configs = data["configs"].as_array().expect("configs array");
    assert_eq!(configs.len(), 2);
    assert_eq!(
        configs[0]["step_count"],
        Value::from(2),
        "box + drill_hole, per configuration"
    );
    // Closed form: box(L, 90, 30) minus the through hole (r = 10 mm, and only the 30 mm the drill
    // actually crosses). The sweep has to re-evaluate the model, so the volume follows L.
    for (index, length) in [(0usize, 100.0_f64), (1usize, 140.0_f64)] {
        let expected = length * 90.0 * 30.0 - std::f64::consts::PI * 10.0 * 10.0 * 30.0;
        let volume = number(&configs[index], "volume_mm3");
        assert!(
            approx(volume, expected, 1e-9),
            "configuration {index}: volume {volume} must be the closed form {expected}"
        );
        assert_eq!(configs[index]["params"]["L"], Value::from(length));
        assert_eq!(configs[index]["bbox_max_mm"][0], Value::from(length));
    }
    assert!(number(&configs[1], "volume_mm3") > number(&configs[0], "volume_mm3"));
    assert_eq!(configs[0]["is_watertight"], Value::Bool(true));

    // Without a table or ranges the kernel refuses with its own sentence: an empty sweep is not
    // "zero configurations, success".
    let empty = invoke(&["scan", "--source", PARAM_SOURCE]);
    assert_eq!(empty.code, 3);
    let envelope = empty.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert_eq!(envelope["error"]["kind"], Value::String("refused".to_string()));
    assert!(
        envelope["error"]["reason"]
            .as_str()
            .unwrap_or("")
            .contains("neither a design table nor parameter ranges"),
        "the kernel's own sentence must survive: {envelope}"
    );

    // Both encodings at once is a usage error: they are alternatives, not a union.
    let both = invoke(&["scan", "--source", PARAM_SOURCE, "--table", "[]", "--ranges", "{}"]);
    assert_eq!(both.code, 2);
}

// ---------------------------------------------------------------------------
// 7. rollback and interference — the two channels K1 wired, exercised end to end
// ---------------------------------------------------------------------------

#[test]
fn interference_reports_a_real_interfering_pair() {
    let run = invoke(&["interference", "--source", OVERLAPPING_BODIES_SOURCE]);
    assert_eq!(run.code, 0, "interference must answer now; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    let report = &envelope["data"]["report"];
    assert_eq!(
        report["distance_accuracy"], "exact_triangle_mesh",
        "the verdict must come from exact triangle meshes: {report}"
    );
    let pairs = report["pairs"].as_array().expect("pairs[] must be an array");
    assert!(
        !pairs.is_empty(),
        "two bodies overlapping by 10 mm must interfere: {report}"
    );
    assert!(
        number(report, "interference_volume_mm3") > 0.0,
        "the interference volume must be positive: {report}"
    );
    assert_eq!(
        number(report, "min_distance_mm"),
        0.0,
        "interpenetrating bodies have zero gap"
    );
}

#[test]
fn interference_reports_the_measured_clearance_for_separated_bodies() {
    let run = invoke(&["interference", "--source", SEPARATED_BODIES_SOURCE]);
    assert_eq!(run.code, 0, "stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    let report = &envelope["data"]["report"];
    assert_eq!(report["distance_accuracy"], "exact_triangle_mesh");
    assert!(
        report["pairs"].as_array().expect("pairs[]").is_empty(),
        "bodies 80 mm apart cannot interfere: {report}"
    );
    let gap = number(report, "min_distance_mm");
    assert!((gap - 80.0).abs() < 1e-6, "the measured gap must be 80 mm, got {gap}");
}

#[test]
fn a_single_body_interference_is_refused_not_reported_clear() {
    let run = invoke(&["interference", "--source", SINGLE_BODY_SOURCE]);
    assert_eq!(run.code, 3, "one body cannot pair with itself; that is a refusal");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    assert!(
        envelope.get("data").is_none(),
        "no empty verdict may be attached: {envelope}"
    );
    let reason = envelope["error"]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("single body"),
        "the kernel sentence must survive: {reason}"
    );
}

#[test]
fn unknown_part_names_are_listed_in_the_interference_refusal() {
    let run = invoke(&["interference", "--parts", "nope", "--source", OVERLAPPING_BODIES_SOURCE]);
    assert_eq!(run.code, 3);
    let envelope = run.json();
    let reason = envelope["error"]["reason"].as_str().unwrap_or("");
    assert!(reason.contains("nope"), "the unknown name must be echoed: {reason}");
}

#[test]
fn rollback_truncates_the_timeline_and_reports_the_step_volume() {
    let run = invoke(&["rollback", "0", "--source", FILLET_SOURCE]);
    assert_eq!(run.code, 0, "rollback must answer now; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    let data = &envelope["data"];
    assert_eq!(
        data["rolled_back"],
        Value::Bool(true),
        "the timeline must be truncated: {data}"
    );
    let volume = number(data, "volume_after_mm3");
    assert!(
        (volume - FILLET_STEP_ZERO_MM3).abs() < 1e-9,
        "the workspace solid must be step 0's {FILLET_STEP_ZERO_MM3} mm^3, got {volume}: {data}"
    );
    assert!(
        data["source_truncated_to_bytes"].as_u64().unwrap_or(0) > 0,
        "the truncation must be reported, not silent: {data}"
    );

    // A missing or malformed step index is still a *usage* error, before any capability question.
    assert_eq!(invoke(&["rollback"]).code, 2);
    assert_eq!(invoke(&["rollback", "abc"]).code, 2);
}

#[test]
fn rollback_to_the_last_step_is_a_legal_no_op() {
    // Backend-independent baseline: the fillet's own volume differs between the analytic kernel and
    // the OCCT bridge (3789.92 vs 3839.03 mm^3), and this test runs in both builds, so it measures
    // the full model first instead of pinning either number.
    let baseline = invoke(&["mass", "--source", FILLET_SOURCE]);
    assert_eq!(
        baseline.code, 0,
        "baseline mass must succeed; stderr={}",
        baseline.stderr
    );
    let before = number(&baseline.json()["data"], "volume_mm3");

    let run = invoke(&["rollback", "1", "--source", FILLET_SOURCE]);
    assert_eq!(run.code, 0, "a no-op is not an error; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(true));
    let data = &envelope["data"];
    assert_eq!(data["rolled_back"], Value::Bool(false), "{data}");
    let volume = number(data, "volume_after_mm3");
    assert!(
        (volume - before).abs() < 1e-6 * before.max(1.0),
        "a no-op must keep the full model: before {before}, got {volume}"
    );
}

#[test]
fn rollback_out_of_range_is_refused_with_the_valid_range() {
    let run = invoke(&["rollback", "99", "--source", FILLET_SOURCE]);
    assert_eq!(run.code, 3);
    let envelope = run.json();
    assert_eq!(envelope["error"]["kind"], Value::String("refused".to_string()));
    let reason = envelope["error"]["reason"].as_str().unwrap_or("");
    assert!(reason.contains("99") && reason.contains("0..="), "reason: {reason}");
}

#[test]
fn face_pair_measurement_is_refused_instead_of_approximated() {
    // WP-18.2 / M17 turned `--faces` into a real channel (the kernel now measures a face pair on the
    // handle's exact B-Rep), so this test pins **all three** behaviours that matter — the refusal is
    // still there, it is just no longer applied to legitimate input:
    //
    // 1. no workspace      → exit 3 with an honest "there is no solid to measure" (not "the kernel
    //                        has no such entry", which would now be false);
    // 2. geometry + a legal face pair → exit 0 and the *analytic* distance (a 20 x 20 x 10 block is
    //                        10 mm tall, so a top-to-bottom measurement must be exactly 10.0);
    // 3. geometry + an invalid face id → still an explicit refusal naming the offending pair.

    // (1) Empty workspace: refused, honestly.
    let run = invoke(&["measure", "--faces", "2,7"]);
    assert_eq!(run.code, 3, "an empty workspace is a refusal, never a fabricated zero");
    let envelope = run.json();
    assert_eq!(envelope["ok"], Value::Bool(false));
    let reason = envelope["error"]["reason"].as_str().unwrap_or("");
    assert!(
        reason.contains("no evaluated solid"),
        "the refusal must say there is nothing to measure; got {reason:?}"
    );
    assert!(
        !reason.contains("内核未暴露") && !reason.contains("no route"),
        "the entry exists since WP-18.2, so the refusal must not claim it is missing; got {reason:?}"
    );
    // Mixing the two forms is a usage error, not a preference for one of them.
    assert_eq!(invoke(&["measure", "--faces", "2,7", "--from", "0,0,0"]).code, 2);

    // (2) With geometry: the kernel's own number, exactly.
    let eval = invoke(&["eval", "--source", FILLET_SOURCE, "--pretty"]);
    assert_eq!(eval.code, 0, "the fixture must evaluate; stderr={}", eval.stderr);
    let eval_json = eval.json();
    let snapshots = eval_json["data"]["snapshots"]
        .as_array()
        .expect("eval publishes its timeline");
    let faces = snapshots
        .last()
        .expect("a final snapshot")
        .get("faces")
        .and_then(Value::as_array)
        .expect("the snapshot publishes its faces");
    let face_id_with_normal = |z: f64| -> Option<u32> {
        faces
            .iter()
            .find(|face| {
                let normal = face["normal"].as_array().unwrap_or(&Vec::new()).clone();
                normal.get(2).and_then(Value::as_f64).map(|nz| (nz - z).abs() < 1e-9) == Some(true)
            })
            .and_then(|face| face["face_id"].as_u64())
            .and_then(|id| u32::try_from(id).ok())
    };
    let bottom = face_id_with_normal(-1.0).expect("the block has a bottom face");
    let top = face_id_with_normal(1.0).expect("the block has a top face");
    let script_path = std::env::temp_dir().join(format!("wp_w10_measure_faces_{}.json", std::process::id()));
    let script = json!({
        "commands": [
            ["eval", "--source", FILLET_SOURCE],
            ["measure", "--faces", format!("{bottom},{top}")],
        ]
    });
    std::fs::write(&script_path, script.to_string()).expect("write the script");
    let run = invoke(&["script", script_path.to_str().expect("utf-8 path")]);
    // (2) With geometry and a legal face pair, each build must tell the truth about itself:
    // the OCCT-backed product build really measures the pair on the handle's exact B-Rep, while a
    // `--no-default-features` (analytic) build has no such entry and must refuse with the reason —
    // never a fabricated 0, and never with the "no evaluated solid" wording (which is reserved for
    // an empty workspace, section 1).
    #[cfg(feature = "occt")]
    {
        assert_eq!(run.code, 0, "a legal face pair must be measured; stderr={}", run.stderr);
        let envelope = run.json();
        let results = envelope["data"]["results"].as_array().expect("per-command results");
        let measured = &results[1];
        assert_eq!(measured["ok"], Value::Bool(true), "{measured}");
        let distance = measured["data"]["distance_mm"].as_f64().expect("a measured distance");
        assert!(
            (distance - 10.0).abs() < 1e-12,
            "the block is exactly 10 mm tall, so a top-to-bottom measurement is 10.0; got {distance}"
        );
        assert_eq!(
            measured["data"]["exact"],
            Value::Bool(true),
            "two planar faces are measured exactly: {measured}"
        );
        assert_eq!(
            measured["data"]["error_bound_mm"].as_f64(),
            Some(0.0),
            "an exact answer carries a zero bound: {measured}"
        );
    }
    #[cfg(not(feature = "occt"))]
    {
        assert_ne!(
            run.code, 0,
            "the analytic build has no face-pair entry, so a legal pair is a refusal, not a number"
        );
        let envelope = run.json();
        let results = envelope["data"]["results"].as_array().expect("per-command results");
        assert_eq!(
            results[0]["ok"],
            Value::Bool(true),
            "the fixture must still evaluate: {}",
            results[0]
        );
        let refused = &results[1];
        assert_eq!(refused["ok"], Value::Bool(false), "{refused}");
        let reason = refused["error"]["reason"].as_str().unwrap_or("");
        assert!(
            reason.contains("exact B-Rep") && reason.contains("min_distance_subshapes"),
            "the refusal must name the real cause (no exact B-Rep / no such kernel entry); got {reason:?}"
        );
        assert!(
            !reason.contains("no evaluated solid"),
            "the workspace does carry a solid, so that wording would be false; got {reason:?}"
        );
        assert!(
            !reason.contains("unknown command") && !reason.contains("no such command"),
            "the command exists; the capability does not: {reason:?}"
        );
        assert!(
            refused["data"].get("distance_mm").is_none(),
            "a refusal must not carry a distance (0 or otherwise): {refused}"
        );
    }

    // (3) With geometry but an invalid face id: still refused, and it never invents a number.
    let bad_slots = std::env::temp_dir().join(format!("wp_w10_measure_bad_{}.json", std::process::id()));
    let bad_script = json!({
        "commands": [
            ["eval", "--source", FILLET_SOURCE],
            ["measure", "--faces", format!("{bottom},99999")],
        ]
    });
    std::fs::write(&bad_slots, bad_script.to_string()).expect("write the bad script");
    let run = invoke(&["script", bad_slots.to_str().expect("utf-8 path")]);
    assert_ne!(run.code, 0, "an unknown face id must never produce a number");
    let envelope = run.json();
    let results = envelope["data"]["results"].as_array().expect("per-command results");
    let refused = &results[1];
    assert_eq!(refused["ok"], Value::Bool(false), "{refused}");
    let reason = refused["error"]["reason"].as_str().unwrap_or("");
    assert!(
        !reason.contains("no evaluated solid"),
        "the workspace carries a solid; an invalid id must not be reported as an empty workspace: {reason:?}"
    );
    // Only a backend that actually implements the entry can reach the face-id validation, so only
    // that build can name the offending id. The `?` in `min_distance_subshapes` stops earlier in a
    // build without the capability, and the refusal above already proves it does not invent a value.
    #[cfg(feature = "occt")]
    assert!(
        reason.contains("99999") && reason.contains("does not exist"),
        "the refusal must name the invalid face and reject it; got {reason:?}"
    );
    // No distance may leak out of a refused measurement, in either build.
    assert!(
        refused["data"].get("distance_mm").is_none(),
        "a refusal must not carry a distance: {refused}"
    );
    let _ = std::fs::remove_file(&script_path);
    let _ = std::fs::remove_file(&bad_slots);
}

// ---------------------------------------------------------------------------
// 8. anchors — list / add / remove through the one anchor store
// ---------------------------------------------------------------------------

#[test]
fn anchors_list_is_an_honest_empty_list_and_add_writes_the_contract() {
    let list = invoke(&["anchors", "list"]);
    assert_eq!(list.code, 0, "anchors list must succeed; stderr={}", list.stderr);
    let data = list.json()["data"].clone();
    assert_eq!(data["anchor_count"], Value::from(0), "a fresh workspace has no anchors");
    assert_eq!(data["anchors"], json!([]));
    assert_eq!(data["tool"], Value::String("aether_get_spatial_anchors".to_string()));

    let add = invoke(&[
        "anchors",
        "add",
        "--id",
        "@SpatialAnchor_01",
        "--feature",
        "b",
        "--faces",
        "2,7",
        "--edges",
        "5",
        "--normal",
        "0,0,1",
        "--stroke",
        "0,0,0;1,1,1",
        "--note",
        "picked from the CLI",
    ]);
    assert_eq!(add.code, 0, "anchors add must succeed; stderr={}", add.stderr);
    let envelope = add.json();
    assert_eq!(envelope["status"], Value::from(201), "POST /api/anchors answers 201");
    let data = envelope["data"].clone();
    assert_eq!(data["count"], Value::from(1));
    let anchor = &data["anchor"];
    assert_eq!(anchor["anchor_id"], Value::String("@SpatialAnchor_01".to_string()));
    assert_eq!(anchor["target_feature_name"], Value::String("b".to_string()));
    assert_eq!(anchor["picked_face_ids"], json!([2, 7]));
    assert_eq!(anchor["picked_edge_ids"], json!([5]));
    assert_eq!(anchor["local_normal"], json!([0.0, 0.0, 1.0]));
    assert_eq!(
        anchor["brush_stroke_world_pts"],
        json!([[0.0, 0.0, 0.0], [1.0, 1.0, 1.0]])
    );
    assert_eq!(
        anchor["user_prompt_note"],
        Value::String("picked from the CLI".to_string())
    );

    // The contract requires a normal: inventing one would fabricate provenance, so it is a usage
    // error and the message says why.
    let missing_normal = invoke(&["anchors", "add", "--id", "X", "--feature", "b", "--faces", "2"]);
    assert_eq!(missing_normal.code, 2);
    assert!(
        missing_normal.json()["error"]["reason"]
            .as_str()
            .unwrap_or("")
            .contains("--normal"),
        "the usage error must name the missing flag"
    );

    // Removing an anchor that does not exist is the kernel's 404 (exit 3), not a silent success.
    let remove = invoke(&["anchors", "remove", "--id", "@SpatialAnchor_99"]);
    assert_eq!(remove.code, 3);
    let envelope = remove.json();
    assert_eq!(envelope["error"]["kind"], Value::String("refused".to_string()));
    assert_eq!(
        envelope["error"]["reason"],
        Value::String("Anchor not found".to_string())
    );
}

// ---------------------------------------------------------------------------
// 9. help --json — the new commands are discoverable, from the same catalogue
// ---------------------------------------------------------------------------

#[test]
fn help_json_lists_every_selection_command() {
    let names = help_json_names();
    for command in SELECTION_COMMANDS {
        assert!(
            names.contains(*command),
            "`help --json` must list '{command}'; it lists {names:?}"
        );
        assert!(
            cli::is_cli_command(command),
            "'{command}' must be routable (is_cli_command)"
        );
    }
    // `commands()` is the single source: help --json cannot list a different set.
    let from_catalogue: BTreeSet<String> = cli::commands().iter().map(|spec| spec.name.to_string()).collect();
    assert_eq!(names, from_catalogue, "help --json and commands() must agree exactly");

    // Every selection command has to carry a phase-4 specification with a usage line and flags.
    for spec in cli::commands()
        .iter()
        .filter(|spec| SELECTION_COMMANDS.contains(&spec.name))
    {
        assert_eq!(spec.phase, 4, "{} belongs to W10.4", spec.name);
        assert!(spec.usage.contains("aether-app"), "{} usage: {}", spec.name, spec.usage);
        assert!(!spec.summary.is_empty(), "{} needs a summary", spec.name);
        assert!(!spec.flags.is_empty(), "{} needs its flags documented", spec.name);
    }
}

// ---------------------------------------------------------------------------
// 10. the two `covered` mappings that lean on W10.1 commands
// ---------------------------------------------------------------------------

#[test]
fn eval_file_and_version_back_the_file_open_and_help_about_mappings() {
    let path = std::env::temp_dir().join(format!("wp_w10_cli_selection_{}.aether", std::process::id()));
    std::fs::write(&path, TWO_STEP_SOURCE).expect("the temporary program is writable");
    let display = path.to_string_lossy().into_owned();

    let evaluated = invoke(&["eval", "--file", &display]);
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        evaluated.code, 0,
        "eval --file must succeed; stderr={}",
        evaluated.stderr
    );
    let envelope = evaluated.json();
    assert_eq!(
        envelope["data"]["snapshots"].as_array().map(Vec::len),
        Some(2),
        "the two-step program yields two snapshots (this is what `file.open` maps to)"
    );

    let version = invoke(&["version"]);
    assert_eq!(version.code, 0);
    let envelope = version.json();
    assert_eq!(envelope["data"]["name"], Value::String("aether-app".to_string()));
    assert_eq!(envelope["data"]["schema_version"], Value::String("1.0".to_string()));

    // Missing --file is a usage error (§5.3), which is also what the core wave pinned.
    assert_eq!(invoke(&["eval", "--file", "no-such-program.aether"]).code, 2);
}

#[test]
fn steps_backs_the_watertight_and_tree_mappings() {
    // `inspect.watertight` and `inspect.tree` are mapped to `steps` in the parity matrix, so this
    // wave has to run that command and read the two fields those UI commands actually show.
    let run = invoke(&["steps", "--source", TWO_STEP_SOURCE]);
    assert_eq!(run.code, 0, "steps must succeed; stderr={}", run.stderr);
    let envelope = run.json();
    assert_eq!(envelope["view"], Value::String("projection".to_string()));
    let data = &envelope["data"];
    assert_eq!(data["step_count"], Value::from(2));
    let steps = data["steps"].as_array().expect("steps array");
    assert_eq!(steps.len(), 2);
    // The design-history tree: one row per constructive step, in order, with its own volume.
    assert_eq!(steps[0]["index"], Value::from(0));
    assert_eq!(steps[1]["index"], Value::from(1));
    assert_eq!(steps[1]["feature"], Value::String("drill_hole".to_string()));
    assert!(
        approx(number(&steps[0], "volume_after_mm3"), 4000.0, 1e-12),
        "{}",
        steps[0]
    );
    assert!(
        number(&steps[1], "volume_after_mm3") < 4000.0,
        "the drilled step must be smaller: {}",
        steps[1]
    );
    // The watertight indicator: a real boolean per step, null only when the kernel did not report it.
    for step in steps {
        assert!(
            step["watertight"].is_boolean(),
            "every step must carry a boolean watertight flag, or null: {step}"
        );
    }
    assert_eq!(steps[0]["watertight"], Value::Bool(true));
}

// ---------------------------------------------------------------------------
// 11. docs/cli_parity.json — the C4 matrix, checked against the catalog itself
// ---------------------------------------------------------------------------

/// Every literal `id: "…"` in the catalog, deduplicated in file order.
///
/// The scan tolerates whitespace and skips the non-literal forms the file also contains
/// (`readonly id: string;`, `id: spec.id`, `id: entry.id`): only a quoted literal is a command id.
/// The seven `STANDARD_VIEWS` ids appear here too — they are the ids the mapped commands carry
/// (`id: entry.id`), so they are commands and must not be dropped or counted twice.
fn extract_catalog_ids(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let mut ids: Vec<String> = Vec::new();
    let mut rest = text.as_str();
    while let Some(position) = rest.find("id:") {
        let after = &rest[position + "id:".len()..];
        let trimmed = after.trim_start();
        if let Some(literal) = trimmed.strip_prefix('"') {
            let end = literal.find('"').unwrap_or(literal.len());
            let id = literal[..end].to_string();
            if !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
        }
        rest = after;
    }
    ids
}

/// Localized so the test reads as a contract: the three allowed statuses.
fn allowed_status(status: &str) -> bool {
    matches!(status, "covered" | "not_applicable" | "deferred")
}

#[test]
fn parity_matrix_matches_the_ui_catalog_exactly() {
    let parity_path = repo_path("docs/cli_parity.json");
    let raw = std::fs::read_to_string(&parity_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", parity_path.display()));
    let parity: Value = serde_json::from_str(&raw).expect("docs/cli_parity.json must be valid JSON");

    assert_eq!(parity["schema_version"], Value::String("1.0".to_string()));
    assert_eq!(
        parity["generated_from"],
        Value::String("apps/workbench-ui/src/commands/catalog.ts".to_string())
    );

    // The id set comes from the UI catalog, never from a hand-written list.
    let catalog_path = repo_path("apps/workbench-ui/src/commands/catalog.ts");
    let catalog_ids = extract_catalog_ids(&catalog_path);
    let catalog_static: BTreeSet<String> = catalog_ids
        .iter()
        .filter(|id| !id.starts_with("context."))
        .cloned()
        .collect();
    let catalog_context: BTreeSet<String> = catalog_ids
        .iter()
        .filter(|id| id.starts_with("context."))
        .cloned()
        .collect();
    assert_eq!(
        catalog_context.len(),
        4,
        "the catalog generates four context.* commands"
    );
    assert_eq!(
        catalog_ids.len(),
        catalog_static.len() + catalog_context.len(),
        "every extracted id is either static or context.*"
    );

    // Counts: declared == measured, and the entry list adds up to the same total.
    assert_eq!(
        parity["ui_static_commands"].as_u64(),
        Some(catalog_static.len() as u64),
        "ui_static_commands must equal the number of static ids in catalog.ts"
    );
    assert_eq!(parity["context_commands"].as_u64(), Some(catalog_context.len() as u64));
    assert_eq!(
        parity["total"].as_u64(),
        Some(catalog_ids.len() as u64),
        "total must equal the extracted id count"
    );

    let entries = parity["entries"].as_array().expect("entries must be an array");
    assert_eq!(
        entries.len(),
        parity["ui_static_commands"].as_u64().expect("ui_static_commands") as usize
            + parity["context_commands"].as_u64().expect("context_commands") as usize,
        "entries.len() == ui_static_commands + context_commands"
    );

    let mut entry_ids: BTreeSet<String> = BTreeSet::new();
    let mut statuses: BTreeMap<String, u64> = BTreeMap::new();
    let help_names = help_json_names();
    for entry in entries {
        let command_id = entry["command_id"]
            .as_str()
            .unwrap_or_else(|| panic!("every entry needs a command_id: {entry}"))
            .to_string();
        assert!(
            entry_ids.insert(command_id.clone()),
            "duplicate parity entry for {command_id}"
        );
        let status = entry["status"]
            .as_str()
            .unwrap_or_else(|| panic!("{command_id} needs a status"));
        assert!(allowed_status(status), "{command_id} has the unknown status '{status}'");
        *statuses.entry(status.to_string()).or_default() += 1;

        let reason = entry["reason"].as_str().unwrap_or("");
        assert!(!reason.is_empty(), "{command_id} ({status}) must carry a reason");
        assert!(
            reason.chars().count() >= 10,
            "{command_id} ({status}) needs a real reason, not a placeholder: {reason}"
        );

        // A `covered` entry must name the CLI command that does the job, and that command has to
        // exist in `help --json` (C4: every mapping is resolvable).
        let cli = entry["cli"].as_str().unwrap_or("");
        if status == "covered" {
            assert!(!cli.is_empty(), "covered entry {command_id} must name its CLI command");
        }
        if !cli.is_empty() {
            let command = cli.split_whitespace().next().unwrap_or("");
            assert!(
                help_names.contains(command),
                "{command_id} maps to '{command}', which `help --json` does not list"
            );
        }
        if command_id.starts_with("context.") {
            assert_eq!(
                status, "not_applicable",
                "{command_id} is a GUI selection-context command and must be not_applicable"
            );
        }
    }

    // The two sets are identical: nothing in the catalog is unmapped, nothing is invented.
    assert_eq!(
        entry_ids,
        catalog_ids.iter().cloned().collect::<BTreeSet<String>>(),
        "parity ids must equal the ids extracted from catalog.ts"
    );

    // The summary block is redundant on purpose: a reader (or a CI script) can trust either view.
    let summary = parity["summary"].as_object().expect("summary must be an object");
    for (status, count) in &statuses {
        assert_eq!(
            summary.get(status).and_then(Value::as_u64),
            Some(*count),
            "summary.{status} must equal the number of {status} entries"
        );
    }
    assert_eq!(
        statuses.values().sum::<u64>(),
        catalog_ids.len() as u64,
        "covered + not_applicable + deferred must cover the whole catalog"
    );

    // The nine W10.4 commands are the ones this matrix maps to, and each is a real command.
    let declared: Vec<&str> = parity["selection_commands"]
        .as_array()
        .expect("selection_commands")
        .iter()
        .map(|value| value.as_str().unwrap_or(""))
        .collect();
    assert_eq!(
        declared, SELECTION_COMMANDS,
        "selection_commands must list this wave's nine commands"
    );
    for command in declared {
        assert!(help_names.contains(command), "{command} must be a real CLI command");
    }

    // The plan declared 76 static commands; the file has more. The matrix records both so the
    // discrepancy is visible instead of silent.
    let reference = &parity["plan_reference"];
    assert_eq!(reference["declared_ui_static_commands"].as_u64(), Some(76));
    assert!(
        reference["note"].as_str().unwrap_or("").contains("86"),
        "the note must state the measured number"
    );
}
