use aether_math::nurbs_math::{ders_basis_funs, find_span};
use nalgebra::{Isometry3, Point2, Point3, Vector2, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Industrial local right-handed orthogonal reference frame (maps directly to STEP `AXIS2_PLACEMENT_3D`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Axis2Placement3D {
    pub location: Point3<f64>,
    pub axis_z: Vector3<f64>,
    pub ref_direction_x: Vector3<f64>,
}

impl Axis2Placement3D {
    pub fn new(location: Point3<f64>, axis_z: Vector3<f64>, ref_x_hint: Vector3<f64>) -> Self {
        let z = if axis_z.norm_squared() > 1e-16 {
            axis_z.normalize()
        } else {
            Vector3::z()
        };
        let mut x = ref_x_hint - z * ref_x_hint.dot(&z);
        if x.norm_squared() < 1e-12 {
            let fallback = if z.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
            x = fallback - z * fallback.dot(&z);
        }
        Self {
            location,
            axis_z: z,
            ref_direction_x: x.normalize(),
        }
    }

    #[inline]
    pub fn axis_y(&self) -> Vector3<f64> {
        self.axis_z.cross(&self.ref_direction_x).normalize()
    }

    #[inline]
    pub fn local_to_world(&self, local_pt: Point3<f64>) -> Point3<f64> {
        self.location + self.ref_direction_x * local_pt.x + self.axis_y() * local_pt.y + self.axis_z * local_pt.z
    }

    #[inline]
    pub fn transformed_isometry(&self, iso: &Isometry3<f64>) -> Self {
        Self::new(
            iso.transform_point(&self.location),
            iso.rotation * self.axis_z,
            iso.rotation * self.ref_direction_x,
        )
    }
}

/// 2D parametric curve PCurve in surface (u, v) parameter space.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParametricCurve2D {
    Line2D {
        origin: Point2<f64>,
        dir: Vector2<f64>,
    },
    Circle2D {
        center: Point2<f64>,
        radius: f64,
    },
    Ellipse2D {
        center: Point2<f64>,
        axis_u: Vector2<f64>,
        axis_v: Vector2<f64>,
    },
    BSplineCurve2D {
        degree: usize,
        control_points: Vec<Point2<f64>>,
        weights: Option<Vec<f64>>,
        knots: Vec<f64>,
        multiplicities: Vec<usize>,
    },
}

impl ParametricCurve2D {
    /// Evaluate 2D curve point (u, v) at parameter t.
    pub fn evaluate(&self, t: f64) -> Point2<f64> {
        match self {
            Self::Line2D { origin, dir } => *origin + *dir * t,
            Self::Circle2D { center, radius } => {
                let (s, c) = t.sin_cos();
                Point2::new(center.x + radius * c, center.y + radius * s)
            }
            Self::Ellipse2D { center, axis_u, axis_v } => {
                let (s, c) = t.sin_cos();
                *center + *axis_u * c + *axis_v * s
            }
            Self::BSplineCurve2D {
                degree,
                control_points,
                weights,
                knots,
                multiplicities,
            } => {
                let flat = flatten_knot_vector(knots, multiplicities);
                let p = *degree;
                let n = control_points.len() - 1;
                let tc = t.clamp(flat[p], flat[n + 1]);
                let span = find_span(n, p, tc, &flat);
                let ders = ders_basis_funs(span, tc, p, &flat, 0);
                let mut sum = Vector2::zeros();
                let mut w_sum = 0.0;
                for (j, &d_val) in ders[0].iter().enumerate().take(p + 1) {
                    let idx = span - p + j;
                    let w = weights.as_ref().map_or(1.0, |ws| ws[idx]);
                    let b = d_val * w;
                    sum += control_points[idx].coords * b;
                    w_sum += b;
                }
                Point2::from(sum / w_sum)
            }
        }
    }
}

/// 3D exact geometric curve (maps directly to STEP `CURVE` subtypes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ExactCurve3D {
    Line {
        origin: Point3<f64>,
        dir: Vector3<f64>,
    },
    Circle {
        placement: Axis2Placement3D,
        radius: f64,
    },
    Ellipse {
        placement: Axis2Placement3D,
        semi_axis_1: f64,
        semi_axis_2: f64,
    },
    BSplineWithKnots {
        degree: usize,
        control_points: Vec<Point3<f64>>,
        weights: Option<Vec<f64>>,
        unique_knots: Vec<f64>,
        knot_multiplicities: Vec<usize>,
        is_closed: bool,
    },
}

impl ExactCurve3D {
    /// Evaluate C(t) and first derivative C'(t).
    pub fn evaluate_d1(&self, t: f64) -> (Point3<f64>, Vector3<f64>) {
        match self {
            Self::Line { origin, dir } => (*origin + *dir * t, *dir),
            Self::Circle { placement, radius } => {
                let (s, c) = t.sin_cos();
                let x_axis = placement.ref_direction_x;
                let y_axis = placement.axis_y();
                let pt = placement.location + (x_axis * c + y_axis * s) * (*radius);
                let deriv = (x_axis * (-s) + y_axis * c) * (*radius);
                (pt, deriv)
            }
            Self::Ellipse {
                placement,
                semi_axis_1,
                semi_axis_2,
            } => {
                let (s, c) = t.sin_cos();
                let x_axis = placement.ref_direction_x;
                let y_axis = placement.axis_y();
                let pt = placement.location + x_axis * (*semi_axis_1 * c) + y_axis * (*semi_axis_2 * s);
                let deriv = x_axis * (-*semi_axis_1 * s) + y_axis * (*semi_axis_2 * c);
                (pt, deriv)
            }
            Self::BSplineWithKnots {
                degree,
                control_points,
                weights,
                unique_knots,
                knot_multiplicities,
                ..
            } => {
                let flat_knots = flatten_knot_vector(unique_knots, knot_multiplicities);
                eval_rational_bspline_curve_d1(*degree, control_points, weights.as_deref(), &flat_knots, t)
            }
        }
    }
}

/// 3D exact geometric surface (maps directly to STEP `SURFACE` subtypes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ExactSurface3D {
    Plane {
        placement: Axis2Placement3D,
    },
    Cylindrical {
        placement: Axis2Placement3D,
        radius: f64,
    },
    Conical {
        placement: Axis2Placement3D,
        radius: f64,
        semi_angle_rad: f64,
    },
    Spherical {
        placement: Axis2Placement3D,
        radius: f64,
    },
    Toroidal {
        placement: Axis2Placement3D,
        major_radius: f64,
        minor_radius: f64,
    },
    BSplineSurfaceWithKnots {
        u_degree: usize,
        v_degree: usize,
        control_points: Vec<Vec<Point3<f64>>>,
        weights: Option<Vec<Vec<f64>>>,
        u_unique_knots: Vec<f64>,
        v_unique_knots: Vec<f64>,
        u_multiplicities: Vec<usize>,
        v_multiplicities: Vec<usize>,
        u_closed: bool,
        v_closed: bool,
    },
}

impl ExactSurface3D {
    /// Evaluate S(u,v), dS/du, dS/dv, and unit normal N.
    pub fn evaluate_d1(&self, u: f64, v: f64) -> (Point3<f64>, Vector3<f64>, Vector3<f64>, Vector3<f64>) {
        match self {
            Self::Plane { placement } => {
                let du = placement.ref_direction_x;
                let dv = placement.axis_y();
                let pt = placement.location + du * u + dv * v;
                (pt, du, dv, placement.axis_z)
            }
            Self::Cylindrical { placement, radius } => {
                let (su, cu) = u.sin_cos();
                let x_ax = placement.ref_direction_x;
                let y_ax = placement.axis_y();
                let z_ax = placement.axis_z;
                let radial = x_ax * cu + y_ax * su;
                let pt = placement.location + radial * (*radius) + z_ax * v;
                let du = (x_ax * (-su) + y_ax * cu) * (*radius);
                let dv = z_ax;
                let normal = radial.normalize();
                (pt, du, dv, normal)
            }
            Self::Conical {
                placement,
                radius,
                semi_angle_rad,
            } => {
                let (su, cu) = u.sin_cos();
                let tan_a = semi_angle_rad.tan();
                let r_v = *radius + v * tan_a;
                let x_ax = placement.ref_direction_x;
                let y_ax = placement.axis_y();
                let z_ax = placement.axis_z;
                let radial = x_ax * cu + y_ax * su;
                let pt = placement.location + radial * r_v + z_ax * v;
                let du = (x_ax * (-su) + y_ax * cu) * r_v;
                let dv = radial * tan_a + z_ax;
                let cross = du.cross(&dv);
                let normal = if cross.norm_squared() > 1e-18 {
                    cross.normalize()
                } else {
                    z_ax
                };
                (pt, du, dv, normal)
            }
            Self::Spherical { placement, radius } => {
                let (su, cu) = u.sin_cos();
                let (sv, cv) = v.sin_cos();
                let x_ax = placement.ref_direction_x;
                let y_ax = placement.axis_y();
                let z_ax = placement.axis_z;
                let dir = (x_ax * cu + y_ax * su) * cv + z_ax * sv;
                let pt = placement.location + dir * (*radius);
                let du = (x_ax * (-su) + y_ax * cu) * (*radius * cv);
                let dv = ((x_ax * cu + y_ax * su) * (-sv) + z_ax * cv) * (*radius);
                (pt, du, dv, dir.normalize())
            }
            Self::Toroidal {
                placement,
                major_radius,
                minor_radius,
            } => {
                let (su, cu) = u.sin_cos();
                let (sv, cv) = v.sin_cos();
                let x_ax = placement.ref_direction_x;
                let y_ax = placement.axis_y();
                let z_ax = placement.axis_z;
                let u_radial = x_ax * cu + y_ax * su;
                let r_eff = *major_radius + *minor_radius * cv;
                let pt = placement.location + u_radial * r_eff + z_ax * (*minor_radius * sv);
                let du = (x_ax * (-su) + y_ax * cu) * r_eff;
                let dv = (u_radial * (-sv) + z_ax * cv) * (*minor_radius);
                let normal = (u_radial * cv + z_ax * sv).normalize();
                (pt, du, dv, normal)
            }
            Self::BSplineSurfaceWithKnots {
                u_degree,
                v_degree,
                control_points,
                weights,
                u_unique_knots,
                v_unique_knots,
                u_multiplicities,
                v_multiplicities,
                ..
            } => {
                let u_knots = flatten_knot_vector(u_unique_knots, u_multiplicities);
                let v_knots = flatten_knot_vector(v_unique_knots, v_multiplicities);
                let pu = *u_degree;
                let pv = *v_degree;
                let nu = control_points.len() - 1;
                let nv = control_points[0].len() - 1;
                let uc = u.clamp(u_knots[pu], u_knots[nu + 1]);
                let vc = v.clamp(v_knots[pv], v_knots[nv + 1]);
                let span_u = find_span(nu, pu, uc, &u_knots);
                let span_v = find_span(nv, pv, vc, &v_knots);
                let nu_d = ders_basis_funs(span_u, uc, pu, &u_knots, 1);
                let nv_d = ders_basis_funs(span_v, vc, pv, &v_knots, 1);

                let mut a00 = Vector3::zeros();
                let mut a10 = Vector3::zeros();
                let mut a01 = Vector3::zeros();
                let mut w00 = 0.0;
                let mut w10 = 0.0;
                let mut w01 = 0.0;

                for (i, (&b_u0, &b_u1)) in nu_d[0].iter().zip(nu_d[1].iter()).enumerate().take(pu + 1) {
                    let ui = span_u - pu + i;
                    for (j, (&b_v0, &b_v1)) in nv_d[0].iter().zip(nv_d[1].iter()).enumerate().take(pv + 1) {
                        let vj = span_v - pv + j;
                        let wt = weights.as_ref().map_or(1.0, |wg| wg[ui][vj]);
                        let pt_v = control_points[ui][vj].coords;
                        let b00 = b_u0 * b_v0 * wt;
                        let b10 = b_u1 * b_v0 * wt;
                        let b01 = b_u0 * b_v1 * wt;
                        a00 += pt_v * b00;
                        a10 += pt_v * b10;
                        a01 += pt_v * b01;
                        w00 += b00;
                        w10 += b10;
                        w01 += b01;
                    }
                }
                let s = a00 / w00;
                let du = (a10 - s * w10) / w00;
                let dv = (a01 - s * w01) / w00;
                let cross = du.cross(&dv);
                let n = if cross.norm_squared() > 1e-16 {
                    cross.normalize()
                } else {
                    Vector3::z()
                };
                (Point3::from(s), du, dv, n)
            }
        }
    }
}

pub fn flatten_knot_vector(unique_knots: &[f64], mults: &[usize]) -> Vec<f64> {
    let mut flat = Vec::new();
    for (&k, &m) in unique_knots.iter().zip(mults.iter()) {
        for _ in 0..m {
            flat.push(k);
        }
    }
    flat
}

fn wrap_near_angle(u: f64, ref_u: f64) -> f64 {
    let mut out = u;
    while out - ref_u > std::f64::consts::PI {
        out -= std::f64::consts::TAU;
    }
    while out - ref_u < -std::f64::consts::PI {
        out += std::f64::consts::TAU;
    }
    out
}

impl ExactSurface3D {
    /// Project a 3D point onto `(u, v)` surface parameters using closed-form inversion for
    /// analytical surfaces and damped Gauss-Newton inversion for NURBS surfaces.
    pub fn project_point_to_uv(&self, pt: Point3<f64>) -> (f64, f64) {
        match self {
            Self::Plane { placement } => {
                let rel = pt - placement.location;
                (rel.dot(&placement.ref_direction_x), rel.dot(&placement.axis_y()))
            }
            Self::Cylindrical { placement, .. } | Self::Conical { placement, .. } => {
                let rel = pt - placement.location;
                let v = rel.dot(&placement.axis_z);
                let mut u = rel.dot(&placement.axis_y()).atan2(rel.dot(&placement.ref_direction_x));
                if u < -1e-12 {
                    u += std::f64::consts::TAU;
                } else if u < 0.0 {
                    u = 0.0;
                }
                (u, v)
            }
            Self::Spherical { placement, .. } => {
                let rel = pt - placement.location;
                let x = rel.dot(&placement.ref_direction_x);
                let y = rel.dot(&placement.axis_y());
                let z = rel.dot(&placement.axis_z);
                let mut u = y.atan2(x);
                if u < -1e-12 {
                    u += std::f64::consts::TAU;
                } else if u < 0.0 {
                    u = 0.0;
                }
                let v = z.atan2(x.hypot(y));
                (u, v)
            }
            Self::Toroidal {
                placement,
                major_radius,
                ..
            } => {
                let rel = pt - placement.location;
                let x = rel.dot(&placement.ref_direction_x);
                let y = rel.dot(&placement.axis_y());
                let z = rel.dot(&placement.axis_z);
                let mut u = y.atan2(x);
                if u < -1e-12 {
                    u += std::f64::consts::TAU;
                } else if u < 0.0 {
                    u = 0.0;
                }
                let mut v = z.atan2(x.hypot(y) - *major_radius);
                if v < -1e-12 {
                    v += std::f64::consts::TAU;
                } else if v < 0.0 {
                    v = 0.0;
                }
                (u, v)
            }
            Self::BSplineSurfaceWithKnots {
                u_unique_knots,
                v_unique_knots,
                ..
            } => {
                let u_min = *u_unique_knots.first().unwrap_or(&0.0);
                let u_max = *u_unique_knots.last().unwrap_or(&1.0);
                let v_min = *v_unique_knots.first().unwrap_or(&0.0);
                let v_max = *v_unique_knots.last().unwrap_or(&1.0);
                let grid = 16usize;
                let mut best_u = 0.5 * (u_min + u_max);
                let mut best_v = 0.5 * (v_min + v_max);
                let mut best_d2 = f64::MAX;
                for iu in 0..=grid {
                    let u = u_min + (iu as f64 / grid as f64) * (u_max - u_min);
                    for iv in 0..=grid {
                        let v = v_min + (iv as f64 / grid as f64) * (v_max - v_min);
                        let (ps, _, _, _) = self.evaluate_d1(u, v);
                        let d2 = (pt - ps).norm_squared();
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best_u = u;
                            best_v = v;
                        }
                    }
                }
                let mut u = best_u;
                let mut v = best_v;
                for _ in 0..14 {
                    let (ps, su, sv, _) = self.evaluate_d1(u, v);
                    let r = pt - ps;
                    let r2 = r.norm_squared();
                    if r2 < 1e-20 {
                        break;
                    }
                    let e = su.dot(&su);
                    let f = su.dot(&sv);
                    let g = sv.dot(&sv);
                    let det = e * g - f * f;
                    if det.abs() < 1e-22 {
                        break;
                    }
                    let rhs_u = su.dot(&r);
                    let rhs_v = sv.dot(&r);
                    let du = (g * rhs_u - f * rhs_v) / det;
                    let dv = (e * rhs_v - f * rhs_u) / det;
                    let mut alpha = 1.0;
                    let mut accepted = false;
                    while alpha >= 1.0 / 32.0 {
                        let nu = (u + alpha * du).clamp(u_min, u_max);
                        let nv = (v + alpha * dv).clamp(v_min, v_max);
                        let (np, _, _, _) = self.evaluate_d1(nu, nv);
                        if (pt - np).norm_squared() <= r2 + 1e-18 {
                            u = nu;
                            v = nv;
                            accepted = true;
                            break;
                        }
                        alpha *= 0.5;
                    }
                    if !accepted || (du * du + dv * dv).sqrt() < 1e-11 {
                        break;
                    }
                }
                (u, v)
            }
        }
    }
}

fn solve_linear_system(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let mut piv = col;
        let mut max_v = a[col][col].abs();
        for (offset, row) in a[(col + 1)..].iter().enumerate() {
            let v = row[col].abs();
            if v > max_v {
                max_v = v;
                piv = col + 1 + offset;
            }
        }
        if max_v < 1e-16 {
            return None;
        }
        if piv != col {
            a.swap(col, piv);
            b.swap(col, piv);
        }
        let inv = 1.0 / a[col][col];
        for val in a[col][col..].iter_mut() {
            *val *= inv;
        }
        b[col] *= inv;
        let pivot_row = a[col].clone();
        let b_col = b[col];
        for (row_idx, row) in a.iter_mut().enumerate() {
            if row_idx == col {
                continue;
            }
            let factor = row[col];
            if factor.abs() > 1e-18 {
                for (val, pv) in row[col..].iter_mut().zip(pivot_row[col..].iter()) {
                    *val -= factor * pv;
                }
                b[row_idx] -= factor * b_col;
            }
        }
    }
    Some(b)
}

/// Interpolate a smooth clamped cubic `BSplineCurve2D` over parameters `ts[0..n]` -> `uvs[0..n]`.
pub fn interpolate_cubic_bspline_2d(ts: &[f64], uvs: &[Point2<f64>]) -> ParametricCurve2D {
    let n = ts.len().min(uvs.len());
    if n < 2 {
        return ParametricCurve2D::Line2D {
            origin: uvs.first().copied().unwrap_or_else(Point2::origin),
            dir: Vector2::zeros(),
        };
    }
    if n == 2 {
        let dt = (ts[1] - ts[0]).abs().max(1e-12);
        let dir = (uvs[1] - uvs[0]) / dt;
        return ParametricCurve2D::Line2D {
            origin: uvs[0] - dir * ts[0],
            dir,
        };
    }
    let deg = if n >= 4 { 3 } else { n - 1 };
    let t0 = ts[0];
    let t1 = ts[n - 1];
    let mut unique_knots = Vec::new();
    let mut mults = Vec::new();
    unique_knots.push(t0);
    mults.push(deg + 1);
    if n > deg + 1 {
        for j in 1..=(n - deg - 1) {
            let mut sum = 0.0;
            for k in 0..deg {
                sum += ts[j + k];
            }
            unique_knots.push(sum / deg as f64);
            mults.push(1);
        }
    }
    unique_knots.push(t1);
    mults.push(deg + 1);
    let flat = flatten_knot_vector(&unique_knots, &mults);
    let mut mat = vec![vec![0.0; n]; n];
    for (row, &t) in ts.iter().take(n).enumerate() {
        let tc = t.clamp(flat[deg], flat[n]);
        let span = find_span(n - 1, deg, tc, &flat);
        let ders = ders_basis_funs(span, tc, deg, &flat, 0);
        for (j, &val) in ders[0].iter().enumerate().take(deg + 1) {
            mat[row][span - deg + j] = val;
        }
    }
    let rhs_u: Vec<f64> = uvs.iter().take(n).map(|p| p.x).collect();
    let rhs_v: Vec<f64> = uvs.iter().take(n).map(|p| p.y).collect();
    if let (Some(cu), Some(cv)) = (solve_linear_system(mat.clone(), rhs_u), solve_linear_system(mat, rhs_v)) {
        let control_points = (0..n).map(|i| Point2::new(cu[i], cv[i])).collect();
        return ParametricCurve2D::BSplineCurve2D {
            degree: deg,
            control_points,
            weights: None,
            knots: unique_knots,
            multiplicities: mults,
        };
    }
    ParametricCurve2D::BSplineCurve2D {
        degree: 1,
        control_points: uvs[..n].to_vec(),
        weights: None,
        knots: ts[..n].to_vec(),
        multiplicities: {
            let mut m = vec![1; n];
            m[0] = 2;
            m[n - 1] = 2;
            m
        },
    }
}

/// Synthesize a parametric 2D UV trim curve for `edge` lying on `surface`, preserving
/// exact `[edge.t_start, edge.t_end]` parameterization.
pub fn synthesize_pcurve_for_edge(surf: &ExactSurface3D, edge: &TopoEdge) -> ParametricCurve2D {
    let t0 = edge.t_start;
    let t1 = edge.t_end;
    match (surf, &edge.curve_3d) {
        (ExactSurface3D::Plane { placement }, ExactCurve3D::Line { origin, dir }) => {
            let rel = *origin - placement.location;
            let x_ax = placement.ref_direction_x;
            let y_ax = placement.axis_y();
            ParametricCurve2D::Line2D {
                origin: Point2::new(rel.dot(&x_ax), rel.dot(&y_ax)),
                dir: Vector2::new(dir.dot(&x_ax), dir.dot(&y_ax)),
            }
        }
        (ExactSurface3D::Plane { placement }, ExactCurve3D::Circle { placement: cp, radius }) => {
            let x_ax = placement.ref_direction_x;
            let y_ax = placement.axis_y();
            let rel = cp.location - placement.location;
            let center = Point2::new(rel.dot(&x_ax), rel.dot(&y_ax));
            let cx = cp.ref_direction_x;
            let cy = cp.axis_y();
            let axis_u = Vector2::new(cx.dot(&x_ax) * (*radius), cx.dot(&y_ax) * (*radius));
            let axis_v = Vector2::new(cy.dot(&x_ax) * (*radius), cy.dot(&y_ax) * (*radius));
            if (axis_u.x - *radius).abs() < 1e-9
                && axis_u.y.abs() < 1e-9
                && axis_v.x.abs() < 1e-9
                && (axis_v.y - *radius).abs() < 1e-9
            {
                ParametricCurve2D::Circle2D {
                    center,
                    radius: *radius,
                }
            } else {
                ParametricCurve2D::Ellipse2D { center, axis_u, axis_v }
            }
        }
        (
            ExactSurface3D::Plane { placement },
            ExactCurve3D::Ellipse {
                placement: ep,
                semi_axis_1,
                semi_axis_2,
            },
        ) => {
            let x_ax = placement.ref_direction_x;
            let y_ax = placement.axis_y();
            let rel = ep.location - placement.location;
            let center = Point2::new(rel.dot(&x_ax), rel.dot(&y_ax));
            let ex = ep.ref_direction_x;
            let ey = ep.axis_y();
            ParametricCurve2D::Ellipse2D {
                center,
                axis_u: Vector2::new(ex.dot(&x_ax) * (*semi_axis_1), ex.dot(&y_ax) * (*semi_axis_1)),
                axis_v: Vector2::new(ey.dot(&x_ax) * (*semi_axis_2), ey.dot(&y_ax) * (*semi_axis_2)),
            }
        }
        (
            ExactSurface3D::Plane { placement },
            ExactCurve3D::BSplineWithKnots {
                degree,
                control_points,
                weights,
                unique_knots,
                knot_multiplicities,
                ..
            },
        ) => {
            let x_ax = placement.ref_direction_x;
            let y_ax = placement.axis_y();
            let pts_2d = control_points
                .iter()
                .map(|p| {
                    let rel = *p - placement.location;
                    Point2::new(rel.dot(&x_ax), rel.dot(&y_ax))
                })
                .collect();
            ParametricCurve2D::BSplineCurve2D {
                degree: *degree,
                control_points: pts_2d,
                weights: weights.clone(),
                knots: unique_knots.clone(),
                multiplicities: knot_multiplicities.clone(),
            }
        }
        (
            ExactSurface3D::Cylindrical { placement: sp, .. } | ExactSurface3D::Conical { placement: sp, .. },
            ExactCurve3D::Line { origin, dir },
        ) => {
            let t_mid = 0.5 * (t0 + t1);
            let (p_mid, _) = edge.curve_3d.evaluate_d1(t_mid);
            let rel_m = p_mid - sp.location;
            let mut u0 = rel_m.dot(&sp.axis_y()).atan2(rel_m.dot(&sp.ref_direction_x));
            if u0 < -1e-12 {
                u0 += std::f64::consts::TAU;
            } else if u0 < 0.0 {
                u0 = 0.0;
            }
            let v0 = (*origin - sp.location).dot(&sp.axis_z);
            let dv = dir.dot(&sp.axis_z);
            ParametricCurve2D::Line2D {
                origin: Point2::new(u0, v0),
                dir: Vector2::new(0.0, dv),
            }
        }
        (
            ExactSurface3D::Cylindrical { placement: sp, .. } | ExactSurface3D::Conical { placement: sp, .. },
            ExactCurve3D::Circle { placement: cp, .. },
        ) if cp.axis_z.dot(&sp.axis_z).abs() > 1.0 - 1e-6 => {
            let s = if cp.axis_z.dot(&sp.axis_z) >= 0.0 { 1.0 } else { -1.0 };
            let mut u0 = cp
                .ref_direction_x
                .dot(&sp.axis_y())
                .atan2(cp.ref_direction_x.dot(&sp.ref_direction_x));
            if u0 < -1e-12 {
                u0 += std::f64::consts::TAU;
            } else if u0 < 0.0 {
                u0 = 0.0;
            }
            let v0 = (cp.location - sp.location).dot(&sp.axis_z);
            ParametricCurve2D::Line2D {
                origin: Point2::new(u0, v0),
                dir: Vector2::new(s, 0.0),
            }
        }
        _ => {
            let (u_per, v_per) = match surf {
                ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } => (true, false),
                ExactSurface3D::Spherical { .. } => (true, false),
                ExactSurface3D::Toroidal { .. } => (true, true),
                ExactSurface3D::BSplineSurfaceWithKnots { u_closed, v_closed, .. } => (*u_closed, *v_closed),
                _ => (false, false),
            };
            let samples = 65usize;
            let mut ts = Vec::with_capacity(samples);
            let mut uvs: Vec<Point2<f64>> = Vec::with_capacity(samples);
            for k in 0..samples {
                let s = k as f64 / (samples - 1) as f64;
                let t = t0 + s * (t1 - t0);
                let (p3, _) = edge.curve_3d.evaluate_d1(t);
                let (mut u, mut v) = surf.project_point_to_uv(p3);
                if let Some(&prev) = uvs.last() {
                    if u_per {
                        u = wrap_near_angle(u, prev.x);
                    }
                    if v_per {
                        v = wrap_near_angle(v, prev.y);
                    }
                }
                ts.push(t);
                uvs.push(Point2::new(u, v));
            }
            interpolate_cubic_bspline_2d(&ts, &uvs)
        }
    }
}

pub fn eval_rational_bspline_curve_d1(
    p: usize,
    ctrl_pts: &[Point3<f64>],
    weights: Option<&[f64]>,
    knots: &[f64],
    t: f64,
) -> (Point3<f64>, Vector3<f64>) {
    let n = ctrl_pts.len() - 1;
    let t_clamped = t.clamp(knots[p], knots[n + 1]);
    let span = find_span(n, p, t_clamped, knots);
    let ders = ders_basis_funs(span, t_clamped, p, knots, 1.min(p));

    let mut cw = Vector3::zeros();
    let mut dcw = Vector3::zeros();
    let mut w_sum = 0.0;
    let mut dw_sum = 0.0;

    for (j, &d0) in ders[0].iter().enumerate().take(p + 1) {
        let idx = span - p + j;
        let w = weights.map_or(1.0, |ws| ws[idx]);
        let pt = ctrl_pts[idx].coords;
        cw += pt * (d0 * w);
        w_sum += d0 * w;
        if p >= 1 {
            let d1 = ders[1][j];
            dcw += pt * (d1 * w);
            dw_sum += d1 * w;
        }
    }

    let c_pt = cw / w_sum;
    let c_deriv = (dcw * w_sum - cw * dw_sum) / (w_sum * w_sum);
    (Point3::from(c_pt), c_deriv)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopoVertex {
    pub id: u32,
    pub point: Point3<f64>,
    pub tolerance: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopoEdge {
    pub id: u32,
    pub start_vertex_id: u32,
    pub end_vertex_id: u32,
    pub curve_3d: ExactCurve3D,
    pub t_start: f64,
    pub t_end: f64,
    pub same_sense: bool,
    pub tolerance: f64,
    pub provenance_feature: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopoOrientedCoEdge {
    pub edge_id: u32,
    pub orientation: bool,
    pub pcurve_uv: Option<ParametricCurve2D>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopoLoop {
    pub id: u32,
    pub is_outer_bound: bool,
    pub coedges: Vec<TopoOrientedCoEdge>,
    pub orientation: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopoAdvancedFace {
    pub id: u32,
    pub surface: ExactSurface3D,
    pub same_sense: bool,
    pub bounds: Vec<TopoLoop>,
    pub provenance_feature: String,
    pub rgb_color: Option<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopoShell {
    pub id: u32,
    pub is_closed: bool,
    pub face_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExactManifoldSolidBRep {
    pub name: String,
    pub outer_shell: TopoShell,
    pub void_shells: Vec<TopoShell>,
    pub vertices: BTreeMap<u32, TopoVertex>,
    pub edges: BTreeMap<u32, TopoEdge>,
    pub faces: BTreeMap<u32, TopoAdvancedFace>,
    pub pmi_annotations: Vec<StepPmiAnnotation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StepPmiAnnotation {
    DatumFeature {
        label: String,
        target_face_ids: Vec<u32>,
    },
    DimensionalSizeWithTolerance {
        name: String,
        nominal_mm: f64,
        upper_dev_mm: f64,
        lower_dev_mm: f64,
        target_face_ids: Vec<u32>,
    },
    GeometricTolerance {
        kind: String,
        tolerance_zone_mm: f64,
        datum_refs: Vec<String>,
        target_face_ids: Vec<u32>,
    },
}

impl ExactManifoldSolidBRep {
    /// Apply a proper rigid transformation (translation + rotation) while preserving all
    /// analytical surfaces, 3D curves, 2D PCurves, Euler-Poincare and Three-Curve invariants.
    pub fn transformed_isometry(&self, iso: &Isometry3<f64>) -> Self {
        let mut out = self.clone();
        for v in out.vertices.values_mut() {
            v.point = iso.transform_point(&v.point);
        }
        for e in out.edges.values_mut() {
            e.curve_3d = match &e.curve_3d {
                ExactCurve3D::Line { origin, dir } => ExactCurve3D::Line {
                    origin: iso.transform_point(origin),
                    dir: iso.rotation * (*dir),
                },
                ExactCurve3D::Circle { placement, radius } => ExactCurve3D::Circle {
                    placement: placement.transformed_isometry(iso),
                    radius: *radius,
                },
                ExactCurve3D::Ellipse {
                    placement,
                    semi_axis_1,
                    semi_axis_2,
                } => ExactCurve3D::Ellipse {
                    placement: placement.transformed_isometry(iso),
                    semi_axis_1: *semi_axis_1,
                    semi_axis_2: *semi_axis_2,
                },
                ExactCurve3D::BSplineWithKnots {
                    degree,
                    control_points,
                    weights,
                    unique_knots,
                    knot_multiplicities,
                    is_closed,
                } => ExactCurve3D::BSplineWithKnots {
                    degree: *degree,
                    control_points: control_points.iter().map(|pt| iso.transform_point(pt)).collect(),
                    weights: weights.clone(),
                    unique_knots: unique_knots.clone(),
                    knot_multiplicities: knot_multiplicities.clone(),
                    is_closed: *is_closed,
                },
            };
        }
        for f in out.faces.values_mut() {
            f.surface = match &f.surface {
                ExactSurface3D::Plane { placement } => ExactSurface3D::Plane {
                    placement: placement.transformed_isometry(iso),
                },
                ExactSurface3D::Cylindrical { placement, radius } => ExactSurface3D::Cylindrical {
                    placement: placement.transformed_isometry(iso),
                    radius: *radius,
                },
                ExactSurface3D::Conical {
                    placement,
                    radius,
                    semi_angle_rad,
                } => ExactSurface3D::Conical {
                    placement: placement.transformed_isometry(iso),
                    radius: *radius,
                    semi_angle_rad: *semi_angle_rad,
                },
                ExactSurface3D::Spherical { placement, radius } => ExactSurface3D::Spherical {
                    placement: placement.transformed_isometry(iso),
                    radius: *radius,
                },
                ExactSurface3D::Toroidal {
                    placement,
                    major_radius,
                    minor_radius,
                } => ExactSurface3D::Toroidal {
                    placement: placement.transformed_isometry(iso),
                    major_radius: *major_radius,
                    minor_radius: *minor_radius,
                },
                ExactSurface3D::BSplineSurfaceWithKnots {
                    u_degree,
                    v_degree,
                    control_points,
                    weights,
                    u_unique_knots,
                    v_unique_knots,
                    u_multiplicities,
                    v_multiplicities,
                    u_closed,
                    v_closed,
                } => ExactSurface3D::BSplineSurfaceWithKnots {
                    u_degree: *u_degree,
                    v_degree: *v_degree,
                    control_points: control_points
                        .iter()
                        .map(|row| row.iter().map(|pt| iso.transform_point(pt)).collect())
                        .collect(),
                    weights: weights.clone(),
                    u_unique_knots: u_unique_knots.clone(),
                    v_unique_knots: v_unique_knots.clone(),
                    u_multiplicities: u_multiplicities.clone(),
                    v_multiplicities: v_multiplicities.clone(),
                    u_closed: *u_closed,
                    v_closed: *v_closed,
                },
            };
        }
        out
    }

    /// Translate this exact B-Rep solid by `[dx, dy, dz]` without degrading topology.
    pub fn translated(&self, delta: [f64; 3]) -> Self {
        let iso = Isometry3::translation(delta[0], delta[1], delta[2]);
        self.transformed_isometry(&iso)
    }

    /// Verify Euler-Poincare characteristic: V - E + F - (L - F) = 2 * (S - G).
    pub fn validate_euler_poincare(&self, expected_genus: isize) -> Result<(), String> {
        let v = self.vertices.len() as isize;
        let e = self.edges.len() as isize;
        let f = self.faces.len() as isize;
        let l: isize = self.faces.values().map(|fc| fc.bounds.len() as isize).sum();
        let s = 1 + self.void_shells.len() as isize;
        let lhs = v - e + f - (l - f);
        let rhs = 2 * (s - expected_genus);
        if lhs != rhs {
            return Err(format!(
                "Euler-Poincare mismatch: V({}) - E({}) + F({}) - (L({}) - F({})) = {} != 2*(S({}) - G({})) = {}",
                v, e, f, l, f, lhs, s, expected_genus, rhs
            ));
        }
        Ok(())
    }

    /// Verify strict closed 2-manifold invariants for arbitrary topological genus `G >= 0`:
    /// balanced half-edge pairing `(fwd == rev == 1)`, valid closed vertex/edge chains,
    /// no dangling edges, and vertex-to-curve endpoint consistency.
    pub fn validate_closed_manifold(&self) -> Result<isize, String> {
        if self.faces.is_empty() || self.edges.is_empty() || self.vertices.is_empty() {
            return Err("Empty B-Rep topology".into());
        }
        for &fid in &self.outer_shell.face_ids {
            if !self.faces.contains_key(&fid) {
                return Err(format!("Outer shell references missing face {}", fid));
            }
        }
        let mut edge_dir_counts: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
        for (&eid, edge) in &self.edges {
            let v_start = self
                .vertices
                .get(&edge.start_vertex_id)
                .ok_or_else(|| format!("Edge {} missing start vertex {}", eid, edge.start_vertex_id))?;
            let v_end = self
                .vertices
                .get(&edge.end_vertex_id)
                .ok_or_else(|| format!("Edge {} missing end vertex {}", eid, edge.end_vertex_id))?;
            let ep_tol = edge.tolerance.max(v_start.tolerance).max(v_end.tolerance).max(0.05);
            let (p_s, _) = edge.curve_3d.evaluate_d1(edge.t_start);
            let (p_e, _) = edge.curve_3d.evaluate_d1(edge.t_end);
            if (p_s - v_start.point).norm() > ep_tol {
                return Err(format!(
                    "Edge {} start point mismatch: dist={:.4} > tol={:.4}",
                    eid,
                    (p_s - v_start.point).norm(),
                    ep_tol
                ));
            }
            if (p_e - v_end.point).norm() > ep_tol {
                return Err(format!(
                    "Edge {} end point mismatch: dist={:.4} > tol={:.4}",
                    eid,
                    (p_e - v_end.point).norm(),
                    ep_tol
                ));
            }
        }
        for face in self.faces.values() {
            if face.bounds.is_empty() {
                return Err(format!("Face {} has no boundary loops", face.id));
            }
            for lp in &face.bounds {
                if lp.coedges.is_empty() {
                    return Err(format!("Face {} loop {} is empty", face.id, lp.id));
                }
                let n = lp.coedges.len();
                for i in 0..n {
                    let ce = &lp.coedges[i];
                    let ce_next = &lp.coedges[(i + 1) % n];
                    let e = self
                        .edges
                        .get(&ce.edge_id)
                        .ok_or_else(|| format!("Missing edge {}", ce.edge_id))?;
                    let e_next = self
                        .edges
                        .get(&ce_next.edge_id)
                        .ok_or_else(|| format!("Missing edge {}", ce_next.edge_id))?;
                    let end_v = if ce.orientation {
                        e.end_vertex_id
                    } else {
                        e.start_vertex_id
                    };
                    let start_next = if ce_next.orientation {
                        e_next.start_vertex_id
                    } else {
                        e_next.end_vertex_id
                    };
                    if end_v != start_next {
                        return Err(format!(
                            "Disconnected loop {} on face {}: edge {} ends at v{} != edge {} starts at v{}",
                            lp.id, face.id, ce.edge_id, end_v, ce_next.edge_id, start_next
                        ));
                    }
                    let counts = edge_dir_counts.entry(ce.edge_id).or_insert((0, 0));
                    if ce.orientation {
                        counts.0 += 1;
                    } else {
                        counts.1 += 1;
                    }
                }
            }
        }
        for (&eid, &(fwd, rev)) in &edge_dir_counts {
            if fwd != 1 || rev != 1 {
                return Err(format!(
                    "Non-manifold edge {}: fwd={}, rev={} (expected 1/1)",
                    eid, fwd, rev
                ));
            }
        }
        if edge_dir_counts.len() != self.edges.len() {
            return Err(format!(
                "Dangling edges detected: {} used vs {} total",
                edge_dir_counts.len(),
                self.edges.len()
            ));
        }
        // Count connected shell components via shared edge adjacency.
        let mut edge_to_fids: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (&fid, face) in &self.faces {
            for lp in &face.bounds {
                for ce in &lp.coedges {
                    edge_to_fids.entry(ce.edge_id).or_default().push(fid);
                }
            }
        }
        let mut visited: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
        let mut comp_count: isize = 0;
        for &start_fid in self.faces.keys() {
            if !visited.insert(start_fid) {
                continue;
            }
            comp_count += 1;
            let mut stack = vec![start_fid];
            while let Some(fid) = stack.pop() {
                if let Some(fc) = self.faces.get(&fid) {
                    for lp in &fc.bounds {
                        for ce in &lp.coedges {
                            if let Some(nbrs) = edge_to_fids.get(&ce.edge_id) {
                                for &nfid in nbrs {
                                    if visited.insert(nfid) {
                                        stack.push(nfid);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let v = self.vertices.len() as isize;
        let e = self.edges.len() as isize;
        let f = self.faces.len() as isize;
        let l: isize = self.faces.values().map(|fc| fc.bounds.len() as isize).sum();
        let s = comp_count.max(1 + self.void_shells.len() as isize);
        let lhs = v - e + f - (l - f);
        if lhs % 2 != 0 {
            return Err(format!("Odd Euler characteristic {}", lhs));
        }
        let genus = s - lhs / 2;
        if genus < 0 {
            return Err(format!("Invalid negative genus {} (lhs={})", genus, lhs));
        }
        Ok(genus)
    }

    /// Populate `pcurve_uv` on any CoEdge currently holding `None` by synthesizing an
    /// exact analytical or high-order spline 2D PCurve matching the face surface and 3D curve.
    pub fn populate_missing_pcurves(&mut self) {
        for face in self.faces.values_mut() {
            for lp in &mut face.bounds {
                for ce in &mut lp.coedges {
                    if ce.pcurve_uv.is_none() {
                        if let Some(edge) = self.edges.get(&ce.edge_id) {
                            ce.pcurve_uv = Some(synthesize_pcurve_for_edge(&face.surface, edge));
                        }
                    }
                }
            }
        }
    }

    /// Verify Three-Curve Consistency invariant for every CoEdge:
    /// `||C_3D(t) - S(u(t), v(t))||_2 <= tol`.
    /// CoEdges with `pcurve_uv: None` are NOT silently skipped: the 3D curve is projected onto the
    /// face's underlying surface by surface type and verified to lie on the surface within `max_tol_mm`.
    pub fn validate_three_curve_consistency(&self, max_tol_mm: f64) -> Result<f64, String> {
        let mut worst = 0.0f64;
        for face in self.faces.values() {
            for lp in &face.bounds {
                for ce in &lp.coedges {
                    let edge = self
                        .edges
                        .get(&ce.edge_id)
                        .ok_or_else(|| format!("Missing edge {}", ce.edge_id))?;
                    let samples = 16;
                    for k in 0..=samples {
                        let s = k as f64 / samples as f64;
                        let t = edge.t_start + s * (edge.t_end - edge.t_start);
                        let (p3, _) = edge.curve_3d.evaluate_d1(t);
                        let (u, v) = match &ce.pcurve_uv {
                            Some(pc) => {
                                let uv = pc.evaluate(t);
                                (uv.x, uv.y)
                            }
                            None => face.surface.project_point_to_uv(p3),
                        };
                        let (ps, _, _, _) = face.surface.evaluate_d1(u, v);
                        let err = (p3 - ps).norm();
                        worst = worst.max(err);
                        if err > max_tol_mm {
                            return Err(format!(
                                "Three-curve consistency violation on face {} edge {} (pcurve={}) at t={}: err={} > tol={}",
                                face.id,
                                edge.id,
                                ce.pcurve_uv.is_some(),
                                t,
                                err,
                                max_tol_mm
                            ));
                        }
                    }
                }
            }
        }
        Ok(worst)
    }

    /// Strict dual-domain validation: every CoEdge MUST carry an explicit `Some(pcurve_uv)` AND
    /// pass `validate_three_curve_consistency(max_tol_mm)`.
    pub fn validate_strict_three_curve_consistency(&self, max_tol_mm: f64) -> Result<f64, String> {
        for face in self.faces.values() {
            for lp in &face.bounds {
                for ce in &lp.coedges {
                    if ce.pcurve_uv.is_none() {
                        return Err(format!(
                            "Missing explicit pcurve_uv on face {} edge {}",
                            face.id, ce.edge_id
                        ));
                    }
                }
            }
        }
        self.validate_three_curve_consistency(max_tol_mm)
    }

    /// Build a canonical exact Dual-Domain B-Rep rectangular prism [0..dx] x [0..dy] x [0..dz]
    /// with full 3D curves AND 2D PCurves satisfying Euler V=8, E=12, F=6, L=6, G=0.
    pub fn make_exact_box(dx: f64, dy: f64, dz: f64, name: &str, feature_tag: &str) -> Self {
        let mut vertices = BTreeMap::new();
        let pts = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(dx, 0.0, 0.0),
            Point3::new(dx, dy, 0.0),
            Point3::new(0.0, dy, 0.0),
            Point3::new(0.0, 0.0, dz),
            Point3::new(dx, 0.0, dz),
            Point3::new(dx, dy, dz),
            Point3::new(0.0, dy, dz),
        ];
        for (i, pt) in pts.iter().enumerate() {
            let vid = (i + 1) as u32;
            vertices.insert(
                vid,
                TopoVertex {
                    id: vid,
                    point: *pt,
                    tolerance: 1e-7,
                },
            );
        }

        // 12 edges
        let edge_pairs: [(u32, u32); 12] = [
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 1), // bottom 1..=4
            (5, 6),
            (6, 7),
            (7, 8),
            (8, 5), // top 5..=8
            (1, 5),
            (2, 6),
            (3, 7),
            (4, 8), // verticals 9..=12
        ];
        let mut edges = BTreeMap::new();
        for (idx, &(v0, v1)) in edge_pairs.iter().enumerate() {
            let eid = (idx + 1) as u32;
            let p0 = vertices[&v0].point;
            let p1 = vertices[&v1].point;
            let diff = p1 - p0;
            let len = diff.norm();
            edges.insert(
                eid,
                TopoEdge {
                    id: eid,
                    start_vertex_id: v0,
                    end_vertex_id: v1,
                    curve_3d: ExactCurve3D::Line {
                        origin: p0,
                        dir: diff / len,
                    },
                    t_start: 0.0,
                    t_end: len,
                    same_sense: true,
                    tolerance: 1e-7,
                    provenance_feature: feature_tag.to_string(),
                },
            );
        }

        let make_pcurve_on_plane = |edge: &TopoEdge, plane: &Axis2Placement3D| -> ParametricCurve2D {
            let x_ax = plane.ref_direction_x;
            let y_ax = plane.axis_y();
            let (p0, d3) = edge.curve_3d.evaluate_d1(0.0);
            let rel = p0 - plane.location;
            ParametricCurve2D::Line2D {
                origin: Point2::new(rel.dot(&x_ax), rel.dot(&y_ax)),
                dir: Vector2::new(d3.dot(&x_ax), d3.dot(&y_ax)),
            }
        };

        // 6 faces with outward normals and CCW outer loops
        let face_specs: [(u32, Axis2Placement3D, [(u32, bool); 4]); 6] = [
            (
                1,
                Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), -Vector3::z(), Vector3::x()),
                [(4, false), (3, false), (2, false), (1, false)],
            ),
            (
                2,
                Axis2Placement3D::new(Point3::new(0.0, 0.0, dz), Vector3::z(), Vector3::x()),
                [(5, true), (6, true), (7, true), (8, true)],
            ),
            (
                3,
                Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), -Vector3::y(), Vector3::x()),
                [(1, true), (10, true), (5, false), (9, false)],
            ),
            (
                4,
                Axis2Placement3D::new(Point3::new(dx, 0.0, 0.0), Vector3::x(), Vector3::y()),
                [(2, true), (11, true), (6, false), (10, false)],
            ),
            (
                5,
                Axis2Placement3D::new(Point3::new(0.0, dy, 0.0), Vector3::y(), -Vector3::x()),
                [(3, true), (12, true), (7, false), (11, false)],
            ),
            (
                6,
                Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), -Vector3::x(), -Vector3::y()),
                [(4, true), (9, true), (8, false), (12, false)],
            ),
        ];

        let mut faces = BTreeMap::new();
        let mut face_ids = Vec::new();
        for (fid, placement, edge_list) in face_specs {
            let coedges = edge_list
                .iter()
                .map(|&(eid, ori)| TopoOrientedCoEdge {
                    edge_id: eid,
                    orientation: ori,
                    pcurve_uv: Some(make_pcurve_on_plane(&edges[&eid], &placement)),
                })
                .collect();
            faces.insert(
                fid,
                TopoAdvancedFace {
                    id: fid,
                    surface: ExactSurface3D::Plane { placement },
                    same_sense: true,
                    bounds: vec![TopoLoop {
                        id: fid * 10,
                        is_outer_bound: true,
                        coedges,
                        orientation: true,
                    }],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: Some([0.74, 0.78, 0.84]),
                },
            );
            face_ids.push(fid);
        }

        Self {
            name: name.to_string(),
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
        }
    }

    /// Build an exact closed Dual-Domain B-Rep cylinder (V=2, E=3, F=3, L=3, G=0) with seam edge.
    pub fn make_exact_cylinder(
        radius: f64,
        height: f64,
        placement: Axis2Placement3D,
        name: &str,
        feature_tag: &str,
    ) -> Self {
        let mut vertices = BTreeMap::new();
        let p_bot = placement.location + placement.ref_direction_x * radius;
        let p_top = p_bot + placement.axis_z * height;
        vertices.insert(
            1,
            TopoVertex {
                id: 1,
                point: p_bot,
                tolerance: 1e-7,
            },
        );
        vertices.insert(
            2,
            TopoVertex {
                id: 2,
                point: p_top,
                tolerance: 1e-7,
            },
        );

        let top_placement = Axis2Placement3D::new(
            placement.location + placement.axis_z * height,
            placement.axis_z,
            placement.ref_direction_x,
        );
        let bot_placement = placement;

        let mut edges = BTreeMap::new();
        edges.insert(
            1,
            TopoEdge {
                id: 1,
                start_vertex_id: 1,
                end_vertex_id: 1,
                curve_3d: ExactCurve3D::Circle { placement, radius },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        edges.insert(
            2,
            TopoEdge {
                id: 2,
                start_vertex_id: 2,
                end_vertex_id: 2,
                curve_3d: ExactCurve3D::Circle {
                    placement: top_placement,
                    radius,
                },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        edges.insert(
            3,
            TopoEdge {
                id: 3,
                start_vertex_id: 1,
                end_vertex_id: 2,
                curve_3d: ExactCurve3D::Line {
                    origin: p_bot,
                    dir: placement.axis_z,
                },
                t_start: 0.0,
                t_end: height,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        let mut faces = BTreeMap::new();
        // Cylindrical lateral face
        faces.insert(
            1,
            TopoAdvancedFace {
                id: 1,
                surface: ExactSurface3D::Cylindrical { placement, radius },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: 10,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: 1,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, 0.0),
                                dir: Vector2::new(1.0, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 3,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(std::f64::consts::TAU, 0.0),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 2,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, height),
                                dir: Vector2::new(1.0, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 3,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, 0.0),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.70, 0.76, 0.85]),
            },
        );

        // Bottom cap plane (same_sense = false -> outward normal is -axis_z)
        faces.insert(
            2,
            TopoAdvancedFace {
                id: 2,
                surface: ExactSurface3D::Plane {
                    placement: bot_placement,
                },
                same_sense: false,
                bounds: vec![TopoLoop {
                    id: 20,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: 1,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Circle2D {
                            center: Point2::origin(),
                            radius,
                        }),
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.70, 0.76, 0.85]),
            },
        );

        // Top cap plane
        faces.insert(
            3,
            TopoAdvancedFace {
                id: 3,
                surface: ExactSurface3D::Plane {
                    placement: top_placement,
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: 30,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: 2,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Circle2D {
                            center: Point2::origin(),
                            radius,
                        }),
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.70, 0.76, 0.85]),
            },
        );

        Self {
            name: name.to_string(),
            outer_shell: TopoShell {
                id: 1,
                is_closed: true,
                face_ids: vec![1, 2, 3],
            },
            void_shells: vec![],
            vertices,
            edges,
            faces,
            pmi_annotations: vec![],
        }
    }

    /// Build an exact closed Dual-Domain B-Rep **cone / frustum** (WP-K7, contract v3.5 D18 #2).
    ///
    /// `placement.location` is the **base** circle centre; the top circle (radius `r2`) sits at
    /// `placement.location + placement.axis_z * height`. `r2 == 0` is the apex cone: the lateral
    /// face then closes through the two seam coedges and there is no top cap (V=2, E=2, F=2).
    /// For `r2 > 0` the topology is the cylinder's (V=2, E=3, F=3) with a `CONICAL_SURFACE` in
    /// place of the cylindrical sleeve and a `CIRCLE` of radius `r2` on top.
    ///
    /// The seam is a straight generator; its 3D parameter is arc length (`t in [0, L]`) while the
    /// surface parameter `v` is the axial coordinate, so its pcurve direction is `height / L` in
    /// `v` — this is what keeps the Three-Curve invariant exact instead of off by `cos(alpha)`.
    pub fn make_exact_cone(
        r1: f64,
        r2: f64,
        height: f64,
        placement: Axis2Placement3D,
        name: &str,
        feature_tag: &str,
    ) -> Self {
        let axis_z = placement.axis_z;
        let x_axis = placement.ref_direction_x;
        let apex = r2 <= 1e-12;
        let p_bot = placement.location + x_axis * r1;
        let p_top = placement.location + axis_z * height + x_axis * r2;
        let semi_angle_rad = ((r2 - r1) / height).atan();
        let seam_len = (((r2 - r1) * (r2 - r1)) + height * height).sqrt();
        let seam_dir = (p_top - p_bot) / seam_len;

        let mut vertices = BTreeMap::new();
        vertices.insert(
            1,
            TopoVertex {
                id: 1,
                point: p_bot,
                tolerance: 1e-7,
            },
        );
        vertices.insert(
            2,
            TopoVertex {
                id: 2,
                point: p_top,
                tolerance: 1e-7,
            },
        );

        let top_placement = Axis2Placement3D::new(placement.location + axis_z * height, axis_z, x_axis);
        let mut edges = BTreeMap::new();
        edges.insert(
            1,
            TopoEdge {
                id: 1,
                start_vertex_id: 1,
                end_vertex_id: 1,
                curve_3d: ExactCurve3D::Circle { placement, radius: r1 },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        let mut next_edge = 2u32;
        if !apex {
            edges.insert(
                next_edge,
                TopoEdge {
                    id: next_edge,
                    start_vertex_id: 2,
                    end_vertex_id: 2,
                    curve_3d: ExactCurve3D::Circle {
                        placement: top_placement,
                        radius: r2,
                    },
                    t_start: 0.0,
                    t_end: std::f64::consts::TAU,
                    same_sense: true,
                    tolerance: 1e-7,
                    provenance_feature: feature_tag.to_string(),
                },
            );
            next_edge += 1;
        }
        let seam_edge = next_edge;
        edges.insert(
            seam_edge,
            TopoEdge {
                id: seam_edge,
                start_vertex_id: 1,
                end_vertex_id: 2,
                curve_3d: ExactCurve3D::Line {
                    origin: p_bot,
                    dir: seam_dir,
                },
                t_start: 0.0,
                t_end: seam_len,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        // Lateral conical face. `v` of `ExactSurface3D::Conical` is the axial coordinate; the
        // bottom circle (v=0) and the seam (u=const) carry the pcurves listed below.
        let v_over_t = height / seam_len;
        let mut lateral_coedges = vec![
            TopoOrientedCoEdge {
                edge_id: 1,
                orientation: true,
                pcurve_uv: Some(ParametricCurve2D::Line2D {
                    origin: Point2::new(0.0, 0.0),
                    dir: Vector2::new(1.0, 0.0),
                }),
            },
            TopoOrientedCoEdge {
                edge_id: seam_edge,
                orientation: true,
                pcurve_uv: Some(ParametricCurve2D::Line2D {
                    origin: Point2::new(std::f64::consts::TAU, 0.0),
                    dir: Vector2::new(0.0, v_over_t),
                }),
            },
        ];
        if !apex {
            lateral_coedges.push(TopoOrientedCoEdge {
                edge_id: 2,
                orientation: false,
                pcurve_uv: Some(ParametricCurve2D::Line2D {
                    origin: Point2::new(0.0, height),
                    dir: Vector2::new(1.0, 0.0),
                }),
            });
        }
        lateral_coedges.push(TopoOrientedCoEdge {
            edge_id: seam_edge,
            orientation: false,
            pcurve_uv: Some(ParametricCurve2D::Line2D {
                origin: Point2::new(0.0, 0.0),
                dir: Vector2::new(0.0, v_over_t),
            }),
        });

        let mut faces = BTreeMap::new();
        faces.insert(
            1,
            TopoAdvancedFace {
                id: 1,
                surface: ExactSurface3D::Conical {
                    placement,
                    radius: r1,
                    semi_angle_rad,
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: 10,
                    is_outer_bound: true,
                    coedges: lateral_coedges,
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.70, 0.76, 0.85]),
            },
        );
        // Bottom cap (outward normal -axis_z, same_sense = false).
        faces.insert(
            2,
            TopoAdvancedFace {
                id: 2,
                surface: ExactSurface3D::Plane { placement },
                same_sense: false,
                bounds: vec![TopoLoop {
                    id: 20,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: 1,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Circle2D {
                            center: Point2::origin(),
                            radius: r1,
                        }),
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.70, 0.76, 0.85]),
            },
        );
        if !apex {
            faces.insert(
                3,
                TopoAdvancedFace {
                    id: 3,
                    surface: ExactSurface3D::Plane {
                        placement: top_placement,
                    },
                    same_sense: true,
                    bounds: vec![TopoLoop {
                        id: 30,
                        is_outer_bound: true,
                        coedges: vec![TopoOrientedCoEdge {
                            edge_id: 2,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Circle2D {
                                center: Point2::origin(),
                                radius: r2,
                            }),
                        }],
                        orientation: true,
                    }],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: Some([0.70, 0.76, 0.85]),
                },
            );
        }

        let face_ids: Vec<u32> = if apex { vec![1, 2] } else { vec![1, 2, 3] };
        Self {
            name: name.to_string(),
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
        }
    }

    /// Build an exact closed Dual-Domain B-Rep **torus** (WP-K7, contract v3.5 D18 #3).
    ///
    /// Topology is the canonical torus (V=1, E=2, F=1, L=1, genus 1): one vertex on the u-seam
    /// at `u=0, v=0`, the u-circle (major ring at tube angle 0) and the v-circle (meridian). The
    /// single face's loop uses both edges twice, which is exactly the closed 2-manifold pairing
    /// the validator requires. UV parameterisation is `u` = angle about the axis,
    /// `v` = angle about the tube, both in `[0, 2*pi)`; the loop's pcurves therefore cover the
    /// full `[0, 2*pi] x [0, 2*pi]` square in CCW order (so the Gauss volume integrand keeps its
    /// sign).
    pub fn make_exact_torus(
        major_radius: f64,
        minor_radius: f64,
        placement: Axis2Placement3D,
        name: &str,
        feature_tag: &str,
    ) -> Self {
        let x_axis = placement.ref_direction_x;
        let y_axis = placement.axis_y();
        let seed = placement.location + x_axis * (major_radius + minor_radius);

        let mut vertices = BTreeMap::new();
        vertices.insert(
            1,
            TopoVertex {
                id: 1,
                point: seed,
                tolerance: 1e-7,
            },
        );

        let mut edges = BTreeMap::new();
        // u-circle: the major ring at v = 0 (tube angle 0).
        edges.insert(
            1,
            TopoEdge {
                id: 1,
                start_vertex_id: 1,
                end_vertex_id: 1,
                curve_3d: ExactCurve3D::Circle {
                    placement,
                    radius: major_radius + minor_radius,
                },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        // v-circle: the meridian at u = 0, centred on the ring line. Its parameter runs so that
        // `v_angle = t` (the surface's second parameter), which keeps the pcurve a unit-speed line.
        let meridian_placement = Axis2Placement3D::new(placement.location + x_axis * major_radius, -y_axis, x_axis);
        edges.insert(
            2,
            TopoEdge {
                id: 2,
                start_vertex_id: 1,
                end_vertex_id: 1,
                curve_3d: ExactCurve3D::Circle {
                    placement: meridian_placement,
                    radius: minor_radius,
                },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        let tau = std::f64::consts::TAU;
        let faces = BTreeMap::from([(
            1u32,
            TopoAdvancedFace {
                id: 1,
                surface: ExactSurface3D::Toroidal {
                    placement,
                    major_radius,
                    minor_radius,
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: 10,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: 1,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, 0.0),
                                dir: Vector2::new(1.0, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 2,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(tau, 0.0),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 1,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, tau),
                                dir: Vector2::new(1.0, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 2,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, 0.0),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.70, 0.76, 0.85]),
            },
        )]);

        Self {
            name: name.to_string(),
            outer_shell: TopoShell {
                id: 1,
                is_closed: true,
                face_ids: vec![1],
            },
            void_shells: vec![],
            vertices,
            edges,
            faces,
            pmi_annotations: vec![],
        }
    }
    /// WP-K10 / R09: append `void` (the boundary of a hollow interior, built as a normal solid) as a
    /// **void shell** of this solid, with every face flipped so it is material-outward.
    ///
    /// Orientation contract: the faces of a stored void shell are the mirror image of a standalone
    /// solid's faces — their `same_sense` is inverted while their trim loops stay untouched. This is
    /// what makes
    ///
    /// * the signed divergence volume of the whole B-Rep equal `outer - void` (the STEP writer and
    ///   `exact_tessellator` both integrate every face with its `same_sense`, so no extra rule is
    ///   needed), and
    /// * the delivered mesh carry material-outward normals on the cavity wall,
    ///
    /// while the STEP writer can still emit the ISO 10303-21 form: the void `CLOSED_SHELL` holds the
    /// faces with their `same_sense` inverted back (a positively oriented solid boundary) and is
    /// attached through `ORIENTED_CLOSED_SHELL(.F.)` (ISO 10303-42 requires every void oriented shell
    /// to be `.F.`).
    ///
    /// All vertex/edge/face/loop ids of `void` are renumbered so they cannot collide with this body's
    /// ids. Returns `Err` when `void` is empty or itself carries voids (a nested void is not a shell
    /// of this solid).
    pub fn add_flipped_void_shell(&mut self, void: &ExactManifoldSolidBRep) -> Result<(), String> {
        if void.faces.is_empty() || !void.void_shells.is_empty() {
            return Err("add_flipped_void_shell: the void body must be a non-empty, void-free closed solid".into());
        }
        let vertex_offset = self.vertices.keys().next_back().copied().unwrap_or(0) + 1;
        let edge_offset = self.edges.keys().next_back().copied().unwrap_or(0) + 1;
        let face_offset = self.faces.keys().next_back().copied().unwrap_or(0) + 1;
        let loop_offset = self
            .faces
            .values()
            .flat_map(|face| face.bounds.iter().map(|lp| lp.id))
            .next_back()
            .unwrap_or(0)
            + 1;

        for (&id, vertex) in &void.vertices {
            self.vertices.insert(
                id + vertex_offset,
                TopoVertex {
                    id: id + vertex_offset,
                    point: vertex.point,
                    tolerance: vertex.tolerance,
                },
            );
        }
        for (&id, edge) in &void.edges {
            self.edges.insert(
                id + edge_offset,
                TopoEdge {
                    id: id + edge_offset,
                    start_vertex_id: edge.start_vertex_id + vertex_offset,
                    end_vertex_id: edge.end_vertex_id + vertex_offset,
                    curve_3d: edge.curve_3d.clone(),
                    t_start: edge.t_start,
                    t_end: edge.t_end,
                    same_sense: edge.same_sense,
                    tolerance: edge.tolerance,
                    provenance_feature: edge.provenance_feature.clone(),
                },
            );
        }
        let mut face_ids = Vec::with_capacity(void.faces.len());
        for (&id, face) in &void.faces {
            let fid = id + face_offset;
            let bounds = face
                .bounds
                .iter()
                .map(|lp| TopoLoop {
                    id: lp.id + loop_offset,
                    is_outer_bound: lp.is_outer_bound,
                    coedges: lp
                        .coedges
                        .iter()
                        .map(|ce| TopoOrientedCoEdge {
                            edge_id: ce.edge_id + edge_offset,
                            orientation: ce.orientation,
                            pcurve_uv: ce.pcurve_uv.clone(),
                        })
                        .collect(),
                    orientation: lp.orientation,
                })
                .collect();
            self.faces.insert(
                fid,
                TopoAdvancedFace {
                    id: fid,
                    surface: face.surface.clone(),
                    // The only reversal: material-outward is the opposite of a standalone solid's
                    // outward. Trim loops keep their winding, so `same_sense` fully determines the
                    // face normal — and hence the sign of this shell's volume contribution.
                    same_sense: !face.same_sense,
                    bounds,
                    provenance_feature: face.provenance_feature.clone(),
                    rgb_color: face.rgb_color,
                },
            );
            face_ids.push(fid);
        }
        face_ids.sort_unstable();
        let shell_id = 2 + self.void_shells.len() as u32;
        self.void_shells.push(TopoShell {
            id: shell_id,
            is_closed: true,
            face_ids,
        });
        Ok(())
    }
}

/// Signed volume (divergence integral `sum dot(v0, cross(v1, v2)) / 6`) of the triangles of the
/// given mesh faces. Positive when those faces enclose their volume with outward normals.
fn component_signed_volume(solid: &crate::brep::BRepSolid, faces: &[usize]) -> f64 {
    let mut six_volume = 0.0_f64;
    for &face_index in faces {
        for tri in &solid.faces[face_index].triangles {
            let a = Vector3::from(solid.vertices[tri[0]]);
            let b = Vector3::from(solid.vertices[tri[1]]);
            let c = Vector3::from(solid.vertices[tri[2]]);
            six_volume += a.dot(&b.cross(&c));
        }
    }
    six_volume / 6.0
}

/// Build a watertight `BRepSolid` from a subset of `solid`'s faces (one connected component),
/// remapping the shared vertex array. `reverse` swaps the triangle winding, which turns the stored
/// material-outward void component into a normally oriented solid whose volume is positive.
fn component_solid(
    solid: &crate::brep::BRepSolid,
    faces: &[usize],
    reverse: bool,
    name: &str,
) -> crate::brep::BRepSolid {
    let mut remap: HashMap<usize, usize> = HashMap::new();
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut out_faces: Vec<crate::brep::BRepFace> = Vec::with_capacity(faces.len());
    let mut bbox_min = [f64::INFINITY; 3];
    let mut bbox_max = [f64::NEG_INFINITY; 3];
    let mut surface_area_mm2 = 0.0_f64;
    for &face_index in faces {
        let face = &solid.faces[face_index];
        let mut triangles = Vec::with_capacity(face.triangles.len());
        for tri in &face.triangles {
            let mut indices = [0usize; 3];
            for (slot, &vertex) in tri.iter().enumerate() {
                let id = *remap.entry(vertex).or_insert_with(|| {
                    vertices.push(solid.vertices[vertex]);
                    vertices.len() - 1
                });
                indices[slot] = id;
                let point = solid.vertices[vertex];
                for axis in 0..3 {
                    bbox_min[axis] = bbox_min[axis].min(point[axis]);
                    bbox_max[axis] = bbox_max[axis].max(point[axis]);
                }
            }
            if reverse {
                indices.swap(1, 2);
            }
            triangles.push(indices);
        }
        surface_area_mm2 += face.area_mm2;
        let mut out_face = face.clone();
        out_face.triangles = triangles;
        out_face.is_inner_cavity = false;
        out_faces.push(out_face);
    }
    let mut volume_mm3 = 0.0_f64;
    for face in &out_faces {
        for tri in &face.triangles {
            let a = Vector3::from(vertices[tri[0]]);
            let b = Vector3::from(vertices[tri[1]]);
            let c = Vector3::from(vertices[tri[2]]);
            volume_mm3 += a.dot(&b.cross(&c));
        }
    }
    crate::brep::BRepSolid {
        name: name.to_string(),
        vertices,
        faces: out_faces,
        edges: Vec::new(),
        exact_brep: None,
        volume_mm3: volume_mm3 / 6.0,
        surface_area_mm2,
        center_of_mass: [0.0; 3],
        bbox_min,
        bbox_max,
        is_watertight: true,
    }
}

/// WP-K10 / R09: exact analytic B-Rep of a **closed** shelled solid, or `None` when the result is
/// not exactly representable (an open-face shell, a base body without an analytic B-Rep, a void the
/// analytic coalescer cannot certify, or a mesh that is not one outer + one void component).
///
/// Why this is exact: a closed shell keeps the base body's boundary unchanged and removes the
/// material within `t` of it, so the solid is `base - erosion(base, t)`. The outer boundary is
/// therefore literally `base.exact_brep`, and the erosion's boundary is an analytic offset body
/// (planes/cylinders/spheres/cones moved by exactly `t`) that the shell builder already emits as a
/// watertight mesh; re-attributing that mesh to its exact surfaces (the same analytic coalescer the
/// boolean pipeline uses) turns it into the void shell. Attaching it flipped makes the divergence
/// volume of the whole B-Rep `outer - void` and keeps the cavity wall material-outward.
pub fn closed_shell_exact_brep(
    base: &crate::brep::BRepSolid,
    shell: &crate::brep::BRepSolid,
) -> Option<ExactManifoldSolidBRep> {
    let base_exact = base.exact_brep.as_ref()?;
    if !shell.is_watertight || shell.faces.len() < 2 {
        return None;
    }
    // Exactly one outer boundary component plus one hollow interior. More than one void (or a
    // multi-body result) is left to the honest mesh path until it has its own witness.
    let components = crate::brep::partition_faceted_brep_bodies(shell);
    if components.len() != 2 {
        return None;
    }
    let volumes = [
        component_signed_volume(shell, &components[0]),
        component_signed_volume(shell, &components[1]),
    ];
    let (outer_index, void_index) = if volumes[0] > volumes[1] { (0, 1) } else { (1, 0) };
    if volumes[outer_index] <= 0.0 || volumes[void_index] >= 0.0 {
        return None;
    }

    // The outer component must be the base body's boundary, otherwise `base_exact` is not its B-Rep
    // and attaching it would write a body that is not this shell (the F01 defect in reverse).
    let outer = component_solid(shell, &components[outer_index], false, "shell_outer");
    for axis in 0..3 {
        let extent = (base.bbox_max[axis] - base.bbox_min[axis]).abs().max(1.0);
        if (outer.bbox_min[axis] - base.bbox_min[axis]).abs() > 1e-6 * extent
            || (outer.bbox_max[axis] - base.bbox_max[axis]).abs() > 1e-6 * extent
        {
            return None;
        }
    }
    let reference = base.volume_mm3.abs().max(1.0);
    if (outer.volume_mm3 - base.volume_mm3).abs() > 0.02 * reference {
        return None;
    }

    let void_body = component_solid(shell, &components[void_index], true, "shell_void");
    let void_exact =
        crate::exact_boolean::coalesce_solid_to_analytic_exact_brep(&void_body, &format!("{}_void", shell.name))
            .ok()?;
    if !void_exact.void_shells.is_empty() {
        return None;
    }
    let mut exact = base_exact.clone();
    exact.name = shell.name.clone();
    exact.add_flipped_void_shell(&void_exact).ok()?;
    // V - E + F - (L - F) = 2*(S - G) must stay satisfiable with one extra closed shell.
    exact.validate_closed_manifold().ok()?;
    Some(exact)
}
