//! Semantic-selector semantics on the OCCT backend (contract D7).
//!
//! All 12 `SemanticPredicateContract` variants are exercised: the 11 implemented ones get positive
//! and negative cases, `FromFeature` must fail with a message that contains both `FromFeature` and
//! `not supported`, and the whole `Vertices` domain must fail. `EdgeConvexity` is derived with a
//! two-sided `Solid::contains` probe (contract D7.5 decision (b), errata #7): this file pins the box case
//! (12 convex, 0 concave), a real L-shaped union with a reflex edge, and a seam edge that must be
//! classified `SmoothTangent` instead of aborting the query.
//! The geometry is the same `100 x 80 x 50` box `tests/primitives.rs` uses, so the expected numbers
//! are analytic, not "whatever OCCT returned": face areas are 8000 (Z caps), 5000 (Y sides) and
//! 4000 (X sides); the 12 edges are 4 x 100 (X), 4 x 80 (Y) and 4 x 50 (Z); face centroids are the
//! arithmetic centres of those rectangles.
//!
//! The "top-left edge" used throughout is the Y-parallel edge at `x = 0, z = 50`; its midpoint is
//! `(0, 40, 50)`. Note that the handover document's §7.3 example
//! `And(EdgeParallel(0,1,0), WithinSphere([50,40,50], 60))` is **not** unique here: both Y-parallel
//! top edges are 50 mm from `(50,40,50)`, so it selects two edges. The selector used below narrows
//! the sphere to radius 10 around `(0, 40, 50)`, which selects exactly one; see
//! [`the_handover_example_selects_two_edges_and_the_narrowed_one_selects_one`].
#![cfg(feature = "occt")]

use aether_contracts::{
    EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract as P, SemanticSelectorContract as Sel,
    SurfaceTypeTag, TopologyDomain,
};
use aether_kernel_occt::selector::{probe_edge_convexity, resolve_edges};
use aether_kernel_occt::topology::EdgeIndex;
use aether_kernel_occt::OcctKernel;
use cadrum::{DVec3, Edge, Solid, Tessellation};

const BOX: [f64; 3] = [100.0, 80.0, 50.0];
/// Angular tolerance used by the `EdgeParallel` cases (degrees).
const TOL_DEG: f64 = 0.5;
/// Positional tolerance for analytic points on this box, in mm.
const POS_TOL: f64 = 1e-9;
/// Length tolerance for an edge, in mm (contract: 80 +/- 1e-6).
const LEN_TOL: f64 = 1e-6;

fn sel(domain: TopologyDomain, predicate: P) -> Sel {
    Sel { domain, predicate }
}

fn box_kernel() -> (OcctKernel, u64) {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").unwrap();
    (kernel, handle)
}

fn cylinder_kernel() -> (OcctKernel, u64) {
    let kernel = OcctKernel::new();
    let handle = kernel
        .create_cylinder(12.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl")
        .unwrap();
    (kernel, handle)
}

/// A standalone `cadrum::Solid` for the `resolve_edges` cases (it needs `&Solid`, not a handle).
fn box_solid() -> Solid {
    Solid::cube(DVec3::ZERO, DVec3::new(BOX[0], BOX[1], BOX[2]))
}

/// An L-shaped prism built by a plain cadrum union (T2's `boolean_op` is not merged into this
/// worktree, so the test unions two cubes directly): the union of
/// `[0,100] x [0,20] x [0,20]` and `[0,20] x [0,100] x [0,20]`.
///
/// Its XY cross-section is the polygon `(0,0) (100,0) (100,20) (20,20) (20,100) (0,100)`; the only
/// reflex (concave) vertex is `(20,20)`, so the prism's only truly concave edge is the vertical edge
/// at `(20,20)` with length 20. Volume = (100*20 + 20*80) * 20 = 72,000 mm³.
fn l_shape_solid() -> Solid {
    let first = Solid::cube(DVec3::ZERO, DVec3::new(100.0, 20.0, 20.0));
    let second = Solid::cube(DVec3::ZERO, DVec3::new(20.0, 100.0, 20.0));
    let mut parts = Solid::boolean([&first, &second], [1, 0, 2, 0])
        .build_vec()
        .expect("the two overlapping cubes must union successfully");
    assert_eq!(parts.len(), 1, "the L union must be a single solid");
    parts.pop().expect("length checked immediately above")
}

fn edge_by_id(solid: &Solid, id: u64) -> &Edge {
    solid
        .iter_edge()
        .find(|edge| edge.id() == id)
        .unwrap_or_else(|| panic!("edge {id:#x} is not part of this solid"))
}

/// `resolve_edges` refuses an empty result (contract D15.5); for set arithmetic the tests want the
/// empty set back, but any *other* error must still fail loudly.
fn resolve_or_empty(solid: &Solid, tag: EdgeConvexityTag) -> Vec<u64> {
    let selector = sel(TopologyDomain::Edges, P::EdgeConvexity(tag));
    match resolve_edges(solid, &selector) {
        Ok(ids) => ids,
        Err(error) if error.contains("no edges") => Vec::new(),
        Err(error) => panic!("EdgeConvexity({tag:?}) failed on a solid whose edges all have two faces: {error}"),
    }
}

/// `And(EdgeParallel(+Y), WithinSphere((0,40,50), r=10))`: exactly the top-left 80 mm edge.
fn top_left_edge_selector() -> Sel {
    sel(
        TopologyDomain::Edges,
        P::And(vec![
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
            P::WithinSphere {
                center: [0.0, 40.0, 50.0],
                radius_mm: 10.0,
            },
        ]),
    )
}

fn query(kernel: &OcctKernel, handle: u64, domain: TopologyDomain, predicate: P) -> Result<Vec<u32>, String> {
    kernel.query_selector(handle, &sel(domain, predicate))
}

fn query_all(kernel: &OcctKernel, handle: u64, domain: TopologyDomain) -> Vec<u32> {
    // `Or([])` is false everywhere, so `Not(Or([]))` is the domain's full set.
    query(kernel, handle, domain, P::Not(Box::new(P::Or(Vec::new())))).unwrap()
}

/// Length of an edge from its tessellated polyline (cadrum has no `Edge::length()`).
fn polyline_length(edge: &cadrum::Edge) -> f64 {
    let points = edge.approximation_segments(Tessellation::default());
    let mut length = 0.0_f64;
    for pair in points.windows(2) {
        length += (pair[1] - pair[0]).length();
    }
    if points.len() > 2 {
        // A periodic edge (circle) may omit its closing vertex.
        let closing = (points[0] - points[points.len() - 1]).length();
        if closing > 0.0 {
            length += closing;
        }
    }
    length
}

/// The two endpoints as an order-independent pair, compared with [`POS_TOL`].
fn assert_endpoints_unordered(a: DVec3, b: DVec3, expected: [[f64; 3]; 2]) {
    let mut got = [[a.x, a.y, a.z], [b.x, b.y, b.z]];
    let mut want = expected;
    got.sort_by(|lhs, rhs| lhs.partial_cmp(rhs).unwrap());
    want.sort_by(|lhs, rhs| lhs.partial_cmp(rhs).unwrap());
    for (index, expected_point) in want.iter().enumerate() {
        for axis in 0..3 {
            assert!(
                (got[index][axis] - expected_point[axis]).abs() <= POS_TOL,
                "endpoint {index} coordinate {axis}: got {:.12}, expected {:.12}",
                got[index][axis],
                expected_point[axis]
            );
        }
    }
}

#[test]
fn dense_ids_are_one_based_and_match_the_edge_index() {
    // Contract D7.3: the u32 space is dense, 1-based and follows `iter_face()` / `iter_edge()`.
    let (kernel, handle) = box_kernel();
    assert_eq!(
        query_all(&kernel, handle, TopologyDomain::Faces),
        vec![1u32, 2, 3, 4, 5, 6]
    );
    assert_eq!(
        query_all(&kernel, handle, TopologyDomain::Edges),
        (1..=12u32).collect::<Vec<u32>>()
    );

    // T1's `EdgeIndex` owns that same mapping; `resolve_edges` returns the u64 ids in that order.
    let solid = box_solid();
    let index = EdgeIndex::from_solid(&solid).unwrap();
    assert_eq!(index.len(), 12);
    let all_edges = sel(TopologyDomain::Edges, P::Not(Box::new(P::Or(Vec::new()))));
    let resolved = resolve_edges(&solid, &all_edges).unwrap();
    assert_eq!(resolved, index.ids().to_vec());
    for (position, dense_id) in query_all(&kernel, handle, TopologyDomain::Edges).iter().enumerate() {
        assert_eq!(index.u32_to_id(*dense_id), Some(resolved[position]));
    }
}

#[test]
fn normal_parallel_selects_only_faces_whose_plane_matches_the_direction() {
    let (kernel, handle) = box_kernel();
    let up = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 1.0,
            bidirectional: false,
        },
    )
    .unwrap();
    assert_eq!(
        up.len(),
        1,
        "only the +Z cap has an outward normal along +Z; got {up:?}"
    );

    // `bidirectional` also accepts the opposite face: a box has exactly two Z-normal faces.
    let both = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 1.0,
            bidirectional: true,
        },
    )
    .unwrap();
    assert_eq!(
        both.len(),
        2,
        "bidirectional +Z must match the top and bottom caps; got {both:?}"
    );

    // Positive-but-different axis: exactly the +X side (the -X side is 180 deg away).
    let right = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::NormalParallel {
            dir: [1.0, 0.0, 0.0],
            angle_tol_deg: 1.0,
            bidirectional: false,
        },
    )
    .unwrap();
    assert_eq!(right.len(), 1);

    // Negative: no face normal is within 1 deg of the (1,1,0) diagonal.
    let none = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::NormalParallel {
            dir: [1.0, 1.0, 0.0],
            angle_tol_deg: 1.0,
            bidirectional: false,
        },
    )
    .unwrap();
    assert!(none.is_empty(), "(1,1,0) is 45 deg from every box normal; got {none:?}");
}

#[test]
fn normal_parallel_on_a_curved_face_is_an_error_not_false() {
    let (kernel, handle) = cylinder_kernel();
    let result = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::NormalParallel {
            dir: [0.0, 0.0, 1.0],
            angle_tol_deg: 1.0,
            bidirectional: false,
        },
    );
    let error =
        result.expect_err("the lateral face of a cylinder has no single normal; contract D7.4 requires Err, not false");
    assert!(
        error.contains("NormalParallel"),
        "the error must name the predicate: {error}"
    );
    assert!(
        error.contains("curved") || error.contains("Plane"),
        "the error must explain the curved-face limitation: {error}"
    );
}

#[test]
fn axis_extreme_takes_the_top_k_elements_along_the_axis() {
    // Faces: the single highest face is the z = 50 cap. Proving *which* face was picked without
    // T2m's face metadata: ask for the edges adjacent to that face and check their z coordinate.
    let (kernel, handle) = box_kernel();
    let top_face = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::AxisExtreme {
            axis: [0.0, 0.0, 1.0],
            top_k: 1,
        },
    )
    .unwrap();
    assert_eq!(top_face.len(), 1, "exactly one highest face exists; got {top_face:?}");
    let top_face_selector = sel(
        TopologyDomain::Faces,
        P::AxisExtreme {
            axis: [0.0, 0.0, 1.0],
            top_k: 1,
        },
    );
    let top_edges = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::AdjacentToFaces(Box::new(top_face_selector)),
    )
    .unwrap();
    assert_eq!(
        top_edges.len(),
        4,
        "the z = 50 cap is bounded by 4 edges; got {top_edges:?}"
    );
    let solid = box_solid();
    let top_ids = resolve_edges(
        &solid,
        &sel(
            TopologyDomain::Edges,
            P::AdjacentToFaces(Box::new(sel(
                TopologyDomain::Faces,
                P::AxisExtreme {
                    axis: [0.0, 0.0, 1.0],
                    top_k: 1,
                },
            ))),
        ),
    )
    .unwrap();
    assert_eq!(top_ids.len(), 4);
    for edge in solid.iter_edge() {
        if !top_ids.contains(&edge.id()) {
            continue;
        }
        for point in [edge.start_point(), edge.end_point()] {
            assert!(
                (point.z - 50.0).abs() <= POS_TOL,
                "the top face's boundary edges must lie at z = 50, got {point:?}"
            );
        }
    }

    // Edges: the 4 highest edges are the z = 50 rim; a reversed axis gives the disjoint z = 0 rim.
    let highest = resolve_edges(
        &solid,
        &sel(
            TopologyDomain::Edges,
            P::AxisExtreme {
                axis: [0.0, 0.0, 1.0],
                top_k: 4,
            },
        ),
    )
    .unwrap();
    assert_eq!(highest.len(), 4);
    let lowest = resolve_edges(
        &solid,
        &sel(
            TopologyDomain::Edges,
            P::AxisExtreme {
                axis: [0.0, 0.0, -1.0],
                top_k: 4,
            },
        ),
    )
    .unwrap();
    assert_eq!(lowest.len(), 4);
    assert!(
        highest.iter().all(|id| !lowest.contains(id)),
        "the +Z and -Z extremes must be disjoint edge sets"
    );
    for edge in solid.iter_edge() {
        if highest.contains(&edge.id()) {
            for point in [edge.start_point(), edge.end_point()] {
                assert!(
                    (point.z - 50.0).abs() <= POS_TOL,
                    "expected a z = 50 edge, got {point:?}"
                );
            }
        }
        if lowest.contains(&edge.id()) {
            for point in [edge.start_point(), edge.end_point()] {
                assert!((point.z - 0.0).abs() <= POS_TOL, "expected a z = 0 edge, got {point:?}");
            }
        }
    }

    // top_k larger than the element count returns every element, not an error.
    let everything = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::AxisExtreme {
            axis: [0.0, 0.0, 1.0],
            top_k: 99,
        },
    )
    .unwrap();
    assert_eq!(everything.len(), 6);
}

#[test]
fn within_sphere_uses_the_representative_point_of_faces_and_edges() {
    let (kernel, handle) = box_kernel();

    // Faces: the area-weighted centroid of the z = 50 cap is exactly (50, 40, 50).
    let at_top_centre = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::WithinSphere {
            center: [50.0, 40.0, 50.0],
            radius_mm: 10.0,
        },
    )
    .unwrap();
    assert_eq!(
        at_top_centre.len(),
        1,
        "only the top cap centroid sits there; got {at_top_centre:?}"
    );

    // Negative: every face centroid is at least 25 mm from the box centre.
    let at_box_centre = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::WithinSphere {
            center: [50.0, 40.0, 25.0],
            radius_mm: 10.0,
        },
    )
    .unwrap();
    assert!(
        at_box_centre.is_empty(),
        "no face centroid is that close; got {at_box_centre:?}"
    );

    // Edges: the representative point is the edge midpoint, so exactly the top-left 80 mm edge
    // has its midpoint at (0, 40, 50). The other Y-parallel top edge sits at x = 100 (100 mm away).
    let solid = box_solid();
    let near_top_left = resolve_edges(
        &solid,
        &sel(
            TopologyDomain::Edges,
            P::WithinSphere {
                center: [0.0, 40.0, 50.0],
                radius_mm: 10.0,
            },
        ),
    )
    .unwrap();
    assert_eq!(
        near_top_left.len(),
        1,
        "only one edge midpoint is within 10 mm of (0,40,50)"
    );
    assert_eq!(
        near_top_left,
        resolve_edges(&solid, &top_left_edge_selector()).unwrap(),
        "WithinSphere(edges) must agree with the composed top-left selector"
    );
}

#[test]
fn surface_kind_maps_the_analytic_surfaces_one_to_one() {
    let (kernel, handle) = box_kernel();
    assert_eq!(
        query(
            &kernel,
            handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::Plane)
        )
        .unwrap()
        .len(),
        6
    );
    assert!(
        query(
            &kernel,
            handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::Cylinder)
        )
        .unwrap()
        .is_empty(),
        "a box has no cylindrical face"
    );
    assert_eq!(
        query(
            &kernel,
            handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::Any)
        )
        .unwrap()
        .len(),
        6,
        "Any must not filter"
    );

    let (cylinder, cylinder_handle) = cylinder_kernel();
    assert_eq!(
        query(
            &cylinder,
            cylinder_handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::Cylinder)
        )
        .unwrap()
        .len(),
        1,
        "the lateral face is the cylinder's only cylindrical face"
    );
    assert_eq!(
        query(
            &cylinder,
            cylinder_handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::Plane)
        )
        .unwrap()
        .len(),
        2,
        "the two caps are planes"
    );
    assert_eq!(
        query(
            &cylinder,
            cylinder_handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::Any)
        )
        .unwrap()
        .len(),
        3
    );
    assert!(
        query(
            &cylinder,
            cylinder_handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::Sphere)
        )
        .unwrap()
        .is_empty(),
        "neither primitive carries a spherical face"
    );
    assert!(
        query(
            &kernel,
            handle,
            TopologyDomain::Faces,
            P::SurfaceKind(SurfaceTypeTag::NurbsFreeform)
        )
        .unwrap()
        .is_empty(),
        "all six box faces are analytic planes, so the NURBS bucket is empty"
    );
}

#[test]
fn edge_parallel_selects_only_edges_running_along_the_axis() {
    let (kernel, handle) = box_kernel();
    let solid = box_solid();

    let y_parallel = resolve_edges(
        &solid,
        &sel(
            TopologyDomain::Edges,
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
        ),
    )
    .unwrap();
    assert_eq!(
        y_parallel.len(),
        4,
        "the box has 4 Y-parallel edges; got {} ids",
        y_parallel.len()
    );
    for edge in solid.iter_edge() {
        if !y_parallel.contains(&edge.id()) {
            continue;
        }
        let (start, end) = (edge.start_point(), edge.end_point());
        assert!((start.x - end.x).abs() <= POS_TOL && (start.z - end.z).abs() <= POS_TOL);
        assert!(
            (polyline_length(edge) - BOX[1]).abs() <= LEN_TOL,
            "a Y-parallel box edge is 80 mm long"
        );
    }

    // Negative: no edge runs along the (1,1,1) diagonal.
    let diagonal = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeParallel {
            axis: [1.0, 1.0, 1.0],
            angle_tol_deg: TOL_DEG,
        },
    )
    .unwrap();
    assert!(
        diagonal.is_empty(),
        "no box edge is parallel to (1,1,1); got {diagonal:?}"
    );
}

#[test]
fn edge_parallel_on_a_circular_edge_is_an_error_not_false() {
    // Historical test name kept for traceability: contract D7.7 **v3 revision** flipped the expected
    // answer. A valid closed circular edge has no single direction, which is a *decidable* `false`
    // — the old `Err` made one rim abort a whole selector query (register R05; the v3 revision in
    // `T15.0b_contract.md` supersedes the v2 sentence this test used to pin). The zero-length case
    // still errs: see `tests/wp_k1_selector.rs::degenerate_edge_still_errs`.
    // Case-change record: docs/evidence/gate_s/case_change_records/WP-K1.json.
    let (kernel, handle) = cylinder_kernel();
    let selected = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeParallel {
            axis: [0.0, 0.0, 1.0],
            angle_tol_deg: TOL_DEG,
        },
    )
    .expect("a circular edge is NonStraight, i.e. Ok(false) — contract D7.7/v3 must not Err");
    assert_eq!(
        selected.len(),
        1,
        "the cylinder's only Z-parallel straight edge is the axial seam; its two rim circles are \
         NonStraight and must not be selected. got {selected:?}"
    );

    // The curved class really answers `false` (decidable) rather than "undecidable": a direction no
    // straight edge runs along selects nothing and the rims do not abort the query.
    let none = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeParallel {
            axis: [1.0, 0.0, 0.0],
            angle_tol_deg: TOL_DEG,
        },
    )
    .expect("the rims answer Ok(false), so the query succeeds with an empty selection");
    assert!(none.is_empty(), "no cylinder edge runs along +X; got {none:?}");
}

#[test]
fn edge_convexity_classifies_a_box_as_twelve_convex_edges() {
    let (kernel, handle) = box_kernel();
    let all = query_all(&kernel, handle, TopologyDomain::Edges);
    let convex = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::Convex),
    )
    .unwrap();
    assert_eq!(convex, all, "every edge of a convex box is convex; got {convex:?}");
    assert_eq!(convex.len(), 12);

    let concave = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::Concave),
    )
    .unwrap();
    assert!(concave.is_empty(), "a box has no reflex edge; got {concave:?}");

    let smooth = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::SmoothTangent),
    )
    .unwrap();
    assert!(smooth.is_empty(), "a box has no tangent edge; got {smooth:?}");

    // `Any` never filters and needs no adjacency.
    let any = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::Any),
    )
    .unwrap();
    assert_eq!(any, all, "Any must not filter");
    eprintln!(
        "box: edges={} convex={} concave={} smooth={}",
        all.len(),
        convex.len(),
        concave.len(),
        smooth.len()
    );

    // Raw probe inputs for one box edge (also printed for docs/evidence/T4.log with --nocapture).
    let solid = box_solid();
    let first = solid.iter_edge().next().expect("a box has edges");
    let probe = probe_edge_convexity(&solid, first.id()).expect("box edges have two adjacent planar faces");
    eprintln!("box edge probe: {probe:?}");
    assert_eq!(probe.measured, Some(EdgeConvexityTag::Convex));
    assert_eq!(
        probe.plus_inside,
        Some(false),
        "convex edge: the +ε probe must be outside"
    );
    assert_eq!(
        probe.minus_inside,
        Some(false),
        "convex edge: the −ε probe must be outside"
    );
    assert!(
        (probe.epsilon_mm - 1e-2).abs() <= 1e-12,
        "ε is clamped to its 1e-2 mm upper bound on this 70-100 mm fixture, got {}",
        probe.epsilon_mm
    );
}

#[test]
fn concave_edges_of_an_l_shape_are_detected_and_filletable() {
    let solid = l_shape_solid();
    let all_edges = solid.iter_edge().count();
    let convex = resolve_or_empty(&solid, EdgeConvexityTag::Convex);
    let concave = resolve_or_empty(&solid, EdgeConvexityTag::Concave);
    let smooth = resolve_or_empty(&solid, EdgeConvexityTag::SmoothTangent);

    assert!(
        !concave.is_empty(),
        "the L-shape has one reflex inner corner, so there must be a concave edge; convex={convex:?} smooth={smooth:?}"
    );
    assert!(
        concave.iter().all(|id| !convex.contains(id)),
        "the convex and concave edge sets must be disjoint"
    );
    assert!(concave.iter().all(|id| !smooth.contains(id)));
    assert_eq!(
        convex.len() + concave.len() + smooth.len(),
        all_edges,
        "every edge of this union has two adjacent faces and must be classified exactly once"
    );
    eprintln!(
        "L: edges={} convex={} concave={} smooth={} (concave ids: {concave:?})",
        all_edges,
        convex.len(),
        concave.len(),
        smooth.len()
    );

    // The reflex edge is the vertical inner corner at x = y = 20, z in [0, 20]: total length 20.
    let mut concave_length = 0.0_f64;
    for id in &concave {
        let edge = edge_by_id(&solid, *id);
        for point in [edge.start_point(), edge.end_point()] {
            assert!(
                (point.x - 20.0).abs() <= POS_TOL && (point.y - 20.0).abs() <= POS_TOL,
                "every concave edge must be the inner corner x = y = 20, got {point:?}"
            );
        }
        concave_length += polyline_length(edge);
    }
    assert!(
        (concave_length - 20.0).abs() <= LEN_TOL,
        "the L's only reflex corner is 20 mm long, got {concave_length:.12}"
    );

    // Raw probe inputs for the reflex edge (also printed for docs/evidence/T4.log with --nocapture).
    let probe = probe_edge_convexity(&solid, concave[0]).expect("the reflex edge has two adjacent planar faces");
    eprintln!("L reflex edge probe: {probe:?}");
    assert_eq!(probe.measured, Some(EdgeConvexityTag::Concave));
    assert_eq!(
        probe.plus_inside,
        Some(true),
        "concave edge: the +ε probe must be inside"
    );
    assert_eq!(
        probe.minus_inside,
        Some(true),
        "concave edge: the −ε probe must be inside"
    );
    assert!(
        (probe.epsilon_mm - 1e-2).abs() <= 1e-12,
        "ε is clamped to its 1e-2 mm upper bound on this 20-60 mm fixture, got {}",
        probe.epsilon_mm
    );

    // Feed the selected edges straight into `fillet_edges`: a concave (inside) fillet must ADD
    // material, cross-section r² − πr²/4 over the 20 mm reflex edge. A silent no-op would be ~0.
    let base_volume = solid.volume();
    assert!(
        (base_volume - 72_000.0).abs() <= 1e-6,
        "the L-shape volume is (100*20 + 20*80) * 20 = 72,000 mm³, got {base_volume:.9}"
    );
    let edges: Vec<&Edge> = solid.iter_edge().filter(|edge| concave.contains(&edge.id())).collect();
    assert_eq!(edges.len(), concave.len());
    let filleted = solid
        .fillet_edges(2.0, edges)
        .expect("a concave (inside) fillet of r=2 on the 20 mm reflex edge must succeed");
    let added = filleted.volume() - base_volume;
    let expected = (2.0_f64.powi(2) - std::f64::consts::PI * 2.0_f64.powi(2) / 4.0) * 20.0;
    eprintln!("L reflex fillet r=2: added volume = {added:.12} mm³ (analytic {expected:.12})");
    assert!(
        (added - expected).abs() <= 1e-6 * expected.abs(),
        "the concave fillet must add {expected:.9} mm³ (a silent no-op would add ~0), got {added:.9}"
    );
}

/// A seam/boundary edge (one adjacent face) has no dihedral angle, so it is classified as
/// **`SmoothTangent`** rather than aborting the whole query.
///
/// This deliberately matches the analytic backend, which sets `convexity: SmoothTangent` and
/// `dihedral_angle_deg: 180.0` for its single-adjacent-face edges
/// (`crates/aether-kernel/src/brep.rs:829`), and matches this crate's own `edge_metadata`
/// channel (D9.2's convention for the same edges). The earlier behaviour — returning `Err` for
/// the whole predicate — made **any** `EdgeConvexity(Convex)` query on a body with a seam fail,
/// which included the DSL's default fillet selector; that made `AutoKernel` fall back to the
/// faceted analytic fillet, i.e. it resurrected the exact defect Phase 15A removes. See errata #7
/// in `docs/PHASE15_HANDOVER.md` §12b.
#[test]
fn seam_edges_are_smooth_not_an_error() {
    let (kernel, handle) = cylinder_kernel();
    let all = query_all(&kernel, handle, TopologyDomain::Edges);
    assert!(
        all.len() >= 3,
        "a closed cylinder has two rim edges plus a seam edge; got {all:?}"
    );

    // `Convex` no longer aborts: the seam edge is simply not selected, the two circular rims are.
    let convex = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::Convex),
    )
    .expect("a seam edge must not abort a Convex query");
    assert!(
        !convex.is_empty() && convex.len() < all.len(),
        "Convex must select the rims but not the seam: convex={convex:?} all={all:?}"
    );

    // The seam edge is exactly the one selected by `SmoothTangent` and by neither Convex nor Concave.
    let smooth = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::SmoothTangent),
    )
    .expect("SmoothTangent must select the seam edge");
    assert_eq!(smooth.len(), 1, "exactly the seam edge is smooth: {smooth:?}");
    let concave = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::Concave),
    )
    .expect("a seam edge must not abort a Concave query");
    assert!(concave.is_empty(), "a cylinder has no concave edge: {concave:?}");

    // `Any` does not filter and does not need adjacency, so it still returns everything.
    let any = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeConvexity(EdgeConvexityTag::Any),
    )
    .unwrap();
    assert_eq!(any, all);
    assert_eq!(
        convex.len() + smooth.len() + concave.len(),
        all.len(),
        "every edge is classified exactly once"
    );
}

#[test]
fn edge_convexity_composes_with_other_edge_predicates() {
    let (kernel, handle) = box_kernel();
    let one = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::And(vec![
            P::EdgeConvexity(EdgeConvexityTag::Convex),
            P::WithinSphere {
                center: [0.0, 40.0, 50.0],
                radius_mm: 10.0,
            },
        ]),
    )
    .unwrap();
    assert_eq!(
        one.len(),
        1,
        "convex and within 10 mm of (0,40,50) is the top-left edge; got {one:?}"
    );

    // Two contradictory convexity tags select nothing; they are a decided empty set, not an error.
    let none = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::And(vec![
            P::EdgeConvexity(EdgeConvexityTag::Convex),
            P::EdgeConvexity(EdgeConvexityTag::Concave),
        ]),
    )
    .unwrap();
    assert!(none.is_empty(), "no edge is both convex and concave; got {none:?}");
}

#[test]
fn from_feature_is_unsupported() {
    let (kernel, handle) = box_kernel();
    for domain in [TopologyDomain::Faces, TopologyDomain::Edges] {
        let result = query(
            &kernel,
            handle,
            domain,
            P::FromFeature {
                feature_name: "main_bore".to_string(),
            },
        );
        let error = result.expect_err("contract D7.1: FromFeature must be an explicit error");
        assert!(
            error.contains("FromFeature"),
            "the error must name FromFeature: {error}"
        );
        assert!(
            error.contains("not supported"),
            "the error must say 'not supported': {error}"
        );
    }
}

#[test]
fn vertex_domain_is_unsupported() {
    let (kernel, handle) = box_kernel();
    let result = query(
        &kernel,
        handle,
        TopologyDomain::Vertices,
        P::WithinSphere {
            center: [0.0, 0.0, 0.0],
            radius_mm: 1.0e9,
        },
    );
    let error = result.expect_err("cadrum exports no TopoDS_Vertex, so the whole domain is unsupported");
    assert!(error.contains("Vertices"), "the error must name the domain: {error}");
    assert!(
        error.contains("not supported"),
        "the error must say 'not supported': {error}"
    );
}

#[test]
fn area_range_filters_faces_by_area_and_is_an_error_on_edges() {
    let (kernel, handle) = box_kernel();
    // The two X-side faces are 80 x 50 = 4000 mm².
    let sides = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::AreaRange {
            min_mm2: 3900.0,
            max_mm2: 4100.0,
        },
    )
    .unwrap();
    assert_eq!(sides.len(), 2, "both 4000 mm² sides match; got {sides:?}");

    // The caps are 8000 mm² and the Y sides 5000 mm².
    let caps = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::AreaRange {
            min_mm2: 7000.0,
            max_mm2: 9000.0,
        },
    )
    .unwrap();
    assert_eq!(caps.len(), 2);

    // Negative: nothing is that small.
    let tiny = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::AreaRange {
            min_mm2: 0.0,
            max_mm2: 1000.0,
        },
    )
    .unwrap();
    assert!(tiny.is_empty(), "no box face is smaller than 4000 mm²; got {tiny:?}");

    // Edges have no area: an explicit error, not an empty selection.
    let result = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::AreaRange {
            min_mm2: 0.0,
            max_mm2: 1.0e9,
        },
    );
    let error = result.expect_err("AreaRange is only defined for faces");
    assert!(
        error.contains("AreaRange"),
        "the error must name the predicate: {error}"
    );
}

#[test]
fn adjacent_to_faces_and_area_range_work() {
    let (kernel, handle) = box_kernel();
    let sides = sel(
        TopologyDomain::Faces,
        P::AreaRange {
            min_mm2: 3900.0,
            max_mm2: 4100.0,
        },
    );

    // Faces on this box: every face either is one of the two 4000 mm² sides or shares an edge
    // with one, and the analytic backend counts a face as adjacent to itself — so all six match.
    let faces = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::AdjacentToFaces(Box::new(sides.clone())),
    )
    .unwrap();
    assert_eq!(faces.len(), 6, "all box faces touch the two X sides; got {faces:?}");

    // Edges: the 4 Y-parallel and the 4 Z-parallel edges lie on the x = 0 / x = 100 sides;
    // the 4 X-parallel edges do not.
    let solid = box_solid();
    let edges = resolve_edges(&solid, &sel(TopologyDomain::Edges, P::AdjacentToFaces(Box::new(sides)))).unwrap();
    assert_eq!(edges.len(), 8, "8 of the 12 box edges border the X sides");
    for edge in solid.iter_edge() {
        if !edges.contains(&edge.id()) {
            continue;
        }
        let (start, end) = (edge.start_point(), edge.end_point());
        assert!(
            (start.x.abs() <= POS_TOL && end.x.abs() <= POS_TOL)
                || ((start.x - BOX[0]).abs() <= POS_TOL && (end.x - BOX[0]).abs() <= POS_TOL),
            "an adjacent edge must lie in the x = 0 or x = 100 plane, got {start:?} - {end:?}"
        );
    }

    // `AreaRange` on the edges domain is an error, not an empty selection: edges have no area.
    let error = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::AreaRange {
            min_mm2: 0.0,
            max_mm2: 1.0e9,
        },
    )
    .expect_err("AreaRange is only defined for faces");
    assert!(
        error.contains("AreaRange"),
        "the error must name the predicate: {error}"
    );

    // Negative: nothing is adjacent to an empty target set.
    let nothing = query(
        &kernel,
        handle,
        TopologyDomain::Faces,
        P::AdjacentToFaces(Box::new(sel(
            TopologyDomain::Faces,
            P::AreaRange {
                min_mm2: 0.0,
                max_mm2: 1.0,
            },
        ))),
    )
    .unwrap();
    assert!(
        nothing.is_empty(),
        "an empty target set has no neighbours; got {nothing:?}"
    );
}

#[test]
fn and_or_not_compose_and_a_child_error_is_never_swallowed() {
    let (kernel, handle) = box_kernel();

    // And: the single top-left 80 mm edge (see the module comment for why the handover's radius
    // 60 version is not unique).
    let one = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        top_left_edge_selector().predicate,
    )
    .unwrap();
    assert_eq!(
        one.len(),
        1,
        "the composed selector must pick exactly one edge; got {one:?}"
    );

    let y_edges = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeParallel {
            axis: [0.0, 1.0, 0.0],
            angle_tol_deg: TOL_DEG,
        },
    )
    .unwrap();
    let x_edges = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::EdgeParallel {
            axis: [1.0, 0.0, 0.0],
            angle_tol_deg: TOL_DEG,
        },
    )
    .unwrap();

    // Or: the union of the 4 Y-parallel and the 4 X-parallel edges.
    let union = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::Or(vec![
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
            P::EdgeParallel {
                axis: [1.0, 0.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
        ]),
    )
    .unwrap();
    assert_eq!(union.len(), 8, "4 Y-parallel + 4 X-parallel edges; got {union:?}");
    assert!(y_edges.iter().all(|id| union.contains(id)));
    assert!(x_edges.iter().all(|id| union.contains(id)));

    // Not: the complement of the 4 Y-parallel edges is the other 8.
    let complement = query(
        &kernel,
        handle,
        TopologyDomain::Edges,
        P::Not(Box::new(P::EdgeParallel {
            axis: [0.0, 1.0, 0.0],
            angle_tol_deg: TOL_DEG,
        })),
    )
    .unwrap();
    assert_eq!(complement.len(), 8);
    assert!(x_edges.iter().all(|id| complement.contains(id)));
    assert!(y_edges.iter().all(|id| !complement.contains(id)));

    // Empty combinators follow the analytic backend: And([]) is true, Or([]) is false.
    assert_eq!(
        query(&kernel, handle, TopologyDomain::Faces, P::And(Vec::new()))
            .unwrap()
            .len(),
        6
    );
    assert!(query(&kernel, handle, TopologyDomain::Faces, P::Or(Vec::new()))
        .unwrap()
        .is_empty());

    // An error inside a combinator is propagated, never folded into false/true.
    for wrapper in [
        P::And(vec![
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
            P::FromFeature {
                feature_name: "x".to_string(),
            },
        ]),
        P::Or(vec![
            P::FromFeature {
                feature_name: "x".to_string(),
            },
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
        ]),
        P::Not(Box::new(P::FromFeature {
            feature_name: "x".to_string(),
        })),
    ] {
        let error = query(&kernel, handle, TopologyDomain::Edges, wrapper)
            .expect_err("a child predicate's Err must abort the whole selector");
        assert!(error.contains("FromFeature"), "the child error must survive: {error}");
    }
}

#[test]
fn predicates_on_the_wrong_domain_are_errors_not_empty_sets() {
    let (kernel, handle) = box_kernel();
    let cases = [
        (
            TopologyDomain::Edges,
            P::SurfaceKind(SurfaceTypeTag::Plane),
            "SurfaceKind",
        ),
        (
            TopologyDomain::Edges,
            P::NormalParallel {
                dir: [0.0, 0.0, 1.0],
                angle_tol_deg: 1.0,
                bidirectional: false,
            },
            "NormalParallel",
        ),
        (
            TopologyDomain::Faces,
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
            "EdgeParallel",
        ),
        (
            TopologyDomain::Faces,
            P::EdgeConvexity(EdgeConvexityTag::Convex),
            "EdgeConvexity",
        ),
    ];
    for (domain, predicate, needle) in cases {
        let error = query(&kernel, handle, domain, predicate)
            .expect_err("a predicate evaluated on a domain it is not defined on must be an error");
        assert!(
            error.contains(needle),
            "the error must name the predicate ({needle}): {error}"
        );
    }
}

#[test]
fn ids_are_stable_across_two_calls() {
    let (kernel, handle) = box_kernel();
    let selector = top_left_edge_selector();

    let first_edges = query(&kernel, handle, selector.domain, selector.predicate.clone()).unwrap();
    assert_eq!(first_edges.len(), 1);
    // Reading the metrics must not renumber or rebuild the topology of the handle.
    let metrics = kernel.solid_metrics(handle).unwrap();
    assert!((metrics.volume_mm3 - 400_000.0).abs() <= 1e-6);
    let second_edges = query(&kernel, handle, selector.domain, selector.predicate).unwrap();
    assert_eq!(first_edges, second_edges, "the same handle must yield the same u32 ids");

    let face_predicate = P::SurfaceKind(SurfaceTypeTag::Plane);
    let first_faces = query(&kernel, handle, TopologyDomain::Faces, face_predicate.clone()).unwrap();
    let _metrics_again = kernel.solid_metrics(handle).unwrap();
    let second_faces = query(&kernel, handle, TopologyDomain::Faces, face_predicate).unwrap();
    assert_eq!(first_faces, second_faces);
    assert_eq!(first_faces, vec![1u32, 2, 3, 4, 5, 6]);
}

#[test]
fn the_handover_example_selects_two_edges_and_the_narrowed_one_selects_one() {
    let solid = box_solid();
    // Handover §7.3's example: radius 60 around (50,40,50) also covers the x = 100 edge, because
    // both Y-parallel top edges are exactly 50 mm from that centre. This is the reason the task
    // uses the narrowed selector instead.
    let handover_example = sel(
        TopologyDomain::Edges,
        P::And(vec![
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: TOL_DEG,
            },
            P::WithinSphere {
                center: [50.0, 40.0, 50.0],
                radius_mm: 60.0,
            },
        ]),
    );
    let matched = resolve_edges(&solid, &handover_example)
        .expect("the handover example is a valid selector, it is just not unique");
    assert_eq!(
        matched.len(),
        2,
        "both top Y edges are 50 mm from (50,40,50); radius 60 cannot separate them"
    );
    assert_eq!(resolve_edges(&solid, &top_left_edge_selector()).unwrap().len(), 1);
}

#[test]
fn resolve_edges_returns_ids_for_one_top_edge() {
    let solid = box_solid();
    let ids = resolve_edges(&solid, &top_left_edge_selector()).unwrap();
    assert_eq!(
        ids.len(),
        1,
        "the narrowed selector must pick exactly one edge; got {ids:?}"
    );

    let mut found = 0usize;
    for edge in solid.iter_edge() {
        if edge.id() != ids[0] {
            continue;
        }
        found += 1;
        // Measured values are logged with `--nocapture` for `docs/evidence/T4.log`.
        eprintln!(
            "resolve_edges -> ids={ids:?}; edge id={:#x}; length={:.12} mm; endpoints={:?} .. {:?}",
            edge.id(),
            polyline_length(edge),
            edge.start_point(),
            edge.end_point()
        );
        assert!(
            (polyline_length(edge) - BOX[1]).abs() <= LEN_TOL,
            "the top-left edge is 80 mm long, got {:.12}",
            polyline_length(edge)
        );
        assert_endpoints_unordered(
            edge.start_point(),
            edge.end_point(),
            [[0.0, 0.0, 50.0], [0.0, 80.0, 50.0]],
        );
    }
    assert_eq!(
        found, 1,
        "the returned u64 id must be `Edge::id()` of exactly one live edge"
    );
}

#[test]
fn resolve_edges_rejects_an_empty_result() {
    let solid = box_solid();
    // A valid selector that simply matches nothing.
    let no_match = sel(
        TopologyDomain::Edges,
        P::EdgeParallel {
            axis: [1.0, 1.0, 1.0],
            angle_tol_deg: TOL_DEG,
        },
    );
    let error = resolve_edges(&solid, &no_match).expect_err("contract D15.5: an empty edge selection is an error");
    assert!(error.contains("no edges"), "the error must say 'no edges': {error}");

    // The empty combinator, too.
    let empty = sel(TopologyDomain::Edges, P::Or(Vec::new()));
    let error = resolve_edges(&solid, &empty).expect_err("Or([]) selects nothing");
    assert!(error.contains("no edges"), "the error must say 'no edges': {error}");
}

#[test]
fn resolve_edges_requires_an_edge_selector() {
    let solid = box_solid();
    let error = resolve_edges(
        &solid,
        &sel(TopologyDomain::Faces, P::SurfaceKind(SurfaceTypeTag::Plane)),
    )
    .expect_err("fillet/chamfer consume edges, so a face-domain selector is a caller error");
    assert!(
        error.contains("Edges"),
        "the error must explain the expected domain: {error}"
    );
}
