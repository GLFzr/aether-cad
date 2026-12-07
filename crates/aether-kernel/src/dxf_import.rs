//! ASCII DXF import: read a 2D drawing's `LINE` / `ARC` / `CIRCLE` / `LWPOLYLINE` entities and
//! assemble them into **closed, extrudable sketch profiles** (WP-D6, register M05).
//!
//! # What "import" means here
//!
//! The product entry owns the file format, not the geometry: this module turns DXF groups into
//! [`crate::profile2d::ProfileSegment`]s and hands them to the shared chaining/area code, so a DXF
//! and an IGES drawing with the same outline produce the *same* profile, area and bbox. The result
//! is an outer boundary plus its holes, tessellated to a caller-chosen chord tolerance, i.e. exactly
//! the shape an extrusion can sweep — not a loose collection of lines.
//!
//! # Refusal policy (this is the point of the WP)
//!
//! A profile importer that quietly glues a 0.1 mm gap shut, or that repairs a bow-tie, delivers a
//! different part than the one drawn. So every ambiguity is an **explicit `Err`**:
//!
//! * a chain that does not close back onto its first vertex (the gap is quoted);
//! * a loop that crosses itself (the crossing point is quoted);
//! * a vertex where three or more segment ends meet (the loop would be a guess);
//! * a geometric entity type this reader does not understand (`SPLINE`, `ELLIPSE`, legacy
//!   `POLYLINE`, block references …): skipping it would silently drop geometry that may belong to
//!   the profile;
//! * a degenerate (zero-length) segment, a non-positive radius, a malformed group pair, a binary
//!   DXF, or a file with no `ENTITIES` section at all.
//!
//! Annotation entities (`TEXT`, `MTEXT`, `DIMENSION`, `LEADER`, `HATCH`, …) are **not** geometry:
//! they are counted and reported, and they do not make the import degraded — a drawing's title block
//! is not part of its profile.
//!
//! # Units
//!
//! Coordinates are converted to millimetres from the header's `$INSUNITS`. A file that declares no
//! units is read as millimetres and says so (`units_source = "assumed_mm"`); a file that declares a
//! unit this reader has no factor for is refused rather than silently reported in the wrong unit.

use std::collections::BTreeMap;

use crate::profile2d::{
    assemble_composite, chain_segments, find_self_intersections, CompositeProfile, ProfileSegment,
    DEFAULT_CHORD_TOLERANCE_MM, DEFAULT_ENDPOINT_TOLERANCE_MM,
};

/// Entity types this reader converts into profile segments.
const SUPPORTED_GEOMETRIC: [&str; 4] = ["LINE", "ARC", "CIRCLE", "LWPOLYLINE"];

/// Entity types that are drawings, not geometry: counted, reported, never converted.
const NON_GEOMETRIC: [&str; 19] = [
    "TEXT",
    "MTEXT",
    "DIMENSION",
    "LEADER",
    "MULTILEADER",
    "HATCH",
    "POINT",
    "ATTDEF",
    "ATTRIB",
    "VIEWPORT",
    "WIPEOUT",
    "IMAGE",
    "TOLERANCE",
    "ACAD_PROXY_ENTITY",
    "RAY",
    "XLINE",
    "MLEADER",
    "MPOLYGON",
    "TABLECONTENT",
];

/// How the caller wants the drawing read.
#[derive(Debug, Clone)]
pub struct DxfImportOptions {
    /// Distance (mm) within which two segment endpoints are the same vertex.
    pub endpoint_tolerance_mm: f64,
    /// Chord deviation (mm) of the extrudable tessellated polygon.
    pub chord_tolerance_mm: f64,
    /// When `Some`, only entities on these layers take part in the profile. A drawing exported with
    /// visible/hidden/centre layers can therefore import its visible outline alone. Entities on
    /// other layers are counted (`skipped_layer_entity_count`), never silently dropped in silence.
    pub layers: Option<Vec<String>>,
}

impl Default for DxfImportOptions {
    fn default() -> Self {
        Self {
            endpoint_tolerance_mm: DEFAULT_ENDPOINT_TOLERANCE_MM,
            chord_tolerance_mm: DEFAULT_CHORD_TOLERANCE_MM,
            layers: None,
        }
    }
}

/// One imported entity, as reported back (kept compact: a drawing has thousands of these).
#[derive(Debug, Clone)]
pub struct DxfEntitySummary {
    pub kind: &'static str,
    pub layer: String,
    /// Segment count this entity contributed (`1` for a line/arc/circle, one per LWPOLYLINE span).
    pub segment_count: usize,
}

/// The result of importing one DXF drawing.
#[derive(Debug, Clone)]
pub struct DxfImportReport {
    /// Number of source entities read, by DXF entity type (`LINE` -> 12, `CIRCLE` -> 2, …).
    pub entity_counts: BTreeMap<String, usize>,
    /// Per-layer source entity count (all layers, before any layer filter).
    pub layer_counts: BTreeMap<String, usize>,
    /// Entities skipped because they were not on a requested layer.
    pub skipped_layer_entity_count: usize,
    /// Annotation/annotation-like entities skipped because they carry no profile geometry.
    pub skipped_non_geometric_count: usize,
    /// `$ACADVER` value when the header declared one.
    pub acad_version: Option<String>,
    /// `$INSUNITS` group value when the header declared one.
    pub insunits_code: Option<i32>,
    /// Human-readable unit label the coordinates were converted from.
    pub source_units: String,
    /// `"declared"` when `$INSUNITS` named the unit, `"assumed_mm"` when the header was silent.
    pub units_source: &'static str,
    /// Factor applied to source coordinates to reach millimetres.
    pub length_scale_to_mm: f64,
    /// Per-entity detail, in file order (only ents that took part in the profile).
    pub entities: Vec<DxfEntitySummary>,
    /// The assembled closed profiles.
    pub profile: CompositeProfile,
    /// Number of `ENTITIES`-section records that carried a coordinate in Z outside the drawing
    /// plane. Non-zero means the profile was projected onto `Z = 0` (reported, not hidden).
    pub out_of_plane_entity_count: usize,
    /// Segments that encoded a curve an earlier segment already encoded (see
    /// [`crate::profile2d::ChainOutcome::duplicate_segments`]). `AETHER-CAD`'s own HLR TOP-view
    /// export duplicates every outline edge, so a non-zero value here is normal for that channel.
    pub duplicate_segment_count: usize,
}

impl DxfImportReport {
    /// Number of closed loops in the drawing (outer boundaries + holes).
    pub fn profile_count(&self) -> usize {
        self.profile.loops.len()
    }
}

/// One (group code, value) pair of an ASCII DXF file.
#[derive(Debug, Clone)]
struct DxfGroup {
    code: i32,
    value: String,
}

/// Parse an ASCII DXF drawing into closed profiles.
pub fn import_dxf_profile(text: &str) -> Result<DxfImportReport, String> {
    import_dxf_profile_with_options(text, &DxfImportOptions::default())
}

/// [`import_dxf_profile`] with explicit tolerances and an optional layer filter.
pub fn import_dxf_profile_with_options(text: &str, options: &DxfImportOptions) -> Result<DxfImportReport, String> {
    if text.trim().is_empty() {
        return Err("the DXF payload is empty (0 bytes); refusing to import nothing".to_string());
    }
    if text.trim_start().starts_with("AutoCAD Binary DXF") {
        return Err(
            "the payload is a binary DXF (its first line is `AutoCAD Binary DXF`); this reader imports ASCII \
             DXF only, and a binary drawing must be re-exported as ASCII"
                .to_string(),
        );
    }
    let groups = parse_groups(text)?;
    let header = HeaderFacts::read(&groups);

    let mut entity_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut layer_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut entities: Vec<DxfEntitySummary> = Vec::new();
    let mut segments: Vec<ProfileSegment> = Vec::new();
    let mut skipped_layer_entity_count = 0;
    let mut skipped_non_geometric_count = 0;
    let mut out_of_plane_entity_count = 0;
    let mut saw_entities_section = false;

    for (entity_type, fields) in iterate_entities(&groups, &mut saw_entities_section)? {
        let layer = fields
            .iter()
            .find(|(code, _)| *code == 8)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| "0".to_string());
        *layer_counts.entry(layer.clone()).or_insert(0) += 1;
        *entity_counts.entry(entity_type.clone()).or_insert(0) += 1;

        let selected = options
            .layers
            .as_ref()
            .map(|layers| layers.iter().any(|wanted| wanted == &layer))
            .unwrap_or(true);
        if !selected {
            skipped_layer_entity_count += 1;
            continue;
        }

        let entity_segments = match entity_type.as_str() {
            "LINE" => vec![read_line(&fields)?],
            "ARC" => vec![read_arc(&fields)?],
            "CIRCLE" => vec![read_circle(&fields)?],
            "LWPOLYLINE" => read_lwpolyline(&fields)?,
            other if NON_GEOMETRIC.contains(&other) => {
                skipped_non_geometric_count += 1;
                continue;
            }
            other => {
                return Err(format!(
                    "the DXF contains a {other} entity, which this reader cannot convert into profile \
                     geometry; skipping it would silently drop curves that may belong to the profile, so the \
                     drawing is refused. Re-export the outline as one of the supported entity types ({})",
                    SUPPORTED_GEOMETRIC.join(" / ")
                ));
            }
        };

        if entity_segments
            .iter()
            .any(|segment| segment.is_degenerate(options.endpoint_tolerance_mm))
        {
            return Err(format!(
                "the DXF {entity_type} entity on layer `{layer}` collapses to a zero-length segment (or an arc \
                 with a non-positive radius); a degenerate segment cannot be part of a closed profile"
            ));
        }
        if z_extent_exceeded(&entity_type, &fields, options.endpoint_tolerance_mm) {
            out_of_plane_entity_count += 1;
        }
        let segment_count = entity_segments.len();
        segments.extend(entity_segments);
        entities.push(DxfEntitySummary {
            kind: match entity_type.as_str() {
                "LINE" => "LINE",
                "ARC" => "ARC",
                "CIRCLE" => "CIRCLE",
                _ => "LWPOLYLINE",
            },
            layer,
            segment_count,
        });
    }

    if !saw_entities_section {
        return Err(
            "the DXF payload carries no ENTITIES section; a drawing without entities has no profile to \
             import"
                .to_string(),
        );
    }
    if segments.is_empty() {
        return Err(format!(
            "the DXF ENTITIES section produced no profile geometry: {} entity record(s) were read but none was \
             a supported LINE / ARC / CIRCLE / LWPOLYLINE{}",
            entity_counts.values().sum::<usize>(),
            if skipped_layer_entity_count > 0 {
                format!(
                    " (and {skipped_layer_entity_count} entity record(s) were excluded by the requested layer \
                     filter)"
                )
            } else {
                String::new()
            }
        ));
    }

    let scale = header.length_scale_to_mm;
    if scale != 1.0 {
        for segment in &mut segments {
            *segment = scale_profile_segment(segment, scale);
        }
    }
    let chained = chain_segments(&segments, options.endpoint_tolerance_mm);
    let duplicate_segment_count = chained.duplicate_segments;
    if chained.loops.is_empty() {
        let gaps: Vec<String> = chained
            .open_chains
            .iter()
            .map(|chain| {
                format!(
                    "{:.6} mm (from [{:.6}, {:.6}] to [{:.6}, {:.6}])",
                    chain.gap_mm, chain.start[0], chain.start[1], chain.end[0], chain.end[1]
                )
            })
            .collect();
        return Err(format!(
            "the DXF drawing does not form a closed profile: {} segment(s) were read but no chain closed back \
             onto its first vertex; loose-end gap(s): {}. A profile importer must not glue a gap shut, because \
             that changes the geometry the caller drew",
            segments.len(),
            gaps.join("; ")
        ));
    }
    if !chained.open_chains.is_empty() {
        let worst = chained
            .open_chains
            .iter()
            .max_by(|left, right| {
                left.gap_mm
                    .partial_cmp(&right.gap_mm)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .expect("open_chains is not empty");
        return Err(format!(
            "the DXF drawing holds {} closed loop(s) and {} chain(s) that do not close (largest gap {:.6} mm, \
             from [{:.6}, {:.6}]); a partial profile is not imported — every chain must close",
            chained.loops.len(),
            chained.open_chains.len(),
            worst.gap_mm,
            worst.start[0],
            worst.start[1]
        ));
    }
    if chained.ambiguous_junctions > 0 {
        return Err(format!(
            "the DXF drawing has {} vertex/vertices where three or more segment ends meet; which segments form \
             which loop would be a guess, so the drawing is refused",
            chained.ambiguous_junctions
        ));
    }
    let crossings = find_self_intersections(&chained.loops, options.chord_tolerance_mm);
    if let Some(first) = crossings.first() {
        return Err(format!(
            "the DXF drawing's loop {} crosses itself at [{:.6}, {:.6}] ({} proper crossing(s) found); a \
             self-intersecting profile has no single filled region, so it is refused instead of being repaired",
            first.loop_index,
            first.point[0],
            first.point[1],
            crossings.len()
        ));
    }

    let profile = assemble_composite(&chained.loops, options.chord_tolerance_mm);
    Ok(DxfImportReport {
        entity_counts,
        layer_counts,
        skipped_layer_entity_count,
        skipped_non_geometric_count,
        acad_version: header.acad_version,
        insunits_code: header.insunits_code,
        source_units: header.source_units,
        units_source: header.units_source,
        length_scale_to_mm: scale,
        entities,
        profile,
        out_of_plane_entity_count,
        duplicate_segment_count,
    })
}

/// Header facts this reader reports (and, for units, acts on).
struct HeaderFacts {
    acad_version: Option<String>,
    insunits_code: Option<i32>,
    source_units: String,
    units_source: &'static str,
    length_scale_to_mm: f64,
}

impl HeaderFacts {
    fn read(groups: &[DxfGroup]) -> Self {
        let mut acad_version = None;
        let mut insunits_code = None;
        let mut index = 0;
        while index + 1 < groups.len() {
            if groups[index].code == 9 {
                match groups[index].value.as_str() {
                    "$ACADVER" if groups[index + 1].code == 1 => {
                        acad_version = Some(groups[index + 1].value.clone());
                    }
                    "$INSUNITS" if groups[index + 1].code == 70 => {
                        insunits_code = groups[index + 1].value.trim().parse::<i32>().ok();
                    }
                    _ => {}
                }
            }
            index += 1;
        }
        // DXF $INSUNITS codes are the AutoCAD drawing-unit enumeration. Only the length units are
        // meaningful for a 2D profile; anything else is reported by code and refused below when a
        // conversion is impossible.
        let (source_units, length_scale_to_mm) = match insunits_code {
            Some(4) => ("millimeters", 1.0),
            Some(5) => ("centimeters", 10.0),
            Some(6) => ("meters", 1000.0),
            Some(14) => ("decimeters", 100.0),
            Some(1) => ("inches", 25.4),
            Some(2) => ("feet", 304.8),
            Some(9) => ("mils", 0.0254),
            Some(10) => ("yards", 914.4),
            Some(0) | None => ("millimeters", 1.0),
            Some(other) => (unit_label_for_unknown(other), f64::NAN),
        };
        let units_source = match insunits_code {
            Some(4) | Some(5) | Some(6) | Some(14) | Some(1) | Some(2) | Some(9) | Some(10) => "declared",
            _ => "assumed_mm",
        };
        Self {
            acad_version,
            insunits_code,
            source_units: source_units.to_string(),
            units_source,
            length_scale_to_mm,
        }
    }
}

fn unit_label_for_unknown(code: i32) -> &'static str {
    let _ = code;
    "unknown_drawing_units"
}

/// Split the file into (group code, value) pairs.
fn parse_groups(text: &str) -> Result<Vec<DxfGroup>, String> {
    let mut lines: Vec<&str> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    while matches!(lines.last(), Some(line) if line.trim().is_empty()) {
        lines.pop();
    }
    if !lines.len().is_multiple_of(2) {
        return Err(format!(
            "the DXF payload has an odd number of lines ({}); an ASCII DXF is a sequence of (group code, value) \
             line pairs, so the file is truncated or is not a DXF",
            lines.len()
        ));
    }
    let mut groups = Vec::with_capacity(lines.len() / 2);
    for (index, pair) in lines.chunks(2).enumerate() {
        let code = pair[0].trim().parse::<i32>().map_err(|_| {
            format!(
                "the DXF payload is malformed at line {}: `{}` is not a numeric group code",
                index * 2 + 1,
                pair[0].trim()
            )
        })?;
        groups.push(DxfGroup {
            code,
            value: pair[1].to_string(),
        });
    }
    Ok(groups)
}

/// Walk the `ENTITIES` section, yielding `(entity type, groups)` per record.
fn iterate_entities(
    groups: &[DxfGroup],
    saw_entities_section: &mut bool,
) -> Result<Vec<(String, Vec<(i32, String)>)>, String> {
    let mut result = Vec::new();
    let mut index = 0;
    let mut section: Option<String> = None;
    let mut current: Option<(String, Vec<(i32, String)>)> = None;
    while index < groups.len() {
        let group = &groups[index];
        if group.code == 0 {
            if let Some(entity) = current.take() {
                result.push(entity);
            }
            match group.value.as_str() {
                "SECTION" => {
                    let name = groups
                        .get(index + 1)
                        .filter(|next| next.code == 2)
                        .map(|next| next.value.clone())
                        .ok_or_else(|| {
                            "the DXF payload has a SECTION record without its (2, name) group; the file is \
                             malformed"
                                .to_string()
                        })?;
                    index += 1;
                    section = Some(name);
                }
                "ENDSEC" => section = None,
                "EOF" => break,
                entity_type => {
                    if section.as_deref() == Some("ENTITIES") {
                        current = Some((entity_type.to_string(), Vec::new()));
                    }
                }
            }
        } else {
            if section.as_deref() == Some("ENTITIES") {
                *saw_entities_section = true;
            }
            if let Some((_, fields)) = current.as_mut() {
                fields.push((group.code, group.value.clone()));
            }
        }
        index += 1;
    }
    if let Some(entity) = current.take() {
        result.push(entity);
    }
    Ok(result)
}

fn field(fields: &[(i32, String)], code: i32, entity: &str) -> Result<f64, String> {
    fields
        .iter()
        .find(|(candidate, _)| *candidate == code)
        .ok_or_else(|| format!("the DXF {entity} entity is missing group code {code}; the record is incomplete"))?
        .1
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("the DXF {entity} entity has a non-numeric value for group code {code}"))
}

fn optional_field(fields: &[(i32, String)], code: i32) -> Result<Option<f64>, String> {
    match fields.iter().find(|(candidate, _)| *candidate == code) {
        Some((_, value)) => value
            .trim()
            .parse::<f64>()
            .map(Some)
            .map_err(|_| format!("a DXF entity has a non-numeric value for group code {code}")),
        None => Ok(None),
    }
}

fn read_line(fields: &[(i32, String)]) -> Result<ProfileSegment, String> {
    let start = [field(fields, 10, "LINE")?, field(fields, 20, "LINE")?];
    let end = [field(fields, 11, "LINE")?, field(fields, 21, "LINE")?];
    Ok(ProfileSegment::line(start, end))
}

fn read_arc(fields: &[(i32, String)]) -> Result<ProfileSegment, String> {
    let center = [field(fields, 10, "ARC")?, field(fields, 20, "ARC")?];
    let radius = field(fields, 40, "ARC")?;
    let start_degrees = field(fields, 50, "ARC")?;
    let end_degrees = field(fields, 51, "ARC")?;
    // DXF arcs are counter clockwise from the start angle to the end angle; a pair of equal angles
    // is the way several writers spell a full circle.
    let mut sweep_degrees = end_degrees - start_degrees;
    while sweep_degrees <= 0.0 {
        sweep_degrees += 360.0;
    }
    if !sweep_degrees.is_finite() {
        return Err("the DXF ARC entity has a non-finite angular extent".to_string());
    }
    ProfileSegment::arc(center, radius, start_degrees.to_radians(), sweep_degrees.to_radians())
        .map_err(|error| format!("the DXF ARC entity is invalid: {error}"))
}

fn read_circle(fields: &[(i32, String)]) -> Result<ProfileSegment, String> {
    let center = [field(fields, 10, "CIRCLE")?, field(fields, 20, "CIRCLE")?];
    let radius = field(fields, 40, "CIRCLE")?;
    ProfileSegment::arc(center, radius, 0.0, std::f64::consts::TAU)
        .map_err(|error| format!("the DXF CIRCLE entity is invalid: {error}"))
}

/// Read an `LWPOLYLINE` (with bulges), returning one segment per span.
///
/// The polyline carries its vertices as repeated `(10, 20)` pairs, with an optional `42` bulge
/// after each vertex. A bulge is `tan(included angle / 4)` and is negative for a clockwise arc, so a
/// span with a bulge becomes a circular arc and a span without one stays a line.
fn read_lwpolyline(fields: &[(i32, String)]) -> Result<Vec<ProfileSegment>, String> {
    let declared_count = fields
        .iter()
        .find(|(code, _)| *code == 90)
        .map(|(_, value)| value.trim().parse::<usize>())
        .transpose()
        .map_err(|_| "the DXF LWPOLYLINE entity has a non-integer vertex count (group code 90)".to_string())?;
    let closed = fields
        .iter()
        .find(|(code, _)| *code == 70)
        .and_then(|(_, value)| value.trim().parse::<i32>().ok())
        .map(|flags| flags & 1 == 1)
        .unwrap_or(false);

    let mut vertices: Vec<([f64; 2], f64)> = Vec::new();
    let mut pending: Option<[f64; 2]> = None;
    for (code, value) in fields {
        match *code {
            10 => {
                let x = value
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "the DXF LWPOLYLINE entity has a non-numeric X vertex coordinate".to_string())?;
                if let Some(existing) = pending {
                    vertices.push((existing, 0.0));
                }
                pending = Some([x, f64::NAN]);
            }
            20 => {
                let y = value
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "the DXF LWPOLYLINE entity has a non-numeric Y vertex coordinate".to_string())?;
                match pending.as_mut() {
                    Some(vertex) if vertex[1].is_nan() => {
                        vertex[1] = y;
                        vertices.push((*vertex, 0.0));
                        pending = None;
                    }
                    _ => {
                        return Err(
                            "the DXF LWPOLYLINE entity has a (20, …) group before its (10, …) group; the \
                             vertex list is malformed"
                                .to_string(),
                        )
                    }
                }
            }
            42 => {
                let bulge = value
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| "the DXF LWPOLYLINE entity has a non-numeric bulge value".to_string())?;
                let Some(last) = vertices.last_mut() else {
                    return Err(
                        "the DXF LWPOLYLINE entity has a bulge (42) before any vertex; the record is malformed"
                            .to_string(),
                    );
                };
                last.1 = bulge;
            }
            _ => {}
        }
    }
    if vertices
        .iter()
        .any(|(vertex, _)| vertex[0].is_nan() || vertex[1].is_nan())
    {
        return Err("the DXF LWPOLYLINE entity has an incomplete vertex (a missing coordinate)".to_string());
    }
    if let Some(count) = declared_count {
        if count != vertices.len() {
            return Err(format!(
                "the DXF LWPOLYLINE entity declares {count} vertices (group code 90) but carries {}; the record \
                 is inconsistent",
                vertices.len()
            ));
        }
    }
    if vertices.len() < 2 {
        return Err(format!(
            "the DXF LWPOLYLINE entity has {} vertex/vertices; a polyline needs at least 2",
            vertices.len()
        ));
    }

    let spans = if closed { vertices.len() } else { vertices.len() - 1 };
    let mut segments = Vec::with_capacity(spans);
    for index in 0..spans {
        let (start, bulge) = vertices[index];
        let (end, _) = vertices[(index + 1) % vertices.len()];
        segments.push(bulge_span(start, end, bulge)?);
    }
    Ok(segments)
}

/// Convert one polyline span with its bulge into a line or a circular arc.
fn bulge_span(start: [f64; 2], end: [f64; 2], bulge: f64) -> Result<ProfileSegment, String> {
    if bulge == 0.0 {
        return Ok(ProfileSegment::line(start, end));
    }
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let chord = dx.hypot(dy);
    if chord == 0.0 {
        return Err(
            "the DXF LWPOLYLINE entity has a zero-length span; a degenerate span cannot bound a region".to_string(),
        );
    }
    // `included` is the signed angle swept from `start` to `end`.
    let included = 4.0 * bulge.atan();
    let half = included * 0.5;
    let sine = half.sin();
    if sine.abs() < 1e-12 {
        return Ok(ProfileSegment::line(start, end));
    }
    let radius = chord / (2.0 * sine.abs());
    // Centre: on the perpendicular bisector, offset by (chord/2)/tan(half) along the left normal of
    // the chord. The sign of the offset is carried by `tan(half)`.
    let midpoint = [(start[0] + end[0]) * 0.5, (start[1] + end[1]) * 0.5];
    let left = [-dy / chord, dx / chord];
    let offset = (chord * 0.5) / half.tan();
    let center = [midpoint[0] + left[0] * offset, midpoint[1] + left[1] * offset];
    let start_angle = (start[1] - center[1]).atan2(start[0] - center[0]);
    // Sweep with the bulge's sign; the magnitude is the included angle.
    ProfileSegment::arc(center, radius, start_angle, included)
        .map_err(|error| format!("the DXF LWPOLYLINE bulge span is invalid: {error}"))
}

/// True when a supported entity carries a Z coordinate outside the drawing plane.
fn z_extent_exceeded(entity_type: &str, fields: &[(i32, String)], tolerance_mm: f64) -> bool {
    let codes: &[i32] = match entity_type {
        "LINE" => &[30, 31],
        "ARC" | "CIRCLE" => &[30],
        _ => &[],
    };
    for code in codes {
        match optional_field(fields, *code) {
            Ok(Some(value)) if value.abs() > tolerance_mm => return true,
            _ => {}
        }
    }
    false
}

/// Scale a profile segment about the origin (unit conversion).
fn scale_profile_segment(segment: &ProfileSegment, scale: f64) -> ProfileSegment {
    match *segment {
        ProfileSegment::Line { start, end } => ProfileSegment::Line {
            start: [start[0] * scale, start[1] * scale],
            end: [end[0] * scale, end[1] * scale],
        },
        ProfileSegment::Arc {
            center,
            radius,
            start_angle,
            sweep,
        } => ProfileSegment::Arc {
            center: [center[0] * scale, center[1] * scale],
            radius: radius * scale,
            start_angle,
            sweep,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal ASCII DXF with a rectangle drawn as four `LINE` entities plus the given extra
    /// entities, in millimetres.
    fn drawing(entities: &str) -> String {
        format!(
            "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1027\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
             0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n"
        )
    }

    fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> String {
        format!("0\nLINE\n8\nOUTLINE\n10\n{x1}\n20\n{y1}\n30\n0.0\n11\n{x2}\n21\n{y2}\n31\n0.0\n")
    }

    #[test]
    fn rectangle_of_four_lines_is_one_profile() {
        let dxf = drawing(&format!(
            "{}{}{}{}",
            line(0.0, 0.0, 100.0, 0.0),
            line(100.0, 0.0, 100.0, 80.0),
            line(100.0, 80.0, 0.0, 80.0),
            line(0.0, 80.0, 0.0, 0.0)
        ));
        let report = import_dxf_profile(&dxf).expect("the rectangle must import");
        assert_eq!(report.profile_count(), 1);
        assert_eq!(report.profile.region_count, 1);
        assert_eq!(report.profile.net_area_mm2, 8000.0);
        assert_eq!(report.entity_counts["LINE"], 4);
        assert_eq!(report.layer_counts["OUTLINE"], 4);
        assert_eq!(report.units_source, "declared");
        assert_eq!(report.length_scale_to_mm, 1.0);
        assert_eq!(report.out_of_plane_entity_count, 0);
        assert_eq!(report.profile.extrusion_profiles.len(), 1);
        assert_eq!(report.profile.extrusion_profiles[0].outer.len(), 5);
    }

    #[test]
    fn circle_inside_a_rectangle_becomes_a_hole() {
        let dxf = drawing(&format!(
            "{}{}{}{}0\nCIRCLE\n8\nOUTLINE\n10\n50.0\n20\n40.0\n30\n0.0\n40\n10.0\n",
            line(0.0, 0.0, 100.0, 0.0),
            line(100.0, 0.0, 100.0, 80.0),
            line(100.0, 80.0, 0.0, 80.0),
            line(0.0, 80.0, 0.0, 0.0)
        ));
        let report = import_dxf_profile(&dxf).expect("the plate must import");
        assert_eq!(report.profile_count(), 2);
        assert_eq!(report.profile.region_count, 1);
        assert_eq!(report.profile.hole_count, 1);
        let expected = 8000.0 - std::f64::consts::PI * 100.0;
        assert!((report.profile.net_area_mm2 - expected).abs() < 1e-9);
        assert_eq!(report.profile.extrusion_profiles[0].holes.len(), 1);
    }

    #[test]
    fn open_chain_is_refused_with_its_gap() {
        let dxf = drawing(&format!(
            "{}{}{}",
            line(0.0, 0.0, 100.0, 0.0),
            line(100.0, 0.0, 100.0, 80.0),
            line(100.0, 80.0, 0.0, 80.0)
        ));
        let error = import_dxf_profile(&dxf).expect_err("an open chain must be refused");
        assert!(error.contains("closed profile"), "unexpected error: {error}");
    }

    #[test]
    fn bow_tie_is_refused_as_self_intersecting() {
        let dxf = drawing(&format!(
            "{}{}{}{}",
            line(0.0, 0.0, 10.0, 10.0),
            line(10.0, 10.0, 10.0, 0.0),
            line(10.0, 0.0, 0.0, 10.0),
            line(0.0, 10.0, 0.0, 0.0)
        ));
        let error = import_dxf_profile(&dxf).expect_err("a bow-tie must be refused");
        assert!(
            error.contains("crosses itself"),
            "the refusal must name the self-intersection, got: {error}"
        );
    }

    #[test]
    fn unsupported_geometric_entity_is_refused_instead_of_skipped() {
        let dxf = drawing(&format!(
            "{}{}{}{}0\nSPLINE\n8\nOUTLINE\n10\n0.0\n20\n0.0\n",
            line(0.0, 0.0, 100.0, 0.0),
            line(100.0, 0.0, 100.0, 80.0),
            line(100.0, 80.0, 0.0, 80.0),
            line(0.0, 80.0, 0.0, 0.0)
        ));
        let error = import_dxf_profile(&dxf).expect_err("an SPLINE must be refused");
        assert!(error.contains("SPLINE"), "unexpected error: {error}");
    }

    #[test]
    fn binary_dxf_is_refused_explicitly() {
        let error = import_dxf_profile("AutoCAD Binary DXF\r\n\u{1a}\u{0}binary").expect_err("binary must be refused");
        assert!(error.contains("binary DXF"), "unexpected error: {error}");
    }

    #[test]
    fn empty_and_malformed_payloads_are_refused() {
        assert!(import_dxf_profile("   ").expect_err("empty").contains("empty"));
        assert!(import_dxf_profile("0\nSECTION\n1\nnot a code").is_err());
    }

    #[test]
    fn no_entities_section_is_refused() {
        let error = import_dxf_profile("0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n")
            .expect_err("a file without ENTITIES must be refused");
        assert!(error.contains("ENTITIES"), "unexpected error: {error}");
    }

    #[test]
    fn annotations_are_counted_but_not_converted() {
        let dxf = drawing(&format!(
            "{}{}{}{}0\nTEXT\n8\nNOTES\n10\n0.0\n20\n0.0\n1\nhello\n",
            line(0.0, 0.0, 100.0, 0.0),
            line(100.0, 0.0, 100.0, 80.0),
            line(100.0, 80.0, 0.0, 80.0),
            line(0.0, 80.0, 0.0, 0.0)
        ));
        let report = import_dxf_profile(&dxf).expect("annotations must not block the profile");
        assert_eq!(report.skipped_non_geometric_count, 1);
        assert_eq!(report.profile_count(), 1);
    }

    #[test]
    fn layer_filter_selects_the_visible_outline() {
        let mut entities = String::new();
        entities.push_str(&line(0.0, 0.0, 100.0, 0.0));
        entities.push_str(&line(100.0, 0.0, 100.0, 80.0));
        entities.push_str(&line(100.0, 80.0, 0.0, 80.0));
        entities.push_str(&line(0.0, 80.0, 0.0, 0.0));
        // A centre axis that does not participate in any loop.
        entities.push_str("0\nLINE\n8\nCENTER\n10\n-5.0\n20\n40.0\n11\n105.0\n21\n40.0\n");
        let dxf = drawing(&entities);
        let unfiltered = import_dxf_profile(&dxf).expect_err("the axis leaves loose ends");
        assert!(unfiltered.contains("do not close"), "unexpected error: {unfiltered}");
        let options = DxfImportOptions {
            layers: Some(vec!["OUTLINE".to_string()]),
            ..DxfImportOptions::default()
        };
        let report = import_dxf_profile_with_options(&dxf, &options).expect("the outline imports");
        assert_eq!(report.profile_count(), 1);
        assert_eq!(report.skipped_layer_entity_count, 1);
        assert_eq!(report.profile.net_area_mm2, 8000.0);
    }

    #[test]
    fn inches_are_converted_to_millimetres() {
        let dxf = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
                   0\nLINE\n10\n0.0\n20\n0.0\n11\n2.0\n21\n0.0\n\
                   0\nLINE\n10\n2.0\n20\n0.0\n11\n2.0\n21\n1.0\n\
                   0\nLINE\n10\n2.0\n20\n1.0\n11\n0.0\n21\n1.0\n\
                   0\nLINE\n10\n0.0\n20\n1.0\n11\n0.0\n21\n0.0\n\
                   0\nENDSEC\n0\nEOF\n";
        let report = import_dxf_profile(dxf).expect("the inch drawing must import");
        assert_eq!(report.source_units, "inches");
        assert_eq!(report.length_scale_to_mm, 25.4);
        let expected = 2.0 * 25.4 * 1.0 * 25.4;
        assert!((report.profile.net_area_mm2 - expected).abs() < 1e-9);
    }

    #[test]
    fn lwpolyline_bulges_reproduce_a_circle() {
        // Two vertices, bulge 1 on both: two semicircles, i.e. a full circle of radius 10.
        let dxf =
            drawing("0\nLWPOLYLINE\n8\nOUTLINE\n90\n2\n70\n1\n10\n0.0\n20\n0.0\n42\n1.0\n10\n20.0\n20\n0.0\n42\n1.0\n");
        let report = import_dxf_profile(&dxf).expect("the bulge circle must import");
        assert_eq!(report.profile_count(), 1);
        let expected = std::f64::consts::PI * 100.0;
        assert!(
            (report.profile.net_area_mm2 - expected).abs() < 1e-9,
            "bulge circle area {} != {}",
            report.profile.net_area_mm2,
            expected
        );
    }
}
