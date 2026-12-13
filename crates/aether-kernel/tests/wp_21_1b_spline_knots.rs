//! WP-21.1b — regression tests for the Boehm knot insertion behind the SVG spline writer.
//!
//! Two questions, both answered against an **independent** implementation:
//!
//! * does the decomposition reproduce the curve? The oracle is
//!   [`aether_kernel::exact_brep::ExactCurve3D::evaluate_d1`], i.e. the crate's *other* de Boor
//!   implementation, sampled at many parameters — not the module under test;
//! * does a malformed knot vector stay an error? Every rejection must be a named `Err`, never a
//!   panic (the Wave 3 gate aborted the process on a plain quadratic Bézier).

use aether_kernel::brep::{extrude_polygon_brep, BRepSolid};
use aether_kernel::exact_brep::{ExactCurve3D, ExactManifoldSolidBRep, TopoEdge, TopoShell, TopoVertex};
use aether_kernel::hlr_drafting::{spline_bezier_segments, AnalyticalHlrEngine, DrawingSpec};
use nalgebra::Point2;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// The gate reproduction, kept as a regression: the panic came through this exact public path.
// ---------------------------------------------------------------------------

/// Poles of the quadratic Bézier the Wave 3 gate hit: three control points, knots `[0,0,0,1,1,1]`.
const QUADRATIC_POLES: [[f64; 3]; 3] = [[2.0, 0.0, 8.0], [12.0, 0.0, 12.0], [22.0, 0.0, 8.0]];

/// A plate carrying exactly the curved edge the gate panicked on: a **quadratic B-spline that is a
/// plain Bézier** (multiplicity 3 at both ends, no interior knot).
fn quadratic_bezier_plate() -> BRepSolid {
    let mut solid = extrude_polygon_brep(
        &[[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        10.0,
        0.0,
        "WP21_1B",
    )
    .expect("the plate fixture must extrude");
    let curve = ExactCurve3D::BSplineWithKnots {
        degree: 2,
        control_points: QUADRATIC_POLES.iter().map(|p| (*p).into()).collect(),
        weights: None,
        unique_knots: vec![0.0, 1.0],
        knot_multiplicities: vec![3, 3],
        is_closed: false,
    };
    let mut edges = BTreeMap::new();
    let mut vertices = BTreeMap::new();
    let start = curve.evaluate_d1(0.0).0;
    vertices.insert(
        1u32,
        TopoVertex {
            id: 1,
            point: start,
            tolerance: 1e-6,
        },
    );
    edges.insert(
        1u32,
        TopoEdge {
            id: 1,
            start_vertex_id: 1,
            end_vertex_id: 2,
            curve_3d: curve,
            t_start: 0.0,
            t_end: 1.0,
            same_sense: true,
            tolerance: 1e-6,
            provenance_feature: "wp21_1b_quadratic".to_string(),
        },
    );
    solid.exact_brep = Some(ExactManifoldSolidBRep {
        name: "WP21_1B".to_string(),
        outer_shell: TopoShell {
            id: 1,
            is_closed: true,
            face_ids: Vec::new(),
        },
        void_shells: Vec::new(),
        vertices,
        edges,
        faces: BTreeMap::new(),
        pmi_annotations: Vec::new(),
    });
    solid
}

/// The SVG writer turns every projected B-spline into Bézier segments (its "exact" form). For the
/// quadratic Bézier above that is a single segment with the three poles — and, above all, it must
/// not abort the process. This is the Wave 3 gate path:
/// `aether-app::wp_k11_delivery_consistency::snapshot_mesh_and_stl_are_the_same_geometry`.
#[test]
fn a_quadratic_bezier_edge_does_not_panic_in_the_svg_writer() {
    let solid = quadratic_bezier_plate();
    let spec = DrawingSpec {
        part_name: "WP21_1B".to_string(),
        ..Default::default()
    };
    let export = AnalyticalHlrEngine::export_drawing_svg(&solid, &[], &spec);
    assert!(export.text.contains("<svg"), "the drawing must still be SVG");
    // The edge must reach the SVG as an exact spline piece (one quadratic command), not as a
    // labelled chord trace.
    assert!(
        export.text.contains("data-aether-exact=\"spline\""),
        "the quadratic Bezier must be written as an exact spline segment"
    );
}

/// de Casteljau evaluation of one Bézier segment (an independent implementation: 15 lines, no
/// shared code with the module under test).
fn bezier_point(control: &[Point2<f64>], t: f64) -> Point2<f64> {
    let mut points: Vec<Point2<f64>> = control.to_vec();
    let count = points.len();
    for round in 1..count {
        for index in 0..(count - round) {
            points[index] = Point2::from(points[index].coords * (1.0 - t) + points[index + 1].coords * t);
        }
    }
    points[0]
}

/// Evaluate the piecewise-Bézier chain at a global parameter, given the span boundaries.
fn piecewise_point(segments: &[Vec<Point2<f64>>], boundaries: &[f64], t: f64) -> Point2<f64> {
    let mut index = segments.len().saturating_sub(1);
    for (candidate, window) in boundaries.windows(2).enumerate() {
        if t <= window[1] + 1e-12 {
            index = candidate;
            break;
        }
    }
    let (start, end) = (boundaries[index], boundaries[index + 1]);
    let local = if end > start { (t - start) / (end - start) } else { 0.0 };
    bezier_point(&segments[index], local.clamp(0.0, 1.0))
}

/// One test case: a knot vector plus the `unique_knots` / multiplicities the STEP reader would
/// hand over, so the oracle can build the very same curve as an `ExactCurve3D`.
struct Case {
    label: &'static str,
    degree: usize,
    poles: Vec<Point2<f64>>,
    unique_knots: Vec<f64>,
    multiplicities: Vec<usize>,
    /// Distinct knot values from the domain start to its end, i.e. the span boundaries.
    boundaries: Vec<f64>,
}

impl Case {
    fn flat_knots(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for (value, multiplicity) in self.unique_knots.iter().zip(self.multiplicities.iter()) {
            for _ in 0..*multiplicity {
                out.push(*value);
            }
        }
        out
    }

    /// The curve as the crate's STEP-side type, evaluated by `exact_brep`'s own de Boor.
    fn oracle(&self, t: f64) -> Point2<f64> {
        let curve = ExactCurve3D::BSplineWithKnots {
            degree: self.degree,
            control_points: self
                .poles
                .iter()
                .map(|p| Point2::new(p.x, p.y))
                .map(|p| [p.x, p.y, 0.0].into())
                .collect(),
            weights: None,
            unique_knots: self.unique_knots.clone(),
            knot_multiplicities: self.multiplicities.clone(),
            is_closed: false,
        };
        let (point, _) = curve.evaluate_d1(t);
        Point2::new(point.x, point.y)
    }
}

fn cases() -> Vec<Case> {
    vec![
        // The exact input the Wave 3 gate panicked on: a plain quadratic Bézier.
        Case {
            label: "quadratic Bezier (the gate input, degree 2, knots [0,0,0,1,1,1])",
            degree: 2,
            poles: vec![Point2::new(2.0, 8.0), Point2::new(12.0, 12.0), Point2::new(22.0, 8.0)],
            unique_knots: vec![0.0, 1.0],
            multiplicities: vec![3, 3],
            boundaries: vec![0.0, 1.0],
        },
        // A cubic with one interior knot: the insertion path really runs here.
        Case {
            label: "cubic with one interior knot (degree 3, knots [0,0,0,0,0.5,1,1,1,1])",
            degree: 3,
            poles: vec![
                Point2::new(0.0, 0.0),
                Point2::new(2.0, 6.0),
                Point2::new(6.0, -3.0),
                Point2::new(10.0, 6.0),
                Point2::new(12.0, 0.0),
            ],
            unique_knots: vec![0.0, 0.5, 1.0],
            multiplicities: vec![4, 1, 4],
            boundaries: vec![0.0, 0.5, 1.0],
        },
        // Clustered / repeated interior knots (review request): multiplicity 3 at 0.5, one short of
        // the degree + 1 a clamped piece needs, so exactly one insertion happens.
        Case {
            label: "clustered interior knot (degree 3, knots [0,0,0,0,0.5,0.5,0.5,1,1,1,1])",
            degree: 3,
            poles: vec![
                Point2::new(0.0, 0.0),
                Point2::new(1.0, 4.0),
                Point2::new(3.0, -4.0),
                Point2::new(5.0, 4.0),
                Point2::new(7.0, -4.0),
                Point2::new(9.0, 4.0),
                Point2::new(10.0, 0.0),
            ],
            unique_knots: vec![0.0, 0.5, 1.0],
            multiplicities: vec![4, 3, 4],
            boundaries: vec![0.0, 0.5, 1.0],
        },
        // A knot value very close to the domain start (review request: "k < degree" territory —
        // the historical `rposition(knots <= value + 1e-12)` could pick up the start cluster).
        Case {
            label: "interior knot 1e-6 from the start (degree 2, knots [0,0,0,1e-6,1,1,1])",
            degree: 2,
            poles: vec![
                Point2::new(0.0, 0.0),
                Point2::new(5.0, 5.0),
                Point2::new(9.0, -5.0),
                Point2::new(10.0, 0.0),
            ],
            unique_knots: vec![0.0, 1e-6, 1.0],
            multiplicities: vec![3, 1, 3],
            boundaries: vec![0.0, 1e-6, 1.0],
        },
        // Degree 1 (a polyline spline): the smallest legal case.
        Case {
            label: "degree 1 polyline spline (knots [0,0,0.5,1,1])",
            degree: 1,
            poles: vec![Point2::new(0.0, 0.0), Point2::new(3.0, 4.0), Point2::new(8.0, 0.0)],
            unique_knots: vec![0.0, 0.5, 1.0],
            multiplicities: vec![2, 1, 2],
            boundaries: vec![0.0, 0.5, 1.0],
        },
    ]
}

#[test]
fn spline_bezier_decomposition_matches_the_exact_curve() {
    for case in cases() {
        let knots = case.flat_knots();
        let weights = vec![1.0; case.poles.len()];
        let segments = spline_bezier_segments(case.degree, &case.poles, &knots, &weights)
            .unwrap_or_else(|error| panic!("{}: the valid spline must decompose, got Err({error})", case.label));
        assert_eq!(
            segments.len(),
            case.boundaries.len() - 1,
            "{}: one Bezier segment per knot span",
            case.label
        );
        for segment in &segments {
            assert_eq!(
                segment.len(),
                case.degree + 1,
                "{}: every segment carries degree + 1 control points",
                case.label
            );
        }
        let (start, end) = (*case.boundaries.first().unwrap(), *case.boundaries.last().unwrap());
        for step in 0..=128 {
            let t = start + (end - start) * (step as f64) / 128.0;
            let expected = case.oracle(t);
            let measured = piecewise_point(&segments, &case.boundaries, t);
            let error = (measured - expected).norm();
            assert!(
                error < 1e-12,
                "{}: at t = {t:.6} the decomposed Bezier chain gives ({:.9}, {:.9}) but the exact \
                 B-spline gives ({:.9}, {:.9}), |delta| = {error:e}",
                case.label,
                measured.x,
                measured.y,
                expected.x,
                expected.y
            );
        }
    }
}

#[test]
fn the_gate_spline_is_one_segment_with_its_own_poles() {
    // The Wave 3 fixture: a degree-2 Bezier whose knot vector is [0,0,0,1,1,1]. The end knot must
    // not be mistaken for an interior knot, so nothing is inserted and the one segment is exactly
    // the three model poles.
    let poles = [Point2::new(2.0, 8.0), Point2::new(12.0, 12.0), Point2::new(22.0, 8.0)];
    let knots = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let segments = spline_bezier_segments(2, &poles, &knots, &[1.0, 1.0, 1.0]).expect("the gate spline must decompose");
    assert_eq!(segments.len(), 1, "a plain Bezier is a single segment");
    assert_eq!(segments[0].len(), 3);
    for (index, pole) in poles.iter().enumerate() {
        assert_eq!(segments[0][index], *pole, "pole {index} must be untouched");
    }
}

#[test]
fn malformed_knot_vectors_are_reported_by_name_and_never_panic() {
    // A four-pole pool, sliced per case: the "end value repeated" shape needs four control points.
    let pool = [
        Point2::new(0.0, 0.0),
        Point2::new(5.0, 5.0),
        Point2::new(10.0, 0.0),
        Point2::new(15.0, 5.0),
    ];
    // Every entry: (label, degree, pole count, knots, weights, a fragment the message must name).
    let cases: Vec<(&str, usize, usize, Vec<f64>, Vec<f64>, &str)> = vec![
        (
            "the end value repeated before the last pole (the shape that used to panic)",
            2,
            4,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            vec![1.0, 1.0, 1.0, 1.0],
            "split into blocks",
        ),
        (
            "unsorted knot vector",
            2,
            3,
            vec![0.0, 0.0, 0.0, 0.5, 0.2, 1.0],
            vec![1.0, 1.0, 1.0],
            "not sorted",
        ),
        (
            "empty domain (start == end)",
            2,
            3,
            vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
            vec![1.0, 1.0, 1.0],
            "empty or reversed",
        ),
        (
            "wrong number of knots",
            2,
            3,
            vec![0.0, 0.0, 0.0, 1.0, 1.0],
            vec![1.0, 1.0, 1.0],
            "knots, got",
        ),
        (
            "not clamped at the start",
            2,
            3,
            // Domain [0.5, 0.7] is non-empty, but the first degree + 1 knots are not all 0.5.
            vec![0.0, 0.2, 0.5, 0.7, 1.0, 1.0],
            vec![1.0, 1.0, 1.0],
            "not clamped at its start",
        ),
        (
            "rational weights",
            2,
            3,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![1.0, 0.5, 1.0],
            "rational weights",
        ),
        (
            "weight count mismatch",
            2,
            3,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![1.0, 1.0],
            "weights, got",
        ),
        (
            "non-finite knot",
            2,
            3,
            vec![0.0, 0.0, 0.0, f64::NAN, 1.0, 1.0],
            vec![1.0, 1.0, 1.0],
            "non-finite",
        ),
        ("degree 0", 0, 2, vec![0.0, 0.0, 1.0], vec![1.0, 1.0], "degree 0"),
        (
            "degree above what SVG can express",
            4,
            4,
            vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0],
            vec![1.0; 6],
            "no exact SVG",
        ),
        (
            "too few control points for the degree",
            2,
            1,
            vec![0.0, 0.0, 0.0, 1.0],
            vec![1.0],
            "cannot carry degree",
        ),
    ];
    for (label, degree, pole_count, knots, weights, fragment) in cases {
        let poles = &pool[..pole_count];
        let result = spline_bezier_segments(degree, poles, &knots, &weights);
        let error = match result {
            Ok(segments) => panic!("{label}: expected a named error, got {} segments", segments.len()),
            Err(error) => error,
        };
        assert!(
            error.contains(fragment),
            "{label}: the refusal must name the reason ({fragment}), got {error}"
        );
        assert!(
            !error.trim().is_empty() && error.starts_with("spline_to_bezier:"),
            "{label}: every refusal is prefixed with the operation, got {error}"
        );
    }
}
