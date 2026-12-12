//! Involute gears, helical sweeps and metric threads (WP-I8, contract v3.9 D22).
//!
//! Three true-B-Rep constructions live here; all of them are built by the OCCT bridge in
//! `src/gear_ffi.cpp` and handed back as STEP bytes, which are then re-imported into the kernel
//! handle table with `cadrum::Solid::read_step` (the same lossless in-process transfer WP-K8
//! uses for NURBS). Nothing in this module samples a polygon and calls it geometry:
//!
//! * `involute_gear_solid` — the tooth flanks are B-spline curves interpolating the **exact
//!   involute of the base circle**; tip and root lands are exact circular arcs; the root-to-base
//!   connection is an exact line. The profile is extruded to a true solid.
//! * `helical_solid` — the screw sweep of a closed planar profile: exact-helix curves, ruled
//!   B-spline lateral faces, planar end caps.
//! * `metric_thread_solid` — a core cylinder cut by the screw-swept groove between the thread
//!   turns, i.e. a real helical thread. A plain cylinder is never returned in its place.
//!
//! # Why a dedicated native bridge
//!
//! `cadrum` 0.9.2 has no involute, helix or thread constructor. The only way to get a *true*
//! curve/surface body is to call OCCT's `Geom_BSplineCurve` / `Geom_BSplineSurface` /
//! `BRepPrimAPI_MakePrism` / `BRepAlgoAPI_Cut` directly. The historical
//! `mechanical_features::involute_gear_brep` builds the same nominal profile as a polygon with
//! four samples per flank and extrudes it into planes only — that is the faceted approximation
//! register S3 rejects, and it is *not* what this module returns.
//!
//! # Honesty rules (contract D17)
//!
//! * Every parameter is validated; a non-physical specification is an explicit `Err` naming the
//!   parameter. Nothing is silently clamped or repaired.
//! * If the native bridge is not available in this build (no MSVC toolchain, non-Windows target,
//!   or the crate was compiled without the `occt` feature) the call is an explicit `Err` — never a
//!   faceted stand-in and never a silent success.
//! * The mass properties measured before and after the STEP transfer must agree; a transfer that
//!   changed the body is refused instead of being handed to the caller as "the same body".
#![cfg_attr(not(feature = "occt"), allow(dead_code))]

use aether_contracts::{HelicalSweepSpec, InvoluteGearSpec, MetricThreadSpec};

#[cfg(all(feature = "occt", has_nurbs_ffi))]
use std::os::raw::c_int;

/// ISO 68-1 basic-profile pitch-diameter coefficient (`d2 = d - 0.649519... * p`).
const ISO_PITCH_DIAMETER_COEFFICIENT: f64 = 0.649_519_052_838_329;
/// ISO 68-1 basic-profile minor-diameter coefficient (`d1 = d - 1.0825317... * p`).
const ISO_MINOR_DIAMETER_COEFFICIENT: f64 = 1.082_531_754_730_548_3;

/// A built body: OCCT mass properties (mm³ / mm²) and the STEP serialisation.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
pub(crate) struct BuiltBody {
    pub volume_mm3: f64,
    pub area_mm2: f64,
    pub step_bytes: Vec<u8>,
}

/// The C ABI mirrored from `src/gear_ffi.cpp`.
#[cfg(all(feature = "occt", has_nurbs_ffi))]
mod ffi {
    use std::os::raw::c_char;

    extern "C" {
        pub fn aether_gear_build_step(
            kind: i32,
            parameters: *const f64,
            out_volume: *mut f64,
            out_area: *mut f64,
            out_bytes: *mut *mut u8,
            out_length: *mut usize,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;

        pub fn aether_gear_free(bytes: *mut u8);
    }
}

// ---------------------------------------------------------------------------------------------
// Validation shared by every build family (so the analytic build rejects the same specs with the
// same reasons instead of a generic "unsupported").
// ---------------------------------------------------------------------------------------------

/// Validates an [`InvoluteGearSpec`] and returns the derived gear geometry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GearGeometry {
    pub teeth: u32,
    pub bore_radius_mm: f64,
    pub base_radius_mm: f64,
    pub tip_radius_mm: f64,
    pub root_radius_mm: f64,
    /// Half tooth angle at the base circle (radians).
    pub psi_base: f64,
}

/// Validates the gear specification; every rejection names the offending parameter.
pub(crate) fn validate_gear(spec: &InvoluteGearSpec, op: &str) -> Result<GearGeometry, String> {
    let module = spec.module_mm;
    if !module.is_finite() || module <= 0.0 {
        return Err(format!(
            "{op}: module_mm must be a finite positive length, got {module}"
        ));
    }
    if spec.teeth < 6 {
        return Err(format!(
            "{op}: teeth must be >= 6 (a positive addendum needs a real base circle), got {}",
            spec.teeth
        ));
    }
    if !spec.pressure_angle_deg.is_finite() || spec.pressure_angle_deg <= 0.0 || spec.pressure_angle_deg >= 60.0 {
        return Err(format!(
            "{op}: pressure_angle_deg must be in (0, 60) degrees, got {}",
            spec.pressure_angle_deg
        ));
    }
    if !spec.face_width_mm.is_finite() || spec.face_width_mm <= 0.0 {
        return Err(format!(
            "{op}: face_width_mm must be a finite positive length, got {}",
            spec.face_width_mm
        ));
    }
    if !spec.profile_shift.is_finite() || spec.profile_shift.abs() > 1.0 {
        return Err(format!(
            "{op}: profile_shift must be finite and within [-1, 1], got {}",
            spec.profile_shift
        ));
    }
    if !spec.backlash_mm.is_finite() || spec.backlash_mm < 0.0 {
        return Err(format!(
            "{op}: backlash_mm must be finite and >= 0, got {}",
            spec.backlash_mm
        ));
    }
    if !spec.bore_radius_mm.is_finite() || spec.bore_radius_mm < 0.0 {
        return Err(format!(
            "{op}: bore_radius_mm must be finite and >= 0, got {}",
            spec.bore_radius_mm
        ));
    }

    let alpha = spec.pressure_angle_deg.to_radians();
    let pitch_radius = 0.5 * module * f64::from(spec.teeth);
    let base_radius = pitch_radius * alpha.cos();
    let tip_radius = pitch_radius + module * (1.0 + spec.profile_shift);
    let root_radius = pitch_radius - module * (1.25 - spec.profile_shift);
    if !(root_radius.is_finite() && root_radius > 0.0) {
        return Err(format!(
            "{op}: the root circle collapses to radius {root_radius} (teeth/module/profile_shift)"
        ));
    }
    if !(tip_radius.is_finite() && tip_radius > base_radius) {
        return Err(format!(
            "{op}: the tip circle ({tip_radius}) must lie above the base circle ({base_radius})"
        ));
    }
    if spec.bore_radius_mm > 0.0 && spec.bore_radius_mm >= root_radius - 0.5 * module {
        return Err(format!(
            "{op}: bore_radius_mm {} leaves no material under the tooth roots (root radius {root_radius})",
            spec.bore_radius_mm
        ));
    }
    let half_thickness = std::f64::consts::FRAC_PI_4 + spec.profile_shift * alpha.tan();
    let mut psi_pitch = half_thickness / (0.5 * f64::from(spec.teeth));
    psi_pitch -= 0.5 * spec.backlash_mm / pitch_radius;
    if !(psi_pitch.is_finite() && psi_pitch > 0.0) {
        return Err(format!(
            "{op}: backlash_mm {} removes the entire tooth thickness at the pitch circle",
            spec.backlash_mm
        ));
    }
    let inv_alpha = alpha.tan() - alpha;
    Ok(GearGeometry {
        teeth: spec.teeth,
        bore_radius_mm: spec.bore_radius_mm,
        base_radius_mm: base_radius,
        tip_radius_mm: tip_radius,
        root_radius_mm: root_radius,
        psi_base: psi_pitch + inv_alpha,
    })
}

/// The radial centroid of a regular `segments`-gon inscribed in a circle of radius `profile_radius`
/// whose centre sits at `coil_radius` from the axis: the centroid is the circle centre, so it is
/// exactly `coil_radius`. Exposed so the witness test can state the oracle from the same definition
/// the backend uses — the *area* stays an independent closed form in the test.
pub fn helical_profile_area(profile_radius_mm: f64, segments: u32) -> f64 {
    let segments = f64::from(segments.max(3));
    0.5 * segments * profile_radius_mm * profile_radius_mm * (2.0 * std::f64::consts::PI / segments).sin()
}

/// Validates a [`HelicalSweepSpec`].
pub(crate) fn validate_helical(spec: &HelicalSweepSpec, op: &str) -> Result<(), String> {
    if !spec.coil_radius_mm.is_finite() || spec.coil_radius_mm <= 0.0 {
        return Err(format!(
            "{op}: coil_radius_mm must be a finite positive length, got {}",
            spec.coil_radius_mm
        ));
    }
    if !spec.profile_radius_mm.is_finite() || spec.profile_radius_mm <= 0.0 {
        return Err(format!(
            "{op}: profile_radius_mm must be a finite positive length, got {}",
            spec.profile_radius_mm
        ));
    }
    if spec.profile_radius_mm >= spec.coil_radius_mm {
        return Err(format!(
            "{op}: profile_radius_mm {} must be smaller than coil_radius_mm {} (the profile would \
             cross the axis)",
            spec.profile_radius_mm, spec.coil_radius_mm
        ));
    }
    if !(8..=512).contains(&spec.profile_segments) {
        return Err(format!(
            "{op}: profile_segments must be within [8, 512], got {}",
            spec.profile_segments
        ));
    }
    if !spec.pitch_mm.is_finite() || spec.pitch_mm <= 0.0 {
        return Err(format!(
            "{op}: pitch_mm must be a finite positive length, got {}",
            spec.pitch_mm
        ));
    }
    if spec.pitch_mm <= 2.0 * spec.profile_radius_mm {
        return Err(format!(
            "{op}: pitch_mm {} must exceed the profile diameter {} (adjacent turns would overlap)",
            spec.pitch_mm,
            2.0 * spec.profile_radius_mm
        ));
    }
    if !spec.turns.is_finite() || spec.turns < 1.0 {
        return Err(format!("{op}: turns must be finite and >= 1, got {}", spec.turns));
    }
    if (spec.turns - spec.turns.round()).abs() > 1e-9 {
        return Err(format!(
            "{op}: turns must be an integer number of turns so the end caps are planar, got {}",
            spec.turns
        ));
    }
    Ok(())
}

/// The derived metric-thread geometry, mirroring the ISO 68-1 basic profile.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ThreadGeometry {
    pub pitch_mm: f64,
    pub length_mm: f64,
    pub major_radius_mm: f64,
    pub minor_radius_mm: f64,
    pub pitch_diameter_mm: f64,
    pub turns: f64,
}

/// Validates a [`MetricThreadSpec`].
pub(crate) fn validate_thread(spec: &MetricThreadSpec, op: &str) -> Result<ThreadGeometry, String> {
    if !spec.nominal_diameter_mm.is_finite() || spec.nominal_diameter_mm <= 0.0 {
        return Err(format!(
            "{op}: nominal_diameter_mm must be a finite positive length, got {}",
            spec.nominal_diameter_mm
        ));
    }
    if !spec.pitch_mm.is_finite() || spec.pitch_mm <= 0.0 {
        return Err(format!(
            "{op}: pitch_mm must be a finite positive length, got {}",
            spec.pitch_mm
        ));
    }
    if !spec.length_mm.is_finite() || spec.length_mm <= 0.0 {
        return Err(format!(
            "{op}: length_mm must be a finite positive length, got {}",
            spec.length_mm
        ));
    }
    let turns = spec.length_mm / spec.pitch_mm;
    if (turns - turns.round()).abs() > 1e-9 {
        return Err(format!(
            "{op}: length_mm {} must be an integer number of pitches ({} x pitch) so the thread end \
             faces are planar",
            spec.length_mm,
            turns.round()
        ));
    }
    if turns < 1.0 {
        return Err(format!(
            "{op}: length_mm must cover at least one full pitch, got {turns} turns"
        ));
    }
    let minor_radius = 0.5 * (spec.nominal_diameter_mm - ISO_MINOR_DIAMETER_COEFFICIENT * spec.pitch_mm);
    if minor_radius <= 0.0 || !minor_radius.is_finite() {
        return Err(format!(
            "{op}: pitch_mm {} is too coarse for nominal_diameter_mm {} (the minor radius collapses)",
            spec.pitch_mm, spec.nominal_diameter_mm
        ));
    }
    Ok(ThreadGeometry {
        pitch_mm: spec.pitch_mm,
        length_mm: spec.length_mm,
        major_radius_mm: 0.5 * spec.nominal_diameter_mm,
        minor_radius_mm: minor_radius,
        pitch_diameter_mm: spec.nominal_diameter_mm - ISO_PITCH_DIAMETER_COEFFICIENT * spec.pitch_mm,
        turns,
    })
}

/// Flat parameter vector for the C ABI (unused slots are zero).
pub(crate) fn gear_parameters(spec: &InvoluteGearSpec) -> [f64; 7] {
    [
        spec.module_mm,
        f64::from(spec.teeth),
        spec.pressure_angle_deg,
        spec.face_width_mm,
        spec.bore_radius_mm,
        spec.profile_shift,
        spec.backlash_mm,
    ]
}

pub(crate) fn helical_parameters(spec: &HelicalSweepSpec) -> [f64; 6] {
    [
        spec.coil_radius_mm,
        spec.profile_radius_mm,
        f64::from(spec.profile_segments),
        spec.pitch_mm,
        spec.turns,
        if spec.right_hand { 1.0 } else { 0.0 },
    ]
}

pub(crate) fn thread_parameters(spec: &MetricThreadSpec) -> [f64; 4] {
    [
        spec.nominal_diameter_mm,
        spec.pitch_mm,
        spec.length_mm,
        if spec.right_hand { 1.0 } else { 0.0 },
    ]
}

// ---------------------------------------------------------------------------------------------
// Native bridge: build the body, import the OCCT STEP transfer into the handle table.
// ---------------------------------------------------------------------------------------------

/// Builds the body through OCCT and returns its mass properties plus STEP bytes.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
fn build_through_occt(kind: i32, parameters: &[f64], op: &str) -> Result<BuiltBody, String> {
    build_through_bridge(kind, parameters, op)
}

#[cfg(all(feature = "occt", has_nurbs_ffi))]
fn build_through_bridge(kind: i32, parameters: &[f64], op: &str) -> Result<BuiltBody, String> {
    // WP-18.1: hold the process-wide OCCT lock across the FFI call itself, so a caller that
    // reaches this path from anywhere (not just the trait entry points) is still serialised.
    let _occt = crate::OcctProcessGuard::acquire();
    let mut volume_mm3 = 0.0_f64;
    let mut area_mm2 = 0.0_f64;
    let mut bytes: *mut u8 = std::ptr::null_mut();
    let mut length: usize = 0;
    let mut error = vec![0_i8; 2048];
    // SAFETY: every pointer handed to the C ABI borrows a slice that outlives this call; the
    // returned buffer is owned by the C allocator and released exactly once below.
    let status = unsafe {
        ffi::aether_gear_build_step(
            kind as c_int,
            parameters.as_ptr(),
            &mut volume_mm3,
            &mut area_mm2,
            &mut bytes,
            &mut length,
            error.as_mut_ptr(),
            error.len(),
        )
    };
    if status != 0 {
        let message = unsafe { std::ffi::CStr::from_ptr(error.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        if !bytes.is_null() {
            unsafe { ffi::aether_gear_free(bytes) };
        }
        let detail = if message.trim().is_empty() {
            "no diagnostic from the OCCT gear bridge".to_string()
        } else {
            message
        };
        return Err(format!("{op}: {detail}"));
    }
    if bytes.is_null() || length == 0 {
        if !bytes.is_null() {
            unsafe { ffi::aether_gear_free(bytes) };
        }
        return Err(format!("{op}: the OCCT gear bridge produced no STEP body"));
    }
    let step_bytes = unsafe { std::slice::from_raw_parts(bytes, length).to_vec() };
    unsafe { ffi::aether_gear_free(bytes) };
    if !volume_mm3.is_finite() || volume_mm3 <= 0.0 {
        return Err(format!(
            "{op}: the built body has no positive volume (got {volume_mm3} mm^3)"
        ));
    }
    if !area_mm2.is_finite() || area_mm2 <= 0.0 {
        return Err(format!(
            "{op}: the built body has no positive surface area (got {area_mm2} mm^2)"
        ));
    }
    Ok(BuiltBody {
        volume_mm3,
        area_mm2,
        step_bytes,
    })
}

#[cfg(not(all(feature = "occt", has_nurbs_ffi)))]
fn build_through_bridge(_kind: i32, _parameters: &[f64], op: &str) -> Result<BuiltBody, String> {
    Err(format!(
        "{op}: the OCCT involute-gear bridge is not available in this build (compiled without the \
         `has_nurbs_ffi` toolchain support); this backend refuses instead of approximating the \
         involute profile with a faceted flank"
    ))
}

/// Imports one STEP body (produced by the OCCT bridge in the same process) into the handle table.
#[cfg(feature = "occt")]
fn import_step_body(kernel: &crate::OcctKernel, step_bytes: &[u8], op: &str) -> Result<u64, String> {
    let mut cursor = std::io::Cursor::new(step_bytes);
    let mut solids = cadrum::Solid::read_step(&mut cursor)
        .map_err(|error| format!("{op}: re-importing the OCCT B-Rep failed: {error}"))?;
    match solids.len() {
        1 => Ok(kernel.insert_new(solids.remove(0))),
        0 => Err(format!("{op}: the OCCT body imported as no solid")),
        count => Err(format!(
            "{op}: the OCCT body imported as {count} solids; the trait returns a single handle"
        )),
    }
}

/// Imports the STEP body and verifies that the transfer preserved the OCCT mass properties.
#[cfg(feature = "occt")]
fn import_and_verify(kernel: &crate::OcctKernel, body: &BuiltBody, op: &str) -> Result<u64, String> {
    let handle = import_step_body(kernel, &body.step_bytes, op)?;
    let (volume, area) = kernel.with_solid(handle, |solid| (solid.volume(), solid.area()))?;
    let volume_tolerance = 1e-9 * body.volume_mm3.abs().max(1.0);
    if !volume.is_finite() || (volume - body.volume_mm3).abs() > volume_tolerance {
        return Err(format!(
            "{op}: the OCCT STEP transfer changed the body volume (pre-transfer {:.9} mm^3, \
             imported {:.9} mm^3); the transfer is not lossless, so the handle is refused",
            body.volume_mm3, volume
        ));
    }
    let area_tolerance = 1e-9 * body.area_mm2.abs().max(1.0);
    if !area.is_finite() || (area - body.area_mm2).abs() > area_tolerance {
        return Err(format!(
            "{op}: the OCCT STEP transfer changed the body surface area (pre-transfer {:.9} mm^2, \
             imported {:.9} mm^2); the transfer is not lossless, so the handle is refused",
            body.area_mm2, area
        ));
    }
    Ok(handle)
}

/// `GeometryKernelTrait::involute_gear_solid` for the OCCT backend (contract v3.9 D22 #1).
#[cfg(feature = "occt")]
pub(crate) fn kernel_involute_gear_solid(kernel: &crate::OcctKernel, spec: &InvoluteGearSpec) -> Result<u64, String> {
    // WP-18.1 (boundary 5): the whole build-and-import sequence, including the `cadrum` STEP
    // transfer on either side, runs under the process-wide OCCT lock.
    let _occt = crate::OcctProcessGuard::acquire();
    let geometry = validate_gear(spec, "involute_gear_solid")?;
    // `validate_gear` already rejected every non-physical combination the bridge also rejects.
    let _ = geometry;
    let body = build_through_occt(0, &gear_parameters(spec), "involute_gear_solid")?;
    import_and_verify(kernel, &body, "involute_gear_solid")
}

/// `GeometryKernelTrait::helical_solid` for the OCCT backend (contract v3.9 D22 #2).
#[cfg(feature = "occt")]
pub(crate) fn kernel_helical_solid(kernel: &crate::OcctKernel, spec: &HelicalSweepSpec) -> Result<u64, String> {
    // WP-18.1 (boundary 5): see `kernel_involute_gear_solid`.
    let _occt = crate::OcctProcessGuard::acquire();
    validate_helical(spec, "helical_solid")?;
    let body = build_through_occt(1, &helical_parameters(spec), "helical_solid")?;
    import_and_verify(kernel, &body, "helical_solid")
}

/// `GeometryKernelTrait::metric_thread_solid` for the OCCT backend (contract v3.9 D22 #3).
#[cfg(feature = "occt")]
pub(crate) fn kernel_metric_thread_solid(kernel: &crate::OcctKernel, spec: &MetricThreadSpec) -> Result<u64, String> {
    // WP-18.1 (boundary 5): see `kernel_involute_gear_solid`.
    let _occt = crate::OcctProcessGuard::acquire();
    validate_thread(spec, "metric_thread_solid")?;
    let body = build_through_occt(2, &thread_parameters(spec), "metric_thread_solid")?;
    import_and_verify(kernel, &body, "metric_thread_solid")
}

// ---------------------------------------------------------------------------------------------
// Closed-form definitions of the same bodies, exposed for witnesses and callers.
//
// These are *independent* of the built B-Rep: they integrate the mathematical definition
// (involute profile, screw sweep) and are what `involute_gear_volume_matches_closed_form` and the
// helical/thread witnesses compare the measured OCCT volume against.
// ---------------------------------------------------------------------------------------------

/// Involute function `inv(t) = tan(t) - t`.
fn involute_function(angle: f64) -> f64 {
    angle.tan() - angle
}

/// Exact cross-section area of the gear definition in [`validate_gear`], in mm² (bore removed).
///
/// The body is a full disk of the root radius plus one tooth-shaped region per tooth above it.
/// For one tooth, with `theta(r) = psi_b - inv(acos(r_b/r))` the half tooth angle at radius `r`,
/// `r_0 = max(r_b, r_f)` (where the involute flank starts), `theta_0 = theta(r_0)` and
/// `I(r) = (r^2-r_b^2)^(3/2)/(3 r_b)`, Green's theorem on the tooth boundary gives
/// `A_tooth_above_root = r_a^2*theta_a + I(r_a) - I(r_0) - r_f^2*theta_0`
/// (both flanks contribute `I(r_a) - I(r_0)`, the tip arc `r_a^2*theta_a`, the root arc
/// `-r_f^2*theta_0`, the radial root segments zero). Hence
/// `A = pi*r_f^2 + z*A_tooth_above_root - pi*r_bore^2`.
pub fn involute_gear_profile_area(spec: &InvoluteGearSpec) -> Result<f64, String> {
    let gear = validate_gear(spec, "involute_gear_profile_area")?;
    let base = gear.base_radius_mm;
    let tip = gear.tip_radius_mm;
    let root = gear.root_radius_mm;
    let tip_alpha = (base / tip).acos();
    let theta_tip = gear.psi_base - involute_function(tip_alpha);
    let (_r0, theta0, i0) = if root > base {
        let root_alpha = (base / root).acos();
        let theta_root = gear.psi_base - involute_function(root_alpha);
        let i_root = (root * root - base * base).powf(1.5) / (3.0 * base);
        (root, theta_root, i_root)
    } else {
        (base, gear.psi_base, 0.0)
    };
    let i_tip = (tip * tip - base * base).powf(1.5) / (3.0 * base);
    let tooth_above_root = tip * tip * theta_tip + i_tip - i0 - root * root * theta0;
    let gear_area = std::f64::consts::PI * root * root + f64::from(gear.teeth) * tooth_above_root;
    let bore_area = std::f64::consts::PI * gear.bore_radius_mm * gear.bore_radius_mm;
    Ok(gear_area - bore_area)
}

/// Exact volume of the involute gear body in mm³: profile area × face width.
pub fn involute_gear_volume(spec: &InvoluteGearSpec) -> Result<f64, String> {
    Ok(involute_gear_profile_area(spec)? * spec.face_width_mm)
}

/// Radial centroid of the helical sweep profile polygon (a regular polygon centred on the coil
/// radius, so its centroid is exactly the coil radius).
pub fn helical_profile_centroid_radius(coil_radius_mm: f64) -> f64 {
    coil_radius_mm
}

/// Exact volume of the helical sweep body in mm³: `2*pi*turns*centroid_radius*profile_area`
/// (screw sweep of a planar area is the Pappus volume of one turn times the number of turns).
pub fn helical_solid_volume(spec: &HelicalSweepSpec) -> Result<f64, String> {
    validate_helical(spec, "helical_solid_volume")?;
    let area = helical_profile_area(spec.profile_radius_mm, spec.profile_segments);
    Ok(2.0 * std::f64::consts::PI * spec.turns * spec.coil_radius_mm * area)
}

/// Axial half-width of the ISO 68-1 external-thread ridge at radius `r` (mm).
fn thread_ridge_half_width(radius: f64, thread: &ThreadGeometry) -> f64 {
    0.25 * thread.pitch_mm + (thread.pitch_diameter_mm - 2.0 * radius) / (2.0 * 3.0_f64.sqrt())
}

/// Exact volume of the metric thread body in mm³.
///
/// The body is the core cylinder of minor radius `r_1` plus the helically swept ridge; a screw
/// sweep of a planar area `A` whose radial centroid is `r_c` encloses `2*pi*turns*r_c*A` (Pappus
/// per turn × turns), so the total is
/// `pi*r_1^2*length + 2*pi*turns*r_c*A_ridge`. The identically-equal "cylinder minus groove"
/// form is what the witness test recomputes as a cross-check.
pub fn metric_thread_volume(spec: &MetricThreadSpec) -> Result<f64, String> {
    let thread = validate_thread(spec, "metric_thread_volume")?;
    let inner = thread.minor_radius_mm;
    let outer = thread.major_radius_mm;
    let inner_half = thread_ridge_half_width(inner, &thread);
    let outer_half = thread_ridge_half_width(outer, &thread);
    let inner_width = 2.0 * inner_half;
    let outer_width = 2.0 * outer_half;
    // Trapezoid: radial extent [inner, outer], axial widths inner_width -> outer_width.
    let height = outer - inner;
    let area = 0.5 * (inner_width + outer_width) * height;
    let slope = (outer_width - inner_width) / height; // widens with radius
                                                      // Integral of r * width(r) dr over the trapezoid, divided by the area = radial centroid.
    let integral = inner_width * 0.5 * (outer * outer - inner * inner)
        + slope
            * ((outer * outer * outer - inner * inner * inner) / 3.0 - inner * (outer * outer - inner * inner) / 2.0);
    let centroid = integral / area;
    let core = std::f64::consts::PI * inner * inner * thread.length_mm;
    let ridge = 2.0 * std::f64::consts::PI * thread.turns * centroid * area;
    Ok(core + ridge)
}

/// Exact volume of the same thread body computed the other way: the major-radius cylinder minus
/// the screw-swept groove between the turns. The two forms are algebraically identical for the
/// ISO basic profile; the witness asserts that before using either as an oracle.
pub fn metric_thread_volume_from_groove(spec: &MetricThreadSpec) -> Result<f64, String> {
    let thread = validate_thread(spec, "metric_thread_volume_from_groove")?;
    let inner = thread.minor_radius_mm;
    let outer = thread.major_radius_mm + 0.05 * thread.pitch_mm;
    let groove_inner_width = thread.pitch_mm - 2.0 * thread_ridge_half_width(inner, &thread);
    let groove_outer_width = thread.pitch_mm - 2.0 * thread_ridge_half_width(outer, &thread);
    let height = outer - inner;
    let area = 0.5 * (groove_inner_width + groove_outer_width) * height;
    let slope = (groove_outer_width - groove_inner_width) / height;
    let integral = groove_inner_width * 0.5 * (outer * outer - inner * inner)
        + slope
            * ((outer * outer * outer - inner * inner * inner) / 3.0 - inner * (outer * outer - inner * inner) / 2.0);
    let centroid = integral / area;
    let cylinder = std::f64::consts::PI * thread.major_radius_mm.powi(2) * thread.length_mm;
    let groove = 2.0 * std::f64::consts::PI * thread.turns * centroid * area;
    Ok(cylinder - groove)
}
