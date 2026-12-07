use aether_contracts::{
    EdgeConvexityTag, PhysicalUnit, SemanticPredicateContract, SemanticSelectorContract, SourceSpanContract,
    SurfaceTypeTag, TopologyDomain,
};
use aether_math::units::{Dimension, Quantity};
use serde::{Deserialize, Serialize};

use crate::ast::{
    BinaryOp, Expr, FeaturePipeline, MateDecl, MateKindDecl, ModuleAst, NamedArg, ParamDecl, PartDecl, PartSourceDecl,
    PipelineCall, PmiAnnotationDecl, SketchDecl, SketchItemAst, SurfaceDecl,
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

pub fn parse_aether_module(src: &str) -> Result<ModuleAst, CompilerDiagnostic> {
    let tokens = tokenize(src).map_err(|msg| CompilerDiagnostic {
        message: msg,
        line: 1,
        col: 1,
        snippet: src.lines().next().unwrap_or("").to_string(),
        suggestion: "Check lexical tokens and physical unit suffixes (mm, deg, MPa).".into(),
    })?;

    let mut p = Parser { src, tokens, pos: 0 };
    p.parse_module()
}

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
        let mut params = Vec::new();
        let mut sketches = Vec::new();
        let mut surfaces = Vec::new();
        let mut features = Vec::new();
        let mut pmi_tags = Vec::new();
        let mut parts = Vec::new();
        let mut mates = Vec::new();

        while self.peek().kind != TokenKind::Eof {
            match &self.peek().kind {
                TokenKind::At => {
                    self.advance();
                    let attr = self.expect_ident(None)?;
                    let mut args = Vec::new();
                    if self.peek().kind == TokenKind::LParen {
                        args = self.parse_arg_list()?;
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
                                "group" => {
                                    if let Expr::String(ref s, _) = a.value {
                                        group = s.clone();
                                    }
                                }
                                "min" => {
                                    if let Expr::Number { value, .. } = a.value {
                                        min = value;
                                        min_declared = true;
                                    }
                                }
                                "max" => {
                                    if let Expr::Number { value, .. } = a.value {
                                        max = value;
                                        max_declared = true;
                                    }
                                }
                                "step" => {
                                    if let Expr::Number { value, .. } = a.value {
                                        step = value;
                                    }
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
                                _ => {}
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
                        params.push(ParamDecl {
                            name: pname.lexeme,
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
                    } else {
                        pmi_tags.push(PmiAnnotationDecl {
                            kind: attr.lexeme,
                            args,
                            span: attr.span,
                        });
                        if self.peek().kind == TokenKind::Semi {
                            self.advance();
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
                    params.push(ParamDecl {
                        name: pname.lexeme,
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
                }
                TokenKind::Ident(kw) if kw == "sketch" => {
                    let start = self.advance();
                    let sname = self.expect_ident(None)?;
                    let (entities, items) = self.parse_sketch_block()?;
                    sketches.push(SketchDecl {
                        name: sname.lexeme,
                        entities,
                        items,
                        span: start.span,
                    });
                }
                TokenKind::Ident(kw) if kw == "surface" => {
                    let start = self.advance();
                    let sname = self.expect_ident(None)?;
                    let _ = self.skip_brace_block()?;
                    surfaces.push(SurfaceDecl {
                        name: sname.lexeme,
                        kind: "G3Nurbs".into(),
                        span: start.span,
                    });
                }
                TokenKind::Ident(kw) if kw == "let" => {
                    self.advance();
                    let var = self.expect_ident(None)?;
                    self.expect_kind(&TokenKind::Eq, "=")?;
                    let mut steps = Vec::new();
                    steps.push(self.parse_pipeline_call()?);
                    while self.peek().kind == TokenKind::Pipe {
                        self.advance();
                        steps.push(self.parse_pipeline_call()?);
                    }
                    let semi = self.expect_kind(&TokenKind::Semi, ";")?;
                    features.push(FeaturePipeline {
                        var_name: var.lexeme,
                        steps,
                        semi_span: semi.span,
                    });
                }
                // WP-D2 / M01: assembly entry subset. `part(...)` / `mate(...)` are top-level
                // declarations like `let`, so an assembly module is still one ordered module and
                // the existing feature evaluation is unchanged.
                TokenKind::Ident(kw) if kw == "part" => {
                    let start = self.advance();
                    parts.push(self.parse_part_decl(start.span)?);
                }
                TokenKind::Ident(kw) if kw == "mate" => {
                    let start = self.advance();
                    mates.push(self.parse_mate_decl(start.span)?);
                }
                _ => {
                    let t = self.peek().clone();
                    return Err(self.diag(
                        &format!("Unexpected top-level token '{}'", t.lexeme),
                        "Expected @param, param, sketch, surface, let, part, or mate statement.",
                    ));
                }
            }
        }

        Ok(ModuleAst {
            params,
            sketches,
            surfaces,
            features,
            pmi_tags,
            parts,
            mates,
        })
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

    fn parse_sketch_block(&mut self) -> Result<(Vec<String>, Vec<SketchItemAst>), CompilerDiagnostic> {
        self.expect_kind(&TokenKind::LBrace, "{")?;
        let mut entities = Vec::new();
        let mut items = Vec::new();
        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            if let TokenKind::Ident(kw) = self.peek().kind.clone() {
                match kw.as_str() {
                    "point" => {
                        self.advance();
                        let pname = self.expect_ident(None)?.lexeme;
                        self.expect_kind(&TokenKind::Eq, "=")?;
                        self.expect_kind(&TokenKind::LBracket, "[")?;
                        let x = self.parse_signed_number()?;
                        self.expect_kind(&TokenKind::Comma, ",")?;
                        let y = self.parse_signed_number()?;
                        self.expect_kind(&TokenKind::RBracket, "]")?;
                        let mut fixed = false;
                        if let TokenKind::Ident(ref fkw) = self.peek().kind {
                            if fkw == "fixed" {
                                fixed = true;
                                self.advance();
                            }
                        }
                        if self.peek().kind == TokenKind::Semi {
                            self.advance();
                        }
                        entities.push(pname.clone());
                        items.push(SketchItemAst::Point {
                            name: pname,
                            x,
                            y,
                            fixed,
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
                        if self.peek().kind == TokenKind::Semi {
                            self.advance();
                        }
                        entities.push(lname.clone());
                        items.push(SketchItemAst::Line { name: lname, p1, p2 });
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
                        let radius = self.parse_signed_number()?;
                        self.expect_kind(&TokenKind::RParen, ")")?;
                        let mut fixed_radius = false;
                        if let TokenKind::Ident(ref fkw) = self.peek().kind {
                            if fkw == "fixed" {
                                fixed_radius = true;
                                self.advance();
                            }
                        }
                        if self.peek().kind == TokenKind::Semi {
                            self.advance();
                        }
                        entities.push(cname.clone());
                        items.push(SketchItemAst::Circle {
                            name: cname,
                            center,
                            radius,
                            fixed_radius,
                        });
                    }
                    "horizontal" | "vertical" | "parallel" | "perpendicular" | "distance" | "coincident"
                    | "tangent" | "symmetric" | "dist_line"
                        if self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| t.kind == TokenKind::LParen) =>
                    {
                        let ckind = self.advance().lexeme;
                        self.expect_kind(&TokenKind::LParen, "(")?;
                        let mut cargs = Vec::new();
                        let mut scalar = None;
                        while self.peek().kind != TokenKind::RParen && self.peek().kind != TokenKind::Eof {
                            match self.peek().kind.clone() {
                                TokenKind::Ident(id) => {
                                    cargs.push(id);
                                    self.advance();
                                }
                                TokenKind::Number { value, .. } => {
                                    scalar = Some(value);
                                    self.advance();
                                }
                                TokenKind::Comma => {
                                    self.advance();
                                }
                                _ => {
                                    self.advance();
                                }
                            }
                        }
                        self.expect_kind(&TokenKind::RParen, ")")?;
                        if self.peek().kind == TokenKind::Semi {
                            self.advance();
                        }
                        items.push(SketchItemAst::Constraint {
                            kind: ckind,
                            args: cargs,
                            scalar,
                        });
                    }
                    other => {
                        entities.push(other.to_string());
                        self.advance();
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                        }
                    }
                }
            } else {
                self.advance();
            }
        }
        self.expect_kind(&TokenKind::RBrace, "}")?;
        Ok((entities, items))
    }

    fn parse_signed_number(&mut self) -> Result<f64, CompilerDiagnostic> {
        let sign = if self.peek().kind == TokenKind::Minus {
            self.advance();
            -1.0
        } else {
            1.0
        };
        match self.advance().kind {
            TokenKind::Number { value, .. } => Ok(sign * value),
            _ => Err(self.diag("Expected numeric coordinate", "Provide e.g. `10.0mm`")),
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
