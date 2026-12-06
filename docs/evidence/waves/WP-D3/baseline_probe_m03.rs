//! WP-D3 (M03) baseline probe — this file ONLY uses APIs that already exist on
//! master `084826a`; it is run against the unfixed product code to quantify the
//! P0-2 defect ("parallel-face interpenetration of 1 mm and 50 mm is reported as
//! 0 clashes"). It is NOT part of the delivered test suite: the acceptance tests
//! live in `wp_d3_interference.rs` and use the new narrow-phase API.
//!
//! Run with: cargo test -j 1 -p aether-assembly --test zz_wp_d3_baseline_probe -- --nocapture

use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance};
use nalgebra::Isometry3;

fn box_tris(min: [f64; 3], max: [f64; 3]) -> Vec<[[f64; 3]; 3]> {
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

fn cube_part(name: &str, min: [f64; 3], max: [f64; 3], translation: [f64; 3]) -> AssemblyPartInstance {
    AssemblyPartInstance {
        id: 0,
        name: name.into(),
        part_number: format!("PN-{name}"),
        is_grounded: true,
        pose: Isometry3::translation(translation[0], translation[1], translation[2]),
        local_bbox_min: min,
        local_bbox_max: max,
        local_triangles: box_tris(min, max),
    }
}

fn report(label: &str, translation: [f64; 3], expected: bool) -> usize {
    let mut asm = AssemblyGraph::default();
    asm.add_part(cube_part("CubeA", [0.0; 3], [100.0; 3], [0.0; 3]));
    asm.add_part(cube_part("CubeB", [0.0; 3], [100.0; 3], translation));
    let rep = asm.solve_mates(0, 1e-3);
    println!(
        "BASELINE {label}: translation={translation:?} clashes={} (expected detection={expected}) {:?}",
        rep.clashes.len(),
        rep.clashes
    );
    rep.clashes.len()
}

#[test]
fn baseline_p0_2_parallel_face_interpenetration() {
    // 100 mm cubes; B translated so that the two cubes overlap by the given depth.
    let c1 = report("overlap_x_1mm (audit case 1)", [99.0, 0.0, 0.0], true);
    let c2 = report("overlap_y_1mm (audit case 2)", [0.0, 99.0, 0.0], true);
    let c3 = report("overlap_3axis_50mm (audit case 3)", [50.0, 50.0, 50.0], true);
    let c4 = report("overlap_3axis_10mm (audit control: detected on master)", [90.0, 90.0, 90.0], true);
    let c5 = report("gap_0_5mm (must stay silent)", [100.5, 0.0, 0.0], false);

    // Horizontal plates with the same footprint: A z in [0,10], B z in [9,19] -> 1 mm of
    // interpenetration; every face pair is either parallel or meets on a shared boundary line.
    let mut asm = AssemblyGraph::default();
    asm.add_part(cube_part("PlateA", [0.0, 0.0, 0.0], [100.0, 100.0, 10.0], [0.0; 3]));
    asm.add_part(cube_part("PlateB", [0.0, 0.0, 9.0], [100.0, 100.0, 19.0], [0.0; 3]));
    let plate = asm.solve_mates(0, 1e-3);
    println!(
        "BASELINE plate_stack_overlap_1mm: clashes={} {:?}",
        plate.clashes.len(),
        plate.clashes
    );

    assert_eq!(c1, 1, "P0-2: 1 mm parallel-face interpenetration must be detected (baseline reports {c1})");
    assert_eq!(c2, 1, "P0-2: 1 mm interpenetration along y must be detected (baseline reports {c2})");
    assert_eq!(c3, 1, "P0-2: 50 mm 3-axis interpenetration must be detected (baseline reports {c3})");
    assert_eq!(c4, 1, "control: 10 mm corner overlap is detected even on master");
    assert_eq!(c5, 0, "a 0.5 mm gap must never be reported as interference");
    assert_eq!(
        plate.clashes.len(),
        1,
        "P0-2: stacked plates overlapping 1 mm must be detected (baseline reports {})",
        plate.clashes.len()
    );
}

#[test]
fn baseline_gap_0p5mm_discrimination() {
    // B2 / register M03 note: a 0.5 mm clearance must NOT be reported. Master passes
    // that half only by accident - the old detector is silent for *both* a 0.5 mm gap
    // and a 1 mm interpenetration, so "0 clashes" carries no information. The
    // discrimination assertion below (gap silent AND overlap detected) is red on master.
    let gap = report("gap_0_5mm", [100.5, 0.0, 0.0], false);
    let overlap = report("overlap_x_1mm", [99.0, 0.0, 0.0], true);
    println!(
        "BASELINE gap_0p5mm_discrimination: gap_clashes={gap} (correct: 0), overlap_clashes={overlap} (correct: 1)"
    );
    assert_eq!(gap, 0, "a 0.5 mm gap must not be reported as interference");
    assert_eq!(
        overlap, 1,
        "B2 discrimination: master cannot tell a 0.5 mm gap from a 1 mm interpenetration - both report 0 clashes"
    );
}

#[test]
fn baseline_has_no_solid_to_solid_distance_entry() {
    // The only distance entry point that exists on master is the per-point mesh distance
    // index of the kernel (`BrepMeshDistanceIndex::unsigned_distance`) and the MCP
    // point-to-point `aether_measure_spatial_distance` (gate_s case B-F-min-distance is
    // UNKNOWN/absent for exactly this reason). Record the observable absence.
    println!(
        "BASELINE solid_to_solid_min_distance: aether-assembly exposes no entity-distance API; \
         AssemblyGraph has parts/mates only, MateSolveReport carries clashes: Vec<(String,String,f64)> \
         with bbox pen depth and no distance field."
    );
    let mut asm = AssemblyGraph::default();
    asm.add_part(cube_part("PlateA", [0.0, 0.0, 0.0], [100.0, 100.0, 10.0], [0.0; 3]));
    asm.add_part(cube_part("PlateB", [0.0, 0.0, 12.0], [100.0, 100.0, 22.0], [0.0; 3]));
    let rep = asm.solve_mates(0, 1e-3);
    println!(
        "BASELINE gap_2mm: clashes={} — a genuine 2 mm minimum gap cannot be reported by any \
         master API (clashes carries penetration depth only)",
        rep.clashes.len()
    );
    panic!(
        "P0-2/M03: master exposes NO entity (solid-to-solid) minimum-distance entry — the two \
         plates' 2 mm gap cannot be measured at all. The acceptance test `entity_distance_is_min_gap` \
         therefore cannot be expressed against the master API (documented compile-red)."
    );
}
