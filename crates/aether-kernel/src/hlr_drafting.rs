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
use crate::brep::{AnalyticalSurface, BRepFace, BRepSolid};
use crate::exact_brep::{ExactCurve3D, TopoEdge};
use nalgebra::{Point2, Point3, Vector2, Vector3};
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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
}

impl HlrCurve2D {
    pub fn layer(&self) -> HlrLineLayer {
        match self {
            Self::Circle { layer, .. } | Self::Ellipse { layer, .. } | Self::Polyline { layer, .. } => *layer,
        }
    }

    fn set_layer(&mut self, new_layer: HlrLineLayer) {
        match self {
            Self::Circle { layer, .. } | Self::Ellipse { layer, .. } | Self::Polyline { layer, .. } => {
                *layer = new_layer;
            }
        }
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
        }
    }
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
    let center = Point2::new(c.x, c.y);
    let extent = (2.0 * l1).sqrt();
    Some((center - dir * extent, center + dir * extent))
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
        out.extend(curve_from_samples(&samples_2d, &layers, closed));
    }
    out
}

fn curve_geometry_key(curve: &HlrCurve2D) -> Option<[i64; 6]> {
    let q = |v: f64| (v * 1e6).round() as i64;
    match curve {
        HlrCurve2D::Circle { center, radius, .. } => Some([0, q(center.x), q(center.y), q(*radius), 0, 0]),
        HlrCurve2D::Ellipse {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            ..
        } => Some([
            1,
            q(center.x),
            q(center.y),
            q(*semi_major),
            q(*semi_minor),
            q(rotation_rad.to_degrees()),
        ]),
        HlrCurve2D::Polyline { .. } => None,
    }
}

/// Merge geometrically coincident circles/ellipses (near and far rim of a through feature project
/// onto each other); keep a visible style over a hidden one.
fn dedupe_curves(curves: &mut Vec<HlrCurve2D>) {
    let mut kept: Vec<HlrCurve2D> = Vec::with_capacity(curves.len());
    let mut keys: Vec<[i64; 6]> = Vec::new();
    for curve in curves.drain(..) {
        match curve_geometry_key(&curve) {
            Some(key) => {
                if let Some(pos) = keys.iter().position(|k| *k == key) {
                    if kept[pos].layer() == HlrLineLayer::HiddenDashed && curve.layer() == HlrLineLayer::VisibleOutline
                    {
                        kept[pos].set_layer(HlrLineLayer::VisibleOutline);
                    }
                } else {
                    keys.push(key);
                    kept.push(curve);
                }
            }
            None => kept.push(curve),
        }
    }
    *curves = kept;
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
    layout_projected_views_with_section_reserved(views, section_size_mm, 0.0)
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
fn layout_projected_views_with_section_reserved(
    views: Vec<HlrViewProjection>,
    section_size_mm: Option<(f64, f64)>,
    left_reserve_mm: f64,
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
    let left_inset = SHEET_MARGIN_MM + 5.0 + left_reserve_mm.max(0.0);
    let avail_w = (A3_WIDTH_MM - left_inset - SHEET_MARGIN_MM - 5.0).max(1.0);
    let avail_h = A3_HEIGHT_MM - DRAWING_AREA_BOTTOM_MM - SHEET_MARGIN_MM - 10.0;

    // Footprint of the finished layout in **sheet** millimetres for a trial scale. The inter-view
    // gaps are sheet distances and must not be scaled with the model geometry; the previous fit
    // test scaled everything (`total * s`), which underestimated the width by `2 * gap * (1 - s)`
    // and let a scaled layout still overrun the A3 frame. `sheet_extents(scale)` is exactly the
    // footprint the placement below produces, so the chosen standard scale always fits.
    let sheet_extents = |s: f64| -> (f64, f64) {
        let lower_row_w = (fw + rw + iw) * s + 2.0 * gap;
        let upper_row_w = tw * s + if section_size_mm.is_some() { gap + sw * s } else { 0.0 };
        let height = lower_row_h * s + gap + upper_row_h * s;
        (lower_row_w.max(upper_row_w), height)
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

    // Third-angle placement in a local y-up frame: front/right/iso in the lower row, top view in
    // the upper row (above the front view), section slot to the right of the top view.
    //
    // The offsets below are **sheet** millimetres. A view's own geometry is scaled by `scale`, so
    // the distance between views must be scaled as well; placing views at their unscaled model
    // offsets would push the right-hand views far outside the A3 frame (observed: iso view at
    // x ≈ 1411 mm on a 420 mm sheet).
    let lower_y = 0.0;
    let upper_y = lower_row_h * scale + gap;
    let front_x = 0.0;
    let right_x = fw * scale + gap;
    let iso_x = right_x + rw * scale + gap;
    let section_origin = section_size_mm.map(|_| Point2::new(tw * scale + gap, upper_y));
    let mut placed: Vec<HlrPlacedView> = Vec::new();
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
    placed.push(placed_view(front, "FRONT VIEW", front_x, lower_y, scale));
    placed.push(placed_view(right, "RIGHT VIEW", right_x, lower_y, scale));
    placed.push(placed_view(iso, "ISOMETRIC VIEW", iso_x, lower_y, scale));
    placed.push(placed_view(top, "TOP VIEW", front_x, upper_y, scale));

    // Actual sheet extents of the placed views (the exact expression the scale fit test used).
    let (width_mm, height_mm) = sheet_extents(scale);

    // Shift the whole drawing into the sheet: centre it horizontally in the remaining drawing area,
    // put the bottom at DRAWING_AREA_BOTTOM_MM and leave room for dimension lines.
    let dx = left_inset + ((A3_WIDTH_MM - left_inset - SHEET_MARGIN_MM - 5.0) - width_mm).max(0.0) * 0.5;
    let dy = DRAWING_AREA_BOTTOM_MM + 6.0;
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
}

impl DimensionSeed {
    pub fn parameter(label: impl Into<String>, value_mm: f64) -> Self {
        Self {
            label: label.into(),
            value_mm,
            source: DimensionSeedSource::Parameter,
            tolerance: None,
        }
    }

    /// A dimension whose model parameter carries a tolerance band (WP-I2).
    pub fn parameter_with_tolerance(label: impl Into<String>, value_mm: f64, tolerance: DimensionTolerance) -> Self {
        Self {
            label: label.into(),
            value_mm,
            source: DimensionSeedSource::Parameter,
            tolerance: Some(tolerance),
        }
    }

    pub fn sketch_distance(label: impl Into<String>, value_mm: f64) -> Self {
        Self {
            label: label.into(),
            value_mm,
            source: DimensionSeedSource::SketchDistance,
            tolerance: None,
        }
    }

    /// Attach (or clear) the tolerance band of this dimension.
    pub fn with_tolerance(mut self, tolerance: Option<DimensionTolerance>) -> Self {
        self.tolerance = tolerance;
        self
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimensionMatchReport {
    pub dimensions: Vec<MatchedDimension>,
    /// Seeds that had no corresponding measurable 3D quantity (reported, never invented).
    pub unmatched_seeds: Vec<String>,
    pub candidate_count: usize,
    pub tolerance_mm: f64,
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
        if let AnalyticalSurface::Cylinder { origin, axis, radius } = &face.surface {
            let ax = Vector3::from(*axis).normalize();
            let axis_index = (0..3)
                .max_by(|&a, &b| ax[a].abs().partial_cmp(&ax[b].abs()).unwrap())
                .unwrap_or(2);
            // Project the face centroid onto the axis line to get a stable feature centre.
            let o = Point3::from(*origin);
            let t = (Point3::from(face.centroid) - o).dot(&ax);
            let center = o + ax * t;
            let key = (axis_index, (radius * 1e6).round() * 1e-6, center);
            if seen_cylinders.iter().any(|(ai, r, c)| {
                *ai == key.0 && (r - radius).abs() < 1e-6 && (Vector3::from(*c) - center.coords).norm() < 1e-6
            }) {
                continue;
            }
            seen_cylinders.push((axis_index, *radius, [center.x, center.y, center.z]));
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
            let a = [center.x, center.y, center.z];
            let rim = center + radial * *radius;
            let b = [rim.x, rim.y, rim.z];
            if face.is_inner_cavity {
                out.push(MeasuredQuantity {
                    value_mm: 2.0 * *radius,
                    kind: DrawingDimensionKind::Diameter,
                    view,
                    anchor_a: a,
                    anchor_b: b,
                });
            } else {
                out.push(MeasuredQuantity {
                    value_mm: *radius,
                    kind: DrawingDimensionKind::Radius,
                    view,
                    anchor_a: a,
                    anchor_b: b,
                });
            }
        }
    }
    out
}

/// Match caller-supplied dimension seeds (`@param` values / sketch distance constraints) against
/// measurements of the 3D B-Rep.
///
/// Matching is an exact-value correspondence within `tolerance_mm` (default `1e-6`); a seed with no
/// matching measured quantity is reported in `unmatched_seeds` and produces no dimension — the
/// drawing never invents a value that is not in the model.
pub fn match_dimension_seeds(solid: &BRepSolid, seeds: &[DimensionSeed]) -> DimensionMatchReport {
    let tolerance = 1e-6;
    let candidates = measured_quantities(solid);
    let candidate_count = candidates.len();
    let mut used = vec![false; candidates.len()];
    let mut dimensions = Vec::new();
    let mut unmatched = Vec::new();
    for seed in seeds {
        let mut best: Option<(usize, f64)> = None;
        for (i, c) in candidates.iter().enumerate() {
            if used[i] {
                continue;
            }
            let residual = (c.value_mm - seed.value_mm).abs();
            if residual <= tolerance {
                best = Some((i, residual));
                break;
            }
        }
        match best {
            Some((i, residual)) => {
                used[i] = true;
                let c = &candidates[i];
                dimensions.push(MatchedDimension {
                    label: seed.label.clone(),
                    kind: c.kind,
                    value_mm: seed.value_mm,
                    measured_value_mm: c.value_mm,
                    residual_mm: residual,
                    source: seed.source,
                    view: c.view,
                    tolerance: seed.tolerance,
                    anchor_a: c.anchor_a,
                    anchor_b: c.anchor_b,
                });
            }
            None => unmatched.push(seed.label.clone()),
        }
    }
    DimensionMatchReport {
        dimensions,
        unmatched_seeds: unmatched,
        candidate_count,
        tolerance_mm: tolerance,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawingExport {
    pub text: String,
    pub scale_denominator: u32,
    pub view_count: usize,
    pub dimension_report: DimensionMatchReport,
    pub section_present: bool,
    pub section_offset_mm: Option<f64>,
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
}

/// Compose the full 2D drawing (views + dimensions + title block + section) for a solid.
struct ComposedDrawing {
    layout: ThreeViewLayout,
    dims: Vec<PlacedDimension>,
    report: DimensionMatchReport,
    section: Option<SectionDrawing>,
    spec: DrawingSpec,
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
    fn compose(solid: &BRepSolid, seeds: &[DimensionSeed], spec: &DrawingSpec) -> Self {
        // 1. Project the orthographic views (+ optional isometric) in third-angle order.
        let mut projections = vec![
            AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Front),
            AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Right),
            AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Top),
        ];
        if spec.include_iso {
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
        let layout = layout_projected_views_with_section_reserved(projections, section_size, left_reserve_mm);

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

        Self {
            layout,
            dims: placed,
            report,
            section,
            spec: spec.clone(),
        }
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

        // Title block.
        for (layer, p, text, height, rotation) in title_block_entities(&self.spec, &self.layout) {
            write_dxf_text(&mut dxf, layer, p, &text, height, rotation, &mut handles);
        }
        for (p1, p2) in title_block_lines(&self.layout) {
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
            A3_WIDTH_MM, A3_HEIGHT_MM, A3_WIDTH_MM, A3_HEIGHT_MM
        )
        .unwrap();
        let y_down = |p: Point2<f64>| -> (f64, f64) { (p.x, A3_HEIGHT_MM - p.y) };
        // Sheet frame + title block frame.
        let frame = (
            Point2::new(SHEET_MARGIN_MM, SHEET_MARGIN_MM),
            Point2::new(A3_WIDTH_MM - SHEET_MARGIN_MM, A3_HEIGHT_MM - SHEET_MARGIN_MM),
        );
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
        for (p1, p2) in title_block_lines(&self.layout) {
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
        for (layer, p, text, height, rotation) in title_block_entities(&self.spec, &self.layout) {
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
            let offset = 12.0 + 9.0 * dim.stack as f64;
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
            let offset = 14.0 + 9.0 * dim.stack as f64;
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
            let leader_len = 18.0;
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

fn dimension_text_position(dim: &PlacedDimension) -> Point2<f64> {
    match dim.kind {
        DrawingDimensionKind::Horizontal => {
            let y = dim.view_bbox_min.y - (12.0 + 9.0 * dim.stack as f64) + 2.5;
            Point2::new((dim.a.x + dim.b.x) * 0.5, y)
        }
        DrawingDimensionKind::Vertical => {
            let x = dim.view_bbox_min.x - (14.0 + 9.0 * dim.stack as f64);
            Point2::new(x - 3.0, (dim.a.y + dim.b.y) * 0.5)
        }
        DrawingDimensionKind::Diameter | DrawingDimensionKind::Radius => {
            let center = dim.a;
            let rim = dim.b;
            let dir = (rim - center).try_normalize(1e-9).unwrap_or_else(Vector2::x);
            rim + dir * 18.0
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
    let text_rotation = if dim.kind == DrawingDimensionKind::Vertical {
        90.0
    } else {
        0.0
    };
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
            let y = dim.view_bbox_min.y - (12.0 + 9.0 * dim.stack as f64);
            Point2::new((dim.a.x + dim.b.x) * 0.5, y)
        }
        DrawingDimensionKind::Vertical => {
            let x = dim.view_bbox_min.x - (14.0 + 9.0 * dim.stack as f64);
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
            dim.a.x, dim.a.y, 18.0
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

fn title_block_marker(_layout: &ThreeViewLayout) -> (f64, f64) {
    (A3_WIDTH_MM - SHEET_MARGIN_MM - TITLE_BLOCK_WIDTH_MM, SHEET_MARGIN_MM)
}

fn title_block_lines(_layout: &ThreeViewLayout) -> Vec<(Point2<f64>, Point2<f64>)> {
    let (x0, y0) = title_block_marker(_layout);
    let x1 = A3_WIDTH_MM - SHEET_MARGIN_MM;
    let y1 = y0 + TITLE_BLOCK_HEIGHT_MM;
    let mut out = vec![
        (Point2::new(x0, y0), Point2::new(x1, y0)),
        (Point2::new(x0, y1), Point2::new(x1, y1)),
        (Point2::new(x0, y0), Point2::new(x0, y1)),
        (Point2::new(x1, y0), Point2::new(x1, y1)),
    ];
    // Inner rows.
    for frac in [0.25, 0.5, 0.75] {
        let y = y0 + TITLE_BLOCK_HEIGHT_MM * frac;
        out.push((Point2::new(x0, y), Point2::new(x1, y)));
    }
    // Column split for the header row.
    let xm = x0 + TITLE_BLOCK_WIDTH_MM * 0.55;
    out.push((Point2::new(xm, y0), Point2::new(xm, y1)));
    out
}

fn title_block_entities(
    spec: &DrawingSpec,
    layout: &ThreeViewLayout,
) -> Vec<(&'static str, Point2<f64>, String, f64, f64)> {
    let (x0, y0) = title_block_marker(layout);
    let rows = TITLE_BLOCK_HEIGHT_MM / 4.0;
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
    let xm = x0 + TITLE_BLOCK_WIDTH_MM * 0.55;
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
        format!("UNITS: {} / THIRD ANGLE", spec.units),
        3.2,
    );
    push(xm + 3.0, y0 + 5.0, "DIMENSIONS FROM MODEL SOURCE".to_string(), 2.4);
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
         0\nTABLE\n2\nLAYER\n70\n12\n"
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
        let drawing = ComposedDrawing::compose(solid, seeds, spec);
        let text = drawing.to_dxf();
        export_of(drawing, text)
    }

    /// Full parametric drawing as SVG.
    pub fn export_drawing_svg(solid: &BRepSolid, seeds: &[DimensionSeed], spec: &DrawingSpec) -> DrawingExport {
        let drawing = ComposedDrawing::compose(solid, seeds, spec);
        let text = drawing.to_svg();
        export_of(drawing, text)
    }
}

fn export_of(drawing: ComposedDrawing, text: String) -> DrawingExport {
    DrawingExport {
        text,
        scale_denominator: drawing.layout.scale_denominator,
        view_count: drawing.layout.views.len(),
        dimension_report: drawing.report,
        section_present: drawing.section.is_some(),
        section_offset_mm: drawing.section.map(|s| s.offset_mm),
    }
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
