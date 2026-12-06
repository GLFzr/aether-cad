use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, GeometryKernelTrait, PhysicalUnit, SelfHealingWarningContract,
    SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_math::sketch_solver::{PlanarSketchSolver, SketchConstraint};
use aether_math::units::Quantity;
use std::any::Any;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::ast::{BinaryOp, Expr, ModuleAst, PipelineCall, SketchDecl, SketchItemAst};

/// WP-K11 (M20): the optional **N-ary boolean** capability of the concrete kernel.
///
/// `GeometryKernelTrait` is frozen (contract D3 has no bulk-boolean member), so the batched cut
/// is an **inherent** method of the concrete kernels — the same deliberate pattern WP-I1 used for
/// persistent topology ids: the capability lives on the kernel type, never on the contract. The
/// evaluator recovers it by downcasting the concrete `&K` it was handed; a kernel with no such
/// method keeps the historical sequential loop, so behaviour is identical everywhere else.
pub enum BatchKernel<'a> {
    /// No bulk capability: use one `boolean_op` per tool (the historical path).
    Unavailable,
    /// Pure-Rust exact kernel (`HybridGeometryKernel`).
    Analytic(&'a aether_kernel::tessellator::HybridGeometryKernel),
    /// OCCT-authority router (`AutoKernel`, the product default).
    #[cfg(feature = "occt")]
    Auto(&'a aether_kernel::auto_kernel::AutoKernel),
}

impl<'a> BatchKernel<'a> {
    /// Recover the concrete kernel behind `&K` without changing the kernel contract.
    fn resolve<K: GeometryKernelTrait + 'static>(kernel: &'a K) -> Self {
        let any: &dyn Any = kernel;
        if let Some(k) = any.downcast_ref::<aether_kernel::tessellator::HybridGeometryKernel>() {
            return Self::Analytic(k);
        }
        #[cfg(feature = "occt")]
        if let Some(k) = any.downcast_ref::<aether_kernel::auto_kernel::AutoKernel>() {
            return Self::Auto(k);
        }
        Self::Unavailable
    }

    /// Subtract every tool from `base` in one batch when the kernel can, otherwise with the
    /// historical one-boolean-per-tool loop. Both routes return the same geometry; only the
    /// intermediate re-tessellations differ.
    fn subtract_many(
        &self,
        kernel: &dyn GeometryKernelTrait,
        base: u64,
        tools: &[u64],
        feature_tag: &str,
    ) -> Result<u64, String> {
        match self {
            Self::Analytic(k) => k.boolean_subtract_many(base, tools, feature_tag),
            #[cfg(feature = "occt")]
            Self::Auto(k) => k.boolean_subtract_many(base, tools, feature_tag),
            Self::Unavailable => {
                let mut handle = base;
                for &tool in tools {
                    handle = kernel.boolean_op(handle, tool, ConstructiveOpKind::BooleanSubtract, feature_tag)?;
                }
                Ok(handle)
            }
        }
    }
}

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

/// WP-D2 P1 (review B1): refuse an assembly module on the **single-part** evaluation path.
///
/// The parser accepts top-level `part(...)`/`mate(...)` for the assembly entry
/// (`aether_assembly::assembly::build_assembly`). The legacy single-part entry points — `/api/evaluate`,
/// MCP `aether_apply_code_patch`, design tables — only evaluate `module.features`; before this
/// guard they returned `Ok` and the assembly declarations vanished, which is exactly the
/// "returned success but did something else" LIE the project forbids (V3 §0.3). Before WP-D2 the
/// same input was an explicit parse error, so accepting it silently would also be a regression.
///
/// The guard is deliberately on the evaluation path and not only in the HTTP/MCP callers: every
/// current single-part product entry funnels through these two methods, so no caller can opt out.
/// The explicit assembly entry uses [`IncrementalDagEvaluator::evaluate_assembly_inputs`], which is
/// the only way to evaluate a module that declares assembly input.
fn refuse_assembly_declarations(module: &ModuleAst) -> Result<(), String> {
    if module.parts.is_empty() && module.mates.is_empty() {
        return Ok(());
    }
    Err(format!(
        "assembly DSL requires the assembly entry: this module declares {} part(...) and {} mate(...) \
         declaration(s), but the single-part evaluation path only evaluates `let` feature pipelines \
         and would silently drop them. Build the module with the assembly entry \
         `aether_assembly::assembly::build_assembly` (WP-D2); the HTTP/MCP assembly entry is not \
         wired yet, so the single-part paths (/api/evaluate, aether_apply_code_patch, design tables) \
         refuse an assembly module instead of returning a single-part result.",
        module.parts.len(),
        module.mates.len()
    ))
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
}

#[derive(Debug, Clone)]
pub struct EvaluationReport {
    pub snapshots: Vec<ConstructiveStepSnapshot>,
    pub final_handle: Option<u64>,
    pub cache_hits: usize,
    pub kernel_calls: usize,
    /// WP-D2 / M01: every `let` pipeline's final solid handle, keyed by its declared name.
    ///
    /// An assembly module's `part("NAME", solid = <let name>)` declarations address their geometry
    /// through this map (the assembly crate then reads the owning backend's solid). A plain
    /// single-part model simply exposes its `let` names here; nothing about the existing evaluation
    /// changed.
    pub solids: HashMap<String, u64>,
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

    pub fn evaluate<K: GeometryKernelTrait + 'static>(
        &mut self,
        module: &ModuleAst,
        kernel: &K,
    ) -> Result<EvaluationReport, String> {
        let batch = BatchKernel::resolve(kernel);
        self.evaluate_inner(module, kernel, &batch, &HashMap::new(), false)
    }

    /// WP-I10 (M10): evaluate the module with an explicit parameter override set — one design
    /// table row / sweep configuration. Unspecified parameters keep their declared defaults.
    ///
    /// Overrides go through [`parameter_env`] (the S08 validation path), so an unknown name or a
    /// value outside a declared `@param` bound is an `Err`, never a silently clamped config.
    /// The incremental DAG cache is keyed by the evaluated argument hash, so successive
    /// configurations with different parameter values cannot re-serve each other's geometry.
    ///
    /// WP-D2 P1: this is a **single-part** entry point. A module that declares `part(...)`/`mate(...)`
    /// is refused here (see [`refuse_assembly_declarations`]) instead of returning a single-part
    /// result that silently drops the assembly declarations.
    pub fn evaluate_with_overrides(
        &mut self,
        module: &ModuleAst,
        kernel: &dyn GeometryKernelTrait,
        overrides: &HashMap<String, f64>,
    ) -> Result<EvaluationReport, String> {
        // Object-safe overload kept for callers that only have `&dyn` (design tables, assemblies):
        // it has no concrete-kernel capability handle, so its features take the historical
        // per-tool boolean loop. [`Self::evaluate`] is the concrete-kernel entry the product
        // `/api/evaluate` path uses, and it is the one that gets the batched cut.
        self.evaluate_inner(module, kernel, &BatchKernel::Unavailable, overrides, false)
    }

    /// WP-D2 assembly entry support: evaluate the `let` feature pipelines of a module that also
    /// declares `part(...)`/`mate(...)`, so the assembly layer can resolve its inline solids.
    ///
    /// This is deliberately a different name from [`Self::evaluate`] / [`Self::evaluate_with_overrides`]:
    /// those are the product's single-part paths (`/api/evaluate`, MCP `aether_apply_code_patch`,
    /// design tables) and must refuse assembly modules. Only the explicit assembly entry
    /// (`aether_assembly::assembly::build_assembly`) calls this, so the assembly declarations are
    /// never silently evaluated away.
    pub fn evaluate_assembly_inputs(
        &mut self,
        module: &ModuleAst,
        kernel: &dyn GeometryKernelTrait,
    ) -> Result<EvaluationReport, String> {
        // The assembly entry keeps the object-safe `&dyn` signature; it deliberately has no N-ary
        // capability handle, so its features take the historical per-tool boolean loop.
        self.evaluate_inner(module, kernel, &BatchKernel::Unavailable, &HashMap::new(), true)
    }

    fn evaluate_inner(
        &mut self,
        module: &ModuleAst,
        kernel: &dyn GeometryKernelTrait,
        batch: &BatchKernel<'_>,
        overrides: &HashMap<String, f64>,
        allow_assembly_declarations: bool,
    ) -> Result<EvaluationReport, String> {
        if !allow_assembly_declarations {
            refuse_assembly_declarations(module)?;
        }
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
                        prev_hash = step_hash;
                        step_index += 1;
                        continue;
                    }
                }

                // Cache miss: execute real kernel call and invalidate downstream steps
                kernel_calls += 1;
                // D-023: a feature can report a degradation out of band (WP-K4's partially feasible
                // fillet: some selected edges skipped; the analytic self-healing fillet: faceted
                // blend / reduced radius). The frozen trait signature carries it in the return
                // value, and discarding it here would make the snapshot below look like a clean
                // full success. It is collected here and attached to the snapshot after
                // `export_snapshot` (which also re-derives it from the owning backend).
                let mut feature_warning = None;
                let (new_handle, op_kind, feat_name) = execute_call_on_kernel(
                    kernel,
                    batch,
                    current_handle,
                    call,
                    &eval_args,
                    &pipeline.var_name,
                    &solved_sketches,
                    &mut feature_warning,
                )?;
                let mut snap = kernel.export_snapshot(new_handle, step_index, &feat_name, op_kind, call.span)?;
                snap.feature_name = feat_name;
                if snap.healing_warning.is_none() {
                    snap.healing_warning = feature_warning;
                }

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
                    },
                );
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
            solids: solid_env,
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

fn execute_call_on_kernel(
    kernel: &dyn GeometryKernelTrait,
    batch: &BatchKernel<'_>,
    cur_handle: Option<u64>,
    call: &PipelineCall,
    args: &[(String, EvalVal)],
    var_name: &str,
    solved_sketches: &HashMap<String, Vec<[f64; 2]>>,
    // D-023 out-of-band degradation channel: set when the executed feature reported a warning.
    feature_warning: &mut Option<SelfHealingWarningContract>,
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
            // WP-K11 (M20): build every tool first and cut the whole pattern in ONE batched
            // boolean. A per-instance loop re-tessellated the growing solid once per hole (a
            // 48-hole disc spent most of a minute inside the exact tessellator alone); the batch
            // folds the tools into the exact B-Rep and tessellates the final body once.
            let mut tools = Vec::with_capacity(count);
            for k in 0..count {
                let ang = std::f64::consts::TAU * (k as f64) / (count as f64);
                let cx = center[0] + pcd_r * ang.cos();
                let cy = center[1] + pcd_r * ang.sin();
                tools.push(kernel.create_cylinder(
                    r,
                    depth,
                    [cx, cy, center[2]],
                    [0.0, 0.0, 1.0],
                    &format!("pat_hole_{}", k),
                )?);
            }
            let base = batch.subtract_many(kernel, base, &tools, "pattern_circular")?;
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
            // WP-K11 (M20): one batched cut for the whole grid (see `pattern_circular`).
            let mut tools = Vec::with_capacity(cx * cy);
            for ix in 0..cx {
                for iy in 0..cy {
                    let pt = [origin[0] + ix as f64 * sx, origin[1] + iy as f64 * sy, origin[2]];
                    tools.push(kernel.create_cylinder(
                        r,
                        depth,
                        pt,
                        [0.0, 0.0, 1.0],
                        &format!("lin_hole_{}_{}", ix, iy),
                    )?);
                }
            }
            let base = batch.subtract_many(kernel, base, &tools, "linear_pattern")?;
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
            *feature_warning = warning;
            Ok((h, ConstructiveOpKind::Fillet, tag))
        }
        "chamfer" => {
            let base = cur_handle.ok_or("chamfer requires an existing base solid")?;
            let sel = get_selector(args, "target")?;
            let d = positive_dimension("chamfer", "distance", get_scalar(args, "distance", 1.5)?)?;
            let h = kernel.apply_chamfer(base, &sel, d, &tag)?;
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
