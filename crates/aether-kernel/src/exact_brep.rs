use aether_math::nurbs_math::{ders_basis_funs, find_span};
use nalgebra::{Isometry3, Point2, Point3, Vector2, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
            let fallback = if z.x.abs() < 0.9 {
                Vector3::x()
            } else {
                Vector3::y()
            };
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
        self.location
            + self.ref_direction_x * local_pt.x
            + self.axis_y() * local_pt.y
            + self.axis_z * local_pt.z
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
                let pt =
                    placement.location + x_axis * (*semi_axis_1 * c) + y_axis * (*semi_axis_2 * s);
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
                eval_rational_bspline_curve_d1(
                    *degree,
                    control_points,
                    weights.as_deref(),
                    &flat_knots,
                    t,
                )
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
                    control_points: control_points
                        .iter()
                        .map(|pt| iso.transform_point(pt))
                        .collect(),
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
        let v = self.vertices.len() as isize;
        let e = self.edges.len() as isize;
        let f = self.faces.len() as isize;
        let l: isize = self.faces.values().map(|fc| fc.bounds.len() as isize).sum();
        let s = 1 + self.void_shells.len() as isize;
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

    /// Verify Three-Curve Consistency invariant for every CoEdge carrying a PCurve2D:
    /// ||C_3D(t) - S(u(t), v(t))||_2 <= tol.
    pub fn validate_three_curve_consistency(&self, max_tol_mm: f64) -> Result<f64, String> {
        let mut worst = 0.0f64;
        for face in self.faces.values() {
            for lp in &face.bounds {
                for ce in &lp.coedges {
                    let edge = self
                        .edges
                        .get(&ce.edge_id)
                        .ok_or_else(|| format!("Missing edge {}", ce.edge_id))?;
                    if let Some(pc) = &ce.pcurve_uv {
                        let samples = 16;
                        for k in 0..=samples {
                            let s = k as f64 / samples as f64;
                            let t = edge.t_start + s * (edge.t_end - edge.t_start);
                            let (p3, _) = edge.curve_3d.evaluate_d1(t);
                            let uv = pc.evaluate(t);
                            let (ps, _, _, _) = face.surface.evaluate_d1(uv.x, uv.y);
                            let err = (p3 - ps).norm();
                            worst = worst.max(err);
                            if err > max_tol_mm {
                                return Err(format!(
                                    "Three-curve consistency violation on face {} edge {} at t={}: err={} > tol={}",
                                    face.id, edge.id, t, err, max_tol_mm
                                ));
                            }
                        }
                    }
                }
            }
        }
        Ok(worst)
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
}
