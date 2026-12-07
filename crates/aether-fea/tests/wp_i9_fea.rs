//! WP-I9 acceptance tests: B-Rep tessellation → tetrahedral mesh → linear-elastic FEA.
//!
//! The required criterion is `tet_mesh_converges_on_cantilever`; the other tests measure the mesh
//! quality invariants (volume conservation, no inverted elements, boundary nodes on the solid,
//! interior nodes inside the solid, conformity), the honest refusal of non-prismatic curved B-Reps,
//! and the measured limitation of the constant-strain element (which is why the acceptance solve
//! uses the ten-node quadratic tetrahedron).

use aether_contracts::GeometryKernelTrait;
use aether_fea::{
    mesh_prismatic, run_cantilever_benchmark, solve_linear_static, solve_linear_static_quadratic, Axis,
    BoundaryConditions, CantileverLevel, CantileverSpec, FeaError, LinearElasticMaterial, MeshOptions, Plane,
    QuadraticTetMesh, TriMesh,
};
use aether_kernel::tessellator::HybridGeometryKernel;

/// Builds a closed triangle surface mesh of a kernel box and returns it with the kernel's own
/// closed-form volume and surface area (the oracle for the mesh-conservation checks).
fn kernel_box_surface(dx: f64, dy: f64, dz: f64) -> (TriMesh, f64, f64) {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(dx, dy, dz, "wp_i9_test_box").expect("create_box");
    let contract = kernel.solid_mesh(handle).expect("solid_mesh");
    let metrics = kernel.solid_metrics(handle).expect("solid_metrics");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld tessellation");
    (surface, metrics.volume_mm3, metrics.surface_area_mm2)
}

/// Asserts the mesh-quality invariants shared by every tetrahedralization the crate produces.
fn assert_mesh_quality(report: &aether_fea::PrismMeshReport, reference_volume_mm3: f64, context: &str) {
    assert!(
        (report.tet_mesh_volume_mm3 - reference_volume_mm3).abs() / reference_volume_mm3 < 1.0e-6,
        "{context}: tet volume {:.9} vs reference {:.9} (relative {:.3e})",
        report.tet_mesh_volume_mm3,
        reference_volume_mm3,
        report.volume_relative_error
    );
    assert_eq!(
        report.quality.negative_tet_count, 0,
        "{context}: inverted elements exist"
    );
    assert_eq!(
        report.quality.zero_tet_count, 0,
        "{context}: zero-volume elements exist"
    );
    assert!(
        report.quality.is_conforming,
        "{context}: mesh is not a conforming tetrahedralization"
    );
    assert!(
        report.max_boundary_node_surface_distance_mm < 1.0e-6,
        "{context}: a boundary node sits {:.3e} mm off the input surface",
        report.max_boundary_node_surface_distance_mm
    );
    assert_eq!(
        report.interior_nodes_outside_solid, 0,
        "{context}: interior nodes outside the solid"
    );
    assert!(
        report.quality.min_normalized_quality > 0.005,
        "{context}: min normalized quality {:.4e}",
        report.quality.min_normalized_quality
    );
}

/// Required criterion: `tet_mesh_converges_on_cantilever`.
///
/// A 100 x 10 x 10 mm steel cantilever is built from the kernel's B-Rep tessellation of a box,
/// clamped on one end face, loaded on the free end face with a uniform traction whose resultant is
/// `P = 100 N`, and solved on four refinement levels. The Euler–Bernoulli closed form
/// `δ = P·L³/(3·E·I)` with `I = b·h³/12 = 833.333… mm⁴` gives `δ = 0.190476… mm`; it is computed
/// here from the formula (never from the finite-element answer).
#[test]
fn tet_mesh_converges_on_cantilever() {
    let (surface, kernel_volume_mm3, kernel_area_mm2) = kernel_box_surface(100.0, 10.0, 10.0);
    // The tessellation must be the exact box: volume and area agree with the kernel's closed form.
    assert!((surface.signed_volume_mm3() - kernel_volume_mm3).abs() / kernel_volume_mm3 < 1.0e-9);
    assert!((surface.surface_area_mm2() - kernel_area_mm2).abs() / kernel_area_mm2 < 1.0e-9);

    let levels = [
        CantileverLevel {
            refinement_levels: 0,
            layers: 8,
        },
        CantileverLevel {
            refinement_levels: 1,
            layers: 16,
        },
        CantileverLevel {
            refinement_levels: 2,
            layers: 16,
        },
        CantileverLevel {
            refinement_levels: 2,
            layers: 32,
        },
    ];
    let spec = CantileverSpec::wp_i9_steel_cantilever();
    let report = run_cantilever_benchmark(&surface, &spec, &levels).expect("cantilever benchmark");

    // The closed-form oracle is computed *independently here* from the benchmark definition
    // (I = b·h³/12, δ = P·L³/(3·E·I)) — never read from the crate's report — so a fabricated
    // "analytic" value inside the implementation cannot make the criterion pass.
    let independent_inertia = spec.width_mm * spec.height_mm.powi(3) / 12.0;
    let independent_delta =
        spec.tip_load_n * spec.length_mm.powi(3) / (3.0 * spec.young_modulus_mpa * independent_inertia);
    assert!(
        (report.analytic_tip_deflection_mm - independent_delta).abs() / independent_delta < 1.0e-12,
        "the report's Euler-Bernoulli oracle {} disagrees with the independently computed {}",
        report.analytic_tip_deflection_mm,
        independent_delta
    );
    assert!((report.moment_of_inertia_mm4 - independent_inertia).abs() / independent_inertia < 1.0e-12);
    // Explicit element-type assertion (review B5): the 5 % criterion must be met by the ten-node
    // quadratic tet, not by the measurably-too-stiff constant-strain element.
    assert!(
        report.element_type.contains("quadratic"),
        "the acceptance solve must use the ten-node quadratic tet; got element_type = {:?}",
        report.element_type
    );

    // Evidence table (printed by `cargo test -- --nocapture` and copied into the WP-I9 raw log).
    println!(
        "cantilever: L={} mm b={} mm h={} mm E={} MPa nu={} P={} N; Euler-Bernoulli I={:.6} mm^4, delta={:.12e} mm",
        spec.length_mm,
        spec.width_mm,
        spec.height_mm,
        spec.young_modulus_mpa,
        spec.poisson_ratio,
        spec.tip_load_n,
        report.moment_of_inertia_mm4,
        report.analytic_tip_deflection_mm
    );
    println!("level,refine,layers,corner_nodes,quad_nodes,tets,dofs,scalar_nnz,tip_mm,rel_error,iters,iters_res,vm_max_mpa,eq_rel");
    for level in &report.levels {
        println!(
            "{},{},{},{},{},{},{},{},{:.12e},{:.6e},{},{:.3e},{:.6},{:.3e}",
            level.level,
            level.meshing.refinement_levels,
            level.meshing.layers,
            level.corner_node_count,
            level.node_count,
            level.tet_count,
            level.dof_count,
            level.matrix_scalar_nonzeros,
            level.tip_deflection_mm,
            level.relative_error,
            level.iterations,
            level.relative_residual,
            level.max_von_mises_mpa,
            level.equilibrium_relative_error
        );
    }

    assert_eq!(report.levels.len(), levels.len());
    assert!(
        levels.len() >= 3,
        "the criterion calls for at least three refinement levels"
    );
    // (i) Tip deflection converges monotonically under refinement.
    assert!(
        report.monotone_tip_deflection,
        "tip deflection is not monotonically increasing under refinement: {:?}",
        report.levels.iter().map(|l| l.tip_deflection_mm).collect::<Vec<_>>()
    );
    // The deflection error against the closed form also shrinks level by level.
    for pair in report.levels.windows(2) {
        assert!(
            pair[1].relative_error < pair[0].relative_error,
            "relative error did not decrease from level {} ({:.6e}) to level {} ({:.6e})",
            pair[0].level,
            pair[0].relative_error,
            pair[1].level,
            pair[1].relative_error
        );
        assert!(
            pair[1].dof_count > pair[0].dof_count,
            "level {} is not finer than level {}",
            pair[1].level,
            pair[0].level
        );
    }
    // (ii) The finest mesh is within 5 % of the Euler-Bernoulli closed form (measured: <0.05 %);
    // the tighter 1 % bound is the measured credibility bar, not the criterion itself.
    for level in &report.levels {
        let independent_error = (level.tip_deflection_mm - independent_delta).abs() / independent_delta;
        assert!(
            (independent_error - level.relative_error).abs() < 1.0e-12,
            "level {} reports relative error {:.6e} but the independent oracle gives {:.6e}",
            level.level,
            level.relative_error,
            independent_error
        );
    }
    assert!(
        report.finest_relative_error < 0.05,
        "finest tip deflection error {:.6e} exceeds the 5 % criterion",
        report.finest_relative_error
    );
    assert!(
        report.finest_relative_error < 0.01,
        "finest tip deflection error {:.6e} exceeds the measured 1 % credibility bar",
        report.finest_relative_error
    );
    // Mesh independence evidence: the two finest levels agree to better than 1 %.
    let finest = report.levels.last().unwrap();
    let previous = &report.levels[report.levels.len() - 2];
    let relative_change = (finest.tip_deflection_mm - previous.tip_deflection_mm).abs() / previous.tip_deflection_mm;
    assert!(
        relative_change < 0.01,
        "the two finest levels differ by {relative_change:.3e} (mesh not converging)"
    );
    println!("finest-vs-previous relative change: {relative_change:.6e}");

    // Volume conservation, inverted-element and boundary-node invariants for every level.
    for level in &report.levels {
        assert_mesh_quality(
            &level.mesh,
            kernel_volume_mm3,
            &format!("cantilever level {}", level.level),
        );
        assert!((level.mesh.surface_volume_mm3 - kernel_volume_mm3).abs() / kernel_volume_mm3 < 1.0e-9);
        // The load is applied exactly and the reaction balances it.
        assert!((level.applied_load_n[1] - spec.tip_load_n).abs() / spec.tip_load_n < 1.0e-9);
        assert!(
            (level.reaction_n[1] + spec.tip_load_n).abs() / spec.tip_load_n < 1.0e-6,
            "level {} reaction {} does not balance the {} N load",
            level.level,
            level.reaction_n[1],
            spec.tip_load_n
        );
        assert!(
            level.equilibrium_relative_error < 1.0e-6,
            "level {} equilibrium error {:.3e}",
            level.level,
            level.equilibrium_relative_error
        );
        assert!(
            level.max_free_equilibrium_residual_n < 1.0e-4,
            "level {} free residual {:.3e}",
            level.level,
            level.max_free_equilibrium_residual_n
        );
        assert!(level.max_von_mises_mpa.is_finite() && level.max_von_mises_mpa > 0.0);
        assert!(level.strain_energy_nmm > 0.0 && level.strain_energy_nmm.is_finite());
    }
    assert_eq!(report.total_negative_tets, 0);
    assert_eq!(report.total_zero_tets, 0);
    assert!(report.all_meshes_conforming);
    assert!(report.max_boundary_node_surface_distance_mm < 1.0e-6);
    assert_eq!(report.interior_nodes_outside_solid, 0);
    assert!(
        report.max_volume_relative_error < 1.0e-9,
        "max volume error {:.3e}",
        report.max_volume_relative_error
    );

    // Report the stress ratio honestly: constant/centroid stress of a coarse clamped-end beam is
    // below the Euler-Bernoulli root stress; the value is evidence, not an accuracy claim.
    let stress_ratio = finest.max_von_mises_mpa / report.analytic_root_bending_stress_mpa;
    println!("max von Mises / Euler-Bernoulli root stress at finest level: {stress_ratio:.4}");
    assert!(
        (0.5..2.0).contains(&stress_ratio),
        "implausible stress ratio {stress_ratio}"
    );
}

/// Mesh-generation criterion: volume conservation, no inverted elements, boundary nodes on the
/// solid, interior nodes inside it, and a conforming tetrahedralization — on a box **and** on a
/// genuinely non-box extruded B-Rep (an L-shaped profile extrusion).
#[test]
fn tet_mesh_volume_matches_solid_and_has_no_inverted_elements() {
    // (a) Box from the kernel B-Rep.
    let (box_surface, box_volume, box_area) = kernel_box_surface(40.0, 20.0, 15.0);
    let (box_mesh, box_report) = mesh_prismatic(&box_surface, &MeshOptions::new(1, 24)).expect("box tet mesh");
    assert!((box_mesh.total_volume_mm3() - box_volume).abs() / box_volume < 1.0e-6);
    assert_eq!(
        box_report.axis,
        Axis::X,
        "the longest axis of the 40 x 20 x 15 box must be the extrusion axis"
    );
    assert_mesh_quality(&box_report, box_volume, "box 40x20x15");
    assert_eq!(box_report.tets_per_prism, 8);
    println!(
        "box 40x20x15: kernel_volume={box_volume:.9} tet_volume={:.9} rel={:.3e} min_quality={:.4} min_dihedral={:.2}deg boundary_area={:.6} boundary_node_surface_distance={:.3e}",
        box_report.tet_mesh_volume_mm3,
        box_report.volume_relative_error,
        box_report.quality.min_normalized_quality,
        box_report.quality.min_dihedral_angle_deg,
        box_report.quality.boundary_area_mm2,
        box_report.max_boundary_node_surface_distance_mm
    );
    // The boundary-area census of the tet mesh must equal the input surface area.
    assert!(
        (box_report.quality.boundary_area_mm2 - box_area).abs() / box_area < 1.0e-9,
        "boundary area {:.6} vs kernel surface {:.6}",
        box_report.quality.boundary_area_mm2,
        box_area
    );
    assert!((box_report.refined_area_relative_error) < 1.0e-9);

    // (b) L-shaped profile extrusion: a non-box prismatic B-Rep.
    let kernel = HybridGeometryKernel::new();
    let profile = [
        [0.0, 0.0],
        [40.0, 0.0],
        [40.0, 10.0],
        [10.0, 10.0],
        [10.0, 30.0],
        [0.0, 30.0],
    ];
    let handle = kernel
        .extrude_polygon(&profile, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 20.0, 0.0, "wp_i9_l_profile")
        .expect("extrude L profile");
    let contract = kernel.solid_mesh(handle).expect("L-profile solid_mesh");
    let metrics = kernel.solid_metrics(handle).expect("L-profile metrics");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld L profile");
    let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(2, 24)).expect("L-profile tet mesh");
    assert_eq!(report.axis, Axis::Z);
    assert_mesh_quality(&report, metrics.volume_mm3, "L-profile extrusion");
    // The L profile is a 600 mm^2 polygon extruded 20 mm: both the kernel and the tet mesh must
    // agree with that closed form.
    let closed_form = 600.0 * 20.0;
    assert!(
        (metrics.volume_mm3 - closed_form).abs() / closed_form < 1.0e-9,
        "{:.6}",
        metrics.volume_mm3
    );
    assert!((mesh.total_volume_mm3() - closed_form).abs() / closed_form < 1.0e-6);
    println!(
        "L-profile (600 mm^2 x 20 mm): kernel_volume={:.9} tet_volume={:.9} rel={:.3e} cross_section_triangles={} min_quality={:.4} min_dihedral={:.2}deg boundary_node_surface_distance={:.3e}",
        metrics.volume_mm3,
        mesh.total_volume_mm3(),
        report.volume_relative_error,
        report.cross_section_triangle_count,
        report.quality.min_normalized_quality,
        report.quality.min_dihedral_angle_deg,
        report.max_boundary_node_surface_distance_mm
    );
}

/// Honest boundary: a curved B-Rep (a faceted sphere) is **refused** with an explicit reason, not
/// silently boxed or approximated.
#[test]
fn curved_b_rep_is_refused_explicitly() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .sphere_solid(15.0, [0.0, 0.0, 0.0], "wp_i9_sphere")
        .expect("sphere_solid");
    let contract = kernel.solid_mesh(handle).expect("sphere solid_mesh");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld sphere");
    surface
        .validate_closed_and_oriented()
        .expect("the sphere tessellation is a closed surface");
    let err = mesh_prismatic(&surface, &MeshOptions::new(0, 2)).unwrap_err();
    assert!(
        matches!(err, FeaError::UnsupportedGeometry(_)),
        "expected UnsupportedGeometry, got {err:?}"
    );
    let text = err.to_string();
    assert!(text.contains("not a prismatic solid"), "{text}");
    assert!(text.contains("per-axis diagnosis"), "{text}");
    println!("sphere refusal: {text}");
}

/// Honest limitation of the constant-strain element: on the same mesh the 4-node linear tet is
/// measurably stiffer than the 10-node quadratic tet, which is why the acceptance solve uses the
/// quadratic element. This test records the gap instead of hiding it.
#[test]
fn constant_strain_tets_are_stiffer_than_quadratic_tets() {
    let (surface, _volume, _area) = kernel_box_surface(100.0, 10.0, 10.0);
    let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(1, 16)).expect("tet mesh");
    let quadratic = QuadraticTetMesh::from_linear(&mesh).expect("quadratic enrichment");
    let material = LinearElasticMaterial::structural_steel();
    let boundary_conditions = BoundaryConditions::new()
        .with_fixed_plane(Plane::new(Axis::X, report.axial_min_mm, 1.0e-6).unwrap())
        .with_surface_traction(
            Plane::new(Axis::X, report.axial_max_mm, 1.0e-6).unwrap(),
            [0.0, 1.0, 0.0],
        );
    let linear = solve_linear_static(&mesh, &material, &boundary_conditions).expect("linear solve");
    let quad = solve_linear_static_quadratic(&quadratic, &material, &boundary_conditions).expect("quadratic solve");
    let mean_tip = |nodes: &[[f64; 3]], solution: &aether_fea::FeaSolution| {
        let mut sum = 0.0;
        let mut count = 0usize;
        for (i, p) in nodes.iter().enumerate() {
            if (p[0] - report.axial_max_mm).abs() < 1.0e-6 {
                sum += solution.displacements[i][1];
                count += 1;
            }
        }
        sum / count as f64
    };
    let linear_tip = mean_tip(mesh.nodes(), &linear);
    let quad_tip = mean_tip(quadratic.nodes(), &quad);
    let analytic = 0.19047619047619047;
    println!(
        "same mesh: linear-tet tip {linear_tip:.9e} (error {:.3e}), quadratic-tet tip {quad_tip:.9e} (error {:.3e})",
        (linear_tip - analytic).abs() / analytic,
        (quad_tip - analytic).abs() / analytic
    );
    assert!(
        linear_tip < quad_tip * 0.95,
        "the constant-strain element is expected to be stiff in bending: linear {linear_tip:.6e} vs quadratic {quad_tip:.6e}"
    );
    assert!(
        (quad_tip - analytic).abs() / analytic < 0.01,
        "quadratic tip {quad_tip:.6e} vs {analytic:.6e}"
    );
}

/// Explicit refusals: no Dirichlet constraints (free-free rigid-body modes) and a traction plane
/// that matches no boundary face are errors, never silent zero results.
#[test]
fn unconstrained_and_empty_load_problems_are_refused() {
    let (surface, _volume, _area) = kernel_box_surface(20.0, 10.0, 10.0);
    let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(0, 2)).expect("tet mesh");
    let material = LinearElasticMaterial::structural_steel();
    let err = solve_linear_static(&mesh, &material, &BoundaryConditions::new()).unwrap_err();
    assert!(matches!(err, FeaError::SingularSystem(_)), "{err:?}");
    let interior_plane = Plane::new(Axis::X, report.axial_min_mm + 5.0, 1.0e-6).unwrap();
    let bc = BoundaryConditions::new()
        .with_fixed_plane(Plane::new(Axis::X, report.axial_min_mm, 1.0e-6).unwrap())
        .with_surface_traction(interior_plane, [1.0, 0.0, 0.0]);
    let err = solve_linear_static(&mesh, &material, &bc).unwrap_err();
    assert!(matches!(err, FeaError::InvalidInput(_)), "{err:?}");
    assert!(err.to_string().contains("matched no boundary face"), "{err}");
}
