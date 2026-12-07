//! WP-K1: D7.7 **v3 revision** wiring on the OCCT backend (register R05).
//!
//! These cases are local to the OCCT crate so the contract's two edge classes can be pinned without
//! the analytic backend in the loop:
//!
//! * `closed_circular_edges_are_false_not_error` — a valid curved edge (a closed circular rim) has
//!   no single direction, which is a **decidable** `false`, not an `Err`. Before D7.7/v3 one rim
//!   aborted the whole selector query (`register.json` R05), which is what made `parallel(+Z)` on
//!   a part with a through hole fail in OCCT mode.
//! * `degenerate_edge_still_errs` — the degenerate class is unchanged: a zero-length edge (OCCT
//!   represents a sphere pole / cone apex as an edge collapsed to a point, with zero end tangents)
//!   is still an `Err`; silently dropping it would hide a modelling defect.
//!
//! The cross-backend agreement checks live in `aether-kernel/tests/wp_k1_selector.rs` (they need
//! both kernels in one test process).
#![cfg(feature = "occt")]

use aether_contracts::{SemanticPredicateContract as P, SemanticSelectorContract as Sel, TopologyDomain};
use aether_kernel_occt::selector::resolve_edges;
use cadrum::{DVec3, Solid};

const TOL_DEG: f64 = 0.5;

fn edge_parallel(axis: [f64; 3]) -> Sel {
    Sel {
        domain: TopologyDomain::Edges,
        predicate: P::EdgeParallel {
            axis,
            angle_tol_deg: TOL_DEG,
        },
    }
}

/// D7.7 (v3): a closed circular edge is `Ok(false)`, so an axial query on a cylinder only selects
/// the straight seam edge and a query no straight edge satisfies reports the documented empty
/// selection (D15.5) instead of a "curved edge" error.
#[test]
fn closed_circular_edges_are_false_not_error() {
    // A cylinder has 3 edges: 2 closed circular rims (no single direction) + 1 straight seam line.
    let cylinder = Solid::cylinder(12.0, DVec3::new(0.0, 0.0, 50.0));

    let z_parallel = resolve_edges(&cylinder, &edge_parallel([0.0, 0.0, 1.0]))
        .expect("a closed circular rim is Ok(false) — never Err (contract D7.7/v3, register R05)");
    assert_eq!(
        z_parallel.len(),
        1,
        "only the axial seam is a Z-parallel straight line; the two rims are non-straight, got {z_parallel:?}"
    );

    // No straight edge runs along X: the rims must answer `false`, so the only error left is the
    // documented empty-selection error (contract D15.5), not an "edge is curved" error.
    let error = resolve_edges(&cylinder, &edge_parallel([1.0, 0.0, 0.0]))
        .expect_err("an empty selection is an error (contract D15.5)");
    assert!(
        error.contains("no edges"),
        "the rims must be decided as false, so the remaining error is the empty selection, got: {error}"
    );
    assert!(
        !error.contains("curved"),
        "a valid curved edge must not be reported as an undecidable error (contract D7.7/v3), got: {error}"
    );
}

/// D7.7 (v3): a zero-length edge still errs. A sphere carries two pole "edges" collapsed to a
/// point: zero chord, zero end tangents and zero curve length — the degenerate class, which must
/// not be confused with the curved class and must not be silently excluded.
#[test]
fn degenerate_edge_still_errs() {
    let sphere = Solid::sphere(10.0);
    let error = resolve_edges(&sphere, &edge_parallel([0.0, 0.0, 1.0])).expect_err(
        "contract D7.7/v3: a zero-length edge has no direction and is invalid geometry, so EdgeParallel must Err",
    );
    assert!(
        error.contains("zero length"),
        "the Err must be the degenerate-edge error (zero length), got: {error}"
    );
    assert!(
        !error.to_ascii_lowercase().contains("curved"),
        "a zero-length edge is degenerate, not merely curved — the two classes must stay distinct, got: {error}"
    );

    // Same class at a cone apex (OCCT also represents the apex as a degenerate edge).
    let cone = Solid::cone(12.0, 0.0, DVec3::new(0.0, 0.0, 50.0));
    let cone_error = resolve_edges(&cone, &edge_parallel([0.0, 0.0, 1.0]))
        .expect_err("the cone apex edge is degenerate, so the query must Err");
    assert!(
        cone_error.contains("zero length"),
        "the cone apex must be reported as a zero-length (degenerate) edge, got: {cone_error}"
    );
}
