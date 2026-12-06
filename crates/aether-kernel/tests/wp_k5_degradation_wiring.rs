//! WP-K5 / D-023 / D-024 — representation honesty and degradation wiring into snapshots.
//!
//! Two independent wiring gaps are pinned here:
//!
//! 1. **D-023 (contract D17 integration).** A feature can succeed while producing a *degraded*
//!    result (an analytic 2-facet "fillet", a reduced radius, an OCCT fillet that had to skip
//!    some of its selected edges because WP-K4's per-edge precheck found them infeasible). The
//!    warning is returned out of band by the frozen trait signature; before WP-K5 both
//!    `AutoKernel` and the evaluator dropped it, so the snapshot of a partially filleted part was
//!    indistinguishable from a clean one. `ConstructiveStepSnapshot::representation_honesty`
//!    (contract D17, `SNAPSHOT_HONESTY_FIELD`) is now filled by both backends and the OCCT-owned
//!    snapshot carries `healing_warning` + `degraded: true` + a reason with the measured/requested
//!    values (contract v3.4 appendix D15.1 correction, Lead decision D-024).
//!
//! 2. **D17 rule 2/3 on the analytic backend.** A snapshot that describes a faceted body (no
//!    `exact_brep`, or a fillet's chord-facet blend) must say `FACETED_BREP` + `degraded: true`,
//!    and a body with a closed-form B-Rep must say `ANALYTIC_EXACT` + `degraded: false`. Both are
//!    validated with the contract's own `validate_in_memory()` (D17 rule 5: an in-memory result
//!    must not claim a schema).
//!
//! The OCCT-only half lives in [`occt_wiring`] and is compiled when the `occt` feature is on
//! (which is the default for the product crate but not for `aether-kernel` itself).

use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, GeometryKernelTrait, RepresentationKind, SourceSpanContract,
    TopologyDomain,
};
use aether_contracts::{EdgeConvexityTag, SemanticPredicateContract, SemanticSelectorContract};

/// Exports the snapshot of `handle` through the trait (the same call the evaluator makes).
fn snapshot_of(
    kernel: &dyn GeometryKernelTrait,
    handle: u64,
    step_index: usize,
    name: &str,
) -> ConstructiveStepSnapshot {
    kernel
        .export_snapshot(
            handle,
            step_index,
            name,
            ConstructiveOpKind::Fillet,
            SourceSpanContract::default(),
        )
        .expect("export_snapshot must succeed for a live handle")
}

/// Every selected convex edge of the fixture body (the DSL's default fillet target).
fn convex_edges() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    }
}

#[test]
fn analytic_exact_body_snapshot_declares_analytic_exact_honesty() {
    use aether_kernel::tessellator::HybridGeometryKernel;

    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").expect("create the box");
    let snapshot = snapshot_of(&kernel, handle, 0, "box");

    let honesty = snapshot
        .representation_honesty
        .clone()
        .expect("D17: a backend-produced snapshot must carry representation_honesty");
    assert_eq!(
        honesty.representation,
        RepresentationKind::AnalyticExact,
        "a closed-form box has an exact analytic B-Rep"
    );
    assert!(!honesty.degraded, "an exact analytic body is not degraded");
    assert!(
        honesty.degraded_reason.is_none(),
        "D17 rule 1: no reason without degradation, got {:?}",
        honesty.degraded_reason
    );
    honesty.validate().expect("D17 rules 1-4");
    honesty
        .validate_in_memory()
        .expect("D17 rule 5: an in-memory snapshot must not claim a schema");
    assert!(
        snapshot.healing_warning.is_none(),
        "a plain box is a clean result, not a self-healed one"
    );
}

#[test]
fn analytic_fillet_snapshot_is_degraded_faceted_with_measured_reason() {
    use aether_kernel::tessellator::HybridGeometryKernel;

    // The analytic backend's "fillet" is a 2-facet prism approximation of the rolling-ball arc
    // (the whole reason OCCT is the fillet authority). Contract D17 rule 2: that result is
    // `FACETED_BREP` and must be degraded, with the measured chord deviation/radius in the reason.
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("create the box");
    let (filleted, warning) = kernel
        .apply_fillet(base, &convex_edges(), 2.0, "fillet-r2")
        .expect("the analytic bevel engine must fillet the box's convex edges");
    assert!(
        warning.is_none(),
        "r = 2 fits every adjacent 50 mm face span, so nothing was shrunk or skipped: the warning \
         channel stays empty (the degradation is the *representation*, reported by D17 honesty)"
    );

    let snapshot = snapshot_of(&kernel, filleted, 1, "fillet-r2");
    let honesty = snapshot
        .representation_honesty
        .clone()
        .expect("the fillet snapshot must carry representation_honesty");
    assert_eq!(
        honesty.representation,
        RepresentationKind::FacetedBrep,
        "the analytic blend is chord faceting, not an exact B-Rep"
    );
    assert!(
        honesty.degraded,
        "D17 rule 2: a faceted representation is degraded by definition"
    );
    let reason = honesty.degraded_reason.as_deref().unwrap_or("");
    assert!(
        reason.contains("facet") && reason.contains("chord deviation"),
        "the degraded reason must say what changed and by how much; got: {reason}"
    );
    honesty.validate().expect("D17 rules 1-4");
    honesty
        .validate_in_memory()
        .expect("D17 rule 5: an in-memory snapshot must not claim a schema");
    assert!(
        snapshot.healing_warning.is_none(),
        "no numerical degradation happened, so no healing warning may be fabricated"
    );
}

#[test]
fn analytic_self_healed_fillet_snapshot_keeps_the_warning() {
    use aether_kernel::tessellator::HybridGeometryKernel;

    // D-023: when the analytic engine really degrades the *number* (100x100x50 plate, r = 60 is
    // reduced to the largest safe radius by the 12-step search), the warning must reach the
    // snapshot — before WP-K5 the evaluator destructured it away (`let (h, _)`).
    let kernel = HybridGeometryKernel::new();
    let base = kernel
        .create_box(100.0, 100.0, 50.0, "plate")
        .expect("create the plate");
    let (filleted, warning) = kernel
        .apply_fillet(base, &convex_edges(), 60.0, "fillet-r60")
        .expect("the analytic engine self-heals an over-large radius instead of failing");
    let warning = warning.expect("a radius that had to be reduced must report a warning");
    assert_eq!(warning.requested_value_mm, 60.0);
    assert!(
        warning.fallback_value_mm < 60.0,
        "the warning must report the *actual* reduced radius, got {}",
        warning.fallback_value_mm
    );

    let snapshot = snapshot_of(&kernel, filleted, 1, "fillet-r60");
    let snapshot_warning = snapshot
        .healing_warning
        .as_ref()
        .expect("D-023: the snapshot must carry the self-healing warning");
    assert_eq!(snapshot_warning.requested_value_mm, 60.0);
    assert_eq!(snapshot_warning.fallback_value_mm, warning.fallback_value_mm);
    let honesty = snapshot
        .representation_honesty
        .clone()
        .expect("the self-healed snapshot must carry representation_honesty");
    assert!(honesty.degraded);
    assert_eq!(honesty.representation, RepresentationKind::FacetedBrep);
    honesty.validate().expect("D17 rules 1-4");
    honesty
        .validate_in_memory()
        .expect("D17 rule 5: an in-memory snapshot must not claim a schema");
}

/// OCCT-owned snapshots: the exact rolling-ball fillet (`MANIFOLD_SOLID_BREP`, clean) and the
/// partially feasible fillet (exact B-Rep but a **degraded selection**, D15.1 v3.4).
#[cfg(feature = "occt")]
mod occt_wiring {
    use super::*;
    use aether_contracts::EdgeConvexityTag as Tag;
    use aether_kernel::auto_kernel::AutoKernel;
    use std::f64::consts::PI;

    /// One `+X`-parallel top edge of a 100x80x50 block at the given `y`.
    fn x_parallel_top_edge_at(y: f64) -> SemanticSelectorContract {
        SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::And(vec![
                SemanticPredicateContract::EdgeParallel {
                    axis: [1.0, 0.0, 0.0],
                    angle_tol_deg: 0.5,
                },
                SemanticPredicateContract::WithinSphere {
                    center: [50.0, y, 50.0],
                    radius_mm: 45.0,
                },
            ]),
        }
    }

    /// The top rim of the ⌀10 through bore drilled at the block centre.
    fn top_bore_rim() -> SemanticSelectorContract {
        SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::And(vec![
                SemanticPredicateContract::EdgeConvexity(Tag::Convex),
                SemanticPredicateContract::WithinSphere {
                    center: [50.0, 40.0, 50.0],
                    radius_mm: 6.0,
                },
            ]),
        }
    }

    #[test]
    fn clean_fillet_snapshot_is_exact_brep_honesty() {
        let kernel = AutoKernel::new();
        let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("create the box");
        let (filleted, warning) = kernel
            .apply_fillet(base, &x_parallel_top_edge_at(0.0), 6.0, "fillet-r6")
            .expect("the true rolling-ball fillet must succeed");
        assert!(warning.is_none(), "a clean OCCT fillet carries no warning (D15.1 v3.4)");

        let snapshot = snapshot_of(&kernel, filleted, 1, "fillet-r6");
        let honesty = snapshot
            .representation_honesty
            .clone()
            .expect("an OCCT-owned snapshot must carry representation_honesty (D-023)");
        assert_eq!(honesty.representation, RepresentationKind::ManifoldSolidBrep);
        assert!(!honesty.degraded, "a clean rolling-ball fillet is an exact B-Rep");
        assert!(honesty.degraded_reason.is_none());
        honesty.validate().expect("D17 rules 1-4");
        honesty
            .validate_in_memory()
            .expect("D17 rule 5: an in-memory snapshot must not claim a schema");
        assert!(snapshot.healing_warning.is_none());
    }

    #[test]
    fn partial_fillet_carries_a_degradation_warning() {
        // The WP-K4 partial-feasibility fixture (contract v3.4 D15.1): a 100x80x50 block with a
        // ⌀10 through bore. Selecting one long outer top edge (fits r = 20) plus the bore rim
        // (max safe ≈ 9.8) at r = 20 means one edge is filleted and one is skipped — a *degraded
        // success*, not a failure and not a clean success.
        let kernel = AutoKernel::new();
        let block = kernel.create_box(100.0, 80.0, 50.0, "block").expect("create the block");
        let bore = kernel
            .create_cylinder(5.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore")
            .expect("create the through-bore tool");
        let drilled = kernel
            .boolean_op(block, bore, ConstructiveOpKind::BooleanSubtract, "drill")
            .expect("drilling the through bore must succeed");
        let base_volume = kernel.solid_metrics(drilled).expect("drilled metrics").volume_mm3;
        let analytic_volume = 100.0 * 80.0 * 50.0 - PI * 5.0 * 5.0 * 50.0;
        assert!(
            (base_volume - analytic_volume).abs() / analytic_volume < 1e-6,
            "fixture volume {base_volume:.9} vs analytic {analytic_volume:.9}"
        );

        let outer = x_parallel_top_edge_at(0.0);
        let rim = top_bore_rim();
        let outer_ids = kernel.query_selector(drilled, &outer).expect("outer edge selector");
        let rim_ids = kernel.query_selector(drilled, &rim).expect("rim selector");
        assert_eq!(outer_ids.len(), 1, "the outer selector must hit exactly one edge");
        assert_eq!(rim_ids.len(), 1, "the rim selector must hit exactly one edge");
        assert_ne!(outer_ids[0], rim_ids[0]);
        let selector = SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::Or(vec![outer.predicate, rim.predicate]),
        };
        assert_eq!(
            kernel
                .query_selector(drilled, &selector)
                .expect("combined selector")
                .len(),
            2,
            "the combined selector must select the outer edge and the bore rim"
        );

        let (filleted, warning) = kernel
            .apply_fillet(drilled, &selector, 20.0, "partial-fillet")
            .expect("one selected edge fits r = 20: the request is partially applied, not refused");

        // (1) D-023: the router must hand the warning through instead of dropping it.
        let warning = warning.expect("a partially feasible fillet must return its degradation warning");
        assert_eq!(warning.feature_name, "fillet");
        assert_eq!(warning.requested_value_mm, 20.0);
        assert!(
            warning.reason.contains("degraded"),
            "the warning reason marks the result degraded; got: {}",
            warning.reason
        );

        // (2) Contract D17: the snapshot of the degraded success says so, with measured/requested
        // values in the reason — a caller that only reads snapshots cannot mistake it for clean.
        let snapshot = snapshot_of(&kernel, filleted, 2, "partial-fillet");
        assert_eq!(
            snapshot.healing_warning.as_ref().map(|w| w.feature_name.as_str()),
            Some("fillet"),
            "the snapshot must carry the feature warning (D-023: AutoKernel no longer drops it)"
        );
        let honesty = snapshot
            .representation_honesty
            .clone()
            .expect("the partial-fillet snapshot must carry representation_honesty");
        assert_eq!(
            honesty.representation,
            RepresentationKind::ManifoldSolidBrep,
            "the applied fillet is a real OCCT B-Rep"
        );
        assert!(
            honesty.degraded,
            "a reduced selection is a degraded success (D15.1 v3.4)"
        );
        let reason = honesty.degraded_reason.as_deref().unwrap_or("");
        assert!(
            reason.contains("degraded") && reason.contains("requested 20"),
            "the degraded reason must state the measured/requested values; got: {reason}"
        );
        honesty.validate().expect("D17 rules 1-4");
        honesty
            .validate_in_memory()
            .expect("D17 rule 5: an in-memory snapshot must not claim a schema");
    }
}
