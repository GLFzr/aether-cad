//! WP-D4 acceptance tests: minimum 2D drawing closure (register M06) and the HLR geometry fixes
//! (register A11).
//!
//! Four machine-checkable criteria live here (plus one structural guard):
//!
//! * `hlr_curved_edge_correct` — a cylindrical hole's circular rim appears as a *native* circle in
//!   the view that looks along its axis (and as an ellipse when the rim plane is oblique), with the
//!   count matching the analytic expectation; historically `hlr_drafting.rs` projected only
//!   `edge.start -> edge.end`, so a rim edge with `start == end` vanished and only hard-coded
//!   Z-axis circles were patched back in.
//! * `section_view_exists` — a real planar section (cut loops + hatch lines + A-A cutting line).
//! * `drawing_dims_match_3d_1e6` — every drawing dimension equals an independently re-measured 3D
//!   quantity within 1e-6, and the values are the model source values (`@param` / sketch seeds).
//! * `dxf_has_dimension_and_text` — the DXF carries native `DIMENSION` entities (>= 3) and `TEXT`
//!   entities including the part name.
//! * `view_layout_is_projection_aligned` — all three orthographic views share one scale and are
//!   third-angle aligned (register A11 "三视图固定偏移，非投影对正").
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::BRepSolid;
use aether_kernel::hlr_drafting::{
    AnalyticalHlrEngine, DimensionSeed, DrawingDimensionKind, DrawingSpec, HlrCurve2D, HlrLineLayer, HlrViewProjection,
    OrthoProjectionView, ViewBasis,
};
use aether_kernel::tessellator::HybridGeometryKernel;

/// 120 x 90 x 40 plate with one through hole along each axis. The three holes are placed so that
/// their cylinders do not intersect each other, which keeps the exact B-Rep topology clean enough
/// for an exact projection:
///
/// * Y-axis hole r = 8 at (x = 30, z = 10)  -> front view looks along it -> circle in the front view
/// * X-axis hole r = 6 at (y = 70, z = 30)  -> right view looks along it -> circle in the right view
/// * Z-axis hole r = 5 at (x = 90, y = 25)  -> top view looks along it   -> circle in the top view
fn plate_with_axis_holes() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    let mut handle = base;
    let tools: [(&str, f64, [f64; 3], [f64; 3], f64); 3] = [
        ("y_hole", 8.0, [30.0, -10.0, 10.0], [0.0, 1.0, 0.0], 110.0),
        ("x_hole", 6.0, [-10.0, 70.0, 30.0], [1.0, 0.0, 0.0], 140.0),
        ("z_hole", 5.0, [90.0, 25.0, -10.0], [0.0, 0.0, 1.0], 60.0),
    ];
    for (tag, radius, center, axis, height) in tools {
        let tool = kernel
            .create_cylinder(radius, height, center, axis, tag)
            .expect("cylinder tool");
        handle = kernel
            .boolean_op(handle, tool, ConstructiveOpKind::BooleanSubtract, tag)
            .expect("boolean subtract");
    }
    kernel.get_solid(handle).expect("final solid").solid.clone()
}

/// 100 x 70 x 30 plate with a single 45-degree through hole (axis (0, 1, 1)/sqrt2): its entry and
/// exit curves on the flat faces are true 3D ellipses (a circle of radius 4 cut obliquely by a 45
/// degree plane has semi-axes r/cos45 and r), which is what exercises the ellipse path.
fn plate_with_oblique_hole() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 70.0, 30.0, "oblique_plate").expect("box");
    // The cylinder primitive starts at `center` and extends `height` along the axis, so the base
    // must sit outside the plate below the bottom face for this to be a *through* hole: starting at
    // the plate mid-plane would make it a blind hole (its flat bottom rim is then a real hidden
    // edge, and only one entry/exit curve exists).
    let hole = kernel
        .create_cylinder(
            4.0,
            200.0,
            [
                50.0,
                35.0 - 50.0 * std::f64::consts::FRAC_1_SQRT_2,
                15.0 - 50.0 * std::f64::consts::FRAC_1_SQRT_2,
            ],
            [0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2],
            "oblique_hole",
        )
        .expect("oblique hole");
    let handle = kernel
        .boolean_op(base, hole, ConstructiveOpKind::BooleanSubtract, "oblique_cut")
        .expect("cut");
    kernel.get_solid(handle).expect("solid").solid.clone()
}

fn circles(view: &HlrViewProjection) -> Vec<(f64, f64, f64)> {
    view.curves
        .iter()
        .filter_map(|c| match c {
            HlrCurve2D::Circle {
                center,
                radius,
                layer: HlrLineLayer::VisibleOutline,
            } => Some((center.x, center.y, *radius)),
            _ => None,
        })
        .collect()
}

fn ellipses(view: &HlrViewProjection) -> Vec<(f64, f64, f64, f64)> {
    view.curves
        .iter()
        .filter_map(|c| match c {
            HlrCurve2D::Ellipse {
                center,
                semi_major,
                semi_minor,
                layer: HlrLineLayer::VisibleOutline,
                ..
            } => Some((center.x, center.y, *semi_major, *semi_minor)),
            _ => None,
        })
        .collect()
}

/// All ellipses of a view with their layer (a through hole seen along its axis shows the near rim
/// visible and the far rim hidden: both are reality, not leakage).
fn ellipses_all_layers(view: &HlrViewProjection) -> Vec<(f64, f64, f64, f64, HlrLineLayer)> {
    view.curves
        .iter()
        .filter_map(|c| match c {
            HlrCurve2D::Ellipse {
                center,
                semi_major,
                semi_minor,
                layer,
                ..
            } => Some((center.x, center.y, *semi_major, *semi_minor, *layer)),
            _ => None,
        })
        .collect()
}

fn params(solid: &BRepSolid) -> Vec<DimensionSeed> {
    let _ = solid;
    vec![
        DimensionSeed::parameter("L", 120.0),
        DimensionSeed::parameter("W", 90.0),
        DimensionSeed::parameter("T", 40.0),
        DimensionSeed::parameter("hole_d", 16.0),
    ]
}

fn drawing_spec() -> DrawingSpec {
    DrawingSpec {
        part_name: "WP-D4-TEST-PLATE".to_string(),
        material: "STEEL (DENSITY 7850 kg/m^3, WORKSPACE ASSIGNMENT)".to_string(),
        date: "2026-12-06".to_string(),
        drawing_number: "AETHER-D4-001".to_string(),
        revision: "A".to_string(),
        units: "mm".to_string(),
        section_axis: 2,
        section_offset_mm: Some(20.0),
        include_iso: true,
    }
}

/// A11 item 1: exact curved edges (`CIRCLE` / `ELLIPSE`), never chords, in the correct view.
#[test]
fn hlr_curved_edge_correct() {
    let solid = plate_with_axis_holes();
    assert!(solid.is_watertight, "fixture must be watertight");
    assert!(
        solid.exact_brep.is_some(),
        "the analytic boolean must keep the exact B-Rep so rim curves exist"
    );

    let front = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Front);
    let right = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Right);
    let top = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Top);

    // Front view (X right / Z up) looks along the Y-hole axis: exactly one circle, r = 8.
    let front_circles = circles(&front);
    assert_eq!(
        front_circles.len(),
        1,
        "front view must show exactly the Y-hole rim as one circle, got {front_circles:?}"
    );
    assert!(
        (front_circles[0].2 - 8.0).abs() < 1e-6,
        "front-view hole circle radius must be the analytic 8 mm, got {}",
        front_circles[0].2
    );
    assert!(
        (front_circles[0].0 - 30.0).abs() < 1e-6 && (front_circles[0].1 - 10.0).abs() < 1e-6,
        "front-view circle must be centred on the hole axis (30, 10), got {:?}",
        front_circles[0]
    );

    // Right view (Y right / Z up) looks along the X-hole axis: exactly one circle, r = 6.
    let right_circles = circles(&right);
    assert_eq!(
        right_circles.len(),
        1,
        "right view must show exactly the X-hole rim as one circle, got {right_circles:?}"
    );
    assert!((right_circles[0].2 - 6.0).abs() < 1e-6);
    assert!((right_circles[0].0 - 70.0).abs() < 1e-6 && (right_circles[0].1 - 30.0).abs() < 1e-6);

    // Top view (X right / Y up) looks along the Z-hole axis: exactly one circle, r = 5.
    let top_circles = circles(&top);
    assert_eq!(
        top_circles.len(),
        1,
        "top view must show exactly the Z-hole rim as one circle, got {top_circles:?}"
    );
    assert!((top_circles[0].2 - 5.0).abs() < 1e-6);
    assert!((top_circles[0].0 - 90.0).abs() < 1e-6 && (top_circles[0].1 - 25.0).abs() < 1e-6);

    // A 45-degree hole's entry/exit curves are true 3D ellipses; the top view sees that plane
    // face-on and must draw two native ellipses with semi-axes r/cos45 and r.
    let oblique = plate_with_oblique_hole();
    let oblique_top = AnalyticalHlrEngine::project_view(&oblique, OrthoProjectionView::Top);
    // A 45-degree *through* hole has two entry/exit curves; both are 3D ellipses and both project
    // face-on in the top view. The near (upper) rim is visible, the far (lower) rim is genuinely
    // hidden from a top view of a 45-degree hole, so the drawing shows two native ellipses with the
    // exact analytic semi-axes (never a chord chain or a wrong circle).
    let oblique_ellipses = ellipses_all_layers(&oblique_top);
    assert_eq!(
        oblique_ellipses.len(),
        2,
        "top view must draw both oblique entry/exit curves as native ellipses, got {oblique_ellipses:?}"
    );
    let visible = oblique_ellipses
        .iter()
        .filter(|(.., layer)| *layer == HlrLineLayer::VisibleOutline)
        .count();
    let hidden = oblique_ellipses
        .iter()
        .filter(|(.., layer)| *layer == HlrLineLayer::HiddenDashed)
        .count();
    assert_eq!(
        visible, 1,
        "exactly the near oblique rim is visible: {oblique_ellipses:?}"
    );
    assert_eq!(hidden, 1, "exactly the far oblique rim is hidden: {oblique_ellipses:?}");
    for (cx, cy, a, bb, _layer) in &oblique_ellipses {
        assert!(
            (*a - 4.0 * std::f64::consts::SQRT_2).abs() < 1e-6,
            "oblique exit-ellipse semi-major must be r/cos45 = {:.6}, got {a}",
            4.0 * std::f64::consts::SQRT_2
        );
        assert!(
            (*bb - 4.0).abs() < 1e-6,
            "oblique exit-ellipse semi-minor must be r = 4, got {bb}"
        );
        assert!(
            (*cx - 50.0).abs() < 1e-6,
            "oblique ellipse must be centred at x = 50, got {cx}"
        );
        assert!(
            (*cy - 20.0).abs() < 1e-6 || (*cy - 50.0).abs() < 1e-6,
            "oblique ellipses must be centred on the oblique-hole exits y = 20 / 50, got {cy}"
        );
    }
    let oblique_front = AnalyticalHlrEngine::project_view(&oblique, OrthoProjectionView::Front);
    assert!(
        ellipses(&oblique_front).is_empty(),
        "the oblique entry/exit ellipses are edge-on in the front view and must not be invented as ellipses"
    );
}

/// A11 item 3: one shared scale + third-angle projection alignment for the three orthographic views.
#[test]
fn view_layout_is_projection_aligned() {
    let solid = plate_with_axis_holes();
    let layout = AnalyticalHlrEngine::three_view_layout(&solid);
    let front = layout.view(OrthoProjectionView::Front).expect("front view");
    let right = layout.view(OrthoProjectionView::Right).expect("right view");
    let top = layout.view(OrthoProjectionView::Top).expect("top view");
    assert!(
        (front.scale - right.scale).abs() < 1e-12 && (front.scale - top.scale).abs() < 1e-12,
        "all orthographic views must share one scale"
    );
    // Front and right share the Z screen coordinate: their bottoms line up.
    assert!(
        (front.origin.y - right.origin.y).abs() < 1e-9,
        "front/right views must be vertically aligned (shared Z), got {} vs {}",
        front.origin.y,
        right.origin.y
    );
    // Front and top share the X screen coordinate: their left edges line up.
    assert!(
        (front.origin.x - top.origin.x).abs() < 1e-9,
        "front/top views must be horizontally aligned (shared X), got {} vs {}",
        front.origin.x,
        top.origin.x
    );
    assert!(
        right.origin.x > front.origin.x + front.sheet_width(),
        "third-angle: the right view must be placed to the right of the front view"
    );
    // Third-angle projection (what the title block prints): the top view sits ABOVE the front view.
    // (First angle would place it below; the two must never be mixed, and the title-block symbol
    // and the placement are asserted together in `dxf_has_dimension_and_text`.)
    assert!(
        top.origin.y >= front.origin.y + front.sheet_height(),
        "third-angle: the top view must be placed ABOVE the front view, got top bottom {} vs front top {}",
        top.origin.y,
        front.origin.y + front.sheet_height()
    );
}

/// M06: a real planar section with cut loops, hatch lines and an A-A cutting line.
#[test]
fn section_view_exists() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 70.0, 30.0, "plate").expect("box");
    let hole = kernel
        .create_cylinder(5.0, 60.0, [50.0, 35.0, -5.0], [0.0, 0.0, 1.0], "z_hole")
        .expect("hole");
    let handle = kernel
        .boolean_op(base, hole, ConstructiveOpKind::BooleanSubtract, "z_hole_cut")
        .expect("cut");
    let solid = kernel.get_solid(handle).expect("solid").solid.clone();

    let section = AnalyticalHlrEngine::section_view_2d(&solid, 2, 15.0);
    assert_eq!(section.axis, 2);
    assert!(
        section.loops.len() == 2,
        "a mid-height cut of a plate with one through hole is exactly 2 loops (outer boundary + hole), got {}: {:?}",
        section.loops.len(),
        section.loops.iter().map(|l| l.len()).collect::<Vec<_>>()
    );
    // Even-odd area: the outer boundary minus every hole loop. The hole contour follows the
    // delivered tessellation, so it is a polygon and its area is within the chord error (< 0.5%)
    // of pi * r^2.
    let mut areas: Vec<f64> = section.loops.iter().map(|lp| signed_area(lp).abs()).collect();
    areas.sort_by(|a, b| b.partial_cmp(a).unwrap());
    let area = areas[0] - areas[1..].iter().sum::<f64>();
    let expected = 100.0 * 70.0 - std::f64::consts::PI * 25.0;
    assert!(
        (area - expected).abs() < 0.5,
        "section area must be 7000 - pi*25 = {expected:.4} mm^2 (chord-exact within 0.5), got {area:.4}"
    );

    let hatch = aether_kernel::hlr_drafting::hatch_lines(&section.loops, 4.0, std::f64::consts::FRAC_PI_4);
    assert!(
        hatch.len() > 20,
        "a 130 x 70 section at 4 mm hatch spacing must produce many hatch lines, got {}",
        hatch.len()
    );
    let (bmin, bmax) = (section.bbox_min, section.bbox_max);
    for (a, b) in &hatch {
        for p in [a, b] {
            assert!(
                p.x >= bmin.x - 1e-6 && p.x <= bmax.x + 1e-6 && p.y >= bmin.y - 1e-6 && p.y <= bmax.y + 1e-6,
                "hatch line must stay inside the section extents, got {p:?} outside {bmin:?}..{bmax:?}"
            );
        }
    }

    // The full drawing (not just the standalone section SVG) carries the section view, hatch lines
    // and the A-A cutting line.
    let export = AnalyticalHlrEngine::export_drawing_dxf(&solid, &[], &drawing_spec());
    assert!(export.section_present, "drawing must report a section view");
    let dxf = &export.text;
    assert!(dxf.contains("SECTION A-A"), "drawing must label the section view");
    assert!(
        dxf.contains("SECTION_HATCH"),
        "drawing must hatch the cut area (SECTION_HATCH layer)"
    );
    assert!(
        dxf.contains("SECTION_VIEW"),
        "drawing must carry the section contour geometry"
    );
    assert!(
        dxf.contains("SECTION_LINE"),
        "drawing must carry the A-A cutting line in the parent view"
    );
    // Count real LIN Eentities per layer (an entity record starts with "0\nLINE\n8\n<layer>\n"),
    // not raw substring occurrences (which also count the LAYER table definition).
    let count_layer_entities = |layer: &str| -> usize { dxf.matches(&format!("0\nLINE\n8\n{}\n", layer)).count() };
    let hatch_lines = count_layer_entities("SECTION_HATCH");
    assert!(
        hatch_lines >= 20,
        "the DXF section must contain real hatch LINE entities, got {hatch_lines} on SECTION_HATCH"
    );
    let section_contours = count_layer_entities("SECTION_VIEW");
    assert!(
        section_contours >= 50,
        "the section contour must be real LINE entities, got {section_contours} on SECTION_VIEW"
    );
    let cut_lines = count_layer_entities("SECTION_LINE");
    assert!(
        cut_lines >= 1,
        "the A-A cutting line must be a real LINE entity, got {cut_lines} on SECTION_LINE"
    );
    let cut_labels = dxf
        .matches(
            "0
TEXT
8
SECTION_LINE
",
        )
        .count();
    assert!(
        cut_labels >= 2,
        "the A-A cutting line must carry two 'A' end marks, got {cut_labels} TEXT entities on SECTION_LINE"
    );
}

/// Minimal DXF reader: `(entity type, group code -> values)` for the ENTITIES and BLOCKS sections.
fn parse_dxf_entities(dxf: &str) -> Vec<(String, std::collections::BTreeMap<i32, Vec<String>>)> {
    let lines: Vec<&str> = dxf.lines().collect();
    let mut out: Vec<(String, std::collections::BTreeMap<i32, Vec<String>>)> = Vec::new();
    let mut i = 0usize;
    let mut in_section = false;
    while i + 1 < lines.len() {
        let code = lines[i].trim();
        let value = lines[i + 1];
        if code == "0" && value == "SECTION" {
            i += 2;
            if i + 1 < lines.len() && lines[i].trim() == "2" {
                in_section = lines[i + 1] == "ENTITIES" || lines[i + 1] == "BLOCKS";
            }
            i += 2;
            continue;
        }
        if code == "0" && value == "ENDSEC" {
            in_section = false;
            i += 2;
            continue;
        }
        if in_section && code == "0" {
            out.push((value.to_string(), std::collections::BTreeMap::new()));
            i += 2;
            continue;
        }
        if in_section {
            if let (Ok(code_num), Some(last)) = (code.parse::<i32>(), out.last_mut()) {
                last.1.entry(code_num).or_default().push(value.to_string());
            }
        }
        i += 2;
    }
    out
}

fn signed_area(loop_pts: &[nalgebra::Point2<f64>]) -> f64 {
    let mut area = 0.0;
    for i in 0..loop_pts.len() {
        let a = loop_pts[i];
        let b = loop_pts[(i + 1) % loop_pts.len()];
        area += a.x * b.y - b.x * a.y;
    }
    area * 0.5
}

/// M06: drawing dimensions equal independently re-measured 3D geometry within 1e-6, and come from
/// the model source seeds (not constants).
#[test]
fn drawing_dims_match_3d_1e6() {
    let solid = plate_with_axis_holes();
    let report = aether_kernel::hlr_drafting::match_dimension_seeds(&solid, &params(&solid));
    assert!(
        report.unmatched_seeds.is_empty(),
        "every source seed must anchor to a 3D measurement, unmatched: {:?}",
        report.unmatched_seeds
    );
    assert_eq!(
        report.dimensions.len(),
        4,
        "four source dimensions expected: {:?}",
        report.dimensions
    );

    // Independent 3D measurements, recomputed from the final B-Rep (not from the matcher).
    let ex = solid.bbox_max[0] - solid.bbox_min[0];
    let ey = solid.bbox_max[1] - solid.bbox_min[1];
    let ez = solid.bbox_max[2] - solid.bbox_min[2];
    let mut cylinder_diameters: Vec<f64> = Vec::new();
    for face in &solid.faces {
        if let aether_kernel::brep::AnalyticalSurface::Cylinder { radius, .. } = &face.surface {
            let d = 2.0 * radius;
            if face.is_inner_cavity && !cylinder_diameters.iter().any(|x| (x - d).abs() < 1e-9) {
                cylinder_diameters.push(d);
            }
        }
    }
    assert_eq!(
        cylinder_diameters.len(),
        3,
        "fixture must keep three distinct hole diameters, got {cylinder_diameters:?}"
    );

    let mut seen_hole = false;
    for dim in &report.dimensions {
        assert!(
            dim.residual_mm <= 1e-6,
            "dimension {} residual {}",
            dim.label,
            dim.residual_mm
        );
        let matched_3d = match dim.kind {
            DrawingDimensionKind::Horizontal => (ex - dim.value_mm).abs(),
            DrawingDimensionKind::Vertical if dim.view == OrthoProjectionView::Top => (ey - dim.value_mm).abs(),
            DrawingDimensionKind::Vertical => (ez - dim.value_mm).abs(),
            DrawingDimensionKind::Diameter | DrawingDimensionKind::Radius => cylinder_diameters
                .iter()
                .map(|d| (d - dim.value_mm).abs())
                .fold(f64::INFINITY, f64::min),
        };
        assert!(
            matched_3d <= 1e-6,
            "dimension {} = {:.9} must equal a re-measured 3D quantity within 1e-6 (closest residual {matched_3d:.3e})",
            dim.label,
            dim.value_mm
        );
        assert!(
            (dim.value_mm - dim.measured_value_mm).abs() <= 1e-6,
            "dimension {} claims {:.9} but measured {:.9}",
            dim.label,
            dim.value_mm,
            dim.measured_value_mm
        );
        if matches!(dim.kind, DrawingDimensionKind::Diameter) {
            seen_hole = true;
            assert_eq!(
                dim.view,
                OrthoProjectionView::Front,
                "the Y-hole diameter is dimensioned in the front view"
            );
        }
    }
    assert!(seen_hole, "the hole diameter must be one of the dimensions");

    // Same source, different parameters -> different (still matching) dimensions: the drawing is
    // parametric, not a table of hard-coded numbers.
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(120.0, 90.0, 25.0, "plate2").expect("box");
    let hole = kernel
        .create_cylinder(10.0, 40.0, [60.0, 45.0, -5.0], [0.0, 0.0, 1.0], "hole2")
        .expect("hole");
    let handle = kernel
        .boolean_op(base, hole, ConstructiveOpKind::BooleanSubtract, "hole2_cut")
        .expect("cut");
    let solid2 = kernel.get_solid(handle).expect("solid2").solid.clone();
    let seeds2 = vec![
        DimensionSeed::parameter("L", 120.0),
        DimensionSeed::parameter("W", 90.0),
        DimensionSeed::parameter("T", 25.0),
        DimensionSeed::parameter("hole_d", 20.0),
    ];
    let report2 = aether_kernel::hlr_drafting::match_dimension_seeds(&solid2, &seeds2);
    let values: Vec<f64> = report2.dimensions.iter().map(|d| d.value_mm).collect();
    assert_eq!(
        values.len(),
        4,
        "second parameter set must produce four dimensions: {values:?}"
    );
    for expected in [120.0, 90.0, 25.0, 20.0] {
        assert!(
            values.iter().any(|v| (v - expected).abs() < 1e-9),
            "dimension value {expected} missing from {values:?}"
        );
    }
    // A source value that the model does not contain must be reported, never invented.
    let bogus = vec![DimensionSeed::parameter("ghost", 77.0)];
    let report3 = aether_kernel::hlr_drafting::match_dimension_seeds(&solid2, &bogus);
    assert!(
        report3.dimensions.is_empty(),
        "no dimension may be invented for an unanchored source"
    );
    assert_eq!(report3.unmatched_seeds, vec!["ghost".to_string()]);
}

/// M06: the drawing DXF carries native DIMENSION entities (>= 3) and TEXT entities including the
/// part name; the encoded dimension measurements are the model source values.
#[test]
fn dxf_has_dimension_and_text() {
    let solid = plate_with_axis_holes();
    let export = AnalyticalHlrEngine::export_drawing_dxf(&solid, &params(&solid), &drawing_spec());
    let dxf = &export.text;

    // Parse the DXF entity table: (entity type, group-code -> values).
    let entities = parse_dxf_entities(dxf);
    let dimension_count = entities.iter().filter(|(kind, _)| kind == "DIMENSION").count();
    assert!(
        dimension_count >= 3,
        "DXF must contain at least 3 native DIMENSION entities, got {dimension_count}"
    );

    let mut texts: Vec<String> = Vec::new();
    for (kind, groups) in &entities {
        if kind == "TEXT" || kind == "MTEXT" {
            if let Some(values) = groups.get(&1) {
                texts.extend(values.iter().cloned());
            }
        }
    }
    assert!(
        texts.iter().any(|t| t.contains("WP-D4-TEST-PLATE")),
        "DXF TEXT entities must include the part name, got: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("SCALE")),
        "title block must print the drawing scale, got: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("MATERIAL")),
        "title block must print the material, got: {texts:?}"
    );

    // Group-42 actual measurements decoded from the DIMENSION entities only.
    let mut measurements: Vec<f64> = Vec::new();
    for (kind, groups) in &entities {
        if kind == "DIMENSION" {
            if let Some(values) = groups.get(&42) {
                if let Some(v) = values.first().and_then(|v| v.trim().parse::<f64>().ok()) {
                    measurements.push(v);
                }
            }
        }
    }
    assert_eq!(
        measurements.len(),
        dimension_count,
        "every DIMENSION entity must carry its actual measurement (group 42)"
    );
    for expected in [120.0, 90.0, 40.0, 16.0] {
        assert!(
            measurements.iter().any(|m| (m - expected).abs() <= 1e-6),
            "the DXF dimension measurement {expected} is missing from {measurements:?}"
        );
    }

    // View labels exist, and the three orthographic views were laid out at one shared scale.
    assert!(texts.iter().any(|t| t == "FRONT VIEW"));
    assert!(texts.iter().any(|t| t == "TOP VIEW"));
    assert!(texts.iter().any(|t| t == "RIGHT VIEW"));
    assert!(export.scale_denominator >= 1);
    assert!(export.view_count >= 3, "front/right/top/(iso) views expected");

    // The printed projection symbol must MATCH the actual view placement (register A11: a drawing
    // whose title block says THIRD ANGLE while the top view sits below the front view is a
    // first-angle layout with a false symbol). Third angle = TOP VIEW above FRONT VIEW.
    assert!(
        texts.iter().any(|t| t.contains("THIRD ANGLE")),
        "the title block must print the projection symbol, got: {texts:?}"
    );
    let label_origin = |label: &str| -> Option<(f64, f64)> {
        entities.iter().find_map(|(kind, groups)| {
            if kind != "TEXT" {
                return None;
            }
            let text = groups.get(&1)?.first()?;
            if text != label {
                return None;
            }
            let x = groups.get(&10)?.first()?.trim().parse::<f64>().ok()?;
            let y = groups.get(&20)?.first()?.trim().parse::<f64>().ok()?;
            Some((x, y))
        })
    };
    let front_label = label_origin("FRONT VIEW").expect("FRONT VIEW label with a position");
    let top_label = label_origin("TOP VIEW").expect("TOP VIEW label with a position");
    assert!(
        top_label.1 > front_label.1,
        "THIRD ANGLE is printed, so the TOP VIEW label must be above the FRONT VIEW label on the          sheet (front y = {:.3}, top y = {:.3})",
        front_label.1,
        top_label.1
    );

    // SVG output is a second, independent delivery channel with the same content.
    let svg = AnalyticalHlrEngine::export_drawing_svg(&solid, &params(&solid), &drawing_spec()).text;
    assert!(svg.starts_with("<svg"), "drawing SVG must be a real SVG document");
    assert!(
        svg.contains("<circle"),
        "drawing SVG must contain native circles for hole rims"
    );
    assert!(svg.contains("SECTION A-A"), "drawing SVG must contain the section view");
    assert!(
        svg.contains("PART NAME: WP-D4-TEST-PLATE"),
        "drawing SVG title block must print the part name"
    );
}

/// Sanity: the view basis helpers are orthonormal and right-handed (guards the isometric view).
#[test]
fn iso_view_basis_is_a_valid_camera() {
    for view in [
        OrthoProjectionView::Front,
        OrthoProjectionView::Top,
        OrthoProjectionView::Right,
        OrthoProjectionView::Iso,
    ] {
        let b = ViewBasis::for_view(view);
        let r = b.right_v();
        let u = b.up_v();
        let d = b.view_dir_v();
        assert!((r.dot(&u)).abs() < 1e-12);
        assert!((r.dot(&d)).abs() < 1e-12);
        assert!((u.dot(&d)).abs() < 1e-12);
        assert!((r.cross(&d) - u).norm() < 1e-12);
    }
    let iso = ViewBasis::for_view(OrthoProjectionView::Iso);
    // World +Z must point up on the isometric screen.
    assert!(iso.up_v().z > 0.0);
}
