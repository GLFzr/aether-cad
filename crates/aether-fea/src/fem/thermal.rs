//! Steady and transient heat conduction, and one-way thermoelastic coupling (thermal stress).
//!
//! # Discretisation
//!
//! The same four-node tetrahedra and the same block-CSR machinery as the displacement solver are
//! used with **one scalar degree of freedom per node** (`BlockDof::Scalar`, a `1×1` block CSR — see
//! [`crate::fem::assembly`]). With linear shape functions `N_a`:
//!
//! * conduction: `K_ab = Σ_e ∫ k ∇N_a·∇N_b dV = Σ_e k·V_e·(∇N_a·∇N_b)`;
//! * consistent capacity: `C_ab = Σ_e ∫ ρc N_a N_b dV = Σ_e ρc·V_e·(1+δ_ab)/20`
//!   (exact barycentric integral over a linear tet);
//! * source: `f_a = Σ_e V_e·q'''_e/4` (centroid rule, exact for a uniform source, second order for
//!   a smooth one) plus nodal heat rates and surface heat fluxes `q''·A/3`.
//!
//! Dirichlet temperatures are applied by **lifting**: with `g` the prescribed nodal field (zero on
//! free nodes), `T = g + u` and `u` solves `K_ff·u_f = f_f − (K·g)_f`. Fixed values may therefore be
//! non-zero (a quench from 400 K to 300 K) without modifying the assembled matrix, exactly as the
//! displacement solver handles homogeneous constraints.
//!
//! # Transient scheme and why it is stable
//!
//! Time integration is **implicit backward Euler**:
//!
//! ```text
//! (C/Δt + K)·T_{n+1} = f_{n+1} + C/Δt·T_n
//! ```
//!
//! For every Fourier mode `K φ = λ C φ` with `λ ≥ 0` (K is symmetric positive semi-definite, C is
//! symmetric positive definite), the amplification factor is `1/(1 + Δt·λ)`, whose magnitude is
//! `≤ 1` for **every** `Δt > 0`. The scheme is therefore unconditionally stable (L-stable): there is
//! no CFL limit, and a step 100× larger than the diffusion time still produces a bounded, monotone
//! decay instead of an oscillation. Accuracy is first order in time (`O(Δt)`) and second order in
//! space for linear elements; both orders are measured against the slab's Fourier series in
//! `crates/aether-fea/tests/wp24_1_thermal.rs` (time-step halving halves the error, mesh refinement
//! quarters it).
//!
//! # One-way coupling
//!
//! [`solve_thermoelastic_static`] computes the thermal-strain load `f_th = Σ_e V_e B_eᵀ D ε_th` with
//! `ε_th = α·ΔT·[1,1,1,0,0,0]`, solves the *mechanical* problem for that load, and reports
//! `σ = D(ε_total − ε_th)` — the stress the structure actually carries. It never feeds the
//! displacement field back into the temperature field: the coupling is one-way by construction, and
//! the doc says so instead of implying a full multiphysics solve.

use crate::error::{FeaError, FeaResult};
use crate::fem::assembly::BlockSparseMatrix;
use crate::fem::element::{
    elasticity_matrix, element_stress, gradients_and_volume, strain_displacement, von_mises_mpa,
};
use crate::fem::solve::{pcg, PcgSettings};
use crate::fem::{check_dirichlet, FaceBoundaryConditions, FaceTopology, LinearElasticMaterial, PersistentFace};
use crate::tet_mesh::TetMesh;

/// Isotropic thermal material (conduction only).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermalMaterial {
    /// Thermal conductivity in `W/(mm·K)` (`50 W/(m·K) = 0.05`).
    pub conductivity_w_per_mm_k: f64,
    /// Density in `kg/mm³` (steel: `7.85e-6`).
    pub density_kg_per_mm3: f64,
    /// Specific heat capacity in `J/(kg·K)` (steel: `460`).
    pub specific_heat_j_per_kg_k: f64,
}

impl ThermalMaterial {
    /// Validated constructor.
    pub fn new(
        conductivity_w_per_mm_k: f64,
        density_kg_per_mm3: f64,
        specific_heat_j_per_kg_k: f64,
    ) -> FeaResult<Self> {
        if !conductivity_w_per_mm_k.is_finite() || conductivity_w_per_mm_k <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "thermal conductivity must be finite and > 0 W/(mm·K), got {conductivity_w_per_mm_k}"
            )));
        }
        if !density_kg_per_mm3.is_finite() || density_kg_per_mm3 <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "density must be finite and > 0 kg/mm³, got {density_kg_per_mm3}"
            )));
        }
        if !specific_heat_j_per_kg_k.is_finite() || specific_heat_j_per_kg_k <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "specific heat must be finite and > 0 J/(kg·K), got {specific_heat_j_per_kg_k}"
            )));
        }
        Ok(Self {
            conductivity_w_per_mm_k,
            density_kg_per_mm3,
            specific_heat_j_per_kg_k,
        })
    }

    /// Structural steel: `k = 50 W/(m·K)`, `ρ = 7850 kg/m³`, `c = 460 J/(kg·K)`.
    pub fn steel() -> Self {
        Self {
            conductivity_w_per_mm_k: 0.05,
            density_kg_per_mm3: 7.85e-6,
            specific_heat_j_per_kg_k: 460.0,
        }
    }

    /// Volumetric heat capacity `ρ·c` in `J/(mm³·K)`.
    pub fn volumetric_heat_capacity(&self) -> f64 {
        self.density_kg_per_mm3 * self.specific_heat_j_per_kg_k
    }

    /// Thermal diffusivity `α = k/(ρc)` in `mm²/s`.
    pub fn diffusivity_mm2_per_s(&self) -> f64 {
        self.conductivity_w_per_mm_k / self.volumetric_heat_capacity()
    }
}

/// A prescribed temperature on one TNP face.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermalDirichlet {
    /// The face held at the temperature below.
    pub face: PersistentFace,
    /// Prescribed temperature in K.
    pub temperature_k: f64,
}

impl ThermalDirichlet {
    /// A validated prescribed temperature.
    pub fn new(face: PersistentFace, temperature_k: f64) -> FeaResult<Self> {
        if !temperature_k.is_finite() {
            return Err(FeaError::InvalidInput(format!(
                "the prescribed temperature on persistent face {face} is not finite: {temperature_k}"
            )));
        }
        Ok(Self { face, temperature_k })
    }
}

/// A volumetric heat source in `W/mm³`.
#[derive(Debug, Clone, Copy)]
pub enum VolumetricHeatSource {
    /// The same heat rate density everywhere.
    Uniform(f64),
    /// A spatially varying heat rate density, sampled at each element centroid.
    SpatiallyVarying(fn([f64; 3]) -> f64),
}

impl VolumetricHeatSource {
    /// Heat rate density at a point, in `W/mm³`.
    pub fn value_at(&self, point: [f64; 3]) -> f64 {
        match self {
            VolumetricHeatSource::Uniform(value) => *value,
            VolumetricHeatSource::SpatiallyVarying(function) => function(point),
        }
    }
}

/// A uniform heat flux through one TNP face, in `W/mm²` (positive = heat entering the solid).
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceHeatFlux {
    /// The face the flux crosses.
    pub face: PersistentFace,
    /// Heat rate per unit area in `W/mm²`.
    pub flux_w_per_mm2: f64,
}

impl SurfaceHeatFlux {
    /// A validated surface flux.
    pub fn new(face: PersistentFace, flux_w_per_mm2: f64) -> FeaResult<Self> {
        if !flux_w_per_mm2.is_finite() {
            return Err(FeaError::InvalidInput(format!(
                "the surface heat flux on persistent face {face} is not finite: {flux_w_per_mm2}"
            )));
        }
        Ok(Self { face, flux_w_per_mm2 })
    }
}

/// Thermal boundary conditions: prescribed temperatures and heat sources, all face-based.
#[derive(Debug, Clone, Default)]
pub struct ThermalBoundaryConditions {
    /// Prescribed temperatures on TNP faces.
    pub fixed: Vec<ThermalDirichlet>,
    /// Volumetric heat source (at most one is applied).
    pub source: Option<VolumetricHeatSource>,
    /// Nodal heat rates `(node, W)`.
    pub nodal_heat_watts: Vec<(u32, f64)>,
    /// Surface heat fluxes on TNP faces.
    pub surface_flux: Vec<SurfaceHeatFlux>,
}

impl ThermalBoundaryConditions {
    /// Empty boundary conditions (a steady solve with these has no unique solution).
    pub fn new() -> Self {
        Self::default()
    }

    /// Prescribes a temperature on a TNP face.
    pub fn with_fixed_face(mut self, face: PersistentFace, temperature_k: f64) -> Self {
        self.fixed.push(ThermalDirichlet { face, temperature_k });
        self
    }

    /// Sets the volumetric heat source.
    pub fn with_volumetric_source(mut self, source: VolumetricHeatSource) -> Self {
        self.source = Some(source);
        self
    }

    /// Adds a nodal heat rate in W.
    pub fn with_nodal_heat(mut self, node: u32, watts: f64) -> Self {
        self.nodal_heat_watts.push((node, watts));
        self
    }

    /// Adds a uniform heat flux through a TNP face, in `W/mm²`.
    pub fn with_surface_flux(mut self, face: PersistentFace, flux_w_per_mm2: f64) -> Self {
        self.surface_flux.push(SurfaceHeatFlux { face, flux_w_per_mm2 });
        self
    }
}

/// Result of one steady conduction solve.
#[derive(Debug, Clone)]
pub struct ThermalSolution {
    /// Nodal temperatures in K (one per mesh node).
    pub temperatures_k: Vec<f64>,
    /// Heat rate flowing into the prescribed-temperature nodes, in W (reaction).
    pub reactions_watts: Vec<f64>,
    /// Total heat injected by volumetric + nodal sources, in W.
    pub applied_source_watts: f64,
    /// Total heat injected through the loaded faces, in W.
    pub applied_surface_watts: f64,
    /// Total area of the faces that carried a surface flux, in mm².
    pub surface_flux_area_mm2: f64,
    /// Smallest nodal temperature, in K.
    pub min_temperature_k: f64,
    /// Largest nodal temperature, in K.
    pub max_temperature_k: f64,
    /// PCG iterations performed.
    pub iterations: usize,
    /// Final relative residual of the free system.
    pub relative_residual: f64,
    /// Number of prescribed-temperature degrees of freedom.
    pub fixed_dof_count: usize,
    /// Number of free temperature degrees of freedom.
    pub free_dof_count: usize,
    /// Number of scalar nonzeros of the 1×1 conduction matrix (for comparison with the 3×3 path).
    pub matrix_scalar_nonzeros: usize,
}

/// Initial condition of a transient solve.
#[derive(Debug, Clone, PartialEq)]
pub enum InitialTemperature {
    /// The same temperature at every node.
    Uniform(f64),
    /// One temperature per mesh node, in K.
    Nodal(Vec<f64>),
}

/// Time-stepping controls of the implicit transient solve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientSettings {
    /// Time step in s (backward Euler; any positive value is stable).
    pub time_step_s: f64,
    /// Number of steps.
    pub steps: usize,
    /// Record every `sample_every` steps (must divide `steps`).
    pub sample_every: usize,
}

impl TransientSettings {
    /// Validated settings.
    pub fn new(time_step_s: f64, steps: usize, sample_every: usize) -> FeaResult<Self> {
        if !time_step_s.is_finite() || time_step_s <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "the time step must be finite and > 0 s, got {time_step_s}"
            )));
        }
        if steps == 0 {
            return Err(FeaError::InvalidInput(
                "a transient solve needs at least one time step".into(),
            ));
        }
        if sample_every == 0 || !steps.is_multiple_of(sample_every) {
            return Err(FeaError::InvalidInput(format!(
                "sample_every ({sample_every}) must be > 0 and divide the step count ({steps})"
            )));
        }
        Ok(Self {
            time_step_s,
            steps,
            sample_every,
        })
    }

    /// End time of the solve, in s.
    pub fn end_time_s(&self) -> f64 {
        self.time_step_s * self.steps as f64
    }
}

/// Result of one transient conduction solve.
#[derive(Debug, Clone)]
pub struct TransientThermalSolution {
    /// Recorded times in s (the initial instant first).
    pub times_s: Vec<f64>,
    /// Recorded temperature fields in K, one per time in [`Self::times_s`].
    pub samples_k: Vec<Vec<f64>>,
    /// The time step actually used, in s.
    pub time_step_s: f64,
    /// Number of steps executed.
    pub steps: usize,
    /// Total PCG iterations over all steps.
    pub total_iterations: usize,
    /// Largest relative residual over all steps.
    pub max_relative_residual: f64,
    /// Number of scalar nonzeros of the `C/Δt + K` matrix.
    pub matrix_scalar_nonzeros: usize,
}

impl TransientThermalSolution {
    /// The temperature field recorded at `time_s`, if that instant was sampled.
    pub fn at_time(&self, time_s: f64) -> Option<&[f64]> {
        self.times_s
            .iter()
            .position(|time| (time - time_s).abs() <= 1.0e-12 * time_s.max(1.0))
            .map(|index| self.samples_k[index].as_slice())
    }
}

/// The assembled thermal problem: matrices plus the lifting field of the prescribed temperatures.
struct ThermalProblem {
    conduction: BlockSparseMatrix,
    fixed: Vec<bool>,
    prescribed: Vec<f64>,
    fixed_count: usize,
}

impl ThermalProblem {
    fn build(
        mesh: &TetMesh,
        material: &ThermalMaterial,
        topology: &FaceTopology,
        bc: &ThermalBoundaryConditions,
    ) -> FeaResult<Self> {
        let node_count = mesh.node_count();
        let conduction = BlockSparseMatrix::build_scalar_conduction(mesh, material.conductivity_w_per_mm_k)?;
        let mut fixed = vec![false; node_count];
        let mut prescribed = vec![0.0f64; node_count];
        for constraint in &bc.fixed {
            if !constraint.temperature_k.is_finite() {
                return Err(FeaError::InvalidInput(format!(
                    "the prescribed temperature on persistent face {} is not finite: {}",
                    constraint.face, constraint.temperature_k
                )));
            }
            let resolved = topology.resolve(mesh, constraint.face)?;
            for &node in resolved.nodes() {
                let node = node as usize;
                if fixed[node] && prescribed[node] != constraint.temperature_k {
                    return Err(FeaError::InvalidInput(format!(
                        "node {node} is prescribed two different temperatures ({} K and {} K); the boundary \
                         conditions contradict each other",
                        prescribed[node], constraint.temperature_k
                    )));
                }
                fixed[node] = true;
                prescribed[node] = constraint.temperature_k;
            }
        }
        let fixed_count = fixed.iter().filter(|fixed| **fixed).count();
        if fixed_count == 0 {
            return Err(FeaError::SingularSystem(
                "no prescribed temperature selected any node: a pure-Neumann conduction problem has no unique \
                 steady solution, so the temperature field is refused instead of being invented"
                    .into(),
            ));
        }
        Ok(Self {
            conduction,
            fixed,
            prescribed,
            fixed_count,
        })
    }

    /// Volumetric + nodal + surface heat injection, in W, and its distribution over the nodes.
    fn source_vector(
        &self,
        mesh: &TetMesh,
        topology: &FaceTopology,
        bc: &ThermalBoundaryConditions,
    ) -> FeaResult<(Vec<f64>, f64, f64, f64)> {
        let node_count = mesh.node_count();
        let mut rhs = vec![0.0f64; node_count];
        let mut source_watts = 0.0f64;
        let mut surface_watts = 0.0f64;
        let mut surface_area_mm2 = 0.0f64;
        if let Some(source) = &bc.source {
            for t in mesh.tets() {
                let nodes = mesh.nodes();
                let p = [
                    nodes[t[0] as usize],
                    nodes[t[1] as usize],
                    nodes[t[2] as usize],
                    nodes[t[3] as usize],
                ];
                let Some((_grads, volume)) = gradients_and_volume(p) else {
                    return Err(FeaError::DegenerateMesh(
                        "a degenerate element was met while integrating the volumetric heat source".into(),
                    ));
                };
                let centroid = [
                    0.25 * (p[0][0] + p[1][0] + p[2][0] + p[3][0]),
                    0.25 * (p[0][1] + p[1][1] + p[2][1] + p[3][1]),
                    0.25 * (p[0][2] + p[1][2] + p[2][2] + p[3][2]),
                ];
                let density = source.value_at(centroid);
                if !density.is_finite() {
                    return Err(FeaError::InvalidInput(format!(
                        "the volumetric heat source is not finite at {centroid:?}: {density}"
                    )));
                }
                source_watts += density * volume;
                for &node in t {
                    rhs[node as usize] += density * volume / 4.0;
                }
            }
        }
        for &(node, watts) in &bc.nodal_heat_watts {
            if node as usize >= node_count {
                return Err(FeaError::InvalidInput(format!(
                    "nodal heat references node {node} but the mesh has {node_count} nodes"
                )));
            }
            if !watts.is_finite() {
                return Err(FeaError::InvalidInput(format!(
                    "the nodal heat rate at node {node} is not finite: {watts}"
                )));
            }
            rhs[node as usize] += watts;
            source_watts += watts;
        }
        for flux in &bc.surface_flux {
            if !flux.flux_w_per_mm2.is_finite() {
                return Err(FeaError::InvalidInput(format!(
                    "the surface heat flux on persistent face {} is not finite: {}",
                    flux.face, flux.flux_w_per_mm2
                )));
            }
            let resolved = topology.resolve(mesh, flux.face)?;
            for triangle in resolved.triangles() {
                let p = [
                    mesh.nodes()[triangle[0] as usize],
                    mesh.nodes()[triangle[1] as usize],
                    mesh.nodes()[triangle[2] as usize],
                ];
                let area = 0.5
                    * crate::tri_mesh::length(crate::tri_mesh::cross(
                        crate::tri_mesh::sub(p[1], p[0]),
                        crate::tri_mesh::sub(p[2], p[0]),
                    ));
                surface_area_mm2 += area;
                surface_watts += flux.flux_w_per_mm2 * area;
                for &node in triangle {
                    rhs[node as usize] += flux.flux_w_per_mm2 * area / 3.0;
                }
            }
        }
        Ok((rhs, source_watts, surface_watts, surface_area_mm2))
    }

    /// Solves `K·T = rhs` with the prescribed temperatures lifted in, returning `T` and `u`.
    fn solve_with_lifting(&self, rhs: &[f64], settings: &PcgSettings) -> FeaResult<(Vec<f64>, Vec<f64>, usize, f64)> {
        let mut g = vec![0.0f64; self.prescribed.len()];
        for (node, fixed) in self.fixed.iter().enumerate() {
            if *fixed {
                g[node] = self.prescribed[node];
            }
        }
        let mut kg = vec![0.0f64; g.len()];
        self.conduction.matvec(&g, &mut kg);
        let shifted: Vec<f64> = rhs.iter().zip(&kg).map(|(rhs, kg)| rhs - kg).collect();
        let outcome = pcg(&self.conduction, &shifted, &self.fixed, settings)?;
        let temperatures: Vec<f64> = outcome
            .displacement
            .iter()
            .zip(&g)
            .map(|(free, prescribed)| free + prescribed)
            .collect();
        Ok((
            temperatures,
            outcome.displacement,
            outcome.iterations,
            outcome.relative_residual,
        ))
    }
}

/// Solves steady heat conduction with prescribed temperatures and heat sources bound to TNP faces.
///
/// The returned [`ThermalSolution::temperatures_k`] is the nodal temperature field; the
/// `reactions_watts` are the heat rates the prescribed-temperature nodes must supply (`K·T − f`),
/// so their sum equals the total injected heat up to the free-system residual.
pub fn solve_steady_conduction(
    mesh: &TetMesh,
    material: &ThermalMaterial,
    topology: &FaceTopology,
    bc: &ThermalBoundaryConditions,
) -> FeaResult<ThermalSolution> {
    let material = ThermalMaterial::new(
        material.conductivity_w_per_mm_k,
        material.density_kg_per_mm3,
        material.specific_heat_j_per_kg_k,
    )?;
    if mesh.node_count() == 0 || mesh.tet_count() == 0 {
        return Err(FeaError::InvalidInput("the tetrahedral mesh is empty".into()));
    }
    let problem = ThermalProblem::build(mesh, &material, topology, bc)?;
    let (rhs, applied_source_watts, applied_surface_watts, surface_flux_area_mm2) =
        problem.source_vector(mesh, topology, bc)?;
    let (temperatures, _free, iterations, relative_residual) =
        problem.solve_with_lifting(&rhs, &PcgSettings::default())?;
    let mut kt = vec![0.0f64; temperatures.len()];
    problem.conduction.matvec(&temperatures, &mut kt);
    let mut reactions_watts = vec![0.0f64; temperatures.len()];
    for (node, reaction) in reactions_watts.iter_mut().enumerate() {
        if problem.fixed[node] {
            *reaction = kt[node] - rhs[node];
        }
    }
    let min_temperature_k = temperatures.iter().copied().fold(f64::INFINITY, f64::min);
    let max_temperature_k = temperatures.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Ok(ThermalSolution {
        temperatures_k: temperatures,
        reactions_watts,
        applied_source_watts,
        applied_surface_watts,
        surface_flux_area_mm2,
        min_temperature_k,
        max_temperature_k,
        iterations,
        relative_residual,
        fixed_dof_count: problem.fixed_count,
        free_dof_count: mesh.node_count() - problem.fixed_count,
        matrix_scalar_nonzeros: problem.conduction.scalar_nonzeros(),
    })
}

/// Solves transient heat conduction with **implicit backward Euler** time stepping.
///
/// See the module documentation for the stability argument (`A = C/Δt + K` is symmetric positive
/// definite for every `Δt > 0`, so the scheme is unconditionally stable) and for the accuracy order
/// (first order in time, second order in space).
pub fn solve_transient_conduction(
    mesh: &TetMesh,
    material: &ThermalMaterial,
    topology: &FaceTopology,
    bc: &ThermalBoundaryConditions,
    initial: &InitialTemperature,
    settings: &TransientSettings,
) -> FeaResult<TransientThermalSolution> {
    let material = ThermalMaterial::new(
        material.conductivity_w_per_mm_k,
        material.density_kg_per_mm3,
        material.specific_heat_j_per_kg_k,
    )?;
    let settings = TransientSettings::new(settings.time_step_s, settings.steps, settings.sample_every)?;
    if mesh.node_count() == 0 || mesh.tet_count() == 0 {
        return Err(FeaError::InvalidInput("the tetrahedral mesh is empty".into()));
    }
    let problem = ThermalProblem::build(mesh, &material, topology, bc)?;
    let node_count = mesh.node_count();
    let mut temperatures = match initial {
        InitialTemperature::Uniform(value) => {
            if !value.is_finite() {
                return Err(FeaError::InvalidInput(format!(
                    "the uniform initial temperature is not finite: {value}"
                )));
            }
            vec![*value; node_count]
        }
        InitialTemperature::Nodal(values) => {
            if values.len() != node_count {
                return Err(FeaError::InvalidInput(format!(
                    "the initial temperature field has {} entries but the mesh has {node_count} nodes",
                    values.len()
                )));
            }
            if !values.iter().all(|value| value.is_finite()) {
                return Err(FeaError::InvalidInput(
                    "the initial temperature field contains a non-finite value".into(),
                ));
            }
            values.clone()
        }
    };
    for (node, fixed) in problem.fixed.iter().enumerate() {
        if *fixed {
            temperatures[node] = problem.prescribed[node];
        }
    }
    let (rhs, _source_watts, _surface_watts, _area) = problem.source_vector(mesh, topology, bc)?;
    let capacity = BlockSparseMatrix::build_scalar_capacity(mesh, material.volumetric_heat_capacity())?;
    let mut system = problem.conduction;
    system.add_scaled(&capacity, 1.0 / settings.time_step_s)?;

    // Constant prescribed-temperature lifting: (C/Δt + K)·g is precomputed once.
    let mut g = vec![0.0f64; node_count];
    for (node, fixed) in problem.fixed.iter().enumerate() {
        if *fixed {
            g[node] = problem.prescribed[node];
        }
    }
    let mut system_g = vec![0.0f64; node_count];
    system.matvec(&g, &mut system_g);

    let mut times_s = Vec::with_capacity(settings.steps / settings.sample_every + 1);
    let mut samples_k = Vec::with_capacity(settings.steps / settings.sample_every + 1);
    times_s.push(0.0);
    samples_k.push(temperatures.clone());
    let mut total_iterations = 0usize;
    let mut max_relative_residual = 0.0f64;
    let mut stored = vec![0.0f64; node_count];
    for step in 1..=settings.steps {
        capacity.matvec(&temperatures, &mut stored);
        let mut step_rhs = vec![0.0f64; node_count];
        for node in 0..node_count {
            step_rhs[node] = rhs[node] + stored[node] / settings.time_step_s - system_g[node];
        }
        let outcome = pcg(&system, &step_rhs, &problem.fixed, &PcgSettings::default())?;
        for node in 0..node_count {
            temperatures[node] = outcome.displacement[node] + g[node];
        }
        total_iterations += outcome.iterations;
        max_relative_residual = max_relative_residual.max(outcome.relative_residual);
        if step % settings.sample_every == 0 {
            times_s.push(settings.time_step_s * step as f64);
            samples_k.push(temperatures.clone());
        }
    }
    let matrix_scalar_nonzeros = system.scalar_nonzeros();
    Ok(TransientThermalSolution {
        times_s,
        samples_k,
        time_step_s: settings.time_step_s,
        steps: settings.steps,
        total_iterations,
        max_relative_residual,
        matrix_scalar_nonzeros,
    })
}

/// Isotropic thermoelastic material: linear elasticity plus a thermal expansion coefficient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermoelasticMaterial {
    /// The elastic constants.
    pub elastic: LinearElasticMaterial,
    /// Coefficient of linear thermal expansion, in `1/K`.
    pub alpha_per_k: f64,
}

impl ThermoelasticMaterial {
    /// Validated constructor.
    pub fn new(elastic: LinearElasticMaterial, alpha_per_k: f64) -> FeaResult<Self> {
        let elastic = LinearElasticMaterial::new(elastic.young_modulus_mpa, elastic.poisson_ratio)?;
        if !alpha_per_k.is_finite() {
            return Err(FeaError::InvalidInput(format!(
                "the thermal expansion coefficient must be finite, got {alpha_per_k}"
            )));
        }
        Ok(Self { elastic, alpha_per_k })
    }

    /// Structural steel with `α = 1.2e-5 /K`.
    pub fn steel() -> Self {
        Self {
            elastic: LinearElasticMaterial::structural_steel(),
            alpha_per_k: 1.2e-5,
        }
    }
}

/// Result of one one-way thermoelastic solve.
#[derive(Debug, Clone)]
pub struct ThermoelasticSolution {
    /// Nodal displacements in mm.
    pub displacements: Vec<[f64; 3]>,
    /// Nodal residual `K·u − f_th` in N (the reaction at constrained nodes).
    pub reactions: Vec<[f64; 3]>,
    /// Total strain of each element (from the displacement field), engineering order.
    pub element_total_strain: Vec<[f64; 6]>,
    /// Thermal strain `α·ΔT·[1,1,1,0,0,0]` of each element (constant per element).
    pub element_thermal_strain: Vec<[f64; 6]>,
    /// Mechanical strain `ε_total − ε_th` of each element.
    pub element_mechanical_strain: Vec<[f64; 6]>,
    /// Mechanical stress `σ = D·ε_mechanical` in MPa.
    pub element_stress: Vec<[f64; 6]>,
    /// Von Mises equivalent stress of each element in MPa.
    pub element_von_mises_mpa: Vec<f64>,
    /// Maximum von Mises stress in MPa.
    pub max_von_mises_mpa: f64,
    /// Resultant of the thermal-strain load vector in N (zero for a free body).
    pub applied_thermal_load_n: [f64; 3],
    /// Resultant reaction at the constrained nodes in N.
    pub reaction_n: [f64; 3],
    /// Largest `|K·u − f_th|` at a free degree of freedom in N.
    pub max_free_equilibrium_residual_n: f64,
    /// PCG iterations performed.
    pub iterations: usize,
    /// Final relative residual of the free system.
    pub relative_residual: f64,
    /// Number of constrained displacement degrees of freedom.
    pub fixed_dof_count: usize,
    /// Number of free displacement degrees of freedom.
    pub free_dof_count: usize,
    /// Number of scalar nonzeros of the assembled stiffness matrix.
    pub matrix_scalar_nonzeros: usize,
}

/// Solves the one-way thermoelastic problem: a nodal temperature change field produces a thermal
/// strain load, the structure responds elastically, and the reported stress excludes the thermal
/// strain (`σ = D(ε_total − ε_th)`).
///
/// `delta_temperature_k` is `T − T_reference` per mesh node. The mechanical constraints are TNP
/// faces, exactly as in [`crate::fem::solve_linear_static_faces`].
pub fn solve_thermoelastic_static(
    mesh: &TetMesh,
    material: &ThermoelasticMaterial,
    topology: &FaceTopology,
    bc: &FaceBoundaryConditions,
    delta_temperature_k: &[f64],
) -> FeaResult<ThermoelasticSolution> {
    let material = ThermoelasticMaterial::new(material.elastic, material.alpha_per_k)?;
    let node_count = mesh.node_count();
    if node_count == 0 || mesh.tet_count() == 0 {
        return Err(FeaError::InvalidInput("the tetrahedral mesh is empty".into()));
    }
    if delta_temperature_k.len() != node_count {
        return Err(FeaError::InvalidInput(format!(
            "the temperature-change field has {} entries but the mesh has {node_count} nodes",
            delta_temperature_k.len()
        )));
    }
    if !delta_temperature_k.iter().all(|value| value.is_finite()) {
        return Err(FeaError::InvalidInput(
            "the temperature-change field contains a non-finite value".into(),
        ));
    }
    let ndof = 3 * node_count;

    // --- Dirichlet constraints bound to faces (same rule as the mechanical face solver) --------
    let mut fixed = vec![false; ndof];
    for constraint in &bc.fixed {
        if !constraint.components.iter().any(|fixed| *fixed) {
            return Err(FeaError::InvalidInput(format!(
                "the Dirichlet constraint on persistent face {} fixes no displacement component",
                constraint.face
            )));
        }
        let resolved = topology.resolve(mesh, constraint.face)?;
        for &node in resolved.nodes() {
            for (axis, fixed_component) in constraint.components.iter().enumerate() {
                if *fixed_component {
                    fixed[3 * node as usize + axis] = true;
                }
            }
        }
    }
    let fixed_dof_count = check_dirichlet(&fixed)?;

    // --- Thermal-strain load f_th = Σ_e V_e B_eᵀ D ε_th --------------------------------------
    let d = elasticity_matrix(material.elastic.young_modulus_mpa, material.elastic.poisson_ratio);
    let mut rhs = vec![0.0f64; ndof];
    let mut applied_thermal_load_n = [0.0f64; 3];
    let mut element_thermal_strain: Vec<[f64; 6]> = Vec::with_capacity(mesh.tet_count());
    for (element_index, t) in mesh.tets().iter().enumerate() {
        let nodes = mesh.nodes();
        let p = [
            nodes[t[0] as usize],
            nodes[t[1] as usize],
            nodes[t[2] as usize],
            nodes[t[3] as usize],
        ];
        let Some((grads, volume)) = gradients_and_volume(p) else {
            return Err(FeaError::DegenerateMesh(format!(
                "element {element_index} has a non-positive Jacobian during the thermal load assembly"
            )));
        };
        let mean_delta_t = 0.25 * t.iter().map(|node| delta_temperature_k[*node as usize]).sum::<f64>();
        let alpha_delta_t = material.alpha_per_k * mean_delta_t;
        let thermal_strain = [alpha_delta_t, alpha_delta_t, alpha_delta_t, 0.0, 0.0, 0.0];
        element_thermal_strain.push(thermal_strain);
        let d_thermal = element_stress(&d, &thermal_strain);
        let b = strain_displacement(&grads);
        let mut local = [0.0f64; 12];
        for (column, value) in local.iter_mut().enumerate() {
            let mut sum = 0.0;
            for row in 0..6 {
                sum += b[row][column] * d_thermal[row];
            }
            *value = volume * sum;
        }
        for (local_node, &global_node) in t.iter().enumerate() {
            for axis in 0..3 {
                let value = local[3 * local_node + axis];
                rhs[3 * global_node as usize + axis] += value;
                applied_thermal_load_n[axis] += value;
            }
        }
    }

    // --- Solve and recover ------------------------------------------------------------------
    let stiffness =
        BlockSparseMatrix::build_isotropic(mesh, material.elastic.young_modulus_mpa, material.elastic.poisson_ratio)?;
    let matrix_scalar_nonzeros = stiffness.scalar_nonzeros();
    let outcome = pcg(&stiffness, &rhs, &fixed, &PcgSettings::default())?;
    let displacement = outcome.displacement;
    let mut stiffness_times_displacement = vec![0.0f64; ndof];
    stiffness.matvec(&displacement, &mut stiffness_times_displacement);
    let mut reactions = vec![[0.0f64; 3]; node_count];
    let mut reaction_n = [0.0f64; 3];
    let mut max_free_equilibrium_residual_n = 0.0f64;
    for (node, reaction) in reactions.iter_mut().enumerate() {
        for (axis, component) in reaction.iter_mut().enumerate() {
            let dof = 3 * node + axis;
            let residual = stiffness_times_displacement[dof] - rhs[dof];
            *component = residual;
            if fixed[dof] {
                reaction_n[axis] += residual;
            } else {
                max_free_equilibrium_residual_n = max_free_equilibrium_residual_n.max(residual.abs());
            }
        }
    }

    let mut element_total_strain = Vec::with_capacity(mesh.tet_count());
    let mut element_mechanical_strain = Vec::with_capacity(mesh.tet_count());
    let mut element_stress_values = Vec::with_capacity(mesh.tet_count());
    let mut element_von_mises_mpa = Vec::with_capacity(mesh.tet_count());
    let mut max_von_mises_mpa = 0.0f64;
    for (element_index, t) in mesh.tets().iter().enumerate() {
        let nodes = mesh.nodes();
        let p = [
            nodes[t[0] as usize],
            nodes[t[1] as usize],
            nodes[t[2] as usize],
            nodes[t[3] as usize],
        ];
        let Some((grads, _volume)) = gradients_and_volume(p) else {
            return Err(FeaError::DegenerateMesh(format!(
                "element {element_index} is degenerate during thermoelastic stress recovery"
            )));
        };
        let mut u_local = [0.0f64; 12];
        for (local, &global) in t.iter().enumerate() {
            let base = 3 * global as usize;
            u_local[3 * local] = displacement[base];
            u_local[3 * local + 1] = displacement[base + 1];
            u_local[3 * local + 2] = displacement[base + 2];
        }
        let b = strain_displacement(&grads);
        let mut total = [0.0f64; 6];
        for (row, value) in total.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (column, u) in u_local.iter().enumerate() {
                sum += b[row][column] * u;
            }
            *value = sum;
        }
        let thermal = element_thermal_strain[element_index];
        let mut mechanical = [0.0f64; 6];
        for row in 0..6 {
            mechanical[row] = total[row] - thermal[row];
        }
        let stress = element_stress(&d, &mechanical);
        let vm = von_mises_mpa(&stress);
        max_von_mises_mpa = max_von_mises_mpa.max(vm);
        element_total_strain.push(total);
        element_mechanical_strain.push(mechanical);
        element_stress_values.push(stress);
        element_von_mises_mpa.push(vm);
    }

    let displacements = (0..node_count)
        .map(|node| {
            [
                displacement[3 * node],
                displacement[3 * node + 1],
                displacement[3 * node + 2],
            ]
        })
        .collect();

    Ok(ThermoelasticSolution {
        displacements,
        reactions,
        element_total_strain,
        element_thermal_strain,
        element_mechanical_strain,
        element_stress: element_stress_values,
        element_von_mises_mpa,
        max_von_mises_mpa,
        applied_thermal_load_n,
        reaction_n,
        max_free_equilibrium_residual_n,
        iterations: outcome.iterations,
        relative_residual: outcome.relative_residual,
        fixed_dof_count,
        free_dof_count: ndof - fixed_dof_count,
        matrix_scalar_nonzeros,
    })
}
