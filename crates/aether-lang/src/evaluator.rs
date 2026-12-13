use aether_contracts::{
    AccuracyContract, ConstructiveOpKind, ConstructiveStepSnapshot, EdgeConvexityTag, EdgeMetadataContract,
    FaceMetadataContract, GeometryKernelTrait, PhysicalUnit, RepresentationHonesty, RepresentationKind,
    SelfHealingWarningContract, SemanticPredicateContract, SemanticSelectorContract, SourceSpanContract,
    SurfaceTypeTag, TopologyDomain,
};
use aether_math::units::Quantity;
use std::any::Any;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::ast::{BinaryOp, Expr, ModuleAst, PipelineCall};
use crate::sketch::{SketchLoop, SketchProfile, SketchSections};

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
    /// WP-D2 / M01: every `let` pipeline's final solid handle, keyed by its declared name.
    ///
    /// An assembly module's `part("NAME", solid = <let name>)` declarations address their geometry
    /// through this map (the assembly crate then reads the owning backend's solid). A plain
    /// single-part model simply exposes its `let` names here; nothing about the existing evaluation
    /// changed.
    pub solids: HashMap<String, u64>,
    /// WP-SLIE / register S11: present **iff** the single-part program leaves more than one
    /// unconsumed root body. The aggregate snapshot is appended to the product response's snapshot
    /// list (so the final snapshot reports every body, never only the last one) and the report
    /// carries the D17 degraded reason.
    pub multi_body: Option<MultiBodyAggregateReport>,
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
        self.evaluate_inner(module, kernel, &batch, &HashMap::new(), false, true)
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
        self.evaluate_inner(module, kernel, &BatchKernel::Unavailable, overrides, false, true)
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
        self.evaluate_inner(module, kernel, &BatchKernel::Unavailable, &HashMap::new(), true, false)
    }

    fn evaluate_inner(
        &mut self,
        module: &ModuleAst,
        kernel: &dyn GeometryKernelTrait,
        batch: &BatchKernel<'_>,
        overrides: &HashMap<String, f64>,
        allow_assembly_declarations: bool,
        aggregate_roots: bool,
    ) -> Result<EvaluationReport, String> {
        if !allow_assembly_declarations {
            refuse_assembly_declarations(module)?;
        }
        // S08 + WP-I10: parameter declarations and the requested overrides are validated before
        // any feature runs, so a duplicate name, an unknown override or an out-of-range value can
        // never silently reach the kernel.
        let env = parameter_env(module, overrides)?;
        // WP-20.3: scalar `let` bindings join the environment **after** the parameters, so a binding
        // that reads a `@param` follows the design-table override instead of the declared default.
        // Everything is rejected up front (name clash, unknown identifier, non-finite value) so a
        // bad binding can never surface as an undefined reference inside a feature argument.
        let mut env = env;
        for binding in &module.scalars {
            if env.contains_key(&binding.name) {
                return Err(format!(
                    "scalar 'let {}' shadows a declared @param of the same name; rename one of the two",
                    binding.name
                ));
            }
            let value = eval_scalar_expr(&binding.value, &env, &HashMap::new())
                .map_err(|error| format!("scalar 'let {}' cannot be evaluated: {error}", binding.name))?;
            if !value.is_finite() {
                return Err(format!("scalar 'let {}' evaluates to a non-finite value", binding.name));
            }
            env.insert(binding.name.clone(), value);
        }
        // Solids emitted by earlier pipelines, addressable by their `let` name.
        let mut solid_env: HashMap<String, u64> = HashMap::new();
        let solved_sketches = crate::sketch::solve_sketches(&module.sketches, &env);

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
        // WP-SLIE / register S11: which `let` bodies were **consumed** as an operand of a later
        // pipeline, and the final snapshot of every pipeline in declaration order. A pipeline whose
        // body is never consumed is a *root body* of the program; with more than one root the
        // workspace is a multi-body result and must not silently keep only the last one.
        let mut consumed_handles: std::collections::HashSet<u64> = std::collections::HashSet::new();
        let mut pipeline_finals: Vec<(String, u64, usize)> = Vec::new();

        for pipeline in &module.features {
            current_handle = None;
            for call in &pipeline.steps {
                // WP-20.3: a suppressed step (`|> ~fillet(…)`) stays in the source but contributes
                // nothing: no snapshot, no kernel call, no cache slot, and the pipeline's current
                // solid passes straight through to the next step. The parser refuses a suppressed
                // *first* step, so `current_handle` is always a real solid here.
                if call.suppressed {
                    continue;
                }
                let eval_args = eval_call_args(call, &env, &solid_env)?;
                // Every solid argument is an operand: the body it names is consumed by this
                // pipeline and is therefore not a root of the program.
                for (_, value) in &eval_args {
                    if let EvalVal::Solid(handle) = value {
                        consumed_handles.insert(*handle);
                    }
                }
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
                    &mut step_reports,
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

                // WP-SLIE / S15: the *product* (not only the analytic kernel) must refuse a body
                // that is not a body — a non-finite / non-positive volume, or geometry outside the
                // declared part envelope. The analytic kernel validates its own constructions, but
                // the OCCT-routed product path used to accept e.g. a 0.001 mm cube (volume 1e-9)
                // and a 1 km cube and answer `200`. This single gate covers both backends.
                validate_step_result(&snap)?;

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
                if let Some(last_snapshot) = snapshots.len().checked_sub(1) {
                    pipeline_finals.push((pipeline.var_name.clone(), handle, last_snapshot));
                }
            }
        }

        // WP-SLIE / register S11: a single-part program may leave several root bodies unconsumed
        // (`let keep = box(...); let drop = box(...);`). Keeping only the last one silently drops
        // the others; instead the workspace reports a multi-body aggregate over every root body and
        // says so (degraded). One root body keeps the historical single-body response unchanged.
        let multi_body = if aggregate_roots {
            build_multi_body_aggregate(&snapshots, &pipeline_finals, &consumed_handles)?
        } else {
            None
        };

        Ok(EvaluationReport {
            snapshots,
            final_handle: current_handle,
            cache_hits,
            kernel_calls,
            feature_invariants,
            solids: solid_env,
            multi_body,
        })
    }
}

/// One root body of a multi-body (multi-`let`) single-part program — WP-SLIE / register S11.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiBodyBody {
    /// The `let` name the body was declared under.
    pub name: String,
    /// The owning kernel's solid handle (still valid in the workspace handle table).
    pub handle: u64,
    /// The body's own enclosed volume in mm³ (not a union: bodies that overlap are counted once
    /// per body, which is the multi-body/BOM reading of the program).
    pub volume_mm3: f64,
}

/// The workspace aggregate over the independent root bodies of a single-part program.
///
/// Report S11: "two `let` bodies must both be reported (1000 + 8000 mm³), and the silent drop must
/// be disclosed". [`Self::snapshot`] is the synthetic aggregate snapshot the product appends to the
/// `/api/evaluate` snapshot list so the final snapshot's volume is the sum of every root body, and
/// [`Self::reason`] is the D17 degraded reason (it explicitly states that a single solid handle does
/// not represent a compound).
#[derive(Debug, Clone)]
pub struct MultiBodyAggregateReport {
    pub bodies: Vec<MultiBodyBody>,
    pub total_volume_mm3: f64,
    /// Human/machine readable D17 reason; non-empty and names the bodies.
    pub reason: String,
    /// The synthetic aggregate snapshot (`op_kind = MultiBodyAggregate`, `degraded = true`).
    pub snapshot: ConstructiveStepSnapshot,
}

/// S15 / WP-SLIE: one evaluated feature's snapshot must describe a real, in-envelope body.
///
/// The analytic kernel validates its own constructions, but the OCCT-routed product path did not:
/// a 0.001 mm cube (volume 1e-9 mm³) and a 1 km cube were both answered `200` as successful
/// evaluations. Both backends go through this gate.
fn validate_step_result(snap: &ConstructiveStepSnapshot) -> Result<(), String> {
    let step = if snap.feature_name.is_empty() {
        format!("step {}", snap.step_index)
    } else {
        format!("'{}' (step {})", snap.feature_name, snap.step_index)
    };
    let min_volume = aether_kernel::step_io::min_solid_volume_mm3();
    if !snap.volume_after_mm3.is_finite() || snap.volume_after_mm3 <= min_volume {
        return Err(format!(
            "{step}: the produced body has an enclosed volume of {:.6e} mm^3, which is not a solid \
             (minimum body volume: {:.1e} mm^3); refusing to report an empty/non-positive body as a \
             successful construction",
            snap.volume_after_mm3, min_volume
        ));
    }
    for (axis, name) in ["x", "y", "z"].iter().enumerate() {
        let lo = snap.bbox_min_mm[axis];
        let hi = snap.bbox_max_mm[axis];
        if !lo.is_finite() || !hi.is_finite() {
            return Err(format!(
                "{step}: the produced body has a non-finite bounding box ({lo}, {hi}) on {name}; \
                 refusing to report corrupt geometry as a successful construction"
            ));
        }
        if lo < -MAX_PART_DIMENSION_MM || hi > MAX_PART_DIMENSION_MM {
            return Err(format!(
                "{step}: the produced body extends to {name} = [{lo:.6}, {hi:.6}] mm, outside the \
                 supported part envelope (|coordinate| <= {bound:.0} mm = {bound_m:.0} m); a body \
                 that large cannot be represented, measured or delivered by this product at its \
                 documented tolerances, so the program is refused instead of silently building it",
                bound = MAX_PART_DIMENSION_MM,
                bound_m = MAX_PART_DIMENSION_MM / 1000.0
            ));
        }
    }
    Ok(())
}

/// WP-SLIE / register S11: build the workspace aggregate over the unconsumed root bodies.
///
/// Returns `None` for the normal single-root program (the historical response is byte-identical).
/// With two or more roots it returns a report whose snapshot volume is the sum of the root bodies'
/// own volumes, plus a D17 degraded reason — never a silent drop of the earlier bodies.
fn build_multi_body_aggregate(
    snapshots: &[ConstructiveStepSnapshot],
    pipeline_finals: &[(String, u64, usize)],
    consumed_handles: &std::collections::HashSet<u64>,
) -> Result<Option<MultiBodyAggregateReport>, String> {
    let roots: Vec<&(String, u64, usize)> = pipeline_finals
        .iter()
        .filter(|(_, handle, _)| !consumed_handles.contains(handle))
        .collect();
    if roots.len() < 2 {
        return Ok(None);
    }
    let mut total_volume_mm3 = 0.0_f64;
    let mut body_area_mm2 = 0.0_f64;
    let mut weighted_centroid = [0.0_f64; 3];
    let mut bbox_min = [f64::INFINITY; 3];
    let mut bbox_max = [f64::NEG_INFINITY; 3];
    let mut watertight = true;
    let mut bodies = Vec::with_capacity(roots.len());
    let mut mesh = aether_contracts::TessellatedSolidContract {
        positions: Vec::new(),
        normals: Vec::new(),
        dist_to_intersection: Vec::new(),
        indices: Vec::new(),
        triangle_face_ids: Vec::new(),
        edge_polylines: Vec::new(),
    };
    let mut tolerance_model = None;
    let mut density: Option<f64> = None;
    let mut density_source = None;
    let mut densities_agree = true;
    let mut mass_total = Some(0.0_f64);
    let mut inertia_total: Option<[[f64; 3]; 3]> = None;
    let mut mass_accuracy = None;
    let mut mass_notes: Vec<String> = Vec::new();

    for (name, handle, snapshot_index) in roots.iter() {
        let snap = snapshots.get(*snapshot_index).ok_or_else(|| {
            format!(
                "internal error: root body '{name}' does not have the recorded snapshot index \
                 {snapshot_index}"
            )
        })?;
        bodies.push(MultiBodyBody {
            name: name.clone(),
            handle: *handle,
            volume_mm3: snap.volume_after_mm3,
        });
        total_volume_mm3 += snap.volume_after_mm3;
        body_area_mm2 += snap.surface_area_mm2;
        for axis in 0..3 {
            weighted_centroid[axis] += snap.center_of_mass_mm[axis] * snap.volume_after_mm3;
            bbox_min[axis] = bbox_min[axis].min(snap.bbox_min_mm[axis]);
            bbox_max[axis] = bbox_max[axis].max(snap.bbox_max_mm[axis]);
        }
        watertight = watertight && snap.is_watertight;
        // Merge the delivered tessellations so the aggregate snapshot is drawable as the compound
        // of the bodies (positions/normals/indices concatenated with the vertex index offset).
        let vertex_offset = (mesh.positions.len() / 3) as u32;
        let face_offset = mesh.triangle_face_ids.iter().copied().max().unwrap_or(0) + 1;
        mesh.positions.extend_from_slice(&snap.main_solid_mesh.positions);
        mesh.normals.extend_from_slice(&snap.main_solid_mesh.normals);
        mesh.dist_to_intersection
            .extend_from_slice(&snap.main_solid_mesh.dist_to_intersection);
        mesh.indices
            .extend(snap.main_solid_mesh.indices.iter().map(|i| i + vertex_offset));
        mesh.triangle_face_ids.extend(
            snap.main_solid_mesh
                .triangle_face_ids
                .iter()
                .map(|face_id| face_id + face_offset),
        );
        // Per-body edge polylines are not merged: their format carries body-local ids, and the
        // individual step snapshots still expose them for the bodies they belong to.
        if tolerance_model.is_none() {
            tolerance_model = snap.tolerances.clone();
        }
        match (snap.density_kg_m3, density) {
            (Some(value), None) => {
                density = Some(value);
                density_source = snap.density_source;
            }
            (Some(value), Some(previous)) if (value - previous).abs() > 1e-9 => {
                densities_agree = false;
            }
            _ => {}
        }
        if let (Some(root_mass), Some(total)) = (snap.mass_kg, mass_total) {
            mass_total = Some(total + root_mass);
        } else {
            mass_total = None;
            if snap.mass_kg.is_none() {
                mass_notes.push(format!("'{name}' has no mass property", name = name));
            }
        }
        match (snap.inertia_world_origin_kg_m2, inertia_total.as_mut()) {
            (Some(tensor), Some(total)) => {
                for row in 0..3 {
                    for column in 0..3 {
                        total[row][column] += tensor[row][column];
                    }
                }
            }
            (Some(_), None) => inertia_total = Some(snap.inertia_world_origin_kg_m2.unwrap()),
            (None, _) => {
                inertia_total = None;
                mass_notes.push(format!("'{name}' has no inertia tensor", name = name));
            }
        }
        if mass_accuracy.is_none() {
            mass_accuracy = snap.mass_property_accuracy;
        }
    }
    let centroid = if total_volume_mm3 > 0.0 {
        [
            weighted_centroid[0] / total_volume_mm3,
            weighted_centroid[1] / total_volume_mm3,
            weighted_centroid[2] / total_volume_mm3,
        ]
    } else {
        [0.0; 3]
    };
    if !densities_agree {
        density = None;
        density_source = None;
        mass_total = None;
        inertia_total = None;
        mass_notes.push("the root bodies carry different material densities".to_string());
    }
    let names = bodies
        .iter()
        .map(|body| body.name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let last_name = bodies.last().map(|body| body.name.clone()).unwrap_or_default();
    let reason = format!(
        "multi-body aggregate (register S11): the program leaves {count} independent root bodies \
         ({names}) that are not consumed by any later feature, so the workspace reports them all \
         instead of silently keeping only the last one. The aggregate volume {total:.6} mm^3 is the \
         sum of each body's own volume ({details}); a single solid handle does not represent a \
         compound, so this snapshot is a *report* over the bodies — exports and single-handle \
         measurements still serve the last body ('{last_name}'). Use boolean_union to merge the \
         bodies into one multi-body solid, or evaluate them one at a time.",
        count = bodies.len(),
        total = total_volume_mm3,
        details = bodies
            .iter()
            .map(|body| format!("'{}' = {:.6} mm^3", body.name, body.volume_mm3))
            .collect::<Vec<_>>()
            .join(", "),
    );
    let honesty = RepresentationHonesty::degraded(
        RepresentationKind::ManifoldSolidBrep,
        AccuracyContract::exact(),
        reason.clone(),
    )
    .map_err(|violation| format!("multi-body aggregate: cannot build the D17 honesty record: {violation}"))?;
    let mut snapshot = snapshots
        .get(roots.last().map(|root| root.2).unwrap_or(0))
        .cloned()
        .ok_or_else(|| "multi-body aggregate: no snapshot to derive the aggregate from".to_string())?;
    snapshot.step_index = snapshots.len();
    snapshot.feature_name = "__workspace_aggregate__".to_string();
    snapshot.op_kind = ConstructiveOpKind::MultiBodyAggregate;
    snapshot.source_span = SourceSpanContract {
        start_byte: 0,
        end_byte: 0,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    };
    snapshot.volume_before_mm3 = 0.0;
    snapshot.volume_after_mm3 = total_volume_mm3;
    snapshot.volume_delta_mm3 = total_volume_mm3;
    snapshot.surface_area_mm2 = body_area_mm2;
    snapshot.center_of_mass_mm = centroid;
    snapshot.bbox_min_mm = bbox_min;
    snapshot.bbox_max_mm = bbox_max;
    snapshot.is_watertight = watertight;
    snapshot.execution_time_ms = 0.0;
    snapshot.main_solid_mesh = mesh;
    snapshot.ghost_tool_mesh = None;
    snapshot.faces.clear();
    snapshot.edges.clear();
    snapshot.healing_warning = None;
    snapshot.representation_honesty = Some(honesty);
    snapshot.tolerances = tolerance_model;
    snapshot.density_kg_m3 = density;
    snapshot.density_source = density_source;
    snapshot.mass_kg = mass_total;
    snapshot.inertia_world_origin_kg_m2 = inertia_total;
    snapshot.inertia_components_kg_m2 = inertia_total.map(|tensor| {
        [
            tensor[0][0],
            tensor[1][1],
            tensor[2][2],
            tensor[0][1],
            tensor[0][2],
            tensor[1][2],
        ]
    });
    snapshot.mass_property_accuracy = mass_accuracy;
    snapshot.mass_property_note = if mass_notes.is_empty() {
        None
    } else {
        Some(format!(
            "multi-body aggregate: {}; per-body mass properties are on the individual step snapshots",
            mass_notes.join("; ")
        ))
    };
    Ok(Some(MultiBodyAggregateReport {
        bodies,
        total_volume_mm3,
        reason,
        snapshot,
    }))
}

#[derive(Debug, Clone)]
enum EvalVal {
    Scalar(f64),
    Vec3([f64; 3]),
    /// A list of 3-vectors — e.g. a NURBS control net (WP-K8, contract v3.6 D19).
    Points(Vec<[f64; 3]>),
    /// A flat scalar list whose length is not 3 — e.g. expanded knot vectors or weights
    /// (WP-K8, contract v3.6 D19). Length-3 scalar literals keep their historical `Vec3`
    /// meaning so every existing point/axis/centre argument is unchanged.
    Numbers(Vec<f64>),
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
            Self::Points(_) => "a list of 3-vectors",
            Self::Numbers(_) => "a list of numbers",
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
) -> Result<Vec<(String, EvalVal)>, String> {
    let mut out = Vec::with_capacity(call.args.len());
    for a in &call.args {
        // WP-20.2: a `sketch` argument is a **name**, never an arithmetic value. It is handed to the
        // feature as text whether or not the name resolves to a usable section, so the feature (and
        // not the generic identifier resolver) reports "that sketch has no closed contour". The
        // audited lie lived exactly here: an unresolved sketch name used to fall through to the
        // generic resolver, and a name that did resolve was re-read by the feature as an optional
        // argument whose absence silently produced a default rectangle.
        if a.name == "sketch" {
            match &a.value {
                Expr::Ident(id, _) => {
                    out.push((a.name.clone(), EvalVal::Text(id.clone())));
                    continue;
                }
                Expr::String(id, _) => {
                    out.push((a.name.clone(), EvalVal::Text(id.clone())));
                    continue;
                }
                _ => {
                    return Err(
                        "argument 'sketch' must name a `sketch` block (an identifier or a quoted \
                         string); it is a section reference, not a value"
                            .to_string(),
                    )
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

/// WP-20.3: the names [`eval_math_function`] accepts.
///
/// The parser needs this list too: `let w = sqrt(4.0) * 1.0mm;` must be read as a scalar binding
/// even though it starts with `identifier (`, which is otherwise the shape of an operator call.
pub fn is_math_function(name: &str) -> bool {
    matches!(
        name,
        "sqrt"
            | "abs"
            | "min"
            | "max"
            | "pow"
            | "floor"
            | "ceil"
            | "round"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "exp"
            | "ln"
            | "log10"
            | "pi"
    )
}

/// WP-20.3: the built-in math function table of `.aether` DSL v2.
///
/// Arguments and results are in the evaluator's **base units**: lengths in millimetres and angles in
/// **radians**. The only converted case is a `deg` literal handed to `sin`/`cos`/`tan`, which
/// [`math_argument_in_base_units`] turns into radians before the call — so `sin(30.0deg)` is
/// `0.5`, exactly like `sin(angle_param)` on a `@param(d = 30.0deg)` (whose stored value is already
/// in radians). `asin`/`acos`/`atan`/`atan2` return radians for the same reason.
///
/// An unknown name is an `Err` that lists the supported functions; a wrong arity is an `Err` naming
/// the function. Nothing is silently zero.
pub fn eval_math_function(name: &str, args: &[f64]) -> Result<f64, String> {
    const SUPPORTED: &str = "sqrt, abs, min, max, pow, floor, ceil, round, sin, cos, tan, asin, acos, \
                             atan, atan2, exp, ln, log10, pi";
    let arity = |expected: usize| -> Result<(), String> {
        if args.len() == expected {
            Ok(())
        } else {
            Err(format!(
                "math function '{name}' takes {expected} argument(s), got {}",
                args.len()
            ))
        }
    };
    let finite = |value: f64| {
        if value.is_finite() {
            Ok(value)
        } else {
            Err(format!("math function '{name}' produced a non-finite value"))
        }
    };
    match name {
        "sqrt" => {
            arity(1)?;
            if args[0] < 0.0 {
                return Err(format!("sqrt of a negative value ({}) is not a real number", args[0]));
            }
            finite(args[0].sqrt())
        }
        "abs" => {
            arity(1)?;
            Ok(args[0].abs())
        }
        "min" => {
            arity(2)?;
            Ok(args[0].min(args[1]))
        }
        "max" => {
            arity(2)?;
            Ok(args[0].max(args[1]))
        }
        "pow" => {
            arity(2)?;
            finite(args[0].powf(args[1]))
        }
        "floor" => {
            arity(1)?;
            Ok(args[0].floor())
        }
        "ceil" => {
            arity(1)?;
            Ok(args[0].ceil())
        }
        "round" => {
            arity(1)?;
            Ok(args[0].round())
        }
        "sin" => {
            arity(1)?;
            Ok(args[0].sin())
        }
        "cos" => {
            arity(1)?;
            Ok(args[0].cos())
        }
        "tan" => {
            arity(1)?;
            Ok(args[0].tan())
        }
        "asin" => {
            arity(1)?;
            if !(-1.0..=1.0).contains(&args[0]) {
                return Err(format!("asin is only defined on [-1, 1], got {}", args[0]));
            }
            Ok(args[0].asin())
        }
        "acos" => {
            arity(1)?;
            if !(-1.0..=1.0).contains(&args[0]) {
                return Err(format!("acos is only defined on [-1, 1], got {}", args[0]));
            }
            Ok(args[0].acos())
        }
        "atan" => {
            arity(1)?;
            Ok(args[0].atan())
        }
        "atan2" => {
            arity(2)?;
            Ok(args[0].atan2(args[1]))
        }
        "exp" => {
            arity(1)?;
            finite(args[0].exp())
        }
        "ln" => {
            arity(1)?;
            if args[0] <= 0.0 {
                return Err(format!("ln is only defined for positive values, got {}", args[0]));
            }
            Ok(args[0].ln())
        }
        "log10" => {
            arity(1)?;
            if args[0] <= 0.0 {
                return Err(format!("log10 is only defined for positive values, got {}", args[0]));
            }
            Ok(args[0].log10())
        }
        "pi" => {
            arity(0)?;
            Ok(std::f64::consts::PI)
        }
        other => Err(format!(
            "unknown math function '{other}'. Supported functions: {SUPPORTED}"
        )),
    }
}

/// WP-20.3: read one argument of a math call in the evaluator's base units.
///
/// `eval_expr` keeps a `deg` literal in degrees (the DSL's angle convention for feature arguments),
/// while a `@param` angle is stored in radians. `sin`/`cos`/`tan` want the base unit, so a `deg`
/// literal argument is converted; everything else (parameters, arithmetic, `rad` literals) is
/// already in base units.
pub fn math_argument_in_base_units(name: &str, index: usize, arg: &Expr, value: f64) -> f64 {
    if index == 0 && matches!(name, "sin" | "cos" | "tan") {
        if let Expr::Number {
            unit: PhysicalUnit::Degree,
            ..
        } = arg
        {
            return value.to_radians();
        }
    }
    value
}

fn eval_scalar_expr(expr: &Expr, env: &HashMap<String, f64>, solid_env: &HashMap<String, u64>) -> Result<f64, String> {
    match eval_expr(expr, env, solid_env)? {
        EvalVal::Scalar(v) => Ok(v),
        EvalVal::Vec3(_) => Err("Expected a scalar expression, found a 3-vector".into()),
        EvalVal::Points(_) => Err("Expected a scalar expression, found a list of 3-vectors".into()),
        EvalVal::Numbers(_) => Err("Expected a scalar expression, found a list of numbers".into()),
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
            // WP-K8 (contract v3.6 D19): a list of 3-vectors is a NURBS control net; a flat scalar
            // list longer than three entries is a knot/weight vector. The length-3 form keeps the
            // historical `Vec3` meaning so every existing point/axis/centre argument still works.
            if items.iter().all(|item| matches!(item, Expr::VecLit(..))) {
                let mut points = Vec::with_capacity(items.len());
                for item in items {
                    match eval_expr(item, env, solid_env)? {
                        EvalVal::Vec3(point) => points.push(point),
                        other => {
                            return Err(format!(
                                "Expected a 3-vector inside a point list, found {}",
                                other.type_name()
                            ))
                        }
                    }
                }
                return Ok(EvalVal::Points(points));
            }
            if items.len() > 3 {
                let mut numbers = Vec::with_capacity(items.len());
                for item in items {
                    numbers.push(eval_scalar_expr(item, env, solid_env)?);
                }
                return Ok(EvalVal::Numbers(numbers));
            }
            let mut v = [0.0; 3];
            for (i, it) in items.iter().take(3).enumerate() {
                v[i] = eval_scalar_expr(it, env, solid_env)?;
            }
            Ok(EvalVal::Vec3(v))
        }
        Expr::Selector(sel, _) => Ok(EvalVal::Selector(sel.clone())),
        // WP-20.3: a built-in math call. Arguments are evaluated first, then read in base units
        // (`deg` literals are converted for the trigonometric inputs).
        Expr::Call { name, args, .. } => {
            let mut values = Vec::with_capacity(args.len());
            for (index, arg) in args.iter().enumerate() {
                let raw = eval_scalar_expr(arg, env, solid_env)?;
                values.push(math_argument_in_base_units(name, index, arg, raw));
            }
            eval_math_function(name, &values).map(EvalVal::Scalar)
        }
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

/// Reads an argument as a list of 1-based integer ids.
///
/// Accepts a scalar (`faces = 6`) or a list (`faces = [1, 2, 6]`); a non-integral or non-positive
/// entry is an `Err`, because face/edge ids are 1-based ordinals and silently rounding one would
/// act on the wrong entity.
fn integer_list_argument(args: &[(String, EvalVal)], key: &str) -> Result<Vec<u32>, String> {
    let Some(value) = args.iter().find(|(name, _)| name == key).map(|(_, value)| value) else {
        return Ok(Vec::new());
    };
    let flattened: Vec<f64> = match value {
        EvalVal::Scalar(number) => vec![*number],
        EvalVal::Numbers(numbers) => numbers.clone(),
        EvalVal::Vec3(point) => point.to_vec(),
        other => return Err(format!("{key}: expected a number or a list of numbers, got {other:?}")),
    };
    flattened
        .into_iter()
        .map(|number| {
            if !number.is_finite() || number.fract() != 0.0 || number < 1.0 {
                return Err(format!("{key}: {number} is not a 1-based integer id"));
            }
            Ok(number as u32)
        })
        .collect()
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

// ---------------------------------------------------------------------------
// Contract v3.6 (D19) argument readers: NURBS control-net input (WP-K8).
// ---------------------------------------------------------------------------

/// Reads a `points = [[x, y, z], ...]` argument (a NURBS control net).
fn get_points(args: &[(String, EvalVal)], key: &str) -> Result<Option<Vec<[f64; 3]>>, String> {
    for (name, value) in args {
        if name == key {
            return match value {
                EvalVal::Points(points) => Ok(Some(points.clone())),
                other => Err(arg_type_error(key, "a list of [x, y, z] control points", other)),
            };
        }
    }
    Ok(None)
}

/// Reads a flat scalar-list argument (`knots_u`, `knots_v`, `weights`).
fn get_numbers(args: &[(String, EvalVal)], key: &str) -> Result<Option<Vec<f64>>, String> {
    for (name, value) in args {
        if name == key {
            return match value {
                EvalVal::Numbers(numbers) => Ok(Some(numbers.clone())),
                // A length-3 literal keeps the historical `Vec3` meaning; accept it here as the
                // three numbers it literally is, so the kernel's own length rule (which names the
                // exact expected count) reports the real problem instead of a type error.
                EvalVal::Vec3(vector) => Ok(Some(vector.to_vec())),
                other => Err(arg_type_error(key, "a list of numbers", other)),
            };
        }
    }
    Ok(None)
}

/// Reads a positive integer argument (`nu`, `nv`, `degree_u`, `degree_v`).
///
/// The DSL lexes every number as an `f64`; a non-integral or non-positive value is an explicit
/// `Err` so a control net is never silently reinterpreted (`nu = 2.5`).
fn get_index(args: &[(String, EvalVal)], key: &str, default: Option<usize>) -> Result<Option<usize>, String> {
    let value = get_scalar(args, key, f64::NAN)?;
    if value.is_nan() {
        return Ok(default);
    }
    if !value.is_finite() || value < 1.0 || (value.fract()).abs() > 0.0 || value > 1.0e6 {
        return Err(format!(
            "{key} must be a positive integer, got {value}; a fractional or zero count is not a \
             valid control-net shape"
        ));
    }
    Ok(Some(value as usize))
}

/// The uniform clamped knot vector for `poles` control points of the given `degree`.
///
/// `[0 x (degree+1), 1, 2, ..., spans-1, spans x (degree+1)]` with `spans = poles - degree`; this
/// is the canonical default when the caller does not spell the knot vector out (WP-K8 D19: knots
/// are always validated, never invented per-backend — the DSL builds the documented uniform form).
fn uniform_clamped_knots(poles: usize, degree: usize) -> Result<Vec<f64>, String> {
    if degree < 1 {
        return Err(format!("NURBS degrees must be >= 1, got {degree}"));
    }
    if poles < degree + 1 {
        return Err(format!(
            "a degree-{degree} patch needs at least {} control points, got {poles}",
            degree + 1
        ));
    }
    let spans = poles - degree;
    let mut knots = Vec::with_capacity(poles + degree + 1);
    knots.extend(std::iter::repeat_n(0.0, degree + 1));
    for value in 1..spans {
        knots.push(value as f64);
    }
    knots.extend(std::iter::repeat_n(spans as f64, degree + 1));
    debug_assert_eq!(knots.len(), poles + degree + 1);
    Ok(knots)
}

struct OwnedNurbsPatchArgs {
    points: Vec<[f64; 3]>,
    nu: usize,
    nv: usize,
    degree_u: usize,
    degree_v: usize,
    knots_u: Vec<f64>,
    knots_v: Vec<f64>,
    weights: Option<Vec<f64>>,
}

impl OwnedNurbsPatchArgs {
    fn as_input(&self) -> aether_contracts::NurbsPatchInput<'_> {
        aether_contracts::NurbsPatchInput {
            control_points: &self.points,
            nu: self.nu,
            nv: self.nv,
            degree_u: self.degree_u,
            degree_v: self.degree_v,
            knots_u: &self.knots_u,
            knots_v: &self.knots_v,
            weights: self.weights.as_deref(),
        }
    }
}

/// Builds an [`OwnedNurbsPatchArgs`] from the DSL arguments of `nurbs_patch` / `nurbs_surface`.
///
/// `points`, `nu`, `nv`, `degree_u` and `degree_v` are required; `knots_u` / `knots_v` default to
/// the uniform clamped vector and `weights` defaults to the non-rational surface. Every value is
/// passed through unchanged — the kernel validates the net and returns the explicit `Err`.
fn nurbs_input_from_args(args: &[(String, EvalVal)], op: &str) -> Result<OwnedNurbsPatchArgs, String> {
    let points = get_points(args, "points")?
        .ok_or_else(|| format!("{op} is missing its control net: write points = [[x, y, z], ...]"))?;
    let nu = get_index(args, "nu", None)?.ok_or_else(|| format!("{op} is missing nu (control-point columns in u)"))?;
    let nv = get_index(args, "nv", None)?.ok_or_else(|| format!("{op} is missing nv (control-point rows in v)"))?;
    let degree_u = get_index(args, "degree_u", Some(2))?.expect("get_index returned a default");
    let degree_v = get_index(args, "degree_v", Some(2))?.expect("get_index returned a default");
    let knots_u = match get_numbers(args, "knots_u")? {
        Some(knots) => knots,
        None => uniform_clamped_knots(nu, degree_u)?,
    };
    let knots_v = match get_numbers(args, "knots_v")? {
        Some(knots) => knots,
        None => uniform_clamped_knots(nv, degree_v)?,
    };
    let weights = get_numbers(args, "weights")?;
    Ok(OwnedNurbsPatchArgs {
        points,
        nu,
        nv,
        degree_u,
        degree_v,
        knots_u,
        knots_v,
        weights,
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

/// S15 / WP-SLIE: the product's declared part envelope, in millimetres.
///
/// The kernel's documented decision tolerances (1 nm analytic exact pipeline, 0.1 µm seam weld,
/// 0.1 µm `Precision::Confusion`-derived modelling accuracy) and the whole delivery chain
/// (STEP/STL/DFM/inspection) are sized for mechanical parts. A single dimension beyond 100 m is
/// not a part this product can model, measure, manufacture or deliver honestly at the accuracies
/// it claims, and the audited `huge_dim` probe (`box(dx = 1000000mm, ...)`, a one-kilometre
/// cube = 1e18 mm³) used to be answered `200` as if it were a successful body. The evaluator now
/// refuses it with the measured value and the envelope, before any kernel builds the geometry.
///
/// The bound is deliberately 100× above the largest dimension in the frozen model corpus
/// (1,002 mm) and ~70× below the largest coordinate a 1 nm decision grid can still represent in
/// `f64` (`2^52` nm ≈ 4.5e6 mm), so no real part or test fixture is affected while the
/// exactness claims of the kernel remain true inside the envelope.
pub const MAX_PART_DIMENSION_MM: f64 = 1.0e5;

/// S15: refuse a length outside the declared part envelope (|value| > [`MAX_PART_DIMENSION_MM`]).
fn check_part_envelope(op: &str, key: &str, value: f64) -> Result<f64, String> {
    if value.abs() > MAX_PART_DIMENSION_MM {
        return Err(format!(
            "{op}: argument '{key}' = {value} mm is outside the supported part envelope \
             (|length| <= {bound:.0} mm = {bound_m:.0} m); a body that large cannot be represented, \
             measured or delivered by this product at its documented tolerances, so the program is \
             refused instead of silently building it",
            bound = MAX_PART_DIMENSION_MM,
            bound_m = MAX_PART_DIMENSION_MM / 1000.0
        ));
    }
    Ok(value)
}

/// S15: a primitive dimension must be a finite positive size.
///
/// A zero or negative dimension used to reach the kernel and build a degenerate
/// or negative-volume solid while the evaluation still reported success; that is
/// exactly the silent-error class this evaluator must not have, so the argument
/// is refused before the kernel is called.
/// Reads a scalar that must be a whole count (teeth, profile segments); a fractional or negative
/// value is an explicit `Err` naming the argument instead of being silently rounded.
fn require_integer_argument(op: &str, key: &str, value: f64) -> Result<u32, String> {
    if !value.is_finite() || value < 1.0 || value > 1_000_000.0 || value.fract() != 0.0 {
        return Err(format!("{op}: {key} must be a positive whole number, got {value}"));
    }
    Ok(value as u32)
}

fn positive_dimension(op: &str, key: &str, value: f64) -> Result<f64, String> {
    if !value.is_finite() || value <= 0.0 {
        return Err(format!(
            "{op}: argument '{key}' must be a finite positive dimension (mm), got {value}; \
             negative/zero dimensions are rejected instead of building a degenerate solid"
        ));
    }
    check_part_envelope(op, key, value)
}

/// S15: `revolve(inner_radius = 0)` is a legal solid of revolution, so this
/// variant only forbids negative sizes.
fn non_negative_dimension(op: &str, key: &str, value: f64) -> Result<f64, String> {
    if !value.is_finite() || value < 0.0 {
        return Err(format!(
            "{op}: argument '{key}' must be a finite non-negative dimension (mm), got {value}"
        ));
    }
    check_part_envelope(op, key, value)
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

/// Where the section of an `extrude` / `revolve` / `sweep` step comes from.
enum SectionSource {
    /// A solved `sketch` block (outer contour + holes).
    Sketch(SketchProfile),
    /// The documented explicit rectangle form (`width` + `depth`, or the revolve/sweep equivalent).
    Rectangle(Vec<[f64; 2]>),
}

/// Resolve the section of one extrude/revolve/sweep step — **without** any implicit default.
///
/// WP-20.2 removed the audited "no usable contour -> silently build a 100 x 80 mm rectangle" path.
/// The rules are:
///
/// * `sketch = <name>` is authoritative. A name that does not resolve to a solved section is an
///   error naming the sketch; the feature never substitutes a shape of its own.
/// * Without a `sketch` argument the caller must state **every** dimension of the documented
///   rectangle form. A missing one used to fall back to 100 mm / 80 mm (extrude), 10/30/40 mm
///   (revolve) or 12/8 mm (sweep); those defaults are gone, because a feature that invents a
///   dimension produces a part nobody asked for.
fn resolve_section(
    op: &str,
    args: &[(String, EvalVal)],
    solved_sketches: &SketchSections,
    feature_warning: &mut Option<SelfHealingWarningContract>,
) -> Result<SectionSource, String> {
    if let Some((_, value)) = args.iter().find(|(name, _)| name == "sketch") {
        let EvalVal::Text(name) = value else {
            return Err(format!(
                "{op}: argument 'sketch' must name a `sketch` block, got {}",
                value.type_name()
            ));
        };
        let profile = solved_sketches.get(name).map_err(|reason| {
            format!(
                "{op}: {reason}. {op} refuses to substitute its own rectangle for a section it \
                 cannot build"
            )
        })?;
        if !profile.is_verbatim() {
            // The snapshot has one warning slot. If the feature already reported one (the owning
            // backend can), the arc note is appended to that reason instead of replacing it, so no
            // degradation is lost.
            let reason = format!(
                "sketch '{}': {} partial arc(s) were chorded with a {:.1e} mm sagitta; {} open \
                 line(s)/arc(s) and {} closed contour(s) outside the section were reported but are \
                 not part of it. The extruded contour is the closed loops only; circles and lines \
                 stay exact.",
                profile.name,
                profile.arc_chord_count,
                profile.arc_sagitta_mm,
                profile.open_chain_count,
                profile.unused_contours
            );
            if let Some(existing) = feature_warning.as_mut() {
                existing.reason = format!("{} | {reason}", existing.reason);
                return Ok(SectionSource::Sketch(profile.clone()));
            }
            *feature_warning = Some(SelfHealingWarningContract {
                feature_name: op.to_string(),
                requested_value_mm: 0.0,
                fallback_value_mm: profile.arc_sagitta_mm,
                reason,
                offending_edge_ids: Vec::new(),
                suggested_code_patch: "Use full circles (a 360 deg `arc`, or `circle`) for an exact \
                                       analytic section, or reduce the arc count."
                    .to_string(),
            });
        }
        return Ok(SectionSource::Sketch(profile.clone()));
    }

    let has = |key: &str| args.iter().any(|(name, _)| name == key);
    let scalar = |key: &str| get_scalar(args, key, f64::NAN);
    let rectangle: Vec<[f64; 2]> = match op {
        "extrude" => {
            if !has("width") || !has("depth") {
                return Err(
                    "extrude: needs `sketch = <name>` or **both** `width` and `depth`. The implicit \
                     100 x 80 mm rectangle (width/depth defaults) was a silent lie and is no longer \
                      built; state the section explicitly"
                        .to_string(),
                );
            }
            let w = positive_dimension("extrude", "width", scalar("width")?)?;
            let d = positive_dimension("extrude", "depth", scalar("depth")?)?;
            vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]]
        }
        "revolve" => {
            if !has("inner_radius") || !has("outer_radius") || !has("height") {
                return Err(
                    "revolve: needs `sketch = <name>` or **all** of `inner_radius`, `outer_radius` \
                     and `height`. The implicit 10/30/40 mm rectangle (argument defaults) was a \
                     silent lie and is no longer built; state the profile explicitly"
                        .to_string(),
                );
            }
            let r_in = non_negative_dimension("revolve", "inner_radius", scalar("inner_radius")?)?;
            let r_out = positive_dimension("revolve", "outer_radius", scalar("outer_radius")?)?;
            let height = positive_dimension("revolve", "height", scalar("height")?)?;
            vec![[r_in, 0.0], [r_out, 0.0], [r_out, height], [r_in, height]]
        }
        "sweep" => {
            if !has("width") || !has("height") {
                return Err(
                    "sweep: needs `sketch = <name>` or **both** `width` and `height`. The implicit \
                     12 x 8 mm rectangle (argument defaults) was a silent lie and is no longer \
                     built; state the section explicitly"
                        .to_string(),
                );
            }
            let w = positive_dimension("sweep", "width", scalar("width")?)?;
            let h = positive_dimension("sweep", "height", scalar("height")?)?;
            vec![
                [-w * 0.5, -h * 0.5],
                [w * 0.5, -h * 0.5],
                [w * 0.5, h * 0.5],
                [-w * 0.5, h * 0.5],
            ]
        }
        other => return Err(format!("{other}: unknown section source")),
    };
    Ok(SectionSource::Rectangle(rectangle))
}

/// The in-plane basis `extrude_polygon` uses internally, so a circular contour lands on exactly the
/// same plane as a polygonal one.
fn sketch_plane_axes(normal: [f64; 3]) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let norm = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let z = if norm > 0.0 {
        [normal[0] / norm, normal[1] / norm, normal[2] / norm]
    } else {
        [0.0, 0.0, 1.0]
    };
    let hint = if z[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let dot = hint[0] * z[0] + hint[1] * z[1] + hint[2] * z[2];
    let mut x = [hint[0] - z[0] * dot, hint[1] - z[1] * dot, hint[2] - z[2] * dot];
    let xn = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
    if xn > 0.0 {
        x = [x[0] / xn, x[1] / xn, x[2] / xn];
    }
    let y = [
        z[1] * x[2] - z[2] * x[1],
        z[2] * x[0] - z[0] * x[2],
        z[0] * x[1] - z[1] * x[0],
    ];
    (x, y, z)
}

/// Build one solid from a solved section: outer contour minus every hole.
///
/// Circles are extruded as exact analytic cylinders (a ring section therefore becomes an exact
/// annulus, not its bounding rectangle); polygons go through the kernel's profile extrusion. The
/// holes are cut with the kernel's batched subtract so both the analytic and the OCCT backend take
/// their own fast path.
fn extrude_section(
    kernel: &dyn GeometryKernelTrait,
    batch: &BatchKernel<'_>,
    profile: &SketchProfile,
    origin: [f64; 3],
    normal: [f64; 3],
    distance: f64,
    draft_deg: f64,
    tag: &str,
) -> Result<u64, String> {
    let build = |loop_: &SketchLoop, what: &str| -> Result<u64, String> {
        match loop_ {
            SketchLoop::Polygon(points) => kernel.extrude_polygon(points, origin, normal, distance, draft_deg, tag),
            SketchLoop::Circle { center, radius } => {
                if draft_deg.abs() > 1e-12 {
                    return Err(format!(
                        "{tag}: the {what} contour of sketch '{}' is a circle and the extrusion \
                         requests draft = {draft_deg} deg; a drafted circular contour is a cone \
                         shell and is not part of this work package. Remove the draft or draw the \
                         contour with lines",
                        profile.name
                    ));
                }
                let (ax, ay, _az) = sketch_plane_axes(normal);
                let center3d = [
                    origin[0] + ax[0] * center[0] + ay[0] * center[1],
                    origin[1] + ax[1] * center[0] + ay[1] * center[1],
                    origin[2] + ax[2] * center[0] + ay[2] * center[1],
                ];
                kernel.create_cylinder(*radius, distance, center3d, normal, tag)
            }
        }
    };

    let base = build(&profile.outer, "outer")?;
    if profile.holes.is_empty() {
        return Ok(base);
    }
    let mut tools = Vec::with_capacity(profile.holes.len());
    for hole in &profile.holes {
        tools.push(build(hole, "hole")?);
    }
    batch.subtract_many(kernel, base, &tools, tag)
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
// 2. **Volume direction + qualified magnitude band (all-convex selections only).** A fillet/chamfer
//    of a *convex* edge only removes material (a de-material feature that adds material or changes
//    nothing is an `Err`, register A03). The per-edge cross-section formula
//    `r^2 * (cot(theta/2) - (pi - theta)/2)` (fillet) / `d^2 * sin(theta) / 2` (chamfer) is a
//    *linear* sum: it is only exact when the selected features do not interact. So the magnitude
//    band is applied **only when every qualification condition holds** (round 4 review):
//    (a) every selected edge is provably convex (the whole section runs only then);
//    (b) the selection has **no contact overlap**: no two selected edges share a corner (shared
//        vertices make the per-edge sums overlap — legal half-span fillets such as
//        `box(10)^3 |> fillet(convex, 4.9)` legitimately measure 0.788x of the linear sum, so a
//        global band false-kills them);
//    (c) the closed form is applicable: every selected edge is a straight planar-planar edge and
//        the input has no free-form surface (only planes/cylinders);
//    (d) for a fillet, the measured-radius identity was enforceable (a fillet whose produced blend
//        could not be measured has no independent radius evidence).
//    When a condition fails the band does not run; the report says
//    `band:not_applicable(<reasons>)` and only the measured-radius/topology/direction checks judge
//    the result. The band floor stays 0.8x (it was **not** re-tuned); for the qualified,
//    non-overlapping analytic selections the measured ratio is ~1.36x (2-chord over-cut) or 1.0x
//    (chamfer), so the floor is a gross-loss net, not the feasibility proof.
// 3. **Structural B-Rep evidence (all-convex selections): extreme-face preservation.** A tangent
//    fillet/chamfer only trims the faces it touches; it cannot detach the body from a face's plane.
//    So for every axis direction where the *input* has a planar face lying on the input bounding
//    box (normal parallel to the axis and plane at the bbox extreme), the result bounding box must
//    still reach that same coordinate. A shrunk bounding box means the feature consumed faces it
//    cannot legitimately reach — the audited R40 cut-through loses **6.213 mm** off the 80 mm side
//    although the plate has faces at y = 0 and y = 80 (the 0.788x legal half-span fillet keeps its
//    bbox exactly). This is the structural replacement for the global band: it catches R40/R26..R35
//    type cut-throughs with a geometry invariant that is independent of the removal-ratio scale.
//
// The pre-build tangent-contact model (`convex_request_fit_error`) is a **hard gate for straight
// planar-planar edges only**. It reasons with straight tangent lines, while a real B-rep represents
// a circular boundary (a drilled-hole rim) as a chain of short chord edges whose tangent lines can
// be closer than the contact width even though the actual curved strips never meet; an earlier
// revision refused such a legal fixture on that model (the servo-valve fixture: 0.489 mm chord
// distance vs a 2 mm chamfer contact, false kill). The round-4 fix is the narrowing: only the
// straight planar-planar edges the analytic engine actually cuts get a verdict, and for those the
// contact span is an exact necessary condition, so the narrowed model is a hard `Err` again.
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
/// This band is only applied to **qualified** selections (no contact overlap, straight
/// planar-planar edges, no free-form surface, radius identity enforceable — see
/// `verify_bevel_result`). It is a gross-loss net, not the feasibility proof: the structural
/// extreme-face check and the pre-build contact gate are the geometry proofs. For a qualified
/// analytic 2-chord blend the measured removal is ~1.36x the linear closed form (the chords
/// over-cut the true arc), and a chamfer measures ~1.0x. The 0.8 floor was deliberately **not**
/// re-tuned in round 4: the round-3 claim that 0.887x was the lowest legal measurement was wrong
/// (legal half-span fillets measure 0.788x — they are now excluded from the band by the contact-
/// overlap qualification instead of by a lower floor, which is the correct fix: a global band
/// cannot be calibrated across interacting and non-interacting selections).
const INVARIANT_ANALYTIC_FILLET_LOWER_FRACTION: f64 = 0.8;

/// Lower bound for an **OCCT** fillet: the true rolling ball removes at least ~0.74x the closed
/// form even at the half-span limit (all 12 edges of a cube with `r = edge/2` -> sphere), so 0.5 is
/// below every measured legal case and still catches a gross loss.
const INVARIANT_OCCT_FILLET_LOWER_FRACTION: f64 = 0.5;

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

    // ---- 1. pre-build tangent-contact gate (provably convex selections only) ----
    //
    // The contact model below is a **hard gate for the geometry it can speak about**: straight,
    // planar-planar edges that the analytic bevel engine actually cuts. A model verdict on such
    // an edge is an exact necessary condition for the request to fit, so a violation refuses the
    // build before the kernel can silently produce a cut-through body.
    //
    // Curved boundaries are deliberately not given a verdict (round 4 correction): a real B-rep
    // represents a drilled-hole rim as a chain of short chord edges, and the straight-tangent
    // strip model can derive a "violation" between two chords that never meet in the actual
    // (annular) contact geometry. The round-3 revision narrowed the model to
    // `is_straight_planar_edge` and demoted it to a warning on the (wrong) assumption that the
    // narrowing alone was not enough; the review's destructive check showed the narrowed model
    // is a hard gate without breaking any legal fixture (the servo-valve fixture and the
    // `rewriter` tests stay green). So: narrowed model = hard `Err`, the false kill stays fixed.
    //
    // The gate is only run when every selected edge is provably convex: a concave fillet
    // legitimately fills a reflex corner (F07) and has no convex rolling-ball constraint, and a
    // mixed/undecidable selection is not given a verdict it cannot prove. If the metadata needed
    // to measure the constraint is unavailable the gap is recorded in `coverage_notes`.
    if report.all_selected_edges_convex {
        match convex_request_fit_error(op, requested_mm, &selected_edges, &base_faces) {
            Ok(()) => {}
            Err(FitVerdict::Infeasible(message)) => return Err(message),
            Err(FitVerdict::Unmeasurable(reason)) => report
                .coverage_notes
                .push(format!("convex contact gate skipped: {reason}")),
        }
    } else {
        report.coverage_notes.push(
            "selection is not provably convex: no convex contact gate and no volume \
             invariant are imposed (F07 guard; a concave/free-form fillet may legally add material)"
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

    // ---- 4. volume direction + structural evidence + qualified band -----------
    //    (provably convex selections only; see the module-level invariant contract above) ----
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

    // ---- 4a. structural B-Rep evidence (round 4) ------------------------------
    // A tangent fillet/chamfer trims the faces it touches but cannot move or delete their planes.
    // So the result must still reach every input bounding-box extreme that is carried by an
    // extreme planar face; a shrinking bbox means the feature consumed faces it cannot legally
    // reach (R40 cut-through: -6.213 mm on the 80 mm side). This replaces the global volume band
    // as the scale-free structural refusal — the band is only a qualified magnitude net (4b).
    let shortfalls = extreme_face_shortfalls(&base_faces, &before, &after);
    if !shortfalls.is_empty() {
        return Err(format!(
            "{op}: the result's bounding box detached from the input's extreme planar face \
             plane(s): {}. A tangent {op} only trims the faces it touches and cannot detach the \
             body from a face plane, so the feature consumed faces it cannot legitimately reach \
             and the body was cut through itself (the audited R40 plate loses 6.213 mm off its \
             80 mm side and removes only 0.661x the closed form, while the legal half-span \
             box(10,10,10) R4.9 fillet keeps its bbox bit-for-bit). Refusing the silent shrink \
             (WP-S4 structural invariant, register S09)",
            shortfalls.join("; ")
        ));
    }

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

    // ---- 4b. qualified magnitude band (round 4) --------------------------------
    // The linear per-edge cross-section sum is exact only for non-interacting features of the
    // analytic bevel engine: no shared corners (contact overlap), all selected edges straight
    // planar-planar, no free-form input surfaces, and (for a fillet) an enforceable measured
    // radius identity. Anything else records `band:not_applicable(<reasons>)` and leaves the
    // verdict to the radius / direction / structural checks instead of a global ratio band.
    let band_reasons = volume_band_not_applicable_reasons(op, &selected_edges, &base_faces, &report);
    if !band_reasons.is_empty() {
        report.volume_check_disabled_reason = Some(format!("band:not_applicable({})", band_reasons.join("; ")));
        return Ok(report);
    }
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
        // Qualified analytic selections have no contact overlap (see 4b), so the measured ratio is
        // the 2-chord over-cut (~1.36x) and the floor is a gross-loss net only; it was not
        // re-tuned in round 4 (a global band could not be calibrated for interacting selections).
        INVARIANT_ANALYTIC_FILLET_LOWER_FRACTION
    } else {
        // A true OCCT rolling-ball fillet removes at least ~0.74x the closed form even at the
        // half-span limit (all 12 edges of a cube with r = half the edge length -> sphere);
        // 0.5 is below every measured legal case and still catches a gross loss.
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

/// Outcome of the pre-build tangent-contact gate (`Ok(())` = the request fits).
#[derive(Debug, Clone, PartialEq)]
enum FitVerdict {
    /// The request cannot be built: a straight planar-planar face carries less in-plane span
    /// between two parallel selected edge lines than the two tangent contacts need.
    Infeasible(String),
    /// The metadata needed to measure the constraint is missing (no verdict is invented).
    Unmeasurable(String),
}

/// Pre-build tangent-contact **gate** (a hard refusal; straight planar-planar edges only).
///
/// A rolling-ball fillet of radius `r` is tangent to both adjacent faces, so its contact strip on a
/// face runs `setback` mm inside that face, parallel to the beveled edge
/// (`setback = r / tan(theta_int/2)`, i.e. `r` at a 90 deg corner; for a chamfer the leg is `d`).
/// For two **parallel** selected edges on one planar face (the common "opposite sides" pair) the
/// two strips face each other, so the face has to span at least `setback_a + setback_b`
/// *between the two edge lines measured in the face plane*. That in-plane line distance is the
/// only correct span: a slanted face's axis-aligned bbox projection is not its width (the audited
/// trapezoid face is 1005 mm wide but 100 mm across its bbox, the rhombus face 44.72 mm vs 20 mm
/// in its bbox, and a 400 x 300 x 20 plate's vertical-edge fillet is limited by the 300/400 mm face
/// width, not by the 20 mm thickness that runs parallel to the edge). Non-parallel selected edges
/// meet at a vertex and are blended there; curved faces are excluded because their "line distance"
/// is not planar.
///
/// **Why only straight planar-planar edges get a verdict.** The straight-line model is a statement
/// about tangent lines, while a real B-rep approximates a circular boundary (every drilled-hole
/// rim) by a chain of short chord edges, each with its own midpoint tangent. Two chords of the
/// same or of two different rims can have parallel tangent lines that are closer than the contact
/// width even though the actual (curved) contact strips never touch. The audited servo-valve
/// fixture (100 x 80 x 50 box + 4 holes + a top fillet + a 1 mm bottom chamfer) is exactly that:
/// its bottom chamfer selection contains 160 chord edges of four hole rims, two of them
/// (#24/#179) report tangent lines 0.489 mm apart in the bottom plane while the chamfer "needs"
/// 2 x 1 mm — and the fixture is a legal build (the analytic bevel engine only cuts its four
/// straight planar-planar bottom edges). Round 3 first refused it (false kill) and then demoted
/// the whole model to a warning; round 4 fixed the actual defect by **narrowing** the model to the
/// edges the analytic engine actually cuts (`is_straight_planar_edge`) and keeping it a hard gate
/// for those (the narrowed model rejects nothing legal: the servo-valve fixture, the vertical-edge
/// R12, the chained and the slanted-face fixtures all stay green).
///
/// For a straight planar-planar edge the contact span is an exact necessary condition, so a
/// violation is a hard `Err` (the audited R40 plate: 50 mm between the two parallel edge lines on
/// a 50 mm-high side face, needs 2 x 40 mm). If the metadata needed is missing the gap is recorded
/// as `Unmeasurable` (a coverage note), never a verdict.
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
    let face_surface: HashMap<u32, SurfaceTypeTag> = base_faces
        .iter()
        .map(|face| (face.face_id, face.surface_kind.clone()))
        .collect();
    let mut per_face: HashMap<u32, Vec<&EdgeMetadataContract>> = HashMap::new();
    for edge in selected_edges {
        if !is_straight_planar_edge(edge, &face_surface) {
            continue;
        }
        for face_id in &edge.adjacent_face_ids {
            per_face.entry(*face_id).or_default().push(edge);
        }
    }
    let mut pairs_checked = 0usize;
    let mut unmeasurable: Vec<String> = Vec::new();
    for (face_id, face_edges) in per_face {
        if face_edges.len() < 2 {
            continue;
        }
        let Some(face) = base_faces.iter().find(|face| face.face_id == face_id) else {
            unmeasurable.push(format!("face {face_id} is missing from the input face metadata"));
            continue;
        };
        // Curved faces have no planar in-plane line distance: no verdict is derived from them.
        if face.surface_kind != SurfaceTypeTag::Plane {
            continue;
        }
        let Some(normal) = unit3(face.normal) else {
            unmeasurable.push(format!("face {face_id} has no usable normal"));
            continue;
        };
        let mut setbacks = Vec::with_capacity(face_edges.len());
        for edge in &face_edges {
            match contact_setback_mm(op, requested_mm, edge) {
                Some(setback) => setbacks.push(setback),
                None => unmeasurable.push(format!("edge {} has no usable dihedral/tangent metadata", edge.edge_id)),
            }
        }
        if setbacks.len() != face_edges.len() {
            continue;
        }
        for first in 0..face_edges.len() {
            for second in (first + 1)..face_edges.len() {
                let edge_a = face_edges[first];
                let edge_b = face_edges[second];
                let (Some(tangent_a), Some(tangent_b)) = (unit3(edge_a.tangent), unit3(edge_b.tangent)) else {
                    continue;
                };
                // Only provable opposite (parallel) edge pairs get a span verdict.
                let parallel = tangent_a[0] * tangent_b[0] + tangent_a[1] * tangent_b[1] + tangent_a[2] * tangent_b[2];
                if parallel.abs() < 1.0 - 1e-6 {
                    continue;
                }
                let perpendicular = cross3(tangent_a, normal);
                let Some(perpendicular) = unit3(perpendicular) else {
                    continue;
                };
                let delta = [
                    edge_b.midpoint_mm[0] - edge_a.midpoint_mm[0],
                    edge_b.midpoint_mm[1] - edge_a.midpoint_mm[1],
                    edge_b.midpoint_mm[2] - edge_a.midpoint_mm[2],
                ];
                let line_distance =
                    (delta[0] * perpendicular[0] + delta[1] * perpendicular[1] + delta[2] * perpendicular[2]).abs();
                if !line_distance.is_finite() {
                    continue;
                }
                if line_distance <= 1e-6 {
                    // Two collinear selected-edge segments of the same boundary line (a boolean
                    // can split one edge into pieces). They are not an opposite-side pair, so no
                    // span bound is derived from them.
                    continue;
                }
                pairs_checked += 1;
                let needed = setbacks[first] + setbacks[second];
                if needed > line_distance * (1.0 + INVARIANT_ANALYTIC_REL_TOL) + 1e-12 {
                    let suggestion = line_distance * 0.5;
                    return Err(FitVerdict::Infeasible(format!(
                        "{op}: requested {:.3} mm cannot be built on this selection: on planar face \
                         #{} the two selected straight edges #{} and #{} are parallel and their \
                         tangent lines are only {:.3} mm apart in the face plane, while the two \
                         tangent contacts need {:.3} mm between them. Executing it anyway produces \
                         a body cut through itself while reporting success (the audited R40/R20 \
                         silent shrink, WP-S4 geometric invariant, register S09). Suggestion: \
                         request at most {:.3} mm, split the selection with axis/sphere filters, or \
                         widen the part; the same radius on a wider face is accepted (in-plane \
                         edge-line distance {:.3} mm).",
                        requested_mm,
                        face_id,
                        edge_a.edge_id,
                        edge_b.edge_id,
                        line_distance,
                        needed,
                        suggestion,
                        line_distance
                    )));
                }
            }
        }
    }
    if pairs_checked == 0 {
        let mut reason = "no straight planar-planar parallel selected-edge pair on a planar face, \
                          so the contact span is unproven"
            .to_string();
        if !unmeasurable.is_empty() {
            reason.push_str(&format!(" ({})", unmeasurable.join("; ")));
        }
        return Err(FitVerdict::Unmeasurable(reason));
    }
    Ok(())
}

/// True when an edge is the kind of straight polyhedral corner the analytic bevel engine can cut:
/// it has at least two adjacent faces and all of them are planes.
///
/// A curved boundary (a drilled-hole rim) has a cylindrical adjacent face, so its tangent-line
/// contact model is not the straight-strip model this gate is built on; including it is what
/// produced the chord-pair false kill that the narrowing fixes.
fn is_straight_planar_edge(edge: &EdgeMetadataContract, face_surface: &HashMap<u32, SurfaceTypeTag>) -> bool {
    edge.adjacent_face_ids.len() >= 2
        && edge
            .adjacent_face_ids
            .iter()
            .all(|face_id| face_surface.get(face_id) == Some(&SurfaceTypeTag::Plane))
}

/// Tangent contact distance of a fillet (`r / tan(theta_int/2)`) or chamfer (`d`), in mm.
///
/// Returns `None` for an edge whose dihedral angle is too close to flat to bevel (the analytic
/// builder skips it too) — such an edge contributes no contact and no pair bound.
fn contact_setback_mm(op: &'static str, requested_mm: f64, edge: &EdgeMetadataContract) -> Option<f64> {
    if (edge.dihedral_angle_deg - 180.0).abs() < INVARIANT_FLAT_EDGE_SKIP_DEG {
        return None;
    }
    if !(edge.length_mm.is_finite() && edge.length_mm > 1e-3) {
        return None;
    }
    let setback = if op == "chamfer" {
        requested_mm
    } else {
        let theta = interior_angle_rad(edge)?;
        requested_mm / (theta * 0.5).tan()
    };
    (setback.is_finite() && setback > 0.0).then_some(setback)
}

/// Endpoints of a straight edge reconstructed from its contract metadata (`midpoint ± tangent *
/// length / 2`). The contract does not carry vertices, and for the analytic bevel engine's inputs
/// the straight planar-planar edges are exactly the ones this reconstruction is exact for.
fn straight_edge_endpoints(edge: &EdgeMetadataContract) -> Option<[[f64; 3]; 2]> {
    let tangent = unit3(edge.tangent)?;
    if !(edge.length_mm.is_finite() && edge.length_mm > 1e-3) {
        return None;
    }
    let half = edge.length_mm * 0.5;
    let mut out = [[0.0; 3]; 2];
    for (index, sign) in [-1.0_f64, 1.0].iter().enumerate() {
        out[index] = [
            edge.midpoint_mm[0] + sign * tangent[0] * half,
            edge.midpoint_mm[1] + sign * tangent[1] * half,
            edge.midpoint_mm[2] + sign * tangent[2] * half,
        ];
    }
    Some(out)
}

fn same_point(a: [f64; 3], b: [f64; 3]) -> bool {
    let d2 = (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
    d2 <= 1e-12
}

/// Qualification of the per-edge linear volume band (round 4 review). Returns the reasons the
/// band must **not** be applied; an empty vector means the band is applicable.
///
/// The linear closed form `sum(L * cross_section)` is exact only when the selected features do not
/// interact and the analytic engine can represent every one of them:
///
/// * **no contact overlap**: two selected edges sharing a corner have interacting fillet/chamfer
///   surfaces, which the linear sum cannot model. Legal half-span fillets (`box(10)^3 |>
///   fillet(convex, 4.9)`) measure 0.788x of the linear sum, so a global band false-kills them —
///   the qualification (not a lower floor) is the correct fix.
/// * **closed form applicable**: every selected edge must be a straight planar-planar edge (the
///   analytic bevel engine cuts only those; a curved/chord edge's expected contribution is not
///   representable) and the input must not contain free-form surfaces.
/// * **radius identity enforceable** (fillet only): a fillet whose produced blend could not be
///   measured has no independent radius evidence; the band must not be the only check.
fn volume_band_not_applicable_reasons(
    op: &'static str,
    selected_edges: &[&EdgeMetadataContract],
    base_faces: &[FaceMetadataContract],
    report: &FeatureInvariantReport,
) -> Vec<String> {
    let mut reasons = Vec::new();
    let face_surface: HashMap<u32, SurfaceTypeTag> = base_faces
        .iter()
        .map(|face| (face.face_id, face.surface_kind.clone()))
        .collect();

    // (c) closed form applicable: straight planar-planar edges + no free-form input surface.
    let non_straight: Vec<u32> = selected_edges
        .iter()
        .filter(|edge| !is_straight_planar_edge(edge, &face_surface))
        .map(|edge| edge.edge_id)
        .collect();
    if !non_straight.is_empty() {
        reasons.push(format!(
            "closed form not exact: {} selected edge(s) are curved or not planar-planar ({:?}); the \
             analytic bevel engine does not cut them",
            non_straight.len(),
            non_straight
        ));
    }
    let free_form: Vec<u32> = base_faces
        .iter()
        .filter(|face| !matches!(face.surface_kind, SurfaceTypeTag::Plane | SurfaceTypeTag::Cylinder))
        .map(|face| face.face_id)
        .collect();
    if !free_form.is_empty() {
        reasons.push(format!(
            "closed form not applicable: the input carries free-form face(s) {:?}",
            free_form
        ));
    }

    // (b) no contact overlap: no two selected straight edges share a corner.
    if non_straight.is_empty() {
        let mut endpoints: Vec<([[f64; 3]; 2], u32)> = Vec::new();
        for edge in selected_edges {
            match straight_edge_endpoints(edge) {
                Some(points) => endpoints.push((points, edge.edge_id)),
                None => reasons.push(format!(
                    "edge {} has no usable straight-edge geometry, so contact overlap cannot be excluded",
                    edge.edge_id
                )),
            }
        }
        'pairs: for first in 0..endpoints.len() {
            for second in (first + 1)..endpoints.len() {
                let (a, a_id) = endpoints[first];
                let (b, b_id) = endpoints[second];
                for point_a in a {
                    for point_b in b {
                        if same_point(point_a, point_b) {
                            reasons.push(format!(
                                "contact overlap: selected edges #{a_id} and #{b_id} share a corner, \
                                 so their fillet/chamfer surfaces interact and the linear closed-form \
                                 sum is not exact"
                            ));
                            break 'pairs;
                        }
                    }
                }
            }
        }
    }

    // (d) fillet: the measured radius identity must have been enforceable.
    if op == "fillet" && report.measured_blend_radii_mm.is_empty() {
        reasons.push(
            "no newly produced blend radius was measurable, so the measured-radius identity could \
             not be enforced"
                .to_string(),
        );
    }
    reasons
}

/// Structural B-Rep evidence: a tangent material-removal feature only trims the faces it touches,
/// so it cannot detach the body from an **extreme planar face plane** of the input.
///
/// For every axis direction where the input has a planar face lying on the input bounding box
/// (its normal parallel to the axis and its plane at the bbox extreme), the result's bounding box
/// must still reach that same coordinate. A shrinking bbox means faces were consumed that the
/// feature cannot legitimately reach: the audited R40 plate loses 6.213 mm off the 80 mm side
/// while it has planar faces at y = 0 and y = 80, whereas the legal 0.788x half-span fillet
/// (`box(10)^3 |> fillet(convex, 4.9)`) keeps its bbox bit-for-bit. This is the structural
/// replacement for the global volume band: it is independent of the removal-ratio scale.
fn extreme_face_shortfalls(
    base_faces: &[FaceMetadataContract],
    before: &aether_contracts::SolidMetricsContract,
    after: &aether_contracts::SolidMetricsContract,
) -> Vec<String> {
    let axis_names = ["x", "y", "z"];
    let mut required: Vec<(usize, bool)> = Vec::new();
    for axis in 0..3 {
        let span = (before.bbox_max_mm[axis] - before.bbox_min_mm[axis]).abs();
        let tol = 1e-6 * span.max(1.0) + 1e-9;
        let mut min_hit = false;
        let mut max_hit = false;
        for face in base_faces {
            if face.surface_kind != SurfaceTypeTag::Plane {
                continue;
            }
            let normal = face.normal[axis];
            if normal.abs() < 1.0 - 1e-6 {
                continue;
            }
            if normal > 0.0 {
                if (face.bbox_max_mm[axis] - before.bbox_max_mm[axis]).abs() <= tol {
                    max_hit = true;
                }
            } else if (face.bbox_min_mm[axis] - before.bbox_min_mm[axis]).abs() <= tol {
                min_hit = true;
            }
        }
        if min_hit {
            required.push((axis, false));
        }
        if max_hit {
            required.push((axis, true));
        }
    }
    let mut shortfalls = Vec::new();
    for (axis, is_max) in required {
        let span = (before.bbox_max_mm[axis] - before.bbox_min_mm[axis]).abs();
        let tol = 1e-6 * span.max(1.0) + 1e-9;
        let (before_coord, after_coord) = if is_max {
            (before.bbox_max_mm[axis], after.bbox_max_mm[axis])
        } else {
            (before.bbox_min_mm[axis], after.bbox_min_mm[axis])
        };
        let shortfall = if is_max {
            before_coord - after_coord
        } else {
            after_coord - before_coord
        };
        if shortfall > tol {
            shortfalls.push(format!(
                "{}{} {:.6} mm (input extreme {:.6}, result reaches {:.6})",
                axis_names[axis],
                if is_max { "+" } else { "-" },
                shortfall,
                before_coord,
                after_coord
            ));
        }
    }
    shortfalls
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

fn execute_call_on_kernel(
    kernel: &dyn GeometryKernelTrait,
    batch: &BatchKernel<'_>,
    cur_handle: Option<u64>,
    call: &PipelineCall,
    args: &[(String, EvalVal)],
    var_name: &str,
    solved_sketches: &SketchSections,
    feature_invariants: &mut Vec<FeatureInvariantReport>,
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
            let dist = positive_dimension("extrude", "distance", get_scalar(args, "distance", 50.0)?)?;
            let draft = get_scalar(args, "draft", 0.0)?;
            let origin = get_vec3(args, "origin", [0.0, 0.0, 0.0])?;
            let normal = get_vec3(args, "normal", [0.0, 0.0, 1.0])?;
            let h = match resolve_section("extrude", args, solved_sketches, feature_warning)? {
                SectionSource::Sketch(profile) => {
                    extrude_section(kernel, batch, &profile, origin, normal, dist, draft, &tag)?
                }
                SectionSource::Rectangle(points) => {
                    kernel.extrude_polygon(&points, origin, normal, dist, draft, &tag)?
                }
            };
            if let Some(base) = cur_handle {
                let merged = kernel.boolean_op(base, h, ConstructiveOpKind::BooleanUnion, &tag)?;
                Ok((merged, ConstructiveOpKind::BooleanUnion, tag))
            } else {
                Ok((h, ConstructiveOpKind::Extrude, tag))
            }
        }
        "revolve" => {
            let angle = get_scalar(args, "angle", 360.0)?;
            let axis_origin = get_vec3(args, "axis_origin", [0.0, 0.0, 0.0])?;
            let axis_dir = get_vec3(args, "axis", [0.0, 0.0, 1.0])?;
            let profile: Vec<[f64; 2]> = match resolve_section("revolve", args, solved_sketches, feature_warning)? {
                SectionSource::Sketch(section) => {
                    if !section.holes.is_empty() {
                        return Err(format!(
                            "revolve: sketch '{}' has {} hole(s); a revolved section is a single \
                             (radius, height) profile, so revolve a section without holes",
                            section.name,
                            section.holes.len()
                        ));
                    }
                    match &section.outer {
                        SketchLoop::Polygon(points) => points.clone(),
                        SketchLoop::Circle { .. } => {
                            return Err(format!(
                                "revolve: sketch '{}' has a circular outer contour, which carries no \
                                 (radius, height) profile to revolve; draw the section with \
                                 `point`/`line`, or use `cylinder(...)`",
                                section.name
                            ))
                        }
                    }
                }
                SectionSource::Rectangle(points) => points,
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
            let profile: Vec<[f64; 2]> = match resolve_section("sweep", args, solved_sketches, feature_warning)? {
                SectionSource::Sketch(section) => {
                    if !section.holes.is_empty() {
                        return Err(format!(
                            "sweep: sketch '{}' has {} hole(s); a swept section must be a single \
                             closed contour",
                            section.name,
                            section.holes.len()
                        ));
                    }
                    match &section.outer {
                        SketchLoop::Polygon(points) => points.clone(),
                        SketchLoop::Circle { .. } => {
                            return Err(format!(
                                "sweep: sketch '{}' has a circular outer contour; a swept circular \
                                 section is not a documented DSL form (use `revolve` or `cylinder`)",
                                section.name
                            ))
                        }
                    }
                }
                SectionSource::Rectangle(points) => points,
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
        // ---- Contract v3.5 (D18): closed analytic surface primitives (WP-K7) -------------
        "sphere" => {
            let r = positive_dimension("sphere", "radius", get_scalar(args, "radius", 20.0)?)?;
            let center = get_vec3(args, "center", [0.0, 0.0, 0.0])?;
            let h = kernel.sphere_solid(r, center, &tag)?;
            Ok((h, ConstructiveOpKind::SurfacePrimitive, tag))
        }
        "cone" | "frustum" => {
            let op = call.op_name.as_str();
            let r1 = positive_dimension(op, "r1", get_scalar(args, "r1", 20.0)?)?;
            let r2 = non_negative_dimension(op, "r2", get_scalar(args, "r2", 0.0)?)?;
            let height = positive_dimension(op, "height", get_scalar(args, "height", 50.0)?)?;
            let center = get_vec3(args, "center", [0.0, 0.0, 0.0])?;
            let axis = get_vec3(args, "axis", [0.0, 0.0, 1.0])?;
            let h = kernel.cone_solid(r1, r2, height, center, axis, &tag)?;
            Ok((h, ConstructiveOpKind::SurfacePrimitive, tag))
        }
        "torus" => {
            let major = positive_dimension("torus", "major_radius", get_scalar(args, "major_radius", 40.0)?)?;
            let minor = positive_dimension("torus", "minor_radius", get_scalar(args, "minor_radius", 10.0)?)?;
            let center = get_vec3(args, "center", [0.0, 0.0, 0.0])?;
            let axis = get_vec3(args, "axis", [0.0, 0.0, 1.0])?;
            let h = kernel.torus_solid(major, minor, center, axis, &tag)?;
            Ok((h, ConstructiveOpKind::SurfacePrimitive, tag))
        }
        // ---- Contract v3.6 (D19): NURBS control-net input (WP-K8) --------------
        //
        // `nurbs_patch` thickens an open control net into a wall solid; `nurbs_surface` builds the
        // solid enclosed by a closed net (first and last control-net rows/columns coincide). Both
        // hand the net to the kernel unchanged: validation and the explicit refusal live in the
        // backend, so the DSL can never silently repair a bad net.
        "nurbs_patch" => {
            let owned = nurbs_input_from_args(args, "nurbs_patch")?;
            let thickness = positive_dimension("nurbs_patch", "thickness", get_scalar(args, "thickness", 1.0)?)?;
            let net = owned.as_input();
            let h = kernel.nurbs_patch(&net, thickness, &tag)?;
            Ok((h, ConstructiveOpKind::NurbsPatch, tag))
        }
        "nurbs_surface" => {
            let owned = nurbs_input_from_args(args, "nurbs_surface")?;
            let net = owned.as_input();
            let h = kernel.nurbs_surface_solid(&net, &tag)?;
            Ok((h, ConstructiveOpKind::NurbsSurface, tag))
        }
        // ---- Contract v3.10 (D23): free-form surfacing (WP-22.1) ----------------------------
        //
        // These operators are the DSL face of `GeometryKernelTrait::surface_*`. The DSL validates
        // only what it can see (a positive thickness, an integer edge/face id, a continuity token);
        // everything geometric — whether the patch can honour G1, whether a radius law has two
        // stations, whether the sweep closes into a solid — is decided by the backend, which returns
        // an explicit `Err` rather than a faceted stand-in (contract D17 #3).
        "pipe_shell" | "guide_sweep" => {
            let op = call.op_name.as_str();
            let spine = require_integer_argument(op, "spine", get_scalar(args, "spine", -1.0)?)?;
            let profile = require_integer_argument(op, "profile", get_scalar(args, "profile", -1.0)?)?;
            let frame = get_text(args, "frame", "corrected_frenet")?;
            let make_solid = get_scalar(args, "make_solid", 1.0)? != 0.0;
            let h = kernel.surface_pipe_shell(spine as u64, profile as u64, &frame, make_solid)?;
            Ok((h, ConstructiveOpKind::SweepG2, tag))
        }
        "patch_hole" | "n_side_patch" => {
            let base = cur_handle.ok_or("patch_hole requires an existing base solid")?;
            let op = call.op_name.as_str();
            let face = require_integer_argument(op, "face", get_scalar(args, "face", -1.0)?)?;
            let continuity = get_text(args, "continuity", "G1")?;
            let loop_index = get_scalar(args, "loop", 0.0)?.max(0.0) as usize;
            let close_solid = get_scalar(args, "close_solid", 1.0)? != 0.0;
            let (h, residual) = kernel.surface_patch_report(base, &[face], &continuity, loop_index, close_solid)?;
            eprintln!(
                "patch_hole: continuity {} residual G0 {:.3e} mm / G1 {:.3e} rad / G2 {:.3e} 1/mm",
                continuity, residual[0], residual[1], residual[2]
            );
            Ok((h, ConstructiveOpKind::LoftClassA, tag))
        }
        "variable_fillet" | "fillet_law" => {
            let base = cur_handle.ok_or("variable_fillet requires an existing base solid")?;
            let op = call.op_name.as_str();
            let edge = require_integer_argument(op, "edge", get_scalar(args, "edge", -1.0)?)?;
            let low = positive_dimension(op, "radius_start", get_scalar(args, "radius_start", f64::NAN)?)?;
            let high = positive_dimension(op, "radius_end", get_scalar(args, "radius_end", low)?)?;
            let (h, contours, surfaces, volume) = kernel.surface_fillet_report(base, &[edge], &[vec![low, high]])?;
            eprintln!(
                "variable_fillet: edge {edge} r {low} -> {high} mm, {contours} contour(s), \
                 {surfaces} fillet surface(s), volume {volume:.6} mm3"
            );
            Ok((h, ConstructiveOpKind::Fillet, tag))
        }
        "offset_surface" => {
            let base = cur_handle.ok_or("offset_surface requires an existing base solid")?;
            let op = call.op_name.as_str();
            let offset = get_scalar(args, "offset", f64::NAN)?;
            if !offset.is_finite() || offset == 0.0 {
                return Err(format!("{op}: offset must be a finite non-zero length, got {offset}"));
            }
            Ok((
                kernel.surface_offset(base, offset)?,
                ConstructiveOpKind::ShellHollow,
                tag,
            ))
        }
        "thick_surface" | "hollow_surface" => {
            let base = cur_handle.ok_or("thick_surface requires an existing base solid")?;
            let op = call.op_name.as_str();
            let thickness = positive_dimension(op, "thickness", get_scalar(args, "thickness", f64::NAN)?)?;
            let faces = integer_list_argument(args, "faces")?;
            Ok((
                kernel.surface_thick_solid(base, thickness, &faces)?,
                ConstructiveOpKind::ShellHollow,
                tag,
            ))
        }
        "draft_surface" => {
            let base = cur_handle.ok_or("draft_surface requires an existing base solid")?;
            let op = call.op_name.as_str();
            let direction = get_vec3(args, "direction", [0.0, 0.0, 1.0])?;
            let angle = get_scalar(args, "angle", f64::NAN)?;
            if !angle.is_finite() || angle == 0.0 {
                return Err(format!("{op}: angle must be a finite non-zero angle, got {angle}"));
            }
            let length = positive_dimension(op, "length", get_scalar(args, "length", f64::NAN)?)?;
            let as_solid = get_scalar(args, "as_solid", 1.0)? != 0.0;
            Ok((
                kernel.surface_draft(base, direction, angle, length, as_solid)?,
                ConstructiveOpKind::Extrude,
                tag,
            ))
        }
        "surface_section_radii" | "section_radii" => {
            let base = cur_handle.ok_or("surface_section_radii requires an existing base solid")?;
            // A measuring step, not a body: the arcs of a cross-section of the *finished* body are
            // reported and the body passes through unchanged. That is how a variable-radius fillet
            // is checked from the outside (see `variable_fillet` above).
            let origin = get_vec3(args, "origin", [0.0, 0.0, 0.0])?;
            let normal = get_vec3(args, "normal", [0.0, 0.0, 1.0])?;
            let (radii, edges) = kernel.surface_section_radii(base, origin, normal)?;
            let rounded: Vec<String> = radii.iter().map(|r| format!("{r:.6}")).collect();
            eprintln!(
                "surface_section_radii: {edges} section edge(s), arc radii [{}] mm",
                rounded.join(", ")
            );
            Ok((base, ConstructiveOpKind::Sketch2D, tag))
        }
        "periodic_nurbs" => {
            let owned = nurbs_input_from_args(args, "periodic_nurbs")?;
            let net = owned.as_input();
            let periodic_u = match get_text(args, "periodic", "u")?.as_str() {
                "u" | "U" => true,
                "v" | "V" => false,
                other => return Err(format!("periodic_nurbs: periodic must be 'u' or 'v', got '{other}'")),
            };
            let thickness = get_scalar(args, "thickness", 1.0)?;
            let h = kernel.surface_periodic_nurbs(&net, periodic_u, thickness)?;
            Ok((h, ConstructiveOpKind::NurbsSurface, tag))
        }
        // ---- Contract v3.9 (D22): involute gears / helical sweeps / metric threads (WP-I8) ----
        //
        // The DSL only parses and forwards the parameters; validation and the true-B-Rep build
        // live in the backend, which returns an explicit `Err` for a non-physical specification
        // and never falls back to a faceted flank or a plain cylinder (contract D17 #3).
        "gear" | "involute_gear" => {
            let op = call.op_name.as_str();
            let module = positive_dimension(op, "module", get_scalar(args, "module", 2.0)?)?;
            let teeth = require_integer_argument(op, "teeth", get_scalar(args, "teeth", 20.0)?)?;
            let pressure_angle = get_scalar(args, "pressure_angle", get_scalar(args, "pressure_angle_deg", 20.0)?)?;
            let width = positive_dimension(op, "width", get_scalar(args, "width", 10.0)?)?;
            let bore = non_negative_dimension(op, "bore", get_scalar(args, "bore", 0.0)?)?;
            let profile_shift = get_scalar(args, "profile_shift", 0.0)?;
            let backlash = non_negative_dimension(op, "backlash", get_scalar(args, "backlash", 0.0)?)?;
            let spec = aether_contracts::InvoluteGearSpec {
                module_mm: module,
                teeth,
                pressure_angle_deg: pressure_angle,
                face_width_mm: width,
                bore_radius_mm: bore,
                profile_shift,
                backlash_mm: backlash,
            };
            let h = kernel.involute_gear_solid(&spec, &tag)?;
            Ok((h, ConstructiveOpKind::InvoluteGear, tag))
        }
        "helix" | "helical_sweep" => {
            let op = call.op_name.as_str();
            let coil_radius = positive_dimension(op, "coil_radius", get_scalar(args, "coil_radius", 20.0)?)?;
            let profile_radius = positive_dimension(op, "profile_radius", get_scalar(args, "profile_radius", 3.0)?)?;
            let segments = require_integer_argument(op, "segments", get_scalar(args, "segments", 96.0)?)?;
            let pitch = positive_dimension(op, "pitch", get_scalar(args, "pitch", 10.0)?)?;
            let turns = get_scalar(args, "turns", 3.0)?;
            let right_hand = match get_text(args, "hand", "right")?.to_ascii_lowercase().as_str() {
                "right" | "rh" => true,
                "left" | "lh" => false,
                other => {
                    return Err(format!(
                        "{op}: hand must be 'right'/'left' (or 'rh'/'lh'), got '{other}'"
                    ))
                }
            };
            let spec = aether_contracts::HelicalSweepSpec {
                coil_radius_mm: coil_radius,
                profile_radius_mm: profile_radius,
                profile_segments: segments,
                pitch_mm: pitch,
                turns,
                right_hand,
            };
            let h = kernel.helical_solid(&spec, &tag)?;
            Ok((h, ConstructiveOpKind::HelicalSweep, tag))
        }
        "thread" | "metric_thread" => {
            let op = call.op_name.as_str();
            let diameter = positive_dimension(op, "diameter", get_scalar(args, "diameter", 8.0)?)?;
            let pitch = positive_dimension(op, "pitch", get_scalar(args, "pitch", 1.25)?)?;
            let length = positive_dimension(op, "length", get_scalar(args, "length", 5.0)?)?;
            let right_hand = match get_text(args, "hand", "right")?.to_ascii_lowercase().as_str() {
                "right" | "rh" => true,
                "left" | "lh" => false,
                other => {
                    return Err(format!(
                        "{op}: hand must be 'right'/'left' (or 'rh'/'lh'), got '{other}'"
                    ))
                }
            };
            let spec = aether_contracts::MetricThreadSpec {
                nominal_diameter_mm: diameter,
                pitch_mm: pitch,
                length_mm: length,
                right_hand,
            };
            let h = kernel.metric_thread_solid(&spec, &tag)?;
            Ok((h, ConstructiveOpKind::MetricThread, tag))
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
            let base = cur_handle.ok_or("pattern_circular requires an existing base solid")?;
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
            let base = cur_handle.ok_or("linear_pattern requires an existing base solid")?;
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
            // D-023: surface the out-of-band degradation warning (the snapshot must not look like a
            // clean full success when the backend reported a partial application).
            let kernel_reported_degradation = warning.is_some();
            *feature_warning = warning;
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
                kernel_reported_degradation,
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
            EvalVal::Points(points) => {
                for point in points {
                    for x in point {
                        ((x * 1e6).round() as i64).hash(&mut h);
                    }
                }
            }
            EvalVal::Numbers(numbers) => {
                for x in numbers {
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
