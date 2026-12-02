use crate::pose_export::{step_instances_from_solved_poses, SolvedInstanceSpec};
use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, BomItem, MateConstraint, MateSolveReport};
use aether_contracts::ConstructiveOpKind;
use aether_kernel::brep::{
    boolean_brep_fast, diagnose_triangle_mesh_open_edges, make_box_brep, make_cylinder_brep, BRepSolid,
};
use aether_kernel::exact_boolean::extrude_polygon_exact;
use aether_kernel::exact_features::{revolve_profile_brep, solid_from_exact_brep, translate_brep_solid};
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::mechanical_features::{
    helix_spring_closed_ground_brep, hex_bolt_threaded_brep, sweep_ybc_tube_brep,
};
use aether_kernel::step_io::StepPart21Writer;
use nalgebra::{Isometry3, Matrix3, Point3, Rotation3, Translation3, UnitQuaternion, Vector3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChassisPartRecord {
    pub instance_name: String,
    pub part_number: String,
    pub subsystem: String,
    pub step_file: String,
    pub translation_mm: [f64; 3],
    pub rotation_deg: [f64; 3],
    pub volume_mm3: f64,
    pub bbox_min_mm: [f64; 3],
    pub bbox_max_mm: [f64; 3],
    pub vertex_count: usize,
    pub face_count: usize,
    pub is_watertight: bool,
    pub has_exact_brep: bool,
    pub step_bytes: usize,
    pub build_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChassisBoundaryNote {
    pub component: String,
    pub category: String,
    pub severity: String,
    pub detail: String,
}

impl ChassisBoundaryNote {
    /// `true` when this finding must fail validation rather than being reported and ignored.
    pub fn is_error(&self) -> bool {
        self.severity.eq_ignore_ascii_case("ERROR")
    }
}

/// Severity used by every builder for a part whose emitted triangle mesh is not a closed
/// 2-manifold. A non-watertight STEP part is a build failure, not an advisory: `WARN` let the
/// `18_Rear_Upright_LH` regression ship silently, `ERROR` fails the build-report assertions and
/// the `--build-*` CLI exit status.
pub const WATERTIGHT_SEVERITY: &str = "ERROR";

/// Human-readable detail for a non-watertight part, built from the kernel's open-edge diagnostic
/// so the failing build names the offending coordinates, owning faces and feature provenance.
pub fn watertight_finding_detail(solid: &BRepSolid) -> String {
    let open_edges = diagnose_triangle_mesh_open_edges(solid);
    let mut detail = format!(
        "Triangle mesh is not a closed 2-manifold: {} open edge(s) across {} faces, volume={:.1} mm^3",
        open_edges.len(),
        solid.faces.len(),
        solid.volume_mm3
    );
    if let Some(first) = open_edges.first() {
        detail.push_str(&format!("; first: {}", first));
    }
    detail
}

/// Boundary note for one non-watertight chassis part (escalated to [`WATERTIGHT_SEVERITY`]).
pub fn watertight_finding(component: &str, solid: &BRepSolid) -> ChassisBoundaryNote {
    ChassisBoundaryNote {
        component: component.to_string(),
        category: "Watertightness".into(),
        severity: WATERTIGHT_SEVERITY.into(),
        detail: watertight_finding_detail(solid),
    }
}

/// Parametric spec for the 992 Carrera chassis & suspension assembly.
///
/// The spec is deliberately two-levelled:
///
/// **Level 1 — packaging / assembly layout** (moves whole occurrence groups):
/// * `wheelbase_mm` places the rear axle station (`front_axle_x + wheelbase`) and
///   therefore every rear wheel-end occurrence.
/// * `track_front_mm` / `track_rear_mm` place the hub |Y| of the front/rear wheel-end
///   occurrences (`track/2`), with the upright/hub/rotor/caliper/half-shaft
///   inboard offsets preserved.
///
/// **Level 2 — per-part engineering parameters** (change the solids themselves):
/// * Rocker sill (`CHS-SIL-02`, the reference parametric part): `sill_length_mm`,
///   `sill_hole_count`, `sill_hole_radius_mm` plus the second-level section and bore
///   pattern dimensions `sill_section_height_mm`, `sill_section_depth_mm`,
///   `sill_bore_start_margin_mm`, `sill_bore_end_margin_mm`. Every one of them is
///   threaded into the `extrude_polygon_exact` B-Rep or into the real cylindrical
///   lightening bores punched through it.
/// * Front strut tower brace (`CHS-FTB-05`): the camber-plate mount is fully
///   parametric — `tower_ring_radius_mm`, `tower_center_bore_radius_mm`,
///   `tower_stud_circle_radius_mm`, `tower_stud_radius_mm`, `tower_stud_count`.
/// * Front crash box rail (`CHS-CRH-03`): `crash_rail_across_flats_mm` sizes the
///   octagonal crash box section and the matching end flange / bolt pattern.
///
/// Default values reproduce the as-built 992 masters bit-for-bit: every method below
/// evaluates to the historical literal at [`ChassisSpec::default`] (asserted by the
/// `spec_parameterization_eval` regression tests).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChassisSpec {
    pub wheelbase_mm: f64,
    pub track_front_mm: f64,
    pub track_rear_mm: f64,
    pub sill_length_mm: f64,
    pub sill_hole_count: usize,
    pub sill_hole_radius_mm: f64,
    pub sill_section_height_mm: f64,
    pub sill_section_depth_mm: f64,
    pub sill_bore_start_margin_mm: f64,
    pub sill_bore_end_margin_mm: f64,
    pub tower_ring_radius_mm: f64,
    pub tower_center_bore_radius_mm: f64,
    pub tower_stud_circle_radius_mm: f64,
    pub tower_stud_radius_mm: f64,
    pub tower_stud_count: usize,
    pub crash_rail_across_flats_mm: f64,
}

impl Default for ChassisSpec {
    fn default() -> Self {
        Self {
            wheelbase_mm: 2450.0,
            track_front_mm: 1580.0,
            track_rear_mm: 1570.0,
            sill_length_mm: 1810.0,
            sill_hole_count: 6,
            sill_hole_radius_mm: 24.0,
            sill_section_height_mm: 118.0,
            sill_section_depth_mm: 70.0,
            sill_bore_start_margin_mm: 150.0,
            sill_bore_end_margin_mm: 160.0,
            tower_ring_radius_mm: 72.0,
            tower_center_bore_radius_mm: 38.0,
            tower_stud_circle_radius_mm: 54.0,
            tower_stud_radius_mm: 6.2,
            tower_stud_count: 3,
            crash_rail_across_flats_mm: 84.0,
        }
    }
}

impl ChassisSpec {
    /// Front axle X of the 992 monocoque master (fixed by the front bulkhead).
    pub const FRONT_AXLE_X_MM: f64 = 1020.0;
    /// Default rocker-sill extrusion length used to normalise the bore pattern.
    pub const NOMINAL_SILL_LENGTH_MM: f64 = 1810.0;
    /// Bore pattern end margins of the nominal sill (150 mm in from each end).
    pub const SILL_HOLE_START_MM: f64 = 150.0;
    pub const SILL_HOLE_END_MM: f64 = 1650.0;
    /// Bottom Z of the rocker-sill extrusion (the sill B-Rep is extruded from here).
    pub const SILL_BASE_Z_MM: f64 = 125.0;
    /// Minimum radial web left between a sill lightening bore and the sill skin.
    pub const SILL_MIN_BORE_WEB_MM: f64 = 10.0;
    /// Minimum ligament between two adjacent sill lightening bores.
    pub const SILL_MIN_BORE_LIGAMENT_MM: f64 = 10.0;
    /// Axial (|Y|) reach of the sill bore cutter beyond the sill skin.
    pub const SILL_BORE_BREAKOUT_MM: f64 = 10.0;
    /// Corner chamfer of the octagonal front crash-box section (across-flats inset).
    pub const CRASH_RAIL_CORNER_CUT_MM: f64 = 16.0;
    /// Flange plate overhang past the crash-box across-flats.
    pub const CRASH_RAIL_FLANGE_OVERHANG_MM: f64 = 17.0;
    /// Radial inset of the M12 flange bolts from the crash-box across-flats edge.
    pub const CRASH_RAIL_BOLT_INSET_MM: f64 = 2.0;
    /// Radial wall kept between the tower centre bore and the three stud holes.
    pub const TOWER_MIN_STUD_WEB_MM: f64 = 4.0;
    /// Radial wall kept between the tower stud holes and the tower ring OD.
    pub const TOWER_MIN_RING_WEB_MM: f64 = 4.0;
    /// The tower ring must reach the transverse brace bar (`|Y| = 428`, ring centre 490).
    pub const TOWER_MIN_RING_TO_BAR_MM: f64 = 62.0;
    /// Half length (X) of the strut-tower brace crossbar; the ring centre sits 490 mm out.
    pub const TOWER_BAR_HALF_SPAN_MM: f64 = 428.0;
    pub const TOWER_BAR_RING_CENTRE_MM: f64 = 490.0;

    pub fn rear_axle_x_mm(&self) -> f64 {
        Self::FRONT_AXLE_X_MM + self.wheelbase_mm
    }

    pub fn front_hub_y_mm(&self) -> f64 {
        0.5 * self.track_front_mm
    }

    pub fn rear_hub_y_mm(&self) -> f64 {
        0.5 * self.track_rear_mm
    }

    /// Longitudinal X position (local to the sill extrusion origin) of bore `k`.
    pub fn sill_bore_x_mm(&self, k: usize) -> f64 {
        let scale = self.sill_length_mm / Self::NOMINAL_SILL_LENGTH_MM;
        let start = self.sill_bore_start_margin_mm * scale;
        let end = (Self::NOMINAL_SILL_LENGTH_MM - self.sill_bore_end_margin_mm) * scale;
        if self.sill_hole_count <= 1 {
            0.5 * (start + end)
        } else {
            start + (end - start) * (k as f64) / ((self.sill_hole_count - 1) as f64)
        }
    }

    /// Z centre of the sill lightening bores: mid-height of the sill section.
    pub fn sill_bore_z_mm(&self) -> f64 {
        Self::SILL_BASE_Z_MM + 0.5 * self.sill_section_height_mm
    }

    /// Length of the bore cutter along Y: the sill depth plus a full breakout each side.
    pub fn sill_bore_cutter_length_mm(&self) -> f64 {
        self.sill_section_depth_mm + 2.0 * Self::SILL_BORE_BREAKOUT_MM
    }

    /// Base Y of the bore cutter (it is centred on the sill mid-plane Y = 0).
    pub fn sill_bore_cutter_y0_mm(&self) -> f64 {
        -0.5 * self.sill_bore_cutter_length_mm()
    }

    /// Axial span (mm) between the first and the last sill bore.
    pub fn sill_bore_span_mm(&self) -> f64 {
        self.sill_length_mm
            * (1.0 - (self.sill_bore_start_margin_mm + self.sill_bore_end_margin_mm) / Self::NOMINAL_SILL_LENGTH_MM)
    }

    /// Half of the crash-box across-flats dimension.
    pub fn crash_rail_half_flats_mm(&self) -> f64 {
        0.5 * self.crash_rail_across_flats_mm
    }

    /// Octagon corner-cut coordinate: `half_flats - 16 mm` chamfer leg.
    pub fn crash_rail_inset_mm(&self) -> f64 {
        self.crash_rail_half_flats_mm() - Self::CRASH_RAIL_CORNER_CUT_MM
    }

    /// Half-width of the square end flange welded onto the crash box.
    pub fn crash_rail_flange_half_mm(&self) -> f64 {
        self.crash_rail_half_flats_mm() + Self::CRASH_RAIL_FLANGE_OVERHANG_MM
    }

    /// |Y| / |Z| offset of the four M12 flange bolts from the rail axis.
    pub fn crash_rail_bolt_offset_mm(&self) -> f64 {
        self.crash_rail_half_flats_mm() - Self::CRASH_RAIL_BOLT_INSET_MM
    }

    /// Validate the spec before any geometry is built.
    ///
    /// Every rule is a real manufacturability / packaging constraint, not a smoke
    /// test: bore break-out, minimum ligaments, ring wall thickness and stud pitch
    /// are all rejected with the offending field and the allowed range named.
    pub fn validate(&self) -> Result<(), String> {
        let finite = [
            ("wheelbase_mm", self.wheelbase_mm),
            ("track_front_mm", self.track_front_mm),
            ("track_rear_mm", self.track_rear_mm),
            ("sill_length_mm", self.sill_length_mm),
            ("sill_hole_radius_mm", self.sill_hole_radius_mm),
            ("sill_section_height_mm", self.sill_section_height_mm),
            ("sill_section_depth_mm", self.sill_section_depth_mm),
            ("sill_bore_start_margin_mm", self.sill_bore_start_margin_mm),
            ("sill_bore_end_margin_mm", self.sill_bore_end_margin_mm),
            ("tower_ring_radius_mm", self.tower_ring_radius_mm),
            ("tower_center_bore_radius_mm", self.tower_center_bore_radius_mm),
            ("tower_stud_circle_radius_mm", self.tower_stud_circle_radius_mm),
            ("tower_stud_radius_mm", self.tower_stud_radius_mm),
            ("crash_rail_across_flats_mm", self.crash_rail_across_flats_mm),
        ];
        for (name, value) in finite {
            if !value.is_finite() {
                return Err(format!("invalid ChassisSpec.{name}: {value} is not finite"));
            }
        }

        // ---- level 1: packaging layout -------------------------------------------------
        if !(1200.0..=3600.0).contains(&self.wheelbase_mm) {
            return Err(format!(
                "invalid ChassisSpec.wheelbase_mm={:.1} (supported 1200..3600 mm)",
                self.wheelbase_mm
            ));
        }
        for (name, value) in [
            ("track_front_mm", self.track_front_mm),
            ("track_rear_mm", self.track_rear_mm),
        ] {
            if !(800.0..=2200.0).contains(&value) {
                return Err(format!(
                    "invalid ChassisSpec.{name}={value:.1} (supported 800..2200 mm)"
                ));
            }
        }

        // ---- level 2: rocker sill ------------------------------------------------------
        if !(600.0..=4000.0).contains(&self.sill_length_mm) {
            return Err(format!(
                "invalid ChassisSpec.sill_length_mm={:.1} (supported 600..4000 mm)",
                self.sill_length_mm
            ));
        }
        if self.sill_hole_count > 24 {
            return Err(format!(
                "invalid ChassisSpec.sill_hole_count={} (supported 0..=24 bores)",
                self.sill_hole_count
            ));
        }
        if !(20.0..=200.0).contains(&self.sill_section_height_mm) {
            return Err(format!(
                "invalid ChassisSpec.sill_section_height_mm={:.1} (supported 20..200 mm)",
                self.sill_section_height_mm
            ));
        }
        if !(10.0..=250.0).contains(&self.sill_section_depth_mm) {
            return Err(format!(
                "invalid ChassisSpec.sill_section_depth_mm={:.1} (supported 10..250 mm)",
                self.sill_section_depth_mm
            ));
        }
        // Lightening-bore rules only apply when the spec actually asks for a bore pattern;
        // an unperforated sill (`sill_hole_count == 0`) is a valid solid box section.
        if self.sill_hole_count > 0 {
            // A lightening bore must not break out of the sill web in Z.
            let max_bore_r = 0.5 * self.sill_section_height_mm - Self::SILL_MIN_BORE_WEB_MM;
            if !(self.sill_hole_radius_mm > 0.0 && self.sill_hole_radius_mm <= max_bore_r) {
                return Err(format!(
                    "invalid ChassisSpec.sill_hole_radius_mm={:.2}: a bore must leave a {:.1} mm web in the {:.1} mm sill section, so radius must be in (0, {:.2}] mm",
                    self.sill_hole_radius_mm,
                    Self::SILL_MIN_BORE_WEB_MM,
                    self.sill_section_height_mm,
                    max_bore_r
                ));
            }
            // The bore pattern must stay inside the extrusion in X.
            for (name, margin) in [
                ("sill_bore_start_margin_mm", self.sill_bore_start_margin_mm),
                ("sill_bore_end_margin_mm", self.sill_bore_end_margin_mm),
            ] {
                if margin < self.sill_hole_radius_mm + Self::SILL_MIN_BORE_LIGAMENT_MM {
                    return Err(format!(
                        "invalid ChassisSpec.{name}={margin:.2}: the bore pattern would break out of the {:.1} mm sill end (needs >= r + {:.1} = {:.2} mm)",
                        self.sill_length_mm,
                        Self::SILL_MIN_BORE_LIGAMENT_MM,
                        self.sill_hole_radius_mm + Self::SILL_MIN_BORE_LIGAMENT_MM
                    ));
                }
            }
            if self.sill_hole_count >= 2 {
                let pitch = self.sill_bore_span_mm() / ((self.sill_hole_count - 1) as f64);
                let required = 2.0 * self.sill_hole_radius_mm + Self::SILL_MIN_BORE_LIGAMENT_MM;
                if pitch < required {
                    return Err(format!(
                        "invalid ChassisSpec.sill_hole_count={} over a {:.1} mm pattern (pitch {:.2} mm < {:.2} mm = 2r + ligament): adjacent bores would merge",
                        self.sill_hole_count,
                        self.sill_bore_span_mm(),
                        pitch,
                        required
                    ));
                }
            }
        }

        // ---- level 2: front strut tower mount ------------------------------------------
        if !(1.0..=20.0).contains(&self.tower_stud_radius_mm) {
            return Err(format!(
                "invalid ChassisSpec.tower_stud_radius_mm={:.2} (supported 1..20 mm)",
                self.tower_stud_radius_mm
            ));
        }
        if !(2..=12).contains(&self.tower_stud_count) {
            return Err(format!(
                "invalid ChassisSpec.tower_stud_count={} (supported 2..=12 studs)",
                self.tower_stud_count
            ));
        }
        if !(5.0..=150.0).contains(&self.tower_center_bore_radius_mm) {
            return Err(format!(
                "invalid ChassisSpec.tower_center_bore_radius_mm={:.2} (supported 5..150 mm)",
                self.tower_center_bore_radius_mm
            ));
        }
        if !(5.0..=190.0).contains(&self.tower_stud_circle_radius_mm) {
            return Err(format!(
                "invalid ChassisSpec.tower_stud_circle_radius_mm={:.2} (supported 5..190 mm)",
                self.tower_stud_circle_radius_mm
            ));
        }
        if self.tower_ring_radius_mm < Self::TOWER_MIN_RING_TO_BAR_MM || self.tower_ring_radius_mm > 200.0 {
            return Err(format!(
                "invalid ChassisSpec.tower_ring_radius_mm={:.2}: the ring must reach the {} mm-out brace bar, so radius is in {:.0}..200 mm",
                self.tower_ring_radius_mm,
                (Self::TOWER_BAR_RING_CENTRE_MM - Self::TOWER_BAR_HALF_SPAN_MM) as i64,
                Self::TOWER_MIN_RING_TO_BAR_MM
            ));
        }
        if self.tower_center_bore_radius_mm + Self::TOWER_MIN_RING_WEB_MM > self.tower_ring_radius_mm {
            return Err(format!(
                "invalid ChassisSpec.tower_center_bore_radius_mm={:.2}: the centre bore must leave a {:.1} mm wall inside the {:.2} mm ring",
                self.tower_center_bore_radius_mm,
                Self::TOWER_MIN_RING_WEB_MM,
                self.tower_ring_radius_mm
            ));
        }
        if self.tower_stud_circle_radius_mm + self.tower_stud_radius_mm + Self::TOWER_MIN_RING_WEB_MM
            > self.tower_ring_radius_mm
        {
            return Err(format!(
                "invalid ChassisSpec.tower_stud_circle_radius_mm={:.2} with tower_stud_radius_mm={:.2}: stud holes would break out of the {:.2} mm ring",
                self.tower_stud_circle_radius_mm, self.tower_stud_radius_mm, self.tower_ring_radius_mm
            ));
        }
        if self.tower_center_bore_radius_mm + self.tower_stud_radius_mm + Self::TOWER_MIN_STUD_WEB_MM
            > self.tower_stud_circle_radius_mm
        {
            return Err(format!(
                "invalid ChassisSpec.tower_center_bore_radius_mm={:.2}: the stud holes would merge into the centre bore",
                self.tower_center_bore_radius_mm
            ));
        }
        let stud_pitch = std::f64::consts::TAU * self.tower_stud_circle_radius_mm / (self.tower_stud_count as f64);
        if stud_pitch <= 2.0 * self.tower_stud_radius_mm + 2.0 {
            return Err(format!(
                "invalid ChassisSpec.tower_stud_count={} on a {:.2} mm circle: {:.2} mm pitch leaves no web between {:.2} mm-radius stud holes",
                self.tower_stud_count,
                self.tower_stud_circle_radius_mm,
                stud_pitch,
                self.tower_stud_radius_mm
            ));
        }

        // ---- level 2: front crash box --------------------------------------------------
        let min_across_flats = 2.0 * (Self::CRASH_RAIL_CORNER_CUT_MM + 4.0);
        if !(min_across_flats..=300.0).contains(&self.crash_rail_across_flats_mm) {
            return Err(format!(
                "invalid ChassisSpec.crash_rail_across_flats_mm={:.1} (supported {:.0}..300 mm: the {:.0} mm octagon corner chamfer must leave a section wall)",
                self.crash_rail_across_flats_mm,
                min_across_flats,
                Self::CRASH_RAIL_CORNER_CUT_MM
            ));
        }
        Ok(())
    }
}

/// One occurrence of the chassis assembly placement table.
#[derive(Debug, Clone, PartialEq)]
pub struct ChassisPlacement {
    pub instance_name: String,
    pub part_number: &'static str,
    pub translation_mm: [f64; 3],
    pub rotation_deg: [f64; 3],
}

/// Result of the front-suspension jounce clearance sweep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JounceClearanceSweep {
    pub dof_planar: isize,
    pub dof_spatial: isize,
    pub stroke_mm: f64,
    pub clashes: usize,
    pub min_clearance_mm: f64,
    /// World Z extent covered by the jounced wheel envelope over the whole sweep.
    pub swept_z_mm: [f64; 2],
    /// World Z extent of the wheel-house liner obstacle.
    pub obstacle_z_mm: [f64; 2],
    /// True when the sweep traverses the obstacle's full Z coordinate range.
    pub traverses_obstacle_z: bool,
    pub obstacle_name: String,
    /// Every grounded obstacle considered by the sweep (subframe, liner, extras).
    pub obstacles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChassisBuildReport {
    pub chassis_spec: String,
    pub spec: ChassisSpec,
    pub wheelbase_mm: f64,
    pub front_track_mm: f64,
    pub rear_track_mm: f64,
    pub total_components: usize,
    pub unique_step_files: usize,
    pub all_watertight: bool,
    pub exact_brep_parts: usize,
    pub total_volume_mm3: f64,
    pub overall_bbox_min_mm: [f64; 3],
    pub overall_bbox_max_mm: [f64; 3],
    pub mate_report: MateSolveReport,
    pub mate_converged: bool,
    pub mate_iterations: usize,
    pub mate_max_residual_mm: f64,
    pub dof_remaining: isize,
    pub over_constrained: bool,
    pub jounce_kinematic_clashes: usize,
    pub jounce_min_clearance_mm: f64,
    pub jounce_sweep: JounceClearanceSweep,
    pub steer_kinematic_clashes: usize,
    pub car_body_fit_clashes: usize,
    pub pose_export_audit: crate::pose_export::PoseExportAudit,
    pub bom: Vec<BomItem>,
    pub parts: Vec<ChassisPartRecord>,
    pub boundary_findings: Vec<ChassisBoundaryNote>,
    pub unified_step_bytes: usize,
}

struct BuiltChassisPart {
    part_number: String,
    subsystem: String,
    file_name: String,
    solid: BRepSolid,
    build_ms: f64,
}

fn chassis_rgb(pn: &str) -> [f64; 3] {
    match pn {
        "CHS-FLR-01" | "CHS-SIL-02" | "CHS-CRH-03" => [0.24, 0.27, 0.32], // Satin Anodized Alu Monocoque
        "CHS-FSB-04" | "CHS-RSB-06" => [0.62, 0.65, 0.70],                // Cast Hydroformed Al Subframes
        "CHS-FTB-05" | "CHS-RTB-07" => [0.80, 0.82, 0.86],                // Billet Brushed Al Tower Braces
        "SUS-FKNL-08" | "SUS-FKNR-09" | "SUS-RKNL-18" | "SUS-RKNR-19" => [0.74, 0.76, 0.80], // Forged Uprights
        "SUS-FLCA-10" | "SUS-FTEN-11" | "SUS-RLCA-20" | "SUS-RUC-21" | "SUS-RTOE-22" | "SUS-RTRL-23" => {
            [0.46, 0.50, 0.56]
        } // Dark Gunmetal Forged Al Links
        "SUS-FDMP-12" | "SUS-RDMP-24" => [0.86, 0.64, 0.14],              // Ohlins/Bilstein Gold Coilover Bodies
        "SUS-FTOP-13" => [0.16, 0.42, 0.76],                              // Anodized Blue Camber Plate & Chrome Rod
        "SUS-FSPR-14" | "SUS-RSPR-25" => [0.85, 0.14, 0.12],              // Guards Red Coil Springs
        "STR-RCK-15" | "STR-TIE-16" | "STR-COL-17" => [0.35, 0.39, 0.44], // EPS Rack & Steering Column
        "ARB-FRT-26" | "ARB-RER-27" => [0.18, 0.52, 0.78],                // Spring-Steel Anti-Roll Bars
        "ARB-LNK-28" | "FST-M12-33" => [0.76, 0.78, 0.81],                // Stainless Drop Links & Bolts
        "WHL-HUB-29" | "BRK-ROT-30" => [0.65, 0.67, 0.71],                // Steel Hub Flange & Vented Rotor
        "BRK-CAL-31" => [0.86, 0.10, 0.10],                               // Monoblock 6-Piston Red Caliper
        "DRV-AXL-32" => [0.22, 0.24, 0.28],                               // High-Strength CV Half-Shafts
        _ => [0.65, 0.68, 0.72],
    }
}

fn solid_local_triangles(solid: &BRepSolid) -> Vec<[[f64; 3]; 3]> {
    // The assembly clash narrow phase compares *triangles*, so an exact part must be measured from
    // a chord-refined tessellation of its analytic B-Rep: the raw exact-to-mesh triangulation of a
    // trimmed cylindrical face can sag several mm across a bore (measured 2.65 mm on the R25 front
    // strut bore, which has 1.5 mm radial clearance to the R23.5 damper tube), which reports a
    // phantom interference that the analytic solids do not have. Faceted (BSP) parts are their own
    // mesh and are unaffected.
    let refined = aether_kernel::exact_tessellator::chord_refined_tessellation(solid);
    let source = refined.as_ref().unwrap_or(solid);
    let mut out = Vec::new();
    for f in &source.faces {
        for tri in &f.triangles {
            out.push([
                source.vertices[tri[0]],
                source.vertices[tri[1]],
                source.vertices[tri[2]],
            ]);
        }
    }
    out
}

fn make_box_at(dx: f64, dy: f64, dz: f64, origin: [f64; 3], tag: &str) -> BRepSolid {
    let b = make_box_brep(dx, dy, dz, tag);
    translate_brep_solid(&b, origin, tag)
}

fn k_bool(base: BRepSolid, tool: BRepSolid, op: ConstructiveOpKind, tag: &str) -> Result<BRepSolid, String> {
    let v_before = base.volume_mm3;
    let (res, _) = boolean_brep_fast(&base, &tool, op, tag, false)?;
    #[cfg(test)]
    watertight_regression::record_boolean_step(tag, &res);
    let dv = res.volume_mm3 - v_before;
    if op == ConstructiveOpKind::BooleanSubtract {
        if dv.abs() < 1e-3 {
            return Err(format!(
                "ERR_NO_OP_BOOLEAN on '{}': |dV|={:.6} mm^3 (base bbox Z=[{:.1}, {:.1}], tool bbox Z=[{:.1}, {:.1}])",
                tag,
                dv.abs(),
                base.bbox_min[2],
                base.bbox_max[2],
                tool.bbox_min[2],
                tool.bbox_max[2]
            ));
        }
        if v_before > 1e-3 && (-dv) > 0.95 * v_before {
            return Err(format!(
                "ERR_CATASTROPHIC_OVERCUT on '{}': {:.1} -> {:.1} mm^3",
                tag, v_before, res.volume_mm3
            ));
        }
    }
    Ok(res)
}

/// Compute Euler angles `(rx_deg, ry_deg, rz_deg)` (matching `Rotation3::from_euler_angles(rx, ry, rz)`)
/// aligning local `+Z` to `to - from` with local `+X` lying in `hint_x` hemisphere, plus span length.
fn align_z_segment(from: [f64; 3], to: [f64; 3], hint_x: [f64; 3]) -> ([f64; 3], f64) {
    let d = Vector3::from(to) - Vector3::from(from);
    let len = d.norm().max(1e-6);
    let z = d / len;
    let h = Vector3::from(hint_x);
    let x_proj = h - z * h.dot(&z);
    let x = x_proj.try_normalize(1e-9).unwrap_or_else(|| {
        let alt = if z.x.abs() < 0.8 { Vector3::x() } else { Vector3::y() };
        (alt - z * alt.dot(&z)).normalize()
    });
    let y = z.cross(&x).normalize();
    let x_ortho = y.cross(&z).normalize();
    let rot = Rotation3::from_matrix_unchecked(Matrix3::from_columns(&[x_ortho, y, z]));
    let (rx, ry, rz) = rot.euler_angles();
    ([rx.to_degrees(), ry.to_degrees(), rz.to_degrees()], len)
}

/// Build an extruded plate with symmetrically punched cylindrical mounting holes.
fn make_plate_with_bores(
    dx: f64,
    dy: f64,
    dz: f64,
    origin: [f64; 3],
    bores_xy_r: &[(f64, f64, f64)],
    tag: &str,
) -> Result<BRepSolid, String> {
    let mut base = make_box_at(dx, dy, dz, origin, tag);
    for &(bx, by, br) in bores_xy_r {
        let hole = make_cylinder_brep(
            br,
            dz + 4.0,
            [origin[0] + bx, origin[1] + by, origin[2] - 2.0],
            [0.0, 0.0, 1.0],
            &format!("{}_bore", tag),
        );
        base = k_bool(base, hole, ConstructiveOpKind::BooleanSubtract, tag)?;
    }
    Ok(base)
}

/// Build a forged control link spanning local `Z in [0..len]` with twin end bushing eyes and I-beam/hex body.
fn build_forged_link_z(
    len_mm: f64,
    eye_outer_r: f64,
    eye_bore_r: f64,
    eye_width_mm: f64,
    shank_w: f64,
    shank_h: f64,
    pocket_cut: bool,
    bore_axis: [f64; 3],
    tag: &str,
) -> Result<BRepSolid, String> {
    let z0 = eye_outer_r * 0.65;
    let z1 = (len_mm - eye_outer_r * 0.65).max(z0 + 10.0);
    let mut arm = make_box_at(shank_w, shank_h, z1 - z0, [-shank_w * 0.5, -shank_h * 0.5, z0], tag);
    if pocket_cut && (z1 - z0) > 65.0 && shank_w > 18.0 {
        let p_len = (z1 - z0) - 36.0;
        let p_w = shank_w - 10.0;
        let p_depth = shank_h * 0.28;
        let p1 = make_box_at(
            p_w,
            p_depth + 2.0,
            p_len,
            [-p_w * 0.5, shank_h * 0.5 - p_depth, z0 + 18.0],
            "IBeam_Pocket_Pos",
        );
        let p2 = make_box_at(
            p_w,
            p_depth + 2.0,
            p_len,
            [-p_w * 0.5, -shank_h * 0.5 - 2.0, z0 + 18.0],
            "IBeam_Pocket_Neg",
        );
        arm = k_bool(arm, p1, ConstructiveOpKind::BooleanSubtract, tag)?;
        arm = k_bool(arm, p2, ConstructiveOpKind::BooleanSubtract, tag)?;
    }

    let ax = Vector3::from(bore_axis).normalize();
    let half_eye = ax * (eye_width_mm * 0.5);
    let half_cut = ax * (eye_width_mm * 0.5 + 3.0);
    for end_z in [0.0, len_mm] {
        let boss = make_cylinder_brep(
            eye_outer_r,
            eye_width_mm,
            [-half_eye.x, -half_eye.y, end_z - half_eye.z],
            bore_axis,
            &format!("{}_eye", tag),
        );
        arm = k_bool(arm, boss, ConstructiveOpKind::BooleanUnion, tag)?;
        let bore = make_cylinder_brep(
            eye_bore_r,
            eye_width_mm + 6.0,
            [-half_cut.x, -half_cut.y, end_z - half_cut.z],
            bore_axis,
            &format!("{}_eye_bore", tag),
        );
        arm = k_bool(arm, bore, ConstructiveOpKind::BooleanSubtract, tag)?;
    }
    Ok(arm)
}

/// Build an authentic forged Front MacPherson Steering Knuckle / Upright (`is_right = false` for LH `-Y`).
/// Local frame centered at Wheel Hub Center `[0,0,0]`, aligned with global XYZ when `rot_deg = [0,0,0]`.
fn build_front_steering_knuckle(is_right: bool, tag: &str) -> Result<BRepSolid, String> {
    let ys = if is_right { -1.0 } else { 1.0 }; // Inboard direction sign (+Y on LH, -Y on RH)

    // 1. Main forged vertical body spine straddling Hub Center [0, 0, 0] (fused from LBJ Z=-108 to Caliper Z=+92, 6mm clear below Caliper_Ear_Gap Z=98)
    let y_hub_in = -22.5;
    let mut kn = make_box_at(88.0, 45.0, 200.0, [-44.0, y_hub_in, -108.0], tag);

    // Cylindrical bearing carrier housing along Y (R_outer = 56, Y: -22..+22)
    let carrier = make_cylinder_brep(56.0, 46.0, [0.0, -23.0, 0.0], [0.0, 1.0, 0.0], tag);
    kn = k_bool(kn, carrier, ConstructiveOpKind::BooleanUnion, tag)?;

    // 2. Upper MacPherson Strut Pinch Clamp Neck (centered at [2, +55*ys, +62], angled along KPI/Caster)
    let strut_origin = [2.0, 55.0 * ys, 62.0];
    let strut_top = [25.0, 175.0 * ys, 382.0];
    let u_strut = (Vector3::from(strut_top) - Vector3::from(strut_origin)).normalize();
    let neck = make_box_at(
        52.0,
        66.0,
        68.0,
        [-26.0, if is_right { -62.0 } else { -4.0 }, 24.0],
        tag,
    );
    kn = k_bool(kn, neck, ConstructiveOpKind::BooleanUnion, tag)?;
    let clamp_base = Vector3::from(strut_origin) - u_strut * 8.0;
    let clamp_col = make_cylinder_brep(
        34.0,
        74.0,
        [clamp_base.x, clamp_base.y, clamp_base.z],
        [u_strut.x, u_strut.y, u_strut.z],
        "Strut_Pinch_Boss",
    );
    kn = k_bool(kn, clamp_col, ConstructiveOpKind::BooleanUnion, tag)?;

    // 3. Brake Caliper Dual Mounting Ears (rising toward upper rotor Z = 90..158)
    let cal_ears = make_box_at(106.0, 24.0, 84.0, [-53.0, -12.0, 74.0], "Caliper_Ear_Web");
    kn = k_bool(kn, cal_ears, ConstructiveOpKind::BooleanUnion, tag)?;
    let ear_slot = make_box_at(44.0, 34.0, 62.0, [-22.0, -17.0, 98.0], "Caliper_Ear_Gap");
    kn = k_bool(kn, ear_slot, ConstructiveOpKind::BooleanSubtract, tag)?;

    // 4. Lower Ball-Joint Clevis Foot [0, +42*ys, -102]
    let lbj_arm = make_box_at(
        46.0,
        66.0,
        26.0,
        [-23.0, if is_right { -60.0 } else { -6.0 }, -108.0],
        "Lower_BallJoint_Foot",
    );
    kn = k_bool(kn, lbj_arm, ConstructiveOpKind::BooleanUnion, tag)?;
    let lbj_cyl = make_cylinder_brep(
        22.0,
        28.0,
        [0.0, 42.0 * ys, -110.0],
        [0.0, 0.0, 1.0],
        "Lower_BallJoint_Boss",
    );
    kn = k_bool(kn, lbj_cyl, ConstructiveOpKind::BooleanUnion, tag)?;

    // 5. Rearward Ackermann Steering Arm [+108, +38*ys, -50]
    let str_arm = make_box_at(
        96.0,
        36.0,
        24.0,
        [24.0, if is_right { -52.0 } else { 16.0 }, -62.0],
        "Ackermann_Steer_Arm",
    );
    kn = k_bool(kn, str_arm, ConstructiveOpKind::BooleanUnion, tag)?;
    let str_eye = make_cylinder_brep(20.0, 26.0, [108.0, 38.0 * ys, -63.0], [0.0, 0.0, 1.0], "TieRod_Boss");
    kn = k_bool(kn, str_eye, ConstructiveOpKind::BooleanUnion, tag)?;

    // 6. Multi-Axis Bores: Center Wheel Bearing Bore, Strut Pinch Bore, Lower Ball Joint, Tie-Rod, Caliper M12 Holes
    let hub_bore = make_cylinder_brep(39.0, 60.0, [0.0, -30.0, 0.0], [0.0, 1.0, 0.0], "Hub_Bore");
    kn = k_bool(kn, hub_bore, ConstructiveOpKind::BooleanSubtract, tag)?;

    let strut_cut_base = Vector3::from(strut_origin) - u_strut * 14.0;
    let strut_bore = make_cylinder_brep(
        25.0,
        92.0,
        [strut_cut_base.x, strut_cut_base.y, strut_cut_base.z],
        [u_strut.x, u_strut.y, u_strut.z],
        "Strut_Pinch_Bore",
    );
    kn = k_bool(kn, strut_bore, ConstructiveOpKind::BooleanSubtract, tag)?;

    let lbj_bore = make_cylinder_brep(14.0, 40.0, [0.0, 42.0 * ys, -118.0], [0.0, 0.0, 1.0], "LBJ_Bore");
    kn = k_bool(kn, lbj_bore, ConstructiveOpKind::BooleanSubtract, tag)?;

    let tie_bore = make_cylinder_brep(11.0, 40.0, [108.0, 38.0 * ys, -70.0], [0.0, 0.0, 1.0], "Tie_Bore");
    kn = k_bool(kn, tie_bore, ConstructiveOpKind::BooleanSubtract, tag)?;

    for cx in [-38.0, 38.0] {
        let cal_hole = make_cylinder_brep(6.5, 42.0, [cx, -21.0, 138.0], [0.0, 1.0, 0.0], "Cal_M12");
        kn = k_bool(kn, cal_hole, ConstructiveOpKind::BooleanSubtract, tag)?;
    }

    Ok(kn)
}

/// Build an authentic forged 5-Link Rear Hub Carrier / Upright (`is_right = false` for LH `-Y`).
fn build_rear_upright(is_right: bool, tag: &str) -> Result<BRepSolid, String> {
    let ys = if is_right { -1.0 } else { 1.0 };

    // 1. Main carrier ring around Rear Half-Shaft Bearing Center [0, 0, 0] (Y: -22..+22)
    let mut kn = make_cylinder_brep(62.0, 44.0, [0.0, -22.0, 0.0], [0.0, 1.0, 0.0], tag);
    let spine = make_box_at(92.0, 38.0, 242.0, [-46.0, -19.0, -132.0], tag);
    kn = k_bool(kn, spine, ConstructiveOpKind::BooleanUnion, tag)?;

    // 2. Upper Camber Clevis Ear [0, 0, +105] + Upper Guide Ear [-62, 0, +88]
    let cam_ear = make_box_at(112.0, 34.0, 42.0, [-78.0, -17.0, 82.0], "Upper_Camber_Ear");
    kn = k_bool(kn, cam_ear, ConstructiveOpKind::BooleanUnion, tag)?;

    // 3. Rear Toe Control Ear [+108, 0, -48]
    let toe_ear = make_box_at(110.0, 34.0, 32.0, [36.0, -17.0, -64.0], "Rear_Toe_Ear");
    kn = k_bool(kn, toe_ear, ConstructiveOpKind::BooleanUnion, tag)?;

    // 4. Lower Spring Control Arm Fork & Forward Thrust Link Ear + Rear Shock Fork [-50 -> +85 behind axle]
    let lca_foot = make_box_at(210.0, 42.0, 38.0, [-90.0, -21.0, -132.0], "Rear_LCA_Foot");
    kn = k_bool(kn, lca_foot, ConstructiveOpKind::BooleanUnion, tag)?;
    let shock_arm = make_box_at(
        98.0,
        56.0,
        36.0,
        [26.0, if is_right { -66.0 } else { 10.0 }, -116.0],
        "Shock_Mount_Lug",
    );
    kn = k_bool(kn, shock_arm, ConstructiveOpKind::BooleanUnion, tag)?;

    // 5. Rear Brake Caliper Bracket
    let cal_web = make_box_at(104.0, 22.0, 62.0, [-52.0, -11.0, 96.0], "Rear_Caliper_Web");
    kn = k_bool(kn, cal_web, ConstructiveOpKind::BooleanUnion, tag)?;
    let cal_slot = make_box_at(44.0, 32.0, 48.0, [-22.0, -16.0, 114.0], "Rear_Cal_Slot");
    kn = k_bool(kn, cal_slot, ConstructiveOpKind::BooleanSubtract, tag)?;

    // 6. Multi-axis Bearing & Pivot Bores
    let cv_bore = make_cylinder_brep(46.0, 56.0, [0.0, -28.0, 0.0], [0.0, 1.0, 0.0], "CV_Bore");
    kn = k_bool(kn, cv_bore, ConstructiveOpKind::BooleanSubtract, tag)?;

    for (bx, bz, br) in [
        (-12.0, 106.0, 11.0),
        (-58.0, 94.0, 10.0),
        (128.0, -48.0, 10.0),
        (-2.0, -116.0, 13.0),
        (-74.0, -112.0, 11.0),
    ] {
        let p_bore = make_cylinder_brep(br, 54.0, [bx, -27.0, bz], [0.0, 1.0, 0.0], "Link_Bore");
        kn = k_bool(kn, p_bore, ConstructiveOpKind::BooleanSubtract, tag)?;
    }

    let shock_bore = make_cylinder_brep(11.0, 62.0, [70.0, 52.0 * ys, -98.0], [1.0, 0.0, 0.0], "Shock_Lug_Bore");
    kn = k_bool(kn, shock_bore, ConstructiveOpKind::BooleanSubtract, tag)?;

    Ok(kn)
}

/// Build the exact extruded rocker-sill B-Rep for the parametric spec.
///
/// The sill is an `extrude_polygon_exact` box (EXACT B-Rep) of length
/// `spec.sill_length_mm` and section `spec.sill_section_height_mm` x
/// `spec.sill_section_depth_mm`, perforated by `spec.sill_hole_count` cylindrical
/// lightening bores of radius `spec.sill_hole_radius_mm` (each one contributes a
/// `CYLINDRICAL_SURFACE` face in both the tessellated and exact B-Rep). The bores
/// are centred on the sill mid-height and break out of the section on both sides by
/// [`ChassisSpec::SILL_BORE_BREAKOUT_MM`], so the pattern never leaves a blind wall.
pub fn build_rocker_sill(spec: &ChassisSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let height = spec.sill_section_height_mm;
    let depth = spec.sill_section_depth_mm;
    let sill_rect = [
        [0.0, -height],
        [spec.sill_length_mm, -height],
        [spec.sill_length_mm, 0.0],
        [0.0, 0.0],
    ];
    let sill_exact = extrude_polygon_exact(
        &sill_rect,
        [1295.0, -0.5 * depth, ChassisSpec::SILL_BASE_Z_MM],
        [0.0, 1.0, 0.0],
        depth,
        0.0,
        "Rocker_Sill",
    )?;
    let mut sill = solid_from_exact_brep(&sill_exact);
    let bore_z = spec.sill_bore_z_mm();
    let bore_y0 = spec.sill_bore_cutter_y0_mm();
    let bore_len = spec.sill_bore_cutter_length_mm();
    for k in 0..spec.sill_hole_count {
        let hx = 1295.0 + spec.sill_bore_x_mm(k);
        let hole = make_cylinder_brep(
            spec.sill_hole_radius_mm,
            bore_len,
            [hx, bore_y0, bore_z],
            [0.0, 1.0, 0.0],
            "Sill_Hole",
        );
        sill = k_bool(
            sill,
            hole,
            ConstructiveOpKind::BooleanSubtract,
            &format!("Sill_Lighten_{}", k),
        )?;
    }
    Ok(sill)
}

/// Endpoints of the two rear CV half-shafts derived from the parametric spec:
/// `(in_l, out_l, in_r, out_r)` in world millimetres.
pub fn rear_half_shaft_endpoints(spec: &ChassisSpec) -> ([f64; 3], [f64; 3], [f64; 3], [f64; 3]) {
    let rear_axle_x = spec.rear_axle_x_mm();
    let rear_hub_y = spec.rear_hub_y_mm();
    let inboard_y = 162.0; // differential output flange |Y|
    let outboard_inset = 169.0; // hub |Y| minus the outboard CV bell radius
    (
        [rear_axle_x, -inboard_y, 345.0],
        [rear_axle_x, -(rear_hub_y - outboard_inset), 355.0],
        [rear_axle_x, inboard_y, 345.0],
        [rear_axle_x, rear_hub_y - outboard_inset, 355.0],
    )
}

/// Wheel-end occurrence placement table derived from the parametric spec.
///
/// Covers the four knuckle/upright castings, four hub bearings, four brake
/// rotors, four calipers and the two rear half-shafts. Every inboard offset is
/// preserved relative to the spec hub |Y| / axle station, so a wheelbase or
/// track change moves the corner group as a rigid unit.
pub fn chassis_wheel_end_placements(spec: &ChassisSpec) -> Vec<ChassisPlacement> {
    let front_axle_x = ChassisSpec::FRONT_AXLE_X_MM;
    let rear_axle_x = spec.rear_axle_x_mm();
    let front_hub_y = spec.front_hub_y_mm();
    let rear_hub_y = spec.rear_hub_y_mm();
    let flipped = [0.0, 0.0, 180.0];

    let mut out = Vec::with_capacity(18);
    let mut push = |name: &str, pn: &'static str, translation_mm: [f64; 3], rotation_deg: [f64; 3]| {
        out.push(ChassisPlacement {
            instance_name: name.to_string(),
            part_number: pn,
            translation_mm,
            rotation_deg,
        });
    };

    push(
        "Front_Knuckle_LH",
        "SUS-FKNL-08",
        [front_axle_x, -(front_hub_y - 130.0), 340.0],
        [0.0; 3],
    );
    push(
        "Front_Knuckle_RH",
        "SUS-FKNR-09",
        [front_axle_x, front_hub_y - 130.0, 340.0],
        [0.0; 3],
    );
    push(
        "Rear_Upright_LH",
        "SUS-RKNL-18",
        [rear_axle_x, -(rear_hub_y - 145.0), 355.0],
        [0.0; 3],
    );
    push(
        "Rear_Upright_RH",
        "SUS-RKNR-19",
        [rear_axle_x, rear_hub_y - 145.0, 355.0],
        [0.0; 3],
    );

    for (name, pn, hub_y, hub_x, hub_z, rot) in [
        (
            "Hub_Bearing_FL",
            "WHL-HUB-29",
            front_hub_y,
            front_axle_x,
            340.0,
            [0.0; 3],
        ),
        (
            "Hub_Bearing_FR",
            "WHL-HUB-29",
            front_hub_y,
            front_axle_x,
            340.0,
            flipped,
        ),
        ("Hub_Bearing_RL", "WHL-HUB-29", rear_hub_y, rear_axle_x, 355.0, [0.0; 3]),
        ("Hub_Bearing_RR", "WHL-HUB-29", rear_hub_y, rear_axle_x, 355.0, flipped),
    ] {
        let y = if rot == flipped { hub_y - 76.0 } else { -(hub_y - 76.0) };
        push(name, pn, [hub_x, y, hub_z], rot);
    }
    for (name, pn, hub_y, hub_x, hub_z, rot) in [
        (
            "Brake_Rotor_FL",
            "BRK-ROT-30",
            front_hub_y,
            front_axle_x,
            340.0,
            [0.0; 3],
        ),
        (
            "Brake_Rotor_FR",
            "BRK-ROT-30",
            front_hub_y,
            front_axle_x,
            340.0,
            flipped,
        ),
        ("Brake_Rotor_RL", "BRK-ROT-30", rear_hub_y, rear_axle_x, 355.0, [0.0; 3]),
        ("Brake_Rotor_RR", "BRK-ROT-30", rear_hub_y, rear_axle_x, 355.0, flipped),
    ] {
        let y = if rot == flipped { hub_y - 50.0 } else { -(hub_y - 50.0) };
        push(name, pn, [hub_x, y, hub_z], rot);
    }
    for (name, pn, hub_y, hub_x, hub_z, rot) in [
        (
            "Brake_Caliper_FL",
            "BRK-CAL-31",
            front_hub_y,
            front_axle_x,
            480.0,
            [0.0; 3],
        ),
        (
            "Brake_Caliper_FR",
            "BRK-CAL-31",
            front_hub_y,
            front_axle_x,
            480.0,
            flipped,
        ),
        (
            "Brake_Caliper_RL",
            "BRK-CAL-31",
            rear_hub_y,
            rear_axle_x,
            495.0,
            [0.0; 3],
        ),
        (
            "Brake_Caliper_RR",
            "BRK-CAL-31",
            rear_hub_y,
            rear_axle_x,
            495.0,
            flipped,
        ),
    ] {
        let y = if rot == flipped { hub_y - 50.0 } else { -(hub_y - 50.0) };
        push(name, pn, [hub_x, y, hub_z], rot);
    }

    let (in_l, out_l, _, _) = rear_half_shaft_endpoints(spec);
    let (axl_rot_l, _) = align_z_segment(in_l, out_l, [1.0, 0.0, 0.0]);
    let (_, _, in_r, out_r) = rear_half_shaft_endpoints(spec);
    let (axl_rot_r, _) = align_z_segment(in_r, out_r, [1.0, 0.0, 0.0]);
    push("Half_Shaft_CV_RL", "DRV-AXL-32", in_l, axl_rot_l);
    push("Half_Shaft_CV_RR", "DRV-AXL-32", in_r, axl_rot_r);

    out
}

// =========================================================================
// FRONT SUSPENSION JOUNCE CLEARANCE SWEEP
// =========================================================================

/// Static front wheel centre of the 992 front corner (LH side, -Y).
pub const FRONT_WHEEL_CENTER_LH_MM: [f64; 3] = [1020.0, -790.0, 340.0];
/// 992 front tyre outer radius (track tyre master, R340).
pub const FRONT_TYRE_RADIUS_MM: f64 = 340.0;
/// 992 front tyre half width (245 mm section width).
pub const FRONT_TYRE_HALF_WIDTH_MM: f64 = 122.5;
/// Jounce travel covered by the crank-slider (crank 45 mm x 2 = 90 mm).
pub const FRONT_JOUNCE_STROKE_MM: f64 = 90.0;
/// Maximum distance an extra obstacle may sit from the swept envelope and still
/// count as a meaningful jounce clearance participant.
pub const JOUNCE_OBSTACLE_PROXIMITY_LIMIT_MM: f64 = 100.0;

/// Lower eye of the LH front MacPherson strut (damper body origin, matches the
/// `SUS-FDMP-12` placement in the chassis assembly).
pub const FRONT_STRUT_BOT_L_MM: [f64; 3] = [1022.0, -605.0, 402.0];
/// Upper strut mount of the LH front MacPherson strut.
pub const FRONT_STRUT_TOP_L_MM: [f64; 3] = [1045.0, -490.0, 715.0];
/// Local bounding box of the `SUS-FDMP-12` damper master solid (R48.5 lower perch
/// collar, 198 mm tube length along the local +Z strut axis).
pub const FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM: [f64; 3] = [-48.5, -48.5, 0.0];
pub const FRONT_DAMPER_BODY_LOCAL_BBOX_MAX_MM: [f64; 3] = [48.5, 48.5, 198.0];

/// Aft section of the front wheel-house / inner-fender liner: a body-in-white
/// panel that wraps behind the front wheel opening. Derived from the 992
/// packaging geometry: it lies inside the jounced tyre's Z band and is 30 mm aft
/// of the tyre's rearmost extent, i.e. it is the closest body panel to the
/// fully-jounced wheel envelope.
pub const FRONT_WHEEL_HOUSE_LINER_MIN_MM: [f64; 3] = [1390.0, -930.0, 640.0];
pub const FRONT_WHEEL_HOUSE_LINER_MAX_MM: [f64; 3] = [1560.0, -650.0, 760.0];

/// A grounded axis-aligned obstacle box for the front jounce clearance sweep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JounceObstacle {
    pub name: String,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
}

/// World-space AABB of a master solid placed at `pose`, using the same
/// corner-transform convention as the assembly clash detector.
pub fn world_aabb_obstacle(name: &str, solid: &BRepSolid, pose: &Isometry3<f64>) -> JounceObstacle {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for x in [solid.bbox_min[0], solid.bbox_max[0]] {
        for y in [solid.bbox_min[1], solid.bbox_max[1]] {
            for z in [solid.bbox_min[2], solid.bbox_max[2]] {
                let wp = pose.transform_point(&Point3::new(x, y, z));
                for k in 0..3 {
                    lo[k] = lo[k].min(wp[k]);
                    hi[k] = hi[k].max(wp[k]);
                }
            }
        }
    }
    JounceObstacle {
        name: name.to_string(),
        bbox_min: lo,
        bbox_max: hi,
    }
}

/// Wheel-house / inner-fender liner aft section obstacle.
pub fn front_wheel_house_liner_obstacle() -> JounceObstacle {
    JounceObstacle {
        name: "Front_Wheel_House_Liner_LH".into(),
        bbox_min: FRONT_WHEEL_HOUSE_LINER_MIN_MM,
        bbox_max: FRONT_WHEEL_HOUSE_LINER_MAX_MM,
    }
}

/// Placement pose of the LH front damper body (lower eye + strut axis).
pub fn front_strut_lower_pose() -> Isometry3<f64> {
    let (rot_deg, _len) = align_z_segment(FRONT_STRUT_BOT_L_MM, FRONT_STRUT_TOP_L_MM, [1.0, 0.0, 0.0]);
    Isometry3::from_parts(
        Translation3::from(FRONT_STRUT_BOT_L_MM),
        UnitQuaternion::from_euler_angles(
            rot_deg[0].to_radians(),
            rot_deg[1].to_radians(),
            rot_deg[2].to_radians(),
        ),
    )
}

/// World AABB of the LH front damper body (real coilover tube + lower spring
/// perch collar) at its actual strut placement, as a jounce clearance obstacle.
pub fn front_damper_body_lh_obstacle() -> JounceObstacle {
    let size = [
        FRONT_DAMPER_BODY_LOCAL_BBOX_MAX_MM[0] - FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM[0],
        FRONT_DAMPER_BODY_LOCAL_BBOX_MAX_MM[1] - FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM[1],
        FRONT_DAMPER_BODY_LOCAL_BBOX_MAX_MM[2] - FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM[2],
    ];
    let envelope = translate_brep_solid(
        &make_box_brep(size[0], size[1], size[2], "FDmp_JounceEnvelope"),
        FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM,
        "FDmp_JounceEnvelope_Pos",
    );
    world_aabb_obstacle("Front_Damper_Body_LH", &envelope, &front_strut_lower_pose())
}

fn aabb_separation_mm(a_min: [f64; 3], a_max: [f64; 3], b_min: [f64; 3], b_max: [f64; 3]) -> f64 {
    let mut sum = 0.0;
    for k in 0..3 {
        let gap = (b_min[k] - a_max[k]).max(a_min[k] - b_max[k]).max(0.0);
        sum += gap * gap;
    }
    sum.sqrt()
}

/// Build the front-corner jounce mechanism used for suspension clearance checks.
///
/// The slider is the front tyre + upright envelope (R340 x 245 wide) centred on
/// the static wheel centre; the crank-slider drives it 90 mm upward (`-Z`
/// prismatic axis) through the full jounce travel. Grounded obstacles: the front
/// subframe (historical reference, 227.5 mm clear of the wheel envelope in Y),
/// the wheel-house liner aft section, plus any extra obstacles supplied by the
/// caller (the chassis build passes the actual front damper body envelope).
pub fn build_front_jounce_mechanism() -> (MechanismAssembly, usize) {
    build_front_jounce_mechanism_with_obstacles(&[])
}

/// [`build_front_jounce_mechanism`] with extra grounded obstacles.
pub fn build_front_jounce_mechanism_with_obstacles(extra_obstacles: &[JounceObstacle]) -> (MechanismAssembly, usize) {
    let mut mech = MechanismAssembly {
        crank_len_mm: 45.0,
        rod_len_mm: 150.0,
        ..Default::default()
    };
    let ground = mech.add_body(RigidBodyPart {
        id: 0,
        name: "Subframe_Ground".into(),
        is_ground: true,
        bbox_local_min: [830.0, -440.0, 150.0],
        bbox_local_max: [1210.0, 440.0, 212.0],
        world_origin: [0.0; 3],
    });
    let lca = mech.add_body(RigidBodyPart {
        id: 1,
        name: "Front_LCA_Arc".into(),
        is_ground: false,
        bbox_local_min: [-20.0, -160.0, -12.0],
        bbox_local_max: [20.0, 0.0, 12.0],
        world_origin: [1020.0, -472.0, 182.0],
    });
    let knuckle = mech.add_body(RigidBodyPart {
        id: 2,
        name: "Front_Knuckle_Carrier".into(),
        is_ground: false,
        bbox_local_min: [-45.0, -25.0, -60.0],
        bbox_local_max: [45.0, 25.0, 60.0],
        world_origin: [1020.0, -660.0, 340.0],
    });
    let wheel = mech.add_body(RigidBodyPart {
        id: 3,
        name: "Jounce_Wheel_Envelope".into(),
        is_ground: false,
        bbox_local_min: [-FRONT_TYRE_RADIUS_MM, -FRONT_TYRE_HALF_WIDTH_MM, -FRONT_TYRE_RADIUS_MM],
        bbox_local_max: [FRONT_TYRE_RADIUS_MM, FRONT_TYRE_HALF_WIDTH_MM, FRONT_TYRE_RADIUS_MM],
        world_origin: FRONT_WHEEL_CENTER_LH_MM,
    });
    // Realistic body-side obstacles occupying the jounced wheel's Z band.
    for obstacle in std::iter::once(front_wheel_house_liner_obstacle()).chain(extra_obstacles.iter().cloned()) {
        mech.add_body(RigidBodyPart {
            id: 0,
            name: obstacle.name,
            is_ground: true,
            bbox_local_min: obstacle.bbox_min,
            bbox_local_max: obstacle.bbox_max,
            world_origin: [0.0; 3],
        });
    }
    mech.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: ground,
        body_b: lca,
        anchor_local: [0.0; 3],
        axis: [1.0, 0.0, 0.0],
    });
    mech.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: lca,
        body_b: knuckle,
        anchor_local: [0.0; 3],
        axis: [1.0, 0.0, 0.0],
    });
    mech.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Prismatic,
        body_a: ground,
        body_b: wheel,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, -1.0],
    });
    (mech, wheel)
}

/// Run the front jounce sweep and evaluate the real wheel-envelope vs.
/// wheel-house liner clearance, asserting that the sweep actually traverses the
/// obstacle's coordinate range (otherwise the clearance number would be vacuous).
pub fn run_front_jounce_clearance_sweep() -> Result<JounceClearanceSweep, String> {
    run_front_jounce_clearance_sweep_with_obstacles(&[])
}

/// [`run_front_jounce_clearance_sweep`] with extra real suspension obstacles
/// (the chassis build passes the actual front damper body envelope).
pub fn run_front_jounce_clearance_sweep_with_obstacles(
    extra_obstacles: &[JounceObstacle],
) -> Result<JounceClearanceSweep, String> {
    let (mech, wheel) = build_front_jounce_mechanism_with_obstacles(extra_obstacles);
    let steps = 180usize;
    let sim = mech.step_crank_slider_and_detect_clash(steps, wheel);

    // Reconstruct the swept slider envelope from the solved crank-slider positions.
    let slider = &mech.bodies[wheel];
    let home = mech.crank_len_mm + mech.rod_len_mm;
    let slide_axis = mech
        .joints
        .iter()
        .filter(|j| j.kind == JointKind::Prismatic)
        .find(|j| j.body_a == wheel || j.body_b == wheel)
        .map(|j| {
            let axis = Vector3::from(j.axis);
            axis.try_normalize(1e-12).unwrap_or_else(Vector3::z)
        })
        .ok_or("front jounce mechanism is missing the wheel prismatic joint")?;
    let slider_origin = Vector3::from(slider.world_origin);
    let mut swept_min = [f64::INFINITY; 3];
    let mut swept_max = [f64::NEG_INFINITY; 3];
    for (_, x_s) in &sim.slider_positions_mm {
        let center = slider_origin + slide_axis * (x_s - home);
        for k in 0..3 {
            swept_min[k] = swept_min[k].min(center[k] + slider.bbox_local_min[k]);
            swept_max[k] = swept_max[k].max(center[k] + slider.bbox_local_max[k]);
        }
    }

    // Every extra obstacle must genuinely participate in the jounce envelope:
    // it has to share the swept travel Z band and sit close to the wheel envelope.
    for obstacle in extra_obstacles {
        let z_overlap = obstacle.bbox_min[2] <= swept_max[2] && obstacle.bbox_max[2] >= swept_min[2];
        let separation = aabb_separation_mm(swept_min, swept_max, obstacle.bbox_min, obstacle.bbox_max);
        if !z_overlap || separation > JOUNCE_OBSTACLE_PROXIMITY_LIMIT_MM {
            return Err(format!(
                "jounce obstacle '{}' is not in the swept wheel path (z_overlap={}, separation={:.2} mm > {:.0} mm limit)",
                obstacle.name, z_overlap, separation, JOUNCE_OBSTACLE_PROXIMITY_LIMIT_MM
            ));
        }
    }

    let liner = front_wheel_house_liner_obstacle();
    let obstacle_z = [liner.bbox_min[2], liner.bbox_max[2]];
    let traverses_obstacle_z = swept_min[2] <= obstacle_z[0] && swept_max[2] >= obstacle_z[1];
    let liner_clash = sim.clashes.iter().filter(|c| c.body_b_name == liner.name).count();
    if (sim.slider_stroke_mm - FRONT_JOUNCE_STROKE_MM).abs() > 1e-6 {
        return Err(format!(
            "front jounce stroke {:.3} mm does not match the {:.1} mm crank-slider travel",
            sim.slider_stroke_mm, FRONT_JOUNCE_STROKE_MM
        ));
    }
    let obstacles: Vec<String> = mech
        .bodies
        .iter()
        .filter(|b| {
            b.is_ground
                && b.bbox_local_max
                    .iter()
                    .zip(b.bbox_local_min.iter())
                    .any(|(hi, lo)| hi - lo > 1e-9)
        })
        .map(|b| b.name.clone())
        .collect();
    let sweep = JounceClearanceSweep {
        dof_planar: sim.dof_planar,
        dof_spatial: sim.dof_spatial,
        stroke_mm: sim.slider_stroke_mm,
        clashes: sim.clashes.len(),
        min_clearance_mm: sim.min_clearance_mm,
        swept_z_mm: [swept_min[2], swept_max[2]],
        obstacle_z_mm: obstacle_z,
        traverses_obstacle_z,
        obstacle_name: liner.name.clone(),
        obstacles,
    };
    if !sweep.traverses_obstacle_z {
        return Err(format!(
            "jounce sweep z-range [{:.1}, {:.1}] does not traverse the {} z-range [{:.1}, {:.1}]: clearance result would be vacuous",
            swept_min[2], swept_max[2], liner.name, obstacle_z[0], obstacle_z[1]
        ));
    }
    if sweep.clashes > 0 {
        return Err(format!(
            "front jounce sweep reports {} real clash(es) with a body obstacle (liner clashes={}): {:?}",
            sweep.clashes, liner_clash, sim.clashes
        ));
    }
    if !(sweep.min_clearance_mm.is_finite() && sweep.min_clearance_mm > 0.0) {
        return Err(format!(
            "front jounce clearance must be a positive, finite number, got {}",
            sweep.min_clearance_mm
        ));
    }
    Ok(sweep)
}

/// Build the exact-octagon front crash box rail (`CHS-CRH-03`) for the parametric spec.
///
/// `spec.crash_rail_across_flats_mm` sizes the octagonal crash-box extrusion and, with
/// it, the square end flange and the four M12 flange-bolt centres.
pub fn build_front_crash_box_rail(spec: &ChassisSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let crash_half = spec.crash_rail_half_flats_mm();
    let crash_inset = spec.crash_rail_inset_mm();
    let crash_oct = [
        [-crash_half, -crash_inset],
        [-crash_inset, -crash_half],
        [crash_inset, -crash_half],
        [crash_half, -crash_inset],
        [crash_half, crash_inset],
        [crash_inset, crash_half],
        [-crash_inset, crash_half],
        [-crash_half, crash_inset],
    ];
    let rail_exact = extrude_polygon_exact(
        &crash_oct,
        [445.0, 0.0, 384.0],
        [1.0, 0.0, 0.0],
        842.0,
        0.0,
        "Crash_Rail_Octagon",
    )?;
    let mut crash_rail = solid_from_exact_brep(&rail_exact);
    let flange_half = spec.crash_rail_flange_half_mm();
    let end_flange = make_plate_with_bores(
        20.0,
        2.0 * flange_half,
        2.0 * flange_half,
        [430.0, -flange_half, 384.0 - flange_half],
        &[],
        "Crash_Flange",
    )?;
    crash_rail = k_bool(
        crash_rail,
        end_flange,
        ConstructiveOpKind::BooleanUnion,
        "Crash_Rail_Flange",
    )?;
    let bolt_offset = spec.crash_rail_bolt_offset_mm();
    for (dy, dz) in [
        (-bolt_offset, -bolt_offset),
        (-bolt_offset, bolt_offset),
        (bolt_offset, -bolt_offset),
        (bolt_offset, bolt_offset),
    ] {
        let fb = make_cylinder_brep(7.0, 32.0, [424.0, dy, 384.0 + dz], [1.0, 0.0, 0.0], "Flange_Bolt");
        crash_rail = k_bool(crash_rail, fb, ConstructiveOpKind::BooleanSubtract, "Crash_Flange_Bolt")?;
    }
    Ok(crash_rail)
}

/// Build the front strut tower brace (`CHS-FTB-05`) for the parametric spec.
///
/// `spec.tower_ring_radius_mm`, `tower_center_bore_radius_mm`,
/// `tower_stud_circle_radius_mm`, `tower_stud_radius_mm` and `tower_stud_count` size
/// the camber-plate ring, the damper centre bore and the stud pattern on both towers.
pub fn build_front_strut_tower_brace(spec: &ChassisSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let mut f_brace = make_box_at(
        38.0,
        2.0 * ChassisSpec::TOWER_BAR_HALF_SPAN_MM,
        14.0,
        [1026.0, -ChassisSpec::TOWER_BAR_HALF_SPAN_MM, 682.0],
        "FBrace_CrossBar",
    );
    for sy in [
        -ChassisSpec::TOWER_BAR_RING_CENTRE_MM,
        ChassisSpec::TOWER_BAR_RING_CENTRE_MM,
    ] {
        let ring = make_cylinder_brep(
            spec.tower_ring_radius_mm,
            14.0,
            [1045.0, sy, 682.0],
            [0.0, 0.0, 1.0],
            "Tower_Ring",
        );
        f_brace = k_bool(f_brace, ring, ConstructiveOpKind::BooleanUnion, "Tower_Ring")?;
        let center_bore = make_cylinder_brep(
            spec.tower_center_bore_radius_mm,
            26.0,
            [1045.0, sy, 676.0],
            [0.0, 0.0, 1.0],
            "Tower_Center",
        );
        f_brace = k_bool(
            f_brace,
            center_bore,
            ConstructiveOpKind::BooleanSubtract,
            "Tower_Center",
        )?;
        for k in 0..spec.tower_stud_count {
            let ang = std::f64::consts::TAU * (k as f64 / spec.tower_stud_count as f64) + 0.35;
            let sb = make_cylinder_brep(
                spec.tower_stud_radius_mm,
                26.0,
                [
                    1045.0 + spec.tower_stud_circle_radius_mm * ang.cos(),
                    sy + spec.tower_stud_circle_radius_mm * ang.sin(),
                    676.0,
                ],
                [0.0, 0.0, 1.0],
                "Tower_StudHole",
            );
            f_brace = k_bool(f_brace, sb, ConstructiveOpKind::BooleanSubtract, "Tower_Stud")?;
        }
    }
    Ok(f_brace)
}

/// Build the complete 31-part (~73-instance) Porsche 911 (992) Compatible Chassis & Suspension assembly.
pub fn build_and_export_chassis(out_dir: &Path) -> Result<ChassisBuildReport, String> {
    build_and_export_chassis_with_spec(out_dir, &ChassisSpec::default())
}

/// Build & export the 992 chassis & suspension driven by an explicit [`ChassisSpec`].
pub fn build_and_export_chassis_with_spec(out_dir: &Path, spec: &ChassisSpec) -> Result<ChassisBuildReport, String> {
    spec.validate()?;
    let parts_dir = out_dir.join("parts");
    fs::create_dir_all(&parts_dir).map_err(|e| format!("mkdir chassis parts: {}", e))?;

    let mut masters: Vec<BuiltChassisPart> = Vec::new();
    let mut notes: Vec<ChassisBoundaryNote> = Vec::new();

    // =========================================================================
    // GROUP A: MONOCOQUE FLOORPAN, ROCKER SILLS, CRASH BOXES, SUBFRAMES & TOWERS
    // =========================================================================

    // 01. Main Monocoque Floorpan + Central Tunnel + Crossmembers + Bulkheads
    let t0 = Instant::now();
    let mut floor = make_box_at(1810.0, 1056.0, 28.0, [1295.0, -528.0, 125.0], "Main_Floor");
    let tunnel = make_box_at(1750.0, 184.0, 122.0, [1325.0, -92.0, 152.0], "Central_Tunnel");
    floor = k_bool(floor, tunnel, ConstructiveOpKind::BooleanUnion, "Floor_Tunnel")?;
    for xm in [1620.0, 2080.0] {
        let seat_xmem = make_box_at(64.0, 1040.0, 34.0, [xm, -520.0, 152.0], "Seat_Crossmember");
        floor = k_bool(floor, seat_xmem, ConstructiveOpKind::BooleanUnion, "Seat_Crossmember")?;
    }
    let f_bulk = make_box_at(55.0, 920.0, 315.0, [1295.0, -460.0, 152.0], "Front_Bulkhead");
    floor = k_bool(floor, f_bulk, ConstructiveOpKind::BooleanUnion, "Front_Bulkhead")?;
    let r_bulk = make_box_at(55.0, 920.0, 310.0, [3050.0, -460.0, 152.0], "Rear_Bulkhead");
    floor = k_bool(floor, r_bulk, ConstructiveOpKind::BooleanUnion, "Rear_Bulkhead")?;
    // Steering column pass-through clearance bore in front bulkhead around [1320, -240, 560 -> wait bulkhead tops at 467, let's cut at Z=425 matching column!]:
    let col_pass = make_cylinder_brep(34.0, 90.0, [1280.0, -240.0, 425.0], [1.0, 0.0, 0.0], "Column_Pass");
    floor = k_bool(floor, col_pass, ConstructiveOpKind::BooleanSubtract, "Column_Pass")?;
    floor.name = "01_Main_Floorpan_Tunnel".into();
    masters.push(BuiltChassisPart {
        part_number: "CHS-FLR-01".into(),
        subsystem: "Body-in-White".into(),
        file_name: "01_Main_Floorpan_Tunnel.stp".into(),
        solid: floor,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 02. Extruded Aluminum Side Rocker Sill Beam (Exact B-Rep Box + N Clean Lightening Bores)
    // Note: extrude_polygon_exact with plane_normal=[0,1,0] uses local y = z x x = (0,0,-1),
    // so local y_2d in [-118, 0] maps to Z in [125, 243], aligned with the bores at Z=184.
    let t0 = Instant::now();
    let mut sill = build_rocker_sill(spec)?;
    let sill_z_min = ChassisSpec::SILL_BASE_Z_MM;
    let sill_z_max = ChassisSpec::SILL_BASE_Z_MM + spec.sill_section_height_mm;
    if (sill.bbox_min[2] - sill_z_min).abs() > 0.5 || (sill.bbox_max[2] - sill_z_max).abs() > 0.5 {
        return Err(format!(
            "CHS-SIL-02 bbox Z=[{:.1}, {:.1}] outside expected [{:.1}, {:.1}]",
            sill.bbox_min[2], sill.bbox_max[2], sill_z_min, sill_z_max
        ));
    }
    let sill_cyl_faces = sill
        .faces
        .iter()
        .filter(|f| matches!(f.surface, aether_kernel::brep::AnalyticalSurface::Cylinder { .. }))
        .count();
    let sill_exact_cyl_faces = sill
        .exact_brep
        .as_ref()
        .map(|eb| {
            eb.faces
                .values()
                .filter(|f| matches!(f.surface, aether_kernel::exact_brep::ExactSurface3D::Cylindrical { .. }))
                .count()
        })
        .unwrap_or(0);
    if sill_cyl_faces < spec.sill_hole_count || sill_exact_cyl_faces < spec.sill_hole_count {
        return Err(format!(
            "CHS-SIL-02 expected >= {} cylindrical lightening bores (mesh={}, exact={})",
            spec.sill_hole_count, sill_cyl_faces, sill_exact_cyl_faces
        ));
    }
    sill.name = "02_Side_Rocker_Sill_Beam".into();
    masters.push(BuiltChassisPart {
        part_number: "CHS-SIL-02".into(),
        subsystem: "Body-in-White".into(),
        file_name: "02_Side_Rocker_Sill_Beam.stp".into(),
        solid: sill,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 03. Front Crash Box Longitudinal Rail (Raised Z=342..426 cleanly above Tie-Rods, Sway Bar & Bolts)
    let t0 = Instant::now();
    let mut crash_rail = build_front_crash_box_rail(spec)?;
    crash_rail.name = "03_Front_Crash_Box_Rail".into();
    masters.push(BuiltChassisPart {
        part_number: "CHS-CRH-03".into(),
        subsystem: "Body-in-White".into(),
        file_name: "03_Front_Crash_Box_Rail.stp".into(),
        solid: crash_rail,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 04. Front Aluminum H-Subframe (Steering Rack Mounts + LCA & Tension Clevis Ears)
    let t0 = Instant::now();
    let mut f_sub = make_box_at(78.0, 880.0, 56.0, [830.0, -440.0, 150.0], "FSub_FrontBeam");
    let f_rear = make_box_at(78.0, 880.0, 56.0, [1130.0, -440.0, 150.0], "FSub_RearBeam");
    f_sub = k_bool(f_sub, f_rear, ConstructiveOpKind::BooleanUnion, "FSub_RearBeam")?;
    for sy in [-440.0, 330.0] {
        let side = make_box_at(378.0, 110.0, 62.0, [830.0, sy, 150.0], "FSub_SideRail");
        f_sub = k_bool(f_sub, side, ConstructiveOpKind::BooleanUnion, "FSub_SideRail")?;
    }
    // Outboard LCA & Tension Strut mounting clevis ears at |Y| = 440..452 (flush with side rail |Y|=440..452)
    for ey in [-452.0, 440.0] {
        for ex in [840.0, 998.0] {
            let ear = make_box_at(44.0, 12.0, 44.0, [ex, ey, 160.0], "FSub_ClevisEar");
            f_sub = k_bool(f_sub, ear, ConstructiveOpKind::BooleanUnion, "FSub_ClevisEar")?;
            let pin = make_cylinder_brep(11.0, 56.0, [ex - 6.0, ey + 6.0, 182.0], [1.0, 0.0, 0.0], "FSub_Pin");
            f_sub = k_bool(f_sub, pin, ConstructiveOpKind::BooleanSubtract, "FSub_Pin")?;
        }
    }
    // 4 Corner M12 Subframe Mounting Bushing Bores (X=865 -> clear behind Sway Bar X=832!)
    for mx in [865.0, 1170.0] {
        for my in [-385.0, 385.0] {
            let mb = make_cylinder_brep(12.0, 80.0, [mx, my, 140.0], [0.0, 0.0, 1.0], "FSub_Mount");
            f_sub = k_bool(f_sub, mb, ConstructiveOpKind::BooleanSubtract, "FSub_Mount")?;
        }
    }
    f_sub.name = "04_Front_Aluminum_Subframe".into();
    masters.push(BuiltChassisPart {
        part_number: "CHS-FSB-04".into(),
        subsystem: "Subframes & Towers".into(),
        file_name: "04_Front_Aluminum_Subframe.stp".into(),
        solid: f_sub,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 05. Front Strut Tower Brace (Z=682..696 clears tilted Camber Plate & stays >= 35mm safely under closed Porsche 992 Hood!)
    let t0 = Instant::now();
    let mut f_brace = build_front_strut_tower_brace(spec)?;
    f_brace.name = "05_Front_Strut_Tower_Brace".into();
    masters.push(BuiltChassisPart {
        part_number: "CHS-FTB-05".into(),
        subsystem: "Subframes & Towers".into(),
        file_name: "05_Front_Strut_Tower_Brace.stp".into(),
        solid: f_brace,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 06. Rear Aluminum 5-Link Subframe Cradle (Diff Carrier + Half-Shaft Arch Windows + Multi-Link Bosses)
    let t0 = Instant::now();
    let mut r_sub = make_box_at(82.0, 880.0, 62.0, [3150.0, -440.0, 165.0], "RSub_Front");
    let r_rear = make_box_at(82.0, 880.0, 62.0, [3708.0, -440.0, 165.0], "RSub_Rear");
    r_sub = k_bool(r_sub, r_rear, ConstructiveOpKind::BooleanUnion, "RSub_Rear")?;
    for sy in [-452.0, 344.0] {
        let tower_rail = make_box_at(640.0, 108.0, 295.0, [3150.0, sy, 165.0], "RSub_TowerSide");
        r_sub = k_bool(r_sub, tower_rail, ConstructiveOpKind::BooleanUnion, "RSub_TowerSide")?;
    }
    // Cut Half-Shaft CV Axle Pass-Through Arch Windows (R=58mm) ONLY through Left & Right side towers (preserving Diff Cradle!)
    for (y0, len_y) in [(-480.0, 160.0), (320.0, 160.0)] {
        let axle_win = make_cylinder_brep(58.0, len_y, [3470.0, y0, 350.0], [0.0, 1.0, 0.0], "Axle_Pass_Win");
        r_sub = k_bool(r_sub, axle_win, ConstructiveOpKind::BooleanSubtract, "Axle_Pass_Win")?;
    }
    // Central Rear Differential Case Carrier Saddle [3390..3550, -152..+152, 210..328]
    let diff_cradle = make_box_at(160.0, 304.0, 118.0, [3390.0, -152.0, 210.0], "Diff_Cradle");
    r_sub = k_bool(r_sub, diff_cradle, ConstructiveOpKind::BooleanUnion, "Diff_Cradle")?;
    let diff_bridge_f = make_box_at(240.0, 96.0, 42.0, [3225.0, -48.0, 175.0], "Diff_Bridge_F");
    r_sub = k_bool(r_sub, diff_bridge_f, ConstructiveOpKind::BooleanUnion, "Diff_Bridge_F")?;
    let diff_bridge_r = make_box_at(220.0, 96.0, 42.0, [3545.0, -48.0, 175.0], "Diff_Bridge_R");
    r_sub = k_bool(r_sub, diff_bridge_r, ConstructiveOpKind::BooleanUnion, "Diff_Bridge_R")?;
    // Open protruding Clevis Ears on Left & Right side walls (|Y|=448..466) with open through-pin bores along X
    for (hx, hz, hr) in [
        (3470.0, 222.0, 13.0),
        (3455.0, 442.0, 11.0),
        (3645.0, 265.0, 10.5),
        (3280.0, 405.0, 10.5),
        (3260.0, 240.0, 11.0),
    ] {
        for ey in [-464.0, 448.0] {
            let ear = make_box_at(38.0, 16.0, 36.0, [hx - 19.0, ey, hz - 18.0], "RSub_ClevisEar");
            r_sub = k_bool(r_sub, ear, ConstructiveOpKind::BooleanUnion, "RSub_ClevisEar")?;
            let pin = make_cylinder_brep(hr, 52.0, [hx - 26.0, ey + 8.0, hz], [1.0, 0.0, 0.0], "RSub_Pin");
            r_sub = k_bool(r_sub, pin, ConstructiveOpKind::BooleanSubtract, "RSub_Pin")?;
        }
    }
    r_sub.name = "06_Rear_MultiLink_Subframe".into();
    masters.push(BuiltChassisPart {
        part_number: "CHS-RSB-06".into(),
        subsystem: "Subframes & Towers".into(),
        file_name: "06_Rear_MultiLink_Subframe.stp".into(),
        solid: r_sub,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 07. Rear Shock Tower Cross Bridge (Aligned at X=3545 above Rear Coilover TopMount)
    let t0 = Instant::now();
    let r_bridge_exact = extrude_polygon_exact(
        &[[-32.0, -490.0], [32.0, -490.0], [32.0, 490.0], [-32.0, 490.0]],
        [3545.0, 0.0, 654.0],
        [0.0, 0.0, 1.0],
        24.0,
        0.0,
        "RBridge_Beam",
    )?;
    let mut r_bridge = solid_from_exact_brep(&r_bridge_exact);
    for sy in [-465.0, 465.0] {
        let hole = make_cylinder_brep(18.0, 36.0, [3545.0, sy, 648.0], [0.0, 0.0, 1.0], "Rear_ShockHole");
        r_bridge = k_bool(r_bridge, hole, ConstructiveOpKind::BooleanSubtract, "Rear_ShockHole")?;
    }
    r_bridge.name = "07_Rear_Cross_Strut_Bridge".into();
    masters.push(BuiltChassisPart {
        part_number: "CHS-RTB-07".into(),
        subsystem: "Subframes & Towers".into(),
        file_name: "07_Rear_Cross_Strut_Bridge.stp".into(),
        solid: r_bridge,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // GROUP B: FRONT MACPHERSON STRUT SUSPENSION & STEERING KNUCKLES
    // =========================================================================

    // 08 & 09. Forged LH & RH Front Steering Knuckles
    let t0 = Instant::now();
    let mut kn_f_l = build_front_steering_knuckle(false, "08_Front_Knuckle_LH")?;
    kn_f_l.name = "08_Front_Knuckle_LH".into();
    let mut kn_f_r = build_front_steering_knuckle(true, "09_Front_Knuckle_RH")?;
    kn_f_r.name = "09_Front_Knuckle_RH".into();
    let dt_fkn = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltChassisPart {
        part_number: "SUS-FKNL-08".into(),
        subsystem: "Front MacPherson".into(),
        file_name: "08_Front_Knuckle_LH.stp".into(),
        solid: kn_f_l,
        build_ms: dt_fkn * 0.5,
    });
    masters.push(BuiltChassisPart {
        part_number: "SUS-FKNR-09".into(),
        subsystem: "Front MacPherson".into(),
        file_name: "09_Front_Knuckle_RH.stp".into(),
        solid: kn_f_r,
        build_ms: dt_fkn * 0.5,
    });

    // Front Strut Kinematics coordinates (Left side -Y; Right side +Y symmetric):
    let f_strut_bot_l = [1022.0, -605.0, 402.0];
    let f_strut_top_l = [1045.0, -490.0, 715.0];
    let f_strut_bot_r = [1022.0, 605.0, 402.0];
    let f_strut_top_r = [1045.0, 490.0, 715.0];
    let (f_rot_l, f_strut_len) = align_z_segment(f_strut_bot_l, f_strut_top_l, [1.0, 0.0, 0.0]);
    let (f_rot_r, _) = align_z_segment(f_strut_bot_r, f_strut_top_r, [1.0, 0.0, 0.0]);

    // Front LCA: clear gap outboard of Subframe Clevis (|Y|=452) and below/inboard of Knuckle LBJ (|Y|=618, Z=230)
    let f_lca_in_l = [1020.0, -478.0, 182.0];
    let f_lca_out_l = [1020.0, -574.0, 212.0];
    let f_lca_in_r = [1020.0, 478.0, 182.0];
    let f_lca_out_r = [1020.0, 574.0, 212.0];
    let (f_lca_rot_l, f_lca_len) = align_z_segment(f_lca_in_l, f_lca_out_l, [1.0, 0.0, 0.0]);
    let (f_lca_rot_r, _) = align_z_segment(f_lca_in_r, f_lca_out_r, [1.0, 0.0, 0.0]);

    // 10. Front Lower Control Arm (Forged I-Beam Aluminum)
    let t0 = Instant::now();
    let mut f_lca = build_forged_link_z(
        f_lca_len,
        21.0,
        11.0,
        34.0,
        36.0,
        24.0,
        true,
        [1.0, 0.0, 0.0],
        "10_Front_Lower_Control_Arm",
    )?;
    f_lca.name = "10_Front_Lower_Control_Arm".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-FLCA-10".into(),
        subsystem: "Front MacPherson".into(),
        file_name: "10_Front_Lower_Control_Arm.stp".into(),
        solid: f_lca,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 11. Front Tension / Thrust Strut Arm: clear of Subframe |Y|=452 & LCA X=1020 & Knuckle!
    let f_ten_in_l = [862.0, -478.0, 182.0];
    let f_ten_out_l = [974.0, -572.0, 216.0];
    let f_ten_in_r = [862.0, 478.0, 182.0];
    let f_ten_out_r = [974.0, 572.0, 216.0];
    let (f_ten_rot_l, f_ten_len) = align_z_segment(f_ten_in_l, f_ten_out_l, [0.0, 1.0, 0.0]);
    let (f_ten_rot_r, _) = align_z_segment(f_ten_in_r, f_ten_out_r, [0.0, 1.0, 0.0]);
    let t0 = Instant::now();
    let mut f_ten = build_forged_link_z(
        f_ten_len,
        18.0,
        10.0,
        26.0,
        26.0,
        20.0,
        true,
        [1.0, 0.0, 0.0],
        "11_Front_Tension_Strut_Arm",
    )?;
    f_ten.name = "11_Front_Tension_Strut_Arm".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-FTEN-11".into(),
        subsystem: "Front MacPherson".into(),
        file_name: "11_Front_Tension_Strut_Arm.stp".into(),
        solid: f_ten,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 12. Front MacPherson Damper Housing Tube (Hollow Twin-Tube Analytical Revolve + Lower Perch Collar)
    let t0 = Instant::now();
    let mut f_dmp = revolve_profile_brep(
        &[
            [8.0, 0.0],
            [23.5, 0.0],
            [23.5, 70.0],
            [27.0, 72.0],
            [27.0, 122.0],
            [48.5, 124.0], // Lower spring perch seat
            [48.5, 138.0],
            [27.0, 140.0],
            [27.0, 198.0],
            [12.0, 198.0],
            [12.0, 140.0],
            [8.0, 138.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "12_Front_Damper_Housing_Tube",
    )?;
    f_dmp.name = "12_Front_Damper_Housing_Tube".into();
    // The jounce clearance sweep models the damper body with its documented local
    // envelope; keep that envelope tied to the real master solid so drift fails loudly.
    for (axis, (lo, hi)) in [
        (
            FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM[0],
            FRONT_DAMPER_BODY_LOCAL_BBOX_MAX_MM[0],
        ),
        (
            FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM[1],
            FRONT_DAMPER_BODY_LOCAL_BBOX_MAX_MM[1],
        ),
        (
            FRONT_DAMPER_BODY_LOCAL_BBOX_MIN_MM[2],
            FRONT_DAMPER_BODY_LOCAL_BBOX_MAX_MM[2],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        if (f_dmp.bbox_min[axis] - lo).abs() > 1e-6 || (f_dmp.bbox_max[axis] - hi).abs() > 1e-6 {
            return Err(format!(
                "SUS-FDMP-12 bbox axis {axis} [{:.3}, {:.3}] drifted from the documented jounce envelope [{lo:.3}, {hi:.3}]",
                f_dmp.bbox_min[axis], f_dmp.bbox_max[axis]
            ));
        }
    }
    masters.push(BuiltChassisPart {
        part_number: "SUS-FDMP-12".into(),
        subsystem: "Front MacPherson".into(),
        file_name: "12_Front_Damper_Housing_Tube.stp".into(),
        solid: f_dmp,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 13. Front Piston Rod & Billet Camber Plate Top Mount (top_z_end stays cleanly below Strut Brace Z=682)
    let t0 = Instant::now();
    let top_z_end = f_strut_len - 68.0; // ~274.6mm -> top edge <= 679mm < 682mm Strut Brace!
    let mut f_top = revolve_profile_brep(
        &[
            [4.0, 200.0],
            [11.0, 200.0],
            [11.0, top_z_end - 30.0],
            [48.5, top_z_end - 30.0], // Upper spring hat at z~244.6
            [48.5, top_z_end - 16.0],
            [22.0, top_z_end - 14.0],
            [64.0, top_z_end - 14.0], // Camber top mount plate
            [64.0, top_z_end],
            [4.0, top_z_end],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "13_Front_Piston_Rod_TopMount",
    )?;
    f_top.name = "13_Front_Piston_Rod_TopMount".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-FTOP-13".into(),
        subsystem: "Front MacPherson".into(),
        file_name: "13_Front_Piston_Rod_TopMount.stp".into(),
        solid: f_top,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 14. Front Coilover Helical Spring (Closed-and-Ground flat ends: z in [141.0..231.0] cleanly between perch 138 & hat 236.25!)
    let t0 = Instant::now();
    let mut f_spr = helix_spring_closed_ground_brep(40.5, 6.0, 90.0, 3.5, 24, "14_Front_Coilover_Spring")?;
    f_spr.name = "14_Front_Coilover_Spring".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-FSPR-14".into(),
        subsystem: "Front MacPherson".into(),
        file_name: "14_Front_Coilover_Spring.stp".into(),
        solid: f_spr,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });
    let f_u_strut = (Vector3::from(f_strut_top_l) - Vector3::from(f_strut_bot_l)).normalize();
    let f_spr_origin_l = [
        f_strut_bot_l[0] + f_u_strut.x * 141.0,
        f_strut_bot_l[1] + f_u_strut.y * 141.0,
        f_strut_bot_l[2] + f_u_strut.z * 141.0,
    ];
    let f_u_strut_r = (Vector3::from(f_strut_top_r) - Vector3::from(f_strut_bot_r)).normalize();
    let f_spr_origin_r = [
        f_strut_bot_r[0] + f_u_strut_r.x * 141.0,
        f_strut_bot_r[1] + f_u_strut_r.y * 141.0,
        f_strut_bot_r[2] + f_u_strut_r.z * 141.0,
    ];

    // =========================================================================
    // GROUP C: EPS STEERING RACK, ACKERMANN TIE-RODS & U-JOINT STEERING COLUMN
    // =========================================================================

    // 15. EPS Steering Rack Housing [925, 0, 245] (Hollow bore + Bellows + Subframe Clamps)
    let t0 = Instant::now();
    let mut rack = revolve_profile_brep(
        &[
            [10.0, -310.0],
            [22.0, -310.0],
            [30.0, -260.0],
            [30.0, -220.0],
            [23.0, -210.0],
            [23.0, 210.0],
            [30.0, 220.0],
            [30.0, 260.0],
            [22.0, 310.0],
            [10.0, 310.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        360.0,
        "Steering_Rack_Tube",
    )?;
    for sy in [-240.0, 200.0] {
        let mount = make_box_at(56.0, 40.0, 42.0, [-28.0, sy, -38.0], "Rack_Subframe_Clamp");
        rack = k_bool(rack, mount, ConstructiveOpKind::BooleanUnion, "Rack_Clamp")?;
    }
    let pinion_tower = make_cylinder_brep(24.0, 56.0, [0.0, -145.0, 0.0], [0.7, -0.2, 0.68], "Pinion_Tower");
    rack = k_bool(rack, pinion_tower, ConstructiveOpKind::BooleanUnion, "Pinion_Tower")?;
    rack.name = "15_Steering_Rack_Housing".into();
    masters.push(BuiltChassisPart {
        part_number: "STR-RCK-15".into(),
        subsystem: "Steering System".into(),
        file_name: "15_Steering_Rack_Housing.stp".into(),
        solid: rack,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 16. Steering Tie-Rod (Stops 2mm clear of Rack Y=+-312 and Knuckle Boss Y=+-602)
    let tie_in_l = [925.0, -328.0, 245.0];
    let tie_out_l = [1124.0, -598.0, 286.0];
    let tie_in_r = [925.0, 328.0, 245.0];
    let tie_out_r = [1124.0, 598.0, 286.0];
    let (tie_rot_l, tie_len) = align_z_segment(tie_in_l, tie_out_l, [0.0, 0.0, 1.0]);
    let (tie_rot_r, _) = align_z_segment(tie_in_r, tie_out_r, [0.0, 0.0, 1.0]);
    let t0 = Instant::now();
    let mut tie_rod = revolve_profile_brep(
        &[
            [3.0, 0.0],
            [14.0, 0.0],
            [14.0, 22.0],
            [9.5, 26.0],
            [9.5, 145.0],
            [13.0, 149.0], // Hex turnbuckle adjuster collar
            [13.0, 205.0],
            [9.5, 209.0],
            [9.5, tie_len - 18.0],
            [15.0, tie_len - 14.0],
            [15.0, tie_len],
            [3.0, tie_len],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "16_Steering_Tie_Rod",
    )?;
    tie_rod.name = "16_Steering_Tie_Rod".into();
    masters.push(BuiltChassisPart {
        part_number: "STR-TIE-16".into(),
        subsystem: "Steering System".into(),
        file_name: "16_Steering_Tie_Rod.stp".into(),
        solid: tie_rod,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 17. U-Joint Steering Column Shaft ([968, -158, 290] -> Bulkhead [1320, -240, 425] -> Wheel [1660, -320, 745])
    let col_p0 = [968.0, -158.0, 290.0];
    let col_p1 = [1320.0, -240.0, 425.0];
    let (col_rot, col_len1) = align_z_segment(col_p0, col_p1, [0.0, 1.0, 0.0]);
    let t0 = Instant::now();
    let mut col_shaft = revolve_profile_brep(
        &[
            [5.0, 0.0],
            [16.0, 0.0],
            [16.0, 28.0],
            [12.0, 32.0],
            [12.0, col_len1 + 340.0],
            [24.0, col_len1 + 344.0],
            [24.0, col_len1 + 380.0],
            [5.0, col_len1 + 380.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "17_Steering_Column_Shaft",
    )?;
    col_shaft.name = "17_Steering_Column_Shaft".into();
    masters.push(BuiltChassisPart {
        part_number: "STR-COL-17".into(),
        subsystem: "Steering System".into(),
        file_name: "17_Steering_Column_Shaft.stp".into(),
        solid: col_shaft,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // GROUP D: REAR 5-LINK INDEPENDENT SUSPENSION & PIGGYBACK NITROGEN COILOVERS
    // =========================================================================

    // 18 & 19. Rear Forged LH & RH Hub Carrier Uprights
    let t0 = Instant::now();
    let mut kn_r_l = build_rear_upright(false, "18_Rear_Upright_LH")?;
    kn_r_l.name = "18_Rear_Upright_LH".into();
    let mut kn_r_r = build_rear_upright(true, "19_Rear_Upright_RH")?;
    kn_r_r.name = "19_Rear_Upright_RH".into();
    let dt_rkn = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltChassisPart {
        part_number: "SUS-RKNL-18".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "18_Rear_Upright_LH.stp".into(),
        solid: kn_r_l,
        build_ms: dt_rkn * 0.5,
    });
    masters.push(BuiltChassisPart {
        part_number: "SUS-RKNR-19".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "19_Rear_Upright_RH.stp".into(),
        solid: kn_r_r,
        build_ms: dt_rkn * 0.5,
    });

    // Rear 5-Link endpoint anchors (clear >= 2mm outside Subframe Clevis |Y|=464 & inboard of Upright |Y|=618):
    let r_lca_in_l = [3470.0, -490.0, 222.0];
    let r_lca_out_l = [3470.0, -594.0, 238.0];
    let (r_lca_rot_l, r_lca_len) = align_z_segment(r_lca_in_l, r_lca_out_l, [1.0, 0.0, 0.0]);
    let (r_lca_rot_r, _) = align_z_segment([3470.0, 490.0, 222.0], [3470.0, 594.0, 238.0], [1.0, 0.0, 0.0]);

    let t0 = Instant::now();
    let mut r_lca = build_forged_link_z(
        r_lca_len,
        22.0,
        12.0,
        36.0,
        52.0,
        26.0,
        true,
        [1.0, 0.0, 0.0],
        "20_Rear_Spring_Lower_Arm",
    )?;
    r_lca.name = "20_Rear_Spring_Lower_Arm".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-RLCA-20".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "20_Rear_Spring_Lower_Arm.stp".into(),
        solid: r_lca,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 21. Rear Upper Camber Arm
    let r_uc_in_l = [3455.0, -486.0, 442.0];
    let r_uc_out_l = [3458.0, -598.0, 461.0];
    let (r_uc_rot_l, r_uc_len) = align_z_segment(r_uc_in_l, r_uc_out_l, [1.0, 0.0, 0.0]);
    let (r_uc_rot_r, _) = align_z_segment([3455.0, 486.0, 442.0], [3458.0, 598.0, 461.0], [1.0, 0.0, 0.0]);
    let t0 = Instant::now();
    let mut r_uc = build_forged_link_z(
        r_uc_len,
        18.0,
        10.0,
        28.0,
        30.0,
        20.0,
        true,
        [1.0, 0.0, 0.0],
        "21_Rear_Upper_Camber_Link",
    )?;
    r_uc.name = "21_Rear_Upper_Camber_Link".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-RUC-21".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "21_Rear_Upper_Camber_Link.stp".into(),
        solid: r_uc,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 22. Rear Toe Control Link (behind Coilover X=3572 -> 3545!)
    let r_toe_in_l = [3645.0, -486.0, 265.0];
    let r_toe_out_l = [3596.0, -598.0, 307.0];
    let (r_toe_rot_l, r_toe_len) = align_z_segment(r_toe_in_l, r_toe_out_l, [1.0, 0.0, 0.0]);
    let (r_toe_rot_r, _) = align_z_segment([3645.0, 486.0, 265.0], [3596.0, 598.0, 307.0], [1.0, 0.0, 0.0]);
    let t0 = Instant::now();
    let mut r_toe = build_forged_link_z(
        r_toe_len,
        17.0,
        9.5,
        24.0,
        22.0,
        18.0,
        false,
        [1.0, 0.0, 0.0],
        "22_Rear_Toe_Control_Link",
    )?;
    r_toe.name = "22_Rear_Toe_Control_Link".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-RTOE-22".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "22_Rear_Toe_Control_Link.stp".into(),
        solid: r_toe,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 23. Rear Trailing / Guide Track Link (x4: Upper Front + Lower Front Thrust per corner)
    let r_trl_uf_in_l = [3280.0, -486.0, 405.0];
    let r_trl_uf_out_l = [3405.0, -596.0, 446.0];
    let (r_trl_uf_rot_l, r_trl_len) = align_z_segment(r_trl_uf_in_l, r_trl_uf_out_l, [0.0, 0.0, 1.0]);
    let (r_trl_uf_rot_r, _) = align_z_segment([3280.0, 486.0, 405.0], [3405.0, 596.0, 446.0], [0.0, 0.0, 1.0]);
    let r_trl_lf_in_l = [3260.0, -486.0, 240.0];
    let r_trl_lf_out_l = [3390.0, -596.0, 243.0];
    let (r_trl_lf_rot_l, _) = align_z_segment(r_trl_lf_in_l, r_trl_lf_out_l, [0.0, 0.0, 1.0]);
    let (r_trl_lf_rot_r, _) = align_z_segment([3260.0, 486.0, 240.0], [3390.0, 596.0, 243.0], [0.0, 0.0, 1.0]);
    let t0 = Instant::now();
    let mut r_trl = build_forged_link_z(
        r_trl_len,
        18.0,
        10.0,
        26.0,
        24.0,
        19.0,
        true,
        [1.0, 0.0, 0.0],
        "23_Rear_Trailing_Track_Link",
    )?;
    r_trl.name = "23_Rear_Trailing_Track_Link".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-RTRL-23".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "23_Rear_Trailing_Track_Link.stp".into(),
        solid: r_trl,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 24. Rear Monotube Coilover Damper (Mounted at X=3572 -> 3545 well clear of Upright Lug & Half-Shaft!)
    let r_dmp_bot_l = [3572.0, -558.0, 282.0];
    let r_dmp_top_l = [3545.0, -465.0, 646.0];
    let r_dmp_bot_r = [3572.0, 558.0, 282.0];
    let r_dmp_top_r = [3545.0, 465.0, 646.0];
    let (r_dmp_rot_l, r_dmp_len) = align_z_segment(r_dmp_bot_l, r_dmp_top_l, [1.0, 0.0, 0.0]);
    let (r_dmp_rot_r, _) = align_z_segment(r_dmp_bot_r, r_dmp_top_r, [1.0, 0.0, 0.0]);
    let t0 = Instant::now();
    let mut r_dmp = revolve_profile_brep(
        &[
            [6.0, 0.0],
            [18.0, 0.0],
            [18.0, 32.0],
            [25.5, 36.0],
            [25.5, 96.0],
            [46.5, 98.0], // Threaded lower spring collar
            [46.5, 112.0],
            [25.5, 114.0],
            [25.5, 224.0],
            [11.0, 226.0],
            [11.0, r_dmp_len - 40.0],
            [46.5, r_dmp_len - 38.0], // Upper spring hat
            [46.5, r_dmp_len - 24.0],
            [18.0, r_dmp_len - 22.0],
            [18.0, r_dmp_len - 6.0],
            [6.0, r_dmp_len - 6.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "Rear_Coilover_Shaft",
    )?;
    // Offset Piggyback Nitrogen Reservoir Canister (+76mm X rearward) connected cleanly ABOVE upper spring hat!
    let bridge = make_box_at(64.0, 24.0, 24.0, [14.0, -12.0, r_dmp_len - 32.0], "Reservoir_Bridge");
    r_dmp = k_bool(r_dmp, bridge, ConstructiveOpKind::BooleanUnion, "Reservoir_Bridge")?;
    let canister = make_cylinder_brep(
        18.0,
        125.0,
        [72.0, 0.0, r_dmp_len - 135.0],
        [0.0, 0.0, 1.0],
        "Nitrogen_Canister",
    );
    r_dmp = k_bool(r_dmp, canister, ConstructiveOpKind::BooleanUnion, "Nitrogen_Canister")?;
    r_dmp.name = "24_Rear_Coilover_Damper_Body".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-RDMP-24".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "24_Rear_Coilover_Damper_Body.stp".into(),
        solid: r_dmp,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 25. Rear Coilover Helical Spring (Closed-and-Ground flat ends: z in [119.0..325.0] cleanly between perch 112 & hat 338.5!)
    let t0 = Instant::now();
    let mut r_spr = helix_spring_closed_ground_brep(39.0, 6.25, 206.0, 7.2, 24, "25_Rear_Coilover_Spring")?;
    r_spr.name = "25_Rear_Coilover_Spring".into();
    masters.push(BuiltChassisPart {
        part_number: "SUS-RSPR-25".into(),
        subsystem: "Rear 5-Link".into(),
        file_name: "25_Rear_Coilover_Spring.stp".into(),
        solid: r_spr,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });
    let r_u_l = (Vector3::from(r_dmp_top_l) - Vector3::from(r_dmp_bot_l)).normalize();
    let r_spr_origin_l = [
        r_dmp_bot_l[0] + r_u_l.x * 119.0,
        r_dmp_bot_l[1] + r_u_l.y * 119.0,
        r_dmp_bot_l[2] + r_u_l.z * 119.0,
    ];
    let r_u_r = (Vector3::from(r_dmp_top_r) - Vector3::from(r_dmp_bot_r)).normalize();
    let r_spr_origin_r = [
        r_dmp_bot_r[0] + r_u_r.x * 119.0,
        r_dmp_bot_r[1] + r_u_r.y * 119.0,
        r_dmp_bot_r[2] + r_u_r.z * 119.0,
    ];

    // =========================================================================
    // GROUP E: YBC SWAY BARS, DROP LINKS, HUB BEARINGS, BRAKES, HALF-SHAFTS, BOLTS
    // =========================================================================

    // 26. Front CNC YBC Anti-Roll Sway Bar (Ahead of Subframe bolts X=865, Z=236 clear above Subframe Z=212!)
    let t0 = Instant::now();
    let mut f_arb = sweep_ybc_tube_brep(
        &[
            Point3::new(1018.0, -525.0, 250.0),
            Point3::new(828.0, -510.0, 236.0),
            Point3::new(828.0, 510.0, 236.0),
            Point3::new(1018.0, 525.0, 250.0),
        ],
        12.5,
        46.0,
        "26_Front_Sway_Bar_YBC",
    )?;
    f_arb.name = "26_Front_Sway_Bar_YBC".into();
    masters.push(BuiltChassisPart {
        part_number: "ARB-FRT-26".into(),
        subsystem: "Sway & Brakes".into(),
        file_name: "26_Front_Sway_Bar_YBC.stp".into(),
        solid: f_arb,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 27. Rear CNC YBC Anti-Roll Sway Bar (Wrapping cleanly behind Rear Subframe X=3825 -> arm end [3516, +-545, 206] behind Spring Arm!)
    let t0 = Instant::now();
    let mut r_arb = sweep_ybc_tube_brep(
        &[
            Point3::new(3516.0, -545.0, 206.0),
            Point3::new(3825.0, -520.0, 198.0),
            Point3::new(3825.0, 520.0, 198.0),
            Point3::new(3516.0, 545.0, 206.0),
        ],
        11.0,
        42.0,
        "27_Rear_Sway_Bar_YBC",
    )?;
    r_arb.name = "27_Rear_Sway_Bar_YBC".into();
    masters.push(BuiltChassisPart {
        part_number: "ARB-RER-27".into(),
        subsystem: "Sway & Brakes".into(),
        file_name: "27_Rear_Sway_Bar_YBC.stp".into(),
        solid: r_arb,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 28. Sway Bar Vertical Drop Link (Hollow Tubular Length = 110mm clearing Half-Shafts & Dampers cleanly)
    let t0 = Instant::now();
    let mut drop_link = revolve_profile_brep(
        &[
            [2.5, 0.0],
            [10.0, 0.0],
            [10.0, 14.0],
            [6.0, 18.0],
            [6.0, 92.0],
            [10.0, 96.0],
            [10.0, 110.0],
            [2.5, 110.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "28_Sway_Bar_Drop_Link",
    )?;
    drop_link.name = "28_Sway_Bar_Drop_Link".into();
    masters.push(BuiltChassisPart {
        part_number: "ARB-LNK-28".into(),
        subsystem: "Sway & Brakes".into(),
        file_name: "28_Sway_Bar_Drop_Link.stp".into(),
        solid: drop_link,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 29. Wheel Hub & Bearing Press Flange Assembly (Exact Analytical Revolve: Bearing Barrel + Flange + Spigot)
    let t0 = Instant::now();
    let mut hub = revolve_profile_brep(
        &[
            [24.0, -10.0],
            [72.0, -10.0], // Outward wheel/rotor bolt flange
            [72.0, 4.0],
            [37.0, 6.0], // Press-fit bearing barrel inside upright R=39/41
            [37.0, 62.0],
            [24.0, 62.0],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        360.0,
        "29_Wheel_Hub_Bearing_Assembly",
    )?;
    hub.name = "29_Wheel_Hub_Bearing_Assembly".into();
    masters.push(BuiltChassisPart {
        part_number: "WHL-HUB-29".into(),
        subsystem: "Sway & Brakes".into(),
        file_name: "29_Wheel_Hub_Bearing_Assembly.stp".into(),
        solid: hub,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 30. Cross-Drilled Ventilated Brake Rotor (350mm OD, R=52..175, Y: -14..+14)
    let t0 = Instant::now();
    let mut rotor = revolve_profile_brep(
        &[[52.0, -14.0], [175.0, -14.0], [175.0, 14.0], [52.0, 14.0]],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        360.0,
        "30_Brake_Rotor_Slotted",
    )?;
    for k in 0..10 {
        let ang = std::f64::consts::TAU * (k as f64 / 10.0);
        let hole = make_cylinder_brep(
            7.5,
            38.0,
            [130.0 * ang.cos(), -19.0, 130.0 * ang.sin()],
            [0.0, 1.0, 0.0],
            "Rotor_Vent_Hole",
        );
        rotor = k_bool(rotor, hole, ConstructiveOpKind::BooleanSubtract, "Rotor_Vent_Hole")?;
    }
    rotor.name = "30_Brake_Rotor_Slotted".into();
    masters.push(BuiltChassisPart {
        part_number: "BRK-ROT-30".into(),
        subsystem: "Sway & Brakes".into(),
        file_name: "30_Brake_Rotor_Slotted.stp".into(),
        solid: rotor,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 31. Monoblock 6-Piston Brake Caliper (Slot Y: -18..+18 cleanly straddles -14..+14 Rotor)
    let t0 = Instant::now();
    let cal_body = make_box_at(152.0, 86.0, 74.0, [-76.0, -43.0, 0.0], "Caliper_Block");
    let cal_slot = make_box_at(168.0, 36.0, 60.0, [-84.0, -18.0, -4.0], "Caliper_Slot");
    let mut caliper = k_bool(
        cal_body,
        cal_slot,
        ConstructiveOpKind::BooleanSubtract,
        "31_Brake_Caliper_Monoblock",
    )?;
    caliper.name = "31_Brake_Caliper_Monoblock".into();
    masters.push(BuiltChassisPart {
        part_number: "BRK-CAL-31".into(),
        subsystem: "Sway & Brakes".into(),
        file_name: "31_Brake_Caliper_Monoblock.stp".into(),
        solid: caliper,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 32. Rear CV Half-Shaft Drive Axle (Gun-Drilled Hollow Exact B-Rep: Diff -> Hub, endpoints from spec)
    let (axl_in, axl_out, axl_in_r, axl_out_r) = rear_half_shaft_endpoints(spec);
    let (_axl_rot_l, axl_len) = align_z_segment(axl_in, axl_out, [1.0, 0.0, 0.0]);
    let (_axl_rot_r, _) = align_z_segment(axl_in_r, axl_out_r, [1.0, 0.0, 0.0]);
    let t0 = Instant::now();
    let mut half_shaft = revolve_profile_brep(
        &[
            [6.0, 0.0],
            [44.0, 0.0], // Inner tripod CV flange
            [44.0, 42.0],
            [16.0, 48.0],
            [16.0, axl_len - 52.0],
            [44.0, axl_len - 46.0], // Outer CV bell housing
            [44.0, axl_len],
            [6.0, axl_len],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        360.0,
        "32_Half_Shaft_CV_Axle",
    )?;
    half_shaft.name = "32_Half_Shaft_CV_Axle".into();
    masters.push(BuiltChassisPart {
        part_number: "DRV-AXL-32".into(),
        subsystem: "Drivetrain & Fasteners".into(),
        file_name: "32_Half_Shaft_CV_Axle.stp".into(),
        solid: half_shaft,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 33. M12 ISO Threaded Hex Flange Bolt
    let t0 = Instant::now();
    let mut bolt = hex_bolt_threaded_brep(20.0, 8.0, 12.0, 42.0, 20.0, 2.5, "33_M12_Suspension_Bolt")?;
    bolt.name = "33_M12_Suspension_Bolt".into();
    masters.push(BuiltChassisPart {
        part_number: "FST-M12-33".into(),
        subsystem: "Drivetrain & Fasteners".into(),
        file_name: "33_M12_Suspension_Bolt.stp".into(),
        solid: bolt,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // WRITE ALL INDIVIDUAL STEP AP242 FILES & INSTANTIATE 73-COMPONENT ASSEMBLY
    // =========================================================================
    let mut step_sizes: HashMap<String, usize> = HashMap::new();
    let mut master_map: HashMap<String, &BuiltChassisPart> = HashMap::new();
    let mut exact_brep_parts = 0usize;
    for m in &masters {
        let mut writer = StepPart21Writer::new(true);
        let stp_text = writer.compile_brep_solid_to_stp_string_colored(&m.solid, Some(chassis_rgb(&m.part_number)));
        let p = parts_dir.join(&m.file_name);
        fs::write(&p, stp_text.as_bytes()).map_err(|e| format!("write {}: {}", m.file_name, e))?;
        step_sizes.insert(m.part_number.clone(), stp_text.len());
        master_map.insert(m.part_number.clone(), m);
        if m.solid.exact_brep.is_some() {
            exact_brep_parts += 1;
        }
        if !m.solid.is_watertight {
            notes.push(watertight_finding(&m.file_name, &m.solid));
        }
    }

    // Build HLR drafting SVG previews on Front Knuckle & Main Subframe
    fs::write(
        out_dir.join("08_Front_Knuckle_ThreeView.svg"),
        AnalyticalHlrEngine::export_three_view_svg(&master_map["SUS-FKNL-08"].solid),
    )
    .ok();
    fs::write(
        out_dir.join("04_Front_Subframe_SectionZ180.svg"),
        AnalyticalHlrEngine::export_section_cut_svg(&master_map["CHS-FSB-04"].solid, 180.0),
    )
    .ok();

    // Wheel-end occurrences (knuckles, uprights, hubs, rotors, calipers, half-shafts)
    // are derived from the parametric spec so wheelbase / track changes move the
    // corner group as a rigid unit. Their relative order keeps the historical
    // part indices used by the mate solver (Front_Knuckle_LH = 9, Hub_Bearing_FL = 47).
    let corner_placements = chassis_wheel_end_placements(spec);
    let corner_entry = |name: &str| -> (String, &'static str, [f64; 3], [f64; 3]) {
        let p = corner_placements
            .iter()
            .find(|p| p.instance_name == name)
            .unwrap_or_else(|| panic!("chassis wheel-end placement table is missing '{name}'"));
        (p.instance_name.clone(), p.part_number, p.translation_mm, p.rotation_deg)
    };

    let mut placements: Vec<(String, &str, [f64; 3], [f64; 3])> = vec![
        // Body-in-white & Subframes
        (
            "Main_Floorpan_Tunnel".into(),
            "CHS-FLR-01",
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Rocker_Sill_LH".into(),
            "CHS-SIL-02",
            [0.0, -567.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Rocker_Sill_RH".into(),
            "CHS-SIL-02",
            [0.0, 567.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Front_Crash_Rail_LH".into(),
            "CHS-CRH-03",
            [0.0, -400.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Front_Crash_Rail_RH".into(),
            "CHS-CRH-03",
            [0.0, 400.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Front_Aluminum_Subframe".into(),
            "CHS-FSB-04",
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Front_Strut_Tower_Brace".into(),
            "CHS-FTB-05",
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Rear_MultiLink_Subframe".into(),
            "CHS-RSB-06",
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Rear_Cross_Strut_Bridge".into(),
            "CHS-RTB-07",
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ),
        // Front MacPherson Suspension
        corner_entry("Front_Knuckle_LH"),
        corner_entry("Front_Knuckle_RH"),
        ("Front_LCA_LH".into(), "SUS-FLCA-10", f_lca_in_l, f_lca_rot_l),
        ("Front_LCA_RH".into(), "SUS-FLCA-10", f_lca_in_r, f_lca_rot_r),
        ("Front_Tension_Strut_LH".into(), "SUS-FTEN-11", f_ten_in_l, f_ten_rot_l),
        ("Front_Tension_Strut_RH".into(), "SUS-FTEN-11", f_ten_in_r, f_ten_rot_r),
        ("Front_Damper_LH".into(), "SUS-FDMP-12", f_strut_bot_l, f_rot_l),
        ("Front_Damper_RH".into(), "SUS-FDMP-12", f_strut_bot_r, f_rot_r),
        ("Front_Piston_TopMount_LH".into(), "SUS-FTOP-13", f_strut_bot_l, f_rot_l),
        ("Front_Piston_TopMount_RH".into(), "SUS-FTOP-13", f_strut_bot_r, f_rot_r),
        ("Front_Coil_Spring_LH".into(), "SUS-FSPR-14", f_spr_origin_l, f_rot_l),
        ("Front_Coil_Spring_RH".into(), "SUS-FSPR-14", f_spr_origin_r, f_rot_r),
        // Steering System
        (
            "Steering_Rack_Housing".into(),
            "STR-RCK-15",
            [925.0, 0.0, 245.0],
            [0.0, 0.0, 0.0],
        ),
        ("Steering_Tie_Rod_LH".into(), "STR-TIE-16", tie_in_l, tie_rot_l),
        ("Steering_Tie_Rod_RH".into(), "STR-TIE-16", tie_in_r, tie_rot_r),
        ("Steering_Column_Shaft".into(), "STR-COL-17", col_p0, col_rot),
        // Rear 5-Link Suspension & Coilovers
        corner_entry("Rear_Upright_LH"),
        corner_entry("Rear_Upright_RH"),
        ("Rear_Spring_Arm_LH".into(), "SUS-RLCA-20", r_lca_in_l, r_lca_rot_l),
        (
            "Rear_Spring_Arm_RH".into(),
            "SUS-RLCA-20",
            [3470.0, 490.0, 222.0],
            r_lca_rot_r,
        ),
        ("Rear_Upper_Camber_LH".into(), "SUS-RUC-21", r_uc_in_l, r_uc_rot_l),
        (
            "Rear_Upper_Camber_RH".into(),
            "SUS-RUC-21",
            [3455.0, 486.0, 442.0],
            r_uc_rot_r,
        ),
        ("Rear_Toe_Link_LH".into(), "SUS-RTOE-22", r_toe_in_l, r_toe_rot_l),
        (
            "Rear_Toe_Link_RH".into(),
            "SUS-RTOE-22",
            [3645.0, 486.0, 265.0],
            r_toe_rot_r,
        ),
        (
            "Rear_Upper_Guide_Link_LH".into(),
            "SUS-RTRL-23",
            r_trl_uf_in_l,
            r_trl_uf_rot_l,
        ),
        (
            "Rear_Upper_Guide_Link_RH".into(),
            "SUS-RTRL-23",
            [3280.0, 486.0, 405.0],
            r_trl_uf_rot_r,
        ),
        (
            "Rear_Lower_Thrust_Link_LH".into(),
            "SUS-RTRL-23",
            r_trl_lf_in_l,
            r_trl_lf_rot_l,
        ),
        (
            "Rear_Lower_Thrust_Link_RH".into(),
            "SUS-RTRL-23",
            [3260.0, 486.0, 240.0],
            r_trl_lf_rot_r,
        ),
        (
            "Rear_Coilover_Damper_LH".into(),
            "SUS-RDMP-24",
            r_dmp_bot_l,
            r_dmp_rot_l,
        ),
        (
            "Rear_Coilover_Damper_RH".into(),
            "SUS-RDMP-24",
            r_dmp_bot_r,
            r_dmp_rot_r,
        ),
        ("Rear_Coil_Spring_LH".into(), "SUS-RSPR-25", r_spr_origin_l, r_dmp_rot_l),
        ("Rear_Coil_Spring_RH".into(), "SUS-RSPR-25", r_spr_origin_r, r_dmp_rot_r),
        // Anti-Roll Bars & Drop Links
        ("Front_Sway_Bar".into(), "ARB-FRT-26", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Rear_Sway_Bar".into(), "ARB-RER-27", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        (
            "Front_Sway_Drop_Link_LH".into(),
            "ARB-LNK-28",
            [1018.0, -552.0, 248.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Front_Sway_Drop_Link_RH".into(),
            "ARB-LNK-28",
            [1018.0, 552.0, 248.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Rear_Sway_Drop_Link_LH".into(),
            "ARB-LNK-28",
            [3516.0, -545.0, 220.0],
            [0.0, 0.0, 0.0],
        ),
        (
            "Rear_Sway_Drop_Link_RH".into(),
            "ARB-LNK-28",
            [3516.0, 545.0, 220.0],
            [0.0, 0.0, 0.0],
        ),
        // Hubs, Rotors, Calipers & Half-Shafts
        corner_entry("Hub_Bearing_FL"),
        corner_entry("Hub_Bearing_FR"),
        corner_entry("Hub_Bearing_RL"),
        corner_entry("Hub_Bearing_RR"),
        corner_entry("Brake_Rotor_FL"),
        corner_entry("Brake_Rotor_FR"),
        corner_entry("Brake_Rotor_RL"),
        corner_entry("Brake_Rotor_RR"),
        corner_entry("Brake_Caliper_FL"),
        corner_entry("Brake_Caliper_FR"),
        corner_entry("Brake_Caliper_RL"),
        corner_entry("Brake_Caliper_RR"),
        corner_entry("Half_Shaft_CV_RL"),
        corner_entry("Half_Shaft_CV_RR"),
    ];

    // Add 12 M12 Threaded Fasteners at Subframe & Tower Anchor Flanges (shank pointing downward into tower/subframe bosses, heads clear above!)
    for (idx, (bx, by, bz)) in [
        (865.0, -385.0, 212.5),
        (865.0, 385.0, 212.5),
        (1170.0, -385.0, 212.5),
        (1170.0, 385.0, 212.5),
        (3190.0, -400.0, 460.5),
        (3190.0, 400.0, 460.5),
        (3740.0, -400.0, 460.5),
        (3740.0, 400.0, 460.5),
        (1045.0, -490.0, 706.5),
        (1045.0, 490.0, 706.5),
        (3545.0, -465.0, 681.5),
        (3545.0, 465.0, 681.5),
    ]
    .into_iter()
    .enumerate()
    {
        let rot_deg = if idx == 8 || idx == 9 {
            [180.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 0.0]
        };
        placements.push((
            format!("M12_Chassis_Bolt_{:02}", idx + 1),
            "FST-M12-33",
            [bx, by, bz],
            rot_deg,
        ));
    }

    let mut asm = AssemblyGraph::default();
    let mut part_records = Vec::new();
    let mut input_poses: Vec<Isometry3<f64>> = Vec::with_capacity(placements.len());
    let mut total_vol = 0.0;
    let mut all_wt = true;

    for (idx, (inst_name, pn, trans, rot_deg)) in placements.iter().enumerate() {
        let m = master_map[*pn];
        let pose = Isometry3::from_parts(
            Translation3::from(*trans),
            UnitQuaternion::from_euler_angles(
                rot_deg[0].to_radians(),
                rot_deg[1].to_radians(),
                rot_deg[2].to_radians(),
            ),
        );
        input_poses.push(pose);
        asm.add_part(AssemblyPartInstance {
            id: idx,
            name: inst_name.clone(),
            part_number: (*pn).to_string(),
            is_grounded: true,
            pose,
            local_bbox_min: m.solid.bbox_min,
            local_bbox_max: m.solid.bbox_max,
            local_triangles: solid_local_triangles(&m.solid),
        });
        total_vol += m.solid.volume_mm3;
        all_wt &= m.solid.is_watertight;
        part_records.push(ChassisPartRecord {
            instance_name: inst_name.clone(),
            part_number: (*pn).to_string(),
            subsystem: m.subsystem.clone(),
            step_file: m.file_name.clone(),
            translation_mm: *trans,
            rotation_deg: *rot_deg,
            volume_mm3: m.solid.volume_mm3,
            bbox_min_mm: m.solid.bbox_min,
            bbox_max_mm: m.solid.bbox_max,
            vertex_count: m.solid.vertices.len(),
            face_count: m.solid.faces.len(),
            is_watertight: m.solid.is_watertight,
            has_exact_brep: m.solid.exact_brep.is_some(),
            step_bytes: step_sizes[*pn],
            build_ms: m.build_ms,
        });
    }

    // Solve multi-body kinematic mate chains across all 4 wheel corners:
    // Front_Knuckle_LH/RH -> Hub_Bearing_FL/FR -> Brake_Rotor_FL/FR
    // Rear_Upright_LH/RH  -> Hub_Bearing_RL/RR -> Brake_Rotor_RL/RR
    // The placement table is only the rough seed for the mated occurrences: start
    // Hub_Bearing_FL (16/-12/+6 mm) and Brake_Rotor_FL (4/-5/+3 mm) off-bore and let
    // the iterative mate solver drive all 8 ungrounded bodies onto their axes. The
    // exported STEP must carry the solved poses, not these seeds.
    const HUB_BEARING_FL_MATE_SEED_OFFSET_MM: [f64; 3] = [16.0, -12.0, 6.0];
    const BRAKE_ROTOR_FL_MATE_SEED_OFFSET_MM: [f64; 3] = [4.0, -5.0, 3.0];
    let name_to_idx: std::collections::HashMap<String, usize> = placements
        .iter()
        .enumerate()
        .map(|(i, (n, _, _, _))| (n.clone(), i))
        .collect();
    let idx_of = |name: &str| -> Result<usize, String> {
        name_to_idx
            .get(name)
            .copied()
            .ok_or_else(|| format!("{name} missing from the chassis placement table"))
    };
    let apply_seed_offset = |idx: usize,
                             offset: [f64; 3],
                             placements: &mut [(String, &str, [f64; 3], [f64; 3])],
                             input_poses: &mut [Isometry3<f64>],
                             asm: &mut AssemblyGraph| {
        let seed = &mut placements[idx];
        for (slot, delta) in seed.2.iter_mut().zip(offset.iter()) {
            *slot += delta;
        }
        let pose = Isometry3::from_parts(
            Translation3::from(seed.2),
            UnitQuaternion::from_euler_angles(seed.3[0].to_radians(), seed.3[1].to_radians(), seed.3[2].to_radians()),
        );
        input_poses[idx] = pose;
        asm.parts[idx].pose = pose;
    };

    let mut ungrounded_count = 0usize;
    let corner_chains: [(&str, &str, &str, f64, f64); 4] = [
        ("Front_Knuckle_LH", "Hub_Bearing_FL", "Brake_Rotor_FL", -54.0, 1.0),
        ("Front_Knuckle_RH", "Hub_Bearing_FR", "Brake_Rotor_FR", 54.0, -1.0),
        ("Rear_Upright_LH", "Hub_Bearing_RL", "Brake_Rotor_RL", -69.0, 1.0),
        ("Rear_Upright_RH", "Hub_Bearing_RR", "Brake_Rotor_RR", 69.0, -1.0),
    ];
    for (carrier_name, hub_name, rotor_name, hub_offset_y, hub_axis_sign_y) in corner_chains {
        let carrier_idx = idx_of(carrier_name)?;
        let hub_idx = idx_of(hub_name)?;
        let rotor_idx = idx_of(rotor_name)?;
        if hub_name == "Hub_Bearing_FL" {
            apply_seed_offset(
                hub_idx,
                HUB_BEARING_FL_MATE_SEED_OFFSET_MM,
                &mut placements,
                &mut input_poses,
                &mut asm,
            );
        }
        if rotor_name == "Brake_Rotor_FL" {
            apply_seed_offset(
                rotor_idx,
                BRAKE_ROTOR_FL_MATE_SEED_OFFSET_MM,
                &mut placements,
                &mut input_poses,
                &mut asm,
            );
        }
        asm.parts[hub_idx].is_grounded = false;
        asm.parts[rotor_idx].is_grounded = false;
        ungrounded_count += 2;

        // Corner carrier -> Hub_Bearing (Note RH hubs are rotated 180 deg around Z, so
        // their local +Y points along world -Y while carriers have identity rotation).
        asm.add_mate(MateConstraint::ConcentricAxes {
            part_a: carrier_idx,
            local_origin_a: [0.0, 0.0, 0.0],
            local_axis_a: [0.0, 1.0, 0.0],
            part_b: hub_idx,
            local_origin_b: [0.0, 0.0, 0.0],
            local_axis_b: [0.0, hub_axis_sign_y, 0.0],
        });
        asm.add_mate(MateConstraint::CoincidentPoints {
            part_a: carrier_idx,
            local_pt_a: [0.0, hub_offset_y, 0.0],
            part_b: hub_idx,
            local_pt_b: [0.0, 0.0, 0.0],
        });

        // Hub_Bearing -> Brake_Rotor (2-level chain; both share the same corner orientation,
        // so -26 mm along the hub's local Y always moves outboard onto the rotor hat).
        asm.add_mate(MateConstraint::ConcentricAxes {
            part_a: hub_idx,
            local_origin_a: [0.0, 0.0, 0.0],
            local_axis_a: [0.0, 1.0, 0.0],
            part_b: rotor_idx,
            local_origin_b: [0.0, 0.0, 0.0],
            local_axis_b: [0.0, 1.0, 0.0],
        });
        asm.add_mate(MateConstraint::CoincidentPoints {
            part_a: hub_idx,
            local_pt_a: [0.0, -26.0, 0.0],
            part_b: rotor_idx,
            local_pt_b: [0.0, 0.0, 0.0],
        });
    }
    let mate_report = asm.solve_mates(60, 1e-3);
    let bom = asm.generate_bom();
    let (mate_converged, mate_iterations) = (mate_report.converged, mate_report.iterations);
    let (mate_max_residual_mm, dof_remaining) = (mate_report.max_residual_mm, mate_report.dof_remaining);
    let over_constrained = mate_report.over_constrained;
    if !mate_converged || !mate_max_residual_mm.is_finite() {
        return Err(format!(
            "992 chassis mate solve failed: converged={}, residual={:?} mm after {} iteration(s): {:?}",
            mate_converged, mate_max_residual_mm, mate_iterations, mate_report.reason
        ));
    }
    if over_constrained {
        notes.push(ChassisBoundaryNote {
            component: "4-corner knuckle/upright -> hub bearing -> brake rotor mate chains".into(),
            category: "Over-constrained mates (reported, not fatal)".into(),
            severity: "WARN".into(),
            detail: format!(
                "ConcentricAxes (4 DOF) + CoincidentPoints (3 DOF) across {} ungrounded wheel-end bodies remove 7 DOF per 6-DOF body (dof_remaining={}), but each redundant pair is geometrically consistent so the solver converges in {} iteration(s) with residual {:.3e} mm.",
                ungrounded_count, dof_remaining, mate_iterations, mate_max_residual_mm
            ),
        });
    }

    // Front suspension jounce clearance sweep against the real wheel-house liner and
    // the actual front damper body (master solid AABB at its strut placement pose).
    let damper_obstacle = front_damper_body_lh_obstacle();
    let jounce_sweep = run_front_jounce_clearance_sweep_with_obstacles(std::slice::from_ref(&damper_obstacle))?;
    let jounce_kinematic_clashes = jounce_sweep.clashes;
    notes.push(ChassisBoundaryNote {
        component: "Front wheel envelope vs wheel-house liner + damper body (jounce)".into(),
        category: "Suspension Jounce Clearance".into(),
        severity: "INFO".into(),
        detail: format!(
            "180-step crank-slider jounce sweep ({:.0} mm travel) of the front tyre envelope (R{:.0} mm) vs [{}]: min clearance {:.2} mm, clashes {}, swept Z [{:.1}, {:.1}] mm traverses liner Z [{:.1}, {:.1}] mm; damper body world AABB X[{:.1}, {:.1}] Y[{:.1}, {:.1}] Z[{:.1}, {:.1}] mm.",
            jounce_sweep.stroke_mm,
            FRONT_TYRE_RADIUS_MM,
            jounce_sweep.obstacles.join(", "),
            jounce_sweep.min_clearance_mm,
            jounce_sweep.clashes,
            jounce_sweep.swept_z_mm[0],
            jounce_sweep.swept_z_mm[1],
            jounce_sweep.obstacle_z_mm[0],
            jounce_sweep.obstacle_z_mm[1],
            damper_obstacle.bbox_min[0],
            damper_obstacle.bbox_max[0],
            damper_obstacle.bbox_min[1],
            damper_obstacle.bbox_max[1],
            damper_obstacle.bbox_min[2],
            damper_obstacle.bbox_max[2]
        ),
    });

    // Real Steering Lock Sweep (+/-32 deg around FL inclined Kingpin axis vs Front Frame/Subframe/Arms)
    let kingpin_axis = nalgebra::Unit::new_normalize(f_u_strut);
    let kingpin_pivot = Point3::from(f_strut_bot_l);
    let mut steer_kinematic_clashes = 0usize;
    let corner_indices = [9usize, 15, 47, 51, 55]; // Knuckle_LH, Damper_LH, Hub_FL, Rotor_FL, Caliper_FL
    let static_front_indices = [2usize, 3, 5, 11, 13, 21]; // Crash_LH, Crash_RH, Subframe, LCA_LH, Tension_LH, Rack
    for ang_deg in [-32.0_f64, -16.0, 16.0, 32.0] {
        let mut sweep_asm = AssemblyGraph::default();
        let rot_kp = UnitQuaternion::from_axis_angle(&kingpin_axis, ang_deg.to_radians());
        for &si in &static_front_indices {
            sweep_asm.add_part(asm.parts[si].clone());
        }
        for &ci in &corner_indices {
            let mut p = asm.parts[ci].clone();
            let rel_t = p.pose.translation.vector - kingpin_pivot.coords;
            p.pose = Isometry3::from_parts(
                Translation3::from(kingpin_pivot.coords + rot_kp * rel_t),
                rot_kp * p.pose.rotation,
            );
            sweep_asm.add_part(p);
        }
        let sweep_rep = sweep_asm.solve_mates(1, 1e-3);
        steer_kinematic_clashes += sweep_rep.clashes.len();
    }

    // Real Chassis-in-Car Body Fit Check: test all 73 chassis components against Porsche 911 (992) exterior body panels & tires!
    let mut car_body_fit_clashes = 0usize;
    if let Ok(ext_bodies) = crate::porsche911::build_porsche911_exterior_bodies() {
        let mut fit_asm = AssemblyGraph::default();
        let mut nid = 0usize;
        for ch_part in &asm.parts {
            let mut p = ch_part.clone();
            p.id = nid;
            p.is_grounded = true;
            fit_asm.add_part(p);
            nid += 1;
        }
        for (bname, bsolid, bpose) in ext_bodies {
            fit_asm.add_part(AssemblyPartInstance {
                id: nid,
                name: bname,
                part_number: "992-EXT-BODY".into(),
                is_grounded: true,
                pose: bpose,
                local_bbox_min: bsolid.bbox_min,
                local_bbox_max: bsolid.bbox_max,
                local_triangles: solid_local_triangles(&bsolid),
            });
            nid += 1;
        }
        let fit_rep = fit_asm.solve_mates(1, 1e-3);
        for (pa, pb, depth) in &fit_rep.clashes {
            car_body_fit_clashes += 1;
            notes.push(ChassisBoundaryNote {
                component: format!("{} <-> {}", pa, pb),
                category: "Car-Body Fit Clearance".into(),
                severity: "WARN".into(),
                detail: format!("Cross-interference with Porsche 911 exterior body: {:.2} mm", depth),
            });
        }
    }

    // Export Unified AP242 RGB Assembly STEP from the SOLVED poses (never the seeds).
    let instance_specs: Vec<SolvedInstanceSpec<'_>> = placements
        .iter()
        .map(|(inst_name, pn, _, _)| SolvedInstanceSpec {
            instance_name: inst_name.as_str(),
            part_number: pn,
            solid: &master_map[*pn].solid,
            rgb: Some(chassis_rgb(pn)),
        })
        .collect();
    let (step_instances, pose_export_audit) = step_instances_from_solved_poses(&asm, &input_poses, &instance_specs)?;
    if !pose_export_audit.is_exact() {
        return Err(format!(
            "992 chassis STEP pose export does not reconstruct the solved poses: {:?}",
            pose_export_audit
        ));
    }

    // Refresh the per-part export records and the overall envelope from the solved poses.
    let mut ov_min = [f64::INFINITY; 3];
    let mut ov_max = [f64::NEG_INFINITY; 3];
    for (idx, rec) in part_records.iter_mut().enumerate() {
        rec.translation_mm = step_instances[idx].translation_mm;
        rec.rotation_deg = step_instances[idx].rotation_deg;
        let m = master_map[rec.part_number.as_str()];
        for cx in [m.solid.bbox_min[0], m.solid.bbox_max[0]] {
            for cy in [m.solid.bbox_min[1], m.solid.bbox_max[1]] {
                for cz in [m.solid.bbox_min[2], m.solid.bbox_max[2]] {
                    let wp = asm.parts[idx].pose.transform_point(&Point3::new(cx, cy, cz));
                    for k in 0..3 {
                        ov_min[k] = ov_min[k].min(wp[k]);
                        ov_max[k] = ov_max[k].max(wp[k]);
                    }
                }
            }
        }
    }

    let mut asm_writer = StepPart21Writer::new(true);
    let unified_stp = asm_writer.compile_assembly_to_stp_string("PORSCHE_992_CHASSIS_SUSPENSION", &step_instances);
    let unified_step_bytes = unified_stp.len();
    fs::write(
        out_dir.join("Chassis_Suspension_Unified_Assembly.stp"),
        unified_stp.as_bytes(),
    )
    .map_err(|e| format!("write unified chassis stp: {}", e))?;

    notes.push(ChassisBoundaryNote {
        component: "Front/Rear Multi-Axis Uprights & Forged Arms".into(),
        category: "Exact B-Rep vs Multi-Axis BSP".into(),
        severity: "INFO".into(),
        detail: format!(
            "Built {}/{} master parts with exact analytical/NURBS B-Rep; multi-axis upright castings (5+ skewed bores + I-beam pockets) evaluate watertight BSP solids pending multi-face cyl trim.",
            exact_brep_parts,
            masters.len()
        ),
    });

    let report = ChassisBuildReport {
        chassis_spec: "992 Carrera Platform Chassis & Suspension (MacPherson Front + 5-Link Rear, EPS Rack, Coilovers & CNC YBC Sway Bars)".into(),
        spec: *spec,
        wheelbase_mm: spec.wheelbase_mm,
        front_track_mm: spec.track_front_mm,
        rear_track_mm: spec.track_rear_mm,
        total_components: part_records.len(),
        unique_step_files: masters.len(),
        all_watertight: all_wt,
        exact_brep_parts,
        total_volume_mm3: total_vol,
        overall_bbox_min_mm: ov_min,
        overall_bbox_max_mm: ov_max,
        mate_report,
        mate_converged,
        mate_iterations,
        mate_max_residual_mm,
        dof_remaining,
        over_constrained,
        jounce_kinematic_clashes,
        jounce_min_clearance_mm: jounce_sweep.min_clearance_mm,
        jounce_sweep,
        steer_kinematic_clashes,
        car_body_fit_clashes,
        pose_export_audit,
        bom,
        parts: part_records,
        boundary_findings: notes,
        unified_step_bytes,
    };

    let json_out = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("chassis_assembly_manifest.json"), json_out)
        .map_err(|e| format!("write chassis manifest: {}", e))?;

    Ok(report)
}

/// Fast regression harness for the watertightness invariant of the BSP boolean chain.
///
/// Every `k_bool` step is audited in `#[cfg(test)]` builds; the tests below assert that no
/// intermediate boolean result and no final chassis part is a non-manifold triangle mesh.
/// This is the executable replacement for the `Watertight warning` eprintln: a build step that
/// leaks open triangle edges now fails `cargo test -p aether-app` instead of printing a warning.
#[cfg(test)]
mod watertight_regression {
    use super::*;
    use aether_kernel::brep::{diagnose_triangle_mesh_open_edges, validate_triangle_mesh_manifold, OpenEdgeDiagnostic};
    use std::cell::RefCell;

    /// Reference volume of `18_Rear_Upright_LH` recorded in
    /// `aether_cad_capability_test_report.html` before the T9.1 kernel fix. The volume is the
    /// guard that the watertightness fix did not buy closure by deleting features.
    const REAR_UPRIGHT_LH_REFERENCE_VOLUME_MM3: f64 = 1_206_747.4;
    /// Maximum allowed volume drift against the reference (0.5 %).
    const REAR_UPRIGHT_LH_VOLUME_TOLERANCE: f64 = 0.005;

    /// Audit record of one `k_bool` boolean step.
    pub(super) struct BooleanStepAudit {
        pub tag: String,
        pub tri_boundary: usize,
        pub tri_non_manifold: usize,
        pub tri_misoriented: usize,
        pub volume_mm3: f64,
        /// Retained only for a defective step so the regression test can print per-edge detail.
        pub defective_solid: Option<BRepSolid>,
    }

    impl BooleanStepAudit {
        fn defects(&self) -> usize {
            self.tri_boundary + self.tri_non_manifold + self.tri_misoriented
        }
    }

    thread_local! {
        static BOOLEAN_STEP_TRACE: RefCell<Vec<BooleanStepAudit>> = const { RefCell::new(Vec::new()) };
    }

    /// Called from `k_bool` for every boolean step; classifies the emitted triangle mesh.
    pub(super) fn record_boolean_step(tag: &str, res: &BRepSolid) {
        let (tri_boundary, tri_non_manifold, tri_misoriented) = validate_triangle_mesh_manifold(&res.faces);
        let defective_solid = if tri_boundary + tri_non_manifold + tri_misoriented > 0 {
            Some(res.clone())
        } else {
            None
        };
        BOOLEAN_STEP_TRACE.with(|trace| {
            trace.borrow_mut().push(BooleanStepAudit {
                tag: tag.to_string(),
                tri_boundary,
                tri_non_manifold,
                tri_misoriented,
                volume_mm3: res.volume_mm3,
                defective_solid,
            });
        });
    }

    fn take_boolean_step_trace() -> Vec<BooleanStepAudit> {
        BOOLEAN_STEP_TRACE.with(|trace| std::mem::take(&mut *trace.borrow_mut()))
    }

    fn print_diagnostics(label: &str, solid: &BRepSolid) {
        let diags: Vec<OpenEdgeDiagnostic> = diagnose_triangle_mesh_open_edges(solid);
        eprintln!("{label}: {} open triangle edge(s)", diags.len());
        for d in &diags {
            eprintln!("  {d}");
        }
    }

    /// Root-cause reproducer: the rear-left upright is the only part of the chassis whose
    /// boolean chain produced open triangle edges (`tri_boundary=3`). It must be a closed
    /// 2-manifold at *every* intermediate step, not just after the final bore subtraction.
    #[test]
    fn rear_upright_lh_boolean_chain_stays_watertight() {
        let _ = take_boolean_step_trace(); // isolate this build from any other test's steps
        let solid = build_rear_upright(false, "18_Rear_Upright_LH").expect("build 18_Rear_Upright_LH");
        let trace = take_boolean_step_trace();
        assert_eq!(trace.len(), 14, "build_rear_upright must run 14 boolean steps");

        let mut failures: Vec<String> = Vec::new();
        for (idx, step) in trace.iter().enumerate() {
            if step.defects() == 0 {
                continue;
            }
            failures.push(format!(
                "step {} on '{}': tri_boundary={}, tri_non_manifold={}, tri_misoriented={}, volume={:.2} mm^3",
                idx + 1,
                step.tag,
                step.tri_boundary,
                step.tri_non_manifold,
                step.tri_misoriented,
                step.volume_mm3
            ));
            if let Some(bad) = &step.defective_solid {
                print_diagnostics(&format!("intermediate step {} on '{}'", idx + 1, step.tag), bad);
            }
        }
        assert!(
            failures.is_empty(),
            "18_Rear_Upright_LH produced non-manifold intermediate solids:\n{}",
            failures.join("\n")
        );

        let (tri_boundary, tri_non_manifold, tri_misoriented) = validate_triangle_mesh_manifold(&solid.faces);
        if tri_boundary + tri_non_manifold + tri_misoriented > 0 {
            print_diagnostics("18_Rear_Upright_LH final solid", &solid);
        }
        assert_eq!(
            (tri_boundary, tri_non_manifold, tri_misoriented),
            (0, 0, 0),
            "18_Rear_Upright_LH final solid must be a closed 2-manifold"
        );
        assert!(solid.is_watertight, "18_Rear_Upright_LH final solid must be watertight");

        let drift =
            (solid.volume_mm3 - REAR_UPRIGHT_LH_REFERENCE_VOLUME_MM3).abs() / REAR_UPRIGHT_LH_REFERENCE_VOLUME_MM3;
        eprintln!(
            "18_Rear_Upright_LH: {} faces, {} verts, volume={:.4} mm^3 (reference {:.1}, drift {:.4}%), watertight={}",
            solid.faces.len(),
            solid.vertices.len(),
            solid.volume_mm3,
            REAR_UPRIGHT_LH_REFERENCE_VOLUME_MM3,
            drift * 100.0,
            solid.is_watertight
        );
        assert!(
            drift < REAR_UPRIGHT_LH_VOLUME_TOLERANCE,
            "18_Rear_Upright_LH volume drifted {:.3}% from the {:.1} mm^3 reference (got {:.1} mm^3); \
             a watertightness fix must not delete features",
            drift * 100.0,
            REAR_UPRIGHT_LH_REFERENCE_VOLUME_MM3,
            solid.volume_mm3
        );
    }

    /// The build report must fail (not warn) on a non-watertight part, and the finding detail must
    /// come from the kernel open-edge diagnostics so the offending geometry is identifiable.
    #[test]
    fn non_watertight_part_is_reported_as_error_not_warning() {
        let intact = make_box_brep(10.0, 20.0, 30.0, "T9.1_cube_ok");
        assert!(intact.is_watertight);
        assert!(diagnose_triangle_mesh_open_edges(&intact).is_empty());

        let mut holed = make_box_brep(10.0, 20.0, 30.0, "T9.1_cube_holed");
        holed.faces[0].triangles.remove(0);
        holed.is_watertight = false;

        let note = watertight_finding("T9.1_cube_holed.stp", &holed);
        assert_eq!(note.category, "Watertightness");
        assert_eq!(note.severity, WATERTIGHT_SEVERITY);
        assert!(note.is_error(), "a non-watertight part must not be a WARN finding");
        assert_eq!(note.component, "T9.1_cube_holed.stp");
        assert!(
            note.detail.contains("3 open edge"),
            "finding detail must carry the open-edge count, got: {}",
            note.detail
        );
        assert!(
            note.detail.contains("boundary edge"),
            "finding detail must carry the first open-edge diagnostic, got: {}",
            note.detail
        );

        // The pre-fix advisory severity must no longer be considered an error.
        let advisory = ChassisBoundaryNote {
            component: "x.stp".into(),
            category: "Watertightness".into(),
            severity: "WARN".into(),
            detail: String::new(),
        };
        assert!(!advisory.is_error());
    }
}
