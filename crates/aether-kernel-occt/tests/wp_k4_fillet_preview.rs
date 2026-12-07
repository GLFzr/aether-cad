//! WP-K4 (B5c): the structured per-edge feasibility report (`preview_fillet_feasibility`).
//!
//! The two criterion tests in `wp_k4_fillet_feasibility.rs` pin the observable request behaviour
//! (refusal text / degradation record). This test pins the structured API itself: every selected
//! edge's estimate, the skipped subset, the common max safe radius and the suggested radius — and
//! that previewing does not touch geometry or the handle table.
#![cfg(feature = "occt")]

use aether_contracts::{
    EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel_occt::OcctKernel;

const PLATE: [f64; 3] = [100.0, 80.0, 6.0];
/// The analytic estimate for a 6 mm face span: 6 * 0.98.
const ESTIMATE_MM: f64 = 5.88;

fn convex_edges_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    }
}

#[test]
fn preview_fillet_feasibility_reports_per_edge_limits() {
    let kernel = OcctKernel::new();
    let plate = kernel
        .create_box(PLATE[0], PLATE[1], PLATE[2], "plate")
        .expect("create the plate");
    let selector = convex_edges_selector();
    let selected = kernel
        .query_selector(plate, &selector)
        .expect("the convex-edge selector must resolve");
    assert_eq!(selected.len(), 12, "a box has 12 convex edges, got {selected:?}");
    let volume_before = kernel.solid_metrics(plate).expect("plate metrics").volume_mm3;
    let handles_before = kernel.handle_count();

    // An impossible request: every edge is skipped, every edge carries the 6 mm * 0.98 estimate.
    let report = kernel
        .preview_fillet_feasibility(plate, &selector, 10.0)
        .expect("the preview must resolve on a plate");
    assert_eq!(report.requested_radius_mm, 10.0);
    assert_eq!(
        report.edges.len(),
        selected.len(),
        "the report must cover every selected edge"
    );
    assert_eq!(
        report.skipped_edges.len(),
        selected.len(),
        "r = 10 exceeds every 5.88 mm estimate"
    );
    for edge in &report.edges {
        assert!(
            (edge.max_safe_radius_mm - ESTIMATE_MM).abs() < 1e-9,
            "edge {}: estimate {:.9} mm, expected {ESTIMATE_MM} mm (6 mm face span * 0.98)",
            edge.edge_id,
            edge.max_safe_radius_mm
        );
        assert!(
            selected.contains(&edge.edge_id),
            "the report must use the dense edge ids of the selector, got {}",
            edge.edge_id
        );
    }
    assert!((report.max_safe_radius_mm - ESTIMATE_MM).abs() < 1e-9);
    assert!(
        report.suggested_radius_mm > 0.0 && report.suggested_radius_mm <= report.max_safe_radius_mm,
        "the suggested radius {} mm must fit the {} mm estimate",
        report.suggested_radius_mm,
        report.max_safe_radius_mm
    );
    assert_eq!(
        report.suggestion_code(),
        format!("fillet(radius = {:.2}mm)", report.suggested_radius_mm)
    );

    // A feasible request: the same edges, but nothing is skipped.
    let feasible = kernel
        .preview_fillet_feasibility(plate, &selector, 2.0)
        .expect("the preview must resolve on a plate");
    assert!(
        feasible.skipped_edges.is_empty(),
        "r = 2 fits a 6 mm plate, nothing may be skipped"
    );
    assert_eq!(feasible.edges.len(), selected.len());
    assert!((feasible.max_safe_radius_mm - ESTIMATE_MM).abs() < 1e-9);

    // A preview only reads: no geometry change, no handle, no stale-state change.
    assert_eq!(
        kernel.handle_count(),
        handles_before,
        "previewing must not add a handle"
    );
    let volume_after = kernel.solid_metrics(plate).expect("plate metrics").volume_mm3;
    assert!(
        (volume_after - volume_before).abs() <= 1e-9 * volume_before,
        "previewing must not change the plate: {volume_before} -> {volume_after} mm^3"
    );

    println!(
        "[WP-K4] preview: {} edges, {} skipped at r = 10, max safe {:.6} mm, suggestion {:.2} mm",
        report.edges.len(),
        report.skipped_edges.len(),
        report.max_safe_radius_mm,
        report.suggested_radius_mm
    );
}
