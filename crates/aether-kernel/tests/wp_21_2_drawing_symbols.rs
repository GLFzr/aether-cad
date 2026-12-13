//! WP-21.2 · `gdt_roughness_title_block_and_bom_in_dxf_svg`, plus the four "hard" symbol families
//! (chamfer / counterbore / angular / weld) and the A0–A4 × GB/ISO/ANSI frames.
//!
//! Every assertion in this file reads the **exported document**, never an in-memory object: the DXF is
//! reparsed for its `LINE` / `ARC` / `TEXT` entities and the numbers are recomputed from the group
//! codes. That is the lesson of WP-21.1's review (B1: a writer and its own reader agreed on a wrong
//! convention); here the checker shares no code with the writer beyond the documented text metric.
use std::collections::BTreeMap;

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::BRepSolid;
use aether_kernel::hlr_drafting::{
    AnalyticalHlrEngine, AngularCallout, AnnotationContent, AssemblyBom, BomItem, ChamferCallout, CounterboreCallout,
    DimensionSeed, DraftingAnnotation, DrawingExtras, DrawingLayoutOptions, DrawingSpec, GdtFeatureControlFrame,
    GeometricCharacteristic, IsoToleranceBand, SheetFormat, SheetSize, SheetStandard, SurfaceRoughness, WeldType,
    WeldingSymbol,
};
use aether_kernel::tessellator::HybridGeometryKernel;

// ---------------------------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------------------------

/// 120 × 90 × 40 plate with a Ø16 through bore along Z at (60, 45).
fn plate() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    let tool = kernel
        .create_cylinder(8.0, 60.0, [60.0, 45.0, -10.0], [0.0, 0.0, 1.0], "bore")
        .expect("bore tool");
    let handle = kernel
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "bore_cut")
        .expect("bore cut");
    kernel.get_solid(handle).expect("solid").solid.clone()
}

fn spec() -> DrawingSpec {
    DrawingSpec {
        part_name: "WP-21.2-PLATE".to_string(),
        material: "S355JR".to_string(),
        date: "2026-12-13".to_string(),
        drawing_number: "AETHER-WP212-001".to_string(),
        revision: "B".to_string(),
        units: "mm".to_string(),
        section_axis: 2,
        section_offset_mm: Some(20.0),
        include_iso: false,
    }
}

fn plate_seeds() -> Vec<DimensionSeed> {
    vec![
        DimensionSeed::parameter("L", 120.0),
        DimensionSeed::parameter("W", 90.0),
        DimensionSeed::parameter("T", 40.0),
        DimensionSeed::parameter("bore_d", 16.0).with_kind(aether_kernel::hlr_drafting::DrawingDimensionKind::Diameter),
    ]
}

fn bom() -> AssemblyBom {
    AssemblyBom::new(vec![
        BomItem::new(1, "HOUSING", 1, "S355JR").expect("bom row 1"),
        BomItem::new(2, "COVER PLATE", 2, "S355JR")
            .expect("bom row 2")
            .with_note("SEALED"),
        BomItem::new(3, "M6x20 HEX BOLT", 8, "8.8").expect("bom row 3"),
    ])
    .expect("a valid BOM")
}

// ---------------------------------------------------------------------------------------------
// Minimal DXF reader: (entity type, group code -> values) for ENTITIES + BLOCKS
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct DxfEntity {
    kind: String,
    groups: BTreeMap<i32, Vec<String>>,
}

impl DxfEntity {
    fn first(&self, code: i32) -> Option<&str> {
        self.groups.get(&code)?.first().map(String::as_str)
    }

    fn number(&self, code: i32) -> Option<f64> {
        self.first(code)?.trim().parse::<f64>().ok()
    }

    fn text(&self) -> Option<&str> {
        self.first(1)
    }
}

fn parse_dxf(dxf: &str) -> Vec<DxfEntity> {
    let lines: Vec<&str> = dxf.lines().collect();
    let mut out: Vec<DxfEntity> = Vec::new();
    let mut in_section = false;
    let mut i = 0usize;
    while i + 1 < lines.len() {
        let code = lines[i].trim();
        let value = lines[i + 1];
        if code == "0" && value == "SECTION" {
            i += 2;
            if i + 1 < lines.len() && lines[i].trim() == "2" {
                let name = lines[i + 1];
                in_section = name == "ENTITIES" || name == "BLOCKS";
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
            out.push(DxfEntity {
                kind: value.to_string(),
                groups: BTreeMap::new(),
            });
            i += 2;
            continue;
        }
        if in_section {
            if let (Ok(code_num), Some(last)) = (code.parse::<i32>(), out.last_mut()) {
                last.groups.entry(code_num).or_default().push(value.to_string());
            }
        }
        i += 2;
    }
    out
}

fn lines_on(entities: &[DxfEntity], layer: &str) -> Vec<((f64, f64), (f64, f64))> {
    entities
        .iter()
        .filter(|entity| entity.kind == "LINE" && entity.first(8) == Some(layer))
        .filter_map(|entity| {
            Some((
                (entity.number(10)?, entity.number(20)?),
                (entity.number(11)?, entity.number(21)?),
            ))
        })
        .collect()
}

struct TextEntity {
    anchor: (f64, f64),
    text: String,
    height: f64,
    rotation: f64,
}

fn texts_on(entities: &[DxfEntity], layer: &str) -> Vec<TextEntity> {
    entities
        .iter()
        .filter(|entity| entity.kind == "TEXT" && entity.first(8) == Some(layer))
        .filter_map(|entity| {
            Some(TextEntity {
                anchor: (entity.number(10)?, entity.number(20)?),
                text: entity.text()?.to_string(),
                height: entity.number(40).unwrap_or(3.0),
                rotation: entity.number(50).unwrap_or(0.0),
            })
        })
        .collect()
}

fn arcs_on(entities: &[DxfEntity], layer: &str) -> Vec<((f64, f64), f64, f64, f64)> {
    entities
        .iter()
        .filter(|entity| entity.kind == "ARC" && entity.first(8) == Some(layer))
        .filter_map(|entity| {
            Some((
                (entity.number(10)?, entity.number(20)?),
                entity.number(40)?,
                entity.number(50)?,
                entity.number(51)?,
            ))
        })
        .collect()
}

/// Glyph count of a DXF text (`%%c` is one glyph).
fn glyph_count(text: &str) -> usize {
    let mut count = 0usize;
    let mut rest = text;
    loop {
        if let Some(position) = rest.find("%%") {
            count += rest[..position].chars().count();
            // `%%c` / `%%p` / `%%d` are one glyph each.
            let tail = &rest[position..];
            if tail.len() >= 3 {
                count += 1;
                rest = &tail[3..];
                continue;
            }
            count += tail.chars().count();
            return count;
        }
        count += rest.chars().count();
        return count;
    }
}

/// The box a `TEXT` occupies (advance = 0.75 × cap height per glyph, rotated CCW).
fn text_box(anchor: (f64, f64), text: &str, height: f64, rotation: f64) -> ((f64, f64), (f64, f64)) {
    let advance = glyph_count(text) as f64 * height * 0.75;
    let (sin, cos) = rotation.to_radians().sin_cos();
    if cos.abs() >= 0.5 {
        (anchor, (anchor.0 + advance, anchor.1 + height))
    } else if sin > 0.0 {
        ((anchor.0 - height, anchor.1), (anchor.0, anchor.1 + advance))
    } else {
        ((anchor.0, anchor.1 - advance), (anchor.0 + height, anchor.1))
    }
}

fn boxes_overlap(a: ((f64, f64), (f64, f64)), b: ((f64, f64), (f64, f64))) -> bool {
    a.0 .0 < b.1 .0 - 1e-9 && b.0 .0 < a.1 .0 - 1e-9 && a.0 .1 < b.1 .1 - 1e-9 && b.0 .1 < a.1 .1 - 1e-9
}

/// `true` when the three segments form a closed triangle: every endpoint occurs exactly twice.
fn is_closed_triangle(segments: &[((f64, f64), (f64, f64)); 3]) -> bool {
    let mut ends: Vec<(f64, f64)> = Vec::with_capacity(6);
    for (a, b) in segments {
        ends.push(*a);
        ends.push(*b);
    }
    (0..ends.len()).all(|index| {
        let here = ends[index];
        ends.iter().filter(|other| norm(sub(**other, here)) < 1e-6).count() == 2
    })
}

fn angle_between(u: (f64, f64), v: (f64, f64)) -> f64 {
    let dot = u.0 * v.0 + u.1 * v.1;
    let nu = (u.0 * u.0 + u.1 * u.1).sqrt();
    let nv = (v.0 * v.0 + v.1 * v.1).sqrt();
    (dot / (nu * nv)).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Evidence writer: the exported documents are kept under the wave directory so a reader (and the
/// independent reviewer) can re-measure them without running the test.
fn write_evidence(name: &str, text: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-21.2/raw");
    std::fs::create_dir_all(&dir).expect("evidence directory");
    std::fs::write(dir.join(name), text).expect("evidence file");
}

fn sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

fn norm(a: (f64, f64)) -> f64 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}

// ---------------------------------------------------------------------------------------------
// Criterion: GD&T + roughness + title block + BOM, in both channels
// ---------------------------------------------------------------------------------------------

#[test]
fn gdt_roughness_title_block_and_bom_in_dxf_svg() {
    let solid = plate();
    let sheet = SheetFormat::new(SheetSize::A2, SheetStandard::Ansi);
    let options = DrawingLayoutOptions {
        projection: aether_kernel::hlr_drafting::ProjectionAngle::ThirdAngle,
        include_iso: Some(false),
        sheet,
    };

    let flatness = {
        let frame = GdtFeatureControlFrame::new(GeometricCharacteristic::Flatness, 0.05).expect("flatness frame");
        DraftingAnnotation::new("gdt_flatness", [40.0, 120.0], AnnotationContent::Gdt(frame))
    };
    let roughness = DraftingAnnotation::new(
        "surface_ra",
        [40.0, 100.0],
        AnnotationContent::Roughness(
            SurfaceRoughness::ra(1.6)
                .expect("Ra 1.6")
                .with_material_removal(true)
                .with_note("MILLED"),
        ),
    );
    let band = DraftingAnnotation::new(
        "iso_band",
        [40.0, 80.0],
        AnnotationContent::ToleranceBand(IsoToleranceBand::parse("24 H7").expect("a tabulated band")),
    );
    let extras = DrawingExtras {
        bom: Some(bom()),
        annotations: vec![flatness.clone(), roughness.clone(), band.clone()],
    };
    let export =
        AnalyticalHlrEngine::export_drawing_dxf_with_extras(&solid, &plate_seeds(), &spec(), &options, &extras)
            .expect("the drawing must export");
    assert_eq!(export.bom_rows, 3, "three BOM rows must be laid out");
    assert_eq!(export.annotation_count, 3);
    assert_eq!(
        export.dimension_text_overlaps, 0,
        "the anti-overlap pass must leave no conflicting dimension text"
    );
    assert_eq!(export.sheet, sheet);
    write_evidence("wp_21_2_annotation.dxf", &export.text);

    let entities = parse_dxf(&export.text);
    let (frame_min, frame_max) = sheet.frame_rect();

    // ---- frame ------------------------------------------------------------------------------
    let frame_lines = lines_on(&entities, "FRAME");
    assert_eq!(frame_lines.len(), 4, "the sheet frame is a closed four-sided border");
    let frame_box = frame_lines.iter().fold(
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
        |acc, (a, b)| {
            (
                acc.0.min(a.0).min(b.0),
                acc.1.min(a.1).min(b.1),
                acc.2.max(a.0).max(b.0),
                acc.3.max(a.1).max(b.1),
            )
        },
    );
    assert!(
        (frame_box.0 - frame_min.x).abs() < 1e-6
            && (frame_box.1 - frame_min.y).abs() < 1e-6
            && (frame_box.2 - frame_max.x).abs() < 1e-6
            && (frame_box.3 - frame_max.y).abs() < 1e-6,
        "the ASME Y14.1 A2 frame must be the sheet minus its margins: got {frame_box:?}, want ({}, {}, {}, {})",
        frame_min.x,
        frame_min.y,
        frame_max.x,
        frame_max.y
    );

    // ---- title block ------------------------------------------------------------------------
    let title_texts = texts_on(&entities, "TITLE_BLOCK");
    let title: Vec<&str> = title_texts.iter().map(|text| text.text.as_str()).collect();
    assert!(
        title.iter().any(|text| text.contains("ASME Y14.1 A2")),
        "the title block must state the standard and the sheet size, got {title:?}"
    );
    assert!(title.iter().any(|text| text.contains("WP-21.2-PLATE")));
    assert!(title.iter().any(|text| text.contains("THIRD ANGLE")));

    // ---- BOM --------------------------------------------------------------------------------
    let (title_min, title_max) = sheet.title_block_rect();
    let bom_texts = texts_on(&entities, "BOM");
    for header in ["ITEM", "PART NAME", "QTY", "MATERIAL", "NOTE"] {
        let hits = bom_texts.iter().filter(|text| text.text == header).count();
        assert_eq!(hits, 1, "BOM header `{header}` must appear exactly once, got {hits}");
    }
    for part in ["HOUSING", "COVER PLATE", "M6x20 HEX BOLT"] {
        let hits = bom_texts.iter().filter(|text| text.text == part).count();
        assert_eq!(
            hits, 1,
            "part `{part}` must appear exactly once on the BOM layer, got {hits}"
        );
    }
    assert!(
        bom_texts.iter().any(|text| text.text == "8"),
        "the bolt quantity 8 must be printed"
    );
    let bom_lines = lines_on(&entities, "BOM");
    assert!(
        bom_lines.len() >= 10,
        "the BOM table needs borders and dividers, got {}",
        bom_lines.len()
    );
    let bom_box = bom_lines.iter().fold(
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
        |acc, (a, b)| {
            (
                acc.0.min(a.0).min(b.0),
                acc.1.min(a.1).min(b.1),
                acc.2.max(a.0).max(b.0),
                acc.3.max(a.1).max(b.1),
            )
        },
    );
    assert!(
        (bom_box.1 - title_max.y).abs() < 1e-6,
        "the BOM table must sit directly on the title block (its bottom = {}), got {}",
        title_max.y,
        bom_box.1
    );
    assert!(
        bom_box.1 >= title_max.y - 1e-6 && bom_box.3 <= frame_max.y + 1e-6 && bom_box.0 >= frame_min.x - 1e-6,
        "the BOM table must stay inside the frame: {bom_box:?}"
    );
    assert!(
        (bom_box.3 - bom_box.1 - 4.0 * 8.0).abs() < 1e-6,
        "3 items + a header row at 8 mm each = 32 mm, got {}",
        bom_box.3 - bom_box.1
    );

    // ---- GD&T feature control frame ---------------------------------------------------------
    let gdt_lines = lines_on(&entities, "GD_T");
    assert_eq!(
        gdt_lines.len(),
        5,
        "a two-cell frame is 4 border segments + 1 divider, got {}",
        gdt_lines.len()
    );
    let gdt_texts = texts_on(&entities, "GD_T");
    let cells: Vec<&str> = gdt_texts.iter().map(|text| text.text.as_str()).collect();
    assert_eq!(
        cells,
        vec!["FLT", "0.05"],
        "the frame cells are the characteristic and the zone"
    );
    // Geometric check: every border segment is axis-aligned and the frame is a 6 mm tall box whose
    // cells each contain their text.
    let gdt_box = gdt_lines.iter().fold(
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
        |acc, (a, b)| {
            (
                acc.0.min(a.0).min(b.0),
                acc.1.min(a.1).min(b.1),
                acc.2.max(a.0).max(b.0),
                acc.3.max(a.1).max(b.1),
            )
        },
    );
    assert!(
        (gdt_box.3 - gdt_box.1 - 6.0).abs() < 1e-6,
        "a feature control frame is one cell high (6 mm), got {}",
        gdt_box.3 - gdt_box.1
    );
    for (a, b) in &gdt_lines {
        assert!(
            (a.0 - b.0).abs() < 1e-9 || (a.1 - b.1).abs() < 1e-9,
            "every frame segment must be axis-aligned, got {a:?} -> {b:?}"
        );
    }
    for text in &gdt_texts {
        assert!(
            text.anchor.0 >= gdt_box.0 - 1e-6
                && text.anchor.0 <= gdt_box.2 + 1e-6
                && text.anchor.1 >= gdt_box.1 - 1e-6
                && text.anchor.1 <= gdt_box.3 + 1e-6,
            "cell text `{}` must sit inside its frame {:?}",
            text.text,
            gdt_box
        );
    }

    // ---- surface texture (ISO 1302) ---------------------------------------------------------
    let roughness_lines = lines_on(&entities, "SURFACE_FINISH");
    assert_eq!(
        roughness_lines.len(),
        3,
        "material removal closes the two strokes into a triangle (3 segments), got {}",
        roughness_lines.len()
    );
    let vertex = roughness.anchor_mm;
    let legs: Vec<(f64, f64)> = roughness_lines
        .iter()
        .filter(|(a, _)| (a.0 - vertex[0]).abs() < 1e-6 && (a.1 - vertex[1]).abs() < 1e-6)
        .map(|(_, b)| sub(*b, (vertex[0], vertex[1])))
        .collect();
    assert_eq!(legs.len(), 2, "two strokes meet at the symbol vertex, got {legs:?}");
    let included = angle_between(legs[0], legs[1]);
    // The DXF carries 6 decimal places, so an angle recomputed from those coordinates is good to
    // about 1e-4 deg (documented file precision, not an in-memory 1e-9).
    assert!(
        (included - 60.0).abs() < 1e-4,
        "ISO 1302 strokes meet at 60 deg, measured {included}"
    );
    let ratio = norm(legs[0]).max(norm(legs[1])) / norm(legs[0]).min(norm(legs[1]));
    assert!(
        (ratio - 2.0).abs() < 1e-5,
        "the long stroke is twice the short one, got {ratio}"
    );
    let roughness_texts = texts_on(&entities, "SURFACE_FINISH");
    assert!(
        roughness_texts.iter().any(|text| text.text == "Ra 1.6"),
        "the requirement text must be printed, got {:?}",
        roughness_texts.iter().map(|t| t.text.clone()).collect::<Vec<_>>()
    );
    assert!(roughness_texts.iter().any(|text| text.text == "MILLED"));

    // ---- ISO 286 tolerance class ------------------------------------------------------------
    let annotation_texts = texts_on(&entities, "ANNOTATIONS");
    assert!(
        annotation_texts.iter().any(|text| text.text == "24 H7 (+0.021/0)"),
        "the ISO 286 band must be printed with its tabulated deviations, got {:?}",
        annotation_texts.iter().map(|t| t.text.clone()).collect::<Vec<_>>()
    );

    // ---- anti-overlap, measured on the file -------------------------------------------------
    let dimension_texts = texts_on(&entities, "DIMENSIONS");
    assert!(
        dimension_texts.len() >= 4,
        "the fixture carries four dimensions, got {}",
        dimension_texts.len()
    );
    let boxes: Vec<((f64, f64), (f64, f64))> = dimension_texts
        .iter()
        .map(|text| text_box(text.anchor, &text.text, text.height, text.rotation))
        .collect();
    let mut overlapping_pairs = 0usize;
    for i in 0..boxes.len() {
        for j in (i + 1)..boxes.len() {
            if boxes_overlap(boxes[i], boxes[j]) {
                overlapping_pairs += 1;
            }
        }
    }
    assert_eq!(
        overlapping_pairs,
        0,
        "no two dimension texts may overlap: {:?}",
        dimension_texts
            .iter()
            .zip(&boxes)
            .map(|(text, box_)| (text.text.clone(), *box_))
            .collect::<Vec<_>>()
    );
    for (text, box_) in dimension_texts.iter().zip(&boxes) {
        assert!(
            box_.0 .0 >= frame_min.x - 1e-6
                && box_.0 .1 >= frame_min.y - 1e-6
                && box_.1 .0 <= frame_max.x + 1e-6
                && box_.1 .1 <= frame_max.y + 1e-6,
            "dimension text `{}` must stay inside the frame: {box_:?} vs {:?}..{:?}",
            text.text,
            frame_min,
            frame_max
        );
        let tables = [
            ((title_min.x, title_min.y), (title_max.x, title_max.y)),
            ((bom_box.0, bom_box.1), (bom_box.2, bom_box.3)),
        ];
        for table in tables {
            assert!(
                !boxes_overlap(*box_, table),
                "dimension text `{}` must not sit on the title block / BOM: {box_:?} vs {table:?}",
                text.text
            );
        }
    }

    // ---- SVG channel ------------------------------------------------------------------------
    let svg = AnalyticalHlrEngine::export_drawing_svg_with_extras(&solid, &plate_seeds(), &spec(), &options, &extras)
        .expect("the SVG drawing must export")
        .text;
    write_evidence("wp_21_2_annotation.svg", &svg);
    assert!(svg.starts_with("<svg"), "the drawing SVG must be a real SVG document");
    assert!(
        svg.contains("ASME Y14.1 A2"),
        "the SVG title block must state standard + size"
    );
    for part in ["HOUSING", "COVER PLATE", "M6x20 HEX BOLT"] {
        assert!(svg.contains(part), "the SVG BOM must list `{part}`");
    }
    assert!(
        svg.contains("Ra 1.6"),
        "the SVG must carry the surface-texture requirement"
    );
    assert!(
        svg.contains("24 H7 (+0.021/0)"),
        "the SVG must carry the ISO 286 band with its deviations"
    );
    assert!(
        svg.contains(GeometricCharacteristic::Flatness.glyph()),
        "the SVG channel prints the ISO 1101 glyph for flatness, not the ASCII code"
    );
    // The sheet is A2 portrait? No: A2 is landscape and the viewBox must say so.
    assert!(
        svg.contains(r#"viewBox="0 0 594 420""#),
        "the SVG viewBox must be the A2 sheet, got {}",
        svg.lines().next().unwrap_or("")
    );
}

// ---------------------------------------------------------------------------------------------
// Chamfer / counterbore / angular / weld: real geometry, not a text placeholder
// ---------------------------------------------------------------------------------------------

#[test]
fn chamfer_counterbore_angular_and_weld_symbols_are_geometry() {
    let solid = plate();
    let extras = DrawingExtras {
        bom: None,
        annotations: vec![
            DraftingAnnotation::new(
                "chamfer",
                [40.0, 200.0],
                AnnotationContent::Chamfer(ChamferCallout::new(2.0, 45.0).expect("C2")),
            ),
            DraftingAnnotation::new(
                "counterbore",
                [40.0, 180.0],
                AnnotationContent::Counterbore(CounterboreCallout::new(16.0, 8.0, Some(9.0)).expect("counterbore")),
            ),
            DraftingAnnotation::new(
                "angle",
                [120.0, 200.0],
                AnnotationContent::Angular(AngularCallout::new(45.0, 0.0, 45.0, 12.0).expect("45 deg")),
            ),
            DraftingAnnotation::new(
                "weld",
                [200.0, 200.0],
                AnnotationContent::Welding(
                    WeldingSymbol::new(WeldType::Fillet, 3.0)
                        .expect("fillet 3")
                        .with_length(Some(20.0))
                        .expect("length"),
                ),
            ),
        ],
    };
    let export = AnalyticalHlrEngine::export_drawing_dxf_with_extras(
        &solid,
        &plate_seeds(),
        &spec(),
        &DrawingLayoutOptions::default(),
        &extras,
    )
    .expect("the callouts must export");
    let entities = parse_dxf(&export.text);

    // Chamfer + counterbore: leader + requirement text on the ANNOTATIONS layer.
    let texts: Vec<String> = texts_on(&entities, "ANNOTATIONS")
        .iter()
        .map(|t| t.text.clone())
        .collect();
    assert!(
        texts.iter().any(|text| text == "C2"),
        "the 45 deg chamfer prints `C2`, got {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "%%c16 DOWN 8 THRU %%c9"),
        "the counterbore prints its diameter, depth and through hole, got {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "45 deg"),
        "the angle prints in degrees, got {texts:?}"
    );

    // The angular dimension is a real native ARC of radius 12 sweeping 45 degrees.
    let arcs = arcs_on(&entities, "ANNOTATIONS");
    assert_eq!(
        arcs.len(),
        1,
        "the angular dimension must be one native ARC, got {arcs:?}"
    );
    let (centre, radius, start, end) = arcs[0];
    assert!((centre.0 - 120.0).abs() < 1e-6 && (centre.1 - 200.0).abs() < 1e-6);
    assert!((radius - 12.0).abs() < 1e-6, "arc radius {}", radius);
    let sweep = (end - start).rem_euclid(360.0);
    assert!(
        (sweep - 45.0).abs() < 1e-6,
        "arc sweep {sweep} must equal the stated 45 deg"
    );
    // …and the two rays are drawn from the same vertex at 0 and 45 degrees.
    let lines = lines_on(&entities, "ANNOTATIONS");
    let rays: Vec<f64> = lines
        .iter()
        .filter(|(a, _)| (a.0 - 120.0).abs() < 1e-6 && (a.1 - 200.0).abs() < 1e-6)
        .map(|(a, b)| sub(*b, *a).1.atan2(sub(*b, *a).0).to_degrees().rem_euclid(360.0))
        .collect();
    assert_eq!(rays.len(), 2, "an angular dimension draws two rays, got {rays:?}");
    let angular_span = (rays[0] - rays[1]).abs();
    assert!(
        (angular_span - 45.0).abs() < 1e-6 || (360.0 - angular_span - 45.0).abs() < 1e-6,
        "the rays span 45 deg, measured {angular_span}"
    );

    // The fillet weld: reference line + arrow + a closed right triangle whose legs are equal.
    let weld_lines = lines_on(&entities, "WELD");
    let weld_texts: Vec<String> = texts_on(&entities, "WELD").iter().map(|t| t.text.clone()).collect();
    assert!(
        weld_texts.iter().any(|text| text == "FILLET 3-20"),
        "the weld requirement prints size and length, got {weld_texts:?}"
    );
    // Find a closed triangle: three segments among the weld lines that meet end to end.
    let mut triangle: Option<[((f64, f64), (f64, f64)); 3]> = None;
    for (i, a) in weld_lines.iter().enumerate() {
        for (j, b) in weld_lines.iter().enumerate().skip(i + 1) {
            for c in weld_lines.iter().skip(j + 1) {
                let candidate = [*a, *b, *c];
                if is_closed_triangle(&candidate) {
                    triangle = Some(candidate);
                }
            }
        }
    }
    let triangle = triangle.expect("the fillet weld symbol is a closed triangle");
    // The three distinct corners of the triangle, then its interior angles.
    let mut vertices: Vec<(f64, f64)> = Vec::new();
    for (a, b) in &triangle {
        for point in [*a, *b] {
            if !vertices.iter().any(|known| norm(sub(*known, point)) < 1e-6) {
                vertices.push(point);
            }
        }
    }
    assert_eq!(
        vertices.len(),
        3,
        "a closed triangle has three distinct corners: {vertices:?}"
    );
    let angles: Vec<f64> = (0..3)
        .map(|index| {
            angle_between(
                sub(vertices[(index + 1) % 3], vertices[index]),
                sub(vertices[(index + 2) % 3], vertices[index]),
            )
        })
        .collect();
    assert!(
        angles.iter().any(|angle| (angle - 90.0).abs() < 1e-4),
        "the fillet weld symbol has a right angle, measured {angles:?}"
    );
    // A fillet symbol is an isosceles right triangle: two 5 mm legs and a 5*sqrt(2) hypotenuse.
    let mut sides: Vec<f64> = (0..3)
        .map(|index| norm(sub(vertices[(index + 1) % 3], vertices[index])))
        .collect();
    sides.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        (sides[0] - 5.0).abs() < 1e-5 && (sides[1] - 5.0).abs() < 1e-5,
        "the fillet symbol's legs are 5 mm, got {sides:?}"
    );
    assert!(
        (sides[2] - 5.0 * std::f64::consts::SQRT_2).abs() < 1e-5,
        "the hypotenuse is 5*sqrt(2), got {sides:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Honesty: unsupported symbols and impossible tables are refused by name
// ---------------------------------------------------------------------------------------------

#[test]
fn unsupported_annotations_and_impossible_boms_are_refused_by_name() {
    let solid = plate();
    let options = DrawingLayoutOptions::default();
    let unsupported = DrawingExtras {
        bom: None,
        annotations: vec![DraftingAnnotation::new(
            "profile_of_a_surface_datums_only",
            [40.0, 120.0],
            AnnotationContent::Unsupported {
                kind: "CMM_REPORT_TABLE".to_string(),
            },
        )],
    };
    let error = AnalyticalHlrEngine::export_drawing_dxf_with_extras(&solid, &[], &spec(), &options, &unsupported)
        .expect_err("an unknown annotation kind must be refused");
    assert!(
        error.contains("CMM_REPORT_TABLE") && error.contains("approximate symbol"),
        "the refusal must name the kind and say no symbol is invented: {error}"
    );

    // An unknown ISO characteristic is refused by name, not silently mapped.
    let error = GeometricCharacteristic::from_code("WAVINESS").expect_err("not a characteristic");
    assert!(error.contains("WAVINESS"), "{error}");

    // A BOM row that lists no part is a lie.
    let error = BomItem::new(4, "GHOST", 0, "NONE").expect_err("quantity 0 must be refused");
    assert!(error.contains("quantity 0"), "{error}");
    let items = vec![
        BomItem::new(1, "A", 1, "S").expect("row"),
        BomItem::new(1, "B", 1, "S").expect("row"),
    ];
    let error = AssemblyBom::new(items).expect_err("a duplicate position number must be refused");
    assert!(error.contains("used twice"), "{error}");

    // A table that would overflow the frame is refused instead of being clipped.
    let tall = AssemblyBom::new(
        (1..=40)
            .map(|index| BomItem::new(index, "PART", 1, "S").expect("row"))
            .collect(),
    )
    .expect("a valid 40-row BOM");
    let extras = DrawingExtras {
        bom: Some(tall),
        annotations: Vec::new(),
    };
    let small = SheetFormat::new(SheetSize::A3, SheetStandard::Iso);
    let options = DrawingLayoutOptions {
        projection: aether_kernel::hlr_drafting::ProjectionAngle::ThirdAngle,
        include_iso: Some(false),
        sheet: small,
    };
    let error = AnalyticalHlrEngine::export_drawing_dxf_with_extras(&solid, &[], &spec(), &options, &extras)
        .expect_err("a 40-row BOM cannot fit an A3 frame");
    assert!(
        error.contains("larger sheet") && error.contains("above the title block"),
        "the refusal must say the table does not fit: {error}"
    );

    // A chamfer beyond 90 degrees is not a chamfer.
    let error = ChamferCallout::new(2.0, 90.0).expect_err("90 deg is not a chamfer");
    assert!(error.contains("not a chamfer"), "{error}");
    // An angular callout whose value disagrees with its rays is refused.
    let error = AngularCallout::new(30.0, 0.0, 45.0, 10.0).expect_err("value and arc must agree");
    assert!(error.contains("rays span"), "{error}");
}

// ---------------------------------------------------------------------------------------------
// A0–A4 × GB / ISO / ANSI: fifteen sheets, fifteen frames, measured from the file
// ---------------------------------------------------------------------------------------------

#[test]
fn every_sheet_size_and_standard_draws_its_own_frame() {
    let solid = plate();
    let mut checked = 0usize;
    let mut sheet_measurements: Vec<String> = Vec::new();
    for size in SheetSize::ALL {
        for standard in SheetStandard::ALL {
            let sheet = SheetFormat::new(size, standard);
            let options = DrawingLayoutOptions {
                projection: aether_kernel::hlr_drafting::ProjectionAngle::ThirdAngle,
                include_iso: Some(true),
                sheet,
            };
            let export = AnalyticalHlrEngine::export_drawing_dxf_with_extras(
                &solid,
                &plate_seeds(),
                &spec(),
                &options,
                &DrawingExtras::default(),
            )
            .unwrap_or_else(|error| panic!("{size:?}/{standard:?} must export: {error}"));
            let entities = parse_dxf(&export.text);
            let (frame_min, frame_max) = sheet.frame_rect();
            let frame_lines = lines_on(&entities, "FRAME");
            assert_eq!(frame_lines.len(), 4, "{size:?}/{standard:?}: the frame is four sides");
            let box_ = frame_lines.iter().fold(
                (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
                |acc, (a, b)| {
                    (
                        acc.0.min(a.0).min(b.0),
                        acc.1.min(a.1).min(b.1),
                        acc.2.max(a.0).max(b.0),
                        acc.3.max(a.1).max(b.1),
                    )
                },
            );
            assert!(
                (box_.0 - frame_min.x).abs() < 1e-6
                    && (box_.1 - frame_min.y).abs() < 1e-6
                    && (box_.2 - frame_max.x).abs() < 1e-6
                    && (box_.3 - frame_max.y).abs() < 1e-6,
                "{size:?}/{standard:?}: frame {box_:?} must equal the margins-derived rect ({}, {}, {}, {})",
                frame_min.x,
                frame_min.y,
                frame_max.x,
                frame_max.y
            );
            // The title block states this very standard and size.
            let title: Vec<String> = texts_on(&entities, "TITLE_BLOCK")
                .iter()
                .map(|text| text.text.clone())
                .collect();
            let expected = format!("{} {}", standard.id(), size.label());
            assert!(
                title.iter().any(|text| text == &expected),
                "{size:?}/{standard:?}: the title block must print `{expected}`, got {title:?}"
            );
            // The title block lives inside the frame.
            let (title_min, title_max) = sheet.title_block_rect();
            assert!(title_min.x >= frame_min.x - 1e-6 && title_max.x <= frame_max.x + 1e-6);
            assert!(title_min.y >= frame_min.y - 1e-6 && title_max.y <= frame_max.y + 1e-6);
            // Every visible view edge stays inside the frame (the scale search really fits).
            for (a, b) in lines_on(&entities, "VISIBLE_OUTLINE") {
                for point in [a, b] {
                    assert!(
                        point.0 >= frame_min.x - 1e-6
                            && point.0 <= frame_max.x + 1e-6
                            && point.1 >= frame_min.y - 1e-6
                            && point.1 <= frame_max.y + 1e-6,
                        "{size:?}/{standard:?}: view geometry {point:?} escapes the frame {:?}..{:?}",
                        frame_min,
                        frame_max
                    );
                }
            }
            assert!(export.view_count >= 3, "{size:?}/{standard:?}: views missing");
            sheet_measurements.push(format!(
                "{:?}/{:?} sheet={:.1}x{:.1} frame=({:.3},{:.3})..({:.3},{:.3}) title=({:.3},{:.3})..({:.3},{:.3}) scale=1/{}",
                size,
                standard,
                sheet.width_mm(),
                sheet.height_mm(),
                frame_min.x,
                frame_min.y,
                frame_max.x,
                frame_max.y,
                title_min.x,
                title_min.y,
                title_max.x,
                title_max.y,
                export.scale_denominator
            ));
            checked += 1;
        }
    }
    assert_eq!(checked, 15, "five sizes x three standards");
    write_evidence("wp_21_2_frames.log", &sheet_measurements.join("\n"));
}
