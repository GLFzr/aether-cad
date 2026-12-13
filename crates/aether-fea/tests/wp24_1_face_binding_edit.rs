//! WP-24.1 — a face boundary condition stored from one build must survive a parameter edit.
//!
//! This test is deliberately written against the *public solver entry point* only, so that the
//! pre-fix baseline can express the same requirement with the only selection mechanism it has (an
//! infinite axis `Plane`). The acceptance assertion is unchanged across the fix:
//!
//! 1. build a 100 × 10 × 10 mm bar, store "clamp the −X end face, pull the +X end face with
//!    10 MPa" and solve;
//! 2. rebuild the *same* body with length 120 mm;
//! 3. re-apply the stored boundary condition unchanged and require a solve whose loaded area is
//!    still the 10 × 10 mm end face (100 mm²) and whose mean axial displacement tracks `σ·L/E` for
//!    the current length.
//!
//! On the baseline the stored plane is at `x = 100`, which is *inside* the rebuilt body: the load
//! matches no boundary face and the solve is refused (recorded in `proven_red.json`). After the fix
//! the selection is the TNP persistent name of the end face, so it follows the edit.

use aether_contracts::GeometryKernelTrait;
use aether_fea::{
    mesh_prismatic, solve_linear_static, Axis, BoundaryConditions, LinearElasticMaterial, MeshOptions, Plane,
    TetMesh, TriMesh,
};
use aether_kernel::tessellator::HybridGeometryKernel;

struct Body {
    mesh: TetMesh,
    axial_max_mm: f64,
}

fn bar(length: f64) -> Body {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .create_box(length, 10.0, 10.0, "wp24_1_edit")
        .expect("create_box");
    let contract = kernel.solid_mesh(handle).expect("solid_mesh");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld tessellation");
    let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(0, 8)).expect("tet mesh");
    assert!(
        (report.axis_length_mm - length).abs() < 1.0e-9,
        "axis length {} vs {length}",
        report.axis_length_mm
    );
    Body {
        mesh,
        axial_max_mm: report.axial_max_mm,
    }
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
    let bc = BoundaryConditions::new()
        .with_fixed_plane(Plane::new(Axis::X, 0.0, 1.0e-9).expect("root plane"))
        .with_surface_traction(
            Plane::new(Axis::X, first.axial_max_mm, 1.0e-9).expect("end plane"),
            [sigma_mpa, 0.0, 0.0],
        );
    let solution_a = solve_linear_static(&first.mesh, &material, &bc).expect("solve on the 100 mm build");
    let area_a = solution_a.boundary_traction_area_mm2;
    let tip_a = mean_axial_on_end_face(&first.mesh, &solution_a.displacements, 100.0);
    let analytic_a = sigma_mpa * 100.0 / 210_000.0;

    // --- parameter edit: the same stored boundary condition, a 120 mm body --------------------
    let second = bar(120.0);
    let solution_b = solve_linear_static(&second.mesh, &material, &bc)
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
    assert!((area_a - 100.0).abs() < 1.0e-9, "area on the 100 mm build {area_a}");
    assert!((area_b - 100.0).abs() < 1.0e-9, "area on the 120 mm build {area_b}");
    assert!(rel_a < 0.02, "100 mm tip error {rel_a:.3e}");
    assert!(rel_b < 0.02, "120 mm tip error {rel_b:.3e}");
}
