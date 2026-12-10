use aether_contracts::ConstructiveOpKind;
use aether_math::nurbs_math::{global_bspline_surface_interp, unique_knots_and_mults};
use nalgebra::{Point2, Point3, Vector2, Vector3};
use std::collections::BTreeMap;

use crate::brep::{
    boolean_brep_fast, build_brep_solid_from_polys, make_cylinder_brep, stable_group_key_pub, AnalyticalSurface,
    BRepSolid, CsgPoly,
};
use crate::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, ParametricCurve2D, TopoAdvancedFace,
    TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use crate::exact_features::{loft_sections_brep, revolve_profile_brep};

fn cross2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn segs_cross2d(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let d1 = cross2d(c, d, a);
    let d2 = cross2d(c, d, b);
    let d3 = cross2d(a, b, c);
    let d4 = cross2d(a, b, d);
    ((d1 > 1e-10 && d2 < -1e-10) || (d1 < -1e-10 && d2 > 1e-10))
        && ((d3 > 1e-10 && d4 < -1e-10) || (d3 < -1e-10 && d4 > 1e-10))
}

fn pt_in_ring2d(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = ring.len();
    for i in 0..n {
        let a = ring[i];
        let b = ring[(i + 1) % n];
        if ((a[1] > p[1]) != (b[1] > p[1])) && (p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1] + 1e-18) + a[0]) {
            inside = !inside;
        }
    }
    inside
}

fn ear_clip_simple_2d(poly: &[(usize, [f64; 2])]) -> Vec<[usize; 3]> {
    let mut rem = poly.to_vec();
    let mut tris = Vec::new();
    let max_iters = poly.len() * 2 + 64;
    let mut guard = 0usize;
    while rem.len() > 3 && guard < max_iters {
        guard += 1;
        let m = rem.len();
        let mut found = None;
        for i in 0..m {
            let ip = (i + m - 1) % m;
            let inx = (i + 1) % m;
            let a = rem[ip].1;
            let b = rem[i].1;
            let c = rem[inx].1;
            if cross2d(a, b, c) <= 1e-11 {
                continue;
            }
            let mut blocked = false;
            for (k, item) in rem.iter().enumerate() {
                if k == ip || k == i || k == inx {
                    continue;
                }
                let p = item.1;
                if ((p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2)) < 1e-14
                    || ((p[0] - b[0]).powi(2) + (p[1] - b[1]).powi(2)) < 1e-14
                    || ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)) < 1e-14
                {
                    continue;
                }
                if cross2d(a, b, p) >= -1e-11 && cross2d(b, c, p) >= -1e-11 && cross2d(c, a, p) >= -1e-11 {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                found = Some((ip, i, inx));
                break;
            }
        }
        if let Some((ip, i, inx)) = found {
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

fn extrude_2d_profile_with_hole(
    outer_ccw: &[[f64; 2]],
    inner_cw: Option<&[[f64; 2]]>,
    height_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let mut all_xy = outer_ccw.to_vec();
    let bridged: Vec<(usize, [f64; 2])> = if let Some(hole) = inner_cw {
        let h_off = outer_ccw.len();
        all_xy.extend_from_slice(hole);
        let (h_max_i, &h_pt) = hole
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[0].partial_cmp(&b.1[0]).unwrap_or(std::cmp::Ordering::Equal))
            .ok_or("Empty bore hole")?;
        let mut best_oi = 0usize;
        let mut best_d2 = f64::INFINITY;
        for (oi, &op) in outer_ccw.iter().enumerate() {
            let d2 = (op[0] - h_pt[0]).powi(2) + (op[1] - h_pt[1]).powi(2);
            if d2 >= best_d2 || d2 < 1e-14 {
                continue;
            }
            let mid = [0.5 * (op[0] + h_pt[0]), 0.5 * (op[1] + h_pt[1])];
            if pt_in_ring2d(mid, hole) || !pt_in_ring2d(mid, outer_ccw) {
                continue;
            }
            let mut blocked = false;
            for ei in 0..outer_ccw.len() {
                let ej = (ei + 1) % outer_ccw.len();
                if ei == oi || ej == oi {
                    continue;
                }
                if segs_cross2d(h_pt, op, outer_ccw[ei], outer_ccw[ej]) {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                for hi in 0..hole.len() {
                    let hj = (hi + 1) % hole.len();
                    if hi == h_max_i || hj == h_max_i {
                        continue;
                    }
                    if segs_cross2d(h_pt, op, hole[hi], hole[hj]) {
                        blocked = true;
                        break;
                    }
                }
            }
            if !blocked {
                best_d2 = d2;
                best_oi = oi;
            }
        }
        let mut sp = Vec::with_capacity(outer_ccw.len() + hole.len() + 2);
        for (i, &pt) in outer_ccw.iter().enumerate().take(best_oi + 1) {
            sp.push((i, pt));
        }
        for s in 0..=hole.len() {
            let idx = (h_max_i + s) % hole.len();
            sp.push((h_off + idx, hole[idx]));
        }
        sp.push((best_oi, outer_ccw[best_oi]));
        for (i, &pt) in outer_ccw.iter().enumerate().skip(best_oi + 1) {
            sp.push((i, pt));
        }
        sp
    } else {
        outer_ccw.iter().enumerate().map(|(i, &p)| (i, p)).collect()
    };

    let cap_tris = ear_clip_simple_2d(&bridged);
    if cap_tris.is_empty() {
        return Err(format!("Failed 2D triangulation for '{}'", feature_tag));
    }

    let bot_surf = AnalyticalSurface::Plane {
        origin: [0.0, 0.0, 0.0],
        normal: [0.0, 0.0, -1.0],
    };
    let top_surf = AnalyticalSurface::Plane {
        origin: [0.0, 0.0, height_mm],
        normal: [0.0, 0.0, 1.0],
    };
    let bot_gk = stable_group_key_pub(feature_tag, &bot_surf, 1);
    let top_gk = stable_group_key_pub(feature_tag, &top_surf, 2);

    let mut polys = Vec::with_capacity(cap_tris.len() * 2 + all_xy.len());
    for &[a, b, c] in &cap_tris {
        let pa = all_xy[a];
        let pb = all_xy[b];
        let pc = all_xy[c];
        polys.push(CsgPoly {
            verts: vec![
                Vector3::new(pa[0], pa[1], height_mm),
                Vector3::new(pb[0], pb[1], height_mm),
                Vector3::new(pc[0], pc[1], height_mm),
            ],
            normal: Vector3::z(),
            surface: top_surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: top_gk,
        });
        polys.push(CsgPoly {
            verts: vec![
                Vector3::new(pa[0], pa[1], 0.0),
                Vector3::new(pc[0], pc[1], 0.0),
                Vector3::new(pb[0], pb[1], 0.0),
            ],
            normal: -Vector3::z(),
            surface: bot_surf.clone(),
            provenance_feature: feature_tag.to_string(),
            is_inner_cavity: false,
            group_key: bot_gk,
        });
    }

    let mut add_extrude_ring = |ring: &[[f64; 2]], base_gk: u64| {
        let n = ring.len();
        for i in 0..n {
            let p0 = ring[i];
            let p1 = ring[(i + 1) % n];
            let v00 = Vector3::new(p0[0], p0[1], 0.0);
            let v10 = Vector3::new(p1[0], p1[1], 0.0);
            let v11 = Vector3::new(p1[0], p1[1], height_mm);
            let v01 = Vector3::new(p0[0], p0[1], height_mm);
            let nrm = (v10 - v00).cross(&(v11 - v00));
            if nrm.norm_squared() > 1e-14 {
                let nu = nrm.normalize();
                let s = AnalyticalSurface::Plane {
                    origin: [v00.x, v00.y, v00.z],
                    normal: [nu.x, nu.y, nu.z],
                };
                polys.push(CsgPoly {
                    verts: vec![v00, v10, v11, v01],
                    normal: nu,
                    surface: s,
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: base_gk + i as u64,
                });
            }
        }
    };
    add_extrude_ring(outer_ccw, 1000);
    if let Some(hole) = inner_cw {
        add_extrude_ring(hole, 50_000);
    }

    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    if !solid.is_watertight {
        return Err(format!("Extruded gear/profile '{}' not watertight", feature_tag));
    }

    // Attach exact Planar/Polygonal-Tooth ExactManifoldSolidBRep for clean CATIA bodies=1
    if let Some(exact) = build_exact_extrude_brep(outer_ccw, inner_cw, height_mm, feature_tag) {
        solid.exact_brep = Some(exact);
    }
    Ok(solid)
}

fn build_exact_extrude_brep(
    outer_ccw: &[[f64; 2]],
    inner_cw: Option<&[[f64; 2]]>,
    height_mm: f64,
    feature_tag: &str,
) -> Option<ExactManifoldSolidBRep> {
    let mut vertices = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut faces = BTreeMap::new();
    let mut next_vid = 1u32;
    let mut next_eid = 1u32;
    let mut next_fid = 3u32;
    let mut next_lid = 1u32;

    let mut top_bounds = Vec::new();
    let mut bot_bounds = Vec::new();

    let mut add_loop = |ring: &[[f64; 2]], is_outer: bool| {
        let n = ring.len();
        let mut vb = Vec::with_capacity(n);
        let mut vt = Vec::with_capacity(n);
        let mut ev = Vec::with_capacity(n);
        for &[x, y] in ring {
            let v_b = next_vid;
            next_vid += 1;
            let v_t = next_vid;
            next_vid += 1;
            let pb = Point3::new(x, y, 0.0);
            let pt = Point3::new(x, y, height_mm);
            vertices.insert(
                v_b,
                TopoVertex {
                    id: v_b,
                    point: pb,
                    tolerance: 1e-7,
                },
            );
            vertices.insert(
                v_t,
                TopoVertex {
                    id: v_t,
                    point: pt,
                    tolerance: 1e-7,
                },
            );
            vb.push(v_b);
            vt.push(v_t);

            let e_v = next_eid;
            next_eid += 1;
            edges.insert(
                e_v,
                TopoEdge {
                    id: e_v,
                    start_vertex_id: v_b,
                    end_vertex_id: v_t,
                    curve_3d: ExactCurve3D::Line {
                        origin: pb,
                        dir: Vector3::z(),
                    },
                    t_start: 0.0,
                    t_end: height_mm,
                    same_sense: true,
                    tolerance: 1e-7,
                    provenance_feature: feature_tag.to_string(),
                },
            );
            ev.push(e_v);
        }

        let mut top_co = Vec::with_capacity(n);
        let mut bot_co = Vec::with_capacity(n);
        for i in 0..n {
            let j = (i + 1) % n;
            let p0 = ring[i];
            let p1 = ring[j];
            let dir2 = Vector3::new(p1[0] - p0[0], p1[1] - p0[1], 0.0);
            let len = dir2.norm().max(1e-9);
            let udir = dir2 / len;

            let eb_id = next_eid;
            next_eid += 1;
            edges.insert(
                eb_id,
                TopoEdge {
                    id: eb_id,
                    start_vertex_id: vb[i],
                    end_vertex_id: vb[j],
                    curve_3d: ExactCurve3D::Line {
                        origin: vertices[&vb[i]].point,
                        dir: udir,
                    },
                    t_start: 0.0,
                    t_end: len,
                    same_sense: true,
                    tolerance: 1e-7,
                    provenance_feature: feature_tag.to_string(),
                },
            );

            let et_id = next_eid;
            next_eid += 1;
            edges.insert(
                et_id,
                TopoEdge {
                    id: et_id,
                    start_vertex_id: vt[i],
                    end_vertex_id: vt[j],
                    curve_3d: ExactCurve3D::Line {
                        origin: vertices[&vt[i]].point,
                        dir: udir,
                    },
                    t_start: 0.0,
                    t_end: len,
                    same_sense: true,
                    tolerance: 1e-7,
                    provenance_feature: feature_tag.to_string(),
                },
            );

            // Side face normal = udir x z
            let wn = udir.cross(&Vector3::z()).normalize();
            let wf_id = next_fid;
            next_fid += 1;
            let wl_id = next_lid;
            next_lid += 1;
            faces.insert(
                wf_id,
                TopoAdvancedFace {
                    id: wf_id,
                    surface: ExactSurface3D::Plane {
                        placement: Axis2Placement3D::new(vertices[&vb[i]].point, wn, udir),
                    },
                    same_sense: true,
                    bounds: vec![TopoLoop {
                        id: wl_id,
                        is_outer_bound: true,
                        coedges: vec![
                            TopoOrientedCoEdge {
                                edge_id: eb_id,
                                orientation: true,
                                pcurve_uv: None,
                            },
                            TopoOrientedCoEdge {
                                edge_id: ev[j],
                                orientation: true,
                                pcurve_uv: None,
                            },
                            TopoOrientedCoEdge {
                                edge_id: et_id,
                                orientation: false,
                                pcurve_uv: None,
                            },
                            TopoOrientedCoEdge {
                                edge_id: ev[i],
                                orientation: false,
                                pcurve_uv: None,
                            },
                        ],
                        orientation: true,
                    }],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: None,
                },
            );

            top_co.push(TopoOrientedCoEdge {
                edge_id: et_id,
                orientation: true,
                pcurve_uv: None,
            });
            bot_co.push(TopoOrientedCoEdge {
                edge_id: eb_id,
                orientation: false,
                pcurve_uv: None,
            });
        }

        bot_co.reverse();
        let l_top = next_lid;
        next_lid += 1;
        let l_bot = next_lid;
        next_lid += 1;
        top_bounds.push(TopoLoop {
            id: l_top,
            is_outer_bound: is_outer,
            coedges: top_co,
            orientation: true,
        });
        bot_bounds.push(TopoLoop {
            id: l_bot,
            is_outer_bound: is_outer,
            coedges: bot_co,
            orientation: true,
        });
    };

    add_loop(outer_ccw, true);
    let mut genus = 0isize;
    if let Some(hole) = inner_cw {
        add_loop(hole, false);
        genus = 1;
    }

    faces.insert(
        1,
        TopoAdvancedFace {
            id: 1,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::new(0.0, 0.0, height_mm), Vector3::z(), Vector3::x()),
            },
            same_sense: true,
            bounds: top_bounds,
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    faces.insert(
        2,
        TopoAdvancedFace {
            id: 2,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::origin(), -Vector3::z(), Vector3::x()),
            },
            same_sense: true,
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
    if exact.validate_euler_poincare(genus).is_ok() {
        Some(exact)
    } else {
        None
    }
}

/// Generate an exact **Involute Spur Gear** (`module_mm`, `teeth`, `pressure_angle_deg`, `face_width_mm`,
/// optional central bore & keyway) using parametric involute flank curves:
/// `x(t) = r_b(cos t + t sin t), y(t) = r_b(sin t - t cos t)`.
pub fn involute_gear_brep(
    module_mm: f64,
    teeth: usize,
    pressure_angle_deg: f64,
    face_width_mm: f64,
    bore_radius_mm: f64,
    keyway_w_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if teeth < 8 || module_mm <= 0.1 || face_width_mm <= 0.1 {
        return Err("Invalid involute gear parameters".into());
    }
    let alpha = pressure_angle_deg.to_radians();
    let rp = 0.5 * module_mm * (teeth as f64);
    let rb = rp * alpha.cos();
    let ra = rp + module_mm;
    let rd = (rp - 1.25 * module_mm).max(bore_radius_mm + 3.0);

    // Involute half-tooth angle at base circle: psi_b = pi / (2*Z) + (tan(alpha) - alpha)
    let inv_alpha = alpha.tan() - alpha;
    let psi_b = std::f64::consts::PI / (2.0 * teeth as f64) + inv_alpha;
    let t_max = ((ra / rb).powi(2) - 1.0).max(1e-6).sqrt();
    let t_min = if rd > rb {
        ((rd / rb).powi(2) - 1.0).max(0.0).sqrt()
    } else {
        0.0
    };

    let flank_samples = 4usize;
    let mut outer_ccw: Vec<[f64; 2]> = Vec::with_capacity(teeth * 12);

    for k in 0..teeth {
        let phi_tooth = std::f64::consts::TAU * (k as f64 / teeth as f64);
        let phi_next = std::f64::consts::TAU * ((k + 1) as f64 / teeth as f64);

        // Right involute flank (going outward from root rd to tip ra on lower side phi_tooth - psi_b)
        if rd < rb {
            let a_root = phi_tooth - psi_b;
            outer_ccw.push([rd * a_root.cos(), rd * a_root.sin()]);
        }
        for s in 0..=flank_samples {
            let t = t_min + (t_max - t_min) * (s as f64 / flank_samples as f64);
            let inv_t = t - t.atan();
            let r_t = rb * (1.0 + t * t).sqrt();
            let ang = phi_tooth - psi_b + inv_t;
            outer_ccw.push([r_t * ang.cos(), r_t * ang.sin()]);
        }
        // Left involute flank (coming inward from tip ra to root rd on upper side phi_tooth + psi_b)
        for s in (0..=flank_samples).rev() {
            let t = t_min + (t_max - t_min) * (s as f64 / flank_samples as f64);
            let inv_t = t - t.atan();
            let r_t = rb * (1.0 + t * t).sqrt();
            let ang = phi_tooth + psi_b - inv_t;
            outer_ccw.push([r_t * ang.cos(), r_t * ang.sin()]);
        }
        if rd < rb {
            let a_root_top = phi_tooth + psi_b;
            outer_ccw.push([rd * a_root_top.cos(), rd * a_root_top.sin()]);
        }
        // Root fillet land midpoint toward next tooth root
        let a_gap_mid = 0.5 * ((phi_tooth + psi_b) + (phi_next - psi_b));
        outer_ccw.push([rd * a_gap_mid.cos(), rd * a_gap_mid.sin()]);
    }

    let inner_cw = if bore_radius_mm > 0.5 {
        let n_bore = 32usize;
        let mut bore = Vec::with_capacity(n_bore + 4);
        let kw_half = keyway_w_mm * 0.5;
        let kw_ang = if kw_half > 0.2 && kw_half < bore_radius_mm * 0.6 {
            (kw_half / bore_radius_mm).asin()
        } else {
            0.0
        };
        // CW ring around bore (starting at angle 0 descending)
        for i in 0..n_bore {
            let th = -std::f64::consts::TAU * (i as f64 / n_bore as f64);
            // Local keyway notch around +X (th ~ 0)
            let th_mod = th.rem_euclid(std::f64::consts::TAU);
            if kw_ang > 0.0 && (th_mod < kw_ang || th_mod > std::f64::consts::TAU - kw_ang) {
                let r_k = bore_radius_mm + keyway_w_mm * 0.45;
                bore.push([r_k * th.cos(), r_k * th.sin()]);
            } else {
                bore.push([bore_radius_mm * th.cos(), bore_radius_mm * th.sin()]);
            }
        }
        Some(bore)
    } else {
        None
    };

    extrude_2d_profile_with_hole(&outer_ccw, inner_cw.as_deref(), face_width_mm, feature_tag)
}

/// Generate a true 3D torsion-free **Helical Compression Spring** along `+Z` using an axis-locked
/// cylindrical radial frame `(e_r, e_b)` so multi-turn helices never self-twist, complete with smooth NURBS skin
/// and coil-bind self-intersection DFM guard (`DFM-SPRING-001`).
pub fn helix_spring_brep(
    coil_radius_mm: f64,
    wire_radius_mm: f64,
    pitch_mm: f64,
    turns: f64,
    segs_per_turn: usize,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if coil_radius_mm <= wire_radius_mm || wire_radius_mm <= 0.05 || turns <= 0.1 {
        return Err("Invalid helical spring dimensions".into());
    }
    if turns > 1.0 && pitch_mm <= 2.0 * wire_radius_mm + 0.05 {
        return Err(format!(
            "DFM-SPRING-001 Coil-bind self-intersection: pitch {:.2}mm <= wire OD {:.2}mm",
            pitch_mm,
            2.0 * wire_radius_mm
        ));
    }
    let spt = segs_per_turn.clamp(16, 36);
    let total_steps = ((turns * spt as f64).ceil() as usize).max(12);
    let total_theta = std::f64::consts::TAU * turns;
    let vz = pitch_mm / std::f64::consts::TAU;

    let n_prof = 32usize;
    let mut rings: Vec<Vec<Vector3<f64>>> = Vec::with_capacity(total_steps + 1);
    for step in 0..=total_steps {
        let th = total_theta * (step as f64 / total_steps as f64);
        let (st, ct) = th.sin_cos();
        let center = Vector3::new(coil_radius_mm * ct, coil_radius_mm * st, vz * th);
        let tangent = Vector3::new(-coil_radius_mm * st, coil_radius_mm * ct, vz).normalize();
        // Axis-locked radial vector (prevents parallel-transport frame spin over multiple turns!)
        let raw_rad = Vector3::new(ct, st, 0.0);
        let e_r = (raw_rad - tangent * raw_rad.dot(&tangent)).normalize();
        let e_b = tangent.cross(&e_r).normalize();

        let mut ring = Vec::with_capacity(n_prof);
        for k in 0..n_prof {
            let a = std::f64::consts::TAU * (k as f64 / n_prof as f64);
            ring.push(center + (e_r * a.cos() + e_b * a.sin()) * wire_radius_mm);
        }
        rings.push(ring);
    }

    Ok(sweep_rings_to_tube_solid(rings, feature_tag))
}

/// Generate a true automotive **Closed-and-Ground Helical Coilover Spring** (`Z in [0, free_length_mm]`)
/// with variable-pitch dead end coils ground flush to horizontal bearing planes (`z = 0` & `z = free_length_mm`)
/// and full `DFM-SPRING-001` solid-height / coil-bind self-intersection rejection.
pub fn helix_spring_closed_ground_brep(
    coil_radius_mm: f64,
    wire_radius_mm: f64,
    free_length_mm: f64,
    active_turns: f64,
    segs_per_turn: usize,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if coil_radius_mm <= wire_radius_mm || wire_radius_mm <= 0.05 || active_turns < 1.0 {
        return Err("Invalid closed-and-ground spring dimensions".into());
    }
    let end_anchor_z = 2.35 * wire_radius_mm;
    let start_center_z = 0.25 * wire_radius_mm;
    let active_span_z = free_length_mm - 2.0 * end_anchor_z;
    if active_span_z <= 0.0 {
        return Err(format!(
            "DFM-SPRING-001 Solid-height exceeded: free_length {:.2}mm too short for dead coils {:.2}mm",
            free_length_mm,
            2.0 * end_anchor_z
        ));
    }
    let active_pitch = active_span_z / active_turns;
    if active_pitch <= 2.0 * wire_radius_mm + 0.05 {
        return Err(format!(
            "DFM-SPRING-001 Coil-bind self-intersection: active pitch {:.2}mm <= wire OD {:.2}mm",
            active_pitch,
            2.0 * wire_radius_mm
        ));
    }

    // 1.0 dead-transition turn at bottom + active_turns + 1.0 dead-transition turn at top
    let dead_turns = 1.0_f64;
    let total_turns = active_turns + 2.0 * dead_turns;
    let th_d = std::f64::consts::TAU * dead_turns;
    let th_max = std::f64::consts::TAU * total_turns;

    let z_at = |th: f64| -> f64 {
        let th_c = th.clamp(0.0, th_max);
        if th_c <= th_d {
            // Bottom dead coil: zero-slope C1 flat seat over [0..pi], C1 ramp up to end_anchor_z at 2*pi
            let u = th_c / th_d;
            if u <= 0.5 {
                let s = u * 2.0; // 0..1 across first 180 deg
                let ease = 0.5 * (1.0 - (std::f64::consts::PI * s).cos());
                start_center_z + (0.75 * wire_radius_mm - start_center_z) * ease
            } else {
                let s = (u - 0.5) * 2.0; // 0..1 across [180..360] deg
                let blend = 0.5 * (1.0 - (std::f64::consts::PI * s).cos());
                0.75 * wire_radius_mm + (end_anchor_z - 0.75 * wire_radius_mm) * blend
            }
        } else if th_c >= th_max - th_d {
            let mirror = th_max - th_c;
            let u = mirror / th_d;
            let z_bot = if u <= 0.5 {
                let s = u * 2.0;
                let ease = 0.5 * (1.0 - (std::f64::consts::PI * s).cos());
                start_center_z + (0.75 * wire_radius_mm - start_center_z) * ease
            } else {
                let s = (u - 0.5) * 2.0;
                let blend = 0.5 * (1.0 - (std::f64::consts::PI * s).cos());
                0.75 * wire_radius_mm + (end_anchor_z - 0.75 * wire_radius_mm) * blend
            };
            free_length_mm - z_bot
        } else {
            let frac = (th_c - th_d) / (th_max - 2.0 * th_d);
            end_anchor_z + frac * active_span_z
        }
    };

    let spt = segs_per_turn.clamp(16, 36);
    let total_steps = ((total_turns * spt as f64).ceil() as usize).max(24);
    let n_prof = 32usize;
    let d_eps = 1e-3;
    let mut rings: Vec<Vec<Vector3<f64>>> = Vec::with_capacity(total_steps + 1);
    for step in 0..=total_steps {
        let th = th_max * (step as f64 / total_steps as f64);
        let (st, ct) = th.sin_cos();
        let zc = z_at(th);
        let vz_local = if step == 0 || step == total_steps {
            0.0
        } else {
            (z_at((th + d_eps).min(th_max)) - z_at((th - d_eps).max(0.0)))
                / ((th + d_eps).min(th_max) - (th - d_eps).max(0.0)).max(1e-9)
        };
        let center = Vector3::new(coil_radius_mm * ct, coil_radius_mm * st, zc);
        let tangent = Vector3::new(-coil_radius_mm * st, coil_radius_mm * ct, vz_local).normalize();
        let raw_rad = Vector3::new(ct, st, 0.0);
        let e_r = (raw_rad - tangent * raw_rad.dot(&tangent)).normalize();
        let e_b = tangent.cross(&e_r).normalize();

        let mut ring = Vec::with_capacity(n_prof);
        for k in 0..n_prof {
            let a = std::f64::consts::TAU * (k as f64 / n_prof as f64);
            let mut pt = center + (e_r * a.cos() + e_b * a.sin()) * wire_radius_mm;
            // Machine-grind bottom & top bearing coils flush to orthogonal support planes
            pt.z = pt.z.clamp(0.0, free_length_mm);
            ring.push(pt);
        }
        rings.push(ring);
    }

    Ok(sweep_rings_to_tube_solid(rings, feature_tag))
}

fn sweep_rings_to_tube_solid(rings: Vec<Vec<Vector3<f64>>>, feature_tag: &str) -> BRepSolid {
    let total_steps = rings.len() - 1;
    let n_prof = rings[0].len();
    let mut polys = Vec::with_capacity(total_steps * n_prof + 2);
    let wall_s = AnalyticalSurface::NurbsPatch;
    let wall_gk = stable_group_key_pub(feature_tag, &wall_s, 1);

    for s in 0..total_steps {
        for i in 0..n_prof {
            let j = (i + 1) % n_prof;
            let p0 = rings[s][i];
            let p1 = rings[s][j];
            let p2 = rings[s + 1][j];
            let p3 = rings[s + 1][i];
            let cr1 = (p1 - p0).cross(&(p2 - p0));
            if cr1.norm_squared() > 1e-14 {
                polys.push(CsgPoly {
                    verts: vec![p0, p1, p2],
                    normal: cr1.normalize(),
                    surface: wall_s.clone(),
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: wall_gk,
                });
            }
            let cr2 = (p2 - p0).cross(&(p3 - p0));
            if cr2.norm_squared() > 1e-14 {
                polys.push(CsgPoly {
                    verts: vec![p0, p2, p3],
                    normal: cr2.normalize(),
                    surface: wall_s.clone(),
                    provenance_feature: feature_tag.to_string(),
                    is_inner_cavity: false,
                    group_key: wall_gk,
                });
            }
        }
    }

    let mut cap0 = rings[0].clone();
    cap0.reverse();
    let n0 = (cap0[1] - cap0[0]).cross(&(cap0[2] - cap0[0])).normalize();
    let s0 = AnalyticalSurface::Plane {
        origin: [cap0[0].x, cap0[0].y, cap0[0].z],
        normal: [n0.x, n0.y, n0.z],
    };
    polys.push(CsgPoly {
        verts: cap0,
        normal: n0,
        surface: s0.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key_pub(feature_tag, &s0, 9001),
    });

    let cap1 = rings[total_steps].clone();
    let n1 = (cap1[1] - cap1[0]).cross(&(cap1[2] - cap1[0])).normalize();
    let s1 = AnalyticalSurface::Plane {
        origin: [cap1[0].x, cap1[0].y, cap1[0].z],
        normal: [n1.x, n1.y, n1.z],
    };
    polys.push(CsgPoly {
        verts: cap1,
        normal: n1,
        surface: s1.clone(),
        provenance_feature: feature_tag.to_string(),
        is_inner_cavity: false,
        group_key: stable_group_key_pub(feature_tag, &s1, 9002),
    });

    let mut solid = build_brep_solid_from_polys(feature_tag, polys);
    // Attach smooth B-Spline surface skin + planar end caps for CATIA import and exact surface volume
    if let Some(exact) = build_smooth_tube_exact_brep(&rings, feature_tag) {
        let tex = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact);
        if tex.is_watertight && tex.volume_mm3 > 1e-6 {
            solid.volume_mm3 = tex.volume_mm3;
        }
        solid.exact_brep = Some(exact);
    }
    solid
}

fn build_smooth_tube_exact_brep(rings: &[Vec<Vector3<f64>>], feature_tag: &str) -> Option<ExactManifoldSolidBRep> {
    let n_sec = rings.len();
    if n_sec < 2 || rings[0].len() < 4 {
        return None;
    }
    let m_ring = rings[0].len();
    // Subsample axial stations smoothly if super long so global spline solve stays < 10ms
    let stride = (n_sec / 48).max(1);
    let mut sub_rings: Vec<&Vec<Vector3<f64>>> = rings.iter().step_by(stride).collect();
    if !std::ptr::eq(*sub_rings.last().unwrap(), rings.last().unwrap()) {
        sub_rings.push(rings.last().unwrap());
    }

    let grid: Vec<Vec<Point3<f64>>> = sub_rings
        .iter()
        .map(|row| {
            let mut r: Vec<Point3<f64>> = row.iter().map(|v| Point3::from(*v)).collect();
            r.push(r[0]);
            r
        })
        .collect();
    let u_deg = (grid.len() - 1).min(3);
    let v_deg = (m_ring).min(3);
    let nurbs = global_bspline_surface_interp(&grid, u_deg, v_deg).ok()?;
    let (u_uk, u_m) = unique_knots_and_mults(&nurbs.u_knots);
    let (v_uk, v_m) = unique_knots_and_mults(&nurbs.v_knots);

    let r0 = rings[0].clone();
    let r1 = rings[n_sec - 1].clone();
    let c0: Vector3<f64> = r0.iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let c1: Vector3<f64> = r1.iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let n0 = (r0[2] - r0[0]).cross(&(r0[1] - r0[0])).try_normalize(1e-10)?;
    let n1 = (r1[1] - r1[0]).cross(&(r1[2] - r1[0])).try_normalize(1e-10)?;

    let mut vertices = BTreeMap::new();
    vertices.insert(
        1,
        TopoVertex {
            id: 1,
            point: grid[0][0],
            tolerance: 1e-6,
        },
    );
    vertices.insert(
        2,
        TopoVertex {
            id: 2,
            point: grid[grid.len() - 1][0],
            tolerance: 1e-6,
        },
    );

    let seam_cps: Vec<Point3<f64>> = nurbs.control_points.iter().map(|r| r[0]).collect();

    let mut edges = BTreeMap::new();
    edges.insert(
        1,
        TopoEdge {
            id: 1,
            start_vertex_id: 1,
            end_vertex_id: 1,
            curve_3d: ExactCurve3D::BSplineWithKnots {
                degree: v_deg,
                control_points: nurbs.control_points[0].clone(),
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
        2,
        TopoEdge {
            id: 2,
            start_vertex_id: 2,
            end_vertex_id: 2,
            curve_3d: ExactCurve3D::BSplineWithKnots {
                degree: v_deg,
                control_points: nurbs.control_points[nurbs.control_points.len() - 1].clone(),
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
        3,
        TopoEdge {
            id: 3,
            start_vertex_id: 1,
            end_vertex_id: 2,
            curve_3d: ExactCurve3D::BSplineWithKnots {
                degree: nurbs.u_degree,
                control_points: seam_cps,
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
        },
    );

    let (e1_p0, e1_d1) = edges[&1].curve_3d.evaluate_d1(0.0);
    let cap0_ccw = (e1_p0.coords - c0).cross(&e1_d1).dot(&n0) > 0.0;
    let (e2_p0, e2_d1) = edges[&2].curve_3d.evaluate_d1(0.0);
    let cap1_ccw = (e2_p0.coords - c1).cross(&e2_d1).dot(&n1) > 0.0;

    let (u0_n, u1_n) = (*u_uk.first().unwrap_or(&0.0), *u_uk.last().unwrap_or(&1.0));
    let (v0_n, v1_n) = (*v_uk.first().unwrap_or(&0.0), *v_uk.last().unwrap_or(&1.0));
    let (e3_fwd_v, e3_rev_v) = if !cap0_ccw { (v1_n, v0_n) } else { (v0_n, v1_n) };
    let surf = ExactSurface3D::BSplineSurfaceWithKnots {
        u_degree: nurbs.u_degree,
        v_degree: nurbs.v_degree,
        control_points: nurbs.control_points,
        weights: None,
        u_unique_knots: u_uk,
        v_unique_knots: v_uk,
        u_multiplicities: u_m,
        v_multiplicities: v_m,
        u_closed: false,
        v_closed: false,
    };
    let (_, _, _, mid_n) = surf.evaluate_d1(0.5, 0.25);
    let p_mid_ring = sub_rings[sub_rings.len() / 2];
    let c_mid: Vector3<f64> = p_mid_ring.iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let p_eval = surf.evaluate_d1(0.5, 0.25).0;
    let same_sense = mid_n.dot(&(p_eval.coords - c_mid)) > 0.0;

    let mut faces = BTreeMap::new();
    let x0 = (r0[0] - c0).normalize();
    let x1 = (r1[0] - c1).normalize();
    faces.insert(
        1,
        TopoAdvancedFace {
            id: 1,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(c0), n0, x0),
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
                placement: Axis2Placement3D::new(Point3::from(c1), n1, x1),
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
            same_sense,
            bounds: vec![TopoLoop {
                id: 3,
                is_outer_bound: true,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: 1,
                        orientation: !cap0_ccw,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(u0_n, v0_n),
                            dir: Vector2::new(0.0, v1_n - v0_n),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: 3,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(u0_n, e3_fwd_v),
                            dir: Vector2::new(u1_n - u0_n, 0.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: 2,
                        orientation: !cap1_ccw,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(u1_n, v0_n),
                            dir: Vector2::new(0.0, v1_n - v0_n),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: 3,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(u0_n, e3_rev_v),
                            dir: Vector2::new(u1_n - u0_n, 0.0),
                        }),
                    },
                ],
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );

    let mut exact = ExactManifoldSolidBRep {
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
    exact.populate_missing_pcurves();
    if exact.validate_euler_poincare(0).is_ok() {
        Some(exact)
    } else {
        None
    }
}

/// Generate an ISO Metric **Hex Flange Bolt with true 3D Helical Thread Ridge** along `+Z`
/// (head base at `Z=0`, flange collar, cylindrical shank + helical ISO thread ridge boolean-unioned cleanly).
pub fn hex_bolt_threaded_brep(
    across_flats_mm: f64,
    head_height_mm: f64,
    nominal_dia_mm: f64,
    shank_len_mm: f64,
    thread_len_mm: f64,
    pitch_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let r_hex = across_flats_mm / 3.0_f64.sqrt();
    let hex_xy: Vec<[f64; 2]> = (0..6)
        .map(|i| {
            let a = std::f64::consts::TAU * (i as f64 / 6.0);
            [r_hex * a.cos(), r_hex * a.sin()]
        })
        .collect();
    let head = extrude_2d_profile_with_hole(&hex_xy, None, head_height_mm, "HexHead")?;

    let r_flange = across_flats_mm * 0.62;
    let flange = make_cylinder_brep(
        r_flange,
        2.5,
        [0.0, 0.0, head_height_mm - 0.5],
        [0.0, 0.0, 1.0],
        "WasherFlange",
    );
    let (mut bolt, _) = boolean_brep_fast(&head, &flange, ConstructiveOpKind::BooleanUnion, "HeadFlange", false)?;

    let r_major = nominal_dia_mm * 0.5;
    let r_minor = (r_major - 0.54 * pitch_mm).max(r_major * 0.72);
    let shank = make_cylinder_brep(
        r_minor,
        shank_len_mm,
        [0.0, 0.0, head_height_mm + 1.5],
        [0.0, 0.0, 1.0],
        "BoltShank",
    );
    let (u1, _) = boolean_brep_fast(&bolt, &shank, ConstructiveOpKind::BooleanUnion, "BoltBody", false)?;
    bolt = u1;

    // 3D Helical V-thread triangular ridge wrapping around outer thread_len_mm
    let z_th_start = head_height_mm + 1.5 + (shank_len_mm - thread_len_mm).max(2.0);
    let turns = (thread_len_mm - pitch_mm) / pitch_mm;
    if turns >= 1.0 {
        let spt = 12usize;
        let steps = ((turns * spt as f64).ceil() as usize).max(8);
        let vz = pitch_mm / std::f64::consts::TAU;
        // Anchor thread root deeply inside shank core so helical inner wall never grazes cylinder chords
        let r_base = r_minor * 0.68;
        let mut t_rings: Vec<Vec<Vector3<f64>>> = Vec::with_capacity(steps + 1);
        for s in 0..=steps {
            let th = std::f64::consts::TAU * turns * (s as f64 / steps as f64);
            let (st, ct) = th.sin_cos();
            let rad = Vector3::new(ct, st, 0.0);
            let ax_z = Vector3::z();
            let p_c = rad * r_base + ax_z * (z_th_start + vz * th);
            // Asymmetric 60-deg ISO tooth triangle embedded slightly into shank core
            let p_bot = p_c - ax_z * (pitch_mm * 0.36);
            let p_top = p_c + ax_z * (pitch_mm * 0.36);
            let p_tip = rad * r_major + ax_z * (z_th_start + vz * th);
            t_rings.push(vec![p_bot, p_top, p_tip]);
        }
        let mut t_polys = Vec::with_capacity(steps * 3 + 2);
        let ts = AnalyticalSurface::NurbsPatch;
        let tgk = stable_group_key_pub("ThreadHelix", &ts, 1);
        for s in 0..steps {
            for i in 0..3 {
                let j = (i + 1) % 3;
                let a = t_rings[s][i];
                let b = t_rings[s][j];
                let c = t_rings[s + 1][j];
                let d = t_rings[s + 1][i];
                let n1 = (b - a).cross(&(c - a)).normalize();
                t_polys.push(CsgPoly {
                    verts: vec![a, b, c],
                    normal: n1,
                    surface: ts.clone(),
                    provenance_feature: "ThreadHelix".into(),
                    is_inner_cavity: false,
                    group_key: tgk,
                });
                let n2 = (c - a).cross(&(d - a)).normalize();
                t_polys.push(CsgPoly {
                    verts: vec![a, c, d],
                    normal: n2,
                    surface: ts.clone(),
                    provenance_feature: "ThreadHelix".into(),
                    is_inner_cavity: false,
                    group_key: tgk,
                });
            }
        }
        let mut tc0 = t_rings[0].clone();
        tc0.reverse();
        let tn0 = (tc0[1] - tc0[0]).cross(&(tc0[2] - tc0[0])).normalize();
        t_polys.push(CsgPoly {
            verts: tc0,
            normal: tn0,
            surface: AnalyticalSurface::Plane {
                origin: [0.0; 3],
                normal: [tn0.x, tn0.y, tn0.z],
            },
            provenance_feature: "ThreadHelix".into(),
            is_inner_cavity: false,
            group_key: 9001,
        });
        let tc1 = t_rings[steps].clone();
        let tn1 = (tc1[1] - tc1[0]).cross(&(tc1[2] - tc1[0])).normalize();
        t_polys.push(CsgPoly {
            verts: tc1,
            normal: tn1,
            surface: AnalyticalSurface::Plane {
                origin: [0.0; 3],
                normal: [tn1.x, tn1.y, tn1.z],
            },
            provenance_feature: "ThreadHelix".into(),
            is_inner_cavity: false,
            group_key: 9002,
        });
        let thread_solid = build_brep_solid_from_polys("ThreadHelix", t_polys);
        let (mut final_bolt, _) = boolean_brep_fast(
            &bolt,
            &thread_solid,
            ConstructiveOpKind::BooleanUnion,
            feature_tag,
            false,
        )?;
        final_bolt.name = feature_tag.to_string();
        return Ok(final_bolt);
    }
    bolt.name = feature_tag.to_string();
    Ok(bolt)
}

/// Sample a closed **NACA 4-digit** airfoil ring centered around quarter-chord (3D points at `X = 0` or rotated in XY).
fn sample_naca_section_at_z(
    z_span: f64,
    chord: f64,
    camber_m: f64,
    camber_p: f64,
    thick_ratio: f64,
    twist_deg: f64,
    sweep_x: f64,
    lean_y: f64,
    n_half: usize,
) -> Vec<[f64; 3]> {
    let rad = twist_deg.to_radians();
    let (st, ct) = rad.sin_cos();
    let mut upper = Vec::with_capacity(n_half + 1);
    let mut lower = Vec::with_capacity(n_half + 1);

    for i in 0..=n_half {
        // Cosine clustering for crisp leading-edge radius
        let beta = std::f64::consts::PI * (i as f64 / n_half as f64);
        let xc = 0.5 * (1.0 - beta.cos());
        let yt = 5.0
            * thick_ratio
            * (0.2969 * xc.sqrt() - 0.1260 * xc - 0.3516 * xc.powi(2) + 0.2843 * xc.powi(3) - 0.1015 * xc.powi(4));
        let yt = yt.max(0.008 * thick_ratio); // Keep finite non-zero trailing edge thickness for watertight manifold

        let (yc, dyc_dx) = if camber_m.abs() < 1e-6 || camber_p < 0.05 || camber_p > 0.95 {
            (0.0, 0.0)
        } else if xc < camber_p {
            let y = (camber_m / (camber_p * camber_p)) * (2.0 * camber_p * xc - xc * xc);
            let dy = (2.0 * camber_m / (camber_p * camber_p)) * (camber_p - xc);
            (y, dy)
        } else {
            let y = (camber_m / ((1.0 - camber_p).powi(2))) * ((1.0 - 2.0 * camber_p) + 2.0 * camber_p * xc - xc * xc);
            let dy = (2.0 * camber_m / ((1.0 - camber_p).powi(2))) * (camber_p - xc);
            (y, dy)
        };
        let th_c = dyc_dx.atan();
        let xu = (xc - yt * th_c.sin() - 0.35) * chord;
        let yu = (yc + yt * th_c.cos()) * chord;
        let xl = (xc + yt * th_c.sin() - 0.35) * chord;
        let yl = (yc - yt * th_c.cos()) * chord;

        let rot_u = [xu * ct - yu * st + sweep_x, xu * st + yu * ct + lean_y, z_span];
        let rot_l = [xl * ct - yl * st + sweep_x, xl * st + yl * ct + lean_y, z_span];
        upper.push(rot_u);
        lower.push(rot_l);
    }

    // Build closed ring: TE -> upper to LE -> lower back to TE (sharp TE at index 0!)
    let mut ring = Vec::with_capacity(n_half * 2);
    for i in (1..=n_half).rev() {
        ring.push(upper[i]);
    }
    for &pt in lower.iter().take(n_half).skip(1) {
        ring.push(pt);
    }
    ring
}

/// Simplified (thread-free) hex-head bolt: hex head + washer flange + plain cylindrical shank at the
/// thread major diameter.
///
/// The helical ridge of [`hex_bolt_threaded_brep`] is a `NurbsPatch`, so a threaded bolt can never be
/// coalesced into an analytic `MANIFOLD_SOLID_BREP`: it exports as `FACETED_BREP` and its STEP file
/// grows to tens of megabytes (a single M5 tie rod reached 33.7 MB). Design practice represents a
/// fastener as a plain shank plus a thread callout on the drawing/PMI, which keeps every face
/// analytic and the part inside the assembly budget. Use [`hex_bolt_threaded_brep`] when the helix
/// itself is the subject (thread meshing, FEA).
pub fn hex_bolt_simplified_brep(
    across_flats_mm: f64,
    head_height_mm: f64,
    nominal_dia_mm: f64,
    shank_len_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let r_hex = across_flats_mm / 3.0_f64.sqrt();
    let hex_xy: Vec<[f64; 2]> = (0..6)
        .map(|i| {
            let a = std::f64::consts::TAU * (i as f64 / 6.0);
            [r_hex * a.cos(), r_hex * a.sin()]
        })
        .collect();
    let head = extrude_2d_profile_with_hole(&hex_xy, None, head_height_mm, "HexHead")?;

    let r_flange = across_flats_mm * 0.62;
    let flange = make_cylinder_brep(
        r_flange,
        2.5,
        [0.0, 0.0, head_height_mm - 0.5],
        [0.0, 0.0, 1.0],
        "WasherFlange",
    );
    let (with_flange, _) = boolean_brep_fast(&head, &flange, ConstructiveOpKind::BooleanUnion, "HeadFlange", false)?;

    let shank = make_cylinder_brep(
        nominal_dia_mm * 0.5,
        shank_len_mm,
        [0.0, 0.0, head_height_mm + 1.5],
        [0.0, 0.0, 1.0],
        "BoltShank",
    );
    let (bolt, _) = boolean_brep_fast(
        &with_flange,
        &shank,
        ConstructiveOpKind::BooleanUnion,
        "BoltBody",
        false,
    )?;
    let _ = feature_tag;
    Ok(bolt)
}

/// Simplified double-ended stud: a plain rod at the thread major diameter whose *two ends* are
/// threaded (a stud has no head, unlike a bolt).
///
/// Both threaded ends are carried by a thread callout rather than helical geometry, for the same
/// exact-B-Rep and file-size reasons as [`hex_bolt_simplified_brep`].
pub fn double_ended_stud_brep(nominal_dia_mm: f64, total_len_mm: f64, feature_tag: &str) -> Result<BRepSolid, String> {
    let r = nominal_dia_mm * 0.5;
    Ok(make_cylinder_brep(
        r,
        total_len_mm,
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        feature_tag,
    ))
}

/// Generate a true 3D **NACA Twisted Swept Airfoil Blade** along radial span `r_hub .. r_tip` (`+Z` radial axis),
/// with sharp trailing-edge crease preservation and smooth `B_SPLINE_SURFACE_WITH_KNOTS` skins.
#[allow(clippy::too_many_arguments)]
pub fn twisted_airfoil_blade_brep(
    r_hub_mm: f64,
    r_tip_mm: f64,
    chord_hub_mm: f64,
    chord_tip_mm: f64,
    camber_ratio: f64,
    thickness_ratio: f64,
    twist_hub_deg: f64,
    twist_tip_deg: f64,
    sweep_x_mm: f64,
    lean_y_mm: f64,
    include_root_collar: bool,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let n_span = 6usize;
    let n_half = 12usize;
    let mut sections = Vec::with_capacity(n_span + 2);

    if include_root_collar {
        // Compact tapered dovetail root tang at r_hub - 16mm seating cleanly inside hub slot
        let r_root_bot = (r_hub_mm - 16.0).max(5.0);
        sections.push(sample_naca_section_at_z(
            r_root_bot,
            chord_hub_mm * 0.34,
            0.0,
            0.4,
            thickness_ratio * 2.1,
            twist_hub_deg,
            0.0,
            0.0,
            n_half,
        ));
    }

    for k in 0..=n_span {
        let s = k as f64 / n_span as f64;
        let z = r_hub_mm + (r_tip_mm - r_hub_mm) * s;
        let chord = chord_hub_mm + (chord_tip_mm - chord_hub_mm) * s;
        let twist = twist_hub_deg + (twist_tip_deg - twist_hub_deg) * s;
        let sweep = sweep_x_mm * (s * std::f64::consts::FRAC_PI_2).sin();
        let lean = lean_y_mm * s * s;
        let thick = thickness_ratio * (1.0 - 0.35 * s);
        sections.push(sample_naca_section_at_z(
            z,
            chord,
            camber_ratio,
            0.4,
            thick,
            twist,
            sweep,
            lean,
            n_half,
        ));
    }
    loft_sections_brep(&sections, feature_tag)
}

/// Sample and sweep a watertight **3D YBC Toroidal-Elbow Hydraulic/Fuel Tube / Anti-Roll Bar** along `waypoints`
/// with tangent circular bend elbows of centerline radius `clr_radius_mm`.
/// Enforces `DFM-TUBE-002` minimum bend radius (`clr >= 2.5 * outer_radius`, i.e., `1.25 * OD`) and attaches
/// an analytical `ExactManifoldSolidBRep` stitched from `CYLINDRICAL_SURFACE`, `TOROIDAL_SURFACE`, and `PLANE` caps.
pub fn sweep_ybc_tube_brep(
    waypoints: &[Point3<f64>],
    outer_radius_mm: f64,
    clr_radius_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if waypoints.len() < 3 {
        return Err("YBC tube sweep requires >= 3 waypoints".into());
    }
    if outer_radius_mm <= 0.05 {
        return Err("YBC tube outer radius must be positive".into());
    }
    if clr_radius_mm < outer_radius_mm * 2.5 {
        return Err(format!(
            "DFM-TUBE-002 Minimum bend radius violation: CLR {:.2}mm < 1.25*OD ({:.2}mm) causes mandrel collapse/buckling",
            clr_radius_mm,
            outer_radius_mm * 2.5
        ));
    }

    enum YbcSeg {
        Straight {
            p0: Vector3<f64>,
            p1: Vector3<f64>,
            dir: Vector3<f64>,
        },
        Torus {
            arc_center: Vector3<f64>,
            normal: Vector3<f64>,
            ref_x_start: Vector3<f64>,
            ref_x_end: Vector3<f64>,
            dir_start: Vector3<f64>,
            dir_end: Vector3<f64>,
            t_start: Vector3<f64>,
            t_end: Vector3<f64>,
            ang: f64,
            r_major: f64,
        },
    }

    let mut ybc_segs: Vec<YbcSeg> = Vec::new();
    let mut dense_pts: Vec<Vector3<f64>> = vec![waypoints[0].coords];
    let mut cur_pt = waypoints[0].coords;

    for i in 1..(waypoints.len() - 1) {
        let p_prev = waypoints[i - 1].coords;
        let p_cur = waypoints[i].coords;
        let p_next = waypoints[i + 1].coords;
        let v1 = (p_cur - p_prev).normalize();
        let v2 = (p_next - p_cur).normalize();
        let ang = v1.dot(&v2).clamp(-1.0, 1.0).acos();
        if ang < 1e-3 {
            dense_pts.push(p_cur);
            continue;
        }
        let cutback = (clr_radius_mm * (ang * 0.5).tan())
            .min((p_cur - p_prev).norm() * 0.45)
            .min((p_next - p_cur).norm() * 0.45);
        let t_start = p_cur - v1 * cutback;
        let t_end = p_cur + v2 * cutback;
        let normal = v1.cross(&v2).normalize();
        let n_in = normal.cross(&v1).normalize();
        let r_actual = cutback / (ang * 0.5).tan().max(1e-6);
        if r_actual < outer_radius_mm * 2.0 {
            return Err(format!(
                "DFM-TUBE-002 Effective bend radius {:.2}mm at corner #{} < 1.0*OD ({:.2}mm)",
                r_actual,
                i,
                outer_radius_mm * 2.0
            ));
        }
        let arc_center = t_start + n_in * r_actual;
        let v_a = (t_start - arc_center) / r_actual.max(1e-6);
        let v_b = (t_end - arc_center) / r_actual.max(1e-6);

        if (t_start - cur_pt).norm() > 1e-3 {
            ybc_segs.push(YbcSeg::Straight {
                p0: cur_pt,
                p1: t_start,
                dir: v1,
            });
        }
        ybc_segs.push(YbcSeg::Torus {
            arc_center,
            normal,
            ref_x_start: v_a,
            ref_x_end: v_b,
            dir_start: v1,
            dir_end: v2,
            t_start,
            t_end,
            ang,
            r_major: r_actual,
        });
        cur_pt = t_end;

        let a_segs = 12usize;
        for s in 0..=a_segs {
            let f = s as f64 / a_segs as f64;
            let dir = (v_a * ((1.0 - f) * ang).sin() + v_b * (f * ang).sin()) / ang.sin().max(1e-6);
            dense_pts.push(arc_center + dir * r_actual);
        }
    }
    let last_pt = waypoints.last().unwrap().coords;
    if (last_pt - cur_pt).norm() > 1e-3 {
        ybc_segs.push(YbcSeg::Straight {
            p0: cur_pt,
            p1: last_pt,
            dir: (last_pt - cur_pt).normalize(),
        });
    }
    dense_pts.push(last_pt);

    // Remove tiny duplicate transitions so tessellated skin stays clean
    let mut clean_pts: Vec<Vector3<f64>> = Vec::with_capacity(dense_pts.len());
    for pt in dense_pts {
        if let Some(&last) = clean_pts.last() {
            let d = (pt - last).norm();
            if d < 0.25 {
                continue;
            }
            if d > 24.0 {
                let n_sub = (d / 18.0).ceil() as usize;
                for s in 1..n_sub {
                    let t = s as f64 / n_sub as f64;
                    clean_pts.push(last + (pt - last) * t);
                }
            }
        }
        clean_pts.push(pt);
    }
    if (clean_pts.last().copied().unwrap_or_default() - last_pt).norm() > 0.25 {
        clean_pts.push(last_pt);
    }
    let dense_pts = clean_pts;

    let n_prof = 24usize;
    let mut rings: Vec<Vec<Vector3<f64>>> = Vec::with_capacity(dense_pts.len());
    let mut t_prev = (dense_pts[1] - dense_pts[0]).normalize();
    let up_hint = if t_prev.z.abs() < 0.9 {
        Vector3::z()
    } else {
        Vector3::x()
    };
    let mut e1 = (up_hint - t_prev * up_hint.dot(&t_prev)).normalize();
    let mut e2 = t_prev.cross(&e1).normalize();

    for i in 0..dense_pts.len() {
        let t_cur = if i == 0 {
            (dense_pts[1] - dense_pts[0]).normalize()
        } else if i + 1 == dense_pts.len() {
            (dense_pts[i] - dense_pts[i - 1]).normalize()
        } else {
            (dense_pts[i + 1] - dense_pts[i - 1])
                .try_normalize(1e-10)
                .unwrap_or(t_prev)
        };
        if i > 0 {
            let axis = t_prev.cross(&t_cur);
            if axis.norm() > 1e-9 {
                let ang = t_prev.dot(&t_cur).clamp(-1.0, 1.0).acos();
                let rot = nalgebra::Rotation3::from_axis_angle(&nalgebra::Unit::new_normalize(axis), ang);
                e1 = (rot * e1).normalize();
                e2 = t_cur.cross(&e1).normalize();
            }
            t_prev = t_cur;
        }
        let c = dense_pts[i];
        let mut ring = Vec::with_capacity(n_prof);
        for k in 0..n_prof {
            let a = std::f64::consts::TAU * (k as f64 / n_prof as f64);
            ring.push(c + (e1 * a.cos() + e2 * a.sin()) * outer_radius_mm);
        }
        rings.push(ring);
    }

    let mut solid = sweep_rings_to_tube_solid(rings, feature_tag);

    // Upgrade exact_brep to genuine analytical CYLINDRICAL_SURFACE + TOROIDAL_SURFACE + PLANE!
    if !ybc_segs.is_empty() {
        let n_seg = ybc_segs.len();
        let seg_start_dir = |k: usize| -> Option<Vector3<f64>> {
            match &ybc_segs[k] {
                YbcSeg::Torus { ref_x_start, .. } => Some(*ref_x_start),
                YbcSeg::Straight { .. } => None,
            }
        };
        let seg_end_dir = |k: usize| -> Option<Vector3<f64>> {
            match &ybc_segs[k] {
                YbcSeg::Torus { ref_x_end, .. } => Some(*ref_x_end),
                YbcSeg::Straight { .. } => None,
            }
        };
        let fallback_x = |dir: Vector3<f64>| -> Vector3<f64> {
            let h = if dir.z.abs() < 0.9 { Vector3::z() } else { Vector3::x() };
            (h - dir * h.dot(&dir)).normalize()
        };

        // Pick deterministic seam ref_x for every segment
        let mut seg_ref_in: Vec<Vector3<f64>> = Vec::with_capacity(n_seg);
        let mut seg_ref_out: Vec<Vector3<f64>> = Vec::with_capacity(n_seg);
        for (k, seg) in ybc_segs.iter().enumerate() {
            match seg {
                YbcSeg::Torus {
                    ref_x_start, ref_x_end, ..
                } => {
                    seg_ref_in.push(*ref_x_start);
                    seg_ref_out.push(*ref_x_end);
                }
                YbcSeg::Straight { dir, .. } => {
                    let rx = if k > 0 {
                        seg_end_dir(k - 1).unwrap_or_else(|| fallback_x(*dir))
                    } else if k + 1 < n_seg {
                        seg_start_dir(k + 1).unwrap_or_else(|| fallback_x(*dir))
                    } else {
                        fallback_x(*dir)
                    };
                    let rx_ortho = (rx - (*dir) * rx.dot(dir))
                        .try_normalize(1e-9)
                        .unwrap_or_else(|| fallback_x(*dir));
                    seg_ref_in.push(rx_ortho);
                    seg_ref_out.push(rx_ortho);
                }
            }
        }

        // Build S + 1 circular junction stations
        struct StationEdges {
            v0: u32,
            v1: Option<(u32, f64)>, // (vertex_id, angle dt in (0..TAU))
            e01: u32,
            e10: Option<u32>,
        }
        impl StationEdges {
            fn vid_for(&self, is_v1: bool) -> u32 {
                if is_v1 {
                    self.v1.map(|x| x.0).unwrap_or(self.v0)
                } else {
                    self.v0
                }
            }
            fn fwd_from_uv(&self, start_is_v1: bool, fixed: f64, is_torus: bool) -> Vec<TopoOrientedCoEdge> {
                let pc_0 = |dt_opt: Option<f64>, is_e01: bool| -> Option<ParametricCurve2D> {
                    if is_torus {
                        if let Some(dt) = dt_opt {
                            let y0 = if is_e01 { dt } else { std::f64::consts::TAU + dt };
                            Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(fixed, y0),
                                dir: Vector2::new(0.0, -1.0),
                            })
                        } else {
                            Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(fixed, std::f64::consts::TAU),
                                dir: Vector2::new(0.0, -1.0),
                            })
                        }
                    } else if let Some(dt) = dt_opt {
                        let x0 = if is_e01 { std::f64::consts::TAU - dt } else { -dt };
                        Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(x0, fixed),
                            dir: Vector2::new(1.0, 0.0),
                        })
                    } else {
                        Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, fixed),
                            dir: Vector2::new(1.0, 0.0),
                        })
                    }
                };
                if let Some(e_second) = self.e10 {
                    if start_is_v1 {
                        let dt = self.v1.map(|x| x.1);
                        vec![
                            TopoOrientedCoEdge {
                                edge_id: e_second,
                                orientation: true,
                                pcurve_uv: pc_0(dt, false),
                            },
                            TopoOrientedCoEdge {
                                edge_id: self.e01,
                                orientation: true,
                                pcurve_uv: pc_0(dt, true),
                            },
                        ]
                    } else {
                        vec![
                            TopoOrientedCoEdge {
                                edge_id: self.e01,
                                orientation: true,
                                pcurve_uv: pc_0(None, true),
                            },
                            TopoOrientedCoEdge {
                                edge_id: e_second,
                                orientation: true,
                                pcurve_uv: pc_0(None, false),
                            },
                        ]
                    }
                } else {
                    vec![TopoOrientedCoEdge {
                        edge_id: self.e01,
                        orientation: true,
                        pcurve_uv: pc_0(None, true),
                    }]
                }
            }
            fn rev_to_uv(&self, end_is_v1: bool, fixed: f64, is_torus: bool) -> Vec<TopoOrientedCoEdge> {
                let pc_0 = |dt_opt: Option<f64>, is_e01: bool| -> Option<ParametricCurve2D> {
                    if is_torus {
                        if let Some(dt) = dt_opt {
                            let y0 = if is_e01 { dt } else { std::f64::consts::TAU + dt };
                            Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(fixed, y0),
                                dir: Vector2::new(0.0, -1.0),
                            })
                        } else {
                            Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(fixed, std::f64::consts::TAU),
                                dir: Vector2::new(0.0, -1.0),
                            })
                        }
                    } else if let Some(dt) = dt_opt {
                        let x0 = if is_e01 { std::f64::consts::TAU - dt } else { -dt };
                        Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(x0, fixed),
                            dir: Vector2::new(1.0, 0.0),
                        })
                    } else {
                        Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, fixed),
                            dir: Vector2::new(1.0, 0.0),
                        })
                    }
                };
                if let Some(e_second) = self.e10 {
                    if end_is_v1 {
                        let dt = self.v1.map(|x| x.1);
                        vec![
                            TopoOrientedCoEdge {
                                edge_id: self.e01,
                                orientation: false,
                                pcurve_uv: pc_0(dt, true),
                            },
                            TopoOrientedCoEdge {
                                edge_id: e_second,
                                orientation: false,
                                pcurve_uv: pc_0(dt, false),
                            },
                        ]
                    } else {
                        vec![
                            TopoOrientedCoEdge {
                                edge_id: e_second,
                                orientation: false,
                                pcurve_uv: pc_0(None, false),
                            },
                            TopoOrientedCoEdge {
                                edge_id: self.e01,
                                orientation: false,
                                pcurve_uv: pc_0(None, true),
                            },
                        ]
                    }
                } else {
                    vec![TopoOrientedCoEdge {
                        edge_id: self.e01,
                        orientation: false,
                        pcurve_uv: pc_0(None, true),
                    }]
                }
            }
            fn fwd_from_cap(&self) -> Vec<TopoOrientedCoEdge> {
                if let Some(e_second) = self.e10 {
                    vec![
                        TopoOrientedCoEdge {
                            edge_id: self.e01,
                            orientation: true,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: e_second,
                            orientation: true,
                            pcurve_uv: None,
                        },
                    ]
                } else {
                    vec![TopoOrientedCoEdge {
                        edge_id: self.e01,
                        orientation: true,
                        pcurve_uv: None,
                    }]
                }
            }
            fn rev_to_cap(&self) -> Vec<TopoOrientedCoEdge> {
                if let Some(e_second) = self.e10 {
                    vec![
                        TopoOrientedCoEdge {
                            edge_id: e_second,
                            orientation: false,
                            pcurve_uv: None,
                        },
                        TopoOrientedCoEdge {
                            edge_id: self.e01,
                            orientation: false,
                            pcurve_uv: None,
                        },
                    ]
                } else {
                    vec![TopoOrientedCoEdge {
                        edge_id: self.e01,
                        orientation: false,
                        pcurve_uv: None,
                    }]
                }
            }
        }

        let mut vertices = BTreeMap::new();
        let mut edges = BTreeMap::new();
        let mut faces = BTreeMap::new();
        let mut face_ids = Vec::new();
        let mut next_vid = 1u32;
        let mut next_eid = 1u32;
        let mut next_fid = 1u32;
        let mut next_lid = 1u32;

        let mut stations: Vec<StationEdges> = Vec::with_capacity(n_seg + 1);
        let mut seg_in_is_v1 = vec![false; n_seg];
        let mut seg_out_is_v1 = vec![false; n_seg];

        for m in 0..=n_seg {
            let (center, tangent, d0, d1_opt) = if m == 0 {
                let (c, t) = match &ybc_segs[0] {
                    YbcSeg::Straight { p0, dir, .. } => (*p0, *dir),
                    YbcSeg::Torus { t_start, dir_start, .. } => (*t_start, *dir_start),
                };
                (c, t, seg_ref_in[0], None)
            } else if m == n_seg {
                let (c, t) = match &ybc_segs[n_seg - 1] {
                    YbcSeg::Straight { p1, dir, .. } => (*p1, *dir),
                    YbcSeg::Torus { t_end, dir_end, .. } => (*t_end, *dir_end),
                };
                (c, t, seg_ref_out[n_seg - 1], None)
            } else {
                let (c, t) = match &ybc_segs[m] {
                    YbcSeg::Straight { p0, dir, .. } => (*p0, *dir),
                    YbcSeg::Torus { t_start, dir_start, .. } => (*t_start, *dir_start),
                };
                (c, t, seg_ref_out[m - 1], Some(seg_ref_in[m]))
            };

            let pl = Axis2Placement3D::new(Point3::from(center), tangent, d0);
            let v0 = next_vid;
            next_vid += 1;
            vertices.insert(
                v0,
                TopoVertex {
                    id: v0,
                    point: pl.location + pl.ref_direction_x * outer_radius_mm,
                    tolerance: 1e-7,
                },
            );

            let mut dt_opt: Option<f64> = None;
            if let Some(d1) = d1_opt {
                if (d1 - d0).norm() > 1e-5 {
                    let y_ax = pl.axis_y();
                    let mut ang = d1.dot(&y_ax).atan2(d1.dot(&pl.ref_direction_x));
                    if ang < 0.0 {
                        ang += std::f64::consts::TAU;
                    }
                    if ang > 1e-5 && (std::f64::consts::TAU - ang) > 1e-5 {
                        dt_opt = Some(ang);
                    }
                }
            }

            if let Some(dt) = dt_opt {
                let v1 = next_vid;
                next_vid += 1;
                let (sdt, cdt) = dt.sin_cos();
                let pt1 = pl.location + (pl.ref_direction_x * cdt + pl.axis_y() * sdt) * outer_radius_mm;
                vertices.insert(
                    v1,
                    TopoVertex {
                        id: v1,
                        point: pt1,
                        tolerance: 1e-7,
                    },
                );
                let e01 = next_eid;
                next_eid += 1;
                edges.insert(
                    e01,
                    TopoEdge {
                        id: e01,
                        start_vertex_id: v0,
                        end_vertex_id: v1,
                        curve_3d: ExactCurve3D::Circle {
                            placement: pl,
                            radius: outer_radius_mm,
                        },
                        t_start: 0.0,
                        t_end: dt,
                        same_sense: true,
                        tolerance: 1e-7,
                        provenance_feature: feature_tag.to_string(),
                    },
                );
                let e10 = next_eid;
                next_eid += 1;
                edges.insert(
                    e10,
                    TopoEdge {
                        id: e10,
                        start_vertex_id: v1,
                        end_vertex_id: v0,
                        curve_3d: ExactCurve3D::Circle {
                            placement: pl,
                            radius: outer_radius_mm,
                        },
                        t_start: dt,
                        t_end: std::f64::consts::TAU,
                        same_sense: true,
                        tolerance: 1e-7,
                        provenance_feature: feature_tag.to_string(),
                    },
                );
                if m < n_seg {
                    seg_in_is_v1[m] = true;
                }
                if m > 0 {
                    seg_out_is_v1[m - 1] = false;
                }
                stations.push(StationEdges {
                    v0,
                    v1: Some((v1, dt)),
                    e01,
                    e10: Some(e10),
                });
            } else {
                let e01 = next_eid;
                next_eid += 1;
                edges.insert(
                    e01,
                    TopoEdge {
                        id: e01,
                        start_vertex_id: v0,
                        end_vertex_id: v0,
                        curve_3d: ExactCurve3D::Circle {
                            placement: pl,
                            radius: outer_radius_mm,
                        },
                        t_start: 0.0,
                        t_end: std::f64::consts::TAU,
                        same_sense: true,
                        tolerance: 1e-7,
                        provenance_feature: feature_tag.to_string(),
                    },
                );
                stations.push(StationEdges {
                    v0,
                    v1: None,
                    e01,
                    e10: None,
                });
            }
        }

        // Start planar cap (normal = -tangent_0, loop runs CW wrt +tangent -> rev_to)
        let (c0, t0) = match &ybc_segs[0] {
            YbcSeg::Straight { p0, dir, .. } => (*p0, *dir),
            YbcSeg::Torus { t_start, dir_start, .. } => (*t_start, *dir_start),
        };
        let fid_cap0 = next_fid;
        next_fid += 1;
        let lid_cap0 = next_lid;
        next_lid += 1;
        faces.insert(
            fid_cap0,
            TopoAdvancedFace {
                id: fid_cap0,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(Point3::from(c0), -t0, seg_ref_in[0]),
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: lid_cap0,
                    is_outer_bound: true,
                    coedges: stations[0].rev_to_cap(),
                    orientation: true,
                }],
                provenance_feature: format!("{}_StartCap", feature_tag),
                rgb_color: None,
            },
        );
        face_ids.push(fid_cap0);

        // Segment faces (Cylindrical runs + Toroidal elbows)
        for k in 0..n_seg {
            let st_in = &stations[k];
            let st_out = &stations[k + 1];
            let v_in = st_in.vid_for(seg_in_is_v1[k]);
            let v_out = st_out.vid_for(seg_out_is_v1[k]);

            match &ybc_segs[k] {
                YbcSeg::Straight { p0, p1, dir } => {
                    let len = (p1 - p0).norm();
                    let cyl_pl = Axis2Placement3D::new(Point3::from(*p0), *dir, seg_ref_in[k]);
                    let e_seam = next_eid;
                    next_eid += 1;
                    edges.insert(
                        e_seam,
                        TopoEdge {
                            id: e_seam,
                            start_vertex_id: v_in,
                            end_vertex_id: v_out,
                            curve_3d: ExactCurve3D::Line {
                                origin: vertices[&v_in].point,
                                dir: *dir,
                            },
                            t_start: 0.0,
                            t_end: len,
                            same_sense: true,
                            tolerance: 1e-7,
                            provenance_feature: format!("{}_CylSeam_{}", feature_tag, k),
                        },
                    );
                    let mut coedges = st_in.fwd_from_uv(seg_in_is_v1[k], 0.0, false);
                    coedges.push(TopoOrientedCoEdge {
                        edge_id: e_seam,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(std::f64::consts::TAU, 0.0),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    });
                    coedges.extend(st_out.rev_to_uv(seg_out_is_v1[k], len, false));
                    coedges.push(TopoOrientedCoEdge {
                        edge_id: e_seam,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, 0.0),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    });

                    let fid = next_fid;
                    next_fid += 1;
                    let lid = next_lid;
                    next_lid += 1;
                    faces.insert(
                        fid,
                        TopoAdvancedFace {
                            id: fid,
                            surface: ExactSurface3D::Cylindrical {
                                placement: cyl_pl,
                                radius: outer_radius_mm,
                            },
                            same_sense: true,
                            bounds: vec![TopoLoop {
                                id: lid,
                                is_outer_bound: true,
                                coedges,
                                orientation: true,
                            }],
                            provenance_feature: format!("{}_Straight_{}", feature_tag, k),
                            rgb_color: None,
                        },
                    );
                    face_ids.push(fid);
                }
                YbcSeg::Torus {
                    arc_center,
                    normal,
                    ref_x_start,
                    ang,
                    r_major,
                    ..
                } => {
                    let tor_pl = Axis2Placement3D::new(Point3::from(*arc_center), *normal, *ref_x_start);
                    let e_outer = next_eid;
                    next_eid += 1;
                    edges.insert(
                        e_outer,
                        TopoEdge {
                            id: e_outer,
                            start_vertex_id: v_in,
                            end_vertex_id: v_out,
                            curve_3d: ExactCurve3D::Circle {
                                placement: tor_pl,
                                radius: *r_major + outer_radius_mm,
                            },
                            t_start: 0.0,
                            t_end: *ang,
                            same_sense: true,
                            tolerance: 1e-7,
                            provenance_feature: format!("{}_TorusSpine_{}", feature_tag, k),
                        },
                    );
                    let mut coedges = vec![TopoOrientedCoEdge {
                        edge_id: e_outer,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, 0.0),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    }];
                    coedges.extend(st_out.rev_to_uv(seg_out_is_v1[k], *ang, true));
                    coedges.push(TopoOrientedCoEdge {
                        edge_id: e_outer,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, std::f64::consts::TAU),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    });
                    coedges.extend(st_in.fwd_from_uv(seg_in_is_v1[k], 0.0, true));

                    let fid = next_fid;
                    next_fid += 1;
                    let lid = next_lid;
                    next_lid += 1;
                    faces.insert(
                        fid,
                        TopoAdvancedFace {
                            id: fid,
                            surface: ExactSurface3D::Toroidal {
                                placement: tor_pl,
                                major_radius: *r_major,
                                minor_radius: outer_radius_mm,
                            },
                            same_sense: true,
                            bounds: vec![TopoLoop {
                                id: lid,
                                is_outer_bound: true,
                                coedges,
                                orientation: true,
                            }],
                            provenance_feature: format!("{}_Elbow_{}", feature_tag, k),
                            rgb_color: None,
                        },
                    );
                    face_ids.push(fid);
                }
            }
        }

        // End planar cap (normal = +tangent_S)
        let (c_end, t_end) = match &ybc_segs[n_seg - 1] {
            YbcSeg::Straight { p1, dir, .. } => (*p1, *dir),
            YbcSeg::Torus { t_end, dir_end, .. } => (*t_end, *dir_end),
        };
        let fid_cap1 = next_fid;
        let lid_cap1 = next_lid;
        faces.insert(
            fid_cap1,
            TopoAdvancedFace {
                id: fid_cap1,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(Point3::from(c_end), t_end, seg_ref_out[n_seg - 1]),
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: lid_cap1,
                    is_outer_bound: true,
                    coedges: stations[n_seg].fwd_from_cap(),
                    orientation: true,
                }],
                provenance_feature: format!("{}_EndCap", feature_tag),
                rgb_color: None,
            },
        );
        face_ids.push(fid_cap1);

        let mut exact_ybc = ExactManifoldSolidBRep {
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
        exact_ybc.populate_missing_pcurves();
        if exact_ybc.validate_closed_manifold().is_ok() {
            let tex = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact_ybc);
            if tex.is_watertight && tex.volume_mm3 > 1e-6 {
                solid = tex;
            } else {
                solid.exact_brep = Some(exact_ybc);
            }
        }
    }

    Ok(solid)
}

/// Build an exact **Machined Rotor Blisk** (`ExactManifoldSolidBRep` + watertight tessellation)
/// consisting of a `K`-sided polygonal flat-platform disk (`PLANE` pads + bore `CYLINDRICAL_SURFACE`)
/// with `K` smooth twisted NACA 4-digit `B_SPLINE_SURFACE_WITH_KNOTS` blades stitched directly onto
/// each flat platform via exact `FACE_BOUND` inner loops (`10^-15 mm` gap, CATIA `shapes=1, hb=0`).
#[allow(clippy::too_many_arguments)]
pub fn build_exact_blisk_brep(
    r_bore_mm: f64,
    r_hub_mm: f64,
    r_tip_mm: f64,
    hub_width_mm: f64,
    blade_count: usize,
    chord_mm: f64,
    twist_hub_deg: f64,
    twist_tip_deg: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if blade_count < 3 || r_tip_mm <= r_hub_mm || r_hub_mm <= r_bore_mm {
        return Err("Invalid blisk dimensions".into());
    }
    let k = blade_count;
    let half_w = hub_width_mm * 0.5;
    let half_dth = std::f64::consts::PI / (k as f64);
    let r_corner = r_hub_mm / half_dth.cos();

    let mut vertices = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut faces = BTreeMap::new();
    let mut face_ids = Vec::new();

    // 1..=K: front rim corners (-half_w), (K+1)..=2K: back rim corners (+half_w)
    let pt_x_ang = |x: f64, ang: f64, r: f64| -> Point3<f64> { Point3::new(x, -r * ang.sin(), r * ang.cos()) };
    for i in 0..k {
        let ang_c = std::f64::consts::TAU * (i as f64 / k as f64) - half_dth;
        vertices.insert(
            (i + 1) as u32,
            TopoVertex {
                id: (i + 1) as u32,
                point: pt_x_ang(-half_w, ang_c, r_corner),
                tolerance: 1e-7,
            },
        );
        vertices.insert(
            (k + i + 1) as u32,
            TopoVertex {
                id: (k + i + 1) as u32,
                point: pt_x_ang(half_w, ang_c, r_corner),
                tolerance: 1e-7,
            },
        );
    }
    // 2K+1, 2K+2: bore seam vertices
    let v_bf = (2 * k + 1) as u32;
    let v_bb = (2 * k + 2) as u32;
    vertices.insert(
        v_bf,
        TopoVertex {
            id: v_bf,
            point: Point3::new(-half_w, 0.0, r_bore_mm),
            tolerance: 1e-7,
        },
    );
    vertices.insert(
        v_bb,
        TopoVertex {
            id: v_bb,
            point: Point3::new(half_w, 0.0, r_bore_mm),
            tolerance: 1e-7,
        },
    );

    // Edges: 1..=K front rim, K+1..=2K back rim, 2K+1..=3K axial corners
    for i in 0..k {
        let j = (i + 1) % k;
        let pf0 = vertices[&((i + 1) as u32)].point;
        let pf1 = vertices[&((j + 1) as u32)].point;
        let df = pf1 - pf0;
        edges.insert(
            (i + 1) as u32,
            TopoEdge {
                id: (i + 1) as u32,
                start_vertex_id: (i + 1) as u32,
                end_vertex_id: (j + 1) as u32,
                curve_3d: ExactCurve3D::Line {
                    origin: pf0,
                    dir: df.normalize(),
                },
                t_start: 0.0,
                t_end: df.norm(),
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        let pb0 = vertices[&((k + i + 1) as u32)].point;
        let pb1 = vertices[&((k + j + 1) as u32)].point;
        let db = pb1 - pb0;
        edges.insert(
            (k + i + 1) as u32,
            TopoEdge {
                id: (k + i + 1) as u32,
                start_vertex_id: (k + i + 1) as u32,
                end_vertex_id: (k + j + 1) as u32,
                curve_3d: ExactCurve3D::Line {
                    origin: pb0,
                    dir: db.normalize(),
                },
                t_start: 0.0,
                t_end: db.norm(),
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );

        edges.insert(
            (2 * k + i + 1) as u32,
            TopoEdge {
                id: (2 * k + i + 1) as u32,
                start_vertex_id: (i + 1) as u32,
                end_vertex_id: (k + i + 1) as u32,
                curve_3d: ExactCurve3D::Line {
                    origin: pf0,
                    dir: Vector3::x(),
                },
                t_start: 0.0,
                t_end: hub_width_mm,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
    }

    // Bore edges: front circle (3K+1), back circle (3K+2), bore seam (3K+3)
    let e_bf = (3 * k + 1) as u32;
    let e_bb = (3 * k + 2) as u32;
    let e_bs = (3 * k + 3) as u32;
    edges.insert(
        e_bf,
        TopoEdge {
            id: e_bf,
            start_vertex_id: v_bf,
            end_vertex_id: v_bf,
            curve_3d: ExactCurve3D::Circle {
                placement: Axis2Placement3D::new(Point3::new(-half_w, 0.0, 0.0), Vector3::x(), Vector3::z()),
                radius: r_bore_mm,
            },
            t_start: 0.0,
            t_end: std::f64::consts::TAU,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    edges.insert(
        e_bb,
        TopoEdge {
            id: e_bb,
            start_vertex_id: v_bb,
            end_vertex_id: v_bb,
            curve_3d: ExactCurve3D::Circle {
                placement: Axis2Placement3D::new(Point3::new(half_w, 0.0, 0.0), Vector3::x(), Vector3::z()),
                radius: r_bore_mm,
            },
            t_start: 0.0,
            t_end: std::f64::consts::TAU,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    edges.insert(
        e_bs,
        TopoEdge {
            id: e_bs,
            start_vertex_id: v_bf,
            end_vertex_id: v_bb,
            curve_3d: ExactCurve3D::Line {
                origin: Point3::new(-half_w, 0.0, r_bore_mm),
                dir: Vector3::x(),
            },
            t_start: 0.0,
            t_end: hub_width_mm,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );

    // Base cap & bore faces (1: Front -X, 2: Back +X, 3: Bore Cylinder)
    let mut next_lid = 1u32;
    let mut front_outer = Vec::with_capacity(k);
    let mut back_outer = Vec::with_capacity(k);
    for i in 0..k {
        front_outer.push(TopoOrientedCoEdge {
            edge_id: (k - i) as u32,
            orientation: false,
            pcurve_uv: None,
        });
        back_outer.push(TopoOrientedCoEdge {
            edge_id: (k + i + 1) as u32,
            orientation: true,
            pcurve_uv: None,
        });
    }
    faces.insert(
        1,
        TopoAdvancedFace {
            id: 1,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::new(-half_w, 0.0, 0.0), -Vector3::x(), Vector3::z()),
            },
            same_sense: true,
            bounds: vec![
                TopoLoop {
                    id: {
                        let l = next_lid;
                        next_lid += 1;
                        l
                    },
                    is_outer_bound: true,
                    coedges: front_outer,
                    orientation: true,
                },
                TopoLoop {
                    id: {
                        let l = next_lid;
                        next_lid += 1;
                        l
                    },
                    is_outer_bound: false,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: e_bf,
                        orientation: true,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                },
            ],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(1);

    faces.insert(
        2,
        TopoAdvancedFace {
            id: 2,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::new(half_w, 0.0, 0.0), Vector3::x(), Vector3::z()),
            },
            same_sense: true,
            bounds: vec![
                TopoLoop {
                    id: {
                        let l = next_lid;
                        next_lid += 1;
                        l
                    },
                    is_outer_bound: true,
                    coedges: back_outer,
                    orientation: true,
                },
                TopoLoop {
                    id: {
                        let l = next_lid;
                        next_lid += 1;
                        l
                    },
                    is_outer_bound: false,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: e_bb,
                        orientation: false,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                },
            ],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(2);

    faces.insert(
        3,
        TopoAdvancedFace {
            id: 3,
            surface: ExactSurface3D::Cylindrical {
                placement: Axis2Placement3D::new(Point3::new(-half_w, 0.0, 0.0), Vector3::x(), Vector3::z()),
                radius: r_bore_mm,
            },
            same_sense: false,
            bounds: vec![TopoLoop {
                id: {
                    let l = next_lid;
                    next_lid += 1;
                    l
                },
                is_outer_bound: true,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: e_bf,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, 0.0),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: e_bs,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, 0.0),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: e_bb,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, hub_width_mm),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: e_bs,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(std::f64::consts::TAU, 0.0),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    },
                ],
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(3);

    // Master template blade NURBS grid (`u`: r_hub -> r_tip, `v`: closed smooth NACA ring wrapping to TE)
    let n_span = 6usize;
    let n_half = 12usize;
    let mut blade_grid: Vec<Vec<Point3<f64>>> = Vec::with_capacity(n_span + 1);
    let mut blade_secs: Vec<Vec<Vector3<f64>>> = Vec::with_capacity(n_span + 1);
    for s in 0..=n_span {
        let f = s as f64 / n_span as f64;
        let z = r_hub_mm + (r_tip_mm - r_hub_mm) * f;
        let ch = chord_mm + (chord_mm * 0.88 - chord_mm) * f;
        let tw = twist_hub_deg + (twist_tip_deg - twist_hub_deg) * f;
        // Shift -0.15*chord_mm so NACA [-0.35..+0.65] centers symmetrically [-0.50..+0.50] on platform!
        let sw = -0.15 * chord_mm + 2.5 * (f * std::f64::consts::FRAC_PI_2).sin();
        let ring = sample_naca_section_at_z(z, ch, 0.04, 0.4, 0.10 * (1.0 - 0.35 * f), tw, sw, 0.0, n_half);
        // Ensure ring winds CCW around -Z (for matching exact_features loft convention)
        let mut row: Vec<Point3<f64>> = ring.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect();
        row.push(row[0]);
        blade_grid.push(row);
        blade_secs.push(ring.into_iter().map(Vector3::from).collect());
    }
    let m_ring = blade_secs[0].len();
    let c0_raw: Vector3<f64> = blade_secs[0].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let c1_raw: Vector3<f64> = blade_secs[n_span].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let n_up = Vector3::z();
    if (blade_secs[0][1] - blade_secs[0][0])
        .cross(&(blade_secs[0][2] - blade_secs[0][0]))
        .dot(&n_up)
        > 0.0
    {
        for r in &mut blade_grid {
            r.reverse();
        }
    }
    let u_deg = n_span.min(3);
    let v_deg = (blade_grid[0].len() - 1).min(3);
    let mut nurbs0 = global_bspline_surface_interp(&blade_grid, u_deg, v_deg)?;
    // Verify surface normal points outward from mid-section centroid
    let (u_uk0, u_m0) = unique_knots_and_mults(&nurbs0.u_knots);
    let (v_uk0, v_m0) = unique_knots_and_mults(&nurbs0.v_knots);
    let surf_chk = ExactSurface3D::BSplineSurfaceWithKnots {
        u_degree: nurbs0.u_degree,
        v_degree: nurbs0.v_degree,
        control_points: nurbs0.control_points.clone(),
        weights: None,
        u_unique_knots: u_uk0.clone(),
        v_unique_knots: v_uk0.clone(),
        u_multiplicities: u_m0.clone(),
        v_multiplicities: v_m0.clone(),
        u_closed: false,
        v_closed: false,
    };
    let c_mid: Vector3<f64> = blade_secs[n_span / 2].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let (pm, _, _, nm) = surf_chk.evaluate_d1(0.5, 0.25);
    if nm.dot(&(pm.coords - c_mid)) < 0.0 {
        for r in &mut blade_grid {
            r.reverse();
        }
        nurbs0 = global_bspline_surface_interp(&blade_grid, u_deg, v_deg)?;
    }
    let (u_uk, u_m) = unique_knots_and_mults(&nurbs0.u_knots);
    let (v_uk, v_m) = unique_knots_and_mults(&nurbs0.v_knots);

    let rot_pt_x = |pt: Point3<f64>, ang: f64| -> Point3<f64> {
        let (s, c) = ang.sin_cos();
        Point3::new(pt.x, pt.y * c - pt.z * s, pt.y * s + pt.z * c)
    };
    let rot_vec_x = |v: Vector3<f64>, ang: f64| -> Vector3<f64> {
        let (s, c) = ang.sin_cos();
        Vector3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c)
    };

    let mut next_vid = (2 * k + 3) as u32;
    let mut next_eid = (3 * k + 4) as u32;
    let mut next_fid = 4u32;

    for i in 0..k {
        let ang = std::f64::consts::TAU * (i as f64 / k as f64);
        let j = (i + 1) % k;

        let cp_rot: Vec<Vec<Point3<f64>>> = nurbs0
            .control_points
            .iter()
            .map(|row| row.iter().map(|&p| rot_pt_x(p, ang)).collect())
            .collect();
        let root_cps = cp_rot[0].clone();
        let tip_cps = cp_rot[cp_rot.len() - 1].clone();
        let seam_cps: Vec<Point3<f64>> = cp_rot.iter().map(|r| r[0]).collect();

        let vr = next_vid;
        next_vid += 1;
        let vt = next_vid;
        next_vid += 1;
        vertices.insert(
            vr,
            TopoVertex {
                id: vr,
                point: root_cps[0],
                tolerance: 1e-6,
            },
        );
        vertices.insert(
            vt,
            TopoVertex {
                id: vt,
                point: tip_cps[0],
                tolerance: 1e-6,
            },
        );

        let er = next_eid;
        next_eid += 1;
        let et = next_eid;
        next_eid += 1;
        let es = next_eid;
        next_eid += 1;
        edges.insert(
            er,
            TopoEdge {
                id: er,
                start_vertex_id: vr,
                end_vertex_id: vr,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: nurbs0.v_degree,
                    control_points: root_cps,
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
            et,
            TopoEdge {
                id: et,
                start_vertex_id: vt,
                end_vertex_id: vt,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: nurbs0.v_degree,
                    control_points: tip_cps,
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
            es,
            TopoEdge {
                id: es,
                start_vertex_id: vr,
                end_vertex_id: vt,
                curve_3d: ExactCurve3D::BSplineWithKnots {
                    degree: nurbs0.u_degree,
                    control_points: seam_cps,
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
            },
        );

        let n_rad = rot_vec_x(Vector3::z(), ang);
        let c_root = rot_pt_x(Point3::from(c0_raw), ang);
        let c_tip = rot_pt_x(Point3::from(c1_raw), ang);
        let (er_p, er_d) = edges[&er].curve_3d.evaluate_d1(0.0);
        // root_ccw_inward = CCW around (-n_rad), i.e., CW hole orientation on Platform (+n_rad)!
        let root_cw_on_plat = (er_p.coords - c_root.coords).cross(&er_d).dot(&(-n_rad)) > 0.0;
        let (et_p, et_d) = edges[&et].curve_3d.evaluate_d1(0.0);
        let tip_ccw_outward = (et_p.coords - c_tip.coords).cross(&et_d).dot(&n_rad) > 0.0;

        // Platform Face i (PLANE at r_hub with inner hole e_root!)
        let f_plat = next_fid;
        next_fid += 1;
        let plat_orig = rot_pt_x(Point3::new(0.0, 0.0, r_hub_mm), ang);
        faces.insert(
            f_plat,
            TopoAdvancedFace {
                id: f_plat,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(plat_orig, n_rad, Vector3::x()),
                },
                same_sense: true,
                bounds: vec![
                    TopoLoop {
                        id: {
                            let l = next_lid;
                            next_lid += 1;
                            l
                        },
                        is_outer_bound: true,
                        coedges: vec![
                            TopoOrientedCoEdge {
                                edge_id: (i + 1) as u32,
                                orientation: true,
                                pcurve_uv: None,
                            },
                            TopoOrientedCoEdge {
                                edge_id: (2 * k + j + 1) as u32,
                                orientation: true,
                                pcurve_uv: None,
                            },
                            TopoOrientedCoEdge {
                                edge_id: (k + i + 1) as u32,
                                orientation: false,
                                pcurve_uv: None,
                            },
                            TopoOrientedCoEdge {
                                edge_id: (2 * k + i + 1) as u32,
                                orientation: false,
                                pcurve_uv: None,
                            },
                        ],
                        orientation: true,
                    },
                    TopoLoop {
                        id: {
                            let l = next_lid;
                            next_lid += 1;
                            l
                        },
                        is_outer_bound: false,
                        coedges: vec![TopoOrientedCoEdge {
                            edge_id: er,
                            orientation: root_cw_on_plat,
                            pcurve_uv: None,
                        }],
                        orientation: true,
                    },
                ],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
        face_ids.push(f_plat);

        // Blade NURBS Skin Face
        let blade_surf = ExactSurface3D::BSplineSurfaceWithKnots {
            u_degree: nurbs0.u_degree,
            v_degree: nurbs0.v_degree,
            control_points: cp_rot,
            weights: None,
            u_unique_knots: u_uk.clone(),
            v_unique_knots: v_uk.clone(),
            u_multiplicities: u_m.clone(),
            v_multiplicities: v_m.clone(),
            u_closed: false,
            v_closed: false,
        };
        let c_mid_rot = rot_pt_x(Point3::from(c_mid), ang);
        let (pb_m, _, _, nb_m) = blade_surf.evaluate_d1(0.5, 0.25);
        let blade_same_sense = nb_m.dot(&(pb_m.coords - c_mid_rot.coords)) > 0.0;

        let u0_b = *u_uk.first().unwrap_or(&0.0);
        let u1_b = *u_uk.last().unwrap_or(&1.0);
        let v0_b = *v_uk.first().unwrap_or(&0.0);
        let v1_b = *v_uk.last().unwrap_or(&1.0);
        let (es_b_fwd, es_b_rev) = if !root_cw_on_plat { (v1_b, v0_b) } else { (v0_b, v1_b) };

        let f_blade = next_fid;
        next_fid += 1;
        faces.insert(
            f_blade,
            TopoAdvancedFace {
                id: f_blade,
                surface: blade_surf,
                same_sense: blade_same_sense,
                bounds: vec![TopoLoop {
                    id: {
                        let l = next_lid;
                        next_lid += 1;
                        l
                    },
                    is_outer_bound: true,
                    coedges: vec![
                        TopoOrientedCoEdge {
                            edge_id: er,
                            orientation: !root_cw_on_plat,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_b, v0_b),
                                dir: Vector2::new(0.0, v1_b - v0_b),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: es,
                            orientation: true,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_b, es_b_fwd),
                                dir: Vector2::new(u1_b - u0_b, 0.0),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: et,
                            orientation: !tip_ccw_outward,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u1_b, v0_b),
                                dir: Vector2::new(0.0, v1_b - v0_b),
                            }),
                        },
                        TopoOrientedCoEdge {
                            edge_id: es,
                            orientation: false,
                            pcurve_uv: Some(ParametricCurve2D::Line2D {
                                origin: Point2::new(u0_b, es_b_rev),
                                dir: Vector2::new(u1_b - u0_b, 0.0),
                            }),
                        },
                    ],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
        face_ids.push(f_blade);

        // Blade Tip Cap Face
        let f_tip = next_fid;
        next_fid += 1;
        let tip_orig = rot_pt_x(Point3::new(0.0, 0.0, r_tip_mm), ang);
        faces.insert(
            f_tip,
            TopoAdvancedFace {
                id: f_tip,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(tip_orig, n_rad, Vector3::x()),
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: {
                        let l = next_lid;
                        next_lid += 1;
                        l
                    },
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: et,
                        orientation: tip_ccw_outward,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                }],
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
        face_ids.push(f_tip);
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
    exact.validate_euler_poincare(1)?;
    let mut solid = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact);
    solid.name = feature_tag.to_string();
    solid.exact_brep = Some(exact);
    Ok(solid)
}

/// Build an exact **240° Cutaway Bypass OGV Stator Ring** (`ExactManifoldSolidBRep` + watertight mesh)
/// with planar platform facets around the 240° arc, exact `CYLINDRICAL_SURFACE` inner wall, and
/// `8` smooth radial NACA-0020 OGV airfoil struts sewn cleanly via `FACE_BOUND` inner loops!
#[allow(clippy::too_many_arguments)]
pub fn build_exact_stator_ring_brep(
    r_in_mm: f64,
    r_out_mm: f64,
    r_tip_mm: f64,
    axial_len_mm: f64,
    sector_deg: f64,
    strut_count: usize,
    chord_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let k = (strut_count * 2).max(8); // 16 outer flats -> 8 odd flats carry struts cleanly inside!
    let total_rad = sector_deg.to_radians();
    let dth = total_rad / (k as f64);
    let r_corner = r_out_mm / (0.5 * dth).cos();

    let mut vertices = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut faces = BTreeMap::new();
    let mut face_ids = Vec::new();
    let mut next_vid = 1u32;
    let mut next_eid = 1u32;
    let mut next_fid = 1u32;
    let mut next_lid = 1u32;

    let pt_x_ang = |x: f64, ang: f64, r: f64| -> Point3<f64> { Point3::new(x, -r * ang.sin(), r * ang.cos()) };
    let rot_vec_x = |v: Vector3<f64>, ang: f64| -> Vector3<f64> {
        let (s, c) = ang.sin_cos();
        Vector3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c)
    };
    let rot_pt_x = |pt: Point3<f64>, ang: f64| -> Point3<f64> {
        let (s, c) = ang.sin_cos();
        Point3::new(pt.x, pt.y * c - pt.z * s, pt.y * s + pt.z * c)
    };

    // Outer vertices: K+1 front (0..=K) and K+1 back (0..=K)
    let mut vf_out = Vec::with_capacity(k + 1);
    let mut vb_out = Vec::with_capacity(k + 1);
    for i in 0..=k {
        let ang = total_rad * (i as f64 / k as f64);
        let id_f = next_vid;
        next_vid += 1;
        let id_b = next_vid;
        next_vid += 1;
        vertices.insert(
            id_f,
            TopoVertex {
                id: id_f,
                point: pt_x_ang(0.0, ang, r_corner),
                tolerance: 1e-7,
            },
        );
        vertices.insert(
            id_b,
            TopoVertex {
                id: id_b,
                point: pt_x_ang(axial_len_mm, ang, r_corner),
                tolerance: 1e-7,
            },
        );
        vf_out.push(id_f);
        vb_out.push(id_b);
    }
    // Inner arc endpoints: front/back at theta=0 and theta=total_rad
    let vi_f0 = next_vid;
    next_vid += 1;
    let vi_f1 = next_vid;
    next_vid += 1;
    let vi_b0 = next_vid;
    next_vid += 1;
    let vi_b1 = next_vid;
    next_vid += 1;
    vertices.insert(
        vi_f0,
        TopoVertex {
            id: vi_f0,
            point: pt_x_ang(0.0, 0.0, r_in_mm),
            tolerance: 1e-7,
        },
    );
    vertices.insert(
        vi_f1,
        TopoVertex {
            id: vi_f1,
            point: pt_x_ang(0.0, total_rad, r_in_mm),
            tolerance: 1e-7,
        },
    );
    vertices.insert(
        vi_b0,
        TopoVertex {
            id: vi_b0,
            point: pt_x_ang(axial_len_mm, 0.0, r_in_mm),
            tolerance: 1e-7,
        },
    );
    vertices.insert(
        vi_b1,
        TopoVertex {
            id: vi_b1,
            point: pt_x_ang(axial_len_mm, total_rad, r_in_mm),
            tolerance: 1e-7,
        },
    );

    // Outer perimeter edges
    let mut ef_out = Vec::with_capacity(k);
    let mut eb_out = Vec::with_capacity(k);
    let mut eax_out = Vec::with_capacity(k + 1);
    for i in 0..k {
        let pf0 = vertices[&vf_out[i]].point;
        let pf1 = vertices[&vf_out[i + 1]].point;
        let eid_f = next_eid;
        next_eid += 1;
        edges.insert(
            eid_f,
            TopoEdge {
                id: eid_f,
                start_vertex_id: vf_out[i],
                end_vertex_id: vf_out[i + 1],
                curve_3d: ExactCurve3D::Line {
                    origin: pf0,
                    dir: (pf1 - pf0).normalize(),
                },
                t_start: 0.0,
                t_end: (pf1 - pf0).norm(),
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        ef_out.push(eid_f);

        let pb0 = vertices[&vb_out[i]].point;
        let pb1 = vertices[&vb_out[i + 1]].point;
        let eid_b = next_eid;
        next_eid += 1;
        edges.insert(
            eid_b,
            TopoEdge {
                id: eid_b,
                start_vertex_id: vb_out[i],
                end_vertex_id: vb_out[i + 1],
                curve_3d: ExactCurve3D::Line {
                    origin: pb0,
                    dir: (pb1 - pb0).normalize(),
                },
                t_start: 0.0,
                t_end: (pb1 - pb0).norm(),
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        eb_out.push(eid_b);
    }
    for i in 0..=k {
        let pf = vertices[&vf_out[i]].point;
        let eid_ax = next_eid;
        next_eid += 1;
        edges.insert(
            eid_ax,
            TopoEdge {
                id: eid_ax,
                start_vertex_id: vf_out[i],
                end_vertex_id: vb_out[i],
                curve_3d: ExactCurve3D::Line {
                    origin: pf,
                    dir: Vector3::x(),
                },
                t_start: 0.0,
                t_end: axial_len_mm,
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: feature_tag.to_string(),
            },
        );
        eax_out.push(eid_ax);
    }

    // Inner cylinder arcs & axial seams
    let ei_f_arc = next_eid;
    next_eid += 1;
    edges.insert(
        ei_f_arc,
        TopoEdge {
            id: ei_f_arc,
            start_vertex_id: vi_f0,
            end_vertex_id: vi_f1,
            curve_3d: ExactCurve3D::Circle {
                placement: Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), Vector3::x(), Vector3::z()),
                radius: r_in_mm,
            },
            t_start: 0.0,
            t_end: total_rad,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    let ei_b_arc = next_eid;
    next_eid += 1;
    edges.insert(
        ei_b_arc,
        TopoEdge {
            id: ei_b_arc,
            start_vertex_id: vi_b0,
            end_vertex_id: vi_b1,
            curve_3d: ExactCurve3D::Circle {
                placement: Axis2Placement3D::new(Point3::new(axial_len_mm, 0.0, 0.0), Vector3::x(), Vector3::z()),
                radius: r_in_mm,
            },
            t_start: 0.0,
            t_end: total_rad,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    let ei_ax0 = next_eid;
    next_eid += 1;
    edges.insert(
        ei_ax0,
        TopoEdge {
            id: ei_ax0,
            start_vertex_id: vi_f0,
            end_vertex_id: vi_b0,
            curve_3d: ExactCurve3D::Line {
                origin: vertices[&vi_f0].point,
                dir: Vector3::x(),
            },
            t_start: 0.0,
            t_end: axial_len_mm,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    let ei_ax1 = next_eid;
    next_eid += 1;
    edges.insert(
        ei_ax1,
        TopoEdge {
            id: ei_ax1,
            start_vertex_id: vi_f1,
            end_vertex_id: vi_b1,
            curve_3d: ExactCurve3D::Line {
                origin: vertices[&vi_f1].point,
                dir: Vector3::x(),
            },
            t_start: 0.0,
            t_end: axial_len_mm,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    // End-cut radial edges (theta=0 & theta=total_rad on front & back)
    let er_f0 = next_eid;
    next_eid += 1;
    edges.insert(
        er_f0,
        TopoEdge {
            id: er_f0,
            start_vertex_id: vi_f0,
            end_vertex_id: vf_out[0],
            curve_3d: ExactCurve3D::Line {
                origin: vertices[&vi_f0].point,
                dir: (vertices[&vf_out[0]].point - vertices[&vi_f0].point).normalize(),
            },
            t_start: 0.0,
            t_end: (vertices[&vf_out[0]].point - vertices[&vi_f0].point).norm(),
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    let er_f1 = next_eid;
    next_eid += 1;
    edges.insert(
        er_f1,
        TopoEdge {
            id: er_f1,
            start_vertex_id: vf_out[k],
            end_vertex_id: vi_f1,
            curve_3d: ExactCurve3D::Line {
                origin: vertices[&vf_out[k]].point,
                dir: (vertices[&vi_f1].point - vertices[&vf_out[k]].point).normalize(),
            },
            t_start: 0.0,
            t_end: (vertices[&vi_f1].point - vertices[&vf_out[k]].point).norm(),
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    let er_b0 = next_eid;
    next_eid += 1;
    edges.insert(
        er_b0,
        TopoEdge {
            id: er_b0,
            start_vertex_id: vi_b0,
            end_vertex_id: vb_out[0],
            curve_3d: ExactCurve3D::Line {
                origin: vertices[&vi_b0].point,
                dir: (vertices[&vb_out[0]].point - vertices[&vi_b0].point).normalize(),
            },
            t_start: 0.0,
            t_end: (vertices[&vb_out[0]].point - vertices[&vi_b0].point).norm(),
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );
    let er_b1 = next_eid;
    next_eid += 1;
    edges.insert(
        er_b1,
        TopoEdge {
            id: er_b1,
            start_vertex_id: vb_out[k],
            end_vertex_id: vi_b1,
            curve_3d: ExactCurve3D::Line {
                origin: vertices[&vb_out[k]].point,
                dir: (vertices[&vi_b1].point - vertices[&vb_out[k]].point).normalize(),
            },
            t_start: 0.0,
            t_end: (vertices[&vi_b1].point - vertices[&vb_out[k]].point).norm(),
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: feature_tag.to_string(),
        },
    );

    // Front C-cap (X=0, normal=-X -> CW in +X) & Back C-cap (X=axial_len, normal=+X -> CCW in +X)
    let mut front_ce = Vec::new();
    front_ce.push(TopoOrientedCoEdge {
        edge_id: er_f1,
        orientation: false,
        pcurve_uv: None,
    });
    for i in (0..k).rev() {
        front_ce.push(TopoOrientedCoEdge {
            edge_id: ef_out[i],
            orientation: false,
            pcurve_uv: None,
        });
    }
    front_ce.push(TopoOrientedCoEdge {
        edge_id: er_f0,
        orientation: false,
        pcurve_uv: None,
    });
    front_ce.push(TopoOrientedCoEdge {
        edge_id: ei_f_arc,
        orientation: true,
        pcurve_uv: None,
    });
    let f_front = next_fid;
    next_fid += 1;
    faces.insert(
        f_front,
        TopoAdvancedFace {
            id: f_front,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::origin(), -Vector3::x(), Vector3::z()),
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: {
                    let l = next_lid;
                    next_lid += 1;
                    l
                },
                is_outer_bound: true,
                coedges: front_ce,
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(f_front);

    let mut back_ce = Vec::new();
    back_ce.push(TopoOrientedCoEdge {
        edge_id: er_b0,
        orientation: true,
        pcurve_uv: None,
    });
    for &eb in eb_out.iter().take(k) {
        back_ce.push(TopoOrientedCoEdge {
            edge_id: eb,
            orientation: true,
            pcurve_uv: None,
        });
    }
    back_ce.push(TopoOrientedCoEdge {
        edge_id: er_b1,
        orientation: true,
        pcurve_uv: None,
    });
    back_ce.push(TopoOrientedCoEdge {
        edge_id: ei_b_arc,
        orientation: false,
        pcurve_uv: None,
    });
    let f_back = next_fid;
    next_fid += 1;
    faces.insert(
        f_back,
        TopoAdvancedFace {
            id: f_back,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::new(axial_len_mm, 0.0, 0.0), Vector3::x(), Vector3::z()),
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: {
                    let l = next_lid;
                    next_lid += 1;
                    l
                },
                is_outer_bound: true,
                coedges: back_ce,
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(f_back);

    // Inner bore cylinder wall (same_sense = false)
    let f_inner = next_fid;
    next_fid += 1;
    faces.insert(
        f_inner,
        TopoAdvancedFace {
            id: f_inner,
            surface: ExactSurface3D::Cylindrical {
                placement: Axis2Placement3D::new(Point3::origin(), Vector3::x(), Vector3::z()),
                radius: r_in_mm,
            },
            same_sense: false,
            bounds: vec![TopoLoop {
                id: {
                    let l = next_lid;
                    next_lid += 1;
                    l
                },
                is_outer_bound: true,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: ei_f_arc,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, 0.0),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: ei_ax0,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, 0.0),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: ei_b_arc,
                        orientation: true,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(0.0, axial_len_mm),
                            dir: Vector2::new(1.0, 0.0),
                        }),
                    },
                    TopoOrientedCoEdge {
                        edge_id: ei_ax1,
                        orientation: false,
                        pcurve_uv: Some(ParametricCurve2D::Line2D {
                            origin: Point2::new(total_rad, 0.0),
                            dir: Vector2::new(0.0, 1.0),
                        }),
                    },
                ],
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(f_inner);

    // 2 sector end-cut planar faces (theta = 0 & theta = total_rad)
    let f_cut0 = next_fid;
    next_fid += 1;
    faces.insert(
        f_cut0,
        TopoAdvancedFace {
            id: f_cut0,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::new(0.0, 0.0, r_in_mm), Vector3::y(), Vector3::z()),
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: {
                    let l = next_lid;
                    next_lid += 1;
                    l
                },
                is_outer_bound: true,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: er_f0,
                        orientation: true,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: eax_out[0],
                        orientation: true,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: er_b0,
                        orientation: false,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: ei_ax0,
                        orientation: false,
                        pcurve_uv: None,
                    },
                ],
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(f_cut0);

    let n_cut1 = rot_vec_x(-Vector3::y(), total_rad);
    let r_cut1 = rot_vec_x(Vector3::z(), total_rad);
    let f_cut1 = next_fid;
    next_fid += 1;
    faces.insert(
        f_cut1,
        TopoAdvancedFace {
            id: f_cut1,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(vertices[&vi_f1].point, n_cut1, r_cut1),
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: {
                    let l = next_lid;
                    next_lid += 1;
                    l
                },
                is_outer_bound: true,
                coedges: vec![
                    TopoOrientedCoEdge {
                        edge_id: er_f1,
                        orientation: true,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: ei_ax1,
                        orientation: true,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: er_b1,
                        orientation: false,
                        pcurve_uv: None,
                    },
                    TopoOrientedCoEdge {
                        edge_id: eax_out[k],
                        orientation: false,
                        pcurve_uv: None,
                    },
                ],
                orientation: true,
            }],
            provenance_feature: feature_tag.to_string(),
            rgb_color: None,
        },
    );
    face_ids.push(f_cut1);

    // Master OGV aerodynamic strut template (centered at X = axial_len_mm * 0.5, span R_out -> R_tip)
    let x_strut = axial_len_mm * 0.5;
    let n_span = 5usize;
    let n_half = 12usize;
    let mut strut_grid: Vec<Vec<Point3<f64>>> = Vec::with_capacity(n_span + 1);
    let mut strut_secs: Vec<Vec<Vector3<f64>>> = Vec::with_capacity(n_span + 1);
    for s in 0..=n_span {
        let f = s as f64 / n_span as f64;
        let z = r_out_mm + (r_tip_mm - r_out_mm) * f;
        let ring = sample_naca_section_at_z(z, chord_mm, 0.0, 0.5, 0.21, 0.0, x_strut, 0.0, n_half);
        let mut row: Vec<Point3<f64>> = ring.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect();
        row.push(row[0]);
        strut_grid.push(row);
        strut_secs.push(ring.into_iter().map(Vector3::from).collect());
    }
    let m_ring = strut_secs[0].len();
    let c0_raw: Vector3<f64> = strut_secs[0].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let c1_raw: Vector3<f64> = strut_secs[n_span].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let c_mid: Vector3<f64> = strut_secs[n_span / 2].iter().sum::<Vector3<f64>>() / (m_ring as f64);
    let u_deg = n_span.min(3);
    let v_deg = (strut_grid[0].len() - 1).min(3);
    let mut nurbs0 = global_bspline_surface_interp(&strut_grid, u_deg, v_deg)?;
    let (u_uk0, u_m0) = unique_knots_and_mults(&nurbs0.u_knots);
    let (v_uk0, v_m0) = unique_knots_and_mults(&nurbs0.v_knots);
    let chk = ExactSurface3D::BSplineSurfaceWithKnots {
        u_degree: nurbs0.u_degree,
        v_degree: nurbs0.v_degree,
        control_points: nurbs0.control_points.clone(),
        weights: None,
        u_unique_knots: u_uk0,
        v_unique_knots: v_uk0,
        u_multiplicities: u_m0,
        v_multiplicities: v_m0,
        u_closed: false,
        v_closed: false,
    };
    let (pm, _, _, nm) = chk.evaluate_d1(0.5, 0.25);
    if nm.dot(&(pm.coords - c_mid)) < 0.0 {
        for r in &mut strut_grid {
            r.reverse();
        }
        nurbs0 = global_bspline_surface_interp(&strut_grid, u_deg, v_deg)?;
    }
    let (u_uk, u_m) = unique_knots_and_mults(&nurbs0.u_knots);
    let (v_uk, v_m) = unique_knots_and_mults(&nurbs0.v_knots);

    for i in 0..k {
        let ang = total_rad * ((i as f64 + 0.5) / k as f64);
        let n_rad = rot_vec_x(Vector3::z(), ang);
        let plat_orig = rot_pt_x(Point3::new(0.0, 0.0, r_out_mm), ang);
        let mut bounds = vec![TopoLoop {
            id: {
                let l = next_lid;
                next_lid += 1;
                l
            },
            is_outer_bound: true,
            coedges: vec![
                TopoOrientedCoEdge {
                    edge_id: ef_out[i],
                    orientation: true,
                    pcurve_uv: None,
                },
                TopoOrientedCoEdge {
                    edge_id: eax_out[i + 1],
                    orientation: true,
                    pcurve_uv: None,
                },
                TopoOrientedCoEdge {
                    edge_id: eb_out[i],
                    orientation: false,
                    pcurve_uv: None,
                },
                TopoOrientedCoEdge {
                    edge_id: eax_out[i],
                    orientation: false,
                    pcurve_uv: None,
                },
            ],
            orientation: true,
        }];

        // Place OGV radial struts on the odd platform flats (8 evenly spaced struts across 240°)
        if i % 2 == 1 {
            let cp_rot: Vec<Vec<Point3<f64>>> = nurbs0
                .control_points
                .iter()
                .map(|row| row.iter().map(|&p| rot_pt_x(p, ang)).collect())
                .collect();
            let root_cps = cp_rot[0].clone();
            let tip_cps = cp_rot[cp_rot.len() - 1].clone();
            let seam_cps: Vec<Point3<f64>> = cp_rot.iter().map(|r| r[0]).collect();

            let vr = next_vid;
            next_vid += 1;
            let vt = next_vid;
            next_vid += 1;
            vertices.insert(
                vr,
                TopoVertex {
                    id: vr,
                    point: root_cps[0],
                    tolerance: 1e-6,
                },
            );
            vertices.insert(
                vt,
                TopoVertex {
                    id: vt,
                    point: tip_cps[0],
                    tolerance: 1e-6,
                },
            );

            let er = next_eid;
            next_eid += 1;
            let et = next_eid;
            next_eid += 1;
            let es = next_eid;
            next_eid += 1;
            edges.insert(
                er,
                TopoEdge {
                    id: er,
                    start_vertex_id: vr,
                    end_vertex_id: vr,
                    curve_3d: ExactCurve3D::BSplineWithKnots {
                        degree: nurbs0.v_degree,
                        control_points: root_cps,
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
                et,
                TopoEdge {
                    id: et,
                    start_vertex_id: vt,
                    end_vertex_id: vt,
                    curve_3d: ExactCurve3D::BSplineWithKnots {
                        degree: nurbs0.v_degree,
                        control_points: tip_cps,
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
                es,
                TopoEdge {
                    id: es,
                    start_vertex_id: vr,
                    end_vertex_id: vt,
                    curve_3d: ExactCurve3D::BSplineWithKnots {
                        degree: nurbs0.u_degree,
                        control_points: seam_cps,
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
                },
            );

            let c_root = rot_pt_x(Point3::from(c0_raw), ang);
            let c_tip = rot_pt_x(Point3::from(c1_raw), ang);
            let (er_p, er_d) = edges[&er].curve_3d.evaluate_d1(0.0);
            let root_cw_on_plat = (er_p.coords - c_root.coords).cross(&er_d).dot(&(-n_rad)) > 0.0;
            let (et_p, et_d) = edges[&et].curve_3d.evaluate_d1(0.0);
            let tip_ccw_outward = (et_p.coords - c_tip.coords).cross(&et_d).dot(&n_rad) > 0.0;

            bounds.push(TopoLoop {
                id: {
                    let l = next_lid;
                    next_lid += 1;
                    l
                },
                is_outer_bound: false,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: er,
                    orientation: root_cw_on_plat,
                    pcurve_uv: None,
                }],
                orientation: true,
            });

            let strut_surf = ExactSurface3D::BSplineSurfaceWithKnots {
                u_degree: nurbs0.u_degree,
                v_degree: nurbs0.v_degree,
                control_points: cp_rot,
                weights: None,
                u_unique_knots: u_uk.clone(),
                v_unique_knots: v_uk.clone(),
                u_multiplicities: u_m.clone(),
                v_multiplicities: v_m.clone(),
                u_closed: false,
                v_closed: false,
            };
            let c_mid_rot = rot_pt_x(Point3::from(c_mid), ang);
            let (pm, _, _, nm) = strut_surf.evaluate_d1(0.5, 0.25);
            let strut_ss = nm.dot(&(pm.coords - c_mid_rot.coords)) > 0.0;

            let u0_s = *u_uk.first().unwrap_or(&0.0);
            let u1_s = *u_uk.last().unwrap_or(&1.0);
            let v0_s = *v_uk.first().unwrap_or(&0.0);
            let v1_s = *v_uk.last().unwrap_or(&1.0);
            let (es_s_fwd, es_s_rev) = if !root_cw_on_plat { (v1_s, v0_s) } else { (v0_s, v1_s) };

            let f_strut = next_fid;
            next_fid += 1;
            faces.insert(
                f_strut,
                TopoAdvancedFace {
                    id: f_strut,
                    surface: strut_surf,
                    same_sense: strut_ss,
                    bounds: vec![TopoLoop {
                        id: {
                            let l = next_lid;
                            next_lid += 1;
                            l
                        },
                        is_outer_bound: true,
                        coedges: vec![
                            TopoOrientedCoEdge {
                                edge_id: er,
                                orientation: !root_cw_on_plat,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(u0_s, v0_s),
                                    dir: Vector2::new(0.0, v1_s - v0_s),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: es,
                                orientation: true,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(u0_s, es_s_fwd),
                                    dir: Vector2::new(u1_s - u0_s, 0.0),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: et,
                                orientation: !tip_ccw_outward,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(u1_s, v0_s),
                                    dir: Vector2::new(0.0, v1_s - v0_s),
                                }),
                            },
                            TopoOrientedCoEdge {
                                edge_id: es,
                                orientation: false,
                                pcurve_uv: Some(ParametricCurve2D::Line2D {
                                    origin: Point2::new(u0_s, es_s_rev),
                                    dir: Vector2::new(u1_s - u0_s, 0.0),
                                }),
                            },
                        ],
                        orientation: true,
                    }],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: None,
                },
            );
            face_ids.push(f_strut);

            let f_tip = next_fid;
            next_fid += 1;
            faces.insert(
                f_tip,
                TopoAdvancedFace {
                    id: f_tip,
                    surface: ExactSurface3D::Plane {
                        placement: Axis2Placement3D::new(
                            rot_pt_x(Point3::new(0.0, 0.0, r_tip_mm), ang),
                            n_rad,
                            Vector3::x(),
                        ),
                    },
                    same_sense: true,
                    bounds: vec![TopoLoop {
                        id: {
                            let l = next_lid;
                            next_lid += 1;
                            l
                        },
                        is_outer_bound: true,
                        coedges: vec![TopoOrientedCoEdge {
                            edge_id: et,
                            orientation: tip_ccw_outward,
                            pcurve_uv: None,
                        }],
                        orientation: true,
                    }],
                    provenance_feature: feature_tag.to_string(),
                    rgb_color: None,
                },
            );
            face_ids.push(f_tip);
        }

        let f_plat = next_fid;
        next_fid += 1;
        faces.insert(
            f_plat,
            TopoAdvancedFace {
                id: f_plat,
                surface: ExactSurface3D::Plane {
                    placement: Axis2Placement3D::new(plat_orig, n_rad, Vector3::x()),
                },
                same_sense: true,
                bounds,
                provenance_feature: feature_tag.to_string(),
                rgb_color: None,
            },
        );
        face_ids.push(f_plat);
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
    exact.validate_euler_poincare(0)?;
    let mut solid = crate::exact_tessellator::tessellate_exact_brep_to_solid(&exact);
    solid.name = feature_tag.to_string();
    solid.exact_brep = Some(exact);
    Ok(solid)
}

/// Build an exact **Machined Rotor Blisk** (legacy alias helper)
pub fn build_axisymmetric_disk_with_collar(
    prof_rz: &[[f64; 2]],
    axis: [f64; 3],
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    revolve_profile_brep(prof_rz, [0.0; 3], axis, 360.0, feature_tag)
}
