//! WP-K1: semantic-selector semantics — contract D7.7 **v3 revision** and cross-backend agreement
//! (register R05 + the backend-disagreement half of A10).
//!
//! # What is pinned here
//!
//! * `degenerate_edge_still_errs` — analytic wiring of the D7.7/v3 degenerate row: a zero-length
//!   edge still has no direction *and* is invalid geometry, so the query refuses instead of
//!   silently answering `false`.
//! * `normal_parallel_degenerate_normal_errs` — same rule for `NormalParallel`: a degenerate
//!   (zero / non-finite) face normal or a zero `dir` is an `Err`, not a silent fallback to `+Z`.
//! * (with `--features occt`) `edge_parallel_matches_analytic_backend` — the same `EdgeParallel`
//!   query returns the same edges (same count, same geometry) on the analytic and the OCCT backend,
//!   including on a `box 100 x 80 x 50` with a through bore, whose edge set contains **two closed
//!   circular rim edges**. Per D7.7/v3 a non-straight edge is `Ok(false)`; before the revision the
//!   OCCT backend refused the whole query with `Err` on the first rim (register R05).
//! * (with `--features occt`) `axis_extreme_top_k_matches_analytic_backend` — the same
//!   `AxisExtreme` query (the A10 `faces(axis_max(+Z))` selector) returns the same elements on both
//!   backends. The analytic backend breaks equal projection scores by face area / edge length, the
//!   OCCT backend used to break them by ascending dense id, so `top_k = 2..5` selected a *different
//!   face set* and `shell(open = faces(axis_max(+Z)))` opened the top face plus three side faces
//!   (A10).
//!
//! Commands:
//! `cargo test -j 1 -p aether-kernel --test wp_k1_selector` (default suite) and
//! `cargo test -j 1 -p aether-kernel --features occt --test wp_k1_selector` (cross-backend cases).

use aether_contracts::{
    EdgeConvexityTag, SemanticPredicateContract as P, SemanticSelectorContract as Sel, TopologyDomain,
};
use aether_kernel::brep::{AnalyticalSurface, BRepEdge, BRepFace, BRepSolid};
use aether_kernel::selector::evaluate_selector;

/// Angular tolerance used by every `EdgeParallel` / `NormalParallel` query below (degrees).
const TOL_DEG: f64 = 0.5;

fn sel(domain: TopologyDomain, predicate: P) -> Sel {
    Sel { domain, predicate }
}

fn edge_parallel(axis: [f64; 3]) -> Sel {
    sel(
        TopologyDomain::Edges,
        P::EdgeParallel {
            axis,
            angle_tol_deg: TOL_DEG,
        },
    )
}

// ============================================================================
// Contract D7.7 v3 — Degenerate => Err (analytic backend wiring)
// ============================================================================

fn constructed_solid(edges: Vec<BRepEdge>) -> BRepSolid {
    BRepSolid {
        name: "wp_k1_constructed".to_string(),
        vertices: Vec::new(),
        faces: Vec::new(),
        edges,
        exact_brep: None,
        volume_mm3: 0.0,
        surface_area_mm2: 0.0,
        center_of_mass: [0.0; 3],
        bbox_min: [0.0; 3],
        bbox_max: [0.0; 3],
        is_watertight: false,
    }
}

/// A valid, strictly straight edge from `start` to `end` (what the analytic exact B-Rep stores for a
/// line: `length_mm == |end - start|`, midpoint at the chord centre, tangent along the chord).
fn straight_edge(edge_id: u32, start: [f64; 3], end: [f64; 3]) -> BRepEdge {
    let length = ((end[0] - start[0]).powi(2) + (end[1] - start[1]).powi(2) + (end[2] - start[2]).powi(2)).sqrt();
    BRepEdge {
        edge_id,
        start,
        end,
        midpoint: [
            (start[0] + end[0]) * 0.5,
            (start[1] + end[1]) * 0.5,
            (start[2] + end[2]) * 0.5,
        ],
        tangent: [
            (end[0] - start[0]) / length,
            (end[1] - start[1]) / length,
            (end[2] - start[2]) / length,
        ],
        length_mm: length,
        dihedral_angle_deg: 180.0,
        convexity: EdgeConvexityTag::SmoothTangent,
        adjacent_face_ids: Vec::new(),
    }
}

/// A zero-length edge: both endpoints coincide, the stored curve length is 0 and the tangent is the
/// zero vector (the analytic analogue of OCCT's pole/apex "degenerate edge").
fn degenerate_edge(edge_id: u32, point: [f64; 3]) -> BRepEdge {
    BRepEdge {
        edge_id,
        start: point,
        end: point,
        midpoint: point,
        tangent: [0.0; 3],
        length_mm: 0.0,
        dihedral_angle_deg: 180.0,
        convexity: EdgeConvexityTag::SmoothTangent,
        adjacent_face_ids: Vec::new(),
    }
}

/// D7.7 (v3): the degenerate row is **not** revised — a zero-length edge still returns `Err`,
/// because silently dropping an invalid edge would hide a modelling defect.
#[test]
fn degenerate_edge_still_errs() {
    // Control: a solid with only a valid straight edge decides the predicate (so the failure below
    // is attributable to the degenerate edge, not to the fixture).
    let valid = constructed_solid(vec![straight_edge(1, [0.0, 0.0, 0.0], [0.0, 0.0, 50.0])]);
    assert_eq!(
        evaluate_selector(&valid, &edge_parallel([0.0, 0.0, 1.0])),
        Ok(vec![1]),
        "a 50 mm straight edge parallel to +Z is selected (normal straight edge, no regression)"
    );

    let with_degenerate = constructed_solid(vec![
        straight_edge(1, [0.0, 0.0, 0.0], [0.0, 0.0, 50.0]),
        degenerate_edge(2, [10.0, 10.0, 0.0]),
    ]);
    let error = evaluate_selector(&with_degenerate, &edge_parallel([0.0, 0.0, 1.0])).expect_err(
        "contract D7.7/v3: a zero-length edge has no direction and is invalid geometry, so EdgeParallel must Err",
    );
    assert!(
        error.contains("zero length"),
        "the error must say the edge is degenerate because it has zero length (contract D7.7/v3), got: {error}"
    );
    assert!(
        error.contains("D7.7"),
        "the error must cite the contract clause it enforces, got: {error}"
    );
}

/// D7.7 (v3) read for `NormalParallel`: the untouched `NormalParallel` half keeps the `Err` escape
/// hatch for undecidable normal data — a zero / non-finite face normal (or a zero `dir`) is an
/// `Err`, never a silent `+Z` substitute.
#[test]
fn normal_parallel_degenerate_normal_errs() {
    let mut face = BRepFace {
        face_id: 1,
        surface: AnalyticalSurface::Plane {
            origin: [0.0; 3],
            normal: [0.0, 0.0, 1.0],
        },
        triangles: Vec::new(),
        normal: [0.0; 3],
        centroid: [0.0; 3],
        area_mm2: 100.0,
        bbox_min: [0.0; 3],
        bbox_max: [1.0; 3],
        provenance_feature: "constructed".to_string(),
        is_inner_cavity: false,
        cylinder_radius_mm: None,
    };
    let solid = BRepSolid {
        name: "wp_k1_degenerate_normal".to_string(),
        vertices: Vec::new(),
        faces: vec![face.clone()],
        edges: Vec::new(),
        exact_brep: None,
        volume_mm3: 0.0,
        surface_area_mm2: 100.0,
        center_of_mass: [0.0; 3],
        bbox_min: [0.0; 3],
        bbox_max: [1.0; 3],
        is_watertight: false,
    };
    let error = evaluate_selector(
        &solid,
        &sel(
            TopologyDomain::Faces,
            P::NormalParallel {
                dir: [0.0, 0.0, 1.0],
                angle_tol_deg: TOL_DEG,
                bidirectional: false,
            },
        ),
    )
    .expect_err("a zero face normal cannot decide NormalParallel; the analytic backend must Err");
    assert!(
        error.contains("normal"),
        "the error must name the degenerate normal, got: {error}"
    );

    // Control: give the same face a proper +Z normal and the predicate decides (Ok(true)).
    face.normal = [0.0, 0.0, 1.0];
    let mut solid = solid;
    solid.faces[0] = face;
    assert_eq!(
        evaluate_selector(
            &solid,
            &sel(
                TopologyDomain::Faces,
                P::NormalParallel {
                    dir: [0.0, 0.0, 1.0],
                    angle_tol_deg: TOL_DEG,
                    bidirectional: false,
                }
            )
        ),
        Ok(vec![1]),
        "a planar face whose normal is +Z is selected"
    );

    // A zero `dir` is a caller error, not a silent `+Z` fallback.
    let dir_error = evaluate_selector(
        &solid,
        &sel(
            TopologyDomain::Faces,
            P::NormalParallel {
                dir: [0.0, 0.0, 0.0],
                angle_tol_deg: TOL_DEG,
                bidirectional: false,
            },
        ),
    )
    .expect_err("a zero direction cannot be normalised; it must be a caller error");
    assert!(dir_error.contains("dir"), "the error must name `dir`, got: {dir_error}");
}

// ============================================================================
// Cross-backend agreement (needs the occt feature)
// ============================================================================

#[cfg(feature = "occt")]
mod occt_backend {
    use super::*;
    use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
    use aether_kernel::tessellator::HybridGeometryKernel;
    use aether_kernel_occt::OcctKernel;

    const BOX: [f64; 3] = [100.0, 80.0, 50.0];
    const BORE_RADIUS: f64 = 12.0;
    /// The bore tool is longer than the plate so it exits both faces (z = -5 .. 55).
    const BORE_TOOL_HEIGHT: f64 = 60.0;
    const BORE_TOOL_Z: f64 = -5.0;
    /// Coordinate tolerance for comparing representative points across the two backends, in mm.
    const POS_TOL_MM: f64 = 1e-6;

    fn flat_box<K: GeometryKernelTrait>(kernel: &K) -> u64 {
        kernel
            .create_box(BOX[0], BOX[1], BOX[2], "plate")
            .expect("create the 100 x 80 x 50 box")
    }

    /// `box 100 x 80 x 50` with a through bore `r = 12` on `+Z`: 12 box edges + 2 closed circular
    /// rim edges + 1 straight bore-seam edge = 15 edges in both backends (the fixture has an exact
    /// analytic B-Rep, so the analytic backend keeps the rims as two single circular edges).
    fn plate_with_bore<K: GeometryKernelTrait>(kernel: &K) -> u64 {
        let base = flat_box(kernel);
        let bore = kernel
            .create_cylinder(
                BORE_RADIUS,
                BORE_TOOL_HEIGHT,
                [BOX[0] * 0.5, BOX[1] * 0.5, BORE_TOOL_Z],
                [0.0, 0.0, 1.0],
                "bore",
            )
            .expect("create the bore tool");
        kernel
            .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
            .expect("drill the through bore")
    }

    fn sorted(points: &mut [[f64; 3]]) {
        points.sort_by(|left, right| {
            left[0]
                .partial_cmp(&right[0])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left[1].partial_cmp(&right[1]).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| left[2].partial_cmp(&right[2]).unwrap_or(std::cmp::Ordering::Equal))
        });
    }

    /// Geometry of the selected edges: their representative points (edge midpoints), sorted so two
    /// backends with independent dense-id spaces are comparable.
    fn selected_edge_midpoints<K: GeometryKernelTrait>(
        kernel: &K,
        handle: u64,
        selector: &Sel,
    ) -> Result<Vec<[f64; 3]>, String> {
        let ids = kernel.query_selector(handle, selector)?;
        let metadata = kernel.edge_metadata(handle)?;
        let mut points = Vec::with_capacity(ids.len());
        for id in ids {
            let entry = metadata
                .iter()
                .find(|edge| edge.edge_id == id)
                .ok_or_else(|| format!("edge {id} of the selection is missing from edge_metadata"))?;
            points.push(entry.midpoint_mm);
        }
        sorted(&mut points);
        Ok(points)
    }

    fn assert_points_agree(actual: &[[f64; 3]], expected: &[[f64; 3]], what: &str) {
        assert_eq!(
            actual.len(),
            expected.len(),
            "{what}: expected {} selected edges, got {} (actual midpoints {actual:?})",
            expected.len(),
            actual.len()
        );
        for (index, (left, right)) in actual.iter().zip(expected.iter()).enumerate() {
            for axis in 0..3 {
                assert!(
                    (left[axis] - right[axis]).abs() <= POS_TOL_MM,
                    "{what}: selected edge #{index} differs on coordinate {axis}: {left:?} vs {right:?}"
                );
            }
        }
    }

    /// R05 / D7.7 v3: `EdgeParallel` must give the **same answer on both backends** for the same
    /// query. On a bored plate the OCCT query used to be an `Err` because two closed circular rim
    /// edges have no single direction; D7.7/v3 says those are decidably `Ok(false)`, so the query
    /// succeeds and selects exactly the straight edges that run along the axis.
    #[test]
    fn edge_parallel_matches_analytic_backend() {
        let analytic = HybridGeometryKernel::new();
        let occt = OcctKernel::new();

        // Plain box: 4 X-, 4 Y- and 4 Z-parallel straight edges, no curved edge at all. This is the
        // "normal straight-edge selector does not regress" control.
        let a_box = flat_box(&analytic);
        let o_box = flat_box(&occt);
        for (axis, expected) in [
            ([1.0, 0.0, 0.0], 4usize),
            ([0.0, 1.0, 0.0], 4),
            ([0.0, 0.0, 1.0], 4),
            ([1.0, 1.0, 1.0], 0),
        ] {
            let selector = edge_parallel(axis);
            let a = selected_edge_midpoints(&analytic, a_box, &selector).expect("analytic box query");
            let o = selected_edge_midpoints(&occt, o_box, &selector)
                .expect("OCCT EdgeParallel on a box must succeed (all edges are straight)");
            assert_eq!(a.len(), expected, "box axis {axis:?}: wrong analytic selection size");
            assert_points_agree(&o, &a, &format!("box edge_parallel {axis:?}"));
        }

        // Bored plate: 15 edges in both backends, of which 2 are closed circular rims (the curved
        // edges that used to abort the OCCT query) and 1 is the straight bore seam.
        let a_plate = plate_with_bore(&analytic);
        let o_plate = plate_with_bore(&occt);
        let analytic_edges = analytic.edge_metadata(a_plate).expect("analytic edge metadata").len();
        let occt_edges = occt.edge_metadata(o_plate).expect("OCCT edge metadata").len();
        assert_eq!(analytic_edges, 15, "fixture: 12 box edges + 2 rims + 1 seam");
        assert_eq!(
            occt_edges, analytic_edges,
            "both backends must expose the same 15 edges"
        );

        // Expected selections, derived from the fixture (not from either backend):
        //  +Z -> 4 vertical box edges + the straight bore seam = 5
        //  +X -> the 4 box edges along X
        //  +Y -> the 4 box edges along Y
        //  diagonal -> none
        // A closed circular rim is never a straight line along any axis, so it is `Ok(false)` and
        // contributes nothing (before D7.7/v3 it made the OCCT query fail outright).
        for (axis, expected) in [
            ([0.0, 0.0, 1.0], 5usize),
            ([1.0, 0.0, 0.0], 4),
            ([0.0, 1.0, 0.0], 4),
            ([1.0, 1.0, 1.0], 0),
        ] {
            let selector = edge_parallel(axis);
            let a = selected_edge_midpoints(&analytic, a_plate, &selector).expect("analytic plate query");
            let o = selected_edge_midpoints(&occt, o_plate, &selector).unwrap_or_else(|error| {
                panic!(
                    "OCCT EdgeParallel on the bored plate must decide curved edges as Ok(false), \
                     not Err (contract D7.7/v3, register R05), got: {error}"
                )
            });
            assert_eq!(
                a.len(),
                expected,
                "analytic plate edge_parallel {axis:?}: expected the analytic edge count from the \
                 fixture, got {} ids",
                a.len()
            );
            assert_points_agree(
                &o,
                &a,
                &format!("plate edge_parallel {axis:?}: the two backends must select the same edges"),
            );
        }
    }

    /// Geometry of the selected faces: `(area)` is enough to tell the A10 face set apart.
    fn selected_face_areas<K: GeometryKernelTrait>(kernel: &K, handle: u64, selector: &Sel) -> Vec<f64> {
        let ids = kernel
            .query_selector(handle, selector)
            .unwrap_or_else(|error| panic!("AxisExtreme query must succeed, got: {error}"));
        let metadata = kernel.face_metadata(handle).expect("face metadata");
        let mut areas: Vec<f64> = ids
            .iter()
            .map(|id| {
                metadata
                    .iter()
                    .find(|face| face.face_id == *id)
                    .unwrap_or_else(|| panic!("face {id} of the selection is missing from face_metadata"))
                    .area_mm2
            })
            .collect();
        areas.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
        areas
    }

    fn assert_areas_agree(actual: &[f64], expected: &[f64], what: &str) {
        assert_eq!(
            actual.len(),
            expected.len(),
            "{what}: expected {} faces, got {} (actual areas {actual:?})",
            expected.len(),
            actual.len()
        );
        for (index, (left, right)) in actual.iter().zip(expected.iter()).enumerate() {
            assert!(
                (left - right).abs() <= 1e-6,
                "{what}: selected face #{index} has area {left} on one backend, {right} on the other"
            );
        }
    }

    /// A10: the same `AxisExtreme` top-k query must return the same elements on both backends. The
    /// box fixture makes the expected answer analytic: face areas are exactly 8000 (the two z caps),
    /// 5000 (the two y sides) and 4000 (the two x sides), so the top-k face set is fully determined.
    #[test]
    fn axis_extreme_top_k_matches_analytic_backend() {
        let analytic = HybridGeometryKernel::new();
        let occt = OcctKernel::new();
        let a_box = flat_box(&analytic);
        let o_box = flat_box(&occt);

        // Ascending `z` projection score: the z = 50 cap (8000) first, then the four side faces
        // (5000, 5000, 4000, 4000) and finally the z = 0 cap (8000). Sorted areas of the top-k set:
        let expected = [
            (1usize, vec![8000.0]),
            (2, vec![5000.0, 8000.0]),
            (3, vec![5000.0, 5000.0, 8000.0]),
            (4, vec![4000.0, 5000.0, 5000.0, 8000.0]),
            (5, vec![4000.0, 4000.0, 5000.0, 5000.0, 8000.0]),
            (6, vec![4000.0, 4000.0, 5000.0, 5000.0, 8000.0, 8000.0]),
        ];
        for (top_k, areas) in expected {
            let selector = sel(
                TopologyDomain::Faces,
                P::AxisExtreme {
                    axis: [0.0, 0.0, 1.0],
                    top_k,
                },
            );
            let a = selected_face_areas(&analytic, a_box, &selector);
            let o = selected_face_areas(&occt, o_box, &selector);
            assert_areas_agree(&a, &areas, &format!("analytic faces(axis_max(+Z)) top_k={top_k}"));
            assert_areas_agree(
                &o,
                &a,
                &format!(
                    "faces(axis_max(+Z)) top_k={top_k}: the OCCT backend must select the same faces \
                     as the analytic backend (A10) — it must break equal projection scores by face \
                     area, not by dense id"
                ),
            );
        }

        // Edges: the top rim is 2 x 100 mm + 2 x 80 mm. The analytic backend breaks the equal
        // projection scores by length, so `top_k = 2` must be the two 100 mm edges on both backends.
        for (top_k, lengths) in [
            (1usize, vec![100.0]),
            (2, vec![100.0, 100.0]),
            (3, vec![80.0, 100.0, 100.0]),
        ] {
            let selector = sel(
                TopologyDomain::Edges,
                P::AxisExtreme {
                    axis: [0.0, 0.0, 1.0],
                    top_k,
                },
            );
            let ids = occt
                .query_selector(o_box, &selector)
                .expect("OCCT edges(axis_max(+Z)) query");
            let occt_metadata = occt.edge_metadata(o_box).expect("OCCT edge metadata");
            let mut occt_lengths: Vec<f64> = ids
                .iter()
                .map(|id| {
                    occt_metadata
                        .iter()
                        .find(|edge| edge.edge_id == *id)
                        .expect("selected edge in metadata")
                        .length_mm
                })
                .collect();
            occt_lengths.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
            assert_areas_agree(
                &occt_lengths,
                &lengths,
                &format!(
                    "edges(axis_max(+Z)) top_k={top_k}: lengths of the selected top edges (analytic \
                     tie-break is length-descending, A10)"
                ),
            );
        }
    }
}
