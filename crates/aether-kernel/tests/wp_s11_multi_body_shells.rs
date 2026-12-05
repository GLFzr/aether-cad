//! WP-S11 — multi-connected body write-out (register S11 / M02, Gate-S
//! `C-AUDIT-S11-disjoint-shells`).
//!
//! A union of two **disjoint** `let` solids is one `BRepSolid` whose exact B-Rep has two connected
//! components (bodies). ISO 10303-21 gives each body its own `CLOSED_SHELL` inside its own
//! `MANIFOLD_SOLID_BREP`; writing every face of both disjoint boxes into a single `CLOSED_SHELL`
//! claims a shell that is not connected — a topology lie (register S11: "N 体 STEP 仅 1
//! CLOSED_SHELL"). These tests pin the body-per-shell contract with geometry read back out of the
//! produced STEP bytes, so "two solids" cannot be satisfied by a header that merely counts two.
//!
//! The expected body count is computed by a **test-local** union-find over the exact B-Rep
//! topology: it is an oracle independent from the production shell partition it checks.

use aether_contracts::ConstructiveOpKind;
use aether_kernel::brep::{boolean_brep_with_diagnostics, make_box_brep, BRepSolid};
use aether_kernel::exact_brep::ExactManifoldSolidBRep;
use aether_kernel::exact_features::translate_brep_solid;
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use std::collections::HashMap;

/// Union of two solids through the exact-first CSG pipeline (`with_ghost = false`).
fn union_of(base: &BRepSolid, tool: &BRepSolid, tag: &str) -> BRepSolid {
    let (union, _ghost, diagnostics) =
        boolean_brep_with_diagnostics(base, tool, ConstructiveOpKind::BooleanUnion, tag, false)
            .unwrap_or_else(|error| panic!("boolean_union('{tag}') must succeed on two disjoint boxes: {error}"));
    assert!(
        diagnostics.used_exact_brep,
        "the union of two disjoint planar boxes must keep an exact B-Rep, not fall back to a mesh: {:?}",
        diagnostics.fallback_reason
    );
    union
}

fn box_at(dx: f64, dy: f64, dz: f64, offset: [f64; 3], tag: &str) -> BRepSolid {
    let local = make_box_brep(dx, dy, dz, tag);
    if offset == [0.0, 0.0, 0.0] {
        local
    } else {
        translate_brep_solid(&local, offset, tag)
    }
}

/// Number of connected bodies in an exact B-Rep — an oracle written here (union-find over faces
/// that share an edge or a vertex), deliberately not calling the production partition.
fn exact_body_count(exact: &ExactManifoldSolidBRep) -> usize {
    let face_ids: Vec<u32> = exact.faces.keys().copied().collect();
    let position: HashMap<u32, usize> = face_ids.iter().enumerate().map(|(i, &fid)| (fid, i)).collect();
    let mut parent: Vec<usize> = (0..face_ids.len()).collect();

    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    fn union(parent: &mut [usize], a: usize, b: usize) {
        let (ra, rb) = (root(parent, a), root(parent, b));
        if ra != rb {
            parent[rb] = ra;
        }
    }

    let mut edge_faces: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut vertex_faces: HashMap<u32, Vec<usize>> = HashMap::new();
    for (&fid, face) in &exact.faces {
        let fi = position[&fid];
        for lp in &face.bounds {
            for ce in &lp.coedges {
                edge_faces.entry(ce.edge_id).or_default().push(fi);
                if let Some(edge) = exact.edges.get(&ce.edge_id) {
                    vertex_faces.entry(edge.start_vertex_id).or_default().push(fi);
                    vertex_faces.entry(edge.end_vertex_id).or_default().push(fi);
                }
            }
        }
    }
    for faces in edge_faces.values().chain(vertex_faces.values()) {
        for pair in faces.windows(2) {
            union(&mut parent, pair[0], pair[1]);
        }
    }
    (0..face_ids.len())
        .map(|i| root(&mut parent, i))
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

fn count_entity(step: &str, entity: &str) -> usize {
    step.matches(entity).count()
}

/// Volume of every body in a STEP payload, measured from the file itself.
///
/// `StepPart21Parser` reconstructs the first `MANIFOLD_SOLID_BREP` it finds, so each earlier solid
/// is masked out of the text in turn; the reconstructed exact B-Rep is tessellated and measured.
/// This reads the produced bytes (not the in-memory model), which is what the S11 contract is about.
fn step_body_volumes(step: &str) -> Vec<(String, f64)> {
    let mut masked = step.to_string();
    let mut bodies = Vec::new();
    while masked.contains("MANIFOLD_SOLID_BREP(") {
        let parsed = match StepPart21Parser::parse_stp_to_solid(&masked) {
            Ok(parsed) => parsed,
            Err(error) => panic!(
                "a STEP payload that still declares MANIFOLD_SOLID_BREP must be parseable, but \
                 reconstruction failed ({error}) after {} body/bodies were read",
                bodies.len()
            ),
        };
        let volume = tessellate_exact_brep_to_solid(&parsed).volume_mm3;
        bodies.push((parsed.name.clone(), volume));
        masked = masked.replacen("MANIFOLD_SOLID_BREP(", "SUPPRESSED_BODY_BREP(", 1);
    }
    bodies
}

fn assert_volume(observed: f64, expected: f64, what: &str) {
    let rel = (observed - expected).abs() / expected.abs().max(1.0);
    assert!(
        rel <= 1e-9,
        "{what}: volume from the STEP body is {observed} mm^3, expected {expected} mm^3 (rel error {rel:e})"
    );
}

/// Gate-S `C-AUDIT-S11-disjoint-shells`: a union of two disjoint 40 mm cubes (128,000 mm^3) must
/// export **two** solids, and each must still measure its own volume.
#[test]
fn disjoint_union_of_2_has_2_shells() {
    // Two different sizes so "each volume is correct" cannot be satisfied by duplicating one body.
    let left = box_at(10.0, 10.0, 10.0, [0.0, 0.0, 0.0], "small_body");
    let right = box_at(20.0, 20.0, 20.0, [100.0, 0.0, 0.0], "large_body");
    let union = union_of(&left, &right, "union_two_bodies");

    let exact = union
        .exact_brep
        .as_ref()
        .expect("the exact B-Rep of a union of two planar boxes must survive");
    assert_eq!(
        exact_body_count(exact),
        2,
        "the union of two disjoint boxes is two bodies, so its exact B-Rep must have 2 shells"
    );
    assert_volume(union.volume_mm3, 9_000.0, "in-memory union volume");

    let export = StepPart21Writer::new(false).compile_brep_solid_to_stp_with_honesty(&union);
    assert!(
        !export.text.is_empty(),
        "a two-body union is a body and must export bytes"
    );
    assert!(
        !export.honesty.degraded,
        "two disjoint planar boxes are exported as exact MANIFOLD_SOLID_BREP, not a degraded mesh: {:?}",
        export.honesty.degraded_reason
    );

    assert_eq!(
        count_entity(&export.text, "MANIFOLD_SOLID_BREP("),
        2,
        "S11: the union of two disjoint solids must write TWO MANIFOLD_SOLID_BREP (one per body), \
         not one header that silently claims both"
    );
    assert_eq!(
        count_entity(&export.text, "CLOSED_SHELL("),
        2,
        "S11: each body has its own CLOSED_SHELL; putting two disjoint shells in one CLOSED_SHELL \
         is a non-connected shell"
    );

    let bodies = step_body_volumes(&export.text);
    assert_eq!(
        bodies.len(),
        2,
        "two bodies must be reconstructable from the STEP file: {bodies:?}"
    );
    assert_ne!(
        bodies[0].0, bodies[1].0,
        "the two MANIFOLD_SOLID_BREP entities must be distinguishable bodies: {bodies:?}"
    );
    let mut volumes: Vec<f64> = bodies.iter().map(|(_, volume)| *volume).collect();
    volumes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_volume(volumes[0], 1_000.0, "10 mm cube body");
    assert_volume(volumes[1], 8_000.0, "20 mm cube body");
}

/// Gate-S `C-AUDIT-S11-disjoint-shells`: the number of `CLOSED_SHELL` in the file equals both the
/// number of `MANIFOLD_SOLID_BREP` and the number of bodies in the model — and the single-body path
/// stays exactly one shell.
#[test]
fn shell_count_equals_solid_count() {
    // Same operands as the frozen Gate-S audit case: two disjoint 40 mm cubes, 128,000 mm^3.
    let left = box_at(40.0, 40.0, 40.0, [0.0, 0.0, 0.0], "part_a");
    let right = box_at(40.0, 40.0, 40.0, [100.0, 0.0, 0.0], "part_b");
    let union = union_of(&left, &right, "union_two_40mm");
    let exact = union.exact_brep.as_ref().expect("exact B-Rep present");
    let model_bodies = exact_body_count(exact);
    assert_eq!(model_bodies, 2, "two disjoint 40 mm cubes are two bodies");
    assert_volume(union.volume_mm3, 128_000.0, "union of two 40 mm cubes");

    let export = StepPart21Writer::new(false).compile_brep_solid_to_stp_with_honesty(&union);
    let shells = count_entity(&export.text, "CLOSED_SHELL(");
    let solids = count_entity(&export.text, "MANIFOLD_SOLID_BREP(");
    assert_eq!(
        shells, solids,
        "every MANIFOLD_SOLID_BREP carries exactly one CLOSED_SHELL ({shells} shells vs {solids} solids)"
    );
    assert_eq!(
        shells, model_bodies,
        "the file must contain one CLOSED_SHELL per body of the model ({shells} shells for {model_bodies} bodies)"
    );

    // Control: a single body must still be exactly one shell / one solid (no regression to "N
    // shells always"), so the equality above is not satisfied by inflating every export.
    let single = box_at(40.0, 40.0, 40.0, [0.0, 0.0, 0.0], "single_part");
    let single_export = StepPart21Writer::new(false).compile_brep_solid_to_stp_with_honesty(&single);
    assert_eq!(
        count_entity(&single_export.text, "CLOSED_SHELL("),
        1,
        "single box: one CLOSED_SHELL"
    );
    assert_eq!(
        count_entity(&single_export.text, "MANIFOLD_SOLID_BREP("),
        1,
        "single box: one MANIFOLD_SOLID_BREP"
    );
}
