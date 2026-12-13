//! WP-21.1 — stepped section, detail view, assembly hatch, projection angle, center lines and the
//! simplified thread representation.
//!
//! As in `wp_21_1_drawing.rs`, every assertion is geometric: a measured cut area (shoelace on the
//! emitted loops), a measured hatch direction (`atan2` of the emitted segments), a distance from
//! the thread axis, an arc sweep. Nothing here trusts a count of entities.

use aether_kernel::brep::{extrude_polygon_brep, BRepFace, BRepSolid};
use aether_kernel::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, TopoEdge, TopoShell, TopoVertex,
};
use aether_kernel::hlr_drafting::{
    assembly_hatch_angle, assembly_section_hatch, center_marks, export_detail_view_dxf, export_stepped_section_dxf,
    simplified_thread_end_view, simplified_thread_lines, AnalyticalHlrEngine, AssemblySectionPart, DetailViewSpec,
    HalfSectionSide, HlrCurve2D, OrthoProjectionView, ProjectionAngle, SectionPlane, SimplifiedThreadSpec,
    SteppedDirection, SteppedSectionSpec, SteppedSectionStep, ViewBasis, ADJACENT_HATCH_ANGLE_STEP_RAD,
    SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO,
};
use nalgebra::Point2;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// fixtures
// ---------------------------------------------------------------------------

/// Concatenate the triangle meshes of two prisms into one `BRepSolid`.
///
/// The section tracer works on the triangle mesh, and the section of a two-body part is the union of
/// the two cuts, which is exactly what an assembly-style stepped section needs to distinguish.
fn merge_meshes(name: &str, base: &BRepSolid, extra: &BRepSolid) -> BRepSolid {
    let mut solid = base.clone();
    let offset = solid.vertices.len();
    solid.vertices.extend(extra.vertices.iter().copied());
    let first_face = solid.faces.iter().map(|f| f.face_id).max().unwrap_or(0) + 1;
    let mut next_edge = solid.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
    for (face_index, face) in extra.faces.iter().enumerate() {
        let mut cloned: BRepFace = face.clone();
        cloned.face_id = first_face + face_index as u32;
        cloned.triangles = cloned
            .triangles
            .iter()
            .map(|tri| [tri[0] + offset, tri[1] + offset, tri[2] + offset])
            .collect();
        solid.faces.push(cloned);
    }
    for edge in &extra.edges {
        let mut cloned = edge.clone();
        cloned.edge_id = next_edge;
        next_edge += 1;
        solid.edges.push(cloned);
    }
    solid.name = name.to_string();
    solid.bbox_min = [
        solid.bbox_min[0].min(extra.bbox_min[0]),
        solid.bbox_min[1].min(extra.bbox_min[1]),
        solid.bbox_min[2].min(extra.bbox_min[2]),
    ];
    solid.bbox_max = [
        solid.bbox_max[0].max(extra.bbox_max[0]),
        solid.bbox_max[1].max(extra.bbox_max[1]),
        solid.bbox_max[2].max(extra.bbox_max[2]),
    ];
    solid
}

/// A stepped part: a tall block `30 x 30 x 20` at X 0..30 and a short block `30 x 30 x 10` at X
/// 30..60. A Z section at 15 cuts only the tall block; at 5 it cuts both.
fn stepped_part() -> BRepSolid {
    // Three blocks of 30 mm depth (Y) with 2 mm gaps in X, so every cut loop is a separate body:
    //
    //   TALL    X  0..20, Z 0..20  -> the only block a Z = 15 plane reaches
    //   MIDDLE  X 22..28, Z 0..10
    //   RIGHT   X 30..60, Z 0..10
    //
    // The fixture is built this way on purpose: within the first strip (X 0..30) the Z = 5 cut is
    // 26 x 30 = 780 mm^2 while the Z = 15 cut is 20 x 30 = 600 mm^2, so a "stepped" section that
    // quietly cuts every strip with the same plane cannot reproduce the asserted areas.
    let block = |x0: f64, x1: f64, height: f64, name: &str| -> BRepSolid {
        extrude_polygon_brep(
            &[[x0, 0.0], [x1, 0.0], [x1, 30.0], [x0, 30.0]],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            height,
            0.0,
            name,
        )
        .expect("block")
    };
    let tall = block(0.0, 20.0, 20.0, "TALL");
    let middle = block(22.0, 28.0, 10.0, "MIDDLE");
    let right = block(30.0, 60.0, 10.0, "RIGHT");
    let merged = merge_meshes("STEPPED", &tall, &middle);
    merge_meshes("STEPPED", &merged, &right)
}

/// An **independent** Sutherland–Hodgman clip of a closed loop to a strip on the `u` axis.
///
/// The test uses this to build the reference geometry a stepped-section region must equal; it is
/// deliberately its own implementation, not a call into the module under test.
fn clip_strip(loop_points: &[Point2<f64>], from: f64, to: f64) -> Vec<Point2<f64>> {
    let clip = |polygon: &[Point2<f64>], level: f64, keep_above: bool| -> Vec<Point2<f64>> {
        let mut out: Vec<Point2<f64>> = Vec::new();
        if polygon.is_empty() {
            return out;
        }
        let inside = |p: &Point2<f64>| if keep_above { p.x >= level } else { p.x <= level };
        for index in 0..polygon.len() {
            let current = polygon[index];
            let previous = polygon[(index + polygon.len() - 1) % polygon.len()];
            if inside(&current) != inside(&previous) {
                let delta = current.x - previous.x;
                let t = if delta.abs() > 1e-300 {
                    (level - previous.x) / delta
                } else {
                    0.0
                };
                out.push(Point2::from(previous.coords * (1.0 - t) + current.coords * t));
            }
            if inside(&current) {
                out.push(current);
            }
        }
        out
    };
    let lower = clip(loop_points, from, true);
    if lower.is_empty() {
        return lower;
    }
    clip(&lower, to, false)
}

/// Every point of every loop of a cut, clipped to the strip, sorted so two implementations that
/// only disagree on vertex order still compare equal.
fn reference_points(solid: &BRepSolid, plane_z: f64, from: f64, to: f64) -> Vec<(i64, i64)> {
    let slice = AnalyticalHlrEngine::section_view_2d(solid, 2, plane_z);
    let mut points: Vec<(i64, i64)> = Vec::new();
    for lp in &slice.loops {
        let clipped = clip_strip(lp, from, to);
        if clipped.len() >= 3 {
            for p in clipped {
                points.push(((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64));
            }
        }
    }
    points.sort_unstable();
    points
}

fn region_points(loops: &[Vec<Point2<f64>>]) -> Vec<(i64, i64)> {
    let mut points: Vec<(i64, i64)> = loops
        .iter()
        .flat_map(|lp| {
            lp.iter()
                .map(|p| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64))
        })
        .collect();
    points.sort_unstable();
    points
}

/// Two separate plates in one solid: `A` at Y 0..10 and `B` at Y 10..20, both cut by a Z plane.
fn two_plate_assembly() -> (BRepSolid, BRepSolid) {
    let a = extrude_polygon_brep(
        &[[0.0, 0.0], [40.0, 0.0], [40.0, 10.0], [0.0, 10.0]],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        20.0,
        0.0,
        "PLATE_A",
    )
    .expect("plate A");
    let b = extrude_polygon_brep(
        &[[0.0, 10.0], [40.0, 10.0], [40.0, 20.0], [0.0, 20.0]],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        20.0,
        0.0,
        "PLATE_B",
    )
    .expect("plate B");
    (a, b)
}

const DETAIL_CIRCLE_RADIUS: f64 = 3.0;
const SPLINE_POLES: [[f64; 3]; 5] = [
    [30.0, 0.0, 8.0],
    [34.0, 0.0, 12.0],
    [40.0, 0.0, 4.0],
    [46.0, 0.0, 12.0],
    [50.0, 0.0, 8.0],
];

/// A plate carrying one head-on circle (for the detail view's conic clipping) and one cubic
/// B-spline far away from it (for the detail view's honest refusal).
fn detail_part() -> BRepSolid {
    let mut solid = extrude_polygon_brep(
        &[[0.0, 0.0], [60.0, 0.0], [60.0, 20.0], [0.0, 20.0]],
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        10.0,
        0.0,
        "DETAIL_PART",
    )
    .expect("detail plate");
    let xz = |center: [f64; 3]| Axis2Placement3D::new(center.into(), [0.0, 1.0, 0.0].into(), [1.0, 0.0, 0.0].into());
    let mut edges: BTreeMap<u32, TopoEdge> = BTreeMap::new();
    let mut vertices: BTreeMap<u32, TopoVertex> = BTreeMap::new();
    let circle = ExactCurve3D::Circle {
        placement: xz([10.0, 0.0, 5.0]),
        radius: DETAIL_CIRCLE_RADIUS,
    };
    let spline = ExactCurve3D::BSplineWithKnots {
        degree: 3,
        control_points: SPLINE_POLES.iter().map(|p| (*p).into()).collect(),
        weights: None,
        unique_knots: vec![0.0, 0.5, 1.0],
        knot_multiplicities: vec![4, 1, 4],
        is_closed: false,
    };
    for (id, curve, t_end) in [(201u32, circle, std::f64::consts::TAU), (202u32, spline, 1.0)] {
        let start = curve.evaluate_d1(0.0).0;
        vertices.insert(
            id,
            TopoVertex {
                id,
                point: start,
                tolerance: 1e-6,
            },
        );
        edges.insert(
            id,
            TopoEdge {
                id,
                start_vertex_id: id,
                end_vertex_id: id + 1000,
                curve_3d: curve,
                t_start: 0.0,
                t_end,
                same_sense: true,
                tolerance: 1e-6,
                provenance_feature: format!("wp21_1_{id}"),
            },
        );
    }
    solid.exact_brep = Some(ExactManifoldSolidBRep {
        name: "DETAIL_PART".to_string(),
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

fn polygon_area(points: &[Point2<f64>]) -> f64 {
    let mut area = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        area += a.x * b.y - b.x * a.y;
    }
    (area * 0.5).abs()
}

fn region_area(loops: &[Vec<Point2<f64>>]) -> f64 {
    loops.iter().map(|lp| polygon_area(lp)).sum()
}

// ---------------------------------------------------------------------------
// Criterion `stepped_section_and_detail_view_valid`
// ---------------------------------------------------------------------------

#[test]
fn stepped_section_and_detail_view_valid() {
    // ---------- stepped section ----------
    let solid = stepped_part();
    // Control: no single plane cuts both blocks. Z = 15 only reaches the tall block.
    let single = AnalyticalHlrEngine::section_view_2d(&solid, 2, 15.0);
    let single_area = region_area(&single.loops);
    assert!(
        (single_area - 600.0).abs() < 1e-9,
        "control: a Z = 15 section reaches only the tall block = 20 x 30 = 600 mm^2, got {single_area}"
    );
    let full = AnalyticalHlrEngine::section_view_2d(&solid, 2, 5.0);
    let full_area = region_area(&full.loops);
    assert!(
        (full_area - 1680.0).abs() < 1e-9,
        "control: a Z = 5 section cuts all three blocks = 56 x 30 = 1680 mm^2, got {full_area}"
    );

    let spec = SteppedSectionSpec {
        axis: 2,
        along: SteppedDirection::U,
        steps: vec![
            SteppedSectionStep {
                from_mm: 0.0,
                to_mm: 30.0,
                offset_mm: 15.0,
            },
            SteppedSectionStep {
                from_mm: 30.0,
                to_mm: 60.0,
                offset_mm: 5.0,
            },
        ],
    };
    let stepped = AnalyticalHlrEngine::stepped_section_view(&solid, &spec).expect("the stepped section must build");
    assert_eq!(stepped.regions.len(), 2, "one region per cut plane");
    let areas: Vec<f64> = stepped.regions.iter().map(|r| region_area(&r.loops)).collect();
    // B4: the two strips must be cut by **two different planes**. `600 != 900` is the assertion a
    // "one plane used twice" implementation cannot satisfy: cutting both strips at Z = 15 gives
    // 600 / 0, and cutting both at Z = 5 gives 780 / 900. The historical 900 + 900 pair happened to
    // be reproducible by "Z = 5 twice", which is exactly what review B4 caught.
    assert!(
        (areas[0] - 600.0).abs() < 1e-9,
        "step 1 (Z = 15, strip X 0..30) must cut only the tall block = 600 mm^2, got {areas:?}"
    );
    assert!(
        (areas[1] - 900.0).abs() < 1e-9,
        "step 2 (Z = 5, strip X 30..60) must cut the right block = 900 mm^2, got {areas:?}"
    );
    assert!(
        (areas[0] - areas[1]).abs() > 1.0,
        "the two steps must cut *different* areas ({areas:?}); equal areas would be satisfiable by \
         one plane used twice"
    );
    // B4 (point-wise): each region must equal the reference slice of **its own** plane clipped to
    // its own strip, vertex by vertex — not merely the same area.
    let expected_first = reference_points(&solid, 15.0, 0.0, 30.0);
    let expected_second = reference_points(&solid, 5.0, 30.0, 60.0);
    assert_eq!(
        region_points(&stepped.regions[0].loops),
        expected_first,
        "step 1 must equal the Z = 15 cut clipped to X 0..30, point by point"
    );
    assert_eq!(
        region_points(&stepped.regions[1].loops),
        expected_second,
        "step 2 must equal the Z = 5 cut clipped to X 30..60, point by point"
    );
    // Every region's geometry must stay inside its own strip — otherwise the strips overlap and the
    // "stepped" section is silently one plane smeared over the sheet.
    for region in &stepped.regions {
        assert!(!region.loops.is_empty(), "region {:?} is empty", region.offset_mm);
        for lp in &region.loops {
            for p in lp {
                assert!(
                    p.x >= region.from_mm - 1e-9 && p.x <= region.to_mm + 1e-9,
                    "region at offset {} leaked out of its strip {}..{}: {p:?}",
                    region.offset_mm,
                    region.from_mm,
                    region.to_mm
                );
            }
        }
    }
    // The first step is the tall block (X 0..20) and the second the right block (X 30..60): a
    // region that silently used the other plane would fail this bbox as well.
    let region_bbox = |loops: &[Vec<Point2<f64>>]| -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for lp in loops {
            for p in lp {
                lo = lo.min(p.x);
                hi = hi.max(p.x);
            }
        }
        (lo, hi)
    };
    assert_eq!(
        region_bbox(&stepped.regions[0].loops),
        (0.0, 20.0),
        "step 1 cuts the tall block, X 0..20"
    );
    assert_eq!(
        region_bbox(&stepped.regions[1].loops),
        (30.0, 60.0),
        "step 2 cuts the right block, X 30..60"
    );

    // The stepped cutting trace alternates the two offsets and jumps exactly at the step boundary.
    let trace: Vec<(f64, f64)> = stepped.cut_polyline.iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(
        trace,
        vec![(0.0, 15.0), (30.0, 15.0), (30.0, 5.0), (60.0, 5.0)],
        "the cutting trace must run at each offset and jump at X = 30, got {trace:?}"
    );
    // The stepped section must cut strictly more than the single plane it replaces.
    let stepped_total: f64 = areas.iter().sum();
    assert!(
        stepped_total > single_area + 1.0,
        "a stepped section must reveal more than the single plane it replaces ({stepped_total} vs {single_area})"
    );

    // Honesty: a non-contiguous spec is refused and names why.
    let broken = SteppedSectionSpec {
        axis: 2,
        along: SteppedDirection::U,
        steps: vec![
            SteppedSectionStep {
                from_mm: 0.0,
                to_mm: 20.0,
                offset_mm: 15.0,
            },
            SteppedSectionStep {
                from_mm: 30.0,
                to_mm: 60.0,
                offset_mm: 5.0,
            },
        ],
    };
    let error = AnalyticalHlrEngine::stepped_section_view(&solid, &broken)
        .expect_err("a non-contiguous stepped section must be refused");
    assert!(
        error.contains("contiguous"),
        "the refusal must name the contiguity rule: {error}"
    );
    let one_step = SteppedSectionSpec {
        axis: 2,
        along: SteppedDirection::U,
        steps: vec![SteppedSectionStep {
            from_mm: 0.0,
            to_mm: 60.0,
            offset_mm: 5.0,
        }],
    };
    assert!(
        AnalyticalHlrEngine::stepped_section_view(&solid, &one_step).is_err(),
        "one step is a plain section, not a stepped section"
    );

    // The standalone DXF carries the hatch of both steps and the cutting trace.
    let dxf = export_stepped_section_dxf(&solid, &spec, 4.0).expect("the stepped DXF must build");
    assert!(dxf.contains("STEPPED SECTION Z"), "the view must be labelled");
    assert_eq!(
        dxf.matches("STEP ").count(),
        2,
        "one label per step is required, got {}",
        dxf.matches("STEP ").count()
    );
    assert!(dxf.contains("SECTION_LINE"), "the stepped cutting trace must be drawn");

    // ---------- detail view ----------
    let part = detail_part();
    let front = AnalyticalHlrEngine::project_view(&part, OrthoProjectionView::Front);
    let spec = DetailViewSpec {
        parent: OrthoProjectionView::Front,
        center: Point2::new(11.5, 5.0),
        radius_mm: 2.0,
        scale: 2.0,
        label: "DETAIL B".to_string(),
    };
    let detail = AnalyticalHlrEngine::detail_view(&front, &spec).expect("the detail view must build");
    assert!(!detail.curves.is_empty(), "the detail view must keep the clipped conic");
    assert!(
        (detail.boundary_radius_mm - 4.0).abs() < 1e-12,
        "a 2 mm detail circle at scale 2 has a 4 mm boundary, got {}",
        detail.boundary_radius_mm
    );
    // Every emitted piece must lie inside the detail circle (the clipping is real, not a bbox crop).
    let mut swept = 0.0_f64;
    for curve in &detail.curves {
        match curve {
            HlrCurve2D::Arc {
                center,
                semi_major,
                semi_minor,
                rotation_rad,
                start_angle_rad,
                end_angle_rad,
                ccw,
                ..
            } => {
                assert!(
                    (semi_major - DETAIL_CIRCLE_RADIUS).abs() < 1e-9
                        && (semi_minor - DETAIL_CIRCLE_RADIUS).abs() < 1e-9,
                    "the clipped piece must stay on the model circle (r = {DETAIL_CIRCLE_RADIUS}), got \
                     {semi_major}/{semi_minor}"
                );
                let mut delta = end_angle_rad - start_angle_rad;
                if *ccw && delta < 0.0 {
                    delta += std::f64::consts::TAU;
                } else if !*ccw && delta > 0.0 {
                    delta -= std::f64::consts::TAU;
                }
                swept += delta.abs();
                for phi in [*start_angle_rad, *end_angle_rad] {
                    let point = HlrCurve2D::arc_point_at(*center, *semi_major, *semi_minor, *rotation_rad, phi);
                    let distance = (point - spec.center).norm();
                    assert!(
                        distance <= spec.radius_mm + 1e-9,
                        "a clipped arc end must lie inside the detail circle, got {distance} > {}",
                        spec.radius_mm
                    );
                }
            }
            other => panic!("unexpected curve kind in the detail view: {other:?}"),
        }
    }
    assert!(
        (swept - std::f64::consts::TAU).abs() > 0.2,
        "the detail circle must actually cut the model circle (swept {swept} of 2pi)"
    );
    for segment in &detail.segments {
        for p in [segment.p1, segment.p2] {
            assert!(
                (p - spec.center).norm() <= spec.radius_mm + 1e-9,
                "a clipped segment end must lie inside the detail circle: {p:?}"
            );
        }
    }

    // Honesty: a detail circle that crosses the B-spline is refused by name, not chorded.
    let spline_spec = DetailViewSpec {
        parent: OrthoProjectionView::Front,
        center: Point2::new(40.0, 6.667),
        radius_mm: 2.0,
        scale: 3.0,
        label: "DETAIL C".to_string(),
    };
    let error = AnalyticalHlrEngine::detail_view(&front, &spline_spec)
        .expect_err("a detail circle that crosses a B-spline must be refused");
    assert!(
        error.contains("B-spline"),
        "the refusal must name the curve kind: {error}"
    );

    // A negative radius or scale is refused as well.
    let mut bad = spec.clone();
    bad.radius_mm = -1.0;
    assert!(AnalyticalHlrEngine::detail_view(&front, &bad).is_err());
    bad = spec.clone();
    bad.scale = 0.0;
    assert!(AnalyticalHlrEngine::detail_view(&front, &bad).is_err());

    let detail_dxf = export_detail_view_dxf(&front, &spec).expect("the detail DXF must build");
    assert!(
        detail_dxf.contains("DETAIL B"),
        "the detail must be labelled in the DXF"
    );
    assert!(detail_dxf.contains("SCALE 2.00:1"), "the detail scale must be printed");
}

// ---------------------------------------------------------------------------
// Criterion `assembly_section_alternates_hatch_angles`
// ---------------------------------------------------------------------------

#[test]
fn assembly_section_alternates_hatch_angles() {
    let (plate_a, plate_b) = two_plate_assembly();
    let parts = [
        AssemblySectionPart::new("A", &plate_a),
        AssemblySectionPart::new("B", &plate_b),
    ];
    let plane = SectionPlane::z(10.0);
    let regions = assembly_section_hatch(&parts, plane, 3.0, std::f64::consts::FRAC_PI_4)
        .expect("the assembly section must build");
    assert_eq!(regions.len(), 2, "one hatch region per part");
    for region in &regions {
        assert!(
            (region.area_mm2 - 400.0).abs() < 1e-9,
            "part {} is 40 x 10 = 400 mm^2, got {}",
            region.part,
            region.area_mm2
        );
        assert!(!region.hatch.is_empty(), "part {} must be hatched", region.part);
    }

    // Measure the hatch direction from the emitted segments, not from the requested angle.
    let measured = |region: &aether_kernel::hlr_drafting::AssemblyHatchRegion| -> f64 {
        let mut angles = Vec::new();
        for (a, b) in &region.hatch {
            let direction = b - a;
            if direction.norm() > 1e-9 {
                let mut angle = direction.y.atan2(direction.x).rem_euclid(std::f64::consts::PI);
                if angle < 0.0 {
                    angle += std::f64::consts::PI;
                }
                angles.push(angle);
            }
        }
        assert!(
            !angles.is_empty(),
            "region {} has no measurable hatch segment",
            region.part
        );
        let first = angles[0];
        for angle in &angles {
            assert!(
                (angle - first).abs() < 1e-9,
                "one part's hatch must run in one direction: {first} vs {angle}"
            );
        }
        first
    };
    let angle_a = measured(&regions[0]);
    let angle_b = measured(&regions[1]);
    assert!(
        (angle_a - std::f64::consts::FRAC_PI_4).abs() < 1e-9,
        "the first part is hatched at 45 deg, measured {:.6} deg",
        angle_a.to_degrees()
    );
    assert!(
        (angle_b - std::f64::consts::FRAC_PI_2).abs() < 1e-9,
        "the second part is hatched at 90 deg, measured {:.6} deg",
        angle_b.to_degrees()
    );
    assert!(
        (angle_b - angle_a - ADJACENT_HATCH_ANGLE_STEP_RAD).abs() < 1e-9,
        "adjacent parts must be 45 deg apart, measured {:.6} deg",
        (angle_b - angle_a).to_degrees()
    );
    // A third part continues the progression (45 / 90 / 135 deg).
    assert!((assembly_hatch_angle(2, std::f64::consts::FRAC_PI_4) - 3.0 * std::f64::consts::FRAC_PI_4).abs() < 1e-12);
    // Refusals: an empty assembly or a zero spacing cannot produce a section.
    assert!(assembly_section_hatch(&[], plane, 3.0, 0.0).is_err());
    assert!(assembly_section_hatch(&parts, plane, 0.0, 0.0).is_err());

    let dxf = aether_kernel::hlr_drafting::export_assembly_section_dxf(&parts, plane, 3.0)
        .expect("the assembly section DXF must build");
    assert_eq!(dxf.matches("PART ").count(), 2, "one label per part is required");
    assert!(
        dxf.contains("HATCH 45.0 DEG") && dxf.contains("HATCH 90.0 DEG"),
        "the DXF must print the hatch angle per part: {}",
        dxf.len()
    );
}

// ---------------------------------------------------------------------------
// Projection angle, half section, center lines and threads
// ---------------------------------------------------------------------------

#[test]
fn projection_angle_places_the_views_on_opposite_sides() {
    let solid = stepped_part();
    let third = AnalyticalHlrEngine::three_view_layout_in_projection(&solid, ProjectionAngle::ThirdAngle, false);
    let first = AnalyticalHlrEngine::three_view_layout_in_projection(&solid, ProjectionAngle::FirstAngle, false);
    fn view(
        layout: &aether_kernel::hlr_drafting::ThreeViewLayout,
        kind: OrthoProjectionView,
    ) -> &aether_kernel::hlr_drafting::HlrPlacedView {
        layout.view(kind).expect("the layout must carry the view")
    }
    let (front_third, top_third, right_third) = (
        view(&third, OrthoProjectionView::Front),
        view(&third, OrthoProjectionView::Top),
        view(&third, OrthoProjectionView::Right),
    );
    let (front_first, top_first, right_first) = (
        view(&first, OrthoProjectionView::Front),
        view(&first, OrthoProjectionView::Top),
        view(&first, OrthoProjectionView::Right),
    );
    assert!(
        top_third.origin.y > front_third.origin.y,
        "third angle: TOP above FRONT ({} vs {})",
        top_third.origin.y,
        front_third.origin.y
    );
    assert!(
        right_third.origin.x > front_third.origin.x,
        "third angle: RIGHT right of FRONT"
    );
    assert!(
        top_first.origin.y < front_first.origin.y,
        "first angle: TOP below FRONT ({} vs {})",
        top_first.origin.y,
        front_first.origin.y
    );
    assert!(
        right_first.origin.x < front_first.origin.x,
        "first angle: RIGHT left of FRONT"
    );
    // Projection alignment survives the switch: a top view always shares the front view's column.
    for (front, top) in [(front_third, top_third), (front_first, top_first)] {
        assert!(
            (top.origin.x - front.origin.x).abs() < 1e-9,
            "TOP and FRONT must share a column in both projections"
        );
    }
    for (front, right) in [(front_third, right_third), (front_first, right_first)] {
        assert!(
            (right.origin.y - front.origin.y).abs() < 1e-9,
            "RIGHT and FRONT must share a row in both projections"
        );
    }
    // Both arrangements stay on the A3 sheet.
    for layout in [&third, &first] {
        for placed in &layout.views {
            assert!(
                placed.origin.x >= 0.0 && placed.origin.y >= 0.0,
                "view {} left the sheet at {:?}",
                placed.label,
                placed.origin
            );
            assert!(
                placed.origin.x + placed.sheet_width() <= 420.0 + 1e-6
                    && placed.origin.y + placed.sheet_height() <= 297.0 + 1e-6,
                "view {} overran the A3 frame: origin {:?} size {}x{}",
                placed.label,
                placed.origin,
                placed.sheet_width(),
                placed.sheet_height()
            );
        }
    }

    // The composed drawing honours the option and reports it back.
    let spec = aether_kernel::hlr_drafting::DrawingSpec {
        part_name: "WP21_1".to_string(),
        ..Default::default()
    };
    let options = aether_kernel::hlr_drafting::DrawingLayoutOptions {
        projection: ProjectionAngle::FirstAngle,
        include_iso: Some(false),
        sheet: Default::default(),
    };
    let export = AnalyticalHlrEngine::export_drawing_dxf_with_options(&solid, &[], &spec, &options);
    assert_eq!(
        export.projection,
        ProjectionAngle::FirstAngle,
        "the export must report the projection angle it used"
    );
    assert!(!export.text.is_empty());
}

#[test]
fn half_section_shows_the_cut_on_one_side_only() {
    let solid = stepped_part();
    let plane = SectionPlane::z(5.0);
    let full = AnalyticalHlrEngine::section_view_2d_plane(&solid, plane);
    let full_area = region_area(&full.loops);
    assert!((full_area - 1680.0).abs() < 1e-9, "control: full cut is 1680 mm^2");
    let positive = AnalyticalHlrEngine::half_section_view(&solid, plane, HalfSectionSide::PositiveU);
    let negative = AnalyticalHlrEngine::half_section_view(&solid, plane, HalfSectionSide::NegativeU);
    let positive_area = region_area(&positive.loops);
    let negative_area = region_area(&negative.loops);
    assert!(
        (positive_area - 900.0).abs() < 1e-9,
        "the half section keeps the U >= 30 half (the 30 x 30 right block) = 900 mm^2, got {positive_area}"
    );
    assert!(
        (negative_area - 780.0).abs() < 1e-9,
        "the other half is the 20 + 6 wide left part = 780 mm^2, got {negative_area}"
    );
    assert!(
        (positive_area + negative_area - full_area).abs() < 1e-9,
        "the two halves must exactly partition the full cut: {positive_area} + {negative_area} != {full_area}"
    );
    for lp in &positive.loops {
        for p in lp {
            assert!(p.x >= 30.0 - 1e-9, "the positive half leaked below the mid-line: {p:?}");
        }
    }
    for lp in &negative.loops {
        for p in lp {
            assert!(p.x <= 30.0 + 1e-9, "the negative half leaked above the mid-line: {p:?}");
        }
    }
}

#[test]
fn center_marks_and_simplified_threads_are_geometric() {
    // Center marks: one cross per projected circle, through its centre, 8 % beyond the rim.
    let part = detail_part();
    let front = AnalyticalHlrEngine::project_view(&part, OrthoProjectionView::Front);
    let circles: Vec<&HlrCurve2D> = front
        .curves
        .iter()
        .filter(|c| matches!(c, HlrCurve2D::Circle { .. }))
        .collect();
    assert_eq!(
        circles.len(),
        1,
        "control: the fixture has exactly one head-on circle, got {}",
        circles.len()
    );
    let HlrCurve2D::Circle { center, radius, .. } = circles[0] else {
        unreachable!()
    };
    let marks = center_marks(&front.curves, 0.08);
    assert_eq!(marks.len(), 2, "a center mark is two lines");
    for (a, b) in &marks {
        let midpoint = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
        assert!(
            (midpoint - *center).norm() < 1e-9,
            "the center mark must pass through the projected centre {center:?}, got {midpoint:?}"
        );
        let half = (b - a).norm() * 0.5;
        assert!(
            (half - radius * 1.08).abs() < 1e-9,
            "the center mark must overshoot by 8 %: expected {}, got {half}",
            radius * 1.08
        );
    }
    assert!(
        center_marks(&front.curves, 0.08)
            .iter()
            .all(|(a, b)| (a - b).norm() > 1e-9),
        "a center mark must have a direction"
    );

    // Simplified thread: two thin lines at the minor radius, parallel to the axis.
    let thread = SimplifiedThreadSpec::new([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 5.0, 20.0, true)
        .expect("a valid thread declaration");
    let front_basis = ViewBasis::for_view(OrthoProjectionView::Front);
    let lines = simplified_thread_lines(&thread, &front_basis).expect("the side view must carry the thread lines");
    assert_eq!(lines.len(), 2, "an external thread is two thin lines in a side view");
    let minor = 5.0 * SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO;
    for (a, b) in &lines {
        // The axis is world Z; in the front view it projects to the vertical line u = 0.
        assert!(
            (a.x.abs() - minor).abs() < 1e-9 && (b.x.abs() - minor).abs() < 1e-9,
            "the thread line must sit at the minor radius {minor} from the axis, got {a:?}..{b:?}"
        );
        assert!(
            (a.x * b.x) > 0.0,
            "both ends of one thread line are on the same side of the axis"
        );
        assert!(
            (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() > 1e-9,
            "the thread line must be parallel to the projected (vertical) axis, got {a:?}..{b:?}"
        );
        assert!(
            ((b.y - a.y).abs() - 20.0).abs() < 1e-9,
            "the thread line must span the threaded length, got {}",
            (b.y - a.y).abs()
        );
    }
    assert!(
        (lines[0].0.x + lines[1].0.x).abs() < 1e-9,
        "the two thread lines must be symmetric about the axis"
    );

    // End view: a 270 deg arc at the minor radius, and the side-view form is refused there.
    let top_basis = ViewBasis::for_view(OrthoProjectionView::Top);
    assert!(
        simplified_thread_lines(&thread, &top_basis).is_err(),
        "a view along the thread axis must use the end-view form, not the side lines"
    );
    let arc = simplified_thread_end_view(&thread, &top_basis).expect("the end view must carry the minor arc");
    match arc {
        HlrCurve2D::Arc {
            semi_major,
            start_angle_rad,
            end_angle_rad,
            ..
        } => {
            assert!(
                (semi_major - minor).abs() < 1e-9,
                "the end-view arc is at the minor radius"
            );
            assert!(
                ((end_angle_rad - start_angle_rad) - 1.5 * std::f64::consts::PI).abs() < 1e-12,
                "the end-view arc spans 270 degrees"
            );
        }
        other => panic!("the end view must be an Arc, got {other:?}"),
    }
    // Declarations are validated: a zero axis, a negative radius or a zero length are refused.
    assert!(SimplifiedThreadSpec::new([0.0; 3], [0.0; 3], 5.0, 10.0, true).is_err());
    assert!(SimplifiedThreadSpec::new([0.0; 3], [0.0, 0.0, 1.0], -5.0, 10.0, true).is_err());
    assert!(SimplifiedThreadSpec::new([0.0; 3], [0.0, 0.0, 1.0], 5.0, 0.0, true).is_err());

    // The annotation exporter writes both onto their drafting layers.
    let dxf = aether_kernel::hlr_drafting::export_annotation_dxf(&front, std::slice::from_ref(&thread))
        .expect("the annotation DXF must build");
    assert!(dxf.contains("CENTER_AXIS"), "center marks go on the center-axis layer");
    assert!(dxf.contains("FRAME"), "thread lines are thin lines");
}

/// Persist an exported DXF next to the other evidence so an independent, spec-compliant reader can
/// be pointed at the exact bytes the writer produced (review B1/B2 were found that way).
fn write_evidence(name: &str, text: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-21.1/raw");
    std::fs::create_dir_all(&dir).expect("evidence directory");
    std::fs::write(dir.join(name), text).expect("evidence file");
}

// ---------------------------------------------------------------------------
// Review B2: the detail view must be checked **through the exported file**, in one coordinate
// system. The first revision anchored the clipped geometry on the bounding-box corner while the
// boundary circle was drawn at the detail centre, so every arc sat `radius * scale` away from the
// circle it was clipped against (the review measured endpoints 5.85 / 9.55 mm from a 4.0 mm circle).
// ---------------------------------------------------------------------------

#[test]
fn detail_view_dxf_keeps_every_curve_inside_its_boundary_circle() {
    let solid = detail_part();
    let front = AnalyticalHlrEngine::project_view(&solid, OrthoProjectionView::Front);
    let spec = DetailViewSpec {
        parent: OrthoProjectionView::Front,
        center: Point2::new(11.5, 5.0),
        radius_mm: 2.0,
        scale: 2.0,
        label: "DETAIL B".to_string(),
    };
    let dxf = export_detail_view_dxf(&front, &spec).expect("the detail DXF must build");
    write_evidence("wp_21_1_detail.dxf", &dxf);

    // Parse the file exactly the way an external reader would.
    type Entity = (String, Vec<(i32, String)>);
    let lines: Vec<&str> = dxf.split('\n').collect();
    let mut entities: Vec<Entity> = Vec::new();
    let mut current: Option<Entity> = None;
    let mut index = 0usize;
    while index + 1 < lines.len() {
        let code = lines[index].trim().parse::<i32>().ok();
        let value = lines[index + 1].trim().to_string();
        index += 2;
        let Some(code) = code else { continue };
        if code == 0 {
            if let Some(entity) = current.take() {
                entities.push(entity);
            }
            current = Some((value, Vec::new()));
        } else if let Some((_, groups)) = current.as_mut() {
            groups.push((code, value));
        }
    }
    if let Some(entity) = current.take() {
        entities.push(entity);
    }
    let number = |groups: &[(i32, String)], code: i32| -> Option<f64> {
        groups
            .iter()
            .find(|(c, _)| *c == code)
            .and_then(|(_, v)| v.parse::<f64>().ok())
    };

    // The boundary circle: the CIRCLE on the frame layer.
    let boundary = entities
        .iter()
        .filter(|(name, _)| name == "CIRCLE")
        .find(|(_, groups)| groups.iter().any(|(c, v)| *c == 8 && v == "FRAME"))
        .map(|(_, groups)| {
            (
                number(groups, 10).unwrap(),
                number(groups, 20).unwrap(),
                number(groups, 40).unwrap(),
            )
        })
        .expect("the detail DXF must carry its boundary circle on the FRAME layer");
    let (cx, cy, radius) = boundary;
    assert!(
        (radius - 4.0).abs() < 1e-6,
        "the boundary circle must be radius (2 mm x 2) = 4.000000, got {radius}"
    );

    // Every arc endpoint must lie inside the boundary circle, in the same frame.
    let arcs: Vec<&Vec<(i32, String)>> = entities
        .iter()
        .filter(|(name, _)| name == "ARC")
        .map(|(_, groups)| groups)
        .collect();
    assert!(!arcs.is_empty(), "the clipped detail must carry at least one ARC");
    let mut worst = 0.0_f64;
    for groups in &arcs {
        let acx = number(groups, 10).unwrap();
        let acy = number(groups, 20).unwrap();
        let ar = number(groups, 40).unwrap();
        let start = number(groups, 50).unwrap().to_radians();
        let end = number(groups, 51).unwrap().to_radians();
        for angle in [start, end] {
            let px = acx + ar * angle.cos();
            let py = acy + ar * angle.sin();
            let distance = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            worst = worst.max(distance);
            assert!(
                distance <= radius + 1e-6,
                "an arc end point sits {distance:.6} mm from the boundary centre ({cx}, {cy}), \
                 i.e. outside the {radius} mm detail circle"
            );
        }
    }
    // Any other circle (a full circle fully inside the detail) must be inside as well.
    for (name, groups) in entities.iter().filter(|(name, _)| name == "CIRCLE") {
        let _ = name;
        if groups.iter().any(|(c, v)| *c == 8 && v == "FRAME") {
            continue;
        }
        let ox = number(groups, 10).unwrap();
        let oy = number(groups, 20).unwrap();
        let or = number(groups, 40).unwrap();
        let outer = ((ox - cx).powi(2) + (oy - cy).powi(2)).sqrt() + or;
        assert!(
            outer <= radius + 1e-6,
            "a circle of radius {or} at ({ox}, {oy}) leaves the detail circle ({outer} > {radius})"
        );
    }
    assert!(worst > 0.0, "control: the arcs must have been measured");
}
