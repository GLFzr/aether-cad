//! WP-S3: the OCCT backend's edge convexity on a box with a through bore must match the analytic
//! geometry, independently of the analytic backend's own labels.
//!
//! An OCCT solid may go through the boolean unchanged in both builds (the analytic backend owns
//! booleans here), so this test drives the OCCT kernel directly. The fixture is a `100 x 80 x 50`
//! box with a through bore `r = 12` (axis `+Z`, tool spans `z = -5 .. 55` so both ends exit the
//! plate cleanly):
//!
//! ```text
//! 12 box outer edges (4 x 100 mm, 4 x 80 mm, 4 x 50 mm): material wedge 90 deg
//!   => exterior dihedral 270 deg => Convex
//!  2 hole rim circles (top z = 50, bottom z = 0; circumference 2*pi*12):
//!   the local material is {below the top face} AND {outside the bore}, one quadrant
//!   => exterior dihedral 270 deg => Convex (same local geometry as a box edge)
//!  1 cylindrical seam edge where the bore surface closes on itself: 180 deg => SmoothTangent
//! => 15 edges: 14 Convex, 0 Concave, 1 SmoothTangent
//! ```
//!
//! The OCCT backend derives convexity from an independent two-sided `contains` probe (contract
//! D7.5) rather than from a dihedral sign, so this is a real cross-check of the classification the
//! analytic backend reports for the same fixture (`aether-kernel/tests/wp_s3_convexity.rs`).
#![cfg(feature = "occt")]

use aether_contracts::{ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait};
use aether_kernel_occt::OcctKernel;

const BOX: [f64; 3] = [100.0, 80.0, 50.0];
const BORE_RADIUS: f64 = 12.0;

#[test]
fn box_with_hole_occt_edge_convexity_matches_analytic() {
    let kernel = OcctKernel::new();
    let base = kernel
        .create_box(BOX[0], BOX[1], BOX[2], "plate")
        .expect("create the box");
    let bore = kernel
        .create_cylinder(
            BORE_RADIUS,
            60.0,
            [BOX[0] * 0.5, BOX[1] * 0.5, -5.0],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("create the through-bore tool");
    let drilled = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("drilling a through hole must succeed");

    let edges = kernel.edge_metadata(drilled).expect("edge metadata");
    let count = |tag: EdgeConvexityTag| edges.iter().filter(|e| e.convexity == tag).count();

    // 12 box outer edges + 2 hole rim circles + 1 cylindrical seam edge.
    assert_eq!(
        edges.len(),
        15,
        "expected 12 box edges + 2 rim circles + 1 seam, got {:?}",
        edges.len()
    );
    assert_eq!(
        count(EdgeConvexityTag::Convex),
        12 + 2,
        "expected 12 convex box edges + 2 convex hole rims, got {}, edges: {:?}",
        count(EdgeConvexityTag::Convex),
        edges
            .iter()
            .map(|e| (e.edge_id, e.length_mm, e.dihedral_angle_deg, e.convexity))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count(EdgeConvexityTag::Concave),
        0,
        "a box with a plain through bore has no concave edge; got {:?}",
        edges
            .iter()
            .filter(|e| e.convexity == EdgeConvexityTag::Concave)
            .map(|e| (e.edge_id, e.length_mm, e.dihedral_angle_deg))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        count(EdgeConvexityTag::SmoothTangent),
        1,
        "exactly the cylindrical seam edge is tangent-smooth"
    );

    // Box edges: the 12 straight edges carry 270 deg and are convex. (Convex-only filter: the seam
    // edge shares the 50 mm length but is SmoothTangent, and the box itself has no discrete edge of
    // any other class.)
    for &length in &BOX {
        let straight: Vec<_> = edges
            .iter()
            .filter(|e| e.convexity == EdgeConvexityTag::Convex && (e.length_mm - length).abs() < 1e-6)
            .collect();
        assert_eq!(
            straight.len(),
            4,
            "the box has 4 edges of length {length} mm, got {}",
            straight.len()
        );
        for edge in straight {
            assert_eq!(
                edge.convexity,
                EdgeConvexityTag::Convex,
                "box edge {} must be convex",
                edge.edge_id
            );
            assert!(
                (edge.dihedral_angle_deg - 270.0).abs() < 1e-6,
                "box edge {} exterior dihedral must be 270 deg, got {}",
                edge.edge_id,
                edge.dihedral_angle_deg
            );
        }
    }

    // Hole rims: 2 convex curved edges, chord length within 1e-3 of the true circumference
    // (`edge.length_mm` for a curved edge is a tessellation chord estimate, contract D9.2).
    let circumference = std::f64::consts::TAU * BORE_RADIUS;
    let rims: Vec<_> = edges
        .iter()
        .filter(|e| {
            e.convexity == EdgeConvexityTag::Convex && (e.length_mm - circumference).abs() < 1e-3 * circumference
        })
        .collect();
    assert_eq!(rims.len(), 2, "expected 2 convex hole rim circles, got {rims:?}");
    for rim in rims {
        assert!(
            (rim.dihedral_angle_deg - 270.0).abs() < 1e-6,
            "hole rim {} exterior dihedral must be 270 deg, got {}",
            rim.edge_id,
            rim.dihedral_angle_deg
        );
    }

    // The seam: full bore height, 180 deg, not selected by edges(convex).
    let seam = edges
        .iter()
        .find(|e| e.convexity == EdgeConvexityTag::SmoothTangent)
        .expect("the through bore has one seam edge");
    assert!(
        (seam.length_mm - BOX[2]).abs() < 1e-6,
        "the seam edge runs the full bore height {} mm, got {}",
        BOX[2],
        seam.length_mm
    );
    assert!((seam.dihedral_angle_deg - 180.0).abs() < 1e-6);

    // `edges(convex)` must resolve to exactly the 14 convex edges (the DFS's default fillet target).
    let convex_selector = aether_contracts::SemanticSelectorContract {
        domain: aether_contracts::TopologyDomain::Edges,
        predicate: aether_contracts::SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    };
    let selected = kernel
        .query_selector(drilled, &convex_selector)
        .expect("convex selector must resolve");
    let mut sorted = selected.clone();
    sorted.sort_unstable();
    let mut labelled: Vec<u32> = edges
        .iter()
        .filter(|e| e.convexity == EdgeConvexityTag::Convex)
        .map(|e| e.edge_id)
        .collect();
    labelled.sort_unstable();
    assert_eq!(
        sorted, labelled,
        "edges(convex) must select exactly the convex-labelled edges (12 box edges + 2 rims)"
    );
    assert_eq!(selected.len(), 12 + 2);

    println!(
        "[WP-S3/occt] box+hole: {} edges, convex {}, concave {}, smooth {}",
        edges.len(),
        count(EdgeConvexityTag::Convex),
        count(EdgeConvexityTag::Concave),
        count(EdgeConvexityTag::SmoothTangent)
    );
}
