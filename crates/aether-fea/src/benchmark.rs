//! The cantilever convergence benchmark behind the acceptance criterion
//! `tet_mesh_converges_on_cantilever`.
//!
//! The benchmark is a rectangular cantilever beam: length `L` along one principal axis, clamped on
//! the `x = 0` face, loaded at the free end by a uniform surface traction whose resultant is `P`
//! along a perpendicular axis. The closed-form reference is the Euler–Bernoulli tip deflection
//! `δ = P·L³ / (3·E·I)` with `I = b·h³/12` (`b` = width perpendicular to the load, `h` = depth along
//! the load). The benchmark does **not** assume the finite-element answer equals the beam formula:
//! it runs one mesh per refinement level and reports every level's measured tip deflection,
//! relative error, mesh size, solver iterations and conservation metrics, so the convergence curve
//! is the evidence rather than a claim.
//!
//! Honest caveats recorded in the report and encoded here:
//! * the reference solution is Euler–Bernoulli, which omits shear deformation (~0.8% at
//!   `L/h = 10`) and the clamped-end warping constraint; the FE answer is therefore expected to
//!   converge to a value slightly **above** the beam formula, not exactly to it;
//! * constant-strain tetrahedra are stiff in bending, so the convergence is from below and the
//!   finest measured error is reported as a number, with the acceptance threshold stated in the
//!   tests.

use crate::axis::Axis;
use crate::error::{FeaError, FeaResult};
use crate::fem::{
    solve_linear_static, solve_linear_static_quadratic, BoundaryConditions, FeaSolution, LinearElasticMaterial, Plane,
    QuadraticTetMesh,
};
use crate::mesher::{mesh_prismatic, MeshOptions, PrismMeshReport};
use crate::tri_mesh::TriMesh;
use serde::{Deserialize, Serialize};

/// One mesh of the convergence study.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CantileverLevel {
    /// Cross-section red-refinement levels passed to the mesher.
    pub refinement_levels: u32,
    /// Layers along the cantilever axis passed to the mesher.
    pub layers: u32,
}

/// Serialisable description of the cantilever benchmark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CantileverSpec {
    /// Cantilever (extrusion) axis of the beam.
    pub cantilever_axis: Axis,
    /// Load axis (perpendicular to the cantilever axis).
    pub load_axis: Axis,
    /// Beam length `L` in mm.
    pub length_mm: f64,
    /// Cross-section width `b` (perpendicular to the load) in mm.
    pub width_mm: f64,
    /// Cross-section depth `h` (along the load) in mm.
    pub height_mm: f64,
    /// Young's modulus in MPa.
    pub young_modulus_mpa: f64,
    /// Poisson's ratio.
    pub poisson_ratio: f64,
    /// Resultant tip load in N, applied as a uniform surface traction on the free-end face.
    pub tip_load_n: f64,
    /// When `true`, the benchmark also solves the same meshes with constant-strain linear tets and
    /// records their tip deflections. This is used by the evidence generator to measure the
    /// element-formulation limitation; it is off by default because it doubles solve time.
    #[serde(default)]
    pub measure_linear_tet_reference: bool,
}

impl CantileverSpec {
    /// Validated constructor.
    pub fn new(
        cantilever_axis: Axis,
        load_axis: Axis,
        length_mm: f64,
        width_mm: f64,
        height_mm: f64,
        young_modulus_mpa: f64,
        poisson_ratio: f64,
        tip_load_n: f64,
    ) -> FeaResult<Self> {
        if cantilever_axis == load_axis {
            return Err(FeaError::InvalidInput(
                "the load axis must be perpendicular to the cantilever axis".into(),
            ));
        }
        if !length_mm.is_finite()
            || !width_mm.is_finite()
            || !height_mm.is_finite()
            || length_mm <= 0.0
            || width_mm <= 0.0
            || height_mm <= 0.0
        {
            return Err(FeaError::InvalidInput(format!(
                "cantilever dimensions must be positive, got L={length_mm}, b={width_mm}, h={height_mm}"
            )));
        }
        LinearElasticMaterial::new(young_modulus_mpa, poisson_ratio)?;
        if !tip_load_n.is_finite() || tip_load_n == 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "tip load must be finite and non-zero, got {tip_load_n} N"
            )));
        }
        Ok(Self {
            cantilever_axis,
            load_axis,
            length_mm,
            width_mm,
            height_mm,
            young_modulus_mpa,
            poisson_ratio,
            tip_load_n,
            measure_linear_tet_reference: false,
        })
    }

    /// Same benchmark with the linear-tet reference measurement switched on.
    pub fn with_linear_tet_reference(mut self, enabled: bool) -> Self {
        self.measure_linear_tet_reference = enabled;
        self
    }

    /// The benchmark of the WP-I9 acceptance test: 100 x 10 x 10 mm steel cantilever, `P = 100 N`.
    pub fn wp_i9_steel_cantilever() -> Self {
        Self {
            cantilever_axis: Axis::X,
            load_axis: Axis::Y,
            length_mm: 100.0,
            width_mm: 10.0,
            height_mm: 10.0,
            young_modulus_mpa: 210_000.0,
            poisson_ratio: 0.3,
            tip_load_n: 100.0,
            measure_linear_tet_reference: false,
        }
    }

    /// Second moment of area `I = b·h³/12` about the bending axis, in mm⁴.
    pub fn moment_of_inertia_mm4(&self) -> f64 {
        self.width_mm * self.height_mm.powi(3) / 12.0
    }

    /// Euler–Bernoulli tip deflection `δ = P·L³/(3·E·I)`, in mm.
    pub fn analytic_tip_deflection_mm(&self) -> f64 {
        self.tip_load_n * self.length_mm.powi(3) / (3.0 * self.young_modulus_mpa * self.moment_of_inertia_mm4())
    }

    /// Euler–Bernoulli root bending stress `σ = P·L·(h/2)/I`, in MPa.
    pub fn analytic_root_bending_stress_mpa(&self) -> f64 {
        self.tip_load_n * self.length_mm * (self.height_mm / 2.0) / self.moment_of_inertia_mm4()
    }
}

/// One refinement level's measured result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CantileverLevelReport {
    /// Level ordinal (0-based).
    pub level: usize,
    /// Meshing controls used.
    pub meshing: CantileverLevel,
    /// Number of quadratic-mesh nodes (corner nodes + mid-edge nodes).
    pub node_count: usize,
    /// Number of corner nodes of the underlying linear tetrahedral mesh.
    pub corner_node_count: usize,
    /// Number of tetrahedra.
    pub tet_count: usize,
    /// Number of displacement degrees of freedom.
    pub dof_count: usize,
    /// Number of scalar nonzeros in the assembled stiffness matrix.
    pub matrix_scalar_nonzeros: usize,
    /// Mean deflection of the free-end face along the load axis, in mm.
    pub tip_deflection_mm: f64,
    /// Euler–Bernoulli reference deflection, in mm.
    pub analytic_tip_deflection_mm: f64,
    /// `|tip_deflection - analytic| / analytic`.
    pub relative_error: f64,
    /// Largest von Mises stress of any element, in MPa (constant-strain element value).
    pub max_von_mises_mpa: f64,
    /// PCG iterations.
    pub iterations: usize,
    /// Final PCG relative residual.
    pub relative_residual: f64,
    /// Resultant reaction at the clamped face, in N.
    pub reaction_n: [f64; 3],
    /// Resultant applied load, in N.
    pub applied_load_n: [f64; 3],
    /// `|reaction + applied| / |applied|`.
    pub equilibrium_relative_error: f64,
    /// Largest `|K·u − f|` at a free degree of freedom, in N.
    pub max_free_equilibrium_residual_n: f64,
    /// Strain energy of the solution, in N·mm.
    pub strain_energy_nmm: f64,
    /// Measured prismatic-mesh report (volume conservation, conformity, boundary-node distance,
    /// interior-node containment and element quality).
    pub mesh: PrismMeshReport,
}

/// Whole convergence study's measured result; the report is serialisable so the evidence files can
/// be produced by the same code path as the assertion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CantileverReport {
    /// Benchmark definition.
    pub spec: CantileverSpec,
    /// Finite-element type used for the acceptance solve.
    pub element_type: String,
    /// Linear-tet solve on the same mesh for the same level list (kept as measured evidence that
    /// the constant-strain element is too stiff in bending; `None` when not requested/cannot run).
    pub linear_tet_levels: Vec<CantileverLevelReport>,
    /// Moment of inertia `I = b·h³/12`, in mm⁴.
    pub moment_of_inertia_mm4: f64,
    /// Euler–Bernoulli tip deflection, in mm.
    pub analytic_tip_deflection_mm: f64,
    /// Euler–Bernoulli root bending stress, in MPa.
    pub analytic_root_bending_stress_mpa: f64,
    /// Per-level measurements in the requested order.
    pub levels: Vec<CantileverLevelReport>,
    /// `true` when every level's tip deflection is strictly larger than the previous level's.
    pub monotone_tip_deflection: bool,
    /// Finite-element limit estimate from the last two levels by Aitken extrapolation, in mm.
    pub aitken_extrapolated_tip_mm: Option<f64>,
    /// Relative error of the finest level against the Euler–Bernoulli closed form.
    pub finest_relative_error: f64,
    /// Largest `|V_tet − V_surface| / V_surface` over all levels.
    pub max_volume_relative_error: f64,
    /// Total number of negative-volume tetrahedra over all levels.
    pub total_negative_tets: usize,
    /// Total number of zero-volume tetrahedra over all levels.
    pub total_zero_tets: usize,
    /// Largest boundary-node distance to the input surface over all levels, in mm.
    pub max_boundary_node_surface_distance_mm: f64,
    /// Number of interior nodes outside the solid over all levels.
    pub interior_nodes_outside_solid: usize,
    /// Worst element quality over all levels (`min_normalized_quality`).
    pub worst_min_normalized_quality: f64,
    /// Worst minimum dihedral angle over all levels, in degrees.
    pub worst_min_dihedral_angle_deg: f64,
    /// `true` when every level's mesh was a conforming tetrahedralization.
    pub all_meshes_conforming: bool,
}

/// Runs the cantilever convergence study on a closed box surface mesh.
///
/// The surface must be a closed, outward-oriented box whose bounding box matches the benchmark's
/// `length_mm × width_mm × height_mm` extents along the declared axes (within `1e-6` relative).
/// Each level is meshed, solved and measured; the returned report contains every measured number
/// the tests assert on and the evidence files record.
pub fn run_cantilever_benchmark(
    surface: &TriMesh,
    spec: &CantileverSpec,
    levels: &[CantileverLevel],
) -> FeaResult<CantileverReport> {
    if levels.is_empty() {
        return Err(FeaError::InvalidInput(
            "the cantilever benchmark needs at least one mesh level".into(),
        ));
    }
    let material = LinearElasticMaterial::new(spec.young_modulus_mpa, spec.poisson_ratio)?;
    let bbox = surface.bbox();
    let extent = |axis: Axis| bbox[1][axis.index()] - bbox[0][axis.index()];
    let (width_axis, height_axis) = {
        let (u, v) = spec.cantilever_axis.other_indices();
        let cross = [Axis::all()[u], Axis::all()[v]];
        match spec.load_axis {
            a if a == cross[0] => (cross[1], cross[0]),
            a if a == cross[1] => (cross[0], cross[1]),
            _ => {
                return Err(FeaError::InvalidInput(format!(
                    "the load axis {} is not one of the two cross-section axes of cantilever axis {}",
                    spec.load_axis, spec.cantilever_axis
                )))
            }
        }
    };
    let expected = [
        (spec.cantilever_axis, spec.length_mm),
        (width_axis, spec.width_mm),
        (height_axis, spec.height_mm),
    ];
    for (axis, expected_extent) in expected {
        let measured = extent(axis);
        let relative = (measured - expected_extent).abs() / expected_extent.abs();
        if relative > 1.0e-6 {
            return Err(FeaError::InvalidInput(format!(
                "the surface mesh extent along {axis} is {measured:.6} mm but the benchmark declares \
                 {expected_extent:.6} mm (relative difference {relative:.3e}); the benchmark must be \
                 run on the beam it describes"
            )));
        }
    }
    let analytic_tip = spec.analytic_tip_deflection_mm();
    let analytic_root_stress = spec.analytic_root_bending_stress_mpa();
    let moment_of_inertia = spec.moment_of_inertia_mm4();
    let load_unit = spec.load_axis.unit();
    let tip_area = spec.width_mm * spec.height_mm;
    let traction_mpa = [
        load_unit[0] * spec.tip_load_n / tip_area,
        load_unit[1] * spec.tip_load_n / tip_area,
        load_unit[2] * spec.tip_load_n / tip_area,
    ];

    let mut linear_tet_levels: Vec<CantileverLevelReport> = Vec::with_capacity(levels.len());
    let mut level_reports: Vec<CantileverLevelReport> = Vec::with_capacity(levels.len());
    let mut max_volume_relative_error = 0.0f64;
    let mut total_negative_tets = 0usize;
    let mut total_zero_tets = 0usize;
    let mut max_boundary_distance = 0.0f64;
    let mut interior_outside = 0usize;
    let mut worst_min_quality = f64::INFINITY;
    let mut worst_min_dihedral = f64::INFINITY;
    let mut all_meshes_conforming = true;

    for (level_index, level) in levels.iter().enumerate() {
        let (mesh, mesh_report) = mesh_prismatic(surface, &MeshOptions::new(level.refinement_levels, level.layers))?;
        if mesh_report.axis != spec.cantilever_axis {
            return Err(FeaError::InvalidInput(format!(
                "level {level_index} was meshed along {} but the benchmark declares the cantilever axis {}",
                mesh_report.axis, spec.cantilever_axis
            )));
        }
        let quadratic = QuadraticTetMesh::from_linear(&mesh)?;
        let axial_min = mesh_report.axial_min_mm;
        let axial_max = mesh_report.axial_max_mm;
        let coordinate_tolerance = (mesh_report.axis_length_mm * 1.0e-6).max(1.0e-9);
        let fixed_plane = Plane::new(spec.cantilever_axis, axial_min, coordinate_tolerance)?;
        let loaded_plane = Plane::new(spec.cantilever_axis, axial_max, coordinate_tolerance)?;
        let boundary_conditions = BoundaryConditions::new()
            .with_fixed_plane(fixed_plane)
            .with_surface_traction(loaded_plane, traction_mpa);
        let solution = solve_linear_static_quadratic(&quadratic, &material, &boundary_conditions)?;
        let tip_deflection = mean_displacement_along(quadratic.nodes(), &solution, &loaded_plane, spec.load_axis)?;
        let relative_error = (tip_deflection - analytic_tip).abs() / analytic_tip.abs();
        let equilibrium_vector = [
            solution.reaction_n[0] + solution.applied_load_n[0],
            solution.reaction_n[1] + solution.applied_load_n[1],
            solution.reaction_n[2] + solution.applied_load_n[2],
        ];
        let applied_norm = (solution.applied_load_n[0].powi(2)
            + solution.applied_load_n[1].powi(2)
            + solution.applied_load_n[2].powi(2))
        .sqrt();
        let equilibrium_relative_error = if applied_norm > 0.0 {
            (equilibrium_vector[0].powi(2) + equilibrium_vector[1].powi(2) + equilibrium_vector[2].powi(2)).sqrt()
                / applied_norm
        } else {
            f64::INFINITY
        };
        max_volume_relative_error = max_volume_relative_error.max(mesh_report.volume_relative_error);
        total_negative_tets += mesh_report.quality.negative_tet_count;
        total_zero_tets += mesh_report.quality.zero_tet_count;
        max_boundary_distance = max_boundary_distance.max(mesh_report.max_boundary_node_surface_distance_mm);
        interior_outside += mesh_report.interior_nodes_outside_solid;
        worst_min_quality = worst_min_quality.min(mesh_report.quality.min_normalized_quality);
        worst_min_dihedral = worst_min_dihedral.min(mesh_report.quality.min_dihedral_angle_deg);
        all_meshes_conforming &= mesh_report.quality.is_conforming;
        if spec.measure_linear_tet_reference {
            let linear_solution = solve_linear_static(&mesh, &material, &boundary_conditions)?;
            let linear_tip = mean_displacement_along(mesh.nodes(), &linear_solution, &loaded_plane, spec.load_axis)?;
            linear_tet_levels.push(CantileverLevelReport {
                level: level_index,
                meshing: *level,
                node_count: mesh.node_count(),
                corner_node_count: mesh.node_count(),
                tet_count: mesh.tet_count(),
                dof_count: mesh.dof_count(),
                matrix_scalar_nonzeros: linear_solution.matrix_scalar_nonzeros,
                tip_deflection_mm: linear_tip,
                analytic_tip_deflection_mm: analytic_tip,
                relative_error: (linear_tip - analytic_tip).abs() / analytic_tip.abs(),
                max_von_mises_mpa: linear_solution.max_von_mises_mpa,
                iterations: linear_solution.iterations,
                relative_residual: linear_solution.relative_residual,
                reaction_n: linear_solution.reaction_n,
                applied_load_n: linear_solution.applied_load_n,
                equilibrium_relative_error: {
                    let applied_norm = (linear_solution.applied_load_n[0].powi(2)
                        + linear_solution.applied_load_n[1].powi(2)
                        + linear_solution.applied_load_n[2].powi(2))
                    .sqrt();
                    let residual = [
                        linear_solution.reaction_n[0] + linear_solution.applied_load_n[0],
                        linear_solution.reaction_n[1] + linear_solution.applied_load_n[1],
                        linear_solution.reaction_n[2] + linear_solution.applied_load_n[2],
                    ];
                    (residual[0].powi(2) + residual[1].powi(2) + residual[2].powi(2)).sqrt() / applied_norm
                },
                max_free_equilibrium_residual_n: linear_solution.max_free_equilibrium_residual_n,
                strain_energy_nmm: linear_solution.strain_energy_nmm,
                mesh: mesh_report.clone(),
            });
        }
        level_reports.push(CantileverLevelReport {
            level: level_index,
            meshing: *level,
            node_count: quadratic.node_count(),
            corner_node_count: mesh.node_count(),
            tet_count: mesh.tet_count(),
            dof_count: quadratic.dof_count(),
            matrix_scalar_nonzeros: solution.matrix_scalar_nonzeros,
            tip_deflection_mm: tip_deflection,
            analytic_tip_deflection_mm: analytic_tip,
            relative_error,
            max_von_mises_mpa: solution.max_von_mises_mpa,
            iterations: solution.iterations,
            relative_residual: solution.relative_residual,
            reaction_n: solution.reaction_n,
            applied_load_n: solution.applied_load_n,
            equilibrium_relative_error,
            max_free_equilibrium_residual_n: solution.max_free_equilibrium_residual_n,
            strain_energy_nmm: solution.strain_energy_nmm,
            mesh: mesh_report,
        });
    }

    let monotone_tip_deflection = level_reports
        .windows(2)
        .all(|pair| pair[1].tip_deflection_mm > pair[0].tip_deflection_mm);
    let finest_relative_error = level_reports.last().map(|r| r.relative_error).unwrap_or(f64::NAN);
    // Aitken Δ² extrapolation from the last three meshes, as an *indicative* finite-element limit
    // (not an assertion): for a linearly convergent sequence x1, x2, x3 the limit is approximated
    // by x3 - (x3-x2)² / (x3 - 2x2 + x1). `None` when fewer than three levels exist or the
    // denominator is (numerically) zero.
    let aitken_extrapolated_tip_mm = if level_reports.len() >= 3 {
        let n = level_reports.len();
        let x1 = level_reports[n - 3].tip_deflection_mm;
        let x2 = level_reports[n - 2].tip_deflection_mm;
        let x3 = level_reports[n - 1].tip_deflection_mm;
        let denominator = x3 - 2.0 * x2 + x1;
        if denominator.abs() > 1.0e-14 {
            let extrapolated = x3 - (x3 - x2).powi(2) / denominator;
            if extrapolated.is_finite() && extrapolated > x3 {
                Some(extrapolated)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    Ok(CantileverReport {
        spec: spec.clone(),
        element_type: "ten_node_quadratic_tet (straight-sided, 4-point Gauss, centroid stress)".to_string(),
        linear_tet_levels,
        moment_of_inertia_mm4: moment_of_inertia,
        analytic_tip_deflection_mm: analytic_tip,
        analytic_root_bending_stress_mpa: analytic_root_stress,
        levels: level_reports,
        monotone_tip_deflection,
        aitken_extrapolated_tip_mm,
        finest_relative_error,
        max_volume_relative_error,
        total_negative_tets,
        total_zero_tets,
        max_boundary_node_surface_distance_mm: max_boundary_distance,
        interior_nodes_outside_solid: interior_outside,
        worst_min_normalized_quality: if levels.is_empty() { 0.0 } else { worst_min_quality },
        worst_min_dihedral_angle_deg: if levels.is_empty() { 0.0 } else { worst_min_dihedral },
        all_meshes_conforming,
    })
}

/// Mean of the displacement component along `component_axis` over the mesh nodes selected by
/// `plane`.
fn mean_displacement_along(
    nodes: &[[f64; 3]],
    solution: &FeaSolution,
    plane: &Plane,
    component_axis: Axis,
) -> FeaResult<f64> {
    let component = component_axis.index();
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for (node, p) in nodes.iter().enumerate() {
        if plane.contains(*p) {
            sum += solution.displacements[node][component];
            count += 1;
        }
    }
    if count == 0 {
        return Err(FeaError::InvalidInput(format!(
            "the {} plane selected no mesh node for the deflection average",
            plane.axis
        )));
    }
    Ok(sum / count as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_form_reference_values_are_the_textbook_ones() {
        let spec = CantileverSpec::wp_i9_steel_cantilever();
        // I = 10 * 10^3 / 12 = 833.333... mm^4
        assert!((spec.moment_of_inertia_mm4() - 833.333_333_333_333_4).abs() < 1.0e-9);
        // delta = 100 * 100^3 / (3 * 210000 * 833.3333) = 0.1904761904... mm
        let delta = spec.analytic_tip_deflection_mm();
        assert!((delta - 0.190_476_190_476_190_5).abs() < 1.0e-12, "{delta}");
        // sigma = 100 * 100 * 5 / 833.3333 = 60 MPa
        assert!((spec.analytic_root_bending_stress_mpa() - 60.0).abs() < 1.0e-9);
        assert!(CantileverSpec::new(Axis::X, Axis::X, 1.0, 1.0, 1.0, 1.0, 0.3, 1.0).is_err());
        assert!(CantileverSpec::new(Axis::X, Axis::Y, 0.0, 1.0, 1.0, 1.0, 0.3, 1.0).is_err());
        assert!(CantileverSpec::new(Axis::X, Axis::Y, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0).is_err());
    }
}
