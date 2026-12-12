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
//!   success. `measure --faces` is a *real* channel since WP-18.2/M17 (`aether_measure_spatial_distance`
//!   with `face_a`/`face_b`, measured on the handle's exact B-Rep), and its kernel refusals (no solid,
//!   an unknown face id) still travel verbatim; `rollback` and `interference` are the same since
//!   WP-W10/K1, with their refusals (out-of-range step, unknown body name, single body) verbatim too.
//! * **A derivation says so.** `data` is the kernel's payload with the MCP `content` text mirror
//!   removed (the same thing the HTTP product routes do, e.g. `POST /api/scan`), nothing else. The one
//!   exception is deliberate and documented: when an interference report is *not* exact, `--pretty`
//!   adds a single `cli_interpretation` sentence (a `cli_`-prefixed key, so it can never be confused
//!   with a kernel field) because `--pretty` is the human channel; the machine form stays kernel-only.
//! * **The source is optional where the workspace is enough.** `mass`, `rollback` and `interference`
//!   evaluate `--source`/`--file` when one is given and otherwise answer from the workspace the
//!   process already holds (only ever non-empty inside `script`); an empty workspace is refused with
//!   the kernel's own sentence plus a CLI note naming the missing input — never a fabricated zero.
//!
//! Exit codes stay the frozen §5.3 API: 0 ok, 2 usage, 3 refusal, 4 kernel fault, 5 io.
//!
//! One deliberate nuance: a capability the kernel simply does not have is answered with status `501`
//! (Not Implemented — literally true) carrying `error.kind: "refused"` and exit 3. §5.3 maps 5xx to
//! exit 4 ("the kernel faulted"), which is not what happened here: the request was understood and the
//! answer is that no such entry exists, so the exit code follows `kind`, not the numeric status.

#![allow(clippy::result_large_err)]

use serde_json::{json, Value};

use super::{read_source, CliContext, CliOutcome, CommandSpec, Invocation, OutKind};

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
        summary: "Truncate the constructive timeline to step N and make that step's solid the workspace result (MCP tool aether_rollback_to_feature): the source is cut at the statement that carries step N, re-evaluated, and data reports rolled_back, source_truncated_to_bytes, source_span_end_byte, semicolon_synthesized, step_count and volume_after_mm3 verbatim. Rolling back to the last step is a legal no-op (rolled_back:false, exit 0); an out-of-range step is refused with the valid range. Without --source/--file the process workspace is rolled back (meaningful inside `script`).",
        usage: "aether-app rollback <step> [--source \"<dsl>\" | --source - | --file <path>] [--pretty|--compact]",
        flags: &["step", "source", "file", "json", "pretty", "compact"],
        phase: 4,
    },
    CommandSpec {
        name: "measure",
        summary: "Distance between two explicit points (MCP tool aether_measure_spatial_distance, `point_a`/`point_b`), or between two faces (`--faces <a>,<b>` → the same tool's `face_a`/`face_b` mode, measured on the handle's exact B-Rep by the owning backend's `min_distance_subshapes`). The GUI selects geometry with the mouse; the CLI takes explicit points or face ids, so the same measurement needs no viewport. A curved face forces an upper bound, which the payload states as `exact: false` plus `error_bound_mm`.",
        usage: "aether-app measure --from <x,y,z> --to <x,y,z>   |   aether-app measure --faces <a,b>   [--pretty|--compact]",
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
        summary: "Multi-body interference between the workspace's named `let` bodies (MCP tool aether_check_interference): every body is tessellated by its owning backend and aether_assembly::interference::interference_report's own fields are passed through unchanged (pairs, interference_volume_mm3, min_distance_mm, min_distance_pair, triangle_pairs, distance_accuracy). --parts a,b narrows the check to a named subset. An empty pairs list is a clearance verdict only when report.distance_accuracy is exact_triangle_mesh; a body the backend cannot mesh degrades the report (distance_accuracy partial_bbox_fallback plus a `degraded` flag) and --pretty then says so in cli_interpretation.",
        usage: "aether-app interference [--parts <a,b>] [--source \"<dsl>\" | --source - | --file <path>] [--pretty|--compact]",
        flags: &["parts", "source", "file", "json", "pretty", "compact"],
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
        "rollback" => rollback(inv, ctx),
        "measure" => measure(inv, ctx),
        "mass" => mass(inv, ctx),
        "dfm" => dfm(inv, ctx),
        "interference" => interference(inv, ctx),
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
///
/// `--source`/`--file` became optional in WP-W10/K2 so that a `script` can prove an earlier command's
/// effect: `[["eval","--source",SRC],["rollback","0"],["mass"]]` must read the rolled-back solid, and
/// a source-carrying `mass` would overwrite it by re-evaluating the whole program. A one-shot process
/// that omits the source has no workspace, so the kernel refuses with its own sentence ("no evaluated
/// solid is available to measure", exit 3) and `error.detail` names the missing input.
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
    let source_given = match evaluate_optional_source(inv, ctx) {
        Ok(source_given) => source_given,
        Err(outcome) => return outcome,
    };
    match mcp_call(ctx, "aether_mass_properties", arguments) {
        Ok(result) => CliOutcome::ok(result),
        Err(outcome) => annotate_missing_source(outcome, source_given),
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
// rollback / interference — two real kernel channels (WP-W10 / K1)
// ---------------------------------------------------------------------------

/// `rollback <step>`: truncate the constructive timeline to step N and make that step the workspace.
///
/// `aether_rollback_to_feature` used to only move `active_step_index` while every solid-reading tool
/// read `last_final_handle`, which is why this command could only refuse. K1 turned it into a real
/// truncation: the source is cut at step N's statement, re-evaluated, and *that* result becomes the
/// workspace, so `mass`, `dfm`, `audit` and the exports answer for step N. The payload's numbers are
/// the kernel's (`volume_after_mm3`, `source_truncated_to_bytes`, `source_span_end_byte`,
/// `semicolon_synthesized`, `step_count`, `rolled_back`, `note`) and are passed through untouched.
///
/// Two behaviours are successes, not errors: rolling back to the last step of an untruncated
/// workspace (`rolled_back: false`, a documented no-op) and rolling back to the step the workspace
/// already sits on (same). An out-of-range index is the kernel's own refusal and keeps its sentence.
fn rollback(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let raw_step = match (inv.positional(0), inv.value("step")) {
        (Some(positional), None) => positional,
        (None, Some(flag)) => flag,
        (Some(positional), Some(flag)) if positional == flag => positional,
        (Some(positional), Some(flag)) => {
            return CliOutcome::usage(format!(
                "rollback got two step indexes (positional '{positional}' and --step {flag}): pass one of them"
            ))
        }
        (None, None) => {
            return CliOutcome::usage(
                "rollback needs a step index: `aether-app rollback <step> [--source \"<dsl>\" | --file <path>]` \
                 (inside `script` the source may be omitted and the workspace is rolled back)",
            )
        }
    };
    let step = match raw_step.parse::<u64>() {
        Ok(step) => step,
        Err(_) => {
            return CliOutcome::usage(format!(
                "step index '{raw_step}' is not a non-negative integer (it is the 0-based index of a \
                 constructive step, as `steps` lists them)"
            ))
        }
    };
    let source_given = match evaluate_optional_source(inv, ctx) {
        Ok(source_given) => source_given,
        Err(outcome) => return outcome,
    };
    match mcp_call(ctx, "aether_rollback_to_feature", json!({ "step_index": step })) {
        Ok(result) => CliOutcome::ok(result),
        Err(outcome) => annotate_missing_source(outcome, source_given),
    }
}

/// `interference [--parts a,b]`: the assembly narrow phase over the workspace's named `let` bodies.
///
/// `aether_assembly::interference::interference_report` was library-only, so this command could only
/// refuse. K1 exposed it as `aether_check_interference`, which tessellates every named body through
/// its owning backend and passes the report through unchanged. Two honesty rules survive:
///
/// * an empty `pairs` list is a clearance verdict **only** when the pairs really were tested on exact
///   triangle meshes — the kernel reports that in `report.distance_accuracy`, and a body it could not
///   mesh degrades the whole report (`degraded:true` + `mesh_missing`). Both fields stay exactly as
///   the kernel emitted them; `--pretty` adds one `cli_interpretation` sentence so a human does not
///   read `pairs: []` as "no interference" when the meshes were missing;
/// * a single body, an unknown `--parts` name or a workspace with no named body is refused by the
///   kernel with its own sentence (exit 3) — a check nobody could run is never reported as clear.
fn interference(inv: &Invocation, ctx: &mut CliContext) -> CliOutcome {
    let mut arguments = json!({});
    match inv.value("parts") {
        Some(raw) => match parse_part_names(raw) {
            Ok(names) => arguments["parts"] = json!(names),
            Err(outcome) => return outcome,
        },
        // `--parts` written without a value (`--parts --source …`): the flag needs names.
        None if inv.has("parts") => {
            return CliOutcome::usage(
                "--parts needs names: `--parts a,b` (comma-separated `let` body names). Omit the flag to \
                 check every named body",
            )
        }
        // Omitted: the kernel checks every named solid, which is its documented default.
        None => {}
    }
    let source_given = match evaluate_optional_source(inv, ctx) {
        Ok(source_given) => source_given,
        Err(outcome) => return outcome,
    };
    let result = match mcp_call(ctx, "aether_check_interference", arguments) {
        Ok(result) => result,
        Err(outcome) => return annotate_missing_source(outcome, source_given),
    };
    // The machine form stays kernel-verbatim; only the human form (`--pretty`) gets the sentence a
    // reader needs when the report is not exact. Nothing is added when the meshes were exact.
    match interference_caveat(&result) {
        Some(text) if inv.pretty => {
            let mut result = result;
            result["cli_interpretation"] = json!(text);
            CliOutcome::ok(result)
        }
        _ => CliOutcome::ok(result),
    }
}

/// Parse `a,b` into the `parts` array the tool takes; an empty name is a usage error, not a skip.
fn parse_part_names(raw: &str) -> Result<Vec<String>, CliOutcome> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CliOutcome::usage(
            "--parts needs at least one name: `--parts a,b` (comma-separated `let` body names); omit the \
             flag to check every named body",
        ));
    }
    let mut names: Vec<String> = Vec::new();
    for (index, part) in trimmed.split(',').enumerate() {
        let name = part.trim();
        if name.is_empty() {
            return Err(CliOutcome::usage(format!(
                "--parts '{raw}' has an empty name at position {index}: write `--parts a,b`"
            )));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// The sentence `--pretty` adds when an interference report is not an exact triangle-mesh verdict.
///
/// `None` means the report is exact (`distance_accuracy == "exact_triangle_mesh"` and no degraded
/// flag), so an empty `pairs` list is a real clearance measurement and no note is due. Otherwise the
/// returned text names the accuracy the kernel reported and the fields that carry the caveat — it
/// never restates or edits the kernel's own numbers.
fn interference_caveat(result: &Value) -> Option<String> {
    let report = result.get("report")?;
    let accuracy = report
        .get("distance_accuracy")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let degraded = result.get("degraded").and_then(Value::as_bool) == Some(true);
    if accuracy == "exact_triangle_mesh" && !degraded {
        return None;
    }
    let meshes = if degraded {
        "at least one body carried no triangle mesh (see `degraded`, `degraded_reason` and `mesh_missing`)"
    } else {
        "the report itself says the pairs were not tested on exact triangle meshes"
    };
    Some(format!(
        "report.pairs == [] is NOT a clearance verdict for this run: distance_accuracy = {accuracy}, and \
         {meshes}. The pair list was produced from bounding boxes, so read `parts[].mesh` and \
         `mesh_missing` before reporting \"no interference\"; the report's own fields are unchanged \
         (kernel-verbatim)."
    ))
}

// ---------------------------------------------------------------------------
// measure
// ---------------------------------------------------------------------------

/// `measure`: point-to-point distance, or face-pair minimum distance (WP-18.2 / M17).
///
/// `--faces a,b` asks `aether_measure_spatial_distance`'s `face_a`/`face_b` mode, which the owning
/// backend answers from the handle's exact B-Rep (`min_distance_subshapes`) — never a centroid
/// difference, which would be a different quantity under the same name. An unknown face id, or a
/// handle whose exact B-Rep cannot be obtained, is the kernel's own refusal (exit 3), verbatim.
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
        // WP-18.2 / M17: the kernel now measures a face pair on the handle's exact B-Rep (MCP tool
        // `aether_measure_spatial_distance` with `face_a` / `face_b`), so the command answers with the
        // kernel's own number instead of refusing.
        let ids = match parse_ids(faces, "--faces") {
            Ok(ids) => ids,
            Err(outcome) => return outcome,
        };
        if ids.len() != 2 {
            return CliOutcome::usage(format!(
                "--faces takes exactly two face ids: `measure --faces <a>,<b>` (got {})",
                ids.len()
            ));
        }
        return match mcp_call(
            ctx,
            "aether_measure_spatial_distance",
            json!({ "face_a": ids[0], "face_b": ids[1] }),
        ) {
            Ok(result) => CliOutcome::ok(result),
            Err(outcome) => outcome,
        };
    }
    let (Some(from), Some(to)) = (from, to) else {
        return CliOutcome::usage(
            "measure needs either two explicit points (`aether-app measure --from <x,y,z> --to <x,y,z>`) \
             or a face pair (`aether-app measure --faces <a>,<b>`)",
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

/// Evaluate the program **if the invocation carries one**; otherwise leave the workspace alone.
///
/// Returns whether a source was given, because the difference matters for the refusal text: a command
/// answered from an empty process workspace must say so instead of blaming the kernel for a missing
/// solid (see [`annotate_missing_source`]). Only the commands whose result is a *reading of the current
/// workspace* accept the omission (`mass`, `rollback`, `interference`); everything that needs a
/// program (`params`/`dfm`/`audit`/`scan`) still goes through [`evaluate_source`]'s mandatory source.
fn evaluate_optional_source(inv: &Invocation, ctx: &mut CliContext) -> Result<bool, CliOutcome> {
    if inv.value("source").is_none() && inv.value("file").is_none() {
        return Ok(false);
    }
    evaluate_source(inv, ctx)?;
    Ok(true)
}

/// Add the one fact the kernel cannot know to a refusal that was answered from the process workspace.
///
/// With no `--source`/`--file`, a command answers from whatever this process already evaluated — which
/// is only ever non-empty inside `script`, where the previous command left it. The kernel's sentence
/// ("the constructive timeline is empty", "no evaluated solid is available to measure") is true but
/// reads like a defect; `error.detail` is the CLI's own field, so it carries the missing input and the
/// two ways to supply it. A refusal that *did* have a source is passed through untouched.
fn annotate_missing_source(outcome: CliOutcome, source_given: bool) -> CliOutcome {
    if source_given || outcome.kind != OutKind::Refused {
        return outcome;
    }
    let note = "no --source/--file was given, so this command answered from the workspace the process \
                already holds (inside `script`: the state the previous command left behind); pass \
                --source \"<dsl>\" or --file <path> to evaluate one first, or run `eval` earlier in the \
                same script";
    let mut outcome = outcome;
    outcome.detail = Some(match outcome.detail {
        Some(detail) => format!("{detail}; {note}"),
        None => note.to_string(),
    });
    outcome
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
