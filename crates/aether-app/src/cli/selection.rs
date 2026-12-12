//! W10.4 — the selection-state command face: `params`, `rollback`, `measure`, `mass`, `dfm`,
//! `interference`, `audit`, `anchors`, `scan`.
//!
//! Scope (`docs/CLI_PLAN.md` §4.5): every GUI command that depends on *the current selection* gets
//! explicit, equivalent parameters instead (`--from/--to`, `--faces`, `--id`, `--density`,
//! `--process`, `--table/--ranges`), so the four `context.*` commands can be declared
//! `not_applicable` with a reason instead of being silently lost.
//!
//! What this module may and may not do:
//!
//! * **It adds no geometry logic.** Every number travels from exactly one kernel entry: a route this
//!   crate already serves (`POST /api/evaluate`, `POST /api/scan`, `GET/POST/DELETE /api/anchors`) or
//!   one MCP tool over `POST /api/mcp` (D-CLI-2: the CLI answers from the same function the WebUI
//!   answers from). Re-computing a distance or a mass here would be a second source of truth.
//! * **A refusal is a refusal.** Kernel 4xx / JSON-RPC errors / `supported: false` results become
//!   exit 3 with the kernel's own sentence in `error.reason` — never an empty array dressed up as a
//!   success (see `interference` and `rollback`, the two commands whose capability the kernel really
//!   does not expose; both refusals name the missing route/tool and are backed by a measurement).
//! * **A derivation says so.** `data` is the kernel's payload with the MCP `content` text mirror
//!   removed (the same thing the HTTP product routes do, e.g. `POST /api/scan`), nothing else.
//!
//! Exit codes stay the frozen §5.3 API: 0 ok, 2 usage, 3 refusal, 4 kernel fault, 5 io.
//!
//! One deliberate nuance: a capability the kernel simply does not have is answered with status `501`
//! (Not Implemented — literally true) carrying `error.kind: "refused"` and exit 3. §5.3 maps 5xx to
//! exit 4 ("the kernel faulted"), which is not what happened here: the request was understood and the
//! answer is that no such entry exists, so the exit code follows `kind`, not the numeric status.

#![allow(clippy::result_large_err)]

use serde_json::{json, Value};

use super::{read_source, CliContext, CliOutcome, CommandSpec, Invocation};

pub(super) const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        name: "params",
        summary: "Evaluate the program, then list the parsed `@param` declarations with their current values, ranges and units (MCP tool aether_inspect_ast_and_params), plus the tolerance model, the inspection plan and the PMI subset — the CLI twin of the GUI parameter/tolerance inspector.",
        usage: "aether-app params (--source \"<dsl>\" | --source - | --file <path>) [--pretty|--compact]",
        flags: &["source", "file", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "rollback",
        summary: "Refused explicitly: the kernel has no 'make constructive step N the final solid' route. aether_rollback_to_feature only moves the timeline cursor (active_step_index), so every solid-reading tool still reports the last step; the measured reason is in error.reason and the missing route in error.detail. Use `snapshot <n>` for that step's own mesh.",
        usage: "aether-app rollback <step> (--source \"<dsl>\" | --source - | --file <path>)",
        flags: &["source", "file", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "measure",
        summary: "Distance between two explicit points (MCP tool aether_measure_spatial_distance). The GUI selects geometry with the mouse; the CLI takes coordinates, so the same measurement needs no viewport. Face-pair minimum distance is refused explicitly: no route or tool measures a face pair.",
        usage: "aether-app measure --from <x,y,z> --to <x,y,z>   |   aether-app measure --faces <a,b> (refused: no kernel route)   [--pretty|--compact]",
        flags: &["from", "to", "faces", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "mass",
        summary: "Evaluate the program, then report mass properties of the active solid (MCP tool aether_mass_properties): volume mm3, centroid mm, density kg/m3 with its source, mass kg, and the world-origin inertia tensor where the backend integrates it. --density overrides the workspace material for this report.",
        usage: "aether-app mass (--source \"<dsl>\" | --source - | --file <path>) [--density <kg/m3>] [--pretty|--compact]",
        flags: &["source", "file", "density", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "dfm",
        summary: "Evaluate the program, then run the manufacturability audit (MCP tool aether_check_dfm_manufacturability) on the active step: process, per-violation rows, tolerance-band findings and an optional worst-case clearance request.",
        usage: "aether-app dfm (--source \"<dsl>\" | --source - | --file <path>) [--process Cnc3Axis|InjectionMolding] [--pretty|--compact]",
        flags: &["source", "file", "process", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "interference",
        summary: "Refused explicitly: the kernel's interference query is library-only (aether_assembly::interference::interference_report) and neither /api/* nor the 29 MCP tools expose it, so multi-body interference cannot be reported through the allowed channel. No empty clash list is ever returned.",
        usage: "aether-app interference (--source \"<dsl>\" | --source - | --file <path>)   (always refused, exit 3)",
        flags: &["source", "file", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "audit",
        summary: "Evaluate the program, then run the geometry-health audit over the whole timeline (MCP tool aether_audit_geometry_health): issues with their step, watertight/non-manifold/sliver findings, fillet request-vs-measured checks, and the construction-tool steps that were deliberately not judged as parts.",
        usage: "aether-app audit (--source \"<dsl>\" | --source - | --file <path>) [--pretty|--compact]",
        flags: &["source", "file", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "anchors",
        summary: "Spatial-anchor channel: `anchors list` reads the host-registered anchors (MCP tool aether_get_spatial_anchors, an honest empty list when none exist), `anchors add` registers one through POST /api/anchors with explicit ids/picks, `anchors remove` deletes one through DELETE /api/anchors/<id>. The GUI brush is replaced by explicit parameters.",
        usage: "aether-app anchors list   |   aether-app anchors add --id <anchor_id> --feature <feature_name> --faces <2,7> --normal <nx,ny,nz> [--edges <5>] [--stroke <x,y,z;x,y,z>] [--selector <text>] [--note <text>]   |   aether-app anchors remove --id <anchor_id>",
        flags: &[
            "id", "feature", "faces", "edges", "stroke", "selector", "note", "normal", "json", "pretty", "compact",
        ],
        phase: 4,
    },
    CommandSpec {
        name: "scan",
        summary: "Design-table / parameter-range sweep over the program (POST /api/scan = MCP tool aether_parameter_sweep): per-configuration volume, area, centroid, bbox, mass; one bad row carries its own error and the batch still completes. A sweep with neither --table nor --ranges is refused by the kernel with its own sentence.",
        usage: "aether-app scan (--source \"<dsl>\" | --source - | --file <path>) (--table <json|@file> | --ranges <json|@file>) [--pretty|--compact]",
        flags: &["source", "file", "table", "ranges", "json", "pretty", "compact"],
        phase: 4,
    },
];

pub(super) fn dispatch(command: &str, inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    match command {
        "params" => params(inv, ctx),
        "rollback" => rollback(inv),
        "measure" => measure(inv, ctx),
        "mass" => mass(inv, ctx),
        "dfm" => dfm(inv, ctx),
        "interference" => interference(inv),
        "audit" => audit(inv, ctx),
        "anchors" => anchors(inv, ctx),
        "scan" => scan(inv, ctx),
        other => CliOutcome::usage(format!("command '{other}' is not implemented by the selection module")),
    }
}

// ---------------------------------------------------------------------------
// params / mass / dfm / audit — evaluate, then ask one MCP tool
// ---------------------------------------------------------------------------

/// `params`: evaluate the program, then read the parsed AST parameters.
///
/// The parameter *values* come from the AST tool, not from this module: `to_ui_parameters()` reports
/// the declared default of each `@param` (name/group/value/min/max/step/unit/tolerances), which is
/// exactly what the GUI parameter panel shows.
fn params(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    if let Err(outcome) = evaluate_source(inv, ctx) {
        return outcome;
    }
    match mcp_call(ctx, "aether_inspect_ast_and_params", json!({})) {
        Ok(result) => CliOutcome::ok(result),
        Err(outcome) => outcome,
    }
}

/// `mass`: evaluate, then read the kernel's mass properties (optionally at an explicit density).
fn mass(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let mut arguments = json!({});
    match inv.value("density") {
        Some(raw) => match raw.parse::<f64>() {
            Ok(density) if density.is_finite() && density > 0.0 => {
                arguments["density_kg_m3"] = json!(density);
            }
            Ok(density) => {
                return CliOutcome::usage(format!(
                    "--density {density} is not a usable material density: it must be a finite value > 0 in kg/m^3"
                ));
            }
            Err(_) => {
                return CliOutcome::usage(format!(
                    "--density '{raw}' is not a number; pass e.g. --density 7850 for steel"
                ));
            }
        },
        // `--density` with nothing attached: the token after it was either missing or a `-…` token
        // (the parser keeps a negative *number* positional, so `--density -5` lands here). Saying so
        // is better than silently falling back to the workspace material.
        None if inv.has("density") => {
            return CliOutcome::usage(
                "--density needs a value in kg/m^3: write `--density 2700` (a negative value must be \
                 attached, e.g. `--density=-2700`, or it is read as a separate positional)",
            );
        }
        None => {}
    }
    if let Err(outcome) = evaluate_source(inv, ctx) {
        return outcome;
    }
    match mcp_call(ctx, "aether_mass_properties", arguments) {
        Ok(result) => CliOutcome::ok(result),
        Err(outcome) => outcome,
    }
}

/// `dfm`: evaluate, then run the manufacturability audit on the active step.
///
/// `--process` is passed through verbatim: an unknown process name is refused by the kernel with the
/// list of accepted values, which is better than a second copy of that list here.
fn dfm(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let arguments = json!({ "process": inv.value("process").unwrap_or("Cnc3Axis") });
    if let Err(outcome) = evaluate_source(inv, ctx) {
        return outcome;
    }
    match mcp_call(ctx, "aether_check_dfm_manufacturability", arguments) {
        Ok(result) => CliOutcome::ok(result),
        Err(outcome) => outcome,
    }
}

/// `audit`: evaluate, then audit the whole constructive timeline.
fn audit(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    if let Err(outcome) = evaluate_source(inv, ctx) {
        return outcome;
    }
    match mcp_call(ctx, "aether_audit_geometry_health", json!({})) {
        Ok(result) => CliOutcome::ok(result),
        Err(outcome) => outcome,
    }
}

// ---------------------------------------------------------------------------
// rollback / interference — capabilities the kernel does not expose
// ---------------------------------------------------------------------------

/// `rollback <step>`: **refused**, because the kernel cannot do what the name promises.
///
/// `aether_rollback_to_feature` sets `active_step_index` and nothing else: `active_view`, the mass
/// properties, the analyst channels and the exports read `last_final_handle`, so after a rollback
/// they still answer for the *last* step. Measured on a 2-step `box |> drill_hole` program:
/// `apply_code_patch` → `rollback_to_feature(0)` → `mass_properties` returned 3803.65 mm^3 (the
/// final solid) while step 0's own `volume_after_mm3` is 4000 mm^3.
///
/// W10.4 asked for "the step's solid as the final result". Reporting the cursor move as a rollback
/// would be exactly the kind of success-that-did-not-happen this wave forbids, so the command names
/// what exists instead: `snapshot <step>` writes that step's own mesh.
fn rollback(inv: &Invocation) -> CliOutcome {
    let Some(raw_step) = inv.positional(0) else {
        return CliOutcome::usage(
            "rollback needs a step index: `aether-app rollback <step> (--source \"<dsl>\" | --file <path>)`",
        );
    };
    if raw_step.parse::<usize>().is_err() {
        return CliOutcome::usage(format!("step index '{raw_step}' is not a non-negative integer"));
    }
    CliOutcome::refused(
        501,
        "the kernel cannot make a constructive step the final result: aether_rollback_to_feature only \
         moves the timeline cursor (active_step_index), while every solid-reading tool and the exports \
         read last_final_handle, so after a rollback they still answer for the last step (measured: \
         rollback to step 0 of a box+drill_hole program left aether_mass_properties at 3803.65 mm^3, \
         the final solid, while step 0's volume_after_mm3 is 4000 mm^3)",
        Some(
            "内核未暴露该路由/工具：/api/* 没有 'evaluate up to step N' 的路由，29 个 MCP 工具也没有把它变成最终 \
             solid 的入口。可用替代：`aether-app snapshot <step> --source ... --out <path>` 取该步自己的网格；\
             `eval --source` 的 snapshots[i].volume_after_mm3 是该步的体积读数"
                .to_string(),
        ),
    )
}

/// `interference`: **refused**, because the query is library-only.
///
/// `aether_assembly::interference::interference_report` exists (narrow-phase solid-to-solid queries),
/// but no `/api/*` route and none of the 29 MCP tools reach it — the GUI command says the same thing
/// (`enabled: false`, `statusKind: "library-only"`, `cmd.disabled.interferenceLibraryOnly`). An empty
/// clash list would read as "no interference", which is a verdict nobody computed.
fn interference(_inv: &Invocation) -> CliOutcome {
    CliOutcome::refused(
        501,
        "the kernel exposes no interference query: multi-body interference is library-only \
         (aether_assembly::interference::interference_report) and neither /api/* nor the 29 MCP tools \
         reach it, so no interference verdict or clash list can be reported through the allowed channel \
         (HTTP routes / POST /api/mcp only)",
        Some(
            "内核未暴露该路由/工具：/api/* 无 interference 路由；29 个 MCP 工具无 interference/clearance 工具\
             （aether_check_dfm_manufacturability 只做工艺与公差审查，不做多体干涉）。UI 侧同名命令本身是 \
             enabled:false / library-only，此处如实拒绝而不是返回空 clashes[]"
                .to_string(),
        ),
    )
}

// ---------------------------------------------------------------------------
// measure
// ---------------------------------------------------------------------------

/// `measure`: two-point distance, with the GUI's mouse pick replaced by explicit coordinates.
///
/// `--faces a,b` is refused rather than approximated: `aether_measure_spatial_distance` takes two
/// points, and no route measures a face pair (the GUI's `context.faces.minDistance` is pending for
/// the same reason). A centroid-difference stand-in would be a different quantity under the same name.
fn measure(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let from = inv.value("from");
    let to = inv.value("to");
    let faces = inv.value("faces");

    if faces.is_some() && (from.is_some() || to.is_some()) {
        return CliOutcome::usage(
            "--faces and --from/--to are mutually exclusive: pass either two explicit points or a face pair",
        );
    }
    if let Some(faces) = faces {
        return CliOutcome::refused(
            501,
            format!(
                "the kernel cannot measure a face pair: no /api/* route and no MCP tool takes two face ids and \
                 returns their minimum distance (--faces {faces} was not measured)"
            ),
            Some(
                "内核未暴露该路由/工具：aether_measure_spatial_distance 只接受两个显式 point_a/point_b；面-面最小距离在 \
                 UI 侧同样只是 pending（context.faces.minDistance 需要 G3 测量工具）。请改用 --from/--to 给两点坐标"
                    .to_string(),
            ),
        );
    }
    let (Some(from), Some(to)) = (from, to) else {
        return CliOutcome::usage(
            "measure needs two explicit points: `aether-app measure --from <x,y,z> --to <x,y,z>` \
             (`--faces a,b` is refused: the kernel has no face-pair distance)",
        );
    };
    let point_a = match parse_point(from, "--from") {
        Ok(point) => point,
        Err(outcome) => return outcome,
    };
    let point_b = match parse_point(to, "--to") {
        Ok(point) => point,
        Err(outcome) => return outcome,
    };
    match mcp_call(
        ctx,
        "aether_measure_spatial_distance",
        json!({ "point_a": point_a, "point_b": point_b }),
    ) {
        Ok(result) => CliOutcome::ok(result),
        Err(outcome) => outcome,
    }
}

/// Parse `x,y,z` into a three-element array. Anything else is a usage error that quotes the token.
fn parse_point(raw: &str, flag: &str) -> Result<[f64; 3], CliOutcome> {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return Err(CliOutcome::usage(format!(
            "{flag} '{raw}' must be three comma-separated numbers: {flag} 0,0,0"
        )));
    }
    let mut point = [0.0_f64; 3];
    for (index, part) in parts.iter().enumerate() {
        match part.parse::<f64>() {
            Ok(value) if value.is_finite() => point[index] = value,
            Ok(_) => {
                return Err(CliOutcome::usage(format!(
                    "{flag} '{raw}' carries a non-finite coordinate '{part}'"
                )))
            }
            Err(_) => {
                return Err(CliOutcome::usage(format!(
                    "{flag} '{raw}' carries '{part}', which is not a number"
                )))
            }
        }
    }
    Ok(point)
}

// ---------------------------------------------------------------------------
// anchors
// ---------------------------------------------------------------------------

/// `anchors <list|add|remove>`: the same anchor list the workbench viewport writes.
///
/// There is exactly one store (`McpWorkspaceState::spatial_anchors`): `list` reads it through the MCP
/// tool, `add`/`remove` write it through `POST /api/anchors` and `DELETE /api/anchors/<id>`. The GUI's
/// brush stroke is replaced by explicit picks (`--faces/--edges/--stroke/--normal`), and every field
/// the contract requires is either given on the command line or refused — no fabricated provenance.
fn anchors(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    match inv.positional(0) {
        Some("list") => match mcp_call(ctx, "aether_get_spatial_anchors", json!({})) {
            Ok(result) => CliOutcome::ok(result),
            Err(outcome) => outcome,
        },
        Some("add") => anchors_add(inv, ctx),
        Some("remove") | Some("delete") => anchors_remove(inv, ctx),
        Some(other) => CliOutcome::usage(format!(
            "unknown anchors action '{other}': use `anchors list`, `anchors add …` or `anchors remove --id <anchor_id>`"
        )),
        None => CliOutcome::usage(
            "anchors needs an action: `anchors list` | `anchors add --id <id> --feature <name> --faces <2,7> \
             --normal <nx,ny,nz>` | `anchors remove --id <id>`",
        ),
    }
}

fn anchors_add(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let Some(anchor_id) = inv.value("id") else {
        return CliOutcome::usage("anchors add needs --id <anchor_id> (the anchor's identity)");
    };
    let Some(feature) = inv.value("feature") else {
        return CliOutcome::usage("anchors add needs --feature <feature_name> (the feature the anchor points at)");
    };
    let Some(faces) = inv.value("faces") else {
        return CliOutcome::usage(
            "anchors add needs --faces <a,b,...> (the picked face ids; the contract requires the array)",
        );
    };
    let faces = match parse_ids(faces, "--faces") {
        Ok(ids) => ids,
        Err(outcome) => return outcome,
    };
    let edges = match inv.value("edges").map(|raw| parse_ids(raw, "--edges")).transpose() {
        Ok(ids) => ids.unwrap_or_default(),
        Err(outcome) => return outcome,
    };
    let Some(normal) = inv.value("normal") else {
        return CliOutcome::usage(
            "anchors add needs --normal <nx,ny,nz>: the anchor's surface normal is a selection fact, and \
             inventing a default would fabricate provenance",
        );
    };
    let normal = match parse_point(normal, "--normal") {
        Ok(point) => point,
        Err(outcome) => return outcome,
    };
    let stroke = match inv
        .value("stroke")
        .map(|raw| parse_point_list(raw, "--stroke"))
        .transpose()
    {
        Ok(points) => points.unwrap_or_default(),
        Err(outcome) => return outcome,
    };

    let body = json!({
        "anchor_id": anchor_id,
        "target_feature_name": feature,
        "picked_face_ids": faces,
        "picked_edge_ids": edges,
        "brush_stroke_world_pts": stroke,
        "local_normal": normal,
        "inferred_semantic_selector": inv.value("selector").unwrap_or(""),
        "user_prompt_note": inv.value("note").unwrap_or(""),
    });
    let encoded = match serde_json::to_vec(&body) {
        Ok(encoded) => encoded,
        Err(error) => return CliOutcome::kernel(format!("cannot encode the anchor body: {error}")),
    };
    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", "/api/anchors", &encoded);
    match kernel_json(status, &response) {
        Ok(value) => CliOutcome::ok_status(status, value),
        Err(outcome) => outcome,
    }
}

fn anchors_remove(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let Some(anchor_id) = inv.value("id").or_else(|| inv.positional(1)) else {
        return CliOutcome::usage("anchors remove needs --id <anchor_id>");
    };
    if anchor_id.is_empty() {
        return CliOutcome::usage("anchors remove needs a non-empty --id <anchor_id>");
    }
    let path = format!("/api/anchors/{}", percent_encode_segment(anchor_id));
    let (status, _content_type, response) = ctx.backend().dispatch_http("DELETE", &path, b"");
    match kernel_json(status, &response) {
        Ok(value) => CliOutcome::ok_status(status, value),
        Err(outcome) => outcome,
    }
}

/// Parse `2,7,12` into ids. An empty string means "no ids" (the contract allows an empty array).
fn parse_ids(raw: &str, flag: &str) -> Result<Vec<u32>, CliOutcome> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let mut ids = Vec::new();
    for part in trimmed.split(',') {
        match part.trim().parse::<u32>() {
            Ok(id) => ids.push(id),
            Err(_) => {
                return Err(CliOutcome::usage(format!(
                    "{flag} '{raw}' carries '{}', which is not a non-negative integer id",
                    part.trim()
                )))
            }
        }
    }
    Ok(ids)
}

/// Parse `x,y,z;x,y,z` into world points (the explicit stand-in for the viewport brush stroke).
fn parse_point_list(raw: &str, flag: &str) -> Result<Vec<[f64; 3]>, CliOutcome> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let mut points = Vec::new();
    for (index, chunk) in trimmed.split(';').enumerate() {
        let chunk = chunk.trim();
        if chunk.is_empty() {
            return Err(CliOutcome::usage(format!(
                "{flag} '{raw}' has an empty point at position {index}"
            )));
        }
        points.push(parse_point(chunk, flag)?);
    }
    Ok(points)
}

/// Percent-encode one path segment the way `encodeURIComponent` does for the viewport's anchor ids
/// (`@SpatialAnchor_01` → `%40SpatialAnchor_01`); the route percent-decodes the segment before it is
/// matched against the anchor identity.
fn percent_encode_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if unreserved {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

// ---------------------------------------------------------------------------
// scan
// ---------------------------------------------------------------------------

/// `scan`: the design-table / parameter-range sweep (`POST /api/scan`, MCP `aether_parameter_sweep`).
///
/// `--table` and `--ranges` are two encodings of the same sweep, so passing both is a usage error and
/// passing neither is left to the kernel, which refuses it with its own sentence (an empty sweep is
/// not reported as zero configurations).
fn scan(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let table = inv.value("table");
    let ranges = inv.value("ranges");
    if table.is_some() && ranges.is_some() {
        return CliOutcome::usage("--table and --ranges are mutually exclusive: they are two encodings of one sweep");
    }
    let source = match read_source(inv) {
        Ok(source) => source,
        Err(outcome) => return outcome,
    };
    let mut request = json!({ "source_code": source });
    if let Some(raw) = table {
        match parse_json_argument(raw, "--table") {
            Ok(value) => request["table"] = value,
            Err(outcome) => return outcome,
        }
    }
    if let Some(raw) = ranges {
        match parse_json_argument(raw, "--ranges") {
            Ok(value) => request["ranges"] = value,
            Err(outcome) => return outcome,
        }
    }
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => return CliOutcome::kernel(format!("cannot encode the /api/scan request body: {error}")),
    };
    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", "/api/scan", &body);
    match kernel_json(status, &response) {
        Ok(value) => CliOutcome::ok_status(status, value),
        Err(outcome) => outcome,
    }
}

/// A JSON argument given inline, or as `@<path>` (so a long design table does not have to be quoted
/// into a shell). Malformed JSON is a usage error naming the flag.
fn parse_json_argument(raw: &str, flag: &str) -> Result<Value, CliOutcome> {
    let trimmed = raw.trim();
    let (text, origin) = match trimmed.strip_prefix('@') {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => (text, format!("@{path}")),
            Err(error) => return Err(CliOutcome::usage(format!("cannot read {flag} file `{path}`: {error}"))),
        },
        None => (trimmed.to_string(), flag.to_string()),
    };
    serde_json::from_str(&text).map_err(|error| {
        CliOutcome::usage(format!(
            "{origin} is not valid JSON ({error}); pass e.g. --table '{{\"w\": [10, 20]}}' or --ranges '{{\"w\": {{\"min\": 10, \"max\": 30, \"steps\": 3}}}}'"
        ))
    })
}

// ---------------------------------------------------------------------------
// Kernel plumbing: /api/evaluate, /api/mcp
// ---------------------------------------------------------------------------

/// One `POST /api/evaluate` round trip for the commands that need an evaluated workspace.
///
/// A kernel refusal (syntax error, infeasible feature, …) is returned as the command's own outcome so
/// the caller sees the kernel's sentence verbatim; nothing downstream runs on an unevaluated state.
fn evaluate_source(inv: &Invocation, ctx: &mut CliContext) -> Result<Value, CliOutcome> {
    let source = read_source(inv)?;
    let request = json!({ "source_code": source, "include_mesh": false });
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => {
            return Err(CliOutcome::kernel(format!(
                "cannot encode the /api/evaluate request body: {error}"
            )))
        }
    };
    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", "/api/evaluate", &body);
    kernel_json(status, &response)
}

/// One JSON-RPC `tools/call` over `POST /api/mcp` — the very entry `--mcp-stdio` and the WebUI use.
///
/// Three failure shapes are kept apart, because they need different fixes:
/// * HTTP not 2xx → [`kernel_json`]'s refusal/fault (the route's own complaint);
/// * a JSON-RPC `error` object (the tool raised) → refusal, `reason` = the kernel's message verbatim;
/// * `result.supported == false` (the tool declined) → refusal with the tool's `reason` and its
///   actionable `hint`. None of them is ever turned into an empty success payload.
fn mcp_call(ctx: &mut CliContext, tool: &str, arguments: Value) -> Result<Value, CliOutcome> {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": tool, "arguments": arguments },
    });
    let body = match serde_json::to_vec(&request) {
        Ok(body) => body,
        Err(error) => {
            return Err(CliOutcome::kernel(format!(
                "cannot encode the /api/mcp request for {tool}: {error}"
            )))
        }
    };
    let (status, _content_type, response) = ctx.backend().dispatch_http("POST", "/api/mcp", &body);
    let value = kernel_json(status, &response)?;

    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("the kernel's JSON-RPC error carried no message");
        let code = error
            .get("code")
            .map(|code| code.to_string())
            .unwrap_or_else(|| "null".to_string());
        return Err(CliOutcome::refused(
            422,
            message,
            Some(format!("tool={tool} jsonrpc_error_code={code}")),
        ));
    }

    let mut result = match value.get("result") {
        Some(result) if !result.is_null() => result.clone(),
        _ => {
            return Err(CliOutcome::kernel(format!(
                "{tool} returned a JSON-RPC response with neither a result nor an error"
            )))
        }
    };
    if result.get("supported").and_then(Value::as_bool) == Some(false) {
        let reason = result
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("the tool reported supported=false without a reason");
        let hint = result.get("hint").and_then(Value::as_str).map(str::to_string);
        return Err(CliOutcome::refused(
            422,
            reason,
            Some(match hint {
                Some(hint) => format!("tool={tool} hint: {hint}"),
                None => format!("tool={tool}"),
            }),
        ));
    }
    // The MCP text mirror duplicates the payload; the HTTP product routes drop it for the same
    // reason (`POST /api/scan` in `server.rs` removes `content` before answering).
    if let Some(map) = result.as_object_mut() {
        map.remove("content");
    }
    Ok(result)
}

/// Map one kernel HTTP answer onto the outcome contract (§5.3): 2xx → the kernel's JSON, 4xx →
/// refusal (exit 3), 5xx → kernel fault (exit 4). A non-JSON body is a kernel fault, never a
/// silent success.
fn kernel_json(status: u16, body: &[u8]) -> Result<Value, CliOutcome> {
    let value: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(error) => {
            let preview: String = String::from_utf8_lossy(body).chars().take(200).collect();
            return Err(CliOutcome::kernel(format!(
                "the kernel answered HTTP {status} with a body that is not JSON ({error}); first bytes: {preview:?}"
            )));
        }
    };
    if (200..300).contains(&status) {
        return Ok(value);
    }
    let reason = value
        .get("error")
        .and_then(Value::as_str)
        .or_else(|| value.get("reason").and_then(Value::as_str))
        .map(str::to_string)
        .unwrap_or_else(|| {
            let text = String::from_utf8_lossy(body).trim().to_string();
            if text.is_empty() {
                format!("the kernel answered HTTP {status} with an empty body")
            } else {
                text
            }
        });
    let mut outcome = if status >= 500 {
        CliOutcome::kernel(reason)
    } else {
        CliOutcome::refused(status, reason, None)
    };
    outcome.detail = Some(format!("kernel_status={status}"));
    Err(outcome)
}
