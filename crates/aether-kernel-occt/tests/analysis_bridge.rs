//! WP-18.1 · acceptance witnesses for the cross-platform C++ analysis bridge
//! (`src/analysis_ffi.cpp` + `src/analysis_bridge.rs`).
//!
//! # What is under test
//!
//! Every function here is driven through the same transfer the production path uses: the OCCT
//! body is serialised with `cadrum::Solid::write_brep` (`BinTools::Write`), the translation unit
//! rebuilds it with `BinTools::Read`, analyses the **real** `TopoDS_Shape` and answers with plain
//! numbers. Nothing is measured on a tessellation, and no result is a bounding box.
//!
//! | entry point | oracle used here |
//! |---|---|
//! | `section_slice` | a 10 x 20 x 30 box cut at `z = 15` has perimeter `2*(10+20) = 60` mm |
//! | `surface_props` | a `r = 5` convex cylinder flank is parabolic and, under the product sign convention, **positive**: `k_max = +1/5`, `k_min = 0`, `H = +1/10`, `K = 0` |
//! | `dist_shapes` | two 10 mm boxes 20 mm apart along +x are exactly 10 mm apart |
//! | `check_solid` | a `BRepPrimAPI` box is valid, 1 solid / 1 shell / 6 faces / 12 edges / 8 vertices |
//! | `extract_brep_data` | the same box is 6 planar faces + 12 line edges + one outer wire per face with pcurves |
//!
//! The oracles are analytic/definitional, never the implementation: the numbers above are derived
//! from the geometry the caller asked for, so a bridge that faceted, approximated or returned a
//! placeholder would fail them.
//!
//! # Honesty
//!
//! [`analysis_bridge_refuses_a_garbage_brep_payload`] proves the bridge refuses an unreadable
//! payload with an `Err` instead of answering "valid / distance 0". Contract D17: a backend never
//! converts a failure into a plausible number.

#![cfg(feature = "occt")]

#[cfg(has_nurbs_ffi)]
use aether_contracts::NurbsPatchInput;
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel_occt::analysis_bridge::{
    self, Continuity, CurveKind, SectionSlice, ShapeDistance, SolidCheck, SurfaceKind,
};
use aether_kernel_occt::OcctKernel;

/// Absolute tolerance for values that are exact in double arithmetic (lengths in mm, counts).
const EXACT_MM: f64 = 1e-9;

/// Relative tolerance for quantities that pass through OCCT's own `Precision` handling.
const REL_OCCT: f64 = 1e-9;

fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let relative = (actual - expected).abs() / scale;
    assert!(
        relative <= tolerance,
        "{what}: actual={actual:.17e}, expected={expected:.17e}, relative={relative:.3e} > {tolerance:.1e}"
    );
}

fn assert_near_zero(actual: f64, tolerance: f64, what: &str) {
    let magnitude = actual.abs();
    assert!(
        magnitude <= tolerance,
        "{what}: expected ~0, actual={actual:.17e}, |actual|={magnitude:.3e} > {tolerance:.1e}"
    );
}

fn norm3(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `section_slice_of_box_is_the_ten_by_twenty_rectangle` — the section perimeter witness.
///
/// A box `[0,10] x [0,20] x [0,30]` cut by the plane `z = 15` (normal +z) yields the rectangle
/// `10 x 20`, so the summed length of the real intersection edges is exactly 60 mm and there are
/// four of them. A bridge that returned the box outline, a bounding box or a tessellated stand-in
/// would not land on 60 with four edges.
#[test]
fn section_slice_of_box_is_the_ten_by_twenty_rectangle() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(10.0, 20.0, 30.0, "wp18_1_section_box").expect("box");

    let slice: SectionSlice = kernel
        .occt_section_slice(handle, [0.0, 0.0, 15.0], [0.0, 0.0, 1.0])
        .expect("section through the middle of the box");

    assert_close(slice.total_length_mm, 60.0, EXACT_MM, "section perimeter");
    assert_eq!(slice.edge_count, 4, "a box cut by a mid plane has four section edges");

    // Every sampled point must lie on the cut plane, and the polylines must span the full
    // rectangle: this is what proves the bridge returned the intersection, not the body.
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for polyline in &slice.polylines {
        assert!(
            polyline.len() >= 2,
            "a section edge must have at least two sampled points"
        );
        for point in polyline {
            assert_near_zero(point[2] - 15.0, EXACT_MM, "sampled section point z - 15");
            xs.push(point[0]);
            ys.push(point[1]);
        }
    }
    let min_x = xs.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    assert_close(max_x - min_x, 10.0, EXACT_MM, "section extent along x");
    assert_close(max_y - min_y, 20.0, EXACT_MM, "section extent along y");
}

/// `section_slice_refuses_a_degenerate_cutting_plane` — the refusal half of the section bridge.
///
/// A zero-length normal cannot define a plane. OCCT would raise inside `gp_Pln`; the bridge has to
/// turn that into an `Err` before the C++ call, never into an empty slice (which a caller would
/// read as "this body does not intersect the plane").
#[test]
fn section_slice_refuses_a_degenerate_cutting_plane() {
    let kernel = OcctKernel::new();
    let handle = kernel
        .create_box(10.0, 20.0, 30.0, "wp18_1_section_degenerate")
        .expect("box");

    let zero_normal = kernel.occt_section_slice(handle, [0.0, 0.0, 15.0], [0.0, 0.0, 0.0]);
    let error = zero_normal.expect_err("a zero-length plane normal must be refused");
    assert!(
        error.contains("normal"),
        "the refusal must name the plane normal, got: {error}"
    );

    let nan_origin = kernel.occt_section_slice(handle, [f64::NAN, 0.0, 15.0], [0.0, 0.0, 1.0]);
    let error = nan_origin.expect_err("a non-finite plane origin must be refused");
    assert!(
        error.contains("origin") || error.contains("finite"),
        "the refusal must name the offending input, got: {error}"
    );
}

/// `surface_props_on_cylinder_flank_is_parabolic` — the differential-geometry witness.
///
/// On a cylinder of radius 5 the surface is a parabolic point set: one principal curvature is `0`
/// (along the axis) and the other has magnitude `1/5`. Under the product sign convention (WP-18.1
/// FIX-A: positive on a convex, material-side surface) the flank of a solid cylinder reports
/// `k_max = +0.2`, `k_min = 0.0`, `H = +0.1`, `K = 0.0`.
///
/// The oracles are properties of the *requested* geometry (radius 5), not of the bridge, and
/// `H = (k_max+k_min)/2`, `K = k_max*k_min` plus orthogonal unit principal directions hold under
/// **any** sign convention, so a bridge that invented the pair would fail them.
#[test]
fn surface_props_on_cylinder_flank_is_parabolic() {
    let kernel = OcctKernel::new();
    let handle = kernel
        .create_cylinder(5.0, 10.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "wp18_1_cylinder")
        .expect("cylinder");

    // Locate the lateral face through the B-Rep report (the face order is OCCT's, not ours).
    let brep = kernel.occt_extract_brep_data(handle).expect("brep data");
    let flank = brep
        .faces
        .iter()
        .find(|face| face.surface == SurfaceKind::Cylinder)
        .expect("a cylinder body has one lateral (cylindrical) face");
    let u_mid = 0.5 * (flank.u_min + flank.u_max);
    let v_mid = 0.5 * (flank.v_min + flank.v_max);

    let props = kernel
        .occt_surface_props(handle, flank.index, u_mid, v_mid)
        .expect("surface properties on the cylinder flank");

    // Point: on the flank, so radius 5 from the axis and half-way up the 10 mm height.
    assert_close(
        (props.point[0] * props.point[0] + props.point[1] * props.point[1]).sqrt(),
        5.0,
        REL_OCCT,
        "distance from the cylinder axis",
    );
    assert_close(props.point[2], 5.0, REL_OCCT, "height at the v mid-parameter");

    // Normal: unit length and radial (no axial component on a straight cylinder).
    assert_close(norm3(props.normal), 1.0, REL_OCCT, "normal length");
    assert_near_zero(props.normal[2], 1e-12, "normal axial component");
    assert_close(
        (props.normal[0] * props.normal[0] + props.normal[1] * props.normal[1]).sqrt(),
        1.0,
        REL_OCCT,
        "normal radial component",
    );
    assert!(
        dot3(props.normal, [props.point[0], props.point[1], 0.0]) > 0.0,
        "on a solid (convex) cylinder the material-outward normal points away from the axis, got {:?} at {:?}",
        props.normal,
        props.point
    );

    // Curvature of the definition (radius 5) under the product convention: convex is positive.
    assert_near_zero(props.gaussian_curvature, 1e-12, "gaussian curvature");
    assert_close(
        props.max_curvature,
        0.2,
        REL_OCCT,
        "max principal curvature (circumferential)",
    );
    assert_near_zero(props.min_curvature, 1e-12, "min principal curvature (axial)");
    assert_close(props.mean_curvature, 0.1, REL_OCCT, "mean curvature");
    // Sign-convention-free restatement of the same geometry: the curvature magnitudes are {0, 1/5}.
    assert_close(
        props.min_curvature.abs().max(props.max_curvature.abs()),
        0.2,
        REL_OCCT,
        "largest principal curvature magnitude",
    );
    // Internal consistency of the pair, independent of the convention.
    assert_close(
        props.mean_curvature,
        0.5 * (props.max_curvature + props.min_curvature),
        REL_OCCT,
        "mean curvature equals the half-sum of the principal curvatures",
    );
    assert_close(
        props.gaussian_curvature,
        props.max_curvature * props.min_curvature,
        REL_OCCT,
        "gaussian curvature equals the product of the principal curvatures",
    );

    // Principal directions are orthogonal unit vectors in the tangent plane.
    assert_close(norm3(props.max_direction), 1.0, 1e-9, "max principal direction length");
    assert_close(norm3(props.min_direction), 1.0, 1e-9, "min principal direction length");
    assert_near_zero(
        dot3(props.max_direction, props.min_direction),
        1e-9,
        "principal directions orthogonality",
    );
    // The flat direction of a z-aligned cylinder is the axis itself (`k_min = 0` is the axial one).
    assert_close(props.min_direction[2].abs(), 1.0, 1e-9, "axial principal direction");
    // ...and the curved direction is perpendicular to the axis.
    assert_near_zero(
        props.max_direction[2],
        1e-9,
        "circumferential principal direction is free of the axis",
    );

    // At an interior point of a cylinder the curvature is defined, so the local continuity is at
    // least G2, and the underlying analytic surface is C2-or-better everywhere.
    assert!(
        props.point_continuity >= Continuity::G2,
        "an interior flank point has a defined curvature, so it is at least G2, got {:?}",
        props.point_continuity
    );
    assert!(
        props.surface_continuity >= Continuity::G2,
        "a Geom_Cylinder is analytic and therefore at least C2, got {:?}",
        props.surface_continuity
    );
}

/// `curvature_sign_follows_the_face_orientation` — the FIX-A witness.
///
/// The same `r = 5` cylinder appears twice with **opposite** `TopAbs_Orientation`: as the convex
/// outer wall of a solid cylinder (`TopAbs_FORWARD`) and as the wall of a cylindrical **hole**
/// bored through a block (`TopAbs_REVERSED`). Under the product convention a convex wall is
/// positive and a cavity wall is negative, and because the radius is identical the two magnitudes
/// must agree to machine precision — so the sign difference can only come from the orientation, not
/// from the geometry. That is what makes this a test of the convention rather than a coincidence:
///
/// ```text
/// solid flank (forward) : k_max = +0.2, k_min = 0,    H = +0.1, K = 0, normal away from the axis
/// hole  wall  (reversed): k_max =  0,   k_min = -0.2, H = -0.1, K = 0, normal toward the axis
/// ```
///
/// The cavity gets its negative sign from the topology alone: there is no "inner wall" branch in
/// the bridge.
#[test]
fn curvature_sign_follows_the_face_orientation() {
    let kernel = OcctKernel::new();

    // ---- convex case: the flank of a solid cylinder of radius 5 -------------------------------
    let convex = kernel
        .create_cylinder(5.0, 10.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "wp18_1_flip_convex")
        .expect("solid cylinder");
    let convex_brep = kernel.occt_extract_brep_data(convex).expect("convex brep data");
    let convex_flank = convex_brep
        .faces
        .iter()
        .find(|face| face.surface == SurfaceKind::Cylinder)
        .expect("the solid cylinder has a lateral face");
    let convex_props = kernel
        .occt_surface_props(
            convex,
            convex_flank.index,
            0.5 * (convex_flank.u_min + convex_flank.u_max),
            0.5 * (convex_flank.v_min + convex_flank.v_max),
        )
        .expect("convex flank properties");

    // ---- concave case: the same radius 5 bounding a through hole (face is TopAbs_REVERSED) ----
    let block = kernel.create_box(40.0, 40.0, 20.0, "wp18_1_flip_block").expect("block");
    let bore = kernel
        .create_cylinder(5.0, 40.0, [20.0, 20.0, 0.0], [0.0, 0.0, 1.0], "wp18_1_flip_bore")
        .expect("bore tool");
    let holed = kernel
        .boolean_op(block, bore, ConstructiveOpKind::BooleanSubtract, "wp18_1_flip_subtract")
        .expect("block minus coaxial cylinder");
    let holed_brep = kernel.occt_extract_brep_data(holed).expect("holed brep data");
    let hole_wall = holed_brep
        .faces
        .iter()
        .find(|face| face.surface == SurfaceKind::Cylinder)
        .expect("the bored block has a cylindrical hole wall");
    let hole_props = kernel
        .occt_surface_props(
            holed,
            hole_wall.index,
            0.5 * (hole_wall.u_min + hole_wall.u_max),
            0.5 * (hole_wall.v_min + hole_wall.v_max),
        )
        .expect("hole wall properties");

    // Same radius => same curvature magnitude to machine precision...
    assert_close(
        convex_props.max_curvature.abs(),
        hole_props.min_curvature.abs(),
        REL_OCCT,
        "the convex wall and the cavity wall have the same |curvature| at radius 5",
    );
    // ...and the circumferential value is +1/5 on the convex wall, -1/5 in the cavity.
    assert_close(convex_props.max_curvature, 0.2, REL_OCCT, "convex wall: k_max");
    assert_near_zero(convex_props.min_curvature, 1e-12, "convex wall: k_min");
    assert_close(convex_props.mean_curvature, 0.1, REL_OCCT, "convex wall: H");
    assert_near_zero(hole_props.max_curvature, 1e-12, "cavity wall: k_max");
    assert_close(hole_props.min_curvature, -0.2, REL_OCCT, "cavity wall: k_min");
    assert_close(hole_props.mean_curvature, -0.1, REL_OCCT, "cavity wall: H");
    assert_near_zero(hole_props.gaussian_curvature, 1e-12, "cavity wall: K");
    // Both invariants still hold after the orientation-driven flip.
    for (label, props) in [("convex", &convex_props), ("cavity", &hole_props)] {
        assert_close(
            props.mean_curvature,
            0.5 * (props.max_curvature + props.min_curvature),
            REL_OCCT,
            &format!("{label}: H = (k_max + k_min) / 2"),
        );
        assert_close(
            props.gaussian_curvature,
            props.max_curvature * props.min_curvature,
            REL_OCCT,
            &format!("{label}: K = k_max * k_min"),
        );
    }

    // The reported normal is the material-outward one in both cases: away from the axis on the
    // convex wall (the material is inside), toward the bore axis at (20, 20) in the cavity (the
    // material is outside).
    assert!(
        dot3(convex_props.normal, [convex_props.point[0], convex_props.point[1], 0.0]) > 0.0,
        "convex wall normal must point away from the axis, got {:?} at {:?}",
        convex_props.normal,
        convex_props.point
    );
    let bore_radial = [hole_props.point[0] - 20.0, hole_props.point[1] - 20.0, 0.0];
    assert!(
        dot3(hole_props.normal, bore_radial) < 0.0,
        "cavity wall normal must point into the hole, got {:?} at {:?}",
        hole_props.normal,
        hole_props.point
    );
}

/// `surface_props_at_a_singular_point_refuses_instead_of_a_fake_number` — the degenerate-point
/// honesty witness.
///
/// The bridge reports `NaN` when OCCT says the curvature is undefined at a point, and an explicit
/// `Err` when even the normal is undefined. This case pins the second half down on the one singular
/// point the OCCT primitives here actually expose: the **apex of a cone**. On the support
/// `Geom_Cone` one end of the parameter range is the apex, where the whole `u` family collapses to a
/// single point, so `D1u = 0` and `CSLib::Normal` reports `D1uIsNull`: there is no normal, hence no
/// curvature, and nothing to report.
///
/// The assertions deliberately rule out the two dishonest answers a caller could otherwise get: an
/// `Ok` carrying `0.0` ("flat") or an `Ok` carrying `NaN` (pretending a value exists). A refused
/// point must be an `Err` that names the missing normal, and the same face must still answer
/// normally at a regular parameter — that is what proves the refusal is about the *point*, not the
/// face.
///
/// The remaining `IsCurvatureDefined() == false` branch (normal defined, curvature not) is not
/// reachable through these primitives; see REPORT §5 `not_covered` #8 for the derivation.
#[test]
fn surface_props_at_a_singular_point_refuses_instead_of_a_fake_number() {
    let kernel = OcctKernel::new();
    // Apex cone: base radius 5 at z = 0, apex 10 mm above, so the support `Geom_Cone` has one
    // singular end (the apex) and one regular one (the base circle).
    let cone = kernel
        .cone_solid(5.0, 0.0, 10.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "wp18_1_cone")
        .expect("apex cone");
    let brep = kernel.occt_extract_brep_data(cone).expect("cone brep data");
    let lateral = brep
        .faces
        .iter()
        .find(|face| face.surface == SurfaceKind::Cone)
        .expect("an apex cone has one lateral conical face");
    let u_mid = 0.5 * (lateral.u_min + lateral.u_max);

    // A regular parameter on the very same face answers normally, with finite curvature.
    let regular = kernel
        .occt_surface_props(cone, lateral.index, u_mid, 0.5 * (lateral.v_min + lateral.v_max))
        .expect("the mid-parameter of the conical face is a regular point");
    assert!(
        regular.max_curvature.is_finite() && regular.min_curvature.is_finite(),
        "a regular point on a cone must carry finite principal curvatures, got {:?}",
        (regular.max_curvature, regular.min_curvature)
    );

    // One end of the parameter range is the apex. Whatever end OCCT chose, it must be refused —
    // and refused with an `Err`, never with an `Ok` that fabricates `0.0` or `NaN`.
    let mut refused = Vec::new();
    for v in [lateral.v_min, lateral.v_max] {
        match kernel.occt_surface_props(cone, lateral.index, u_mid, v) {
            Ok(props) => assert!(
                props.max_curvature.is_finite() && props.min_curvature.is_finite(),
                "v = {v} returned Ok with a non-finite curvature {:?}; a singular point must be an \
                 Err, not a value",
                (props.max_curvature, props.min_curvature)
            ),
            Err(error) => {
                assert!(
                    error.contains("normal"),
                    "the refusal at v = {v} must name the missing normal, got: {error}"
                );
                refused.push(v);
            }
        }
    }
    assert_eq!(
        refused.len(),
        1,
        "an apex cone has exactly one singular end among [{}, {}]; refused = {refused:?}",
        lateral.v_min,
        lateral.v_max
    );

    // And the refusal carries a message rather than an empty string.
    let error = kernel
        .occt_surface_props(cone, lateral.index, u_mid, refused[0])
        .expect_err("already established above");
    assert!(
        error.contains("surface_props"),
        "the refusal must name the operation, got: {error}"
    );
}

/// `surface_props_just_below_a_cone_apex_reports_nan_curvature` — the `NaN` witness.
///
/// `NaN` means "the normal is defined at this point but the curvature is not", which is a different
/// answer from `Err` ("the normal itself is undefined"; see
/// `surface_props_at_a_singular_point_refuses_instead_of_a_fake_number`). It is reachable: on a
/// `Geom_Cone` the `u` tangent has magnitude `|D1u| = tan(alpha) * distance_to_apex`, and OCCT 8.0.1
/// requires `|D1|^2 > theLinTol^2` with `theLinTol = Precision::Confusion() = 1e-7` before it will
/// call a tangent defined (`LProp_SurfaceUtils::IsTangentUDefined`, reached from
/// `IsCurvatureDefined`). For this cone that leaves a band of about `2e-7` mm of parameter just
/// below the apex where the normal is still defined (`|D1u x D1v|` is ~4.5e-10 but `CSLib::Normal`
/// only rejects a *null* derivative) yet no curvature exists.
///
/// The assertions require the honest value and explicitly forbid the two plausible lies: `0.0`
/// ("flat") and a finite number. `point_continuity` degrades to `G1`, which is what "normal but no
/// curvature" means, and nothing panics.
#[test]
fn surface_props_just_below_a_cone_apex_reports_nan_curvature() {
    let kernel = OcctKernel::new();
    let cone = kernel
        .cone_solid(5.0, 0.0, 10.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "wp18_1_cone_nan")
        .expect("apex cone");
    let brep = kernel.occt_extract_brep_data(cone).expect("cone brep data");
    let lateral = brep
        .faces
        .iter()
        .find(|face| face.surface == SurfaceKind::Cone)
        .expect("an apex cone has one lateral conical face");
    let u_mid = 0.5 * (lateral.u_min + lateral.u_max);

    // 1e-9 mm of parameter below the apex: inside the degenerate band.
    let band = lateral.v_max - 1e-9;
    let props = kernel
        .occt_surface_props(cone, lateral.index, u_mid, band)
        .expect("inside the band the normal still exists, so the call must succeed");

    for (label, value) in [
        ("max_curvature", props.max_curvature),
        ("min_curvature", props.min_curvature),
        ("mean_curvature", props.mean_curvature),
        ("gaussian_curvature", props.gaussian_curvature),
    ] {
        assert!(
            value.is_nan(),
            "{label} at v = v_max - 1e-9 must be NaN (undefined), got {value:.17e}"
        );
        assert!(
            value != 0.0,
            "{label} must not be fabricated as 0.0 (which would read as 'flat'), got {value:.17e}"
        );
    }
    assert_eq!(
        props.point_continuity,
        Continuity::G1,
        "with a normal but no curvature the point is G1, got {:?}",
        props.point_continuity
    );
    assert!(
        props.max_direction.iter().all(|component| component.is_nan())
            && props.min_direction.iter().all(|component| component.is_nan()),
        "principal directions are undefined too, got {:?} / {:?}",
        props.max_direction,
        props.min_direction
    );
    // The normal is a real, finite unit vector at the same point: that is why this is `NaN`
    // curvature rather than `Err`.
    assert_close(norm3(props.normal), 1.0, REL_OCCT, "normal length inside the band");

    // Just outside the band (1e-5 mm of parameter below the apex) the curvature exists again, so
    // the `NaN` is a property of the point, not of the face.
    let outside = kernel
        .occt_surface_props(cone, lateral.index, u_mid, lateral.v_max - 1e-5)
        .expect("outside the band the call must succeed");
    assert!(
        outside.max_curvature.is_finite() && outside.min_curvature.is_finite(),
        "1e-5 below the apex the curvature must be finite again, got {:?}",
        (outside.max_curvature, outside.min_curvature)
    );
}

/// `min_distance_between_two_boxes_is_the_gap` — the tolerance-free distance witness.
///
/// Two 10 mm boxes, the second translated by `(20,0,0)`: the closest material points are
/// `(10,y,z)` and `(20,y,z)`, so `BRepExtrema_DistShapeShape` must answer exactly 10 mm. The test
/// also checks the returned closest points: they must be on the two facing faces, not the box
/// centres.
#[test]
fn min_distance_between_two_boxes_is_the_gap() {
    let kernel = OcctKernel::new();
    let first = kernel.create_box(10.0, 10.0, 10.0, "wp18_1_dist_a").expect("box a");
    let second = kernel
        .translate_solid(first, [20.0, 0.0, 0.0], "wp18_1_dist_b")
        .expect("translated box b");

    let distance: ShapeDistance = kernel.occt_min_distance(first, second).expect("distance");

    assert_close(distance.distance_mm, 10.0, EXACT_MM, "distance between the two boxes");
    assert!(
        distance.solution_count >= 1,
        "a solved distance must report at least one closest pair, got {}",
        distance.solution_count
    );
    // The closest point on box A is on its +x face (x = 10); on box B it is on its -x face (x = 20).
    assert_close(distance.point_a[0], 10.0, EXACT_MM, "closest point on box A, x");
    assert_close(distance.point_b[0], 20.0, EXACT_MM, "closest point on box B, x");
    assert_close(
        norm3([
            distance.point_b[0] - distance.point_a[0],
            distance.point_b[1] - distance.point_a[1],
            distance.point_b[2] - distance.point_a[2],
        ]),
        10.0,
        EXACT_MM,
        "distance between the reported closest points",
    );

    // A body against itself is 0, and that must be an answer rather than a refusal.
    let self_distance = kernel.occt_min_distance(first, first).expect("self distance");
    assert_near_zero(self_distance.distance_mm, EXACT_MM, "distance from a body to itself");
}

/// `check_solid_accepts_a_true_box` — the `BRepCheck_Analyzer` / shell-count / tolerance witness.
///
/// A `BRepPrimAPI_MakeBox` body is a valid single-shell solid with Euler characteristic
/// `V - E + F = 8 - 12 + 6 = 2`, and OCCT assigns it a positive `BRep_Tool::Tolerance`. The bridge
/// reports exactly those numbers from the real topology.
#[test]
fn check_solid_accepts_a_true_box() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(10.0, 20.0, 30.0, "wp18_1_check_box").expect("box");

    let check: SolidCheck = kernel.occt_check_solid(handle).expect("solid check");

    assert!(
        check.is_valid,
        "a MakeBox body must pass BRepCheck_Analyzer, status={:?}",
        check.status
    );
    assert_eq!(check.solid_count, 1, "one solid");
    assert_eq!(check.shell_count, 1, "one shell");
    assert_eq!(check.face_count, 6, "six faces");
    assert_eq!(check.edge_count, 12, "twelve edges");
    assert_eq!(check.vertex_count, 8, "eight vertices");
    assert!(
        check.min_tolerance_mm > 0.0,
        "BRep_Tool::Tolerance is positive, got {}",
        check.min_tolerance_mm
    );
    assert!(
        check.max_tolerance_mm >= check.min_tolerance_mm,
        "the reported tolerance range must be ordered, got [{}, {}]",
        check.min_tolerance_mm,
        check.max_tolerance_mm
    );
    assert!(
        check.max_tolerance_mm < 1e-3,
        "a MakeBox body is exact to ~1e-7 mm, so its tolerance must stay tiny, got {}",
        check.max_tolerance_mm
    );
}

/// `extract_brep_data_describes_box_faces_edges_and_pcurves` — the B-Rep report witness.
///
/// The box is 6 planes, 12 line edges, 1 shell and one **outer** wire per face with four edges
/// each and no inner wire, and every face-loop edge carries a 2D pcurve (that is what makes the
/// report useful for the drafting/IGES consumers in WP-18.2). 24 face-loop edges = 6 faces x 4.
#[test]
fn extract_brep_data_describes_box_faces_edges_and_pcurves() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(10.0, 20.0, 30.0, "wp18_1_brep_box").expect("box");

    let data = kernel.occt_extract_brep_data(handle).expect("brep data");

    assert_eq!(data.faces.len(), 6, "six faces");
    assert_eq!(data.edges.len(), 12, "twelve 3D edges");
    assert_eq!(data.shell_count, 1, "one shell");

    for face in &data.faces {
        assert_eq!(face.surface, SurfaceKind::Plane, "every box face is a plane");
        assert_eq!(face.wires.len(), 1, "a box face has exactly one wire");
        let wire = &face.wires[0];
        assert!(wire.outer, "the single box-face wire is the outer wire");
        assert_eq!(wire.edges.len(), 4, "a box face wire has four edges");
        assert!(
            face.wires.iter().all(|wire| wire.outer),
            "a plain box has no inner (hole) wire"
        );
        for loop_edge in &wire.edges {
            assert_eq!(
                loop_edge.curve,
                CurveKind::Line,
                "a box face-loop edge is a straight line in the plane"
            );
            assert_ne!(
                loop_edge.pcurve,
                CurveKind::None,
                "every box face-loop edge carries a 2D pcurve (needed by IGES type 144 / drafting)"
            );
        }
    }

    for edge in &data.edges {
        assert_eq!(edge.curve, CurveKind::Line, "a box edge is a 3D line");
        assert_eq!(edge.degree, 1, "a line has degree 1");
        assert!(!edge.rational, "a line is not rational");
        assert!(
            edge.pcurve_face_count >= 1,
            "a box edge is shared by two faces and must carry at least one pcurve, got {}",
            edge.pcurve_face_count
        );
        assert!(
            edge.length_mm > 0.0,
            "every box edge has a positive length, got {}",
            edge.length_mm
        );
    }
}

/// `analysis_bridge_refuses_a_garbage_brep_payload` — the honesty witness for the transfer.
///
/// `BinTools::Read` on bytes that are not a B-Rep must surface as an `Err`. Answering "valid" or
/// "distance 0" here would be exactly the class of lie contract D17 forbids.
#[test]
fn analysis_bridge_refuses_a_garbage_brep_payload() {
    let payloads: [&[u8]; 3] = [b"not-a-brep-payload", b"\x00\x01\x02\x03", b""];
    for payload in payloads {
        let check = analysis_bridge::check_solid(payload);
        assert!(
            check.is_err(),
            "an unreadable B-Rep payload must be refused, got {check:?} for {payload:?}"
        );
        let error = check.expect_err("already asserted above");
        assert!(!error.is_empty(), "the refusal must carry a message, got an empty one");
    }
}

/// `brep_round_trip_through_the_bridge_is_lossless` — the transfer witness.
///
/// `Solid::write_brep` -> `BinTools::Read` -> `Solid::read_brep` must return the same body: same
/// face count and the same enclosed volume to machine precision. A bridge that silently re-meshed
/// or rebuilt the shape would move at least one of them.
#[test]
fn brep_round_trip_through_the_bridge_is_lossless() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(10.0, 20.0, 30.0, "wp18_1_roundtrip").expect("box");
    let volume_before = kernel.solid_metrics(handle).expect("metrics").volume_mm3;
    assert_close(volume_before, 6000.0, EXACT_MM, "box volume 10x20x30");

    let brep_bytes = kernel.occt_brep_bytes(handle).expect("brep bytes");
    assert!(!brep_bytes.is_empty(), "the BinTools payload must not be empty");

    let decoded = analysis_bridge::decode_brep(&brep_bytes).expect("the payload must decode");
    assert_eq!(decoded.face_count, 6, "the round trip preserved the six faces");
    assert_eq!(decoded.edge_count, 12, "the round trip preserved the twelve edges");
    assert_close(decoded.volume_mm3, volume_before, REL_OCCT, "round-trip volume");
}

/// A planar 20 x 10 bilinear patch (degree 1x1, non-rational) as a `NurbsPatchInput`.
#[cfg(has_nurbs_ffi)]
fn planar_net<'a>(points: &'a [[f64; 3]], knots_u: &'a [f64], knots_v: &'a [f64]) -> NurbsPatchInput<'a> {
    NurbsPatchInput {
        control_points: points,
        nu: 2,
        nv: 2,
        degree_u: 1,
        degree_v: 1,
        knots_u,
        knots_v,
        weights: None,
    }
}

/// `extract_brep_data_reports_a_bspline_surface_for_a_nurbs_body` — the analytic/B-spline split.
///
/// The NURBS bridge builds a real `Geom_BSplineSurface`; the B-Rep report must classify that face
/// as `BSpline` (not "Plane"/"Other") and report its degrees and rational flag. This is what lets
/// WP-18.2 route IGES type 126/128 off the report instead of re-parsing the STEP text.
///
/// Requires the native NURBS bridge; `build.rs` emits `has_nurbs_ffi` for every toolchain it can
/// drive, and this test is skipped-by-compilation only where that bridge genuinely cannot exist.
#[cfg(has_nurbs_ffi)]
#[test]
fn extract_brep_data_reports_a_bspline_surface_for_a_nurbs_body() {
    let kernel = OcctKernel::new();
    let points = [[0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [20.0, 0.0, 0.0], [20.0, 10.0, 0.0]];
    let knots_u = [0.0, 0.0, 1.0, 1.0];
    let knots_v = [0.0, 0.0, 1.0, 1.0];
    let net = planar_net(&points, &knots_u, &knots_v);
    let handle = kernel.nurbs_patch(&net, 1.0, "wp18_1_nurbs").expect("nurbs patch");

    let data = kernel.occt_extract_brep_data(handle).expect("brep data");
    let bspline = data
        .faces
        .iter()
        .find(|face| face.surface == SurfaceKind::BSpline)
        .expect("the NURBS body carries a B-spline face");
    assert_eq!(bspline.degree_u, 1, "the patch is degree 1 in u");
    assert_eq!(bspline.degree_v, 1, "the patch is degree 1 in v");
    assert!(!bspline.rational, "a non-rational net builds a non-rational surface");
}
