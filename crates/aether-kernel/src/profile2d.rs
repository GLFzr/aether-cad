//! Closed 2D profile assembly shared by the DXF and IGES importers (WP-D6, register M05/M26).
//!
//! An imported 2D drawing is a **soup of curve segments**: the file says "there is a line from A to
//! B and an arc from B to C", it does not say "these four segments are one closed rectangle". This
//! module turns that soup into the thing the product can actually use — a set of **closed loops**
//! with an exact area, a nesting depth (outer boundary vs. hole) and a tessellated polygon that an
//! extrusion can sweep.
//!
//! Everything here is deliberately independent of the file format: [`crate::dxf_import`] and
//! [`crate::iges_import`] normalise their entities into [`ProfileSegment`]s and then share the same
//! chaining, area and self-intersection code. That is what makes "the DXF area equals the IGES
//! area" a structural property rather than two implementations that happen to agree.
//!
//! # Exactness
//!
//! The area is **not** computed from the tessellation. Green's theorem is integrated in closed form
//! over each segment (`1/2 ∮ (x dy - y dx)`), with the circular-arc term evaluated analytically, so
//! a full circle of radius 10 reports `100 * PI` mm² to the last bit and an arc-heavy drawing does
//! not accumulate chord error. The tessellation exists only for the *extrudable* polygon form and
//! its chord tolerance is reported next to the exact area, never confused with it.
//!
//! # Honesty
//!
//! A segment that cannot be closed is not "close enough": [`chain_segments`] returns it as an
//! [`OpenChain`] with its measured gap, and the DXF importer turns that into an explicit error
//! (a profile that the kernel would silently close would move the geometry the caller drew). A
//! self-intersecting loop is likewise reported, not repaired — an even-odd interpretation of a
//! bow-tie is a different part than the one in the file.

use std::f64::consts::TAU;

/// Default distance (mm) within which two segment endpoints are considered the same vertex.
///
/// One millionth of a millimetre is below any real drawing's resolution but above the rounding a
/// 6-decimal ASCII DXF applies to a shared vertex (`AETHER-CAD`'s own writer prints `{:.6}`), so an
/// exact profile stays exact while a genuinely open chain is not glued shut.
pub const DEFAULT_ENDPOINT_TOLERANCE_MM: f64 = 1e-5;

/// Default chord deviation (mm) used when a curved profile is tessellated for extrusion.
pub const DEFAULT_CHORD_TOLERANCE_MM: f64 = 1e-3;

/// Upper bound on the number of chords one arc is split into. A pathological radius/tolerance
/// ratio is clamped here (and reported through [`ProfileSegment::chord_count`]) instead of
/// allocating unbounded memory for a request the caller only wants a summary of.
pub const MAX_ARC_CHORDS: usize = 4096;

/// One directed piece of a 2D curve.
///
/// An arc is stored as centre + radius + start angle + **signed** sweep (positive = counter
/// clockwise). Using a signed sweep instead of a start/end angle pair keeps [`Self::reversed`]
/// exact (a reversed arc is the same circle traversed the other way) and makes the closed-form area
/// integral below sign-correct without any angle normalisation at area time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfileSegment {
    /// Straight segment from `start` to `end`.
    Line { start: [f64; 2], end: [f64; 2] },
    /// Circular arc on the circle `(centre, radius)` swept from `start_angle` by `sweep` radians.
    Arc {
        center: [f64; 2],
        radius: f64,
        start_angle: f64,
        sweep: f64,
    },
}

impl ProfileSegment {
    /// A straight segment. Degeneracy is checked by the importer (see [`Self::is_degenerate`]).
    pub fn line(start: [f64; 2], end: [f64; 2]) -> Self {
        Self::Line { start, end }
    }

    /// A circular arc with a signed sweep. `radius` must be finite and positive, `sweep` non-zero
    /// and at most one full turn.
    pub fn arc(center: [f64; 2], radius: f64, start_angle: f64, sweep: f64) -> Result<Self, String> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err(format!("a circular arc needs a finite radius > 0, got {radius}"));
        }
        if !sweep.is_finite() || sweep == 0.0 || sweep.abs() > TAU + 1e-9 {
            return Err(format!(
                "a circular arc needs a finite non-zero sweep of at most one turn, got {sweep}"
            ));
        }
        if !center.iter().all(|coordinate| coordinate.is_finite()) || !start_angle.is_finite() {
            return Err("a circular arc needs finite centre coordinates and a finite start angle".to_string());
        }
        Ok(Self::Arc {
            center,
            radius,
            start_angle,
            sweep: sweep.clamp(-TAU, TAU),
        })
    }

    /// The point the segment starts at.
    pub fn start(&self) -> [f64; 2] {
        match self {
            Self::Line { start, .. } => *start,
            Self::Arc {
                center,
                radius,
                start_angle,
                ..
            } => [
                center[0] + radius * start_angle.cos(),
                center[1] + radius * start_angle.sin(),
            ],
        }
    }

    /// The point the segment ends at.
    pub fn end(&self) -> [f64; 2] {
        match self {
            Self::Line { end, .. } => *end,
            Self::Arc {
                center,
                radius,
                start_angle,
                sweep,
            } => {
                let angle = start_angle + sweep;
                [center[0] + radius * angle.cos(), center[1] + radius * angle.sin()]
            }
        }
    }

    /// The same geometric curve traversed in the opposite direction.
    ///
    /// For a line this swaps the endpoints; for an arc it keeps the circle and negates the sweep,
    /// which is exact (no angle conversion, so reversing a loop cannot itself introduce a gap).
    pub fn reversed(&self) -> Self {
        match self {
            Self::Line { start, end } => Self::Line {
                start: *end,
                end: *start,
            },
            Self::Arc {
                center,
                radius,
                start_angle,
                sweep,
            } => Self::Arc {
                center: *center,
                radius: *radius,
                start_angle: start_angle + sweep,
                sweep: -sweep,
            },
        }
    }

    /// `1/2 ∮ (x dy - y dx)` over this segment — the signed area it contributes to a closed loop.
    ///
    /// * line `p -> q`: `1/2 (p.x q.y - q.x p.y)` (the triangle against the origin);
    /// * arc: integrating `p(θ) = c + r (cos θ, sin θ)` gives
    ///   `1/2 [ c.x r (sin θ₂ - sin θ₁) - c.y r (cos θ₂ - cos θ₁) + r² (θ₂ - θ₁) ]`,
    ///   which for a full turn reduces to `π r²` exactly.
    ///
    /// The formula is exact for both segment kinds, so the loop area carries no tessellation error.
    pub fn signed_area_contribution(&self) -> f64 {
        match self {
            Self::Line { start, end } => 0.5 * (start[0] * end[1] - end[0] * start[1]),
            Self::Arc {
                center,
                radius,
                start_angle,
                sweep,
            } => {
                let a1 = *start_angle;
                let a2 = start_angle + sweep;
                0.5 * (center[0] * radius * (a2.sin() - a1.sin()) - center[1] * radius * (a2.cos() - a1.cos())
                    + radius * radius * sweep)
            }
        }
    }

    /// Arc length of the segment in mm (the polygon perimeter contribution is the chord sum, not
    /// this — a straight segment's two agree).
    pub fn length_mm(&self) -> f64 {
        match self {
            Self::Line { start, end } => distance(*start, *end),
            Self::Arc { radius, sweep, .. } => radius * sweep.abs(),
        }
    }

    /// Axis-aligned bounding box of the segment, `(min, max)`.
    ///
    /// An arc's box is not its endpoints' box: the circle's quadrant points are added when the
    /// sweep passes them, which is what makes a quarter arc's box exact.
    pub fn bbox(&self) -> ([f64; 2], [f64; 2]) {
        let (start, end) = (self.start(), self.end());
        let mut min = [start[0].min(end[0]), start[1].min(end[1])];
        let mut max = [start[0].max(end[0]), start[1].max(end[1])];
        if let Self::Arc {
            center,
            radius,
            start_angle,
            sweep,
        } = self
        {
            for quadrant in 0..4 {
                let angle = quadrant as f64 * (TAU / 4.0);
                // Only an angle **strictly inside** the sweep can extend the box: the two boundary
                // angles are already the endpoints, and testing them strictly keeps a quadrant
                // point that coincides with an endpoint from being double counted.
                if sweep_strictly_contains(*start_angle, *sweep, angle) {
                    let x = center[0] + radius * angle.cos();
                    let y = center[1] + radius * angle.sin();
                    min[0] = min[0].min(x);
                    min[1] = min[1].min(y);
                    max[0] = max[0].max(x);
                    max[1] = max[1].max(y);
                }
            }
        }
        (min, max)
    }

    /// Number of chords [`Self::tessellate_into`] will emit for `chord_tolerance_mm`.
    ///
    /// `0` for a line. The clamp at [`MAX_ARC_CHORDS`] is part of the returned value so a caller can
    /// report that the requested tolerance was not honoured instead of believing it was.
    pub fn chord_count(&self, chord_tolerance_mm: f64) -> usize {
        match self {
            Self::Line { .. } => 0,
            Self::Arc { radius, sweep, .. } => {
                let step = max_angle_step(*radius, chord_tolerance_mm);
                let count = (sweep.abs() / step).ceil();
                if !count.is_finite() || count < 1.0 {
                    1
                } else if count > MAX_ARC_CHORDS as f64 {
                    MAX_ARC_CHORDS
                } else {
                    count as usize
                }
            }
        }
    }

    /// Append the vertices this segment contributes to a closed polygon, **excluding its end
    /// point** (the next segment starts there, and the loop closes back onto the first vertex).
    pub fn tessellate_into(&self, chord_tolerance_mm: f64, out: &mut Vec<[f64; 2]>) {
        match self {
            Self::Line { start, .. } => out.push(*start),
            Self::Arc {
                center,
                radius,
                start_angle,
                sweep,
            } => {
                let chords = self.chord_count(chord_tolerance_mm);
                for index in 0..chords {
                    let t = index as f64 / chords as f64;
                    let angle = start_angle + sweep * t;
                    out.push([center[0] + radius * angle.cos(), center[1] + radius * angle.sin()]);
                }
            }
        }
    }

    /// True when the segment carries no geometry: a zero-length line or (defensively) a circular
    /// arc whose radius vanished.
    pub fn is_degenerate(&self, endpoint_tolerance_mm: f64) -> bool {
        match self {
            Self::Line { start, end } => distance(*start, *end) <= endpoint_tolerance_mm,
            Self::Arc { radius, sweep, .. } => {
                !radius.is_finite() || *radius <= 0.0 || !sweep.is_finite() || *sweep == 0.0
            }
        }
    }
}

/// A loop assembled from consecutive segments, closed within [`DEFAULT_ENDPOINT_TOLERANCE_MM`].
#[derive(Debug, Clone)]
pub struct RawLoop {
    pub segments: Vec<ProfileSegment>,
    /// Largest distance between the loop's end and its start, in mm. Zero (or far below the join
    /// tolerance) for a profile whose vertices are shared exactly.
    pub closure_gap_mm: f64,
}

impl RawLoop {
    /// Exact signed area (`+` counter clockwise, `-` clockwise) — see
    /// [`ProfileSegment::signed_area_contribution`].
    pub fn signed_area_mm2(&self) -> f64 {
        self.segments.iter().map(ProfileSegment::signed_area_contribution).sum()
    }

    /// Exact unsigned area in mm².
    pub fn area_mm2(&self) -> f64 {
        self.signed_area_mm2().abs()
    }

    /// Perimeter in mm (exact for arcs, chord-based only in the tessellated polygon form).
    pub fn perimeter_mm(&self) -> f64 {
        self.segments.iter().map(ProfileSegment::length_mm).sum()
    }

    /// Axis-aligned bounding box of the whole loop.
    pub fn bbox(&self) -> ([f64; 2], [f64; 2]) {
        let mut min = [f64::INFINITY, f64::INFINITY];
        let mut max = [f64::NEG_INFINITY, f64::NEG_INFINITY];
        for segment in &self.segments {
            let (segment_min, segment_max) = segment.bbox();
            min[0] = min[0].min(segment_min[0]);
            min[1] = min[1].min(segment_min[1]);
            max[0] = max[0].max(segment_max[0]);
            max[1] = max[1].max(segment_max[1]);
        }
        (min, max)
    }

    /// Closed polygon of the loop, first vertex repeated at the end.
    pub fn polygon(&self, chord_tolerance_mm: f64) -> Vec<[f64; 2]> {
        let mut points = Vec::new();
        for segment in &self.segments {
            segment.tessellate_into(chord_tolerance_mm, &mut points);
        }
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        points
    }

    /// Sum of the chords the tessellated form will use (0 for an all-line loop).
    pub fn chord_count(&self, chord_tolerance_mm: f64) -> usize {
        self.segments
            .iter()
            .map(|segment| segment.chord_count(chord_tolerance_mm))
            .sum()
    }
}

/// A chain that did **not** close: it has two loose ends, and the distance between them is the gap
/// the importer must report rather than repair.
#[derive(Debug, Clone)]
pub struct OpenChain {
    pub segments: Vec<ProfileSegment>,
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub gap_mm: f64,
}

impl OpenChain {
    /// The endpoints the caller can look at to find the gap in the drawing.
    pub fn loose_ends(&self) -> [[f64; 2]; 2] {
        [self.start, self.end]
    }
}

/// Result of gluing a segment soup into loops.
#[derive(Debug, Clone, Default)]
pub struct ChainOutcome {
    /// Chains that closed onto their first vertex.
    pub loops: Vec<RawLoop>,
    /// Chains that did not close (any of these is an explicit import error for the DXF path).
    pub open_chains: Vec<OpenChain>,
    /// Number of vertices where **more than two** segment ends meet. A profile vertex has exactly
    /// two; a third end means the soup is ambiguous (a T junction) and the greedy walk below was
    /// not able to prove a unique loop for it.
    pub ambiguous_junctions: usize,
    /// Number of segments dropped because they encode a curve an earlier segment already encodes.
    ///
    /// Drawings carry duplicates routinely — `AETHER-CAD`'s own HLR TOP-view export of a box writes
    /// each outline edge twice, once for the top face and once for the bottom face — and two
    /// identical curves are the *same* geometry, so counting them twice would turn an unambiguous
    /// rectangle into a four-way junction. The count is reported so the caller can see that the
    /// source file had duplicates rather than that the reader invented an edge.
    pub duplicate_segments: usize,
}

impl ChainOutcome {
    /// Total number of segments consumed into loops or open chains.
    pub fn connected_segments(&self) -> usize {
        self.loops.iter().map(|loop_| loop_.segments.len()).sum::<usize>()
            + self.open_chains.iter().map(|chain| chain.segments.len()).sum::<usize>()
    }

    /// Largest closure gap over every chain (closed or open).
    pub fn max_gap_mm(&self) -> f64 {
        let loop_gap = self
            .loops
            .iter()
            .map(|loop_| loop_.closure_gap_mm)
            .fold(0.0_f64, f64::max);
        let open_gap = self
            .open_chains
            .iter()
            .map(|chain| chain.gap_mm)
            .fold(0.0_f64, f64::max);
        loop_gap.max(open_gap)
    }
}

/// Glue a segment soup into closed loops, greedily following shared endpoints.
///
/// The walk starts at the first unused segment and keeps appending a segment whose **start or end**
/// coincides (within `endpoint_tolerance_mm`) with the current end of the chain; a segment taken in
/// the reverse direction is reversed first so that every appended segment has the same orientation
/// as the chain. A chain whose current end meets its own first vertex closes and becomes a
/// [`RawLoop`]; a chain with no candidate left is an [`OpenChain`] carrying its measured gap.
///
/// The algorithm is deterministic (segments are visited in input order, candidates in index order)
/// so the same file always produces the same loop order, which is what lets a test pin the loop
/// count *and* each loop's area.
pub fn chain_segments(segments: &[ProfileSegment], endpoint_tolerance_mm: f64) -> ChainOutcome {
    let mut outcome = ChainOutcome::default();
    let (segments, duplicate_segments) = deduplicate_segments(segments, endpoint_tolerance_mm);
    outcome.duplicate_segments = duplicate_segments;
    let segments = segments.as_slice();
    let mut used = vec![false; segments.len()];
    outcome.ambiguous_junctions = count_ambiguous_junctions(segments, endpoint_tolerance_mm);

    for seed in 0..segments.len() {
        if used[seed] {
            continue;
        }
        used[seed] = true;
        let mut chain: Vec<ProfileSegment> = vec![segments[seed]];
        let mut cursor = segments[seed].end();
        let target = segments[seed].start();
        loop {
            if chain.len() > 1 && distance(cursor, target) <= endpoint_tolerance_mm {
                break;
            }
            let mut next: Option<(usize, bool)> = None;
            for (index, candidate) in segments.iter().enumerate() {
                if used[index] {
                    continue;
                }
                if distance(candidate.start(), cursor) <= endpoint_tolerance_mm {
                    next = Some((index, false));
                    break;
                }
                if distance(candidate.end(), cursor) <= endpoint_tolerance_mm {
                    next = Some((index, true));
                    break;
                }
            }
            match next {
                Some((index, reverse)) => {
                    used[index] = true;
                    let segment = if reverse {
                        segments[index].reversed()
                    } else {
                        segments[index]
                    };
                    cursor = segment.end();
                    chain.push(segment);
                }
                None => break,
            }
        }
        let start = chain[0].start();
        let gap = distance(cursor, target);
        if chain.len() > 1 && gap <= endpoint_tolerance_mm {
            outcome.loops.push(RawLoop {
                closure_gap_mm: gap,
                segments: chain,
            });
        } else if chain.len() == 1 && matches!(chain[0], ProfileSegment::Arc { .. }) {
            // A full-turn arc (a DXF CIRCLE, an IGES closed circle split into one arc) starts and
            // ends at the same point, so it is already a closed loop on its own.
            let segment = chain.remove(0);
            if distance(segment.start(), segment.end()) <= endpoint_tolerance_mm {
                outcome.loops.push(RawLoop {
                    closure_gap_mm: distance(segment.start(), segment.end()),
                    segments: vec![segment],
                });
            } else {
                outcome.open_chains.push(OpenChain {
                    start: segment.start(),
                    end: segment.end(),
                    gap_mm: distance(segment.start(), segment.end()),
                    segments: vec![segment],
                });
            }
        } else {
            outcome.open_chains.push(OpenChain {
                start,
                end: cursor,
                gap_mm: gap,
                segments: chain,
            });
        }
    }
    outcome
}

/// A closed loop's measured geometry, as the importers report it.
#[derive(Debug, Clone)]
pub struct LoopGeometry {
    /// Index of the loop in the file/import order (stable, so a caller can re-fetch it).
    pub index: usize,
    pub segment_count: usize,
    /// Number of vertices in the tessellated polygon (excluding the repeated closing vertex).
    pub vertex_count: usize,
    /// Exact signed area, `+` for counter clockwise.
    pub signed_area_mm2: f64,
    /// Exact unsigned area.
    pub area_mm2: f64,
    /// Nesting depth: `0` = outer boundary, `1` = hole in an outer boundary, `2` = island in a
    /// hole, and so on.
    pub depth: usize,
    pub perimeter_mm: f64,
    pub bbox_min: [f64; 2],
    pub bbox_max: [f64; 2],
    /// Number of chords the tessellated form uses (`0` = straight-edged loop).
    pub chord_count: usize,
    /// True when this loop is a hole (`depth` odd): its area is **subtracted** from the region.
    pub is_hole: bool,
}

/// One extrudable profile: an outer boundary with the holes directly inside it.
#[derive(Debug, Clone)]
pub struct ExtrusionProfile {
    /// Outer boundary polygon (tessellated), counter-clockwise, closed (first vertex repeated).
    pub outer: Vec<[f64; 2]>,
    /// Hole polygons, clockwise, closed (first vertex repeated).
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// A set of closed loops that form one 2D region description.
#[derive(Debug, Clone)]
pub struct CompositeProfile {
    pub loops: Vec<LoopGeometry>,
    /// Number of outer boundaries (even nesting depth).
    pub region_count: usize,
    /// Number of holes (odd nesting depth).
    pub hole_count: usize,
    /// Net region area: `Σ (-1)^depth * |area|`, so a plate with a hole reports the plate's
    /// material area and not the sum of two overlapping polygons.
    pub net_area_mm2: f64,
    pub bbox_min: [f64; 2],
    pub bbox_max: [f64; 2],
    /// Largest closure gap over the loops (they all closed, so this is the join residual).
    pub closure_gap_max_mm: f64,
    pub perimeter_mm: f64,
    /// Chord tolerance the polygons below were tessellated with.
    pub chord_tolerance_mm: f64,
    pub extrusion_profiles: Vec<ExtrusionProfile>,
    /// True when a loop's tessellation was clamped at [`MAX_ARC_CHORDS`] and therefore does **not**
    /// honour `chord_tolerance_mm`; the reason names the loop.
    pub chord_limit_reason: Option<String>,
}

/// Turn closed [`RawLoop`]s into a [`CompositeProfile`]: nesting depth, exact areas, bboxes and the
/// extrudable (outer + holes) form.
///
/// Depth is decided by **containment of a representative point**, not by winding direction: real
/// drawings mix clockwise and counter-clockwise loops freely, so the direction carries no reliable
/// meaning. The point-in-polygon test uses the loop's tessellated polygon; a loop that sits exactly
/// on another loop's boundary is not classified as inside it (a shared edge belongs to neither).
pub fn assemble_composite(loops: &[RawLoop], chord_tolerance_mm: f64) -> CompositeProfile {
    let polygons: Vec<Vec<[f64; 2]>> = loops.iter().map(|loop_| loop_.polygon(chord_tolerance_mm)).collect();

    let mut depths = vec![0usize; loops.len()];
    for (index, polygon) in polygons.iter().enumerate() {
        let Some(probe) = representative_point(polygon) else {
            continue;
        };
        let mut depth = 0;
        for (other_index, other) in polygons.iter().enumerate() {
            if other_index == index || other.len() < 4 {
                continue;
            }
            if point_in_polygon(probe, other) {
                depth += 1;
            }
        }
        depths[index] = depth;
    }

    let area_sum =
        |indices: &mut dyn Iterator<Item = usize>| -> f64 { indices.map(|index| loops[index].signed_area_mm2()).sum() };
    let signed = area_sum(&mut (0..loops.len()));
    // Winding direction is arbitrary in a drawing, so the *sign convention* is decided by the depth
    // parity and the loop's own orientation is irrelevant — but the whole set's orientation is
    // still reported by `net_area_mm2` being positive for an outward-facing region set.
    let net_sign: f64 = if signed < 0.0 { -1.0 } else { 1.0 };

    let mut geometry = Vec::with_capacity(loops.len());
    let mut net_area = 0.0;
    let mut bbox_min = [f64::INFINITY, f64::INFINITY];
    let mut bbox_max = [f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut closure_gap_max = 0.0_f64;
    let mut perimeter = 0.0;
    let mut chord_limit_reason = None;
    for (index, loop_) in loops.iter().enumerate() {
        let area = loop_.area_mm2();
        let is_hole = !depths[index].is_multiple_of(2);
        net_area += if is_hole { -area } else { area };
        let (min, max) = loop_.bbox();
        bbox_min[0] = bbox_min[0].min(min[0]);
        bbox_min[1] = bbox_min[1].min(min[1]);
        bbox_max[0] = bbox_max[0].max(max[0]);
        bbox_max[1] = bbox_max[1].max(max[1]);
        closure_gap_max = closure_gap_max.max(loop_.closure_gap_mm);
        perimeter += loop_.perimeter_mm();
        let chords = loop_.chord_count(chord_tolerance_mm);
        if chords >= MAX_ARC_CHORDS {
            chord_limit_reason = Some(format!(
                "loop {index} needed more than {MAX_ARC_CHORDS} chords for a chord deviation of \
                 {chord_tolerance_mm} mm; its tessellated polygon is clamped and does not honour the \
                 requested tolerance (the exact area is unaffected)"
            ));
        }
        geometry.push(LoopGeometry {
            index,
            segment_count: loop_.segments.len(),
            vertex_count: polygons[index].len().saturating_sub(1),
            signed_area_mm2: loop_.signed_area_mm2(),
            area_mm2: area,
            depth: depths[index],
            perimeter_mm: loop_.perimeter_mm(),
            bbox_min: min,
            bbox_max: max,
            chord_count: chords,
            is_hole,
        });
    }
    if !net_sign.is_finite() || geometry.is_empty() {
        bbox_min = [0.0, 0.0];
        bbox_max = [0.0, 0.0];
    }
    net_area *= net_sign;

    // Extrusion form: every even-depth loop is an outer boundary; a hole belongs to the smallest
    // even-depth loop that contains it.
    let mut extrusion_profiles = Vec::new();
    let outer_indices: Vec<usize> = (0..loops.len())
        .filter(|index| depths[*index].is_multiple_of(2))
        .collect();
    for outer in &outer_indices {
        let mut outer_polygon = polygons[*outer].clone();
        orient_polygon(&mut outer_polygon, true);
        let mut holes = Vec::new();
        for hole_candidate in 0..loops.len() {
            if depths[hole_candidate].is_multiple_of(2) {
                continue;
            }
            let Some(probe) = representative_point(&polygons[hole_candidate]) else {
                continue;
            };
            if !point_in_polygon(probe, &polygons[*outer]) {
                continue;
            }
            let parent = outer_indices
                .iter()
                .copied()
                .filter(|candidate| {
                    let Some(inner_probe) = representative_point(&polygons[hole_candidate]) else {
                        return false;
                    };
                    candidate == outer || point_in_polygon(inner_probe, &polygons[*candidate])
                })
                .min_by(|left, right| {
                    loops[*left]
                        .area_mm2()
                        .partial_cmp(&loops[*right].area_mm2())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            if parent != Some(*outer) {
                continue;
            }
            let mut hole_polygon = polygons[hole_candidate].clone();
            orient_polygon(&mut hole_polygon, false);
            holes.push(hole_polygon);
        }
        extrusion_profiles.push(ExtrusionProfile {
            outer: outer_polygon,
            holes,
        });
    }

    CompositeProfile {
        region_count: geometry.iter().filter(|loop_| loop_.depth.is_multiple_of(2)).count(),
        hole_count: geometry.iter().filter(|loop_| !loop_.depth.is_multiple_of(2)).count(),
        loops: geometry,
        net_area_mm2: net_area,
        bbox_min,
        bbox_max,
        closure_gap_max_mm: closure_gap_max,
        perimeter_mm: perimeter,
        chord_tolerance_mm,
        extrusion_profiles,
        chord_limit_reason,
    }
}

/// A measured crossing of two non-adjacent edges of one loop.
#[derive(Debug, Clone, Copy)]
pub struct SelfIntersection {
    /// Index into the loop slice handed to [`find_self_intersections`].
    pub loop_index: usize,
    /// Tessellated edge indices that cross.
    pub edge_a: usize,
    pub edge_b: usize,
    pub point: [f64; 2],
}

/// Find proper crossings between non-adjacent edges of each loop's tessellated polygon.
///
/// Only proper crossings are reported (edges that merely share an endpoint are adjacent by
/// construction and are skipped), because those are the ones that make the even-odd interpretation
/// of the drawing ambiguous. A loop that touches itself at a single vertex is therefore not
/// reported as self-intersecting — it is a valid, if unusual, profile.
pub fn find_self_intersections(loops: &[RawLoop], chord_tolerance_mm: f64) -> Vec<SelfIntersection> {
    let mut found = Vec::new();
    for (loop_index, loop_) in loops.iter().enumerate() {
        let polygon = loop_.polygon(chord_tolerance_mm);
        if polygon.len() < 4 {
            continue;
        }
        let edges = polygon.len() - 1;
        for first in 0..edges {
            for second in (first + 1)..edges {
                // Adjacent edges share an endpoint by construction; the first and last edge are
                // adjacent too because the polygon is closed.
                if second == first + 1 || (first == 0 && second + 1 == edges) {
                    continue;
                }
                if let Some(point) =
                    strict_segment_crossing(polygon[first], polygon[first + 1], polygon[second], polygon[second + 1])
                {
                    found.push(SelfIntersection {
                        loop_index,
                        edge_a: first,
                        edge_b: second,
                        point,
                    });
                }
            }
        }
    }
    found
}

/// Ray-casting point-in-polygon test for a **closed** polygon (first vertex repeated).
///
/// Points exactly on the boundary are reported as outside: a loop that shares an edge with another
/// loop is neither inside it nor a hole of it, and pretending otherwise would invent a nesting the
/// drawing does not state.
pub fn point_in_polygon(point: [f64; 2], polygon: &[[f64; 2]]) -> bool {
    if polygon.len() < 4 {
        return false;
    }
    let mut inside = false;
    let edges = polygon.len() - 1;
    for index in 0..edges {
        let a = polygon[index];
        let b = polygon[index + 1];
        if point_on_segment(point, a, b) {
            return false;
        }
        let crosses = (a[1] > point[1]) != (b[1] > point[1]);
        if crosses {
            let x = a[0] + (point[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if point[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Reverse a closed polygon in place when its winding does not match `counter_clockwise`.
fn orient_polygon(polygon: &mut [[f64; 2]], counter_clockwise: bool) {
    if polygon.len() < 4 {
        return;
    }
    let mut signed = 0.0;
    for index in 0..polygon.len() - 1 {
        let a = polygon[index];
        let b = polygon[index + 1];
        signed += a[0] * b[1] - b[0] * a[1];
    }
    if (signed > 0.0) != counter_clockwise {
        polygon.reverse();
    }
}

/// A point from which the loop's nesting can be probed: the average of the first edge's midpoint
/// and the polygon centroid would risk landing on a boundary; a point pushed slightly *inwards*
/// from the first edge's midpoint along the polygon's own winding is robust for the simple,
/// non-degenerate polygons the importers accept.
fn representative_point(polygon: &[[f64; 2]]) -> Option<[f64; 2]> {
    if polygon.len() < 4 {
        return None;
    }
    let a = polygon[0];
    let b = polygon[1];
    let mut signed = 0.0;
    for index in 0..polygon.len() - 1 {
        let p = polygon[index];
        let q = polygon[index + 1];
        signed += p[0] * q[1] - q[0] * p[1];
    }
    let orientation = if signed >= 0.0 { 1.0 } else { -1.0 };
    let midpoint = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let edge = [b[0] - a[0], b[1] - a[1]];
    let length = edge[0].hypot(edge[1]);
    if length == 0.0 {
        return Some(midpoint);
    }
    // Left normal of the edge for a counter-clockwise polygon points into the loop.
    let normal = [-edge[1] / length * orientation, edge[0] / length * orientation];
    let scale = signed.abs() * 0.5;
    let step = (length * 1e-3).min(scale.max(1e-9) * 1e-3).max(1e-12);
    Some([midpoint[0] + normal[0] * step, midpoint[1] + normal[1] * step])
}

/// Euclidean distance between two 2D points.
fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// True when `angle` lies **strictly** inside the sweep starting at `start_angle`.
fn sweep_strictly_contains(start_angle: f64, sweep: f64, angle: f64) -> bool {
    let forward = (angle - start_angle).rem_euclid(TAU);
    if sweep > 0.0 {
        if sweep >= TAU - 1e-12 {
            return false;
        }
        forward > 1e-12 && forward < sweep - 1e-12
    } else {
        let magnitude = -sweep;
        if magnitude >= TAU - 1e-12 {
            return false;
        }
        let backward = if forward == 0.0 { 0.0 } else { TAU - forward };
        backward > 1e-12 && backward < magnitude - 1e-12
    }
}

/// Largest angular step between two chords that keeps the sagitta under `chord_tolerance_mm`.
fn max_angle_step(radius: f64, chord_tolerance_mm: f64) -> f64 {
    if !chord_tolerance_mm.is_finite() || chord_tolerance_mm <= 0.0 {
        return TAU;
    }
    if chord_tolerance_mm >= radius {
        return TAU;
    }
    let cosine = (1.0 - chord_tolerance_mm / radius).clamp(-1.0, 1.0);
    2.0 * cosine.acos()
}

/// Drop segments that encode a curve an earlier segment already encodes, keeping input order.
///
/// Two segments coincide when a point-wise traversal of one is a traversal of the other within
/// `tolerance_mm` — for lines that means the same endpoints in either order, for arcs the same
/// circle and the same angular extent in either direction. Coincident curves are the *same*
/// geometry, so keeping both would make a plain rectangle look like a four-way junction; the exact
/// fit tolerance is the endpoint-join tolerance the caller already chose.
fn deduplicate_segments(segments: &[ProfileSegment], tolerance_mm: f64) -> (Vec<ProfileSegment>, usize) {
    let mut kept: Vec<ProfileSegment> = Vec::with_capacity(segments.len());
    let mut duplicates = 0usize;
    for segment in segments {
        if kept
            .iter()
            .any(|existing| segments_coincide(*existing, *segment, tolerance_mm))
        {
            duplicates += 1;
            continue;
        }
        kept.push(*segment);
    }
    (kept, duplicates)
}

/// True when the two segments are the same curve (possibly traversed in opposite directions).
fn segments_coincide(a: ProfileSegment, b: ProfileSegment, tolerance_mm: f64) -> bool {
    match (a, b) {
        (
            ProfileSegment::Line {
                start: a_start,
                end: a_end,
            },
            ProfileSegment::Line {
                start: b_start,
                end: b_end,
            },
        ) => {
            (distance(a_start, b_start) <= tolerance_mm && distance(a_end, b_end) <= tolerance_mm)
                || (distance(a_start, b_end) <= tolerance_mm && distance(a_end, b_start) <= tolerance_mm)
        }
        (
            ProfileSegment::Arc {
                center: a_center,
                radius: a_radius,
                start_angle: a_start,
                sweep: a_sweep,
            },
            ProfileSegment::Arc {
                center: b_center,
                radius: b_radius,
                start_angle: b_start,
                sweep: b_sweep,
            },
        ) => {
            if distance(a_center, b_center) > tolerance_mm
                || (a_radius - b_radius).abs() > tolerance_mm
                || (a_sweep - b_sweep).abs() > 1e-9
            {
                return false;
            }
            // Same start angle, or the same arc traversed the other way (`reversed` moves the start
            // to the far end); a full circle has no distinguishing start, so any start matches.
            let full_turn = (a_sweep.abs() - TAU).abs() <= 1e-9;
            let angular_tolerance = (tolerance_mm / a_radius.max(1e-12)).max(1e-12);
            if full_turn {
                return true;
            }
            let forward = (a_start - b_start).rem_euclid(TAU);
            forward <= angular_tolerance || TAU - forward <= angular_tolerance
        }
        _ => false,
    }
}

/// Count vertices where more than two segment ends meet (a T junction).
fn count_ambiguous_junctions(segments: &[ProfileSegment], endpoint_tolerance_mm: f64) -> usize {
    let mut ends: Vec<[f64; 2]> = Vec::with_capacity(segments.len() * 2);
    for segment in segments {
        ends.push(segment.start());
        ends.push(segment.end());
    }
    let mut clusters: Vec<([f64; 2], usize)> = Vec::new();
    for end in ends {
        match clusters
            .iter_mut()
            .find(|(point, _)| distance(*point, end) <= endpoint_tolerance_mm)
        {
            Some((_, count)) => *count += 1,
            None => clusters.push((end, 1)),
        }
    }
    clusters.iter().filter(|(_, count)| *count > 2).count()
}

fn point_on_segment(point: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    let cross = (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]);
    if cross.abs() > 1e-9 * (1.0 + distance(a, b)) {
        return false;
    }
    let dot = (point[0] - a[0]) * (b[0] - a[0]) + (point[1] - a[1]) * (b[1] - a[1]);
    let square = (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2);
    dot >= -1e-12 && dot <= square + 1e-12
}

fn orientation(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Proper crossing point of two segments, when they cross transversally.
fn strict_segment_crossing(p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], p4: [f64; 2]) -> Option<[f64; 2]> {
    let d1 = orientation(p3, p4, p1);
    let d2 = orientation(p3, p4, p2);
    let d3 = orientation(p1, p2, p3);
    let d4 = orientation(p1, p2, p4);
    // A proper crossing flips the side of the line on both pairs. Collinear overlap is deliberately
    // not reported here: it is a drawing defect the closure check catches, and reporting an overlap
    // as a "crossing point" would invent a coordinate the file does not contain.
    if !(((d1 > 0.0) && (d2 < 0.0)) || ((d1 < 0.0) && (d2 > 0.0))) {
        return None;
    }
    if !(((d3 > 0.0) && (d4 < 0.0)) || ((d3 < 0.0) && (d4 > 0.0))) {
        return None;
    }
    let denominator = (p1[0] - p2[0]) * (p3[1] - p4[1]) - (p1[1] - p2[1]) * (p3[0] - p4[0]);
    if denominator.abs() < 1e-300 {
        return None;
    }
    let a = p1[0] * p2[1] - p1[1] * p2[0];
    let b = p3[0] * p4[1] - p3[1] * p4[0];
    let x = (a * (p3[0] - p4[0]) - (p1[0] - p2[0]) * b) / denominator;
    let y = (a * (p3[1] - p4[1]) - (p1[1] - p2[1]) * b) / denominator;
    Some([x, y])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(width: f64, height: f64) -> Vec<ProfileSegment> {
        let corners = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];
        (0..4)
            .map(|index| ProfileSegment::line(corners[index], corners[(index + 1) % 4]))
            .collect()
    }

    #[test]
    fn rectangle_area_and_perimeter_are_exact() {
        let chained = chain_segments(&rectangle(100.0, 80.0), DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert!(chained.open_chains.is_empty(), "a rectangle must close");
        assert_eq!(chained.loops.len(), 1);
        let composite = assemble_composite(&chained.loops, DEFAULT_CHORD_TOLERANCE_MM);
        assert_eq!(composite.region_count, 1);
        assert_eq!(composite.hole_count, 0);
        assert_eq!(composite.net_area_mm2, 8000.0);
        assert_eq!(composite.perimeter_mm, 360.0);
        assert_eq!(composite.bbox_max, [100.0, 80.0]);
    }

    #[test]
    fn full_circle_area_is_pi_r_squared_to_the_last_bit() {
        let circle = ProfileSegment::arc([10.0, 20.0], 10.0, 0.0, TAU).unwrap();
        let chained = chain_segments(&[circle], DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert_eq!(chained.loops.len(), 1, "a full-turn arc is already closed");
        let composite = assemble_composite(&chained.loops, DEFAULT_CHORD_TOLERANCE_MM);
        assert_eq!(
            composite.net_area_mm2,
            std::f64::consts::PI * 100.0,
            "a full circle's exact area must be 100*PI"
        );
    }

    #[test]
    fn arc_area_uses_the_exact_circular_segment_not_the_chords() {
        // Semicircle: arc (20,0) -> (0,0) over the top, then a line back.
        let arc = ProfileSegment::arc([10.0, 0.0], 10.0, 0.0, std::f64::consts::PI).unwrap();
        let line = ProfileSegment::line([0.0, 0.0], [20.0, 0.0]);
        let chained = chain_segments(&[arc, line], DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert_eq!(chained.loops.len(), 1);
        let composite = assemble_composite(&chained.loops, 1e-2);
        let expected = std::f64::consts::PI * 50.0;
        assert!(
            (composite.net_area_mm2 - expected).abs() < 1e-9,
            "semicircle area {} != {}",
            composite.net_area_mm2,
            expected
        );
        // The tessellated polygon under-estimates the same area; the two must not be confused.
        let polygon = chained.loops[0].polygon(1e-2);
        let mut shoelace = 0.0;
        for index in 0..polygon.len() - 1 {
            let a = polygon[index];
            let b = polygon[index + 1];
            shoelace += a[0] * b[1] - b[0] * a[1];
        }
        let tessellated = (shoelace * 0.5).abs();
        assert!(tessellated < expected, "the chord polygon must under-estimate an arc");
        assert!(tessellated > expected * 0.99);
    }

    #[test]
    fn hole_nesting_subtracts_from_the_region_area() {
        let mut segments = rectangle(100.0, 80.0);
        segments.push(ProfileSegment::arc([50.0, 40.0], 10.0, 0.0, TAU).unwrap());
        let chained = chain_segments(&segments, DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert_eq!(chained.loops.len(), 2);
        let composite = assemble_composite(&chained.loops, DEFAULT_CHORD_TOLERANCE_MM);
        assert_eq!(composite.region_count, 1);
        assert_eq!(composite.hole_count, 1);
        let expected = 8000.0 - std::f64::consts::PI * 100.0;
        assert!((composite.net_area_mm2 - expected).abs() < 1e-9);
        assert_eq!(composite.extrusion_profiles.len(), 1);
        assert_eq!(composite.extrusion_profiles[0].holes.len(), 1);
    }

    #[test]
    fn open_chain_reports_its_gap_instead_of_closing_it() {
        let segments = [
            ProfileSegment::line([0.0, 0.0], [100.0, 0.0]),
            ProfileSegment::line([100.0, 0.0], [100.0, 80.0]),
            ProfileSegment::line([100.0, 80.0], [0.0, 80.0]),
        ];
        let chained = chain_segments(&segments, DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert!(chained.loops.is_empty());
        assert_eq!(chained.open_chains.len(), 1);
        assert!((chained.open_chains[0].gap_mm - 80.0).abs() < 1e-12);
    }

    #[test]
    fn bow_tie_is_reported_as_self_intersecting() {
        let corners = [[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]];
        let segments: Vec<ProfileSegment> = (0..4)
            .map(|index| ProfileSegment::line(corners[index], corners[(index + 1) % 4]))
            .collect();
        let chained = chain_segments(&segments, DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert_eq!(chained.loops.len(), 1, "the bow-tie still closes as a chain");
        let crossing = find_self_intersections(&chained.loops, DEFAULT_CHORD_TOLERANCE_MM);
        assert_eq!(crossing.len(), 1, "exactly one proper crossing");
        assert!((crossing[0].point[0] - 5.0).abs() < 1e-9);
        assert!((crossing[0].point[1] - 5.0).abs() < 1e-9);
    }

    #[test]
    fn reversed_arc_has_the_same_area_and_the_opposite_sign() {
        let arc = ProfileSegment::arc([3.0, 4.0], 5.0, 0.3, 1.9).unwrap();
        let reversed = arc.reversed();
        assert!((arc.signed_area_contribution() + reversed.signed_area_contribution()).abs() < 1e-12);
        assert!((distance(arc.start(), reversed.end())).abs() < 1e-12);
        assert!((distance(arc.end(), reversed.start())).abs() < 1e-12);
    }

    #[test]
    fn arc_bbox_includes_quadrant_extremes() {
        // Quarter arc from 0 to 90 degrees about (5,5) with r = 2: max must reach (7,7).
        let arc = ProfileSegment::arc([5.0, 5.0], 2.0, 0.0, std::f64::consts::FRAC_PI_2).unwrap();
        let (min, max) = arc.bbox();
        assert!((max[0] - 7.0).abs() < 1e-12);
        assert!((max[1] - 7.0).abs() < 1e-12);
        assert!((min[0] - 5.0).abs() < 1e-12);
        assert!((min[1] - 5.0).abs() < 1e-12);
    }

    #[test]
    fn chord_count_under_estimates_a_circle_but_tracks_the_tolerance() {
        let circle = ProfileSegment::arc([0.0, 0.0], 10.0, 0.0, TAU).unwrap();
        let coarse = circle.chord_count(1e-1);
        let fine = circle.chord_count(1e-4);
        assert!(fine > coarse, "a tighter chord tolerance must need more chords");
        // Sagitta of the fine tessellation really is under the tolerance.
        let polygon = {
            let mut out = Vec::new();
            circle.tessellate_into(1e-4, &mut out);
            out
        };
        for index in 0..polygon.len() {
            let a = polygon[index];
            let b = polygon[(index + 1) % polygon.len()];
            let midpoint = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            let sagitta = 10.0 - midpoint[0].hypot(midpoint[1]);
            assert!(
                sagitta <= 1e-4 + 1e-12,
                "sagitta {sagitta} exceeds the requested tolerance"
            );
        }
    }

    #[test]
    fn duplicated_edges_are_counted_once_and_still_form_the_rectangle() {
        // `AETHER-CAD`'s own TOP-view HLR export writes each outline edge twice (top and bottom
        // face of the box project onto the same line); that is one rectangle, not a 4-way junction.
        let mut segments = rectangle(100.0, 80.0);
        segments.extend(rectangle(100.0, 80.0));
        let chained = chain_segments(&segments, DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert_eq!(chained.duplicate_segments, 4);
        assert_eq!(chained.ambiguous_junctions, 0, "duplicates are not a junction");
        assert_eq!(chained.loops.len(), 1);
        let composite = assemble_composite(&chained.loops, DEFAULT_CHORD_TOLERANCE_MM);
        assert_eq!(composite.net_area_mm2, 8000.0);
    }

    #[test]
    fn a_reversed_duplicate_is_still_a_duplicate() {
        let mut segments = rectangle(100.0, 80.0);
        // The same four edges written in the opposite direction (the bottom face of the box is
        // wound the other way relative to the projection).
        segments.extend(rectangle(100.0, 80.0).iter().map(ProfileSegment::reversed));
        let chained = chain_segments(&segments, DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert_eq!(chained.duplicate_segments, 4);
        assert_eq!(chained.loops.len(), 1);
    }

    #[test]
    fn l_junction_is_counted_as_ambiguous() {
        let mut segments = rectangle(100.0, 80.0);
        // A tail hanging off the (100, 0) corner: three segment ends now meet there.
        segments.push(ProfileSegment::line([100.0, 0.0], [140.0, 0.0]));
        let chained = chain_segments(&segments, DEFAULT_ENDPOINT_TOLERANCE_MM);
        assert_eq!(chained.ambiguous_junctions, 1);
    }
}
