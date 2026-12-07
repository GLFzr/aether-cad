use aether_contracts::ConstructiveStepSnapshot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffVolumeRegion {
    pub kind: String, // "ADDED" | "REMOVED"
    pub volume_mm3: f64,
    pub centroid_mm: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Git3DVisualDiffReport {
    pub unchanged_volume_mm3: f64,
    pub added_volume_mm3: f64,
    pub removed_volume_mm3: f64,
    pub regions: Vec<DiffVolumeRegion>,
}

/// Voxel symmetric-difference comparator between two 3D model snapshots (e.g. `main` vs feature branch).
pub fn compute_3d_git_visual_diff(
    old_snap: &ConstructiveStepSnapshot,
    new_snap: &ConstructiveStepSnapshot,
) -> Git3DVisualDiffReport {
    let bmin = [
        old_snap.bbox_min_mm[0].min(new_snap.bbox_min_mm[0]),
        old_snap.bbox_min_mm[1].min(new_snap.bbox_min_mm[1]),
        old_snap.bbox_min_mm[2].min(new_snap.bbox_min_mm[2]),
    ];
    let bmax = [
        old_snap.bbox_max_mm[0].max(new_snap.bbox_max_mm[0]),
        old_snap.bbox_max_mm[1].max(new_snap.bbox_max_mm[1]),
        old_snap.bbox_max_mm[2].max(new_snap.bbox_max_mm[2]),
    ];

    let res = 24usize;
    let dx = (bmax[0] - bmin[0]).max(1.0) / res as f64;
    let dy = (bmax[1] - bmin[1]).max(1.0) / res as f64;
    let dz = (bmax[2] - bmin[2]).max(1.0) / res as f64;
    let voxel_vol = dx * dy * dz;

    let mut unchanged = 0.0;
    let mut added = 0.0;
    let mut removed = 0.0;
    let mut add_centroid = [0.0; 3];
    let mut rem_centroid = [0.0; 3];
    let mut add_cnt = 0usize;
    let mut rem_cnt = 0usize;

    for ix in 0..res {
        for iy in 0..res {
            for iz in 0..res {
                let p = [
                    bmin[0] + (ix as f64 + 0.5) * dx,
                    bmin[1] + (iy as f64 + 0.5) * dy,
                    bmin[2] + (iz as f64 + 0.5) * dz,
                ];
                let in_old = point_in_mesh_ray_z(&old_snap.main_solid_mesh, p);
                let in_new = point_in_mesh_ray_z(&new_snap.main_solid_mesh, p);
                match (in_old, in_new) {
                    (true, true) => unchanged += voxel_vol,
                    (false, true) => {
                        added += voxel_vol;
                        add_centroid[0] += p[0];
                        add_centroid[1] += p[1];
                        add_centroid[2] += p[2];
                        add_cnt += 1;
                    }
                    (true, false) => {
                        removed += voxel_vol;
                        rem_centroid[0] += p[0];
                        rem_centroid[1] += p[1];
                        rem_centroid[2] += p[2];
                        rem_cnt += 1;
                    }
                    (false, false) => {}
                }
            }
        }
    }

    let mut regions = Vec::new();
    if add_cnt > 0 {
        regions.push(DiffVolumeRegion {
            kind: "ADDED".into(),
            volume_mm3: added,
            centroid_mm: [
                add_centroid[0] / add_cnt as f64,
                add_centroid[1] / add_cnt as f64,
                add_centroid[2] / add_cnt as f64,
            ],
        });
    }
    if rem_cnt > 0 {
        regions.push(DiffVolumeRegion {
            kind: "REMOVED".into(),
            volume_mm3: removed,
            centroid_mm: [
                rem_centroid[0] / rem_cnt as f64,
                rem_centroid[1] / rem_cnt as f64,
                rem_centroid[2] / rem_cnt as f64,
            ],
        });
    }

    Git3DVisualDiffReport {
        unchanged_volume_mm3: unchanged,
        added_volume_mm3: added,
        removed_volume_mm3: removed,
        regions,
    }
}

/// Even-odd parity test along +Z ray against triangle mesh.
fn point_in_mesh_ray_z(mesh: &aether_contracts::TessellatedSolidContract, p: [f64; 3]) -> bool {
    let mut hits = 0usize;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let i0 = tri[0] as usize * 3;
        let i1 = tri[1] as usize * 3;
        let i2 = tri[2] as usize * 3;
        if i2 + 2 >= mesh.positions.len() {
            continue;
        }
        let v0 = [
            mesh.positions[i0] as f64,
            mesh.positions[i0 + 1] as f64,
            mesh.positions[i0 + 2] as f64,
        ];
        let v1 = [
            mesh.positions[i1] as f64,
            mesh.positions[i1 + 1] as f64,
            mesh.positions[i1 + 2] as f64,
        ];
        let v2 = [
            mesh.positions[i2] as f64,
            mesh.positions[i2 + 1] as f64,
            mesh.positions[i2 + 2] as f64,
        ];

        // Barycentric in XY plane
        let det = (v1[0] - v0[0]) * (v2[1] - v0[1]) - (v2[0] - v0[0]) * (v1[1] - v0[1]);
        if det.abs() < 1e-12 {
            continue;
        }
        let u = ((p[0] - v0[0]) * (v2[1] - v0[1]) - (v2[0] - v0[0]) * (p[1] - v0[1])) / det;
        let v = ((v1[0] - v0[0]) * (p[1] - v0[1]) - (p[0] - v0[0]) * (v1[1] - v0[1])) / det;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
            let z_hit = v0[2] + u * (v1[2] - v0[2]) + v * (v2[2] - v0[2]);
            if z_hit > p[2] {
                hits += 1;
            }
        }
    }
    hits % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::{ConstructiveOpKind, SourceSpanContract, TessellatedSolidContract};

    fn make_box_snap(dx: f64, dy: f64, dz: f64) -> ConstructiveStepSnapshot {
        let p = vec![
            0., 0., 0., dx as f32, 0., 0., dx as f32, dy as f32, 0., 0., dy as f32, 0., 0., 0., dz as f32, dx as f32,
            0., dz as f32, dx as f32, dy as f32, dz as f32, 0., dy as f32, dz as f32,
        ];
        let idx = vec![
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7,
        ];
        ConstructiveStepSnapshot {
            step_index: 0,
            feature_name: "box".into(),
            op_kind: ConstructiveOpKind::Extrude,
            source_span: SourceSpanContract::default(),
            volume_before_mm3: 0.0,
            volume_after_mm3: dx * dy * dz,
            volume_delta_mm3: dx * dy * dz,
            surface_area_mm2: 0.0,
            center_of_mass_mm: [dx * 0.5, dy * 0.5, dz * 0.5],
            bbox_min_mm: [0.0, 0.0, 0.0],
            bbox_max_mm: [dx, dy, dz],
            is_watertight: true,
            execution_time_ms: 1.0,
            main_solid_mesh: TessellatedSolidContract {
                positions: p,
                normals: vec![0.; 24],
                dist_to_intersection: vec![1.; 8],
                indices: idx,
                triangle_face_ids: vec![1; 12],
                edge_polylines: vec![],
            },
            ghost_tool_mesh: None,
            faces: vec![],
            edges: vec![],
            healing_warning: None,
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: None,
            density_source: None,
            representation_honesty: None,
            tolerances: None,
        }
    }

    #[test]
    fn test_3d_git_volumetric_diff() {
        let old_s = make_box_snap(100.0, 80.0, 40.0);
        let new_s = make_box_snap(110.0, 70.0, 50.0);
        let diff = compute_3d_git_visual_diff(&old_s, &new_s);
        assert!(diff.added_volume_mm3 > 0.0);
        assert!(diff.removed_volume_mm3 > 0.0);
        assert!(diff.unchanged_volume_mm3 > 0.0);
    }
}
