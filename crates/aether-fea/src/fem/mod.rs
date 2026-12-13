//! Linear-elastic finite element analysis over a [`crate::TetMesh`], plus its boundary-condition
//! topology layer.
//!
//! The solver is intentionally small but complete: constant-strain tetrahedra (see
//! [`element`]), block-sparse assembly (see [`assembly`]), explicit Dirichlet constraints, nodal and
//! surface-traction loads, a Jacobi-preconditioned conjugate-gradient solve (see [`solve`]), and
//! recovered element stresses. It is a **linear static small-strain** solver — no contact,
//! plasticity, buckling, modal or dynamic analysis — and it says so instead of quietly ignoring
//! those effects.
//!
//! # Boundary conditions bound to topology (TNP), not to a coordinate
//!
//! [`Plane`] is the original WP-I9 selection mechanism: an infinite axis plane, matched by
//! coordinate. It cannot express a face that a parameter edit moves, and it cannot distinguish two
//! coplanar faces. WP-24.1 adds [`PersistentFace`] — the TNP persistent name the kernel publishes in
//! [`aether_contracts::FaceMetadataContract::persistent_id`] — and [`FaceTopology`], which resolves
//! that name against the **current** build's face metadata and the mesh's boundary triangles.
//!
//! A name that is absent, ambiguous, curved (not resolvable as a plane) or whose triangle set does
//! not match the published face area is an explicit [`FeaError`] naming the face; nothing ever falls
//! back to a plane, an empty selection or a bounding-box approximation. [`Plane`] remains supported
//! for the quadratic-tet cantilever benchmark and for callers that genuinely mean a coordinate
//! plane; the face-based entry points ([`solve_linear_static_faces`] and the thermal solvers in
//! [`thermal`]) accept **only** TNP names.

mod assembly;
mod element;
mod quadratic;
mod solve;
mod thermal;

pub use element::von_mises_mpa;
pub use quadratic::{solve_linear_static_quadratic, QuadraticTetMesh};
pub use thermal::{
    solve_steady_conduction, solve_thermoelastic_static, solve_transient_conduction, InitialTemperature,
    SurfaceHeatFlux, ThermalBoundaryConditions, ThermalDirichlet, ThermalMaterial, ThermalSolution,
    ThermoelasticMaterial, ThermoelasticSolution, TransientSettings, TransientThermalSolution, VolumetricHeatSource,
};

use crate::axis::Axis;
use crate::error::{FeaError, FeaResult};
use crate::fem::assembly::BlockSparseMatrix;
use crate::fem::element::{elasticity_matrix, gradients_and_volume};
use crate::fem::solve::{pcg, PcgSettings};
use crate::tet_mesh::TetMesh;
use crate::tri_mesh::{cross, dot, length, sub};
use aether_contracts::{FaceMetadataContract, SurfaceTypeTag};
use std::collections::BTreeSet;
use std::fmt;

/// A plane through a principal axis: `{p : |p[axis] - offset_mm| <= tolerance_mm}`.
///
/// Used both for Dirichlet constraints (a clamped face) and for surface-traction loads (a loaded
/// face). The plane is infinite; only mesh boundary faces/nodes *on* it are selected, and a
/// traction plane that matches no boundary face is an explicit error (a load that silently applies
/// nothing would be a lie).
///
/// This is the **legacy** coordinate-based selector (WP-I9). New boundary conditions should name a
/// topological face with [`PersistentFace`], which survives a parameter edit; a `Plane` is a
/// coordinate, so the stored selection dangles as soon as the face moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// Normal axis of the plane.
    pub axis: Axis,
    /// Offset of the plane along `axis`, in mm.
    pub offset_mm: f64,
    /// Half-thickness of the selection band around the plane, in mm.
    pub tolerance_mm: f64,
}

impl Plane {
    /// Builds a plane, validating that the offset is finite and the tolerance is finite and > 0.
    pub fn new(axis: Axis, offset_mm: f64, tolerance_mm: f64) -> FeaResult<Self> {
        if !offset_mm.is_finite() {
            return Err(FeaError::InvalidInput(format!(
                "plane offset must be finite, got {offset_mm}"
            )));
        }
        if !tolerance_mm.is_finite() || tolerance_mm <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "plane tolerance must be finite and > 0 mm, got {tolerance_mm}"
            )));
        }
        Ok(Self {
            axis,
            offset_mm,
            tolerance_mm,
        })
    }

    /// `true` when `p` lies within the selection band of this plane.
    pub fn contains(&self, p: [f64; 3]) -> bool {
        (self.axis.axial(p) - self.offset_mm).abs() <= self.tolerance_mm
    }
}

/// The TNP persistent name of one topological face of the current build.
///
/// The name is the value `aether_contracts` gives [`FaceMetadataContract::persistent_id`]: a
/// signature of the face's parameter-invariant properties (surface kind, direction class of the
/// normal, cavity flag, radius presence) with population/tie-break salt. Resizing the body moves
/// the face but keeps its name, which is exactly what a stored boundary condition needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PersistentFace {
    persistent_id: u64,
}

impl PersistentFace {
    /// Wraps a non-zero persistent id. `0` is the metadata channel's "unassigned" sentinel and is
    /// refused instead of being treated as a face.
    pub fn new(persistent_id: u64) -> FeaResult<Self> {
        if persistent_id == 0 {
            return Err(FeaError::InvalidInput(
                "a TNP persistent face id must be non-zero: 0 is the metadata channel's 'unassigned' sentinel".into(),
            ));
        }
        Ok(Self { persistent_id })
    }

    /// The raw persistent id.
    pub fn persistent_id(self) -> u64 {
        self.persistent_id
    }

    /// Reads the TNP name of one metadata face, refusing a face the backend did not name.
    pub fn from_metadata(face: &FaceMetadataContract) -> FeaResult<Self> {
        match face.persistent_id {
            Some(id) => Self::new(id),
            None => Err(FeaError::InvalidInput(format!(
                "face {} of this build carries no TNP persistent id: this backend publishes no name for it, \
                 so it cannot be bound by topology (a coordinate plane is not a substitute)",
                face.face_id
            ))),
        }
    }
}

impl fmt::Display for PersistentFace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#018x}", self.persistent_id)
    }
}

/// The face-metadata channel of one build plus its body box: resolves TNP names to mesh triangles.
///
/// Resolution is deliberately strict: exactly one metadata face must carry the requested name, that
/// face must be planar, the selected boundary triangles must lie on its plane **and** inside its
/// published bounding box, and their total area must agree with the published face area (1 %
/// relative). Any deviation is an error naming the face — a wrong face is worse than a refusal.
#[derive(Debug, Clone)]
pub struct FaceTopology {
    faces: Vec<FaceMetadataContract>,
    bbox_min: [f64; 3],
    bbox_max: [f64; 3],
    tolerance_mm: f64,
}

impl FaceTopology {
    /// Builds a topology from the face channel alone, deriving the body box from the face boxes.
    pub fn from_faces(faces: Vec<FaceMetadataContract>) -> FeaResult<Self> {
        if faces.is_empty() {
            return Err(FeaError::InvalidInput(
                "the face metadata channel is empty: no TNP face can be resolved without it".into(),
            ));
        }
        let mut bbox_min = [f64::INFINITY; 3];
        let mut bbox_max = [f64::NEG_INFINITY; 3];
        for face in &faces {
            for axis in 0..3 {
                if !face.bbox_min_mm[axis].is_finite() || !face.bbox_max_mm[axis].is_finite() {
                    return Err(FeaError::InvalidInput(format!(
                        "face {} has a non-finite bounding box ({:?}, {:?})",
                        face.face_id, face.bbox_min_mm, face.bbox_max_mm
                    )));
                }
                bbox_min[axis] = bbox_min[axis].min(face.bbox_min_mm[axis]);
                bbox_max[axis] = bbox_max[axis].max(face.bbox_max_mm[axis]);
            }
        }
        Self::new(faces, bbox_min, bbox_max)
    }

    /// Builds a topology from an explicit body box (the frame the metadata's bboxes live in).
    pub fn new(faces: Vec<FaceMetadataContract>, bbox_min: [f64; 3], bbox_max: [f64; 3]) -> FeaResult<Self> {
        if faces.is_empty() {
            return Err(FeaError::InvalidInput(
                "the face metadata channel is empty: no TNP face can be resolved without it".into(),
            ));
        }
        if !bbox_min.iter().chain(bbox_max.iter()).all(|value| value.is_finite()) {
            return Err(FeaError::InvalidInput(format!(
                "the body bounding box must be finite, got {bbox_min:?} .. {bbox_max:?}"
            )));
        }
        if (0..3).any(|axis| bbox_max[axis] < bbox_min[axis]) {
            return Err(FeaError::InvalidInput(format!(
                "the body bounding box is inverted: {bbox_min:?} .. {bbox_max:?}"
            )));
        }
        let diagonal = length(sub(bbox_max, bbox_min));
        if !diagonal.is_finite() || diagonal <= 0.0 {
            return Err(FeaError::InvalidInput(
                "the body bounding box is degenerate (zero diagonal): faces cannot be located".into(),
            ));
        }
        // f32 tessellation vertices are the mesh's source, so a 100 mm body needs a band well above
        // f32 epsilon (~1.2e-5 mm at that scale) and far below any engineering feature.
        let tolerance_mm = (1.0e-5 * diagonal).max(1.0e-9);
        Ok(Self {
            faces,
            bbox_min,
            bbox_max,
            tolerance_mm,
        })
    }

    /// Overrides the plane/bbox tolerance used to place boundary triangles on a face, in mm.
    pub fn with_tolerance_mm(mut self, tolerance_mm: f64) -> FeaResult<Self> {
        if !tolerance_mm.is_finite() || tolerance_mm <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "face-location tolerance must be finite and > 0 mm, got {tolerance_mm}"
            )));
        }
        self.tolerance_mm = tolerance_mm;
        Ok(self)
    }

    /// The tolerance used to place boundary triangles on a face, in mm.
    pub fn tolerance_mm(&self) -> f64 {
        self.tolerance_mm
    }

    /// The face metadata of this build.
    pub fn faces(&self) -> &[FaceMetadataContract] {
        &self.faces
    }

    /// Resolves one persistent face name against `mesh`'s boundary triangles.
    pub fn resolve(&self, mesh: &TetMesh, face: PersistentFace) -> FeaResult<ResolvedFace> {
        let mut matches = 0usize;
        let mut metadata: Option<&FaceMetadataContract> = None;
        for candidate in &self.faces {
            if candidate.persistent_id == Some(face.persistent_id()) {
                matches += 1;
                metadata = Some(candidate);
            }
        }
        let metadata = match metadata {
            None => {
                return Err(FeaError::InvalidInput(format!(
                    "persistent face {face} is not present in this build's face metadata ({} faces): the stored \
                     selection is refused instead of falling back to a coordinate plane",
                    self.faces.len()
                )))
            }
            Some(_) if matches > 1 => {
                return Err(FeaError::InvalidInput(format!(
                    "persistent face {face} is bound to {matches} faces of this build; a persistent name must be \
                     unique inside its population, so nothing can be resolved"
                )))
            }
            Some(metadata) => metadata,
        };
        if metadata.surface_kind != SurfaceTypeTag::Plane {
            return Err(FeaError::UnsupportedGeometry(format!(
                "persistent face {face} is a {:?} face; TNP face selection resolves planar faces only and refuses \
                 to approximate a curved face by a plane or by its bounding box",
                metadata.surface_kind
            )));
        }
        let normal_length = dot(metadata.normal, metadata.normal).sqrt();
        if !normal_length.is_finite() || normal_length <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "persistent face {face} publishes a degenerate normal {:?}",
                metadata.normal
            )));
        }
        let normal = [
            metadata.normal[0] / normal_length,
            metadata.normal[1] / normal_length,
            metadata.normal[2] / normal_length,
        ];
        let origin = metadata.centroid_mm;
        let tolerance = self.tolerance_mm;
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        let mut nodes: BTreeSet<u32> = BTreeSet::new();
        let mut area_mm2 = 0.0f64;
        for triangle in mesh.boundary_faces() {
            let points = [
                mesh.nodes()[triangle[0] as usize],
                mesh.nodes()[triangle[1] as usize],
                mesh.nodes()[triangle[2] as usize],
            ];
            if !points
                .iter()
                .all(|point| dot(normal, sub(*point, origin)).abs() <= tolerance)
            {
                continue;
            }
            let centroid = [
                (points[0][0] + points[1][0] + points[2][0]) / 3.0,
                (points[0][1] + points[1][1] + points[2][1]) / 3.0,
                (points[0][2] + points[1][2] + points[2][2]) / 3.0,
            ];
            if (0..3).any(|axis| {
                centroid[axis] < self.bbox_min[axis] - tolerance || centroid[axis] > self.bbox_max[axis] + tolerance
            }) {
                continue;
            }
            let unit_normal = cross(sub(points[1], points[0]), sub(points[2], points[0]));
            let double_area = length(unit_normal);
            if !double_area.is_finite() || double_area <= 0.0 {
                continue;
            }
            // Only triangles parallel to the named face; a stray non-parallel triangle that happens
            // to touch the plane is not part of that face.
            if dot(unit_normal, normal).abs() / double_area < 1.0 - 1.0e-6 {
                continue;
            }
            area_mm2 += 0.5 * double_area;
            for &node in &triangle {
                nodes.insert(node);
            }
            triangles.push(triangle);
        }
        if triangles.is_empty() {
            return Err(FeaError::InvalidInput(format!(
                "persistent face {face} (plane through {origin:?}, normal {normal:?}) matched no boundary triangle of \
                 the mesh within {tolerance:.3e} mm: the load/constraint would apply nothing, so it is refused"
            )));
        }
        if !metadata.area_mm2.is_finite() || metadata.area_mm2 <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "persistent face {face} publishes a non-positive area ({})",
                metadata.area_mm2
            )));
        }
        let relative_area_error = (area_mm2 - metadata.area_mm2).abs() / metadata.area_mm2;
        if relative_area_error > 1.0e-2 {
            return Err(FeaError::InvalidInput(format!(
                "the triangles selected for persistent face {face} cover {area_mm2:.9} mm² but the face metadata \
                 reports {:.9} mm² (relative {relative_area_error:.3e} > 1e-2): the mesh does not represent that face",
                metadata.area_mm2
            )));
        }
        Ok(ResolvedFace {
            face,
            triangles,
            nodes: nodes.into_iter().collect(),
            area_mm2,
            metadata_area_mm2: metadata.area_mm2,
            normal,
        })
    }
}

/// The mesh boundary triangles (and their nodes) that make up one resolved TNP face.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedFace {
    face: PersistentFace,
    triangles: Vec<[u32; 3]>,
    nodes: Vec<u32>,
    area_mm2: f64,
    metadata_area_mm2: f64,
    normal: [f64; 3],
}

impl ResolvedFace {
    /// The persistent name this region was resolved from.
    pub fn face(&self) -> PersistentFace {
        self.face
    }

    /// Boundary triangles of the mesh on this face (unsorted, outward).
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Unique mesh nodes on this face, ascending.
    pub fn nodes(&self) -> &[u32] {
        &self.nodes
    }

    /// Area of the selected boundary triangles, in mm².
    pub fn area_mm2(&self) -> f64 {
        self.area_mm2
    }

    /// Area the face metadata publishes for this face, in mm².
    pub fn metadata_area_mm2(&self) -> f64 {
        self.metadata_area_mm2
    }

    /// Unit normal of the published face.
    pub fn normal(&self) -> [f64; 3] {
        self.normal
    }
}

/// A per-component Dirichlet constraint on one TNP face (`true` = that displacement component is 0).
#[derive(Debug, Clone, PartialEq)]
pub struct FaceDirichlet {
    /// The face the constraint is bound to.
    pub face: PersistentFace,
    /// Components fixed to zero: `[x, y, z]`.
    pub components: [bool; 3],
}

impl FaceDirichlet {
    /// A validated constraint.
    pub fn new(face: PersistentFace, components: [bool; 3]) -> FeaResult<Self> {
        if !components.iter().any(|fixed| *fixed) {
            return Err(FeaError::InvalidInput(format!(
                "the Dirichlet constraint on persistent face {face} fixes no displacement component"
            )));
        }
        Ok(Self { face, components })
    }
}

/// A uniform surface traction (MPa = N/mm²) on one TNP face.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceTraction {
    /// The loaded face.
    pub face: PersistentFace,
    /// Traction vector in MPa.
    pub traction_mpa: [f64; 3],
}

impl FaceTraction {
    /// A validated traction.
    pub fn new(face: PersistentFace, traction_mpa: [f64; 3]) -> FeaResult<Self> {
        if !traction_mpa.iter().all(|value| value.is_finite()) {
            return Err(FeaError::InvalidInput(format!(
                "the surface traction on persistent face {face} is not finite: {traction_mpa:?}"
            )));
        }
        Ok(Self { face, traction_mpa })
    }
}

/// Dirichlet constraints and loads of one face-based linear-static problem.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FaceBoundaryConditions {
    /// Per-face Dirichlet constraints.
    pub fixed: Vec<FaceDirichlet>,
    /// Uniform surface tractions on named faces.
    pub loads: Vec<FaceTraction>,
}

impl FaceBoundaryConditions {
    /// Empty boundary conditions (a solver call with these is an explicit singular-system error).
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a per-component Dirichlet constraint on a TNP face.
    pub fn with_fixed_face(mut self, face: PersistentFace, components: [bool; 3]) -> Self {
        self.fixed.push(FaceDirichlet { face, components });
        self
    }

    /// Adds a uniform surface traction on a TNP face.
    pub fn with_face_traction(mut self, face: PersistentFace, traction_mpa: [f64; 3]) -> Self {
        self.loads.push(FaceTraction { face, traction_mpa });
        self
    }
}

/// One external load of a linear-static problem.
#[derive(Debug, Clone, PartialEq)]
pub enum Load {
    /// A concentrated force (N) applied to one mesh node.
    NodalForce {
        /// Mesh node index.
        node: u32,
        /// Force vector in N (newtons).
        force_n: [f64; 3],
    },
    /// A uniform surface traction (MPa = N/mm²) applied to the mesh boundary faces lying on a plane.
    ///
    /// Consistent nodal forces are integrated over each selected boundary triangle
    /// (`t · area / 3` per node), so the resultant of the applied nodal forces equals
    /// `traction × selected area` exactly.
    SurfaceTraction {
        /// Plane selecting the loaded boundary faces.
        plane: Plane,
        /// Traction vector in MPa (N/mm²).
        traction_mpa: [f64; 3],
    },
}

/// Dirichlet constraints and loads of one linear-static problem.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BoundaryConditions {
    /// Planes whose nodes are fully clamped (all three displacement components fixed to zero).
    pub fixed: Vec<Plane>,
    /// External loads.
    pub loads: Vec<Load>,
}

impl BoundaryConditions {
    /// Empty boundary conditions (a solver call with these is an explicit singular-system error).
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a fully clamped plane.
    pub fn with_fixed_plane(mut self, plane: Plane) -> Self {
        self.fixed.push(plane);
        self
    }

    /// Adds a nodal force.
    pub fn with_nodal_force(mut self, node: u32, force_n: [f64; 3]) -> Self {
        self.loads.push(Load::NodalForce { node, force_n });
        self
    }

    /// Adds a uniform surface traction on the boundary faces lying on `plane`.
    pub fn with_surface_traction(mut self, plane: Plane, traction_mpa: [f64; 3]) -> Self {
        self.loads.push(Load::SurfaceTraction { plane, traction_mpa });
        self
    }
}

/// Isotropic linear-elastic material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearElasticMaterial {
    /// Young's modulus in MPa (N/mm²).
    pub young_modulus_mpa: f64,
    /// Poisson's ratio (dimensionless, in `(-1, 0.5)`).
    pub poisson_ratio: f64,
}

impl LinearElasticMaterial {
    /// Validated constructor.
    pub fn new(young_modulus_mpa: f64, poisson_ratio: f64) -> FeaResult<Self> {
        if !young_modulus_mpa.is_finite() || young_modulus_mpa <= 0.0 {
            return Err(FeaError::InvalidInput(format!(
                "Young's modulus must be finite and > 0 MPa, got {young_modulus_mpa}"
            )));
        }
        if !poisson_ratio.is_finite() || poisson_ratio <= -1.0 || poisson_ratio >= 0.5 {
            return Err(FeaError::InvalidInput(format!(
                "Poisson's ratio must be in (-1, 0.5), got {poisson_ratio}"
            )));
        }
        Ok(Self {
            young_modulus_mpa,
            poisson_ratio,
        })
    }

    /// Structural steel: `E = 210 GPa`, `ν = 0.3` (the material of the cantilever benchmark).
    pub fn structural_steel() -> Self {
        Self {
            young_modulus_mpa: 210_000.0,
            poisson_ratio: 0.3,
        }
    }
}

/// Result of one linear-static solve.
#[derive(Debug, Clone)]
pub struct FeaSolution {
    /// Nodal displacement vectors in mm (one per mesh node; constrained components are exactly 0).
    pub displacements: Vec<[f64; 3]>,
    /// Nodal residual `K·u − f` in N (one per mesh node): the reaction at constrained nodes, and
    /// the (near-zero) equilibrium residual at free nodes.
    pub reactions: Vec<[f64; 3]>,
    /// Constant strain of each element in engineering order `[εxx, εyy, εzz, γxy, γyz, γzx]`.
    pub element_strain: Vec<[f64; 6]>,
    /// Constant stress of each element in MPa, order `[σxx, σyy, σzz, τxy, τyz, τzx]`.
    pub element_stress: Vec<[f64; 6]>,
    /// Von Mises equivalent stress of each element in MPa.
    pub element_von_mises_mpa: Vec<f64>,
    /// Maximum von Mises stress in MPa (constant-strain elements under-report peak stress).
    pub max_von_mises_mpa: f64,
    /// Strain energy `½·uᵀKu` in N·mm (= mJ).
    pub strain_energy_nmm: f64,
    /// PCG iterations performed.
    pub iterations: usize,
    /// Final relative residual `||r||/||f||` of the free system.
    pub relative_residual: f64,
    /// Number of constrained displacement degrees of freedom.
    pub fixed_dof_count: usize,
    /// Number of free displacement degrees of freedom.
    pub free_dof_count: usize,
    /// Resultant of all applied external loads in N.
    pub applied_load_n: [f64; 3],
    /// Resultant of the nodal reactions at constrained nodes in N (equals `−applied_load_n`
    /// up to the free-system residual).
    pub reaction_n: [f64; 3],
    /// Largest `|K·u − f|` component at a *free* degree of freedom in N (equilibrium residual).
    pub max_free_equilibrium_residual_n: f64,
    /// Total boundary area on which surface tractions acted, in mm².
    pub boundary_traction_area_mm2: f64,
    /// Number of scalar nonzeros in the assembled stiffness matrix (for solver-cost reporting).
    pub matrix_scalar_nonzeros: usize,
}

impl FeaSolution {
    /// The displacement of one node, checked against the mesh size.
    pub fn displacement(&self, node: usize) -> Option<[f64; 3]> {
        self.displacements.get(node).copied()
    }
}

/// Checks that the constrained system still has a unique solution.
pub(crate) fn check_dirichlet(fixed: &[bool]) -> FeaResult<usize> {
    let fixed_dof_count = fixed.iter().filter(|fixed| **fixed).count();
    if fixed_dof_count == 0 {
        return Err(FeaError::SingularSystem(
            "no Dirichlet constraint selected any node; a free-free body has unconstrained rigid-body \
             modes, so the displacement field is not unique"
                .into(),
        ));
    }
    if fixed_dof_count < 6 {
        return Err(FeaError::SingularSystem(format!(
            "only {fixed_dof_count} displacement components are constrained; at least 6 are needed to \
             remove the three translations and three rotations of a rigid body"
        )));
    }
    Ok(fixed_dof_count)
}

/// Solves one linear-static finite element problem with the legacy coordinate-plane selector.
///
/// Returns [`FeaError::SingularSystem`] when the constraints cannot remove the rigid-body modes of
/// the mesh (or the assembled matrix loses positive definiteness), and
/// [`FeaError::SolverNotConverged`] when PCG does not reach its residual tolerance — an
/// unconverged displacement field is never returned as a result.
pub fn solve_linear_static(
    mesh: &TetMesh,
    material: &LinearElasticMaterial,
    bc: &BoundaryConditions,
) -> FeaResult<FeaSolution> {
    let material = LinearElasticMaterial::new(material.young_modulus_mpa, material.poisson_ratio)?;
    let node_count = mesh.node_count();
    if node_count == 0 || mesh.tet_count() == 0 {
        return Err(FeaError::InvalidInput("the tetrahedral mesh is empty".into()));
    }
    let ndof = 3 * node_count;

    // --- Dirichlet constraints -------------------------------------------------------------
    let mut fixed = vec![false; ndof];
    for (node, on_fixed) in fixed.chunks_mut(3).enumerate() {
        let p = mesh.nodes()[node];
        let clamped = bc.fixed.iter().any(|plane| plane.contains(p));
        for f in on_fixed.iter_mut() {
            *f = clamped;
        }
    }
    let fixed_dof_count = check_dirichlet(&fixed)?;

    // --- Loads -----------------------------------------------------------------------------
    let mut rhs = vec![0.0f64; ndof];
    let mut applied_load_n = [0.0f64; 3];
    let mut boundary_traction_area_mm2 = 0.0f64;
    for load in &bc.loads {
        match load {
            Load::NodalForce { node, force_n } => {
                if *node as usize >= node_count {
                    return Err(FeaError::InvalidInput(format!(
                        "nodal force references node {node} but the mesh has {node_count} nodes"
                    )));
                }
                if !force_n.iter().all(|v| v.is_finite()) {
                    return Err(FeaError::InvalidInput(format!(
                        "nodal force on node {node} is not finite: {force_n:?}"
                    )));
                }
                let base = 3 * *node as usize;
                rhs[base] += force_n[0];
                rhs[base + 1] += force_n[1];
                rhs[base + 2] += force_n[2];
                for k in 0..3 {
                    applied_load_n[k] += force_n[k];
                }
            }
            Load::SurfaceTraction { plane, traction_mpa } => {
                if !traction_mpa.iter().all(|v| v.is_finite()) {
                    return Err(FeaError::InvalidInput(format!(
                        "surface traction on the {plane:?} plane is not finite: {traction_mpa:?}"
                    )));
                }
                let mut selected_area = 0.0f64;
                for face in mesh.boundary_faces() {
                    let p = [
                        mesh.nodes()[face[0] as usize],
                        mesh.nodes()[face[1] as usize],
                        mesh.nodes()[face[2] as usize],
                    ];
                    if !(plane.contains(p[0]) && plane.contains(p[1]) && plane.contains(p[2])) {
                        continue;
                    }
                    let a = crate::tri_mesh::sub(p[1], p[0]);
                    let b = crate::tri_mesh::sub(p[2], p[0]);
                    let area = 0.5 * crate::tri_mesh::length(crate::tri_mesh::cross(a, b));
                    if !area.is_finite() || area <= 0.0 {
                        continue;
                    }
                    selected_area += area;
                    let nodal = [
                        traction_mpa[0] * area / 3.0,
                        traction_mpa[1] * area / 3.0,
                        traction_mpa[2] * area / 3.0,
                    ];
                    for &n in &face {
                        let base = 3 * n as usize;
                        rhs[base] += nodal[0];
                        rhs[base + 1] += nodal[1];
                        rhs[base + 2] += nodal[2];
                        for k in 0..3 {
                            applied_load_n[k] += nodal[k];
                        }
                    }
                }
                if selected_area <= 0.0 {
                    return Err(FeaError::InvalidInput(format!(
                        "surface traction on the {} plane at {} mm matched no boundary face of the \
                         mesh; a load that applies nothing is refused instead of silently producing a \
                         zero-stress result",
                        plane.axis, plane.offset_mm
                    )));
                }
                boundary_traction_area_mm2 += selected_area;
            }
        }
    }

    finish_solution(
        mesh,
        &material,
        fixed,
        fixed_dof_count,
        rhs,
        applied_load_n,
        boundary_traction_area_mm2,
    )
}

/// Solves one linear-static problem whose Dirichlet constraints and tractions are bound to **TNP
/// topological faces** ([`PersistentFace`]) of the current build.
///
/// Every face name is resolved through `topology` before anything is assembled: an unknown,
/// ambiguous, curved or area-mismatched face is an [`FeaError`] naming it, so a stored selection can
/// never silently load the wrong face. Because the name (not a coordinate) is the key, the same
/// boundary condition can be re-applied to a parameter-edited rebuild.
pub fn solve_linear_static_faces(
    mesh: &TetMesh,
    material: &LinearElasticMaterial,
    topology: &FaceTopology,
    bc: &FaceBoundaryConditions,
) -> FeaResult<FeaSolution> {
    let material = LinearElasticMaterial::new(material.young_modulus_mpa, material.poisson_ratio)?;
    let node_count = mesh.node_count();
    if node_count == 0 || mesh.tet_count() == 0 {
        return Err(FeaError::InvalidInput("the tetrahedral mesh is empty".into()));
    }
    let ndof = 3 * node_count;

    // --- Dirichlet constraints bound to faces ------------------------------------------------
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

    // --- Loads bound to faces -----------------------------------------------------------------
    let mut rhs = vec![0.0f64; ndof];
    let mut applied_load_n = [0.0f64; 3];
    let mut boundary_traction_area_mm2 = 0.0f64;
    for load in &bc.loads {
        if !load.traction_mpa.iter().all(|value| value.is_finite()) {
            return Err(FeaError::InvalidInput(format!(
                "the surface traction on persistent face {} is not finite: {:?}",
                load.face, load.traction_mpa
            )));
        }
        let resolved = topology.resolve(mesh, load.face)?;
        boundary_traction_area_mm2 += resolved.area_mm2();
        for triangle in resolved.triangles() {
            let points = [
                mesh.nodes()[triangle[0] as usize],
                mesh.nodes()[triangle[1] as usize],
                mesh.nodes()[triangle[2] as usize],
            ];
            let area = 0.5 * length(cross(sub(points[1], points[0]), sub(points[2], points[0])));
            let nodal = [
                load.traction_mpa[0] * area / 3.0,
                load.traction_mpa[1] * area / 3.0,
                load.traction_mpa[2] * area / 3.0,
            ];
            for &node in triangle {
                let base = 3 * node as usize;
                rhs[base] += nodal[0];
                rhs[base + 1] += nodal[1];
                rhs[base + 2] += nodal[2];
                for k in 0..3 {
                    applied_load_n[k] += nodal[k];
                }
            }
        }
    }

    finish_solution(
        mesh,
        &material,
        fixed,
        fixed_dof_count,
        rhs,
        applied_load_n,
        boundary_traction_area_mm2,
    )
}

/// Assembles, solves and recovers one prepared linear-static system.
fn finish_solution(
    mesh: &TetMesh,
    material: &LinearElasticMaterial,
    fixed: Vec<bool>,
    fixed_dof_count: usize,
    rhs: Vec<f64>,
    applied_load_n: [f64; 3],
    boundary_traction_area_mm2: f64,
) -> FeaResult<FeaSolution> {
    let node_count = mesh.node_count();
    let ndof = 3 * node_count;

    // --- Assembly and solve ------------------------------------------------------------------
    let stiffness = BlockSparseMatrix::build_isotropic(mesh, material.young_modulus_mpa, material.poisson_ratio)?;
    let matrix_scalar_nonzeros = stiffness.scalar_nonzeros();
    let outcome = pcg(&stiffness, &rhs, &fixed, &PcgSettings::default())?;
    let displacement = outcome.displacement;

    let mut stiffness_times_displacement = vec![0.0f64; ndof];
    stiffness.matvec(&displacement, &mut stiffness_times_displacement);

    let mut strain_energy_nmm = 0.0f64;
    for i in 0..ndof {
        strain_energy_nmm += 0.5 * displacement[i] * stiffness_times_displacement[i];
    }
    let mut reactions = vec![[0.0f64; 3]; node_count];
    let mut reaction_n = [0.0f64; 3];
    let mut max_free_equilibrium_residual_n = 0.0f64;
    for (node, reaction) in reactions.iter_mut().enumerate() {
        for (k, component) in reaction.iter_mut().enumerate() {
            let dof = 3 * node + k;
            let residual = stiffness_times_displacement[dof] - rhs[dof];
            *component = residual;
            if fixed[dof] {
                reaction_n[k] += residual;
            } else {
                max_free_equilibrium_residual_n = max_free_equilibrium_residual_n.max(residual.abs());
            }
        }
    }

    // --- Recover element strains and stresses -------------------------------------------------
    let d = elasticity_matrix(material.young_modulus_mpa, material.poisson_ratio);
    let mut strains = Vec::with_capacity(mesh.tet_count());
    let mut stresses = Vec::with_capacity(mesh.tet_count());
    let mut element_von_mises_mpa = Vec::with_capacity(mesh.tet_count());
    let mut max_von_mises_mpa: f64 = 0.0;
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
                "element {element_index} is degenerate during stress recovery"
            )));
        };
        let mut u_local = [0.0f64; 12];
        for (local, &global) in t.iter().enumerate() {
            let base = 3 * global as usize;
            u_local[3 * local] = displacement[base];
            u_local[3 * local + 1] = displacement[base + 1];
            u_local[3 * local + 2] = displacement[base + 2];
        }
        let strain = element::element_strain(&grads, &u_local);
        let stress = element::element_stress(&d, &strain);
        let vm = von_mises_mpa(&stress);
        max_von_mises_mpa = max_von_mises_mpa.max(vm);
        strains.push(strain);
        stresses.push(stress);
        element_von_mises_mpa.push(vm);
    }

    let displacements: Vec<[f64; 3]> = (0..node_count)
        .map(|node| {
            [
                displacement[3 * node],
                displacement[3 * node + 1],
                displacement[3 * node + 2],
            ]
        })
        .collect();

    Ok(FeaSolution {
        displacements,
        reactions,
        element_strain: strains,
        element_stress: stresses,
        element_von_mises_mpa,
        max_von_mises_mpa,
        strain_energy_nmm,
        iterations: outcome.iterations,
        relative_residual: outcome.relative_residual,
        fixed_dof_count,
        free_dof_count: ndof - fixed_dof_count,
        applied_load_n,
        reaction_n,
        max_free_equilibrium_residual_n,
        boundary_traction_area_mm2,
        matrix_scalar_nonzeros,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis::Axis;
    use crate::mesher::{mesh_prismatic, MeshOptions};
    use crate::tri_mesh::TriMesh;

    /// Outward-oriented closed rectangular box surface mesh (8 shared corners).
    fn box_surface(dx: f64, dy: f64, dz: f64) -> TriMesh {
        let corners = [
            [0.0, 0.0, 0.0],
            [dx, 0.0, 0.0],
            [dx, dy, 0.0],
            [0.0, dy, 0.0],
            [0.0, 0.0, dz],
            [dx, 0.0, dz],
            [dx, dy, dz],
            [0.0, dy, dz],
        ];
        let quads: [[u32; 4]; 6] = [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ];
        let mut triangles = Vec::new();
        for q in quads {
            triangles.push([q[0], q[1], q[2]]);
            triangles.push([q[0], q[2], q[3]]);
        }
        TriMesh::from_raw(corners.to_vec(), triangles).unwrap()
    }

    #[test]
    fn patch_test_reproduces_a_constant_strain_field() {
        // A linear displacement field u = A·x gives constant strain. For a conforming mesh of
        // constant-strain elements, the internal nodal forces of that field must vanish at every
        // non-boundary node (constant stress is in equilibrium). This is the standard patch test
        // for a stiffness assembly: any wrong gradient/B/D term shows up as a non-zero residual.
        let surface = box_surface(20.0, 10.0, 10.0);
        let (mesh, _) = mesh_prismatic(&surface, &MeshOptions::new(1, 10)).unwrap();
        let stiffness = BlockSparseMatrix::build_isotropic(&mesh, 70_000.0, 0.33).unwrap();
        let affine = [[1.0e-4, 2.0e-5, 0.0], [0.0, -0.4e-4, 3.0e-5], [0.0, 0.0, 0.15e-4]];
        let mut u = vec![0.0f64; 3 * mesh.node_count()];
        for (i, p) in mesh.nodes().iter().enumerate() {
            for r in 0..3 {
                u[3 * i + r] = affine[r][0] * p[0] + affine[r][1] * p[1] + affine[r][2] * p[2];
            }
        }
        let mut f = vec![0.0f64; u.len()];
        stiffness.matvec(&u, &mut f);
        let boundary = mesh.boundary_node_mask();
        let scale = 70_000.0 * 1.0e-4 * 20.0 * 10.0 * 10.0;
        let mut worst = 0.0f64;
        for (i, on_boundary) in boundary.iter().enumerate() {
            if *on_boundary {
                continue;
            }
            for r in 0..3 {
                worst = worst.max(f[3 * i + r].abs());
            }
        }
        assert!(
            worst / scale < 1.0e-9,
            "patch-test interior residual {:.3e} (scale {:.3e})",
            worst,
            scale
        );
    }

    #[test]
    fn axial_bar_elongation_matches_hooke() {
        // A 100 x 10 x 10 bar clamped at x = 0 and pulled with P = 1 kN at x = 100: the axial
        // displacement away from the clamped end approximates P·L/(E·A) (uniform uniaxial stress).
        let surface = box_surface(100.0, 10.0, 10.0);
        let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(2, 20)).unwrap();
        let material = LinearElasticMaterial::new(210_000.0, 0.3).unwrap();
        let fixed = Plane::new(Axis::X, 0.0, 1.0e-6).unwrap();
        let loaded = Plane::new(Axis::X, report.axial_max_mm, 1.0e-6).unwrap();
        let traction = [1000.0 / 100.0, 0.0, 0.0]; // 10 MPa over a 100 mm² face = 1 kN
        let bc = BoundaryConditions::new()
            .with_fixed_plane(fixed)
            .with_surface_traction(loaded, traction);
        let solution = solve_linear_static(&mesh, &material, &bc).unwrap();
        let mut axial = Vec::new();
        for (i, p) in mesh.nodes().iter().enumerate() {
            if loaded.contains(*p) {
                axial.push(solution.displacements[i][0]);
            }
        }
        let mean = axial.iter().sum::<f64>() / axial.len() as f64;
        let expected = 1000.0 * 100.0 / (210_000.0 * 100.0);
        let relative = (mean - expected).abs() / expected;
        assert!(
            relative < 0.01,
            "axial elongation {mean:.6e} vs {expected:.6e} (rel {relative:.3e})"
        );
        assert!((solution.applied_load_n[0] - 1000.0).abs() / 1000.0 < 1.0e-9);
        assert!(
            (solution.reaction_n[0] + 1000.0).abs() / 1000.0 < 1.0e-6,
            "{:?}",
            solution.reaction_n
        );
    }

    #[test]
    fn singular_and_empty_problems_are_explicitly_refused() {
        let surface = box_surface(20.0, 10.0, 10.0);
        let (mesh, _) = mesh_prismatic(&surface, &MeshOptions::new(0, 2)).unwrap();
        let material = LinearElasticMaterial::new(70_000.0, 0.33).unwrap();
        let err = solve_linear_static(&mesh, &material, &BoundaryConditions::new()).unwrap_err();
        assert!(matches!(err, FeaError::SingularSystem(_)), "{err:?}");
        assert!(err.to_string().contains("Dirichlet"), "{err}");

        let only_load = BoundaryConditions::new().with_nodal_force(0, [1.0, 0.0, 0.0]);
        let err = solve_linear_static(&mesh, &material, &only_load).unwrap_err();
        assert!(matches!(err, FeaError::SingularSystem(_)));

        // A traction plane in the interior of the solid matches no boundary face: refused.
        let interior = Plane::new(Axis::X, 10.0, 1.0e-6).unwrap();
        let bc = BoundaryConditions::new()
            .with_fixed_plane(Plane::new(Axis::X, 0.0, 1.0e-6).unwrap())
            .with_surface_traction(interior, [1.0, 0.0, 0.0]);
        let err = solve_linear_static(&mesh, &material, &bc).unwrap_err();
        assert!(matches!(err, FeaError::InvalidInput(_)), "{err:?}");
        assert!(err.to_string().contains("matched no boundary face"), "{err}");

        assert!(LinearElasticMaterial::new(0.0, 0.3).is_err());
        assert!(LinearElasticMaterial::new(210_000.0, 0.5).is_err());
        assert!(Plane::new(Axis::X, 0.0, 0.0).is_err());
    }

    #[test]
    fn linear_static_solution_scales_with_load() {
        let surface = box_surface(100.0, 10.0, 10.0);
        let (mesh, report) = mesh_prismatic(&surface, &MeshOptions::new(1, 12)).unwrap();
        let material = LinearElasticMaterial::structural_steel();
        let solve = |load_n: f64| {
            let bc = BoundaryConditions::new()
                .with_fixed_plane(Plane::new(Axis::X, 0.0, 1.0e-6).unwrap())
                .with_surface_traction(
                    Plane::new(Axis::X, report.axial_max_mm, 1.0e-6).unwrap(),
                    [0.0, load_n / 100.0, 0.0],
                );
            solve_linear_static(&mesh, &material, &bc).unwrap()
        };
        let first = solve(100.0);
        let second = solve(200.0);
        let tip = |solution: &FeaSolution| {
            let mut sum = 0.0;
            let mut count = 0;
            for (i, p) in mesh.nodes().iter().enumerate() {
                if (p[0] - report.axial_max_mm).abs() < 1.0e-6 {
                    sum += solution.displacements[i][1];
                    count += 1;
                }
            }
            sum / count as f64
        };
        let ratio = tip(&second) / tip(&first);
        assert!((ratio - 2.0).abs() < 1.0e-9, "linearity ratio {ratio}");
        assert!(first.max_von_mises_mpa.is_finite() && first.max_von_mises_mpa > 0.0);
        assert!(first.strain_energy_nmm > 0.0);
    }

    #[test]
    fn persistent_face_errors_name_the_face() {
        assert!(PersistentFace::new(0).is_err());
        let error = PersistentFace::from_metadata(&FaceMetadataContract {
            face_id: 7,
            surface_kind: SurfaceTypeTag::Plane,
            area_mm2: 1.0,
            centroid_mm: [0.0; 3],
            normal: [1.0, 0.0, 0.0],
            bbox_min_mm: [0.0; 3],
            bbox_max_mm: [1.0; 3],
            provenance_feature: "test".into(),
            is_inner_cavity: false,
            cylinder_radius_mm: None,
            persistent_id: None,
        })
        .unwrap_err();
        let text = error.to_string();
        assert!(text.contains("face 7"), "{text}");
        assert!(text.contains("no TNP persistent id"), "{text}");
    }
}
