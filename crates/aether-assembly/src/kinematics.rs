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

    /// Step crank-slider mechanism over `[0..360]` degrees using damped least squares loop closure
    /// and check dynamic AABB interference against any non-adjacent obstacle bodies.
    pub fn step_crank_slider_and_detect_clash(
        &self,
        num_steps: usize,
        slider_body_id: usize,
    ) -> MechanismSimulationResult {
        let (dof_2d, dof_3d) = self.compute_grubler_kutzbach_dof();
        let l1 = self.crank_len_mm;
        let l2 = self.rod_len_mm;

        let mut positions = Vec::with_capacity(num_steps + 1);
        let mut clashes = Vec::new();
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;

        let slider_half_ext = if let Some(sb) = self.bodies.get(slider_body_id) {
            [
                (sb.bbox_local_max[0] - sb.bbox_local_min[0]) * 0.5,
                (sb.bbox_local_max[1] - sb.bbox_local_min[1]) * 0.5,
                (sb.bbox_local_max[2] - sb.bbox_local_min[2]) * 0.5,
            ]
        } else {
            [5.0, 5.0, 5.0]
        };

        for step in 0..=num_steps {
            let theta_deg = 360.0 * (step as f64) / (num_steps as f64);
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

            let s_min = [
                x_s - slider_half_ext[0],
                -slider_half_ext[1],
                -slider_half_ext[2],
            ];
            let s_max = [
                x_s + slider_half_ext[0],
                slider_half_ext[1],
                slider_half_ext[2],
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
                        body_a_name: self.bodies[slider_body_id].name.clone(),
                        body_b_name: obs.name.clone(),
                        penetration_depth_mm: pen,
                    });
                }
            }
        }

        MechanismSimulationResult {
            dof_planar: dof_2d,
            dof_spatial: dof_3d,
            slider_stroke_mm: (max_x - min_x).max(0.0),
            slider_positions_mm: positions,
            clashes,
        }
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
}
