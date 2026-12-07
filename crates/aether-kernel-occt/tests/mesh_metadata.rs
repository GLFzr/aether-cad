//! Mesh, face/edge metadata and snapshot channels on the OCCT backend (contract D9, task T2m).
//!
//! The geometry is the same analytic fixture the other OCCT integration tests use: a `100 x 80 x 50`
//! box (volume 400,000 mm³, area 34,000 mm², 6 planar faces, 12 edges) and the same box with one
//! 80 mm edge filleted with r = 6 (a true rolling-ball fillet removes `80 * (36 - 9π)` mm³).
//!
//! `TessellatedSolidContract` is `f32`, so the assertions are about **structure and self-consistency**
//! plus independent analytic invariants (areas, lengths, a polyhedral volume), never about a
//! particular vertex count or vertex ordering: cadrum's `Solid::mesh` makes no promise about either
//! (`CADRUM_API_SURVEY.md` §2.8). The numbers that were actually measured are printed with
//! `println!` and recorded in `docs/evidence/T2m.log`.
//!
//! Contract D9.1 mapping pinned here: `positions`/`normals` every 3 floats, `indices` a multiple of
//! 3, `triangle_face_ids.len() == indices.len() / 3` and every id a dense 1-based face id (contract
//! D7.3, never a truncated address), and `dist_to_intersection` an all-zero placeholder with one
//! entry per vertex.
//!
//! `edge_polylines` follows the **cross-backend de-facto layout, not D9.1's "NaN separated" row**:
//! one stride-7 record per edge = `[start.xyz, end.xyz, dense edge_id]`, the same layout the
//! analytic kernel (`brep.rs`), `DeterministicMockKernel`'s fixture and the workbench GUI parser
//! use. D9.1's wording is a contract erratum (see `mesh.rs` module docs and `T2m.log` §12).
//!
//! Contract D9.2 placeholders pinned in [`export_snapshot_works_for_an_occt_solid`]:
//! `provenance_feature == ""` and `is_inner_cavity == false`.
#![cfg(feature = "occt")]

use std::collections::BTreeSet;

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract as P,
    SemanticSelectorContract as Sel, SourceSpanContract, SurfaceTypeTag, TopologyDomain,
};
use aether_kernel_occt::mesh::{mesh_with_tessellation, occt_default_tessellation};
use aether_kernel_occt::OcctKernel;
use cadrum::Tessellation;

use std::f64::consts::PI;

const BOX: [f64; 3] = [100.0, 80.0, 50.0];
/// Analytic surface area of the box: 2*(100*80 + 100*50 + 80*50) = 34,000 mm².
const BOX_AREA_MM2: f64 = 34_000.0;
/// Analytic total edge length of the box: 4*(100 + 80 + 50) = 920 mm.
const BOX_EDGE_LENGTH_MM: f64 = 920.0;
/// Volume removed by a true rolling-ball fillet of radius 6 on one 80 mm edge:
/// `L * (r² - πr²/4) = 80 * (36 - 9π)` mm³ (same formula as `tests/fatal_defects.rs`).
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;

fn assert_rel_eq(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

fn assert_abs_eq(actual: f64, expected: f64, abs_tol: f64, what: &str) {
    let error = (actual - expected).abs();
    assert!(
        error <= abs_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, absolute error {error:.3e} > {abs_tol:.1e}"
    );
}

/// Selects the `L` mm edge of the top face at `x = min_x` that runs along Y — identical to
/// `tests/fatal_defects.rs`: `EdgeParallel` keeps the four Y-parallel edges and the 45 mm sphere
/// around this edge's midpoint keeps exactly one (the next Y-parallel edge is 50 mm away).
fn lengthwise_top_edge_selector(midpoint: [f64; 3]) -> Sel {
    Sel {
        domain: TopologyDomain::Edges,
        predicate: P::And(vec![
            P::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 1.0,
            },
            P::WithinSphere {
                center: midpoint,
                radius_mm: 45.0,
            },
        ]),
    }
}

/// `100 x 80 x 50` box with the 80 mm top/min-x edge filleted with r = 6.
fn filleted_box(kernel: &OcctKernel) -> u64 {
    let base = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").unwrap();
    let selector = lengthwise_top_edge_selector([0.0, 40.0, 50.0]);
    let (filleted, warning) = kernel
        .apply_fillet(base, &selector, 6.0, "fillet-r6")
        .expect("a 6 mm fillet on an 80 mm edge of a 100x80x50 box must succeed");
    assert!(
        warning.is_none(),
        "the OCCT backend never self-heals, so a successful fillet carries no warning (contract D15.1)"
    );
    filleted
}

/// Selector that matches every face: `SurfaceKind(Any)` is the contract's "no surface constraint"
/// tag (`selector.rs` `surface_matches`), so the set must equal the whole face set.
fn all_faces_selector() -> Sel {
    Sel {
        domain: TopologyDomain::Faces,
        predicate: P::SurfaceKind(SurfaceTypeTag::Any),
    }
}

/// Selector that matches every convex edge: the DSL's default `fillet`/`chamfer` selector
/// (`edges(convex)`), so the regression test below drives the product path instead of a
/// hand-picked edge.
fn all_convex_edges_selector() -> Sel {
    Sel {
        domain: TopologyDomain::Edges,
        predicate: P::EdgeConvexity(EdgeConvexityTag::Convex),
    }
}

/// The source span used by snapshot calls that do not care about the caller's source position.
fn test_span() -> SourceSpanContract {
    SourceSpanContract {
        start_byte: 0,
        end_byte: 0,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    }
}

/// Signed polyhedral volume of a triangle soup, by the divergence theorem.
///
/// cadrum winds every triangle consistently with the outward face normal (`CADRUM_API_SURVEY.md`
/// §2.8 step 4), so the signed sum must be the enclosed volume, not its negative.
fn mesh_volume(positions: &[f32], indices: &[u32]) -> f64 {
    let point = |index: u32| -> [f64; 3] {
        let base = index as usize * 3;
        [
            positions[base] as f64,
            positions[base + 1] as f64,
            positions[base + 2] as f64,
        ]
    };
    let mut volume = 0.0_f64;
    for triangle in indices.as_chunks::<3>().0 {
        let [x0, y0, z0] = point(triangle[0]);
        let [x1, y1, z1] = point(triangle[1]);
        let [x2, y2, z2] = point(triangle[2]);
        // dot(v0, cross(v1, v2)) / 6
        let cross = [y1 * z2 - z1 * y2, z1 * x2 - x1 * z2, x1 * y2 - y1 * x2];
        volume += (x0 * cross[0] + y0 * cross[1] + z0 * cross[2]) / 6.0;
    }
    volume
}

/// Structural invariants every `TessellatedSolidContract` must satisfy (contract D9.1).
fn assert_contract_invariants(mesh: &aether_contracts::TessellatedSolidContract, label: &str) {
    assert!(
        mesh.positions.len().is_multiple_of(3),
        "{label}: positions must be a flat buffer of xyz triples, got {} floats",
        mesh.positions.len()
    );
    let vertex_count = mesh.positions.len() / 3;
    assert!(vertex_count > 0, "{label}: the mesh must have vertices");
    assert!(
        mesh.normals.len() == mesh.positions.len(),
        "{label}: normals and positions must have the same length (one normal per vertex), got {} vs {}",
        mesh.normals.len(),
        mesh.positions.len()
    );
    assert!(
        mesh.indices.len().is_multiple_of(3),
        "{label}: indices must be triangle triples, got {}",
        mesh.indices.len()
    );
    assert!(
        mesh.triangle_face_ids.len() == mesh.indices.len() / 3,
        "{label}: one triangle_face_id per triangle, got {} ids for {} triangles",
        mesh.triangle_face_ids.len(),
        mesh.indices.len() / 3
    );
    assert!(
        mesh.indices.iter().all(|&index| (index as usize) < vertex_count),
        "{label}: an index is out of range for {vertex_count} vertices"
    );
    assert!(
        mesh.positions.iter().all(|value| value.is_finite()),
        "{label}: positions must be finite"
    );
    assert!(
        mesh.normals.iter().all(|value| value.is_finite()),
        "{label}: normals must be finite"
    );
    assert!(
        !mesh.edge_polylines.is_empty(),
        "{label}: edge_polylines must not be empty (the mesh channel draws topology edges)"
    );
    // Cross-backend layout (the de-facto contract; D9.1's "NaN separated" row is a contract
    // erratum): one 7-float record per edge = start.xyz, end.xyz, dense edge id. The analytic
    // kernel, `DeterministicMockKernel`'s fixture and the workbench GUI parser all use this layout.
    assert!(
        mesh.edge_polylines.len().is_multiple_of(7),
        "{label}: edge_polylines must be a flat buffer of stride-7 edge records, got {} floats",
        mesh.edge_polylines.len()
    );
    for record in mesh.edge_polylines.as_chunks::<7>().0 {
        assert!(
            record[..6].iter().all(|value| value.is_finite()),
            "{label}: an edge polyline has a non-finite endpoint: {:?}",
            &record[..6]
        );
        assert!(
            record[6].is_finite() && record[6] >= 1.0 && record[6].fract() == 0.0,
            "{label}: the seventh float of an edge record must be a dense 1-based edge id, got {}",
            record[6]
        );
    }
    assert!(
        !mesh.edge_polylines.iter().any(|value| value.is_nan()),
        "{label}: the stride-7 edge layout carries no NaN separator (it is not a polyline buffer)"
    );
    // Contract D9.1: `dist_to_intersection` has no cadrum source; it is an explicit placeholder.
    assert_eq!(
        mesh.dist_to_intersection.len(),
        vertex_count,
        "{label}: the placeholder dist_to_intersection has one entry per vertex"
    );
    assert!(
        mesh.dist_to_intersection.iter().all(|&value| value == 0.0),
        "{label}: dist_to_intersection is a documented all-zero placeholder (contract D9.1)"
    );
}

#[test]
fn mesh_maps_to_the_contract_with_default_tessellation() {
    let kernel = OcctKernel::new();
    let handle = filleted_box(&kernel);

    // cadrum's own default (0.5 rad angular deflection): the test exercises the raw mapping, not
    // the product tessellation (which [`occt_default_tessellation`] tightens).
    let mesh = mesh_with_tessellation(&kernel, handle, Tessellation::default())
        .expect("Solid::mesh on the filleted box must succeed");
    assert_contract_invariants(&mesh, "default tessellation");

    let vertex_count = mesh.positions.len() / 3;
    let triangle_count = mesh.indices.len() / 3;
    let faces = kernel.face_metadata(handle).unwrap();
    let edges = kernel.edge_metadata(handle).unwrap();

    // Contract D7.3 cross-check on the edge channel: `edge_polylines` has one stride-7 record per
    // topological edge, and the seventh float of each record is the same dense `edge_id` that
    // `edge_metadata` reports — so a GUI can map a drawn edge back to its metadata row.
    assert_eq!(
        mesh.edge_polylines.len() / 7,
        edges.len(),
        "one stride-7 edge record per topological edge"
    );
    let polyline_edge_ids: BTreeSet<u32> = mesh
        .edge_polylines
        .as_chunks::<7>()
        .0
        .iter()
        .map(|record| record[6] as u32)
        .collect();
    let metadata_edge_ids: BTreeSet<u32> = edges.iter().map(|edge| edge.edge_id).collect();
    assert_eq!(
        polyline_edge_ids, metadata_edge_ids,
        "edge_polylines' dense edge ids must equal edge_metadata.edge_id (contract D7.3)"
    );
    assert_eq!(
        polyline_edge_ids,
        (1..=edges.len() as u32).collect::<BTreeSet<u32>>(),
        "the dense edge ids are 1-based and cover exactly the walked edges"
    );

    // Contract D7.3: every triangle_face_id is a dense 1-based face id of the same handle version.
    assert!(
        mesh.triangle_face_ids
            .iter()
            .all(|&id| id >= 1 && (id as usize) <= faces.len()),
        "triangle_face_ids must be dense ids in 1..={}, got {:?}",
        faces.len(),
        mesh.triangle_face_ids.iter().copied().max()
    );
    assert!(
        faces.len() >= 7,
        "a box with one filleted edge has the 6 original faces plus the fillet surface, got {}",
        faces.len()
    );

    // Independent invariant: the polyhedral volume from the returned positions/indices must match
    // the analytic filleted volume (a 2-facet prism "fillet" or a stale mesh would not).
    let expected_volume = BOX[0] * BOX[1] * BOX[2] - FILLET_REMOVED_MM3;
    let volume = mesh_volume(&mesh.positions, &mesh.indices);
    println!(
        "[T2m] default tessellation: vertices={vertex_count}, triangles={triangle_count}, \
         face_ids={}, faces={}, edges={}, edge_polylines={} floats ({} stride-7 records), \
         polyhedral volume={volume:.6} mm^3 (analytic {expected_volume:.6})",
        mesh.triangle_face_ids.len(),
        faces.len(),
        edges.len(),
        mesh.edge_polylines.len(),
        mesh.edge_polylines.len() / 7
    );
    assert!(
        volume > 0.0,
        "the polyhedral volume must be positive (outward triangle winding), got {volume}"
    );
    assert_rel_eq(volume, expected_volume, 0.02, "polyhedral volume of the filleted box");
}

#[test]
fn tighter_angular_deflection_adds_vertices() {
    let kernel = OcctKernel::new();
    let handle = filleted_box(&kernel);

    // Product default: angular deflection 0.2 rad (contract D9.1 recommends <= 0.2 rad because
    // cadrum's own 0.5 rad = 28.6 deg is too coarse).
    let product = occt_default_tessellation();
    assert!(
        product.deflection_angular <= 0.2,
        "occt_default_tessellation must tighten the angular deflection to <= 0.2 rad, got {}",
        product.deflection_angular
    );
    assert!(
        product.relative_linear,
        "the linear deflection stays relative (scale-independent)"
    );
    assert_abs_eq(
        product.deflection_linear,
        Tessellation::default().deflection_linear,
        0.0,
        "the linear deflection is inherited from cadrum's default",
    );

    let coarse = mesh_with_tessellation(&kernel, handle, Tessellation::default()).unwrap();
    let fine = mesh_with_tessellation(&kernel, handle, product).unwrap();

    let coarse_vertices = coarse.positions.len() / 3;
    let fine_vertices = fine.positions.len() / 3;
    println!(
        "[T2m] angular deflection 0.5 rad -> {coarse_vertices} vertices / {} triangles; \
         0.2 rad -> {fine_vertices} vertices / {} triangles; edge_polylines {} -> {} floats",
        coarse.indices.len() / 3,
        fine.indices.len() / 3,
        coarse.edge_polylines.len(),
        fine.edge_polylines.len()
    );
    assert!(
        fine_vertices > coarse_vertices,
        "0.2 rad must add vertices over 0.5 rad on the r=6 fillet: {fine_vertices} vs {coarse_vertices}"
    );
    // No NaN anywhere in the mesh channels (the stride-7 edge layout has no separator either).
    assert!(
        fine.positions.iter().all(|value| value.is_finite()),
        "a tighter tessellation must not introduce NaN positions"
    );
    assert!(
        fine.normals.iter().all(|value| value.is_finite()),
        "a tighter tessellation must not introduce NaN normals"
    );
    assert_contract_invariants(&fine, "0.2 rad tessellation");
}

#[test]
fn mesh_is_deterministic_on_the_same_solid() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").unwrap();

    // Both calls go through the product path (`solid_mesh` -> `occt_default_tessellation`), i.e. the
    // exact call a renderer makes. Same handle, same parameters: cadrum runs the mesher with
    // `isInParallel=false`, so the vertex order and every float must repeat bit-for-bit.
    let first = kernel.solid_mesh(handle).unwrap();
    let second = kernel.solid_mesh(handle).unwrap();

    assert_eq!(
        first.positions.len(),
        second.positions.len(),
        "the two meshes must have the same vertex count"
    );
    assert_eq!(first.indices, second.indices, "indices must repeat exactly");
    assert_eq!(
        first.triangle_face_ids, second.triangle_face_ids,
        "triangle_face_ids must repeat exactly"
    );
    let bits = |values: &[f32]| values.iter().map(|value| value.to_bits()).collect::<Vec<u32>>();
    assert_eq!(
        bits(&first.positions),
        bits(&second.positions),
        "positions must repeat bit-for-bit"
    );
    assert_eq!(
        bits(&first.normals),
        bits(&second.normals),
        "normals must repeat bit-for-bit"
    );
    assert_eq!(
        bits(&first.edge_polylines),
        bits(&second.edge_polylines),
        "edge_polylines must repeat bit-for-bit (stride-7 endpoint floats and dense edge ids)"
    );
    println!(
        "[T2m] determinism: vertices={}, triangles={}, edge_polylines={} floats repeated equally",
        first.positions.len() / 3,
        first.indices.len() / 3,
        first.edge_polylines.len()
    );
}

#[test]
fn face_and_edge_metadata_are_populated() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").unwrap();

    let faces = kernel.face_metadata(handle).unwrap();
    let edges = kernel.edge_metadata(handle).unwrap();
    assert_eq!(faces.len(), 6, "a box has 6 faces");
    assert_eq!(edges.len(), 12, "a box has 12 edges");

    let area_sum: f64 = faces.iter().map(|face| face.area_mm2).sum();
    assert_rel_eq(area_sum, BOX_AREA_MM2, 1e-6, "sum of face areas");

    let length_sum: f64 = edges.iter().map(|edge| edge.length_mm).sum();
    assert_rel_eq(length_sum, BOX_EDGE_LENGTH_MM, 1e-6, "sum of edge lengths");

    // `dihedral_angle_deg` follows the analytic backend's **exterior** convention (the one T4's
    // `EdgeConvexity` is documented against in `T4.log` §13.3: `Convex` = material angle < 180°,
    // exterior angle > 180°). A box edge is convex, so the exterior angle is 180° + 90° = 270°; the
    // angle between the two face normals is 90°, and `270 - 180 = 90`.
    for edge in &edges {
        assert_rel_eq(
            (edge.dihedral_angle_deg - 180.0).abs(),
            90.0,
            1e-6,
            "exterior dihedral angle of a box edge minus 180 (equals the 90 deg normals angle)",
        );
        assert_abs_eq(edge.dihedral_angle_deg, 270.0, 1e-6, "box edge exterior dihedral angle");
        assert_eq!(
            edge.convexity,
            EdgeConvexityTag::Convex,
            "every box edge is convex (material angle 90°)"
        );
        assert_eq!(
            edge.adjacent_face_ids.len(),
            2,
            "a manifold box edge has exactly two adjacent faces"
        );
        assert_eq!(
            edge.adjacent_face_ids.iter().copied().collect::<BTreeSet<u32>>().len(),
            2,
            "the two adjacent face ids must be distinct"
        );
        // A straight box edge: unit tangent, midpoint on the edge (inside the box bbox).
        let tangent_length = (edge.tangent[0].powi(2) + edge.tangent[1].powi(2) + edge.tangent[2].powi(2)).sqrt();
        assert_rel_eq(tangent_length, 1.0, 1e-9, "edge tangent must be a unit vector");
        for (axis, size) in BOX.iter().enumerate() {
            assert!(
                edge.midpoint_mm[axis] >= -1e-9 && edge.midpoint_mm[axis] <= size + 1e-9,
                "edge midpoint[{axis}] = {} is outside the box [0, {size}]",
                edge.midpoint_mm[axis]
            );
        }
        assert!(edge.length_mm > 0.0, "a box edge has positive length");
    }

    // Contract D9.2: the face bbox is aggregated from the mesh by `face_id`, so every planar box
    // face is flat in exactly one axis and the six boxes re-assemble the solid's bounding box.
    let mut union_min = [f64::INFINITY; 3];
    let mut union_max = [f64::NEG_INFINITY; 3];
    for face in &faces {
        assert_eq!(face.surface_kind, SurfaceTypeTag::Plane, "a box face is a plane");
        assert!(
            face.cylinder_radius_mm.is_none(),
            "a planar face has no cylinder radius"
        );
        let normal_length = (face.normal[0].powi(2) + face.normal[1].powi(2) + face.normal[2].powi(2)).sqrt();
        assert_rel_eq(
            normal_length,
            1.0,
            1e-9,
            "the sampled outward normal must be a unit vector",
        );
        let mut flat_axes = 0;
        for axis in 0..3 {
            let extent = face.bbox_max_mm[axis] - face.bbox_min_mm[axis];
            if extent.abs() <= 1e-3 {
                flat_axes += 1;
            }
            assert!(
                face.centroid_mm[axis] >= face.bbox_min_mm[axis] - 1e-3
                    && face.centroid_mm[axis] <= face.bbox_max_mm[axis] + 1e-3,
                "face {} centroid[{axis}] = {} is outside its aggregated bbox [{}, {}]",
                face.face_id,
                face.centroid_mm[axis],
                face.bbox_min_mm[axis],
                face.bbox_max_mm[axis]
            );
            union_min[axis] = union_min[axis].min(face.bbox_min_mm[axis]);
            union_max[axis] = union_max[axis].max(face.bbox_max_mm[axis]);
        }
        assert_eq!(
            flat_axes, 1,
            "a planar box face is flat in exactly one axis (face {})",
            face.face_id
        );
    }
    for axis in 0..3 {
        assert_abs_eq(union_min[axis], 0.0, 1e-3, "union of face bboxes: min");
        assert_abs_eq(union_max[axis], BOX[axis], 1e-3, "union of face bboxes: max");
    }

    // Contract D7.3 cross-check (moved here from T4): `face_metadata` and `query_selector` must
    // agree because both use the same dense `FaceIndex` for the same handle version.
    let selected = kernel.query_selector(handle, &all_faces_selector()).unwrap();
    let metadata_ids: BTreeSet<u32> = faces.iter().map(|face| face.face_id).collect();
    let selected_ids: BTreeSet<u32> = selected.into_iter().collect();
    assert_eq!(
        metadata_ids, selected_ids,
        "face_metadata face_ids must equal query_selector's ids for the same handle (contract D7.3)"
    );
    assert_eq!(
        metadata_ids,
        (1..=6).collect::<BTreeSet<u32>>(),
        "the dense mapping is 1-based and covers exactly the six faces"
    );

    // A closed cylinder exercises the branches the box cannot: a `Cylinder` surface with its radius,
    // a **seam edge** with a single adjacent face (tangent-smooth by construction, not a guess), and
    // curved rim circles whose length is a chord estimate of `2πr` (contract D9.2).
    let cylinder = kernel
        .create_cylinder(12.0, 50.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "cyl")
        .unwrap();
    let cylinder_faces = kernel.face_metadata(cylinder).unwrap();
    assert_eq!(
        cylinder_faces.len(),
        3,
        "a closed cylinder has two caps and one lateral face"
    );
    let lateral: Vec<_> = cylinder_faces
        .iter()
        .filter(|face| face.surface_kind == SurfaceTypeTag::Cylinder)
        .collect();
    assert_eq!(lateral.len(), 1, "exactly one face is a `Cylinder` surface");
    assert_abs_eq(
        lateral[0]
            .cylinder_radius_mm
            .expect("a cylindrical face must report its radius"),
        12.0,
        1e-9,
        "cylinder_radius_mm",
    );
    assert_rel_eq(
        lateral[0].area_mm2,
        2.0 * PI * 12.0 * 50.0,
        1e-9,
        "lateral face area of an r=12, h=50 cylinder",
    );

    let cylinder_edges = kernel.edge_metadata(cylinder).unwrap();
    assert_eq!(
        cylinder_edges.len(),
        3,
        "a closed cylinder has two rim circles plus one seam edge"
    );
    let mut rim_count = 0;
    let mut seam_count = 0;
    for edge in &cylinder_edges {
        match edge.adjacent_face_ids.len() {
            2 => {
                rim_count += 1;
                assert_abs_eq(
                    edge.dihedral_angle_deg,
                    270.0,
                    1e-6,
                    "a cylinder rim is a convex 90° edge (exterior 270°)",
                );
                assert_eq!(edge.convexity, EdgeConvexityTag::Convex);
                // Chord estimate of the full circumference: 0.0104 % short at the metadata sampling.
                assert_rel_eq(edge.length_mm, 2.0 * PI * 12.0, 1e-3, "rim circle length");
            }
            1 => {
                seam_count += 1;
                // A seam edge is the same surface on both sides: tangent-smooth by construction.
                assert_eq!(edge.convexity, EdgeConvexityTag::SmoothTangent);
                assert_abs_eq(edge.dihedral_angle_deg, 180.0, 0.0, "seam edge exterior angle");
                assert_rel_eq(edge.length_mm, 50.0, 1e-9, "seam edge length");
            }
            count => panic!("unexpected {count} adjacent faces on cylinder edge {}", edge.edge_id),
        }
    }
    assert_eq!((rim_count, seam_count), (2, 1), "two rim circles and one seam edge");

    println!(
        "[T2m] box metadata: {} faces, {} edges, area_sum={area_sum:.9} mm^2, \
         length_sum={length_sum:.9} mm, dihedral={:.6} deg (all Convex), dense face ids {:?}; \
         cylinder metadata: {} faces (lateral r=12), {} edges (2 rims + 1 seam, rim {:.6} mm vs 2*pi*r {:.6})",
        faces.len(),
        edges.len(),
        edges[0].dihedral_angle_deg,
        metadata_ids,
        cylinder_faces.len(),
        cylinder_edges.len(),
        cylinder_edges
            .iter()
            .find(|edge| edge.adjacent_face_ids.len() == 2)
            .map(|edge| edge.length_mm)
            .unwrap_or(f64::NAN),
        2.0 * PI * 12.0
    );
}

#[test]
fn export_snapshot_works_for_an_occt_solid() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(BOX[0], BOX[1], BOX[2], "box").unwrap();

    let span = SourceSpanContract {
        start_byte: 42,
        end_byte: 64,
        start_line: 3,
        start_col: 5,
        end_line: 3,
        end_col: 27,
    };
    let snapshot = kernel
        .export_snapshot(handle, 7, "box-feature", ConstructiveOpKind::Extrude, span)
        .expect("export_snapshot on an OCCT box must succeed");

    assert!(
        !snapshot.main_solid_mesh.positions.is_empty(),
        "main_solid_mesh must carry the solid's triangles"
    );
    assert_contract_invariants(&snapshot.main_solid_mesh, "snapshot main_solid_mesh");
    assert_eq!(snapshot.faces.len(), 6, "snapshot faces: a box has 6");
    assert_eq!(snapshot.edges.len(), 12, "snapshot edges: a box has 12");

    assert_rel_eq(snapshot.volume_after_mm3, 400_000.0, 1e-9, "snapshot volume_after_mm3");
    assert_rel_eq(
        snapshot.surface_area_mm2,
        BOX_AREA_MM2,
        1e-9,
        "snapshot surface_area_mm2",
    );
    assert_abs_eq(snapshot.center_of_mass_mm[0], 50.0, 1e-9, "center_of_mass_mm.x");
    assert_abs_eq(snapshot.center_of_mass_mm[1], 40.0, 1e-9, "center_of_mass_mm.y");
    assert_abs_eq(snapshot.center_of_mass_mm[2], 25.0, 1e-9, "center_of_mass_mm.z");
    for (axis, size) in BOX.iter().enumerate() {
        assert_abs_eq(snapshot.bbox_min_mm[axis], 0.0, 1e-5, "snapshot bbox_min_mm");
        assert_abs_eq(snapshot.bbox_max_mm[axis], *size, 1e-5, "snapshot bbox_max_mm");
    }
    assert!(
        snapshot.is_watertight,
        "a closed box must pass the single-shell watertight proxy"
    );
    // The OCCT kernel stores no per-handle "volume before this feature" (the handle table only owns
    // the shape), so volume_before is the fresh-handle placeholder 0.0 and volume_delta stays
    // self-consistent (after - before). AutoKernel (T5) overwrites both from its own record
    // (contract D16 inference 3).
    assert_abs_eq(
        snapshot.volume_before_mm3,
        0.0,
        0.0,
        "snapshot volume_before_mm3 placeholder",
    );
    assert_rel_eq(
        snapshot.volume_delta_mm3,
        snapshot.volume_after_mm3,
        1e-12,
        "volume_delta_mm3 = volume_after - volume_before",
    );
    assert!(
        snapshot.ghost_tool_mesh.is_none(),
        "a solid with no tool body has no ghost mesh"
    );
    assert!(
        snapshot.healing_warning.is_none(),
        "the OCCT backend never self-heals (contract D15.1)"
    );
    assert!(
        snapshot.execution_time_ms.is_finite() && snapshot.execution_time_ms >= 0.0,
        "execution_time_ms must be a measured, non-negative duration, got {}",
        snapshot.execution_time_ms
    );

    // Contract D9.2 placeholders, pinned explicitly so they cannot silently become "supported".
    for face in &snapshot.faces {
        assert_eq!(
            face.provenance_feature, "",
            "cadrum has no feature provenance, so provenance_feature stays the documented placeholder (D9.2)"
        );
        assert!(
            !face.is_inner_cavity,
            "cadrum exposes no shell ownership, so is_inner_cavity stays the documented false (D9.2)"
        );
    }

    // Inputs are passed through untouched.
    assert_eq!(snapshot.step_index, 7);
    assert_eq!(snapshot.feature_name, "box-feature");
    assert_eq!(snapshot.op_kind, ConstructiveOpKind::Extrude);
    assert_eq!(snapshot.source_span, span);

    println!(
        "[T2m] snapshot: volume_after={:.9} mm^3, area={:.9} mm^2, com={:?}, bbox={:?}-{:?}, \
         faces={}, edges={}, watertight={}, execution_time_ms={:.3}",
        snapshot.volume_after_mm3,
        snapshot.surface_area_mm2,
        snapshot.center_of_mass_mm,
        snapshot.bbox_min_mm,
        snapshot.bbox_max_mm,
        snapshot.faces.len(),
        snapshot.edges.len(),
        snapshot.is_watertight,
        snapshot.execution_time_ms
    );
}

#[test]
fn degenerate_edges_do_not_poison_edge_metadata() {
    // T3b / T5.5-review P2. A 100 x 80 x 6 plate with every convex edge filleted by r = 2 is a
    // healthy solid (volume 47,372.06 mm^3 < the 48,000 mm^3 plate, watertight), but OCCT's fillet
    // result contains at least one **zero-length edge**. Before the fix, `edge_metadata` turned that
    // single degenerate edge into `Err("the sampling of edge 0x... has zero length")` for the whole
    // channel, and `export_snapshot` -> `AutoKernel` dragged the failure into `/api/evaluate`.
    //
    // Contract D9.2 already says the length is a polyline estimate with no `Edge::length()`; a
    // degenerate edge (two coincident endpoints) legitimately measures 0.0. Zero is a measured
    // value, not a measurement failure, so the channel must report it and keep going.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(BOX[0], BOX[1], 6.0, "plate").unwrap();
    let selector = all_convex_edges_selector();
    let selected = kernel
        .query_selector(base, &selector)
        .expect("the convex-edge selector must resolve on a 100x80x6 box");
    assert_eq!(
        selected.len(),
        12,
        "a box has 12 convex edges (T4's two-sided probe), got {selected:?}"
    );

    let (filleted, warning) = kernel
        .apply_fillet(base, &selector, 2.0, "fillet-r2")
        .expect("r = 2 fits a 6 mm plate (r + r < 6), so the legal fillet must stay accepted");
    assert!(
        warning.is_none(),
        "the OCCT backend never self-heals: success carries no warning (contract D15.1)"
    );

    let metrics = kernel.solid_metrics(filleted).unwrap();
    assert!(
        metrics.volume_mm3 > 0.0 && metrics.volume_mm3 < 48_000.0,
        "a legal 2 mm fillet on a 48,000 mm^3 plate only removes material, got {:.9} mm^3",
        metrics.volume_mm3
    );

    let edges = kernel.edge_metadata(filleted).expect(
        "edge_metadata must tolerate a degenerate (zero-length) edge: a zero length is an honest \
         measurement, not a failure (T3b / T5.5-review P2)",
    );
    let zero_length: Vec<_> = edges.iter().filter(|edge| edge.length_mm == 0.0).collect();
    println!(
        "[T3b] 100x80x6 plate + fillet(edges(convex), r=2): volume={:.9} mm^3, edges={}, \
         zero-length edges={} (dense ids {:?})",
        metrics.volume_mm3,
        edges.len(),
        zero_length.len(),
        zero_length.iter().map(|edge| edge.edge_id).collect::<Vec<_>>()
    );
    assert!(
        !zero_length.is_empty(),
        "the fillet result must contain at least one zero-length edge (the case that used to kill \
         the channel); got {} edges and none with length 0.0",
        edges.len()
    );
    for edge in &zero_length {
        // Contract D9.2's honest fallbacks for an edge whose tangent/convexity are undefined:
        // the zero vector is already the documented answer of `edge_tangent` for a fully degenerate
        // edge, and 180 deg / `SmoothTangent` is the same pair the analytic backend reports for an
        // edge it cannot classify (`brep.rs`, one-adjacent-face edges).
        assert_eq!(
            edge.tangent,
            [0.0, 0.0, 0.0],
            "a degenerate edge has no direction, so its tangent is the zero vector (edge {})",
            edge.edge_id
        );
        assert_eq!(
            edge.dihedral_angle_deg, 180.0,
            "a degenerate edge is reported at the tangent-smooth exterior angle 180.0, edge {}",
            edge.edge_id
        );
        assert_eq!(
            edge.convexity,
            EdgeConvexityTag::SmoothTangent,
            "a degenerate edge is reported SmoothTangent, edge {}",
            edge.edge_id
        );
        assert!(
            edge.midpoint_mm.iter().all(|value| value.is_finite()),
            "the degenerate edge's midpoint must still be a finite point, got {:?} (edge {})",
            edge.midpoint_mm,
            edge.edge_id
        );
        assert!(
            !edge.adjacent_face_ids.is_empty(),
            "the degenerate edge still reports its adjacent faces, edge {}",
            edge.edge_id
        );
    }

    // The channel the review actually saw fail: `export_snapshot` is what `AutoKernel` forwards to
    // `/api/evaluate`. It must now survive the degenerate edge as well.
    let snapshot = kernel
        .export_snapshot(filleted, 1, "fillet-r2", ConstructiveOpKind::Fillet, test_span())
        .expect("export_snapshot must survive the degenerate edge too (T3b / T5.5-review P2)");
    assert_eq!(
        snapshot.edges.len(),
        edges.len(),
        "the snapshot's edge list must match edge_metadata's"
    );
    assert!(
        snapshot.is_watertight,
        "the legal 2 mm fillet result is a closed single shell (measured watertight=true)"
    );
    assert!(
        snapshot.volume_after_mm3 > 0.0 && snapshot.volume_after_mm3 < 48_000.0,
        "snapshot volume_after must be the filleted plate, got {:.9}",
        snapshot.volume_after_mm3
    );
}
