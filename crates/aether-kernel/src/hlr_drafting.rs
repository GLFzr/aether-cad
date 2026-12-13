//! Analytical Hidden Line Removal (HLR) and 2D engineering-drawing generation.
//!
//! This module is the drafting layer of the analytic kernel. It has three jobs:
//!
//! 1. **HLR projection** ([`AnalyticalHlrEngine::project_view`]): orthographic / axonometric
//!    projection of a [`BRepSolid`] with quantitative invisibility (QI) and true view-dependent
//!    line styles. Straight topological edges, cylindrical silhouette generators and cylinder
//!    axes are projected; exact curved edges (`Circle` / `Ellipse` / B-spline) are recovered from
//!    the solid's exact B-Rep. Fully visible/hidden closed curves are emitted as native 2D
//!    `CIRCLE` / `ELLIPSE` entities; partially visible or side-on curves fall back to polylines
//!    (chords) — no `ARC` entity is written (see the DXF-subset note on [`AnalyticalHlrEngine`]).
//! 2. **Minimum 2D drawing closure** (M06 / WP-D4): a parametric drawing whose dimensions are
//!    derived from a [`DimensionSeed`] list (the caller maps `@param` declarations and planar
//!    sketch distance constraints into seeds), matched against measurements taken from the 3D
//!    B-Rep ([`AnalyticalHlrEngine::match_dimensions`]), laid out in third-angle projection with a
//!    title block, and written as DXF (with native `DIMENSION` + `TEXT` entities) or SVG.
//! 3. **Section view**: a planar cut producing exact 2D section loops from the triangle mesh, with
//!    ANSI/ISO hatch support in the drawing writers.
//!
//! Everything here is analytic and deterministic: no tessellation of curves is used for output,
//! only for the triangle-mesh section cut (which is exact for a planar cut through a planar/curve
//! tessellation).
use crate::brep::{AnalyticalSurface, BRepEdge, BRepFace, BRepSolid};
use crate::exact_brep::{
    ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, TopoAdvancedFace, TopoEdge, TopoShell, TopoVertex,
};
use crate::persistent_id::{PersistentId, SolidPersistentIds};
use crate::step_parser::StepPart21Parser;
use nalgebra::{Point2, Point3, Vector2, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HlrLineLayer {
    VisibleOutline, // QI == 0, 0.50mm solid
    HiddenDashed,   // QI > 0,  0.25mm dashed
    CenterAxis,     // Cylinder rotation axes, 0.18mm dash-dot
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrthoProjectionView {
    Front, // view dir (0, 1, 0) looking from -Y toward +Y
    Top,   // view dir (0, 0, -1) looking from +Z toward -Z
    Right, // view dir (-1, 0, 0) looking from +X toward -X
    /// Standard isometric axonometric view (camera at (+X, -Y, +Z)); `view_dir` points *into*
    /// the scene like the orthographic variants above.
    Iso,
}

/// Orthonormal camera basis for a parallel projection.
///
/// * `view_dir` points **into** the scene (the camera looks along `+view_dir`, so a point with a
///   larger `depth()` is further from the viewer);
/// * `right` is the screen +u axis;
/// * `up` is the screen +v axis;
/// * `right = cross(view_dir, up)`-consistent right-handed frame (`up = cross(right, view_dir)`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewBasis {
    pub view_dir: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
}

impl Default for ViewBasis {
    fn default() -> Self {
        Self::for_view(OrthoProjectionView::Front)
    }
}

impl ViewBasis {
    pub fn for_view(view: OrthoProjectionView) -> Self {
        let (view_dir, right, up) = match view {
            OrthoProjectionView::Front => ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            OrthoProjectionView::Top => ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            OrthoProjectionView::Right => ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            OrthoProjectionView::Iso => {
                let s3 = 1.0 / 3.0_f64.sqrt();
                let s2 = 1.0 / 2.0_f64.sqrt();
                let s6 = 1.0 / 6.0_f64.sqrt();
                ([-s3, s3, -s3], [s2, s2, 0.0], [-s6, s6, 2.0 * s6])
            }
        };
        Self { view_dir, right, up }
    }

    #[inline]
    pub fn right_v(&self) -> Vector3<f64> {
        Vector3::from(self.right)
    }

    #[inline]
    pub fn up_v(&self) -> Vector3<f64> {
        Vector3::from(self.up)
    }

    #[inline]
    pub fn view_dir_v(&self) -> Vector3<f64> {
        Vector3::from(self.view_dir)
    }

    /// Project a 3D point to the 2D screen plane (view-local millimetres).
    pub fn project(&self, p: Point3<f64>) -> Point2<f64> {
        Point2::new(p.coords.dot(&self.right_v()), p.coords.dot(&self.up_v()))
    }

    /// Depth along the view direction; larger means further from the viewer.
    pub fn depth(&self, p: Point3<f64>) -> f64 {
        p.coords.dot(&self.view_dir_v())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HlrSegment2D {
    pub p1: Point2<f64>,
    pub p2: Point2<f64>,
    pub layer: HlrLineLayer,
    pub quantitative_invisibility: usize,
}

/// A *native* 2D curve recovered from an exact B-Rep edge.
///
/// The straight-line `segments` of a projection intentionally keep their historical shape; curved
/// geometry is carried here so a DXF/SVG writer can emit real `CIRCLE` / `ELLIPSE` entities
/// instead of a chain of chords (no `ARC` entity is produced; partially visible/side-on curves
/// fall back to polylines) (register A11: "曲面边丢失 / 圆边起点=终点被丢弃").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HlrCurve2D {
    /// Full circle in view coordinates.
    Circle {
        center: Point2<f64>,
        radius: f64,
        layer: HlrLineLayer,
    },
    /// Full ellipse in view coordinates (semi axes + rotation of the major axis, radians CCW).
    Ellipse {
        center: Point2<f64>,
        semi_major: f64,
        semi_minor: f64,
        rotation_rad: f64,
        layer: HlrLineLayer,
    },
    /// Sampled fallback for open/partially visible exact edges and B-spline edges.
    Polyline {
        points: Vec<Point2<f64>>,
        layer: HlrLineLayer,
    },
    /// **Exact** arc of a conic in view coordinates: the orthographic projection of a 3D circle or
    /// ellipse is an ellipse, and its parameter range survives the projection, so an open curved
    /// edge is emitted as a true elliptical-arc segment instead of a chain of chords (WP-18.2).
    ///
    /// The arc is the set `center + R(rotation) · (semi_major·cos φ, semi_minor·sin φ)` for `φ`
    /// running from [`Self::Arc::start_angle_rad`] to [`Self::Arc::end_angle_rad`] in the direction
    /// [`Self::Arc::ccw`] (increasing φ). Writers turn it into an SVG `A` command or a DXF
    /// `ELLIPSE` with a real parameter range.
    Arc {
        center: Point2<f64>,
        semi_major: f64,
        semi_minor: f64,
        /// Rotation of the major axis, radians CCW.
        rotation_rad: f64,
        start_angle_rad: f64,
        end_angle_rad: f64,
        /// `true` when the arc runs towards increasing `φ`.
        ccw: bool,
        layer: HlrLineLayer,
    },
    /// **Exact** B-spline in view coordinates (WP-21.1).
    ///
    /// An orthographic projection is an affine map, and a (rational) B-spline is invariant under
    /// affine maps: the projection of the curve is the *same* spline with its poles projected and
    /// its weights unchanged. An exact B-spline edge is therefore carried here with the model's own
    /// degree, knot vector, weights and projected poles, and the DXF writer emits a native
    /// `SPLINE` entity — no chord approximation is involved.
    ///
    /// A spline edge whose visibility is mixed (partly visible, partly hidden) is **not** carried
    /// here: one `SPLINE` entity carries one line style, so a mixed run keeps the per-run
    /// `Polyline` output instead of pretending the whole curve has one style.
    Spline {
        /// Polynomial degree of the model edge (DXF allows 1..=10).
        degree: usize,
        /// One pole per model control point, projected into view coordinates.
        poles: Vec<Point2<f64>>,
        /// Flattened knot vector (`poles.len() + degree + 1` values).
        knots: Vec<f64>,
        /// One weight per pole; all `1.0` for a non-rational B-spline.
        weights: Vec<f64>,
        layer: HlrLineLayer,
    },
}

impl HlrCurve2D {
    pub fn layer(&self) -> HlrLineLayer {
        match self {
            Self::Circle { layer, .. }
            | Self::Ellipse { layer, .. }
            | Self::Polyline { layer, .. }
            | Self::Arc { layer, .. }
            | Self::Spline { layer, .. } => *layer,
        }
    }

    fn set_layer(&mut self, new_layer: HlrLineLayer) {
        match self {
            Self::Circle { layer, .. }
            | Self::Ellipse { layer, .. }
            | Self::Polyline { layer, .. }
            | Self::Arc { layer, .. }
            | Self::Spline { layer, .. } => {
                *layer = new_layer;
            }
        }
    }

    /// The point of an [`Self::Arc`] at parameter `phi` (ellipse frame, before rotation).
    pub fn arc_point_at(
        center: Point2<f64>,
        semi_major: f64,
        semi_minor: f64,
        rotation_rad: f64,
        phi: f64,
    ) -> Point2<f64> {
        let (s, c) = phi.sin_cos();
        let local = Vector2::new(semi_major * c, semi_minor * s);
        let (sr, cr) = rotation_rad.sin_cos();
        center + Vector2::new(local.x * cr - local.y * sr, local.x * sr + local.y * cr)
    }

    /// The arc's end points and the signed sweep it spans, in view coordinates.
    fn arc_span(&self) -> Option<(Point2<f64>, Point2<f64>, f64)> {
        let Self::Arc {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            start_angle_rad,
            end_angle_rad,
            ccw,
            ..
        } = self
        else {
            return None;
        };
        let start = Self::arc_point_at(*center, *semi_major, *semi_minor, *rotation_rad, *start_angle_rad);
        let end = Self::arc_point_at(*center, *semi_major, *semi_minor, *rotation_rad, *end_angle_rad);
        let mut sweep = *end_angle_rad - *start_angle_rad;
        if *ccw && sweep < 0.0 {
            sweep += std::f64::consts::TAU;
        } else if !*ccw && sweep > 0.0 {
            sweep -= std::f64::consts::TAU;
        }
        Some((start, end, sweep))
    }

    fn points_for_bbox(&self) -> Vec<Point2<f64>> {
        match self {
            Self::Circle { center, radius, .. } => vec![
                Point2::new(center.x - radius, center.y - radius),
                Point2::new(center.x + radius, center.y + radius),
            ],
            Self::Ellipse {
                center,
                semi_major,
                semi_minor,
                rotation_rad,
                ..
            } => {
                let (s, c) = rotation_rad.sin_cos();
                let ex = (semi_major * c * c + semi_minor * s * s).sqrt();
                let ey = (semi_major * s * s + semi_minor * c * c).sqrt();
                vec![
                    Point2::new(center.x - ex, center.y - ey),
                    Point2::new(center.x + ex, center.y + ey),
                ]
            }
            Self::Polyline { points, .. } => points.clone(),
            Self::Arc {
                center,
                semi_major,
                semi_minor,
                rotation_rad,
                start_angle_rad,
                end_angle_rad,
                ccw,
                ..
            } => {
                // A 32-sample outline of the arc: the bbox is a layout input, and every sample is an
                // exact point of the conic, so the outline is exact to the sampling density.
                let sweep = {
                    let mut d = *end_angle_rad - *start_angle_rad;
                    if *ccw && d < 0.0 {
                        d += std::f64::consts::TAU;
                    } else if !*ccw && d > 0.0 {
                        d -= std::f64::consts::TAU;
                    }
                    d
                };
                (0..=32)
                    .map(|i| {
                        Self::arc_point_at(
                            *center,
                            *semi_major,
                            *semi_minor,
                            *rotation_rad,
                            *start_angle_rad + sweep * (i as f64) / 32.0,
                        )
                    })
                    .collect()
            }
            Self::Spline {
                degree,
                poles,
                knots,
                weights,
                ..
            } => {
                // 33 points evaluated on the **exact** spline (de Boor), not on its control polygon:
                // the control hull over-estimates the bounding box of a convex-hull-tight curve.
                let (first, last) = match (knots.first(), knots.last()) {
                    (Some(first), Some(last)) if last > first => (*first, *last),
                    _ => return poles.clone(),
                };
                (0..=32)
                    .filter_map(|i| {
                        let t = first + (last - first) * (i as f64) / 32.0;
                        spline_point_at(*degree, poles, knots, weights, t)
                    })
                    .collect()
            }
        }
    }
}

/// Evaluate a (possibly rational) B-spline at parameter `t` with the de Boor algorithm.
///
/// Returns `None` for a malformed triple (control points / knots / weights of inconsistent length)
/// or a parameter outside the knot domain, so a caller never draws a fabricated point. Every index
/// is obtained through `checked_*` / `get`: the triple comes from a STEP file, so a malformed knot
/// vector must degrade to "no point", never to a panic.
fn spline_point_at(
    degree: usize,
    poles: &[Point2<f64>],
    knots: &[f64],
    weights: &[f64],
    t: f64,
) -> Option<Point2<f64>> {
    let count = poles.len();
    if degree == 0 || count < degree + 1 || knots.len() != count + degree + 1 || weights.len() != count {
        return None;
    }
    let first = *knots.get(degree)?;
    let last = *knots.get(count)?;
    if !t.is_finite() || !first.is_finite() || !last.is_finite() || last <= first {
        return None;
    }
    let t = t.clamp(first, last);
    // Knot span index by bisection (`knots[degree] <= t <= knots[count]`).
    let mut lo = degree;
    let mut hi = count;
    while hi.checked_sub(lo)? > 1 {
        let mid = (lo + hi) / 2;
        match knots.get(mid) {
            Some(knot) if t < *knot => hi = mid,
            Some(_) => lo = mid,
            None => return None,
        }
    }
    let span = lo.clamp(degree, count.checked_sub(1)?);
    // Homogeneous de Boor: (w.x, w.y, w).
    let mut d: Vec<[f64; 3]> = Vec::with_capacity(degree + 1);
    for j in 0..=degree {
        let index = span.checked_add(j)?.checked_sub(degree)?;
        let pole = poles.get(index)?;
        let w = *weights.get(index)?;
        d.push([pole.x * w, pole.y * w, w]);
    }
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let index = span.checked_add(j)?.checked_sub(degree)?;
            let left = *knots.get(index)?;
            let right = *knots.get(index.checked_add(degree)?.checked_add(1)?.checked_sub(r)?)?;
            let denominator = right - left;
            let alpha = if denominator.abs() > 1e-300 {
                (t - left) / denominator
            } else {
                0.0
            };
            let (previous, current) = (d[j - 1], d[j]);
            d[j] = [
                (1.0 - alpha) * previous[0] + alpha * current[0],
                (1.0 - alpha) * previous[1] + alpha * current[1],
                (1.0 - alpha) * previous[2] + alpha * current[2],
            ];
        }
    }
    let w = d[degree][2];
    if !w.is_finite() || w.abs() < 1e-300 {
        return None;
    }
    let point = Point2::new(d[degree][0] / w, d[degree][1] / w);
    point.coords.iter().all(|c| c.is_finite()).then_some(point)
}

/// Boehm's **single-knot insertion** into a non-periodic B-spline, as a total function.
///
/// The span index `i` is the last index with `knots[i] <= value`, so `value` lies in
/// `[knots[i], knots[i + 1])`; a legal insertion span needs `degree <= i < poles.len()`, and the
/// affected poles are `i - degree + 1 ..= i` (with `s` the value's current multiplicity, the pure
/// copies run up to `i - s`):
///
/// ```text
/// Q[j] = P[j]                       for j = 0 ..= i - degree
/// Q[j] = a_j P[j] + (1 - a_j) P[j-1] for j = i - degree + 1 ..= i - s,  a_j = (u - U[j]) / (U[j+p] - U[j])
/// Q[j] = P[j - 1]                    for j = i - s + 1 ..= n + 1
/// ```
///
/// Every index is derived with `checked_sub` / `get` (the loop condition is `j + degree <= i`, not
/// `j <= i - degree`, so no subtraction can underflow) and every precondition is reported. The knot
/// vector arrives from a STEP file, so a bad one must become an error — the previous revision
/// indexed `poles[j]` with `j == poles.len()` and aborted the process.
fn insert_knot_once(
    poles: &[Point2<f64>],
    knots: &[f64],
    degree: usize,
    value: f64,
) -> Result<Vec<Point2<f64>>, String> {
    let count = poles.len();
    let expected_knots = count + degree + 1;
    if knots.len() != expected_knots {
        return Err(format!(
            "knot insertion: a degree-{degree} spline with {count} control points needs {expected_knots} knots, got {}",
            knots.len()
        ));
    }
    if degree == 0 {
        return Err("knot insertion: degree 0 has no interior knot to insert".to_string());
    }
    if !value.is_finite() {
        return Err("knot insertion: the knot value is not finite".to_string());
    }
    let span = knots
        .iter()
        .rposition(|knot| *knot <= value)
        .ok_or_else(|| format!("knot insertion: no knot of the vector is <= {value}"))?;
    if span < degree {
        return Err(format!(
            "knot insertion: {value} falls in knot span {span}, before the first legal span {degree} \
             (the domain starts at knot {})",
            knots.get(degree).copied().unwrap_or(f64::NAN)
        ));
    }
    if span >= count {
        return Err(format!(
            "knot insertion: {value} is not strictly inside the curve domain (span {span}, last pole index {})",
            count.saturating_sub(1)
        ));
    }
    let multiplicity = knots
        .iter()
        .take(span + 1)
        .filter(|knot| (*knot - value).abs() <= 1e-12)
        .count();
    if multiplicity > degree {
        return Err(format!(
            "knot insertion: {value} already has multiplicity {multiplicity} > degree {degree}, \
             which is a discontinuity rather than a knot of a curve"
        ));
    }
    let blend_end = span.saturating_sub(multiplicity);
    let first_blend = span
        .checked_sub(degree)
        .and_then(|value| value.checked_add(1))
        .ok_or_else(|| format!("knot insertion: span {span} is below the degree {degree}"))?;
    let missing = |index: usize| format!("knot insertion: control point {index} of {count} is missing");
    let mut out: Vec<Point2<f64>> = Vec::with_capacity(count + 1);
    for j in 0..=count {
        let knot_overflows = j.checked_add(degree).is_none();
        if knot_overflows {
            return Err(format!(
                "knot insertion: pole index {j} overflows when shifted by the degree"
            ));
        }
        if j + degree <= span {
            // j <= i - degree: untouched.
            out.push(*poles.get(j).ok_or_else(|| missing(j))?);
        } else if j >= first_blend && j <= blend_end {
            // i - degree + 1 <= j <= i - s: blended.
            let previous_index = j
                .checked_sub(1)
                .ok_or_else(|| "knot insertion: the blended range would start at control point 0".to_string())?;
            let previous = *poles.get(previous_index).ok_or_else(|| missing(previous_index))?;
            let current = *poles.get(j).ok_or_else(|| missing(j))?;
            let u_left = *knots
                .get(j)
                .ok_or_else(|| format!("knot insertion: knot {j} is missing"))?;
            let u_right = *knots
                .get(j + degree)
                .ok_or_else(|| format!("knot insertion: knot {} is missing", j + degree))?;
            let denominator = u_right - u_left;
            let alpha = if denominator.abs() > 1e-300 {
                (value - u_left) / denominator
            } else {
                0.0
            };
            out.push(Point2::from(previous.coords * (1.0 - alpha) + current.coords * alpha));
        } else {
            // j >= i - s + 1: shifted by one.
            let shifted = j
                .checked_sub(1)
                .ok_or_else(|| format!("knot insertion: control point {j} cannot be shifted"))?;
            out.push(*poles.get(shifted).ok_or_else(|| missing(shifted))?);
        }
    }
    if out.len() != count + 1 {
        return Err(format!(
            "knot insertion: expected {} control points after the insertion, produced {}",
            count + 1,
            out.len()
        ));
    }
    Ok(out)
}

/// The exact Bézier decomposition of a **non-rational** B-spline of degree 1..=3.
///
/// SVG 1.1 has no spline primitive, so the exact representation of a B-spline there is a chain of
/// Bézier segments. Getting them is Boehm knot insertion: every interior knot is raised to
/// multiplicity `degree + 1`, which splits the curve into independent clamped Bézier pieces, and
/// the poles then fall into consecutive blocks of `degree + 1` — each block is the Bézier control
/// polygon of one piece.
///
/// Every rejection names its reason. The input arrives from a STEP file, so a malformed knot vector
/// is an error to report, never a panic: the previous revision read `knots[count] == end` (the end
/// knot of a plain Bézier) as an *interior* knot, tried to insert it, and indexed past the last
/// pole — `index out of bounds: the len is 3 but the index is 3` on a degree-2 Bézier, which is the
/// Wave 3 gate panic.
pub fn spline_bezier_segments(
    degree: usize,
    poles: &[Point2<f64>],
    knots: &[f64],
    weights: &[f64],
) -> Result<Vec<Vec<Point2<f64>>>, String> {
    let count = poles.len();
    if degree == 0 {
        return Err("spline_to_bezier: degree 0 is a piecewise constant, not a curve".to_string());
    }
    if degree > 3 {
        return Err(format!(
            "spline_to_bezier: degree {degree} has no exact SVG quadratic/cubic representation (max 3)"
        ));
    }
    if count < degree + 1 {
        return Err(format!(
            "spline_to_bezier: {count} control points cannot carry degree {degree} (needs at least {})",
            degree + 1
        ));
    }
    let expected_knots = count + degree + 1;
    if knots.len() != expected_knots {
        return Err(format!(
            "spline_to_bezier: a degree-{degree} B-spline with {count} control points needs \
             {expected_knots} knots, got {}",
            knots.len()
        ));
    }
    if weights.len() != count {
        return Err(format!(
            "spline_to_bezier: {count} control points need {count} weights, got {}",
            weights.len()
        ));
    }
    if weights.iter().any(|weight| (weight - 1.0).abs() > 1e-12) {
        return Err("spline_to_bezier: rational weights have no exact SVG quadratic/cubic form".to_string());
    }
    if knots.iter().any(|knot| !knot.is_finite()) {
        return Err("spline_to_bezier: the knot vector carries a non-finite value".to_string());
    }
    if knots.windows(2).any(|pair| pair[1] < pair[0]) {
        return Err("spline_to_bezier: the knot vector is not sorted".to_string());
    }
    let start = *knots
        .get(degree)
        .ok_or_else(|| "spline_to_bezier: the knot vector is shorter than the degree".to_string())?;
    let end = *knots
        .get(count)
        .ok_or_else(|| "spline_to_bezier: the knot vector is shorter than the control points".to_string())?;
    if end <= start {
        return Err(format!(
            "spline_to_bezier: the knot domain {start}..{end} is empty or reversed"
        ));
    }
    if knots.iter().take(degree + 1).any(|knot| (*knot - start).abs() > 1e-12) {
        return Err(format!(
            "spline_to_bezier: the curve is not clamped at its start (the first {} knots are not all {start})",
            degree + 1
        ));
    }
    if knots.iter().skip(count).any(|knot| (*knot - end).abs() > 1e-12) {
        return Err(format!(
            "spline_to_bezier: the curve is not clamped at its end (the last {} knots are not all {end})",
            degree + 1
        ));
    }
    // The interior knot values **strictly inside** the domain, with their multiplicities. The end
    // value is not interior even when it repeats before `knots[count]`.
    let mut interior: Vec<(f64, usize)> = Vec::new();
    for knot in knots.iter().take(count).skip(degree + 1) {
        if (*knot - end).abs() <= 1e-12 || (*knot - start).abs() <= 1e-12 {
            continue;
        }
        match interior.last_mut() {
            Some((value, multiplicity)) if (*value - *knot).abs() < 1e-12 => *multiplicity += 1,
            _ => interior.push((*knot, 1)),
        }
    }
    if let Some((value, multiplicity)) = interior.iter().find(|(_, m)| *m > degree + 1) {
        return Err(format!(
            "spline_to_bezier: the interior knot {value} has multiplicity {multiplicity}, above the \
             degree + 1 = {} a clamped piece allows",
            degree + 1
        ));
    }
    let mut poles: Vec<Point2<f64>> = poles.to_vec();
    let mut knots: Vec<f64> = knots.to_vec();
    for (value, multiplicity) in interior {
        // Raise the multiplicity to degree + 1 so the pieces become independent clamped Béziers.
        for _ in multiplicity..=degree {
            let inserted = insert_knot_once(&poles, &knots, degree, value)?;
            let position = knots
                .iter()
                .position(|knot| *knot - value > 1e-12)
                .ok_or_else(|| format!("spline_to_bezier: no knot lies above {value} after inserting it"))?;
            knots.insert(position, value);
            poles = inserted;
        }
    }
    let block = degree + 1;
    if !poles.len().is_multiple_of(block) {
        return Err(format!(
            "spline_to_bezier: {} control points do not split into blocks of {block}",
            poles.len()
        ));
    }
    if knots.len() != poles.len() + degree + 1 {
        return Err(format!(
            "spline_to_bezier: the decomposed spline has {} control points but {} knots",
            poles.len(),
            knots.len()
        ));
    }
    Ok(poles.chunks(block).map(|chunk| chunk.to_vec()).collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HlrViewProjection {
    pub view: OrthoProjectionView,
    pub segments: Vec<HlrSegment2D>,
    #[serde(default)]
    pub curves: Vec<HlrCurve2D>,
    pub bbox_min: Point2<f64>,
    pub bbox_max: Point2<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HlrPlacedView {
    pub view: OrthoProjectionView,
    pub label: String,
    pub basis: ViewBasis,
    /// Sheet position of the view's local (bbox_min) corner.
    pub origin: Point2<f64>,
    pub scale: f64,
    /// View-local bounds (unscaled millimetres).
    pub bbox_min: Point2<f64>,
    pub bbox_max: Point2<f64>,
    pub segments: Vec<HlrSegment2D>,
    pub curves: Vec<HlrCurve2D>,
}

impl HlrPlacedView {
    /// Map a view-local 2D point to sheet millimetres for this placement.
    pub fn to_sheet(&self, q: Point2<f64>) -> Point2<f64> {
        Point2::new(
            self.origin.x + (q.x - self.bbox_min.x) * self.scale,
            self.origin.y + (q.y - self.bbox_min.y) * self.scale,
        )
    }

    /// Project a 3D point into this placed view's sheet coordinates.
    pub fn project_to_sheet(&self, p: [f64; 3]) -> Point2<f64> {
        self.to_sheet(self.basis.project(Point3::from(p)))
    }

    fn sheet_bbox(&self) -> (Point2<f64>, Point2<f64>) {
        (self.to_sheet(self.bbox_min), self.to_sheet(self.bbox_max))
    }

    pub fn sheet_width(&self) -> f64 {
        (self.bbox_max.x - self.bbox_min.x) * self.scale
    }

    pub fn sheet_height(&self) -> f64 {
        (self.bbox_max.y - self.bbox_min.y) * self.scale
    }
}

/// A laid-out three-view (front / right / top) drawing plus the isometric view.
///
/// The views share one scale and are placed in third-angle projection: `Front` and `Top` share the
/// X coordinate, `Front` and `Right` share the Z coordinate. This is the fix for register A11's
/// "三视图固定偏移/非投影对正" (the historical writer translated each view by a hard-coded sheet
/// offset while scaling each view independently, so nothing lined up).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreeViewLayout {
    pub scale: f64,
    pub scale_denominator: u32,
    pub width_mm: f64,
    pub height_mm: f64,
    pub views: Vec<HlrPlacedView>,
    /// Sheet position reserved for the section view (third-angle: upper row, right of `TOP VIEW`).
    #[serde(default)]
    pub section_origin: Option<Point2<f64>>,
}

impl ThreeViewLayout {
    pub fn view(&self, kind: OrthoProjectionView) -> Option<&HlrPlacedView> {
        self.views.iter().find(|v| v.view == kind)
    }
}

/// Analytical Hidden Line Removal (HLR) engine with Silhouette Extraction & Quantitative Invisibility (QI).
///
/// # DXF output subset
///
/// The drawing writers emit a **DXF R2000 (AC1015) subset**: `HEADER` / `TABLES`
/// (`LTYPE` / `LAYER` / `STYLE` / `DIMSTYLE` / `APPID`) / `BLOCKS` / `ENTITIES` / `EOF`, with
/// `LINE`, `CIRCLE`, `ELLIPSE`, `TEXT`, `DIMENSION` and anonymous dimension blocks. The writer
/// intentionally does **not** emit entity handles (group `5`), owner references (group `330`) or
/// subclass markers (group `100`), and it writes no `ARC` entity (partially visible / side-on
/// curves become `Polyline` chords). `DIMENSION` definition points follow this fixed convention:
/// linear (`70 = 0`) uses `10` = dimension-line point and `13` / `14` = the two extension-line
/// origins; diameter (`70 = 3`) uses `10` = a point on the circle and `15` = the centre; radius
/// (`70 = 4`) uses `10` = a point on the circle, `15` = the centre and `40` = leader length.
/// `42` carries the exact measurement and `1001/AETHER` XDATA carries the source label + value.
pub struct AnalyticalHlrEngine;

/// Standard A3 landscape sheet used by the drawing writers.
pub const A3_WIDTH_MM: f64 = 420.0;
pub const A3_HEIGHT_MM: f64 = 297.0;
pub const SHEET_MARGIN_MM: f64 = 10.0;
pub const TITLE_BLOCK_WIDTH_MM: f64 = 180.0;
pub const TITLE_BLOCK_HEIGHT_MM: f64 = 40.0;
/// The drawing area starts above the title block strip.
pub const DRAWING_AREA_BOTTOM_MM: f64 = SHEET_MARGIN_MM + TITLE_BLOCK_HEIGHT_MM + 5.0;

// ---------------------------------------------------------------------------
// WP-21.2 · sheet formats: A0–A4 × GB / ISO / ANSI frames and title blocks
// ---------------------------------------------------------------------------

/// ISO 216 / GB/T 148 trimmed sheet size.
///
/// A0–A3 are used **landscape** (the historical drawing writer was A3 landscape); A4 is portrait,
/// because ISO 5457 and GB/T 14689 both require A4 to be used portrait only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SheetSize {
    A0,
    A1,
    A2,
    A3,
    A4,
}

impl SheetSize {
    /// Every size this writer supports, smallest first.
    pub const ALL: [SheetSize; 5] = [
        SheetSize::A4,
        SheetSize::A3,
        SheetSize::A2,
        SheetSize::A1,
        SheetSize::A0,
    ];

    /// Trimmed sheet size in millimetres, `(width, height)`.
    pub fn sheet_mm(self) -> (f64, f64) {
        match self {
            SheetSize::A0 => (1189.0, 841.0),
            SheetSize::A1 => (841.0, 594.0),
            SheetSize::A2 => (594.0, 420.0),
            SheetSize::A3 => (A3_WIDTH_MM, A3_HEIGHT_MM),
            SheetSize::A4 => (210.0, 297.0),
        }
    }

    /// Short label used in the title block (`A3`).
    pub fn label(self) -> &'static str {
        match self {
            SheetSize::A0 => "A0",
            SheetSize::A1 => "A1",
            SheetSize::A2 => "A2",
            SheetSize::A3 => "A3",
            SheetSize::A4 => "A4",
        }
    }
}

/// The drafting standard a sheet is drawn to.
///
/// Only the **frame geometry and the title-block header** differ between the three: margin widths,
/// title-block width and the standard identifier printed in the block. The cell subdivision of the
/// title block is the same simplified 4 × 2 grid for every standard (documented limitation: this is
/// *not* a certified GB/T 10609.1 or ASME Y14.1 form, see REPORT §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SheetStandard {
    /// GB/T 14689 (frame) + GB/T 10609.1 (title block convention).
    Gb,
    /// ISO 5457 (frame) + ISO 7200 (title block convention).
    Iso,
    /// ASME Y14.1 (frame + title block convention), inch-based margins.
    Ansi,
}

impl SheetStandard {
    /// Every standard this writer supports.
    pub const ALL: [SheetStandard; 3] = [SheetStandard::Gb, SheetStandard::Iso, SheetStandard::Ansi];

    /// Standard identifier printed in the title block.
    pub fn id(self) -> &'static str {
        match self {
            SheetStandard::Gb => "GB/T 14689",
            SheetStandard::Iso => "ISO 5457",
            SheetStandard::Ansi => "ASME Y14.1",
        }
    }
}

/// One sheet: size + standard. `Default` is the A3 / GB sheet every drawing in this module printed
/// before WP-21.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetFormat {
    pub size: SheetSize,
    pub standard: SheetStandard,
}

impl Default for SheetFormat {
    fn default() -> Self {
        Self {
            size: SheetSize::A3,
            standard: SheetStandard::Gb,
        }
    }
}

impl SheetFormat {
    pub fn new(size: SheetSize, standard: SheetStandard) -> Self {
        Self { size, standard }
    }

    pub fn width_mm(self) -> f64 {
        self.size.sheet_mm().0
    }

    pub fn height_mm(self) -> f64 {
        self.size.sheet_mm().1
    }

    /// `(left, right, bottom, top)` margins in millimetres.
    ///
    /// * GB/T 14689 / ISO 5457: 20 mm filing margin on the left (25 mm for A0 / A1), 10 mm on the
    ///   other three edges.
    /// * ASME Y14.1: 0.75 in (19.05 mm) on the left, 0.5 in (12.7 mm) on the other three edges.
    pub fn margins_mm(self) -> (f64, f64, f64, f64) {
        match self.standard {
            SheetStandard::Gb | SheetStandard::Iso => {
                let left = match self.size {
                    SheetSize::A0 | SheetSize::A1 => 25.0,
                    _ => 20.0,
                };
                (left, 10.0, 10.0, 10.0)
            }
            SheetStandard::Ansi => (19.05, 12.7, 12.7, 12.7),
        }
    }

    /// Width of the title block. GB/T 10609.1 and ISO 7200 both use 180 mm; ASME Y14.1's block is
    /// 7 in wide (177.8 mm).
    pub fn title_block_width_mm(self) -> f64 {
        match self.standard {
            SheetStandard::Gb | SheetStandard::Iso => TITLE_BLOCK_WIDTH_MM,
            SheetStandard::Ansi => 177.8,
        }
    }

    /// Height of the (simplified, 4-row) title block in millimetres.
    pub fn title_block_height_mm(self) -> f64 {
        TITLE_BLOCK_HEIGHT_MM
    }

    /// Inner frame rectangle in sheet millimetres: `(bottom-left, top-right)`.
    pub fn frame_rect(self) -> (Point2<f64>, Point2<f64>) {
        let (left, right, bottom, top) = self.margins_mm();
        (
            Point2::new(left, bottom),
            Point2::new(self.width_mm() - right, self.height_mm() - top),
        )
    }

    /// Title-block rectangle in sheet millimetres: `(bottom-left, top-right)`.
    pub fn title_block_rect(self) -> (Point2<f64>, Point2<f64>) {
        let (_, frame_max) = self.frame_rect();
        let (_, _, bottom, _) = self.margins_mm();
        let x0 = frame_max.x - self.title_block_width_mm();
        let y0 = bottom;
        (
            Point2::new(x0, y0),
            Point2::new(frame_max.x, y0 + self.title_block_height_mm()),
        )
    }

    /// The y coordinate the drawing area starts at (above the title-block strip).
    pub fn drawing_area_bottom_mm(self) -> f64 {
        let (_, _, bottom, _) = self.margins_mm();
        bottom + self.title_block_height_mm() + 5.0
    }

    /// Where the drawing area may start on the left (frame + a small clearance).
    pub fn drawing_area_left_mm(self) -> f64 {
        let (left, ..) = self.margins_mm();
        left + 5.0
    }
}

// ---------------------------------------------------------------------------
// WP-21.2 · GD&T / surface-texture / weld / ISO 286 symbol library
// ---------------------------------------------------------------------------
//
// The library is the single source of truth for *what a symbol means*; the writers below only place
// its geometry. Every constructor validates and every unsupported code/value is an `Err` that names
// itself — a drawing never carries an approximate symbol standing in for one the writer cannot draw
// (see [`AnnotationContent::render`]).

/// The fourteen geometric characteristics of ISO 1101 / ASME Y14.5 / GB/T 1182.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeometricCharacteristic {
    Straightness,
    Flatness,
    Circularity,
    Cylindricity,
    ProfileOfLine,
    ProfileOfSurface,
    Angularity,
    Perpendicularity,
    Parallelism,
    Position,
    Concentricity,
    Symmetry,
    CircularRunout,
    TotalRunout,
}

impl GeometricCharacteristic {
    pub const ALL: [GeometricCharacteristic; 14] = [
        GeometricCharacteristic::Straightness,
        GeometricCharacteristic::Flatness,
        GeometricCharacteristic::Circularity,
        GeometricCharacteristic::Cylindricity,
        GeometricCharacteristic::ProfileOfLine,
        GeometricCharacteristic::ProfileOfSurface,
        GeometricCharacteristic::Angularity,
        GeometricCharacteristic::Perpendicularity,
        GeometricCharacteristic::Parallelism,
        GeometricCharacteristic::Position,
        GeometricCharacteristic::Concentricity,
        GeometricCharacteristic::Symmetry,
        GeometricCharacteristic::CircularRunout,
        GeometricCharacteristic::TotalRunout,
    ];

    /// ASCII identifier written into the DXF channel (which cannot carry the ISO glyph).
    pub fn iso_code(self) -> &'static str {
        match self {
            GeometricCharacteristic::Straightness => "STR",
            GeometricCharacteristic::Flatness => "FLT",
            GeometricCharacteristic::Circularity => "CIR",
            GeometricCharacteristic::Cylindricity => "CYL",
            GeometricCharacteristic::ProfileOfLine => "PRF-L",
            GeometricCharacteristic::ProfileOfSurface => "PRF-S",
            GeometricCharacteristic::Angularity => "ANG",
            GeometricCharacteristic::Perpendicularity => "PER",
            GeometricCharacteristic::Parallelism => "PAR",
            GeometricCharacteristic::Position => "POS",
            GeometricCharacteristic::Concentricity => "CON",
            GeometricCharacteristic::Symmetry => "SYM",
            GeometricCharacteristic::CircularRunout => "RUN-C",
            GeometricCharacteristic::TotalRunout => "RUN-T",
        }
    }

    /// ISO 1101 symbol glyph, written into the SVG channel.
    pub fn glyph(self) -> &'static str {
        match self {
            GeometricCharacteristic::Straightness => "\u{2500}",
            GeometricCharacteristic::Flatness => "\u{23e5}",
            GeometricCharacteristic::Circularity => "\u{25cb}",
            GeometricCharacteristic::Cylindricity => "\u{232d}",
            GeometricCharacteristic::ProfileOfLine => "\u{2312}",
            GeometricCharacteristic::ProfileOfSurface => "\u{2313}",
            GeometricCharacteristic::Angularity => "\u{2220}",
            GeometricCharacteristic::Perpendicularity => "\u{27c2}",
            GeometricCharacteristic::Parallelism => "\u{2225}",
            GeometricCharacteristic::Position => "\u{2316}",
            GeometricCharacteristic::Concentricity => "\u{25ce}",
            GeometricCharacteristic::Symmetry => "\u{232f}",
            GeometricCharacteristic::CircularRunout => "\u{2197}",
            GeometricCharacteristic::TotalRunout => "\u{2197}\u{2197}",
        }
    }

    /// Which tolerance class this characteristic belongs to. Form tolerances take no datum; the
    /// orientation / location / runout classes do (ISO 1101 §7).
    pub fn datum_requirement(self) -> DatumRequirement {
        match self {
            GeometricCharacteristic::Straightness
            | GeometricCharacteristic::Flatness
            | GeometricCharacteristic::Circularity
            | GeometricCharacteristic::Cylindricity => DatumRequirement::Forbidden,
            GeometricCharacteristic::ProfileOfLine | GeometricCharacteristic::ProfileOfSurface => {
                DatumRequirement::Optional
            }
            GeometricCharacteristic::Angularity
            | GeometricCharacteristic::Perpendicularity
            | GeometricCharacteristic::Parallelism
            | GeometricCharacteristic::Position
            | GeometricCharacteristic::Concentricity
            | GeometricCharacteristic::Symmetry
            | GeometricCharacteristic::CircularRunout
            | GeometricCharacteristic::TotalRunout => DatumRequirement::Required,
        }
    }

    /// Parse the ASCII identifier written by [`Self::iso_code`] (`FLT`) or the English name
    /// (`FLATNESS` / `flatness`). Anything else is an `Err` naming the unknown code.
    pub fn from_code(text: &str) -> Result<Self, String> {
        let upper = text.trim().to_ascii_uppercase();
        for characteristic in Self::ALL {
            if characteristic.iso_code().eq_ignore_ascii_case(&upper) {
                return Ok(characteristic);
            }
        }
        let name = match upper.as_str() {
            "STRAIGHTNESS" => Some(GeometricCharacteristic::Straightness),
            "FLATNESS" => Some(GeometricCharacteristic::Flatness),
            "CIRCULARITY" | "ROUNDNESS" => Some(GeometricCharacteristic::Circularity),
            "CYLINDRICITY" => Some(GeometricCharacteristic::Cylindricity),
            "PROFILE_OF_LINE" | "PROFILEOFLINE" => Some(GeometricCharacteristic::ProfileOfLine),
            "PROFILE_OF_SURFACE" | "PROFILEOFSURFACE" => Some(GeometricCharacteristic::ProfileOfSurface),
            "ANGULARITY" => Some(GeometricCharacteristic::Angularity),
            "PERPENDICULARITY" => Some(GeometricCharacteristic::Perpendicularity),
            "PARALLELISM" => Some(GeometricCharacteristic::Parallelism),
            "POSITION" | "TRUE_POSITION" => Some(GeometricCharacteristic::Position),
            "CONCENTRICITY" | "COAXIALITY" => Some(GeometricCharacteristic::Concentricity),
            "SYMMETRY" => Some(GeometricCharacteristic::Symmetry),
            "CIRCULAR_RUNOUT" | "CIRCULARRUNOUT" => Some(GeometricCharacteristic::CircularRunout),
            "TOTAL_RUNOUT" | "TOTALRUNOUT" => Some(GeometricCharacteristic::TotalRunout),
            _ => None,
        };
        match name {
            Some(characteristic) => Ok(characteristic),
            None => Err(format!(
                "`{text}` is not a geometric characteristic this writer knows (ISO 1101 codes are \
                 STR/FLT/CIR/CYL/PRF-L/PRF-S/ANG/PER/PAR/POS/CON/SYM/RUN-C/RUN-T); refusing to draw a \
                 symbol that does not exist"
            )),
        }
    }
}

/// Whether a characteristic may / must carry datum references.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DatumRequirement {
    /// A form tolerance: datum references are meaningless.
    Forbidden,
    /// A profile tolerance: datum references are allowed but not required.
    Optional,
    /// An orientation / location / runout tolerance: at least one datum reference is required.
    Required,
}

/// Material condition modifier of a tolerance zone (ISO 1101 / ASME Y14.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialCondition {
    /// Ⓜ maximum material condition.
    Maximum,
    /// Ⓛ least material condition.
    Least,
    /// Ⓢ regardless of feature size (the default, printed when it is stated explicitly).
    Regardless,
}

impl MaterialCondition {
    pub fn glyph(self) -> &'static str {
        match self {
            MaterialCondition::Maximum => "\u{24c2}",
            MaterialCondition::Least => "\u{24c1}",
            MaterialCondition::Regardless => "\u{24c8}",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            MaterialCondition::Maximum => "MMC",
            MaterialCondition::Least => "LMC",
            MaterialCondition::Regardless => "RFS",
        }
    }
}

/// One feature control frame (GD&T callout): `[ symbol | tolerance | datum | datum | datum ]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GdtFeatureControlFrame {
    pub characteristic: GeometricCharacteristic,
    /// Tolerance zone size in millimetres (`> 0`, finite).
    pub tolerance_mm: f64,
    /// Whether the zone is diametral (`⌀` in front of the value).
    pub diameter_zone: bool,
    pub material_condition: Option<MaterialCondition>,
    /// Datum references, in the order they are printed (`["A", "B", "C"]`).
    pub datums: Vec<String>,
}

impl GdtFeatureControlFrame {
    /// Build a frame with a validated zone.
    ///
    /// The datum requirement is **not** checked here: [`Self::with_datums`] attaches the references
    /// afterwards, so a builder chain would fail on its own first step. [`Self::validate`] enforces the
    /// full ISO 1101 rule, and every writer calls it before drawing.
    pub fn new(characteristic: GeometricCharacteristic, tolerance_mm: f64) -> Result<Self, String> {
        let frame = Self {
            characteristic,
            tolerance_mm,
            diameter_zone: false,
            material_condition: None,
            datums: Vec::new(),
        };
        frame.validate_zone()?;
        Ok(frame)
    }

    /// The zone half of [`Self::validate`]: a finite positive length.
    fn validate_zone(&self) -> Result<(), String> {
        if !self.tolerance_mm.is_finite() || self.tolerance_mm <= 0.0 {
            return Err(format!(
                "GD&T frame {:?}: tolerance zone {} must be a finite positive length; a frame with no \
                 zone states nothing",
                self.characteristic, self.tolerance_mm
            ));
        }
        Ok(())
    }

    /// Chainable `⌀` zone marker.
    pub fn with_diameter_zone(mut self, diameter_zone: bool) -> Self {
        self.diameter_zone = diameter_zone;
        self
    }

    /// Chainable material condition.
    pub fn with_material_condition(mut self, condition: MaterialCondition) -> Self {
        self.material_condition = Some(condition);
        self
    }

    /// Chainable datum references (each one or two upper-case letters / digits).
    pub fn with_datums(mut self, datums: &[&str]) -> Result<Self, String> {
        self.datums = datums.iter().map(|d| d.trim().to_ascii_uppercase()).collect();
        self.validate()?;
        Ok(self)
    }

    /// Validate the frame against ISO 1101: a finite positive zone, legal datum labels, and the
    /// characteristic's own datum requirement.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_zone()?;
        for datum in &self.datums {
            let legal = !datum.is_empty() && datum.len() <= 2 && datum.chars().all(|c| c.is_ascii_alphanumeric());
            if !legal || !datum.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                return Err(format!(
                    "GD&T frame {:?}: datum reference `{datum}` is not a legal datum label (one or two \
                     upper-case letters / digits)",
                    self.characteristic
                ));
            }
        }
        match self.characteristic.datum_requirement() {
            DatumRequirement::Forbidden if !self.datums.is_empty() => Err(format!(
                "GD&T frame {:?} is a form tolerance: it takes no datum reference, but {} were given",
                self.characteristic,
                self.datums.len()
            )),
            DatumRequirement::Required if self.datums.is_empty() => Err(format!(
                "GD&T frame {:?} is an orientation / location / runout tolerance: it requires at least \
                 one datum reference",
                self.characteristic
            )),
            _ => Ok(()),
        }
    }

    /// The frame's cells in print order, ASCII only (DXF channel).
    ///
    /// `[FLT|0.05]`, `[POS|%%c0.2(MMC)|A|B|C]`.
    pub fn cells_dxf(&self) -> Vec<String> {
        let mut cells = vec![self.characteristic.iso_code().to_string()];
        let mut zone = String::new();
        if self.diameter_zone {
            zone.push_str("%%c");
        }
        zone.push_str(&format_iso_zone(self.tolerance_mm));
        if let Some(condition) = self.material_condition {
            zone.push_str(&format!("({})", condition.code()));
        }
        cells.push(zone);
        for datum in &self.datums {
            cells.push(datum.clone());
        }
        cells
    }

    /// The frame's cells in print order, Unicode (SVG channel): the ISO glyph, `⌀`, `Ⓜ`.
    pub fn cells_text(&self) -> Vec<String> {
        let mut cells = vec![self.characteristic.glyph().to_string()];
        let mut zone = String::new();
        if self.diameter_zone {
            zone.push('\u{2300}');
        }
        zone.push_str(&format_iso_zone(self.tolerance_mm));
        if let Some(condition) = self.material_condition {
            zone.push_str(&format!(" {}", condition.glyph()));
        }
        cells.push(zone);
        for datum in &self.datums {
            cells.push(datum.clone());
        }
        cells
    }

    /// `[FLT|0.05]` — the compact single-line rendering used by the report and by tests.
    pub fn format_text(&self) -> String {
        format!("[{}]", self.cells_text().join("|"))
    }

    /// Plain-ASCII single-line rendering (DXF `TEXT` payload).
    pub fn format_dxf(&self) -> String {
        format!("[{}]", self.cells_dxf().join("|"))
    }
}

/// Millimetre value formatted the way an ISO tolerance zone is printed (`0.05`, `0.012`, `12.5`).
fn format_iso_zone(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    let text = format!("{rounded:.6}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// ISO 1302 / GB/T 131 surface texture requirement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceRoughness {
    /// Arithmetic mean roughness `Ra` in micrometres (`> 0`, finite).
    pub ra_um: f64,
    /// Optional ten-point height `Rz` in micrometres.
    pub rz_um: Option<f64>,
    /// `true` = material removal required (the closed-triangle symbol), `false` = the open tick.
    pub material_removal: bool,
    /// Free-form note printed in the symbol tail (`None` = no tail).
    pub note: Option<String>,
}

impl SurfaceRoughness {
    /// Build and validate; a non-positive or non-finite `Ra` is an `Err` (a roughness of 0 µm is
    /// physically impossible and would be a fabricated requirement).
    pub fn ra(ra_um: f64) -> Result<Self, String> {
        let roughness = Self {
            ra_um,
            rz_um: None,
            material_removal: false,
            note: None,
        };
        roughness.validate()?;
        Ok(roughness)
    }

    pub fn with_rz(mut self, rz_um: f64) -> Result<Self, String> {
        self.rz_um = Some(rz_um);
        self.validate()?;
        Ok(self)
    }

    pub fn with_material_removal(mut self, material_removal: bool) -> Self {
        self.material_removal = material_removal;
        self
    }

    pub fn with_note(mut self, note: &str) -> Self {
        let trimmed = note.trim();
        self.note = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.ra_um.is_finite() || self.ra_um <= 0.0 {
            return Err(format!(
                "surface roughness Ra = {} um is not a finite positive value; refusing to print a \
                 requirement no process can meet",
                self.ra_um
            ));
        }
        if let Some(rz) = self.rz_um {
            if !rz.is_finite() || rz <= 0.0 {
                return Err(format!("surface roughness Rz = {rz} um is not a finite positive value"));
            }
        }
        Ok(())
    }

    /// `Ra 1.6` (+ ` Rz 6.3`), the requirement line of the symbol.
    pub fn format_text(&self) -> String {
        match self.rz_um {
            Some(rz) => format!("Ra {} Rz {}", format_iso_zone(self.ra_um), format_iso_zone(rz)),
            None => format!("Ra {}", format_iso_zone(self.ra_um)),
        }
    }

    /// ASCII rendering for the DXF channel (`Ra 1.6`; the DXF subset has no µ glyph).
    pub fn format_dxf(&self) -> String {
        self.format_text()
    }
}

/// Weld type of an ISO 2553 / GB/T 324 symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeldType {
    /// Fillet weld (right triangle on the reference line).
    Fillet,
    /// Square butt weld (two parallel lines).
    SquareButt,
    /// Single-V butt weld.
    VButt,
    /// Single-bevel butt weld.
    SingleBevel,
    /// Single-U butt weld.
    UButt,
    /// Plug weld.
    Plug,
    /// Spot weld.
    Spot,
    /// Seam weld.
    Seam,
}

impl WeldType {
    pub const ALL: [WeldType; 8] = [
        WeldType::Fillet,
        WeldType::SquareButt,
        WeldType::VButt,
        WeldType::SingleBevel,
        WeldType::UButt,
        WeldType::Plug,
        WeldType::Spot,
        WeldType::Seam,
    ];

    pub fn iso_code(self) -> &'static str {
        match self {
            WeldType::Fillet => "FILLET",
            WeldType::SquareButt => "SQUARE-BUTT",
            WeldType::VButt => "V-BUTT",
            WeldType::SingleBevel => "SINGLE-BEVEL",
            WeldType::UButt => "U-BUTT",
            WeldType::Plug => "PLUG",
            WeldType::Spot => "SPOT",
            WeldType::Seam => "SEAM",
        }
    }

    /// Parse an ISO 2553 weld-type name; an unknown name is an `Err` naming it.
    pub fn from_code(text: &str) -> Result<Self, String> {
        let upper = text.trim().to_ascii_uppercase().replace('_', "-");
        for weld in Self::ALL {
            if weld.iso_code() == upper {
                return Ok(weld);
            }
        }
        Err(format!(
            "`{text}` is not a weld type this writer knows (ISO 2553 codes are FILLET / SQUARE-BUTT / \
             V-BUTT / SINGLE-BEVEL / U-BUTT / PLUG / SPOT / SEAM); refusing to draw a symbol that does \
             not exist"
        ))
    }
}

/// One ISO 2553 welding symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeldingSymbol {
    pub weld: WeldType,
    /// Leg / throat size in millimetres (`> 0`, finite).
    pub size_mm: f64,
    /// Weld length in millimetres (`None` = the full joint length).
    pub length_mm: Option<f64>,
    /// Pitch of an intermittent weld (`None` = continuous).
    pub pitch_mm: Option<f64>,
    /// Weld all around the joint (the circle at the elbow).
    pub all_around: bool,
    /// Field weld (the flag at the elbow).
    pub field_weld: bool,
    /// Tail text (`None` = no tail).
    pub tail: Option<String>,
}

impl WeldingSymbol {
    pub fn new(weld: WeldType, size_mm: f64) -> Result<Self, String> {
        let symbol = Self {
            weld,
            size_mm,
            length_mm: None,
            pitch_mm: None,
            all_around: false,
            field_weld: false,
            tail: None,
        };
        symbol.validate()?;
        Ok(symbol)
    }

    pub fn with_length(mut self, length_mm: Option<f64>) -> Result<Self, String> {
        self.length_mm = length_mm;
        self.validate()?;
        Ok(self)
    }

    pub fn with_pitch(mut self, pitch_mm: Option<f64>) -> Result<Self, String> {
        self.pitch_mm = pitch_mm;
        self.validate()?;
        Ok(self)
    }

    pub fn with_all_around(mut self, all_around: bool) -> Self {
        self.all_around = all_around;
        self
    }

    pub fn with_field_weld(mut self, field_weld: bool) -> Self {
        self.field_weld = field_weld;
        self
    }

    pub fn with_tail(mut self, tail: &str) -> Self {
        let trimmed = tail.trim();
        self.tail = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.size_mm.is_finite() || self.size_mm <= 0.0 {
            return Err(format!(
                "welding symbol {:?}: size {} mm must be a finite positive length",
                self.weld, self.size_mm
            ));
        }
        if let Some(length) = self.length_mm {
            if !length.is_finite() || length <= 0.0 {
                return Err(format!(
                    "welding symbol: length {length} mm must be a finite positive length"
                ));
            }
        }
        if let Some(pitch) = self.pitch_mm {
            if !pitch.is_finite() || pitch <= 0.0 {
                return Err(format!(
                    "welding symbol: pitch {pitch} mm must be a finite positive length"
                ));
            }
            let Some(length) = self.length_mm else {
                return Err(
                    "welding symbol: a pitch without a weld length describes nothing (an intermittent \
                     weld states length - pitch)"
                        .to_string(),
                );
            };
            if pitch < length {
                return Err(format!(
                    "welding symbol: pitch {pitch} mm is shorter than the weld length {length} mm"
                ));
            }
        }
        Ok(())
    }

    /// `FILLET 3 a` style requirement line (`a` = all around, `f` = field weld).
    pub fn format_dxf(&self) -> String {
        let mut text = format!("{} {}", self.weld.iso_code(), format_iso_zone(self.size_mm));
        if let (Some(length), Some(pitch)) = (self.length_mm, self.pitch_mm) {
            text.push_str(&format!("-{}", format_iso_zone(length)));
            text.push('(');
            text.push_str(&format_iso_zone(pitch));
            text.push(')');
        } else if let Some(length) = self.length_mm {
            text.push_str(&format!("-{}", format_iso_zone(length)));
        }
        if self.all_around {
            text.push_str(" (ALL AROUND)");
        }
        if self.field_weld {
            text.push_str(" (FIELD)");
        }
        if let Some(tail) = &self.tail {
            text.push_str(&format!(" {tail}"));
        }
        text
    }

    /// Unicode rendering used by the SVG channel and the report.
    pub fn format_text(&self) -> String {
        let mut text = self.format_dxf();
        text = text.replace('~', "\u{2248}");
        text
    }
}

/// ISO 286 fundamental-deviation size ranges (upper bound of each range, mm). A nominal size is
/// looked up with `nominal <= upper_bound`.
const ISO_286_RANGE_UPPER_MM: [f64; 13] = [
    3.0, 6.0, 10.0, 18.0, 30.0, 50.0, 80.0, 120.0, 180.0, 250.0, 315.0, 400.0, 500.0,
];

/// ISO 286-1 standard tolerance grades IT5 … IT11 in micrometres, one row per size range.
const ISO_286_IT_UM: [[f64; 7]; 13] = [
    [4.0, 6.0, 10.0, 14.0, 25.0, 40.0, 60.0],
    [5.0, 8.0, 12.0, 18.0, 30.0, 48.0, 75.0],
    [6.0, 9.0, 15.0, 22.0, 36.0, 58.0, 90.0],
    [8.0, 11.0, 18.0, 27.0, 43.0, 70.0, 110.0],
    [9.0, 13.0, 21.0, 33.0, 52.0, 84.0, 130.0],
    [11.0, 16.0, 25.0, 39.0, 62.0, 100.0, 160.0],
    [13.0, 19.0, 30.0, 46.0, 74.0, 120.0, 190.0],
    [15.0, 22.0, 35.0, 54.0, 87.0, 140.0, 220.0],
    [18.0, 25.0, 40.0, 63.0, 100.0, 160.0, 250.0],
    [20.0, 29.0, 46.0, 72.0, 115.0, 185.0, 290.0],
    [23.0, 32.0, 52.0, 81.0, 130.0, 210.0, 320.0],
    [25.0, 36.0, 57.0, 89.0, 140.0, 230.0, 360.0],
    [27.0, 40.0, 63.0, 97.0, 155.0, 250.0, 400.0],
];

/// ISO 286-2 fundamental deviations of **shafts** in micrometres: `es` for `f` / `g`, `ei` for
/// `k` / `n` / `p`. Hole letters are derived with the ISO 286-1 mirror rule (see
/// [`IsoToleranceBand::deviations_um`]).
const ISO_286_SHAFT_G_ES_UM: [f64; 13] = [
    -2.0, -4.0, -5.0, -6.0, -7.0, -9.0, -10.0, -12.0, -14.0, -15.0, -17.0, -18.0, -20.0,
];
const ISO_286_SHAFT_F_ES_UM: [f64; 13] = [
    -6.0, -10.0, -13.0, -16.0, -20.0, -25.0, -30.0, -36.0, -43.0, -50.0, -56.0, -62.0, -68.0,
];
const ISO_286_SHAFT_K_EI_UM: [f64; 13] = [0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0, 5.0];
const ISO_286_SHAFT_N_EI_UM: [f64; 13] = [
    4.0, 8.0, 10.0, 12.0, 15.0, 17.0, 20.0, 23.0, 27.0, 31.0, 34.0, 37.0, 40.0,
];
const ISO_286_SHAFT_P_EI_UM: [f64; 13] = [
    6.0, 12.0, 15.0, 18.0, 22.0, 26.0, 32.0, 37.0, 43.0, 50.0, 56.0, 62.0, 68.0,
];

/// Size index of an ISO 286 table row for `nominal_mm`, or an `Err` outside the tabulated 0–500 mm.
fn iso_286_size_index(nominal_mm: f64) -> Result<usize, String> {
    if !nominal_mm.is_finite() || nominal_mm <= 0.0 || nominal_mm > 500.0 {
        return Err(format!(
            "nominal size {nominal_mm} mm is outside the ISO 286-2 tables this writer carries \
             (0 < nominal <= 500 mm); refusing to invent a tolerance band"
        ));
    }
    ISO_286_RANGE_UPPER_MM
        .iter()
        .position(|&upper| nominal_mm <= upper)
        .ok_or_else(|| format!("internal: no ISO 286 size range for {nominal_mm} mm"))
}

/// An ISO 286 tolerance class applied to a nominal size: `24 H7`, `30 h6`, `12 g6`.
///
/// This is intentionally a **table lookup**, not a formula: a band the tables do not carry is an
/// `Err` naming the class and the size, never an interpolated guess.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IsoToleranceBand {
    /// Class letter; upper case = hole (`H7`), lower case = shaft (`h6`).
    pub letter: char,
    /// Standard tolerance grade (5 … 11).
    pub grade: u8,
    /// Basic (nominal) size in millimetres.
    pub nominal_mm: f64,
}

impl IsoToleranceBand {
    /// Parse `"24 H7"` / `"24H7"` (nominal size first, then the class). A class outside the tables
    /// is an `Err`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let split = compact
            .find(|c: char| c.is_ascii_alphabetic())
            .ok_or_else(|| format!("`{text}` carries no tolerance-class letter (e.g. `24 H7`)"))?;
        let digits_end = compact[split..]
            .find(|c: char| !c.is_ascii_alphabetic())
            .map_or(compact.len(), |offset| split + offset);
        let letter_text = &compact[split..digits_end];
        let mut letters = letter_text.chars();
        let letter = letters
            .next()
            .ok_or_else(|| format!("`{text}` carries no tolerance-class letter"))?;
        if letters.next().is_some() {
            return Err(format!(
                "`{text}`: multi-letter tolerance classes are not tabulated by this writer (single \
                 letters H/h/JS/js/G/g/F/f/K/k/N/n/P/p only)"
            ));
        }
        let grade_text = &compact[digits_end..];
        let grade: u8 = grade_text
            .parse()
            .map_err(|_| format!("`{text}`: `{grade_text}` is not a tolerance grade (IT5 … IT11)"))?;
        let nominal_mm: f64 = compact[..split]
            .parse()
            .map_err(|_| format!("`{text}`: `{}` is not a nominal size in millimetres", &compact[..split]))?;
        let band = Self {
            letter,
            grade,
            nominal_mm,
        };
        band.deviations_um()?;
        Ok(band)
    }

    /// Upper and lower deviation in micrometres, `(upper, lower)`.
    ///
    /// Hole letters `A..H` mirror the shaft `es` (`EI = -es`); hole letters `K..ZC` mirror the shaft
    /// `ei` (`ES = -ei`) — ISO 286-1 §5.3.2. `js` / `JS` are symmetric (`±IT/2`).
    pub fn deviations_um(&self) -> Result<(f64, f64), String> {
        let index = iso_286_size_index(self.nominal_mm)?;
        let grade_index = (self.grade as usize)
            .checked_sub(5)
            .filter(|&offset| offset < 7)
            .ok_or_else(|| {
                format!(
                    "IT{} is outside the ISO 286-1 grades this writer carries (IT5 … IT11); refusing \
                     to print an untabulated tolerance grade",
                    self.grade
                )
            })?;
        let it = ISO_286_IT_UM[index][grade_index];
        let letter = self.letter;
        let lower_case = letter.to_ascii_lowercase();
        match (letter, lower_case) {
            ('H', 'h') => Ok((it, 0.0)),
            ('h', 'h') => Ok((0.0, -it)),
            ('J', 'j') | ('j', 'j') => Ok((it / 2.0, -it / 2.0)),
            // Shafts: es (f, g) is the upper deviation, ei (k, n, p) the lower one.
            ('f', 'f') => {
                let es = ISO_286_SHAFT_F_ES_UM[index];
                Ok((es, es - it))
            }
            ('g', 'g') => {
                let es = ISO_286_SHAFT_G_ES_UM[index];
                Ok((es, es - it))
            }
            ('k', 'k') => {
                let ei = ISO_286_SHAFT_K_EI_UM[index];
                Ok((ei + it, ei))
            }
            ('n', 'n') => {
                let ei = ISO_286_SHAFT_N_EI_UM[index];
                Ok((ei + it, ei))
            }
            ('p', 'p') => {
                let ei = ISO_286_SHAFT_P_EI_UM[index];
                Ok((ei + it, ei))
            }
            // Holes: the mirror of the shaft of the same letter.
            ('F', 'f') => {
                let es = ISO_286_SHAFT_F_ES_UM[index];
                let ei = es - it;
                Ok((-ei, -es))
            }
            ('G', 'g') => {
                let es = ISO_286_SHAFT_G_ES_UM[index];
                let ei = es - it;
                Ok((-ei, -es))
            }
            ('K', 'k') => {
                let ei = ISO_286_SHAFT_K_EI_UM[index];
                let es = ei + it;
                Ok((-ei, -es))
            }
            ('N', 'n') => {
                let ei = ISO_286_SHAFT_N_EI_UM[index];
                let es = ei + it;
                Ok((-ei, -es))
            }
            ('P', 'p') => {
                let ei = ISO_286_SHAFT_P_EI_UM[index];
                let es = ei + it;
                Ok((-ei, -es))
            }
            other => Err(format!(
                "tolerance class `{}{}` is not tabulated by this writer (H/h/JS/js/G/g/F/f/K/k/N/n/\
                 P/p, IT5 … IT11); refusing to invent a fundamental deviation",
                other.0, self.grade
            )),
        }
    }

    /// Deviation band in millimetres driven through [`DimensionTolerance`] (the drawing-side type).
    pub fn tolerance_mm(&self) -> Result<DimensionTolerance, String> {
        let (upper, lower) = self.deviations_um()?;
        DimensionTolerance::new(upper / 1000.0, lower / 1000.0)
    }

    /// `24 H7`.
    pub fn format_text(&self) -> String {
        format!("{} {}{}", format_iso_zone(self.nominal_mm), self.letter, self.grade)
    }

    /// `24 H7 (+0.021/0)` — the class *and* its tabulated deviations, so a reader can verify it.
    pub fn format_with_deviations(&self) -> Result<String, String> {
        let tolerance = self.tolerance_mm()?;
        Ok(format!("{} ({})", self.format_text(), tolerance.format_text()))
    }
}

/// Chamfer callout: `C2` (45°) or `2 x 30 deg`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChamferCallout {
    pub size_mm: f64,
    pub angle_deg: f64,
}

impl ChamferCallout {
    pub fn new(size_mm: f64, angle_deg: f64) -> Result<Self, String> {
        if !size_mm.is_finite() || size_mm <= 0.0 {
            return Err(format!("chamfer size {size_mm} mm must be a finite positive length"));
        }
        if !angle_deg.is_finite() || angle_deg <= 0.0 || angle_deg >= 90.0 {
            return Err(format!(
                "chamfer angle {angle_deg} deg must be in (0, 90); a chamfer at or beyond 90 deg is \
                 not a chamfer"
            ));
        }
        Ok(Self { size_mm, angle_deg })
    }

    /// `C2` for the 45° default, `2 x 30` otherwise.
    pub fn format_dxf(&self) -> String {
        if (self.angle_deg - 45.0).abs() <= 1e-9 {
            format!("C{}", format_iso_zone(self.size_mm))
        } else {
            format!(
                "{} x {}",
                format_iso_zone(self.size_mm),
                format_iso_zone(self.angle_deg)
            )
        }
    }

    /// Unicode rendering (`2 x 30°`).
    pub fn format_text(&self) -> String {
        if (self.angle_deg - 45.0).abs() <= 1e-9 {
            format!("C{}", format_iso_zone(self.size_mm))
        } else {
            format!(
                "{} x {}\u{00b0}",
                format_iso_zone(self.size_mm),
                format_iso_zone(self.angle_deg)
            )
        }
    }
}

/// Counterbore / spotface callout: `⌀16 ↧ 8` (through `⌀9`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CounterboreCallout {
    /// Counterbore diameter in millimetres.
    pub diameter_mm: f64,
    /// Counterbore depth in millimetres.
    pub depth_mm: f64,
    /// Through-hole diameter in millimetres (`None` = the callout states only the counterbore).
    pub through_diameter_mm: Option<f64>,
}

impl CounterboreCallout {
    pub fn new(diameter_mm: f64, depth_mm: f64, through_diameter_mm: Option<f64>) -> Result<Self, String> {
        if !diameter_mm.is_finite() || diameter_mm <= 0.0 {
            return Err(format!(
                "counterbore diameter {diameter_mm} mm must be a finite positive length"
            ));
        }
        if !depth_mm.is_finite() || depth_mm <= 0.0 {
            return Err(format!(
                "counterbore depth {depth_mm} mm must be a finite positive length"
            ));
        }
        if let Some(through) = through_diameter_mm {
            if !through.is_finite() || through <= 0.0 {
                return Err(format!(
                    "through-hole diameter {through} mm must be a finite positive length"
                ));
            }
            if through >= diameter_mm {
                return Err(format!(
                    "through-hole diameter {through} mm must be smaller than the counterbore diameter \
                     {diameter_mm} mm"
                ));
            }
        }
        Ok(Self {
            diameter_mm,
            depth_mm,
            through_diameter_mm,
        })
    }

    /// `%%c16 DOWN 8` (+ ` THRU %%c9`) — the DXF subset has `%%c` for ⌀ and no ↧ glyph, so the
    /// depth is spelled `DOWN` rather than drawn as an approximate symbol.
    pub fn format_dxf(&self) -> String {
        let mut text = format!(
            "%%c{} DOWN {}",
            format_iso_zone(self.diameter_mm),
            format_iso_zone(self.depth_mm)
        );
        if let Some(through) = self.through_diameter_mm {
            text.push_str(&format!(" THRU %%c{}", format_iso_zone(through)));
        }
        text
    }

    /// Unicode rendering (`⌀16 ↧8 THRU ⌀9`).
    pub fn format_text(&self) -> String {
        let mut text = format!(
            "\u{2300}{} \u{21a7}{}",
            format_iso_zone(self.diameter_mm),
            format_iso_zone(self.depth_mm)
        );
        if let Some(through) = self.through_diameter_mm {
            text.push_str(&format!(" THRU \u{2300}{}", format_iso_zone(through)));
        }
        text
    }
}

/// Angular callout drawn as a real arc between two rays: `45°`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AngularCallout {
    /// Measured angle in degrees, in `(0, 360)`.
    pub degrees: f64,
    /// Direction of the first ray in degrees (sheet, CCW from +X).
    pub ray_a_deg: f64,
    /// Direction of the second ray in degrees.
    pub ray_b_deg: f64,
    /// Radius of the dimension arc in millimetres.
    pub arc_radius_mm: f64,
}

impl AngularCallout {
    pub fn new(degrees: f64, ray_a_deg: f64, ray_b_deg: f64, arc_radius_mm: f64) -> Result<Self, String> {
        if !degrees.is_finite() || !(0.0 < degrees && degrees < 360.0) {
            return Err(format!(
                "angular dimension {degrees} deg must be finite and in (0, 360)"
            ));
        }
        if !ray_a_deg.is_finite() || !ray_b_deg.is_finite() {
            return Err("angular dimension rays must be finite angles".to_string());
        }
        if !arc_radius_mm.is_finite() || arc_radius_mm <= 0.0 {
            return Err(format!(
                "angular dimension arc radius {arc_radius_mm} mm must be a finite positive length"
            ));
        }
        let sweep = (ray_b_deg - ray_a_deg).rem_euclid(360.0);
        let mirrored = 360.0 - sweep;
        if (sweep - degrees).abs() > 1e-6 && (mirrored - degrees).abs() > 1e-6 {
            return Err(format!(
                "angular dimension states {degrees} deg but its rays span {sweep} deg; the value and \
                 the drawn arc must be the same angle"
            ));
        }
        Ok(Self {
            degrees,
            ray_a_deg,
            ray_b_deg,
            arc_radius_mm,
        })
    }

    /// `45°`.
    pub fn format_text(&self) -> String {
        format!("{}\u{00b0}", format_iso_zone(self.degrees))
    }

    /// `45 deg` — the DXF subset cannot rely on a `°` glyph, so the unit is spelled out.
    pub fn format_dxf(&self) -> String {
        format!("{} deg", format_iso_zone(self.degrees))
    }
}

// ---------------------------------------------------------------------------
// WP-21.2 · placed annotations (symbols on the sheet) and the assembly BOM
// ---------------------------------------------------------------------------

/// Layer a drafting symbol is drawn on.
pub const ANNOTATION_LAYER_GD_T: &str = "GD_T";
pub const ANNOTATION_LAYER_SURFACE: &str = "SURFACE_FINISH";
pub const ANNOTATION_LAYER_WELD: &str = "WELD";
pub const ANNOTATION_LAYER_GENERAL: &str = "ANNOTATIONS";
pub const ANNOTATION_LAYER_BOM: &str = "BOM";

/// What a placed annotation says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AnnotationContent {
    /// A GD&T feature control frame.
    Gdt(GdtFeatureControlFrame),
    /// An ISO 1302 surface-texture symbol.
    Roughness(SurfaceRoughness),
    /// An ISO 2553 welding symbol.
    Welding(WeldingSymbol),
    /// An ISO 286 tolerance class (`24 H7 (+0.021/0)`).
    ToleranceBand(IsoToleranceBand),
    /// A chamfer leader callout.
    Chamfer(ChamferCallout),
    /// A counterbore / spotface leader callout.
    Counterbore(CounterboreCallout),
    /// An angular dimension drawn as a real arc between two rays.
    Angular(AngularCallout),
    /// A callout kind this writer does not implement.
    ///
    /// It exists so the writer can refuse an unknown requirement **by name** instead of drawing an
    /// approximate symbol that a reader would mistake for the real one.
    Unsupported { kind: String },
}

/// Geometry of one rendered annotation, in sheet millimetres.
#[derive(Debug, Clone, Default)]
pub struct AnnotationGeometry {
    pub layer: &'static str,
    pub lines: Vec<(Point2<f64>, Point2<f64>)>,
    /// `(anchor, text, height, rotation degrees)` — the **DXF** rendering (ASCII control codes).
    pub texts: Vec<(Point2<f64>, String, f64, f64)>,
    /// The **SVG** rendering of the same texts when it differs (`None` = use `texts`).
    ///
    /// This is where the Unicode glyphs live: `⏥` for flatness, `⌀` for a diametral zone, `Ⓜ` for
    /// MMC. The DXF R2000 subset this writer emits cannot carry them, so it prints the ISO code
    /// (`FLT`) instead — the same requirement, spelled one way per channel, never an invented symbol.
    pub svg_texts: Option<Vec<(Point2<f64>, String, f64, f64)>>,
    /// `(centre, radius, start degrees, end degrees)` — a native `ARC` in DXF, an `A` command in SVG.
    pub arcs: Vec<(Point2<f64>, f64, f64, f64)>,
}

impl AnnotationGeometry {
    /// The texts the SVG channel prints.
    pub fn svg_texts(&self) -> &[(Point2<f64>, String, f64, f64)] {
        self.svg_texts.as_deref().unwrap_or(&self.texts)
    }
}

impl AnnotationContent {
    /// The layer this content is drawn on.
    pub fn layer(&self) -> &'static str {
        match self {
            AnnotationContent::Gdt(_) => ANNOTATION_LAYER_GD_T,
            AnnotationContent::Roughness(_) => ANNOTATION_LAYER_SURFACE,
            AnnotationContent::Welding(_) => ANNOTATION_LAYER_WELD,
            AnnotationContent::Unsupported { .. } => ANNOTATION_LAYER_GENERAL,
            AnnotationContent::ToleranceBand(_)
            | AnnotationContent::Chamfer(_)
            | AnnotationContent::Counterbore(_)
            | AnnotationContent::Angular(_) => ANNOTATION_LAYER_GENERAL,
        }
    }

    /// The single-line requirement text of this annotation, ASCII channel.
    pub fn text_dxf(&self) -> String {
        match self {
            AnnotationContent::Gdt(frame) => frame.format_dxf(),
            AnnotationContent::Roughness(roughness) => roughness.format_dxf(),
            AnnotationContent::Welding(symbol) => symbol.format_dxf(),
            AnnotationContent::ToleranceBand(band) => {
                band.format_with_deviations().unwrap_or_else(|_| band.format_text())
            }
            AnnotationContent::Chamfer(chamfer) => chamfer.format_dxf(),
            AnnotationContent::Counterbore(counterbore) => counterbore.format_dxf(),
            AnnotationContent::Angular(angular) => angular.format_dxf(),
            AnnotationContent::Unsupported { kind } => format!("UNSUPPORTED({kind})"),
        }
    }

    /// The single-line requirement text of this annotation, Unicode channel.
    pub fn text_text(&self) -> String {
        match self {
            AnnotationContent::Gdt(frame) => frame.format_text(),
            AnnotationContent::Roughness(roughness) => roughness.format_text(),
            AnnotationContent::Welding(symbol) => symbol.format_text(),
            AnnotationContent::ToleranceBand(band) => {
                band.format_with_deviations().unwrap_or_else(|_| band.format_text())
            }
            AnnotationContent::Chamfer(chamfer) => chamfer.format_text(),
            AnnotationContent::Counterbore(counterbore) => counterbore.format_text(),
            AnnotationContent::Angular(angular) => angular.format_text(),
            AnnotationContent::Unsupported { kind } => format!("UNSUPPORTED({kind})"),
        }
    }

    /// Render the symbol at `anchor` (its bottom-left / leader origin, sheet millimetres).
    ///
    /// Every branch validates first: an annotation whose values are not drawable is an `Err` naming
    /// the content, never a silently degraded symbol.
    pub fn render(&self, anchor: Point2<f64>) -> Result<AnnotationGeometry, String> {
        match self {
            AnnotationContent::Gdt(frame) => {
                frame.validate()?;
                Ok(gdt_frame_geometry(frame, anchor))
            }
            AnnotationContent::Roughness(roughness) => {
                roughness.validate()?;
                Ok(roughness_geometry(roughness, anchor))
            }
            AnnotationContent::Welding(symbol) => {
                symbol.validate()?;
                Ok(weld_geometry(symbol, anchor))
            }
            AnnotationContent::ToleranceBand(band) => {
                let text = band.format_with_deviations()?;
                Ok(AnnotationGeometry {
                    layer: ANNOTATION_LAYER_GENERAL,
                    lines: vec![(anchor, anchor + Vector2::new(10.0, 0.0))],
                    texts: vec![(anchor + Vector2::new(11.0, -1.2), text, 3.0, 0.0)],
                    svg_texts: None,
                    arcs: Vec::new(),
                })
            }
            AnnotationContent::Chamfer(chamfer) => {
                let checked = ChamferCallout::new(chamfer.size_mm, chamfer.angle_deg)?;
                Ok(leader_callout_geometry(
                    checked.format_dxf(),
                    anchor,
                    ANNOTATION_LAYER_GENERAL,
                ))
            }
            AnnotationContent::Counterbore(counterbore) => {
                let checked = CounterboreCallout::new(
                    counterbore.diameter_mm,
                    counterbore.depth_mm,
                    counterbore.through_diameter_mm,
                )?;
                Ok(leader_callout_geometry(
                    checked.format_dxf(),
                    anchor,
                    ANNOTATION_LAYER_GENERAL,
                ))
            }
            AnnotationContent::Angular(angular) => {
                let checked = AngularCallout::new(
                    angular.degrees,
                    angular.ray_a_deg,
                    angular.ray_b_deg,
                    angular.arc_radius_mm,
                )?;
                let radius = checked.arc_radius_mm;
                let a = checked.ray_a_deg.to_radians();
                let b = checked.ray_b_deg.to_radians();
                let mid = (checked.ray_a_deg + (checked.ray_b_deg - checked.ray_a_deg) * 0.5).to_radians();
                let mut lines = Vec::new();
                for angle in [a, b] {
                    let dir = Vector2::new(angle.cos(), angle.sin());
                    lines.push((anchor, anchor + dir * (radius + 6.0)));
                }
                let text_anchor = anchor + Vector2::new(mid.cos(), mid.sin()) * (radius + 2.0);
                Ok(AnnotationGeometry {
                    layer: ANNOTATION_LAYER_GENERAL,
                    lines,
                    texts: vec![(text_anchor, checked.format_dxf(), 3.0, 0.0)],
                    svg_texts: Some(vec![(text_anchor, checked.format_text(), 3.0, 0.0)]),
                    arcs: vec![(
                        anchor,
                        radius,
                        checked.ray_a_deg.rem_euclid(360.0),
                        checked.ray_b_deg.rem_euclid(360.0),
                    )],
                })
            }
            AnnotationContent::Unsupported { kind } => Err(format!(
                "annotation kind `{kind}` is not implemented by this drawing writer; refusing to draw \
                 an approximate symbol in its place"
            )),
        }
    }
}

/// Leader + text geometry shared by the chamfer / counterbore callouts.
fn leader_callout_geometry(text: String, anchor: Point2<f64>, layer: &'static str) -> AnnotationGeometry {
    let elbow = anchor + Vector2::new(8.0, 0.0);
    let tail = elbow + Vector2::new(10.0, 0.0);
    AnnotationGeometry {
        layer,
        lines: vec![(anchor, elbow), (elbow, tail)],
        texts: vec![(tail + Vector2::new(2.0, -1.2), text, 3.0, 0.0)],
        svg_texts: None,
        arcs: Vec::new(),
    }
}

/// Cell height of a feature control frame, millimetres.
pub const GDT_FRAME_CELL_HEIGHT_MM: f64 = 6.0;
/// Width of the characteristic cell of a feature control frame.
pub const GDT_SYMBOL_CELL_WIDTH_MM: f64 = 8.0;

/// Feature control frame geometry: a closed box subdivided into `[symbol | zone | datum…]` cells.
fn gdt_frame_geometry(frame: &GdtFeatureControlFrame, anchor: Point2<f64>) -> AnnotationGeometry {
    let cells = frame.cells_dxf();
    let unicode_cells = frame.cells_text();
    let mut widths = Vec::with_capacity(cells.len());
    for (index, cell) in cells.iter().enumerate() {
        let width = if index == 0 {
            GDT_SYMBOL_CELL_WIDTH_MM
        } else if index == 1 {
            // A zone cell must fit `%%c0.012(MMC)`; the `%%c` control code prints as one glyph.
            (cell.chars().filter(|c| *c != '%').count() as f64 * 2.4 + 2.0).max(8.0)
        } else {
            (cell.chars().count() as f64 * 2.4 + 2.0).max(6.0)
        };
        widths.push(width);
    }
    let total: f64 = widths.iter().sum();
    let height = GDT_FRAME_CELL_HEIGHT_MM;
    let corners = [
        anchor,
        anchor + Vector2::new(total, 0.0),
        anchor + Vector2::new(total, height),
        anchor + Vector2::new(0.0, height),
    ];
    let mut lines = Vec::new();
    for index in 0..4 {
        lines.push((corners[index], corners[(index + 1) % 4]));
    }
    let mut texts = Vec::new();
    let mut unicode_texts = Vec::new();
    let mut x = anchor.x;
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            let divider = anchor + Vector2::new(x - anchor.x, 0.0);
            lines.push((divider, divider + Vector2::new(0.0, height)));
        }
        // Centre the glyph strip in its cell (a fixed advance per character, no font metrics).
        let glyph_advance = 2.4;
        let text_width = cell.chars().count() as f64 * glyph_advance;
        let cell_anchor = Point2::new(x + (widths[index] - text_width) * 0.5, anchor.y + height * 0.22);
        texts.push((cell_anchor, cell.clone(), 3.0, 0.0));
        if let Some(unicode) = unicode_cells.get(index) {
            unicode_texts.push((cell_anchor, unicode.clone(), 3.0, 0.0));
        }
        x += widths[index];
    }
    AnnotationGeometry {
        layer: ANNOTATION_LAYER_GD_T,
        lines,
        texts,
        svg_texts: Some(unicode_texts),
        arcs: Vec::new(),
    }
}

/// Leg length of the long stroke of the surface-texture symbol, millimetres.
pub const ROUGHNESS_LONG_LEG_MM: f64 = 5.0;
/// Leg length of the short stroke (ISO 1302: about half the long stroke).
pub const ROUGHNESS_SHORT_LEG_MM: f64 = 2.5;

/// ISO 1302 symbol: two strokes at 60° to the surface, optionally closed into a triangle, plus the
/// requirement text. The included angle at the vertex is 60° and the leg ratio is 2:1 by geometry,
/// so a test can measure it instead of trusting the drawing.
fn roughness_geometry(roughness: &SurfaceRoughness, anchor: Point2<f64>) -> AnnotationGeometry {
    let short_top = anchor
        + Vector2::new(
            -ROUGHNESS_SHORT_LEG_MM * 0.5,
            ROUGHNESS_SHORT_LEG_MM * 0.866_025_403_784_438_6,
        );
    let long_top = anchor
        + Vector2::new(
            ROUGHNESS_LONG_LEG_MM * 0.5,
            ROUGHNESS_LONG_LEG_MM * 0.866_025_403_784_438_6,
        );
    let mut lines = vec![(anchor, short_top), (anchor, long_top)];
    if roughness.material_removal {
        // Material removal: the two strokes are closed into a triangle by the bar across them.
        lines.push((short_top, long_top));
    }
    let mut texts = vec![(
        Point2::new(short_top.x, long_top.y + 1.2),
        roughness.format_dxf(),
        3.0,
        0.0,
    )];
    if let Some(note) = &roughness.note {
        texts.push((Point2::new(short_top.x, long_top.y + 5.0), note.clone(), 2.4, 0.0));
    }
    AnnotationGeometry {
        layer: ANNOTATION_LAYER_SURFACE,
        lines,
        texts,
        svg_texts: None,
        arcs: Vec::new(),
    }
}

/// Length of the reference line of a welding symbol, millimetres.
pub const WELD_REFERENCE_LINE_MM: f64 = 25.0;

/// ISO 2553 welding symbol: reference line, arrow leader, the weld-type symbol on the line and the
/// size text at its tail.
fn weld_geometry(symbol: &WeldingSymbol, anchor: Point2<f64>) -> AnnotationGeometry {
    let reference_start = anchor + Vector2::new(0.0, 8.0);
    let reference_end = reference_start + Vector2::new(WELD_REFERENCE_LINE_MM, 0.0);
    let mut lines = vec![(reference_start, reference_end), (anchor, reference_start)];
    let mut texts = vec![(
        Point2::new(reference_start.x + 1.0, reference_start.y + 1.4),
        symbol.format_dxf(),
        3.0,
        0.0,
    )];
    // The weld-type symbol sits on the far side of the reference line.
    let base = reference_start + Vector2::new(6.0, 0.0);
    match symbol.weld {
        WeldType::Fillet => {
            // A right triangle: the vertical leg carries the throat, the hypotenuse the face.
            let apex = base + Vector2::new(5.0, 0.0);
            let top = base + Vector2::new(5.0, 5.0);
            lines.push((base, top));
            lines.push((top, apex));
            lines.push((base, apex));
        }
        WeldType::SquareButt => {
            lines.push((base, base + Vector2::new(0.0, 5.0)));
            lines.push((base + Vector2::new(3.0, 0.0), base + Vector2::new(3.0, 5.0)));
        }
        WeldType::VButt => {
            let apex = base + Vector2::new(2.5, 0.0);
            lines.push((base + Vector2::new(0.0, 5.0), apex));
            lines.push((apex, base + Vector2::new(5.0, 5.0)));
        }
        WeldType::SingleBevel => {
            lines.push((base, base + Vector2::new(0.0, 5.0)));
            lines.push((base + Vector2::new(0.0, 5.0), base + Vector2::new(5.0, 0.0)));
        }
        WeldType::UButt => {
            lines.push((base, base + Vector2::new(0.0, 3.0)));
            lines.push((base + Vector2::new(0.0, 3.0), base + Vector2::new(2.5, 5.0)));
            lines.push((base + Vector2::new(2.5, 5.0), base + Vector2::new(5.0, 3.0)));
            lines.push((base + Vector2::new(5.0, 3.0), base + Vector2::new(5.0, 0.0)));
        }
        WeldType::Plug | WeldType::Spot | WeldType::Seam => {
            // The three resistance-weld symbols are drawn as a rectangle with the process note; the
            // exact pictogram is a filled shape this DXF subset cannot express, and the note says so
            // instead of faking the fill.
            lines.push((base, base + Vector2::new(5.0, 0.0)));
            lines.push((base + Vector2::new(5.0, 0.0), base + Vector2::new(5.0, 3.0)));
            lines.push((base + Vector2::new(5.0, 3.0), base + Vector2::new(0.0, 3.0)));
            lines.push((base + Vector2::new(0.0, 3.0), base));
        }
    }
    if symbol.all_around {
        texts.push((
            Point2::new(reference_start.x - 3.0, reference_start.y - 6.0),
            "(ALL AROUND)".to_string(),
            2.4,
            0.0,
        ));
    }
    if symbol.field_weld {
        let flag_base = reference_start;
        lines.push((flag_base, flag_base + Vector2::new(-5.0, 5.0)));
        lines.push((flag_base + Vector2::new(-5.0, 5.0), flag_base + Vector2::new(0.0, 5.0)));
        lines.push((flag_base + Vector2::new(0.0, 5.0), flag_base));
    }
    AnnotationGeometry {
        layer: ANNOTATION_LAYER_WELD,
        lines,
        texts,
        svg_texts: None,
        arcs: Vec::new(),
    }
}

/// One row of an assembly bill of materials.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BomItem {
    /// Position number printed in the `ITEM` column (`>= 1`).
    pub item_no: u32,
    pub part_name: String,
    /// Quantity of this part in the assembly (`>= 1`).
    pub quantity: u32,
    pub material: String,
    pub note: String,
}

impl BomItem {
    pub fn new(item_no: u32, part_name: &str, quantity: u32, material: &str) -> Result<Self, String> {
        let item = Self {
            item_no,
            part_name: part_name.trim().to_string(),
            quantity,
            material: material.trim().to_string(),
            note: String::new(),
        };
        item.validate()?;
        Ok(item)
    }

    pub fn with_note(mut self, note: &str) -> Self {
        self.note = note.trim().to_string();
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.item_no == 0 {
            return Err("BOM item number 0 is not a legal position number (1-based)".to_string());
        }
        if self.part_name.is_empty() {
            return Err(format!("BOM item {} has no part name", self.item_no));
        }
        if self.quantity == 0 {
            return Err(format!(
                "BOM item {} (`{}`) has quantity 0; a row that lists no part is a lie",
                self.item_no, self.part_name
            ));
        }
        Ok(())
    }
}

/// The assembly bill of materials printed above the title block.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AssemblyBom {
    pub items: Vec<BomItem>,
}

impl AssemblyBom {
    /// Build and validate: position numbers must be unique and every row must be complete.
    pub fn new(items: Vec<BomItem>) -> Result<Self, String> {
        let bom = Self { items };
        bom.validate()?;
        Ok(bom)
    }

    pub fn validate(&self) -> Result<(), String> {
        for (index, item) in self.items.iter().enumerate() {
            item.validate()?;
            if self.items[..index].iter().any(|other| other.item_no == item.item_no) {
                return Err(format!(
                    "BOM item number {} is used twice; a position number must be unique",
                    item.item_no
                ));
            }
        }
        Ok(())
    }

    /// Total number of physical parts (sum of the quantities).
    pub fn total_quantity(&self) -> u64 {
        self.items.iter().map(|item| u64::from(item.quantity)).sum()
    }
}

/// A laid-out BOM table: its rectangle, header row and item rows, top row first.
#[derive(Debug, Clone)]
pub struct BomTable {
    pub rect_min: Point2<f64>,
    pub rect_max: Point2<f64>,
    /// Header texts, in column order (`ITEM`, `PART NAME`, `QTY`, `MATERIAL`, `NOTE`).
    pub header: Vec<String>,
    /// Item rows, in item order; each row is column-aligned with [`Self::header`].
    pub rows: Vec<Vec<String>>,
    /// Column widths in millimetres.
    pub column_widths: Vec<f64>,
    pub row_height_mm: f64,
    /// `true` when the header row is the one adjacent to the title block (GB/T 10609.2 reads
    /// upwards from the title block).
    pub header_at_bottom: bool,
}

impl BomTable {
    /// Number of table rows including the header.
    pub fn total_rows(&self) -> usize {
        self.rows.len() + 1
    }

    /// Every text of the table with its row index (0 = header) and column index.
    pub fn cell_texts(&self) -> Vec<(usize, usize, String)> {
        let mut out = Vec::new();
        for (column, text) in self.header.iter().enumerate() {
            out.push((0, column, text.clone()));
        }
        for (row, cells) in self.rows.iter().enumerate() {
            for (column, text) in cells.iter().enumerate() {
                out.push((row + 1, column, text.clone()));
            }
        }
        out
    }
}

/// Lay the BOM out directly above the title block, growing upwards.
///
/// An empty BOM prints no table (an empty table would claim the assembly has no parts); a table that
/// would not fit into the space above the title block is an `Err` naming the overflow.
pub fn bom_table(bom: &AssemblyBom, sheet: &SheetFormat) -> Result<Option<BomTable>, String> {
    if bom.items.is_empty() {
        return Ok(None);
    }
    bom.validate()?;
    let (title_min, title_max) = sheet.title_block_rect();
    let column_widths = vec![
        12.0,
        70.0,
        14.0,
        50.0,
        sheet.title_block_width_mm() - 12.0 - 70.0 - 14.0 - 50.0,
    ];
    let header = vec![
        "ITEM".to_string(),
        "PART NAME".to_string(),
        "QTY".to_string(),
        "MATERIAL".to_string(),
        "NOTE".to_string(),
    ];
    let rows: Vec<Vec<String>> = bom
        .items
        .iter()
        .map(|item| {
            vec![
                item.item_no.to_string(),
                item.part_name.clone(),
                item.quantity.to_string(),
                item.material.clone(),
                item.note.clone(),
            ]
        })
        .collect();
    let row_height = 8.0;
    let total_height = (rows.len() + 1) as f64 * row_height;
    let bottom = title_max.y;
    let top = bottom + total_height;
    let (_, frame_max) = sheet.frame_rect();
    if top > frame_max.y - 2.0 {
        return Err(format!(
            "BOM with {} rows needs {total_height:.1} mm above the title block but the frame only \
             leaves {:.1} mm; use a larger sheet instead of a table that overflows the frame",
            rows.len(),
            frame_max.y - bottom
        ));
    }
    Ok(Some(BomTable {
        rect_min: Point2::new(title_min.x, bottom),
        rect_max: Point2::new(frame_max.x, top),
        header,
        rows,
        column_widths,
        row_height_mm: row_height,
        header_at_bottom: matches!(sheet.standard, SheetStandard::Gb | SheetStandard::Iso),
    }))
}

/// One annotation the caller asks the writer to place on the sheet.
///
/// `anchor_mm` is in **sheet** millimetres (bottom-left of the frame is `(0, 0)`), the same space the
/// dimensions and the title block live in, so a caller can anchor a symbol to a placed view with
/// [`HlrPlacedView::to_sheet`] and to nothing else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftingAnnotation {
    /// Caller-supplied identifier (printed in the evidence, not on the sheet).
    pub label: String,
    pub anchor_mm: [f64; 2],
    pub content: AnnotationContent,
}

impl DraftingAnnotation {
    pub fn new(label: &str, anchor_mm: [f64; 2], content: AnnotationContent) -> Self {
        Self {
            label: label.to_string(),
            anchor_mm,
            content,
        }
    }

    /// Render the annotation at its own anchor.
    pub fn render(&self) -> Result<AnnotationGeometry, String> {
        self.content
            .render(Point2::new(self.anchor_mm[0], self.anchor_mm[1]))
            .map_err(|error| format!("annotation `{}`: {error}", self.label))
    }
}

impl AnalyticalHlrEngine {
    /// Compute analytical HLR 2D line segments for a given orthographic view.
    pub fn project_view(solid: &BRepSolid, view: OrthoProjectionView) -> HlrViewProjection {
        Self::project_with_basis(solid, view, ViewBasis::for_view(view))
    }

    /// Compute HLR for an explicit camera basis (used by the isometric view and by drawing code
    /// that needs a non-standard direction).
    pub fn project_with_basis(solid: &BRepSolid, view: OrthoProjectionView, basis: ViewBasis) -> HlrViewProjection {
        let view_dir = basis.view_dir_v();
        let right_ax = basis.right_v();
        let up_ax = basis.up_v();

        let project_pt = |p: Point3<f64>| -> (Point2<f64>, f64) {
            let v = p.coords;
            (Point2::new(v.dot(&right_ax), v.dot(&up_ax)), v.dot(&view_dir))
        };

        // 1. Collect candidate 3D edges: topological BRep edges + analytical cylinder silhouette
        //    generators + cylinder axes.
        let mut raw_segments_3d: Vec<(Point3<f64>, Point3<f64>, HlrLineLayer, Vec<u32>)> = Vec::new();
        for e in &solid.edges {
            raw_segments_3d.push((
                Point3::from(e.start),
                Point3::from(e.end),
                HlrLineLayer::VisibleOutline,
                e.adjacent_face_ids.clone(),
            ));
        }

        // Extract exact cylindrical silhouette lines and centerlines
        let mut center_axes: Vec<(Point3<f64>, Point3<f64>)> = Vec::new();
        for f in &solid.faces {
            if let AnalyticalSurface::Cylinder { origin, axis, radius } = &f.surface {
                let ax = Vector3::from(*axis).normalize();
                let o = Point3::from(*origin);
                // Project face bbox extents along axis to determine cylinder segment endpoints
                let (t_min, t_max) = face_axial_extent(solid, f, o, ax);
                if t_max > t_min + 1e-4 {
                    let ext = (t_max - t_min) * 0.08;
                    center_axes.push((o + ax * (t_min - ext), o + ax * (t_max + ext)));
                    let sil_cross = ax.cross(&view_dir);
                    if sil_cross.norm() > 1e-4 {
                        let sil_dir = sil_cross.normalize() * *radius;
                        for sign in [-1.0, 1.0] {
                            let p0 = o + sil_dir * sign + ax * t_min;
                            let p1 = o + sil_dir * sign + ax * t_max;
                            raw_segments_3d.push((p0, p1, HlrLineLayer::VisibleOutline, vec![f.face_id]));
                        }
                    }
                }
            }
        }

        // 2. Quantitative Invisibility (QI) segmentation: split edges at 2D crossings & midpoint
        //    ray-cast.
        type ProjectedSeg2D = (Point2<f64>, Point2<f64>, Point3<f64>, Point3<f64>, Vec<u32>);
        let mut projected_2d: Vec<ProjectedSeg2D> = Vec::new();
        for (p0, p1, _, adj) in raw_segments_3d {
            let (q0, _) = project_pt(p0);
            let (q1, _) = project_pt(p1);
            if (q1 - q0).norm() > 1e-4 {
                projected_2d.push((q0, q1, p0, p1, adj));
            }
        }

        let mut segments = Vec::new();
        for i in 0..projected_2d.len() {
            let (a0, a1, p0, p1, ref adj) = projected_2d[i];
            let mut ts = vec![0.0_f64, 1.0_f64];
            for (j, (b0, b1, _, _, _)) in projected_2d.iter().enumerate() {
                if i == j {
                    continue;
                }
                if let Some(t) = segment_2d_intersection_param(a0, a1, *b0, *b1) {
                    if t > 1e-3 && t < 1.0 - 1e-3 {
                        ts.push(t);
                    }
                }
            }
            ts.sort_by(|x, y| x.partial_cmp(y).unwrap());
            ts.dedup_by(|x, y| (*x - *y).abs() < 1e-3);

            for w in ts.windows(2) {
                let ta = w[0];
                let tb = w[1];
                if tb - ta < 1e-3 {
                    continue;
                }
                let tm = 0.5 * (ta + tb);
                let mid_3d = Point3::from(p0.coords * (1.0 - tm) + p1.coords * tm);
                let qi = compute_quantitative_invisibility(solid, mid_3d, view_dir, adj);
                let q_start = Point2::from(a0.coords * (1.0 - ta) + a1.coords * ta);
                let q_end = Point2::from(a0.coords * (1.0 - tb) + a1.coords * tb);
                segments.push(HlrSegment2D {
                    p1: q_start,
                    p2: q_end,
                    layer: if qi == 0 {
                        HlrLineLayer::VisibleOutline
                    } else {
                        HlrLineLayer::HiddenDashed
                    },
                    quantitative_invisibility: qi,
                });
            }
        }

        for (c0, c1) in center_axes {
            let (q0, _) = project_pt(c0);
            let (q1, _) = project_pt(c1);
            if (q1 - q0).norm() > 1e-4 {
                segments.push(HlrSegment2D {
                    p1: q0,
                    p2: q1,
                    layer: HlrLineLayer::CenterAxis,
                    quantitative_invisibility: 0,
                });
            }
        }

        // 3. Exact curved edges -> native 2D curves (register A11 fix). A rim circle stored as a
        //    single exact B-Rep edge (start == end) used to project to nothing (zero length in the
        //    segment path); here it becomes a CIRCLE / ELLIPSE (or a clean polyline fallback).
        let mut curves = extract_exact_curves_2d(solid, &basis);

        // Coincident curves (e.g. the near and far rim of a through hole project onto each other)
        // are merged, keeping the most visible style: a drawing must show the hole once.
        dedupe_curves(&mut curves);

        // 4. Bounds: straight segments + curve extents.
        let mut bmin = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut bmax = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut expand = |p: Point2<f64>| {
            bmin.x = bmin.x.min(p.x);
            bmin.y = bmin.y.min(p.y);
            bmax.x = bmax.x.max(p.x);
            bmax.y = bmax.y.max(p.y);
        };
        for s in &segments {
            expand(s.p1);
            expand(s.p2);
        }
        for c in &curves {
            for p in c.points_for_bbox() {
                expand(p);
            }
        }
        if !bmin.x.is_finite() {
            bmin = Point2::origin();
            bmax = Point2::origin();
        }

        HlrViewProjection {
            view,
            segments,
            curves,
            bbox_min: bmin,
            bbox_max: bmax,
        }
    }

    /// Generate 3-view (Front, Top, Right) + isometric engineering drawing in standard SVG format.
    ///
    /// The views share one scale and are projection-aligned (third-angle); exact curved edges are
    /// emitted as `<circle>` / `<ellipse>` / `<path>` elements (register A11).
    pub fn export_three_view_svg(solid: &BRepSolid) -> String {
        let layout = Self::three_view_layout(solid);
        let mut svg = String::with_capacity(16384);
        writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}" style="background:#0f172a">"#,
            A3_WIDTH_MM, A3_HEIGHT_MM, A3_WIDTH_MM, A3_HEIGHT_MM
        )
        .unwrap();
        for placed in &layout.views {
            writeln!(
                svg,
                r##"<text x="{:.1}" y="{:.1}" fill="#94a3b8" font-size="4" font-family="monospace">{}</text>"##,
                placed.origin.x,
                placed.origin.y + placed.sheet_height() + 6.0,
                placed.label
            )
            .unwrap();
            for curve in &placed.curves {
                write_svg_curve(&mut svg, placed, curve);
            }
            for seg in &placed.segments {
                let a = placed.to_sheet(seg.p1);
                let b = placed.to_sheet(seg.p2);
                let (stroke, width, dash) = match seg.layer {
                    HlrLineLayer::VisibleOutline => ("#f8fafc", "0.5", ""),
                    HlrLineLayer::HiddenDashed => ("#38bdf8", "0.25", r#" stroke-dasharray="2,1.5""#),
                    HlrLineLayer::CenterAxis => ("#f43f5e", "0.18", r#" stroke-dasharray="4,1,1,1""#),
                };
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="{}" stroke-width="{}"{} />"##,
                    a.x, a.y, b.x, b.y, stroke, width, dash
                )
                .unwrap();
            }
            // Cylinder axes are part of `segments` on the CENTER_AXIS layer.
        }
        writeln!(svg, "</svg>").unwrap();
        svg
    }

    /// Generate the 3-view (Front, Top, Right) engineering drawing as a DXF R2000 (AC1015)
    /// **subset** with ISO layers, third-angle projection alignment and native curved entities
    /// (see the DXF-subset note on [`AnalyticalHlrEngine`] for the exact group-code contract).
    pub fn export_three_view_dxf(solid: &BRepSolid) -> String {
        let layout = Self::three_view_layout(solid);
        let mut dxf = String::with_capacity(32768);
        write_dxf_preamble(&mut dxf);
        let mut handles = 0x100;
        for placed in &layout.views {
            for seg in &placed.segments {
                let a = placed.to_sheet(seg.p1);
                let b = placed.to_sheet(seg.p2);
                write_dxf_line(&mut dxf, layer_name(seg.layer), a, b, &mut handles);
            }
            for curve in &placed.curves {
                write_dxf_curve(&mut dxf, curve, placed, &mut handles);
            }
            write_dxf_text(
                &mut dxf,
                "DRAWING_LABELS",
                Point2::new(placed.origin.x, placed.origin.y + placed.sheet_height() + 6.0),
                &placed.label,
                3.0,
                0.0,
                &mut handles,
            );
        }
        write_dxf_end(&mut dxf);
        dxf
    }

    /// Generate an ANSI/ISO hatched cross-section view SVG sliced at the horizontal plane
    /// `Z = section_z_mm` (historical Z-normal-only entry point).
    ///
    /// A horizontal cut cannot show the depth/profile of a feature that runs along Z (seal groove,
    /// tie-rod ear, cooling fin tooth). Use [`AnalyticalHlrEngine::export_section_cut_svg_axis`]
    /// (axis index) or [`AnalyticalHlrEngine::export_section_cut_svg_plane`] (axis or arbitrary
    /// normal vector) to cut normal to the feature; the printed header then reports the actual
    /// plane (`X = …`, `Y = …` or the explicit normal) instead of a fixed horizontal `Z = …`.
    pub fn export_section_cut_svg(solid: &BRepSolid, section_z_mm: f64) -> String {
        Self::export_section_cut_svg_plane(solid, SectionPlane::z(section_z_mm), &[])
    }

    /// Generate a hatched cross-section view SVG cut normal to the coordinate axis `axis`
    /// (`0 = X`, `1 = Y`, `2 = Z`) at the signed position `offset_mm` on that axis.
    ///
    /// This is the drop-in replacement for [`AnalyticalHlrEngine::export_section_cut_svg`] when
    /// the feature being documented only shows in a vertical (X- or Y-normal) cut.
    pub fn export_section_cut_svg_axis(solid: &BRepSolid, axis: usize, offset_mm: f64) -> String {
        Self::export_section_cut_svg_plane(solid, SectionPlane::axis(axis, offset_mm), &[])
    }

    /// Generate a hatched cross-section view SVG cut by an arbitrary plane, annotating the cut
    /// profile with engineering dimensions (measured value + tolerance band).
    ///
    /// The cut geometry comes from [`AnalyticalHlrEngine::section_view_2d_plane`]: every triangle
    /// crossing the plane is intersected and the resulting 2D segments are chained into closed
    /// loops. Dimensions are **measured from that cut profile**, never taken from the caller:
    /// `dimensions` only declares the label, the tolerance band and which measured quantity is
    /// meant ([`SectionDimensionTarget`]). When `dimensions` is empty the two profile extents are
    /// printed (`PROFILE W`, `PROFILE H`) with the ISO 2768-m general tolerance for their size.
    /// A plane that misses the solid emits the header only — no invented geometry and no invented
    /// dimension.
    pub fn export_section_cut_svg_plane(
        solid: &BRepSolid,
        plane: SectionPlane,
        dimensions: &[SectionDimensionSpec],
    ) -> String {
        let view = Self::section_view_2d_plane(solid, plane);
        let has_geometry = !view.loops.is_empty() || !view.open_segments.is_empty();

        // Fit the cut profile into the 600 x 420 sheet leaving the same 60 mm bands the historical
        // writer used: a dimension row below the profile and a dimension column to its left.
        let (min_x, max_x, min_y, max_y) = if has_geometry {
            (view.bbox_min.x, view.bbox_max.x, view.bbox_min.y, view.bbox_max.y)
        } else {
            (0.0, 1.0, 0.0, 1.0)
        };
        let dx = (max_x - min_x).max(1.0);
        let dy = (max_y - min_y).max(1.0);
        let scale = (480.0 / dx).min(300.0 / dy);
        let ox = 60.0 + (480.0 - dx * scale) * 0.5;
        let oy = 60.0 + (300.0 - dy * scale) * 0.5;
        let to_svg = |p: [f64; 2]| -> (f64, f64) { (ox + (p[0] - min_x) * scale, oy + (max_y - p[1]) * scale) };

        let mut svg = String::with_capacity(4096);
        writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 420" width="600" height="420" style="background:#0f172a">"#
        )
        .unwrap();
        writeln!(
            svg,
            r##"<defs><pattern id="ansi31" width="8" height="8" patternTransform="rotate(45)" patternUnits="userSpaceOnUse"><line x1="0" y1="0" x2="0" y2="8" stroke="#38bdf8" stroke-width="1.2"/></pattern></defs>"##
        )
        .unwrap();
        writeln!(
            svg,
            r##"<text x="20" y="28" fill="#e2e8f0" font-size="14" font-family="monospace">{}</text>"##,
            section_view_header(plane, view.loops.len())
        )
        .unwrap();
        if !has_geometry {
            writeln!(svg, "</svg>").unwrap();
            return svg;
        }

        if !view.loops.is_empty() {
            let mut d_attr = String::new();
            for lp in &view.loops {
                for (k, &pt) in lp.iter().enumerate() {
                    let (sx, sy) = to_svg([pt.x, pt.y]);
                    if k == 0 {
                        write!(d_attr, "M{:.2},{:.2} ", sx, sy).unwrap();
                    } else {
                        write!(d_attr, "L{:.2},{:.2} ", sx, sy).unwrap();
                    }
                }
                d_attr.push_str("Z ");
            }
            writeln!(
                svg,
                r##"<path d="{}" fill="url(#ansi31)" fill-rule="evenodd" stroke="#f8fafc" stroke-width="2"/>"##,
                d_attr.trim_end()
            )
            .unwrap();
        }
        for (a, b) in &view.open_segments {
            let (x1, y1) = to_svg([a.x, a.y]);
            let (x2, y2) = to_svg([b.x, b.y]);
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="#f8fafc" stroke-width="1.8"/>"##,
                x1, y1, x2, y2
            )
            .unwrap();
        }

        // Engineering dimensions. A dimension is only ever emitted for a quantity measured on the
        // cut profile; a requested feature span that is not present in this cut is skipped.
        let points = section_profile_points(&view);
        let u_levels = section_constant_levels(&view, false);
        let v_levels = section_constant_levels(&view, true);
        let geom_bottom = oy + dy * scale;
        let geom_left = ox;
        let mut resolved: Vec<ResolvedSectionDimension> = Vec::new();
        for spec in dimensions {
            if resolved.len() >= MAX_SECTION_DIMENSIONS {
                break;
            }
            if let Some(dim) = resolve_section_dimension(spec, &view, &points, &u_levels, &v_levels) {
                resolved.push(dim);
            }
        }
        // The two profile extents are the fallback: a delivered section SVG must carry a measured
        // value with a tolerance band, so the writer adds them with the ISO 2768-m general band
        // unless the caller already declared that extent.
        let mut default_tolerance_used = false;
        if !resolved
            .iter()
            .any(|d| matches!(d.target, SectionDimensionTarget::WidthU))
        {
            let spec = SectionDimensionSpec::new(
                "PROFILE W",
                SectionDimensionTarget::WidthU,
                iso_2768_m_tolerance(max_x - min_x),
            );
            if let Some(dim) = resolve_section_dimension(&spec, &view, &points, &u_levels, &v_levels) {
                default_tolerance_used = true;
                resolved.push(dim);
            }
        }
        if !resolved
            .iter()
            .any(|d| matches!(d.target, SectionDimensionTarget::HeightV))
        {
            let spec = SectionDimensionSpec::new(
                "PROFILE H",
                SectionDimensionTarget::HeightV,
                iso_2768_m_tolerance(max_y - min_y),
            );
            if let Some(dim) = resolve_section_dimension(&spec, &view, &points, &u_levels, &v_levels) {
                default_tolerance_used = true;
                resolved.push(dim);
            }
        }
        if default_tolerance_used {
            writeln!(
                svg,
                r##"<text x="20" y="42" fill="#94a3b8" font-size="9" font-family="monospace">UNDIMENSIONED TOLERANCES: ISO 2768-m</text>"##
            )
            .unwrap();
        }
        resolved.truncate(MAX_SECTION_DIMENSIONS);
        let mut row_h = 0usize;
        let mut row_v = 0usize;
        for dim in &resolved {
            let row = if dim.horizontal { row_h } else { row_v };
            if row <= MAX_SECTION_DIMENSION_ROWS {
                write_section_dimension_svg(&mut svg, dim, row, geom_bottom, geom_left, &to_svg);
            }
            if dim.horizontal {
                row_h += 1;
            } else {
                row_v += 1;
            }
        }

        writeln!(svg, "</svg>").unwrap();
        svg
    }

    /// Extract one planar section of the solid as exact 2D geometry.
    ///
    /// `axis` is the cut-plane normal (0 = X, 1 = Y, 2 = Z) and `offset_mm` its signed position on
    /// that axis. The returned loops are closed contour polylines in view-local millimetres using
    /// the standard view basis of that axis (Z-section -> top-view coordinates, Y-section ->
    /// front-view coordinates, X-section -> right-view coordinates).
    ///
    /// This is the historical axis-only entry point; it delegates to
    /// [`AnalyticalHlrEngine::section_view_2d_plane`] so a caller can cut normal to any axis (or
    /// along an arbitrary normal vector) when the feature only shows in that plane.
    pub fn section_view_2d(solid: &BRepSolid, axis: usize, offset_mm: f64) -> SectionView2D {
        Self::section_view_2d_plane(solid, SectionPlane::axis(axis, offset_mm))
    }

    /// Extract one planar section of the solid cut by `plane` as exact 2D geometry.
    ///
    /// The loops are closed contour polylines in the plane's local millimetre coordinates:
    /// `u` along [`ViewBasis::right`] and `v` along [`ViewBasis::up`]. For the axis-aligned planes
    /// the coordinates are exactly the historical ones (`Z`-normal -> `(X, Y)`, `Y`-normal ->
    /// `(X, Z)`, `X`-normal -> `(Y, Z)`), so the two entry points agree; a general normal produces
    /// an orthonormal in-plane basis whose `v` axis is the section view's vertical direction.
    pub fn section_view_2d_plane(solid: &BRepSolid, plane: SectionPlane) -> SectionView2D {
        let slice = slice_solid_plane(solid, plane);
        let basis = section_plane_view_basis(plane.normal);
        let loops: Vec<Vec<Point2<f64>>> = slice
            .loops
            .iter()
            .map(|lp| lp.iter().map(|&p| Point2::new(p[0], p[1])).collect())
            .collect();
        let open_segments: Vec<(Point2<f64>, Point2<f64>)> = slice
            .open_segments
            .iter()
            .map(|&(a, b)| (Point2::new(a[0], a[1]), Point2::new(b[0], b[1])))
            .collect();
        let (mut bmin, mut bmax) = (
            Point2::new(f64::INFINITY, f64::INFINITY),
            Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for p in loops.iter().flatten() {
            bmin.x = bmin.x.min(p.x);
            bmin.y = bmin.y.min(p.y);
            bmax.x = bmax.x.max(p.x);
            bmax.y = bmax.y.max(p.y);
        }
        for (a, b) in &open_segments {
            for p in [a, b] {
                bmin.x = bmin.x.min(p.x);
                bmin.y = bmin.y.min(p.y);
                bmax.x = bmax.x.max(p.x);
                bmax.y = bmax.y.max(p.y);
            }
        }
        if !bmin.x.is_finite() {
            bmin = Point2::origin();
            bmax = Point2::origin();
        }
        SectionView2D {
            axis: plane.axis_index().unwrap_or(plane.dominant_axis()),
            offset_mm: plane.offset_mm,
            normal: plane.normal,
            basis,
            loops,
            open_segments,
            bbox_min: bmin,
            bbox_max: bmax,
        }
    }

    /// Lay out the front / right / top orthographic views plus an isometric view on an A3 sheet
    /// with a shared, standard scale and third-angle projection alignment.
    pub fn three_view_layout(solid: &BRepSolid) -> ThreeViewLayout {
        let front = Self::project_view(solid, OrthoProjectionView::Front);
        let right = Self::project_view(solid, OrthoProjectionView::Right);
        let top = Self::project_view(solid, OrthoProjectionView::Top);
        let iso = Self::project_with_basis(
            solid,
            OrthoProjectionView::Iso,
            ViewBasis::for_view(OrthoProjectionView::Iso),
        );
        Self::layout_views(vec![front, right, top, iso])
    }

    /// Lay out already-projected views. The first three are assumed to be front / right / top.
    pub fn layout_views(views: Vec<HlrViewProjection>) -> ThreeViewLayout {
        layout_projected_views(views)
    }

    /// Lay out already-projected views in third-angle projection (TOP above FRONT) and reserve the
    /// upper-row slot for a section view of the given view-local size in millimetres.
    pub fn layout_views_with_section(
        views: Vec<HlrViewProjection>,
        section_size_mm: Option<(f64, f64)>,
    ) -> ThreeViewLayout {
        layout_projected_views_with_section(views, section_size_mm)
    }
}

// ---------------------------------------------------------------------------
// Section slice extraction
// ---------------------------------------------------------------------------

/// Orientation and position of a section cut plane.
///
/// The plane is `{ p : dot(p, normal) == offset_mm }` with `normal` normalised by the
/// constructors. A plane is created either from a coordinate axis (0 = X, 1 = Y, 2 = Z, the same
/// encoding as `DrawingSpec.section_axis`) or from an explicit normal vector when a feature is
/// only exposed by an oblique cut.
///
/// This is the fix for the "horizontal Z cut cannot show a Z-depth feature" defect: a seal groove,
/// tie-rod ear or cooling-fin tooth must be cut by a plane **normal** to the feature, so the cut
/// profile shows its depth/profile (`Z` runs inside a vertical plane).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SectionPlane {
    /// Unit cut-plane normal (constructors normalise it; kept public so callers can inspect it).
    pub normal: [f64; 3],
    /// Signed plane position along `normal`: a point `p` lies on the plane when
    /// `dot(p, normal) == offset_mm`.
    pub offset_mm: f64,
}

impl SectionPlane {
    /// Cut plane normal to a coordinate axis: `0 = X`, `1 = Y`, `2 = Z`.
    pub fn axis(axis: usize, offset_mm: f64) -> Self {
        let mut normal = [0.0, 0.0, 0.0];
        normal[axis.min(2)] = 1.0;
        Self { normal, offset_mm }
    }

    /// Cut plane normal to +X (`offset_mm` is the world X coordinate of the plane).
    pub fn x(offset_mm: f64) -> Self {
        Self::axis(0, offset_mm)
    }

    /// Cut plane normal to +Y (`offset_mm` is the world Y coordinate of the plane).
    pub fn y(offset_mm: f64) -> Self {
        Self::axis(1, offset_mm)
    }

    /// Cut plane normal to +Z (`offset_mm` is the world Z coordinate of the plane).
    pub fn z(offset_mm: f64) -> Self {
        Self::axis(2, offset_mm)
    }

    /// Cut plane with an explicit (not necessarily axis-aligned) normal.
    ///
    /// The normal is normalised; a zero or non-finite normal is refused because it does not define
    /// a plane.
    pub fn from_normal(normal: [f64; 3], offset_mm: f64) -> Result<Self, String> {
        let vector = Vector3::from(normal);
        let norm = vector.norm();
        if !norm.is_finite() || norm <= 1e-12 {
            return Err(format!(
                "section plane normal {normal:?} is degenerate; a cut plane needs a non-zero finite normal"
            ));
        }
        let unit = vector / norm;
        Ok(Self {
            normal: [unit.x, unit.y, unit.z],
            offset_mm,
        })
    }

    /// `Some(axis)` when the normal is exactly `+X` / `+Y` / `+Z` (an axis-aligned cut plane and
    /// `offset_mm` is therefore a world coordinate of that axis).
    pub fn axis_index(&self) -> Option<usize> {
        self.normal.iter().enumerate().find_map(|(axis, component)| {
            let along_axis = (*component - 1.0).abs() <= 1e-9;
            let orthogonal = self
                .normal
                .iter()
                .enumerate()
                .all(|(other, other_component)| other == axis || other_component.abs() <= 1e-9);
            (along_axis && orthogonal).then_some(axis)
        })
    }

    /// Index of the normal component with the largest magnitude (0 = X, 1 = Y, 2 = Z).
    pub fn dominant_axis(&self) -> usize {
        let mut axis = 0usize;
        let mut best = -1.0_f64;
        for (index, component) in self.normal.iter().enumerate() {
            let magnitude = component.abs();
            if magnitude > best {
                best = magnitude;
                axis = index;
            }
        }
        axis
    }
}

/// Which measured quantity of a cut profile an engineering dimension annotates.
///
/// Values are always **measured from the cut geometry**; a target that does not exist in the cut
/// (e.g. a feature span on a plane that misses the feature) is skipped by the writer, never
/// replaced by a nominal value.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SectionDimensionTarget {
    /// Horizontal extent of the whole cut profile (the section `u` axis).
    WidthU,
    /// Vertical extent of the whole cut profile (the section `v` axis).
    HeightV,
    /// Distance between two cut levels perpendicular to the `u` axis, e.g. a groove width:
    /// `from_mm` / `to_mm` are absolute `u` coordinates of the two levels.
    SpanU { from_mm: f64, to_mm: f64 },
    /// Distance between two cut levels perpendicular to the `v` axis, e.g. a seal-groove depth, a
    /// tie-rod ear thickness or a cooling-fin tooth height: `from_mm` / `to_mm` are absolute `v`
    /// coordinates of the two levels.
    SpanV { from_mm: f64, to_mm: f64 },
}

/// One engineering dimension to print on a section view: the label, the measured target and the
/// manufacturing tolerance band that is printed next to the measured value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SectionDimensionSpec {
    /// Text printed in front of the value (e.g. `seal groove depth`). It must not start with
    /// `SECTION ` because that prefix marks the view header line.
    pub label: String,
    /// Which measured quantity of the cut profile is dimensioned.
    pub target: SectionDimensionTarget,
    /// Tolerance band printed with the measured value (`4.0 ±0.1`).
    pub tolerance: DimensionTolerance,
}

impl SectionDimensionSpec {
    pub fn new(label: impl Into<String>, target: SectionDimensionTarget, tolerance: DimensionTolerance) -> Self {
        Self {
            label: label.into(),
            target,
            tolerance,
        }
    }
}

/// ISO 2768-m general linear tolerance band for a dimension of `size_mm`.
///
/// Used as the fallback band for the profile extents a section view prints when the caller does
/// not declare a tolerance: the SVG then states `UNDIMENSIONED TOLERANCES: ISO 2768-m`, so the
/// printed band is a real standard class rather than an invented number.
pub fn iso_2768_m_tolerance(size_mm: f64) -> DimensionTolerance {
    let deviation = if size_mm <= 6.0 {
        0.1
    } else if size_mm <= 30.0 {
        0.2
    } else if size_mm <= 120.0 {
        0.3
    } else if size_mm <= 400.0 {
        0.5
    } else {
        0.8
    };
    DimensionTolerance::symmetric(deviation)
}

fn default_section_normal() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionView2D {
    /// Dominant normal axis (0 = X, 1 = Y, 2 = Z); for an axis-aligned plane this is the exact
    /// cut normal axis.
    pub axis: usize,
    /// Signed position of the plane along its normal (a world coordinate for an axis-aligned
    /// plane).
    pub offset_mm: f64,
    /// Unit cut-plane normal actually used.
    #[serde(default = "default_section_normal")]
    pub normal: [f64; 3],
    pub basis: ViewBasis,
    pub loops: Vec<Vec<Point2<f64>>>,
    pub open_segments: Vec<(Point2<f64>, Point2<f64>)>,
    pub bbox_min: Point2<f64>,
    pub bbox_max: Point2<f64>,
}

struct SliceResult {
    loops: Vec<Vec<[f64; 2]>>,
    open_segments: Vec<([f64; 2], [f64; 2])>,
}

/// Orthonormal in-plane basis `(u, v)` of a cut plane.
///
/// Axis-aligned normals reproduce the historical section coordinates exactly (`X`-normal ->
/// `(Y, Z)`, `Y`-normal -> `(X, Z)`, `Z`-normal -> `(X, Y)`), which keeps the old
/// `section_view_2d(solid, axis, offset)` output unchanged; an oblique normal gets the world axis
/// least aligned with it projected into the plane.
fn section_plane_basis(normal: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let raw = Vector3::from(normal);
    let norm = raw.norm();
    let n = if norm > 1e-12 { raw / norm } else { Vector3::z() };
    let mut dominant = 0usize;
    let mut best = 0.0_f64;
    for (index, component) in n.iter().enumerate() {
        let magnitude = component.abs();
        if magnitude > best {
            best = magnitude;
            dominant = index;
        }
    }
    if best > 1.0 - 1e-9 {
        return match dominant {
            0 => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            1 => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            _ => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        };
    }
    let mut least = f64::INFINITY;
    let mut axis = 0usize;
    for (index, component) in n.iter().enumerate() {
        let magnitude = component.abs();
        if magnitude < least {
            least = magnitude;
            axis = index;
        }
    }
    let mut seed = Vector3::zeros();
    seed[axis] = 1.0;
    let u = (seed - n * n.dot(&seed)).normalize();
    let v = n.cross(&u).normalize();
    ([u.x, u.y, u.z], [v.x, v.y, v.z])
}

/// Camera basis of a section plane: `right` / `up` are the in-plane axes and `view_dir` keeps the
/// documented invariant `up = right x view_dir`.
fn section_plane_view_basis(normal: [f64; 3]) -> ViewBasis {
    let (right, up) = section_plane_basis(normal);
    let raw = Vector3::from(normal);
    let n = if raw.norm() > 1e-12 {
        raw.normalize()
    } else {
        Vector3::z()
    };
    let right_v = Vector3::from(right);
    let up_v = Vector3::from(up);
    let view_dir = if right_v.cross(&up_v).dot(&n) >= 0.0 { -n } else { n };
    ViewBasis {
        view_dir: [view_dir.x, view_dir.y, view_dir.z],
        right,
        up,
    }
}

/// Intersect the triangle mesh with `plane` and chain the resulting 2D segments into closed loops
/// (even-odd hatchable) plus open segments. Segment coordinates are in the plane's `(u, v)` basis.
fn slice_solid_plane(solid: &BRepSolid, plane: SectionPlane) -> SliceResult {
    let raw_normal = Vector3::from(plane.normal);
    let normal = if raw_normal.norm() > 1e-12 {
        raw_normal.normalize()
    } else {
        Vector3::z()
    };
    let (u_axis, v_axis) = section_plane_basis(plane.normal);
    let u_axis = Vector3::from(u_axis);
    let v_axis = Vector3::from(v_axis);
    let offset = plane.offset_mm;
    let mut raw_segments: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for face in &solid.faces {
        for triangle in &face.triangles {
            let points = [
                solid.vertices[triangle[0]],
                solid.vertices[triangle[1]],
                solid.vertices[triangle[2]],
            ];
            let mut signed = [0.0_f64; 3];
            for (index, point) in points.iter().enumerate() {
                signed[index] = Vector3::from(*point).dot(&normal) - offset;
                // Offset vertices sitting exactly on the slice plane consistently to +eps so a
                // vertex-on-plane triangle still yields one crossing pair (historical behaviour).
                if signed[index].abs() < 1e-7 {
                    signed[index] = 1e-7;
                }
            }
            let mut hits: Vec<[f64; 2]> = Vec::with_capacity(2);
            for &(i, j) in &[(0usize, 1usize), (1, 2), (2, 0)] {
                if (signed[i] > 0.0) != (signed[j] > 0.0) {
                    let t = signed[i] / (signed[i] - signed[j]);
                    let start = Vector3::from(points[i]);
                    let end = Vector3::from(points[j]);
                    let crossing = start + (end - start) * t;
                    hits.push([crossing.dot(&u_axis), crossing.dot(&v_axis)]);
                }
            }
            if hits.len() == 2 {
                let dx = hits[1][0] - hits[0][0];
                let dy = hits[1][1] - hits[0][1];
                if dx * dx + dy * dy > 1e-10 {
                    raw_segments.push((hits[0], hits[1]));
                }
            }
        }
    }
    chain_slice_segments(raw_segments)
}

/// Chain unordered 2D intersection segments into closed contours (even-odd hatchable) plus open
/// segments.
fn chain_slice_segments(raw_segments: Vec<([f64; 2], [f64; 2])>) -> SliceResult {
    let tol_sq = 1e-4;
    let mut used = vec![false; raw_segments.len()];
    let mut loops: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut open_segments: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for start_idx in 0..raw_segments.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let (s0, s1) = raw_segments[start_idx];
        let mut chain = vec![s0, s1];
        loop {
            let tail = *chain.last().unwrap();
            let head = chain[0];
            if chain.len() >= 3 && dist2_2d(tail, head) <= tol_sq {
                break;
            }
            let mut found: Option<(usize, [f64; 2])> = None;
            for idx in 0..raw_segments.len() {
                if used[idx] {
                    continue;
                }
                let (a, b) = raw_segments[idx];
                if dist2_2d(tail, a) <= tol_sq {
                    found = Some((idx, b));
                    break;
                }
                if dist2_2d(tail, b) <= tol_sq {
                    found = Some((idx, a));
                    break;
                }
            }
            if let Some((idx, next_pt)) = found {
                used[idx] = true;
                chain.push(next_pt);
            } else {
                break;
            }
        }
        if chain.len() >= 3 && dist2_2d(*chain.last().unwrap(), chain[0]) <= tol_sq {
            chain.pop();
            loops.push(chain);
        } else {
            for w in chain.windows(2) {
                open_segments.push((w[0], w[1]));
            }
        }
    }
    SliceResult { loops, open_segments }
}

// ---------------------------------------------------------------------------
// Section view dimension annotation
// ---------------------------------------------------------------------------

/// Hard cap on the number of dimensions printed on one section view (a section sheet documents the
/// cut profile, it is not a fully dimensioned part drawing).
const MAX_SECTION_DIMENSIONS: usize = 4;
/// Hard cap on the per-orientation dimension rows, so every dimension line + text stays inside the
/// 600 x 420 section sheet.
const MAX_SECTION_DIMENSION_ROWS: usize = 2;
/// Tolerance used when snapping a requested feature level onto a level that the cut actually
/// produced.
const SECTION_LEVEL_SNAP_MM: f64 = 0.25;

/// One resolved (measured) dimension of a section view, ready to be drawn.
struct ResolvedSectionDimension {
    target: SectionDimensionTarget,
    label: String,
    value_mm: f64,
    tolerance: DimensionTolerance,
    /// `true` = drawn as a horizontal dimension under the profile, `false` = vertical column left.
    horizontal: bool,
    /// Measured `u` (horizontal) or `v` (vertical) coordinate of the first measured level.
    from: f64,
    /// Measured `u` (horizontal) or `v` (vertical) coordinate of the second measured level.
    to: f64,
    /// Plane point the first extension line starts from.
    p_from: Point2<f64>,
    /// Plane point the second extension line starts from.
    p_to: Point2<f64>,
}

/// Axis letter of a cut-plane normal axis (`0 = X`, `1 = Y`, `2 = Z`).
fn section_axis_letter(axis: usize) -> &'static str {
    match axis {
        0 => "X",
        1 => "Y",
        _ => "Z",
    }
}

/// Header line of a section SVG: reports the actual cutting plane so a reader can verify the
/// feature is cut normally (an X/Y-normal cut must not claim a horizontal `Z = …` plane).
fn section_view_header(plane: SectionPlane, loop_count: usize) -> String {
    if let Some(axis) = plane.axis_index() {
        format!(
            "SECTION A-A ({} = {:.2} mm) [{} loops]",
            section_axis_letter(axis),
            plane.offset_mm,
            loop_count
        )
    } else {
        format!(
            "SECTION A-A (CUT NORMAL {:.3},{:.3},{:.3} @ {:.2} mm) [{} loops]",
            plane.normal[0], plane.normal[1], plane.normal[2], plane.offset_mm, loop_count
        )
    }
}

/// Print a measured section value with at least one decimal (`4.0`, `18.0`, `322.0`, `6.55`).
fn format_section_dimension_value(value_mm: f64) -> String {
    let rounded = (value_mm * 100.0).round() / 100.0;
    let text = format!("{rounded:.2}");
    let trimmed = text.trim_end_matches('0');
    if trimmed.ends_with('.') {
        format!("{trimmed}0")
    } else {
        trimmed.to_string()
    }
}

/// Engineering dimension text: `4.0 ±0.1`. An asymmetric band has no `±` glyph, so the unit is
/// appended instead (`4.0 +0.05/0 mm`) to keep the text recognisable as a dimension.
fn section_dimension_text(value_mm: f64, tolerance: DimensionTolerance) -> String {
    let value = format_section_dimension_value(value_mm);
    if tolerance.is_symmetric() {
        format!("{value} {}", tolerance.format_text())
    } else {
        format!("{value} {} mm", tolerance.format_text())
    }
}

/// All distinct points of the cut profile (closed-loop vertices plus open-segment endpoints).
fn section_profile_points(view: &SectionView2D) -> Vec<Point2<f64>> {
    let mut points: Vec<Point2<f64>> = view.loops.iter().flatten().copied().collect();
    for (a, b) in &view.open_segments {
        points.push(*a);
        points.push(*b);
    }
    points
}

/// Coordinates of the cut levels perpendicular to one in-plane axis.
///
/// A cut segment that is exactly constant in the other coordinate comes from a model face
/// perpendicular to the requested axis (e.g. the flat bottom of a seal groove for `v` levels), so
/// the levels are real feature planes of the section, not tessellation noise.
fn section_constant_levels(view: &SectionView2D, constant_v: bool) -> Vec<f64> {
    let mut levels: Vec<f64> = Vec::new();
    {
        let mut visit = |a: Point2<f64>, b: Point2<f64>| {
            let (constant_a, constant_b) = if constant_v { (a.y, b.y) } else { (a.x, b.x) };
            let (span_a, span_b) = if constant_v { (a.x, b.x) } else { (a.y, b.y) };
            if (constant_a - constant_b).abs() <= 1e-9 && (span_a - span_b).abs() > 1e-6 {
                levels.push((constant_a + constant_b) * 0.5);
            }
        };
        for contour in &view.loops {
            for window in contour.windows(2) {
                visit(window[0], window[1]);
            }
            if let (Some(first), Some(last)) = (contour.first(), contour.last()) {
                visit(*last, *first);
            }
        }
        for (a, b) in &view.open_segments {
            visit(*a, *b);
        }
    }
    levels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    levels.dedup_by(|a, b| (*a - *b).abs() <= 1e-6);
    levels
}

/// Snap a caller-declared level onto a level the cut actually produced (within `tolerance_mm`).
fn section_snap_level(levels: &[f64], requested: f64, tolerance_mm: f64) -> Option<f64> {
    let mut best: Option<(f64, f64)> = None;
    for &level in levels {
        let delta = (level - requested).abs();
        if delta > tolerance_mm {
            continue;
        }
        let better = match best {
            None => true,
            Some((best_delta, _)) => delta < best_delta,
        };
        if better {
            best = Some((delta, level));
        }
    }
    best.map(|(_, level)| level)
}

/// Profile point with `u == target_u` (the lowest-`v` one, so the extension line drops below the
/// profile instead of crossing through it).
fn section_point_at_u(points: &[Point2<f64>], target_u: f64, lowest_v: bool) -> Option<Point2<f64>> {
    let mut best: Option<Point2<f64>> = None;
    for &point in points {
        if (point.x - target_u).abs() > 1e-6 {
            continue;
        }
        let better = match best {
            None => true,
            Some(current) => {
                if lowest_v {
                    point.y < current.y
                } else {
                    point.y > current.y
                }
            }
        };
        if better {
            best = Some(point);
        }
    }
    best
}

/// Profile point with `v == target_v` (the leftmost one, so the extension line runs left towards
/// the dimension column without crossing the profile).
fn section_point_at_v(points: &[Point2<f64>], target_v: f64, leftmost_u: bool) -> Option<Point2<f64>> {
    let mut best: Option<Point2<f64>> = None;
    for &point in points {
        if (point.y - target_v).abs() > 1e-6 {
            continue;
        }
        let better = match best {
            None => true,
            Some(current) => {
                if leftmost_u {
                    point.x < current.x
                } else {
                    point.x > current.x
                }
            }
        };
        if better {
            best = Some(point);
        }
    }
    best
}

/// Measure one requested dimension on the cut profile. Returns `None` when the requested quantity
/// is not present in this cut (a missed feature must not produce a fabricated dimension).
fn resolve_section_dimension(
    spec: &SectionDimensionSpec,
    view: &SectionView2D,
    points: &[Point2<f64>],
    u_levels: &[f64],
    v_levels: &[f64],
) -> Option<ResolvedSectionDimension> {
    match spec.target {
        SectionDimensionTarget::WidthU => {
            let (from, to) = (view.bbox_min.x, view.bbox_max.x);
            Some(ResolvedSectionDimension {
                target: spec.target,
                label: spec.label.clone(),
                value_mm: to - from,
                tolerance: spec.tolerance,
                horizontal: true,
                from,
                to,
                p_from: section_point_at_u(points, from, true)?,
                p_to: section_point_at_u(points, to, true)?,
            })
        }
        SectionDimensionTarget::HeightV => {
            let (from, to) = (view.bbox_min.y, view.bbox_max.y);
            Some(ResolvedSectionDimension {
                target: spec.target,
                label: spec.label.clone(),
                value_mm: to - from,
                tolerance: spec.tolerance,
                horizontal: false,
                from,
                to,
                p_from: section_point_at_v(points, from, true)?,
                p_to: section_point_at_v(points, to, true)?,
            })
        }
        SectionDimensionTarget::SpanU { from_mm, to_mm } => {
            let from = section_snap_level(u_levels, from_mm, SECTION_LEVEL_SNAP_MM)?;
            let to = section_snap_level(u_levels, to_mm, SECTION_LEVEL_SNAP_MM)?;
            if (to - from).abs() <= 1e-6 {
                return None;
            }
            Some(ResolvedSectionDimension {
                target: spec.target,
                label: spec.label.clone(),
                value_mm: (to - from).abs(),
                tolerance: spec.tolerance,
                horizontal: true,
                from,
                to,
                p_from: section_point_at_u(points, from, true)?,
                p_to: section_point_at_u(points, to, true)?,
            })
        }
        SectionDimensionTarget::SpanV { from_mm, to_mm } => {
            let from = section_snap_level(v_levels, from_mm, SECTION_LEVEL_SNAP_MM)?;
            let to = section_snap_level(v_levels, to_mm, SECTION_LEVEL_SNAP_MM)?;
            if (to - from).abs() <= 1e-6 {
                return None;
            }
            Some(ResolvedSectionDimension {
                target: spec.target,
                label: spec.label.clone(),
                value_mm: (to - from).abs(),
                tolerance: spec.tolerance,
                horizontal: false,
                from,
                to,
                p_from: section_point_at_v(points, from, true)?,
                p_to: section_point_at_v(points, to, true)?,
            })
        }
    }
}

/// Draw one dimension on the section sheet: extension lines from the measured profile points, the
/// dimension line with two arrowheads and the `label value ±tolerance` text.
///
/// `row` is the stacking index per orientation; a horizontal dimension sits `20 + 10 * row` mm
/// below the profile and a vertical one `22 + 10 * row` mm left of it, which keeps every primitive
/// inside the `0 0 600 420` viewBox.
fn write_section_dimension_svg(
    svg: &mut String,
    dim: &ResolvedSectionDimension,
    row: usize,
    geom_bottom: f64,
    geom_left: f64,
    to_svg: &impl Fn([f64; 2]) -> (f64, f64),
) {
    let (from_x, from_y) = to_svg([dim.p_from.x, dim.p_from.y]);
    let (to_x, to_y) = to_svg([dim.p_to.x, dim.p_to.y]);
    let text = format!("{} {}", dim.label, section_dimension_text(dim.value_mm, dim.tolerance));
    let stroke = "#f87171";
    if dim.horizontal {
        let y_dim = geom_bottom + 20.0 + 10.0 * row as f64;
        let x0 = to_svg([dim.from, 0.0]).0;
        let x1 = to_svg([dim.to, 0.0]).0;
        let (left, right) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        for (extension_x, point_y) in [(from_x, from_y), (to_x, to_y)] {
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.35"/>"##,
                extension_x,
                point_y,
                extension_x,
                y_dim + 3.0,
                stroke
            )
            .unwrap();
        }
        writeln!(
            svg,
            r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.45"/>"##,
            left, y_dim, right, y_dim, stroke
        )
        .unwrap();
        for (tip, inward) in [(left, 1.0_f64), (right, -1.0_f64)] {
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.45"/>"##,
                tip,
                y_dim,
                tip + inward * 3.0,
                y_dim - 1.2,
                stroke
            )
            .unwrap();
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.45"/>"##,
                tip,
                y_dim,
                tip + inward * 3.0,
                y_dim + 1.2,
                stroke
            )
            .unwrap();
        }
        writeln!(
            svg,
            r##"<text x="{:.2}" y="{:.2}" fill="#fca5a5" font-size="4" font-family="monospace" text-anchor="middle">{}</text>"##,
            (left + right) * 0.5,
            y_dim - 2.0,
            text
        )
        .unwrap();
    } else {
        let x_dim = geom_left - 22.0 - 10.0 * row as f64;
        let y0 = to_svg([0.0, dim.from]).1;
        let y1 = to_svg([0.0, dim.to]).1;
        let (top, bottom) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        for (point_x, extension_y) in [(from_x, from_y), (to_x, to_y)] {
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.35"/>"##,
                point_x,
                extension_y,
                x_dim - 3.0,
                extension_y,
                stroke
            )
            .unwrap();
        }
        writeln!(
            svg,
            r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.45"/>"##,
            x_dim, top, x_dim, bottom, stroke
        )
        .unwrap();
        for (tip, inward) in [(top, 1.0_f64), (bottom, -1.0_f64)] {
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.45"/>"##,
                x_dim,
                tip,
                x_dim - 1.2,
                tip + inward * 3.0,
                stroke
            )
            .unwrap();
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="0.45"/>"##,
                x_dim,
                tip,
                x_dim + 1.2,
                tip + inward * 3.0,
                stroke
            )
            .unwrap();
        }
        let text_y = (top + bottom) * 0.5;
        writeln!(
            svg,
            r##"<text x="{:.2}" y="{:.2}" fill="#fca5a5" font-size="4" font-family="monospace" text-anchor="middle" transform="rotate(-90 {:.2} {:.2})">{}</text>"##,
            x_dim - 3.5,
            text_y,
            x_dim - 3.5,
            text_y,
            text
        )
        .unwrap();
    }
}

// ---------------------------------------------------------------------------
// Exact curved-edge recovery
// ---------------------------------------------------------------------------

/// Fit a centered 2D ellipse (or circle) to projected samples of a closed exact curve.
///
/// The samples of a closed planar conic (a projected 3D circle/ellipse is always a 2D ellipse)
/// satisfy `A x^2 + B x y + C y^2 = 1` in centered coordinates; three least-squares unknowns are
/// enough. The conic matrix `[[A, B/2], [B/2, C]]` has semi-axis lengths `1/sqrt(lambda_i)` along
/// its eigenvectors. A collinear (edge-on) projection has no positive-definite conic and falls back
/// to a straight polyline instead of a wrong circle.
///
/// Returns `(center, semi_major, semi_minor, rotation_rad_of_major_axis)`.
fn fit_closed_curve_2d(points: &[Point2<f64>]) -> Option<(Point2<f64>, f64, f64, f64)> {
    if points.len() < 8 {
        return None;
    }
    let n = points.len() as f64;
    let mut c = Vector2::zeros();
    for p in points {
        c += p.coords;
    }
    c /= n;
    if !c.x.is_finite() || !c.y.is_finite() {
        return None;
    }
    let (mut a11, mut a12, mut a13, mut a22, mut a23, mut a33) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut b1, mut b2, mut b3) = (0.0, 0.0, 0.0);
    for p in points {
        let x = p.x - c.x;
        let y = p.y - c.y;
        let (x2, xy, y2) = (x * x, x * y, y * y);
        a11 += x2 * x2;
        a12 += x2 * xy;
        a13 += x2 * y2;
        a22 += xy * xy;
        a23 += xy * y2;
        a33 += y2 * y2;
        b1 += x2;
        b2 += xy;
        b3 += y2;
    }
    let a = nalgebra::Matrix3::new(a11, a12, a13, a12, a22, a23, a13, a23, a33);
    let rhs = nalgebra::Vector3::new(b1, b2, b3);
    let sol = a.lu().solve(&rhs)?;
    let (qa, qb, qc) = (sol.x, sol.y, sol.z);
    let m = nalgebra::Matrix2::new(qa, qb * 0.5, qb * 0.5, qc);
    let eig = nalgebra::SymmetricEigen::new(m);
    let (l1, l2) = (eig.eigenvalues[0], eig.eigenvalues[1]);
    if !(l1.is_finite() && l2.is_finite()) || l1 <= 1e-18 || l2 <= 0.0 {
        return None;
    }
    // Residual check: the samples must really lie on the fitted conic.
    let mut max_residual: f64 = 0.0;
    for p in points {
        let d = Vector2::new(p.x - c.x, p.y - c.y);
        let r = d.dot(&(m * d)) - 1.0;
        max_residual = max_residual.max(r.abs());
    }
    if max_residual > 1e-6 {
        return None;
    }
    let semi_a = 1.0 / l1.max(1e-30).sqrt();
    let semi_b = 1.0 / l2.max(1e-30).sqrt();
    let (semi_major, semi_minor, major_value) = if semi_a >= semi_b {
        (semi_a, semi_b, l1)
    } else {
        (semi_b, semi_a, l2)
    };
    if !semi_major.is_finite() || semi_major <= 1e-9 {
        return None;
    }
    // Eigenvector of the *smaller* eigenvalue is the major-axis direction.
    let mut rotation = 0.0_f64;
    for i in 0..2 {
        if (eig.eigenvalues[i] - major_value).abs() <= 1e-15 {
            let v = eig.eigenvectors.column(i);
            rotation = v[1].atan2(v[0]);
            break;
        }
    }
    Some((Point2::new(c.x, c.y), semi_major, semi_minor, rotation))
}

/// Build the 2D curve(s) for one exact edge from its projected samples and per-subsegment layers.
fn curve_from_samples(samples_2d: &[Point2<f64>], layers: &[HlrLineLayer], closed: bool) -> Vec<HlrCurve2D> {
    let all_visible = layers.iter().all(|l| *l == HlrLineLayer::VisibleOutline);
    let all_hidden = layers.iter().all(|l| *l == HlrLineLayer::HiddenDashed);
    let visible_fraction =
        layers.iter().filter(|l| **l == HlrLineLayer::VisibleOutline).count() as f64 / layers.len() as f64;
    if closed {
        // A closed curve seen edge-on projects to a straight line; drawing it as a single line
        // segment avoids the pixel noise of a grazing ray-cast (which would otherwise chop the
        // projected line into alternating visible/hidden fragments).
        if let Some((p1, p2)) = collinear_extremes(samples_2d) {
            let layer = if visible_fraction >= 0.8 {
                HlrLineLayer::VisibleOutline
            } else {
                HlrLineLayer::HiddenDashed
            };
            return vec![HlrCurve2D::Polyline {
                points: vec![p1, p2],
                layer,
            }];
        }
        if all_visible || all_hidden {
            let layer = if all_visible {
                HlrLineLayer::VisibleOutline
            } else {
                HlrLineLayer::HiddenDashed
            };
            if let Some((center, semi_major, semi_minor, rotation)) = fit_closed_curve_2d(samples_2d) {
                if (semi_major - semi_minor) <= 1e-9 * semi_major.max(1.0) {
                    return vec![HlrCurve2D::Circle {
                        center,
                        radius: semi_major,
                        layer,
                    }];
                }
                return vec![HlrCurve2D::Ellipse {
                    center,
                    semi_major,
                    semi_minor,
                    rotation_rad: rotation,
                    layer,
                }];
            }
        }
    }
    let mut out = Vec::new();
    let mut run: Vec<Point2<f64>> = vec![samples_2d[0]];
    let mut run_layer = layers[0];
    for (i, layer) in layers.iter().enumerate() {
        if *layer != run_layer {
            if run.len() >= 2 {
                out.push(HlrCurve2D::Polyline {
                    points: run.clone(),
                    layer: run_layer,
                });
            }
            run = vec![samples_2d[i]];
            run_layer = *layer;
        }
        run.push(samples_2d[i + 1]);
    }
    if run.len() >= 2 {
        out.push(HlrCurve2D::Polyline {
            points: run,
            layer: run_layer,
        });
    }
    out
}

/// Two extreme points of an almost-collinear 2D sample set (a circle seen edge-on).
fn collinear_extremes(points: &[Point2<f64>]) -> Option<(Point2<f64>, Point2<f64>)> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let mut c = Vector2::zeros();
    for p in points {
        c += p.coords;
    }
    c /= n;
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in points {
        let d = p.coords - c;
        xx += d.x * d.x;
        xy += d.x * d.y;
        yy += d.y * d.y;
    }
    // **Normalised** covariance: `l1` is a variance, not a sum of squares. The historical code kept
    // the raw sums, so `extent = sqrt(2 * l1)` came out `sqrt(sample_count)` too long — a circle of
    // radius 3 seen edge-on was drawn as a 58.8 mm line instead of a 6 mm one (WP-21.1).
    xx /= n;
    xy /= n;
    yy /= n;
    let tr = xx + yy;
    let det = xx * yy - xy * xy;
    let disc = (tr * tr / 4.0 - det).max(0.0).sqrt();
    let l1 = tr / 2.0 + disc;
    let l2 = tr / 2.0 - disc;
    if l1 <= 1e-18 || l2 > 1e-6 * l1 {
        return None;
    }
    let dir = if xy.abs() > 1e-300 {
        Vector2::new(l1 - xx, xy).normalize()
    } else if xx >= yy {
        Vector2::new(1.0, 0.0)
    } else {
        Vector2::new(0.0, 1.0)
    };
    // The extremes are then read off the **actual** points along that direction. A fitted variance
    // is only a shape test; the drawn segment must end on the geometry, not on a distribution
    // assumption (`sqrt(2 * variance)` happens to be exactly the radius for angle-uniform circle
    // samples, but under-shoots any other closed curve).
    let center = Point2::new(c.x, c.y);
    let (mut t_min, mut t_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        let t = (p.coords - c).dot(&dir);
        t_min = t_min.min(t);
        t_max = t_max.max(t);
    }
    if !t_min.is_finite() || !t_max.is_finite() || t_max - t_min < 1e-9 {
        return None;
    }
    Some((center + dir * t_min, center + dir * t_max))
}

fn sample_exact_edge(edge: &TopoEdge) -> Option<(Vec<Point3<f64>>, bool)> {
    let closed_curve = matches!(&edge.curve_3d, ExactCurve3D::BSplineWithKnots { is_closed: true, .. });
    let is_line = matches!(&edge.curve_3d, ExactCurve3D::Line { .. });
    if is_line {
        return None;
    }
    let range = edge.t_end - edge.t_start;
    let closed = closed_curve
        || (matches!(
            &edge.curve_3d,
            ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. }
        ) && range.abs() >= std::f64::consts::TAU - 1e-6);
    let n = if closed { 96 } else { 48 };
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = edge.t_start + range * (i as f64) / (n as f64);
        let (p, d) = edge.curve_3d.evaluate_d1(t);
        if !p.coords.iter().all(|c| c.is_finite()) || !d.iter().all(|c| c.is_finite()) {
            return None;
        }
        pts.push(p);
    }
    if closed {
        pts.pop();
    }
    Some((pts, closed))
}

/// Point-on-surface test used by the curve visibility ray-cast: a ray that starts on a face must
/// not count that face as an occluder (a rim point lies exactly on both adjacent faces, and without
/// this a through-hole rim would report itself hidden behind the plate).
fn point_on_face_surface(face: &BRepFace, p: Point3<f64>) -> bool {
    let pad = 1e-5;
    if p.x < face.bbox_min[0] - pad
        || p.x > face.bbox_max[0] + pad
        || p.y < face.bbox_min[1] - pad
        || p.y > face.bbox_max[1] + pad
        || p.z < face.bbox_min[2] - pad
        || p.z > face.bbox_max[2] + pad
    {
        return false;
    }
    match &face.surface {
        AnalyticalSurface::Plane { origin, normal } => {
            let n = Vector3::from(*normal).normalize();
            ((p - Point3::from(*origin)).dot(&n)).abs() < 1e-6
        }
        AnalyticalSurface::Cylinder { origin, axis, radius } => {
            let ax = Vector3::from(*axis).normalize();
            let d = p - Point3::from(*origin);
            let radial = (d - ax * d.dot(&ax)).norm();
            (radial - *radius).abs() < 1e-6
        }
        AnalyticalSurface::Sphere { center, radius } => ((p - Point3::from(*center)).norm() - *radius).abs() < 1e-6,
        AnalyticalSurface::Cone { .. } | AnalyticalSurface::Torus { .. } | AnalyticalSurface::NurbsPatch => false,
    }
}

/// QI used for exact curves: like [`compute_quantitative_invisibility`] but every face the sampled
/// point lies on is skipped instead of relying on a caller-supplied adjacent-face list.
fn compute_curve_quantitative_invisibility(solid: &BRepSolid, mid_3d: Point3<f64>, view_dir: Vector3<f64>) -> usize {
    let ray_dir = -view_dir;
    let ray_origin = mid_3d + ray_dir * 1e-3;
    let mut hits = 0usize;
    for face in &solid.faces {
        if point_on_face_surface(face, mid_3d) {
            continue;
        }
        for tri in &face.triangles {
            let v0 = Point3::from(solid.vertices[tri[0]]);
            let v1 = Point3::from(solid.vertices[tri[1]]);
            let v2 = Point3::from(solid.vertices[tri[2]]);
            if ray_triangle_intersect(ray_origin, ray_dir, v0, v1, v2) {
                hits += 1;
                break; // Count at most 1 crossing per logical face
            }
        }
    }
    hits
}

/// Move a sample point slightly off the cylindrical surface it lies on before the visibility ray
/// cast. A rim point lies exactly on the bore wall; a ray that starts on that wall grazes the wall
/// (and the sharp opening in the adjacent plate face) and the hit test then alternates between hit
/// and miss around the circle. Offsetting into the void (for a bore) or away from the material (for
/// a boss) makes the visibility answer stable and physically right.
fn nudge_off_cylinder(solid: &BRepSolid, p: Point3<f64>) -> Point3<f64> {
    for face in &solid.faces {
        if let AnalyticalSurface::Cylinder { origin, axis, radius } = &face.surface {
            if !point_on_face_surface(face, p) {
                continue;
            }
            let ax = Vector3::from(*axis).normalize();
            let d = p - Point3::from(*origin);
            let radial = d - ax * d.dot(&ax);
            if let Some(dir) = radial.try_normalize(1e-9) {
                let sign = if face.is_inner_cavity { -1.0 } else { 1.0 };
                let delta = (*radius * 1e-3).clamp(1e-4, 1e-2);
                return p + dir * sign * delta;
            }
        }
    }
    p
}

/// True when two exact surfaces are the same geometric surface (a smooth, non-drawn seam).
fn same_exact_surface(a: &crate::exact_brep::ExactSurface3D, b: &crate::exact_brep::ExactSurface3D) -> bool {
    use crate::exact_brep::ExactSurface3D as S;
    match (a, b) {
        (S::Plane { placement: pa }, S::Plane { placement: pb }) => {
            let na = pa.axis_z;
            let nb = pb.axis_z;
            if (na - nb).norm() > 1e-6 && (na + nb).norm() > 1e-6 {
                return false;
            }
            let offset = (pb.location - pa.location).dot(&na);
            (offset).abs() < 1e-6 && ((pb.location - pa.location) - na * offset).norm() < 1e-6
        }
        (
            S::Cylindrical {
                placement: pa,
                radius: ra,
            },
            S::Cylindrical {
                placement: pb,
                radius: rb,
            },
        ) => {
            if (ra - rb).abs() > 1e-6 {
                return false;
            }
            let na = pa.axis_z;
            let nb = pb.axis_z;
            if (na - nb).norm() > 1e-6 && (na + nb).norm() > 1e-6 {
                return false;
            }
            let d = pb.location - pa.location;
            let radial = d - na * d.dot(&na);
            radial.norm() < 1e-6
        }
        _ => false,
    }
}

/// Edges that separate two faces lying on the same geometric surface are smooth seams (e.g. the
/// two halves of one bore wall); standard HLR does not draw them, and drawing them would add a
/// spurious hidden circle through the middle of every cylinder.
fn smooth_seam_edges(exact: &crate::exact_brep::ExactManifoldSolidBRep) -> Vec<u32> {
    let mut adjacent: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
    for (face_id, face) in exact.faces.iter() {
        for b in &face.bounds {
            for co in &b.coedges {
                adjacent.entry(co.edge_id).or_default().push(*face_id);
            }
        }
    }
    let mut out = Vec::new();
    for (edge_id, faces) in adjacent {
        let mut unique = faces.clone();
        unique.sort_unstable();
        unique.dedup();
        if unique.len() != 2 {
            continue;
        }
        let fa = exact.faces.get(&unique[0]);
        let fb = exact.faces.get(&unique[1]);
        if let (Some(fa), Some(fb)) = (fa, fb) {
            if same_exact_surface(&fa.surface, &fb.surface) {
                out.push(edge_id);
            }
        }
    }
    out
}

/// True when a closed exact curve is an internal parameterisation ring of a cylindrical face rather
/// than a real part edge: every sampled point lies on the wall of one cylindrical face and strictly
/// inside that face's axial extent (a real rim always sits at an extent end or at a face boundary).
///
/// This is applied to *every* closed curve type (circle, ellipse, closed B-spline) because the
/// analytic-boolean exact B-Rep can carry such rings as any of them; without the filter they leak
/// into the drawing as spurious hidden dashed circles/ellipses through the middle of a bore.
fn is_internal_cylinder_ring(solid: &BRepSolid, samples: &[Point3<f64>]) -> bool {
    if samples.len() < 8 {
        return false;
    }
    'faces: for face in &solid.faces {
        let AnalyticalSurface::Cylinder { origin, axis, radius } = &face.surface else {
            continue;
        };
        let ax = Vector3::from(*axis).normalize();
        let o = Point3::from(*origin);
        let (t_min, t_max) = face_axial_extent(solid, face, o, ax);
        let margin = ((t_max - t_min) * 0.01).max(1e-4);
        for p in samples {
            let d = p - o;
            let t = d.dot(&ax);
            if t <= t_min + margin || t >= t_max - margin {
                continue 'faces;
            }
            let radial = (d - ax * t).norm();
            if (radial - *radius).abs() > 1e-3 {
                continue 'faces;
            }
        }
        return true;
    }
    false
}

/// Project every exact curved B-Rep edge of `solid` into view-local 2D curves.
fn extract_exact_curves_2d(solid: &BRepSolid, basis: &ViewBasis) -> Vec<HlrCurve2D> {
    let Some(exact) = &solid.exact_brep else {
        return Vec::new();
    };
    let view_dir = basis.view_dir_v();
    let seams = smooth_seam_edges(exact);
    let mut out: Vec<HlrCurve2D> = Vec::new();
    for edge in exact.edges.values() {
        if seams.contains(&edge.id) {
            continue;
        }
        let Some((samples_3d, closed)) = sample_exact_edge(edge) else {
            continue;
        };
        if samples_3d.len() < 2 {
            continue;
        }
        if closed && is_internal_cylinder_ring(solid, &samples_3d) {
            continue;
        }
        let samples_2d: Vec<Point2<f64>> = samples_3d.iter().map(|p| basis.project(*p)).collect();
        // Visibility of each sampled sub-segment (midpoint ray cast towards the camera).
        let mut layers: Vec<HlrLineLayer> = Vec::new();
        for w in samples_3d.windows(2) {
            let mid = Point3::from((w[0].coords + w[1].coords) * 0.5);
            let ray_point = nudge_off_cylinder(solid, mid);
            let qi = compute_curve_quantitative_invisibility(solid, ray_point, view_dir);
            layers.push(if qi == 0 {
                HlrLineLayer::VisibleOutline
            } else {
                HlrLineLayer::HiddenDashed
            });
        }
        if layers.is_empty() {
            continue;
        }
        // WP-18.2: an open circle/ellipse edge projects onto a **conic** with a preserved parameter
        // range, so it is emitted as an exact arc instead of 48 chords. A closed curve keeps the
        // existing full `Circle`/`Ellipse` path below (no regression for rims/holes).
        if !closed {
            if let Some(arcs) = exact_conic_arc_runs(
                &edge.curve_3d,
                edge.t_start,
                edge.t_end,
                basis,
                &layers,
                samples_3d.len(),
            ) {
                out.extend(arcs);
                continue;
            }
            // WP-21.1: a B-spline edge is projected **exactly** by projecting its poles (the
            // projection of a rational B-spline is the same spline with projected poles), so an
            // open spline edge becomes a native `SPLINE` instead of 48 chords — provided its
            // visibility is uniform, because one SPLINE entity carries one line style.
            if let Some(spline) = exact_spline_curve(&edge.curve_3d, basis, &layers) {
                out.push(spline);
                continue;
            }
        }
        out.extend(curve_from_samples(&samples_2d, &layers, closed));
    }
    out
}

/// The orthographic projection of a 3D circle / ellipse: an ellipse plus the frame that maps a 3D
/// curve parameter to an ellipse parameter (the projection is linear, so the parameter survives).
struct ProjectedConic {
    center: Point2<f64>,
    semi_major: f64,
    semi_minor: f64,
    rotation_rad: f64,
    /// Column-orthonormal factor and the reciprocal singular values, used to recover `φ(t)`.
    u: nalgebra::Matrix2<f64>,
    inv_singular: Vector2<f64>,
}

/// Project a 3D conic into the view plane. `None` for a non-conic curve or an edge-on projection
/// (a circle seen exactly side-on is a segment, not an arc — the polyline path handles that).
fn projected_conic(curve: &ExactCurve3D, basis: &ViewBasis) -> Option<ProjectedConic> {
    let right = basis.right_v();
    let up = basis.up_v();
    let project = |v: Vector3<f64>| Vector2::new(v.dot(&right), v.dot(&up));
    let (center3, u3, v3) = match curve {
        ExactCurve3D::Circle { placement, radius } => (
            placement.location,
            placement.ref_direction_x * *radius,
            placement.axis_y() * *radius,
        ),
        ExactCurve3D::Ellipse {
            placement,
            semi_axis_1,
            semi_axis_2,
        } => (
            placement.location,
            placement.ref_direction_x * *semi_axis_1,
            placement.axis_y() * *semi_axis_2,
        ),
        _ => return None,
    };
    let center = project(center3.coords);
    let u2 = project(u3);
    let v2 = project(v3);
    // P(t) = center + M·[cos t, sin t] with the two conjugate semi-diameters as columns.
    let m = nalgebra::Matrix2::new(u2.x, v2.x, u2.y, v2.y);
    let svd = m.svd(true, true);
    let semi_major = svd.singular_values[0];
    let semi_minor = svd.singular_values[1];
    if !semi_major.is_finite() || semi_major <= 1e-12 {
        return None;
    }
    if semi_minor <= semi_major * 1e-9 {
        // Edge-on: the conic collapses to a segment, so an "arc" would be a lie.
        return None;
    }
    let u = svd.u?;
    let rotation_rad = u[(1, 0)].atan2(u[(0, 0)]);
    Some(ProjectedConic {
        center: Point2::from(center),
        semi_major,
        semi_minor,
        rotation_rad,
        u,
        inv_singular: Vector2::new(1.0 / semi_major, 1.0 / semi_minor),
    })
}

impl ProjectedConic {
    /// Ellipse parameter `φ` of the projected point `p` (the caller projects the 3D point with the
    /// same basis, so this only undoes the linear map).
    fn phi_of(&self, p: Vector2<f64>) -> f64 {
        let local = self.u.transpose() * (p - self.center.coords);
        let w = Vector2::new(local.x * self.inv_singular.x, local.y * self.inv_singular.y);
        w.y.atan2(w.x)
    }
}

/// The exact conic-arc runs of one curved edge, one [`HlrCurve2D::Arc`] per visibility run.
fn exact_conic_arc_runs(
    curve: &ExactCurve3D,
    t_start: f64,
    t_end: f64,
    basis: &ViewBasis,
    layers: &[HlrLineLayer],
    sample_count: usize,
) -> Option<Vec<HlrCurve2D>> {
    let conic = projected_conic(curve, basis)?;
    let segments = layers.len();
    if segments == 0 || sample_count < 2 {
        return None;
    }
    let right = basis.right_v();
    let up = basis.up_v();
    let phi_at = |t: f64| -> f64 {
        let (point, _) = curve.evaluate_d1(t);
        conic.phi_of(Vector2::new(point.coords.dot(&right), point.coords.dot(&up)))
    };
    // Unwrap the parameter along the curve so the arc direction and the sweep are exact even when
    // the curve crosses the atan2 branch cut.
    let mut phis = Vec::with_capacity(sample_count);
    phis.push(phi_at(t_start));
    for index in 1..sample_count {
        let t = t_start + (t_end - t_start) * (index as f64) / ((sample_count - 1) as f64);
        let raw = phi_at(t);
        let previous = *phis.last().unwrap();
        let mut delta = raw - previous;
        while delta > std::f64::consts::PI {
            delta -= std::f64::consts::TAU;
        }
        while delta < -std::f64::consts::PI {
            delta += std::f64::consts::TAU;
        }
        phis.push(previous + delta);
    }
    let mut out = Vec::new();
    let mut run_start = 0usize;
    for segment in 0..segments {
        let last = segment + 1 == segments;
        if !last && layers[segment] == layers[segment + 1] {
            continue;
        }
        let run_end = segment + 1;
        let sweep = phis[run_end] - phis[run_start];
        if sweep.abs() > 1e-9 {
            out.push(HlrCurve2D::Arc {
                center: conic.center,
                semi_major: conic.semi_major,
                semi_minor: conic.semi_minor,
                rotation_rad: conic.rotation_rad,
                start_angle_rad: phis[run_start],
                end_angle_rad: phis[run_end],
                ccw: sweep > 0.0,
                layer: layers[segment],
            });
        }
        run_start = run_end;
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// The exact polynomial/rational B-spline of one edge, projected into view coordinates.
///
/// Returns `None` for a non-spline curve, for a malformed knot/weight triple, or when the edge's
/// visibility is not uniform (a single `SPLINE` entity carries a single line style, so a mixed run
/// keeps the per-run polyline output rather than claiming one style for the whole curve).
fn exact_spline_curve(curve: &ExactCurve3D, basis: &ViewBasis, layers: &[HlrLineLayer]) -> Option<HlrCurve2D> {
    let ExactCurve3D::BSplineWithKnots {
        degree,
        control_points,
        weights,
        unique_knots,
        knot_multiplicities,
        ..
    } = curve
    else {
        return None;
    };
    let layer = *layers.first()?;
    if layers.iter().any(|l| *l != layer) {
        return None;
    }
    let poles: Vec<Point2<f64>> = control_points.iter().map(|p| basis.project(*p)).collect();
    let knots = crate::exact_brep::flatten_knot_vector(unique_knots, knot_multiplicities);
    let weights = weights.clone().unwrap_or_else(|| vec![1.0; poles.len()]);
    if poles.len() < degree + 1 || knots.len() != poles.len() + degree + 1 || weights.len() != poles.len() {
        return None;
    }
    Some(HlrCurve2D::Spline {
        degree: *degree,
        poles,
        knots,
        weights,
        layer,
    })
}

/// Canonical identity of a projected 2D curve, quantised to 1e-6 mm / 1e-6 rad.
///
/// Circles, full ellipses and their arc forms are unified in one variant, so a rim drawn once as a
/// `Circle` and once as a full-sweep `Arc` merges; polylines are keyed too (the historical key
/// returned `None` for them and every edge-on through-feature was drawn twice).
#[derive(Debug, Clone, PartialEq, Eq)]
enum CurveKey {
    /// `center`, both semi-axes, the major-axis rotation, the normalised start angle and the
    /// scan (sweep) measured from it. `sweep = 0` means a full closed conic.
    Conic {
        cx: i64,
        cy: i64,
        a: i64,
        b: i64,
        rot: i64,
        start: i64,
        sweep: i64,
    },
    Spline {
        degree: usize,
        values: Vec<i64>,
    },
    Polyline {
        points: Vec<i64>,
        closed: bool,
    },
}

fn quantise(value: f64) -> i64 {
    if !value.is_finite() {
        return i64::MAX;
    }
    (value * 1e6).round() as i64
}

/// Normalise an angle into `[0, 2π)` and quantise it.
fn quantise_angle(angle: f64) -> i64 {
    const TAU_Q: i64 = 6_283_185; // round(2π * 1e6)
    let wrapped = angle.rem_euclid(std::f64::consts::TAU);
    let raw = quantise(wrapped);
    raw.rem_euclid(TAU_Q)
}

fn conic_key(
    center: Point2<f64>,
    semi_major: f64,
    semi_minor: f64,
    rotation_rad: f64,
    start_angle_rad: Option<f64>,
    end_angle_rad: Option<f64>,
    ccw: bool,
) -> CurveKey {
    // A circle has no distinguished major axis, so its rotation is dropped (a rotation by θ of a
    // circle is the same circle). The same holds for an ellipse whose axes are equal.
    let rot = if (semi_major - semi_minor).abs() <= 1e-9 * semi_major.max(1.0) {
        0.0
    } else {
        rotation_rad
    };
    let (start, sweep) = match (start_angle_rad, end_angle_rad) {
        (Some(start), Some(end)) => {
            let mut delta = end - start;
            if ccw && delta < 0.0 {
                delta += std::f64::consts::TAU;
            } else if !ccw && delta > 0.0 {
                delta -= std::f64::consts::TAU;
            }
            if delta.abs() >= std::f64::consts::TAU - 1e-9 {
                (0.0, 0.0)
            } else if delta >= 0.0 {
                (start, delta)
            } else {
                // A clockwise arc covers the same points as the counter-clockwise arc that starts
                // at its end: key on the point set, not on the traversal.
                (end, -delta)
            }
        }
        _ => (0.0, 0.0),
    };
    CurveKey::Conic {
        cx: quantise(center.x),
        cy: quantise(center.y),
        a: quantise(semi_major),
        b: quantise(semi_minor),
        rot: quantise_angle(rot),
        start: quantise_angle(start),
        sweep: quantise(sweep),
    }
}

fn curve_key(curve: &HlrCurve2D) -> CurveKey {
    match curve {
        HlrCurve2D::Circle { center, radius, .. } => conic_key(*center, *radius, *radius, 0.0, None, None, true),
        HlrCurve2D::Ellipse {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            ..
        } => conic_key(*center, *semi_major, *semi_minor, *rotation_rad, None, None, true),
        HlrCurve2D::Arc {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            start_angle_rad,
            end_angle_rad,
            ccw,
            ..
        } => conic_key(
            *center,
            *semi_major,
            *semi_minor,
            *rotation_rad,
            Some(*start_angle_rad),
            Some(*end_angle_rad),
            *ccw,
        ),
        HlrCurve2D::Spline {
            degree,
            poles,
            knots,
            weights,
            ..
        } => {
            let mut values: Vec<i64> = Vec::with_capacity(poles.len() * 2 + knots.len() + weights.len());
            for pole in poles {
                values.push(quantise(pole.x));
                values.push(quantise(pole.y));
            }
            values.extend(knots.iter().map(|k| quantise(*k)));
            values.extend(weights.iter().map(|w| quantise(*w)));
            CurveKey::Spline {
                degree: *degree,
                values,
            }
        }
        HlrCurve2D::Polyline { points, .. } => {
            let mut quantised: Vec<i64> = Vec::with_capacity(points.len() * 2);
            for point in points {
                quantised.push(quantise(point.x));
                quantised.push(quantise(point.y));
            }
            let closed = points.len() >= 3 && *points.first().unwrap() == *points.last().unwrap();
            if closed {
                // Rotate a closed run so the lexicographically smallest vertex comes first.
                let count = points.len() - 1;
                let pairs: Vec<(i64, i64)> = (0..count).map(|i| (quantised[i * 2], quantised[i * 2 + 1])).collect();
                let start = (0..count).min_by_key(|i| (pairs[*i].0, pairs[*i].1)).unwrap_or(0);
                quantised.clear();
                for i in 0..count {
                    let pair = pairs[(start + i) % count];
                    quantised.push(pair.0);
                    quantised.push(pair.1);
                }
                quantised.push(pairs[start].0);
                quantised.push(pairs[start].1);
            } else if points.len() == 2 {
                // A two-point run is an undirected segment: sort its ends.
                let a = (quantised[0], quantised[1]);
                let b = (quantised[2], quantised[3]);
                let (first, second) = if a <= b { (a, b) } else { (b, a) };
                quantised = vec![first.0, first.1, second.0, second.1];
            }
            CurveKey::Polyline {
                points: quantised,
                closed,
            }
        }
    }
}

/// Merge geometrically coincident curves (the near and far rim of a through feature project onto
/// each other; an edge seen exactly edge-on projects onto the same segment from both ends), keeping
/// one curve and keeping a visible style over a hidden one.
///
/// Covers **every** [`HlrCurve2D`] variant: a circle, a full-sweep arc and an ellipse of equal
/// semi-axes are the same geometry, and coincident polylines collapse as well (the historical
/// implementation only keyed circles/ellipses/arcs and left every duplicate polyline in the
/// drawing).
pub fn dedupe_coincident_curves(curves: &mut Vec<HlrCurve2D>) {
    let mut kept: Vec<(CurveKey, HlrCurve2D)> = Vec::with_capacity(curves.len());
    for curve in curves.drain(..) {
        let key = curve_key(&curve);
        match kept.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, existing)) => {
                if existing.layer() == HlrLineLayer::HiddenDashed && curve.layer() == HlrLineLayer::VisibleOutline {
                    existing.set_layer(HlrLineLayer::VisibleOutline);
                }
            }
            None => kept.push((key, curve)),
        }
    }
    *curves = kept.into_iter().map(|(_, curve)| curve).collect();
}

/// Internal alias kept so the projection path reads as before.
fn dedupe_curves(curves: &mut Vec<HlrCurve2D>) {
    dedupe_coincident_curves(curves);
}

// ---------------------------------------------------------------------------
// Three-view layout
// ---------------------------------------------------------------------------

fn standard_scale_denominators() -> [u32; 8] {
    [1, 2, 5, 10, 20, 25, 50, 100]
}

fn layout_projected_views(views: Vec<HlrViewProjection>) -> ThreeViewLayout {
    layout_projected_views_with_section(views, None)
}

/// Lay out the views in **third-angle projection**, which is what the title block prints:
///
/// * lower row: `FRONT`, then `RIGHT` to its right (both bottom-aligned because they share the Z
///   screen axis), then the isometric view;
/// * upper row: `TOP` **above** the front view (third-angle: the top view is placed above the front
///   view), with the optional section view to the right of the top view.
///
/// `section_size_mm` reserves the section slot so the chosen standard scale fits the whole sheet.
fn layout_projected_views_with_section(
    views: Vec<HlrViewProjection>,
    section_size_mm: Option<(f64, f64)>,
) -> ThreeViewLayout {
    layout_projected_views_with_section_reserved(views, section_size_mm, 0.0, ProjectionAngle::ThirdAngle)
}

/// How much sheet width the vertical dimension column needs left of the leftmost view.
///
/// `dimension_graphic` puts a vertical dimension line `14 + 9 * stack` mm left of the view's
/// bbox-min edge and `dimension_text_position` puts the (rotated) text a further 3 mm left, with
/// the glyphs extending ~4 mm beyond the text anchor. The reserve keeps that column inside the A3
/// frame; it is computed from the dimensions that are really placed, so a drawing without vertical
/// dimensions keeps the full drawing width.
fn dimension_left_reserve_mm(report: &DimensionMatchReport) -> f64 {
    let mut next_stack: Vec<(OrthoProjectionView, usize)> = Vec::new();
    let mut max_stack: Option<usize> = None;
    for dim in &report.dimensions {
        // Mirror the stack assignment of `ComposedDrawing::compose` exactly.
        let stack = match next_stack.iter_mut().find(|(view, _)| *view == dim.view) {
            Some((_, stack)) => {
                *stack += 1;
                *stack
            }
            None => {
                next_stack.push((dim.view, 0));
                0
            }
        };
        let on_left_edge = matches!(dim.view, OrthoProjectionView::Front | OrthoProjectionView::Top);
        if dim.kind == DrawingDimensionKind::Vertical && on_left_edge {
            max_stack = Some(match max_stack {
                None => stack,
                Some(current) => current.max(stack),
            });
        }
    }
    match max_stack {
        // 14 (dimension line) + 9 * stack + 3 (text offset) - 5 (free breading) + ~4 (glyphs).
        Some(stack) => 16.5 + 9.0 * stack as f64,
        None => 0.0,
    }
}

/// Lay out already-projected views like [`layout_projected_views_with_section`], additionally
/// reserving `left_reserve_mm` sheet millimetres on the left for the vertical dimension column.
///
/// Every offset remains a **sheet** millimetre: view extents are multiplied by the chosen standard
/// scale and the inter-view gaps are added in sheet space, so the layout cannot drift back to
/// unscaled model millimetres.
/// Lay out already-projected views for an explicit [`ProjectionAngle`] (WP-21.1).
fn layout_projected_views_with_angle(
    views: Vec<HlrViewProjection>,
    section_size_mm: Option<(f64, f64)>,
    left_reserve_mm: f64,
    angle: ProjectionAngle,
) -> ThreeViewLayout {
    layout_projected_views_with_section_reserved(views, section_size_mm, left_reserve_mm, angle)
}

fn layout_projected_views_with_section_reserved(
    views: Vec<HlrViewProjection>,
    section_size_mm: Option<(f64, f64)>,
    left_reserve_mm: f64,
    angle: ProjectionAngle,
) -> ThreeViewLayout {
    layout_projected_views_on_sheet(views, section_size_mm, left_reserve_mm, angle, &SheetFormat::default())
}

/// Sheet-aware body of [`layout_projected_views_with_section_reserved`] (WP-21.2): every sheet
/// dimension (frame margins, drawing-area bottom, available width / height) comes from the
/// [`SheetFormat`], so the same layout code serves A0–A4 under GB / ISO / ANSI.
fn layout_projected_views_on_sheet(
    views: Vec<HlrViewProjection>,
    section_size_mm: Option<(f64, f64)>,
    left_reserve_mm: f64,
    angle: ProjectionAngle,
    sheet: &SheetFormat,
) -> ThreeViewLayout {
    let front = views
        .iter()
        .find(|v| v.view == OrthoProjectionView::Front)
        .cloned()
        .unwrap_or_else(|| empty_projection(OrthoProjectionView::Front));
    let right = views
        .iter()
        .find(|v| v.view == OrthoProjectionView::Right)
        .cloned()
        .unwrap_or_else(|| empty_projection(OrthoProjectionView::Right));
    let top = views
        .iter()
        .find(|v| v.view == OrthoProjectionView::Top)
        .cloned()
        .unwrap_or_else(|| empty_projection(OrthoProjectionView::Top));
    let iso = views
        .iter()
        .find(|v| v.view == OrthoProjectionView::Iso)
        .cloned()
        .unwrap_or_else(|| empty_projection(OrthoProjectionView::Iso));

    let size = |vp: &HlrViewProjection| -> (f64, f64) {
        (
            (vp.bbox_max.x - vp.bbox_min.x).max(1.0),
            (vp.bbox_max.y - vp.bbox_min.y).max(1.0),
        )
    };
    let (fw, fh) = size(&front);
    let (rw, rh) = size(&right);
    let (tw, th) = size(&top);
    let (iw, ih) = size(&iso);

    let gap = 15.0;
    let (sw, sh) = section_size_mm.unwrap_or((0.0, 0.0));
    let lower_row_h = fh.max(rh).max(ih);
    let upper_row_h = th.max(sh);

    // The drawing area left edge moves right by the reserved dimension column; the scale search
    // uses the reduced width so the scaled layout plus its dimension column still fits the sheet.
    let (margin_left, margin_right, _, margin_top) = sheet.margins_mm();
    let _ = margin_left;
    let left_inset = sheet.drawing_area_left_mm() + left_reserve_mm.max(0.0);
    let avail_w = (sheet.width_mm() - left_inset - margin_right - 5.0).max(1.0);
    let avail_h = sheet.height_mm() - sheet.drawing_area_bottom_mm() - margin_top - 10.0;
    let _ = margin_left;

    // Footprint of the finished layout in **sheet** millimetres for a trial scale. The inter-view
    // gaps are sheet distances and must not be scaled with the model geometry; the previous fit
    // test scaled everything (`total * s`), which underestimated the width by `2 * gap * (1 - s)`
    // and let a scaled layout still overrun the A3 frame. `sheet_extents(scale)` is exactly the
    // footprint the placement below produces, so the chosen standard scale always fits.
    //
    // WP-21.1: the footprint depends on the projection angle, because first-angle projection puts
    // the top view below the front view (lower row) and the right view to its left (left column).
    let sheet_extents = |s: f64| -> (f64, f64) {
        let section_width = if section_size_mm.is_some() { gap + sw * s } else { 0.0 };
        match angle {
            ProjectionAngle::ThirdAngle => {
                let lower_row_w = (fw + rw + iw) * s + 2.0 * gap;
                let upper_row_w = tw * s + section_width;
                let height = lower_row_h * s + gap + upper_row_h * s;
                (lower_row_w.max(upper_row_w), height)
            }
            ProjectionAngle::FirstAngle => {
                let lower_row_w = tw * s + section_width;
                let upper_row_w = rw * s + gap + fw * s + gap + iw * s;
                let height = th * s + gap + lower_row_h * s;
                (lower_row_w.max(upper_row_w), height)
            }
        }
    };
    let mut scale = 1.0;
    let mut denominator = 1u32;
    for n in standard_scale_denominators() {
        let s = 1.0 / n as f64;
        let (width_at_scale, height_at_scale) = sheet_extents(s);
        scale = s;
        denominator = n;
        if width_at_scale <= avail_w && height_at_scale <= avail_h {
            break;
        }
    }

    // Placement in a local y-up frame. A view's own geometry is scaled by `scale`, so the distance
    // between views must be scaled as well; placing views at their unscaled model offsets would
    // push the right-hand views far outside the A3 frame (observed: iso view at x ~ 1411 mm on a
    // 420 mm sheet).
    //
    // Third angle: front/right/iso in the lower row, top view in the upper row (above the front
    // view), section slot to the right of the top view.
    // First angle: the same four views with the top view **below** the front view and the right view
    // **left** of it; the section slot stays to the right of the top view. Only the slots move — the
    // projected geometry itself is never mirrored.
    let placed_view = |vp: HlrViewProjection, label: &str, x: f64, y: f64, scale: f64| -> HlrPlacedView {
        HlrPlacedView {
            view: vp.view,
            label: label.to_string(),
            basis: ViewBasis::for_view(vp.view),
            origin: Point2::new(x, y),
            scale,
            bbox_min: vp.bbox_min,
            bbox_max: vp.bbox_max,
            segments: vp.segments,
            curves: vp.curves,
        }
    };
    let mut placed: Vec<HlrPlacedView> = Vec::new();
    let section_origin = match angle {
        ProjectionAngle::ThirdAngle => {
            let lower_y = 0.0;
            let upper_y = lower_row_h * scale + gap;
            let front_x = 0.0;
            let right_x = fw * scale + gap;
            let iso_x = right_x + rw * scale + gap;
            placed.push(placed_view(front, "FRONT VIEW", front_x, lower_y, scale));
            placed.push(placed_view(right, "RIGHT VIEW", right_x, lower_y, scale));
            placed.push(placed_view(iso, "ISOMETRIC VIEW", iso_x, lower_y, scale));
            placed.push(placed_view(top, "TOP VIEW", front_x, upper_y, scale));
            section_size_mm.map(|_| Point2::new(tw * scale + gap, upper_y))
        }
        ProjectionAngle::FirstAngle => {
            let front_x = rw * scale + gap;
            let front_y = th * scale + gap;
            let top_x = front_x;
            let top_y = 0.0;
            let right_x = 0.0;
            let right_y = front_y;
            let iso_x = front_x + fw * scale + gap;
            let iso_y = front_y;
            placed.push(placed_view(front, "FRONT VIEW", front_x, front_y, scale));
            placed.push(placed_view(right, "RIGHT VIEW", right_x, right_y, scale));
            placed.push(placed_view(iso, "ISOMETRIC VIEW", iso_x, iso_y, scale));
            placed.push(placed_view(top, "TOP VIEW", top_x, top_y, scale));
            section_size_mm.map(|_| Point2::new(top_x + tw * scale + gap, top_y))
        }
    };

    // Actual sheet extents of the placed views (the exact expression the scale fit test used).
    let (width_mm, height_mm) = sheet_extents(scale);

    // Shift the whole drawing into the sheet: centre it horizontally in the remaining drawing area,
    // put the bottom above the title block and leave room for dimension lines.
    let dx = left_inset + ((sheet.width_mm() - left_inset - margin_right - 5.0) - width_mm).max(0.0) * 0.5;
    let dy = sheet.drawing_area_bottom_mm() + 6.0;
    for v in &mut placed {
        v.origin.x += dx;
        v.origin.y += dy;
    }
    ThreeViewLayout {
        scale,
        scale_denominator: denominator,
        width_mm,
        height_mm,
        views: placed,
        section_origin: section_origin.map(|p| Point2::new(p.x + dx, p.y + dy)),
    }
}

fn empty_projection(view: OrthoProjectionView) -> HlrViewProjection {
    HlrViewProjection {
        view,
        segments: Vec::new(),
        curves: Vec::new(),
        bbox_min: Point2::origin(),
        bbox_max: Point2::origin(),
    }
}

// ---------------------------------------------------------------------------
// Dimension source: measurements + matching
// ---------------------------------------------------------------------------

/// WP-I2 / M09 / R56: the tolerance band a drawing dimension carries, in millimetres.
///
/// Started life as "metadata only" (register M09); this is the drawing-side consumer: the DXF
/// `DIMENSION`/`TEXT` payload and the SVG text print the `±` (or `+upper/lower`) band next to the
/// nominal value, so a delivered drawing states the requirement instead of hiding it in a JSON
/// side channel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DimensionTolerance {
    /// Signed upper deviation in mm (`>= lower_deviation_mm`).
    pub upper_deviation_mm: f64,
    /// Signed lower deviation in mm.
    pub lower_deviation_mm: f64,
}

impl DimensionTolerance {
    /// Symmetric `±value` band.
    pub fn symmetric(deviation_mm: f64) -> Self {
        Self {
            upper_deviation_mm: deviation_mm,
            lower_deviation_mm: -deviation_mm,
        }
    }

    /// Explicit signed band; refuses a non-finite or empty band (upper < lower) — a drawing must
    /// never print a tolerance that cannot be manufactured.
    pub fn new(upper_deviation_mm: f64, lower_deviation_mm: f64) -> Result<Self, String> {
        if !upper_deviation_mm.is_finite() || !lower_deviation_mm.is_finite() {
            return Err(format!(
                "dimension tolerance ({upper_deviation_mm}, {lower_deviation_mm}) is not finite; a \
                 drawing cannot print a non-finite tolerance"
            ));
        }
        if upper_deviation_mm < lower_deviation_mm {
            return Err(format!(
                "dimension tolerance upper deviation {upper_deviation_mm} is smaller than the lower \
                 deviation {lower_deviation_mm} (上偏差 < 下偏差); refusing to print an empty band"
            ));
        }
        Ok(Self {
            upper_deviation_mm,
            lower_deviation_mm,
        })
    }

    /// `true` when the band is symmetric around the nominal.
    pub fn is_symmetric(&self) -> bool {
        (self.upper_deviation_mm + self.lower_deviation_mm).abs() <= 1e-12
    }

    /// Plain (Unicode) rendering used by JSON payloads: `±0.02`, `+0.021/0`, `-0.013/-0.021`.
    pub fn format_text(&self) -> String {
        let fmt = |deviation: f64| -> String {
            let rounded = (deviation * 1000.0).round() / 1000.0;
            if rounded.abs() < 1e-12 {
                "0".to_string()
            } else {
                format!("{rounded:.3}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string()
            }
        };
        if self.is_symmetric() {
            format!("\u{00b1}{}", fmt(self.upper_deviation_mm.abs()))
        } else {
            let signed = |deviation: f64| -> String {
                if deviation.abs() < 1e-12 {
                    "0".to_string()
                } else if deviation > 0.0 {
                    format!("+{}", fmt(deviation))
                } else {
                    format!("-{}", fmt(deviation.abs()))
                }
            };
            format!(
                "{}/{}",
                signed(self.upper_deviation_mm),
                signed(self.lower_deviation_mm)
            )
        }
    }

    /// DXF rendering: AutoCAD's `%%p` control code is the portable plus/minus glyph of the DXF
    /// R2000 subset this writer emits, so the band survives as text instead of a raw UTF-8 `±`
    /// that a strict DXF consumer may mis-decode.
    pub fn format_dxf(&self) -> String {
        if self.is_symmetric() {
            self.format_text().replace('\u{00b1}', "%%p")
        } else {
            self.format_text()
        }
    }
}

/// Where a dimension value comes from. WP-D4 fixes the dimension source to the model's own
/// parameters and sketch distance constraints — dimensions are *not* hand-written constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DimensionSeedSource {
    /// A top-level `@param ... param name = value;` declaration.
    Parameter,
    /// A planar-sketch `distance(p1, p2, value)` or `dist_line(point, line, value)` constraint.
    SketchDistance,
}

/// What a TNP-bound dimension measures on the entity it is attached to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DimensionMeasure {
    /// Diameter of the target cylindrical face (`2 * radius`).
    Diameter,
    /// Radius of the target cylindrical face.
    Radius,
    /// Extent of the target face's own bounding box along a world axis (0 = X, 1 = Y, 2 = Z).
    ExtentAlong { axis: usize },
    /// Length of the target edge (`BRepEdge::length_mm`).
    EdgeLength,
}

impl DimensionMeasure {
    /// The drawing dimension kind this measure produces.
    pub fn kind(self) -> DrawingDimensionKind {
        // Resolved per target below; the axis of an extent decides horizontal vs vertical, so this
        // only names the default the caller sees in the report.
        match self {
            DimensionMeasure::Diameter => DrawingDimensionKind::Diameter,
            DimensionMeasure::Radius => DrawingDimensionKind::Radius,
            DimensionMeasure::ExtentAlong { axis: 0 } => DrawingDimensionKind::Horizontal,
            DimensionMeasure::ExtentAlong { .. } => DrawingDimensionKind::Vertical,
            DimensionMeasure::EdgeLength => DrawingDimensionKind::Horizontal,
        }
    }

    /// Whether this measure needs a face (as opposed to an edge).
    pub fn needs_face(self) -> bool {
        !matches!(self, DimensionMeasure::EdgeLength)
    }
}

/// The topology a dimension is attached to (WP-21.2, on top of the WP-18.3 `PersistentId`).
///
/// The name — not the value — is what re-binds a dimension after a rebuild. Two features whose
/// measurements happen to be equal are two different features, and a scalar match cannot tell them
/// apart; a [`PersistentId`] can.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DimensionTarget {
    /// Face the dimension measures (`PersistentId` of a `BRepFace`).
    #[serde(default)]
    pub face: Option<PersistentId>,
    /// Edge the dimension measures (`PersistentId` of a `BRepEdge`).
    #[serde(default)]
    pub edge: Option<PersistentId>,
    pub measure: DimensionMeasure,
}

impl DimensionTarget {
    /// A dimension measured on a face.
    pub fn on_face(face: PersistentId, measure: DimensionMeasure) -> Result<Self, String> {
        if !measure.needs_face() {
            return Err(format!(
                "{measure:?} measures an edge, not a face; attach it with `DimensionTarget::on_edge`"
            ));
        }
        Ok(Self {
            face: Some(face),
            edge: None,
            measure,
        })
    }

    /// A dimension measured on an edge.
    pub fn on_edge(edge: PersistentId) -> Self {
        Self {
            face: None,
            edge: Some(edge),
            measure: DimensionMeasure::EdgeLength,
        }
    }

    /// The persistent id this target names (face first, then edge).
    pub fn persistent_id(&self) -> Option<PersistentId> {
        self.face.or(self.edge)
    }
}

/// How a dimension was attached to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DimensionBinding {
    /// Re-measured on the entity its TNP target names (exact, survives a parameter change).
    Topology,
    /// Matched the model value against a measured quantity (the legacy path; an ambiguous
    /// collision is refused, see [`DimensionMatchReport::ambiguous_seeds`]).
    Value,
}

impl DimensionBinding {
    pub fn label(self) -> &'static str {
        match self {
            DimensionBinding::Topology => "TNP",
            DimensionBinding::Value => "VALUE",
        }
    }
}

/// A TNP target that the rebuilt solid no longer contains.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LostDimensionTarget {
    pub label: String,
    /// The name the dimension was bound to.
    pub persistent_id: Option<PersistentId>,
    /// Why the rebind was refused (the name is gone, or the target is malformed).
    pub reason: String,
}

/// One dimension source entry supplied by the caller (which parses the `.aether` source).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimensionSeed {
    pub label: String,
    pub value_mm: f64,
    pub source: DimensionSeedSource,
    /// WP-I2 / M09: tolerance band from the model's tolerance snapshot. `None` = the parameter
    /// declares no tolerance, so the drawing prints a bare nominal (never a fabricated zero band).
    #[serde(default)]
    pub tolerance: Option<DimensionTolerance>,
    /// WP-21.2: what this dimension measures. `None` = the caller did not say, and a value collision
    /// between a feature (diameter / radius) and the part envelope is then **refused** instead of
    /// silently resolved.
    #[serde(default)]
    pub kind: Option<DrawingDimensionKind>,
    /// WP-21.2: the topology this dimension is attached to. A seed with a target is resolved by name
    /// and **never** falls back to value matching.
    #[serde(default)]
    pub target: Option<DimensionTarget>,
}

impl DimensionSeed {
    pub fn parameter(label: impl Into<String>, value_mm: f64) -> Self {
        Self {
            label: label.into(),
            value_mm,
            source: DimensionSeedSource::Parameter,
            tolerance: None,
            kind: None,
            target: None,
        }
    }

    /// A dimension whose model parameter carries a tolerance band (WP-I2).
    pub fn parameter_with_tolerance(label: impl Into<String>, value_mm: f64, tolerance: DimensionTolerance) -> Self {
        Self {
            label: label.into(),
            value_mm,
            source: DimensionSeedSource::Parameter,
            tolerance: Some(tolerance),
            kind: None,
            target: None,
        }
    }

    pub fn sketch_distance(label: impl Into<String>, value_mm: f64) -> Self {
        Self {
            label: label.into(),
            value_mm,
            source: DimensionSeedSource::SketchDistance,
            tolerance: None,
            kind: None,
            target: None,
        }
    }

    /// Attach (or clear) the tolerance band of this dimension.
    pub fn with_tolerance(mut self, tolerance: Option<DimensionTolerance>) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Declare what this dimension measures (WP-21.2).
    pub fn with_kind(mut self, kind: DrawingDimensionKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Attach the dimension to a topology name (WP-21.2).
    pub fn with_target(mut self, target: DimensionTarget) -> Self {
        self.target = Some(target);
        self
    }

    /// Attach the dimension to a face and state what it measures there.
    pub fn at_face(self, face: PersistentId, measure: DimensionMeasure) -> Result<Self, String> {
        let target = DimensionTarget::on_face(face, measure)?;
        Ok(self.with_target(target))
    }

    /// Attach the dimension to an edge (its length).
    pub fn at_edge(self, edge: PersistentId) -> Self {
        self.with_target(DimensionTarget::on_edge(edge))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawingDimensionKind {
    /// Linear dimension along the view's horizontal axis (X in front/top views).
    Horizontal,
    /// Linear dimension along the view's vertical axis (Z in the front view, Y in the top view).
    Vertical,
    /// Diameter of a cylindrical hole (the view looks along the hole axis).
    Diameter,
    /// Radius of a cylindrical boss/fillet.
    Radius,
}

/// A dimension whose value came from the model source and was matched to a real 3D measurement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchedDimension {
    pub label: String,
    pub kind: DrawingDimensionKind,
    pub value_mm: f64,
    /// Measurement recomputed from the 3D B-Rep (bounding extent, plane gap or cylinder radius).
    pub measured_value_mm: f64,
    /// `|value_mm - measured_value_mm|`; a drawing is only honest when this is ~0.
    pub residual_mm: f64,
    pub source: DimensionSeedSource,
    pub view: OrthoProjectionView,
    /// WP-I2 / M09: tolerance band carried by this dimension (`None` = no declared tolerance).
    #[serde(default)]
    pub tolerance: Option<DimensionTolerance>,
    /// First extension-line origin in 3D (WCS).
    pub anchor_a: [f64; 3],
    /// Second extension-line origin in 3D (WCS).
    pub anchor_b: [f64; 3],
    /// WP-21.2: how the dimension was attached to the model.
    #[serde(default = "default_dimension_binding")]
    pub binding: DimensionBinding,
    /// WP-21.2: the topology name the dimension is attached to (`None` for a value-matched seed).
    #[serde(default)]
    pub persistent_id: Option<PersistentId>,
    /// WP-21.2: the measure that produced this dimension (reported so a reader can verify a rebind
    /// without re-deriving it).
    #[serde(default)]
    pub measure: Option<DimensionMeasure>,
}

fn default_dimension_binding() -> DimensionBinding {
    DimensionBinding::Value
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimensionMatchReport {
    pub dimensions: Vec<MatchedDimension>,
    /// Seeds that had no corresponding measurable 3D quantity (reported, never invented).
    ///
    /// A seed whose TNP target disappeared, and a seed whose value collides with two different kinds
    /// of quantity, are listed here as well: every seed either produced a dimension or is named.
    pub unmatched_seeds: Vec<String>,
    pub candidate_count: usize,
    pub tolerance_mm: f64,
    /// WP-21.2: seeds whose model value matched candidates of **different kinds** (a feature and the
    /// part envelope). Binding one of those by value is exactly the silent-wrong-face failure this
    /// work package removes, so they are refused and named here.
    #[serde(default)]
    pub ambiguous_seeds: Vec<String>,
    /// WP-21.2: TNP targets the rebuilt solid no longer contains.
    #[serde(default)]
    pub lost_targets: Vec<LostDimensionTarget>,
    /// WP-21.2: dimensions whose re-measured geometry disagrees with the model value by more than
    /// the match tolerance (a stale parameter). They are still drawn — with the residual reported —
    /// because dropping them would hide the disagreement.
    #[serde(default)]
    pub stale_dimensions: Vec<String>,
}

impl DimensionMatchReport {
    /// Dimensions attached by topology name.
    pub fn topology_bound(&self) -> usize {
        self.dimensions
            .iter()
            .filter(|dimension| dimension.binding == DimensionBinding::Topology)
            .count()
    }
}

#[derive(Debug, Clone)]
struct MeasuredQuantity {
    value_mm: f64,
    kind: DrawingDimensionKind,
    view: OrthoProjectionView,
    anchor_a: [f64; 3],
    anchor_b: [f64; 3],
}

fn measured_quantities(solid: &BRepSolid) -> Vec<MeasuredQuantity> {
    let mut out: Vec<MeasuredQuantity> = Vec::new();
    let lo = solid.bbox_min;
    let hi = solid.bbox_max;

    // 1. Overall extents (the primary dimensions of any part).
    let ext = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let corner = |axis: usize, high: bool| -> [f64; 3] {
        let mut p = lo;
        if high {
            p[axis] = hi[axis];
        }
        p
    };
    if ext[0] > 1e-9 {
        out.push(MeasuredQuantity {
            value_mm: ext[0],
            kind: DrawingDimensionKind::Horizontal,
            view: OrthoProjectionView::Front,
            anchor_a: corner(0, false),
            anchor_b: corner(0, true),
        });
    }
    if ext[1] > 1e-9 {
        out.push(MeasuredQuantity {
            value_mm: ext[1],
            kind: DrawingDimensionKind::Vertical,
            view: OrthoProjectionView::Top,
            anchor_a: corner(1, false),
            anchor_b: corner(1, true),
        });
    }
    if ext[2] > 1e-9 {
        out.push(MeasuredQuantity {
            value_mm: ext[2],
            kind: DrawingDimensionKind::Vertical,
            view: OrthoProjectionView::Front,
            anchor_a: corner(2, false),
            anchor_b: corner(2, true),
        });
    }

    // 2. Gaps between parallel axis-aligned planar faces (pocket depth, step height, …).
    let mut planes: Vec<Vec<(f64, [f64; 3])>> = vec![Vec::new(), Vec::new(), Vec::new()];
    for face in &solid.faces {
        if let AnalyticalSurface::Plane { normal, .. } = &face.surface {
            for axis in 0..3 {
                let n = normal[axis];
                if n.abs() > 0.999 {
                    let coord = face.centroid[axis];
                    let entry = (coord, face.centroid);
                    if !planes[axis].iter().any(|(c, _)| (c - coord).abs() < 1e-6) {
                        planes[axis].push(entry);
                    }
                }
            }
        }
    }
    for axis in 0..3 {
        let list = &mut planes[axis];
        list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for w in list.windows(2) {
            let (c0, p0) = w[0];
            let (c1, p1) = w[1];
            let gap = c1 - c0;
            if gap <= 1e-9 {
                continue;
            }
            let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5, (p0[2] + p1[2]) * 0.5];
            let mut a = mid;
            let mut b = mid;
            a[axis] = c0;
            b[axis] = c1;
            let (kind, view) = match axis {
                0 => (DrawingDimensionKind::Horizontal, OrthoProjectionView::Front),
                1 => (DrawingDimensionKind::Vertical, OrthoProjectionView::Top),
                _ => (DrawingDimensionKind::Vertical, OrthoProjectionView::Front),
            };
            out.push(MeasuredQuantity {
                value_mm: gap,
                kind,
                view,
                anchor_a: a,
                anchor_b: b,
            });
        }
    }

    // 3. Cylindrical features: holes are reported as diameters, outer cylindrical surfaces
    //    (bosses, fillets) as radii.
    let mut seen_cylinders: Vec<(usize, f64, [f64; 3])> = Vec::new();
    for face in &solid.faces {
        let Some((axis_index, radius, center, quantity)) = cylinder_quantity(face) else {
            continue;
        };
        if seen_cylinders.iter().any(|(ai, r, c)| {
            *ai == axis_index && (r - radius).abs() < 1e-6 && (Vector3::from(*c) - Vector3::from(center)).norm() < 1e-6
        }) {
            continue;
        }
        seen_cylinders.push((axis_index, radius, center));
        out.push(quantity);
    }
    out
}

/// The diameter / radius quantity of one cylindrical face, with the axis index that decides its view.
///
/// Shared by the value matcher and by the TNP rebind so both measure the very same quantity: a rebind
/// can never produce a dimension the value path would have measured differently.
fn cylinder_quantity(face: &BRepFace) -> Option<(usize, f64, [f64; 3], MeasuredQuantity)> {
    let AnalyticalSurface::Cylinder { origin, axis, radius } = &face.surface else {
        return None;
    };
    let ax = Vector3::from(*axis).normalize();
    let axis_index = (0..3)
        .max_by(|&a, &b| ax[a].abs().partial_cmp(&ax[b].abs()).unwrap())
        .unwrap_or(2);
    // Project the face centroid onto the axis line to get a stable feature centre.
    let o = Point3::from(*origin);
    let t = (Point3::from(face.centroid) - o).dot(&ax);
    let center = o + ax * t;
    // In-plane radial direction for the diameter/radius anchor.
    let view = match axis_index {
        0 => OrthoProjectionView::Right,
        1 => OrthoProjectionView::Front,
        _ => OrthoProjectionView::Top,
    };
    let right = Vector3::from(ViewBasis::for_view(view).right);
    let mut radial = right - ax * ax.dot(&right);
    if radial.norm() < 1e-9 {
        let up = Vector3::from(ViewBasis::for_view(view).up);
        radial = up - ax * ax.dot(&up);
    }
    let radial = radial.normalize();
    let center_point = [center.x, center.y, center.z];
    let rim = center + radial * *radius;
    let rim_point = [rim.x, rim.y, rim.z];
    let quantity = if face.is_inner_cavity {
        MeasuredQuantity {
            value_mm: 2.0 * *radius,
            kind: DrawingDimensionKind::Diameter,
            view,
            anchor_a: center_point,
            anchor_b: rim_point,
        }
    } else {
        MeasuredQuantity {
            value_mm: *radius,
            kind: DrawingDimensionKind::Radius,
            view,
            anchor_a: center_point,
            anchor_b: rim_point,
        }
    };
    Some((axis_index, *radius, center_point, quantity))
}

/// Whether a dimension kind measures a *feature* (a hole / boss) rather than the part envelope.
fn is_feature_kind(kind: DrawingDimensionKind) -> bool {
    matches!(kind, DrawingDimensionKind::Diameter | DrawingDimensionKind::Radius)
}

/// Measure the quantity a TNP target names on the rebuilt solid.
///
/// The name is resolved through [`SolidPersistentIds`], never through the value: a target whose name
/// is gone is an `Err` (the caller reports a lost dimension), not a re-match onto whatever feature
/// happens to carry the same measurement.
fn measure_target(
    solid: &BRepSolid,
    ids: &SolidPersistentIds,
    target: &DimensionTarget,
) -> Result<MeasuredQuantity, String> {
    if let Some(face_id) = target.face {
        let Some(face_ordinal) = ids.resolve_face(face_id) else {
            return Err(format!(
                "TNP face id {} is not present in the rebuilt solid (the topology changed); refusing to \
                 re-bind the dimension by value",
                face_id.to_hex()
            ));
        };
        let Some(face) = solid.faces.iter().find(|face| face.face_id == face_ordinal) else {
            return Err(format!(
                "TNP face id {} resolved to face ordinal {face_ordinal}, which the solid does not carry",
                face_id.to_hex()
            ));
        };
        return match target.measure {
            DimensionMeasure::Diameter | DimensionMeasure::Radius => {
                let Some((_axis, radius, center, mut quantity)) = cylinder_quantity(face) else {
                    return Err(format!(
                        "TNP face id {} is a {:?}, not a cylinder: a diameter / radius cannot be measured \
                         on it",
                        face_id.to_hex(),
                        std::mem::discriminant(&face.surface)
                    ));
                };
                match target.measure {
                    DimensionMeasure::Diameter => {
                        quantity.value_mm = 2.0 * radius;
                        quantity.kind = DrawingDimensionKind::Diameter;
                    }
                    _ => {
                        quantity.value_mm = radius;
                        quantity.kind = DrawingDimensionKind::Radius;
                    }
                }
                let _ = center;
                Ok(quantity)
            }
            DimensionMeasure::ExtentAlong { axis } => {
                if axis > 2 {
                    return Err(format!(
                        "TNP face id {}: extent axis {axis} is not a world axis (0 = X, 1 = Y, 2 = Z)",
                        face_id.to_hex()
                    ));
                }
                let value = face.bbox_max[axis] - face.bbox_min[axis];
                if value <= 1e-9 {
                    return Err(format!(
                        "TNP face id {}: the face has no extent along axis {axis} (degenerate face)",
                        face_id.to_hex()
                    ));
                }
                let (kind, view) = match axis {
                    0 => (DrawingDimensionKind::Horizontal, OrthoProjectionView::Front),
                    1 => (DrawingDimensionKind::Vertical, OrthoProjectionView::Top),
                    _ => (DrawingDimensionKind::Vertical, OrthoProjectionView::Front),
                };
                let mut anchor_a = face.centroid;
                let mut anchor_b = face.centroid;
                anchor_a[axis] = face.bbox_min[axis];
                anchor_b[axis] = face.bbox_max[axis];
                Ok(MeasuredQuantity {
                    value_mm: value,
                    kind,
                    view,
                    anchor_a,
                    anchor_b,
                })
            }
            DimensionMeasure::EdgeLength => Err(format!(
                "TNP face id {}: an edge length is measured on an edge, not on a face",
                face_id.to_hex()
            )),
        };
    }
    if let Some(edge_id) = target.edge {
        let Some(edge_ordinal) = ids.resolve_edge(edge_id) else {
            return Err(format!(
                "TNP edge id {} is not present in the rebuilt solid (the topology changed); refusing to \
                 re-bind the dimension by value",
                edge_id.to_hex()
            ));
        };
        let Some(edge) = solid.edges.iter().find(|edge| edge.edge_id == edge_ordinal) else {
            return Err(format!(
                "TNP edge id {} resolved to edge ordinal {edge_ordinal}, which the solid does not carry",
                edge_id.to_hex()
            ));
        };
        if target.measure != DimensionMeasure::EdgeLength {
            return Err(format!(
                "TNP edge id {}: {:?} is measured on a face, not on an edge",
                edge_id.to_hex(),
                target.measure
            ));
        }
        return Ok(edge_length_quantity(edge));
    }
    Err("dimension target names neither a face nor an edge".to_string())
}

/// The length of one edge, in the view that shows it longest.
fn edge_length_quantity(edge: &BRepEdge) -> MeasuredQuantity {
    let tangent = Vector3::from(edge.tangent);
    let axis = (0..3)
        .max_by(|&a, &b| tangent[a].abs().partial_cmp(&tangent[b].abs()).unwrap())
        .unwrap_or(0);
    let (kind, view) = match axis {
        0 => (DrawingDimensionKind::Horizontal, OrthoProjectionView::Front),
        1 => (DrawingDimensionKind::Vertical, OrthoProjectionView::Top),
        _ => (DrawingDimensionKind::Vertical, OrthoProjectionView::Front),
    };
    MeasuredQuantity {
        value_mm: edge.length_mm,
        kind,
        view,
        anchor_a: edge.start,
        anchor_b: edge.end,
    }
}

/// Match caller-supplied dimension seeds (`@param` values / sketch distance constraints) against
/// measurements of the 3D B-Rep.
///
/// # Two matching paths (WP-21.2)
///
/// * **A seed with a [`DimensionTarget`] is bound by topology.** Its [`PersistentId`] is resolved on
///   the rebuilt solid and the quantity is re-measured *on that entity*. It never falls back to a
///   value match: when the name is gone the seed is reported in
///   [`DimensionMatchReport::lost_targets`] instead of silently attaching to a feature that happens to
///   measure the same number.
/// * **A seed without a target is matched by value** within `tolerance_mm` (default `1e-6`), as
///   before — with one addition: a seed that does not declare its [`DimensionSeed::kind`] and whose
///   value matches both a *feature* (diameter / radius) and the *part envelope* is refused as
///   ambiguous. That collision is how a ⌀40 bore used to be drawn as the 40 mm plate thickness.
///
/// A seed with no correspondence at all is reported in `unmatched_seeds` and produces no dimension —
/// the drawing never invents a value that is not in the model.
pub fn match_dimension_seeds(solid: &BRepSolid, seeds: &[DimensionSeed]) -> DimensionMatchReport {
    let tolerance = 1e-6;
    let candidates = measured_quantities(solid);
    let candidate_count = candidates.len();
    let mut used = vec![false; candidates.len()];
    let mut dimensions = Vec::new();
    let mut unmatched = Vec::new();
    let mut ambiguous = Vec::new();
    let mut lost = Vec::new();
    let mut stale = Vec::new();
    // The persistent-id map is only built when at least one seed names a topology: a value-only
    // drawing must not pay for (or depend on) the signature computation.
    let ids = if seeds.iter().any(|seed| seed.target.is_some()) {
        Some(SolidPersistentIds::build(solid))
    } else {
        None
    };
    for seed in seeds {
        if let Some(target) = &seed.target {
            let map = ids
                .as_ref()
                .expect("the persistent-id map is built exactly when a seed carries a target");
            match measure_target(solid, map, target) {
                Ok(quantity) => {
                    let residual = (quantity.value_mm - seed.value_mm).abs();
                    if residual > tolerance {
                        // The model value is stale: the geometry says something else. Draw it (the
                        // geometry is the truth) and say so, instead of hiding the disagreement.
                        stale.push(seed.label.clone());
                    }
                    dimensions.push(MatchedDimension {
                        label: seed.label.clone(),
                        kind: quantity.kind,
                        value_mm: seed.value_mm,
                        measured_value_mm: quantity.value_mm,
                        residual_mm: residual,
                        source: seed.source,
                        view: quantity.view,
                        tolerance: seed.tolerance,
                        anchor_a: quantity.anchor_a,
                        anchor_b: quantity.anchor_b,
                        binding: DimensionBinding::Topology,
                        persistent_id: target.persistent_id(),
                        measure: Some(target.measure),
                    });
                }
                Err(reason) => {
                    lost.push(LostDimensionTarget {
                        label: seed.label.clone(),
                        persistent_id: target.persistent_id(),
                        reason,
                    });
                    unmatched.push(seed.label.clone());
                }
            }
            continue;
        }
        let matches: Vec<usize> = candidates
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                !used[*index]
                    && (candidate.value_mm - seed.value_mm).abs() <= tolerance
                    && seed.kind.is_none_or(|kind| candidate.kind == kind)
            })
            .map(|(index, _)| index)
            .collect();
        if matches.is_empty() {
            unmatched.push(seed.label.clone());
            continue;
        }
        let feature = matches.iter().any(|&index| is_feature_kind(candidates[index].kind));
        let envelope = matches.iter().any(|&index| !is_feature_kind(candidates[index].kind));
        if seed.kind.is_none() && feature && envelope {
            // A scalar collision between a feature and the envelope: refuse instead of picking one.
            ambiguous.push(seed.label.clone());
            unmatched.push(seed.label.clone());
            continue;
        }
        let index = matches[0];
        used[index] = true;
        let candidate = &candidates[index];
        let residual = (candidate.value_mm - seed.value_mm).abs();
        dimensions.push(MatchedDimension {
            label: seed.label.clone(),
            kind: candidate.kind,
            value_mm: seed.value_mm,
            measured_value_mm: candidate.value_mm,
            residual_mm: residual,
            source: seed.source,
            view: candidate.view,
            tolerance: seed.tolerance,
            anchor_a: candidate.anchor_a,
            anchor_b: candidate.anchor_b,
            binding: DimensionBinding::Value,
            persistent_id: None,
            measure: None,
        });
    }
    DimensionMatchReport {
        dimensions,
        unmatched_seeds: unmatched,
        candidate_count,
        tolerance_mm: tolerance,
        ambiguous_seeds: ambiguous,
        lost_targets: lost,
        stale_dimensions: stale,
    }
}

// ---------------------------------------------------------------------------
// Drawing specification + export
// ---------------------------------------------------------------------------

/// Metadata written into the title block. Values are caller-supplied (the app derives the material
/// note from the workspace density assignment and the date from the request) so a drawing never
/// claims a material or date the model does not have.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawingSpec {
    pub part_name: String,
    pub material: String,
    pub date: String,
    pub drawing_number: String,
    pub revision: String,
    pub units: String,
    /// Section cut-plane normal axis (0 = X, 1 = Y, 2 = Z).
    pub section_axis: usize,
    /// Section plane position; `None` cuts through the middle of the extent on `section_axis`.
    pub section_offset_mm: Option<f64>,
    pub include_iso: bool,
}

impl Default for DrawingSpec {
    fn default() -> Self {
        Self {
            part_name: "AetherPart".to_string(),
            material: "UNSPECIFIED".to_string(),
            date: "NOT SPECIFIED".to_string(),
            drawing_number: "AETHER-0001".to_string(),
            revision: "A".to_string(),
            units: "mm".to_string(),
            section_axis: 2,
            section_offset_mm: None,
            include_iso: true,
        }
    }
}

/// View-arrangement options for a composed drawing (WP-21.1).
///
/// Kept separate from [`DrawingSpec`] on purpose: a spec is model metadata (name, material, section
/// plane), while the projection angle is a drafting convention a caller may switch per sheet. The
/// default reproduces the third-angle arrangement every drawing in this module printed before
/// WP-21.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingLayoutOptions {
    /// Projection angle of the view arrangement.
    pub projection: ProjectionAngle,
    /// Draw the isometric view. `None` keeps [`DrawingSpec::include_iso`].
    pub include_iso: Option<bool>,
    /// Sheet size and drafting standard of the frame / title block (WP-21.2).
    ///
    /// Default = A3 + GB, which is the sheet every drawing in this module printed before WP-21.2.
    pub sheet: SheetFormat,
}

impl Default for DrawingLayoutOptions {
    fn default() -> Self {
        Self {
            projection: ProjectionAngle::ThirdAngle,
            include_iso: None,
            sheet: SheetFormat::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawingExport {
    pub text: String,
    pub scale_denominator: u32,
    pub view_count: usize,
    pub dimension_report: DimensionMatchReport,
    pub section_present: bool,
    pub section_offset_mm: Option<f64>,
    /// Projection angle the views were arranged in (WP-21.1).
    pub projection: ProjectionAngle,
    /// Sheet size + standard the frame and title block were drawn to (WP-21.2).
    #[serde(default)]
    pub sheet: SheetFormat,
    /// BOM rows printed (header excluded); `0` = no table on the sheet.
    #[serde(default)]
    pub bom_rows: usize,
    /// Drafting symbols placed on the sheet (GD&T frames, roughness, welds, callouts).
    #[serde(default)]
    pub annotation_count: usize,
    /// Dimension-text pairs that still overlap after the anti-overlap pass. A delivered drawing
    /// reports `0`; a non-zero count is the honest statement that the layout could not be cleaned.
    #[serde(default)]
    pub dimension_text_overlaps: usize,
}

/// Extra sheet content a caller may attach to a composed drawing (WP-21.2).
///
/// Kept apart from [`DrawingLayoutOptions`] because it owns vectors (an options struct stays `Copy`)
/// and apart from [`DrawingSpec`] because a spec is *model* metadata — a BOM and its annotations
/// belong to the sheet, not to the part.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DrawingExtras {
    /// Assembly bill of materials printed above the title block (`None` = single part, no table).
    pub bom: Option<AssemblyBom>,
    /// Drafting symbols placed on the sheet (GD&T frames, surface texture, welds, callouts).
    pub annotations: Vec<DraftingAnnotation>,
}

/// One placed dimension with its sheet-space extension-line origins.
#[derive(Debug, Clone)]
struct PlacedDimension {
    kind: DrawingDimensionKind,
    label: String,
    value_mm: f64,
    /// WP-I2 / M09: the band printed next to the nominal value.
    tolerance: Option<DimensionTolerance>,
    a: Point2<f64>,
    b: Point2<f64>,
    view_bbox_min: Point2<f64>,
    stack: usize,
    /// WP-21.2 anti-overlap: extra millimetres the whole dimension is pushed away from its view
    /// (down for horizontal dimensions, left for vertical ones, outwards along the leader for
    /// diameter / radius dimensions). Zero means "the nominal position did not collide".
    text_shift: f64,
}

/// Compose the full 2D drawing (views + dimensions + title block + section) for a solid.
struct ComposedDrawing {
    layout: ThreeViewLayout,
    dims: Vec<PlacedDimension>,
    report: DimensionMatchReport,
    section: Option<SectionDrawing>,
    spec: DrawingSpec,
    /// Projection angle the layout was built with (reported by [`DrawingExport`]).
    spec_projection: ProjectionAngle,
    /// Sheet size + standard the drawing was laid out on (WP-21.2).
    sheet: SheetFormat,
    /// Laid-out bill of materials (`None` = no BOM requested, or a single-part drawing).
    bom: Option<BomTable>,
    /// Rendered annotations with their labels.
    annotations: Vec<(String, AnnotationGeometry)>,
    /// Dimension-text pairs that still overlap after the anti-overlap pass (`0` = clean sheet).
    dimension_text_overlaps: usize,
}

struct SectionDrawing {
    label: String,
    /// Section contours in sheet millimetres.
    loops: Vec<Vec<Point2<f64>>>,
    open_segments: Vec<(Point2<f64>, Point2<f64>)>,
    bbox_min: Point2<f64>,
    /// Cutting-plane line in the parent (front) view, sheet millimetres.
    cut_line: Option<(Point2<f64>, Point2<f64>)>,
    /// Cut-plane normal axis (0 = X, 1 = Y, 2 = Z) for the cut-plane annotation.
    axis: usize,
    /// Signed section plane position on `axis`.
    offset_mm: f64,
}

impl ComposedDrawing {
    fn compose(
        solid: &BRepSolid,
        seeds: &[DimensionSeed],
        spec: &DrawingSpec,
        options: &DrawingLayoutOptions,
        extras: &DrawingExtras,
    ) -> Result<Self, String> {
        let sheet = options.sheet;
        // 1. Project the orthographic views (+ optional isometric) in third-angle order.
        let mut projections = vec![
            AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Front),
            AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Right),
            AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Top),
        ];
        if options.include_iso.unwrap_or(spec.include_iso) {
            projections.push(AnalyticalHlrEngine::project_with_basis(
                solid,
                OrthoProjectionView::Iso,
                ViewBasis::for_view(OrthoProjectionView::Iso),
            ));
        }

        // 2. Cut the section first: its footprint reserves the upper-row slot in the layout, so the
        //    chosen standard scale always fits the sheet (no overflow when a section is added).
        let axis = spec.section_axis.min(2);
        let default_offset = (solid.bbox_min[axis] + solid.bbox_max[axis]) * 0.5;
        let offset = spec.section_offset_mm.unwrap_or(default_offset);
        let sv = AnalyticalHlrEngine::section_view_2d(solid, axis, offset);
        let section_size = if sv.loops.is_empty() && sv.open_segments.is_empty() {
            None
        } else {
            Some((
                (sv.bbox_max.x - sv.bbox_min.x).max(1.0),
                (sv.bbox_max.y - sv.bbox_min.y).max(1.0),
            ))
        };

        // 3. Match the dimension seeds before the layout: the vertical dimension column has to be
        //    reserved on the sheet, and how wide it is depends on the placed dimensions.
        let report = match_dimension_seeds(solid, seeds);
        let left_reserve_mm = dimension_left_reserve_mm(&report);

        // 4. Third-angle layout: TOP above FRONT (matching the printed THIRD ANGLE title block),
        //    with the dimension column reserved so no dimension line/text leaves the A3 frame.
        let layout =
            layout_projected_views_on_sheet(projections, section_size, left_reserve_mm, options.projection, &sheet);

        // 5. Place the source-matched dimensions into their views' sheet coordinates.
        let mut placed: Vec<PlacedDimension> = Vec::new();
        let mut stack_per_view: Vec<(OrthoProjectionView, usize)> = Vec::new();
        for dim in &report.dimensions {
            let Some(view) = layout.view(dim.view) else {
                continue;
            };
            let a = view.project_to_sheet(dim.anchor_a);
            let b = view.project_to_sheet(dim.anchor_b);
            let (vmin, _vmax) = view.sheet_bbox();
            let stack = match stack_per_view.iter_mut().find(|(v, _)| *v == dim.view) {
                Some((_, s)) => {
                    *s += 1;
                    *s
                }
                None => {
                    stack_per_view.push((dim.view, 0));
                    0
                }
            };
            placed.push(PlacedDimension {
                kind: dim.kind,
                label: dim.label.clone(),
                value_mm: dim.value_mm,
                tolerance: dim.tolerance,
                a,
                b,
                view_bbox_min: vmin,
                stack,
                text_shift: 0.0,
            });
        }

        // 6. Place the section view into the slot reserved by the layout.
        let section = section_size.map(|_| {
            let scale = layout.scale;
            let origin = layout
                .section_origin
                .unwrap_or_else(|| match layout.view(OrthoProjectionView::Top) {
                    Some(top_view) => Point2::new(top_view.origin.x + top_width(&layout) + 15.0, top_view.origin.y),
                    None => Point2::new(SHEET_MARGIN_MM, DRAWING_AREA_BOTTOM_MM),
                });
            let to_sheet = |p: Point2<f64>| -> Point2<f64> {
                Point2::new(
                    origin.x + (p.x - sv.bbox_min.x) * scale,
                    origin.y + (p.y - sv.bbox_min.y) * scale,
                )
            };
            let loops: Vec<Vec<Point2<f64>>> = sv
                .loops
                .iter()
                .map(|lp| lp.iter().map(|&p| to_sheet(p)).collect())
                .collect();
            let open_segments: Vec<(Point2<f64>, Point2<f64>)> = sv
                .open_segments
                .iter()
                .map(|&(a, b)| (to_sheet(a), to_sheet(b)))
                .collect();
            let bmin = to_sheet(sv.bbox_min);
            // The A-A cutting line is drawn on the FRONT view for a Z-normal section (the only axis
            // whose cut line is drawn today; X/Y sections are labelled but carry no A-A line — see
            // REPORT section 5).
            let cut_line = if axis == 2 {
                layout.view(OrthoProjectionView::Front).map(|v| {
                    let z = offset;
                    let y = (v.origin.y + (z - v.bbox_min.y) * v.scale)
                        .clamp(v.origin.y - 5.0, v.origin.y + v.sheet_height() + 5.0);
                    (
                        Point2::new(v.origin.x - 8.0, y),
                        Point2::new(v.origin.x + v.sheet_width() + 8.0, y),
                    )
                })
            } else {
                None
            };
            SectionDrawing {
                label: "SECTION A-A".to_string(),
                loops,
                open_segments,
                bbox_min: bmin,
                cut_line,
                axis,
                offset_mm: offset,
            }
        });

        // 6. Anti-overlap pass (WP-21.2): push every dimension text out of every other text's box,
        //    out of the title block / BOM strip and inside the frame.
        let bom_table = match &extras.bom {
            Some(bom) => bom_table(bom, &sheet)?,
            None => None,
        };
        let mut keep_clear = vec![sheet.title_block_rect()];
        if let Some(table) = &bom_table {
            keep_clear.push((table.rect_min, table.rect_max));
        }
        let dimension_text_overlaps = resolve_dimension_text_overlaps(&mut placed, &sheet, &keep_clear);

        // 7. Render the requested symbols; an unsupported kind is refused here, before any document
        //    is written, so a partial drawing is never delivered.
        let mut annotations = Vec::with_capacity(extras.annotations.len());
        for annotation in &extras.annotations {
            let geometry = annotation.render()?;
            annotations.push((annotation.label.clone(), geometry));
        }

        Ok(Self {
            layout,
            dims: placed,
            report,
            section,
            spec: spec.clone(),
            spec_projection: options.projection,
            sheet,
            bom: bom_table,
            annotations,
            dimension_text_overlaps,
        })
    }

    /// Generate the DXF document. Includes native `DIMENSION` entities (with anonymous dimension
    /// blocks), `TEXT` entities for the title block and view labels, section geometry + hatch lines.
    fn to_dxf(&self) -> String {
        let mut dxf = String::with_capacity(65536);
        write_dxf_preamble(&mut dxf);
        let mut handles = 0x100;
        let mut dim_blocks: Vec<String> = Vec::new();

        // Views.
        for placed in &self.layout.views {
            for seg in &placed.segments {
                let a = placed.to_sheet(seg.p1);
                let b = placed.to_sheet(seg.p2);
                write_dxf_line(&mut dxf, layer_name(seg.layer), a, b, &mut handles);
            }
            for curve in &placed.curves {
                write_dxf_curve(&mut dxf, curve, placed, &mut handles);
            }
            write_dxf_text(
                &mut dxf,
                "DRAWING_LABELS",
                Point2::new(placed.origin.x, placed.origin.y + placed.sheet_height() + 6.0),
                &placed.label,
                3.0,
                0.0,
                &mut handles,
            );
        }

        // Dimensions (+ their anonymous blocks are emitted in the BLOCKS section).
        let mut dimension_entities = String::new();
        for (i, dim) in self.dims.iter().enumerate() {
            let (block, block_text, entity) = render_dimension(i + 1, dim, &mut handles);
            dim_blocks.push(block);
            dimension_entities.push_str(&block_text);
            dxf.push_str(&entity);
        }

        // Section view.
        if let Some(section) = &self.section {
            for lp in &section.loops {
                for w in lp.windows(2) {
                    write_dxf_line(&mut dxf, "SECTION_VIEW", w[0], w[1], &mut handles);
                }
                if let (Some(first), Some(last)) = (lp.first(), lp.last()) {
                    write_dxf_line(&mut dxf, "SECTION_VIEW", *last, *first, &mut handles);
                }
            }
            for (a, b) in &section.open_segments {
                write_dxf_line(&mut dxf, "SECTION_VIEW", *a, *b, &mut handles);
            }
            for (a, b) in hatch_lines(&section.loops, 4.0, std::f64::consts::FRAC_PI_4) {
                write_dxf_line(&mut dxf, "SECTION_HATCH", a, b, &mut handles);
            }
            write_dxf_text(
                &mut dxf,
                "DRAWING_LABELS",
                Point2::new(section.bbox_min.x, section.bbox_min.y - 8.0),
                &section.label,
                3.0,
                0.0,
                &mut handles,
            );
            write_dxf_text(
                &mut dxf,
                "DRAWING_LABELS",
                Point2::new(section.bbox_min.x, section.bbox_min.y - 13.0),
                &format!(
                    "SECTION PLANE {} = {:.3}",
                    section_axis_letter(section.axis),
                    section.offset_mm
                ),
                2.5,
                0.0,
                &mut handles,
            );
            if let Some((a, b)) = section.cut_line {
                write_dxf_line(&mut dxf, "SECTION_LINE", a, b, &mut handles);
                write_dxf_text(
                    &mut dxf,
                    "SECTION_LINE",
                    Point2::new(a.x, a.y + 3.0),
                    "A",
                    3.0,
                    0.0,
                    &mut handles,
                );
                write_dxf_text(
                    &mut dxf,
                    "SECTION_LINE",
                    Point2::new(b.x, b.y + 3.0),
                    "A",
                    3.0,
                    0.0,
                    &mut handles,
                );
            }
        }

        // Sheet frame (WP-21.2: the border the drawing is clipped to).
        for (p1, p2) in frame_lines(&self.sheet) {
            write_dxf_line(&mut dxf, "FRAME", p1, p2, &mut handles);
        }

        // BOM table (above the title block).
        if let Some(table) = &self.bom {
            for (p1, p2) in bom_lines(table) {
                write_dxf_line(&mut dxf, ANNOTATION_LAYER_BOM, p1, p2, &mut handles);
            }
            for (p, text, height) in bom_texts(table) {
                write_dxf_text(&mut dxf, ANNOTATION_LAYER_BOM, p, &text, height, 0.0, &mut handles);
            }
        }

        // Drafting symbols (GD&T frames, surface texture, welds, callouts).
        for (_label, geometry) in &self.annotations {
            for (p1, p2) in &geometry.lines {
                write_dxf_line(&mut dxf, geometry.layer, *p1, *p2, &mut handles);
            }
            for (centre, radius, start_deg, end_deg) in &geometry.arcs {
                write_dxf_arc(
                    &mut dxf,
                    geometry.layer,
                    *centre,
                    *radius,
                    *start_deg,
                    *end_deg,
                    &mut handles,
                );
            }
            for (p, text, height, rotation) in &geometry.texts {
                write_dxf_text(&mut dxf, geometry.layer, *p, text, *height, *rotation, &mut handles);
            }
        }

        // Title block.
        for (layer, p, text, height, rotation) in
            title_block_entities(&self.spec, &self.layout, &self.sheet, self.spec_projection)
        {
            write_dxf_text(&mut dxf, layer, p, &text, height, rotation, &mut handles);
        }
        for (p1, p2) in title_block_lines(&self.sheet) {
            write_dxf_line(&mut dxf, "TITLE_BLOCK", p1, p2, &mut handles);
        }

        // BLOCKS + TABLES sections are pre-written by the preamble; splice the dimension blocks in
        // right before ENTITIES so DIMENSION entities can reference them.
        let marker = "0\nSECTION\n2\nENTITIES\n";
        if let Some(pos) = dxf.find(marker) {
            let mut blocks = String::new();
            write_dxf_blocks_section(&mut blocks, &dim_blocks);
            dxf.insert_str(pos, &blocks);
        }
        dxf.push_str(&dimension_entities);
        write_dxf_end(&mut dxf);
        dxf
    }

    fn to_svg(&self) -> String {
        let mut svg = String::with_capacity(32768);
        writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" width="{:.0}" height="{:.0}">"#,
            self.sheet.width_mm(),
            self.sheet.height_mm(),
            self.sheet.width_mm(),
            self.sheet.height_mm()
        )
        .unwrap();
        let sheet_height = self.sheet.height_mm();
        let y_down = |p: Point2<f64>| -> (f64, f64) { (p.x, sheet_height - p.y) };
        // Sheet frame + title block frame.
        let frame = self.sheet.frame_rect();
        let a = y_down(frame.0);
        let b = y_down(frame.1);
        writeln!(
            svg,
            r##"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="none" stroke="#0f172a" stroke-width="0.7"/>"##,
            a.0,
            b.1,
            b.0 - a.0,
            a.1 - b.1
        )
        .unwrap();
        for (p1, p2) in title_block_lines(&self.sheet) {
            let a = y_down(p1);
            let b = y_down(p2);
            writeln!(
                svg,
                r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#0f172a" stroke-width="0.35"/>"##,
                a.0, a.1, b.0, b.1
            )
            .unwrap();
        }
        for placed in &self.layout.views {
            for seg in &placed.segments {
                let p1 = y_down(placed.to_sheet(seg.p1));
                let p2 = y_down(placed.to_sheet(seg.p2));
                let (stroke, width, dash) = svg_style(seg.layer);
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="{}" stroke-width="{}"{} />"##,
                    p1.0, p1.1, p2.0, p2.1, stroke, width, dash
                )
                .unwrap();
            }
            for curve in &placed.curves {
                let (stroke, width, dash) = svg_style(curve.layer());
                match curve {
                    HlrCurve2D::Circle { center, radius, .. } => {
                        let c = y_down(placed.to_sheet(*center));
                        writeln!(
                            svg,
                            r#"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="none" stroke="{}" stroke-width="{}"{} />"#,
                            c.0,
                            c.1,
                            radius * placed.scale,
                            stroke,
                            width,
                            dash
                        )
                        .unwrap();
                    }
                    HlrCurve2D::Ellipse {
                        center,
                        semi_major,
                        semi_minor,
                        rotation_rad,
                        ..
                    } => {
                        let c = y_down(placed.to_sheet(*center));
                        writeln!(
                            svg,
                            r#"<ellipse cx="{:.3}" cy="{:.3}" rx="{:.3}" ry="{:.3}" transform="rotate({:.6} {:.3} {:.3})" fill="none" stroke="{}" stroke-width="{}"{} />"#,
                            c.0,
                            c.1,
                            semi_major * placed.scale,
                            semi_minor * placed.scale,
                            -rotation_rad.to_degrees(),
                            c.0,
                            c.1,
                            stroke,
                            width,
                            dash
                        )
                        .unwrap();
                    }
                    HlrCurve2D::Polyline { points, .. } => {
                        let mut d = String::new();
                        for (i, p) in points.iter().enumerate() {
                            let s = y_down(placed.to_sheet(*p));
                            if i == 0 {
                                write!(d, "M{:.3},{:.3} ", s.0, s.1).unwrap();
                            } else {
                                write!(d, "L{:.3},{:.3} ", s.0, s.1).unwrap();
                            }
                        }
                        writeln!(
                            svg,
                            r##"<path d="{}" fill="none" stroke="{}" stroke-width="{}"{} />"##,
                            d.trim_end(),
                            stroke,
                            width,
                            dash
                        )
                        .unwrap();
                    }
                    HlrCurve2D::Arc { .. } => {
                        // WP-18.2: a projected conic edge is a real elliptical arc, so the SVG
                        // carries an `A` command (with a true parameter range) instead of chords.
                        let Some((start_v, end_v, sweep)) = curve.arc_span() else {
                            continue;
                        };
                        let start = y_down(placed.to_sheet(start_v));
                        let end = y_down(placed.to_sheet(end_v));
                        let HlrCurve2D::Arc {
                            semi_major,
                            semi_minor,
                            rotation_rad,
                            ccw,
                            ..
                        } = curve
                        else {
                            continue;
                        };
                        writeln!(
                            svg,
                            r#"<path d="M{:.3},{:.3} A{:.3},{:.3} {:.6} {} {} {:.3},{:.3}" fill="none" stroke="{}" stroke-width="{}"{} />"#,
                            start.0,
                            start.1,
                            semi_major * placed.scale,
                            semi_minor * placed.scale,
                            -rotation_rad.to_degrees(),
                            u8::from(sweep.abs() > std::f64::consts::PI),
                            if *ccw { 0 } else { 1 },
                            end.0,
                            end.1,
                            stroke,
                            width,
                            dash
                        )
                        .unwrap();
                    }
                    HlrCurve2D::Spline { .. } => {
                        write_svg_spline_curve(&mut svg, placed, curve, stroke, width, dash, true);
                    }
                }
            }
            let label = y_down(Point2::new(
                placed.origin.x,
                placed.origin.y + placed.sheet_height() + 6.0,
            ));
            writeln!(
                svg,
                r##"<text x="{:.2}" y="{:.2}" fill="#0f172a" font-size="3.2" font-family="monospace">{}</text>"##,
                label.0, label.1, placed.label
            )
            .unwrap();
        }
        // Dimensions.
        for (i, dim) in self.dims.iter().enumerate() {
            for (seg, layer) in dimension_graphic(dim) {
                let p1 = y_down(seg.0);
                let p2 = y_down(seg.1);
                let (stroke, width, _) = svg_style(layer);
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="{}" stroke-width="{}" />"##,
                    p1.0, p1.1, p2.0, p2.1, stroke, width
                )
                .unwrap();
            }
            let text_pos = dimension_text_position(dim);
            let p = y_down(text_pos);
            let rotation = if dim.kind == DrawingDimensionKind::Vertical {
                "-90"
            } else {
                "0"
            };
            writeln!(
                svg,
                r##"<text x="{:.3}" y="{:.3}" fill="#b91c1c" font-size="3.2" font-family="monospace" transform="rotate({} {:.3} {:.3})">{}</text>"##,
                p.0,
                p.1,
                rotation,
                p.0,
                p.1,
                svg_dimension_text(dim)
            )
            .unwrap();
            let _ = i;
        }
        // Section.
        if let Some(section) = &self.section {
            for (a, b) in hatch_lines(&section.loops, 4.0, std::f64::consts::FRAC_PI_4) {
                let p1 = y_down(a);
                let p2 = y_down(b);
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#38bdf8" stroke-width="0.25"/>"##,
                    p1.0, p1.1, p2.0, p2.1
                )
                .unwrap();
            }
            for lp in &section.loops {
                let mut d = String::new();
                for (k, p) in lp.iter().enumerate() {
                    let s = y_down(*p);
                    if k == 0 {
                        write!(d, "M{:.3},{:.3} ", s.0, s.1).unwrap();
                    } else {
                        write!(d, "L{:.3},{:.3} ", s.0, s.1).unwrap();
                    }
                }
                d.push('Z');
                writeln!(
                    svg,
                    r##"<path d="{}" fill="none" stroke="#0f172a" stroke-width="0.5"/>"##,
                    d
                )
                .unwrap();
            }
            for (a, b) in &section.open_segments {
                let p1 = y_down(*a);
                let p2 = y_down(*b);
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#0f172a" stroke-width="0.5"/>"##,
                    p1.0, p1.1, p2.0, p2.1
                )
                .unwrap();
            }
            if let Some((a, b)) = section.cut_line {
                let p1 = y_down(a);
                let p2 = y_down(b);
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#b91c1c" stroke-width="0.4" stroke-dasharray="3,1,1,1"/>"##,
                    p1.0, p1.1, p2.0, p2.1
                )
                .unwrap();
            }
            let lp = y_down(Point2::new(section.bbox_min.x, section.bbox_min.y - 8.0));
            writeln!(
                svg,
                r##"<text x="{:.2}" y="{:.2}" fill="#0f172a" font-size="3.2" font-family="monospace">{}</text>"##,
                lp.0, lp.1, section.label
            )
            .unwrap();
        }
        // BOM table (above the title block) and the placed drafting symbols.
        if let Some(table) = &self.bom {
            for (p1, p2) in bom_lines(table) {
                let a = y_down(p1);
                let b = y_down(p2);
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#0f172a" stroke-width="0.35"/>"##,
                    a.0, a.1, b.0, b.1
                )
                .unwrap();
            }
            for (p, text, height) in bom_texts(table) {
                let anchor = y_down(p);
                writeln!(
                    svg,
                    r##"<text x="{:.3}" y="{:.3}" fill="#0f172a" font-size="{:.2}" font-family="monospace">{}</text>"##,
                    anchor.0, anchor.1, height, text
                )
                .unwrap();
            }
        }
        for (_label, geometry) in &self.annotations {
            for (p1, p2) in &geometry.lines {
                let a = y_down(*p1);
                let b = y_down(*p2);
                writeln!(
                    svg,
                    r##"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="#7c3aed" stroke-width="0.35"/>"##,
                    a.0, a.1, b.0, b.1
                )
                .unwrap();
            }
            for (centre, radius, start_deg, end_deg) in &geometry.arcs {
                let sweep = (end_deg - start_deg).rem_euclid(360.0);
                let p0 = y_down(Point2::new(
                    centre.x + radius * start_deg.to_radians().cos(),
                    centre.y + radius * start_deg.to_radians().sin(),
                ));
                let end = start_deg + sweep;
                let p1 = y_down(Point2::new(
                    centre.x + radius * end.to_radians().cos(),
                    centre.y + radius * end.to_radians().sin(),
                ));
                writeln!(
                    svg,
                    r##"<path d="M{:.3},{:.3} A{:.3},{:.3} 0 {} 1 {:.3},{:.3}" fill="none" stroke="#7c3aed" stroke-width="0.35"/>"##,
                    p0.0,
                    p0.1,
                    radius,
                    radius,
                    u8::from(sweep > 180.0),
                    p1.0,
                    p1.1
                )
                .unwrap();
            }
            for (p, text, height, rotation) in geometry.svg_texts() {
                let anchor = y_down(*p);
                let rot = if rotation.abs() > 1e-9 { -rotation } else { 0.0 };
                writeln!(
                    svg,
                    r##"<text x="{:.3}" y="{:.3}" fill="#7c3aed" font-size="{:.2}" font-family="monospace" transform="rotate({:.2} {:.3} {:.3})">{}</text>"##,
                    anchor.0, anchor.1, height.max(2.0), rot, anchor.0, anchor.1, text
                )
                .unwrap();
            }
        }
        for (layer, p, text, height, rotation) in
            title_block_entities(&self.spec, &self.layout, &self.sheet, self.spec_projection)
        {
            let s = y_down(p);
            let rot = if rotation.abs() > 1e-9 { -rotation } else { 0.0 };
            writeln!(
                svg,
                r##"<text x="{:.3}" y="{:.3}" fill="#0f172a" font-size="{:.2}" font-family="monospace" transform="rotate({:.2} {:.3} {:.3})">{}</text>"##,
                s.0, s.1, height.max(2.0), rot, s.0, s.1, text
            )
            .unwrap();
            let _ = layer;
        }
        writeln!(svg, "</svg>").unwrap();
        svg
    }
}

fn top_width(layout: &ThreeViewLayout) -> f64 {
    layout
        .view(OrthoProjectionView::Top)
        .map(|v| v.sheet_width())
        .unwrap_or(0.0)
}

fn svg_style(layer: HlrLineLayer) -> (&'static str, &'static str, &'static str) {
    match layer {
        HlrLineLayer::VisibleOutline => ("#0f172a", "0.5", ""),
        HlrLineLayer::HiddenDashed => ("#2563eb", "0.25", r#" stroke-dasharray="2,1.5""#),
        HlrLineLayer::CenterAxis => ("#dc2626", "0.18", r#" stroke-dasharray="4,1,1,1""#),
    }
}

/// SVG path data for a [`HlrCurve2D::Spline`], plus whether the path is the **exact** curve.
///
/// SVG 1.1 has no spline primitive. A non-rational B-spline of degree ≤ 3 is exactly a chain of
/// Bézier segments, so it is written as such (`Q`/`C`, exact). Anything else (rational weights or a
/// higher degree) cannot be represented exactly, so the returned path is a 64-point trace of the
/// exact curve and the caller labels it as disclosed (`data-aether-exact="trace"`) — the DXF channel
/// writes the very same edge as a native `SPLINE`, so no exactness is lost where the format can
/// carry it.
fn svg_spline_path(placed: &HlrPlacedView, curve: &HlrCurve2D, flip_y: bool) -> Option<(String, bool, String)> {
    let HlrCurve2D::Spline {
        degree,
        poles,
        knots,
        weights,
        ..
    } = curve
    else {
        return None;
    };
    let map = |p: Point2<f64>| -> (f64, f64) {
        let q = placed.to_sheet(p);
        if flip_y {
            (q.x, A3_HEIGHT_MM - q.y)
        } else {
            (q.x, q.y)
        }
    };
    let mut d = String::new();
    // An exact decomposition, or a named reason why SVG 1.1 cannot carry this curve exactly.
    let mut reason = String::new();
    let decomposed = match spline_bezier_segments(*degree, poles, knots, weights) {
        Ok(segments) => Some(segments),
        Err(error) => {
            reason = error;
            None
        }
    };
    if let Some(segments) = decomposed {
        let mut started = false;
        for segment in segments {
            let head = map(segment[0]);
            if !started {
                write!(d, "M{:.3},{:.3} ", head.0, head.1).unwrap();
                started = true;
            }
            match segment.len() {
                2 => {
                    let p = map(segment[1]);
                    write!(d, "L{:.3},{:.3} ", p.0, p.1).unwrap();
                }
                3 => {
                    let c = map(segment[1]);
                    let p = map(segment[2]);
                    write!(d, "Q{:.3},{:.3} {:.3},{:.3} ", c.0, c.1, p.0, p.1).unwrap();
                }
                _ => {
                    let c1 = map(segment[1]);
                    let c2 = map(segment[2]);
                    let p = map(segment[3]);
                    write!(
                        d,
                        "C{:.3},{:.3} {:.3},{:.3} {:.3},{:.3} ",
                        c1.0, c1.1, c2.0, c2.1, p.0, p.1
                    )
                    .unwrap();
                }
            }
        }
        return Some((d.trim_end().to_string(), true, String::new()));
    }
    let (first_knot, last_knot) = match (knots.first(), knots.last()) {
        (Some(first), Some(last)) if last > first => (*first, *last),
        _ => (0.0, 1.0),
    };
    for index in 0..=64 {
        let t = first_knot + (last_knot - first_knot) * (index as f64) / 64.0;
        let Some(point) = spline_point_at(*degree, poles, knots, weights, t) else {
            continue;
        };
        let p = map(point);
        if d.is_empty() {
            write!(d, "M{:.3},{:.3} ", p.0, p.1).unwrap();
        } else {
            write!(d, "L{:.3},{:.3} ", p.0, p.1).unwrap();
        }
    }
    Some((d.trim_end().to_string(), false, reason))
}

/// Write a [`HlrCurve2D::Spline`] as an SVG path (see [`svg_spline_path`]).
fn write_svg_spline_curve(
    svg: &mut String,
    placed: &HlrPlacedView,
    curve: &HlrCurve2D,
    stroke: &str,
    width: &str,
    dash: &str,
    flip_y: bool,
) {
    let Some((path, exact, reason)) = svg_spline_path(placed, curve, flip_y) else {
        return;
    };
    if !exact {
        writeln!(svg, "<!-- aether: spline_to_bezier: {reason} -->").unwrap();
        writeln!(
            svg,
            "<!-- aether: this B-spline edge cannot be represented exactly in SVG 1.1 (no rational \
or degree>3 curve primitive); the path below is a 64-point trace of the exact curve. The DXF \
channel writes it as a native SPLINE. -->"
        )
        .unwrap();
    }
    writeln!(
        svg,
        r##"<path d="{}" fill="none" stroke="{}" stroke-width="{}"{} data-aether-exact="{}" />"##,
        path,
        stroke,
        width,
        dash,
        if exact { "spline" } else { "trace" }
    )
    .unwrap();
}

fn write_svg_curve(svg: &mut String, placed: &HlrPlacedView, curve: &HlrCurve2D) {
    let (stroke, width, dash) = match curve.layer() {
        HlrLineLayer::VisibleOutline => ("#f8fafc", "0.5", ""),
        HlrLineLayer::HiddenDashed => ("#38bdf8", "0.25", r#" stroke-dasharray="2,1.5""#),
        HlrLineLayer::CenterAxis => ("#f43f5e", "0.18", r#" stroke-dasharray="4,1,1,1""#),
    };
    match curve {
        HlrCurve2D::Circle { center, radius, .. } => {
            let c = placed.to_sheet(*center);
            writeln!(
                svg,
                r#"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="none" stroke="{}" stroke-width="{}"{} />"#,
                c.x,
                c.y,
                radius * placed.scale,
                stroke,
                width,
                dash
            )
            .unwrap();
        }
        HlrCurve2D::Ellipse {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            ..
        } => {
            let c = placed.to_sheet(*center);
            writeln!(
                svg,
                r#"<ellipse cx="{:.3}" cy="{:.3}" rx="{:.3}" ry="{:.3}" transform="rotate({:.6} {:.3} {:.3})" fill="none" stroke="{}" stroke-width="{}"{} />"#,
                c.x,
                c.y,
                semi_major * placed.scale,
                semi_minor * placed.scale,
                rotation_rad.to_degrees(),
                c.x,
                c.y,
                stroke,
                width,
                dash
            )
            .unwrap();
        }
        HlrCurve2D::Polyline { points, .. } => {
            if points.len() >= 2 {
                let mut d = String::new();
                for (i, p) in points.iter().enumerate() {
                    let s = placed.to_sheet(*p);
                    if i == 0 {
                        write!(d, "M{:.3},{:.3} ", s.x, s.y).unwrap();
                    } else {
                        write!(d, "L{:.3},{:.3} ", s.x, s.y).unwrap();
                    }
                }
                writeln!(
                    svg,
                    r##"<path d="{}" fill="none" stroke="{}" stroke-width="{}"{} />"##,
                    d.trim_end(),
                    stroke,
                    width,
                    dash
                )
                .unwrap();
            }
        }
        HlrCurve2D::Spline { .. } => write_svg_spline_curve(svg, placed, curve, stroke, width, dash, false),
        HlrCurve2D::Arc { .. } => {
            let Some((start_v, end_v, sweep)) = curve.arc_span() else {
                return;
            };
            let start = placed.to_sheet(start_v);
            let end = placed.to_sheet(end_v);
            let HlrCurve2D::Arc {
                semi_major,
                semi_minor,
                rotation_rad,
                ccw,
                ..
            } = curve
            else {
                return;
            };
            writeln!(
                svg,
                r#"<path d="M{:.3},{:.3} A{:.3},{:.3} {:.6} {} {} {:.3},{:.3}" fill="none" stroke="{}" stroke-width="{}"{} />"#,
                start.x,
                start.y,
                semi_major * placed.scale,
                semi_minor * placed.scale,
                rotation_rad.to_degrees(),
                u8::from(sweep.abs() > std::f64::consts::PI),
                if *ccw { 1 } else { 0 },
                end.x,
                end.y,
                stroke,
                width,
                dash
            )
            .unwrap();
        }
    }
}

fn layer_name(layer: HlrLineLayer) -> &'static str {
    match layer {
        HlrLineLayer::VisibleOutline => "VISIBLE_OUTLINE",
        HlrLineLayer::HiddenDashed => "HIDDEN_DASHED",
        HlrLineLayer::CenterAxis => "CENTER_AXIS",
    }
}

/// Format a dimension value the way an engineering drawing prints it: integers without a decimal
/// point, other values with three decimals.
pub fn format_dimension_value(value_mm: f64) -> String {
    if (value_mm - value_mm.round()).abs() < 1e-9 {
        format!("{:.0}", value_mm)
    } else {
        format!("{:.3}", value_mm)
    }
}

// ---------------------------------------------------------------------------
// WP-21.2 · dimension text boxes and the anti-overlap pass
// ---------------------------------------------------------------------------

/// Cap height of a dimension value text, millimetres (the `40` group of the emitted `TEXT`).
pub const DIMENSION_TEXT_HEIGHT_MM: f64 = 3.0;
/// Advance of one glyph as a fraction of the cap height.
///
/// This is the *reading convention* the layout and its verifier share: DXF/ISO 3098 lettering
/// advances about 0.7–0.8 of the cap height per glyph, so a box built with 0.75 is a fair envelope.
/// The layout keeps a 1 mm clearance on top of it, so a reader using a narrower metric cannot find an
/// overlap the layout claims does not exist.
pub const TEXT_ADVANCE_RATIO: f64 = 0.75;
/// Clearance the anti-overlap pass keeps between two text boxes, millimetres.
pub const DIMENSION_TEXT_CLEARANCE_MM: f64 = 1.0;

/// An axis-aligned box on the sheet, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetTextBox {
    pub min: Point2<f64>,
    pub max: Point2<f64>,
}

impl SheetTextBox {
    pub fn new(min: Point2<f64>, max: Point2<f64>) -> Self {
        Self { min, max }
    }

    pub fn width(self) -> f64 {
        (self.max.x - self.min.x).max(0.0)
    }

    pub fn height(self) -> f64 {
        (self.max.y - self.min.y).max(0.0)
    }

    /// Strict interior overlap: touching edges do not count (a text may sit flush against another).
    pub fn overlaps(self, other: Self) -> bool {
        self.min.x < other.max.x - 1e-9
            && other.min.x < self.max.x - 1e-9
            && self.min.y < other.max.y - 1e-9
            && other.min.y < self.max.y - 1e-9
    }

    /// The box grown by `margin` on every side.
    pub fn inflated(self, margin: f64) -> Self {
        Self {
            min: Point2::new(self.min.x - margin, self.min.y - margin),
            max: Point2::new(self.max.x + margin, self.max.y + margin),
        }
    }

    /// Whether the box lies inside `frame` (bottom-left, top-right).
    pub fn inside(self, frame: (Point2<f64>, Point2<f64>)) -> bool {
        self.min.x >= frame.0.x - 1e-9
            && self.min.y >= frame.0.y - 1e-9
            && self.max.x <= frame.1.x + 1e-9
            && self.max.y <= frame.1.y + 1e-9
    }
}

/// Glyph count of a DXF text: `%%c` / `%%p` / `%%d` are one glyph each, not three.
fn dxf_glyph_count(text: &str) -> usize {
    text.matches("%%c").count()
        + text.matches("%%p").count()
        + text.matches("%%d").count()
        + text
            .replace("%%c", "")
            .replace("%%p", "")
            .replace("%%d", "")
            .chars()
            .count()
}

/// The sheet box a `TEXT` occupies: anchored at the left end of its baseline, rotated CCW.
pub fn sheet_text_box(anchor: Point2<f64>, text: &str, height: f64, rotation_deg: f64) -> SheetTextBox {
    let advance = dxf_glyph_count(text) as f64 * height * TEXT_ADVANCE_RATIO;
    let (sin, cos) = rotation_deg.to_radians().sin_cos();
    if cos.abs() >= 0.5 {
        // Horizontal text: the baseline runs along +X, the glyphs stand up in +Y.
        SheetTextBox::new(anchor, Point2::new(anchor.x + advance, anchor.y + height))
    } else if sin > 0.0 {
        // 90° text: the baseline runs along +Y, the glyphs stand out in -X.
        SheetTextBox::new(
            Point2::new(anchor.x - height, anchor.y),
            Point2::new(anchor.x, anchor.y + advance),
        )
    } else {
        // 270° text: the baseline runs along -Y, the glyphs stand out in +X.
        SheetTextBox::new(
            Point2::new(anchor.x, anchor.y - advance),
            Point2::new(anchor.x + height, anchor.y),
        )
    }
}

/// The box of one placed dimension's value text.
fn dimension_text_box(dim: &PlacedDimension) -> SheetTextBox {
    sheet_text_box(
        dimension_text_position(dim),
        &dimension_plain_text(dim),
        DIMENSION_TEXT_HEIGHT_MM,
        dimension_text_rotation(dim),
    )
}

/// Rotation of a dimension's value text (`90` for a vertical dimension, `0` otherwise).
fn dimension_text_rotation(dim: &PlacedDimension) -> f64 {
    if dim.kind == DrawingDimensionKind::Vertical {
        90.0
    } else {
        0.0
    }
}

/// Signature of one sheet conflict class, used by [`resolve_dimension_text_overlaps`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextConflict {
    Overlap,
    OutsideFrame,
    OnTable,
}

/// Every text conflict on the finished sheet: `(dimension index, class)`.
///
/// Measured on the placed geometry, not on a counter: the writer carries this number in
/// [`DrawingExport::dimension_text_overlaps`] so a caller can check a delivered drawing.
fn dimension_text_conflicts(
    dims: &[PlacedDimension],
    sheet: &SheetFormat,
    keep_clear: &[(Point2<f64>, Point2<f64>)],
) -> Vec<(usize, TextConflict)> {
    let frame = sheet.frame_rect();
    let boxes: Vec<SheetTextBox> = dims.iter().map(dimension_text_box).collect();
    let mut out = Vec::new();
    for (index, box_) in boxes.iter().enumerate() {
        if !box_.inside(frame) {
            out.push((index, TextConflict::OutsideFrame));
        }
        for (min, max) in keep_clear {
            if box_.overlaps(SheetTextBox::new(*min, *max)) {
                out.push((index, TextConflict::OnTable));
            }
        }
        for (other, other_box) in boxes.iter().enumerate() {
            if other <= index {
                continue;
            }
            if box_.overlaps(*other_box) {
                out.push((index, TextConflict::Overlap));
            }
        }
    }
    out
}

/// Push dimension texts apart until no two boxes overlap, nothing sits on the title block / BOM and
/// everything is inside the frame.
///
/// Greedy and deterministic: dimensions are placed in their authored order, and each one takes the
/// first offset (from a fixed ± ladder, in millimetres) that is conflict-free. A dimension that cannot
/// be placed cleanly keeps its nominal position and its conflict stays in the returned count — the
/// drawing says so instead of pretending.
fn resolve_dimension_text_overlaps(
    dims: &mut [PlacedDimension],
    sheet: &SheetFormat,
    keep_clear: &[(Point2<f64>, Point2<f64>)],
) -> usize {
    let frame = sheet.frame_rect();
    let clear_boxes = keep_clear.to_vec();
    let mut accepted: Vec<SheetTextBox> = Vec::new();
    const SHIFT_LADDER_MM: [f64; 29] = [
        0.0, 4.0, -4.0, 8.0, -8.0, 12.0, -12.0, 16.0, -16.0, 20.0, -20.0, 24.0, -24.0, 28.0, -28.0, 32.0, -32.0, 36.0,
        -36.0, 40.0, -40.0, 44.0, -44.0, 48.0, -48.0, 52.0, -52.0, 56.0, -56.0,
    ];
    for dim in dims.iter_mut() {
        let mut placed = false;
        for shift in SHIFT_LADDER_MM {
            dim.text_shift = shift;
            let candidate = dimension_text_box(dim).inflated(DIMENSION_TEXT_CLEARANCE_MM * 0.5);
            if !candidate.inside(frame) {
                continue;
            }
            if clear_boxes
                .iter()
                .any(|(min, max)| candidate.overlaps(SheetTextBox::new(*min, *max)))
            {
                continue;
            }
            if accepted.iter().any(|other| candidate.overlaps(*other)) {
                continue;
            }
            placed = true;
            break;
        }
        if !placed {
            dim.text_shift = 0.0;
        }
        accepted.push(dimension_text_box(dim));
    }
    dimension_text_conflicts(dims, sheet, keep_clear).len()
}

fn dimension_plain_text(dim: &PlacedDimension) -> String {
    let nominal = match dim.kind {
        DrawingDimensionKind::Diameter => format!("%%c{}", format_dimension_value(dim.value_mm)),
        DrawingDimensionKind::Radius => format!("R{}", format_dimension_value(dim.value_mm)),
        _ => format_dimension_value(dim.value_mm),
    };
    match dim.tolerance {
        // WP-I2 / M09: the DXF dimension text carries the band (`100 %%p0.02`), so a delivered
        // drawing states the tolerance instead of only the nominal.
        Some(tolerance) => format!("{nominal} {}", tolerance.format_dxf()),
        None => nominal,
    }
}

fn svg_dimension_text(dim: &PlacedDimension) -> String {
    let nominal = match dim.kind {
        DrawingDimensionKind::Diameter => format!("\u{2300}{}", format_dimension_value(dim.value_mm)),
        DrawingDimensionKind::Radius => format!("R{}", format_dimension_value(dim.value_mm)),
        _ => format_dimension_value(dim.value_mm),
    };
    match dim.tolerance {
        Some(tolerance) => format!("{nominal} {}", tolerance.format_text()),
        None => nominal,
    }
}

/// Compute the graphic lines of one dimension: extension lines, dimension line and arrowheads.
fn dimension_graphic(dim: &PlacedDimension) -> Vec<((Point2<f64>, Point2<f64>), HlrLineLayer)> {
    let mut out = Vec::new();
    match dim.kind {
        DrawingDimensionKind::Horizontal => {
            let offset = 12.0 + 9.0 * dim.stack as f64 + dim.text_shift;
            let y = dim.view_bbox_min.y - offset;
            out.push(((dim.a, Point2::new(dim.a.x, y + 1.5)), HlrLineLayer::CenterAxis));
            out.push(((dim.b, Point2::new(dim.b.x, y + 1.5)), HlrLineLayer::CenterAxis));
            out.push((
                (Point2::new(dim.a.x, y), Point2::new(dim.b.x, y)),
                HlrLineLayer::CenterAxis,
            ));
            out
        }
        DrawingDimensionKind::Vertical => {
            let offset = 14.0 + 9.0 * dim.stack as f64 + dim.text_shift;
            let x = dim.view_bbox_min.x - offset;
            out.push(((dim.a, Point2::new(x - 1.5, dim.a.y)), HlrLineLayer::CenterAxis));
            out.push(((dim.b, Point2::new(x - 1.5, dim.b.y)), HlrLineLayer::CenterAxis));
            out.push((
                (Point2::new(x, dim.a.y), Point2::new(x, dim.b.y)),
                HlrLineLayer::CenterAxis,
            ));
            out
        }
        DrawingDimensionKind::Diameter | DrawingDimensionKind::Radius => {
            let center = dim.a;
            let rim = dim.b;
            let dir = (rim - center).try_normalize(1e-9).unwrap_or_else(Vector2::x);
            let leader_len = dimension_leader_length(dim);
            let leader_end = rim + dir * leader_len;
            out.push((
                (center - dir * ((rim - center).norm() + 2.0), leader_end),
                HlrLineLayer::CenterAxis,
            ));
            let text_anchor = leader_end;
            out.push(((rim, text_anchor), HlrLineLayer::CenterAxis));
            out
        }
    }
}

/// Leader length of a diameter / radius dimension: the nominal 18 mm plus the anti-overlap shift.
fn dimension_leader_length(dim: &PlacedDimension) -> f64 {
    (18.0 + dim.text_shift).max(4.0)
}

fn dimension_text_position(dim: &PlacedDimension) -> Point2<f64> {
    match dim.kind {
        DrawingDimensionKind::Horizontal => {
            let y = dim.view_bbox_min.y - (12.0 + 9.0 * dim.stack as f64 + dim.text_shift) + 2.5;
            Point2::new((dim.a.x + dim.b.x) * 0.5, y)
        }
        DrawingDimensionKind::Vertical => {
            let x = dim.view_bbox_min.x - (14.0 + 9.0 * dim.stack as f64 + dim.text_shift);
            Point2::new(x - 3.0, (dim.a.y + dim.b.y) * 0.5)
        }
        DrawingDimensionKind::Diameter | DrawingDimensionKind::Radius => {
            let center = dim.a;
            let rim = dim.b;
            let dir = (rim - center).try_normalize(1e-9).unwrap_or_else(Vector2::x);
            rim + dir * dimension_leader_length(dim)
        }
    }
}

/// Anonymous block definition + entities for one DIMENSION entity (the dimension graphics live in
/// the anonymous block the entity references; the exact group-code subset is documented on
/// [`AnalyticalHlrEngine`]).
fn render_dimension(index: usize, dim: &PlacedDimension, handles: &mut u32) -> (String, String, String) {
    let block_name = format!("*D{}", index);
    let mut block = String::new();
    write!(
        block,
        "0\nBLOCK\n8\n0\n2\n{}\n70\n0\n10\n0.0\n20\n0.0\n30\n0.0\n3\n{}\n1\n\n",
        block_name, block_name
    )
    .unwrap();
    for (seg, layer) in dimension_graphic(dim) {
        *handles += 1;
        write!(
            block,
            "0\nLINE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n",
            layer_name(layer),
            seg.0.x,
            seg.0.y,
            seg.1.x,
            seg.1.y
        )
        .unwrap();
    }
    let text_pos = dimension_text_position(dim);
    let text_rotation = dimension_text_rotation(dim);
    write!(
        block,
        "0\nTEXT\n8\nDIMENSIONS\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n3.0\n1\n{}\n50\n{:.3}\n7\nSTANDARD\n",
        text_pos.x,
        text_pos.y,
        dimension_plain_text(dim),
        text_rotation
    )
    .unwrap();
    write!(block, "0\nENDBLK\n").unwrap();

    // Entity referencing the block. 70 = linear/diameter/radius type; 42 = actual measurement.
    //
    // This is the documented DXF-R2000 *subset* (see the note on `AnalyticalHlrEngine`): no group
    // 5/330/100, exactly one group 10 per entity, and group 40 is the leader length for
    // diameter/radius (never the measured radius/diameter — the exact measurement is group 42).
    let type_code = match dim.kind {
        DrawingDimensionKind::Diameter => 3,
        DrawingDimensionKind::Radius => 4,
        _ => 0,
    };
    let def_point = match dim.kind {
        DrawingDimensionKind::Horizontal => {
            let y = dim.view_bbox_min.y - (12.0 + 9.0 * dim.stack as f64 + dim.text_shift);
            Point2::new((dim.a.x + dim.b.x) * 0.5, y)
        }
        DrawingDimensionKind::Vertical => {
            let x = dim.view_bbox_min.x - (14.0 + 9.0 * dim.stack as f64 + dim.text_shift);
            Point2::new(x, (dim.a.y + dim.b.y) * 0.5)
        }
        // Diameter/radius: group 10 is a point on the circle.
        _ => dim.b,
    };
    let mut entity = String::new();
    write!(
        entity,
        "0\nDIMENSION\n8\nDIMENSIONS\n2\n{}\n3\nSTANDARD\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n",
        block_name, def_point.x, def_point.y, text_pos.x, text_pos.y
    )
    .unwrap();
    if type_code == 0 {
        // Linear: 13/14 = the two extension-line origins.
        write!(
            entity,
            "13\n{:.6}\n23\n{:.6}\n33\n0.0\n14\n{:.6}\n24\n{:.6}\n34\n0.0\n",
            dim.a.x, dim.a.y, dim.b.x, dim.b.y
        )
        .unwrap();
    } else {
        // Diameter/radius: 15 = centre, 40 = leader length.
        write!(
            entity,
            "15\n{:.6}\n25\n{:.6}\n35\n0.0\n40\n{:.6}\n",
            dim.a.x,
            dim.a.y,
            dimension_leader_length(dim)
        )
        .unwrap();
    }
    write!(
        entity,
        "70\n{}\n1\n{}\n42\n{:.6}\n",
        type_code,
        dimension_plain_text(dim),
        dim.value_mm
    )
    .unwrap();
    write!(entity, "1001\nAETHER\n1000\n{}\n1000\n{:.6}\n", dim.label, dim.value_mm).unwrap();
    (block, String::new(), entity)
}

// ---------------------------------------------------------------------------
// Title block
// ---------------------------------------------------------------------------

/// Bottom-left corner of the title block on `sheet`.
fn title_block_marker(sheet: &SheetFormat) -> (f64, f64) {
    let (min, _) = sheet.title_block_rect();
    (min.x, min.y)
}

/// Border of the title block plus its inner row / column dividers.
fn title_block_lines(sheet: &SheetFormat) -> Vec<(Point2<f64>, Point2<f64>)> {
    let (min, max) = sheet.title_block_rect();
    let (x0, y0) = (min.x, min.y);
    let (x1, y1) = (max.x, max.y);
    let width = x1 - x0;
    let height = y1 - y0;
    let mut out = vec![
        (Point2::new(x0, y0), Point2::new(x1, y0)),
        (Point2::new(x0, y1), Point2::new(x1, y1)),
        (Point2::new(x0, y0), Point2::new(x0, y1)),
        (Point2::new(x1, y0), Point2::new(x1, y1)),
    ];
    // Inner rows.
    for frac in [0.25, 0.5, 0.75] {
        let y = y0 + height * frac;
        out.push((Point2::new(x0, y), Point2::new(x1, y)));
    }
    // Column split for the header row.
    let xm = x0 + width * 0.55;
    out.push((Point2::new(xm, y0), Point2::new(xm, y1)));
    out
}

/// The four sides of the sheet frame (the inner border a drawing is clipped to).
fn frame_lines(sheet: &SheetFormat) -> Vec<(Point2<f64>, Point2<f64>)> {
    let (min, max) = sheet.frame_rect();
    vec![
        (min, Point2::new(max.x, min.y)),
        (Point2::new(max.x, min.y), max),
        (max, Point2::new(min.x, max.y)),
        (Point2::new(min.x, max.y), min),
    ]
}

/// Projection symbol text that matches the arrangement actually used.
fn projection_symbol(projection: ProjectionAngle) -> &'static str {
    match projection {
        ProjectionAngle::FirstAngle => "FIRST ANGLE",
        ProjectionAngle::ThirdAngle => "THIRD ANGLE",
    }
}

fn title_block_entities(
    spec: &DrawingSpec,
    layout: &ThreeViewLayout,
    sheet: &SheetFormat,
    projection: ProjectionAngle,
) -> Vec<(&'static str, Point2<f64>, String, f64, f64)> {
    let (x0, y0) = title_block_marker(sheet);
    let (min, max) = sheet.title_block_rect();
    let height = max.y - min.y;
    let width = max.x - min.x;
    let rows = height / 4.0;
    let mut out = Vec::new();
    let mut push = |x: f64, y: f64, text: String, h: f64| out.push(("TITLE_BLOCK", Point2::new(x, y), text, h, 0.0));
    push(
        x0 + 3.0,
        y0 + rows * 3.0 + 5.0,
        format!("PART NAME: {}", spec.part_name),
        4.5,
    );
    push(
        x0 + 3.0,
        y0 + rows * 2.0 + 5.0,
        format!("MATERIAL: {}", spec.material),
        3.2,
    );
    push(
        x0 + 3.0,
        y0 + rows + 5.0,
        format!("DRAWING NO: {}", spec.drawing_number),
        3.2,
    );
    push(x0 + 3.0, y0 + 5.0, format!("DATE: {}", spec.date), 3.2);
    let xm = x0 + width * 0.55;
    push(
        xm + 3.0,
        y0 + rows * 3.0 + 5.0,
        format!("SCALE: 1:{}", layout.scale_denominator),
        4.5,
    );
    push(xm + 3.0, y0 + rows * 2.0 + 5.0, format!("REV: {}", spec.revision), 3.2);
    push(
        xm + 3.0,
        y0 + rows + 5.0,
        format!("UNITS: {} / {}", spec.units, projection_symbol(projection)),
        3.2,
    );
    push(
        xm + 3.0,
        y0 + 5.0,
        format!("{} {}", sheet.standard.id(), sheet.size.label()),
        2.4,
    );
    push(xm + 3.0, y0 + 1.6, "DIMENSIONS FROM MODEL SOURCE".to_string(), 2.0);
    out
}

/// Row rectangles of a BOM table, bottom row first: `(cells, bottom-left, top-right)`.
fn bom_display_rows(table: &BomTable) -> Vec<(Vec<String>, Point2<f64>, Point2<f64>)> {
    let height = table.row_height_mm;
    let width = table.rect_max.x - table.rect_min.x;
    let mut out = Vec::new();
    if table.header_at_bottom {
        let mut y = table.rect_min.y;
        out.push((
            table.header.clone(),
            Point2::new(table.rect_min.x, y),
            Point2::new(table.rect_min.x + width, y + height),
        ));
        for row in &table.rows {
            y += height;
            out.push((
                row.clone(),
                Point2::new(table.rect_min.x, y),
                Point2::new(table.rect_min.x + width, y + height),
            ));
        }
    } else {
        let mut y = table.rect_max.y;
        out.push((
            table.header.clone(),
            Point2::new(table.rect_min.x, y - height),
            Point2::new(table.rect_min.x + width, y),
        ));
        for row in &table.rows {
            y -= height;
            out.push((
                row.clone(),
                Point2::new(table.rect_min.x, y - height),
                Point2::new(table.rect_min.x + width, y),
            ));
        }
    }
    out
}

/// The BOM cell borders and the column dividers, in sheet millimetres.
fn bom_lines(table: &BomTable) -> Vec<(Point2<f64>, Point2<f64>)> {
    let mut out = Vec::new();
    let (min, max) = (table.rect_min, table.rect_max);
    out.push((min, Point2::new(max.x, min.y)));
    out.push((Point2::new(min.x, max.y), max));
    out.push((min, Point2::new(min.x, max.y)));
    out.push((Point2::new(max.x, min.y), max));
    for (_, row_min, row_max) in bom_display_rows(table) {
        out.push((row_min, Point2::new(row_max.x, row_min.y)));
    }
    let mut x = min.x;
    for width in &table.column_widths {
        x += width;
        if x < max.x - 1e-9 {
            out.push((Point2::new(x, min.y), Point2::new(x, max.y)));
        }
    }
    out
}

/// The BOM cell texts with their anchors, in sheet millimetres.
fn bom_texts(table: &BomTable) -> Vec<(Point2<f64>, String, f64)> {
    let mut out = Vec::new();
    for (cells, row_min, row_max) in bom_display_rows(table) {
        let mut x = row_min.x;
        for (column, cell) in cells.iter().enumerate() {
            let width = table.column_widths.get(column).copied().unwrap_or(0.0);
            if !cell.is_empty() {
                out.push((Point2::new(x + 1.2, row_min.y + 2.4), cell.clone(), 2.6));
            }
            x += width;
        }
        let _ = row_max;
    }
    out
}

// ---------------------------------------------------------------------------
// Hatch generation
// ---------------------------------------------------------------------------

/// Generate 45-degree (configurable) hatch line segments clipped to even-odd contours.
pub fn hatch_lines(contours: &[Vec<Point2<f64>>], spacing_mm: f64, angle_rad: f64) -> Vec<(Point2<f64>, Point2<f64>)> {
    let spacing = spacing_mm.max(0.5);
    let (s, c) = angle_rad.sin_cos();
    let rot = |p: Point2<f64>| Point2::new(p.x * c + p.y * s, -p.x * s + p.y * c);
    let unrot = |p: Point2<f64>| Point2::new(p.x * c - p.y * s, p.x * s + p.y * c);
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let rotated: Vec<Vec<Point2<f64>>> = contours.iter().map(|lp| lp.iter().map(|&p| rot(p)).collect()).collect();
    for lp in &rotated {
        for p in lp {
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
        }
    }
    if !min_y.is_finite() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut y = min_y + spacing * 0.5;
    let max_lines = 20000usize;
    while y < max_y && out.len() < max_lines {
        let mut xs: Vec<f64> = Vec::new();
        for lp in &rotated {
            for w in lp.windows(2) {
                let (p, q) = (w[0], w[1]);
                if (p.y <= y && q.y > y) || (q.y <= y && p.y > y) {
                    let t = (y - p.y) / (q.y - p.y);
                    xs.push(p.x + t * (q.x - p.x));
                }
            }
            if let (Some(first), Some(last)) = (lp.first(), lp.last()) {
                let (p, q) = (*last, *first);
                if (p.y <= y && q.y > y) || (q.y <= y && p.y > y) {
                    let t = (y - p.y) / (q.y - p.y);
                    xs.push(p.x + t * (q.x - p.x));
                }
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut i = 0;
        while i + 1 < xs.len() {
            let (x0, x1) = (xs[i], xs[i + 1]);
            if x1 - x0 > 1e-6 {
                out.push((unrot(Point2::new(x0, y)), unrot(Point2::new(x1, y))));
            }
            i += 2;
        }
        y += spacing;
    }
    out
}

// ---------------------------------------------------------------------------
// DXF writer helpers
// ---------------------------------------------------------------------------

fn write_dxf_preamble(dxf: &mut String) {
    write!(
        dxf,
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n9\n$DIMSTYLE\n2\nSTANDARD\n\
         9\n$DIMTXT\n40\n3.0\n9\n$DIMASZ\n40\n2.5\n9\n$DIMDEC\n70\n3\n9\n$DIMSCALE\n40\n1.0\n\
         0\nENDSEC\n\
         0\nSECTION\n2\nTABLES\n\
         0\nTABLE\n2\nLTYPE\n70\n3\n\
         0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n\
         0\nLTYPE\n2\nDASHED\n70\n0\n3\nDashed __ __ __\n72\n65\n73\n2\n40\n3.0\n49\n2.0\n49\n-1.0\n\
         0\nLTYPE\n2\nDASHDOT\n70\n0\n3\nDash dot __ . __\n72\n65\n73\n4\n40\n5.0\n49\n4.0\n49\n-1.0\n49\n0.0\n49\n-1.0\n\
         0\nENDTAB\n\
         0\nTABLE\n2\nLAYER\n70\n17\n"
    )
    .unwrap();
    for (name, color, ltype) in [
        ("VISIBLE_OUTLINE", 7, "CONTINUOUS"),
        ("HIDDEN_DASHED", 4, "DASHED"),
        ("CENTER_AXIS", 1, "DASHDOT"),
        ("DIMENSIONS", 1, "CONTINUOUS"),
        ("DRAWING_LABELS", 7, "CONTINUOUS"),
        ("TITLE_BLOCK", 7, "CONTINUOUS"),
        ("FRAME", 7, "CONTINUOUS"),
        ("SECTION_VIEW", 7, "CONTINUOUS"),
        ("SECTION_HATCH", 4, "CONTINUOUS"),
        ("SECTION_LINE", 1, "DASHDOT"),
        ("DEFPOINTS", 8, "CONTINUOUS"),
        ("BOM", 7, "CONTINUOUS"),
        ("GD_T", 5, "CONTINUOUS"),
        ("SURFACE_FINISH", 5, "CONTINUOUS"),
        ("WELD", 5, "CONTINUOUS"),
        ("ANNOTATIONS", 5, "CONTINUOUS"),
        ("0", 7, "CONTINUOUS"),
    ] {
        write!(dxf, "0\nLAYER\n2\n{}\n70\n0\n62\n{}\n6\n{}\n", name, color, ltype).unwrap();
    }
    write!(
        dxf,
        "0\nENDTAB\n\
         0\nTABLE\n2\nSTYLE\n70\n1\n0\nSTYLE\n2\nSTANDARD\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n2.5\n3\ntxt\n4\n\n\
         0\nENDTAB\n\
         0\nTABLE\n2\nDIMSTYLE\n70\n1\n0\nDIMSTYLE\n2\nSTANDARD\n70\n0\n40\n1.0\n41\n2.5\n42\n0.625\n43\n3.0\n44\n1.25\n140\n3.0\n141\n2.5\n77\n1\n\
         0\nENDTAB\n\
         0\nTABLE\n2\nAPPID\n70\n1\n0\nAPPID\n2\nAETHER\n70\n0\n0\nENDTAB\n\
         0\nENDSEC\n\
         0\nSECTION\n2\nENTITIES\n"
    )
    .unwrap();
}

fn write_dxf_blocks_section(out: &mut String, blocks: &[String]) {
    out.push_str("0\nSECTION\n2\nBLOCKS\n");
    for b in blocks {
        out.push_str(b);
    }
    out.push_str("0\nENDSEC\n");
}

fn write_dxf_end(dxf: &mut String) {
    dxf.push_str("0\nENDSEC\n0\nEOF\n");
}

fn write_dxf_line(dxf: &mut String, layer: &str, p1: Point2<f64>, p2: Point2<f64>, handles: &mut u32) {
    *handles += 1;
    write!(
        dxf,
        "0\nLINE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n",
        layer, p1.x, p1.y, p2.x, p2.y
    )
    .unwrap();
}

/// A native `ARC` whose `50` / `51` group codes are **degrees** CCW (DXF reference), given degrees.
fn write_dxf_arc(
    dxf: &mut String,
    layer: &str,
    centre: Point2<f64>,
    radius: f64,
    start_deg: f64,
    end_deg: f64,
    handles: &mut u32,
) {
    *handles += 1;
    write!(
        dxf,
        "0\nARC\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n50\n{:.6}\n51\n{:.6}\n",
        layer,
        centre.x,
        centre.y,
        radius,
        start_deg.rem_euclid(360.0),
        end_deg.rem_euclid(360.0)
    )
    .unwrap();
}

fn write_dxf_text(
    dxf: &mut String,
    layer: &str,
    p: Point2<f64>,
    text: &str,
    height: f64,
    rotation: f64,
    handles: &mut u32,
) {
    *handles += 1;
    write!(
        dxf,
        "0\nTEXT\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.3}\n1\n{}\n50\n{:.3}\n7\nSTANDARD\n",
        layer, p.x, p.y, height, text, rotation
    )
    .unwrap();
}

fn write_dxf_curve(dxf: &mut String, curve: &HlrCurve2D, placed: &HlrPlacedView, handles: &mut u32) {
    match curve {
        HlrCurve2D::Circle { center, radius, layer } => {
            let c = placed.to_sheet(*center);
            *handles += 1;
            write!(
                dxf,
                "0\nCIRCLE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n",
                layer_name(*layer),
                c.x,
                c.y,
                radius * placed.scale
            )
            .unwrap();
        }
        HlrCurve2D::Ellipse {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            layer,
        } => {
            let c = placed.to_sheet(*center);
            *handles += 1;
            let (s, co) = rotation_rad.sin_cos();
            let major = Vector2::new(co, s) * (semi_major * placed.scale);
            write!(
                dxf,
                "0\nELLIPSE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n40\n{:.6}\n41\n0.0\n42\n{:.6}\n",
                layer_name(*layer),
                c.x,
                c.y,
                major.x,
                major.y,
                semi_minor / semi_major.max(1e-12),
                std::f64::consts::TAU
            )
            .unwrap();
        }
        HlrCurve2D::Polyline { points, layer } => {
            for w in points.windows(2) {
                let a = placed.to_sheet(w[0]);
                let b = placed.to_sheet(w[1]);
                write_dxf_line(dxf, layer_name(*layer), a, b, handles);
            }
        }
        HlrCurve2D::Arc {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            start_angle_rad,
            end_angle_rad,
            ccw,
            layer,
        } => {
            let c = placed.to_sheet(*center);
            *handles += 1;
            let (s, co) = rotation_rad.sin_cos();
            let major = Vector2::new(co, s) * (semi_major * placed.scale);
            let is_circle = (semi_major - semi_minor).abs() <= 1e-9 * semi_major.max(1.0);
            let (start_param, end_param) = if *ccw {
                (*start_angle_rad, *end_angle_rad)
            } else {
                (*end_angle_rad, *start_angle_rad)
            };
            if is_circle {
                // A circular arc in the view plane is a native `ARC`, not an `ELLIPSE` with a ratio
                // of 1: `ARC` is the entity a drafting package edits, snaps and dimensions. Group
                // 50/51 are **degrees** CCW, so the stored radians are converted here.
                write!(
                    dxf,
                    "0\nARC\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n50\n{:.6}\n51\n{:.6}\n",
                    layer_name(*layer),
                    c.x,
                    c.y,
                    semi_major * placed.scale,
                    start_param.to_degrees().rem_euclid(360.0),
                    end_param.to_degrees().rem_euclid(360.0)
                )
                .unwrap();
            } else {
                // A DXF `ELLIPSE` carries a real parameter range, so the arc stays exact. The range
                // is traversed CCW from 41 to 42, so a clockwise arc swaps the pair instead of
                // being drawn the wrong way round.
                write!(
                    dxf,
                    "0\nELLIPSE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n40\n{:.6}\n41\n{:.6}\n42\n{:.6}\n",
                    layer_name(*layer),
                    c.x,
                    c.y,
                    major.x,
                    major.y,
                    semi_minor / semi_major.max(1e-12),
                    start_param,
                    end_param
                )
                .unwrap();
            }
        }
        HlrCurve2D::Spline {
            degree,
            poles,
            knots,
            weights,
            layer,
        } => {
            // A native SPLINE: the model's own degree, knot vector, weights and projected poles.
            // Nothing here is approximated — an orthographic projection is affine and a rational
            // B-spline is invariant under affine maps.
            //
            // Group codes follow the DXF reference (**not** an internal convention): `70` = spline
            // flags (bit 1 closed, 2 periodic, 4 rational, 8 planar, 16 linear), `71` = degree,
            // `72` = **number of knots**, `73` = **number of control points**, `74` = number of fit
            // points, `40` = one knot value per knot, `41` = one weight per control point (rational
            // only), `42`/`43`/`44` = knot / control-point / fit tolerance, then the control points.
            // An earlier revision wrote `70` = degree and shifted the rest by one group code, which
            // a spec-compliant reader parses as "0 control points" (found by review B1).
            if poles.is_empty() {
                return;
            }
            *handles += 1;
            let rational = weights.iter().any(|w| (w - 1.0).abs() > 1e-12);
            write!(
                dxf,
                "0\nSPLINE\n8\n{}\n70\n{}\n71\n{}\n72\n{}\n73\n{}\n74\n0\n",
                layer_name(*layer),
                if rational { 4 } else { 0 },
                degree,
                knots.len(),
                poles.len()
            )
            .unwrap();
            for knot in knots {
                write!(dxf, "40\n{:.9}\n", knot).unwrap();
            }
            if rational {
                for weight in weights {
                    write!(dxf, "41\n{:.12}\n", weight).unwrap();
                }
            }
            write!(dxf, "42\n0.000000001\n43\n0.000001\n").unwrap();
            for pole in poles {
                let sheet = placed.to_sheet(*pole);
                write!(dxf, "10\n{:.6}\n20\n{:.6}\n30\n0.0\n", sheet.x, sheet.y).unwrap();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Small geometric helpers
// ---------------------------------------------------------------------------

fn face_axial_extent(solid: &BRepSolid, face: &BRepFace, origin: Point3<f64>, axis: Vector3<f64>) -> (f64, f64) {
    let mut t_min = f64::INFINITY;
    let mut t_max = f64::NEG_INFINITY;
    for tri in &face.triangles {
        for &vi in tri {
            let pt = Point3::from(solid.vertices[vi]);
            let t = (pt - origin).dot(&axis);
            t_min = t_min.min(t);
            t_max = t_max.max(t);
        }
    }
    // Use the face bbox when there is no triangle information (defensive; analytic faces carry
    // their tessellation).
    if !t_min.is_finite() {
        let lo = Point3::from(face.bbox_min);
        let hi = Point3::from(face.bbox_max);
        t_min = (lo - origin).dot(&axis);
        t_max = (hi - origin).dot(&axis);
        if t_min > t_max {
            std::mem::swap(&mut t_min, &mut t_max);
        }
    }
    (t_min, t_max)
}

fn dist2_2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

fn segment_2d_intersection_param(a0: Point2<f64>, a1: Point2<f64>, b0: Point2<f64>, b1: Point2<f64>) -> Option<f64> {
    let r = a1 - a0;
    let s = b1 - b0;
    let denom = r.x * s.y - r.y * s.x;
    if denom.abs() < 1e-10 {
        return None;
    }
    let qp = b0 - a0;
    let t = (qp.x * s.y - qp.y * s.x) / denom;
    let u = (qp.x * r.y - qp.y * r.x) / denom;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Some(t)
    } else {
        None
    }
}

/// Ray-cast from `mid_3d` toward the camera (`-view_dir`) to count occluding triangles in front.
fn compute_quantitative_invisibility(
    solid: &BRepSolid,
    mid_3d: Point3<f64>,
    view_dir: Vector3<f64>,
    ignore_face_ids: &[u32],
) -> usize {
    let ray_dir = -view_dir;
    let ray_origin = mid_3d + ray_dir * 1e-3;
    let mut hits = 0usize;

    for face in &solid.faces {
        if ignore_face_ids.contains(&face.face_id) {
            continue;
        }
        for tri in &face.triangles {
            let v0 = Point3::from(solid.vertices[tri[0]]);
            let v1 = Point3::from(solid.vertices[tri[1]]);
            let v2 = Point3::from(solid.vertices[tri[2]]);
            if ray_triangle_intersect(ray_origin, ray_dir, v0, v1, v2) {
                hits += 1;
                break; // Count at most 1 crossing per logical face
            }
        }
    }
    hits
}

fn ray_triangle_intersect(
    orig: Point3<f64>,
    dir: Vector3<f64>,
    v0: Point3<f64>,
    v1: Point3<f64>,
    v2: Point3<f64>,
) -> bool {
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let h = dir.cross(&e2);
    let a = e1.dot(&h);
    if a.abs() < 1e-10 {
        return false;
    }
    let f = 1.0 / a;
    let s = orig - v0;
    let u = f * s.dot(&h);
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = s.cross(&e1);
    let v = f * dir.dot(&q);
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let t = f * e2.dot(&q);
    t > 1e-3
}

// ---------------------------------------------------------------------------
// Public drawing entry points
// ---------------------------------------------------------------------------

impl AnalyticalHlrEngine {
    /// Full parametric drawing as DXF (views + native DIMENSION/TEXT entities + title block +
    /// section view with hatch lines).
    pub fn export_drawing_dxf(solid: &BRepSolid, seeds: &[DimensionSeed], spec: &DrawingSpec) -> DrawingExport {
        Self::export_drawing_dxf_with_options(solid, seeds, spec, &DrawingLayoutOptions::default())
    }

    /// Same as [`Self::export_drawing_dxf`] with an explicit view-arrangement convention: the
    /// projection angle (first/third angle), the isometric switch and the sheet format.
    pub fn export_drawing_dxf_with_options(
        solid: &BRepSolid,
        seeds: &[DimensionSeed],
        spec: &DrawingSpec,
        options: &DrawingLayoutOptions,
    ) -> DrawingExport {
        match Self::export_drawing_dxf_with_extras(solid, seeds, spec, options, &DrawingExtras::default()) {
            Ok(export) => export,
            // The default extras cannot fail: no BOM, no annotation, so nothing to refuse. Keep the
            // infallible signature every existing caller uses.
            Err(error) => unreachable!("the default drawing extras cannot fail: {error}"),
        }
    }

    /// Full parametric drawing as DXF, including BOM and drafting symbols (WP-21.2).
    ///
    /// An annotation this writer cannot draw, a BOM that does not fit the sheet and a BOM row that
    /// describes nothing are all `Err` **before** any document is produced — a caller never receives a
    /// drawing that quietly dropped a requirement.
    pub fn export_drawing_dxf_with_extras(
        solid: &BRepSolid,
        seeds: &[DimensionSeed],
        spec: &DrawingSpec,
        options: &DrawingLayoutOptions,
        extras: &DrawingExtras,
    ) -> Result<DrawingExport, String> {
        let drawing = ComposedDrawing::compose(solid, seeds, spec, options, extras)?;
        let text = drawing.to_dxf();
        Ok(export_of(drawing, text))
    }

    /// Full parametric drawing as SVG.
    pub fn export_drawing_svg(solid: &BRepSolid, seeds: &[DimensionSeed], spec: &DrawingSpec) -> DrawingExport {
        Self::export_drawing_svg_with_options(solid, seeds, spec, &DrawingLayoutOptions::default())
    }

    /// Same as [`Self::export_drawing_svg`] with an explicit view-arrangement convention.
    pub fn export_drawing_svg_with_options(
        solid: &BRepSolid,
        seeds: &[DimensionSeed],
        spec: &DrawingSpec,
        options: &DrawingLayoutOptions,
    ) -> DrawingExport {
        match Self::export_drawing_svg_with_extras(solid, seeds, spec, options, &DrawingExtras::default()) {
            Ok(export) => export,
            Err(error) => unreachable!("the default drawing extras cannot fail: {error}"),
        }
    }

    /// Full parametric drawing as SVG, including BOM and drafting symbols (WP-21.2).
    pub fn export_drawing_svg_with_extras(
        solid: &BRepSolid,
        seeds: &[DimensionSeed],
        spec: &DrawingSpec,
        options: &DrawingLayoutOptions,
        extras: &DrawingExtras,
    ) -> Result<DrawingExport, String> {
        let drawing = ComposedDrawing::compose(solid, seeds, spec, options, extras)?;
        let text = drawing.to_svg();
        Ok(export_of(drawing, text))
    }
}

fn export_of(drawing: ComposedDrawing, text: String) -> DrawingExport {
    DrawingExport {
        text,
        scale_denominator: drawing.layout.scale_denominator,
        view_count: drawing.layout.views.len(),
        bom_rows: drawing.bom.as_ref().map_or(0, |table| table.rows.len()),
        annotation_count: drawing.annotations.len(),
        dimension_text_overlaps: drawing.dimension_text_overlaps,
        dimension_report: drawing.report,
        section_present: drawing.section.is_some(),
        section_offset_mm: drawing.section.map(|s| s.offset_mm),
        projection: drawing.spec_projection,
        sheet: drawing.sheet,
    }
}

// ---------------------------------------------------------------------------
// WP-18.2 / M17 — the drafting B-Rep source for a handle that has no analytic solid
// ---------------------------------------------------------------------------

/// The support-surface class name of one exact surface, as the drafting report spells it.
pub fn exact_surface_class_name(surface: &ExactSurface3D) -> &'static str {
    match surface {
        ExactSurface3D::Plane { .. } => "plane",
        ExactSurface3D::Cylindrical { .. } => "cylinder",
        ExactSurface3D::Conical { .. } => "cone",
        ExactSurface3D::Spherical { .. } => "sphere",
        ExactSurface3D::Toroidal { .. } => "torus",
        ExactSurface3D::BSplineSurfaceWithKnots { .. } => "bspline_surface",
    }
}

/// Rebuild the exact B-Rep of a body from an ISO 10303-21 payload the owning backend wrote, and
/// tessellate it into the [`BRepSolid`] every drafting channel in this module consumes.
///
/// This is the WP-18.2 "Path A" bridge: an OCCT-owned handle has no analytic solid (contract D9 /
/// D10 invariant 3), but OCCT **is** the export authority for that handle (contract D16 #19), so
/// its own STEP payload carries the body's exact surfaces and 3D curves — planes, cylinders, cones,
/// spheres, tori and B-splines with their real poles, knots and weights. Reading that payload back
/// is an *exact* transfer, not a re-tessellation, which is why the resulting [`BRepSolid`] carries
/// `exact_brep: Some(..)` and the HLR/drawing/section writers can emit true arcs instead of chords.
///
/// What is refused (explicitly, never silently approximated):
///
/// * a payload with no B-Rep body at all;
/// * a `FACETED_BREP` payload — the facets are the geometry, so a "drafting B-Rep" built from it
///   would present chords as exact curved surfaces (the S06/A07 honesty rule);
/// * a payload whose reconstruction tessellates to zero volume or zero faces.
///
/// `BREP_WITH_VOIDS` (a hollow / shelled body: one `CLOSED_SHELL` plus one
/// `ORIENTED_CLOSED_SHELL(.F.)` per cavity) is **not** refused: each shell is read on its own and
/// the results are merged back into `outer_shell` + `void_shells`, so a shelled part keeps its
/// cavity instead of being drafted as if it were solid.
pub fn drafting_solid_from_step(step_text: &str) -> Result<BRepSolid, String> {
    let text = step_text.trim();
    if text.is_empty() {
        return Err("drafting_solid_from_step: the payload is empty".into());
    }
    if !text.contains("ISO-10303-21;") {
        return Err("drafting_solid_from_step: the payload is not an ISO 10303-21 file".into());
    }
    let data = step_data_section(text)?;
    let mut exact = if let Some(with_voids) = step_brep_with_voids(data)? {
        let outer_statement = format!("MANIFOLD_SOLID_BREP('drafting',#{})", with_voids.outer_shell);
        let outer =
            StepPart21Parser::parse_stp_to_solid(&synthetic_step(data, &outer_statement, with_voids.next_id))
                .map_err(|error| format!("drafting_solid_from_step: the outer shell could not be rebuilt: {error}"))?;
        let mut voids = Vec::with_capacity(with_voids.void_shells.len());
        for (index, shell) in with_voids.void_shells.iter().enumerate() {
            let statement = format!("MANIFOLD_SOLID_BREP('void_{index}',#{shell})");
            let void = StepPart21Parser::parse_stp_to_solid(&synthetic_step(
                data,
                &statement,
                with_voids.next_id + 1 + index as u32,
            ))
            .map_err(|error| format!("drafting_solid_from_step: void shell #{shell} could not be rebuilt: {error}"))?;
            voids.push(void);
        }
        merge_exact_breps(outer, voids)?
    } else if data.contains("MANIFOLD_SOLID_BREP") {
        StepPart21Parser::parse_stp_to_solid(text)
            .map_err(|error| format!("drafting_solid_from_step: the STEP B-Rep could not be rebuilt: {error}"))?
    } else if data.contains("FACETED_BREP") {
        return Err(
            "drafting_solid_from_step: the payload is a FACETED_BREP (the facets *are* the geometry), so a \
             drafting B-Rep built from it would draw chords as if they were exact arcs; the drafting channels \
             need the exact B-Rep (contract D17 / S06)"
                .into(),
        );
    } else {
        return Err(
            "drafting_solid_from_step: the payload carries no MANIFOLD_SOLID_BREP / BREP_WITH_VOIDS body".into(),
        );
    };
    infer_missing_outer_bounds(&mut exact)?;
    let solid = crate::exact_tessellator::tessellate_exact_brep_to_solid_chord_refined_checked(&exact);
    if solid.faces.is_empty() || solid.volume_mm3 <= 0.0 || solid.volume_mm3.is_nan() {
        return Err(format!(
            "drafting_solid_from_step: the reconstructed body is empty (volume_mm3={}, faces={}); refusing to \
             report a usable drafting B-Rep",
            solid.volume_mm3,
            solid.faces.len()
        ));
    }
    Ok(solid)
}

/// Mark the outer bound of every face that has none.
///
/// OCCT's STEP writer emits **every** bound as `FACE_BOUND` (measured on the committed
/// `s06_manifold.aether_occt.stp`: 45 `FACE_BOUND`, 0 `FACE_OUTER_BOUND`), while the drafting
/// tessellator needs to know which bound is the outer wire — without it, every face of an
/// OCCT-written body is skipped and the "rebuilt" solid is empty (measured: volume 0, 0 faces).
///
/// The inference is the geometric definition of an outer wire on a well-formed face: a face with a
/// single bound has that bound as its outer wire, and on a face with holes every hole lies inside
/// the outer wire, so the bound with the larger extent is the outer one. "Extent" is the diagonal of
/// the bound's own 3D bounding box, sampled on the exact curve. A face whose two largest bounds have
/// the same extent (within 1e-6 relative) is **refused**: there the inference would be a guess.
fn infer_missing_outer_bounds(exact: &mut ExactManifoldSolidBRep) -> Result<(), String> {
    let mut chosen: Vec<(u32, usize)> = Vec::new();
    for (face_id, face) in &exact.faces {
        if face.bounds.is_empty() || face.bounds.iter().any(|bound| bound.is_outer_bound) {
            continue;
        }
        let mut extents: Vec<(usize, f64)> = face
            .bounds
            .iter()
            .enumerate()
            .map(|(index, bound)| (index, bound_extent_diagonal(&exact.edges, bound)))
            .collect();
        extents.sort_by(|left, right| right.1.partial_cmp(&left.1).unwrap_or(std::cmp::Ordering::Equal));
        let (best, best_extent) = extents[0];
        if extents.len() > 1 {
            let runner_up = extents[1].1;
            if (best_extent - runner_up).abs() <= best_extent.abs().max(1.0) * 1e-6 {
                return Err(format!(
                    "drafting_solid_from_step: face {face_id} carries {} bounds, none marked \
                     FACE_OUTER_BOUND, and the two largest cannot be told apart (extents {best_extent:.6} vs \
                     {runner_up:.6}); refusing to guess which wire is the outer one",
                    face.bounds.len()
                ));
            }
        }
        chosen.push((*face_id, best));
    }
    for (face_id, index) in chosen {
        if let Some(face) = exact.faces.get_mut(&face_id) {
            face.bounds[index].is_outer_bound = true;
        }
    }
    Ok(())
}

/// Diagonal of one bound's 3D bounding box, sampled on the bound's exact curves.
fn bound_extent_diagonal(edges: &BTreeMap<u32, TopoEdge>, bound: &crate::exact_brep::TopoLoop) -> f64 {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for coedge in &bound.coedges {
        let Some(edge) = edges.get(&coedge.edge_id) else {
            continue;
        };
        for i in 0..=8 {
            let t = edge.t_start + (edge.t_end - edge.t_start) * (i as f64) / 8.0;
            let (point, _) = edge.curve_3d.evaluate_d1(t);
            if !point.coords.iter().all(|coordinate| coordinate.is_finite()) {
                continue;
            }
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
    }
    let span = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    if !span.iter().all(|value| value.is_finite()) {
        return 0.0;
    }
    (span[0] * span[0] + span[1] * span[1] + span[2] * span[2]).sqrt()
}

/// The `DATA; … ENDSEC;` statements of one ISO 10303-21 file (the shell/face/edge graph).
fn step_data_section(text: &str) -> Result<&str, String> {
    let start = text
        .find("DATA;")
        .ok_or_else(|| "drafting_solid_from_step: missing DATA; section".to_string())?;
    let body = &text[start + "DATA;".len()..];
    let end = body
        .find("ENDSEC;")
        .ok_or_else(|| "drafting_solid_from_step: missing ENDSEC; after DATA".to_string())?;
    Ok(&body[..end])
}

/// Wrap one body statement around an existing `DATA;` statement block.
///
/// The reader scans the entity table for the first `MANIFOLD_SOLID_BREP`, so a synthetic statement
/// appended *after* the original block is the body it will rebuild while every shell/face/edge
/// entity the statement references is still the file's own.
fn synthetic_step(data: &str, body_statement: &str, id: u32) -> String {
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('AETHER drafting bridge'),'2;1');\n\
         FILE_NAME('drafting.stp','1979-01-01T00:00:00',(''),(''),'AETHER','AETHER','');\n\
         FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}\n\
         #{} = {};\nENDSEC;\nEND-ISO-10303-21;\n",
        data.trim_end(),
        id,
        body_statement
    )
}

/// The one `BREP_WITH_VOIDS` body of a payload, split into the references the reader needs.
struct StepBrepWithVoids {
    outer_shell: u32,
    void_shells: Vec<u32>,
    /// First unused entity id (the synthetic wrapper statements start here).
    next_id: u32,
}

/// Locate and decode `BREP_WITH_VOIDS('name',#outer,(#void,…))`, resolving each `ORIENTED_CLOSED_SHELL`.
fn step_brep_with_voids(data: &str) -> Result<Option<StepBrepWithVoids>, String> {
    let Some(offset) = data.find("BREP_WITH_VOIDS") else {
        return Ok(None);
    };
    let tail = &data[offset + "BREP_WITH_VOIDS".len()..];
    let open = tail
        .find('(')
        .ok_or_else(|| "drafting_solid_from_step: BREP_WITH_VOIDS has no argument list".to_string())?;
    let (args, _) = balanced_call(&tail[open..])?;
    let parts = split_step_arguments(&args);
    if parts.len() < 3 {
        return Err(format!(
            "drafting_solid_from_step: BREP_WITH_VOIDS carries {} argument(s), expected (name, outer_shell, \
             (voids…))",
            parts.len()
        ));
    }
    let outer_shell = parse_step_ref(&parts[1])
        .ok_or_else(|| "drafting_solid_from_step: BREP_WITH_VOIDS has no outer shell reference".to_string())?;
    let mut void_shells = Vec::new();
    for raw in parse_step_ref_list(&parts[2]) {
        // The void is normally an `ORIENTED_CLOSED_SHELL(name, *, #shell, .F.)`; some writers put the
        // `CLOSED_SHELL` itself in the list, so both are accepted and the shell reference is taken.
        let statement = step_statement_of(data, raw);
        let shell = match statement {
            Some(body) if body.trim_start().starts_with("ORIENTED_CLOSED_SHELL") => {
                let inner_open = body
                    .find('(')
                    .ok_or_else(|| "drafting_solid_from_step: malformed ORIENTED_CLOSED_SHELL".to_string())?;
                let (inner, _) = balanced_call(&body[inner_open..])?;
                let inner_parts = split_step_arguments(&inner);
                inner_parts
                    .iter()
                    .rev()
                    .find_map(|part| parse_step_ref(part))
                    .ok_or_else(|| "drafting_solid_from_step: ORIENTED_CLOSED_SHELL names no shell".to_string())?
            }
            _ => raw,
        };
        void_shells.push(shell);
    }
    let next_id = max_step_entity_id(data).saturating_add(1);
    Ok(Some(StepBrepWithVoids {
        outer_shell,
        void_shells,
        next_id,
    }))
}

/// The statement body of entity `#id` (`"ADVANCED_FACE('',(#18),#33,.F.)"`), if present.
fn step_statement_of(data: &str, id: u32) -> Option<String> {
    let needle = format!("#{id}");
    let mut search = 0usize;
    while let Some(found) = data[search..].find(&needle) {
        let at = search + found;
        let after = &data[at + needle.len()..];
        let trimmed = after.trim_start();
        if let Some(rest) = trimmed.strip_prefix('=') {
            let body = rest.trim_start();
            let end = body.find(';').unwrap_or(body.len());
            return Some(body[..end].trim().to_string());
        }
        search = at + needle.len();
    }
    None
}

/// Largest `#id` referenced anywhere in the payload.
fn max_step_entity_id(data: &str) -> u32 {
    let bytes = data.as_bytes();
    let mut max_id = 0u32;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'#' {
            let mut value: u32 = 0;
            let mut digits = 0usize;
            let mut cursor = index + 1;
            while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
                value = value.saturating_mul(10).saturating_add((bytes[cursor] - b'0') as u32);
                digits += 1;
                cursor += 1;
            }
            if digits > 0 {
                max_id = max_id.max(value);
                index = cursor;
                continue;
            }
        }
        index += 1;
    }
    max_id
}

/// The text between a `(` and its matching `)`, plus the byte length consumed.
fn balanced_call(text: &str) -> Result<(String, usize), String> {
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'(') {
        return Err("drafting_solid_from_step: expected an argument list".into());
    }
    let mut depth = 0usize;
    let mut in_string = false;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'\'' => in_string = !in_string,
            b'(' if !in_string => depth += 1,
            b')' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    return Ok((text[1..index].to_string(), index + 1));
                }
            }
            _ => {}
        }
    }
    Err("drafting_solid_from_step: unbalanced parentheses in the payload".into())
}

/// Split a STEP argument list at its top-level commas (strings, nested calls and typed parameters
/// are kept whole).
fn split_step_arguments(args: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut in_string = false;
    for byte in args.bytes() {
        match byte {
            b'\'' => {
                in_string = !in_string;
                current.push('\'');
            }
            b'(' if !in_string => {
                depth += 1;
                current.push('(');
            }
            b')' if !in_string => {
                depth = depth.saturating_sub(1);
                current.push(')');
            }
            b',' if !in_string && depth == 0 => {
                parts.push(current.trim().to_string());
                current.clear();
            }
            other => current.push(other as char),
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

/// `#123` (optionally `*` / typed wrappers) → `Some(123)`.
fn parse_step_ref(token: &str) -> Option<u32> {
    let token = token.trim();
    let hash = token.find('#')?;
    let digits: String = token[hash + 1..].chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// `(#1,#2,#3)` → `[1, 2, 3]`.
fn parse_step_ref_list(token: &str) -> Vec<u32> {
    let token = token.trim();
    let inner = token
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(token);
    split_step_arguments(inner)
        .iter()
        .filter_map(|part| parse_step_ref(part))
        .collect()
}

/// Renumber every entity id of `exact` by `offset` so two independently read shells can live in one
/// body without their `BTreeMap` keys colliding.
fn remap_exact_ids(exact: &ExactManifoldSolidBRep, offset: u32) -> Result<ExactManifoldSolidBRep, String> {
    let shift = |id: u32| -> Result<u32, String> {
        id.checked_add(offset)
            .ok_or_else(|| format!("drafting_solid_from_step: entity id {id} overflows when offset by {offset}"))
    };
    let mut out = exact.clone();
    out.vertices = exact
        .vertices
        .iter()
        .map(|(id, vertex)| {
            let mut vertex = vertex.clone();
            vertex.id = shift(*id)?;
            Ok((vertex.id, vertex))
        })
        .collect::<Result<BTreeMap<u32, TopoVertex>, String>>()?;
    out.edges = exact
        .edges
        .iter()
        .map(|(id, edge)| {
            let mut edge = edge.clone();
            edge.id = shift(*id)?;
            edge.start_vertex_id = shift(edge.start_vertex_id)?;
            edge.end_vertex_id = shift(edge.end_vertex_id)?;
            Ok((edge.id, edge))
        })
        .collect::<Result<BTreeMap<u32, TopoEdge>, String>>()?;
    out.faces = exact
        .faces
        .iter()
        .map(|(id, face)| {
            let mut face = face.clone();
            face.id = shift(*id)?;
            for bound in &mut face.bounds {
                bound.id = shift(bound.id)?;
                for coedge in &mut bound.coedges {
                    coedge.edge_id = shift(coedge.edge_id)?;
                }
            }
            Ok((face.id, face))
        })
        .collect::<Result<BTreeMap<u32, TopoAdvancedFace>, String>>()?;
    out.outer_shell.id = shift(exact.outer_shell.id)?;
    out.outer_shell.face_ids = exact
        .outer_shell
        .face_ids
        .iter()
        .map(|id| shift(*id))
        .collect::<Result<Vec<u32>, String>>()?;
    out.void_shells = exact
        .void_shells
        .iter()
        .map(|shell| {
            let mut shell = shell.clone();
            shell.id = shift(shell.id)?;
            shell.face_ids = shell
                .face_ids
                .iter()
                .map(|id| shift(*id))
                .collect::<Result<Vec<u32>, String>>()?;
            Ok(shell)
        })
        .collect::<Result<Vec<TopoShell>, String>>()?;
    Ok(out)
}

/// Merge an outer body with its cavity shells into one `BREP_WITH_VOIDS` exact B-Rep.
fn merge_exact_breps(
    outer: ExactManifoldSolidBRep,
    voids: Vec<ExactManifoldSolidBRep>,
) -> Result<ExactManifoldSolidBRep, String> {
    let mut merged = outer;
    let mut next_id = merged
        .vertices
        .keys()
        .chain(merged.edges.keys())
        .chain(merged.faces.keys())
        .copied()
        .max()
        .unwrap_or(0)
        .max(merged.outer_shell.id)
        .saturating_add(1);
    for void in voids {
        let shifted = remap_exact_ids(&void, next_id)?;
        next_id = shifted
            .vertices
            .keys()
            .chain(shifted.edges.keys())
            .chain(shifted.faces.keys())
            .copied()
            .max()
            .unwrap_or(next_id)
            .max(shifted.outer_shell.id)
            .saturating_add(1);
        merged.vertices.extend(shifted.vertices);
        merged.edges.extend(shifted.edges);
        merged.faces.extend(shifted.faces);
        merged.void_shells.push(shifted.outer_shell);
        merged.void_shells.extend(shifted.void_shells);
    }
    if merged.outer_shell.face_ids.is_empty() {
        return Err("drafting_solid_from_step: the rebuilt outer shell carries no face".into());
    }
    Ok(merged)
}

// ---------------------------------------------------------------------------
// WP-21.1 — projection angle, stepped section, detail view, assembly hatch,
//           center lines and simplified thread representation
// ---------------------------------------------------------------------------

/// Projection angle of the view arrangement (GB/T 14692 / ISO 128-30).
///
/// The angle decides **where** the derived views sit relative to the front view; the views
/// themselves are the same projections, so nothing here mirrors geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProjectionAngle {
    /// First angle (ISO-E / GB first-angle): the top view is placed **below** the front view and the
    /// right view **left** of it.
    FirstAngle,
    /// Third angle (ISO-A / ASME): the top view is placed **above** the front view and the right view
    /// **right** of it. This is what every drawing in this module printed before WP-21.1.
    #[default]
    ThirdAngle,
}

/// Which half of a symmetric part a half section keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HalfSectionSide {
    /// Keep the cut on the `u >= mid` half of the section frame.
    PositiveU,
    /// Keep the cut on the `u <= mid` half of the section frame.
    NegativeU,
}

/// The in-plane direction a stepped section steps along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteppedDirection {
    /// Step along the section frame's `u` axis (the plane's first in-plane axis).
    U,
    /// Step along the section frame's `v` axis.
    V,
}

/// One step of a stepped (offset) section: the cut plane keeps `offset_mm` on the normal while the
/// in-plane coordinate runs from `from_mm` to `to_mm`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SteppedSectionStep {
    pub from_mm: f64,
    pub to_mm: f64,
    pub offset_mm: f64,
}

/// A stepped (offset) section: several parallel cut planes joined at right angles, each responsible
/// for one strip of the part — the drawing view that shows two holes which no single plane cuts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteppedSectionSpec {
    /// Cut-plane normal axis: `0 = X`, `1 = Y`, `2 = Z`.
    pub axis: usize,
    /// In-plane axis the steps run along.
    pub along: SteppedDirection,
    /// Steps in order; the ranges must be contiguous and non-overlapping.
    pub steps: Vec<SteppedSectionStep>,
}

/// The cut geometry of one step of a stepped section, in the section frame's millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteppedSectionRegion {
    pub offset_mm: f64,
    pub from_mm: f64,
    pub to_mm: f64,
    pub loops: Vec<Vec<Point2<f64>>>,
    pub open_segments: Vec<(Point2<f64>, Point2<f64>)>,
}

/// A stepped section view: one region per cut plane, plus the trace of the stepped cutting line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteppedSection2D {
    pub axis: usize,
    pub along: SteppedDirection,
    pub basis: ViewBasis,
    pub regions: Vec<SteppedSectionRegion>,
    /// The stepped cutting trace, as `(along_mm, offset_mm)` points: it alternates a run at one
    /// offset with a jump to the next, and is drawn in the view whose screen axes are the step axis
    /// and the cut normal (for `axis = 2` / `along = U` that is the front view, `u = X`, `v = Z`).
    pub cut_polyline: Vec<Point2<f64>>,
    pub bbox_min: Point2<f64>,
    pub bbox_max: Point2<f64>,
}

/// A circular detail (local enlarged) view of a parent projection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetailViewSpec {
    /// Parent view the detail is taken from.
    pub parent: OrthoProjectionView,
    /// Detail-circle centre in the parent view's local millimetres.
    pub center: Point2<f64>,
    /// Detail-circle radius in the parent view's local millimetres.
    pub radius_mm: f64,
    /// Detail scale (2.0 = twice the parent view's scale).
    pub scale: f64,
    /// Label printed under the detail view (e.g. `DETAIL B`).
    pub label: String,
}

/// A detail view's geometry: the parent's geometry clipped to the detail circle, still in the
/// parent view's local millimetres (the caller maps it onto the sheet with [`Self::to_sheet`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetailView2D {
    pub label: String,
    pub parent: OrthoProjectionView,
    pub center_parent: Point2<f64>,
    pub radius_parent_mm: f64,
    pub scale: f64,
    pub segments: Vec<HlrSegment2D>,
    pub curves: Vec<HlrCurve2D>,
    /// Radius of the detail boundary circle **on the sheet** (`radius_parent_mm * scale`).
    pub boundary_radius_mm: f64,
    pub bbox_min: Point2<f64>,
    pub bbox_max: Point2<f64>,
}

impl DetailView2D {
    /// Map a detail-local point to the sheet: `origin` is the sheet position of the detail's centre.
    pub fn to_sheet(&self, origin: Point2<f64>, p: Point2<f64>) -> Point2<f64> {
        Point2::new(
            origin.x + (p.x - self.center_parent.x) * self.scale,
            origin.y + (p.y - self.center_parent.y) * self.scale,
        )
    }
}

/// One part of an assembly, seen by the assembly section.
#[derive(Debug, Clone, Copy)]
pub struct AssemblySectionPart<'a> {
    pub name: &'a str,
    pub solid: &'a BRepSolid,
}

impl<'a> AssemblySectionPart<'a> {
    pub fn new(name: &'a str, solid: &'a BRepSolid) -> Self {
        Self { name, solid }
    }
}

/// The hatch of one part in an assembly section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssemblyHatchRegion {
    pub part: String,
    /// Hatch line angle in radians (measured from the section frame's `u` axis).
    pub angle_rad: f64,
    pub loops: Vec<Vec<Point2<f64>>>,
    pub hatch: Vec<(Point2<f64>, Point2<f64>)>,
    /// Cut area of this part in mm² (absolute value of the shoelace sum over its loops).
    pub area_mm2: f64,
}

/// Angle step between the hatch of two adjacent parts in an assembly section (ISO 128-30: adjacent
/// parts are hatched at different angles, 45° apart).
pub const ADJACENT_HATCH_ANGLE_STEP_RAD: f64 = std::f64::consts::FRAC_PI_4;

/// Simplified thread representation (GB/T 4459.1): the minor diameter is drawn at 0.85 × the major
/// diameter as a thin line, and in the view along the axis as a 3/4 circle.
pub const SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO: f64 = 0.85;

/// A thread the caller declares. The drafting engine never guesses that a cylinder is a thread:
/// the representation is drawn only for a cylinder the caller says is one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimplifiedThreadSpec {
    /// Thread axis origin (the centre of one end face).
    pub origin: [f64; 3],
    /// Thread axis direction (normalised by the constructor; zero is refused).
    pub axis: [f64; 3],
    /// Major (crest) radius in millimetres.
    pub major_radius_mm: f64,
    /// Threaded length along the axis in millimetres.
    pub length_mm: f64,
    /// `true` for an external thread, `false` for a tapped hole.
    pub external: bool,
}

impl SimplifiedThreadSpec {
    /// Validate and normalise a thread declaration.
    pub fn new(
        origin: [f64; 3],
        axis: [f64; 3],
        major_radius_mm: f64,
        length_mm: f64,
        external: bool,
    ) -> Result<Self, String> {
        let vector = Vector3::from(axis);
        if !vector.iter().all(|c| c.is_finite()) || vector.norm() <= 1e-12 {
            return Err("simplified_thread: the thread axis must be a non-zero finite vector".into());
        }
        if !origin.iter().all(|c| c.is_finite()) {
            return Err("simplified_thread: the thread origin must be finite".into());
        }
        if !(major_radius_mm.is_finite() && major_radius_mm > 0.0) {
            return Err(format!(
                "simplified_thread: the major radius must be positive, got {major_radius_mm}"
            ));
        }
        if !(length_mm.is_finite() && length_mm > 0.0) {
            return Err(format!(
                "simplified_thread: the threaded length must be positive, got {length_mm}"
            ));
        }
        let unit = vector.normalize();
        Ok(Self {
            origin,
            axis: [unit.x, unit.y, unit.z],
            major_radius_mm,
            length_mm,
            external,
        })
    }
}

fn clip_polygon_to_half_plane(polygon: &[Point2<f64>], axis: usize, keep_above: bool, level: f64) -> Vec<Point2<f64>> {
    if polygon.is_empty() {
        return Vec::new();
    }
    let coordinate = |p: &Point2<f64>| if axis == 0 { p.x } else { p.y };
    let inside = |p: &Point2<f64>| {
        let value = coordinate(p);
        if keep_above {
            value >= level - 1e-12
        } else {
            value <= level + 1e-12
        }
    };
    let mut out: Vec<Point2<f64>> = Vec::with_capacity(polygon.len() + 2);
    for index in 0..polygon.len() {
        let current = polygon[index];
        let previous = polygon[(index + polygon.len() - 1) % polygon.len()];
        let current_in = inside(&current);
        let previous_in = inside(&previous);
        if current_in != previous_in {
            let a = coordinate(&previous);
            let b = coordinate(&current);
            let denominator = b - a;
            let t = if denominator.abs() > 1e-300 {
                (level - a) / denominator
            } else {
                0.0
            };
            out.push(Point2::from(previous.coords * (1.0 - t) + current.coords * t));
        }
        if current_in {
            out.push(current);
        }
    }
    out
}

fn clip_polygon_to_strip(polygon: &[Point2<f64>], axis: usize, from: f64, to: f64) -> Vec<Point2<f64>> {
    let lower = clip_polygon_to_half_plane(polygon, axis, true, from);
    if lower.is_empty() {
        return lower;
    }
    clip_polygon_to_half_plane(&lower, axis, false, to)
}

fn clip_segment_to_strip(
    a: Point2<f64>,
    b: Point2<f64>,
    axis: usize,
    from: f64,
    to: f64,
) -> Option<(Point2<f64>, Point2<f64>)> {
    let component = |p: &Point2<f64>| if axis == 0 { p.x } else { p.y };
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let delta = component(&b) - component(&a);
    for (bound, keep_after) in [(from, true), (to, false)] {
        let distance = component(&a) - bound;
        if delta.abs() < 1e-300 {
            if (keep_after && distance < 0.0) || (!keep_after && distance > 0.0) {
                return None;
            }
            continue;
        }
        let t = -distance / delta;
        if keep_after {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 + 1e-12 {
            return None;
        }
    }
    if t1 - t0 < 1e-12 {
        return None;
    }
    let point = |t: f64| Point2::from(a.coords * (1.0 - t) + b.coords * t);
    Some((point(t0), point(t1)))
}

fn polygon_area_signed(points: &[Point2<f64>]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        area += a.x * b.y - b.x * a.y;
    }
    area * 0.5
}

/// The roots of `g` on `[from, to]`, found by dense sampling plus bisection.
///
/// Used to clip a conic against a detail circle: `g` is a trigonometric polynomial of the arc
/// parameter, so the roots are isolated pairs; bisection then lands within `1e-13` of the parameter
/// and the emitted sub-arc ends **on** the circle instead of near it.
fn solve_roots<F: Fn(f64) -> f64>(g: F, from: f64, to: f64, samples: usize) -> Vec<f64> {
    let mut roots = Vec::new();
    let count = samples.max(8);
    let step = (to - from) / count as f64;
    let mut previous_t = from;
    let mut previous = g(from);
    for index in 1..=count {
        let t = from + step * index as f64;
        let value = g(t);
        if previous == 0.0 {
            roots.push(previous_t);
        } else if value != 0.0 && (previous < 0.0) != (value < 0.0) {
            let (mut lo, mut hi) = (previous_t, t);
            let mut lo_value = previous;
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                let mid_value = g(mid);
                if (mid_value < 0.0) == (lo_value < 0.0) {
                    lo = mid;
                    lo_value = mid_value;
                } else {
                    hi = mid;
                }
                if hi - lo < 1e-13 {
                    break;
                }
            }
            roots.push(0.5 * (lo + hi));
        }
        previous_t = t;
        previous = value;
    }
    roots
}

/// Clip one projected conic to a circle, returning the sub-arcs that survive.
///
/// `HlrCurve2D::Circle` / `Ellipse` / `Arc` are all `center + R(rot)·(a·cos φ, b·sin φ)`, so the
/// clip is a root problem on `φ`; the emitted pieces stay exact conic arcs (no chords).
fn clip_conic_to_circle(
    curve: &HlrCurve2D,
    clip_center: Point2<f64>,
    clip_radius: f64,
    layer: HlrLineLayer,
) -> Result<Vec<HlrCurve2D>, String> {
    let (conic_center, semi_major, semi_minor, rotation_rad, start, end, ccw) = match curve {
        HlrCurve2D::Circle { center, radius, .. } => (*center, *radius, *radius, 0.0, 0.0, std::f64::consts::TAU, true),
        HlrCurve2D::Ellipse {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            ..
        } => (
            *center,
            *semi_major,
            *semi_minor,
            *rotation_rad,
            0.0,
            std::f64::consts::TAU,
            true,
        ),
        HlrCurve2D::Arc {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            start_angle_rad,
            end_angle_rad,
            ccw,
            ..
        } => (
            *center,
            *semi_major,
            *semi_minor,
            *rotation_rad,
            *start_angle_rad,
            *end_angle_rad,
            *ccw,
        ),
        HlrCurve2D::Spline { .. } => {
            return Err(
                "detail view: clipping a B-spline edge to the detail circle is not supported \
                 (the exact sub-curve would need knot reparameterisation); the parent view itself \
                 still carries the exact SPLINE"
                    .to_string(),
            )
        }
        HlrCurve2D::Polyline { .. } => {
            return Err("detail view: a polyline is clipped by the segment path, not as a conic".to_string())
        }
    };
    let point_at = |phi: f64| HlrCurve2D::arc_point_at(conic_center, semi_major, semi_minor, rotation_rad, phi);
    let g = |phi: f64| {
        let offset = point_at(phi) - clip_center;
        offset.norm_squared() - clip_radius * clip_radius
    };
    let sweep = if ccw {
        let mut delta = end - start;
        if delta < 0.0 {
            delta += std::f64::consts::TAU;
        }
        delta
    } else {
        let mut delta = end - start;
        if delta > 0.0 {
            delta -= std::f64::consts::TAU;
        }
        delta
    };
    let samples = ((sweep.abs() / std::f64::consts::TAU) * 720.0).ceil() as usize;
    let mut breaks = solve_roots(g, start, start + sweep, samples.max(16));
    let mut pieces: Vec<(f64, f64)> = Vec::new();
    breaks.push(start + sweep);
    let mut cursor = start;
    for next in breaks {
        if next - cursor > 1e-12 {
            let middle = 0.5 * (cursor + next);
            if g(middle) < 0.0 {
                pieces.push((cursor, next));
            }
        }
        cursor = next;
    }
    // Merge pieces that only touch at a root (two roots that bracket a full inside run).
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for piece in pieces {
        match merged.last_mut() {
            Some(last) if (last.1 - piece.0).abs() < 1e-9 => last.1 = piece.1,
            _ => merged.push(piece),
        }
    }
    let full = |a: f64, b: f64| (b - a).abs() >= sweep.abs() - 1e-9;
    let mut out = Vec::new();
    for (a, b) in merged {
        if full(a, b) {
            out.push(curve.clone());
            continue;
        }
        out.push(HlrCurve2D::Arc {
            center: conic_center,
            semi_major,
            semi_minor,
            rotation_rad,
            start_angle_rad: a,
            end_angle_rad: b,
            ccw: b > a,
            layer,
        });
    }
    Ok(out)
}

/// Clip a straight segment to a circle, keeping the part inside.
fn clip_segment_to_circle(
    a: Point2<f64>,
    b: Point2<f64>,
    center: Point2<f64>,
    radius: f64,
) -> Option<(Point2<f64>, Point2<f64>)> {
    let d = b - a;
    let f = a - center;
    let qa = d.norm_squared();
    if qa < 1e-300 {
        return None;
    }
    let qb = 2.0 * f.dot(&d);
    let qc = f.norm_squared() - radius * radius;
    let discriminant = qb * qb - 4.0 * qa * qc;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    if discriminant > 0.0 {
        let root = discriminant.sqrt();
        let ta = (-qb - root) / (2.0 * qa);
        let tb = (-qb + root) / (2.0 * qa);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
    } else if qc > 0.0 {
        return None;
    }
    if t1 - t0 < 1e-12 {
        return None;
    }
    let point = |t: f64| Point2::from(a.coords * (1.0 - t) + b.coords * t);
    Some((point(t0), point(t1)))
}

impl AnalyticalHlrEngine {
    /// Lay out already-projected views for an explicit [`ProjectionAngle`].
    pub fn layout_views_in_projection(
        views: Vec<HlrViewProjection>,
        section_size_mm: Option<(f64, f64)>,
        angle: ProjectionAngle,
    ) -> ThreeViewLayout {
        layout_projected_views_with_angle(views, section_size_mm, 0.0, angle)
    }

    /// Front / right / top layout (plus the isometric view) for an explicit projection angle.
    pub fn three_view_layout_in_projection(
        solid: &BRepSolid,
        angle: ProjectionAngle,
        include_iso: bool,
    ) -> ThreeViewLayout {
        let mut views = vec![
            Self::project_view(solid, OrthoProjectionView::Front),
            Self::project_view(solid, OrthoProjectionView::Right),
            Self::project_view(solid, OrthoProjectionView::Top),
        ];
        if include_iso {
            views.push(Self::project_with_basis(
                solid,
                OrthoProjectionView::Iso,
                ViewBasis::for_view(OrthoProjectionView::Iso),
            ));
        }
        Self::layout_views_in_projection(views, None, angle)
    }

    /// A **stepped (offset) section**: several parallel cut planes, each responsible for one strip
    /// of the part.
    ///
    /// The strips are cut independently and clipped to their own range, so the union of the regions
    /// is the stepped cut. A spec that is not contiguous, overlaps, or has fewer than two steps is
    /// refused: a "stepped section" of one step is a plain section and must not be dressed up as
    /// one.
    pub fn stepped_section_view(solid: &BRepSolid, spec: &SteppedSectionSpec) -> Result<SteppedSection2D, String> {
        if spec.steps.len() < 2 {
            return Err(format!(
                "stepped_section: at least two steps are required, got {} (use section_view_2d for a \
                 single plane)",
                spec.steps.len()
            ));
        }
        if spec.axis > 2 {
            return Err(format!("stepped_section: axis must be 0, 1 or 2, got {}", spec.axis));
        }
        for step in &spec.steps {
            if !(step.from_mm.is_finite() && step.to_mm.is_finite() && step.offset_mm.is_finite()) {
                return Err("stepped_section: every step must be finite".into());
            }
            if step.to_mm <= step.from_mm {
                return Err(format!(
                    "stepped_section: a step must have to_mm > from_mm, got {}..{}",
                    step.from_mm, step.to_mm
                ));
            }
        }
        for pair in spec.steps.windows(2) {
            if (pair[0].to_mm - pair[1].from_mm).abs() > 1e-9 {
                return Err(format!(
                    "stepped_section: the steps must be contiguous, got {}..{} followed by {}..{}",
                    pair[0].from_mm, pair[0].to_mm, pair[1].from_mm, pair[1].to_mm
                ));
            }
        }
        let along_axis = match spec.along {
            SteppedDirection::U => 0usize,
            SteppedDirection::V => 1usize,
        };
        let basis = section_plane_view_basis(SectionPlane::axis(spec.axis, 0.0).normal);
        let mut regions = Vec::with_capacity(spec.steps.len());
        let mut cut_polyline: Vec<Point2<f64>> = Vec::new();
        for (index, step) in spec.steps.iter().enumerate() {
            let slice = Self::section_view_2d(solid, spec.axis, step.offset_mm);
            let loops: Vec<Vec<Point2<f64>>> = slice
                .loops
                .iter()
                .map(|lp| clip_polygon_to_strip(lp, along_axis, step.from_mm, step.to_mm))
                .filter(|lp| lp.len() >= 3)
                .collect();
            let open_segments: Vec<(Point2<f64>, Point2<f64>)> = slice
                .open_segments
                .iter()
                .filter_map(|(a, b)| clip_segment_to_strip(*a, *b, along_axis, step.from_mm, step.to_mm))
                .collect();
            regions.push(SteppedSectionRegion {
                offset_mm: step.offset_mm,
                from_mm: step.from_mm,
                to_mm: step.to_mm,
                loops,
                open_segments,
            });
            // The cutting trace: a run at this offset, then a jump to the next offset.
            let coordinate = |value: f64| -> Point2<f64> {
                if along_axis == 0 {
                    Point2::new(value, step.offset_mm)
                } else {
                    Point2::new(step.offset_mm, value)
                }
            };
            // The trace alternates `(from, offset) -> (to, offset)` runs; the jump at a step
            // boundary is the segment between the last point of one run and the first of the next,
            // so no extra point is inserted.
            let _ = index;
            cut_polyline.push(coordinate(step.from_mm));
            cut_polyline.push(coordinate(step.to_mm));
        }
        let mut bbox_min = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut bbox_max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for region in &regions {
            for loop_points in &region.loops {
                for p in loop_points {
                    bbox_min.x = bbox_min.x.min(p.x);
                    bbox_min.y = bbox_min.y.min(p.y);
                    bbox_max.x = bbox_max.x.max(p.x);
                    bbox_max.y = bbox_max.y.max(p.y);
                }
            }
            for (a, b) in &region.open_segments {
                for p in [a, b] {
                    bbox_min.x = bbox_min.x.min(p.x);
                    bbox_min.y = bbox_min.y.min(p.y);
                    bbox_max.x = bbox_max.x.max(p.x);
                    bbox_max.y = bbox_max.y.max(p.y);
                }
            }
        }
        if !bbox_min.x.is_finite() {
            bbox_min = Point2::origin();
            bbox_max = Point2::origin();
        }
        Ok(SteppedSection2D {
            axis: spec.axis,
            along: spec.along,
            basis,
            regions,
            cut_polyline,
            bbox_min,
            bbox_max,
        })
    }

    /// A **half section**: the cut is kept on one side of the section frame's mid-line, so the other
    /// half of the view can show the part's outside. The returned loops are the real cut loops
    /// clipped to that half — never a mirrored or invented contour.
    pub fn half_section_view(solid: &BRepSolid, plane: SectionPlane, side: HalfSectionSide) -> SectionView2D {
        let full = Self::section_view_2d_plane(solid, plane);
        let mid = 0.5 * (full.bbox_min.x + full.bbox_max.x);
        let keep_above = side == HalfSectionSide::PositiveU;
        let loops: Vec<Vec<Point2<f64>>> = full
            .loops
            .iter()
            .map(|lp| clip_polygon_to_half_plane(lp, 0, keep_above, mid))
            .filter(|lp| lp.len() >= 3)
            .collect();
        let open_segments: Vec<(Point2<f64>, Point2<f64>)> = full
            .open_segments
            .iter()
            .filter_map(|(a, b)| {
                let inside = |p: &Point2<f64>| {
                    if keep_above {
                        p.x >= mid - 1e-12
                    } else {
                        p.x <= mid + 1e-12
                    }
                };
                match (inside(a), inside(b)) {
                    (true, true) => Some((*a, *b)),
                    (true, false) => {
                        let delta = b.x - a.x;
                        let t = if delta.abs() > 1e-300 { (mid - a.x) / delta } else { 0.0 };
                        Some((*a, Point2::from(a.coords * (1.0 - t) + b.coords * t)))
                    }
                    (false, true) => {
                        let delta = b.x - a.x;
                        let t = if delta.abs() > 1e-300 { (mid - a.x) / delta } else { 0.0 };
                        Some((Point2::from(a.coords * (1.0 - t) + b.coords * t), *b))
                    }
                    (false, false) => None,
                }
            })
            .collect();
        let (mut bbox_min, mut bbox_max) = (
            Point2::new(f64::INFINITY, f64::INFINITY),
            Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for p in loops.iter().flatten() {
            bbox_min.x = bbox_min.x.min(p.x);
            bbox_min.y = bbox_min.y.min(p.y);
            bbox_max.x = bbox_max.x.max(p.x);
            bbox_max.y = bbox_max.y.max(p.y);
        }
        for (a, b) in &open_segments {
            for p in [a, b] {
                bbox_min.x = bbox_min.x.min(p.x);
                bbox_min.y = bbox_min.y.min(p.y);
                bbox_max.x = bbox_max.x.max(p.x);
                bbox_max.y = bbox_max.y.max(p.y);
            }
        }
        if !bbox_min.x.is_finite() {
            bbox_min = Point2::origin();
            bbox_max = Point2::origin();
        }
        SectionView2D {
            axis: full.axis,
            offset_mm: full.offset_mm,
            normal: full.normal,
            basis: full.basis,
            loops,
            open_segments,
            bbox_min,
            bbox_max,
        }
    }

    /// A **detail (local enlarged) view**: the parent projection clipped to a circle.
    ///
    /// Straight geometry is clipped exactly, and a projected conic is split by bisection on its own
    /// parameter, so every piece keeps the exact conic. A B-spline that crosses the detail circle is
    /// refused by name — an exact sub-curve would need knot reparameterisation, and a chord trace
    /// would be a fake.
    pub fn detail_view(projection: &HlrViewProjection, spec: &DetailViewSpec) -> Result<DetailView2D, String> {
        if !(spec.radius_mm.is_finite() && spec.radius_mm > 0.0) {
            return Err(format!(
                "detail_view: the detail radius must be positive, got {}",
                spec.radius_mm
            ));
        }
        if !(spec.scale.is_finite() && spec.scale > 0.0) {
            return Err(format!(
                "detail_view: the detail scale must be positive, got {}",
                spec.scale
            ));
        }
        if !(spec.center.x.is_finite() && spec.center.y.is_finite()) {
            return Err("detail_view: the detail centre must be finite".into());
        }
        let center = spec.center;
        let radius = spec.radius_mm;
        let mut segments: Vec<HlrSegment2D> = Vec::new();
        for segment in &projection.segments {
            if let Some((a, b)) = clip_segment_to_circle(segment.p1, segment.p2, center, radius) {
                segments.push(HlrSegment2D {
                    p1: a,
                    p2: b,
                    layer: segment.layer,
                    quantitative_invisibility: segment.quantitative_invisibility,
                });
            }
        }
        let mut curves: Vec<HlrCurve2D> = Vec::new();
        for curve in &projection.curves {
            match curve {
                HlrCurve2D::Polyline { points, layer } => {
                    let mut run: Vec<Point2<f64>> = Vec::new();
                    for window in points.windows(2) {
                        match clip_segment_to_circle(window[0], window[1], center, radius) {
                            Some((a, b)) => {
                                if run.is_empty() {
                                    run.push(a);
                                } else if (run.last().unwrap().x - a.x).abs() > 1e-9
                                    || (run.last().unwrap().y - a.y).abs() > 1e-9
                                {
                                    if run.len() >= 2 {
                                        curves.push(HlrCurve2D::Polyline {
                                            points: run.clone(),
                                            layer: *layer,
                                        });
                                    }
                                    run.clear();
                                    run.push(a);
                                }
                                run.push(b);
                            }
                            None => {
                                if run.len() >= 2 {
                                    curves.push(HlrCurve2D::Polyline {
                                        points: run.clone(),
                                        layer: *layer,
                                    });
                                }
                                run.clear();
                            }
                        }
                    }
                    if run.len() >= 2 {
                        curves.push(HlrCurve2D::Polyline {
                            points: run,
                            layer: *layer,
                        });
                    }
                }
                HlrCurve2D::Spline {
                    degree,
                    poles,
                    knots,
                    weights,
                    layer,
                } => {
                    // A B-spline cannot be sub-ranged exactly without knot reparameterisation, so
                    // the detail view keeps it whole when the sampled curve stays strictly inside,
                    // drops it when the sampled curve stays strictly outside, and otherwise refuses
                    // by name — a chord trace would be exactly the fake this WP forbids.
                    let (first_knot, last_knot) = match (knots.first(), knots.last()) {
                        (Some(first), Some(last)) if last > first => (*first, *last),
                        _ => (0.0, 1.0),
                    };
                    let samples: Vec<Point2<f64>> = (0..=256)
                        .filter_map(|index| {
                            let t = first_knot + (last_knot - first_knot) * (index as f64) / 256.0;
                            spline_point_at(*degree, poles, knots, weights, t)
                        })
                        .collect();
                    if samples.is_empty() {
                        return Err(
                            "detail_view: the B-spline edge cannot be evaluated, so whether it crosses                              the detail circle is unknown"
                                .to_string(),
                        );
                    }
                    let all_inside = samples.iter().all(|point| (*point - center).norm() <= radius - 1e-9);
                    if all_inside {
                        curves.push(curve.clone());
                    } else {
                        let all_outside = samples
                            .windows(2)
                            .all(|pair| clip_segment_to_circle(pair[0], pair[1], center, radius).is_none());
                        if !all_outside {
                            return Err(format!(
                                "detail_view: the B-spline edge (degree {degree}) crosses the detail                                  circle at {:.3} mm; an exact sub-curve would need knot reparameterisation,                                  which this view does not implement (the parent view still carries the                                  exact SPLINE)",
                                center.x
                            ));
                        }
                        let _ = layer;
                    }
                }
                other => {
                    let layer = other.layer();
                    curves.extend(clip_conic_to_circle(other, center, radius, layer)?);
                }
            }
        }
        let mut bbox_min = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut bbox_max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut expand = |p: Point2<f64>| {
            bbox_min.x = bbox_min.x.min(p.x);
            bbox_min.y = bbox_min.y.min(p.y);
            bbox_max.x = bbox_max.x.max(p.x);
            bbox_max.y = bbox_max.y.max(p.y);
        };
        for segment in &segments {
            expand(segment.p1);
            expand(segment.p2);
        }
        for curve in &curves {
            for p in curve.points_for_bbox() {
                expand(p);
            }
        }
        if !bbox_min.x.is_finite() {
            bbox_min = Point2::new(center.x - radius, center.y - radius);
            bbox_max = Point2::new(center.x + radius, center.y + radius);
        }
        Ok(DetailView2D {
            label: spec.label.clone(),
            parent: spec.parent,
            center_parent: center,
            radius_parent_mm: radius,
            scale: spec.scale,
            segments,
            curves,
            boundary_radius_mm: radius * spec.scale,
            bbox_min,
            bbox_max,
        })
    }
}

/// Center marks (GB/T 4458.4): a thin cross through the centre of every projected circle, running
/// `overshoot` fraction of the radius beyond the circle on all four sides.
///
/// Only real projected circles get a mark: an ellipse's centre is marked too (its projected circle
/// became an ellipse), but a polyline never is — its "centre" would be an invention.
pub fn center_marks(curves: &[HlrCurve2D], overshoot: f64) -> Vec<(Point2<f64>, Point2<f64>)> {
    let mut out = Vec::new();
    for curve in curves {
        let (center, radius) = match curve {
            HlrCurve2D::Circle { center, radius, .. } => (*center, *radius),
            HlrCurve2D::Ellipse {
                center,
                semi_major,
                semi_minor,
                ..
            } => {
                let mean = 0.5 * (semi_major + semi_minor);
                (*center, mean)
            }
            _ => continue,
        };
        let half = radius * (1.0 + overshoot.max(0.0));
        out.push((
            Point2::new(center.x - half, center.y),
            Point2::new(center.x + half, center.y),
        ));
        out.push((
            Point2::new(center.x, center.y - half),
            Point2::new(center.x, center.y + half),
        ));
    }
    out
}

/// The thin lines of the simplified thread representation, in view coordinates.
///
/// For a view that does **not** look along the thread axis, the representation is two thin lines
/// parallel to the axis at the minor radius (`0.85 × major`), spanning the threaded length. For an
/// end view use [`simplified_thread_end_view`].
pub fn simplified_thread_lines(
    spec: &SimplifiedThreadSpec,
    basis: &ViewBasis,
) -> Result<Vec<(Point2<f64>, Point2<f64>)>, String> {
    let axis = Vector3::from(spec.axis).normalize();
    let view_dir = basis.view_dir_v();
    if axis.dot(&view_dir).abs() > 0.999 {
        return Err(
            "simplified_thread: this view looks along the thread axis, so the end-view \
             representation (a 3/4 minor-diameter circle) applies, not the two side lines"
                .to_string(),
        );
    }
    let origin = Point3::from(spec.origin);
    let end = origin + axis * spec.length_mm;
    // The minor-diameter line runs parallel to the axis, offset by the minor radius in the view
    // plane, perpendicular to the projected axis.
    let projected_axis = Vector2::new(axis.dot(&basis.right_v()), axis.dot(&basis.up_v()));
    if projected_axis.norm() < 1e-9 {
        return Err("simplified_thread: the thread axis projects to a point in this view".to_string());
    }
    let perpendicular = Vector2::new(-projected_axis.y, projected_axis.x).normalize();
    let minor_radius = spec.major_radius_mm * SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO;
    let a = basis.project(origin);
    let b = basis.project(end);
    let offset = perpendicular * minor_radius;
    Ok(vec![(a + offset, b + offset), (a - offset, b - offset)])
}

/// The end-view simplified thread representation: a 270° arc at the minor radius.
pub fn simplified_thread_end_view(spec: &SimplifiedThreadSpec, basis: &ViewBasis) -> Result<HlrCurve2D, String> {
    let axis = Vector3::from(spec.axis).normalize();
    if axis.dot(&basis.view_dir_v()).abs() <= 0.999 {
        return Err(
            "simplified_thread: the end-view representation needs a view along the thread axis; use \
             simplified_thread_lines for a side view"
                .to_string(),
        );
    }
    let center = basis.project(Point3::from(spec.origin));
    Ok(HlrCurve2D::Arc {
        center,
        semi_major: spec.major_radius_mm * SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO,
        semi_minor: spec.major_radius_mm * SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO,
        rotation_rad: 0.0,
        start_angle_rad: 0.0,
        end_angle_rad: 1.5 * std::f64::consts::PI,
        ccw: true,
        layer: HlrLineLayer::VisibleOutline,
    })
}

/// The hatch angles of an assembly section: adjacent parts are hatched `45°` apart.
pub fn assembly_hatch_angle(index: usize, base_angle_rad: f64) -> f64 {
    base_angle_rad + ADJACENT_HATCH_ANGLE_STEP_RAD * index as f64
}

/// Cut every part of an assembly with one plane and hatch each part at its own angle.
///
/// This is the assembly-section rule of ISO 128-30: the same cut plane, but adjacent parts must be
/// distinguishable, so their hatch runs at different angles (45° apart) instead of pretending to be
/// one part.
pub fn assembly_section_hatch(
    parts: &[AssemblySectionPart<'_>],
    plane: SectionPlane,
    spacing_mm: f64,
    base_angle_rad: f64,
) -> Result<Vec<AssemblyHatchRegion>, String> {
    if parts.is_empty() {
        return Err("assembly_section: at least one part is required".into());
    }
    if !(spacing_mm.is_finite() && spacing_mm > 0.0) {
        return Err(format!(
            "assembly_section: the hatch spacing must be positive, got {spacing_mm}"
        ));
    }
    let mut out = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        let slice = AnalyticalHlrEngine::section_view_2d_plane(part.solid, plane);
        let angle = assembly_hatch_angle(index, base_angle_rad);
        let hatch = hatch_lines(&slice.loops, spacing_mm, angle);
        let area: f64 = slice.loops.iter().map(|lp| polygon_area_signed(lp).abs()).sum();
        out.push(AssemblyHatchRegion {
            part: part.name.to_string(),
            angle_rad: angle,
            loops: slice.loops,
            hatch,
            area_mm2: area,
        });
    }
    Ok(out)
}

/// Write the drafting annotations of one projection as a standalone DXF document: a center mark
/// through every projected circle/ellipse, and the simplified thread representation for each thread
/// the caller declares.
///
/// The thread representation is never inferred from a cylindrical face: only a declared
/// [`SimplifiedThreadSpec`] is drawn, so a plain bore cannot acquire phantom thread lines.
pub fn export_annotation_dxf(
    projection: &HlrViewProjection,
    threads: &[SimplifiedThreadSpec],
) -> Result<String, String> {
    let marks = center_marks(&projection.curves, 0.08);
    let mut thread_lines: Vec<(Point2<f64>, Point2<f64>)> = Vec::new();
    let mut thread_arcs: Vec<HlrCurve2D> = Vec::new();
    let basis = ViewBasis::for_view(projection.view);
    for thread in threads {
        match simplified_thread_lines(thread, &basis) {
            Ok(lines) => thread_lines.extend(lines),
            Err(_) => thread_arcs.push(simplified_thread_end_view(thread, &basis)?),
        }
    }
    let mut bbox_min = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut bbox_max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut expand = |p: Point2<f64>| {
        bbox_min.x = bbox_min.x.min(p.x);
        bbox_min.y = bbox_min.y.min(p.y);
        bbox_max.x = bbox_max.x.max(p.x);
        bbox_max.y = bbox_max.y.max(p.y);
    };
    for segment in &projection.segments {
        expand(segment.p1);
        expand(segment.p2);
    }
    for curve in &projection.curves {
        for p in curve.points_for_bbox() {
            expand(p);
        }
    }
    for (a, b) in &thread_lines {
        expand(*a);
        expand(*b);
    }
    for curve in &thread_arcs {
        for p in curve.points_for_bbox() {
            expand(p);
        }
    }
    if !bbox_min.x.is_finite() {
        bbox_min = Point2::origin();
        bbox_max = Point2::origin();
    }
    let view = detached_placement(projection.view, Point2::new(40.0, 40.0), bbox_min, bbox_max);
    let mut dxf = String::with_capacity(8192);
    write_dxf_preamble(&mut dxf);
    let mut handles = 0x100;
    for segment in &projection.segments {
        write_dxf_line(
            &mut dxf,
            layer_name(segment.layer),
            view.to_sheet(segment.p1),
            view.to_sheet(segment.p2),
            &mut handles,
        );
    }
    for curve in &projection.curves {
        write_dxf_curve(&mut dxf, curve, &view, &mut handles);
    }
    for (a, b) in &marks {
        write_dxf_line(
            &mut dxf,
            "CENTER_AXIS",
            view.to_sheet(*a),
            view.to_sheet(*b),
            &mut handles,
        );
    }
    for (a, b) in &thread_lines {
        write_dxf_line(&mut dxf, "FRAME", view.to_sheet(*a), view.to_sheet(*b), &mut handles);
    }
    for curve in &thread_arcs {
        write_dxf_curve(&mut dxf, curve, &view, &mut handles);
    }
    write_dxf_end(&mut dxf);
    Ok(dxf)
}

/// A placement that maps a view-local millimetre frame onto the sheet at `origin`.
fn detached_placement(
    view: OrthoProjectionView,
    origin: Point2<f64>,
    bbox_min: Point2<f64>,
    bbox_max: Point2<f64>,
) -> HlrPlacedView {
    HlrPlacedView {
        view,
        label: String::new(),
        basis: ViewBasis::for_view(view),
        origin,
        scale: 1.0,
        bbox_min,
        bbox_max,
        segments: Vec::new(),
        curves: Vec::new(),
    }
}

/// Write a stepped section as a standalone DXF document (region outlines + per-step hatch + the
/// stepped cutting trace).
pub fn export_stepped_section_dxf(
    solid: &BRepSolid,
    spec: &SteppedSectionSpec,
    spacing_mm: f64,
) -> Result<String, String> {
    let section = AnalyticalHlrEngine::stepped_section_view(solid, spec)?;
    let mut dxf = String::with_capacity(8192);
    write_dxf_preamble(&mut dxf);
    let mut handles = 0x100;
    let margin = 30.0;
    let view = detached_placement(
        OrthoProjectionView::Front,
        Point2::new(
            margin + (section.bbox_max.x - section.bbox_min.x) * 0.5,
            margin + (section.bbox_max.y - section.bbox_min.y) * 0.5,
        ),
        section.bbox_min,
        section.bbox_max,
    );
    let to_sheet = |p: Point2<f64>| -> Point2<f64> {
        Point2::new(
            view.origin.x + (p.x - view.bbox_min.x),
            view.origin.y + (p.y - view.bbox_min.y),
        )
    };
    for (index, region) in section.regions.iter().enumerate() {
        for lp in &region.loops {
            for pair in lp.windows(2) {
                write_dxf_line(
                    &mut dxf,
                    "SECTION_VIEW",
                    to_sheet(pair[0]),
                    to_sheet(pair[1]),
                    &mut handles,
                );
            }
            if let (Some(first), Some(last)) = (lp.first(), lp.last()) {
                write_dxf_line(
                    &mut dxf,
                    "SECTION_VIEW",
                    to_sheet(*last),
                    to_sheet(*first),
                    &mut handles,
                );
            }
        }
        // Each step gets its own hatch; the angle alternates so a step boundary stays readable.
        for (a, b) in hatch_lines(
            &region.loops,
            spacing_mm,
            assembly_hatch_angle(index, std::f64::consts::FRAC_PI_4),
        ) {
            write_dxf_line(&mut dxf, "SECTION_HATCH", to_sheet(a), to_sheet(b), &mut handles);
        }
        write_dxf_text(
            &mut dxf,
            "DRAWING_LABELS",
            Point2::new(view.origin.x, view.origin.y - 12.0 - 4.0 * index as f64),
            &format!("STEP {} PLANE = {:.3}", index + 1, region.offset_mm),
            2.5,
            0.0,
            &mut handles,
        );
    }
    if section.cut_polyline.len() >= 2 {
        for pair in section.cut_polyline.windows(2) {
            write_dxf_line(
                &mut dxf,
                "SECTION_LINE",
                to_sheet(pair[0]),
                to_sheet(pair[1]),
                &mut handles,
            );
        }
    }
    write_dxf_text(
        &mut dxf,
        "DRAWING_LABELS",
        Point2::new(view.origin.x, view.origin.y - 6.0),
        &format!("STEPPED SECTION {}", section_axis_letter(section.axis)),
        3.0,
        0.0,
        &mut handles,
    );
    write_dxf_end(&mut dxf);
    Ok(dxf)
}

/// Write a detail view as a standalone DXF document: the clipped geometry at the detail scale, the
/// boundary circle and the label.
pub fn export_detail_view_dxf(projection: &HlrViewProjection, spec: &DetailViewSpec) -> Result<String, String> {
    let detail = AnalyticalHlrEngine::detail_view(projection, spec)?;
    let mut dxf = String::with_capacity(8192);
    write_dxf_preamble(&mut dxf);
    let mut handles = 0x100;
    let origin = Point2::new(120.0, 120.0);
    // The detail frame is anchored **on the detail centre**, so `to_sheet(p)` is
    // `origin + (p - center) * scale`: the boundary circle drawn at `origin` and the clipped
    // geometry then live in one coordinate system. Anchoring on the bounding-box corner (the
    // historical `HlrPlacedView` convention) offset the geometry by `radius * scale` from the
    // boundary circle — review B2 measured a radius-circle at (120,120) with its arcs at (124,124).
    let view = HlrPlacedView {
        view: detail.parent,
        label: detail.label.clone(),
        basis: ViewBasis::for_view(detail.parent),
        origin,
        scale: detail.scale,
        bbox_min: detail.center_parent,
        bbox_max: detail.center_parent,
        segments: Vec::new(),
        curves: Vec::new(),
    };
    for segment in &detail.segments {
        write_dxf_line(
            &mut dxf,
            layer_name(segment.layer),
            view.to_sheet(segment.p1),
            view.to_sheet(segment.p2),
            &mut handles,
        );
    }
    for curve in &detail.curves {
        write_dxf_curve(&mut dxf, curve, &view, &mut handles);
    }
    // Boundary circle (thin, on the frame layer) and the label under it.
    handles += 1;
    write!(
        dxf,
        "0\nCIRCLE\n8\nFRAME\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n",
        origin.x, origin.y, detail.boundary_radius_mm
    )
    .unwrap();
    write_dxf_text(
        &mut dxf,
        "DRAWING_LABELS",
        Point2::new(origin.x - detail.boundary_radius_mm, origin.y - 8.0),
        &detail.label,
        3.0,
        0.0,
        &mut handles,
    );
    write_dxf_text(
        &mut dxf,
        "DRAWING_LABELS",
        Point2::new(origin.x - detail.boundary_radius_mm, origin.y - 13.0),
        &format!("SCALE {:.2}:1", detail.scale),
        2.5,
        0.0,
        &mut handles,
    );
    write_dxf_end(&mut dxf);
    Ok(dxf)
}

/// Write an assembly section as a standalone DXF document: every part's cut outline, hatched at its
/// own angle.
pub fn export_assembly_section_dxf(
    parts: &[AssemblySectionPart<'_>],
    plane: SectionPlane,
    spacing_mm: f64,
) -> Result<String, String> {
    let regions = assembly_section_hatch(parts, plane, spacing_mm, std::f64::consts::FRAC_PI_4)?;
    let mut bbox_min = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut bbox_max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for region in &regions {
        for lp in &region.loops {
            for p in lp {
                bbox_min.x = bbox_min.x.min(p.x);
                bbox_min.y = bbox_min.y.min(p.y);
                bbox_max.x = bbox_max.x.max(p.x);
                bbox_max.y = bbox_max.y.max(p.y);
            }
        }
    }
    if !bbox_min.x.is_finite() {
        bbox_min = Point2::origin();
        bbox_max = Point2::origin();
    }
    let view = detached_placement(OrthoProjectionView::Front, Point2::new(40.0, 40.0), bbox_min, bbox_max);
    let to_sheet = |p: Point2<f64>| -> Point2<f64> {
        Point2::new(
            view.origin.x + (p.x - view.bbox_min.x),
            view.origin.y + (p.y - view.bbox_min.y),
        )
    };
    let mut dxf = String::with_capacity(16384);
    write_dxf_preamble(&mut dxf);
    let mut handles = 0x100;
    for (index, region) in regions.iter().enumerate() {
        for lp in &region.loops {
            for pair in lp.windows(2) {
                write_dxf_line(
                    &mut dxf,
                    "SECTION_VIEW",
                    to_sheet(pair[0]),
                    to_sheet(pair[1]),
                    &mut handles,
                );
            }
            if let (Some(first), Some(last)) = (lp.first(), lp.last()) {
                write_dxf_line(
                    &mut dxf,
                    "SECTION_VIEW",
                    to_sheet(*last),
                    to_sheet(*first),
                    &mut handles,
                );
            }
        }
        for (a, b) in &region.hatch {
            write_dxf_line(&mut dxf, "SECTION_HATCH", to_sheet(*a), to_sheet(*b), &mut handles);
        }
        write_dxf_text(
            &mut dxf,
            "DRAWING_LABELS",
            Point2::new(view.origin.x, view.origin.y - 10.0 - 4.0 * index as f64),
            &format!(
                "PART {} HATCH {:.1} DEG",
                region.part,
                region.angle_rad.to_degrees().rem_euclid(180.0)
            ),
            2.5,
            0.0,
            &mut handles,
        );
    }
    write_dxf_end(&mut dxf);
    Ok(dxf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::extrude_polygon_brep;

    #[test]
    fn test_export_section_cut_svg_slices_actual_non_rect_mesh_loops() {
        // L-shaped profile in XY extruded along Z in [0, 30]
        let l_pts = vec![
            [0.0, 0.0],
            [100.0, 0.0],
            [100.0, 30.0],
            [30.0, 30.0],
            [30.0, 80.0],
            [0.0, 80.0],
        ];
        let l_solid = extrude_polygon_brep(&l_pts, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 30.0, 0.0, "L_Bracket").unwrap();
        let svg_hit = AnalyticalHlrEngine::export_section_cut_svg(&l_solid, 15.0);
        assert!(
            svg_hit.contains("1 loops"),
            "expected 1 closed loop in L-bracket cut: {}",
            svg_hit
        );
        assert!(
            svg_hit.contains("<path d=\"M"),
            "expected sliced contour <path>, got: {}",
            svg_hit
        );
        assert!(!svg_hit.contains("<rect "), "must NOT emit fake bbox <rect>");

        let svg_miss = AnalyticalHlrEngine::export_section_cut_svg(&l_solid, 50.0);
        assert!(
            svg_miss.contains("0 loops"),
            "miss plane Z=50 must produce 0 loops: {}",
            svg_miss
        );
        assert!(!svg_miss.contains("<path "));
    }

    #[test]
    fn test_view_basis_is_orthonormal_right_handed() {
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
            assert!((r.norm() - 1.0).abs() < 1e-12, "{view:?} right");
            assert!((u.norm() - 1.0).abs() < 1e-12, "{view:?} up");
            assert!((d.norm() - 1.0).abs() < 1e-12, "{view:?} dir");
            assert!(r.dot(&u).abs() < 1e-12, "{view:?} r.u");
            assert!(r.dot(&d).abs() < 1e-12, "{view:?} r.d");
            assert!(u.dot(&d).abs() < 1e-12, "{view:?} u.d");
            let up_check = r.cross(&d);
            assert!((up_check - u).norm() < 1e-12, "{view:?} up = right x view_dir");
        }
    }
}

// ---------------------------------------------------------------------------
// WP-18.2 / M17 — the drafting bridge's own acceptance tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod wp_18_2_drafting_bridge_tests {
    use super::*;
    use std::path::PathBuf;

    /// An OCCT-written STEP payload committed as evidence: 28 faces (planes, cylinders, B-spline
    /// patches) and 68 edges (lines, circles, ellipses, B-splines). It is the real output of the
    /// export authority this bridge has to read, not a hand-written stub.
    fn occt_written_step() -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/evidence/deep_test/samples/s06_manifold.aether_occt.stp");
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
    }

    #[test]
    fn drafting_solid_from_step_rebuilds_an_occt_written_brep() {
        let step = occt_written_step();
        assert!(
            step.contains("MANIFOLD_SOLID_BREP"),
            "control: the fixture is a real solid B-Rep"
        );
        let solid = drafting_solid_from_step(&step).expect("the OCCT payload must rebuild");
        assert!(!solid.faces.is_empty(), "the rebuilt body must carry faces");
        assert!(
            solid.volume_mm3 > 0.0,
            "the rebuilt body must enclose volume, got {}",
            solid.volume_mm3
        );
        assert!(
            solid.exact_brep.is_some(),
            "the drafting B-Rep must carry the exact model"
        );
        let exact = solid.exact_brep.as_ref().unwrap();
        let cylinders = exact
            .faces
            .values()
            .filter(|face| matches!(face.surface, ExactSurface3D::Cylindrical { .. }))
            .count();
        let circles = exact
            .edges
            .values()
            .filter(|edge| matches!(edge.curve_3d, ExactCurve3D::Circle { .. }))
            .count();
        assert!(
            cylinders >= 1,
            "the fixture carries cylindrical faces; rebuilt {cylinders}"
        );
        assert!(circles >= 1, "the fixture carries circular edges; rebuilt {circles}");
        assert_eq!(
            solid.faces.len(),
            exact.faces.len(),
            "one mesh face per exact face is required for the drafting channels"
        );
    }

    #[test]
    fn drafting_solid_from_step_refuses_facets_and_garbage() {
        let faceted = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1 = FACETED_BREP('x',#2);\nENDSEC;\n\
                       END-ISO-10303-21;\n";
        let error = drafting_solid_from_step(faceted).expect_err("a faceted body has no exact drafting geometry");
        assert!(
            error.contains("FACETED_BREP"),
            "the refusal must name the representation: {error}"
        );
        for garbage in ["", "not a step file", "ISO-10303-21;\nDATA;\nENDSEC;\n"] {
            assert!(
                drafting_solid_from_step(garbage).is_err(),
                "garbage payload {garbage:?} must be refused"
            );
        }
    }

    #[test]
    fn brep_with_voids_is_split_into_an_outer_shell_and_void_shells() {
        // A hollow body is `BREP_WITH_VOIDS('name',#outer,(#oriented_void,...))`; the reader has to
        // resolve the `ORIENTED_CLOSED_SHELL` to the `CLOSED_SHELL` before it can rebuild anything.
        let text = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n\
                    #7 = BREP_WITH_VOIDS('hollow',#16,(#2722));\n\
                    #2722 = ORIENTED_CLOSED_SHELL('',*,#2700,.F.);\n\
                    #2700 = CLOSED_SHELL('',(#2701));\n\
                    ENDSEC;\nEND-ISO-10303-21;\n";
        let data = step_data_section(text).unwrap();
        let decoded = step_brep_with_voids(data)
            .unwrap()
            .expect("BREP_WITH_VOIDS must decode");
        assert_eq!(decoded.outer_shell, 16);
        assert_eq!(
            decoded.void_shells,
            vec![2700],
            "the oriented void must resolve to its shell"
        );
        let solid_text = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1 = MANIFOLD_SOLID_BREP('x',#2);\nENDSEC;\n\
                          END-ISO-10303-21;\n";
        let data = step_data_section(solid_text).unwrap();
        assert!(step_brep_with_voids(data).unwrap().is_none());
    }

    #[test]
    fn a_hollow_body_merges_without_an_id_collision() {
        // Merge two bodies (a stand-in for an outer shell plus one cavity shell) and prove the merged
        // model keeps every entity addressable: that is what the id remap is for.
        let step = occt_written_step();
        let outer = StepPart21Parser::parse_stp_to_solid(&step).expect("fixture parses");
        let void = StepPart21Parser::parse_stp_to_solid(&step).expect("fixture parses twice");
        let outer_faces = outer.faces.len();
        let merged = merge_exact_breps(outer, vec![void]).expect("the merge must succeed");
        assert_eq!(merged.faces.len(), outer_faces * 2, "both bodies' faces must survive");
        assert_eq!(merged.void_shells.len(), 1, "the cavity shell must be kept as a void");
        let unique: std::collections::BTreeSet<u32> = merged.faces.keys().copied().collect();
        assert_eq!(
            unique.len(),
            merged.faces.len(),
            "face ids must stay unique after the remap"
        );
        for face_id in &merged.void_shells[0].face_ids {
            assert!(
                merged.faces.contains_key(face_id),
                "void shell references missing face {face_id}"
            );
        }
        for face in merged.faces.values() {
            for bound in &face.bounds {
                for coedge in &bound.coedges {
                    assert!(
                        merged.edges.contains_key(&coedge.edge_id),
                        "loop references missing edge {}",
                        coedge.edge_id
                    );
                }
            }
        }
    }

    #[test]
    fn an_occt_brep_projects_true_conic_arcs_instead_of_chords() {
        let solid = drafting_solid_from_step(&occt_written_step()).expect("fixture rebuilds");
        let mut arc_count = 0usize;
        let mut chorded_curves = 0usize;
        for view in [
            OrthoProjectionView::Front,
            OrthoProjectionView::Top,
            OrthoProjectionView::Iso,
        ] {
            let projected = AnalyticalHlrEngine::project_view(&solid, view);
            for curve in &projected.curves {
                match curve {
                    HlrCurve2D::Arc {
                        semi_major, semi_minor, ..
                    } => {
                        arc_count += 1;
                        assert!(semi_major.is_finite() && semi_minor.is_finite());
                        assert!(*semi_minor > 0.0, "an emitted arc must not be edge-on");
                    }
                    HlrCurve2D::Polyline { .. } => chorded_curves += 1,
                    _ => {}
                }
            }
        }
        assert!(
            arc_count > 0,
            "the OCCT B-Rep must project exact arcs (chords: {chorded_curves})"
        );
        // Every emitted arc's end points must be on its conic, i.e. a writer can draw it.
        let projected = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Top);
        for curve in &projected.curves {
            if let HlrCurve2D::Arc {
                center,
                semi_major,
                semi_minor,
                rotation_rad,
                start_angle_rad,
                end_angle_rad,
                ..
            } = curve
            {
                let start =
                    HlrCurve2D::arc_point_at(*center, *semi_major, *semi_minor, *rotation_rad, *start_angle_rad);
                let end = HlrCurve2D::arc_point_at(*center, *semi_major, *semi_minor, *rotation_rad, *end_angle_rad);
                for point in [start, end] {
                    let (s, c) = rotation_rad.sin_cos();
                    let local = Vector2::new(
                        (point.x - center.x) * c + (point.y - center.y) * s,
                        -(point.x - center.x) * s + (point.y - center.y) * c,
                    );
                    let residual = (local.x / semi_major).powi(2) + (local.y / semi_minor).powi(2) - 1.0;
                    assert!(residual.abs() < 1e-9, "arc end point off the conic: {residual:e}");
                }
            }
        }
    }

    #[test]
    fn the_drawing_svg_of_an_occt_body_carries_arc_commands() {
        let solid = drafting_solid_from_step(&occt_written_step()).expect("fixture rebuilds");
        let spec = DrawingSpec {
            part_name: "WP18_2".to_string(),
            ..DrawingSpec::default()
        };
        let export = AnalyticalHlrEngine::export_drawing_svg(&solid, &[], &spec);
        assert!(export.text.contains("<svg"), "control: the drawing must be SVG");
        let arc_commands = export.text.matches(" A").count();
        let curved_elements = export.text.matches("<circle").count() + export.text.matches("<ellipse").count();
        assert!(
            arc_commands > 0 || curved_elements > 0,
            "the drawing must carry real curved geometry (<circle>/<ellipse>/A command), got {} bytes",
            export.text.len()
        );
    }
}
