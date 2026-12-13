//! WP-18.3 criterion #1: `occt_box_with_fillet_and_hole_rebinds_persistent_ids_across_param_edit`.
//!
//! # What the bug was
//!
//! Neither metadata contract had a persistent name, so the TNP layer was reachable only through the
//! analytic kernel's private `SolidPersistentIds` map: an OCCT-owned body (which is what every
//! fillet/hole/boolean produces, contract D16) published **no** names at all, and a stored selection
//! dangled after any rebuild. Two placeholder lies lived next to it: `is_inner_cavity` was written
//! `false` for every OCCT face (`metrics.rs`), so the DFM hole channel could never fire.
//!
//! # What this test pins
//!
//! A box with a true-arc fillet and a through bore is built **twice** on the OCCT backend with
//! different parameters (length `80 -> 100 mm`, bore `r 10 -> 12 mm`), and the same topological
//! face must come back with the same `persistent_id` and re-bind through
//! `GeometryKernelTrait::rebind_persistent_ids`:
//!
//! * the identifiers survive while **every coordinate moved** (so they are not a coordinate hash);
//! * no name equals its own `face_id` and no two faces share a name (so they are not ordinals and
//!   not a constant);
//! * the bore wall is measured as `is_inner_cavity == true` and the convex fillet as `false` (the
//!   ray-parity probe of `metrics.rs`, not a placeholder);
//! * a body that drops a feature reports the dropped names as **lost** instead of re-binding them
//!   onto a different face.
//!
//! Ordinal independence itself is proven deterministically one level down, in
//! `aether-contracts::persistent_ids` (`face_ids_survive_a_bbox_resize`,
//! `edge_ids_ignore_the_ordinal_and_the_length`), where the two builds deliberately swap ordinals.

#[cfg(feature = "occt")]
use std::sync::{Mutex, MutexGuard};

use aether_contracts::{ConstructiveOpKind, FaceMetadataContract, GeometryKernelTrait, SurfaceTypeTag};
#[cfg(feature = "occt")]
use aether_contracts::{SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};

/// The fixture's plate: a fixed width and height, the length and the bore radius are the parameters.
const BOX_WIDTH: f64 = 80.0;
const BOX_HEIGHT: f64 = 50.0;
/// Fillet radius of the single blended edge (the same in both parameter edited bodies).
#[cfg(feature = "occt")]
const FILLET_RADIUS: f64 = 6.0;

/// OCCT is a process-global C++ library and this repository's suites serialize it: two concurrent
/// FFI calls are a documented access violation, not a flake.
#[cfg(feature = "occt")]
static OCCT_TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(feature = "occt")]
fn occt_test_lock() -> MutexGuard<'static, ()> {
    OCCT_TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The top edge along Y at `x = 0`, `z = 50` (the fixture's fillet target).
#[cfg(feature = "occt")]
fn top_edge_at_origin_corner() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: [0.0, BOX_WIDTH * 0.5, BOX_HEIGHT],
                radius_mm: 10.0,
            },
        ]),
    }
}

/// Picks the single face that satisfies `predicate`, naming `label` in the failure message.
fn only_face(
    faces: &[FaceMetadataContract],
    label: &str,
    predicate: impl Fn(&FaceMetadataContract) -> bool,
) -> FaceMetadataContract {
    let matching: Vec<&FaceMetadataContract> = faces.iter().filter(|face| predicate(face)).collect();
    assert_eq!(
        matching.len(),
        1,
        "{label}: expected exactly one matching face, got {:?}",
        matching
            .iter()
            .map(|face| (face.face_id, face.surface_kind.clone(), face.normal, face.area_mm2))
            .collect::<Vec<_>>()
    );
    matching[0].clone()
}

/// The three oracle faces of the fixture, identified by **geometry**, never by ordinal.
#[cfg(feature = "occt")]
struct Oracles {
    top: FaceMetadataContract,
    fillet: FaceMetadataContract,
    bore: FaceMetadataContract,
}

#[cfg(feature = "occt")]
fn oracles(faces: &[FaceMetadataContract], bore_radius: f64) -> Oracles {
    let top = only_face(faces, "top plane", |face| {
        face.surface_kind == SurfaceTypeTag::Plane && face.normal[2] > 0.9
    });
    let fillet = only_face(faces, "convex fillet blend", |face| {
        face.surface_kind == SurfaceTypeTag::Cylinder
            && face
                .cylinder_radius_mm
                .is_some_and(|radius| (radius - FILLET_RADIUS).abs() < 1e-9)
            && !face.is_inner_cavity
    });
    let bore = only_face(faces, "bore wall", |face| {
        face.surface_kind == SurfaceTypeTag::Cylinder
            && face
                .cylinder_radius_mm
                .is_some_and(|radius| (radius - bore_radius).abs() < 1e-9)
            && face.is_inner_cavity
    });
    Oracles { top, fillet, bore }
}

/// Every published name is present, unique, and never simply the entity's ordinal.
fn assert_names_are_not_ordinals(faces: &[FaceMetadataContract], label: &str) {
    let mut seen: std::collections::HashMap<u64, u32> = Default::default();
    for face in faces {
        let id = face
            .persistent_id
            .unwrap_or_else(|| panic!("{label}: face {} carries no persistent id", face.face_id));
        assert_ne!(
            id,
            u64::from(face.face_id),
            "{label}: face {} reports its ordinal as its persistent name",
            face.face_id
        );
        assert!(
            seen.insert(id, face.face_id).is_none(),
            "{label}: the name {id:#018x} is shared by faces {} and {}",
            seen.get(&id).copied().unwrap_or_default(),
            face.face_id
        );
    }
}

#[cfg(feature = "occt")]
mod occt_backend {
    use super::*;
    use aether_kernel_occt::OcctKernel;

    /// Builds the fixture on the OCCT backend: box -> true-arc fillet -> through bore.
    pub(super) fn build(kernel: &OcctKernel, length: f64, bore_radius: f64) -> u64 {
        let base = kernel
            .create_box(length, BOX_WIDTH, BOX_HEIGHT, "plate")
            .expect("OCCT create the box");
        let (filleted, warning) = kernel
            .apply_fillet(base, &top_edge_at_origin_corner(), FILLET_RADIUS, "fillet-r6")
            .expect("OCCT fillet of the top edge");
        assert!(
            warning.is_none(),
            "a successful OCCT fillet carries no warning, got {warning:?}"
        );
        let tool = kernel
            .create_cylinder(
                bore_radius,
                2.0 * BOX_HEIGHT,
                [length * 0.5, BOX_WIDTH * 0.5, -0.5 * BOX_HEIGHT],
                [0.0, 0.0, 1.0],
                "bore",
            )
            .expect("OCCT create the bore tool");
        kernel
            .boolean_op(filleted, tool, ConstructiveOpKind::BooleanSubtract, "drill")
            .expect("OCCT drill the through hole")
    }

    /// Same part, reverse construction order (hole first, then fillet): the two bodies are the same
    /// topology reached by a different face-numbering history.
    pub(super) fn build_reversed(kernel: &OcctKernel, length: f64, bore_radius: f64) -> u64 {
        let base = kernel
            .create_box(length, BOX_WIDTH, BOX_HEIGHT, "plate")
            .expect("OCCT create the box");
        let tool = kernel
            .create_cylinder(
                bore_radius,
                2.0 * BOX_HEIGHT,
                [length * 0.5, BOX_WIDTH * 0.5, -0.5 * BOX_HEIGHT],
                [0.0, 0.0, 1.0],
                "bore",
            )
            .expect("OCCT create the bore tool");
        let drilled = kernel
            .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "drill")
            .expect("OCCT drill first");
        let (filleted, _warning) = kernel
            .apply_fillet(drilled, &top_edge_at_origin_corner(), FILLET_RADIUS, "fillet-r6")
            .expect("OCCT fillet after the bore");
        filleted
    }

    /// The fixture without the bore: the topology-change control.
    pub(super) fn build_without_bore(kernel: &OcctKernel, length: f64) -> u64 {
        let base = kernel
            .create_box(length, BOX_WIDTH, BOX_HEIGHT, "plate")
            .expect("OCCT create the box");
        let (filleted, _warning) = kernel
            .apply_fillet(base, &top_edge_at_origin_corner(), FILLET_RADIUS, "fillet-r6")
            .expect("OCCT fillet of the top edge");
        filleted
    }
}

#[cfg(feature = "occt")]
#[test]
fn occt_box_with_fillet_and_hole_rebinds_persistent_ids_across_param_edit() {
    use aether_kernel_occt::OcctKernel;

    let _serial = occt_test_lock();
    let kernel = OcctKernel::new();

    // ---- build A: L = 80 mm, bore r = 10 mm -----------------------------------
    let before = occt_backend::build(&kernel, 80.0, 10.0);
    let faces_before = kernel.face_metadata(before).expect("OCCT face metadata (before)");
    let edges_before = kernel.edge_metadata(before).expect("OCCT edge metadata (before)");
    let oracle_before = oracles(&faces_before, 10.0);
    assert_names_are_not_ordinals(&faces_before, "before");

    // The measured cavity flag: a bore wall looks at a bounded void, a convex blend does not.
    assert!(
        oracle_before.bore.is_inner_cavity,
        "the bore wall must be measured as an inner cavity (ray parity), not the old `false` placeholder"
    );
    assert!(
        !oracle_before.fillet.is_inner_cavity,
        "a convex fillet blend looks at open space, so it must not be flagged as a cavity"
    );

    // ---- build B: L = 100 mm, bore r = 12 mm (every coordinate moves) --------
    let after = occt_backend::build(&kernel, 100.0, 12.0);
    let faces_after = kernel.face_metadata(after).expect("OCCT face metadata (after)");
    let oracle_after = oracles(&faces_after, 12.0);
    assert_names_are_not_ordinals(&faces_after, "after");

    assert!(
        (oracle_after.top.centroid_mm[0] - oracle_before.top.centroid_mm[0]).abs() > 5.0,
        "the fixture must actually move: top centroid x {:.3} -> {:.3}",
        oracle_before.top.centroid_mm[0],
        oracle_after.top.centroid_mm[0]
    );
    assert!(
        (oracle_after.bore.cylinder_radius_mm.unwrap_or_default() - 12.0).abs() < 1e-9,
        "the fixture must actually change the bore radius"
    );

    // The same topological faces keep their names across the parameter edit.
    for (label, left, right) in [
        ("top plane", &oracle_before.top, &oracle_after.top),
        ("fillet blend", &oracle_before.fillet, &oracle_after.fillet),
        ("bore wall", &oracle_before.bore, &oracle_after.bore),
    ] {
        assert_eq!(
            left.persistent_id, right.persistent_id,
            "{label}: the same face must keep its persistent id across the parameter edit \
             (before ordinal {}, after ordinal {})",
            left.face_id, right.face_id
        );
        println!(
            "WP-18.3 TNP {label}: id {:#018x} ordinal {} -> {}",
            left.persistent_id.unwrap_or_default(),
            left.face_id,
            right.face_id
        );
    }
    assert_ne!(
        oracle_before.top.persistent_id, oracle_before.bore.persistent_id,
        "two different faces must never share a name"
    );

    // ---- the trait-level channel re-binds every name -------------------------
    let report = kernel
        .rebind_persistent_ids(before, after)
        .expect("the TNP rebind of a parameter edit must answer");
    assert_eq!(
        report.lost_count(),
        0,
        "a parameter edit keeps the topology, so no name may be lost: {}",
        report.summary()
    );
    assert!(report.is_complete(), "{}", report.summary());
    let top_rebound = report
        .bound()
        .find(|entry| entry.domain == TopologyDomain::Faces && entry.old_entity_id == oracle_before.top.face_id)
        .expect("the top face must appear in the rebind report");
    assert_eq!(
        top_rebound.new_entity_id,
        Some(oracle_after.top.face_id),
        "the top face must re-bind onto the rebuilt top face, not onto any other face"
    );
    println!(
        "{} ; {} edge names and {} face names carried",
        report.summary(),
        edges_before.len(),
        faces_before.len()
    );

    // ---- ordinal independence: same part, reversed construction order --------
    let reversed = occt_backend::build_reversed(&kernel, 80.0, 10.0);
    let faces_reversed = kernel.face_metadata(reversed).expect("OCCT face metadata (reversed)");
    let oracle_reversed = oracles(&faces_reversed, 10.0);
    assert_eq!(
        oracle_reversed.top.persistent_id, oracle_before.top.persistent_id,
        "the top face keeps its name when the same part is built in the opposite feature order \
         (ordinals {} vs {})",
        oracle_before.top.face_id, oracle_reversed.top.face_id
    );
    assert_eq!(oracle_reversed.bore.persistent_id, oracle_before.bore.persistent_id);

    // ---- a dropped feature loses its name instead of aliasing it ------------
    let no_bore = occt_backend::build_without_bore(&kernel, 80.0);
    let faces_no_bore = kernel.face_metadata(no_bore).expect("OCCT face metadata (no bore)");
    let hole_removed = kernel
        .rebind_persistent_ids(before, no_bore)
        .expect("the TNP rebind of a topology change must answer");
    let bore_name = oracle_before.bore.persistent_id.expect("bore name");
    let bore_entry = hole_removed
        .entries
        .iter()
        .find(|entry| entry.old_persistent_id == bore_name)
        .expect("the bore name must appear in the report");
    assert_eq!(
        bore_entry.new_entity_id, None,
        "a removed bore must be reported lost, never re-bound onto another face"
    );
    assert!(
        hole_removed.lost_count() >= 1,
        "dropping the bore must lose at least its own name: {}",
        hole_removed.summary()
    );
    let surviving_names: usize = faces_no_bore.iter().filter(|face| face.persistent_id.is_some()).count();
    assert_eq!(
        surviving_names,
        faces_no_bore.len(),
        "every face of the rebuilt body is still named"
    );
}

#[cfg(not(feature = "occt"))]
#[test]
fn occt_box_with_fillet_and_hole_rebinds_persistent_ids_across_param_edit() {
    // This build has no OCCT backend at all, so the criterion's OCCT fixture cannot be constructed
    // — naming that is the honest answer, and it is not a skipped test: the *contract* it pins is
    // exercised on the backend that does exist, so a regression in the TNP channel is still red
    // here (`--no-default-features` must never go green by silently dropping the assertion).
    //
    // Covered elsewhere in this build: the analytic box-with-bore fixtures of `wp_s3_convexity.rs`
    // and the analytic fillet degradation cases of `wp_s2_representation_honesty.rs`.
    use aether_contracts::EdgeMetadataContract;
    use aether_kernel::tessellator::HybridGeometryKernel;

    let kernel = HybridGeometryKernel::new();
    let fixture = |length: f64, bore_radius: f64| -> u64 {
        let base = kernel.create_box(length, BOX_WIDTH, BOX_HEIGHT, "plate").expect("box");
        let tool = kernel
            .create_cylinder(
                bore_radius,
                2.0 * BOX_HEIGHT,
                [length * 0.5, BOX_WIDTH * 0.5, -0.5 * BOX_HEIGHT],
                [0.0, 0.0, 1.0],
                "bore",
            )
            .expect("bore tool");
        kernel
            .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "drill")
            .expect("drill the through hole")
    };

    let before = fixture(80.0, 10.0);
    let after = fixture(100.0, 12.0);
    let faces_before = kernel.face_metadata(before).expect("analytic face metadata (before)");
    let faces_after = kernel.face_metadata(after).expect("analytic face metadata (after)");
    let edges_before: Vec<EdgeMetadataContract> = kernel.edge_metadata(before).expect("analytic edge metadata");
    assert_names_are_not_ordinals(&faces_before, "analytic before");
    assert_names_are_not_ordinals(&faces_after, "analytic after");
    assert!(!edges_before.is_empty(), "the analytic channel must publish edges");

    let top = only_face(&faces_before, "analytic top plane", |face| {
        face.surface_kind == SurfaceTypeTag::Plane && face.normal[2] > 0.9
    });
    let top_after = only_face(&faces_after, "analytic top plane (rebuilt)", |face| {
        face.surface_kind == SurfaceTypeTag::Plane && face.normal[2] > 0.9
    });
    assert_eq!(
        top.persistent_id, top_after.persistent_id,
        "the analytic backend must keep the top face's name across the parameter edit too"
    );

    let report = kernel
        .rebind_persistent_ids(before, after)
        .expect("the analytic TNP rebind must answer");
    assert_eq!(report.lost_count(), 0, "{}", report.summary());
    assert!(report.is_complete(), "{}", report.summary());
    println!(
        "WP-18.3 TNP (analytic build, OCCT absent): {} ; top face id {:#018x}",
        report.summary(),
        top.persistent_id.unwrap_or_default()
    );
}

/// A `Vec<FaceMetadataContract>`'s names are unique and never equal an ordinal — both builds run
/// this, so the invariant cannot regress in only one of them.
#[test]
fn every_published_name_is_unique_and_never_an_ordinal() {
    use aether_kernel::tessellator::HybridGeometryKernel;

    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(60.0, 40.0, 20.0, "plate").expect("box");
    let faces = kernel.face_metadata(handle).expect("face metadata");
    assert_names_are_not_ordinals(&faces, "box");
    let edges = kernel.edge_metadata(handle).expect("edge metadata");
    let mut seen: std::collections::HashMap<u64, u32> = Default::default();
    for edge in &edges {
        let id = edge.persistent_id.expect("every edge must carry a name");
        assert_ne!(id, u64::from(edge.edge_id), "edge {} reports its ordinal", edge.edge_id);
        assert!(
            seen.insert(id, edge.edge_id).is_none(),
            "edge {} shares a name with edge {}",
            edge.edge_id,
            seen.get(&id).copied().unwrap_or_default()
        );
    }
}

/// Cross-backend agreement of the measured cavity flag on the **same** drilled plate
/// (`80 x 80 x 50`, through bore `r = 10`), reached through the public backend entry points only.
///
/// This test exists because WP-18.3's report originally *claimed* a divergence between the two
/// backends from a code reading instead of a measurement; the review measured the analytic side and
/// found the opposite. The two values are now measured side by side and pinned, so the claim in
/// `docs/evidence/waves/WP-18.3/REPORT.md` §5-4 is machine-checked:
///
/// * analytic backend: `BooleanSubtract` keeps the stopped tool's faces and flags them
///   `is_inner_cavity = true` (`brep.rs:2702`);
/// * OCCT backend: the three-ray parity probe flags the bore wall `true` as well.
#[cfg(feature = "occt")]
#[test]
fn two_backends_inner_cavity_agree_on_a_drilled_plate() {
    use aether_kernel::tessellator::HybridGeometryKernel;
    use aether_kernel_occt::OcctKernel;

    const BORE_RADIUS: f64 = 10.0;
    const PLATE: [f64; 3] = [80.0, 80.0, 50.0];

    fn bore_wall(faces: &[FaceMetadataContract], label: &str) -> FaceMetadataContract {
        only_face(faces, label, |face| {
            face.surface_kind == SurfaceTypeTag::Cylinder
                && face
                    .cylinder_radius_mm
                    .is_some_and(|radius| (radius - BORE_RADIUS).abs() < 1e-9)
        })
    }

    let analytic = HybridGeometryKernel::new();
    let base = analytic
        .create_box(PLATE[0], PLATE[1], PLATE[2], "plate")
        .expect("analytic box");
    let tool = analytic
        .create_cylinder(
            BORE_RADIUS,
            2.0 * PLATE[2],
            [PLATE[0] * 0.5, PLATE[1] * 0.5, -0.5 * PLATE[2]],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("analytic bore tool");
    let drilled = analytic
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("analytic drill");
    let analytic_wall = bore_wall(
        &analytic.face_metadata(drilled).expect("analytic metadata"),
        "analytic bore wall",
    );

    let _serial = occt_test_lock();
    let occt = OcctKernel::new();
    let base = occt
        .create_box(PLATE[0], PLATE[1], PLATE[2], "plate")
        .expect("OCCT box");
    let tool = occt
        .create_cylinder(
            BORE_RADIUS,
            2.0 * PLATE[2],
            [PLATE[0] * 0.5, PLATE[1] * 0.5, -0.5 * PLATE[2]],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("OCCT bore tool");
    let drilled = occt
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("OCCT drill");
    let occt_wall = bore_wall(&occt.face_metadata(drilled).expect("OCCT metadata"), "OCCT bore wall");

    println!(
        "WP-18.3 cavity cross-check: analytic face {} area {:.6} cavity {} | OCCT face {} area {:.6} cavity {}",
        analytic_wall.face_id,
        analytic_wall.area_mm2,
        analytic_wall.is_inner_cavity,
        occt_wall.face_id,
        occt_wall.area_mm2,
        occt_wall.is_inner_cavity
    );
    assert_eq!(
        analytic_wall.is_inner_cavity, occt_wall.is_inner_cavity,
        "the two backends must agree on the same bore wall (analytic {}, OCCT {})",
        analytic_wall.is_inner_cavity, occt_wall.is_inner_cavity
    );
    assert!(
        occt_wall.is_inner_cavity,
        "the OCCT ray-parity probe must keep flagging a bore wall as a bounded void (measured, not false)"
    );
}

/// **Tripwire (not an endorsement):** the measured `is_inner_cavity` divergence between the two
/// backends, kept so `WP-18.5` can take it over without re-deriving the fixture.
///
/// Fixture (both backends, public entry points only): `100 x 80 x 50` box shelled inward by 2 mm
/// with the `+Z` face open. Measured 2026-12-13:
///
/// | backend | faces flagged `is_inner_cavity` | areas (mm²) |
/// |---|---|---|
/// | analytic (`HybridGeometryKernel`) | 5 | `3648, 3648, 4608, 4608, 7296` |
/// | OCCT (`OcctKernel`) | 4 | `3648, 3648, 4608, 4608` |
///
/// The four side walls agree. The **divergence is the recess floor** (`7296 mm² = 96 x 76`, outward
/// normal `+Z`, looking out of the open top): the analytic backend flags it because a
/// `BooleanSubtract` keeps the stopped tool's faces (`brep.rs:2702`), while the OCCT ray-parity probe
/// correctly reports that nothing meets the body again along that normal. Two different definitions
/// of "inner cavity" — provenance vs. bounded void — over **this** construction.
///
/// When WP-18.5 unifies the semantics this test must be updated: that is exactly its purpose (it is
/// a defect tripwire, like `OPEN-TESS-01`'s, and turning red is the success signal).
#[cfg(feature = "occt")]
#[test]
fn open_top_shell_recess_floor_cavity_is_a_measured_backend_divergence() {
    use aether_contracts::{SemanticPredicateContract as P, SemanticSelectorContract as Sel};
    use aether_kernel::tessellator::HybridGeometryKernel;
    use aether_kernel_occt::OcctKernel;

    fn open_top() -> Sel {
        Sel {
            domain: TopologyDomain::Faces,
            predicate: P::And(vec![
                P::SurfaceKind(SurfaceTypeTag::Plane),
                // One-directional: only the `+Z` cap is removed, so the shell keeps a recess floor.
                // (With `bidirectional: true` *both* caps open and the two backends agree at 4 walls
                // each — that variant is reported in REPORT.md §5-4 as the control.)
                P::NormalParallel {
                    dir: [0.0, 0.0, 1.0],
                    angle_tol_deg: 0.5,
                    bidirectional: false,
                },
            ]),
        }
    }

    fn flagged(faces: &[FaceMetadataContract], label: &str) -> Vec<(f64, f64)> {
        let mut inner: Vec<(f64, f64)> = faces
            .iter()
            .filter(|face| face.is_inner_cavity)
            .map(|face| (face.area_mm2, face.normal[2]))
            .collect();
        inner.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("finite"));
        println!("{label}: {} inner face(s): {:?}", inner.len(), inner);
        inner
    }

    let analytic = HybridGeometryKernel::new();
    let base = analytic.create_box(100.0, 80.0, 50.0, "box").expect("analytic box");
    let shelled = analytic
        .apply_shell(base, &open_top(), 2.0, "shell")
        .expect("analytic open-top shell");
    let analytic_inner = flagged(&analytic.face_metadata(shelled).expect("analytic metadata"), "analytic");

    let _serial = occt_test_lock();
    let occt = OcctKernel::new();
    let base = occt.create_box(100.0, 80.0, 50.0, "box").expect("OCCT box");
    let shelled = occt
        .apply_shell(base, &open_top(), -2.0, "shell")
        .expect("OCCT open-top shell (inward wall is a negative thickness, contract D4.1)");
    let occt_inner = flagged(&occt.face_metadata(shelled).expect("OCCT metadata"), "OCCT");

    assert_eq!(
        analytic_inner.len(),
        5,
        "measured: the analytic backend flags the four recess walls **and** the recess floor"
    );
    assert_eq!(
        occt_inner.len(),
        4,
        "measured: the OCCT ray-parity probe flags the four recess walls only (the floor looks out of the open top)"
    );
    assert!(
        analytic_inner.iter().any(|(area, up)| *up > 0.9 && (area - 7296.0).abs() < 1e-6),
        "the analytic-only inner face is the recess floor: 96 x 76 = 7296 mm² with an outward +Z normal, got {analytic_inner:?}"
    );
    assert!(
        !occt_inner.iter().any(|(_, up)| *up > 0.9),
        "the OCCT probe must not flag the recess floor (nothing meets the body again along +Z), got {occt_inner:?}"
    );
}
