use crate::brep::BRepSolid;
use nalgebra::{Point2, Point3, Vector3};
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HlrSegment2D {
    pub p1: Point2<f64>,
    pub p2: Point2<f64>,
    pub layer: HlrLineLayer,
    pub quantitative_invisibility: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HlrViewProjection {
    pub view: OrthoProjectionView,
    pub segments: Vec<HlrSegment2D>,
    pub bbox_min: Point2<f64>,
    pub bbox_max: Point2<f64>,
}

/// Analytical Hidden Line Removal (HLR) engine with Silhouette Extraction & Quantitative Invisibility (QI).
pub struct AnalyticalHlrEngine;

impl AnalyticalHlrEngine {
    /// Compute analytical HLR 2D line segments for a given orthographic view.
    pub fn project_view(solid: &BRepSolid, view: OrthoProjectionView) -> HlrViewProjection {
        let (view_dir, right_ax, up_ax) = match view {
            OrthoProjectionView::Front => (
                Vector3::new(0.0, 1.0, 0.0),
                Vector3::new(1.0, 0.0, 0.0),
                Vector3::new(0.0, 0.0, 1.0),
            ),
            OrthoProjectionView::Top => (
                Vector3::new(0.0, 0.0, -1.0),
                Vector3::new(1.0, 0.0, 0.0),
                Vector3::new(0.0, 1.0, 0.0),
            ),
            OrthoProjectionView::Right => (
                Vector3::new(-1.0, 0.0, 0.0),
                Vector3::new(0.0, 1.0, 0.0),
                Vector3::new(0.0, 0.0, 1.0),
            ),
        };

        let project_pt = |p: Point3<f64>| -> (Point2<f64>, f64) {
            let v = p.coords;
            (Point2::new(v.dot(&right_ax), v.dot(&up_ax)), v.dot(&view_dir))
        };

        // 1. Collect candidate 3D edges: topological BRep edges + analytical cylinder silhouette generators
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
            if let crate::brep::AnalyticalSurface::Cylinder { origin, axis, radius } = f.surface {
                let ax = Vector3::from(axis).normalize();
                let o = Point3::from(origin);
                // Project face bbox extents along axis to determine cylinder segment endpoints
                let mut t_min = f64::INFINITY;
                let mut t_max = f64::NEG_INFINITY;
                for tri in &f.triangles {
                    for &vi in tri {
                        let pt = Point3::from(solid.vertices[vi]);
                        let t = (pt - o).dot(&ax);
                        t_min = t_min.min(t);
                        t_max = t_max.max(t);
                    }
                }
                if t_max > t_min + 1e-4 {
                    let ext = (t_max - t_min) * 0.08;
                    center_axes.push((o + ax * (t_min - ext), o + ax * (t_max + ext)));
                    let sil_cross = ax.cross(&view_dir);
                    if sil_cross.norm() > 1e-4 {
                        let sil_dir = sil_cross.normalize() * radius;
                        for sign in [-1.0, 1.0] {
                            let p0 = o + sil_dir * sign + ax * t_min;
                            let p1 = o + sil_dir * sign + ax * t_max;
                            raw_segments_3d.push((p0, p1, HlrLineLayer::VisibleOutline, vec![f.face_id]));
                        }
                    }
                }
            }
        }

        // 2. Quantitative Invisibility (QI) segmentation: split edges at 2D crossings & midpoint ray-cast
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

        let mut bmin = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut bmax = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for s in &segments {
            for p in [s.p1, s.p2] {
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

        HlrViewProjection {
            view,
            segments,
            bbox_min: bmin,
            bbox_max: bmax,
        }
    }

    /// Generate 3-view (Front, Top, Right) engineering drawing in standard SVG format.
    pub fn export_three_view_svg(solid: &BRepSolid) -> String {
        let front = Self::project_view(solid, OrthoProjectionView::Front);
        let top = Self::project_view(solid, OrthoProjectionView::Top);
        let right = Self::project_view(solid, OrthoProjectionView::Right);

        let mut svg = String::with_capacity(8192);
        writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 600" width="800" height="600" style="background:#0f172a">"#
        )
        .unwrap();

        let render_view = |out: &mut String, vp: &HlrViewProjection, ox: f64, oy: f64, title: &str| {
            writeln!(
                out,
                r##"<text x="{:.1}" y="{:.1}" fill="#94a3b8" font-size="13" font-family="monospace">{}</text>"##,
                ox,
                oy - 12.0,
                title
            )
            .unwrap();
            let dx = (vp.bbox_max.x - vp.bbox_min.x).max(1.0);
            let dy = (vp.bbox_max.y - vp.bbox_min.y).max(1.0);
            let scale = (220.0 / dx).min(180.0 / dy);

            for seg in &vp.segments {
                let x1 = ox + (seg.p1.x - vp.bbox_min.x) * scale;
                let y1 = oy + (vp.bbox_max.y - seg.p1.y) * scale;
                let x2 = ox + (seg.p2.x - vp.bbox_min.x) * scale;
                let y2 = oy + (vp.bbox_max.y - seg.p2.y) * scale;
                let (stroke, width, dash) = match seg.layer {
                    HlrLineLayer::VisibleOutline => ("#f8fafc", "1.8", ""),
                    HlrLineLayer::HiddenDashed => ("#38bdf8", "0.9", r#" stroke-dasharray="5,4""#),
                    HlrLineLayer::CenterAxis => ("#f43f5e", "0.7", r#" stroke-dasharray="10,3,2,3""#),
                };
                writeln!(
                    out,
                    r#"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="{}"{} />"#,
                    x1, y1, x2, y2, stroke, width, dash
                )
                .unwrap();
            }
        };

        render_view(&mut svg, &front, 60.0, 50.0, "FRONT VIEW (+Y)");
        render_view(&mut svg, &right, 440.0, 50.0, "RIGHT VIEW (+X)");
        render_view(&mut svg, &top, 60.0, 330.0, "TOP VIEW (+Z)");

        writeln!(svg, "</svg>").unwrap();
        svg
    }

    /// Generate 3-view engineering drawing in AutoCAD DXF R2018 format with standard ISO layers.
    pub fn export_three_view_dxf(solid: &BRepSolid) -> String {
        let front = Self::project_view(solid, OrthoProjectionView::Front);
        let top = Self::project_view(solid, OrthoProjectionView::Top);
        let right = Self::project_view(solid, OrthoProjectionView::Right);

        let mut dxf = String::with_capacity(8192);
        write!(
            dxf,
            "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1027\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
             0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n3\n\
             0\nLAYER\n2\nVISIBLE_OUTLINE\n70\n0\n62\n7\n6\nCONTINUOUS\n\
             0\nLAYER\n2\nHIDDEN_DASHED\n70\n0\n62\n4\n6\nDASHED\n\
             0\nLAYER\n2\nCENTER_AXIS\n70\n0\n62\n1\n6\nDASHDOT\n\
             0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n"
        )
        .unwrap();

        let write_vp = |out: &mut String, vp: &HlrViewProjection, ox: f64, oy: f64| {
            for seg in &vp.segments {
                let layer = match seg.layer {
                    HlrLineLayer::VisibleOutline => "VISIBLE_OUTLINE",
                    HlrLineLayer::HiddenDashed => "HIDDEN_DASHED",
                    HlrLineLayer::CenterAxis => "CENTER_AXIS",
                };
                write!(
                    out,
                    "0\nLINE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n11\n{:.6}\n21\n{:.6}\n31\n0.0\n",
                    layer,
                    ox + seg.p1.x,
                    oy + seg.p1.y,
                    ox + seg.p2.x,
                    oy + seg.p2.y
                )
                .unwrap();
            }
        };

        write_vp(&mut dxf, &front, 0.0, 200.0);
        write_vp(&mut dxf, &right, 250.0, 200.0);
        write_vp(&mut dxf, &top, 0.0, 0.0);

        // Emit native DXF CIRCLE entities in TOP view for exact cylindrical holes
        for f in &solid.faces {
            if let crate::brep::AnalyticalSurface::Cylinder { origin, axis, radius } = f.surface {
                if axis[2].abs() > 0.99 {
                    write!(
                        dxf,
                        "0\nCIRCLE\n8\nVISIBLE_OUTLINE\n10\n{:.6}\n20\n{:.6}\n30\n0.0\n40\n{:.6}\n",
                        origin[0], origin[1], radius
                    )
                    .unwrap();
                }
            }
        }

        write!(dxf, "0\nENDSEC\n0\nEOF\n").unwrap();
        dxf
    }

    /// Generate an ANSI/ISO hatched cross-section view SVG sliced at plane `Z = section_z_mm`
    /// by intersecting every triangle across the solid mesh and chaining closed 2D loops.
    pub fn export_section_cut_svg(solid: &BRepSolid, section_z_mm: f64) -> String {
        let mut raw_segments: Vec<([f64; 2], [f64; 2])> = Vec::new();
        for f in &solid.faces {
            for tri in &f.triangles {
                let pts = [solid.vertices[tri[0]], solid.vertices[tri[1]], solid.vertices[tri[2]]];
                let d = [
                    pts[0][2] - section_z_mm,
                    pts[1][2] - section_z_mm,
                    pts[2][2] - section_z_mm,
                ];
                // Offset vertices sitting exactly on the slice plane consistently to +eps
                let ds = [
                    if d[0].abs() < 1e-7 { 1e-7 } else { d[0] },
                    if d[1].abs() < 1e-7 { 1e-7 } else { d[1] },
                    if d[2].abs() < 1e-7 { 1e-7 } else { d[2] },
                ];
                let mut hits: Vec<[f64; 2]> = Vec::with_capacity(2);
                for &(i, j) in &[(0usize, 1usize), (1, 2), (2, 0)] {
                    if (ds[i] > 0.0) != (ds[j] > 0.0) {
                        let t = ds[i] / (ds[i] - ds[j]);
                        let x = pts[i][0] + t * (pts[j][0] - pts[i][0]);
                        let y = pts[i][1] + t * (pts[j][1] - pts[i][1]);
                        hits.push([x, y]);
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

        let mut min_x = solid.bbox_min[0];
        let mut max_x = solid.bbox_max[0];
        let mut min_y = solid.bbox_min[1];
        let mut max_y = solid.bbox_max[1];
        if !raw_segments.is_empty() {
            min_x = f64::INFINITY;
            max_x = f64::NEG_INFINITY;
            min_y = f64::INFINITY;
            max_y = f64::NEG_INFINITY;
            for &(a, b) in &raw_segments {
                min_x = min_x.min(a[0]).min(b[0]);
                max_x = max_x.max(a[0]).max(b[0]);
                min_y = min_y.min(a[1]).min(b[1]);
                max_y = max_y.max(a[1]).max(b[1]);
            }
        }

        let dx = (max_x - min_x).max(1.0);
        let dy = (max_y - min_y).max(1.0);
        let scale = (480.0 / dx).min(300.0 / dy);
        let ox = 60.0 + (480.0 - dx * scale) * 0.5;
        let oy = 60.0 + (300.0 - dy * scale) * 0.5;
        let to_svg = |p: [f64; 2]| -> (f64, f64) { (ox + (p[0] - min_x) * scale, oy + (max_y - p[1]) * scale) };

        // Chain unordered 2D intersection segments into closed contours for even-odd hatching.
        let tol_sq = 1e-4;
        let mut used = vec![false; raw_segments.len()];
        let mut loops: Vec<Vec<[f64; 2]>> = Vec::new();
        let mut open_segs: Vec<([f64; 2], [f64; 2])> = Vec::new();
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
                    open_segs.push((w[0], w[1]));
                }
            }
        }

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
            r##"<text x="20" y="28" fill="#e2e8f0" font-size="14" font-family="monospace">SECTION A-A (Z = {:.2} mm) [{} loops]</text>"##,
            section_z_mm,
            loops.len()
        )
        .unwrap();

        if !loops.is_empty() {
            let mut d_attr = String::new();
            for lp in &loops {
                for (k, &pt) in lp.iter().enumerate() {
                    let (sx, sy) = to_svg(pt);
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
        for (a, b) in open_segs {
            let (x1, y1) = to_svg(a);
            let (x2, y2) = to_svg(b);
            writeln!(
                svg,
                r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="#f8fafc" stroke-width="1.8"/>"##,
                x1, y1, x2, y2
            )
            .unwrap();
        }
        writeln!(svg, "</svg>").unwrap();
        svg
    }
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
}
