//! Phase 6 wiring between the SE(3) mate solver and the STEP assembly exporter.
//!
//! The three industrial assemblies (`porsche911`, `chassis`, `turbofan_engine`)
//! seed a rough placement table, solve their mate constraints with
//! [`aether_assembly::mates::AssemblyGraph::solve_mates`], and must then export
//! the **solved** poses. Building the STEP occurrence transforms from the raw
//! placement table afterwards silently throws the solver away; this module is
//! the single hand-off point used by all three assemblies.
//!
//! Every exported `(translation_mm, rotation_deg)` pair is decoded back into an
//! [`Isometry3`] and compared against the solver pose, so a caller can prove
//! (not assume) that the STEP carries the solved transform.

use aether_assembly::mates::AssemblyGraph;
use aether_kernel::brep::BRepSolid;
use aether_kernel::step_io::StepAssemblyInstance;
use nalgebra::{Isometry3, Rotation3, Translation3, UnitQuaternion};
use serde::{Deserialize, Serialize};

/// Maximum tolerated discrepancy (mm) between a solved pose translation and the
/// translation reconstructed from the exported STEP instance transform.
pub const POSE_EXPORT_TOL_MM: f64 = 1e-9;

/// Maximum tolerated discrepancy (radians) between a solved pose rotation and
/// the rotation reconstructed from the exported Euler angles.
pub const POSE_EXPORT_TOL_RAD: f64 = 1e-9;

/// One assembly occurrence to export: the instance identity plus the master
/// `BRepSolid` that the STEP writer references.
pub struct SolvedInstanceSpec<'a> {
    pub instance_name: &'a str,
    pub part_number: &'a str,
    pub solid: &'a BRepSolid,
    pub rgb: Option<[f64; 3]>,
}

/// Result of auditing the solver -> STEP pose hand-off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoseExportAudit {
    /// Largest `|exported_translation - solved_pose.translation|` over every instance (mm).
    pub max_translation_error_mm: f64,
    /// Largest angle between the rotation rebuilt from the exported Euler angles
    /// and the solved pose quaternion over every instance (radians).
    pub max_rotation_error_rad: f64,
    /// Largest seed -> solved translation correction applied by the mate solver (mm).
    /// Zero means the raw placement table already satisfied every mate, so the
    /// export-vs-input distinction is unobservable for that assembly.
    pub max_solved_correction_mm: f64,
}

impl PoseExportAudit {
    /// True when every exported transform reconstructs the solver pose within
    /// [`POSE_EXPORT_TOL_MM`] / [`POSE_EXPORT_TOL_RAD`].
    pub fn is_exact(&self) -> bool {
        self.max_translation_error_mm <= POSE_EXPORT_TOL_MM && self.max_rotation_error_rad <= POSE_EXPORT_TOL_RAD
    }
}

/// Convert a solved [`Isometry3`] pose into the `(translation_mm, rotation_deg)`
/// pair consumed by [`StepAssemblyInstance`].
///
/// `rotation_deg` are roll/pitch/yaw Euler XYZ angles as produced by
/// [`Rotation3::euler_angles`], i.e. exactly the inverse of the
/// `Rotation3::from_euler_angles` call the STEP writer uses to build its
/// `AXIS2_PLACEMENT_3D`.
pub fn pose_to_step_transform(pose: &Isometry3<f64>) -> ([f64; 3], [f64; 3]) {
    let rot = Rotation3::from_matrix_unchecked(*pose.rotation.to_rotation_matrix().matrix());
    let (rx, ry, rz) = rot.euler_angles();
    (
        [pose.translation.x, pose.translation.y, pose.translation.z],
        [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()],
    )
}

/// Rebuild the pose the STEP writer's `AXIS2_PLACEMENT_3D` represents from an
/// exported `(translation_mm, rotation_deg)` pair.
pub fn step_transform_to_pose(translation_mm: [f64; 3], rotation_deg: [f64; 3]) -> Isometry3<f64> {
    let rot = Rotation3::from_euler_angles(
        rotation_deg[0].to_radians(),
        rotation_deg[1].to_radians(),
        rotation_deg[2].to_radians(),
    );
    Isometry3::from_parts(
        Translation3::from(translation_mm),
        UnitQuaternion::from_rotation_matrix(&rot),
    )
}

/// Build the STEP assembly occurrence list from the **solved** poses of `asm`.
///
/// * `asm` must already have been solved; `asm.parts[i].pose` is what is exported.
/// * `seeds` are the raw placement-table poses in the same order (audit only).
/// * `specs` carries the instance identity and master solid per occurrence.
///
/// Returns the STEP instances in input order plus a [`PoseExportAudit`] that
/// proves each exported transform reconstructs the solved pose. Fails when the
/// three slices do not describe the same occurrences.
pub fn step_instances_from_solved_poses<'a>(
    asm: &AssemblyGraph,
    seeds: &[Isometry3<f64>],
    specs: &[SolvedInstanceSpec<'a>],
) -> Result<(Vec<StepAssemblyInstance<'a>>, PoseExportAudit), String> {
    if asm.parts.len() != specs.len() || seeds.len() != specs.len() {
        return Err(format!(
            "pose export mismatch: solved parts={}, seeds={}, instance specs={}",
            asm.parts.len(),
            seeds.len(),
            specs.len()
        ));
    }

    let mut audit = PoseExportAudit {
        max_translation_error_mm: 0.0,
        max_rotation_error_rad: 0.0,
        max_solved_correction_mm: 0.0,
    };
    let mut instances = Vec::with_capacity(specs.len());

    for (idx, spec) in specs.iter().enumerate() {
        let solved = &asm.parts[idx].pose;
        let (translation_mm, rotation_deg) = pose_to_step_transform(solved);
        let rebuilt = step_transform_to_pose(translation_mm, rotation_deg);

        audit.max_translation_error_mm = audit
            .max_translation_error_mm
            .max((rebuilt.translation.vector - solved.translation.vector).norm());
        audit.max_rotation_error_rad = audit
            .max_rotation_error_rad
            .max((rebuilt.rotation * solved.rotation.inverse()).angle());
        audit.max_solved_correction_mm = audit
            .max_solved_correction_mm
            .max((solved.translation.vector - seeds[idx].translation.vector).norm());

        instances.push(StepAssemblyInstance {
            instance_name: spec.instance_name,
            part_number: spec.part_number,
            solid: spec.solid,
            translation_mm,
            rotation_deg,
            rgb: spec.rgb,
        });
    }

    Ok((instances, audit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_assembly::mates::{AssemblyPartInstance, MateConstraint};
    use aether_kernel::brep::make_box_brep;
    use nalgebra::Vector3;

    fn part(name: &str, grounded: bool, pose: Isometry3<f64>) -> AssemblyPartInstance {
        AssemblyPartInstance {
            id: 0,
            name: name.into(),
            part_number: format!("PN-{name}"),
            is_grounded: grounded,
            pose,
            local_bbox_min: [-20.0, -20.0, -2.0],
            local_bbox_max: [20.0, 20.0, 2.0],
            local_triangles: vec![],
        }
    }

    #[test]
    fn pose_euler_roundtrip_matches_step_writer_convention() {
        // Includes a gimbal-lock pitch of exactly 90 deg (M16 bolts in the turbofan
        // are exported as [0, 90, 0]) and a mixed multi-axis rotation.
        let cases: [([f64; 3], [f64; 3]); 4] = [
            ([12.5, -33.0, 7.25], [0.0, 0.0, 0.0]),
            ([1020.0, -790.0, 340.0], [0.0, 90.0, 0.0]),
            ([-88.0, 45.5, 610.0], [17.0, -23.0, 61.0]),
            ([0.0, 0.0, 0.0], [180.0, 0.0, 180.0]),
        ];
        for (translation, rotation_deg) in cases {
            let pose = step_transform_to_pose(translation, rotation_deg);
            let (t, r) = pose_to_step_transform(&pose);
            // Translation is copied verbatim.
            assert_eq!(t, translation);
            let rebuilt = step_transform_to_pose(t, r);
            assert!(
                (rebuilt.translation.vector - pose.translation.vector).norm() < 1e-12,
                "translation lost for {rotation_deg:?}"
            );
            assert!(
                (rebuilt.rotation * pose.rotation.inverse()).angle() < 1e-12,
                "rotation lost for {rotation_deg:?}: angle={}",
                (rebuilt.rotation * pose.rotation.inverse()).angle()
            );
            // The rebuilt rotation must be the same matrix the STEP writer emits.
            let writer_rot = Rotation3::from_euler_angles(r[0].to_radians(), r[1].to_radians(), r[2].to_radians());
            let delta = (writer_rot.into_inner() - pose.rotation.to_rotation_matrix().into_inner()).norm();
            assert!(delta < 1e-12, "STEP writer rotation differs by {delta}");
        }
    }

    #[test]
    fn exported_step_transform_carries_solved_pose_not_raw_placement() {
        // Grounded base plate + free plate seeded far off its coincident-plane mate.
        let mut asm = AssemblyGraph::default();
        let base = asm.add_part(part("Base", true, Isometry3::identity()));
        let mut seed = Isometry3::translation(8.0, 9.0, 75.0);
        seed.rotation = UnitQuaternion::from_axis_angle(&Vector3::x_axis(), 0.35);
        let plate = asm.add_part(part("Plate", false, seed));
        asm.add_mate(MateConstraint::CoincidentPlanes {
            part_a: base,
            local_origin_a: [0.0, 0.0, 2.0],
            local_normal_a: [0.0, 0.0, 1.0],
            part_b: plate,
            local_origin_b: [0.0, 0.0, 0.0],
            local_normal_b: [0.0, 0.0, 1.0],
        });
        let seeds = vec![asm.parts[base].pose, asm.parts[plate].pose];
        let report = asm.solve_mates(40, 1e-9);
        assert!(report.converged, "reason={:?}", report.reason);
        let solved = asm.parts[plate].pose;

        let solid = make_box_brep(40.0, 40.0, 4.0, "test_plate");
        let specs = [
            SolvedInstanceSpec {
                instance_name: "Base",
                part_number: "PN-Base",
                solid: &solid,
                rgb: None,
            },
            SolvedInstanceSpec {
                instance_name: "Plate",
                part_number: "PN-Plate",
                solid: &solid,
                rgb: None,
            },
        ];
        let (instances, audit) = step_instances_from_solved_poses(&asm, &seeds, &specs).expect("pose export must work");
        assert_eq!(instances.len(), 2);
        assert_eq!(instances[1].instance_name, "Plate");
        assert!(
            audit.is_exact(),
            "exported transform must reconstruct the solver pose: {:?}",
            audit
        );
        assert!(
            audit.max_solved_correction_mm > 1.0,
            "fixture must force the solver to move the plate, correction={}",
            audit.max_solved_correction_mm
        );

        // Exported translation is exactly the solved pose translation...
        assert_eq!(
            instances[1].translation_mm,
            [solved.translation.x, solved.translation.y, solved.translation.z]
        );
        // ...and demonstrably not the raw placement seed.
        assert!(
            (Vector3::from(instances[1].translation_mm) - seeds[1].translation.vector).norm() > 1.0,
            "export must not fall back to the raw placement table"
        );
        let rebuilt = step_transform_to_pose(instances[1].translation_mm, instances[1].rotation_deg);
        assert!(
            (rebuilt.rotation * solved.rotation.inverse()).angle() < POSE_EXPORT_TOL_RAD,
            "exported Euler angles must reconstruct the solved rotation"
        );
    }

    #[test]
    fn pose_export_rejects_mismatched_instance_lists() {
        let mut asm = AssemblyGraph::default();
        asm.add_part(part("A", true, Isometry3::identity()));
        asm.add_part(part("B", false, Isometry3::translation(1.0, 0.0, 0.0)));
        let seeds = vec![asm.parts[0].pose, asm.parts[1].pose];
        let solid = make_box_brep(10.0, 10.0, 10.0, "mismatch_box");
        let specs = [SolvedInstanceSpec {
            instance_name: "A",
            part_number: "PN-A",
            solid: &solid,
            rgb: None,
        }];
        assert!(
            step_instances_from_solved_poses(&asm, &seeds, &specs).is_err(),
            "one instance spec for two solved parts must be rejected"
        );
        let specs2 = [
            SolvedInstanceSpec {
                instance_name: "A",
                part_number: "PN-A",
                solid: &solid,
                rgb: None,
            },
            SolvedInstanceSpec {
                instance_name: "B",
                part_number: "PN-B",
                solid: &solid,
                rgb: None,
            },
        ];
        assert!(
            step_instances_from_solved_poses(&asm, &seeds[..1], &specs2).is_err(),
            "one seed pose for two instances must be rejected"
        );
    }
}
