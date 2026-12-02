use aether_contracts::ConstructiveOpKind;
use nalgebra::{Point2, Point3, Vector2, Vector3, Vector4};
use std::collections::{BTreeMap, HashMap};

use crate::brep::{boolean_brep_bsp, BRepSolid};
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

/// Compute exact analytical or 4D SSI intersection curve between two `ExactSurface3D` surfaces.
pub fn intersect_exact_surfaces(s1: &ExactSurface3D, s2: &ExactSurface3D) -> Option<SurfaceIntersectionCurve> {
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
            Some(SurfaceIntersectionCurve::LineSegment {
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
                Some(SurfaceIntersectionCurve::Circle {
                    placement: Axis2Placement3D::new(center, pl.axis_z, cyl.ref_direction_x),
                    radius: *radius,
                })
            } else if cos_ang > 1e-7 {
                // Oblique cut -> exact Ellipse
                let denom = pl.axis_z.dot(&cyl.axis_z);
                let t = pl.axis_z.dot(&(pl.location - cyl.location)) / denom;
                let center = cyl.location + cyl.axis_z * t;
                let major_dir = (cyl.axis_z - pl.axis_z * denom).normalize();
                Some(SurfaceIntersectionCurve::Ellipse {
                    placement: Axis2Placement3D::new(center, pl.axis_z, major_dir),
                    semi_axis_1: *radius / cos_ang,
                    semi_axis_2: *radius,
                })
            } else {
                None
            }
        }
        _ => {
            // General surface-surface intersection via 4D Moore-Penrose SSI tracer
            let ssi = SurfaceSurfaceIntersector::default();
            let mut best_q = Vector4::zeros();
            let mut best_d2 = f64::INFINITY;
            for iu in 0..=4 {
                for iv in 0..=4 {
                    let u = iu as f64 * 1.2;
                    let v = iv as f64 * 10.0;
                    let (p1, _, _, _) = s1.evaluate_d1(u, v);
                    let st = project_point_to_uv(s2, p1);
                    let (p2, _, _, _) = s2.evaluate_d1(st.x, st.y);
                    let d2 = (p1 - p2).norm_squared();
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_q = Vector4::new(u, v, st.x, st.y);
                    }
                }
            }
            if best_d2 > 25.0 {
                return None;
            }
            let branch = ssi.trace_branch_from_seed(s1, s2, best_q, 96).ok()?;
            if branch.points_3d.len() < 3 {
                return None;
            }
            let n = branch.points_3d.len();
            let unique_knots: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
            let mut mults = vec![1usize; n];
            mults[0] = 2;
            mults[n - 1] = 2;
            let curve_3d = ExactCurve3D::BSplineWithKnots {
                degree: 1,
                control_points: branch.points_3d,
                weights: None,
                unique_knots,
                knot_multiplicities: mults,
                is_closed: branch.is_closed_loop,
            };
            let pcurve_s1 = SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(&branch.params_uv_on_s1);
            let pcurve_s2 = SurfaceSurfaceIntersector::fit_pcurve_from_uv_points(&branch.params_st_on_s2);
            Some(SurfaceIntersectionCurve::BSpline {
                curve_3d: Box::new(curve_3d),
                pcurve_s1: Box::new(pcurve_s1),
                pcurve_s2: Box::new(pcurve_s2),
            })
        }
    }
}

pub fn is_pure_planar_exact_brep(brep: &ExactManifoldSolidBRep) -> bool {
    !brep.faces.is_empty()
        && brep
            .faces
            .values()
            .all(|f| matches!(f.surface, ExactSurface3D::Plane { .. }))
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
    if op == ConstructiveOpKind::BooleanSubtract && is_cylinder_inside_box_faces(base, tool) {
        return subtract_cylinder_from_exact_brep(base, tool, feature_tag);
    }
    if is_pure_planar_exact_brep(base) && is_pure_planar_exact_brep(tool) {
        let base_s = tessellate_exact_brep_to_solid(base);
        let tool_s = tessellate_exact_brep_to_solid(tool);
        let (res_s, ghost_s) = boolean_brep_bsp(&base_s, &tool_s, op, feature_tag, true)?;
        if let Some(exact_res) = coalesce_solid_to_exact_brep(&res_s, feature_tag) {
            let exact_ghost = ghost_s.and_then(|g| coalesce_solid_to_exact_brep(&g, &format!("{}_ghost", feature_tag)));
            return Ok((exact_res, exact_ghost));
        }
    }
    Err("Exact B-Rep direct boolean requires further trimming; delegate to hybrid kernel".into())
}

/// Detect whether `tool` is a cylindrical solid intersecting planar top/bottom or interior faces of `base`.
fn is_cylinder_inside_box_faces(base: &ExactManifoldSolidBRep, tool: &ExactManifoldSolidBRep) -> bool {
    let has_cyl = tool
        .faces
        .values()
        .any(|f| matches!(f.surface, ExactSurface3D::Cylindrical { .. }));
    let has_plane = base
        .faces
        .values()
        .any(|f| matches!(f.surface, ExactSurface3D::Plane { .. }));
    has_cyl && has_plane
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
    let mut cut_edges: Vec<(f64, u32, u32)> = Vec::new();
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
        cut_edges.push((cut.t_axis, eid, vid));
    }

    let cut_bot_edge = if cut_edges.len() >= 2 {
        z_lo = cut_edges.first().unwrap().0;
        Some((cut_edges.first().unwrap().1, cut_edges.first().unwrap().2))
    } else if (cut_edges[0].0 - z_lo).abs() < (z_hi - cut_edges[0].0).abs() {
        z_lo = cut_edges[0].0;
        Some((cut_edges[0].1, cut_edges[0].2))
    } else {
        None
    };
    let cut_top_edge = if cut_edges.len() >= 2 {
        z_hi = cut_edges.last().unwrap().0;
        Some((cut_edges.last().unwrap().1, cut_edges.last().unwrap().2))
    } else if cut_bot_edge.is_none() {
        z_hi = cut_edges[0].0;
        Some((cut_edges[0].1, cut_edges[0].2))
    } else {
        None
    };

    // Check whether this cylinder cleanly cross-intersects an existing cylindrical bore in `base` (T1.4!)
    if let (Some((eid_lo, v_lo)), Some((eid_hi, v_hi))) = (cut_bot_edge, cut_top_edge) {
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
    let (eid_bot, v_bot_id) = if let Some((e, v)) = cut_bot_edge {
        (e, Some(v))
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
        (eid, Some(vid))
    };

    let (eid_top, v_top_id) = if let Some((e, v)) = cut_top_edge {
        (e, Some(v))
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
        (eid, Some(vid))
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
                        orientation: true,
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
                        orientation: false,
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
        for (&(a, b), &cab) in &dir_counts {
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
                        ang(n1).partial_cmp(&ang(n2)).unwrap_or(std::cmp::Ordering::Equal)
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
        outer_list.sort_by(|a, b| a.abs_area.partial_cmp(&b.abs_area).unwrap_or(std::cmp::Ordering::Equal));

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
        let e1 = Vector2::new(p[0] - p_prev[0], p[1] - p_prev[1]);
        let e2 = Vector2::new(p_next[0] - p[0], p_next[1] - p[1]);
        let out1 = Vector2::new(e1.y, -e1.x);
        let out2 = Vector2::new(e2.y, -e2.x);
        let bis = (out1.try_normalize(1e-12).unwrap_or_default() + out2.try_normalize(1e-12).unwrap_or_default())
            .try_normalize(1e-12)
            .unwrap_or_default();

        let b = Point3::from(orig + x * p[0] + y * p[1]);
        let t =
            Point3::from(orig + x * (p[0] - bis.x * draft_offset) + y * (p[1] - bis.y * draft_offset) + z * distance);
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
