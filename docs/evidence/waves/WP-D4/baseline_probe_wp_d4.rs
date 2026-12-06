//! WP-D4 proven-red baseline probe — runs against **master `3e489d2`** using only APIs that exist
//! there. Copied into `G:/newcad/.worktrees/WP-D4-red/crates/aether-kernel/tests/` for the baseline
//! run and deleted from the task branch afterwards (kept here as evidence).
//!
//! Each `baseline_*` test asserts the corresponding WP-D4 acceptance criterion; on master every one
//! of them must fail, measuring the defect instead of describing it.
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::BRepSolid;
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::tessellator::HybridGeometryKernel;

/// The same fixture as the WP-D4 acceptance test: a 120 x 90 x 40 plate with one axis-aligned
/// through hole per axis (Y hole r8, X hole r6, Z hole r5).
fn fixture() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    let mut handle = base;
    let tools: [(&str, f64, [f64; 3], [f64; 3], f64); 3] = [
        ("y_hole", 8.0, [30.0, -10.0, 10.0], [0.0, 1.0, 0.0], 110.0),
        ("x_hole", 6.0, [-10.0, 70.0, 30.0], [1.0, 0.0, 0.0], 140.0),
        ("z_hole", 5.0, [90.0, 25.0, -10.0], [0.0, 0.0, 1.0], 60.0),
    ];
    for (tag, radius, center, axis, height) in tools {
        let tool = kernel.create_cylinder(radius, height, center, axis, tag).expect("cyl");
        handle = kernel
            .boolean_op(handle, tool, ConstructiveOpKind::BooleanSubtract, tag)
            .expect("bool");
    }
    kernel.get_solid(handle).expect("solid").solid.clone()
}

/// Count `0\n<KIND>\n` records in a DXF (master has no entity parser to reuse).
fn count_entity(dxf: &str, kind: &str) -> usize {
    dxf.matches(&format!("\n{}\n", kind)).count()
}

#[test]
fn baseline_hlr_curved_edge_correct() {
    let solid = fixture();
    let dxf = AnalyticalHlrEngine::export_three_view_dxf(&solid);
    let circles = count_entity(&dxf, "CIRCLE");
    let lines = count_entity(&dxf, "LINE");
    println!(
        "BASELINE hlr_curved_edge_correct: DXF CIRCLE={circles} LINE={lines} (analytic expectation for this fixture is 3 native \
         rims: Y-hole r8, X-hole r6, Z-hole r5 -> one circle per orthographic view). Master only hard-codes Z-axis circles \
         (hlr_drafting.rs:295-310) and drops every rim edge whose start == end, so the X/Y hole circles are absent."
    );
    assert!(
        circles >= 3,
        "baseline A11: X/Y-axis hole rims are missing from the DXF (only {circles} CIRCLE record(s))"
    );
}

#[test]
fn baseline_drawing_dims_match_3d_1e6() {
    let solid = fixture();
    let dxf = AnalyticalHlrEngine::export_three_view_dxf(&solid);
    let dimensions = count_entity(&dxf, "DIMENSION");
    println!(
        "BASELINE drawing_dims_match_3d_1e6: DXF DIMENSION={dimensions}; master has no dimension source, no measurement and no \
         dimension writer at all, so there is no dimension value that could equal a 3D measurement within 1e-6."
    );
    assert!(
        dimensions >= 3,
        "baseline M06: the drawing has no DIMENSION entities to compare with the 3D model ({dimensions})"
    );
}

#[test]
fn baseline_dxf_has_dimension_and_text() {
    let solid = fixture();
    let dxf = AnalyticalHlrEngine::export_three_view_dxf(&solid);
    let dimensions = count_entity(&dxf, "DIMENSION");
    let texts = count_entity(&dxf, "TEXT");
    println!(
        "BASELINE dxf_has_dimension_and_text: DXF DIMENSION={dimensions} TEXT={texts} (audit capability E25/E26: \"0 DIMENSION, \
         0 TEXT, no title block\"); part name \"WP-D4-TEST-PLATE\" cannot appear anywhere."
    );
    assert!(
        dimensions >= 3 && texts >= 1 && dxf.contains("WP-D4-TEST-PLATE"),
        "baseline M06: no DIMENSION/TEXT title block in the drawing DXF ({dimensions} DIMENSION, {texts} TEXT)"
    );
}

#[test]
fn baseline_section_view_exists() {
    let solid = fixture();
    let dxf = AnalyticalHlrEngine::export_three_view_dxf(&solid);
    let hatch = dxf.matches("SECTION_HATCH").count();
    let section_contour = dxf.matches("SECTION_VIEW").count();
    let section_line = dxf.matches("SECTION_LINE").count();
    let standalone_svg = AnalyticalHlrEngine::export_section_cut_svg(&solid, 20.0);
    println!(
        "BASELINE section_view_exists: drawing DXF SECTION_HATCH={hatch} SECTION_VIEW={section_contour} SECTION_LINE={section_line}; \
         the only section on master is a standalone SVG ({} bytes, ansi31 pattern) that is not part of any drawing document, \
         has no cutting line and cannot be delivered as a section view of the drawing.",
        standalone_svg.len()
    );
    assert!(
        hatch > 0 && section_contour > 0 && section_line > 0,
        "baseline M06/A11: the drawing has no section view with hatch lines / A-A cutting line"
    );
}

#[test]
fn baseline_projection_alignment_and_paper_size() {
    // Master's writer places each view at a hard-coded offset and scales each view independently,
    // so the DXF has no paper frame, no title block and no shared scale to report.
    let solid = fixture();
    let dxf = AnalyticalHlrEngine::export_three_view_dxf(&solid);
    println!(
        "BASELINE projection alignment: DRAWING_LABELS layers={} TITLE_BLOCK layers={} $INSUNITS present={}",
        dxf.matches("DRAWING_LABELS").count(),
        dxf.matches("TITLE_BLOCK").count(),
        dxf.contains("$INSUNITS")
    );
    assert!(
        dxf.contains("TITLE_BLOCK") && dxf.contains("DRAWING_LABELS"),
        "baseline A11: no title block / sheet layout exists (fixed-offset views only)"
    );
}
