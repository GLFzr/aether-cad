//! AETHER-CAD Frozen Cross-Crate Contracts (Wave 0 Interface Freeze)
//! Shared data structures and traits across all industrial kernel, compiler, CAE, render, MCP, and GUI crates.

use serde::{Deserialize, Serialize};

// Contract v3 addenda (WP0.1): D7.7 revision, D10 clarification, new D17. Additive only — the
// D1–D16 items above/below keep their v2 meaning. See `docs/evidence/T15.0b_contract.md` §
// "Contract v3" for the normative prose and `tests/contract_v3.rs` for the pinned tests.
pub mod contract_v3;

pub use contract_v3::diagnostics::KernelReadOnlyDiagnostics;
pub use contract_v3::edge_parallel::{evaluate_edge_parallel, EdgeParallelContractError, EdgeStraightness};
pub use contract_v3::honesty::{
    step_file_schema, AccuracyContract, AccuracyKind, AccuracyUnit, HonestyViolation, RepresentationHonesty,
    RepresentationKind, StepSchema, REPRESENTATION_HONESTY_FIELDS, SNAPSHOT_HONESTY_FIELD,
};

// ============================================================================
// 1. Source Span & Physical Units Contracts
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SourceSpanContract {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhysicalUnit {
    Millimeter,
    Centimeter,
    Meter,
    Inch,
    Degree,
    Radian,
    Newton,
    MegaPascal,
    Dimensionless,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiParameterContract {
    pub name: String,
    pub group: String,
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: PhysicalUnit,
    pub tolerance_upper: Option<f64>,
    pub tolerance_lower: Option<f64>,
    pub literal_span: SourceSpanContract,
    pub mutability_kind: ParamMutabilityKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamMutabilityKind {
    DirectLiteral,
    SingleParamRef,
    CompoundExpression,
}

// ============================================================================
// 2. Zero-TNP Spatial Semantic Selector Contracts
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TopologyDomain {
    Faces,
    Edges,
    Vertices,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceTypeTag {
    Any,
    Plane,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    NurbsFreeform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeConvexityTag {
    Any,
    Convex,
    Concave,
    SmoothTangent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SemanticPredicateContract {
    NormalParallel {
        dir: [f64; 3],
        angle_tol_deg: f64,
        bidirectional: bool,
    },
    AxisExtreme {
        axis: [f64; 3],
        top_k: usize,
    },
    WithinSphere {
        center: [f64; 3],
        radius_mm: f64,
    },
    SurfaceKind(SurfaceTypeTag),
    EdgeConvexity(EdgeConvexityTag),
    EdgeParallel {
        axis: [f64; 3],
        angle_tol_deg: f64,
    },
    FromFeature {
        feature_name: String,
    },
    AdjacentToFaces(Box<SemanticSelectorContract>),
    AreaRange {
        min_mm2: f64,
        max_mm2: f64,
    },
    And(Vec<SemanticPredicateContract>),
    Or(Vec<SemanticPredicateContract>),
    Not(Box<SemanticPredicateContract>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticSelectorContract {
    pub domain: TopologyDomain,
    pub predicate: SemanticPredicateContract,
}

// ============================================================================
// 3. Topology Descriptors & Zero-Copy Binary Mesh Protocol
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaceMetadataContract {
    pub face_id: u32,
    pub surface_kind: SurfaceTypeTag,
    pub area_mm2: f64,
    pub centroid_mm: [f64; 3],
    pub normal: [f64; 3],
    pub bbox_min_mm: [f64; 3],
    pub bbox_max_mm: [f64; 3],
    pub provenance_feature: String,
    pub is_inner_cavity: bool,
    pub cylinder_radius_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeMetadataContract {
    pub edge_id: u32,
    pub length_mm: f64,
    pub midpoint_mm: [f64; 3],
    pub tangent: [f64; 3],
    pub dihedral_angle_deg: f64,
    pub convexity: EdgeConvexityTag,
    pub adjacent_face_ids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TessellatedSolidContract {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub dist_to_intersection: Vec<f32>,
    pub indices: Vec<u32>,
    pub triangle_face_ids: Vec<u32>,
    pub edge_polylines: Vec<f32>,
}

/// Mass properties and topology status of one solid handle.
///
/// Returned by [`GeometryKernelTrait::solid_metrics`]. The values are authoritative for the
/// backend that owns the handle (contract D16 #16) — metrics are never blended across backends.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolidMetricsContract {
    /// Enclosed volume in mm³ (mass = volume at unit density).
    pub volume_mm3: f64,
    /// Total surface area in mm², inner cavities included.
    pub surface_area_mm2: f64,
    /// Volume centroid in mm.
    pub centroid_mm: [f64; 3],
    /// Lower corner of the (tolerance-inflated) bounding box, in mm.
    pub bbox_min_mm: [f64; 3],
    /// Upper corner of the (tolerance-inflated) bounding box, in mm.
    pub bbox_max_mm: [f64; 3],
    /// Second moment of mass about the **world origin** at **unit density** (`mass = volume_mm3`,
    /// so the values carry mm⁵); element `[row][col]` is `I_row,col` and the tensor is symmetric.
    /// The parallel-axis term is already included, so a translated body gets a larger tensor
    /// (contract D5).
    ///
    /// `None` means *this backend does not provide inertia* (the analytic kernel is always
    /// `None`). **Never substitute an all-zero matrix for `None`** — downstream code would read
    /// "zero inertia" instead of "unknown" (contract D5).
    pub inertia_world_origin_unit_density: Option<[[f64; 3]; 3]>,
    /// Single-shell closed proxy: true when the body's faces sew into **exactly one** closed
    /// shell. Multi-shell bodies (a hollow part with an inner cavity) report `false` even when
    /// they are watertight — a known false negative. This is not a complete watertightness
    /// definition; the authoritative gate is the STEP export round-trip (contract D6).
    pub is_watertight: bool,
}

// ============================================================================
// 4. 4D Constructive Timeline Snapshot Contracts
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstructiveOpKind {
    Sketch2D,
    Extrude,
    Revolve,
    LoftClassA,
    SweepG2,
    BooleanUnion,
    BooleanSubtract,
    BooleanIntersect,
    Fillet,
    Chamfer,
    ShellHollow,
    CircularPattern,
    LinearPattern,
    SdfGyroidLattice,
    SheetMetalFlange,
    TubeRouteYbc,
    /// A rigid or uniform transform step — `translate` / `rotate` / `scale` (Contract v3.2,
    /// D11 #21/#22). The concrete operator is carried by the snapshot's `feature_name`.
    Transform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfHealingWarningContract {
    pub feature_name: String,
    pub requested_value_mm: f64,
    pub fallback_value_mm: f64,
    pub reason: String,
    pub offending_edge_ids: Vec<u32>,
    pub suggested_code_patch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstructiveStepSnapshot {
    pub step_index: usize,
    pub feature_name: String,
    pub op_kind: ConstructiveOpKind,
    pub source_span: SourceSpanContract,
    pub volume_before_mm3: f64,
    pub volume_after_mm3: f64,
    pub volume_delta_mm3: f64,
    pub surface_area_mm2: f64,
    pub center_of_mass_mm: [f64; 3],
    pub bbox_min_mm: [f64; 3],
    pub bbox_max_mm: [f64; 3],
    pub is_watertight: bool,
    pub execution_time_ms: f64,
    pub main_solid_mesh: TessellatedSolidContract,
    pub ghost_tool_mesh: Option<TessellatedSolidContract>,
    pub faces: Vec<FaceMetadataContract>,
    pub edges: Vec<EdgeMetadataContract>,
    pub healing_warning: Option<SelfHealingWarningContract>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialAnchorContract {
    pub anchor_id: String,
    pub target_feature_name: String,
    pub picked_face_ids: Vec<u32>,
    pub picked_edge_ids: Vec<u32>,
    pub brush_stroke_world_pts: Vec<[f64; 3]>,
    pub local_normal: [f64; 3],
    pub inferred_semantic_selector: String,
    pub user_prompt_note: String,
}

// ============================================================================
// 5. Core Kernel Trait & Deterministic Mock Implementation
// ============================================================================

pub trait GeometryKernelTrait: Send + Sync {
    fn create_box(&self, dx: f64, dy: f64, dz: f64, feature_tag: &str) -> Result<u64, String>;
    fn create_cylinder(
        &self,
        radius: f64,
        height: f64,
        center: [f64; 3],
        axis: [f64; 3],
        feature_tag: &str,
    ) -> Result<u64, String>;
    fn extrude_polygon(
        &self,
        pts_2d: &[[f64; 2]],
        plane_origin: [f64; 3],
        plane_normal: [f64; 3],
        distance: f64,
        draft_deg: f64,
        feature_tag: &str,
    ) -> Result<u64, String>;
    fn boolean_op(
        &self,
        base_handle: u64,
        tool_handle: u64,
        op: ConstructiveOpKind,
        feature_tag: &str,
    ) -> Result<u64, String>;
    fn apply_fillet(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        radius_mm: f64,
        feature_tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String>;
    fn apply_chamfer(
        &self,
        base_handle: u64,
        selector: &SemanticSelectorContract,
        distance_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String> {
        let _ = (selector, distance_mm, feature_tag);
        Ok(base_handle)
    }
    fn revolve_profile(
        &self,
        _profile_rz: &[[f64; 2]],
        _axis_origin: [f64; 3],
        _axis_dir: [f64; 3],
        _angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("revolve_profile not implemented for this kernel".into())
    }
    fn sweep_profile(
        &self,
        _profile_2d: &[[f64; 2]],
        _path_3d: &[[f64; 3]],
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("sweep_profile not implemented for this kernel".into())
    }
    fn loft_sections(&self, _sections: &[Vec<[f64; 3]>], _feature_tag: &str) -> Result<u64, String> {
        Err("loft_sections not implemented for this kernel".into())
    }
    fn mirror_solid(
        &self,
        base_handle: u64,
        _plane_origin: [f64; 3],
        _plane_normal: [f64; 3],
        _merge_union: bool,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Ok(base_handle)
    }
    fn translate_solid(&self, base_handle: u64, _delta: [f64; 3], _feature_tag: &str) -> Result<u64, String> {
        Ok(base_handle)
    }

    /// Rotates `h` about the given axis through the **world origin** by `angle_deg` **degrees**
    /// (right-hand rule), returning a *new* handle (contract v3.2, D11 #21).
    ///
    /// `axis` must be a finite, non-zero direction; the implementation normalises it. The source
    /// handle stays valid and keeps its topology ids.
    ///
    /// The default is an explicit `Err`: a backend that cannot rotate must refuse rather than
    /// return the untransformed handle — a silent no-op would be a LIE (contract D17 #5).
    fn rotate_solid(
        &self,
        _base_handle: u64,
        _axis: [f64; 3],
        _angle_deg: f64,
        _feature_tag: &str,
    ) -> Result<u64, String> {
        Err("rotate_solid: unsupported by this kernel (contract v3.2 D11 #21)".into())
    }

    /// Uniformly scales `h` about the **world origin** by `factor` (dimensionless, `> 0`),
    /// returning a *new* handle (contract v3.2, D11 #22).
    ///
    /// The bbox scales by `factor` (component-wise, including the min corner), volume and mass by
    /// `factor^3`, surface area by `factor^2`; density is unchanged. The source handle stays valid.
    ///
    /// The default is an explicit `Err` for the same honesty reason as [`Self::rotate_solid`].
    fn scale_solid(&self, _base_handle: u64, _factor: f64, _feature_tag: &str) -> Result<u64, String> {
        Err("scale_solid: unsupported by this kernel (contract v3.2 D11 #22)".into())
    }
    fn apply_shell(
        &self,
        base_handle: u64,
        open_faces: &SemanticSelectorContract,
        thickness_mm: f64,
        feature_tag: &str,
    ) -> Result<u64, String>;
    fn query_selector(&self, handle: u64, selector: &SemanticSelectorContract) -> Result<Vec<u32>, String>;
    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String>;

    // ========================================================================
    // Phase 15A additions (contract D11). All six carry a default `Err` so that
    // read-only kernels such as `DeterministicMockKernel` keep compiling and so
    // that a backend only advertises the channels it really implements.
    // ========================================================================

    /// Mass properties and watertightness proxy of `h`.
    ///
    /// The handle's owning backend answers; metrics are never borrowed from another backend
    /// (contract D16 #16). `inertia_world_origin_unit_density` is `None` on backends that do
    /// not integrate second moments — `None` means "unavailable", never "zero" (contract D5).
    fn solid_metrics(&self, _h: u64) -> Result<SolidMetricsContract, String> {
        Err("solid_metrics not implemented".into())
    }

    /// Triangle mesh of `h`, mapped field-by-field onto [`TessellatedSolidContract`].
    ///
    /// `triangle_face_ids` must use the same per-handle dense id remapping as
    /// [`Self::face_metadata`] and [`Self::query_selector`] (contract D7.3).
    fn solid_mesh(&self, _h: u64) -> Result<TessellatedSolidContract, String> {
        Err("solid_mesh not implemented".into())
    }

    /// Per-face metadata of `h`.
    ///
    /// `face_id` is a **dense `u32` remapping that is only valid within the current version of
    /// this handle** (contract D7.3): it is the 1-based position of the face in the owning
    /// backend's iteration order, and it is shared with [`Self::query_selector`],
    /// [`Self::edge_metadata`] and [`Self::export_snapshot`]. It is not a persistent id and must
    /// be re-read after any operation that replaces the handle.
    fn face_metadata(&self, _h: u64) -> Result<Vec<FaceMetadataContract>, String> {
        Err("face_metadata not implemented".into())
    }

    /// Per-edge metadata of `h`.
    ///
    /// `edge_id` and `adjacent_face_ids` use the same handle-scoped dense `u32` remapping as
    /// [`Self::face_metadata`] (contract D7.3) — valid only within the current version of `h`.
    fn edge_metadata(&self, _h: u64) -> Result<Vec<EdgeMetadataContract>, String> {
        Err("edge_metadata not implemented".into())
    }

    /// Serialises `h` to ISO 10303-21 STEP bytes (contract D11 — OCCT is the export authority).
    fn write_step(&self, _h: u64) -> Result<Vec<u8>, String> {
        Err("write_step not implemented".into())
    }

    /// Imports STEP bytes and returns a new handle to the imported solid.
    ///
    /// Implementations must reject an empty import: a STEP file that yields no solid, or a
    /// silently empty one (`volume <= 0` or no faces), is an `Err`, not a successful import
    /// (contract D9 decision 3 / D11).
    fn read_step(&self, _bytes: &[u8]) -> Result<u64, String> {
        Err("read_step not implemented".into())
    }
}

pub struct DeterministicMockKernel;

impl GeometryKernelTrait for DeterministicMockKernel {
    fn create_box(&self, _dx: f64, _dy: f64, _dz: f64, _tag: &str) -> Result<u64, String> {
        Ok(1)
    }
    fn create_cylinder(&self, _r: f64, _h: f64, _c: [f64; 3], _a: [f64; 3], _tag: &str) -> Result<u64, String> {
        Ok(2)
    }
    fn extrude_polygon(
        &self,
        _pts: &[[f64; 2]],
        _o: [f64; 3],
        _n: [f64; 3],
        _d: f64,
        _dr: f64,
        _tag: &str,
    ) -> Result<u64, String> {
        Ok(3)
    }
    fn boolean_op(&self, base: u64, _tool: u64, _op: ConstructiveOpKind, _tag: &str) -> Result<u64, String> {
        Ok(base + 10)
    }
    fn apply_fillet(
        &self,
        base: u64,
        _sel: &SemanticSelectorContract,
        r: f64,
        tag: &str,
    ) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
        let warn = if r > 8.0 {
            Some(SelfHealingWarningContract {
                feature_name: tag.to_string(),
                requested_value_mm: r,
                fallback_value_mm: 7.4,
                reason: "Mock ribbon self-intersection above 7.5mm".into(),
                offending_edge_ids: vec![1, 2, 3, 4],
                suggested_code_patch: "fillet(radius = 7.4mm)".into(),
            })
        } else {
            None
        };
        Ok((base + 100, warn))
    }
    fn apply_shell(&self, base: u64, _open: &SemanticSelectorContract, _t: f64, _tag: &str) -> Result<u64, String> {
        Ok(base + 200)
    }
    fn query_selector(&self, _handle: u64, _selector: &SemanticSelectorContract) -> Result<Vec<u32>, String> {
        Ok(vec![1, 2, 3, 4])
    }
    fn export_snapshot(
        &self,
        handle: u64,
        step_index: usize,
        feature_name: &str,
        op_kind: ConstructiveOpKind,
        span: SourceSpanContract,
    ) -> Result<ConstructiveStepSnapshot, String> {
        let vol = 120.0 * 70.0 * 55.0 - (handle as f64) * 100.0;
        Ok(ConstructiveStepSnapshot {
            step_index,
            feature_name: feature_name.to_string(),
            op_kind,
            source_span: span,
            volume_before_mm3: vol + 1500.0,
            volume_after_mm3: vol,
            volume_delta_mm3: -1500.0,
            surface_area_mm2: 38400.0,
            center_of_mass_mm: [0.0, 0.0, 27.5],
            bbox_min_mm: [-60.0, -35.0, 0.0],
            bbox_max_mm: [60.0, 35.0, 55.0],
            is_watertight: true,
            execution_time_ms: 4.2,
            main_solid_mesh: TessellatedSolidContract {
                positions: vec![-60.0, -35.0, 0.0, 60.0, -35.0, 0.0, 60.0, 35.0, 0.0, -60.0, 35.0, 55.0],
                normals: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
                dist_to_intersection: vec![0.5, 1.2, 2.0, 0.1],
                indices: vec![0, 1, 2, 0, 2, 3],
                triangle_face_ids: vec![1, 2],
                edge_polylines: vec![-60.0, -35.0, 0.0, 60.0, -35.0, 0.0, 1.0],
            },
            ghost_tool_mesh: None,
            faces: vec![FaceMetadataContract {
                face_id: 1,
                surface_kind: SurfaceTypeTag::Plane,
                area_mm2: 8400.0,
                centroid_mm: [0.0, 0.0, 55.0],
                normal: [0.0, 0.0, 1.0],
                bbox_min_mm: [-60.0, -35.0, 55.0],
                bbox_max_mm: [60.0, 35.0, 55.0],
                provenance_feature: feature_name.to_string(),
                is_inner_cavity: false,
                cylinder_radius_mm: None,
            }],
            edges: vec![EdgeMetadataContract {
                edge_id: 1,
                length_mm: 120.0,
                midpoint_mm: [0.0, -35.0, 55.0],
                tangent: [1.0, 0.0, 0.0],
                dihedral_angle_deg: 270.0,
                convexity: EdgeConvexityTag::Convex,
                adjacent_face_ids: vec![1, 2],
            }],
            healing_warning: None,
        })
    }
}
