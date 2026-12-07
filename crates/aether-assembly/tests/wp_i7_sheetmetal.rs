//! WP-I7 (M13) — sheet metal: K-factor unfold, true cylindrical bend geometry, shop DXF.
//!
//! The register M13 defect was that `sheetmetal_flange` produced a flat plate (no bend, no K-factor,
//! no unfold) and `unfold_dxf` was a no-op whose DXF payload was 0 bytes.
//!
//! These three tests are the WP-I7 completion criteria. They deliberately use **only the pre-WP-I7
//! public API** (`SheetMetal3DPart` / `SheetMetalRule` / `EdgeFlangeSpec` /
//! `unfold_to_flat_pattern` / `export_to_laser_dxf`), so on the pre-fix baseline they compile and go
//! red by assertion — the proven-red evidence is a real runtime failure, not a compile error.

use aether_assembly::sheetmetal_3d::{EdgeFlangeSpec, SheetMetal3DPart};
use aether_assembly::sheetmetal_dxf::SheetMetalRule;
use aether_kernel::brep::{AnalyticalSurface, BRepSolid};
use aether_kernel::step_io::StepPart21Writer;
use nalgebra::Point2;

fn rel_err(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs().max(1e-12)
}

/// The canonical WP-I7 L-bracket:
/// * 80 mm × 100 mm base blank, 2 mm thick,
/// * one 25 mm straight flange on the bottom edge, bent 90° up,
/// * inner bend radius 2.5 mm, K-factor 0.42.
///
/// The base leg along the flange direction is `base_width_mm = 100 mm`, so the closed-form developed
/// length is `100 + 25 + BA`.
fn l_bracket() -> SheetMetal3DPart {
    SheetMetal3DPart {
        name: "WP-I7-L-Bracket".into(),
        base_length_mm: 80.0,
        base_width_mm: 100.0,
        rule: SheetMetalRule {
            thickness_mm: 2.0,
            inner_bend_radius_mm: 2.5,
            k_factor: 0.42,
            relief_width_mm: 2.0,
            relief_depth_mm: 3.0,
        },
        flanges: vec![EdgeFlangeSpec {
            edge_index: 0,
            length_mm: 25.0,
            bend_angle_deg: 90.0,
        }],
        holes: vec![],
    }
}

/// Closed-form bend allowance of the reference bracket: `BA = θ·(r + K·t)`.
fn reference_bend_allowance() -> f64 {
    // θ = 90° = π/2, r = 2.5 mm, K = 0.42, t = 2.0 mm.
    std::f64::consts::FRAC_PI_2 * (2.5 + 0.42 * 2.0)
}

/// Criterion 1 — `sheetmetal_unfold_matches_closed_form`
///
/// The developed length of the L-bracket must equal `leg_a + leg_b + BA` to 1e-6 relative
/// (register M13: the old unfold shortened the blank by exactly `r + t` = 4.5 mm).
///
/// Numeric reference:
/// * `BA = (π/2)·(2.5 + 0.42·2) = 5.246459731494954 mm`
/// * `developed = 100 + 25 + 5.246459731494954 = 130.24645973149495 mm`
/// * old baseline produced `100 + (25 − 2.5 − 2) + BA = 125.74645973149495 mm` → 4.5 mm short.
#[test]
fn sheetmetal_unfold_matches_closed_form() {
    let part = l_bracket();
    let flat = part.unfold_to_flat_pattern();
    let ba = reference_bend_allowance();
    let expected_developed = 100.0 + 25.0 + ba;

    // The contour is a rectangle; the flange direction is −Y, so the developed length is its
    // Y extent.
    let (mut y_min, mut y_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut x_min, mut x_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &flat.outer_contour_ccw {
        y_min = y_min.min(p.y);
        y_max = y_max.max(p.y);
        x_min = x_min.min(p.x);
        x_max = x_max.max(p.x);
    }
    let developed = y_max - y_min;
    println!("BA = {ba:.15} mm; developed (closed form) = {expected_developed:.15} mm; measured = {developed:.15} mm");
    assert!(
        rel_err(developed, expected_developed) <= 1e-6,
        "developed length {developed} mm != leg_a + leg_b + BA = {expected_developed} mm (rel err {})",
        rel_err(developed, expected_developed)
    );
    // The strip width (X extent) is untouched by the bend.
    assert!(
        (x_max - x_min - 80.0).abs() <= 1e-9,
        "strip width changed: {}",
        x_max - x_min
    );

    // The bend line sits on the bend-zone centreline: BA/2 beyond the base edge (y = 0).
    assert_eq!(flat.bend_lines.len(), 1, "one bend must develop one bend line");
    let bend_line = &flat.bend_lines[0];
    assert!(
        (bend_line.start.y + 0.5 * ba).abs() <= 1e-9,
        "bend line must be at y = -BA/2 = {}, got {}",
        -0.5 * ba,
        bend_line.start.y
    );
    assert!((bend_line.start.x - x_min).abs() <= 1e-9 && (bend_line.end.x - x_max).abs() <= 1e-9);
    // The developed length decomposes exactly into the two straight legs plus the bend zone.
    assert!(rel_err(developed, (100.0 - 0.5 * ba) + 25.0 + ba + 0.5 * ba) <= 1e-12);

    // The closed form is the K-factor rule itself, not a constant: a different K-factor and bend
    // angle must move the developed length by exactly the new BA.
    let mut second = l_bracket();
    second.rule.k_factor = 0.33;
    second.flanges[0].bend_angle_deg = 135.0;
    let flat2 = second.unfold_to_flat_pattern();
    let ba2 = std::f64::consts::PI * 0.75 * (2.5 + 0.33 * 2.0);
    let expected2 = 100.0 + 25.0 + ba2;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &flat2.outer_contour_ccw {
        lo = lo.min(p.y);
        hi = hi.max(p.y);
    }
    println!(
        "second case: BA = {ba2:.15} mm; developed = {:.15} mm; measured = {:.15} mm",
        expected2,
        hi - lo
    );
    assert!(
        rel_err(hi - lo, expected2) <= 1e-6,
        "135° / K=0.33 developed length {:.9} != {:.9}",
        hi - lo,
        expected2
    );
}

/// Criterion 2 — `sheetmetal_bend_geometry_is_manifold`
///
/// The folded body must be a real B-Rep: closed 2-manifold, a **cylindrical** bend surface of the
/// requested inner radius and `r + t` outer radius (not a faceted/ruled approximation), volume and
/// surface area equal to their closed forms to 1e-6, and a STEP export that is a true
/// `MANIFOLD_SOLID_BREP` with `CYLINDRICAL_SURFACE` entities — never a `FACETED_BREP`.
///
/// Numeric reference (t = 2, r = 2.5, θ = 90°, leg_a = 100, leg_b = 25, width = 80):
/// * cross-section area `A = t·(100 + 25) + θ/2·((r+t)² − r²) = 260.9955742875643 mm²`
/// * volume `V = A·80 = 20 879.645943005144 mm³`
/// * surface `S = 2A + 80·(2·100 + 2·25 + 2·2 + θ·((r+t) + r)) = 21 721.637091580273 mm²`
#[test]
fn sheetmetal_bend_geometry_is_manifold() {
    let part = l_bracket();
    let solid = part.build_folded_3d_base().expect("the folded L-bracket must build");
    assert!(solid.is_watertight, "the folded body must be a closed 2-manifold");

    // --- true cylindrical bend zone ----------------------------------------------------------
    let radii: Vec<f64> = solid
        .faces
        .iter()
        .filter_map(|f| match &f.surface {
            AnalyticalSurface::Cylinder { radius, .. } => Some(*radius),
            _ => None,
        })
        .collect();
    println!("cylindrical bend surfaces: {radii:?}");
    assert!(
        radii.iter().any(|r| (*r - 2.5).abs() < 1e-9),
        "the bend must carry the inner cylindrical surface R = 2.5 mm, got {radii:?}"
    );
    assert!(
        radii.iter().any(|r| (*r - 4.5).abs() < 1e-9),
        "the bend must carry the outer cylindrical surface R = r + t = 4.5 mm, got {radii:?}"
    );
    assert!(
        solid.exact_brep.is_some(),
        "an analytic B-Rep must be attached, otherwise STEP would fall back to FACETED_BREP"
    );

    // --- closed-form volume / area -----------------------------------------------------------
    let t = 2.0_f64;
    let r = 2.5_f64;
    let theta = std::f64::consts::FRAC_PI_2;
    let leg_a = 100.0_f64;
    let leg_b = 25.0_f64;
    let width = 80.0_f64;
    let area = t * (leg_a + leg_b) + 0.5 * theta * ((r + t) * (r + t) - r * r);
    let expected_volume = area * width;
    let expected_surface = 2.0 * area + width * (2.0 * leg_a + 2.0 * leg_b + 2.0 * t + theta * ((r + t) + r));
    println!(
        "volume closed form = {expected_volume:.9} mm^3, measured = {:.9}; area closed form = {expected_surface:.9} mm^2, measured = {:.9}",
        solid.volume_mm3, solid.surface_area_mm2
    );
    assert!(
        rel_err(solid.volume_mm3, expected_volume) <= 1e-6,
        "volume {} mm^3 != closed form {} mm^3 (rel {})",
        solid.volume_mm3,
        expected_volume,
        rel_err(solid.volume_mm3, expected_volume)
    );
    assert!(
        rel_err(solid.surface_area_mm2, expected_surface) <= 1e-6,
        "surface area {} mm^2 != closed form {} mm^2 (rel {})",
        solid.surface_area_mm2,
        expected_surface,
        rel_err(solid.surface_area_mm2, expected_surface)
    );

    // --- STEP: true MANIFOLD_SOLID_BREP, no faceted fallback ---------------------------------
    let mut writer = StepPart21Writer::new(false);
    let step = writer.compile_brep_solid_to_stp_string(&solid);
    let count = |needle: &str| step.matches(needle).count();
    let manifold = count("MANIFOLD_SOLID_BREP");
    let faceted = count("FACETED_BREP");
    let cylinders = count("CYLINDRICAL_SURFACE");
    let advanced_faces = count("ADVANCED_FACE");
    println!(
        "STEP: MANIFOLD_SOLID_BREP = {manifold}, FACETED_BREP = {faceted}, CYLINDRICAL_SURFACE = {cylinders}, ADVANCED_FACE = {advanced_faces}, bytes = {}",
        step.len()
    );
    assert!(manifold >= 1, "STEP must contain a MANIFOLD_SOLID_BREP");
    assert_eq!(
        faceted, 0,
        "STEP must not fall back to FACETED_BREP (the exact B-Rep exists)"
    );
    assert!(
        cylinders >= 2,
        "the bend zone must be written as CYLINDRICAL_SURFACE, got {cylinders}"
    );
    assert!(
        advanced_faces >= 8,
        "the exact B-Rep must be written as ADVANCED_FACE topology, got {advanced_faces}"
    );
    // The bend radius itself must be in the file, not just a generic cylinder.
    assert!(
        step.contains("2.5") || step.contains("2.500"),
        "inner bend radius missing from STEP"
    );
    assert!(
        step.contains("4.5") || step.contains("4.500"),
        "outer bend radius missing from STEP"
    );
}

/// Criterion 3 — `unfold_dxf_has_dimension_and_bend_lines`
///
/// The flat-pattern DXF must carry native `DIMENSION` entities (≥ 2) and exactly one labelled
/// `BEND LINE` per bend, on a bend layer, with the bend direction/angle/radius annotation.
#[test]
fn unfold_dxf_has_dimension_and_bend_lines() {
    let part = l_bracket();
    let flat = part.unfold_to_flat_pattern();
    let dxf = flat.export_to_laser_dxf();

    let dimension_count = dxf.matches("0\nDIMENSION\n").count();
    println!("DXF bytes = {}, DIMENSION entities = {dimension_count}", dxf.len());
    assert!(
        dxf.len() > 1024,
        "the DXF must be a real drawing, got {} bytes",
        dxf.len()
    );
    assert!(
        dimension_count >= 2,
        "the flat-pattern DXF must carry >= 2 native DIMENSION entities, got {dimension_count}"
    );
    // Every DIMENSION entity must reference its anonymous *D graphics block.
    assert!(
        dxf.contains("0\nSECTION\n2\nBLOCKS\n"),
        "DIMENSION entities need their BLOCKS section"
    );
    assert!(dxf.matches("0\nBLOCK\n").count() >= dimension_count);

    // --- bend lines --------------------------------------------------------------------------
    let bend_count = flat.bend_lines.len();
    let bend_labels = dxf.matches("BEND LINE").count();
    println!("bends = {bend_count}, BEND LINE labels = {bend_labels}");
    assert_eq!(bend_count, 1, "the reference bracket has one bend");
    assert_eq!(
        bend_labels, bend_count,
        "one labelled BEND LINE per bend, got {bend_labels}"
    );
    assert!(
        dxf.contains("BEND LINE UP 90.0 DEG R2.5"),
        "bend annotation must carry direction/angle/radius"
    );

    // Each bend is drawn as: the bend line itself + two perpendicular end ticks, on a bend layer.
    // Count them structurally: LINE entities whose layer group (8) is a bend layer.
    let mut line_entities_on_bend_layers = 0usize;
    for chunk in dxf
        .split(
            "0
LINE
",
        )
        .skip(1)
    {
        if chunk.starts_with(
            "8
BEND_UP
",
        ) || chunk.starts_with(
            "8
BEND_DOWN
",
        ) {
            line_entities_on_bend_layers += 1;
        }
    }
    println!("LINE entities on BEND_UP/BEND_DOWN = {line_entities_on_bend_layers}");
    assert_eq!(
        line_entities_on_bend_layers,
        3 * bend_count,
        "each bend must be one bend line plus two end ticks on a bend layer, got {line_entities_on_bend_layers}"
    );

    // Cut layers and a title block are still present (shop-ready drawing).
    assert!(dxf.contains("CUT_OUTER"));
    assert!(dxf.contains("CUT_INNER"));
    assert!(dxf.contains("AETHER-CAD FLAT PATTERN"));
    assert!(dxf.contains("UNITS: MM"));
}

/// Non-regression: the composed two-flange part (a hole and two bends) must still build a closed
/// body. It keeps the historical lofted material representation; only the single-bend case gets the
/// exact analytic B-Rep, and neither path may return a non-manifold body.
#[test]
fn compound_part_still_builds_watertight() {
    let part = SheetMetal3DPart {
        name: "WP-I7-Compound".into(),
        base_length_mm: 100.0,
        base_width_mm: 60.0,
        rule: SheetMetalRule {
            thickness_mm: 2.0,
            inner_bend_radius_mm: 2.5,
            k_factor: 0.42,
            relief_width_mm: 2.0,
            relief_depth_mm: 3.0,
        },
        flanges: vec![
            EdgeFlangeSpec {
                edge_index: 0,
                length_mm: 25.0,
                bend_angle_deg: 90.0,
            },
            EdgeFlangeSpec {
                edge_index: 1,
                length_mm: 20.0,
                bend_angle_deg: -90.0,
            },
        ],
        holes: vec![(Point2::new(50.0, 30.0), 6.0)],
    };
    let solid: BRepSolid = part.build_folded_3d_base().expect("compound part must build");
    assert!(solid.is_watertight);
}

#[cfg(test)]
mod helper_checks {
    /// The relative-error helper must be exact for identical values (guards a divide-by-zero
    /// style false pass in the assertions above).
    #[test]
    fn rel_err_is_zero_for_identical_values() {
        super::rel_err(130.24645973149495, 130.24645973149495);
        assert_eq!(super::rel_err(2.0, 2.0), 0.0);
    }
}
