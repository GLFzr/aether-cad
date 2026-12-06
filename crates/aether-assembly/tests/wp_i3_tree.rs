//! WP-I3 / M16 — assembly-tree hierarchy, world-transform composition and export/query API tests.
//!
//! Register **M01** names the assembly tree as part of the missing assembly model. These tests pin:
//!
//! * `assembly_tree_hierarchy_composes_transforms` — product → group → part nesting, per-node local
//!   transforms, composed world transforms, paths, depth, deterministic depth-first export, unique
//!   names and serde export.
//! * `assembly_tree_writes_back_solved_poses` — after `solve_assembly`, the tree leaves carry the
//!   solved poses; a graph part missing from the tree is an explicit error.
//! * `assembly_tree_from_build_assembly_lists_bom_identity` — a WP-D2 `build_assembly` result
//!   produces one product root and one leaf per part, carrying the BOM part number.

use aether_assembly::assembly::build_assembly;
use aether_assembly::constraint_solver::SolveOptions;
use aether_assembly::dof_solver::solve_assembly;
use aether_assembly::mates::{AssemblyGraph, AssemblyPartInstance, MateConstraint};
use aether_assembly::tree::{
    identity_transform, transform_point, transform_translation, AssemblyTree, AssemblyTreeRow,
};
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::parser::parse_aether_module;
use nalgebra::{Isometry3, Translation3, Vector3};

const TOL: f64 = 1e-9;
/// The solver's documented absolute stop floor for solved poses is 1e-9 mm; accept the mate-level
/// acceptance tolerance here instead of re-asserting the solver floor.
const TOL_SOLVED: f64 = 1e-6;

fn assert_translation(actual: [f64; 3], expected: [f64; 3], what: &str) {
    assert_translation_with(actual, expected, what, TOL);
}

fn assert_translation_with(actual: [f64; 3], expected: [f64; 3], what: &str, tol: f64) {
    for axis in 0..3 {
        assert!(
            (actual[axis] - expected[axis]).abs() <= tol,
            "{what}: translation axis {axis} is {} but expected {}",
            actual[axis],
            expected[axis]
        );
    }
}

fn part(name: &str, grounded: bool, pose: Isometry3<f64>) -> AssemblyPartInstance {
    AssemblyPartInstance {
        id: 0,
        name: name.to_string(),
        part_number: name.to_string(),
        is_grounded: grounded,
        pose,
        local_bbox_min: [-10.0, -10.0, -10.0],
        local_bbox_max: [10.0, 10.0, 10.0],
        local_triangles: Vec::new(),
    }
}

#[test]
fn assembly_tree_hierarchy_composes_transforms() {
    let mut tree = AssemblyTree::new_product("ASM-1");
    let root = tree.root_id();
    let frame = tree
        .add_group(
            root,
            "FRAME",
            aether_assembly::tree::translation_transform([0.0, 0.0, 100.0]),
        )
        .expect("group under the product root");
    let post = tree
        .add_part(
            frame,
            "POST",
            Some("POST-001"),
            aether_assembly::tree::translation_transform([10.0, 0.0, 0.0]),
        )
        .expect("part under a group");
    let drive = tree
        .add_group(
            root,
            "DRIVE",
            aether_assembly::tree::translation_transform([50.0, 0.0, 0.0]),
        )
        .expect("second group");
    let motor = tree
        .add_part(
            drive,
            "MOTOR",
            Some("MOTOR-009"),
            aether_assembly::tree::translation_transform([0.0, 20.0, 0.0]),
        )
        .expect("part under the second group");

    assert_eq!(tree.len(), 5, "product + two groups + two parts");
    assert!(!tree.is_empty());

    // World transforms are the composition of the local transforms along the path.
    assert_translation(
        transform_translation(&tree.world_transform(root).expect("root world transform")),
        [0.0, 0.0, 0.0],
        "product root",
    );
    assert_translation(
        transform_translation(&tree.world_transform(frame).expect("frame world transform")),
        [0.0, 0.0, 100.0],
        "FRAME",
    );
    assert_translation(
        transform_translation(&tree.world_transform(post).expect("post world transform")),
        [10.0, 0.0, 100.0],
        "POST",
    );
    assert_translation(
        transform_translation(&tree.world_transform(motor).expect("motor world transform")),
        [50.0, 20.0, 0.0],
        "MOTOR",
    );

    // Path / depth / find queries.
    assert_eq!(
        tree.path_names(post).expect("POST path"),
        vec!["ASM-1".to_string(), "FRAME".to_string(), "POST".to_string()]
    );
    assert_eq!(tree.depth(post), Some(2));
    assert_eq!(tree.depth(root), Some(0));
    assert_eq!(tree.find("MOTOR").map(|node| node.id), Some(motor));
    assert!(tree.find("MISSING").is_none());
    assert!(tree.node(usize::MAX).is_none());
    assert!(tree.world_transform(usize::MAX).is_none());
    assert_eq!(
        tree.node(post).expect("POST node").part_number.as_deref(),
        Some("POST-001")
    );

    // Deterministic depth-first export with world transforms.
    let rows: Vec<AssemblyTreeRow> = tree.flatten();
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, vec!["ASM-1", "FRAME", "POST", "DRIVE", "MOTOR"]);
    assert_eq!(rows[2].path, "ASM-1/FRAME/POST");
    assert_eq!(rows[2].depth, 2);
    assert_eq!(rows[2].part_number.as_deref(), Some("POST-001"));
    assert_translation(
        transform_translation(&rows[2].world_transform),
        [10.0, 0.0, 100.0],
        "flattened POST",
    );
    assert_translation(
        transform_point(&rows[2].world_transform, [1.0, 0.0, 0.0]),
        [11.0, 0.0, 100.0],
        "point through flattened POST transform",
    );
    // The product root is stored with an identity local transform, so flattening is idempotent.
    assert_eq!(rows[0].world_transform, identity_transform());

    // Duplicate names and unknown parents are explicit errors, never silent tree corruption.
    assert!(
        tree.add_part(root, "FRAME", None, identity_transform()).is_err(),
        "duplicate node names must be rejected"
    );
    assert!(
        tree.add_group(12_345, "GHOST", identity_transform()).is_err(),
        "an unknown parent must be rejected"
    );

    // serde export: the flattened tree is the documented machine-readable export.
    let json = serde_json::to_value(tree.flatten()).expect("tree export must serialize");
    let array = json.as_array().expect("flat tree export is a JSON array");
    assert_eq!(array.len(), 5);
    assert_eq!(array[2]["path"], "ASM-1/FRAME/POST");
    assert_eq!(array[2]["kind"], "Part");
    assert_eq!(array[2]["world_transform"][0][3], 10.0);
}

#[test]
fn assembly_tree_writes_back_solved_poses() {
    let mut graph = AssemblyGraph::default();
    graph.add_part(part("BASE", true, Isometry3::identity()));
    graph.add_part(part(
        "LINK",
        false,
        Isometry3::from_parts(Translation3::new(40.0, 0.0, 0.0), Default::default()),
    ));
    graph.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [0.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    let report = solve_assembly(&mut graph, &SolveOptions::default()).expect("the link mate is solvable");
    assert!(report.residuals.max_residual_mm <= 1e-6);

    let mut tree = AssemblyTree::new_product("ASM-SOLVED");
    let root = tree.root_id();
    tree.add_part(
        root,
        "BASE",
        Some("BASE-001"),
        aether_assembly::tree::translation_transform([0.0, 0.0, 0.0]),
    )
    .expect("base leaf");
    let link = tree
        .add_part(
            root,
            "LINK",
            Some("LINK-002"),
            aether_assembly::tree::translation_transform([40.0, 0.0, 0.0]),
        )
        .expect("link leaf");
    // Before the write-back the tree still holds the declared (unsolved) placement.
    assert_translation(
        transform_translation(&tree.world_transform(link).expect("link world")),
        [40.0, 0.0, 0.0],
        "declared LINK",
    );

    let updated = tree
        .apply_assembly_poses(&graph)
        .expect("every graph part is a tree leaf");
    assert_eq!(updated, 2);
    assert_translation_with(
        transform_translation(&tree.world_transform(link).expect("link world after solve")),
        [0.0, 0.0, 0.0],
        "solved LINK",
        TOL_SOLVED,
    );

    // A graph part that has no leaf is refused instead of silently skipped.
    graph.add_part(part("GHOST", false, Isometry3::identity()));
    let error = tree
        .apply_assembly_poses(&graph)
        .expect_err("a part missing from the tree must be reported");
    assert!(error.contains("GHOST"), "the error must name the part: {error}");
}

#[test]
fn assembly_tree_from_build_assembly_lists_bom_identity() {
    const MODEL: &str = r#"
let plate = box(dx = 100mm, dy = 80mm, dz = 10mm);
let post = box(dx = 20mm, dy = 20mm, dz = 50mm);
let cap = box(dx = 30mm, dy = 30mm, dz = 5mm);

part("PLATE-001", solid = plate, material = "steel");
part("POST-002", solid = post, material = "steel", at = [0mm, 0mm, 10mm]);
part("CAP-003", solid = cap, at = [50mm, 40mm, 10mm]);
"#;
    let module = parse_aether_module(MODEL).expect("the three-part assembly model must parse");
    let build = build_assembly(&module, &HybridGeometryKernel::new()).expect("the assembly must build");
    let tree = AssemblyTree::from_assembly_build(&build);

    assert_eq!(tree.root().name, "assembly");
    assert_eq!(tree.len(), 1 + build.parts.len());
    let rows = tree.flatten();
    assert_eq!(rows.len(), 4);
    let part_rows: Vec<&AssemblyTreeRow> = rows
        .iter()
        .filter(|row| row.kind == aether_assembly::tree::AssemblyNodeKind::Part)
        .collect();
    assert_eq!(part_rows.len(), 3);
    let part_numbers: Vec<&str> = part_rows
        .iter()
        .map(|row| row.part_number.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(part_numbers, vec!["PLATE-001", "POST-002", "CAP-003"]);
    // Declared `at = [...]` placements reach the leaf world transforms.
    let cap_row = part_rows
        .iter()
        .find(|row| row.name == "CAP-003")
        .expect("CAP-003 leaf");
    assert_translation(
        transform_translation(&cap_row.world_transform),
        [50.0, 40.0, 10.0],
        "CAP-003 declared placement",
    );
}

/// P2-3: `apply_assembly_poses` must convert the graph's **world** pose into the leaf's
/// **parent-relative** local transform. For a nested leaf (product → group → part) writing the
/// world pose into `local_transform` double-applies the parent chain and silently misplaces the
/// part (observed before the fix: world pose (10,0,0) came out as world (10,0,100) under a group
/// translated by (0,0,100)).
#[test]
fn assembly_tree_nested_leaf_write_back_uses_parent_frame() {
    let mut graph = AssemblyGraph::default();
    graph.add_part(part("BASE", true, Isometry3::identity()));
    graph.add_part(part(
        "LINK",
        false,
        Isometry3::from_parts(Translation3::new(10.0, 0.0, 0.0), Default::default()),
    ));
    graph.add_mate(MateConstraint::CoincidentPoints {
        part_a: 0,
        local_pt_a: [10.0, 0.0, 0.0],
        part_b: 1,
        local_pt_b: [0.0, 0.0, 0.0],
    });
    solve_assembly(&mut graph, &SolveOptions::default()).expect("the link mate must solve");
    assert!(
        (graph.parts[1].pose.translation.vector - Vector3::new(10.0, 0.0, 0.0)).norm() <= 1e-6,
        "fixture: the solved LINK world pose must be (10,0,0), got {:?}",
        graph.parts[1].pose.translation.vector
    );

    let mut tree = AssemblyTree::new_product("ASM-NESTED");
    let root = tree.root_id();
    tree.add_part(
        root,
        "BASE",
        Some("BASE-001"),
        aether_assembly::tree::identity_transform(),
    )
    .expect("base leaf");
    let group = tree
        .add_group(
            root,
            "FRAME",
            aether_assembly::tree::translation_transform([0.0, 0.0, 100.0]),
        )
        .expect("group under the product root");
    let link = tree
        .add_part(
            group,
            "LINK",
            Some("LINK-002"),
            aether_assembly::tree::translation_transform([0.0, 0.0, 0.0]),
        )
        .expect("part under a group");

    tree.apply_assembly_poses(&graph)
        .expect("every graph part is a leaf of the tree");

    // The solved world pose of LINK is (10,0,0). Parent frame is translated (0,0,100), so the
    // leaf's *local* transform must be (10,0,-100) and the composed world transform (10,0,0).
    let world = tree.world_transform(link).expect("link world transform");
    assert_translation_with(
        transform_translation(&world),
        [10.0, 0.0, 0.0],
        "nested LINK world transform after write-back",
        1e-6,
    );
    let local = tree.node(link).expect("link node").local_transform;
    assert_translation_with(
        transform_translation(&local),
        [10.0, 0.0, -100.0],
        "nested LINK local transform (parent-relative)",
        1e-6,
    );
}
