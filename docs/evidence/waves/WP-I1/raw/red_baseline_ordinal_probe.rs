//! Baseline probe for WP-I1 proven-red: uses **only APIs that exist on the pre-WP-I1 baseline**
//! (`HybridGeometryKernel` + `BRepSolid`), so it compiles and runs on `master` and demonstrates the
//! M08 defect: the ordinal `face_id -> entity` mapping is tied to the current build and moves when a
//! parameter changes.
//!
//! This file is *not* part of the shipped test suite; it is copied into
//! `crates/aether-kernel/tests/` only to capture the baseline red log
//! (`docs/evidence/waves/WP-I1/raw/red_baseline_ordinal_ids.log`). The permanent, self-asserting
//! form of the same control lives in `wp_i1_persistent_id.rs`
//! (`ordinal_ids_are_not_parameter_stable_where_tnp_is_needed`).
//!
//! Command on the baseline tree:
//!   `cargo test -j 1 -p aether-kernel --test wp_i1_legacy_ordinal_probe -- --nocapture`

use std::collections::{BTreeMap, HashMap};

use aether_contracts::{ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait};
use aether_kernel::brep::{AnalyticalSurface, BRepFace, BRepSolid};
use aether_kernel::tessellator::HybridGeometryKernel;

const LENGTH: f64 = 100.0;
const WIDTH: f64 = 80.0;

fn centre_side(component: f64, min: f64, max: f64) -> i8 {
    let half = (max - min) * 0.5;
    if half <= 0.0 {
        return 0;
    }
    let t = (component - (min + max) * 0.5) / half;
    if t > 0.2 {
        1
    } else if t < -0.2 {
        -1
    } else {
        0
    }
}

fn sign(value: f64) -> i8 {
    if value > 0.5 {
        1
    } else if value < -0.5 {
        -1
    } else {
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct FaceOracle {
    kind: u8,
    direction: [i8; 3],
    inner_cavity: bool,
    centre_side: [i8; 3],
}

fn face_oracle(face: &BRepFace, solid: &BRepSolid) -> FaceOracle {
    let kind = match face.surface {
        AnalyticalSurface::Plane { .. } => 0,
        AnalyticalSurface::Cylinder { .. } => 1,
        AnalyticalSurface::Cone { .. } => 2,
        AnalyticalSurface::Sphere { .. } => 3,
        AnalyticalSurface::Torus { .. } => 4,
        AnalyticalSurface::NurbsPatch => 5,
    };
    let direction = match &face.surface {
        AnalyticalSurface::Plane { normal, .. } => [sign(normal[0]), sign(normal[1]), sign(normal[2])],
        AnalyticalSurface::Cylinder { axis, .. }
        | AnalyticalSurface::Cone { axis, .. }
        | AnalyticalSurface::Torus { axis, .. } => {
            let mut class = [sign(axis[0]), sign(axis[1]), sign(axis[2])];
            for component in class.iter_mut() {
                if *component != 0 {
                    if *component < 0 {
                        for value in class.iter_mut() {
                            *value = -*value;
                        }
                    }
                    break;
                }
            }
            class
        }
        AnalyticalSurface::Sphere { .. } | AnalyticalSurface::NurbsPatch => [0, 0, 0],
    };
    FaceOracle {
        kind,
        direction,
        inner_cavity: face.is_inner_cavity,
        centre_side: [
            centre_side(face.centroid[0], solid.bbox_min[0], solid.bbox_max[0]),
            centre_side(face.centroid[1], solid.bbox_min[1], solid.bbox_max[1]),
            centre_side(face.centroid[2], solid.bbox_min[2], solid.bbox_max[2]),
        ],
    }
}

fn build(kernel: &HybridGeometryKernel, height: f64) -> BRepSolid {
    let base = kernel.create_box(LENGTH, WIDTH, height, "plate").expect("plate");
    let pocket = kernel
        .create_box(40.0, 40.0, height * 0.4, "pocket")
        .expect("pocket tool");
    let translated = kernel
        .translate_solid(pocket, [0.0, 0.0, height * 0.6], "pocket_moved")
        .expect("translate the pocket tool");
    let cut = kernel
        .boolean_op(base, translated, ConstructiveOpKind::BooleanSubtract, "pocket_cut")
        .expect("cut the corner pocket");
    kernel.get_solid(cut).expect("solid").solid.clone()
}

#[test]
fn legacy_ordinal_face_ids_move_when_a_parameter_changes() {
    let kernel = HybridGeometryKernel::new();
    let short = build(&kernel, 50.0);
    let tall = build(&kernel, 70.0);

    let short_by_ordinal: BTreeMap<u32, FaceOracle> = short
        .faces
        .iter()
        .map(|face| (face.face_id, face_oracle(face, &short)))
        .collect();
    let tall_by_ordinal: BTreeMap<u32, FaceOracle> = tall
        .faces
        .iter()
        .map(|face| (face.face_id, face_oracle(face, &tall)))
        .collect();
    println!(
        "short: {} faces, ordinals {:?}",
        short.faces.len(),
        short_by_ordinal.keys().collect::<Vec<_>>()
    );
    println!(
        "tall:  {} faces, ordinals {:?}",
        tall.faces.len(),
        tall_by_ordinal.keys().collect::<Vec<_>>()
    );
    let shared: Vec<u32> = short_by_ordinal
        .keys()
        .filter(|id| tall_by_ordinal.contains_key(id))
        .copied()
        .collect();
    let mut moved = 0usize;
    for id in &shared {
        let before = &short_by_ordinal[id];
        let after = &tall_by_ordinal[id];
        if before != after {
            moved += 1;
            println!("  Face.{id}: {before:?} -> {after:?}");
        }
    }
    println!(
        "LEGACY ORDINAL IDS: {moved} of {} shared face_id values point at a different semantic face \
         after the height parameter changed (M08: the id is bound to the build, not to the entity)",
        shared.len()
    );
    assert!(
        moved > 0,
        "the baseline probe needs a fixture whose ordinal ids are not stable"
    );
    let _ = EdgeConvexityTag::Convex;
}
