//! Fatal-defect gate for the OCCT feature backend (T3: true-arc fillet, chamfer, inward shell,
//! world-origin inertia).
//!
//! Every expected number is analytic and stated in the test that checks it, never "whatever OCCT
//! returned":
//!
//! * fillet of one `L` mm long edge with radius `r` removes `L * (r^2 - pi*r^2/4)` (the square
//!   around the edge minus the quarter cylinder);
//! * chamfer of one `L` mm long edge with distance `d` removes `L * d^2/2` (a right isosceles
//!   triangular prism);
//! * an open-top inward shell of a `100 x 80 x 50` box with a 2 mm wall is
//!   `400000 - 96*76*48 = 49792` mm^3 and does not move the bounding box;
//! * inertia is about the **world origin** at unit density (contract D5), so the same box moved
//!   +1000 mm along x gains the parallel-axis term in `Iyy`.
//!
//! The negative controls are equally load-bearing: fillet/chamfer must not silently return the
//! untouched base (contract D15.5), a shell that changes nothing must be rejected (contract D4.3),
//! and the base handle must stay valid after every feature (handle table, contract D1).

use aether_contracts::{GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
use aether_kernel_occt::OcctKernel;

/// Relative tolerance for the two feature volumes (the analytic values are exact).
const FEATURE_REL_TOL: f64 = 1e-6;
/// Relative tolerance for shell volumes (contract D4.2 asks for 1e-9).
const SHELL_REL_TOL: f64 = 1e-9;
/// Relative tolerance for the inertia tensor (contract D5).
const INERTIA_REL_TOL: f64 = 1e-9;
/// Absolute tolerance, in mm, for the loose bounding box (contract D12).
const BBOX_TOL_MM: f64 = 1e-5;

fn assert_rel_eq(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

fn assert_bbox_eq(actual_min: [f64; 3], actual_max: [f64; 3], expected_min: [f64; 3], expected_max: [f64; 3]) {
    for axis in 0..3 {
        assert!(
            (actual_min[axis] - expected_min[axis]).abs() <= BBOX_TOL_MM,
            "bbox_min[{axis}]: actual {:.9}, expected {:.9} (tolerance {BBOX_TOL_MM:.0e})",
            actual_min[axis],
            expected_min[axis]
        );
        assert!(
            (actual_max[axis] - expected_max[axis]).abs() <= BBOX_TOL_MM,
            "bbox_max[{axis}]: actual {:.9}, expected {:.9} (tolerance {BBOX_TOL_MM:.0e})",
            actual_max[axis],
            expected_max[axis]
        );
    }
}

/// Selects the `L` mm edge of the top face at `x = min_x` that runs along Y.
///
/// `EdgeParallel` keeps the four Y-parallel box edges; `WithinSphere` (centred on the edge's
/// midpoint, radius below the 50 mm distance to the parallel edge on the bottom face) keeps
/// exactly one of them. The radius is chosen so that the answer is the same whether the selector
/// tests the polyline midpoint, the nearest point or the whole edge: 45 mm contains the midpoint
/// (distance 0) and still excludes every other Y-parallel edge (closest distance 50 mm).
fn lengthwise_top_edge_selector(midpoint: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 1.0,
            },
            SemanticPredicateContract::WithinSphere {
                center: midpoint,
                radius_mm: 45.0,
            },
        ]),
    }
}

/// Selects the open top face: a plane whose outward normal is `+Z`.
fn top_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 0.5,
            bidirectional: false,
        },
    }
}

/// A selector that deliberately hits nothing: a 1 mm sphere a kilometre away from the body.
fn empty_edge_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [1_000.0, 1_000.0, 1_000.0],
            radius_mm: 1.0,
        },
    }
}

fn empty_face_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [1_000.0, 1_000.0, 1_000.0],
            radius_mm: 1.0,
        },
    }
}

#[test]
fn fillet_is_a_true_arc() {
    // 100 x 80 x 50 box, one 80 mm long edge, r = 6: the material removed by a true rolling-ball
    // fillet is L * (r^2 - pi*r^2/4) = 80 * (36 - 9*pi) = 618.0532894154... mm^3.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let before = kernel.solid_metrics(base).unwrap();
    assert_rel_eq(before.volume_mm3, 400_000.0, 1e-12, "base box volume");

    let selector = lengthwise_top_edge_selector([0.0, 40.0, 50.0]);
    let (filleted, warning) = kernel
        .apply_fillet(base, &selector, 6.0, "fillet-r6")
        .expect("a 6 mm fillet on an 80 mm edge of a 100x80x50 box must succeed");
    assert!(
        warning.is_none(),
        "the OCCT backend never self-heals: success must carry no warning (contract D15.1), got {warning:?}"
    );
    assert_ne!(filleted, base, "apply_fillet must return a new handle, not the base");

    let after = kernel.solid_metrics(filleted).unwrap();
    let removed = 80.0 * (6.0_f64.powi(2) - std::f64::consts::PI * 6.0_f64.powi(2) / 4.0);
    assert_rel_eq(
        after.volume_mm3,
        400_000.0 - removed,
        FEATURE_REL_TOL,
        "filleted volume (true arc removes 80*(36 - 9*pi) mm^3)",
    );

    // A true arc also shows in the surface area: both adjacent faces lose an r*L strip, the two
    // end faces lose the cross-section between the sharp corner and the arc (r^2 - pi*r^2/4 each,
    // the fillet terminates flush at both ends), and the new quarter-cylinder contributes
    // (pi/2 * r) * L. A 2-facet prism approximation would not match this.
    let cylinder_area = (std::f64::consts::FRAC_PI_2 * 6.0) * 80.0;
    let end_face_loss = 6.0_f64.powi(2) - std::f64::consts::PI * 6.0_f64.powi(2) / 4.0;
    let expected_area = 34_000.0 - 2.0 * 6.0 * 80.0 - 2.0 * end_face_loss + cylinder_area;
    assert_rel_eq(
        after.surface_area_mm2,
        expected_area,
        FEATURE_REL_TOL,
        "filleted surface area (one true cylindrical face, two trimmed end faces)",
    );

    // The base handle must stay valid and untouched (contract D1: features add a version).
    let base_after = kernel.solid_metrics(base).unwrap();
    assert_rel_eq(
        base_after.volume_mm3,
        400_000.0,
        1e-12,
        "base handle after apply_fillet",
    );

    eprintln!(
        "T3 fillet_is_a_true_arc: removed={removed:.12} volume={:.9} area={:.9}",
        after.volume_mm3, after.surface_area_mm2
    );
}

#[test]
fn fillet_r49_succeeds_and_r60_errors() {
    // 100 x 100 x 50 plate, fillet on the 100 mm top edge. The plate is 50 mm thick, so a 49 mm
    // radius fits while 60 mm does not.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 100.0, 50.0, "plate").unwrap();
    let selector = lengthwise_top_edge_selector([0.0, 50.0, 50.0]);

    let (accepted, warning) = kernel
        .apply_fillet(base, &selector, 49.0, "fillet-r49")
        .expect("r = 49 must fit a 100x100x50 plate");
    assert!(
        warning.is_none(),
        "OCCT success carries no healing warning (contract D15.1)"
    );
    let accepted_metrics = kernel.solid_metrics(accepted).unwrap();
    // The rim the fillet eats is L*(r^2 - pi*r^2/4) with L = 100.
    let removed = 100.0 * (49.0_f64.powi(2) - std::f64::consts::PI * 49.0_f64.powi(2) / 4.0);
    assert_rel_eq(
        accepted_metrics.volume_mm3,
        500_000.0 - removed,
        FEATURE_REL_TOL,
        "r=49 filleted plate volume",
    );

    let error = kernel
        .apply_fillet(base, &selector, 60.0, "fillet-r60")
        .expect_err("r = 60 must not fit a 50 mm thick plate");
    assert!(
        error.contains("Fillet"),
        "the error must name the Fillet variant (contract D12), got: {error}"
    );

    eprintln!(
        "T3 fillet_r49_succeeds_and_r60_errors: r49 volume={:.9} r60 error={error}",
        accepted_metrics.volume_mm3
    );
}

#[test]
fn shell_is_inward_and_matches_the_analytic_volume() {
    // Open-top (no top face) inward shell of a 100 x 80 x 50 box, t = 2:
    // 400000 - 96*76*48 = 49792 mm^3, and the outer boundary must not move (contract D4.2).
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "open-top-box").unwrap();
    let before = kernel.solid_metrics(base).unwrap();
    assert_rel_eq(before.volume_mm3, 400_000.0, 1e-12, "base box volume");

    let shelled = kernel
        .apply_shell(base, &top_face_selector(), 2.0, "shell-2mm")
        .expect("a 2 mm inward shell of a 100x80x50 box must succeed");
    assert_ne!(shelled, base, "apply_shell must return a new handle, not the base");

    let after = kernel.solid_metrics(shelled).unwrap();
    assert_rel_eq(
        after.volume_mm3,
        49_792.0,
        SHELL_REL_TOL,
        "open-top inward shell volume",
    );
    assert_bbox_eq(
        after.bbox_min_mm,
        after.bbox_max_mm,
        [0.0, 0.0, 0.0],
        [100.0, 80.0, 50.0],
    );
    assert_bbox_eq(
        after.bbox_min_mm,
        after.bbox_max_mm,
        before.bbox_min_mm,
        before.bbox_max_mm,
    );
    assert!(
        after.surface_area_mm2 > before.surface_area_mm2,
        "an inward shell adds inner walls: area {:.3} must exceed the solid box's {:.3}",
        after.surface_area_mm2,
        before.surface_area_mm2
    );

    // The base handle keeps its original geometry.
    assert_rel_eq(
        kernel.solid_metrics(base).unwrap().volume_mm3,
        400_000.0,
        1e-12,
        "base handle after apply_shell",
    );

    eprintln!(
        "T3 shell_is_inward_and_matches_the_analytic_volume: volume={:.9} bbox=[{:?},{:?}] area={:.6}",
        after.volume_mm3, after.bbox_min_mm, after.bbox_max_mm, after.surface_area_mm2
    );
}

#[test]
fn shell_that_changes_nothing_is_rejected() {
    // `probe.log` §3: shelling an open-top box with a -40 mm offset makes OCCT return `Ok` with the
    // *original* solid — a silent no-op. Contract D4.3: the kernel must turn that into `Err`.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "open-top-box").unwrap();

    let error = kernel
        .apply_shell(base, &top_face_selector(), -40.0, "shell-noop")
        .expect_err("a shell that changes nothing must be an error (contract D4.3), not Ok");
    assert!(
        error.contains("changed nothing"),
        "the no-op error must say the shell changed nothing, got: {error}"
    );

    // The rejected operation must not have replaced or mutated the base handle.
    assert_rel_eq(
        kernel.solid_metrics(base).unwrap().volume_mm3,
        400_000.0,
        1e-12,
        "base handle after the rejected shell",
    );

    eprintln!("T3 shell_that_changes_nothing_is_rejected: error={error}");
}

#[test]
fn empty_selector_is_an_error_not_a_silent_success() {
    // Contract D15.5: all three feature methods must reject a selector that resolves to nothing.
    // Returning `Ok(base)` would be a silent success.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();

    match kernel.apply_fillet(base, &empty_edge_selector(), 6.0, "fillet-empty") {
        Err(message) => assert!(
            message.contains("no edge"),
            "apply_fillet must report the empty selection, got: {message}"
        ),
        Ok((handle, _)) => panic!(
            "apply_fillet returned Ok({handle}) for a selector that matches no edge; contract D15.5 forbids Ok(base)"
        ),
    }

    match kernel.apply_chamfer(base, &empty_edge_selector(), 4.0, "chamfer-empty") {
        Err(message) => assert!(
            message.contains("no edge"),
            "apply_chamfer must report the empty selection, got: {message}"
        ),
        Ok(handle) => panic!(
            "apply_chamfer returned Ok({handle}) for a selector that matches no edge; contract D15.5 forbids Ok(base)"
        ),
    }

    match kernel.apply_shell(base, &empty_face_selector(), 2.0, "shell-empty") {
        Err(message) => assert!(
            message.contains("no face"),
            "apply_shell must report the empty selection, got: {message}"
        ),
        Ok(handle) => panic!(
            "apply_shell returned Ok({handle}) for a selector that matches no face; contract D15.5 forbids Ok(base)"
        ),
    }

    // None of the rejected calls may have touched the base handle.
    assert_rel_eq(
        kernel.solid_metrics(base).unwrap().volume_mm3,
        400_000.0,
        1e-12,
        "base handle after three rejected empty-selection calls",
    );
}

#[test]
fn chamfer_is_really_applied() {
    // 100 x 80 x 50 box, one 80 mm long edge, distance d = 4: a symmetric chamfer removes a right
    // isosceles triangular prism, volume L * d^2/2 = 80 * 8 = 640 mm^3.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let before = kernel.solid_metrics(base).unwrap();

    let chamfered = kernel
        .apply_chamfer(
            base,
            &lengthwise_top_edge_selector([0.0, 40.0, 50.0]),
            4.0,
            "chamfer-4mm",
        )
        .expect("a 4 mm chamfer on an 80 mm edge of a 100x80x50 box must succeed");
    assert_ne!(
        chamfered, base,
        "apply_chamfer must return a new handle; the trait default silently returns Ok(base)"
    );

    let after = kernel.solid_metrics(chamfered).unwrap();
    let removed = 80.0 * 4.0 * 4.0 / 2.0;
    assert_rel_eq(
        after.volume_mm3,
        before.volume_mm3 - removed,
        FEATURE_REL_TOL,
        "chamfered volume (L*d^2/2 = 640 mm^3 removed)",
    );

    // The chamfer face is a d*sqrt(2) x L rectangle replacing two d*L strips, and the two end faces
    // lose the corner triangle d^2/2 each (the chamfer terminates flush at both ends).
    let chamfer_face_area = 4.0 * 2.0_f64.sqrt() * 80.0;
    let end_face_loss = 4.0_f64.powi(2) / 2.0;
    let expected_area = before.surface_area_mm2 - 2.0 * 4.0 * 80.0 - 2.0 * end_face_loss + chamfer_face_area;
    assert_rel_eq(
        after.surface_area_mm2,
        expected_area,
        FEATURE_REL_TOL,
        "chamfered surface area (one planar chamfer face, two trimmed end faces)",
    );

    assert_rel_eq(
        kernel.solid_metrics(base).unwrap().volume_mm3,
        400_000.0,
        1e-12,
        "base handle after apply_chamfer",
    );

    eprintln!(
        "T3 chamfer_is_really_applied: removed={removed:.9} volume={:.9} area={:.9}",
        after.volume_mm3, after.surface_area_mm2
    );
}

#[test]
fn inertia_is_about_world_origin_at_unit_density() {
    // Contract D5: `Solid::inertia()` integrates about the **world origin** at unit density
    // (mass = volume = 400000). For a box [0,a] x [0,b] x [0,c] started at the origin:
    //   Ixx = m(b^2 + c^2)/3, Iyy = m(a^2 + c^2)/3, Izz = m(a^2 + b^2)/3.
    // Testing only the origin box is not enough: a centroidal implementation returns the same
    // numbers there. Moving the box +1000 mm in x must add the parallel-axis term to Iyy.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let mass = 400_000.0_f64;
    let (a, b, c) = (100.0_f64, 80.0_f64, 50.0_f64);

    let inertia = kernel
        .solid_metrics(base)
        .unwrap()
        .inertia_world_origin_unit_density
        .expect("the OCCT backend must provide inertia (contract D5)");
    let expected_diagonal = [
        mass * (b * b + c * c) / 3.0, // Ixx = 1.1866666667e9
        mass * (a * a + c * c) / 3.0, // Iyy = 1.6666666667e9
        mass * (a * a + b * b) / 3.0, // Izz = 2.1866666667e9
    ];
    for (axis, expected) in expected_diagonal.into_iter().enumerate() {
        assert_rel_eq(
            inertia[axis][axis],
            expected,
            INERTIA_REL_TOL,
            &format!("origin inertia diagonal [{axis}][{axis}]"),
        );
    }

    // Move the same box +1000 mm along x. The centroid moves to x = 1050 and the world-origin
    // tensor gains the parallel-axis term; Iyy becomes m*(mean(x^2) + c^2/3) = 4.4166666667e11.
    let moved = kernel.translate_solid(base, [1_000.0, 0.0, 0.0], "move").unwrap();
    let moved_inertia = kernel
        .solid_metrics(moved)
        .unwrap()
        .inertia_world_origin_unit_density
        .expect("the translated OCCT body must still provide inertia (contract D5)");
    let x_squared_mean = (1_100.0_f64.powi(3) - 1_000.0_f64.powi(3)) / (3.0 * 100.0);
    let expected_iyy = mass * (x_squared_mean + c * c / 3.0);
    assert_rel_eq(
        moved_inertia[1][1],
        expected_iyy,
        INERTIA_REL_TOL,
        "translated inertia Iyy (world origin, parallel axis)",
    );
    assert!(
        (moved_inertia[1][1] - inertia[1][1]).abs() > 1e10,
        "the parallel-axis term must be present: origin Iyy {:.6e} vs translated Iyy {:.6e}",
        inertia[1][1],
        moved_inertia[1][1]
    );

    eprintln!(
        "T3 inertia: Ixx={:.12e} Iyy={:.12e} Izz={:.12e} translated_Iyy={:.12e}",
        inertia[0][0], inertia[1][1], inertia[2][2], moved_inertia[1][1]
    );
}
