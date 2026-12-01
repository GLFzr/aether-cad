//! Real planar cross-sections of the active B-Rep solid.
//!
//! The kernel does not expose a mesh/plane slicer, so this module intersects the assembled
//! `BRepSolid` triangle soup with the plane `Z = z_mm`, stitches the resulting segments into
//! closed contours and derives the section properties (net area, perimeter, bounding box) and a
//! hatched SVG of the *actual* cut geometry. Nothing here is canned: a plane that misses the
//! solid returns an error instead of a synthetic answer.

use aether_kernel::brep::BRepSolid;
use std::collections::HashMap;

/// Quantisation tolerance (mm) used when merging segment end points emitted by neighbouring
/// triangles. Two end points closer than this are treated as the same contour vertex.
const MERGE_TOL_MM: f64 = 1.0e-6;

/// Result of slicing a solid at a constant Z plane.
#[derive(Debug, Clone)]
pub struct SectionCut {
    /// Section plane height in mm.
    pub z_mm: f64,
    /// Closed contours in the XY plane (mm), each one a list of `[x, y]` vertices.
    pub contours: Vec<Vec<[f64; 2]>>,
    /// Open polylines (clipped boundaries). Normally zero for watertight solids.
    pub open_polylines: usize,
    /// Net enclosed area (outer contours minus inner contours), mm².
    pub area_mm2: f64,
    /// Total cut-boundary length, mm.
    pub perimeter_mm: f64,
    /// XY bounding box of the section, mm.
    pub bbox_min_mm: [f64; 2],
    pub bbox_max_mm: [f64; 2],
    /// Number of triangle/plane intersection segments found.
    pub segments: usize,
    /// Triangles lying exactly in the section plane (excluded from the contour).
    pub coplanar_triangles: usize,
    /// SVG drawing of the real section contours.
    pub svg: String,
}

/// Slice `solid` at the plane `Z = z_mm`.
///
/// Returns `Err` when the plane does not intersect the solid (or only touches coplanar faces),
/// which callers must surface as an explicit unsupported result rather than a fake cut.
pub fn slice_solid_at_z(solid: &BRepSolid, z_mm: f64) -> Result<SectionCut, String> {
    if !z_mm.is_finite() {
        return Err("section_z_mm must be a finite number".to_string());
    }
    let mut segments: Vec<([f64; 2], [f64; 2])> = Vec::new();
    let mut coplanar_triangles = 0usize;

    for face in &solid.faces {
        for tri in &face.triangles {
            if tri.iter().any(|&idx| idx >= solid.vertices.len()) {
                continue;
            }
            let pts = [
                solid.vertices[tri[0]],
                solid.vertices[tri[1]],
                solid.vertices[tri[2]],
            ];
            if let Some(seg) = slice_triangle(&pts, z_mm) {
                match seg {
                    TriangleSlice::Segment(a, b) => segments.push((a, b)),
                    TriangleSlice::Coplanar => coplanar_triangles += 1,
                    TriangleSlice::None => {}
                }
            }
        }
    }

    if segments.is_empty() {
        return Err(format!(
            "section plane Z = {:.4} mm does not intersect the solid (solid Z range [{:.4}, {:.4}] mm)",
            z_mm, solid.bbox_min[2], solid.bbox_max[2]
        ));
    }

    let (contours, open_polylines, polylines) = stitch_contours(&segments);
    let perimeter_mm: f64 = segments
        .iter()
        .map(|(a, b)| {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            (dx * dx + dy * dy).sqrt()
        })
        .sum();

    // Net area from loop nesting (even depth = material, odd depth = hole), independent of the
    // arbitrary winding direction produced by stitching triangle segments.
    let ring_areas: Vec<f64> = contours
        .iter()
        .map(|ring| signed_ring_area(ring).abs())
        .collect();
    let mut net_area = 0.0;
    for (i, area) in ring_areas.iter().enumerate() {
        if *area <= 1e-12 || contours[i].len() < 3 {
            continue;
        }
        let probe = contours[i][0];
        let mut depth = 0usize;
        for (j, other) in contours.iter().enumerate() {
            if i == j || ring_areas[j] <= *area + 1e-9 || other.len() < 3 {
                continue;
            }
            if point_in_ring(probe, other) {
                depth += 1;
            }
        }
        if depth.is_multiple_of(2) {
            net_area += *area;
        } else {
            net_area -= *area;
        }
    }
    let area_mm2 = net_area.abs();

    let mut bmin = [f64::INFINITY; 2];
    let mut bmax = [f64::NEG_INFINITY; 2];
    let mut consider = |p: [f64; 2]| {
        bmin[0] = bmin[0].min(p[0]);
        bmin[1] = bmin[1].min(p[1]);
        bmax[0] = bmax[0].max(p[0]);
        bmax[1] = bmax[1].max(p[1]);
    };
    for c in &contours {
        for p in c {
            consider(*p);
        }
    }
    for pl in &polylines {
        for p in pl {
            consider(*p);
        }
    }
    if !bmin[0].is_finite() {
        bmin = [0.0, 0.0];
        bmax = [0.0, 0.0];
    }

    let svg = render_section_svg(
        z_mm,
        &contours,
        &polylines,
        area_mm2,
        perimeter_mm,
        bmin,
        bmax,
    );

    Ok(SectionCut {
        z_mm,
        contours,
        open_polylines,
        area_mm2,
        perimeter_mm,
        bbox_min_mm: bmin,
        bbox_max_mm: bmax,
        segments: segments.len(),
        coplanar_triangles,
        svg,
    })
}

enum TriangleSlice {
    Segment([f64; 2], [f64; 2]),
    Coplanar,
    None,
}

/// Intersect one triangle with the plane `z = z_mm`.
fn slice_triangle(pts: &[[f64; 3]; 3], z_mm: f64) -> Option<TriangleSlice> {
    let d = [
        pts[0][2] - z_mm,
        pts[1][2] - z_mm,
        pts[2][2] - z_mm,
    ];
    let scale = (pts[0][2].abs() + pts[1][2].abs() + pts[2][2].abs() + z_mm.abs()).max(1.0);
    let eps = 1.0e-9 * scale;

    let on_plane = d.iter().map(|v| v.abs() <= eps).collect::<Vec<_>>();
    if on_plane.iter().all(|&b| b) {
        return Some(TriangleSlice::Coplanar);
    }

    let mut hits: Vec<[f64; 2]> = Vec::with_capacity(3);
    let push_unique = |hits: &mut Vec<[f64; 2]>, p: [f64; 2]| {
        if !hits
            .iter()
            .any(|q| (q[0] - p[0]).abs() <= MERGE_TOL_MM && (q[1] - p[1]).abs() <= MERGE_TOL_MM)
        {
            hits.push(p);
        }
    };

    for i in 0..3 {
        let j = (i + 1) % 3;
        if on_plane[i] {
            push_unique(&mut hits, [pts[i][0], pts[i][1]]);
            continue;
        }
        if on_plane[j] || d[i] * d[j] > 0.0 {
            continue;
        }
        let t = d[i] / (d[i] - d[j]);
        let x = pts[i][0] + (pts[j][0] - pts[i][0]) * t;
        let y = pts[i][1] + (pts[j][1] - pts[i][1]) * t;
        push_unique(&mut hits, [x, y]);
    }

    match hits.len() {
        0 | 1 => Some(TriangleSlice::None),
        _ => Some(TriangleSlice::Segment(hits[0], hits[1])),
    }
}

type PointKey = (i64, i64);

fn quantize(p: [f64; 2]) -> PointKey {
    let inv = 1.0 / MERGE_TOL_MM;
    ((p[0] * inv).round() as i64, (p[1] * inv).round() as i64)
}

/// Chain unordered segments into closed loops (and report any open chains).
fn stitch_contours(
    segments: &[([f64; 2], [f64; 2])],
) -> (Vec<Vec<[f64; 2]>>, usize, Vec<Vec<[f64; 2]>>) {
    let mut adjacency: HashMap<PointKey, Vec<usize>> = HashMap::new();
    for (idx, (a, b)) in segments.iter().enumerate() {
        let ka = quantize(*a);
        let kb = quantize(*b);
        if ka == kb {
            continue;
        }
        adjacency.entry(ka).or_default().push(idx);
        adjacency.entry(kb).or_default().push(idx);
    }

    let mut used = vec![false; segments.len()];
    let mut contours: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut polylines: Vec<Vec<[f64; 2]>> = Vec::new();

    for start_idx in 0..segments.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let (a0, b0) = segments[start_idx];
        let start_key = quantize(a0);
        let mut chain: Vec<[f64; 2]> = vec![a0, b0];
        let mut current_key = quantize(b0);
        let mut closed = false;

        loop {
            if current_key == start_key {
                closed = true;
                break;
            }
            let Some(candidates) = adjacency.get(&current_key) else {
                break;
            };
            let mut next: Option<usize> = None;
            for &cand in candidates {
                if !used[cand] {
                    next = Some(cand);
                    break;
                }
            }
            let Some(next_idx) = next else {
                break;
            };
            used[next_idx] = true;
            let (na, nb) = segments[next_idx];
            let (from, to) = if quantize(na) == current_key {
                (na, nb)
            } else {
                (nb, na)
            };
            chain.push(to);
            current_key = quantize(to);
            let _ = from;
        }

        // Drop duplicated closing vertex (first == last) and collinear noise.
        if closed && chain.len() > 1 {
            chain.pop();
        }
        let simplified = simplify_ring(&chain);
        if closed {
            if simplified.len() >= 3 {
                contours.push(simplified);
            }
        } else if simplified.len() >= 2 {
            polylines.push(simplified);
        }
    }

    (contours, polylines.len(), polylines)
}

/// Remove consecutive duplicate points (keeps corners, tolerant to `MERGE_TOL_MM`).
fn simplify_ring(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(points.len());
    for p in points {
        match out.last() {
            Some(last)
                if (last[0] - p[0]).abs() <= MERGE_TOL_MM
                    && (last[1] - p[1]).abs() <= MERGE_TOL_MM => {}
            _ => out.push(*p),
        }
    }
    if out.len() > 1 {
        let first = out[0];
        let last = out[out.len() - 1];
        if (first[0] - last[0]).abs() <= MERGE_TOL_MM && (first[1] - last[1]).abs() <= MERGE_TOL_MM {
            out.pop();
        }
    }
    out
}

/// Signed area of a closed ring in the XY plane (shoelace).
fn signed_ring_area(ring: &[[f64; 2]]) -> f64 {
    if ring.len() < 3 {
        return 0.0;
    }
    let mut acc = 0.0;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        acc += a[0] * b[1] - b[0] * a[1];
    }
    acc * 0.5
}

/// Even-odd point-in-polygon test in the XY plane (ray casting along +X).
fn point_in_ring(point: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let pi = ring[i];
        let pj = ring[j];
        let crosses = (pi[1] > point[1]) != (pj[1] > point[1]);
        if crosses {
            let x_at = (pj[0] - pi[0]) * (point[1] - pi[1]) / (pj[1] - pi[1]) + pi[0];
            if point[0] < x_at {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

#[allow(clippy::too_many_arguments)]
fn render_section_svg(
    z_mm: f64,
    contours: &[Vec<[f64; 2]>],
    polylines: &[Vec<[f64; 2]>],
    area_mm2: f64,
    perimeter_mm: f64,
    bmin: [f64; 2],
    bmax: [f64; 2],
) -> String {
    let width = (bmax[0] - bmin[0]).max(1.0);
    let height = (bmax[1] - bmin[1]).max(1.0);
    let margin = 0.08 * width.max(height).max(1.0);
    let view_w = width + 2.0 * margin;
    let view_h = height + 2.0 * margin;
    let mut svg = String::with_capacity(4096);
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.4} {:.4} {:.4} {:.4}" width="720" height="540" style="background:#0f172a">"##,
        bmin[0] - margin,
        bmin[1] - margin,
        view_w,
        view_h
    ));
    svg.push_str(
        r##"<defs><pattern id="hatch" width="6" height="6" patternTransform="rotate(45)" patternUnits="userSpaceOnUse"><line x1="0" y1="0" x2="0" y2="6" stroke="#38bdf8" stroke-width="1"/></pattern></defs>"##,
    );
    svg.push_str(&format!(
        r##"<text x="{:.4}" y="{:.4}" fill="#e2e8f0" font-size="{:.4}" font-family="monospace">SECTION @ Z = {:.3} mm | area = {:.2} mm2 | perimeter = {:.2} mm</text>"##,
        bmin[0] - margin,
        bmax[1] + margin,
        (view_h * 0.035).max(1.0),
        z_mm,
        area_mm2,
        perimeter_mm
    ));
    for contour in contours {
        if contour.len() < 3 {
            continue;
        }
        let mut path = String::new();
        for (i, p) in contour.iter().enumerate() {
            if i == 0 {
                path.push_str(&format!("M {:.5} {:.5} ", p[0], p[1]));
            } else {
                path.push_str(&format!("L {:.5} {:.5} ", p[0], p[1]));
            }
        }
        path.push('Z');
        svg.push_str(&format!(
            r##"<path d="{}" fill="url(#hatch)" fill-opacity="0.85" fill-rule="evenodd" stroke="#f8fafc" stroke-width="{:.5}"/>"##,
            path.trim(),
            (width.max(height) * 0.004).max(0.05)
        ));
    }
    for polyline in polylines {
        if polyline.len() < 2 {
            continue;
        }
        let mut path = String::new();
        for (i, p) in polyline.iter().enumerate() {
            if i == 0 {
                path.push_str(&format!("M {:.5} {:.5} ", p[0], p[1]));
            } else {
                path.push_str(&format!("L {:.5} {:.5} ", p[0], p[1]));
            }
        }
        svg.push_str(&format!(
            r##"<path d="{}" fill="none" stroke="#f97316" stroke-width="{:.5}"/>"##,
            path.trim(),
            (width.max(height) * 0.004).max(0.05)
        ));
    }
    svg.push_str("</svg>");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::make_box_brep;
    use aether_kernel::tessellator::HybridGeometryKernel;
    use aether_contracts::GeometryKernelTrait;

    #[test]
    fn box_mid_section_is_exact() {
        let solid = make_box_brep(100.0, 80.0, 50.0, "box");
        let cut = slice_solid_at_z(&solid, 25.0).expect("box mid-section must intersect");
        assert!((cut.area_mm2 - 8000.0).abs() < 1e-6, "area = {}", cut.area_mm2);
        assert!((cut.perimeter_mm - 360.0).abs() < 1e-6, "perim = {}", cut.perimeter_mm);
        assert_eq!(cut.contours.len(), 1);
        assert_eq!(cut.open_polylines, 0);
        assert!(cut.svg.contains("<path"));
        assert!((cut.bbox_min_mm[0] - 0.0).abs() < 1e-9);
        assert!((cut.bbox_max_mm[0] - 100.0).abs() < 1e-9);
    }

    #[test]
    fn box_with_bore_section_has_hole() {
        let kernel = HybridGeometryKernel::new();
        let base = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
        let bore = kernel
            .create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore")
            .unwrap();
        let handle = kernel
            .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "bore")
            .unwrap();
        let solid = kernel.get_solid(handle).unwrap();
        let cut = slice_solid_at_z(&solid.solid, 25.0).unwrap();
        assert_eq!(cut.contours.len(), 2, "outer boundary + bore");
        let expected = 8000.0 - std::f64::consts::PI * 12.0 * 12.0;
        let err = (cut.area_mm2 - expected).abs() / expected;
        assert!(err < 0.02, "area = {} vs {}", cut.area_mm2, expected);
        assert!(cut.perimeter_mm > 360.0);
    }

    #[test]
    fn plane_missing_solid_errors_instead_of_faking() {
        let solid = make_box_brep(10.0, 10.0, 10.0, "tiny");
        let err = slice_solid_at_z(&solid, 500.0).unwrap_err();
        assert!(err.contains("does not intersect"), "err = {}", err);
    }
}
