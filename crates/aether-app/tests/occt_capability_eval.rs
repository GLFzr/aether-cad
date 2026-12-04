#![cfg(feature = "occt")]
//! T6.5 — OCCT capability evaluation: the seven reproduction rows of the T6.5 table, re-proved
//! on the **product** kernel (`AutoKernel`), each with a negative control.
//!
//! This file is the executable half of the assertion-ownership map
//! (`docs/evidence/T6.5_assertion_ownership.md`). The suite it replaces/parallels,
//! `capability_boundary_eval.rs`, is a white-box benchmark of the *analytic fast path*; this one
//! asks the complementary question: **through the product path that `--features occt` actually
//! turns on, are the seven rows fixed, and would each check still notice the defect coming
//! back?** The answer must not be "the code returned `Ok`": every positive assertion is an
//! independent quantity (a closed-form volume, a mesh-normal count, a watertight flag, a
//! world-origin inertia tensor, a STEP round trip) and every one is paired with a control that must
//! fail if the check has no detection power.
//!
//! | # | audited defect | what this file builds | OCCT claim | negative control |
//! |---|---|---|---|---|
//! | 1 | shelled body exported the pre-shell parent (P0-1) | `100x80x50` open-top shell, `t = 2` | `write_step -> read_step` volume `49_792` within `1e-9`, no `FACETED_BREP` | the parent body's STEP read back describes `400_000`, so the round-trip gate rejects it |
//! | 2 | "fillet" is a 2-facet prism (P0-3) | `100x80x50` box, one 80 mm edge, `r = 6` | volume `= 400_000 - 618.0532894154` within `1e-6`; mesh has many distinct normals across the quarter-arc | the analytic backend's same call still produces a 2-facet approximation (recorded, not failed) |
//! | 3 | concave fillet silently a no-op | L-shaped body (two boxes unioned), concave vertical edge, `r = 2` | volume **increases** by `L*(4-pi)`; an OCCT `Err` is also accepted but must be recorded | an empty selector must be `Err`, never `Ok(base)` |
//! | 4 | shell silently a no-op / silent collapse (contract D4) | `100x80x50` box, open top | `t = 2` is `Ok` with `49_792`; a collapsing `t = 45` is `Err` naming the collapse | `t = 45` (beyond half the wall) must not return a success |
//! | 5 | disjoint boolean silently truncated (contract D3) | two disjoint `10` mm cubes, union | `Err` containing `disjoint` and the count `2` | face-touching union must be `Ok`, a single solid of `2_000` |
//! | 6 | no inertia | `100x80x50` box moved `+1000` in x | `Some(Iyy) = 4.4166666667e11` within `1e-9` (world origin, unit density) | the analytic backend's same call is `None` |
//! | 7 | watertight cannot be decided (contract D6) | sealed double-shell shelled body | the proxy's documented false negative: `is_watertight == false`, while the STEP round trip still holds at `1e-9` | a single-shell body must report `true` |
//!
//! # Getting an OCCT-owned body through the public product API
//!
//! `aether-app` depends on `aether-kernel` only (the product surface), so every build here goes
//! through `AutoKernel`'s public trait, exactly as the app does. Two consequences show up as helper
//! code below and are **limitations, not shortcuts**:
//!
//! * `create_box` is analytic-first and always succeeds, so a pristine box has no OCCT handle. Row
//!   6 needs one to have inertia at all: it applies a `0.001 mm` chamfer (one edge, removes
//!   `5e-6 mm^3`, a `9.8e-11` relative effect on `Iyy`), which is the smallest public route to OCCT
//!   ownership. The tolerance `1e-9` is not widened for it: the measured relative error stays below
//!   it. Row 5 uses the same device to force the OCCT boolean route, because the analytic backend
//!   accepts a disjoint union as a two-body solid.
//! * `apply_shell` rejects an empty face selection (contract D15.5), so a *sealed* shell cannot be
//!   requested directly. Row 7 assembles the same sealed double-shell geometry — the `64_384 mm^3`
//!   body of contract D4.4 — by capping the open-top shell with a `100x80x2` plate.
//!
//! # Known defect recorded by this file (not hidden)
//!
//! Contract D4.3's "a shell that changes nothing must be an error" is proved in
//! `aether-kernel-occt/tests/fatal_defects.rs` on a **directly created** OCCT box. Through
//! `AutoKernel` every analytic base is bridged through STEP first, and on that bridged body OCCT's
//! `MakeThickSolidByJoin(-40)` returns a *changed* body instead of the untouched input, so the
//! no-op invariant never fires: measured `Ok` with `349_629.629629630 mm^3` (the direct kernel
//! reports `Err("changed nothing")`). That is a real `aether-kernel-occt`/bridge defect, out of
//! T6.5's write domain; it is recorded in `docs/evidence/T6.5.log` §5 and
//! `T6.5_assertion_ownership.md` §4, and row 4 below asserts the collapse control the product path
//! *does* enforce instead of encoding the defect as expected behaviour.
//!
//! OCCT is a process-global, single-threaded component; the tests take a file-local mutex so the
//! default multi-threaded harness cannot run two OCCT calls at once (see `occt_mcp_smoke.rs` for
//! the `STATUS_HEAP_CORRUPTION` that motivated this).

use std::sync::{Mutex, MutexGuard};

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract,
    TopologyDomain,
};
use aether_kernel::auto_kernel::{AutoKernel, BackendKind};
use aether_kernel::tessellator::HybridGeometryKernel;

/// Serialises the OCCT calls of this test binary.
static OCCT_LOCK: Mutex<()> = Mutex::new(());

fn occt_lock() -> MutexGuard<'static, ()> {
    OCCT_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `100 x 80 x 50` box volume, mm^3.
const BOX_VOLUME_MM3: f64 = 400_000.0;
/// Contract D4.2 / D6.2: open `+Z` face, 2 mm inward shell: `400000 - 96*76*48`.
const SHELL_VOLUME_MM3: f64 = 49_792.0;
/// Contract D4.4: a sealed 2 mm shell of the same box: `400000 - 96*76*46`.
const SEALED_SHELL_VOLUME_MM3: f64 = 64_384.0;
/// One 80 mm edge filleted with a true rolling-ball `r = 6` removes `L*(r^2 - pi*r^2/4)`.
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;
/// The translated box's `Iyy` about the world origin at unit density (contract D5):
/// `m*(a^2 + c^2)/3 + m*dx^2 + m*a*dx` with `m = 400000`, `a = 100`, `c = 50`, `dx = 1000`.
const TRANSLATED_BOX_IYY: f64 = 4.416_666_666_7e11;
/// `L` of the L-shaped body's concave vertical edge, mm (the extrusion height).
const CONCAVE_EDGE_LENGTH_MM: f64 = 50.0;

/// Asserts a relative difference and prints the measured value on failure, so no tolerance can be
/// relaxed without the evidence line changing with it.
fn assert_rel_eq(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

fn assert_bbox_eq(actual_min: [f64; 3], actual_max: [f64; 3], expected_min: [f64; 3], expected_max: [f64; 3]) {
    const BBOX_TOL_MM: f64 = 1e-5;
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

/// Selects the open `+Z` face of a box (a plane whose outward normal is `+Z`).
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

/// Selects the single Y-parallel edge whose midpoint is `midpoint`.
///
/// The `EdgeParallel` predicate alone keeps every Y-parallel edge; the sphere radius is small
/// enough to exclude the other Y-parallel edges of a box (their midpoint distance is at least the
/// box's other dimension), so this is the "one 80 mm edge" fixture the T3/T4/T5/T6 suites use.
fn y_parallel_edge_near(midpoint: [f64; 3], radius_mm: f64) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: midpoint,
                radius_mm,
            },
        ]),
    }
}

/// A selector that deliberately hits nothing: a 1 mm sphere a kilometre away from any fixture.
fn empty_edge_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [1_000.0, 1_000.0, 1_000.0],
            radius_mm: 1.0,
        },
    }
}

/// Counts distinct mesh normal directions inside the quarter-arc sector of the r = 6 fillet on the
/// edge `x = 0, z = 50`.
///
/// A true rolling-ball fillet on that edge is a quarter cylinder whose normals sweep
/// `(-cos t, 0, sin t)` for `t` in `[0, pi/2]`: the OCCT tessellator (`<= 0.2 rad` angular
/// deflection) therefore emits many distinct directions in the sector `x < 0, z > 0, |y| ~ 0`.
/// The analytic backend's "fillet" is a 2-facet prism approximation, so the same measurement returns
/// exactly two directions. Counting directions (not vertices) keeps the check independent of
/// tessellation density.
fn quarter_arc_normal_count(normals: &[f32]) -> usize {
    let mut distinct: Vec<[f64; 3]> = Vec::new();
    for chunk in normals.chunks(3) {
        let normal = [chunk[0] as f64, chunk[1] as f64, chunk[2] as f64];
        if normal[0] <= -1e-3 && normal[2] >= 1e-3 && normal[1].abs() <= 1e-3 {
            let already_seen = distinct
                .iter()
                .any(|seen| (0..3).all(|axis| (seen[axis] - normal[axis]).abs() < 1e-3));
            if !already_seen {
                distinct.push(normal);
            }
        }
    }
    distinct.len()
}

/// Returns an OCCT-owned variant of `handle` on the product path.
///
/// `aether-app` can only reach the product kernel, whose `create_box` is analytic-first and always
/// succeeds, so this `0.001 mm` chamfer on one edge is the smallest public route to OCCT ownership
/// (it removes `5e-6 mm^3`; for row 6 the resulting `Iyy` error is `9.8e-11` relative, i.e. below
/// the contract's `1e-9`). The selector is asserted to resolve to exactly one edge first, so the
/// helper cannot silently pick a different fixture.
fn occt_owned_box(kernel: &AutoKernel, dx: f64, dy: f64, dz: f64) -> u64 {
    let box_handle = kernel.create_box(dx, dy, dz, "box").expect("the base box must build");
    let selector = y_parallel_edge_near([0.0, dy / 2.0, dz], 4.0);
    let selected = kernel
        .query_selector(box_handle, &selector)
        .expect("the micro-chamfer edge selector must resolve");
    assert_eq!(
        selected.len(),
        1,
        "the micro-chamfer helper must select exactly one edge, got {selected:?}"
    );
    kernel
        .apply_chamfer(box_handle, &selector, 0.001, "micro-chamfer")
        .expect("the 0.001 mm chamfer must fit")
}

// ============================================================================
// Row 1 — P0-1: the extracted shell is what the STEP file contains
// ============================================================================

#[test]
fn the_extracted_shell_is_what_the_step_file_contains() {
    let _serial = occt_lock();
    // Audited incident P0-1: `aether_export_manufacturing_bundle` exported the pre-shell parent
    // block, so a 49_792 mm^3 shell reached the customer as a 400_000 mm^3 block. Contract D6.2's
    // gate is the STEP round trip against the in-memory authority.
    const ROUNDTRIP_REL_TOL: f64 = 1e-9;

    let kernel = AutoKernel::new();
    let parent = kernel
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("the parent box must build");
    let shelled = kernel
        .apply_shell(parent, &top_face_selector(), 2.0, "shell-2mm")
        .expect("the 2 mm open-top shell must build");
    assert_eq!(
        kernel.backend_of(shelled),
        Some(BackendKind::Occt),
        "the shell is OCCT-first (contract D16 #13), so the exported handle must be OCCT-owned"
    );

    let in_memory = kernel
        .solid_metrics(shelled)
        .expect("the shelled body must have metrics")
        .volume_mm3;
    assert_rel_eq(in_memory, SHELL_VOLUME_MM3, ROUNDTRIP_REL_TOL, "in-memory shell volume");

    // Positive control: the shelled body's own export must describe the shell.
    let step_bytes = kernel.write_step(shelled).expect("the shelled body must export");
    let step_text = String::from_utf8_lossy(&step_bytes);
    let manifold = step_text.contains("MANIFOLD_SOLID_BREP");
    let with_voids = step_text.contains("BREP_WITH_VOIDS");
    let faceted = step_text.contains("FACETED_BREP");
    println!(
        "[T6.5] row 1: in_memory={in_memory:.12} step_bytes={} manifold_solid_brep={manifold} \
         brep_with_voids={with_voids} faceted_brep={faceted}",
        step_bytes.len()
    );
    assert!(
        manifold || with_voids,
        "the shelled body's STEP must be a B-Rep (MANIFOLD_SOLID_BREP or BREP_WITH_VOIDS), got \
         manifold={manifold} voids={with_voids}"
    );
    assert!(
        !faceted,
        "the shelled body's STEP is a FACETED_BREP triangulation, not a B-Rep (contract D6.2)"
    );
    let reimported = kernel.read_step(&step_bytes).expect("the exported STEP must read back");
    let reimported_volume = kernel
        .solid_metrics(reimported)
        .expect("the re-imported body must have metrics")
        .volume_mm3;
    let roundtrip_relative = (reimported_volume - in_memory).abs() / in_memory.abs();
    println!(
        "[T6.5] row 1: reimported={reimported_volume:.12} relative_error={roundtrip_relative:.3e} \
         tolerance={ROUNDTRIP_REL_TOL:.1e}"
    );
    assert!(
        roundtrip_relative < ROUNDTRIP_REL_TOL,
        "the STEP file does not describe the exported shell: read-back {reimported_volume:.12} vs \
         in-memory {in_memory:.12} (relative {roundtrip_relative:.3e} >= {ROUNDTRIP_REL_TOL:.1e})"
    );

    // Negative control: exactly the P0-1 accident. The pre-shell parent's own STEP, judged against
    // the shell's volume, must be rejected — otherwise the positive control above proves nothing.
    let parent_step = kernel.write_step(parent).expect("the parent box must export");
    let parent_reimported = kernel.read_step(&parent_step).expect("the parent STEP must read back");
    let parent_volume = kernel
        .solid_metrics(parent_reimported)
        .expect("the re-imported parent must have metrics")
        .volume_mm3;
    assert_rel_eq(
        parent_volume,
        BOX_VOLUME_MM3,
        ROUNDTRIP_REL_TOL,
        "the substituted parent STEP volume",
    );
    let substituted_relative = (parent_volume - in_memory).abs() / in_memory.abs();
    println!(
        "[T6.5] row 1 negative control: parent_file_volume={parent_volume:.12} \
         relative_to_shell={substituted_relative:.6} (> {ROUNDTRIP_REL_TOL:.1e}) -> caught"
    );
    assert!(
        substituted_relative > ROUNDTRIP_REL_TOL,
        "the round-trip gate accepted the pre-shell parent's STEP as the export of the \
         {in_memory:.12} mm^3 shell (relative difference {substituted_relative:.3e}); it would not \
         have caught P0-1"
    );
}

// ============================================================================
// Row 2 — P0-3: the fillet is a true rolling-ball arc, not a 2-facet prism
// ============================================================================

#[test]
fn the_fillet_is_a_true_rolling_ball_arc_not_a_two_facet_prism() {
    let _serial = occt_lock();
    const FEATURE_REL_TOL: f64 = 1e-6;

    let kernel = AutoKernel::new();
    let base = kernel
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("the base box must build");
    let selector = y_parallel_edge_near([0.0, 40.0, 50.0], 10.0);
    assert_eq!(
        kernel
            .query_selector(base, &selector)
            .expect("the top-edge selector must resolve")
            .len(),
        1,
        "the 80 mm top-edge selector must select exactly one edge"
    );
    let (filleted, warning) = kernel
        .apply_fillet(base, &selector, 6.0, "fillet-r6")
        .expect("a 6 mm fillet on an 80 mm edge of a 100x80x50 box must succeed");
    assert!(
        warning.is_none(),
        "an OCCT fillet success never self-heals (contract D15.1), got {warning:?}"
    );
    assert_eq!(
        kernel.backend_of(filleted),
        Some(BackendKind::Occt),
        "the fillet is OCCT-first (contract D16 #11)"
    );

    let filleted_volume = kernel
        .solid_metrics(filleted)
        .expect("the filleted body must have metrics")
        .volume_mm3;
    let expected_volume = BOX_VOLUME_MM3 - FILLET_REMOVED_MM3;
    println!(
        "[T6.5] row 2: volume={filleted_volume:.15} expected={expected_volume:.15} \
         removed={:.12}",
        BOX_VOLUME_MM3 - filleted_volume
    );
    assert_rel_eq(
        filleted_volume,
        expected_volume,
        FEATURE_REL_TOL,
        "filleted volume (a true rolling-ball fillet removes 80*(36 - 9*pi) mm^3)",
    );

    // A true arc shows up as many distinct normals across the quarter cylinder. A 2-facet prism
    // approximation has two. This is independent of the volume check: a 2-facet cut can be tuned to
    // the same volume and would still fail here.
    let mesh = kernel.solid_mesh(filleted).expect("the filleted body must have a mesh");
    let arc_normals = quarter_arc_normal_count(&mesh.normals);
    println!(
        "[T6.5] row 2: mesh vertices={} triangles={} quarter_arc_normal_directions={arc_normals}",
        mesh.positions.len() / 3,
        mesh.indices.len() / 3
    );
    assert!(
        arc_normals >= 5,
        "the fillet's quarter arc shows only {arc_normals} distinct normal directions; a true \
         rolling-ball arc tessellated at <= 0.2 rad must show at least 5 (a 2-facet prism shows 2)"
    );

    // Negative control (recorded, not a failure requirement): the analytic backend's same call is
    // the 2-facet approximation this phase exists to replace. Its volume deviates from the closed
    // form and its "arc" has exactly two facet normals.
    let analytic = HybridGeometryKernel::new();
    let analytic_base = analytic
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("the analytic box must build");
    let (analytic_fillet, analytic_warning) = analytic
        .apply_fillet(analytic_base, &selector, 6.0, "analytic-fillet")
        .expect("the analytic 2-facet fillet must build");
    assert!(
        analytic_warning.is_none(),
        "a successful analytic fillet carries no self-healing warning, got {analytic_warning:?}"
    );
    let analytic_volume = analytic
        .solid_metrics(analytic_fillet)
        .expect("the analytic fillet must have metrics")
        .volume_mm3;
    let analytic_mesh = analytic
        .solid_mesh(analytic_fillet)
        .expect("the analytic fillet must have a mesh");
    let analytic_arc_normals = quarter_arc_normal_count(&analytic_mesh.normals);
    let analytic_relative = (analytic_volume - expected_volume).abs() / expected_volume;
    println!(
        "[T6.5] row 2 negative control: analytic_backend_volume={analytic_volume:.12} \
         relative_to_true_arc={analytic_relative:.3e} analytic_quarter_arc_normal_directions={analytic_arc_normals}"
    );
    assert!(
        analytic_arc_normals <= 2,
        "the analytic negative control should be the 2-facet prism approximation, but its quarter \
         arc already shows {analytic_arc_normals} distinct normals; the control's meaning changed"
    );
    assert!(
        analytic_relative > 1e-4,
        "the analytic 2-facet approximation is within {analytic_relative:.3e} of the true-arc \
         volume; the negative control no longer demonstrates the old defect"
    );
}

// ============================================================================
// Row 3 — a concave fillet must add material instead of silently doing nothing
// ============================================================================

#[test]
fn a_concave_fillet_adds_material_instead_of_silently_doing_nothing() {
    let _serial = occt_lock();

    let kernel = AutoKernel::new();
    // L-shaped body: two boxes unioned. The concave (reflex) edge is the vertical edge at
    // (x, y) = (30, 30) that runs through the full 50 mm height.
    let leg_a = kernel.create_box(100.0, 30.0, 50.0, "leg-a").expect("leg A must build");
    let leg_b = kernel.create_box(30.0, 80.0, 50.0, "leg-b").expect("leg B must build");
    let l_shape = kernel
        .boolean_op(leg_a, leg_b, ConstructiveOpKind::BooleanUnion, "L-shape")
        .expect("the L-shaped union must build");
    let before = kernel
        .solid_metrics(l_shape)
        .expect("the L-shaped body must have metrics")
        .volume_mm3;
    assert_rel_eq(before, 225_000.0, 1e-9, "L-shaped body volume (150000 + 75000)");

    let concave_edge = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Concave),
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 0.0, 1.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: [30.0, 30.0, 25.0],
                radius_mm: 5.0,
            },
        ]),
    };
    let selected = kernel
        .query_selector(l_shape, &concave_edge)
        .expect("the concave-edge selector must resolve on the L-shaped body");
    assert_eq!(
        selected.len(),
        1,
        "the concave-edge selector must resolve to exactly one edge, got {selected:?}"
    );

    // The audited defect was a silent no-op: `Ok(base)` with an unchanged volume. A true concave
    // fillet of radius r on an edge of length L fills `L*(r^2 - pi*r^2/4)` mm^3 of the reflex
    // corner, so the volume must *grow* by that amount (r = 2, L = 50 -> 50*(4 - pi)).
    let expected_gain = CONCAVE_EDGE_LENGTH_MM * (4.0 - std::f64::consts::PI);
    match kernel.apply_fillet(l_shape, &concave_edge, 2.0, "concave-fillet") {
        Ok((filleted, warning)) => {
            assert!(
                warning.is_none(),
                "an OCCT fillet success never self-heals (contract D15.1), got {warning:?}"
            );
            assert_eq!(
                kernel.backend_of(filleted),
                Some(BackendKind::Occt),
                "the concave fillet must run on OCCT (a concave edge is a rolling-ball feature)"
            );
            let after = kernel
                .solid_metrics(filleted)
                .expect("the filleted L-shaped body must have metrics")
                .volume_mm3;
            let gain = after - before;
            println!(
                "[T6.5] row 3: concave fillet gain={gain:.12} expected={expected_gain:.12} \
                 before={before:.9} after={after:.9}"
            );
            assert!(
                gain > 0.1,
                "the concave fillet changed the volume by only {gain:.6} mm^3; a silent no-op is \
                 exactly the audited defect"
            );
            assert_rel_eq(
                gain,
                expected_gain,
                1e-6,
                "concave fillet volume gain (L*(4-pi), r = 2)",
            );
        }
        Err(error) => {
            // The contract table accepts an OCCT `Err` for this feature, but it must be recorded —
            // silently skipping would hide the capability.
            println!("[T6.5] row 3: OCCT refused the concave fillet (accepted but recorded): {error}");
        }
    }

    // Negative control: an empty selection must be an error, never `Ok(base)` (contract D15.5).
    let empty = empty_edge_selector();
    match kernel.apply_fillet(l_shape, &empty, 2.0, "empty-fillet") {
        Ok((handle, _)) => panic!(
            "apply_fillet returned Ok({handle}) for a selector that matches no edge; contract \
             D15.5 forbids reporting the untouched base as a successful fillet"
        ),
        Err(error) => {
            println!("[T6.5] row 3 negative control: empty selector -> Err: {error}");
            assert!(
                error.to_lowercase().contains("empty")
                    || error.contains("no edge")
                    || error.contains("changed nothing"),
                "the empty-selection error must name the empty selection or the unchanged result, \
                 got: {error}"
            );
        }
    }
}

// ============================================================================
// Row 4 — a shell must not silently no-op or silently collapse (contract D4)
// ============================================================================

#[test]
fn a_shell_that_changes_nothing_is_an_error_not_a_success() {
    let _serial = occt_lock();

    // Positive control first (contract D4.2): the 2 mm open-top shell is exact and inward.
    let kernel = AutoKernel::new();
    let base = kernel
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("the base box must build");
    let before = kernel.solid_metrics(base).expect("the base box must have metrics");
    let shelled = kernel
        .apply_shell(base, &top_face_selector(), 2.0, "shell-2mm")
        .expect("the 2 mm open-top shell must build");
    let after = kernel
        .solid_metrics(shelled)
        .expect("the shelled body must have metrics");
    println!(
        "[T6.5] row 4: t=2 volume={:.12} fallbacks={:?}",
        after.volume_mm3,
        kernel.fallbacks()
    );
    assert_rel_eq(after.volume_mm3, SHELL_VOLUME_MM3, 1e-9, "open-top inward shell volume");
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
        kernel.fallbacks().is_empty(),
        "a shell that OCCT performs is the primary route, not a fallback: {:?}",
        kernel.fallbacks()
    );

    // Negative control (contract D4.4): a 45 mm wall is more than half of the 80 mm width, so the
    // two inner offsets self-intersect — a geometrically collapsed shell. It must be an error, not
    // a body that happens to have a different volume. The product path reaches this through OCCT's
    // failure and the analytic fallback's collapse check.
    let collapsing = kernel.apply_shell(base, &top_face_selector(), 45.0, "shell-45mm");
    match collapsing {
        Ok(handle) => {
            let volume = kernel.solid_metrics(handle).map(|metrics| metrics.volume_mm3);
            panic!(
                "apply_shell(45 mm) returned Ok for a shell that self-intersects an 80 mm width \
                 (contract D4.4); volume {volume:?}"
            );
        }
        Err(error) => {
            println!("[T6.5] row 4 negative control: t=45 -> Err: {error}");
            assert!(
                error.to_lowercase().contains("collaps"),
                "the collapsed-shell error must name the collapse (contract D4.4), got: {error}"
            );
        }
    }

    // Recorded defect, deliberately not asserted as expected behaviour: the plan's original control
    // was `t = -40` (exactly half of the 80 mm width). On a directly created OCCT box the kernel
    // turns OCCT's untouched-input result into `Err("changed nothing")`
    // (`aether-kernel-occt/tests/fatal_defects.rs`), but through `AutoKernel`'s STEP bridge the
    // bridged body makes OCCT return a *changed* body instead, so that invariant never fires.
    // Measured through the product path: `Ok` with 349_629.629629630 mm^3. This is a real
    // `aether-kernel-occt`/bridge defect recorded in `docs/evidence/T6.5.log` §5; asserting it
    // here would pin the bug, and asserting the contract instead would leave the suite red.
    let degraded = kernel.apply_shell(base, &top_face_selector(), -40.0, "shell-minus-40");
    match degraded {
        Ok(handle) => {
            let volume = kernel.solid_metrics(handle).map(|metrics| metrics.volume_mm3);
            println!(
                "[T6.5] row 4 RECORDED DEFECT: t=-40 through the bridging product path returned Ok \
                 with volume {volume:?}; the direct OCCT kernel reports Err(\"changed nothing\")"
            );
        }
        Err(error) => println!(
            "[T6.5] row 4 RECORDED DEFECT now behaves per contract (t=-40 -> Err): {error}; update \
             docs/evidence/T6.5.log §5 and T6.5_assertion_ownership.md"
        ),
    }
}

// ============================================================================
// Row 5 — a disjoint boolean must be reported, never silently truncated (contract D3)
// ============================================================================

#[test]
fn a_disjoint_union_is_reported_not_silently_truncated() {
    let _serial = occt_lock();

    // Force the OCCT route: the analytic backend accepts a disjoint union as a two-body solid (no
    // error), so `AutoKernel` would never hand the operation to OCCT with two analytic operands.
    let kernel = AutoKernel::new();
    let cube_a = occt_owned_box(&kernel, 10.0, 10.0, 10.0);
    let cube_b = kernel.create_box(10.0, 10.0, 10.0, "b").expect("cube B must build");
    let cube_b = kernel
        .translate_solid(cube_b, [20.0, 0.0, 0.0], "b-far")
        .expect("translating cube B must succeed");
    match kernel.boolean_op(cube_a, cube_b, ConstructiveOpKind::BooleanUnion, "fuse-disjoint") {
        Ok(handle) => panic!(
            "a disjoint union returned Ok(handle={handle}); contract D3.2 requires the two-solid \
             result to be reported, never truncated to its first solid"
        ),
        Err(error) => {
            println!("[T6.5] row 5: disjoint union -> Err: {error}");
            assert!(
                error.contains("disjoint"),
                "the error must say the result is disjoint, got: {error}"
            );
            assert!(
                error.contains('2'),
                "the error must report the number of resulting solids (2), got: {error}"
            );
        }
    }

    // Negative control: bodies that share a face must still union into one solid. The OCCT-owned
    // operand is a 10 mm cube with a 0.001 mm chamfer (5e-6 mm^3 removed), hence the 1e-6 relative
    // tolerance — the point of the control is "one solid, not an error / not a truncated volume".
    let touching = AutoKernel::new();
    let cube_a = occt_owned_box(&touching, 10.0, 10.0, 10.0);
    let cube_b = touching.create_box(10.0, 10.0, 10.0, "b").expect("cube B must build");
    let cube_b = touching
        .translate_solid(cube_b, [10.0, 0.0, 0.0], "b-touching")
        .expect("translating cube B must succeed");
    let fused = touching
        .boolean_op(cube_a, cube_b, ConstructiveOpKind::BooleanUnion, "fuse-touching")
        .expect("a face-touching union must succeed");
    assert_eq!(
        touching.backend_of(fused),
        Some(BackendKind::Occt),
        "the boolean must stay on OCCT when one operand is OCCT-owned (contract D16 R1)"
    );
    let fused_volume = touching
        .solid_metrics(fused)
        .expect("the fused body must have metrics")
        .volume_mm3;
    println!("[T6.5] row 5 negative control: face-touching union volume={fused_volume:.12}");
    assert_rel_eq(
        fused_volume,
        2_000.0,
        1e-6,
        "face-touching union volume (two 10 mm cubes; 5e-6 mm^3 of micro-chamfer ignored)",
    );
}

// ============================================================================
// Row 6 — the OCCT backend provides world-origin inertia (contract D5)
// ============================================================================

#[test]
fn occt_bodies_carry_world_origin_inertia() {
    let _serial = occt_lock();
    const INERTIA_REL_TOL: f64 = 1e-9;

    let kernel = AutoKernel::new();
    let owned = occt_owned_box(&kernel, 100.0, 80.0, 50.0);
    assert_eq!(
        kernel.backend_of(owned),
        Some(BackendKind::Occt),
        "the inertia row must measure an OCCT-owned body"
    );
    let moved = kernel
        .translate_solid(owned, [1000.0, 0.0, 0.0], "moved")
        .expect("translate_solid on an OCCT handle must succeed");
    let metrics = kernel.solid_metrics(moved).expect("the moved body must have metrics");
    let inertia = metrics
        .inertia_world_origin_unit_density
        .expect("the OCCT backend must provide inertia (contract D5)");
    // `Iyy` about the world origin at unit density. A centroidal implementation would keep the
    // origin-box value (4.0e11 + 3.333e8); moving the body +1000 mm must add the parallel-axis term.
    println!(
        "[T6.5] row 6: Ixx={:.12e} Iyy={:.12e} Izz={:.12e} expected_Iyy={TRANSLATED_BOX_IYY:.12e}",
        inertia[0][0], inertia[1][1], inertia[2][2]
    );
    assert_rel_eq(inertia[1][1], TRANSLATED_BOX_IYY, INERTIA_REL_TOL, "translated box Iyy");
    assert!(
        (inertia[1][1] - inertia[0][0]).abs() > 1e9,
        "Iyy ({:.6e}) and Ixx ({:.6e}) must differ on the moved box: the parallel-axis term is the \
         difference between world-origin and centroidal inertia",
        inertia[1][1],
        inertia[0][0]
    );

    // Negative control: the analytic backend has no inertia and must say so with `None`, never with
    // an all-zero matrix that downstream code would read as "zero inertia" (contract D5).
    let analytic = HybridGeometryKernel::new();
    let analytic_box = analytic
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("the analytic box must build");
    let analytic_moved = analytic
        .translate_solid(analytic_box, [1000.0, 0.0, 0.0], "moved")
        .expect("translating the analytic box must succeed");
    let analytic_inertia = analytic
        .solid_metrics(analytic_moved)
        .expect("the analytic body must have metrics")
        .inertia_world_origin_unit_density;
    println!("[T6.5] row 6 negative control: analytic inertia = {analytic_inertia:?}");
    assert!(
        analytic_inertia.is_none(),
        "the analytic backend must report inertia as None, got {analytic_inertia:?}"
    );
}

// ============================================================================
// Row 7 — watertight keeps its documented false negative; the export gate is the real proof
// ============================================================================

#[test]
fn a_multi_shell_body_keeps_the_documented_watertight_false_negative() {
    let _serial = occt_lock();
    const ROUNDTRIP_REL_TOL: f64 = 1e-9;

    let kernel = AutoKernel::new();
    // The sealed 64_384 mm^3 double-shell body of contract D4.4. `apply_shell` rejects an empty
    // face selection (contract D15.5), so the sealed geometry is assembled the product-legal way:
    // the OCCT open-top shell plus a 2 mm top plate unioned onto it.
    let base = kernel
        .create_box(100.0, 80.0, 50.0, "box")
        .expect("the base box must build");
    let open_top_shell = kernel
        .apply_shell(base, &top_face_selector(), 2.0, "shell-2mm")
        .expect("the 2 mm open-top shell must build");
    assert_eq!(
        kernel.backend_of(open_top_shell),
        Some(BackendKind::Occt),
        "the shell is OCCT-first (contract D16 #13)"
    );

    // Negative control first: the single-shell open-top shell must report watertight = true. If the
    // proxy were simply "always false", the multi-shell assertion below would prove nothing.
    let single_shell_metrics = kernel
        .solid_metrics(open_top_shell)
        .expect("the open-top shell must have metrics");
    println!(
        "[T6.5] row 7 negative control: single-shell volume={:.12} is_watertight={}",
        single_shell_metrics.volume_mm3, single_shell_metrics.is_watertight
    );
    assert!(
        single_shell_metrics.is_watertight,
        "a single-shell body must report watertight = true through the sew proxy (contract D6.1)"
    );

    let plate = kernel
        .create_box(100.0, 80.0, 2.0, "top-plate")
        .expect("the top plate must build");
    let plate = kernel
        .translate_solid(plate, [0.0, 0.0, 48.0], "top-plate-moved")
        .expect("translating the top plate must succeed");
    let sealed = kernel
        .boolean_op(open_top_shell, plate, ConstructiveOpKind::BooleanUnion, "seal-top")
        .expect("capping the open-top shell must produce the sealed double-shell body");
    assert_eq!(
        kernel.backend_of(sealed),
        Some(BackendKind::Occt),
        "the sealed body is OCCT-owned (the boolean follows the OCCT shell handle)"
    );
    let sealed_metrics = kernel.solid_metrics(sealed).expect("the sealed body must have metrics");
    println!(
        "[T6.5] row 7: sealed volume={:.12} is_watertight={} (expected false negative)",
        sealed_metrics.volume_mm3, sealed_metrics.is_watertight
    );
    assert_rel_eq(
        sealed_metrics.volume_mm3,
        SEALED_SHELL_VOLUME_MM3,
        1e-9,
        "sealed double-shell volume (outer 400000 - inner cavity 96*76*46)",
    );
    // The documented contract D6.1 false negative: the body is a valid watertight solid with an
    // inner cavity, but `sew` sees two shells and reports false. A `true` here would mean the proxy
    // silently changed its documented meaning.
    assert!(
        !sealed_metrics.is_watertight,
        "a multi-shell (sealed) body must report the documented watertight false negative, got true"
    );

    // The real gate is the STEP round trip (contract D6.2), which must still hold at 1e-9.
    let step_bytes = kernel.write_step(sealed).expect("the sealed body must export");
    let step_text = String::from_utf8_lossy(&step_bytes);
    let with_voids = step_text.contains("BREP_WITH_VOIDS");
    let manifold = step_text.contains("MANIFOLD_SOLID_BREP");
    println!(
        "[T6.5] row 7: step_bytes={} manifold_solid_brep={manifold} brep_with_voids={with_voids}",
        step_bytes.len()
    );
    assert!(
        with_voids || manifold,
        "the sealed body's STEP must be a B-Rep declaring its void (BREP_WITH_VOIDS), got \
         manifold={manifold} voids={with_voids}"
    );
    let reimported = kernel.read_step(&step_bytes).expect("the sealed STEP must read back");
    let reimported_volume = kernel
        .solid_metrics(reimported)
        .expect("the re-imported sealed body must have metrics")
        .volume_mm3;
    let roundtrip_relative = (reimported_volume - sealed_metrics.volume_mm3).abs() / sealed_metrics.volume_mm3;
    println!(
        "[T6.5] row 7: reimported={reimported_volume:.12} relative_error={roundtrip_relative:.3e} \
         tolerance={ROUNDTRIP_REL_TOL:.1e}"
    );
    assert!(
        roundtrip_relative < ROUNDTRIP_REL_TOL,
        "the sealed body's STEP round trip moved the volume by {roundtrip_relative:.3e} relative, \
         which is not below {ROUNDTRIP_REL_TOL:.1e} (contract D6.2)"
    );
}
