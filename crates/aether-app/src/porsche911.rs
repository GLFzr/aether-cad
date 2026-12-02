use crate::pose_export::{step_instances_from_solved_poses, PoseExportAudit, SolvedInstanceSpec};
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, BomItem, MateConstraint, MateSolveReport};
use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::brep::{boolean_brep_fast, make_box_brep, make_cylinder_brep, BRepSolid};
use aether_kernel::class_a_surf::{exact_thicken_sheet_to_solid, GsdSurfaceSheet};
use aether_kernel::exact_features::{
    loft_sections_brep, revolve_profile_brep, sweep_profile_brep, translate_brep_solid,
};
use aether_kernel::healing::{apply_chamfer_geometry, apply_fillet_with_self_healing};
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::step_io::StepPart21Writer;
use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PorschePartExportRecord {
    pub instance_name: String,
    pub part_number: String,
    pub step_file: String,
    pub translation_mm: [f64; 3],
    pub rotation_deg: [f64; 3],
    pub volume_mm3: f64,
    pub bbox_min_mm: [f64; 3],
    pub bbox_max_mm: [f64; 3],
    pub vertex_count: usize,
    pub face_count: usize,
    pub is_watertight: bool,
    pub step_bytes: usize,
    pub build_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PorscheModelingIssue {
    pub component: String,
    pub category: String,
    pub severity: String,
    pub detail: String,
}

/// Parametric packaging spec for the 992 Carrera assembly.
///
/// **Level 1 — packaging** (moves occurrence groups): the three original
/// parameters are threaded into the occurrence placement layer.
/// `wheelbase_mm` moves the rear axle (and every rear-mounted occurrence derived
/// from it), `track_mm` sets the front hub |Y| (the rear axle is built 10 mm
/// narrower, matching the staggered 992 track), and `ride_height_mm` raises /
/// lowers every body-mounted occurrence relative to the wheel/brake corner group
/// while the tyres stay on the ground plane.
///
/// **Level 2 — wheel-end / brake engineering parameters** (change the solids):
/// * `front_tyre_radius_mm` / `rear_tyre_radius_mm` set the tyre outer radius, the
///   matching wheel-centre Z (so the tyres still roll on the Z = 0 ground plane)
///   and the front/rear wheel-arch trim radius of the body-in-white panels.
/// * `front_tyre_width_mm` / `rear_tyre_width_mm` set the tyre section width.
/// * `brake_rotor_thickness_mm` sets the vented disc thickness (the caliper slot is
///   sized around it) and `brake_rotor_drill_count` /
///   `brake_rotor_drill_radius_mm` set the cross-drilled cooling pattern.
///
/// Default values reproduce the as-built 992 masters bit-for-bit (asserted by the
/// `spec_parameterization_eval` regression tests).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PorscheSpec {
    pub wheelbase_mm: f64,
    pub track_mm: f64,
    pub ride_height_mm: f64,
    pub front_tyre_radius_mm: f64,
    pub rear_tyre_radius_mm: f64,
    pub front_tyre_width_mm: f64,
    pub rear_tyre_width_mm: f64,
    pub brake_rotor_thickness_mm: f64,
    pub brake_rotor_drill_count: usize,
    pub brake_rotor_drill_radius_mm: f64,
}

impl Default for PorscheSpec {
    fn default() -> Self {
        Self {
            wheelbase_mm: 2450.0,
            track_mm: 1580.0,
            ride_height_mm: Self::NOMINAL_RIDE_HEIGHT_MM,
            front_tyre_radius_mm: 340.0,
            rear_tyre_radius_mm: 355.0,
            front_tyre_width_mm: 245.0,
            rear_tyre_width_mm: 305.0,
            brake_rotor_thickness_mm: 28.0,
            brake_rotor_drill_count: 10,
            brake_rotor_drill_radius_mm: 8.0,
        }
    }
}

impl PorscheSpec {
    /// Front axle X of the GSD master body (fixed by the monocoque / front bulkhead).
    pub const FRONT_AXLE_X_MM: f64 = 1020.0;
    /// Ride height of the as-built master body (sill bottom at Z = 125 mm).
    pub const NOMINAL_RIDE_HEIGHT_MM: f64 = 125.0;
    /// Rear axle track narrowing versus the front track (staggered 992 axles).
    pub const REAR_TRACK_NARROWING_MM: f64 = 10.0;
    /// Front tyre Z centre at the nominal spec: tyre radius 340 mm rolling on the
    /// Z = 0 ground plane. Superseded by [`PorscheSpec::front_wheel_z_mm`].
    pub const FRONT_WHEEL_Z_MM: f64 = 340.0;
    /// Rear tyre Z centre at the nominal spec: tyre radius 355 mm rolling on the
    /// Z = 0 ground plane. Superseded by [`PorscheSpec::rear_wheel_z_mm`].
    pub const REAR_WHEEL_Z_MM: f64 = 355.0;
    /// Tyre bead (rim seat) radius of the 20" front rim.
    pub const FRONT_TYRE_BEAD_RADIUS_MM: f64 = 254.0;
    /// Tyre bead (rim seat) radius of the 21" rear rim.
    pub const REAR_TYRE_BEAD_RADIUS_MM: f64 = 267.0;
    /// Rim/tyre radial gap kept in the wheel-arch trim (nominal front 378 - 340).
    pub const FRONT_ARCH_CLEARANCE_MM: f64 = 38.0;
    /// Rim/tyre radial gap kept in the rear wheel-arch trim (nominal 392 - 355).
    pub const REAR_ARCH_CLEARANCE_MM: f64 = 37.0;
    /// Minimum tyre section height (outer radius - bead radius).
    pub const MIN_TYRE_SECTION_MM: f64 = 12.0;
    /// Width of the caliper rotor slot the disc must still pass through.
    pub const CALIPER_ROTOR_SLOT_MM: f64 = 36.0;
    /// Minimum axial air gap between a brake disc face and the caliper slot wall.
    pub const CALIPER_SLOT_MIN_GAP_MM: f64 = 3.0;
    /// Radial centre of the cross-drilled rotor cooling holes.
    pub const ROTOR_DRILL_CIRCLE_MM: f64 = 135.0;
    /// Rotor hat bore radius / outer radius (the drill pattern must stay between them).
    pub const ROTOR_BORE_RADIUS_MM: f64 = 44.0;
    pub const ROTOR_OUTER_RADIUS_MM: f64 = 188.0;
    /// Radial web left between a cooling hole and the rotor bore / outer edge.
    pub const ROTOR_DRILL_WEB_MM: f64 = 6.0;
    /// Minimum circumferential ligament between two adjacent cooling holes.
    pub const ROTOR_DRILL_LIGAMENT_MM: f64 = 3.0;

    pub fn rear_axle_x_mm(&self) -> f64 {
        Self::FRONT_AXLE_X_MM + self.wheelbase_mm
    }

    pub fn front_hub_y_mm(&self) -> f64 {
        0.5 * self.track_mm
    }

    pub fn rear_hub_y_mm(&self) -> f64 {
        0.5 * self.track_mm - 0.5 * Self::REAR_TRACK_NARROWING_MM
    }

    /// Z offset applied to body-mounted occurrences for a non-nominal ride height.
    pub fn body_height_offset_mm(&self) -> f64 {
        self.ride_height_mm - Self::NOMINAL_RIDE_HEIGHT_MM
    }

    /// Front wheel-centre Z: the tyre rolls on the Z = 0 ground plane.
    pub fn front_wheel_z_mm(&self) -> f64 {
        self.front_tyre_radius_mm
    }

    /// Rear wheel-centre Z: the tyre rolls on the Z = 0 ground plane.
    pub fn rear_wheel_z_mm(&self) -> f64 {
        self.rear_tyre_radius_mm
    }

    /// Front wheel-arch trim radius on the fender / monocoque panels.
    pub fn front_arch_radius_mm(&self) -> f64 {
        self.front_tyre_radius_mm + Self::FRONT_ARCH_CLEARANCE_MM
    }

    /// Rear wheel-arch trim radius on the rear-quarter panel.
    pub fn rear_arch_radius_mm(&self) -> f64 {
        self.rear_tyre_radius_mm + Self::REAR_ARCH_CLEARANCE_MM
    }

    /// Half of the vented brake disc thickness (the revolve profile uses +/- this).
    pub fn brake_rotor_half_thickness_mm(&self) -> f64 {
        0.5 * self.brake_rotor_thickness_mm
    }

    /// Validate the spec before any geometry is built.
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("wheelbase_mm", self.wheelbase_mm),
            ("track_mm", self.track_mm),
            ("ride_height_mm", self.ride_height_mm),
            ("front_tyre_radius_mm", self.front_tyre_radius_mm),
            ("rear_tyre_radius_mm", self.rear_tyre_radius_mm),
            ("front_tyre_width_mm", self.front_tyre_width_mm),
            ("rear_tyre_width_mm", self.rear_tyre_width_mm),
            ("brake_rotor_thickness_mm", self.brake_rotor_thickness_mm),
            ("brake_rotor_drill_radius_mm", self.brake_rotor_drill_radius_mm),
        ] {
            if !value.is_finite() {
                return Err(format!("invalid PorscheSpec.{name}: {value} is not finite"));
            }
        }
        if !(1200.0..=3600.0).contains(&self.wheelbase_mm) {
            return Err(format!(
                "invalid PorscheSpec.wheelbase_mm={:.1} (supported 1200..3600 mm)",
                self.wheelbase_mm
            ));
        }
        if !(800.0..=2200.0).contains(&self.track_mm) {
            return Err(format!(
                "invalid PorscheSpec.track_mm={:.1} (supported 800..2200 mm)",
                self.track_mm
            ));
        }
        if !(60.0..=300.0).contains(&self.ride_height_mm) {
            return Err(format!(
                "invalid PorscheSpec.ride_height_mm={:.1} (supported 60..300 mm)",
                self.ride_height_mm
            ));
        }
        for (name, radius, bead) in [
            (
                "front_tyre_radius_mm",
                self.front_tyre_radius_mm,
                Self::FRONT_TYRE_BEAD_RADIUS_MM,
            ),
            (
                "rear_tyre_radius_mm",
                self.rear_tyre_radius_mm,
                Self::REAR_TYRE_BEAD_RADIUS_MM,
            ),
        ] {
            let min_radius = bead + Self::MIN_TYRE_SECTION_MM;
            if !(min_radius..=600.0).contains(&radius) {
                return Err(format!(
                    "invalid PorscheSpec.{name}={radius:.1}: a tyre on a {bead:.0} mm bead needs at least a {:.0} mm section, so radius is in {min_radius:.1}..600 mm",
                    Self::MIN_TYRE_SECTION_MM
                ));
            }
        }
        for (name, width) in [
            ("front_tyre_width_mm", self.front_tyre_width_mm),
            ("rear_tyre_width_mm", self.rear_tyre_width_mm),
        ] {
            if !(120.0..=450.0).contains(&width) {
                return Err(format!("invalid PorscheSpec.{name}={width:.1} (supported 120..450 mm)"));
            }
        }
        let max_rotor_t = Self::CALIPER_ROTOR_SLOT_MM - 2.0 * Self::CALIPER_SLOT_MIN_GAP_MM;
        if !(10.0..=max_rotor_t).contains(&self.brake_rotor_thickness_mm) {
            return Err(format!(
                "invalid PorscheSpec.brake_rotor_thickness_mm={:.1}: the disc must fit the {:.0} mm caliper slot with a {:.0} mm air gap each side, so thickness is in 10..{max_rotor_t:.1} mm",
                self.brake_rotor_thickness_mm,
                Self::CALIPER_ROTOR_SLOT_MM,
                Self::CALIPER_SLOT_MIN_GAP_MM
            ));
        }
        if !(4..=20).contains(&self.brake_rotor_drill_count) {
            return Err(format!(
                "invalid PorscheSpec.brake_rotor_drill_count={} (supported 4..=20 holes)",
                self.brake_rotor_drill_count
            ));
        }
        // A cooling hole must not break through the rotor bore or its outer edge.
        let max_drill_r = Self::ROTOR_DRILL_CIRCLE_MM - Self::ROTOR_BORE_RADIUS_MM - Self::ROTOR_DRILL_WEB_MM;
        let outer_limit = Self::ROTOR_OUTER_RADIUS_MM - Self::ROTOR_DRILL_CIRCLE_MM - Self::ROTOR_DRILL_WEB_MM;
        let max_drill_r = max_drill_r.min(outer_limit);
        if !(1.0..=max_drill_r).contains(&self.brake_rotor_drill_radius_mm) {
            return Err(format!(
                "invalid PorscheSpec.brake_rotor_drill_radius_mm={:.2}: a hole on the {:.0} mm drill circle must leave a {:.0} mm web to the {:.0} mm bore and the {:.0} mm outer edge, so radius is in 1..{max_drill_r:.1} mm",
                self.brake_rotor_drill_radius_mm,
                Self::ROTOR_DRILL_CIRCLE_MM,
                Self::ROTOR_DRILL_WEB_MM,
                Self::ROTOR_BORE_RADIUS_MM,
                Self::ROTOR_OUTER_RADIUS_MM
            ));
        }
        // Adjacent cooling holes must not merge into a slot.
        let arc_pitch = std::f64::consts::TAU * Self::ROTOR_DRILL_CIRCLE_MM / (self.brake_rotor_drill_count as f64);
        let required = 2.0 * self.brake_rotor_drill_radius_mm + Self::ROTOR_DRILL_LIGAMENT_MM;
        if arc_pitch <= required {
            return Err(format!(
                "invalid PorscheSpec.brake_rotor_drill_count={} with drill radius {:.2}: {:.2} mm circumferential pitch < {:.2} mm = 2r + ligament, adjacent holes would merge",
                self.brake_rotor_drill_count, self.brake_rotor_drill_radius_mm, arc_pitch, required
            ));
        }
        Ok(())
    }
}

/// One occurrence of the Porsche 992 assembly placement table.
#[derive(Debug, Clone, PartialEq)]
pub struct PorschePlacement {
    pub instance_name: String,
    pub part_number: &'static str,
    pub translation_mm: [f64; 3],
    pub rotation_deg: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Porsche911BuildReport {
    pub vehicle_spec: String,
    pub spec: PorscheSpec,
    pub total_components: usize,
    pub unique_step_files: usize,
    pub all_watertight: bool,
    pub total_volume_mm3: f64,
    pub overall_bbox_min_mm: [f64; 3],
    pub overall_bbox_max_mm: [f64; 3],
    pub mate_report: MateSolveReport,
    pub mate_converged: bool,
    pub mate_iterations: usize,
    pub mate_max_residual_mm: f64,
    pub dof_remaining: isize,
    pub over_constrained: bool,
    pub pose_export_audit: PoseExportAudit,
    pub bom: Vec<BomItem>,
    pub parts: Vec<PorschePartExportRecord>,
    pub observed_limitations: Vec<PorscheModelingIssue>,
    #[serde(default)]
    pub unified_step_bytes: usize,
}

fn part_rgb(pn: &str) -> [f64; 3] {
    match pn {
        "992-CHS-001" | "992-ENG-F6" => [0.32, 0.35, 0.39], // Gunmetal Chassis / Flat-6 Engine
        "992-CAB-008" | "992-INT-SET23" => [0.12, 0.15, 0.19], // Smoked Tinted Glass / Carbon Buckets
        "992-TIR-F20" | "992-TIR-R21" => [0.09, 0.10, 0.11], // Satin Michelin Rubber
        "992-RIM-F20" | "992-RIM-R21" | "992-EXH-014" | "992-BRK-ROT20" => [0.68, 0.71, 0.74], // Forged Alloy / Inconel
        "992-BRK-CAL21" => [0.85, 0.11, 0.11],              // Guards Red 6-Piston Calipers
        "992-RLB-013" => [0.90, 0.07, 0.17],                // Ruby LED Lightbar
        "992-HDL-012" => [0.86, 0.92, 0.99],                // Matrix PDLS+ Headlight Bezels
        _ => [0.76, 0.78, 0.82],                            // GT Silver Metallic Exterior
    }
}

fn solid_local_triangles(solid: &BRepSolid) -> Vec<[[f64; 3]; 3]> {
    let mut out = Vec::new();
    for f in &solid.faces {
        for tri in &f.triangles {
            out.push([solid.vertices[tri[0]], solid.vertices[tri[1]], solid.vertices[tri[2]]]);
        }
    }
    out
}

#[derive(Clone)]
struct BuiltMasterPart {
    part_number: String,
    file_name: String,
    solid: BRepSolid,
    build_ms: f64,
}

fn make_translated_box(dx: f64, dy: f64, dz: f64, delta: [f64; 3], tag: &str) -> Result<BRepSolid, String> {
    let b = make_box_brep(dx, dy, dz, tag);
    Ok(translate_brep_solid(&b, delta, tag))
}

fn k_boolean(base: BRepSolid, tool: BRepSolid, op: ConstructiveOpKind, tag: &str) -> Result<BRepSolid, String> {
    let v_before = base.volume_mm3;
    let (res, _) = boolean_brep_fast(&base, &tool, op, tag, false)?;
    let dv = res.volume_mm3 - v_before;
    if op == ConstructiveOpKind::BooleanSubtract {
        if dv.abs() < 1e-3 {
            return Err(format!("ERR_NO_OP_BOOLEAN on '{}': |dV|={:.6} mm^3", tag, dv.abs()));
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

/// Sample a sculpted half-arch cross-section along global `x_pos` for the wrap-around 992 Rear Wide-Body Quarter.
fn sample_rear_quarter_arch(
    x_pos: f64,
    half_w_sill: f64,
    half_w_hip: f64,
    half_w_shoulder: f64,
    z_sill: f64,
    z_hip: f64,
    z_shoulder: f64,
    z_deck_center: f64,
) -> Vec<[f64; 3]> {
    // Open C-arch from Left Rocker (-Y) -> Left Hip -> Left Shoulder -> Center Engine Deck -> Right Shoulder -> Right Hip -> Right Rocker (+Y)
    vec![
        [x_pos, -half_w_sill, z_sill],
        [x_pos, -half_w_hip, z_hip * 0.62 + z_sill * 0.38],
        [x_pos, -half_w_hip * 0.99, z_hip],
        [x_pos, -half_w_shoulder, z_shoulder],
        [x_pos, -half_w_shoulder * 0.45, z_deck_center + 6.0],
        [x_pos, 0.0, z_deck_center],
        [x_pos, half_w_shoulder * 0.45, z_deck_center + 6.0],
        [x_pos, half_w_shoulder, z_shoulder],
        [x_pos, half_w_hip * 0.99, z_hip],
        [x_pos, half_w_hip, z_hip * 0.62 + z_sill * 0.38],
        [x_pos, half_w_sill, z_sill],
    ]
}

/// Sample wrap-around U-station for sculpted Front Bumper Fascia (Left Corner -> Center Nose -> Right Corner).
fn sample_front_bumper_wrap(z_pos: f64, x_nose: f64, x_corner: f64, half_w: f64) -> Vec<[f64; 3]> {
    let n = 11usize;
    (0..n)
        .map(|k| {
            let s = (k as f64 / (n - 1) as f64) * 2.0 - 1.0; // -1 .. +1
            let theta = s * (std::f64::consts::FRAC_PI_2 * 0.95);
            let y = half_w * theta.sin();
            let x = x_nose + (x_corner - x_nose) * (1.0 - theta.cos());
            [x, y, z_pos]
        })
        .collect()
}

/// Build the 23 Porsche 911 master B-Rep parts (without writing STEP files) for assembly or chassis fit-checking.
fn build_porsche911_masters(
    _issues: &mut Vec<PorscheModelingIssue>,
    spec: &PorscheSpec,
) -> Result<Vec<BuiltMasterPart>, String> {
    let mut masters: Vec<BuiltMasterPart> = Vec::new();

    // =========================================================================
    // 1. CHASSIS MONOCOQUE FLOORPAN (WAIST-NARROWED AT AXLES FOR ZERO TIRE CLASH)
    // =========================================================================
    let t0 = Instant::now();
    // Main floorplan narrower than inner tire faces (tires stay |Y| >= 632.5 -> floor |Y| <= 560)
    let mut chassis = make_translated_box(3660.0, 1120.0, 46.0, [480.0, -560.0, 120.0], "Chassis_Floor")?;
    let tunnel = make_translated_box(1950.0, 190.0, 120.0, [1360.0, -95.0, 160.0], "Central_Tunnel")?;
    chassis = k_boolean(chassis, tunnel, ConstructiveOpKind::BooleanUnion, "Chassis_Tunnel")?;
    for (x_off, dz, name) in [(1320.0, 150.0, "Front_Firewall"), (3050.0, 175.0, "Rear_Bulkhead")] {
        let bh = make_translated_box(85.0, 1100.0, dz, [x_off, -550.0, 162.0], name)?;
        chassis = k_boolean(chassis, bh, ConstructiveOpKind::BooleanUnion, name)?;
    }
    chassis = apply_chamfer_geometry(
        &chassis,
        &SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::And(vec![
                SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
                SemanticPredicateContract::AxisExtreme {
                    axis: [0.0, 0.0, -1.0],
                    top_k: 4,
                },
            ]),
        },
        10.0,
        "Chassis_Chamfer",
    )?;
    chassis.name = "01_Chassis_Monocoque".into();
    masters.push(BuiltMasterPart {
        part_number: "992-CHS-001".into(),
        file_name: "01_Chassis_Monocoque.stp".into(),
        solid: chassis,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 2. GSD GORDON SCULPTED FRONT BUMPER APRON (TRIMMED AT INTAKES, EXACT NURBS)
    // =========================================================================
    let t0 = Instant::now();
    // Vertical V-sections along wrap-around nose -> slanted aero apron
    let bumper_u_secs = vec![
        sample_front_bumper_wrap(120.0, 5.0, 482.0, 825.0),
        sample_front_bumper_wrap(210.0, 0.0, 484.0, 855.0),
        sample_front_bumper_wrap(335.0, 35.0, 486.0, 865.0),
        sample_front_bumper_wrap(455.0, 145.0, 486.0, 855.0),
        sample_front_bumper_wrap(520.0, 225.0, 486.0, 820.0),
    ];
    let nose_center_guide = vec![
        [5.0, 0.0, 120.0],
        [-8.0, 0.0, 210.0],
        [30.0, 0.0, 335.0],
        [142.0, 0.0, 455.0],
        [225.0, 0.0, 520.0],
    ];
    let bumper_sheet =
        GsdSurfaceSheet::from_gordon_network("FrontBumperSkin", &bumper_u_secs, &[nose_center_guide], 3, 3)?
            // Symmetric radiator intake cutouts trimmed cleanly inside UV domain (smooth NURBS body preserved!)
            .trim_box_cutout([-10.0, -640.0, 165.0], [160.0, -210.0, 295.0])
            .trim_box_cutout([-10.0, 210.0, 165.0], [160.0, 640.0, 295.0]);
    let mut front_bumper = exact_thicken_sheet_to_solid(&bumper_sheet, 12.0, 20, 24, "Front_Bumper_Body")?;
    front_bumper.name = "02_Front_Bumper_Apron".into();
    masters.push(BuiltMasterPart {
        part_number: "992-BMP-F02".into(),
        file_name: "02_Front_Bumper_Apron.stp".into(),
        solid: front_bumper,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 3. GSD GORDON CONTOURED FRUNK HOOD LID (WITH 992 CENTRAL VALLEY & EXACT THICKSURFACE)
    // =========================================================================
    let t0 = Instant::now();
    let hood_u_secs = vec![
        vec![
            [250.0, -455.0, 530.0],
            [245.0, -225.0, 542.0],
            [240.0, 0.0, 536.0],
            [245.0, 225.0, 542.0],
            [250.0, 455.0, 530.0],
        ],
        vec![
            [620.0, -515.0, 642.0],
            [620.0, -255.0, 652.0],
            [620.0, 0.0, 640.0],
            [620.0, 255.0, 652.0],
            [620.0, 515.0, 642.0],
        ],
        vec![
            [1020.0, -540.0, 748.0],
            [1020.0, -270.0, 756.0],
            [1020.0, 0.0, 746.0],
            [1020.0, 270.0, 756.0],
            [1020.0, 540.0, 748.0],
        ],
        vec![
            [1380.0, -545.0, 825.0],
            [1380.0, -275.0, 832.0],
            [1380.0, 0.0, 824.0],
            [1380.0, 275.0, 832.0],
            [1380.0, 545.0, 825.0],
        ],
    ];
    let hood_spine_rail = vec![
        [240.0, 0.0, 536.0],
        [620.0, 0.0, 640.0],
        [1020.0, 0.0, 746.0],
        [1380.0, 0.0, 824.0],
    ];
    let hood_sheet = GsdSurfaceSheet::from_gordon_network("FrunkHoodSkin", &hood_u_secs, &[hood_spine_rail], 3, 3)?;
    let mut frunk_hood = exact_thicken_sheet_to_solid(&hood_sheet, 8.0, 16, 16, "Frunk_Hood_Lid")?;
    frunk_hood.name = "03_Frunk_Hood_Lid".into();
    masters.push(BuiltMasterPart {
        part_number: "992-HOD-003".into(),
        file_name: "03_Frunk_Hood_Lid.stp".into(),
        solid: frunk_hood,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 4 & 5. GSD FRONT FENDERS (FROG-EYE CANNON RIDGE + UV WHEEL-ARCH TRIM + SYMMETRY MIRROR)
    // =========================================================================
    let t0 = Instant::now();
    // Open side fender skin: U along X (485 -> 1435), V from lower sill up to hood shutline ridge (-555)
    let fender_u_secs = vec![
        vec![
            [495.0, -835.0, 145.0],
            [495.0, -865.0, 340.0],
            [495.0, -785.0, 565.0],
            [495.0, -680.0, 665.0], // Iconic frog-eye fender brow peak
            [495.0, -530.0, 610.0],
        ],
        vec![
            [790.0, -865.0, 145.0],
            [790.0, -905.0, 380.0],
            [790.0, -830.0, 645.0],
            [790.0, -715.0, 755.0],
            [790.0, -552.0, 695.0],
        ],
        vec![
            [1110.0, -865.0, 145.0],
            [1110.0, -915.0, 405.0],
            [1110.0, -845.0, 685.0],
            [1110.0, -720.0, 800.0],
            [1110.0, -560.0, 772.0],
        ],
        vec![
            [1435.0, -840.0, 155.0],
            [1435.0, -875.0, 420.0],
            [1435.0, -825.0, 725.0],
            [1435.0, -715.0, 838.0],
            [1435.0, -565.0, 828.0],
        ],
    ];
    let fender_brow_guide = vec![
        [495.0, -680.0, 665.0],
        [790.0, -715.0, 755.0],
        [1110.0, -720.0, 800.0],
        [1435.0, -715.0, 838.0],
    ];
    let fender_l_sheet =
        GsdSurfaceSheet::from_gordon_network("LeftFrontFenderSkin", &fender_u_secs, &[fender_brow_guide], 3, 3)?
            // Front wheel arch + frog-eye headlight bezel recess trimmed smoothly in NURBS UV space
            .trim_wheel_arch_cylinder(
                [1020.0, -790.0, spec.front_wheel_z_mm()],
                [0.0, 1.0, 0.0],
                spec.front_arch_radius_mm(),
                true,
            )
            .trim_wheel_arch_cylinder([555.0, -685.0, 645.0], [-0.78, 0.0, 0.62], 74.0, true);

    let fender_r_sheet = fender_l_sheet.mirror_y("RightFrontFenderSkin");
    let mut fender_l = exact_thicken_sheet_to_solid(&fender_l_sheet, 10.0, 22, 22, "04_Left_Front_Fender")?;
    fender_l.name = "04_Left_Front_Fender".into();
    let mut fender_r = exact_thicken_sheet_to_solid(&fender_r_sheet, 10.0, 22, 22, "05_Right_Front_Fender")?;
    fender_r.name = "05_Right_Front_Fender".into();
    let dt_fenders = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltMasterPart {
        part_number: "992-FND-L04".into(),
        file_name: "04_Left_Front_Fender.stp".into(),
        solid: fender_l,
        build_ms: dt_fenders * 0.5,
    });
    masters.push(BuiltMasterPart {
        part_number: "992-FND-R05".into(),
        file_name: "05_Right_Front_Fender.stp".into(),
        solid: fender_r,
        build_ms: dt_fenders * 0.5,
    });

    // =========================================================================
    // 6 & 7. GSD SCULPTED DOORS (COKE-BOTTLE WAIST SKIN + SHUTLINE GAP + MIRROR)
    // =========================================================================
    let t0 = Instant::now();
    // X = 1445 .. 2605 (10mm clean shutline gaps before fender 1435 & quarter 2615)
    let door_u_secs = vec![
        vec![
            [1445.0, -838.0, 155.0],
            [1445.0, -870.0, 415.0],
            [1445.0, -825.0, 725.0],
            [1445.0, -718.0, 835.0],
        ],
        vec![
            [1830.0, -832.0, 155.0],
            [1830.0, -860.0, 420.0],
            [1830.0, -818.0, 735.0],
            [1830.0, -708.0, 845.0],
        ],
        vec![
            [2220.0, -838.0, 155.0],
            [2220.0, -868.0, 435.0],
            [2220.0, -828.0, 755.0],
            [2220.0, -710.0, 855.0],
        ],
        vec![
            [2605.0, -855.0, 155.0],
            [2605.0, -892.0, 455.0],
            [2605.0, -850.0, 775.0],
            [2605.0, -718.0, 868.0],
        ],
    ];
    let door_belt_guide = vec![
        [1445.0, -718.0, 835.0],
        [1830.0, -708.0, 845.0],
        [2220.0, -710.0, 855.0],
        [2605.0, -718.0, 868.0],
    ];
    let door_l_sheet = GsdSurfaceSheet::from_gordon_network("LeftDoorSkin", &door_u_secs, &[door_belt_guide], 3, 3)?
        // Flush door handle pocket trim cutout
        .trim_box_cutout([2310.0, -910.0, 710.0], [2475.0, -790.0, 745.0]);
    let door_r_sheet = door_l_sheet.mirror_y("RightDoorSkin");
    let mut door_l = exact_thicken_sheet_to_solid(&door_l_sheet, 10.0, 14, 14, "06_Left_Door_Shell")?;
    door_l.name = "06_Left_Door_Shell".into();
    let mut door_r = exact_thicken_sheet_to_solid(&door_r_sheet, 10.0, 14, 14, "07_Right_Door_Shell")?;
    door_r.name = "07_Right_Door_Shell".into();
    let dt_doors = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltMasterPart {
        part_number: "992-DOR-L06".into(),
        file_name: "06_Left_Door_Shell.stp".into(),
        solid: door_l,
        build_ms: dt_doors * 0.5,
    });
    masters.push(BuiltMasterPart {
        part_number: "992-DOR-R07".into(),
        file_name: "07_Right_Door_Shell.stp".into(),
        solid: door_r,
        build_ms: dt_doors * 0.5,
    });

    // =========================================================================
    // 8. GSD CABIN GREENHOUSE & ICONIC 911 FASTBACK FLYLINE CANOPY
    // =========================================================================
    let t0 = Instant::now();
    // Open canopy dome above beltline (Z >= 840mm, clears cowl/hood/rear deck cleanly)
    let cabin_u_secs = vec![
        vec![
            [1445.0, -685.0, 860.0],
            [1445.0, -390.0, 875.0],
            [1445.0, 0.0, 882.0],
            [1445.0, 390.0, 875.0],
            [1445.0, 685.0, 860.0],
        ],
        vec![
            [1780.0, -645.0, 895.0],
            [1780.0, -520.0, 1145.0],
            [1780.0, 0.0, 1220.0],
            [1780.0, 520.0, 1145.0],
            [1780.0, 645.0, 895.0],
        ],
        vec![
            [2210.0, -635.0, 912.0],
            [2210.0, -510.0, 1230.0],
            [2210.0, 0.0, 1295.0], // Peak 992 roof height ~1300mm
            [2210.0, 510.0, 1230.0],
            [2210.0, 635.0, 912.0],
        ],
        vec![
            [2740.0, -650.0, 932.0],
            [2740.0, -515.0, 1185.0],
            [2740.0, 0.0, 1242.0],
            [2740.0, 515.0, 1185.0],
            [2740.0, 650.0, 932.0],
        ],
        vec![
            [3280.0, -665.0, 926.0],
            [3280.0, -510.0, 1055.0],
            [3280.0, 0.0, 1105.0],
            [3280.0, 510.0, 1055.0],
            [3280.0, 665.0, 926.0],
        ],
        vec![
            [3660.0, -655.0, 920.0],
            [3660.0, -450.0, 940.0],
            [3660.0, 0.0, 952.0],
            [3660.0, 450.0, 940.0],
            [3660.0, 655.0, 920.0],
        ],
    ];
    let flyline_spine = vec![
        [1445.0, 0.0, 882.0],
        [1780.0, 0.0, 1220.0],
        [2210.0, 0.0, 1295.0],
        [2740.0, 0.0, 1242.0],
        [3280.0, 0.0, 1105.0],
        [3660.0, 0.0, 952.0],
    ];
    let cabin_sheet =
        GsdSurfaceSheet::from_gordon_network("CabinFlylineCanopy", &cabin_u_secs, &[flyline_spine], 3, 3)?;
    let mut cabin = exact_thicken_sheet_to_solid(&cabin_sheet, 14.0, 20, 22, "08_Cabin_Greenhouse_Roof")?;
    cabin.name = "08_Cabin_Greenhouse_Roof".into();
    masters.push(BuiltMasterPart {
        part_number: "992-CAB-008".into(),
        file_name: "08_Cabin_Greenhouse_Roof.stp".into(),
        solid: cabin,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 9. GSD WIDE-BODY 992 REAR QUARTER HAUNCHES (1852mm WIDE + BOTH WHEEL ARCHES TRIMMED IN NURBS)
    // =========================================================================
    let t0 = Instant::now();
    // Wrap-around C-arch from X = 2620 (behind door) to X = 4230 (before rear bumper 4245)
    let rear_q_u_secs = vec![
        sample_rear_quarter_arch(2620.0, 862.0, 902.0, 725.0, 155.0, 560.0, 862.0, 850.0),
        sample_rear_quarter_arch(3060.0, 875.0, 920.0, 735.0, 155.0, 585.0, 874.0, 854.0),
        sample_rear_quarter_arch(3470.0, 880.0, 926.0, 745.0, 155.0, 610.0, 880.0, 856.0), // Full 1852mm stance at rear axle!
        sample_rear_quarter_arch(3880.0, 845.0, 895.0, 720.0, 185.0, 585.0, 854.0, 836.0),
        sample_rear_quarter_arch(4230.0, 785.0, 825.0, 675.0, 240.0, 550.0, 805.0, 795.0),
    ];
    let r_q_left_shoulder = vec![
        [2620.0, -725.0, 862.0],
        [3060.0, -735.0, 874.0],
        [3470.0, -745.0, 880.0],
        [3880.0, -720.0, 854.0],
        [4230.0, -675.0, 805.0],
    ];
    let r_q_right_shoulder: Vec<[f64; 3]> = r_q_left_shoulder.iter().map(|p| [p[0], -p[1], p[2]]).collect();

    let rear_q_sheet = GsdSurfaceSheet::from_gordon_network(
        "RearQuarterWideBodySkin",
        &rear_q_u_secs,
        &[r_q_left_shoulder, r_q_right_shoulder],
        3,
        3,
    )?
    // Symmetric cylinder trim cuts BOTH left & right rear wheel arches cleanly without touching upper Z>840 deck!
    .trim_wheel_arch_cylinder(
        [3470.0, 0.0, spec.rear_wheel_z_mm()],
        [0.0, 1.0, 0.0],
        spec.rear_arch_radius_mm(),
        true,
    );

    let mut rear_q = exact_thicken_sheet_to_solid(&rear_q_sheet, 12.0, 24, 28, "09_Rear_Quarter_Body_Shell")?;
    rear_q.name = "09_Rear_Quarter_Body_Shell".into();
    masters.push(BuiltMasterPart {
        part_number: "992-RQT-009".into(),
        file_name: "09_Rear_Quarter_Body_Shell.stp".into(),
        solid: rear_q,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 10. GSD SCULPTED REAR BUMPER & LOWER VALENCE DIFFUSER SHELL
    // =========================================================================
    let t0 = Instant::now();
    // Wrap-around rear tail fascia (X = 4245 .. 4520) clearing rear quarter cleanly (+15mm)
    let r_bmp_u_secs = vec![
        sample_front_bumper_wrap(205.0, 4445.0, 4245.0, 745.0),
        sample_front_bumper_wrap(355.0, 4505.0, 4245.0, 795.0),
        sample_front_bumper_wrap(555.0, 4520.0, 4245.0, 805.0),
        sample_front_bumper_wrap(745.0, 4485.0, 4245.0, 775.0),
    ];
    let r_bmp_center = vec![
        [4445.0, 0.0, 205.0],
        [4505.0, 0.0, 355.0],
        [4520.0, 0.0, 555.0],
        [4485.0, 0.0, 745.0],
    ];
    let r_bmp_sheet =
        GsdSurfaceSheet::from_gordon_network("RearBumperValenceSkin", &r_bmp_u_secs, &[r_bmp_center], 3, 3)?
            // Clean trimmed twin sport exhaust exit ports inside rear valence
            .trim_wheel_arch_cylinder([4350.0, -370.0, 265.0], [1.0, 0.0, 0.0], 72.0, true)
            .trim_wheel_arch_cylinder([4350.0, 370.0, 265.0], [1.0, 0.0, 0.0], 72.0, true);
    let mut rear_bumper = exact_thicken_sheet_to_solid(&r_bmp_sheet, 12.0, 20, 22, "10_Rear_Bumper_Diffuser")?;
    rear_bumper.name = "10_Rear_Bumper_Diffuser".into();
    masters.push(BuiltMasterPart {
        part_number: "992-BMP-R10".into(),
        file_name: "10_Rear_Bumper_Diffuser.stp".into(),
        solid: rear_bumper,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 11. GSD ACTIVE REAR SPOILER AIRFOIL WING (CAMBERED NURBS FOIL)
    // =========================================================================
    let t0 = Instant::now();
    // Cambered single open airfoil sheet -> thickened cleanly via NURBS ThickSurface
    let wing_u_secs = vec![
        vec![
            [0.0, -710.0, 0.0],
            [95.0, -710.0, 14.0],
            [195.0, -710.0, 12.0],
            [265.0, -710.0, 0.0],
        ],
        vec![
            [-28.0, -355.0, 8.0],
            [90.0, -355.0, 26.0],
            [205.0, -355.0, 22.0],
            [285.0, -355.0, 6.0],
        ],
        vec![
            [-38.0, 0.0, 12.0],
            [88.0, 0.0, 32.0],
            [210.0, 0.0, 26.0],
            [295.0, 0.0, 8.0],
        ],
        vec![
            [-28.0, 355.0, 8.0],
            [90.0, 355.0, 26.0],
            [205.0, 355.0, 22.0],
            [285.0, 355.0, 6.0],
        ],
        vec![
            [0.0, 710.0, 0.0],
            [95.0, 710.0, 14.0],
            [195.0, 710.0, 12.0],
            [265.0, 710.0, 0.0],
        ],
    ];
    let wing_sheet = GsdSurfaceSheet::from_loft_sections("ActiveRearWing", &wing_u_secs, 3, 3)?;
    let mut spoiler = exact_thicken_sheet_to_solid(&wing_sheet, 18.0, 12, 10, "11_Active_Rear_Spoiler_Wing")?;
    spoiler.name = "11_Active_Rear_Spoiler_Wing".into();
    masters.push(BuiltMasterPart {
        part_number: "992-WNG-011".into(),
        file_name: "11_Active_Rear_Spoiler_Wing.stp".into(),
        solid: spoiler,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 12. OVAL FROG-EYE MATRIX LED HEADLIGHT POD (ANALYTICAL REVOLVE)
    // =========================================================================
    let t0 = Instant::now();
    let mut hl_pod = revolve_profile_brep(
        &[[32.0, -8.0], [64.0, -8.0], [66.0, 14.0], [56.0, 34.0], [32.0, 28.0]],
        [0.0, 0.0, 0.0],
        [-0.78, 0.0, 0.62],
        360.0,
        "Headlight_Pod",
    )?;
    hl_pod.name = "12_Headlight_Matrix_Pod".into();
    masters.push(BuiltMasterPart {
        part_number: "992-HDL-012".into(),
        file_name: "12_Headlight_Matrix_Pod.stp".into(),
        solid: hl_pod,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 13 & 14. CREASE-AWARE FULL-WIDTH REAR LED LIGHTBAR + DUAL EXHAUST TIPS
    // =========================================================================
    let t0 = Instant::now();
    let lb_secs = vec![
        vec![
            [-55.0, -710.0, 0.0],
            [0.0, -710.0, 0.0],
            [0.0, -710.0, 30.0],
            [-55.0, -710.0, 30.0],
        ],
        vec![
            [-22.0, -355.0, 0.0],
            [22.0, -355.0, 0.0],
            [22.0, -355.0, 30.0],
            [-22.0, -355.0, 30.0],
        ],
        vec![[0.0, 0.0, 0.0], [36.0, 0.0, 0.0], [36.0, 0.0, 30.0], [0.0, 0.0, 30.0]],
        vec![
            [-22.0, 355.0, 0.0],
            [22.0, 355.0, 0.0],
            [22.0, 355.0, 30.0],
            [-22.0, 355.0, 30.0],
        ],
        vec![
            [-55.0, 710.0, 0.0],
            [0.0, 710.0, 0.0],
            [0.0, 710.0, 30.0],
            [-55.0, 710.0, 30.0],
        ],
    ];
    let mut lightbar = loft_sections_brep(&lb_secs, "Rear_LED_Lightbar")?;
    lightbar.name = "13_Rear_LED_Lightbar".into();
    masters.push(BuiltMasterPart {
        part_number: "992-RLB-013".into(),
        file_name: "13_Rear_LED_Lightbar.stp".into(),
        solid: lightbar,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    let t0 = Instant::now();
    let mut exhaust = revolve_profile_brep(
        &[[44.0, 0.0], [54.0, 0.0], [54.0, 145.0], [44.0, 145.0]],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        360.0,
        "Sport_Exhaust_Tip",
    )?;
    exhaust.name = "14_Sport_Exhaust_Tip".into();
    masters.push(BuiltMasterPart {
        part_number: "992-EXH-014".into(),
        file_name: "14_Sport_Exhaust_Tip.stp".into(),
        solid: exhaust,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 15. SWEPT AERO SIDE WING MIRROR
    // =========================================================================
    let t0 = Instant::now();
    let mut mirror = sweep_profile_brep(
        &[[-40.0, -24.0], [40.0, -24.0], [48.0, 24.0], [-48.0, 24.0]],
        &[[0.0, 0.0, 0.0], [20.0, -70.0, 26.0], [60.0, -155.0, 38.0]],
        "Aero_Side_Mirror",
    )?;
    mirror.name = "15_Aero_Side_Mirror".into();
    masters.push(BuiltMasterPart {
        part_number: "992-MIR-015".into(),
        file_name: "15_Aero_Side_Mirror.stp".into(),
        solid: mirror,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 16 & 17. STAGGERED 20" FRONT & 21" REAR TIRES (EXACT ANALYTICAL REVOLVE)
    // =========================================================================
    let t0 = Instant::now();
    let (tire_f, tire_r) = build_porsche911_tyre_pair(spec)?;
    let dt_tires = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltMasterPart {
        part_number: "992-TIR-F20".into(),
        file_name: "16_Front_Tire_20in.stp".into(),
        solid: tire_f,
        build_ms: dt_tires * 0.5,
    });
    masters.push(BuiltMasterPart {
        part_number: "992-TIR-R21".into(),
        file_name: "17_Rear_Tire_21in.stp".into(),
        solid: tire_r,
        build_ms: dt_tires * 0.5,
    });

    // =========================================================================
    // 18 & 19. MULTI-SPOKE PORSCHE ALLOY RIMS (2mm CLEARANCE TO TIRE BEAD)
    // =========================================================================
    let t0 = Instant::now();
    let build_rim = |r_outer: f64, width: f64, name: &str| -> Result<BRepSolid, String> {
        let hw = width * 0.5;
        let mut rim = revolve_profile_brep(
            &[
                [r_outer - 16.0, -hw * 0.82],
                [r_outer, -hw * 0.82],
                [r_outer, hw * 0.82],
                [r_outer - 16.0, hw * 0.82],
            ],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            360.0,
            name,
        )?;
        let mut web = make_cylinder_brep(r_outer - 8.0, 36.0, [0.0, -hw * 0.65, 0.0], [0.0, 1.0, 0.0], "Rim_Web");
        let c_bore = make_cylinder_brep(36.0, 90.0, [0.0, -hw * 0.90, 0.0], [0.0, 1.0, 0.0], "Center_Bore");
        web = k_boolean(web, c_bore, ConstructiveOpKind::BooleanSubtract, "Center_Bore")?;
        for k in 0..8 {
            let ang = std::f64::consts::TAU * (k as f64 / 8.0);
            let px = 142.0 * ang.cos();
            let pz = 142.0 * ang.sin();
            let pocket = make_cylinder_brep(32.0, 90.0, [px, -hw * 0.90, pz], [0.0, 1.0, 0.0], "Spoke_Cut");
            web = k_boolean(web, pocket, ConstructiveOpKind::BooleanSubtract, "Spoke_Window")?;
        }
        rim = k_boolean(rim, web, ConstructiveOpKind::BooleanUnion, name)?;
        Ok(rim)
    };
    let mut rim_f = build_rim(251.0, 224.0, "18_Front_Alloy_Rim_20in")?;
    rim_f.name = "18_Front_Alloy_Rim_20in".into();
    let mut rim_r = build_rim(264.0, 282.0, "19_Rear_Alloy_Rim_21in")?;
    rim_r.name = "19_Rear_Alloy_Rim_21in".into();
    let dt_rims = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltMasterPart {
        part_number: "992-RIM-F20".into(),
        file_name: "18_Front_Alloy_Rim_20in.stp".into(),
        solid: rim_f,
        build_ms: dt_rims * 0.5,
    });
    masters.push(BuiltMasterPart {
        part_number: "992-RIM-R21".into(),
        file_name: "19_Rear_Alloy_Rim_21in.stp".into(),
        solid: rim_r,
        build_ms: dt_rims * 0.5,
    });

    // =========================================================================
    // 20 & 21. CROSS-DRILLED BRAKE ROTOR + CLEARANCED 6-PISTON CALIPER
    // =========================================================================
    let t0 = Instant::now();
    let mut rotor = build_porsche911_brake_rotor(spec)?;
    rotor.name = "20_Brake_Rotor_Drilled".into();
    masters.push(BuiltMasterPart {
        part_number: "992-BRK-ROT20".into(),
        file_name: "20_Brake_Rotor_Drilled.stp".into(),
        solid: rotor,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    let t0 = Instant::now();
    // Slot width 36mm centered at Y=0 straddles 28mm rotor (-14..+14) cleanly with 4mm gap each side!
    let cal = make_translated_box(155.0, 88.0, 78.0, [-77.5, -44.0, 0.0], "Brake_Caliper")?;
    let slot = make_translated_box(170.0, 36.0, 62.0, [-85.0, -18.0, -4.0], "Rotor_Slot")?;
    let slotted = k_boolean(cal, slot, ConstructiveOpKind::BooleanSubtract, "Caliper_Slot")?;
    let (mut caliper, _) = apply_fillet_with_self_healing(
        &slotted,
        &SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::And(vec![
                SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
                SemanticPredicateContract::AxisExtreme {
                    axis: [0.0, 0.0, 1.0],
                    top_k: 4,
                },
            ]),
        },
        10.0,
        "Caliper_Fillet",
    )?;
    caliper.name = "21_Brake_Caliper_6Piston".into();
    masters.push(BuiltMasterPart {
        part_number: "992-BRK-CAL21".into(),
        file_name: "21_Brake_Caliper_6Piston.stp".into(),
        solid: caliper,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // =========================================================================
    // 22 & 23. REAR FLAT-6 BOXER ENGINE BLOCK + CREASE-AWARE CARBON BUCKET SEAT
    // =========================================================================
    let t0 = Instant::now();
    let mut boxer = make_translated_box(520.0, 250.0, 240.0, [-260.0, -125.0, 0.0], "Flat6_Crankcase")?;
    for y_bank in [-270.0, 125.0] {
        let bank = make_translated_box(460.0, 145.0, 165.0, [-230.0, y_bank, 35.0], "Cylinder_Bank")?;
        boxer = k_boolean(boxer, bank, ConstructiveOpKind::BooleanUnion, "Boxer_Bank")?;
    }
    let intake = make_translated_box(400.0, 320.0, 70.0, [-200.0, -160.0, 230.0], "Boxer_Plenum")?;
    boxer = k_boolean(boxer, intake, ConstructiveOpKind::BooleanUnion, "Boxer_Intake")?;
    boxer.name = "22_Flat6_Boxer_Engine".into();
    masters.push(BuiltMasterPart {
        part_number: "992-ENG-F6".into(),
        file_name: "22_Flat6_Boxer_Engine.stp".into(),
        solid: boxer,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    let t0 = Instant::now();
    // Contoured Porsche 992 carbon-fiber bucket seat shell (bolstered cushion -> reclined lumbar -> headrest)
    let seat_u_secs = vec![
        vec![
            [0.0, -210.0, 35.0],
            [0.0, -135.0, 5.0],
            [0.0, 0.0, 0.0],
            [0.0, 135.0, 5.0],
            [0.0, 210.0, 35.0],
        ],
        vec![
            [220.0, -205.0, 45.0],
            [220.0, -135.0, 12.0],
            [220.0, 0.0, 8.0],
            [220.0, 135.0, 12.0],
            [220.0, 205.0, 45.0],
        ],
        vec![
            [420.0, -200.0, 85.0],
            [420.0, -135.0, 45.0],
            [420.0, 0.0, 40.0],
            [420.0, 135.0, 45.0],
            [420.0, 200.0, 85.0],
        ],
        vec![
            [505.0, -195.0, 310.0],
            [495.0, -125.0, 310.0],
            [490.0, 0.0, 310.0],
            [495.0, 125.0, 310.0],
            [505.0, 195.0, 310.0],
        ],
        vec![
            [580.0, -145.0, 585.0],
            [575.0, -85.0, 585.0],
            [570.0, 0.0, 585.0],
            [575.0, 85.0, 585.0],
            [580.0, 145.0, 585.0],
        ],
    ];
    let seat_sheet = GsdSurfaceSheet::from_loft_sections("CarbonBucketSeatShell", &seat_u_secs, 3, 3)?;
    let mut seat = exact_thicken_sheet_to_solid(&seat_sheet, 28.0, 18, 18, "23_Carbon_Bucket_Seat")?;
    seat.name = "23_Carbon_Bucket_Seat".into();
    masters.push(BuiltMasterPart {
        part_number: "992-INT-SET23".into(),
        file_name: "23_Carbon_Bucket_Seat.stp".into(),
        solid: seat,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    Ok(masters)
}

/// Build the staggered front/rear tyre pair (`992-TIR-F20` / `992-TIR-R21`).
///
/// The outer radius comes from [`PorscheSpec::front_tyre_radius_mm`] /
/// [`PorscheSpec::rear_tyre_radius_mm`] (the tyre still rolls on the Z = 0 ground
/// plane) and the section width from [`PorscheSpec::front_tyre_width_mm`] /
/// [`PorscheSpec::rear_tyre_width_mm`]; the bead radius stays at the 20"/21" rim seat.
pub fn build_porsche911_tyre_pair(spec: &PorscheSpec) -> Result<(BRepSolid, BRepSolid), String> {
    spec.validate()?;
    let build_tire = |r_rim: f64, r_outer: f64, width: f64, name: &str| -> Result<BRepSolid, String> {
        let hw = width * 0.5;
        let shoulder = r_outer - 18.0;
        let prof = [
            [r_rim, -hw * 0.88],
            [shoulder, -hw],
            [r_outer, -hw * 0.85],
            [r_outer, hw * 0.85],
            [shoulder, hw],
            [r_rim, hw * 0.88],
        ];
        revolve_profile_brep(&prof, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 360.0, name)
    };
    let mut tire_f = build_tire(
        PorscheSpec::FRONT_TYRE_BEAD_RADIUS_MM,
        spec.front_tyre_radius_mm,
        spec.front_tyre_width_mm,
        "16_Front_Tire_20in",
    )?;
    tire_f.name = "16_Front_Tire_20in".into();
    let mut tire_r = build_tire(
        PorscheSpec::REAR_TYRE_BEAD_RADIUS_MM,
        spec.rear_tyre_radius_mm,
        spec.rear_tyre_width_mm,
        "17_Rear_Tire_21in",
    )?;
    tire_r.name = "17_Rear_Tire_21in".into();
    Ok((tire_f, tire_r))
}

/// Build the cross-drilled vented brake rotor (`992-BRK-ROT20`).
///
/// Disc thickness comes from [`PorscheSpec::brake_rotor_thickness_mm`] and the
/// cross-drill pattern from [`PorscheSpec::brake_rotor_drill_count`] /
/// [`PorscheSpec::brake_rotor_drill_radius_mm`].
pub fn build_porsche911_brake_rotor(spec: &PorscheSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let rotor_half_t = spec.brake_rotor_half_thickness_mm();
    let mut rotor = revolve_profile_brep(
        &[
            [PorscheSpec::ROTOR_BORE_RADIUS_MM, -rotor_half_t],
            [PorscheSpec::ROTOR_OUTER_RADIUS_MM, -rotor_half_t],
            [PorscheSpec::ROTOR_OUTER_RADIUS_MM, rotor_half_t],
            [PorscheSpec::ROTOR_BORE_RADIUS_MM, rotor_half_t],
        ],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        360.0,
        "20_Brake_Rotor_Drilled",
    )?;
    for k in 0..spec.brake_rotor_drill_count {
        let ang = std::f64::consts::TAU * (k as f64 / spec.brake_rotor_drill_count as f64);
        let hole = make_cylinder_brep(
            spec.brake_rotor_drill_radius_mm,
            40.0,
            [
                PorscheSpec::ROTOR_DRILL_CIRCLE_MM * ang.cos(),
                -20.0,
                PorscheSpec::ROTOR_DRILL_CIRCLE_MM * ang.sin(),
            ],
            [0.0, 1.0, 0.0],
            "Rotor_Drill",
        );
        rotor = k_boolean(rotor, hole, ConstructiveOpKind::BooleanSubtract, "Rotor_Cool_Drill")?;
    }
    Ok(rotor)
}

/// Return world-positioned Porsche 911 exterior body panels, lights, mirrors & tires (`02..17`)
/// for real-car chassis clearance & fit verification.
pub fn build_porsche911_exterior_bodies() -> Result<Vec<(String, BRepSolid, Isometry3<f64>)>, String> {
    build_porsche911_exterior_bodies_with_spec(&PorscheSpec::default())
}

/// [`build_porsche911_exterior_bodies`] driven by an explicit [`PorscheSpec`], so the
/// tyre/arch/brake dimensions used by the fit checks follow the same parameters as the
/// exported assembly.
pub fn build_porsche911_exterior_bodies_with_spec(
    spec: &PorscheSpec,
) -> Result<Vec<(String, BRepSolid, Isometry3<f64>)>, String> {
    spec.validate()?;
    let mut dummy_issues = Vec::new();
    let masters = build_porsche911_masters(&mut dummy_issues, spec)?;
    let map: HashMap<String, &BuiltMasterPart> = masters.iter().map(|m| (m.part_number.clone(), m)).collect();
    let ext_placements: [(&str, &str, [f64; 3], [f64; 3]); 14] = [
        ("Car_Front_Bumper", "992-BMP-F02", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Frunk_Hood", "992-HOD-003", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Fender_L", "992-FND-L04", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Fender_R", "992-FND-R05", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Door_L", "992-DOR-L06", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Door_R", "992-DOR-R07", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Cabin_Roof", "992-CAB-008", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Rear_Quarter", "992-RQT-009", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Rear_Bumper", "992-BMP-R10", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("Car_Rear_Spoiler", "992-WNG-011", [4095.0, 0.0, 888.0], [0.0, 0.0, 0.0]),
        ("Car_Tire_FL", "992-TIR-F20", [1020.0, -790.0, 340.0], [0.0, 0.0, 0.0]),
        ("Car_Tire_FR", "992-TIR-F20", [1020.0, 790.0, 340.0], [0.0, 0.0, 180.0]),
        ("Car_Tire_RL", "992-TIR-R21", [3470.0, -785.0, 355.0], [0.0, 0.0, 0.0]),
        ("Car_Tire_RR", "992-TIR-R21", [3470.0, 785.0, 355.0], [0.0, 0.0, 180.0]),
    ];
    let mut out = Vec::with_capacity(ext_placements.len());
    for (name, pn, trans, rot_deg) in ext_placements {
        let m = map[pn];
        let rad = [
            rot_deg[0].to_radians(),
            rot_deg[1].to_radians(),
            rot_deg[2].to_radians(),
        ];
        let pose = Isometry3::new(
            nalgebra::Vector3::from(trans),
            nalgebra::Vector3::new(rad[0], rad[1], rad[2]),
        );
        out.push((name.to_string(), m.solid.clone(), pose));
    }
    Ok(out)
}

/// Build the 37-occurrence placement table of the unified Porsche 992 assembly.
///
/// Wheel/brake corner occurrences derive from [`PorscheSpec::wheelbase_mm`] and
/// [`PorscheSpec::track_mm`]; body-mounted occurrences (panels, engine, seats,
/// wing, lightbar, exhausts) derive from the resulting axle stations and receive
/// the [`PorscheSpec::ride_height_mm`] Z offset, while the tyre/rim/rotor/caliper
/// corner group stays on the ground plane.
///
/// `Rim_FL_20in` is deliberately seeded 15/-10/+10 mm off its brake-rotor mate:
/// the placement table is only a *rough* pose, the mate solver owns the final
/// position, and the STEP export must carry the solved pose (not this seed).
pub fn porsche_placements(spec: &PorscheSpec) -> Vec<PorschePlacement> {
    let front_axle_x = PorscheSpec::FRONT_AXLE_X_MM;
    let rear_axle_x = spec.rear_axle_x_mm();
    let front_y = spec.front_hub_y_mm();
    let rear_y = spec.rear_hub_y_mm();
    let dz = spec.body_height_offset_mm();
    let front_z = spec.front_wheel_z_mm();
    let rear_z = spec.rear_wheel_z_mm();
    let rotor_inset = 50.0;

    let body = |name: &str, pn: &'static str, x: f64, y: f64, z: f64| PorschePlacement {
        instance_name: name.to_string(),
        part_number: pn,
        translation_mm: [x, y, z + dz],
        rotation_deg: [0.0, 0.0, 0.0],
    };
    let body_rot = |name: &str, pn: &'static str, x: f64, y: f64, z: f64, rot: [f64; 3]| PorschePlacement {
        instance_name: name.to_string(),
        part_number: pn,
        translation_mm: [x, y, z + dz],
        rotation_deg: rot,
    };
    let wheel_end = |name: &str, pn: &'static str, x: f64, y: f64, z: f64, rot: [f64; 3]| PorschePlacement {
        instance_name: name.to_string(),
        part_number: pn,
        translation_mm: [x, y, z],
        rotation_deg: rot,
    };
    let flipped = [0.0, 0.0, 180.0];

    vec![
        body("Chassis_Monocoque", "992-CHS-001", 0.0, 0.0, 0.0),
        body("Front_Bumper_Apron", "992-BMP-F02", 0.0, 0.0, 0.0),
        body("Frunk_Hood_Lid", "992-HOD-003", 0.0, 0.0, 0.0),
        body("Left_Front_Fender", "992-FND-L04", 0.0, 0.0, 0.0),
        body("Right_Front_Fender", "992-FND-R05", 0.0, 0.0, 0.0),
        body("Left_Door_Shell", "992-DOR-L06", 0.0, 0.0, 0.0),
        body("Right_Door_Shell", "992-DOR-R07", 0.0, 0.0, 0.0),
        body("Cabin_Greenhouse_Roof", "992-CAB-008", 0.0, 0.0, 0.0),
        body("Rear_Quarter_Body_Shell", "992-RQT-009", 0.0, 0.0, 0.0),
        body("Rear_Bumper_Diffuser", "992-BMP-R10", 0.0, 0.0, 0.0),
        body(
            "Active_Rear_Spoiler_Wing",
            "992-WNG-011",
            rear_axle_x + 625.0,
            0.0,
            888.0,
        ),
        body("Left_Headlight_Pod", "992-HDL-012", 550.0, -685.0, 650.0),
        body("Right_Headlight_Pod", "992-HDL-012", 550.0, 685.0, 650.0),
        body("Rear_LED_Lightbar", "992-RLB-013", rear_axle_x + 1028.0, 0.0, 772.0),
        body("Left_Exhaust_Tip", "992-EXH-014", rear_axle_x + 920.0, -370.0, 265.0),
        body("Right_Exhaust_Tip", "992-EXH-014", rear_axle_x + 920.0, 370.0, 265.0),
        body("Left_Side_Mirror", "992-MIR-015", 1645.0, -830.0, 848.0),
        body_rot("Right_Side_Mirror", "992-MIR-015", 1645.0, 830.0, 848.0, flipped),
        // ---- Wheel / brake corner group (ground-referenced, ride-height independent)
        wheel_end("Tire_FL_20in", "992-TIR-F20", front_axle_x, -front_y, front_z, [0.0; 3]),
        wheel_end("Tire_FR_20in", "992-TIR-F20", front_axle_x, front_y, front_z, flipped),
        wheel_end("Tire_RL_21in", "992-TIR-R21", rear_axle_x, -rear_y, rear_z, [0.0; 3]),
        wheel_end("Tire_RR_21in", "992-TIR-R21", rear_axle_x, rear_y, rear_z, flipped),
        // Rim FL is the mated occurrence: nominal here, the build seeds it off-nominal
        // and lets the mate solver drive it onto the brake rotor before export.
        wheel_end("Rim_FL_20in", "992-RIM-F20", front_axle_x, -front_y, front_z, [0.0; 3]),
        wheel_end("Rim_FR_20in", "992-RIM-F20", front_axle_x, front_y, front_z, flipped),
        wheel_end("Rim_RL_21in", "992-RIM-R21", rear_axle_x, -rear_y, rear_z, [0.0; 3]),
        wheel_end("Rim_RR_21in", "992-RIM-R21", rear_axle_x, rear_y, rear_z, flipped),
        wheel_end(
            "Brake_Rotor_FL",
            "992-BRK-ROT20",
            front_axle_x,
            -(front_y - rotor_inset),
            front_z,
            [0.0; 3],
        ),
        wheel_end(
            "Brake_Rotor_FR",
            "992-BRK-ROT20",
            front_axle_x,
            front_y - rotor_inset,
            front_z,
            flipped,
        ),
        wheel_end(
            "Brake_Rotor_RL",
            "992-BRK-ROT20",
            rear_axle_x,
            -(rear_y - rotor_inset),
            rear_z,
            [0.0; 3],
        ),
        wheel_end(
            "Brake_Rotor_RR",
            "992-BRK-ROT20",
            rear_axle_x,
            rear_y - rotor_inset,
            rear_z,
            flipped,
        ),
        wheel_end(
            "Brake_Caliper_FL",
            "992-BRK-CAL21",
            front_axle_x,
            -(front_y - rotor_inset),
            front_z + 140.0,
            [0.0; 3],
        ),
        wheel_end(
            "Brake_Caliper_FR",
            "992-BRK-CAL21",
            front_axle_x,
            front_y - rotor_inset,
            front_z + 140.0,
            flipped,
        ),
        wheel_end(
            "Brake_Caliper_RL",
            "992-BRK-CAL21",
            rear_axle_x,
            -(rear_y - rotor_inset),
            rear_z + 140.0,
            [0.0; 3],
        ),
        wheel_end(
            "Brake_Caliper_RR",
            "992-BRK-CAL21",
            rear_axle_x,
            rear_y - rotor_inset,
            rear_z + 140.0,
            flipped,
        ),
        // ---- Powertrain & interior (body mounted, ride-height dependent)
        body("Flat6_Boxer_Engine", "992-ENG-F6", rear_axle_x + 210.0, 0.0, 295.0),
        body(
            "Bucket_Seat_Driver_L",
            "992-INT-SET23",
            front_axle_x + 740.0,
            -335.0,
            200.0,
        ),
        body(
            "Bucket_Seat_Passenger_R",
            "992-INT-SET23",
            front_axle_x + 740.0,
            335.0,
            200.0,
        ),
    ]
}

/// Build the full modular 37-component Porsche 911 (992 Carrera) assembly using CATIA GSD
/// Wireframe -> Gordon Master Skin -> UV Trim (Wheel Arches / Shutlines / Cutouts) -> Exact NURBS ThickSurface.
pub fn build_and_export_porsche_911(out_dir: &Path) -> Result<Porsche911BuildReport, String> {
    build_and_export_porsche_911_with_spec(out_dir, &PorscheSpec::default())
}

/// Build & export the Porsche 911 (992) assembly driven by an explicit [`PorscheSpec`].
pub fn build_and_export_porsche_911_with_spec(
    out_dir: &Path,
    spec: &PorscheSpec,
) -> Result<Porsche911BuildReport, String> {
    spec.validate()?;
    let parts_dir = out_dir.join("parts");
    fs::create_dir_all(&parts_dir).map_err(|e| format!("mkdir parts: {}", e))?;

    let mut issues: Vec<PorscheModelingIssue> = Vec::new();
    let masters = build_porsche911_masters(&mut issues, spec)?;

    // =========================================================================
    // WRITE INDIVIDUAL STEP AP242 FILES & ASSEMBLE FULL 37-COMPONENT VEHICLE
    // =========================================================================
    let mut step_sizes: HashMap<String, usize> = HashMap::new();
    let mut master_map: HashMap<String, &BuiltMasterPart> = HashMap::new();
    for m in &masters {
        let mut writer = StepPart21Writer::new(true);
        let stp_text = writer.compile_brep_solid_to_stp_string_colored(&m.solid, Some(part_rgb(&m.part_number)));
        let p = parts_dir.join(&m.file_name);
        fs::write(&p, stp_text.as_bytes()).map_err(|e| format!("write {}: {}", m.file_name, e))?;
        step_sizes.insert(m.part_number.clone(), stp_text.len());
        master_map.insert(m.part_number.clone(), m);
        if !m.solid.is_watertight {
            issues.push(PorscheModelingIssue {
                component: m.file_name.clone(),
                category: "Watertightness".into(),
                severity: crate::chassis::WATERTIGHT_SEVERITY.into(),
                detail: crate::chassis::watertight_finding_detail(&m.solid),
            });
        }
    }

    fs::write(
        out_dir.join("01_Chassis_ThreeView.svg"),
        AnalyticalHlrEngine::export_three_view_svg(&master_map["992-CHS-001"].solid),
    )
    .ok();
    fs::write(
        out_dir.join("09_RearQuarter_SectionZ400.svg"),
        AnalyticalHlrEngine::export_section_cut_svg(&master_map["992-RQT-009"].solid, 400.0),
    )
    .ok();

    // All GSD exterior panels are sculpted in true world-aligned Master Body coordinates (0,0,0) for flush panel fit!
    // Wheel/brake corner occurrences and body ride height are derived from the parametric spec.
    let mut placements = porsche_placements(spec);

    let mut asm = AssemblyGraph::default();
    let mut part_records = Vec::new();
    let mut input_poses: Vec<Isometry3<f64>> = Vec::with_capacity(placements.len());
    let mut total_vol = 0.0;
    let mut all_wt = true;

    for (idx, placement) in placements.iter().enumerate() {
        let m = master_map[placement.part_number];
        let pose = Isometry3::from_parts(
            nalgebra::Translation3::from(placement.translation_mm),
            nalgebra::UnitQuaternion::from_euler_angles(
                placement.rotation_deg[0].to_radians(),
                placement.rotation_deg[1].to_radians(),
                placement.rotation_deg[2].to_radians(),
            ),
        );
        input_poses.push(pose);
        asm.add_part(AssemblyPartInstance {
            id: idx,
            name: placement.instance_name.clone(),
            part_number: placement.part_number.to_string(),
            is_grounded: true,
            pose,
            local_bbox_min: m.solid.bbox_min,
            local_bbox_max: m.solid.bbox_max,
            local_triangles: solid_local_triangles(&m.solid),
        });
        total_vol += m.solid.volume_mm3;
        all_wt &= m.solid.is_watertight;

        part_records.push(PorschePartExportRecord {
            instance_name: placement.instance_name.clone(),
            part_number: placement.part_number.to_string(),
            step_file: m.file_name.clone(),
            translation_mm: placement.translation_mm,
            rotation_deg: placement.rotation_deg,
            volume_mm3: m.solid.volume_mm3,
            bbox_min_mm: m.solid.bbox_min,
            bbox_max_mm: m.solid.bbox_max,
            vertex_count: m.solid.vertices.len(),
            face_count: m.solid.faces.len(),
            is_watertight: m.solid.is_watertight,
            step_bytes: step_sizes[placement.part_number],
            build_ms: m.build_ms,
        });
    }

    // Mate all 4 wheels onto their grounded brake rotors plus a 2-level chain for Tire_FL_20in
    // -> Rim_FL_20in -> Brake_Rotor_FL. The placement table is only a rough seed and the
    // iterative mate solver owns the final exported poses.
    let name_to_idx: std::collections::HashMap<String, usize> = placements
        .iter()
        .enumerate()
        .map(|(i, p)| (p.instance_name.clone(), i))
        .collect();
    let idx_of = |name: &str| -> Result<usize, String> {
        name_to_idx
            .get(name)
            .copied()
            .ok_or_else(|| format!("{name} missing from the Porsche placement table"))
    };
    const RIM_FL_MATE_SEED_OFFSET_MM: [f64; 3] = [15.0, -10.0, 10.0];
    const TIRE_FL_MATE_SEED_OFFSET_MM: [f64; 3] = [-6.0, 8.0, -4.0];
    fn apply_seed_offset(
        idx: usize,
        offset: [f64; 3],
        placements: &mut [PorschePlacement],
        input_poses: &mut [Isometry3<f64>],
        asm: &mut AssemblyGraph,
    ) {
        let seed = &mut placements[idx];
        for (slot, delta) in seed.translation_mm.iter_mut().zip(offset.iter()) {
            *slot += delta;
        }
        let pose = Isometry3::from_parts(
            nalgebra::Translation3::from(seed.translation_mm),
            nalgebra::UnitQuaternion::from_euler_angles(
                seed.rotation_deg[0].to_radians(),
                seed.rotation_deg[1].to_radians(),
                seed.rotation_deg[2].to_radians(),
            ),
        );
        input_poses[idx] = pose;
        asm.parts[idx].pose = pose;
    }

    let mut ungrounded_count = 0usize;
    for (rotor_name, rim_name, tire_name) in [
        ("Brake_Rotor_FL", "Rim_FL_20in", Some("Tire_FL_20in")),
        ("Brake_Rotor_FR", "Rim_FR_20in", Some("Tire_FR_20in")),
        ("Brake_Rotor_RL", "Rim_RL_21in", Some("Tire_RL_21in")),
        ("Brake_Rotor_RR", "Rim_RR_21in", Some("Tire_RR_21in")),
    ] {
        let rotor_idx = idx_of(rotor_name)?;
        let rim_idx = idx_of(rim_name)?;
        if rim_name == "Rim_FL_20in" {
            apply_seed_offset(
                rim_idx,
                RIM_FL_MATE_SEED_OFFSET_MM,
                &mut placements,
                &mut input_poses,
                &mut asm,
            );
        }
        asm.parts[rim_idx].is_grounded = false;
        ungrounded_count += 1;
        asm.add_mate(MateConstraint::ConcentricAxes {
            part_a: rotor_idx,
            local_origin_a: [0.0, 0.0, 0.0],
            local_axis_a: [0.0, 1.0, 0.0],
            part_b: rim_idx,
            local_origin_b: [0.0, 50.0, 0.0],
            local_axis_b: [0.0, 1.0, 0.0],
        });
        asm.add_mate(MateConstraint::CoincidentPoints {
            part_a: rotor_idx,
            local_pt_a: [0.0, -50.0, 0.0],
            part_b: rim_idx,
            local_pt_b: [0.0, 0.0, 0.0],
        });

        if let Some(t_name) = tire_name {
            let tire_idx = idx_of(t_name)?;
            if t_name == "Tire_FL_20in" {
                apply_seed_offset(
                    tire_idx,
                    TIRE_FL_MATE_SEED_OFFSET_MM,
                    &mut placements,
                    &mut input_poses,
                    &mut asm,
                );
            }
            asm.parts[tire_idx].is_grounded = false;
            ungrounded_count += 1;
            asm.add_mate(MateConstraint::ConcentricAxes {
                part_a: rim_idx,
                local_origin_a: [0.0, 0.0, 0.0],
                local_axis_a: [0.0, 1.0, 0.0],
                part_b: tire_idx,
                local_origin_b: [0.0, 0.0, 0.0],
                local_axis_b: [0.0, 1.0, 0.0],
            });
            asm.add_mate(MateConstraint::CoincidentPoints {
                part_a: rim_idx,
                local_pt_a: [0.0, 0.0, 0.0],
                part_b: tire_idx,
                local_pt_b: [0.0, 0.0, 0.0],
            });
        }
    }
    let mate_report = asm.solve_mates(60, 1e-3);
    let bom = asm.generate_bom();
    let (mate_converged, mate_iterations) = (mate_report.converged, mate_report.iterations);
    let (mate_max_residual_mm, dof_remaining) = (mate_report.max_residual_mm, mate_report.dof_remaining);
    let over_constrained = mate_report.over_constrained;
    if !mate_report.converged || !mate_report.max_residual_mm.is_finite() {
        return Err(format!(
            "Porsche 992 mate solve failed: converged={}, residual={:?} mm after {} iteration(s): {:?}",
            mate_report.converged, mate_report.max_residual_mm, mate_report.iterations, mate_report.reason
        ));
    }

    // The unified STEP must carry the SOLVED poses, never the raw placement seed.
    let instance_specs: Vec<SolvedInstanceSpec<'_>> = placements
        .iter()
        .map(|p| SolvedInstanceSpec {
            instance_name: p.instance_name.as_str(),
            part_number: p.part_number,
            solid: &master_map[p.part_number].solid,
            rgb: Some(part_rgb(p.part_number)),
        })
        .collect();
    let (step_instances, pose_export_audit) = step_instances_from_solved_poses(&asm, &input_poses, &instance_specs)?;
    if !pose_export_audit.is_exact() {
        return Err(format!(
            "Porsche 992 STEP pose export does not reconstruct the solved poses: {:?}",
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
        for corner_x in [m.solid.bbox_min[0], m.solid.bbox_max[0]] {
            for corner_y in [m.solid.bbox_min[1], m.solid.bbox_max[1]] {
                for corner_z in [m.solid.bbox_min[2], m.solid.bbox_max[2]] {
                    let wp = asm.parts[idx]
                        .pose
                        .transform_point(&nalgebra::Point3::new(corner_x, corner_y, corner_z));
                    for k in 0..3 {
                        ov_min[k] = ov_min[k].min(wp[k]);
                        ov_max[k] = ov_max[k].max(wp[k]);
                    }
                }
            }
        }
    }

    let mut asm_writer = StepPart21Writer::new(true);
    let unified_stp = asm_writer.compile_assembly_to_stp_string("PORSCHE_911_992_CARRERA", &step_instances);
    let unified_step_bytes = unified_stp.len();
    fs::write(
        out_dir.join("Porsche911_992_Unified_Assembly.stp"),
        unified_stp.as_bytes(),
    )
    .map_err(|e| format!("write unified stp: {}", e))?;

    issues.push(PorscheModelingIssue {
        component: "AETHER-CAD GSD Wireframe-to-NURBS Body Pipeline".into(),
        category: "Class-A Surfacing".into(),
        severity: "INFO".into(),
        detail: "All 10 exterior body panels (02_Bumper, 03_Hood, 04/05_Fenders, 06/07_Doors, 08_Cabin, 09_RearQuarter, 10_RearBumper, 11_Spoiler) are built via Gordon bi-directional NURBS networks, trimmed in UV space for wheel arches & intakes, and solidified with exact trimmed B_SPLINE_SURFACE_WITH_KNOTS ThickSurface (zero triangle BSP degradation).".into(),
    });
    if mate_report.over_constrained {
        issues.push(PorscheModelingIssue {
            component: "4-corner brake rotor -> wheel rim -> tire mate chains".into(),
            category: "Over-constrained mates (reported, not fatal)".into(),
            severity: "WARN".into(),
            detail: format!(
                "ConcentricAxes (4 DOF) + CoincidentPoints (3 DOF) across {} ungrounded wheel bodies remove 7 DOF per 6-DOF body (dof_remaining={}), but each redundant pair is geometrically consistent so the solver converges in {} iteration(s) with residual {:.3e} mm.",
                ungrounded_count,
                mate_report.dof_remaining,
                mate_report.iterations,
                mate_report.max_residual_mm
            ),
        });
    }

    let report = Porsche911BuildReport {
        vehicle_spec: format!(
            "Porsche 911 Carrera (992) GSD Master Body — 4520mm x 1852mm x 1300mm, WB {:.0}mm, track {:.0}mm, ride height {:.0}mm",
            spec.wheelbase_mm, spec.track_mm, spec.ride_height_mm
        ),
        spec: *spec,
        total_components: part_records.len(),
        unique_step_files: masters.len(),
        all_watertight: all_wt,
        total_volume_mm3: total_vol,
        overall_bbox_min_mm: ov_min,
        overall_bbox_max_mm: ov_max,
        mate_report,
        mate_converged,
        mate_iterations,
        mate_max_residual_mm,
        dof_remaining,
        over_constrained,
        pose_export_audit,
        bom,
        parts: part_records,
        observed_limitations: issues,
        unified_step_bytes,
    };

    let json_out = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("porsche_911_assembly_manifest.json"), json_out)
        .map_err(|e| format!("write manifest: {}", e))?;

    Ok(report)
}
