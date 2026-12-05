//! WP-S3 regression tests: edge convexity labels must match analytic geometry after a boolean, and
//! both kernels must agree.
//!
//! # Why these fixtures / expected counts (analytic derivation, not a hard-coded magic number)
//!
//! Fixture: `box 100 x 80 x 50` with a through bore `r = 12`, axis `+Z`, drilled from `z = -5` to
//! `z = 55` so both ends exit the plate cleanly. The edge set is fully determined by topology:
//!
//! ```text
//!  box: 12 outer edges (4 along X = 100 mm, 4 along Y = 80 mm, 4 along Z = 50 mm)
//!  bore: 2 rim circles (top z = 50, bottom z = 0), each one closed circular edge in the exact
//!        B-Rep, circumference 2*pi*12 = 75.398...
//!  bore: 1 seam edge where the cylindrical face closes on itself (analytic backend: adjacent
//!        face list [cyl, cyl]; the OCCT kernel reports it with a single face), length 50 mm
//!  => 12 + 2 + 1 = 15 edges
//! ```
//!
//! Convexity, in the exterior-dihedral convention every backend in this repo uses
//! (180 deg = flat, > 180 deg = Convex, < 180 deg = Concave; see `EdgeMetadataContract` and
//! `aether-kernel-occt/src/metrics.rs`), follows from the material wedge in the plane normal to
//! the edge:
//!
//! * **Box outer edge** (e.g. edge along X at y = 0, z = 0; material y > 0, z > 0): the 2D
//!   cross-section of the material is one quadrant => material angle theta = 90 deg =>
//!   exterior dihedral 360 - 90 = **270 deg => Convex**. All 12 box edges are the same case.
//! * **Hole rim** (e.g. rim point `(50+12, 40, 50)` on the top face; material `z < 50 AND
//!   r > 12`). Locally the top face supplies the half-plane `z = 50, r > 12` and the bore wall
//!   supplies `r = 12, z < 50`; the material cross-section is again **one quadrant**
//!   (`r > 12` AND `z < 50`) => theta = 90 deg => exterior dihedral **270 deg => Convex**, exactly
//!   like a box edge. (This is why deburring / countersinking a hole entry removes material.)
//!   Each of the 2 rim circles is a single edge, hence 2 convex edges.
//! * **Cylindrical seam**: the same surface on both sides, theta = 180 deg => **SmoothTangent**,
//!   not convex.
//!
//! Therefore the analytic expectation is
//!     convex = 12 (box outer edges) + 2 (hole rim circles) = 14
//!     concave = 0
//!     smooth = 1 (seam)
//! The OCCT backend's independent two-sided `contains` probe (contract D7.5) measures the same
//! 14/0/1 classification, so `two_backends_convexity_agree` uses it as the cross-check.
//!
//! Regression context: 6 of the 12 box edges used to be labelled `Concave / 90 deg` after the
//! exact boolean (audit A02 / E45), which made `edges(convex)` select the wrong set and made the
//! DFM checker report false-positive "sharp internal vertical concave corner(s)".

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, EdgeMetadataContract, GeometryKernelTrait, SemanticPredicateContract,
    SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::tessellator::HybridGeometryKernel;

/// Box: a rectangular prism has exactly 12 edges, and every one of them is convex (theta = 90 deg).
const BOX_OUTER_EDGES: usize = 12;
/// Bore: the top and bottom faces each meet the cylindrical wall in **one full circle**. In the
/// exact B-Rep each circle is a single closed edge. A rim is convex because its local material
/// cross-section is one quadrant (see module docs): both rims are convex.
const HOLE_RIM_LOOPS: usize = 2;
const EDGES_PER_RIM_LOOP: usize = 1;
const HOLE_RIM_EDGES: usize = HOLE_RIM_LOOPS * EDGES_PER_RIM_LOOP;
/// Bore: the cylindrical face closes on itself along one seam edge (exterior dihedral 180 deg =>
/// `SmoothTangent`), which is neither convex nor concave.
const BORE_SEAM_EDGES: usize = 1;

const BOX: [f64; 3] = [100.0, 80.0, 50.0];
const BORE_RADIUS: f64 = 12.0;
/// The bore tool is longer than the plate so it exits both faces: spans z = -5 .. 55.
const BORE_TOOL_HEIGHT: f64 = 60.0;
const BORE_TOOL_Z: f64 = -5.0;

/// Longitudinal edge lengths of the box: 4 along X = 100, 4 along Y = 80, 4 along Z = 50.
const BOX_EDGE_LENGTHS: [f64; 3] = [BOX[0], BOX[1], BOX[2]];

fn count_tag(edges: &[EdgeMetadataContract], tag: EdgeConvexityTag) -> usize {
    edges.iter().filter(|e| e.convexity == tag).count()
}

/// `true` when `value` is within `rel_tol` (relative to `expected`) of `expected`.
fn rel_close(value: f64, expected: f64, rel_tol: f64) -> bool {
    (value - expected).abs() <= rel_tol * expected.abs().max(1.0)
}

/// Checks the analytic edge set: 12 convex box edges with the three characteristic lengths,
/// 2 convex hole rims of circumference 2*pi*r, and 1 smooth seam edge of bore height.
fn assert_analytic_edge_set(edges: &[EdgeMetadataContract], backend: &str) {
    // Topology first: this pins the fixture (a per-segment tessellated rim would blow this up).
    assert_eq!(
        edges.len(),
        BOX_OUTER_EDGES + HOLE_RIM_EDGES + BORE_SEAM_EDGES,
        "[{backend}] a box with one through bore has 12 box edges + 2 rim circles + 1 seam edge"
    );

    let convex = count_tag(edges, EdgeConvexityTag::Convex);
    let concave = count_tag(edges, EdgeConvexityTag::Concave);
    let smooth = count_tag(edges, EdgeConvexityTag::SmoothTangent);
    assert_eq!(
        convex,
        BOX_OUTER_EDGES + HOLE_RIM_EDGES,
        "[{backend}] expected 12 convex box edges + 2 convex hole rims = 14 convex edges, got {convex}. \
         Edges: {:?}",
        edges
            .iter()
            .map(|e| (e.edge_id, e.length_mm, e.dihedral_angle_deg, e.convexity))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        concave,
        0,
        "[{backend}] a box with a plain through bore has no concave edge; got {concave}: {:?}",
        edges
            .iter()
            .filter(|e| e.convexity == EdgeConvexityTag::Concave)
            .map(|e| (e.edge_id, e.length_mm, e.dihedral_angle_deg))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        smooth, BORE_SEAM_EDGES,
        "[{backend}] exactly the cylindrical seam is SmoothTangent, got {smooth}"
    );

    // Each of the 12 straight box edges: convex with the 270 deg exterior dihedral. (Filtered to
    // convex edges: the 50 mm cylindrical seam edge shares the 50 mm length but is SmoothTangent.)
    let circumference = std::f64::consts::TAU * BORE_RADIUS;
    for &length in &BOX_EDGE_LENGTHS {
        let matching: Vec<&EdgeMetadataContract> = edges
            .iter()
            .filter(|e| e.convexity == EdgeConvexityTag::Convex && (e.length_mm - length).abs() < 1e-6)
            .collect();
        assert_eq!(
            matching.len(),
            4,
            "[{backend}] the box has 4 edges of length {length} mm, got {}",
            matching.len()
        );
        for edge in matching {
            assert_eq!(
                edge.convexity,
                EdgeConvexityTag::Convex,
                "[{backend}] box edge {} (length {length}) must be convex, got {:?} dihedral {}",
                edge.edge_id,
                edge.convexity,
                edge.dihedral_angle_deg
            );
            assert!(
                rel_close(edge.dihedral_angle_deg, 270.0, 1e-6),
                "[{backend}] box edge {} exterior dihedral must be 270 deg, got {}",
                edge.edge_id,
                edge.dihedral_angle_deg
            );
        }
    }

    // The 2 convex hole rims: curved edges of circumference 2*pi*r (the OCCT kernel reports a
    // chord estimate, so allow 1e-3 relative).
    let rims: Vec<&EdgeMetadataContract> = edges
        .iter()
        .filter(|e| e.convexity == EdgeConvexityTag::Convex && rel_close(e.length_mm, circumference, 1e-3))
        .collect();
    assert_eq!(rims.len(), HOLE_RIM_EDGES, "[{backend}] expected 2 convex rim circles");
    for rim in rims {
        assert!(
            rel_close(rim.dihedral_angle_deg, 270.0, 1e-6),
            "[{backend}] hole rim {} exterior dihedral must be 270 deg, got {}",
            rim.edge_id,
            rim.dihedral_angle_deg
        );
    }

    // The seam edge: length = bore height inside the plate, exterior dihedral 180 deg.
    let seam = edges
        .iter()
        .find(|e| e.convexity == EdgeConvexityTag::SmoothTangent)
        .expect("the through bore has one seam edge");
    assert!(
        rel_close(seam.length_mm, BOX[2], 1e-6),
        "[{backend}] the seam edge runs the full bore height {} mm, got {}",
        BOX[2],
        seam.length_mm
    );
    assert!(
        rel_close(seam.dihedral_angle_deg, 180.0, 1e-6),
        "[{backend}] the seam is tangent-smooth (180 deg), got {}",
        seam.dihedral_angle_deg
    );

    // `edges(convex)` — the selector the DSL's default fillet/chamfer and the DFM checker use —
    // must resolve to exactly the convex-labelled edges (and never to a concave one).
    let convex_ids: std::collections::BTreeSet<u32> = edges
        .iter()
        .filter(|e| e.convexity == EdgeConvexityTag::Convex)
        .map(|e| e.edge_id)
        .collect();
    assert_eq!(
        convex_ids.len(),
        BOX_OUTER_EDGES + HOLE_RIM_EDGES,
        "[{backend}] the convex edge set must hold 14 ids"
    );
}

/// Builds the box-with-through-bore fixture on the analytic kernel and returns the edge metadata
/// from the same `export_snapshot`/`edge_metadata` channel the product uses.
#[cfg(feature = "occt")]
fn analytic_box_with_hole_edges() -> Vec<EdgeMetadataContract> {
    let kernel = HybridGeometryKernel::new();
    let base = kernel
        .create_box(BOX[0], BOX[1], BOX[2], "plate")
        .expect("create the box");
    let bore = kernel
        .create_cylinder(
            BORE_RADIUS,
            BORE_TOOL_HEIGHT,
            [BOX[0] * 0.5, BOX[1] * 0.5, BORE_TOOL_Z],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("create the bore tool");
    let drilled = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("drilling a through hole must succeed");
    kernel.edge_metadata(drilled).expect("edge metadata")
}

#[test]
fn box_with_hole_convex_edge_count_matches_analytic() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel
        .create_box(BOX[0], BOX[1], BOX[2], "plate")
        .expect("create the box");
    let bore = kernel
        .create_cylinder(
            BORE_RADIUS,
            BORE_TOOL_HEIGHT,
            [BOX[0] * 0.5, BOX[1] * 0.5, BORE_TOOL_Z],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("create the bore tool");
    let drilled = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("drilling a through hole must succeed");
    let edges = kernel.edge_metadata(drilled).expect("edge metadata");

    assert_analytic_edge_set(&edges, "analytic");

    // The same sets must come out of the semantic selector, which is what the product consumes.
    let convex_selector = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    };
    let concave_selector = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Concave),
    };
    let selected = kernel
        .query_selector(drilled, &convex_selector)
        .expect("convex selector must resolve");
    assert_eq!(
        selected.len(),
        BOX_OUTER_EDGES + HOLE_RIM_EDGES,
        "edges(convex) must select the 12 box edges + 2 hole rims, got {selected:?}"
    );
    let selected_ids: std::collections::BTreeSet<u32> = selected.into_iter().collect();
    let metadata_convex: std::collections::BTreeSet<u32> = edges
        .iter()
        .filter(|e| e.convexity == EdgeConvexityTag::Convex)
        .map(|e| e.edge_id)
        .collect();
    assert_eq!(
        selected_ids, metadata_convex,
        "edges(convex) must equal the convex-labelled edge set (contract D7.3: one id space)"
    );
    assert!(
        kernel
            .query_selector(drilled, &concave_selector)
            .unwrap_or_default()
            .is_empty(),
        "a box with a plain through bore has no concave edge, so edges(concave) selects nothing"
    );

    println!(
        "[WP-S3] analytic box+hole: {} edges, convex {}, concave {}, smooth {} (expected {} / 0 / {})",
        edges.len(),
        count_tag(&edges, EdgeConvexityTag::Convex),
        count_tag(&edges, EdgeConvexityTag::Concave),
        count_tag(&edges, EdgeConvexityTag::SmoothTangent),
        BOX_OUTER_EDGES + HOLE_RIM_EDGES,
        BORE_SEAM_EDGES,
    );
}

/// Cross-backend agreement: the OCCT kernel derives convexity from an independent two-sided
/// `contains` probe (contract D7.5) on real B-Rep faces; the analytic kernel derives it from the
/// boolean's face normals. On the same box-with-bore fixture both must say
/// 14 convex (12 box + 2 rims) / 0 concave / 1 smooth, and both must resolve `edges(convex)` to
/// exactly those 14 edges.
#[cfg(feature = "occt")]
#[test]
fn two_backends_convexity_agree() {
    use aether_contracts::EdgeConvexityTag as Tag;
    use aether_kernel_occt::OcctKernel;

    let analytic_edges = analytic_box_with_hole_edges();
    assert_analytic_edge_set(&analytic_edges, "analytic");

    let occt = OcctKernel::new();
    let base = occt
        .create_box(BOX[0], BOX[1], BOX[2], "plate")
        .expect("OCCT create the box");
    let bore = occt
        .create_cylinder(
            BORE_RADIUS,
            BORE_TOOL_HEIGHT,
            [BOX[0] * 0.5, BOX[1] * 0.5, BORE_TOOL_Z],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("OCCT create the bore tool");
    let drilled = occt
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("OCCT drilling a through hole must succeed");
    let occt_edges = occt.edge_metadata(drilled).expect("OCCT edge metadata");
    assert_analytic_edge_set(&occt_edges, "occt");

    // Direct cross-check: identical class counts and identical id counts.
    for tag in [Tag::Convex, Tag::Concave, Tag::SmoothTangent] {
        let a = count_tag(&analytic_edges, tag);
        let o = count_tag(&occt_edges, tag);
        assert_eq!(
            a, o,
            "the two backends must agree on the {tag:?} edge count: analytic {a} vs occt {o}"
        );
    }
    assert_eq!(
        analytic_edges.len(),
        occt_edges.len(),
        "the two backends must agree on the edge count"
    );

    // And both selectors must resolve to the same number of convex edges.
    let convex_selector = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(Tag::Convex),
    };
    let analytic_selected = {
        let kernel = HybridGeometryKernel::new();
        // Rebuild through the same handle because `query_selector` needs the solid, not metadata.
        let base = kernel.create_box(BOX[0], BOX[1], BOX[2], "plate").unwrap();
        let bore = kernel
            .create_cylinder(
                BORE_RADIUS,
                BORE_TOOL_HEIGHT,
                [BOX[0] * 0.5, BOX[1] * 0.5, BORE_TOOL_Z],
                [0.0, 0.0, 1.0],
                "bore",
            )
            .unwrap();
        let drilled = kernel
            .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
            .unwrap();
        kernel
            .query_selector(drilled, &convex_selector)
            .expect("analytic convex selector")
    };
    let occt_selected = occt
        .query_selector(drilled, &convex_selector)
        .expect("OCCT convex selector");
    assert_eq!(
        analytic_selected.len(),
        occt_selected.len(),
        "the two backends' edges(convex) selections must have the same size: analytic {:?} vs occt {:?}",
        analytic_selected,
        occt_selected
    );
    assert_eq!(
        occt_selected.len(),
        BOX_OUTER_EDGES + HOLE_RIM_EDGES,
        "OCCT edges(convex) must select 12 box edges + 2 hole rims, got {occt_selected:?}"
    );

    println!(
        "[WP-S3] two-backend agreement: analytic {} edges (convex {}), occt {} edges (convex {}); \
         seam SmoothTangent in both",
        analytic_edges.len(),
        count_tag(&analytic_edges, Tag::Convex),
        occt_edges.len(),
        count_tag(&occt_edges, Tag::Convex),
    );
}
