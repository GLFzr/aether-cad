use aether_contracts::ConstructiveOpKind;
use nalgebra::{Point2, Point3, Vector2, Vector3, Vector4};
use std::collections::{BTreeMap, HashMap};

use crate::brep::{boolean_brep_bsp, AnalyticalSurface, BRepSolid};
use crate::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, ParametricCurve2D, TopoAdvancedFace,
    TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use crate::exact_tessellator::{project_point_to_uv, tessellate_exact_brep_to_solid};
use crate::ssi_fillet::SurfaceSurfaceIntersector;

/// Analytic and SSI intersection curve between two `ExactSurface3D` instances.
#[derive(Debug, Clone)]
pub enum SurfaceIntersectionCurve {
    LineSegment {
        p0: Point3<f64>,
        p1: Point3<f64>,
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
    BSpline {
        curve_3d: Box<ExactCurve3D>,
        pcurve_s1: Box<ParametricCurve2D>,
        pcurve_s2: Box<ParametricCurve2D>,
    },
}

/// An exact surface-surface intersection: the curve plus a *stated* maximum residual (T13c).
///
/// `max_residual_mm` is the measured maximum distance between the returned curve and the true
/// surface-surface intersection. It is exactly `0.0` for analytically exact curves (`LineSegment`,
/// `Circle`, `Ellipse`); for a traced/fitted `BSpline` it is the measured fit residual against both
/// surfaces and is the contract the caller may rely on.
pub struct SurfaceIntersection {
    pub curve: SurfaceIntersectionCurve,
    pub max_residual_mm: f64,
}

/// Compute exact analytical or 4D SSI intersection curve between two `ExactSurface3D` surfaces.
pub fn intersect_exact_surfaces(s1: &ExactSurface3D, s2: &ExactSurface3D) -> Option<SurfaceIntersectionCurve> {
    intersect_exact_surfaces_residual(s1, s2).map(|r| r.curve)
}

/// Residual-reporting variant of [`intersect_exact_surfaces`] (T13c).
pub fn intersect_exact_surfaces_residual(s1: &ExactSurface3D, s2: &ExactSurface3D) -> Option<SurfaceIntersection> {
    if let Some(r) = analytic_pair_intersection(s1, s2) {
        return Some(r);
    }
    general_ssi_intersection(s1, s2)
}

/// Closed-form intersections: Plane/Plane, Plane/Cylinder, Plane/Cone, Plane/Sphere.
/// Returns `None` when the pair is not analytically covered (caller falls back to tracing).
fn analytic_pair_intersection(s1: &ExactSurface3D, s2: &ExactSurface3D) -> Option<SurfaceIntersection> {
    let exact = |c: SurfaceIntersectionCurve| {
        Some(SurfaceIntersection {
            curve: c,
            max_residual_mm: 0.0,
        })
    };
    match (s1, s2) {
        (ExactSurface3D::Plane { placement: p1 }, ExactSurface3D::Plane { placement: p2 }) => {
            let n1 = p1.axis_z;
            let n2 = p2.axis_z;
            let dir = n1.cross(&n2);
            if dir.norm() < 1e-9 {
                return None; // Parallel or coplanar
            }
            let dir_u = dir.normalize();
            // Solve point on intersection line: n1.X = d1, n2.X = d2, dir_u.X = 0
            let d1 = n1.dot(&p1.location.coords);
            let d2 = n2.dot(&p2.location.coords);
            let mat = nalgebra::Matrix3::from_rows(&[n1.transpose(), n2.transpose(), dir_u.transpose()]);
            let inv = mat.try_inverse()?;
            let pt = Point3::from(inv * Vector3::new(d1, d2, 0.0));
            exact(SurfaceIntersectionCurve::LineSegment {
                p0: pt - dir_u * 1000.0,
                p1: pt + dir_u * 1000.0,
            })
        }
        (ExactSurface3D::Plane { placement: pl }, ExactSurface3D::Cylindrical { placement: cyl, radius })
        | (ExactSurface3D::Cylindrical { placement: cyl, radius }, ExactSurface3D::Plane { placement: pl }) => {
            let cos_ang = pl.axis_z.dot(&cyl.axis_z).abs();
            if cos_ang > 1.0 - 1e-7 {
                // Perpendicular cut -> exact Circle
                let denom = pl.axis_z.dot(&cyl.axis_z);
                let t = pl.axis_z.dot(&(pl.location - cyl.location)) / denom;
                let center = cyl.location + cyl.axis_z * t;
                exact(SurfaceIntersectionCurve::Circle {
                    placement: Axis2Placement3D::new(center, pl.axis_z, cyl.ref_direction_x),
                    radius: *radius,
                })
            } else if cos_ang > 1e-7 {
                // Oblique cut -> exact Ellipse
                let denom = pl.axis_z.dot(&cyl.axis_z);
                let t = pl.axis_z.dot(&(pl.location - cyl.location)) / denom;
                let center = cyl.location + cyl.axis_z * t;
                let major_dir = (cyl.axis_z - pl.axis_z * denom).normalize();
                exact(SurfaceIntersectionCurve::Ellipse {
                    placement: Axis2Placement3D::new(center, pl.axis_z, major_dir),
                    semi_axis_1: *radius / cos_ang,
                    semi_axis_2: *radius,
                })
            } else {
                None
            }
        }
        // Plane / Cone: a true conic section. Ellipses (the common CAD case: plane not steeper
        // than a cone generator) are returned as the exact analytic `Ellipse`; parabolic and
        // hyperbolic sections are fitted BSplines with a measured residual.
        (
            ExactSurface3D::Plane { placement: pl },
            ExactSurface3D::Conical {
                placement: cone,
                radius,
                semi_angle_rad,
            },
        )
        | (
            ExactSurface3D::Conical {
                placement: cone,
                radius,
                semi_angle_rad,
            },
            ExactSurface3D::Plane { placement: pl },
        ) => plane_cone_section(pl, cone, *radius, *semi_angle_rad),
        // Plane / Sphere: exact circle of intersection.
        (ExactSurface3D::Plane { placement: pl }, ExactSurface3D::Spherical { placement: sph, radius })
        | (ExactSurface3D::Spherical { placement: sph, radius }, ExactSurface3D::Plane { placement: pl }) => {
            plane_sphere_section(pl, sph, *radius)
        }
        // Coaxial Cylindrical / Conical or Conical / Conical: exact Circle at constant axial station.
        (
            ExactSurface3D::Cylindrical {
                placement: c1,
                radius: r1,
            },
            ExactSurface3D::Conical {
                placement: c2,
                radius: r2,
                semi_angle_rad: a2,
            },
        )
        | (
            ExactSurface3D::Conical {
                placement: c2,
                radius: r2,
                semi_angle_rad: a2,
            },
            ExactSurface3D::Cylindrical {
                placement: c1,
                radius: r1,
            },
        ) => coaxial_conic_circle(c1, *r1, 0.0, c2, *r2, *a2),
        (
            ExactSurface3D::Conical {
                placement: c1,
                radius: r1,
                semi_angle_rad: a1,
            },
            ExactSurface3D::Conical {
                placement: c2,
                radius: r2,
                semi_angle_rad: a2,
            },
        ) => coaxial_conic_circle(c1, *r1, *a1, c2, *r2, *a2),
        _ => None,
    }
}

/// Coaxial Cylinder/Cone or Cone/Cone exact circular intersection.
fn coaxial_conic_circle(
    p1: &Axis2Placement3D,
    r1: f64,
    a1: f64,
    p2: &Axis2Placement3D,
    r2: f64,
    a2: f64,
) -> Option<SurfaceIntersection> {
    let z_dir = p1.axis_z.normalize();
    let dot_z = z_dir.dot(&p2.axis_z);
    if dot_z.abs() < 1.0 - 1e-6 {
        return None;
    }
    let rel = p2.location - p1.location;
    let radial_offset = (rel - z_dir * rel.dot(&z_dir)).norm();
    if radial_offset > 1e-4 {
        return None;
    }
    let k1 = a1.tan();
    let k2 = if dot_z >= 0.0 { 1.0 } else { -1.0 } * a2.tan();
    let denom = k1 - k2;
    if denom.abs() < 1e-7 {
        return None;
    }
    let z2 = rel.dot(&z_dir);
    let dz = (r2 - k2 * z2 - r1) / denom;
    let r_hit = r1 + dz * k1;
    if r_hit <= 1e-6 || !r_hit.is_finite() {
        return None;
    }
    Some(SurfaceIntersection {
        curve: SurfaceIntersectionCurve::Circle {
            placement: Axis2Placement3D::new(p1.location + z_dir * dz, z_dir, p1.ref_direction_x),
            radius: r_hit,
        },
        max_residual_mm: 0.0,
    })
}

/// Plane / Sphere intersection: an exact circle when the plane cuts the sphere (T13c).
fn plane_sphere_section(pl: &Axis2Placement3D, sph: &Axis2Placement3D, radius: f64) -> Option<SurfaceIntersection> {
    let signed = pl.axis_z.dot(&(sph.location - pl.location));
    if signed.abs() >= radius - 1e-9 {
        return None; // tangent point or disjoint
    }
    let r_cut = (radius * radius - signed * signed).max(0.0).sqrt();
    if r_cut < 1e-9 {
        return None;
    }
    Some(SurfaceIntersection {
        curve: SurfaceIntersectionCurve::Circle {
            placement: Axis2Placement3D::new(sph.location - pl.axis_z * signed, pl.axis_z, sph.ref_direction_x),
            radius: r_cut,
        },
        max_residual_mm: 0.0,
    })
}

/// Evaluate the (infinite) right circular cone at `(u, v)` — mirrors `ExactSurface3D::evaluate_d1`.
fn cone_point(cone: &Axis2Placement3D, radius: f64, semi_angle_rad: f64, u: f64, v: f64) -> Point3<f64> {
    let (su, cu) = u.sin_cos();
    let r_v = radius + v * semi_angle_rad.tan();
    let radial = cone.ref_direction_x * cu + cone.axis_y() * su;
    cone.location + radial * r_v + cone.axis_z * v
}

/// Plane / Cone intersection (T13c).
///
/// Substituting `S(u,v) = O + (x cos u + y sin u)(R + v tan a) + z v` into the plane equation
/// `n . (S - P) = 0` gives the closed form
/// `v(u) = -(c0 + R nr(u)) / (nz + tan a * nr(u))`, `nr(u) = nx cos u + ny sin u`.
/// The section is an **ellipse** iff `|n . z_cone| > sin(a)`; it is then recovered as an exact
/// analytic `Ellipse` by a general-conic least-squares fit whose residual is validated against both
/// surfaces. Parabolic/hyperbolic sections are open curves and are returned as a documented BSpline
/// fit of the closed-form branch with the measured residual reported.
fn plane_cone_section(
    pl: &Axis2Placement3D,
    cone: &Axis2Placement3D,
    radius: f64,
    semi_angle_rad: f64,
) -> Option<SurfaceIntersection> {
    let n = pl.axis_z;
    let tan_a = semi_angle_rad.tan();
    let nz = n.dot(&cone.axis_z);
    let nx = n.dot(&cone.ref_direction_x);
    let ny = n.dot(&cone.axis_y());
    let c0 = n.dot(&(cone.location - pl.location));

    let v_of_u = |u: f64| -> Option<f64> {
        let (su, cu) = u.sin_cos();
        let nr = nx * cu + ny * su;
        let den = nz + tan_a * nr;
        if den.abs() < 1e-9 {
            return None;
        }
        Some(-(c0 + radius * nr) / den)
    };

    let scale = radius.abs().max(1.0);
    // Ellipse criterion: |n . z| > sin(a)  (plane is "less steep" than a generator).
    let is_ellipse = nz.abs() > semi_angle_rad.sin().abs() + 1e-9 && nz.abs() > 1e-9;
    let nu = 192usize;
    let mut pts3: Vec<Point3<f64>> = Vec::with_capacity(nu);
    let mut ok = true;
    for i in 0..nu {
        let u = std::f64::consts::TAU * (i as f64) / (nu as f64);
        match v_of_u(u) {
            Some(v) if v.is_finite() => {
                let p = cone_point(cone, radius, semi_angle_rad, u, v);
                if !p.coords.iter().all(|c| c.is_finite()) {
                    ok = false;
                    break;
                }
                pts3.push(p);
            }
            _ => {
                ok = false;
                break;
            }
        }
    }
    if !ok || pts3.len() < 8 {
        // Fall back to branch-wise sampling for parabolic/hyperbolic sections.
        return plane_cone_open_section(pl, cone, radius, semi_angle_rad, &v_of_u, scale);
    }

    if is_ellipse {
        if let Some(r) = fit_ellipse_on_plane(pl, &pts3, scale) {
            // Validate the analytic ellipse against both surfaces.
            let mut worst = 0.0f64;
            for k in 0..=48 {
                let t = std::f64::consts::TAU * (k as f64) / 48.0;
                let (p, _) = (r.curve_placement_eval)(t);
                worst = worst.max(point_plane_distance(pl, &p));
                worst = worst.max(point_cone_distance(cone, radius, semi_angle_rad, &p));
            }
            if worst < 1e-4 * scale + 1e-7 {
                return Some(SurfaceIntersection {
                    curve: r.curve,
                    max_residual_mm: worst,
                });
            }
        }
    }
    // Closed but non-elliptic / fit failure: documented BSpline fit of the closed branch.
    let curve = fit_points_to_bspline(&pts3, true)?;
    let worst = {
        let mut w = 0.0f64;
        for k in 0..=96 {
            let t = k as f64 / 96.0;
            let (p, _) = curve.evaluate_d1(t);
            w = w.max(point_plane_distance(pl, &p));
            w = w.max(point_cone_distance(cone, radius, semi_angle_rad, &p));
        }
        w
    };
    if worst > 5e-2 * scale {
        return None;
    }
    Some(SurfaceIntersection {
        curve: SurfaceIntersectionCurve::BSpline {
            curve_3d: Box::new(curve),
            pcurve_s1: Box::new(SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(
                &pts3
                    .iter()
                    .map(|p| {
                        let (u, v) = ExactSurface3D::Plane { placement: *pl }.project_point_to_uv(*p);
                        Point2::new(u, v)
                    })
                    .collect::<Vec<_>>(),
            )),
            pcurve_s2: Box::new(SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(
                &pts3
                    .iter()
                    .map(|p| {
                        let (u, v) = ExactSurface3D::Conical {
                            placement: *cone,
                            radius,
                            semi_angle_rad,
                        }
                        .project_point_to_uv(*p);
                        Point2::new(u, v)
                    })
                    .collect::<Vec<_>>(),
            )),
        },
        max_residual_mm: worst,
    })
}

/// Parabolic / hyperbolic plane-cone section: sample the closed-form branch, keep the longest
/// contiguous run and return a documented BSpline fit with the measured residual.
fn plane_cone_open_section(
    pl: &Axis2Placement3D,
    cone: &Axis2Placement3D,
    radius: f64,
    semi_angle_rad: f64,
    v_of_u: &dyn Fn(f64) -> Option<f64>,
    scale: f64,
) -> Option<SurfaceIntersection> {
    let nu = 720usize;
    let mut runs: Vec<Vec<Point3<f64>>> = Vec::new();
    let mut cur: Vec<Point3<f64>> = Vec::new();
    for i in 0..=nu {
        let u = std::f64::consts::TAU * (i as f64) / (nu as f64);
        match v_of_u(u) {
            Some(v) if v.is_finite() => {
                let p = cone_point(cone, radius, semi_angle_rad, u, v);
                if p.coords.iter().all(|c| c.is_finite()) {
                    cur.push(p);
                    continue;
                }
            }
            _ => {}
        }
        if cur.len() >= 4 {
            runs.push(std::mem::take(&mut cur));
        } else {
            cur.clear();
        }
    }
    if cur.len() >= 4 {
        runs.push(cur);
    }
    let best = runs.into_iter().max_by_key(|r| r.len())?;
    let curve = fit_points_to_bspline(&best, false)?;
    let worst = {
        let mut w = 0.0f64;
        for k in 0..=48 {
            let t = k as f64 / 48.0;
            let (p, _) = curve.evaluate_d1(t);
            w = w.max(point_plane_distance(pl, &p));
            w = w.max(point_cone_distance(cone, radius, semi_angle_rad, &p));
        }
        w
    };
    if worst > 5e-2 * scale {
        return None;
    }
    Some(SurfaceIntersection {
        curve: SurfaceIntersectionCurve::BSpline {
            curve_3d: Box::new(curve),
            pcurve_s1: Box::new(SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(
                &best
                    .iter()
                    .map(|p| {
                        let (u, v) = ExactSurface3D::Plane { placement: *pl }.project_point_to_uv(*p);
                        Point2::new(u, v)
                    })
                    .collect::<Vec<_>>(),
            )),
            pcurve_s2: Box::new(SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(
                &best
                    .iter()
                    .map(|p| {
                        let (u, v) = ExactSurface3D::Conical {
                            placement: *cone,
                            radius,
                            semi_angle_rad,
                        }
                        .project_point_to_uv(*p);
                        Point2::new(u, v)
                    })
                    .collect::<Vec<_>>(),
            )),
        },
        max_residual_mm: worst,
    })
}

fn point_plane_distance(pl: &Axis2Placement3D, p: &Point3<f64>) -> f64 {
    pl.axis_z.dot(&(p - pl.location)).abs()
}

/// Perpendicular distance from `p` to the infinite right circular cone.
fn point_cone_distance(cone: &Axis2Placement3D, radius: f64, semi_angle_rad: f64, p: &Point3<f64>) -> f64 {
    let d = p - cone.location;
    let axial = d.dot(&cone.axis_z);
    let radial_vec = d - cone.axis_z * axial;
    let radial = radial_vec.norm();
    let tan_a = semi_angle_rad.tan();
    let signed = radial - (radius + axial * tan_a);
    (signed * (semi_angle_rad.cos())).abs()
}

/// A plane-embedded ellipse recovered from a conic least-squares fit.
struct PlaneEllipse {
    curve: SurfaceIntersectionCurve,
    /// Evaluate the 3D ellipse at parameter `t`.
    curve_placement_eval: Box<dyn Fn(f64) -> (Point3<f64>, Vector3<f64>)>,
}

/// Least-squares general-conic fit of coplanar 3D points, recovered as an exact 3D `Ellipse`.
fn fit_ellipse_on_plane(pl: &Axis2Placement3D, pts3: &[Point3<f64>], _scale: f64) -> Option<PlaneEllipse> {
    if pts3.len() < 6 {
        return None;
    }
    let ax = pl.ref_direction_x;
    let ay = pl.axis_y();
    let pts2: Vec<Point2<f64>> = pts3
        .iter()
        .map(|p| {
            let rel = p - pl.location;
            Point2::new(rel.dot(&ax), rel.dot(&ay))
        })
        .collect();
    let n = pts2.len();
    // Normalise coordinates for conditioning.
    let mut cx = 0.0;
    let mut cy = 0.0;
    for p in &pts2 {
        cx += p.x;
        cy += p.y;
    }
    cx /= n as f64;
    cy /= n as f64;
    let mut s = 0.0f64;
    for p in &pts2 {
        s = s.max(((p.x - cx).powi(2) + (p.y - cy).powi(2)).sqrt());
    }
    if s < 1e-9 {
        return None;
    }
    let mut mat = nalgebra::DMatrix::<f64>::zeros(n, 6);
    for (i, p) in pts2.iter().enumerate() {
        let x = (p.x - cx) / s;
        let y = (p.y - cy) / s;
        mat[(i, 0)] = x * x;
        mat[(i, 1)] = x * y;
        mat[(i, 2)] = y * y;
        mat[(i, 3)] = x;
        mat[(i, 4)] = y;
        mat[(i, 5)] = 1.0;
    }
    let svd = mat.svd(false, true);
    let v_t = svd.v_t?;
    let (a, b, c, d, e, f) = (
        v_t[(5, 0)],
        v_t[(5, 1)],
        v_t[(5, 2)],
        v_t[(5, 3)],
        v_t[(5, 4)],
        v_t[(5, 5)],
    );
    // Classify: discriminant b^2 - 4ac < 0 => ellipse.
    let disc = b * b - 4.0 * a * c;
    if disc >= -1e-12 {
        return None;
    }
    let m = nalgebra::Matrix2::new(a, b / 2.0, b / 2.0, c);
    let lin = nalgebra::Vector2::new(d / 2.0, e / 2.0);
    let center_n = -m.try_inverse()? * lin;
    let k = f + lin.dot(&center_n);
    let eig = nalgebra::linalg::SymmetricEigen::new(m);
    let mut axes: Vec<(f64, Vector2<f64>)> = Vec::new();
    for i in 0..2 {
        let lam = eig.eigenvalues[i];
        let val = -k / lam;
        if val <= 0.0 {
            return None;
        }
        axes.push((val.sqrt(), eig.eigenvectors.column(i).into_owned()));
    }
    if axes.iter().any(|(r, _)| !r.is_finite() || *r < 1e-9) {
        return None;
    }
    axes.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap_or(std::cmp::Ordering::Equal));
    let (a1, dir1) = axes[0];
    let (a2, dir2) = axes[1];
    if !dir1.dot(&dir2).abs().lt(&1e-3) {
        return None;
    }
    let a1 = a1 * s;
    let a2 = a2 * s;
    let center2 = Point2::new(center_n.x * s + cx, center_n.y * s + cy);
    // 3D frame: in-plane first axis is the major axis direction.
    let ex = (ax * dir1.x + ay * dir1.y).normalize();
    let ey = pl.axis_z.cross(&ex).normalize();
    let center3 = pl.location + ax * center2.x + ay * center2.y;
    let placement = Axis2Placement3D::new(center3, pl.axis_z, ex);
    let _ = ey;
    let a1c = a1;
    let a2c = a2;
    if (a1c - a2c).abs() < 1e-6 * a1c.max(1.0) {
        // Degenerate: numerically a circle.
        return Some(PlaneEllipse {
            curve: SurfaceIntersectionCurve::Circle { placement, radius: a1c },
            curve_placement_eval: Box::new(move |t: f64| {
                let (s, c) = t.sin_cos();
                let x = placement.ref_direction_x;
                let y = placement.axis_y();
                (placement.location + (x * c + y * s) * a1c, (x * (-s) + y * c) * a1c)
            }),
        });
    }
    Some(PlaneEllipse {
        curve: SurfaceIntersectionCurve::Ellipse {
            placement,
            semi_axis_1: a1c,
            semi_axis_2: a2c,
        },
        curve_placement_eval: Box::new(move |t: f64| {
            let (s, c) = t.sin_cos();
            let x = placement.ref_direction_x;
            let y = placement.axis_y();
            (
                placement.location + x * (a1c * c) + y * (a2c * s),
                x * (-a1c * s) + y * (a2c * c),
            )
        }),
    })
}

/// Robust BSpline fit of a point sequence: cubic interpolation when possible, otherwise an
/// exact-through-points degree-1 polyline. Sampled down to at most 192 knots to keep the
/// exported STEP entity bounded.
fn fit_points_to_bspline(pts: &[Point3<f64>], smooth: bool) -> Option<ExactCurve3D> {
    if pts.len() < 2 {
        return None;
    }
    let mut sel: Vec<Point3<f64>> = Vec::new();
    let stride = (pts.len() / 192).max(1);
    for (i, p) in pts.iter().enumerate() {
        if (i % stride == 0 || i + 1 == pts.len()) && sel.last().is_none_or(|q: &Point3<f64>| (q - p).norm() > 1e-7) {
            sel.push(*p);
        }
    }
    if smooth && sel.len() >= 4 {
        if let Some(c) = fit_bspline_edge_curve(&sel, false) {
            return Some(c);
        }
    }
    let n = sel.len();
    if n < 2 {
        return None;
    }
    let unique_knots: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
    let mut mults = vec![1usize; n];
    mults[0] = 2;
    mults[n - 1] = 2;
    Some(ExactCurve3D::BSplineWithKnots {
        degree: 1,
        control_points: sel,
        weights: None,
        unique_knots,
        knot_multiplicities: mults,
        is_closed: false,
    })
}

// ---------------------------------------------------------------------------------------------
// Domain-aware general SSI seeding (T13c)
// ---------------------------------------------------------------------------------------------

/// A parameter-space sampling domain for one surface axis.
#[derive(Debug, Clone, Copy)]
struct AxisDomain {
    lo: f64,
    hi: f64,
    /// Periodic axes wrap modulo `period` (angles), and must not be sampled across the seam twice.
    period: Option<f64>,
}

impl AxisDomain {
    fn span(&self) -> f64 {
        self.hi - self.lo
    }
}

/// Characteristic geometric size (mm) of a surface, used to derive sampling resolution and, for
/// surfaces with no intrinsic axial extent, a sampling extent from the *other* surface's size.
fn surface_char_size(s: &ExactSurface3D) -> Option<f64> {
    match s {
        ExactSurface3D::Plane { .. } => None,
        ExactSurface3D::Cylindrical { radius, .. } => Some(radius.abs()),
        ExactSurface3D::Conical { radius, .. } => Some(radius.abs().max(1.0)),
        ExactSurface3D::Spherical { radius, .. } => Some(radius.abs()),
        ExactSurface3D::Toroidal {
            major_radius,
            minor_radius,
            ..
        } => Some((major_radius + minor_radius).abs()),
        ExactSurface3D::BSplineSurfaceWithKnots { control_points, .. } => {
            let mut lo = Point3::from([f64::INFINITY; 3]);
            let mut hi = Point3::from([f64::NEG_INFINITY; 3]);
            for row in control_points {
                for p in row {
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                }
            }
            let d = hi - lo;
            Some(0.5 * (d.x * d.x + d.y * d.y + d.z * d.z).sqrt().max(1.0))
        }
    }
}

/// Anchor point used to estimate the distance between two surfaces.
fn surface_anchor(s: &ExactSurface3D) -> Point3<f64> {
    match s {
        ExactSurface3D::Plane { placement }
        | ExactSurface3D::Cylindrical { placement, .. }
        | ExactSurface3D::Conical { placement, .. }
        | ExactSurface3D::Spherical { placement, .. }
        | ExactSurface3D::Toroidal { placement, .. } => placement.location,
        ExactSurface3D::BSplineSurfaceWithKnots { control_points, .. } => {
            let mut acc = Vector3::zeros();
            let mut n = 0usize;
            for row in control_points {
                for p in row {
                    acc += p.coords;
                    n += 1;
                }
            }
            if n > 0 {
                Point3::from(acc / n as f64)
            } else {
                Point3::origin()
            }
        }
    }
}

/// Intrinsic (periodic / bounded) parameter ranges per surface type. `None` means the axis is
/// unbounded and a size-derived extent must be supplied by the caller.
fn intrinsic_uv_ranges(s: &ExactSurface3D) -> (Option<AxisDomain>, Option<AxisDomain>) {
    use std::f64::consts::TAU;
    let per = |p: f64| AxisDomain {
        lo: 0.0,
        hi: p,
        period: Some(p),
    };
    let bounded = |lo: f64, hi: f64| AxisDomain { lo, hi, period: None };
    match s {
        ExactSurface3D::Plane { .. } => (None, None),
        ExactSurface3D::Cylindrical { .. } => (Some(per(TAU)), None),
        ExactSurface3D::Conical { .. } => (Some(per(TAU)), None),
        ExactSurface3D::Spherical { .. } => (
            Some(per(TAU)),
            Some(bounded(
                -std::f64::consts::FRAC_PI_2 + 1e-6,
                std::f64::consts::FRAC_PI_2 - 1e-6,
            )),
        ),
        ExactSurface3D::Toroidal { .. } => (Some(per(TAU)), Some(per(TAU))),
        ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree,
            v_degree,
            u_unique_knots,
            v_unique_knots,
            ..
        } => {
            let ua = if u_unique_knots.len() >= 2 {
                let lo = *u_unique_knots.first().unwrap();
                let hi = *u_unique_knots.last().unwrap();
                if hi > lo {
                    Some(bounded(lo, hi))
                } else {
                    None
                }
            } else {
                None
            };
            let va = if v_unique_knots.len() >= 2 {
                let lo = *v_unique_knots.first().unwrap();
                let hi = *v_unique_knots.last().unwrap();
                if hi > lo {
                    Some(bounded(lo, hi))
                } else {
                    None
                }
            } else {
                None
            };
            let _ = (u_degree, v_degree);
            (ua, va)
        }
    }
}

/// Build the sampling domain for the general SSI seed search from both surfaces' *actual* parameter
/// ranges and characteristic sizes. Unbounded axes are closed with an extent derived from the
/// inter-surface distance plus the other surface's size (replacing the old hard-coded
/// `u = iu*1.2, v = iv*10.0` grid, which silently truncated every cylinder longer than 40 mm and
/// every angle beyond 4.8 rad).
fn ssi_seed_domains(s1: &ExactSurface3D, s2: &ExactSurface3D) -> ((AxisDomain, AxisDomain), (AxisDomain, AxisDomain)) {
    let a1 = surface_anchor(s1);
    let a2 = surface_anchor(s2);
    let dist = (a1 - a2).norm();
    let sz1 = surface_char_size(s1);
    let sz2 = surface_char_size(s2);
    let ext1 = (dist + sz2.unwrap_or(50.0) + sz1.unwrap_or(0.0)).clamp(1.0, 1.0e5);
    let ext2 = (dist + sz1.unwrap_or(50.0) + sz2.unwrap_or(0.0)).clamp(1.0, 1.0e5);
    let (r1u, r1v) = intrinsic_uv_ranges(s1);
    let (r2u, r2v) = intrinsic_uv_ranges(s2);
    let unbounded = |ext: f64| AxisDomain {
        lo: -ext,
        hi: ext,
        period: None,
    };
    (
        (r1u.unwrap_or(unbounded(ext1)), r1v.unwrap_or(unbounded(ext1))),
        (r2u.unwrap_or(unbounded(ext2)), r2v.unwrap_or(unbounded(ext2))),
    )
}

/// Seed grid resolution derived from the surface size: one sample every `size/4` mm of arc /
/// extent, clamped so the whole search stays bounded.
fn ssi_seed_resolution(dom: &AxisDomain, size: f64, multiplier: f64) -> usize {
    let step_mm = (size * multiplier / 4.0).clamp(1e-3, 1.0e4);
    let n = (dom.span() / step_mm).ceil();
    (n as usize).clamp(6, 48)
}

/// General surface-surface intersection via adaptive, domain-aware multi-seed 4D SSI tracing.
fn general_ssi_intersection(s1: &ExactSurface3D, s2: &ExactSurface3D) -> Option<SurfaceIntersection> {
    let ssi = SurfaceSurfaceIntersector::default();
    let (d1, _d2) = ssi_seed_domains(s1, s2);
    let scale = surface_char_size(s1)
        .or_else(|| surface_char_size(s2))
        .unwrap_or(50.0)
        .max(1e-3);
    let nu = ssi_seed_resolution(&d1.0, scale, 1.0);
    let nv = ssi_seed_resolution(&d1.1, scale, 1.0);
    // Candidate seeds ranked by surface gap.
    let mut cands: Vec<(f64, Vector4<f64>)> = Vec::with_capacity(nu * nv);
    for iu in 0..nu {
        let fu = if nu <= 1 { 0.0 } else { iu as f64 / (nu - 1) as f64 };
        // Periodic axes must not be sampled twice at the seam.
        let fu = if d1.0.period.is_some() {
            iu as f64 / nu as f64
        } else {
            fu
        };
        let u = d1.0.lo + fu * d1.0.span();
        for iv in 0..nv {
            let fv = if nv <= 1 { 0.0 } else { iv as f64 / (nv - 1) as f64 };
            let fv = if d1.1.period.is_some() {
                iv as f64 / nv as f64
            } else {
                fv
            };
            let v = d1.1.lo + fv * d1.1.span();
            let (p1, _, _, _) = s1.evaluate_d1(u, v);
            let st = project_point_to_uv(s2, p1);
            let (p2, _, _, _) = s2.evaluate_d1(st.x, st.y);
            let gap = (p1 - p2).norm();
            if gap.is_finite() {
                cands.push((gap, Vector4::new(u, v, st.x, st.y)));
            }
        }
    }
    if cands.is_empty() {
        return None;
    }
    cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    // Refine the most promising, spatially-distinct seeds and trace each; keep the best branch.
    let mut best: Option<(usize, SsiBranch)> = None;
    let mut used_pts: Vec<Point3<f64>> = Vec::new();
    let max_steps = 512usize;
    for (gap, seed) in cands.iter() {
        if *gap > scale * 4.0 + 1.0 && !used_pts.is_empty() {
            break;
        }
        let Ok((p_seed, _, q)) = ssi.refine_intersection_point_4d(s1, s2, *seed) else {
            continue;
        };
        if used_pts.iter().any(|p| (p - p_seed).norm() < scale * 0.25) {
            continue;
        }
        let Ok(branch) = ssi.trace_branch_from_seed(s1, s2, q, max_steps) else {
            continue;
        };
        if branch.points_3d.len() < 3 {
            continue;
        }
        used_pts.push(p_seed);
        let n = branch.points_3d.len();
        if best.as_ref().is_none_or(|(bn, _)| n > *bn) {
            best = Some((n, SsiBranch::from(branch)));
        }
        if best
            .as_ref()
            .is_some_and(|(_, b)| b.is_closed && b.points_3d.len() >= 8)
        {
            break;
        }
        if used_pts.len() >= 6 {
            break;
        }
    }
    let (_, branch) = best?;
    // Re-sample the traced polyline by arc length, re-project each sample onto the true 4D
    // intersection with the Newton corrector, and fit a cubic. This removes the polyline's
    // chordal sag from the returned STEP curve (T13c: the curve type stays BSpline but the
    // residual drops from ~chord-sag to the fit order).
    let refined = refine_traced_branch(&ssi, s1, s2, &branch);
    let curve_3d = if refined.len() >= 4 {
        fit_points_to_bspline(&refined, true).unwrap_or_else(|| {
            let n = branch.points_3d.len();
            let unique_knots: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
            let mut mults = vec![1usize; n];
            mults[0] = 2;
            mults[n - 1] = 2;
            ExactCurve3D::BSplineWithKnots {
                degree: 1,
                control_points: branch.points_3d.clone(),
                weights: None,
                unique_knots,
                knot_multiplicities: mults,
                is_closed: branch.is_closed,
            }
        })
    } else {
        let n = branch.points_3d.len();
        let unique_knots: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
        let mut mults = vec![1usize; n];
        mults[0] = 2;
        mults[n - 1] = 2;
        ExactCurve3D::BSplineWithKnots {
            degree: 1,
            control_points: branch.points_3d.clone(),
            weights: None,
            unique_knots,
            knot_multiplicities: mults,
            is_closed: branch.is_closed,
        }
    };
    // Measured residual of the returned curve against both surfaces.
    let mut worst = branch.max_chordal_error_mm;
    {
        let (k0, k1) = curve_param_range(&curve_3d);
        for k in 0..=64 {
            let t = k0 + (k1 - k0) * (k as f64 / 64.0);
            let (p, _) = curve_3d.evaluate_d1(t);
            if !p.coords.iter().all(|c| c.is_finite()) {
                worst = f64::INFINITY;
                break;
            }
            worst = worst.max(curve_point_surface_distance(&p, s1));
            worst = worst.max(curve_point_surface_distance(&p, s2));
        }
    }
    if !worst.is_finite() {
        return None;
    }
    let pcurve_s1 = SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(
        &refined
            .iter()
            .map(|p| {
                let (u, v) = s1.project_point_to_uv(*p);
                Point2::new(u, v)
            })
            .collect::<Vec<_>>(),
    );
    let pcurve_s2 = SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(
        &refined
            .iter()
            .map(|p| {
                let (u, v) = s2.project_point_to_uv(*p);
                Point2::new(u, v)
            })
            .collect::<Vec<_>>(),
    );
    Some(SurfaceIntersection {
        curve: SurfaceIntersectionCurve::BSpline {
            curve_3d: Box::new(curve_3d),
            pcurve_s1: Box::new(pcurve_s1),
            pcurve_s2: Box::new(pcurve_s2),
        },
        max_residual_mm: worst,
    })
}

/// Normalized parameter range `[lo, hi]` of an `ExactCurve3D`'s valid evaluation interval.
fn curve_param_range(c: &ExactCurve3D) -> (f64, f64) {
    match c {
        ExactCurve3D::BSplineWithKnots {
            degree,
            unique_knots,
            knot_multiplicities,
            ..
        } => {
            let mut flat: Vec<f64> = Vec::new();
            for (k, m) in unique_knots.iter().zip(knot_multiplicities.iter()) {
                for _ in 0..*m {
                    flat.push(*k);
                }
            }
            let n_ctrl = unique_knots
                .iter()
                .zip(knot_multiplicities)
                .map(|(_, m)| *m)
                .sum::<usize>();
            let hi_idx = (n_ctrl).min(flat.len().saturating_sub(1));
            let lo = flat.get(*degree).copied().unwrap_or(0.0);
            let hi = flat.get(hi_idx).copied().unwrap_or(1.0);
            if hi > lo {
                (lo, hi)
            } else {
                (0.0, 1.0)
            }
        }
        ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. } => (0.0, std::f64::consts::TAU),
        _ => (0.0, 1.0),
    }
}

/// Re-sample a traced SSI branch by arc length and re-project every sample onto the true 4D
/// intersection with the Newton corrector, so a cubic fit through the samples has no accumulated
/// chordal sag.
fn refine_traced_branch(
    ssi: &SurfaceSurfaceIntersector,
    s1: &ExactSurface3D,
    s2: &ExactSurface3D,
    branch: &SsiBranch,
) -> Vec<Point3<f64>> {
    let pts = &branch.points_3d;
    if pts.len() < 4 {
        return pts.clone();
    }
    // Cumulative arc length.
    let mut cum = Vec::with_capacity(pts.len());
    let mut acc = 0.0;
    cum.push(0.0);
    for i in 1..pts.len() {
        acc += (pts[i] - pts[i - 1]).norm();
        cum.push(acc);
    }
    if acc < 1e-9 {
        return pts.clone();
    }
    let target_n = pts.len().clamp(8, 96);
    let mut out = Vec::with_capacity(target_n);
    let mut seg = 0usize;
    for k in 0..target_n {
        // Closed loops keep the closing sample; open curves are sampled inclusively.
        let s = if branch.is_closed {
            acc * (k as f64) / (target_n as f64)
        } else {
            acc * (k as f64) / ((target_n - 1) as f64)
        };
        while seg + 1 < cum.len() && cum[seg + 1] < s {
            seg += 1;
        }
        let p = if seg + 1 < pts.len() {
            let denom = cum[seg + 1] - cum[seg];
            if denom > 1e-12 {
                let t = ((s - cum[seg]) / denom).clamp(0.0, 1.0);
                pts[seg] + (pts[seg + 1] - pts[seg]) * t
            } else {
                pts[seg]
            }
        } else {
            *pts.last().unwrap()
        };
        let (u1, v1) = s1.project_point_to_uv(p);
        let (u2, v2) = s2.project_point_to_uv(p);
        match ssi.refine_intersection_point_4d(s1, s2, nalgebra::Vector4::new(u1, v1, u2, v2)) {
            Ok((pr, _, _)) => out.push(pr),
            Err(_) => out.push(p),
        }
    }
    out
}

/// Small local mirror of the SSI branch to avoid depending on the tracer's lifetime details.
struct SsiBranch {
    points_3d: Vec<Point3<f64>>,
    is_closed: bool,
    max_chordal_error_mm: f64,
}

impl From<crate::ssi_fillet::SsiIntersectionBranch> for SsiBranch {
    fn from(b: crate::ssi_fillet::SsiIntersectionBranch) -> Self {
        Self {
            points_3d: b.points_3d,
            is_closed: b.is_closed_loop,
            max_chordal_error_mm: b.max_chordal_error_mm,
        }
    }
}

/// Distance from a point to a surface, using the surface's own projection + evaluation.
fn curve_point_surface_distance(p: &Point3<f64>, s: &ExactSurface3D) -> f64 {
    let (u, v) = s.project_point_to_uv(*p);
    let (ps, _, _, _) = s.evaluate_d1(u, v);
    (ps - p).norm()
}

pub fn is_pure_planar_exact_brep(brep: &ExactManifoldSolidBRep) -> bool {
    !brep.faces.is_empty()
        && brep
            .faces
            .values()
            .all(|f| matches!(f.surface, ExactSurface3D::Plane { .. }))
}

/// Try pure analytical exact boolean without running BSP (e.g. cylinder subtraction inside planar faces).
pub fn try_direct_analytic_exact_boolean(
    base: &ExactManifoldSolidBRep,
    tool: &ExactManifoldSolidBRep,
    op: ConstructiveOpKind,
    feature_tag: &str,
) -> Result<(ExactManifoldSolidBRep, Option<ExactManifoldSolidBRep>), String> {
    if op == ConstructiveOpKind::BooleanSubtract && is_cylinder_inside_box_faces(base, tool) {
        let res = subtract_cylinder_from_exact_brep(base, tool, feature_tag)?;
        res.0.validate_closed_manifold()?;
        res.0.validate_three_curve_consistency(1e-3)?;
        return Ok(res);
    }
    Err("No direct analytic boolean shortcut for operand pair".into())
}

/// Exact Dual-Domain B-Rep Boolean operation (`Subtract`, `Union`, `Intersect`) preserving
/// analytical faces (`Plane`, `Cylindrical`, `Conical`, `Spherical`, `Toroidal`, `BSpline`),
/// `PCurve2D` trim loops, and `ExactCurve3D` (`Line`, `Circle`, `Ellipse`, `BSpline`).
pub fn boolean_exact_brep(
    base: &ExactManifoldSolidBRep,
    tool: &ExactManifoldSolidBRep,
    op: ConstructiveOpKind,
    feature_tag: &str,
) -> Result<(ExactManifoldSolidBRep, Option<ExactManifoldSolidBRep>), String> {
    // WP-18.4 / R03: every exact boolean is a request-budget checkpoint. The analytic N-ary fold
    // (`HybridGeometryKernel::boolean_subtract_many`) calls this function directly, so without the
    // check here a pattern request could build all N holes long after its deadline expired (measured:
    // a 48-hole `linear_pattern` ran 511 ms against a 1 ms budget and only the *post-hoc* measurement
    // noticed). With it, the fold aborts at the next hole and the request fails as a timeout.
    crate::brep::check_request_deadline("boolean_exact_brep", "the exact analytical boolean")?;
    let trace = std::env::var("AETHER_TRACE_EXACT").is_ok();
    let kinds = |b: &ExactManifoldSolidBRep| {
        let mut v: Vec<String> = b
            .faces
            .values()
            .map(|f| match &f.surface {
                ExactSurface3D::Plane { .. } => "P".to_string(),
                ExactSurface3D::Cylindrical { .. } => "C".to_string(),
                ExactSurface3D::Conical { .. } => "N".to_string(),
                ExactSurface3D::Spherical { .. } => "S".to_string(),
                ExactSurface3D::Toroidal { .. } => "T".to_string(),
                ExactSurface3D::BSplineSurfaceWithKnots { .. } => "B".to_string(),
            })
            .collect();
        v.sort();
        v.dedup();
        v.join("")
    };
    if trace {
        eprintln!(
            "[exact] tag={} op={:?} base=[{}] tool=[{}]",
            feature_tag,
            op,
            kinds(base),
            kinds(tool)
        );
    }
    if op == ConstructiveOpKind::BooleanSubtract && is_cylinder_inside_box_faces(base, tool) {
        let r = subtract_cylinder_from_exact_brep(base, tool, feature_tag);
        if trace {
            eprintln!(
                "[exact]   -> subtract_cyl_from_box: {:?}",
                r.as_ref().map(|_| "ok").map_err(|e| e.as_str())
            );
        }
        if r.is_ok() {
            return r;
        }
        // Analytic cylinder trimming could not represent this cut: fall through to the general
        // exact-surface re-attribution path instead of losing exactness outright.
    }
    if is_pure_planar_exact_brep(base) && is_pure_planar_exact_brep(tool) {
        let base_s = tessellate_exact_brep_to_solid(base);
        let tool_s = tessellate_exact_brep_to_solid(tool);
        let (res_s, ghost_s) = boolean_brep_bsp(&base_s, &tool_s, op, feature_tag, true)?;
        let coalesced = coalesce_solid_to_exact_brep(&res_s, feature_tag);
        if trace {
            eprintln!("[exact]   -> planar_bsp_coalesce: {}", coalesced.is_some());
        }
        if let Some(exact_res) = coalesced {
            let exact_ghost = ghost_s.and_then(|g| coalesce_solid_to_exact_brep(&g, &format!("{}_ghost", feature_tag)));
            return Ok((exact_res, exact_ghost));
        }
    }
    // T13c: general exact path — run the BSP on the exact operands, then re-attribute every
    // tessellated face to its exact analytical surface and rebuild the trim loops from exact
    // surface-surface intersection curves. Gated on `validate_closed_manifold`,
    // `validate_three_curve_consistency(1e-3)` and independent volume audit (2%).
    {
        let base_s = tessellate_exact_brep_to_solid(base);
        let tool_s = tessellate_exact_brep_to_solid(tool);
        match boolean_brep_bsp(&base_s, &tool_s, op, feature_tag, true) {
            Ok((res_s, ghost_s)) => {
                let coalesced = coalesce_solid_to_analytic_exact_brep(&res_s, feature_tag);
                if trace {
                    eprintln!(
                        "[exact]   -> analytic_coalesce: {:?}",
                        coalesced.as_ref().map(|b| b.faces.len()).map_err(|e| e.as_str())
                    );
                }
                if let Ok(exact_res) = coalesced {
                    let exact_ghost = ghost_s
                        .as_ref()
                        .and_then(|g| coalesce_solid_to_analytic_exact_brep(g, &format!("{}_ghost", feature_tag)).ok());
                    return Ok((exact_res, exact_ghost));
                }
            }
            Err(e) => {
                if trace {
                    eprintln!("[exact]   -> general BSP failed: {e}");
                }
            }
        }
    }
    if trace {
        eprintln!("[exact]   -> FAIL unsupported combination");
    }
    Err("Exact B-Rep direct boolean requires further trimming; delegate to hybrid kernel".into())
}

/// Detect whether `tool` is a cylindrical solid that the direct analytic cylinder trim can remove
/// from `base` — i.e. a bore through the planar caps of a body whose curved boundary is **coaxial**
/// with the cut.
///
/// WP-K11 (M20) made this predicate **stricter**, and the reason needs to be recorded:
///
/// 1. The trim itself was fixed so that the cylinder side face traverses each shared circle in the
///    direction opposite to the plane face that owns it. Before the fix every through/blind bore
///    produced a non-manifold B-Rep, so the closed-manifold audit rejected the shortcut and this
///    predicate's looseness (it only asked "is there some cylinder and some plane") never showed:
///    the worst case was a slower BSP fallback that produced the *right* geometry.
/// 2. With the audit passing, the shortcut actually runs, so the precondition has to be spelled
///    out: a cylinder pushed through **unrelated curved material** (a suspension knuckle's bearing
///    carrier and strut boss, whose axes are not the bore axis) is not a "hole in planar caps".
///    The analytic trim only splits the planar faces, so it cannot represent the bore's real
///    boundary there and silently changes the volume (measured −3.0 % on the CATIA-checked front
///    knuckle). Such operands must keep the BSP path — hence the stricter predicate below.
///
/// Concretely the shortcut is admitted only when
/// * the tool is cylindrical (every cylindrical face of the tool shares one axis direction — sign
///   irrelevant — **and one radius**, since the trim inserts the *first* cylindrical face's radius
///   as the cut circle), and
/// * every face of the base is either a plane, an inner (cavity) cylinder **parallel to that axis**,
///   or — `WP-18.4` — at most one **outer** cylinder that is **coaxial** with the tool and strictly
///   larger than it.
///
/// A drilled box/plate (the WP-K11 benchmark family: planar caps plus coaxial bores) satisfies
/// this; a multi-axis casting does not and falls back to the general exact/BSP boolean.
///
/// # `WP-18.4`: why the single **outer** cylinder is now admitted
///
/// A solid disc is bounded by `2` parallel planar caps plus `1` cylindrical **rim**
/// (`same_sense == true`) whose axis is parallel to the cut. That is the `disc32` (M20) family, and
/// `WP-K11` had to leave it on the BSP path — one ~180 ms rebuild per bore, 6.62 s for 32 holes —
/// because this predicate rejected `same_sense == true` cylinder faces outright (`WP-K11` §5.2,
/// re-measured here at kernel level: 5.49 s). The rejection was written for a *different* case: a
/// bore pushed through unrelated curved material (a knuckle's strut boss), where splitting only the
/// planar faces silently changes the volume.
///
/// The two cases are distinguishable, and that is exactly the extra condition below:
///
/// * the rim must be **parallel** to the cut axis, and
/// * the cut must lie **strictly inside the rim in the transverse plane**:
///   `|transverse offset of the tool axis| + tool_radius < rim_radius` (1e-6 mm slack), i.e. the
///   bore is strictly inside the annular band of material and never touches the rim.
///
/// Together with the trim's own `point_and_disk_inside_plane_outer_loop` check (the cut disk must
/// lie strictly inside *both* caps' outer loops, and clear of every existing inner loop) this means
/// the bore's whole boundary is the two cap circles plus the new bore wall — precisely what the
/// analytic trim writes, and what a bolt pattern in a disc (`disc32`: 32 bores on a ⌀80 bolt circle
/// of a ⌀120 disc) needs. A boss/ring that the union left on the boundary is not coaxial with the
/// bore in the recorded failing parts, and a stepped disc has two outer cylinders, so both keep the
/// BSP path (`<= 1` outer cylinder is required).
fn is_cylinder_inside_box_faces(base: &ExactManifoldSolidBRep, tool: &ExactManifoldSolidBRep) -> bool {
    let mut tool_axis: Option<Vector3<f64>> = None;
    let mut tool_cutter: Option<(Axis2Placement3D, f64)> = None;
    for face in tool.faces.values() {
        if let ExactSurface3D::Cylindrical { placement, radius } = &face.surface {
            match tool_axis {
                None => {
                    tool_axis = Some(placement.axis_z);
                    tool_cutter = Some((*placement, *radius));
                }
                Some(axis) => {
                    if axis.cross(&placement.axis_z).norm() > 1e-9 {
                        return false;
                    }
                    // The trim cuts at the *first* cylindrical face's radius; a stepped cutter would
                    // be mis-represented, so it keeps the general path.
                    match tool_cutter {
                        Some((_, r)) if (r - radius).abs() <= 1e-9 => {}
                        _ => return false,
                    }
                }
            }
        }
    }
    let Some(tool_axis) = tool_axis else {
        return false;
    };
    let Some((tool_placement, tool_radius)) = tool_cutter else {
        return false;
    };
    let mut has_plane = false;
    let mut outer_cylinders = 0usize;
    for face in base.faces.values() {
        match &face.surface {
            ExactSurface3D::Plane { .. } => has_plane = true,
            // A coaxial **cavity** wall (a previously drilled hole) keeps the shape family valid.
            // `same_sense == false` means the face's normal points into the cavity, i.e. the face
            // is an inner wall. A `true` face is an outer wall (a disc rim, a boss, a ring): it is
            // admitted only under the coaxial-and-strictly-larger condition documented above.
            ExactSurface3D::Cylindrical { placement, radius } => {
                if placement.axis_z.cross(&tool_axis).norm() > 1e-9 {
                    return false;
                }
                if face.same_sense {
                    outer_cylinders += 1;
                    if outer_cylinders > 1 {
                        // A stepped disc has two coaxial outer cylinders; splitting only the caps
                        // cannot represent the step, so it keeps the BSP path.
                        return false;
                    }
                    // The cut must sit strictly inside the rim in the transverse plane: the bore is
                    // a hole in the caps, never a notch in the rim.
                    let d = tool_placement.location - placement.location;
                    let perpendicular = d - tool_axis * d.dot(&tool_axis);
                    if perpendicular.norm() + tool_radius >= *radius - 1e-6 {
                        return false;
                    }
                }
            }
            _ => return false,
        }
    }
    has_plane
}

/// Exact analytical B-Rep subtraction of a cylindrical tool (through-hole or blind-hole) from an
/// existing `ExactManifoldSolidBRep`, inserting exact `CIRCLE` `InnerLoop`s (`FACE_BOUND`),
/// `CYLINDRICAL_SURFACE` inner wall, and optional blind-hole floor `PLANE`!
fn subtract_cylinder_from_exact_brep(
    base: &ExactManifoldSolidBRep,
    tool: &ExactManifoldSolidBRep,
    feature_tag: &str,
) -> Result<(ExactManifoldSolidBRep, Option<ExactManifoldSolidBRep>), String> {
    let cyl_face = tool
        .faces
        .values()
        .find(|f| matches!(f.surface, ExactSurface3D::Cylindrical { .. }))
        .ok_or("Tool solid has no cylindrical surface")?;
    let (cyl_place_raw, radius) = match cyl_face.surface {
        ExactSurface3D::Cylindrical { placement, radius } => (placement, radius),
        _ => unreachable!(),
    };

    let for_each_sample = |brep: &ExactManifoldSolidBRep, f: &mut dyn FnMut(Point3<f64>)| {
        for v in brep.vertices.values() {
            f(v.point);
        }
        for edge in brep.edges.values() {
            if !matches!(edge.curve_3d, ExactCurve3D::Line { .. }) {
                for s in 1..16 {
                    let t = edge.t_start + (edge.t_end - edge.t_start) * (s as f64 / 16.0);
                    let (pt, _) = edge.curve_3d.evaluate_d1(t);
                    f(pt);
                }
            }
        }
    };

    // Determine tool axial extent [z_min, z_max] along cyl_place_raw.axis_z
    let mut tool_z_min = f64::INFINITY;
    let mut tool_z_max = f64::NEG_INFINITY;
    for_each_sample(tool, &mut |pt| {
        let t = (pt - cyl_place_raw.location).dot(&cyl_place_raw.axis_z);
        tool_z_min = tool_z_min.min(t);
        tool_z_max = tool_z_max.max(t);
    });

    // Determine base bounding box along cyl_place_raw.axis_z and transverse plane
    let mut base_z_min = f64::INFINITY;
    let mut base_z_max = f64::NEG_INFINITY;
    let cyl_x = cyl_place_raw.ref_direction_x;
    let cyl_y = cyl_place_raw.axis_y();
    let (mut bx_min, mut bx_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut by_min, mut by_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for_each_sample(base, &mut |pt| {
        let d = pt - cyl_place_raw.location;
        let t = d.dot(&cyl_place_raw.axis_z);
        base_z_min = base_z_min.min(t);
        base_z_max = base_z_max.max(t);
        let dx = d.dot(&cyl_x);
        let dy = d.dot(&cyl_y);
        bx_min = bx_min.min(dx);
        bx_max = bx_max.max(dx);
        by_min = by_min.min(dy);
        by_max = by_max.max(dy);
    });

    let mut z_lo = tool_z_min.max(base_z_min);
    let mut z_hi = tool_z_max.min(base_z_max);
    if z_hi <= z_lo + 1e-6 {
        return Ok((base.clone(), None));
    }
    if bx_max < -radius - 1e-5 || bx_min > radius + 1e-5 || by_max < -radius - 1e-5 || by_min > radius + 1e-5 {
        return Ok((base.clone(), None));
    }

    let mut out = base.clone();
    out.name = feature_tag.to_string();
    let mut next_vid = out.vertices.keys().copied().max().unwrap_or(0) + 1;
    let mut next_eid = out.edges.keys().copied().max().unwrap_or(0) + 1;
    let mut next_fid = out.faces.keys().copied().max().unwrap_or(0) + 1;
    let mut next_lid = out
        .faces
        .values()
        .flat_map(|f| f.bounds.iter().map(|b| b.id))
        .max()
        .unwrap_or(0)
        + 1;

    // Collect planar cuts (both perpendicular Circles AND oblique Ellipses!)
    struct PlaneCut {
        fid: u32,
        t_axis: f64,
        is_oblique: bool,
        center: Point3<f64>,
        plane_place: Axis2Placement3D,
        face_same_sense: bool,
        curve_place: Axis2Placement3D,
        semi_a: f64,
        semi_b: f64,
        seam_pt: Point3<f64>,
    }

    let mut plane_cuts: Vec<PlaneCut> = Vec::new();
    let face_keys: Vec<u32> = out.faces.keys().copied().collect();
    for fid in face_keys {
        let face = out.faces[&fid].clone();
        if let ExactSurface3D::Plane { placement } = face.surface {
            let denom = placement.axis_z.dot(&cyl_place_raw.axis_z);
            let cos_nd = denom.abs();
            if cos_nd < 0.08 {
                continue;
            }
            let t_axis = placement.axis_z.dot(&(placement.location - cyl_place_raw.location)) / denom;
            if t_axis < tool_z_min - 1e-5 || t_axis > tool_z_max + 1e-5 {
                continue;
            }
            let center_on_plane = cyl_place_raw.location + cyl_place_raw.axis_z * t_axis;
            let uv_center = project_point_to_uv(&face.surface, center_on_plane);
            let is_oblique = cos_nd < 1.0 - 1e-6;

            if !is_oblique {
                if !point_and_disk_inside_plane_outer_loop(&face, &out.edges, uv_center, radius) {
                    continue;
                }
                let curve_place =
                    Axis2Placement3D::new(center_on_plane, cyl_place_raw.axis_z, cyl_place_raw.ref_direction_x);
                let seam_pt = center_on_plane + cyl_place_raw.ref_direction_x * radius;
                plane_cuts.push(PlaneCut {
                    fid,
                    t_axis,
                    is_oblique: false,
                    center: center_on_plane,
                    plane_place: placement,
                    face_same_sense: face.same_sense,
                    curve_place,
                    semi_a: radius,
                    semi_b: radius,
                    seam_pt,
                });
            } else {
                // Exact Cylinder-Plane oblique Ellipse SSI: minor = r, major = r / |n . d|
                let ell_z = if denom > 0.0 {
                    placement.axis_z
                } else {
                    -placement.axis_z
                };
                let maj_dir = (cyl_place_raw.axis_z - ell_z * ell_z.dot(&cyl_place_raw.axis_z)).normalize();
                let min_dir = ell_z.cross(&maj_dir).normalize();
                let semi_a = radius / cos_nd;
                let semi_b = radius;
                if !point_and_ellipse_inside_plane_outer_loop(
                    &face,
                    &out.edges,
                    center_on_plane,
                    maj_dir,
                    min_dir,
                    semi_a,
                    semi_b,
                ) {
                    continue;
                }
                let curve_place = Axis2Placement3D::new(center_on_plane, ell_z, maj_dir);
                let seam_pt = center_on_plane + maj_dir * semi_a;
                plane_cuts.push(PlaneCut {
                    fid,
                    t_axis,
                    is_oblique: true,
                    center: center_on_plane,
                    plane_place: placement,
                    face_same_sense: face.same_sense,
                    curve_place,
                    semi_a,
                    semi_b,
                    seam_pt,
                });
            }
        }
    }

    if plane_cuts.is_empty() {
        return Err("Cylinder does not lie strictly inside planar face loops; use general BSP".into());
    }
    plane_cuts.sort_by(|a, b| a.t_axis.partial_cmp(&b.t_axis).unwrap_or(std::cmp::Ordering::Equal));

    // Re-align cylinder ref_direction_x cleanly to the oblique major projection if oblique cuts exist
    let cyl_place = if let Some(ob) = plane_cuts.iter().find(|c| c.is_oblique) {
        let proj_x = (ob.curve_place.ref_direction_x
            - cyl_place_raw.axis_z * ob.curve_place.ref_direction_x.dot(&cyl_place_raw.axis_z))
        .try_normalize(1e-9)
        .unwrap_or(cyl_place_raw.ref_direction_x);
        Axis2Placement3D::new(cyl_place_raw.location, cyl_place_raw.axis_z, proj_x)
    } else {
        cyl_place_raw
    };

    // Update axial bounds to actual cut entry/exit planes when both ends cut through planar faces
    let mut cut_edges: Vec<(f64, u32, u32, bool)> = Vec::new();
    for cut in &plane_cuts {
        let vid = next_vid;
        next_vid += 1;
        out.vertices.insert(
            vid,
            TopoVertex {
                id: vid,
                point: cut.seam_pt,
                tolerance: 1e-7,
            },
        );
        let eid = next_eid;
        next_eid += 1;
        let curve_3d = if cut.is_oblique {
            ExactCurve3D::Ellipse {
                placement: cut.curve_place,
                semi_axis_1: cut.semi_a,
                semi_axis_2: cut.semi_b,
            }
        } else {
            ExactCurve3D::Circle {
                placement: cut.curve_place,
                radius,
            }
        };
        out.edges.insert(
            eid,
            TopoEdge {
                id: eid,
                start_vertex_id: vid,
                end_vertex_id: vid,
                curve_3d,
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        let same_y = cut.plane_place.axis_y().dot(&cut.curve_place.axis_y()) > 0.0;
        let same_n = cut.plane_place.axis_z.dot(&cut.curve_place.axis_z) > 0.0;
        // Inner hole loop must wind CW relative to face's outward normal
        let ccw_wrt_face_normal = if cut.face_same_sense { same_n } else { !same_n };
        let inner_ori = !ccw_wrt_face_normal;
        let _ = same_y;
        let pcurve_plane = if !cut.is_oblique
            && cut.plane_place.axis_y().dot(&cyl_place.axis_y()) > 0.0
            && (cut.plane_place.ref_direction_x - cyl_place.ref_direction_x).norm() < 1e-6
        {
            Some(ParametricCurve2D::Circle2D {
                center: project_point_to_uv(
                    &ExactSurface3D::Plane {
                        placement: cut.plane_place,
                    },
                    cut.center,
                ),
                radius,
            })
        } else {
            None
        };

        let lid = next_lid;
        next_lid += 1;
        if let Some(mf) = out.faces.get_mut(&cut.fid) {
            mf.bounds.push(TopoLoop {
                id: lid,
                is_outer_bound: false,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: eid,
                    orientation: inner_ori,
                    pcurve_uv: pcurve_plane,
                }],
                orientation: true,
            });
        }
        cut_edges.push((cut.t_axis, eid, vid, inner_ori));
    }

    let cut_bot_edge = if cut_edges.len() >= 2 {
        z_lo = cut_edges.first().unwrap().0;
        Some((
            cut_edges.first().unwrap().1,
            cut_edges.first().unwrap().2,
            cut_edges.first().unwrap().3,
        ))
    } else if (cut_edges[0].0 - z_lo).abs() < (z_hi - cut_edges[0].0).abs() {
        z_lo = cut_edges[0].0;
        Some((cut_edges[0].1, cut_edges[0].2, cut_edges[0].3))
    } else {
        None
    };
    let cut_top_edge = if cut_edges.len() >= 2 {
        z_hi = cut_edges.last().unwrap().0;
        Some((
            cut_edges.last().unwrap().1,
            cut_edges.last().unwrap().2,
            cut_edges.last().unwrap().3,
        ))
    } else if cut_bot_edge.is_none() {
        z_hi = cut_edges[0].0;
        Some((cut_edges[0].1, cut_edges[0].2, cut_edges[0].3))
    } else {
        None
    };

    // Check whether this cylinder cleanly cross-intersects an existing cylindrical bore in `base` (T1.4!)
    if let (Some((eid_lo, v_lo, _)), Some((eid_hi, v_hi, _))) = (cut_bot_edge, cut_top_edge) {
        if try_cross_cylinder_exact_trim(
            &mut out,
            cyl_place,
            radius,
            z_lo,
            z_hi,
            eid_lo,
            v_lo,
            eid_hi,
            v_hi,
            &mut next_vid,
            &mut next_eid,
            &mut next_fid,
            &mut next_lid,
            feature_tag,
        )
        .is_some()
        {
            let ghost = ExactManifoldSolidBRep::make_exact_cylinder(
                radius,
                z_hi - z_lo,
                Axis2Placement3D::new(
                    cyl_place.location + cyl_place.axis_z * z_lo,
                    cyl_place.axis_z,
                    cyl_place.ref_direction_x,
                ),
                &format!("{}_ghost", feature_tag),
                feature_tag,
            );
            return Ok((out, Some(ghost)));
        }
    }

    // Create missing cap edge if blind hole
    let (eid_bot, v_bot_id, ori_bot) = if let Some((e, v, ori)) = cut_bot_edge {
        (e, Some(v), ori)
    } else {
        let p_bot = cyl_place.location + cyl_place.axis_z * z_lo;
        let vid = next_vid;
        next_vid += 1;
        out.vertices.insert(
            vid,
            TopoVertex {
                id: vid,
                point: p_bot + cyl_place.ref_direction_x * radius,
                tolerance: 1e-7,
            },
        );
        let eid = next_eid;
        next_eid += 1;
        out.edges.insert(
            eid,
            TopoEdge {
                id: eid,
                start_vertex_id: vid,
                end_vertex_id: vid,
                curve_3d: ExactCurve3D::Circle {
                    placement: Axis2Placement3D::new(p_bot, cyl_place.axis_z, cyl_place.ref_direction_x),
                    radius,
                },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        let floor_fid = next_fid;
        next_fid += 1;
        let floor_lid = next_lid;
        next_lid += 1;
        out.faces.insert(
            floor_fid,
            TopoAdvancedFace {
                id: floor_fid,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(p_bot, cyl_place.axis_z, cyl_place.ref_direction_x),
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: floor_lid,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: eid,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Circle2D {
                            center: Point2::origin(),
                            radius,
                        }),
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.90, 0.35, 0.30]),
            },
        );
        out.outer_shell.face_ids.push(floor_fid);
        (eid, Some(vid), true)
    };

    let (eid_top, v_top_id, ori_top) = if let Some((e, v, ori)) = cut_top_edge {
        (e, Some(v), ori)
    } else {
        let p_top = cyl_place.location + cyl_place.axis_z * z_hi;
        let vid = next_vid;
        out.vertices.insert(
            vid,
            TopoVertex {
                id: vid,
                point: p_top + cyl_place.ref_direction_x * radius,
                tolerance: 1e-7,
            },
        );
        let eid = next_eid;
        next_eid += 1;
        out.edges.insert(
            eid,
            TopoEdge {
                id: eid,
                start_vertex_id: vid,
                end_vertex_id: vid,
                curve_3d: ExactCurve3D::Circle {
                    placement: Axis2Placement3D::new(p_top, cyl_place.axis_z, cyl_place.ref_direction_x),
                    radius,
                },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        let ceil_fid = next_fid;
        next_fid += 1;
        let ceil_lid = next_lid;
        next_lid += 1;
        out.faces.insert(
            ceil_fid,
            TopoAdvancedFace {
                id: ceil_fid,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(p_top, cyl_place.axis_z, cyl_place.ref_direction_x),
                },
                same_sense: false,
                bounds: vec![TopoLoop {
                    id: ceil_lid,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: eid,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Circle2D {
                            center: Point2::origin(),
                            radius,
                        }),
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.90, 0.35, 0.30]),
            },
        );
        out.outer_shell.face_ids.push(ceil_fid);
        (eid, Some(vid), false)
    };

    // Add seam vertical edge between v_bot and v_top + exact Cylindrical inner wall face (same_sense = false!)
    let va = v_bot_id.unwrap();
    let vb = v_top_id.unwrap();
    let e_seam = next_eid;
    out.edges.insert(
        e_seam,
        TopoEdge {
            id: e_seam,
            start_vertex_id: va,
            end_vertex_id: vb,
            curve_3d: ExactCurve3D::Line {
                origin: out.vertices[&va].point,
                dir: cyl_place.axis_z,
            },
            t_start: 0.0,
            t_end: z_hi - z_lo,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );

    let cyl_fid = next_fid;
    let cyl_lid = next_lid;
    out.faces.insert(
        cyl_fid,
        TopoAdvancedFace {
            id: cyl_fid,
            surface: ExactSurface3D::Cylindrical {
                placement: cyl_place,
                radius,
            },
            same_sense: false, // Inward normal pointing into the solid cavity
            bounds: vec![TopoLoop {
                id: cyl_lid,
                is_outer_bound: true,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: eid_bot,
                        // The side face shares this circle with the plane/floor face; a closed
                        // solid requires the two traversals to be opposite (WP-K11).
                        orientation: !ori_bot,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, z_lo),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: e_seam,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(std::f64::consts::TAU, z_lo),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: eid_top,
                        orientation: !ori_top,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, z_hi),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: e_seam,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, z_lo),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    },
                ],
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: Some([0.90, 0.35, 0.30]),
        },
    );
    out.outer_shell.face_ids.push(cyl_fid);

    // Construct exact ghost tool solid (the clipped cylinder between z_lo..z_hi)
    let ghost = ExactManifoldSolidBRep::make_exact_cylinder(
        radius,
        z_hi - z_lo,
        Axis2Placement3D::new(
            cyl_place.location + cyl_place.axis_z * z_lo,
            cyl_place.axis_z,
            cyl_place.ref_direction_x,
        ),
        &format!("{}_ghost", feature_tag),
        feature_tag,
    );

    out.populate_missing_pcurves();
    Ok((out, Some(ghost)))
}

fn fit_bspline_edge_curve(pts: &[Point3<f64>], is_closed: bool) -> Option<ExactCurve3D> {
    let curve = aether_math::nurbs_math::global_bspline_curve_interp(pts, 3.min(pts.len().saturating_sub(1))).ok()?;
    let (uk, mults) = aether_math::nurbs_math::unique_knots_and_mults(&curve.knots);
    Some(ExactCurve3D::BSplineWithKnots {
        degree: curve.degree,
        control_points: curve.control_points,
        weights: None,
        unique_knots: uk,
        knot_multiplicities: mults,
        is_closed,
    })
}

/// Exact Cylinder-Cylinder cross-intersection (`r2 <= r1`) SSI B-Rep trimming (`T1.4`):
/// inserts two `B_SPLINE_CURVE_WITH_KNOTS` saddle `FACE_BOUND` inner loops on the existing pierced
/// `CYLINDRICAL_SURFACE` and trims the intersecting tool bore into left/right exact cylindrical sleeves.
#[allow(clippy::too_many_arguments)]
fn try_cross_cylinder_exact_trim(
    out: &mut ExactManifoldSolidBRep,
    cyl2: Axis2Placement3D,
    r2: f64,
    z_lo: f64,
    z_hi: f64,
    eid_lo: u32,
    v_lo: u32,
    eid_hi: u32,
    v_hi: u32,
    next_vid: &mut u32,
    next_eid: &mut u32,
    next_fid: &mut u32,
    next_lid: &mut u32,
    feature_tag: &str,
) -> Option<()> {
    let d2 = cyl2.axis_z.normalize();
    let mut target_cyl1: Option<(u32, Axis2Placement3D, f64)> = None;

    for (&fid, face) in &out.faces {
        if let ExactSurface3D::Cylindrical {
            placement: c1,
            radius: r1,
        } = face.surface
        {
            let d1 = c1.axis_z.normalize();
            if d1.dot(&d2).abs() > 0.25 {
                continue;
            }
            if r2 > r1 + 1e-5 {
                continue;
            }
            let d2_perp = d2 - d1 * d1.dot(&d2);
            let a = d2_perp.norm_squared();
            if a < 1e-8 {
                continue;
            }
            let rel = cyl2.location - c1.location;
            let rel_perp = rel - d1 * d1.dot(&rel);
            let s_mid = -rel_perp.dot(&d2_perp) / a;
            if s_mid <= z_lo + r1 * 0.5 || s_mid >= z_hi - r1 * 0.5 {
                continue;
            }
            let closest = cyl2.location + d2 * s_mid;
            let perp_miss = (closest - c1.location) - d1 * d1.dot(&(closest - c1.location));
            if perp_miss.norm() + r2 > r1 + 1e-4 {
                continue;
            }
            let z_on_c1 = (closest - c1.location).dot(&d1);
            // Verify Z-span on base vertices covers the bore intersection cleanly
            let (mut z1_min, mut z1_max) = (f64::INFINITY, f64::NEG_INFINITY);
            for v in out.vertices.values() {
                let z = (v.point - c1.location).dot(&d1);
                z1_min = z1_min.min(z);
                z1_max = z1_max.max(z);
            }
            if z_on_c1 - r2 <= z1_min + 1e-3 || z_on_c1 + r2 >= z1_max - 1e-3 {
                continue;
            }
            target_cyl1 = Some((fid, c1, r1));
            break;
        }
    }

    let (fid_c1, c1, r1) = target_cyl1?;
    let d1 = c1.axis_z.normalize();
    let u2 = d1.cross(&d2).normalize();
    let v2 = d2.cross(&u2).normalize();
    let d2_perp = d2 - d1 * d1.dot(&d2);
    let a = d2_perp.norm_squared();

    let eval_saddle = |phi: f64| -> Option<(Point3<f64>, Point3<f64>)> {
        let rim = (u2 * phi.cos() + v2 * phi.sin()) * r2;
        let delta = cyl2.location.coords + rim - c1.location.coords;
        let delta_perp = delta - d1 * d1.dot(&delta);
        let b = delta_perp.dot(&d2_perp);
        let c = delta_perp.norm_squared() - r1 * r1;
        let disc = (b * b - a * c).max(0.0);
        let sq = disc.sqrt();
        let s_l = (-b - sq) / a;
        let s_r = (-b + sq) / a;
        Some((
            Point3::from(cyl2.location.coords + rim + d2 * s_l),
            Point3::from(cyl2.location.coords + rim + d2 * s_r),
        ))
    };

    // Determine azimuth phi_0 corresponding to cyl2.ref_direction_x
    let phi_0 = cyl2.ref_direction_x.dot(&v2).atan2(cyl2.ref_direction_x.dot(&u2));
    let (p_l0, p_r0) = eval_saddle(phi_0)?;
    let (p_la, p_ra) = eval_saddle(0.0)?;
    let (p_lb, p_rb) = eval_saddle(std::f64::consts::PI)?;
    let equal_pinch = (p_la - p_ra).norm() < 1e-3 && (p_lb - p_rb).norm() < 1e-3;

    if equal_pinch {
        // Equal/tangent-touching cylinders (T1.4): 2 pinch vertices V_a, V_b + 4 smooth saddle arcs
        let va = *next_vid;
        *next_vid += 1;
        let vb = *next_vid;
        *next_vid += 1;
        out.vertices.insert(
            va,
            TopoVertex {
                id: va,
                point: p_la,
                tolerance: 1e-6,
            },
        );
        out.vertices.insert(
            vb,
            TopoVertex {
                id: vb,
                point: p_lb,
                tolerance: 1e-6,
            },
        );

        let n_arc = 17usize;
        let mut pts_l1 = Vec::with_capacity(n_arc);
        let mut pts_r1 = Vec::with_capacity(n_arc);
        let mut pts_l2 = Vec::with_capacity(n_arc);
        let mut pts_r2 = Vec::with_capacity(n_arc);
        for i in 0..n_arc {
            let ph1 = std::f64::consts::PI * (i as f64 / (n_arc - 1) as f64);
            let (pl, pr) = eval_saddle(ph1)?;
            pts_l1.push(pl);
            pts_r1.push(pr);
            let ph2 = std::f64::consts::PI + std::f64::consts::PI * (i as f64 / (n_arc - 1) as f64);
            let (pl2, pr2) = eval_saddle(ph2)?;
            pts_l2.push(pl2);
            pts_r2.push(pr2);
        }
        pts_l1[0] = p_la;
        pts_l1[n_arc - 1] = p_lb;
        pts_r1[0] = p_la;
        pts_r1[n_arc - 1] = p_lb;
        pts_l2[0] = p_lb;
        pts_l2[n_arc - 1] = p_la;
        pts_r2[0] = p_lb;
        pts_r2[n_arc - 1] = p_la;

        let e_l1 = *next_eid;
        *next_eid += 1;
        let e_l2 = *next_eid;
        *next_eid += 1;
        let e_r1 = *next_eid;
        *next_eid += 1;
        let e_r2 = *next_eid;
        *next_eid += 1;
        for (eid, sv, ev, pts) in [
            (e_l1, va, vb, &pts_l1),
            (e_l2, vb, va, &pts_l2),
            (e_r1, va, vb, &pts_r1),
            (e_r2, vb, va, &pts_r2),
        ] {
            out.edges.insert(
                eid,
                TopoEdge {
                    id: eid,
                    start_vertex_id: sv,
                    end_vertex_id: ev,
                    curve_3d: fit_bspline_edge_curve(pts, false)?,
                    t_start: 0.0,
                    t_end: 1.0,
                    same_sense: true,
                    tolerance: 1e-6,
                    provenance_feature: feature_tag.to_string(),
                },
            );
        }

        // Connect outer aperture vertices (v_lo / v_hi) along cylinder rulings to saddle seams
        let e_seam_l = *next_eid;
        *next_eid += 1;
        let (v_saddle_l, v_saddle_r) = if (cyl2.ref_direction_x - u2).norm() < 1e-5 {
            (va, va)
        } else {
            (vb, vb)
        };
        let len_l = (out.vertices[&v_saddle_l].point - out.vertices[&v_lo].point).norm();
        out.edges.insert(
            e_seam_l,
            TopoEdge {
                id: e_seam_l,
                start_vertex_id: v_lo,
                end_vertex_id: v_saddle_l,
                curve_3d: ExactCurve3D::Line {
                    origin: out.vertices[&v_lo].point,
                    dir: d2,
                },
                t_start: 0.0,
                t_end: len_l,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        let e_seam_r = *next_eid;
        *next_eid += 1;
        let len_r = (out.vertices[&v_hi].point - out.vertices[&v_saddle_r].point).norm();
        out.edges.insert(
            e_seam_r,
            TopoEdge {
                id: e_seam_r,
                start_vertex_id: v_saddle_r,
                end_vertex_id: v_hi,
                curve_3d: ExactCurve3D::Line {
                    origin: out.vertices[&v_saddle_r].point,
                    dir: d2,
                },
                t_start: 0.0,
                t_end: len_r,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        // Insert 2 exact inner saddle loops onto existing bore cyl1
        let lid_c1_l = *next_lid;
        *next_lid += 1;
        let lid_c1_r = *next_lid;
        *next_lid += 1;
        if let Some(fc1) = out.faces.get_mut(&fid_c1) {
            fc1.bounds.push(TopoLoop {
                id: lid_c1_l,
                is_outer_bound: false,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: e_l1,
                        orientation: true,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: e_l2,
                        orientation: true,
                        pcurve_uv: None,
                    },
                ],
                orientation: true,
            });
            fc1.bounds.push(TopoLoop {
                id: lid_c1_r,
                is_outer_bound: false,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: e_r2,
                        orientation: false,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: e_r1,
                        orientation: false,
                        pcurve_uv: None,
                    },
                ],
                orientation: true,
            });
        }

        // Add trimmed Left & Right X-bore Cylindrical Sleeve Faces
        let v_lo_z = (out.edges[&e_seam_l].curve_3d.evaluate_d1(0.0).0 - cyl2.location).dot(&d2);
        let v_r0_z = (out.edges[&e_seam_r].curve_3d.evaluate_d1(0.0).0 - cyl2.location).dot(&d2);
        let fid_l = *next_fid;
        *next_fid += 1;
        let lid_l = *next_lid;
        *next_lid += 1;
        out.faces.insert(
            fid_l,
            TopoAdvancedFace {
                id: fid_l,
                surface: ExactSurface3D::Cylindrical {
                    placement: cyl2,
                    radius: r2,
                },
                same_sense: false,
                bounds: vec![TopoLoop {
                    id: lid_l,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: eid_lo,
                            orientation: true,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_l,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(std::f64::consts::TAU, v_lo_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_l2,
                            orientation: false,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_l1,
                            orientation: false,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_l,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, v_lo_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.90, 0.35, 0.30]),
            },
        );
        out.outer_shell.face_ids.push(fid_l);

        let fid_r = *next_fid;
        *next_fid += 1;
        let lid_r = *next_lid;
        *next_lid += 1;
        out.faces.insert(
            fid_r,
            TopoAdvancedFace {
                id: fid_r,
                surface: ExactSurface3D::Cylindrical {
                    placement: cyl2,
                    radius: r2,
                },
                same_sense: false,
                bounds: vec![TopoLoop {
                    id: lid_r,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: e_r1,
                            orientation: true,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_r2,
                            orientation: true,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_r,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(std::f64::consts::TAU, v_r0_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: eid_hi,
                            orientation: false,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_r,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, v_r0_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.90, 0.35, 0.30]),
            },
        );
        out.outer_shell.face_ids.push(fid_r);
    } else {
        // Strictly smaller cross-bore (r2 < r1): two disjoint closed B-spline saddle loops
        let vl0 = *next_vid;
        *next_vid += 1;
        let vr0 = *next_vid;
        *next_vid += 1;
        out.vertices.insert(
            vl0,
            TopoVertex {
                id: vl0,
                point: p_l0,
                tolerance: 1e-6,
            },
        );
        out.vertices.insert(
            vr0,
            TopoVertex {
                id: vr0,
                point: p_r0,
                tolerance: 1e-6,
            },
        );

        let n_loop = 37usize;
        let mut pts_l = Vec::with_capacity(n_loop);
        let mut pts_r = Vec::with_capacity(n_loop);
        for i in 0..n_loop {
            let ph = phi_0 + std::f64::consts::TAU * (i as f64 / (n_loop - 1) as f64);
            let (pl, pr) = eval_saddle(ph)?;
            pts_l.push(pl);
            pts_r.push(pr);
        }
        pts_l[0] = p_l0;
        pts_l[n_loop - 1] = p_l0;
        pts_r[0] = p_r0;
        pts_r[n_loop - 1] = p_r0;

        let es_l = *next_eid;
        *next_eid += 1;
        let es_r = *next_eid;
        *next_eid += 1;
        out.edges.insert(
            es_l,
            TopoEdge {
                id: es_l,
                start_vertex_id: vl0,
                end_vertex_id: vl0,
                curve_3d: fit_bspline_edge_curve(&pts_l, false)?,
                t_start: 0.0,
                t_end: 1.0,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: feature_tag.to_string(),
            },
        );
        out.edges.insert(
            es_r,
            TopoEdge {
                id: es_r,
                start_vertex_id: vr0,
                end_vertex_id: vr0,
                curve_3d: fit_bspline_edge_curve(&pts_r, false)?,
                t_start: 0.0,
                t_end: 1.0,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: feature_tag.to_string(),
            },
        );

        let e_seam_l = *next_eid;
        *next_eid += 1;
        out.edges.insert(
            e_seam_l,
            TopoEdge {
                id: e_seam_l,
                start_vertex_id: v_lo,
                end_vertex_id: vl0,
                curve_3d: ExactCurve3D::Line {
                    origin: out.vertices[&v_lo].point,
                    dir: d2,
                },
                t_start: 0.0,
                t_end: (p_l0 - out.vertices[&v_lo].point).norm(),
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        let e_seam_r = *next_eid;
        *next_eid += 1;
        out.edges.insert(
            e_seam_r,
            TopoEdge {
                id: e_seam_r,
                start_vertex_id: vr0,
                end_vertex_id: v_hi,
                curve_3d: ExactCurve3D::Line { origin: p_r0, dir: d2 },
                t_start: 0.0,
                t_end: (out.vertices[&v_hi].point - p_r0).norm(),
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        let lid_c1_l = *next_lid;
        *next_lid += 1;
        let lid_c1_r = *next_lid;
        *next_lid += 1;
        // Rotate fc1's cylindrical seam away from d2 onto u2 = d1 x d2 so saddle inner loops never cross the periodic u=0 seam!
        let mut fc1_outer_eids: Vec<u32> = Vec::new();
        if let Some(fc1) = out.faces.get_mut(&fid_c1) {
            if let ExactSurface3D::Cylindrical { ref mut placement, .. } = fc1.surface {
                placement.ref_direction_x = u2;
            }
            if let Some(outer) = fc1.bounds.first() {
                fc1_outer_eids = outer.coedges.iter().map(|c| c.edge_id).collect();
            }
            fc1.bounds.push(TopoLoop {
                id: lid_c1_l,
                is_outer_bound: false,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: es_l,
                    orientation: true,
                    pcurve_uv: None,
                }],
                orientation: true,
            });
            fc1.bounds.push(TopoLoop {
                id: lid_c1_r,
                is_outer_bound: false,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: es_r,
                    orientation: false,
                    pcurve_uv: None,
                }],
                orientation: true,
            });
        }
        for oeid in fc1_outer_eids {
            if let Some(edge) = out.edges.get_mut(&oeid) {
                match &mut edge.curve_3d {
                    ExactCurve3D::Circle { placement, .. } => {
                        placement.ref_direction_x = u2;
                        let v_new = placement.location + u2 * r1;
                        let sv = edge.start_vertex_id;
                        if let Some(v) = out.vertices.get_mut(&sv) {
                            v.point = v_new;
                        }
                    }
                    ExactCurve3D::Line { origin, dir } => {
                        let z_off = (*origin - c1.location).dot(&d1);
                        let orig_new = c1.location + d1 * z_off + u2 * r1;
                        *origin = orig_new;
                        let sv = edge.start_vertex_id;
                        if let Some(v) = out.vertices.get_mut(&sv) {
                            v.point = orig_new;
                        }
                        let ev = edge.end_vertex_id;
                        if let Some(v) = out.vertices.get_mut(&ev) {
                            v.point = orig_new + *dir * (edge.t_end - edge.t_start);
                        }
                    }
                    _ => {}
                }
            }
        }

        let fid_l = *next_fid;
        *next_fid += 1;
        let lid_l = *next_lid;
        *next_lid += 1;
        let v_lo_z = (out.edges[&e_seam_l].curve_3d.evaluate_d1(0.0).0 - cyl2.location).dot(&d2);
        let v_r0_z = (out.edges[&e_seam_r].curve_3d.evaluate_d1(0.0).0 - cyl2.location).dot(&d2);
        out.faces.insert(
            fid_l,
            TopoAdvancedFace {
                id: fid_l,
                surface: ExactSurface3D::Cylindrical {
                    placement: cyl2,
                    radius: r2,
                },
                same_sense: false,
                bounds: vec![TopoLoop {
                    id: lid_l,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: eid_lo,
                            orientation: true,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_l,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(std::f64::consts::TAU, v_lo_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: es_l,
                            orientation: false,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_l,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, v_lo_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.90, 0.35, 0.30]),
            },
        );
        out.outer_shell.face_ids.push(fid_l);

        let fid_r = *next_fid;
        *next_fid += 1;
        let lid_r = *next_lid;
        *next_lid += 1;
        out.faces.insert(
            fid_r,
            TopoAdvancedFace {
                id: fid_r,
                surface: ExactSurface3D::Cylindrical {
                    placement: cyl2,
                    radius: r2,
                },
                same_sense: false,
                bounds: vec![TopoLoop {
                    id: lid_r,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: es_r,
                            orientation: true,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_r,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(std::f64::consts::TAU, v_r0_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: eid_hi,
                            orientation: false,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_seam_r,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(0.0, v_r0_z),
                                dir: Vector2::new(0.0, 1.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.90, 0.35, 0.30]),
            },
        );
        out.outer_shell.face_ids.push(fid_r);
    }

    out.populate_missing_pcurves();
    Some(())
}

fn sample_loop_uv_on_face(face: &TopoAdvancedFace, lp: &TopoLoop, edges: &BTreeMap<u32, TopoEdge>) -> Vec<Point2<f64>> {
    let mut ring = Vec::new();
    for ce in &lp.coedges {
        let Some(edge) = edges.get(&ce.edge_id) else {
            continue;
        };
        let n_seg = match edge.curve_3d {
            ExactCurve3D::Line { .. } => 1usize,
            _ => 32usize,
        };
        for s in 0..n_seg {
            let frac = s as f64 / n_seg as f64;
            let t = if ce.orientation {
                edge.t_start + frac * (edge.t_end - edge.t_start)
            } else {
                edge.t_end - frac * (edge.t_end - edge.t_start)
            };
            let (p3, _) = edge.curve_3d.evaluate_d1(t);
            ring.push(project_point_to_uv(&face.surface, p3));
        }
    }
    ring
}

fn hole_free_of_existing_inner_loops(
    face: &TopoAdvancedFace,
    edges: &BTreeMap<u32, TopoEdge>,
    rim_uvs: &[Point2<f64>],
    center_uv: Point2<f64>,
) -> bool {
    for b in &face.bounds {
        if b.is_outer_bound {
            continue;
        }
        let inner = sample_loop_uv_on_face(face, b, edges);
        if inner.len() < 3 {
            continue;
        }
        if point_in_poly_2d(center_uv, &inner) {
            return false;
        }
        for &rim in rim_uvs {
            if point_in_poly_2d(rim, &inner) {
                return false;
            }
        }
        for &iv in &inner {
            if point_in_poly_2d(iv, rim_uvs) {
                return false;
            }
        }
    }
    true
}

fn point_and_ellipse_inside_plane_outer_loop(
    face: &TopoAdvancedFace,
    edges: &BTreeMap<u32, TopoEdge>,
    center: Point3<f64>,
    maj_dir: Vector3<f64>,
    min_dir: Vector3<f64>,
    semi_a: f64,
    semi_b: f64,
) -> bool {
    let Some(outer) = face.bounds.iter().find(|b| b.is_outer_bound) else {
        return false;
    };
    let ring = sample_loop_uv_on_face(face, outer, edges);
    if ring.len() < 3 {
        return false;
    }
    let center_uv = project_point_to_uv(&face.surface, center);
    if !point_in_poly_2d(center_uv, &ring) {
        return false;
    }
    let mut rim_uvs = Vec::with_capacity(8);
    for k in 0..8 {
        let ang = std::f64::consts::TAU * (k as f64 / 8.0);
        let p3 = center + maj_dir * (semi_a * ang.cos()) + min_dir * (semi_b * ang.sin());
        let uv = project_point_to_uv(&face.surface, p3);
        if !point_in_poly_2d(uv, &ring) {
            return false;
        }
        rim_uvs.push(uv);
    }
    hole_free_of_existing_inner_loops(face, edges, &rim_uvs, center_uv)
}

fn point_and_disk_inside_plane_outer_loop(
    face: &TopoAdvancedFace,
    edges: &BTreeMap<u32, TopoEdge>,
    uv_center: Point2<f64>,
    radius: f64,
) -> bool {
    let Some(outer) = face.bounds.iter().find(|b| b.is_outer_bound) else {
        return false;
    };
    let ring = sample_loop_uv_on_face(face, outer, edges);
    if ring.len() < 3 {
        return false;
    }
    // Check center is strictly inside outer loop AND all 8 compass points on disk rim are inside outer loop
    if !point_in_poly_2d(uv_center, &ring) {
        return false;
    }
    let mut rim_uvs = Vec::with_capacity(8);
    for k in 0..8 {
        let ang = std::f64::consts::TAU * (k as f64 / 8.0);
        let rim = Point2::new(uv_center.x + radius * ang.cos(), uv_center.y + radius * ang.sin());
        if !point_in_poly_2d(rim, &ring) {
            return false;
        }
        rim_uvs.push(rim);
    }
    hole_free_of_existing_inner_loops(face, edges, &rim_uvs, uv_center)
}

/// Reconstruct a clean, coplanar-merged closed manifold `ExactManifoldSolidBRep` from a watertight `BRepSolid`.
/// Adjacent coplanar triangles are merged into exact polygonal `PLANE` faces with outer & inner `LINE` loops,
/// verified against strict 2-manifold (`fwd == rev == 1`) & Euler-Poincare invariants.
pub fn coalesce_solid_to_exact_brep(solid: &BRepSolid, name: &str) -> Option<ExactManifoldSolidBRep> {
    coalesce_solid_to_exact_brep_result(solid, name).ok()
}

pub fn coalesce_solid_to_exact_brep_result(solid: &BRepSolid, name: &str) -> Result<ExactManifoldSolidBRep, String> {
    if !solid.is_watertight || solid.faces.is_empty() || solid.vertices.is_empty() {
        return Err("solid not watertight or empty".into());
    }

    struct TriRec {
        area_sq: f64,
        verts: [usize; 3],
        normal: Vector3<f64>,
        plane_d: f64,
        p0: Vector3<f64>,
        p1: Vector3<f64>,
        provenance: String,
    }

    let mut tri_recs: Vec<TriRec> = Vec::new();
    for f in &solid.faces {
        for &[a, b, c] in &f.triangles {
            if a == b || b == c || c == a {
                continue;
            }
            let p0 = Vector3::from(solid.vertices[a]);
            let p1 = Vector3::from(solid.vertices[b]);
            let p2 = Vector3::from(solid.vertices[c]);
            let cross = (p1 - p0).cross(&(p2 - p0));
            let area_sq = cross.norm_squared();
            if area_sq < 1e-14 {
                continue;
            }
            let n = cross.normalize();
            let d = n.dot(&p0);
            tri_recs.push(TriRec {
                area_sq,
                verts: [a, b, c],
                normal: n,
                plane_d: d,
                p0,
                p1,
                provenance: f.provenance_feature.clone(),
            });
        }
    }
    // Process largest triangles first so dominant geometric plane equations are never skewed by tiny slivers
    tri_recs.sort_by(|x, y| y.area_sq.partial_cmp(&x.area_sq).unwrap_or(std::cmp::Ordering::Equal));

    struct PlaneCluster {
        normal: Vector3<f64>,
        plane_d: f64,
        origin: Point3<f64>,
        x_dir: Vector3<f64>,
        provenance: String,
        tris: Vec<[usize; 3]>,
    }

    let mut clusters: Vec<PlaneCluster> = Vec::new();
    let mut bucket_map: HashMap<(i64, i64, i64, i64), Vec<usize>> = HashMap::new();

    for tr in tri_recs {
        let [a, b, c] = tr.verts;
        let n = tr.normal;
        let d = tr.plane_d;
        let qn = |v: f64| -> i64 {
            let r = (v * 500.0).round() as i64;
            if r == 0 {
                0
            } else {
                r
            }
        };
        let qd = ((d * 50.0).round() as i64).clamp(i64::MIN + 2, i64::MAX - 2);
        let kx = qn(n.x);
        let ky = qn(n.y);
        let kz = qn(n.z);

        let mut found_cid: Option<usize> = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dd in -1..=1 {
                        if let Some(cands) = bucket_map.get(&(kx + dx, ky + dy, kz + dz, qd + dd)) {
                            for &cid in cands {
                                let cl = &clusters[cid];
                                if cl.normal.dot(&n) > 1.0 - 1e-8 && (cl.plane_d - d).abs() < 1e-4 {
                                    // Verify all 3 vertices lie strictly on cluster's exact plane within 1e-4 mm
                                    let on_plane = tr.verts.iter().all(|&vi| {
                                        let pt = Point3::from(solid.vertices[vi]);
                                        (pt - cl.origin).dot(&cl.normal).abs() < 1e-4
                                    });
                                    if on_plane {
                                        found_cid = Some(cid);
                                        break 'search;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(cid) = found_cid {
            clusters[cid].tris.push([a, b, c]);
        } else {
            let cid = clusters.len();
            let x_dir = (tr.p1 - tr.p0).try_normalize(1e-9).unwrap_or_else(|| {
                let hint = if n.x.abs() < 0.8 { Vector3::x() } else { Vector3::y() };
                (hint - n * hint.dot(&n)).normalize()
            });
            clusters.push(PlaneCluster {
                normal: n,
                plane_d: d,
                origin: Point3::from(tr.p0),
                x_dir,
                provenance: tr.provenance,
                tris: vec![[a, b, c]],
            });
            bucket_map.entry((kx, ky, kz, qd)).or_default().push(cid);
        }
    }

    if clusters.is_empty() {
        return Err("no plane clusters".into());
    }

    let mut vert_id_map: HashMap<usize, u32> = HashMap::new();
    let mut vertices: BTreeMap<u32, TopoVertex> = BTreeMap::new();
    let mut next_vid = 1u32;

    let mut edge_map: HashMap<(usize, usize), u32> = HashMap::new();
    let mut edges: BTreeMap<u32, TopoEdge> = BTreeMap::new();
    let mut next_eid = 1u32;

    let mut faces: BTreeMap<u32, TopoAdvancedFace> = BTreeMap::new();
    let mut face_ids: Vec<u32> = Vec::new();
    let mut next_fid = 1u32;
    let mut next_lid = 1u32;

    // First pass per cluster: extract boundary half-edges and collect all boundary vertices
    let mut cluster_boundaries: Vec<(usize, Vec<(usize, usize)>)> = Vec::with_capacity(clusters.len());
    let mut all_boundary_verts: Vec<usize> = Vec::new();
    let mut seen_bverts: std::collections::HashSet<usize> = std::collections::HashSet::new();

    for (cid, cl) in clusters.iter().enumerate() {
        let mut dir_counts: HashMap<(usize, usize), usize> = HashMap::with_capacity(cl.tris.len() * 3);
        for &[a, b, c] in &cl.tris {
            *dir_counts.entry((a, b)).or_insert(0) += 1;
            *dir_counts.entry((b, c)).or_insert(0) += 1;
            *dir_counts.entry((c, a)).or_insert(0) += 1;
        }

        let mut boundary_edges: Vec<(usize, usize)> = Vec::new();
        // Deterministic traversal: `dir_counts` is a `HashMap`, and its iteration order is
        // randomised per instance. This loop decides the order of the wire's half-edges, which in
        // turn decides the cycle start vertex, the vertex/edge/loop numbering and (through the BSP
        // fallback's index-based splitter choice) the final triangulation. Sorting the keys by mesh
        // vertex index makes the emitted B-Rep a pure function of the mesh, not of the hash seed.
        let mut dir_keys: Vec<(usize, usize)> = dir_counts.keys().copied().collect();
        dir_keys.sort_unstable();
        for (a, b) in dir_keys {
            let cab = dir_counts[&(a, b)];
            let cba = dir_counts.get(&(b, a)).copied().unwrap_or(0);
            if cab > cba {
                if cab - cba != 1 {
                    return Err(format!(
                        "non-manifold cluster boundary ({}->{}) diff={}",
                        a,
                        b,
                        cab - cba
                    ));
                }
                boundary_edges.push((a, b));
                if seen_bverts.insert(a) {
                    all_boundary_verts.push(a);
                }
                if seen_bverts.insert(b) {
                    all_boundary_verts.push(b);
                }
            }
        }
        if !boundary_edges.is_empty() {
            cluster_boundaries.push((cid, boundary_edges));
        }
    }

    // Build spatial grid of boundary vertices to heal any leftover T-junctions along boundary edges in O(1)
    let v_cell = 5.0_f64;
    let inv_v_cell = 1.0 / v_cell;
    let mut bv_grid: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::with_capacity(all_boundary_verts.len());
    for &vi in &all_boundary_verts {
        let p = solid.vertices[vi];
        bv_grid
            .entry((
                (p[0] * inv_v_cell).floor() as i64,
                (p[1] * inv_v_cell).floor() as i64,
                (p[2] * inv_v_cell).floor() as i64,
            ))
            .or_default()
            .push(vi);
    }

    for (cid, raw_edges) in cluster_boundaries {
        let cl = &clusters[cid];
        let mut boundary_edges: Vec<(usize, usize)> = Vec::with_capacity(raw_edges.len());
        for (a, b) in raw_edges {
            let pa = Vector3::from(solid.vertices[a]);
            let pb = Vector3::from(solid.vertices[b]);
            let ab = pb - pa;
            let len_sq = ab.norm_squared();
            if len_sq < 1e-12 {
                continue;
            }
            let min_x = pa.x.min(pb.x) - 1e-3;
            let max_x = pa.x.max(pb.x) + 1e-3;
            let min_y = pa.y.min(pb.y) - 1e-3;
            let max_y = pa.y.max(pb.y) + 1e-3;
            let min_z = pa.z.min(pb.z) - 1e-3;
            let max_z = pa.z.max(pb.z) + 1e-3;
            let cx0 = (min_x * inv_v_cell).floor() as i64;
            let cx1 = (max_x * inv_v_cell).floor() as i64;
            let cy0 = (min_y * inv_v_cell).floor() as i64;
            let cy1 = (max_y * inv_v_cell).floor() as i64;
            let cz0 = (min_z * inv_v_cell).floor() as i64;
            let cz1 = (max_z * inv_v_cell).floor() as i64;
            let mut mids: Vec<(f64, usize)> = Vec::new();
            let n_cells = ((cx1 - cx0 + 1) * (cy1 - cy0 + 1) * (cz1 - cz0 + 1)) as usize;
            let mut check_v = |c: usize| {
                if c == a || c == b {
                    return;
                }
                let vc = solid.vertices[c];
                if vc[0] < min_x || vc[0] > max_x || vc[1] < min_y || vc[1] > max_y || vc[2] < min_z || vc[2] > max_z {
                    return;
                }
                let pc = Vector3::from(vc);
                let t = (pc - pa).dot(&ab) / len_sq;
                if t > 1e-5 && t < 1.0 - 1e-5 && (pc - (pa + ab * t)).norm() < 1e-4 {
                    mids.push((t, c));
                }
            };
            if n_cells <= 256 {
                for cx in cx0..=cx1 {
                    for cy in cy0..=cy1 {
                        for cz in cz0..=cz1 {
                            if let Some(bucket) = bv_grid.get(&(cx, cy, cz)) {
                                for &c in bucket {
                                    check_v(c);
                                }
                            }
                        }
                    }
                }
            } else {
                for &c in &all_boundary_verts {
                    check_v(c);
                }
            }
            if mids.is_empty() {
                boundary_edges.push((a, b));
            } else {
                mids.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
                let mut prev_v = a;
                for (_, mv) in mids {
                    if mv != prev_v {
                        boundary_edges.push((prev_v, mv));
                        prev_v = mv;
                    }
                }
                if prev_v != b {
                    boundary_edges.push((prev_v, b));
                }
            }
        }

        let placement = Axis2Placement3D::new(cl.origin, cl.normal, cl.x_dir);
        let ax_x = placement.ref_direction_x;
        let ax_y = placement.axis_y();
        let proj2 = |vi: usize| -> Point2<f64> {
            let d = Point3::from(solid.vertices[vi]) - placement.location;
            Point2::new(d.dot(&ax_x), d.dot(&ax_y))
        };

        let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
        for (a, b) in &boundary_edges {
            adj.entry(*a).or_default().push(*b);
        }

        // Chain directed boundary edges into closed polygon cycles
        let mut cycles: Vec<Vec<usize>> = Vec::new();
        let mut edge_pool: HashMap<(usize, usize), usize> = HashMap::new();
        for &(a, b) in &boundary_edges {
            *edge_pool.entry((a, b)).or_insert(0) += 1;
        }

        for &(start_a, start_b) in &boundary_edges {
            if edge_pool.get(&(start_a, start_b)).copied().unwrap_or(0) == 0 {
                continue;
            }
            *edge_pool.get_mut(&(start_a, start_b)).unwrap() -= 1;
            let mut cyc = vec![start_a];
            let mut cyc_seen: std::collections::HashSet<usize> = [start_a].into_iter().collect();
            let mut prev = start_a;
            let mut cur = start_b;
            let mut guard = 0usize;
            while cur != start_a {
                guard += 1;
                if guard > boundary_edges.len() + 2 {
                    return Err("cycle guard exceeded".into());
                }
                if !cyc_seen.insert(cur) {
                    return Err(format!("pinch vertex {} inside single wire loop", cur));
                }
                cyc.push(cur);
                let Some(nexts) = adj.get(&cur) else {
                    return Err(format!("no outgoing edge from v{}", cur));
                };
                let mut avail: Vec<usize> = nexts
                    .iter()
                    .copied()
                    .filter(|&nx| edge_pool.get(&(cur, nx)).copied().unwrap_or(0) > 0)
                    .collect();
                if avail.is_empty() {
                    return Err(format!("dead end at v{}", cur));
                }
                let chosen = if avail.len() == 1 {
                    avail[0]
                } else {
                    // Pick sharpest interior turn to split coplanar corner-touching faces cleanly
                    let p_prev = proj2(prev);
                    let p_cur = proj2(cur);
                    let back_v = (p_prev - p_cur).normalize();
                    avail.sort_by(|&n1, &n2| {
                        let ang = |nx: usize| -> f64 {
                            let d_out = (proj2(nx) - p_cur).normalize();
                            let det = back_v.x * d_out.y - back_v.y * d_out.x;
                            let dot = back_v.dot(&d_out);
                            let mut a = det.atan2(dot);
                            if a <= 0.0 {
                                a += std::f64::consts::TAU;
                            }
                            a
                        };
                        // Total order: on an exact angle tie fall back to the mesh vertex index so
                        // the choice cannot depend on how `avail` happened to be ordered.
                        ang(n1)
                            .partial_cmp(&ang(n2))
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| n1.cmp(&n2))
                    });
                    avail[0]
                };
                *edge_pool.get_mut(&(cur, chosen)).unwrap() -= 1;
                prev = cur;
                cur = chosen;
            }
            if cyc.len() >= 3 {
                cycles.push(cyc);
            }
        }

        if cycles.is_empty() {
            continue;
        }

        struct CycleInfo {
            abs_area: f64,
            is_outer: bool,
            verts: Vec<usize>,
            ring2: Vec<Point2<f64>>,
        }
        let mut outer_list: Vec<CycleInfo> = Vec::new();
        let mut inner_list: Vec<CycleInfo> = Vec::new();

        for cyc in cycles {
            let ring2: Vec<Point2<f64>> = cyc.iter().map(|&vi| proj2(vi)).collect();
            let mut s_area = 0.0;
            for i in 0..ring2.len() {
                let j = (i + 1) % ring2.len();
                s_area += ring2[i].x * ring2[j].y - ring2[j].x * ring2[i].y;
            }
            s_area *= 0.5;
            if s_area.abs() < 1e-9 {
                continue;
            }
            let info = CycleInfo {
                abs_area: s_area.abs(),
                is_outer: s_area > 0.0,
                verts: cyc,
                ring2,
            };
            if info.is_outer {
                outer_list.push(info);
            } else {
                inner_list.push(info);
            }
        }

        if outer_list.is_empty() {
            return Err("empty outer_list in plane cluster".into());
        }
        // Deterministic face order: largest outer loop first, ties broken by the canonical loop
        // start vertex. A stable sort would already preserve cycle order, but the tie-break makes
        // the intent explicit and keeps the order total if the cycle order ever changes.
        outer_list.sort_by(|a, b| {
            a.abs_area
                .partial_cmp(&b.abs_area)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.verts.first().cmp(&b.verts.first()))
        });

        let mut face_loop_groups: Vec<Vec<CycleInfo>> = outer_list.into_iter().map(|o| vec![o]).collect();
        for hole in inner_list {
            let test_pt = hole.ring2[0];
            let mut assigned = false;
            if face_loop_groups.len() == 1 {
                face_loop_groups[0].push(hole);
                assigned = true;
            } else {
                for grp in &mut face_loop_groups {
                    if point_in_poly_2d(test_pt, &grp[0].ring2) {
                        grp.push(hole);
                        assigned = true;
                        break;
                    }
                }
            }
            if !assigned {
                return Err("unassigned inner hole loop".into());
            }
        }

        let mut get_vid = |vi: usize| -> u32 {
            *vert_id_map.entry(vi).or_insert_with(|| {
                let id = next_vid;
                next_vid += 1;
                vertices.insert(
                    id,
                    TopoVertex {
                        id,
                        point: Point3::from(solid.vertices[vi]),
                        tolerance: 1e-6,
                    },
                );
                id
            })
        };

        for grp in face_loop_groups {
            // Reject faces where outer/inner loops share any vertex (non-manifold wire touch in CATIA)
            let mut face_vset: std::collections::HashSet<usize> = std::collections::HashSet::new();
            for cyc in &grp {
                for &vi in &cyc.verts {
                    if !face_vset.insert(vi) {
                        return Err(format!("shared vertex {} across loops of single face", vi));
                    }
                }
            }
            let mut bounds = Vec::with_capacity(grp.len());
            for cyc in grp {
                let n = cyc.verts.len();
                let mut coedges = Vec::with_capacity(n);
                for i in 0..n {
                    let u = cyc.verts[i];
                    let v = cyc.verts[(i + 1) % n];
                    let (lo, hi, ori) = if u < v { (u, v, true) } else { (v, u, false) };
                    let eid = if let Some(&existing_id) = edge_map.get(&(lo, hi)) {
                        existing_id
                    } else {
                        let id = next_eid;
                        next_eid += 1;
                        let pu = Point3::from(solid.vertices[lo]);
                        let pv = Point3::from(solid.vertices[hi]);
                        let dvec = pv - pu;
                        let len = dvec.norm();
                        if len < 1e-4 {
                            // CATIA vertex confusion guard (< 0.0001 mm)
                            return Err(format!("micro-edge {}->{} length {}mm", lo, hi, len));
                        }
                        let v_lo = get_vid(lo);
                        let v_hi = get_vid(hi);
                        edges.insert(
                            id,
                            TopoEdge {
                                id,
                                start_vertex_id: v_lo,
                                end_vertex_id: v_hi,
                                curve_3d: ExactCurve3D::Line {
                                    origin: pu,
                                    dir: dvec / len,
                                },
                                t_start: 0.0,
                                t_end: len,
                                same_sense: true,
                                tolerance: 1e-6,
                                provenance_feature: cl.provenance.clone(),
                            },
                        );
                        edge_map.insert((lo, hi), id);
                        id
                    };
                    coedges.push(TopoOrientedCoEdge {
                        edge_id: eid,
                        orientation: ori,
                        pcurve_uv: None,
                    });
                }
                let lid = next_lid;
                next_lid += 1;
                bounds.push(TopoLoop {
                    id: lid,
                    is_outer_bound: cyc.is_outer,
                    coedges,
                    orientation: true,
                });
            }

            let fid = next_fid;
            next_fid += 1;
            faces.insert(
                fid,
                TopoAdvancedFace {
                    id: fid,
                    surface: ExactSurface3D::Plane { placement },
                    same_sense: true,
                    bounds,
                    provenance_feature: cl.provenance.clone(),
                    rgb_color: None,
                },
            );
            face_ids.push(fid);
        }
    }

    let mut exact = ExactManifoldSolidBRep {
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
    };

    exact.populate_missing_pcurves();
    exact.validate_closed_manifold()?;
    Ok(exact)
}

fn point_in_poly_2d(pt: Point2<f64>, poly: &[Point2<f64>]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        if ((pi.y > pt.y) != (pj.y > pt.y)) && (pt.x < (pj.x - pi.x) * (pt.y - pi.y) / (pj.y - pi.y + 1e-18) + pi.x) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Build an exact `ExactManifoldSolidBRep` from an extruded 2D polygon (`ExactCurve3D::Line` + `ExactSurface3D::Plane`).
///
/// Local right-handed basis convention:
/// - `z = normalize(plane_normal)` (extrusion direction `+distance`)
/// - `hint = (1,0,0)` if `|z.x| < 0.9` else `(0,1,0)`, `x = normalize(hint - z * dot(hint, z))`
/// - `y = normalize(z × x)` (e.g. for `plane_normal = [0,1,0]`, `x = +X` and `y = -Z`)
pub fn extrude_polygon_exact(
    pts_2d: &[[f64; 2]],
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
    distance: f64,
    draft_deg: f64,
    feature_tag: &str,
) -> Result<ExactManifoldSolidBRep, String> {
    if pts_2d.len() < 3 {
        return Err("Extrude requires >= 3 polygon points".into());
    }
    let z = Vector3::from(plane_normal).normalize();
    let hint = if z.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
    let x = (hint - z * hint.dot(&z)).normalize();
    let y = z.cross(&x).normalize();
    let orig = Vector3::from(plane_origin);

    let mut signed_area = 0.0;
    for i in 0..pts_2d.len() {
        let j = (i + 1) % pts_2d.len();
        signed_area += pts_2d[i][0] * pts_2d[j][1] - pts_2d[j][0] * pts_2d[i][1];
    }
    let mut ordered = pts_2d.to_vec();
    if signed_area < 0.0 {
        ordered.reverse();
    }

    let n = ordered.len();
    let draft_offset = distance * draft_deg.to_radians().tan();
    let mut vertices = BTreeMap::new();
    for (i, p) in ordered.iter().enumerate() {
        let p_prev = ordered[(i + n - 1) % n];
        let p_next = ordered[(i + 1) % n];
        // A01: same face-normal inset as `extrude_polygon_brep`; the exact B-Rep copy and the
        // visual B-Rep copy must agree or the exact/STEP path stays at the old sqrt(2) angle.
        let inset = crate::exact_features::inset_polygon_vertex_by_face_normals(*p, p_prev, p_next, draft_offset);

        let b = Point3::from(orig + x * p[0] + y * p[1]);
        let t = Point3::from(orig + x * inset[0] + y * inset[1] + z * distance);
        vertices.insert(
            (i + 1) as u32,
            TopoVertex {
                id: (i + 1) as u32,
                point: b,
                tolerance: 1e-7,
            },
        );
        vertices.insert(
            (n + i + 1) as u32,
            TopoVertex {
                id: (n + i + 1) as u32,
                point: t,
                tolerance: 1e-7,
            },
        );
    }

    let mut edges = BTreeMap::new();
    // Bottom edges 1..=n, Top edges n+1..=2n, Vertical edges 2n+1..=3n
    let mut add_line_edge = |eid: u32, va: u32, vb: u32| {
        let p0 = vertices[&va].point;
        let p1 = vertices[&vb].point;
        let diff = p1 - p0;
        let len = diff.norm().max(1e-12);
        edges.insert(
            eid,
            TopoEdge {
                id: eid,
                start_vertex_id: va,
                end_vertex_id: vb,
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
    };

    for i in 0..n {
        let j = (i + 1) % n;
        add_line_edge((i + 1) as u32, (i + 1) as u32, (j + 1) as u32);
        add_line_edge((n + i + 1) as u32, (n + i + 1) as u32, (n + j + 1) as u32);
        add_line_edge((2 * n + i + 1) as u32, (i + 1) as u32, (n + i + 1) as u32);
    }

    let make_pc = |eid: u32, pl: &Axis2Placement3D| -> ParametricCurve2D {
        let edge = &edges[&eid];
        let (p0, d3) = edge.curve_3d.evaluate_d1(0.0);
        let rel = p0 - pl.location;
        ParametricCurve2D::Line2D {
            origin: Point2::new(rel.dot(&pl.ref_direction_x), rel.dot(&pl.axis_y())),
            dir: Vector2::new(d3.dot(&pl.ref_direction_x), d3.dot(&pl.axis_y())),
        }
    };

    let mut faces = BTreeMap::new();
    let mut face_ids = Vec::new();

    // Bottom face (fid 1)
    let bot_pl = Axis2Placement3D::new(Point3::from(orig), -z, x);
    let mut bot_coedges = Vec::with_capacity(n);
    for i in (0..n).rev() {
        let eid = (i + 1) as u32;
        bot_coedges.push(TopoOrientedCoEdge {
            edge_id: eid,
            orientation: false,
            pcurve_uv: Some(make_pc(eid, &bot_pl)),
        });
    }
    faces.insert(
        1,
        TopoAdvancedFace {
            id: 1,
            surface: ExactSurface3D::Plane { placement: bot_pl },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: 1,
                is_outer_bound: true,
                coedges: bot_coedges,
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: Some([0.74, 0.78, 0.84]),
        },
    );
    face_ids.push(1);

    // Top face (fid 2)
    let top_pl = Axis2Placement3D::new(Point3::from(orig + z * distance), z, x);
    let mut top_coedges = Vec::with_capacity(n);
    for i in 0..n {
        let eid = (n + i + 1) as u32;
        top_coedges.push(TopoOrientedCoEdge {
            edge_id: eid,
            orientation: true,
            pcurve_uv: Some(make_pc(eid, &top_pl)),
        });
    }
    faces.insert(
        2,
        TopoAdvancedFace {
            id: 2,
            surface: ExactSurface3D::Plane { placement: top_pl },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: 2,
                is_outer_bound: true,
                coedges: top_coedges,
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: Some([0.74, 0.78, 0.84]),
        },
    );
    face_ids.push(2);

    // Side faces 3..=n+2
    for i in 0..n {
        let fid = (3 + i) as u32;
        let e_bot = (i + 1) as u32;
        let e_right = (2 * n + ((i + 1) % n) + 1) as u32;
        let e_top = (n + i + 1) as u32;
        let e_left = (2 * n + i + 1) as u32;

        let p0 = vertices[&((i + 1) as u32)].point;
        let p1 = vertices[&(((i + 1) % n + 1) as u32)].point;
        let p3 = vertices[&((n + i + 1) as u32)].point;
        let u_dir = (p1 - p0).normalize();
        let side_n = u_dir.cross(&(p3 - p0)).normalize();
        let side_pl = Axis2Placement3D::new(p0, side_n, u_dir);

        faces.insert(
            fid,
            TopoAdvancedFace {
                id: fid,
                surface: ExactSurface3D::Plane { placement: side_pl },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: fid,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: e_bot,
                            orientation: true,
                            pcurve_uv: Some(make_pc(e_bot, &side_pl)),
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_right,
                            orientation: true,
                            pcurve_uv: Some(make_pc(e_right, &side_pl)),
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_top,
                            orientation: false,
                            pcurve_uv: Some(make_pc(e_top, &side_pl)),
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_left,
                            orientation: false,
                            pcurve_uv: Some(make_pc(e_left, &side_pl)),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: Some([0.74, 0.78, 0.84]),
            },
        );
        face_ids.push(fid);
    }

    Ok(ExactManifoldSolidBRep {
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
    })
}

// =============================================================================================
// T13c — exact-surface re-attribution coalescer
//
// The BSP boolean produces a *watertight tessellated* solid whose `BRepFace`s already carry the
// operand's analytical surface (`AnalyticalSurface::Cylinder` etc.), but whose boundary loops are
// polylines. `coalesce_solid_to_exact_brep` only understands all-planar solids, so every part with a
// cylinder/cone bore fell back to `FACETED_BREP`.
//
// This coalescer re-attributes each tessellated face to its *exact* analytical surface and rebuilds
// every trim loop from the exact surface-surface intersection curves of the two adjacent faces:
//   * Plane/Plane            -> exact Line
//   * Plane/Cylinder         -> exact Circle / Ellipse
//   * Plane/Sphere           -> exact Circle
//   * Plane/Cone             -> exact Ellipse (or documented BSpline for open conics)
//   * every other pair       -> 4D-traced BSpline with a *measured* residual (domain-aware seeding)
// Vertices are snapped onto the intersection of all incident surfaces (Gauss-Seidel projection), so
// the result is geometrically consistent, not a re-labelled tessellation. Every candidate result is
// gated on `validate_closed_manifold`, `validate_three_curve_consistency`, and an independent
// tessellation volume audit; anything that does not pass keeps the honest `None` fallback.
// =============================================================================================

/// Map an `AnalyticalSurface` (B-Rep face tag) onto its exact surface representation.
fn exact_surface_of_analytical(s: &AnalyticalSurface) -> Option<ExactSurface3D> {
    let hint = |z: Vector3<f64>| {
        if z.x.abs() < 0.9 {
            Vector3::x()
        } else {
            Vector3::y()
        }
    };
    let unit = |v: Vector3<f64>| v.try_normalize(1e-12);
    match s {
        AnalyticalSurface::Plane { origin, normal } => {
            let n = unit(Vector3::from(*normal))?;
            Some(ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(*origin), n, hint(n)),
            })
        }
        AnalyticalSurface::Cylinder { origin, axis, radius } => {
            let z = unit(Vector3::from(*axis))?;
            if *radius <= 0.0 {
                return None;
            }
            Some(ExactSurface3D::Cylindrical {
                placement: Axis2Placement3D::new(Point3::from(*origin), z, hint(z)),
                radius: *radius,
            })
        }
        AnalyticalSurface::Cone {
            origin,
            axis,
            radius,
            semi_angle_deg,
        } => {
            let z = unit(Vector3::from(*axis))?;
            let a = semi_angle_deg.to_radians();
            if a.abs() < 1e-6 || a.abs() > std::f64::consts::FRAC_PI_2 - 1e-6 {
                return None;
            }
            Some(ExactSurface3D::Conical {
                placement: Axis2Placement3D::new(Point3::from(*origin), z, hint(z)),
                radius: *radius,
                semi_angle_rad: a,
            })
        }
        AnalyticalSurface::Sphere { center, radius } => {
            if *radius <= 0.0 {
                return None;
            }
            Some(ExactSurface3D::Spherical {
                placement: Axis2Placement3D::new(Point3::from(*center), Vector3::z(), Vector3::x()),
                radius: *radius,
            })
        }
        AnalyticalSurface::Torus {
            center,
            axis,
            major_radius,
            minor_radius,
        } => {
            let z = unit(Vector3::from(*axis))?;
            if *major_radius <= 0.0 || *minor_radius <= 0.0 {
                return None;
            }
            Some(ExactSurface3D::Toroidal {
                placement: Axis2Placement3D::new(Point3::from(*center), z, hint(z)),
                major_radius: *major_radius,
                minor_radius: *minor_radius,
            })
        }
        AnalyticalSurface::NurbsPatch => None,
    }
}

/// Unwrap `a` by whole `2*pi` turns so it stays within `pi` of `prev`.
fn unwrap_near(a: f64, prev: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    let mut out = a;
    while out - prev > std::f64::consts::PI {
        out -= tau;
    }
    while prev - out > std::f64::consts::PI {
        out += tau;
    }
    out
}

/// True if the surface's `u` axis is periodic and must be unwrapped along a loop.
fn u_periodic(s: &ExactSurface3D) -> bool {
    matches!(
        s,
        ExactSurface3D::Cylindrical { .. }
            | ExactSurface3D::Conical { .. }
            | ExactSurface3D::Spherical { .. }
            | ExactSurface3D::Toroidal { .. }
    )
}

fn v_periodic(s: &ExactSurface3D) -> bool {
    matches!(s, ExactSurface3D::Toroidal { .. })
}

/// Project a 3D point into `(u, v)` of `surf`, unwrapping periodic axes near `prev`.
fn project_uv_near(surf: &ExactSurface3D, p: &Point3<f64>, prev: Option<&Point2<f64>>) -> Point2<f64> {
    let (u, v) = surf.project_point_to_uv(*p);
    match prev {
        Some(pv) => {
            let uu = if u_periodic(surf) { unwrap_near(u, pv.x) } else { u };
            let vv = if v_periodic(surf) { unwrap_near(v, pv.y) } else { v };
            Point2::new(uu, vv)
        }
        None => Point2::new(u, v),
    }
}

/// Gauss-Seidel projection of a point onto the common intersection of several surfaces.
fn snap_point_to_surfaces(p0: Point3<f64>, surfaces: &[ExactSurface3D]) -> Point3<f64> {
    let mut p = p0;
    if surfaces.is_empty() {
        return p;
    }
    if surfaces.len() == 1 {
        let (u, v) = surfaces[0].project_point_to_uv(p);
        let (q, _, _, _) = surfaces[0].evaluate_d1(u, v);
        if q.coords.iter().all(|c| c.is_finite()) {
            p = q;
        }
        return p;
    }

    let residual_sq = |pt: Point3<f64>| -> f64 {
        let mut sum = 0.0_f64;
        for s in surfaces {
            let (u, v) = s.project_point_to_uv(pt);
            let (q, _, _, _) = s.evaluate_d1(u, v);
            if q.coords.iter().all(|c| c.is_finite()) {
                sum += (pt - q).norm_squared();
            }
        }
        sum
    };

    // Quadratic Newton steps on the tangent-plane equations (handles shallow grazing
    // Plane ∩ Cone / Plane ∩ Cylinder intersections that stall under alternating projection).
    for _ in 0..16 {
        let mut rows: Vec<Vector3<f64>> = Vec::with_capacity(surfaces.len());
        let mut rhs: Vec<f64> = Vec::with_capacity(surfaces.len());
        for s in surfaces {
            let (u, v) = s.project_point_to_uv(p);
            let (q, _, _, sn) = s.evaluate_d1(u, v);
            if !q.coords.iter().all(|c| c.is_finite()) || !sn.iter().all(|c| c.is_finite()) {
                continue;
            }
            let nn = sn.norm();
            if nn < 1e-12 {
                continue;
            }
            let n = sn / nn;
            let f = n.dot(&(q - p));
            rows.push(n);
            rhs.push(f);
        }
        if rows.is_empty() {
            break;
        }
        let m = rows.len();
        let j_mat = nalgebra::DMatrix::from_fn(m, 3, |r, c| rows[r][c]);
        let f_vec = nalgebra::DVector::from_vec(rhs);
        let max_err = f_vec.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
        if max_err < 1e-11 {
            break;
        }
        if let Ok(sol) = j_mat.svd(true, true).solve(&f_vec, 1e-4) {
            let mut dp = Vector3::new(sol[0], sol[1], sol[2]);
            let dp_len = dp.norm();
            if dp_len > 2.0 {
                dp *= 2.0 / dp_len;
            }
            if dp.iter().all(|c| c.is_finite()) && dp_len > 1e-13 {
                let r0 = residual_sq(p);
                let mut accepted = false;
                for scale in [1.0_f64, 0.5, 0.25, 0.1] {
                    let cand = p + dp * scale;
                    if residual_sq(cand) <= r0 + 1e-14 {
                        p = cand;
                        accepted = true;
                        break;
                    }
                }
                if accepted {
                    continue;
                }
            }
        }
        // Fallback alternating projection step if Newton was rank-deficient
        let before = p;
        for s in surfaces {
            let (u, v) = s.project_point_to_uv(p);
            let (q, _, _, _) = s.evaluate_d1(u, v);
            if q.coords.iter().all(|c| c.is_finite()) {
                p = q;
            }
        }
        if (p - before).norm() < 1e-11 {
            break;
        }
    }
    p
}

/// Convert an analytic intersection curve descriptor into the exact 3D curve it represents.
fn exact_curve_of_intersection(c: &SurfaceIntersectionCurve) -> ExactCurve3D {
    match c {
        SurfaceIntersectionCurve::LineSegment { p0, p1 } => {
            let d = p1 - p0;
            let len = d.norm().max(1e-12);
            ExactCurve3D::Line {
                origin: *p0,
                dir: d / len,
            }
        }
        SurfaceIntersectionCurve::Circle { placement, radius } => ExactCurve3D::Circle {
            placement: *placement,
            radius: *radius,
        },
        SurfaceIntersectionCurve::Ellipse {
            placement,
            semi_axis_1,
            semi_axis_2,
        } => ExactCurve3D::Ellipse {
            placement: *placement,
            semi_axis_1: *semi_axis_1,
            semi_axis_2: *semi_axis_2,
        },
        SurfaceIntersectionCurve::BSpline { curve_3d, .. } => (**curve_3d).clone(),
    }
}

/// One trim-loop chain: a maximal run of boundary edges of a face that all border the same
/// neighbouring face. The exact curve is the surface-surface intersection of the two faces.
struct TrimChain {
    curve: ExactCurve3D,
    t_start: f64,
    t_end: f64,
    /// True when the loop traverses `curve` from `t_start -> t_end`; false when reversed.
    chain_forward: bool,
    /// Canonical end vertices (mesh indices for open chains, `None` for closed chains).
    start_mesh_v: Option<usize>,
    end_mesh_v: Option<usize>,
    /// `u,v` polyline of the chain in the owning face's parameter space (used for loop orientation).
    uv_poly: Vec<Point2<f64>>,
    /// Canonical vertex point for a closed chain (deterministic, geometry-derived).
    closed_vertex: Option<Point3<f64>>,
    /// Mesh vertex index corresponding to `closed_vertex` when derived from a mesh vertex.
    closed_mesh_v: Option<usize>,
}

/// Angle/parameter of `p` on an exact curve, using the curve's own natural parameterisation.
fn curve_param_of_point(curve: &ExactCurve3D, p: &Point3<f64>) -> Option<f64> {
    match curve {
        ExactCurve3D::Circle { placement, radius } => {
            let d = p - placement.location;
            let x = d.dot(&placement.ref_direction_x);
            let y = d.dot(&placement.axis_y());
            if x.hypot(y) < 1e-12 {
                return None;
            }
            let _ = radius;
            Some(y.atan2(x))
        }
        ExactCurve3D::Ellipse {
            placement,
            semi_axis_1,
            semi_axis_2,
        } => {
            let d = p - placement.location;
            let x = d.dot(&placement.ref_direction_x) / semi_axis_1.max(1e-12);
            let y = d.dot(&placement.axis_y()) / semi_axis_2.max(1e-12);
            if x.hypot(y) < 1e-12 {
                return None;
            }
            Some(y.atan2(x))
        }
        ExactCurve3D::Line { origin, dir } => Some((p - origin).dot(dir)),
        ExactCurve3D::BSplineWithKnots { .. } => {
            let (lo, hi) = curve_param_range(curve);
            let mut best_t = lo;
            let mut best_d = f64::INFINITY;
            for k in 0..=512 {
                let t = lo + (hi - lo) * (k as f64 / 512.0);
                let (q, _) = curve.evaluate_d1(t);
                let d = (q - p).norm_squared();
                if d < best_d {
                    best_d = d;
                    best_t = t;
                }
            }
            Some(best_t)
        }
    }
}

/// Signed sweep from `t0` to `t1` in the direction given by `positive_dir`.
fn signed_sweep(t0: f64, t1: f64, positive_dir: bool) -> f64 {
    let tau = std::f64::consts::TAU;
    let two_pi = tau;
    let mut forward = (t1 - t0) % two_pi;
    if forward < 0.0 {
        forward += two_pi;
    }
    if positive_dir {
        forward
    } else {
        forward - two_pi
    }
}

/// Closed-form line intersection when a plane is parallel to a cylinder axis, selecting the
/// branch nearest `points`.
fn plane_parallel_cylinder_line(
    s1: &ExactSurface3D,
    s2: &ExactSurface3D,
    points: &[Point3<f64>],
) -> Option<ExactCurve3D> {
    let (pl, cyl, radius) = match (s1, s2) {
        (ExactSurface3D::Plane { placement: pl }, ExactSurface3D::Cylindrical { placement: cyl, radius })
        | (ExactSurface3D::Cylindrical { placement: cyl, radius }, ExactSurface3D::Plane { placement: pl }) => {
            (pl, cyl, *radius)
        }
        _ => return None,
    };
    if pl.axis_z.dot(&cyl.axis_z).abs() > 1e-7 {
        return None;
    }
    let mid = points[points.len() / 2];
    let snapped_mid = snap_point_to_surfaces(mid, &[s1.clone(), s2.clone()]);
    if point_plane_distance(pl, &snapped_mid) > 0.2 {
        return None;
    }
    let rel = snapped_mid - cyl.location;
    let radial = (rel - cyl.axis_z * rel.dot(&cyl.axis_z)).norm();
    if (radial - radius).abs() > 0.2 {
        return None;
    }
    Some(ExactCurve3D::Line {
        origin: snapped_mid,
        dir: cyl.axis_z.normalize(),
    })
}

/// Fit an exact cubic `BSplineWithKnots` directly along a chain polyline by resampling and
/// 4D-Newton-projecting interior points onto `s1 ∩ s2` while keeping endpoints pinned.
fn fit_ssi_curve_along_chain(
    s1: &ExactSurface3D,
    s2: &ExactSurface3D,
    pts_canon: &[Point3<f64>],
    closed: bool,
) -> Option<ExactCurve3D> {
    if pts_canon.len() < 2 {
        return None;
    }
    let ssi = SurfaceSurfaceIntersector::default();
    let mut cum = Vec::with_capacity(pts_canon.len());
    let mut acc = 0.0_f64;
    cum.push(0.0);
    for i in 1..pts_canon.len() {
        acc += (pts_canon[i] - pts_canon[i - 1]).norm();
        cum.push(acc);
    }
    if acc < 1e-9 {
        return None;
    }
    let target_n = if closed {
        pts_canon.len().clamp(24, 65)
    } else {
        pts_canon.len().clamp(20, 64)
    };
    let mut refined = Vec::with_capacity(target_n);
    let mut seg = 0usize;
    for k in 0..target_n {
        if k == 0 {
            refined.push(pts_canon[0]);
            continue;
        }
        if k + 1 == target_n {
            refined.push(*pts_canon.last().unwrap());
            continue;
        }
        let s = acc * (k as f64) / ((target_n - 1) as f64);
        while seg + 1 < cum.len() && cum[seg + 1] < s {
            seg += 1;
        }
        let p = if seg + 1 < pts_canon.len() {
            let denom = cum[seg + 1] - cum[seg];
            if denom > 1e-12 {
                let t = ((s - cum[seg]) / denom).clamp(0.0, 1.0);
                pts_canon[seg] + (pts_canon[seg + 1] - pts_canon[seg]) * t
            } else {
                pts_canon[seg]
            }
        } else {
            *pts_canon.last().unwrap()
        };
        let (u1, v1) = s1.project_point_to_uv(p);
        let (u2, v2) = s2.project_point_to_uv(p);
        let q = nalgebra::Vector4::new(u1, v1, u2, v2);
        match ssi.refine_intersection_point_4d(s1, s2, q) {
            Ok((pr, _, _)) if (pr - p).norm() < 2.0 => refined.push(pr),
            _ => refined.push(snap_point_to_surfaces(p, &[s1.clone(), s2.clone()])),
        }
    }
    // Remove adjacent near-duplicates in the interior while always preserving start and end.
    let mut clean: Vec<Point3<f64>> = Vec::with_capacity(refined.len());
    for (idx, p) in refined.iter().enumerate() {
        if idx == 0
            || idx + 1 == refined.len()
            || (clean.last().is_none_or(|prev| (*p - *prev).norm() > 1e-7)
                && (*p - *refined.last().unwrap()).norm() > 1e-7)
        {
            clean.push(*p);
        }
    }
    if clean.len() < 2 {
        return None;
    }
    let curve = fit_bspline_edge_curve(&clean, closed)?;
    // Verify the fitted curve stays close to both surfaces.
    let (lo, hi) = curve_param_range(&curve);
    for k in 0..=16 {
        let t = lo + (hi - lo) * (k as f64 / 16.0);
        let (p, _) = curve.evaluate_d1(t);
        let d1 = curve_point_surface_distance(&p, s1);
        let d2 = curve_point_surface_distance(&p, s2);
        if d1 > 0.25 || d2 > 0.25 {
            return None;
        }
    }
    Some(curve)
}

/// Build the exact trim curve for one chain from its two adjacent face surfaces.
#[allow(clippy::too_many_arguments)]
fn build_trim_chain(
    face_surf: &ExactSurface3D,
    neighbor_surf: &ExactSurface3D,
    mesh_verts: Vec<usize>,
    closed: bool,
    points: &[Point3<f64>],
    preferred_closed_canon: Option<usize>,
    preferred_seam_point: Option<Point3<f64>>,
) -> Result<TrimChain, String> {
    let mv_start = *mesh_verts.first().ok_or("empty trim chain")?;
    let mv_end = *mesh_verts.last().ok_or("empty trim chain")?;
    let analytic = analytic_pair_intersection(face_surf, neighbor_surf)
        .or_else(|| analytic_pair_intersection(neighbor_surf, face_surf))
        .map(|r| exact_curve_of_intersection(&r.curve))
        .or_else(|| plane_parallel_cylinder_line(face_surf, neighbor_surf, points));

    if closed {
        let mut mv_list = mesh_verts;
        let mut pt_list = points.to_vec();
        let k = mv_list.len();
        if k < 3 || pt_list.len() != k {
            return Err("invalid closed trim chain".into());
        }
        let canon_mv = preferred_closed_canon
            .filter(|mv| mv_list.contains(mv))
            .unwrap_or_else(|| *mv_list.iter().min().unwrap());
        if let Some(pos) = mv_list.iter().position(|&v| v == canon_mv) {
            mv_list.rotate_left(pos);
            pt_list.rotate_left(pos);
        }

        if let Some(curve) = analytic {
            if matches!(curve, ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. }) {
                let seed_pt = preferred_seam_point.unwrap_or(pt_list[0]);
                let t0 = curve_param_of_point(&curve, &seed_pt).ok_or("closed conic seed not on curve")?;
                let vp = curve.evaluate_d1(t0).0;
                if preferred_seam_point.is_none() && (vp - pt_list[0]).norm() > 0.6 {
                    return Err("closed conic vertex too far from exact curve".into());
                }
                let (_, tangent) = curve.evaluate_d1(curve_param_of_point(&curve, &pt_list[0]).unwrap_or(t0));
                let positive_dir = (pt_list[1] - pt_list[0]).dot(&tangent) >= 0.0;
                let sweep = if positive_dir {
                    std::f64::consts::TAU
                } else {
                    -std::f64::consts::TAU
                };
                let mut uv_poly: Vec<Point2<f64>> = Vec::with_capacity(48);
                for i in 0..48 {
                    let t = t0 + sweep * (i as f64) / 48.0;
                    let (pt, _) = curve.evaluate_d1(t);
                    let uv = project_uv_near(face_surf, &pt, uv_poly.last());
                    uv_poly.push(uv);
                }
                return Ok(TrimChain {
                    curve,
                    t_start: t0,
                    t_end: t0 + std::f64::consts::TAU,
                    chain_forward: positive_dir,
                    start_mesh_v: None,
                    end_mesh_v: None,
                    uv_poly,
                    closed_vertex: Some(vp),
                    closed_mesh_v: if preferred_seam_point.is_some() {
                        None
                    } else {
                        Some(canon_mv)
                    },
                });
            }
        }

        // General closed SSI BSpline loop (canonical vertex + canonical direction so both faces match identically).
        let mut uv_poly: Vec<Point2<f64>> = Vec::with_capacity(k);
        for pt in &pt_list {
            let uv = project_uv_near(face_surf, pt, uv_poly.last());
            uv_poly.push(uv);
        }
        let canonical_forward = mv_list[1] <= mv_list[k - 1];
        if !canonical_forward {
            mv_list[1..].reverse();
            pt_list[1..].reverse();
        }
        let vp = pt_list[0];
        pt_list.push(vp);
        let curve = fit_ssi_curve_along_chain(face_surf, neighbor_surf, &pt_list, true)
            .ok_or_else(|| "no SSI curve for closed face pair".to_string())?;
        let (t_start, t_end) = curve_param_range(&curve);
        return Ok(TrimChain {
            curve,
            t_start,
            t_end,
            chain_forward: canonical_forward,
            start_mesh_v: None,
            end_mesh_v: None,
            uv_poly,
            closed_vertex: Some(vp),
            closed_mesh_v: Some(canon_mv),
        });
    }

    let mut uv_poly: Vec<Point2<f64>> = Vec::with_capacity(points.len());
    for pt in points {
        let uv = project_uv_near(face_surf, pt, uv_poly.last());
        uv_poly.push(uv);
    }

    // Open chain: handle Line, Circle/Ellipse, or chain-guided BSpline SSI.
    let p0 = points[0];
    let p1 = *points.last().unwrap();
    if let Some(curve) = analytic {
        match curve {
            ExactCurve3D::Line { dir, .. } => {
                let d = p1 - p0;
                let len = d.norm();
                if len < 1e-9 {
                    return Err("degenerate line trim".into());
                }
                let u = d / len;
                let sgn = if u.dot(&dir) >= 0.0 { 1.0 } else { -1.0 };
                let (mv_a, mv_b, orig, line_dir, forward) = if mv_start <= mv_end {
                    (mv_start, mv_end, p0, dir * sgn, true)
                } else {
                    (mv_end, mv_start, p1, -dir * sgn, false)
                };
                return Ok(TrimChain {
                    curve: ExactCurve3D::Line {
                        origin: orig,
                        dir: line_dir,
                    },
                    t_start: 0.0,
                    t_end: len,
                    chain_forward: forward,
                    start_mesh_v: Some(mv_a),
                    end_mesh_v: Some(mv_b),
                    uv_poly,
                    closed_vertex: None,
                    closed_mesh_v: None,
                });
            }
            ExactCurve3D::Circle { .. } | ExactCurve3D::Ellipse { .. } => {
                let t_guess = curve_param_of_point(&curve, &p0).ok_or("chain start not on curve")?;
                let (_, tangent) = curve.evaluate_d1(t_guess);
                let positive_dir = if points.len() >= 2 {
                    let mut score = 0.0_f64;
                    for seg in points.windows(2) {
                        let d = seg[1] - seg[0];
                        if d.norm_squared() < 1e-24 {
                            continue;
                        }
                        let mid = Point3::from((seg[0].coords + seg[1].coords) * 0.5);
                        let tang = curve_param_of_point(&curve, &mid)
                            .map(|tm| curve.evaluate_d1(tm).1)
                            .unwrap_or(tangent);
                        score += d.dot(&tang);
                    }
                    score >= 0.0
                } else {
                    true
                };
                let t0 = curve_param_of_point(&curve, &p0).ok_or("start param")?;
                let t1 = curve_param_of_point(&curve, &p1).ok_or("end param")?;
                let sweep = signed_sweep(t0, t1, positive_dir);
                let (t_start, t_end, mv_a, mv_b, forward, pa_chk, pb_chk) = if sweep >= 0.0 {
                    (t0, t0 + sweep, mv_start, mv_end, true, p0, p1)
                } else {
                    (t0 + sweep, t0, mv_end, mv_start, false, p1, p0)
                };
                let a = curve.evaluate_d1(t_start).0;
                let b = curve.evaluate_d1(t_end).0;
                if (a - pa_chk).norm() > 0.6 || (b - pb_chk).norm() > 0.6 {
                    return Err("chain endpoints too far from the exact intersection curve".into());
                }
                return Ok(TrimChain {
                    curve,
                    t_start,
                    t_end,
                    chain_forward: forward,
                    start_mesh_v: Some(mv_a),
                    end_mesh_v: Some(mv_b),
                    uv_poly,
                    closed_vertex: None,
                    closed_mesh_v: None,
                });
            }
            ExactCurve3D::BSplineWithKnots { .. } => {}
        }
    }

    // Open SSI BSpline chain: canonicalize vertex order (mv_a <= mv_b) and refine directly along points.
    let (mv_a, mv_b, forward, pts_canon) = if mv_start <= mv_end {
        (mv_start, mv_end, true, points.to_vec())
    } else {
        let mut rev = points.to_vec();
        rev.reverse();
        (mv_end, mv_start, false, rev)
    };
    let curve = fit_ssi_curve_along_chain(face_surf, neighbor_surf, &pts_canon, false)
        .ok_or_else(|| "no SSI curve for open face pair".to_string())?;
    let (t_start, t_end) = curve_param_range(&curve);
    if t_end - t_start < 1e-9 {
        return Err("degenerate BSpline trim".into());
    }
    Ok(TrimChain {
        curve,
        t_start,
        t_end,
        chain_forward: forward,
        start_mesh_v: Some(mv_a),
        end_mesh_v: Some(mv_b),
        uv_poly,
        closed_vertex: None,
        closed_mesh_v: None,
    })
}

/// A face-local trim loop ready for topological assembly.
struct LoopSpec {
    coedges: Vec<(u32, bool)>, // (edge id, orientation)
    is_outer: bool,
    uv_poly: Vec<Point2<f64>>,
    hole_anchor: Point2<f64>,
}

struct FaceCycle {
    verts: Vec<usize>,
    /// Neighbouring face of edge `i` (verts[i] -> verts[i+1]).
    neighbors: Vec<usize>,
}

fn segment_face_cycle(cyc: &FaceCycle) -> Vec<(usize, usize)> {
    let k = cyc.verts.len();
    let mut breaks: Vec<usize> = Vec::new();
    for i in 0..k {
        let prev = (i + k - 1) % k;
        if cyc.neighbors[i] != cyc.neighbors[prev] {
            breaks.push(i);
        }
    }
    let mut chains: Vec<(usize, usize)> = Vec::new();
    if breaks.is_empty() {
        chains.push((0, k));
    } else {
        let start = breaks[0];
        let mut i = start;
        let mut consumed = 0usize;
        while consumed < k {
            let mut run = 1usize;
            while run < k && cyc.neighbors[(i + run) % k] == cyc.neighbors[i] {
                run += 1;
            }
            chains.push((i, run));
            i = (i + run) % k;
            consumed += run;
        }
    }
    chains
}

struct CoalesceCtx<'a> {
    solid: &'a BRepSolid,
    surfaces: &'a [ExactSurface3D],
    snapped: &'a HashMap<usize, Point3<f64>>,
    topology: &'a mut ExactManifoldSolidBRep,
    next_vid: &'a mut u32,
    next_eid: &'a mut u32,
    mesh_to_vid: &'a mut HashMap<usize, u32>,
    edge_geo: &'a mut Vec<(u32, u32, u32, ExactCurve3D, f64, f64)>,
    closed_edge_geo: &'a mut Vec<(u32, u32, usize, usize, ExactCurve3D, f64, f64)>,
    split_chain_verts: &'a mut HashMap<(usize, usize), Vec<usize>>,
}

impl<'a> CoalesceCtx<'a> {
    fn get_mesh_vid(&mut self, vi: usize) -> u32 {
        let snapped = self.snapped;
        let solid = self.solid;
        let next_vid = &mut self.next_vid;
        let vertices = &mut self.topology.vertices;
        *self.mesh_to_vid.entry(vi).or_insert_with(|| {
            let id = **next_vid;
            **next_vid += 1;
            vertices.insert(
                id,
                TopoVertex {
                    id,
                    point: snapped
                        .get(&vi)
                        .copied()
                        .unwrap_or_else(|| Point3::from(solid.vertices[vi])),
                    tolerance: 1e-6,
                },
            );
            id
        })
    }
}

#[allow(clippy::type_complexity)]
fn build_cycle_coedges(
    ctx: &mut CoalesceCtx<'_>,
    fi: usize,
    face_surf: &ExactSurface3D,
    same_sense: bool,
    cyc: &FaceCycle,
    preferred_closed_canon: Option<usize>,
    preferred_seam_pt: Option<Point3<f64>>,
    rotate_open_start_mv: Option<usize>,
) -> Result<(Vec<(u32, bool)>, Vec<Point2<f64>>, u32, Point3<f64>, bool), String> {
    let k = cyc.verts.len();
    let chains = segment_face_cycle(cyc);
    if chains.len() == 1 && chains[0].1 == k && k >= 3 {
        let neighbor = cyc.neighbors[0];
        if cyc.neighbors.iter().any(|&n| n != neighbor) {
            return Err("analytic coalesce: inconsistent closed chain neighbour".into());
        }
        let pts: Vec<Point3<f64>> = cyc
            .verts
            .iter()
            .map(|&vi| {
                ctx.snapped
                    .get(&vi)
                    .copied()
                    .unwrap_or_else(|| Point3::from(ctx.solid.vertices[vi]))
            })
            .collect();
        let pair_min = fi.min(neighbor);
        let pair_max = fi.max(neighbor);
        let existing = ctx
            .closed_edge_geo
            .iter()
            .find(|(_, _, fa, fb, ecurve, _, _)| {
                if *fa != pair_min || *fb != pair_max {
                    return false;
                }
                // Distinguish multiple disconnected closed loops between the same two faces
                // (e.g. multiple spoke windows or concentric inner/outer rings).
                [0, k / 3, (2 * k) / 3].iter().all(|&idx| {
                    let p = pts[idx];
                    curve_param_of_point(ecurve, &p)
                        .map(|t| (ecurve.evaluate_d1(t).0 - p).norm() < 0.25)
                        .unwrap_or(false)
                })
            })
            .cloned();
        if let Some((eid, vid, _, _, ecurve, t_start, t_end)) = existing {
            let vp = ctx.topology.vertices[&vid].point;
            let mut best_idx = 0usize;
            let mut best_d = f64::INFINITY;
            for (idx, p) in pts.iter().enumerate() {
                let d = (*p - vp).norm_squared();
                if d < best_d {
                    best_d = d;
                    best_idx = idx;
                }
            }
            let p_curr = pts[best_idx];
            let p_next = pts[(best_idx + 1) % k];
            let (_, tang) = ecurve.evaluate_d1(t_start);
            let orient = (p_next - p_curr).dot(&tang) >= 0.0;
            let mut uv_poly = Vec::with_capacity(48);
            let sweep = if orient { t_end - t_start } else { -(t_end - t_start) };
            let t_origin = if orient { t_start } else { t_end };
            for s_i in 0..48 {
                let t = t_origin + sweep * (s_i as f64) / 48.0;
                let (pt, _) = ecurve.evaluate_d1(t);
                let uv = project_uv_near(face_surf, &pt, uv_poly.last());
                uv_poly.push(uv);
            }
            let area = signed_area_uv(&uv_poly);
            let is_outer = if same_sense { area > 0.0 } else { area < 0.0 };
            return Ok((vec![(eid, orient)], uv_poly, vid, vp, is_outer));
        }

        let chain = build_trim_chain(
            face_surf,
            &ctx.surfaces[neighbor],
            cyc.verts.clone(),
            true,
            &pts,
            preferred_closed_canon,
            preferred_seam_pt,
        )?;
        let vp = chain.closed_vertex.ok_or("closed chain without canonical vertex")?;
        let vid = if let Some(cmv) = chain.closed_mesh_v {
            let id = ctx.get_mesh_vid(cmv);
            if let Some(v) = ctx.topology.vertices.get_mut(&id) {
                v.point = vp;
            }
            id
        } else {
            let id = *ctx.next_vid;
            *ctx.next_vid += 1;
            ctx.topology.vertices.insert(
                id,
                TopoVertex {
                    id,
                    point: vp,
                    tolerance: 1e-6,
                },
            );
            id
        };
        let eid = *ctx.next_eid;
        *ctx.next_eid += 1;
        ctx.topology.edges.insert(
            eid,
            TopoEdge {
                id: eid,
                start_vertex_id: vid,
                end_vertex_id: vid,
                curve_3d: chain.curve.clone(),
                t_start: chain.t_start,
                t_end: chain.t_end,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: ctx.solid.faces[fi].provenance_feature.clone(),
            },
        );
        ctx.closed_edge_geo.push((
            eid,
            vid,
            pair_min,
            pair_max,
            chain.curve.clone(),
            chain.t_start,
            chain.t_end,
        ));
        let area = signed_area_uv(&chain.uv_poly);
        let is_outer = if same_sense { area > 0.0 } else { area < 0.0 };
        return Ok((vec![(eid, chain.chain_forward)], chain.uv_poly, vid, vp, is_outer));
    }

    let mut ordered_chains: Vec<(usize, usize)> = Vec::with_capacity(chains.len() + 2);
    for (start_i, run) in chains {
        let nb = cyc.neighbors[start_i];
        let pair = (fi.min(nb), fi.max(nb));
        if let Some(splits) = ctx.split_chain_verts.get(&pair) {
            let mut cuts: Vec<usize> = (1..run)
                .filter(|&off| splits.contains(&cyc.verts[(start_i + off) % k]))
                .collect();
            if cuts.is_empty() {
                ordered_chains.push((start_i, run));
            } else {
                cuts.sort_unstable();
                cuts.dedup();
                let mut prev = 0usize;
                for cut in cuts {
                    ordered_chains.push(((start_i + prev) % k, cut - prev));
                    prev = cut;
                }
                ordered_chains.push(((start_i + prev) % k, run - prev));
            }
        } else {
            ordered_chains.push((start_i, run));
        }
    }
    if let Some(target_mv) = rotate_open_start_mv {
        if let Some(pos) = ordered_chains.iter().position(|&(s, _)| cyc.verts[s] == target_mv) {
            ordered_chains.rotate_left(pos);
        } else if let Some((ci, off)) = ordered_chains
            .iter()
            .enumerate()
            .find_map(|(ci, &(s, r))| (1..r).find(|&o| cyc.verts[(s + o) % k] == target_mv).map(|o| (ci, o)))
        {
            let (s, r) = ordered_chains[ci];
            let nb = cyc.neighbors[s];
            ctx.split_chain_verts
                .entry((fi.min(nb), fi.max(nb)))
                .or_default()
                .push(target_mv);
            ordered_chains[ci] = (s, off);
            ordered_chains.insert(ci + 1, ((s + off) % k, r - off));
            ordered_chains.rotate_left(ci + 1);
        }
    }
    let mut chain_specs: Vec<TrimChain> = Vec::with_capacity(ordered_chains.len());
    let mut coedges: Vec<(u32, bool)> = Vec::with_capacity(ordered_chains.len());
    let mut uv_poly: Vec<Point2<f64>> = Vec::new();
    let first_mv = cyc.verts[ordered_chains[0].0];
    for &(start_i, run) in &ordered_chains {
        let mut pts: Vec<Point3<f64>> = Vec::with_capacity(run + 1);
        let mut mvs: Vec<usize> = Vec::with_capacity(run + 1);
        for j in 0..=run {
            let vi = cyc.verts[(start_i + j) % k];
            mvs.push(vi);
            pts.push(
                ctx.snapped
                    .get(&vi)
                    .copied()
                    .unwrap_or_else(|| Point3::from(ctx.solid.vertices[vi])),
            );
        }
        let neighbor = cyc.neighbors[start_i];
        let chain = build_trim_chain(face_surf, &ctx.surfaces[neighbor], mvs, false, &pts, None, None)?;
        if u_periodic(face_surf) || v_periodic(face_surf) {
            for pt_uv in &chain.uv_poly {
                if let Some(&prev) = uv_poly.last() {
                    let uu = if u_periodic(face_surf) {
                        unwrap_near(pt_uv.x, prev.x)
                    } else {
                        pt_uv.x
                    };
                    let vv = if v_periodic(face_surf) {
                        unwrap_near(pt_uv.y, prev.y)
                    } else {
                        pt_uv.y
                    };
                    uv_poly.push(Point2::new(uu, vv));
                } else {
                    uv_poly.push(*pt_uv);
                }
            }
        } else {
            uv_poly.extend(chain.uv_poly.iter().copied());
        }
        chain_specs.push(chain);
    }
    for chain in &chain_specs {
        let mv_a = chain.start_mesh_v.ok_or("open chain must have start vertex")?;
        let mv_b = chain.end_mesh_v.ok_or("open chain must have end vertex")?;
        let va = ctx.get_mesh_vid(mv_a);
        let vb = ctx.get_mesh_vid(mv_b);
        let mut reuse: Option<(u32, bool)> = None;
        for (eid, ea, eb, ecurve, ets, ete) in ctx.edge_geo.iter() {
            if ((*ea == va && *eb == vb) || (*ea == vb && *eb == va))
                && curve_geometry_matches(ecurve, *ets, *ete, &chain.curve, chain.t_start, chain.t_end)
            {
                let orient = if *ea == va {
                    chain.chain_forward
                } else {
                    !chain.chain_forward
                };
                reuse = Some((*eid, orient));
                break;
            }
        }
        let (eid, orientation) = match reuse {
            Some(r) => r,
            None => {
                let eid = *ctx.next_eid;
                *ctx.next_eid += 1;
                ctx.topology.edges.insert(
                    eid,
                    TopoEdge {
                        id: eid,
                        start_vertex_id: va,
                        end_vertex_id: vb,
                        curve_3d: chain.curve.clone(),
                        t_start: chain.t_start,
                        t_end: chain.t_end,
                        same_sense: true,
                        tolerance: 1e-6,
                        provenance_feature: ctx.solid.faces[fi].provenance_feature.clone(),
                    },
                );
                ctx.edge_geo
                    .push((eid, va, vb, chain.curve.clone(), chain.t_start, chain.t_end));
                (eid, chain.chain_forward)
            }
        };
        coedges.push((eid, orientation));
    }
    let first_vid = ctx.get_mesh_vid(first_mv);
    let first_pt = ctx.topology.vertices[&first_vid].point;
    let area = signed_area_uv(&uv_poly);
    let is_outer = if same_sense { area > 0.0 } else { area < 0.0 };
    Ok((coedges, uv_poly, first_vid, first_pt, is_outer))
}

/// Exact-surface re-attribution of a tessellated BSP boolean result (see module comment above).
pub fn coalesce_solid_to_analytic_exact_brep(solid: &BRepSolid, name: &str) -> Result<ExactManifoldSolidBRep, String> {
    if !solid.is_watertight || solid.faces.is_empty() || solid.vertices.is_empty() {
        return Err("analytic coalesce: solid is not watertight".into());
    }
    // 1. Exact surface per face.
    let mut surfaces: Vec<ExactSurface3D> = Vec::with_capacity(solid.faces.len());
    for (fi, f) in solid.faces.iter().enumerate() {
        let s = exact_surface_of_analytical(&f.surface)
            .ok_or_else(|| format!("analytic coalesce: face {} has no exact surface representation", fi))?;
        surfaces.push(s);
    }
    // 2. Undirected mesh edge -> incident face indices.
    let mut edge_faces: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (fi, f) in solid.faces.iter().enumerate() {
        for t in &f.triangles {
            for k in 0..3 {
                let a = t[k];
                let b = t[(k + 1) % 3];
                if a == b {
                    continue;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                let e = edge_faces.entry(key).or_default();
                if !e.contains(&fi) {
                    e.push(fi);
                }
            }
        }
    }
    // 3. Per-face boundary cycles.
    let mut cycles_per_face: Vec<Vec<FaceCycle>> = (0..solid.faces.len()).map(|_| Vec::new()).collect();
    for (fi, f) in solid.faces.iter().enumerate() {
        let mut dir: HashMap<(usize, usize), i32> = HashMap::new();
        for t in &f.triangles {
            for k in 0..3 {
                let a = t[k];
                let b = t[(k + 1) % 3];
                if a != b {
                    *dir.entry((a, b)).or_insert(0) += 1;
                }
            }
        }
        let mut boundary: Vec<(usize, usize)> = Vec::new();
        // Deterministic traversal (see `coalesce_solid_to_exact_brep_result`): a `HashMap`'s
        // iteration order is randomised per instance, and this loop fixes the wire, cycle, loop and
        // edge numbering of every face below.
        let mut dir_keys: Vec<(usize, usize)> = dir.keys().copied().collect();
        dir_keys.sort_unstable();
        for (a, b) in dir_keys {
            let c = dir[&(a, b)];
            let rev = dir.get(&(b, a)).copied().unwrap_or(0);
            if c > rev {
                if c - rev != 1 {
                    return Err(format!("analytic coalesce: non-manifold face {} boundary", fi));
                }
                boundary.push((a, b));
            }
        }
        if boundary.is_empty() {
            continue; // closed surface without boundary (e.g. full sphere) — unsupported
        }
        // Chain directed boundary edges into closed cycles.
        let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(a, b) in &boundary {
            adj.entry(a).or_default().push(b);
        }
        let mut pool: HashMap<(usize, usize), usize> = HashMap::new();
        for &(a, b) in &boundary {
            *pool.entry((a, b)).or_insert(0) += 1;
        }
        let proj =
            |vi: usize| -> Point2<f64> { project_uv_near(&surfaces[fi], &Point3::from(solid.vertices[vi]), None) };
        let mut used: Vec<bool> = vec![false; boundary.len()];
        for bi in 0..boundary.len() {
            if used[bi] {
                continue;
            }
            used[bi] = true;
            let (sa, sb) = boundary[bi];
            *pool.get_mut(&(sa, sb)).unwrap() -= 1;
            let mut verts = vec![sa];
            let mut prev = sa;
            let mut cur = sb;
            let mut guard = 0usize;
            while cur != sa {
                guard += 1;
                if guard > boundary.len() + 2 {
                    return Err("analytic coalesce: boundary cycle guard".into());
                }
                verts.push(cur);
                let nexts = adj.get(&cur).ok_or("analytic coalesce: boundary dead end")?;
                let mut avail: Vec<usize> = nexts
                    .iter()
                    .copied()
                    .filter(|&nx| pool.get(&(cur, nx)).copied().unwrap_or(0) > 0)
                    .collect();
                if avail.is_empty() {
                    return Err("analytic coalesce: boundary dead end".into());
                }
                let chosen = if avail.len() == 1 {
                    avail[0]
                } else {
                    // Sharpest interior turn keeps touching loops separate.
                    let p_prev = proj(prev);
                    let p_cur = proj(cur);
                    let back = (p_prev - p_cur).try_normalize(1e-12).unwrap_or(Vector2::x());
                    avail.sort_by(|&n1, &n2| {
                        let ang = |nx: usize| -> f64 {
                            let d = (proj(nx) - p_cur).try_normalize(1e-12).unwrap_or(Vector2::x());
                            let det = back.x * d.y - back.y * d.x;
                            let dot = back.dot(&d);
                            let mut a = det.atan2(dot);
                            if a <= 0.0 {
                                a += std::f64::consts::TAU;
                            }
                            a
                        };
                        // Total order: exact angle ties fall back to the mesh vertex index.
                        ang(n1)
                            .partial_cmp(&ang(n2))
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| n1.cmp(&n2))
                    });
                    avail[0]
                };
                *pool.get_mut(&(cur, chosen)).unwrap() -= 1;
                if let Some(pos) = boundary.iter().position(|&e| e == (cur, chosen)) {
                    used[pos] = true;
                }
                prev = cur;
                cur = chosen;
            }
            if verts.len() < 3 {
                continue;
            }
            // Neighbouring face per edge.
            let mut neighbors = Vec::with_capacity(verts.len());
            let mut valid = true;
            for i in 0..verts.len() {
                let a = verts[i];
                let b = verts[(i + 1) % verts.len()];
                let key = if a < b { (a, b) } else { (b, a) };
                let inc = edge_faces.get(&key).cloned().unwrap_or_default();
                let other = inc.iter().copied().find(|&x| x != fi);
                match (inc.len(), other) {
                    (2, Some(o)) => neighbors.push(o),
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if !valid {
                return Err("analytic coalesce: non-manifold mesh edge".into());
            }
            cycles_per_face[fi].push(FaceCycle { verts, neighbors });
        }
    }

    // 4. Collect snap targets: every boundary vertex -> incident exact surfaces.
    let mut vertex_surfaces: HashMap<usize, Vec<ExactSurface3D>> = HashMap::new();
    for (fi, cycles) in cycles_per_face.iter().enumerate() {
        for c in cycles {
            for &vi in &c.verts {
                let e = vertex_surfaces.entry(vi).or_default();
                if !e.iter().any(|s| s == &surfaces[fi]) {
                    e.push(surfaces[fi].clone());
                }
            }
        }
    }
    let mut snapped: HashMap<usize, Point3<f64>> = HashMap::new();
    for (&vi, surfs) in &vertex_surfaces {
        let p0 = Point3::from(solid.vertices[vi]);
        let mut p = snap_point_to_surfaces(p0, surfs);
        if !p.coords.iter().all(|c| c.is_finite()) {
            p = p0;
        }
        snapped.insert(vi, p);
    }

    // 5. Build chains per cycle, segmenting by neighbour face.
    // Process constrained (multi-segment/notched) Cylindrical/Conical sleeves first, then propagate
    // seams along adjacent closed-ring Cylindrical/Conical sleeves before Spheres/Planes.
    let mut face_order: Vec<usize> = (0..solid.faces.len()).collect();
    face_order.sort_by_key(|&fi| match surfaces[fi] {
        ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } => {
            let has_open = cycles_per_face[fi].iter().any(|c| segment_face_cycle(c).len() > 1);
            if has_open {
                0u8
            } else {
                1u8
            }
        }
        ExactSurface3D::Spherical { .. } | ExactSurface3D::Toroidal { .. } => 2u8,
        _ => 3u8,
    });

    let mut topology = ExactManifoldSolidBRep {
        name: name.to_string(),
        outer_shell: TopoShell {
            id: 1,
            is_closed: true,
            face_ids: Vec::new(),
        },
        void_shells: vec![],
        vertices: BTreeMap::new(),
        edges: BTreeMap::new(),
        faces: BTreeMap::new(),
        pmi_annotations: vec![],
    };
    let mut next_vid = 1u32;
    let mut next_eid = 1u32;
    let mut next_fid = 1u32;
    let mut next_lid = 1u32;
    let mut mesh_to_vid: HashMap<usize, u32> = HashMap::new();
    let mut edge_geo: Vec<(u32, u32, u32, ExactCurve3D, f64, f64)> = Vec::new();
    let mut closed_edge_geo: Vec<(u32, u32, usize, usize, ExactCurve3D, f64, f64)> = Vec::new();
    let mut split_chain_verts: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    let mut processed_faces: std::collections::HashSet<usize> = std::collections::HashSet::new();

    let mut pending: std::collections::VecDeque<usize> = face_order.into_iter().collect();
    while let Some(mut fi) = pending.pop_front() {
        // For unconstrained closed-ring Cylindrical/Conical faces, prefer one already touching
        // a seeded ring in `closed_edge_geo` so the seam propagates coherently along revolved bands.
        if matches!(
            surfaces[fi],
            ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. }
        ) {
            let shares_closed_edge = |f_idx: usize| -> bool {
                cycles_per_face[f_idx].iter().any(|c| {
                    !c.neighbors.is_empty()
                        && c.neighbors.iter().all(|&n| n == c.neighbors[0])
                        && closed_edge_geo.iter().any(|&(_, _, fa, fb, _, _, _)| {
                            fa == f_idx.min(c.neighbors[0]) && fb == f_idx.max(c.neighbors[0])
                        })
                })
            };
            let fi_has_open = cycles_per_face[fi].iter().any(|c| segment_face_cycle(c).len() > 1);
            if !fi_has_open && !shares_closed_edge(fi) {
                if let Some(pos) = pending.iter().position(|&cand| {
                    matches!(
                        surfaces[cand],
                        ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. }
                    ) && shares_closed_edge(cand)
                }) {
                    pending.push_front(fi);
                    fi = pending.remove(pos + 1).unwrap();
                }
            }
        }
        let face_surf = surfaces[fi].clone();
        let cycles = std::mem::take(&mut cycles_per_face[fi]);
        if cycles.is_empty() {
            continue;
        }
        let mut sense_dot = 0.0_f64;
        for t in &solid.faces[fi].triangles {
            let p0 = Vector3::from(solid.vertices[t[0]]);
            let p1 = Vector3::from(solid.vertices[t[1]]);
            let p2 = Vector3::from(solid.vertices[t[2]]);
            let tri_n = (p1 - p0).cross(&(p2 - p0));
            if tri_n.norm_squared() < 1e-24 {
                continue;
            }
            let tri_c = Point3::from((p0 + p1 + p2) / 3.0);
            let (u, v) = face_surf.project_point_to_uv(tri_c);
            let (_, _, _, sn) = face_surf.evaluate_d1(u, v);
            sense_dot += tri_n.dot(&sn);
        }
        let same_sense = sense_dot >= 0.0;

        let is_u_periodic_sleeve = matches!(
            face_surf,
            ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. }
        );
        let mut ring_indices: Vec<usize> = Vec::new();
        if is_u_periodic_sleeve {
            for (ci, cyc) in cycles.iter().enumerate() {
                let mut prev: Option<Point2<f64>> = None;
                let mut u0 = 0.0;
                for (vi_idx, &vi) in cyc.verts.iter().enumerate() {
                    let p = snapped
                        .get(&vi)
                        .copied()
                        .unwrap_or_else(|| Point3::from(solid.vertices[vi]));
                    let uv = project_uv_near(&face_surf, &p, prev.as_ref());
                    if vi_idx == 0 {
                        u0 = uv.x;
                    }
                    prev = Some(uv);
                }
                let p_close = snapped
                    .get(&cyc.verts[0])
                    .copied()
                    .unwrap_or_else(|| Point3::from(solid.vertices[cyc.verts[0]]));
                let uv_close = project_uv_near(&face_surf, &p_close, prev.as_ref());
                if (uv_close.x - u0).abs() > std::f64::consts::PI {
                    ring_indices.push(ci);
                }
            }
        }

        let mut ctx = CoalesceCtx {
            solid,
            surfaces: &surfaces,
            snapped: &snapped,
            topology: &mut topology,
            next_vid: &mut next_vid,
            next_eid: &mut next_eid,
            mesh_to_vid: &mut mesh_to_vid,
            edge_geo: &mut edge_geo,
            closed_edge_geo: &mut closed_edge_geo,
            split_chain_verts: &mut split_chain_verts,
        };

        let mut loop_specs: Vec<(LoopSpec, Option<Vec<Option<ParametricCurve2D>>>)> = Vec::new();
        let mut handled_rings: std::collections::HashSet<usize> = std::collections::HashSet::new();
        if ring_indices.len() >= 2 && ring_indices.len().is_multiple_of(2) {
            let mut ring_v_pairs: Vec<(f64, usize)> = ring_indices
                .iter()
                .map(|&ri| {
                    let cyc = &cycles[ri];
                    let v_avg = if cyc.verts.is_empty() {
                        0.0
                    } else {
                        cyc.verts
                            .iter()
                            .map(|&vi| face_surf.project_point_to_uv(snapped[&vi]).1)
                            .sum::<f64>()
                            / (cyc.verts.len() as f64)
                    };
                    (v_avg, ri)
                })
                .collect();
            ring_v_pairs.sort_by(|a, b| {
                a.0.partial_cmp(&b.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.1.cmp(&b.1))
            });

            let mut patch_u_ranges: Vec<(f64, f64)> = Vec::new();
            let ring_set: std::collections::HashSet<usize> = ring_indices.iter().copied().collect();
            for (ci, pcyc) in cycles.iter().enumerate() {
                if ring_set.contains(&ci) {
                    continue;
                }
                let mut umin = f64::INFINITY;
                let mut umax = f64::NEG_INFINITY;
                let mut prev: Option<Point2<f64>> = None;
                for &vi in &pcyc.verts {
                    let p = snapped[&vi];
                    let uv = project_uv_near(&face_surf, &p, prev.as_ref());
                    umin = umin.min(uv.x);
                    umax = umax.max(uv.x);
                    prev = Some(uv);
                }
                if umin.is_finite() {
                    patch_u_ranges.push((umin, umax));
                }
            }

            let mut pair_existing_vps: HashMap<usize, Point3<f64>> = HashMap::new();
            for &ri in &ring_indices {
                let cyc = &cycles[ri];
                let k = cyc.verts.len();
                if k < 3 || cyc.neighbors.is_empty() {
                    continue;
                }
                let nb = cyc.neighbors[0];
                if cyc.neighbors.iter().any(|&n| n != nb) {
                    continue;
                }
                let pmin = fi.min(nb);
                let pmax = fi.max(nb);
                let pts: Vec<Point3<f64>> = cyc
                    .verts
                    .iter()
                    .map(|&vi| {
                        snapped
                            .get(&vi)
                            .copied()
                            .unwrap_or_else(|| Point3::from(solid.vertices[vi]))
                    })
                    .collect();
                if let Some(vp) = ctx
                    .closed_edge_geo
                    .iter()
                    .find(|(_, _, fa, fb, ecurve, _, _)| {
                        *fa == pmin
                            && *fb == pmax
                            && [0, k / 3, (2 * k) / 3].iter().all(|&idx| {
                                curve_param_of_point(ecurve, &pts[idx])
                                    .map(|t| (ecurve.evaluate_d1(t).0 - pts[idx]).norm() < 0.25)
                                    .unwrap_or(false)
                            })
                    })
                    .and_then(|(_, vid, _, _, _, _, _)| ctx.topology.vertices.get(vid).map(|v| v.point))
                {
                    pair_existing_vps.insert(ri, vp);
                }
            }

            let mut ring_pair_chunks: Vec<[usize; 2]> = ring_v_pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| [p[0].1, p[1].1])
                .collect();
            if ring_pair_chunks.len() > 1 {
                ring_pair_chunks.sort_by_key(|&[ra, rb]| {
                    let constrained =
                        segment_face_cycle(&cycles[ra]).len() > 1 || segment_face_cycle(&cycles[rb]).len() > 1;
                    if constrained {
                        0u8
                    } else {
                        1u8
                    }
                });
            }

            let mut pair_failed = false;
            for [r0, r1] in ring_pair_chunks {
                let ch0 = segment_face_cycle(&cycles[r0]);
                let ch1 = segment_face_cycle(&cycles[r1]);
                let swap_rings = (ch1.len() > 1 && ch0.len() == 1)
                    || (ch0.len() == 1
                        && ch1.len() == 1
                        && pair_existing_vps.contains_key(&r1)
                        && !pair_existing_vps.contains_key(&r0));
                let (first_ring_idx, second_ring_idx) = if swap_rings { (r1, r0) } else { (r0, r1) };
                let first_cyc = &cycles[first_ring_idx];
                let second_cyc = &cycles[second_ring_idx];
                let first_ch = segment_face_cycle(first_cyc);
                let second_ch = segment_face_cycle(second_cyc);
                let preferred_first_pt = if first_ch.len() == 1 {
                    pair_existing_vps.get(&first_ring_idx).copied()
                } else {
                    None
                };

                let preferred_first_mv = choose_first_ring_seam_mv(
                    &face_surf,
                    &snapped,
                    &processed_faces,
                    &patch_u_ranges,
                    first_cyc,
                    &first_ch,
                    second_cyc,
                    &second_ch,
                );

                let (coedges_1, _uv1, vid_1, pt_1, _) = build_cycle_coedges(
                    &mut ctx,
                    fi,
                    &face_surf,
                    same_sense,
                    first_cyc,
                    preferred_first_mv,
                    preferred_first_pt,
                    preferred_first_mv,
                )?;

                let seam_u = face_surf.project_point_to_uv(pt_1).0;
                let mut rotate_second_mv: Option<usize> = None;
                let mut preferred_second_pt: Option<Point3<f64>> = None;
                if second_ch.len() == 1 {
                    let nb = second_cyc.neighbors[0];
                    if let ExactSurface3D::Plane { placement: pl } = &surfaces[nb] {
                        let gen_dir = match &face_surf {
                            ExactSurface3D::Cylindrical { placement: cyl, .. } => Some(cyl.axis_z),
                            ExactSurface3D::Conical { .. } => {
                                let (u1, v1) = face_surf.project_point_to_uv(pt_1);
                                let (_, _, dv, _) = face_surf.evaluate_d1(u1, v1);
                                let n = dv.norm();
                                if n > 1e-12 {
                                    Some(dv / n)
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        };
                        if let Some(dir) = gen_dir {
                            let denom = pl.axis_z.dot(&dir);
                            if denom.abs() > 1e-7 {
                                let t_hit = pl.axis_z.dot(&(pl.location - pt_1)) / denom;
                                preferred_second_pt = Some(pt_1 + dir * t_hit);
                            }
                        }
                    }
                    if preferred_second_pt.is_none() && !second_cyc.verts.is_empty() {
                        let mut vmin = f64::INFINITY;
                        let mut vmax = f64::NEG_INFINITY;
                        let mut vsum = 0.0;
                        for &mv in &second_cyc.verts {
                            let v = face_surf.project_point_to_uv(snapped[&mv]).1;
                            vmin = vmin.min(v);
                            vmax = vmax.max(v);
                            vsum += v;
                        }
                        if vmax - vmin < 0.05 {
                            let v_avg = vsum / (second_cyc.verts.len() as f64);
                            let (p2, _, _, _) = face_surf.evaluate_d1(seam_u, v_avg);
                            if p2.coords.iter().all(|c| c.is_finite()) {
                                preferred_second_pt = Some(p2);
                            }
                        }
                    }
                    if preferred_second_pt.is_none() {
                        let best_mv = second_cyc
                            .verts
                            .iter()
                            .copied()
                            .min_by(|&a, &b| {
                                let ua = unwrap_near(face_surf.project_point_to_uv(snapped[&a]).0, seam_u);
                                let ub = unwrap_near(face_surf.project_point_to_uv(snapped[&b]).0, seam_u);
                                (ua - seam_u)
                                    .abs()
                                    .partial_cmp(&(ub - seam_u).abs())
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                            .ok_or("empty second ring")?;
                        rotate_second_mv = Some(best_mv);
                    }
                } else {
                    let Some((mv, _)) = select_second_ring_match(
                        &face_surf,
                        &snapped,
                        &processed_faces,
                        second_cyc,
                        &second_ch,
                        seam_u,
                    ) else {
                        pair_failed = true;
                        break;
                    };
                    rotate_second_mv = Some(mv);
                }
                if pair_failed {
                    break;
                }

                let (coedges_2, _uv2, vid_2, pt_2, _) = build_cycle_coedges(
                    &mut ctx,
                    fi,
                    &face_surf,
                    same_sense,
                    second_cyc,
                    rotate_second_mv,
                    preferred_second_pt,
                    rotate_second_mv,
                )?;

                let seam_vec = pt_2 - pt_1;
                let seam_len = seam_vec.norm();
                if seam_len < 1e-6 || vid_1 == vid_2 {
                    return Err("analytic coalesce: degenerate periodic seam".into());
                }
                let u_seam_1 = face_surf.project_point_to_uv(pt_1).0;
                let u_seam_2 = unwrap_near(face_surf.project_point_to_uv(pt_2).0, u_seam_1);
                let du_seam = u_seam_2 - u_seam_1;
                let v_seam_1 = face_surf.project_point_to_uv(pt_1).1;
                let v_seam_2 = face_surf.project_point_to_uv(pt_2).1;

                let (seam_curve, t_seam_start, t_seam_end, is_helical_seam) = if du_seam.abs() <= 1e-4 {
                    (
                        ExactCurve3D::Line {
                            origin: pt_1,
                            dir: seam_vec / seam_len,
                        },
                        0.0,
                        seam_len,
                        false,
                    )
                } else {
                    let n_pts = 49usize;
                    let mut pts = Vec::with_capacity(n_pts);
                    for k in 0..n_pts {
                        let s = k as f64 / (n_pts - 1) as f64;
                        let u = u_seam_1 + du_seam * s;
                        let v = v_seam_1 + (v_seam_2 - v_seam_1) * s;
                        pts.push(face_surf.evaluate_d1(u, v).0);
                    }
                    let c = fit_bspline_edge_curve(&pts, false)
                        .ok_or_else(|| "analytic coalesce: failed geodesic periodic seam BSpline".to_string())?;
                    let (ts, te) = curve_param_range(&c);
                    (c, ts, te, true)
                };

                let seam_eid = *ctx.next_eid;
                *ctx.next_eid += 1;
                let seam_edge_obj = TopoEdge {
                    id: seam_eid,
                    start_vertex_id: vid_1,
                    end_vertex_id: vid_2,
                    curve_3d: seam_curve,
                    t_start: t_seam_start,
                    t_end: t_seam_end,
                    same_sense: true,
                    tolerance: 1e-6,
                    provenance_feature: solid.faces[fi].provenance_feature.clone(),
                };
                ctx.topology.edges.insert(seam_eid, seam_edge_obj.clone());

                let mut merged_coedges: Vec<(u32, bool)> = Vec::with_capacity(coedges_1.len() + coedges_2.len() + 2);
                let mut merged_pcurves: Vec<Option<ParametricCurve2D>> =
                    Vec::with_capacity(coedges_1.len() + coedges_2.len() + 2);
                let mut merged_uv_poly: Vec<Point2<f64>> = Vec::new();
                let mut u_cursor = u_seam_1;

                for &(eid, orient) in &coedges_1 {
                    let edge = &ctx.topology.edges[&eid];
                    let (pc, pts_uv) = synthesize_continuous_ring_pcurve(&face_surf, edge, orient, &mut u_cursor);
                    merged_coedges.push((eid, orient));
                    merged_pcurves.push(Some(pc));
                    merged_uv_poly.extend(pts_uv);
                }

                let make_seam_pcurve = |u_base: f64| -> ParametricCurve2D {
                    if !is_helical_seam {
                        let dv_seam = (v_seam_2 - v_seam_1) / seam_len;
                        ParametricCurve2D::Line2D {
                            origin: Point2::new(u_base, v_seam_1),
                            dir: Vector2::new(0.0, dv_seam),
                        }
                    } else {
                        let mut pc = crate::exact_brep::synthesize_pcurve_for_edge(&face_surf, &seam_edge_obj);
                        let p0 = pc.evaluate(t_seam_start);
                        let shift = u_base - p0.x;
                        shift_pcurve_u(&mut pc, shift);
                        pc
                    }
                };

                merged_coedges.push((seam_eid, true));
                merged_pcurves.push(Some(make_seam_pcurve(u_cursor)));
                merged_uv_poly.push(Point2::new(u_cursor, v_seam_1));
                u_cursor += du_seam;
                merged_uv_poly.push(Point2::new(u_cursor, v_seam_2));

                for &(eid, orient) in &coedges_2 {
                    let edge = &ctx.topology.edges[&eid];
                    let (pc, pts_uv) = synthesize_continuous_ring_pcurve(&face_surf, edge, orient, &mut u_cursor);
                    merged_coedges.push((eid, orient));
                    merged_pcurves.push(Some(pc));
                    merged_uv_poly.extend(pts_uv);
                }
                u_cursor -= du_seam;
                merged_coedges.push((seam_eid, false));
                merged_pcurves.push(Some(make_seam_pcurve(u_cursor)));
                merged_uv_poly.push(Point2::new(u_cursor + du_seam, v_seam_2));
                merged_uv_poly.push(Point2::new(u_cursor, v_seam_1));

                let hole_anchor = merged_uv_poly.first().copied().unwrap_or(Point2::origin());
                loop_specs.push((
                    LoopSpec {
                        coedges: merged_coedges,
                        is_outer: true,
                        uv_poly: merged_uv_poly,
                        hole_anchor,
                    },
                    Some(merged_pcurves),
                ));
                handled_rings.insert(r0);
                handled_rings.insert(r1);
            }
            if pair_failed {
                return Err("analytic coalesce: multi-chain sleeve rings lack aligned seam junction".into());
            }
        }

        for (ci, cyc) in cycles.iter().enumerate() {
            if handled_rings.contains(&ci) {
                continue;
            }
            let (coedges, uv_poly, _, _, is_outer) =
                build_cycle_coedges(&mut ctx, fi, &face_surf, same_sense, cyc, None, None, None)?;
            let loop_pcs = if u_periodic(&face_surf) && !coedges.is_empty() {
                let mut u_cursor = uv_poly.first().map(|p| p.x).unwrap_or(0.0);
                let mut pcs = Vec::with_capacity(coedges.len());
                for &(eid, orient) in &coedges {
                    let edge = &ctx.topology.edges[&eid];
                    let (pc, _) = synthesize_continuous_ring_pcurve(&face_surf, edge, orient, &mut u_cursor);
                    pcs.push(Some(pc));
                }
                Some(pcs)
            } else {
                None
            };
            let hole_anchor = uv_poly.first().copied().unwrap_or(Point2::origin());
            loop_specs.push((
                LoopSpec {
                    coedges,
                    is_outer,
                    uv_poly,
                    hole_anchor,
                },
                loop_pcs,
            ));
        }

        // Assign holes to outer loops; each group becomes one exact face.
        type OuterLoopWithPcurves = (LoopSpec, Option<Vec<Option<ParametricCurve2D>>>);
        let mut groups: Vec<(OuterLoopWithPcurves, Vec<OuterLoopWithPcurves>)> = loop_specs
            .iter()
            .filter(|(l, _)| l.is_outer)
            .map(|(l, pcs)| ((l.clone_spec(), pcs.clone()), Vec::new()))
            .collect();
        if groups.is_empty() {
            if std::env::var("AETHER_TRACE_EXACT").is_ok() {
                let areas: Vec<(bool, f64)> = loop_specs
                    .iter()
                    .map(|(l, _)| (l.is_outer, signed_area_uv(&l.uv_poly)))
                    .collect();
                eprintln!(
                    "[coalesce-diag] face {} ({:?}) same_sense={} rings={} cycles={} loops={:?}",
                    fi,
                    solid.faces[fi].surface,
                    same_sense,
                    ring_indices.len(),
                    cycles.len(),
                    areas
                );
            }
            return Err("analytic coalesce: face without outer loop".into());
        }
        for (hole, hole_pcs) in loop_specs.iter().filter(|(l, _)| !l.is_outer) {
            let align_hole_u = |shift: f64| -> OuterLoopWithPcurves {
                let mut spec = hole.clone_spec();
                let mut pcs = hole_pcs.clone();
                if shift.abs() > 1e-12 {
                    for p in &mut spec.uv_poly {
                        p.x += shift;
                    }
                    spec.hole_anchor.x += shift;
                    if let Some(vec_pcs) = &mut pcs {
                        for pc in vec_pcs.iter_mut().flatten() {
                            shift_pcurve_u(pc, shift);
                        }
                    }
                }
                (spec, pcs)
            };
            let mut assigned = false;
            if groups.len() == 1 {
                let shift = if u_periodic(&face_surf) && !groups[0].0 .0.uv_poly.is_empty() && !hole.uv_poly.is_empty()
                {
                    let o_min = groups[0].0 .0.uv_poly.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
                    let o_max = groups[0]
                        .0
                         .0
                        .uv_poly
                        .iter()
                        .map(|p| p.x)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let h_min = hole.uv_poly.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
                    let h_max = hole.uv_poly.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
                    let k_shift = ((0.5 * (o_min + o_max) - 0.5 * (h_min + h_max)) / std::f64::consts::TAU).round();
                    k_shift * std::f64::consts::TAU
                } else {
                    0.0
                };
                groups[0].1.push(align_hole_u(shift));
                assigned = true;
            } else {
                for g in &mut groups {
                    let hit_shift = if u_periodic(&face_surf) {
                        (-1..=1).find(|&shift| {
                            let pt = Point2::new(
                                hole.hole_anchor.x + (shift as f64) * std::f64::consts::TAU,
                                hole.hole_anchor.y,
                            );
                            point_in_poly_2d(pt, &g.0 .0.uv_poly)
                        })
                    } else if point_in_poly_2d(hole.hole_anchor, &g.0 .0.uv_poly) {
                        Some(0)
                    } else {
                        None
                    };
                    if let Some(shift_k) = hit_shift {
                        let aligned = align_hole_u((shift_k as f64) * std::f64::consts::TAU);
                        g.1.push(aligned);
                        assigned = true;
                        break;
                    }
                }
            }
            if !assigned {
                return Err("analytic coalesce: unassigned hole loop".into());
            }
        }
        for ((outer, outer_pcs), holes) in groups {
            let mut bounds = Vec::with_capacity(1 + holes.len());
            for (idx, (lp, lp_pcs)) in std::iter::once((&outer, &outer_pcs))
                .chain(holes.iter().map(|(h, hpcs)| (h, hpcs)))
                .enumerate()
            {
                let lid = next_lid;
                next_lid += 1;
                let coedges = lp
                    .coedges
                    .iter()
                    .enumerate()
                    .map(|(ci, &(edge_id, orientation))| {
                        let pc = lp_pcs.as_ref().and_then(|v| v.get(ci).cloned().flatten());
                        TopoOrientedCoEdge {
                            edge_id,
                            orientation,
                            pcurve_uv: pc,
                        }
                    })
                    .collect();
                bounds.push(TopoLoop {
                    id: lid,
                    is_outer_bound: idx == 0,
                    coedges,
                    orientation: true,
                });
            }
            let fid = next_fid;
            next_fid += 1;
            topology.faces.insert(
                fid,
                TopoAdvancedFace {
                    id: fid,
                    surface: face_surf.clone(),
                    same_sense,
                    bounds,
                    provenance_feature: solid.faces[fi].provenance_feature.clone(),
                    rgb_color: None,
                },
            );
            topology.outer_shell.face_ids.push(fid);
        }
        processed_faces.insert(fi);
    }

    if topology.faces.is_empty() {
        return Err("analytic coalesce: no faces produced".into());
    }
    topology.populate_missing_pcurves();
    // --- Validation gates ----------------------------------------------------------------
    topology
        .validate_closed_manifold()
        .map_err(|e| format!("analytic coalesce: closed-manifold check failed: {e}"))?;
    let worst = topology
        .validate_three_curve_consistency(1e-3)
        .map_err(|e| format!("analytic coalesce: three-curve consistency failed: {e}"))?;
    let _ = worst;
    // Independent geometric audit: tessellate and compare volume against the BSP result.
    let audited = tessellate_exact_brep_to_solid(&topology);
    if !audited.is_watertight {
        return Err("analytic coalesce: tessellated audit solid is not watertight".into());
    }
    let v_ref = solid.volume_mm3.abs().max(1e-6);
    let rel = (audited.volume_mm3.abs() - v_ref).abs() / v_ref;
    if rel > 0.02 {
        if std::env::var("AETHER_TRACE_EXACT").is_ok() {
            let (mesh_vol, _, _, _, _) = crate::brep::compute_mass_properties(&audited.vertices, &audited.faces);
            eprintln!(
                "[coalesce-diag] tag={} volume mismatch: audited={:.2} mesh_vol={:.2} ref={:.2} faces={}",
                name,
                audited.volume_mm3,
                mesh_vol,
                v_ref,
                topology.faces.len()
            );
        }
        return Err(format!(
            "analytic coalesce: volume audit failed ({:.3}% deviation)",
            rel * 100.0
        ));
    }
    Ok(topology)
}

/// Circular angular distance between `a` and `b` modulo `2*pi`.
fn ang_dist_mod_tau(a: f64, b: f64) -> f64 {
    let d = (a - b).abs().rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d)
}

/// Compute the unwrapped `u`-parameter span when walking `cyc` starting at `start_idx`.
fn cycle_unwrapped_u_span(
    surf: &ExactSurface3D,
    snapped: &HashMap<usize, Point3<f64>>,
    cyc: &FaceCycle,
    start_idx: usize,
) -> f64 {
    let m = cyc.verts.len();
    if m == 0 {
        return 0.0;
    }
    let u0 = surf.project_point_to_uv(snapped[&cyc.verts[start_idx]]).0;
    let mut prev_u = u0;
    let mut umin = u0;
    let mut umax = u0;
    for step in 1..=m {
        let vi = cyc.verts[(start_idx + step) % m];
        let u = unwrap_near(surf.project_point_to_uv(snapped[&vi]).0, prev_u);
        umin = umin.min(u);
        umax = umax.max(u);
        prev_u = u;
    }
    umax - umin
}

/// Minimum angular distance from `u` to any hole `[lo, hi]` interval in `patch_u_ranges`.
fn hole_u_clearance(u: f64, patch_u_ranges: &[(f64, f64)]) -> f64 {
    let mut min_clr = f64::INFINITY;
    for &(lo, hi) in patch_u_ranges {
        let uu = unwrap_near(u, 0.5 * (lo + hi));
        let clr = if uu < lo {
            lo - uu
        } else if uu > hi {
            uu - hi
        } else {
            0.0
        };
        min_clr = min_clr.min(clr);
    }
    min_clr
}

/// Check whether cycle vertex `v_idx` is a splittable interior vertex on an unprocessed neighbor.
fn is_splittable_interior_vertex(
    cyc: &FaceCycle,
    v_idx: usize,
    processed_faces: &std::collections::HashSet<usize>,
) -> bool {
    let n = cyc.verts.len();
    let nb = cyc.neighbors[v_idx];
    let prev_nb = cyc.neighbors[(v_idx + n - 1) % n];
    nb == prev_nb && !processed_faces.contains(&nb)
}

/// Select the closest eligible seam junction vertex on `second_cyc` within `0.25 rad` of
/// `target_u`, preferring interior vertices on unprocessed neighbors over chain corners.
fn select_second_ring_match(
    surf: &ExactSurface3D,
    snapped: &HashMap<usize, Point3<f64>>,
    processed_faces: &std::collections::HashSet<usize>,
    second_cyc: &FaceCycle,
    second_ch: &[(usize, usize)],
    target_u: f64,
) -> Option<(usize, f64)> {
    if second_ch.len() <= 1 {
        return Some((usize::MAX, 0.0));
    }
    let mut best_interior: Option<(usize, f64)> = None;
    for (idx, &mv) in second_cyc.verts.iter().enumerate() {
        if !is_splittable_interior_vertex(second_cyc, idx, processed_faces) {
            continue;
        }
        let u2 = unwrap_near(surf.project_point_to_uv(snapped[&mv]).0, target_u);
        let du = (u2 - target_u).abs();
        if du <= 0.25 && best_interior.is_none_or(|(_, bd)| du < bd) {
            best_interior = Some((mv, du));
        }
    }
    if best_interior.is_some() {
        return best_interior;
    }
    let mut best_corner: Option<(usize, f64)> = None;
    for &(s, _) in second_ch {
        let mv = second_cyc.verts[s];
        let u2 = unwrap_near(surf.project_point_to_uv(snapped[&mv]).0, target_u);
        let du = (u2 - target_u).abs();
        if du <= 0.25 && best_corner.is_none_or(|(_, bd)| du < bd) {
            best_corner = Some((mv, du));
        }
    }
    best_corner
}

/// Choose a deterministic seam start vertex on `first_cyc` outside patch holes whose cycle
/// walk stays within `2*pi`. On multi-chain rings, strictly-interior high-clearance vertices
/// are preferred over break corners so vertical seams never hug notch walls.
#[allow(clippy::too_many_arguments)]
fn choose_first_ring_seam_mv(
    surf: &ExactSurface3D,
    snapped: &HashMap<usize, Point3<f64>>,
    processed_faces: &std::collections::HashSet<usize>,
    patch_u_ranges: &[(f64, f64)],
    first_cyc: &FaceCycle,
    first_ch: &[(usize, usize)],
    second_cyc: &FaceCycle,
    second_ch: &[(usize, usize)],
) -> Option<usize> {
    if first_ch.len() > 1 {
        let mut break_corner_us: Vec<f64> = first_ch
            .iter()
            .map(|&(s, _)| {
                surf.project_point_to_uv(snapped[&first_cyc.verts[s]])
                    .0
                    .rem_euclid(std::f64::consts::TAU)
            })
            .collect();
        if second_ch.len() > 1 {
            for &(s, _) in second_ch {
                break_corner_us.push(
                    surf.project_point_to_uv(snapped[&second_cyc.verts[s]])
                        .0
                        .rem_euclid(std::f64::consts::TAU),
                );
            }
        }
        let mut best_key: Option<(bool, i64, f64, f64)> = None;
        let mut best_mv: Option<usize> = None;
        for idx in 0..first_cyc.verts.len() {
            if !is_splittable_interior_vertex(first_cyc, idx, processed_faces) {
                continue;
            }
            let mv = first_cyc.verts[idx];
            let u = surf
                .project_point_to_uv(snapped[&mv])
                .0
                .rem_euclid(std::f64::consts::TAU);
            let corner_clr = break_corner_us
                .iter()
                .map(|&cu| ang_dist_mod_tau(u, cu))
                .fold(f64::INFINITY, f64::min);
            let h_clr = hole_u_clearance(u, patch_u_ranges);
            if corner_clr < 0.03 || h_clr < 0.05 {
                continue;
            }
            let span = cycle_unwrapped_u_span(surf, snapped, first_cyc, idx);
            if span > std::f64::consts::TAU + 0.02 {
                continue;
            }
            let has_sec = select_second_ring_match(surf, snapped, processed_faces, second_cyc, second_ch, u).is_some();
            let clr_bucket = (corner_clr.min(h_clr) * 1e4).round() as i64;
            let better = best_key.is_none_or(|(b_sec, b_clr, b_span, b_u)| {
                (has_sec && !b_sec)
                    || (has_sec == b_sec
                        && (clr_bucket > b_clr
                            || (clr_bucket == b_clr
                                && (span + 1e-4 < b_span || ((span - b_span).abs() <= 1e-4 && u < b_u)))))
            });
            if better {
                best_key = Some((has_sec, clr_bucket, span, u));
                best_mv = Some(mv);
            }
        }
        if best_mv.is_some() {
            return best_mv;
        }
    }

    let mut preferred: Option<usize> = None;
    let mut best_span = f64::INFINITY;
    let mut best_u = f64::INFINITY;
    let consider =
        |v_idx: usize, is_corner: bool, best_span: &mut f64, best_u: &mut f64, preferred: &mut Option<usize>| {
            if !is_corner && !is_splittable_interior_vertex(first_cyc, v_idx, processed_faces) {
                return;
            }
            let mv = first_cyc.verts[v_idx];
            let u = surf
                .project_point_to_uv(snapped[&mv])
                .0
                .rem_euclid(std::f64::consts::TAU);
            if patch_u_ranges.iter().any(|&(lo, hi)| {
                let uu = unwrap_near(u, 0.5 * (lo + hi));
                uu >= lo - 0.05 && uu <= hi + 0.05
            }) {
                return;
            }
            let span = cycle_unwrapped_u_span(surf, snapped, first_cyc, v_idx);
            let fits_2pi = span <= std::f64::consts::TAU + 0.02;
            let best_fits_2pi = *best_span <= std::f64::consts::TAU + 0.02;
            if (fits_2pi && !best_fits_2pi)
                || (fits_2pi == best_fits_2pi
                    && (span + 1e-4 < *best_span || ((span - *best_span).abs() <= 1e-4 && u < *best_u)))
            {
                *best_span = span;
                *best_u = u;
                *preferred = Some(mv);
            }
        };
    if first_ch.len() > 1 {
        for &(s, _) in first_ch {
            consider(s, true, &mut best_span, &mut best_u, &mut preferred);
        }
    }
    if best_span > std::f64::consts::TAU + 0.02 {
        for idx in 0..first_cyc.verts.len() {
            consider(idx, false, &mut best_span, &mut best_u, &mut preferred);
        }
    }
    if preferred.is_none() && first_ch.len() > 1 {
        preferred = Some(first_cyc.verts[first_ch[0].0]);
    }
    preferred
}

/// Shift all `u` coordinates of a 2D pcurve by `shift`.
fn shift_pcurve_u(pc: &mut ParametricCurve2D, shift: f64) {
    if shift.abs() <= 1e-12 {
        return;
    }
    match pc {
        ParametricCurve2D::Line2D { origin, .. } => origin.x += shift,
        ParametricCurve2D::BSplineCurve2D { control_points, .. } => {
            for cp in control_points {
                cp.x += shift;
            }
        }
        _ => {}
    }
}

/// Synthesize a continuous `ParametricCurve2D` along `edge` in `surf`'s UV space starting near
/// `*u_cursor`, advancing `*u_cursor` to the exit `u` value.
fn synthesize_continuous_ring_pcurve(
    surf: &ExactSurface3D,
    edge: &TopoEdge,
    orientation: bool,
    u_cursor: &mut f64,
) -> (ParametricCurve2D, Vec<Point2<f64>>) {
    let t0 = edge.t_start;
    let t1 = edge.t_end;
    let t_enter = if orientation { t0 } else { t1 };
    let t_exit = if orientation { t1 } else { t0 };
    let samples = 49usize;
    let mut ts_trav = Vec::with_capacity(samples);
    let mut uvs_trav = Vec::with_capacity(samples);
    let mut prev_u = *u_cursor;
    for k in 0..samples {
        let s = k as f64 / (samples - 1) as f64;
        let t = t_enter + s * (t_exit - t_enter);
        let (p3, _) = edge.curve_3d.evaluate_d1(t);
        let (u_raw, v) = surf.project_point_to_uv(p3);
        let u = unwrap_near(u_raw, prev_u);
        prev_u = u;
        ts_trav.push(t);
        uvs_trav.push(Point2::new(u, v));
    }
    *u_cursor = prev_u;
    let mut ts = ts_trav.clone();
    let mut uvs = uvs_trav.clone();
    if !orientation {
        ts.reverse();
        uvs.reverse();
    }
    let pc = crate::exact_brep::interpolate_cubic_bspline_2d(&ts, &uvs);
    (pc, uvs_trav)
}

impl LoopSpec {
    fn clone_spec(&self) -> LoopSpec {
        LoopSpec {
            coedges: self.coedges.clone(),
            is_outer: self.is_outer,
            uv_poly: self.uv_poly.clone(),
            hole_anchor: self.hole_anchor,
        }
    }
}

fn signed_area_uv(poly: &[Point2<f64>]) -> f64 {
    if poly.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..poly.len() {
        let j = (i + 1) % poly.len();
        a += poly[i].x * poly[j].y - poly[j].x * poly[i].y;
    }
    0.5 * a
}

/// Geometric equality of two trimmed edge curves used to weld the two faces that share a mesh edge.
fn curve_geometry_matches(a: &ExactCurve3D, ts_a: f64, te_a: f64, b: &ExactCurve3D, ts_b: f64, te_b: f64) -> bool {
    if let (ExactCurve3D::Line { origin: oa, dir: da }, ExactCurve3D::Line { origin: ob, dir: db }) = (a, b) {
        if da.dot(db).abs() < 1.0 - 1e-6 {
            return false;
        }
        let rel = ob - oa;
        return (rel - da * rel.dot(da)).norm() < 1e-5;
    }
    let mut worst_fwd = 0.0f64;
    let mut worst_rev = 0.0f64;
    for k in 0..=8 {
        let f = k as f64 / 8.0;
        let pa = a.evaluate_d1(ts_a + (te_a - ts_a) * f).0;
        let pb_fwd = b.evaluate_d1(ts_b + (te_b - ts_b) * f).0;
        let pb_rev = b.evaluate_d1(te_b - (te_b - ts_b) * f).0;
        worst_fwd = worst_fwd.max((pa - pb_fwd).norm());
        worst_rev = worst_rev.max((pa - pb_rev).norm());
    }
    worst_fwd < 1e-3 || worst_rev < 1e-3
}
