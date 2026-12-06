//! WP-D3 (M03 / audit P0-2) acceptance tests: narrow-phase interference and
//! solid-to-solid minimum distance.
//!
//! These tests exercise `AssemblyGraph::interference_report()` — the structured
//! `{interference_volume_mm3, min_distance_mm, pairs:[{a, b, triangles, ...}]}` exit —
//! and the fixed `clashes` criterion of `solve_mates`. Every detection assertion is
//! paired with a "triangle pairs > 0" assertion, i.e. the result must come from the
//! BVH + triangle-pair narrow phase and not from bounding-box overlap. The
//! `aabb_overlapping_but_clear_bodies_are_not_interference` case is the negative
//! control: its bounding boxes overlap completely while the bodies keep a 2 mm
//! clearance, so a bounding-box detector would be a false positive there.

use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance};
use nalgebra::Isometry3;

type Tri = [[f64; 3]; 3];

/// Closed triangle mesh of an axis-aligned box, outward wound.
fn box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<Tri> {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let v = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    vec![
        [v[0], v[2], v[1]],
        [v[0], v[3], v[2]],
        [v[4], v[5], v[6]],
        [v[4], v[6], v[7]],
        [v[0], v[1], v[5]],
        [v[0], v[5], v[4]],
        [v[1], v[2], v[6]],
        [v[1], v[6], v[5]],
        [v[2], v[3], v[7]],
        [v[2], v[7], v[6]],
        [v[3], v[0], v[4]],
        [v[3], v[4], v[7]],
    ]
}

/// A world-space part: triangles are already in world coordinates (identity pose).
fn part(name: &str, triangles: Vec<Tri>, bbox_min: [f64; 3], bbox_max: [f64; 3]) -> AssemblyPartInstance {
    AssemblyPartInstance {
        id: 0,
        name: name.into(),
        part_number: format!("PN-{name}"),
        is_grounded: true,
        pose: Isometry3::identity(),
        local_bbox_min: bbox_min,
        local_bbox_max: bbox_max,
        local_triangles: triangles,
    }
}

fn box_part(name: &str, min: [f64; 3], max: [f64; 3]) -> AssemblyPartInstance {
    part(name, box_tris(min, max), min, max)
}

/// Two 100 x 100 x 10 plates stacked with a given vertical gap/overlap.
/// `overlap > 0` interpenetrates, `overlap < 0` leaves a gap.
fn stacked_plates(gap_or_overlap_mm: f64) -> AssemblyGraph {
    let mut asm = AssemblyGraph::default();
    asm.add_part(box_part("PlateA", [0.0, 0.0, 0.0], [100.0, 100.0, 10.0]));
    let b_z0 = 10.0 - gap_or_overlap_mm;
    asm.add_part(box_part("PlateB", [0.0, 0.0, b_z0], [100.0, 100.0, b_z0 + 10.0]));
    asm
}

fn sorted_names(pair: &aether_assembly::interference::InterferencePair) -> [&str; 2] {
    if pair.a <= pair.b {
        [pair.a.as_str(), pair.b.as_str()]
    } else {
        [pair.b.as_str(), pair.a.as_str()]
    }
}

// ---------------------------------------------------------------------------
// Required acceptance criteria
// ---------------------------------------------------------------------------

#[test]
fn plate_overlap_1mm_detected() {
    // Audit P0-2 case 1 ("沿 x 重叠 1 mm（平板叠合）"): two 100 x 100 x 10 plates with
    // an identical footprint and 1 mm of interpenetration. Every pair of faces is
    // either parallel or meets only on a shared boundary line, so the old
    // edge-piercing test never fired and master reported 0 clashes.
    let mut asm = stacked_plates(1.0);

    let report = asm.interference_report();
    assert_eq!(
        report.pairs.len(),
        1,
        "1 mm parallel-face interpenetration must be detected: {report:?}"
    );
    let pair = &report.pairs[0];
    assert_eq!(sorted_names(pair), ["PlateA", "PlateB"]);
    assert!(
        pair.triangles > 0,
        "detection must come from intersecting triangle pairs (narrow phase), got {}",
        pair.triangles
    );
    assert_eq!(pair.representation, "triangle_mesh");
    assert!(
        (pair.penetration_depth_mm - 1.0).abs() < 1e-6,
        "penetration depth must be 1 mm, got {}",
        pair.penetration_depth_mm
    );
    assert!(
        (pair.interference_volume_mm3 - 10_000.0).abs() <= 1.0,
        "interference volume of a 1 mm overlap of 100 x 100 plates must be 10,000 mm^3, got {} \
         (method {})",
        pair.interference_volume_mm3,
        pair.volume_method
    );
    assert_eq!(report.min_distance_mm, Some(0.0), "interfering bodies have zero gap");

    // The historical `clashes` criterion of `mates.rs` is fixed by the same narrow
    // phase: master returned an empty clash list for exactly this geometry.
    let solved = asm.solve_mates(0, 1e-3);
    assert_eq!(
        solved.clashes.len(),
        1,
        "the fixed mates.rs clash criterion must report the 1 mm plate overlap: {:?}",
        solved.clashes
    );
    assert!(
        (solved.clashes[0].2 - 1.0).abs() < 1e-6,
        "clash depth must be the 1 mm penetration, got {}",
        solved.clashes[0].2
    );
}

#[test]
fn plate_overlap_50mm_detected() {
    // Audit P0-2 case 3 ("三轴各重叠 50 mm（大面积互穿）"): two 100 mm cubes offset by
    // +50 mm on all three axes. Master reported 0 clashes here as well.
    let mut asm = AssemblyGraph::default();
    asm.add_part(box_part("CubeA", [0.0, 0.0, 0.0], [100.0, 100.0, 100.0]));
    asm.add_part(box_part("CubeB", [50.0, 50.0, 50.0], [150.0, 150.0, 150.0]));

    let report = asm.interference_report();
    assert_eq!(
        report.pairs.len(),
        1,
        "50 mm 3-axis interpenetration must be detected: {report:?}"
    );
    let pair = &report.pairs[0];
    assert_eq!(sorted_names(pair), ["CubeA", "CubeB"]);
    assert!(
        pair.triangles > 0,
        "detection must come from intersecting triangle pairs, got {}",
        pair.triangles
    );
    assert!(
        (pair.penetration_depth_mm - 50.0).abs() < 1e-6,
        "penetration depth must be 50 mm, got {}",
        pair.penetration_depth_mm
    );
    assert!(
        (pair.interference_volume_mm3 - 125_000.0).abs() <= 1.0,
        "interference volume of the 50^3 mm overlap must be 125,000 mm^3, got {} (method {})",
        pair.interference_volume_mm3,
        pair.volume_method
    );
    assert_eq!(report.min_distance_mm, Some(0.0));

    let solved = asm.solve_mates(0, 1e-3);
    assert_eq!(
        solved.clashes.len(),
        1,
        "the fixed mates.rs clash criterion must report the 50 mm interpenetration: {:?}",
        solved.clashes
    );
    assert!((solved.clashes[0].2 - 50.0).abs() < 1e-6);
}

#[test]
fn entity_distance_is_min_gap() {
    // Two 100 x 100 x 10 plates with a 2 mm clearance. The entity distance must be
    // the face-level minimum gap (2 mm), not a centre distance and not a bounding-box
    // distance.
    let asm = stacked_plates(-2.0);
    let report = asm.interference_report();
    assert!(
        report.pairs.is_empty(),
        "a 2 mm clearance is not interference: {report:?}"
    );
    assert_eq!(report.interference_volume_mm3, 0.0);
    let gap = report
        .min_distance_mm
        .expect("two bodies must produce a minimum-distance measurement");
    assert!(
        (gap - 2.0).abs() < 1e-6,
        "entity minimum distance must be the 2 mm face gap, got {gap}"
    );
    assert_eq!(
        report.min_distance_pair,
        Some(["PlateA".to_string(), "PlateB".to_string()])
    );
    assert_eq!(report.distance_accuracy, "exact_triangle_mesh");
}

#[test]
fn gap_0p5mm_not_detected() {
    // Register M03 note: "平板互穿 1/50 mm 必须检出、0.5 mm 间隙必须不检出". This is the
    // delivered negative case: a 0.5 mm clearance must stay silent, and it must be
    // distinguishable from an interpenetration (on master the old detector returned
    // 0 clashes for *both*, so its silence was not evidence of clearance).
    let mut asm = stacked_plates(-0.5);
    let report = asm.interference_report();
    assert!(
        report.pairs.is_empty(),
        "a 0.5 mm clearance must not be reported as interference: {report:?}"
    );
    assert_eq!(report.triangle_pairs, 0);
    assert_eq!(report.interference_volume_mm3, 0.0);
    let gap = report.min_distance_mm.expect("two bodies");
    assert!(
        (gap - 0.5).abs() < 1e-6,
        "the reported gap must be the 0.5 mm clearance itself — a near-zero gap would mean the          clearance was collapsed to contact, got {gap}"
    );
    let solved = asm.solve_mates(0, 1e-3);
    assert!(
        solved.clashes.is_empty(),
        "0.5 mm clearance must not clash: {:?}",
        solved.clashes
    );

    // Positive control from the same audit table: the 10 mm corner overlap IS detected,
    // so "silent for 0.5 mm" is a discrimination result, not a dead detector.
    let mut control = AssemblyGraph::default();
    control.add_part(box_part("CubeA", [0.0; 3], [100.0; 3]));
    control.add_part(box_part("CubeB", [90.0; 3], [190.0; 3]));
    let control_report = control.interference_report();
    assert_eq!(
        control_report.pairs.len(),
        1,
        "control: the 10 mm 3-axis corner overlap must be detected: {control_report:?}"
    );
    assert!((control_report.pairs[0].penetration_depth_mm - 10.0).abs() < 1e-6);
    assert!(
        (control_report.pairs[0].interference_volume_mm3 - 1000.0).abs() < 1.0,
        "control: the 10^3 mm overlap volume must be 1,000 mm^3, got {}",
        control_report.pairs[0].interference_volume_mm3
    );
}

#[test]
fn contained_but_touching_is_reported_through_the_surface_branch() {
    // Documented semantics (review R4.3): containment is detected only when the inner
    // mesh does NOT touch the outer surface. A body that is wholly inside *and* shares a
    // face with the container has triangle contacts, so it is reported through the
    // surface-interpenetration branch: containment = false, depth = sampled penetration
    // depth, volume = the sampled AABB-intersection volume (which equals the inner body's
    // volume here because the AABB intersection is the inner body itself).
    // Outer = 100^3, Inner = [20,80]^2 x [0,50] with its bottom face on the shell floor.
    let mut asm = AssemblyGraph::default();
    asm.add_part(box_part("Outer", [0.0; 3], [100.0; 3]));
    asm.add_part(box_part("Inner", [20.0, 20.0, 0.0], [80.0, 80.0, 50.0]));
    let report = asm.interference_report();
    assert_eq!(
        report.pairs.len(),
        1,
        "the touching containment must be reported: {report:?}"
    );
    let pair = &report.pairs[0];
    assert!(
        pair.triangles > 0,
        "a touching containment has triangle contacts (surface branch), got {}",
        pair.triangles
    );
    assert!(
        !pair.containment,
        "containment = true is reserved for a body that does not touch the container surface"
    );
    assert!(
        (pair.interference_volume_mm3 - 180_000.0).abs() < 1.0,
        "the inner body volume 60 x 60 x 50 = 180,000 mm^3 must be reported, got {}",
        pair.interference_volume_mm3
    );
    assert!((pair.penetration_depth_mm - 20.0).abs() < 1e-6);
    // The historical clash list keeps reporting the bbox penetration depth for this pair.
    let solved = asm.solve_mates(0, 1e-3);
    assert_eq!(solved.clashes.len(), 1);
    assert!((solved.clashes[0].2 - 50.0).abs() < 1e-6);
}

#[test]
fn contained_body_is_reported_with_exact_volume() {
    // Review blocker B1: a body wholly inside another one has no surface intersection,
    // so the triangle narrow phase alone sees nothing. The structured report must still
    // report it (material overlap), with containment = true, the exact inner mesh volume
    // and the containment margin as the depth. Outer = 100^3, Inner = [25,75]^3.
    let mut asm = AssemblyGraph::default();
    asm.add_part(box_part("Outer", [0.0; 3], [100.0; 3]));
    asm.add_part(box_part("Inner", [25.0; 3], [75.0; 3]));
    let report = asm.interference_report();
    assert_eq!(
        report.pairs.len(),
        1,
        "a wholly contained body must be reported: {report:?}"
    );
    let pair = &report.pairs[0];
    assert_eq!(sorted_names(pair), ["Inner", "Outer"]);
    assert!(pair.containment, "the pair must be flagged as containment");
    assert_eq!(
        pair.triangles, 0,
        "containment has no surface intersection by definition"
    );
    assert_eq!(pair.representation, "triangle_mesh");
    assert!(
        (pair.penetration_depth_mm - 25.0).abs() < 1e-6,
        "containment margin (outer 100^3, inner 50^3 centered) must be 25 mm, got {}",
        pair.penetration_depth_mm
    );
    assert!(
        (pair.interference_volume_mm3 - 125_000.0).abs() < 1.0,
        "contained volume must be the exact inner mesh volume 50^3 = 125,000 mm^3, got {} ({})",
        pair.interference_volume_mm3,
        pair.volume_method
    );
    assert_eq!(pair.volume_method, "exact_inner_mesh_volume");
    assert_eq!(
        report.min_distance_mm,
        Some(0.0),
        "a contained pair has zero clearance (material overlaps)"
    );

    // The historical clash list reports the same containment pair with the same margin.
    let solved = asm.solve_mates(0, 1e-3);
    assert_eq!(solved.clashes.len(), 1);
    assert!((solved.clashes[0].2 - 25.0).abs() < 1e-6);
}

// ---------------------------------------------------------------------------
// Anti-bounding-box controls
// ---------------------------------------------------------------------------

/// A rectangular frame (four box strips) with a 40 x 40 mm window, plus an inner
/// plate that sits in the window with a 2 mm clearance on every side.
fn frame_with_window_clearance() -> AssemblyGraph {
    let mut asm = AssemblyGraph::default();
    let mut frame: Vec<Tri> = Vec::new();
    frame.extend(box_tris([0.0, 0.0, 0.0], [100.0, 20.0, 10.0]));
    frame.extend(box_tris([0.0, 80.0, 0.0], [100.0, 100.0, 10.0]));
    frame.extend(box_tris([0.0, 20.0, 0.0], [20.0, 80.0, 10.0]));
    frame.extend(box_tris([80.0, 20.0, 0.0], [100.0, 80.0, 10.0]));
    asm.add_part(part("Frame", frame, [0.0, 0.0, 0.0], [100.0, 100.0, 10.0]));
    // Window is x,y in [20,80]; the inner plate keeps 2 mm to the window walls.
    asm.add_part(box_part("InnerPlate", [22.0, 22.0, 0.0], [78.0, 78.0, 10.0]));
    asm
}

#[test]
fn aabb_overlapping_but_clear_bodies_are_not_interference() {
    // Bounding boxes overlap completely (the inner plate's AABB is inside the frame's),
    // yet the bodies are 2 mm apart. A bounding-box detector would report interference
    // here; the narrow phase must stay silent.
    let mut asm = frame_with_window_clearance();
    let report = asm.interference_report();
    assert!(
        report.pairs.is_empty(),
        "bodies with 2 mm clearance inside overlapping AABBs must not be interference: {report:?}"
    );
    assert_eq!(report.triangle_pairs, 0);
    assert_eq!(report.interference_volume_mm3, 0.0);

    let solved = asm.solve_mates(0, 1e-3);
    assert!(
        solved.clashes.is_empty(),
        "the fixed mates.rs criterion must not report a bounding-box-only clash: {:?}",
        solved.clashes
    );
}

#[test]
fn min_distance_is_triangle_level_not_bbox_distance() {
    // Same frame + window geometry: the bounding-box distance is 0 (fully nested AABBs)
    // while the true minimum gap is the 2 mm window clearance. A bbox or centre
    // distance implementation cannot produce this number.
    let asm = frame_with_window_clearance();
    let report = asm.interference_report();
    let gap = report.min_distance_mm.expect("two bodies");
    assert!(
        (gap - 2.0).abs() < 1e-6,
        "minimum distance must be the 2 mm window clearance (bbox distance would be 0), got {gap}"
    );
}

#[test]
fn parallel_plate_contact_is_not_interference() {
    // Exactly touching plates (gap = 0) are contact, not interference: no material
    // overlap, so no interfering pair and a zero minimum distance.
    let asm = stacked_plates(0.0);
    let report = asm.interference_report();
    assert!(
        report.pairs.is_empty(),
        "touching plates are contact, not interference: {report:?}"
    );
    assert_eq!(
        report.min_distance_mm,
        Some(0.0),
        "touching bodies have a zero minimum distance"
    );
}

#[test]
fn interference_report_is_structured() {
    // The structured exit demanded by M03: the JSON shape must carry
    // interference_volume_mm3, min_distance_mm and pairs[{a, b, triangles}].
    let asm = stacked_plates(1.0);
    let report = asm.interference_report();
    let value = serde_json::to_value(&report).expect("report must serialize");
    assert!(value.get("interference_volume_mm3").is_some());
    assert!(value.get("min_distance_mm").is_some());
    let pairs = value.get("pairs").and_then(|v| v.as_array()).expect("pairs array");
    assert_eq!(pairs.len(), 1);
    let pair = &pairs[0];
    for field in [
        "a",
        "b",
        "triangles",
        "containment",
        "aabb_overlap_mm",
        "penetration_depth_mm",
        "interference_volume_mm3",
        "volume_method",
        "representation",
    ] {
        assert!(pair.get(field).is_some(), "pair JSON must carry `{field}`: {pair}");
    }
    assert!(value["interference_volume_mm3"].as_f64().unwrap() > 9_000.0);
    assert_eq!(value["min_distance_mm"].as_f64(), Some(0.0));
}

#[test]
fn aabb_only_fallback_is_labelled_not_silently_trusted() {
    // A body without a triangle mesh can only be judged by its bounding box. That
    // fallback must be labelled `bbox_only` (and the report marked degraded) instead
    // of being presented as narrow phase.
    let mut asm = AssemblyGraph::default();
    asm.add_part(part("NoMeshA", Vec::new(), [0.0, 0.0, 0.0], [100.0, 100.0, 100.0]));
    asm.add_part(part("NoMeshB", Vec::new(), [50.0, 50.0, 50.0], [150.0, 150.0, 150.0]));
    let report = asm.interference_report();
    assert_eq!(report.pairs.len(), 1);
    assert_eq!(report.pairs[0].representation, "bbox_only");
    assert_eq!(report.pairs[0].triangles, 0);
    assert_eq!(report.distance_accuracy, "partial_bbox_fallback");
}
