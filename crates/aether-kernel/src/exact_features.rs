use crate::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, ParametricCurve2D, TopoAdvancedFace,
    TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use crate::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_math::nurbs_math::{global_bspline_surface_interp, unique_knots_and_mults};
use nalgebra::{Isometry3, Point2, Point3, Rotation3, Translation3, Unit, UnitQuaternion, Vector2, Vector3};
use std::collections::BTreeMap;

use crate::brep::{
    build_brep_solid_from_polys, solid_to_csg_polys, stable_group_key_pub, AnalyticalSurface, BRepSolid, CsgPoly,
};

/// Displace one CCW polygon vertex inward so that **every adjacent edge moves inward by exactly
/// `offset` perpendicular to itself** (the exact Minkowski-erosion vertex of the corner).
///
/// The result is the intersection of the two inward-offset edge lines
///
/// `x · out_prev = p · out_prev - offset` and `x · out_next = p · out_next - offset`,
///
/// where `out_*` are the unit **outward** in-plane normals `(e.y, -e.x)` of the incoming and
/// outgoing edges. Both lines contribute, so the displaced vertex is `p - offset * n` with
/// `n · out_prev = n · out_next = 1`.
///
/// The naive alternative — walking the vertex along the corner bisector by `offset` (what
/// `extrude_polygon_brep` / `extrude_polygon_exact` used to do) — only moves each face inward by
/// `offset * sin(theta/2)`, i.e. `offset / sqrt(2)` at a 90 deg corner. That is exactly the A01
/// defect: a requested draft `alpha` measures `atan(tan(alpha) / sqrt(2))` (1.5 deg -> 1.0607 deg,
/// 2 deg -> 1.4142 deg).
///
/// Degenerate neighbours keep the previous behaviour (zero-length edge: the vertex does not move;
/// collinear neighbours: the shared normal is used). `offset == 0` returns `p` bit-identically, so
/// the `draft = 0` straight-extrusion path is unchanged.
pub fn inset_polygon_vertex_by_face_normals(p: [f64; 2], p_prev: [f64; 2], p_next: [f64; 2], offset: f64) -> [f64; 2] {
    if offset == 0.0 {
        return p;
    }
    let e1 = Vector2::new(p[0] - p_prev[0], p[1] - p_prev[1]);
    let e2 = Vector2::new(p_next[0] - p[0], p_next[1] - p[1]);
    let (Some(out1), Some(out2)) = (
        Vector2::new(e1.y, -e1.x).try_normalize(1e-12),
        Vector2::new(e2.y, -e2.x).try_normalize(1e-12),
    ) else {
        return p;
    };
    let det = out1.x * out2.y - out1.y * out2.x;
    let (nx, ny) = if det.abs() > 1e-9 {
        // Cramer's rule for `n · out1 = 1`, `n · out2 = 1`.
        ((out2.y - out1.y) / det, (out1.x - out2.x) / det)
    } else {
        // Collinear neighbours share one outward normal, so `n == out1` already satisfies both.
        (out1.x, out1.y)
    };
    [p[0] - offset * nx, p[1] - offset * ny]
}

/// Build an exact revolved solid (`Revolve`) around `axis_origin + t * axis_dir` by `angle_deg`.
/// Supports 360-deg full revolutions as well as partial sectoral revolutions with end caps!
pub fn revolve_profile_brep(
    profile_rz: &[[f64; 2]], // (radius_from_axis, axial_height)
    axis_origin: [f64; 3],
    axis_dir: [f64; 3],
    angle_deg: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if profile_rz.len() < 3 {
        return Err("Revolve requires at least 3 profile points".into());
    }
    let ax_z = Vector3::from(axis_dir).try_normalize(1e-12).unwrap_or(Vector3::z());
    let hint = if ax_z.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
    let ax_x = (hint - ax_z * hint.dot(&ax_z)).normalize();
    let ax_y = ax_z.cross(&ax_x).normalize();
    let orig = Vector3::from(axis_origin);

    let full_circle = (angle_deg.abs() - 360.0).abs() < 1e-3 || angle_deg.abs() >= 360.0;
    let total_rad = if full_circle {
        std::f64::consts::TAU
    } else {
        angle_deg.to_radians()
    };
    let segs = ((total_rad.abs() / std::f64::consts::TAU) * 40.0).round().max(8.0) as usize;

    // Ensure CCW winding in (r, z) plane so outward normal is right-handed
    let mut signed_a = 0.0;
    for i in 0..profile_rz.len() {
        let j = (i + 1) % profile_rz.len();
        signed_a += profile_rz[i][0] * profile_rz[j][1] - profile_rz[j][0] * profile_rz[i][1];
    }
    let mut prof = profile_rz.to_vec();
    if signed_a < 0.0 {
        prof.reverse();
    }

    let n_prof = prof.len();
    let mut rings: Vec<Vec<Vector3<f64>>> = Vec::with_capacity(segs + 1);
    for s in 0..=segs {
        let theta = total_rad * (s as f64 / segs as f64);
        let radial_dir = ax_x * theta.cos() + ax_y * theta.sin();
        let mut ring = Vec::with_capacity(n_prof);
        for &[r, z] in &prof {
            let r_safe = r.max(0.0);
            ring.push(orig + radial_dir * r_safe + ax_z * z);
        }
        rings.push(ring);
    }

    let mut polys = Vec::new();
    let loop_segs = segs;
    for s in 0..loop_segs {
        let s_next = if full_circle && s + 1 == segs { 0 } else { s + 1 };
        for i in 0..n_prof {
            let j = (i + 1) % n_prof;
            let p0 = rings[s][i];
            let p1 = rings[s][j];
            let p2 = rings[s_next][j];
            let p3 = rings[s_next][i];
            let cross = (p1 - p0).cross(&(p2 - p0));
            let verts = if (p0 - p3).norm_squared() < 1e-12 {
                let c_tri = (p2 - p0).cross(&(p1 - p0));
                if c_tri.norm_squared() < 1e-14 {
                    continue;
                }
                vec![p0, p2, p1]
            } else if (p1 - p2).norm_squared() < 1e-12 {
                let c_tri = (p3 - p0).cross(&(p1 - p0));
                if c_tri.norm_squared() < 1e-14 {
                    continue;
                }
                vec![p0, p3, p1]
            } else {
                if cross.norm_squared() < 1e-14 {
                    continue;
                }
                vec![p0, p3, p2, p1]
            };
            let n = (verts[1] - verts[0]).cross(&(verts[2] - verts[0])).normalize();
            let dr = (prof[j][0] - prof[i][0]).abs();
            let dz = (prof[j][1] - prof[i][1]).abs();
            let surf = if dr < 1e-6 {
                AnalyticalSurface::Cylinder {
                    origin: axis_origin,
                    axis: [ax_z.x, ax_z.y, ax_z.z],
                    radius: prof[i][0].max(0.0),
                }
            } else if dz < 1e-6 {
                AnalyticalSurface::Plane {
                    origin: [p0.x, p0.y, p0.z],
                    normal: [n.x, n.y, n.z],
                }
            } else {
                let (r0, z0) = (prof[i][0].max(0.0), prof[i][1]);
                let (r1, z1) = (prof[j][0].max(0.0), prof[j][1]);
                let (r_small, z_small, z_big) = if r0 < r1 { (r0, z0, z1) } else { (r1, z1, z0) };
                let cone_ax = if z_big > z_small { ax_z } else { -ax_z };
                let orig_v = Vector3::from(axis_origin) + ax_z * z_small;
                AnalyticalSurface::Cone {
                    origin: [orig_v.x, orig_v.y, orig_v.z],
                    axis: [cone_ax.x, cone_ax.y, cone_ax.z],
                    radius: r_small,
                    semi_angle_deg: dr.atan2(dz).to_degrees(),
                }
            };
            polys.push(CsgPoly {
                verts,
                normal: n,
                surface: surf.clone(),
                provenance_feature: feature_tag.to_string(),
                is_inner_cavity: false,
                group_key: stable_group_key_pub(feature_tag, &surf, (i as u64) + 10),
            });
        }
    }

    if !full_circle {
        // Ear-clip 2D profile in (r, z) so concave/C-channel sectoral caps triangulate cleanly!
        let cap_tris = ear_clip_rz_2d(&prof);
        let cap_sign = if total_rad >= 0.0 { 1.0 } else { -1.0 };
        let start_o = rings[0][0];
        let n0 = -ax_y * cap_sign;
        let s0 = AnalyticalSurface::Plane {
            origin: [start_o.x, start_o.y, start_o.z],
            normal: [n0.x, n0.y, n0.z],
        };
        let gk0 = stable_group_key_pub(feature_tag, &s0, 9001);
        let (sin_a, cos_a) = total_rad.sin_cos();
        let end_x = (ax_x * cos_a + ax_y * sin_a).normalize();
        let n1 = ax_z.cross(&end_x).normalize() * cap_sign;
        let end_o = rings[segs][0];
        let s1 = AnalyticalSurface::Plane {
            origin: [end_o.x, end_o.y, end_o.z],
            normal: [n1.x, n1.y, n1.z],
        };
        let gk1 = stable_group_key_pub(feature_tag, &s1, 9002);

        for &[ia, ib, ic] in &cap_tris {
            // Note: in (ax_x, ax_z) frame, ax_x x ax_z = -ax_y = n0 -> CCW in (r, z) has normal n0!
            let pa = rings[0][ia];
            let (pb, pc) = if total_rad >= 0.0 {
                (rings[0][ib], rings[0][ic])
            } else {
                (rings[0][ic], rings[0][ib])
            };
            let c0 = (pb - pa).cross(&(pc - pa));
            if c0.norm_squared() > 1e-14 {
                polys.push(CsgPoly {
                    verts: vec![pa, pb, pc],
                    normal: n0,
                    surface: s0.clone(),
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: gk0,
                });
            }
            let qa = rings[segs][ia];
            let (qb, qc) = if total_rad >= 0.0 {
                (rings[segs][ic], rings[segs][ib])
            } else {
                (rings[segs][ib], rings[segs][ic])
            };
            let c1 = (qb - qa).cross(&(qc - qa));
            if c1.norm_squared() > 1e-14 {
                polys.push(CsgPoly {
                    verts: vec![qa, qb, qc],
                    normal: n1,
                    surface: s1.clone(),
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: gk1,
                });
            }
        }
    }

    // Ensure strictly outward face orientation (signed volume > 0) regardless of CCW/CW input profile
    let mut vol6 = 0.0_f64;
    for p in &polys {
        if p.verts.len() >= 3 {
            let p0 = p.verts[0];
            for i in 1..(p.verts.len() - 1) {
                vol6 += p0.dot(&p.verts[i].cross(&p.verts[i + 1]));
            }
        }
    }
    if vol6 < 0.0 {
        for p in &mut polys {
            *p = p.flipped();
        }
    }

    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    // Exact Pappus analytical volume eliminates the 40-segment 0.41% polygonal chord bias.
    let mut pappus_acc = 0.0_f64;
    for i in 0..n_prof {
        let j = (i + 1) % n_prof;
        let r0 = prof[i][0].max(0.0);
        let z0 = prof[i][1];
        let r1 = prof[j][0].max(0.0);
        let z1 = prof[j][1];
        pappus_acc += (r0 * r0 + r0 * r1 + r1 * r1) * (z1 - z0);
    }
    let exact_pappus_vol = (total_rad.abs() / 6.0) * pappus_acc.abs();
    if solid.is_watertight && exact_pappus_vol > 1e-9 {
        solid.volume_mm3 = exact_pappus_vol;
    }
    if prof.iter().all(|p| p[0] > 1e-4) {
        if full_circle {
            if let Some(exact) = revolve_to_exact_brep(&prof, orig, ax_z, ax_x, feature_tag) {
                solid.exact_brep = Some(exact);
            }
        } else if total_rad > 1e-3 {
            if let Some(exact) = revolve_sector_to_exact_brep(&prof, orig, ax_z, ax_x, ax_y, total_rad, feature_tag) {
                solid.exact_brep = Some(exact);
            }
        }
    }
    Ok(solid)
}

fn revolve_sector_to_exact_brep(
    prof: &[[f64; 2]],
    orig: Vector3<f64>,
    ax_z: Vector3<f64>,
    ax_x: Vector3<f64>,
    ax_y: Vector3<f64>,
    total_rad: f64,
    feature_tag: &str,
) -> Option<ExactManifoldSolidBRep> {
    let n = prof.len();
    if n < 3 {
        return None;
    }
    let (sin_a, cos_a) = total_rad.sin_cos();
    let end_x = (ax_x * cos_a + ax_y * sin_a).normalize();
    let end_y = ax_z.cross(&end_x).normalize();

    let mut vertices = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut faces = BTreeMap::new();
    let mut face_ids = Vec::with_capacity(n + 2);

    // Vertices: 1..=n on start sector (theta=0), (n+1)..=2n on end sector (theta=total_rad)
    for (i, &[r, z]) in prof.iter().enumerate() {
        let vs_id = (i + 1) as u32;
        let ve_id = (n + i + 1) as u32;
        vertices.insert(
            vs_id,
            TopoVertex {
                id: vs_id,
                point: Point3::from(orig + ax_x * r + ax_z * z),
                tolerance: 1e-7,
            },
        );
        vertices.insert(
            ve_id,
            TopoVertex {
                id: ve_id,
                point: Point3::from(orig + end_x * r + ax_z * z),
                tolerance: 1e-7,
            },
        );
    }

    // Arc edges 1..=n: vs_id -> ve_id along Circle around ax_z
    for (i, &[r, z]) in prof.iter().enumerate() {
        let e_arc_id = (i + 1) as u32;
        edges.insert(
            e_arc_id,
            TopoEdge {
                id: e_arc_id,
                start_vertex_id: (i + 1) as u32,
                end_vertex_id: (n + i + 1) as u32,
                curve_3d: ExactCurve3D::Circle {
                    placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z), ax_z, ax_x),
                    radius: r,
                },
                t_start: 0.0,
                t_end: total_rad,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
    }

    // Start & end cap profile edges: (n+1)..=2n for theta=0, (2n+1)..=3n for theta=total_rad
    let mut start_cap_coedges = Vec::with_capacity(n);
    let mut end_cap_coedges = Vec::with_capacity(n);
    let mut next_fid = 1u32;
    let mut next_lid = 1u32;

    for i in 0..n {
        let j = (i + 1) % n;
        let [r0, z0] = prof[i];
        let [r1, z1] = prof[j];
        let dr = r1 - r0;
        let dz = z1 - z0;
        let len = (dr * dr + dz * dz).sqrt();
        if len < 1e-8 {
            return None;
        }

        let ps0 = vertices[&((i + 1) as u32)].point;
        let ps1 = vertices[&((j + 1) as u32)].point;
        let es_id = (n + i + 1) as u32;
        edges.insert(
            es_id,
            TopoEdge {
                id: es_id,
                start_vertex_id: (i + 1) as u32,
                end_vertex_id: (j + 1) as u32,
                curve_3d: ExactCurve3D::Line {
                    origin: ps0,
                    dir: (ps1 - ps0) / len,
                },
                t_start: 0.0,
                t_end: len,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        start_cap_coedges.push(TopoOrientedCoEdge {
            edge_id: es_id,
            orientation: true,
            pcurve_uv: None,
        });

        let pe0 = vertices[&((n + i + 1) as u32)].point;
        let pe1 = vertices[&((n + j + 1) as u32)].point;
        let ee_id = (2 * n + i + 1) as u32;
        edges.insert(
            ee_id,
            TopoEdge {
                id: ee_id,
                start_vertex_id: (n + i + 1) as u32,
                end_vertex_id: (n + j + 1) as u32,
                curve_3d: ExactCurve3D::Line {
                    origin: pe0,
                    dir: (pe1 - pe0) / len,
                },
                t_start: 0.0,
                t_end: len,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        end_cap_coedges.push(TopoOrientedCoEdge {
            edge_id: ee_id,
            orientation: false,
            pcurve_uv: None,
        });

        // Revolved side surface for edge i -> j
        let target_n = (ax_x * dz - ax_z * dr).normalize();
        let (surf, same_sense) = if dz.abs() < 1e-4 {
            let norm = if dr < 0.0 { ax_z } else { -ax_z };
            (
                ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z0), norm, ax_x),
                },
                true,
            )
        } else if dr.abs() < 1e-4 {
            let s = ExactSurface3D::Cylindrical {
                placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z0.min(z1)), ax_z, ax_x),
                radius: 0.5 * (r0 + r1),
            };
            let (_, _, _, sn) = s.evaluate_d1(0.0, 0.0);
            (s, sn.dot(&target_n) > 0.0)
        } else {
            let (r_small, z_small, z_big) = if r0 < r1 { (r0, z0, z1) } else { (r1, z1, z0) };
            let cone_ax = if z_big > z_small { ax_z } else { -ax_z };
            let alpha = (r0.max(r1) - r_small).atan2((z_big - z_small).abs());
            let s = ExactSurface3D::Conical {
                placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z_small), cone_ax, ax_x),
                radius: r_small,
                semi_angle_rad: alpha,
            };
            let (_, _, _, sn) = s.evaluate_d1(0.0, 0.0);
            (s, sn.dot(&target_n) > 0.0)
        };

        let fid = next_fid;
        next_fid += 1;
        let lid = next_lid;
        next_lid += 1;
        let arc_pc = |v_val: f64| -> Option<ParametricCurve2D> {
            match &surf {
                ExactSurface3D::Cylindrical { .. } | ExactSurface3D::Conical { .. } => {
                    Some(ParametricCurve2D::Line2D {
                        origin: Point2::new(0.0, v_val),
                        dir: Vector2::new(1.0, 0.0),
                    })
                }
                _ => None,
            }
        };
        let (pc_i, pc_j, pc_s, pc_e) = match &surf {
            ExactSurface3D::Cylindrical { placement, .. } | ExactSurface3D::Conical { placement, .. } => {
                let vi = (Point3::from(orig + ax_z * z0) - placement.location).dot(&placement.axis_z);
                let vj = (Point3::from(orig + ax_z * z1) - placement.location).dot(&placement.axis_z);
                let dv = (vj - vi) / len;
                (
                    arc_pc(vi),
                    arc_pc(vj),
                    Some(ParametricCurve2D::Line2D {
                        origin: Point2::new(0.0, vi),
                        dir: Vector2::new(0.0, dv),
                    }),
                    Some(ParametricCurve2D::Line2D {
                        origin: Point2::new(total_rad, vi),
                        dir: Vector2::new(0.0, dv),
                    }),
                )
            }
            _ => (None, None, None, None),
        };
        faces.insert(
            fid,
            TopoAdvancedFace {
                id: fid,
                surface: surf,
                same_sense,
                bounds: vec![TopoLoop {
                    id: lid,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: (i + 1) as u32,
                            orientation: true,
                            pcurve_uv: pc_i,
                        },
                        TopoOrientedCoEdge {
                            edge_id: ee_id,
                            orientation: true,
                            pcurve_uv: pc_e,
                        },
                        TopoOrientedCoEdge {
                            edge_id: (j + 1) as u32,
                            orientation: false,
                            pcurve_uv: pc_j,
                        },
                        TopoOrientedCoEdge {
                            edge_id: es_id,
                            orientation: false,
                            pcurve_uv: pc_s,
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
        face_ids.push(fid);
    }

    // Start cap (theta = 0, normal = -ax_y) & End cap (theta = total_rad, normal = +end_y)
    let f_start = next_fid;
    next_fid += 1;
    let l_start = next_lid;
    next_lid += 1;
    faces.insert(
        f_start,
        TopoAdvancedFace {
            id: f_start,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(orig), -ax_y, ax_x),
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: l_start,
                is_outer_bound: true,
                coedges: start_cap_coedges,
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(f_start);

    end_cap_coedges.reverse();
    let f_end = next_fid;
    let l_end = next_lid;
    faces.insert(
        f_end,
        TopoAdvancedFace {
            id: f_end,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(orig), end_y, end_x),
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: l_end,
                is_outer_bound: true,
                coedges: end_cap_coedges,
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(f_end);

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
    if exact.validate_euler_poincare(0).is_ok() {
        Some(exact)
    } else {
        None
    }
}

fn revolve_to_exact_brep(
    prof: &[[f64; 2]],
    orig: Vector3<f64>,
    ax_z: Vector3<f64>,
    ax_x: Vector3<f64>,
    feature_tag: &str,
) -> Option<ExactManifoldSolidBRep> {
    let n = prof.len();
    let mut vertices = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut faces = BTreeMap::new();
    let mut face_ids = Vec::with_capacity(n);

    for (i, &[r, z]) in prof.iter().enumerate() {
        let vid = (i + 1) as u32;
        vertices.insert(
            vid,
            TopoVertex {
                id: vid,
                point: Point3::from(orig + ax_x * r + ax_z * z),
                tolerance: 1e-7,
            },
        );
        edges.insert(
            vid,
            TopoEdge {
                id: vid,
                start_vertex_id: vid,
                end_vertex_id: vid,
                curve_3d: ExactCurve3D::Circle {
                    placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z), ax_z, ax_x),
                    radius: r,
                },
                t_start: 0.0,
                t_end: std::f64::consts::TAU,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
    }

    let mut next_eid = (n + 1) as u32;
    let mut next_lid = 1u32;

    for i in 0..n {
        let j = (i + 1) % n;
        let [r0, z0] = prof[i];
        let [r1, z1] = prof[j];
        let dr = r1 - r0;
        let dz = z1 - z0;
        if (dr * dr + dz * dz) < 1e-10 {
            continue;
        }
        let fid = (i + 1) as u32;
        let vi = (i + 1) as u32;
        let vj = (j + 1) as u32;
        let ei_ring = vi;
        let ej_ring = vj;

        if dz.abs() < 1e-4 {
            // Planar annular washer face (no meridian seam needed)
            let norm = if dr < 0.0 { ax_z } else { -ax_z };
            let (outer_eid, inner_eid) = if r0 > r1 {
                (ei_ring, ej_ring)
            } else {
                (ej_ring, ei_ring)
            };
            let outer_ori = dr < 0.0;
            let inner_ori = !outer_ori;
            let l1 = next_lid;
            next_lid += 1;
            let l2 = next_lid;
            next_lid += 1;
            faces.insert(
                fid,
                TopoAdvancedFace {
                    id: fid,
                    surface: ExactSurface3D::Plane {
                        placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z0), norm, ax_x),
                    },
                    same_sense: true,
                    bounds: vec![
                        TopoLoop {
                            id: l1,
                            is_outer_bound: true,
                            coedges: vec![TopoOrientedCoEdge {
                                edge_id: outer_eid,
                                orientation: outer_ori,
                                pcurve_uv: None,
                            }],
                            orientation: true,
                        },
                        TopoLoop {
                            id: l2,
                            is_outer_bound: false,
                            coedges: vec![TopoOrientedCoEdge {
                                edge_id: inner_eid,
                                orientation: inner_ori,
                                pcurve_uv: None,
                            }],
                            orientation: true,
                        },
                    ],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: None,
                },
            );
            face_ids.push(fid);
        } else {
            let p_a = Point3::from(orig + ax_x * r0 + ax_z * z0);
            let p_b = Point3::from(orig + ax_x * r1 + ax_z * z1);
            let seg = p_b - p_a;
            let len = seg.norm().max(1e-9);
            let e_seam = next_eid;
            next_eid += 1;
            edges.insert(
                e_seam,
                TopoEdge {
                    id: e_seam,
                    start_vertex_id: vi,
                    end_vertex_id: vj,
                    curve_3d: ExactCurve3D::Line {
                        origin: p_a,
                        dir: seg / len,
                    },
                    t_start: 0.0,
                    t_end: len,
                    same_sense: true,
                    tolerance: 1e-7,
                    provenance_feature: feature_tag.to_string(),
                },
            );

            // Outward normal in (r, z) for CCW ring is (+dz, -dr)
            let target_n = (ax_x * dz - ax_z * dr).normalize();
            let (surf, same_sense) = if dr.abs() < 1e-4 {
                let s = ExactSurface3D::Cylindrical {
                    placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z0.min(z1)), ax_z, ax_x),
                    radius: 0.5 * (r0 + r1),
                };
                let (_, _, _, sn) = s.evaluate_d1(0.0, 0.0);
                let ss = sn.dot(&target_n) > 0.0;
                (s, ss)
            } else {
                let (r_small, z_small, z_big) = if r0 < r1 { (r0, z0, z1) } else { (r1, z1, z0) };
                let cone_ax = if z_big > z_small { ax_z } else { -ax_z };
                let alpha = (r0.max(r1) - r_small).atan2((z_big - z_small).abs());
                let s = ExactSurface3D::Conical {
                    placement: Axis2Placement3D::new(Point3::from(orig + ax_z * z_small), cone_ax, ax_x),
                    radius: r_small,
                    semi_angle_rad: alpha,
                };
                let (_, _, _, sn) = s.evaluate_d1(0.0, 0.0);
                let ss = sn.dot(&target_n) > 0.0;
                (s, ss)
            };

            let lid = next_lid;
            next_lid += 1;
            let (vi, vj) = match &surf {
                ExactSurface3D::Cylindrical { placement, .. } | ExactSurface3D::Conical { placement, .. } => (
                    (Point3::from(orig + ax_z * z0) - placement.location).dot(&placement.axis_z),
                    (Point3::from(orig + ax_z * z1) - placement.location).dot(&placement.axis_z),
                ),
                _ => (0.0, 0.0),
            };
            let dv = (vj - vi) / len;
            faces.insert(
                fid,
                TopoAdvancedFace {
                    id: fid,
                    surface: surf,
                    same_sense,
                    bounds: vec![TopoLoop {
                        id: lid,
                        is_outer_bound: true,
                        coedges: vec![
                            TopoOrientedCoEdge {
                                edge_id: ei_ring,
                                orientation: true,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(0.0, vi),
                                    dir: Vector2::new(1.0, 0.0),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: e_seam,
                                orientation: true,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(std::f64::consts::TAU, vi),
                                    dir: Vector2::new(0.0, dv),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: ej_ring,
                                orientation: false,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(0.0, vj),
                                    dir: Vector2::new(1.0, 0.0),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: e_seam,
                                orientation: false,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(0.0, vi),
                                    dir: Vector2::new(0.0, dv),
                                }),
                            },
                        ],
                        orientation: true,
                    }],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: None,
                },
            );
            face_ids.push(fid);
        }
    }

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
    if exact.validate_euler_poincare(1).is_ok() {
        Some(exact)
    } else {
        None
    }
}

/// Build a closed watertight `BRepSolid` by sweeping a 2D closed profile along a 3D polyline path
/// using Rotation-Minimizing Frames (Bishop frames).
pub fn sweep_profile_brep(
    profile_2d: &[[f64; 2]],
    path_3d: &[[f64; 3]],
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if profile_2d.len() < 3 || path_3d.len() < 2 {
        return Err("Sweep requires >=3 profile points and >=2 path waypoints".into());
    }
    let mut ordered = profile_2d.to_vec();
    let mut sa = 0.0;
    for i in 0..ordered.len() {
        let j = (i + 1) % ordered.len();
        sa += ordered[i][0] * ordered[j][1] - ordered[j][0] * ordered[i][1];
    }
    if sa < 0.0 {
        ordered.reverse();
    }

    let pts: Vec<Vector3<f64>> = path_3d.iter().map(|p| Vector3::from(*p)).collect();
    let mut tangents = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        let t = if i == 0 {
            (pts[1] - pts[0]).normalize()
        } else if i + 1 == pts.len() {
            (pts[i] - pts[i - 1]).normalize()
        } else {
            ((pts[i + 1] - pts[i]).normalize() + (pts[i] - pts[i - 1]).normalize()).normalize()
        };
        tangents.push(t);
    }

    // Rotation-Minimizing Frame (Bishop frame) propagation
    let t0 = tangents[0];
    let hint = if t0.x.abs() < 0.9 { Vector3::x() } else { Vector3::y() };
    let mut cur_x = (hint - t0 * hint.dot(&t0)).normalize();
    let mut cur_y = t0.cross(&cur_x).normalize();

    let mut sections = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        if i > 0 {
            let rot = Rotation3::rotation_between(&tangents[i - 1], &tangents[i]).unwrap_or_else(Rotation3::identity);
            cur_x = (rot * cur_x).normalize();
            cur_y = tangents[i].cross(&cur_x).normalize();
        }
        let sec: Vec<Vector3<f64>> = ordered.iter().map(|&[u, v]| pts[i] + cur_x * u + cur_y * v).collect();
        sections.push(sec);
    }

    build_skinned_solid_from_sections(&sections, feature_tag)
}

fn resample_closed_ring(ring: &[[f64; 3]], target_count: usize) -> Vec<Vector3<f64>> {
    if ring.len() == target_count {
        return ring.iter().map(|p| Vector3::from(*p)).collect();
    }
    let pts: Vec<Vector3<f64>> = ring.iter().map(|p| Vector3::from(*p)).collect();
    let n = pts.len();
    let mut cum = Vec::with_capacity(n + 1);
    cum.push(0.0);
    for i in 0..n {
        let seg = (pts[(i + 1) % n] - pts[i]).norm();
        cum.push(cum[i] + seg);
    }
    let total = *cum.last().unwrap();
    if total < 1e-12 {
        return vec![pts[0]; target_count];
    }
    let mut out = Vec::with_capacity(target_count);
    for k in 0..target_count {
        let target_s = total * (k as f64 / target_count as f64);
        let mut idx = 0;
        while idx + 1 < n && cum[idx + 1] < target_s {
            idx += 1;
        }
        let seg_len = (cum[idx + 1] - cum[idx]).max(1e-12);
        let frac = ((target_s - cum[idx]) / seg_len).clamp(0.0, 1.0);
        let p_a = pts[idx];
        let p_b = pts[(idx + 1) % n];
        out.push(p_a + (p_b - p_a) * frac);
    }
    out
}

/// Build a closed watertight lofted solid across multiple 3D closed cross-section rings,
/// automatically resampling dissimilar section point counts when needed.
pub fn loft_sections_brep(sections: &[Vec<[f64; 3]>], feature_tag: &str) -> Result<BRepSolid, String> {
    if sections.len() < 2 {
        return Err("Loft requires at least 2 cross-sections".into());
    }
    if sections.iter().any(|s| s.len() < 3) {
        return Err("All loft sections must have at least 3 points".into());
    }
    let max_pts = sections.iter().map(|s| s.len()).max().unwrap_or(3);
    let uniform = sections.iter().all(|s| s.len() == max_pts);
    let target_pts = if uniform { max_pts } else { max_pts.max(16) };

    let vec_secs: Vec<Vec<Vector3<f64>>> = sections.iter().map(|s| resample_closed_ring(s, target_pts)).collect();
    let mut solid = build_skinned_solid_from_sections(&vec_secs, feature_tag)?;
    if let Some(exact) = loft_to_exact_nurbs_brep(&vec_secs, feature_tag) {
        let tex = tessellate_exact_brep_to_solid(&exact);
        if tex.is_watertight && tex.volume_mm3 > 1e-6 {
            solid.volume_mm3 = tex.volume_mm3;
        }
        solid.exact_brep = Some(exact);
    }
    Ok(solid)
}

fn is_ring_planar(ring: &[Vector3<f64>]) -> Option<(Point3<f64>, Vector3<f64>, Vector3<f64>)> {
    if ring.len() < 3 {
        return None;
    }
    let mut n = Vector3::zeros();
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    let unit_n = n.try_normalize(1e-10)?;
    let p0 = ring[0];
    let max_dev = ring.iter().map(|p| (p - p0).dot(&unit_n).abs()).fold(0.0_f64, f64::max);
    if max_dev > 0.2 {
        return None;
    }
    let x_dir = (ring[1] - p0).try_normalize(1e-10).unwrap_or_else(|| {
        if unit_n.x.abs() < 0.9 {
            Vector3::x()
        } else {
            Vector3::y()
        }
    });
    let x_ortho = (x_dir - unit_n * x_dir.dot(&unit_n)).try_normalize(1e-10)?;
    Some((Point3::from(p0), unit_n, x_ortho))
}

fn loft_to_exact_nurbs_brep(sections: &[Vec<Vector3<f64>>], feature_tag: &str) -> Option<ExactManifoldSolidBRep> {
    let n_sec = sections.len();
    if n_sec < 2 || sections[0].len() < 3 {
        return None;
    }
    let m_ring = sections[0].len();
    if sections.iter().any(|r| r.len() != m_ring) {
        return None;
    }

    let c0: Vector3<f64> = sections[0].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let c1: Vector3<f64> = sections[n_sec - 1].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let spine_dir = (c1 - c0).try_normalize(1e-12)?;
    let tang0 = (sections[1].iter().sum::<Vector3<f64>>() / (m_ring as f64) - c0)
        .try_normalize(1e-12)
        .unwrap_or(spine_dir);
    let tang1 = (c1 - sections[n_sec - 2].iter().sum::<Vector3<f64>>() / (m_ring as f64))
        .try_normalize(1e-12)
        .unwrap_or(spine_dir);

    let (_, n0_raw, _) = is_ring_planar(&sections[0])?;
    // Normalize orientation so ring winds CCW around n0 (opposite tang0)
    let mut norm_secs: Vec<Vec<Vector3<f64>>> = sections.to_vec();
    if n0_raw.dot(&tang0) > 0.0 {
        for r in &mut norm_secs {
            r.reverse();
        }
    }

    let (p0_cap, n0_chk, x0_cap) = is_ring_planar(&norm_secs[0])?;
    let (p1_cap, n1_chk, x1_cap) = is_ring_planar(&norm_secs[n_sec - 1])?;
    let n0 = if n0_chk.dot(&tang0) > 0.0 { -n0_chk } else { n0_chk };
    let n1 = if n1_chk.dot(&tang1) < 0.0 { -n1_chk } else { n1_chk };

    // Detect sharp corner creases (angle > ~75 deg) along ring
    let mut corners = Vec::new();
    for idx in 0..m_ring {
        let prev_idx = (idx + m_ring - 1) % m_ring;
        let next_idx = (idx + 1) % m_ring;
        let mut is_sharp = false;
        for s in &norm_secs {
            let e_in = (s[idx] - s[prev_idx]).try_normalize(1e-10);
            let e_out = (s[next_idx] - s[idx]).try_normalize(1e-10);
            if let (Some(a), Some(b)) = (e_in, e_out) {
                if a.dot(&b) < 0.25 {
                    is_sharp = true;
                    break;
                }
            }
        }
        if is_sharp {
            corners.push(idx);
        }
    }

    // Smooth closed shell path (<= 1 sharp corner)
    if corners.len() < 2 {
        if m_ring < 4 {
            return None;
        }
        let u_deg = (n_sec - 1).min(3);
        let mut pts_grid: Vec<Vec<Point3<f64>>> = norm_secs
            .iter()
            .map(|row| {
                let mut r: Vec<Point3<f64>> = row.iter().map(|v| Point3::from(*v)).collect();
                r.push(r[0]);
                r
            })
            .collect();
        let nv = pts_grid[0].len();
        let v_deg = (nv - 1).min(3);

        // Interpolate smooth NURBS surface through sections
        let nurbs = global_bspline_surface_interp(&pts_grid, u_deg, v_deg).ok()?;
        let (u_uk, u_mults) = unique_knots_and_mults(&nurbs.u_knots);
        let (v_uk, v_mults) = unique_knots_and_mults(&nurbs.v_knots);
        let mut surf = ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree: nurbs.u_degree,
            v_degree: nurbs.v_degree,
            control_points: nurbs.control_points.clone(),
            weights: None,
            u_unique_knots: u_uk.clone(),
            v_unique_knots: v_uk.clone(),
            u_multiplicities: u_mults.clone(),
            v_multiplicities: v_mults.clone(),
            u_closed: false,
            v_closed: false,
        };
        let mid_u_pt = surf.evaluate_d1(0.5, 0.0);
        let c_mid: Vector3<f64> = norm_secs[n_sec / 2].iter().sum::<Vector3<f64>>() / (m_ring as f64);
        if mid_u_pt.3.dot(&(mid_u_pt.0.coords - c_mid)) < 0.0 {
            for row in &mut pts_grid {
                row.reverse();
            }
            let nurbs_rev = global_bspline_surface_interp(&pts_grid, u_deg, v_deg).ok()?;
            let (u_uk2, u_m2) = unique_knots_and_mults(&nurbs_rev.u_knots);
            let (v_uk2, v_m2) = unique_knots_and_mults(&nurbs_rev.v_knots);
            surf = ExactSurface3D::BSplineSurfaceWithKnots {
                u_degree: nurbs_rev.u_degree,
                v_degree: nurbs_rev.v_degree,
                control_points: nurbs_rev.control_points.clone(),
                weights: None,
                u_unique_knots: u_uk2,
                v_unique_knots: v_uk2,
                u_multiplicities: u_m2,
                v_multiplicities: v_m2,
                u_closed: false,
                v_closed: false,
            };
        }

        let ctrl_pts = match &surf {
            ExactSurface3D::BSplineSurfaceWithKnots { control_points, .. } => control_points,
            _ => unreachable!(),
        };
        let (u_uk_f, u_mults_f, v_uk_f, v_mults_f) = match &surf {
            ExactSurface3D::BSplineSurfaceWithKnots {
                u_unique_knots,
                u_multiplicities,
                v_unique_knots,
                v_multiplicities,
                ..
            } => (
                u_unique_knots.clone(),
                u_multiplicities.clone(),
                v_unique_knots.clone(),
                v_multiplicities.clone(),
            ),
            _ => unreachable!(),
        };
        let (u0_l, u1_l) = (*u_uk_f.first().unwrap_or(&0.0), *u_uk_f.last().unwrap_or(&1.0));
        let (v0_l, v1_l) = (*v_uk_f.first().unwrap_or(&0.0), *v_uk_f.last().unwrap_or(&1.0));
        let _ = (u_mults, v_mults);

        let v_start_pt = ctrl_pts[0][0];
        let v_end_pt = ctrl_pts[n_sec - 1][0];
        let mut vertices = BTreeMap::new();
        vertices.insert(
            1,
            TopoVertex {
                id: 1,
                point: v_start_pt,
                tolerance: 1e-6,
            },
        );
        vertices.insert(
            2,
            TopoVertex {
                id: 2,
                point: v_end_pt,
                tolerance: 1e-6,
            },
        );

        let seam_cps: Vec<Point3<f64>> = ctrl_pts.iter().map(|r| r[0]).collect();
        let mut edges = BTreeMap::new();
        edges.insert(
            1,
            TopoEdge {
                id: 1,
                start_vertex_id: 1,
                end_vertex_id: 1,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: v_deg,
                    control_points: ctrl_pts[0].clone(),
                    weights: None,
                    unique_knots: v_uk_f.clone(),
                    knot_multiplicities: v_mults_f.clone(),
                    is_closed: false,
                },
                t_start: 0.0,
                t_end: 1.0,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: feature_tag.to_string(),
            },
        );
        edges.insert(
            2,
            TopoEdge {
                id: 2,
                start_vertex_id: 2,
                end_vertex_id: 2,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: v_deg,
                    control_points: ctrl_pts[n_sec - 1].clone(),
                    weights: None,
                    unique_knots: v_uk_f,
                    knot_multiplicities: v_mults_f,
                    is_closed: false,
                },
                t_start: 0.0,
                t_end: 1.0,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: feature_tag.to_string(),
            },
        );
        edges.insert(
            3,
            TopoEdge {
                id: 3,
                start_vertex_id: 1,
                end_vertex_id: 2,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: u_deg,
                    control_points: seam_cps,
                    weights: None,
                    unique_knots: u_uk_f,
                    knot_multiplicities: u_mults_f,
                    is_closed: false,
                },
                t_start: 0.0,
                t_end: 1.0,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: feature_tag.to_string(),
            },
        );

        let (e1_p0, e1_d1) = edges[&1].curve_3d.evaluate_d1(0.0);
        let cap0_ccw = (e1_p0.coords - c0).cross(&e1_d1).dot(&n0) > 0.0;
        let (e2_p0, e2_d1) = edges[&2].curve_3d.evaluate_d1(0.0);
        let cap1_ccw = (e2_p0.coords - c1).cross(&e2_d1).dot(&n1) > 0.0;
        let (e3_l_fwd, e3_l_rev) = if !cap0_ccw { (v1_l, v0_l) } else { (v0_l, v1_l) };

        let mut faces = BTreeMap::new();
        faces.insert(
            1,
            TopoAdvancedFace {
                id: 1,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(p0_cap, n0, x0_cap),
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: 1,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: 1,
                        orientation: cap0_ccw,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
        faces.insert(
            2,
            TopoAdvancedFace {
                id: 2,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(p1_cap, n1, x1_cap),
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: 2,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: 2,
                        orientation: cap1_ccw,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
        faces.insert(
            3,
            TopoAdvancedFace {
                id: 3,
                surface: surf,
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: 3,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: 1,
                            orientation: !cap0_ccw,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_l, v0_l),
                                dir: Vector2::new(0.0, v1_l - v0_l),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 3,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_l, e3_l_fwd),
                                dir: Vector2::new(u1_l - u0_l, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 2,
                            orientation: !cap1_ccw,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u1_l, v0_l),
                                dir: Vector2::new(0.0, v1_l - v0_l),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: 3,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_l, e3_l_rev),
                                dir: Vector2::new(u1_l - u0_l, 0.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );

        let exact = ExactManifoldSolidBRep {
            name: feature_tag.to_string(),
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
        };
        return if exact.validate_euler_poincare(0).is_ok() {
            Some(exact)
        } else {
            None
        };
    }

    // Crease-aware multi-panel B-Rep: split at K sharp corners -> exact Euler V=2K, E=3K, F=K+2!
    let k = corners.len();
    let mut vertices = BTreeMap::new();
    for (c_i, &r_idx) in corners.iter().enumerate() {
        vertices.insert(
            (c_i + 1) as u32,
            TopoVertex {
                id: (c_i + 1) as u32,
                point: Point3::from(norm_secs[0][r_idx]),
                tolerance: 1e-6,
            },
        );
        vertices.insert(
            (k + c_i + 1) as u32,
            TopoVertex {
                id: (k + c_i + 1) as u32,
                point: Point3::from(norm_secs[n_sec - 1][r_idx]),
                tolerance: 1e-6,
            },
        );
    }

    let u_deg = (n_sec - 1).clamp(1, 3);
    // Compute one shared U chord-length parameter vector from section centroids so every crease
    // panel shares identical u_knots and mathematically exact longitudinal seam edges!
    let sec_centroids: Vec<Point3<f64>> = norm_secs
        .iter()
        .map(|s| Point3::from(s.iter().sum::<Vector3<f64>>() / (m_ring as f64)))
        .collect();
    let shared_uk = aether_math::nurbs_math::chord_length_params(&sec_centroids);

    let mut edges = BTreeMap::new();
    let mut faces = BTreeMap::new();
    let mut cap0_coedges = Vec::with_capacity(k);
    let mut cap1_coedges = Vec::with_capacity(k);
    let mid_sec_c: Vector3<f64> = norm_secs[n_sec / 2].iter().sum::<Vector3<f64>>() / (m_ring as f64);

    for p in 0..k {
        let i0 = corners[p];
        let i1 = corners[(p + 1) % k];
        let p_next = (p + 1) % k;

        let mut span_indices = vec![i0];
        let mut cur = (i0 + 1) % m_ring;
        while cur != i1 {
            span_indices.push(cur);
            cur = (cur + 1) % m_ring;
        }
        span_indices.push(i1);

        let v_deg = (span_indices.len() - 1).clamp(1, 3);
        let grid: Vec<Vec<Point3<f64>>> = norm_secs
            .iter()
            .map(|row| span_indices.iter().map(|&idx| Point3::from(row[idx])).collect())
            .collect();
        let panel_surf =
            aether_math::nurbs_math::global_bspline_surface_interp_with_u_params(&grid, &shared_uk, u_deg, v_deg)
                .ok()?;
        let (u_uk, u_m) = unique_knots_and_mults(&panel_surf.u_knots);
        let (v_uk, v_m) = unique_knots_and_mults(&panel_surf.v_knots);

        // Longitudinal seam edge (c_i + 1) extracted directly from panel_surf j=0 control points
        // & shared u_knots -> guaranteed 10^-15 mm watertight match with BOTH adjacent panels!
        let seam_eid = (p + 1) as u32;
        edges.entry(seam_eid).or_insert_with(|| TopoEdge {
            id: seam_eid,
            start_vertex_id: (p + 1) as u32,
            end_vertex_id: (k + p + 1) as u32,
            curve_3d: ExactCurve3D::BSplineWithKnots {
                degree: panel_surf.u_degree,
                control_points: panel_surf.control_points.iter().map(|r| r[0]).collect(),
                weights: None,
                unique_knots: u_uk.clone(),
                knot_multiplicities: u_m.clone(),
                is_closed: false,
            },
            t_start: 0.0,
            t_end: 1.0,
            same_sense: true,
            tolerance: 1e-6,
            provenance_feature: feature_tag.to_string(),
        });

        let e_cap0_id = (k + p + 1) as u32;
        let e_cap1_id = (2 * k + p + 1) as u32;
        edges.insert(
            e_cap0_id,
            TopoEdge {
                id: e_cap0_id,
                start_vertex_id: (p + 1) as u32,
                end_vertex_id: (p_next + 1) as u32,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: panel_surf.v_degree,
                    control_points: panel_surf.control_points[0].clone(),
                    weights: None,
                    unique_knots: v_uk.clone(),
                    knot_multiplicities: v_m.clone(),
                    is_closed: false,
                },
                t_start: 0.0,
                t_end: 1.0,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: feature_tag.to_string(),
            },
        );
        edges.insert(
            e_cap1_id,
            TopoEdge {
                id: e_cap1_id,
                start_vertex_id: (k + p + 1) as u32,
                end_vertex_id: (k + p_next + 1) as u32,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: panel_surf.v_degree,
                    control_points: panel_surf.control_points[n_sec - 1].clone(),
                    weights: None,
                    unique_knots: v_uk.clone(),
                    knot_multiplicities: v_m.clone(),
                    is_closed: false,
                },
                t_start: 0.0,
                t_end: 1.0,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: feature_tag.to_string(),
            },
        );

        cap0_coedges.push(TopoOrientedCoEdge {
            edge_id: e_cap0_id,
            orientation: true,
            pcurve_uv: None,
        });
        cap1_coedges.push(TopoOrientedCoEdge {
            edge_id: e_cap1_id,
            orientation: false,
            pcurve_uv: None,
        });

        let (u0_p, u1_p) = (*u_uk.first().unwrap_or(&0.0), *u_uk.last().unwrap_or(&1.0));
        let (v0_p, v1_p) = (*v_uk.first().unwrap_or(&0.0), *v_uk.last().unwrap_or(&1.0));
        let lat_surf = ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree: panel_surf.u_degree,
            v_degree: panel_surf.v_degree,
            control_points: panel_surf.control_points,
            weights: None,
            u_unique_knots: u_uk,
            v_unique_knots: v_uk,
            u_multiplicities: u_m,
            v_multiplicities: v_m,
            u_closed: false,
            v_closed: false,
        };
        let (pt_mid, _, _, sn_mid) = lat_surf.evaluate_d1(0.5, 0.5);
        let lat_same_sense = sn_mid.dot(&(pt_mid.coords - mid_sec_c)) > 0.0;

        let lat_fid = (p + 3) as u32;
        faces.insert(
            lat_fid,
            TopoAdvancedFace {
                id: lat_fid,
                surface: lat_surf,
                same_sense: lat_same_sense,
                bounds: vec![TopoLoop {
                    id: lat_fid,
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: (p + 1) as u32,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_p, v0_p),
                                dir: Vector2::new(u1_p - u0_p, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_cap1_id,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u1_p, v0_p),
                                dir: Vector2::new(0.0, v1_p - v0_p),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: (p_next + 1) as u32,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_p, v1_p),
                                dir: Vector2::new(u1_p - u0_p, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_cap0_id,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_p, v0_p),
                                dir: Vector2::new(0.0, v1_p - v0_p),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
    }

    // Check cap loop orientation against n0 & n1 so cap normals strictly point outward
    let (c0_p, c0_d) = edges[&((k + 1) as u32)].curve_3d.evaluate_d1(0.5);
    let cap0_same_sense = (c0_p.coords - c0).cross(&c0_d).dot(&n0) > 0.0;
    let (c1_p, c1_d) = edges[&((2 * k + 1) as u32)].curve_3d.evaluate_d1(0.5);
    let cap1_same_sense = (c1_p.coords - c1).cross(&(-c1_d)).dot(&n1) > 0.0;

    cap1_coedges.reverse();
    faces.insert(
        1,
        TopoAdvancedFace {
            id: 1,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(p0_cap, n0, x0_cap),
            },
            same_sense: cap0_same_sense,
            bounds: vec![TopoLoop {
                id: 1,
                is_outer_bound: true,
                coedges: cap0_coedges,
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    faces.insert(
        2,
        TopoAdvancedFace {
            id: 2,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(p1_cap, n1, x1_cap),
            },
            same_sense: cap1_same_sense,
            bounds: vec![TopoLoop {
                id: 2,
                is_outer_bound: true,
                coedges: cap1_coedges,
                orientation: true,
            }],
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
    if exact.validate_euler_poincare(0).is_ok() {
        Some(exact)
    } else {
        None
    }
}

fn build_skinned_solid_from_sections(sections: &[Vec<Vector3<f64>>], feature_tag: &str) -> Result<BRepSolid, String> {
    let n_sec = sections.len();
    let n_pts = sections[0].len();
    // Ensure cross-section rings wind CCW around +tang0 (matching loft_to_exact_nurbs_brep)
    let mut norm_secs = sections.to_vec();
    let c0: Vector3<f64> = norm_secs[0].iter().sum::<Vector3<f64>>() / (n_pts as f64);
    let c1: Vector3<f64> = norm_secs[1].iter().sum::<Vector3<f64>>() / (n_pts as f64);
    let tang0 = (c1 - c0).try_normalize(1e-12);
    if let (Some((_, n0_raw, _)), Some(t0)) = (is_ring_planar(&norm_secs[0]), tang0) {
        if n0_raw.dot(&t0) < 0.0 {
            for r in &mut norm_secs {
                r.reverse();
            }
        }
    }
    let sections = &norm_secs;
    let mut polys = Vec::new();

    // Start cap (reversed winding)
    let mut start_cap = sections[0].clone();
    start_cap.reverse();
    let n_start = (start_cap[1] - start_cap[0])
        .cross(&(start_cap[2] - start_cap[0]))
        .try_normalize(1e-12)
        .unwrap_or(-Vector3::z());
    let s_start = AnalyticalSurface::Plane {
        origin: [start_cap[0].x, start_cap[0].y, start_cap[0].z],
        normal: [n_start.x, n_start.y, n_start.z],
    };
    polys.push(CsgPoly {
        verts: start_cap,
        normal: n_start,
        surface: s_start.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key_pub(feature_tag, &s_start, 1),
    });

    // End cap
    let end_cap = sections[n_sec - 1].clone();
    let n_end = (end_cap[1] - end_cap[0])
        .cross(&(end_cap[2] - end_cap[0]))
        .try_normalize(1e-12)
        .unwrap_or(Vector3::z());
    let s_end = AnalyticalSurface::Plane {
        origin: [end_cap[0].x, end_cap[0].y, end_cap[0].z],
        normal: [n_end.x, n_end.y, n_end.z],
    };
    polys.push(CsgPoly {
        verts: end_cap,
        normal: n_end,
        surface: s_end.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key_pub(feature_tag, &s_end, 2),
    });

    // Planar triangles between consecutive sections (avoids non-planar twisted quad BSP artifacts!)
    for s in 0..(n_sec - 1) {
        for i in 0..n_pts {
            let j = (i + 1) % n_pts;
            let p0 = sections[s][i];
            let p1 = sections[s][j];
            let p2 = sections[s + 1][j];
            let p3 = sections[s + 1][i];
            let surf = AnalyticalSurface::NurbsPatch;
            let cr1 = (p1 - p0).cross(&(p2 - p0));
            if cr1.norm_squared() > 1e-14 {
                polys.push(CsgPoly {
                    verts: vec![p0, p1, p2],
                    normal: cr1.normalize(),
                    surface: surf.clone(),
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: 1000 + i as u64,
                });
            }
            let cr2 = (p2 - p0).cross(&(p3 - p0));
            if cr2.norm_squared() > 1e-14 {
                polys.push(CsgPoly {
                    verts: vec![p0, p2, p3],
                    normal: cr2.normalize(),
                    surface: surf,
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: 1000 + i as u64,
                });
            }
        }
    }

    Ok(build_brep_solid_from_polys(feature_tag, polys))
}

fn ear_clip_rz_2d(pts: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut rem: Vec<(usize, [f64; 2])> = pts.iter().enumerate().map(|(i, &p)| (i, p)).collect();
    let mut tris = Vec::new();
    let max_iters = rem.len() * 2 + 32;
    let mut guard = 0usize;
    while rem.len() > 3 && guard < max_iters {
        guard += 1;
        let m = rem.len();
        let mut ear = None;
        for i in 0..m {
            let ip = (i + m - 1) % m;
            let inx = (i + 1) % m;
            let a = rem[ip].1;
            let b = rem[i].1;
            let c = rem[inx].1;
            if cross(a, b, c) <= 1e-11 {
                continue;
            }
            let mut blocked = false;
            for (k, item) in rem.iter().enumerate() {
                if k == ip || k == i || k == inx {
                    continue;
                }
                let p = item.1;
                if cross(a, b, p) >= -1e-11 && cross(b, c, p) >= -1e-11 && cross(c, a, p) >= -1e-11 {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                ear = Some((ip, i, inx));
                break;
            }
        }
        if let Some((ip, i, inx)) = ear {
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

/// Mirror a `BRepSolid` across a plane `(plane_origin, plane_normal)` and preserve outward winding.
pub fn mirror_brep_solid(
    solid: &BRepSolid,
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
    feature_tag: &str,
) -> BRepSolid {
    let o = Vector3::from(plane_origin);
    let n = Vector3::from(plane_normal).try_normalize(1e-12).unwrap_or(Vector3::x());
    let reflect = |v: Vector3<f64>| -> Vector3<f64> { v - n * (2.0 * (v - o).dot(&n)) };

    let polys: Vec<CsgPoly> = solid_to_csg_polys(solid)
        .into_iter()
        .map(|mut p| {
            p.verts = p.verts.into_iter().map(reflect).collect();
            p.verts.reverse(); // Reflection reverses orientation -> reverse vertex order to restore outward normal
            p.normal = reflect(p.normal + o) - o;
            p.provenance_feature = feature_tag.to_string();
            p
        })
        .collect();

    build_brep_solid_from_polys(feature_tag, polys)
}

/// Translate a `BRepSolid` by `[dx, dy, dz]` while preserving its analytical `ExactManifoldSolidBRep`.
pub fn translate_brep_solid(solid: &BRepSolid, delta: [f64; 3], feature_tag: &str) -> BRepSolid {
    let d = Vector3::from(delta);
    let polys: Vec<CsgPoly> = solid_to_csg_polys(solid)
        .into_iter()
        .map(|mut p| {
            p.verts = p.verts.into_iter().map(|v| v + d).collect();
            p.surface = match &p.surface {
                AnalyticalSurface::Plane { origin, normal } => AnalyticalSurface::Plane {
                    origin: [origin[0] + delta[0], origin[1] + delta[1], origin[2] + delta[2]],
                    normal: *normal,
                },
                AnalyticalSurface::Cylinder { origin, axis, radius } => AnalyticalSurface::Cylinder {
                    origin: [origin[0] + delta[0], origin[1] + delta[1], origin[2] + delta[2]],
                    axis: *axis,
                    radius: *radius,
                },
                AnalyticalSurface::Cone {
                    origin,
                    axis,
                    radius,
                    semi_angle_deg,
                } => AnalyticalSurface::Cone {
                    origin: [origin[0] + delta[0], origin[1] + delta[1], origin[2] + delta[2]],
                    axis: *axis,
                    radius: *radius,
                    semi_angle_deg: *semi_angle_deg,
                },
                AnalyticalSurface::Sphere { center, radius } => AnalyticalSurface::Sphere {
                    center: [center[0] + delta[0], center[1] + delta[1], center[2] + delta[2]],
                    radius: *radius,
                },
                AnalyticalSurface::Torus {
                    center,
                    axis,
                    major_radius,
                    minor_radius,
                } => AnalyticalSurface::Torus {
                    center: [center[0] + delta[0], center[1] + delta[1], center[2] + delta[2]],
                    axis: *axis,
                    major_radius: *major_radius,
                    minor_radius: *minor_radius,
                },
                AnalyticalSurface::NurbsPatch => AnalyticalSurface::NurbsPatch,
            };
            p.provenance_feature = feature_tag.to_string();
            p
        })
        .collect();
    let mut out = build_brep_solid_from_polys(feature_tag, polys);
    out.exact_brep = solid.exact_brep.as_ref().map(|eb| eb.translated(delta));
    out
}

/// Apply a proper rigid `Isometry3` (rotation + translation) to a `BRepSolid` while preserving `exact_brep`.
pub fn transform_brep_solid(solid: &BRepSolid, iso: &Isometry3<f64>, feature_tag: &str) -> BRepSolid {
    let xform_pt = |a: [f64; 3]| -> [f64; 3] {
        let p = iso.transform_point(&Point3::from(a));
        [p.x, p.y, p.z]
    };
    let xform_dir = |a: [f64; 3]| -> [f64; 3] {
        let v = iso.rotation * Vector3::from(a);
        [v.x, v.y, v.z]
    };
    let polys: Vec<CsgPoly> = solid_to_csg_polys(solid)
        .into_iter()
        .map(|mut p| {
            p.verts = p
                .verts
                .into_iter()
                .map(|v| iso.transform_point(&Point3::from(v)).coords)
                .collect();
            p.normal = iso.rotation * p.normal;
            p.surface = match &p.surface {
                AnalyticalSurface::Plane { origin, normal } => AnalyticalSurface::Plane {
                    origin: xform_pt(*origin),
                    normal: xform_dir(*normal),
                },
                AnalyticalSurface::Cylinder { origin, axis, radius } => AnalyticalSurface::Cylinder {
                    origin: xform_pt(*origin),
                    axis: xform_dir(*axis),
                    radius: *radius,
                },
                AnalyticalSurface::Cone {
                    origin,
                    axis,
                    radius,
                    semi_angle_deg,
                } => AnalyticalSurface::Cone {
                    origin: xform_pt(*origin),
                    axis: xform_dir(*axis),
                    radius: *radius,
                    semi_angle_deg: *semi_angle_deg,
                },
                AnalyticalSurface::Sphere { center, radius } => AnalyticalSurface::Sphere {
                    center: xform_pt(*center),
                    radius: *radius,
                },
                AnalyticalSurface::Torus {
                    center,
                    axis,
                    major_radius,
                    minor_radius,
                } => AnalyticalSurface::Torus {
                    center: xform_pt(*center),
                    axis: xform_dir(*axis),
                    major_radius: *major_radius,
                    minor_radius: *minor_radius,
                },
                AnalyticalSurface::NurbsPatch => AnalyticalSurface::NurbsPatch,
            };
            p.provenance_feature = feature_tag.to_string();
            p
        })
        .collect();
    let mut out = build_brep_solid_from_polys(feature_tag, polys);
    out.exact_brep = solid.exact_brep.as_ref().map(|eb| eb.transformed_isometry(iso));
    out
}

/// Rotate a `BRepSolid` about `axis` through the world origin by `angle_deg` **degrees**
/// (right-hand rule) — contract v3.2, D11 #21.
///
/// Rotation is a proper isometry, so the analytical `ExactManifoldSolidBRep` is preserved exactly
/// through [`transform_brep_solid`]; the volume/bbox/centroid are recomputed from the rotated
/// polygons by `build_brep_solid_from_polys` (the measured volume of a rotated solid equals the
/// original within floating-point rounding, not within a modelling tolerance).
pub fn rotate_brep_solid(
    solid: &BRepSolid,
    axis: [f64; 3],
    angle_deg: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if !axis.iter().all(|c| c.is_finite()) {
        return Err(format!("rotate_brep_solid: axis {axis:?} must be finite"));
    }
    if !angle_deg.is_finite() {
        return Err(format!("rotate_brep_solid: angle_deg {angle_deg} must be finite"));
    }
    let raw_axis = Vector3::from(axis);
    if raw_axis.norm_squared() <= 1e-24 {
        return Err(format!(
            "rotate_brep_solid: axis {axis:?} is zero-length; a rotation axis must be a non-zero direction"
        ));
    }
    let rotation = UnitQuaternion::from_axis_angle(&Unit::new_normalize(raw_axis), angle_deg.to_radians());
    let iso = Isometry3::from_parts(Translation3::identity(), rotation);
    Ok(transform_brep_solid(solid, &iso, feature_tag))
}

/// Uniformly scale a `BRepSolid` about the **world origin** by `factor` (`> 0`) — contract v3.2,
/// D11 #22.
///
/// Every polygon vertex and every analytical surface parameter scales with the factor (plane
/// origins, cylinder/cone/sphere/torus radii — the semi-angle of a cone and all normals/axes are
/// scale-invariant under a uniform scale), so the bbox scales by `factor`, the volume and mass by
/// `factor^3` and the surface area by `factor^2`.
///
/// Unlike [`transform_brep_solid`] (a proper isometry), a uniform scale cannot preserve an
/// `ExactManifoldSolidBRep` faithfully without rewriting its pcurves / NURBS parameterisations, so
/// the scaled solid carries **no** analytical B-Rep: STEP export then writes a `FACETED_BREP`
/// instead of claiming the original analytic surfaces (contract D17 representation honesty). The
/// exact planar faces are still exact in the polyhedral B-Rep.
pub fn scale_brep_solid(solid: &BRepSolid, factor: f64, feature_tag: &str) -> Result<BRepSolid, String> {
    if !factor.is_finite() || factor <= 0.0 {
        return Err(format!(
            "scale_brep_solid: factor must be a finite positive dimensionless number, got {factor}; \
             a zero/negative factor would build a degenerate or mirrored solid"
        ));
    }
    let scaled_point = |p: [f64; 3]| [p[0] * factor, p[1] * factor, p[2] * factor];
    let polys: Vec<CsgPoly> = solid_to_csg_polys(solid)
        .into_iter()
        .map(|mut p| {
            p.verts = p.verts.into_iter().map(|v| v * factor).collect();
            p.surface = match &p.surface {
                AnalyticalSurface::Plane { origin, normal } => AnalyticalSurface::Plane {
                    origin: scaled_point(*origin),
                    normal: *normal,
                },
                AnalyticalSurface::Cylinder { origin, axis, radius } => AnalyticalSurface::Cylinder {
                    origin: scaled_point(*origin),
                    axis: *axis,
                    radius: *radius * factor,
                },
                AnalyticalSurface::Cone {
                    origin,
                    axis,
                    radius,
                    semi_angle_deg,
                } => AnalyticalSurface::Cone {
                    origin: scaled_point(*origin),
                    axis: *axis,
                    radius: *radius * factor,
                    semi_angle_deg: *semi_angle_deg,
                },
                AnalyticalSurface::Sphere { center, radius } => AnalyticalSurface::Sphere {
                    center: scaled_point(*center),
                    radius: *radius * factor,
                },
                AnalyticalSurface::Torus {
                    center,
                    axis,
                    major_radius,
                    minor_radius,
                } => AnalyticalSurface::Torus {
                    center: scaled_point(*center),
                    axis: *axis,
                    major_radius: *major_radius * factor,
                    minor_radius: *minor_radius * factor,
                },
                AnalyticalSurface::NurbsPatch => AnalyticalSurface::NurbsPatch,
            };
            p.provenance_feature = feature_tag.to_string();
            p
        })
        .collect();
    let mut out = build_brep_solid_from_polys(feature_tag, polys);
    // Representation honesty (contract D17, v3.2 §7): never hand back the *unscaled* analytic
    // B-Rep under a scaled solid.
    out.exact_brep = None;
    Ok(out)
}

/// Promote a closed `ExactManifoldSolidBRep` directly via `tessellate_exact_brep_to_solid`.
pub fn solid_from_exact_brep(exact: &ExactManifoldSolidBRep) -> BRepSolid {
    tessellate_exact_brep_to_solid(exact)
}
