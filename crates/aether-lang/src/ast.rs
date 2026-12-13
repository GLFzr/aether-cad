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
    /// WP-20.3: scalar `let` bindings (`let half = side * 0.5 + 2.0mm;`), in declaration order.
    ///
    /// They are **not** folded at parse time: the evaluator appends them to the scalar environment
    /// after `@param` (and after any design-table override), so a binding that reads an overridden
    /// parameter really follows the override instead of the declared default.
    #[serde(default)]
    pub scalars: Vec<ScalarBinding>,
    /// WP-20.3: `fn` feature macros, in declaration order (imported ones first).
    #[serde(default)]
    pub macros: Vec<FeatureMacroDecl>,
    /// WP-20.3: `import "<path>";` declarations, with the path that was actually resolved.
    #[serde(default)]
    pub imports: Vec<ImportDecl>,
}

/// WP-20.3: one scalar `let` binding — `let half = side * 0.5 + 2.0mm;`.
///
/// The value is kept as an expression so it is evaluated against the *evaluation-time* parameter
/// environment. A binding whose value folds with literals alone is additionally usable as an
/// `if` condition / `for` bound, which is the only place the parser needs a compile-time value.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScalarBinding {
    pub name: String,
    pub value: Expr,
    /// The whole `let … ;` statement.
    pub span: SourceSpanContract,
}

/// WP-20.3: one parameter of a `fn` feature macro. `default == None` means the argument is
/// required at every call site.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroParam {
    pub name: String,
    pub default: Option<Expr>,
}

/// WP-20.3: `fn pad(len = 20.0mm, wid = 10.0mm, d = 4.0mm) = extrude(…) |> fillet(…);`
///
/// A feature macro is expanded at **parse** time: a `let p = pad(len = 30.0mm);` statement becomes
/// the macro's pipeline steps with the parameters substituted, marked
/// [`PipelineCall::macro_origin`]. Because the expansion has no source text of its own, the lossless
/// rewriter refuses to edit an expanded step and points at the call site instead.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureMacroDecl {
    pub name: String,
    pub params: Vec<MacroParam>,
    pub body: Vec<PipelineCall>,
    /// The whole `fn … ;` statement.
    pub span: SourceSpanContract,
}

/// WP-20.3: `import "lib/pocket.aether";`.
///
/// Only the imported module's **macros** and **scalar bindings** are merged: those carry no source
/// text in the importing file, which is what keeps the lossless rewriter sound (a sketch or feature
/// imported from another file would have spans pointing into a different file).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportDecl {
    /// The path exactly as written in the source.
    pub path: String,
    /// The path that was actually read (absolute, or resolved against the importing file's
    /// directory / the working directory when no source path is known).
    pub resolved: String,
    pub span: SourceSpanContract,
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

/// One entity of a `sketch <name> { … }` block (WP-20.2).
///
/// Every variant carries the [`SourceSpanContract`] of its **own source statement** (from the
/// leading keyword to the closing `;`), so a lossless rewriter can splice a single entity without
/// re-printing the whole block (WP-20.3 consumes this).
///
/// Coordinates / radii / angles hold the parsed **expression**, not a plain `f64`: a sketch is part
/// of the parametric model, so `point p = [width, height];` must be driven by `@param` values and
/// evaluated against the module environment (`WP-20.2` action 3: "pass `env` into sketch
/// evaluation"). The physical unit lives in the expression's own `Number` node, so `1in` no longer
/// silently becomes `1.0` mm.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SketchItemAst {
    Point {
        name: String,
        x: Expr,
        y: Expr,
        fixed: bool,
        span: SourceSpanContract,
    },
    Line {
        name: String,
        p1: String,
        p2: String,
        span: SourceSpanContract,
    },
    Circle {
        name: String,
        center: String,
        radius: Expr,
        fixed_radius: bool,
        span: SourceSpanContract,
    },
    /// `arc a(center, 10.0mm, 0.0deg, 180.0deg) fixed;` — a circular arc in the sketch plane.
    ///
    /// The angles are measured counter-clockwise from the sketch's +X axis, exactly like
    /// `aether_math::sketch_solver::Arc2D`. A 360° sweep (or two complementary half sweeps) is a
    /// full circle and is extruded as an exact cylinder/annulus wall.
    Arc {
        name: String,
        center: String,
        radius: Expr,
        start_angle_deg: Expr,
        end_angle_deg: Expr,
        fixed_radius: bool,
        span: SourceSpanContract,
    },
    Constraint {
        kind: String,
        args: Vec<String>,
        /// The numeric argument of the constraint (`distance(a, b, 30.0mm)`), already normalised by
        /// the parser to **millimetres** for length constraints and to **degrees** for angular
        /// ones. `None` = the constraint carries no *constant* numeric argument (it is either
        /// absent or a parameter expression — see `scalar_expr`).
        scalar: Option<f64>,
        /// The unit the `scalar` was written in (provenance; `Dimensionless` when the literal had
        /// none). The value in `scalar` is always the normalised one.
        scalar_unit: PhysicalUnit,
        /// WP-20.2: the numeric argument as written, so a parametric constraint
        /// (`distance(p0, p1, pitch)`) is evaluated against the module environment instead of
        /// being dropped (the audited silent loss: a non-literal value left `scalar = None`).
        #[serde(default)]
        scalar_expr: Option<Expr>,
        span: SourceSpanContract,
    },
}

impl SketchItemAst {
    /// The source span of this entity's own statement.
    pub fn span(&self) -> SourceSpanContract {
        match self {
            Self::Point { span, .. }
            | Self::Line { span, .. }
            | Self::Circle { span, .. }
            | Self::Arc { span, .. }
            | Self::Constraint { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchDecl {
    pub name: String,
    pub entities: Vec<String>,
    pub items: Vec<SketchItemAst>,
    /// WP-20.2: the span of the **whole** `sketch <name> { … }` block — from the `sketch` keyword
    /// through the closing brace. It used to cover the `sketch` keyword alone, which made a
    /// lossless rewriter unable to replace or delete a sketch block (WP-20.3).
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceDecl {
    pub name: String,
    pub kind: String,
    /// WP-20.2: the whole `surface <name> { … }` block, not just its keyword.
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PmiAnnotationDecl {
    pub kind: String,
    pub args: Vec<NamedArg>,
    /// WP-20.2: from the leading `@` through the closing `)` / `;`.
    pub span: SourceSpanContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeaturePipeline {
    pub var_name: String,
    pub steps: Vec<PipelineCall>,
    /// The span of the terminating `;` (kept for the existing pipe-appending rewriter).
    pub semi_span: SourceSpanContract,
    /// WP-20.2: the span of the **whole** `let … = …;` statement — from `let` through the `;`.
    /// A lossless rewriter needs the statement boundary to delete or replace a feature step.
    pub span: SourceSpanContract,
    /// WP-20.3: `Some(origin)` when this pipeline does not exist in the source as written —
    /// it was produced by a `fn` feature macro expansion (`"macro 'pad'"`) or by a `for` body
    /// (`"for 'i'"`). The lossless rewriter refuses to splice such a pipeline: its [`Self::span`]
    /// is the enclosing construct's span, not a region that belongs to this pipeline alone.
    #[serde(default)]
    pub derived: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineCall {
    pub op_name: String,
    pub args: Vec<NamedArg>,
    pub span: SourceSpanContract,
    /// WP-20.3: `|> ~fillet(…)` — the step stays in the source (so the comment/formatting around
    /// it is untouched and it can be un-suppressed without re-typing it) but evaluation skips it.
    ///
    /// The **first** step of a pipeline can never be suppressed: it is the base solid of the chain,
    /// and the parser refuses it rather than letting a later step run against no solid.
    #[serde(default)]
    pub suppressed: bool,
    /// WP-20.3: set when this step came from a `fn` feature macro body. Such a step has no source
    /// text of its own; [`Self::span`] is the call site's span so any diagnostic still points at
    /// something the user wrote.
    #[serde(default)]
    pub macro_origin: Option<String>,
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
    /// WP-20.3: a call to a built-in math function — `sqrt(area)`, `sin(30.0deg)`, `min(a, b)`.
    ///
    /// This is deliberately a *built-in only* node: there is no user-defined scalar function
    /// (`fn` defines feature macros, not scalar functions), so the evaluator owns the whole
    /// function table and an unknown name is a hard error rather than a silently-missing value.
    /// It is evaluated at evaluation time, never folded at parse time, so a parameter override
    /// really changes the result.
    Call {
        name: String,
        args: Vec<Expr>,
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
            | Self::Binary { span, .. }
            | Self::Call { span, .. } => *span,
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
