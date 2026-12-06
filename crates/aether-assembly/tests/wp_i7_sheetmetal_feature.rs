//! WP-I7 (M13) — sheet-metal **feature** API: real flange / plate / unfold_dxf entry points.
//!
//! These tests cover the product-level API added by WP-I7 ([`aether_assembly::sheetmetal`]). They
//! are kept in a separate file from the three completion-criteria tests because they reference the
//! new API (which does not exist on the pre-WP-I7 baseline), while the criteria tests deliberately
//! compile against the old API so their proven-red is a runtime failure.

use aether_assembly::sheetmetal::{sheetmetal_flange, sheetmetal_plate, unfold_dxf};
use aether_assembly::sheetmetal_3d::{EdgeFlangeSpec, SheetMetal3DPart};
use aether_assembly::sheetmetal_dxf::SheetMetalRule;
use aether_kernel::brep::AnalyticalSurface;

fn rel_err(actual: f64, expected: f64) -> f64 {
    (actual - expected).abs() / expected.abs().max(1e-12)
}

/// `sheetmetal_flange(thickness, length, bend_radius, bend_angle, k_factor)` must produce a real
/// bent part: cylindrical bend zone, K-factor developed length, and a DXF with dimensions.
#[test]
fn sheetmetal_flange_feature_is_real() {
    let part = sheetmetal_flange(2.0, 50.0, 2.5, 90.0, 0.42).expect("flange feature");
    // BA = (π/2)·(2.5 + 0.42·2) = 5.246459731494954 mm; symmetric legs 50 + 50.
    let ba = std::f64::consts::FRAC_PI_2 * (2.5 + 0.42 * 2.0);
    assert!((part.bend_allowance_mm() - ba).abs() <= 1e-12);
    assert!((part.develop_length_mm() - (50.0 + 50.0 + ba)).abs() <= 1e-12);
    assert_eq!(part.bend_line_count(), 1);
    assert!(
        part.dxf_dimension_count() >= 2,
        "the feature DXF must carry native dimensions"
    );
    assert!(part.solid.is_watertight);
    let cylinder_radii: Vec<f64> = part
        .solid
        .faces
        .iter()
        .filter_map(|f| match &f.surface {
            AnalyticalSurface::Cylinder { radius, .. } => Some(*radius),
            _ => None,
        })
        .collect();
    assert!(
        cylinder_radii.iter().any(|r| (*r - 2.5).abs() < 1e-9),
        "inner bend surface missing: {cylinder_radii:?}"
    );
    assert!(
        cylinder_radii.iter().any(|r| (*r - 4.5).abs() < 1e-9),
        "outer bend surface missing: {cylinder_radii:?}"
    );
    // Volume of the symmetric L: t·(50+50) + θ/2·((r+t)²−r²), times the strip width (= length).
    let area = 2.0 * 100.0 + 0.5 * std::f64::consts::FRAC_PI_2 * ((4.5_f64) * 4.5 - 2.5 * 2.5);
    let expected_volume = area * 50.0;
    assert!(
        rel_err(part.solid.volume_mm3, expected_volume) <= 1e-6,
        "volume {} != closed form {}",
        part.solid.volume_mm3,
        expected_volume
    );
}

/// `sheetmetal_plate` must be a flat, closed blank with the exact box volume.
#[test]
fn sheetmetal_plate_feature_is_a_real_blank() {
    let plate = sheetmetal_plate(2.0, 120.0, 80.0).expect("plate");
    assert!(plate.is_watertight);
    assert!((plate.volume_mm3 - 120.0 * 80.0 * 2.0).abs() < 1e-9);
    assert!(plate.surface_area_mm2 > 2.0 * 120.0 * 80.0);
    assert!(plate
        .faces
        .iter()
        .all(|f| matches!(f.surface, AnalyticalSurface::Plane { .. })));
    assert!(
        plate.exact_brep.is_some(),
        "the blank must export as MANIFOLD_SOLID_BREP"
    );
}

/// `unfold_dxf` must develop a part and return a DXF carrying dimensions and bend lines; the
/// developed length it reports must equal the closed form.
#[test]
fn unfold_dxf_matches_the_closed_form_and_has_dimensions() {
    let part = SheetMetal3DPart {
        name: "WP-I7-Unfold".into(),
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
    };
    let out = unfold_dxf(&part).expect("unfold_dxf must develop a real flat pattern");
    let ba = std::f64::consts::FRAC_PI_2 * (2.5 + 0.42 * 2.0);
    let expected = 100.0 + 25.0 + ba;
    println!(
        "unfold_dxf: developed = {:.15} mm (bbox {:.15}), single-bend closed form = {:.15} mm, BA = {:.15}",
        out.developed_length_mm,
        out.developed_length_mm,
        out.single_bend_developed_length_mm.unwrap(),
        out.bend_allowances_mm[0]
    );
    assert!(rel_err(out.developed_length_mm, expected) <= 1e-6);
    assert!(rel_err(out.single_bend_developed_length_mm.unwrap(), expected) <= 1e-6);
    assert!(rel_err(out.bend_allowances_mm[0], ba) <= 1e-12);
    assert!(out.dxf.matches("0\nDIMENSION\n").count() >= 2);
    assert_eq!(out.dxf.matches("BEND LINE").count(), 1);
    assert!(out.dimensions.len() >= 3, "overall length/width + one bend-line offset");
    assert!(out.dxf.len() > 1024);
    // A flat part has nothing to unfold: it must be an explicit error, not an empty DXF.
    let plate_part = SheetMetal3DPart {
        flanges: vec![],
        ..part.clone()
    };
    assert!(unfold_dxf(&plate_part).is_err(), "a part without bends must be refused");
}

/// Invalid engineering parameters must be explicit errors that name the value (M13 requires a real
/// capability, not a silently clamped or degenerate body).
#[test]
fn invalid_parameters_are_refused() {
    let cases: [(&str, Result<(), String>); 7] = [
        (
            "thickness <= 0",
            sheetmetal_flange(0.0, 50.0, 2.5, 90.0, 0.42).map(|_| ()),
        ),
        (
            "thickness < 0",
            sheetmetal_flange(-2.0, 50.0, 2.5, 90.0, 0.42).map(|_| ()),
        ),
        ("radius < 0", sheetmetal_flange(2.0, 50.0, -1.0, 90.0, 0.42).map(|_| ())),
        ("angle == 0", sheetmetal_flange(2.0, 50.0, 2.5, 0.0, 0.42).map(|_| ())),
        (
            "angle > 180",
            sheetmetal_flange(2.0, 50.0, 2.5, 180.5, 0.42).map(|_| ()),
        ),
        ("K < 0", sheetmetal_flange(2.0, 50.0, 2.5, 90.0, -0.1).map(|_| ())),
        ("K > 1", sheetmetal_flange(2.0, 50.0, 2.5, 90.0, 1.01).map(|_| ())),
    ];
    for (label, result) in cases {
        let err = result.expect_err(&format!("{label} must be refused"));
        println!("{label} -> Err: {err}");
        assert!(
            err.to_lowercase().contains("sheet metal"),
            "{label}: error must be explicit, got {err}"
        );
    }
    assert!(sheetmetal_plate(0.0, 10.0, 10.0).is_err(), "zero-thickness plate");
    assert!(sheetmetal_plate(1.0, 0.0, 10.0).is_err(), "zero-length plate");
    assert!(sheetmetal_plate(1.0, 10.0, -5.0).is_err(), "negative-width plate");
}
