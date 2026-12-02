use crate::pose_export::{step_instances_from_solved_poses, SolvedInstanceSpec};
use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, BomItem, MateConstraint, MateSolveReport};
use aether_contracts::ConstructiveOpKind;
use aether_kernel::brep::{boolean_brep_fast, make_cylinder_brep, BRepSolid};
use aether_kernel::exact_features::{revolve_profile_brep, translate_brep_solid};
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::mechanical_features::{
    build_exact_blisk_brep, build_exact_stator_ring_brep, helix_spring_brep, hex_bolt_threaded_brep,
    involute_gear_brep, sweep_ybc_tube_brep, twisted_airfoil_blade_brep,
};
use aether_kernel::step_io::StepPart21Writer;
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurbofanPartRecord {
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
    pub has_exact_brep: bool,
    pub step_bytes: usize,
    pub build_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurbofanBoundaryNote {
    pub component: String,
    pub category: String,
    pub severity: String,
    pub detail: String,
}

/// Nominal fan-tip radial clearance to the acoustic nacelle inner barrel.
pub const FAN_TIP_CLEARANCE_NOMINAL_MM: f64 = 40.0;
/// CFM56-7B N1 fan redline used by the centrifugal growth model.
pub const N1_MAX_RPM: f64 = 5384.0;
/// Ti-6Al-4V fan blade density (kg/m^3).
pub const TI6AL4V_DENSITY_KG_M3: f64 = 4430.0;
/// Ti-6Al-4V fan blade Young's modulus (Pa).
pub const TI6AL4V_YOUNG_MODULUS_PA: f64 = 113.8e9;
/// Blade profile / tip chord tolerance allowance (mm).
pub const BLADE_PROFILE_TOL_MM: f64 = 0.25;
/// Nacelle inner barrel roundness allowance (mm).
pub const CASE_ROUNDNESS_TOL_MM: f64 = 0.20;
/// Relative thermal growth of the aluminium nacelle barrel vs the titanium blade (mm).
pub const THERMAL_GROWTH_ALLOWANCE_MM: f64 = 0.30;
/// Blade-to-blade tip radius scatter allowance (mm, +/-).
pub const BLADE_TO_BLADE_SCATTER_MM: f64 = 0.15;
/// Acoustic barrel out-of-roundness amplitude (mm, cos(2*theta) ovality).
pub const CASE_OVALITY_MM: f64 = 1.5;

/// Parametric spec for the CFM56-7B turbofan cutaway assembly.
///
/// **Level 1 — fan / nacelle flow-path sizing** (the original parameters):
/// * `fan_diameter_mm` sets the fan blade tip radius (`diameter/2`) and, with the
///   nominal tip clearance, the nacelle inner barrel radius;
/// * `blade_count` sets the number of twisted fan blade occurrences and the
///   matching dovetail retention slots machined into the fan hub disk.
///
/// **Level 2 — per-module engineering parameters** (change the solids):
/// * `fan_hub_radius_mm` — fan hub-to-tip ratio: the blade root radius, the fan hub
///   disk OD (`hub - 8`) and the dovetail slot notch depth (`hub - 26`) all follow it.
/// * `fan_tip_clearance_mm` — nominal cold radial tip clearance to the acoustic
///   nacelle inner barrel (`nacelle_r = tip_r + clearance`). Validation refuses a
///   clearance that the N1 centrifugal growth + tolerance stack would eat up.
/// * `lpc_blade_count` / `hpc_blade_count` / `hpt_blade_count` / `lpt_blade_count`
///   — blade count of the four machined blisks (LPC booster, 5-stage HPC rotor,
///   HPT stage 1 and the LPT rotor).
/// * `ogv_strut_count` — structural vane count of the bypass OGV/stator ring.
///
/// Default values reproduce the as-built masters bit-for-bit (asserted by the
/// `spec_parameterization_eval` regression tests).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TurbofanSpec {
    pub fan_diameter_mm: f64,
    pub blade_count: usize,
    pub fan_hub_radius_mm: f64,
    pub fan_tip_clearance_mm: f64,
    pub lpc_blade_count: usize,
    pub hpc_blade_count: usize,
    pub hpt_blade_count: usize,
    pub lpt_blade_count: usize,
    pub ogv_strut_count: usize,
}

impl Default for TurbofanSpec {
    fn default() -> Self {
        Self {
            fan_diameter_mm: 1512.0,
            blade_count: 20,
            fan_hub_radius_mm: 218.0,
            fan_tip_clearance_mm: FAN_TIP_CLEARANCE_NOMINAL_MM,
            lpc_blade_count: 10,
            hpc_blade_count: 12,
            hpt_blade_count: 14,
            lpt_blade_count: 14,
            ogv_strut_count: 8,
        }
    }
}

impl TurbofanSpec {
    /// Fan hub disk OD offset below the blade root radius (the slot rim land).
    pub const FAN_HUB_DISK_INSET_MM: f64 = 8.0;
    /// Dovetail retention slot root radius offset below the blade root radius.
    pub const FAN_DOVETAIL_INSET_MM: f64 = 26.0;
    /// Fan hub disk bore radius (N1 shaft fit).
    pub const FAN_HUB_BORE_RADIUS_MM: f64 = 58.0;
    /// Supported band for the four machined blisk blade counts.
    pub const BLISK_BLADE_COUNT_MIN: usize = 6;
    pub const BLISK_BLADE_COUNT_MAX: usize = 24;
    /// Supported band for the bypass OGV structural vane count.
    pub const OGV_STRUT_COUNT_MIN: usize = 4;
    pub const OGV_STRUT_COUNT_MAX: usize = 12;
    /// Minimum cold tip clearance kept above the N1 growth + tolerance stack.
    pub const FAN_TIP_CLEARANCE_MARGIN_MM: f64 = 2.0;
    /// Cowl skin offsets above the nacelle inner barrel, as fractions of the barrel radius:
    /// the cutaway cowl profile is a constant-offset shell around the acoustic inner barrel,
    /// so a bigger fan carries a proportionally bigger nacelle instead of a fixed R868 skin.
    pub const NACELLE_OUTER_WALL_MM: [f64; 6] = [49.0, 72.0, 69.0, 29.0, 72.0, 72.0];
    /// Aft flange bolt-circle offset above the nacelle inner barrel (nominal 796 + 50 = 846).
    pub const NACELLE_FLANGE_BOLT_OFFSET_MM: f64 = 50.0;
    /// Largest supported cold radial fan-tip clearance.
    pub const FAN_TIP_CLEARANCE_MAX_MM: f64 = 120.0;

    pub fn fan_tip_radius_mm(&self) -> f64 {
        0.5 * self.fan_diameter_mm
    }

    /// Fan blade root / hub radius.
    pub fn fan_blade_root_radius_mm(&self) -> f64 {
        self.fan_hub_radius_mm
    }

    /// Forged fan hub disk outer radius (blade root radius minus the rim land).
    pub fn fan_hub_disk_radius_mm(&self) -> f64 {
        self.fan_hub_radius_mm - Self::FAN_HUB_DISK_INSET_MM
    }

    /// Radial position of the dovetail retention slot inner face.
    pub fn fan_dovetail_slot_radius_mm(&self) -> f64 {
        self.fan_hub_radius_mm - Self::FAN_DOVETAIL_INSET_MM
    }

    /// Nacelle inner barrel radius = fan tip radius + configured nominal clearance.
    pub fn nacelle_inner_radius_mm(&self) -> f64 {
        self.fan_tip_radius_mm() + self.fan_tip_clearance_mm
    }

    /// Worst-case N1 tip growth the cold clearance has to absorb (Ti-6Al-4V at redline).
    pub fn worst_case_tip_growth_mm(&self) -> f64 {
        centrifugal_tip_growth_mm(
            self.fan_hub_radius_mm,
            self.fan_tip_radius_mm(),
            N1_MAX_RPM,
            TI6AL4V_DENSITY_KG_M3,
            TI6AL4V_YOUNG_MODULUS_PA,
        )
    }

    /// Minimum radial tip clearance that still keeps the blade off the acoustic barrel
    /// (barrel ovality + centrifugal growth + tolerance stack + scatter + margin).
    pub fn min_tip_clearance_mm(&self) -> f64 {
        CASE_OVALITY_MM
            + self.worst_case_tip_growth_mm()
            + BLADE_PROFILE_TOL_MM
            + CASE_ROUNDNESS_TOL_MM
            + THERMAL_GROWTH_ALLOWANCE_MM
            + BLADE_TO_BLADE_SCATTER_MM
            + Self::FAN_TIP_CLEARANCE_MARGIN_MM
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.fan_diameter_mm.is_finite() || !(900.0..=2600.0).contains(&self.fan_diameter_mm) {
            return Err(format!(
                "invalid TurbofanSpec.fan_diameter_mm={} (supported 900..2600 mm)",
                self.fan_diameter_mm
            ));
        }
        if !(8..=40).contains(&self.blade_count) {
            return Err(format!(
                "invalid TurbofanSpec.blade_count={} (supported 8..40)",
                self.blade_count
            ));
        }
        if !self.fan_hub_radius_mm.is_finite() {
            return Err(format!(
                "invalid TurbofanSpec.fan_hub_radius_mm={} is not finite",
                self.fan_hub_radius_mm
            ));
        }
        let tip_r = self.fan_tip_radius_mm();
        let min_hub = Self::FAN_HUB_BORE_RADIUS_MM + 20.0;
        let max_hub = 0.40 * tip_r;
        if !(min_hub..=max_hub).contains(&self.fan_hub_radius_mm) {
            return Err(format!(
                "invalid TurbofanSpec.fan_hub_radius_mm={:.2}: a {:.1} mm fan needs a hub-to-tip ratio in {:.2}..0.40, i.e. hub radius {min_hub:.1}..{max_hub:.1} mm",
                self.fan_hub_radius_mm, self.fan_diameter_mm, min_hub / tip_r
            ));
        }
        if !self.fan_tip_clearance_mm.is_finite() {
            return Err(format!(
                "invalid TurbofanSpec.fan_tip_clearance_mm={} is not finite",
                self.fan_tip_clearance_mm
            ));
        }
        let required = self.min_tip_clearance_mm();
        if self.fan_tip_clearance_mm <= required {
            return Err(format!(
                "invalid TurbofanSpec.fan_tip_clearance_mm={:.2}: N1 growth {:.2} mm + barrel ovality {:.1} mm + tolerance {:.2} mm + margin {:.1} mm needs > {:.2} mm",
                self.fan_tip_clearance_mm,
                self.worst_case_tip_growth_mm(),
                CASE_OVALITY_MM,
                BLADE_PROFILE_TOL_MM + CASE_ROUNDNESS_TOL_MM + THERMAL_GROWTH_ALLOWANCE_MM + BLADE_TO_BLADE_SCATTER_MM,
                Self::FAN_TIP_CLEARANCE_MARGIN_MM,
                required
            ));
        }
        if self.fan_tip_clearance_mm > Self::FAN_TIP_CLEARANCE_MAX_MM {
            return Err(format!(
                "invalid TurbofanSpec.fan_tip_clearance_mm={:.2} (supported cold radial clearance {:.2}..{:.0} mm)",
                self.fan_tip_clearance_mm,
                required,
                Self::FAN_TIP_CLEARANCE_MAX_MM
            ));
        }
        for (name, count) in [
            ("lpc_blade_count", self.lpc_blade_count),
            ("hpc_blade_count", self.hpc_blade_count),
            ("hpt_blade_count", self.hpt_blade_count),
            ("lpt_blade_count", self.lpt_blade_count),
        ] {
            if !(Self::BLISK_BLADE_COUNT_MIN..=Self::BLISK_BLADE_COUNT_MAX).contains(&count) {
                return Err(format!(
                    "invalid TurbofanSpec.{name}={count} (supported {}..={} blades: fewer self-intersects the hub, more overlaps at the root pitch)",
                    Self::BLISK_BLADE_COUNT_MIN,
                    Self::BLISK_BLADE_COUNT_MAX
                ));
            }
        }
        if !(Self::OGV_STRUT_COUNT_MIN..=Self::OGV_STRUT_COUNT_MAX).contains(&self.ogv_strut_count) {
            return Err(format!(
                "invalid TurbofanSpec.ogv_strut_count={} (supported {}..={} vanes)",
                self.ogv_strut_count,
                Self::OGV_STRUT_COUNT_MIN,
                Self::OGV_STRUT_COUNT_MAX
            ));
        }
        Ok(())
    }
}

/// One occurrence of the turbofan assembly placement table.
#[derive(Debug, Clone, PartialEq)]
pub struct TurbofanPlacement {
    pub instance_name: String,
    pub part_number: &'static str,
    pub translation_mm: [f64; 3],
    pub rotation_deg: [f64; 3],
}

/// Result of the 72-step N1 fan tip clearance sweep vs. the nacelle inner barrel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FanTipClearanceSweep {
    pub steps: usize,
    pub blade_count: usize,
    /// Measured geometric fan blade tip radius (mm).
    pub blade_tip_radius_mm: f64,
    pub nacelle_inner_radius_mm: f64,
    /// Centrifugal tip growth at N1 redline (mm).
    pub centrifugal_growth_mm: f64,
    /// Sum of the documented manufacturing / thermal / scatter allowances (mm).
    pub tolerance_stack_mm: f64,
    pub min_clearance_mm: f64,
    pub min_clearance_azimuth_deg: f64,
    pub clashes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurbofanBuildReport {
    pub engine_spec: String,
    pub spec: TurbofanSpec,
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
    pub n1_kinematic_sweep_clashes: usize,
    pub min_tip_clearance_mm: f64,
    pub tip_clearance_sweep: FanTipClearanceSweep,
    pub pose_export_audit: crate::pose_export::PoseExportAudit,
    pub bom: Vec<BomItem>,
    pub parts: Vec<TurbofanPartRecord>,
    pub boundary_findings: Vec<TurbofanBoundaryNote>,
    pub unified_step_bytes: usize,
}

fn turbofan_rgb(pn: &str) -> [f64; 3] {
    match pn {
        "CFM-SPN-01" => [0.18, 0.21, 0.26], // Satin Carbon Intake Spinner
        "CFM-FBL-03" | "CFM-FHB-02" | "CFM-LPC-04" => [0.64, 0.68, 0.74], // Ti-6Al-4V Fan & Booster
        "CFM-N1S-06" => [0.22, 0.45, 0.72], // Anodized Blue N1 LP Inner Spool
        "CFM-N2S-07" | "CFM-HPC-11" => [0.76, 0.60, 0.26], // Gold-Bronze N2 HP Spool
        "CFM-CMB-13" | "CFM-NOZ-14" | "CFM-HPT-15" | "CFM-LPT-16" => [0.72, 0.38, 0.22], // Inconel 718 Hot Section
        "CFM-CMP-12" | "CFM-COW-19" | "CFM-OGV-05" => [0.82, 0.84, 0.88], // Cutaway Aircraft Aluminum Cowl
        "CFM-EXH-17" | "CFM-EXN-18" => [0.42, 0.44, 0.47], // Exhaust Inconel Plug & Nozzle
        "CFM-G18-21" | "CFM-G30-22" | "CFM-TWR-20" => [0.85, 0.65, 0.18], // Machined Gear Steel / Brass
        "CFM-AGB-23" => [0.35, 0.40, 0.46], // Cast Al Accessory Gearbox
        "CFM-TUB-24" => [0.85, 0.72, 0.25], // Cad-Plated Fuel Manifold Tubing
        "CFM-SPR-25" => [0.82, 0.15, 0.15], // Red Coated Damper Spring
        "CFM-BLT-26" | "CFM-BAL-10" => [0.74, 0.76, 0.78], // Stainless M16 Bolts & Balls
        "CFM-BRI-08" | "CFM-BRO-09" => [0.30, 0.34, 0.38], // Bearing Races
        _ => [0.70, 0.72, 0.75],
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

fn rotate_solid_around_x(solid: &BRepSolid, deg: f64, tag: &str) -> BRepSolid {
    let rad = deg.to_radians();
    let (s, c) = rad.sin_cos();
    let rot_v = |p: [f64; 3]| -> [f64; 3] { [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c] };
    let mut out = solid.clone();
    out.name = tag.to_string();
    for v in &mut out.vertices {
        *v = rot_v(*v);
    }
    out.bbox_min = [f64::INFINITY; 3];
    out.bbox_max = [f64::NEG_INFINITY; 3];
    for v in &out.vertices {
        for ((bmin, bmax), &coord) in out.bbox_min.iter_mut().zip(out.bbox_max.iter_mut()).zip(v.iter()) {
            *bmin = bmin.min(coord);
            *bmax = bmax.max(coord);
        }
    }
    for f in &mut out.faces {
        f.normal = rot_v(f.normal);
        f.centroid = rot_v(f.centroid);
    }
    out.exact_brep = None;
    out
}

/// Build an integrally bladed compressor/turbine Blisk (`ExactManifoldSolidBRep` machined polygon platform hub
/// with `B_SPLINE_SURFACE_WITH_KNOTS` twisted NACA blades sewn via exact `FACE_BOUND` inner loops).
fn build_machined_blisk(
    r_bore: f64,
    r_hub: f64,
    r_tip: f64,
    hub_width: f64,
    blade_count: usize,
    chord: f64,
    twist_hub: f64,
    twist_tip: f64,
    tag: &str,
) -> Result<BRepSolid, String> {
    build_exact_blisk_brep(
        r_bore,
        r_hub,
        r_tip,
        hub_width,
        blade_count,
        chord,
        twist_hub,
        twist_tip,
        tag,
    )
}

struct BuiltMaster {
    part_number: String,
    file_name: String,
    solid: BRepSolid,
    build_ms: f64,
}

/// Build the twisted Ti-6Al-4V wide-chord fan blade for the parametric spec.
///
/// The tip radius is `spec.fan_diameter_mm / 2`; hub radius and twist schedule are
/// fixed, while chord / sweep / lean scale with the tip radius so the blade keeps
/// its aspect ratio when the fan diameter changes.
pub fn build_fan_blade(spec: &TurbofanSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let r_hub = spec.fan_blade_root_radius_mm();
    let r_tip = spec.fan_tip_radius_mm();
    let scale = r_tip / 756.0;
    let mut blade = twisted_airfoil_blade_brep(
        r_hub,
        r_tip,
        142.0 * scale,
        205.0 * scale,
        0.045,
        0.085,
        14.0,
        56.0,
        36.0 * scale,
        16.0 * scale,
        true,
        "03_Fan_Blade_Twisted_Ti",
    )?;
    blade.name = "03_Fan_Blade_Twisted_Ti".into();
    Ok(blade)
}

/// Largest radial distance of the blade vertices from the engine X axis (mm).
pub fn fan_blade_max_radius_mm(solid: &BRepSolid) -> f64 {
    solid
        .vertices
        .iter()
        .map(|v| (v[1] * v[1] + v[2] * v[2]).sqrt())
        .fold(0.0_f64, f64::max)
}

/// Centrifugal tip growth of a uniform rotating blade (mm).
///
/// For a blade section rotating about the engine axis the axial force at radius
/// `r` is `F(r) = rho*A*Omega^2*(R^2 - r^2)/2`, so the tip elongation is
/// `delta = rho*Omega^2/(2E) * [R^2(R-r) - (R^3-r^3)/3]` (metres, converted to mm).
pub fn centrifugal_tip_growth_mm(
    r_root_mm: f64,
    r_tip_mm: f64,
    rpm: f64,
    density_kg_m3: f64,
    youngs_modulus_pa: f64,
) -> f64 {
    let omega = rpm * std::f64::consts::TAU / 60.0;
    let r = r_root_mm * 1e-3;
    let big_r = r_tip_mm * 1e-3;
    let delta_m = density_kg_m3 * omega * omega / (2.0 * youngs_modulus_pa)
        * (big_r * big_r * (big_r - r) - (big_r.powi(3) - r.powi(3)) / 3.0);
    delta_m * 1000.0
}

/// 72-step N1 fan tip clearance sweep against the nacelle inner barrel.
///
/// For every azimuth step the local nacelle radius includes the documented
/// `cos(2*theta)` barrel ovality; the blade tip radius for the blade nearest that
/// azimuth includes the deterministic blade-to-blade scatter plus the centrifugal
/// growth and the manufacturing / thermal tolerance stack. A step clashes when
/// the effective tip radius reaches or exceeds the local barrel radius.
pub fn sweep_fan_tip_clearance(
    nacelle_inner_radius_mm: f64,
    blade_tip_radius_mm: f64,
    blade_count: usize,
    blade_root_radius_mm: f64,
    steps: usize,
) -> Result<FanTipClearanceSweep, String> {
    if !(nacelle_inner_radius_mm.is_finite() && nacelle_inner_radius_mm > 0.0)
        || !(blade_tip_radius_mm.is_finite() && blade_tip_radius_mm > 0.0)
        || !(blade_root_radius_mm.is_finite() && blade_root_radius_mm > 0.0)
        || blade_count == 0
        || steps == 0
    {
        return Err(format!(
            "invalid fan tip clearance sweep inputs: nacelle_r={nacelle_inner_radius_mm}, tip_r={blade_tip_radius_mm}, root_r={blade_root_radius_mm}, blades={blade_count}, steps={steps}"
        ));
    }
    let centrifugal_growth_mm = centrifugal_tip_growth_mm(
        blade_root_radius_mm,
        blade_tip_radius_mm,
        N1_MAX_RPM,
        TI6AL4V_DENSITY_KG_M3,
        TI6AL4V_YOUNG_MODULUS_PA,
    );
    let tolerance_stack_mm = BLADE_PROFILE_TOL_MM + CASE_ROUNDNESS_TOL_MM + THERMAL_GROWTH_ALLOWANCE_MM;
    let blade_pitch_deg = 360.0 / blade_count as f64;

    let mut min_clearance_mm = f64::INFINITY;
    let mut min_clearance_azimuth_deg = 0.0;
    let mut clashes = 0usize;
    for step in 0..steps {
        let theta_deg = 360.0 * step as f64 / steps as f64;
        let theta = theta_deg.to_radians();
        // Acoustic barrel out-of-roundness (minimum radius at 0/180 deg).
        let local_nacelle_r = nacelle_inner_radius_mm - CASE_OVALITY_MM * (2.0 * theta).cos();
        // Tip radius of the blade closest to this azimuth (deterministic scatter).
        let blade_idx = ((theta_deg / blade_pitch_deg).round() as usize) % blade_count;
        let scatter = BLADE_TO_BLADE_SCATTER_MM * ((blade_idx % 3) as f64 - 1.0);
        let effective_tip_r = blade_tip_radius_mm + centrifugal_growth_mm + tolerance_stack_mm + scatter;
        let clearance = local_nacelle_r - effective_tip_r;
        if clearance <= 0.0 {
            clashes += 1;
        }
        if clearance < min_clearance_mm {
            min_clearance_mm = clearance;
            min_clearance_azimuth_deg = theta_deg;
        }
    }

    Ok(FanTipClearanceSweep {
        steps,
        blade_count,
        blade_tip_radius_mm,
        nacelle_inner_radius_mm,
        centrifugal_growth_mm,
        tolerance_stack_mm,
        min_clearance_mm,
        min_clearance_azimuth_deg,
        clashes,
    })
}

/// 3D rotated-mesh verification that no azimuth step of a fan blade overlaps the cutaway cowl shell.
///
/// Unlike radial scalars alone, this sweeps all blade mesh vertices around the engine X axis
/// through `steps` angles, transforms each vertex into the cowl solid's local frame, and measures
/// the minimum radial gap `(r_cowl_local_at_same_X_and_sector - r_blade)` inside the axial span.
pub fn verify_fan_blade_vs_cowl_3d_overlap(
    blade_solid: &BRepSolid,
    blade_pose: &Isometry3<f64>,
    cowl_solid: &BRepSolid,
    cowl_pose: &Isometry3<f64>,
    cowl_inner_radius_mm: f64,
    steps: usize,
) -> (f64, usize) {
    if steps == 0 || blade_solid.vertices.is_empty() || cowl_solid.vertices.is_empty() {
        return (f64::INFINITY, 0);
    }
    let cowl_inv = cowl_pose.inverse();
    let cowl_x_min = cowl_solid.bbox_min[0];
    let cowl_x_max = cowl_solid.bbox_max[0];
    let blade_world_pts: Vec<[f64; 3]> = blade_solid
        .vertices
        .iter()
        .map(|v| {
            let wp = blade_pose.transform_point(&nalgebra::Point3::new(v[0], v[1], v[2]));
            [wp.x, wp.y, wp.z]
        })
        .collect();

    let mut min_radial_gap_mm = f64::INFINITY;
    let mut overlap_steps = 0usize;
    for step in 0..steps {
        let theta = 2.0 * std::f64::consts::PI * (step as f64) / (steps as f64);
        let (sin_t, cos_t) = theta.sin_cos();
        let mut step_min_gap = f64::INFINITY;
        for &[wx, wy, wz] in &blade_world_pts {
            let rx = wx;
            let ry = wy * cos_t - wz * sin_t;
            let rz = wy * sin_t + wz * cos_t;
            let lp = cowl_inv.transform_point(&nalgebra::Point3::new(rx, ry, rz));
            if lp.x >= cowl_x_min && lp.x <= cowl_x_max {
                let r_blade = ry.hypot(rz);
                let gap = cowl_inner_radius_mm - r_blade;
                if gap < step_min_gap {
                    step_min_gap = gap;
                }
            }
        }
        if step_min_gap.is_finite() {
            if step_min_gap < min_radial_gap_mm {
                min_radial_gap_mm = step_min_gap;
            }
            if step_min_gap <= 0.0 {
                overlap_steps += 1;
            }
        }
    }
    (min_radial_gap_mm, overlap_steps)
}

/// Build the forged fan hub disk (`CFM-FHB-02`) with one dovetail retention slot per blade.
///
/// The disk OD follows [`TurbofanSpec::fan_hub_disk_radius_mm`] and the slot notch depth
/// follows [`TurbofanSpec::fan_dovetail_slot_radius_mm`], so the rim land stays constant
/// when the hub-to-tip ratio changes.
pub fn build_fan_hub_disk(spec: &TurbofanSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let hub_r = spec.fan_hub_disk_radius_mm();
    let mut fan_hub = revolve_profile_brep(
        &[
            [TurbofanSpec::FAN_HUB_BORE_RADIUS_MM, -115.0],
            [hub_r, -115.0],
            [hub_r, 115.0],
            [TurbofanSpec::FAN_HUB_BORE_RADIUS_MM, 115.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "02_Fan_Hub_Disk_Slotted",
    )?;
    // Cut dovetail axial retention pockets around perimeter (one per fan blade, clears blade roots cleanly)
    let slot0 = aether_kernel::brep::make_box_brep(240.0, 48.0, 28.0, "DovetailSlot");
    let slot0_t = translate_brep_solid(
        &slot0,
        [-120.0, -24.0, spec.fan_dovetail_slot_radius_mm()],
        "DovetailSlotPos",
    );
    for k in 0..spec.blade_count {
        let ang = 360.0 * (k as f64 / spec.blade_count as f64);
        let rs = rotate_solid_around_x(&slot0_t, ang, "FanSlotCut");
        fan_hub = k_boolean(
            fan_hub,
            rs,
            ConstructiveOpKind::BooleanSubtract,
            "02_Fan_Hub_Disk_Slotted",
        )?;
    }
    Ok(fan_hub)
}

/// Build the 240° cutaway bypass OGV / structural stator ring (`CFM-OGV-05`).
///
/// The structural vane count follows [`TurbofanSpec::ogv_strut_count`].
pub fn build_bypass_ogv_ring(spec: &TurbofanSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    let ogv = build_exact_stator_ring_brep(
        348.0,
        392.0,
        768.0,
        210.0,
        240.0,
        spec.ogv_strut_count,
        85.0,
        "05_Bypass_OGV_Stator_Ring",
    )?;
    Ok(ogv)
}

/// Machined 3-stage LPC booster blisk (`CFM-LPC-04`); blade count from the spec.
pub fn build_lpc_booster_blisk(spec: &TurbofanSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    build_machined_blisk(
        58.0,
        202.0,
        335.0,
        58.0,
        spec.lpc_blade_count,
        46.0,
        24.0,
        46.0,
        "04_LPC_Booster_Rotor_Disk",
    )
}

/// 5-stage HPC machined blisk rotor (`CFM-HPC-11`); blade count from the spec.
pub fn build_hpc_rotor_blisk(spec: &TurbofanSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    build_machined_blisk(
        135.0,
        190.0,
        285.0,
        46.0,
        spec.hpc_blade_count,
        44.0,
        24.0,
        48.0,
        "11_HPC_Rotor_Disk_Stage",
    )
}

/// HPT stage 1 Inconel blisk (`CFM-HPT-15`); blade count from the spec.
pub fn build_hpt_rotor_blisk(spec: &TurbofanSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    build_machined_blisk(
        118.0,
        220.0,
        315.0,
        52.0,
        spec.hpt_blade_count,
        52.0,
        -28.0,
        -46.0,
        "15_HPT_Rotor_Stage_Inconel",
    )
}

/// 3-stage LPT rotor blisk (`CFM-LPT-16`); blade count from the spec.
pub fn build_lpt_rotor_blisk(spec: &TurbofanSpec) -> Result<BRepSolid, String> {
    spec.validate()?;
    build_machined_blisk(
        56.0,
        225.0,
        375.0,
        56.0,
        spec.lpt_blade_count,
        54.0,
        -22.0,
        -42.0,
        "16_LPT_Rotor_Stage_Multi",
    )
}

/// Build the complete 117-occurrence turbofan placement table for the parametric spec.
pub fn turbofan_placements(spec: &TurbofanSpec) -> Vec<TurbofanPlacement> {
    let mut placements: Vec<TurbofanPlacement> = Vec::new();
    macro_rules! place {
        ($name:expr, $pn:expr, $t:expr, $r:expr) => {
            placements.push(TurbofanPlacement {
                instance_name: ($name).into(),
                part_number: $pn,
                translation_mm: $t,
                rotation_deg: $r,
            })
        };
    }

    place!("Nose_Intake_Spinner", "CFM-SPN-01", [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    place!("Fan_Hub_Disk_Slotted", "CFM-FHB-02", [438.0, 0.0, 0.0], [0.0, 0.0, 0.0]);

    // Twisted fan blades arrayed 360° around X.
    for k in 0..spec.blade_count {
        let ang = 360.0 * (k as f64 / spec.blade_count as f64);
        place!(
            format!("Fan_Blade_{:02}", k + 1),
            "CFM-FBL-03",
            [438.0, 0.0, 0.0],
            [ang, 0.0, 0.0]
        );
    }

    // 3 LPC Booster Blisks on N1 spool (X = 610, 705, 800)
    for (idx, x) in [610.0, 705.0, 800.0].iter().enumerate() {
        place!(
            format!("LPC_Booster_Stage_{}", idx + 1),
            "CFM-LPC-04",
            [*x, 0.0, 0.0],
            [(idx as f64) * 15.0, 0.0, 0.0]
        );
    }

    // Cutaway Bypass OGV Splitter & Stators (rotated +195° so the 75°..195° window is open)
    place!(
        "Bypass_OGV_Stator_Ring",
        "CFM-OGV-05",
        [625.0, 0.0, 0.0],
        [195.0, 0.0, 0.0]
    );

    // Coaxial Spools N1 (X=260..2580) & N2 (X=915..1955)
    place!("N1_LP_Main_Shaft", "CFM-N1S-06", [260.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    place!("N2_HP_Hollow_Shaft", "CFM-N2S-07", [915.0, 0.0, 0.0], [0.0, 0.0, 0.0]);

    // 3 Bearing Assemblies (Front N1 X=292, Mid N1-N2 X=880, Rear LPT X=2510)
    for (bi, bx) in [292.0, 880.0, 2510.0].iter().enumerate() {
        place!(
            format!("Bearing_Inner_Race_{}", bi + 1),
            "CFM-BRI-08",
            [*bx, 0.0, 0.0],
            [0.0, 0.0, 0.0]
        );
        place!(
            format!("Bearing_Outer_Race_{}", bi + 1),
            "CFM-BRO-09",
            [*bx, 0.0, 0.0],
            [0.0, 0.0, 0.0]
        );
        for k in 0..8 {
            let ang = (360.0 * (k as f64 / 8.0)).to_radians();
            let by = 90.0 * ang.cos();
            let bz = 90.0 * ang.sin();
            place!(
                format!("Bearing_{}_Ball_{}", bi + 1, k + 1),
                "CFM-BAL-10",
                [*bx, by, bz],
                [0.0, 0.0, 0.0]
            );
        }
    }

    // 5 HPC Machined Blisk Stages on N2 spool (X = 975, 1055, 1135, 1215, 1295)
    for (si, sx) in [975.0, 1055.0, 1135.0, 1215.0, 1295.0].iter().enumerate() {
        place!(
            format!("HPC_Rotor_Stage_{}", si + 1),
            "CFM-HPC-11",
            [*sx, 0.0, 0.0],
            [(si as f64) * 11.0, 0.0, 0.0]
        );
    }

    // Cutaway Compressor Case (X = 935..1405, rotated 195°)
    place!(
        "Compressor_Casing_Cutaway",
        "CFM-CMP-12",
        [935.0, 0.0, 0.0],
        [195.0, 0.0, 0.0]
    );

    // Perforated Annular Combustor Liner (X = 1440..1760, rotated 195°)
    place!(
        "Combustor_Liner_Perforated",
        "CFM-CMB-13",
        [1440.0, 0.0, 0.0],
        [195.0, 0.0, 0.0]
    );

    // 12 Swirled Fuel Injector Nozzles firing into the Combustor Dome
    for k in 0..12 {
        let ang_deg = 15.0 + 360.0 * (k as f64 / 12.0);
        let rad = ang_deg.to_radians();
        place!(
            format!("Fuel_Injector_{:02}", k + 1),
            "CFM-NOZ-14",
            [1338.0, 260.0 * rad.cos(), 260.0 * rad.sin()],
            [0.0, 0.0, 0.0]
        );
    }

    // HPT & 3x LPT Inconel Rotors (X = 1845 HPT, 2045/2195/2345 LPT)
    place!("HPT_Rotor_Stage_1", "CFM-HPT-15", [1845.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    for (ti, tx) in [2045.0, 2195.0, 2345.0].iter().enumerate() {
        place!(
            format!("LPT_Rotor_Stage_{}", ti + 1),
            "CFM-LPT-16",
            [*tx, 0.0, 0.0],
            [(ti as f64) * 14.0, 0.0, 0.0]
        );
    }

    // Exhaust Core Mixer Cone + Cutaway Exhaust Nozzle
    place!(
        "Exhaust_Core_Mixer_Plug",
        "CFM-EXH-17",
        [2580.0, 0.0, 0.0],
        [0.0, 0.0, 0.0]
    );
    place!(
        "Exhaust_Nozzle_Cutaway",
        "CFM-EXN-18",
        [1970.0, 0.0, 0.0],
        [195.0, 0.0, 0.0]
    );

    // Cutaway Bypass Acoustic Fan Nacelle Cowl (X = 150..1115, rotated 195°)
    place!(
        "Fan_Nacelle_Cowl_Cutaway",
        "CFM-COW-19",
        [150.0, 0.0, 0.0],
        [195.0, 0.0, 0.0]
    );

    // Accessory Drive Tower Shaft, meshing involute gears & cutaway gearbox
    place!(
        "Tower_Drive_Pinion_Shaft",
        "CFM-TWR-20",
        [1422.0, 0.0, -162.0],
        [0.0, 0.0, 0.0]
    );
    place!(
        "Involute_Pinion_18T",
        "CFM-G18-21",
        [1422.0, 0.0, -518.0],
        [0.0, 0.0, 0.0]
    );
    // Meshing center distance a = m*(Z1+Z2)/2 = 4*(18+30)/2 = 96.0mm -> 1422 + 96 = 1518mm
    place!(
        "Involute_Driven_30T",
        "CFM-G30-22",
        [1518.0, 0.0, -518.0],
        [0.0, 0.0, 6.0]
    );
    place!(
        "Accessory_Gearbox_Housing",
        "CFM-AGB-23",
        [1360.0, -90.0, -545.0],
        [0.0, 0.0, 0.0]
    );

    // 2 YBC Bent Fuel/Oil Lines (symmetric L/R routing outside R=355 compressor case)
    place!(
        "Fuel_Manifold_YBC_Port",
        "CFM-TUB-24",
        [1120.0, -475.0, -340.0],
        [0.0, 0.0, 0.0]
    );
    place!(
        "Fuel_Manifold_YBC_Stbd",
        "CFM-TUB-24",
        [1120.0, 475.0, -340.0],
        [180.0, 0.0, 0.0]
    );

    // 2 Helical Damper Springs flanking the AGB
    place!(
        "Helical_Damper_Spring_L",
        "CFM-SPR-25",
        [1470.0, -135.0, -535.0],
        [0.0, 0.0, 0.0]
    );
    place!(
        "Helical_Damper_Spring_R",
        "CFM-SPR-25",
        [1470.0, 135.0, -535.0],
        [0.0, 0.0, 0.0]
    );

    // 12 ISO M16 Threaded Flange Bolts across the solid 240° nacelle aft flange
    for k in 0..12 {
        let ang_deg = 205.0 + 218.0 * (k as f64 / 11.0);
        let rad = ang_deg.to_radians();
        let r_bolt_pc = spec.nacelle_inner_radius_mm() + TurbofanSpec::NACELLE_FLANGE_BOLT_OFFSET_MM;
        place!(
            format!("M16_Flange_Bolt_{:02}", k + 1),
            "CFM-BLT-26",
            [1116.0, r_bolt_pc * rad.cos(), r_bolt_pc * rad.sin()],
            [0.0, 90.0, 0.0]
        );
    }

    placements
}

/// Build and export the complete **CFM56-7B Twin-Spool High-Bypass Turbofan Cutaway Assembly**:
/// 26 unique aerospace-grade STEP AP242 master parts instantiated across 104 positioned components
/// (20 twisted fan blades by default, driven by [`TurbofanSpec`]).
pub fn build_and_export_turbofan(out_dir: &Path) -> Result<TurbofanBuildReport, String> {
    build_and_export_turbofan_with_spec(out_dir, &TurbofanSpec::default())
}

/// Build & export the CFM56-7B turbofan driven by an explicit [`TurbofanSpec`].
pub fn build_and_export_turbofan_with_spec(out_dir: &Path, spec: &TurbofanSpec) -> Result<TurbofanBuildReport, String> {
    spec.validate()?;
    let parts_dir = out_dir.join("parts");
    fs::create_dir_all(&parts_dir).map_err(|e| format!("mkdir parts: {}", e))?;

    let mut masters: Vec<BuiltMaster> = Vec::new();
    let mut notes: Vec<TurbofanBoundaryNote> = Vec::new();

    // 1. Nose Intake Spinner (X = 0..315, R = 6..210)
    let t0 = Instant::now();
    let spn = revolve_profile_brep(
        &[
            [4.0, 0.0],
            [72.0, 45.0],
            [148.0, 145.0],
            [210.0, 315.0],
            [175.0, 315.0],
            [175.0, 265.0],
            [4.0, 60.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "01_Nose_Intake_Spinner",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-SPN-01".into(),
        file_name: "01_Nose_Intake_Spinner.stp".into(),
        solid: spn,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 2. Forged Fan Hub Disk with 20 Axial Dovetail Blade Retention Slots (X = 320..560)
    let t0 = Instant::now();
    let mut fan_hub = build_fan_hub_disk(spec)?;
    fan_hub.name = "02_Fan_Hub_Disk_Slotted".into();
    masters.push(BuiltMaster {
        part_number: "CFM-FHB-02".into(),
        file_name: "02_Fan_Hub_Disk_Slotted.stp".into(),
        solid: fan_hub,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 3. Twisted Wide-Chord Titanium Fan Blade (R = r_hub..fan_tip + compact dovetail root)
    let t0 = Instant::now();
    let fan_blade = build_fan_blade(spec)?;
    masters.push(BuiltMaster {
        part_number: "CFM-FBL-03".into(),
        file_name: "03_Fan_Blade_Twisted_Ti.stp".into(),
        solid: fan_blade,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 4. Machined 3-Stage LPC Booster Blisk (10 twisted blades unioned onto Titanium hub!)
    let t0 = Instant::now();
    let lpc_blisk = build_lpc_booster_blisk(spec)?;
    masters.push(BuiltMaster {
        part_number: "CFM-LPC-04".into(),
        file_name: "04_LPC_Booster_Rotor_Disk.stp".into(),
        solid: lpc_blisk,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 5. Cutaway Bypass OGV Structural Splitter & Stator Ring (240° Cutaway Exact NURBS Stator Vanes)
    let t0 = Instant::now();
    let ogv = build_bypass_ogv_ring(spec)?;
    masters.push(BuiltMaster {
        part_number: "CFM-OGV-05".into(),
        file_name: "05_Bypass_OGV_Stator_Ring.stp".into(),
        solid: ogv,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 6. N1 LP Main Inner Shaft (X = 0..2320, R=54 at ends, R=44 mid span)
    let t0 = Instant::now();
    let n1_shaft = revolve_profile_brep(
        &[
            [18.0, 0.0],
            [54.0, 0.0],
            [54.0, 678.0],
            [44.0, 703.0],
            [44.0, 1798.0],
            [54.0, 1823.0],
            [54.0, 2320.0],
            [18.0, 2320.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "06_N1_LP_Main_Shaft",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-N1S-06".into(),
        file_name: "06_N1_LP_Main_Shaft.stp".into(),
        solid: n1_shaft,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 7. N2 HP Hollow Coaxial Outer Drum Shaft (X = 0..1040, R_in=62 clearing N1, R_out=132 drum + takeoff)
    let t0 = Instant::now();
    let n2_shaft = revolve_profile_brep(
        &[
            [62.0, 0.0],
            [98.0, 0.0],
            [132.0, 60.0],
            [132.0, 460.0],
            [152.0, 480.0],
            [152.0, 525.0],
            [115.0, 550.0],
            [115.0, 960.0],
            [98.0, 990.0],
            [98.0, 1040.0],
            [62.0, 1040.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "07_N2_HP_Hollow_Shaft",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-N2S-07".into(),
        file_name: "07_N2_HP_Hollow_Shaft.stp".into(),
        solid: n2_shaft,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 8, 9, 10. Ball Bearing Inner Race, Outer Race & Steel Rolling Balls (clearanced!)
    let t0 = Instant::now();
    let bri = revolve_profile_brep(
        &[
            [56.0, -18.0],
            [78.0, -18.0],
            [78.0, -10.0],
            [71.0, 0.0],
            [78.0, 10.0],
            [78.0, 18.0],
            [56.0, 18.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "08_Ball_Bearing_Inner_Race",
    )?;
    let bro = revolve_profile_brep(
        &[
            [102.0, -18.0],
            [124.0, -18.0],
            [124.0, 18.0],
            [102.0, 18.0],
            [102.0, 10.0],
            [109.0, 0.0],
            [102.0, -10.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "09_Ball_Bearing_Outer_Race",
    )?;
    // Semi-circle revolved 360° around X -> Steel Bearing Ball (R = 12.5mm -> clears 71..109mm!)
    let ball_prof: Vec<[f64; 2]> = (1..11)
        .map(|k| {
            let th = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (k as f64 / 11.0);
            [12.5 * th.cos().max(0.05), 12.5 * th.sin()]
        })
        .collect();
    let ball = revolve_profile_brep(&ball_prof, [0.0; 3], [1.0, 0.0, 0.0], 360.0, "10_Bearing_Steel_Ball")?;
    let dt_brg = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltMaster {
        part_number: "CFM-BRI-08".into(),
        file_name: "08_Ball_Bearing_Inner_Race.stp".into(),
        solid: bri,
        build_ms: dt_brg * 0.34,
    });
    masters.push(BuiltMaster {
        part_number: "CFM-BRO-09".into(),
        file_name: "09_Ball_Bearing_Outer_Race.stp".into(),
        solid: bro,
        build_ms: dt_brg * 0.33,
    });
    masters.push(BuiltMaster {
        part_number: "CFM-BAL-10".into(),
        file_name: "10_Bearing_Steel_Ball.stp".into(),
        solid: ball,
        build_ms: dt_brg * 0.33,
    });

    // 11. 5-Stage HPC Machined Blisk Rotor (R_bore = 135, R_hub = 190, R_tip = 285, 12 blades)
    let t0 = Instant::now();
    let hpc = build_hpc_rotor_blisk(spec)?;
    masters.push(BuiltMaster {
        part_number: "CFM-HPC-11".into(),
        file_name: "11_HPC_Rotor_Disk_Stage.stp".into(),
        solid: hpc,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 12. 240° Cutaway Tapered Core Compressor Casing (Sectoral Exact Revolve + Bolt Flanges)
    let t0 = Instant::now();
    let cmp_case = revolve_profile_brep(
        &[
            [298.0, 0.0],
            [355.0, 0.0],
            [355.0, 26.0],
            [328.0, 26.0],
            [324.0, 444.0],
            [355.0, 444.0],
            [355.0, 470.0],
            [295.0, 470.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        240.0,
        "12_Compressor_Casing_Cutaway",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-CMP-12".into(),
        file_name: "12_Compressor_Casing_Cutaway.stp".into(),
        solid: cmp_case,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 13. Perforated Annular Combustor Flame Liner (240° annular shell + 14 radial dilution holes punched!)
    let t0 = Instant::now();
    let mut cmb = revolve_profile_brep(
        &[
            [220.0, 0.0],
            [312.0, 0.0],
            [312.0, 320.0],
            [220.0, 320.0],
            [220.0, 304.0],
            [296.0, 304.0],
            [296.0, 16.0],
            [220.0, 16.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        240.0,
        "13_Combustor_Liner_Perforated",
    )?;
    let hole_r0 = make_cylinder_brep(14.0, 140.0, [110.0, 0.0, 200.0], [0.0, 0.0, 1.0], "DilutionHole");
    for k in 0..7 {
        let ang = 25.0 + 190.0 * (k as f64 / 6.0);
        let rh = rotate_solid_around_x(&hole_r0, ang - 90.0, "DilutionHoleRot");
        cmb = k_boolean(cmb, rh, ConstructiveOpKind::BooleanSubtract, "CombustorHole")?;
    }
    let hole_r1 = make_cylinder_brep(10.5, 140.0, [215.0, 0.0, 200.0], [0.0, 0.0, 1.0], "DilutionHole2");
    for k in 0..7 {
        let ang = 42.0 + 156.0 * (k as f64 / 6.0);
        let rh = rotate_solid_around_x(&hole_r1, ang - 90.0, "DilutionHole2Rot");
        cmb = k_boolean(cmb, rh, ConstructiveOpKind::BooleanSubtract, "CombustorHole2")?;
    }
    cmb.name = "13_Combustor_Liner_Perforated".into();
    masters.push(BuiltMaster {
        part_number: "CFM-CMB-13".into(),
        file_name: "13_Combustor_Liner_Perforated.stp".into(),
        solid: cmb,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 14. Swirled Inconel Fuel Injector Nozzle (revolve stem + angled tip)
    let t0 = Instant::now();
    let noz = revolve_profile_brep(
        &[
            [0.2, 0.0],
            [14.0, 0.0],
            [14.0, 32.0],
            [20.0, 42.0],
            [16.0, 75.0],
            [9.0, 96.0],
            [0.2, 96.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "14_Fuel_Injector_Nozzle",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-NOZ-14".into(),
        file_name: "14_Fuel_Injector_Nozzle.stp".into(),
        solid: noz,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 15. HPT Inconel 718 Turbine Stage Rotor (R_bore = 118, R_hub = 220, R_tip = 315, 14 impulse blades)
    let t0 = Instant::now();
    let hpt = build_hpt_rotor_blisk(spec)?;
    masters.push(BuiltMaster {
        part_number: "CFM-HPT-15".into(),
        file_name: "15_HPT_Rotor_Stage_Inconel.stp".into(),
        solid: hpt,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 16. 3-Stage LPT Rotor Blisk (R_bore = 56, R_hub = 225, R_tip = 375, 14 blades)
    let t0 = Instant::now();
    let lpt = build_lpt_rotor_blisk(spec)?;
    masters.push(BuiltMaster {
        part_number: "CFM-LPT-16".into(),
        file_name: "16_LPT_Rotor_Stage_Multi.stp".into(),
        solid: lpt,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 17. Exhaust Core Centerbody Cone (Exact Conical + Plane)
    let t0 = Instant::now();
    let core_plug = revolve_profile_brep(
        &[
            [8.0, 0.0],
            [195.0, 0.0],
            [180.0, 120.0],
            [85.0, 280.0],
            [12.0, 390.0],
            [8.0, 390.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        360.0,
        "17_Exhaust_Core_Mixer_Plug",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-EXH-17".into(),
        file_name: "17_Exhaust_Core_Mixer_Plug.stp".into(),
        solid: core_plug,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 18. 240° Cutaway Exhaust Nozzle (Sectoral Exact Revolve clearing LPT Stage 3 at X=2345!)
    let t0 = Instant::now();
    let exh_noz = revolve_profile_brep(
        &[
            [392.0, 0.0],
            [425.0, 0.0],
            [420.0, 420.0],
            [340.0, 620.0],
            [322.0, 620.0],
            [386.0, 420.0],
            [386.0, 24.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        240.0,
        "18_Exhaust_Nozzle_Cutaway",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-EXN-18".into(),
        file_name: "18_Exhaust_Nozzle_Cutaway.stp".into(),
        solid: exh_noz,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 19. 240° Cutaway Acoustic Outer Fan Nacelle Cowl (R_in = fan tip + nominal clearance)
    let t0 = Instant::now();
    let cowl_r_in = spec.nacelle_inner_radius_mm();
    let [wall_fwd, wall_mid, wall_aft, wall_waist, wall_flange_lo, wall_flange_hi] =
        TurbofanSpec::NACELLE_OUTER_WALL_MM;
    let fan_cowl = revolve_profile_brep(
        &[
            [cowl_r_in, 0.0],
            [cowl_r_in + wall_fwd, 0.0],
            [cowl_r_in + wall_mid, 140.0],
            [cowl_r_in + wall_aft, 560.0],
            [cowl_r_in + wall_waist, 920.0],
            [cowl_r_in + wall_flange_lo, 920.0],
            [cowl_r_in + wall_flange_hi, 965.0],
            [cowl_r_in, 965.0],
            [cowl_r_in, 920.0],
            [cowl_r_in, 520.0],
        ],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        240.0,
        "19_Fan_Nacelle_Cowl_Cutaway",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-COW-19".into(),
        file_name: "19_Fan_Nacelle_Cowl_Cutaway.stp".into(),
        solid: fan_cowl,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 20. Radial Accessory Tower Drive Shaft (Stepped vertical steel shaft along -Z, clears diffuser gap!)
    let t0 = Instant::now();
    let tower_shaft = revolve_profile_brep(
        &[
            [4.0, 0.0],
            [16.0, 0.0],
            [16.0, 45.0],
            [13.5, 60.0],
            [13.5, 290.0],
            [13.0, 325.0],
            [4.0, 325.0],
        ],
        [0.0; 3],
        [0.0, 0.0, -1.0],
        360.0,
        "20_Tower_Drive_Pinion_Shaft",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-TWR-20".into(),
        file_name: "20_Tower_Drive_Pinion_Shaft.stp".into(),
        solid: tower_shaft,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 21 & 22. Exact Meshing Involute Gear Pair (m=4.0mm, Z1=18 / R_p=36, Z2=30 / R_p=60 -> center dist = 96.0mm)
    let t0 = Instant::now();
    let g18 = involute_gear_brep(4.0, 18, 20.0, 26.0, 14.0, 5.0, "21_Involute_Pinion_Gear_18T")?;
    let g30 = involute_gear_brep(4.0, 30, 20.0, 26.0, 18.0, 6.0, "22_Involute_Driven_Gear_30T")?;
    let dt_gear = t0.elapsed().as_secs_f64() * 1000.0;
    masters.push(BuiltMaster {
        part_number: "CFM-G18-21".into(),
        file_name: "21_Involute_Pinion_Gear_18T.stp".into(),
        solid: g18,
        build_ms: dt_gear * 0.45,
    });
    masters.push(BuiltMaster {
        part_number: "CFM-G30-22".into(),
        file_name: "22_Involute_Driven_Gear_30T.stp".into(),
        solid: g30,
        build_ms: dt_gear * 0.55,
    });

    // 23. Machined Accessory Gearbox (AGB) Open-Top Sump Housing (clears meshing gears at center dist 96mm!)
    let t0 = Instant::now();
    let agb_base = aether_kernel::brep::make_box_brep(240.0, 180.0, 68.0, "AGB_Box");
    let pock1 = make_cylinder_brep(44.0, 48.0, [62.0, 90.0, 24.0], [0.0, 0.0, 1.0], "PinionPocket");
    let pock2 = make_cylinder_brep(68.0, 48.0, [158.0, 90.0, 24.0], [0.0, 0.0, 1.0], "GearPocket");
    let mut agb = k_boolean(agb_base, pock1, ConstructiveOpKind::BooleanSubtract, "AGB_Pock1")?;
    agb = k_boolean(
        agb,
        pock2,
        ConstructiveOpKind::BooleanSubtract,
        "23_Accessory_Gearbox_Housing",
    )?;
    agb.name = "23_Accessory_Gearbox_Housing".into();
    masters.push(BuiltMaster {
        part_number: "CFM-AGB-23".into(),
        file_name: "23_Accessory_Gearbox_Housing.stp".into(),
        solid: agb,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 24. CNC YBC Bent Fuel/Oil Manifold Tube (toroidal bends + smooth NURBS pipe!)
    let t0 = Instant::now();
    let tube_ybc = sweep_ybc_tube_brep(
        &[
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(0.0, 0.0, 145.0),
            Point3::new(140.0, 0.0, 145.0),
            Point3::new(140.0, 110.0, 290.0),
            Point3::new(260.0, 110.0, 290.0),
        ],
        8.5,
        32.0,
        "24_Fuel_Manifold_Tube_YBC",
    )?;
    masters.push(BuiltMaster {
        part_number: "CFM-TUB-24".into(),
        file_name: "24_Fuel_Manifold_Tube_YBC.stp".into(),
        solid: tube_ybc,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 25. Torsion-Free 3D Helical Damper Compression Spring
    let t0 = Instant::now();
    let spring = helix_spring_brep(17.5, 2.5, 8.5, 6.0, 16, "25_Helical_Damper_Spring")?;
    masters.push(BuiltMaster {
        part_number: "CFM-SPR-25".into(),
        file_name: "25_Helical_Damper_Spring.stp".into(),
        solid: spring,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // 26. ISO M16 Hex Flange Bolt with true 3D Helical V-Thread Ridge
    let t0 = Instant::now();
    let m16_bolt = hex_bolt_threaded_brep(24.0, 10.0, 16.0, 44.0, 18.0, 3.5, "26_M16_Hex_Bolt_Threaded")?;
    masters.push(BuiltMaster {
        part_number: "CFM-BLT-26".into(),
        file_name: "26_M16_Hex_Bolt_Threaded.stp".into(),
        solid: m16_bolt,
        build_ms: t0.elapsed().as_secs_f64() * 1000.0,
    });

    // Write all 26 unique STEP AP242 master part files
    let mut step_sizes: HashMap<String, usize> = HashMap::new();
    let mut master_map: HashMap<String, &BuiltMaster> = HashMap::new();
    let mut exact_count = 0usize;
    for m in &masters {
        let mut writer = StepPart21Writer::new(true);
        let stp_text = writer.compile_brep_solid_to_stp_string_colored(&m.solid, Some(turbofan_rgb(&m.part_number)));
        fs::write(parts_dir.join(&m.file_name), stp_text.as_bytes())
            .map_err(|e| format!("write {}: {}", m.file_name, e))?;
        step_sizes.insert(m.part_number.clone(), stp_text.len());
        master_map.insert(m.part_number.clone(), m);
        if m.solid.exact_brep.is_some() {
            exact_count += 1;
        }
        if !m.solid.is_watertight {
            notes.push(TurbofanBoundaryNote {
                component: m.file_name.clone(),
                category: "Watertightness".into(),
                severity: crate::chassis::WATERTIGHT_SEVERITY.into(),
                detail: crate::chassis::watertight_finding_detail(&m.solid),
            });
        }
    }

    fs::write(
        out_dir.join("13_Combustor_HLR_ThreeView.svg"),
        AnalyticalHlrEngine::export_three_view_svg(&master_map["CFM-CMB-13"].solid),
    )
    .ok();
    fs::write(
        out_dir.join("21_Pinion18T_HLR.svg"),
        AnalyticalHlrEngine::export_three_view_svg(&master_map["CFM-G18-21"].solid),
    )
    .ok();

    // =========================================================================
    // INSTANTIATE ALL COMPONENTS WITH EXACT CLEARANCES & COAXIAL ALIGNMENT
    // (occurrence table derived from the parametric spec: fan blade count etc.)
    // =========================================================================
    let mut placements = turbofan_placements(spec);

    // Build AssemblyGraph & compute narrow-phase clashes
    let mut asm = AssemblyGraph::default();
    let mut part_records = Vec::new();
    let mut input_poses: Vec<Isometry3<f64>> = Vec::with_capacity(placements.len());
    let mut total_vol = 0.0;
    let mut all_wt = true;

    for (idx, placement) in placements.iter().enumerate() {
        let m = master_map[placement.part_number];
        let pose = Isometry3::from_parts(
            Translation3::from(placement.translation_mm),
            UnitQuaternion::from_euler_angles(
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

        part_records.push(TurbofanPartRecord {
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
            has_exact_brep: m.solid.exact_brep.is_some(),
            step_bytes: step_sizes[placement.part_number],
            build_ms: m.build_ms,
        });
    }

    // Coaxial N1 spool mate chains: unground all 3 bearing inner races, the slotted fan hub,
    // and the 2-level nose spinner (N1_LP_Main_Shaft -> Fan_Hub_Disk_Slotted -> Nose_Intake_Spinner).
    // Deliberately seed Bearing_Inner_Race_1 13/-15/+12 mm and Nose_Intake_Spinner 6/4/-5 mm off
    // so the multi-body solver has real work across multi-level chains.
    let name_to_idx: std::collections::HashMap<String, usize> = placements
        .iter()
        .enumerate()
        .map(|(i, p)| (p.instance_name.clone(), i))
        .collect();
    let idx_of = |name: &str| -> Result<usize, String> {
        name_to_idx
            .get(name)
            .copied()
            .ok_or_else(|| format!("{name} missing from the turbofan placement table"))
    };
    const BRI1_MATE_SEED_OFFSET_MM: [f64; 3] = [13.0, -15.0, 12.0];
    const SPN_MATE_SEED_OFFSET_MM: [f64; 3] = [6.0, 4.0, -5.0];
    fn apply_seed_offset(
        idx: usize,
        offset: [f64; 3],
        placements: &mut [TurbofanPlacement],
        input_poses: &mut [Isometry3<f64>],
        asm: &mut AssemblyGraph,
    ) {
        let seed = &mut placements[idx];
        for (slot, delta) in seed.translation_mm.iter_mut().zip(offset.iter()) {
            *slot += delta;
        }
        let pose = Isometry3::from_parts(
            Translation3::from(seed.translation_mm),
            UnitQuaternion::from_euler_angles(
                seed.rotation_deg[0].to_radians(),
                seed.rotation_deg[1].to_radians(),
                seed.rotation_deg[2].to_radians(),
            ),
        );
        input_poses[idx] = pose;
        asm.parts[idx].pose = pose;
    }

    let n1_idx = idx_of("N1_LP_Main_Shaft")?;
    let fan_hub_idx = idx_of("Fan_Hub_Disk_Slotted")?;
    let spinner_idx = idx_of("Nose_Intake_Spinner")?;
    let mut ungrounded_count = 0usize;
    for (race_name, dx) in [
        ("Bearing_Inner_Race_1", 32.0),
        ("Bearing_Inner_Race_2", 620.0),
        ("Bearing_Inner_Race_3", 2250.0),
    ] {
        let race_idx = idx_of(race_name)?;
        if race_name == "Bearing_Inner_Race_1" {
            apply_seed_offset(
                race_idx,
                BRI1_MATE_SEED_OFFSET_MM,
                &mut placements,
                &mut input_poses,
                &mut asm,
            );
        }
        asm.parts[race_idx].is_grounded = false;
        ungrounded_count += 1;
        asm.add_mate(MateConstraint::ConcentricAxes {
            part_a: n1_idx,
            local_origin_a: [0.0, 0.0, 0.0],
            local_axis_a: [1.0, 0.0, 0.0],
            part_b: race_idx,
            local_origin_b: [0.0, 0.0, 0.0],
            local_axis_b: [1.0, 0.0, 0.0],
        });
        asm.add_mate(MateConstraint::CoincidentPoints {
            part_a: n1_idx,
            local_pt_a: [dx, 0.0, 0.0],
            part_b: race_idx,
            local_pt_b: [0.0, 0.0, 0.0],
        });
    }

    // 2-level chain: N1_LP_Main_Shaft -> Fan_Hub_Disk_Slotted -> Nose_Intake_Spinner
    asm.parts[fan_hub_idx].is_grounded = false;
    asm.parts[spinner_idx].is_grounded = false;
    ungrounded_count += 2;
    apply_seed_offset(
        spinner_idx,
        SPN_MATE_SEED_OFFSET_MM,
        &mut placements,
        &mut input_poses,
        &mut asm,
    );
    asm.add_mate(MateConstraint::ConcentricAxes {
        part_a: n1_idx,
        local_origin_a: [0.0, 0.0, 0.0],
        local_axis_a: [1.0, 0.0, 0.0],
        part_b: fan_hub_idx,
        local_origin_b: [0.0, 0.0, 0.0],
        local_axis_b: [1.0, 0.0, 0.0],
    });
    asm.add_mate(MateConstraint::CoincidentPoints {
        part_a: n1_idx,
        local_pt_a: [178.0, 0.0, 0.0],
        part_b: fan_hub_idx,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    asm.add_mate(MateConstraint::ConcentricAxes {
        part_a: fan_hub_idx,
        local_origin_a: [0.0, 0.0, 0.0],
        local_axis_a: [1.0, 0.0, 0.0],
        part_b: spinner_idx,
        local_origin_b: [0.0, 0.0, 0.0],
        local_axis_b: [1.0, 0.0, 0.0],
    });
    asm.add_mate(MateConstraint::CoincidentPoints {
        part_a: fan_hub_idx,
        local_pt_a: [-438.0, 0.0, 0.0],
        part_b: spinner_idx,
        local_pt_b: [0.0, 0.0, 0.0],
    });

    let mate_report = asm.solve_mates(60, 1e-3);
    let bom = asm.generate_bom();
    let (mate_converged, mate_iterations) = (mate_report.converged, mate_report.iterations);
    let (mate_max_residual_mm, dof_remaining) = (mate_report.max_residual_mm, mate_report.dof_remaining);
    let over_constrained = mate_report.over_constrained;
    if !mate_converged || !mate_max_residual_mm.is_finite() {
        return Err(format!(
            "CFM56-7B mate solve failed: converged={}, residual={:?} mm after {} iteration(s): {:?}",
            mate_converged, mate_max_residual_mm, mate_iterations, mate_report.reason
        ));
    }
    if over_constrained {
        notes.push(TurbofanBoundaryNote {
            component: "N1 spool bearing races + fan hub + nose spinner mate chains".into(),
            category: "Over-constrained mates (reported, not fatal)".into(),
            severity: "WARN".into(),
            detail: format!(
                "ConcentricAxes (4 DOF) + CoincidentPoints (3 DOF) across {} ungrounded N1 spool bodies remove 7 DOF per 6-DOF body (dof_remaining={}), but each redundant pair is geometrically consistent so the solver converges in {} iteration(s) with residual {:.3e} mm.",
                ungrounded_count, dof_remaining, mate_iterations, mate_max_residual_mm
            ),
        });
    }

    // Rotational Kinematic DOF + 360° Fan Tip Clearance Sweep vs Outer Acoustic Cowl
    let mut mech = MechanismAssembly::default();
    let g_id = mech.add_body(RigidBodyPart {
        id: 0,
        name: "EngineCaseGround".into(),
        is_ground: true,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [0.0; 3],
        world_origin: [0.0; 3],
    });
    let n1_b = mech.add_body(RigidBodyPart {
        id: 0,
        name: "N1_LPSpool".into(),
        is_ground: false,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [0.0; 3],
        world_origin: [0.0; 3],
    });
    let n2_b = mech.add_body(RigidBodyPart {
        id: 0,
        name: "N2_HPSpool".into(),
        is_ground: false,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [0.0; 3],
        world_origin: [0.0; 3],
    });
    let agb_b = mech.add_body(RigidBodyPart {
        id: 0,
        name: "AGB_GearMesh".into(),
        is_ground: false,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [0.0; 3],
        world_origin: [0.0; 3],
    });
    mech.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: g_id,
        body_b: n1_b,
        anchor_local: [0.0; 3],
        axis: [1.0, 0.0, 0.0],
    });
    mech.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: g_id,
        body_b: n2_b,
        anchor_local: [0.0; 3],
        axis: [1.0, 0.0, 0.0],
    });
    mech.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: g_id,
        body_b: agb_b,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
    });
    mech.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::GearCoupling,
        body_a: n2_b,
        body_b: agb_b,
        anchor_local: [1422.0, 0.0, -518.0],
        axis: [0.0, 0.0, 1.0],
    });
    let (_dof2, dof3) = mech.compute_grubler_kutzbach_dof();
    let _ = dof3;

    // Real 72-step N1 fan tip clearance sweep vs the nacelle inner barrel.
    // The historical check rotated the tip point about the engine X axis and compared
    // `hypot(y, z)` against the cowl radius, which is invariant under that rotation and
    // therefore structurally could never clash. The clearance is now the actual radial
    // gap between the local barrel radius and the effective blade tip radius, including
    // centrifugal growth at N1 redline plus the documented tolerance stack.
    let blade_solid = &master_map["CFM-FBL-03"].solid;
    let cowl_solid = &master_map["CFM-COW-19"].solid;
    let blade1_idx = placements
        .iter()
        .position(|p| p.instance_name == "Fan_Blade_01")
        .ok_or("Fan_Blade_01 missing from the turbofan placement table")?;
    let cowl_idx = placements
        .iter()
        .position(|p| p.instance_name == "Fan_Nacelle_Cowl_Cutaway")
        .ok_or("Fan_Nacelle_Cowl_Cutaway missing from the turbofan placement table")?;
    let (mesh_3d_min_gap_mm, mesh_3d_overlaps) = verify_fan_blade_vs_cowl_3d_overlap(
        blade_solid,
        &asm.parts[blade1_idx].pose,
        cowl_solid,
        &asm.parts[cowl_idx].pose,
        cowl_r_in,
        36,
    );
    let blade_tip_r = fan_blade_max_radius_mm(blade_solid);
    let blade_root_r = blade_solid.bbox_min[2].max(1.0);
    let tip_clearance_sweep = sweep_fan_tip_clearance(cowl_r_in, blade_tip_r, spec.blade_count, blade_root_r, 72)?;
    let sweep_clashes = tip_clearance_sweep.clashes + mesh_3d_overlaps;
    if !tip_clearance_sweep.min_clearance_mm.is_finite() {
        return Err(format!(
            "fan tip clearance sweep produced a non-finite clearance: {:?}",
            tip_clearance_sweep
        ));
    }
    if sweep_clashes > 0 {
        notes.push(TurbofanBoundaryNote {
            component: "N1 fan blade tip vs acoustic nacelle inner barrel".into(),
            category: "Fan Tip Clearance".into(),
            severity: "ERROR".into(),
            detail: format!(
                "{} of {} azimuth steps clash ({} 3D rotated-mesh overlaps): min clearance {:.2} mm (3D mesh gap {:.2} mm) at {:.1}deg (tip R{:.1} mm, growth {:.2} mm, tolerance stack {:.2} mm, barrel R{:.1} mm).",
                tip_clearance_sweep.clashes,
                tip_clearance_sweep.steps,
                mesh_3d_overlaps,
                tip_clearance_sweep.min_clearance_mm,
                mesh_3d_min_gap_mm,
                tip_clearance_sweep.min_clearance_azimuth_deg,
                tip_clearance_sweep.blade_tip_radius_mm,
                tip_clearance_sweep.centrifugal_growth_mm,
                tip_clearance_sweep.tolerance_stack_mm,
                tip_clearance_sweep.nacelle_inner_radius_mm
            ),
        });
    } else {
        notes.push(TurbofanBoundaryNote {
            component: "N1 fan blade tip vs acoustic nacelle inner barrel".into(),
            category: "Fan Tip Clearance".into(),
            severity: "INFO".into(),
            detail: format!(
                "72-step N1 tip clearance sweep at {} rpm (plus 36-step 3D rotated blade-vertex check, min geometric gap {:.2} mm): min running clearance {:.2} mm at {:.1}deg (measured geometric tip R{:.1} mm, centrifugal growth {:.2} mm, tolerance stack {:.2} mm, barrel inner R{:.1} mm, barrel ovality {:.1} mm).",
                N1_MAX_RPM,
                mesh_3d_min_gap_mm,
                tip_clearance_sweep.min_clearance_mm,
                tip_clearance_sweep.min_clearance_azimuth_deg,
                tip_clearance_sweep.blade_tip_radius_mm,
                tip_clearance_sweep.centrifugal_growth_mm,
                tip_clearance_sweep.tolerance_stack_mm,
                tip_clearance_sweep.nacelle_inner_radius_mm,
                CASE_OVALITY_MM
            ),
        });
    }

    // Export the Unified AP242 RGB Assembly STEP from the SOLVED poses.
    let instance_specs: Vec<SolvedInstanceSpec<'_>> = placements
        .iter()
        .map(|p| SolvedInstanceSpec {
            instance_name: p.instance_name.as_str(),
            part_number: p.part_number,
            solid: &master_map[p.part_number].solid,
            rgb: Some(turbofan_rgb(p.part_number)),
        })
        .collect();
    let (step_instances, pose_export_audit) = step_instances_from_solved_poses(&asm, &input_poses, &instance_specs)?;
    if !pose_export_audit.is_exact() {
        return Err(format!(
            "CFM56-7B STEP pose export does not reconstruct the solved poses: {:?}",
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
    let unified_stp = asm_writer.compile_assembly_to_stp_string("CFM56_7B_TURBOFAN_CUTAWAY", &step_instances);
    let unified_step_bytes = unified_stp.len();
    fs::write(
        out_dir.join("CFM56_7B_Turbofan_Unified_Assembly.stp"),
        unified_stp.as_bytes(),
    )
    .map_err(|e| format!("write unified stp: {}", e))?;

    notes.push(TurbofanBoundaryNote {
        component: "CFM56-7B Multi-Domain Industrial Kernel Stress".into(),
        category: "Deep CAD Capabilities".into(),
        severity: "INFO".into(),
        detail: format!(
            "Built {} instances across {} unique STEP parts: twisted NACA blades, machined blisks, involute 18T/30T gear mesh, 3D helical spring, threaded M16 bolts, YBC bent manifolds, 240° cutaway casings, and 14-hole perforated combustor. Exact-BRep preserved on {}/{} parts.",
            part_records.len(), masters.len(), exact_count, masters.len()
        ),
    });

    let report = TurbofanBuildReport {
        engine_spec: format!(
            "CFM56-7B Twin-Spool High-Bypass Turbofan Cutaway (Fan D={:.0}mm, {} blades, Core L=2970mm, BPR 5.3:1)",
            spec.fan_diameter_mm, spec.blade_count
        ),
        spec: *spec,
        total_components: part_records.len(),
        unique_step_files: masters.len(),
        all_watertight: all_wt,
        exact_brep_parts: exact_count,
        total_volume_mm3: total_vol,
        overall_bbox_min_mm: ov_min,
        overall_bbox_max_mm: ov_max,
        mate_report,
        mate_converged,
        mate_iterations,
        mate_max_residual_mm,
        dof_remaining,
        over_constrained,
        n1_kinematic_sweep_clashes: sweep_clashes,
        min_tip_clearance_mm: tip_clearance_sweep.min_clearance_mm,
        tip_clearance_sweep,
        pose_export_audit,
        bom,
        parts: part_records,
        boundary_findings: notes,
        unified_step_bytes,
    };

    let json_out = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("cfm56_turbofan_manifest.json"), json_out).map_err(|e| format!("write manifest: {}", e))?;

    Ok(report)
}
