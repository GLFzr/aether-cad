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
#![cfg(feature = "occt")]

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract,
    SourceSpanContract, TopologyDomain,
};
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

/// Selects all twelve convex edges of a box: the DSL's default `fillet` target (`edges(convex)`).
///
/// This is the selector T5.5-review P2/P3 measured with, and the one the product path
/// (`evaluator.rs`'s `fillet` arm) uses when no explicit target is given.
fn all_convex_edges_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    }
}

/// A source span for snapshot calls that do not care about the caller's source position.
fn test_span() -> SourceSpanContract {
    SourceSpanContract {
        start_byte: 0,
        end_byte: 0,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    }
}

#[test]
fn fillet_that_occt_accepts_but_produces_invalid_geometry_is_rejected() {
    // T5.5-review P3 (fixed by T3b). A 100 x 80 x 6 plate is 48,000 mm^3; its twelve convex edges
    // are filleted together. r = 2 fits, but a larger rolling ball does not, and OCCT still answers
    // **Ok** with invalid geometry. Measured on this branch **before** the result invariants existed
    // (`docs/evidence/T3b.log` §3, raw `--nocapture` output):
    //
    //   r=3.5: Ok volume=62272.606821  bbox=[-16.928785567,-17.190459397,-19.015299994]
    //                                     .. [116.928785553, 96.413055439, 24.540148862]  watertight=false
    //   r=4.0: Ok volume=77758.787505  bbox=[-19.347183504,-19.646239318,-21.731771425]
    //                                     .. [119.347183494, 98.757777669, 27.188741654]  watertight=false
    //   r=5.0: Ok volume=76544.989551  bbox=[-24.183979422,-24.557799210,-27.164714338]
    //                                     .. [124.183979556, 103.447222072, 32.485927069]  watertight=false
    //
    // Handover §2.2 item 7 and the spirit of contract D4.3: an `Ok` from OCCT is still suspect, so
    // `apply_fillet` must re-check the measured result and refuse it instead of forwarding it.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 6.0, "plate").unwrap();
    let selector = all_convex_edges_selector();
    let selected = kernel
        .query_selector(base, &selector)
        .expect("the convex-edge selector must resolve on a 100x80x6 plate");
    assert_eq!(
        selected.len(),
        12,
        "a box has 12 convex edges (T4's two-sided probe), got {selected:?}"
    );

    for radius in [3.5_f64, 4.0, 5.0] {
        match kernel.apply_fillet(base, &selector, radius, "invalid-fillet") {
            Err(message) => {
                assert!(
                    message.contains("invalid fillet result"),
                    "r = {radius} self-intersects on the 6 mm plate; the refusal must name the \
                     invalid fillet result, got: {message}"
                );
                println!("[T3b] r={radius} rejected: {message}");
            }
            Ok((handle, _)) => {
                // The defect was exactly this: an `Ok` with a volume LARGER than the plate. Never
                // let it through; fail loudly with the measured body instead of accepting it.
                let metrics = kernel.solid_metrics(handle).unwrap();
                panic!(
                    "OCCT returned Ok for r = {radius} on a 48,000 mm^3 plate: handle {handle} has \
                     volume {} mm^3, bbox {:?}..{:?}, is_watertight={}; handover §2.2 item 7 forbids \
                     forwarding an unverified Ok",
                    metrics.volume_mm3, metrics.bbox_min_mm, metrics.bbox_max_mm, metrics.is_watertight
                );
            }
        }
    }

    // None of the three rejected fillets may have mutated or replaced the base handle.
    assert_rel_eq(
        kernel.solid_metrics(base).unwrap().volume_mm3,
        48_000.0,
        1e-12,
        "base plate volume after three rejected fillets",
    );
}

#[test]
fn fillet_that_fits_the_material_is_still_accepted() {
    // Positive control for the invariant above: r = 2 fits a 6 mm plate (2 + 2 < 6), so the very
    // same selector must still be accepted, only remove material, stay inside the plate and keep
    // one closed shell. Without this control a blanket `Err` for every fillet would also be green.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 6.0, "plate").unwrap();
    let selector = all_convex_edges_selector();

    let (filleted, warning) = kernel
        .apply_fillet(base, &selector, 2.0, "fillet-r2")
        .expect("r = 2 fits a 6 mm plate, so the result invariants must accept it");
    assert!(
        warning.is_none(),
        "the OCCT backend never self-heals, so a success carries no warning (contract D15.1), got {warning:?}"
    );

    let metrics = kernel.solid_metrics(filleted).unwrap();
    assert!(
        metrics.volume_mm3 > 0.0 && metrics.volume_mm3 < 48_000.0,
        "a legal r = 2 fillet only removes material from the 48,000 mm^3 plate, got {:.9} mm^3",
        metrics.volume_mm3
    );
    for (axis, size) in [100.0_f64, 80.0, 6.0].into_iter().enumerate() {
        assert!(
            metrics.bbox_min_mm[axis] >= -BBOX_TOL_MM && metrics.bbox_max_mm[axis] <= size + BBOX_TOL_MM,
            "a legal fillet stays inside the plate on axis {axis}, got bbox {:?}..{:?}",
            metrics.bbox_min_mm,
            metrics.bbox_max_mm
        );
    }

    // The `AutoKernel` path the P2 defect took down: a snapshot must still be exportable.
    let snapshot = kernel
        .export_snapshot(filleted, 1, "fillet-r2", ConstructiveOpKind::Fillet, test_span())
        .expect("the legal fillet result must still export a snapshot");
    assert!(
        snapshot.is_watertight,
        "a legal r = 2 fillet on a plate is still one closed shell (measured watertight=true)"
    );
    println!(
        "[T3b] r=2 accepted: volume={:.9} mm^3 bbox={:?}..{:?} watertight={}",
        metrics.volume_mm3, metrics.bbox_min_mm, metrics.bbox_max_mm, snapshot.is_watertight
    );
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
    // T4.5 (T3 review item 2): the selector must resolve to exactly one edge before the fillet
    // consumes it. Without this the asserted 618.0532894154 mm^3 could be the removal of some
    // other set of edges and still be "green".
    let selected = kernel
        .query_selector(base, &selector)
        .expect("the edge selector must resolve on a 100x80x50 box");
    assert_eq!(
        selected.len(),
        1,
        "the 80 mm top-edge selector must select exactly one edge (contract D7.3), got {selected:?}"
    );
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

/// Selects **all four** edges of the top face of a 100 x 80 x 50 box.
///
/// Every edge of a box is convex (`EdgeConvexity(Convex)`, T4's two-sided probe), and
/// `WithinSphere` runs on the edge midpoint. With its centre on the top-face centroid
/// (50, 40, 50) and r = 52 mm, the midpoints inside the sphere are exactly the top ring:
///
/// | edge          | midpoint        | distance |
/// |---------------|-----------------|----------|
/// | top, along X  | (50, 0, 50)     | 40 mm    |
/// | top, along X  | (50, 80, 50)    | 40 mm    |
/// | top, along Y  | (0, 40, 50)     | 50 mm    |
/// | top, along Y  | (100, 40, 50)   | 50 mm    |
/// | bottom, along X | (50, 0, 0)    | 64.03 mm |
/// | bottom, along Y | (0, 40, 0)    | 70.71 mm |
/// | vertical      | (0, 0, 25)      | 68.74 mm |
///
/// so the 4 top edges are in and the other 8 are out. The test asserts the count with
/// `query_selector` instead of trusting this table.
fn top_face_ring_edge_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::WithinSphere {
                center: [50.0, 40.0, 50.0],
                radius_mm: 52.0,
            },
        ]),
    }
}

/// Selects exactly the one 80 mm top edge `(0, 0, 50) - (0, 80, 50)` of a 100 x 80 x 50 box:
/// of the four Y-parallel edges only the one whose midpoint is `(0, 40, 50)` is inside the 10 mm
/// sphere (the others sit 50 mm or more away).
fn single_80_mm_top_edge_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: [0.0, 40.0, 50.0],
                radius_mm: 10.0,
            },
        ]),
    }
}

#[test]
fn the_same_base_with_two_selectors_picks_different_edges() {
    // Closing defect S8: `apply_fillet` must consume the selector the caller passed, not a
    // hard-wired edge. Two selectors over the **same base** must therefore remove different
    // amounts of material: the four top edges together versus one of them.
    //
    // This is the OCCT kernel (`OcctKernel`), which has no `fallbacks()`; fallback bookkeeping
    // belongs to `AutoKernel` (T5).
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let before = kernel.solid_metrics(base).unwrap();
    assert_rel_eq(before.volume_mm3, 400_000.0, 1e-12, "base box volume");

    // Contract D7.3: `query_selector` is the public view of what a selector resolves to, and the
    // feature must consume that same set. Assert the counts before trusting either volume.
    let ring_ids = kernel
        .query_selector(base, &top_face_ring_edge_selector())
        .expect("selector A must resolve on a 100x80x50 box");
    let single_ids = kernel
        .query_selector(base, &single_80_mm_top_edge_selector())
        .expect("selector B must resolve on a 100x80x50 box");
    assert_eq!(
        ring_ids.len(),
        4,
        "selector A must select the four top-face edges (dense edge ids), got {ring_ids:?}"
    );
    assert_eq!(
        single_ids.len(),
        1,
        "selector B must select exactly the one 80 mm top edge, got {single_ids:?}"
    );

    // A: r = 2 on all four top edges.
    let (ring_fillet, ring_warning) = kernel
        .apply_fillet(base, &top_face_ring_edge_selector(), 2.0, "fillet-top-ring")
        .expect("a 2 mm fillet on the four top edges of a 100x80x50 box must succeed");
    assert!(
        ring_warning.is_none(),
        "the OCCT backend never self-heals: success carries no warning (contract D15.1)"
    );
    let after_ring = kernel.solid_metrics(ring_fillet).unwrap();
    let volume_a = before.volume_mm3 - after_ring.volume_mm3;

    // B: r = 2 on the single 80 mm edge. One edge removes exactly L * (r^2 - pi*r^2/4).
    let (single_fillet, _) = kernel
        .apply_fillet(base, &single_80_mm_top_edge_selector(), 2.0, "fillet-one-edge")
        .expect("a 2 mm fillet on one 80 mm edge of a 100x80x50 box must succeed");
    let after_single = kernel.solid_metrics(single_fillet).unwrap();
    let volume_b = before.volume_mm3 - after_single.volume_mm3;

    let analytic_b = 80.0 * (2.0_f64.powi(2) - std::f64::consts::PI * 2.0_f64.powi(2) / 4.0);
    assert_rel_eq(
        volume_b,
        analytic_b,
        FEATURE_REL_TOL,
        "V_B: one 80 mm edge with r=2 removes 80*(4 - pi) mm^3",
    );
    assert!(
        volume_a > 2.0 * volume_b,
        "the same base with a 4-edge selector removed V_A={volume_a:.9} mm^3 but with a 1-edge \
         selector only V_B={volume_b:.9} mm^3; a ratio <= 2 means apply_fillet ignored the selector \
         and filleted the same edge twice (defect S8)"
    );

    eprintln!(
        "T4.5 two selectors: A={} edges {ring_ids:?} -> V_A={volume_a:.9} mm^3; \
         B={} edge {single_ids:?} -> V_B={volume_b:.9} mm^3 (analytic {analytic_b:.9}); ratio={:.3}",
        ring_ids.len(),
        single_ids.len(),
        volume_a / volume_b
    );
}

/// A **concave** fillet must keep working: it fills the inside of a reflex corner and therefore
/// *adds* material, so the "a fillet may only remove material" invariant must not be applied to it.
///
/// The T3b review found that a blanket volume bound silently turned a correct concave fillet into
/// `Err`; `selection_is_all_convex` now gates that bound on the selection being provably convex.
/// This test is the regression guard for that capability (the DSL really can ask for it:
/// `target = edges(concave)`, see `crates/aether-lang/src/evaluator.rs`).
#[test]
fn concave_fillet_adds_material_and_is_not_rejected() {
    use std::f64::consts::PI;

    let k = OcctKernel::new();
    // L-shaped body: 100x20x20 unioned with 20x100x20. Volume = 40000 + 40000 - 8000 = 72000 mm^3,
    // and the single reflex edge at the inner corner is 20 mm long.
    let a = k.create_box(100.0, 20.0, 20.0, "a").unwrap();
    let b = k.create_box(20.0, 100.0, 20.0, "b").unwrap();
    let l_shape = k
        .boolean_op(a, b, ConstructiveOpKind::BooleanUnion, "L")
        .expect("L-shape union");
    let before = k.solid_metrics(l_shape).unwrap().volume_mm3;
    assert!((before - 72_000.0).abs() / 72_000.0 < 1e-9, "L volume {before}");

    let concave = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Concave),
    };
    // Exactly one reflex edge exists on this body (asserted by the selector tests).
    let (filleted, warning) = k
        .apply_fillet(l_shape, &concave, 2.0, "concave_r2")
        .expect("a concave fillet must be accepted, not rejected by the convex-only volume bound");
    assert!(warning.is_none(), "OCCT never self-heals, so there must be no warning");

    let after = k.solid_metrics(filleted).unwrap().volume_mm3;
    let gain = after - before;
    // Rolling-ball fillet in a reflex corner with radius r adds r^2*(4 - pi)/4 per mm of edge:
    // r = 2, L = 20  ->  (4 - pi) * 20 = 17.168146928204... mm^3.
    let expected = (4.0 - PI) * 20.0;
    assert!(
        (gain - expected).abs() / expected < 1e-6,
        "concave fillet gain {gain} != analytic {expected} (before {before}, after {after})"
    );
}

/// The inward-shell feasibility precondition must be **per axis**, because an open face removes the
/// wall on one side only.
///
/// Regression guard for the follow-up review (2026-12-05): a first attempt used a single
/// `2|t| < smallest extent` bound, which wrongly rejected legitimate open-top shells. For a
/// `100 x 80 x 50` open-top box the cavity is `(100-2t) x (80-2t) x (50-t)`, so `t = 30/35/39` are
/// all physically real and only `t >= 40` collapses (the closed 80 mm axis runs out of material).
/// Every expected volume below is that closed form, not "whatever OCCT returned".
#[test]
fn open_top_shell_feasibility_is_per_axis() {
    for (t, cavity, expected) in [
        (2.0, 96.0 * 76.0 * 48.0, 49_792.0),
        (30.0, 40.0 * 20.0 * 20.0, 384_000.0),
        (35.0, 30.0 * 10.0 * 15.0, 395_500.0),
        (39.0, 22.0 * 2.0 * 11.0, 399_516.0),
    ] {
        let k = OcctKernel::new();
        let base = k.create_box(100.0, 80.0, 50.0, "base").unwrap();
        let selector = SemanticSelectorContract {
            domain: TopologyDomain::Faces,
            predicate: SemanticPredicateContract::SurfaceKind(aether_contracts::SurfaceTypeTag::Any),
        };
        // Select only the top face by pairing the kind filter with a sphere around its centroid.
        let top = SemanticSelectorContract {
            domain: TopologyDomain::Faces,
            predicate: SemanticPredicateContract::And(vec![
                selector.predicate,
                SemanticPredicateContract::WithinSphere {
                    center: [50.0, 40.0, 50.0],
                    radius_mm: 5.0,
                },
            ]),
        };
        let shelled = k
            .apply_shell(base, &top, t, "shell")
            .unwrap_or_else(|error| panic!("open-top shell t={t} must be accepted: {error}"));
        let volume = k.solid_metrics(shelled).unwrap().volume_mm3;
        assert!(
            (volume - expected).abs() / expected < 1e-6,
            "t={t}: volume {volume} != 400000 - {cavity} = {expected}"
        );
    }

    // `t = 40` zeroes the closed 80 mm axis: it must be rejected. On a **directly created** OCCT box
    // OCCT answers with the untouched input body, so the documented diagnosis here is
    // "changed nothing" (contract D4.4). The *bridged* route — where OCCT instead returns a moved
    // but nonsensical body — is caught by the "impossible thickness" precondition, and is asserted
    // through `AutoKernel` in `crates/aether-app/tests/occt_capability_eval.rs` (row 4), because only
    // the bridge produces that body.
    let k = OcctKernel::new();
    let base = k.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let top = SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::SurfaceKind(aether_contracts::SurfaceTypeTag::Any),
            SemanticPredicateContract::WithinSphere {
                center: [50.0, 40.0, 50.0],
                radius_mm: 5.0,
            },
        ]),
    };
    let error = k
        .apply_shell(base, &top, 40.0, "shell-impossible")
        .expect_err("a 40 mm shell on an 80 mm closed axis cannot leave a cavity");
    assert!(
        error.contains("changed nothing") || error.contains("impossible thickness"),
        "the rejection must explain the collapse, got: {error}"
    );
}
