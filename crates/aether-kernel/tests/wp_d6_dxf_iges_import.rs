//! WP-D6 / M05-M26: DXF and IGES drawing import at the kernel level.
//!
//! The product gates live in `crates/aether-app/tests/wp_d6_dxf_iges_import.rs` (they go through
//! `POST /api/import/dxf` / `/api/import/igs`); this file pins the reader semantics the product
//! gates rely on, and proves the one thing the readers promise but the HTTP response only describes:
//! that an imported profile really is **extrudable** — the L-shaped DXF profile is swept into a solid
//! and its volume is compared to `area × height` in closed form.
//!
//! Fixtures come from `docs/evidence/waves/WP-D6/fixtures/`; `generate.py` next to them is their
//! provenance and prints the same closed-form expectations asserted here.

use std::path::PathBuf;

use aether_kernel::brep::extrude_polygon_brep;
use aether_kernel::dxf_import::{import_dxf_profile, DxfImportOptions};
use aether_kernel::iges_import::import_iges_curves;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-D6/fixtures")
}

fn read_fixture(name: &str) -> String {
    let path = fixtures_dir().join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("fixture `{}` could not be read ({}): {error}", path.display(), name))
}

/// Exactness gate: absolute 1e-6 mm², as the WP-D6 acceptance criterion states.
const AREA_TOL_MM2: f64 = 1e-6;

#[test]
fn dxf_plate_with_hole_fixture_has_two_loops_and_exact_area() {
    let report = import_dxf_profile(&read_fixture("plate_with_hole.dxf")).expect("the plate fixture must import");
    assert_eq!(report.profile_count(), 2, "one rectangle + one circle");
    assert_eq!(report.profile.region_count, 1);
    assert_eq!(report.profile.hole_count, 1);
    assert_eq!(report.entity_counts["LINE"], 4);
    assert_eq!(report.entity_counts["CIRCLE"], 1);
    assert_eq!(report.units_source, "declared");
    assert_eq!(report.length_scale_to_mm, 1.0);
    let expected = 8000.0 - std::f64::consts::PI * 100.0;
    assert!(
        (report.profile.net_area_mm2 - expected).abs() <= AREA_TOL_MM2,
        "plate area {} != {} (delta {:.3e})",
        report.profile.net_area_mm2,
        expected,
        (report.profile.net_area_mm2 - expected).abs()
    );
    assert_eq!(report.profile.bbox_min, [0.0, 0.0]);
    assert_eq!(report.profile.bbox_max, [100.0, 80.0]);
    assert_eq!(report.profile.extrusion_profiles.len(), 1);
    assert_eq!(report.profile.extrusion_profiles[0].holes.len(), 1);
    assert!(report.profile.closure_gap_max_mm <= 1e-9);
}

#[test]
fn dxf_half_disc_arc_area_is_exact() {
    let report = import_dxf_profile(&read_fixture("half_disc.dxf")).expect("the semicircle fixture must import");
    assert_eq!(report.profile_count(), 1);
    assert_eq!(report.entity_counts["ARC"], 1);
    let expected = std::f64::consts::PI * 200.0;
    assert!(
        (report.profile.net_area_mm2 - expected).abs() <= AREA_TOL_MM2,
        "semicircle area {} != {} (a chord polygon would under-report it)",
        report.profile.net_area_mm2,
        expected
    );
    // The bbox is exact too: an arc's box is not its endpoints' box.
    assert_eq!(report.profile.bbox_min, [-20.0, 0.0]);
    assert_eq!(report.profile.bbox_max, [20.0, 20.0]);
}

#[test]
fn dxf_l_shape_lwpolyline_area_is_exact() {
    let report = import_dxf_profile(&read_fixture("l_shape.dxf")).expect("the L-shape fixture must import");
    assert_eq!(report.profile_count(), 1);
    assert_eq!(report.entity_counts["LWPOLYLINE"], 1);
    assert_eq!(report.profile.net_area_mm2, 1600.0);
    // Closed LWPOLYLINE: 6 vertices -> 6 spans.
    assert_eq!(report.entities[0].segment_count, 6);
    assert_eq!(report.profile.extrusion_profiles[0].outer.len(), 7);
}

#[test]
fn dxf_open_chain_and_bowtie_are_refused() {
    let open = import_dxf_profile(&read_fixture("open_chain.dxf")).expect_err("an open chain must be refused");
    assert!(open.contains("closed profile"), "open chain error: {open}");
    assert!(open.contains("80"), "the refusal must quote the measured gap: {open}");

    let bowtie = import_dxf_profile(&read_fixture("bowtie.dxf")).expect_err("a bow-tie must be refused");
    assert!(bowtie.contains("crosses itself"), "bow-tie error: {bowtie}");
    assert!(
        bowtie.contains("5.000000"),
        "the refusal must quote the crossing point: {bowtie}"
    );

    assert!(import_dxf_profile(&read_fixture("garbage.dxf")).is_err());
}

#[test]
fn dxf_layer_filter_lets_a_two_layer_drawing_import_its_outline() {
    // The plate fixture's own layers are all `OUTLINE`; adding a centre line on another layer makes
    // the unfiltered read leave a loose end, which the layer filter removes.
    let text = read_fixture("plate_with_hole.dxf").replace(
        "0\nENDSEC\n0\nEOF\n",
        "0\nLINE\n8\nCENTER\n10\n-5.0\n20\n40.0\n11\n105.0\n21\n40.0\n0\nENDSEC\n0\nEOF\n",
    );
    let error = import_dxf_profile(&text).expect_err("the unfiltered drawing must be refused");
    assert!(error.contains("do not close"), "unfiltered error: {error}");
    let report = import_dxf_profile_with_layers(&text, vec!["OUTLINE"]);
    assert_eq!(report.profile_count(), 2);
    assert_eq!(report.skipped_layer_entity_count, 1);
}

fn import_dxf_profile_with_layers(text: &str, layers: Vec<&str>) -> aether_kernel::dxf_import::DxfImportReport {
    let options = DxfImportOptions {
        layers: Some(layers.into_iter().map(str::to_string).collect()),
        ..DxfImportOptions::default()
    };
    aether_kernel::dxf_import::import_dxf_profile_with_options(text, &options)
        .expect("the filtered profile must import")
}

#[test]
fn iges_fixture_curve_counts_and_transform() {
    let report = import_iges_curves(&read_fixture("rect_and_circle.igs")).expect("the IGES fixture must import");
    assert_eq!(report.curve_count, 10, "8 lines + 2 arcs");
    assert_eq!(report.line_count, 8);
    assert_eq!(report.arc_count, 2);
    assert_eq!(report.nurbs_curve_count, 0);
    assert_eq!(report.transformation_count, 1, "one type-124 matrix");
    assert_eq!(
        report.transformed_curve_count, 4,
        "the four lines of the placed rectangle"
    );
    assert_eq!(report.curve_count, report.curves.len());
    assert!(report.declaration_mismatch.is_none());

    // The transform really moved the second rectangle: the bbox now reaches x = 300.
    assert!(
        (report.bbox_max[0] - 300.0).abs() < 1e-9,
        "bbox_max.x = {}",
        report.bbox_max[0]
    );
    // The arcs are bounded conservatively (centre ± radius per axis), so the R10 circle at (0, 200)
    // sets the lower x bound to -10 rather than 0. The report says so via
    // `bbox_includes_control_polygons`-style disclosure for curves; here the bound is a circle hull.
    assert!(
        (report.bbox_min[0] + 10.0).abs() < 1e-9,
        "bbox_min.x = {}",
        report.bbox_min[0]
    );
    assert!((report.bbox_min[1] - 0.0).abs() < 1e-9);
    assert!(
        (report.bbox_max[1] - 210.0).abs() < 1e-9,
        "the R10 circle at y = 200 reaches 210"
    );

    assert_eq!(report.closed_loop_count(), 3, "two rectangles + one circle");
    let expected = 16000.0 + std::f64::consts::PI * 100.0;
    let area = report.area_mm2().expect("three closed loops give an area");
    assert!(
        (area - expected).abs() <= AREA_TOL_MM2,
        "IGES area {area} != {expected} (delta {:.3e})",
        (area - expected).abs()
    );
    // The two rectangles are the same profile written twice: one placed by the matrix.
    let mut areas: Vec<f64> = report
        .planar_profile
        .as_ref()
        .expect("planar profile")
        .loops
        .iter()
        .map(|loop_| loop_.area_mm2)
        .collect();
    areas.sort_by(|left, right| left.partial_cmp(right).unwrap());
    assert!((areas[0] - std::f64::consts::PI * 100.0).abs() <= AREA_TOL_MM2);
    assert_eq!(areas[1], 8000.0);
    assert_eq!(areas[2], 8000.0);
}

#[test]
fn iges_surfaces_only_and_garbage_are_refused() {
    let surfaces = import_iges_curves(&read_fixture("surfaces_only.igs"))
        .expect_err("a surface-only IGES has no curves to import");
    assert!(surfaces.contains("no supported curve"), "surface error: {surfaces}");
    assert!(
        surfaces.contains("128"),
        "the refusal must name the skipped type: {surfaces}"
    );

    let garbage = import_iges_curves(&read_fixture("garbage.igs")).expect_err("garbage must be refused");
    assert!(
        garbage.contains("80 columns") || garbage.contains("empty"),
        "garbage error: {garbage}"
    );
}

/// The reader's real promise: the profile it reports can be extruded, and the extruded volume is
/// the profile's area times the height.
#[test]
fn imported_profile_extrudes_to_area_times_height() {
    let report = import_dxf_profile(&read_fixture("l_shape.dxf")).expect("the L-shape fixture must import");
    let profile = &report.profile.extrusion_profiles[0];
    assert_eq!(profile.holes.len(), 0);
    let height = 25.0;
    let solid = extrude_polygon_brep(
        &profile.outer,
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        height,
        0.0,
        "dxf-profile",
    )
    .expect("the imported profile must extrude");
    let expected = report.profile.net_area_mm2 * height;
    let relative = (solid.volume_mm3 - expected).abs() / expected;
    println!(
        "[WP-D6] L-shape extrusion: volume {:.9} mm^3, area x height {:.9} mm^3, relative {:.3e}",
        solid.volume_mm3, expected, relative
    );
    assert!(
        relative <= 1e-6,
        "extruded volume {} != area x height {} (relative {relative:.3e})",
        solid.volume_mm3,
        expected
    );
}

/// The plate-with-hole profile keeps its hole in the extrudable form, so an extrusion can subtract it.
#[test]
fn imported_plate_profile_carries_its_hole_into_the_extrusion_form() {
    let report = import_dxf_profile(&read_fixture("plate_with_hole.dxf")).expect("the plate fixture must import");
    let profile = &report.profile.extrusion_profiles[0];
    assert_eq!(profile.holes.len(), 1);
    // The hole polygon closes on itself and is wound opposite to the outer boundary.
    let hole = &profile.holes[0];
    assert_eq!(hole.first(), hole.last());
    let mut outer_signed = 0.0;
    for index in 0..profile.outer.len() - 1 {
        outer_signed += profile.outer[index][0] * profile.outer[index + 1][1]
            - profile.outer[index + 1][0] * profile.outer[index][1];
    }
    let mut hole_signed = 0.0;
    for index in 0..hole.len() - 1 {
        hole_signed += hole[index][0] * hole[index + 1][1] - hole[index + 1][0] * hole[index][1];
    }
    assert!(outer_signed > 0.0, "the outer boundary must be counter clockwise");
    assert!(hole_signed < 0.0, "the hole must be clockwise");
}
