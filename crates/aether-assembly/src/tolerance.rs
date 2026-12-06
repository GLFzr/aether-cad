//! WP-I2 / M09 / R56 — tolerance consumers that make the model snapshot *operational*.
//!
//! [`aether_lang::tolerance::ToleranceModel`] is the validated source of truth (nominal + signed
//! upper/lower deviations per parameter). This module consumes it for the two non-DFM
//! manufacturing questions the task calls out:
//!
//! * **worst-case clearance / interference** — an arithmetic plus/minus stack-up: the extreme
//!   gap over the tolerance band says whether two features can interfere at their worst limits.
//!   (A statistical RSS stack-up is *not* what a worst-case check means and is deliberately not
//!   offered here.)
//! * **inspection plan** — every toleranced parameter with its nominal, upper/lower deviation and
//!   the measurement method the band width demands. A ±0.002 mm band and a ±0.2 mm band cannot be
//!   verified with the same instrument; the plan names the instrument instead of pretending the
//!   cheap one will do.
//!
//! DFM feasibility (`DfmAuditor::audit_tolerance_feasibility`) lives in `dfm.rs` next to the
//! geometric rules it is combined with.

use aether_contracts::PhysicalUnit;
use aether_lang::tolerance::{ParameterTolerance, ToleranceDimension, ToleranceModel};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Worst-case clearance / interference stack-up
// ---------------------------------------------------------------------------

/// How one toleranced feature dimension enters the clearance equation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearanceContribution {
    /// Name of the toleranced `@param` that provides the deviation band.
    pub name: String,
    /// `+1.0` when a *larger* feature makes the gap larger (e.g. the hole diameter), `-1.0` when a
    /// larger feature makes the gap smaller (e.g. the shaft diameter). Any other value is an
    /// error: the sign is a modelling decision the caller has to state, not something to guess.
    pub sign: f64,
}

/// Per-contribution extreme deviation used by the stack-up (all values in mm).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearanceContributor {
    pub name: String,
    pub sign: f64,
    /// Smallest signed contribution of this feature to the gap (mm).
    pub min_contribution_mm: f64,
    /// Largest signed contribution of this feature to the gap (mm).
    pub max_contribution_mm: f64,
}

/// Result of an arithmetic worst-case clearance stack-up.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorstCaseClearance {
    pub nominal_clearance_mm: f64,
    /// Gap at the worst limit combination (the minimum possible clearance).
    pub min_clearance_mm: f64,
    /// Gap at the opposite limit combination.
    pub max_clearance_mm: f64,
    /// `max - min` — the full plus/minus swing the tolerances can add.
    pub worst_case_band_mm: f64,
    /// `true` when the minimum possible gap is negative: at the tolerance extremes the parts
    /// interfere, regardless of the nominal clearance looking positive.
    pub interference_possible: bool,
    pub contributors: Vec<ClearanceContributor>,
    /// Method statement so a reader cannot mistake this for a statistical (RSS) analysis.
    pub method: String,
}

/// Arithmetic worst-case stack-up of one clearance over the model's tolerance bands.
///
/// The gap is modelled as
/// `gap = nominal + Σ sign_i · deviation_i`, and the two extremes are evaluated independently
/// (all contributors at their worst limit simultaneously — the worst case, not a statistical
/// combination):
///
/// * `min = nominal + Σ ( sign_i > 0 ? lower_i : upper_i )`
/// * `max = nominal + Σ ( sign_i > 0 ? upper_i : lower_i )`
///
/// Every named contribution must correspond to a linear tolerance of the model; a name the model
/// does not tolerate is an `Err` instead of an implicit zero band (absence of a declared tolerance
/// is not evidence that a dimension is exact).
pub fn worst_case_clearance(
    nominal_clearance_mm: f64,
    model: &ToleranceModel,
    contributions: &[ClearanceContribution],
) -> Result<WorstCaseClearance, String> {
    if !nominal_clearance_mm.is_finite() {
        return Err(format!(
            "worst-case clearance: nominal clearance {nominal_clearance_mm} is not finite"
        ));
    }
    if contributions.is_empty() {
        return Err(
            "worst-case clearance: no tolerance contributions were given; a clearance with no \
             tolerated dimension has no band to stack up (refusing to report the nominal clearance \
             as if it were a worst case)"
                .to_string(),
        );
    }
    let mut seen: Vec<String> = Vec::new();
    let mut resolved: Vec<(f64, &ParameterTolerance)> = Vec::new();
    for contribution in contributions {
        if !(contribution.sign == 1.0 || contribution.sign == -1.0) {
            return Err(format!(
                "worst-case clearance: contribution '{}' has sign {}; the sign must be +1 (larger \
                 feature widens the gap) or -1 (larger feature narrows the gap)",
                contribution.name, contribution.sign
            ));
        }
        if seen.contains(&contribution.name) {
            return Err(format!(
                "worst-case clearance: contribution '{}' appears twice; a feature dimension enters \
                 the stack-up once",
                contribution.name
            ));
        }
        seen.push(contribution.name.clone());
        let Some(tolerance) = model.tolerance_of(&contribution.name) else {
            return Err(format!(
                "worst-case clearance: '{}' is not a toleranced parameter of the model. A dimension \
                 without a declared tolerance contributes no band here; refusing to assume it is \
                 exact",
                contribution.name
            ));
        };
        if tolerance.dimension != ToleranceDimension::Linear {
            return Err(format!(
                "worst-case clearance: '{}' carries an angular tolerance and cannot contribute a \
                 linear gap",
                contribution.name
            ));
        }
        resolved.push((contribution.sign, tolerance));
    }

    let mut min_clearance = nominal_clearance_mm;
    let mut max_clearance = nominal_clearance_mm;
    let mut contributors = Vec::with_capacity(resolved.len());
    for (sign, tolerance) in resolved {
        let (lower_mm, upper_mm) = (
            tolerance.lower_deviation_mm().ok_or_else(|| {
                format!(
                    "worst-case clearance: '{}' is not a linear length; no millimetre band exists",
                    tolerance.name
                )
            })?,
            tolerance.upper_deviation_mm().ok_or_else(|| {
                format!(
                    "worst-case clearance: '{}' is not a linear length; no millimetre band exists",
                    tolerance.name
                )
            })?,
        );
        // Increasing the gap: the smallest contribution is the lower deviation, the largest is the
        // upper one. Decreasing the gap: the order flips (sign = -1).
        let (min_contribution, max_contribution) = if sign > 0.0 {
            (lower_mm, upper_mm)
        } else {
            (-upper_mm, -lower_mm)
        };
        min_clearance += min_contribution;
        max_clearance += max_contribution;
        contributors.push(ClearanceContributor {
            name: tolerance.name.clone(),
            sign,
            min_contribution_mm: min_contribution,
            max_contribution_mm: max_contribution,
        });
    }

    Ok(WorstCaseClearance {
        nominal_clearance_mm,
        min_clearance_mm: min_clearance,
        max_clearance_mm: max_clearance,
        worst_case_band_mm: max_clearance - min_clearance,
        interference_possible: min_clearance < 0.0,
        contributors,
        method: "arithmetic worst-case (all contributors at their worst limit simultaneously); \
                 not a statistical/RSS stack-up"
            .to_string(),
    })
}

// ---------------------------------------------------------------------------
// Inspection plan
// ---------------------------------------------------------------------------

/// One row of the inspection plan: parameter / nominal / upper / lower / method.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectionRow {
    pub parameter: String,
    pub nominal: f64,
    pub unit: PhysicalUnit,
    pub upper_deviation: f64,
    pub lower_deviation: f64,
    /// `±0.02`, `+0.021/0`, ... — the same string the drawing prints.
    pub tolerance_band: String,
    pub upper_limit: f64,
    pub lower_limit: f64,
    /// Nominal in mm (`null` for angular tolerances, which are inspected in degrees).
    pub nominal_mm: Option<f64>,
    pub band_width_mm: Option<f64>,
    pub inspection_method: String,
    /// Why this method is the cheapest one that can resolve the band.
    pub method_basis: String,
    pub cost_class: String,
}

/// Build the inspection plan of a tolerance model.
///
/// Method choice is driven by the **band width**, in the same spirit as the DFM thresholds:
///
/// | band (mm) | method |
/// |---|---|
/// | `>= 0.2` | steel rule / vernier caliper, sampling |
/// | `0.05 ..= 0.2` | calibrated vernier caliper, sampling |
/// | `0.01 ..< 0.05` | outside micrometer / bore gauge (0.001 mm), sampling |
/// | `< 0.01` | CMM / air gauge, 100 % inspection (band below a hand tool's resolution) |
///
/// Angular tolerances are inspected with an angle gauge / CMM by default. A model with no
/// tolerance yields an empty plan (nothing to inspect), never a fabricated "pass" row.
pub fn inspection_plan(model: &ToleranceModel) -> Vec<InspectionRow> {
    model
        .parameters
        .iter()
        .map(|tolerance| {
            let (method, basis, cost) = inspection_method(tolerance);
            InspectionRow {
                parameter: tolerance.name.clone(),
                nominal: tolerance.nominal,
                unit: tolerance.unit,
                upper_deviation: tolerance.upper_deviation,
                lower_deviation: tolerance.lower_deviation,
                tolerance_band: tolerance.format_deviations(),
                upper_limit: tolerance.upper_limit(),
                lower_limit: tolerance.lower_limit(),
                nominal_mm: tolerance.nominal_mm(),
                band_width_mm: tolerance.band_width_mm(),
                inspection_method: method,
                method_basis: basis,
                cost_class: cost,
            }
        })
        .collect()
}

fn inspection_method(tolerance: &ParameterTolerance) -> (String, String, String) {
    if tolerance.dimension == ToleranceDimension::Angular {
        return (
            "angle gauge / CMM (angular)".to_string(),
            format!(
                "angular tolerance {} is inspected in {:?}; a linear instrument cannot verify it",
                tolerance.format_deviations(),
                tolerance.unit
            ),
            "standard".to_string(),
        );
    }
    let band = tolerance.band_width_mm().unwrap_or(f64::INFINITY);
    if band >= 0.2 {
        (
            "steel rule / vernier caliper (sampling)".to_string(),
            format!("band {band:.3} mm is wide enough for a general-purpose hand tool"),
            "general".to_string(),
        )
    } else if band >= 0.05 {
        (
            "calibrated vernier caliper (0.02 mm), sampling".to_string(),
            format!("band {band:.3} mm needs a calibrated caliper; a rule cannot resolve it"),
            "standard".to_string(),
        )
    } else if band >= 0.01 {
        (
            "outside micrometer / bore gauge (0.001 mm), sampling".to_string(),
            format!(
                "band {band:.3} mm needs a micrometer-class instrument; a caliper's 0.02 mm \
                 resolution cannot resolve it"
            ),
            "precision".to_string(),
        )
    } else {
        (
            "CMM / air gauge, 100 % inspection".to_string(),
            format!(
                "band {band:.3} mm is below the resolution of hand tools; it requires a metrology \
                 instrument and an in-process capability study"
            ),
            "high".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_lang::parser::parse_aether_module;

    fn model(source: &str) -> ToleranceModel {
        let module = parse_aether_module(source).expect("fixture must parse");
        ToleranceModel::from_module(&module).expect("fixture tolerance model must validate")
    }

    fn contributions(names: &[(&str, f64)]) -> Vec<ClearanceContribution> {
        names
            .iter()
            .map(|(name, sign)| ClearanceContribution {
                name: (*name).to_string(),
                sign: *sign,
            })
            .collect()
    }

    #[test]
    fn worst_case_clearance_uses_the_worst_limit_combination() {
        let model = model(
            "param hole_d: mm = 10.0mm +-0.02mm;\n\
             param shaft_d: mm = 9.9mm +-0.015mm;",
        );
        let stack =
            worst_case_clearance(0.1, &model, &contributions(&[("hole_d", 1.0), ("shaft_d", -1.0)])).expect("stack-up");
        assert!((stack.nominal_clearance_mm - 0.1).abs() < 1e-12);
        assert!(
            (stack.min_clearance_mm - 0.065).abs() < 1e-12,
            "min was {}",
            stack.min_clearance_mm
        );
        assert!(
            (stack.max_clearance_mm - 0.135).abs() < 1e-12,
            "max was {}",
            stack.max_clearance_mm
        );
        assert!((stack.worst_case_band_mm - 0.07).abs() < 1e-12);
        assert!(!stack.interference_possible);
    }

    #[test]
    fn worst_case_clearance_detects_possible_interference() {
        let model = model(
            "param hole_d: mm = 10.0mm +-0.02mm;\n\
             param shaft_d: mm = 9.99mm +-0.015mm;",
        );
        let stack = worst_case_clearance(0.01, &model, &contributions(&[("hole_d", 1.0), ("shaft_d", -1.0)]))
            .expect("stack-up");
        assert!(
            stack.interference_possible,
            "min clearance should be negative: {}",
            stack.min_clearance_mm
        );
        assert!(
            (stack.min_clearance_mm + 0.025).abs() < 1e-12,
            "min was {}",
            stack.min_clearance_mm
        );
    }

    #[test]
    fn worst_case_clearance_refuses_a_nominal_only_dimension() {
        let model = model("param hole_d: mm = 10.0mm +-0.02mm;\nparam shaft_d = 9.9mm;");
        let error = worst_case_clearance(0.1, &model, &contributions(&[("hole_d", 1.0), ("shaft_d", -1.0)]))
            .expect_err("a dimension without a tolerance must not be assumed exact");
        assert!(
            error.contains("not a toleranced parameter"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn worst_case_clearance_refuses_a_bad_sign() {
        let model = model("param hole_d: mm = 10.0mm +-0.02mm;");
        let error = worst_case_clearance(0.1, &model, &contributions(&[("hole_d", 0.5)]))
            .expect_err("the sign is a modelling decision; 0.5 is meaningless");
        assert!(error.contains("sign"), "unexpected error: {error}");
    }

    #[test]
    fn inspection_plan_rows_carry_method_for_each_band_width() {
        let model = model(
            "param coarse: mm = 10.0mm +-0.2mm;\n\
             param standard: mm = 10.0mm +-0.05mm;\n\
             param precise: mm = 10.0mm +-0.005mm;\n\
             param micro: mm = 10.0mm +-0.001mm;\n\
             param angle: deg = 45.0deg +-0.5deg;",
        );
        let plan = inspection_plan(&model);
        assert_eq!(plan.len(), 5);
        assert!(plan[0].inspection_method.contains("steel rule"), "{:?}", plan[0]);
        assert!(plan[1].inspection_method.contains("vernier caliper"), "{:?}", plan[1]);
        assert!(plan[2].inspection_method.contains("micrometer"), "{:?}", plan[2]);
        assert!(plan[3].inspection_method.contains("CMM"), "{:?}", plan[3]);
        assert!(plan[4].inspection_method.contains("angle"), "{:?}", plan[4]);
        assert_eq!(plan[3].tolerance_band, "±0.001");
        assert_eq!(plan[4].nominal_mm, None);
        assert_eq!(plan[3].cost_class, "high");
    }

    #[test]
    fn inspection_plan_is_empty_for_a_nominal_only_model() {
        let model = model("param x: mm = 10.0mm;");
        assert!(inspection_plan(&model).is_empty());
    }
}
