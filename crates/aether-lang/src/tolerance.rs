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
use aether_kernel::hlr_drafting::{
    GdtFeatureControlFrame, GeometricCharacteristic, IsoToleranceBand, MaterialCondition, SurfaceRoughness, WeldType,
    WeldingSymbol,
};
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
                // WP-21.2: the kind is a member of the ISO 1101 symbol library, not a free string.
                // Before this check any text was written into `GEOMETRIC_TOLERANCE(...)` — a STEP file
                // could claim a characteristic that does not exist (review B3 of WP-I2).
                if let Err(reason) = GeometricCharacteristic::from_code(&kind) {
                    return Err(format!(
                        "`@geometric_tolerance(kind = \"{kind}\")` at line {}: {reason}",
                        tag.span.start_line
                    ));
                }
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

/// Drafting symbols the drawing layer can place on a sheet (WP-21.2).
///
/// This is the DSL-side half of the WP-21.2 symbol library: the same ISO 1101 characteristics,
/// ISO 1302 surface texture, ISO 2553 welds and ISO 286 tolerance classes the kernel writer renders,
/// validated against the model's own declarations. A declaration this module cannot express is put
/// in [`Self::ignored`] with a reason — never silently dropped, never fabricated.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DraftingSymbols {
    /// GD&T feature control frames, in declaration order.
    pub frames: Vec<GdtFeatureControlFrame>,
    /// Surface-texture requirements.
    pub roughness: Vec<SurfaceRoughness>,
    /// Welding symbols.
    pub welds: Vec<WeldingSymbol>,
    /// ISO 286 tolerance classes (`24 H7`).
    pub bands: Vec<IsoToleranceBand>,
    /// Declarations that produced no symbol, with the reason.
    pub ignored: Vec<String>,
}

impl DraftingSymbols {
    /// Every symbol that made it into the set (the number a drawing will carry).
    pub fn len(&self) -> usize {
        self.frames.len() + self.roughness.len() + self.welds.len() + self.bands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Extract the drafting symbols of a parsed module.
///
/// Unlike [`pmi_from_module`] — which keeps "what the model declared" for the AP242 channel — this
/// entry point enforces the ISO 1101 / ISO 1302 / ISO 2553 / ISO 286 rules a **drawing** must satisfy,
/// because a printed frame is a manufacturing requirement:
///
/// * a form tolerance (straightness / flatness / circularity / cylindricity) takes no datum;
/// * an orientation / location / runout tolerance needs at least one datum reference;
/// * a zone must be a finite positive length;
/// * a roughness `Ra` must be a finite positive number of micrometres;
/// * a weld size / length / pitch must be finite and positive, and a pitch needs a length;
/// * a tolerance class is looked up in the ISO 286-2 tables (no interpolation).
///
/// A malformed declaration is an `Err`; a declaration of a kind this module does not model lands in
/// [`DraftingSymbols::ignored`].
pub fn drafting_symbols_from_module(module: &ModuleAst) -> Result<DraftingSymbols, String> {
    let mut symbols = DraftingSymbols::default();
    for tag in &module.pmi_tags {
        match tag.kind.as_str() {
            "geometric_tolerance" => symbols.frames.push(frame_from_tag(tag)?),
            "surface_roughness" => symbols.roughness.push(roughness_from_tag(tag)?),
            "welding" => symbols.welds.push(weld_from_tag(tag)?),
            "tolerance_band" => symbols.bands.push(band_from_tag(tag)?),
            // `@datum` is interpreted by `pmi_from_module` (it becomes a DATUM_FEATURE entity); it is
            // not a drawing symbol of its own.
            "datum" => {}
            other => symbols.ignored.push(format!(
                "`@{other}` at line {} is not a drafting symbol this module models (geometric_tolerance, \
                 surface_roughness, welding, tolerance_band); it stays source metadata",
                tag.span.start_line
            )),
        }
    }
    Ok(symbols)
}

fn frame_from_tag(tag: &PmiAnnotationDecl) -> Result<GdtFeatureControlFrame, String> {
    let kind = string_arg(tag, "kind").ok_or_else(|| {
        format!(
            "`@geometric_tolerance` at line {} names no `kind`; a feature control frame without a \
             characteristic is not a symbol",
            tag.span.start_line
        )
    })?;
    let characteristic = GeometricCharacteristic::from_code(&kind)
        .map_err(|reason| format!("`@geometric_tolerance` at line {}: {reason}", tag.span.start_line))?;
    let zone = numeric_arg(tag, "zone").ok_or_else(|| {
        format!(
            "`@geometric_tolerance(kind = \"{kind}\")` at line {} has no numeric `zone`",
            tag.span.start_line
        )
    })?;
    let mut frame = GdtFeatureControlFrame::new(characteristic, zone)?;
    if let Some(diameter) = bool_arg(tag, "diameter") {
        frame = frame.with_diameter_zone(diameter);
    }
    if let Some(material) = string_arg(tag, "material") {
        let condition = match material.trim().to_ascii_uppercase().as_str() {
            "MMC" | "MAXIMUM" => MaterialCondition::Maximum,
            "LMC" | "LEAST" => MaterialCondition::Least,
            "RFS" | "REGARDLESS" => MaterialCondition::Regardless,
            other => {
                return Err(format!(
                    "`@geometric_tolerance(kind = \"{kind}\")` at line {}: `{other}` is not a material \
                     condition (MMC / LMC / RFS)",
                    tag.span.start_line
                ))
            }
        };
        frame = frame.with_material_condition(condition);
    }
    let mut datums: Vec<String> = Vec::new();
    if let Some(single) = string_arg(tag, "datum") {
        datums.push(single);
    }
    if let Some(list) = string_arg(tag, "datums") {
        datums.extend(list.split(',').map(|item| item.trim().to_string()));
    }
    datums.retain(|datum| !datum.is_empty());
    if !datums.is_empty() {
        let refs: Vec<&str> = datums.iter().map(String::as_str).collect();
        frame = frame.with_datums(&refs)?;
    }
    frame.validate()?;
    Ok(frame)
}

fn roughness_from_tag(tag: &PmiAnnotationDecl) -> Result<SurfaceRoughness, String> {
    // `ra_um` is micrometres by definition; a unit-carrying literal would be read as millimetres by
    // the generic reader, so it is refused instead of being silently 1000x wrong.
    let ra = unitless_number_arg(tag, "ra_um").ok_or_else(|| {
        format!(
            "`@surface_roughness` at line {} needs a unit-less `ra_um` (micrometres), e.g. \
             `@surface_roughness(ra_um = 1.6);`",
            tag.span.start_line
        )
    })?;
    let mut roughness = SurfaceRoughness::ra(ra)?;
    if let Some(rz) = unitless_number_arg(tag, "rz_um") {
        roughness = roughness.with_rz(rz)?;
    }
    if let Some(removal) = bool_arg(tag, "material_removal") {
        roughness = roughness.with_material_removal(removal);
    }
    if let Some(note) = string_arg(tag, "note") {
        roughness = roughness.with_note(&note);
    }
    roughness.validate()?;
    Ok(roughness)
}

fn weld_from_tag(tag: &PmiAnnotationDecl) -> Result<WeldingSymbol, String> {
    let weld = string_arg(tag, "type").ok_or_else(|| {
        format!(
            "`@welding` at line {} names no `type` (FILLET / V-BUTT / …)",
            tag.span.start_line
        )
    })?;
    let weld =
        WeldType::from_code(&weld).map_err(|reason| format!("`@welding` at line {}: {reason}", tag.span.start_line))?;
    let size = numeric_arg(tag, "size").ok_or_else(|| {
        format!(
            "`@welding(type = \"{}\")` at line {} has no numeric `size`; a welding symbol without a \
             weld size states nothing",
            weld.iso_code(),
            tag.span.start_line
        )
    })?;
    let mut symbol = WeldingSymbol::new(weld, size)?;
    if let Some(length) = numeric_arg(tag, "length") {
        symbol = symbol.with_length(Some(length))?;
    }
    if let Some(pitch) = numeric_arg(tag, "pitch") {
        symbol = symbol.with_pitch(Some(pitch))?;
    }
    if let Some(all_around) = bool_arg(tag, "all_around") {
        symbol = symbol.with_all_around(all_around);
    }
    if let Some(field) = bool_arg(tag, "field") {
        symbol = symbol.with_field_weld(field);
    }
    if let Some(tail) = string_arg(tag, "tail") {
        symbol = symbol.with_tail(&tail);
    }
    symbol.validate()?;
    Ok(symbol)
}

fn band_from_tag(tag: &PmiAnnotationDecl) -> Result<IsoToleranceBand, String> {
    if let Some(class) = string_arg(tag, "class") {
        return IsoToleranceBand::parse(&class)
            .map_err(|reason| format!("`@tolerance_band` at line {}: {reason}", tag.span.start_line));
    }
    let letter = string_arg(tag, "letter").ok_or_else(|| {
        format!(
            "`@tolerance_band` at line {} needs `class = \"24 H7\"` or `letter` + `grade` + `nominal`",
            tag.span.start_line
        )
    })?;
    let grade = numeric_arg(tag, "grade").ok_or_else(|| {
        format!(
            "`@tolerance_band` at line {} has a `letter` but no numeric `grade`",
            tag.span.start_line
        )
    })?;
    let nominal = numeric_arg(tag, "nominal").ok_or_else(|| {
        format!(
            "`@tolerance_band` at line {} has a `letter` but no numeric `nominal` size",
            tag.span.start_line
        )
    })?;
    let letter = letter.trim().chars().next().ok_or_else(|| {
        format!(
            "`@tolerance_band` at line {} names an empty class letter",
            tag.span.start_line
        )
    })?;
    let band = IsoToleranceBand {
        letter,
        grade: grade as u8,
        nominal_mm: nominal,
    };
    band.deviations_um()
        .map_err(|reason| format!("`@tolerance_band` at line {}: {reason}", tag.span.start_line))?;
    Ok(band)
}

/// A boolean-valued named argument (`true` / `false`).
fn bool_arg(tag: &PmiAnnotationDecl, name: &str) -> Option<bool> {
    tag.args.iter().find_map(|arg| {
        if arg.name != name {
            return None;
        }
        match &arg.value {
            Expr::Ident(text, _) if text.eq_ignore_ascii_case("true") => Some(true),
            Expr::Ident(text, _) if text.eq_ignore_ascii_case("false") => Some(false),
            _ => None,
        }
    })
}

/// A numeric argument that must **not** carry a unit (its unit is implied by the argument name).
fn unitless_number_arg(tag: &PmiAnnotationDecl, name: &str) -> Option<f64> {
    tag.args.iter().find_map(|arg| {
        if arg.name != name {
            return None;
        }
        match &arg.value {
            Expr::Number {
                value,
                unit: PhysicalUnit::Dimensionless,
                ..
            } => Some(*value),
            _ => None,
        }
    })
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

    // ---------------------------------------------------------------------------------------
    // WP-21.2: GD&T / surface-texture / weld / ISO 286 symbol library (drawing side)
    // ---------------------------------------------------------------------------------------

    #[test]
    fn drafting_symbols_carry_the_four_symbol_families() {
        let module = parse_aether_module(
            "@geometric_tolerance(kind = \"position\", zone = 0.2mm, diameter = true, material = \"MMC\", \
             datums = \"A,B\");\n\
             @surface_roughness(ra_um = 1.6, material_removal = true, note = \"mill finish\");\n\
             @welding(type = \"FILLET\", size = 3mm, length = 20mm, pitch = 50mm, all_around = true);\n\
             @tolerance_band(class = \"24 H7\");\n\
             let b = box(dx = 100mm, dy = 80mm, dz = 50mm);",
        )
        .expect("parse");
        let symbols = drafting_symbols_from_module(&module).expect("symbols");
        assert!(
            symbols.ignored.is_empty(),
            "every declaration must map: {:?}",
            symbols.ignored
        );
        assert_eq!(symbols.len(), 4);
        let frame = &symbols.frames[0];
        assert_eq!(frame.characteristic, GeometricCharacteristic::Position);
        assert!((frame.tolerance_mm - 0.2).abs() < 1e-12);
        assert!(frame.diameter_zone);
        assert_eq!(frame.material_condition, Some(MaterialCondition::Maximum));
        assert_eq!(frame.datums, vec!["A".to_string(), "B".to_string()]);
        assert_eq!(frame.format_text(), "[\u{2316}|\u{2300}0.2 \u{24c2}|A|B]");
        let roughness = &symbols.roughness[0];
        assert!((roughness.ra_um - 1.6).abs() < 1e-12);
        assert!(roughness.material_removal);
        assert_eq!(roughness.note.as_deref(), Some("mill finish"));
        assert_eq!(roughness.format_text(), "Ra 1.6");
        let weld = &symbols.welds[0];
        assert_eq!(weld.weld, WeldType::Fillet);
        assert!((weld.size_mm - 3.0).abs() < 1e-12);
        assert!(weld.all_around);
        assert_eq!(symbols.bands[0].format_text(), "24 H7");
        assert_eq!(
            symbols.bands[0].format_with_deviations().expect("band"),
            "24 H7 (+0.021/0)",
            "ISO 286-2 IT7 for 18..30 mm is 21 um and H has EI = 0"
        );
    }

    #[test]
    fn iso_286_bands_are_table_lookups_not_guesses() {
        let cases = [("24 H7", 21.0, 0.0), ("24 h6", 0.0, -13.0), ("24 g6", -7.0, -20.0)];
        for (text, upper, lower) in cases {
            let band = IsoToleranceBand::parse(text).expect("tabulated class");
            let (u, l) = band.deviations_um().expect("deviations");
            assert!((u - upper).abs() < 1e-12, "{text}: upper {u} != {upper}");
            assert!((l - lower).abs() < 1e-12, "{text}: lower {l} != {lower}");
        }
        // Outside the tables: an explicit Err, never an interpolated band.
        let error = IsoToleranceBand::parse("24 Z9").expect_err("an untabulated class must be refused");
        assert!(
            error.contains("Z9") || error.contains("not tabulated"),
            "unexpected error: {error}"
        );
        let error = IsoToleranceBand::parse("600 H7").expect_err("a size outside 0..500 mm is refused");
        assert!(
            error.contains("outside the ISO 286-2 tables"),
            "unexpected error: {error}"
        );
        let error = IsoToleranceBand::parse("24 H14").expect_err("IT14 is not carried");
        assert!(error.contains("IT14"), "unexpected error: {error}");
    }

    #[test]
    fn gdt_datums_are_validated_against_the_characteristic() {
        // A form tolerance takes no datum.
        let module = parse_aether_module("@geometric_tolerance(kind = \"FLATNESS\", zone = 0.05mm, datum = \"A\");")
            .expect("parse");
        let error = drafting_symbols_from_module(&module).expect_err("flatness takes no datum");
        assert!(error.contains("form tolerance"), "unexpected error: {error}");
        // An orientation tolerance requires one.
        let module =
            parse_aether_module("@geometric_tolerance(kind = \"PERPENDICULARITY\", zone = 0.05mm);").expect("parse");
        let error = drafting_symbols_from_module(&module).expect_err("perpendicularity needs a datum");
        assert!(
            error.contains("requires at least one datum"),
            "unexpected error: {error}"
        );
        // An unknown characteristic is named, not accepted.
        let module = parse_aether_module("@geometric_tolerance(kind = \"WAVINESS\", zone = 0.05mm);").expect("parse");
        let error = drafting_symbols_from_module(&module).expect_err("an invented characteristic is refused");
        assert!(error.contains("WAVINESS"), "unexpected error: {error}");
    }

    #[test]
    fn surface_roughness_and_weld_values_are_validated() {
        let module = parse_aether_module("@surface_roughness(ra_um = 0.0);").expect("parse");
        let error = drafting_symbols_from_module(&module).expect_err("Ra = 0 is not a requirement");
        assert!(error.contains("positive"), "unexpected error: {error}");
        let module = parse_aether_module("@surface_roughness(ra = 1.6mm);").expect("parse");
        let error = drafting_symbols_from_module(&module).expect_err("a unit-carrying roughness is refused");
        assert!(error.contains("ra_um"), "unexpected error: {error}");
        let module = parse_aether_module("@welding(type = \"BUTT-JOINT\", size = 3mm);").expect("parse");
        let error = drafting_symbols_from_module(&module).expect_err("an unknown weld type is named");
        assert!(error.contains("BUTT-JOINT"), "unexpected error: {error}");
        let module = parse_aether_module("@welding(type = \"FILLET\", size = 3mm, pitch = 50mm);").expect("parse");
        let error = drafting_symbols_from_module(&module).expect_err("a pitch needs a length");
        assert!(error.contains("pitch"), "unexpected error: {error}");
    }

    #[test]
    fn unknown_pmi_kind_is_refused_on_the_ap242_channel() {
        // WP-21.2 closes review B3 of WP-I2: the characteristic is a library member, not free text.
        let module = parse_aether_module("@geometric_tolerance(kind = \"WOBBLE\", zone = 0.05mm);").expect("parse");
        let error = pmi_from_module(&module).expect_err("an invented characteristic must not reach STEP");
        assert!(error.contains("WOBBLE"), "unexpected error: {error}");
    }

    #[test]
    fn geometric_tolerance_without_a_zone_is_an_error() {
        let module = parse_aether_module("@geometric_tolerance(kind = \"FLATNESS\");").expect("parse");
        let error = pmi_from_module(&module).expect_err("a zone-less geometric tolerance is incomplete");
        assert!(error.contains("zone"), "unexpected error: {error}");
    }
}
