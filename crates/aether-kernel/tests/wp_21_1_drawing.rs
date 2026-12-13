//! WP-21.1 — native curved 2D projection (stage 1: the assertions that compile against the
//! current kernel API, so the failure they produce is a *behavioural* one).
//!
//! Every assertion is a **geometric** one: a radius, an axis ratio (the isometric
//! `1/sqrt(3)` compression), a list of control points that has to come from the model edge. An
//! entity count is only ever a control next to the geometry — a straight line can be written as a
//! degenerate `A` command, so counting `ARC` records proves nothing on its own.

use aether_kernel::brep::{extrude_polygon_brep, BRepSolid};
use aether_kernel::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, TopoEdge, TopoShell, TopoVertex,
};
use aether_kernel::hlr_drafting::{
    AnalyticalHlrEngine, DetailViewSpec, DrawingSpec, HlrCurve2D, OrthoProjectionView, ViewBasis,
};
use nalgebra::Point2;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// DXF inspection helpers: a tiny entity parser so an assertion can read group codes
// ---------------------------------------------------------------------------

type Entity = (String, Vec<(i32, String)>);

fn dxf_entities(dxf: &str) -> Vec<Entity> {
    let lines: Vec<&str> = dxf.split('\n').collect();
    let mut out: Vec<Entity> = Vec::new();
    let mut current: Option<Entity> = None;
    let mut i = 0usize;
    while i + 1 < lines.len() {
        let code = lines[i].trim().parse::<i32>().ok();
        let value = lines[i + 1].trim().to_string();
        i += 2;
        let Some(code) = code else { continue };
        if code == 0 {
            if let Some(entity) = current.take() {
                out.push(entity);
            }
            current = Some((value, Vec::new()));
        } else if let Some((_, groups)) = current.as_mut() {
            groups.push((code, value));
        }
    }
    if let Some(entity) = current.take() {
        out.push(entity);
    }
    out
}

fn of_kind<'a>(entities: &'a [Entity], kind: &str) -> Vec<&'a [(i32, String)]> {
    entities
        .iter()
        .filter(|(name, _)| name == kind)
        .map(|(_, groups)| groups.as_slice())
        .collect()
}

fn group(groups: &[(i32, String)], code: i32) -> Option<f64> {
    groups
        .iter()
        .find(|(c, _)| *c == code)
        .and_then(|(_, v)| v.parse::<f64>().ok())
}

fn groups(groups: &[(i32, String)], code: i32) -> Vec<f64> {
    groups
        .iter()
        .filter(|(c, _)| *c == code)
        .filter_map(|(_, v)| v.parse::<f64>().ok())
        .collect()
}

// ---------------------------------------------------------------------------
// Drafting fixture: a plate whose exact B-Rep carries native circle / ellipse / B-spline edges
// ---------------------------------------------------------------------------

/// Control points of the cubic B-spline edge (world mm, XZ plane, y = 0).
const SPLINE_POLES: [[f64; 3]; 5] = [
    [2.0, 0.0, 8.0],
    [6.0, 0.0, 12.0],
    [12.0, 0.0, 4.0],
    [18.0, 0.0, 12.0],
    [22.0, 0.0, 8.0],
];
const QUARTER_ARC_RADIUS: f64 = 5.0;
const FULL_CIRCLE_RADIUS: f64 = 3.0;
const ISO_CIRCLE_RADIUS: f64 = 4.0;
/// World centre of the quarter-circle edge (its projection is the ARC centre in the front view).
const QUARTER_ARC_CENTER: [f64; 3] = [20.0, 0.0, 5.0];

fn make_edge(id: u32, vertex: u32, curve: ExactCurve3D, t_start: f64, t_end: f64) -> (TopoEdge, TopoVertex) {
    let start = curve.evaluate_d1(t_start).0;
    (
        TopoEdge {
            id,
            start_vertex_id: vertex,
            end_vertex_id: vertex + 1000,
            curve_3d: curve,
            t_start,
            t_end,
            same_sense: true,
            tolerance: 1e-6,
            provenance_feature: format!("wp21_1_edge_{id}"),
        },
        TopoVertex {
            id: vertex,
            point: start,
            tolerance: 1e-6,
        },
    )
}

/// A 40 x 20 x 10 plate plus six exact curved edges:
///
/// * `101`/`102` the **same** circle twice (a dedupe control),
/// * `103` an open quarter circle of radius 5 in the XZ plane (front view -> a real circular arc),
/// * `104` a full circle of radius 4 in the XZ plane (isometric view -> ellipse of ratio 1/sqrt(3)),
/// * `105` a full ellipse 6 x 3 in the XY plane (top view -> a real ellipse),
/// * `106` a cubic B-spline in the XZ plane (front view -> a real SPLINE through projected poles).
///
/// The plate supplies the triangle mesh the visibility ray-cast needs; the six exact edges are the
/// only curved geometry, so every curved entity in the output has to come from here.
fn fixture_plate() -> BRepSolid {
    let outline = vec![[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]];
    let mut solid = extrude_polygon_brep(&outline, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 10.0, 0.0, "WP21_1_PLATE")
        .expect("the plate fixture must extrude");

    // The plate's front face is y = 0: a circle whose plane normal is +Y is seen head-on there.
    let xz = |center: [f64; 3]| Axis2Placement3D::new(center.into(), [0.0, 1.0, 0.0].into(), [1.0, 0.0, 0.0].into());
    let xy = |center: [f64; 3]| Axis2Placement3D::new(center.into(), [0.0, 0.0, 1.0].into(), [1.0, 0.0, 0.0].into());

    let mut edges: BTreeMap<u32, TopoEdge> = BTreeMap::new();
    let mut vertices: BTreeMap<u32, TopoVertex> = BTreeMap::new();
    let mut next_vertex = 1u32;
    let push = |id: u32,
                curve: ExactCurve3D,
                t_start: f64,
                t_end: f64,
                edges: &mut BTreeMap<u32, TopoEdge>,
                vertices: &mut BTreeMap<u32, TopoVertex>,
                next_vertex: &mut u32| {
        let (e, v) = make_edge(id, *next_vertex, curve, t_start, t_end);
        *next_vertex += 1;
        vertices.insert(v.id, v);
        edges.insert(id, e);
    };

    let coincident = ExactCurve3D::Circle {
        placement: xz([10.0, 0.0, 5.0]),
        radius: FULL_CIRCLE_RADIUS,
    };
    push(
        101,
        coincident.clone(),
        0.0,
        std::f64::consts::TAU,
        &mut edges,
        &mut vertices,
        &mut next_vertex,
    );
    push(
        102,
        coincident,
        0.0,
        std::f64::consts::TAU,
        &mut edges,
        &mut vertices,
        &mut next_vertex,
    );
    push(
        103,
        ExactCurve3D::Circle {
            placement: xz(QUARTER_ARC_CENTER),
            radius: QUARTER_ARC_RADIUS,
        },
        0.0,
        std::f64::consts::FRAC_PI_2,
        &mut edges,
        &mut vertices,
        &mut next_vertex,
    );
    push(
        104,
        ExactCurve3D::Circle {
            placement: xz([30.0, 0.0, 5.0]),
            radius: ISO_CIRCLE_RADIUS,
        },
        0.0,
        std::f64::consts::TAU,
        &mut edges,
        &mut vertices,
        &mut next_vertex,
    );
    push(
        105,
        ExactCurve3D::Ellipse {
            placement: xy([20.0, 10.0, 10.0]),
            semi_axis_1: 6.0,
            semi_axis_2: 3.0,
        },
        0.0,
        std::f64::consts::TAU,
        &mut edges,
        &mut vertices,
        &mut next_vertex,
    );
    push(
        106,
        ExactCurve3D::BSplineWithKnots {
            degree: 3,
            control_points: SPLINE_POLES.iter().map(|p| (*p).into()).collect(),
            weights: None,
            unique_knots: vec![0.0, 0.5, 1.0],
            knot_multiplicities: vec![4, 1, 4],
            is_closed: false,
        },
        0.0,
        1.0,
        &mut edges,
        &mut vertices,
        &mut next_vertex,
    );

    solid.exact_brep = Some(ExactManifoldSolidBRep {
        name: "WP21_1_PLATE".to_string(),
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

// ---------------------------------------------------------------------------
// Criterion `dxf_has_native_arc_ellipse_spline`
// ---------------------------------------------------------------------------

#[test]
fn dxf_has_native_arc_ellipse_spline() {
    let solid = fixture_plate();
    let spec = DrawingSpec {
        part_name: "WP21_1".to_string(),
        ..Default::default()
    };
    let export = AnalyticalHlrEngine::export_drawing_dxf(&solid, &[], &spec);
    let entities = dxf_entities(&export.text);
    let sheet_scale = 1.0 / export.scale_denominator as f64;
    let front = ViewBasis::for_view(OrthoProjectionView::Front);

    // --- SPLINE: a B-spline edge must be a native SPLINE whose poles are the projected model poles.
    // This comes first because it also fixes the drawing's placement translation, which the other
    // checks reuse: the poles are compared in **shape** (uniform scale + translation), so nothing
    // here depends on where the layout put the view.
    let splines = of_kind(&entities, "SPLINE");
    assert!(
        !splines.is_empty(),
        "a B-spline edge must be written as a native SPLINE, not chords: {} DXF bytes carry no SPLINE record",
        export.text.len()
    );
    let spline = *splines
        .iter()
        // Group 71 is the **degree** in the DXF specification (group 70 is the bit-coded flag
        // word); reading 70 here would repeat the writer's old off-by-one convention (review B1).
        .find(|g| group(g, 71).map(|d| (d - 3.0).abs() < 1e-9).unwrap_or(false))
        .expect("a degree-3 SPLINE must be present");
    let poles_u = groups(spline, 10);
    let poles_v = groups(spline, 20);
    assert_eq!(poles_u.len(), SPLINE_POLES.len(), "one pole per model control point");
    assert_eq!(poles_u.len(), poles_v.len());
    assert_eq!(
        group(spline, 73).map(|n| n as usize),
        Some(SPLINE_POLES.len()),
        "the SPLINE header must declare the control-point count (group 73, per the DXF spec)"
    );
    let view_poles: Vec<(f64, f64)> = SPLINE_POLES
        .iter()
        .map(|p| {
            let q = front.project((*p).into());
            (q.x, q.y)
        })
        .collect();
    // Independent scale estimate from the pole span: no reliance on the writer's own arithmetic.
    let dx_view = view_poles[1].0 - view_poles[0].0;
    let dy_view = view_poles[1].1 - view_poles[0].1;
    let d_view = (dx_view * dx_view + dy_view * dy_view).sqrt();
    let dx_dxf = poles_u[1] - poles_u[0];
    let dy_dxf = poles_v[1] - poles_v[0];
    let d_dxf = (dx_dxf * dx_dxf + dy_dxf * dy_dxf).sqrt();
    let measured_scale = d_dxf / d_view;
    assert!(
        (measured_scale - sheet_scale).abs() < 1e-6,
        "the SPLINE poles must be scaled by the drawing scale {sheet_scale}, measured {measured_scale}"
    );
    let tx = poles_u[0] - measured_scale * view_poles[0].0;
    let ty = poles_v[0] - measured_scale * view_poles[0].1;
    for (index, (vx, vy)) in view_poles.iter().enumerate() {
        let ex = tx + measured_scale * vx;
        let ey = ty + measured_scale * vy;
        assert!(
            (poles_u[index] - ex).abs() < 1e-3 && (poles_v[index] - ey).abs() < 1e-3,
            "SPLINE pole {index} must be the projected model control point {:?} -> ({ex:.6}, {ey:.6}), \
             got ({:.6}, {:.6})",
            SPLINE_POLES[index],
            poles_u[index],
            poles_v[index]
        );
    }

    // --- CIRCLE: the head-on full circle of radius 3, at the model radius (scaled) ---
    let circles = of_kind(&entities, "CIRCLE");
    let paper_full_circle = FULL_CIRCLE_RADIUS * measured_scale;
    let circle = circles
        .iter()
        .find(|g| {
            group(g, 40)
                .map(|r| (r - paper_full_circle).abs() < 1e-6)
                .unwrap_or(false)
        })
        .unwrap_or_else(|| {
            panic!(
                "expected a CIRCLE of the model radius {FULL_CIRCLE_RADIUS} scaled to \
                 {paper_full_circle:.6}, got radii {:?}",
                circles.iter().filter_map(|g| group(g, 40)).collect::<Vec<_>>()
            )
        });
    let model_center = front.project([10.0, 0.0, 5.0].into());
    let expect_x = tx + measured_scale * model_center.x;
    let expect_y = ty + measured_scale * model_center.y;
    assert!(
        (group(circle, 10).unwrap() - expect_x).abs() < 1e-3 && (group(circle, 20).unwrap() - expect_y).abs() < 1e-3,
        "the CIRCLE centre must be the projected model centre ({expect_x:.6}, {expect_y:.6}), got \
         ({:.6}, {:.6})",
        group(circle, 10).unwrap(),
        group(circle, 20).unwrap()
    );

    // --- ARC: the open quarter circle must be a native ARC of radius 5 spanning exactly 90 deg ---
    let arcs = of_kind(&entities, "ARC");
    assert!(
        !arcs.is_empty(),
        "an open circular edge must be written as a native ARC, not chords: the drawing has {} \
         LINE records and no ARC",
        of_kind(&entities, "LINE").len()
    );
    let paper_arc_radius = QUARTER_ARC_RADIUS * measured_scale;
    let arc = arcs
        .iter()
        .find(|g| {
            group(g, 40)
                .map(|r| (r - paper_arc_radius).abs() < 1e-6)
                .unwrap_or(false)
        })
        .unwrap_or_else(|| {
            panic!(
                "no ARC carries the model radius {QUARTER_ARC_RADIUS} scaled to {paper_arc_radius:.6}: \
                 {:?}",
                arcs.iter().filter_map(|g| group(g, 40)).collect::<Vec<_>>()
            )
        });
    let start = group(arc, 50).expect("ARC start angle");
    let end = group(arc, 51).expect("ARC end angle");
    let sweep = (end - start).rem_euclid(360.0);
    assert!(
        (sweep - 90.0).abs() < 1e-6,
        "the quarter circle must span 90 degrees (DXF 50/51 are degrees), got {sweep} deg from \
         {start} to {end}"
    );
    let arc_center = front.project(QUARTER_ARC_CENTER.into());
    let expect_arc_x = tx + measured_scale * arc_center.x;
    let expect_arc_y = ty + measured_scale * arc_center.y;
    assert!(
        (group(arc, 10).unwrap() - expect_arc_x).abs() < 1e-3 && (group(arc, 20).unwrap() - expect_arc_y).abs() < 1e-3,
        "the ARC centre must be the projected model centre ({expect_arc_x:.6}, {expect_arc_y:.6}), \
         got ({:.6}, {:.6})",
        group(arc, 10).unwrap(),
        group(arc, 20).unwrap()
    );

    // --- ELLIPSE: the isometric projection of a radius-4 circle has minor/major = 1/sqrt(3) ---
    let iso = ViewBasis::for_view(OrthoProjectionView::Iso);
    let expected_ratio = [0.0, 1.0, 0.0]
        .iter()
        .zip(iso.view_dir.iter())
        .map(|(a, b)| a * b)
        .sum::<f64>()
        .abs();
    assert!(
        (expected_ratio - 1.0 / 3.0_f64.sqrt()).abs() < 1e-12,
        "control: a Y-normal circle is compressed by 1/sqrt(3) in the isometric view, got {expected_ratio}"
    );
    let ellipses = of_kind(&entities, "ELLIPSE");
    let paper_iso_major = ISO_CIRCLE_RADIUS * measured_scale;
    let iso_ellipse = ellipses
        .iter()
        .find(|g| {
            let major = (group(g, 11).unwrap().powi(2) + group(g, 21).unwrap().powi(2)).sqrt();
            (major - paper_iso_major).abs() < 1e-6
        })
        .unwrap_or_else(|| {
            panic!(
                "no ELLIPSE carries the isometric major semi-axis {paper_iso_major:.6}; ellipses seen: {:?}",
                ellipses
                    .iter()
                    .map(|g| (group(g, 11).unwrap(), group(g, 21).unwrap(), group(g, 40).unwrap()))
                    .collect::<Vec<_>>()
            )
        });
    let measured_ratio = group(iso_ellipse, 40).expect("ELLIPSE minor/major ratio");
    assert!(
        (measured_ratio - expected_ratio).abs() < 1e-6,
        "the isometric ellipse's minor/major ratio must equal |n.dot(view_dir)| = 1/sqrt(3) = \
         {expected_ratio:.9}, got {measured_ratio:.9}"
    );
}

// ---------------------------------------------------------------------------
// WP-21.1: `dedupe_curves` must merge coincident geometry of *every* curve kind
// ---------------------------------------------------------------------------

#[test]
fn dedupe_merges_coincident_curves_of_every_kind() {
    let solid = fixture_plate();

    // Control: the two coincident full circles already collapse in the view that sees them head-on.
    let front = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Front);
    let front_circles: Vec<f64> = front
        .curves
        .iter()
        .filter_map(|c| match c {
            HlrCurve2D::Circle { radius, .. } => Some(*radius),
            _ => None,
        })
        .filter(|r| (*r - FULL_CIRCLE_RADIUS).abs() < 1e-6)
        .collect();
    assert_eq!(
        front_circles.len(),
        1,
        "control: two coincident circles must be drawn once, got {front_circles:?}"
    );

    // The same two circles seen edge-on from the top are two coincident *polylines*. The merge has
    // to cover that kind as well (it used to key circles/ellipses/arcs only, so every edge-on
    // through-feature was drawn twice).
    let top = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Top);
    let edge_on: Vec<Vec<(f64, f64)>> = top
        .curves
        .iter()
        .filter_map(|c| match c {
            HlrCurve2D::Polyline { points, .. } if points.len() == 2 => {
                let a = (points[0].x, points[0].y);
                let b = (points[1].x, points[1].y);
                // The circle of radius 3 centred at x = 10 projects to the segment x in [7, 13] at
                // y = 0 (the top view's v axis is the world Y).
                let on_axis = a.1.abs() < 1e-6 && b.1.abs() < 1e-6;
                let spans = (a.0.min(b.0) - 7.0).abs() < 1e-6 && (a.0.max(b.0) - 13.0).abs() < 1e-6;
                (on_axis && spans).then_some(vec![a, b])
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        edge_on.len(),
        1,
        "two coincident circles seen edge-on must yield exactly one polyline, got {} ({edge_on:?})",
        edge_on.len()
    );
}

/// Persist an exported DXF next to the other evidence so an independent, spec-compliant reader can
/// be pointed at the exact bytes the writer produced (review B1/B2 were found that way).
fn write_evidence(name: &str, text: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-21.1/raw");
    std::fs::create_dir_all(&dir).expect("evidence directory");
    std::fs::write(dir.join(name), text).expect("evidence file");
}

// ---------------------------------------------------------------------------
// Review B1: the SPLINE group codes must be the **DXF specification's**, not the writer's own
// convention. Every number below is read the way a spec-compliant reader reads it:
//
//   Autodesk DXF reference, SPLINE entity:  70 = spline flag (bit coded: 1 closed, 2 periodic,
//   4 rational, 8 planar, 16 linear), 71 = degree, 72 = number of knots, 73 = number of control
//   points, 74 = number of fit points, 40 = one knot value per knot, 41 = one weight per control
//   point (rational only), 42/43/44 = knot / control-point / fit tolerance.
//   A clamped B-spline with `c` control points of degree `p` carries `c + p + 1` knots
//   (ezdxf: `required_knot_values(count, order) = count + order`, order = degree + 1).
//
// The previous revision wrote 70 = degree and shifted the rest by one group code, so a compliant
// reader saw "degree = 5, control points = 0" — and the old assertion `group(72) == 5` agreed with
// the writer's own off-by-one convention instead of catching it.
// ---------------------------------------------------------------------------

#[test]
fn spline_group_codes_follow_the_dxf_spec() {
    let solid = fixture_plate();
    let spec = DrawingSpec {
        part_name: "WP21_1".to_string(),
        ..Default::default()
    };
    let export = AnalyticalHlrEngine::export_drawing_dxf(&solid, &[], &spec);
    write_evidence("wp_21_1_drawing.dxf", &export.text);
    let entities = dxf_entities(&export.text);
    let splines = of_kind(&entities, "SPLINE");
    assert!(!splines.is_empty(), "the drawing must carry a native SPLINE");
    let spline = *splines
        .iter()
        .find(|g| group(g, 71).map(|degree| (degree - 3.0).abs() < 1e-9).unwrap_or(false))
        .expect("group 71 must be the degree, and a degree-3 spline must be present");

    let flags = group(spline, 70).expect("group 70 must be the spline flag");
    assert!(
        flags == 0.0 || flags == 4.0,
        "group 70 is the bit-coded flag word (0, or 4 = rational); got {flags}"
    );
    let degree = group(spline, 71).expect("group 71") as usize;
    let knot_count = group(spline, 72).expect("group 72") as usize;
    let control_count = group(spline, 73).expect("group 73") as usize;
    let fit_count = group(spline, 74).expect("group 74");
    assert_eq!(degree, 3, "the fixture B-spline is cubic");
    assert_eq!(
        control_count,
        SPLINE_POLES.len(),
        "group 73 is the number of control points"
    );
    assert_eq!(fit_count, 0.0, "group 74 counts fit points; this spline has none");
    // The knots-count relation of a clamped B-spline (spec + ezdxf `required_knot_values`).
    assert_eq!(
        knot_count,
        control_count + degree + 1,
        "group 72 is the number of knots = control points + degree + 1 = {control_count} + {degree} + 1"
    );
    assert_eq!(
        groups(spline, 40).len(),
        knot_count,
        "there must be exactly one group-40 value per declared knot"
    );

    // The knots are shape parameters, not projected geometry: they must equal the model's own
    // flattened knot vector to file precision (they are written with 9 decimals).
    let model_knots = vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
    let file_knots = groups(spline, 40);
    assert_eq!(file_knots.len(), model_knots.len());
    for (index, (file, model)) in file_knots.iter().zip(model_knots.iter()).enumerate() {
        assert!(
            (file - model).abs() < 1e-9,
            "knot {index} must be the model's {model}, got {file}"
        );
    }

    // A non-rational spline must not carry group-41 weights, and its rational flag must be clear.
    let weight_groups = groups(spline, 41);
    assert!(
        weight_groups.is_empty(),
        "a non-rational spline must not write weights, got {weight_groups:?}"
    );
    assert_eq!(flags, 0.0, "the rational bit must stay clear for a polynomial B-spline");

    // Control points, read from groups 10/20 with spec semantics: their **shape** must be the
    // projected model poles (pairwise distances, so nothing depends on where the view was placed).
    let poles_u = groups(spline, 10);
    let poles_v = groups(spline, 20);
    assert_eq!(poles_u.len(), SPLINE_POLES.len());
    assert_eq!(poles_u.len(), poles_v.len());
    let sheet_scale = 1.0 / export.scale_denominator as f64;
    let front = ViewBasis::for_view(OrthoProjectionView::Front);
    let view_poles: Vec<(f64, f64)> = SPLINE_POLES
        .iter()
        .map(|p| {
            let q = front.project((*p).into());
            (q.x, q.y)
        })
        .collect();
    for a in 0..view_poles.len() {
        for b in (a + 1)..view_poles.len() {
            let dx_view = view_poles[a].0 - view_poles[b].0;
            let dy_view = view_poles[a].1 - view_poles[b].1;
            let dx_file = poles_u[a] - poles_u[b];
            let dy_file = poles_v[a] - poles_v[b];
            let expected = sheet_scale * (dx_view * dx_view + dy_view * dy_view).sqrt();
            let measured = (dx_file * dx_file + dy_file * dy_file).sqrt();
            assert!(
                (measured - expected).abs() < 1e-5,
                "control-point distance {a}-{b} must be {expected:.6} (model x scale), got {measured:.6}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Review B7 (closing item): the report claimed "5 parent curves -> 2 arcs" for the `fixture_plate`
// front view without a test behind it. This is that test, and it also covers the detail view's
// "fully outside -> dropped" branch, which nothing else exercised.
// ---------------------------------------------------------------------------

#[test]
fn detail_view_over_the_five_curve_plate_drops_what_lies_outside() {
    let solid = fixture_plate();
    let front = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Front);
    let kinds: Vec<&str> = front
        .curves
        .iter()
        .map(|c| match c {
            HlrCurve2D::Circle { .. } => "Circle",
            HlrCurve2D::Ellipse { .. } => "Ellipse",
            HlrCurve2D::Arc { .. } => "Arc",
            HlrCurve2D::Spline { .. } => "Spline",
            HlrCurve2D::Polyline { .. } => "Polyline",
        })
        .collect();
    assert_eq!(
        kinds.len(),
        5,
        "control: the plate's front view carries five curves ({}), got {kinds:?}",
        kinds.join(", ")
    );
    // A detail circle around the radius-4 circle at (30, 5): it must keep the clipped arcs and drop
    // the curves that lie entirely outside it (the radius-3 circle at x = 10, the quarter arc at
    // x = 20, the edge-on ellipse segment and the B-spline at x <= 22).
    let spec = DetailViewSpec {
        parent: OrthoProjectionView::Front,
        center: Point2::new(33.0, 5.0),
        radius_mm: 2.0,
        scale: 2.0,
        label: "DETAIL D".to_string(),
    };
    let detail = AnalyticalHlrEngine::detail_view(&front, &spec).expect("the detail view must build");
    let arcs = detail
        .curves
        .iter()
        .filter(|c| matches!(c, HlrCurve2D::Arc { .. }))
        .count();
    let mut sweeps: Vec<f64> = Vec::new();
    for curve in &detail.curves {
        if let HlrCurve2D::Arc {
            start_angle_rad,
            end_angle_rad,
            ..
        } = curve
        {
            sweeps.push((end_angle_rad - start_angle_rad).to_degrees().abs());
        }
    }
    let total: f64 = sweeps.iter().sum();
    assert_eq!(
        detail.curves.len(),
        arcs,
        "nothing but clipped arcs of the radius-4 circle may survive this detail circle"
    );
    assert!(
        arcs >= 1,
        "the radius-4 circle must be clipped into at least one arc, got {arcs}"
    );
    assert!(
        detail.curves.len() < kinds.len(),
        "the curves outside the detail circle must be dropped: {} in, {} out",
        kinds.len(),
        detail.curves.len()
    );
    // The radius-3 circle lies entirely outside this detail circle: if it survived, the
    // "drop what is outside" branch is broken.
    assert!(
        !detail
            .curves
            .iter()
            .any(|c| matches!(c, HlrCurve2D::Arc { semi_major, .. } if (semi_major - 3.0).abs() < 1e-9)),
        "the radius-3 circle is outside the detail circle and must not appear as an arc"
    );
    // Every surviving piece still lies inside the detail circle (memory side; the DXF side is
    // covered by `detail_view_dxf_keeps_every_curve_inside_its_boundary_circle`).
    for curve in &detail.curves {
        if let HlrCurve2D::Arc {
            center,
            semi_major,
            semi_minor,
            rotation_rad,
            start_angle_rad,
            end_angle_rad,
            ..
        } = curve
        {
            assert!(
                (semi_major - 4.0).abs() < 1e-9 && (semi_minor - 4.0).abs() < 1e-9,
                "the surviving arcs are arcs of the model radius-4 circle, got {semi_major}/{semi_minor}"
            );
            for phi in [*start_angle_rad, *end_angle_rad] {
                let point = HlrCurve2D::arc_point_at(*center, *semi_major, *semi_minor, *rotation_rad, phi);
                let distance = (point - spec.center).norm();
                assert!(
                    distance <= spec.radius_mm + 1e-9,
                    "an arc end lies {distance} mm from the detail centre, outside {} mm",
                    spec.radius_mm
                );
            }
        }
    }
    let summary = format!(
        "fixture: wp_21_1_drawing::fixture_plate (front view)
in curves = {} ({})
         detail centre = ({}, {}) radius = {} mm scale = {}
out curves = {} (all Arc)
         arc sweeps = {:?} deg
total sweep = {:.6} deg
in minus out = {} (counting difference: the arcs come from the radius-4 circle)
",
        kinds.len(),
        kinds.join(", "),
        spec.center.x,
        spec.center.y,
        spec.radius_mm,
        spec.scale,
        detail.curves.len(),
        sweeps,
        total,
        kinds.len() - detail.curves.len()
    );
    write_evidence("detail_view_five_curve_fixture.log", &summary);
}
