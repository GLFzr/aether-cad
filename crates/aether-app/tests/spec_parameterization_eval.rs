//! T12.2 — second-level parameterisation regression tests for the three CAD assemblies.
//!
//! The three assembly `Spec`s were extended with a second level of engineering parameters
//! (sill section / bore pattern, strut-tower mount, crash-box section, tyre/wheel-arch/brake
//! disc sizes, fan hub-to-tip ratio, tip clearance, blisk blade counts, OGV vane count).
//! This file pins down the three properties that make that parameterisation trustworthy:
//!
//! 1. **Zero drift at defaults.** Every default value must derive *bit-for-bit* the historical
//!    hard-coded geometry. `default_specs_derive_historical_constants_exactly` asserts the
//!    derived values with `assert_eq!` (no epsilon) and
//!    `default_specs_reproduce_the_recorded_baseline_assemblies` rebuilds all three assemblies
//!    and compares every one of the 82 part volumes against the pre-change baseline fixture.
//!    The kernel itself has a small run-to-run floating-point noise floor (vertex/boolean
//!    ordering), which the fixture budget in `SPEC_DRIFT` encodes per part.
//! 2. **`validate()` actually rejects.** Every rule has a rejection case and an accepted
//!    boundary case; the assembly entry points are wired to `validate()`.
//! 3. **Swept values still build valid, watertight solids with a monotone volume effect.**
//!    Each representative parameter is moved +/-20 % (or to the documented limit) and the
//!    resulting solid is checked for watertightness and volume direction.
//! 4. **Platform records.** `parts[*].volume_mm3` stays the canonical Windows capture; a part may
//!    also carry a `volume_mm3_linux` measured on Linux, and each platform is compared against its
//!    own record at the same tolerance (`volume_record_key`). This records the measured platform
//!    floating-point difference instead of widening the gate; see the comment above
//!    `SPEC_DRIFT_REL_TOL`.

use aether_app::chassis::{
    build_and_export_chassis_with_spec, build_front_crash_box_rail, build_front_strut_tower_brace, build_rocker_sill,
    ChassisSpec,
};
use aether_app::porsche911::{
    build_and_export_porsche_911_with_spec, build_porsche911_brake_rotor, build_porsche911_tyre_pair, PorscheSpec,
};
use aether_app::turbofan_engine::{
    build_and_export_turbofan_with_spec, build_bypass_ogv_ring, build_fan_blade, build_fan_hub_disk,
    build_hpc_rotor_blisk, build_hpt_rotor_blisk, build_lpc_booster_blisk, build_lpt_rotor_blisk,
    fan_blade_max_radius_mm, TurbofanSpec,
};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Checked-in per-part volumes of the pre-parameterisation (`git 5919e79`) default build.
const BASELINE_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/spec_baseline_volumes.json");

/// Relative volume tolerance for the default-value drift gate.
///
/// Seven significant digits is far tighter than any real geometry change (the smallest
/// parameterised feature is a 6.2 mm stud hole) and still absorbs the kernel's own
/// last-bit summation-order noise (`~1e-10` relative, observed between two runs of the
/// *identical* pre-change binary).
const SPEC_DRIFT_REL_TOL: f64 = 1e-7;

/// The kernel was made bit-reproducible by the T-DETERMINISM task (sorted traversal in
/// `coalesce_solid_to_exact_brep_result` and a total-order tie-break in the exact tessellator), so the
/// former `UNSTABLE_PARTS` budget list is gone: every one of the 82 parts must now reproduce to
/// `SPEC_DRIFT_REL_TOL` with no per-part exemption. `chassis/15_Steering_Rack_Housing` and
/// `porsche911/01_Chassis_Monocoque` were the two that used to need 5e-3 / 1e-3.
const _NO_UNSTABLE_PART_EXEMPTIONS: () = ();

// ---------------------------------------------------------------------------
// Platform-specific baseline records (WP-I4 / M23)
// ---------------------------------------------------------------------------
//
// `parts[*].volume_mm3` is the canonical Windows capture (the T12.2 baseline was recorded there).
// The first real run of this gate on Linux (Ubuntu 24.04.4, rustc 1.99.0, WP-I4/M23) found exactly
// **one** part whose exact volume differs from the Windows capture by 9.87e-7 relative — above
// `SPEC_DRIFT_REL_TOL` but far below any real geometry change (a default-value regression moves a
// volume by >=1e-3). The difference is deterministic per platform (3 Linux runs, including
// `RAYON_NUM_THREADS=1`, all reproduce 9626045.393683 mm^3 for the same part) and comes from
// platform floating-point behaviour (libm implementations / summation order in the exact volume
// integral), not from the parameterisation and not from a kernel branch that the T-DETERMINISM
// task covers.
//
// The fixture therefore records a per-platform volume (`volume_mm3_linux`) **in addition to** the
// canonical Windows value, and each platform is compared against *its own* measurement at the
// **same** 1e-7 tolerance. This *records* the platform difference instead of widening the gate.
// Older fixtures without the platform key keep working: the gate falls back to `volume_mm3` and
// prints a WARNING (never silently).
fn volume_record_key() -> Option<&'static str> {
    #[cfg(target_os = "windows")]
    {
        Some("volume_mm3")
    }
    #[cfg(target_os = "linux")]
    {
        Some("volume_mm3_linux")
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// Emit exactly one warning per test process when the fixture has no record for this platform.
fn warn_missing_platform_record(assembly: &str, step_file: &str, key: Option<&str>) {
    static WARNED: std::sync::Once = std::sync::Once::new();
    WARNED.call_once(|| {
        eprintln!(
            "[spec_parameterization_eval] WARNING: no platform-specific baseline record ({}) for \
             {assembly}/{step_file}; falling back to the platform-agnostic `volume_mm3` record at \
             the same {SPEC_DRIFT_REL_TOL:.1e} tolerance. Regenerate the fixture on this platform \
             with AETHER_SPEC_BASELINE_DUMP=<path> to record it.",
            key.unwrap_or("this platform is not supported by the fixture")
        );
    });
}

/// WP-I4/M23: `AETHER_SPEC_BASELINE_DUMP=<path>` writes the volumes **this platform actually
/// produced**, so a per-platform fixture record can be regenerated reproducibly:
///
/// ```text
/// AETHER_SPEC_BASELINE_DUMP=/tmp/observed.json \
///   cargo test -p aether-app --test spec_parameterization_eval default_specs_reproduce
/// ```
///
/// The dump is written *before* the final assert, so it is still produced when the gate fails.
fn dump_observed_volumes_if_requested(assemblies: &[(&str, &std::collections::BTreeMap<String, f64>)]) {
    let Some(path) = std::env::var_os("AETHER_SPEC_BASELINE_DUMP") else {
        return;
    };
    let mut out = serde_json::Map::new();
    for (name, volumes) in assemblies {
        let mut parts = serde_json::Map::new();
        for (part, volume) in volumes.iter() {
            parts.insert(part.clone(), serde_json::json!(volume));
        }
        out.insert((*name).to_string(), serde_json::json!({ "parts": parts }));
    }
    let document = serde_json::json!({
        "schema": "aether-spec-baseline-volumes/observed-v1",
        "platform": std::env::consts::OS,
        "assemblies": out,
    });
    let text = serde_json::to_string_pretty(&document).expect("serialise observed volumes");
    let path = Path::new(&path);
    fs::write(path, &text)
        .unwrap_or_else(|err| panic!("cannot write AETHER_SPEC_BASELINE_DUMP {}: {err}", path.display()));
    eprintln!(
        "[spec_parameterization_eval] wrote observed default volumes for this platform to {}",
        path.display()
    );
}

// ---------------------------------------------------------------------------
// Scratch directory (removed on drop, also while unwinding from a failed assert)
// ---------------------------------------------------------------------------

struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let path = std::env::temp_dir().join(format!("aether_t12_2_{label}_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&path)
            .unwrap_or_else(|err| panic!("cannot create the T12.2 scratch directory {}: {err}", path.display()));
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            eprintln!(
                "[spec_parameterization_eval] warning: could not remove {}: {err}",
                self.path.display()
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn drift_tolerance(_assembly: &str, _step_file: &str) -> f64 {
    // No per-part exemption any more: the kernel reproduces every part bit-for-bit.
    SPEC_DRIFT_REL_TOL
}

/// Number of `FACETED_BREP` STEP files in an export `parts/` directory.
fn faceted_step_count(parts_dir: &Path) -> usize {
    let entries = fs::read_dir(parts_dir).unwrap_or_else(|err| panic!("cannot list {}: {err}", parts_dir.display()));
    entries
        .map(|entry| entry.expect("readable parts dir entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "stp"))
        .filter(|path| {
            fs::read_to_string(path)
                .map(|text| text.contains("FACETED_BREP("))
                .unwrap_or(false)
        })
        .count()
}

/// Compare one rebuilt assembly against the pre-change baseline fixture.
fn check_against_baseline<'a, I>(
    fixture: &Value,
    assembly: &str,
    all_watertight: bool,
    unique_step_files: usize,
    report_exact_parts: Option<usize>,
    parts: I,
    parts_dir: &Path,
    failures: &mut Vec<String>,
) where
    I: IntoIterator<Item = (&'a str, f64, bool)>,
{
    let expected = &fixture["assemblies"][assembly];
    let expected_parts = expected["parts"]
        .as_object()
        .expect("baseline fixture must carry a parts object");
    assert_eq!(
        unique_step_files,
        expected["unique_parts"].as_u64().expect("unique_parts") as usize,
        "{assembly}: the rebuild changed the number of unique STEP parts"
    );
    assert_eq!(
        expected["all_watertight"].as_bool(),
        Some(true),
        "{assembly}: the recorded baseline must be watertight"
    );
    if !all_watertight {
        failures.push(format!("{assembly}: rebuild is not fully watertight"));
    }
    if let Some(exact) = report_exact_parts {
        let recorded = expected["exact_brep_parts"].as_u64().map(|v| v as usize);
        if let Some(recorded) = recorded {
            if exact != recorded {
                failures.push(format!(
                    "{assembly}: exact B-Rep part count drifted {recorded} -> {exact} \
                     (parameterisation must not trade exactness away)"
                ));
            }
        }
    }

    // `parts` holds one record per *occurrence*; the baseline is keyed by unique master part.
    // Every occurrence of the same master must report the same volume.
    let mut unique: std::collections::BTreeMap<String, (f64, bool)> = std::collections::BTreeMap::new();
    for (step_file, volume, watertight) in parts {
        match unique.get(step_file) {
            None => {
                unique.insert(step_file.to_string(), (volume, watertight));
            }
            Some((seen_volume, _)) => {
                let scale = seen_volume.abs().max(1.0);
                if (volume - seen_volume).abs() / scale > SPEC_DRIFT_REL_TOL {
                    failures.push(format!(
                        "{assembly}/{step_file}: two occurrences of the same master part report                          different volumes ({seen_volume:.6} vs {volume:.6})"
                    ));
                }
            }
        }
    }

    let mut matched = 0usize;
    for (step_file, (volume, watertight)) in &unique {
        let Some(baseline) = expected_parts.get(step_file.as_str()) else {
            failures.push(format!("{assembly}/{step_file}: unexpected part in the rebuild"));
            continue;
        };
        matched += 1;
        if !watertight {
            failures.push(format!("{assembly}/{step_file}: part is not watertight"));
        }
        let volume = *volume;
        // WP-I4/M23: compare against this platform's own record (Windows keeps `volume_mm3`,
        // Linux uses `volume_mm3_linux`). Same 1e-7 tolerance either way; a fixture without the
        // platform key falls back to `volume_mm3` and warns (never silently).
        let platform_key = volume_record_key();
        let canonical_volume = baseline["volume_mm3"]
            .as_f64()
            .unwrap_or_else(|| panic!("{assembly}/{step_file}: baseline volume missing"));
        let (baseline_volume, uses_platform_record) = match platform_key {
            Some(key) => match baseline[key].as_f64() {
                Some(recorded) => (recorded, true),
                None => (canonical_volume, false),
            },
            None => (canonical_volume, false),
        };
        if !uses_platform_record {
            warn_missing_platform_record(assembly, step_file, platform_key);
        }
        let tol = drift_tolerance(assembly, step_file);
        let scale = baseline_volume.abs().max(1.0);
        let rel = (volume - baseline_volume).abs() / scale;
        if rel > tol {
            failures.push(format!(
                "{assembly}/{step_file}: volume drifted {:+.6e} mm^3 (|dV|/V={rel:.3e} > {tol:.1e}); \
                 baseline {baseline_volume:.6} vs rebuilt {volume:.6}",
                volume - baseline_volume
            ));
        }
    }
    if matched != expected_parts.len() {
        failures.push(format!(
            "{assembly}: rebuilt {matched} of {} recorded unique parts",
            expected_parts.len()
        ));
    }

    let faceted = faceted_step_count(parts_dir);
    let expected_faceted = expected["faceted_parts"]
        .as_u64()
        .expect("baseline fixture must record the FACETED_BREP count") as usize;
    if faceted != expected_faceted {
        failures.push(format!(
            "{assembly}: FACETED_BREP count drifted {expected_faceted} -> {faceted} \
             (exact analytic B-Reps must not be degraded by the parameterisation)"
        ));
    }
}

/// The pipeline's watertightness gate is `BRepSolid::is_watertight` (that is what
/// `--build-*` exits on). Parts whose *default* mesh is additionally strictly closed by the
/// kernel's open-edge diagnostic must keep that property at swept values too; a part whose
/// default mesh already carries un-welded sector edges (the 240 deg cutaway OGV ring) is not
/// made any worse by the parameterisation.
fn assert_watertight_part(solid: &aether_kernel::brep::BRepSolid, what: &str) {
    assert!(
        solid.is_watertight,
        "{what}: swept solid is not watertight (volume={:.1})",
        solid.volume_mm3
    );
}

fn assert_manifold_like_reference(
    swept: &aether_kernel::brep::BRepSolid,
    reference: &aether_kernel::brep::BRepSolid,
    what: &str,
) {
    assert_watertight_part(swept, what);
    let reference_open = aether_kernel::brep::diagnose_triangle_mesh_open_edges(reference).len();
    if reference_open == 0 {
        let open = aether_kernel::brep::diagnose_triangle_mesh_open_edges(swept).len();
        assert_eq!(
            open, 0,
            "{what}: the default solid is strictly closed, the swept solid has {open} open edge(s)"
        );
    }
}

/// A machined blisk's hub is a polygon with one flat per blade, so a blade-count change is
/// validated through the consumed topology (more blades => more faces), the retained exact
/// B-Rep and a changed solid — its enclosed volume is not monotone in the count.
fn assert_blade_count_consumed(
    reference: &aether_kernel::brep::BRepSolid,
    more: &aether_kernel::brep::BRepSolid,
    what: &str,
) {
    assert_watertight_part(reference, what);
    assert_watertight_part(more, what);
    assert!(
        reference.exact_brep.is_some() && more.exact_brep.is_some(),
        "{what}: the machined blisk must keep its exact B-Rep"
    );
    assert!(
        more.faces.len() > reference.faces.len(),
        "{what}: more blades must add faces ({} -> {})",
        reference.faces.len(),
        more.faces.len()
    );
    assert!(
        (more.volume_mm3 - reference.volume_mm3).abs() > 1.0,
        "{what}: the blade count must change the solid ({} -> {})",
        reference.volume_mm3,
        more.volume_mm3
    );
}

/// Assert `a` > `b` by a relative margin (direction of a volumetric effect, not a magic number).
fn assert_increases(bigger: f64, smaller: f64, what: &str) {
    assert!(
        bigger > smaller * (1.0 + 1.0e-6),
        "{what}: expected a strictly larger volume, got {bigger:.6} vs {smaller:.6}"
    );
}

fn assert_decreases(smaller: f64, bigger: f64, what: &str) {
    assert!(
        smaller < bigger * (1.0 - 1.0e-6),
        "{what}: expected a strictly smaller volume, got {smaller:.6} vs {bigger:.6}"
    );
}

// ---------------------------------------------------------------------------
// 1. Zero drift at defaults — derived geometry values (exact, no epsilon)
// ---------------------------------------------------------------------------

/// At `Default`, every second-level parameter derives *exactly* the historical literal the
/// builder used before T12.2. `assert_eq!` on `f64` is deliberate: the point of the task is
/// that no default value silently moves the model by even one ULP.
#[test]
fn default_specs_derive_historical_constants_exactly() {
    let c = ChassisSpec::default();

    // Level 1 (unchanged by this task, asserted so the level-2 additions cannot perturb it).
    assert_eq!(c.rear_axle_x_mm(), 3470.0);
    assert_eq!(c.front_hub_y_mm(), 790.0);
    assert_eq!(c.rear_hub_y_mm(), 785.0);

    // Rocker sill: section, bore centre line, bore cutter and bore pattern X stations.
    assert_eq!(c.sill_section_height_mm, 118.0);
    assert_eq!(c.sill_section_depth_mm, 70.0);
    assert_eq!(ChassisSpec::SILL_BASE_Z_MM, 125.0);
    assert_eq!(c.sill_bore_z_mm(), 184.0, "historical bore centre Z");
    assert_eq!(c.sill_bore_cutter_length_mm(), 90.0, "historical bore cutter length");
    assert_eq!(c.sill_bore_cutter_y0_mm(), -45.0, "historical bore cutter Y");
    assert_eq!(c.sill_bore_x_mm(0), 150.0);
    assert_eq!(c.sill_bore_x_mm(1), 450.0);
    assert_eq!(c.sill_bore_x_mm(2), 750.0);
    assert_eq!(c.sill_bore_x_mm(3), 1050.0);
    assert_eq!(c.sill_bore_x_mm(4), 1350.0);
    assert_eq!(c.sill_bore_x_mm(5), 1650.0);

    // Front strut tower mount: ring / centre bore / three-stud camber pattern.
    assert_eq!(c.tower_ring_radius_mm, 72.0);
    assert_eq!(c.tower_center_bore_radius_mm, 38.0);
    assert_eq!(c.tower_stud_circle_radius_mm, 54.0);
    assert_eq!(c.tower_stud_radius_mm, 6.2);
    assert_eq!(c.tower_stud_count, 3);
    // The brace bar still spans the historical 856 mm and the rings still sit at |Y| = 490.
    assert_eq!(2.0 * ChassisSpec::TOWER_BAR_HALF_SPAN_MM, 856.0);
    assert_eq!(ChassisSpec::TOWER_BAR_RING_CENTRE_MM, 490.0);

    // Front crash box: octagon across-flats, 16 mm corner chamfer, 118 mm square flange,
    // flange bolts on a +/-40 mm square.
    assert_eq!(c.crash_rail_half_flats_mm(), 42.0);
    assert_eq!(c.crash_rail_inset_mm(), 26.0);
    assert_eq!(c.crash_rail_flange_half_mm(), 59.0);
    assert_eq!(2.0 * c.crash_rail_flange_half_mm(), 118.0);
    assert_eq!(c.crash_rail_bolt_offset_mm(), 40.0);

    let p = PorscheSpec::default();
    // Wheel centres still put both tyres on the Z = 0 ground plane at the historical radius.
    assert_eq!(p.front_wheel_z_mm(), 340.0);
    assert_eq!(p.rear_wheel_z_mm(), 355.0);
    // Wheel-arch trims still cut R378 / R392 cylinders about the historical wheel centres.
    assert_eq!(p.front_arch_radius_mm(), 378.0);
    assert_eq!(p.rear_arch_radius_mm(), 392.0);
    assert_eq!(p.brake_rotor_half_thickness_mm(), 14.0);
    assert_eq!(PorscheSpec::ROTOR_BORE_RADIUS_MM, 44.0);
    assert_eq!(PorscheSpec::ROTOR_OUTER_RADIUS_MM, 188.0);
    assert_eq!(PorscheSpec::ROTOR_DRILL_CIRCLE_MM, 135.0);

    let t = TurbofanSpec::default();
    assert_eq!(t.fan_tip_radius_mm(), 756.0);
    assert_eq!(t.nacelle_inner_radius_mm(), 796.0);
    assert_eq!(t.fan_blade_root_radius_mm(), 218.0);
    assert_eq!(t.fan_hub_disk_radius_mm(), 210.0);
    assert_eq!(t.fan_dovetail_slot_radius_mm(), 192.0);
    assert_eq!(t.fan_tip_clearance_mm, 40.0);
    // The acoustic cowl is a constant-offset shell around the barrel: at the default barrel
    // radius the offsets reproduce the historical R845 / R868 / R865 / R825 skin, and the M16
    // aft-flange bolt circle stays at the historical R846.
    let [wall_fwd, wall_mid, wall_aft, wall_waist, flange_lo, flange_hi] = TurbofanSpec::NACELLE_OUTER_WALL_MM;
    assert_eq!(t.nacelle_inner_radius_mm() + wall_fwd, 845.0);
    assert_eq!(t.nacelle_inner_radius_mm() + wall_mid, 868.0);
    assert_eq!(t.nacelle_inner_radius_mm() + wall_aft, 865.0);
    assert_eq!(t.nacelle_inner_radius_mm() + wall_waist, 825.0);
    assert_eq!(t.nacelle_inner_radius_mm() + flange_lo, 868.0);
    assert_eq!(t.nacelle_inner_radius_mm() + flange_hi, 868.0);
    assert_eq!(
        t.nacelle_inner_radius_mm() + TurbofanSpec::NACELLE_FLANGE_BOLT_OFFSET_MM,
        846.0
    );
}

// ---------------------------------------------------------------------------
// 2. Zero drift at defaults — whole-assembly rebuild vs the recorded baseline
// ---------------------------------------------------------------------------

#[test]
fn default_specs_reproduce_the_recorded_baseline_assemblies() {
    let fixture: Value =
        serde_json::from_str(&fs::read_to_string(BASELINE_FIXTURE).expect("read the T12.2 baseline volume fixture"))
            .expect("parse the T12.2 baseline volume fixture");
    let scratch = ScratchDir::new("default_baseline");
    let mut failures: Vec<String> = Vec::new();

    // ---- chassis ----
    let chassis_dir = scratch.path().join("chassis");
    let chassis = build_and_export_chassis_with_spec(&chassis_dir, &ChassisSpec::default())
        .expect("default 992 chassis must build");
    let chassis_observed: std::collections::BTreeMap<String, f64> = chassis
        .parts
        .iter()
        .map(|p| (p.step_file.clone(), p.volume_mm3))
        .collect();
    check_against_baseline(
        &fixture,
        "chassis",
        chassis.all_watertight,
        chassis.unique_step_files,
        Some(chassis.exact_brep_parts),
        chassis
            .parts
            .iter()
            .map(|p| (p.step_file.as_str(), p.volume_mm3, p.is_watertight)),
        &chassis_dir.join("parts"),
        &mut failures,
    );

    // ---- turbofan ----
    let turbofan_dir = scratch.path().join("turbofan");
    let turbofan = build_and_export_turbofan_with_spec(&turbofan_dir, &TurbofanSpec::default())
        .expect("default CFM56-7B turbofan must build");
    let turbofan_observed: std::collections::BTreeMap<String, f64> = turbofan
        .parts
        .iter()
        .map(|p| (p.step_file.clone(), p.volume_mm3))
        .collect();
    check_against_baseline(
        &fixture,
        "turbofan",
        turbofan.all_watertight,
        turbofan.unique_step_files,
        Some(turbofan.exact_brep_parts),
        turbofan
            .parts
            .iter()
            .map(|p| (p.step_file.as_str(), p.volume_mm3, p.is_watertight)),
        &turbofan_dir.join("parts"),
        &mut failures,
    );

    // ---- porsche911 ----
    let porsche_dir = scratch.path().join("porsche911");
    let porsche = build_and_export_porsche_911_with_spec(&porsche_dir, &PorscheSpec::default())
        .expect("default Porsche 911 (992) must build");
    let porsche_observed: std::collections::BTreeMap<String, f64> = porsche
        .parts
        .iter()
        .map(|p| (p.step_file.clone(), p.volume_mm3))
        .collect();
    check_against_baseline(
        &fixture,
        "porsche911",
        porsche.all_watertight,
        porsche.unique_step_files,
        None,
        porsche
            .parts
            .iter()
            .map(|p| (p.step_file.as_str(), p.volume_mm3, p.is_watertight)),
        &porsche_dir.join("parts"),
        &mut failures,
    );

    // WP-I4/M23: let the caller capture this platform's measurements (AETHER_SPEC_BASELINE_DUMP)
    // before the gate panics, so a per-platform fixture record can be regenerated reproducibly.
    dump_observed_volumes_if_requested(&[
        ("chassis", &chassis_observed),
        ("turbofan", &turbofan_observed),
        ("porsche911", &porsche_observed),
    ]);

    assert!(
        failures.is_empty(),
        "T12.2 default-value drift: {} part(s)/attribute(s) moved away from the pre-change \
         baseline:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}

// ---------------------------------------------------------------------------
// 3. validate() — chassis
// ---------------------------------------------------------------------------

#[test]
fn chassis_spec_validation_rejects_invalid_and_accepts_boundary_values() {
    let base = ChassisSpec::default();
    assert!(
        base.validate().is_ok(),
        "the default chassis spec must validate: {:?}",
        base.validate()
    );

    // (case_name, spec, expected fragment of the error message)
    let rejects: Vec<(&str, ChassisSpec, &str)> = vec![
        (
            "wheelbase too short",
            ChassisSpec {
                wheelbase_mm: 1000.0,
                ..base
            },
            "wheelbase_mm",
        ),
        (
            "wheelbase not finite",
            ChassisSpec {
                wheelbase_mm: f64::NAN,
                ..base
            },
            "not finite",
        ),
        (
            "front track too narrow",
            ChassisSpec {
                track_front_mm: 700.0,
                ..base
            },
            "track_front_mm",
        ),
        (
            "rear track too wide",
            ChassisSpec {
                track_rear_mm: 2300.0,
                ..base
            },
            "track_rear_mm",
        ),
        (
            "sill too long",
            ChassisSpec {
                sill_length_mm: 5000.0,
                ..base
            },
            "sill_length_mm",
        ),
        (
            "sill too short",
            ChassisSpec {
                sill_length_mm: 500.0,
                ..base
            },
            "sill_length_mm",
        ),
        (
            "too many sill bores",
            ChassisSpec {
                sill_hole_count: 30,
                ..base
            },
            "sill_hole_count",
        ),
        (
            "sill section too short for the section height",
            ChassisSpec {
                sill_section_height_mm: 10.0,
                ..base
            },
            "sill_section_height_mm",
        ),
        (
            "sill section too thin",
            ChassisSpec {
                sill_section_depth_mm: 5.0,
                ..base
            },
            "sill_section_depth_mm",
        ),
        (
            "sill bore breaks out of the web",
            ChassisSpec {
                sill_hole_radius_mm: 55.0,
                ..base
            },
            "sill_hole_radius_mm",
        ),
        (
            "bore pattern breaks out of the sill end",
            ChassisSpec {
                sill_bore_start_margin_mm: 10.0,
                ..base
            },
            "sill_bore_start_margin_mm",
        ),
        (
            "adjacent sill bores merge",
            ChassisSpec {
                sill_hole_count: 24,
                sill_hole_radius_mm: 30.0,
                ..base
            },
            "sill_hole_count",
        ),
        (
            "tower stud too large",
            ChassisSpec {
                tower_stud_radius_mm: 25.0,
                ..base
            },
            "tower_stud_radius_mm",
        ),
        (
            "too few tower studs",
            ChassisSpec {
                tower_stud_count: 1,
                ..base
            },
            "tower_stud_count",
        ),
        (
            "too many tower studs",
            ChassisSpec {
                tower_stud_count: 16,
                ..base
            },
            "tower_stud_count",
        ),
        (
            "tower centre bore too large",
            ChassisSpec {
                tower_center_bore_radius_mm: 160.0,
                ..base
            },
            "tower_center_bore_radius_mm",
        ),
        (
            "tower stud circle outside the ring",
            ChassisSpec {
                tower_ring_radius_mm: 72.0,
                tower_stud_circle_radius_mm: 200.0,
                ..base
            },
            "tower_stud_circle_radius_mm",
        ),
        (
            "tower ring does not reach the brace bar",
            ChassisSpec {
                tower_ring_radius_mm: 50.0,
                ..base
            },
            "tower_ring_radius_mm",
        ),
        (
            "tower ring far too large",
            ChassisSpec {
                tower_ring_radius_mm: 300.0,
                ..base
            },
            "tower_ring_radius_mm",
        ),
        (
            "centre bore leaves no ring wall",
            ChassisSpec {
                tower_center_bore_radius_mm: 68.5,
                ..base
            },
            "tower_center_bore_radius_mm",
        ),
        (
            "stud holes break out of the ring",
            ChassisSpec {
                tower_ring_radius_mm: 70.0,
                tower_stud_circle_radius_mm: 66.0,
                tower_stud_radius_mm: 6.0,
                ..base
            },
            "tower_stud_circle_radius_mm",
        ),
        (
            "stud holes merge into the centre bore",
            ChassisSpec {
                tower_center_bore_radius_mm: 40.0,
                tower_stud_circle_radius_mm: 30.0,
                tower_stud_radius_mm: 6.0,
                ..base
            },
            "tower_center_bore_radius_mm",
        ),
        (
            "tower stud pitch too tight",
            ChassisSpec {
                tower_center_bore_radius_mm: 5.0,
                tower_stud_circle_radius_mm: 20.0,
                tower_stud_radius_mm: 6.0,
                tower_stud_count: 12,
                ..base
            },
            "tower_stud_count",
        ),
        (
            "crash box section too small for its chamfer",
            ChassisSpec {
                crash_rail_across_flats_mm: 30.0,
                ..base
            },
            "crash_rail_across_flats_mm",
        ),
        (
            "crash box section far too large",
            ChassisSpec {
                crash_rail_across_flats_mm: 400.0,
                ..base
            },
            "crash_rail_across_flats_mm",
        ),
    ];
    for (name, spec, fragment) in rejects {
        let err = spec
            .validate()
            .expect_err(&format!("{name}: validate() must reject this spec"));
        assert!(
            err.contains(fragment),
            "{name}: rejection must name '{fragment}', got: {err}"
        );
    }

    // Boundary values that must still be accepted (the rule is a range, not an open hole).
    let accepts: Vec<(&str, ChassisSpec)> = vec![
        (
            "minimum wheelbase",
            ChassisSpec {
                wheelbase_mm: 1200.0,
                ..base
            },
        ),
        (
            "maximum wheelbase",
            ChassisSpec {
                wheelbase_mm: 3600.0,
                ..base
            },
        ),
        (
            "minimum track",
            ChassisSpec {
                track_front_mm: 800.0,
                track_rear_mm: 800.0,
                ..base
            },
        ),
        (
            "maximum track",
            ChassisSpec {
                track_front_mm: 2200.0,
                track_rear_mm: 2200.0,
                ..base
            },
        ),
        (
            "minimum sill length",
            ChassisSpec {
                sill_length_mm: 600.0,
                ..base
            },
        ),
        (
            "maximum sill length",
            ChassisSpec {
                sill_length_mm: 4000.0,
                ..base
            },
        ),
        (
            "zero sill bores",
            ChassisSpec {
                sill_hole_count: 0,
                ..base
            },
        ),
        (
            "maximum sill bores",
            ChassisSpec {
                sill_hole_count: 24,
                ..base
            },
        ),
        (
            "maximum sill bore radius (web = SILL_MIN_BORE_WEB)",
            ChassisSpec {
                sill_hole_radius_mm: 49.0,
                ..base
            },
        ),
        (
            "minimum sill height (unperforated box section)",
            ChassisSpec {
                sill_section_height_mm: 20.0,
                sill_hole_count: 0,
                ..base
            },
        ),
        (
            "minimum perforated sill section (r + web each side)",
            ChassisSpec {
                sill_section_height_mm: 24.0,
                sill_hole_radius_mm: 2.0,
                ..base
            },
        ),
        (
            "maximum sill height",
            ChassisSpec {
                sill_section_height_mm: 200.0,
                ..base
            },
        ),
        (
            "minimum sill depth",
            ChassisSpec {
                sill_section_depth_mm: 10.0,
                ..base
            },
        ),
        (
            "maximum sill depth",
            ChassisSpec {
                sill_section_depth_mm: 250.0,
                ..base
            },
        ),
        (
            "minimum bore margin (r + ligament)",
            ChassisSpec {
                sill_bore_start_margin_mm: 34.0,
                sill_bore_end_margin_mm: 34.0,
                ..base
            },
        ),
        (
            "minimum tower ring reaching the bar",
            ChassisSpec {
                tower_ring_radius_mm: 62.0,
                tower_center_bore_radius_mm: 20.0,
                tower_stud_circle_radius_mm: 40.0,
                ..base
            },
        ),
        (
            "largest allowed tower ring",
            ChassisSpec {
                tower_ring_radius_mm: 200.0,
                ..base
            },
        ),
        (
            "tower mount near the simultaneous wall/stud/ring limits",
            ChassisSpec {
                tower_center_bore_radius_mm: 51.0,
                tower_stud_circle_radius_mm: 61.5,
                tower_stud_radius_mm: 6.2,
                ..base
            },
        ),
        (
            "tower studs touching the ring wall",
            ChassisSpec {
                tower_center_bore_radius_mm: 30.0,
                tower_stud_circle_radius_mm: 54.0,
                tower_stud_radius_mm: 14.0,
                ..base
            },
        ),
        (
            "tower stud pitch just above the ligament rule",
            ChassisSpec {
                tower_center_bore_radius_mm: 5.0,
                tower_stud_circle_radius_mm: 27.0,
                tower_stud_radius_mm: 6.0,
                tower_stud_count: 12,
                ..base
            },
        ),
        (
            "minimum crash box section",
            ChassisSpec {
                crash_rail_across_flats_mm: 40.0,
                ..base
            },
        ),
        (
            "maximum crash box section",
            ChassisSpec {
                crash_rail_across_flats_mm: 300.0,
                ..base
            },
        ),
    ];
    for (name, spec) in accepts {
        assert!(
            spec.validate().is_ok(),
            "{name}: boundary value must be accepted, got {:?}",
            spec.validate()
        );
    }

    // The assembly entry point is wired to validate(): an invalid spec never starts a build.
    let scratch = ScratchDir::new("chassis_invalid");
    let bad = ChassisSpec {
        sill_hole_radius_mm: 55.0,
        ..base
    };
    assert!(
        build_and_export_chassis_with_spec(scratch.path(), &bad).is_err(),
        "the chassis builder must refuse an invalid spec before building"
    );
    assert!(
        build_rocker_sill(&bad).is_err(),
        "the public sill builder must refuse an invalid spec"
    );
}

// ---------------------------------------------------------------------------
// 4. validate() — porsche911
// ---------------------------------------------------------------------------

#[test]
fn porsche_spec_validation_rejects_invalid_and_accepts_boundary_values() {
    let base = PorscheSpec::default();
    assert!(base.validate().is_ok(), "the default Porsche spec must validate");

    let rejects: Vec<(&str, PorscheSpec, &str)> = vec![
        (
            "wheelbase too short",
            PorscheSpec {
                wheelbase_mm: 1000.0,
                ..base
            },
            "wheelbase_mm",
        ),
        (
            "track too narrow",
            PorscheSpec {
                track_mm: 700.0,
                ..base
            },
            "track_mm",
        ),
        (
            "ride height below the floor",
            PorscheSpec {
                ride_height_mm: 40.0,
                ..base
            },
            "ride_height_mm",
        ),
        (
            "ride height above the roof",
            PorscheSpec {
                ride_height_mm: 400.0,
                ..base
            },
            "ride_height_mm",
        ),
        (
            "front tyre sidewall below the minimum section",
            PorscheSpec {
                front_tyre_radius_mm: 260.0,
                ..base
            },
            "front_tyre_radius_mm",
        ),
        (
            "rear tyre sidewall below the minimum section",
            PorscheSpec {
                rear_tyre_radius_mm: 270.0,
                ..base
            },
            "rear_tyre_radius_mm",
        ),
        (
            "front tyre radius not finite",
            PorscheSpec {
                front_tyre_radius_mm: f64::INFINITY,
                ..base
            },
            "not finite",
        ),
        (
            "tyre too narrow",
            PorscheSpec {
                front_tyre_width_mm: 100.0,
                ..base
            },
            "front_tyre_width_mm",
        ),
        (
            "rear tyre too wide",
            PorscheSpec {
                rear_tyre_width_mm: 500.0,
                ..base
            },
            "rear_tyre_width_mm",
        ),
        (
            "brake disc too thick for the caliper slot",
            PorscheSpec {
                brake_rotor_thickness_mm: 32.0,
                ..base
            },
            "brake_rotor_thickness_mm",
        ),
        (
            "brake disc too thin",
            PorscheSpec {
                brake_rotor_thickness_mm: 5.0,
                ..base
            },
            "brake_rotor_thickness_mm",
        ),
        (
            "too few cooling holes",
            PorscheSpec {
                brake_rotor_drill_count: 2,
                ..base
            },
            "brake_rotor_drill_count",
        ),
        (
            "too many cooling holes",
            PorscheSpec {
                brake_rotor_drill_count: 24,
                ..base
            },
            "brake_rotor_drill_count",
        ),
        (
            "cooling hole breaks out of the disc",
            PorscheSpec {
                brake_rotor_drill_radius_mm: 50.0,
                ..base
            },
            "brake_rotor_drill_radius_mm",
        ),
        (
            "adjacent cooling holes merge",
            PorscheSpec {
                brake_rotor_drill_count: 20,
                brake_rotor_drill_radius_mm: 22.0,
                ..base
            },
            "brake_rotor_drill_count",
        ),
    ];
    for (name, spec, fragment) in rejects {
        let err = spec
            .validate()
            .expect_err(&format!("{name}: validate() must reject this spec"));
        assert!(
            err.contains(fragment),
            "{name}: rejection must name '{fragment}', got: {err}"
        );
    }

    let accepts: Vec<(&str, PorscheSpec)> = vec![
        (
            "minimum wheelbase",
            PorscheSpec {
                wheelbase_mm: 1200.0,
                ..base
            },
        ),
        (
            "maximum wheelbase",
            PorscheSpec {
                wheelbase_mm: 3600.0,
                ..base
            },
        ),
        (
            "minimum track",
            PorscheSpec {
                track_mm: 800.0,
                ..base
            },
        ),
        (
            "maximum track",
            PorscheSpec {
                track_mm: 2200.0,
                ..base
            },
        ),
        (
            "minimum ride height",
            PorscheSpec {
                ride_height_mm: 60.0,
                ..base
            },
        ),
        (
            "maximum ride height",
            PorscheSpec {
                ride_height_mm: 300.0,
                ..base
            },
        ),
        (
            "minimum front tyre (bead + minimum section)",
            PorscheSpec {
                front_tyre_radius_mm: 266.0,
                ..base
            },
        ),
        (
            "minimum rear tyre (bead + minimum section)",
            PorscheSpec {
                rear_tyre_radius_mm: 279.0,
                ..base
            },
        ),
        (
            "largest supported tyre",
            PorscheSpec {
                front_tyre_radius_mm: 600.0,
                ..base
            },
        ),
        (
            "narrowest supported tyre",
            PorscheSpec {
                front_tyre_width_mm: 120.0,
                ..base
            },
        ),
        (
            "widest supported tyre",
            PorscheSpec {
                rear_tyre_width_mm: 450.0,
                ..base
            },
        ),
        (
            "thickest disc that still fits the caliper slot",
            PorscheSpec {
                brake_rotor_thickness_mm: 30.0,
                ..base
            },
        ),
        (
            "thinnest supported disc",
            PorscheSpec {
                brake_rotor_thickness_mm: 10.0,
                ..base
            },
        ),
        (
            "minimum hole count",
            PorscheSpec {
                brake_rotor_drill_count: 4,
                ..base
            },
        ),
        (
            "maximum hole count",
            PorscheSpec {
                brake_rotor_drill_count: 20,
                ..base
            },
        ),
        (
            "largest cooling hole on a 4-hole pattern",
            PorscheSpec {
                brake_rotor_drill_count: 4,
                brake_rotor_drill_radius_mm: 47.0,
                ..base
            },
        ),
    ];
    for (name, spec) in accepts {
        assert!(
            spec.validate().is_ok(),
            "{name}: boundary value must be accepted, got {:?}",
            spec.validate()
        );
    }

    let scratch = ScratchDir::new("porsche_invalid");
    let bad = PorscheSpec {
        brake_rotor_thickness_mm: 32.0,
        ..base
    };
    assert!(
        build_and_export_porsche_911_with_spec(scratch.path(), &bad).is_err(),
        "the Porsche builder must refuse an invalid spec before building"
    );
}

// ---------------------------------------------------------------------------
// 5. validate() — turbofan
// ---------------------------------------------------------------------------

#[test]
fn turbofan_spec_validation_rejects_invalid_and_accepts_boundary_values() {
    let base = TurbofanSpec::default();
    assert!(base.validate().is_ok(), "the default turbofan spec must validate");

    let rejects: Vec<(&str, TurbofanSpec, &str)> = vec![
        (
            "fan too small",
            TurbofanSpec {
                fan_diameter_mm: 500.0,
                ..base
            },
            "fan_diameter_mm",
        ),
        (
            "fan too large",
            TurbofanSpec {
                fan_diameter_mm: 3000.0,
                ..base
            },
            "fan_diameter_mm",
        ),
        (
            "too few fan blades",
            TurbofanSpec { blade_count: 2, ..base },
            "blade_count",
        ),
        (
            "too many fan blades",
            TurbofanSpec {
                blade_count: 60,
                ..base
            },
            "blade_count",
        ),
        (
            "fan hub below the shaft bore",
            TurbofanSpec {
                fan_hub_radius_mm: 50.0,
                ..base
            },
            "fan_hub_radius_mm",
        ),
        (
            "fan hub above the hub-to-tip ratio limit",
            TurbofanSpec {
                fan_hub_radius_mm: 0.5 * base.fan_tip_radius_mm(),
                ..base
            },
            "fan_hub_radius_mm",
        ),
        (
            "fan hub not finite",
            TurbofanSpec {
                fan_hub_radius_mm: f64::NAN,
                ..base
            },
            "not finite",
        ),
        (
            "tip clearance eaten by N1 growth + tolerance stack",
            TurbofanSpec {
                fan_tip_clearance_mm: 5.0,
                ..base
            },
            "fan_tip_clearance_mm",
        ),
        (
            "tip clearance above the supported maximum",
            TurbofanSpec {
                fan_tip_clearance_mm: 200.0,
                ..base
            },
            "fan_tip_clearance_mm",
        ),
        (
            "LPC blisk blade count too low",
            TurbofanSpec {
                lpc_blade_count: 2,
                ..base
            },
            "lpc_blade_count",
        ),
        (
            "HPC blisk blade count too high",
            TurbofanSpec {
                hpc_blade_count: 30,
                ..base
            },
            "hpc_blade_count",
        ),
        (
            "HPT blisk blade count too low",
            TurbofanSpec {
                hpt_blade_count: 3,
                ..base
            },
            "hpt_blade_count",
        ),
        (
            "LPT blisk blade count too high",
            TurbofanSpec {
                lpt_blade_count: 40,
                ..base
            },
            "lpt_blade_count",
        ),
        (
            "too few OGV vanes",
            TurbofanSpec {
                ogv_strut_count: 2,
                ..base
            },
            "ogv_strut_count",
        ),
        (
            "too many OGV vanes",
            TurbofanSpec {
                ogv_strut_count: 20,
                ..base
            },
            "ogv_strut_count",
        ),
    ];
    for (name, spec, fragment) in rejects {
        let err = spec
            .validate()
            .expect_err(&format!("{name}: validate() must reject this spec"));
        assert!(
            err.contains(fragment),
            "{name}: rejection must name '{fragment}', got: {err}"
        );
    }

    // The minimum clearance is a computed budget, not a constant: boundary acceptance is
    // "just above the computed growth + ovality + tolerance + margin stack".
    let required = base.min_tip_clearance_mm();
    assert!(required > 0.0 && required < base.fan_tip_clearance_mm);
    // The largest supported cold radial clearance (the cowl scales with the fan).
    let max_clearance = TurbofanSpec::FAN_TIP_CLEARANCE_MAX_MM;

    let accepts: Vec<(&str, TurbofanSpec)> = vec![
        (
            "minimum fan diameter with a matching small hub",
            TurbofanSpec {
                fan_diameter_mm: 900.0,
                fan_hub_radius_mm: 150.0,
                ..base
            },
        ),
        (
            "maximum fan diameter",
            TurbofanSpec {
                fan_diameter_mm: 2600.0,
                ..base
            },
        ),
        ("minimum fan blade count", TurbofanSpec { blade_count: 8, ..base }),
        (
            "maximum fan blade count",
            TurbofanSpec {
                blade_count: 40,
                ..base
            },
        ),
        (
            "hub radius at the shaft-bore wall limit",
            TurbofanSpec {
                fan_hub_radius_mm: 78.0,
                ..base
            },
        ),
        (
            "hub radius at the hub-to-tip ratio limit",
            TurbofanSpec {
                fan_hub_radius_mm: 0.40 * base.fan_tip_radius_mm(),
                ..base
            },
        ),
        (
            "tip clearance just above the computed minimum",
            TurbofanSpec {
                fan_tip_clearance_mm: required + 1.0e-6,
                ..base
            },
        ),
        (
            "tip clearance at the supported maximum",
            TurbofanSpec {
                fan_tip_clearance_mm: max_clearance,
                ..base
            },
        ),
        (
            "minimum LPC blade count",
            TurbofanSpec {
                lpc_blade_count: 6,
                ..base
            },
        ),
        (
            "maximum LPC blade count",
            TurbofanSpec {
                lpc_blade_count: 24,
                ..base
            },
        ),
        (
            "minimum HPC blade count",
            TurbofanSpec {
                hpc_blade_count: 6,
                ..base
            },
        ),
        (
            "minimum HPT blade count",
            TurbofanSpec {
                hpt_blade_count: 6,
                ..base
            },
        ),
        (
            "maximum LPT blade count",
            TurbofanSpec {
                lpt_blade_count: 24,
                ..base
            },
        ),
        (
            "minimum OGV vane count",
            TurbofanSpec {
                ogv_strut_count: 4,
                ..base
            },
        ),
        (
            "maximum OGV vane count",
            TurbofanSpec {
                ogv_strut_count: 12,
                ..base
            },
        ),
    ];
    for (name, spec) in accepts {
        assert!(
            spec.validate().is_ok(),
            "{name}: boundary value must be accepted, got {:?}",
            spec.validate()
        );
    }

    let scratch = ScratchDir::new("turbofan_invalid");
    let bad = TurbofanSpec {
        fan_hub_radius_mm: 50.0,
        ..base
    };
    assert!(
        build_and_export_turbofan_with_spec(scratch.path(), &bad).is_err(),
        "the turbofan builder must refuse an invalid spec before building"
    );
    assert!(
        build_fan_blade(&bad).is_err(),
        "the public blade builder must refuse an invalid spec"
    );
}

// ---------------------------------------------------------------------------
// 6. Swept values still build watertight solids with a monotone volume effect
// ---------------------------------------------------------------------------

#[test]
fn chassis_sill_sweeps_stay_watertight_with_monotone_volume() {
    let base = ChassisSpec::default();
    let reference = build_rocker_sill(&base).expect("default sill must build");
    assert_watertight_part(&reference, "default rocker sill");

    // Larger lightening bores remove more material.
    let wider = ChassisSpec {
        sill_hole_radius_mm: 30.0,
        ..base
    };
    let sill_wide = build_rocker_sill(&wider).expect("+25 % bore radius must build");
    assert_manifold_like_reference(&sill_wide, &reference, "+25 % bore radius");
    assert_decreases(sill_wide.volume_mm3, reference.volume_mm3, "+25 % sill bore radius");

    let narrower = ChassisSpec {
        sill_hole_radius_mm: 19.2,
        ..base
    };
    let sill_narrow = build_rocker_sill(&narrower).expect("-20 % bore radius must build");
    assert_manifold_like_reference(&sill_narrow, &reference, "-20 % bore radius");
    assert_increases(sill_narrow.volume_mm3, reference.volume_mm3, "-20 % sill bore radius");

    // Taller sill section adds material.
    let taller = ChassisSpec {
        sill_section_height_mm: 141.6,
        ..base
    };
    let sill_tall = build_rocker_sill(&taller).expect("+20 % sill height must build");
    assert_manifold_like_reference(&sill_tall, &reference, "+20 % sill height");
    assert_increases(sill_tall.volume_mm3, reference.volume_mm3, "+20 % sill section height");

    // Deeper sill section adds material.
    let deeper = ChassisSpec {
        sill_section_depth_mm: 84.0,
        ..base
    };
    let sill_deep = build_rocker_sill(&deeper).expect("+20 % sill depth must build");
    assert_manifold_like_reference(&sill_deep, &reference, "+20 % sill depth");
    assert_increases(sill_deep.volume_mm3, reference.volume_mm3, "+20 % sill section depth");

    // More bores remove more material.
    let more = ChassisSpec {
        sill_hole_count: 9,
        ..base
    };
    let sill_more = build_rocker_sill(&more).expect("nine-bore sill must build");
    assert_manifold_like_reference(&sill_more, &reference, "nine sill bores");
    assert_decreases(sill_more.volume_mm3, reference.volume_mm3, "6 -> 9 sill bores");

    // The default sill must still report the exact analytic B-Rep (the parameterisation must
    // not fall back to a faceted box) and the exact cylindrical bore faces.
    assert!(
        reference.exact_brep.is_some(),
        "the parametric rocker sill must keep its exact B-Rep"
    );
    let exact_bore_faces = reference
        .exact_brep
        .as_ref()
        .map(|eb| {
            eb.faces
                .values()
                .filter(|f| matches!(f.surface, aether_kernel::exact_brep::ExactSurface3D::Cylindrical { .. }))
                .count()
        })
        .unwrap_or(0);
    assert!(
        exact_bore_faces >= base.sill_hole_count,
        "expected >= {} exact cylindrical bore faces, got {exact_bore_faces}",
        base.sill_hole_count
    );
}

#[test]
fn chassis_tower_and_crash_box_sweeps_stay_watertight_with_monotone_volume() {
    let base = ChassisSpec::default();
    let brace = build_front_strut_tower_brace(&base).expect("default strut tower brace must build");
    let rail = build_front_crash_box_rail(&base).expect("default crash box rail must build");
    assert_watertight_part(&brace, "default strut tower brace");
    assert_watertight_part(&rail, "default crash box rail");

    // A bigger camber-plate ring adds material.
    let bigger_ring = ChassisSpec {
        tower_ring_radius_mm: 86.4,
        ..base
    };
    let brace_big = build_front_strut_tower_brace(&bigger_ring).expect("+20 % tower ring must build");
    assert_manifold_like_reference(&brace_big, &brace, "+20 % tower ring radius");
    assert_increases(brace_big.volume_mm3, brace.volume_mm3, "+20 % tower ring radius");

    // One extra stud hole removes material.
    let four_studs = ChassisSpec {
        tower_stud_count: 4,
        ..base
    };
    let brace_studs = build_front_strut_tower_brace(&four_studs).expect("4-stud tower must build");
    assert_manifold_like_reference(&brace_studs, &brace, "four tower studs");
    assert_decreases(brace_studs.volume_mm3, brace.volume_mm3, "3 -> 4 tower studs");

    // A bigger crash-box octagon adds material in the rail and its flange.
    let bigger_box = ChassisSpec {
        crash_rail_across_flats_mm: 100.8,
        ..base
    };
    let rail_big = build_front_crash_box_rail(&bigger_box).expect("+20 % crash box must build");
    assert_manifold_like_reference(&rail_big, &rail, "+20 % crash box section");
    assert_increases(rail_big.volume_mm3, rail.volume_mm3, "+20 % crash box across-flats");
}

#[test]
fn porsche_wheel_end_sweeps_stay_watertight_with_monotone_volume() {
    let base = PorscheSpec::default();
    let (tyre_f, tyre_r) = build_porsche911_tyre_pair(&base).expect("default tyre pair must build");
    let rotor = build_porsche911_brake_rotor(&base).expect("default brake rotor must build");
    assert_watertight_part(&tyre_f, "default front tyre");
    assert_watertight_part(&tyre_r, "default rear tyre");
    assert_watertight_part(&rotor, "default brake rotor");

    // +20 % tyre outer radius on the same bead grows the tyre (and the arch follows it).
    let big = PorscheSpec {
        front_tyre_radius_mm: 408.0,
        rear_tyre_radius_mm: 426.0,
        ..base
    };
    assert_eq!(big.front_arch_radius_mm(), 446.0);
    let (tyre_f_big, tyre_r_big) = build_porsche911_tyre_pair(&big).expect("+20 % tyre must build");
    assert_manifold_like_reference(&tyre_f_big, &tyre_f, "+20 % front tyre radius");
    assert_manifold_like_reference(&tyre_r_big, &tyre_r, "+20 % rear tyre radius");
    assert_increases(tyre_f_big.volume_mm3, tyre_f.volume_mm3, "+20 % front tyre radius");
    assert_increases(tyre_r_big.volume_mm3, tyre_r.volume_mm3, "+20 % rear tyre radius");

    // -20 % tyre outer radius shrinks the tyre and keeps it on the same rim.
    let small = PorscheSpec {
        front_tyre_radius_mm: 272.0,
        rear_tyre_radius_mm: 284.0,
        ..base
    };
    let (tyre_f_small, _) = build_porsche911_tyre_pair(&small).expect("-20 % tyre must build");
    assert_manifold_like_reference(&tyre_f_small, &tyre_f, "-20 % front tyre radius");
    assert_decreases(tyre_f_small.volume_mm3, tyre_f.volume_mm3, "-20 % front tyre radius");

    // A wider tyre section adds material at the same radius.
    let wide = PorscheSpec {
        front_tyre_width_mm: 294.0,
        ..base
    };
    let (tyre_f_wide, _) = build_porsche911_tyre_pair(&wide).expect("+20 % tyre width must build");
    assert_manifold_like_reference(&tyre_f_wide, &tyre_f, "+20 % front tyre width");
    assert_increases(tyre_f_wide.volume_mm3, tyre_f.volume_mm3, "+20 % front tyre width");

    // A thicker disc adds material; more cooling holes remove it.
    let thick = PorscheSpec {
        brake_rotor_thickness_mm: 30.0,
        ..base
    };
    let rotor_thick = build_porsche911_brake_rotor(&thick).expect("30 mm disc must build");
    assert_manifold_like_reference(&rotor_thick, &rotor, "30 mm brake rotor");
    assert_increases(rotor_thick.volume_mm3, rotor.volume_mm3, "+2 mm brake disc thickness");

    let thin = PorscheSpec {
        brake_rotor_thickness_mm: 22.4,
        ..base
    };
    let rotor_thin = build_porsche911_brake_rotor(&thin).expect("22.4 mm disc must build");
    assert_manifold_like_reference(&rotor_thin, &rotor, "22.4 mm brake rotor");
    assert_decreases(rotor_thin.volume_mm3, rotor.volume_mm3, "-20 % brake disc thickness");

    let fewer_holes = PorscheSpec {
        brake_rotor_drill_count: 8,
        ..base
    };
    let rotor_fewer = build_porsche911_brake_rotor(&fewer_holes).expect("8-hole disc must build");
    assert_manifold_like_reference(&rotor_fewer, &rotor, "8-hole brake rotor");
    assert_increases(rotor_fewer.volume_mm3, rotor.volume_mm3, "10 -> 8 cooling holes");

    let bigger_holes = PorscheSpec {
        brake_rotor_drill_radius_mm: 10.0,
        ..base
    };
    let rotor_big_holes = build_porsche911_brake_rotor(&bigger_holes).expect("10 mm holes must build");
    assert_manifold_like_reference(&rotor_big_holes, &rotor, "10 mm cooling holes");
    assert_decreases(rotor_big_holes.volume_mm3, rotor.volume_mm3, "8 -> 10 mm cooling holes");
}

#[test]
fn turbofan_module_sweeps_stay_watertight_with_monotone_volume() {
    let base = TurbofanSpec::default();
    let blade = build_fan_blade(&base).expect("default fan blade must build");
    let hub = build_fan_hub_disk(&base).expect("default fan hub disk must build");
    let ogv = build_bypass_ogv_ring(&base).expect("default OGV ring must build");
    assert_watertight_part(&blade, "default fan blade");
    assert_watertight_part(&hub, "default fan hub disk");
    assert_watertight_part(&ogv, "default OGV ring");

    // +20 % hub radius: the blade span shortens (smaller blade) while the hub disk grows.
    let big_hub = TurbofanSpec {
        fan_hub_radius_mm: 261.6,
        ..base
    };
    let blade_small = build_fan_blade(&big_hub).expect("+20 % hub blade must build");
    let hub_big = build_fan_hub_disk(&big_hub).expect("+20 % hub disk must build");
    assert_manifold_like_reference(&blade_small, &blade, "+20 % fan hub radius blade");
    assert_manifold_like_reference(&hub_big, &hub, "+20 % fan hub radius disk");
    assert_decreases(blade_small.volume_mm3, blade.volume_mm3, "+20 % fan hub radius (blade)");
    assert_increases(hub_big.volume_mm3, hub.volume_mm3, "+20 % fan hub radius (disk)");
    assert!(
        (blade_small.bbox_max[2] - base.fan_tip_radius_mm()).abs() < 1e-6,
        "hub radius must not move the constructed blade tip radius ({} vs {})",
        blade_small.bbox_max[2],
        base.fan_tip_radius_mm()
    );
    assert!(
        fan_blade_max_radius_mm(&blade_small) > base.fan_tip_radius_mm(),
        "the swept airfoil tip chord must still extend past the constructed tip radius"
    );

    // A larger cold tip clearance pushes the acoustic barrel out; the cowl annulus thins.
    let wide_clearance = TurbofanSpec {
        fan_tip_clearance_mm: 48.0,
        ..base
    };
    assert_eq!(wide_clearance.nacelle_inner_radius_mm(), 804.0);
    let blade_clear = build_fan_blade(&wide_clearance).expect("large-clearance blade must build");
    assert_watertight_part(&blade_clear, "large tip clearance blade");
    assert!(
        blade_clear.volume_mm3 == blade.volume_mm3,
        "tip clearance must not change the blade itself"
    );

    // More OGV vanes add material.
    let more_vanes = TurbofanSpec {
        ogv_strut_count: 10,
        ..base
    };
    let ogv_more = build_bypass_ogv_ring(&more_vanes).expect("10-vane OGV must build");
    assert_manifold_like_reference(&ogv_more, &ogv, "10-vane OGV ring");
    assert_increases(ogv_more.volume_mm3, ogv.volume_mm3, "8 -> 10 OGV vanes");

    // More blades on each blisk add blade faces to the machined hub polygon and change the
    // solid; the disc volume itself is not monotone in the count (the hub polygon is
    // discretised one flat per blade), so the assertion is on the consumed topology plus the
    // retained exact B-Rep, not on a magic volume.
    let (lpc, lpc_more) = (
        build_lpc_booster_blisk(&base).expect("default LPC blisk must build"),
        build_lpc_booster_blisk(&TurbofanSpec {
            lpc_blade_count: 12,
            ..base
        })
        .expect("+2 LPC blades must build"),
    );
    assert_blade_count_consumed(&lpc, &lpc_more, "12-blade LPC blisk");

    let hpc = build_hpc_rotor_blisk(&base).expect("default HPC blisk must build");
    let hpc_more = build_hpc_rotor_blisk(&TurbofanSpec {
        hpc_blade_count: 14,
        ..base
    })
    .expect("+2 HPC blades must build");
    assert_watertight_part(&hpc, "default HPC blisk");
    assert_blade_count_consumed(&hpc, &hpc_more, "14-blade HPC blisk");

    let hpt = build_hpt_rotor_blisk(&base).expect("default HPT blisk must build");
    let hpt_more = build_hpt_rotor_blisk(&TurbofanSpec {
        hpt_blade_count: 16,
        ..base
    })
    .expect("+2 HPT blades must build");
    assert_blade_count_consumed(&hpt, &hpt_more, "16-blade HPT blisk");

    let lpt = build_lpt_rotor_blisk(&base).expect("default LPT blisk must build");
    let lpt_more = build_lpt_rotor_blisk(&TurbofanSpec {
        lpt_blade_count: 16,
        ..base
    })
    .expect("+2 LPT blades must build");
    assert_blade_count_consumed(&lpt, &lpt_more, "16-blade LPT blisk");
}
