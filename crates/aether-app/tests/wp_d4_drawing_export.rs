//! WP-D4 acceptance through the **product entry points**: the parametric 2D drawing channel
//! (`POST /api/export/drawing_dxf` / `drawing_svg` / `POST /api/drawing/summary`).
//!
//! Register M06 (critical: "no dimensions/title-block drawing, exported DXF has 0 DIMENSION and 0
//! TEXT") and register A11 (HLR geometry loss / projection alignment) are closed here on the HTTP
//! surface the workbench drives:
//!
//! * [`drawing_dims_match_3d_1e6_via_http`] — every `DIMENSION` entity encodes 1e-6-exactly one of
//!   the model's own `@param` values *and* the corresponding 3D size; changing a parameter changes
//!   the drawing (the dimension table is not hard-coded);
//! * [`dxf_has_dimension_and_text_via_http`] — the DXF carries >= 3 native `DIMENSION` entities and
//!   `TEXT` entities (part name / material / scale / date in the title block) plus a hatched
//!   section view with its A-A cutting line;
//! * [`drawing_dimension_source_includes_sketch_constraints`] — the dimension source really is
//!   `@param` **and** planar-sketch distance constraints (the summary reports which is which, with
//!   a 1e-6 match residual to recomputed 3D measurements);
//! * [`drawing_channel_refuses_without_a_dimension_source`] — a drawing is never fabricated: no
//!   evaluated solid, no source dimensions, or an unanchored source value is an explicit 409.
use aether_app::server::LiveAppBackend;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

/// OCCT's process-global initialisation is not safe from two threads at once (same lock convention
/// as `wp_k5_default_occt.rs` / `occt_mcp_smoke.rs`).
static OCCT_APP_LOCK: Mutex<()> = Mutex::new(());

fn app_lock() -> MutexGuard<'static, ()> {
    OCCT_APP_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Parametric plate: all four dimensions come from `@param` declarations.
const PARAMETRIC_PLATE: &str = r#"
@param(group = "Plate", min = 80mm, max = 220mm) param L = 120.0mm;
@param(group = "Plate", min = 60mm, max = 160mm) param W = 90.0mm;
@param(group = "Plate", min = 10mm, max = 60mm) param T = 30.0mm;
@param(group = "Hole", min = 4mm, max = 40mm) param hole_d = 20.0mm;
let plate = box(dx = L, dy = W, dz = T)
    |> drill_hole(center = [L * 0.5, W * 0.5, -5mm], diameter = hole_d, depth = T + 10mm, axis = [0mm, 0mm, 1mm]);
"#;

/// Same shape, but the plan dimensions come from the planar sketch's distance constraints and only
/// the plate thickness / hole diameter come from `@param`.
const SKETCH_AND_PARAM_PLATE: &str = r#"
@param(group = "Plate", min = 10mm, max = 60mm) param T = 30.0mm;
@param(group = "Hole", min = 4mm, max = 40mm) param hole_d = 20.0mm;
sketch plate_profile {
    point p0 = [0.0, 0.0];
    point p1 = [120.0, 0.0];
    point p2 = [120.0, 90.0];
    point p3 = [0.0, 90.0];
    line l0(p0, p1);
    line l1(p1, p2);
    line l2(p2, p3);
    line l3(p3, p0);
    distance(p0, p1, 120.0);
    distance(p1, p2, 90.0);
}
let plate = box(dx = 120.0mm, dy = 90.0mm, dz = T)
    |> drill_hole(center = [60mm, 45mm, -5mm], diameter = hole_d, depth = T + 10mm, axis = [0mm, 0mm, 1mm]);
"#;

fn evaluate(backend: &LiveAppBackend, source: &str) {
    let body = serde_json::to_vec(&json!({ "source_code": source, "density_kg_m3": 7850.0 })).unwrap();
    let (status, _, response) = backend.dispatch_http("POST", "/api/evaluate", &body);
    assert_eq!(status, 200, "evaluation failed: {}", String::from_utf8_lossy(&response));
}

fn export(backend: &LiveAppBackend, kind: &str, extra: Value) -> (u16, &'static str, Vec<u8>) {
    let mut body = extra;
    if !body.is_object() {
        body = json!({});
    }
    backend.dispatch_http(
        "POST",
        &format!("/api/export/{}", kind),
        &serde_json::to_vec(&body).unwrap(),
    )
}

fn summary(backend: &LiveAppBackend, extra: Value) -> (u16, Value) {
    let (status, _, body) = backend.dispatch_http("POST", "/api/drawing/summary", &serde_json::to_vec(&extra).unwrap());
    let payload: Value =
        serde_json::from_slice(&body).unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&body) }));
    (status, payload)
}

fn title(part_name: &str) -> Value {
    json!({
        "part_name": part_name,
        "material": "WP-D4-MATERIAL STEEL",
        "date": "2026-12-06",
        "drawing_number": "AETHER-D4-001",
        "revision": "B",
        "section_axis": 2,
        "section_offset_mm": 15.0,
    })
}

/// Minimal DXF reader: `(entity type, group code -> values)` from the ENTITIES/BLOCKS sections.
fn parse_dxf_entities(dxf: &str) -> Vec<(String, BTreeMap<i32, Vec<String>>)> {
    let lines: Vec<&str> = dxf.lines().collect();
    let mut out: Vec<(String, BTreeMap<i32, Vec<String>>)> = Vec::new();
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
            out.push((value.to_string(), BTreeMap::new()));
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

fn dimension_measurements(dxf: &str) -> Vec<f64> {
    parse_dxf_entities(dxf)
        .into_iter()
        .filter(|(kind, _)| kind == "DIMENSION")
        .filter_map(|(_, groups)| {
            groups
                .get(&42)
                .and_then(|values| values.first())
                .and_then(|value| value.trim().parse::<f64>().ok())
        })
        .collect()
}

fn text_values(dxf: &str) -> Vec<String> {
    let mut texts = Vec::new();
    for (kind, groups) in parse_dxf_entities(dxf) {
        if kind == "TEXT" || kind == "MTEXT" {
            if let Some(values) = groups.get(&1) {
                texts.extend(values.iter().cloned());
            }
        }
    }
    texts
}

fn assert_measurements_include(measurements: &[f64], expected: &[f64]) {
    for want in expected {
        assert!(
            measurements.iter().any(|m| (m - want).abs() <= 1e-6),
            "drawing dimension {want} cm is missing from the DXF measurements {measurements:?}"
        );
    }
}

/// M06 criterion `drawing_dims_match_3d_1e6`: drawing dimensions == source `@param` values == the
/// measured 3D model size (1e-6), and a parameter change moves the drawing.
#[test]
fn drawing_dims_match_3d_1e6_via_http() {
    let _guard = app_lock();
    let backend = LiveAppBackend::new();
    evaluate(&backend, PARAMETRIC_PLATE);

    let (status, content_type, body) = export(&backend, "drawing_dxf", title("AETHER-D4-PLATE"));
    assert_eq!(status, 200, "drawing export failed: {}", String::from_utf8_lossy(&body));
    assert_eq!(content_type, "text/plain");
    let dxf = String::from_utf8(body).expect("DXF must be UTF-8/ASCII text");

    // 3D model sizes of the source above: 120 x 90 x 30 plate with a 20 mm through bore.
    let measurements = dimension_measurements(&dxf);
    assert!(
        measurements.len() >= 3,
        "at least 3 dimensions are required, got {measurements:?}"
    );
    assert_measurements_include(&measurements, &[120.0, 90.0, 30.0, 20.0]);

    // The summary reports the 1e-6 match against independently re-measured 3D quantities.
    let (summary_status, payload) = summary(&backend, title("AETHER-D4-PLATE"));
    assert_eq!(summary_status, 200, "summary failed: {payload}");
    assert_eq!(payload["supported"], true);
    assert_eq!(payload["dimension_count"], 4, "{payload}");
    assert_eq!(
        payload["unmatched_seeds"].as_array().map(|a| a.len()),
        Some(0),
        "{payload}"
    );
    for dimension in payload["dimensions"].as_array().expect("dimensions") {
        let residual = dimension["residual_mm"].as_f64().expect("residual");
        assert!(
            residual <= 1e-6,
            "dimension is not 1e-6-exact against the 3D model: {dimension}"
        );
    }

    // Parametric: change L 120 -> 150 and re-evaluate; the drawing must follow the model.
    let changed = PARAMETRIC_PLATE.replace("param L = 120.0mm", "param L = 150.0mm");
    evaluate(&backend, &changed);
    let (status2, _, body2) = export(&backend, "drawing_dxf", title("AETHER-D4-PLATE-150"));
    assert_eq!(status2, 200, "{}", String::from_utf8_lossy(&body2));
    let dxf2 = String::from_utf8(body2).expect("DXF text");
    let measurements2 = dimension_measurements(&dxf2);
    assert_measurements_include(&measurements2, &[150.0, 90.0, 30.0, 20.0]);
    assert!(
        !measurements2.iter().any(|m| (m - 120.0).abs() <= 1e-6),
        "the old hard-coded plan width 120 must not survive the parameter change: {measurements2:?}"
    );
}

/// M06 criterion `dxf_has_dimension_and_text`: native DIMENSION entities + TEXT title block, and a
/// section view with hatch lines and an A-A cutting line.
#[test]
fn dxf_has_dimension_and_text_via_http() {
    let _guard = app_lock();
    let backend = LiveAppBackend::new();
    evaluate(&backend, PARAMETRIC_PLATE);
    let (status, _, body) = export(&backend, "drawing_dxf", title("AETHER-D4-TITLEBLOCK"));
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let dxf = String::from_utf8(body).expect("DXF text");

    let dimension_count = parse_dxf_entities(&dxf)
        .iter()
        .filter(|(kind, _)| kind == "DIMENSION")
        .count();
    assert!(
        dimension_count >= 3,
        "DXF must carry at least 3 native DIMENSION entities, got {dimension_count}"
    );

    let texts = text_values(&dxf);
    assert!(
        texts.iter().any(|t| t.contains("AETHER-D4-TITLEBLOCK")),
        "DXF TEXT entities must include the part name, got {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("WP-D4-MATERIAL")),
        "title block must print the material, got {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("SCALE")),
        "title block must print the drawing scale, got {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("2026-12-06")),
        "title block must print the requested date, got {texts:?}"
    );

    // Section view: boundary geometry, 45-degree hatch lines and the A-A cutting line.
    assert!(
        texts.iter().any(|t| t.contains("SECTION A-A")),
        "section view label missing: {texts:?}"
    );
    assert!(dxf.contains("SECTION_VIEW"), "section contour layer missing");
    assert!(dxf.contains("SECTION_LINE"), "A-A cutting line layer missing");
    let hatch = dxf.matches("SECTION_HATCH").count();
    assert!(hatch > 10, "the section must be hatched, got {hatch} hatch records");

    // A11: the Z-axis bore's rim is a native CIRCLE in the top view of the delivered DXF, and the
    // SVG channel shows the same circle as an <circle> element.
    assert!(
        dxf.contains("\nCIRCLE\n"),
        "the bore rim must be a native DXF CIRCLE entity"
    );
    let (svg_status, svg_ct, svg_body) = export(&backend, "drawing_svg", title("AETHER-D4-TITLEBLOCK"));
    assert_eq!(svg_status, 200, "{}", String::from_utf8_lossy(&svg_body));
    assert_eq!(svg_ct, "image/svg+xml");
    let svg = String::from_utf8(svg_body).expect("SVG text");
    assert!(svg.starts_with("<svg"), "drawing SVG must be a real SVG document");
    assert!(svg.contains("<circle"), "SVG must carry native circles for hole rims");
    assert!(svg.contains("SECTION A-A"), "SVG must carry the section view");
    assert!(
        svg.contains("PART NAME: AETHER-D4-TITLEBLOCK"),
        "SVG title block must print the part name"
    );
}

/// M06 `尺寸源定义`: the drawing's dimensions come from `@param` **and** sketch constraints, and the
/// summary names which source each dimension has.
#[test]
fn drawing_dimension_source_includes_sketch_constraints() {
    let _guard = app_lock();
    let backend = LiveAppBackend::new();
    evaluate(&backend, SKETCH_AND_PARAM_PLATE);

    let (status, payload) = summary(&backend, title("AETHER-D4-SKETCH-SOURCE"));
    assert_eq!(status, 200, "summary failed: {payload}");
    assert_eq!(payload["dimension_count"], 4, "{payload}");
    let dimensions = payload["dimensions"].as_array().expect("dimensions");
    let sketch_dims: Vec<&Value> = dimensions
        .iter()
        .filter(|d| d["source"].as_str() == Some("SketchDistance"))
        .collect();
    assert_eq!(
        sketch_dims.len(),
        2,
        "the twoplan sketch distance constraints must be two of the four dimensions: {payload}"
    );
    let sketch_values: Vec<f64> = sketch_dims.iter().map(|d| d["value_mm"].as_f64().unwrap()).collect();
    assert_measurements_include(&sketch_values, &[120.0, 90.0]);
    let parameter_dims = dimensions
        .iter()
        .filter(|d| d["source"].as_str() == Some("Parameter"))
        .count();
    assert_eq!(
        parameter_dims, 2,
        "@param T and hole_d must supply the other two: {payload}"
    );
    for dimension in dimensions {
        assert!(
            dimension["residual_mm"].as_f64().unwrap() <= 1e-6,
            "every source dimension must match a measured 3D quantity: {dimension}"
        );
    }

    // The DXF of the same source really carries those four measurements.
    let (dxf_status, _, body) = export(&backend, "drawing_dxf", title("AETHER-D4-SKETCH-SOURCE"));
    assert_eq!(dxf_status, 200, "{}", String::from_utf8_lossy(&body));
    let measurements = dimension_measurements(&String::from_utf8(body).expect("DXF text"));
    assert_measurements_include(&measurements, &[120.0, 90.0, 30.0, 20.0]);
}

/// Honesty: the drawing channel refuses explicitly instead of fabricating a drawing or dimensions.
#[test]
fn drawing_channel_refuses_without_a_dimension_source() {
    let _guard = app_lock();
    let backend = LiveAppBackend::new();

    // 1. Nothing evaluated yet.
    let (status, content_type, body) = export(&backend, "drawing_dxf", json!({}));
    assert_eq!(
        status,
        409,
        "an empty workspace must be refused: {}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(content_type, "application/json");
    let error: Value = serde_json::from_slice(&body).expect("refusal must be JSON");
    assert!(
        error["error"].as_str().unwrap_or("").contains("no evaluated solid"),
        "refusal must name the missing state: {error}"
    );

    // 2. A model whose source declares no dimension source at all.
    evaluate(&backend, "let plate = box(dx = 50.0mm, dy = 50.0mm, dz = 50.0mm);");
    let (status, _, body) = export(&backend, "drawing_dxf", json!({}));
    assert_eq!(
        status,
        409,
        "a source without dimensions must be refused: {}",
        String::from_utf8_lossy(&body)
    );
    let error: Value = serde_json::from_slice(&body).expect("refusal must be JSON");
    assert!(
        error["error"].as_str().unwrap_or("").contains("dimension source"),
        "refusal must name the missing dimension source: {error}"
    );

    // 3. A declared dimension that does not exist in the 3D model is never invented.
    evaluate(
        &backend,
        "@param(group = \"Ghost\", min = 1mm, max = 100mm) param ghost = 55.0mm;\n\
         let plate = box(dx = 50.0mm, dy = 50.0mm, dz = 50.0mm);",
    );
    let (status, _, body) = export(&backend, "drawing_dxf", json!({}));
    assert_eq!(
        status,
        409,
        "an unanchored source dimension must be refused, not fabricated: {}",
        String::from_utf8_lossy(&body)
    );
    let error: Value = serde_json::from_slice(&body).expect("refusal must be JSON");
    assert!(
        error["error"].as_str().unwrap_or("").contains("anchored"),
        "refusal must explain that no source dimension could be anchored: {error}"
    );
}
