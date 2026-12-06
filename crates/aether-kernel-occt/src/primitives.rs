//! Primitive construction and the two rigid transforms that OCCT must own.
//!
//! Contract D16 #9/#10: `mirror_solid` and `translate_solid` carry a handle operand, so the
//! routing rule "any OCCT operand means the whole operation runs on OCCT" forces this backend to
//! implement both. Without them a normal `fillet → mirror` chain would break.

use cadrum::{DVec3, Solid};

use crate::{OcctKernel, OcctProcessGuard};

/// `create_box(dx, dy, dz)` = the axis-aligned box from the origin to `(dx, dy, dz)`.
///
/// This mirrors the analytic kernel (`make_box_brep` builds `[0, dx] × [0, dy] × [0, dz]`).
pub(crate) fn create_box(kernel: &OcctKernel, dx: f64, dy: f64, dz: f64) -> Result<u64, String> {
    let _occt = OcctProcessGuard::acquire();
    // S15: a non-positive extent builds a degenerate or negative-volume solid. `Solid::cube`
    // accepts a negative extent (it just extrudes the other way) and `BRepPrimAPI_MakeBox`
    // raises on a zero extent, which would abort the process through the FFI boundary — so
    // both are refused here, before OCCT is called.
    if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() || dx <= 0.0 || dy <= 0.0 || dz <= 0.0 {
        return Err(format!(
            "create_box: extents must be finite and positive, got ({dx}, {dy}, {dz}); \
             a non-positive extent would build a degenerate or negative-volume solid"
        ));
    }
    let solid = Solid::cube(DVec3::ZERO, DVec3::new(dx, dy, dz));
    Ok(kernel.insert_new(solid))
}

/// `create_cylinder(radius, height, center, axis)`: a cylinder whose **base** circle is centred at
/// `center`, extending `height` mm along `axis`.
///
/// `center` is the base centre, not the geometric centre — that is the analytic kernel's existing
/// semantics (`make_cylinder_brep`: `base = center`, `top = base + z * height`), and the two
/// backends must agree or every placed cylinder moves.
pub(crate) fn create_cylinder(
    kernel: &OcctKernel,
    radius: f64,
    height: f64,
    center: [f64; 3],
    axis: [f64; 3],
) -> Result<u64, String> {
    let _occt = OcctProcessGuard::acquire();
    // S15 (WP-S7): non-positive radius/height is refused here too. The OCCT backend used to accept
    // a negative height as "extrude the other way"; the analytic kernel refuses it (no
    // reverse-direction convention), so accepting it on a fallback would silently produce a
    // *different* body for the same request — the exact S15 defect class. Both backends now agree.
    if !radius.is_finite() || radius <= 0.0 {
        // cadrum has no validation: a non-positive radius reaches OCCT and throws.
        return Err(format!(
            "create_cylinder: radius must be finite and positive, got {radius}"
        ));
    }
    if !height.is_finite() || height <= 0.0 {
        return Err(format!(
            "create_cylinder: height must be finite and positive, got {height}; a non-positive \
             height would build a degenerate or inverted body"
        ));
    }
    let base = DVec3::new(center[0], center[1], center[2]);
    if !base.is_finite() {
        return Err(format!("create_cylinder: centre must be finite, got {center:?}"));
    }
    if !axis.iter().all(|c| c.is_finite()) {
        return Err(format!("create_cylinder: axis must be finite, got {axis:?}"));
    }
    // The analytic kernel falls back to +Z for a zero-length axis; keep that behaviour so the two
    // backends agree on degenerate input instead of silently differing.
    let raw_axis = DVec3::new(axis[0], axis[1], axis[2]);
    let axis_unit = if raw_axis.length() <= 1e-12 {
        DVec3::Z
    } else {
        raw_axis.normalize()
    };
    // `height` is validated positive above, so the cylinder is built along +Z and rotated onto the
    // requested axis direction.
    let solid = Solid::cylinder(radius, DVec3::new(0.0, 0.0, height));
    let solid = rotate_from_z(solid, axis_unit).translate(base);
    Ok(kernel.insert_new(solid))
}

/// Rotates a solid whose axis is +Z so that its axis becomes `direction` (unit vector).
fn rotate_from_z(solid: Solid, direction: DVec3) -> Solid {
    let from = DVec3::Z;
    let dot = from.dot(direction).clamp(-1.0, 1.0);
    let cross = from.cross(direction);
    if cross.length() <= 1e-12 {
        if dot > 0.0 {
            solid
        } else {
            // Antiparallel: any axis perpendicular to +Z works.
            solid.rotate(DVec3::ZERO, DVec3::X, std::f64::consts::PI)
        }
    } else {
        solid.rotate(DVec3::ZERO, cross.normalize(), dot.acos())
    }
}

/// `sphere_solid(radius, center)` — closed ball of `radius` about `center` (WP-K7, contract v3.5
/// D18 #1), built by `BRepPrimAPI_MakeSphere` through cadrum.
pub(crate) fn sphere_solid(kernel: &OcctKernel, radius: f64, center: [f64; 3]) -> Result<u64, String> {
    if !radius.is_finite() || radius <= 0.0 {
        return Err(format!(
            "sphere_solid: radius must be finite and positive, got {radius}; a non-positive radius \
             would build a degenerate or inverted ball"
        ));
    }
    if !center.iter().all(|c| c.is_finite()) {
        return Err(format!("sphere_solid: center must be finite, got {center:?}"));
    }
    let solid = Solid::sphere(radius).translate(DVec3::new(center[0], center[1], center[2]));
    Ok(kernel.insert_new(solid))
}

/// `cone_solid(r1, r2, height, center, axis)` — right circular frustum (or apex cone when
/// `r2 == 0`) whose base circle is centred at `center` and whose top circle is at
/// `center + axis_unit*height` (WP-K7, contract v3.5 D18 #2), built by
/// `BRepPrimAPI_MakeCone`.
pub(crate) fn cone_solid(
    kernel: &OcctKernel,
    r1: f64,
    r2: f64,
    height: f64,
    center: [f64; 3],
    axis: [f64; 3],
) -> Result<u64, String> {
    if !r1.is_finite() || r1 <= 0.0 {
        return Err(format!(
            "cone_solid: base radius r1 must be finite and positive, got {r1}"
        ));
    }
    if !r2.is_finite() || r2 < 0.0 {
        return Err(format!(
            "cone_solid: top radius r2 must be finite and >= 0 (0 = apex cone), got {r2}"
        ));
    }
    if !height.is_finite() || height <= 0.0 {
        return Err(format!("cone_solid: height must be finite and positive, got {height}"));
    }
    let base = DVec3::new(center[0], center[1], center[2]);
    if !center.iter().all(|c| c.is_finite()) || !base.is_finite() {
        return Err(format!("cone_solid: centre must be finite, got {center:?}"));
    }
    let axis_unit = primitive_axis("cone_solid", axis)?;
    let solid = Solid::cone(r1, r2, DVec3::new(0.0, 0.0, height));
    let solid = rotate_from_z(solid, axis_unit).translate(base);
    Ok(kernel.insert_new(solid))
}

/// `torus_solid(major_radius, minor_radius, center, axis)` — ring of tube radius `r` swept at
/// distance `R` about `axis` through `center` (WP-K7, contract v3.5 D18 #3), built by
/// `BRepPrimAPI_MakeTorus`.
///
/// `minor_radius >= major_radius` is refused: such a torus intersects itself and OCCT would
/// either throw through the FFI boundary or return a non-solid.
pub(crate) fn torus_solid(
    kernel: &OcctKernel,
    major_radius: f64,
    minor_radius: f64,
    center: [f64; 3],
    axis: [f64; 3],
) -> Result<u64, String> {
    if !major_radius.is_finite() || major_radius <= 0.0 {
        return Err(format!(
            "torus_solid: major radius must be finite and positive, got {major_radius}"
        ));
    }
    if !minor_radius.is_finite() || minor_radius <= 0.0 {
        return Err(format!(
            "torus_solid: minor radius must be finite and positive, got {minor_radius}"
        ));
    }
    if minor_radius >= major_radius {
        return Err(format!(
            "torus_solid: the tube must be thinner than the ring (minor_radius < major_radius); got \
             minor_radius={minor_radius}, major_radius={major_radius} — a self-intersecting torus is \
             not a valid solid"
        ));
    }
    let base = DVec3::new(center[0], center[1], center[2]);
    if !center.iter().all(|c| c.is_finite()) || !base.is_finite() {
        return Err(format!("torus_solid: centre must be finite, got {center:?}"));
    }
    let axis_unit = primitive_axis("torus_solid", axis)?;
    let solid = Solid::torus(major_radius, minor_radius, DVec3::Z);
    let solid = rotate_from_z(solid, axis_unit).translate(base);
    Ok(kernel.insert_new(solid))
}

/// `mirror_solid`: reflects the body in the plane and, when `merge_union` is set, fuses the image
/// with the source body into one solid.
///
/// The source handle stays valid and keeps its topology ids (we transform a deep copy), and the
/// result is returned under a new handle — the same "produce a new version" shape the analytic
/// kernel uses.
pub(crate) fn mirror_solid(
    kernel: &OcctKernel,
    base_handle: u64,
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
    merge_union: bool,
) -> Result<u64, String> {
    let _occt = OcctProcessGuard::acquire();
    if !plane_origin.iter().all(|c| c.is_finite()) || !plane_normal.iter().all(|c| c.is_finite()) {
        return Err(format!(
            "mirror_solid: plane origin {plane_origin:?} / normal {plane_normal:?} must be finite"
        ));
    }
    let origin = DVec3::new(plane_origin[0], plane_origin[1], plane_origin[2]);
    let normal = DVec3::new(plane_normal[0], plane_normal[1], plane_normal[2]);
    if normal.length() <= 1e-12 {
        return Err("mirror_solid: the mirror plane needs a non-zero normal".into());
    }
    let normal = normal.normalize();

    let mirrored = kernel.clone_solid(base_handle)?.mirror(origin, normal);
    if !merge_union {
        return Ok(kernel.insert_new(mirrored));
    }

    // `merge_union` = mirror image fused with the base. This is the only boolean this task needs;
    // the full `boolean_op` (with its D3 error contract) lands in T2.
    let built = kernel.with_solid(base_handle, |base| {
        Solid::boolean([base, &mirrored], [1, 0, 2, 0]).build_vec()
    })?;
    let parts =
        built.map_err(|e| format!("mirror_solid(merge_union=true): union with the mirror image failed: {e}"))?;
    match parts.len() {
        1 => {
            let fused = parts.into_iter().next().expect("len checked immediately above");
            Ok(kernel.insert_new(fused))
        }
        0 => Err("mirror_solid(merge_union=true): the union produced no solid".into()),
        n => Err(format!(
            "mirror_solid(merge_union=true) produced {n} disjoint solids; the trait returns a single handle"
        )),
    }
}

/// `translate_solid`: rigid translation by `delta`, returned under a new handle.
pub(crate) fn translate_solid(kernel: &OcctKernel, base_handle: u64, delta: [f64; 3]) -> Result<u64, String> {
    let _occt = OcctProcessGuard::acquire();
    if !delta.iter().all(|c| c.is_finite()) {
        return Err(format!("translate_solid: delta must be finite, got {delta:?}"));
    }
    let moved = kernel
        .clone_solid(base_handle)?
        .translate(DVec3::new(delta[0], delta[1], delta[2]));
    Ok(kernel.insert_new(moved))
}

/// `rotate_solid`: rotation about `axis` through the **world origin** by `angle_deg` degrees,
/// returned under a new handle (contract v3.2, D11 #21).
///
/// The rotation is applied through `BRepBuilderAPI_Transform` (cadrum `Solid::rotate`), which owns
/// the OCCT-side topology rebuild; the source handle stays valid and the result is a new version.
pub(crate) fn rotate_solid(
    kernel: &OcctKernel,
    base_handle: u64,
    axis: [f64; 3],
    angle_deg: f64,
) -> Result<u64, String> {
    let _occt = OcctProcessGuard::acquire();
    if !axis.iter().all(|c| c.is_finite()) {
        return Err(format!("rotate_solid: axis must be finite, got {axis:?}"));
    }
    if !angle_deg.is_finite() {
        return Err(format!("rotate_solid: angle_deg must be finite, got {angle_deg}"));
    }
    let raw_axis = DVec3::new(axis[0], axis[1], axis[2]);
    if raw_axis.length() <= 1e-12 {
        return Err(format!(
            "rotate_solid: axis {axis:?} is zero-length; a rotation axis must be a non-zero direction"
        ));
    }
    let rotated = kernel
        .clone_solid(base_handle)?
        .rotate(DVec3::ZERO, raw_axis.normalize(), angle_deg.to_radians());
    Ok(kernel.insert_new(rotated))
}

/// `scale_solid`: uniform scaling about the **world origin** by `factor` (`> 0`), returned under a
/// new handle (contract v3.2, D11 #22).
///
/// A zero/negative factor would build a degenerate or mirrored solid while reporting success, so it
/// is refused before OCCT is called.
pub(crate) fn scale_solid(kernel: &OcctKernel, base_handle: u64, factor: f64) -> Result<u64, String> {
    let _occt = OcctProcessGuard::acquire();
    if !factor.is_finite() || factor <= 0.0 {
        return Err(format!(
            "scale_solid: factor must be a finite positive dimensionless number, got {factor}; \
             a zero/negative factor would build a degenerate or mirrored solid"
        ));
    }
    let scaled = kernel.clone_solid(base_handle)?.scale(DVec3::ZERO, factor);
    Ok(kernel.insert_new(scaled))
}

/// Validated unit axis of a surface primitive of revolution (contract v3.5.1 D18.1 erratum).
///
/// A zero-length axis is an explicit `Err`, matching the analytic backend and the trait
/// documentation. Before that erratum this backend silently substituted `+Z`; besides being
/// undocumented, the OCCT `gp_Dir(0,0,0)` constructor would abort the process through the FFI
/// boundary, so the refusal has to happen here.
fn primitive_axis(op: &str, axis: [f64; 3]) -> Result<DVec3, String> {
    if !axis.iter().all(|c| c.is_finite()) {
        return Err(format!("{op}: axis must be finite, got {axis:?}"));
    }
    let raw = DVec3::new(axis[0], axis[1], axis[2]);
    if raw.length() <= 1e-12 {
        return Err(format!(
            "{op}: axis {axis:?} is zero-length; a solid of revolution needs a non-zero axis              direction and this backend does not substitute a default (contract v3.5.1 D18.1)"
        ));
    }
    Ok(raw.normalize())
}
