use aether_contracts::{
    ParamMutabilityKind, PhysicalUnit, SemanticSelectorContract, SourceSpanContract, UiParameterContract,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleAst {
    pub params: Vec<ParamDecl>,
    pub sketches: Vec<SketchDecl>,
    pub surfaces: Vec<SurfaceDecl>,
    pub features: Vec<FeaturePipeline>,
    pub pmi_tags: Vec<PmiAnnotationDecl>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamDecl {
    pub name: String,
    pub group: String,
    pub min: f64,
    pub max: f64,
    /// S08: `true` when the bound comes from an explicit `@param(..., min = ...)`.
    /// Synthetic defaults (from a bare `param x = ...`) are UI hints only and are not
    /// enforced as hard bounds.
    #[serde(default)]
    pub min_declared: bool,
    /// S08: `true` when the bound comes from an explicit `@param(..., max = ...)`.
    #[serde(default)]
    pub max_declared: bool,
    pub step: f64,
    pub default_value: f64,
    pub unit: PhysicalUnit,
    pub tolerance_upper: Option<f64>,
    pub tolerance_lower: Option<f64>,
    pub literal_span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SketchItemAst {
    Point {
        name: String,
        x: f64,
        y: f64,
        fixed: bool,
    },
    Line {
        name: String,
        p1: String,
        p2: String,
    },
    Circle {
        name: String,
        center: String,
        radius: f64,
        fixed_radius: bool,
    },
    Constraint {
        kind: String,
        args: Vec<String>,
        scalar: Option<f64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchDecl {
    pub name: String,
    pub entities: Vec<String>,
    pub items: Vec<SketchItemAst>,
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceDecl {
    pub name: String,
    pub kind: String,
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PmiAnnotationDecl {
    pub kind: String,
    pub args: Vec<NamedArg>,
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeaturePipeline {
    pub var_name: String,
    pub steps: Vec<PipelineCall>,
    pub semi_span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineCall {
    pub op_name: String,
    pub args: Vec<NamedArg>,
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedArg {
    pub name: String,
    pub value: Expr,
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Expr {
    Number {
        value: f64,
        unit: PhysicalUnit,
        span: SourceSpanContract,
    },
    String(String, SourceSpanContract),
    Ident(String, SourceSpanContract),
    VecLit(Vec<Expr>, SourceSpanContract),
    Selector(SemanticSelectorContract, SourceSpanContract),
    UnaryNeg(Box<Expr>, SourceSpanContract),
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: SourceSpanContract,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl Expr {
    pub fn span(&self) -> SourceSpanContract {
        match self {
            Self::Number { span, .. }
            | Self::String(_, span)
            | Self::Ident(_, span)
            | Self::VecLit(_, span)
            | Self::Selector(_, span)
            | Self::UnaryNeg(_, span)
            | Self::Binary { span, .. } => *span,
        }
    }

    pub fn mutability_kind(&self) -> ParamMutabilityKind {
        match self {
            Self::Number { .. } => ParamMutabilityKind::DirectLiteral,
            Self::UnaryNeg(inner, _) if matches!(**inner, Self::Number { .. }) => ParamMutabilityKind::DirectLiteral,
            Self::Ident(_, _) => ParamMutabilityKind::SingleParamRef,
            _ => ParamMutabilityKind::CompoundExpression,
        }
    }
}

impl ModuleAst {
    pub fn to_ui_parameters(&self) -> Vec<UiParameterContract> {
        self.params
            .iter()
            .map(|p| UiParameterContract {
                name: p.name.clone(),
                group: p.group.clone(),
                label: p.name.clone(),
                value: p.default_value,
                min: p.min,
                max: p.max,
                step: p.step,
                unit: p.unit,
                tolerance_upper: p.tolerance_upper,
                tolerance_lower: p.tolerance_lower,
                literal_span: p.literal_span,
                mutability_kind: ParamMutabilityKind::SingleParamRef,
            })
            .collect()
    }
}
