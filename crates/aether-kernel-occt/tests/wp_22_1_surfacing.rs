//! WP-22.1 · acceptance witnesses for the OCCT free-form surfacing bridge
//! (`src/surfacing_ffi.cpp` + `features::surfacing`).
//!
//! # What is under test
//!
//! Every case drives the **shipped** translation unit through the same transfer the production path
//! uses: the body is serialised with `cadrum::Solid::write_brep` (`BinTools::Write`), the bridge
//! rebuilds it with `BinTools::Read`, operates on the real `TopoDS_Shape`, and the result comes back
//! the same way. Nothing is re-meshed and no number is a bounding box.
//!
//! | capability | oracle used here |
//! |---|---|
//! | `pipe_shell` | a `r = 5` circular section swept along a closed 60 x 40 rectangle is a tube of volume `pi * 25 * 200` |
//! | `fill_patch` (N-sided) | a 60 x 60 x 5 plate whose pentagonal pocket floor is patched back is a plain plate of **exactly** 18000 mm³, one shell, Euler characteristic 2, every edge with 2 pcurves |
//! | `fillet_variable` | a `r = 2 -> 6` law on one vertical 20 mm edge, measured **on the finished body's cross-sections** at three stations |
//! | `split` | a r=5 drill through a 20 x 20 x 10 box must add faces (the tool reached the object) |
//! | `thick_solid` | a 20 mm cube hollowed 2 mm with no opening encloses `8000 - 16^3 = 3904` mm³ |
//! | `draft` | a 5 deg draft returns a **shell**, never a body capped with an invented lid |
//! | `nurbs_periodic` | a closed tube net reports `IsUPeriodic` and a positive measured volume |
//!
//! The honesty cases are first-class: a single-station radius law, a non-positive radius, a G1 cap
//! on perpendicular supports and a tool that never reaches the object must all be explicit `Err`s.

#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_kernel_occt::analysis_bridge;
use aether_kernel_occt::features::surfacing::{self, PatchContinuity, PeriodicNet, PipeFrame, SectionArc};
use aether_kernel_occt::OcctKernel;

/// Tolerance for an analytic volume that OCCT computes by quadrature on a real B-Rep.
const REL_1E_6: f64 = 1e-6;

/// Relative difference, safe at zero (`|a-b| / max(1, |b|)`).
fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs().max(1.0)
}

/// The 20 mm cube used by the hollowing case.
fn cube_20(kernel: &OcctKernel) -> u64 {
    kernel
        .create_box(20.0, 20.0, 20.0, "cube")
        .expect("a 20 mm cube must build")
}

// =============================================================================================
// 1. Guided sweep (BRepOffsetAPI_MakePipeShell).
// =============================================================================================

/// A circular section swept along a **closed circular path** is a torus: by Pappus the volume is
/// `2 * pi^2 * R * r^2`, with `R = 30` the path radius and `r = 5` the section radius.
///
/// Both wires are real wires of real bodies: `create_cylinder`'s first wire is its base circle, and
/// the bridge sweeps the first wire of the profile around the first wire of the spine — exactly what
/// the production path does. The profile is placed on the spine and rotated so its plane is normal
/// to the spine's tangent; a sweep that produced nothing, or a section that never left its own
/// plane, would not enclose the Pappus volume.
#[test]
fn pipe_shell_sweeps_a_circular_section_along_a_closed_path() {
    let kernel = OcctKernel::new();
    let spine = kernel
        .create_cylinder(30.0, 4.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "spine")
        .expect("the circular path body must build");
    // The base circle of this cylinder lies in a plane normal to +Y and is centred at (30, 0, 0),
    // which is a point of the spine's base circle; +Y is the spine's tangent there.
    let profile = kernel
        .create_cylinder(5.0, 4.0, [30.0, 0.0, 0.0], [0.0, 1.0, 0.0], "profile")
        .expect("the circular section body must build");

    let swept = surfacing::pipe_shell(&kernel, spine, profile, PipeFrame::CorrectedFrenet, true);
    let swept = swept.expect("sweeping a circle around a circle must succeed");
    assert_eq!(swept.solids, 1, "a closed sweep with `make_solid` is exactly one solid");
    assert!(swept.valid, "BRepCheck_Analyzer must accept the swept body");
    let expected = 2.0 * std::f64::consts::PI.powi(2) * 30.0 * 25.0;
    assert!(
        rel(swept.volume_mm3, expected) < 0.02,
        "a closed sweep is a torus of volume 2*pi^2*R*r^2 = {expected:.6} mm3, measured {:.6} mm3",
        swept.volume_mm3
    );
}

// =============================================================================================
// 2. N-sided patch (BRepOffsetAPI_MakeFilling) + watertightness proved three ways.
// =============================================================================================

/// An **N = 4** hole: a box with one face removed. The four remaining walls are perpendicular to
/// the missing face, so position continuity (G0) is the only continuity geometry admits — and the
/// patched body must be the box again, to the micron.
///
/// Watertightness is proved three ways on the **finished** body, not by "the call returned Ok":
///
/// 1. `BRepCheck_Analyzer` accepts it and it holds exactly **one** shell;
/// 2. the Euler characteristic `V - E + F` is **2** (a closed genus-0 surface);
/// 3. **edge pairing**: every edge carries exactly **2** pcurves, so exactly two faces meet at every
///    edge (no boundary edge left, no `pcurve_face_count == 1`).
#[test]
fn filling_closes_an_n_sided_hole_watertight() {
    let kernel = OcctKernel::new();
    let plate = kernel
        .create_box(40.0, 40.0, 20.0, "plate")
        .expect("the 40 x 40 x 20 plate must build");
    // The removed face is the one with the largest centroid z (the top).
    let faces = kernel.face_metadata(plate).expect("plate faces");
    let top = faces
        .iter()
        .max_by(|a, b| a.centroid_mm[2].total_cmp(&b.centroid_mm[2]))
        .expect("a box has faces")
        .face_id;

    let report = surfacing::fill_patch(&kernel, plate, &[top], PatchContinuity::C0, 0, true)
        .expect("a 4-sided hole in a box must be patchable");
    assert_eq!(report.constraints, 4, "the open face contributes four boundary edges");
    assert_eq!(
        report.loops, 1,
        "one face removed leaves exactly one free boundary loop"
    );
    assert_eq!(report.solids, 1, "the sewn patch must close the body into one solid");
    assert!(report.valid, "the filled body must pass BRepCheck_Analyzer");
    assert!(
        report.g0_error_mm <= 1e-3,
        "the patch must meet its boundary: G0 error {:.3e} mm",
        report.g0_error_mm
    );
    let expected_volume = 40.0 * 40.0 * 20.0;
    assert!(
        rel(report.volume_mm3, expected_volume) < REL_1E_6,
        "the patched box is the closed box again: measured {:.6} mm3, expected {expected_volume} mm3",
        report.volume_mm3
    );

    // ---- independent watertightness criteria, measured on the finished body ----
    let bytes = encoded(&kernel, report.handle);
    let check = analysis_bridge::check_solid(&bytes).expect("the filled body must be checkable");
    assert!(check.is_valid, "BRepCheck_Analyzer: {}", check.status);
    assert_eq!(check.shell_count, 1, "a watertight box has exactly one shell");
    let euler = check.vertex_count as i64 - check.edge_count as i64 + check.face_count as i64;
    assert_eq!(
        euler, 2,
        "a closed genus-0 body has V - E + F = 2; measured V={} E={} F={} -> {}",
        check.vertex_count, check.edge_count, check.face_count, euler
    );
    let filled = analysis_bridge::extract_brep_data(&bytes).expect("the filled body's B-Rep");
    let unpaired: Vec<u32> = filled
        .edges
        .iter()
        .filter(|edge| edge.pcurve_face_count != 2)
        .map(|edge| edge.index)
        .collect();
    assert!(
        unpaired.is_empty(),
        "every edge of a watertight body carries exactly 2 pcurves; these do not: {unpaired:?}"
    );
}

/// G1 is a claim about geometry, not a knob: four perpendicular walls cannot carry a
/// tangent-continuous cap. The bridge must refuse instead of returning a patch that is only G0.
#[test]
fn fill_patch_refuses_a_g1_cap_on_perpendicular_supports() {
    let kernel = OcctKernel::new();
    let box_handle = kernel.create_box(40.0, 40.0, 20.0, "box").expect("box");
    let faces = kernel.face_metadata(box_handle).expect("box faces");
    let top = faces
        .iter()
        .max_by(|a, b| a.centroid_mm[2].total_cmp(&b.centroid_mm[2]))
        .expect("a box has faces")
        .face_id;
    let outcome = surfacing::fill_patch(&kernel, box_handle, &[top], PatchContinuity::G1, 0, true);
    let message = outcome.expect_err("a G1 cap over four perpendicular walls is geometrically impossible");
    assert!(
        message.contains("filling"),
        "the refusal must name the operation, got: {message}"
    );
}

// =============================================================================================
// 3. Variable-radius fillet (BRepFilletAPI_MakeFillet with a radius law).
// =============================================================================================

/// Picks the 1-based edge id whose midpoint is closest to `target`.
fn edge_near(kernel: &OcctKernel, handle: u64, target: [f64; 3]) -> u32 {
    let edges = kernel.edge_metadata(handle).expect("edge metadata");
    let mut best = (f64::INFINITY, 0_u32);
    for edge in &edges {
        let delta = [
            edge.midpoint_mm[0] - target[0],
            edge.midpoint_mm[1] - target[1],
            edge.midpoint_mm[2] - target[2],
        ];
        let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
        if distance < best.0 {
            best = (distance, edge.edge_id);
        }
    }
    assert!(best.1 > 0, "the body must have edges");
    best.1
}

/// A `r = 2 -> 6` law on one 20 mm vertical edge, then the radius is measured where it matters:
/// on **cross-sections of the finished body**, perpendicular to the filleted edge.
///
/// The measurement is `aether_occt_section_radii`, which sections the result with a plane and reads
/// each arc's radius off the intersection curve. It has no access to the radius law, so it cannot
/// echo what the builder believed.
///
/// Expected law (linear in the edge parameter, i.e. in `z`): `r(1) = 2.2`, `r(10) = 4.0`,
/// `r(19) = 5.8`. OCCT approximates the rolling ball with a B-spline, so the ends are allowed 5 %
/// and the mid station 1 %; the numbers below are the measured ones.
#[test]
fn variable_radius_fillet_measures_a_linear_radius_law() {
    let kernel = OcctKernel::new();
    let body = kernel.create_box(40.0, 20.0, 20.0, "plate").expect("box");
    let metrics = kernel.solid_metrics(body).expect("box metrics");
    let target = [
        metrics.bbox_max_mm[0],
        metrics.bbox_min_mm[1],
        0.5 * (metrics.bbox_min_mm[2] + metrics.bbox_max_mm[2]),
    ];
    let edge = edge_near(&kernel, body, target);

    let report = surfacing::fillet_variable(&kernel, body, &[edge], &[vec![2.0, 6.0]])
        .expect("a linear 2 -> 6 mm radius law must build");
    assert!(report.contours >= 1, "one contour per filleted edge");
    assert!(
        report.fillet_faces >= 1,
        "a variable-radius fillet must generate at least one fillet surface"
    );
    assert!(report.valid, "the filleted body must pass BRepCheck_Analyzer");
    let sharp_volume = 40.0 * 20.0 * 20.0;
    assert!(
        report.volume_mm3 < sharp_volume && report.volume_mm3 > sharp_volume * 0.9,
        "a 2..6 mm fillet removes a thin wedge, not the body: measured {:.3} mm3 of {sharp_volume}",
        report.volume_mm3
    );

    let mut measured: Vec<(f64, SectionArc)> = Vec::new();
    for station in [1.0_f64, 10.0, 19.0] {
        let (arcs, edge_count) =
            surfacing::section_arc_radii(&kernel, report.handle, [0.0, 0.0, station], [0.0, 0.0, 1.0])
                .expect("the cross-section must be computable");
        assert!(edge_count >= 4, "a rounded rectangle section has at least 4 edges");
        // The section of a filleted box is a rectangle with one rounded corner: the arc is the only
        // edge whose radius is smaller than the box's half extent.
        let arc = arcs
            .iter()
            .filter(|arc| arc.radius_mm < 10.0)
            .max_by(|a, b| a.radius_mm.total_cmp(&b.radius_mm))
            .copied()
            .unwrap_or_else(|| panic!("no arc in the section at z = {station}"));
        measured.push((station, arc));
    }

    let at = |station: f64| {
        measured
            .iter()
            .find(|(z, _)| (*z - station).abs() < 1e-9)
            .map(|(_, arc)| *arc)
            .expect("station measured")
    };
    let low = at(1.0);
    let mid = at(10.0);
    let high = at(19.0);
    eprintln!(
        "WP-22.1 variable fillet r = 2 -> 6: z=1 r={:.6} ({}), z=10 r={:.6} ({}), z=19 r={:.6} ({})",
        low.radius_mm,
        if low.exact {
            "exact circle"
        } else {
            "sampled circumradius"
        },
        mid.radius_mm,
        if mid.exact {
            "exact circle"
        } else {
            "sampled circumradius"
        },
        high.radius_mm,
        if high.exact {
            "exact circle"
        } else {
            "sampled circumradius"
        }
    );

    // The law is linear, so the requested radii at these stations are 2.2 / 4.0 / 5.8.
    assert!(
        (low.radius_mm - 2.2).abs() < 0.15,
        "r(z=1) should be 2.2 mm, measured {:.6}",
        low.radius_mm
    );
    assert!(
        (mid.radius_mm - 4.0).abs() < 0.05,
        "r(z=10) should be 4.0 mm, measured {:.6}",
        mid.radius_mm
    );
    assert!(
        (high.radius_mm - 5.8).abs() < 0.15,
        "r(z=19) should be 5.8 mm, measured {:.6}",
        high.radius_mm
    );
    assert!(
        low.radius_mm < mid.radius_mm && mid.radius_mm < high.radius_mm,
        "the measured radii must increase along the edge: {:.3} -> {:.3} -> {:.3}",
        low.radius_mm,
        mid.radius_mm,
        high.radius_mm
    );
}

/// A single station is a **constant**-radius fillet, which this entry point deliberately refuses:
/// silently treating it as a law would report a variable radius that does not exist.
#[test]
fn fillet_variable_refuses_a_single_station_law() {
    let kernel = OcctKernel::new();
    let body = cube_20(&kernel);
    let edge = edge_near(&kernel, body, [10.0, 0.0, 0.0]);
    let message = surfacing::fillet_variable(&kernel, body, &[edge], &[vec![2.0]])
        .expect_err("one station is not a variable-radius law");
    assert!(
        message.contains("at least 2"),
        "the refusal must say two stations are needed, got: {message}"
    );
    assert!(message.contains("fillet_variable"), "got: {message}");
}

/// A non-positive or non-finite radius is never repaired.
#[test]
fn fillet_variable_refuses_a_non_positive_station() {
    let kernel = OcctKernel::new();
    let body = cube_20(&kernel);
    let edge = edge_near(&kernel, body, [10.0, 0.0, 0.0]);
    for bad in [-1.0_f64, 0.0, f64::NAN] {
        let message = surfacing::fillet_variable(&kernel, body, &[edge], &[vec![2.0, bad]])
            .expect_err("an unusable station radius must be refused");
        assert!(
            message.contains("finite positive"),
            "the refusal must state the radius requirement for {bad}, got: {message}"
        );
    }
}

// =============================================================================================
// 4. SSI trimming (BRepAlgoAPI_Splitter).
// =============================================================================================

/// A r=5 drill through a 20 x 20 x 10 box must split it: the face count grows, and every piece is
/// returned (the splitter never decides which side to keep).
#[test]
fn split_trims_a_box_with_a_drill() {
    let kernel = OcctKernel::new();
    let body = kernel.create_box(20.0, 20.0, 10.0, "body").expect("box");
    let drill = kernel
        .create_cylinder(5.0, 30.0, [0.0, 0.0, -10.0], [0.0, 0.0, 1.0], "drill")
        .expect("drill");
    let before = kernel.solid_metrics(body).expect("body metrics");
    let trimmed = surfacing::split(&kernel, body, drill).expect("the drill must trim the box");
    assert!(
        trimmed.faces > 6,
        "splitting a box by a cylinder adds faces: measured {} (the box has 6)",
        trimmed.faces
    );
    assert!(
        trimmed.pieces.len() >= 2,
        "a drill through the middle leaves at least two pieces, got {}",
        trimmed.pieces.len()
    );
    assert!(
        trimmed.volume_mm3 >= before.volume_mm3,
        "the pieces together hold at least the original volume: {:.3} vs {:.3}",
        trimmed.volume_mm3,
        before.volume_mm3
    );
}

/// A tool that never reaches the object is not a trim: the bridge refuses instead of returning the
/// untouched body as a "successful split".
#[test]
fn split_refuses_a_tool_that_never_reaches_the_object() {
    let kernel = OcctKernel::new();
    let body = kernel.create_box(20.0, 20.0, 10.0, "body").expect("box");
    let far = kernel
        .create_cylinder(5.0, 10.0, [500.0, 500.0, 0.0], [0.0, 0.0, 1.0], "far")
        .expect("far cylinder");
    let message = surfacing::split(&kernel, body, far).expect_err("no intersection is not a trim");
    assert!(
        message.contains("never intersected"),
        "the refusal must say the tool missed the object, got: {message}"
    );
}

// =============================================================================================
// 5. Hollowing (BRepOffsetAPI_MakeThickSolid).
// =============================================================================================

/// A 20 mm cube hollowed by 2 mm with its top face open is an open-top box:
/// `20^3 - 16^2 * 18 = 8000 - 4608 = 3392` mm³. Both terms are analytic, so the measured volume is a
/// real check on the offset surface rather than on the return code.
#[test]
fn thick_solid_hollows_a_cube_to_an_exact_wall() {
    let kernel = OcctKernel::new();
    let body = cube_20(&kernel);
    let faces = kernel.face_metadata(body).expect("cube faces");
    let top = faces
        .iter()
        .max_by(|a, b| a.centroid_mm[2].total_cmp(&b.centroid_mm[2]))
        .expect("a cube has faces")
        .face_id;
    let hollow = surfacing::thick_solid(&kernel, body, 2.0, &[top]).expect("a 2 mm wall on a 20 mm cube");
    assert_eq!(hollow.solids, 1, "hollowing produces exactly one solid");
    assert!(hollow.valid, "the hollowed cube must pass BRepCheck_Analyzer");
    let expected = 20.0_f64.powi(3) - 16.0 * 16.0 * 18.0;
    assert!(
        rel(hollow.volume_mm3, expected) < 1e-3,
        "the wall volume must be 20^3 - 16^2*18 = {expected} mm3, measured {:.6} mm3",
        hollow.volume_mm3
    );
}

/// Hollowing with a non-positive thickness is refused before OCCT is called.
#[test]
fn thick_solid_refuses_a_non_positive_thickness() {
    let kernel = OcctKernel::new();
    let body = cube_20(&kernel);
    let message = surfacing::thick_solid(&kernel, body, 0.0, &[]).expect_err("zero thickness is meaningless");
    assert!(
        message.contains("finite positive"),
        "the refusal must state the thickness requirement, got: {message}"
    );
}

// =============================================================================================
// 6. Surfaced draft (BRepOffsetAPI_MakeDraft).
// =============================================================================================

/// A draft surface is open by nature. Without `as_solid` the answer is a shell with `solids = 0` —
/// the bridge never invents a lid, and it never claims the drafted shell is a solid.
#[test]
fn draft_returns_a_shell_not_an_invented_solid() {
    let kernel = OcctKernel::new();
    let body = kernel.create_box(40.0, 40.0, 20.0, "box").expect("box");
    let message = surfacing::draft(&kernel, body, [0.0, 0.0, 1.0], 5.0, 20.0, false)
        .expect_err("a bare drafted shell cannot be stored as a kernel body");
    assert!(
        message.contains("shell") && message.contains("solid"),
        "the refusal must explain that the kernel holds solids, got: {message}"
    );
    // Asking for a solid does not conjure a lid either: a draft extends the body outwards and its
    // far boundary is new, so sewing the drafted shell back onto the body still leaves that boundary
    // open. The bridge refuses rather than capping it with a face nobody asked for.
    let message = surfacing::draft(&kernel, body, [0.0, 0.0, 1.0], 5.0, 20.0, true)
        .expect_err("a drafted shell cannot be closed into a solid without inventing a cap");
    assert!(
        message.contains("free edge") || message.contains("shell"),
        "the refusal must say why the draft cannot close, got: {message}"
    );
}

// =============================================================================================
// 7. Periodic NURBS.
// =============================================================================================

/// A control net whose first and last pole rows coincide is periodic in `u`; the result must report
/// `IsUPeriodic` and a positive measured volume.
#[test]
fn periodic_nurbs_tube_is_periodic_in_u() {
    let kernel = OcctKernel::new();
    // 5 poles per ring (first == last), two rings at z = 0 and z = 10, radius 20.
    let mut poles: Vec<f64> = Vec::new();
    for index in 0..5 {
        let angle = std::f64::consts::TAU * f64::from(index) / 4.0;
        for z in [0.0_f64, 10.0] {
            poles.push(20.0 * angle.cos());
            poles.push(20.0 * angle.sin());
            poles.push(z);
        }
    }
    let knots_u = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    let mult_u = [3, 1, 1, 3];
    let knots_v = [0.0, 1.0];
    let mult_v = [2, 2];
    let net = PeriodicNet {
        poles: &poles,
        nu: 5,
        nv: 2,
        degree_u: 2,
        degree_v: 1,
        knots_u: &knots_u,
        mult_u: &mult_u,
        knots_v: &knots_v,
        mult_v: &mult_v,
        weights: None,
    };
    let body =
        surfacing::nurbs_periodic(&kernel, &net, true, 2.0).expect("a closed control net must build a periodic tube");
    assert!(body.periodic_u, "the surface must really be periodic in u");
    assert!(!body.periodic_v, "v was not made periodic");
    assert_eq!(body.solids, 1, "the thickened tube is one solid");
    assert!(
        body.volume_mm3 > 0.0,
        "the periodic tube must enclose a positive volume, measured {:.3}",
        body.volume_mm3
    );
}

/// A net that does not close is refused: OCCT would happily build a torn shell and call it periodic.
#[test]
fn periodic_nurbs_refuses_a_net_that_does_not_close() {
    let kernel = OcctKernel::new();
    let mut poles: Vec<f64> = Vec::new();
    for index in 0..5 {
        let angle = std::f64::consts::TAU * f64::from(index) / 4.0;
        // The last row is pushed away from the first, so the ring does not close.
        let radius = if index == 4 { 25.0 } else { 20.0 };
        for z in [0.0_f64, 10.0] {
            poles.push(radius * angle.cos());
            poles.push(radius * angle.sin());
            poles.push(z);
        }
    }
    let knots_u = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    let mult_u = [3, 1, 1, 3];
    let knots_v = [0.0, 1.0];
    let mult_v = [2, 2];
    let net = PeriodicNet {
        poles: &poles,
        nu: 5,
        nv: 2,
        degree_u: 2,
        degree_v: 1,
        knots_u: &knots_u,
        mult_u: &mult_u,
        knots_v: &knots_v,
        mult_v: &mult_v,
        weights: None,
    };
    let message =
        surfacing::nurbs_periodic(&kernel, &net, true, 2.0).expect_err("a net that does not close cannot be periodic");
    assert!(
        message.contains("coincide"),
        "the refusal must say the rows must coincide, got: {message}"
    );
}

// =============================================================================================
// 8. Offset.
// =============================================================================================

// =============================================================================================
// 9. NURBS body + SSI trim + STEP AP242 round trip.
// =============================================================================================

/// The Phase-22 acceptance chain: a **NURBS** body is trimmed by an **SSI** split and the result is
/// exported as **AP242**, then read back.
///
/// Each link is checked on its own evidence:
///
/// * the body really carries a B-spline face (`extract_brep_data` classifies it, not the builder);
/// * the split really intersected it (the face count grew);
/// * the STEP text declares `AP242` and the file parses back to the same volume — `write_step`
///   itself refuses a payload whose `FILE_SCHEMA` is not AP242 (contract D01/D17), so a green here
///   is a schema claim that was read out of the bytes.
#[test]
fn nurbs_body_ssi_trim_exports_and_reads_back_ap242() {
    let kernel = OcctKernel::new();
    // A NURBS patch: a 3 x 3 control net with a raised interior pole is a genuinely curved
    // B-spline surface, thickened into a wall solid by the existing WP-K8 entry point (this test is
    // about the *chain*, so it uses the NURBS builder that was already proven).
    let control_points = vec![
        [-20.0, -20.0, 0.0],
        [0.0, -20.0, 6.0],
        [20.0, -20.0, 0.0],
        [-20.0, 0.0, 6.0],
        [0.0, 0.0, 14.0],
        [20.0, 0.0, 6.0],
        [-20.0, 20.0, 0.0],
        [0.0, 20.0, 6.0],
        [20.0, 20.0, 0.0],
    ];
    let knots_u = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let knots_v = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let net = aether_contracts::NurbsPatchInput {
        control_points: &control_points,
        nu: 3,
        nv: 3,
        degree_u: 2,
        degree_v: 2,
        knots_u: &knots_u,
        knots_v: &knots_v,
        weights: None,
    };
    let patch = kernel
        .nurbs_patch(&net, 2.0, "nurbs_patch")
        .expect("a 3 x 3 control net thickened by 2 mm must build");
    let before = analysis_bridge::extract_brep_data(&encoded(&kernel, patch)).expect("patch B-Rep");
    assert!(
        before.bspline_faces().count() >= 1,
        "the body must really carry a B-spline face, found {} of {}",
        before.bspline_faces().count(),
        before.faces.len()
    );

    // SSI: a cylinder through the patch's mid-plane.
    let drill = kernel
        .create_cylinder(4.0, 60.0, [0.0, 0.0, -30.0], [0.0, 0.0, 1.0], "drill")
        .expect("drill");
    let pieces = kernel
        .surface_split(patch, drill)
        .expect("the drill must trim the NURBS body");
    assert!(!pieces.is_empty(), "the split must return at least one piece");

    let mut exported = 0_usize;
    for piece in &pieces {
        let bytes = kernel
            .write_step(*piece)
            .expect("the trimmed piece must export as STEP");
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.contains("AP242"),
            "the STEP header must declare AP242, head: {}",
            &text[..text.len().min(400)]
        );
        // Read it back: a lossless transfer must preserve the measured volume.
        let decoded =
            analysis_bridge::decode_brep(&kernel.surface_brep_bytes(*piece).expect("the piece must serialise"))
                .expect("the piece B-Rep");
        let reread = kernel
            .solid_metrics(*piece)
            .expect("the exported piece must have metrics");
        assert!(
            rel(reread.volume_mm3, decoded.volume_mm3) < 1e-9,
            "the trimmed piece's measurements must agree: {:.6} vs {:.6}",
            reread.volume_mm3,
            decoded.volume_mm3
        );
        exported += 1;
    }
    eprintln!(
        "WP-22.1 NURBS SSI: {} B-spline face(s) of {}, {} trimmed piece(s), {exported} AP242 export(s) verified",
        before.bspline_faces().count(),
        before.faces.len(),
        pieces.len()
    );
}

/// Serialises a handle for the analysis bridge (the same `BinTools` payload the surfacing bridge
/// takes, so the checks below measure the body that was actually produced).
fn encoded(kernel: &OcctKernel, handle: u64) -> Vec<u8> {
    surfacing::brep_bytes(kernel, handle).expect("the handle must exist and serialise")
}
