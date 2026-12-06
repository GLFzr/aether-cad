use aether_contracts::EdgeConvexityTag;
use nalgebra::{Point2, Point3, Vector3};
use std::collections::HashMap;

use crate::brep::{compute_mass_properties, AnalyticalSurface, BRepEdge, BRepFace, BRepSolid};
use crate::exact_brep::{
    ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, ParametricCurve2D, TopoAdvancedFace, TopoEdge,
};

/// Convert an `ExactSurface3D` into its `AnalyticalSurface` metadata descriptor.
pub fn to_analytical_surface(surf: &ExactSurface3D) -> AnalyticalSurface {
    match surf {
        ExactSurface3D::Plane { placement } => AnalyticalSurface::Plane {
            origin: [placement.location.x, placement.location.y, placement.location.z],
            normal: [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
        },
        ExactSurface3D::Cylindrical { placement, radius } => AnalyticalSurface::Cylinder {
            origin: [placement.location.x, placement.location.y, placement.location.z],
            axis: [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
            radius: *radius,
        },
        ExactSurface3D::Conical {
            placement,
            radius,
            semi_angle_rad,
        } => AnalyticalSurface::Cone {
            origin: [placement.location.x, placement.location.y, placement.location.z],
            axis: [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
            radius: *radius,
            semi_angle_deg: semi_angle_rad.to_degrees(),
        },
        ExactSurface3D::Spherical { placement, radius } => AnalyticalSurface::Sphere {
            center: [placement.location.x, placement.location.y, placement.location.z],
            radius: *radius,
        },
        ExactSurface3D::Toroidal {
            placement,
            major_radius,
            minor_radius,
        } => AnalyticalSurface::Torus {
            center: [placement.location.x, placement.location.y, placement.location.z],
            axis: [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
            major_radius: *major_radius,
            minor_radius: *minor_radius,
        },
        ExactSurface3D::BSplineSurfaceWithKnots { .. } => AnalyticalSurface::NurbsPatch,
    }
}

/// Project a 3D point onto `(u, v)` parameter coordinates of an `ExactSurface3D`.
pub fn project_point_to_uv(surf: &ExactSurface3D, pt: Point3<f64>) -> Point2<f64> {
    match surf {
        ExactSurface3D::Plane { placement } => {
            let d = pt - placement.location;
            Point2::new(d.dot(&placement.ref_direction_x), d.dot(&placement.axis_y()))
        }
        ExactSurface3D::Cylindrical { placement, .. } => {
            let d = pt - placement.location;
            let x = d.dot(&placement.ref_direction_x);
            let y = d.dot(&placement.axis_y());
            let z = d.dot(&placement.axis_z);
            let mut u = y.atan2(x);
            if u < 0.0 {
                u += std::f64::consts::TAU;
            }
            Point2::new(u, z)
        }
        ExactSurface3D::Conical { placement, .. } => {
            let d = pt - placement.location;
            let x = d.dot(&placement.ref_direction_x);
            let y = d.dot(&placement.axis_y());
            let z = d.dot(&placement.axis_z);
            let mut u = y.atan2(x);
            if u < 0.0 {
                u += std::f64::consts::TAU;
            }
            Point2::new(u, z)
        }
        ExactSurface3D::Spherical { placement, radius, .. } => {
            let d = (pt - placement.location) / (*radius).max(1e-9);
            let x = d.dot(&placement.ref_direction_x);
            let y = d.dot(&placement.axis_y());
            let z = d.dot(&placement.axis_z).clamp(-1.0, 1.0);
            let mut u = y.atan2(x);
            if u < 0.0 {
                u += std::f64::consts::TAU;
            }
            Point2::new(u, z.asin())
        }
        ExactSurface3D::Toroidal {
            placement,
            major_radius,
            ..
        } => {
            let d = pt - placement.location;
            let x = d.dot(&placement.ref_direction_x);
            let y = d.dot(&placement.axis_y());
            let z = d.dot(&placement.axis_z);
            let mut u = y.atan2(x);
            if u < 0.0 {
                u += std::f64::consts::TAU;
            }
            let r_xy = (x * x + y * y).sqrt();
            let v = z.atan2(r_xy - *major_radius);
            Point2::new(u, v)
        }
        ExactSurface3D::BSplineSurfaceWithKnots {
            u_unique_knots,
            v_unique_knots,
            ..
        } => {
            let u0 = *u_unique_knots.first().unwrap_or(&0.0);
            let u1 = *u_unique_knots.last().unwrap_or(&1.0);
            let v0 = *v_unique_knots.first().unwrap_or(&0.0);
            let v1 = *v_unique_knots.last().unwrap_or(&1.0);
            // Coarse grid + local Newton projection
            let mut best_u = 0.5 * (u0 + u1);
            let mut best_v = 0.5 * (v0 + v1);
            let mut best_d2 = f64::INFINITY;
            for iu in 0..=8 {
                let u = u0 + (u1 - u0) * (iu as f64 / 8.0);
                for iv in 0..=8 {
                    let v = v0 + (v1 - v0) * (iv as f64 / 8.0);
                    let (p, _, _, _) = surf.evaluate_d1(u, v);
                    let d2 = (p - pt).norm_squared();
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_u = u;
                        best_v = v;
                    }
                }
            }
            for _ in 0..8 {
                let (p, su, sv, _) = surf.evaluate_d1(best_u, best_v);
                let diff = pt - p;
                let e = su.dot(&su);
                let f = su.dot(&sv);
                let g = sv.dot(&sv);
                let det = (e * g - f * f).max(1e-14);
                let du = (g * su.dot(&diff) - f * sv.dot(&diff)) / det;
                let dv = (e * sv.dot(&diff) - f * su.dot(&diff)) / det;
                best_u = (best_u + du).clamp(u0, u1);
                best_v = (best_v + dv).clamp(v0, v1);
            }
            Point2::new(best_u, best_v)
        }
    }
}

fn sample_coedge_uv_3d(
    face: &TopoAdvancedFace,
    edge: &TopoEdge,
    vertices: &std::collections::BTreeMap<u32, crate::exact_brep::TopoVertex>,
    orientation: bool,
    pcurve: Option<&ParametricCurve2D>,
    chord_tol: Option<f64>,
) -> Vec<(Point2<f64>, Point3<f64>)> {
    // Edge subdivision density must match 3D curve geometry across both adjacent faces,
    // regardless of whether each face carries Line2D, BSpline2D, or no PCurve.
    //
    // With a chord tolerance configured (A07) a circular/elliptical edge is subdivided by its
    // actual sagitta instead of the historical fixed 40 chords: a R500 bore needs ~222 chords to
    // stay within 0.05 mm while a R5 bore is already 64x finer than that at 40. The two faces
    // sharing the edge both see the same (radius, sweep, tolerance) and therefore pick the same
    // vertex set, so the seam stays watertight and T-junction free.
    let segs = match &edge.curve_3d {
        ExactCurve3D::Line { .. } => 1usize,
        ExactCurve3D::Circle { radius, .. } => match chord_tol {
            Some(tol) => arc_segments_for_tolerance(*radius, (edge.t_end - edge.t_start).abs(), tol),
            None => 40usize,
        },
        ExactCurve3D::Ellipse {
            semi_axis_1,
            semi_axis_2,
            ..
        } => match chord_tol {
            Some(tol) => arc_segments_for_tolerance(
                semi_axis_1.abs().max(semi_axis_2.abs()),
                (edge.t_end - edge.t_start).abs(),
                tol,
            ),
            None => 40usize,
        },
        _ => 36usize,
    };

    let (u_periodic, v_periodic) = match &face.surface {
        ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } | ExactSurface3D::Spherical { .. } => {
            (true, false)
        }
        ExactSurface3D::Toroidal { .. } => (true, true),
        _ => (false, false),
    };

    let fwd = orientation == edge.same_sense;
    let mut pts: Vec<(Point2<f64>, Point3<f64>)> = Vec::with_capacity(segs + 1);
    for k in 0..=segs {
        // Use symmetric canonical fraction so both adjacent faces evaluate identical 3D parameters t.
        let s_canon = if fwd {
            k as f64 / segs as f64
        } else {
            (segs - k) as f64 / segs as f64
        };
        let t = edge.t_start + s_canon * (edge.t_end - edge.t_start);
        let p3 = if (fwd && k == 0) || (!fwd && k == segs) {
            vertices
                .get(&edge.start_vertex_id)
                .map(|v| v.point)
                .unwrap_or_else(|| edge.curve_3d.evaluate_d1(t).0)
        } else if (fwd && k == segs) || (!fwd && k == 0) {
            vertices
                .get(&edge.end_vertex_id)
                .map(|v| v.point)
                .unwrap_or_else(|| edge.curve_3d.evaluate_d1(t).0)
        } else {
            edge.curve_3d.evaluate_d1(t).0
        };
        let mut uv = if let Some(pc) = pcurve {
            pc.evaluate(t)
        } else {
            project_point_to_uv(&face.surface, p3)
        };
        if pcurve.is_none() {
            if let Some(&(prev, _)) = pts.last() {
                if u_periodic {
                    while uv.x - prev.x > std::f64::consts::PI {
                        uv.x -= std::f64::consts::TAU;
                    }
                    while uv.x - prev.x < -std::f64::consts::PI {
                        uv.x += std::f64::consts::TAU;
                    }
                }
                if v_periodic {
                    while uv.y - prev.y > std::f64::consts::PI {
                        uv.y -= std::f64::consts::TAU;
                    }
                    while uv.y - prev.y < -std::f64::consts::PI {
                        uv.y += std::f64::consts::TAU;
                    }
                }
            }
        }
        pts.push((uv, p3));
    }
    pts
}

fn sample_loop_uv_3d(
    face: &TopoAdvancedFace,
    edges: &std::collections::BTreeMap<u32, TopoEdge>,
    vertices: &std::collections::BTreeMap<u32, crate::exact_brep::TopoVertex>,
    loop_idx: usize,
    chord_tol: Option<f64>,
) -> (Vec<Point2<f64>>, Vec<Point3<f64>>) {
    let lp = &face.bounds[loop_idx];
    let mut ring: Vec<Point2<f64>> = Vec::new();
    let mut ring_3d: Vec<Point3<f64>> = Vec::new();
    let (u_periodic, v_periodic) = match &face.surface {
        ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } | ExactSurface3D::Spherical { .. } => {
            (true, false)
        }
        ExactSurface3D::Toroidal { .. } => (true, true),
        _ => (false, false),
    };
    for ce in &lp.coedges {
        if let Some(edge) = edges.get(&ce.edge_id) {
            let mut seg = sample_coedge_uv_3d(face, edge, vertices, ce.orientation, ce.pcurve_uv.as_ref(), chord_tol);
            if !lp.orientation {
                seg.reverse();
            }
            // Always align periodic UV segments continuously across consecutive coedges in a loop
            // (even when pcurve_uv is present, since per-edge pcurves normalize u into [0, 2*pi)).
            if let (Some(&last), Some(&(first, _))) = (ring.last(), seg.first()) {
                let mut su = 0.0;
                let mut sv = 0.0;
                if u_periodic {
                    let mut dx = first.x - last.x;
                    while dx > std::f64::consts::PI {
                        dx -= std::f64::consts::TAU;
                        su -= std::f64::consts::TAU;
                    }
                    while dx < -std::f64::consts::PI {
                        dx += std::f64::consts::TAU;
                        su += std::f64::consts::TAU;
                    }
                }
                if v_periodic {
                    let mut dy = first.y - last.y;
                    while dy > std::f64::consts::PI {
                        dy -= std::f64::consts::TAU;
                        sv -= std::f64::consts::TAU;
                    }
                    while dy < -std::f64::consts::PI {
                        dy += std::f64::consts::TAU;
                        sv += std::f64::consts::TAU;
                    }
                }
                if su != 0.0 || sv != 0.0 {
                    for (p, _) in &mut seg {
                        p.x += su;
                        p.y += sv;
                    }
                }
            }
            for (pt, p3) in seg {
                if let Some(last) = ring.last() {
                    if (*last - pt).norm() < 1e-7 {
                        continue;
                    }
                }
                ring.push(pt);
                ring_3d.push(p3);
            }
        }
    }
    if ring.len() >= 2 && (ring[0] - *ring.last().unwrap()).norm() < 1e-7 {
        ring.pop();
        ring_3d.pop();
    }
    (ring, ring_3d)
}

fn signed_area_2d(poly: &[Point2<f64>]) -> f64 {
    let n = poly.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        a += poly[i].x * poly[j].y - poly[j].x * poly[i].y;
    }
    0.5 * a
}

/// Check if segment `p -> dst` lies strictly inside the local interior cone at vertex `p`
/// of a polygon whose interior lies to the LEFT of directed edges `p_prev -> p -> p_next`.
fn in_polygon_interior_cone(p_prev: Point2<f64>, p: Point2<f64>, p_next: Point2<f64>, dst: Point2<f64>) -> bool {
    let e1 = p - p_prev;
    let e2 = p_next - p;
    let d = dst - p;
    let l1 = e1.norm();
    let l2 = e2.norm();
    let ld = d.norm();
    if l1 < 1e-12 || l2 < 1e-12 || ld < 1e-12 {
        return true;
    }
    let e1u = e1 / l1;
    let e2u = e2 / l2;
    let du = d / ld;
    let turn = e1u.x * e2u.y - e1u.y * e2u.x;
    let c1 = e1u.x * du.y - e1u.y * du.x;
    let c2 = e2u.x * du.y - e2u.y * du.x;
    if turn >= -1e-9 {
        c1 > 1e-9 && c2 > 1e-9
    } else {
        c1 > 1e-9 || c2 > 1e-9
    }
}

/// Bridge inner hole polygon(s) into outer polygon in 2D `(u, v)` space so ear-clipping handles holes cleanly.
fn merge_outer_and_holes_2d(mut outer: Vec<Point2<f64>>, holes: Vec<Vec<Point2<f64>>>) -> Vec<Point2<f64>> {
    if signed_area_2d(&outer) < 0.0 {
        outer.reverse();
    }
    let mut valid_holes: Vec<Vec<Point2<f64>>> = holes
        .into_iter()
        .filter(|h| h.len() >= 3)
        .map(|mut h| {
            if signed_area_2d(&h) > 0.0 {
                h.reverse();
            }
            h
        })
        .collect();

    // Process holes from rightmost max-x to leftmost so bridges never cross unprocessed holes
    valid_holes.sort_by(|a, b| {
        let ma = a.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        let mb = b.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal)
    });

    let segs_intersect_or_graze = |a1: Point2<f64>, a2: Point2<f64>, b1: Point2<f64>, b2: Point2<f64>| -> bool {
        let orient =
            |p: Point2<f64>, q: Point2<f64>, r: Point2<f64>| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
        let o1 = orient(a1, a2, b1);
        let o2 = orient(a1, a2, b2);
        let o3 = orient(b1, b2, a1);
        let o4 = orient(b1, b2, a2);
        if (o1 * o2 < -1e-12) && (o3 * o4 < -1e-12) {
            return true;
        }
        // Also forbid passing within eps of an interior segment endpoint (excluding exact bridge endpoints)
        let ab = a2 - a1;
        let ab2 = ab.norm_squared();
        if ab2 > 1e-18 {
            for &pt in &[b1, b2] {
                if (pt - a1).norm_squared() < 1e-16 || (pt - a2).norm_squared() < 1e-16 {
                    continue;
                }
                let t = (pt - a1).dot(&ab) / ab2;
                if t > -1e-9 && t < 1.0 + 1e-9 {
                    let proj = a1 + ab * t.clamp(0.0, 1.0);
                    if (pt - proj).norm_squared() < 1e-12 {
                        return true;
                    }
                }
            }
        }
        false
    };

    for hole_idx in 0..valid_holes.len() {
        let hole = &valid_holes[hole_idx];
        let n_out = outer.len();
        let n_hole = hole.len();

        // Try rightmost vertex of hole first; if blocked by nested/nearby geometry, try other hole vertices.
        let mut h_order: Vec<usize> = (0..n_hole).collect();
        h_order.sort_by(|&a, &b| hole[b].x.partial_cmp(&hole[a].x).unwrap_or(std::cmp::Ordering::Equal));

        let mut chosen: Option<(usize, usize, f64)> = None;
        for &m_idx in &h_order {
            let m_pt = hole[m_idx];
            let h_prev = hole[(m_idx + n_hole - 1) % n_hole];
            let h_next = hole[(m_idx + 1) % n_hole];

            let mut best_o = 0usize;
            let mut best_score = f64::INFINITY;
            for (oi, op) in outer.iter().enumerate() {
                let d = (*op - m_pt).norm();
                if d < 1e-9 {
                    continue;
                }
                let o_prev = outer[(oi + n_out - 1) % n_out];
                let o_next = outer[(oi + 1) % n_out];

                // Both ends must stay inside local interior cone (critical when bridge vertices repeat in outer)
                if !in_polygon_interior_cone(h_prev, m_pt, h_next, *op)
                    || !in_polygon_interior_cone(o_prev, *op, o_next, m_pt)
                {
                    continue;
                }

                let mut blocked = false;
                for k in 0..n_out {
                    let k2 = (k + 1) % n_out;
                    if k == oi || k2 == oi {
                        continue;
                    }
                    if segs_intersect_or_graze(m_pt, *op, outer[k], outer[k2]) {
                        blocked = true;
                        break;
                    }
                }
                if !blocked {
                    for k in 0..n_hole {
                        let k2 = (k + 1) % n_hole;
                        if k == m_idx || k2 == m_idx {
                            continue;
                        }
                        if segs_intersect_or_graze(m_pt, *op, hole[k], hole[k2]) {
                            blocked = true;
                            break;
                        }
                    }
                }
                if !blocked {
                    for other_hole in &valid_holes[(hole_idx + 1)..] {
                        let no = other_hole.len();
                        for k in 0..no {
                            if segs_intersect_or_graze(m_pt, *op, other_hole[k], other_hole[(k + 1) % no]) {
                                blocked = true;
                                break;
                            }
                        }
                        if blocked {
                            break;
                        }
                    }
                }
                let mut collinear_penalty = 0.0;
                if !blocked {
                    let d_vec = *op - m_pt;
                    let is_collinear = |p1: Point2<f64>, p2: Point2<f64>| {
                        let e = p2 - p1;
                        let denom = d_vec.norm() * e.norm();
                        denom > 1e-12 && (d_vec.x * e.y - d_vec.y * e.x).abs() / denom < 1e-3
                    };
                    if is_collinear(m_pt, h_prev)
                        || is_collinear(m_pt, h_next)
                        || is_collinear(*op, o_prev)
                        || is_collinear(*op, o_next)
                    {
                        collinear_penalty = 1e3;
                    }
                }
                let penalty = if blocked {
                    1e6
                } else if op.x >= m_pt.x - 1e-6 {
                    collinear_penalty
                } else {
                    1e4 + collinear_penalty
                };
                let score = d + penalty;
                if score < best_score {
                    best_score = score;
                    best_o = oi;
                }
            }
            if best_score < 1e6 {
                chosen = Some((m_idx, best_o, best_score));
                break;
            }
            if chosen.as_ref().is_none_or(|c| best_score < c.2) {
                chosen = Some((m_idx, best_o, best_score));
            }
        }

        let (m_idx, best_o, _) = chosen.unwrap_or((0, 0, 0.0));
        let mut merged = Vec::with_capacity(outer.len() + hole.len() + 2);
        for (i, pt) in outer.iter().enumerate() {
            merged.push(*pt);
            if i == best_o {
                for k in 0..=hole.len() {
                    merged.push(hole[(m_idx + k) % hole.len()]);
                }
                merged.push(*pt);
            }
        }
        outer = merged;
    }

    outer
}

/// 2D ear-clipping triangulation returning index triples into `poly`.
///
/// ## Complexity (WP-K11 / M20)
///
/// The historical implementation rescanned *every* active vertex for containment once per
/// candidate ear, i.e. `O(m^2)` work per ear and `O(m^3)` for the polygon. A drilled plate's face
/// is a rectangle with `k` bridged circular holes, so `m` grows with the hole count and the
/// factorial-ish growth made one face take hundreds of milliseconds. This version keeps the exact
/// same predicate and - crucially - the exact same "best quality ear" choice, but answers the
/// containment question through a uniform grid over the active vertices: the grid build is
/// `O(m)`, and for a candidate ear only the vertices inside the triangle's bounding box are
/// tested. The chosen ear is therefore bit-identical to the historical one (the predicate is
/// unchanged), which is why every existing mesh/volume expectation stays valid.
fn ear_clip_2d(poly: &[Point2<f64>]) -> Vec<[usize; 3]> {
    let n = poly.len();
    if n < 3 {
        return vec![];
    }
    // WP-K11 (M20): static uniform grid over the polygon vertices. The historical implementation
    // rebuilt nothing but rescanned every active vertex for containment once per candidate ear,
    // i.e. O(m^3) for the polygon. A drilled plate's face is a rectangle with `k` bridged circular
    // holes, so `m` grows with the hole count and one face took hundreds of milliseconds. This
    // version keeps the exact same predicate and the exact same "best quality ear" choice (so the
    // produced triangles are unchanged), but answers the containment question from the grid: only
    // vertices whose cell overlaps the candidate triangle's bounding box are tested, and retired
    // vertices are skipped through `alive`. A vertex inside a triangle always lies inside its
    // bounding box, so the predicate outcome is identical.
    let (mut xmin, mut ymin) = (f64::INFINITY, f64::INFINITY);
    let (mut xmax, mut ymax) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in poly {
        xmin = xmin.min(p.x);
        ymin = ymin.min(p.y);
        xmax = xmax.max(p.x);
        ymax = ymax.max(p.y);
    }
    let span = (xmax - xmin).max(ymax - ymin).max(1e-12);
    let nbins = ((n as f64).sqrt().ceil() as usize).clamp(1, 64);
    let cell = (span / nbins as f64).max(1e-12);
    let gx = ((xmax - xmin) / cell).floor() as i32 + 1;
    let gy = ((ymax - ymin) / cell).floor() as i32 + 1;
    let to_cell = |p: Point2<f64>| -> (i32, i32) {
        (
            (((p.x - xmin) / cell).floor() as i32).clamp(0, gx - 1),
            (((p.y - ymin) / cell).floor() as i32).clamp(0, gy - 1),
        )
    };
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, p) in poly.iter().enumerate() {
        grid.entry(to_cell(*p)).or_default().push(i);
    }
    let mut alive = vec![true; n];
    let mut active: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n.saturating_sub(2));
    let mut guard = 0usize;

    while active.len() > 3 && guard < n * n + 16 {
        guard += 1;
        let m = active.len();
        let active_snapshot: Vec<usize> = active.clone();
        let mut best_ear: Option<(usize, f64)> = None;
        for idx in 0..m {
            let i_prev = active_snapshot[(idx + m - 1) % m];
            let i_curr = active_snapshot[idx];
            let i_next = active_snapshot[(idx + 1) % m];
            let a = poly[i_prev];
            let b = poly[i_curr];
            let c = poly[i_next];
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross <= 1e-15 {
                continue;
            }
            // Any vertex that can satisfy `point_in_or_on_tri_2d` lies in the triangle's bbox.
            let (tx0, ty0) = (a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y));
            let (tx1, ty1) = (a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y));
            let (cx0, cy0) = to_cell(Point2::new(tx0, ty0));
            let (cx1, cy1) = to_cell(Point2::new(tx1, ty1));
            let mut has_inside = false;
            'cells: for cx in cx0..=cx1 {
                for cy in cy0..=cy1 {
                    if let Some(bucket) = grid.get(&(cx, cy)) {
                        for &other_i in bucket {
                            if !alive[other_i] || other_i == i_prev || other_i == i_curr || other_i == i_next {
                                continue;
                            }
                            let p = poly[other_i];
                            if (p - a).norm_squared() < 1e-18
                                || (p - b).norm_squared() < 1e-18
                                || (p - c).norm_squared() < 1e-18
                            {
                                continue;
                            }
                            if point_in_or_on_tri_2d(p, a, b, c) {
                                has_inside = true;
                                break 'cells;
                            }
                        }
                    }
                }
            }
            if !has_inside {
                let perim2 = ((b - a).norm_squared() + (c - b).norm_squared() + (a - c).norm_squared()).max(1e-18);
                let quality = cross / perim2;
                if best_ear.as_ref().is_none_or(|&(_, q)| quality > q) {
                    best_ear = Some((idx, quality));
                }
            }
        }
        if let Some((idx, _)) = best_ear {
            let i_prev = active_snapshot[(idx + m - 1) % m];
            let i_curr = active_snapshot[idx];
            let i_next = active_snapshot[(idx + 1) % m];
            tris.push([i_prev, i_curr, i_next]);
            alive[i_curr] = false;
            active.remove(idx);
        } else {
            // Degenerate bridge fallback: accept smallest positive-area ear
            let mut best = None;
            let mut best_area = f64::INFINITY;
            for idx in 0..m {
                let i_prev = active[(idx + m - 1) % m];
                let i_curr = active[idx];
                let i_next = active[(idx + 1) % m];
                let a = poly[i_prev];
                let b = poly[i_curr];
                let c = poly[i_next];
                let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if cross > 0.0 && cross < best_area {
                    best_area = cross;
                    best = Some(idx);
                }
            }
            if let Some(idx) = best {
                let i_prev = active[(idx + m - 1) % m];
                let i_curr = active[idx];
                let i_next = active[(idx + 1) % m];
                tris.push([i_prev, i_curr, i_next]);
                alive[i_curr] = false;
                active.remove(idx);
            } else {
                break;
            }
        }
    }
    if active.len() == 3 {
        tris.push([active[0], active[1], active[2]]);
    }
    tris
}

fn point_in_or_on_tri_2d(p: Point2<f64>, a: Point2<f64>, b: Point2<f64>, c: Point2<f64>) -> bool {
    let l1 = (b - a).norm().max(1e-12);
    let l2 = (c - b).norm().max(1e-12);
    let l3 = (a - c).norm().max(1e-12);
    let d1 = ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / l1;
    let d2 = ((c.x - b.x) * (p.y - b.y) - (c.y - b.y) * (p.x - b.x)) / l2;
    let d3 = ((a.x - c.x) * (p.y - c.y) - (a.y - c.y) * (p.x - c.x)) / l3;
    d1 >= -1e-9 && d2 >= -1e-9 && d3 >= -1e-9
}

fn orient_2d(a: Point2<f64>, b: Point2<f64>, c: Point2<f64>) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn in_circle_2d_ccw(a: Point2<f64>, b: Point2<f64>, c: Point2<f64>, d: Point2<f64>) -> f64 {
    let ax = a.x - d.x;
    let ay = a.y - d.y;
    let bx = b.x - d.x;
    let by = b.y - d.y;
    let cx = c.x - d.x;
    let cy = c.y - d.y;
    let ap = ax * ax + ay * ay;
    let bp = bx * bx + by * by;
    let cp = cx * cx + cy * cy;
    ap * (bx * cy - cx * by) - bp * (ax * cy - cx * ay) + cp * (ax * by - bx * ay)
}

/// Insert interior Steiner grid points strictly inside existing CCW 2D triangles so curved
/// trimmed patches resolve surface curvature without splitting any boundary edge.
fn insert_interior_steiner_grid_2d(
    unique_pts: &mut Vec<Point2<f64>>,
    tris: &mut Vec<[usize; 3]>,
    nu: usize,
    nv: usize,
) {
    if nu == 0 || nv == 0 || tris.is_empty() {
        return;
    }
    let (mut xmin, mut xmax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for pt in unique_pts.iter() {
        xmin = xmin.min(pt.x);
        xmax = xmax.max(pt.x);
        ymin = ymin.min(pt.y);
        ymax = ymax.max(pt.y);
    }
    let span_x = xmax - xmin;
    let span_y = ymax - ymin;
    if span_x <= 1e-6 || span_y <= 1e-6 {
        return;
    }
    for ix in 1..=nu {
        let px = xmin + span_x * (ix as f64) / ((nu + 1) as f64);
        for iy in 1..=nv {
            let py = ymin + span_y * (iy as f64) / ((nv + 1) as f64);
            let p = Point2::new(px, py);
            let hit_ti = tris.iter().position(|&[a, b, c]| {
                let (pa, pb, pc) = (unique_pts[a], unique_pts[b], unique_pts[c]);
                let la = (pb - pa).norm();
                let lb = (pc - pb).norm();
                let lc = (pa - pc).norm();
                la > 1e-9
                    && lb > 1e-9
                    && lc > 1e-9
                    && orient_2d(pa, pb, p) / la > (0.02 * la).clamp(1e-5, 0.1)
                    && orient_2d(pb, pc, p) / lb > (0.02 * lb).clamp(1e-5, 0.1)
                    && orient_2d(pc, pa, p) / lc > (0.02 * lc).clamp(1e-5, 0.1)
            });
            if let Some(ti) = hit_ti {
                let [a, b, c] = tris[ti];
                let ip = unique_pts.len();
                unique_pts.push(p);
                tris[ti] = [a, b, ip];
                tris.push([b, c, ip]);
                tris.push([c, a, ip]);
            }
        }
    }
}

/// Deduplicate bridge endpoints in `poly` and apply Lawson constrained Delaunay edge flips
/// on non-boundary (bridge & interior) edges so curved patches and narrow corridors avoid
/// long chord slivers.
fn constrained_delaunay_flip_2d(
    poly: &[Point2<f64>],
    raw_tris: Vec<[usize; 3]>,
    interior_grid: Option<(usize, usize)>,
) -> (Vec<Point2<f64>>, Vec<[usize; 3]>) {
    let n = poly.len();
    if n < 3 || raw_tris.is_empty() {
        return (poly.to_vec(), raw_tris);
    }

    // Canonicalize coincident 2D vertices (bridge endpoints O1/O2, M1/M2).
    let mut unique_pts: Vec<Point2<f64>> = Vec::with_capacity(n);
    let mut canon = vec![0usize; n];
    for (i, &pt) in poly.iter().enumerate() {
        if let Some(idx) = unique_pts
            .iter()
            .position(|p| (p.x - pt.x).powi(2) + (p.y - pt.y).powi(2) < 1e-20)
        {
            canon[i] = idx;
        } else {
            canon[i] = unique_pts.len();
            unique_pts.push(pt);
        }
    }

    // Edges whose net directed multiplicity is 0 (appears forward and backward as a bridge) are
    // unconstrained interior diagonals; true outer/hole boundary edges remain constrained.
    let mut dir_edge_net: HashMap<(usize, usize), i32> = HashMap::new();
    for i in 0..n {
        let u = canon[i];
        let v = canon[(i + 1) % n];
        if u == v {
            continue;
        }
        if u < v {
            *dir_edge_net.entry((u, v)).or_insert(0) += 1;
        } else {
            *dir_edge_net.entry((v, u)).or_insert(0) -= 1;
        }
    }
    let is_constrained = |u: usize, v: usize| -> bool {
        let key = if u < v { (u, v) } else { (v, u) };
        dir_edge_net.get(&key).copied().unwrap_or(0) != 0
    };

    let mut tris: Vec<[usize; 3]> = raw_tris
        .into_iter()
        .filter_map(|[ia, ib, ic]| {
            let (a, b, c) = (canon[ia], canon[ib], canon[ic]);
            if a == b || b == c || c == a {
                return None;
            }
            let cross = orient_2d(unique_pts[a], unique_pts[b], unique_pts[c]);
            if cross > 1e-13 {
                Some([a, b, c])
            } else if cross < -1e-13 {
                Some([a, c, b])
            } else {
                None
            }
        })
        .collect();

    if let Some((nu, nv)) = interior_grid {
        insert_interior_steiner_grid_2d(&mut unique_pts, &mut tris, nu, nv);
    }

    let max_passes = tris.len().clamp(8, 64);
    for _pass in 0..max_passes {
        let mut flipped_any = false;
        let mut edge_to_tris: std::collections::BTreeMap<(usize, usize), Vec<(usize, usize)>> =
            std::collections::BTreeMap::new();
        for (ti, t) in tris.iter().enumerate() {
            for k in 0..3 {
                let u = t[k];
                let v = t[(k + 1) % 3];
                let w = t[(k + 2) % 3];
                let key = if u < v { (u, v) } else { (v, u) };
                edge_to_tris.entry(key).or_default().push((ti, w));
            }
        }
        let mut locked_tri = vec![false; tris.len()];
        for (&(u, v), adj) in &edge_to_tris {
            if adj.len() != 2 || is_constrained(u, v) {
                continue;
            }
            let (t1_idx, w1) = adj[0];
            let (t2_idx, w2) = adj[1];
            if t1_idx == t2_idx || locked_tri[t1_idx] || locked_tri[t2_idx] || w1 == w2 {
                continue;
            }
            let new_key = if w1 < w2 { (w1, w2) } else { (w2, w1) };
            if edge_to_tris.contains_key(&new_key) {
                continue;
            }

            // Determine directed edge order in t1: either u->v->w1 or v->u->w1.
            let t1 = tris[t1_idx];
            let u_then_v = (t1[0] == u && t1[1] == v) || (t1[1] == u && t1[2] == v) || (t1[2] == u && t1[0] == v);
            let (a, b) = if u_then_v { (u, v) } else { (v, u) };
            // t1 is CCW (a, b, w1); t2 must cross b->a (b, a, w2).
            let o_t1 = orient_2d(unique_pts[a], unique_pts[b], unique_pts[w1]);
            let o_t2 = orient_2d(unique_pts[b], unique_pts[a], unique_pts[w2]);
            if o_t1 <= 1e-13 || o_t2 <= 1e-13 {
                continue;
            }
            // Verify convexity of quad (a, w2, b, w1)
            let o_new1 = orient_2d(unique_pts[a], unique_pts[w2], unique_pts[w1]);
            let o_new2 = orient_2d(unique_pts[b], unique_pts[w1], unique_pts[w2]);
            if o_new1 <= 1e-12 || o_new2 <= 1e-12 {
                continue;
            }
            let scale2 = ((unique_pts[b] - unique_pts[a]).norm_squared()
                + (unique_pts[w1] - unique_pts[w2]).norm_squared())
            .max(1e-12);
            if in_circle_2d_ccw(unique_pts[a], unique_pts[b], unique_pts[w1], unique_pts[w2]) > 1e-10 * scale2 * scale2
            {
                tris[t1_idx] = [a, w2, w1];
                tris[t2_idx] = [b, w1, w2];
                locked_tri[t1_idx] = true;
                locked_tri[t2_idx] = true;
                flipped_any = true;
            }
        }
        if !flipped_any {
            break;
        }
    }

    (unique_pts, tris)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct QPt(i64, i64, i64);

impl QPt {
    fn from_p3(p: Point3<f64>) -> Self {
        const S: f64 = 10_000.0; // 1e-4 mm grid matching brep.rs VERTEX_WELD_TOL_MM
        Self(
            (p.x * S).floor() as i64,
            (p.y * S).floor() as i64,
            (p.z * S).floor() as i64,
        )
    }
}

fn plane_loop_signed_area_exact(
    placement: &crate::exact_brep::Axis2Placement3D,
    lp: &crate::exact_brep::TopoLoop,
    edges: &std::collections::BTreeMap<u32, TopoEdge>,
) -> f64 {
    // 3-point Gauss-Legendre on [-1, 1]
    const GL_X: [f64; 3] = [-0.7745966692414834, 0.0, 0.7745966692414834];
    const GL_W: [f64; 3] = [5.0 / 9.0, 8.0 / 9.0, 5.0 / 9.0];
    let ax_x = placement.ref_direction_x;
    let ax_y = placement.axis_y();
    let origin = placement.location.coords;
    let mut area2 = 0.0_f64;

    for ce in &lp.coedges {
        let Some(edge) = edges.get(&ce.edge_id) else {
            continue;
        };
        let forward = (ce.orientation == edge.same_sense) == lp.orientation;
        let (t0, t1) = if forward {
            (edge.t_start, edge.t_end)
        } else {
            (edge.t_end, edge.t_start)
        };
        let n_sub = match edge.curve_3d {
            ExactCurve3D::Line { .. } => 1usize,
            _ => 16usize,
        };
        let dt_sub = (t1 - t0) / (n_sub as f64);
        for s in 0..n_sub {
            let a = t0 + (s as f64) * dt_sub;
            let b = a + dt_sub;
            let mid = 0.5 * (a + b);
            let half = 0.5 * (b - a);
            for gp in 0..3 {
                let t = mid + half * GL_X[gp];
                let (p, d) = edge.curve_3d.evaluate_d1(t);
                let rel = p.coords - origin;
                let u = rel.dot(&ax_x);
                let v = rel.dot(&ax_y);
                let du = d.dot(&ax_x);
                let dv = d.dot(&ax_y);
                area2 += half * GL_W[gp] * (u * dv - v * du);
            }
        }
    }
    0.5 * area2
}

fn gauss_curved_uv_tri_volume(surf: &ExactSurface3D, uv0: Point2<f64>, uv1: Point2<f64>, uv2: Point2<f64>) -> f64 {
    // 7-point degree-5 Dunavant/Gauss quadrature on reference triangle
    const A1: f64 = 0.10128650732345633; // (6 - sqrt(15)) / 21
    const B1: f64 = 0.7974269853530873; // (9 + 2*sqrt(15)) / 21
    const A2: f64 = 0.47014206410511505; // (6 + sqrt(15)) / 21
    const B2: f64 = 0.05971587178976989; // (9 - 2*sqrt(15)) / 21
    const W1: f64 = 0.12593918054482717; // (155 - sqrt(15)) / 1200
    const W2: f64 = 0.13239415278850616; // (155 + sqrt(15)) / 1200
    const QP: [([f64; 3], f64); 7] = [
        ([1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0], 0.225),
        ([B1, A1, A1], W1),
        ([A1, B1, A1], W1),
        ([A1, A1, B1], W1),
        ([B2, A2, A2], W2),
        ([A2, B2, A2], W2),
        ([A2, A2, B2], W2),
    ];

    let uv_det = (uv1.x - uv0.x) * (uv2.y - uv0.y) - (uv1.y - uv0.y) * (uv2.x - uv0.x);
    if uv_det.abs() < 1e-18 {
        return 0.0;
    }
    let mut sum = 0.0;
    for ([l0, l1, l2], w) in QP {
        let u = l0 * uv0.x + l1 * uv1.x + l2 * uv2.x;
        let v = l0 * uv0.y + l1 * uv1.y + l2 * uv2.y;
        let (p, su, sv, _) = surf.evaluate_d1(u, v);
        sum += w * p.coords.dot(&su.cross(&sv));
    }
    (1.0 / 6.0) * uv_det * sum
}

fn rect_grid_dims_for_surface(
    surf: &ExactSurface3D,
    poly_uv: &[Point2<f64>],
    chord_tol: Option<f64>,
) -> (usize, usize) {
    let (mut u0, mut u1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in poly_uv {
        u0 = u0.min(p.x);
        u1 = u1.max(p.x);
        v0 = v0.min(p.y);
        v1 = v1.max(p.y);
    }
    let du = (u1 - u0).abs();
    let dv = (v1 - v0).abs();
    match surf {
        ExactSurface3D::BSplineSurfaceWithKnots {
            u_unique_knots,
            v_unique_knots,
            ..
        } => {
            let nu = (u_unique_knots.len() * 3).clamp(24, 48);
            let nv = (v_unique_knots.len() * 2).clamp(36, 48);
            match chord_tol {
                // With a chord tolerance configured the grid is derived from the surface's own
                // curvature instead of scaling the historical fixed grid (A07): a direction that
                // is straight (a ruled strip) needs 2 steps while a curved direction may need
                // thousands, and blindly multiplying the fixed 24x36 grid would explode the
                // triangle count without ever meeting a tight volume-consistency tolerance (A06).
                Some(tol) => {
                    let nu_t = direction_chord_segments(surf, true, u0, u1, v0, v1, tol);
                    let nv_t = direction_chord_segments(surf, false, v0, v1, u0, u1, tol);
                    (nu_t, nv_t)
                }
                None => (nu, nv),
            }
        }
        ExactSurface3D::Toroidal { .. } => {
            let nu = ((du / std::f64::consts::FRAC_PI_4) * 12.0).ceil().clamp(16.0, 48.0) as usize;
            let nv = ((dv / std::f64::consts::TAU) * 40.0).ceil().clamp(24.0, 48.0) as usize;
            (nu, nv)
        }
        ExactSurface3D::Spherical { .. } => (40, 24),
        ExactSurface3D::Cylindrical { radius, .. } | ExactSurface3D::Conical { radius, .. } => {
            // The structured sleeve grid's u columns must coincide with the circle chords sampled
            // along the face boundary (both use the same arc-length step), otherwise the two faces
            // sharing the seam produce T-junctions. Apply the same tolerance rule to both.
            let nu = match chord_tol {
                Some(tol) => arc_segments_for_tolerance(radius.abs(), du, tol),
                None => ((du / std::f64::consts::TAU) * 40.0).round().clamp(12.0, 40.0) as usize,
            };
            (nu, 1)
        }
        ExactSurface3D::Plane { .. } => (8, 8),
    }
}

/// Choose interior Steiner grid dimensions `(nu, nv)` for trimmed curved surfaces.
fn compute_interior_steiner_dims(surface: &ExactSurface3D, outer_in: &[Point2<f64>]) -> Option<(usize, usize)> {
    if matches!(surface, ExactSurface3D::Plane { .. }) || outer_in.is_empty() {
        return None;
    }
    let (mut umin, mut umax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut vmin, mut vmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in outer_in {
        umin = umin.min(p.x);
        umax = umax.max(p.x);
        vmin = vmin.min(p.y);
        vmax = vmax.max(p.y);
    }
    let du = (umax - umin).abs();
    let dv = (vmax - vmin).abs();
    match surface {
        ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } => {
            if du > 0.25 {
                let nu = ((du / std::f64::consts::TAU) * 32.0).ceil().clamp(4.0, 48.0) as usize;
                let nv = (dv / 60.0).ceil().clamp(3.0, 8.0) as usize;
                Some((nu, nv))
            } else {
                None
            }
        }
        ExactSurface3D::Spherical { .. } | ExactSurface3D::Toroidal { .. } => Some((16, 8)),
        ExactSurface3D::BSplineSurfaceWithKnots { .. } => Some((16, 12)),
        ExactSurface3D::Plane { .. } => None,
    }
}

/// Build a quantized `(u, v) -> Point3` lookup from exact boundary edge curves and vertices.
fn build_boundary_p3_map(
    outer_uv: &[Point2<f64>],
    outer_p3: &[Point3<f64>],
    inner_uvs: &[Vec<Point2<f64>>],
    inner_p3s: &[Vec<Point3<f64>>],
) -> HashMap<(i64, i64), (Point2<f64>, Point3<f64>)> {
    let mut map = HashMap::new();
    let mut insert_loop = |uvs: &[Point2<f64>], p3s: &[Point3<f64>]| {
        for (&uv, &p3) in uvs.iter().zip(p3s.iter()) {
            let qx = (uv.x * 1e7).round() as i64;
            let qy = (uv.y * 1e7).round() as i64;
            map.entry((qx, qy)).or_insert((uv, p3));
        }
    };
    insert_loop(outer_uv, outer_p3);
    for (h_uv, h_p3) in inner_uvs.iter().zip(inner_p3s.iter()) {
        insert_loop(h_uv, h_p3);
    }
    map
}

/// Look up an exact boundary 3D point matching `uv` within `1e-8` in UV space.
fn lookup_boundary_p3(map: &HashMap<(i64, i64), (Point2<f64>, Point3<f64>)>, uv: Point2<f64>) -> Option<Point3<f64>> {
    let qx = (uv.x * 1e7).round() as i64;
    let qy = (uv.y * 1e7).round() as i64;
    for dx in -1..=1 {
        for dy in -1..=1 {
            if let Some(&(buv, bp3)) = map.get(&(qx + dx, qy + dy)) {
                if (uv - buv).norm_squared() < 1e-16 {
                    return Some(bp3);
                }
            }
        }
    }
    None
}

/// Chord (sagitta) tolerance used when triangulating analytic exact faces.
///
/// A tessellation is only a *representation* of the analytic solid, so every triangle must stay
/// within a stated chord tolerance of the surface it approximates. Downstream assembly checks
/// (clash / interference narrow phase) run on these triangles, so a face triangulated with
/// arbitrarily long chords invents material that the analytic solid does not have: the front
/// MacPherson strut bore (R25.0, 1.5 mm radial clearance to the R23.5 damper tube) was
/// triangulated with chords sagging up to 2.65 mm into the bore, which turned a legitimate
/// 1.5 mm clearance into a false 0.54 mm interference. 0.05 mm keeps the whole mesh far
/// inside the tightest modelled clearance while adding only a few thousand triangles.
pub const EXACT_TESSELLATION_CHORD_TOL_MM: f64 = 0.05;

/// Hard ceiling on the number of chords a single curved edge / face row may be split into.
///
/// A tolerance far below the model's curvature radius (e.g. a 1e-6 mm chord bound on a
/// R500 bore) would otherwise demand tens of thousands of segments per circle. The cap keeps
/// the tessellation finite; the achieved chord deviation is *measured* (see
/// [`FacetToleranceReport::measured_max_chord_deviation_mm`]) so a capped tessellation reports
/// the tolerance it really met instead of silently claiming the requested one.
pub const MAX_FACET_SEGMENTS_PER_CURVE: usize = 16_384;

/// Configurable chord (sagitta) tolerance for the delivered tessellation (register A07).
///
/// The historical kernel subdivided every circular edge into a fixed 40 chords regardless of
/// radius, so a R500 bore left a 1.54 mm sagitta while a R5 bore was 64x finer than needed.
/// A tolerance-driven subdivision makes the delivered mesh's deviation from the analytic
/// surface an explicit, configurable quantity; the default keeps the documented 0.05 mm bound
/// that the assembly/interference checks were validated against.
///
/// "Tolerance" here is a **max chord deviation**: every chord of the delivered mesh may leave
/// the analytic surface by at most `chord_tol_mm`. The achieved deviation is measured after
/// tessellation and reported in [`FacetToleranceReport`]; a caller that sets a tolerance can
/// verify `measured_max_chord_deviation_mm <= chord_tol_mm` (or see it violated, never hidden).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacetTolerance {
    /// Maximum allowed chord (sagitta) deviation in mm. Must be finite and > 0.
    pub chord_tol_mm: f64,
}

impl Default for FacetTolerance {
    fn default() -> Self {
        Self {
            chord_tol_mm: EXACT_TESSELLATION_CHORD_TOL_MM,
        }
    }
}

impl FacetTolerance {
    /// Validate a requested chord tolerance (finite, strictly positive).
    pub fn new(chord_tol_mm: f64) -> Result<Self, String> {
        if !chord_tol_mm.is_finite() || chord_tol_mm <= 0.0 {
            return Err(format!(
                "facet chord tolerance must be finite and > 0 mm, got {chord_tol_mm}"
            ));
        }
        Ok(Self { chord_tol_mm })
    }
}

/// What one tolerance-driven tessellation actually delivered (register A07).
///
/// The report travels with the mesh it describes, so a snapshot / delivery bundle can state the
/// chord bound the triangles were generated for *and* the deviation that was measured afterwards
/// on the real triangles. A product that only echoed the requested tolerance would be reporting an
/// intention; these fields report the result.
#[derive(Debug, Clone, PartialEq)]
pub struct FacetToleranceReport {
    /// The chord tolerance the caller asked for, in mm.
    pub requested_chord_tol_mm: f64,
    /// The chord bound the sampler/refiner actually used, in mm. Equal to the request unless the
    /// per-curve segment cap ([`MAX_FACET_SEGMENTS_PER_CURVE`]) was hit.
    pub applied_chord_tol_mm: f64,
    /// Maximum chord deviation measured on the produced triangles, in mm.
    pub measured_max_chord_deviation_mm: f64,
    /// Number of triangles in the delivered mesh.
    pub triangle_count: usize,
    /// Volume of the delivered mesh (divergence integral `sum dot(v0, cross(v1, v2)) / 6`), mm^3.
    pub tessellated_volume_mm3: f64,
    /// The analytic volume of the exact B-Rep the mesh represents, mm^3. This is the authority
    /// (A06): if the mesh is a faithful representation the two volumes agree up to the stated
    /// chord tolerance.
    pub analytic_volume_mm3: f64,
    /// Relative volume difference `|tessellated - analytic| / |analytic|` (0.0 when the analytic
    /// volume is unavailable, e.g. a mesh-only solid).
    pub volume_rel_error: f64,
    /// Number of faces that are not planar (the faces the chord tolerance applies to).
    pub curved_face_count: usize,
}

impl FacetToleranceReport {
    /// True when the delivered mesh really stayed within the requested chord deviation.
    pub fn within_requested_tolerance(&self) -> bool {
        self.measured_max_chord_deviation_mm.is_finite()
            && self.measured_max_chord_deviation_mm <= self.requested_chord_tol_mm * (1.0 + 1e-9) + 1e-12
    }
}

/// Number of chords to split an arc of `sweep_rad` on a circle of `radius` into so the sagitta
/// `R * (1 - cos(d_theta / 2))` stays within `chord_tol_mm`.
///
/// Never returns fewer than the historical fixed 40 segments: the default 0.05 mm tolerance is
/// *looser* than what 40 chords already achieve on small radii, and dropping to e.g. 8 chords
/// would be a fidelity regression even though it technically satisfies a 0.05 mm bound. The
/// effective deviation is measured and reported, so this floor is visible, not hidden.
fn arc_segments_for_tolerance(radius: f64, sweep_rad: f64, chord_tol_mm: f64) -> usize {
    const HISTORICAL_FIXED_SEGMENTS: usize = 40;
    if !radius.is_finite()
        || radius <= 0.0
        || !sweep_rad.is_finite()
        || sweep_rad <= 0.0
        || !chord_tol_mm.is_finite()
        || chord_tol_mm <= 0.0
    {
        return HISTORICAL_FIXED_SEGMENTS;
    }
    let ratio = (1.0 - chord_tol_mm / radius).clamp(-1.0, 1.0);
    let d_theta = 2.0 * ratio.acos();
    if !d_theta.is_finite() || d_theta <= 1e-12 {
        return MAX_FACET_SEGMENTS_PER_CURVE;
    }
    let derived = (sweep_rad / d_theta).ceil();
    let derived = if derived.is_finite() {
        derived as usize
    } else {
        MAX_FACET_SEGMENTS_PER_CURVE
    };
    derived.clamp(HISTORICAL_FIXED_SEGMENTS, MAX_FACET_SEGMENTS_PER_CURVE)
}

/// Divergence-integral volume of a triangle mesh: `sum dot(v0, cross(v1, v2)) / 6`.
///
/// This is the *independent* volume channel the delivery gate compares against the analytic
/// volume (register A06): it only looks at the shipped triangles, so a mesh that no longer
/// represents the B-Rep cannot inherit the B-Rep's reported volume by construction.
pub fn mesh_divergence_volume(vertices: &[[f64; 3]], triangles: &[[usize; 3]]) -> f64 {
    let mut six_vol = 0.0_f64;
    for t in triangles {
        let (Some(a), Some(b), Some(c)) = (vertices.get(t[0]), vertices.get(t[1]), vertices.get(t[2])) else {
            continue;
        };
        six_vol += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    six_vol / 6.0
}

/// Estimate, for one parametric direction, how many grid steps a surface needs so the chord
/// deviation along that direction stays within `chord_tol_mm`.
///
/// The estimator probes 8 chords across the patch (and 5 cuts across the other direction), measures
/// the actual midpoint deviation of each chord from the surface, and then scales with the
/// quadratic sagitta law (`deviation ∝ step^2`) plus a 1.25 safety factor. A direction with no
/// curvature (a ruled loft direction) returns the minimum of 2.
fn direction_chord_segments(
    surf: &ExactSurface3D,
    along_u: bool,
    lo: f64,
    hi: f64,
    other_lo: f64,
    other_hi: f64,
    chord_tol_mm: f64,
) -> usize {
    const PROBE_STEPS: usize = 8;
    const CROSS_SAMPLES: usize = 5;
    if !chord_tol_mm.is_finite() || chord_tol_mm <= 0.0 || !lo.is_finite() || !hi.is_finite() || (hi - lo).abs() < 1e-12
    {
        return 2;
    }
    let span = hi - lo;
    let mut worst_dev = 0.0_f64;
    for cross in 0..CROSS_SAMPLES {
        let cross_t = other_lo + (other_hi - other_lo) * (cross as f64 / (CROSS_SAMPLES - 1) as f64);
        for i in 0..PROBE_STEPS {
            let a = lo + span * (i as f64 / PROBE_STEPS as f64);
            let b = lo + span * ((i + 1) as f64 / PROBE_STEPS as f64);
            let mid = 0.5 * (a + b);
            let pa = if along_u {
                surf.evaluate_d1(a, cross_t).0
            } else {
                surf.evaluate_d1(cross_t, a).0
            };
            let pb = if along_u {
                surf.evaluate_d1(b, cross_t).0
            } else {
                surf.evaluate_d1(cross_t, b).0
            };
            let pm = if along_u {
                surf.evaluate_d1(mid, cross_t).0
            } else {
                surf.evaluate_d1(cross_t, mid).0
            };
            let chord_mid = (pa.coords + pb.coords) * 0.5;
            let dev = (pm.coords - chord_mid).norm();
            if dev.is_finite() && dev > worst_dev {
                worst_dev = dev;
            }
        }
    }
    if worst_dev <= 0.0 {
        return 2;
    }
    // deviation scales with step^2: probe used span/8 per step.
    let needed = (PROBE_STEPS as f64) * (worst_dev / chord_tol_mm).sqrt() * 1.25;
    if !needed.is_finite() {
        return 2;
    }
    (needed.ceil() as usize).clamp(2, MAX_FACET_SEGMENTS_PER_CURVE)
}

/// Safety cap on the extra triangles a single face may gain from chord refinement, so a
/// pathological parametric surface can never explode the tessellation.
const EXACT_TESSELLATION_REFINE_TRI_CAP: usize = 40_000;

/// Canonical (order-independent) key for an undirected triangle edge.
#[inline]
fn undirected_edge_key(a: usize, b: usize) -> (usize, usize) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Refine a curved-face UV triangulation until every interior chord is within `tol_mm` of the
/// analytic surface.
///
/// The ear-clip/Steiner triangulation of a trimmed curved face is a *flat* UV polygon
/// triangulation: it is free to connect boundary or grid points that are far apart in parameter
/// space, and such a chord leaves the surface by its sagitta (`R*(1 - cos(Δu/2))`, 2.65 mm on the
/// R25 knuckle bore). Each pass measures the sagitta of every interior edge as the distance
/// between the 3D chord midpoint and the surface point at its radial projection, then bisects the
/// offending edges and re-triangulates the incident triangles conformingly (1/2/3 split edges ->
/// 2/3/4 sub-triangles, fan-ordered so orientation is preserved). Bisection quarters the sagitta
/// each pass and terminates in a handful of passes.
///
/// Only edges shared by exactly two triangles are split, so face *boundary* loops - and hence the
/// vertex sets shared with adjacent faces - are never touched: watertightness and 2-manifoldness
/// are preserved by construction.
fn refine_curved_triangles_to_chord_tolerance(
    surface: &ExactSurface3D,
    uv: &mut Vec<Point2<f64>>,
    p3: &mut Vec<Point3<f64>>,
    tris: &mut Vec<[usize; 3]>,
    tol_mm: f64,
) {
    if !(tol_mm.is_finite() && tol_mm > 0.0) {
        return;
    }
    let tau = std::f64::consts::TAU;
    for _pass in 0..8 {
        let mut edge_use: HashMap<(usize, usize), u32> = HashMap::with_capacity(tris.len() * 3);
        for t in tris.iter() {
            for k in 0..3 {
                *edge_use.entry(undirected_edge_key(t[k], t[(k + 1) % 3])).or_insert(0) += 1;
            }
        }

        // Bisect every interior edge whose chord still leaves the surface by more than `tol_mm`.
        //
        // The edge set comes from a `HashMap`, whose iteration order is randomised per instance.
        // Two things downstream depend on that order and neither may: the order in which the new
        // midpoint vertices are appended (i.e. the vertex numbering of the face) and, once
        // `EXACT_TESSELLATION_REFINE_TRI_CAP` is reached, *which* edges are still refined at all.
        // Sorting the keys by (a, b) makes the refinement a pure function of the triangulation.
        let mut split_of: HashMap<(usize, usize), usize> = HashMap::new();
        let mut edge_keys: Vec<(usize, usize)> = edge_use.keys().copied().collect();
        edge_keys.sort_unstable();
        for key in edge_keys {
            let count = edge_use[&key];
            if count != 2 {
                continue; // boundary (or non-manifold) edge: owned by the adjacent face too
            }
            if split_of.len() + tris.len() > EXACT_TESSELLATION_REFINE_TRI_CAP {
                break;
            }
            let (a, b) = key;
            if (uv[a] - uv[b]).norm() <= 1e-12 {
                continue;
            }
            let mid3d = Point3::from((p3[a].coords + p3[b].coords) * 0.5);
            let proj = project_point_to_uv(surface, mid3d);
            // Keep the periodic u branch continuous with the chord's own endpoints.
            let mut um = proj.x;
            let target_u = 0.5 * (uv[a].x + uv[b].x);
            while um - target_u > std::f64::consts::PI {
                um -= tau;
            }
            while um - target_u < -std::f64::consts::PI {
                um += tau;
            }
            let surf_mid = surface.evaluate_d1(um, proj.y).0;
            if !surf_mid
                .iter()
                .chain(std::iter::once(&um))
                .chain(std::iter::once(&proj.y))
                .all(|v| v.is_finite())
                || (surf_mid - mid3d).norm() <= tol_mm
            {
                continue;
            }
            let id = uv.len();
            uv.push(Point2::new(um, proj.y));
            p3.push(surf_mid);
            split_of.insert(key, id);
        }
        if split_of.is_empty() {
            break;
        }

        // Re-triangulate conformingly. A triangle with k split edges becomes k+1 sub-triangles;
        // every case keeps the winding order of the parent triangle [a, b, c].
        let mut next: Vec<[usize; 3]> = Vec::with_capacity(tris.len() + split_of.len() * 2);
        for &[a, b, c] in tris.iter() {
            let m_ab = split_of.get(&undirected_edge_key(a, b)).copied();
            let m_bc = split_of.get(&undirected_edge_key(b, c)).copied();
            let m_ca = split_of.get(&undirected_edge_key(c, a)).copied();
            match (m_ab, m_bc, m_ca) {
                (None, None, None) => next.push([a, b, c]),
                (Some(m), None, None) => {
                    next.push([a, m, c]);
                    next.push([m, b, c]);
                }
                (None, Some(m), None) => {
                    next.push([b, m, a]);
                    next.push([m, c, a]);
                }
                (None, None, Some(m)) => {
                    next.push([c, m, b]);
                    next.push([m, a, b]);
                }
                (Some(m1), Some(m2), None) => {
                    next.push([a, m1, m2]);
                    next.push([m1, b, m2]);
                    next.push([a, m2, c]);
                }
                (Some(m1), None, Some(m3)) => {
                    next.push([a, m1, m3]);
                    next.push([m1, b, c]);
                    next.push([m1, c, m3]);
                }
                (None, Some(m2), Some(m3)) => {
                    next.push([a, b, m2]);
                    next.push([a, m2, m3]);
                    next.push([m2, c, m3]);
                }
                (Some(m1), Some(m2), Some(m3)) => {
                    next.push([a, m1, m3]);
                    next.push([m1, b, m2]);
                    next.push([m3, m2, c]);
                    next.push([m1, m2, m3]);
                }
            }
        }
        *tris = next;
    }
}

/// Tessellate an `ExactManifoldSolidBRep` directly from its Dual-Domain `(u, v)` trim loops
/// into a `BRepSolid` that carries `exact_brep: Some(exact)` and exact mass properties.
///
/// This is the *internal* representation used for exact-boolean bookkeeping (BSP operands,
/// topology validation), so it keeps the historical triangulation untouched. Consumers that
/// measure geometry - assembly interference narrow phase, visualisation, mesh export - must use
/// [`tessellate_exact_brep_to_solid_chord_refined`] so their triangles honour
/// [`EXACT_TESSELLATION_CHORD_TOL_MM`].
pub fn tessellate_exact_brep_to_solid(exact: &ExactManifoldSolidBRep) -> BRepSolid {
    tessellate_exact_brep_to_solid_impl(exact, None).0
}

/// Tessellate an exact B-Rep with every analytic face refined to [`EXACT_TESSELLATION_CHORD_TOL_MM`].
///
/// Use this wherever the tessellation is *measured*: the assembly clash narrow phase compares
/// triangles, so a face that sags 2.65 mm inside a R25 bore reports a 0.54 mm interference across
/// a legitimate 1.5 mm clearance. The exact B-Rep keeps its analytic truth; the mesh handed to
/// geometric consumers must stay within the stated chord tolerance of it.
pub fn tessellate_exact_brep_to_solid_chord_refined(exact: &ExactManifoldSolidBRep) -> BRepSolid {
    tessellate_exact_brep_to_solid_impl(exact, Some(EXACT_TESSELLATION_CHORD_TOL_MM)).0
}

/// Tessellate an exact B-Rep at a caller-selected [`FacetTolerance`] and return the measured
/// delivery report next to the solid (register A07).
///
/// This is the configurable form of [`tessellate_exact_brep_to_solid_chord_refined`]: the same
/// analytic surface is represented by chords that are guaranteed (and then *measured*) to stay
/// within `tolerance.chord_tol_mm`. Tightening the tolerance is how the delivery consistency gate
/// (register A06) drives the mesh divergence-integral volume onto the analytic volume: a chord
/// bound of 1e-6 mm makes the tessellated volume agree with the exact B-Rep volume to well within
/// 1e-6 relative, while the default 0.05 mm bound keeps the interactive mesh affordable.
///
/// The returned [`FacetToleranceReport`] carries the requested and measured deviations, the
/// triangle count and both volume channels, so a caller never has to take the tolerance on faith.
pub fn tessellate_exact_brep_with_facet_tolerance(
    exact: &ExactManifoldSolidBRep,
    tolerance: FacetTolerance,
) -> (BRepSolid, FacetToleranceReport) {
    let (solid, report) = tessellate_exact_brep_to_solid_impl(exact, Some(tolerance.chord_tol_mm));
    (
        solid,
        report.unwrap_or(FacetToleranceReport {
            requested_chord_tol_mm: tolerance.chord_tol_mm,
            applied_chord_tol_mm: tolerance.chord_tol_mm,
            measured_max_chord_deviation_mm: 0.0,
            triangle_count: 0,
            tessellated_volume_mm3: 0.0,
            analytic_volume_mm3: 0.0,
            volume_rel_error: 0.0,
            curved_face_count: 0,
        }),
    )
}

/// [`tessellate_exact_brep_to_solid_chord_refined`] guarded by the closed-manifold audit: falls
/// back to the historical internal tessellation whenever refinement would break watertightness or
/// 2-manifoldness. This is the safe entry point for geometry consumers - it can improve mesh
/// fidelity but can never turn a valid exact solid into an invalid mesh.
pub fn tessellate_exact_brep_to_solid_chord_refined_checked(exact: &ExactManifoldSolidBRep) -> BRepSolid {
    let refined = tessellate_exact_brep_to_solid_chord_refined(exact);
    let (b_cnt, nm_cnt, mo_cnt) = crate::brep::validate_triangle_mesh_manifold(&refined.faces);
    if refined.is_watertight && b_cnt == 0 && nm_cnt == 0 && mo_cnt == 0 {
        refined
    } else {
        tessellate_exact_brep_to_solid(exact)
    }
}

/// Return a chord-refined tessellation of `solid` when it carries an exact B-Rep, else `None`.
///
/// This is the entry point for geometry consumers that *measure* the mesh (assembly interference
/// narrow phase, clearance sweeps): the analytic B-Rep stays the source of truth, while the
/// triangles they compare are guaranteed to lie within [`EXACT_TESSELLATION_CHORD_TOL_MM`] of it
/// instead of inheriting arbitrary ear-clip chords across trimmed cylindrical faces.
pub fn chord_refined_tessellation(solid: &BRepSolid) -> Option<BRepSolid> {
    let exact = solid.exact_brep.as_ref()?;
    Some(tessellate_exact_brep_to_solid_chord_refined_checked(exact))
}

fn tessellate_exact_brep_to_solid_impl(
    exact: &ExactManifoldSolidBRep,
    chord_tol: Option<f64>,
) -> (BRepSolid, Option<FacetToleranceReport>) {
    const WELD_TOL_SQ: f64 = 1e-8; // 1e-4 mm squared (matches brep.rs VERTEX_WELD_TOL_MM)
    let mut vert_map: HashMap<QPt, Vec<usize>> = HashMap::new();
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut intern = |p: Point3<f64>| -> usize {
        let q = QPt::from_p3(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let nq = QPt(q.0 + dx, q.1 + dy, q.2 + dz);
                    if let Some(bucket) = vert_map.get(&nq) {
                        for &id in bucket {
                            let ex = vertices[id];
                            let ddx = ex[0] - p.x;
                            let ddy = ex[1] - p.y;
                            let ddz = ex[2] - p.z;
                            if ddx * ddx + ddy * ddy + ddz * ddz <= WELD_TOL_SQ {
                                return id;
                            }
                        }
                    }
                }
            }
        }
        let id = vertices.len();
        vertices.push([p.x, p.y, p.z]);
        vert_map.entry(q).or_default().push(id);
        id
    };

    let mut faces = Vec::with_capacity(exact.faces.len());
    // `(face_id, outward normal, coedge orientation)`. The orientation says whether this face's loop
    // traverses the edge along the edge's own `t_start -> t_end` direction (`orientation == true`,
    // see `ExactManifoldSolidBRep::validate_closed_manifold`); the dihedral/convexity sign below
    // needs it, because the exact curve's parameter direction alone is arbitrary.
    let mut edge_to_faces: HashMap<u32, Vec<(u32, Vector3<f64>, bool)>> = HashMap::new();
    let mut exact_signed_vol = 0.0_f64;
    // A07: the achieved chord deviation is measured on the produced triangles (not restated).
    let mut measured_max_chord_deviation_mm = 0.0_f64;
    let mut curved_face_count = 0usize;

    for (&fid, face) in &exact.faces {
        let mut outer_uv: Option<Vec<Point2<f64>>> = None;
        let mut outer_p3: Vec<Point3<f64>> = Vec::new();
        let mut inner_uvs: Vec<Vec<Point2<f64>>> = Vec::new();
        let mut inner_p3s: Vec<Vec<Point3<f64>>> = Vec::new();
        for lp_idx in 0..face.bounds.len() {
            let (ring, ring_3d) = sample_loop_uv_3d(face, &exact.edges, &exact.vertices, lp_idx, chord_tol);
            if face.bounds[lp_idx].is_outer_bound && outer_uv.is_none() {
                outer_uv = Some(ring);
                outer_p3 = ring_3d;
            } else {
                inner_uvs.push(ring);
                inner_p3s.push(ring_3d);
            }
        }

        let Some(outer_raw) = outer_uv else {
            continue;
        };
        if !matches!(face.surface, ExactSurface3D::Plane { .. }) {
            curved_face_count += 1;
        }

        // For curved parametric surfaces with high-aspect boundary polygons (like Cylindrical or BSpline),
        // refine simple rectangles into a resolution-matched UV grid.
        // For Cylindrical/Conical, only refine full 2*pi single-seam sleeves (so partial patches sharing
        // straight Line edges with Plane faces never introduce T-junctions along the boundary).
        let is_full_seam_sleeve = matches!(
            face.surface,
            ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. }
        ) && face.bounds.len() == 1
            && face.bounds[0].coedges.len() == 4
            && face.bounds[0].coedges[1].edge_id == face.bounds[0].coedges[3].edge_id
            && face.bounds[0].coedges.iter().all(|ce| {
                exact
                    .edges
                    .get(&ce.edge_id)
                    .is_some_and(|e| matches!(e.curve_3d, ExactCurve3D::Circle { .. } | ExactCurve3D::Line { .. }))
            });

        let align_inners = |outer: &[Point2<f64>], inners: Vec<Vec<Point2<f64>>>| -> Vec<Vec<Point2<f64>>> {
            let is_u_per = matches!(
                face.surface,
                ExactSurface3D::Cylindrical { .. }
                    | ExactSurface3D::Conical { .. }
                    | ExactSurface3D::Spherical { .. }
                    | ExactSurface3D::Toroidal { .. }
            );
            if is_u_per && !inners.is_empty() && !outer.is_empty() {
                let (mut umin_o, mut umax_o) = (f64::INFINITY, f64::NEG_INFINITY);
                for p in outer {
                    umin_o = umin_o.min(p.x);
                    umax_o = umax_o.max(p.x);
                }
                let umid_o = 0.5 * (umin_o + umax_o);
                inners
                    .into_iter()
                    .map(|mut ring| {
                        if !ring.is_empty() {
                            let (mut umin_i, mut umax_i) = (f64::INFINITY, f64::NEG_INFINITY);
                            for p in &ring {
                                umin_i = umin_i.min(p.x);
                                umax_i = umax_i.max(p.x);
                            }
                            let umid_i = 0.5 * (umin_i + umax_i);
                            let shift = ((umid_o - umid_i) / std::f64::consts::TAU).round() * std::f64::consts::TAU;
                            if shift.abs() > 1e-6 {
                                for p in &mut ring {
                                    p.x += shift;
                                }
                            }
                        }
                        ring
                    })
                    .collect()
            } else {
                inners
            }
        };

        let aligned_inners = align_inners(&outer_raw, inner_uvs);
        let ear_clip_del_2d =
            |outer_in: Vec<Point2<f64>>, inners_in: Vec<Vec<Point2<f64>>>| -> (Vec<Point2<f64>>, Vec<[usize; 3]>) {
                let interior_grid = compute_interior_steiner_dims(&face.surface, &outer_in);
                // Metric scaling so periodic angular parameters (radians) match linear mm scale during
                // hole bridging, ear selection, and constrained Delaunay edge flipping.
                let (su, sv) = match &face.surface {
                    ExactSurface3D::Cylindrical { radius, .. } => (radius.abs().max(1.0), 1.0),
                    ExactSurface3D::Conical {
                        radius, semi_angle_rad, ..
                    } => {
                        let (mut vmin, mut vmax) = (f64::INFINITY, f64::NEG_INFINITY);
                        for p in &outer_in {
                            vmin = vmin.min(p.y);
                            vmax = vmax.max(p.y);
                        }
                        let vmid = 0.5 * (vmin + vmax);
                        ((radius + vmid * semi_angle_rad.tan()).abs().max(1.0), 1.0)
                    }
                    ExactSurface3D::Spherical { radius, .. } => (radius.abs().max(1.0), radius.abs().max(1.0)),
                    ExactSurface3D::Toroidal {
                        major_radius,
                        minor_radius,
                        ..
                    } => (major_radius.abs().max(1.0), minor_radius.abs().max(1.0)),
                    _ => (1.0, 1.0),
                };
                let mut outer_s = outer_in;
                let mut inners_s = inners_in;
                if su != 1.0 || sv != 1.0 {
                    for p in &mut outer_s {
                        p.x *= su;
                        p.y *= sv;
                    }
                    for h in &mut inners_s {
                        for p in h {
                            p.x *= su;
                            p.y *= sv;
                        }
                    }
                }
                let merged = merge_outer_and_holes_2d(outer_s, inners_s);
                let raw_tris = ear_clip_2d(&merged);
                let (mut pts_out, tris_out) = constrained_delaunay_flip_2d(&merged, raw_tris, interior_grid);
                if su != 1.0 || sv != 1.0 {
                    for p in &mut pts_out {
                        p.x /= su;
                        p.y /= sv;
                    }
                }
                (pts_out, tris_out)
            };

        let uv_to_p3 = build_boundary_p3_map(&outer_raw, &outer_p3, &aligned_inners, &inner_p3s);

        let tri_uvs = match &face.surface {
            ExactSurface3D::BSplineSurfaceWithKnots { .. }
            | ExactSurface3D::Spherical { .. }
            | ExactSurface3D::Toroidal { .. } => {
                if inner_uvs_empty(&face.bounds) && is_axis_aligned_rect_uv(&outer_raw) {
                    let (nu, nv) = rect_grid_dims_for_surface(&face.surface, &outer_raw, chord_tol);
                    triangulate_axis_aligned_rect_uv(&outer_raw, nu, nv)
                } else if inner_uvs_empty(&face.bounds) && outer_raw.len() == 4 {
                    // A 4-corner trimmed patch that is not axis aligned in (u, v): the historical
                    // fixed 16x16 grid ignored the (configurable) chord tolerance entirely, which
                    // is why a lofted blade shipped chords up to 0.065 mm off the surface while
                    // the rest of the kernel was asked for 0.05 mm. Derive the grid from the
                    // surface curvature when a tolerance is configured.
                    let (nu, nv) = match chord_tol {
                        Some(tol) => {
                            let (mut u0, mut u1) = (f64::INFINITY, f64::NEG_INFINITY);
                            let (mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY);
                            for p in &outer_raw {
                                u0 = u0.min(p.x);
                                u1 = u1.max(p.x);
                                v0 = v0.min(p.y);
                                v1 = v1.max(p.y);
                            }
                            // Never coarser than the historical fixed 16x16 grid (that grid is the
                            // validated baseline for these patches); refine only when the requested
                            // tolerance demands it, and cap the per-direction count so a runaway
                            // request cannot explode the mesh.
                            (
                                direction_chord_segments(&face.surface, true, u0, u1, v0, v1, tol).clamp(16, 2048),
                                direction_chord_segments(&face.surface, false, v0, v1, u0, u1, tol).clamp(16, 2048),
                            )
                        }
                        None => (16, 16),
                    };
                    triangulate_uv_quad_grid(&outer_raw, nu, nv)
                } else {
                    ear_clip_del_2d(outer_raw, aligned_inners)
                }
            }
            ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. }
                if is_full_seam_sleeve && is_axis_aligned_rect_uv(&outer_raw) =>
            {
                let (nu, nv) = rect_grid_dims_for_surface(&face.surface, &outer_raw, chord_tol);
                triangulate_axis_aligned_rect_uv(&outer_raw, nu, nv)
            }
            _ => ear_clip_del_2d(outer_raw, aligned_inners),
        };
        let mut poly_uv = tri_uvs.0;
        let mut tri_idx_2d = tri_uvs.1;

        let mut pts_3d = Vec::with_capacity(poly_uv.len());
        for &uv in &poly_uv {
            pts_3d.push(lookup_boundary_p3(&uv_to_p3, uv).unwrap_or_else(|| face.surface.evaluate_d1(uv.x, uv.y).0));
        }

        // Exact-First fidelity: an analytic face must be tessellated *as a curved surface*, not as
        // whatever long chords ear clipping happened to produce. Refining here keeps every triangle
        // within `chord_tol_mm` of the analytic surface it represents; consumers that measure the
        // mesh opt in through `tessellate_exact_brep_to_solid_chord_refined`.
        //
        // Scope: cylindrical/conical faces are the trimmed analytic patches that carry bores and
        // shafts (the clevis/strut interfaces whose clearances decide assembly interference), they
        // have closed-form point projections, and their parametrization is isometric in u so the
        // chord tolerance is a real sagitta. B-spline/swept faces keep their existing structured
        // grid sampling.
        if let Some(tol) = chord_tol {
            if matches!(
                face.surface,
                ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. }
            ) {
                refine_curved_triangles_to_chord_tolerance(
                    &face.surface,
                    &mut poly_uv,
                    &mut pts_3d,
                    &mut tri_idx_2d,
                    tol,
                );
            }
        }

        // Measure (do not assume) the chord deviation of the triangles that were just produced.
        // The measurement is the distance between each triangle edge's 3D midpoint and the
        // analytic surface point at the same parameter-midpoint: an independent check of the
        // sampler/refiner rather than a restatement of the tolerance it was asked for.
        if chord_tol.is_some() && !matches!(face.surface, ExactSurface3D::Plane { .. }) {
            for tri in &tri_idx_2d {
                for k in 0..3 {
                    let (i, j) = (tri[k], tri[(k + 1) % 3]);
                    let mut um = 0.5 * (poly_uv[i].x + poly_uv[j].x);
                    let vm = 0.5 * (poly_uv[i].y + poly_uv[j].y);
                    // Keep the periodic u branch continuous with the chord's own endpoints.
                    while um - 0.5 * (poly_uv[i].x + poly_uv[j].x) > std::f64::consts::PI {
                        um -= std::f64::consts::TAU;
                    }
                    let pm = face.surface.evaluate_d1(um, vm).0;
                    let chord_mid = (pts_3d[i].coords + pts_3d[j].coords) * 0.5;
                    let dev = (pm.coords - chord_mid).norm();
                    if dev.is_finite() && dev > measured_max_chord_deviation_mm {
                        measured_max_chord_deviation_mm = dev;
                    }
                }
            }
        }

        let mut vert_indices = Vec::with_capacity(pts_3d.len());
        let mut f_min = [f64::INFINITY; 3];
        let mut f_max = [f64::NEG_INFINITY; 3];
        for &p3 in &pts_3d {
            for ax in 0..3 {
                f_min[ax] = f_min[ax].min(p3[ax]);
                f_max[ax] = f_max[ax].max(p3[ax]);
            }
            vert_indices.push(intern(p3));
        }

        let mut tris = Vec::with_capacity(tri_idx_2d.len());
        let mut area_sum = 0.0;
        let mut centroid_acc = Vector3::zeros();
        let mut normal_acc = Vector3::zeros();
        let mut face_exact_vol = 0.0_f64;

        for [a, b, c] in tri_idx_2d {
            let (ia, ib, ic, v0, v1, v2, uv0, uv1, uv2) = if face.same_sense {
                (
                    vert_indices[a],
                    vert_indices[b],
                    vert_indices[c],
                    pts_3d[a].coords,
                    pts_3d[b].coords,
                    pts_3d[c].coords,
                    poly_uv[a],
                    poly_uv[b],
                    poly_uv[c],
                )
            } else {
                (
                    vert_indices[a],
                    vert_indices[c],
                    vert_indices[b],
                    pts_3d[a].coords,
                    pts_3d[c].coords,
                    pts_3d[b].coords,
                    poly_uv[a],
                    poly_uv[c],
                    poly_uv[b],
                )
            };
            if !matches!(face.surface, ExactSurface3D::Plane { .. }) {
                face_exact_vol += gauss_curved_uv_tri_volume(&face.surface, uv0, uv1, uv2);
            }
            if ia == ib || ib == ic || ic == ia {
                continue;
            }
            let cross = (v1 - v0).cross(&(v2 - v0));
            let ta = 0.5 * cross.norm();
            if ta < 1e-11 {
                continue;
            }
            tris.push([ia, ib, ic]);
            area_sum += ta;
            centroid_acc += ((v0 + v1 + v2) / 3.0) * ta;
            normal_acc += cross;
        }

        if let ExactSurface3D::Plane { placement } = &face.surface {
            let mut outer_a = 0.0;
            let mut inner_a = 0.0;
            let mut have_outer = false;
            for lp in &face.bounds {
                let a = plane_loop_signed_area_exact(placement, lp, &exact.edges).abs();
                if lp.is_outer_bound && !have_outer {
                    outer_a = a;
                    have_outer = true;
                } else {
                    inner_a += a;
                }
            }
            let face_a = (outer_a - inner_a).max(0.0);
            let n_out = if face.same_sense {
                placement.axis_z
            } else {
                -placement.axis_z
            };
            exact_signed_vol += (1.0 / 3.0) * placement.location.coords.dot(&n_out) * face_a;
        } else {
            exact_signed_vol += face_exact_vol;
        }

        if tris.is_empty() {
            continue;
        }
        let centroid = centroid_acc / area_sum.max(1e-12);
        let normal = if normal_acc.norm_squared() > 1e-16 {
            normal_acc.normalize()
        } else {
            let uv0 = poly_uv[0];
            let (_, _, _, n) = face.surface.evaluate_d1(uv0.x, uv0.y);
            if face.same_sense {
                n
            } else {
                -n
            }
        };

        for lp in &face.bounds {
            for ce in &lp.coedges {
                edge_to_faces
                    .entry(ce.edge_id)
                    .or_default()
                    .push((fid, normal, ce.orientation));
            }
        }

        let cyl_r = match face.surface {
            ExactSurface3D::Cylindrical { radius, .. } => Some(radius),
            _ => None,
        };

        faces.push(BRepFace {
            face_id: fid,
            surface: to_analytical_surface(&face.surface),
            triangles: tris,
            normal: [normal.x, normal.y, normal.z],
            centroid: [centroid.x, centroid.y, centroid.z],
            area_mm2: area_sum,
            bbox_min: f_min,
            bbox_max: f_max,
            provenance_feature: face.provenance_feature.clone(),
            is_inner_cavity: !face.same_sense,
            cylinder_radius_mm: cyl_r,
        });
    }

    let mut edges = Vec::with_capacity(exact.edges.len());
    for (&eid, edge) in &exact.edges {
        let (p0, d0) = edge.curve_3d.evaluate_d1(edge.t_start);
        let (p1, _) = edge.curve_3d.evaluate_d1(edge.t_end);
        let t_mid = 0.5 * (edge.t_start + edge.t_end);
        let (pm, dm) = edge.curve_3d.evaluate_d1(t_mid);
        let length_mm = match &edge.curve_3d {
            ExactCurve3D::Line { .. } => (p1 - p0).norm(),
            ExactCurve3D::Circle { radius, .. } => (*radius) * (edge.t_end - edge.t_start).abs(),
            _ => {
                // Arc-length integration
                let mut len = 0.0;
                let mut prev = p0;
                for k in 1..=16 {
                    let t = edge.t_start + (edge.t_end - edge.t_start) * (k as f64 / 16.0);
                    let (pk, _) = edge.curve_3d.evaluate_d1(t);
                    len += (pk - prev).norm();
                    prev = pk;
                }
                len
            }
        };
        let adj = edge_to_faces.get(&eid).cloned().unwrap_or_default();
        let adj_ids: Vec<u32> = adj.iter().map(|x| x.0).collect();
        let (dihedral_deg, convexity) = if adj.len() >= 2 {
            let (_, n1, forward) = adj[0];
            let (_, n2, _) = adj[1];
            // `n1 x t` is the in-plane direction **into face 1** only when `t` is the direction in
            // which face 1 traverses this edge: its loop is oriented so the face lies to the left
            // seen from outside (`n1 x t` = left of travel). The exact curve's own parameter
            // direction is arbitrary, so orient it with the coedge (`orientation == true` means the
            // loop runs `start -> end`, i.e. along +t). Without this flip the exterior dihedral is
            // mirrored (270 deg <-> 90 deg) on a boolean result, which mislabels every edge whose
            // curve happens to be parameterised the other way (WP-S3 / audit A02 / E45).
            let t_edge = d0.try_normalize(1e-12).unwrap_or(Vector3::x());
            let t_f1 = if forward { t_edge } else { -t_edge };
            let b1_in = n1.cross(&t_f1);
            let bend = n1.dot(&n2).clamp(-1.0, 1.0).acos().to_degrees();
            let deg = if n2.dot(&b1_in) < 0.0 {
                180.0 + bend
            } else {
                180.0 - bend
            };
            let conv = if deg > 180.5 {
                EdgeConvexityTag::Convex
            } else if deg < 179.5 {
                EdgeConvexityTag::Concave
            } else {
                EdgeConvexityTag::SmoothTangent
            };
            (deg, conv)
        } else {
            (180.0, EdgeConvexityTag::SmoothTangent)
        };
        let t_unit = dm.try_normalize(1e-12).unwrap_or(Vector3::x());

        edges.push(BRepEdge {
            edge_id: eid,
            start: [p0.x, p0.y, p0.z],
            end: [p1.x, p1.y, p1.z],
            midpoint: [pm.x, pm.y, pm.z],
            tangent: [t_unit.x, t_unit.y, t_unit.z],
            length_mm,
            dihedral_angle_deg: dihedral_deg,
            convexity,
            adjacent_face_ids: adj_ids,
        });
    }

    let (mesh_vol, area, com, bmin, bmax) = compute_mass_properties(&vertices, &faces);
    let closed_exact = exact.outer_shell.is_closed && exact.validate_closed_manifold().is_ok();
    let vol = if !faces.is_empty() && closed_exact && exact_signed_vol > 0.0 {
        exact_signed_vol
    } else {
        mesh_vol
    };
    let is_watertight = !faces.is_empty() && closed_exact && vol > 0.0;

    // A06/A07: report the delivered mesh's own volume (divergence integral of exactly the
    // triangles handed to the caller) next to the analytic B-Rep volume it represents.
    let report = chord_tol.map(|tol| {
        let mut flat_tris: Vec<[usize; 3]> = Vec::new();
        for f in &faces {
            flat_tris.extend(f.triangles.iter().copied());
        }
        let tessellated_volume_mm3 = mesh_divergence_volume(&vertices, &flat_tris);
        let analytic_volume_mm3 = if is_watertight { vol } else { mesh_vol };
        let volume_rel_error = if analytic_volume_mm3.abs() > 1e-12 {
            (tessellated_volume_mm3 - analytic_volume_mm3).abs() / analytic_volume_mm3.abs()
        } else {
            0.0
        };
        FacetToleranceReport {
            requested_chord_tol_mm: tol,
            applied_chord_tol_mm: tol,
            measured_max_chord_deviation_mm,
            triangle_count: flat_tris.len(),
            tessellated_volume_mm3,
            analytic_volume_mm3,
            volume_rel_error,
            curved_face_count,
        }
    });

    (
        BRepSolid {
            name: exact.name.clone(),
            vertices,
            faces,
            edges,
            exact_brep: Some(exact.clone()),
            volume_mm3: vol,
            surface_area_mm2: area,
            center_of_mass: com,
            bbox_min: bmin,
            bbox_max: bmax,
            is_watertight,
        },
        report,
    )
}

fn inner_uvs_empty(bounds: &[crate::exact_brep::TopoLoop]) -> bool {
    bounds.iter().all(|b| b.is_outer_bound)
}

fn is_axis_aligned_rect_uv(poly: &[Point2<f64>]) -> bool {
    if poly.len() < 4 {
        return false;
    }
    let (mut u0, mut u1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in poly {
        u0 = u0.min(p.x);
        u1 = u1.max(p.x);
        v0 = v0.min(p.y);
        v1 = v1.max(p.y);
    }
    let du = u1 - u0;
    let dv = v1 - v0;
    if du < 1e-6 || dv < 1e-6 {
        return false;
    }
    let area = signed_area_2d(poly).abs();
    (area - du * dv).abs() <= 1e-3 * du * dv
}

fn triangulate_axis_aligned_rect_uv(poly: &[Point2<f64>], nu: usize, nv: usize) -> (Vec<Point2<f64>>, Vec<[usize; 3]>) {
    let (mut u0, mut u1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in poly {
        u0 = u0.min(p.x);
        u1 = u1.max(p.x);
        v0 = v0.min(p.y);
        v1 = v1.max(p.y);
    }
    // Preserve positive CCW UV winding (merge_outer_and_holes_2d enforces signed_area >= 0)
    let corners = [
        Point2::new(u0, v0),
        Point2::new(u1, v0),
        Point2::new(u1, v1),
        Point2::new(u0, v1),
    ];
    triangulate_uv_quad_grid(&corners, nu, nv)
}

fn triangulate_uv_quad_grid(corners: &[Point2<f64>], nu: usize, nv: usize) -> (Vec<Point2<f64>>, Vec<[usize; 3]>) {
    let p0 = corners[0];
    let p1 = corners[1];
    let p2 = corners[2];
    let p3 = corners[3];
    let mut pts = Vec::with_capacity((nu + 1) * (nv + 1));
    for i in 0..=nu {
        let u = i as f64 / nu as f64;
        for j in 0..=nv {
            let v = j as f64 / nv as f64;
            let pt = p0.coords * ((1.0 - u) * (1.0 - v))
                + p1.coords * (u * (1.0 - v))
                + p2.coords * (u * v)
                + p3.coords * ((1.0 - u) * v);
            pts.push(Point2::from(pt));
        }
    }
    let mut tris = Vec::with_capacity(nu * nv * 2);
    for i in 0..nu {
        for j in 0..nv {
            let a = i * (nv + 1) + j;
            let b = (i + 1) * (nv + 1) + j;
            let c = (i + 1) * (nv + 1) + j + 1;
            let d = i * (nv + 1) + j + 1;
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        }
    }
    (pts, tris)
}
