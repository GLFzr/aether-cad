//! WP-K2: DSL wiring for the local semantic selectors (`within_sphere`, `normal_parallel`) and the
//! A10 default of `faces(axis_max(+Z))` (extreme **set**, not a fixed `top_k = 4`).
//!
//! # What is pinned here
//!
//! * `within_sphere_narrows_to_8_edges` — the AETHER DSL can express the local selector from
//!   `FEASIBILITY_AUDIT.md` §B5 (`edges(concave && within_sphere([x,y,z], 12))`): on a
//!   `100 x 80 x 50` plate with a `⌀24` through bore, `within_sphere([35, 20, 25], 60)` narrows the
//!   15-edge solid down to exactly 8 edges (the two bore rims, the bore seam and the five outer
//!   box edges within 60 mm of the centre). The expected 8 are derived from the fixture geometry,
//!   not from the selector: six straight edges with closed-form midpoints/lengths plus the two
//!   `2π·12` rims.
//! * `local_selector_is_available_in_dsl` — a complete DSL model that *consumes* the new selectors
//!   evaluates green through the incremental DAG evaluator: a box filleted on the 8 ring edges
//!   selected by `edges(convex && within_sphere(...))`, and a box shelled on the single face
//!   selected by `faces(normal_parallel(+Z))` (closed-form shell volume 73,068 mm³).
//! * `within_box_narrows_to_corner_faces` — Lead D-025 / contract v3.3: the axis-aligned local
//!   selector `within_box(min, max)` selects exactly the one x = 0 side face and the one vertical
//!   corner edge of a 100 x 80 x 50 box (representative-point containment), and rejects inverted /
//!   missing / wrong-unit bounds at compile time.
//! * `faces_axis_extreme_returns_extreme_faces_only` — register A10, second half: the parser used to
//!   freeze `top_k = 4` for `axis_max`/`axis_min`, so `faces(axis_max(+Z))` returned the top face
//!   **plus three side faces** (the A10 `shell(open = faces(axis_max(+Z)))` opened four faces,
//!   35,280 mm³ instead of 73,068 mm³). The default is now the true extreme set: every element tied
//!   at the maximum projection score, so `faces(axis_max(+Z))` on the bore plate is exactly the one
//!   top face. An explicit `top_k` is still honoured (`axis_max(+Z, top_k = 4)`).
//! * `invalid_local_selector_arguments_are_errors` — a zero/negative radius, a malformed centre, a
//!   non-x/y/z `normal_parallel` axis and a non-positive/explicit-`top_k` argument are compile
//!   errors, never silent empty selections.
//!
//! Commands:
//! `cargo test -j 1 -p aether-lang --test wp_k2_local_selectors`.

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract as P,
    SemanticSelectorContract as Sel, TopologyDomain,
};
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

const BOX: [f64; 3] = [100.0, 80.0, 50.0];
const BORE_RADIUS: f64 = 12.0;
/// Radius of the local sphere used by the 8-edge selection (mm): it encloses the five outer box
/// edges near the `(-X, -Y)` corner, the bore seam and both `2π·12` bore rims of the plate.
const LOCAL_SPHERE_RADIUS: f64 = 60.0;
const LOCAL_SPHERE_CENTER: [f64; 3] = [35.0, 20.0, 25.0];
/// Exact length of one closed `r = 12` bore rim.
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

/// Extracts the `Selector` expression passed as `arg_name` to step `step_index` of the first
/// pipeline. Panics when the AST does not carry a selector there (the DSL would then be silently
/// ignoring the argument).
fn parsed_selector(ast: &aether_lang::ast::ModuleAst, step_index: usize, arg_name: &str) -> Sel {
    let step = &ast.features[0].steps[step_index];
    let arg = step
        .args
        .iter()
        .find(|arg| arg.name == arg_name)
        .unwrap_or_else(|| panic!("step {} has no argument '{arg_name}'", step.op_name));
    match &arg.value {
        aether_lang::ast::Expr::Selector(selector, _) => selector.clone(),
        other => panic!("argument '{arg_name}' is not a topology selector: {other:?}"),
    }
}

fn sorted(v: &mut [[f64; 3]]) {
    v.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap()
            .then(a[1].partial_cmp(&b[1]).unwrap())
            .then(a[2].partial_cmp(&b[2]).unwrap())
    });
}

// ============================================================================
// Criterion 1: `within_sphere` narrows the bored plate to 8 edges (DSL-parsed selector)
// ============================================================================

#[test]
fn within_sphere_narrows_to_8_edges() {
    // The selector is written exactly as FEASIBILITY_AUDIT §B5 proposes it for the local fillet
    // case; only the numbers are this fixture's.
    let src = r#"
let plate = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> drill_hole(center = [50mm, 40mm, 0mm], diameter = 24mm, depth = 60mm)
    |> fillet(target = edges(within_sphere([35mm, 20mm, 25mm], 60mm)), radius = 1mm);
"#;
    let ast = parse_aether_module(src)
        .expect("the DSL must parse within_sphere(...) — WP-K2 exposes the contract's WithinSphere predicate");
    let selector = parsed_selector(&ast, 2, "target");
    assert_eq!(
        selector.domain,
        TopologyDomain::Edges,
        "within_sphere(...) keeps the edges domain"
    );
    match &selector.predicate {
        P::WithinSphere { center, radius_mm } => {
            assert_eq!(*center, LOCAL_SPHERE_CENTER, "center parsed in mm");
            assert_eq!(*radius_mm, LOCAL_SPHERE_RADIUS, "radius parsed in mm");
        }
        other => panic!("within_sphere must parse to SemanticPredicateContract::WithinSphere, got {other:?}"),
    }

    let kernel = HybridGeometryKernel::new();
    let plate = plate_with_bore(&kernel);
    let metadata = kernel.edge_metadata(plate).expect("edge metadata");
    assert_eq!(metadata.len(), 15, "fixture: 12 box edges + 2 bore rims + 1 bore seam");

    let selected = kernel
        .query_selector(plate, &selector)
        .expect("the parsed within_sphere selector must evaluate on the plate");
    assert_eq!(
        selected.len(),
        8,
        "within_sphere([{LOCAL_SPHERE_CENTER:?}], {LOCAL_SPHERE_RADIUS}) must narrow the 15-edge \
         plate to exactly 8 edges, got {selected:?}"
    );

    let mut straight: Vec<[f64; 3]> = Vec::new();
    let mut rim_lengths: Vec<f64> = Vec::new();
    for id in &selected {
        let edge = metadata
            .iter()
            .find(|edge| edge.edge_id == *id)
            .unwrap_or_else(|| panic!("selected edge {id} is missing from edge_metadata"));
        if (edge.length_mm - rim_length()).abs() <= 1e-6 {
            rim_lengths.push(edge.length_mm);
        } else {
            straight.push(edge.midpoint_mm);
        }
    }
    // Expected straight edges, derived from the fixture: the two Y-parallel edges at x=0 and the
    // two X-parallel edges at y=0 (top and bottom each) plus the vertical corner edge at (0,0) and
    // the straight bore seam at (62,40).
    let mut expected = vec![
        [0.0, 0.0, 25.0],
        [0.0, 40.0, 0.0],
        [0.0, 40.0, 50.0],
        [50.0, 0.0, 0.0],
        [50.0, 0.0, 50.0],
        [62.0, 40.0, 25.0],
    ];
    sorted(&mut expected);
    sorted(&mut straight);
    assert_eq!(
        straight.len(),
        6,
        "the 8-edge selection must contain the six expected straight edges, got {straight:?}"
    );
    for (actual, expected) in straight.iter().zip(expected.iter()) {
        for axis in 0..3 {
            assert!(
                (actual[axis] - expected[axis]).abs() <= 1e-6,
                "straight selected edge midpoint {actual:?} differs from the fixture's {expected:?}"
            );
        }
    }
    assert_eq!(
        rim_lengths.len(),
        2,
        "the 8-edge selection must contain exactly the two closed bore rims (2π·12 = {:.6} mm), got {rim_lengths:?}",
        rim_length()
    );
    for length in rim_lengths {
        assert!(
            (length - rim_length()).abs() <= 1e-6,
            "detected a closed rim whose length {length} is not 2π·12 = {}",
            rim_length()
        );
    }
}

// ============================================================================
// Criterion 2: the local selectors are usable (and evaluated) from the DSL
// ============================================================================

#[test]
fn local_selector_is_available_in_dsl() {
    // (a) within_sphere feeds a fillet on the 8 ring edges of a plain box: the top four and the
    //     bottom four edges are all 47.17/55.90 mm from the box centre (the vertical edges are
    //     64.03 mm away), so the sphere selects exactly the 8 ring edges, all convex.
    let fillet_src = r#"
let body = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> fillet(target = edges(convex && within_sphere(center = [50mm, 40mm, 25mm], radius = 60mm)), radius = 1mm);
"#;
    let ast = parse_aether_module(fillet_src).expect("within_sphere(...) must parse");
    let selector = parsed_selector(&ast, 1, "target");
    match &selector.predicate {
        P::And(parts) => {
            assert!(parts
                .iter()
                .any(|p| matches!(p, P::EdgeConvexity(EdgeConvexityTag::Convex))));
            assert!(parts.iter().any(|p| matches!(p, P::WithinSphere { .. })));
        }
        other => panic!("`convex && within_sphere(...)` must parse to an And predicate, got {other:?}"),
    }

    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator
        .evaluate(&ast, &kernel)
        .expect("a DSL model using within_sphere(...) must evaluate end-to-end");
    assert_eq!(report.snapshots.len(), 2, "box + fillet steps");
    let base_volume = BOX[0] * BOX[1] * BOX[2];
    let expected_removal = 209.645_221_051_294_36; // measured analytic rolling-ball fillet, r = 1
    let volume = kernel
        .get_solid(report.final_handle.expect("final handle"))
        .expect("final handle")
        .solid
        .volume_mm3;
    assert!(
        (volume - (base_volume - expected_removal)).abs() <= 4.0,
        "fillet on the 8 `within_sphere` ring edges must remove the measured 209.645 mm³ \
         (4-edge selection would remove 104.82, all-12 would differ more), got volume {volume} \
         (delta {})",
        volume - base_volume
    );

    // (b) normal_parallel(+Z) selects the top face only, so a 3 mm shell opens exactly one face:
    //     100x80x50 shell open top = 400,000 - 94*74*47 = 73,068 mm³.
    let shell_src = r#"
let cap = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> shell(open_faces = faces(normal_parallel(+Z)), thickness = 3mm);
"#;
    let ast = parse_aether_module(shell_src).expect("normal_parallel(...) must parse");
    let selector = parsed_selector(&ast, 1, "open_faces");
    match &selector.predicate {
        P::NormalParallel {
            dir,
            angle_tol_deg,
            bidirectional,
        } => {
            assert_eq!(*dir, [0.0, 0.0, 1.0], "normal_parallel(+Z) parses to the +Z direction");
            assert!(*angle_tol_deg > 0.0, "the DSL's normal tolerance must be positive");
            assert!(
                !*bidirectional,
                "normal ~ +Z semantics: one-sided like the existing predicate"
            );
        }
        other => panic!("normal_parallel(+Z) must parse to NormalParallel, got {other:?}"),
    }
    let kernel = HybridGeometryKernel::new();
    let mut evaluator = IncrementalDagEvaluator::new();
    let report = evaluator
        .evaluate(&ast, &kernel)
        .expect("a DSL model using normal_parallel(...) must evaluate end-to-end");
    let volume = kernel
        .get_solid(report.final_handle.expect("final handle"))
        .expect("final handle")
        .solid
        .volume_mm3;
    assert!(
        (volume - 73_068.0).abs() <= 0.05,
        "shell opening only the normal_parallel(+Z) face must leave 73,068 mm³, got {volume}"
    );
}

// ============================================================================
// Criterion 3 / register A10 (second half): faces(axis_max(+Z)) is the extreme set
// ============================================================================

#[test]
fn faces_axis_extreme_returns_extreme_faces_only() {
    let src = r#"
let plate = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> drill_hole(center = [50mm, 40mm, 0mm], diameter = 24mm, depth = 60mm)
    |> shell(open_faces = faces(axis_max(+Z)), thickness = 3mm);
"#;
    let ast = parse_aether_module(src).expect("faces(axis_max(+Z)) must parse");
    let selector = parsed_selector(&ast, 2, "open_faces");
    assert_eq!(selector.domain, TopologyDomain::Faces);
    match &selector.predicate {
        P::AxisExtreme { axis, top_k } => {
            assert_eq!(*axis, [0.0, 0.0, 1.0]);
            assert_eq!(
                *top_k, 0,
                "no explicit top_k must mean the extreme-set sentinel (0), not a frozen 4 (A10)"
            );
        }
        other => panic!("faces(axis_max(+Z)) must parse to AxisExtreme, got {other:?}"),
    }

    let kernel = HybridGeometryKernel::new();
    let plate = plate_with_bore(&kernel);
    let selected = kernel
        .query_selector(plate, &selector)
        .expect("the parsed faces(axis_max(+Z)) selector must evaluate on the plate");
    assert_eq!(
        selected.len(),
        1,
        "faces(axis_max(+Z)) on the bored plate must return exactly the 1 top face (A10: it used \
         to freeze top_k = 4 and open the top face + 3 side faces), got {selected:?}"
    );
    let face_metadata = kernel.face_metadata(plate).expect("face metadata");
    let top = face_metadata
        .iter()
        .find(|face| face.face_id == selected[0])
        .expect("selected top face in metadata");
    assert!(
        (top.centroid_mm[2] - 50.0).abs() <= 1e-6,
        "the selected extreme face must be the z = 50 top face, got centroid {:?}",
        top.centroid_mm
    );
    let expected_area = BOX[0] * BOX[1] - std::f64::consts::PI * BORE_RADIUS * BORE_RADIUS;
    assert!(
        (top.area_mm2 - expected_area).abs() <= 10.0,
        "the top face area must be the plate face (8000 - π·144 ≈ {expected_area:.3} mm²), got {}",
        top.area_mm2
    );

    // An explicit top_k is still honoured — the sentinel is only the *default*.
    let explicit = parse_aether_module(
        r#"
let p = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> shell(open_faces = faces(axis_max(+Z, top_k = 4)), thickness = 3mm);
"#,
    )
    .expect("axis_max(+Z, top_k = 4) must parse");
    match &parsed_selector(&explicit, 1, "open_faces").predicate {
        P::AxisExtreme { top_k, .. } => assert_eq!(*top_k, 4, "explicit top_k must be preserved"),
        other => panic!("expected AxisExtreme, got {other:?}"),
    }
    let four = kernel
        .query_selector(plate, &parsed_selector(&explicit, 1, "open_faces"))
        .expect("explicit top_k selection evaluates");
    assert_eq!(
        four.len(),
        4,
        "explicit top_k = 4 still returns 4 faces (old, explicit behaviour)"
    );

    // The default extreme set also keeps the ubiquitous `edges(convex && axis_max(+Z))` idiom
    // working: all four top edges tie at z = 50, so the extreme *set* is those 4 edges.
    let ast = parse_aether_module(
        r#"
let body = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 1mm);
"#,
    )
    .expect("edges(convex && axis_max(+Z)) must parse");
    let base = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").expect("create box");
    let top_edges = kernel
        .query_selector(base, &parsed_selector(&ast, 1, "target"))
        .expect("default axis_max selection evaluates");
    assert_eq!(
        top_edges.len(),
        4,
        "the default extreme set of edges(axis_max(+Z)) on a box is the 4 tied top edges (the \
         existing fillet idiom must not regress to a single edge), got {top_edges:?}"
    );
}

// ============================================================================
// Argument validation: invalid local-selector parameters are compile errors
// ============================================================================

fn parse_error(src: &str) -> String {
    match parse_aether_module(src) {
        Ok(_) => panic!("expected a compile error, but the module parsed: {src}"),
        Err(diagnostic) => diagnostic.message,
    }
}

#[test]
fn invalid_local_selector_arguments_are_errors() {
    let make = |target: &str| {
        format!("let b = box(dx = 100mm, dy = 80mm, dz = 50mm)\n    |> fillet(target = {target}, radius = 1mm);")
    };
    for (target, needle) in [
        ("edges(within_sphere([50, 40, 25], 0))", "radius"),
        ("edges(within_sphere([50, 40, 25], -3))", "radius"),
        ("edges(within_sphere([50, 40], 20))", "]"),
        ("edges(within_sphere(center = [50, 40, 25], radius = 10deg))", "length"),
        ("edges(normal_parallel(+Q))", "axis"),
        ("edges(normal_parallel([0, 0, 0]))", "axis"),
        ("faces(axis_max(+Z, top_k = 0))", "top_k"),
        ("faces(axis_max(+Z, top_k = 2.5))", "top_k"),
        ("faces(within_box([10, 0, 0], [0, 80, 50]))", "min"),
        ("faces(within_box([0, 0, 0]))", "max"),
        ("faces(within_box(min = [0, 0, 0], max = [10deg, 80, 50]))", "length"),
        // Lead review (rev-k2): the axis parser used to silently fall back to +Z for an unknown
        // name / a zero vector, while a hand-built zero-axis AxisExtreme is an OCCT error — the two
        // backends disagreed and the DSL hid it. Unknown / zero axes are compile errors now.
        ("faces(axis_max(+Q))", "axis"),
        ("faces(axis_min(+Q))", "axis"),
        ("faces(axis_max([0, 0, 0]))", "axis"),
        ("edges(parallel(+Q))", "axis"),
        ("edges(normal ~ +Q)", "axis"),
    ] {
        let message = parse_error(&make(target));
        assert!(
            message.to_lowercase().contains(needle),
            "invalid selector argument `{target}` must be rejected with a message naming \
             '{needle}', got: {message}"
        );
    }

    // Control: the sentinel is not user-reachable (`top_k = 0` is rejected above), while a valid
    // explicit `top_k = 1` parses — the parser does not reject the Faces domain inside a fillet
    // target (the kernel reports that domain mismatch at evaluation time).
    parse_aether_module(&make("faces(axis_max(+Z, top_k = 1))")).expect("an explicit, positive top_k must still parse");
}

// ============================================================================
// Criterion 4 (Lead D-025, contract v3.3): `within_box` narrows a box part to the
// one face / one edge of a corner region — the axis-aligned counterpart of
// `within_sphere`, and the selector plan row asked for but the contract lacked.
// ============================================================================

#[test]
fn within_box_narrows_to_corner_faces() {
    // (a) Faces. A thin selection box on the -X side of the box: the only face whose
    //     representative point (area-weighted centroid) lies inside is the x = 0 side face
    //     (centroid (0,40,25), area 80 x 50 = 4000); the top/bottom/side faces' centroids are
    //     at x = 50 or x = 100 and outside, and the z range [20,30] excludes the caps anyway.
    let face_src = r#"
let part = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> shell(open_faces = faces(within_box(min = [-1mm, -1mm, 20mm], max = [1mm, 81mm, 30mm])), thickness = 3mm);
"#;
    let ast = parse_aether_module(face_src).expect(
        "the DSL must parse within_box(min = [x,y,z], max = [x,y,z]) — contract v3.3 exposes          the WithinBox predicate (Lead D-025)",
    );
    let face_selector = parsed_selector(&ast, 1, "open_faces");
    assert_eq!(face_selector.domain, TopologyDomain::Faces);
    match &face_selector.predicate {
        P::WithinBox { min, max } => {
            assert_eq!(*min, [-1.0, -1.0, 20.0], "min parsed in mm");
            assert_eq!(*max, [1.0, 81.0, 30.0], "max parsed in mm");
        }
        other => panic!("within_box must parse to SemanticPredicateContract::WithinBox, got {other:?}"),
    }
    let kernel = HybridGeometryKernel::new();
    let box_handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").expect("create box");
    let selected = kernel
        .query_selector(box_handle, &face_selector)
        .expect("the parsed within_box face selector must evaluate on the box");
    assert_eq!(
        selected.len(),
        1,
        "within_box([-1,-1,20], [1,81,30]) must select exactly the 1 x = 0 face, got {selected:?}"
    );
    let face_metadata = kernel.face_metadata(box_handle).expect("face metadata");
    let face = face_metadata
        .iter()
        .find(|face| face.face_id == selected[0])
        .expect("selected face in metadata");
    assert!(
        (face.area_mm2 - BOX[1] * BOX[2]).abs() <= 1e-9,
        "the selected corner face must be the x = 0 side face (80 x 50 = 4000 mm^2), got area {}",
        face.area_mm2
    );
    for (axis, value) in [(0usize, 0.0), (1, 40.0), (2, 25.0)] {
        assert!(
            (face.centroid_mm[axis] - value).abs() <= 1e-9,
            "corner face centroid {axis} = {}, expected {value}",
            face.centroid_mm[axis]
        );
    }

    // (b) Edges. A selection box spanning the z axis at the (-X, -Y) corner captures exactly the
    //     vertical corner edge there: its midpoint (0,0,25) is inside, every other edge midpoint
    //     has x = 50/100 or y = 40/80 and is outside.
    let edge_src = r#"
let part = box(dx = 100mm, dy = 80mm, dz = 50mm)
    |> fillet(target = edges(convex && within_box([-1mm, -1mm, -1mm], [1mm, 1mm, 51mm])), radius = 1mm);
"#;
    let ast = parse_aether_module(edge_src).expect("positional within_box([min], [max]) must parse");
    let edge_selector = parsed_selector(&ast, 1, "target");
    match &edge_selector.predicate {
        P::And(parts) => assert!(
            parts.iter().any(|part| matches!(part, P::WithinBox { .. })),
            "`convex && within_box(...)` must parse to an And predicate carrying WithinBox"
        ),
        other => panic!("expected an And predicate for `convex && within_box(...)`, got {other:?}"),
    }
    let selected = kernel
        .query_selector(box_handle, &edge_selector)
        .expect("the parsed within_box edge selector must evaluate on the box");
    assert_eq!(
        selected.len(),
        1,
        "within_box([-1,-1,-1], [1,1,51]) must select exactly the 1 vertical corner edge, got {selected:?}"
    );
    let edge_metadata = kernel.edge_metadata(box_handle).expect("edge metadata");
    let edge = edge_metadata
        .iter()
        .find(|edge| edge.edge_id == selected[0])
        .expect("selected edge in metadata");
    assert!(
        (edge.length_mm - BOX[2]).abs() <= 1e-9,
        "the corner edge is the 50 mm vertical edge, got length {}",
        edge.length_mm
    );
    for (axis, value) in [(0usize, 0.0), (1, 0.0), (2, 25.0)] {
        assert!(
            (edge.midpoint_mm[axis] - value).abs() <= 1e-9,
            "corner edge midpoint {axis} = {}, expected {value}",
            edge.midpoint_mm[axis]
        );
    }
}
