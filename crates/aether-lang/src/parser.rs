use aether_contracts::{
    EdgeConvexityTag, PhysicalUnit, SemanticPredicateContract, SemanticSelectorContract, SourceSpanContract,
    SurfaceTypeTag, TopologyDomain,
};
use aether_math::units::{Dimension, Quantity};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::ast::{
    BinaryOp, Expr, FeatureMacroDecl, FeaturePipeline, ImportDecl, MacroParam, MateDecl, MateKindDecl, ModuleAst,
    NamedArg, ParamDecl, PartDecl, PartSourceDecl, PipelineCall, PmiAnnotationDecl, ScalarBinding, SketchDecl,
    SketchItemAst, SurfaceDecl,
};
use crate::lexer::{tokenize, Token, TokenKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompilerDiagnostic {
    pub message: String,
    pub line: u32,
    pub col: u32,
    pub snippet: String,
    pub suggestion: String,
}

impl std::fmt::Display for CompilerDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Syntax error at {}:{}: {} (snippet: '{}', suggestion: {})",
            self.line, self.col, self.message, self.snippet, self.suggestion
        )
    }
}

struct Parser<'a> {
    src: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    /// WP-20.3: the file this source came from, when the caller knows it. A relative `import` is
    /// resolved against this file's directory; without it the working directory is used.
    file: Option<std::path::PathBuf>,
    /// WP-20.3: the files currently being parsed (outermost first), so a cyclic `import` is a
    /// diagnostic instead of unbounded recursion.
    import_stack: Vec<std::path::PathBuf>,
}

/// WP-20.3: one iteration scope of a `for` statement.
///
/// Every name a body declares is suffixed with the iteration index (`boss` -> `boss_2`) and every
/// reference to it inside the body is rewritten to the suffixed name, so two iterations can never
/// publish the same `let` name. The loop variable itself is substituted by its iteration value.
struct LoopCtx {
    var: String,
    index: usize,
    renamed: HashMap<String, String>,
}

/// Where a module statement's declarations go, plus the two environments the parser needs while it
/// has not yet handed the module to an evaluator:
///
/// * `param_env` — every `@param` default so far, in the evaluator's base units. Used to evaluate
///   later `@param(min = …)` bounds (WP-20.2) and **not** usable for `if`/`for`: a default can be
///   overridden at evaluation time, so folding control flow on it would be a lie.
/// * `const_env` — the scalars that fold from literals alone (`let thick = 6.0mm;`). This is the
///   only environment an `if` condition or a `for` bound may read.
#[derive(Default)]
struct DeclSink {
    params: Vec<ParamDecl>,
    sketches: Vec<SketchDecl>,
    surfaces: Vec<SurfaceDecl>,
    features: Vec<FeaturePipeline>,
    pmi_tags: Vec<PmiAnnotationDecl>,
    parts: Vec<PartDecl>,
    mates: Vec<MateDecl>,
    scalars: Vec<ScalarBinding>,
    macros: Vec<FeatureMacroDecl>,
    imports: Vec<ImportDecl>,
    param_env: HashMap<String, f64>,
    param_units: HashMap<String, PhysicalUnit>,
    const_env: HashMap<String, f64>,
    loops: Vec<LoopCtx>,
}

impl DeclSink {
    fn scalar_is_declared(&self, name: &str) -> bool {
        self.scalars.iter().any(|s| s.name == name)
    }
}

pub fn parse_aether_module(src: &str) -> Result<ModuleAst, CompilerDiagnostic> {
    parse_module_from(src, None, Vec::new())
}

/// WP-20.3: parse a module that was read from `path`, so a relative `import` resolves against that
/// file's directory instead of the process working directory.
pub fn parse_aether_module_in_file(src: &str, path: &std::path::Path) -> Result<ModuleAst, CompilerDiagnostic> {
    parse_module_from(src, Some(path.to_path_buf()), Vec::new())
}

fn parse_module_from(
    src: &str,
    file: Option<std::path::PathBuf>,
    mut import_stack: Vec<std::path::PathBuf>,
) -> Result<ModuleAst, CompilerDiagnostic> {
    let tokens = tokenize(src).map_err(|msg| CompilerDiagnostic {
        message: msg,
        line: 1,
        col: 1,
        snippet: src.lines().next().unwrap_or("").to_string(),
        suggestion: "Check lexical tokens and physical unit suffixes (mm, deg, MPa).".into(),
    })?;
    if let Some(path) = &file {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        import_stack.push(canonical);
    }
    let mut p = Parser {
        src,
        tokens,
        pos: 0,
        file,
        import_stack,
    };
    p.parse_module()
}

/// Sentinel `top_k` written by the parser when `axis_max`/`axis_min` is used **without** an explicit
/// `top_k` argument (WP-K2, register A10).
///
/// `AxisExtreme`'s contract field is a plain `usize`, so the DSL's "return the true extreme set"
/// default needs a representation. `top_k = 0` is that sentinel: both selector backends interpret it
/// as "keep every element whose projection score is tied with the maximum (within the selector's own
/// score tie tolerance)", which is what `faces(axis_max(+Z))` must mean — a single top face on a
/// bored plate, all four tied top edges on a box. A **written** `top_k` must be `>= 1`; the parser
/// rejects `top_k = 0` so the sentinel is never user-reachable and can never be confused with "keep
/// zero elements".
const EXTREME_SET_TOP_K: usize = 0;
/// Angular tolerance (degrees) the DSL assigns to the `normal ~ +Z` / `normal_parallel(+Z)` face
/// predicates when no explicit tolerance is written.
const NORMAL_PARALLEL_ANGLE_TOL_DEG: f64 = 5.0;

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token {
        let t = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn diag(&self, msg: &str, suggestion: &str) -> CompilerDiagnostic {
        let t = self.peek();
        let line_text = self
            .src
            .lines()
            .nth((t.span.start_line as usize).saturating_sub(1))
            .unwrap_or("")
            .to_string();
        CompilerDiagnostic {
            message: msg.to_string(),
            line: t.span.start_line,
            col: t.span.start_col,
            snippet: line_text,
            suggestion: suggestion.to_string(),
        }
    }

    fn expect_ident(&mut self, expected: Option<&str>) -> Result<Token, CompilerDiagnostic> {
        let t = self.peek().clone();
        if let TokenKind::Ident(ref id) = t.kind {
            if let Some(exp) = expected {
                if id != exp {
                    return Err(self.diag(
                        &format!("Expected identifier '{}', found '{}'", exp, id),
                        &format!("Replace '{}' with '{}'", id, exp),
                    ));
                }
            }
            self.advance();
            Ok(t)
        } else {
            Err(self.diag(
                &format!("Expected identifier, found '{}'", t.lexeme),
                "Provide a valid identifier name.",
            ))
        }
    }

    fn expect_kind(&mut self, kind: &TokenKind, label: &str) -> Result<Token, CompilerDiagnostic> {
        let t = self.peek().clone();
        if &t.kind == kind {
            self.advance();
            Ok(t)
        } else {
            Err(self.diag(
                &format!("Expected {}, found '{}'", label, t.lexeme),
                &format!("Insert missing {}", label),
            ))
        }
    }

    fn parse_module(&mut self) -> Result<ModuleAst, CompilerDiagnostic> {
        let mut sink = DeclSink::default();
        while self.peek().kind != TokenKind::Eof {
            self.parse_statement(&mut sink)?;
        }
        Ok(ModuleAst {
            params: sink.params,
            sketches: sink.sketches,
            surfaces: sink.surfaces,
            features: sink.features,
            pmi_tags: sink.pmi_tags,
            parts: sink.parts,
            mates: sink.mates,
            scalars: sink.scalars,
            macros: sink.macros,
            imports: sink.imports,
        })
    }

    /// One module statement — top level, or nested inside an `if` / `for` block.
    ///
    /// The arms are the WP-20.2 module grammar plus the WP-20.3 statements (`fn`, `import`, `if`,
    /// `for`, and the scalar form of `let`). Every arm appends to `sink`, so a nested statement
    /// lands in the module exactly as a top-level one does.
    fn parse_statement(&mut self, sink: &mut DeclSink) -> Result<(), CompilerDiagnostic> {
        match &self.peek().kind {
            TokenKind::At => {
                let at_tok = self.advance();
                let attr = self.expect_ident(None)?;
                let mut args = Vec::new();
                let mut args_end = attr.span;
                if self.peek().kind == TokenKind::LParen {
                    args = self.parse_arg_list()?;
                    args_end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                if attr.lexeme == "param" {
                    // Followed by `param name [: Type] = val;`
                    let next_kw = self.expect_ident(Some("param"))?;
                    let _ = next_kw;
                    let pname = self.expect_ident(None)?;
                    if self.peek().kind == TokenKind::Colon {
                        self.advance();
                        let _ = self.expect_ident(None)?;
                    }
                    self.expect_kind(&TokenKind::Eq, "=")?;
                    let val_tok = self.advance();
                    let (default_val, unit, lit_span) = match val_tok.kind {
                        TokenKind::Number { value, unit } => (value, unit, val_tok.span),
                        _ => {
                            return Err(self.diag(
                                "Expected numeric literal with unit for @param default",
                                "Use a literal like `24.0mm` or `45.0deg`",
                            ))
                        }
                    };
                    // WP-I2 / M09: the tolerance literal (`+-0.02mm`) that used to be stored as
                    // bare metadata is captured with its own unit so the tolerance model can
                    // tell `+-0.02mm` on an inch parameter from `+-0.02in`.
                    let mut tol_up = None;
                    let mut tol_lo = None;
                    let mut tol_unit: Option<PhysicalUnit> = None;
                    let mut tol_symmetric = false;
                    if let TokenKind::Tolerance { value, unit } = self.peek().kind {
                        self.advance();
                        tol_up = Some(value);
                        tol_lo = Some(-value);
                        tol_unit = Some(unit);
                        tol_symmetric = true;
                    }
                    if self.peek().kind == TokenKind::Semi {
                        self.advance();
                    }
                    let mut group = "General".to_string();
                    let mut min = default_val * 0.1;
                    let mut max = default_val * 3.0;
                    let mut step = 0.5;
                    let mut min_declared = false;
                    let mut max_declared = false;
                    // WP-I2 / M09: explicit upper_tol / lower_tol arguments express a
                    // unilateral (size-code style) band the `+-` literal cannot write.
                    let mut tol_explicit = false;
                    let mut tol_up_unit: Option<PhysicalUnit> = None;
                    let mut tol_lo_unit: Option<PhysicalUnit> = None;
                    for a in &args {
                        match a.name.as_str() {
                            "group" => match a.value {
                                Expr::String(ref s, _) => group = s.clone(),
                                _ => {
                                    return Err(self.diag(
                                        "@param(group = ...) must be a quoted string",
                                        "Write e.g. `@param(group = \"Mounting\", min = 20mm)`.",
                                    ))
                                }
                            },
                            // WP-20.2: a bound is an *expression*, not only a bare literal.
                            // `base * 0.5`, `-5mm`, `(2 + 1) * pitch` all used to be dropped
                            // silently (the synthetic default bound stayed), which made the
                            // declared envelope a lie. Anything that cannot be evaluated is a
                            // compile error here.
                            "min" => {
                                min = self.eval_param_number(&a.value, unit, &sink.param_env, "@param(min)")?;
                                min_declared = true;
                            }
                            "max" => {
                                max = self.eval_param_number(&a.value, unit, &sink.param_env, "@param(max)")?;
                                max_declared = true;
                            }
                            "step" => {
                                step = self.eval_param_number(&a.value, unit, &sink.param_env, "@param(step)")?;
                            }
                            "upper_tol" | "lower_tol" => {
                                if tol_symmetric {
                                    return Err(self.diag(
                                        "A @param cannot declare both a `+-` tolerance literal and \
                                             an explicit upper_tol/lower_tol band",
                                        "Use either `param x = 10.0mm +-0.02mm;` or \
                                             `@param(upper_tol = 0.02mm, lower_tol = 0.0mm) param x = 10.0mm;`",
                                    ));
                                }
                                let Some((value, unit)) = crate::tolerance::deviation_literal(&a.value) else {
                                    return Err(self.diag(
                                        "upper_tol/lower_tol must be a numeric deviation literal",
                                        "Use e.g. `upper_tol = 0.021mm, lower_tol = 0.0mm` (signed deviations)",
                                    ));
                                };
                                tol_explicit = true;
                                if a.name == "upper_tol" {
                                    tol_up = Some(value);
                                    tol_up_unit = Some(unit);
                                } else {
                                    tol_lo = Some(value);
                                    tol_lo_unit = Some(unit);
                                }
                            }
                            other => {
                                // WP-20.2: an unrecognised @param argument used to be dropped
                                // in silence, so `@param(mni = 5mm)` looked like a bound while
                                // doing nothing.
                                return Err(self.diag(
                                    &format!("unknown @param argument '{other}'"),
                                    "Supported arguments: group, min, max, step, upper_tol, lower_tol.",
                                ));
                            }
                        }
                    }
                    if tol_explicit {
                        // The two deviations must be expressed in one physical dimension; a
                        // unit-less literal means "in the parameter's own unit" (Dimensionless)
                        // and defers to a unit-carrying sibling.
                        let mut declared_unit: Option<PhysicalUnit> = None;
                        for unit in [tol_up_unit, tol_lo_unit].into_iter().flatten() {
                            if unit == PhysicalUnit::Dimensionless {
                                continue;
                            }
                            match declared_unit {
                                None => declared_unit = Some(unit),
                                Some(previous) if previous == unit => {}
                                Some(previous) => {
                                    return Err(self.diag(
                                        &format!(
                                            "upper_tol and lower_tol are written in different units \
                                                 ({:?} vs {:?})",
                                            previous, unit
                                        ),
                                        "Write both deviations in one unit (or unit-less, in the \
                                             parameter's own unit)",
                                    ));
                                }
                            }
                        }
                        tol_unit = Some(declared_unit.unwrap_or(PhysicalUnit::Dimensionless));
                    }
                    sink.params.push(ParamDecl {
                        name: pname.lexeme.clone(),
                        group,
                        min,
                        max,
                        min_declared,
                        max_declared,
                        step,
                        default_value: default_val,
                        unit,
                        tolerance_upper: tol_up,
                        tolerance_lower: tol_lo,
                        tolerance_unit: tol_unit,
                        tolerance_declared_by_explicit: tol_explicit,
                        literal_span: lit_span,
                    });
                    sink.param_env.insert(
                        pname.lexeme.clone(),
                        Quantity::from_contract_unit(default_val, unit).value,
                    );
                    sink.param_units.insert(pname.lexeme, unit);
                } else {
                    sink.pmi_tags.push(PmiAnnotationDecl {
                        kind: attr.lexeme,
                        args,
                        span: merge_span(at_tok.span, args_end),
                    });
                    if self.peek().kind == TokenKind::Semi {
                        let semi = self.advance();
                        let last = sink.pmi_tags.len() - 1;
                        sink.pmi_tags[last].span = merge_span(sink.pmi_tags[last].span, semi.span);
                    }
                }
            }
            TokenKind::Ident(kw) if kw == "param" => {
                self.advance();
                let pname = self.expect_ident(None)?;
                if self.peek().kind == TokenKind::Colon {
                    self.advance();
                    let _ = self.expect_ident(None)?;
                }
                self.expect_kind(&TokenKind::Eq, "=")?;
                let val_tok = self.advance();
                let (default_val, unit, lit_span) = match val_tok.kind {
                    TokenKind::Number { value, unit } => (value, unit, val_tok.span),
                    _ => return Err(self.diag("Expected numeric literal for param", "Use a literal like `50.0mm`")),
                };
                // WP-I2 / M09: a bare `param x = 10.0mm +-0.02mm;` declaration carries the same
                // tolerance semantics as the `@param(...)` form; capturing it here keeps the two
                // declaration forms from disagreeing about what the model tolerances are.
                let mut tolerance_upper = None;
                let mut tolerance_lower = None;
                let mut tolerance_unit = None;
                if let TokenKind::Tolerance { value, unit } = self.peek().kind {
                    self.advance();
                    tolerance_upper = Some(value);
                    tolerance_lower = Some(-value);
                    tolerance_unit = Some(unit);
                }
                if self.peek().kind == TokenKind::Semi {
                    self.advance();
                }
                sink.params.push(ParamDecl {
                    name: pname.lexeme.clone(),
                    group: "Parameters".into(),
                    min: 0.1,
                    max: default_val * 4.0 + 10.0,
                    min_declared: false,
                    max_declared: false,
                    step: 0.5,
                    default_value: default_val,
                    unit,
                    tolerance_upper,
                    tolerance_lower,
                    tolerance_unit,
                    tolerance_declared_by_explicit: false,
                    literal_span: lit_span,
                });
                sink.param_env.insert(
                    pname.lexeme.clone(),
                    Quantity::from_contract_unit(default_val, unit).value,
                );
                sink.param_units.insert(pname.lexeme, unit);
            }
            TokenKind::Ident(kw) if kw == "sketch" => {
                let start = self.advance();
                let sname = self.expect_ident(None)?;
                let (entities, items) = self.parse_sketch_block()?;
                // WP-20.2: the closing brace ends the block, not the `sketch` keyword; a
                // lossless rewriter must be able to replace the whole declaration.
                let block_end = self.tokens[self.pos.saturating_sub(1)].span;
                sink.sketches.push(SketchDecl {
                    name: sname.lexeme,
                    entities,
                    items,
                    span: merge_span(start.span, block_end),
                });
            }
            TokenKind::Ident(kw) if kw == "surface" => {
                let start = self.advance();
                let sname = self.expect_ident(None)?;
                // WP-22.1: the block is **active**. `surface <name> { <op>(...) ... }` parses its
                // body as ordinary statements, so the pipelines inside build real geometry; each of
                // them is marked `derived` (the same mechanism `fn` macros and `for` bodies use),
                // which tells the lossless rewriter these steps are not addressable source regions.
                //
                // The legacy `surface <name> { <kind> }` form — a bare kind identifier such as
                // `nurbs_g3`, no call — keeps its previous meaning (a declaration only), because
                // activating it would invent an operation the author never wrote.
                let activates = matches!(self.peek().kind, TokenKind::LBrace)
                    && matches!(
                        self.tokens.get(self.pos + 1).map(|token| &token.kind),
                        Some(TokenKind::Ident(_))
                    )
                    && matches!(
                        self.tokens.get(self.pos + 2).map(|token| &token.kind),
                        Some(TokenKind::LParen)
                    );
                let block_end;
                if activates {
                    let first_feature = sink.features.len();
                    self.expect_kind(&TokenKind::LBrace, "{")?;
                    while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
                        self.parse_statement(sink)?;
                    }
                    block_end = self.tokens[self.pos.saturating_sub(1)].span;
                    self.expect_kind(&TokenKind::RBrace, "}")?;
                    let origin = format!("surface '{}'", sname.lexeme);
                    for feature in sink.features.iter_mut().skip(first_feature) {
                        if feature.derived.is_none() {
                            feature.derived = Some(origin.clone());
                        }
                    }
                } else {
                    let _ = self.skip_brace_block()?;
                    block_end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                sink.surfaces.push(SurfaceDecl {
                    name: sname.lexeme,
                    kind: if activates { "active".into() } else { "G3Nurbs".into() },
                    span: merge_span(start.span, block_end),
                });
            }
            TokenKind::Ident(kw) if kw == "let" => {
                self.parse_let_statement(sink)?;
            }
            // WP-20.3 DSL v2: a user-defined feature macro.
            TokenKind::Ident(kw) if kw == "fn" => {
                let start = self.advance();
                sink.macros.push(self.parse_fn_decl(start.span)?);
            }
            // WP-20.3 DSL v2: module import.
            TokenKind::Ident(kw) if kw == "import" => {
                let start = self.advance();
                self.parse_import_decl(sink, start.span)?;
            }
            // WP-20.3 DSL v2: constant `if` / `else`.
            TokenKind::Ident(kw) if kw == "if" => {
                self.advance();
                self.parse_if_statement(sink)?;
            }
            // WP-20.3 DSL v2: `for i in N { … }`.
            TokenKind::Ident(kw) if kw == "for" => {
                self.advance();
                self.parse_for_statement(sink)?;
            }
            // WP-D2 / M01: assembly entry subset. `part(...)` / `mate(...)` are top-level
            // declarations like `let`, so an assembly module is still one ordered module and
            // the existing feature evaluation is unchanged.
            TokenKind::Ident(kw) if kw == "part" => {
                let start = self.advance();
                sink.parts.push(self.parse_part_decl(start.span)?);
            }
            TokenKind::Ident(kw) if kw == "mate" => {
                let start = self.advance();
                sink.mates.push(self.parse_mate_decl(start.span)?);
            }
            _ => {
                let t = self.peek().clone();
                return Err(self.diag(
                    &format!("Unexpected top-level token '{}'", t.lexeme),
                    "Expected @param, param, sketch, surface, let, fn, import, if, for, part, or mate statement.",
                ));
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // WP-20.3 statements
    // -----------------------------------------------------------------------

    /// `let name = <pipeline>;` (a feature) or `let name = <scalar expression>;` (a scalar).
    ///
    /// The two forms are told apart by look-ahead: a feature body starts with an operator call
    /// (`extrude(…)`), which is an identifier followed by `(`. A bare `let x = op;` (a call with no
    /// argument list) stays a feature as long as `x` is not a scalar name the module already
    /// declared, so the pre-WP-20.3 grammar keeps working unchanged.
    fn parse_let_statement(&mut self, sink: &mut DeclSink) -> Result<(), CompilerDiagnostic> {
        let let_tok = self.advance();
        let var = self.expect_ident(None)?;
        self.expect_kind(&TokenKind::Eq, "=")?;
        if self.starts_feature_call(sink) {
            let mut steps = Vec::new();
            steps.push(self.parse_pipeline_call()?);
            while self.peek().kind == TokenKind::Pipe {
                self.advance();
                steps.push(self.parse_pipeline_call()?);
            }
            let semi = self.expect_kind(&TokenKind::Semi, ";")?;
            if steps[0].suppressed {
                return Err(self.diag(
                    &format!(
                        "the first step of pipeline '{}' is suppressed; it is the base solid of the \
                         chain and there is nothing for the following steps to operate on",
                        var.lexeme
                    ),
                    "Remove the `~` from the first step, or suppress a later one.",
                ));
            }
            // WP-20.3: expand a `fn` feature macro at the call site. The expanded steps carry the
            // call's span and a `macro_origin`, so the lossless rewriter refuses to splice them
            // (they have no source text of their own).
            if let Some(index) = sink.macros.iter().position(|m| m.name == steps[0].op_name) {
                let decl = sink.macros[index].clone();
                let expanded = self.expand_macro_call(&decl, &steps[0])?;
                steps.splice(0..1, expanded);
            }
            sink.features.push(FeaturePipeline {
                var_name: var.lexeme,
                steps,
                semi_span: semi.span,
                span: merge_span(let_tok.span, semi.span),
                derived: None,
            });
            let index = sink.features.len() - 1;
            self.apply_loop_renames_to_feature(sink, index);
            return Ok(());
        }
        let value = self.parse_expr()?;
        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
        // A literal-only binding is also usable as an `if` condition / `for` bound. One that reads a
        // `@param` is *not*: the parameter can be overridden at evaluation time, so folding it here
        // would silently ignore the override.
        if let Ok(constant) = self.const_scalar(&value, &sink.const_env, &sink.param_env) {
            sink.const_env.insert(var.lexeme.clone(), constant);
        }
        sink.scalars.push(ScalarBinding {
            name: var.lexeme,
            value,
            span: merge_span(let_tok.span, semi.span),
        });
        let index = sink.scalars.len() - 1;
        self.apply_loop_renames_to_scalar(sink, index);
        Ok(())
    }

    /// True when the token after `let name =` starts an operator call rather than a scalar.
    fn starts_feature_call(&self, sink: &DeclSink) -> bool {
        // `let x = ~op(…)` is a (rejected, see below) suppressed base step, not a scalar.
        if self.peek().kind == TokenKind::Tilde {
            return true;
        }
        match &self.peek().kind {
            TokenKind::Ident(name) => {
                if crate::evaluator::is_math_function(name) {
                    return false;
                }
                if self
                    .tokens
                    .get(self.pos + 1)
                    .is_some_and(|t| t.kind == TokenKind::LParen)
                {
                    return true;
                }
                !sink.param_env.contains_key(name)
                    && !sink.const_env.contains_key(name)
                    && !sink.scalar_is_declared(name)
            }
            _ => false,
        }
    }

    /// `fn pad(len = 20.0mm, wid = 10.0mm, d = 4.0mm) = extrude(…) |> fillet(…);`
    fn parse_fn_decl(&mut self, start: SourceSpanContract) -> Result<FeatureMacroDecl, CompilerDiagnostic> {
        let name = self.expect_ident(None)?;
        self.expect_kind(&TokenKind::LParen, "(")?;
        let mut params = Vec::new();
        while self.peek().kind != TokenKind::RParen && self.peek().kind != TokenKind::Eof {
            let param = self.expect_ident(None)?;
            let default = if self.peek().kind == TokenKind::Eq {
                self.advance();
                Some(self.parse_expr()?)
            } else {
                None
            };
            if params.iter().any(|p: &MacroParam| p.name == param.lexeme) {
                return Err(self.diag(
                    &format!("duplicate parameter '{}' in fn '{}'", param.lexeme, name.lexeme),
                    "Give every macro parameter a distinct name.",
                ));
            }
            params.push(MacroParam {
                name: param.lexeme,
                default,
            });
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RParen, ")")?;
        self.expect_kind(&TokenKind::Eq, "=")?;
        let mut body = Vec::new();
        body.push(self.parse_pipeline_call()?);
        while self.peek().kind == TokenKind::Pipe {
            self.advance();
            body.push(self.parse_pipeline_call()?);
        }
        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
        Ok(FeatureMacroDecl {
            name: name.lexeme,
            params,
            body,
            span: merge_span(start, semi.span),
        })
    }

    /// `import "lib/pocket.aether";`
    ///
    /// Only the imported module's `fn` macros and scalar bindings are merged. Sketches and feature
    /// pipelines are **not**: their spans point into the imported file, and merging them would let
    /// the lossless rewriter splice text that does not belong to this source.
    fn parse_import_decl(&mut self, sink: &mut DeclSink, start: SourceSpanContract) -> Result<(), CompilerDiagnostic> {
        let path_token = self.peek().clone();
        let TokenKind::StringLit(written) = path_token.kind.clone() else {
            return Err(self.diag(
                "import must be followed by a quoted path",
                "Write `import \"lib/pocket.aether\";`.",
            ));
        };
        self.advance();
        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
        let resolved = self.resolve_import_path(&written)?;
        let canonical = std::fs::canonicalize(&resolved).unwrap_or_else(|_| resolved.clone());
        if self.import_stack.contains(&canonical) {
            return Err(self.diag(
                &format!("cyclic import of '{}'", resolved.display()),
                "Break the import cycle: an imported module must not import one of its importers.",
            ));
        }
        let text = std::fs::read_to_string(&resolved).map_err(|error| {
            self.diag(
                &format!("cannot read imported module '{}': {error}", resolved.display()),
                "Check the path; a relative import resolves against the importing file's directory.",
            )
        })?;
        let imported =
            parse_module_from(&text, Some(resolved.clone()), self.import_stack.clone()).map_err(|error| {
                self.diag(
                    &format!("imported module '{}' does not compile: {error}", resolved.display()),
                    "Fix the imported module first.",
                )
            })?;
        // WP-20.3 review F3: an `import` carries only what it can carry **soundly** — `fn` macros and
        // scalar bindings, whose text never needs to be spliced into this file. Every other
        // declaration type is refused *by class and by name*, because silently dropping a sketch or a
        // pipeline leaves the importing module quietly missing geometry.
        let lost = unsupported_import_declarations(&imported);
        if !lost.is_empty() {
            return Err(self.diag(
                &format!(
                    "imported module '{}' declares {} that this `import` cannot carry into the current \
                     file: {}. Only `fn` feature macros and scalar `let` bindings are imported (their \
                     source text stays in the imported file, so the lossless rewriter can never splice \
                     text that belongs to another file); a sketch or a pipeline imported from elsewhere \
                     would have spans pointing into that other file",
                    resolved.display(),
                    lost.len(),
                    lost.join("; ")
                ),
                "Move those declarations into the importing file, or import a library that declares only \
                 `fn` macros and scalar `let` bindings.",
            ));
        }
        for macro_decl in imported.macros {
            if sink.macros.iter().any(|m| m.name == macro_decl.name) {
                return Err(self.diag(
                    &format!(
                        "import '{}' defines fn '{}', which this module already declares",
                        resolved.display(),
                        macro_decl.name
                    ),
                    "Rename one of the two macros.",
                ));
            }
            sink.macros.push(macro_decl);
        }
        for scalar in imported.scalars {
            if sink.scalar_is_declared(&scalar.name) || sink.param_env.contains_key(&scalar.name) {
                return Err(self.diag(
                    &format!(
                        "import '{}' defines '{}', which this module already declares",
                        resolved.display(),
                        scalar.name
                    ),
                    "Rename one of the two bindings.",
                ));
            }
            sink.scalars.push(scalar);
        }
        sink.imports.push(ImportDecl {
            path: written,
            resolved: resolved.display().to_string(),
            span: merge_span(start, semi.span),
        });
        Ok(())
    }

    fn resolve_import_path(&self, written: &str) -> Result<std::path::PathBuf, CompilerDiagnostic> {
        let candidate = std::path::PathBuf::from(written);
        if candidate.is_absolute() {
            return Ok(candidate);
        }
        match &self.file {
            Some(file) => {
                let base = file.parent().unwrap_or_else(|| std::path::Path::new("."));
                Ok(base.join(candidate))
            }
            None => Ok(std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join(candidate)),
        }
    }

    /// `if <condition> { … } [else if <condition> { … }]* [else { … }]`
    ///
    /// The condition must fold from literals, because a `@param` value can be overridden at
    /// evaluation time and the branch is chosen at parse time. Exactly one branch reaches the sink:
    /// after a branch is taken every later branch is skipped, and an `else if` chain keeps testing
    /// until one matches.
    fn parse_if_statement(&mut self, sink: &mut DeclSink) -> Result<(), CompilerDiagnostic> {
        let mut taken = self.parse_condition(&sink.const_env, &sink.param_env)?;
        if taken {
            self.parse_braced_block(sink)?;
        } else {
            self.skip_brace_block()?;
        }
        while self.is_else(&self.peek().kind) {
            self.advance();
            if matches!(&self.peek().kind, TokenKind::Ident(kw) if kw == "if") {
                self.advance();
                let nested = self.parse_condition(&sink.const_env, &sink.param_env)?;
                if !taken && nested {
                    self.parse_braced_block(sink)?;
                    taken = true;
                } else {
                    self.skip_brace_block()?;
                }
                continue;
            }
            if taken {
                self.skip_brace_block()?;
            } else {
                self.parse_braced_block(sink)?;
            }
            break;
        }
        Ok(())
    }

    fn is_else(&self, kind: &TokenKind) -> bool {
        matches!(kind, TokenKind::Ident(kw) if kw == "else")
    }

    fn parse_braced_block(&mut self, sink: &mut DeclSink) -> Result<(), CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LBrace, "{")?;
        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            self.parse_statement(sink)?;
        }
        self.expect_kind(&TokenKind::RBrace, "}")?;
        Ok(())
    }

    /// `for <var> in <count> { … }` — emits one copy of the body per iteration, with the loop
    /// variable substituted by the iteration index and every name the body declares suffixed with
    /// that index.
    fn parse_for_statement(&mut self, sink: &mut DeclSink) -> Result<(), CompilerDiagnostic> {
        let var = self.expect_ident(None)?;
        self.expect_ident(Some("in"))?;
        let bound_expr = self.parse_expr()?;
        let count = self
            .const_scalar(&bound_expr, &sink.const_env, &sink.param_env)
            .map_err(|error| {
                self.diag(
                    &error,
                    "A `for` bound must fold from literals (`for i in 4`), because a @param value can be \
                 overridden at evaluation time.",
                )
            })?;
        if !(count.is_finite() && count >= 0.0 && count.fract() == 0.0 && count <= 1024.0) {
            return Err(self.diag(
                &format!("the `for` bound must be a whole number of iterations in 0..=1024, got {count}"),
                "Write e.g. `for i in 4 { … }`.",
            ));
        }
        let iterations = count as usize;
        let block_start = self.pos;
        for index in 0..iterations {
            // Re-read the same `{ … }` token range once per iteration: the body is written once in
            // the source and every iteration is a real copy of it with the loop variable bound to
            // that iteration's index.
            self.pos = block_start;
            sink.loops.push(LoopCtx {
                var: var.lexeme.clone(),
                index,
                renamed: HashMap::new(),
            });
            let body = self.parse_braced_block(sink);
            sink.loops.pop();
            body?;
        }
        Ok(())
    }

    /// Fold a parse-time constant expression: literals, already-declared literal scalars and the
    /// built-in math functions.
    ///
    /// A name that is a declared `@param` is refused **by name and by kind**: the diagnostic says
    /// which parameter it is, that a design table / the GUI can override it at evaluation time, and
    /// therefore why the branch cannot be decided here (WP-20.3 tracking item `OPEN-DSL-01`).
    fn const_scalar(
        &self,
        expr: &Expr,
        env: &HashMap<String, f64>,
        params: &HashMap<String, f64>,
    ) -> Result<f64, String> {
        match expr {
            Expr::Number { value, unit, .. } => Ok(Quantity::from_contract_unit(*value, *unit).value),
            Expr::UnaryNeg(inner, _) => Ok(-self.const_scalar(inner, env, params)?),
            Expr::Binary { op, left, right, .. } => {
                let l = self.const_scalar(left, env, params)?;
                let r = self.const_scalar(right, env, params)?;
                match op {
                    BinaryOp::Add => Ok(l + r),
                    BinaryOp::Sub => Ok(l - r),
                    BinaryOp::Mul => Ok(l * r),
                    BinaryOp::Div => {
                        if r == 0.0 {
                            Err("division by zero in a constant expression".to_string())
                        } else {
                            Ok(l / r)
                        }
                    }
                }
            }
            Expr::Ident(name, _) => match env.get(name).copied() {
                Some(value) => Ok(value),
                None => Err(match params.get(name) {
                    Some(_) => format!(
                        "'{name}' is a @param, so it cannot decide an `if` / `for` at parse time: a design \
                         table or the GUI can override it at evaluation time and the same script would then \
                         need the other branch (folding it here would silently fix the declared default). \
                         Drive the difference with an expression inside a feature argument, or bind a \
                         literal scalar `let` and branch on that"
                    ),
                    None => format!(
                        "'{name}' is not a literal constant here: only a scalar `let` whose value folds \
                         from literals can be read by `if` / `for`"
                    ),
                }),
            },
            Expr::Call { name, args, .. } => {
                let values = args
                    .iter()
                    .map(|arg| self.const_scalar(arg, env, params))
                    .collect::<Result<Vec<_>, _>>()?;
                crate::evaluator::eval_math_function(name, &values)
            }
            Expr::String(_, _) | Expr::VecLit(_, _) | Expr::Selector(_, _) => {
                Err("a constant `if` / `for` value must be a number".to_string())
            }
        }
    }

    /// Parse `expr [<op> expr]` and fold it. Without a comparison operator the value is truthy when
    /// it is not zero, so `if flag { … }` works with `let flag = 1.0;`.
    fn parse_condition(
        &mut self,
        env: &HashMap<String, f64>,
        params: &HashMap<String, f64>,
    ) -> Result<bool, CompilerDiagnostic> {
        let lhs_expr = self.parse_expr()?;
        let lhs = self
            .const_scalar(&lhs_expr, env, params)
            .map_err(|error| self.diag(&error, "An `if` condition must be a compile-time constant."))?;
        let op = self.peek().kind.clone();
        let comparison = match op {
            TokenKind::Lt => Some(0u8),
            TokenKind::Le => Some(1),
            TokenKind::Gt => Some(2),
            TokenKind::Ge => Some(3),
            TokenKind::EqEq => Some(4),
            TokenKind::Ne => Some(5),
            _ => None,
        };
        let Some(code) = comparison else {
            return Ok(lhs != 0.0);
        };
        self.advance();
        let rhs_expr = self.parse_expr()?;
        let rhs = self
            .const_scalar(&rhs_expr, env, params)
            .map_err(|error| self.diag(&error, "An `if` condition must be a compile-time constant."))?;
        // Comparing lengths is exact in millimetres; a tiny tolerance keeps `if 6.0mm > 0.2in`
        // (0.2in = 5.08mm) from being decided by float noise.
        let tolerance = 1e-9 * lhs.abs().max(rhs.abs()).max(1.0);
        Ok(match code {
            0 => lhs < rhs - tolerance,
            1 => lhs <= rhs + tolerance,
            2 => lhs > rhs + tolerance,
            3 => lhs >= rhs - tolerance,
            4 => (lhs - rhs).abs() <= tolerance,
            _ => (lhs - rhs).abs() > tolerance,
        })
    }

    /// Expand one `fn` macro call into its body steps with the parameters substituted.
    fn expand_macro_call(
        &self,
        decl: &FeatureMacroDecl,
        call: &PipelineCall,
    ) -> Result<Vec<PipelineCall>, CompilerDiagnostic> {
        let macro_name = decl.name.as_str();
        let mut map: HashMap<String, Expr> = HashMap::new();
        for arg in &call.args {
            let param = if let Some(rest) = arg.name.strip_prefix("arg") {
                rest.parse::<usize>().ok().and_then(|index| decl.params.get(index))
            } else {
                decl.params.iter().find(|p| p.name == arg.name)
            };
            let Some(param) = param else {
                return Err(self.diag(
                    &format!("fn '{}' takes no argument named '{}'", macro_name, arg.name),
                    &format!(
                        "Declared parameters: {}.",
                        if decl.params.is_empty() {
                            "(none)".to_string()
                        } else {
                            decl.params
                                .iter()
                                .map(|p| p.name.clone())
                                .collect::<Vec<_>>()
                                .join(", ")
                        }
                    ),
                ));
            };
            if map.insert(param.name.clone(), arg.value.clone()).is_some() {
                return Err(self.diag(
                    &format!("fn '{}' receives '{}' twice", macro_name, param.name),
                    "Pass each parameter once (named or positional, not both).",
                ));
            }
        }
        for param in &decl.params {
            if map.contains_key(&param.name) {
                continue;
            }
            match &param.default {
                Some(default) => {
                    map.insert(param.name.clone(), default.clone());
                }
                None => {
                    return Err(self.diag(
                        &format!("fn '{}' requires the argument '{}'", macro_name, param.name),
                        "Pass it at the call site; it has no default in the macro definition.",
                    ))
                }
            }
        }
        let mut out = Vec::with_capacity(decl.body.len());
        for step in &decl.body {
            let args = step
                .args
                .iter()
                .map(|arg| NamedArg {
                    name: arg.name.clone(),
                    value: respan_expr(&map_idents(&arg.value, &map), call.span),
                    span: call.span,
                })
                .collect();
            out.push(PipelineCall {
                op_name: step.op_name.clone(),
                args,
                span: call.span,
                suppressed: step.suppressed,
                macro_origin: Some(format!("fn '{macro_name}'")),
            });
        }
        Ok(out)
    }

    // -----------------------------------------------------------------------
    // `for`-body renaming
    // -----------------------------------------------------------------------

    fn apply_loop_renames_to_feature(&mut self, sink: &mut DeclSink, index: usize) {
        if sink.loops.is_empty() {
            return;
        }
        let depths = sink.loops.len();
        let mut name = sink.features[index].var_name.clone();
        for depth in 0..depths {
            let loop_var = sink.loops[depth].var.clone();
            let loop_index = sink.loops[depth].index;
            // 1) the loop variable becomes the iteration's literal value.
            let loop_map = HashMap::from([(
                loop_var,
                Expr::Number {
                    value: loop_index as f64,
                    unit: PhysicalUnit::Dimensionless,
                    span: sink.features[index].span,
                },
            )]);
            map_pipeline_idents(&mut sink.features[index], &loop_map);
            // 2) names this body already declared in this iteration keep their suffix.
            let pairs: Vec<(String, String)> = sink.loops[depth]
                .renamed
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (original, suffixed) in pairs {
                let rename_map = HashMap::from([(original, Expr::Ident(suffixed, sink.features[index].span))]);
                map_pipeline_idents(&mut sink.features[index], &rename_map);
            }
            // 3) this iteration's own name gets the suffix.
            let suffixed = format!("{name}_{loop_index}");
            sink.loops[depth].renamed.insert(name.clone(), suffixed.clone());
            name = suffixed;
        }
        sink.features[index].var_name = name;
        let origin = {
            let innermost = &sink.loops[depths - 1];
            format!("for '{}' iteration {}", innermost.var, innermost.index)
        };
        sink.features[index].derived = Some(origin);
    }

    fn apply_loop_renames_to_scalar(&mut self, sink: &mut DeclSink, index: usize) {
        if sink.loops.is_empty() {
            return;
        }
        let depths = sink.loops.len();
        let mut name = sink.scalars[index].name.clone();
        for depth in 0..depths {
            let loop_var = sink.loops[depth].var.clone();
            let loop_index = sink.loops[depth].index;
            let loop_map = HashMap::from([(
                loop_var,
                Expr::Number {
                    value: loop_index as f64,
                    unit: PhysicalUnit::Dimensionless,
                    span: sink.scalars[index].span,
                },
            )]);
            sink.scalars[index].value = map_idents(&sink.scalars[index].value, &loop_map);
            let pairs: Vec<(String, String)> = sink.loops[depth]
                .renamed
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (original, suffixed) in pairs {
                let rename_map = HashMap::from([(original, Expr::Ident(suffixed, sink.scalars[index].span))]);
                sink.scalars[index].value = map_idents(&sink.scalars[index].value, &rename_map);
            }
            let suffixed = format!("{name}_{loop_index}");
            sink.loops[depth].renamed.insert(name.clone(), suffixed.clone());
            name = suffixed;
        }
        sink.scalars[index].name = name;
    }

    /// WP-D2 / M01: `part("NAME", solid = <let>);` or `part("NAME", file = "part.stp", ...);`.
    ///
    /// Accepted arguments: the first positional (or `name`-shaped) argument is the part name; the
    /// geometry source is exactly one of `solid = <let name>` / `file = "<path>"` (the second
    /// positional argument is shorthand: an identifier is an inline solid, a string is a file);
    /// `part_number`, `material`, `density` and `at` are carried through as expressions for the
    /// assembly layer, which evaluates them (so they may reference `@param` values).
    fn parse_part_decl(&mut self, start: SourceSpanContract) -> Result<PartDecl, CompilerDiagnostic> {
        let args = self.parse_arg_list()?;
        let semi = self.expect_kind(&TokenKind::Semi, ";")?;

        let mut name: Option<String> = None;
        let mut inline: Option<String> = None;
        let mut file: Option<String> = None;
        let mut rest: Vec<NamedArg> = Vec::new();
        for arg in args {
            match arg.name.as_str() {
                "arg0" => name = Some(self.name_from_expr(&arg.value, "the first part(...) argument (the part name)")?),
                "arg1" => match &arg.value {
                    Expr::Ident(id, _) => inline = Some(id.clone()),
                    Expr::String(path, _) => file = Some(path.clone()),
                    _ => {
                        return Err(self.diag(
                            "the second part(...) argument must be an inline solid name or a STEP file path",
                            "Write `part(\"NAME\", solid = <let name>)` or `part(\"NAME\", file = \"part.stp\")`.",
                        ))
                    }
                },
                "solid" => match &arg.value {
                    Expr::Ident(id, _) => inline = Some(id.clone()),
                    _ => {
                        return Err(self.diag(
                            "`solid = ...` must name a `let` pipeline of this module",
                            "Write `part(\"NAME\", solid = plate)` where `let plate = ...` exists.",
                        ))
                    }
                },
                "file" => match &arg.value {
                    Expr::String(path, _) => file = Some(path.clone()),
                    _ => {
                        return Err(self.diag(
                            "`file = ...` must be a quoted STEP file path",
                            "Write `part(\"NAME\", file = \"parts/plate.stp\")`.",
                        ))
                    }
                },
                "part_number" | "material" | "density" | "at" => rest.push(arg),
                other => {
                    return Err(self.diag(
                        &format!("Unknown part(...) argument '{other}'"),
                        "Accepted part(...) arguments: solid, file, part_number, material, density, at.",
                    ))
                }
            }
        }

        let name = name.ok_or_else(|| {
            self.diag(
                "part(...) needs a part name as its first argument",
                "Write e.g. part(\"PLATE-001\", solid = plate);",
            )
        })?;
        let source =
            match (inline, file) {
                (Some(solid), None) => PartSourceDecl::Inline { solid },
                (None, Some(path)) => PartSourceDecl::File { path },
                (Some(_), Some(_)) => {
                    return Err(self.diag(
                        "part(...) declares both an inline solid and a file; a part has exactly one geometry source",
                        "Keep either `solid = <let name>` or `file = \"...\"`, not both.",
                    ))
                }
                (None, None) => return Err(self.diag(
                    "part(...) declares no geometry source: give either `solid = <let name>` or `file = \"path.stp\"`",
                    "Write e.g. part(\"PLATE-001\", solid = plate);",
                )),
            };
        Ok(PartDecl {
            name,
            source,
            args: rest,
            span: merge_span(start, semi.span),
        })
    }

    /// WP-D2 / M01: `mate("A", "B", type = "coincident", ...);`.
    ///
    /// The two positional authors are the part names; the constraint type is either the third
    /// positional argument or `type = "..."`. Every other named argument is carried through to the
    /// assembly layer, which validates the parameter set per constraint type (a misspelled
    /// argument is an explicit error, never a silently dropped constraint).
    fn parse_mate_decl(&mut self, start: SourceSpanContract) -> Result<MateDecl, CompilerDiagnostic> {
        let args = self.parse_arg_list()?;
        let semi = self.expect_kind(&TokenKind::Semi, ";")?;

        let mut part_a: Option<String> = None;
        let mut part_b: Option<String> = None;
        let mut kind: Option<MateKindDecl> = None;
        let mut rest: Vec<NamedArg> = Vec::new();
        for arg in args {
            match arg.name.as_str() {
                "arg0" => part_a = Some(self.name_from_expr(&arg.value, "the first mate(...) argument (part a)")?),
                "arg1" => part_b = Some(self.name_from_expr(&arg.value, "the second mate(...) argument (part b)")?),
                "arg2" | "type" => kind = Some(self.mate_kind_from_expr(&arg.value)?),
                _ => rest.push(arg),
            }
        }

        let part_a = part_a.ok_or_else(|| {
            self.diag(
                "mate(...) needs two part names as its first two arguments",
                "Write e.g. mate(\"PLATE-001\", \"POST-002\", type = \"coincident\");",
            )
        })?;
        let part_b = part_b.ok_or_else(|| {
            self.diag(
                "mate(...) needs two part names; the second part name is missing",
                "Write e.g. mate(\"PLATE-001\", \"POST-002\", type = \"coincident\");",
            )
        })?;
        let kind = kind.ok_or_else(|| {
            self.diag(
                "mate(...) needs a constraint type",
                "Set `type = \"coincident\"` (supported: coincident, offset, angle, parallel).",
            )
        })?;
        Ok(MateDecl {
            part_a,
            part_b,
            kind,
            args: rest,
            span: merge_span(start, semi.span),
        })
    }

    /// A part/mate name is written as a quoted string (`"PLATE-001"`) or a bare identifier.
    fn name_from_expr(&self, value: &Expr, what: &str) -> Result<String, CompilerDiagnostic> {
        match value {
            Expr::String(name, _) => Ok(name.clone()),
            Expr::Ident(name, _) => Ok(name.clone()),
            _ => Err(self.diag(
                &format!("{what} must be a quoted name or an identifier"),
                "Write e.g. part(\"PLATE-001\", ...) / mate(\"PLATE-001\", \"POST-002\", ...).",
            )),
        }
    }

    /// A mate type is written as `"coincident"` or the bare keyword `coincident`.
    fn mate_kind_from_expr(&self, value: &Expr) -> Result<MateKindDecl, CompilerDiagnostic> {
        let keyword = match value {
            Expr::String(name, _) => name.clone(),
            Expr::Ident(name, _) => name.clone(),
            _ => {
                return Err(self.diag(
                    "the mate type must be a quoted keyword or an identifier",
                    "Supported mate types: coincident, offset, angle, parallel.",
                ))
            }
        };
        MateKindDecl::parse(&keyword).ok_or_else(|| {
            let supported: Vec<&str> = MateKindDecl::ALL.iter().map(|kind| kind.as_str()).collect();
            let supported = supported.join(", ");
            self.diag(
                &format!("mate type '{keyword}' is not supported; supported mate types: {supported}"),
                &format!("Replace '{keyword}' with one of: {supported}."),
            )
        })
    }

    /// Parse one `sketch <name> { … }` body.
    ///
    /// WP-20.2 rewrite. Three audited silent-losses lived in this function:
    ///
    /// 1. **Units were discarded.** `point p = [1in, 0.0];` became `1.0` and was then read as one
    ///    *millimetre*, so the sketch was 25.4x too small with no diagnostic. Coordinates, radii and
    ///    angles are now parsed as real [`Expr`] nodes, which keep the literal's `PhysicalUnit` and
    ///    are evaluated against the module environment (`@param` driven geometry works).
    /// 2. **A negative scalar lost its sign.** `distance(p0, p1, -30.0)` recorded `+30.0`: the `-`
    ///    token fell into the catch-all branch and only the magnitude reached the solver. A negative
    ///    length is now an explicit evaluation error, never a silently positive constraint.
    /// 3. **Unknown tokens were skipped.** Anything the arg loop did not recognise was consumed and
    ///    dropped, so a typo produced a constraint that quietly meant something else. It is now a
    ///    compile error that names the offending token.
    ///
    /// Every item also records its own statement [`SourceSpanContract`] (keyword → `;`) for the
    /// lossless rewriter of WP-20.3.
    fn parse_sketch_block(&mut self) -> Result<(Vec<String>, Vec<SketchItemAst>), CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LBrace, "{")?;
        let mut entities = Vec::new();
        let mut items = Vec::new();
        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            if let TokenKind::Ident(kw) = self.peek().kind.clone() {
                let start = self.peek().span;
                match kw.as_str() {
                    "point" => {
                        self.advance();
                        let pname = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::Eq, "=")?;
                        self.expect_kind(&TokenKind::LBracket, "[")?;
                        let x = self.parse_expr()?;
                        self.expect_kind(&TokenKind::Comma, ",")?;
                        let y = self.parse_expr()?;
                        self.expect_kind(&TokenKind::RBracket, "]")?;
                        let mut fixed = false;
                        if let TokenKind::Ident(ref fkw) = self.peek().kind {
                            if fkw == "fixed" {
                                fixed = true;
                                self.advance();
                            }
                        }
                        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
                        entities.push(pname.clone());
                        items.push(SketchItemAst::Point {
                            name: pname,
                            x,
                            y,
                            fixed,
                            span: merge_span(start, semi.span),
                        });
                    }
                    "line"
                        if self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| matches!(t.kind, TokenKind::Ident(_))) =>
                    {
                        self.advance();
                        let lname = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::LParen, "(")?;
                        let p1 = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::Comma, ",")?;
                        let p2 = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::RParen, ")")?;
                        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
                        entities.push(lname.clone());
                        items.push(SketchItemAst::Line {
                            name: lname,
                            p1,
                            p2,
                            span: merge_span(start, semi.span),
                        });
                    }
                    "circle"
                        if self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| matches!(t.kind, TokenKind::Ident(_))) =>
                    {
                        self.advance();
                        let cname = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::LParen, "(")?;
                        let center = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::Comma, ",")?;
                        let radius = self.parse_expr()?;
                        self.expect_kind(&TokenKind::RParen, ")")?;
                        let mut fixed_radius = false;
                        if let TokenKind::Ident(ref fkw) = self.peek().kind {
                            if fkw == "fixed" {
                                fixed_radius = true;
                                self.advance();
                            }
                        }
                        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
                        entities.push(cname.clone());
                        items.push(SketchItemAst::Circle {
                            name: cname,
                            center,
                            radius,
                            fixed_radius,
                            span: merge_span(start, semi.span),
                        });
                    }
                    "arc"
                        if self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| matches!(t.kind, TokenKind::Ident(_))) =>
                    {
                        self.advance();
                        let aname = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::LParen, "(")?;
                        let center = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::Comma, ",")?;
                        let radius = self.parse_expr()?;
                        self.expect_kind(&TokenKind::Comma, ",")?;
                        let start_angle_deg = self.parse_expr()?;
                        self.expect_kind(&TokenKind::Comma, ",")?;
                        let end_angle_deg = self.parse_expr()?;
                        self.expect_kind(&TokenKind::RParen, ")")?;
                        let mut fixed_radius = false;
                        if let TokenKind::Ident(ref fkw) = self.peek().kind {
                            if fkw == "fixed" {
                                fixed_radius = true;
                                self.advance();
                            }
                        }
                        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
                        entities.push(aname.clone());
                        items.push(SketchItemAst::Arc {
                            name: aname,
                            center,
                            radius,
                            start_angle_deg,
                            end_angle_deg,
                            fixed_radius,
                            span: merge_span(start, semi.span),
                        });
                    }
                    ckind
                        if sketch_constraint_entity_arity(ckind).is_some()
                            && self
                                .tokens
                                .get(self.pos + 1)
                                .is_some_and(|t| t.kind == TokenKind::LParen) =>
                    {
                        let ckind = self.advance().lexeme;
                        let entity_args = sketch_constraint_entity_arity(&ckind).unwrap_or(0);
                        self.expect_kind(&TokenKind::LParen, "(")?;
                        let mut cargs = Vec::new();
                        let mut scalar_expr: Option<Expr> = None;
                        let mut scalar_unit = PhysicalUnit::Millimeter;
                        for index in 0..entity_args {
                            if index > 0 {
                                self.expect_kind(&TokenKind::Comma, ",")?;
                            }
                            cargs.push(self.expect_ident(None)?.lexeme);
                        }
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                            if !self.is_expr_start() {
                                let t = self.peek().clone();
                                return Err(self.diag(
                                    &format!(
                                        "constraint '{ckind}' expects a numeric value after the comma, found '{}'",
                                        t.lexeme
                                    ),
                                    "Write e.g. `distance(p0, p1, 30.0mm);`.",
                                ));
                            }
                            let expr = self.parse_expr()?;
                            scalar_unit = sketch_scalar_unit(&expr);
                            scalar_expr = Some(expr);
                        }
                        let rparen = self.expect_kind(&TokenKind::RParen, ")")?;
                        let semi = self.expect_kind(&TokenKind::Semi, ";")?;
                        // Keep the literal path (a compile-time constant in mm / deg) for callers
                        // that read `scalar` as a plain number; an expression keeps its AST form and
                        // is evaluated against the module environment by the evaluator.
                        let scalar = scalar_expr
                            .as_ref()
                            .and_then(|e| self.eval_const_length(e.clone()).ok());
                        items.push(SketchItemAst::Constraint {
                            kind: ckind,
                            args: cargs,
                            scalar,
                            scalar_unit,
                            scalar_expr,
                            span: merge_span(merge_span(start, rparen.span), semi.span),
                        });
                    }
                    other if SKETCH_ENTITY_KINDS.contains(&other) => {
                        // A **declaration-only** entity kind: `sketch flange { line, arc }`.
                        // It contributes no geometry (there is nothing to solve), so it is recorded
                        // for the AST consumer and the block stays empty — and an empty sketch is
                        // refused loudly by the extrusion instead of being replaced by a rectangle.
                        // Anything *else* bare is a typo and stays an error.
                        entities.push(other.to_string());
                        self.advance();
                        while self.peek().kind == TokenKind::Comma {
                            self.advance();
                        }
                    }
                    other => {
                        // WP-20.2: a bare identifier used to be swallowed as an "entity" with no
                        // geometry behind it, which made a typo look like a declared item.
                        return Err(self.diag(
                            &format!("unknown sketch statement '{other}'"),
                            "Supported: point, line, circle, arc, horizontal, vertical, parallel, \
                             perpendicular, coincident, distance, dist_line, tangent, symmetric, \
                             angle, equal_length, equal_radius, concentric, midpoint, \
                             point_on_circle, point_on_line, fix_x, fix_y, tangent_arc_line, \
                             tangent_arc_arc.",
                        ));
                    }
                }
            } else {
                let t = self.peek().clone();
                return Err(self.diag(
                    &format!("unexpected token '{}' inside a sketch block", t.lexeme),
                    "Sketch items are `point`, `line`, `circle`, `arc` and constraints, each ending \
                     with `;`.",
                ));
            }
        }
        self.expect_kind(&TokenKind::RBrace, "}")?;
        Ok((entities, items))
    }

    /// True when the next token can start an expression (used to detect the optional numeric tail
    /// of a sketch constraint such as `distance(p0, p1, 30mm)`).
    fn is_expr_start(&self) -> bool {
        // An identifier is a legal start here: the constraint's entity arity is already known, so
        // whatever comes after the last entity argument is the numeric value, and a parameter name is
        // a perfectly good value (`distance(p0, p1, pitch)`).
        matches!(
            self.peek().kind,
            TokenKind::Number { .. } | TokenKind::Minus | TokenKind::Plus | TokenKind::LParen | TokenKind::Ident(_)
        )
    }

    /// Fold a constraint's numeric argument to millimetres / degrees at parse time.
    ///
    /// Only literal arithmetic (no identifiers) is folded, so `scalar` stays a plain number for
    /// callers that never see the module environment (`aether-app` / `aether-mcp` drawing seeds).
    /// A parametric constraint keeps its expression in `scalar_expr` and is folded by the
    /// evaluator against the real parameter values.
    fn eval_const_length(&self, expr: Expr) -> Result<f64, CompilerDiagnostic> {
        match expr {
            Expr::Number { value, unit, .. } => Ok(normalise_sketch_scalar(value, unit)),
            Expr::UnaryNeg(inner, _) => Ok(-self.eval_const_length(*inner)?),
            Expr::Binary { op, left, right, .. } => {
                let l = self.eval_const_length(*left)?;
                let r = self.eval_const_length(*right)?;
                Ok(match op {
                    BinaryOp::Add => l + r,
                    BinaryOp::Sub => l - r,
                    BinaryOp::Mul => l * r,
                    BinaryOp::Div => {
                        if r == 0.0 {
                            return Err(
                                self.diag("division by zero in a sketch constraint", "Write a non-zero divisor.")
                            );
                        }
                        l / r
                    }
                })
            }
            _ => Err(self.diag("not a constant", "Use a literal.")),
        }
    }

    /// Evaluate one `@param(min/max/step = …)` expression into the **parameter's declared unit**.
    ///
    /// The expression is first folded to base units (mm for lengths, radians for angles, raw for
    /// dimensionless, mirroring `aether_lang::evaluator::parameter_env`) and then divided by the
    /// value of one declared unit, so `param x = 20mm; @param(min = x * 0.5)` yields `10` and the
    /// same declaration on an inch parameter yields `0.3937`. A unit-less literal is read in the
    /// parameter's own unit (the convention [`crate::tolerance`] already uses). A literal whose
    /// physical dimension contradicts the parameter is a compile error, never a silent mix.
    fn eval_param_number(
        &self,
        expr: &Expr,
        declared_unit: PhysicalUnit,
        env: &HashMap<String, f64>,
        what: &str,
    ) -> Result<f64, CompilerDiagnostic> {
        let base = self.eval_param_base(expr, declared_unit, env, what)?;
        let factor = Quantity::from_contract_unit(1.0, declared_unit).value;
        Ok(base / factor)
    }

    fn eval_param_base(
        &self,
        expr: &Expr,
        declared_unit: PhysicalUnit,
        env: &HashMap<String, f64>,
        what: &str,
    ) -> Result<f64, CompilerDiagnostic> {
        let target = Quantity::from_contract_unit(1.0, declared_unit).dim;
        match expr {
            Expr::Number { value, unit, .. } => {
                if *unit == PhysicalUnit::Dimensionless {
                    // Read in the parameter's own unit.
                    let factor = Quantity::from_contract_unit(1.0, declared_unit).value;
                    return Ok(value * factor);
                }
                let quantity = Quantity::from_contract_unit(*value, *unit);
                if quantity.dim != target {
                    return Err(self.diag(
                        &format!(
                            "{what} is written in {:?}, but the parameter is declared in {:?}",
                            unit, declared_unit
                        ),
                        "Use a unit of the same physical dimension (mm/cm/m/in for lengths, \
                         deg/rad for angles).",
                    ));
                }
                Ok(quantity.value)
            }
            Expr::UnaryNeg(inner, _) => Ok(-self.eval_param_base(inner, declared_unit, env, what)?),
            Expr::Ident(name, _) => env.get(name).copied().ok_or_else(|| {
                self.diag(
                    &format!("{what} references '{name}', which is not a parameter declared above this line"),
                    "Declare the parameter first, or write a literal such as `10mm`.",
                )
            }),
            Expr::Binary { op, left, right, .. } => {
                let l = self.eval_param_base(left, declared_unit, env, what)?;
                let r = self.eval_param_base(right, declared_unit, env, what)?;
                match op {
                    BinaryOp::Add => Ok(l + r),
                    BinaryOp::Sub => Ok(l - r),
                    BinaryOp::Mul => Ok(l * r),
                    BinaryOp::Div => {
                        if r == 0.0 {
                            return Err(self.diag(
                                &format!("{what} divides by zero"),
                                "Write a non-zero divisor in the bound expression.",
                            ));
                        }
                        Ok(l / r)
                    }
                }
            }
            _ => Err(self.diag(
                &format!("{what} must be a numeric expression"),
                "Write e.g. `@param(min = 10mm, max = base * 2.0)`.",
            )),
        }
    }

    fn skip_brace_block(&mut self) -> Result<Vec<String>, CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LBrace, "{")?;
        let mut depth = 1usize;
        let mut items = Vec::new();
        while depth > 0 && self.peek().kind != TokenKind::Eof {
            let t = self.advance();
            match t.kind {
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => depth -= 1,
                TokenKind::Ident(s) => items.push(s),
                _ => {}
            }
        }
        Ok(items)
    }

    fn parse_pipeline_call(&mut self) -> Result<PipelineCall, CompilerDiagnostic> {
        // WP-20.3: `|> ~fillet(…)` keeps the step in the source but skips it at evaluation time.
        let mut suppressed = false;
        if self.peek().kind == TokenKind::Tilde {
            self.advance();
            suppressed = true;
        }
        let op = self.expect_ident(None)?;
        let args = if self.peek().kind == TokenKind::LParen {
            self.parse_arg_list()?
        } else {
            vec![]
        };
        let end_span = self.tokens[self.pos.saturating_sub(1)].span;
        Ok(PipelineCall {
            op_name: op.lexeme,
            args,
            span: SourceSpanContract {
                start_byte: op.span.start_byte,
                end_byte: end_span.end_byte,
                start_line: op.span.start_line,
                start_col: op.span.start_col,
                end_line: end_span.end_line,
                end_col: end_span.end_col,
            },
            suppressed,
            macro_origin: None,
        })
    }

    fn parse_arg_list(&mut self) -> Result<Vec<NamedArg>, CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LParen, "(")?;
        let mut args = Vec::new();
        while self.peek().kind != TokenKind::RParen && self.peek().kind != TokenKind::Eof {
            // Support named `k = expr` or positional `expr`
            let is_named = matches!(self.peek().kind, TokenKind::Ident(_))
                && self.tokens.get(self.pos + 1).is_some_and(|t| t.kind == TokenKind::Eq);

            if is_named {
                let name = self.expect_ident(None)?;
                self.expect_kind(&TokenKind::Eq, "=")?;
                let val = self.parse_expr()?;
                let end_span = val.span();
                args.push(NamedArg {
                    name: name.lexeme,
                    value: val,
                    span: SourceSpanContract {
                        start_byte: name.span.start_byte,
                        end_byte: end_span.end_byte,
                        start_line: name.span.start_line,
                        start_col: name.span.start_col,
                        end_line: end_span.end_line,
                        end_col: end_span.end_col,
                    },
                });
            } else {
                let val = self.parse_expr()?;
                let sp = val.span();
                args.push(NamedArg {
                    name: format!("arg{}", args.len()),
                    value: val,
                    span: sp,
                });
            }

            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RParen, ")")?;
        Ok(args)
    }

    fn parse_expr(&mut self) -> Result<Expr, CompilerDiagnostic> {
        self.parse_add_sub()
    }

    fn parse_add_sub(&mut self) -> Result<Expr, CompilerDiagnostic> {
        let mut lhs = self.parse_mul_div()?;
        while matches!(self.peek().kind, TokenKind::Plus | TokenKind::Minus) {
            let op_tok = self.advance();
            let rhs = self.parse_mul_div()?;
            let op = if op_tok.kind == TokenKind::Plus {
                BinaryOp::Add
            } else {
                BinaryOp::Sub
            };
            let sp = merge_span(lhs.span(), rhs.span());
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_mul_div(&mut self) -> Result<Expr, CompilerDiagnostic> {
        let mut lhs = self.parse_primary()?;
        while matches!(self.peek().kind, TokenKind::Star | TokenKind::Slash) {
            let op_tok = self.advance();
            let rhs = self.parse_primary()?;
            let op = if op_tok.kind == TokenKind::Star {
                BinaryOp::Mul
            } else {
                BinaryOp::Div
            };
            let sp = merge_span(lhs.span(), rhs.span());
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
                span: sp,
            };
        }
        Ok(lhs)
    }

    fn parse_primary(&mut self) -> Result<Expr, CompilerDiagnostic> {
        let t = self.peek().clone();
        match t.kind {
            TokenKind::Number { value, unit } => {
                self.advance();
                Ok(Expr::Number {
                    value,
                    unit,
                    span: t.span,
                })
            }
            TokenKind::StringLit(s) => {
                self.advance();
                Ok(Expr::String(s, t.span))
            }
            TokenKind::Minus => {
                self.advance();
                let inner = self.parse_primary()?;
                let sp = merge_span(t.span, inner.span());
                Ok(Expr::UnaryNeg(Box::new(inner), sp))
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect_kind(&TokenKind::RParen, ")")?;
                Ok(inner)
            }
            TokenKind::LBracket => {
                self.advance();
                let mut items = Vec::new();
                while self.peek().kind != TokenKind::RBracket && self.peek().kind != TokenKind::Eof {
                    items.push(self.parse_expr()?);
                    if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    } else {
                        break;
                    }
                }
                let end = self.expect_kind(&TokenKind::RBracket, "]")?;
                Ok(Expr::VecLit(items, merge_span(t.span, end.span)))
            }
            TokenKind::Ident(ref id) if id == "faces" || id == "edges" || id == "vertices" => {
                let sel = self.parse_selector()?;
                let end_span = self.tokens[self.pos.saturating_sub(1)].span;
                Ok(Expr::Selector(sel, merge_span(t.span, end_span)))
            }
            TokenKind::Ident(id) => {
                self.advance();
                // WP-20.3: a built-in math call — `sqrt(area)`, `sin(30.0deg)`, `min(a, b)`.
                // `faces` / `edges` / `vertices` are handled above as selectors, and a user `fn`
                // macro is a *feature* statement, never an expression, so an identifier followed by
                // `(` inside an argument list can only be a math call.
                if self.peek().kind == TokenKind::LParen {
                    self.advance();
                    let mut args = Vec::new();
                    while self.peek().kind != TokenKind::RParen && self.peek().kind != TokenKind::Eof {
                        args.push(self.parse_expr()?);
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    let end = self.expect_kind(&TokenKind::RParen, ")")?;
                    return Ok(Expr::Call {
                        name: id,
                        args,
                        span: merge_span(t.span, end.span),
                    });
                }
                Ok(Expr::Ident(id, t.span))
            }
            _ => Err(self.diag(
                &format!("Unexpected expression token '{}'", t.lexeme),
                "Expected number, variable, vector `[x, y, z]`, or topology selector.",
            )),
        }
    }

    fn parse_selector(&mut self) -> Result<SemanticSelectorContract, CompilerDiagnostic> {
        let dom_tok = self.expect_ident(None)?;
        let domain = match dom_tok.lexeme.as_str() {
            "faces" => TopologyDomain::Faces,
            "edges" => TopologyDomain::Edges,
            _ => TopologyDomain::Vertices,
        };
        self.expect_kind(&TokenKind::LParen, "(")?;
        let pred = self.parse_sel_or()?;
        self.expect_kind(&TokenKind::RParen, ")")?;
        Ok(SemanticSelectorContract {
            domain,
            predicate: pred,
        })
    }

    fn parse_sel_or(&mut self) -> Result<SemanticPredicateContract, CompilerDiagnostic> {
        let mut items = vec![self.parse_sel_and()?];
        while self.peek().kind == TokenKind::OrOr {
            self.advance();
            items.push(self.parse_sel_and()?);
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(SemanticPredicateContract::Or(items))
        }
    }

    fn parse_sel_and(&mut self) -> Result<SemanticPredicateContract, CompilerDiagnostic> {
        let mut items = vec![self.parse_sel_atom()?];
        while self.peek().kind == TokenKind::AndAnd {
            self.advance();
            items.push(self.parse_sel_atom()?);
        }
        if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(SemanticPredicateContract::And(items))
        }
    }

    fn parse_sel_atom(&mut self) -> Result<SemanticPredicateContract, CompilerDiagnostic> {
        if self.peek().kind == TokenKind::Bang {
            self.advance();
            let inner = self.parse_sel_atom()?;
            return Ok(SemanticPredicateContract::Not(Box::new(inner)));
        }
        let kw = self.expect_ident(None)?;
        match kw.lexeme.as_str() {
            "convex" => Ok(SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex)),
            "concave" => Ok(SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Concave)),
            "smooth" => Ok(SemanticPredicateContract::EdgeConvexity(
                EdgeConvexityTag::SmoothTangent,
            )),
            "cylinder" => Ok(SemanticPredicateContract::SurfaceKind(SurfaceTypeTag::Cylinder)),
            "plane" => Ok(SemanticPredicateContract::SurfaceKind(SurfaceTypeTag::Plane)),
            "normal" => {
                self.expect_kind(&TokenKind::Tilde, "~")?;
                let dir = self.parse_axis_vec()?;
                Ok(SemanticPredicateContract::NormalParallel {
                    dir,
                    angle_tol_deg: NORMAL_PARALLEL_ANGLE_TOL_DEG,
                    bidirectional: false,
                })
            }
            // WP-K2: the contract's `NormalParallel` predicate under its plan spelling
            // (`normal_parallel(+Z)`), so local face selection reads like the other predicates
            // (`within_sphere(...)`, `axis_max(...)`). Same semantics as `normal ~ +Z`: one-sided
            // outward normal, 5 deg tolerance.
            "normal_parallel" => {
                let dir = self.parse_normal_parallel_axis()?;
                Ok(SemanticPredicateContract::NormalParallel {
                    dir,
                    angle_tol_deg: NORMAL_PARALLEL_ANGLE_TOL_DEG,
                    bidirectional: false,
                })
            }
            // WP-K2: the contract's `WithinSphere` predicate — the "local selection" the DSL could
            // not express before (FEASIBILITY_AUDIT §B5: `edges(concave && within_sphere([x,y,z], 12))`).
            "within_sphere" => {
                let (center, radius_mm) = self.parse_within_sphere_args()?;
                Ok(SemanticPredicateContract::WithinSphere { center, radius_mm })
            }
            // Lead D-025 (contract v3.3, additive): the axis-aligned counterpart of within_sphere.
            "within_box" => {
                let (min, max) = self.parse_within_box_args()?;
                Ok(SemanticPredicateContract::WithinBox { min, max })
            }
            // WP-K2 / register A10: no explicit `top_k` means the true extreme set, not a frozen 4.
            "axis_max" => self.parse_axis_extreme(true),
            "axis_min" => self.parse_axis_extreme(false),
            "parallel" => {
                self.expect_kind(&TokenKind::LParen, "(")?;
                let axis = self.parse_axis_vec()?;
                self.expect_kind(&TokenKind::RParen, ")")?;
                Ok(SemanticPredicateContract::EdgeParallel {
                    axis,
                    angle_tol_deg: NORMAL_PARALLEL_ANGLE_TOL_DEG,
                })
            }
            "from_feature" => {
                self.expect_kind(&TokenKind::LParen, "(")?;
                let name = match self.advance().kind {
                    TokenKind::StringLit(s) => s,
                    _ => {
                        return Err(self.diag(
                            "Expected string literal inside from_feature(...)",
                            "Write `from_feature(\"main_bore\")`",
                        ))
                    }
                };
                self.expect_kind(&TokenKind::RParen, ")")?;
                Ok(SemanticPredicateContract::FromFeature { feature_name: name })
            }
            "adjacent_to" => {
                self.expect_kind(&TokenKind::LParen, "(")?;
                let sub = self.parse_selector()?;
                self.expect_kind(&TokenKind::RParen, ")")?;
                Ok(SemanticPredicateContract::AdjacentToFaces(Box::new(sub)))
            }
            other => Err(self.diag(
                &format!("Unknown selector predicate '{}'", other),
                "Use convex, concave, smooth, plane, cylinder, normal ~ +Z, normal_parallel(+Z), \
                 within_sphere([x, y, z], r), within_box([min_x, min_y, min_z], [max_x, max_y, max_z]), \
                 parallel(+Z), axis_max(+Z), axis_min(+Z), from_feature(...), adjacent_to(...).",
            )),
        }
    }

    /// Signed axis / vector literal for the axis-taking predicates (`normal ~ +Z`, `parallel(+Z)`,
    /// `axis_max(+Z)`, `axis_min(+Z)`).
    ///
    /// Lead review round (rev-k2): this helper used to silently fall back to `+Z` for an unknown
    /// axis name and returned `[0,0,0]` for a zero vector, so `axis_max(+Q)` / `axis_max([0,0,0])`
    /// parsed as `+Z` while a hand-built zero-axis `AxisExtreme` is an OCCT error — the DSL hid a
    /// cross-backend disagreement. Unknown names, zero vectors and non-finite components are compile
    /// errors now; valid models (x/y/z and non-zero vectors) are unaffected.
    fn parse_axis_vec(&mut self) -> Result<[f64; 3], CompilerDiagnostic> {
        let sign = if self.peek().kind == TokenKind::Plus {
            self.advance();
            1.0
        } else if self.peek().kind == TokenKind::Minus {
            self.advance();
            -1.0
        } else {
            1.0
        };
        if self.peek().kind == TokenKind::LBracket {
            let expr = self.parse_primary()?;
            if let Expr::VecLit(items, _) = expr {
                let mut v = [0.0; 3];
                for (i, it) in items.iter().take(3).enumerate() {
                    if let Expr::Number { value, .. } = it {
                        v[i] = *value;
                    }
                }
                let v = [sign * v[0], sign * v[1], sign * v[2]];
                return self.validate_axis_vector(v);
            }
            return Err(self.diag("Expected an axis vector after the sign", "Write e.g. `[0, 0, 1]`."));
        }
        let ax = self.expect_ident(None)?;
        match ax.lexeme.as_str() {
            "X" | "x" => Ok([sign, 0.0, 0.0]),
            "Y" | "y" => Ok([0.0, sign, 0.0]),
            "Z" | "z" => Ok([0.0, 0.0, sign]),
            other => Err(self.diag(
                &format!("selector axis must be x, y or z, found '{other}'"),
                "Write `+Z` / `-X` (or an explicit non-zero `[x, y, z]` direction); a non-x/y/z axis \
                 is not silently treated as +Z.",
            )),
        }
    }

    /// Rejects a zero or non-finite axis vector (Lead review round). A zero axis cannot be
    /// normalised; substituting `+Z` would query a different selector than the model wrote.
    fn validate_axis_vector(&self, vector: [f64; 3]) -> Result<[f64; 3], CompilerDiagnostic> {
        let norm_sq: f64 = vector.iter().map(|component| component * component).sum();
        if !vector.iter().all(|component| component.is_finite()) || norm_sq <= 0.0 {
            return Err(self.diag(
                &format!("selector axis must be a finite non-zero direction, got {vector:?}"),
                "Write e.g. `+Z` (or an explicit non-zero `[x, y, z]` direction).",
            ));
        }
        Ok(vector)
    }

    /// `normal_parallel(+Z)` / `normal_parallel(-X)` / `normal_parallel(axis = +Z)` /
    /// `normal_parallel([0, 0, 1])`.
    ///
    /// WP-K2: unlike the legacy `normal ~ +Z` helper, an unknown axis name or a zero vector is a
    /// **compile error** here. Silently mapping `+Q` to `+Z` (the legacy `parse_axis_vec` fallback)
    /// would build a different selector than the model wrote; WP-K2's argument rules say a non-x/y/z
    /// axis must be rejected.
    fn parse_normal_parallel_axis(&mut self) -> Result<[f64; 3], CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LParen, "(")?;
        // Both `normal_parallel(+Z)` and `normal_parallel(axis = +Z)` are accepted.
        let axis = if matches!(self.peek().kind, TokenKind::Ident(_))
            && self.tokens.get(self.pos + 1).is_some_and(|t| t.kind == TokenKind::Eq)
        {
            let name = self.expect_ident(None)?;
            if name.lexeme != "axis" {
                return Err(self.diag(
                    &format!(
                        "normal_parallel takes a single `axis` argument, found '{}'",
                        name.lexeme
                    ),
                    "Write `normal_parallel(+Z)` or `normal_parallel(axis = +Z)`.",
                ));
            }
            self.expect_kind(&TokenKind::Eq, "=")?;
            self.parse_axis_unit_vector("normal_parallel")?
        } else {
            self.parse_axis_unit_vector("normal_parallel")?
        };
        self.expect_kind(&TokenKind::RParen, ")")?;
        Ok(axis)
    }

    /// Signed axis/vector literal whose direction must be a real unit direction: `+X`/`-Z`/`x` or
    /// `[x, y, z]`. A zero or non-finite vector is a compile error.
    fn parse_axis_unit_vector(&mut self, predicate: &str) -> Result<[f64; 3], CompilerDiagnostic> {
        let sign = if self.peek().kind == TokenKind::Plus {
            self.advance();
            1.0
        } else if self.peek().kind == TokenKind::Minus {
            self.advance();
            -1.0
        } else {
            1.0
        };
        let vector = if self.peek().kind == TokenKind::LBracket {
            self.parse_selector_point(&format!("{predicate}: axis"))?
        } else {
            let ax = self.expect_ident(None)?;
            match ax.lexeme.as_str() {
                "X" | "x" => [1.0, 0.0, 0.0],
                "Y" | "y" => [0.0, 1.0, 0.0],
                "Z" | "z" => [0.0, 0.0, 1.0],
                other => {
                    return Err(self.diag(
                        &format!("{predicate}: axis must be x, y or z, found '{other}'"),
                        "Write `normal_parallel(+Z)` / `normal_parallel(-X)` (or an explicit \
                         `[x, y, z]` direction).",
                    ))
                }
            }
        };
        let vector = [sign * vector[0], sign * vector[1], sign * vector[2]];
        let norm_sq: f64 = vector.iter().map(|c| c * c).sum();
        if !vector.iter().all(|c| c.is_finite()) || norm_sq <= 0.0 {
            return Err(self.diag(
                &format!("{predicate}: axis must be a finite non-zero direction, got {vector:?}"),
                "Write e.g. `normal_parallel(+Z)`.",
            ));
        }
        Ok(vector)
    }

    /// `axis_max(+Z)` / `axis_max(+Z, top_k = 2)` / `axis_min(...)`.
    ///
    /// WP-K2 (register A10, second half): with no explicit `top_k`, the predicate carries the
    /// extreme-set sentinel [`EXTREME_SET_TOP_K`] — "every element tied at the maximum projection
    /// score". The old parser froze `top_k = 4`, which made `faces(axis_max(+Z))` open the top face
    /// **plus three side faces** (`shell(open = faces(axis_max(+Z)))` gave 35,280 mm³ instead of
    /// 73,068 mm³ on a 100 x 80 x 50 box). An explicit `top_k` keeps the documented top-k meaning.
    fn parse_axis_extreme(&mut self, max: bool) -> Result<SemanticPredicateContract, CompilerDiagnostic> {
        let predicate = if max { "axis_max" } else { "axis_min" };
        self.expect_kind(&TokenKind::LParen, "(")?;
        let axis = self.parse_axis_vec()?;
        let mut top_k = EXTREME_SET_TOP_K;
        if self.peek().kind == TokenKind::Comma {
            self.advance();
            let name = self.expect_ident(None)?;
            if name.lexeme != "top_k" {
                return Err(self.diag(
                    &format!(
                        "{predicate} only takes a `top_k` argument after its axis, found '{}'",
                        name.lexeme
                    ),
                    &format!("Write `{predicate}(+Z)` or `{predicate}(+Z, top_k = 2)`."),
                ));
            }
            self.expect_kind(&TokenKind::Eq, "=")?;
            let token = self.advance();
            let value = match token.kind {
                TokenKind::Number {
                    value,
                    unit: aether_contracts::PhysicalUnit::Dimensionless,
                } => value,
                _ => {
                    return Err(self.diag(
                        &format!("{predicate}: top_k must be a positive integer literal"),
                        &format!("Write e.g. `{predicate}(+Z, top_k = 2)`."),
                    ))
                }
            };
            if !value.is_finite() || value < 1.0 || (value - value.round()).abs() > 1e-9 {
                return Err(self.diag(
                    &format!(
                        "{predicate}: top_k must be a positive integer (>= 1), got {value}; \
                         `top_k = 0` is the internal extreme-set sentinel and is not user-reachable"
                    ),
                    &format!("Write e.g. `{predicate}(+Z, top_k = 2)`, or omit top_k for the extreme set."),
                ));
            }
            top_k = value.round() as usize;
        }
        self.expect_kind(&TokenKind::RParen, ")")?;
        let axis = if max { axis } else { [-axis[0], -axis[1], -axis[2]] };
        Ok(SemanticPredicateContract::AxisExtreme { axis, top_k })
    }

    /// `within_sphere([x, y, z], r)` or `within_sphere(center = [x, y, z], radius = r)`.
    ///
    /// The centred predicate is WP-K2's local-selection primitive (contract `WithinSphere`,
    /// allegedly present since v1; it had no DSL surface). Centre coordinates and the radius are
    /// **length** literals (mm by default, `cm`/`m`/`in` converted) — a degree/mass/stress literal or
    /// a non-finite value is a compile error, and so is a zero/negative radius: such a ball selects
    /// nothing, so accepting it would make a model silently fillet/shell nothing.
    fn parse_within_sphere_args(&mut self) -> Result<([f64; 3], f64), CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LParen, "(")?;
        let mut center: Option<[f64; 3]> = None;
        let mut radius_mm: Option<f64> = None;
        let mut positional = 0usize;
        while self.peek().kind != TokenKind::RParen && self.peek().kind != TokenKind::Eof {
            let is_named = matches!(self.peek().kind, TokenKind::Ident(_))
                && self.tokens.get(self.pos + 1).is_some_and(|t| t.kind == TokenKind::Eq);
            let name = if is_named {
                let name = self.expect_ident(None)?;
                self.expect_kind(&TokenKind::Eq, "=")?;
                name.lexeme
            } else {
                let name = match positional {
                    0 => "center".to_string(),
                    1 => "radius".to_string(),
                    _ => {
                        return Err(self.diag(
                            "within_sphere takes at most two arguments (center, radius)",
                            "Write `within_sphere([x, y, z], radius)`.",
                        ))
                    }
                };
                positional += 1;
                name
            };
            match name.as_str() {
                "center" => center = Some(self.parse_selector_point("within_sphere: center")?),
                "radius" => radius_mm = Some(self.parse_selector_length("within_sphere: radius")?),
                other => {
                    return Err(self.diag(
                        &format!("Unknown within_sphere argument '{other}'"),
                        "Write `within_sphere(center = [x, y, z], radius = r)`.",
                    ))
                }
            }
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RParen, ")")?;
        let center = center.ok_or_else(|| {
            self.diag(
                "within_sphere is missing its center",
                "Write `within_sphere([x, y, z], radius)`.",
            )
        })?;
        let radius_mm = radius_mm.ok_or_else(|| {
            self.diag(
                "within_sphere is missing its radius",
                "Write `within_sphere([x, y, z], radius)`.",
            )
        })?;
        if !center.iter().all(|component| component.is_finite()) {
            return Err(self.diag(
                &format!("within_sphere: center must be finite, got {center:?}"),
                "Give a finite [x, y, z] centre in mm.",
            ));
        }
        if !radius_mm.is_finite() || radius_mm <= 0.0 {
            return Err(self.diag(
                &format!("within_sphere: radius must be a finite positive length, got {radius_mm}"),
                "A zero/negative radius selects nothing, which would silently turn the feature into \
                 a no-op; use a positive length such as `25mm`.",
            ));
        }
        Ok((center, radius_mm))
    }

    /// `within_box([min_x, min_y, min_z], [max_x, max_y, max_z])` or
    /// `within_box(min = [...], max = [...])` (Lead D-025, contract v3.3).
    ///
    /// Semantics frozen by the contract appendix D7.8: the selection box is axis-aligned and closed
    /// (`min[i] <= point[i] <= max[i]`, inclusive), matched against the element's representative
    /// point. All six bounds are length literals; `min > max` on any axis or a non-finite bound is a
    /// compile error, because an inverted box can never match and would silently turn the local
    /// fillet/shell into a no-op. `min == max` stays legal (a degenerate point/plane box).
    fn parse_within_box_args(&mut self) -> Result<([f64; 3], [f64; 3]), CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LParen, "(")?;
        let mut min: Option<[f64; 3]> = None;
        let mut max: Option<[f64; 3]> = None;
        let mut positional = 0usize;
        while self.peek().kind != TokenKind::RParen && self.peek().kind != TokenKind::Eof {
            let is_named = matches!(self.peek().kind, TokenKind::Ident(_))
                && self.tokens.get(self.pos + 1).is_some_and(|t| t.kind == TokenKind::Eq);
            let name = if is_named {
                let name = self.expect_ident(None)?;
                self.expect_kind(&TokenKind::Eq, "=")?;
                name.lexeme
            } else {
                let name = match positional {
                    0 => "min".to_string(),
                    1 => "max".to_string(),
                    _ => {
                        return Err(self.diag(
                            "within_box takes at most two arguments (min, max)",
                            "Write `within_box([min_x, min_y, min_z], [max_x, max_y, max_z])`.",
                        ))
                    }
                };
                positional += 1;
                name
            };
            match name.as_str() {
                "min" => min = Some(self.parse_selector_point("within_box: min")?),
                "max" => max = Some(self.parse_selector_point("within_box: max")?),
                other => {
                    return Err(self.diag(
                        &format!("Unknown within_box argument '{other}'"),
                        "Write `within_box(min = [x, y, z], max = [x, y, z])`.",
                    ))
                }
            }
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RParen, ")")?;
        let min = min.ok_or_else(|| {
            self.diag(
                "within_box is missing its min corner",
                "Write `within_box([min_x, min_y, min_z], [max_x, max_y, max_z])`.",
            )
        })?;
        let max = max.ok_or_else(|| {
            self.diag(
                "within_box is missing its max corner",
                "Write `within_box([min_x, min_y, min_z], [max_x, max_y, max_z])`.",
            )
        })?;
        if !min.iter().chain(max.iter()).all(|component| component.is_finite()) {
            return Err(self.diag(
                &format!("within_box: bounds must be finite, got min={min:?} max={max:?}"),
                "Give finite min/max corners in mm.",
            ));
        }
        for axis in 0..3 {
            if min[axis] > max[axis] {
                return Err(self.diag(
                    &format!(
                        "within_box: min must be <= max on every axis, got min={min:?} max={max:?} \
                         (axis {axis}: {} > {}); an inverted box selects nothing, so accepting it \
                         would silently turn the feature into a no-op",
                        min[axis], max[axis]
                    ),
                    "Swap the corners (or use a degenerate min == max for a point/plane box).",
                ));
            }
        }
        Ok((min, max))
    }

    /// Parses one `[x, y, z]` point whose components are length literals (mm after conversion).
    fn parse_selector_point(&mut self, what: &str) -> Result<[f64; 3], CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LBracket, "[")?;
        let mut point = [0.0; 3];
        for (index, slot) in point.iter_mut().enumerate() {
            *slot = self.parse_selector_length(&format!("{what}[{index}]"))?;
            if index < 2 {
                self.expect_kind(&TokenKind::Comma, ",")?;
            }
        }
        self.expect_kind(&TokenKind::RBracket, "]")?;
        Ok(point)
    }

    /// Parses one signed **length** literal (mm, `cm`, `m`, `in`, or a dimensionless number read as
    /// mm, exactly like the evaluator reads scalar literals). Any other physical unit is a compile
    /// error rather than a silent unit mix.
    fn parse_selector_length(&mut self, what: &str) -> Result<f64, CompilerDiagnostic> {
        let sign = if self.peek().kind == TokenKind::Minus {
            self.advance();
            -1.0
        } else if self.peek().kind == TokenKind::Plus {
            self.advance();
            1.0
        } else {
            1.0
        };
        let token = self.peek().clone();
        let (value, unit) = match token.kind {
            TokenKind::Number { value, unit } => (value, unit),
            _ => {
                return Err(self.diag(
                    &format!("{what} expects a length literal"),
                    "Write e.g. `60mm` (plain numbers are read as millimetres).",
                ))
            }
        };
        self.advance();
        let quantity = Quantity::from_contract_unit(value, unit);
        if quantity.dim != Dimension::LENGTH && quantity.dim != Dimension::SCALAR {
            return Err(self.diag(
                &format!(
                    "{what} must be a length (mm/cm/m/in or a dimensionless number read as mm), \
                     found a literal with unit {:?}",
                    unit
                ),
                "Write e.g. `60mm`.",
            ));
        }
        Ok(sign * quantity.value)
    }
}

/// WP-20.2: how many **entity** references each sketch constraint takes before its optional numeric
/// argument (`distance(p0, p1, 30mm)` = 2 entities + 1 scalar). An unknown keyword is `None`, which
/// makes the block parser reject it by name instead of swallowing a typo.
///
/// The list is the union of the constraints the DSL documents and the `aether-math`
/// `PlanarSketchSolver` implements (WP-20.1 added the second half), so the DSL surface and the solver
/// cannot drift apart silently.
pub fn sketch_constraint_entity_arity(kind: &str) -> Option<usize> {
    Some(match kind {
        "horizontal" | "vertical" | "fix_x" | "fix_y" => 1,
        "parallel" | "perpendicular" | "coincident" | "tangent" | "distance" | "dist_line" | "angle"
        | "equal_length" | "equal_radius" | "concentric" | "midpoint" | "point_on_circle" | "point_on_line"
        | "tangent_arc_line" | "tangent_arc_arc" => 2,
        "symmetric" => 3,
        _ => return None,
    })
}

/// Sketch entity keywords that may appear **without** geometry (`sketch s { line, arc }`), i.e. a
/// declaration of which entity kinds a sketch is planned to use.
const SKETCH_ENTITY_KINDS: [&str; 4] = ["point", "line", "circle", "arc"];

/// The physical unit a sketch constraint's numeric argument was written in.
fn sketch_scalar_unit(expr: &Expr) -> PhysicalUnit {
    match expr {
        Expr::Number { unit, .. } => *unit,
        Expr::UnaryNeg(inner, _) => sketch_scalar_unit(inner),
        Expr::Binary { left, .. } => sketch_scalar_unit(left),
        _ => PhysicalUnit::Dimensionless,
    }
}

/// Normalise a sketch constraint's numeric literal exactly like the evaluator reads scalars: an
/// angle stays in degrees (the solver's `angle_deg`), every length unit becomes millimetres, and a
/// dimensionless number is read as millimetres. The sign is preserved — the audited loss was a
/// dropped `-` in `distance(p0, p1, -30.0)`.
pub fn normalise_sketch_scalar(value: f64, unit: PhysicalUnit) -> f64 {
    if unit == PhysicalUnit::Degree {
        value
    } else {
        Quantity::from_contract_unit(value, unit).value
    }
}

/// WP-20.3: which declarations of an imported module this `import` cannot carry, by class and name.
///
/// `fn` macros and scalar `let` bindings are mergeable because their *text* never has to leave the
/// imported file (a macro is expanded at the call site and every span it produces is re-pointed at
/// that call site; a scalar is a value). Anything that owns source text in the imported file —
/// sketches, surfaces, feature pipelines, `@param` envelopes, PMI tags, assembly parts/mates — would
/// leave spans pointing into a file this module cannot address, so it is refused loudly instead of
/// being dropped in silence.
fn unsupported_import_declarations(imported: &ModuleAst) -> Vec<String> {
    let mut lost = Vec::new();
    if !imported.params.is_empty() {
        lost.push(format!(
            "{} @param declaration(s) ({})",
            imported.params.len(),
            imported
                .params
                .iter()
                .map(|p| p.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !imported.sketches.is_empty() {
        lost.push(format!(
            "{} sketch block(s) ({})",
            imported.sketches.len(),
            imported
                .sketches
                .iter()
                .map(|s| s.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !imported.surfaces.is_empty() {
        lost.push(format!(
            "{} surface block(s) ({})",
            imported.surfaces.len(),
            imported
                .surfaces
                .iter()
                .map(|s| s.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !imported.features.is_empty() {
        lost.push(format!(
            "{} feature pipeline(s) ({})",
            imported.features.len(),
            imported
                .features
                .iter()
                .map(|f| f.var_name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !imported.pmi_tags.is_empty() {
        lost.push(format!("{} PMI annotation(s)", imported.pmi_tags.len()));
    }
    if !imported.parts.is_empty() || !imported.mates.is_empty() {
        lost.push(format!(
            "{} assembly declaration(s) ({} part(s), {} mate(s))",
            imported.parts.len() + imported.mates.len(),
            imported.parts.len(),
            imported.mates.len()
        ));
    }
    lost
}

fn merge_span(a: SourceSpanContract, b: SourceSpanContract) -> SourceSpanContract {
    SourceSpanContract {
        start_byte: a.start_byte,
        end_byte: b.end_byte,
        start_line: a.start_line,
        start_col: a.start_col,
        end_line: b.end_line,
        end_col: b.end_col,
    }
}

// ---------------------------------------------------------------------------
// WP-20.3: expression / pipeline rewriting used by `fn` macro expansion and `for` unrolling
// ---------------------------------------------------------------------------

/// Replace every `Ident(name)` whose name is a key of `map` with the mapped expression.
///
/// This is the whole substitution engine: a `fn` parameter becomes the call-site argument, and a
/// `for` variable becomes its iteration literal. It deliberately does **not** touch `String` or
/// `Selector` nodes — a name inside a quoted string is text, not a binding.
fn map_idents(expr: &Expr, map: &HashMap<String, Expr>) -> Expr {
    match expr {
        Expr::Ident(name, span) => match map.get(name) {
            Some(replacement) => replacement.clone(),
            None => Expr::Ident(name.clone(), *span),
        },
        Expr::Number { .. } | Expr::String(..) | Expr::Selector(..) => expr.clone(),
        Expr::VecLit(items, span) => Expr::VecLit(items.iter().map(|item| map_idents(item, map)).collect(), *span),
        Expr::UnaryNeg(inner, span) => Expr::UnaryNeg(Box::new(map_idents(inner, map)), *span),
        Expr::Binary { op, left, right, span } => Expr::Binary {
            op: *op,
            left: Box::new(map_idents(left, map)),
            right: Box::new(map_idents(right, map)),
            span: *span,
        },
        Expr::Call { name, args, span } => Expr::Call {
            name: name.clone(),
            args: args.iter().map(|arg| map_idents(arg, map)).collect(),
            span: *span,
        },
    }
}

/// Give every node of an expanded expression the call site's span.
///
/// A macro body lives in the `.aether` file that *declares* the macro, so its spans address another
/// file's bytes. Re-pointing them at the call site means a diagnostic (or a buggy caller) can never
/// splice text into the wrong file.
fn respan_expr(expr: &Expr, span: SourceSpanContract) -> Expr {
    match expr {
        Expr::Number { value, unit, .. } => Expr::Number {
            value: *value,
            unit: *unit,
            span,
        },
        Expr::String(text, _) => Expr::String(text.clone(), span),
        Expr::Ident(name, _) => Expr::Ident(name.clone(), span),
        Expr::VecLit(items, _) => Expr::VecLit(items.iter().map(|item| respan_expr(item, span)).collect(), span),
        Expr::Selector(sel, _) => Expr::Selector(sel.clone(), span),
        Expr::UnaryNeg(inner, _) => Expr::UnaryNeg(Box::new(respan_expr(inner, span)), span),
        Expr::Binary { op, left, right, .. } => Expr::Binary {
            op: *op,
            left: Box::new(respan_expr(left, span)),
            right: Box::new(respan_expr(right, span)),
            span,
        },
        Expr::Call { name, args, .. } => Expr::Call {
            name: name.clone(),
            args: args.iter().map(|arg| respan_expr(arg, span)).collect(),
            span,
        },
    }
}

/// Apply an identifier substitution to every argument of every step of a pipeline.
fn map_pipeline_idents(pipeline: &mut FeaturePipeline, map: &HashMap<String, Expr>) {
    for step in &mut pipeline.steps {
        for arg in &mut step.args {
            arg.value = map_idents(&arg.value, map);
        }
    }
}
