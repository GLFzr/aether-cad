//! IGES 5.x import: read a drawing's curve entities and (when the drawing is planar) assemble them
//! into the same closed profiles the DXF reader produces (WP-D6, register M05/M26).
//!
//! # Entity coverage
//!
//! | type | meaning | what this reader does |
//! |------|---------|-----------------------|
//! | 110 | line | one [`IgesCurveGeometry::Line`] (transformed if the DE names a 124) |
//! | 100 | circular arc | one [`IgesCurveGeometry::CircularArc`] (centre/radius/endpoints in world space) |
//! | 102 | composite curve | membership is resolved and validated; each member is read once |
//! | 124 | transformation matrix | parsed, validated, composed with a composite's matrix |
//! | 126 | rational B-spline curve | counted and reported, **not** converted to a profile segment |
//!
//! Anything else (128 surfaces, 144 trimmed surfaces, 186/514 solids, …) is counted per entity type
//! in [`IgesCurveImport::skipped_entity_type_counts`]. A file whose *only* geometric entities are
//! surfaces is refused: "import" must not report success with zero curves.
//!
//! # Why a NURBS curve is counted but not converted
//!
//! The profile representation in [`crate::profile2d`] is exact lines and circular arcs, and the
//! extrusion gate downstream compares areas to 1e-6. A 126 curve converted to a chord polygon would
//! silently lose that exactness, so it stays visible in the counts (`nurbs_curve_count`,
//! `not_converted_curve_count`) instead of being approximated. Its control polygon is still included
//! in the reported bounding box, and the report says so (`bbox_includes_control_polygons`): the hull
//! bound is conservative, not exact.
//!
//! # Units
//!
//! The global section's units flag is honoured: coordinates are converted to millimetres (1 = inch,
//! 2 = mm, 4 = foot, 6 = metre, 10 = cm, …). A declared unit with no known factor is refused rather
//! than reported in the wrong unit. A missing/unreadable global section is reported as
//! `units_source = "assumed_mm"` — the assumption is disclosed, never silent.

use std::collections::{BTreeMap, HashMap};

use crate::profile2d::{
    assemble_composite, chain_segments, CompositeProfile, ProfileSegment, DEFAULT_CHORD_TOLERANCE_MM,
    DEFAULT_ENDPOINT_TOLERANCE_MM,
};

/// Entity type numbers this reader understands.
const TYPE_LINE: usize = 110;
const TYPE_CIRCULAR_ARC: usize = 100;
const TYPE_COMPOSITE_CURVE: usize = 102;
const TYPE_TRANSFORMATION: usize = 124;
const TYPE_RATIONAL_BSPLINE_CURVE: usize = 126;

/// Column at which the IGES section letter lives (0-based; standard column 73).
const SECTION_COLUMN: usize = 72;
/// Number of columns of an IGES parameter-data record.
const PARAMETER_DATA_COLUMNS: usize = 64;

/// A 3-by-4 affine transform (IGES 124), row-major with the translation in the fourth column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IgesTransform {
    /// Linear 3×3 part, row-major: `[[r11, r12, r13], [r21, r22, r23], [r31, r32, r33]]`.
    pub linear: [[f64; 3]; 3],
    pub translation: [f64; 3],
}

impl IgesTransform {
    /// The identity transform.
    pub fn identity() -> Self {
        Self {
            linear: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [0.0, 0.0, 0.0],
        }
    }

    /// Apply the transform to a point.
    pub fn transform_point(&self, point: [f64; 3]) -> [f64; 3] {
        let mut out = self.translation;
        for (row, component) in out.iter_mut().enumerate() {
            *component += self.linear[row]
                .iter()
                .zip(point.iter())
                .map(|(coefficient, coordinate)| coefficient * coordinate)
                .sum::<f64>();
        }
        out
    }

    /// Apply the linear part to a direction (no translation).
    pub fn transform_vector(&self, vector: [f64; 3]) -> [f64; 3] {
        let mut out = [0.0_f64; 3];
        for (row, component) in out.iter_mut().enumerate() {
            *component = self.linear[row]
                .iter()
                .zip(vector.iter())
                .map(|(coefficient, coordinate)| coefficient * coordinate)
                .sum::<f64>();
        }
        out
    }

    /// `self ∘ inner`: apply `inner` first, then `self`.
    pub fn compose(&self, inner: &Self) -> Self {
        let mut linear = [[0.0_f64; 3]; 3];
        for (row, output_row) in linear.iter_mut().enumerate() {
            for (column, value) in output_row.iter_mut().enumerate() {
                *value = (0..3).map(|k| self.linear[row][k] * inner.linear[k][column]).sum();
            }
        }
        Self {
            linear,
            translation: self.transform_point(inner.translation),
        }
    }

    /// True when the transform is the identity within `tolerance`.
    pub fn is_identity(&self, tolerance: f64) -> bool {
        let identity = Self::identity();
        (0..3).all(|row| {
            (0..3).all(|column| (self.linear[row][column] - identity.linear[row][column]).abs() <= tolerance)
                && (self.translation[row] - identity.translation[row]).abs() <= tolerance
        })
    }

    /// The uniform scale factor and an approximation error, when the linear part is
    /// `scale × rotation` (a *similarity*: lengths scale uniformly, angles are preserved).
    ///
    /// `None` when the linear part is not a similarity (a shear or a non-uniform scale), because a
    /// circular arc would become an ellipse, which this reader cannot represent as a profile arc.
    pub fn similarity_scale(&self) -> Option<(f64, f64)> {
        let mut columns = [[0.0_f64; 3]; 3];
        for (row, coefficients) in self.linear.iter().enumerate() {
            for (column, coefficient) in coefficients.iter().enumerate() {
                columns[column][row] = *coefficient;
            }
        }
        let lengths = columns.map(|column| (column[0].powi(2) + column[1].powi(2) + column[2].powi(2)).sqrt());
        let scale = (lengths[0] + lengths[1] + lengths[2]) / 3.0;
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let mut error = 0.0_f64;
        for length in lengths {
            error = error.max((length - scale).abs() / scale);
        }
        for first in 0..3 {
            for second in (first + 1)..3 {
                let dot: f64 = (0..3).map(|row| columns[first][row] * columns[second][row]).sum();
                error = error.max((dot / (scale * scale)).abs());
            }
        }
        Some((scale, error))
    }
}

/// The geometry of one imported curve, in world coordinates (mm, after every transform).
#[derive(Debug, Clone, Copy)]
pub enum IgesCurveGeometry {
    Line {
        start: [f64; 3],
        end: [f64; 3],
    },
    CircularArc {
        center: [f64; 3],
        radius: f64,
        start: [f64; 3],
        end: [f64; 3],
        /// Signed sweep in radians (positive counter clockwise about `normal`).
        sweep_rad: f64,
        normal: [f64; 3],
    },
    /// A 126 curve: counted, with its control polygon summarised, but not converted to a profile
    /// segment (see the module docs).
    RationalBsplineCurve {
        /// Degree from the entity itself.
        degree: usize,
        control_point_count: usize,
        /// First and last control points (control-polygon ends, **not** guaranteed curve ends).
        first_control_point: [f64; 3],
        last_control_point: [f64; 3],
    },
}

impl IgesCurveGeometry {
    /// IEEE entity type of the source entity.
    pub fn entity_type(&self) -> usize {
        match self {
            Self::Line { .. } => TYPE_LINE,
            Self::CircularArc { .. } => TYPE_CIRCULAR_ARC,
            Self::RationalBsplineCurve { .. } => TYPE_RATIONAL_BSPLINE_CURVE,
        }
    }

    /// A human label for the report.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Line { .. } => "LINE",
            Self::CircularArc { .. } => "CIRCULAR_ARC",
            Self::RationalBsplineCurve { .. } => "RATIONAL_BSPLINE_CURVE",
        }
    }

    /// Start point in world space.
    pub fn start(&self) -> [f64; 3] {
        match self {
            Self::Line { start, .. } => *start,
            Self::CircularArc { start, .. } => *start,
            Self::RationalBsplineCurve {
                first_control_point, ..
            } => *first_control_point,
        }
    }

    /// End point in world space.
    pub fn end(&self) -> [f64; 3] {
        match self {
            Self::Line { end, .. } => *end,
            Self::CircularArc { end, .. } => *end,
            Self::RationalBsplineCurve { last_control_point, .. } => *last_control_point,
        }
    }

    /// Exact length for lines and arcs; `None` for a 126 curve (not evaluated here).
    pub fn length_mm(&self) -> Option<f64> {
        match self {
            Self::Line { start, end } => Some(distance_3d(*start, *end)),
            Self::CircularArc { radius, sweep_rad, .. } => Some(radius * sweep_rad.abs()),
            Self::RationalBsplineCurve { .. } => None,
        }
    }
}

/// One imported curve entity.
#[derive(Debug, Clone)]
pub struct IgesCurveRecord {
    /// 1-based directory-entry pointer (the entity's address in the file).
    pub de_pointer: usize,
    pub entity_type: usize,
    /// 124 pointer the entity named, when it named one.
    pub transform_pointer: Option<usize>,
    /// True when a transform was actually applied (own 124 and/or a parent composite's 124).
    pub transformed: bool,
    pub geometry: IgesCurveGeometry,
}

/// Counts of the file's section records and the counts the file declares for itself.
#[derive(Debug, Clone, Default)]
pub struct IgesSectionCounts {
    pub start_records: usize,
    pub global_records: usize,
    pub directory_records: usize,
    pub parameter_records: usize,
    pub terminator_records: usize,
    /// The counts written in the `T` record, when it is readable.
    pub declared: Option<[usize; 4]>,
}

/// The result of importing one IGES file.
#[derive(Debug, Clone)]
pub struct IgesCurveImport {
    pub sections: IgesSectionCounts,
    /// Every curve entity read, in directory-entry order.
    pub curves: Vec<IgesCurveRecord>,
    pub curve_count: usize,
    pub line_count: usize,
    pub arc_count: usize,
    pub nurbs_curve_count: usize,
    pub composite_curve_count: usize,
    pub composite_member_count: usize,
    pub transformation_count: usize,
    pub transformed_curve_count: usize,
    /// Curves whose geometry is present but which are **not** part of the planar profile set
    /// (a 126 curve, or any curve on a non-planar drawing).
    pub not_converted_curve_count: usize,
    /// How many source entities of each unsupported type were seen and skipped (surfaces, solids…).
    pub skipped_entity_type_counts: BTreeMap<usize, usize>,
    /// Bounding box over the converted curves and (conservatively) the 126 control polygons.
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    /// True when the box also covers 126 control polygons, i.e. it is a conservative hull bound.
    pub bbox_includes_control_polygons: bool,
    /// Sum of the exact lengths of the line/arc curves.
    pub total_length_mm: f64,
    /// Declared unit and the factor applied to reach millimetres.
    pub source_units: String,
    pub length_scale_to_mm: f64,
    pub units_source: &'static str,
    /// The closed profiles, when the whole curve set is planar and contains closed loops.
    pub planar_profile: Option<CompositeProfile>,
    /// Why [`Self::planar_profile`] is empty, when it is.
    pub planar_profile_unavailable_reason: Option<String>,
    pub open_curve_chain_count: usize,
    pub open_curve_gap_max_mm: f64,
    /// Set when the `T` record contradicts the records actually present.
    pub declaration_mismatch: Option<String>,
    /// Curves that encoded geometry an earlier curve already encoded (see
    /// [`crate::profile2d::ChainOutcome::duplicate_segments`]); `0` when no planar profile was built.
    pub duplicate_segment_count: usize,
}

impl IgesCurveImport {
    /// Number of closed loops (outer boundaries + holes) in the planar profile.
    pub fn closed_loop_count(&self) -> usize {
        self.planar_profile
            .as_ref()
            .map(|profile| profile.loops.len())
            .unwrap_or(0)
    }

    /// Net area of the planar profile in mm², when there is one.
    pub fn area_mm2(&self) -> Option<f64> {
        self.planar_profile.as_ref().map(|profile| profile.net_area_mm2)
    }
}

/// One fixed-column IGES record, split into its data columns and section letter.
struct Record {
    data: String,
    section: char,
}

/// A directory entry (two D records).
#[derive(Debug, Clone, Copy)]
struct DirectoryEntry {
    pointer: usize,
    entity_type: usize,
    parameter_pointer: usize,
    parameter_count: usize,
    transform_pointer: usize,
}

/// Parse an IGES file into curve entities and (when planar) closed profiles.
pub fn import_iges_curves(text: &str) -> Result<IgesCurveImport, String> {
    if text.trim().is_empty() {
        return Err("the IGES payload is empty (0 bytes); refusing to import nothing".to_string());
    }
    let records = split_records(text)?;
    if records.is_empty() {
        return Err("the IGES payload contains no complete record".to_string());
    }

    let mut sections = IgesSectionCounts::default();
    let mut start_lines = Vec::new();
    let mut global_data = String::new();
    let mut directory_records: Vec<&Record> = Vec::new();
    let mut parameter_records: Vec<&Record> = Vec::new();
    let mut terminator: Option<&Record> = None;
    for record in &records {
        match record.section {
            'S' => {
                sections.start_records += 1;
                start_lines.push(record.data.clone());
            }
            'G' => {
                sections.global_records += 1;
                global_data.push_str(&record.data);
            }
            'D' => {
                sections.directory_records += 1;
                directory_records.push(record);
            }
            'P' => {
                sections.parameter_records += 1;
                parameter_records.push(record);
            }
            'T' => {
                sections.terminator_records += 1;
                terminator = Some(record);
            }
            other => {
                return Err(format!(
                    "the IGES payload has a record whose section letter is `{other}`; only S / G / D / P / T \
                     sections exist, so the file is not an IGES-5 file"
                ));
            }
        }
    }
    let _ = start_lines;
    sections.declared = terminator.and_then(|record| parse_terminator_counts(&record.data));
    let declaration_mismatch = match sections.declared {
        Some(declared) => {
            let actual = [
                sections.start_records,
                sections.global_records,
                sections.directory_records,
                sections.parameter_records,
            ];
            if declared == actual {
                None
            } else {
                Some(format!(
                    "the IGES terminator record declares S/G/D/P = {}/{}/{}/{} but the file carries {}/{}/{}/{}; \
                     the counts are reported from the records actually present",
                    declared[0], declared[1], declared[2], declared[3], actual[0], actual[1], actual[2], actual[3]
                ))
            }
        }
        None => None,
    };

    if directory_records.is_empty() {
        return Err(
            "the IGES payload carries no directory-entry (D) records, so it describes no entities; there is \
             nothing to import"
                .to_string(),
        );
    }
    if !directory_records.len().is_multiple_of(2) {
        return Err(format!(
            "the IGES payload has an odd number of directory-entry records ({}); every entity occupies exactly \
             two D records, so the file is truncated",
            directory_records.len()
        ));
    }

    // ---- directory entries -------------------------------------------------
    let mut entries: Vec<DirectoryEntry> = Vec::with_capacity(directory_records.len() / 2);
    for (pair_index, pair) in directory_records.chunks(2).enumerate() {
        let first = fixed_fields(&pair[0].data, 9, 8);
        let second = fixed_fields(&pair[1].data, 9, 8);
        let entity_type = parse_directory_usize(&first[0], "entity type", pair_index)?;
        let parameter_pointer = parse_directory_usize(&first[1], "parameter-data pointer", pair_index)?;
        let transform_pointer = parse_directory_usize(&first[6], "transformation-matrix pointer", pair_index)?;
        let second_type = parse_directory_usize(&second[0], "entity type (second record)", pair_index)?;
        if second_type != entity_type {
            return Err(format!(
                "the IGES directory entry {pair_index} has entity type {entity_type} on its first record but \
                 {second_type} on its second; the entry is corrupt"
            ));
        }
        let parameter_count = parse_directory_usize(&second[3], "parameter line count", pair_index)?;
        if parameter_pointer == 0 || parameter_count == 0 {
            return Err(format!(
                "the IGES directory entry {pair_index} (type {entity_type}) declares parameter pointer \
                 {parameter_pointer} / count {parameter_count}; an entity with no parameter data cannot be read"
            ));
        }
        entries.push(DirectoryEntry {
            pointer: pair_index + 1,
            entity_type,
            parameter_pointer,
            parameter_count,
            transform_pointer,
        });
    }

    // ---- units -------------------------------------------------------------
    let (source_units, length_scale_to_mm, units_source) = read_global_units(&global_data)?;

    // ---- transformations ---------------------------------------------------
    let mut transforms: HashMap<usize, IgesTransform> = HashMap::new();
    let mut skipped_entity_type_counts: BTreeMap<usize, usize> = BTreeMap::new();
    for entry in &entries {
        match entry.entity_type {
            TYPE_TRANSFORMATION => {
                let parameters = read_parameters(entry, &parameter_records)?;
                transforms.insert(entry.pointer, parse_transformation(&parameters)?);
            }
            TYPE_LINE | TYPE_CIRCULAR_ARC | TYPE_COMPOSITE_CURVE | TYPE_RATIONAL_BSPLINE_CURVE => {}
            other => {
                *skipped_entity_type_counts.entry(other).or_insert(0) += 1;
            }
        }
    }

    // ---- composite curves (membership + parent transform) -------------------
    let mut composite_count = 0usize;
    let mut composite_member_count = 0usize;
    // Member pointer -> (composite pointer, transform pointer of the composite).
    let mut composite_parent: HashMap<usize, (usize, usize)> = HashMap::new();
    for entry in entries.iter().filter(|entry| entry.entity_type == TYPE_COMPOSITE_CURVE) {
        let parameters = read_parameters(entry, &parameter_records)?;
        composite_count += 1;
        let members = parse_composite_curve(&parameters, entry)?;
        composite_member_count += members.len();
        for member in members {
            if !entries.iter().any(|candidate| candidate.pointer == member) {
                return Err(format!(
                    "the IGES composite curve {} references directory entry {member}, which does not exist; the \
                     file is inconsistent",
                    entry.pointer
                ));
            }
            if let Some((previous_composite, previous_transform)) = composite_parent.get(&member) {
                if *previous_composite != entry.pointer && *previous_transform != entry.transform_pointer {
                    return Err(format!(
                        "the IGES curve {member} is a member of composite curves {previous_composite} and {} with \
                         different transformation matrices; the effective placement is ambiguous, so the file is \
                         refused instead of picking one",
                        entry.pointer
                    ));
                }
            }
            composite_parent.insert(member, (entry.pointer, entry.transform_pointer));
        }
    }

    // ---- curves ------------------------------------------------------------
    let mut curves: Vec<IgesCurveRecord> = Vec::new();
    let mut line_count = 0usize;
    let mut arc_count = 0usize;
    let mut nurbs_curve_count = 0usize;
    for entry in &entries {
        if !matches!(
            entry.entity_type,
            TYPE_LINE | TYPE_CIRCULAR_ARC | TYPE_RATIONAL_BSPLINE_CURVE
        ) {
            continue;
        }
        let parameters = read_parameters(entry, &parameter_records)?;
        // Effective transform: the entity's own 124, composed with the parent composite's 124 (the
        // composite's matrix is the outer transform: `composite ∘ entity`).
        let mut effective = match entry.transform_pointer {
            0 => IgesTransform::identity(),
            pointer => *transforms.get(&pointer).ok_or_else(|| {
                format!(
                    "the IGES entity {} names transformation matrix {pointer}, which the file does not define",
                    entry.pointer
                )
            })?,
        };
        let mut transformed = entry.transform_pointer != 0;
        if let Some((_, composite_transform)) = composite_parent.get(&entry.pointer) {
            if *composite_transform != 0 {
                let parent = transforms.get(composite_transform).ok_or_else(|| {
                    format!(
                        "the IGES composite curve names transformation matrix {composite_transform}, which the \
                         file does not define"
                    )
                })?;
                effective = parent.compose(&effective);
                transformed = true;
            }
        }
        if !length_scale_to_mm.is_finite() {
            return Err(format!(
                "the IGES global section declares drawing units `{source_units}`, which this reader cannot convert \
                 to millimetres; the geometry would be reported in the wrong unit, so the file is refused"
            ));
        }
        if length_scale_to_mm != 1.0 {
            effective = IgesTransform {
                linear: effective.linear.map(|row| row.map(|value| value * length_scale_to_mm)),
                translation: effective.translation.map(|value| value * length_scale_to_mm),
            };
            transformed = true;
        }
        let geometry = match entry.entity_type {
            TYPE_LINE => {
                line_count += 1;
                parse_line_110(&parameters, &effective, entry.pointer)?
            }
            TYPE_CIRCULAR_ARC => {
                arc_count += 1;
                parse_circular_arc_100(&parameters, &effective, entry.pointer)?
            }
            _ => {
                nurbs_curve_count += 1;
                parse_rational_bspline_curve_126(&parameters, &effective, entry.pointer)?
            }
        };
        curves.push(IgesCurveRecord {
            de_pointer: entry.pointer,
            entity_type: entry.entity_type,
            transform_pointer: if entry.transform_pointer == 0 {
                None
            } else {
                Some(entry.transform_pointer)
            },
            transformed,
            geometry,
        });
    }

    if curves.is_empty() {
        let mut types: Vec<String> = skipped_entity_type_counts
            .iter()
            .map(|(entity_type, count)| format!("type {entity_type} x{count}"))
            .collect();
        if types.is_empty() {
            types.push("no entity records".to_string());
        }
        return Err(format!(
            "the IGES payload carries no supported curve entity (110 line / 100 circular arc / 126 b-spline \
             curve); it only contains {} — a surface-only file has no curves to import as a drawing",
            types.join(", ")
        ));
    }

    // ---- summary geometry --------------------------------------------------
    let mut bbox_min = [f64::INFINITY; 3];
    let mut bbox_max = [f64::NEG_INFINITY; 3];
    let mut total_length = 0.0;
    let mut bbox_includes_control_polygons = false;
    let mut transformed_curve_count = 0usize;
    for curve in &curves {
        if curve.transformed {
            transformed_curve_count += 1;
        }
        match curve.geometry {
            IgesCurveGeometry::Line { start, end } => {
                include_point(&mut bbox_min, &mut bbox_max, start);
                include_point(&mut bbox_min, &mut bbox_max, end);
            }
            IgesCurveGeometry::CircularArc {
                center,
                radius,
                start,
                end,
                normal,
                sweep_rad,
            } => {
                include_point(&mut bbox_min, &mut bbox_max, start);
                include_point(&mut bbox_min, &mut bbox_max, end);
                // Exact box of the arc, not of its whole circle: a planar arc has a **constant**
                // coordinate along its plane normal, and on the other axes the extremes are the
                // sinusoid's turning points when the sweep passes them.
                let (arc_min, arc_max) = arc_bbox(center, radius, start, normal, sweep_rad);
                for axis in 0..3 {
                    bbox_min[axis] = bbox_min[axis].min(arc_min[axis]);
                    bbox_max[axis] = bbox_max[axis].max(arc_max[axis]);
                }
            }
            IgesCurveGeometry::RationalBsplineCurve {
                first_control_point,
                last_control_point,
                ..
            } => {
                include_point(&mut bbox_min, &mut bbox_max, first_control_point);
                include_point(&mut bbox_min, &mut bbox_max, last_control_point);
                bbox_includes_control_polygons = true;
            }
        }
        if let Some(length) = curve.geometry.length_mm() {
            total_length += length;
        }
    }

    // ---- planar profile ----------------------------------------------------
    let planarity_tolerance = DEFAULT_ENDPOINT_TOLERANCE_MM.max(1e-6);
    let mut planar_segments: Vec<ProfileSegment> = Vec::new();
    let mut planar_curves = 0usize;
    let mut non_planar_curve_count = 0usize;
    for curve in &curves {
        match planar_segment_for(curve, planarity_tolerance) {
            Ok(Some(segment)) => {
                planar_segments.push(segment);
                planar_curves += 1;
            }
            Ok(None) => {}
            Err(()) => {
                non_planar_curve_count += 1;
            }
        }
    }
    let mut duplicate_segment_count = 0usize;
    let (planar_profile, planar_profile_unavailable_reason, open_curve_chain_count, open_curve_gap_max_mm) =
        if planar_segments.len() == curves.len() {
            let chained = chain_segments(&planar_segments, DEFAULT_ENDPOINT_TOLERANCE_MM);
            duplicate_segment_count = chained.duplicate_segments;
            let open_gap = chained
                .open_chains
                .iter()
                .map(|chain| chain.gap_mm)
                .fold(0.0_f64, f64::max);
            if chained.loops.is_empty() {
                (
                    None,
                    Some(format!(
                        "the drawing's {} curve(s) are planar but no chain closes back onto its first vertex, so \
                         there is no closed profile (largest loose-end gap {open_gap:.6} mm)",
                        planar_segments.len()
                    )),
                    chained.open_chains.len(),
                    open_gap,
                )
            } else {
                let profile = assemble_composite(&chained.loops, DEFAULT_CHORD_TOLERANCE_MM);
                (
                    Some(profile),
                    if chained.open_chains.is_empty() {
                        None
                    } else {
                        Some(format!(
                            "{} chain(s) of the planar drawing do not close (largest gap {open_gap:.6} mm) and are \
                             excluded from the profile",
                            chained.open_chains.len()
                        ))
                    },
                    chained.open_chains.len(),
                    open_gap,
                )
            }
        } else {
            (
                None,
                Some(format!(
                    "the drawing is not planar in Z ({} of {} curve(s) could not be projected onto a single plane) \
                     AND {} 126 curve(s) are not converted to profile segments, so no 2D profile is reported; the \
                     curves themselves are imported",
                    non_planar_curve_count,
                    curves.len(),
                    curves.len().saturating_sub(planar_curves)
                )),
                0,
                0.0,
            )
        };

    if !bbox_min[0].is_finite() {
        return Err("the IGES payload's curve entities produced no finite coordinate".to_string());
    }

    Ok(IgesCurveImport {
        sections,
        curve_count: curves.len(),
        curves,
        line_count,
        arc_count,
        nurbs_curve_count,
        composite_curve_count: composite_count,
        composite_member_count,
        transformation_count: transforms.len(),
        transformed_curve_count,
        not_converted_curve_count: nurbs_curve_count,
        skipped_entity_type_counts,
        bbox_min,
        bbox_max,
        bbox_includes_control_polygons,
        total_length_mm: total_length,
        source_units: source_units.to_string(),
        length_scale_to_mm,
        units_source,
        planar_profile,
        planar_profile_unavailable_reason,
        open_curve_chain_count,
        open_curve_gap_max_mm,
        declaration_mismatch,
        duplicate_segment_count,
    })
}

/// Project one imported curve onto the `Z = 0` plane as a [`ProfileSegment`], when it is planar.
///
/// Returns `Ok(None)` when the curve is planar but cannot be part of an exact profile (a 126 curve),
/// and `Err(())` when the curve is not on the `Z = 0` plane.
fn planar_segment_for(curve: &IgesCurveRecord, tolerance: f64) -> Result<Option<ProfileSegment>, ()> {
    match curve.geometry {
        IgesCurveGeometry::Line { start, end } => {
            if start[2].abs() > tolerance || end[2].abs() > tolerance {
                return Err(());
            }
            Ok(Some(ProfileSegment::line([start[0], start[1]], [end[0], end[1]])))
        }
        IgesCurveGeometry::CircularArc {
            center,
            radius,
            start,
            end,
            sweep_rad,
            normal,
        } => {
            if center[2].abs() > tolerance
                || start[2].abs() > tolerance
                || end[2].abs() > tolerance
                || (normal[2].abs() - 1.0).abs() > 1e-6
            {
                return Err(());
            }
            let start_angle = (start[1] - center[1]).atan2(start[0] - center[0]);
            // A normal pointing along -Z means the arc is traversed clockwise seen from +Z.
            let sweep = if normal[2] >= 0.0 { sweep_rad } else { -sweep_rad };
            ProfileSegment::arc([center[0], center[1]], radius, start_angle, sweep)
                .map(Some)
                .map_err(|_| ())
        }
        IgesCurveGeometry::RationalBsplineCurve { .. } => Ok(None),
    }
}

/// Parse the units out of the global section's parameter string.
fn read_global_units(global_data: &str) -> Result<(String, f64, &'static str), String> {
    let fields = split_parameters(global_data);
    if fields.len() < 13 {
        // A file without a readable global section can still hold readable geometry; the unit is
        // then unknown and the millimetre assumption is disclosed instead of hidden.
        return Ok(("millimeters".to_string(), 1.0, "assumed_mm"));
    }
    // The units flag/name pair is parameters 12/13 of the global section (0-based 11/12). Some
    // writers ship a global section with an extra field before them (AETHER-CAD's own WP-S12 IGES
    // writer among them, whose global record carries 15 fields with the flagship values one position
    // later), so a second candidate position is accepted — but only when the value there is a valid
    // IGES units flag and the standard position is not. Which one was used is reported through
    // `units_source`, so a caller never has to guess.
    let is_units_flag =
        |text: &str| -> Option<i32> { text.trim().parse::<i32>().ok().filter(|flag| (1..=11).contains(flag)) };
    let (flag, label) = if let Some(flag) = is_units_flag(&fields[11]) {
        (Some(flag), fields[12].trim().to_string())
    } else if fields.len() > 13 {
        match is_units_flag(&fields[12]) {
            Some(flag) => (Some(flag), fields[13].trim().to_string()),
            None => (None, fields[12].trim().to_string()),
        }
    } else {
        (None, fields[12].trim().to_string())
    };
    let (units, factor) = match flag {
        Some(1) => ("inches", 25.4),
        Some(2) => ("millimeters", 1.0),
        Some(4) => ("feet", 304.8),
        Some(5) => ("miles", 1_609_344.0),
        Some(6) => ("meters", 1000.0),
        Some(7) => ("kilometers", 1_000_000.0),
        Some(8) => ("mils", 0.0254),
        Some(9) => ("microns", 0.001),
        Some(10) => ("centimeters", 10.0),
        Some(11) => ("microinches", 2.54e-5),
        _ => ("unknown_drawing_units", f64::NAN),
    };
    let units_name = if label.is_empty() {
        units.to_string()
    } else {
        format!("{units} ({label})")
    };
    let units_source = if factor.is_finite() { "declared" } else { "unresolved" };
    Ok((units_name, factor, units_source))
}

/// Split the payload into 80-column records and check every one carries a section letter.
fn split_records(text: &str) -> Result<Vec<Record>, String> {
    let mut records = Vec::new();
    for (line_index, raw) in text.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim().is_empty() {
            continue;
        }
        let characters: Vec<char> = line.chars().collect();
        if characters.len() <= SECTION_COLUMN {
            return Err(format!(
                "the IGES payload's record {} is {} character(s) long; an IGES record is 80 columns with the \
                 section letter in column {}, so the file is not a fixed-column IGES file (a wrapped or \
                 whitespace-trimmed export cannot be read without guessing which column was lost)",
                line_index + 1,
                characters.len(),
                SECTION_COLUMN + 1
            ));
        }
        let section = characters[SECTION_COLUMN];
        if !matches!(section, 'S' | 'G' | 'D' | 'P' | 'T') {
            return Err(format!(
                "the IGES payload's record {} carries `{section}` in column {} where the section letter belongs; \
                 only S / G / D / P / T are IGES sections, so the file is corrupt",
                line_index + 1,
                SECTION_COLUMN + 1
            ));
        }
        records.push(Record {
            data: characters[..SECTION_COLUMN].iter().collect(),
            section,
        });
    }
    Ok(records)
}

/// Split a fixed-column record into `count` fields of `width` characters, right-padded with spaces.
fn fixed_fields(record: &str, count: usize, width: usize) -> Vec<String> {
    let mut characters: Vec<char> = record.chars().collect();
    let needed = count * width;
    while characters.len() < needed {
        characters.push(' ');
    }
    (0..count)
        .map(|index| {
            characters[index * width..(index + 1) * width]
                .iter()
                .collect::<String>()
        })
        .collect()
}

fn parse_directory_usize(field: &str, what: &str, entry: usize) -> Result<usize, String> {
    let trimmed = field.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    trimmed
        .parse::<usize>()
        .map_err(|_| format!("the IGES directory entry {entry} has a non-integer {what} field (`{trimmed}`)"))
}

/// Concatenate an entity's parameter records and split them into parameter fields.
fn read_parameters(entry: &DirectoryEntry, records: &[&Record]) -> Result<String, String> {
    let start = entry.parameter_pointer;
    if start == 0 || start > records.len() {
        return Err(format!(
            "the IGES entity {} (type {}) points at parameter record {start}, but the file only carries {} P \
             record(s)",
            entry.pointer,
            entry.entity_type,
            records.len()
        ));
    }
    let end = start.saturating_sub(1) + entry.parameter_count;
    if end > records.len() {
        return Err(format!(
            "the IGES entity {} (type {}) declares {} parameter record(s) starting at {start}, which runs past the \
             file's {} P record(s); the directory entry and the parameter section disagree",
            entry.pointer,
            entry.entity_type,
            entry.parameter_count,
            records.len()
        ));
    }
    let mut data = String::new();
    for record in &records[start - 1..end] {
        let characters: Vec<char> = record.data.chars().collect();
        let take = characters.len().min(PARAMETER_DATA_COLUMNS);
        data.extend(characters[..take].iter());
    }
    Ok(data)
}

/// Split IGES parameter data into fields, honouring Hollerith strings (`nHtext`).
fn split_parameters(data: &str) -> Vec<String> {
    let characters: Vec<char> = data.chars().collect();
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut index = 0;
    while index < characters.len() {
        // A Hollerith string can contain the delimiter and the terminator, so it is consumed first.
        let mut digits_end = index;
        while digits_end < characters.len() && characters[digits_end].is_ascii_digit() {
            digits_end += 1;
        }
        if digits_end > index && digits_end < characters.len() && characters[digits_end] == 'H' {
            let length: usize = characters[index..digits_end]
                .iter()
                .collect::<String>()
                .parse()
                .unwrap_or(0);
            let content_start = digits_end + 1;
            let content_end = (content_start + length).min(characters.len());
            current.extend(characters[content_start..content_end].iter());
            index = content_end;
            continue;
        }
        match characters[index] {
            ',' => {
                fields.push(std::mem::take(&mut current));
            }
            ';' => break,
            other => current.push(other),
        }
        index += 1;
    }
    fields.push(current);
    fields
}

fn parse_terminator_counts(data: &str) -> Option<[usize; 4]> {
    let characters: Vec<char> = data.chars().collect();
    if characters.len() < 32 {
        return None;
    }
    let read = |start: usize| {
        characters[start..start + 8]
            .iter()
            .collect::<String>()
            .trim()
            .parse::<usize>()
            .ok()
    };
    Some([read(1)?, read(9)?, read(17)?, read(25)?])
}

fn parse_transformation(parameters: &str) -> Result<IgesTransform, String> {
    let fields = split_parameters(parameters);
    if fields.len() < 13 {
        return Err(format!(
            "an IGES type 124 transformation matrix carries 12 numbers but only {} field(s) were read",
            fields.len().saturating_sub(1)
        ));
    }
    let mut values = [0.0_f64; 12];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = fields[index + 1].trim().parse::<f64>().map_err(|_| {
            format!(
                "the IGES type 124 transformation matrix has a non-numeric element {} (`{}`)",
                index + 1,
                fields[index + 1].trim()
            )
        })?;
    }
    // IGES stores the matrix row-major with the translation in the fourth element of each row.
    Ok(IgesTransform {
        linear: [
            [values[0], values[1], values[2]],
            [values[4], values[5], values[6]],
            [values[8], values[9], values[10]],
        ],
        translation: [values[3], values[7], values[11]],
    })
}

fn parse_composite_curve(parameters: &str, entry: &DirectoryEntry) -> Result<Vec<usize>, String> {
    let fields = split_parameters(parameters);
    if fields.len() < 2 {
        return Err(format!(
            "the IGES composite curve {} carries no member count; the parameter data is truncated",
            entry.pointer
        ));
    }
    let count = fields[1].trim().parse::<usize>().map_err(|_| {
        format!(
            "the IGES composite curve {} has a non-integer member count (`{}`)",
            entry.pointer,
            fields[1].trim()
        )
    })?;
    if count == 0 {
        return Err(format!(
            "the IGES composite curve {} declares zero members; an empty composite curve groups no geometry",
            entry.pointer
        ));
    }
    if fields.len() < 2 + count {
        return Err(format!(
            "the IGES composite curve {} declares {count} member(s) but only {} pointer(s) follow",
            entry.pointer,
            fields.len().saturating_sub(2)
        ));
    }
    let mut members = Vec::with_capacity(count);
    for index in 0..count {
        let pointer = fields[index + 2].trim().parse::<usize>().map_err(|_| {
            format!(
                "the IGES composite curve {} has a non-integer member pointer (`{}`)",
                entry.pointer,
                fields[index + 2].trim()
            )
        })?;
        if pointer == 0 {
            return Err(format!(
                "the IGES composite curve {} references directory entry 0, which is not an entity",
                entry.pointer
            ));
        }
        members.push(pointer);
    }
    Ok(members)
}

fn parse_line_110(parameters: &str, transform: &IgesTransform, pointer: usize) -> Result<IgesCurveGeometry, String> {
    let fields = split_parameters(parameters);
    if fields.len() < 7 {
        return Err(format!(
            "the IGES type 110 line {pointer} carries {} parameter field(s); a line needs 6 coordinates",
            fields.len().saturating_sub(1)
        ));
    }
    let mut values = [0.0_f64; 6];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = parse_parameter(&fields, index + 1, pointer, "line")?;
    }
    Ok(IgesCurveGeometry::Line {
        start: transform.transform_point([values[0], values[1], values[2]]),
        end: transform.transform_point([values[3], values[4], values[5]]),
    })
}

fn parse_circular_arc_100(
    parameters: &str,
    transform: &IgesTransform,
    pointer: usize,
) -> Result<IgesCurveGeometry, String> {
    let fields = split_parameters(parameters);
    if fields.len() < 8 {
        return Err(format!(
            "the IGES type 100 circular arc {pointer} carries {} parameter field(s); an arc needs the plane \
             elevation and three 2D points",
            fields.len().saturating_sub(1)
        ));
    }
    let mut values = [0.0_f64; 7];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = parse_parameter(&fields, index + 1, pointer, "circular arc")?;
    }
    let elevation = values[0];
    let center = [values[1], values[2], elevation];
    let start = [values[3], values[4], elevation];
    let end = [values[5], values[6], elevation];
    let radius = ((start[0] - center[0]).powi(2) + (start[1] - center[1]).powi(2)).sqrt();
    if !radius.is_finite() || radius <= 0.0 {
        return Err(format!(
            "the IGES type 100 circular arc {pointer} has centre {:?} and start point {:?}, i.e. a non-positive \
             radius",
            [center[0], center[1]],
            [start[0], start[1]]
        ));
    }
    let end_radius = ((end[0] - center[0]).powi(2) + (end[1] - center[1]).powi(2)).sqrt();
    if (end_radius - radius).abs() > radius * 1e-6 {
        return Err(format!(
            "the IGES type 100 circular arc {pointer}'s end point is {end_radius} mm from its centre but its start \
             point is {radius} mm; an arc's endpoints must lie on the same circle"
        ));
    }
    let (scale, similarity_error) = transform.similarity_scale().ok_or_else(|| {
        format!(
            "the transformation matrix applied to the IGES circular arc {pointer} collapses the linear part; the \
             arc's placement cannot be recovered"
        )
    })?;
    if similarity_error > 1e-6 {
        return Err(format!(
            "the transformation matrix applied to the IGES circular arc {pointer} is not a uniform scale plus \
             rotation (relative error {similarity_error:.3e}); the arc would become an ellipse, which the profile \
             representation (exact arcs and lines) cannot carry, so it is refused instead of being approximated"
        ));
    }
    let start_angle = (start[1] - center[1]).atan2(start[0] - center[0]);
    let end_angle = (end[1] - center[1]).atan2(end[0] - center[0]);
    let mut sweep = (end_angle - start_angle).rem_euclid(std::f64::consts::TAU);
    if sweep <= 1e-12 {
        // Start and end coincide: the arc is a full circle (the usual way a closed circle is
        // written as a single type 100 entity).
        sweep = std::f64::consts::TAU;
    }
    let normal_world = transform.transform_vector([0.0, 0.0, 1.0]);
    let normal_length = (normal_world[0].powi(2) + normal_world[1].powi(2) + normal_world[2].powi(2)).sqrt();
    Ok(IgesCurveGeometry::CircularArc {
        center: transform.transform_point(center),
        radius: radius * scale,
        start: transform.transform_point(start),
        end: transform.transform_point(end),
        sweep_rad: sweep,
        normal: [
            normal_world[0] / normal_length,
            normal_world[1] / normal_length,
            normal_world[2] / normal_length,
        ],
    })
}

fn parse_rational_bspline_curve_126(
    parameters: &str,
    transform: &IgesTransform,
    pointer: usize,
) -> Result<IgesCurveGeometry, String> {
    let fields = split_parameters(parameters);
    if fields.len() < 9 {
        return Err(format!(
            "the IGES type 126 b-spline curve {pointer} carries {} parameter field(s); it needs the upper index, \
             degree and control-point data",
            fields.len().saturating_sub(1)
        ));
    }
    let upper_index = fields[1].trim().parse::<usize>().map_err(|_| {
        format!(
            "the IGES type 126 b-spline curve {pointer} has a non-integer upper index (`{}`)",
            fields[1].trim()
        )
    })?;
    let degree = fields[2].trim().parse::<usize>().map_err(|_| {
        format!(
            "the IGES type 126 b-spline curve {pointer} has a non-integer degree (`{}`)",
            fields[2].trim()
        )
    })?;
    let control_point_count = upper_index + 1;
    // Layout: 126, K, M, PROP1..PROP4, (K+M+2) knots, (K+1) weights, (K+1) triples, V0, V1.
    let knots = control_point_count + degree + 1;
    let weights = control_point_count;
    let first_control_index = 7 + knots + weights;
    let last_control_index = first_control_index + (control_point_count - 1) * 3;
    if fields.len() <= last_control_index + 4 {
        return Err(format!(
            "the IGES type 126 b-spline curve {pointer} declares {control_point_count} control point(s) of degree \
             {degree} but carries only {} parameter field(s); the parameter data is truncated",
            fields.len().saturating_sub(1)
        ));
    }
    let read_point = |base: usize| -> Result<[f64; 3], String> {
        Ok([
            parse_parameter(&fields, base, pointer, "b-spline curve")?,
            parse_parameter(&fields, base + 1, pointer, "b-spline curve")?,
            parse_parameter(&fields, base + 2, pointer, "b-spline curve")?,
        ])
    };
    let first = read_point(first_control_index)?;
    let last = read_point(last_control_index)?;
    Ok(IgesCurveGeometry::RationalBsplineCurve {
        degree,
        control_point_count,
        first_control_point: transform.transform_point(first),
        last_control_point: transform.transform_point(last),
    })
}

fn parse_parameter(fields: &[String], index: usize, pointer: usize, what: &str) -> Result<f64, String> {
    fields[index].trim().parse::<f64>().map_err(|_| {
        format!(
            "the IGES {what} entity {pointer} has a non-numeric parameter at position {index} (`{}`)",
            fields[index].trim()
        )
    })
}

/// Exact axis-aligned bounding box of a circular arc in world space.
///
/// With `u` the unit direction from the centre to the arc's start point and `v = normal × u`, the arc
/// is `p(θ) = centre + r (cos θ · u + sin θ · v)` for `θ ∈ [0, sweep]`. Per axis that is
/// `a + r (A cos θ + B sin θ)`, whose extremes are the endpoints plus the turning points
/// `θ* = atan2(B, A)` and `θ* + π` whenever they fall inside the sweep. Reporting `centre ± radius`
/// on every axis instead would put a flat drawing's Z range at `±radius`, which is not geometry the
/// file contains.
fn arc_bbox(center: [f64; 3], radius: f64, start: [f64; 3], normal: [f64; 3], sweep_rad: f64) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut include = |point: [f64; 3]| {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    };
    let to_start = [start[0] - center[0], start[1] - center[1], start[2] - center[2]];
    let length = (to_start[0].powi(2) + to_start[1].powi(2) + to_start[2].powi(2)).sqrt();
    if length == 0.0 || !length.is_finite() {
        include(center);
        return (min, max);
    }
    let u = [to_start[0] / length, to_start[1] / length, to_start[2] / length];
    // v = normal x u, so that u x v = normal (the arc sweeps counter clockwise about `normal`).
    let v = [
        normal[1] * u[2] - normal[2] * u[1],
        normal[2] * u[0] - normal[0] * u[2],
        normal[0] * u[1] - normal[1] * u[0],
    ];
    include(start);
    let end_angle = sweep_rad;
    let end = [
        center[0] + radius * (end_angle.cos() * u[0] + end_angle.sin() * v[0]),
        center[1] + radius * (end_angle.cos() * u[1] + end_angle.sin() * v[1]),
        center[2] + radius * (end_angle.cos() * u[2] + end_angle.sin() * v[2]),
    ];
    include(end);
    let sweep_magnitude = sweep_rad.abs();
    for axis in 0..3 {
        let (a, b) = (u[axis], v[axis]);
        if a.hypot(b) < 1e-12 {
            // The axis is perpendicular to the arc's plane: this coordinate is constant.
            continue;
        }
        let turning = b.atan2(a);
        for candidate in [turning, turning + std::f64::consts::PI] {
            // `sweep_rad` may be signed; normalise the candidate into the swept interval.
            let offset = if sweep_rad >= 0.0 {
                candidate.rem_euclid(std::f64::consts::TAU)
            } else {
                (-candidate).rem_euclid(std::f64::consts::TAU)
            };
            if offset <= sweep_magnitude + 1e-12 {
                let angle = if sweep_rad >= 0.0 { offset } else { -offset };
                include([
                    center[0] + radius * (angle.cos() * u[0] + angle.sin() * v[0]),
                    center[1] + radius * (angle.cos() * u[1] + angle.sin() * v[1]),
                    center[2] + radius * (angle.cos() * u[2] + angle.sin() * v[2]),
                ]);
            }
        }
    }
    (min, max)
}

fn include_point(min: &mut [f64; 3], max: &mut [f64; 3], point: [f64; 3]) {
    for axis in 0..3 {
        min[axis] = min[axis].min(point[axis]);
        max[axis] = max[axis].max(point[axis]);
    }
}

fn distance_3d(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One entity to place in a generated IGES file.
    struct FixtureEntity {
        entity_type: usize,
        /// Parameter fields after the type number (the type is prepended by the builder).
        parameters: Vec<String>,
        /// 124 pointer (0 = none).
        transform: usize,
    }

    fn entity(entity_type: usize, parameters: &[&str], transform: usize) -> FixtureEntity {
        FixtureEntity {
            entity_type,
            parameters: parameters.iter().map(|value| value.to_string()).collect(),
            transform,
        }
    }

    fn line_fixture(from: [f64; 3], to: [f64; 3], transform: usize) -> FixtureEntity {
        entity(
            110,
            &[
                &from[0].to_string(),
                &from[1].to_string(),
                &from[2].to_string(),
                &to[0].to_string(),
                &to[1].to_string(),
                &to[2].to_string(),
            ],
            transform,
        )
    }

    fn arc_fixture(center: [f64; 2], start: [f64; 2], end: [f64; 2], transform: usize) -> FixtureEntity {
        entity(
            100,
            &[
                "0.0",
                &center[0].to_string(),
                &center[1].to_string(),
                &start[0].to_string(),
                &start[1].to_string(),
                &end[0].to_string(),
                &end[1].to_string(),
            ],
            transform,
        )
    }

    fn transform_fixture(translation: [f64; 3]) -> FixtureEntity {
        entity(
            124,
            &[
                "1.0",
                "0.0",
                "0.0",
                &translation[0].to_string(),
                "0.0",
                "1.0",
                "0.0",
                &translation[1].to_string(),
                "0.0",
                "0.0",
                "1.0",
                &translation[2].to_string(),
            ],
            0,
        )
    }

    fn composite_fixture(members: &[usize], transform: usize) -> FixtureEntity {
        let mut parameters = vec![members.len().to_string()];
        parameters.extend(members.iter().map(usize::to_string));
        FixtureEntity {
            entity_type: 102,
            parameters,
            transform,
        }
    }

    /// One 80-column record: the data truncated or space-padded to exactly 72 columns.
    fn fixed_record(data: &str, section: char, sequence: usize) -> String {
        let characters: Vec<char> = data.chars().collect();
        let mut field: Vec<char> = characters.iter().copied().take(72).collect();
        while field.len() < 72 {
            field.push(' ');
        }
        format!("{}{}{:07}\n", field.iter().collect::<String>(), section, sequence)
    }

    /// Serialise entities into a complete, self-consistent IGES-5 file.
    fn iges_file(entities: &[FixtureEntity]) -> String {
        let mut directory = String::new();
        let mut parameters = String::new();
        let mut pointer = 1usize;
        for (index, fixture) in entities.iter().enumerate() {
            let de = index + 1;
            let data = format!("{},{};", fixture.entity_type, fixture.parameters.join(","));
            let characters: Vec<char> = data.chars().collect();
            let chunk_count = characters.chunks(64).count();
            for chunk in characters.chunks(64) {
                let chunk: String = chunk.iter().collect();
                parameters.push_str(&format!("{:<64} {:7}P{:07}\n", chunk, de, pointer));
                pointer += 1;
            }
            directory.push_str(&format!(
                "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}\n",
                fixture.entity_type,
                0,
                0,
                0,
                0,
                0,
                fixture.transform,
                0,
                0,
                de * 2 - 1
            ));
            // The parameter pointer is only known after the previous entity's records: patch it by
            // rewriting the first D record below.
            directory.push_str(&format!(
                "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}\n",
                fixture.entity_type,
                0,
                0,
                chunk_count,
                0,
                0,
                0,
                "",
                0,
                de * 2
            ));
        }
        // Second pass: fill the parameter pointers, now that every entity's record count is known.
        let mut parameter_pointers = Vec::with_capacity(entities.len());
        let mut running = 1usize;
        for fixture in entities {
            let data = format!("{},{};", fixture.entity_type, fixture.parameters.join(","));
            let count = data.chars().collect::<Vec<char>>().chunks(64).count();
            parameter_pointers.push(running);
            running += count;
        }
        let mut patched = String::new();
        for (index, fixture) in entities.iter().enumerate() {
            let de = index + 1;
            let mut lines: Vec<String> = directory.lines().map(str::to_string).collect();
            lines[(de - 1) * 2] = format!(
                "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}",
                fixture.entity_type,
                parameter_pointers[index],
                0,
                0,
                0,
                0,
                fixture.transform,
                0,
                0,
                de * 2 - 1
            );
            patched.push_str(&lines[(de - 1) * 2]);
            patched.push('\n');
            patched.push_str(&lines[(de - 1) * 2 + 1]);
            patched.push('\n');
        }
        let start = fixed_record("generated by the WP-D6 kernel test", 'S', 1);
        let global = fixed_record(
            "1H,,1H;,2HFI,4HFILE,17HAETHER-KERNEL-1.0,32,38,6,308,15,2HFI,1.0,2,2HMM,1",
            'G',
            1,
        );
        let global_count = 1;
        let start_count = 1;
        let directory_count = entities.len() * 2;
        let parameter_count = running - 1;
        let terminator = fixed_record(
            &format!("S{start_count:07}G{global_count:07}D{directory_count:07}P{parameter_count:07}"),
            'T',
            1,
        );
        format!("{start}{global}{patched}{parameters}{terminator}")
    }

    #[test]
    fn transform_matrix_is_row_major_with_translation_in_the_fourth_column() {
        let fields = ["124", "1", "0", "0", "10", "0", "1", "0", "20", "0", "0", "1", "30"].join(",");
        let transform = parse_transformation(&fields).expect("a valid 124 must parse");
        assert_eq!(transform.transform_point([1.0, 2.0, 3.0]), [11.0, 22.0, 33.0]);
        assert!((transform.similarity_scale().expect("rigid is a similarity").0 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn similarity_scale_rejects_a_shear() {
        let fields = ["124", "1", "0.5", "0", "0", "0", "1", "0", "0", "0", "0", "1", "0"].join(",");
        let transform = parse_transformation(&fields).expect("a valid 124 must parse");
        let (_, error) = transform.similarity_scale().expect("still a similarity candidate");
        assert!(
            error > 1e-6,
            "a shear must not be accepted as a similarity, error was {error}"
        );
    }

    #[test]
    fn hollerith_strings_do_not_split_on_their_own_delimiters() {
        let fields = split_parameters("1H,,1H;,4HAB,C,2Hxy;");
        assert_eq!(fields[0], ",");
        assert_eq!(fields[1], ";");
        assert_eq!(fields[2], "AB,C");
        assert_eq!(fields[3], "xy");
    }

    #[test]
    fn short_record_is_refused_as_not_fixed_column() {
        let error = import_iges_curves("S0000001\n").expect_err("a short record must be refused");
        assert!(error.contains("80 columns"), "unexpected error: {error}");
    }

    #[test]
    fn empty_file_is_refused() {
        assert!(import_iges_curves("   ").expect_err("empty").contains("empty"));
    }

    #[test]
    fn generated_rectangle_imports_with_exact_area() {
        let file = iges_file(&[
            line_fixture([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], 0),
            line_fixture([100.0, 0.0, 0.0], [100.0, 80.0, 0.0], 0),
            line_fixture([100.0, 80.0, 0.0], [0.0, 80.0, 0.0], 0),
            line_fixture([0.0, 80.0, 0.0], [0.0, 0.0, 0.0], 0),
        ]);
        let report = import_iges_curves(&file).expect("the generated rectangle must import");
        assert_eq!(report.line_count, 4);
        assert_eq!(report.curve_count, 4);
        assert_eq!(report.transformation_count, 0);
        assert_eq!(report.closed_loop_count(), 1);
        assert_eq!(report.area_mm2(), Some(8000.0));
        assert!(report.declaration_mismatch.is_none(), "fixture must be self-consistent");
    }

    #[test]
    fn transformation_matrix_moves_the_curves() {
        let file = iges_file(&[
            transform_fixture([200.0, 0.0, 0.0]),
            line_fixture([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], 1),
            line_fixture([100.0, 0.0, 0.0], [100.0, 80.0, 0.0], 1),
            line_fixture([100.0, 80.0, 0.0], [0.0, 80.0, 0.0], 1),
            line_fixture([0.0, 80.0, 0.0], [0.0, 0.0, 0.0], 1),
        ]);
        let report = import_iges_curves(&file).expect("the transformed rectangle must import");
        assert_eq!(report.transformation_count, 1);
        assert_eq!(report.transformed_curve_count, 4);
        assert!((report.bbox_min[0] - 200.0).abs() < 1e-9);
        assert!((report.bbox_max[0] - 300.0).abs() < 1e-9);
        assert_eq!(report.area_mm2(), Some(8000.0));
    }

    #[test]
    fn composite_curve_membership_is_validated() {
        let file = iges_file(&[
            line_fixture([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], 0),
            composite_fixture(&[1, 9], 0),
        ]);
        let error = import_iges_curves(&file).expect_err("a dangling member must be refused");
        assert!(error.contains("does not exist"), "unexpected error: {error}");
    }

    #[test]
    fn rational_bspline_curve_is_counted_but_not_converted() {
        // Degree 1, 2 control points, clamped knots: a straight segment written the b-spline way.
        let file = iges_file(&[entity(
            126,
            &[
                "1", "1", "0", "0", "0", "0", // K, M, PROP1..PROP4
                "0.0", "0.0", "1.0", "1.0", // 4 knots
                "1.0", "1.0", // 2 weights
                "0.0", "0.0", "0.0", "100.0", "0.0", "0.0", // 2 control points
                "0.0", "1.0", // V0, V1
            ],
            0,
        )]);
        let report = import_iges_curves(&file).expect("a b-spline curve must import");
        assert_eq!(report.nurbs_curve_count, 1);
        assert_eq!(report.curve_count, 1);
        assert_eq!(report.not_converted_curve_count, 1);
        assert!(report.planar_profile.is_none());
        assert!(report.bbox_includes_control_polygons);
        assert!((report.bbox_max[0] - 100.0).abs() < 1e-9);
    }

    #[test]
    fn surface_only_file_is_refused() {
        let file = iges_file(&[entity(128, &["1", "1", "1", "1"], 0)]);
        let error = import_iges_curves(&file).expect_err("a surface-only file must be refused");
        assert!(error.contains("no supported curve"), "unexpected error: {error}");
        assert!(error.contains("128"), "the refusal must name the skipped type: {error}");
    }

    #[test]
    fn arc_endpoint_off_the_circle_is_refused() {
        // End point 11 mm from a centre the start point is 10 mm from.
        let file = iges_file(&[arc_fixture([0.0, 0.0], [10.0, 0.0], [0.0, 11.0], 0)]);
        let error = import_iges_curves(&file).expect_err("an inconsistent arc must be refused");
        assert!(error.contains("same circle"), "unexpected error: {error}");
    }

    #[test]
    fn non_similarity_transform_on_an_arc_is_refused() {
        let shear = entity(
            124,
            &[
                "1.0", "0.0", "0.0", "0.0", "0.5", "1.0", "0.0", "0.0", "0.0", "0.0", "1.0", "0.0",
            ],
            0,
        );
        let file = iges_file(&[shear, arc_fixture([0.0, 0.0], [10.0, 0.0], [0.0, 10.0], 1)]);
        let error = import_iges_curves(&file).expect_err("a sheared arc must be refused");
        assert!(error.contains("ellipse"), "unexpected error: {error}");
    }
}
