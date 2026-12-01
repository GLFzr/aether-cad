use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssemblyPartInstance {
    pub id: usize,
    pub name: String,
    pub part_number: String,
    pub is_grounded: bool,
    pub pose: Isometry3<f64>,
    pub local_bbox_min: [f64; 3],
    pub local_bbox_max: [f64; 3],
    #[serde(default)]
    pub local_triangles: Vec<[[f64; 3]; 3]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MateConstraint {
    CoincidentPoints {
        part_a: usize,
        local_pt_a: [f64; 3],
        part_b: usize,
        local_pt_b: [f64; 3],
    },
    ConcentricAxes {
        part_a: usize,
        local_origin_a: [f64; 3],
        local_axis_a: [f64; 3],
        part_b: usize,
        local_origin_b: [f64; 3],
        local_axis_b: [f64; 3],
    },
    PlaneMateDistance {
        part_a: usize,
        local_origin_a: [f64; 3],
        local_normal_a: [f64; 3],
        part_b: usize,
        local_origin_b: [f64; 3],
        local_normal_b: [f64; 3],
        distance_mm: f64,
    },
    ParallelAxes {
        part_a: usize,
        local_axis_a: [f64; 3],
        part_b: usize,
        local_axis_b: [f64; 3],
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BomItem {
    pub part_number: String,
    pub name: String,
    pub quantity: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MateSolveReport {
    pub converged: bool,
    pub max_residual_mm: f64,
    pub iterations: usize,
    pub clashes: Vec<(String, String, f64)>,
    pub bom: Vec<BomItem>,
}

/// Multi-part 3D SE(3) Assembly Mate Solver + Clash & BOM Engine.
#[derive(Debug, Default, Clone)]
pub struct AssemblyGraph {
    pub parts: Vec<AssemblyPartInstance>,
    pub mates: Vec<MateConstraint>,
}

impl AssemblyGraph {
    pub fn add_part(&mut self, mut p: AssemblyPartInstance) -> usize {
        let id = self.parts.len();
        p.id = id;
        self.parts.push(p);
        id
    }

    pub fn add_mate(&mut self, mate: MateConstraint) {
        self.mates.push(mate);
    }

    /// Solve 3D assembly mates via alternating SE(3) rotational alignment and translational projection.
    pub fn solve_mates(&mut self, max_iters: usize, tol_mm: f64) -> MateSolveReport {
        let mut iters = 0usize;
        let mut max_res = 0.0_f64;

        for iter in 0..max_iters {
            iters = iter + 1;
            max_res = 0.0;

            for mate in self.mates.clone() {
                match mate {
                    MateConstraint::CoincidentPoints {
                        part_a,
                        local_pt_a,
                        part_b,
                        local_pt_b,
                    } => {
                        let wa = self.parts[part_a]
                            .pose
                            .transform_point(&Point3::from(local_pt_a));
                        let wb = self.parts[part_b]
                            .pose
                            .transform_point(&Point3::from(local_pt_b));
                        let err = wa - wb;
                        max_res = max_res.max(err.norm());
                        self.shift_pair(part_a, part_b, err);
                    }
                    MateConstraint::ConcentricAxes {
                        part_a,
                        local_origin_a,
                        local_axis_a,
                        part_b,
                        local_origin_b,
                        local_axis_b,
                    } => {
                        let aa = self.parts[part_a]
                            .pose
                            .transform_vector(&Vector3::from(local_axis_a))
                            .normalize();
                        let ab = self.parts[part_b]
                            .pose
                            .transform_vector(&Vector3::from(local_axis_b))
                            .normalize();

                        // Rotate movable part to align axes
                        let cross = ab.cross(&aa);
                        let ang_err = cross.norm();
                        max_res = max_res.max(ang_err * 10.0);
                        if !self.parts[part_b].is_grounded && ang_err > 1e-9 {
                            let q = UnitQuaternion::rotation_between(&ab, &aa)
                                .unwrap_or_else(UnitQuaternion::identity);
                            self.parts[part_b].pose.rotation =
                                q * self.parts[part_b].pose.rotation;
                        } else if !self.parts[part_a].is_grounded && ang_err > 1e-9 {
                            let q = UnitQuaternion::rotation_between(&aa, &ab)
                                .unwrap_or_else(UnitQuaternion::identity);
                            self.parts[part_a].pose.rotation =
                                q * self.parts[part_a].pose.rotation;
                        }

                        // Project perpendicular offset onto common axis
                        let oa2 = self.parts[part_a]
                            .pose
                            .transform_point(&Point3::from(local_origin_a));
                        let ob2 = self.parts[part_b]
                            .pose
                            .transform_point(&Point3::from(local_origin_b));
                        let diff = oa2 - ob2;
                        let perp = diff - aa * diff.dot(&aa);
                        max_res = max_res.max(perp.norm());
                        self.shift_pair(part_a, part_b, perp);
                    }
                    MateConstraint::PlaneMateDistance {
                        part_a,
                        local_origin_a,
                        local_normal_a,
                        part_b,
                        local_origin_b,
                        local_normal_b,
                        distance_mm,
                    } => {
                        let na = self.parts[part_a]
                            .pose
                            .transform_vector(&Vector3::from(local_normal_a))
                            .normalize();
                        let nb = self.parts[part_b]
                            .pose
                            .transform_vector(&Vector3::from(local_normal_b))
                            .normalize();
                        let target_nb = -na;
                        if !self.parts[part_b].is_grounded && (nb - target_nb).norm() > 1e-8 {
                            let q = UnitQuaternion::rotation_between(&nb, &target_nb)
                                .unwrap_or_else(UnitQuaternion::identity);
                            self.parts[part_b].pose.rotation =
                                q * self.parts[part_b].pose.rotation;
                        }
                        let oa = self.parts[part_a]
                            .pose
                            .transform_point(&Point3::from(local_origin_a));
                        let ob = self.parts[part_b]
                            .pose
                            .transform_point(&Point3::from(local_origin_b));
                        let cur_d = (ob - oa).dot(&na);
                        let delta = na * (distance_mm - cur_d);
                        max_res = max_res.max(delta.norm());
                        self.shift_pair(part_a, part_b, delta);
                    }
                    MateConstraint::ParallelAxes {
                        part_a,
                        local_axis_a,
                        part_b,
                        local_axis_b,
                    } => {
                        let aa = self.parts[part_a]
                            .pose
                            .transform_vector(&Vector3::from(local_axis_a))
                            .normalize();
                        let ab = self.parts[part_b]
                            .pose
                            .transform_vector(&Vector3::from(local_axis_b))
                            .normalize();
                        let err = aa.cross(&ab).norm();
                        max_res = max_res.max(err * 10.0);
                        if !self.parts[part_b].is_grounded && err > 1e-9 {
                            let q = UnitQuaternion::rotation_between(&ab, &aa)
                                .unwrap_or_else(UnitQuaternion::identity);
                            self.parts[part_b].pose.rotation =
                                q * self.parts[part_b].pose.rotation;
                        }
                    }
                }
            }

            if max_res <= tol_mm {
                break;
            }
        }

        let clashes = self.detect_world_aabb_clashes();
        let bom = self.generate_bom();

        MateSolveReport {
            converged: max_res <= tol_mm,
            max_residual_mm: max_res,
            iterations: iters,
            clashes,
            bom,
        }
    }

    fn shift_pair(&mut self, part_a: usize, part_b: usize, delta_b_to_a: Vector3<f64>) {
        let ga = self.parts[part_a].is_grounded;
        let gb = self.parts[part_b].is_grounded;
        match (ga, gb) {
            (true, true) => {}
            (true, false) => {
                let t = &mut self.parts[part_b].pose.translation;
                *t = Translation3::from(t.vector + delta_b_to_a);
            }
            (false, true) => {
                let t = &mut self.parts[part_a].pose.translation;
                *t = Translation3::from(t.vector - delta_b_to_a);
            }
            (false, false) => {
                let half = delta_b_to_a * 0.5;
                let ta = &mut self.parts[part_a].pose.translation;
                *ta = Translation3::from(ta.vector - half);
                let tb = &mut self.parts[part_b].pose.translation;
                *tb = Translation3::from(tb.vector + half);
            }
        }
    }

    fn world_aabb(&self, p: &AssemblyPartInstance) -> ([f64; 3], [f64; 3]) {
        let lo = p.local_bbox_min;
        let hi = p.local_bbox_max;
        let mut wmin = [f64::INFINITY; 3];
        let mut wmax = [f64::NEG_INFINITY; 3];
        for ix in [lo[0], hi[0]] {
            for iy in [lo[1], hi[1]] {
                for iz in [lo[2], hi[2]] {
                    let wp = p.pose.transform_point(&Point3::new(ix, iy, iz));
                    for k in 0..3 {
                        wmin[k] = wmin[k].min(wp[k]);
                        wmax[k] = wmax[k].max(wp[k]);
                    }
                }
            }
        }
        (wmin, wmax)
    }

    fn world_triangles(&self, p: &AssemblyPartInstance) -> Vec<[Vector3<f64>; 3]> {
        p.local_triangles
            .iter()
            .map(|tri| {
                [
                    p.pose.transform_point(&Point3::from(tri[0])).coords,
                    p.pose.transform_point(&Point3::from(tri[1])).coords,
                    p.pose.transform_point(&Point3::from(tri[2])).coords,
                ]
            })
            .collect()
    }

    fn detect_world_aabb_clashes(&self) -> Vec<(String, String, f64)> {
        let mut clashes = Vec::new();
        for i in 0..self.parts.len() {
            let (a0, a1) = self.world_aabb(&self.parts[i]);
            let mut tris_a_cache: Option<Vec<[Vector3<f64>; 3]>> = None;
            for j in (i + 1)..self.parts.len() {
                let (b0, b1) = self.world_aabb(&self.parts[j]);
                let mut min_pen = f64::INFINITY;
                let mut overlap = true;
                for k in 0..3 {
                    let d = a1[k].min(b1[k]) - a0[k].max(b0[k]);
                    if d <= 1e-4 {
                        overlap = false;
                        break;
                    }
                    min_pen = min_pen.min(d);
                }
                if !overlap {
                    continue;
                }

                // Narrow-phase geometric mesh intersection when both parts supply solid triangles
                if !self.parts[i].local_triangles.is_empty()
                    && !self.parts[j].local_triangles.is_empty()
                {
                    let ta = tris_a_cache.get_or_insert_with(|| self.world_triangles(&self.parts[i]));
                    let tb = self.world_triangles(&self.parts[j]);
                    if !meshes_strictly_intersect(ta, &tb) {
                        continue;
                    }
                }
                clashes.push((
                    self.parts[i].name.clone(),
                    self.parts[j].name.clone(),
                    min_pen,
                ));
            }
        }
        clashes
    }

    pub fn generate_bom(&self) -> Vec<BomItem> {
        let mut map: std::collections::BTreeMap<String, BomItem> = std::collections::BTreeMap::new();
        for p in &self.parts {
            map.entry(p.part_number.clone())
                .and_modify(|e| e.quantity += 1)
                .or_insert(BomItem {
                    part_number: p.part_number.clone(),
                    name: p.name.clone(),
                    quantity: 1,
                });
        }
        map.into_values().collect()
    }
}

fn tri_aabb(t: &[Vector3<f64>; 3]) -> ([f64; 3], [f64; 3]) {
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    for p in t {
        for k in 0..3 {
            mn[k] = mn[k].min(p[k]);
            mx[k] = mx[k].max(p[k]);
        }
    }
    (mn, mx)
}

fn seg_strictly_pierces_tri(seg0: Vector3<f64>, seg1: Vector3<f64>, t: &[Vector3<f64>; 3]) -> bool {
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let dir = seg1 - seg0;
    let h = dir.cross(&e2);
    let a = e1.dot(&h);
    if a.abs() < 1e-10 {
        return false;
    }
    let f = 1.0 / a;
    let s = seg0 - t[0];
    let u = f * s.dot(&h);
    if u <= 1e-3 || u >= 1.0 - 1e-3 {
        return false;
    }
    let q = s.cross(&e1);
    let v = f * dir.dot(&q);
    if v <= 1e-3 || u + v >= 1.0 - 1e-3 {
        return false;
    }
    let param = f * e2.dot(&q);
    param > 1e-3 && param < 1.0 - 1e-3
}

fn tris_strictly_intersect(a: &[Vector3<f64>; 3], b: &[Vector3<f64>; 3]) -> bool {
    for i in 0..3 {
        if seg_strictly_pierces_tri(a[i], a[(i + 1) % 3], b)
            || seg_strictly_pierces_tri(b[i], b[(i + 1) % 3], a)
        {
            return true;
        }
    }
    false
}

fn meshes_strictly_intersect(ta: &[[Vector3<f64>; 3]], tb: &[[Vector3<f64>; 3]]) -> bool {
    let bounds_b: Vec<([f64; 3], [f64; 3])> = tb.iter().map(tri_aabb).collect();
    for a in ta {
        let (a0, a1) = tri_aabb(a);
        for (idx, b) in tb.iter().enumerate() {
            let (b0, b1) = bounds_b[idx];
            if a1[0] < b0[0] - 1e-3
                || a0[0] > b1[0] + 1e-3
                || a1[1] < b0[1] - 1e-3
                || a0[1] > b1[1] + 1e-3
                || a1[2] < b0[2] - 1e-3
                || a0[2] > b1[2] + 1e-3
            {
                continue;
            }
            if tris_strictly_intersect(a, b) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_assembly_mates_concentric_plane_clash_and_bom() {
        let mut asm = AssemblyGraph::default();
        let housing = asm.add_part(AssemblyPartInstance {
            id: 0,
            name: "ValveHousing".into(),
            part_number: "PN-VH-100".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [0.0, 0.0, 0.0],
            local_bbox_max: [100.0, 80.0, 50.0],
            local_triangles: vec![],
        });
        let shaft = asm.add_part(AssemblyPartInstance {
            id: 1,
            name: "SpoolShaft".into(),
            part_number: "PN-SP-200".into(),
            is_grounded: false,
            pose: Isometry3::new(Vector3::new(10.0, -5.0, 120.0), Vector3::new(0.4, 0.2, 0.0)),
            local_bbox_min: [-10.0, -10.0, 0.0],
            local_bbox_max: [10.0, 10.0, 40.0],
            local_triangles: vec![],
        });
        asm.add_mate(MateConstraint::ConcentricAxes {
            part_a: housing,
            local_origin_a: [50.0, 40.0, 50.0],
            local_axis_a: [0.0, 0.0, 1.0],
            part_b: shaft,
            local_origin_b: [0.0, 0.0, 0.0],
            local_axis_b: [0.0, 0.0, 1.0],
        });
        asm.add_mate(MateConstraint::PlaneMateDistance {
            part_a: housing,
            local_origin_a: [50.0, 40.0, 50.0],
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: shaft,
            local_origin_b: [0.0, 0.0, 0.0],
            local_normal_b: [0.0, 0.0, -1.0],
            distance_mm: 5.0,
        });

        let report = asm.solve_mates(24, 1e-4);
        assert!(report.converged, "residual={}", report.max_residual_mm);
        assert!(report.clashes.is_empty());
        assert_eq!(report.bom.len(), 2);
        let p_shaft = asm.parts[shaft].pose.transform_point(&Point3::origin());
        assert!((p_shaft.x - 50.0).abs() < 1e-3 && (p_shaft.y - 40.0).abs() < 1e-3 && (p_shaft.z - 55.0).abs() < 1e-3);
    }

    fn box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        let v = [
            [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
            [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
        ];
        vec![
            [v[0], v[2], v[1]], [v[0], v[3], v[2]],
            [v[4], v[5], v[6]], [v[4], v[6], v[7]],
            [v[0], v[1], v[5]], [v[0], v[5], v[4]],
            [v[1], v[2], v[6]], [v[1], v[6], v[5]],
            [v[2], v[3], v[7]], [v[2], v[7], v[6]],
            [v[3], v[0], v[4]], [v[3], v[4], v[7]],
        ]
    }

    fn hollow_ring_tris(r_in: f64, r_out: f64, y0: f64, y1: f64, segs: usize) -> Vec<[[f64; 3]; 3]> {
        let mut tris = Vec::new();
        for i in 0..segs {
            let a0 = (i as f64 / segs as f64) * std::f64::consts::TAU;
            let a1 = ((i + 1) as f64 / segs as f64) * std::f64::consts::TAU;
            let (c0, s0, c1, s1) = (a0.cos(), a0.sin(), a1.cos(), a1.sin());
            let o00 = [r_out * c0, y0, r_out * s0];
            let o10 = [r_out * c1, y0, r_out * s1];
            let o01 = [r_out * c0, y1, r_out * s0];
            let o11 = [r_out * c1, y1, r_out * s1];
            let i00 = [r_in * c0, y0, r_in * s0];
            let i10 = [r_in * c1, y0, r_in * s1];
            let i01 = [r_in * c0, y1, r_in * s0];
            let i11 = [r_in * c1, y1, r_in * s1];
            tris.extend_from_slice(&[
                [o00, o10, o11], [o00, o11, o01],
                [i10, i00, i01], [i10, i01, i11],
                [o00, i00, i10], [o00, i10, o10],
                [i01, o01, o11], [i01, o11, i11],
            ]);
        }
        tris
    }

    #[test]
    fn test_narrow_phase_mesh_clash_vs_nested_aabb() {
        let mut asm = AssemblyGraph::default();
        asm.add_part(AssemblyPartInstance {
            id: 0,
            name: "OuterTire".into(),
            part_number: "TIRE-01".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [-340.0, 0.0, -340.0],
            local_bbox_max: [340.0, 240.0, 340.0],
            local_triangles: hollow_ring_tris(240.0, 340.0, 0.0, 240.0, 24),
        });
        asm.add_part(AssemblyPartInstance {
            id: 1,
            name: "InnerBrakeRotor".into(),
            part_number: "ROTOR-01".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [-190.0, 80.0, -190.0],
            local_bbox_max: [190.0, 120.0, 190.0],
            local_triangles: hollow_ring_tris(60.0, 190.0, 80.0, 120.0, 24),
        });
        // AABBs overlap completely, yet actual rings have 50mm radial clearance -> 0 clashes!
        assert!(asm.detect_world_aabb_clashes().is_empty());

        // Add a truly penetrating caliper bracket overlapping the rotor disc
        asm.add_part(AssemblyPartInstance {
            id: 2,
            name: "InterferingCaliper".into(),
            part_number: "CAL-ERR".into(),
            is_grounded: true,
            pose: Isometry3::identity(),
            local_bbox_min: [140.0, 70.0, -40.0],
            local_bbox_max: [210.0, 130.0, 40.0],
            local_triangles: box_tris([140.0, 70.0, -40.0], [210.0, 130.0, 40.0]),
        });
        let clashes = asm.detect_world_aabb_clashes();
        assert_eq!(clashes.len(), 1);
        assert!(
            (clashes[0].0 == "InnerBrakeRotor" && clashes[0].1 == "InterferingCaliper")
                || (clashes[0].1 == "InnerBrakeRotor" && clashes[0].0 == "InterferingCaliper")
        );
    }
}
