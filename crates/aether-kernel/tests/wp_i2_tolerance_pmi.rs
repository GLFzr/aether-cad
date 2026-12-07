//! WP-I2 / M09 / R56 — AP242 PMI entities and drawing tolerance text (kernel-level pin).
//!
//! The product surfaces are pinned in `crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs`; this file
//! pins the two kernel primitives the product delegates to:
//!
//! * `step_io::attach_ap242_pmi` — appends the model's PMI annotations to an AP242 payload and
//!   `step_io::census_step_pmi` counts them; the values must round-trip through the kernel's own
//!   STEP parser (a count that cannot be read back would only prove text was written).
//! * `hlr_drafting` — a dimension whose model parameter carries a tolerance prints the band in the
//!   DXF `DIMENSION`/`TEXT` payload; a nominal-only dimension prints no band.

use aether_contracts::GeometryKernelTrait;
use aether_kernel::brep::BRepSolid;
use aether_kernel::exact_brep::StepPmiAnnotation;
use aether_kernel::hlr_drafting::{AnalyticalHlrEngine, DimensionSeed, DimensionTolerance, DrawingSpec};
use aether_kernel::step_io::{attach_ap242_pmi, census_step_pmi};
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;

fn box_step() -> String {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    let bytes = kernel.write_step(handle).expect("analytic AP242 export");
    String::from_utf8(bytes).expect("STEP text is UTF-8")
}

fn plate() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    kernel.get_solid(handle).expect("stored solid").solid.clone()
}

fn pmi_annotations() -> Vec<StepPmiAnnotation> {
    vec![
        StepPmiAnnotation::DatumFeature {
            label: "A".into(),
            target_face_ids: vec![],
        },
        StepPmiAnnotation::GeometricTolerance {
            kind: "FLATNESS".into(),
            tolerance_zone_mm: 0.05,
            datum_refs: vec!["A".into()],
            target_face_ids: vec![],
        },
        StepPmiAnnotation::DimensionalSizeWithTolerance {
            name: "bore_d".into(),
            nominal_mm: 24.0,
            upper_dev_mm: 0.021,
            lower_dev_mm: -0.021,
            target_face_ids: vec![],
        },
    ]
}

/// `step_pmi_entities_count`: an AP242 export of a model with tolerance/GD&T carries countable
/// PMI entities whose values equal the model's tolerance; a nominal-only model carries none.
#[test]
fn step_pmi_entities_count() {
    let plain = box_step();
    assert_eq!(
        census_step_pmi(&plain).total,
        0,
        "a model without a declared tolerance/GD&T must not get a fabricated PMI entity (action 3)"
    );

    // No annotations -> the payload is returned byte-identical: the "no tolerance" path cannot
    // accidentally annotate an export.
    assert_eq!(attach_ap242_pmi(&plain, &[]).expect("empty PMI is a no-op"), plain);

    let annotated = attach_ap242_pmi(&plain, &pmi_annotations()).expect("PMI attachment");
    let census = census_step_pmi(&annotated);
    println!("[WP-I2] STEP PMI census = {census:?}");
    assert_eq!(census.datum_features, 1, "DATUM_FEATURE count");
    assert_eq!(census.geometric_tolerances, 1, "GEOMETRIC_TOLERANCE count");
    assert_eq!(census.dimensional_sizes, 1, "DIMENSIONAL_SIZE_WITH_PATH count");
    assert_eq!(
        census.total, 3,
        "PMI entity count must be >= 1 and exact for this fixture"
    );
    assert!(
        annotated.contains("DIMENSIONAL_SIZE_WITH_PATH('bore_d'"),
        "the PMI entity must name the model parameter it came from"
    );
    assert!(
        annotated.contains("GEOMETRIC_TOLERANCE('FLATNESS'"),
        "the GD&T tag must become a GEOMETRIC_TOLERANCE entity"
    );
    assert!(
        annotated.contains("DATUM_FEATURE('A'"),
        "the datum tag must become a DATUM_FEATURE entity"
    );

    // The values must be readable back: count-only would not prove the tolerance data survived.
    let reparsed = StepPart21Parser::parse_stp_to_solid(&annotated).expect("the annotated AP242 payload must parse");
    assert_eq!(
        reparsed.pmi_annotations.len(),
        3,
        "all three entities must be parsed back"
    );
    let size = reparsed
        .pmi_annotations
        .iter()
        .find_map(|annotation| match annotation {
            StepPmiAnnotation::DimensionalSizeWithTolerance {
                name,
                nominal_mm,
                upper_dev_mm,
                lower_dev_mm,
                ..
            } if name == "bore_d" => Some((*nominal_mm, *upper_dev_mm, *lower_dev_mm)),
            _ => None,
        })
        .expect("the dimensional size must round-trip with its parameter name");
    assert!((size.0 - 24.0).abs() < 1e-9, "nominal round-trip: {}", size.0);
    assert!((size.1 - 0.021).abs() < 1e-9, "upper deviation round-trip: {}", size.1);
    assert!((size.2 + 0.021).abs() < 1e-9, "lower deviation round-trip: {}", size.2);

    // The geometry is untouched by the annotation: the re-parsed exact body is still the box.
    assert_eq!(
        reparsed.faces.len(),
        6,
        "the PMI entities must not disturb the 6-face box geometry"
    );
}

/// A non-AP242 payload cannot carry PMI: refusing is the honest answer (the entity names would
/// not be supported by the declared schema).
#[test]
fn pmi_is_refused_on_a_non_ap242_payload() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    let solid = kernel.get_solid(handle).expect("stored solid").solid.clone();
    let mut writer = aether_kernel::step_io::StepPart21Writer::new(false);
    let ap214 =
        String::from_utf8(writer.compile_brep_solid_to_stp_string(&solid).into_bytes()).expect("STEP text is UTF-8");
    let error = attach_ap242_pmi(&ap214, &pmi_annotations()).expect_err("AP214 must be refused");
    assert!(error.contains("AP242"), "unexpected error: {error}");
}

/// `drawing_dimension_carries_tolerance`: the DXF dimension text carries the band of the model
/// tolerance, and a nominal-only dimension carries none.
#[test]
fn drawing_dimension_carries_tolerance() {
    let solid = plate();
    let seeds = vec![
        DimensionSeed::parameter("L", 120.0),
        DimensionSeed::parameter_with_tolerance("W", 90.0, DimensionTolerance::symmetric(0.02)),
        DimensionSeed::parameter_with_tolerance(
            "T",
            40.0,
            DimensionTolerance::new(0.05, 0.0).expect("unilateral band"),
        ),
    ];
    let spec = DrawingSpec {
        part_name: "WP-I2-TOL-PLATE".into(),
        ..DrawingSpec::default()
    };
    let export = AnalyticalHlrEngine::export_drawing_dxf(&solid, &seeds, &spec);
    let dxf = &export.text;

    // Every seed was anchored to a measured 3D quantity (otherwise there would be nothing to
    // inspect below; the matcher reports residual so this is checkable).
    assert_eq!(
        export.dimension_report.dimensions.len(),
        3,
        "all three dimensions must be drawn"
    );
    assert!(export.dimension_report.unmatched_seeds.is_empty());

    // Symmetric ±0.02 on the 90 mm width: the DXF text carries `%%p0.02` (the DXF R2000 plus/minus
    // control code) next to the nominal value.
    assert!(
        dxf.contains("90 %%p0.02"),
        "the DXF dimension text must carry the symmetric tolerance band; dimension texts were:\n{}",
        dxf.lines()
            .filter(|line| line.contains("%%p") || line.contains("90") || line.contains("120"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    // Unilateral +0.05/0 band on the 40 mm thickness.
    assert!(
        dxf.contains("40 +0.05/0"),
        "the DXF dimension text must carry the unilateral tolerance band"
    );
    // The nominal-only 120 mm length must NOT get a fabricated band.
    let line_with_120: Vec<&str> = dxf.lines().filter(|line| line.trim() == "120").collect();
    assert!(
        !line_with_120.is_empty(),
        "the nominal-only dimension text must be a bare `120` (no tolerance was declared on L)"
    );

    // The dimension report exposes the same band so a caller can verify without re-parsing DXF.
    let width = export
        .dimension_report
        .dimensions
        .iter()
        .find(|dimension| dimension.label == "W")
        .expect("the W dimension");
    assert_eq!(width.tolerance, Some(DimensionTolerance::symmetric(0.02)));
    assert_eq!(width.tolerance.unwrap().format_text(), "±0.02");

    // The SVG channel prints the Unicode band.
    let svg = AnalyticalHlrEngine::export_drawing_svg(&solid, &seeds, &spec);
    assert!(
        svg.text.contains("90 ±0.02"),
        "the SVG dimension text must carry the Unicode tolerance band"
    );
}

/// A nominal-only drawing still contains no tolerance glyph: "no tolerance" is not a zero band.
#[test]
fn drawing_without_tolerance_has_no_band_text() {
    let solid = plate();
    let seeds = vec![
        DimensionSeed::parameter("L", 120.0),
        DimensionSeed::parameter("W", 90.0),
        DimensionSeed::parameter("T", 40.0),
    ];
    let export = AnalyticalHlrEngine::export_drawing_dxf(&solid, &seeds, &DrawingSpec::default());
    assert!(
        !export.text.contains("%%p"),
        "no plus/minus control code may be written"
    );
    assert!(!export.text.contains("±"), "no Unicode plus/minus may be written");
    assert!(export
        .dimension_report
        .dimensions
        .iter()
        .all(|dimension| dimension.tolerance.is_none()));
}

/// Invalid band values are refused before anything is printed.
#[test]
fn invalid_dimension_tolerance_is_refused() {
    assert!(
        DimensionTolerance::new(0.01, 0.02).is_err(),
        "upper < lower must be refused"
    );
    assert!(
        DimensionTolerance::new(f64::INFINITY, 0.0).is_err(),
        "non-finite must be refused"
    );
    assert!(DimensionTolerance::new(f64::NAN, 0.0).is_err(), "NaN must be refused");
}
