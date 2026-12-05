//! WP-I10 (M10): design tables and parameter sweeps for the product tool surface.
//!
//! A **design table** is an explicit list of parameter configurations: JSON rows
//! (`[{"w": 10, "h": 20}, ...]`), a `{"columns": ["w", "h"], "rows": [[10, 20], ...]}` object, or
//! a CSV string. A **parameter sweep** is the cartesian expansion of per-parameter value lists or
//! `min`/`max`/`steps` ranges. Both are evaluated one configuration at a time by
//! [`aether_lang::evaluator::IncrementalDagEvaluator::evaluate_with_overrides`] — the "parameter
//! override API" that this work package adds on top of the S08 validation path.
//!
//! Only the per-configuration **summary** is returned (volume / bbox / centroid / mass / surface
//! area): a sweep of N configurations must not ship N tessellations and N full snapshots over
//! MCP, so `mesh_included` is explicitly `false` and the payload says so. The summaries are cheap
//! to *return*, not cheap to *compute*: every configuration is still fully evaluated, and the
//! evaluator builds a complete constructive snapshot (including its tessellation) per row before
//! the sweep discards everything except the summary. A sweep therefore costs one full evaluation
//! per configuration — it is a summary-reporting path, not a metrics-only evaluation path.
//!
//! Honesty rules pinned by this module's tests:
//!
//! * an **unknown parameter name** is an error, never a silently-ignored column;
//! * a **value outside a declared `@param(min,max)` bound** is an error on the S08 path;
//! * an **empty table** is an error (a sweep of zero configurations is not a success);
//! * a **bad row is reported as that row's own error** — the batch keeps going instead of
//!   aborting every other configuration because one row was wrong.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use aether_contracts::GeometryKernelTrait;
use aether_lang::ast::ModuleAst;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use serde_json::{json, Map, Value};

use crate::honesty::{tool_ok, tool_unsupported, SOURCE_KERNEL};
use crate::tools::{workspace_kernel_label, McpWorkspaceState, WorkspaceKernel};

/// MCP tool name of the parameter sweep / design-table entry point.
pub const TOOL_NAME: &str = "aether_parameter_sweep";
/// Default cap on the number of configurations one call may evaluate.
pub const DEFAULT_MAX_CONFIGS: usize = 64;
/// Hard cap; a caller cannot raise `max_configs` above this (a runaway sweep is a DoS vector).
pub const HARD_MAX_CONFIGS: usize = 256;

const EMPTY_TABLE_REASON: &str = "design table is empty: at least one parameter configuration \
     (row) is required — a sweep of zero configurations is not a success";

/// One configuration of a design table / sweep.
///
/// `error` holds a **parse-time row defect** (a cell that is not a number, a row with the wrong
/// number of cells, ...). Evaluation-time defects (out-of-range value, unknown name inside the
/// override set, kernel refusal) are produced while the row is evaluated and reported on the same
/// per-row entry, so one bad row never aborts the batch.
#[derive(Debug, Clone)]
pub struct DesignTableRow {
    /// Zero-based position in the table (echoed back so callers can map rows 1:1).
    pub index: usize,
    /// Overrides for this configuration, in the declared unit of each parameter.
    pub params: BTreeMap<String, f64>,
    /// Parse-time row error; `None` when the row is structurally valid.
    pub error: Option<String>,
}

fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

fn row_error(index: usize, reason: impl Into<String>) -> DesignTableRow {
    DesignTableRow {
        index,
        params: BTreeMap::new(),
        error: Some(reason.into()),
    }
}

/// Parse one row that must be an object of `parameter name -> number`.
fn parse_object_row(index: usize, row: &Value) -> DesignTableRow {
    let Some(obj) = row.as_object() else {
        return row_error(
            index,
            format!(
                "row {} must be a JSON object of parameter name -> number, got {}",
                index,
                json_kind(row)
            ),
        );
    };
    if obj.is_empty() {
        return row_error(index, format!("row {} declares no parameters", index));
    }
    let mut params = BTreeMap::new();
    for (name, value) in obj {
        match value.as_f64() {
            Some(v) if v.is_finite() => {
                params.insert(name.clone(), v);
            }
            Some(_) => {
                return row_error(
                    index,
                    format!("row {index}: parameter '{name}' value is not a finite number"),
                );
            }
            None => {
                return row_error(
                    index,
                    format!("row {index}: parameter '{name}' value {value} is not a number"),
                );
            }
        }
    }
    DesignTableRow {
        index,
        params,
        error: None,
    }
}

fn parse_columns(obj: &Map<String, Value>) -> Result<Vec<String>, String> {
    let Some(columns) = obj.get("columns") else {
        return Err("design table object must carry a 'columns' array".to_string());
    };
    let Some(columns) = columns.as_array() else {
        return Err(format!(
            "design table 'columns' must be an array of parameter names, got {}",
            json_kind(columns)
        ));
    };
    if columns.is_empty() {
        return Err("design table declares no columns: at least one parameter column is required".to_string());
    }
    let mut names = Vec::with_capacity(columns.len());
    let mut seen = BTreeSet::new();
    for column in columns {
        let Some(name) = column.as_str() else {
            return Err(format!(
                "design table column must be a parameter name string, got {}",
                json_kind(column)
            ));
        };
        if !seen.insert(name.to_string()) {
            return Err(format!(
                "design table declares column '{name}' twice; a duplicate column would overwrite the \
                 earlier value silently"
            ));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// Parse a `{"columns": [...], "rows": [[...], ...]}` table.
fn parse_columns_rows(obj: &Map<String, Value>) -> Result<Vec<DesignTableRow>, String> {
    let columns = parse_columns(obj)?;
    let Some(rows) = obj.get("rows") else {
        return Err("design table object with 'columns' must also carry a 'rows' array".to_string());
    };
    let Some(rows) = rows.as_array() else {
        return Err(format!(
            "design table 'rows' must be an array of cell arrays, got {}",
            json_kind(rows)
        ));
    };
    if rows.is_empty() {
        return Err(EMPTY_TABLE_REASON.to_string());
    }
    let mut out = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let Some(cells) = row.as_array() else {
            out.push(row_error(
                index,
                format!(
                    "row {} must be an array of {} cell(s), got {}",
                    index,
                    columns.len(),
                    json_kind(row)
                ),
            ));
            continue;
        };
        if cells.len() != columns.len() {
            out.push(row_error(
                index,
                format!(
                    "row {} has {} cell(s) but the table declares {} column(s)",
                    index,
                    cells.len(),
                    columns.len()
                ),
            ));
            continue;
        }
        let mut params = BTreeMap::new();
        let mut error = None;
        for (column, cell) in columns.iter().zip(cells) {
            match cell.as_f64() {
                Some(v) if v.is_finite() => {
                    params.insert(column.clone(), v);
                }
                Some(_) => {
                    error = Some(format!("row {index}: column '{column}' value is not a finite number"));
                    break;
                }
                None => {
                    error = Some(format!("row {index}: column '{column}' value {cell} is not a number"));
                    break;
                }
            }
        }
        out.push(DesignTableRow { index, params, error });
    }
    Ok(out)
}

/// Parse a CSV design table: the first non-empty line names the parameter columns, every further
/// non-empty line is one configuration (`w,h` / `10,20`).
pub fn parse_csv_table(csv: &str) -> Result<Vec<DesignTableRow>, String> {
    let mut lines = csv
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let Some(header) = lines.next() else {
        return Err("CSV design table is empty: a header line and at least one data row are required".to_string());
    };
    let columns: Vec<&str> = header.split(',').map(str::trim).collect();
    if columns.iter().any(|column| column.is_empty()) {
        return Err(format!(
            "CSV design table header '{header}' contains an empty column name"
        ));
    }
    let mut seen = BTreeSet::new();
    for column in &columns {
        if !seen.insert(*column) {
            return Err(format!(
                "CSV design table declares column '{column}' twice; a duplicate column would \
                 overwrite the earlier value silently"
            ));
        }
    }
    let mut out = Vec::new();
    for (index, line) in lines.enumerate() {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        if cells.len() != columns.len() {
            out.push(row_error(
                index,
                format!(
                    "row {} has {} cell(s) but the CSV header declares {} column(s)",
                    index,
                    cells.len(),
                    columns.len()
                ),
            ));
            continue;
        }
        let mut params = BTreeMap::new();
        let mut error = None;
        for (column, cell) in columns.iter().zip(&cells) {
            match cell.parse::<f64>() {
                Ok(v) if v.is_finite() => {
                    params.insert((*column).to_string(), v);
                }
                Ok(_) => {
                    error = Some(format!(
                        "row {index}: column '{column}' value '{cell}' is not a finite number"
                    ));
                    break;
                }
                Err(_) => {
                    error = Some(format!("row {index}: column '{column}' value '{cell}' is not a number"));
                    break;
                }
            }
        }
        out.push(DesignTableRow { index, params, error });
    }
    if out.is_empty() {
        return Err(EMPTY_TABLE_REASON.to_string());
    }
    Ok(out)
}

/// Parse a design table from its JSON/CSV encoding.
///
/// Accepted encodings:
/// * `[{"w": 10, "h": 20}, ...]` — one object per configuration (partial rows keep defaults);
/// * `{"columns": ["w", "h"], "rows": [[10, 20], ...]}`;
/// * `{"rows": [{"w": 10}, ...]}`;
/// * a CSV string (`"w,h\n10,20\n30,40"`).
///
/// Table-definition defects (empty table, duplicate/empty columns, wrong container type) are an
/// `Err`; a single malformed row is kept as that row's `error`, not as a batch abort.
pub fn parse_design_table(spec: &Value) -> Result<Vec<DesignTableRow>, String> {
    match spec {
        Value::String(csv) => parse_csv_table(csv),
        Value::Array(rows) => {
            if rows.is_empty() {
                return Err(EMPTY_TABLE_REASON.to_string());
            }
            Ok(rows
                .iter()
                .enumerate()
                .map(|(index, row)| parse_object_row(index, row))
                .collect())
        }
        Value::Object(obj) => {
            if obj.contains_key("columns") {
                parse_columns_rows(obj)
            } else if let Some(rows) = obj.get("rows") {
                let Some(rows) = rows.as_array() else {
                    return Err(format!(
                        "design table 'rows' must be an array of parameter objects, got {}",
                        json_kind(rows)
                    ));
                };
                if rows.is_empty() {
                    return Err(EMPTY_TABLE_REASON.to_string());
                }
                Ok(rows
                    .iter()
                    .enumerate()
                    .map(|(index, row)| parse_object_row(index, row))
                    .collect())
            } else {
                Err(
                    "design table object must carry either {'columns': [...], 'rows': [[...]]} or \
                     {'rows': [{...}]}"
                        .to_string(),
                )
            }
        }
        other => Err(format!(
            "design table must be an array of parameter objects, a {{columns, rows}} object, or a \
             CSV string, got {}",
            json_kind(other)
        )),
    }
}

fn axis_value(name: &str, value: &Value) -> Result<f64, String> {
    match value.as_f64() {
        Some(v) if v.is_finite() => Ok(v),
        Some(_) => Err(format!("parameter range '{name}': value is not a finite number")),
        None => Err(format!("parameter range '{name}': value {value} is not a number")),
    }
}

fn expand_axis_values(name: &str, spec: &Value) -> Result<Vec<f64>, String> {
    match spec {
        // `"w": 10` is a one-value list, not a range: explicit sweeps stay explicit.
        Value::Number(_) => Ok(vec![axis_value(name, spec)?]),
        Value::Array(values) => {
            if values.is_empty() {
                return Err(format!(
                    "parameter range '{name}' is an empty list: at least one value is required"
                ));
            }
            values.iter().map(|v| axis_value(name, v)).collect()
        }
        Value::Object(obj) => {
            if let Some(values) = obj.get("values") {
                return expand_axis_values(name, values);
            }
            let Some(min) = obj.get("min") else {
                return Err(format!(
                    "parameter range '{name}' must carry 'values', or 'min' and 'max' (plus 'steps' \
                     or 'step')"
                ));
            };
            let Some(max) = obj.get("max") else {
                return Err(format!("parameter range '{name}' carries 'min' but no 'max'"));
            };
            let min = axis_value(name, min)?;
            let max = axis_value(name, max)?;
            if max < min {
                return Err(format!("parameter range '{name}': min {min} is greater than max {max}"));
            }
            if let Some(steps) = obj.get("steps") {
                let Some(steps) = steps.as_u64() else {
                    return Err(format!("parameter range '{name}': 'steps' must be a positive integer"));
                };
                if steps == 0 {
                    return Err(format!("parameter range '{name}': 'steps' must be at least 1"));
                }
                if steps == 1 {
                    return Ok(vec![min]);
                }
                if max == min {
                    return Err(format!(
                        "parameter range '{name}': min = max = {min} with steps = {steps} would \
                         repeat the same configuration; use 'values' for an explicit list"
                    ));
                }
                let steps = steps as usize;
                if steps > HARD_MAX_CONFIGS.saturating_mul(16) {
                    return Err(format!(
                        "parameter range '{name}': steps = {steps} is too large (hard limit {})",
                        HARD_MAX_CONFIGS.saturating_mul(16)
                    ));
                }
                let delta = (max - min) / (steps as f64 - 1.0);
                Ok((0..steps).map(|i| min + delta * i as f64).collect())
            } else if let Some(step) = obj.get("step") {
                let step = axis_value(name, step)?;
                if step <= 0.0 {
                    return Err(format!("parameter range '{name}': 'step' must be > 0, got {step}"));
                }
                if max == min {
                    return Ok(vec![min]);
                }
                let mut values = Vec::new();
                let mut value = min;
                // Inclusive with a relative epsilon so 0..=1 step 0.1 lands on 1.0.
                let epsilon = (max - min).abs() * 1e-9;
                while value <= max + epsilon {
                    values.push(value);
                    if values.len() > HARD_MAX_CONFIGS.saturating_mul(16) {
                        return Err(format!(
                            "parameter range '{name}': 'step' {step} over [{min}, {max}] produces \
                             too many values (hard limit {})",
                            HARD_MAX_CONFIGS.saturating_mul(16)
                        ));
                    }
                    value += step;
                }
                Ok(values)
            } else {
                Err(format!(
                    "parameter range '{name}' carries 'min' and 'max' but neither 'steps' nor 'step'"
                ))
            }
        }
        other => Err(format!(
            "parameter range '{name}' must be a number, a list of numbers, or {{min, max, steps}}; \
             got {}",
            json_kind(other)
        )),
    }
}

/// Expand `{"w": [10, 20], "h": {"min": 10, "max": 30, "steps": 3}}` into the cartesian product of
/// configurations, in deterministic (sorted parameter name, then value order) order.
pub fn expand_parameter_ranges(spec: &Value, max_configs: usize) -> Result<Vec<DesignTableRow>, String> {
    let Some(obj) = spec.as_object() else {
        return Err(format!(
            "parameter ranges must be a JSON object of parameter name -> range, got {}",
            json_kind(spec)
        ));
    };
    if obj.is_empty() {
        return Err(
            "parameter ranges are empty: at least one parameter range is required to expand a sweep".to_string(),
        );
    }
    // BTreeMap iteration is sorted by name, so the expansion order is reproducible.
    let ordered: BTreeMap<&String, &Value> = obj.iter().collect();
    let mut axes: Vec<(&str, Vec<f64>)> = Vec::with_capacity(ordered.len());
    for (name, axis_spec) in &ordered {
        axes.push((name.as_str(), expand_axis_values(name, axis_spec)?));
    }
    let mut total: usize = 1;
    for (name, values) in &axes {
        total = total.checked_mul(values.len()).ok_or_else(|| {
            format!("parameter sweep over '{name}' overflows the configuration count; narrow the ranges")
        })?;
        if total > max_configs {
            return Err(format!(
                "parameter ranges expand to {total} configurations, which exceeds max_configs = \
                 {max_configs}; narrow the ranges or raise max_configs (hard cap {HARD_MAX_CONFIGS})"
            ));
        }
    }
    let mut rows = Vec::with_capacity(total);
    for flat in 0..total {
        let mut remainder = flat;
        let mut params = BTreeMap::new();
        // Mixed-radix decode, last axis fastest — deterministic for a given axes order.
        for (name, values) in axes.iter().rev() {
            let width = values.len();
            let value = values[remainder % width];
            remainder /= width;
            params.insert((*name).to_string(), value);
        }
        rows.push(DesignTableRow {
            index: flat,
            params,
            error: None,
        });
    }
    Ok(rows)
}

/// Summary fields of one successfully evaluated configuration. Deliberately mesh-free: a sweep
/// reports numbers, not tessellation.
fn config_summary_json(
    row: &DesignTableRow,
    snap: &aether_contracts::ConstructiveStepSnapshot,
    step_count: usize,
) -> Value {
    json!({
        "index": row.index,
        "params": row.params,
        "ok": true,
        "uniform": "mm / mm^2 / mm^3 / kg",
        "step_count": step_count,
        "volume_mm3": snap.volume_after_mm3,
        "surface_area_mm2": snap.surface_area_mm2,
        "centroid_mm": snap.center_of_mass_mm,
        "bbox_min_mm": snap.bbox_min_mm,
        "bbox_max_mm": snap.bbox_max_mm,
        "is_watertight": snap.is_watertight,
        "density_kg_m3": snap.density_kg_m3,
        "density_source": snap.density_source,
        "mass_kg": snap.mass_kg,
        "inertia_available": snap.inertia_components_kg_m2.is_some(),
    })
}

/// Evaluate every configuration of `rows` against one model, returning the per-configuration
/// summary payload. Bad rows are reported individually; the batch always runs to completion.
pub fn evaluate_configurations(kernel: &dyn GeometryKernelTrait, module: &ModuleAst, rows: &[DesignTableRow]) -> Value {
    let mut evaluator = IncrementalDagEvaluator::new();
    let mut configs = Vec::with_capacity(rows.len());
    let mut ok_count = 0usize;
    let mut error_count = 0usize;
    let mut volumes: Vec<f64> = Vec::with_capacity(rows.len());

    for row in rows {
        let config = if let Some(error) = &row.error {
            error_count += 1;
            json!({
                "index": row.index,
                "params": row.params,
                "ok": false,
                "error": error,
            })
        } else {
            let overrides: HashMap<String, f64> =
                row.params.iter().map(|(name, value)| (name.clone(), *value)).collect();
            // WP-I10: the override goes through the S08 validation path; an out-of-range or
            // unknown name is this row's error and leaves the other rows untouched.
            match evaluator.evaluate_with_overrides(module, kernel, &overrides) {
                Ok(report) => match report.snapshots.last() {
                    Some(snap) => {
                        ok_count += 1;
                        volumes.push(snap.volume_after_mm3);
                        config_summary_json(row, snap, report.snapshots.len())
                    }
                    None => {
                        error_count += 1;
                        json!({
                            "index": row.index,
                            "params": row.params,
                            "ok": false,
                            "error": "the model produced no constructive step (no snapshot) for \
                                      this configuration",
                        })
                    }
                },
                Err(reason) => {
                    error_count += 1;
                    json!({
                        "index": row.index,
                        "params": row.params,
                        "ok": false,
                        "error": reason,
                    })
                }
            }
        };
        configs.push(config);
    }

    // Distinct volumes rounded to 7 significant digits: the "5 configurations -> 5 different
    // volumes" claim stays checkable without depending on the backend's last-ulp noise.
    let distinct_volume_count = {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for volume in &volumes {
            seen.insert(format!("{volume:.6e}"));
        }
        seen.len()
    };

    json!({
        "config_count": rows.len(),
        "ok_count": ok_count,
        "error_count": error_count,
        "evaluated_ok_count": ok_count,
        "distinct_volume_count": distinct_volume_count,
        "mesh_included": false,
        "summary_note": "per-configuration volume / bbox / centroid / mass only; tessellation and \
                         constructive snapshots are deliberately not returned by a sweep",
        "configs": configs,
    })
}

fn parse_max_configs(args: &Value, name: &str) -> Result<usize, Value> {
    match args.get("max_configs") {
        None => Ok(DEFAULT_MAX_CONFIGS),
        Some(value) => match value.as_u64() {
            Some(n) if n >= 1 && n <= HARD_MAX_CONFIGS as u64 => Ok(n as usize),
            _ => Err(tool_unsupported(
                name,
                format!("max_configs must be an integer in 1..={HARD_MAX_CONFIGS}, got {value}"),
                "pass e.g. 32 to bound the sweep, or omit it for the default 64",
            )),
        },
    }
}

/// Resolve the model source: an explicit `source_code` argument wins, otherwise the workspace's
/// loaded source is used (the same rule as `aether_apply_code_patch`).
fn resolve_source(state: &McpWorkspaceState, args: &Value) -> Option<String> {
    match args.get("source_code").and_then(Value::as_str) {
        Some(source) if !source.trim().is_empty() => Some(source.to_string()),
        Some(_) => None,
        None if state.source_code.trim().is_empty() => None,
        None => Some(state.source_code.clone()),
    }
}

fn declared_parameter_names(module: &ModuleAst) -> Vec<&str> {
    module.params.iter().map(|p| p.name.as_str()).collect()
}

fn unknown_parameter_error(unknown: &BTreeSet<&str>, declared: &[&str]) -> String {
    format!(
        "Unknown parameter(s) {}: the model declares no such `@param`. Declared parameters: {}. An \
         unknown name would silently leave the configuration unchanged instead of driving it",
        unknown
            .iter()
            .map(|name| format!("'{name}'"))
            .collect::<Vec<_>>()
            .join(", "),
        if declared.is_empty() {
            "(none)".to_string()
        } else {
            declared.join(", ")
        }
    )
}

/// Dispatch the `aether_parameter_sweep` MCP tool: a design table or a parameter-range sweep over
/// one model, one cheap summary per configuration.
pub fn dispatch_parameter_sweep(state: &mut McpWorkspaceState, name: &str, args: &Value) -> Result<Value, String> {
    let Some(source) = resolve_source(state, args) else {
        return Ok(tool_unsupported(
            name,
            "no .aether model was supplied and the workspace has no loaded source to sweep",
            "pass source_code, or evaluate a model with aether_apply_code_patch first",
        ));
    };

    // Material density: explicit argument > workspace assignment > documented default material.
    let density_kg_m3 = match args.get("density_kg_m3") {
        None => state.kernel.mass_density_kg_m3(),
        Some(Value::Null) => None,
        Some(value) => match value.as_f64() {
            Some(density) if density.is_finite() && density > 0.0 => Some(density),
            _ => {
                return Ok(tool_unsupported(
                    name,
                    "density_kg_m3 must be a finite number > 0 in kg/m^3, or null to reset the \
                     material",
                    "pass e.g. 7850 for steel, or null to use the documented default material",
                ));
            }
        },
    };

    let max_configs = match parse_max_configs(args, name) {
        Ok(max_configs) => max_configs,
        Err(response) => return Ok(response),
    };

    let module =
        parse_aether_module(&source).map_err(|diagnostic| format!("the swept model failed to parse: {diagnostic}"))?;
    if module.params.is_empty() {
        return Ok(tool_unsupported(
            name,
            "the model declares no `@param` parameters, so a design table or sweep has nothing to \
             drive",
            "declare parameters as @param(group = \"Body\", min = 10mm, max = 200mm) param w = \
             50.0mm;",
        ));
    }

    let (rows, encoding) = match (args.get("table"), args.get("ranges")) {
        (Some(_), Some(_)) => {
            return Err(
                "provide either 'table' or 'ranges', not both: they are two alternative \
                        encodings of the same sweep"
                    .to_string(),
            );
        }
        (Some(table), None) => (parse_design_table(table)?, "table"),
        (None, Some(ranges)) => (expand_parameter_ranges(ranges, max_configs)?, "ranges"),
        (None, None) => {
            return Ok(tool_unsupported(
                name,
                "neither a design table nor parameter ranges were supplied",
                "pass 'table' (an array of parameter objects, a {columns, rows} object, or CSV) or \
                 'ranges' ({'w': [10, 20, 30]} / {'w': {'min': 10, 'max': 30, 'steps': 3}})",
            ));
        }
    };
    if rows.is_empty() {
        return Err(EMPTY_TABLE_REASON.to_string());
    }
    if rows.len() > max_configs {
        return Err(format!(
            "the sweep has {} configurations, which exceeds max_configs = {max_configs}; narrow the \
             table or raise max_configs (hard cap {HARD_MAX_CONFIGS})",
            rows.len()
        ));
    }

    // An unknown parameter name is a *table definition* defect (every row that carries it is
    // wrong), so it is refused for the whole call instead of being reported once per row.
    let declared = declared_parameter_names(&module);
    let mut unknown: BTreeSet<&str> = BTreeSet::new();
    for row in &rows {
        for parameter in row.params.keys() {
            if !declared.iter().any(|declared_name| declared_name == parameter) {
                unknown.insert(parameter.as_str());
            }
        }
    }
    if !unknown.is_empty() {
        return Err(unknown_parameter_error(&unknown, &declared));
    }

    // Sweep on a private kernel: the workspace handle table is left untouched, so a sweep cannot
    // change what the workspace's active solid / exports point at.
    let kernel = WorkspaceKernel::new();
    if let Some(density) = density_kg_m3 {
        kernel
            .set_mass_density_kg_m3(Some(density))
            .map_err(|reason| format!("the kernel rejected the material density: {reason}"))?;
    }
    let mut payload = evaluate_configurations(&kernel, &module, &rows);
    let config_count = payload["config_count"].as_u64().unwrap_or(0);
    let ok_count = payload["ok_count"].as_u64().unwrap_or(0);
    let error_count = payload["error_count"].as_u64().unwrap_or(0);
    if let Some(map) = payload.as_object_mut() {
        map.insert("kernel".to_string(), json!(workspace_kernel_label()));
        map.insert("encoding".to_string(), json!(encoding));
        map.insert("source_char_count".to_string(), json!(source.chars().count()));
        map.insert("param_names".to_string(), json!(declared));
        map.insert("density_kg_m3".to_string(), json!(density_kg_m3));
        map.insert(
            "density_source".to_string(),
            json!(if density_kg_m3.is_some() {
                "assigned"
            } else {
                "assumed_default (structural steel, 7850 kg/m^3)"
            }),
        );
        map.insert("max_configs".to_string(), json!(max_configs));
    }
    Ok(tool_ok(
        name,
        SOURCE_KERNEL,
        payload,
        Some(format!(
            "Design table ({encoding}): {config_count} configuration(s) — {ok_count} ok, {error_count} \
             error(s). Each entry carries a volume/bbox/centroid/mass summary only; tessellation and \
             constructive snapshots are not returned. Honesty note: every configuration is still \
             fully evaluated — the evaluator builds a complete constructive snapshot (including its \
             tessellation) per row and the sweep then discards everything except the summary, so a \
             sweep costs one full evaluation per configuration. This is a summary-reporting path, \
             not a metrics-only evaluation path."
        )),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_table_parses_headers_and_rows() {
        let rows = parse_csv_table("w,h\n10,20\n30,40\n").expect("valid CSV");
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.error.is_none()));
        assert_eq!(rows[1].params["w"], 30.0);
        assert_eq!(rows[1].params["h"], 40.0);
    }

    #[test]
    fn empty_table_is_an_error() {
        assert!(parse_design_table(&json!([])).is_err());
        assert!(parse_design_table(&json!("")).is_err());
        assert!(parse_design_table(&json!({"columns": ["w"], "rows": []})).is_err());
        assert!(expand_parameter_ranges(&json!({}), 8).is_err());
    }

    #[test]
    fn range_expansion_is_deterministic_and_capped() {
        let rows = expand_parameter_ranges(&json!({"w": [10, 20], "h": {"min": 10, "max": 30, "steps": 3}}), 16)
            .expect("2 x 3 sweep");
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].params["w"], 10.0);
        assert_eq!(rows[0].params["h"], 10.0);
        assert_eq!(rows[5].params["w"], 20.0);
        assert_eq!(rows[5].params["h"], 30.0);
        let capped = expand_parameter_ranges(&json!({"w": [1, 2, 3, 4], "h": [1, 2, 3]}), 8);
        assert!(capped.is_err(), "12 configurations must exceed max_configs = 8");
    }

    #[test]
    fn malformed_rows_are_kept_as_row_errors() {
        let rows = parse_design_table(&json!([{"w": 10}, "not-an-object", {"w": "ten"}]))
            .expect("the table itself is valid JSON");
        assert!(rows[0].error.is_none());
        assert!(rows[1].error.is_some());
        assert!(rows[2].error.is_some());
        let csv = parse_csv_table("w,h\n10,20\nbad,20\n10,20,30").expect("valid CSV container");
        assert!(csv[0].error.is_none());
        assert!(csv[1].error.as_deref().unwrap_or("").contains("not a number"));
        assert!(csv[2].error.is_some());
    }
}
