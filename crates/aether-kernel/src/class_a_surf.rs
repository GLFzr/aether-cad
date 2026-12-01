use aether_contracts::ConstructiveOpKind;
use aether_math::nurbs_math::{
    chord_length_params, enforce_g3_surface_continuity, global_bspline_curve_interp_with_params,
    global_bspline_surface_interp, global_bspline_surface_interp_with_u_params,
    gordon_surface_from_network, project_point_to_nurbs_uv, unique_knots_and_mults, NurbsSurface3D,
};
use nalgebra::{Point3, Vector3};
use std::collections::{BTreeMap, HashMap};

use crate::brep::{
    boolean_brep_fast, build_brep_solid_from_polys, make_box_brep, AnalyticalSurface, BRepSolid,
    CsgPoly,
};
use crate::exact_brep::{
    ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, TopoAdvancedFace, TopoEdge, TopoLoop,
    TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use crate::exact_features::{loft_sections_brep, translate_brep_solid};

/// Result of splitting a Class-A master body shell along an automotive shutline plane `(origin, normal)`
/// with a physical manufacturing panel clearance `gap_mm` (typically 2.0–3.5 mm).
pub struct ShutlineSplitResult {
    pub negative_side: BRepSolid,
    pub positive_side: BRepSolid,
}

/// Parametric GSD boundary trim predicate evaluated in 3D at S(u, v); points with `eval(pt) >= 0` are kept.
#[derive(Debug, Clone)]
pub enum GsdTrimPredicate {
    HalfSpace {
        origin: Point3<f64>,
        normal: Vector3<f64>,
    },
    Cylinder {
        origin: Point3<f64>,
        axis: Vector3<f64>,
        radius: f64,
        keep_outside: bool,
    },
    BoxCutout {
        min: Point3<f64>,
        max: Point3<f64>,
    },
}

impl GsdTrimPredicate {
    pub fn eval(&self, pt: Point3<f64>) -> f64 {
        match self {
            Self::HalfSpace { origin, normal } => (pt - *origin).dot(normal),
            Self::Cylinder {
                origin,
                axis,
                radius,
                keep_outside,
            } => {
                let ax = axis.normalize();
                let d = pt - *origin;
                let perp = d - ax * d.dot(&ax);
                let dist = perp.norm() - *radius;
                if *keep_outside {
                    dist
                } else {
                    -dist
                }
            }
            Self::BoxCutout { min, max } => {
                // Negative inside box, positive outside box
                let dx = (pt.x - min.x).min(max.x - pt.x);
                let dy = (pt.y - min.y).min(max.y - pt.y);
                let dz = (pt.z - min.z).min(max.z - pt.z);
                let inside_margin = dx.min(dy).min(dz);
                -inside_margin
            }
        }
    }

    pub fn mirrored_y(&self) -> Self {
        let my = |p: Point3<f64>| Point3::new(p.x, -p.y, p.z);
        match self {
            Self::HalfSpace { origin, normal } => Self::HalfSpace {
                origin: my(*origin),
                normal: Vector3::new(normal.x, -normal.y, normal.z),
            },
            Self::Cylinder {
                origin,
                axis,
                radius,
                keep_outside,
            } => Self::Cylinder {
                origin: my(*origin),
                axis: Vector3::new(axis.x, -axis.y, axis.z),
                radius: *radius,
                keep_outside: *keep_outside,
            },
            Self::BoxCutout { min, max } => Self::BoxCutout {
                min: Point3::new(min.x, -max.y, min.z),
                max: Point3::new(max.x, -min.y, max.z),
            },
        }
    }
}

/// CATIA GSD-style open parametric surface sheet supporting wireframe Gordon interpolation,
/// analytical UV boundary trimming (planes, wheel arches, cutouts), symmetry mirroring,
/// and exact trimmed NURBS `ThickSurface` solidification.
#[derive(Debug, Clone)]
pub struct GsdSurfaceSheet {
    pub name: String,
    pub surface: NurbsSurface3D,
    pub trims: Vec<GsdTrimPredicate>,
}

impl GsdSurfaceSheet {
    pub fn from_nurbs(name: &str, surface: NurbsSurface3D) -> Self {
        Self {
            name: name.to_string(),
            surface,
            trims: Vec::new(),
        }
    }

    pub fn from_loft_sections(
        name: &str,
        sections: &[Vec<[f64; 3]>],
        u_deg: usize,
        v_deg: usize,
    ) -> Result<Self, String> {
        let grid: Vec<Vec<Point3<f64>>> = sections
            .iter()
            .map(|r| r.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect())
            .collect();
        let surface = global_bspline_surface_interp(&grid, u_deg, v_deg)?;
        Ok(Self::from_nurbs(name, surface))
    }

    pub fn from_gordon_network(
        name: &str,
        u_sections: &[Vec<[f64; 3]>],
        v_guides: &[Vec<[f64; 3]>],
        u_deg: usize,
        v_deg: usize,
    ) -> Result<Self, String> {
        let u_pts: Vec<Vec<Point3<f64>>> = u_sections
            .iter()
            .map(|r| r.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect())
            .collect();
        let v_pts: Vec<Vec<Point3<f64>>> = v_guides
            .iter()
            .map(|r| r.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect())
            .collect();
        let surface = gordon_surface_from_network(&u_pts, &v_pts, u_deg, v_deg)?;
        Ok(Self::from_nurbs(name, surface))
    }

    pub fn trim_half_space(mut self, origin: [f64; 3], normal: [f64; 3]) -> Self {
        let n = Vector3::from(normal);
        let n_unit = n.try_normalize(1e-12).unwrap_or(Vector3::x());
        self.trims.push(GsdTrimPredicate::HalfSpace {
            origin: Point3::from(origin),
            normal: n_unit,
        });
        self
    }

    pub fn trim_wheel_arch_cylinder(
        mut self,
        center: [f64; 3],
        axis: [f64; 3],
        radius_mm: f64,
        keep_outside: bool,
    ) -> Self {
        self.trims.push(GsdTrimPredicate::Cylinder {
            origin: Point3::from(center),
            axis: Vector3::from(axis),
            radius: radius_mm,
            keep_outside,
        });
        self
    }

    pub fn trim_box_cutout(mut self, min: [f64; 3], max: [f64; 3]) -> Self {
        self.trims.push(GsdTrimPredicate::BoxCutout {
            min: Point3::from(min),
            max: Point3::from(max),
        });
        self
    }

    pub fn mirror_y(&self, new_name: &str) -> Self {
        // Mirror y -> -y and reverse column order along V so dS/du x dS/dv stays outward
        let mut cps: Vec<Vec<Point3<f64>>> = self
            .surface
            .control_points
            .iter()
            .map(|row| {
                let mut mrow: Vec<Point3<f64>> = row
                    .iter()
                    .map(|p| Point3::new(p.x, -p.y, p.z))
                    .collect();
                mrow.reverse();
                mrow
            })
            .collect();
        let mut wts = self.surface.weights.clone();
        for r in &mut wts {
            r.reverse();
        }
        // Reversed V knots: 1 - v_k reversed
        let v_knots: Vec<f64> = self
            .surface
            .v_knots
            .iter()
            .rev()
            .map(|&k| 1.0 - k)
            .collect();
        let mut surf = self.surface.clone();
        surf.control_points = std::mem::take(&mut cps);
        surf.weights = wts;
        surf.v_knots = v_knots;
        Self {
            name: new_name.to_string(),
            surface: surf,
            trims: self.trims.iter().map(|t| t.mirrored_y()).collect(),
        }
    }

    /// Split an open GSD surface along a planar shutline `(origin, normal)` with physical clearance `gap_mm`
    /// without leaving NURBS space (zero triangle BSP degradation).
    pub fn split_by_plane_gap(
        &self,
        origin: [f64; 3],
        normal: [f64; 3],
        gap_mm: f64,
        neg_name: &str,
        pos_name: &str,
    ) -> (Self, Self) {
        let n = Vector3::from(normal).try_normalize(1e-12).unwrap_or(Vector3::x());
        let o = Vector3::from(origin);
        let hg = gap_mm.max(0.0) * 0.5;
        let mut neg = self.clone();
        neg.name = neg_name.to_string();
        neg.trims.push(GsdTrimPredicate::HalfSpace {
            origin: Point3::from(o - n * hg),
            normal: -n,
        });
        let mut pos = self.clone();
        pos.name = pos_name.to_string();
        pos.trims.push(GsdTrimPredicate::HalfSpace {
            origin: Point3::from(o + n * hg),
            normal: n,
        });
        (neg, pos)
    }

    pub fn eval_field(&self, u: f64, v: f64) -> f64 {
        if self.trims.is_empty() {
            return 1.0;
        }
        let pt = self.surface.evaluate_differential(u, v).point;
        let mut m = f64::INFINITY;
        for tr in &self.trims {
            m = m.min(tr.eval(pt));
        }
        m
    }
}

/// Evaluate & loft a multi-section Class-A guide-curve body skin into a closed watertight `BRepSolid`.
/// Uses genuine Gordon bi-directional interpolation along UV sections and guide rails when possible.
pub fn loft_with_guide_curves(
    sections: &[Vec<[f64; 3]>],
    guide_rails: &[Vec<[f64; 3]>],
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if sections.len() < 2 {
        return Err("Guide loft requires at least 2 cross-sections".into());
    }
    if guide_rails.is_empty() {
        return loft_sections_brep(sections, feature_tag);
    }
    let n_pts = sections[0].len().max(12);
    let u_pts: Vec<Vec<Point3<f64>>> = sections
        .iter()
        .map(|s| s.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect())
        .collect();
    let v_pts: Vec<Vec<Point3<f64>>> = guide_rails
        .iter()
        .map(|s| s.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect())
        .collect();
    if let Ok(gordon_surf) = gordon_surface_from_network(&u_pts, &v_pts, 3, 3) {
        // Resample refined sections from interpolated Gordon surface + verify closure
        let _ = n_pts;
        let m_out = (sections.len() * 2).clamp(6, 16);
        let n_out = sections[0].len().max(10);
        let mut refined = Vec::with_capacity(m_out);
        for i in 0..m_out {
            let u = i as f64 / (m_out - 1) as f64;
            let mut ring = Vec::with_capacity(n_out);
            for j in 0..n_out {
                let v = j as f64 / (n_out - 1) as f64;
                let pt = gordon_surf.evaluate_differential(u, v).point;
                ring.push([pt.x, pt.y, pt.z]);
            }
            // If closed ring originally, keep ring closed geometry
            refined.push(ring);
        }
        if let Ok(solid) = loft_sections_brep(&refined, feature_tag) {
            return Ok(solid);
        }
    }

    let mut refined_sections: Vec<Vec<[f64; 3]>> = Vec::new();
    for s_idx in 0..(sections.len() - 1) {
        let a = &sections[s_idx];
        let b = &sections[s_idx + 1];
        let sub_steps = 3usize;
        for step in 0..sub_steps {
            let t = step as f64 / sub_steps as f64;
            let mut ring = Vec::with_capacity(n_pts);
            for k in 0..n_pts {
                let ia = (k * a.len()) / n_pts;
                let ib = (k * b.len()) / n_pts;
                let pa = Vector3::from(a[ia]);
                let pb = Vector3::from(b[ib]);
                let mut p = pa * (1.0 - t) + pb * t;
                if let Some(rail) = guide_rails.first() {
                    if rail.len() >= 2 && (p.z - pa.z.max(pb.z)).abs() < 80.0 {
                        let gx = (s_idx as f64 + t) / (sections.len() - 1) as f64;
                        let r_pos = eval_polyline_at(rail, gx);
                        p.z = p.z * 0.75 + r_pos.z * 0.25;
                    }
                }
                ring.push([p.x, p.y, p.z]);
            }
            refined_sections.push(ring);
        }
    }
    refined_sections.push(sections.last().unwrap().clone());
    loft_sections_brep(&refined_sections, feature_tag)
}

fn eval_polyline_at(pts: &[[f64; 3]], t: f64) -> Vector3<f64> {
    let clamped = t.clamp(0.0, 1.0);
    let segs = pts.len().saturating_sub(1);
    if segs == 0 {
        return Vector3::from(pts[0]);
    }
    let scaled = clamped * segs as f64;
    let idx = (scaled.floor() as usize).min(segs - 1);
    let frac = scaled - idx as f64;
    Vector3::from(pts[idx]) * (1.0 - frac) + Vector3::from(pts[idx + 1]) * frac
}

// =========================================================================
// UV BOUNDARY EXTRACTION (MARCHING CELLS + CLIP) & EXACT NURBS THICKSURFACE
// =========================================================================

fn uv_signed_area(pts: &[[f64; 2]]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..n {
        let p0 = pts[i];
        let p1 = pts[(i + 1) % n];
        a += p0[0] * p1[1] - p1[0] * p0[1];
    }
    0.5 * a
}

fn bisect_uv_zero(
    sheet: &GsdSurfaceSheet,
    p_in: [f64; 2],
    v_in: f64,
    p_out: [f64; 2],
    v_out: f64,
) -> [f64; 2] {
    let mut a = p_in;
    let mut b = p_out;
    let mut fa = v_in;
    let mut fb = v_out;
    for _ in 0..14 {
        let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        let fm = sheet.eval_field(mid[0], mid[1]);
        if fm.abs() < 1e-6 {
            return mid;
        }
        if (fa >= 0.0 && fm >= 0.0) || (fa < 0.0 && fm < 0.0) {
            a = mid;
            fa = fm;
        } else {
            b = mid;
            fb = fm;
        }
    }
    let denom = (fa - fb).abs();
    if denom > 1e-12 {
        let t = (fa / (fa - fb)).clamp(0.0, 1.0);
        [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
    } else {
        [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
    }
}

fn clip_convex_cell_halfspace(
    poly: &[([f64; 2], f64, bool)], // (uv, scalar_val, is_domain_border_from_prev)
    sheet: &GsdSurfaceSheet,
) -> Vec<([f64; 2], bool)> {
    // Sutherland-Hodgman style clip on scalar signs along convex cell corners (approximate local linear level set)
    let n = poly.len();
    let mut out: Vec<([f64; 2], bool)> = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        let (pi, fi, _) = poly[i];
        let (pj, fj, border_ij) = poly[j];
        let in_i = fi >= 0.0;
        let in_j = fj >= 0.0;
        if in_i && in_j {
            out.push((pj, border_ij));
        } else if in_i && !in_j {
            let cut = bisect_uv_zero(sheet, pi, fi, pj, fj);
            out.push((cut, border_ij));
        } else if !in_i && in_j {
            let cut = bisect_uv_zero(sheet, pj, fj, pi, fi);
            out.push((cut, false));
            out.push((pj, border_ij));
        }
    }
    out
}

fn simplify_uv_loop(pts: &[[f64; 2]], tol_uv: f64) -> Vec<[f64; 2]> {
    if pts.len() <= 4 {
        return pts.to_vec();
    }
    let mut res = Vec::with_capacity(pts.len());
    let n = pts.len();
    for i in 0..n {
        let prev = res.last().copied().unwrap_or_else(|| pts[(i + n - 1) % n]);
        let cur = pts[i];
        let next = pts[(i + 1) % n];
        let d_prev = ((cur[0] - prev[0]).powi(2) + (cur[1] - prev[1]).powi(2)).sqrt();
        if d_prev < 1e-6 {
            continue;
        }
        let ab = [next[0] - prev[0], next[1] - prev[1]];
        let len_ab = (ab[0] * ab[0] + ab[1] * ab[1]).sqrt();
        if len_ab > 1e-9 {
            let area2 = ((cur[0] - prev[0]) * ab[1] - (cur[1] - prev[1]) * ab[0]).abs();
            let dist = area2 / len_ab;
            // Always preserve unit-square corners cleanly
            let is_box_corner = (cur[0] < 1e-5 || cur[0] > 1.0 - 1e-5)
                && (cur[1] < 1e-5 || cur[1] > 1.0 - 1e-5);
            if !is_box_corner && dist < tol_uv {
                continue;
            }
        }
        res.push(cur);
    }
    if res.len() >= 3 {
        res
    } else {
        pts.to_vec()
    }
}

fn extract_uv_trim_loops(
    sheet: &GsdSurfaceSheet,
    grid_n: usize,
) -> Result<(Vec<[f64; 2]>, Vec<Vec<[f64; 2]>>), String> {
    if sheet.trims.is_empty() {
        return Ok((
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            vec![],
        ));
    }

    type SegCountKey = ((i64, i64), (i64, i64));
    type SegCountVal = ([f64; 2], [f64; 2], isize);

    let gn = grid_n.clamp(24, 64);
    let mut vals = vec![vec![0.0f64; gn + 1]; gn + 1];
    for (i, row) in vals.iter_mut().enumerate() {
        let u = i as f64 / gn as f64;
        for (j, cell) in row.iter_mut().enumerate() {
            let v = j as f64 / gn as f64;
            *cell = sheet.eval_field(u, v);
        }
    }

    let qkey = |p: [f64; 2]| -> (i64, i64) {
        (
            (p[0].clamp(0.0, 1.0) * 1_000_000.0).round() as i64,
            (p[1].clamp(0.0, 1.0) * 1_000_000.0).round() as i64,
        )
    };

    // Accumulate directed boundary segments keeping f >= 0 on the LEFT.
    // Internal grid cell edges cancel automatically when both adjacent cells keep that edge!
    let mut seg_counts: HashMap<SegCountKey, SegCountVal> = HashMap::new();

    for i in 0..gn {
        let u0 = i as f64 / gn as f64;
        let u1 = (i + 1) as f64 / gn as f64;
        for j in 0..gn {
            let v0 = j as f64 / gn as f64;
            let v1 = (j + 1) as f64 / gn as f64;

            let f00 = vals[i][j];
            let f10 = vals[i + 1][j];
            let f11 = vals[i + 1][j + 1];
            let f01 = vals[i][j + 1];
            if f00 < 0.0 && f10 < 0.0 && f11 < 0.0 && f01 < 0.0 {
                continue;
            }

            let clipped: Vec<[f64; 2]> = if f00 >= 0.0 && f10 >= 0.0 && f11 >= 0.0 && f01 >= 0.0 {
                vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]]
            } else {
                let cell = vec![
                    ([u0, v0], f00, i == 0),
                    ([u1, v0], f10, j == 0),
                    ([u1, v1], f11, i + 1 == gn),
                    ([u0, v1], f01, j + 1 == gn),
                ];
                clip_convex_cell_halfspace(&cell, sheet)
                    .into_iter()
                    .map(|(uv, _)| uv)
                    .collect()
            };

            let clen = clipped.len();
            if clen < 3 {
                continue;
            }
            for k in 0..clen {
                let pa = clipped[k];
                let pb = clipped[(k + 1) % clen];
                let ka = qkey(pa);
                let kb = qkey(pb);
                if ka == kb {
                    continue;
                }
                if let Some(entry) = seg_counts.get_mut(&(kb, ka)) {
                    entry.2 -= 1;
                    if entry.2 == 0 {
                        seg_counts.remove(&(kb, ka));
                    }
                } else {
                    let e = seg_counts.entry((ka, kb)).or_insert((pa, pb, 0));
                    e.2 += 1;
                }
            }
        }
    }

    // Build adjacency to chain directed boundary edges into closed loops
    let mut adj: HashMap<(i64, i64), Vec<(i64, i64)>> = HashMap::new();
    let mut pt_map: HashMap<(i64, i64), [f64; 2]> = HashMap::new();
    let mut remaining_edges: HashMap<((i64, i64), (i64, i64)), isize> = HashMap::new();
    for (&(ka, kb), &(pa, pb, cnt)) in &seg_counts {
        if cnt > 0 {
            pt_map.insert(ka, pa);
            pt_map.insert(kb, pb);
            adj.entry(ka).or_default().push(kb);
            remaining_edges.insert((ka, kb), cnt);
        } else if cnt < 0 {
            pt_map.insert(ka, pa);
            pt_map.insert(kb, pb);
            adj.entry(kb).or_default().push(ka);
            remaining_edges.insert((kb, ka), -cnt);
        }
    }

    let mut loops: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut keys: Vec<((i64, i64), (i64, i64))> = remaining_edges.keys().copied().collect();
    keys.sort();

    for &(start_a, start_b) in &keys {
        if remaining_edges.get(&(start_a, start_b)).copied().unwrap_or(0) <= 0 {
            continue;
        }
        let mut chain = vec![pt_map[&start_a]];
        *remaining_edges.get_mut(&(start_a, start_b)).unwrap() -= 1;
        let mut cur = start_b;
        let mut prev_pt = pt_map[&start_a];
        let mut steps = 0usize;
        while cur != start_a && steps < 20_000 {
            steps += 1;
            let cur_pt = pt_map[&cur];
            chain.push(cur_pt);
            let dir_prev = [cur_pt[0] - prev_pt[0], cur_pt[1] - prev_pt[1]];
            let next_opt = adj.get(&cur).and_then(|cands| {
                // Pick available outgoing edge turning most smoothly (or keeping f>=0 on left)
                let mut best: Option<(i64, i64)> = None;
                let mut best_score = f64::NEG_INFINITY;
                for &nxt in cands {
                    if remaining_edges.get(&(cur, nxt)).copied().unwrap_or(0) > 0 {
                        let np = pt_map[&nxt];
                        let d = [np[0] - cur_pt[0], np[1] - cur_pt[1]];
                        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
                        let lp = (dir_prev[0] * dir_prev[0] + dir_prev[1] * dir_prev[1])
                            .sqrt()
                            .max(1e-12);
                        let dot = (d[0] * dir_prev[0] + d[1] * dir_prev[1]) / (l * lp);
                        if dot > best_score {
                            best_score = dot;
                            best = Some(nxt);
                        }
                    }
                }
                best
            });
            if let Some(nxt) = next_opt {
                *remaining_edges.get_mut(&(cur, nxt)).unwrap() -= 1;
                prev_pt = cur_pt;
                cur = nxt;
            } else {
                break;
            }
        }
        let simp = simplify_uv_loop(&chain, 1.5e-3);
        if simp.len() >= 3 && uv_signed_area(&simp).abs() > 1e-6 {
            loops.push(simp);
        }
    }

    let mut outers: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut inners: Vec<Vec<[f64; 2]>> = Vec::new();
    for lp in loops {
        if uv_signed_area(&lp) >= 0.0 {
            outers.push(lp);
        } else {
            inners.push(lp);
        }
    }
    outers.sort_by(|a, b| {
        uv_signed_area(b)
            .partial_cmp(&uv_signed_area(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let outer = outers
        .into_iter()
        .next()
        .ok_or_else(|| format!("Trim removed entire surface '{}'", sheet.name))?;
    Ok((outer, inners))
}

fn densify_uv_open_run(pts: &[[f64; 2]], max_step: f64) -> Vec<[f64; 2]> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 4);
    for i in 0..(pts.len() - 1) {
        let a = pts[i];
        let b = pts[i + 1];
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let steps = (d / max_step).ceil().max(1.0) as usize;
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

// =========================================================================
// CONSTRAINED 2D UV TRIANGULATION (HOLES + STEINER GRID + LAWSON EDGE FLIP)
// =========================================================================

fn point_in_uv_ring(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = ring.len();
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        if ((a[1] > p[1]) != (b[1] > p[1]))
            && (p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1] + 1e-18) + a[0])
        {
            inside = !inside;
        }
    }
    inside
}

fn point_to_seg_dist2(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-18 {
        return (p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
    let qx = a[0] + t * dx;
    let qy = a[1] + t * dy;
    (p[0] - qx).powi(2) + (p[1] - qy).powi(2)
}

fn point_in_trimmed_uv(p: [f64; 2], outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>], min_margin: f64) -> bool {
    if !point_in_uv_ring(p, outer) {
        return false;
    }
    let m2 = min_margin * min_margin;
    for i in 0..outer.len() {
        if point_to_seg_dist2(p, outer[i], outer[(i + 1) % outer.len()]) < m2 {
            return false;
        }
    }
    for h in holes {
        if point_in_uv_ring(p, h) {
            return false;
        }
        for i in 0..h.len() {
            if point_to_seg_dist2(p, h[i], h[(i + 1) % h.len()]) < m2 {
                return false;
            }
        }
    }
    true
}

fn seg_cross2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn segs_strictly_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let d1 = seg_cross2d(c, d, a);
    let d2 = seg_cross2d(c, d, b);
    let d3 = seg_cross2d(a, b, c);
    let d4 = seg_cross2d(a, b, d);
    ((d1 > 1e-11 && d2 < -1e-11) || (d1 < -1e-11 && d2 > 1e-11))
        && ((d3 > 1e-11 && d4 < -1e-11) || (d3 < -1e-11 && d4 > 1e-11))
}

fn bridge_holes_into_outer(outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>]) -> Vec<(usize, [f64; 2])> {
    // Track original vertex IDs so boundary vertices match side walls verbatim!
    // Vertices: outer[0..outer.len()], then each hole consecutively.
    let mut ring: Vec<(usize, [f64; 2])> = outer
        .iter()
        .enumerate()
        .map(|(i, &p)| (i, p))
        .collect();
    let mut offset = outer.len();

    let mut hole_list: Vec<(usize, Vec<[f64; 2]>)> = Vec::with_capacity(holes.len());
    for h in holes {
        hole_list.push((offset, h.clone()));
        offset += h.len();
    }
    // Bridge rightmost holes first
    hole_list.sort_by(|a, b| {
        let max_a = a.1.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        let max_b = b.1.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
        max_b
            .partial_cmp(&max_a)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for (h_off, h) in hole_list {
        let (h_max_idx, &h_pt) = h
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[0].partial_cmp(&b.1[0]).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap();

        let mut best_outer_idx = 0usize;
        let mut best_d2 = f64::INFINITY;
        for (oi, &(_, o_pt)) in ring.iter().enumerate() {
            let d2 = (o_pt[0] - h_pt[0]).powi(2) + (o_pt[1] - h_pt[1]).powi(2);
            if d2 < 1e-16 || d2 >= best_d2 {
                continue;
            }
            let mid = [0.5 * (h_pt[0] + o_pt[0]), 0.5 * (h_pt[1] + o_pt[1])];
            if point_in_uv_ring(mid, &h) || !point_in_uv_ring(mid, outer) {
                continue;
            }
            // Check bridge visibility against both current ring edges and the hole's own edges
            let mut blocked = false;
            for ei in 0..ring.len() {
                let ej = (ei + 1) % ring.len();
                if ei == oi || ej == oi {
                    continue;
                }
                if segs_strictly_cross(h_pt, o_pt, ring[ei].1, ring[ej].1) {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                for hi in 0..h.len() {
                    let hj = (hi + 1) % h.len();
                    if hi == h_max_idx || hj == h_max_idx {
                        continue;
                    }
                    if segs_strictly_cross(h_pt, o_pt, h[hi], h[hj]) {
                        blocked = true;
                        break;
                    }
                }
            }
            if !blocked {
                best_d2 = d2;
                best_outer_idx = oi;
            }
        }

        let bridge_outer = ring[best_outer_idx];
        let mut spliced = Vec::with_capacity(ring.len() + h.len() + 2);
        spliced.extend_from_slice(&ring[..=best_outer_idx]);
        for step in 0..=h.len() {
            let idx = (h_max_idx + step) % h.len();
            spliced.push((h_off + idx, h[idx]));
        }
        spliced.push(bridge_outer);
        spliced.extend_from_slice(&ring[best_outer_idx + 1..]);
        ring = spliced;
    }
    ring
}

fn ear_clip_uv_polygon(poly: &[(usize, [f64; 2])]) -> Vec<[usize; 3]> {
    let mut rem: Vec<(usize, [f64; 2])> = poly.to_vec();
    let mut tris = Vec::new();
    let mut guard = 0usize;
    while rem.len() > 3 && guard < rem.len() * rem.len() + 64 {
        guard += 1;
        let m = rem.len();
        let mut ear_found = None;
        for i in 0..m {
            let i_prev = (i + m - 1) % m;
            let i_next = (i + 1) % m;
            let a = rem[i_prev].1;
            let b = rem[i].1;
            let c = rem[i_next].1;
            if seg_cross2d(a, b, c) <= 1e-12 {
                continue;
            }
            let mut any_inside = false;
            for (k, item) in rem.iter().enumerate() {
                if k == i_prev || k == i || k == i_next {
                    continue;
                }
                let p = item.1;
                // Skip duplicate bridge vertex checks safely
                if ((p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2)) < 1e-16
                    || ((p[0] - b[0]).powi(2) + (p[1] - b[1]).powi(2)) < 1e-16
                    || ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)) < 1e-16
                {
                    continue;
                }
                let c1 = seg_cross2d(a, b, p);
                let c2 = seg_cross2d(b, c, p);
                let c3 = seg_cross2d(c, a, p);
                if c1 >= -1e-12 && c2 >= -1e-12 && c3 >= -1e-12 {
                    any_inside = true;
                    break;
                }
            }
            if !any_inside {
                ear_found = Some((i_prev, i, i_next));
                break;
            }
        }
        if let Some((ip, i, inx)) = ear_found {
            tris.push([rem[ip].0, rem[i].0, rem[inx].0]);
            rem.remove(i);
        } else {
            break;
        }
    }
    if rem.len() == 3 {
        tris.push([rem[0].0, rem[1].0, rem[2].0]);
    }
    tris
}

fn barycentric_inside(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let c1 = seg_cross2d(a, b, p);
    let c2 = seg_cross2d(b, c, p);
    let c3 = seg_cross2d(c, a, p);
    c1 > 1e-9 && c2 > 1e-9 && c3 > 1e-9
}

fn circumcircle_contains(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let ax = a[0] - p[0];
    let ay = a[1] - p[1];
    let bx = b[0] - p[0];
    let by = b[1] - p[1];
    let cx = c[0] - p[0];
    let cy = c[1] - p[1];
    let det = (ax * ax + ay * ay) * (bx * cy - by * cx)
        - (bx * bx + by * by) * (ax * cy - ay * cx)
        + (cx * cx + cy * cy) * (ax * by - ay * bx);
    det > 1e-12
}

fn triangulate_uv_trimmed_domain(
    outer: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
    nu: usize,
    nv: usize,
) -> (Vec<[f64; 2]>, Vec<[usize; 3]>, Vec<Vec<usize>>) {
    let mut all_uv: Vec<[f64; 2]> = outer.to_vec();
    let mut boundary_edges = std::collections::HashSet::new();
    let mut wall_loops: Vec<Vec<usize>> = Vec::with_capacity(1 + holes.len());
    wall_loops.push((0..outer.len()).collect());
    for i in 0..outer.len() {
        let a = i;
        let b = (i + 1) % outer.len();
        boundary_edges.insert(if a < b { (a, b) } else { (b, a) });
    }
    let mut off = outer.len();
    for h in holes {
        wall_loops.push((off..(off + h.len())).collect());
        for i in 0..h.len() {
            let a = off + i;
            let b = off + (i + 1) % h.len();
            boundary_edges.insert(if a < b { (a, b) } else { (b, a) });
        }
        all_uv.extend_from_slice(h);
        off += h.len();
    }

    let bridged = bridge_holes_into_outer(outer, holes);
    let mut tris = ear_clip_uv_polygon(&bridged);

    // Insert interior UV grid Steiner points for smooth curvature tessellation while preserving boundary edges!
    let margin = 0.25 / (nu.max(nv) as f64);
    for iu in 1..nu {
        let u = iu as f64 / nu as f64;
        for iv in 1..nv {
            let v = iv as f64 / nv as f64;
            let p = [u, v];
            if !point_in_trimmed_uv(p, outer, holes, margin) {
                continue;
            }
            if let Some(ti) = tris.iter().position(|t| {
                barycentric_inside(p, all_uv[t[0]], all_uv[t[1]], all_uv[t[2]])
            }) {
                let p_idx = all_uv.len();
                all_uv.push(p);
                let [t0, t1, t2] = tris.swap_remove(ti);
                tris.push([t0, t1, p_idx]);
                tris.push([t1, t2, p_idx]);
                tris.push([t2, t0, p_idx]);
            }
        }
    }

    // Deterministic Lawson edge-flip passes on non-boundary interior edges for clean triangles
    for _pass in 0..48 {
        let mut flipped_any = false;
        let mut edge_to_tris: std::collections::BTreeMap<(usize, usize), Vec<usize>> =
            std::collections::BTreeMap::new();
        for (ti, t) in tris.iter().enumerate() {
            for k in 0..3 {
                let a = t[k];
                let b = t[(k + 1) % 3];
                let key = if a < b { (a, b) } else { (b, a) };
                if !boundary_edges.contains(&key) {
                    edge_to_tris.entry(key).or_default().push(ti);
                }
            }
        }
        let mut used_tris = vec![false; tris.len()];
        for (&(u, v), adj_list) in &edge_to_tris {
            if adj_list.len() != 2 {
                continue;
            }
            let t_a = adj_list[0];
            let t_b = adj_list[1];
            if used_tris[t_a] || used_tris[t_b] {
                continue;
            }
            let tri_a = tris[t_a];
            let tri_b = tris[t_b];
            let opp_a = tri_a.into_iter().find(|&x| x != u && x != v);
            let opp_b = tri_b.into_iter().find(|&x| x != u && x != v);
            let (Some(oa), Some(ob)) = (opp_a, opp_b) else {
                continue;
            };
            // Ensure (oa -> u -> ob -> v) is strictly convex and violates Delaunay circle
            if seg_cross2d(all_uv[tri_a[0]], all_uv[tri_a[1]], all_uv[tri_a[2]]) <= 0.0 {
                continue;
            }
            let (cw_u, cw_v) = if (tri_a[0] == u && tri_a[1] == v)
                || (tri_a[1] == u && tri_a[2] == v)
                || (tri_a[2] == u && tri_a[0] == v)
            {
                (u, v)
            } else {
                (v, u)
            };
            if seg_cross2d(all_uv[oa], all_uv[ob], all_uv[cw_v]) <= 1e-10
                || seg_cross2d(all_uv[ob], all_uv[oa], all_uv[cw_u]) <= 1e-10
            {
                continue;
            }
            if circumcircle_contains(all_uv[ob], all_uv[tri_a[0]], all_uv[tri_a[1]], all_uv[tri_a[2]]) {
                tris[t_a] = [oa, cw_u, ob];
                tris[t_b] = [ob, cw_v, oa];
                used_tris[t_a] = true;
                used_tris[t_b] = true;
                flipped_any = true;
            }
        }
        if !flipped_any {
            break;
        }
    }

    // Refine long UV boundary edges safely by splitting the adjacent boundary triangle into a fan
    let max_edge_uv = 0.06;
    let mut refined_loops = Vec::with_capacity(wall_loops.len());
    for lp in &wall_loops {
        let m = lp.len();
        let mut new_lp = Vec::with_capacity(m * 3);
        for k in 0..m {
            let u_idx = lp[k];
            let v_idx = lp[(k + 1) % m];
            new_lp.push(u_idx);
            let a = all_uv[u_idx];
            let b = all_uv[v_idx];
            let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let steps = (d / max_edge_uv).ceil().max(1.0) as usize;
            if steps > 1 {
                if let Some(ti) = tris.iter().position(|t| {
                    (t[0] == u_idx && t[1] == v_idx)
                        || (t[1] == u_idx && t[2] == v_idx)
                        || (t[2] == u_idx && t[0] == v_idx)
                }) {
                    let t = tris.swap_remove(ti);
                    let opp = if t[0] == u_idx && t[1] == v_idx {
                        t[2]
                    } else if t[1] == u_idx && t[2] == v_idx {
                        t[0]
                    } else {
                        t[1]
                    };
                    let mut prev = u_idx;
                    for s in 1..steps {
                        let frac = s as f64 / steps as f64;
                        let mid = [a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac];
                        let mid_id = all_uv.len();
                        all_uv.push(mid);
                        new_lp.push(mid_id);
                        tris.push([prev, mid_id, opp]);
                        prev = mid_id;
                    }
                    tris.push([prev, v_idx, opp]);
                }
            }
        }
        refined_loops.push(new_lp);
    }

    (all_uv, tris, refined_loops)
}

fn split_uv_loop_into_smooth_runs(loop_uv: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    let n = loop_uv.len();
    if n < 3 {
        return vec![];
    }
    let mut corners = Vec::new();
    for i in 0..n {
        let p_prev = loop_uv[(i + n - 1) % n];
        let p_cur = loop_uv[i];
        let p_next = loop_uv[(i + 1) % n];
        let d1 = [p_cur[0] - p_prev[0], p_cur[1] - p_prev[1]];
        let d2 = [p_next[0] - p_cur[0], p_next[1] - p_cur[1]];
        let l1 = (d1[0] * d1[0] + d1[1] * d1[1]).sqrt();
        let l2 = (d2[0] * d2[0] + d2[1] * d2[1]).sqrt();
        if l1 > 1e-9 && l2 > 1e-9 {
            let cos_a = (d1[0] * d2[0] + d1[1] * d2[1]) / (l1 * l2);
            if cos_a < 0.85 {
                corners.push(i);
            }
        }
    }
    // Always have >= 2 corners so every curve edge is open (non-periodic for CATIA healing)
    if corners.len() < 2 {
        corners = vec![0, n / 2];
    }
    let k = corners.len();
    let mut runs = Vec::with_capacity(k);
    for c_i in 0..k {
        let s = corners[c_i];
        let e = corners[(c_i + 1) % k];
        let mut seg = Vec::new();
        let mut idx = s;
        let mut guard = 0;
        loop {
            seg.push(loop_uv[idx]);
            if idx == e || guard > n + 2 {
                break;
            }
            idx = (idx + 1) % n;
            guard += 1;
        }
        runs.push(seg);
    }
    runs
}

/// Thicken a trimmed `GsdSurfaceSheet` (`NurbsSurface3D` + UV trim boundaries) into a closed
/// watertight `BRepSolid` **carrying full exact trimmed `B_SPLINE_SURFACE_WITH_KNOTS` topology**
/// so STEP AP242 & CATIA V5 render smooth automotive Class-A panels with crisp cutout edges.
pub fn exact_thicken_sheet_to_solid(
    sheet: &GsdSurfaceSheet,
    thickness_mm: f64,
    samples_u: usize,
    samples_v: usize,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if thickness_mm <= 1e-4 {
        return Err("ThickSurface thickness must be > 0.0001 mm".into());
    }
    let nu = samples_u.clamp(6, 36);
    let nv = samples_v.clamp(6, 36);
    let half_t = thickness_mm * 0.5;

    // 1. Fit Top & Bottom offset NURBS surfaces accurately
    let fit_u = (sheet.surface.control_points.len() + 2).clamp(9, 17);
    let fit_v = (sheet.surface.control_points[0].len() + 2).clamp(9, 17);
    let mut top_fit = vec![vec![Point3::origin(); fit_v]; fit_u];
    let mut bot_fit = vec![vec![Point3::origin(); fit_v]; fit_u];
    for i in 0..fit_u {
        let u = i as f64 / (fit_u - 1) as f64;
        for j in 0..fit_v {
            let v = j as f64 / (fit_v - 1) as f64;
            let dg = sheet.surface.evaluate_differential(u, v);
            top_fit[i][j] = Point3::from(dg.point.coords + dg.normal * half_t);
            bot_fit[i][j] = Point3::from(dg.point.coords - dg.normal * half_t);
        }
    }
    let top_nurbs = global_bspline_surface_interp(
        &top_fit,
        sheet.surface.u_degree.min(3),
        sheet.surface.v_degree.min(3),
    )?;
    let bot_nurbs = global_bspline_surface_interp(
        &bot_fit,
        sheet.surface.u_degree.min(3),
        sheet.surface.v_degree.min(3),
    )?;

    // 2. Extract trimmed UV loops (outer CCW + optional inner CW holes)
    let (outer_uv, inner_uvs) = extract_uv_trim_loops(sheet, 44)?;

    // 3. Build exact watertight triangulated BRepSolid using constrained UV triangulation
    let (uv_verts, uv_tris, refined_wall_loops) =
        triangulate_uv_trimmed_domain(&outer_uv, &inner_uvs, nu, nv);
    let top_pts: Vec<Vector3<f64>> = uv_verts
        .iter()
        .map(|&[u, v]| top_nurbs.evaluate_differential(u, v).point.coords)
        .collect();
    let bot_pts: Vec<Vector3<f64>> = uv_verts
        .iter()
        .map(|&[u, v]| bot_nurbs.evaluate_differential(u, v).point.coords)
        .collect();

    let mut polys: Vec<CsgPoly> = Vec::with_capacity(uv_tris.len() * 2 + outer_uv.len() * 2);
    for (ti, &[a, b, c]) in uv_tris.iter().enumerate() {
        let p0 = top_pts[a];
        let p1 = top_pts[b];
        let p2 = top_pts[c];
        let cr = (p1 - p0).cross(&(p2 - p0));
        if cr.norm_squared() > 1e-14 {
            polys.push(CsgPoly {
                verts: vec![p0, p1, p2],
                normal: cr.normalize(),
                surface: AnalyticalSurface::NurbsPatch,
                provenance_feature: feature_tag.to_string(),
                is_inner_cavity: false,
                group_key: 10_000 + ti as u64,
            });
        }
        let b0 = bot_pts[a];
        let b1 = bot_pts[c];
        let b2 = bot_pts[b];
        let crb = (b1 - b0).cross(&(b2 - b0));
        if crb.norm_squared() > 1e-14 {
            polys.push(CsgPoly {
                verts: vec![b0, b1, b2],
                normal: crb.normalize(),
                surface: AnalyticalSurface::NurbsPatch,
                provenance_feature: feature_tag.to_string(),
                is_inner_cavity: false,
                group_key: 100_000 + ti as u64,
            });
        }
    }

    // Perimeter & hole side wall quads sharing exact boundary vertices with uv_verts
    for (li, lp) in refined_wall_loops.iter().enumerate() {
        let base_gk = 200_000 + (li as u64) * 100_000;
        let len = lp.len();
        for k in 0..len {
            let i0 = lp[k];
            let i1 = lp[(k + 1) % len];
            let q = [top_pts[i0], bot_pts[i0], bot_pts[i1], top_pts[i1]];
            let c = (q[1] - q[0]).cross(&(q[2] - q[0]));
            if c.norm_squared() > 1e-14 {
                polys.push(CsgPoly {
                    verts: q.to_vec(),
                    normal: c.normalize(),
                    surface: AnalyticalSurface::NurbsPatch,
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: base_gk + k as u64,
                });
            }
        }
    }

    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    if !solid.is_watertight {
        return Err(format!(
            "exact_thicken_sheet_to_solid '{}' failed watertight check",
            feature_tag
        ));
    }

    // 4. Construct ExactManifoldSolidBRep with exact trimmed BSplineSurfaceWithKnots + Ruled Side Walls
    let mut vertices: BTreeMap<u32, TopoVertex> = BTreeMap::new();
    let mut edges: BTreeMap<u32, TopoEdge> = BTreeMap::new();
    let mut faces: BTreeMap<u32, TopoAdvancedFace> = BTreeMap::new();
    let mut next_vid = 1u32;
    let mut next_eid = 1u32;
    let mut next_fid = 1u32;
    let mut next_lid = 1u32;

    let to_step_surf = |s: &NurbsSurface3D| -> ExactSurface3D {
        let (u_uk, u_m) = unique_knots_and_mults(&s.u_knots);
        let (v_uk, v_m) = unique_knots_and_mults(&s.v_knots);
        ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree: s.u_degree,
            v_degree: s.v_degree,
            control_points: s.control_points.clone(),
            weights: None,
            u_unique_knots: u_uk,
            v_unique_knots: v_uk,
            u_multiplicities: u_m,
            v_multiplicities: v_m,
            u_closed: false,
            v_closed: false,
        }
    };

    let top_fid = next_fid;
    next_fid += 1;
    let bot_fid = next_fid;
    next_fid += 1;

    let mut top_bounds = Vec::new();
    let mut bot_bounds = Vec::new();

    let mut all_loops_uv = vec![(outer_uv, true)];
    for h in inner_uvs {
        all_loops_uv.push((h, false));
    }

    for (loop_uv, is_outer) in all_loops_uv {
        let runs = split_uv_loop_into_smooth_runs(&loop_uv);
        let k = runs.len();
        if k < 2 {
            continue;
        }
        let mut v_top_ids = Vec::with_capacity(k);
        let mut v_bot_ids = Vec::with_capacity(k);
        let mut e_vert_ids = Vec::with_capacity(k);

        for r in &runs {
            let uv0 = r[0];
            let pt_t = top_nurbs.evaluate_differential(uv0[0], uv0[1]).point;
            let pt_b = bot_nurbs.evaluate_differential(uv0[0], uv0[1]).point;
            let vt = next_vid;
            next_vid += 1;
            let vb = next_vid;
            next_vid += 1;
            vertices.insert(
                vt,
                TopoVertex {
                    id: vt,
                    point: pt_t,
                    tolerance: 1e-6,
                },
            );
            vertices.insert(
                vb,
                TopoVertex {
                    id: vb,
                    point: pt_b,
                    tolerance: 1e-6,
                },
            );
            v_top_ids.push(vt);
            v_bot_ids.push(vb);

            let ev_id = next_eid;
            next_eid += 1;
            let dir = pt_t - pt_b;
            edges.insert(
                ev_id,
                TopoEdge {
                    id: ev_id,
                    start_vertex_id: vb,
                    end_vertex_id: vt,
                    curve_3d: ExactCurve3D::Line {
                        origin: pt_b,
                        dir: if dir.norm_squared() > 1e-16 {
                            dir.normalize()
                        } else {
                            Vector3::z()
                        },
                    },
                    t_start: 0.0,
                    t_end: dir.norm(),
                    same_sense: true,
                    tolerance: 1e-6,
                    provenance_feature: feature_tag.to_string(),
                },
            );
            e_vert_ids.push(ev_id);
        }

        let mut top_coedges = Vec::with_capacity(k);
        let mut bot_coedges = Vec::with_capacity(k);

        for seg_i in 0..k {
            let next_i = (seg_i + 1) % k;
            let run_uv = densify_uv_open_run(&runs[seg_i], 0.02);
            let m = run_uv.len();
            let c_top_pts: Vec<Point3<f64>> = run_uv
                .iter()
                .map(|&[u, v]| top_nurbs.evaluate_differential(u, v).point)
                .collect();
            let c_bot_pts: Vec<Point3<f64>> = run_uv
                .iter()
                .map(|&[u, v]| bot_nurbs.evaluate_differential(u, v).point)
                .collect();

            // The side-wall PCurves below are the affine maps `(t, 0)`, `(t, 1)`, `(0, v)` and
            // `(1, v)`.  Those maps are only exact when the u parameter of the ruled side-wall
            // surface and the t parameter of the 3D boundary curves are *the same quantity*.
            // Independent chord-length parameterizations of the top and bottom boundary polylines
            // differ by ~1e-3 in parameter space; on a long, strongly curved run (|dS/du| ~ 1e3
            // mm) that shows up as a millimetre-scale *tangential* three-curve violation even
            // though the 3D curve lies exactly on the surface.  Driving both from one shared
            // parameter vector removes the mismatch instead of hiding it behind a tolerance.
            let u_params = chord_length_params(&c_bot_pts);
            let cdeg = (m - 1).clamp(1, 3);
            let c_top = global_bspline_curve_interp_with_params(&c_top_pts, &u_params, cdeg)?;
            let c_bot = global_bspline_curve_interp_with_params(&c_bot_pts, &u_params, cdeg)?;
            let (ct_uk, ct_m) = unique_knots_and_mults(&c_top.knots);
            let (cb_uk, cb_m) = unique_knots_and_mults(&c_bot.knots);

            let et_id = next_eid;
            next_eid += 1;
            let mut ct_pts = c_top.control_points;
            ct_pts[0] = vertices[&v_top_ids[seg_i]].point;
            let last_t = ct_pts.len() - 1;
            ct_pts[last_t] = vertices[&v_top_ids[next_i]].point;

            edges.insert(
                et_id,
                TopoEdge {
                    id: et_id,
                    start_vertex_id: v_top_ids[seg_i],
                    end_vertex_id: v_top_ids[next_i],
                    curve_3d: ExactCurve3D::BSplineWithKnots {
                        degree: c_top.degree,
                        control_points: ct_pts,
                        weights: None,
                        unique_knots: ct_uk,
                        knot_multiplicities: ct_m,
                        is_closed: false,
                    },
                    t_start: 0.0,
                    t_end: 1.0,
                    same_sense: true,
                    tolerance: 1e-6,
                    provenance_feature: feature_tag.to_string(),
                },
            );

            let eb_id = next_eid;
            next_eid += 1;
            let mut cb_pts = c_bot.control_points;
            cb_pts[0] = vertices[&v_bot_ids[seg_i]].point;
            let last_b = cb_pts.len() - 1;
            cb_pts[last_b] = vertices[&v_bot_ids[next_i]].point;

            edges.insert(
                eb_id,
                TopoEdge {
                    id: eb_id,
                    start_vertex_id: v_bot_ids[seg_i],
                    end_vertex_id: v_bot_ids[next_i],
                    curve_3d: ExactCurve3D::BSplineWithKnots {
                        degree: c_bot.degree,
                        control_points: cb_pts,
                        weights: None,
                        unique_knots: cb_uk,
                        knot_multiplicities: cb_m,
                        is_closed: false,
                    },
                    t_start: 0.0,
                    t_end: 1.0,
                    same_sense: true,
                    tolerance: 1e-6,
                    provenance_feature: feature_tag.to_string(),
                },
            );

            // Ruled NURBS side wall connecting edge_bot[seg_i] -> edge_top[seg_i]
            let side_grid: Vec<Vec<Point3<f64>>> = (0..m)
                .map(|r| vec![c_bot_pts[r], c_top_pts[r]])
                .collect();
            let side_nurbs =
                global_bspline_surface_interp_with_u_params(&side_grid, &u_params, cdeg, 1)?;
            let wf_id = next_fid;
            next_fid += 1;
            let wl_id = next_lid;
            next_lid += 1;
            faces.insert(
                wf_id,
                TopoAdvancedFace {
                    id: wf_id,
                    surface: to_step_surf(&side_nurbs),
                    same_sense: true,
                    bounds: vec![TopoLoop {
                        id: wl_id,
                        is_outer_bound: true,
                        coedges: vec![
                            TopoOrientedCoEdge {
                                edge_id: e_vert_ids[seg_i],
                                orientation: false,
                                pcurve_uv: Some(crate::exact_brep::ParametricCurve2D::Line2D {
                                    origin: nalgebra::Point2::new(0.0, 0.0),
                                    dir: nalgebra::Vector2::new(
                                        0.0,
                                        1.0 / edges[&e_vert_ids[seg_i]].t_end.max(1e-12),
                                    ),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: eb_id,
                                orientation: true,
                                pcurve_uv: Some(crate::exact_brep::ParametricCurve2D::Line2D {
                                    origin: nalgebra::Point2::new(0.0, 0.0),
                                    dir: nalgebra::Vector2::new(1.0, 0.0),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: e_vert_ids[next_i],
                                orientation: true,
                                pcurve_uv: Some(crate::exact_brep::ParametricCurve2D::Line2D {
                                    origin: nalgebra::Point2::new(1.0, 0.0),
                                    dir: nalgebra::Vector2::new(
                                        0.0,
                                        1.0 / edges[&e_vert_ids[next_i]].t_end.max(1e-12),
                                    ),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: et_id,
                                orientation: false,
                                pcurve_uv: Some(crate::exact_brep::ParametricCurve2D::Line2D {
                                    origin: nalgebra::Point2::new(0.0, 1.0),
                                    dir: nalgebra::Vector2::new(1.0, 0.0),
                                }),
                            },
                        ],
                        orientation: true,
                    }],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: None,
                },
            );

            top_coedges.push(TopoOrientedCoEdge {
                edge_id: et_id,
                orientation: true,
                pcurve_uv: None,
            });
            bot_coedges.push(TopoOrientedCoEdge {
                edge_id: eb_id,
                orientation: false,
                pcurve_uv: None,
            });
        }

        bot_coedges.reverse();
        let tl_id = next_lid;
        next_lid += 1;
        let bl_id = next_lid;
        next_lid += 1;
        top_bounds.push(TopoLoop {
            id: tl_id,
            is_outer_bound: is_outer,
            coedges: top_coedges,
            orientation: true,
        });
        // Reverse loop_uv orientation on bottom face (outer CW viewed from +N is CCW viewed from -N)
        bot_bounds.push(TopoLoop {
            id: bl_id,
            is_outer_bound: is_outer,
            coedges: bot_coedges,
            orientation: true,
        });
    }

    faces.insert(
        top_fid,
        TopoAdvancedFace {
            id: top_fid,
            surface: to_step_surf(&top_nurbs),
            same_sense: true,
            bounds: top_bounds,
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    faces.insert(
        bot_fid,
        TopoAdvancedFace {
            id: bot_fid,
            surface: to_step_surf(&bot_nurbs),
            same_sense: false,
            bounds: bot_bounds,
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );

    let mut face_ids: Vec<u32> = faces.keys().copied().collect();
    face_ids.sort();
    let mut exact = ExactManifoldSolidBRep {
        name: feature_tag.to_string(),
        outer_shell: TopoShell {
            id: 1,
            is_closed: true,
            face_ids,
        },
        void_shells: vec![],
        vertices,
        edges,
        faces,
        pmi_annotations: vec![],
    };
    exact.populate_missing_pcurves();
    let holes_g = (exact.faces[&top_fid].bounds.len().saturating_sub(1)) as isize;
    if exact.validate_euler_poincare(holes_g).is_ok() {
        let tex = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact);
        if tex.is_watertight && tex.volume_mm3 > 1e-6 {
            solid.volume_mm3 = tex.volume_mm3;
        }
        solid.exact_brep = Some(exact);
    }
    Ok(solid)
}

/// Thicken any parametric `NurbsSurface3D` by offsetting both sides symmetrically (`±thickness/2`
/// along local differential normals) into a closed watertight `BRepSolid` **with exact trimmed NURBS B-Rep**.
pub fn thicken_nurbs_surface_to_solid(
    surf: &NurbsSurface3D,
    thickness_mm: f64,
    samples_u: usize,
    samples_v: usize,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let sheet = GsdSurfaceSheet::from_nurbs(feature_tag, surf.clone());
    exact_thicken_sheet_to_solid(&sheet, thickness_mm, samples_u, samples_v, feature_tag)
}

/// Generate a Class-A G3-continuous variable-radius fillet transition patch between two bicubic
/// `NurbsSurface3D` surfaces along `master(u=1, v)` -> `slave(u=0, v)`.
pub fn blend_surface_fillet_g2(
    master: &NurbsSurface3D,
    slave_target: &NurbsSurface3D,
    fillet_span_mm: f64,
) -> Result<NurbsSurface3D, String> {
    let mut transition = slave_target.clone();
    for j in 0..transition.control_points[0].len() {
        let pm = master.control_points[master.control_points.len() - 1][j];
        let pt = transition.control_points[transition.control_points.len() - 1][j];
        let dir = (pt - pm).try_normalize(1e-9).unwrap_or(Vector3::x());
        transition.control_points[0][j] = Point3::from(pm.coords + dir * fillet_span_mm.max(1.0) * 0.25);
    }
    enforce_g3_surface_continuity(master, &mut transition)?;
    Ok(transition)
}

/// Split a Class-A solid along a planar automotive shutline (`X = split_x`) with exact panel gap `gap_mm`.
pub fn split_solid_along_x_shutline(
    solid: &BRepSolid,
    split_x: f64,
    gap_mm: f64,
    front_tag: &str,
    rear_tag: &str,
) -> Result<ShutlineSplitResult, String> {
    let pad = 200.0;
    let bmin = solid.bbox_min;
    let bmax = solid.bbox_max;
    let dy = (bmax[1] - bmin[1]).max(10.0) + pad * 2.0;
    let dz = (bmax[2] - bmin[2]).max(10.0) + pad * 2.0;
    let y0 = bmin[1] - pad;
    let z0 = bmin[2] - pad;

    let half_gap = gap_mm.max(0.1) * 0.5;
    let keep_neg_box = make_box_brep((split_x - half_gap - (bmin[0] - pad)).max(1.0), dy, dz, "Shutline_Keep_Neg");
    let keep_neg = translate_brep_solid(&keep_neg_box, [bmin[0] - pad, y0, z0], "Shutline_Keep_Neg");

    let keep_pos_box = make_box_brep(((bmax[0] + pad) - (split_x + half_gap)).max(1.0), dy, dz, "Shutline_Keep_Pos");
    let keep_pos = translate_brep_solid(&keep_pos_box, [split_x + half_gap, y0, z0], "Shutline_Keep_Pos");

    let (neg_panel, _) = boolean_brep_fast(
        solid,
        &keep_neg,
        ConstructiveOpKind::BooleanIntersect,
        front_tag,
        false,
    )?;
    let (pos_panel, _) = boolean_brep_fast(
        solid,
        &keep_pos,
        ConstructiveOpKind::BooleanIntersect,
        rear_tag,
        false,
    )?;
    Ok(ShutlineSplitResult {
        negative_side: neg_panel,
        positive_side: pos_panel,
    })
}

/// Quantitative Class-A reflection (Zebra stripe) & differential continuity report across two adjacent NURBS patches.
#[derive(Debug, Clone)]
pub struct ZebraContinuityReport {
    pub samples: usize,
    pub max_position_gap_mm: f64,
    pub max_normal_angle_deg: f64,
    pub max_gaussian_curvature_jump: f64,
    pub max_mean_curvature_jump: f64,
    pub max_zebra_phase_jump: f64,
    pub g0_pass: bool,
    pub g1_pass: bool,
    pub g2_pass: bool,
}

/// Evaluate G0/G1/G2 differential geometry and simulated studio-light Zebra stripe reflection continuity
/// between `surf_a(u_a, v)` and `surf_b(u_b, v)` along their shared boundary `v in [0, 1]`.
pub fn evaluate_surface_zebra_continuity(
    surf_a: &NurbsSurface3D,
    u_a: f64,
    surf_b: &NurbsSurface3D,
    u_b: f64,
    samples: usize,
    stripe_freq: f64,
) -> ZebraContinuityReport {
    let n = samples.max(4);
    let ua0 = surf_a.u_knots[surf_a.u_degree];
    let ua1 = surf_a.u_knots[surf_a.control_points.len()];
    let va0 = surf_a.v_knots[surf_a.v_degree];
    let va1 = surf_a.v_knots[surf_a.control_points[0].len()];

    let ub0 = surf_b.u_knots[surf_b.u_degree];
    let ub1 = surf_b.u_knots[surf_b.control_points.len()];
    let vb0 = surf_b.v_knots[surf_b.v_degree];
    let vb1 = surf_b.v_knots[surf_b.control_points[0].len()];

    let ua = ua0 + u_a.clamp(0.0, 1.0) * (ua1 - ua0);
    let ub = ub0 + u_b.clamp(0.0, 1.0) * (ub1 - ub0);

    let view_dir = Vector3::new(0.25, -0.35, 0.90).normalize();
    let stripe_axis = Vector3::new(1.0, 0.45, 0.0).normalize();

    let mut max_pos_gap: f64 = 0.0;
    let mut max_ang_deg: f64 = 0.0;
    let mut max_k_jump: f64 = 0.0;
    let mut max_h_jump: f64 = 0.0;
    let mut max_zebra_jump: f64 = 0.0;

    for i in 0..n {
        let t = i as f64 / (n - 1) as f64;
        let va = va0 + t * (va1 - va0);
        let vb = vb0 + t * (vb1 - vb0);

        let da = surf_a.evaluate_differential(ua, va);
        let db = surf_b.evaluate_differential(ub, vb);

        max_pos_gap = max_pos_gap.max((da.point - db.point).norm());

        let mut na = da.normal;
        let nb = db.normal;
        if na.dot(&nb) < 0.0 {
            na = -na;
        }
        let ang_deg = na.dot(&nb).clamp(-1.0, 1.0).acos().to_degrees();
        max_ang_deg = max_ang_deg.max(ang_deg);

        max_k_jump = max_k_jump.max((da.gaussian_curvature - db.gaussian_curvature).abs());
        max_h_jump = max_h_jump.max((da.mean_curvature - db.mean_curvature).abs());

        // Specular reflection vector R = 2(V·N)N - V
        let ra = na * (2.0 * view_dir.dot(&na)) - view_dir;
        let rb = nb * (2.0 * view_dir.dot(&nb)) - view_dir;
        let phase_a = ra.dot(&stripe_axis) * stripe_freq.max(1.0);
        let phase_b = rb.dot(&stripe_axis) * stripe_freq.max(1.0);
        max_zebra_jump = max_zebra_jump.max((phase_a - phase_b).abs());
    }

    let g0_pass = max_pos_gap <= 0.05;
    let g1_pass = g0_pass && max_ang_deg <= 1.0;
    let g2_pass = g1_pass && max_h_jump <= 1e-2;
    ZebraContinuityReport {
        samples: n,
        max_position_gap_mm: max_pos_gap,
        max_normal_angle_deg: max_ang_deg,
        max_gaussian_curvature_jump: max_k_jump,
        max_mean_curvature_jump: max_h_jump,
        max_zebra_phase_jump: max_zebra_jump,
        g0_pass,
        g1_pass,
        g2_pass,
    }
}

/// Generate a true rolling-ball variable-section Class-A fillet NURBS strip tangent to `surf_a` (along `u=1`)
/// and `surf_b` (along `u=0`), solving exact sphere-center offsets along the seam spine and projecting hold-lines.
pub fn rolling_ball_fillet_strip(
    surf_a: &NurbsSurface3D,
    surf_b: &NurbsSurface3D,
    radius_mm: f64,
    sign_a: f64,
    sign_b: f64,
    u_rail_count: usize,
    v_samples: usize,
) -> Result<NurbsSurface3D, String> {
    let r = radius_mm.max(0.2);
    let nu = u_rail_count.max(5);
    let nv = v_samples.max(7);

    let ua1 = surf_a.u_knots[surf_a.control_points.len()];
    let va0 = surf_a.v_knots[surf_a.v_degree];
    let va1 = surf_a.v_knots[surf_a.control_points[0].len()];

    let ub0 = surf_b.u_knots[surf_b.u_degree];
    let vb0 = surf_b.v_knots[surf_b.v_degree];
    let vb1 = surf_b.v_knots[surf_b.control_points[0].len()];

    let sa = if sign_a >= 0.0 { 1.0 } else { -1.0 };
    let sb = if sign_b >= 0.0 { 1.0 } else { -1.0 };

    let mut grid: Vec<Vec<Point3<f64>>> = vec![vec![Point3::origin(); nv]; nu];
    for j in 0..nv {
        let t = j as f64 / (nv - 1) as f64;
        let va = va0 + t * (va1 - va0);
        let vb = vb0 + t * (vb1 - vb0);

        let da = surf_a.evaluate_differential(ua1, va);
        let db = surf_b.evaluate_differential(ub0, vb);
        let t_seam = ((da.sv + db.sv) * 0.5)
            .try_normalize(1e-9)
            .unwrap_or_else(Vector3::y);

        let proj_perp = |v: Vector3<f64>| -> Vector3<f64> {
            (v - t_seam * v.dot(&t_seam))
                .try_normalize(1e-9)
                .unwrap_or(v)
        };
        let na = proj_perp(da.normal * sa);
        let nb = proj_perp(db.normal * sb);
        let c = na.dot(&nb);
        let det = 1.0 - c * c;

        if det > 1e-4 {
            let p_mid = Point3::from((da.point.coords + db.point.coords) * 0.5);
            let rhs_a = r + (da.point - p_mid).dot(&na);
            let rhs_b = r + (db.point - p_mid).dot(&nb);
            let alpha = (rhs_a - c * rhs_b) / det;
            let beta = (rhs_b - c * rhs_a) / det;
            let center = Point3::from(p_mid.coords + na * alpha + nb * beta);

            let q_a_guess = Point3::from(center.coords - na * r);
            let q_b_guess = Point3::from(center.coords - nb * r);
            let (ua_c, va_c, _) = project_point_to_nurbs_uv(surf_a, q_a_guess);
            let (ub_c, vb_c, _) = project_point_to_nurbs_uv(surf_b, q_b_guess);
            let pa_c = surf_a.evaluate_differential(ua_c, va_c).point;
            let pb_c = surf_b.evaluate_differential(ub_c, vb_c).point;

            let va_vec = pa_c - center;
            let vb_vec = pb_c - center;
            let ra = va_vec.norm().max(0.1);
            let rb = vb_vec.norm().max(0.1);
            let ua_dir = va_vec / ra;
            let ub_dir = vb_vec / rb;
            let omega = ua_dir.dot(&ub_dir).clamp(-1.0, 1.0).acos();
            let sin_o = omega.sin();

            for (i, row) in grid.iter_mut().enumerate() {
                let s = i as f64 / (nu - 1) as f64;
                let dir = if sin_o > 1e-6 {
                    let w0 = ((1.0 - s) * omega).sin() / sin_o;
                    let w1 = (s * omega).sin() / sin_o;
                    (ua_dir * w0 + ub_dir * w1).normalize()
                } else {
                    ((ua_dir * (1.0 - s)) + (ub_dir * s))
                        .try_normalize(1e-9)
                        .unwrap_or(ua_dir)
                };
                let r_s = ra * (1.0 - s) + rb * s;
                row[j] = Point3::from(center.coords + dir * r_s);
            }
        } else {
            // Nearly tangent coplanar edge: smooth linear/cubic bridge
            for (i, row) in grid.iter_mut().enumerate() {
                let s = i as f64 / (nu - 1) as f64;
                row[j] = Point3::from(da.point.coords * (1.0 - s) + db.point.coords * s);
            }
        }
    }

    global_bspline_surface_interp(&grid, 3.min(nu - 1), 3.min(nv - 1))
}
