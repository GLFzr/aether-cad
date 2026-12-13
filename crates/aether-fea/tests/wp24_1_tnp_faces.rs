//! WP-24.1 — TNP (`PersistentId`) face boundary conditions for the linear-static solver.
//!
//! The acceptance behaviour is *identity*, not geometry: a face selection stored as a TNP
//! persistent name must bind the same topological face of the rebuilt body after a parameter edit,
//! even though every coordinate of that face changed. A name that cannot be resolved is an explicit
//! error naming the face; there is no fallback to the old infinite `Plane` approximation.
//!
//! Run with `--nocapture` for the evidence table quoted in
//! `docs/evidence/waves/WP-24.1/REPORT.md`.

use aether_contracts::{FaceMetadataContract, GeometryKernelTrait, SurfaceTypeTag};
use aether_fea::fem::{
    solve_linear_static_faces, FaceBoundaryConditions, FaceTopology, PersistentFace,
};
use aether_fea::{mesh_prismatic, LinearElasticMaterial, MeshOptions, PrismMeshReport, TetMesh, TriMesh};
use aether_kernel::tessellator::HybridGeometryKernel;

struct Body {
    mesh: TetMesh,
    report: PrismMeshReport,
    faces: Vec<FaceMetadataContract>,
    topology: FaceTopology,
}

/// Builds a `length × 10 × 10 mm` box through the kernel's B-Rep channel, stamps its TNP names
/// (the kernel does that already), meshes it prismatically and wraps the metadata.
fn bar(length: f64) -> Body {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .create_box(length, 10.0, 10.0, "wp24_1_tnp")
        .expect("create_box");
    let faces = kernel.face_metadata(handle).expect("face_metadata");
    let contract = kernel.solid_mesh(handle).expect("solid_mesh");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld tessellation");
    let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(0, 8)).expect("tet mesh");
    let topology = FaceTopology::from_faces(faces.clone()).expect("topology");
    Body {
        mesh,
        report,
        faces,
        topology,
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The planar face whose outward normal is `normal`, as a TNP persistent name.
fn face_by_normal(faces: &[FaceMetadataContract], normal: [f64; 3]) -> PersistentFace {
    let mut found = None;
    for face in faces {
        if face.surface_kind != SurfaceTypeTag::Plane {
            continue;
        }
        let len = dot(face.normal, face.normal).sqrt();
        if len <= 0.0 {
            continue;
        }
        if dot(face.normal, normal) / len > 0.999 {
            found = Some(face);
            break;
        }
    }
    let face = found.unwrap_or_else(|| panic!("no planar face with normal {normal:?} in {faces:#?}"));
    let id = face
        .persistent_id
        .unwrap_or_else(|| panic!("face {} carries no TNP persistent id", face.face_id));
    PersistentFace::new(id).expect("non-zero persistent id")
}

fn mean_component_on_plane(
    mesh: &TetMesh,
    values: &[[f64; 3]],
    axial: f64,
    component: usize,
) -> f64 {
    let mut sum = 0.0;
    let mut count = 0usize;
    for (node, p) in mesh.nodes().iter().enumerate() {
        if (p[0] - axial).abs() < 1.0e-6 {
            sum += values[node][component];
            count += 1;
        }
    }
    assert!(count > 0, "no node at x = {axial}");
    sum / count as f64
}

/// **Required criterion.** A boundary condition stored from the 100 mm build — a clamped `-X` face
/// and a uniform 10 MPa traction on the `+X` face — is re-applied unchanged to the 120 mm rebuild.
/// Both solves must succeed, both must load exactly the 10 × 10 mm end face (100 mm²), and the mean
/// axial displacement must track `σ·L/E` for the *current* length.
///
/// On the pre-fix baseline this test expressed the same requirement with the only available
/// selection mechanism (`Plane` at the old offset): on the rebuilt body that plane is in the
/// interior, so the load matched no boundary face and the solve was refused. That run is recorded in
/// `proven_red.json`.
#[test]
fn stored_end_face_binding_survives_a_length_parameter_edit() {
    let material = LinearElasticMaterial::structural_steel();
    let sigma_mpa = 10.0;

    let first = bar(100.0);
    assert!(
        (first.report.axis_length_mm - 100.0).abs() < 1.0e-9,
        "axis length {}",
        first.report.axis_length_mm
    );
    let fixed = face_by_normal(&first.faces, [-1.0, 0.0, 0.0]);
    let loaded = face_by_normal(&first.faces, [1.0, 0.0, 0.0]);
    let bc = FaceBoundaryConditions::new()
        .with_fixed_face(fixed, [true, true, true])
        .with_face_traction(loaded, [sigma_mpa, 0.0, 0.0]);

    let solution_a = solve_linear_static_faces(&first.mesh, &material, &first.topology, &bc)
        .expect("solve on the 100 mm build");
    let area_a = solution_a.boundary_traction_area_mm2;
    let tip_a = mean_component_on_plane(&first.mesh, &solution_a.displacements, 100.0, 0);
    let analytic_a = sigma_mpa * 100.0 / 210_000.0;
    let rel_a = (tip_a - analytic_a).abs() / analytic_a;

    // --- parameter edit: same persistent names, every coordinate changed -----------------------
    let second = bar(120.0);
    assert!(
        (second.report.axis_length_mm - 120.0).abs() < 1.0e-9,
        "axis length {}",
        second.report.axis_length_mm
    );
    let solution_b = solve_linear_static_faces(&second.mesh, &material, &second.topology, &bc)
        .expect("the stored face binding must survive the parameter edit");
    let area_b = solution_b.boundary_traction_area_mm2;
    let tip_b = mean_component_on_plane(&second.mesh, &solution_b.displacements, 120.0, 0);
    let analytic_b = sigma_mpa * 120.0 / 210_000.0;
    let rel_b = (tip_b - analytic_b).abs() / analytic_b;

    println!(
        "TNP face edit: 100 mm -> area {area_a:.9} mm^2, tip {tip_a:.12e} mm vs {analytic_a:.12e} (rel {rel_a:.3e}); \
         120 mm -> area {area_b:.9} mm^2, tip {tip_b:.12e} mm vs {analytic_b:.12e} (rel {rel_b:.3e})"
    );
    println!(
        "applied load: 100 mm -> {:?} N, 120 mm -> {:?} N",
        solution_a.applied_load_n, solution_b.applied_load_n
    );

    // The 10 x 10 mm end face is selected in *both* builds, although its x coordinate changed.
    assert!((area_a - 100.0).abs() < 1.0e-9, "area on 100 mm build {area_a}");
    assert!((area_b - 100.0).abs() < 1.0e-9, "area on 120 mm build {area_b}");
    assert!(
        (solution_a.applied_load_n[0] - 1000.0).abs() < 1.0e-6,
        "{:?}",
        solution_a.applied_load_n
    );
    assert!(
        (solution_b.applied_load_n[0] - 1000.0).abs() < 1.0e-6,
        "{:?}",
        solution_b.applied_load_n
    );
    // End-face mean axial displacement tracks sigma*L/E (the fully clamped root is a boundary layer,
    // so the tolerance is the 2 % axial-bar band the WP-I9 test already uses, not machine epsilon).
    assert!(rel_a < 0.02, "100 mm tip error {rel_a:.3e}");
    assert!(rel_b < 0.02, "120 mm tip error {rel_b:.3e}");
}

/// Per-component Dirichlet constraints on TNP faces + a TNP face traction reproduce the exact
/// uniaxial tension field of a bar that is only restrained *normal* to three faces — a linear
/// displacement field, so constant-strain tetrahedra must represent it to machine precision.
#[test]
fn normal_only_face_constraints_reproduce_uniaxial_tension_exactly() {
    let body = bar(100.0);
    let material = LinearElasticMaterial::structural_steel();
    let sigma_mpa = 10.0;
    let fixed_x = face_by_normal(&body.faces, [-1.0, 0.0, 0.0]);
    let fixed_y = face_by_normal(&body.faces, [0.0, -1.0, 0.0]);
    let fixed_z = face_by_normal(&body.faces, [0.0, 0.0, -1.0]);
    let loaded = face_by_normal(&body.faces, [1.0, 0.0, 0.0]);
    let bc = FaceBoundaryConditions::new()
        .with_fixed_face(fixed_x, [true, false, false])
        .with_fixed_face(fixed_y, [false, true, false])
        .with_fixed_face(fixed_z, [false, false, true])
        .with_face_traction(loaded, [sigma_mpa, 0.0, 0.0]);
    let solution =
        solve_linear_static_faces(&body.mesh, &material, &body.topology, &bc).expect("uniaxial solve");

    let young = material.young_modulus_mpa;
    let poisson = material.poisson_ratio;
    let mut worst_u = 0.0f64;
    for (node, p) in body.mesh.nodes().iter().enumerate() {
        let exact = [
            sigma_mpa * p[0] / young,
            -poisson * sigma_mpa * p[1] / young,
            -poisson * sigma_mpa * p[2] / young,
        ];
        for k in 0..3 {
            let scale = (sigma_mpa * 100.0 / young).abs();
            worst_u = worst_u.max((solution.displacements[node][k] - exact[k]).abs() / scale);
        }
    }
    let mut worst_stress = 0.0f64;
    for stress in &solution.element_stress {
        worst_stress = worst_stress.max((stress[0] - sigma_mpa).abs() / sigma_mpa);
        for k in 1..6 {
            worst_stress = worst_stress.max(stress[k].abs() / sigma_mpa);
        }
    }
    println!(
        "normal-only face constraints: worst displacement rel error {worst_u:.3e}, worst stress rel error {worst_stress:.3e}, \
         applied {:?} N, loaded area {:.6} mm^2, fixed dofs {}",
        solution.applied_load_n, solution.boundary_traction_area_mm2, solution.fixed_dof_count
    );
    assert!(worst_u < 1.0e-9, "displacement rel error {worst_u:.3e}");
    assert!(worst_stress < 1.0e-9, "stress rel error {worst_stress:.3e}");
    assert!((solution.boundary_traction_area_mm2 - 100.0).abs() < 1.0e-9);
}

/// A name that is not in the current build is an explicit error that prints the name; there is no
/// plane fallback and no "empty selection" that would silently apply nothing.
#[test]
fn unresolved_persistent_face_is_refused_by_name() {
    let body = bar(50.0);
    let material = LinearElasticMaterial::structural_steel();
    let missing = PersistentFace::new(0xdead_beef_0bad_f00d).expect("non-zero name");
    let bc = FaceBoundaryConditions::new().with_fixed_face(missing, [true, true, true]);
    let error = solve_linear_static_faces(&body.mesh, &material, &body.topology, &bc)
        .expect_err("an unknown persistent face must be refused");
    let text = error.to_string();
    println!("unresolved face error: {text}");
    assert!(text.contains("0xdeadbeef0badf00d"), "{text}");
    assert!(
        text.to_lowercase().contains("no fallback") || text.to_lowercase().contains("plane"),
        "{text}"
    );

    assert!(PersistentFace::new(0).is_err(), "name 0 is not a dense TNP name");
}

/// A curved face cannot be turned into a plane: the resolver refuses it and names the surface kind
/// instead of selecting a bounding box approximation of it.
#[test]
fn curved_persistent_face_is_refused_instead_of_approximated() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .sphere_solid(15.0, [0.0, 0.0, 0.0], "wp24_1_curved")
        .expect("sphere_solid");
    let faces = kernel.face_metadata(handle).expect("sphere face metadata");
    let topology = FaceTopology::from_faces(faces.clone()).expect("sphere topology");
    let curved = faces
        .iter()
        .find(|face| face.surface_kind != SurfaceTypeTag::Plane)
        .expect("the sphere must have a curved face");
    let id = curved
        .persistent_id
        .expect("the kernel stamps TNP names on every face");
    let face = PersistentFace::new(id).expect("non-zero name");

    let body = bar(50.0);
    let error = topology
        .resolve(&body.mesh, face)
        .expect_err("a curved face must be refused");
    let text = error.to_string();
    println!("curved face refusal: {text}");
    assert!(
        text.to_lowercase().contains("sphere")
            || text.to_lowercase().contains("cylinder")
            || text.to_lowercase().contains("nurbs"),
        "{text}"
    );
}
