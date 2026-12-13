//! WP-24.1 — steady/transient heat conduction and one-way thermoelastic coupling, each compared to
//! an **independent closed form** (never to a previous implementation).
//!
//! * steady, prescribed temperatures: `T(x) = T_hot − (T_hot − T_cold)·x/L`;
//! * steady, spatially varying source `q''' = q0·cos(πx/L)`: `T(x) = A·[cos(πx/L) − 1 + 2x/L]` with
//!   `A = q0·L²/(k·π²)` — not a polynomial, so it measures the spatial convergence order;
//! * transient slab quenched from `T_i` to `T_b` on both faces: the Fourier series
//!   `T(x,t) = T_b + (T_i − T_b)·Σ_{n odd} 4/(nπ)·sin(nπx/L)·exp(−n²π²αt/L²)`;
//! * free thermal expansion: `u = α·ΔT·(x,y,z)`, zero stress;
//! * axially restrained expansion: `σ_xx = −E·α·ΔT`, `σ_yy = σ_zz = 0`,
//!   `u_y = (1+ν)·α·ΔT·y`.
//!
//! Run with `--nocapture` for the evidence tables quoted in
//! `docs/evidence/waves/WP-24.1/REPORT.md`.

use aether_contracts::{FaceMetadataContract, GeometryKernelTrait, SurfaceTypeTag};
use aether_fea::fem::{
    solve_linear_static_faces, solve_steady_conduction, solve_thermoelastic_static, solve_transient_conduction,
    FaceBoundaryConditions, FaceTopology, InitialTemperature, PersistentFace, ThermalBoundaryConditions,
    ThermalMaterial, ThermoelasticMaterial, TransientSettings, VolumetricHeatSource,
};
use aether_fea::{mesh_prismatic, FeaError, LinearElasticMaterial, MeshOptions, TetMesh, TriMesh};
use aether_kernel::tessellator::HybridGeometryKernel;
use std::f64::consts::PI;

const LENGTH_MM: f64 = 100.0;
/// Steel conduction parameters in mm/s/W units: `k = 50 W/(m·K) = 0.05 W/(mm·K)`,
/// `ρ = 7.85e-6 kg/mm³`, `c = 460 J/(kg·K)`.
const CONDUCTIVITY: f64 = 0.05;
const DENSITY: f64 = 7.85e-6;
const SPECIFIC_HEAT: f64 = 460.0;
const ALPHA_PER_K: f64 = 1.2e-5;

fn thermal_material() -> ThermalMaterial {
    ThermalMaterial::new(CONDUCTIVITY, DENSITY, SPECIFIC_HEAT).expect("steel conduction")
}

fn diffusivity() -> f64 {
    CONDUCTIVITY / (DENSITY * SPECIFIC_HEAT)
}

struct Body {
    mesh: TetMesh,
    faces: Vec<FaceMetadataContract>,
    topology: FaceTopology,
}

fn bar(length: f64, refinement_levels: u32, layers: u32) -> Body {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .create_box(length, 10.0, 10.0, "wp24_1_thermal")
        .expect("create_box");
    let faces = kernel.face_metadata(handle).expect("face_metadata");
    let contract = kernel.solid_mesh(handle).expect("solid_mesh");
    let surface = TriMesh::from_tessellated_contract_default(&contract).expect("weld tessellation");
    let (mesh, _report) = mesh_prismatic(&surface, &MeshOptions::new(refinement_levels, layers)).expect("tet mesh");
    let topology = FaceTopology::from_faces(faces.clone()).expect("topology");
    Body { mesh, faces, topology }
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
                .unwrap_or_else(|| panic!("face {} has no persistent id", face.face_id));
            return PersistentFace::new(id).expect("non-zero name");
        }
    }
    panic!("no planar face with normal {normal:?}");
}

fn end_faces(body: &Body) -> (PersistentFace, PersistentFace) {
    (
        face_by_normal(&body.faces, [-1.0, 0.0, 0.0]),
        face_by_normal(&body.faces, [1.0, 0.0, 0.0]),
    )
}

fn max_abs(values: &[f64]) -> f64 {
    values.iter().fold(0.0f64, |worst, value| worst.max(value.abs()))
}

/// Truncated Fourier series for a slab `0 <= x <= L`, initial `T_i`, both faces held at `T_b`.
fn slab_series(x: f64, time_s: f64, initial_k: f64, bath_k: f64) -> f64 {
    let alpha_t = diffusivity();
    let mut sum = 0.0f64;
    for n in (1..=99).step_by(2) {
        let n_f = n as f64;
        let decay = (-(n_f * n_f) * PI * PI * alpha_t * time_s / (LENGTH_MM * LENGTH_MM)).exp();
        sum += 4.0 / (n_f * PI) * (n_f * PI * x / LENGTH_MM).sin() * decay;
    }
    bath_k + (initial_k - bath_k) * sum
}

const SOURCE_AMPLITUDE: f64 = 0.02; // W/mm^3

fn cosine_source(p: [f64; 3]) -> f64 {
    SOURCE_AMPLITUDE * (PI * p[0] / LENGTH_MM).cos()
}

fn cosine_source_reference(x: f64) -> f64 {
    let a = SOURCE_AMPLITUDE * LENGTH_MM * LENGTH_MM / (CONDUCTIVITY * PI * PI);
    a * ((PI * x / LENGTH_MM).cos() - 1.0 + 2.0 * x / LENGTH_MM)
}

/// Steady conduction with two prescribed temperatures reproduces the linear profile exactly (the
/// exact solution is linear, and linear tetrahedra interpolate linear fields identically).
#[test]
fn steady_conduction_matches_the_linear_closed_form_on_two_meshes() {
    let material = thermal_material();
    let (hot_k, cold_k) = (400.0, 300.0);
    for (levels, layers) in [(0u32, 4u32), (1, 8)] {
        let body = bar(LENGTH_MM, levels, layers);
        let (left, right) = end_faces(&body);
        let bc = ThermalBoundaryConditions::new()
            .with_fixed_face(left, hot_k)
            .with_fixed_face(right, cold_k);
        let solution = solve_steady_conduction(&body.mesh, &material, &body.topology, &bc).expect("steady solve");
        assert_eq!(solution.temperatures_k.len(), body.mesh.node_count());
        let mut worst = 0.0f64;
        for (node, p) in body.mesh.nodes().iter().enumerate() {
            let analytic = hot_k - (hot_k - cold_k) * p[0] / LENGTH_MM;
            worst = worst.max((solution.temperatures_k[node] - analytic).abs());
        }
        let scale = hot_k - cold_k;
        let rel = worst / scale;
        println!(
            "steady-linear: refine={levels} layers={layers} nodes={} worst |T-FE - T-analytic| = {worst:.3e} K \
             (rel {rel:.3e}, 1x1 scalar nonzeros {})",
            body.mesh.node_count(),
            solution.matrix_scalar_nonzeros
        );
        assert!(rel < 0.005, "steady linear rel error {rel:.3e}");
        assert!(
            rel < 1.0e-9,
            "the linear profile must be represented exactly, got {rel:.3e}"
        );
        // The 1x1 scalar layout stores one nonzero per node pair: the mechanical 3x3 assembly of
        // the *same* mesh must report exactly nine times as many scalar nonzeros.
        let mechanical_bc = FaceBoundaryConditions::new()
            .with_fixed_face(left, [true, true, true])
            .with_face_traction(right, [1.0, 0.0, 0.0]);
        let mechanical = solve_linear_static_faces(
            &body.mesh,
            &LinearElasticMaterial::structural_steel(),
            &body.topology,
            &mechanical_bc,
        )
        .expect("mechanical solve");
        assert_eq!(mechanical.matrix_scalar_nonzeros, 9 * solution.matrix_scalar_nonzeros);
    }
}

/// Non-polynomial source: the nodal error must fall with the mesh size. Three axial meshes give the
/// observed convergence ratio; the finest must be below the 0.5 % criterion.
#[test]
fn steady_conduction_with_a_cosine_source_converges_to_the_closed_form() {
    let material = thermal_material();
    let mut errors = Vec::new();
    for layers in [8u32, 16, 32] {
        let body = bar(LENGTH_MM, 0, layers);
        let (left, right) = end_faces(&body);
        let bc = ThermalBoundaryConditions::new()
            .with_fixed_face(left, 0.0)
            .with_fixed_face(right, 0.0)
            .with_volumetric_source(VolumetricHeatSource::SpatiallyVarying(cosine_source));
        let solution = solve_steady_conduction(&body.mesh, &material, &body.topology, &bc).expect("steady solve");
        let mut worst = 0.0f64;
        let mut scale = 0.0f64;
        for (node, p) in body.mesh.nodes().iter().enumerate() {
            let analytic = cosine_source_reference(p[0]);
            worst = worst.max((solution.temperatures_k[node] - analytic).abs());
            scale = scale.max(analytic.abs());
        }
        let rel = worst / scale;
        println!(
            "steady-cosine: layers={layers} nodes={} worst |dT| = {worst:.6e} K, scale {scale:.6} K, rel {rel:.6e}",
            body.mesh.node_count()
        );
        errors.push(rel);
    }
    let criterion = 0.005;
    assert!(
        errors[2] < criterion,
        "finest steady-cosine rel error {:.3e} exceeds {criterion}",
        errors[2]
    );
    let ratio_01 = errors[0] / errors[1];
    let ratio_12 = errors[1] / errors[2];
    println!("steady-cosine convergence: rel errors {errors:?}, ratios {ratio_01:.2} and {ratio_12:.2}");
    assert!(errors[0] > errors[1] && errors[1] > errors[2], "{errors:?}");
    assert!(
        ratio_01 > 2.5 && ratio_12 > 2.5,
        "expected ~4x per refinement, got {ratio_01:.2}/{ratio_12:.2}"
    );
}

/// Transient quench against the Fourier series, plus the two convergence knobs the implicit scheme
/// has: the time step (first order: halving it halves the error) and the axial mesh (second order).
#[test]
fn transient_slab_matches_the_series_solution_and_converges() {
    let material = thermal_material();
    let initial_k = 400.0;
    let bath_k = 300.0;
    let final_time_s = 50.0;

    let mut table: Vec<(u32, f64, f64)> = Vec::new();
    for (layers, time_step) in [(16u32, 0.25f64), (32, 1.0), (32, 0.5), (32, 0.25)] {
        let body = bar(LENGTH_MM, 0, layers);
        let (left, right) = end_faces(&body);
        let bc = ThermalBoundaryConditions::new()
            .with_fixed_face(left, bath_k)
            .with_fixed_face(right, bath_k);
        let steps = (final_time_s / time_step).round() as usize;
        let settings = TransientSettings::new(time_step, steps, 1).expect("settings");
        let solution = solve_transient_conduction(
            &body.mesh,
            &material,
            &body.topology,
            &bc,
            &InitialTemperature::Uniform(initial_k),
            &settings,
        )
        .expect("transient solve");
        assert_eq!(solution.times_s.len(), steps + 1);
        let last = solution.samples_k.last().expect("final sample");
        assert!((solution.times_s.last().copied().unwrap() - final_time_s).abs() < 1.0e-12);
        let mut worst = 0.0f64;
        for (node, p) in body.mesh.nodes().iter().enumerate() {
            let analytic = slab_series(p[0], final_time_s, initial_k, bath_k);
            worst = worst.max((last[node] - analytic).abs());
        }
        let rel = worst / (initial_k - bath_k);
        println!(
            "transient: layers={layers} dt={time_step} steps={steps} nodes={} iterations={} worst |dT| = {worst:.6e} K (rel {rel:.6e})",
            body.mesh.node_count(),
            solution.total_iterations
        );
        table.push((layers, time_step, rel));
    }
    let criterion = 0.005;
    let fine = table[3].2;
    assert!(
        fine < criterion,
        "finest transient rel error {fine:.3e} exceeds {criterion}"
    );
    // Spatial trend at fixed dt: 16 -> 32 layers.
    assert!(table[0].2 > table[3].2, "{table:?}");
    assert!(
        table[0].2 / table[3].2 > 2.0,
        "expected a clear spatial trend, got {table:?}"
    );
    // Temporal trend at fixed mesh: dt 1 -> 0.5 -> 0.25.
    assert!(
        table[1].2 > table[2].2 && table[2].2 > table[3].2,
        "backward Euler must converge as dt -> 0: {table:?}"
    );
    let ratio = table[1].2 / table[2].2;
    println!(
        "transient convergence: spatial 16->32 layers ratio {:.2}, time-doubling ratio {ratio:.2} (first order: ~2)",
        table[0].2 / table[3].2
    );
}

/// A large time step must stay bounded and positive: backward Euler is unconditionally stable
/// (`A = C/Δt + K` is SPD for every `Δt > 0`), so no CFL limit exists.
#[test]
fn large_time_steps_remain_stable_and_monotone() {
    let material = thermal_material();
    let body = bar(LENGTH_MM, 0, 8);
    let (left, right) = end_faces(&body);
    let bc = ThermalBoundaryConditions::new()
        .with_fixed_face(left, 300.0)
        .with_fixed_face(right, 300.0);
    let settings = TransientSettings::new(20.0, 10, 1).expect("settings");
    let solution = solve_transient_conduction(
        &body.mesh,
        &material,
        &body.topology,
        &bc,
        &InitialTemperature::Uniform(400.0),
        &settings,
    )
    .expect("large-step transient solve");
    let mut lowest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    let mut previous_max = f64::INFINITY;
    for sample in &solution.samples_k {
        let mut sample_max = f64::NEG_INFINITY;
        for value in sample {
            assert!(value.is_finite(), "non-finite temperature {value}");
            lowest = lowest.min(*value);
            highest = highest.max(*value);
            sample_max = sample_max.max(*value);
        }
        assert!(
            sample_max <= previous_max + 1.0e-12,
            "cooling is not monotone: {sample_max} > {previous_max}"
        );
        previous_max = sample_max;
    }
    println!("large-dt stability: temperature range [{lowest:.6}, {highest:.6}] K over 200 s");
    assert!(lowest >= 300.0 - 1.0e-9, "undershoot {lowest}");
    assert!(highest <= 400.0 + 1.0e-9, "overshoot {highest}");
}

fn lateral_faces(body: &Body) -> (PersistentFace, PersistentFace, PersistentFace) {
    (
        face_by_normal(&body.faces, [-1.0, 0.0, 0.0]),
        face_by_normal(&body.faces, [0.0, -1.0, 0.0]),
        face_by_normal(&body.faces, [0.0, 0.0, -1.0]),
    )
}

/// Free thermal expansion of a body restrained only *normal* to the three `x=0`, `y=0`, `z=0`
/// faces: the exact solution `u = α·ΔT·(x, y, z)` satisfies every constraint, so the discrete
/// solution must reproduce it (and carry no stress).
#[test]
fn thermoelastic_free_expansion_matches_the_closed_form() {
    let material = ThermoelasticMaterial::new(LinearElasticMaterial::structural_steel(), ALPHA_PER_K)
        .expect("thermoelastic material");
    let body = bar(LENGTH_MM, 0, 8);
    let (fixed_x, fixed_y, fixed_z) = lateral_faces(&body);
    let bc = FaceBoundaryConditions::new()
        .with_fixed_face(fixed_x, [true, false, false])
        .with_fixed_face(fixed_y, [false, true, false])
        .with_fixed_face(fixed_z, [false, false, true]);
    let delta_t = 100.0;
    let field = vec![delta_t; body.mesh.node_count()];
    let solution =
        solve_thermoelastic_static(&body.mesh, &material, &body.topology, &bc, &field).expect("thermoelastic solve");

    let strain = ALPHA_PER_K * delta_t;
    let mut worst = 0.0f64;
    let mut worst_stress = 0.0f64;
    for (node, p) in body.mesh.nodes().iter().enumerate() {
        for (&coordinate, measured) in p.iter().zip(solution.displacements[node].iter()) {
            let exact = strain * coordinate;
            worst = worst.max((measured - exact).abs() / (strain * LENGTH_MM));
        }
    }
    for stress in &solution.element_stress {
        worst_stress = worst_stress.max(max_abs(stress));
    }
    let stress_scale = material.elastic.young_modulus_mpa * strain;
    println!(
        "free expansion: worst displacement rel error {worst:.3e}; max |stress| {worst_stress:.3e} MPa \
         (E*alpha*dT = {stress_scale:.3} MPa); tip u_x = {:.9} mm vs {:.9} mm",
        solution.displacements.iter().map(|d| d[0]).fold(0.0f64, f64::max),
        strain * LENGTH_MM
    );
    assert!(worst < 1.0e-6, "free-expansion rel error {worst:.3e}");
    assert!(
        worst_stress / stress_scale < 1.0e-6,
        "a free expansion must be stress free, got {worst_stress:.3e} MPa"
    );
    assert!(
        solution
            .reaction_n
            .iter()
            .all(|value| value.abs() < 1.0e-6 * stress_scale),
        "unexpected reaction {:?}",
        solution.reaction_n
    );
}

/// Axially restrained expansion: `σ_xx = −E·α·ΔT`, zero lateral stress and
/// `u_y = (1+ν)·α·ΔT·y` — a constant-strain field, so it is reproduced to machine precision.
#[test]
fn thermoelastic_axial_restraint_matches_minus_e_alpha_delta_t() {
    let elastic = LinearElasticMaterial::structural_steel();
    let material = ThermoelasticMaterial::new(elastic, ALPHA_PER_K).expect("thermoelastic material");
    let body = bar(LENGTH_MM, 0, 8);
    let (fixed_left, fixed_right) = end_faces(&body);
    let fixed_y = face_by_normal(&body.faces, [0.0, -1.0, 0.0]);
    let fixed_z = face_by_normal(&body.faces, [0.0, 0.0, -1.0]);
    let bc = FaceBoundaryConditions::new()
        .with_fixed_face(fixed_left, [true, false, false])
        .with_fixed_face(fixed_right, [true, false, false])
        // The axial restraint leaves the rigid rotation about x and the y/z translations free;
        // these two normal-only constraints remove them and are satisfied exactly by the closed
        // form ((1+nu)*alpha*dT*y and (1+nu)*alpha*dT*z vanish on y=0 and z=0).
        .with_fixed_face(fixed_y, [false, true, false])
        .with_fixed_face(fixed_z, [false, false, true]);
    let delta_t = 100.0;
    let field = vec![delta_t; body.mesh.node_count()];
    let solution =
        solve_thermoelastic_static(&body.mesh, &material, &body.topology, &bc, &field).expect("thermoelastic solve");

    let expected_sigma = -elastic.young_modulus_mpa * ALPHA_PER_K * delta_t;
    let mut worst_sigma = 0.0f64;
    let mut worst_other = 0.0f64;
    for stress in &solution.element_stress {
        worst_sigma = worst_sigma.max((stress[0] - expected_sigma).abs() / expected_sigma.abs());
        for value in &stress[1..] {
            worst_other = worst_other.max(value.abs() / expected_sigma.abs());
        }
    }
    let expected_uy = (1.0 + elastic.poisson_ratio) * ALPHA_PER_K * delta_t;
    let mut worst_uy = 0.0f64;
    let mut measured_uy_at_top = f64::NAN;
    for (node, p) in body.mesh.nodes().iter().enumerate() {
        let exact = expected_uy * p[1];
        worst_uy = worst_uy.max((solution.displacements[node][1] - exact).abs() / (expected_uy * 10.0));
        if (p[1] - 10.0).abs() < 1.0e-9 {
            measured_uy_at_top = solution.displacements[node][1];
        }
    }
    println!(
        "axial restraint: sigma_xx = {:.9} MPa vs {expected_sigma:.9} MPa (rel {worst_sigma:.3e}); \
         max |lateral stress| rel {worst_other:.3e}; u_y at y=10 mm = {measured_uy_at_top:.9} mm vs {:.9} mm (rel {worst_uy:.3e})",
        solution.element_stress[0][0],
        expected_uy * 10.0,
    );
    assert!(worst_sigma < 1.0e-6, "sigma_xx rel error {worst_sigma:.3e}");
    assert!(worst_other < 1.0e-6, "lateral stress rel error {worst_other:.3e}");
    assert!(worst_uy < 1.0e-6, "u_y rel error {worst_uy:.3e}");
}

/// Every refusal is explicit and names the offending quantity.
#[test]
fn thermal_mistakes_are_explicit_errors() {
    let body = bar(20.0, 0, 2);
    let material = thermal_material();
    let (left, right) = end_faces(&body);

    // No prescribed temperature: a pure-Neumann problem has no unique steady solution (the
    // constant field is in the operator's nullspace), so it is refused instead of invented.
    let error = solve_steady_conduction(&body.mesh, &material, &body.topology, &ThermalBoundaryConditions::new())
        .expect_err("a pure-Neumann problem has no unique steady solution");
    assert!(matches!(error, FeaError::SingularSystem(_)), "{error:?}");
    // A single prescribed face *does* pin the constant mode: the steady field is uniform there.
    let pinned = solve_steady_conduction(
        &body.mesh,
        &material,
        &body.topology,
        &ThermalBoundaryConditions::new().with_fixed_face(left, 300.0),
    )
    .expect("one prescribed face pins the constant mode");
    assert!(
        pinned.temperatures_k.iter().all(|value| (value - 300.0).abs() < 1.0e-9),
        "{:?}",
        pinned.temperatures_k
    );
    let _ = right;

    assert!(ThermalMaterial::new(0.0, DENSITY, SPECIFIC_HEAT).is_err());
    assert!(ThermalMaterial::new(CONDUCTIVITY, 0.0, SPECIFIC_HEAT).is_err());
    assert!(TransientSettings::new(0.0, 10, 1).is_err());
    assert!(TransientSettings::new(1.0, 0, 1).is_err());
    assert!(TransientSettings::new(1.0, 10, 0).is_err());
    assert!(PersistentFace::new(0).is_err());
    assert!(ThermoelasticMaterial::new(LinearElasticMaterial::structural_steel(), f64::NAN).is_err());

    // A face name that is not in this build is refused by name.
    let missing = PersistentFace::new(0x1234_5678_9abc_def1).expect("non-zero");
    let bc = ThermalBoundaryConditions::new()
        .with_fixed_face(missing, 300.0)
        .with_fixed_face(right, 300.0);
    let error =
        solve_steady_conduction(&body.mesh, &material, &body.topology, &bc).expect_err("unknown face must be refused");
    assert!(error.to_string().contains("0x123456789abcdef1"), "{error}");

    let delta = vec![0.0; body.mesh.node_count() + 1];
    let error = solve_thermoelastic_static(
        &body.mesh,
        &ThermoelasticMaterial::new(LinearElasticMaterial::structural_steel(), ALPHA_PER_K).expect("material"),
        &body.topology,
        &FaceBoundaryConditions::new().with_fixed_face(left, [true, true, true]),
        &delta,
    )
    .expect_err("a misfit temperature field must be refused");
    assert!(matches!(error, FeaError::InvalidInput(_)), "{error:?}");
}
