//! WP-S2 — 表示诚实, part 1: the failures that must be *explicit* (register S09 / S16 / S06).
//!
//! This file deliberately uses only APIs that already existed before WP-S2, so it fails at **runtime**
//! against the unfixed kernel (that is its proven-red evidence). The D17 five-field assertions live in
//! `wp_s2_representation_honesty.rs`.
//!
//! | test | register | the lie on the baseline |
//! |---|---|---|
//! | `concave_fillet_noop_is_error` | S09 | a concave (reflex) selection returns `Ok(base)` with `dV = 0` |
//! | `edge_truncation_is_error_or_complete` | S16 | `truncate(12)` silently fillets 12 of 24 selected edges |
//! | `faceted_export_file_declares_degraded` | S06 | the STEP header of a `FACETED_BREP` export says nothing |

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract,
    TopologyDomain,
};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::tessellator::HybridGeometryKernel;

/// The per-call bevel limit the honest kernel must enforce instead of silently truncating (register S16).
/// Spelled as a literal on purpose: this file must compile against the *unfixed* kernel.
const PER_CALL_EDGE_LIMIT: usize = 12;

fn every_edge() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![]),
    }
}

fn concave_edge() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Concave),
    }
}

fn empty_edge_selection() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::WithinSphere {
            center: [-10_000.0, -10_000.0, -10_000.0],
            radius_mm: 1.0,
        },
    }
}

fn top_edge_along_y(midpoint: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: midpoint,
                radius_mm: 10.0,
            },
        ]),
    }
}

/// S09: a concave (reflex) fillet used to return `Ok(base)` with `dV = 0` — a silent no-op.
///
/// The analytic bevel engine only cuts convex machinable edges, so a concave selection is a capability
/// gap. Per V3 §5.2 #4 a gap may be resolved by an *explicit refusal*, and the refusal must say what is
/// missing and what to use instead.
#[test]
fn concave_fillet_noop_is_error() {
    let kernel = HybridGeometryKernel::new();
    let leg_a = kernel.create_box(100.0, 30.0, 50.0, "leg-a").expect("leg A");
    let leg_b = kernel.create_box(30.0, 80.0, 50.0, "leg B").expect("leg B");
    let l_shape = kernel
        .boolean_op(leg_a, leg_b, ConstructiveOpKind::BooleanUnion, "L-shape")
        .expect("L-shaped union");
    let volume_before = kernel.solid_metrics(l_shape).expect("metrics").volume_mm3;

    let selector = concave_edge();
    let selected = kernel.query_selector(l_shape, &selector).expect("concave selector");
    assert!(
        !selected.is_empty(),
        "fixture must have concave-tagged edges, otherwise this test proves nothing"
    );

    let error = kernel
        .apply_fillet(l_shape, &selector, 2.0, "concave-fillet")
        .expect_err("a concave fillet must be an explicit Err: the old `Ok` with dV = 0 is the audited silent no-op");

    assert!(
        error.contains("concave") || error.contains("not a convex"),
        "the error must name the real cause (a concave/reflex edge is not filletable by the bevel engine), got: {error}"
    );
    assert!(
        error.contains("Suggestion"),
        "an explicit refusal must suggest a working alternative (V3 §5.2 #4), got: {error}"
    );
    assert!(
        error.contains("occt") || error.contains("OCCT"),
        "the suggestion must point at the OCCT back end, the only backend that can roll a ball along a \
         concave edge, got: {error}"
    );
    assert!(
        error.contains(&selected.len().to_string()),
        "the error must count the {} refused edge(s), got: {error}",
        selected.len()
    );

    // The base solid must be untouched: refusing must not allocate a mutated "result".
    let volume_after = kernel.solid_metrics(l_shape).expect("metrics").volume_mm3;
    assert!(
        (volume_after - volume_before).abs() < 1e-9,
        "the refused call must not modify the base solid ({volume_before} -> {volume_after})"
    );

    // D15.5 also forbids `Ok(base)` for a selector that matches nothing at all.
    let empty_error = kernel
        .apply_fillet(l_shape, &empty_edge_selection(), 2.0, "empty-fillet")
        .expect_err("an empty selection must be Err, never Ok(base) (contract D15.5, register S09)");
    assert!(
        empty_error.contains("no edge") || empty_error.contains("nothing"),
        "the empty-selection error must say that nothing matched, got: {empty_error}"
    );

    println!("S09 concave -> Err: {error}");
}

/// S16: the shared bevel builder used `touched_edges.truncate(12)`, so a 24-edge selection reported
/// success while half the edges were never beveled.
///
/// The implementation deliberately resolves this as an **explicit refusal** (never a silent partial
/// bevel), and this test pins both halves of the honest contract:
/// 1. over the per-call limit → `Err` naming the edges that would have been dropped;
/// 2. at the limit (12 edges, a box) → the feature still runs, so the refusal above is not a blanket
///    "fillet is broken" and an in-limit selection is processed completely by the builder.
#[test]
fn edge_truncation_is_error_or_complete() {
    let kernel = HybridGeometryKernel::new();
    // Octagonal prism: 8 side + 8 top + 8 bottom = 24 planar-planar convex edges, all machinable.
    let radius = 40.0;
    let pts: Vec<[f64; 2]> = (0..8)
        .map(|i| {
            let angle = std::f64::consts::TAU * (i as f64) / 8.0;
            [radius * angle.cos(), radius * angle.sin()]
        })
        .collect();
    let prism = kernel
        .extrude_polygon(&pts, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 30.0, 0.0, "octagonal-prism")
        .expect("octagonal prism");
    let selected = kernel.query_selector(prism, &every_edge()).expect("all edges");
    assert_eq!(selected.len(), 24, "fixture must have 24 edges, got {}", selected.len());
    assert!(
        selected.len() > PER_CALL_EDGE_LIMIT,
        "the fixture must exceed the per-call bevel limit, otherwise truncation cannot be observed"
    );

    let error = kernel
        .apply_fillet(prism, &every_edge(), 2.0, "octa-fillet")
        .expect_err(
            "an over-limit selection must be Err: the old `truncate(12)` returned Ok after beveling only \
             part of the selection, which is exactly the audited silent drop (register S16)",
        );
    assert!(
        error.contains("S16") || error.contains("silently drop"),
        "the error must explain that the alternative is a silent drop (register S16), got: {error}"
    );
    assert!(
        error.contains(&selected.len().to_string()),
        "the error must report the {} selected edges, got: {error}",
        selected.len()
    );
    assert!(
        error.contains(&PER_CALL_EDGE_LIMIT.to_string()),
        "the error must name the per-call limit of 12, got: {error}"
    );
    assert!(
        error.contains("Suggestion"),
        "over-limit must suggest splitting the feature, got: {error}"
    );
    assert!(
        error.contains("edges ["),
        "the error must list the edges that would have been dropped, got: {error}"
    );
    println!("S16 24 edges -> Err (no silent truncation): {error}");

    // Part 2 — at the limit the call must still run (12 edges is a box's whole convex edge set).
    let box_handle = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let box_selected = kernel.query_selector(box_handle, &every_edge()).expect("box edges");
    assert_eq!(
        box_selected.len(),
        PER_CALL_EDGE_LIMIT,
        "a box must have exactly {} edges, got {}",
        PER_CALL_EDGE_LIMIT,
        box_selected.len()
    );
    let (_filleted, _warning) = kernel
        .apply_fillet(box_handle, &every_edge(), 2.0, "box-fillet")
        .expect("a selection exactly at the per-call limit must be processed, not refused");
}

/// S06: when a solid has no exact analytic B-Rep the writer can only emit `FACETED_BREP`. That is a
/// degradation, and the file header itself must say so — a consumer looking only at the bytes has no
/// other channel (register S06/A07).
///
/// A fillet result is the canonical case: its blend surface is a faceted arc, so `exact_brep` is absent
/// and `try_extract_exact_brep` cannot produce a `MANIFOLD_SOLID_BREP`.
#[test]
fn faceted_export_file_declares_degraded() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("box");
    let (filleted, _warning) = kernel
        .apply_fillet(base, &top_edge_along_y([0.0, 40.0, 50.0]), 6.0, "fillet-r6")
        .expect("a legal radius fillet must succeed");
    let state = kernel.get_solid(filleted).expect("filleted state");
    let step = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&state.solid);

    assert!(
        step.contains("FACETED_BREP"),
        "fixture precondition: a faceted-arc fillet has no exact B-Rep, so the export is FACETED_BREP"
    );
    assert!(
        !step.contains("MANIFOLD_SOLID_BREP"),
        "the file must not claim an exact MANIFOLD_SOLID_BREP representation it cannot deliver"
    );
    let description = step
        .lines()
        .find(|line| line.contains("FILE_DESCRIPTION"))
        .expect("a STEP file has a FILE_DESCRIPTION header");
    assert!(
        description.contains("DEGRADED"),
        "a FACETED_BREP export must say DEGRADED in the file header, got: {description}"
    );

    // Non-regression: a genuinely exact export keeps the exact header wording.
    let plain_box = kernel.create_box(100.0, 80.0, 50.0, "exact-box").expect("box");
    let box_state = kernel.get_solid(plain_box).expect("box state");
    let exact_step = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&box_state.solid);
    assert!(
        exact_step.contains("MANIFOLD_SOLID_BREP"),
        "the exact path must still write MANIFOLD_SOLID_BREP"
    );
    let exact_description = exact_step
        .lines()
        .find(|line| line.contains("FILE_DESCRIPTION"))
        .expect("header");
    assert!(
        !exact_description.contains("DEGRADED"),
        "an exact export must not be labelled DEGRADED, got: {exact_description}"
    );

    println!("S06 faceted header: {description}");
}
