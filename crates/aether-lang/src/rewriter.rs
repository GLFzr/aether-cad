use aether_contracts::{ParamMutabilityKind, PhysicalUnit};
use aether_math::units::Quantity;
use std::collections::HashMap;

use crate::ast::{Expr, FeaturePipeline, ModuleAst, ParamDecl, PartSourceDecl, PipelineCall};
use crate::evaluator::eval_expr_scalar;
use crate::parser::parse_aether_module;

/// The result of a rewrite that writes a **value** into the model.
///
/// [`Self::validated`] answers the one question a caller of `POST /api/edit` must be able to ask:
/// *did the rewriter actually evaluate what it just wrote?* It is `true` on the normal path. It is
/// `false` when the **input** module already did not evaluate (an assembly module, a feature the
/// kernel cannot build, a model with an unresolved reference): the edit is still accepted — the
/// caller's old breakage is not this edit's fault — but the caller must not read the `Ok` as
/// "this result was evaluated", and [`Self::validation_note`] says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewriteOutcome {
    pub source: String,
    pub validated: bool,
    pub validation_note: Option<String>,
}

impl RewriteOutcome {
    fn validated(source: String) -> Self {
        Self {
            source,
            validated: true,
            validation_note: None,
        }
    }

    fn not_validated(source: String, reason: &str) -> Self {
        Self {
            source,
            validated: false,
            validation_note: Some(reason.to_string()),
        }
    }
}

/// Three-level lossless bidirectional AST rewriter preserving all comments and parametric formulas.
///
/// Every operation in this type is a **byte-splice**: it replaces exactly one source range and
/// copies every other byte through untouched. That is the whole losslessness contract — comments,
/// blank lines, indentation, trailing whitespace and line endings outside the spliced range are
/// byte-identical afterwards, and each operation re-parses its own output before returning it so a
/// rewrite can never hand back source that does not compile.
pub struct BidirectionalAstRewriter;

impl BidirectionalAstRewriter {
    /// Rewrite a named argument of a specific feature step (`step_index`) to `new_value_mm_or_deg`
    /// using the 3-level mutability strategy (`DirectLiteral`, `SingleParamRef`, `CompoundExpression`).
    ///
    /// `new_value_mm_or_deg` is in **millimetres for lengths and degrees for angles** (the unit the
    /// GUI / CLI / `POST /api/edit` surface speaks). It is converted into whatever unit the
    /// argument is actually written in before it is formatted, so editing a `2.0in` argument to
    /// `25.4` writes `1.000in` and not `25.400in`.
    pub fn rewrite_step_argument(
        src: &str,
        module: &ModuleAst,
        step_index: usize,
        arg_name: &str,
        new_value: f64,
    ) -> Result<String, String> {
        Self::rewrite_step_argument_checked(src, module, step_index, arg_name, new_value).map(plain)
    }

    /// [`Self::rewrite_step_argument`], plus the [`RewriteOutcome`] verdict: `validated` says whether
    /// the written value was actually evaluated (see [`RewriteOutcome`]).
    pub fn rewrite_step_argument_checked(
        src: &str,
        module: &ModuleAst,
        step_index: usize,
        arg_name: &str,
        new_value: f64,
    ) -> Result<RewriteOutcome, String> {
        let located = locate_step(module, step_index)?;
        let arg = located
            .call
            .args
            .iter()
            .find(|a| a.name == arg_name)
            .ok_or_else(|| format!("Argument '{}' not found on step {}", arg_name, step_index))?;

        let mut env = HashMap::new();
        for p in &module.params {
            // The environment carries **base units** (mm / radians), exactly like the evaluator's
            // `parameter_env`, so `from_base_units` converts a CompoundExpression's result back into
            // the unit the argument is written in before the delta is formatted.
            env.insert(
                p.name.clone(),
                Quantity::from_contract_unit(p.default_value, p.unit).value,
            );
        }

        match arg.value.mutability_kind() {
            ParamMutabilityKind::DirectLiteral => {
                let sp = arg.value.span();
                let unit = literal_unit(&arg.value);
                let replacement = format_literal_inside(to_declared_unit(new_value, unit), unit, None);
                finish_evaluable(src, replace_byte_span(src, sp.start_byte, sp.end_byte, &replacement))
            }
            ParamMutabilityKind::SingleParamRef => {
                let ident_name = match &arg.value {
                    Expr::Ident(n, _) => n,
                    _ => return Err("Expected Ident for SingleParamRef".into()),
                };
                let param = module
                    .params
                    .iter()
                    .find(|p| &p.name == ident_name)
                    .ok_or_else(|| format!("Parameter '{}' not declared", ident_name))?;
                rewrite_param_literal_checked(src, param, new_value)
            }
            ParamMutabilityKind::CompoundExpression => {
                let unit = literal_unit(&arg.value);
                let current_base = eval_expr_scalar(&arg.value, &env)?;
                // `eval_expr_scalar` answers in base units (mm, radians); the delta is written in the
                // argument's own unit so `angle = a + b` gets a `deg` delta, not a `rad` one.
                let current = from_base_units(current_base, unit);
                let delta = new_value - current;
                let sp = arg.value.span();
                let orig_slice = &src[sp.start_byte..sp.end_byte];
                let magnitude = format_literal(delta.abs(), unit);
                let replacement = if delta >= 0.0 {
                    format!("{orig_slice} + {magnitude} /* @gui_delta */")
                } else {
                    format!("{orig_slice} - {magnitude} /* @gui_delta */")
                };
                finish_evaluable(src, replace_byte_span(src, sp.start_byte, sp.end_byte, &replacement))
            }
        }
    }

    /// Directly rewrite a top-level `@param` declaration value (for GUI slider dragging).
    ///
    /// `new_value` follows the same convention as [`Self::rewrite_step_argument`] (mm / degrees) and
    /// is converted into the parameter's declared unit. Clamping only happens against a bound the
    /// model **declared**: a bare `param x = 40mm;` has synthetic `min` / `max` values that `ast.rs`
    /// documents as UI hints, so an edit to 500 mm is written as 500 mm instead of being silently
    /// clamped to the synthetic 170 mm.
    pub fn rewrite_param_value(
        src: &str,
        module: &ModuleAst,
        param_name: &str,
        new_value: f64,
    ) -> Result<String, String> {
        Self::rewrite_param_value_checked(src, module, param_name, new_value).map(plain)
    }

    /// [`Self::rewrite_param_value`], plus the [`RewriteOutcome`] verdict.
    pub fn rewrite_param_value_checked(
        src: &str,
        module: &ModuleAst,
        param_name: &str,
        new_value: f64,
    ) -> Result<RewriteOutcome, String> {
        let param = module
            .params
            .iter()
            .find(|p| p.name == param_name)
            .ok_or_else(|| format!("Parameter '{}' not found", param_name))?;
        rewrite_param_literal_checked(src, param, new_value)
    }

    /// Append a new pipe stage (e.g. `|> fillet(...)`) right before the terminating `;` of a feature.
    pub fn append_feature_pipe(
        src: &str,
        module: &ModuleAst,
        feature_var_name: &str,
        pipe_snippet: &str,
    ) -> Result<String, String> {
        let feat = module
            .features
            .iter()
            .find(|f| f.var_name == feature_var_name)
            .ok_or_else(|| format!("Feature '{}' not found", feature_var_name))?;
        if feat.derived.is_some() {
            return Err(derived_refusal(&feat.var_name, feat.derived.as_deref().unwrap_or("")));
        }
        let pos = feat.semi_span.start_byte;
        let mut out = String::with_capacity(src.len() + pipe_snippet.len() + 8);
        out.push_str(&src[..pos]);
        out.push_str("\n    ");
        out.push_str(pipe_snippet.trim());
        out.push_str(&src[pos..]);
        finish(src, out)
    }

    // =======================================================================
    // WP-20.3: lossless structural editing
    // =======================================================================

    /// Delete one pipeline step (`step_index` is a flat index over every pipeline's steps, the same
    /// convention [`Self::rewrite_step_argument`] uses).
    ///
    /// **Dependency audit.** A step is never deleted when something still depends on it:
    ///
    /// * the first step of a multi-step pipeline is the base solid, and every following step of
    ///   that pipeline consumes it — the error lists them;
    /// * deleting the only step of a pipeline removes the pipeline, so every statement that
    ///   references the emitted solid (`base = valve`, `part("H", solid = valve)`) is listed and the
    ///   edit is refused.
    ///
    /// With no dependants the step is spliced out together with the `|>` separator in front of it,
    /// and the terminating `;` / rest of the statement is copied through byte-for-byte.
    pub fn delete_feature_step(src: &str, module: &ModuleAst, step_index: usize) -> Result<String, String> {
        let located = locate_step(module, step_index)?;
        ensure_editable_step(&located)?;
        let steps = &located.pipeline.steps;
        if located.local_index == 0 {
            if steps.len() > 1 {
                let dependants: Vec<String> = steps
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(index, step)| format!("step {index} '{}'", step.op_name))
                    .collect();
                return Err(format!(
                    "cannot delete step {step_index} of pipeline '{}': it is the base solid of the chain \
                     and {} downstream step(s) consume it — {}. Delete the pipeline instead, or reorder \
                     the chain so another step starts it",
                    located.pipeline.var_name,
                    dependants.len(),
                    dependants.join(", ")
                ));
            }
            let referrers = collect_referrers(module, located.feature_index, &located.pipeline.var_name);
            if !referrers.is_empty() {
                return Err(format!(
                    "cannot delete pipeline '{}': deleting its only step would remove the solid that {} \
                     statement(s) still reference — {}",
                    located.pipeline.var_name,
                    referrers.len(),
                    referrers.join("; ")
                ));
            }
            let (start, end) = full_line_span(src, located.pipeline.span.start_byte, located.pipeline.span.end_byte);
            return finish(src, replace_byte_span(src, start, end, ""));
        }
        // Splice from the end of the previous step (which also removes its `|>` separator) to the
        // end of this step. The `;` that terminates the statement stays exactly where it was.
        //
        // Comments win over cosmetics: if the bytes between the previous step and this one carry a
        // trailing comment (`|> drill(…)   // bore`), the deletion starts at the beginning of this
        // step's own line instead, so the comment keeps its line and survives byte-for-byte.
        let after_previous = steps[located.local_index - 1].span.end_byte;
        let step_start = located.call.span.start_byte;
        let gap = &src[after_previous..step_start];
        let line_start = line_start_of(src, step_start);
        let separator = &src[line_start..step_start];
        let separator_is_bare = separator.trim() == "|>";
        let start = if separator_is_bare && (gap.contains("//") || gap.contains("/*")) {
            line_start
        } else {
            after_previous
        };
        let end = located.call.span.end_byte;
        finish(src, replace_byte_span(src, start, end, ""))
    }

    /// Keep a step in the source but skip it at evaluation time — `|> ~fillet(…)`.
    ///
    /// The `~` is inserted immediately before the operator name, so the step's text, indentation,
    /// comments and the `|>` separator are all untouched and [`Self::unsuppress_feature_step`]
    /// restores the original bytes exactly.
    pub fn suppress_feature_step(src: &str, module: &ModuleAst, step_index: usize) -> Result<String, String> {
        let located = locate_step(module, step_index)?;
        ensure_editable_step(&located)?;
        if located.local_index == 0 {
            return Err(format!(
                "cannot suppress step {step_index} of pipeline '{}': it is the base solid of the chain, \
                 so the following steps would have nothing to operate on",
                located.pipeline.var_name
            ));
        }
        if located.call.suppressed {
            return Err(format!(
                "step {step_index} ('{}') is already suppressed",
                located.call.op_name
            ));
        }
        finish(
            src,
            replace_byte_span(src, located.call.span.start_byte, located.call.span.start_byte, "~"),
        )
    }

    /// Remove the `~` written by [`Self::suppress_feature_step`], restoring the step byte-for-byte.
    pub fn unsuppress_feature_step(src: &str, module: &ModuleAst, step_index: usize) -> Result<String, String> {
        let located = locate_step(module, step_index)?;
        ensure_editable_step(&located)?;
        if !located.call.suppressed {
            return Err(format!(
                "step {step_index} ('{}') is not suppressed",
                located.call.op_name
            ));
        }
        let floor = if located.local_index == 0 {
            located.pipeline.span.start_byte
        } else {
            located.pipeline.steps[located.local_index - 1].span.end_byte
        };
        let gap = &src[floor..located.call.span.start_byte];
        let Some(offset) = gap.rfind('~') else {
            return Err(format!(
                "step {step_index} ('{}') is marked suppressed but no `~` precedes it in the source",
                located.call.op_name
            ));
        };
        let position = floor + offset;
        finish(src, replace_byte_span(src, position, position + 1, ""))
    }

    /// Reorder the steps of one pipeline.
    ///
    /// `order[k]` is the original index of the step that must end up in slot `k`; it must be a
    /// permutation of `0..steps.len()` and `order[0]` must be `0`, because the first step is the
    /// source solid of the chain. Steps move, **separators stay**: the `|>` and the indentation in
    /// front of slot `k` are the bytes that were there before, so reordering never reflows the file.
    /// Each moved step's text is copied verbatim, so after a re-parse every step's `span` addresses
    /// exactly its own text again.
    pub fn reorder_feature_steps(
        src: &str,
        module: &ModuleAst,
        var_name: &str,
        order: &[usize],
    ) -> Result<String, String> {
        let feature_index = module
            .features
            .iter()
            .position(|f| f.var_name == var_name)
            .ok_or_else(|| format!("Feature '{}' not found", var_name))?;
        let pipeline = &module.features[feature_index];
        if let Some(origin) = &pipeline.derived {
            return Err(derived_refusal(var_name, origin));
        }
        let count = pipeline.steps.len();
        if order.len() != count {
            return Err(format!(
                "pipeline '{}' has {count} step(s); the reorder order must list all of them, got {}",
                var_name,
                order.len()
            ));
        }
        let mut seen = vec![false; count];
        for &index in order {
            if index >= count {
                return Err(format!("step index {index} is out of range for pipeline '{var_name}'"));
            }
            if seen[index] {
                return Err(format!("step index {index} appears twice in the reorder order"));
            }
            seen[index] = true;
        }
        if count > 1 && order[0] != 0 {
            return Err(format!(
                "the order for pipeline '{var_name}' must keep step 0 ('{}') first: it is the base solid",
                pipeline.steps[0].op_name
            ));
        }
        for (index, step) in pipeline.steps.iter().enumerate() {
            if step.macro_origin.is_some() {
                return Err(format!(
                    "step {index} of pipeline '{var_name}' was produced by {}, so it has no source text of \
                     its own to move; edit the macro definition or the call site instead",
                    step.macro_origin.as_deref().unwrap_or("a macro")
                ));
            }
        }

        let texts: Vec<&str> = pipeline
            .steps
            .iter()
            .map(|step| &src[step.span.start_byte..step.span.end_byte])
            .collect();
        let mut out = String::with_capacity(src.len());
        out.push_str(&src[..pipeline.steps[0].span.start_byte]);
        for (slot, &source_index) in order.iter().enumerate() {
            if slot > 0 {
                // The separator in front of this slot is the one that was already there.
                out.push_str(&src[pipeline.steps[slot - 1].span.end_byte..pipeline.steps[slot].span.start_byte]);
            }
            out.push_str(texts[source_index]);
        }
        out.push_str(&src[pipeline.steps[count - 1].span.end_byte..]);
        finish(src, out)
    }

    /// Insert or replace named arguments on one feature step.
    ///
    /// `args` carries raw `.aether` value text (`"42.5mm"`, `"fillet_r * 2"`), so the caller decides
    /// the expression. An existing argument keeps its position and only its value span is replaced;
    /// a new argument is appended after the last one (or into a freshly written argument list when
    /// the step had none). The result is re-parsed and refused if it does not compile.
    pub fn upsert_feature_args(
        src: &str,
        module: &ModuleAst,
        step_index: usize,
        args: &[(&str, &str)],
    ) -> Result<String, String> {
        Self::upsert_feature_args_checked(src, module, step_index, args).map(plain)
    }

    /// [`Self::upsert_feature_args`], plus the [`RewriteOutcome`] verdict.
    pub fn upsert_feature_args_checked(
        src: &str,
        module: &ModuleAst,
        step_index: usize,
        args: &[(&str, &str)],
    ) -> Result<RewriteOutcome, String> {
        let located = locate_step(module, step_index)?;
        ensure_editable_step(&located)?;
        if args.is_empty() {
            return Ok(RewriteOutcome::validated(src.to_string()));
        }
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        let mut appended: Vec<String> = Vec::new();
        for (name, value_text) in args {
            if name.trim().is_empty() || value_text.trim().is_empty() {
                return Err("upsert_feature_args: an argument name and its value text are both required".into());
            }
            match located.call.args.iter().find(|a| a.name == *name) {
                Some(existing) => {
                    let span = existing.value.span();
                    edits.push((span.start_byte, span.end_byte, value_text.trim().to_string()));
                }
                None => appended.push(format!("{} = {}", name, value_text.trim())),
            }
        }
        if !appended.is_empty() {
            let joined = appended.join(", ");
            match located.call.args.last() {
                Some(last) => edits.push((last.span.end_byte, last.span.end_byte, format!(", {joined}"))),
                None => edits.push((
                    located.call.span.start_byte + located.call.op_name.len(),
                    located.call.span.start_byte + located.call.op_name.len(),
                    format!("({joined})"),
                )),
            }
        }
        edits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        for pair in edits.windows(2) {
            // Descending start order: the later edit must start at or after the earlier one ends.
            if pair[1].1 > pair[0].0 && pair[1].1 != pair[1].0 {
                return Err("upsert_feature_args: the requested argument edits overlap".into());
            }
        }
        let mut out = src.to_string();
        for (start, end, text) in edits {
            out = replace_byte_span(&out, start, end, &text);
        }
        finish_evaluable(src, out)
    }

    /// Replace (or append) one `sketch <name> { … }` block.
    ///
    /// This is the write-back endpoint of the interactive 2D canvas: the canvas owns the whole
    /// block text and the rewriter only decides *where* it goes. Replacing splices exactly the
    /// block's span (plus its own whole lines when the declaration sits alone on them), so every
    /// other line of the file keeps its bytes. Appending a new block only adds bytes at the end of
    /// the file.
    pub fn upsert_sketch_block(src: &str, module: &ModuleAst, name: &str, block: &str) -> Result<String, String> {
        Self::upsert_sketch_block_checked(src, module, name, block).map(plain)
    }

    /// [`Self::upsert_sketch_block`], plus the [`RewriteOutcome`] verdict.
    pub fn upsert_sketch_block_checked(
        src: &str,
        module: &ModuleAst,
        name: &str,
        block: &str,
    ) -> Result<RewriteOutcome, String> {
        let block = block.trim();
        let block_decl = parse_aether_module(block)
            .map_err(|error| format!("upsert_sketch_block: the block text does not compile: {error}"))?;
        let provided = block_decl.sketches.iter().find(|s| s.name == name).ok_or_else(|| {
            format!(
                "upsert_sketch_block: the block text declares no sketch named '{name}' (it declares: {})",
                if block_decl.sketches.is_empty() {
                    "(no sketch)".to_string()
                } else {
                    block_decl
                        .sketches
                        .iter()
                        .map(|s| s.name.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            )
        })?;
        let expected_items = provided.items.len();

        let out = match module.sketches.iter().find(|s| s.name == name) {
            Some(existing) => {
                let (start, end) = span_with_own_lines(src, existing.span.start_byte, existing.span.end_byte);
                replace_byte_span(src, start, end, &format!("{block}\n"))
            }
            None => {
                let mut out = src.to_string();
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push('\n');
                out.push_str(block);
                out.push('\n');
                out
            }
        };
        let reparsed = parse_aether_module(&out)
            .map_err(|error| format!("upsert_sketch_block produced source that does not compile: {error}"))?;
        let written = reparsed
            .sketches
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| "upsert_sketch_block: the sketch is missing after the rewrite".to_string())?;
        if written.items.len() != expected_items {
            return Err(format!(
                "upsert_sketch_block: the sketch '{}' has {} item(s) after the rewrite but {} were written",
                name,
                written.items.len(),
                expected_items
            ));
        }
        // A sketch can also be *written* into an unusable state (over-constrained, no closed
        // contour): the write-back must not hand the canvas a block the model cannot use.
        finish_evaluable(src, out)
    }
}

// ===========================================================================
// WP-20.3 helpers
// ===========================================================================

/// One located pipeline step.
struct LocatedStep<'a> {
    feature_index: usize,
    local_index: usize,
    pipeline: &'a FeaturePipeline,
    call: &'a PipelineCall,
}

fn locate_step<'a>(module: &'a ModuleAst, step_index: usize) -> Result<LocatedStep<'a>, String> {
    let mut flat = 0usize;
    for (feature_index, pipeline) in module.features.iter().enumerate() {
        for (local_index, call) in pipeline.steps.iter().enumerate() {
            if flat == step_index {
                return Ok(LocatedStep {
                    feature_index,
                    local_index,
                    pipeline,
                    call,
                });
            }
            flat += 1;
        }
    }
    Err(format!("Step index {} out of range", step_index))
}

fn derived_refusal(var_name: &str, origin: &str) -> String {
    format!(
        "pipeline '{var_name}' was produced by {origin} and has no source text of its own, so it cannot be \
         edited structurally; edit the macro definition or the `for` body instead"
    )
}

fn ensure_editable_step(located: &LocatedStep<'_>) -> Result<(), String> {
    if let Some(origin) = &located.pipeline.derived {
        return Err(derived_refusal(&located.pipeline.var_name, origin));
    }
    if let Some(origin) = &located.call.macro_origin {
        return Err(format!(
            "step '{}' of pipeline '{}' was produced by {origin} and has no source text of its own, so it \
             cannot be edited structurally; edit the fn definition or the call site instead",
            located.call.op_name, located.pipeline.var_name
        ));
    }
    Ok(())
}

/// Every statement that still refers to the solid `name` emits, outside `skip_feature`.
fn collect_referrers(module: &ModuleAst, skip_feature: usize, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (feature_index, pipeline) in module.features.iter().enumerate() {
        if feature_index == skip_feature {
            continue;
        }
        for (step_index, step) in pipeline.steps.iter().enumerate() {
            for arg in &step.args {
                if expr_references(&arg.value, name) {
                    out.push(format!(
                        "let {} step {} ({}): argument '{}'",
                        pipeline.var_name, step_index, step.op_name, arg.name
                    ));
                }
            }
        }
    }
    for part in &module.parts {
        if let PartSourceDecl::Inline { solid } = &part.source {
            if solid == name {
                out.push(format!("part({}, solid = {})", part.name, name));
            }
        }
    }
    out
}

fn expr_references(expr: &Expr, name: &str) -> bool {
    match expr {
        Expr::Ident(ident, _) => ident == name,
        Expr::Number { .. } | Expr::String(..) | Expr::Selector(..) => false,
        Expr::VecLit(items, _) => items.iter().any(|item| expr_references(item, name)),
        Expr::UnaryNeg(inner, _) => expr_references(inner, name),
        Expr::Binary { left, right, .. } => expr_references(left, name) || expr_references(right, name),
        Expr::Call { args, .. } => args.iter().any(|arg| expr_references(arg, name)),
    }
}

/// Re-parse the rewritten source before handing it back: a rewriter that returns source which does
/// not compile is worse than one that fails.
fn finish(_before: &str, after: String) -> Result<String, String> {
    parse_aether_module(&after)
        .map_err(|error| format!("the rewrite produced source that does not compile: {error}"))?;
    Ok(after)
}

/// Re-parse **and evaluate** the rewritten source before handing it back.
///
/// Used by every operation that writes a *value* into the model (`rewrite_param_value`,
/// `rewrite_step_argument`, `upsert_feature_args`, `upsert_sketch_block`): "parses" is not enough,
/// because a value can sit inside the grammar and outside the model's own envelope — exactly the
/// `100 mm` / `3.937008 in` rounding case. If the edited module does not evaluate, the rewrite is
/// refused instead of handing the caller a module the next `/api/evaluate` will reject.
///
/// A module that was **already** not evaluable before the edit is not blamed on the edit (e.g. an
/// assembly module, which the single-part evaluator refuses by design, or a model whose feature the
/// kernel cannot build): the rewritten text is returned unchanged, so this guard only ever catches
/// failures the edit introduced.
fn finish_evaluable(original: &str, after: String) -> Result<RewriteOutcome, String> {
    let reparsed = parse_aether_module(&after)
        .map_err(|error| format!("the rewrite produced source that does not compile: {error}"))?;
    let kernel = aether_kernel::tessellator::HybridGeometryKernel::new();
    let mut evaluator = crate::evaluator::IncrementalDagEvaluator::new();
    match evaluator.evaluate(&reparsed, &kernel) {
        Ok(_) => Ok(RewriteOutcome::validated(after)),
        Err(error) => {
            let already_broken = parse_aether_module(original)
                .map(|module| {
                    crate::evaluator::IncrementalDagEvaluator::new()
                        .evaluate(&module, &kernel)
                        .is_err()
                })
                .unwrap_or(true);
            if already_broken {
                // Honest, not silent: the edit went through, but this result was NOT evaluated, and
                // the caller is told exactly that (a bare `Ok` would read as "verified").
                return Ok(RewriteOutcome::not_validated(
                    after,
                    "the input module did not evaluate before the edit, so the edit was not validated",
                ));
            }
            Err(format!(
                "the rewrite produced a module that does not evaluate (the edit is refused so the \
                 caller never receives a model the next evaluation would reject): {error}"
            ))
        }
    }
}

/// The `String`-only view of a [`RewriteOutcome`]: the source text, with the validation verdict
/// dropped. Callers that must know whether the result was evaluated use the `*_checked` variant.
fn plain(outcome: RewriteOutcome) -> String {
    outcome.source
}

/// Extend `[start, end)` to whole lines when the statement sits alone on them.
fn full_line_span(src: &str, start: usize, end: usize) -> (usize, usize) {
    span_with_own_lines(src, start, end)
}

/// Extend a span to include its own whole lines when nothing else is written on them.
///
/// The rewriter must never delete a line that also holds a comment, so the extension only happens
/// when the bytes between the line start and `start` (and between `end` and the line end) are
/// whitespace.
fn span_with_own_lines(src: &str, start: usize, end: usize) -> (usize, usize) {
    let bytes = src.as_bytes();
    let line_start = bytes[..start]
        .iter()
        .rposition(|b| *b == b'\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let prefix_blank = src[line_start..start].trim().is_empty();
    let line_end = bytes[end..]
        .iter()
        .position(|b| *b == b'\n')
        .map(|index| end + index)
        .unwrap_or(bytes.len());
    let suffix_blank = src[end..line_end].trim().is_empty();
    if prefix_blank && suffix_blank {
        (line_start, (line_end + 1).min(bytes.len()))
    } else {
        (start, end)
    }
}

fn replace_byte_span(src: &str, start: usize, end: usize, replacement: &str) -> String {
    let mut out = String::with_capacity(src.len() + replacement.len());
    out.push_str(&src[..start]);
    out.push_str(replacement);
    out.push_str(&src[end..]);
    out
}

/// The byte offset of the first character of the line that contains `position`.
fn line_start_of(src: &str, position: usize) -> usize {
    src.as_bytes()[..position]
        .iter()
        .rposition(|b| *b == b'\n')
        .map(|index| index + 1)
        .unwrap_or(0)
}

fn unit_suffix_str(u: PhysicalUnit) -> &'static str {
    match u {
        PhysicalUnit::Millimeter => "mm",
        PhysicalUnit::Centimeter => "cm",
        PhysicalUnit::Meter => "m",
        PhysicalUnit::Inch => "in",
        PhysicalUnit::Degree => "deg",
        PhysicalUnit::Radian => "rad",
        PhysicalUnit::Newton => "N",
        PhysicalUnit::MegaPascal => "MPa",
        PhysicalUnit::Dimensionless => "",
    }
}

/// The unit a literal is written in (`-30.0mm` reports `mm`, not the outer negation).
fn literal_unit(expr: &Expr) -> PhysicalUnit {
    match expr {
        Expr::Number { unit, .. } => *unit,
        Expr::UnaryNeg(inner, _) => literal_unit(inner),
        Expr::Binary { left, right, .. } => {
            let left_unit = literal_unit(left);
            if left_unit == PhysicalUnit::Dimensionless {
                literal_unit(right)
            } else {
                left_unit
            }
        }
        // An identifier or a selector carries no literal unit; millimetres are the DSL's default
        // linear unit and the one every pre-WP-20.3 call site was written against.
        _ => PhysicalUnit::Millimeter,
    }
}

/// Convert an edit-surface value (mm for lengths, degrees for angles) into `unit`.
fn to_declared_unit(value: f64, unit: PhysicalUnit) -> f64 {
    match unit {
        PhysicalUnit::Millimeter => value,
        PhysicalUnit::Centimeter => value / 10.0,
        PhysicalUnit::Meter => value / 1000.0,
        PhysicalUnit::Inch => value / 25.4,
        // The edit surface already speaks degrees for angles.
        PhysicalUnit::Degree => value,
        PhysicalUnit::Radian => value.to_radians(),
        PhysicalUnit::Newton | PhysicalUnit::MegaPascal | PhysicalUnit::Dimensionless => value,
    }
}

/// Convert an evaluator base-unit value (mm for lengths, radians for angles) into `unit`.
fn from_base_units(value: f64, unit: PhysicalUnit) -> f64 {
    match unit {
        PhysicalUnit::Millimeter => value,
        PhysicalUnit::Centimeter => value / 10.0,
        PhysicalUnit::Meter => value / 1000.0,
        PhysicalUnit::Inch => value / 25.4,
        PhysicalUnit::Degree => value.to_degrees(),
        PhysicalUnit::Radian => value,
        PhysicalUnit::Newton | PhysicalUnit::MegaPascal | PhysicalUnit::Dimensionless => value,
    }
}

/// Format a literal in `unit`.
///
/// Millimetres keep the historical three decimals (`radius = 2.000mm`, which the MCP self-healing
/// loop asserts on). Every other unit gets six, because 0.001in is 0.0254 mm — coarse enough to
/// change a real part.
fn format_literal(value: f64, unit: PhysicalUnit) -> String {
    let decimals = if unit == PhysicalUnit::Millimeter { 3 } else { 6 };
    format!("{:.*}{}", decimals, value, unit_suffix_str(unit))
}

/// Format a literal in `unit`, rounding **towards the interior** of an optional declared `[min, max]`.
///
/// The naive `format!("{:.3}")` is not safe on a bound: `100 mm` on a parameter whose declared
/// `max = 100 mm` is `3.937007874015748 in`, and formatting that with six decimals rounds *up* to
/// `3.937008 in` = `100.0000032 mm` — a module that parses but is refused by the parameter envelope
/// on the next evaluation (the audited "rewriter writes a value nobody asked for" case). So the
/// formatted text is re-read as a number and the first candidate that stays inside the declared
/// bounds is used; the last candidate is Rust's shortest round-trip form of the value itself, which
/// is inside the bounds by construction because the caller already clamped it.
fn format_literal_inside(value: f64, unit: PhysicalUnit, param: Option<&ParamDecl>) -> String {
    let base_decimals = if unit == PhysicalUnit::Millimeter { 3 } else { 6 };
    let mut candidates: Vec<String> = [base_decimals, base_decimals + 3, 12]
        .into_iter()
        .map(|decimals| format!("{:.*}", decimals, value))
        .collect();
    // Shortest round-trip form: exactly the clamped value, therefore never outside the bounds.
    candidates.push(format!("{value}"));
    for candidate in candidates {
        let Ok(parsed) = candidate.parse::<f64>() else {
            continue;
        };
        if let Some(param) = param {
            if (param.max_declared && parsed > param.max) || (param.min_declared && parsed < param.min) {
                continue;
            }
        }
        return format!("{candidate}{}", unit_suffix_str(unit));
    }
    format!("{value}{}", unit_suffix_str(unit))
}

fn rewrite_param_literal_checked(src: &str, param: &ParamDecl, new_value: f64) -> Result<RewriteOutcome, String> {
    let converted = to_declared_unit(new_value, param.unit);
    let clamped = clamp_to_declared_bounds(converted, param);
    let replacement = format_literal_inside(clamped, param.unit, Some(param));
    finish_evaluable(
        src,
        replace_byte_span(
            src,
            param.literal_span.start_byte,
            param.literal_span.end_byte,
            &replacement,
        ),
    )
}

/// Clamp against a bound the model actually declared.
///
/// A bare `param x = 40mm;` carries a synthetic `min = 0.1` / `max = 170` that `ast.rs` documents as
/// UI hints ("Synthetic defaults (from a bare `param x = ...`) are UI hints only and are not enforced
/// as hard bounds"). Clamping to them silently replaced the value the caller asked for.
fn clamp_to_declared_bounds(value: f64, param: &ParamDecl) -> f64 {
    let mut out = value;
    if param.min_declared {
        out = out.max(param.min);
    }
    if param.max_declared {
        out = out.min(param.max);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evaluator::{eval_expr_scalar, IncrementalDagEvaluator};
    use crate::parser::parse_aether_module;
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::tessellator::HybridGeometryKernel;

    const SERVO_VALVE_SCRIPT: &str = r#"
// Aerospace Hydraulic Servo Valve Housing
@param(group = "Body", min = 50mm, max = 300mm)
param body_length = 100.0mm;
@param(group = "Body", min = 40mm, max = 200mm)
param body_width = 80.0mm;
@param(group = "Bore", min = 5mm, max = 40mm)
param bore_diam = 20.0mm +-0.02mm;
@param(group = "Finishing", min = 0.5mm, max = 10mm)
param fillet_r = 2.0mm;

/* Primary datum & sketch */
sketch flange_profile { line, arc }
surface aero_cap { nurbs_g3 }

let valve = extrude(width = body_length, depth = body_width, distance = 50.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = bore_diam, depth = 50.0mm)
    |> drill_hole(center = [15.0mm, 15.0mm, 0.0mm], diameter = 6.0mm, depth = 50.0mm)
    |> drill_hole(center = [85.0mm, 15.0mm, 0.0mm], diameter = 6.0mm, depth = 50.0mm)
    |> drill_hole(center = [85.0mm, 65.0mm, 0.0mm], diameter = 6.0mm, depth = 50.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = fillet_r)
    |> chamfer(target = edges(convex && axis_min(+Z)), distance = 1.0mm);
"#;

    #[test]
    fn test_parse_and_eval_aerospace_servo_valve() {
        let ast = parse_aether_module(SERVO_VALVE_SCRIPT).unwrap();
        assert_eq!(ast.params.len(), 4);
        assert_eq!(ast.sketches.len(), 1);
        assert_eq!(ast.surfaces.len(), 1);
        assert_eq!(ast.features[0].steps.len(), 7);
        assert_eq!(ast.to_ui_parameters().len(), 4);

        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let report = eval.evaluate(&ast, &kernel).unwrap();
        assert_eq!(report.snapshots.len(), 7);
        assert_eq!(report.cache_hits, 0);
        assert_eq!(report.kernel_calls, 7);
    }

    #[test]
    fn test_incremental_dag_cache_hit_ratio() {
        let ast1 = parse_aether_module(SERVO_VALVE_SCRIPT).unwrap();
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let r1 = eval.evaluate(&ast1, &kernel).unwrap();
        assert_eq!(r1.cache_hits, 0);
        assert_eq!(r1.kernel_calls, 7);

        // Modify step 6 (index 5: fillet_r = 2.0mm -> 3.0mm)
        let modified =
            BidirectionalAstRewriter::rewrite_param_value(SERVO_VALVE_SCRIPT, &ast1, "fillet_r", 3.0).unwrap();
        let ast2 = parse_aether_module(&modified).unwrap();
        let r2 = eval.evaluate(&ast2, &kernel).unwrap();
        assert_eq!(r2.cache_hits, 5, "first 5 steps must hit cache");
        assert_eq!(r2.kernel_calls, 2, "only steps 6 and 7 recompute");
    }

    #[test]
    fn test_three_level_bidirectional_ast_rewriter() {
        let src = r#"
// Header comment 保持不变
@param(group = "Dim", min = 10mm, max = 200mm)
param body_len = 80.0mm;
/* Multi-line
   comment 必须保留 */
let part = extrude(width = body_len * 0.5 + 10.0mm, depth = body_len, distance = 30.0mm); // trailing comment
"#;
        let ast1 = parse_aether_module(src).unwrap();
        // Level 1: DirectLiteral (`distance = 30.0mm` -> 42.5mm)
        let s1 = BidirectionalAstRewriter::rewrite_step_argument(src, &ast1, 0, "distance", 42.5).unwrap();
        let ast2 = parse_aether_module(&s1).unwrap();
        assert_eq!(
            eval_expr_scalar(&ast2.features[0].steps[0].args[2].value, &HashMap::new()).unwrap(),
            42.5
        );

        // Level 2: SingleParamRef (`depth = body_len` -> 120.0mm modifies top param)
        let s2 = BidirectionalAstRewriter::rewrite_step_argument(&s1, &ast2, 0, "depth", 120.0).unwrap();
        let ast3 = parse_aether_module(&s2).unwrap();
        assert!((ast3.params[0].default_value - 120.0).abs() < 1e-6);

        // Level 3: CompoundExpression (`width = body_len * 0.5 + 10.0mm`, now = 70.0 -> drag to 85.0)
        let s3 = BidirectionalAstRewriter::rewrite_step_argument(&s2, &ast3, 0, "width", 85.0).unwrap();
        assert!(s3.contains("/* @gui_delta */"));
        let ast4 = parse_aether_module(&s3).unwrap();
        let mut env = HashMap::new();
        env.insert("body_len".into(), ast4.params[0].default_value);
        let new_w = eval_expr_scalar(&ast4.features[0].steps[0].args[0].value, &env).unwrap();
        assert!((new_w - 85.0).abs() < 1e-6);

        // Comments preserved verbatim
        assert!(s3.contains("// Header comment 保持不变"));
        assert!(s3.contains("/* Multi-line\n   comment 必须保留 */"));
        assert!(s3.contains("// trailing comment"));
    }

    #[test]
    fn test_constrained_sketch_extrude_revolve_mirror_rib_hole_wizard() {
        let script = r#"
sketch rect_plate {
    point p0 = [0.0, 0.0] fixed;
    point p1 = [78.0, 1.5];
    point p2 = [80.0, 48.0];
    point p3 = [0.0, 50.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
    horizontal(l0);
    horizontal(l2);
    vertical(l1);
    vertical(l3);
    distance(p0, p1, 80.0);
    distance(p1, p2, 50.0);
}

let housing = extrude(sketch = rect_plate, distance = 12.0mm)
    |> hole_wizard(center = [20.0mm, 25.0mm, 0.0mm], diameter = 8.0mm, depth = 12.0mm)
    |> rib(origin = [35.0mm, 23.0mm, 12.0mm], length = 30.0mm, thickness = 4.0mm, height = 10.0mm)
    |> mirror(plane_origin = [80.0mm, 0.0mm, 0.0mm], plane_normal = [1.0, 0.0, 0.0]);

let collar = revolve(inner_radius = 8.0mm, outer_radius = 16.0mm, height = 20.0mm, angle = 360.0);
"#;
        let ast = parse_aether_module(script).unwrap();
        assert_eq!(ast.sketches[0].items.len(), 14);
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let rep = eval.evaluate(&ast, &kernel).unwrap();
        assert_eq!(rep.snapshots.len(), 5);
        assert!(rep.snapshots.iter().all(|s| s.is_watertight));
        assert!(rep.snapshots[0].volume_after_mm3 > 45_000.0);
        assert!(rep.snapshots[4].volume_after_mm3 > 10_000.0);
    }

    #[test]
    fn test_sketch_dsl_circle_tangent_symmetric_and_dist_line() {
        let script = r#"
sketch cam_profile {
    point c0 = [0.0, 0.0] fixed;
    point ax0 = [0.0, -50.0] fixed;
    point ax1 = [0.0, 50.0] fixed;
    point p_top_l = [-35.0, 18.0];
    point p_top_r = [30.0, 22.0];
    point p_bot_l = [-35.0, -20.0];
    point p_bot_r = [35.0, -20.0];
    line axis_y(ax0, ax1);
    line l_top(p_top_l, p_top_r);
    line l_right(p_top_r, p_bot_r);
    line l_bot(p_bot_r, p_bot_l);
    line l_left(p_bot_l, p_top_l);
    circle bore(c0, 12.0) fixed;
    horizontal(l_top);
    horizontal(l_bot);
    symmetric(p_top_l, p_top_r, axis_y);
    dist_line(c0, l_top, 12.0);
    tangent(l_top, bore);
}

let part = extrude(sketch = cam_profile, distance = 15.0mm);
"#;
        let ast = parse_aether_module(script).unwrap();
        assert!(ast.sketches[0]
            .items
            .iter()
            .any(|it| matches!(it, crate::ast::SketchItemAst::Circle { .. })));
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let rep = eval.evaluate(&ast, &kernel).unwrap();
        assert_eq!(rep.snapshots.len(), 1);
        assert!(rep.snapshots[0].is_watertight);
        assert!(rep.snapshots[0].volume_after_mm3 > 1_000.0);
    }

    // ========================================================================
    // T12.1 — cross-entity references: one pipeline's resulting solid is
    // addressable by name from a later pipeline (`base = Housing`,
    // `tool = Boss`). Names are resolved scalar-env first, then solid-env.
    // ========================================================================

    /// Pipeline 1 emits `Housing`; pipeline 2 cuts a bore into that *same* solid.
    const CROSS_ENTITY_SUBTRACT: &str = r#"
@param(group = "Body", min = 40mm, max = 300mm)
param plate_len = 120.0mm;
@param(group = "Bore", min = 5mm, max = 60mm)
param bore_diam = 24.0mm;

let Housing = extrude(width = plate_len, depth = 90.0mm, distance = 20.0mm);

let Pocket = boolean_subtract(base = Housing, center = [60.0mm, 45.0mm, 0.0mm], diameter = bore_diam, depth = 20.0mm);
"#;

    /// Three pipelines: two named solids, then a boolean that consumes both.
    const CROSS_ENTITY_UNION: &str = r#"
let Base = extrude(width = 120.0mm, depth = 90.0mm, distance = 12.0mm);
let Boss = extrude(width = 30.0mm, depth = 30.0mm, distance = 40.0mm);
let Body = boolean_union(base = Base, tool = Boss);
"#;

    #[test]
    fn test_cross_entity_subtract_uses_parent_solid() {
        let ast = parse_aether_module(CROSS_ENTITY_SUBTRACT).unwrap();
        assert_eq!(ast.features.len(), 2, "the module must declare two sibling pipelines");
        assert_eq!(ast.features[0].var_name, "Housing");
        assert_eq!(ast.features[1].var_name, "Pocket");

        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let report = eval
            .evaluate(&ast, &kernel)
            .expect("boolean_subtract(base = Housing, ...) must resolve the solid emitted by the earlier pipeline");

        assert_eq!(report.snapshots.len(), 2);
        assert_eq!(report.cache_hits, 0);
        assert_eq!(report.kernel_calls, 2);
        assert_eq!(report.snapshots[1].op_kind, ConstructiveOpKind::BooleanSubtract);

        // The boolean must cut the *Housing* body, not a fresh default solid:
        // the kernel records the base volume of every boolean.
        let housing_vol = report.snapshots[0].volume_after_mm3;
        assert!(housing_vol > 0.0);
        assert!(
            (report.snapshots[1].volume_before_mm3 - housing_vol).abs() < 1e-6,
            "boolean base volume before = {} must equal the Housing solid volume {}",
            report.snapshots[1].volume_before_mm3,
            housing_vol
        );
        assert!(
            report.snapshots[1].volume_after_mm3 < housing_vol,
            "subtracting a bore must remove material: before = {}, after = {}",
            housing_vol,
            report.snapshots[1].volume_after_mm3
        );
        assert!(report.snapshots[1].is_watertight);
    }

    #[test]
    fn test_cross_entity_union_of_two_named_solids() {
        let ast = parse_aether_module(CROSS_ENTITY_UNION).unwrap();
        assert_eq!(ast.features.len(), 3);

        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let report = eval
            .evaluate(&ast, &kernel)
            .expect("boolean_union(base = Base, tool = Boss) must resolve both named solids");

        assert_eq!(report.snapshots.len(), 3);
        assert_eq!(report.cache_hits, 0);
        assert_eq!(report.kernel_calls, 3);
        assert_eq!(report.snapshots[2].op_kind, ConstructiveOpKind::BooleanUnion);
        assert!(report.final_handle.is_some());

        let base_vol = report.snapshots[0].volume_after_mm3;
        let boss_vol = report.snapshots[1].volume_after_mm3;
        // Base is the first union operand.
        assert!(
            (report.snapshots[2].volume_before_mm3 - base_vol).abs() < 1e-6,
            "union base volume before = {} must equal the Base solid volume {}",
            report.snapshots[2].volume_before_mm3,
            base_vol
        );
        // The second operand must be the 30x30x40 `Boss` solid: it adds
        // 30*30*(40-12) = 25_200 mm^3 above the 12 mm plate. An implementation
        // that ignored `tool` and fell back to the built-in 30x30x20 tool box
        // would only add 30*30*(20-12) = 7_200 mm^3.
        let added = report.snapshots[2].volume_after_mm3 - base_vol;
        assert!(
            added > 20_000.0,
            "union added {added} mm^3; expected the Boss solid (>=25_200), not a default tool box"
        );
        assert!(report.snapshots[2].volume_after_mm3 > boss_vol);
        assert!(report.snapshots[2].is_watertight);
    }

    #[test]
    fn test_undefined_entity_still_errors() {
        // A solid name that was never emitted must be an error, never a silent
        // scalar 0 / default solid.
        let undefined = r#"
let Housing = extrude(width = 100.0mm, depth = 80.0mm, distance = 20.0mm);
let Pocket = boolean_subtract(base = GhostPart, center = [50.0mm, 40.0mm, 0.0mm], diameter = 10.0mm, depth = 20.0mm);
"#;
        let ast = parse_aether_module(undefined).unwrap();
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();
        let err = eval
            .evaluate(&ast, &kernel)
            .expect_err("`base = GhostPart` names no parameter and no emitted solid, so evaluation must fail");
        assert!(
            err.contains("GhostPart"),
            "the diagnostic must name the unresolved entity, got: {err}"
        );

        // Guard against the trivial "reject everything" fix: a *defined* solid
        // reference must resolve in the same shape of module.
        let ok_ast = parse_aether_module(CROSS_ENTITY_SUBTRACT).unwrap();
        let mut ok_eval = IncrementalDagEvaluator::new();
        assert!(
            ok_eval.evaluate(&ok_ast, &kernel).is_ok(),
            "a defined solid reference (base = Housing) must resolve"
        );
    }

    /// Incremental cache: mutating an upstream feature parameter must invalidate
    /// every downstream step that transitively consumes that solid. The step hash
    /// folds the `EvalVal::Solid(handle)` operands, so a recomputed upstream body
    /// (new handle) forces the boolean that references it to re-run instead of
    /// being served stale from the cache.
    #[test]
    fn test_upstream_parameter_change_invalidates_downstream_hashes() {
        let cascade = r#"
@param(group = "Body", min = 4mm, max = 60mm)
param wall_t = 12.0mm;

let Base = extrude(width = 120.0mm, depth = 90.0mm, distance = wall_t);
let Boss = extrude(width = 30.0mm, depth = 30.0mm, distance = 40.0mm);
let Body = boolean_union(base = Base, tool = Boss);
"#;
        let ast1 = parse_aether_module(cascade).unwrap();
        let kernel = HybridGeometryKernel::new();
        let mut eval = IncrementalDagEvaluator::new();

        let r1 = eval.evaluate(&ast1, &kernel).expect("cold evaluation must succeed");
        assert_eq!(r1.snapshots.len(), 3);
        assert_eq!(r1.cache_hits, 0, "cold cache");
        assert_eq!(r1.kernel_calls, 3, "cold cache executes every step");
        let handle1 = r1.final_handle.expect("the module emits a final solid");
        let vol1 = r1.snapshots[2].volume_after_mm3;

        // Mutate step 1's parameter (wall thickness 12mm -> 20mm).
        let mutated = BidirectionalAstRewriter::rewrite_param_value(cascade, &ast1, "wall_t", 20.0).unwrap();
        let ast2 = parse_aether_module(&mutated).unwrap();
        let r2 = eval.evaluate(&ast2, &kernel).expect("warm evaluation must succeed");

        assert_eq!(r2.snapshots.len(), 3);
        assert_eq!(
            r2.cache_hits, 0,
            "steps 2 and 3 reference the mutated upstream solid, so nothing may be served from cache"
        );
        assert_eq!(
            r2.kernel_calls, 3,
            "all three steps (upstream + both downstream consumers) must be recomputed"
        );
        let handle2 = r2.final_handle.expect("the module emits a final solid");
        assert_ne!(
            handle2, handle1,
            "the downstream boolean must be executed against the mutated parent, not reused"
        );
        assert!(
            r2.snapshots[2].volume_after_mm3 > vol1,
            "the union volume must grow with the thicker plate: {vol1} -> {}",
            r2.snapshots[2].volume_after_mm3
        );

        // Re-evaluating the unchanged mutated module must hit the cache again:
        // folding solid handles into the hash must stay deterministic.
        let r3 = eval.evaluate(&ast2, &kernel).expect("repeat evaluation must succeed");
        assert_eq!(r3.cache_hits, 3, "an unchanged module must be fully cache-served");
        assert_eq!(r3.kernel_calls, 0, "an unchanged module must not touch the kernel");
        assert_eq!(r3.snapshots[2].volume_after_mm3, r2.snapshots[2].volume_after_mm3);
    }
}
