use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract,
    GeometryKernelTrait, PhysicalUnit, SemanticPredicateContract, SemanticSelectorContract, SurfaceTypeTag,
    TopologyDomain,
};
use aether_math::sketch_solver::{PlanarSketchSolver, SketchConstraint};
use aether_math::units::Quantity;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::ast::{BinaryOp, Expr, ModuleAst, PipelineCall, SketchDecl, SketchItemAst};

/// S08: validate the `param` / `@param` declarations before any feature runs.
///
/// * a duplicate name used to overwrite the earlier definition silently;
/// * `@param(min = ..., max = ...)` bounds were exposed to the UI but never enforced, so an
///   out-of-range default (or a UI rewrite past the declared bound) still evaluated.
///
/// Only *declared* bounds are enforced: the synthetic min/max of a bare `param x = ...` are
/// UI hints (e.g. a plain `param base_z = 0.0mm;` is legal) and stay advisory.
fn validate_module_params(module: &ModuleAst) -> Result<Vec<(String, f64)>, String> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut values = Vec::with_capacity(module.params.len());
    for p in &module.params {
        let count = seen.entry(p.name.as_str()).or_insert(0);
        *count += 1;
        if *count > 1 {
            return Err(format!(
                "Duplicate parameter '{}': parameter names must be unique; a duplicate would silently \
                 overwrite the earlier definition",
                p.name
            ));
        }
        let value = Quantity::from_contract_unit(p.default_value, p.unit).value;
        if !value.is_finite() {
            return Err(format!(
                "Parameter '{}': default value {} is not a finite number",
                p.name, p.default_value
            ));
        }
        if p.min_declared || p.max_declared {
            let lo = Quantity::from_contract_unit(p.min, p.unit).value;
            let hi = Quantity::from_contract_unit(p.max, p.unit).value;
            if !lo.is_finite() || !hi.is_finite() {
                return Err(format!(
                    "Parameter '{}': declared min/max bounds must be finite",
                    p.name
                ));
            }
            if p.min_declared && p.max_declared && lo > hi {
                return Err(format!(
                    "Parameter '{}': declared min = {} is greater than max = {}",
                    p.name, p.min, p.max
                ));
            }
            let below = p.min_declared && value < lo;
            let above = p.max_declared && value > hi;
            if below || above {
                let bound = if below {
                    format!("min = {}", p.min)
                } else {
                    format!("max = {}", p.max)
                };
                return Err(format!(
                    "Parameter '{}': default value {} is outside the declared {} (unit {:?}); \
                     @param min/max are enforced, refusing to evaluate an out-of-range value",
                    p.name, p.default_value, bound, p.unit
                ));
            }
        }
        values.push((p.name.clone(), value));
    }
    Ok(values)
}

/// WP-I10 (M10): validate an explicit parameter override set against the model's declared
/// `@param` declarations, on the same S08 validation path the evaluator uses for defaults.
///
/// * an **unknown** name is refused: a design-table column that silently did nothing would let a
///   table claim it "drives" a configuration it never touched;
/// * a non-finite value is refused;
/// * a value outside a **declared** `@param(min = ..., max = ...)` bound is refused. The synthetic
///   bounds of a bare `param x = ...` are UI hints and stay advisory, exactly like the default path.
///
/// Values are given in the parameter's declared [`PhysicalUnit`] — the same unit the declared
/// `min` / `max`, the UI slider contract and
/// [`crate::rewriter::BidirectionalAstRewriter::rewrite_param_value`] use.
pub fn validate_parameter_overrides(module: &ModuleAst, overrides: &HashMap<String, f64>) -> Result<(), String> {
    let mut unknown: Vec<&str> = overrides
        .keys()
        .filter(|name| !module.params.iter().any(|p| &p.name == *name))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        let declared: Vec<&str> = module.params.iter().map(|p| p.name.as_str()).collect();
        let requested = unknown.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ");
        return Err(format!(
            "Unknown parameter(s) {requested}: the model declares no such `@param`. Declared \
             parameters: {}. An unknown name would silently leave the configuration unchanged \
             instead of driving it",
            if declared.is_empty() {
                "(none)".to_string()
            } else {
                declared.join(", ")
            }
        ));
    }
    // Declaration order keeps the reported error deterministic.
    for p in &module.params {
        let Some(&value) = overrides.get(&p.name) else {
            continue;
        };
        if !value.is_finite() {
            return Err(format!(
                "Parameter '{}': override value {} is not a finite number",
                p.name, value
            ));
        }
        if p.min_declared && value < p.min {
            return Err(format!(
                "Parameter '{}': override value {} is outside the declared min = {} (unit {:?}); \
                 @param min/max are enforced, refusing to evaluate an out-of-range value",
                p.name, value, p.min, p.unit
            ));
        }
        if p.max_declared && value > p.max {
            return Err(format!(
                "Parameter '{}': override value {} is outside the declared max = {} (unit {:?}); \
                 @param min/max are enforced, refusing to evaluate an out-of-range value",
                p.name, value, p.max, p.unit
            ));
        }
    }
    Ok(())
}

/// WP-I10 (M10): the parameter environment for **one** configuration of a design table / sweep.
///
/// The declared defaults are validated exactly like a normal evaluation (duplicates, finite
/// values, declared bounds), then `overrides` are applied on top. Overrides are converted from
/// each declaration's unit into the evaluator's base units (mm / rad), so a `Degree` parameter is
/// given in degrees and a `Centimeter` parameter in centimetres — the same convention as `@param`.
///
/// An unknown name or an out-of-range value is an `Err`; nothing is silently clamped. This is the
/// "parameter override API" a design table drives: evaluating a module with this environment is
/// equivalent to rewriting the `param` defaults and re-parsing.
pub fn parameter_env(module: &ModuleAst, overrides: &HashMap<String, f64>) -> Result<HashMap<String, f64>, String> {
    // S08: duplicates / non-finite / out-of-range *defaults* are refused before anything runs.
    let defaults = validate_module_params(module)?;
    validate_parameter_overrides(module, overrides)?;
    let mut env: HashMap<String, f64> = defaults.into_iter().collect();
    for (name, &raw_value) in overrides {
        // `validate_parameter_overrides` already proved the name is declared.
        if let Some(p) = module.params.iter().find(|p| &p.name == name) {
            env.insert(name.clone(), Quantity::from_contract_unit(raw_value, p.unit).value);
        }
    }
    Ok(env)
}

#[derive(Debug, Clone)]
pub struct CachedStepEntry {
    pub step_hash: u64,
    pub solid_handle: u64,
    pub snapshot: ConstructiveStepSnapshot,
    /// WP-S4: the geometric-invariant measurement of this step (replayed on a cache hit so the
    /// coverage notes of a verified feature are never lost to the cache).
    pub invariant_report: Option<FeatureInvariantReport>,
}

#[derive(Debug, Clone)]
pub struct EvaluationReport {
    pub snapshots: Vec<ConstructiveStepSnapshot>,
    pub final_handle: Option<u64>,
    pub cache_hits: usize,
    pub kernel_calls: usize,
    /// WP-S4: the auditable geometric-invariant reports of the fillet/chamfer steps, in step
    /// order. Each report says which checks were enforced and — via `coverage_notes` /
    /// `volume_check_disabled_reason` — which could not be, so a caller can never read an `Ok`
    /// without knowing whether the invariant layer was able to measure the result.
    pub feature_invariants: Vec<FeatureInvariantReport>,
}

/// Incremental Feature DAG Evaluator with deterministic structural hashing.
#[derive(Default)]
pub struct IncrementalDagEvaluator {
    cache: HashMap<usize, CachedStepEntry>,
}

impl IncrementalDagEvaluator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    pub fn evaluate(
        &mut self,
        module: &ModuleAst,
        kernel: &dyn GeometryKernelTrait,
    ) -> Result<EvaluationReport, String> {
        self.evaluate_with_overrides(module, kernel, &HashMap::new())
    }

    /// WP-I10 (M10): evaluate the module with an explicit parameter override set — one design
    /// table row / sweep configuration. Unspecified parameters keep their declared defaults.
    ///
    /// Overrides go through [`parameter_env`] (the S08 validation path), so an unknown name or a
    /// value outside a declared `@param` bound is an `Err`, never a silently clamped config.
    /// The incremental DAG cache is keyed by the evaluated argument hash, so successive
    /// configurations with different parameter values cannot re-serve each other's geometry.
    pub fn evaluate_with_overrides(
        &mut self,
        module: &ModuleAst,
        kernel: &dyn GeometryKernelTrait,
        overrides: &HashMap<String, f64>,
    ) -> Result<EvaluationReport, String> {
        // S08 + WP-I10: parameter declarations and the requested overrides are validated before
        // any feature runs, so a duplicate name, an unknown override or an out-of-range value can
        // never silently reach the kernel.
        let env = parameter_env(module, overrides)?;
        // Solids emitted by earlier pipelines, addressable by their `let` name.
        let mut solid_env: HashMap<String, u64> = HashMap::new();
        let solved_sketches = solve_module_sketches(&module.sketches)?;

        let mut snapshots = Vec::new();
        let mut cache_hits = 0usize;
        let mut kernel_calls = 0usize;
        let mut step_index = 0usize;
        let mut current_handle: Option<u64> = None;
        let mut prev_hash: u64 = 0x9E37_79B9_7F4A_7C15;
        // WP-S4: one measurement report per fillet/chamfer step. The reports travel with the
        // evaluation result so a capability that could not be measured is visible to the caller
        // instead of being silently trusted.
        let mut feature_invariants: Vec<FeatureInvariantReport> = Vec::new();

        for pipeline in &module.features {
            current_handle = None;
            for call in &pipeline.steps {
                let eval_args = eval_call_args(call, &env, &solid_env, &solved_sketches)?;
                let step_hash = compute_step_hash(prev_hash, &call.op_name, &eval_args);

                if let Some(cached) = self.cache.get(&step_index) {
                    if cached.step_hash == step_hash {
                        cache_hits += 1;
                        current_handle = Some(cached.solid_handle);
                        snapshots.push(cached.snapshot.clone());
                        if let Some(report) = &cached.invariant_report {
                            feature_invariants.push(report.clone());
                        }
                        prev_hash = step_hash;
                        step_index += 1;
                        continue;
                    }
                }

                // Cache miss: execute real kernel call and invalidate downstream steps
                kernel_calls += 1;
                let mut step_reports: Vec<FeatureInvariantReport> = Vec::new();
                let (new_handle, op_kind, feat_name) = execute_call_on_kernel(
                    kernel,
                    current_handle,
                    call,
                    &eval_args,
                    &pipeline.var_name,
                    &solved_sketches,
                    &mut step_reports,
                )?;
                let mut snap = kernel.export_snapshot(new_handle, step_index, &feat_name, op_kind, call.span)?;
                snap.feature_name = feat_name;

                // WP-S9 (register S13): `volume_before_mm3` / `volume_delta_mm3` must describe the
                // WHOLE feature step, not just the last internal boolean the feature performs.
                // A composite feature runs several kernel booleans internally — `counterbore` cuts a
                // through bore and then a counterbore pocket, `pattern_circular` / `linear_pattern`
                // cut one hole per instance — so the kernel's per-handle before-volume is the
                // previous *intermediate* and the exported delta under-counted every earlier cut
                // (the audited 109.579 -> 36.945 mm^3 counterbore case). Two more cases lose the
                // hand-off entirely: a boolean that names its input explicitly (`base = a` on an
                // already-built solid) and a backend that de-duplicates an operand and hands the
                // same handle back (register E46: `volume_before = 0` on that chain). In all three
                // cases the step's real input is a solid we can measure, so rewrite the pair from
                // it: `delta == after - before` and `before == the consumed solid's volume`.
                let explicit_base_handle = eval_args.iter().find_map(|(name, value)| match value {
                    EvalVal::Solid(handle) if name == "base" || name == "target" => Some(*handle),
                    _ => None,
                });
                // Composite features always operate on the pipeline's current solid.
                let composite_feature = matches!(
                    call.op_name.as_str(),
                    "counterbore" | "pattern_circular" | "linear_pattern"
                );
                let step_base_handle = if composite_feature {
                    current_handle
                } else if explicit_base_handle.is_some() {
                    explicit_base_handle
                } else if snap.volume_before_mm3 == 0.0 {
                    // A consumed current handle whose reported before-volume is the documented
                    // placeholder 0 is the E46 dishonesty; measure the real input instead.
                    current_handle
                } else {
                    None
                };
                if let Some(base_handle) = step_base_handle {
                    if let Ok(base_metrics) = kernel.solid_metrics(base_handle) {
                        snap.volume_before_mm3 = base_metrics.volume_mm3;
                        snap.volume_delta_mm3 = snap.volume_after_mm3 - base_metrics.volume_mm3;
                    }
                }

                self.cache.insert(
                    step_index,
                    CachedStepEntry {
                        step_hash,
                        solid_handle: new_handle,
                        snapshot: snap.clone(),
                        invariant_report: step_reports.first().cloned(),
                    },
                );
                feature_invariants.extend(step_reports);
                // Invalidate steps > step_index in case topology changed
                self.cache.retain(|&idx, _| idx <= step_index);

                current_handle = Some(new_handle);
                snapshots.push(snap);
                prev_hash = step_hash;
                step_index += 1;
            }
            // A `let <name> = ...` pipeline publishes the solid it emits, so
            // later pipelines can reference it by that name.
            if let Some(handle) = current_handle {
                solid_env.insert(pipeline.var_name.clone(), handle);
            }
        }

        Ok(EvaluationReport {
            snapshots,
            final_handle: current_handle,
            cache_hits,
            kernel_calls,
            feature_invariants,
        })
    }
}

#[derive(Debug, Clone)]
enum EvalVal {
    Scalar(f64),
    Vec3([f64; 3]),
    Text(String),
    Selector(SemanticSelectorContract),
    /// Handle to a solid produced earlier in this evaluation, addressable by
    /// the name of the `let` pipeline that emitted it (T12.1).
    Solid(u64),
}

impl EvalVal {
    /// Value kind used by type-mismatch diagnostics. Exhaustive on purpose:
    /// every variant is named, so a new variant cannot slide through a
    /// catch-all arm unnoticed.
    fn type_name(&self) -> &'static str {
        match self {
            Self::Scalar(_) => "a scalar",
            Self::Vec3(_) => "a 3-vector",
            Self::Text(_) => "a string",
            Self::Selector(_) => "a topology selector",
            Self::Solid(_) => "a solid reference",
        }
    }
}

fn eval_call_args(
    call: &PipelineCall,
    env: &HashMap<String, f64>,
    solid_env: &HashMap<String, u64>,
    solved_sketches: &HashMap<String, Vec<[f64; 2]>>,
) -> Result<Vec<(String, EvalVal)>, String> {
    let mut out = Vec::with_capacity(call.args.len());
    for a in &call.args {
        if a.name == "sketch" {
            if let Expr::Ident(id, _) = &a.value {
                if solved_sketches.contains_key(id) {
                    out.push((a.name.clone(), EvalVal::Text(id.clone())));
                    continue;
                }
            }
        }
        out.push((a.name.clone(), eval_expr(&a.value, env, solid_env)?));
    }
    Ok(out)
}

/// Single-environment scalar evaluation used by the bidirectional rewriter,
/// where only module parameters (no solids) can appear.
pub fn eval_expr_scalar(expr: &Expr, env: &HashMap<String, f64>) -> Result<f64, String> {
    eval_scalar_expr(expr, env, &HashMap::new())
}

fn eval_scalar_expr(expr: &Expr, env: &HashMap<String, f64>, solid_env: &HashMap<String, u64>) -> Result<f64, String> {
    match eval_expr(expr, env, solid_env)? {
        EvalVal::Scalar(v) => Ok(v),
        EvalVal::Vec3(_) => Err("Expected a scalar expression, found a 3-vector".into()),
        EvalVal::Text(_) => Err("Expected a scalar expression, found a string".into()),
        EvalVal::Selector(_) => Err("Expected a scalar expression, found a topology selector".into()),
        EvalVal::Solid(h) => Err(format!(
            "Expected a scalar expression, found a solid reference (handle {})",
            h
        )),
    }
}

fn eval_expr(expr: &Expr, env: &HashMap<String, f64>, solid_env: &HashMap<String, u64>) -> Result<EvalVal, String> {
    match expr {
        Expr::Number { value, unit, .. } => {
            if *unit == PhysicalUnit::Degree {
                Ok(EvalVal::Scalar(*value))
            } else {
                Ok(EvalVal::Scalar(Quantity::from_contract_unit(*value, *unit).value))
            }
        }
        Expr::String(s, _) => Ok(EvalVal::Text(s.clone())),
        Expr::Ident(name, _) => {
            // Resolution order is fixed: scalar parameter environment first,
            // then the solids emitted by earlier pipelines, then a hard error.
            // A solid name is never silently treated as 0 / a default solid.
            if let Some(value) = env.get(name) {
                return Ok(EvalVal::Scalar(*value));
            }
            if let Some(handle) = solid_env.get(name) {
                return Ok(EvalVal::Solid(*handle));
            }
            Err(format!("Undefined parameter or solid reference '{}'", name))
        }
        Expr::VecLit(items, _) => {
            let mut v = [0.0; 3];
            for (i, it) in items.iter().take(3).enumerate() {
                v[i] = eval_scalar_expr(it, env, solid_env)?;
            }
            Ok(EvalVal::Vec3(v))
        }
        Expr::Selector(sel, _) => Ok(EvalVal::Selector(sel.clone())),
        Expr::UnaryNeg(inner, _) => Ok(EvalVal::Scalar(-eval_scalar_expr(inner, env, solid_env)?)),
        Expr::Binary { op, left, right, .. } => {
            let l = eval_scalar_expr(left, env, solid_env)?;
            let r = eval_scalar_expr(right, env, solid_env)?;
            let res = match op {
                BinaryOp::Add => l + r,
                BinaryOp::Sub => l - r,
                BinaryOp::Mul => l * r,
                BinaryOp::Div => {
                    if r.abs() < 1e-15 {
                        return Err("Division by zero in AetherScript expression".into());
                    }
                    l / r
                }
            };
            Ok(EvalVal::Scalar(res))
        }
    }
}

// ---------------------------------------------------------------------------
// Typed argument readers (T12.1). Each returns `Err` when the argument is
// present but carries another value kind, so a solid reference can never be
// silently read as a scalar / vector / selector default.
// ---------------------------------------------------------------------------

fn arg_type_error(key: &str, expected: &str, actual: &EvalVal) -> String {
    format!("Argument '{}' expects {}, got {}", key, expected, actual.type_name())
}

fn get_scalar(args: &[(String, EvalVal)], key: &str, default: f64) -> Result<f64, String> {
    for (k, v) in args {
        if k == key {
            return match v {
                EvalVal::Scalar(val) => Ok(*val),
                other => Err(arg_type_error(key, "a scalar", other)),
            };
        }
    }
    Ok(default)
}

fn get_vec3(args: &[(String, EvalVal)], key: &str, default: [f64; 3]) -> Result<[f64; 3], String> {
    for (k, v) in args {
        if k == key {
            return match v {
                EvalVal::Vec3(val) => Ok(*val),
                other => Err(arg_type_error(key, "a 3-vector", other)),
            };
        }
    }
    Ok(default)
}

fn get_text(args: &[(String, EvalVal)], key: &str, default: &str) -> Result<String, String> {
    for (k, v) in args {
        if k == key {
            return match v {
                EvalVal::Text(val) => Ok(val.clone()),
                other => Err(arg_type_error(key, "a string", other)),
            };
        }
    }
    Ok(default.to_string())
}

fn get_selector(args: &[(String, EvalVal)], key: &str) -> Result<SemanticSelectorContract, String> {
    for (k, v) in args {
        if k == key {
            return match v {
                EvalVal::Selector(sel) => Ok(sel.clone()),
                other => Err(arg_type_error(key, "a topology selector", other)),
            };
        }
    }
    Ok(SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(aether_contracts::EdgeConvexityTag::Convex),
    })
}

/// Read an argument that must carry a solid emitted earlier in the evaluation.
/// `Ok(None)` means the argument is absent, so the caller applies its default.
fn get_solid(args: &[(String, EvalVal)], key: &str) -> Result<Option<u64>, String> {
    for (k, v) in args {
        if k == key {
            return match v {
                EvalVal::Solid(handle) => Ok(Some(*handle)),
                other => Err(arg_type_error(key, "a solid reference", other)),
            };
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------------------
// Contract v3.2 (M11 transform subset) argument readers.
//
// `translate(dx, dy, dz)` / `rotate(axis, angle)` / `scale(factor)` are written positionally in the
// plan, while every other operator in this DSL uses named arguments. Both forms are accepted: the
// named form is tried first, and an absent name falls back to the parser's positional name
// (`arg0`, `arg1`, ...), so neither spelling silently reads a default.
// ---------------------------------------------------------------------------

/// The solid a transform applies to: explicit `base = <entity>` first, else the pipeline's
/// current solid, else a diagnostic. A transform never invents a solid.
fn transform_base(args: &[(String, EvalVal)], cur_handle: Option<u64>, op: &str) -> Result<u64, String> {
    if let Some(handle) = get_solid(args, "base")? {
        return Ok(handle);
    }
    cur_handle.ok_or_else(|| {
        format!("{op} requires an existing solid: chain it after a solid-producing step, or bind `base = <entity>`")
    })
}

fn positional_arg(args: &[(String, EvalVal)], position: usize) -> Option<&EvalVal> {
    let key = format!("arg{position}");
    args.iter().find(|(k, _)| *k == key).map(|(_, value)| value)
}

fn get_scalar_at(args: &[(String, EvalVal)], key: &str, position: usize, default: f64) -> Result<f64, String> {
    if args.iter().any(|(k, _)| k == key) {
        return get_scalar(args, key, default);
    }
    match positional_arg(args, position) {
        Some(EvalVal::Scalar(value)) => Ok(*value),
        Some(other) => Err(arg_type_error(key, "a scalar", other)),
        None => Ok(default),
    }
}

fn get_text_at(args: &[(String, EvalVal)], key: &str, position: usize, default: &str) -> Result<String, String> {
    if args.iter().any(|(k, _)| k == key) {
        return get_text(args, key, default);
    }
    match positional_arg(args, position) {
        Some(EvalVal::Text(value)) => Ok(value.clone()),
        Some(other) => Err(arg_type_error(key, "a string", other)),
        None => Ok(default.to_string()),
    }
}

/// Contract v3.2 (D-017 Q2): the DSL rotation axis is the case-insensitive name `x` / `y` / `z`.
/// Any other name is an explicit `Err` — never a silent rotation about an implicit default axis.
fn rotation_axis_vector(axis: &str) -> Result<[f64; 3], String> {
    match axis.trim().to_ascii_lowercase().as_str() {
        "x" => Ok([1.0, 0.0, 0.0]),
        "y" => Ok([0.0, 1.0, 0.0]),
        "z" => Ok([0.0, 0.0, 1.0]),
        other => Err(format!(
            "rotate: unknown axis '{other}'; expected the case-insensitive name \"x\", \"y\" or \"z\", \
             refusing to rotate about an implicit default axis"
        )),
    }
}

/// S15: a primitive dimension must be a finite positive size.
///
/// A zero or negative dimension used to reach the kernel and build a degenerate
/// or negative-volume solid while the evaluation still reported success; that is
/// exactly the silent-error class this evaluator must not have, so the argument
/// is refused before the kernel is called.
fn positive_dimension(op: &str, key: &str, value: f64) -> Result<f64, String> {
    if !value.is_finite() || value <= 0.0 {
        return Err(format!(
            "{op}: argument '{key}' must be a finite positive dimension (mm), got {value}; \
             negative/zero dimensions are rejected instead of building a degenerate solid"
        ));
    }
    Ok(value)
}

/// S15: `revolve(inner_radius = 0)` is a legal solid of revolution, so this
/// variant only forbids negative sizes.
fn non_negative_dimension(op: &str, key: &str, value: f64) -> Result<f64, String> {
    if !value.is_finite() || value < 0.0 {
        return Err(format!(
            "{op}: argument '{key}' must be a finite non-negative dimension (mm), got {value}"
        ));
    }
    Ok(value)
}

/// S07: a pattern count must be an integer in `1..=max`.
///
/// Out-of-range counts used to be silently clamped (`48 -> 32`,
/// `100000 -> 16`), which delivers a different array than the one requested
/// while reporting success.
fn pattern_count(op: &str, key: &str, value: f64, max: usize) -> Result<usize, String> {
    let rounded = value.round();
    if !value.is_finite() || (value - rounded).abs() > 1e-9 || rounded < 1.0 || rounded > max as f64 {
        return Err(format!(
            "{op}: argument '{key}' must be an integer count in 1..={max}, got {value}; \
             an out-of-range pattern count is rejected instead of being silently clamped"
        ));
    }
    Ok(rounded as usize)
}

/// Primary operand of a boolean: an explicit named solid (`base = <entity>`,
/// or `target = <entity>` as the legacy alias), else the pipeline's current
/// solid, else a diagnostic.
fn resolve_boolean_base(args: &[(String, EvalVal)], cur_handle: Option<u64>, op_name: &str) -> Result<u64, String> {
    if let Some(handle) = get_solid(args, "base")? {
        return Ok(handle);
    }
    if let Some(handle) = get_solid(args, "target")? {
        return Ok(handle);
    }
    cur_handle.ok_or_else(|| {
        format!(
            "{} requires an existing base solid: bind `base = <entity>` to an earlier pipeline or chain it after a solid-producing step",
            op_name
        )
    })
}

/// Cylindrical cutting tool used by `drill_hole` / `hole_wizard` / the
/// primitive-tool form of `boolean_subtract`.
///
/// S14: `thread = "M8"` used to be answered with a plain 9 mm clearance hole
/// (the M8 tap-drill diameter) while reporting success. Thread modelling is not
/// implemented, so the argument is refused explicitly and the error points at the
/// supported route: a plain hole plus a drawing annotation.
fn build_drill_tool(
    kernel: &dyn GeometryKernelTrait,
    args: &[(String, EvalVal)],
    tag: &str,
    op_name: &str,
) -> Result<u64, String> {
    let thread = get_text(args, "thread", "")?;
    if !thread.trim().is_empty() {
        return Err(format!(
            "{op_name}: argument 'thread' (\"{thread}\") is not implemented — thread modelling is not supported, \
             so silently drilling a plain clearance hole instead would deliver the wrong feature. \
             Use a plain hole (drill_hole with an explicit `diameter`) plus a drawing annotation for {thread}, \
             or the mechanical-feature thread route."
        ));
    }
    let default_d = 20.0;
    let r = get_scalar(args, "diameter", default_d)? * 0.5;
    let r = get_scalar(args, "radius", r)?;
    let r = positive_dimension(op_name, "diameter/radius", r)?;
    let depth = positive_dimension(op_name, "depth", get_scalar(args, "depth", 60.0)?)?;
    let center = get_vec3(args, "center", [50.0, 40.0, 0.0])?;
    let axis = get_vec3(args, "axis", [0.0, 0.0, 1.0])?;
    kernel.create_cylinder(r, depth, center, axis, tag)
}

fn solve_module_sketches(sketches: &[SketchDecl]) -> Result<HashMap<String, Vec<[f64; 2]>>, String> {
    let mut map = HashMap::new();
    for sk in sketches {
        if sk.items.is_empty() {
            continue;
        }
        let mut solver = PlanarSketchSolver::default();
        let mut pt_ids: HashMap<String, usize> = HashMap::new();
        let mut pt_order: Vec<String> = Vec::new();
        let mut line_ids: HashMap<String, usize> = HashMap::new();
        let mut line_pairs: Vec<(usize, usize)> = Vec::new();
        let mut circle_ids: HashMap<String, usize> = HashMap::new();

        for item in &sk.items {
            match item {
                SketchItemAst::Point { name, x, y, fixed } => {
                    let id = solver.add_point(*x, *y, *fixed);
                    pt_ids.insert(name.clone(), id);
                    pt_order.push(name.clone());
                }
                SketchItemAst::Line { name, p1, p2 } => {
                    if let (Some(&i1), Some(&i2)) = (pt_ids.get(p1), pt_ids.get(p2)) {
                        let id = solver.add_line(i1, i2);
                        line_ids.insert(name.clone(), id);
                        line_pairs.push((i1, i2));
                    }
                }
                SketchItemAst::Circle {
                    name,
                    center,
                    radius,
                    fixed_radius,
                } => {
                    if let Some(&cid) = pt_ids.get(center) {
                        let id = solver.add_circle(cid, *radius, *fixed_radius);
                        circle_ids.insert(name.clone(), id);
                    }
                }
                SketchItemAst::Constraint { kind, args, scalar } => match kind.as_str() {
                    "horizontal" => {
                        if let Some(&l) = args.first().and_then(|a| line_ids.get(a)) {
                            solver.add_constraint(SketchConstraint::Horizontal { line: l });
                        }
                    }
                    "vertical" => {
                        if let Some(&l) = args.first().and_then(|a| line_ids.get(a)) {
                            solver.add_constraint(SketchConstraint::Vertical { line: l });
                        }
                    }
                    "parallel" => {
                        if let (Some(&l1), Some(&l2)) = (
                            args.first().and_then(|a| line_ids.get(a)),
                            args.get(1).and_then(|a| line_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::Parallel { line1: l1, line2: l2 });
                        }
                    }
                    "perpendicular" => {
                        if let (Some(&l1), Some(&l2)) = (
                            args.first().and_then(|a| line_ids.get(a)),
                            args.get(1).and_then(|a| line_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::Perpendicular { line1: l1, line2: l2 });
                        }
                    }
                    "coincident" => {
                        if let (Some(&p1), Some(&p2)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| pt_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::Coincident { p1, p2 });
                        }
                    }
                    "distance" => {
                        if let (Some(&p1), Some(&p2), Some(d)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| pt_ids.get(a)),
                            *scalar,
                        ) {
                            solver.add_constraint(SketchConstraint::DistancePointPoint { p1, p2, dist: d });
                        }
                    }
                    "tangent" => {
                        if let (Some(&l), Some(&c)) = (
                            args.first().and_then(|a| line_ids.get(a)),
                            args.get(1).and_then(|a| circle_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::TangentLineCircle { line: l, circle: c });
                        }
                    }
                    "symmetric" => {
                        if let (Some(&p1), Some(&p2), Some(&ax)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| pt_ids.get(a)),
                            args.get(2).and_then(|a| line_ids.get(a)),
                        ) {
                            solver.add_constraint(SketchConstraint::SymmetricPointsAboutAxis { p1, p2, axis_line: ax });
                        }
                    }
                    "dist_line" => {
                        if let (Some(&pt), Some(&ln), Some(d)) = (
                            args.first().and_then(|a| pt_ids.get(a)),
                            args.get(1).and_then(|a| line_ids.get(a)),
                            *scalar,
                        ) {
                            solver.add_constraint(SketchConstraint::DistancePointLine {
                                point: pt,
                                line: ln,
                                dist: d,
                            });
                        }
                    }
                    _ => {}
                },
            }
        }
        let _res = solver.solve(30, 1e-9);
        let loop_pts = extract_closed_sketch_loop(&solver, &pt_ids, &pt_order, &line_pairs);
        if loop_pts.len() >= 3 {
            map.insert(sk.name.clone(), loop_pts);
        }
    }
    Ok(map)
}

fn extract_closed_sketch_loop(
    solver: &PlanarSketchSolver,
    pt_ids: &HashMap<String, usize>,
    pt_order: &[String],
    line_pairs: &[(usize, usize)],
) -> Vec<[f64; 2]> {
    if line_pairs.len() >= 3 {
        let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(a, b) in line_pairs {
            if a != b {
                adj.entry(a).or_default().push(b);
                adj.entry(b).or_default().push(a);
            }
        }
        // Walk from the first vertex in a degree>=2 component to recover the closed boundary loop
        let cycle_start = line_pairs
            .iter()
            .map(|&(a, _)| a)
            .find(|a| adj.get(a).is_some_and(|nbrs| nbrs.len() >= 2));
        if let Some(start) = cycle_start {
            let mut visited = Vec::new();
            let mut prev = usize::MAX;
            let mut curr = start;
            for _ in 0..=line_pairs.len() {
                visited.push(curr);
                let Some(nbrs) = adj.get(&curr) else {
                    break;
                };
                let next_opt = nbrs
                    .iter()
                    .copied()
                    .find(|&nb| nb != prev && (nb == start || !visited.contains(&nb)));
                match next_opt {
                    Some(next) if next == start && visited.len() >= 3 => {
                        return visited
                            .into_iter()
                            .map(|id| [solver.points[id].x, solver.points[id].y])
                            .collect();
                    }
                    Some(next) => {
                        prev = curr;
                        curr = next;
                    }
                    None => break,
                }
            }
        }
    }
    pt_order
        .iter()
        .filter_map(|name| pt_ids.get(name))
        .map(|&id| [solver.points[id].x, solver.points[id].y])
        .collect()
}

// ============================================================================
// WP-S4 — geometric invariants for material-removal features (S09 / A01 / A03)
// ============================================================================
//
// Why this lives in the evaluator and not in the OCCT backend: the only result invariants in the
// tree were in `aether-kernel-occt/src/features.rs`, and that whole crate is behind
// `cfg(feature = "occt")` (contract D14). The default product build therefore ran *no* result
// invariant at all, which is how the audited silent failures shipped:
//
// * S09 — `fillet(radius = 40mm)` on a 100 x 80 x 50 plate "succeeded" with a body of
//   191,313 mm^3 (the plate is 400,000) and `watertight = true`; `fillet(radius = 20mm)` on a
//   10 mm cube "succeeded" at 118.54 mm^3 (-88 %). A radius that cannot fit was silently
//   executed anyway, and the self-healing path silently reduced R6 to R0.49 and still reported
//   success.
// * A01/A03 — a 2 mm chamfer on a machined bracket *added* 46-55 mm^3 instead of removing
//   ~220 mm^3 (deep_test N3): a de-material feature must never add material.
//
// The invariant is measured on the result, not trusted from the feature call: the requested value
// is compared with what the result *is*, and a mismatch is an explicit `Err`. The checks are:
//
// 1. **Measured blend radius == requested radius (fillet only).** The blend faces are measured
//    from the result's face metadata: analytic faces additionally carry the producing feature
//    tag, OCCT faces are identified by subtracting the input's cylinder radii one-for-one. Only
//    the faces this call *added* are evidence, so chained features (`fillet(top, 6) |>
//    fillet(bottom, 2)`, both defaulting to tag "fillet") are judged on their own blend, not on
//    the earlier one. A result whose new blend radius differs from the request (R6 -> R0.49, or
//    an OCCT R40 that really produced an R6) is an `Err`. Tolerance is per backend: 1e-9 relative
//    for the analytic kernel's exact annotation, 1e-6 for OCCT.
// 2. **Volume direction + bounds (all-convex selections only).** A fillet/chamfer of a *convex*
//    edge only removes material, and the amount is bounded by the per-edge cross-section formula
//    integrated along the edge: `r^2 * (cot(theta/2) - (pi - theta)/2)` for a rolling-ball
//    fillet and `d^2 * sin(theta) / 2` for a chamfer. The measured removal must be a removal at
//    all (a de-material feature that adds material or changes nothing is an `Err`, register A03)
//    and must lie inside a backend-calibrated band around that closed form: `[0.9, 3] x` for the
//    faceted analytic blend, `[0.7, 3] x` for a true OCCT rolling ball, `[0.5, 3] x` for a
//    chamfer. This is what refuses the audited R40 plate (-52 %, removal 0.66x the closed form)
//    in the default build; R20/self-healing shrink is refused by the radius check above.
//
// There is deliberately **no direction-agnostic "the radius must fit the face span" bound**: an
// earlier revision had one and it read a plate's 20 mm thickness (parallel to the edge) as the
// limiting span, refusing legal vertical-edge fillets, and it also refused legal concave fillets.
// The kernel's own `Err` is the authority on whether a request is geometrically feasible.
//
// F07 guard (Phase 15A self-inflicted regression): a *concave* fillet legitimately ADDS material
// (an L-shaped body's reflex corner fills in; the audited legal gain is +42.92 mm^3 for r = 2,
// L = 50). The volume invariant is therefore applied **only when every selected edge is provably
// convex** (the WP-S3 convexity tags). Any concave / smooth-tangent / undecidable edge disables
// the volume checks and leaves only the measured-radius and topology checks; a part with
// free-form faces therefore never gets a volume verdict it cannot prove. If a check cannot be
// measured at all, the report says so in `coverage_notes` and the report travels with the
// `EvaluationReport`, so the gap is visible to the caller instead of silently trusted.

/// Relative tolerance of the measured blend radius on the **analytic** backend (register S09).
///
/// The analytic kernel annotates the blend face with the radius it actually built
/// (`cylinder_radius_mm`), so a legal fillet reproduces the request bit-for-bit; 1e-9 accepts
/// floating-point formatting noise and nothing coarser (R6 -> R0.49 is 12x off).
pub const INVARIANT_ANALYTIC_REL_TOL: f64 = 1e-9;

/// Relative tolerance of the measured blend radius on the **OCCT** backend (register S09).
///
/// OCCT surfaces are measured through their geometric parameters, so a few ULPs of relative error
/// are expected; 1e-6 is still four orders of magnitude below the observed silent reductions.
pub const INVARIANT_OCCT_REL_TOL: f64 = 1e-6;

/// Lower bound of the measured/expected material-removal ratio for an **analytic** fillet.
///
/// The analytic rolling-ball approximation is built from 2 planar chords and *over-cuts* the true
/// arc (`r^2*(1 - 1/sqrt(2))` vs `r^2*(1 - pi/4)`, i.e. 1.365x per isolated 90 deg edge); every
/// audited analytic fixture measures 1.05x..2.26x, so 0.9 keeps a safe margin while the audited
/// R40 broken body measures 0.66x and is refused.
const INVARIANT_ANALYTIC_FILLET_LOWER_FRACTION: f64 = 0.9;

/// Lower bound for an **OCCT** fillet: the true rolling ball removes at least ~0.74x the closed
/// form even at the half-span limit (all 12 edges of a cube with `r = edge/2` -> sphere), so 0.7
/// accepts real geometry and still refuses the 0.66x R40 broken body.
const INVARIANT_OCCT_FILLET_LOWER_FRACTION: f64 = 0.7;

/// Lower bound for a chamfer. The audited defect is a *direction* error, caught by the sign check;
/// a chamfer's magnitude bound only has to catch an order-of-magnitude loss (curved/hole-rim
/// edges in the selection may legitimately be un-machinable and contribute nothing).
const INVARIANT_CHAMFER_LOWER_FRACTION: f64 = 0.5;

/// Upper bound of the measured/expected material-removal ratio for a provably convex selection.
///
/// The analytic rolling-ball approximation builds the blend arc from 2 planar chords, whose
/// cross-section removes `r^2 * (1 - 1/sqrt(2))` instead of the true `r^2 * (1 - pi/4)`, i.e.
/// 1.3648x the closed-form amount for an isolated 90 deg edge; adjacent fillets additionally
/// interact at a shared corner (measured 2.26x on the 25 mm-radius plate whose 40 mm fillets
/// exactly fill the 50 mm face). The upper bound is therefore deliberately generous: it only has
/// to separate "a real fillet" from "a body that invented material".
const INVARIANT_VOLUME_UPPER_FRACTION: f64 = 3.0;

/// A convex edge whose dihedral angle is within this many degrees of flat has no corner to bevel
/// and is skipped by the analytic builder (`BEVEL_MIN_DIHEDRAL_DEVIATION_DEG` in
/// `aether-kernel/src/healing.rs`). The cross-section formula is singular there, so such edges are
/// left out of the expected-removal sum.
const INVARIANT_FLAT_EDGE_SKIP_DEG: f64 = 15.0;

/// Measured material-removal bounds of one provably convex feature (mm^3, positive).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeBoundsMm3 {
    /// Closed-form removal expected from the per-edge cross sections and the selected edge lengths.
    pub expected_removal_mm3: f64,
    /// Lower bound accepted for the measured removal.
    pub lower_removal_mm3: f64,
    /// Upper bound accepted for the measured removal.
    pub upper_removal_mm3: f64,
}

/// Measurement report of the WP-S4 invariants for one fillet/chamfer result.
///
/// This is the auditable record behind an `Ok` (or the diagnostic of an `Err`): it states which
/// checks were actually enforceable and why a check was disabled, so a caller can never read a
/// "passed" that silently skipped the volume invariant.
#[derive(Debug, Clone)]
pub struct FeatureInvariantReport {
    /// `"fillet"` or `"chamfer"`.
    pub op: &'static str,
    /// Radius (fillet) or distance (chamfer) requested by the program, in mm.
    pub requested_mm: f64,
    /// Number of edges the selector resolved on the input solid.
    pub selected_edge_count: usize,
    /// True only when every selected edge carries the WP-S3 `Convex` tag.
    pub all_selected_edges_convex: bool,
    /// Blend radii measured on the result's face metadata (analytic: tagged faces; OCCT: new
    /// cylinder radii). Empty when this backend/representation does not expose a measurable blend.
    pub measured_blend_radii_mm: Vec<f64>,
    /// `Some(true)` when the newly added blend faces carry the analytic producing-feature tag
    /// (the analytic kernel), `Some(false)` when they were identified by radius subtraction
    /// (OCCT face metadata has no provenance), `None` when no blend was measurable.
    pub blend_radius_is_analytic: Option<bool>,
    /// Relative tolerance used for the radius identity check, `None` when it was not enforceable.
    pub blend_radius_rel_tol: Option<f64>,
    /// True when the kernel itself reported a partially applied / degraded feature (contract
    /// D17/D-024: a partial success must carry a warning). The volume *magnitude* bound is then
    /// switched off — it cannot be calibrated against a partial application — while the volume
    /// direction and the measured radius of the produced blends are still checked.
    pub kernel_reported_degradation: bool,
    pub volume_before_mm3: f64,
    pub volume_after_mm3: f64,
    /// `after - before`: negative for a material-removal feature.
    pub volume_delta_mm3: f64,
    /// `Some` when the all-convex volume invariant ran.
    pub volume_bounds_mm3: Option<VolumeBoundsMm3>,
    /// Why the volume invariant did not run (concave selection = the F07 guard, unavailable
    /// metadata, or an uncalibratable expected value). `None` means it ran.
    pub volume_check_disabled_reason: Option<String>,
    /// Checks that could not be evaluated because the backend could not describe the solid.
    pub coverage_notes: Vec<String>,
}

/// The removal cross-section of a rolling-ball fillet of `radius` at interior material angle
/// `theta`, in mm^2.
///
/// The rolling ball is tangent to both faces, so the removed corner area is
/// `r^2 * cot(theta/2) - r^2 * (pi - theta)/2`; it is positive for every convex interior angle
/// `0 < theta < pi` and equals `r^2 * (1 - pi/4)` at the 90 deg box corner.
fn fillet_removal_cross_section_mm2(radius: f64, theta: f64) -> Option<f64> {
    let half = theta * 0.5;
    let cot = 1.0 / half.tan();
    let corner = (std::f64::consts::PI - theta) * 0.5;
    let k = cot - corner;
    let area = radius * radius * k;
    (k > 0.0 && area.is_finite()).then_some(area)
}

/// The removal cross-section of a chamfer of leg `distance` at interior material angle `theta`.
fn chamfer_removal_cross_section_mm2(distance: f64, theta: f64) -> Option<f64> {
    let area = 0.5 * distance * distance * theta.sin();
    (area.is_finite() && area > 0.0).then_some(area)
}

/// Interior material angle (radians) of a contract edge metadata record.
///
/// The contract reports the **exterior** dihedral angle: `270 deg` for a convex 90 deg box edge
/// and `90 deg` for a concave one (WP-S3 pins this convention), so the material occupies
/// `360 - dihedral`. Returns `None` outside the convex range `(0, pi)`.
fn interior_angle_rad(edge: &EdgeMetadataContract) -> Option<f64> {
    let deg = 360.0 - edge.dihedral_angle_deg;
    let rad = deg.to_radians();
    (rad.is_finite() && rad > 0.0 && rad < std::f64::consts::PI).then_some(rad)
}

/// True when a face list was produced by the analytic kernel.
///
/// The analytic backend tags every face with its producing feature (`brep.rs`), while the OCCT
/// metadata channel always reports an empty provenance (contract: cadrum records no face-level
/// history). The distinction matters because the two representations are not comparable
/// face-for-face; a check that compares their counts would be meaningless.
fn faces_look_analytic(faces: &[FaceMetadataContract]) -> bool {
    faces.iter().any(|face| !face.provenance_feature.is_empty())
}

/// WP-S4: verify that a fillet/chamfer `Ok` really executed the request.
///
/// The evaluator calls this immediately after a successful `apply_fillet` / `apply_chamfer`; it is
/// also the auditable entry point used by the WP-S4 tests to prove that the invariant layer does
/// not reject a legal concave fillet (F07 guard). On any mismatch it returns an `Err` that names
/// the feature, the requested value and the measured value.
pub fn verify_bevel_result(
    kernel: &dyn GeometryKernelTrait,
    op: &'static str,
    base_handle: u64,
    result_handle: u64,
    selector: &SemanticSelectorContract,
    requested_mm: f64,
    feature_tag: &str,
    kernel_reported_degradation: bool,
) -> Result<FeatureInvariantReport, String> {
    let before = kernel.solid_metrics(base_handle)?;
    let after = kernel.solid_metrics(result_handle)?;
    let delta = after.volume_mm3 - before.volume_mm3;
    let mut report = FeatureInvariantReport {
        op,
        requested_mm,
        selected_edge_count: 0,
        all_selected_edges_convex: false,
        measured_blend_radii_mm: Vec::new(),
        blend_radius_is_analytic: None,
        blend_radius_rel_tol: None,
        kernel_reported_degradation,
        volume_before_mm3: before.volume_mm3,
        volume_after_mm3: after.volume_mm3,
        volume_delta_mm3: delta,
        volume_bounds_mm3: None,
        volume_check_disabled_reason: None,
        coverage_notes: Vec::new(),
    };

    // ---- topology evidence -------------------------------------------------
    // A backend that cannot describe its own selection disables the checks it cannot support
    // instead of inventing a verdict (contract D17: an unmeasured claim is unknown, not true).
    let selected_ids = match kernel.query_selector(base_handle, selector) {
        Ok(ids) => ids,
        Err(reason) => {
            report
                .coverage_notes
                .push(format!("selector evidence unavailable: {reason}"));
            return Ok(report);
        }
    };
    if selected_ids.is_empty() {
        return Err(format!(
            "{op}: the selector resolved no edge on the input solid, so the feature cannot have \
             produced a {op} of {requested_mm:.6} mm; refusing to report the untouched body as a \
             successful {op} (WP-S4 geometric invariant, register S09)"
        ));
    }
    let base_edges = kernel.edge_metadata(base_handle).unwrap_or_default();
    let base_faces = kernel.face_metadata(base_handle).unwrap_or_default();
    let result_faces = kernel.face_metadata(result_handle).unwrap_or_default();
    let selected_edges: Vec<&EdgeMetadataContract> = base_edges
        .iter()
        .filter(|edge| selected_ids.contains(&edge.edge_id))
        .collect();
    if selected_edges.len() != selected_ids.len() {
        report.coverage_notes.push(format!(
            "edge metadata could only describe {} of {} selected edge id(s); topology and volume \
             checks skipped",
            selected_edges.len(),
            selected_ids.len()
        ));
        return Ok(report);
    }
    report.selected_edge_count = selected_edges.len();
    report.all_selected_edges_convex = selected_edges
        .iter()
        .all(|edge| edge.convexity == EdgeConvexityTag::Convex);

    // ---- 1. direction-aware fit bound (provably convex selections only) ----
    //
    // A rolling ball / chamfer puts a tangent contact `setback` mm into each adjacent face,
    // measured *perpendicular to the edge*; `setback = r / tan(theta_int/2)` for a rolling-ball
    // fillet (theta_int = material interior angle, `r` at a 90 deg corner) and `d` for a chamfer.
    // Two selected edges on the same face need `2 * setback` across the face; one needs
    // `setback`. The face extent used here is the bounding-box support width along the in-plane
    // direction perpendicular to the edge (`sum |d_axis| * bbox_extent_axis`), which is an upper
    // bound of the true face width and therefore cannot reject a legal feature by overestimating
    // the constraint. This is the *direction-aware* replacement of the review-blocking heuristic
    // that read a plate's 20 mm thickness (parallel to the edge) as the limiting span.
    //
    // The bound is applied only when every selected edge is provably convex: a concave fillet
    // legitimately fills a reflex corner (F07) and has no convex rolling-ball constraint, and a
    // mixed/undecidable selection is not given a verdict it cannot prove. If the metadata needed
    // to measure the constraint is unavailable the bound is skipped and the gap is recorded.
    if report.all_selected_edges_convex {
        match convex_request_fit_error(op, requested_mm, &selected_edges, &base_faces) {
            Ok(()) => {}
            Err(FitVerdict::Infeasible(message)) => return Err(message),
            Err(FitVerdict::Unmeasurable(reason)) => report
                .coverage_notes
                .push(format!("convex fit bound skipped: {reason}")),
        }
    } else {
        report.coverage_notes.push(
            "selection is not provably convex: no convex fit bound and no volume invariant are \
             imposed (F07 guard; a concave/free-form fillet may legally add material)"
                .to_string(),
        );
    }

    // ---- 2. a successful feature must have changed the representation ------
    // A `Ok(base)` no-op (the audited "empty selection / nothing machinable" class) leaves the
    // face count untouched. Only compared inside one representation family: the analytic and
    // OCCT face decompositions are not comparable (contract D16: metrics are never blended).
    if !base_faces.is_empty()
        && !result_faces.is_empty()
        && faces_look_analytic(&base_faces) == faces_look_analytic(&result_faces)
        && result_faces.len() <= base_faces.len()
    {
        return Err(format!(
            "{op}: the result has {} face(s) against the input's {}, i.e. the feature changed \
             nothing; refusing to report an untouched body as a successful {op} of {:.3} mm \
             (WP-S4 geometric invariant, register S09)",
            result_faces.len(),
            base_faces.len(),
            requested_mm
        ));
    }

    // ---- 3. measured blend radius must equal the requested radius ----------
    //
    // Only the faces this call *added* are evidence about this call: a chained feature on the
    // same solid (both calls default to tag "fillet") must not re-judge the earlier blend. The
    // input's cylinder radii are matched one-for-one against the result's, and whatever remains
    // unmatched is what the feature produced. Analytic faces additionally carry the producing
    // feature tag, which picks the 1e-9 tolerance; OCCT face metadata carries no provenance
    // (contract: cadrum keeps no face-level history), so it uses the 1e-6 tolerance.
    if op == "fillet" && !result_faces.is_empty() {
        let base_radii: Vec<f64> = base_faces
            .iter()
            .filter_map(|face| face.cylinder_radius_mm)
            .filter(|radius| radius.is_finite() && *radius > 0.0)
            .collect();
        let mut consumed = vec![false; base_radii.len()];
        let mut measured: Vec<f64> = Vec::new();
        let mut analytic_evidence = false;
        for face in &result_faces {
            let Some(radius) = face
                .cylinder_radius_mm
                .filter(|radius| radius.is_finite() && *radius > 0.0)
            else {
                continue;
            };
            // One-for-one radius match: this cylinder already existed on the input.
            let existing = (0..base_radii.len()).find(|&index| {
                !consumed[index] && (base_radii[index] - radius).abs() <= INVARIANT_OCCT_REL_TOL * radius.abs().max(1.0)
            });
            if let Some(index) = existing {
                consumed[index] = true;
                continue;
            }
            if !face.provenance_feature.is_empty() && face.provenance_feature == feature_tag {
                analytic_evidence = true;
            }
            measured.push(radius);
        }
        let rel_tol = if analytic_evidence {
            INVARIANT_ANALYTIC_REL_TOL
        } else {
            INVARIANT_OCCT_REL_TOL
        };
        report.measured_blend_radii_mm = measured.clone();
        report.blend_radius_is_analytic = Some(analytic_evidence);
        if measured.is_empty() {
            report.coverage_notes.push(
                "result exposes no newly added blend cylinder (free-form/toroidal blend, a \
                 repeated-radius blend indistinguishable from the input, or a backend without \
                 face radii); radius identity check skipped"
                    .to_string(),
            );
        } else {
            report.blend_radius_rel_tol = Some(rel_tol);
            for radius in &measured {
                let tolerance = rel_tol * requested_mm.abs().max(1.0) + 1e-12;
                if (radius - requested_mm).abs() > tolerance {
                    let ratio = if requested_mm > 0.0 {
                        radius / requested_mm
                    } else {
                        f64::NAN
                    };
                    return Err(format!(
                        "fillet: the result's newly produced blend radius is {radius:.9} mm, but \
                         the requested radius is {requested_mm:.9} mm ({:.4}% of the request, \
                         tolerance {:.3e} relative). A fillet that was silently shrunk/replaced \
                         must not be reported as a successful fillet (WP-S4 geometric invariant, \
                         register S09)",
                        ratio * 100.0,
                        rel_tol
                    ));
                }
            }
        }
    }

    // ---- 4. volume direction + bounds (provably convex selections only) ----
    if !report.all_selected_edges_convex {
        report.volume_check_disabled_reason = Some(
            "the selected edges are not all provably convex (WP-S3 convexity tags): a concave or \
             free-form fillet may legitimately add material (Phase 15A F07: a legal concave fillet \
             gains L*r^2*(1-pi/4), +42.92 mm^3 on the audited L-shape), so no volume sign/bound is \
             imposed"
                .to_string(),
        );
        return Ok(report);
    }

    // A fillet/chamfer of convex edges can only remove material; a removal of zero or a gain is
    // the A03 "de-material feature adds material" defect.
    let volume_noise_tolerance = INVARIANT_OCCT_REL_TOL * before.volume_mm3.abs().max(1.0) + 1e-9;
    if delta > volume_noise_tolerance {
        return Err(format!(
            "{op}: a {op} of convex edges may only remove material, but the result gained \
             {:.6} mm^3 (volume {:.6} -> {:.6} mm^3). Refusing a de-material feature that added \
             material (WP-S4 geometric invariant, register A03)",
            delta, before.volume_mm3, after.volume_mm3
        ));
    }
    let removal = -delta;
    if kernel_reported_degradation {
        report.volume_check_disabled_reason = Some(
            "the kernel reported a partially applied / degraded feature (success with a warning,              contract D17/D-024); the closed-form magnitude bound cannot be calibrated against a              partial application, so only the volume direction and the measured blend radii are              enforced"
                .to_string(),
        );
        return Ok(report);
    }
    // The analytic bevel engine only cuts planar-planar edges (`healing.rs::is_planar_planar`):
    // a selected edge whose adjacent faces are not both planes is skipped, so it must not
    // contribute to the expected removal. (OCCT's rolling ball handles curved edges too, so the
    // full selection is calibrated there.)
    let analytic_representation = faces_look_analytic(&result_faces);
    let face_surface: HashMap<u32, SurfaceTypeTag> = base_faces
        .iter()
        .map(|face| (face.face_id, face.surface_kind.clone()))
        .collect();
    let mut expected_removal = 0.0_f64;
    let mut expected_computable = true;
    for edge in &selected_edges {
        let Some(theta) = interior_angle_rad(edge) else {
            expected_computable = false;
            continue;
        };
        if analytic_representation {
            let planar_planar = edge.adjacent_face_ids.len() >= 2
                && edge
                    .adjacent_face_ids
                    .iter()
                    .all(|face_id| face_surface.get(face_id) == Some(&SurfaceTypeTag::Plane));
            if !planar_planar {
                continue;
            }
        }
        if (edge.dihedral_angle_deg - 180.0).abs() < INVARIANT_FLAT_EDGE_SKIP_DEG {
            // Near-flat edge: the analytic builder refuses to bevel it and the cross-section
            // formula is singular, so it contributes nothing to the expected removal.
            continue;
        }
        if !(edge.length_mm.is_finite() && edge.length_mm > 1e-3) {
            expected_computable = false;
            continue;
        }
        let cross_section = if op == "fillet" {
            fillet_removal_cross_section_mm2(requested_mm, theta)
        } else {
            chamfer_removal_cross_section_mm2(requested_mm, theta)
        };
        match cross_section {
            Some(area) => expected_removal += edge.length_mm * area,
            None => expected_computable = false,
        }
    }
    if !expected_computable
        || !expected_removal.is_finite()
        || expected_removal <= 1e-9 * before.volume_mm3.abs().max(1.0)
    {
        report.volume_check_disabled_reason = Some(
            "the closed-form expected removal could not be calibrated from the edge metadata \
             (unusable dihedral/length); the volume direction was still checked"
                .to_string(),
        );
        return Ok(report);
    }
    let lower_fraction = if op == "chamfer" {
        // The audited chamfer defect is a *direction* error (A03), already caught by the sign
        // check above; the magnitude bound only has to catch an order-of-magnitude loss.
        INVARIANT_CHAMFER_LOWER_FRACTION
    } else if analytic_representation {
        // The analytic blend is built from 2 planar chords and over-cuts the true arc, so its
        // measured removal is >= ~1.05x the closed form on every audited fixture; 0.9 keeps that
        // margin while the R40 broken body measures 0.66x and is refused.
        INVARIANT_ANALYTIC_FILLET_LOWER_FRACTION
    } else {
        // A true OCCT rolling-ball fillet removes at least ~0.74x the closed form even at the
        // half-span limit (all 12 edges of a cube with r = half the edge length -> sphere);
        // 0.7 accepts that and still refuses the 0.66x R40 broken body.
        INVARIANT_OCCT_FILLET_LOWER_FRACTION
    };
    let lower = lower_fraction * expected_removal;
    let upper = INVARIANT_VOLUME_UPPER_FRACTION * expected_removal;
    report.volume_bounds_mm3 = Some(VolumeBoundsMm3 {
        expected_removal_mm3: expected_removal,
        lower_removal_mm3: lower,
        upper_removal_mm3: upper,
    });
    if removal < lower || removal > upper {
        return Err(format!(
            "{op}: the measured material removal is {removal:.6} mm^3, outside the accepted \
             bounds [{lower:.6}, {upper:.6}] mm^3 around the closed-form {expected_removal:.6} \
             mm^3 for {} selected convex edge(s) of {op} size {requested_mm:.6} mm. Refusing a \
             result whose measured change does not match the request (WP-S4 geometric invariant, \
             register S09/A03)",
            selected_edges.len()
        ));
    }
    Ok(report)
}

/// Outcome of the direction-aware convex fit bound (`Ok(())` = the request fits).
enum FitVerdict {
    /// The request cannot be built: a face is narrower than the required tangent contacts.
    Infeasible(String),
    /// The metadata needed to measure the constraint is missing (no verdict is invented).
    Unmeasurable(String),
}

fn unit3(v: [f64; 3]) -> Option<[f64; 3]> {
    let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if norm.is_finite() && norm > 1e-12 {
        Some([v[0] / norm, v[1] / norm, v[2] / norm])
    } else {
        None
    }
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The direction-aware fit bound (see the call site): for every selected convex edge and every
/// adjacent face, the tangent contact of the feature must fit inside that face *perpendicular to
/// the edge*. A face that carries two or more selected edges must fit two contacts (`2 * setback`)
/// because the contacts come from opposite sides; a face with a single selected edge must fit one.
fn convex_request_fit_error(
    op: &'static str,
    requested_mm: f64,
    selected_edges: &[&EdgeMetadataContract],
    base_faces: &[FaceMetadataContract],
) -> Result<(), FitVerdict> {
    if base_faces.is_empty() {
        return Err(FitVerdict::Unmeasurable(
            "input face metadata is unavailable".to_string(),
        ));
    }
    let mut per_face_selected_edges: HashMap<u32, usize> = HashMap::new();
    for edge in selected_edges {
        for face_id in &edge.adjacent_face_ids {
            *per_face_selected_edges.entry(*face_id).or_insert(0) += 1;
        }
    }
    for edge in selected_edges {
        let Some(theta) = interior_angle_rad(edge) else {
            return Err(FitVerdict::Unmeasurable(format!(
                "edge {} has no usable interior dihedral angle ({})",
                edge.edge_id, edge.dihedral_angle_deg
            )));
        };
        if (edge.dihedral_angle_deg - 180.0).abs() < INVARIANT_FLAT_EDGE_SKIP_DEG {
            // Near-flat edge: no corner for the feature to sit in (the analytic builder skips it
            // too), so the singular `tan(theta/2)` setback does not apply.
            continue;
        }
        if !(edge.length_mm.is_finite() && edge.length_mm > 1e-3) {
            continue;
        }
        let Some(edge_dir) = unit3(edge.tangent) else {
            return Err(FitVerdict::Unmeasurable(format!(
                "edge {} has no usable tangent direction",
                edge.edge_id
            )));
        };
        let setback = if op == "chamfer" {
            requested_mm
        } else {
            requested_mm / (theta * 0.5).tan()
        };
        if !setback.is_finite() || setback <= 0.0 {
            return Err(FitVerdict::Unmeasurable(format!(
                "edge {} produced a non-finite tangent setback",
                edge.edge_id
            )));
        }
        for face_id in &edge.adjacent_face_ids {
            let Some(face) = base_faces.iter().find(|face| face.face_id == *face_id) else {
                return Err(FitVerdict::Unmeasurable(format!(
                    "face {face_id} is missing from the input face metadata"
                )));
            };
            let Some(normal) = unit3(face.normal) else {
                return Err(FitVerdict::Unmeasurable(format!("face {face_id} has no usable normal")));
            };
            // In-plane direction perpendicular to the edge; degenerate when the edge lies in the
            // face plane (impossible for a well-formed manifold edge) - then this face cannot be
            // measured and the whole bound stays unmeasured.
            let Some(perpendicular) = unit3(cross3(edge_dir, normal)) else {
                return Err(FitVerdict::Unmeasurable(format!(
                    "edge {} is parallel to face {face_id}'s normal",
                    edge.edge_id
                )));
            };
            // Bounding-box support width along the perpendicular direction: an upper bound of the
            // true face extent, so it cannot reject a legal feature by underestimating the face.
            let mut extent = 0.0_f64;
            for (axis, direction) in perpendicular.iter().enumerate() {
                let width = (face.bbox_max_mm[axis] - face.bbox_min_mm[axis]).abs();
                extent += direction.abs() * width;
            }
            if !extent.is_finite() || extent <= 1e-6 {
                continue;
            }
            let contacts = if per_face_selected_edges.get(face_id).copied().unwrap_or(1) >= 2 {
                2.0
            } else {
                1.0
            };
            let needed = contacts * setback;
            if needed > extent * (1.0 + INVARIANT_ANALYTIC_REL_TOL) + 1e-12 {
                let suggestion = extent / contacts;
                return Err(FitVerdict::Infeasible(format!(
                    "{op}: requested {} {:.3} mm cannot be built on this selection: edge {} meets \
                     face {} along {:.3} mm of perpendicular face width and the face carries {} \
                     selected edge(s), so the feature needs {:.3} mm of tangent contact \
                     perpendicular to the edge. Executing it anyway produces a body cut through \
                     itself while reporting success (the audited R40/R20 silent shrink, WP-S4 \
                     geometric invariant, register S09). Suggestion: request at most {:.3} mm, \
                     split the selection with axis/sphere filters, or widen the part.",
                    op,
                    requested_mm,
                    edge.edge_id,
                    face_id,
                    extent,
                    per_face_selected_edges.get(face_id).copied().unwrap_or(1),
                    needed,
                    suggestion
                )));
            }
        }
    }
    Ok(())
}

fn execute_call_on_kernel(
    kernel: &dyn GeometryKernelTrait,
    cur_handle: Option<u64>,
    call: &PipelineCall,
    args: &[(String, EvalVal)],
    var_name: &str,
    solved_sketches: &HashMap<String, Vec<[f64; 2]>>,
    feature_invariants: &mut Vec<FeatureInvariantReport>,
) -> Result<(u64, ConstructiveOpKind, String), String> {
    let tag = get_text(args, "tag", call.op_name.as_str())?;
    match call.op_name.as_str() {
        "box" => {
            let dx = positive_dimension("box", "dx", get_scalar(args, "dx", 100.0)?)?;
            let dy = positive_dimension("box", "dy", get_scalar(args, "dy", 80.0)?)?;
            let dz = positive_dimension("box", "dz", get_scalar(args, "dz", 50.0)?)?;
            let h = kernel.create_box(dx, dy, dz, var_name)?;
            Ok((h, ConstructiveOpKind::Extrude, var_name.to_string()))
        }
        "extrude" => {
            let sk_name = get_text(args, "sketch", "")?;
            let dist = positive_dimension("extrude", "distance", get_scalar(args, "distance", 50.0)?)?;
            let draft = get_scalar(args, "draft", 0.0)?;
            let origin = get_vec3(args, "origin", [0.0, 0.0, 0.0])?;
            let normal = get_vec3(args, "normal", [0.0, 0.0, 1.0])?;
            let pts_owned: Vec<[f64; 2]> = if let Some(sk) = solved_sketches.get(&sk_name) {
                sk.clone()
            } else {
                let w = positive_dimension("extrude", "width", get_scalar(args, "width", 100.0)?)?;
                let d = positive_dimension("extrude", "depth", get_scalar(args, "depth", 80.0)?)?;
                vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]]
            };
            let h = kernel.extrude_polygon(&pts_owned, origin, normal, dist, draft, &tag)?;
            if let Some(base) = cur_handle {
                let merged = kernel.boolean_op(base, h, ConstructiveOpKind::BooleanUnion, &tag)?;
                Ok((merged, ConstructiveOpKind::BooleanUnion, tag))
            } else {
                Ok((h, ConstructiveOpKind::Extrude, tag))
            }
        }
        "revolve" => {
            let sk_name = get_text(args, "sketch", "")?;
            let angle = get_scalar(args, "angle", 360.0)?;
            let axis_origin = get_vec3(args, "axis_origin", [0.0, 0.0, 0.0])?;
            let axis_dir = get_vec3(args, "axis", [0.0, 0.0, 1.0])?;
            let profile: Vec<[f64; 2]> = if let Some(sk) = solved_sketches.get(&sk_name) {
                sk.clone()
            } else {
                let r_in = non_negative_dimension("revolve", "inner_radius", get_scalar(args, "inner_radius", 10.0)?)?;
                let r_out = positive_dimension("revolve", "outer_radius", get_scalar(args, "outer_radius", 30.0)?)?;
                let h = positive_dimension("revolve", "height", get_scalar(args, "height", 40.0)?)?;
                vec![[r_in, 0.0], [r_out, 0.0], [r_out, h], [r_in, h]]
            };
            let h = kernel.revolve_profile(&profile, axis_origin, axis_dir, angle, &tag)?;
            if let Some(base) = cur_handle {
                let merged = kernel.boolean_op(base, h, ConstructiveOpKind::BooleanUnion, &tag)?;
                Ok((merged, ConstructiveOpKind::Revolve, tag))
            } else {
                Ok((h, ConstructiveOpKind::Revolve, tag))
            }
        }
        "sweep" => {
            let sk_name = get_text(args, "sketch", "")?;
            let profile: Vec<[f64; 2]> = if let Some(sk) = solved_sketches.get(&sk_name) {
                sk.clone()
            } else {
                let w = positive_dimension("sweep", "width", get_scalar(args, "width", 12.0)?)?;
                let h = positive_dimension("sweep", "height", get_scalar(args, "height", 8.0)?)?;
                vec![
                    [-w * 0.5, -h * 0.5],
                    [w * 0.5, -h * 0.5],
                    [w * 0.5, h * 0.5],
                    [-w * 0.5, h * 0.5],
                ]
            };
            let len = positive_dimension("sweep", "length", get_scalar(args, "length", 80.0)?)?;
            let bend = get_scalar(args, "bend_offset", 25.0)?;
            let path = [[0.0, 0.0, 0.0], [len * 0.5, 0.0, 0.0], [len, bend, 0.0]];
            let h = kernel.sweep_profile(&profile, &path, &tag)?;
            Ok((h, ConstructiveOpKind::SweepG2, tag))
        }
        "cylinder" => {
            let r = positive_dimension("cylinder", "radius", get_scalar(args, "radius", 10.0)?)?;
            let height = positive_dimension("cylinder", "height", get_scalar(args, "height", 50.0)?)?;
            let center = get_vec3(args, "center", [0.0, 0.0, 0.0])?;
            let axis = get_vec3(args, "axis", [0.0, 0.0, 1.0])?;
            let h = kernel.create_cylinder(r, height, center, axis, &tag)?;
            Ok((h, ConstructiveOpKind::Extrude, tag))
        }
        // ---- Cross-entity booleans (T12.1) -------------------------------
        // `base` (alias `target`) and `tool` may name solids emitted by
        // earlier pipelines; when absent the historical behaviour (current
        // pipeline solid + primitive tool) is preserved unchanged.
        "boolean_union" => {
            let base = resolve_boolean_base(args, cur_handle, "boolean_union")?;
            let tool = if let Some(handle) = get_solid(args, "tool")? {
                handle
            } else {
                let dx = positive_dimension("boolean_union", "dx", get_scalar(args, "dx", 30.0)?)?;
                let dy = positive_dimension("boolean_union", "dy", get_scalar(args, "dy", 30.0)?)?;
                let dz = positive_dimension("boolean_union", "dz", get_scalar(args, "dz", 20.0)?)?;
                let center = get_vec3(args, "center", [0.0, 0.0, 0.0])?;
                let pts = [
                    [center[0], center[1]],
                    [center[0] + dx, center[1]],
                    [center[0] + dx, center[1] + dy],
                    [center[0], center[1] + dy],
                ];
                kernel.extrude_polygon(&pts, [0.0, 0.0, center[2]], [0.0, 0.0, 1.0], dz, 0.0, &tag)?
            };
            let h = kernel.boolean_op(base, tool, ConstructiveOpKind::BooleanUnion, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanUnion, tag))
        }
        "boolean_intersect" => {
            let base = resolve_boolean_base(args, cur_handle, "boolean_intersect")?;
            let tool = if let Some(handle) = get_solid(args, "tool")? {
                handle
            } else {
                let r = positive_dimension("boolean_intersect", "radius", get_scalar(args, "radius", 40.0)?)?;
                let depth = positive_dimension("boolean_intersect", "depth", get_scalar(args, "depth", 80.0)?)?;
                let center = get_vec3(args, "center", [50.0, 40.0, -10.0])?;
                kernel.create_cylinder(r, depth, center, [0.0, 0.0, 1.0], &tag)?
            };
            let h = kernel.boolean_op(base, tool, ConstructiveOpKind::BooleanIntersect, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanIntersect, tag))
        }
        "boolean_subtract" => {
            let base = resolve_boolean_base(args, cur_handle, "boolean_subtract")?;
            let tool = if let Some(handle) = get_solid(args, "tool")? {
                handle
            } else {
                build_drill_tool(kernel, args, &tag, "boolean_subtract")?
            };
            let h = kernel.boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanSubtract, tag))
        }
        "drill_hole" | "hole_wizard" => {
            let base = cur_handle.ok_or("drill_hole requires an existing base solid")?;
            let tool = build_drill_tool(kernel, args, &tag, call.op_name.as_str())?;
            let h = kernel.boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanSubtract, tag))
        }
        "counterbore" => {
            let base = cur_handle.ok_or("counterbore requires an existing base solid")?;
            let center = get_vec3(args, "center", [50.0, 40.0, 0.0])?;
            let cb_r = positive_dimension("counterbore", "cbore_diam", get_scalar(args, "cbore_diam", 20.0)?)? * 0.5;
            let cb_d = positive_dimension("counterbore", "cbore_depth", get_scalar(args, "cbore_depth", 8.0)?)?;
            let b_r = positive_dimension("counterbore", "bore_diam", get_scalar(args, "bore_diam", 10.0)?)? * 0.5;
            let b_d = positive_dimension("counterbore", "bore_depth", get_scalar(args, "bore_depth", 50.0)?)?;
            let t1 = kernel.create_cylinder(b_r, b_d, center, [0.0, 0.0, 1.0], "cbore_through")?;
            let h1 = kernel.boolean_op(base, t1, ConstructiveOpKind::BooleanSubtract, "cbore_through")?;
            let t2 = kernel.create_cylinder(
                cb_r,
                cb_d,
                [center[0], center[1], b_d - cb_d],
                [0.0, 0.0, 1.0],
                "cbore_pocket",
            )?;
            let h2 = kernel.boolean_op(h1, t2, ConstructiveOpKind::BooleanSubtract, "counterbore")?;
            Ok((h2, ConstructiveOpKind::BooleanSubtract, "counterbore".into()))
        }
        "pattern_circular" => {
            let mut base = cur_handle.ok_or("pattern_circular requires an existing base solid")?;
            let count = pattern_count("pattern_circular", "count", get_scalar(args, "count", 6.0)?, 32)?;
            let pcd_r = positive_dimension("pattern_circular", "pcd", get_scalar(args, "pcd", 80.0)?)? * 0.5;
            let r = positive_dimension("pattern_circular", "hole_diam", get_scalar(args, "hole_diam", 8.0)?)? * 0.5;
            let center = get_vec3(args, "center", [50.0, 40.0, 0.0])?;
            let depth = positive_dimension("pattern_circular", "depth", get_scalar(args, "depth", 55.0)?)?;
            for k in 0..count {
                let ang = std::f64::consts::TAU * (k as f64) / (count as f64);
                let cx = center[0] + pcd_r * ang.cos();
                let cy = center[1] + pcd_r * ang.sin();
                let tool = kernel.create_cylinder(
                    r,
                    depth,
                    [cx, cy, center[2]],
                    [0.0, 0.0, 1.0],
                    &format!("pat_hole_{}", k),
                )?;
                base = kernel.boolean_op(
                    base,
                    tool,
                    ConstructiveOpKind::BooleanSubtract,
                    &format!("pat_hole_{}", k),
                )?;
            }
            Ok((base, ConstructiveOpKind::CircularPattern, "pattern_circular".into()))
        }
        "linear_pattern" => {
            let mut base = cur_handle.ok_or("linear_pattern requires an existing base solid")?;
            let cx = pattern_count("linear_pattern", "count_x", get_scalar(args, "count_x", 3.0)?, 16)?;
            let cy = pattern_count("linear_pattern", "count_y", get_scalar(args, "count_y", 1.0)?, 16)?;
            let sx = get_scalar(args, "spacing_x", 25.0)?;
            let sy = get_scalar(args, "spacing_y", 25.0)?;
            let r = positive_dimension("linear_pattern", "hole_diam", get_scalar(args, "hole_diam", 6.0)?)? * 0.5;
            let origin = get_vec3(args, "origin", [20.0, 20.0, 0.0])?;
            let depth = positive_dimension("linear_pattern", "depth", get_scalar(args, "depth", 55.0)?)?;
            for ix in 0..cx {
                for iy in 0..cy {
                    let pt = [origin[0] + ix as f64 * sx, origin[1] + iy as f64 * sy, origin[2]];
                    let tool =
                        kernel.create_cylinder(r, depth, pt, [0.0, 0.0, 1.0], &format!("lin_hole_{}_{}", ix, iy))?;
                    base = kernel.boolean_op(
                        base,
                        tool,
                        ConstructiveOpKind::BooleanSubtract,
                        &format!("lin_hole_{}_{}", ix, iy),
                    )?;
                }
            }
            Ok((base, ConstructiveOpKind::LinearPattern, "linear_pattern".into()))
        }
        "mirror" => {
            let base = cur_handle.ok_or("mirror requires an existing solid")?;
            let plane_origin = get_vec3(args, "plane_origin", [0.0, 0.0, 0.0])?;
            let plane_normal = get_vec3(args, "plane_normal", [1.0, 0.0, 0.0])?;
            let h = kernel.mirror_solid(base, plane_origin, plane_normal, true, &tag)?;
            Ok((h, ConstructiveOpKind::BooleanUnion, tag))
        }
        // ---- contract v3.2 (M11 transform subset): translate / rotate / scale ---------------
        // Each operator consumes the pipeline's current solid (or an explicit `base = <entity>`)
        // and asks the kernel for a NEW handle. The step is classified as `Transform`, and the
        // snapshot metrics are measured from the returned geometry — so a backend cannot fake a
        // transform by handing back the untransformed handle without the measured values exposing
        // it (the trait's default implementations are explicit `Err` for exactly that reason).
        "translate" => {
            let base = transform_base(args, cur_handle, "translate")?;
            let dx = get_scalar_at(args, "dx", 0, 0.0)?;
            let dy = get_scalar_at(args, "dy", 1, 0.0)?;
            let dz = get_scalar_at(args, "dz", 2, 0.0)?;
            if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
                return Err(format!(
                    "translate: delta must be finite, got [{dx}, {dy}, {dz}]; a NaN/infinite \
                     translation would produce NaN geometry while reporting success"
                ));
            }
            let h = kernel.translate_solid(base, [dx, dy, dz], &tag)?;
            Ok((h, ConstructiveOpKind::Transform, tag))
        }
        "rotate" => {
            let base = transform_base(args, cur_handle, "rotate")?;
            let axis_text = get_text_at(args, "axis", 0, "z")?;
            let angle = get_scalar_at(args, "angle", 1, 0.0)?;
            let axis = rotation_axis_vector(&axis_text)?;
            if !angle.is_finite() {
                return Err(format!("rotate: angle must be a finite number of degrees, got {angle}"));
            }
            let h = kernel.rotate_solid(base, axis, angle, &tag)?;
            Ok((h, ConstructiveOpKind::Transform, tag))
        }
        "scale" => {
            let base = transform_base(args, cur_handle, "scale")?;
            let factor = get_scalar_at(args, "factor", 0, 1.0)?;
            // A zero factor collapses the body and a negative one mirrors it; both used to be
            // exactly the kind of silent wrong solid this evaluator must refuse.
            if !factor.is_finite() || factor <= 0.0 {
                return Err(format!(
                    "scale: factor must be a finite positive dimensionless number, got {factor}; \
                     a zero/negative factor would build a degenerate or mirrored solid"
                ));
            }
            let h = kernel.scale_solid(base, factor, &tag)?;
            Ok((h, ConstructiveOpKind::Transform, tag))
        }
        "rib" => {
            let base = cur_handle.ok_or("rib requires an existing base solid")?;
            let w = positive_dimension("rib", "thickness", get_scalar(args, "thickness", 6.0)?)?;
            let len = positive_dimension("rib", "length", get_scalar(args, "length", 40.0)?)?;
            let h_rib = positive_dimension("rib", "height", get_scalar(args, "height", 25.0)?)?;
            let origin = get_vec3(args, "origin", [20.0, 37.0, 50.0])?;
            let pts = [
                [origin[0], origin[1]],
                [origin[0] + len, origin[1]],
                [origin[0] + len, origin[1] + w],
                [origin[0], origin[1] + w],
            ];
            let rib_solid = kernel.extrude_polygon(&pts, [0.0, 0.0, origin[2]], [0.0, 0.0, 1.0], h_rib, 0.0, &tag)?;
            let merged = kernel.boolean_op(base, rib_solid, ConstructiveOpKind::BooleanUnion, &tag)?;
            Ok((merged, ConstructiveOpKind::BooleanUnion, tag))
        }
        "fillet" => {
            let base = cur_handle.ok_or("fillet requires an existing base solid")?;
            let sel = get_selector(args, "target")?;
            let r = positive_dimension("fillet", "radius", get_scalar(args, "radius", 2.0)?)?;
            let (h, warning) = kernel.apply_fillet(base, &sel, r, &tag)?;
            // WP-S4: an `Ok` is still a claim. Measure the produced blend and refuse a result that
            // does not have the requested radius / change the volume in the requested direction
            // (register S09/A03). This lives here, not in the OCCT-only feature module, so the
            // default build is covered too. The report is kept so a caller can see which checks
            // were actually enforceable.
            feature_invariants.push(verify_bevel_result(
                kernel,
                "fillet",
                base,
                h,
                &sel,
                r,
                &tag,
                warning.is_some(),
            )?);
            Ok((h, ConstructiveOpKind::Fillet, tag))
        }
        "chamfer" => {
            let base = cur_handle.ok_or("chamfer requires an existing base solid")?;
            let sel = get_selector(args, "target")?;
            let d = positive_dimension("chamfer", "distance", get_scalar(args, "distance", 1.5)?)?;
            let h = kernel.apply_chamfer(base, &sel, d, &tag)?;
            // WP-S4: same invariant for the de-material chamfer; a chamfer that adds material is
            // exactly the audited A03 defect (`+46 mm^3` where `-220 mm^3` was requested).
            feature_invariants.push(verify_bevel_result(kernel, "chamfer", base, h, &sel, d, &tag, false)?);
            Ok((h, ConstructiveOpKind::Chamfer, tag))
        }
        "shell" => {
            let base = cur_handle.ok_or("shell requires an existing base solid")?;
            let sel = get_selector(args, "open_faces")?;
            let t = positive_dimension("shell", "thickness", get_scalar(args, "thickness", 2.0)?)?;
            let h = kernel.apply_shell(base, &sel, t, &tag)?;
            Ok((h, ConstructiveOpKind::ShellHollow, tag))
        }
        "sheetmetal_flange" | "route_tube_ybc" | "unfold_dxf" | "export_stp" => {
            // Register S10: these operations exist in the pipeline grammar but have no kernel
            // implementation. They used to return the input solid unchanged (or, for
            // `sheetmetal_flange`, a plain box) and report success — a silent no-op. An unimplemented
            // feature must be an explicit error that names the operation and a working alternative.
            Err(unsupported_feature_error(&call.op_name))
        }
        "loft_g3" | "blend_surface" => {
            let w0 = positive_dimension("loft_g3", "width", get_scalar(args, "width", 100.0)?)?;
            let d0 = positive_dimension("loft_g3", "depth", get_scalar(args, "depth", 60.0)?)?;
            let h = positive_dimension("loft_g3", "height", get_scalar(args, "height", 40.0)?)?;
            let taper = get_scalar(args, "taper", 0.65)?;
            let s0 = vec![[0.0, 0.0, 0.0], [w0, 0.0, 0.0], [w0, d0, 0.0], [0.0, d0, 0.0]];
            let s1 = vec![
                [w0 * (1.0 - taper) * 0.5, d0 * (1.0 - taper) * 0.5, h * 0.5],
                [w0 * (1.0 + taper) * 0.5, d0 * (1.0 - taper) * 0.5, h * 0.5],
                [w0 * (1.0 + taper) * 0.5, d0 * (1.0 + taper) * 0.5, h * 0.5],
                [w0 * (1.0 - taper) * 0.5, d0 * (1.0 + taper) * 0.5, h * 0.5],
            ];
            let s2 = vec![
                [w0 * 0.25, d0 * 0.25, h],
                [w0 * 0.75, d0 * 0.25, h],
                [w0 * 0.75, d0 * 0.75, h],
                [w0 * 0.25, d0 * 0.75, h],
            ];
            let loft_h = kernel.loft_sections(&[s0, s1, s2], &call.op_name)?;
            Ok((loft_h, ConstructiveOpKind::LoftClassA, call.op_name.clone()))
        }
        other => Err(format!("Unsupported AetherScript pipeline operation '{}'", other)),
    }
}

/// Register S10: a DSL operation that exists in the pipeline grammar but has no kernel implementation
/// must be an explicit error, never a silent no-op that returns the input solid unchanged.
fn unsupported_feature_error(op_name: &str) -> String {
    let (what, suggestion) = match op_name {
        "route_tube_ybc" => (
            "YBC tube routing (a tube swept along a yaw/bend/curb path)",
            "sweep the profile along an explicit path with sweep_profile(profile = ..., path = ...), \
             or use revolve_profile / extrude for a straight run",
        ),
        "unfold_dxf" => (
            "sheet-metal flat-pattern (unfold) DXF export",
            "no unfold implementation is wired into the DSL; export the 3D part with the STEP delivery \
             endpoint, or use the sheet-metal flat-pattern API of `aether-assembly` directly",
        ),
        "export_stp" => (
            "STEP export as a modelling-pipeline feature",
            "STEP export is a delivery endpoint, not a feature: call the export endpoint \
             (POST /api/export/stp) or the MCP export tool on the finished part",
        ),
        "sheetmetal_flange" => (
            "a sheet-metal edge flange (the old implementation silently returned a plain box)",
            "model the flange explicitly with extrude(...) plus a boolean union, or use the \
             sheet-metal module of `aether-assembly`",
        ),
        _ => ("this operation", "use a supported operation"),
    };
    format!(
        "AetherScript operation '{op_name}' is NOT IMPLEMENTED by this kernel (register S10): {what}. \
         Refusing to report success for a feature that would change nothing; an unimplemented operation \
         must never silently no-op. Suggestion: {suggestion}."
    )
}

fn compute_step_hash(prev: u64, op_name: &str, args: &[(String, EvalVal)]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    prev.hash(&mut h);
    op_name.hash(&mut h);
    for (k, v) in args {
        k.hash(&mut h);
        match v {
            EvalVal::Scalar(x) => ((x * 1e6).round() as i64).hash(&mut h),
            EvalVal::Vec3(arr) => {
                for x in arr {
                    ((x * 1e6).round() as i64).hash(&mut h);
                }
            }
            EvalVal::Text(s) => s.hash(&mut h),
            EvalVal::Selector(sel) => format!("{:?}", sel).hash(&mut h),
            // Cross-entity references (T12.1): the identity of the referenced
            // solid takes part in the hash. The kernel allocates a fresh,
            // monotonically increasing handle on every recomputation, so a
            // changed upstream feature yields a different handle and thereby
            // a different hash for every downstream step that consumes it —
            // the incremental cache can never serve a stale boolean.
            EvalVal::Solid(handle) => handle.hash(&mut h),
        }
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step hash must depend on solid-reference identity. If `Solid` were
    /// folded as a constant (or skipped), a downstream boolean consuming a
    /// mutated parent would hash identically and be served stale from the
    /// incremental cache.
    #[test]
    fn test_solid_reference_participates_in_step_hash() {
        let args = |handle: u64| {
            vec![
                ("base".to_string(), EvalVal::Solid(handle)),
                ("tool".to_string(), EvalVal::Solid(90)),
                ("depth".to_string(), EvalVal::Scalar(12.0)),
            ]
        };
        let h_a = compute_step_hash(0x5EED, "boolean_subtract", &args(7));
        let h_b = compute_step_hash(0x5EED, "boolean_subtract", &args(8));
        assert_ne!(
            h_a, h_b,
            "distinct solid handles must produce distinct step hashes (Solid must not hash as a constant)"
        );
        assert_eq!(
            h_a,
            compute_step_hash(0x5EED, "boolean_subtract", &args(7)),
            "hashing must be deterministic so an unchanged module still hits the cache"
        );
    }

    /// A solid reference must never be silently read as a scalar default.
    #[test]
    fn test_solid_reference_is_not_coerced_to_scalar() {
        let args = vec![("radius".to_string(), EvalVal::Solid(3))];
        let err = get_scalar(&args, "radius", 2.0).expect_err("a solid reference is not a scalar");
        assert!(
            err.contains("radius") && err.contains("solid reference"),
            "type mismatch must be explicit, got: {err}"
        );
        // An absent argument still falls back to the documented default.
        assert_eq!(get_scalar(&args, "depth", 60.0).expect("absent arg uses default"), 60.0);
    }
}
