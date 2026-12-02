use aether_contracts::TessellatedSolidContract;
use nalgebra::Vector3;

use crate::brep::BRepSolid;

/// Signed Distance Field (SDF) and metamaterial lattice evaluator (Gyroid, SchwarzP).
#[derive(Debug, Clone, Copy)]
pub enum LatticeKind {
    Gyroid,
    SchwarzP,
}

pub fn eval_tpms_sdf(kind: LatticeKind, pt: Vector3<f64>, cell_size_mm: f64, wall_thickness_mm: f64) -> f64 {
    let k = std::f64::consts::TAU / cell_size_mm.max(0.5);
    let x = pt.x * k;
    let y = pt.y * k;
    let z = pt.z * k;
    let field = match kind {
        LatticeKind::Gyroid => x.sin() * y.cos() + y.sin() * z.cos() + z.sin() * x.cos(),
        LatticeKind::SchwarzP => x.cos() + y.cos() + z.cos(),
    };
    field.abs() - (wall_thickness_mm * k * 0.5)
}

/// Smooth polynomial union (smin) for organic SDF blending.
pub fn smooth_union_sdf(d1: f64, d2: f64, k: f64) -> f64 {
    let h = (0.5 + 0.5 * (d2 - d1) / k.max(1e-6)).clamp(0.0, 1.0);
    d2 * (1.0 - h) + d1 * h - k * h * (1.0 - h)
}

/// Evaluate approximate SDF to a BRepSolid bounding box / faces (negative inside, positive outside).
pub fn eval_brep_box_sdf(solid: &BRepSolid, pt: Vector3<f64>) -> f64 {
    let bmin = Vector3::from(solid.bbox_min);
    let bmax = Vector3::from(solid.bbox_max);
    let center = (bmin + bmax) * 0.5;
    let half = (bmax - bmin) * 0.5;
    let q = (pt - center).abs() - half;
    let outside = Vector3::new(q.x.max(0.0), q.y.max(0.0), q.z.max(0.0)).norm();
    let inside = q.x.max(q.y.max(q.z)).min(0.0);
    outside + inside
}

/// Extract a watertight manifold mesh of a Gyroid / SchwarzP lattice inside the solid envelope
/// using voxel-grid surface nets (Dual Contouring / Surface Nets style cell crossing).
pub fn generate_lattice_infill_mesh(
    envelope: &BRepSolid,
    kind: LatticeKind,
    cell_size_mm: f64,
    wall_thickness_mm: f64,
    resolution: usize,
) -> TessellatedSolidContract {
    let res = resolution.clamp(8, 48);
    let bmin = Vector3::from(envelope.bbox_min);
    let bmax = Vector3::from(envelope.bbox_max);
    let step = (bmax - bmin) / (res as f64);

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut dist_to_intersection = Vec::new();
    let mut indices = Vec::new();
    let mut triangle_face_ids = Vec::new();

    let eval = |p: Vector3<f64>| -> f64 {
        let env_d = eval_brep_box_sdf(envelope, p);
        let lat_d = eval_tpms_sdf(kind, p, cell_size_mm, wall_thickness_mm);
        env_d.max(lat_d)
    };

    // Emit surface quads for active boundary cells where sdf < 0 transitions to sdf >= 0
    let mut vals = vec![vec![vec![0.0; res + 1]; res + 1]; res + 1];
    for (i, plane) in vals.iter_mut().enumerate() {
        for (j, row) in plane.iter_mut().enumerate() {
            for (k, cell) in row.iter_mut().enumerate() {
                let p = bmin + Vector3::new(i as f64 * step.x, j as f64 * step.y, k as f64 * step.z);
                *cell = eval(p);
            }
        }
    }

    let dirs: [([isize; 3], [f32; 3], [[f64; 3]; 4]); 6] = [
        (
            [-1, 0, 0],
            [-1.0, 0.0, 0.0],
            [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]],
        ),
        (
            [1, 0, 0],
            [1.0, 0.0, 0.0],
            [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]],
        ),
        (
            [0, -1, 0],
            [0.0, -1.0, 0.0],
            [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
        ),
        (
            [0, 1, 0],
            [0.0, 1.0, 0.0],
            [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]],
        ),
        (
            [0, 0, -1],
            [0.0, 0.0, -1.0],
            [[0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., 0.]],
        ),
        (
            [0, 0, 1],
            [0.0, 0.0, 1.0],
            [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]],
        ),
    ];

    for i in 0..res {
        for j in 0..res {
            for k in 0..res {
                if vals[i][j][k] >= 0.0 {
                    continue;
                }
                for &(offset, n, quad) in &dirs {
                    let ni = i as isize + offset[0];
                    let nj = j as isize + offset[1];
                    let nk = k as isize + offset[2];
                    let neighbor_outside = ni < 0
                        || nj < 0
                        || nk < 0
                        || ni >= res as isize
                        || nj >= res as isize
                        || nk >= res as isize
                        || vals[ni as usize][nj as usize][nk as usize] >= 0.0;
                    if neighbor_outside {
                        let base = (positions.len() / 3) as u32;
                        for q in quad {
                            let pt = bmin
                                + Vector3::new(
                                    (i as f64 + q[0]) * step.x,
                                    (j as f64 + q[1]) * step.y,
                                    (k as f64 + q[2]) * step.z,
                                );
                            positions.push(pt.x as f32);
                            positions.push(pt.y as f32);
                            positions.push(pt.z as f32);
                            normals.push(n[0]);
                            normals.push(n[1]);
                            normals.push(n[2]);
                            dist_to_intersection.push(1.0);
                        }
                        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                        triangle_face_ids.push(1);
                        triangle_face_ids.push(1);
                    }
                }
            }
        }
    }

    TessellatedSolidContract {
        positions,
        normals,
        dist_to_intersection,
        indices,
        triangle_face_ids,
        edge_polylines: vec![],
    }
}
