//! WP-K4 (B5c): the OCCT backend's per-edge fillet feasibility precheck.
//!
//! The analytic back end estimates the largest safe rolling-ball radius from the adjacent face
//! spans and refuses an impossible request (`aether-kernel/src/healing.rs`); the OCCT back end used
//! to hand every radius straight to `BRepFilletAPI_MakeFillet`. WP-K4 ports the estimate and makes
//! it **per edge**:
//!
//! * an all-infeasible request is refused *before* OCCT runs and the refusal names every offending
//!   dense edge id with its estimated max safe radius plus a suggested radius
//!   (`occt_fillet_failure_lists_edges_and_suggests_radius`);
//! * a partially feasible request fillets the legal edges and reports the skipped ones as a
//!   degradation instead of shrinking the radius or silently dropping edges
//!   (`partially_feasible_fillet_reports_skipped_edges`).
//!
//! Every expected geometry number below is the closed form of a rolling-ball fillet, not
//! "whatever OCCT returned".
#![cfg(feature = "occt")]

use std::f64::consts::PI;

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract,
    TopologyDomain,
};
use aether_kernel_occt::OcctKernel;

/// The 6 mm plate fixture: 48,000 mm^3, every adjacent face span is 6 mm.
const PLATE: [f64; 3] = [100.0, 80.0, 6.0];
/// The block fixture: 400,000 mm^3, adjacent face spans 50/80/100 mm.
const BLOCK: [f64; 3] = [100.0, 80.0, 50.0];
/// Through bore of the partial-feasibility fixture: diameter 10 mm, so its cylindrical face span
/// is 10 mm while the block's outer faces are 50 mm or wider.
const BORE_RADIUS: f64 = 5.0;
/// Relative tolerance for the two analytic volume checks (the closed forms are exact).
const VOLUME_REL_TOL: f64 = 1e-6;

/// The DSL's default fillet target: every convex edge of the body.
fn convex_edges_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    }
}

/// One `+X`-parallel top edge of the block at the given `y` (the block spans x = 0..100, z = 0..50).
fn x_parallel_top_edge_at(y: f64) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [1.0, 0.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: [BLOCK[0] * 0.5, y, BLOCK[2]],
                radius_mm: 45.0,
            },
        ]),
    }
}

/// The top rim circle of the through bore (the bore axis is `+Z` through the block's centre).
///
/// `EdgeConvexity(Convex)` keeps the rim (the block's only convex circular edge at that height) and
/// drops the cylindrical seam edge, which is `SmoothTangent` (measured by
/// `wp_s3_box_hole_convexity`).
fn top_bore_rim_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::WithinSphere {
                center: [BLOCK[0] * 0.5, BLOCK[1] * 0.5, BLOCK[2]],
                radius_mm: BORE_RADIUS + 1.0,
            },
        ]),
    }
}

/// Resolves a selector that must hit exactly one edge and returns that edge's dense id (contract D7.3).
fn exactly_one_dense_id(kernel: &OcctKernel, handle: u64, selector: &SemanticSelectorContract) -> u32 {
    let ids = kernel
        .query_selector(handle, selector)
        .expect("the selector must resolve on the fixture");
    assert_eq!(ids.len(), 1, "the selector must hit exactly one edge, got {ids:?}");
    ids[0]
}

/// Parses the radius out of `Suggestion: fillet(radius = 5.88mm)` / `fillet(radius = 9.80mm)`.
fn parse_suggested_radius(text: &str) -> Option<f64> {
    text.split("radius = ").nth(1)?.split("mm").next()?.trim().parse().ok()
}

#[test]
fn occt_fillet_failure_lists_edges_and_suggests_radius() {
    // 100 x 80 x 6 plate. Every convex edge touches a 6 mm face (the plate's x/y faces are
    // 80 x 6 / 100 x 6), so the analytic estimate caps the rolling ball at 6 * 0.98 = 5.88 mm:
    // r = 10 is impossible on every one of the twelve edges. Before WP-K4 this request reached
    // OCCT, which answered `Err(Fillet failed: ...)` without saying which edge was the problem or
    // what radius would fit.
    let kernel = OcctKernel::new();
    let plate = kernel
        .create_box(PLATE[0], PLATE[1], PLATE[2], "plate")
        .expect("create the plate");
    let selector = convex_edges_selector();
    let selected = kernel
        .query_selector(plate, &selector)
        .expect("the convex-edge selector must resolve on the plate");
    assert_eq!(selected.len(), 12, "a box has 12 convex edges, got {selected:?}");
    let volume_before = kernel.solid_metrics(plate).expect("plate metrics").volume_mm3;
    let handles_before = kernel.handle_count();

    let error = kernel
        .apply_fillet(plate, &selector, 10.0, "impossible-fillet")
        .expect_err("r = 10 cannot fit a 6 mm plate: the per-edge precheck must refuse the whole request");

    // (1) Every offending dense edge id is listed with its own estimate.
    for edge_id in &selected {
        assert!(
            error.contains(&format!("edge {edge_id}: max safe")),
            "the refusal must name dense edge id {edge_id} together with its max safe radius; got: {error}"
        );
    }
    assert!(
        error.contains("max safe 5.88"),
        "the estimate for a 6 mm face span is 5.88 mm; got: {error}"
    );
    assert!(
        error.contains("Fillet"),
        "the refusal must still name the Fillet feature (contract D12); got: {error}"
    );

    // (2) A suggestion that fits the estimate is part of the refusal.
    let suggestion = parse_suggested_radius(&error).expect("the refusal must suggest a radius");
    assert!(
        suggestion > 0.0 && suggestion <= 5.88 + 1e-9,
        "the suggested radius {suggestion} mm must be positive and no larger than the 5.88 mm estimate"
    );

    // (3) It is a precheck refusal, not a partially applied feature: nothing changed, no handle leaked.
    assert!(
        error.contains("No geometry was changed"),
        "an all-infeasible request must state that no geometry changed; got: {error}"
    );
    assert_eq!(
        kernel.handle_count(),
        handles_before,
        "a refused fillet must not leave a new handle behind"
    );
    let volume_after = kernel.solid_metrics(plate).expect("plate metrics").volume_mm3;
    assert!(
        (volume_after - volume_before).abs() <= 1e-9 * volume_before,
        "a refused fillet must not change the plate: {volume_before} -> {volume_after} mm^3"
    );
    println!("[WP-K4] all-infeasible refusal: {error}");
}

#[test]
fn partially_feasible_fillet_reports_skipped_edges() {
    // 100 x 80 x 50 block with a ⌀10 through bore at its centre (x = 50, y = 40).
    // * the top outer edge at y = 0 has adjacent face spans 80 mm (top) and 50 mm (y = 0 face),
    //   so it estimates a 49 mm max safe radius and accepts r = 20;
    // * the top bore rim only has the 10 mm bore face, so it estimates ~9.8 mm and must be skipped.
    // The request must therefore fillet exactly one of the two selected edges and say so.
    let kernel = OcctKernel::new();
    let block = kernel
        .create_box(BLOCK[0], BLOCK[1], BLOCK[2], "block")
        .expect("create the block");
    let bore = kernel
        .create_cylinder(
            BORE_RADIUS,
            60.0,
            [BLOCK[0] * 0.5, BLOCK[1] * 0.5, -5.0],
            [0.0, 0.0, 1.0],
            "bore",
        )
        .expect("create the through-bore tool");
    let drilled = kernel
        .boolean_op(block, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("drilling the through bore must succeed");

    let base_volume = kernel.solid_metrics(drilled).expect("drilled metrics").volume_mm3;
    let analytic_base = BLOCK[0] * BLOCK[1] * BLOCK[2] - PI * BORE_RADIUS.powi(2) * BLOCK[2];
    assert!(
        (base_volume - analytic_base).abs() / analytic_base < VOLUME_REL_TOL,
        "drilled block volume: actual {base_volume:.9}, analytic {analytic_base:.9}"
    );

    let outer_selector = x_parallel_top_edge_at(0.0);
    let rim_selector = top_bore_rim_selector();
    let outer_id = exactly_one_dense_id(&kernel, drilled, &outer_selector);
    let rim_id = exactly_one_dense_id(&kernel, drilled, &rim_selector);
    assert_ne!(outer_id, rim_id, "the outer edge and the bore rim are different edges");

    let selector = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::Or(vec![outer_selector.predicate, rim_selector.predicate]),
    };
    let selected = kernel
        .query_selector(drilled, &selector)
        .expect("the combined selector must resolve");
    assert_eq!(
        selected.len(),
        2,
        "the combined selector must hit the outer edge and the rim, got {selected:?}"
    );

    let (filleted, warning) = kernel
        .apply_fillet(drilled, &selector, 20.0, "partial-fillet")
        .expect("one of the two selected edges fits r = 20, so the request must be applied partially, not refused");

    // (1) The degradation channel names the skipped edge and keeps the request unchanged.
    let warning = warning.expect("a partial fillet must report its skipped edges (degradation channel)");
    assert_eq!(warning.feature_name, "fillet");
    assert_eq!(warning.requested_value_mm, 20.0);
    assert_eq!(
        warning.fallback_value_mm, 20.0,
        "nothing was shrunk: the applied edge really got the requested radius"
    );
    assert_eq!(
        warning.offending_edge_ids,
        vec![rim_id],
        "the skipped edge list must name exactly the bore rim (dense id {rim_id})"
    );
    assert!(
        !warning.offending_edge_ids.contains(&outer_id),
        "the feasible outer edge (dense id {outer_id}) must not be reported as skipped"
    );
    assert!(
        warning.reason.contains("degraded"),
        "the reason must mark the result degraded, got: {}",
        warning.reason
    );
    assert!(
        warning.reason.contains(&format!("skipped edge ids: [{rim_id}]")),
        "the reason must list the skipped dense edge id {rim_id}, got: {}",
        warning.reason
    );
    let suggestion =
        parse_suggested_radius(&warning.suggested_code_patch).expect("the degradation record must suggest a radius");
    assert!(
        suggestion > 0.0 && suggestion < 20.0,
        "the suggested radius {suggestion} mm must be positive and below the rejected 20 mm request"
    );

    // (2) Exactly the one 100 mm edge was filleted at r = 20: a rolling-ball fillet removes
    //     L * (r^2 - pi*r^2/4) = 100 * (400 - 100*pi) mm^3.
    let filleted_volume = kernel.solid_metrics(filleted).expect("filleted metrics").volume_mm3;
    let removed = BLOCK[0] * (20.0_f64.powi(2) - PI * 20.0_f64.powi(2) / 4.0);
    let expected = base_volume - removed;
    assert!(
        (filleted_volume - expected).abs() / expected < VOLUME_REL_TOL,
        "partial fillet volume: actual {filleted_volume:.9}, expected {expected:.9} (one 100 mm edge at \
         r = 20 removed {removed:.9} mm^3 from {base_volume:.9})"
    );
    assert!(
        filleted_volume < base_volume,
        "a partial fillet is not a no-op: {filleted_volume:.9} must be below {base_volume:.9} mm^3"
    );

    // (3) The input handle is untouched.
    let base_after = kernel.solid_metrics(drilled).expect("drilled metrics").volume_mm3;
    assert!(
        (base_after - base_volume).abs() <= 1e-9 * base_volume,
        "apply_fillet must not modify its input solid: {base_volume} -> {base_after} mm^3"
    );
    println!(
        "[WP-K4] partial fillet: skipped {rim_id}, filleted {outer_id} at r = 20; volume \
         {base_volume:.9} -> {filleted_volume:.9} mm^3; reason: {}",
        warning.reason
    );
}
