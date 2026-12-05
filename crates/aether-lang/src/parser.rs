use aether_contracts::{
    EdgeConvexityTag, SemanticPredicateContract, SemanticSelectorContract, SourceSpanContract, SurfaceTypeTag,
    TopologyDomain,
};
use serde::{Deserialize, Serialize};

use crate::ast::{
    BinaryOp, Expr, FeaturePipeline, ModuleAst, NamedArg, ParamDecl, PipelineCall, PmiAnnotationDecl, SketchDecl,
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
}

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
                        let mut tol_up = None;
                        let mut tol_lo = None;
                        if let TokenKind::Tolerance { value, .. } = self.peek().kind {
                            self.advance();
                            tol_up = Some(value);
                            tol_lo = Some(-value);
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
                                _ => {}
                            }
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
                        tolerance_upper: None,
                        tolerance_lower: None,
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
                _ => {
                    let t = self.peek().clone();
                    return Err(self.diag(
                        &format!("Unexpected top-level token '{}'", t.lexeme),
                        "Expected @param, param, sketch, surface, or let statement.",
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
                    angle_tol_deg: 5.0,
                    bidirectional: false,
                })
            }
            "parallel" => {
                self.expect_kind(&TokenKind::LParen, "(")?;
                let axis = self.parse_axis_vec()?;
                self.expect_kind(&TokenKind::RParen, ")")?;
                Ok(SemanticPredicateContract::EdgeParallel {
                    axis,
                    angle_tol_deg: 5.0,
                })
            }
            "axis_max" => {
                self.expect_kind(&TokenKind::LParen, "(")?;
                let axis = self.parse_axis_vec()?;
                self.expect_kind(&TokenKind::RParen, ")")?;
                Ok(SemanticPredicateContract::AxisExtreme { axis, top_k: 4 })
            }
            "axis_min" => {
                self.expect_kind(&TokenKind::LParen, "(")?;
                let axis = self.parse_axis_vec()?;
                self.expect_kind(&TokenKind::RParen, ")")?;
                Ok(SemanticPredicateContract::AxisExtreme {
                    axis: [-axis[0], -axis[1], -axis[2]],
                    top_k: 4,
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
                "Use convex, concave, normal ~ +Z, from_feature(...), adjacent_to(...), axis_max(+Z).",
            )),
        }
    }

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
                return Ok(v);
            }
        }
        let ax = self.expect_ident(None)?;
        match ax.lexeme.as_str() {
            "X" | "x" => Ok([sign, 0.0, 0.0]),
            "Y" | "y" => Ok([0.0, sign, 0.0]),
            "Z" | "z" => Ok([0.0, 0.0, sign]),
            _ => Ok([0.0, 0.0, sign]),
        }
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
