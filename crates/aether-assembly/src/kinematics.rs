use nalgebra::Vector3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JointKind {
    RigidWeld,
    Revolute,
    Prismatic,
    Cylindrical,
    Spherical,
    GearCoupling,
}

impl JointKind {
    /// 3D constraints imposed by joint (6 - joint DOF)
    pub fn constraints_3d(&self) -> isize {
        match self {
            Self::RigidWeld => 6,
            Self::Revolute => 5,
            Self::Prismatic => 5,
            Self::Cylindrical => 4,
            Self::Spherical => 3,
            Self::GearCoupling => 5,
        }
    }

    /// Planar (2D) constraints imposed by joint (3 - planar joint DOF)
    pub fn constraints_2d(&self) -> isize {
        match self {
            Self::RigidWeld => 3,
            Self::Revolute | Self::Prismatic | Self::GearCoupling => 2,
            Self::Cylindrical | Self::Spherical => 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigidBodyPart {
    pub id: usize,
    pub name: String,
    pub is_ground: bool,
    pub bbox_local_min: [f64; 3],
    pub bbox_local_max: [f64; 3],
    pub world_origin: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssemblyJoint {
    pub id: usize,
    pub kind: JointKind,
    pub body_a: usize,
    pub body_b: usize,
    pub anchor_local: [f64; 3],
    pub axis: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClashReport {
    pub driver_angle_deg: f64,
    pub body_a_name: String,
    pub body_b_name: String,
    pub penetration_depth_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MechanismSimulationResult {
    pub dof_planar: isize,
    pub dof_spatial: isize,
    pub slider_stroke_mm: f64,
    pub slider_positions_mm: Vec<(f64, f64)>,
    pub clashes: Vec<ClashReport>,
    /// Minimum world-space AABB clearance between the swept slider and every
    /// grounded obstacle over all driver angles (0.0 when anything interferes,
    /// `f64::INFINITY` when the mechanism has no obstacle bodies at all).
    pub min_clearance_mm: f64,
}

#[derive(Debug, Default, Clone)]
pub struct MechanismAssembly {
    pub bodies: Vec<RigidBodyPart>,
    pub joints: Vec<AssemblyJoint>,
    pub crank_len_mm: f64,
    pub rod_len_mm: f64,
}

impl MechanismAssembly {
    pub fn add_body(&mut self, mut body: RigidBodyPart) -> usize {
        let id = self.bodies.len();
        body.id = id;
        self.bodies.push(body);
        id
    }

    pub fn add_joint(&mut self, mut joint: AssemblyJoint) -> usize {
        let id = self.joints.len();
        joint.id = id;
        self.joints.push(joint);
        id
    }

    /// Grübler-Kutzbach DOF:
    /// Planar: F = 3*(N - 1) - sum(c_i)
    /// Spatial: F = 6*(N - 1) - sum(c_i)
    pub fn compute_grubler_kutzbach_dof(&self) -> (isize, isize) {
        let n = self.bodies.iter().filter(|b| !b.is_ground).count() as isize + 1;
        let sum_c2: isize = self.joints.iter().map(|j| j.kind.constraints_2d()).sum();
        let sum_c3: isize = self.joints.iter().map(|j| j.kind.constraints_3d()).sum();
        (3 * (n - 1) - sum_c2, 6 * (n - 1) - sum_c3)
    }

    /// Step the crank-slider mechanism over `[0..360]` degrees using damped
    /// Newton-Raphson loop closure, and check the swept slider envelope against
    /// every grounded obstacle body.
    ///
    /// The slider body is placed in **world space** as
    /// `world_origin + prismatic_axis * (x_s - (crank_len + rod_len))`:
    /// `world_origin` is the slider's home position at crank angle 0, the prismatic
    /// joint axis defines the direction of travel, and the local bounding box is
    /// offset around that world frame. Previously the AABB was built in crank-local
    /// coordinates and ignored `world_origin` entirely, which made interference
    /// with distant world-space obstacles geometrically impossible (the reported
    /// "0 clashes" was vacuous).
    pub fn step_crank_slider_and_detect_clash(
        &self,
        num_steps: usize,
        slider_body_id: usize,
    ) -> MechanismSimulationResult {
        let (dof_2d, dof_3d) = self.compute_grubler_kutzbach_dof();
        let l1 = self.crank_len_mm;
        let l2 = self.rod_len_mm;
        let steps = num_steps.max(1);

        let slider_body = self.bodies.get(slider_body_id);
        let slider_name = slider_body
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "Slider".to_string());
        let (local_min, local_max, slider_origin) = match slider_body {
            Some(b) => (
                b.bbox_local_min,
                b.bbox_local_max,
                Vector3::from(b.world_origin),
            ),
            None => ([-5.0; 3], [5.0; 3], Vector3::zeros()),
        };
        // Direction of travel comes from the slider's prismatic joint, not from the
        // hard-coded crank-slider X axis.
        let slide_axis = self.prismatic_axis_for(slider_body_id);
        let home_position = l1 + l2;

        let mut positions = Vec::with_capacity(steps + 1);
        let mut clashes = Vec::new();
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_clearance = f64::INFINITY;

        for step in 0..=steps {
            let theta_deg = 360.0 * (step as f64) / (steps as f64);
            let theta = theta_deg.to_radians();
            // Damped Newton-Raphson IK for crank-slider loop closure:
            // f(x_s) = (x_s - L1 cos theta)^2 + (L1 sin theta)^2 - L2^2 = 0
            let cx = l1 * theta.cos();
            let cy = l1 * theta.sin();
            let mut x_s = cx + (l2 * l2 - cy * cy).max(0.0).sqrt();
            for _ in 0..8 {
                let dx = x_s - cx;
                let res = dx * dx + cy * cy - l2 * l2;
                if res.abs() < 1e-11 {
                    break;
                }
                let jac = 2.0 * dx;
                // Damped step
                x_s -= (jac / (jac * jac + 1e-12)) * res;
            }
            min_x = min_x.min(x_s);
            max_x = max_x.max(x_s);
            positions.push((theta_deg, x_s));

            // World-space slider AABB: home position + solved travel along the
            // prismatic axis + the body's own local bounding box.
            let slider_center = slider_origin + slide_axis * (x_s - home_position);
            let s_min = [
                slider_center.x + local_min[0],
                slider_center.y + local_min[1],
                slider_center.z + local_min[2],
            ];
            let s_max = [
                slider_center.x + local_max[0],
                slider_center.y + local_max[1],
                slider_center.z + local_max[2],
            ];

            for obs in &self.bodies {
                if obs.id == slider_body_id || !obs.is_ground {
                    continue;
                }
                // Ground frame has zero-size anchor unless it represents a physical obstacle
                let o_min = [
                    obs.world_origin[0] + obs.bbox_local_min[0],
                    obs.world_origin[1] + obs.bbox_local_min[1],
                    obs.world_origin[2] + obs.bbox_local_min[2],
                ];
                let o_max = [
                    obs.world_origin[0] + obs.bbox_local_max[0],
                    obs.world_origin[1] + obs.bbox_local_max[1],
                    obs.world_origin[2] + obs.bbox_local_max[2],
                ];
                let o_size = Vector3::from(o_max) - Vector3::from(o_min);
                if o_size.norm_squared() < 1e-6 {
                    continue;
                }
                if let Some(pen) = aabb_overlap_depth(s_min, s_max, o_min, o_max) {
                    clashes.push(ClashReport {
                        driver_angle_deg: theta_deg,
                        body_a_name: slider_name.clone(),
                        body_b_name: obs.name.clone(),
                        penetration_depth_mm: pen,
                    });
                    min_clearance = min_clearance.min(0.0);
                } else {
                    min_clearance =
                        min_clearance.min(aabb_separation_distance(s_min, s_max, o_min, o_max));
                }
            }
        }

        MechanismSimulationResult {
            dof_planar: dof_2d,
            dof_spatial: dof_3d,
            slider_stroke_mm: (max_x - min_x).max(0.0),
            slider_positions_mm: positions,
            clashes,
            min_clearance_mm: min_clearance,
        }
    }

    /// Unit axis of the first prismatic joint attached to `body_id` (default `+X`).
    fn prismatic_axis_for(&self, body_id: usize) -> Vector3<f64> {
        for joint in &self.joints {
            if joint.kind != JointKind::Prismatic {
                continue;
            }
            if joint.body_a != body_id && joint.body_b != body_id {
                continue;
            }
            let axis = Vector3::from(joint.axis);
            if axis.norm_squared() > 1e-12 {
                return axis.normalize();
            }
        }
        Vector3::x()
    }
}

fn aabb_overlap_depth(
    a_min: [f64; 3],
    a_max: [f64; 3],
    b_min: [f64; 3],
    b_max: [f64; 3],
) -> Option<f64> {
    let mut min_pen = f64::INFINITY;
    for i in 0..3 {
        let overlap = a_max[i].min(b_max[i]) - a_min[i].max(b_min[i]);
        if overlap <= 0.0 {
            return None;
        }
        min_pen = min_pen.min(overlap);
    }
    Some(min_pen)
}

/// Euclidean distance between two disjoint axis-aligned boxes (0 when they touch
/// or overlap).
fn aabb_separation_distance(
    a_min: [f64; 3],
    a_max: [f64; 3],
    b_min: [f64; 3],
    b_max: [f64; 3],
) -> f64 {
    let mut sum = 0.0;
    for i in 0..3 {
        let gap = (b_min[i] - a_max[i])
            .max(a_min[i] - b_max[i])
            .max(0.0);
        sum += gap * gap;
    }
    sum.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crank_slider_kinematics_and_clash() {
        let mut asm = MechanismAssembly {
            crank_len_mm: 40.0,
            rod_len_mm: 120.0,
            ..Default::default()
        };
        let ground = asm.add_body(RigidBodyPart {
            id: 0,
            name: "GroundFrame".into(),
            is_ground: true,
            bbox_local_min: [0.0; 3],
            bbox_local_max: [0.0; 3],
            world_origin: [0.0; 3],
        });
        let crank = asm.add_body(RigidBodyPart {
            id: 0,
            name: "Crank".into(),
            is_ground: false,
            bbox_local_min: [0.0, -4.0, -4.0],
            bbox_local_max: [40.0, 4.0, 4.0],
            world_origin: [0.0; 3],
        });
        let rod = asm.add_body(RigidBodyPart {
            id: 0,
            name: "ConnectingRod".into(),
            is_ground: false,
            bbox_local_min: [0.0, -4.0, -4.0],
            bbox_local_max: [120.0, 4.0, 4.0],
            world_origin: [40.0, 0.0, 0.0],
        });
        let slider = asm.add_body(RigidBodyPart {
            id: 0,
            name: "Slider".into(),
            is_ground: false,
            bbox_local_min: [-5.0, -8.0, -8.0],
            bbox_local_max: [5.0, 8.0, 8.0],
            world_origin: [160.0, 0.0, 0.0],
        });
        // Obstacle block centered at X=145..152 (so slider enters it around theta ~ 30..43 deg)
        let _obstacle = asm.add_body(RigidBodyPart {
            id: 0,
            name: "ObstacleBlock".into(),
            is_ground: true,
            bbox_local_min: [145.0, -6.0, -6.0],
            bbox_local_max: [152.0, 6.0, 6.0],
            world_origin: [0.0; 3],
        });

        // 3 Revolute + 1 Prismatic joint
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Revolute,
            body_a: ground,
            body_b: crank,
            anchor_local: [0.0; 3],
            axis: [0.0, 0.0, 1.0],
        });
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Revolute,
            body_a: crank,
            body_b: rod,
            anchor_local: [40.0, 0.0, 0.0],
            axis: [0.0, 0.0, 1.0],
        });
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Revolute,
            body_a: rod,
            body_b: slider,
            anchor_local: [120.0, 0.0, 0.0],
            axis: [0.0, 0.0, 1.0],
        });
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Prismatic,
            body_a: ground,
            body_b: slider,
            anchor_local: [0.0; 3],
            axis: [1.0, 0.0, 0.0],
        });

        let sim = asm.step_crank_slider_and_detect_clash(360, slider);
        assert_eq!(sim.dof_planar, 1, "Planar DOF must be 1");
        assert!(
            (sim.slider_stroke_mm - 80.0).abs() < 0.001,
            "stroke={}",
            sim.slider_stroke_mm
        );
        assert!(
            sim.clashes
                .iter()
                .any(|c| c.driver_angle_deg >= 25.0 && c.driver_angle_deg <= 45.0),
            "clashes={:?}",
            sim.clashes
        );
    }
    fn crank_slider_with(
        slider_origin: [f64; 3],
        slide_axis: [f64; 3],
    ) -> (MechanismAssembly, usize) {
        let mut asm = MechanismAssembly {
            crank_len_mm: 40.0,
            rod_len_mm: 120.0,
            ..Default::default()
        };
        let ground = asm.add_body(RigidBodyPart {
            id: 0,
            name: "GroundFrame".into(),
            is_ground: true,
            bbox_local_min: [0.0; 3],
            bbox_local_max: [0.0; 3],
            world_origin: [0.0; 3],
        });
        let crank = asm.add_body(RigidBodyPart {
            id: 0,
            name: "Crank".into(),
            is_ground: false,
            bbox_local_min: [0.0, -4.0, -4.0],
            bbox_local_max: [40.0, 4.0, 4.0],
            world_origin: [0.0; 3],
        });
        let rod = asm.add_body(RigidBodyPart {
            id: 0,
            name: "ConnectingRod".into(),
            is_ground: false,
            bbox_local_min: [0.0, -4.0, -4.0],
            bbox_local_max: [120.0, 4.0, 4.0],
            world_origin: [40.0, 0.0, 0.0],
        });
        let slider = asm.add_body(RigidBodyPart {
            id: 0,
            name: "Slider".into(),
            is_ground: false,
            bbox_local_min: [-5.0; 3],
            bbox_local_max: [5.0; 3],
            world_origin: slider_origin,
        });
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Revolute,
            body_a: ground,
            body_b: crank,
            anchor_local: [0.0; 3],
            axis: [0.0, 0.0, 1.0],
        });
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Revolute,
            body_a: crank,
            body_b: rod,
            anchor_local: [40.0, 0.0, 0.0],
            axis: [0.0, 0.0, 1.0],
        });
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Revolute,
            body_a: rod,
            body_b: slider,
            anchor_local: [120.0, 0.0, 0.0],
            axis: [0.0, 0.0, 1.0],
        });
        asm.add_joint(AssemblyJoint {
            id: 0,
            kind: JointKind::Prismatic,
            body_a: ground,
            body_b: slider,
            anchor_local: [0.0; 3],
            axis: slide_axis,
        });
        (asm, slider)
    }

    fn add_obstacle(
        asm: &mut MechanismAssembly,
        name: &str,
        min: [f64; 3],
        max: [f64; 3],
    ) -> usize {
        asm.add_body(RigidBodyPart {
            id: 0,
            name: name.into(),
            is_ground: true,
            bbox_local_min: min,
            bbox_local_max: max,
            world_origin: [0.0; 3],
        })
    }

    #[test]
    fn test_slider_world_origin_is_used_for_clash_sweep() {
        // Slider home is at world X=200, so its swept world AABB spans
        // X = 40 + x_s in [120..200]. Crank-local coordinates would only reach
        // X <= 165 and would completely miss this obstacle.
        let (mut asm, slider) = crank_slider_with([200.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        add_obstacle(&mut asm, "WorldObstacle", [180.0, -6.0, -6.0], [190.0, 6.0, 6.0]);
        let sim = asm.step_crank_slider_and_detect_clash(360, slider);
        assert!(
            !sim.clashes.is_empty(),
            "obstacle lies in the world swept path (home + solved offset) and must clash"
        );
        assert!(
            sim.clashes
                .iter()
                .any(|c| c.driver_angle_deg >= 15.0 && c.driver_angle_deg <= 75.0),
            "clash angles={:?}",
            sim.clashes.iter().map(|c| c.driver_angle_deg).collect::<Vec<_>>()
        );
        assert_eq!(sim.min_clearance_mm, 0.0);
        assert!(
            (sim.slider_stroke_mm - 80.0).abs() < 1e-6,
            "stroke={}",
            sim.slider_stroke_mm
        );
    }

    #[test]
    fn test_obstacle_outside_swept_path_yields_positive_clearance() {
        let (mut asm, slider) = crank_slider_with([200.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        add_obstacle(&mut asm, "ClearObstacle", [260.0, -6.0, -6.0], [270.0, 6.0, 6.0]);
        let sim = asm.step_crank_slider_and_detect_clash(360, slider);
        assert!(sim.clashes.is_empty(), "clashes={:?}", sim.clashes);
        // Slider reaches at most X = 200 + 5 = 205, obstacle starts at 260 => 55 mm.
        assert!(
            (sim.min_clearance_mm - 55.0).abs() < 1e-6,
            "min_clearance={}",
            sim.min_clearance_mm
        );
    }

    #[test]
    fn test_prismatic_joint_axis_directs_swept_aabb() {
        // Prismatic travel is +Z, so the 90 mm stroke goes along world Z from 0
        // down to -90; the AABB must follow the joint axis instead of assuming X.
        let (mut asm, slider) = crank_slider_with([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        add_obstacle(&mut asm, "ZObstacle", [-10.0, -10.0, -88.0], [10.0, 10.0, -84.0]);
        let sim = asm.step_crank_slider_and_detect_clash(360, slider);
        assert!(
            !sim.clashes.is_empty(),
            "Z-axis prismatic slider must reach the -Z obstacle"
        );
        assert!(
            sim.clashes.iter().any(|c| c.driver_angle_deg > 150.0),
            "clash angles={:?}",
            sim.clashes.iter().map(|c| c.driver_angle_deg).collect::<Vec<_>>()
        );
        // A slider modelled on the crank-local X axis would sit at Z in [-5..5]
        // and could never touch the obstacle at Z in [-88..-84].
        assert_eq!(sim.min_clearance_mm, 0.0);
    }

}
