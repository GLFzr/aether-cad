use nalgebra::{Isometry3, Matrix3, Point3, Rotation3, Translation3, UnitQuaternion, Vector3};
use serde::{Deserialize, Serialize};

/// Right-handed local 3D coordinate frame (CATIA Axis System equivalent).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Frame3D {
    pub isometry: Isometry3<f64>,
}

impl Default for Frame3D {
    fn default() -> Self {
        Self::world()
    }
}

impl Frame3D {
    pub fn world() -> Self {
        Self {
            isometry: Isometry3::identity(),
        }
    }

    /// Hughes-Möller orthonormal basis construction from an origin and Z normal without gimbal lock.
    pub fn from_origin_normal(origin: [f64; 3], normal: [f64; 3]) -> Self {
        let z_raw = Vector3::new(normal[0], normal[1], normal[2]);
        let z = if z_raw.norm_squared() > 1e-16 {
            z_raw.normalize()
        } else {
            Vector3::z()
        };

        // Frisvad / Hughes-Möller branchless-style orthonormal basis
        let (x, y) = if z.z < -0.9999999 {
            (Vector3::new(0.0, -1.0, 0.0), Vector3::new(-1.0, 0.0, 0.0))
        } else {
            let a = 1.0 / (1.0 + z.z);
            let b = -z.x * z.y * a;
            let x = Vector3::new(1.0 - z.x * z.x * a, b, -z.x).normalize();
            let y = Vector3::new(b, 1.0 - z.y * z.y * a, -z.y).normalize();
            (x, y)
        };

        let rot_mat = Matrix3::from_columns(&[x, y, z]);
        let rot = Rotation3::from_matrix_unchecked(rot_mat);
        let q = UnitQuaternion::from_rotation_matrix(&rot);
        let t = Translation3::new(origin[0], origin[1], origin[2]);
        Self {
            isometry: Isometry3::from_parts(t, q),
        }
    }

    pub fn translate_local(&self, dx: f64, dy: f64, dz: f64) -> Self {
        let local_t = Isometry3::translation(dx, dy, dz);
        Self {
            isometry: self.isometry * local_t,
        }
    }

    pub fn rotate_local_euler(&self, rx_deg: f64, ry_deg: f64, rz_deg: f64) -> Self {
        let q = UnitQuaternion::from_euler_angles(
            rx_deg.to_radians(),
            ry_deg.to_radians(),
            rz_deg.to_radians(),
        );
        let local_r = Isometry3::from_parts(Translation3::identity(), q);
        Self {
            isometry: self.isometry * local_r,
        }
    }

    pub fn point_local_to_world(&self, pt: [f64; 3]) -> [f64; 3] {
        let w = self.isometry.transform_point(&Point3::new(pt[0], pt[1], pt[2]));
        [w.x, w.y, w.z]
    }

    pub fn point_world_to_local(&self, pt: [f64; 3]) -> [f64; 3] {
        let l = self
            .isometry
            .inverse_transform_point(&Point3::new(pt[0], pt[1], pt[2]));
        [l.x, l.y, l.z]
    }

    pub fn vector_local_to_world(&self, v: [f64; 3]) -> [f64; 3] {
        let w = self
            .isometry
            .transform_vector(&Vector3::new(v[0], v[1], v[2]));
        [w.x, w.y, w.z]
    }

    pub fn origin(&self) -> [f64; 3] {
        let t = self.isometry.translation.vector;
        [t.x, t.y, t.z]
    }

    pub fn axis_z(&self) -> [f64; 3] {
        self.vector_local_to_world([0.0, 0.0, 1.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_orthonormal_roundtrip() {
        let f = Frame3D::from_origin_normal([10.0, 20.0, 30.0], [0.0, 1.0, 1.0])
            .translate_local(0.0, 0.0, 5.0)
            .rotate_local_euler(0.0, 0.0, 90.0);
        let local = [3.0, -4.0, 7.0];
        let world = f.point_local_to_world(local);
        let back = f.point_world_to_local(world);
        for i in 0..3 {
            assert!((local[i] - back[i]).abs() < 1e-11);
        }
    }
}
