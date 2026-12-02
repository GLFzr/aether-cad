use aether_kernel::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, TopoAdvancedFace, TopoEdge, TopoLoop,
    TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// CNC Tube Bender universal YBC / LRA manufacturing instruction row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TubeBenderYbcInstruction {
    pub bend_index: usize,
    pub y_feed_straight_mm: f64,
    pub b_plane_rotation_deg: f64,
    pub c_bend_angle_deg: f64,
    pub clr_radius_mm: f64,
}

/// Convert 3D tube centerline waypoints into YBC/LRA CNC bending instructions,
/// enforcing minimum clamp straight length and CLR bend radius.
pub fn compute_tube_bending_ybc_table(
    waypoints: &[Point3<f64>],
    clr_radius_mm: f64,
    min_clamp_straight_mm: f64,
) -> Result<Vec<TubeBenderYbcInstruction>, String> {
    if waypoints.len() < 3 {
        return Err("Tube routing requires at least 3 waypoints to form a bend.".into());
    }
    let mut table = Vec::new();
    let mut prev_bend_normal: Option<Vector3<f64>> = None;
    let mut prev_tangent_cutback = 0.0;

    for i in 1..(waypoints.len() - 1) {
        let p_prev = waypoints[i - 1];
        let p_curr = waypoints[i];
        let p_next = waypoints[i + 1];

        let v1 = (p_curr - p_prev).normalize();
        let v2 = (p_next - p_curr).normalize();
        let seg_len = (p_curr - p_prev).norm();

        let cos_c = v1.dot(&v2).clamp(-1.0, 1.0);
        let c_rad = cos_c.acos();
        let c_deg = c_rad.to_degrees();

        let cutback = clr_radius_mm * (c_rad * 0.5).tan();
        let y_straight = seg_len - prev_tangent_cutback - cutback;

        if y_straight < min_clamp_straight_mm {
            return Err(format!(
                "DFM-TUBE-001 Violation at bend #{}: straight clamping segment Y = {:.2}mm is shorter than machine minimum {:.2}mm! Increase waypoint distance or reduce CLR.",
                i, y_straight, min_clamp_straight_mm
            ));
        }

        let cross = v1.cross(&v2);
        let curr_normal = if cross.norm_squared() > 1e-14 {
            cross.normalize()
        } else {
            Vector3::z()
        };
        let b_deg = if let Some(prev_n) = prev_bend_normal {
            let sin_b = prev_n.cross(&curr_normal).dot(&v1);
            let cos_b = prev_n.dot(&curr_normal);
            sin_b.atan2(cos_b).to_degrees()
        } else {
            0.0
        };

        table.push(TubeBenderYbcInstruction {
            bend_index: i,
            y_feed_straight_mm: y_straight,
            b_plane_rotation_deg: b_deg,
            c_bend_angle_deg: c_deg,
            clr_radius_mm,
        });

        prev_bend_normal = Some(curr_normal);
        prev_tangent_cutback = cutback;
    }

    Ok(table)
}

/// Generate an exact STEP-exportable B-Rep representation of the routed hydraulic tube
/// composed of `CYLINDRICAL_SURFACE` straight runs and `TOROIDAL_SURFACE` bend elbows.
pub fn build_tube_exact_brep(
    name: &str,
    waypoints: &[Point3<f64>],
    outer_radius_mm: f64,
    clr_radius_mm: f64,
) -> Result<ExactManifoldSolidBRep, String> {
    let ybc = compute_tube_bending_ybc_table(waypoints, clr_radius_mm, 5.0)?;
    let mut vertices = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut faces = BTreeMap::new();
    let mut face_ids = Vec::new();
    let mut vid = 1u32;
    let mut fid = 1u32;

    for (i, (eid, pair)) in (1u32..).zip(waypoints.windows(2)).enumerate() {
        let p0 = pair[0];
        let p1 = pair[1];
        let dir = (p1 - p0).normalize();
        let ax = Axis2Placement3D::new(p0, dir, Vector3::x());

        let va = vid;
        vid += 1;
        let vb = vid;
        vid += 1;
        vertices.insert(
            va,
            TopoVertex {
                id: va,
                point: p0 + ax.ref_direction_x * outer_radius_mm,
                tolerance: 1e-7,
            },
        );
        vertices.insert(
            vb,
            TopoVertex {
                id: vb,
                point: p1 + ax.ref_direction_x * outer_radius_mm,
                tolerance: 1e-7,
            },
        );

        let e_seam = eid;
        edges.insert(
            e_seam,
            TopoEdge {
                id: e_seam,
                start_vertex_id: va,
                end_vertex_id: vb,
                curve_3d: ExactCurve3D::Line {
                    origin: vertices[&va].point,
                    dir,
                },
                t_start: 0.0,
                t_end: (p1 - p0).norm(),
                same_sense: true,
                tolerance: 1e-7,
                provenance_feature: format!("TubeStraight_{}", i),
            },
        );

        let cyl_fid = fid;
        fid += 1;
        faces.insert(
            cyl_fid,
            TopoAdvancedFace {
                id: cyl_fid,
                surface: ExactSurface3D::Cylindrical {
                    placement: ax,
                    radius: outer_radius_mm,
                },
                same_sense: true,
                bounds: vec![TopoLoop {
                    id: cyl_fid * 10,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: e_seam,
                        orientation: true,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                }],
                provenance_feature: format!("TubeStraight_{}", i),
                rgb_color: Some([0.82, 0.72, 0.30]),
            },
        );
        face_ids.push(cyl_fid);

        if i < ybc.len() {
            let p_bend = waypoints[i + 1];
            let p_next = waypoints[i + 2];
            let v1 = (p_bend - p0).normalize();
            let v2 = (p_next - p_bend).normalize();
            let normal = v1.cross(&v2).normalize();
            let bisector = (v2 - v1).normalize();
            let c_rad = ybc[i].c_bend_angle_deg.to_radians();
            let dist_to_center = clr_radius_mm / (c_rad * 0.5).cos().max(0.1);
            let torus_center = p_bend + bisector * dist_to_center;
            let torus_ax = Axis2Placement3D::new(torus_center, normal, -bisector);
            let tor_fid = fid;
            fid += 1;
            faces.insert(
                tor_fid,
                TopoAdvancedFace {
                    id: tor_fid,
                    surface: ExactSurface3D::Toroidal {
                        placement: torus_ax,
                        major_radius: clr_radius_mm,
                        minor_radius: outer_radius_mm,
                    },
                    same_sense: true,
                    bounds: vec![TopoLoop {
                        id: tor_fid * 10,
                        is_outer_bound: true,
                        coedges: vec![TopoOrientedCoEdge {
                            edge_id: e_seam,
                            orientation: true,
                            pcurve_uv: None,
                        }],
                        orientation: true,
                    }],
                    provenance_feature: format!("TubeElbow_{}", i + 1),
                    rgb_color: Some([0.82, 0.72, 0.30]),
                },
            );
            face_ids.push(tor_fid);
        }
    }

    Ok(ExactManifoldSolidBRep {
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tube_ybc_table_and_dfm_guard() {
        let good_pts = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(100.0, 0.0, 0.0),
            Point3::new(100.0, 120.0, 0.0),
            Point3::new(100.0, 120.0, 90.0),
        ];
        let ybc = compute_tube_bending_ybc_table(&good_pts, 25.0, 20.0).unwrap();
        assert_eq!(ybc.len(), 2);
        assert!((ybc[0].c_bend_angle_deg - 90.0).abs() < 1e-6);
        assert!((ybc[1].b_plane_rotation_deg.abs() - 90.0).abs() < 1e-6);

        let bad_pts = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(30.0, 0.0, 0.0),
            Point3::new(30.0, 100.0, 0.0),
        ];
        let err = compute_tube_bending_ybc_table(&bad_pts, 25.0, 20.0).unwrap_err();
        assert!(err.contains("DFM-TUBE-001"));
    }
}
