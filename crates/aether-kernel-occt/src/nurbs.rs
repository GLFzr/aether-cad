//! NURBS control-net input (WP-K8, contract v3.6 D19).
//!
//! The user hands in a tensor-product control net (row-major, `nu` rows by `nv` columns), the two
//! polynomial degrees, the two **clamped expanded** knot vectors and optional weights. This module
//! validates the net, builds the exact `Geom_BSplineSurface` through the OCCT bridge in
//! `src/nurbs_ffi.cpp`, and turns the resulting true B-Rep into a kernel handle.
//!
//! # Why a dedicated OCCT bridge
//!
//! `cadrum` 0.9.2 exposes no control-net constructor (`Solid::bspline` interpolates *sample
//! points* instead), so the exact NURBS surface is built by OCCT directly. The body is then
//! serialised by OCCT's own STEP writer and re-imported with `cadrum::Solid::read_step`: that is a
//! lossless B-Rep transfer inside the same OCCT process (every `B_SPLINE_SURFACE` face survives —
//! the WP-K8 tests assert the STEP text really carries `B_SPLINE_SURFACE` entities), not a
//! tessellation. The alternative — feeding evaluated sample points to `cadrum::Solid::bspline` —
//! would silently substitute a *different* surface and is exactly the kind of LIE contract D17
//! forbids.
//!
//! # Input form (normative, contract v3.6 D19)
//!
//! * `control_points.len() == nu * nv`, row-major: index `u * nv + v`.
//! * `degree_u >= 1`, `degree_v >= 1`, `nu >= degree_u + 1`, `nv >= degree_v + 1`.
//! * `knots_u.len() == nu + degree_u + 1`, `knots_v.len() == nv + degree_v + 1`, non-decreasing,
//!   with multiplicity `degree + 1` at both ends (clamped form); interior multiplicities must stay
//!   between 1 and the degree.
//! * `weights`: `None` for the non-rational surface, or exactly `nu * nv` finite, strictly
//!   positive values. A zero/negative weight is an `Err`, never a silent repair.
//! * A **closed** patch is expressed by *coinciding* first/last control-net rows or columns
//!   (clamped nets have no periodic flag here); the builder sews the shell and refuses a net that
//!   does not close.
//!
//! Every rejection is an explicit `Err`; nothing is repaired, clamped or approximated.

use aether_contracts::NurbsPatchInput;
#[cfg(all(feature = "occt", has_nurbs_ffi))]
use std::os::raw::c_int;

/// Which kind of body the NURBS patch becomes. Mirrors the C ABI's `mode` argument.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum NurbsBuildMode {
    /// Open patch thickened into a one-sided wall solid on the `+du x +dv` side.
    Sheet { thickness_mm: f64 },
    /// Closed patch: the solid it encloses.
    Solid,
}

/// Validates the control net and knot/weight layout. Returns `Err` with a self-describing
/// message for every contract violation; never panics on user input.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
pub(crate) fn validate_net(net: &NurbsPatchInput<'_>, op: &str) -> Result<(), String> {
    let this = net;
    if this.nu < 2 || this.nv < 2 {
        return Err(format!(
            "{op}: the control net needs at least 2 x 2 points, got nu={}, nv={}",
            this.nu, this.nv
        ));
    }
    if this.degree_u < 1 || this.degree_v < 1 {
        return Err(format!(
            "{op}: degrees must be >= 1, got degree_u={}, degree_v={}",
            this.degree_u, this.degree_v
        ));
    }
    if this.nu < this.degree_u + 1 || this.nv < this.degree_v + 1 {
        return Err(format!(
            "{op}: a degree-({}, {}) tensor-product patch needs at least {} x {} control points, \
             got nu={}, nv={} (control points < (deg+1) in each direction are not a valid patch)",
            this.degree_u,
            this.degree_v,
            this.degree_u + 1,
            this.degree_v + 1,
            this.nu,
            this.nv
        ));
    }
    if this.control_points.len() != this.nu * this.nv {
        return Err(format!(
            "{op}: nu*nv = {}*{} = {} control points are required, got {}",
            this.nu,
            this.nv,
            this.nu.max(1).saturating_mul(this.nv.max(1)),
            this.control_points.len()
        ));
    }
    for (index, point) in this.control_points.iter().enumerate() {
        if !point.iter().all(|coordinate| coordinate.is_finite()) {
            return Err(format!("{op}: control point #{index} is not finite: {point:?}"));
        }
    }
    validate_knots(op, "u", this.nu, this.degree_u, this.knots_u)?;
    validate_knots(op, "v", this.nv, this.degree_v, this.knots_v)?;
    if let Some(weights) = this.weights {
        if weights.len() != this.nu * this.nv {
            return Err(format!(
                "{op}: weights must carry one value per control point ({}), got {}",
                this.nu.saturating_mul(this.nv),
                weights.len()
            ));
        }
        for (index, weight) in weights.iter().enumerate() {
            if !weight.is_finite() || *weight <= 0.0 {
                return Err(format!(
                    "{op}: weight #{index} must be finite and > 0, got {weight}; a non-positive \
                     weight is not a valid rational patch"
                ));
            }
        }
    }
    Ok(())
}

/// One direction of the clamped knot-vector contract: length `poles + degree + 1`, sorted, with
/// `degree + 1` repeats at both ends and interior multiplicity never above the degree.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
fn validate_knots(op: &str, axis: &str, poles: usize, degree: usize, knots: &[f64]) -> Result<(), String> {
    let expected = poles + degree + 1;
    if knots.len() != expected {
        return Err(format!(
            "{op}: knots_{axis} must have poles + degree + 1 = {poles} + {degree} + 1 = {expected} \
             values (expanded, clamped form), got {}",
            knots.len()
        ));
    }
    if !knots.iter().all(|knot| knot.is_finite()) {
        return Err(format!("{op}: knots_{axis} must be finite"));
    }
    for window in knots.windows(2) {
        if window[1] < window[0] {
            return Err(format!(
                "{op}: knots_{axis} must be non-decreasing, got {} followed by {}",
                window[0], window[1]
            ));
        }
    }
    if knots[0] != knots[degree] || knots[expected - 1] != knots[expected - 1 - degree] {
        return Err(format!(
            "{op}: knots_{axis} must be clamped (each end repeated degree + 1 = {} times)",
            degree + 1
        ));
    }
    let mut multiplicity = 1usize;
    for index in 1..knots.len() {
        if knots[index] == knots[index - 1] {
            multiplicity += 1;
            let at_end = index < degree + 1 || index > expected - 1 - degree;
            let limit = if at_end { degree + 1 } else { degree };
            if multiplicity > limit {
                return Err(format!(
                    "{op}: knots_{axis} repeat the value {} more than {limit} times (interior \
                     multiplicity must not exceed the degree {degree})",
                    knots[index]
                ));
            }
        } else {
            multiplicity = 1;
        }
    }
    Ok(())
}

/// A built NURBS body: OCCT mass properties (mm³ / mm²) and the STEP serialisation.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
pub(crate) struct NurbsBuiltBody {
    pub volume_mm3: f64,
    pub area_mm2: f64,
    pub step_bytes: Vec<u8>,
}

/// C ABI mirrored from `src/nurbs_ffi.cpp`.
#[cfg(all(feature = "occt", has_nurbs_ffi))]
mod ffi {
    use std::os::raw::c_char;

    extern "C" {
        pub fn aether_nurbs_build_step(
            poles: *const f64,
            nu: i32,
            nv: i32,
            degree_u: i32,
            degree_v: i32,
            weights: *const f64,
            uknots: *const f64,
            number_u: i32,
            vknots: *const f64,
            number_v: i32,
            mode: i32,
            thickness_mm: f64,
            out_volume: *mut f64,
            out_area: *mut f64,
            out_bytes: *mut *mut u8,
            out_length: *mut usize,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;

        pub fn aether_nurbs_free(bytes: *mut u8);
    }
}

/// Packing of a validated net into the flat arrays the C ABI takes.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
fn flatten_net(input: &NurbsPatchInput<'_>) -> Vec<f64> {
    let mut poles = Vec::with_capacity(input.control_points.len() * 3);
    for point in input.control_points {
        poles.extend_from_slice(point);
    }
    poles
}

/// Builds the NURBS body through OCCT and returns its mass properties plus STEP bytes.
///
/// `mode` selects an open sheet (thickened by the given thickness) or a closed shell (the enclosed
/// solid). Validation runs first and for every build; a net that cannot be built is an `Err`.
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
pub(crate) fn build_nurbs_body(
    input: &NurbsPatchInput<'_>,
    mode: NurbsBuildMode,
    op: &str,
) -> Result<NurbsBuiltBody, String> {
    validate_net(input, op)?;
    if let NurbsBuildMode::Sheet { thickness_mm } = mode {
        if !thickness_mm.is_finite() || thickness_mm <= 0.0 {
            return Err(format!(
                "{op}: thickness_mm must be a finite positive length, got {thickness_mm}"
            ));
        }
    }
    let poles = flatten_net(input);
    let uknots = input.knots_u.to_vec();
    let vknots = input.knots_v.to_vec();
    let weights = input.weights.map(<[f64]>::to_vec);
    build_through_occt(input, &poles, &uknots, &vknots, weights.as_deref(), mode, op)
}

#[cfg(all(feature = "occt", has_nurbs_ffi))]
fn build_through_occt(
    input: &NurbsPatchInput<'_>,
    poles: &[f64],
    uknots: &[f64],
    vknots: &[f64],
    weights: Option<&[f64]>,
    mode: NurbsBuildMode,
    op: &str,
) -> Result<NurbsBuiltBody, String> {
    // WP-18.1: hold the process-wide OCCT lock across the FFI call itself, so a caller that
    // reaches this path from anywhere (not just the trait entry points) is still serialised.
    let _occt = crate::OcctProcessGuard::acquire();
    let (mode_code, thickness) = match mode {
        NurbsBuildMode::Sheet { thickness_mm } => (0, thickness_mm),
        NurbsBuildMode::Solid => (1, 0.0),
    };
    let mut volume_mm3 = 0.0_f64;
    let mut area_mm2 = 0.0_f64;
    let mut bytes: *mut u8 = std::ptr::null_mut();
    let mut length: usize = 0;
    let mut error = vec![0_i8; 2048];
    let weights_pointer = weights.map_or(std::ptr::null(), |values| values.as_ptr());
    // SAFETY: every pointer handed to the C ABI borrows a slice that outlives this call; the
    // returned buffer is owned by OCCT's allocator and released exactly once below.
    let status = unsafe {
        ffi::aether_nurbs_build_step(
            poles.as_ptr(),
            input.nu as c_int,
            input.nv as c_int,
            input.degree_u as c_int,
            input.degree_v as c_int,
            weights_pointer,
            uknots.as_ptr(),
            uknots.len() as c_int,
            vknots.as_ptr(),
            vknots.len() as c_int,
            mode_code,
            thickness,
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
            unsafe { ffi::aether_nurbs_free(bytes) };
        }
        let detail = if message.trim().is_empty() {
            "no diagnostic from the OCCT bridge".to_string()
        } else {
            message
        };
        return Err(format!("{op}: {detail}"));
    }
    if bytes.is_null() || length == 0 {
        if !bytes.is_null() {
            unsafe { ffi::aether_nurbs_free(bytes) };
        }
        return Err(format!("{op}: the OCCT NURBS bridge produced no STEP body"));
    }
    let step_bytes = unsafe { std::slice::from_raw_parts(bytes, length).to_vec() };
    unsafe { ffi::aether_nurbs_free(bytes) };
    if !volume_mm3.is_finite() || volume_mm3 <= 0.0 {
        return Err(format!(
            "{op}: the built NURBS body has no positive volume (got {volume_mm3} mm^3)"
        ));
    }
    if !area_mm2.is_finite() || area_mm2 <= 0.0 {
        return Err(format!(
            "{op}: the built NURBS body has no positive surface area (got {area_mm2} mm^2)"
        ));
    }
    Ok(NurbsBuiltBody {
        volume_mm3,
        area_mm2,
        step_bytes,
    })
}

#[cfg(not(all(feature = "occt", has_nurbs_ffi)))]
#[cfg_attr(not(feature = "occt"), allow(dead_code))]
fn build_through_occt(
    _input: &NurbsPatchInput<'_>,
    _poles: &[f64],
    _uknots: &[f64],
    _vknots: &[f64],
    _weights: Option<&[f64]>,
    _mode: NurbsBuildMode,
    op: &str,
) -> Result<NurbsBuiltBody, String> {
    Err(format!(
        "{op}: the OCCT NURBS bridge is not available in this build (compiled without the \
         `has_nurbs_ffi` toolchain support); this backend refuses instead of approximating the \
         control net"
    ))
}

// ---------------------------------------------------------------------------------------------
// Kernel entry points: build the body, import the OCCT STEP transfer into the handle table.
// ---------------------------------------------------------------------------------------------

/// Imports one STEP body (produced by the OCCT bridge in the same process) into the handle table.
///
/// The transfer is lossless inside OCCT: the STEP writer emits the B-Rep, `cadrum::Solid::read_step`
/// reads it back. Exactly one solid must come back — a body that imports as zero or several solids
/// is not the single body the trait promises, so it is an `Err`.
#[cfg(feature = "occt")]
fn import_step_body(kernel: &crate::OcctKernel, step_bytes: &[u8], op: &str) -> Result<u64, String> {
    let mut cursor = std::io::Cursor::new(step_bytes);
    let mut solids = cadrum::Solid::read_step(&mut cursor)
        .map_err(|error| format!("{op}: re-importing the OCCT NURBS B-Rep failed: {error}"))?;
    match solids.len() {
        1 => Ok(kernel.insert_new(solids.remove(0))),
        0 => Err(format!("{op}: the OCCT NURBS body imported as no solid")),
        count => Err(format!(
            "{op}: the OCCT NURBS body imported as {count} solids; the trait returns a single handle"
        )),
    }
}

/// `GeometryKernelTrait::nurbs_patch` for the OCCT backend (contract v3.6 D19 #1).
#[cfg(feature = "occt")]
pub(crate) fn kernel_nurbs_patch(
    kernel: &crate::OcctKernel,
    net: &NurbsPatchInput<'_>,
    thickness_mm: f64,
) -> Result<u64, String> {
    // WP-18.1 (boundary 5): OCCT is not thread-safe, so the whole build-and-import sequence —
    // including the `cadrum` STEP transfer on either side — runs under the process lock.
    let _occt = crate::OcctProcessGuard::acquire();
    let body = build_nurbs_body(net, NurbsBuildMode::Sheet { thickness_mm }, "nurbs_patch")?;
    import_and_verify(kernel, &body, "nurbs_patch")
}

/// `GeometryKernelTrait::nurbs_surface_solid` for the OCCT backend (contract v3.6 D19 #2).
#[cfg(feature = "occt")]
pub(crate) fn kernel_nurbs_surface_solid(kernel: &crate::OcctKernel, net: &NurbsPatchInput<'_>) -> Result<u64, String> {
    // WP-18.1 (boundary 5): see `kernel_nurbs_patch`.
    let _occt = crate::OcctProcessGuard::acquire();
    let body = build_nurbs_body(net, NurbsBuildMode::Solid, "nurbs_surface_solid")?;
    import_and_verify(kernel, &body, "nurbs_surface_solid")
}

/// Imports the STEP body and verifies that the round-trip preserved the OCCT mass properties.
///
/// OCCT measures the body *before* serialising it and `cadrum` measures the imported body again;
/// a lossy or faceted transfer would show up here as a volume/area mismatch and is reported as an
/// `Err` rather than handed to the caller as "the same body". STEP carries full double precision,
/// so the observed disagreement is at machine level and the bound is deliberately tight.
#[cfg(feature = "occt")]
fn import_and_verify(kernel: &crate::OcctKernel, body: &NurbsBuiltBody, op: &str) -> Result<u64, String> {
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
