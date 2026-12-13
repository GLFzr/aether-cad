//! WP-24.1 — a face boundary condition stored from one build must survive a parameter edit.
//!
//! This test is deliberately written against the *public solver entry point* only. On the pre-fix
//! baseline the same requirement was expressed with the only selection mechanism that existed (an
//! infinite axis `Plane`); the loaded plane stayed at `x = 100`, became interior in the rebuilt
//! 120 mm body and the solve was refused (that run is recorded in `proven_red.json`,
//! `proven_red_face_binding.log`). The acceptance assertion below is unchanged across the fix:
//!
//! 1. build a 100 × 10 × 10 mm bar, store "clamp the −X end face, pull the +X end face with
//!    10 MPa" (now as TNP persistent names) and solve;
//! 2. rebuild the *same* body with length 120 mm;
//! 3. re-apply the stored boundary condition unchanged and require a solve whose loaded area is
//!    still the 10 × 10 mm end face (100 mm²) and whose mean axial displacement tracks `σ·L/E` for
//!    the current length.

use aether_contracts::{FaceMetadataContract, GeometryKernelTrait, SurfaceTypeTag};
use aether_fea::fem::{solve_linear_static_faces, FaceBoundaryConditions, FaceTopology, PersistentFace};
use aether_fea::{mesh_prismatic, LinearElasticMaterial, MeshOptions, TetMesh, TriMesh};
use aether_kernel::tessellator::HybridGeometryKernel;

struct Body {
    mesh: TetMesh,
    topology: FaceTopology,
    faces: Vec<FaceMetadataContract>,
}

fn bar(length: f64) -> Body {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .create_box(length, 10.0, 10.0, "wp24_1_edit")
        .expect("create_box");
    let faces = kernel.face_metadata(handle).expect("face_metadata");
    let contract = kernel.solid_mesh(handle).expect("solid_mesh");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld tessellation");
    let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(0, 8)).expect("tet mesh");
    assert!(
        (report.axis_length_mm - length).abs() < 1.0e-9,
        "axis length {} vs {length}",
        report.axis_length_mm
    );
    let topology = FaceTopology::from_faces(faces.clone()).expect("topology");
    Body { mesh, topology, faces }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn face_by_normal(faces: &[FaceMetadataContract], normal: [f64; 3]) -> PersistentFace {
    for face in faces {
        if face.surface_kind != SurfaceTypeTag::Plane {
            continue;
        }
        let len = dot(face.normal, face.normal).sqrt();
        if len > 0.0 && dot(face.normal, normal) / len > 0.999 {
            let id = face
                .persistent_id
                .unwrap_or_else(|| panic!("face {} has no TNP persistent id", face.face_id));
            return PersistentFace::new(id).expect("non-zero name");
        }
    }
    panic!("no planar face with normal {normal:?}");
}

fn mean_axial_on_end_face(mesh: &TetMesh, displacements: &[[f64; 3]], axial: f64) -> f64 {
    let mut sum = 0.0;
    let mut count = 0usize;
    for (node, p) in mesh.nodes().iter().enumerate() {
        if (p[0] - axial).abs() < 1.0e-6 {
            sum += displacements[node][0];
            count += 1;
        }
    }
    assert!(count > 0, "no node at x = {axial}");
    sum / count as f64
}

#[test]
fn stored_end_face_binding_survives_a_length_parameter_edit() {
    let material = LinearElasticMaterial::structural_steel();
    let sigma_mpa = 10.0;

    let first = bar(100.0);
    let fixed = face_by_normal(&first.faces, [-1.0, 0.0, 0.0]);
    let loaded = face_by_normal(&first.faces, [1.0, 0.0, 0.0]);
    let bc = FaceBoundaryConditions::new()
        .with_fixed_face(fixed, [true, true, true])
        .with_face_traction(loaded, [sigma_mpa, 0.0, 0.0]);
    let solution_a =
        solve_linear_static_faces(&first.mesh, &material, &first.topology, &bc).expect("solve on the 100 mm build");
    let area_a = solution_a.boundary_traction_area_mm2;
    let tip_a = mean_axial_on_end_face(&first.mesh, &solution_a.displacements, 100.0);
    let analytic_a = sigma_mpa * 100.0 / 210_000.0;

    // --- parameter edit: the same stored boundary condition, a 120 mm body --------------------
    let second = bar(120.0);
    let solution_b = solve_linear_static_faces(&second.mesh, &material, &second.topology, &bc)
        .expect("the stored end-face binding must survive the parameter edit");
    let area_b = solution_b.boundary_traction_area_mm2;
    let tip_b = mean_axial_on_end_face(&second.mesh, &solution_b.displacements, 120.0);
    let analytic_b = sigma_mpa * 120.0 / 210_000.0;
    let rel_a = (tip_a - analytic_a).abs() / analytic_a;
    let rel_b = (tip_b - analytic_b).abs() / analytic_b;
    println!(
        "stored face binding: 100 mm -> area {area_a:.9} mm^2, tip {tip_a:.12e} mm vs {analytic_a:.12e} (rel {rel_a:.3e}); \
         120 mm -> area {area_b:.9} mm^2, tip {tip_b:.12e} mm vs {analytic_b:.12e} (rel {rel_b:.3e})"
    );
    println!(
        "applied load: 100 mm -> {:?} N, 120 mm -> {:?} N; TNP names {fixed} (clamped) and {loaded} (loaded)",
        solution_a.applied_load_n, solution_b.applied_load_n
    );
    assert!((area_a - 100.0).abs() < 1.0e-9, "area on the 100 mm build {area_a}");
    assert!((area_b - 100.0).abs() < 1.0e-9, "area on the 120 mm build {area_b}");
    assert!(rel_a < 0.02, "100 mm tip error {rel_a:.3e}");
    assert!(rel_b < 0.02, "120 mm tip error {rel_b:.3e}");
}
