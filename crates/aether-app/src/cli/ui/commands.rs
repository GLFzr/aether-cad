//! WP-19.1 — the payload each `aether ui <subcommand>` sends.
//!
//! One function per surface family, so adding a subcommand to `cli/ui/mod.rs` never has to touch the
//! transport, and the payload shapes stay in one place for WP-19.2's `sessionBridge` to match.
//!
//! ## The shapes (`POST /api/ui/command`)
//!
//! ```text
//!   camera      {"kind":"camera","view":"iso"} | {"kind":"camera","position":[..],"target":[..]}
//!   style       {"kind":"style","style":"wireframe|shaded|shaded_edges"}
//!   section     {"kind":"section","enabled":bool,"axis":"x|y|z","offset":mm}
//!   stage       {"kind":"stage","stage":"sketch|modeling|drawing|…"}
//!   panel       {"kind":"panel","panel":"<name>","action":"open|close|toggle"}
//!   tab         {"kind":"tab","tab":"<doc_id>"}
//!   select      {"kind":"select","ids":["face:1","edge:2"]}      (empty array = deselect all)
//!   exec        {"kind":"exec","catalog_id":"view.fit"}
//!   screenshot  {"kind":"screenshot","encoding":"png_hex"}
//!   undo/redo   {"kind":"undo"} | {"kind":"redo"}                 (executed by the hub)
//! ```
//!
//! A subcommand that is missing its argument is a usage error naming the argument, not a command with
//! a guessed default: a GUI told to "go to some camera" is worse than a CLI that refuses.

// The frozen W10 envelope (`CliOutcome`) is ~144 bytes and is the *result* type of every command
// failure, so a `Result<_, CliOutcome>` triggers `result_large_err` (the same allowance the existing
// `cli::read_source` carries). Boxing it would change the API every module codes against.
#![allow(clippy::result_large_err)]

use serde_json::{json, Value};

use crate::cli::{CliOutcome, Invocation};

/// Build the command payload for one subcommand.
pub(super) fn build(subcommand: &str, inv: &Invocation) -> Result<Value, CliOutcome> {
    match subcommand {
        "camera" => camera(inv),
        "style" => Ok(json!({ "kind": "style", "style": required(inv, "style", 1)? })),
        "section" => section(inv),
        "stage" => Ok(json!({ "kind": "stage", "stage": required(inv, "stage", 1)? })),
        "panel" => panel(inv),
        "tab" => Ok(json!({ "kind": "tab", "tab": required(inv, "tab", 1)? })),
        "select" => select(inv),
        "exec" => Ok(json!({
            "kind": "exec",
            "catalog_id": required(inv, "catalog_id", 1)?,
        })),
        "screenshot" => Ok(json!({ "kind": "screenshot", "encoding": "png_hex" })),
        "undo" => Ok(json!({ "kind": "undo" })),
        "redo" => Ok(json!({ "kind": "redo" })),
        other => Err(CliOutcome::usage(format!("'{other}' has no payload builder"))),
    }
}

/// `ui camera --view iso` or `ui camera --position x,y,z --target x,y,z`.
fn camera(inv: &Invocation) -> Result<Value, CliOutcome> {
    if let Some(view) = inv.value("view").or_else(|| inv.positional(1)) {
        return Ok(json!({ "kind": "camera", "view": view }));
    }
    let position = inv.value("position");
    let target = inv.value("target");
    match (position, target) {
        (Some(position), Some(target)) => Ok(json!({
            "kind": "camera",
            "position": triple(position, "--position")?,
            "target": triple(target, "--target")?,
        })),
        (Some(_), None) => Err(CliOutcome::usage(
            "`ui camera --position` also needs `--target x,y,z`: a pose with no look-at point is \
             not a camera",
        )),
        (None, Some(_)) => Err(CliOutcome::usage(
            "`ui camera --target` also needs `--position x,y,z`: a look-at point with no eye is not \
             a camera",
        )),
        (None, None) => Err(CliOutcome::usage(
            "`ui camera` needs an argument: `--view <front|back|top|bottom|left|right|iso>` or \
             `--position x,y,z --target x,y,z`",
        )),
    }
}

/// `ui section --axis z --offset 10 [--disable]`.
fn section(inv: &Invocation) -> Result<Value, CliOutcome> {
    let enabled = !inv.has("disable");
    let axis = inv.value("axis").unwrap_or("z");
    if !matches!(axis, "x" | "y" | "z") {
        return Err(CliOutcome::usage(format!(
            "'{axis}' is not a section axis; use x, y or z"
        )));
    }
    let offset = match inv.value("offset") {
        Some(raw) => raw.parse::<f64>().map_err(|_| {
            CliOutcome::usage(format!(
                "--offset '{raw}' is not a number (millimetres along the section axis)"
            ))
        })?,
        None => 0.0,
    };
    Ok(json!({ "kind": "section", "enabled": enabled, "axis": axis, "offset": offset }))
}

/// `ui panel <name> [--open|--close|--toggle]` — `--toggle` is the default.
fn panel(inv: &Invocation) -> Result<Value, CliOutcome> {
    let name = required(inv, "panel", 1)?;
    let action = if inv.has("open") {
        "open"
    } else if inv.has("close") {
        "close"
    } else {
        "toggle"
    };
    Ok(json!({ "kind": "panel", "panel": name, "action": action }))
}

/// `ui select face:1 edge:2 …` — no ids means "deselect everything", which is a real request.
fn select(inv: &Invocation) -> Result<Value, CliOutcome> {
    let ids: Vec<String> = inv.positionals.iter().skip(1).cloned().collect();
    Ok(json!({ "kind": "select", "ids": ids }))
}

/// A positional argument (or the same-named flag), or a usage error naming it.
fn required(inv: &Invocation, name: &str, index: usize) -> Result<String, CliOutcome> {
    inv.positional(index)
        .or_else(|| inv.value(name))
        .map(str::to_string)
        .ok_or_else(|| {
            CliOutcome::usage(format!(
                "`aether-app ui {} {name} <value>` is missing the {name} argument",
                inv.positional(0).unwrap_or("<subcommand>")
            ))
        })
}

/// `x,y,z` → `[x, y, z]`, refusing anything that is not exactly three finite numbers.
fn triple(raw: &str, flag: &str) -> Result<[f64; 3], CliOutcome> {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return Err(CliOutcome::usage(format!(
            "{flag} needs three comma-separated numbers (x,y,z), got '{raw}'"
        )));
    }
    let mut numbers = [0.0f64; 3];
    for (index, part) in parts.iter().enumerate() {
        numbers[index] = part
            .parse::<f64>()
            .map_err(|_| CliOutcome::usage(format!("{flag}: '{part}' is not a number (full value '{raw}')")))?;
        if !numbers[index].is_finite() {
            return Err(CliOutcome::usage(format!("{flag}: '{part}' is not a finite number")));
        }
    }
    Ok(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Invocation;

    fn invocation(tokens: &[&str]) -> Invocation {
        let owned: Vec<String> = tokens.iter().map(|token| token.to_string()).collect();
        Invocation::from_tokens("ui", &owned)
    }

    #[test]
    fn camera_accepts_a_named_view_and_an_explicit_pose() {
        let named = build("camera", &invocation(&["camera", "--view", "iso"])).expect("named view");
        assert_eq!(named["kind"], json!("camera"));
        assert_eq!(named["view"], json!("iso"));

        let posed = build(
            "camera",
            &invocation(&["camera", "--position", "1,2,3", "--target", "0,0,0"]),
        )
        .expect("explicit pose");
        assert_eq!(posed["position"], json!([1.0, 2.0, 3.0]));
        assert_eq!(posed["target"], json!([0.0, 0.0, 0.0]));
    }

    #[test]
    fn camera_refuses_a_half_pose_and_never_guesses() {
        let outcome = build("camera", &invocation(&["camera", "--position", "1,2,3"]))
            .expect_err("a position without a target is not a camera");
        let reason = outcome.reason.unwrap_or_default();
        assert!(reason.contains("--target"), "{reason}");

        let outcome = build("camera", &invocation(&["camera"])).expect_err("a camera command needs an argument");
        let reason = outcome.reason.unwrap_or_default();
        assert!(reason.contains("--view"), "{reason}");
    }

    #[test]
    fn a_bad_triple_is_refused_with_its_own_text() {
        let outcome = build(
            "camera",
            &invocation(&["camera", "--position", "1,2", "--target", "0,0,0"]),
        )
        .expect_err("two numbers are not a position");
        let reason = outcome.reason.unwrap_or_default();
        assert!(reason.contains("1,2"), "{reason}");
    }

    #[test]
    fn selection_takes_every_positional_id_and_an_empty_selection_is_a_real_request() {
        let selected = build("select", &invocation(&["select", "face:1", "edge:2"])).expect("ids");
        assert_eq!(selected["ids"], json!(["face:1", "edge:2"]));
        let cleared = build("select", &invocation(&["select"])).expect("deselect all");
        assert_eq!(cleared["ids"], json!([]));
    }

    #[test]
    fn section_defaults_to_the_z_axis_and_honours_disable() {
        let default = build("section", &invocation(&["section", "--offset", "12.5"])).expect("default axis");
        assert_eq!(default["axis"], json!("z"));
        assert_eq!(default["enabled"], json!(true));
        assert_eq!(default["offset"], json!(12.5));

        let disabled = build("section", &invocation(&["section", "--disable"])).expect("disable");
        assert_eq!(disabled["enabled"], json!(false));

        let bad = build("section", &invocation(&["section", "--axis", "w"])).expect_err("not an axis");
        assert!(bad.reason.unwrap_or_default().contains("x, y or z"));
    }

    #[test]
    fn panel_defaults_to_toggle_and_stage_needs_a_name() {
        let toggled = build("panel", &invocation(&["panel", "inspector"])).expect("toggle");
        assert_eq!(toggled["action"], json!("toggle"));
        let opened = build("panel", &invocation(&["panel", "inspector", "--open"])).expect("open");
        assert_eq!(opened["action"], json!("open"));

        let missing = build("stage", &invocation(&["stage"])).expect_err("stage needs a name");
        assert!(missing.reason.unwrap_or_default().contains("stage"));
    }

    #[test]
    fn exec_and_screenshot_state_their_payloads_exactly() {
        let exec = build("exec", &invocation(&["exec", "view.fit"])).expect("catalog id");
        assert_eq!(exec["catalog_id"], json!("view.fit"));
        let shot = build("screenshot", &invocation(&["screenshot"])).expect("screenshot");
        assert_eq!(
            shot["encoding"],
            json!("png_hex"),
            "the encoding the CLI asks for is the one it can decode"
        );
    }
}
