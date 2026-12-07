//! Sheet-metal feature API (register M13 / WP-I7).
//!
//! This is the product-level entry point for the M13 capability that used to be missing:
//!
//! * [`sheetmetal_flange`] — a real bent sheet-metal part: straight base leg, straight flange leg
//!   and a **true cylindrical bend** of inner radius `r`, driven by the K-factor.
//! * [`sheetmetal_plate`] — a flat blank (`sheetmetal_plate`).
//! * [`unfold_dxf`] — develop the part with the K-factor bend allowance and export a shop-ready DXF
//!   that carries native dimensions and labelled bend lines.
//!
//! Every entry point validates the engineering parameters (`t > 0`, `r >= 0`, `0 < θ <= 180°`,
//! `0 <= K <= 1`) and returns an `Err` naming the offending value instead of building a physically
//! meaningless body.
//!
//! ## Flange geometry / conventions
//!
//! [`sheetmetal_flange`] builds a symmetric L-bracket: the base leg and the flange leg are both
//! `length_mm` long (measured as **straight** lengths from the bend tangent points) and the strip is
//! `width_mm` wide. The developed flat length is therefore
//! `develop_length = length + length + BA`, with `BA = θ·(r + K·t)` — the same closed form the flat
//! pattern and the test use.

use aether_kernel::brep::BRepSolid;
use aether_kernel::sheetmetal::{build_flat_plate_solid, build_l_bend_solid, SheetMetalBendSpec, SheetMetalFlatBlank};

use crate::sheetmetal_3d::{EdgeFlangeSpec, SheetMetal3DPart};
use crate::sheetmetal_dxf::{SheetMetalFlatPattern, SheetMetalRule};

/// Result of a real sheet-metal bend feature.
#[derive(Debug, Clone)]
pub struct SheetMetalBentPart {
    pub spec: SheetMetalBendSpec,
    /// Folded 3-D body (exact B-Rep with a cylindrical bend; STEP exports `MANIFOLD_SOLID_BREP`).
    pub solid: BRepSolid,
    /// Developed blank (2-D flat pattern).
    pub flat: SheetMetalFlatPattern,
    /// Closed-form flat blank of the bend.
    pub blank: SheetMetalFlatBlank,
    /// Shop-ready DXF of the flat pattern (native `DIMENSION` entities + bend lines).
    pub dxf: String,
}

impl SheetMetalBentPart {
    /// Developed (flat) length: straight segments plus the K-factor bend allowance.
    pub fn develop_length_mm(&self) -> f64 {
        self.spec.develop_length_mm()
    }

    /// K-factor bend allowance `BA = θ·(r + K·t)` in mm.
    pub fn bend_allowance_mm(&self) -> f64 {
        self.spec.bend_allowance_mm()
    }

    /// Number of bend lines on the developed blank (one per bend).
    pub fn bend_line_count(&self) -> usize {
        self.flat.bend_lines.len()
    }

    /// Number of native `DIMENSION` entities in the generated DXF.
    pub fn dxf_dimension_count(&self) -> usize {
        self.dxf.matches("0\nDIMENSION\n").count()
    }
}

/// Build the flat pattern / DXF of one bend specification without generating the 3-D body.
fn flat_pattern_of(
    spec: &SheetMetalBendSpec,
    part_name: &str,
) -> Result<(SheetMetalFlatPattern, SheetMetalFlatBlank), String> {
    spec.validate()?;
    let blank = SheetMetalFlatBlank::from_spec(spec)?;
    // Reuse the assembly part model so the flat pattern and the 3-D body can never disagree about
    // the bend parameters: both are derived from the same `SheetMetalRule` + `EdgeFlangeSpec`.
    let rule = SheetMetalRule {
        thickness_mm: spec.thickness_mm,
        inner_bend_radius_mm: spec.bend_radius_mm,
        k_factor: spec.k_factor,
        relief_width_mm: 0.0,
        relief_depth_mm: 0.0,
    };
    rule.validate()?;
    let part = SheetMetal3DPart {
        name: part_name.to_string(),
        base_length_mm: spec.width_mm,
        base_width_mm: spec.leg_a_mm,
        rule,
        flanges: vec![EdgeFlangeSpec {
            edge_index: 0,
            length_mm: spec.leg_b_mm,
            bend_angle_deg: spec.bend_angle_deg,
        }],
        holes: vec![],
    };
    Ok((part.unfold_to_flat_pattern(), blank))
}

/// Real sheet-metal edge-flange feature: an L-shaped bent part with a true cylindrical bend.
///
/// Parameters (the M13 signature):
/// * `thickness` — sheet thickness `t`, mm;
/// * `length` — straight leg length of **both** legs (base and flange), mm;
/// * `bend_radius` — **inner** bend radius `r`, mm (0 = sharp bend);
/// * `bend_angle` — bend angle in degrees, `(0, 180]`;
/// * `k_factor` — neutral-axis K-factor, `[0, 1]`.
///
/// The strip width equals `length`. Invalid parameters are an `Err`.
pub fn sheetmetal_flange(
    thickness: f64,
    length: f64,
    bend_radius: f64,
    bend_angle: f64,
    k_factor: f64,
) -> Result<SheetMetalBentPart, String> {
    let spec = SheetMetalBendSpec {
        thickness_mm: thickness,
        leg_a_mm: length,
        leg_b_mm: length,
        width_mm: length,
        bend_radius_mm: bend_radius,
        bend_angle_deg: bend_angle,
        k_factor,
    };
    spec.validate()?;
    let solid = build_l_bend_solid(&spec)?;
    let (flat, blank) = flat_pattern_of(&spec, "SheetMetalFlange")?;
    let dxf = flat.export_to_laser_dxf();
    Ok(SheetMetalBentPart {
        dxf,
        flat,
        blank,
        solid,
        spec,
    })
}

/// Flat sheet-metal blank (`sheetmetal_plate`): `thickness × length × width`, min corner at origin.
pub fn sheetmetal_plate(thickness: f64, length: f64, width: f64) -> Result<BRepSolid, String> {
    build_flat_plate_solid(thickness, length, width, "SheetMetalPlate")
}

/// Result of [`unfold_dxf`]: the developed blank and its shop DXF.
#[derive(Debug, Clone)]
pub struct SheetMetalUnfoldOutput {
    pub part_name: String,
    pub flat: SheetMetalFlatPattern,
    /// Overall developed length of the blank (mm).
    pub developed_length_mm: f64,
    /// The bend allowance used for every bend, in order (mm).
    pub bend_allowances_mm: Vec<f64>,
    /// Total developed length of a single-bend part: straight segments + BA (`None` for
    /// multi-bend parts, whose developed length is read off the contour instead).
    pub single_bend_developed_length_mm: Option<f64>,
    pub dxf: String,
    pub dimensions: Vec<(String, f64)>,
}

/// Develop a sheet-metal part into a flat pattern and export the shop DXF.
///
/// This is the real implementation behind the register-M13 `unfold_dxf`: the previous product
/// behaviour was a no-op whose DXF payload was 0 bytes.
pub fn unfold_dxf(part: &SheetMetal3DPart) -> Result<SheetMetalUnfoldOutput, String> {
    part.rule.validate()?;
    if part.flanges.is_empty() {
        return Err(
            "unfold_dxf: the part has no edge flange, so there is no bend to develop (a flat \
             `sheetmetal_plate` needs no unfold; add a `sheetmetal_flange`/`EdgeFlangeSpec` first)"
                .to_string(),
        );
    }
    for fl in &part.flanges {
        if !fl.bend_angle_deg.is_finite() || fl.bend_angle_deg == 0.0 || fl.bend_angle_deg.abs() > 180.0 {
            return Err(format!(
                "unfold_dxf: bend angle must lie in (0, 180] degrees (a negative angle folds the \
                 other way and is developed with its absolute value), got {} deg",
                fl.bend_angle_deg
            ));
        }
        if !fl.length_mm.is_finite() || fl.length_mm <= 0.0 {
            return Err(format!(
                "unfold_dxf: flange length must be a finite positive dimension, got {} mm",
                fl.length_mm
            ));
        }
        if !(0..=3).contains(&fl.edge_index) {
            return Err(format!(
                "unfold_dxf: edge_index must be 0..=3 (bottom/right/top/left of the base \
                 rectangle), got {}",
                fl.edge_index
            ));
        }
    }
    let flat = part.unfold_to_flat_pattern();
    let developed_length_mm = flat.developed_length_mm();
    let bend_allowances_mm: Vec<f64> = part
        .flanges
        .iter()
        .map(|fl| part.rule.bend_allowance(fl.bend_angle_deg.abs()))
        .collect();
    let single_bend_developed_length_mm = if part.flanges.len() == 1 {
        let fl = &part.flanges[0];
        let base_leg = match fl.edge_index {
            0 | 2 => part.base_width_mm,
            _ => part.base_length_mm,
        };
        Some(base_leg + fl.length_mm + bend_allowances_mm[0])
    } else {
        None
    };
    let dimensions = flat
        .shop_dimensions()
        .into_iter()
        .map(|d| (d.label, d.value_mm))
        .collect::<Vec<_>>();
    let dxf = flat.export_to_laser_dxf();
    Ok(SheetMetalUnfoldOutput {
        part_name: part.name.clone(),
        flat,
        developed_length_mm,
        bend_allowances_mm,
        single_bend_developed_length_mm,
        dxf,
        dimensions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flange_feature_develops_with_the_k_factor() {
        let part = sheetmetal_flange(2.0, 50.0, 2.5, 90.0, 0.42).expect("flange");
        let ba = std::f64::consts::FRAC_PI_2 * (2.5 + 0.42 * 2.0);
        assert!((part.bend_allowance_mm() - ba).abs() < 1e-12);
        assert!((part.develop_length_mm() - (50.0 + 50.0 + ba)).abs() < 1e-12);
        assert_eq!(part.bend_line_count(), 1);
        assert!(part.dxf_dimension_count() >= 2);
        assert!(part.solid.is_watertight);
    }

    #[test]
    fn invalid_parameters_are_refused() {
        assert!(sheetmetal_flange(0.0, 50.0, 2.5, 90.0, 0.42).is_err(), "t = 0");
        assert!(sheetmetal_flange(-1.0, 50.0, 2.5, 90.0, 0.42).is_err(), "t < 0");
        assert!(sheetmetal_flange(2.0, 50.0, -1.0, 90.0, 0.42).is_err(), "r < 0");
        assert!(sheetmetal_flange(2.0, 50.0, 2.5, 0.0, 0.42).is_err(), "theta = 0");
        assert!(sheetmetal_flange(2.0, 50.0, 2.5, 181.0, 0.42).is_err(), "theta > 180");
        assert!(sheetmetal_flange(2.0, 50.0, 2.5, 90.0, -0.1).is_err(), "K < 0");
        assert!(sheetmetal_flange(2.0, 50.0, 2.5, 90.0, 1.1).is_err(), "K > 1");
        assert!(sheetmetal_plate(0.0, 10.0, 10.0).is_err(), "plate t = 0");
    }
}
