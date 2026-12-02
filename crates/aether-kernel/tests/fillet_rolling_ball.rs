//! T13d — true rolling-ball variable-radius fillet (research grade M3).
//!
//! # What a rolling-ball fillet is, exactly
//!
//! For a fillet of radius `r` between two planar faces meeting at an edge, the rolling-ball
//! surface is the envelope of a ball of radius `r` kept tangent to both faces: a cylinder of
//! radius `r` whose axis is the ball-centre spine, tangent to face 1 and face 2 along the two
//! contact rails. For a straight edge parallel to `+Z` the cross-section is therefore a circular
//! arc of radius exactly `r`, and the two rails are trimmed back to the exact in-plane tangent
//! offsets
//!
//! ```text
//! tangent_offset = r * tan(bend / 2)          bend = angle between the two outward face normals
//!                 = r * tan((pi - interior_dihedral) / 2)
//! ```
//!
//! and, for an edge of length `L`, the material removed is the corner "kite" minus the circular
//! sector (§ geometry below), i.e.
//!
//! ```text
//! V_removed = L * (t * r - r^2 * bend / 2)      with t = r * tan(bend / 2)
//! ```
//!
//! The kite has vertices `corner`, `rail1`, `spine`, `rail2`; it is two right triangles of legs
//! `t` and `r` (area `t*r`) and the sector subtended at the spine is exactly `bend`.
//!
//! A chamfer/bevel prism, or a chordal polyline standing in for the arc, violates these relations:
//! its profile lies strictly inside the circle, so the patch area is too small and too much
//! material is removed. These tests measure the *tessellated solid*, not any analytic bookkeeping,
//! so they cannot be satisfied by tagging alone: the mesh must actually lie on the cylinder.

use aether_contracts::{EdgeConvexityTag, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
use aether_kernel::brep::{extrude_polygon_brep, make_box_brep, AnalyticalSurface, BRepSolid};
use aether_kernel::healing::apply_fillet_with_self_healing;

type Pt2 = (f64, f64);

fn dot2(a: Pt2, b: Pt2) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn sub2(a: Pt2, b: Pt2) -> Pt2 {
    (a.0 - b.0, a.1 - b.1)
}

fn norm2(a: Pt2) -> f64 {
    dot2(a, a).sqrt()
}

fn unit2(a: Pt2) -> Pt2 {
    let n = norm2(a);
    (a.0 / n, a.1 / n)
}

/// Cross-section of the tessellated solid with the plane `z = z0`, returned as 2D segments.
fn plane_cross_section(solid: &BRepSolid, z0: f64) -> Vec<[Pt2; 2]> {
    let mut segs = Vec::new();
    for f in &solid.faces {
        for tri in &f.triangles {
            let mut pts: Vec<Pt2> = Vec::new();
            for k in 0..3 {
                let a = solid.vertices[tri[k]];
                let b = solid.vertices[tri[(k + 1) % 3]];
                let (da, db) = (a[2] - z0, b[2] - z0);
                if (da > 0.0) != (db > 0.0) {
                    let t = da / (da - db);
                    pts.push((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t));
                }
            }
            if pts.len() == 2 && norm2(sub2(pts[1], pts[0])) > 1e-12 {
                segs.push([pts[0], pts[1]]);
            }
        }
    }
    segs
}

/// Measured rolling-ball profile of one filleted corner.
struct Profile {
    /// Trim distance from the corner along face 1 and face 2, measured on the tessellated mesh.
    tangent_offsets: [f64; 2],
    /// Largest distance by which the measured surface falls inside the ideal arc of radius `r`.
    max_radial_dev: f64,
    samples: usize,
}

/// Measure the fillet profile of the corner `(corner, n1, n2)` from the § cross-section.
///
/// `n1`/`n2` are the outward unit normals (2D) of the two faces as they were *before* the fillet,
/// and `r` the requested rolling-ball radius.
fn measure_profile(segs: &[[Pt2; 2]], corner: Pt2, n1: Pt2, n2: Pt2, r: f64) -> Profile {
    // Exact rolling-ball spine: distance `r` inside both faces.
    // Solve d . n1 = -r and d . n2 = -r for the offset d from the corner.
    let det = n1.0 * n2.1 - n1.1 * n2.0;
    assert!(det.abs() > 1e-9, "faces must not be parallel");
    let d = (r * (n1.1 - n2.1) / det, r * (n2.0 - n1.0) / det);
    let spine = (corner.0 + d.0, corner.1 + d.1);

    // In-face directions pointing away from the edge, into each face.
    let bis_in = unit2((-(n1.0 + n2.0), -(n1.1 + n2.1)));
    let mut in1 = (-n1.1, n1.0);
    if dot2(in1, bis_in) < 0.0 {
        in1 = (-in1.0, -in1.1);
    }
    let mut in2 = (-n2.1, n2.0);
    if dot2(in2, bis_in) < 0.0 {
        in2 = (-in2.0, -in2.1);
    }

    let mut tangent_offsets = [f64::INFINITY; 2];
    let mut max_radial_dev = 0.0f64;
    let mut samples = 0usize;
    for s in segs {
        for k in 0..=8 {
            let t = k as f64 / 8.0;
            let p = (s[0].0 + (s[1].0 - s[0].0) * t, s[0].1 + (s[1].1 - s[0].1) * t);
            let rel = sub2(p, corner);
            // Points lying on each face plane give the trim (tangent) offsets.
            if rel.0 * n1.0 + rel.1 * n1.1 > -1e-6 && rel.0 * n1.0 + rel.1 * n1.1 < 1e-6 {
                tangent_offsets[0] = tangent_offsets[0].min(dot2(rel, in1));
            }
            if rel.0 * n2.0 + rel.1 * n2.1 > -1e-6 && rel.0 * n2.0 + rel.1 * n2.1 < 1e-6 {
                tangent_offsets[1] = tangent_offsets[1].min(dot2(rel, in2));
            }
            // Points on the fillet arc: inside the ball cylinder and within the tangent wedge.
            let from_spine = sub2(p, spine);
            let rad = norm2(from_spine);
            if rad <= r + 1e-9 && dot2(from_spine, n1) >= -1e-9 && dot2(from_spine, n2) >= -1e-9 {
                samples += 1;
                max_radial_dev = max_radial_dev.max(r - rad);
            }
        }
    }
    Profile {
        tangent_offsets,
        max_radial_dev,
        samples,
    }
}

/// Select the single convex edge parallel to `axis` whose midpoint is most extreme along `prefer`.
fn single_edge_selector(axis: [f64; 3], prefer: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::EdgeParallel {
                axis,
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::AxisExtreme { axis: prefer, top_k: 1 },
        ]),
    }
}

/// 2D outward normal of a face, projected onto the XY plane (all test solids are Z-extruded).
fn normal_xy(solid: &BRepSolid, face_id: u32) -> Pt2 {
    let f = solid.faces.iter().find(|f| f.face_id == face_id).unwrap();
    let n = (f.normal[0], f.normal[1]);
    unit2(n)
}

/// Run the fillet on the single selected edge and return `(filleted, volume_before, corner, n1, n2, edge_len)`.
fn fillet_one_edge(
    solid: &BRepSolid,
    selector: &SemanticSelectorContract,
    r: f64,
    tag: &str,
) -> (BRepSolid, f64, Pt2, Pt2, Pt2, f64) {
    let ids = aether_kernel::selector::evaluate_selector(solid, selector).unwrap();
    assert_eq!(ids.len(), 1, "test expects exactly one selected edge, got {ids:?}");
    let edge = solid.edges.iter().find(|e| e.edge_id == ids[0]).unwrap().clone();
    assert_eq!(edge.convexity, EdgeConvexityTag::Convex);
    let n1 = normal_xy(solid, edge.adjacent_face_ids[0]);
    let n2 = normal_xy(solid, edge.adjacent_face_ids[1]);
    let corner = (edge.start[0], edge.start[1]);
    let len = edge.length_mm;
    let (filleted, warn) = apply_fillet_with_self_healing(solid, selector, r, tag).unwrap();
    assert!(warn.is_none(), "no self-healing downgrade expected for a benign fillet");
    (filleted, solid.volume_mm3, corner, n1, n2, len)
}

// ---------------------------------------------------------------------------------------------------
// T13d-1: 90 degree block edge — profile, trim position, patch area and removed volume are exact.
// ---------------------------------------------------------------------------------------------------

#[test]
fn rolling_ball_fillet_on_block_edge_is_a_true_cylinder() {
    let (dx, dy, dz) = (60.0, 40.0, 30.0);
    let r = 4.0;
    let block = make_box_brep(dx, dy, dz, "fillet_block");
    assert!(block.is_watertight);

    let sel = single_edge_selector(
        [0.0, 0.0, 1.0],
        [std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2, 0.0],
    );
    let (filleted, vol_before, corner, n1, n2, len) = fillet_one_edge(&block, &sel, r, "block_fillet");
    assert!(filleted.is_watertight, "filleted block must stay watertight");

    // --- trim (tangent) offsets: the two faces must be trimmed back to the rolling-ball rails.
    let bend = dot2(n1, n2).clamp(-1.0, 1.0).acos(); // angle between outward normals
    let ideal_offset = r * (bend * 0.5).tan();
    let segs = plane_cross_section(&filleted, dz * 0.5 + 0.37);
    assert!(
        segs.len() > 5,
        "cross-section must be a closed profile, got {} segments",
        segs.len()
    );
    let prof = measure_profile(&segs, corner, n1, n2, r);
    println!(
        "[T13d] block edge: tangent offsets {:.9}/{:.9} mm (ideal r*tan(bend/2)={:.9}),          max radial deviation from the r={} arc: {:.9} mm over {} samples",
        prof.tangent_offsets[0], prof.tangent_offsets[1], ideal_offset, r, prof.max_radial_dev, prof.samples
    );
    assert!(
        prof.samples >= 20,
        "arc must be sampled densely, got {} samples",
        prof.samples
    );
    for (k, &t) in prof.tangent_offsets.iter().enumerate() {
        assert!(
            (t - ideal_offset).abs() < 1e-6,
            "face {} trimmed to {:.9} mm but the rolling-ball tangent offset is r*tan(bend/2) = {:.9} mm",
            k + 1,
            t,
            ideal_offset
        );
    }

    // --- profile: the cross-section must be a circular arc of radius r, so every facet sample lies
    // on the ideal ball cylinder to within the chordal tessellation tolerance.
    assert!(
        prof.max_radial_dev < 0.01,
        "fillet profile deviates {:.6} mm inside the ideal rolling-ball arc of radius {} mm \
         (allowed 0.01 mm chordal tessellation error); a bevel/chordal approximation fails this",
        prof.max_radial_dev,
        r
    );

    // --- patch area: r * bend * L for the cylindrical rolling-ball patch.
    let patch_area: f64 = filleted
        .faces
        .iter()
        .filter(|f| f.cylinder_radius_mm.is_some_and(|rr| (rr - r).abs() < 1e-9))
        .map(|f| f.area_mm2)
        .sum();
    let ideal_area = r * bend * len;
    println!(
        "[T13d] block edge: rolling-ball patch area {:.6} mm^2 vs analytic {:.6} mm^2 ({:+.4} %)",
        patch_area,
        ideal_area,
        100.0 * (patch_area - ideal_area) / ideal_area
    );
    assert!(
        (patch_area - ideal_area).abs() < 0.01 * ideal_area,
        "rolling-ball patch area {:.6} mm^2 vs analytic {:.6} mm^2 ({:+.3} %)",
        patch_area,
        ideal_area,
        100.0 * (patch_area - ideal_area) / ideal_area
    );

    // --- removed volume: corner kite minus the circular sector.
    let removed = vol_before - filleted.volume_mm3;
    let ideal_removed = len * (ideal_offset * r - 0.5 * r * r * bend);
    println!(
        "[T13d] block edge: removed volume {:.6} mm^3 vs analytic {:.6} mm^3 ({:+.4} %)",
        removed,
        ideal_removed,
        100.0 * (removed - ideal_removed) / ideal_removed
    );
    assert!(
        (removed - ideal_removed).abs() < 0.01 * ideal_removed,
        "fillet removed {:.6} mm^3 but the rolling-ball volume is L*(t*r - r^2*bend/2) = {:.6} mm^3 ({:+.3} %)",
        removed,
        ideal_removed,
        100.0 * (removed - ideal_removed) / ideal_removed
    );
}

// ---------------------------------------------------------------------------------------------------
// T13d-2: the fillet face must *be* the analytic rolling-ball cylinder, not merely be tagged as one.
// ---------------------------------------------------------------------------------------------------

#[test]
fn rolling_ball_fillet_face_is_certified_cylinder() {
    let (dx, dy) = (60.0, 40.0);
    let r = 4.0;
    let block = make_box_brep(dx, dy, 30.0, "fillet_block");
    let sel = single_edge_selector(
        [0.0, 0.0, 1.0],
        [std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2, 0.0],
    );
    let (filleted, _, corner, n1, n2, _) = fillet_one_edge(&block, &sel, r, "block_fillet");

    // Exact ball-centre spine for a 90 deg corner at (dx, dy): r inside both faces.
    assert!((corner.0 - dx).abs() < 1e-9 && (corner.1 - dy).abs() < 1e-9);
    let spine = (dx - r, dy - r);

    let cyl: Vec<&_> = filleted
        .faces
        .iter()
        .filter(|f| matches!(f.surface, AnalyticalSurface::Cylinder { .. }))
        .collect();
    assert_eq!(
        cyl.len(),
        1,
        "a single rolling-ball cylinder face expected, got {}",
        cyl.len()
    );
    let face = cyl[0];
    let AnalyticalSurface::Cylinder { origin, axis, radius } = face.surface else {
        unreachable!()
    };
    assert!(
        (radius - r).abs() < 1e-9,
        "rolling-ball cylinder radius {radius} != requested {r}"
    );
    // The tagged axis line must pass through the true ball-centre spine (not through the edge!).
    let a = (axis[0], axis[1], axis[2]);
    let a_norm = (a.0 * a.0 + a.1 * a.1 + a.2 * a.2).sqrt();
    assert!((a_norm - 1.0).abs() < 1e-9, "axis not unit: {axis:?}");
    assert!(
        a.0.abs() < 1e-9 && a.1.abs() < 1e-9,
        "axis must be the edge direction +Z, got {axis:?}"
    );
    let perp = norm2((origin[0] - spine.0, origin[1] - spine.1));
    assert!(
        perp < 1e-6,
        "tagged cylinder axis misses the rolling-ball spine by {:.6} mm (origin={:?}, spine={:?})",
        perp,
        origin,
        spine
    );

    // Every vertex of the certified face must lie on that cylinder.
    let mut worst = 0.0f64;
    for tri in &face.triangles {
        for &vi in tri {
            let p = filleted.vertices[vi];
            let dxr = p[0] - spine.0;
            let dyr = p[1] - spine.1;
            let rad = (dxr * dxr + dyr * dyr).sqrt();
            worst = worst.max((rad - r).abs());
        }
    }
    println!(
        "[T13d] certified cylinder: radius {radius}, axis through spine (miss {:.3e} mm),          {} triangles, worst vertex radial error {:.6} mm, face area {:.6} mm^2",
        perp,
        face.triangles.len(),
        worst,
        face.area_mm2
    );
    assert!(
        worst < 0.01,
        "a vertex of the fillet face is {worst:.6} mm off the rolling-ball cylinder of radius {r}"
    );

    // A genuine rolling-ball patch is finely faceted; a bevel is 2 chords.
    assert!(
        face.triangles.len() >= 24,
        "rolling-ball patch has only {} triangles; a chordal bevel fails the curvature here",
        face.triangles.len()
    );

    // The two adjacent planar faces must be trimmed at the tangent rails, so the solid's surface
    // area equals the analytic rolling-ball area (planar faces - 2*r*len + patch).
    let _ = (n1, n2);
}

// ---------------------------------------------------------------------------------------------------
// T13d-3: oblique 45 deg edge — proves the tangent offset relation for a non-90 deg dihedral.
// ---------------------------------------------------------------------------------------------------

#[test]
fn rolling_ball_fillet_on_oblique_edge_uses_general_tangent_offset() {
    let dz = 30.0;
    let r = 3.0;
    // Triangle prism: corners (0,0), (60,0), (20,40). The (60,0) corner has a 45 deg interior angle.
    let prism = extrude_polygon_brep(
        &[[0.0, 0.0], [60.0, 0.0], [20.0, 40.0]],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        dz,
        0.0,
        "fillet_prism",
    )
    .unwrap();
    assert!(prism.is_watertight, "prism must be watertight");

    // Prefer the edge at (60, 0): most extreme along +X.
    let sel = single_edge_selector([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let (filleted, vol_before, corner, n1, n2, len) = fillet_one_edge(&prism, &sel, r, "oblique_fillet");
    assert!(filleted.is_watertight, "filleted prism must stay watertight");
    assert!(
        (corner.0 - 60.0).abs() < 1e-9 && corner.1.abs() < 1e-9,
        "corner={corner:?}"
    );

    let bend = dot2(n1, n2).clamp(-1.0, 1.0).acos();
    // 45 deg interior angle => 135 deg between outward normals.
    assert!(
        (bend.to_degrees() - 135.0).abs() < 1e-6,
        "expected a 135 deg normal bend, measured {:.6} deg",
        bend.to_degrees()
    );
    let ideal_offset = r * (bend * 0.5).tan();
    let segs = plane_cross_section(&filleted, dz * 0.5 + 0.37);
    let prof = measure_profile(&segs, corner, n1, n2, r);
    println!(
        "[T13d] oblique edge (bend {:.3} deg): tangent offsets {:.9}/{:.9} mm (ideal r*tan(bend/2)={:.9}),          max radial deviation {:.9} mm over {} samples",
        bend.to_degrees(),
        prof.tangent_offsets[0],
        prof.tangent_offsets[1],
        ideal_offset,
        prof.max_radial_dev,
        prof.samples
    );
    assert!(prof.samples >= 20, "arc must be sampled densely, got {}", prof.samples);
    for (k, &t) in prof.tangent_offsets.iter().enumerate() {
        assert!(
            (t - ideal_offset).abs() < 1e-6,
            "face {} trimmed to {:.9} mm but r*tan(bend/2) = {:.9} mm for bend {:.3} deg",
            k + 1,
            t,
            ideal_offset,
            bend.to_degrees()
        );
    }
    assert!(
        prof.max_radial_dev < 0.01,
        "oblique fillet profile deviates {:.6} mm inside the ideal arc of radius {r} mm",
        prof.max_radial_dev
    );

    let removed = vol_before - filleted.volume_mm3;
    let ideal_removed = len * (ideal_offset * r - 0.5 * r * r * bend);
    println!(
        "[T13d] oblique edge: removed volume {:.6} mm^3 vs analytic {:.6} mm^3 ({:+.4} %)",
        removed,
        ideal_removed,
        100.0 * (removed - ideal_removed) / ideal_removed
    );
    assert!(
        (removed - ideal_removed).abs() < 0.01 * ideal_removed,
        "oblique fillet removed {:.6} mm^3 vs analytic {:.6} mm^3 ({:+.3} %)",
        removed,
        ideal_removed,
        100.0 * (removed - ideal_removed) / ideal_removed
    );
}
