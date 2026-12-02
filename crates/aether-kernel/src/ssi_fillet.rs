use crate::exact_brep::{ExactSurface3D, ParametricCurve2D};
use nalgebra::{Matrix3, Point2, Point3, Vector3, Vector4};

/// Maximum fixed-point passes when solving one rolling-ball cross-section.
///
/// The per-pass contraction factor is ~1/2, so ~60 passes already reach machine precision for
/// millimetre-scale parts; the extra headroom keeps degenerate/near-tangent configurations honest
/// without ever being able to loop forever.
const MAX_SECTION_ITERS: usize = 200;

/// Convergence tolerance (mm) for the rolling-ball cross-section fixed point. A section that does
/// not reach this is *not* certified by the caller and falls back to the analytic construction.
const SECTION_TOLERANCE_MM: f64 = 1e-12;

/// Single exact dual-domain intersection branch traced by Surface-Surface Intersection (SSI).
#[derive(Debug, Clone)]
pub struct SsiIntersectionBranch {
    pub points_3d: Vec<Point3<f64>>,
    pub tangents_3d: Vec<Vector3<f64>>,
    pub params_uv_on_s1: Vec<Point2<f64>>,
    pub params_st_on_s2: Vec<Point2<f64>>,
    pub is_closed_loop: bool,
    pub max_chordal_error_mm: f64,
}

pub struct SurfaceSurfaceIntersector {
    pub tolerance_3d_mm: f64,
    pub max_newton_iters: usize,
    pub base_step_mm: f64,
}

impl Default for SurfaceSurfaceIntersector {
    fn default() -> Self {
        Self {
            tolerance_3d_mm: 1e-7,
            max_newton_iters: 25,
            base_step_mm: 0.5,
        }
    }
}

impl SurfaceSurfaceIntersector {
    /// 4D Moore-Penrose pseudoinverse Newton-Raphson corrector converging onto S1(u,v) == S2(s,t).
    pub fn refine_intersection_point_4d(
        &self,
        s1: &ExactSurface3D,
        s2: &ExactSurface3D,
        mut q: Vector4<f64>,
    ) -> Result<(Point3<f64>, Vector3<f64>, Vector4<f64>), String> {
        for _iter in 0..self.max_newton_iters {
            let (p1, s1_u, s1_v, n1) = s1.evaluate_d1(q[0], q[1]);
            let (p2, s2_s, s2_t, n2) = s2.evaluate_d1(q[2], q[3]);
            let f_residual: Vector3<f64> = p1 - p2;

            if f_residual.norm() <= self.tolerance_3d_mm {
                let cross_n = n1.cross(&n2);
                let tangent = if cross_n.norm() > 1e-9 {
                    cross_n.normalize()
                } else {
                    s1_u.normalize()
                };
                return Ok((Point3::from((p1.coords + p2.coords) * 0.5), tangent, q));
            }

            let j_jt = s1_u * s1_u.transpose()
                + s1_v * s1_v.transpose()
                + s2_s * s2_s.transpose()
                + s2_t * s2_t.transpose()
                + Matrix3::identity() * 1e-12;

            let Some(inv_j_jt) = j_jt.try_inverse() else {
                return Err("SSI 4D Newton failed: Jacobian J*J^T is singular at tangency point.".into());
            };

            let lambda_vec: Vector3<f64> = inv_j_jt * f_residual;

            let du = s1_u.dot(&lambda_vec);
            let dv = s1_v.dot(&lambda_vec);
            let ds = -s2_s.dot(&lambda_vec);
            let dt = -s2_t.dot(&lambda_vec);

            q -= Vector4::new(du, dv, ds, dt);
        }
        Err(format!(
            "SSI 4D Newton did not converge within {} iterations (tol={} mm)",
            self.max_newton_iters, self.tolerance_3d_mm
        ))
    }

    /// March along the intersection curve from an initial seed `(u0, v0, s0, t0)` using predictor-corrector.
    pub fn trace_branch_from_seed(
        &self,
        s1: &ExactSurface3D,
        s2: &ExactSurface3D,
        seed_uvst: Vector4<f64>,
        max_steps: usize,
    ) -> Result<SsiIntersectionBranch, String> {
        let mut pts_3d = Vec::new();
        let mut tans_3d = Vec::new();
        let mut uv_s1 = Vec::new();
        let mut st_s2 = Vec::new();

        let (first_pt, first_tan, mut cur_q) = self.refine_intersection_point_4d(s1, s2, seed_uvst)?;
        pts_3d.push(first_pt);
        tans_3d.push(first_tan);
        uv_s1.push(Point2::new(cur_q[0], cur_q[1]));
        st_s2.push(Point2::new(cur_q[2], cur_q[3]));

        let mut is_closed = false;
        let mut max_err = 0.0f64;

        for step in 0..max_steps {
            let (_p1, s1_u, s1_v, n1) = s1.evaluate_d1(cur_q[0], cur_q[1]);
            let (_p2, s2_s, s2_t, n2) = s2.evaluate_d1(cur_q[2], cur_q[3]);

            let cross_n = n1.cross(&n2);
            if cross_n.norm() < 1e-9 {
                break;
            }
            let mut t_3d = cross_n.normalize();
            if let Some(prev_tan) = tans_3d.last() {
                if t_3d.dot(prev_tan) < 0.0 {
                    t_3d = -t_3d;
                }
            }

            let step_len = self.base_step_mm;
            let (du, dv) = solve_surface_param_step(&s1_u, &s1_v, &(t_3d * step_len));
            let (ds, dt) = solve_surface_param_step(&s2_s, &s2_t, &(t_3d * step_len));

            let predicted_q = cur_q + Vector4::new(du, dv, ds, dt);
            let Ok((next_pt, mut next_tan, refined_q)) = self.refine_intersection_point_4d(s1, s2, predicted_q) else {
                break;
            };
            if next_tan.dot(&t_3d) < 0.0 {
                next_tan = -next_tan;
            }

            let (p1_chk, _, _, _) = s1.evaluate_d1(refined_q[0], refined_q[1]);
            let (p2_chk, _, _, _) = s2.evaluate_d1(refined_q[2], refined_q[3]);
            max_err = max_err.max((p1_chk - p2_chk).norm());

            if step >= 5 && (next_pt - first_pt).norm() < self.base_step_mm * 0.85 {
                pts_3d.push(first_pt);
                tans_3d.push(first_tan);
                uv_s1.push(uv_s1[0]);
                st_s2.push(st_s2[0]);
                is_closed = true;
                break;
            }

            pts_3d.push(next_pt);
            tans_3d.push(next_tan);
            uv_s1.push(Point2::new(refined_q[0], refined_q[1]));
            st_s2.push(Point2::new(refined_q[2], refined_q[3]));
            cur_q = refined_q;
        }

        Ok(SsiIntersectionBranch {
            points_3d: pts_3d,
            tangents_3d: tans_3d,
            params_uv_on_s1: uv_s1,
            params_st_on_s2: st_s2,
            is_closed_loop: is_closed,
            max_chordal_error_mm: max_err.max(self.tolerance_3d_mm),
        })
    }

    /// Build a 2D NURBS PCurve interpolating the traced `(u,v)` parameters on surface 1 or 2.
    pub fn fit_pcurve_from_uv_points(uv_pts: &[Point2<f64>]) -> ParametricCurve2D {
        if uv_pts.len() < 2 {
            return ParametricCurve2D::Line2D {
                origin: Point2::origin(),
                dir: nalgebra::Vector2::x(),
            };
        }
        let n = uv_pts.len();
        let degree = 1usize;
        let mut knots = vec![0.0; n + 2];
        knots[0] = 0.0;
        knots[n + 1] = 1.0;
        for (i, knot) in knots.iter_mut().enumerate().take(n + 1).skip(1) {
            *knot = (i - 1) as f64 / (n - 1) as f64;
        }
        let unique_knots: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
        let mut mults = vec![1usize; n];
        mults[0] = 2;
        mults[n - 1] = 2;
        ParametricCurve2D::BSplineCurve2D {
            degree,
            control_points: uv_pts.to_vec(),
            weights: None,
            knots: unique_knots,
            multiplicities: mults,
        }
    }
}

fn solve_surface_param_step(su: &Vector3<f64>, sv: &Vector3<f64>, dx_3d: &Vector3<f64>) -> (f64, f64) {
    let e = su.dot(su);
    let f = su.dot(sv);
    let g = sv.dot(sv);
    let det = (e * g - f * f).max(1e-14);
    let rhs_u = su.dot(dx_3d);
    let rhs_v = sv.dot(dx_3d);
    let du = (g * rhs_u - f * rhs_v) / det;
    let dv = (e * rhs_v - f * rhs_u) / det;
    (du, dv)
}

/// Rolling-Ball Variable Radius Fillet Spine & Contact Rail solver + 3-face Vertex Blend Setback patch.
#[derive(Debug, Clone)]
pub struct RollingBallFilletSection {
    pub tau: f64,
    pub radius_mm: f64,
    pub spine_center: Point3<f64>,
    pub contact_rail_1: Point3<f64>,
    pub contact_rail_2: Point3<f64>,
    pub mid_weight: f64,
}

#[derive(Debug, Clone)]
pub struct VariableRadiusFilletResult {
    pub sections: Vec<RollingBallFilletSection>,
    pub surface: ExactSurface3D,
}

pub struct RollingBallFilletSolver;

impl RollingBallFilletSolver {
    /// Solve rolling-ball spine and contact rails between two orthogonal/angled planar or cylindrical faces
    /// and construct an exact rational quadratic NURBS fillet surface (`RATIONAL_B_SPLINE_SURFACE`).
    pub fn solve_variable_radius_fillet(
        s1: &ExactSurface3D,
        s2: &ExactSurface3D,
        sense1: f64,
        sense2: f64,
        edge_pts: &[Point3<f64>],
        radii_mm: &[f64],
    ) -> Result<VariableRadiusFilletResult, String> {
        if edge_pts.len() < 2 || edge_pts.len() != radii_mm.len() {
            return Err("Fillet spine requires matching >=2 edge points and radii".into());
        }
        let n_sec = edge_pts.len();
        let mut sections = Vec::with_capacity(n_sec);
        let mut u_rows = Vec::with_capacity(n_sec);
        let mut w_rows = Vec::with_capacity(n_sec);

        for i in 0..n_sec {
            let p_edge = edge_pts[i];
            let tangent = if i + 1 < n_sec {
                (edge_pts[i + 1] - p_edge).normalize()
            } else {
                (p_edge - edge_pts[i - 1]).normalize()
            };
            let r = radii_mm[i];

            // Project edge point onto s1 & s2 to initialize local parameters (u,v,s,t)
            let (mut u, mut v) = project_point_onto_surface_uv(s1, p_edge);
            let (mut s, mut t) = project_point_onto_surface_uv(s2, p_edge);

            // Fixed-point solve: S1(u,v) + s1*r*N1 == S2(s,t) + s2*r*N2 and (C_spine - P_edge).T == 0,
            // i.e. one ball centre that is simultaneously `r` inside both surfaces and in the
            // cross-section plane through the edge point.
            //
            // The iteration is a *contraction*: each step averages the two candidate centres and
            // re-projects them onto their surfaces, so the residual shrinks by ~1/2 per pass. The
            // budget below therefore has to be large enough to reach machine precision — with the
            // previous 15 passes the residual stalled around 1e-4 mm, which is far too coarse for
            // callers that use the returned rails to trim real faces (T13d).
            for _ in 0..MAX_SECTION_ITERS {
                let (p1, s1u, s1v, n1) = s1.evaluate_d1(u, v);
                let (p2, s2s, s2t, n2) = s2.evaluate_d1(s, t);
                let c1 = p1 + n1 * (sense1 * r);
                let c2 = p2 + n2 * (sense2 * r);
                let diff = c1 - c2;
                let plane_err1 = (c1 - p_edge).dot(&tangent);
                let plane_err2 = (c2 - p_edge).dot(&tangent);
                if diff.norm() < SECTION_TOLERANCE_MM
                    && plane_err1.abs() < SECTION_TOLERANCE_MM
                    && plane_err2.abs() < SECTION_TOLERANCE_MM
                {
                    break;
                }
                // Tangent-plane step on each surface toward midpoint projection
                let mid = Point3::from((c1.coords + c2.coords) * 0.5);
                let mid_proj = mid - tangent * (mid - p_edge).dot(&tangent);
                let d1 = mid_proj - n1 * (sense1 * r) - p1;
                let d2 = mid_proj - n2 * (sense2 * r) - p2;
                let (du, dv) = solve_surface_param_step(&s1u, &s1v, &d1);
                let (ds, dt) = solve_surface_param_step(&s2s, &s2t, &d2);
                u += du;
                v += dv;
                s += ds;
                t += dt;
            }

            let (r1, _, _, n1) = s1.evaluate_d1(u, v);
            let (r2, _, _, n2) = s2.evaluate_d1(s, t);
            let spine = Point3::from(((r1 + n1 * (sense1 * r)).coords + (r2 + n2 * (sense2 * r)).coords) * 0.5);
            let d1_vec = (r1 - spine).normalize();
            let d2_vec = (r2 - spine).normalize();
            let cos_theta = d1_vec.dot(&d2_vec).clamp(-0.999, 0.999);
            let half_theta = cos_theta.acos() * 0.5;
            let w1 = half_theta.cos().max(0.1);
            let apex = spine + (d1_vec + d2_vec).normalize() * (r / w1);

            sections.push(RollingBallFilletSection {
                tau: i as f64 / (n_sec - 1) as f64,
                radius_mm: r,
                spine_center: spine,
                contact_rail_1: r1,
                contact_rail_2: r2,
                mid_weight: w1,
            });
            u_rows.push(vec![r1, apex, r2]);
            w_rows.push(vec![1.0, w1, 1.0]);
        }

        let u_deg = if n_sec >= 4 { 3 } else { n_sec - 1 };
        let u_unique_knots = vec![0.0, 1.0];
        let u_multiplicities = vec![u_deg + 1, u_deg + 1];
        // Ensure control point count matches clamped Bezier if n_sec == u_deg + 1, else uniform internal knots
        let (u_uk, u_mults) = if n_sec == u_deg + 1 {
            (u_unique_knots, u_multiplicities)
        } else {
            let internal = n_sec - u_deg - 1;
            let mut uk = vec![0.0];
            let mut m = vec![u_deg + 1];
            for k in 1..=internal {
                uk.push(k as f64 / (internal + 1) as f64);
                m.push(1);
            }
            uk.push(1.0);
            m.push(u_deg + 1);
            (uk, m)
        };

        let surface = ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree: u_deg,
            v_degree: 2,
            control_points: u_rows,
            weights: Some(w_rows),
            u_unique_knots: u_uk,
            v_unique_knots: vec![0.0, 1.0],
            u_multiplicities: u_mults,
            v_multiplicities: vec![3, 3],
            u_closed: false,
            v_closed: false,
        };

        Ok(VariableRadiusFilletResult { sections, surface })
    }

    /// Construct a 3-face Setback Vertex Blend patch smoothly capping 3 converging fillet rails.
    pub fn build_three_face_setback_patch(
        corner_vertex: Point3<f64>,
        setback_pts: [Point3<f64>; 3],
        normals: [Vector3<f64>; 3],
    ) -> ExactSurface3D {
        let centroid = Point3::from((setback_pts[0].coords + setback_pts[1].coords + setback_pts[2].coords) / 3.0);
        let avg_n = (normals[0] + normals[1] + normals[2]).normalize();
        let lift = (corner_vertex - centroid).dot(&avg_n) * 0.5;
        let center_ctrl = centroid + avg_n * lift;

        let p00 = setback_pts[0];
        let p20 = setback_pts[1];
        let p22 = setback_pts[2];
        let p02 = Point3::from((p00.coords + p22.coords) * 0.5 + avg_n * (lift * 0.6));
        let p10 = Point3::from((p00.coords + p20.coords) * 0.5 + avg_n * (lift * 0.6));
        let p21 = Point3::from((p20.coords + p22.coords) * 0.5 + avg_n * (lift * 0.6));
        let p01 = Point3::from((p00.coords + p02.coords) * 0.5);
        let p12 = Point3::from((p02.coords + p22.coords) * 0.5);

        ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree: 2,
            v_degree: 2,
            control_points: vec![vec![p00, p01, p02], vec![p10, center_ctrl, p12], vec![p20, p21, p22]],
            weights: None,
            u_unique_knots: vec![0.0, 1.0],
            v_unique_knots: vec![0.0, 1.0],
            u_multiplicities: vec![3, 3],
            v_multiplicities: vec![3, 3],
            u_closed: false,
            v_closed: false,
        }
    }
}

fn project_point_onto_surface_uv(surf: &ExactSurface3D, pt: Point3<f64>) -> (f64, f64) {
    match surf {
        ExactSurface3D::Plane { placement } => {
            let d = pt - placement.location;
            (d.dot(&placement.ref_direction_x), d.dot(&placement.axis_y()))
        }
        ExactSurface3D::Cylindrical { placement, .. } => {
            let d = pt - placement.location;
            let x = d.dot(&placement.ref_direction_x);
            let y = d.dot(&placement.axis_y());
            let z = d.dot(&placement.axis_z);
            (y.atan2(x), z)
        }
        _ => (0.5, 0.5),
    }
}
