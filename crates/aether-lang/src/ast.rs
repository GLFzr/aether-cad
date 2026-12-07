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
    /// WP-D2 / M01: top-level `part(...)` declarations of an assembly module.
    ///
    /// An empty list keeps every single-part model bit-for-bit unchanged (the assembly layer is
    /// only entered when a model actually declares assemblies).
    #[serde(default)]
    pub parts: Vec<PartDecl>,
    /// WP-D2 / M01: top-level `mate(...)` declarations of an assembly module.
    #[serde(default)]
    pub mates: Vec<MateDecl>,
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
    /// WP-I2 / M09: upper **signed** deviation of the tolerance band, in the parameter's declared
    /// unit (like `min` / `max` / `default_value`). `None` = the parameter carries no tolerance,
    /// which is the common nominal-only case and must never become a zero-width PMI band.
    #[serde(default)]
    pub tolerance_upper: Option<f64>,
    /// WP-I2 / M09: lower **signed** deviation (`<= 0`) in the parameter's declared unit.
    #[serde(default)]
    pub tolerance_lower: Option<f64>,
    /// WP-I2 / M09: unit the tolerance literal was written in (`+-0.02mm` => mm). A unit-less
    /// tolerance literal (`+-0.02`) records `Dimensionless` and is read in the parameter's own
    /// unit; a unit whose physical dimension differs from the parameter's is refused by
    /// [`crate::tolerance::ToleranceModel::from_module`].
    #[serde(default)]
    pub tolerance_unit: Option<PhysicalUnit>,
    /// WP-I2 / M09: `true` when the band came from explicit `upper_tol` / `lower_tol` arguments
    /// (unilateral / size-code style) instead of a symmetric `+-` literal. Recorded so the model
    /// snapshot can distinguish the two declaration forms.
    #[serde(default)]
    pub tolerance_declared_by_explicit: bool,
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

// ============================================================================
// WP-D2 / M01: assembly entry subset — `part(...)` and `mate(...)`
// ============================================================================

/// Where one assembly part's geometry comes from (`part(name, file_or_inline)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartSourceDecl {
    /// `part("NAME", solid = <let name>)` (or the positional form `part("NAME", <let name>)`):
    /// the part is the solid a `let` pipeline in this module emitted.
    Inline { solid: String },
    /// `part("NAME", file = "<path>")` (or the positional form `part("NAME", "<path>")`): the
    /// part is imported from a STEP file at build time.
    File { path: String },
}

/// One `part(...)` declaration of an assembly module.
///
/// The first positional argument is the part/instance name; the geometry source is exactly one of
/// [`PartSourceDecl`]. The remaining named arguments (`part_number`, `material`, `density`, `at`)
/// are kept as expressions so they can reference `@param` values and are evaluated by the assembly
/// layer (`aether-assembly`), which keeps this crate free of assembly/BOM policy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartDecl {
    pub name: String,
    pub source: PartSourceDecl,
    pub args: Vec<NamedArg>,
    pub span: SourceSpanContract,
}

/// The four mate constraint types of the WP-D2 entry subset.
///
/// This is deliberately a *subset* of the assembly model's constraints: no DOF solver is part of
/// the work package (WP-I3 owns that), so the DSL only exposes the constraints that can be
/// measured and reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MateKindDecl {
    /// Two points coincide (point-on-point).
    Coincident,
    /// Two planar faces are kept at a signed distance along the first face's normal.
    Offset,
    /// The angle between two planar-face normals is driven to `angle` degrees.
    Angle,
    /// Two axes stay parallel.
    Parallel,
}

impl MateKindDecl {
    /// The canonical lower-case keyword used in the DSL and in reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Coincident => "coincident",
            Self::Offset => "offset",
            Self::Angle => "angle",
            Self::Parallel => "parallel",
        }
    }

    /// Parse a DSL mate-type keyword (case-insensitive). `None` for an unsupported type.
    pub fn parse(keyword: &str) -> Option<Self> {
        match keyword.trim().to_ascii_lowercase().as_str() {
            "coincident" => Some(Self::Coincident),
            "offset" => Some(Self::Offset),
            "angle" => Some(Self::Angle),
            "parallel" => Some(Self::Parallel),
            _ => None,
        }
    }

    /// Every keyword this subset accepts, in the order error messages should list them.
    pub const ALL: [Self; 4] = [Self::Coincident, Self::Offset, Self::Angle, Self::Parallel];
}

/// One `mate("A", "B", type = "...", ...)` declaration of an assembly module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateDecl {
    pub part_a: String,
    pub part_b: String,
    pub kind: MateKindDecl,
    pub args: Vec<NamedArg>,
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
