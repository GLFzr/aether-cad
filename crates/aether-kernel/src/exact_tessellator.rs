use aether_contracts::EdgeConvexityTag;
use nalgebra::{Point2, Point3, Vector3};
use std::collections::HashMap;

use crate::brep::{
    compute_mass_properties, AnalyticalSurface, BRepEdge, BRepFace, BRepSolid,
};
use crate::exact_brep::{
    ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, ParametricCurve2D, TopoAdvancedFace,
    TopoEdge,
};

/// Convert an `ExactSurface3D` into its `AnalyticalSurface` metadata descriptor.
pub fn to_analytical_surface(surf: &ExactSurface3D) -> AnalyticalSurface {
    match surf {
        ExactSurface3D::Plane { placement } => AnalyticalSurface::Plane {
            origin: [
                placement.location.x,
                placement.location.y,
                placement.location.z,
            ],
            normal: [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
        },
        ExactSurface3D::Cylindrical { placement, radius } => AnalyticalSurface::Cylinder {
            origin: [
                placement.location.x,
                placement.location.y,
                placement.location.z,
            ],
            axis: [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
            radius: *radius,
        },
        ExactSurface3D::Conical {
            placement,
            radius,
            semi_angle_rad,
        } => AnalyticalSurface::Cone {
            origin: [
                placement.location.x,
                placement.location.y,
                placement.location.z,
            ],
            axis: [placement.axis_z.x, placement.axis_z.y, placement.axis_z.z],
            radius: *radius,
            semi_angle_deg: semi_angle_rad.to_degrees(),
        },
        ExactSurface3D::Spherical { placement, radius } => AnalyticalSurface::Sphere {
            center: [
                placement.location.x,
                placement.location.y,
                placement.location.z,
            ],
            radius: *radius,
        },
        ExactSurface3D::Toroidal {
            placement,
            major_radius,
            minor_radius,
        } => AnalyticalSurface::Torus {
            center: [
                placement.location.x,
                placement.location.y,
                placement.location.z,
            ],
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
        ExactSurface3D::Spherical {
            placement, radius, ..
        } => {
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

fn sample_coedge_uv(
    face: &TopoAdvancedFace,
    edge: &TopoEdge,
    orientation: bool,
    pcurve: Option<&ParametricCurve2D>,
) -> Vec<Point2<f64>> {
    let segs = match (&edge.curve_3d, pcurve) {
        (_, Some(ParametricCurve2D::Line2D { .. })) | (ExactCurve3D::Line { .. }, None) => 1usize,
        (_, Some(ParametricCurve2D::Circle2D { .. }))
        | (_, Some(ParametricCurve2D::Ellipse2D { .. }))
        | (ExactCurve3D::Circle { .. }, _)
        | (ExactCurve3D::Ellipse { .. }, _) => 40usize,
        _ => 36usize,
    };

    let (u_periodic, v_periodic) = match &face.surface {
        ExactSurface3D::Cylindrical { .. }
        | ExactSurface3D::Conical { .. }
        | ExactSurface3D::Spherical { .. } => (true, false),
        ExactSurface3D::Toroidal { .. } => (true, true),
        _ => (false, false),
    };

    let mut pts: Vec<Point2<f64>> = Vec::with_capacity(segs + 1);
    for k in 0..=segs {
        let s = k as f64 / segs as f64;
        let t = if orientation == edge.same_sense {
            edge.t_start + s * (edge.t_end - edge.t_start)
        } else {
            edge.t_end - s * (edge.t_end - edge.t_start)
        };
        let mut uv = if let Some(pc) = pcurve {
            pc.evaluate(t)
        } else {
            let (p3, _) = edge.curve_3d.evaluate_d1(t);
            project_point_to_uv(&face.surface, p3)
        };
        if pcurve.is_none() {
            if let Some(&prev) = pts.last() {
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
        pts.push(uv);
    }
    pts
}

fn sample_loop_uv(face: &TopoAdvancedFace, edges: &std::collections::BTreeMap<u32, TopoEdge>, loop_idx: usize) -> Vec<Point2<f64>> {
    let lp = &face.bounds[loop_idx];
    let mut ring: Vec<Point2<f64>> = Vec::new();
    let (u_periodic, v_periodic) = match &face.surface {
        ExactSurface3D::Cylindrical { .. }
        | ExactSurface3D::Conical { .. }
        | ExactSurface3D::Spherical { .. } => (true, false),
        ExactSurface3D::Toroidal { .. } => (true, true),
        _ => (false, false),
    };
    for ce in &lp.coedges {
        if let Some(edge) = edges.get(&ce.edge_id) {
            let mut seg = sample_coedge_uv(face, edge, ce.orientation, ce.pcurve_uv.as_ref());
            if !lp.orientation {
                seg.reverse();
            }
            if ce.pcurve_uv.is_none() {
                if let (Some(&last), Some(&first)) = (ring.last(), seg.first()) {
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
                        for p in &mut seg {
                            p.x += su;
                            p.y += sv;
                        }
                    }
                }
            }
            for pt in seg {
                if let Some(last) = ring.last() {
                    if (*last - pt).norm() < 1e-7 {
                        continue;
                    }
                }
                ring.push(pt);
            }
        }
    }
    if ring.len() >= 2 && (ring[0] - *ring.last().unwrap()).norm() < 1e-7 {
        ring.pop();
    }
    ring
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

/// Bridge inner hole polygon(s) into outer polygon in 2D `(u, v)` space so ear-clipping handles holes cleanly.
fn merge_outer_and_holes_2d(
    mut outer: Vec<Point2<f64>>,
    holes: Vec<Vec<Point2<f64>>>,
) -> Vec<Point2<f64>> {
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

    for hole in valid_holes {
        // Pick rightmost vertex M of the hole
        let (m_idx, m_pt) = hole
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.x.partial_cmp(&b.x).unwrap())
            .unwrap();

        // Find closest mutually visible vertex on outer polygon (preferring x >= m_pt.x)
        let segs_cross = |a1: Point2<f64>, a2: Point2<f64>, b1: Point2<f64>, b2: Point2<f64>| -> bool {
            let orient = |p: Point2<f64>, q: Point2<f64>, r: Point2<f64>| {
                (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
            };
            let o1 = orient(a1, a2, b1);
            let o2 = orient(a1, a2, b2);
            let o3 = orient(b1, b2, a1);
            let o4 = orient(b1, b2, a2);
            (o1 * o2 < -1e-12) && (o3 * o4 < -1e-12)
        };
        let n_out = outer.len();
        let n_hole = hole.len();
        let mut best_o = 0usize;
        let mut best_score = f64::INFINITY;
        for (oi, op) in outer.iter().enumerate() {
            let d = (*op - *m_pt).norm();
            if d < 1e-9 {
                continue;
            }
            let mut blocked = false;
            for k in 0..n_out {
                let k2 = (k + 1) % n_out;
                if k == oi || k2 == oi {
                    continue;
                }
                if segs_cross(*m_pt, *op, outer[k], outer[k2]) {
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
                    if segs_cross(*m_pt, *op, hole[k], hole[k2]) {
                        blocked = true;
                        break;
                    }
                }
            }
            let penalty = if blocked {
                1e6
            } else if op.x >= m_pt.x - 1e-6 {
                0.0
            } else {
                1e4
            };
            let score = d + penalty;
            if score < best_score {
                best_score = score;
                best_o = oi;
            }
        }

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
fn ear_clip_2d(poly: &[Point2<f64>]) -> Vec<[usize; 3]> {
    let n = poly.len();
    if n < 3 {
        return vec![];
    }
    let mut active: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n.saturating_sub(2));
    let mut guard = 0usize;

    while active.len() > 3 && guard < n * n + 16 {
        guard += 1;
        let m = active.len();
        let mut clipped = false;
        for idx in 0..m {
            let i_prev = active[(idx + m - 1) % m];
            let i_curr = active[idx];
            let i_next = active[(idx + 1) % m];
            let a = poly[i_prev];
            let b = poly[i_curr];
            let c = poly[i_next];
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross <= 1e-12 {
                continue;
            }
            // Check no other vertex inside triangle (a, b, c)
            let mut has_inside = false;
            for &other_i in &active {
                if other_i == i_prev || other_i == i_curr || other_i == i_next {
                    continue;
                }
                if point_in_tri_2d(poly[other_i], a, b, c) {
                    has_inside = true;
                    break;
                }
            }
            if !has_inside {
                tris.push([i_prev, i_curr, i_next]);
                active.remove(idx);
                clipped = true;
                break;
            }
        }
        if !clipped {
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

fn point_in_tri_2d(p: Point2<f64>, a: Point2<f64>, b: Point2<f64>, c: Point2<f64>) -> bool {
    let c1 = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let c2 = (c.x - b.x) * (p.y - b.y) - (c.y - b.y) * (p.x - b.x);
    let c3 = (a.x - c.x) * (p.y - c.y) - (a.y - c.y) * (p.x - c.x);
    c1 > 1e-12 && c2 > 1e-12 && c3 > 1e-12
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct QPt(i64, i64, i64);

impl QPt {
    fn from_p3(p: Point3<f64>) -> Self {
        const S: f64 = 100_000.0; // 1e-5 mm grid for boundary-free spatial welding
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

fn gauss_curved_uv_tri_volume(
    surf: &ExactSurface3D,
    uv0: Point2<f64>,
    uv1: Point2<f64>,
    uv2: Point2<f64>,
) -> f64 {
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

fn rect_grid_dims_for_surface(surf: &ExactSurface3D, poly_uv: &[Point2<f64>]) -> (usize, usize) {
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
            (nu, nv)
        }
        ExactSurface3D::Toroidal { .. } => {
            let nu = ((du / std::f64::consts::FRAC_PI_4) * 12.0)
                .ceil()
                .clamp(16.0, 48.0) as usize;
            let nv = ((dv / std::f64::consts::TAU) * 40.0)
                .ceil()
                .clamp(24.0, 48.0) as usize;
            (nu, nv)
        }
        ExactSurface3D::Spherical { .. } => (40, 24),
        ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } => {
            let nu = ((du / std::f64::consts::TAU) * 40.0)
                .round()
                .clamp(12.0, 40.0) as usize;
            (nu, 4)
        }
        ExactSurface3D::Plane { .. } => (8, 8),
    }
}

/// Tessellate an `ExactManifoldSolidBRep` directly from its Dual-Domain `(u, v)` trim loops
/// into a `BRepSolid` that carries `exact_brep: Some(exact)` and exact mass properties.
pub fn tessellate_exact_brep_to_solid(exact: &ExactManifoldSolidBRep) -> BRepSolid {
    const WELD_TOL_SQ: f64 = 1e-10; // 1e-5 mm squared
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
    let mut edge_to_faces: HashMap<u32, Vec<(u32, Vector3<f64>)>> = HashMap::new();
    let mut exact_signed_vol = 0.0_f64;

    for (&fid, face) in &exact.faces {
        let mut outer_uv: Option<Vec<Point2<f64>>> = None;
        let mut inner_uvs: Vec<Vec<Point2<f64>>> = Vec::new();
        for lp_idx in 0..face.bounds.len() {
            let ring = sample_loop_uv(face, &exact.edges, lp_idx);
            if face.bounds[lp_idx].is_outer_bound && outer_uv.is_none() {
                outer_uv = Some(ring);
            } else {
                inner_uvs.push(ring);
            }
        }

        let mut poly_uv = if let Some(outer) = outer_uv {
            merge_outer_and_holes_2d(outer, inner_uvs)
        } else {
            continue;
        };

        // For curved parametric surfaces with high-aspect boundary polygons (like Cylindrical or BSpline),
        // refine simple rectangles into a resolution-matched UV grid.
        let tri_uvs = match &face.surface {
            ExactSurface3D::BSplineSurfaceWithKnots { .. }
            | ExactSurface3D::Spherical { .. }
            | ExactSurface3D::Toroidal { .. }
            | ExactSurface3D::Cylindrical { .. }
            | ExactSurface3D::Conical { .. } => {
                if inner_uvs_empty(&face.bounds) && is_axis_aligned_rect_uv(&poly_uv) {
                    let (nu, nv) = rect_grid_dims_for_surface(&face.surface, &poly_uv);
                    triangulate_axis_aligned_rect_uv(&poly_uv, nu, nv)
                } else if inner_uvs_empty(&face.bounds) && poly_uv.len() == 4 {
                    triangulate_uv_quad_grid(&poly_uv, 16, 16)
                } else {
                    let tris = ear_clip_2d(&poly_uv);
                    (poly_uv.clone(), tris)
                }
            }
            _ => {
                let tris = ear_clip_2d(&poly_uv);
                (poly_uv.clone(), tris)
            }
        };
        poly_uv = tri_uvs.0;
        let tri_idx_2d = tri_uvs.1;

        let mut pts_3d = Vec::with_capacity(poly_uv.len());
        let mut vert_indices = Vec::with_capacity(poly_uv.len());
        let mut f_min = [f64::INFINITY; 3];
        let mut f_max = [f64::NEG_INFINITY; 3];
        for uv in &poly_uv {
            let (p3, _, _, _) = face.surface.evaluate_d1(uv.x, uv.y);
            for ax in 0..3 {
                f_min[ax] = f_min[ax].min(p3[ax]);
                f_max[ax] = f_max[ax].max(p3[ax]);
            }
            pts_3d.push(p3);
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
            if face.same_sense { n } else { -n }
        };

        for lp in &face.bounds {
            for ce in &lp.coedges {
                edge_to_faces
                    .entry(ce.edge_id)
                    .or_default()
                    .push((fid, normal));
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
            ExactCurve3D::Circle { radius, .. } => {
                (*radius) * (edge.t_end - edge.t_start).abs()
            }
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
            let n1 = adj[0].1;
            let n2 = adj[1].1;
            let t_dir = d0.try_normalize(1e-12).unwrap_or(Vector3::x());
            let b1_in = n1.cross(&t_dir);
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
    }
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

fn triangulate_axis_aligned_rect_uv(
    poly: &[Point2<f64>],
    nu: usize,
    nv: usize,
) -> (Vec<Point2<f64>>, Vec<[usize; 3]>) {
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

fn triangulate_uv_quad_grid(
    corners: &[Point2<f64>],
    nu: usize,
    nv: usize,
) -> (Vec<Point2<f64>>, Vec<[usize; 3]>) {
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
