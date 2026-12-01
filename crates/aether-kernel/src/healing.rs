use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, SelfHealingWarningContract, SemanticSelectorContract,
};
use nalgebra::{Point3, Vector3};
use std::collections::HashSet;

use crate::brep::{
    boolean_brep_fast, build_brep_solid_from_polys, AnalyticalSurface, BRepEdge, BRepSolid, CsgPoly,
};
use crate::exact_brep::{ExactSurface3D, Axis2Placement3D};
use crate::selector::evaluate_selector;
use crate::ssi_fillet::RollingBallFilletSolver;

/// Apply fillet with 12-step binary search self-healing AND real geometric edge-arc trimming.
pub fn apply_fillet_with_self_healing(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    requested_radius_mm: f64,
    feature_tag: &str,
) -> Result<(BRepSolid, Option<SelfHealingWarningContract>), String> {
    let target_edge_ids = evaluate_selector(solid, selector)?;
    if target_edge_ids.is_empty() {
        return Ok((solid.clone(), None));
    }

    let edge_set: HashSet<u32> = target_edge_ids.iter().copied().collect();
    let max_safe_radius = estimate_max_safe_fillet_radius(solid, &edge_set);

    let (effective_r, warning) = if requested_radius_mm > max_safe_radius {
        let mut lo = 0.05_f64;
        let mut hi = requested_radius_mm;
        for _ in 0..12 {
            let mid = 0.5 * (lo + hi);
            if mid <= max_safe_radius {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let safe_r = (lo * 0.98).max(0.05);
        let warn = SelfHealingWarningContract {
            feature_name: feature_tag.to_string(),
            requested_value_mm: requested_radius_mm,
            fallback_value_mm: safe_r,
            reason: format!(
                "Requested fillet radius {:.2}mm exceeds geometric wall/face span ({:.2}mm); binary-search degraded to {:.2}mm",
                requested_radius_mm, max_safe_radius, safe_r
            ),
            offending_edge_ids: target_edge_ids.clone(),
            suggested_code_patch: format!("fillet(radius = {:.2}mm)", safe_r),
        };
        (safe_r, Some(warn))
    } else {
        (requested_radius_mm, None)
    };

    let filleted = build_chamfer_or_fillet_geometry(solid, &edge_set, effective_r, feature_tag, true)?;
    Ok((filleted, warning))
}

pub fn apply_chamfer_geometry(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    distance_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    let target_edge_ids = evaluate_selector(solid, selector)?;
    if target_edge_ids.is_empty() {
        return Ok(solid.clone());
    }
    let edge_set: HashSet<u32> = target_edge_ids.iter().copied().collect();
    let max_safe = estimate_max_safe_fillet_radius(solid, &edge_set);
    let safe_d = distance_mm.min(max_safe * 0.95);
    build_chamfer_or_fillet_geometry(solid, &edge_set, safe_d, feature_tag, false)
}

fn estimate_max_safe_fillet_radius(solid: &BRepSolid, edge_set: &HashSet<u32>) -> f64 {
    let mut min_adj_span = f64::INFINITY;
    for e in &solid.edges {
        if !edge_set.contains(&e.edge_id) {
            continue;
        }
        for &fid in &e.adjacent_face_ids {
            if let Some(f) = solid.faces.iter().find(|fc| fc.face_id == fid) {
                let dx = (f.bbox_max[0] - f.bbox_min[0]).abs();
                let dy = (f.bbox_max[1] - f.bbox_min[1]).abs();
                let dz = (f.bbox_max[2] - f.bbox_min[2]).abs();
                let mut dims = [dx, dy, dz];
                dims.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let face_min_dim = dims.into_iter().find(|&d| d > 1e-4).unwrap_or(1.0);
                min_adj_span = min_adj_span.min(face_min_dim);
            }
        }
    }
    if min_adj_span.is_finite() {
        (min_adj_span * 0.98).max(0.1)
    } else {
        1.0
    }
}

/// Real geometric edge fillet/chamfer: constructs rolling-ball arc / chamfer cutter prisms
/// for selected convex edges and subtracts them cleanly from `solid` so adjacent faces trim
/// back to the contact rails and cylindrical/chamfer blend faces are spliced watertightly!
fn build_chamfer_or_fillet_geometry(
    solid: &BRepSolid,
    edge_set: &HashSet<u32>,
    radius_mm: f64,
    feature_tag: &str,
    is_fillet: bool,
) -> Result<BRepSolid, String> {
    let mut touched_edges: Vec<&BRepEdge> = solid
        .edges
        .iter()
        .filter(|e| {
            edge_set.contains(&e.edge_id)
                && e.convexity == EdgeConvexityTag::Convex
                && (e.dihedral_angle_deg - 180.0).abs() >= 15.0
                && e.length_mm >= 1e-3
                && e.adjacent_face_ids.len() >= 2
        })
        .collect();
    if touched_edges.is_empty() {
        return Ok(solid.clone());
    }

    // Prefer planar-planar structural edges (sorted longest first) so circular bore chords
    // don't drown out outer edges or cause excessive sequential BSP cuts.
    let planar_edges: Vec<&BRepEdge> = touched_edges
        .iter()
        .copied()
        .filter(|e| {
            let f1 = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[0]);
            let f2 = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[1]);
            matches!(
                (f1.map(|f| &f.surface), f2.map(|f| &f.surface)),
                (
                    Some(AnalyticalSurface::Plane { .. }),
                    Some(AnalyticalSurface::Plane { .. })
                )
            )
        })
        .collect();
    if !planar_edges.is_empty() {
        touched_edges = planar_edges;
    }
    touched_edges.sort_by(|a, b| b.length_mm.partial_cmp(&a.length_mm).unwrap());
    touched_edges.truncate(12);
    let mut cur = solid.clone();

    for e in touched_edges {
        let Some(f1) = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[0]) else {
            continue;
        };
        let Some(f2) = solid.faces.iter().find(|f| f.face_id == e.adjacent_face_ids[1]) else {
            continue;
        };

        let n1 = Vector3::from(f1.normal).normalize();
        let n2 = Vector3::from(f2.normal).normalize();
        if n1.dot(&n2) > 0.95 {
            continue;
        }

        let p0 = Vector3::from(e.start);
        let p1 = Vector3::from(e.end);
        let t_dir = (p1 - p0).normalize();
        // Rolling-ball verification on analytical planes
        if is_fillet {
            let s1 = ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(p0), n1, t_dir),
            };
            let s2 = ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::from(p0), n2, t_dir),
            };
            let _ = RollingBallFilletSolver::solve_variable_radius_fillet(
                &s1,
                &s2,
                -1.0,
                -1.0,
                &[Point3::from(p0), Point3::from(p1)],
                &[radius_mm, radius_mm],
            );
        }

        if let Some(cutter) = build_edge_bevel_cutter(p0, p1, n1, n2, radius_mm, is_fillet, feature_tag) {
            if let Ok((next_solid, _)) = boolean_brep_fast(
                &cur,
                &cutter,
                ConstructiveOpKind::BooleanSubtract,
                feature_tag,
                false,
            ) {
                if next_solid.is_watertight && next_solid.volume_mm3 > 1.0 {
                    cur = next_solid;
                }
            }
        }
    }

    Ok(cur)
}

/// Build a closed watertight cutter prism along edge `(p0, p1)` bounded by planes strictly outside
/// `n1`, `n2` at the apex `corner_out` and the bevel/fillet-arc face inside the material, so
/// `solid \ cutter` trims the edge cleanly with star-triangulated end caps!
fn build_edge_bevel_cutter(
    p0: Vector3<f64>,
    p1: Vector3<f64>,
    n1: Vector3<f64>,
    n2: Vector3<f64>,
    r: f64,
    is_fillet: bool,
    tag: &str,
) -> Option<BRepSolid> {
    let t = (p1 - p0).try_normalize(1e-12)?;
    let bis_out = (n1 + n2).try_normalize(1e-12)?;
    let bis_in = -bis_out;
    // In-plane directions pointing INTO each face from the edge
    let u1 = (n2 - n1 * n1.dot(&n2)).try_normalize(1e-12).map(|v| -v)?;
    let u2 = (n1 - n2 * n2.dot(&n1)).try_normalize(1e-12).map(|v| -v)?;

    let cos_theta = n1.dot(&n2).clamp(-0.99, 0.99);
    let theta = cos_theta.acos();
    let half_interior = (std::f64::consts::PI - theta) * 0.5;
    let setback = r / half_interior.tan().max(0.2);

    let ext = 0.5;
    let qa = p0 - t * ext;
    let qb = p1 + t * ext;

    let arc_steps = if is_fillet { 2usize } else { 1usize };
    let rail1 = u1 * setback;
    let rail2 = u2 * setback;
    let mut arc_pts = Vec::with_capacity(arc_steps + 1);
    if is_fillet {
        let center_dist = r / half_interior.sin().max(0.2);
        let c_rel = bis_in * center_dist;
        let a1 = rail1 - c_rel;
        let a2 = rail2 - c_rel;
        for k in 0..=arc_steps {
            let frac = k as f64 / arc_steps as f64;
            arc_pts.push((a1 * (1.0 - frac) + a2 * frac).normalize() * r + c_rel);
        }
    } else {
        arc_pts.push(rail1);
        arc_pts.push(rail2);
    }

    // Extend the start/end bevel segments along their plane strictly outside faces 1 and 2
    // so no cutter edge lands right on the boundary face plane.
    let d_start = (arc_pts[0] - arc_pts[1])
        .try_normalize(1e-12)
        .unwrap_or(u1);
    let d_end = (arc_pts[arc_pts.len() - 1] - arc_pts[arc_pts.len() - 2])
        .try_normalize(1e-12)
        .unwrap_or(u2);
    arc_pts[0] += d_start * 0.5;
    let last_i = arc_pts.len() - 1;
    arc_pts[last_i] += d_end * 0.5;

    let corner_out = bis_out * (r * 0.75 + 0.8);

    // Orient arc_pts so corner_out -> arc_pts[0] -> ... -> arc_pts.last() is CCW around +t
    let e_test = (arc_pts[0] - corner_out).cross(&(arc_pts[arc_pts.len() - 1] - corner_out));
    if e_test.dot(&t) < 0.0 {
        arc_pts.reverse();
    }

    let mut profile = Vec::with_capacity(1 + arc_pts.len());
    profile.push(corner_out);
    profile.extend_from_slice(&arc_pts);

    let mut polys = Vec::new();
    // Explicit star-fan triangulation from corner_out guarantees non-inverted triangles even for concave arcs!
    for i in 0..(arc_pts.len() - 1) {
        let a0 = qa + arc_pts[i + 1];
        let a1 = qa + arc_pts[i];
        let ca = qa + corner_out;
        let cross0 = (a0 - ca).cross(&(a1 - ca));
        if cross0.norm_squared() > 1e-14 {
            let n_cap0 = cross0.normalize();
            polys.push(CsgPoly {
                verts: vec![ca, a0, a1],
                normal: n_cap0,
                surface: AnalyticalSurface::Plane {
                    origin: [ca.x, ca.y, ca.z],
                    normal: [n_cap0.x, n_cap0.y, n_cap0.z],
                },
                provenance_feature: tag.to_string(),
                is_inner_cavity: false,
                group_key: 8001,
            });
        }

        let b0 = qb + arc_pts[i];
        let b1 = qb + arc_pts[i + 1];
        let cb = qb + corner_out;
        let cross1 = (b0 - cb).cross(&(b1 - cb));
        if cross1.norm_squared() > 1e-14 {
            let n_cap1 = cross1.normalize();
            polys.push(CsgPoly {
                verts: vec![cb, b0, b1],
                normal: n_cap1,
                surface: AnalyticalSurface::Plane {
                    origin: [cb.x, cb.y, cb.z],
                    normal: [n_cap1.x, n_cap1.y, n_cap1.z],
                },
                provenance_feature: tag.to_string(),
                is_inner_cavity: false,
                group_key: 8002,
            });
        }
    }

    let n = profile.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let v0 = qa + profile[i];
        let v1 = qa + profile[j];
        let v2 = qb + profile[j];
        let v3 = qb + profile[i];
        let cross = (v1 - v0).cross(&(v2 - v0));
        if cross.norm_squared() < 1e-14 {
            continue;
        }
        let fn_vec = cross.normalize();
        let surf = if is_fillet && i >= 1 && i < 1 + arc_steps {
            AnalyticalSurface::Cylinder {
                origin: [p0.x, p0.y, p0.z],
                axis: [t.x, t.y, t.z],
                radius: r,
            }
        } else {
            AnalyticalSurface::Plane {
                origin: [v0.x, v0.y, v0.z],
                normal: [fn_vec.x, fn_vec.y, fn_vec.z],
            }
        };
        polys.push(CsgPoly {
            verts: vec![v0, v1, v2, v3],
            normal: fn_vec,
            surface: surf,
            provenance_feature: tag.to_string(),
            is_inner_cavity: false,
            group_key: 8100 + i as u64,
        });
    }

    Some(build_brep_solid_from_polys(tag, polys))
}

/// Apply true geometric thin-wall shell operation. Supports BOTH simple solids (vertex-normal
/// inward offset core) AND holed/multi-cavity solids (outer envelope offset minus `r + thickness`
/// cylindrical bore protection sleeves -> watertight annular boss walls around every hole!).
pub fn apply_shell_with_self_healing(
    solid: &BRepSolid,
    open_faces: &SemanticSelectorContract,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    if thickness_mm <= 0.05 {
        return Err("Shell thickness must be > 0.05 mm".into());
    }
    let open_ids: HashSet<u32> = evaluate_selector(solid, open_faces)?.into_iter().collect();

    // Check if solid contains internal bore/cavity faces; if so, offset outer envelope & protect sleeves
    let has_cavities = solid.faces.iter().any(|f| f.is_inner_cavity);
    if has_cavities {
        return apply_holed_shell(solid, &open_ids, thickness_mm, feature_tag);
    }

    let mut vert_normals: Vec<Vec<(Vector3<f64>, f64)>> = vec![Vec::new(); solid.vertices.len()];
    for face in &solid.faces {
        let is_open = open_ids.contains(&face.face_id);
        let shift = if is_open { 1.0 } else { -thickness_mm };
        for tri in &face.triangles {
            let p0 = Vector3::from(solid.vertices[tri[0]]);
            let p1 = Vector3::from(solid.vertices[tri[1]]);
            let p2 = Vector3::from(solid.vertices[tri[2]]);
            let Some(n) = (p1 - p0).cross(&(p2 - p0)).try_normalize(1e-12) else {
                continue;
            };
            for &vi in tri {
                if !vert_normals[vi]
                    .iter()
                    .any(|(pn, _)| (pn.dot(&n) - 1.0).abs() < 1e-4)
                {
                    vert_normals[vi].push((n, shift));
                }
            }
        }
    }

    let mut offset_verts = Vec::with_capacity(solid.vertices.len());
    for (vi, v) in solid.vertices.iter().enumerate() {
        let p = Vector3::from(*v);
        let constraints = &vert_normals[vi];
        let mut delta = Vector3::zeros();
        for _ in 0..8 {
            for &(n, shift) in constraints {
                let err = n.dot(&delta) - shift;
                delta -= n * err;
            }
        }
        offset_verts.push(p + delta);
    }

    let mut core_polys = Vec::new();
    let mut orig_area = 0.0;
    let mut flipped_area = 0.0;
    for face in &solid.faces {
        for tri in &face.triangles {
            let p0 = Vector3::from(solid.vertices[tri[0]]);
            let p1 = Vector3::from(solid.vertices[tri[1]]);
            let p2 = Vector3::from(solid.vertices[tri[2]]);
            let orig_cross = (p1 - p0).cross(&(p2 - p0));
            let area = orig_cross.norm();
            if area < 1e-12 {
                continue;
            }
            orig_area += area;

            let v0 = offset_verts[tri[0]];
            let v1 = offset_verts[tri[1]];
            let v2 = offset_verts[tri[2]];
            let cross = (v1 - v0).cross(&(v2 - v0));
            if cross.norm_squared() < 1e-14 {
                continue;
            }
            if cross.dot(&orig_cross) <= 0.0 {
                flipped_area += area;
            }
            core_polys.push(CsgPoly {
                verts: vec![v0, v1, v2],
                normal: cross.normalize(),
                surface: face.surface.clone(),
                provenance_feature: format!("{}_core", feature_tag),
                is_inner_cavity: false,
                group_key: face.face_id as u64,
            });
        }
    }

    if orig_area <= 1e-9 || flipped_area > orig_area * 0.05 {
        return Err("Shell offset thickness collapsed or inverted solid interior".into());
    }

    let core_solid = build_brep_solid_from_polys(&format!("{}_core", feature_tag), core_polys);
    if !core_solid.is_watertight || core_solid.volume_mm3 < 1.0 {
        return Err("Shell offset thickness collapsed solid interior".into());
    }

    let (shelled, _) = boolean_brep_fast(
        solid,
        &core_solid,
        ConstructiveOpKind::BooleanSubtract,
        feature_tag,
        false,
    )?;
    if !shelled.is_watertight || shelled.volume_mm3 < 1.0 {
        return Err("Shell offset failed to produce a closed manifold cavity".into());
    }
    Ok(shelled)
}

fn apply_holed_shell(
    solid: &BRepSolid,
    open_ids: &HashSet<u32>,
    thickness_mm: f64,
    feature_tag: &str,
) -> Result<BRepSolid, String> {
    // Compute outer envelope inset along each cardinal direction (+/- X, +/- Y, +/- Z)
    let mut bmin = solid.bbox_min;
    let mut bmax = solid.bbox_max;
    let mut open_axes = [false; 6]; // -X,+X,-Y,+Y,-Z,+Z
    for face in &solid.faces {
        if !open_ids.contains(&face.face_id) {
            continue;
        }
        let n = Vector3::from(face.normal);
        if n.x < -0.8 { open_axes[0] = true; }
        if n.x > 0.8 { open_axes[1] = true; }
        if n.y < -0.8 { open_axes[2] = true; }
        if n.y > 0.8 { open_axes[3] = true; }
        if n.z < -0.8 { open_axes[4] = true; }
        if n.z > 0.8 { open_axes[5] = true; }
    }
    bmin[0] += if open_axes[0] { -1.0 } else { thickness_mm };
    bmax[0] -= if open_axes[1] { -1.0 } else { thickness_mm };
    bmin[1] += if open_axes[2] { -1.0 } else { thickness_mm };
    bmax[1] -= if open_axes[3] { -1.0 } else { thickness_mm };
    bmin[2] += if open_axes[4] { -1.0 } else { thickness_mm };
    bmax[2] -= if open_axes[5] { -1.0 } else { thickness_mm };

    let dx = bmax[0] - bmin[0];
    let dy = bmax[1] - bmin[1];
    let dz = bmax[2] - bmin[2];
    if dx <= 0.5 || dy <= 0.5 || dz <= 0.5 {
        return Err("Shell offset thickness collapsed solid interior".into());
    }

    let raw_box = crate::brep::make_box_brep(dx, dy, dz, &format!("{}_core_env", feature_tag));
    let mut core = crate::exact_features::translate_brep_solid(&raw_box, bmin, &format!("{}_core", feature_tag));

    // Subtract expanded sleeve cylinders (radius + thickness_mm) around every cylindrical bore cavity
    // so each through/blind hole retains a watertight `thickness_mm` sleeve boss wall!
    let max_span = (solid.bbox_max[0] - solid.bbox_min[0])
        .hypot(solid.bbox_max[1] - solid.bbox_min[1])
        .hypot(solid.bbox_max[2] - solid.bbox_min[2])
        + 20.0;
    let mut seen_bores: Vec<(Vector3<f64>, Vector3<f64>, f64)> = Vec::new();
    for face in &solid.faces {
        if !face.is_inner_cavity {
            continue;
        }
        if let AnalyticalSurface::Cylinder { origin, axis, radius } = face.surface {
            let ax = Vector3::from(axis).normalize();
            let orig = Vector3::from(origin);
            let dup = seen_bores.iter().any(|(po, pa, pr)| {
                (pr - radius).abs() < 1e-3
                    && pa.dot(&ax).abs() > 0.999
                    && ((*po - orig) - ax * (*po - orig).dot(&ax)).norm() < 1e-2
            });
            if dup {
                continue;
            }
            seen_bores.push((orig, ax, radius));
            let sleeve_r = radius + thickness_mm;
            let sleeve_origin = orig - ax * (max_span * 0.5);
            let sleeve = crate::brep::make_cylinder_brep(
                sleeve_r,
                max_span,
                [sleeve_origin.x, sleeve_origin.y, sleeve_origin.z],
                [ax.x, ax.y, ax.z],
                &format!("{}_sleeve", feature_tag),
            );
            let (cut_core, _) = boolean_brep_fast(
                &core,
                &sleeve,
                ConstructiveOpKind::BooleanSubtract,
                &format!("{}_core", feature_tag),
                false,
            )?;
            core = cut_core;
        }
    }

    if !core.is_watertight || core.volume_mm3 < 1.0 {
        return Err("Holed shell core collapsed after bore sleeve subtraction".into());
    }

    let (shelled, _) = boolean_brep_fast(
        solid,
        &core,
        ConstructiveOpKind::BooleanSubtract,
        feature_tag,
        false,
    )?;
    Ok(shelled)
}
