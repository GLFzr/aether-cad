//! WP-K2: selector-backend alignment for the local selection work — the `WithinSphere` input
//! validation, plus cross-backend agreement for `WithinSphere` and for the new "extreme set"
//! default of `AxisExtreme` (register A10, second half).
//!
//! The DSL half of WP-K2 is pinned in `crates/aether-lang/tests/wp_k2_local_selectors.rs`; these
//! cases are the two-backend contract of the same selectors:
//!
//! * `within_sphere_rejects_degenerate_ball` — a zero/negative/NaN radius or a non-finite centre is
//!   a caller error on **both** backends (WP-K2 explicitly requires `radius <= 0 -> Err`; before
//!   this the analytic backend silently matched nothing and OCCT documented a negative radius as
//!   "an empty ball").
//! * `within_sphere_narrows_to_8_edges_on_both_backends` (with `--features occt`) — on a
//!   `100 x 80 x 50` plate with a `⌀24` through bore, `within_sphere([35, 20, 25], 60)` selects the
//!   same 8 edges on the analytic and the OCCT backend: six straight edges with identical midpoints
//!   plus the two `2π·12` bore rims (the OCCT rim length is the polyline arc length, contract D9.2,
//!   hence the 1e-3 relative tolerance there).
//! * `axis_extreme_extreme_set_selects_only_extreme_elements` — a plain box's `+Z` extreme set is
//!   the single top face / the four tied top edges; on the bored plate it is exactly the one top
//!   face. Explicit `top_k` keeps the old top-k meaning.
//! * `axis_extreme_extreme_set_matches_occt_backend` (with `--features occt`) — the same extreme
//!   sets on both backends.
//!
//! Commands:
//! `cargo test -j 1 -p aether-kernel --test wp_k2_selector` and
//! `cargo test -j 1 -p aether-kernel --features occt --test wp_k2_selector`.

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract as P,
    SemanticSelectorContract as Sel, TopologyDomain,
};
use aether_kernel::tessellator::HybridGeometryKernel;

const BOX: [f64; 3] = [100.0, 80.0, 50.0];
const BORE_RADIUS: f64 = 12.0;
/// `WithinSphere` sentinel used by the DSL for the 8-edge local selection.
const SPHERE_CENTER: [f64; 3] = [35.0, 20.0, 25.0];
#[cfg(feature = "occt")]
const SPHERE_RADIUS: f64 = 60.0;

fn rim_length() -> f64 {
    2.0 * std::f64::consts::PI * BORE_RADIUS
}

fn plate_with_bore<K: GeometryKernelTrait>(kernel: &K) -> u64 {
    let base = kernel.create_box(BOX[0], BOX[1], BOX[2], "plate").expect("create box");
    let bore = kernel
        .create_cylinder(BORE_RADIUS, 60.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore")
        .expect("create bore tool");
    kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("drill the through bore")
}

fn sel(domain: TopologyDomain, predicate: P) -> Sel {
    Sel { domain, predicate }
}

fn axis_extreme(domain: TopologyDomain, axis: [f64; 3], top_k: usize) -> Sel {
    sel(domain, P::AxisExtreme { axis, top_k })
}

#[cfg(feature = "occt")]
fn local_sphere(domain: TopologyDomain) -> Sel {
    sel(
        domain,
        P::WithinSphere {
            center: SPHERE_CENTER,
            radius_mm: SPHERE_RADIUS,
        },
    )
}

fn sorted_midpoints(points: &mut [[f64; 3]]) {
    points.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap()
            .then(a[1].partial_cmp(&b[1]).unwrap())
            .then(a[2].partial_cmp(&b[2]).unwrap())
    });
}

/// Edge midpoints of a selection, plus the count of closed `2π·12` rims that are not straight.
#[cfg(feature = "occt")]
fn selected_edges<K: GeometryKernelTrait>(kernel: &K, handle: u64, selector: &Sel) -> (Vec<[f64; 3]>, Vec<f64>) {
    let ids = kernel
        .query_selector(handle, selector)
        .unwrap_or_else(|error| panic!("selector query failed: {error}"));
    let metadata = kernel.edge_metadata(handle).expect("edge metadata");
    let mut straight = Vec::new();
    let mut rims = Vec::new();
    for id in ids {
        let edge = metadata
            .iter()
            .find(|edge| edge.edge_id == id)
            .unwrap_or_else(|| panic!("selected edge {id} is missing from edge_metadata"));
        if (edge.length_mm - rim_length()).abs() <= 1e-3 * rim_length() {
            rims.push(edge.length_mm);
        } else {
            straight.push(edge.midpoint_mm);
        }
    }
    sorted_midpoints(&mut straight);
    (straight, rims)
}

// ============================================================================
// `WithinSphere` parameter validation (both backends)
// ============================================================================

#[test]
fn within_sphere_rejects_degenerate_ball() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").expect("create box");
    for radius in [0.0_f64, -1.0, f64::NAN] {
        let error = kernel
            .query_selector(handle, &local_sphere_with(radius))
            .expect_err(&format!(
                "WithinSphere with radius_mm = {radius} must be a caller error (WP-K2: a \
                 zero/negative ball selects nothing and would silently behave like an empty selection)"
            ));
        assert!(
            error.contains("radius") || error.contains("WithinSphere"),
            "the error must name the degenerate radius, got: {error}"
        );
    }
    let non_finite_center = sel(
        TopologyDomain::Edges,
        P::WithinSphere {
            center: [f64::NAN, 0.0, 0.0],
            radius_mm: 10.0,
        },
    );
    let error = kernel
        .query_selector(handle, &non_finite_center)
        .expect_err("a non-finite WithinSphere centre must be a caller error");
    assert!(
        error.contains("center") || error.contains("WithinSphere"),
        "the error must name the centre, got: {error}"
    );

    // Control: a valid ball still decides (no false rejection). The box ring window is the
    // `(50, 40, 25)` / 60 mm ball from `convex_sphere_selection_is_the_local_fillet_window`.
    let selected = kernel
        .query_selector(handle, &box_ring_window())
        .expect("a positive radius is valid");
    assert_eq!(
        selected.len(),
        8,
        "control: the valid local sphere still selects the box ring"
    );
}

/// The 8-ring-edge window of a plain box: `within_sphere([50, 40, 25], 60)` (used as the positive
/// control of the degenerate-ball rejection).
fn box_ring_window() -> Sel {
    sel(
        TopologyDomain::Edges,
        P::WithinSphere {
            center: [50.0, 40.0, 25.0],
            radius_mm: 60.0,
        },
    )
}

fn local_sphere_with(radius_mm: f64) -> Sel {
    sel(
        TopologyDomain::Edges,
        P::WithinSphere {
            center: SPHERE_CENTER,
            radius_mm,
        },
    )
}

// ============================================================================
// `AxisExtreme`: the extreme set (A10 second half)
// ============================================================================

#[test]
fn axis_extreme_extreme_set_selects_only_extreme_elements() {
    let kernel = HybridGeometryKernel::new();
    let box_handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").expect("create box");

    // Faces: exactly one face sits at z = 50, so the extreme set is that one face.
    let top_faces = kernel
        .query_selector(box_handle, &axis_extreme(TopologyDomain::Faces, [0.0, 0.0, 1.0], 0))
        .expect("extreme-set face query");
    assert_eq!(
        top_faces.len(),
        1,
        "the box's +Z extreme set is the single top face, got {top_faces:?}"
    );
    let face_metadata = kernel.face_metadata(box_handle).expect("face metadata");
    let top = face_metadata
        .iter()
        .find(|face| face.face_id == top_faces[0])
        .expect("selected face in metadata");
    assert!(
        (top.centroid_mm[2] - 50.0).abs() <= 1e-9,
        "the extreme face is the z = 50 cap"
    );
    assert!(
        (top.area_mm2 - BOX[0] * BOX[1]).abs() <= 1e-6,
        "the top cap is 100 x 80"
    );

    // Edges: all four top edges tie at z = 50, so the extreme set keeps all four (the ubiquitous
    // `edges(convex && axis_max(+Z))` fillet idiom; it must not regress to one edge).
    let top_edges = kernel
        .query_selector(box_handle, &axis_extreme(TopologyDomain::Edges, [0.0, 0.0, 1.0], 0))
        .expect("extreme-set edge query");
    assert_eq!(
        top_edges.len(),
        4,
        "the box's +Z edge extreme set is the four tied top edges"
    );
    let edge_metadata = kernel.edge_metadata(box_handle).expect("edge metadata");
    for id in &top_edges {
        let edge = edge_metadata
            .iter()
            .find(|edge| edge.edge_id == *id)
            .expect("edge in metadata");
        assert!(
            (edge.midpoint_mm[2] - 50.0).abs() <= 1e-6,
            "extreme-set edge {id} has midpoint {:?}, not on the z = 50 top face",
            edge.midpoint_mm
        );
    }

    // Bored plate (register A10's own fixture): the extra bore rims/side faces must not leak into
    // the +Z extreme set — it is exactly the one top face.
    let plate = plate_with_bore(&kernel);
    let plate_top = kernel
        .query_selector(plate, &axis_extreme(TopologyDomain::Faces, [0.0, 0.0, 1.0], 0))
        .expect("plate extreme-set face query");
    assert_eq!(
        plate_top.len(),
        1,
        "faces(axis_max(+Z)) on the bored plate must be 1 top face (A10: top_k = 4 opened the top \
         face + 3 side faces), got {plate_top:?}"
    );

    // Explicit top_k keeps the documented top-k meaning: 4 faces = top + 3 sides (old behaviour,
    // now only reachable when the model says so).
    let explicit_four = kernel
        .query_selector(plate, &axis_extreme(TopologyDomain::Faces, [0.0, 0.0, 1.0], 4))
        .expect("explicit top_k query");
    assert_eq!(explicit_four.len(), 4, "explicit top_k = 4 is preserved");

    // The extreme set honours the tie tolerance, so an axis_min sentinel is the four bottom edges.
    let bottom_edges = kernel
        .query_selector(box_handle, &axis_extreme(TopologyDomain::Edges, [0.0, 0.0, -1.0], 0))
        .expect("axis_min extreme-set edge query");
    assert_eq!(
        bottom_edges.len(),
        4,
        "axis_min(+Z) extreme set is the four bottom edges"
    );
}

#[test]
fn convex_sphere_selection_is_the_local_fillet_window() {
    // The WP-K2 8-edge local window on a plain box: `edges(convex && within_sphere(...))` selects
    // the top and bottom ring edges (the vertical edges are 64.03 mm from the centre, the ring
    // edges 47.17/55.90 mm), i.e. the exact window the DSL test fillets.
    let kernel = HybridGeometryKernel::new();
    let box_handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").expect("create box");
    let selector = sel(
        TopologyDomain::Edges,
        P::And(vec![
            P::EdgeConvexity(EdgeConvexityTag::Convex),
            P::WithinSphere {
                center: [50.0, 40.0, 25.0],
                radius_mm: 60.0,
            },
        ]),
    );
    let ids = kernel
        .query_selector(box_handle, &selector)
        .expect("box local window query");
    let metadata = kernel.edge_metadata(box_handle).expect("edge metadata");
    assert_eq!(
        ids.len(),
        8,
        "the 8 ring edges of the box are all selected, got {ids:?}"
    );
    let mut straight: Vec<[f64; 3]> = Vec::new();
    for id in ids {
        let edge = metadata
            .iter()
            .find(|edge| edge.edge_id == id)
            .expect("edge in metadata");
        assert!(
            (edge.length_mm - rim_length()).abs() > 1e-6,
            "a plain box has no curved edge; edge {id} has the rim length {}",
            edge.length_mm
        );
        straight.push(edge.midpoint_mm);
    }
    let mut expected = vec![
        [50.0, 0.0, 0.0],
        [50.0, 80.0, 0.0],
        [50.0, 0.0, 50.0],
        [50.0, 80.0, 50.0],
        [0.0, 40.0, 0.0],
        [100.0, 40.0, 0.0],
        [0.0, 40.0, 50.0],
        [100.0, 40.0, 50.0],
    ];
    sorted_midpoints(&mut expected);
    sorted_midpoints(&mut straight);
    for (actual, expected) in straight.iter().zip(expected.iter()) {
        for axis in 0..3 {
            assert!(
                (actual[axis] - expected[axis]).abs() <= 1e-6,
                "selected ring edge {actual:?} differs from the fixture's {expected:?}"
            );
        }
    }
}

// ============================================================================
// Cross-backend agreement (needs the occt feature)
// ============================================================================

#[cfg(feature = "occt")]
mod occt_backend {
    use super::*;
    use aether_kernel_occt::OcctKernel;

    /// WP-K2 criterion `within_sphere_narrows_to_8_edges`: the same curve-free + rim selection on
    /// both backends. The six straight midpoints must agree exactly; the two closed rims can only be
    /// compared by length because OCCT's D9.2 edge length is the tessellated arc length (1e-4
    /// relative here), not the analytic `2πr`.
    #[test]
    fn within_sphere_narrows_to_8_edges_on_both_backends() {
        let analytic = HybridGeometryKernel::new();
        let occt = OcctKernel::new();
        let a_plate = plate_with_bore(&analytic);
        let o_plate = plate_with_bore(&occt);
        assert_eq!(
            analytic.edge_metadata(a_plate).unwrap().len(),
            15,
            "analytic fixture: 15 edges"
        );
        assert_eq!(occt.edge_metadata(o_plate).unwrap().len(), 15, "OCCT fixture: 15 edges");

        let selector = local_sphere(TopologyDomain::Edges);
        let (a_straight, a_rims) = selected_edges(&analytic, a_plate, &selector);
        let (o_straight, o_rims) = selected_edges(&occt, o_plate, &selector);

        assert_eq!(
            a_straight.len() + a_rims.len(),
            8,
            "analytic within_sphere([{SPHERE_CENTER:?}], {SPHERE_RADIUS}) must select 8 of the 15 \
             plate edges"
        );
        assert_eq!(
            o_straight.len() + o_rims.len(),
            8,
            "the OCCT backend must select the same 8 edges"
        );
        assert_eq!(a_rims.len(), 2, "analytic selection contains both closed bore rims");
        assert_eq!(o_rims.len(), 2, "OCCT selection contains both closed bore rims");
        assert_eq!(
            a_straight.len(),
            6,
            "analytic selection contains the six straight edges"
        );
        assert_eq!(o_straight.len(), 6, "OCCT selection contains the six straight edges");
        for (side, rims) in [("analytic", &a_rims), ("occt", &o_rims)] {
            for length in rims {
                assert!(
                    (length - rim_length()).abs() <= 1e-3 * rim_length(),
                    "{side} rim length {length} is not 2π·12 = {} within 0.1% (OCCT D9.2 length is \
                     the tessellated arc length)",
                    rim_length()
                );
            }
        }
        let mut a_straight = a_straight;
        let mut o_straight = o_straight;
        sorted_midpoints(&mut a_straight);
        sorted_midpoints(&mut o_straight);
        // Expected straight midpoints, derived from the fixture (not from either backend).
        let mut expected = vec![
            [0.0, 0.0, 25.0],
            [0.0, 40.0, 0.0],
            [0.0, 40.0, 50.0],
            [50.0, 0.0, 0.0],
            [50.0, 0.0, 50.0],
            [62.0, 40.0, 25.0],
        ];
        sorted_midpoints(&mut expected);
        for (backend, straight) in [("analytic", &a_straight), ("occt", &o_straight)] {
            assert_eq!(straight.len(), expected.len(), "{backend}: six straight edges expected");
            for (actual, expected) in straight.iter().zip(expected.iter()) {
                for axis in 0..3 {
                    assert!(
                        (actual[axis] - expected[axis]).abs() <= 1e-6,
                        "{backend}: straight selected edge midpoint {actual:?} differs from the \
                         fixture's {expected:?}"
                    );
                }
            }
        }
    }

    /// A10 second half across backends: the sentinel extreme set is the one top face and the four
    /// tied top edges on both backends; explicit `top_k = 4` still returns the old four faces.
    #[test]
    fn axis_extreme_extreme_set_matches_occt_backend() {
        let analytic = HybridGeometryKernel::new();
        let occt = OcctKernel::new();
        let a_box = analytic
            .create_box(BOX[0], BOX[1], BOX[2], "box")
            .expect("analytic box");
        let o_box = occt.create_box(BOX[0], BOX[1], BOX[2], "box").expect("OCCT box");

        for axis in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
            let selector = axis_extreme(TopologyDomain::Faces, axis, 0);
            let a = analytic.query_selector(a_box, &selector).expect("analytic faces");
            let o = occt.query_selector(o_box, &selector).expect("OCCT faces");
            assert_eq!(
                a.len(),
                1,
                "analytic faces(axis {axis:?}) extreme set is the single cap"
            );
            assert_eq!(o.len(), 1, "OCCT faces(axis {axis:?}) extreme set is the single cap");
            assert_eq!(a.len(), o.len(), "both backends must agree on the extreme-set size");
            let a_area = analytic
                .face_metadata(a_box)
                .unwrap()
                .into_iter()
                .find(|face| face.face_id == a[0])
                .unwrap()
                .area_mm2;
            let o_area = occt
                .face_metadata(o_box)
                .unwrap()
                .into_iter()
                .find(|face| face.face_id == o[0])
                .unwrap()
                .area_mm2;
            assert!(
                (a_area - o_area).abs() <= 1e-6 * a_area,
                "extreme cap areas differ: analytic {a_area}, OCCT {o_area}"
            );
        }

        let edge_selector = axis_extreme(TopologyDomain::Edges, [0.0, 0.0, 1.0], 0);
        let a = analytic.query_selector(a_box, &edge_selector).expect("analytic edges");
        let o = occt.query_selector(o_box, &edge_selector).expect("OCCT edges");
        assert_eq!(a.len(), 4, "analytic extreme set is the four tied top edges");
        assert_eq!(o.len(), 4, "OCCT extreme set is the four tied top edges");

        // The bored plate fixture (register A10's own case) must agree as well.
        let a_plate = plate_with_bore(&analytic);
        let o_plate = plate_with_bore(&occt);
        let plate_selector = axis_extreme(TopologyDomain::Faces, [0.0, 0.0, 1.0], 0);
        let a = analytic
            .query_selector(a_plate, &plate_selector)
            .expect("analytic plate faces");
        let o = occt.query_selector(o_plate, &plate_selector).expect("OCCT plate faces");
        assert_eq!(a.len(), 1, "analytic bored plate: 1 extreme face (A10)");
        assert_eq!(o.len(), 1, "OCCT bored plate: 1 extreme face (A10)");
        let explicit = axis_extreme(TopologyDomain::Faces, [0.0, 0.0, 1.0], 4);
        assert_eq!(
            analytic.query_selector(a_plate, &explicit).unwrap().len(),
            4,
            "explicit top_k = 4 analytic behaviour is preserved"
        );
        assert_eq!(
            occt.query_selector(o_plate, &explicit).unwrap().len(),
            4,
            "explicit top_k = 4 OCCT behaviour is preserved"
        );
    }

    /// OCCT half of the `WithinSphere` input validation (the analytic half is unconditional above).
    #[test]
    fn within_sphere_rejects_degenerate_ball_on_occt_backend() {
        let occt = OcctKernel::new();
        let handle = occt.create_box(BOX[0], BOX[1], BOX[2], "box").expect("create box");
        for radius in [0.0_f64, -1.0, f64::NAN] {
            let error = occt
                .query_selector(handle, &local_sphere_with(radius))
                .expect_err(&format!(
                    "OCCT WithinSphere with radius_mm = {radius} must be a caller error (WP-K2)"
                ));
            assert!(
                error.contains("radius") || error.contains("WithinSphere"),
                "the OCCT error must name the degenerate radius, got: {error}"
            );
        }
        let non_finite_center = sel(
            TopologyDomain::Edges,
            P::WithinSphere {
                center: [f64::INFINITY, 0.0, 0.0],
                radius_mm: 10.0,
            },
        );
        let error = occt
            .query_selector(handle, &non_finite_center)
            .expect_err("a non-finite WithinSphere centre must be a caller error on OCCT too");
        assert!(
            error.contains("center") || error.contains("WithinSphere"),
            "the OCCT error must name the centre, got: {error}"
        );
        // Control: the same valid selection as the analytic backend (8 ring edges of the box).
        assert_eq!(
            occt.query_selector(handle, &box_ring_window())
                .expect("valid local sphere on OCCT")
                .len(),
            8
        );
    }
}
