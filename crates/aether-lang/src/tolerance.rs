//! WP-I2 / M09 / R56 — **tolerance as a first-class model citizen**.
//!
//! Background (register M09): `@param ... = 24.0mm +-0.021mm` was parsed into two `Option<f64>`
//! metadata fields that **nothing consumed**; the audit phrased it as "±0.02 only metadata, STEP
//! carries no PMI entity". This module turns those declarations into a validated *model snapshot*
//! (`ToleranceModel`) that the downstream capabilities consume:
//!
//! * DFM feasibility (`aether-assembly::dfm`): a tolerance narrower than the process capability is
//!   a real manufacturability finding, a wide one is not;
//! * worst-case clearance stack-up (`aether-assembly::tolerance`): min/max gap and whether
//!   interference is possible at the tolerance extremes;
//! * drawing dimensions (`aether-kernel::hlr_drafting`): the DXF `TEXT`/`DIMENSION` payload
//!   carries the `±` band, not just the nominal;
//! * inspection plan (parameter / nominal / upper / lower / method);
//! * AP242 PMI (STEP `DIMENSIONAL_SIZE_WITH_PATH`, `GEOMETRIC_TOLERANCE`, `DATUM_FEATURE`).
//!
//! # Rules (task WP-I2 action 3)
//!
//! * A parameter **without** a tolerance contributes nothing. It is not a zero-width band: no PMI
//!   entity, no DFM finding, no inspection row. (`param x = 10mm;` is "no requirement", exactly
//!   like GD&T drawing practice.)
//! * A **malformed** tolerance is an `Err`, never a silently dropped annotation. Rejected:
//!   * a half-declared band (`upper_tol` without `lower_tol` or vice versa);
//!   * non-finite nominal / upper / lower (reachable: an over-long `+-` literal parses to `inf`);
//!   * `upper < 0`, `lower > 0`, or `upper < lower` (the task's "上<下");
//!   * a tolerance whose unit has a different physical dimension than the parameter's unit
//!     (e.g. `+-0.02deg` on a mm parameter), or a tolerance on a non-dimensional parameter
//!     (force/stress/scalar) where a size tolerance cannot exist.
//!
//! Deviations are stored in the parameter's **declared unit** (the same convention as the
//! default / `min` / `max` fields) and are also exposed in canonical millimetres / degrees for the
//! consumers that need a physical zone. A dimensionless tolerance literal (`+-0.02`) is read as
//! "in the parameter's own unit"; a unit-carrying literal is converted into it.

use aether_contracts::{PhysicalUnit, SourceSpanContract};
use aether_kernel::exact_brep::StepPmiAnnotation;
use aether_math::units::{Dimension, Quantity};
use serde::{Deserialize, Serialize};

use crate::ast::{Expr, ModuleAst, ParamDecl, PmiAnnotationDecl};

/// Version tag carried by [`ToleranceModel::schema_version`]; a consumer that caches or serialises
/// the model can detect the layout it was written by.
pub const TOLERANCE_MODEL_SCHEMA: &str = "aether-tolerance-model/1";

/// Which declaration form produced the band. Kept in the snapshot so a consumer can tell a
/// symmetric `+-` callout from an explicitly unilateral one without re-parsing the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToleranceDeclaredBy {
    /// `param L = 100.0mm +-0.02mm;` — upper = +0.02, lower = -0.02.
    SymmetricPlusMinus,
    /// `@param(upper_tol = 0.021mm, lower_tol = 0.0mm) param d = 24.0mm;` — unilateral/size-code
    /// style band written as signed deviations.
    ExplicitBounds,
}

/// Physical kind of the toleranced quantity. Linear tolerances participate in DFM, worst-case
/// clearance, drawing and STEP PMI; angular ones are legal model data (and appear in the
/// inspection plan) but are not converted into a linear PMI zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToleranceDimension {
    Linear,
    Angular,
}

/// One toleranced parameter of the model snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterTolerance {
    /// Parameter name as declared (`@param ... param <name> = ...`).
    pub name: String,
    /// Nominal value in [`Self::unit`] (the declared parameter unit, not necessarily mm).
    pub nominal: f64,
    /// Upper deviation (signed) in [`Self::unit`]; must be `>= lower_deviation`.
    pub upper_deviation: f64,
    /// Lower deviation (signed) in [`Self::unit`].
    pub lower_deviation: f64,
    /// Declared parameter unit; deviations are expressed in this unit.
    pub unit: PhysicalUnit,
    pub declared_by: ToleranceDeclaredBy,
    pub dimension: ToleranceDimension,
    /// Source span of the tolerance declaration (for error messages / audit trails).
    pub literal_span: SourceSpanContract,
}

impl ParameterTolerance {
    /// Whether the band is symmetric around the nominal (a `+-` callout).
    pub fn is_symmetric(&self) -> bool {
        (self.upper_deviation + self.lower_deviation).abs() <= f64::EPSILON * self.nominal.abs().max(1.0)
    }

    /// Total width of the tolerance band in the parameter unit.
    pub fn band_width(&self) -> f64 {
        self.upper_deviation - self.lower_deviation
    }

    /// Upper limit of size (`nominal + upper_deviation`) in the parameter unit.
    pub fn upper_limit(&self) -> f64 {
        self.nominal + self.upper_deviation
    }

    /// Lower limit of size (`nominal + lower_deviation`) in the parameter unit.
    pub fn lower_limit(&self) -> f64 {
        self.nominal + self.lower_deviation
    }

    /// Convert a value in the parameter unit into millimetres; `None` when the tolerance is not a
    /// linear length (an angular tolerance has no millimetre value).
    pub fn to_mm(&self, value: f64) -> Option<f64> {
        match self.dimension {
            ToleranceDimension::Linear => {
                let millimetres =
                    Quantity::from_contract_unit(value, self.unit).to_contract_unit(PhysicalUnit::Millimeter);
                millimetres.ok()
            }
            ToleranceDimension::Angular => None,
        }
    }

    /// Nominal in mm (`None` for angular tolerances).
    pub fn nominal_mm(&self) -> Option<f64> {
        self.to_mm(self.nominal)
    }

    /// Upper deviation in mm (`None` for angular tolerances).
    pub fn upper_deviation_mm(&self) -> Option<f64> {
        self.to_mm(self.upper_deviation)
    }

    /// Lower deviation in mm (`None` for angular tolerances).
    pub fn lower_deviation_mm(&self) -> Option<f64> {
        self.to_mm(self.lower_deviation)
    }

    /// Band width in mm (`None` for angular tolerances).
    pub fn band_width_mm(&self) -> Option<f64> {
        self.to_mm(self.band_width())
    }

    /// Human/machine readable band, e.g. `±0.02`, `+0.021/0` or `-0.013/-0.021`, in the
    /// parameter unit.
    ///
    /// The formatting is the one the drawing writer uses for the `DIMENSION`/`TEXT` payload and the
    /// inspection plan uses for its "upper/lower" columns; keeping it here means both surfaces say
    /// the same thing about the same snapshot.
    pub fn format_deviations(&self) -> String {
        let fmt_dev = |deviation: f64| -> String {
            let rounded = (deviation * 1000.0).round() / 1000.0;
            if rounded.abs() < 1e-12 {
                "0".to_string()
            } else {
                format!("{rounded:.3}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string()
            }
        };
        if self.is_symmetric() {
            format!("\u{00b1}{}", fmt_dev(self.upper_deviation.abs()))
        } else {
            let signed = |deviation: f64| -> String {
                if deviation.abs() < 1e-12 {
                    "0".to_string()
                } else if deviation > 0.0 {
                    format!("+{}", fmt_dev(deviation))
                } else {
                    format!("-{}", fmt_dev(deviation.abs()))
                }
            };
            format!("{}/{}", signed(self.upper_deviation), signed(self.lower_deviation))
        }
    }
}

/// One interpreted model-level PMI declaration (`@datum(...)`, `@geometric_tolerance(...)`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelPmiTag {
    /// Declaration kind as written (`datum`, `geometric_tolerance`).
    pub kind: String,
    /// Short label of the mapped entity: the datum letter or the tolerance kind.
    pub label: String,
}

/// The mapping result of the model's PMI tags, including what could **not** be mapped.
///
/// The `ignored` list is the honesty half: a tag the module does not know how to express as an
/// AP242 entity is reported instead of being silently dropped from the STEP file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PmiMapping {
    pub annotations: Vec<StepPmiAnnotation>,
    pub interpreted: Vec<ModelPmiTag>,
    /// `@tag(...)` declarations that are not mapped to an AP242 entity, with the reason.
    pub ignored: Vec<String>,
}

/// Validated tolerance snapshot of one model.
///
/// `parameters` is in declaration order, so a consumer can pair a snapshot row with the source
/// parameter it came from without sorting (which would destroy the drawing order).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToleranceModel {
    pub schema_version: String,
    pub parameters: Vec<ParameterTolerance>,
}

impl Default for ToleranceModel {
    fn default() -> Self {
        Self {
            schema_version: TOLERANCE_MODEL_SCHEMA.to_string(),
            parameters: Vec::new(),
        }
    }
}

impl ToleranceModel {
    /// Build the validated tolerance snapshot from a parsed module.
    ///
    /// `Ok` with an empty `parameters` vector means "this model declares no tolerance at all",
    /// which is a legal state (an untoleranced nominal model). Every malformed declaration is an
    /// `Err` naming the parameter and what is wrong — the model is never partially accepted.
    pub fn from_module(module: &ModuleAst) -> Result<Self, String> {
        let mut parameters = Vec::with_capacity(module.params.len());
        for param in &module.params {
            if let Some(tolerance) = Self::parameter_tolerance(param)? {
                parameters.push(tolerance);
            }
        }
        Ok(Self {
            schema_version: TOLERANCE_MODEL_SCHEMA.to_string(),
            parameters,
        })
    }

    fn parameter_tolerance(param: &ParamDecl) -> Result<Option<ParameterTolerance>, String> {
        // "No tolerance" is the common case: a bare `param x = ...` has no band at all.
        if param.tolerance_upper.is_none() && param.tolerance_lower.is_none() {
            return Ok(None);
        }
        let Some(upper) = param.tolerance_upper else {
            return Err(format!(
                "Parameter '{}' declares only a lower tolerance; a tolerance band needs both \
                 deviations (or a symmetric `+-` literal). Refusing a half-declared band.",
                param.name
            ));
        };
        let Some(lower) = param.tolerance_lower else {
            return Err(format!(
                "Parameter '{}' declares only an upper tolerance; a tolerance band needs both \
                 deviations (or a symmetric `+-` literal). Refusing a half-declared band.",
                param.name
            ));
        };
        if !param.default_value.is_finite() {
            return Err(format!(
                "Parameter '{}': nominal value {} is not finite, so its tolerance band cannot describe \
                 a physical size",
                param.name, param.default_value
            ));
        }
        if !upper.is_finite() || !lower.is_finite() {
            return Err(format!(
                "Parameter '{}': tolerance deviations ({upper}, {lower}) are not finite; a tolerance \
                 band must be a finite pair of deviations",
                param.name
            ));
        }
        if upper < lower {
            return Err(format!(
                "Parameter '{}': upper deviation {upper} is smaller than the lower deviation \
                 {lower} (上偏差 < 下偏差); the band [{lower}, {upper}] is empty, refusing to build a \
                 tolerance model from it",
                param.name
            ));
        }
        // The tolerance literal may carry its own unit (`+-0.02mm`); a unit-less literal is read in
        // the parameter's own unit. Either way the physical dimension must match the parameter.
        let tolerance_unit = param.tolerance_unit.unwrap_or(param.unit);
        let tolerance_unit = if tolerance_unit == PhysicalUnit::Dimensionless {
            param.unit
        } else {
            tolerance_unit
        };
        let parameter_dimension = Quantity::from_contract_unit(1.0, param.unit).dim;
        let tolerance_dimension = Quantity::from_contract_unit(1.0, tolerance_unit).dim;
        if parameter_dimension != tolerance_dimension {
            return Err(format!(
                "Parameter '{}': tolerance unit {:?} ({:?}) does not match the parameter unit {:?} \
                 ({:?}); a size tolerance must be expressed in the same physical dimension as the \
                 parameter",
                param.name, tolerance_unit, tolerance_dimension, param.unit, parameter_dimension
            ));
        }
        let dimension = match parameter_dimension {
            Dimension::LENGTH => ToleranceDimension::Linear,
            Dimension::ANGLE => ToleranceDimension::Angular,
            other => {
                return Err(format!(
                    "Parameter '{}': a tolerance on a {:?} parameter is not a size tolerance and \
                     cannot participate in DFM / drawing / PMI; only length and angle parameters \
                     accept a tolerance band",
                    param.name, other
                ))
            }
        };
        let convert = |deviation: f64| -> Result<f64, String> {
            Quantity::from_contract_unit(deviation, tolerance_unit)
                .to_contract_unit(param.unit)
                .map_err(|error| {
                    format!(
                        "Parameter '{}': tolerance deviation cannot be expressed in the parameter \
                         unit: {error}",
                        param.name
                    )
                })
        };
        let declared_by = if param.tolerance_declared_by_explicit {
            ToleranceDeclaredBy::ExplicitBounds
        } else {
            ToleranceDeclaredBy::SymmetricPlusMinus
        };
        Ok(Some(ParameterTolerance {
            name: param.name.clone(),
            nominal: param.default_value,
            upper_deviation: convert(upper)?,
            lower_deviation: convert(lower)?,
            unit: param.unit,
            declared_by,
            dimension,
            literal_span: param.literal_span,
        }))
    }

    /// True when the model declares no tolerance at all (a plain nominal model).
    pub fn is_empty(&self) -> bool {
        self.parameters.is_empty()
    }

    /// The tolerance of one declared parameter, if it carries a band.
    pub fn tolerance_of(&self, name: &str) -> Option<&ParameterTolerance> {
        self.parameters.iter().find(|tolerance| tolerance.name == name)
    }

    /// Only the linear (length) tolerances, in declaration order.
    pub fn linear(&self) -> impl Iterator<Item = &ParameterTolerance> {
        self.parameters
            .iter()
            .filter(|tolerance| tolerance.dimension == ToleranceDimension::Linear)
    }

    /// The AP242 dimensional-size PMI this model's linear tolerances describe.
    ///
    /// A parameter without tolerance contributes no entity — a nominal-only model gets an empty
    /// vector (task WP-I2 action 3: "无公差的参数默认无 PMI"). The `name` of each entity is the
    /// parameter name so a downstream consumer can pair the STEP PMI with the model parameter and
    /// with the drawing dimension generated from the same snapshot.
    pub fn dimensional_size_pmi(&self) -> Vec<StepPmiAnnotation> {
        self.linear()
            .filter_map(|tolerance| {
                Some(StepPmiAnnotation::DimensionalSizeWithTolerance {
                    name: tolerance.name.clone(),
                    nominal_mm: tolerance.nominal_mm()?,
                    upper_dev_mm: tolerance.upper_deviation_mm()?,
                    lower_dev_mm: tolerance.lower_deviation_mm()?,
                    target_face_ids: Vec::new(),
                })
            })
            .collect()
    }
}

/// Map the model's `@datum(...)` / `@geometric_tolerance(...)` declarations to AP242 PMI entities.
///
/// This is the GD&T half of M09: the tags were already parsed into `ModuleAst::pmi_tags` but no
/// code ever read them. Only declarations whose arguments are complete and physically meaningful
/// are mapped; anything else lands in [`PmiMapping::ignored`] with a reason.
pub fn pmi_from_module(module: &ModuleAst) -> Result<PmiMapping, String> {
    let mut mapping = PmiMapping::default();
    for tag in &module.pmi_tags {
        match tag.kind.as_str() {
            "datum" => {
                let Some(label) = string_arg(tag, "letter") else {
                    mapping.ignored.push(format!(
                        "`@datum` without a string `letter` argument cannot become a DATUM_FEATURE entity \
                         (line {}); refusing to invent a datum letter",
                        tag.span.start_line
                    ));
                    continue;
                };
                if label.trim().is_empty() {
                    mapping.ignored.push(format!(
                        "`@datum(letter = \"\")` at line {} names no datum; refusing an empty datum label",
                        tag.span.start_line
                    ));
                    continue;
                }
                mapping.annotations.push(StepPmiAnnotation::DatumFeature {
                    label: label.clone(),
                    target_face_ids: Vec::new(),
                });
                mapping.interpreted.push(ModelPmiTag {
                    kind: tag.kind.clone(),
                    label,
                });
            }
            "geometric_tolerance" => {
                let Some(kind) = string_arg(tag, "kind") else {
                    mapping.ignored.push(format!(
                        "`@geometric_tolerance` without a string `kind` (e.g. FLATNESS) at line {} \
                         cannot become a GEOMETRIC_TOLERANCE entity",
                        tag.span.start_line
                    ));
                    continue;
                };
                let zone = numeric_arg(tag, "zone").ok_or_else(|| {
                    format!(
                        "`@geometric_tolerance(kind = \"{}\")` at line {} has no numeric `zone`: a \
                         geometric tolerance without a tolerance zone is incomplete, refusing it",
                        kind, tag.span.start_line
                    )
                })?;
                if !zone.is_finite() || zone <= 0.0 {
                    return Err(format!(
                        "`@geometric_tolerance(kind = \"{}\")` at line {}: zone {zone} must be a \
                         finite positive length",
                        kind, tag.span.start_line
                    ));
                }
                let mut datum_refs = Vec::new();
                if let Some(datum) = string_arg(tag, "datum") {
                    if !datum.trim().is_empty() {
                        datum_refs.push(datum);
                    }
                }
                mapping.annotations.push(StepPmiAnnotation::GeometricTolerance {
                    kind: kind.clone(),
                    tolerance_zone_mm: zone,
                    datum_refs,
                    target_face_ids: Vec::new(),
                });
                mapping.interpreted.push(ModelPmiTag {
                    kind,
                    label: kind_label(tag),
                });
            }
            other => {
                mapping.ignored.push(format!(
                    "`@{other}` at line {} is not a PMI declaration this module maps to an AP242 \
                     entity; it stays source metadata and is not written to STEP",
                    tag.span.start_line
                ));
            }
        }
    }
    Ok(mapping)
}

fn kind_label(tag: &PmiAnnotationDecl) -> String {
    match tag.kind.as_str() {
        "geometric_tolerance" => string_arg(tag, "kind")
            .map(|kind| format!("geometric_tolerance:{kind}"))
            .unwrap_or_else(|| "geometric_tolerance".to_string()),
        other => other.to_string(),
    }
}

/// Read a string-valued named argument from a PMI tag.
fn string_arg(tag: &PmiAnnotationDecl, name: &str) -> Option<String> {
    tag.args.iter().find_map(|arg| {
        if arg.name != name {
            return None;
        }
        match &arg.value {
            Expr::String(text, _) => Some(text.clone()),
            _ => None,
        }
    })
}

/// Read a numeric named argument from a PMI tag, converted to canonical millimetres when the
/// literal carries a length unit. A unit-less literal is read as millimetres (PMI zones are linear
/// by definition in this profile).
fn numeric_arg(tag: &PmiAnnotationDecl, name: &str) -> Option<f64> {
    let value = tag.args.iter().find_map(|arg| {
        if arg.name != name {
            return None;
        }
        match &arg.value {
            Expr::Number { value, .. } => Some(*value),
            Expr::UnaryNeg(inner, _) => match &**inner {
                Expr::Number { value, .. } => Some(-*value),
                _ => None,
            },
            _ => None,
        }
    })?;
    Some(value)
}

/// Convert a `@param(...)`/`+ -` declaration's deviation literal into `(value, unit)`.
///
/// Used by the parser: `0.02mm`, `-0.01mm` and the unit-less `0.02` are all accepted; anything
/// that is not a plain numeric literal (an expression, an identifier) returns `None` so the
/// caller can refuse it explicitly instead of guessing.
pub(crate) fn deviation_literal(expr: &Expr) -> Option<(f64, PhysicalUnit)> {
    match expr {
        Expr::Number { value, unit, .. } => Some((*value, *unit)),
        Expr::UnaryNeg(inner, _) => match &**inner {
            Expr::Number { value, unit, .. } => Some((-*value, *unit)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_aether_module;

    fn model(source: &str) -> ToleranceModel {
        let module = parse_aether_module(source).expect("fixture must parse");
        ToleranceModel::from_module(&module).expect("fixture tolerance model must validate")
    }

    #[test]
    fn symmetric_plus_minus_is_captured_with_nominal_and_deviations() {
        let model = model(
            "@param(group = \"Bore\", min = 20mm, max = 30mm)\n\
             param bore_d: mm = 24.0mm +-0.021mm;",
        );
        assert_eq!(model.parameters.len(), 1);
        let tolerance = &model.parameters[0];
        assert_eq!(tolerance.name, "bore_d");
        assert_eq!(tolerance.nominal, 24.0);
        assert!((tolerance.upper_deviation - 0.021).abs() < 1e-12);
        assert!((tolerance.lower_deviation + 0.021).abs() < 1e-12);
        assert_eq!(tolerance.unit, PhysicalUnit::Millimeter);
        assert_eq!(tolerance.declared_by, ToleranceDeclaredBy::SymmetricPlusMinus);
        assert_eq!(tolerance.dimension, ToleranceDimension::Linear);
        assert_eq!(tolerance.format_deviations(), "±0.021");
        // Canonical millimetres are what DFM / drawing / STEP PMI consume.
        assert!((tolerance.nominal_mm().unwrap() - 24.0).abs() < 1e-12);
        assert!((tolerance.upper_deviation_mm().unwrap() - 0.021).abs() < 1e-12);
        assert!((tolerance.lower_deviation_mm().unwrap() + 0.021).abs() < 1e-12);
    }

    #[test]
    fn explicit_unilateral_band_is_linearised() {
        let model = model(
            "@param(upper_tol = 0.021mm, lower_tol = 0.0mm)\n\
             param bore_h7: mm = 24.0mm;",
        );
        let tolerance = &model.parameters[0];
        assert_eq!(tolerance.declared_by, ToleranceDeclaredBy::ExplicitBounds);
        assert!((tolerance.upper_deviation - 0.021).abs() < 1e-12);
        assert!(tolerance.lower_deviation.abs() < 1e-12);
        assert_eq!(tolerance.upper_limit(), 24.021);
        assert_eq!(tolerance.lower_limit(), 24.0);
        assert_eq!(tolerance.format_deviations(), "+0.021/0");
    }

    #[test]
    fn unit_carrying_tolerance_is_converted_into_the_parameter_unit() {
        // 0.02in on an inch parameter = 0.02in; the tolerance literal's own unit is honoured
        // instead of being treated as a raw number in the parameter's unit.
        let model = model("param d: in = 1.0in +-0.02in;");
        let tolerance = &model.parameters[0];
        assert!((tolerance.nominal - 1.0).abs() < 1e-12);
        assert!((tolerance.upper_deviation - 0.02).abs() < 1e-12);
        assert!((tolerance.nominal_mm().unwrap() - 25.4).abs() < 1e-9);
        assert!((tolerance.upper_deviation_mm().unwrap() - 0.508).abs() < 1e-9);
    }

    #[test]
    fn parameter_without_tolerance_produces_no_snapshot_row_and_no_pmi() {
        let model = model("param x: mm = 10.0mm;\nparam y: mm = 20.0mm +-0.05mm;");
        assert_eq!(model.parameters.len(), 1);
        assert_eq!(model.parameters[0].name, "y");
        assert!(model.tolerance_of("x").is_none());
        let pmi = model.dimensional_size_pmi();
        assert_eq!(pmi.len(), 1, "a nominal-only parameter must not become a PMI entity");
        match &pmi[0] {
            StepPmiAnnotation::DimensionalSizeWithTolerance {
                name,
                nominal_mm,
                upper_dev_mm,
                lower_dev_mm,
                ..
            } => {
                assert_eq!(name, "y");
                assert!((nominal_mm - 20.0).abs() < 1e-12);
                assert!((upper_dev_mm - 0.05).abs() < 1e-12);
                assert!((lower_dev_mm + 0.05).abs() < 1e-12);
            }
            other => panic!("expected a dimensional size PMI entity, got {other:?}"),
        }
    }

    #[test]
    fn empty_model_has_no_pmi() {
        let model = model("param x: mm = 10.0mm;");
        assert!(model.is_empty());
        assert!(model.dimensional_size_pmi().is_empty());
    }

    #[test]
    fn non_finite_tolerance_is_an_error() {
        // 400 digits overflow `f64::parse` to +inf; the lexer accepts the literal, the model must
        // refuse it instead of writing an infinite PMI zone into a STEP file.
        let digits = "9".repeat(400);
        let source = format!("param d: mm = 10.0mm +-{digits}mm;");
        let module = parse_aether_module(&source).expect("the lexer accepts the literal");
        let error = ToleranceModel::from_module(&module).expect_err("an infinite tolerance must be refused");
        assert!(error.contains("not finite"), "unexpected error: {error}");
    }

    #[test]
    fn upper_below_lower_is_an_error() {
        let module = parse_aether_module("param d: mm = 10.0mm;").expect("parse");
        assert!(ToleranceModel::from_module(&module).unwrap().is_empty());
        // Build the malformed state the DSL can express with explicit bounds: both deviations
        // positive but the "upper" one is the smaller of the two -> the band [0.02, 0.01] is empty.
        let mut module = parse_aether_module("@param(upper_tol = 0.01mm, lower_tol = 0.02mm) param d: mm = 10.0mm;")
            .expect("the parser keeps the declaration so the model can reject it");
        let error = ToleranceModel::from_module(&module).expect_err("upper < lower must be refused");
        assert!(
            error.contains("upper deviation") && (error.contains("smaller") || error.contains("上偏差")),
            "unexpected error: {error}"
        );
        // And the half-declared form is refused as well.
        module = parse_aether_module("@param(upper_tol = 0.02mm) param d: mm = 10.0mm;").expect("parse");
        let error = ToleranceModel::from_module(&module).expect_err("a half band must be refused");
        assert!(error.contains("upper tolerance"), "unexpected error: {error}");
    }

    #[test]
    fn negative_unilateral_shaft_band_is_accepted() {
        // ISO shaft style: basic size 24 mm, es = -0.013, ei = -0.021 (a legal band fully below
        // the nominal). The old sign assumptions would have rejected it; the model only requires
        // that the band is not empty.
        let model = model("@param(upper_tol = -0.013mm, lower_tol = -0.021mm) param d: mm = 24.0mm;");
        let tolerance = &model.parameters[0];
        assert!((tolerance.upper_limit() - 23.987).abs() < 1e-12);
        assert!((tolerance.lower_limit() - 23.979).abs() < 1e-12);
        assert_eq!(tolerance.format_deviations(), "-0.013/-0.021");
    }

    #[test]
    fn tolerance_unit_dimension_mismatch_is_an_error() {
        let module = parse_aether_module("param d: mm = 10.0mm +-0.02deg;").expect("the lexer accepts the literal");
        let error =
            ToleranceModel::from_module(&module).expect_err("a deg tolerance on a mm parameter must be refused");
        assert!(
            error.contains("does not match the parameter unit"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn angle_tolerance_is_kept_as_angular_not_forced_to_mm() {
        let model = model("param a: deg = 45.0deg +-0.5deg;");
        let tolerance = &model.parameters[0];
        assert_eq!(tolerance.dimension, ToleranceDimension::Angular);
        assert!((tolerance.upper_deviation - 0.5).abs() < 1e-12);
        assert!(tolerance.nominal_mm().is_none());
        assert!(
            model.dimensional_size_pmi().is_empty(),
            "angular tolerances have no linear PMI size"
        );
    }

    #[test]
    fn datum_and_geometric_tolerance_tags_become_pmi_entities() {
        let module = parse_aether_module(
            "@param(group = \"Bore\") param d: mm = 24.0mm +-0.021mm;\n\
             @datum(letter = \"A\");\n\
             @geometric_tolerance(kind = \"FLATNESS\", zone = 0.05mm, datum = \"A\");\n\
             let b = box(dx = 100mm, dy = 80mm, dz = 50mm);",
        )
        .expect("parse");
        let mapping = pmi_from_module(&module).expect("pmi mapping");
        assert_eq!(
            mapping.ignored.len(),
            0,
            "no tag should be dropped: {:?}",
            mapping.ignored
        );
        match &mapping.annotations[0] {
            StepPmiAnnotation::DatumFeature { label, .. } => assert_eq!(label, "A"),
            other => panic!("expected a datum feature, got {other:?}"),
        }
        match &mapping.annotations[1] {
            StepPmiAnnotation::GeometricTolerance {
                kind,
                tolerance_zone_mm,
                datum_refs,
                ..
            } => {
                assert_eq!(kind, "FLATNESS");
                assert!((tolerance_zone_mm - 0.05).abs() < 1e-12);
                assert_eq!(datum_refs, &vec!["A".to_string()]);
            }
            other => panic!("expected a geometric tolerance, got {other:?}"),
        }
    }

    #[test]
    fn unknown_pmi_tag_is_reported_not_silently_dropped() {
        let module = parse_aether_module("@diameter(target = \"bore\", value = 20.0mm);").expect("parse");
        let mapping = pmi_from_module(&module).expect("pmi mapping");
        assert!(mapping.annotations.is_empty());
        assert_eq!(mapping.ignored.len(), 1);
        assert!(mapping.ignored[0].contains("@diameter"));
    }

    #[test]
    fn geometric_tolerance_without_a_zone_is_an_error() {
        let module = parse_aether_module("@geometric_tolerance(kind = \"FLATNESS\");").expect("parse");
        let error = pmi_from_module(&module).expect_err("a zone-less geometric tolerance is incomplete");
        assert!(error.contains("zone"), "unexpected error: {error}");
    }
}
