use aether_contracts::{EdgeConvexityTag, SurfaceTypeTag};
use nalgebra::{Matrix3, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

use crate::aag::AttributedAdjacencyGraph;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RecognizedFeature {
    BaseExtrusionBlock {
        bbox_min: [f64; 3],
        bbox_max: [f64; 3],
        height_mm: f64,
        face_ids: Vec<u32>,
    },
    FilletChain {
        estimated_radius_mm: f64,
        face_ids: Vec<u32>,
    },
    ThroughHole {
        center: [f64; 3],
        axis: [f64; 3],
        diameter_mm: f64,
        depth_mm: f64,
        face_id: u32,
    },
    BlindHole {
        center: [f64; 3],
        axis: [f64; 3],
        diameter_mm: f64,
        depth_mm: f64,
        face_ids: Vec<u32>,
    },
    CounterboredHole {
        center: [f64; 3],
        axis: [f64; 3],
        cbore_diameter_mm: f64,
        cbore_depth_mm: f64,
        bore_diameter_mm: f64,
        bore_depth_mm: f64,
        face_ids: Vec<u32>,
    },
    CircularHolePattern {
        count: usize,
        pcd_mm: f64,
        hole_diameter_mm: f64,
        center: [f64; 3],
        axis: [f64; 3],
        depth_mm: f64,
    },
    RectangularPocket {
        bbox_min: [f64; 3],
        bbox_max: [f64; 3],
        depth_mm: f64,
        face_ids: Vec<u32>,
    },
}

pub struct FeatureRecognizer;

/// Face ids in a deterministic order.
///
/// [`AttributedAdjacencyGraph`] stores faces in a `HashMap`, so iterating it directly makes the
/// recognised feature order (and therefore the emitted `.aether` DSL) depend on the per-process
/// hash seed. Every recognition pass walks this sorted key order instead, so identical input
/// always yields byte-identical output and the duplicate-parameter failure stays stable.
fn sorted_face_ids(aag: &AttributedAdjacencyGraph) -> Vec<u32> {
    let mut face_ids: Vec<u32> = aag.nodes.keys().copied().collect();
    face_ids.sort_unstable();
    face_ids
}

impl FeatureRecognizer {
    pub fn recognize_features(aag: &mut AttributedAdjacencyGraph) -> Vec<RecognizedFeature> {
        let mut features = Vec::new();

        // 1. FilletChain extraction & virtual sharp edge suppression
        let mut fillet_faces = Vec::new();
        let mut fillet_r_sum = 0.0;
        let mut fillet_r_cnt = 0usize;
        for fid in sorted_face_ids(aag) {
            let face = &aag.nodes[&fid];
            let arcs = aag.adjacency.get(&fid).cloned().unwrap_or_default();
            let smooth_count = arcs
                .iter()
                .filter(|a| a.convexity == EdgeConvexityTag::SmoothTangent)
                .count();
            if face.surface_kind == SurfaceTypeTag::Torus
                || (face.surface_kind == SurfaceTypeTag::Cylinder && !face.is_inner_cavity && smooth_count >= 2)
            {
                fillet_faces.push(fid);
                if let Some(r) = face.cylinder_radius_mm {
                    fillet_r_sum += r;
                    fillet_r_cnt += 1;
                }
                aag.suppressed_faces.insert(fid);
            }
        }
        if !fillet_faces.is_empty() {
            let est_r = if fillet_r_cnt > 0 {
                fillet_r_sum / fillet_r_cnt as f64
            } else {
                2.0
            };
            features.push(RecognizedFeature::FilletChain {
                estimated_radius_mm: est_r,
                face_ids: fillet_faces,
            });
        }

        // 2. BaseExtrusionBlock: outer convex planar cluster
        let mut base_face_ids = Vec::new();
        let mut bmin = [f64::INFINITY; 3];
        let mut bmax = [f64::NEG_INFINITY; 3];
        for fid in sorted_face_ids(aag) {
            let face = &aag.nodes[&fid];
            if aag.suppressed_faces.contains(&fid) {
                continue;
            }
            if face.surface_kind == SurfaceTypeTag::Plane && !face.is_inner_cavity {
                let arcs = aag.active_arcs(fid);
                if arcs.iter().any(|a| a.convexity == EdgeConvexityTag::Convex) || arcs.is_empty() {
                    base_face_ids.push(fid);
                    for ax in 0..3 {
                        bmin[ax] = bmin[ax].min(face.bbox_min_mm[ax]);
                        bmax[ax] = bmax[ax].max(face.bbox_max_mm[ax]);
                    }
                }
            }
        }
        if !base_face_ids.is_empty() {
            features.push(RecognizedFeature::BaseExtrusionBlock {
                bbox_min: bmin,
                bbox_max: bmax,
                height_mm: (bmax[2] - bmin[2]).abs().max(1.0),
                face_ids: base_face_ids,
            });
        }

        // 3. Collect inner cylinders -> detect CounterboredHole, BlindHole, ThroughHole
        let mut inner_cyls: Vec<u32> = aag
            .nodes
            .values()
            .filter(|f| {
                !aag.suppressed_faces.contains(&f.face_id)
                    && f.surface_kind == SurfaceTypeTag::Cylinder
                    && f.is_inner_cavity
            })
            .map(|f| f.face_id)
            .collect();
        inner_cyls.sort_unstable();

        let mut consumed_cyls: HashSet<u32> = HashSet::new();

        // Check pairs for CounterboredHole (coaxial cylinders connected via an annular step plane)
        for i in 0..inner_cyls.len() {
            let f1 = inner_cyls[i];
            if consumed_cyls.contains(&f1) {
                continue;
            }
            let c1 = &aag.nodes[&f1];
            let r1 = c1.cylinder_radius_mm.unwrap_or(5.0);
            let ax1 = Vector3::from(c1.normal).try_normalize(1e-12).unwrap_or(Vector3::z());

            for &f2 in inner_cyls.iter().skip(i + 1) {
                if consumed_cyls.contains(&f2) {
                    continue;
                }
                let c2 = &aag.nodes[&f2];
                let r2 = c2.cylinder_radius_mm.unwrap_or(5.0);
                let ax2 = Vector3::from(c2.normal).try_normalize(1e-12).unwrap_or(Vector3::z());

                let angle_deg = ax1.dot(&ax2).abs().clamp(-1.0, 1.0).acos().to_degrees();
                if angle_deg > 0.1 {
                    continue;
                }
                let delta = Vector3::from(c2.centroid_mm) - Vector3::from(c1.centroid_mm);
                let perp_dist = (delta - ax1 * delta.dot(&ax1)).norm();
                if perp_dist >= 0.01 {
                    continue;
                }

                // Check if connected through an intermediate annular step plane
                let n1: HashSet<u32> = aag.active_arcs(f1).iter().map(|a| a.neighbor_face_id).collect();
                let n2: HashSet<u32> = aag.active_arcs(f2).iter().map(|a| a.neighbor_face_id).collect();
                let mut shared_ids: Vec<u32> = n1.intersection(&n2).copied().collect();
                shared_ids.sort_unstable();
                let shared_step = shared_ids.iter().find(|&&mid_id| {
                    aag.nodes
                        .get(&mid_id)
                        .is_some_and(|mf| mf.surface_kind == SurfaceTypeTag::Plane)
                });

                if let Some(&step_fid) = shared_step {
                    let (big, small) = if r1 >= r2 { (c1, c2) } else { (c2, c1) };
                    let cbore_depth = (big.bbox_max_mm[2] - big.bbox_min_mm[2]).abs().max(1.0);
                    let bore_depth = (small.bbox_max_mm[2] - small.bbox_min_mm[2]).abs().max(1.0);
                    features.push(RecognizedFeature::CounterboredHole {
                        center: big.centroid_mm,
                        axis: big.normal,
                        cbore_diameter_mm: big.cylinder_radius_mm.unwrap_or(r1.max(r2)) * 2.0,
                        cbore_depth_mm: cbore_depth,
                        bore_diameter_mm: small.cylinder_radius_mm.unwrap_or(r1.min(r2)) * 2.0,
                        bore_depth_mm: bore_depth,
                        face_ids: vec![f1, step_fid, f2],
                    });
                    consumed_cyls.insert(f1);
                    consumed_cyls.insert(f2);
                    break;
                }
            }
        }

        // Remaining inner cylinders: ThroughHole vs BlindHole
        let mut standalone_through_holes: Vec<(u32, [f64; 3], [f64; 3], f64, f64)> = Vec::new();
        for &fid in &inner_cyls {
            if consumed_cyls.contains(&fid) {
                continue;
            }
            let fc = &aag.nodes[&fid];
            let r = fc.cylinder_radius_mm.unwrap_or(4.0);
            let depth = (fc.bbox_max_mm[2] - fc.bbox_min_mm[2]).abs().max(1.0);
            let arcs = aag.active_arcs(fid);
            let has_concave_cap = arcs.iter().any(|a| {
                a.convexity == EdgeConvexityTag::Concave
                    || (a.dihedral_angle_deg - 90.0).abs() < 5.0
                    || (a.dihedral_angle_deg - 118.0).abs() < 5.0
            });
            if has_concave_cap {
                let mut fids = vec![fid];
                for a in arcs {
                    if a.convexity == EdgeConvexityTag::Concave {
                        fids.push(a.neighbor_face_id);
                    }
                }
                features.push(RecognizedFeature::BlindHole {
                    center: fc.centroid_mm,
                    axis: fc.normal,
                    diameter_mm: r * 2.0,
                    depth_mm: depth,
                    face_ids: fids,
                });
            } else {
                standalone_through_holes.push((fid, fc.centroid_mm, fc.normal, r * 2.0, depth));
            }
        }

        // 4. CircularHolePattern clustering using Kasa Least-Squares Circle Fit
        let mut used_in_pattern = HashSet::new();
        // Group by quantized diameter (0.01 mm)
        let mut by_diam: std::collections::BTreeMap<i64, Vec<usize>> = std::collections::BTreeMap::new();
        for (idx, h) in standalone_through_holes.iter().enumerate() {
            let key = (h.3 * 100.0).round() as i64;
            by_diam.entry(key).or_default().push(idx);
        }

        for indices in by_diam.values() {
            if indices.len() >= 3 {
                let pts_xy: Vec<[f64; 2]> = indices
                    .iter()
                    .map(|&i| {
                        let c = standalone_through_holes[i].1;
                        [c[0], c[1]]
                    })
                    .collect();
                if let Some((cx, cy, pcd_radius, max_fit_err)) = kasa_circle_fit(&pts_xy) {
                    if max_fit_err < 1e-4 && pcd_radius > 1.0 {
                        let first = &standalone_through_holes[indices[0]];
                        let z_avg = indices.iter().map(|&i| standalone_through_holes[i].1[2]).sum::<f64>()
                            / indices.len() as f64;
                        features.push(RecognizedFeature::CircularHolePattern {
                            count: indices.len(),
                            pcd_mm: pcd_radius * 2.0,
                            hole_diameter_mm: first.3,
                            center: [cx, cy, z_avg],
                            axis: first.2,
                            depth_mm: first.4,
                        });
                        for &i in indices {
                            used_in_pattern.insert(i);
                        }
                    }
                }
            }
        }

        for (idx, (fid, center, axis, diam, depth)) in standalone_through_holes.into_iter().enumerate() {
            if !used_in_pattern.contains(&idx) {
                features.push(RecognizedFeature::ThroughHole {
                    center,
                    axis,
                    diameter_mm: diam,
                    depth_mm: depth,
                    face_id: fid,
                });
            }
        }

        // 5. RectangularPocket: concave connected component of 5 planes (1 bottom + 4 walls)
        let mut visited_pocket = HashSet::new();
        for fid in sorted_face_ids(aag) {
            let face = &aag.nodes[&fid];
            if aag.suppressed_faces.contains(&fid)
                || visited_pocket.contains(&fid)
                || face.surface_kind != SurfaceTypeTag::Plane
            {
                continue;
            }
            let has_concave = aag
                .active_arcs(fid)
                .iter()
                .any(|a| a.convexity == EdgeConvexityTag::Concave);
            if !has_concave {
                continue;
            }
            let mut comp = Vec::new();
            let mut q = VecDeque::new();
            q.push_back(fid);
            visited_pocket.insert(fid);
            while let Some(cur) = q.pop_front() {
                comp.push(cur);
                for arc in aag.active_arcs(cur) {
                    if arc.convexity == EdgeConvexityTag::Concave
                        && !visited_pocket.contains(&arc.neighbor_face_id)
                        && aag
                            .nodes
                            .get(&arc.neighbor_face_id)
                            .is_some_and(|nf| nf.surface_kind == SurfaceTypeTag::Plane)
                    {
                        visited_pocket.insert(arc.neighbor_face_id);
                        q.push_back(arc.neighbor_face_id);
                    }
                }
            }
            if comp.len() == 5 {
                let mut pmin = [f64::INFINITY; 3];
                let mut pmax = [f64::NEG_INFINITY; 3];
                for &cfid in &comp {
                    let cf = &aag.nodes[&cfid];
                    for ax in 0..3 {
                        pmin[ax] = pmin[ax].min(cf.bbox_min_mm[ax]);
                        pmax[ax] = pmax[ax].max(cf.bbox_max_mm[ax]);
                    }
                }
                features.push(RecognizedFeature::RectangularPocket {
                    bbox_min: pmin,
                    bbox_max: pmax,
                    depth_mm: (pmax[2] - pmin[2]).abs(),
                    face_ids: comp,
                });
            }
        }

        features
    }
}

/// Kåsa algebraic least-squares circle fit returning `(cx, cy, radius, max_radial_error)`.
pub fn kasa_circle_fit(pts: &[[f64; 2]]) -> Option<(f64, f64, f64, f64)> {
    if pts.len() < 3 {
        return None;
    }
    let mut ata = Matrix3::<f64>::zeros();
    let mut atb = Vector3::<f64>::zeros();
    for &[x, y] in pts {
        let row = Vector3::new(x, y, 1.0);
        let rhs = -(x * x + y * y);
        ata += row * row.transpose();
        atb += row * rhs;
    }
    let inv = ata.try_inverse()?;
    let sol = inv * atb;
    let cx = -0.5 * sol[0];
    let cy = -0.5 * sol[1];
    let r2 = cx * cx + cy * cy - sol[2];
    if r2 <= 0.0 {
        return None;
    }
    let r = r2.sqrt();
    let max_err = pts
        .iter()
        .map(|&[x, y]| (((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r).abs())
        .fold(0.0, f64::max);
    Some((cx, cy, r, max_err))
}
