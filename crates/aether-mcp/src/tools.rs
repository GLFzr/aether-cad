use aether_assembly::dfm::{tolerance_capability, DfmAuditor, DfmBodyRole, ManufacturingProcess};
use aether_assembly::fea_lite::FastVoxelFeaSolver;
use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
use aether_assembly::tolerance::{inspection_plan, worst_case_clearance, ClearanceContribution};
use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract, GeometryKernelTrait,
    MassPropertyAccuracy, PhysicalUnit, SemanticPredicateContract, SemanticSelectorContract, SolidMetricsContract,
    SpatialAnchorContract, TessellatedSolidContract, TopologyDomain, DEFAULT_MATERIAL_DENSITY_KG_M3,
};
// Only the OCCT-gated STEP import report/classification helpers need these; a non-OCCT build must not
// even compile a schema/honesty path it cannot honestly satisfy (review C1).
#[cfg(feature = "occt")]
use aether_contracts::{step_file_schema, AccuracyContract, RepresentationHonesty, RepresentationKind, StepSchema};
use aether_decompiler::honesty::{decompile_snapshot_verified, DecompileError};
// The analytic-only export/analysis helpers below consume the concrete `BRepSolid`. They exist
// only in the default build: the OCCT-mode workspace kernel (`AutoKernel`) exposes geometry
// exclusively through `GeometryKernelTrait` and deliberately keeps both backend handle tables
// private (contract D10), so those capabilities report an explicit unsupported result there
// instead of silently returning empty data (see docs/evidence/T5.5.log).
#[cfg(feature = "occt")]
use aether_kernel::auto_kernel::AutoKernel;
use aether_kernel::hlr_drafting::{
    AnalyticalHlrEngine, DimensionSeed, DimensionTolerance, DrawingSpec, HlrViewProjection, OrthoProjectionView,
};
use aether_kernel::iges_io::Iges53Exporter;
use aether_kernel::mesh_3mf_stl::{export_3mf_bytes, export_ascii_stl};
use aether_kernel::sdf::{generate_lattice_infill_mesh, LatticeKind};
#[cfg(not(feature = "occt"))]
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_io::{attach_ap242_pmi, census_step_pmi};
#[cfg(not(feature = "occt"))]
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::ast::ModuleAst;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use aether_lang::tolerance::{pmi_from_module, ToleranceModel};
use aether_render::constructive_player::ConstructiveTimelinePlayer;
use aether_render::headless_vlm::HeadlessVlmSheetRenderer;
use aether_render::visual_diff::compute_3d_git_visual_diff;
use base64::Engine;
use nalgebra::Point3;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use std::sync::Mutex;

use crate::catalog;
use crate::honesty::{tool_mock, tool_ok, tool_unsupported, SOURCE_CATALOG, SOURCE_KERNEL, SOURCE_WORKSPACE};
use crate::introspection::{
    classify_snapshot_body_roles, classify_snapshot_fillet_requests, BodyRole, FilletRequest, GeometryHealthAuditor,
};
use crate::section::slice_solid_at_z;
use crate::self_healing::SelfHealingOrchestrator;
use crate::surfaces::{
    analytic_gaussian_curvature, analytic_principal_curvatures, evaluate_analytic_continuity,
    evaluate_nurbs_seam_continuity, exact_nurbs_patches, sample_nurbs_patch_curvatures,
};
use crate::surfaces::{fit_bspline_curve_lsq, fit_bspline_surface_interp};

/// The kernel the MCP workspace drives.
///
/// Contract D14: the OCCT-backed [`AutoKernel`] is an **explicit opt-in** (`--features occt`).
/// Without the feature the workspace holds the pure-Rust [`HybridGeometryKernel`] exactly as
/// before, so every default-build behaviour stays untouched. With the feature on, the workspace
/// talks to the ownership-routing [`AutoKernel`] instead — the only component allowed to mix the
/// two backends' handle namespaces (contract D10).
#[cfg(not(feature = "occt"))]
pub type WorkspaceKernel = HybridGeometryKernel;
#[cfg(feature = "occt")]
pub type WorkspaceKernel = AutoKernel;

pub struct McpWorkspaceState {
    pub source_code: String,
    pub snapshots: Vec<ConstructiveStepSnapshot>,
    /// Body role of every snapshot, derived from the parsed feature DAG by
    /// [`classify_snapshot_body_roles`]. Empty means "unknown" and is treated as a part body, so
    /// hand-assembled timelines keep the historical audit behaviour.
    pub snapshot_roles: Vec<BodyRole>,
    /// Requested radius/selector of every `fillet(...)` step, recovered from the parsed source by
    /// [`classify_snapshot_fillet_requests`]. `None` means the request could not be recovered; the
    /// audit then reports the fillet as `UNKNOWN_FILLET_UNVERIFIED` instead of assuming health.
    pub snapshot_fillet_requests: Vec<Option<FilletRequest>>,
    pub active_step_index: usize,
    pub spatial_anchors: Vec<SpatialAnchorContract>,
    pub git_branches: HashMap<String, ConstructiveStepSnapshot>,
    pub kernel: WorkspaceKernel,
    pub evaluator: Mutex<IncrementalDagEvaluator>,
    pub player: ConstructiveTimelinePlayer,
    pub mechanism: MechanismAssembly,
    pub last_final_handle: Option<u64>,
    /// WP-SLIE / register S11: the multi-body aggregate of the last evaluation, when its program
    /// left more than one unconsumed root body. The HTTP layer appends
    /// [`aether_lang::evaluator::MultiBodyAggregateReport::snapshot`] to the `/api/evaluate`
    /// snapshot list so the final snapshot reports every root body; the timeline state
    /// (`snapshots`, roles, rollback indices) stays exactly the real feature steps.
    pub multi_body_aggregate: Option<aether_lang::evaluator::MultiBodyAggregateReport>,
    /// WP-W10 / K1: the `let`-body name → owning kernel handle map of the last evaluation
    /// ([`aether_lang::evaluator::EvaluationReport::solids`]). `last_final_handle` only remembers
    /// one solid, so without this map no tool can name a second body — which is exactly what
    /// [`aether_check_interference`] has to do. Empty means "no named body is known" and every
    /// consumer refuses explicitly instead of inventing an empty body list.
    pub named_solids: HashMap<String, u64>,
    /// WP-W10 / K1: while the workspace is **rolled back**, the complete source the last evaluation
    /// ran on. `Some` means the constructive timeline is truncated at [`Self::rollback_step`]:
    /// `source_code` is the truncated prefix (the workspace really ends at that statement) and this
    /// field remembers what it was truncated from, so a later rollback to a *later* step re-derives
    /// the timeline instead of failing with "out of range". `None` = the workspace is not truncated.
    ///
    /// `snapshots` / `snapshot_roles` / `snapshot_fillet_requests` deliberately keep the whole last
    /// evaluation: the audit and DFM channels address a step by index, and a rolled-back workspace
    /// must still be able to name *why* an earlier rollback point was a construction tool body.
    /// The visible timeline is `snapshots[..=rollback_step]` and every response that reports a
    /// timeline length reports that visible length.
    pub rollback_source: Option<String>,
    /// WP-W10 / K1: the step the workspace is truncated at, when [`Self::rollback_source`] is
    /// `Some`. `None` = not truncated.
    pub rollback_step: Option<usize>,
}

impl Default for McpWorkspaceState {
    fn default() -> Self {
        Self {
            source_code: String::new(),
            snapshots: Vec::new(),
            snapshot_roles: Vec::new(),
            snapshot_fillet_requests: Vec::new(),
            active_step_index: 0,
            spatial_anchors: Vec::new(),
            git_branches: HashMap::new(),
            kernel: WorkspaceKernel::new(),
            evaluator: Mutex::new(IncrementalDagEvaluator::new()),
            player: ConstructiveTimelinePlayer::default(),
            mechanism: MechanismAssembly::default(),
            last_final_handle: None,
            multi_body_aggregate: None,
            named_solids: HashMap::new(),
            rollback_source: None,
            rollback_step: None,
        }
    }
}

pub struct McpToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

pub fn list_mcp_tools() -> Vec<McpToolSpec> {
    let empty_obj = || json!({"type": "object", "properties": {}});
    vec![
        McpToolSpec {
            name: "aether_apply_code_patch",
            description: "Compile and evaluate .aether parametric CAD source code, run geometry health audit, and generate snapshots. An optional material density (kg/m^3) is attached to the workspace so every snapshot carries mass properties; omit it to keep the current material and pass null to reset it to the documented default material (structural steel, 7850 kg/m^3, disclosed as an assumption).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source_code": { "type": "string" },
                    "density_kg_m3": {
                        "type": ["number", "null"],
                        "description": "Material density in kg/m^3 (finite, > 0). Omit to keep the current assignment, pass null to reset the documented default material. Mass = volume * density; when no material is assigned the default (structural steel) is used and its snapshots say so."
                    }
                },
                "required": ["source_code"]
            }),
        },
        McpToolSpec {
            name: "aether_inspect_ast_and_params",
            description: "Inspect parsed AST @param declarations, physical units, and feature DAG steps.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_rollback_to_feature",
            description: "Roll the workspace back to constructive step step_index: the source is truncated at that step's statement, the truncated program is re-evaluated, and the workspace's final solid becomes that step's result (mass properties, exports and every solid-reading tool then answer for it, not for the last step). The payload reports rolled_back, source_truncated_to_bytes and volume_after_mm3, so a caller can never mistake a cursor move for a geometry change. Passing the last step of an untruncated workspace is a no-op (rolled_back: false); an unreproducible step is an explicit refusal that quotes the kernel.",
            input_schema: json!({
                "type": "object",
                "properties": { "step_index": { "type": "integer", "minimum": 0 } },
                "required": ["step_index"]
            }),
        },
        McpToolSpec {
            name: "aether_query_topology_selector",
            description: "Evaluate a Zero-TNP semantic selector on the active solid and return matching face IDs (requires an evaluated solid).",
            input_schema: json!({
                "type": "object",
                "properties": { "feature_name": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_measure_spatial_distance",
            description: "Measure Euclidean distance and per-axis deltas between two explicitly supplied 3D points.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "point_a": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "point_b": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 }
                },
                "required": ["point_a", "point_b"]
            }),
        },
        McpToolSpec {
            name: "aether_mass_properties",
            description: "Mass properties of the active evaluated solid: volume (mm^3), centroid (mm), density (kg/m^3), mass (kg) and the world-origin inertia tensor (kg*m^2, row-major symmetric 3x3 plus a flat six-component form [Ixx,Iyy,Izz,Ixy,Ixz,Iyz] in inertia_components_kg_m2). Mass = volume * density. Without an assigned material the documented default (structural steel, 7850 kg/m^3) is used and reported with density_source=assumed_default. Inertia is integrated from the real B-Rep where the owning backend provides second moments (OCCT); on the analytic backend it is reported as null with an explicit reason instead of a fabricated zero matrix. Pass density_kg_m3, or assign one with aether_apply_code_patch.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "density_kg_m3": {
                        "type": "number",
                        "description": "Material density in kg/m^3 (finite, > 0). Defaults to the density assigned to the workspace by aether_apply_code_patch."
                    }
                }
            }),
        },
        McpToolSpec {
            name: "aether_parameter_sweep",
            description: "Evaluate one .aether model over a design table or a parameter-range sweep and return a cheap summary per configuration: volume (mm^3), surface area (mm^2), centroid (mm), bbox (mm), density and mass (kg); tessellation and constructive snapshots are deliberately NOT returned. 'table' accepts [{param: value}, ...], {columns: [...], rows: [[...]]}, or CSV ('w,h\\n10,20'); 'ranges' accepts {'w': [10, 20, 30]} or {'w': {'min': 10, 'max': 30, 'steps': 3}} and expands the cartesian product (default cap 64 configurations, hard cap 256). Parameter names must be declared by @param; an unknown name, an empty table and a value outside a declared @param min/max are explicit errors. A single bad row is reported as that row's own error ('ok': false + reason) and the remaining rows still evaluate, so one malformed configuration never destroys the whole batch. Without density_kg_m3 the workspace material is inherited (and the documented default material is labelled when none is assigned).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source_code": {
                        "type": "string",
                        "description": "The .aether model to sweep. Omit to sweep the source loaded in the workspace by aether_apply_code_patch."
                    },
                    "table": {
                        "type": ["array", "object", "string"],
                        "description": "Design table: an array of {parameter: value} objects, a {columns: [names], rows: [[values]]} object, or a CSV string whose first line is the header."
                    },
                    "ranges": {
                        "type": "object",
                        "description": "Parameter ranges: {name: [v1, v2, ...]} or {name: {min, max, steps}} or {name: {min, max, step}}; the cartesian product is evaluated in deterministic order."
                    },
                    "density_kg_m3": {
                        "type": ["number", "null"],
                        "description": "Material density in kg/m^3 (finite, > 0) used for the mass of every configuration. Omit to inherit the workspace material; null to use the documented default material (structural steel, 7850 kg/m^3) and label it as assumed."
                    },
                    "max_configs": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 256,
                        "description": "Maximum number of configurations this call may evaluate (default 64). Exceeding it is an explicit error, never a silent truncation."
                    }
                }
            }),
        },
        McpToolSpec {
            name: "aether_get_spatial_anchors",
            description: "Retrieve host-registered @SpatialAnchor selections. Anchors are registered by the workbench viewport through the HTTP channel (POST /api/anchors) into the same workspace state; with no anchors registered the tool returns an honest empty list.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_render_multiview_vlm_sheet",
            description: "Render 1024x1024 4-quadrant VLM inspection sheet PNG (Top, Front, Right X-Ray, Isometric Normal + Ghost + Warnings) from the active snapshot. With no snapshot an explicit opt-in placeholder render is available via allow_mock and is always marked source=mock.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "allow_mock": { "type": "boolean", "description": "Explicitly opt in to the deterministic placeholder render when no solid has been evaluated." }
                }
            }),
        },
        McpToolSpec {
            name: "aether_render_section_cut",
            description: "Slice the active solid at Z = section_z_mm, returning the real cross-section contours (area, perimeter, bounding box) and a hatched SVG. Defaults to the solid's mid-height plane.",
            input_schema: json!({
                "type": "object",
                "properties": { "section_z_mm": { "type": "number" } }
            }),
        },
        McpToolSpec {
            name: "aether_audit_geometry_health",
            description: "Run the geometry-health audit on all timeline snapshots: no-op/catastrophic boolean cuts, fillet degradation, non-manifold shells, sliver faces, fillet request verification (measured blend radius vs request, tangent-contact fit; unverifiable fillets are reported as UNKNOWN) and a bounding-box shift hint.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_evaluate_surface_continuity",
            description: "Evaluate G0/G1/G2 continuity at the active solid's real face seams (adjacent analytical faces plus geometric NURBS patch seams). G3 is reported as not evaluated with a reason instead of being invented.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_render_zebra_and_curvature",
            description: "Sample Gaussian / mean / principal curvature from the active solid's exact NURBS patches and analytical faces. Zebra stripe rasterisation is not produced and is reported as unavailable.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_fit_nurbs_from_point_cloud",
            description: "Least-squares B-spline curve approximation (chord-length parameterisation, Piegl-Tiller A9.6) from 3D points; a rectangular grid instead fits an interpolating B-spline surface. Returns the fitted control points, knots and measured residuals.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "points": { "type": "array", "items": { "type": "array", "items": { "type": "number" } } },
                    "grid": { "type": "array", "items": { "type": "array", "items": { "type": "array", "items": { "type": "number" } } } },
                    "control_points": { "type": "integer", "minimum": 2 }
                }
            }),
        },
        McpToolSpec {
            name: "aether_check_dfm_manufacturability",
            description: "Run 3-axis CNC and injection molding DFM audit on the active evaluated snapshot (requires an evaluated solid).",
            input_schema: json!({
                "type": "object",
                "properties": { "process": { "type": "string", "enum": ["Cnc3Axis", "InjectionMolding"] } }
            }),
        },
        McpToolSpec {
            name: "aether_run_fast_fea_static",
            description: "Run voxel hexahedral PCG linear-elastic static FEA on a cantilever idealisation of the active part's bounding box. Force, Young's modulus and yield strength are required inputs; the result states the idealisation explicitly.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "force_n": { "type": "number" },
                    "youngs_modulus_mpa": { "type": "number" },
                    "yield_strength_mpa": { "type": "number" },
                    "poissons_ratio": { "type": "number" },
                    "element_size_mm": { "type": "number" }
                },
                "required": ["force_n", "youngs_modulus_mpa", "yield_strength_mpa"]
            }),
        },
        McpToolSpec {
            name: "aether_optimize_topology_sdf",
            description: "Generate a Gyroid TPMS metamaterial infill lattice inside the active solid's bounding box (requires an evaluated solid).",
            input_schema: json!({
                "type": "object",
                "properties": { "cell_size_mm": { "type": "number" } }
            }),
        },
        McpToolSpec {
            name: "aether_assemble_kinematic_joint",
            description: "Add a rigid body derived from the active solid's bounding box and a typed kinematic joint to the multi-body assembly.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "joint_kind": { "type": "string", "enum": ["RigidWeld", "Revolute", "Prismatic", "Cylindrical", "Spherical", "GearCoupling"] },
                    "body_name": { "type": "string" },
                    "axis": { "type": "array", "items": { "type": "number" } },
                    "anchor_local": { "type": "array", "items": { "type": "number" } }
                },
                "required": ["joint_kind"]
            }),
        },
        McpToolSpec {
            name: "aether_simulate_mechanism_motion",
            description: "Simulate crank-slider mechanism sweep and compute Gruebler-Kutzbach DOF and dynamic clashes. Requires an assembled mechanism with a moving body and positive crank/rod lengths (pass crank_len_mm/rod_len_mm or assemble first).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "steps": { "type": "integer" },
                    "crank_len_mm": { "type": "number" },
                    "rod_len_mm": { "type": "number" }
                }
            }),
        },
        McpToolSpec {
            name: "aether_search_standard_parts",
            description: "Search the built-in, explicitly-provenanced ISO fastener / bearing table and emit a .aether code snippet built from the matched row's real dimensions.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1 }
                },
                "required": ["query"]
            }),
        },
        McpToolSpec {
            name: "aether_decompile_step_to_dsl",
            description: "Recognise machining features from the active evaluated snapshot's real B-Rep face/edge topology (AAG) and emit parametric .aether DSL. No STEP file input is accepted from this tool.",
            input_schema: json!({
                "type": "object",
                "properties": { "part_name": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_export_manufacturing_bundle",
            description: "Export the active solid to STEP AP242 (.stp), HLR 3-view SVG/DXF, top-view DXF, STL and 3MF. IGES is emitted only for exact NURBS faces; sheet-metal flat patterns are reported unavailable because the solid carries no bend/thickness attributes.",
            input_schema: json!({
                "type": "object",
                "properties": { "part_name": { "type": "string" }, "use_ap242": { "type": "boolean" } }
            }),
        },
        McpToolSpec {
            name: "aether_play_constructive_animation",
            description: "Control 4D constructive sense timeline playback state.",
            input_schema: json!({
                "type": "object",
                "properties": { "is_playing": { "type": "boolean" }, "speed": { "type": "number" } }
            }),
        },
        McpToolSpec {
            name: "aether_git_commit_3d_snapshot",
            description: "Commit the active evaluated snapshot under a named 3D Git branch tag (requires an evaluated snapshot).",
            input_schema: json!({
                "type": "object",
                "properties": { "branch": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_git_visual_diff_branches",
            description: "Compute volumetric 3D symmetric difference between two committed 3D Git branches. Both branches must exist: no placeholder snapshot is substituted.",
            input_schema: json!({
                "type": "object",
                "properties": { "base_branch": { "type": "string" }, "head_branch": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_trigger_self_healing_loop",
            description: "Apply all self-healing fillet radius degradations and DFM patches atomically to .aether source.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_import_step",
            description: "Import an ISO 10303-21 (STEP) file from a server-side path or inline bytes into the workspace as a real OCCT B-Rep solid. Returns the handle plus volume, bounding box, face/edge topology, and the D17 representation honesty fields (representation / degraded / degraded_reason / accuracy / schema) verified against the payload's own FILE_SCHEMA. An unreadable, empty or multi-solid payload is an explicit error, never an empty part. Requires an OCCT-enabled build (the product default): a non-OCCT build answers an explicit unsupported refusal because its analytic STEP parser is not an import authority for third-party files.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to a .stp/.step file on the machine running this server. Exactly one of path / step_base64 / step_text must be supplied."
                    },
                    "step_base64": {
                        "type": "string",
                        "description": "The STEP bytes, standard base64 (RFC 4648 §4). Exactly one of path / step_base64 / step_text must be supplied."
                    },
                    "step_text": {
                        "type": "string",
                        "description": "The STEP file as ISO 10303-21 text. Exactly one of path / step_base64 / step_text must be supplied."
                    },
                    "activate": {
                        "type": ["boolean", "null"],
                        "description": "Make the imported solid the workspace's active body (default true); the previous program's constructive snapshots are cleared so no tool can mix them with the imported geometry. false imports the body and returns its handle without touching the workspace."
                    }
                }
            }),
        },
        McpToolSpec {
            name: "aether_import_dxf",
            description: "Import a 2D ASCII DXF drawing (LINE / ARC / CIRCLE / LWPOLYLINE, with LWPOLYLINE bulges) and assemble it into closed, extrudable sketch profiles. Returns the profile count (with region/hole nesting), the exact area integrated in closed form over the drawing's lines and arcs, the bounding box, per-entity/per-layer counts and the unit conversion applied. A chain that does not close, a self-intersecting loop, a junction of three or more segments, or a geometric entity type this reader does not understand is an explicit error — never a silently repaired or partial profile.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to a .dxf file on the machine running this server. Exactly one of path / dxf_base64 / dxf_text must be supplied."
                    },
                    "dxf_base64": {
                        "type": "string",
                        "description": "The DXF bytes, standard base64 (RFC 4648 \u{a7}4). Exactly one of path / dxf_base64 / dxf_text must be supplied."
                    },
                    "dxf_text": {
                        "type": "string",
                        "description": "The DXF file as inline text. Exactly one of path / dxf_base64 / dxf_text must be supplied."
                    },
                    "endpoint_tolerance_mm": {
                        "type": ["number", "null"],
                        "description": "Distance (mm) within which two segment endpoints are the same vertex (default 1e-5)."
                    },
                    "chord_tolerance_mm": {
                        "type": ["number", "null"],
                        "description": "Chord deviation (mm) of the tessellated extrusion polygon (default 1e-3). The reported area is exact and does not depend on it."
                    },
                    "layers": {
                        "type": ["array", "null"],
                        "items": { "type": "string" },
                        "description": "Only read entities on these layers; entities on other layers are counted in skipped_layer_entity_count. Omit to read every layer."
                    }
                }
            }),
        },
        McpToolSpec {
            name: "aether_import_iges",
            description: "Import an IGES-5 drawing's curve entities: type 110 lines, type 100 circular arcs, type 102 composite curves (membership validated) and type 124 transformation matrices (applied, and composed with a composite's matrix). Returns the exact curve-entity counts, the applied-transform count, the bounding box, and — when the drawing is planar — the same closed-profile summary (loop count, exact area) the DXF importer produces. Type 126 b-spline curves are counted but not converted to profile segments. An unreadable, non-fixed-column or curve-less payload is an explicit error.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Path to a .igs/.iges file on the machine running this server. Exactly one of path / iges_base64 / iges_text must be supplied."
                    },
                    "iges_base64": {
                        "type": "string",
                        "description": "The IGES bytes, standard base64 (RFC 4648 \u{a7}4). Exactly one of path / iges_base64 / iges_text must be supplied."
                    },
                    "iges_text": {
                        "type": "string",
                        "description": "The IGES file as inline fixed-column text. Exactly one of path / iges_base64 / iges_text must be supplied."
                    }
                }
            }),
        },
        McpToolSpec {
            name: "aether_check_interference",
            description: "Run the assembly narrow phase over the workspace's *named* solids: the `let` bodies of the evaluated program (omit `parts` to check every one of them, or pass a subset of their names). Each named body is tessellated by its owning backend and the triangle meshes go through aether_assembly::interference::interference_report, whose own fields (pairs, interference_volume_mm3, min_distance_mm, min_distance_pair, triangle_pairs, distance_accuracy, method) are passed through unchanged — an empty `pairs` list is only a clearance verdict for bodies that are really separated, never a stand-in for a body that could not be measured. Fewer than two named bodies, an unknown name, or a named body without any mesh is refused/flagged explicitly instead of being reported as 'no interference'.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "parts": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "optional subset of the workspace `let` body names; omit to check every named solid"
                    }
                }
            }),
        },
    ]
}

// ---------------------------------------------------------------------------
// Workspace helpers
// ---------------------------------------------------------------------------

/// Everything the workspace tools read from the final evaluated solid.
///
/// This replaces the old `active_solid()` accessor, which handed out the analytic
/// `Arc<StoredSolidState>` and therefore could only ever describe analytic-owned handles. Every
/// field except the display `name` comes from a Phase-15A trait channel (`solid_metrics` /
/// `solid_mesh` / `face_metadata` / `edge_metadata` / `write_step`; the sixth addition,
/// `read_step`, has its product consumer in the WP-D5 `aether_import_step` tool, which asks the
/// authoritative OCCT reader directly instead of going through this view). By
/// contract D16 #15–#19 each channel follows the handle's owning backend and never blends the two.
///
/// `name` is a label, not geometry: the analytic backend stores the feature tag in
/// `BRepSolid::name`, while a cadrum solid carries no tag at all (contract D9.2), so the OCCT-mode
/// view labels itself with the pipeline step that produced the final handle.
struct SolidView {
    name: String,
    metrics: SolidMetricsContract,
    mesh: TessellatedSolidContract,
    /// Per-face metadata channel (`face_metadata`, contract D16 #18). Carried by the narrow view
    /// contract; Phase 15A's MCP tools still read per-face geometry from the analytic channel.
    #[allow(dead_code)]
    faces: Vec<FaceMetadataContract>,
    /// Per-edge metadata channel (`edge_metadata`, contract D16 #18). Same status as `faces`.
    #[allow(dead_code)]
    edges: Vec<EdgeMetadataContract>,
    step: Vec<u8>,
}

/// Narrow read-only view of the workspace's final evaluated solid, if it has one.
///
/// `None` means "no solid has been evaluated yet" (the consuming tool reports its own explicit
/// unsupported result, exactly as before). `Some(Err(..))` means the handle exists but its owning
/// backend could not answer one of the trait channels; the caller surfaces that error instead of
/// degrading to empty geometry.
fn active_view(state: &McpWorkspaceState) -> Option<Result<SolidView, String>> {
    let handle = state.last_final_handle?;
    Some(build_active_view(state, handle))
}

#[cfg(not(feature = "occt"))]
fn build_active_view(state: &McpWorkspaceState, handle: u64) -> Result<SolidView, String> {
    let name = state.kernel.get_solid(handle)?.solid.name.clone();
    Ok(SolidView {
        name,
        metrics: state.kernel.solid_metrics(handle)?,
        mesh: state.kernel.solid_mesh(handle)?,
        faces: state.kernel.face_metadata(handle)?,
        edges: state.kernel.edge_metadata(handle)?,
        step: state.kernel.write_step(handle)?,
    })
}

#[cfg(feature = "occt")]
fn build_active_view(state: &McpWorkspaceState, handle: u64) -> Result<SolidView, String> {
    // `AutoKernel` is the only handle allocator (contract D10) and keeps both backend tables
    // private, which is exactly why this path must go through the trait channels only.
    let name = state
        .snapshots
        .last()
        .map(|snapshot| snapshot.feature_name.clone())
        .filter(|feature_name| !feature_name.is_empty())
        .unwrap_or_else(|| "occt_solid".to_string());
    Ok(SolidView {
        name,
        metrics: state.kernel.solid_metrics(handle)?,
        mesh: state.kernel.solid_mesh(handle)?,
        faces: state.kernel.face_metadata(handle)?,
        edges: state.kernel.edge_metadata(handle)?,
        step: state.kernel.write_step(handle)?,
    })
}

/// Resolve the narrow active view inside a tool dispatch.
///
/// `None` (nothing evaluated yet) and `Some(Err(..))` (a handle the owning backend cannot answer
/// for) both become an explicit `tool_unsupported` payload — never a fabricated or empty result.
fn require_active_view(
    state: &McpWorkspaceState,
    tool: &str,
    missing_reason: &str,
    missing_hint: &str,
) -> Result<SolidView, Value> {
    match active_view(state) {
        None => Err(tool_unsupported(tool, missing_reason, missing_hint)),
        Some(Ok(view)) => Ok(view),
        Some(Err(error)) => Err(tool_unsupported(
            tool,
            format!("the active solid handle cannot be read through the workspace kernel: {error}"),
            "re-evaluate the source with aether_apply_code_patch; if the handle is still unreadable this is a kernel bug, not a missing feature",
        )),
    }
}

/// The analytic `BRepSolid` behind the active handle, cloned out of whichever kernel owns it.
///
/// Only the analytic-only capabilities use this: the planar `section` cut, the SSI/G0-G2
/// `continuity` report, the `curvature` sampler (incl. the zebra-data channel), the IGES/HLR
/// export channels, and the SDF lattice envelope (`docs/NEXT_ROUND_PLAN_V3.md` §4.3 WP-K5 /
/// register M17: the "six channels").
///
/// * **Analytic build** — the workspace kernel is `HybridGeometryKernel`, so the state is read
///   from its handle table directly.
/// * **OCCT-mode build (now the product default)** — the workspace kernel is `AutoKernel`, whose
///   handle tables are private (contract D10). The sanctioned read-only diagnostic
///   [`KernelReadOnlyDiagnostics::with_analytic_solid`] (contract v3 D10 clarification) hands out
///   the `&BRepSolid` scoped to a closure; cloning it there is the "pure copy" the clarification
///   explicitly allows, and it avoids re-parsing the OCCT B-Rep (contract D9: the bridge is
///   one-way and OCCT → analytic re-parsing is not a thing).
/// * **OCCT-owned handle** — `with_analytic_solid` answers `None` (contract D10 v3 invariant 3:
///   "this handle has no analytic representation"), so this returns `None` and the caller reports
///   the explicit refusal from [`analytic_solid_unavailable`] instead of approximating.
fn active_analytic_solid(state: &McpWorkspaceState) -> Option<aether_kernel::brep::BRepSolid> {
    let handle = state.last_final_handle?;
    #[cfg(not(feature = "occt"))]
    {
        state.kernel.get_solid(handle).ok().map(|stored| stored.solid.clone())
    }
    #[cfg(feature = "occt")]
    {
        use aether_contracts::contract_v3::diagnostics::KernelReadOnlyDiagnostics;
        state.kernel.with_analytic_solid(handle, |solid| solid.clone())
    }
}

/// The exact drafting B-Rep of the active handle, whatever backend owns it (WP-18.2 / M17).
///
/// This is the channel that removes the M17 split. [`active_analytic_solid`] still answers only for
/// an analytic-owned handle (contract D10 invariant 3 is unchanged); when it cannot, this asks the
/// owning backend for its own exact geometry through
/// [`KernelReadOnlyDiagnostics::with_drafting_solid`]:
///
/// * an OCCT-owned handle is rebuilt from OCCT's own lossless STEP payload and verified against
///   OCCT's own topology/volume before it is handed out (`crate::AutoKernel::drafting_solid`);
/// * a handle whose reconstruction cannot be verified is an `Err` carrying that reason — the
///   channels then refuse explicitly instead of drawing a tessellation.
fn active_drafting_solid(state: &McpWorkspaceState) -> Result<aether_kernel::brep::BRepSolid, String> {
    let handle = state
        .last_final_handle
        .ok_or_else(|| "no evaluated solid is available".to_string())?;
    #[cfg(not(feature = "occt"))]
    {
        state
            .kernel
            .get_solid(handle)
            .map(|stored| stored.solid.clone())
            .map_err(|error| format!("the workspace solid could not be read: {error}"))
    }
    #[cfg(feature = "occt")]
    {
        use aether_contracts::contract_v3::diagnostics::KernelReadOnlyDiagnostics;
        state
            .kernel
            .with_drafting_solid(handle, |solid| solid.clone())
            .map_err(|reason| format!("the drafting B-Rep is unavailable: {reason}"))
    }
}

/// Explicit refusal for a drafting channel whose geometry the handle cannot provide.
fn drafting_solid_unavailable(tool: &str, capability: &str, reason: &str) -> Value {
    tool_unsupported(
        tool,
        format!("{capability} needs the exact B-Rep of the active handle, and it is not available: {reason}"),
        "call aether_apply_code_patch first; export STEP (the OCCT-authoritative channel) if the solid itself is \
         the problem; the channel never falls back to the tessellation, because a drawing built from chords would \
         misrepresent the part",
    )
}

/// WP-18.2 / M17: the exact IGES 5.3 channel (entities Type 126 / 128 / 144) of an exact B-Rep.
///
/// Returns the same five-tuple as [`build_iges_channel`] so the manufacturing bundle can treat the
/// two dialects uniformly: `(text, surface_count, rational_surface_count, entity_count,
/// representation)`. A surface the dialect cannot carry exactly (a sphere/torus) makes the export
/// refuse into `unavailable["igs"]` — a partially written file would claim faces it does not carry.
fn exact_iges_channel(
    solid: &aether_kernel::brep::BRepSolid,
    part_name: &str,
    unavailable: &mut Map<String, Value>,
) -> (Value, Value, Value, Value, Value) {
    let Some(exact) = solid.exact_brep.as_ref() else {
        unavailable.insert(
            "igs".to_string(),
            json!(
                "the exact 126/128/144 IGES dialect needs the exact B-Rep, and this handle carries none (its \
                   faces are polyhedral)"
            ),
        );
        return (Value::Null, json!(0usize), json!(0usize), json!(0usize), Value::Null);
    };
    match aether_kernel::iges_io::export_iges_from_exact(exact, part_name) {
        Ok(report) => {
            let representation = json!({
                "kind": "TRIMMED_SURFACES",
                "trimmed": report.trimmed_face_count > 0,
                "entity_types": [
                    { "type": 126, "count": report.curve_entity_count },
                    { "type": 128, "count": report.surface_entity_count },
                    { "type": 144, "count": report.trimmed_surface_entity_count },
                ],
                "trimmed_face_count": report.trimmed_face_count,
                "untrimmed_face_count": report.untrimmed_face_count,
                "note": "every curve and surface is the exact rational B-spline form of the B-Rep; an \
                         untrimmed face carries its boundary as separate 126 curves instead of a 144 trim",
            });
            if report.untrimmed_face_count > 0 {
                unavailable.insert(
                    "igs_trim".to_string(),
                    json!(format!(
                        "{} face(s) carry a B-spline trim that the single-composite-curve 144 dialect cannot \
                         express; their surfaces and curves are in the file, their trim is not",
                        report.untrimmed_face_count
                    )),
                );
            }
            let entity_count =
                report.surface_entity_count + report.curve_entity_count + report.trimmed_surface_entity_count;
            (
                json!(report.text),
                json!(report.surface_entity_count),
                json!(report.rational_surface_count),
                json!(entity_count),
                representation,
            )
        }
        Err(reason) => {
            unavailable.insert(
                "igs".to_string(),
                json!(format!("the exact IGES export refused the body: {reason}")),
            );
            (Value::Null, json!(0usize), json!(0usize), json!(0usize), Value::Null)
        }
    }
}

/// WP-I2 / M09: the validated tolerance snapshot of the loaded model.
///
/// Parsing the stored source is deliberate: the HTTP failure path clears `state.source_code`, so
/// re-parsing on demand can never serve tolerances for a program that is no longer loaded. An
/// empty source is an empty model (no tolerance), not an error.
fn tolerance_model_of_source(source: &str) -> Result<ToleranceModel, String> {
    if source.trim().is_empty() {
        return Ok(ToleranceModel::default());
    }
    let ast = parse_aether_module(source)
        .map_err(|diagnostic| format!("the stored source can no longer be parsed for tolerances: {diagnostic}"))?;
    ToleranceModel::from_module(&ast)
}

fn tolerance_model_of_state(state: &McpWorkspaceState) -> Result<ToleranceModel, String> {
    tolerance_model_of_source(&state.source_code)
}

/// Convert a `PhysicalUnit`-annotated length to millimetres (drawing seeds need mm).
fn length_to_mm(value: f64, unit: PhysicalUnit) -> Option<f64> {
    match unit {
        PhysicalUnit::Millimeter => Some(value),
        PhysicalUnit::Centimeter => Some(value * 10.0),
        PhysicalUnit::Meter => Some(value * 1000.0),
        PhysicalUnit::Inch => Some(value * 25.4),
        _ => None,
    }
}

/// The drawing dimension source of the loaded model: `@param` lengths (carrying their tolerance
/// band) plus planar-sketch distance constraints. This is the same source definition the HTTP
/// drawing channel uses, extended with the WP-I2 tolerance snapshot so the delivered DXF states
/// the band instead of only the nominal value.
fn drawing_seeds_from_model(ast: &ModuleAst, tolerance_model: &ToleranceModel) -> (Vec<DimensionSeed>, Vec<String>) {
    let mut seeds = Vec::new();
    let mut skipped = Vec::new();
    for param in &ast.params {
        match length_to_mm(param.default_value, param.unit) {
            Some(mm) if mm.is_finite() && mm > 0.0 => {
                let seed = DimensionSeed::parameter(param.name.clone(), mm);
                let seed = match tolerance_model.tolerance_of(&param.name) {
                    Some(tolerance) => match (tolerance.upper_deviation_mm(), tolerance.lower_deviation_mm()) {
                        (Some(upper), Some(lower)) => match DimensionTolerance::new(upper, lower) {
                            Ok(band) => seed.with_tolerance(Some(band)),
                            Err(reason) => {
                                skipped.push(format!(
                                    "parameter '{}' has an unusable tolerance band for the drawing: {reason}",
                                    param.name
                                ));
                                seed
                            }
                        },
                        _ => seed,
                    },
                    None => seed,
                };
                seeds.push(seed);
            }
            _ => skipped.push(format!(
                "parameter '{}' (unit {:?}) is not a linear length and has no drawing dimension",
                param.name, param.unit
            )),
        }
    }
    for sketch in &ast.sketches {
        for (index, item) in sketch.items.iter().enumerate() {
            if let aether_lang::ast::SketchItemAst::Constraint {
                kind,
                scalar: Some(value),
                ..
            } = item
            {
                if kind == "distance" || kind == "dist_line" {
                    if value.is_finite() && *value > 0.0 {
                        seeds.push(DimensionSeed::sketch_distance(
                            format!("sketch:{}:{}", sketch.name, index),
                            *value,
                        ));
                    } else {
                        skipped.push(format!(
                            "sketch '{}' constraint #{} has a non-positive distance",
                            sketch.name, index
                        ));
                    }
                }
            }
        }
    }
    (seeds, skipped)
}

/// Parse and answer the optional `worst_case_clearance` request of the DFM tool.
///
/// Request shape:
/// `{"nominal_mm": 0.1, "contributions": [{"name": "hole_d", "sign": 1}, {"name": "shaft_d", "sign": -1}]}`.
/// Absent → `Value::Null` (no stack-up was asked for). The arithmetic worst-case extremes and the
/// interference flag come from [`worst_case_clearance`], which refuses a contribution without a
/// declared tolerance instead of assuming the dimension is exact.
fn parse_worst_case_request(args: &Value, model: &ToleranceModel) -> Result<Value, String> {
    let Some(request) = args.get("worst_case_clearance").filter(|value| !value.is_null()) else {
        return Ok(Value::Null);
    };
    let Some(nominal_mm) = request["nominal_mm"].as_f64() else {
        return Err("worst_case_clearance.nominal_mm is required (the nominal clearance in millimetres)".to_string());
    };
    let Some(rows) = request["contributions"].as_array() else {
        return Err(
            "worst_case_clearance.contributions must be an array of {name, sign} rows (sign = +1 when \
             a larger feature widens the gap, -1 when it narrows it)"
                .to_string(),
        );
    };
    let mut contributions = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(name) = row["name"].as_str().filter(|name| !name.trim().is_empty()) else {
            return Err("worst_case_clearance.contributions[] entry has no string `name`".to_string());
        };
        let Some(sign) = row["sign"].as_f64() else {
            return Err(format!(
                "worst_case_clearance contribution '{name}' has no numeric `sign` (+1 or -1)"
            ));
        };
        contributions.push(ClearanceContribution {
            name: name.to_string(),
            sign,
        });
    }
    let stack = worst_case_clearance(nominal_mm, model, &contributions)?;
    serde_json::to_value(stack)
        .map_err(|error| format!("the worst-case clearance result cannot be serialised: {error}"))
}

/// Human-readable name of the kernel the workspace drives (used in tool prose only).
pub(crate) fn workspace_kernel_label() -> &'static str {
    #[cfg(not(feature = "occt"))]
    {
        "HybridGeometryKernel"
    }
    #[cfg(feature = "occt")]
    {
        "AutoKernel"
    }
}

fn active_snapshot(state: &McpWorkspaceState) -> Option<ConstructiveStepSnapshot> {
    state.snapshots.get(state.active_step_index).cloned()
}

/// Volume (mm³) of the workspace's final solid as the *owning backend* measures it, or `None` when
/// no solid has been evaluated / the backend cannot answer.
///
/// This is the number a rollback must report (WP-W10 / K1): it comes from the live handle, not from
/// a snapshot field, so a rollback that did not really change the workspace cannot claim a volume.
fn measured_final_volume_mm3(state: &McpWorkspaceState) -> Option<f64> {
    let handle = state.last_final_handle?;
    state
        .kernel
        .solid_metrics(handle)
        .ok()
        .map(|metrics| metrics.volume_mm3)
}

/// Truncate `source` at `end_byte` into a **complete statement**, appending the `;` that a step's
/// source span does not cover.
///
/// A constructive step's span is the span of its *call* (`box(...)`, `fillet(...)`), and its last
/// token is the closing `)`. Measured on the shipped lexer: `let b = box(dx = 20.0mm, dy = 20.0mm,
/// dz = 20.0mm);` has `start_byte = 8`, `end_byte = 50`, so the span stops *before* the statement's
/// `;`; in a multi-line pipeline (`box(...)\n    |> fillet(...)`) it stops before the `|>`
/// continuation instead, and the statement's own `;` is far outside the span. Either way the prefix
/// is not a statement on its own, so a `;` is appended. The returned flag says whether that
/// terminator had to be synthesized, so the caller can report it instead of silently rewriting the
/// user's source.
fn truncated_statement(source: &str, end_byte: usize) -> Result<(String, bool), String> {
    let head = source.get(..end_byte).ok_or_else(|| {
        format!(
            "byte offset {end_byte} is not a char boundary of the loaded source ({} byte(s))",
            source.len()
        )
    })?;
    if head.trim_end().ends_with(';') {
        return Ok((head.to_string(), false));
    }
    Ok((format!("{head};"), true))
}

/// Convert a backend's tessellation channel into the interference narrow phase's triangle type.
///
/// `positions` is a flat `[x, y, z]` array of the *world-space* mesh and `indices` is the triangle
/// list. A malformed index (out of range, or an index count that is not a multiple of three) is an
/// `Err` — the caller then refuses to call the mesh exact rather than comparing garbage.
fn mesh_to_triangles(mesh: &TessellatedSolidContract) -> Result<Vec<aether_assembly::interference::Tri>, String> {
    if !mesh.positions.len().is_multiple_of(3) {
        return Err(format!(
            "the tessellation carries {} position component(s), which is not a multiple of 3",
            mesh.positions.len()
        ));
    }
    if !mesh.indices.len().is_multiple_of(3) {
        return Err(format!(
            "the tessellation carries {} index entries, which is not a triangle list",
            mesh.indices.len()
        ));
    }
    let vertex_count = mesh.positions.len() / 3;
    let mut triangles = Vec::with_capacity(mesh.indices.len() / 3);
    for (corner, chunk) in mesh.indices.chunks(3).enumerate() {
        let mut triangle = [[0.0_f64; 3]; 3];
        for (slot, index) in chunk.iter().enumerate() {
            let index = *index as usize;
            if index >= vertex_count {
                return Err(format!("triangle {corner} references vertex {index} of {vertex_count}"));
            }
            let base = index * 3;
            triangle[slot] = [
                f64::from(mesh.positions[base]),
                f64::from(mesh.positions[base + 1]),
                f64::from(mesh.positions[base + 2]),
            ];
        }
        triangles.push(triangle);
    }
    Ok(triangles)
}

/// Body role of the active snapshot (S12): the DFM audit judges manufactured parts only, and a
/// constructive tool body is refused explicitly instead of being reported as a part.
fn dfm_role(state: &McpWorkspaceState) -> DfmBodyRole {
    match state
        .snapshot_roles
        .get(state.active_step_index)
        .copied()
        .unwrap_or_default()
    {
        BodyRole::ConstructionToolBody => DfmBodyRole::ConstructionToolBody,
        BodyRole::PartBody => DfmBodyRole::ManufacturedPart,
    }
}

/// Deterministic placeholder snapshot.
///
/// Only reachable behind an explicit `allow_mock: true` opt-in and always reported with
/// `source: "mock"` / `degraded: true`. It must never be used as a silent fallback.
fn mock_demo_snapshot() -> ConstructiveStepSnapshot {
    use aether_contracts::{DeterministicMockKernel, SourceSpanContract};
    DeterministicMockKernel
        .export_snapshot(
            1,
            0,
            "mock_demo_box",
            ConstructiveOpKind::Extrude,
            SourceSpanContract::default(),
        )
        .expect("DeterministicMockKernel::export_snapshot is infallible for its fixed demo box")
}

fn parse_point3(value: &Value) -> Option<Point3<f64>> {
    let arr = value.as_array()?;
    if arr.len() < 3 {
        return None;
    }
    let x = arr[0].as_f64()?;
    let y = arr[1].as_f64()?;
    let z = arr[2].as_f64()?;
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return None;
    }
    Some(Point3::new(x, y, z))
}

fn parse_vec3_arg(value: &Value, fallback: [f64; 3]) -> [f64; 3] {
    let Some(arr) = value.as_array() else {
        return fallback;
    };
    if arr.len() < 3 {
        return fallback;
    }
    let mut out = fallback;
    for (i, slot) in out.iter_mut().enumerate() {
        if let Some(v) = arr[i].as_f64() {
            if v.is_finite() {
                *slot = v;
            }
        }
    }
    out
}

fn parse_joint_kind(text: &str) -> Option<JointKind> {
    match text.trim().to_ascii_lowercase().replace(['_', '-'], "").as_str() {
        "rigidweld" | "weld" | "fixed" | "rigid" => Some(JointKind::RigidWeld),
        "revolute" | "hinge" | "pin" => Some(JointKind::Revolute),
        "prismatic" | "slider" | "translate" => Some(JointKind::Prismatic),
        "cylindrical" => Some(JointKind::Cylindrical),
        "spherical" | "ball" => Some(JointKind::Spherical),
        "gearcoupling" | "gear" => Some(JointKind::GearCoupling),
        _ => None,
    }
}

/// Derive a voxel grid from the real part envelope.
///
/// Element counts come from the requested element size and the part's own bounding box, and are
/// then capped so a synchronous MCP call stays bounded. Returns `None` for non-physical input.
fn derive_voxel_grid(extents: [f64; 3], element_size: f64) -> Option<([usize; 3], f64)> {
    if !element_size.is_finite() || element_size <= 0.0 {
        return None;
    }
    if extents.iter().any(|e| !e.is_finite() || *e <= 0.0) {
        return None;
    }
    let mut grid = [0usize; 3];
    for (i, extent) in extents.iter().enumerate() {
        grid[i] = ((extent / element_size).round() as usize).clamp(2, 12);
    }
    while grid.iter().product::<usize>() > 800 {
        let (idx, _) = grid.iter().enumerate().max_by_key(|(_, &n)| n).unwrap_or((0, &grid[0]));
        if grid[idx] <= 2 {
            break;
        }
        grid[idx] -= 1;
    }
    Some((grid, element_size))
}

fn hlr_projection_to_dxf(view: &HlrViewProjection, label: &str) -> String {
    let mut dxf = String::with_capacity(1024 + view.segments.len() * 160);
    dxf.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for seg in &view.segments {
        let _ = write!(
            dxf,
            "0\nLINE\n8\n{}\n10\n{:.6}\n20\n{:.6}\n11\n{:.6}\n21\n{:.6}\n",
            label, seg.p1.x, seg.p1.y, seg.p2.x, seg.p2.y
        );
    }
    dxf.push_str("0\nENDSEC\n0\nEOF\n");
    dxf
}

fn surface_kind_name(kind: aether_contracts::SurfaceTypeTag) -> String {
    format!("{:?}", kind)
}

/// Resolves the density of the mass-property channel (WP-D1 / M07).
///
/// An explicitly assigned workspace density is used as-is. With no assignment the documented
/// default material is used and labelled `assumed_default`: D17 allows an assumption only when it
/// is disclosed, so the caller can always tell a measured material from the default one.
fn resolve_workspace_density(state: &McpWorkspaceState) -> (f64, &'static str, Option<String>) {
    match state.kernel.mass_density_kg_m3() {
        Some(density) => (density, "workspace_assignment", None),
        None => (
            DEFAULT_MATERIAL_DENSITY_KG_M3,
            "assumed_default",
            Some(format!(
                "no material density is assigned to this workspace; the documented default material \
                 (structural steel, {DEFAULT_MATERIAL_DENSITY_KG_M3} kg/m^3) was assumed — it is an \
                 assumption, not a measurement of the part's material"
            )),
        ),
    }
}

// ---------------------------------------------------------------------------
// Analytic IGES 5.3 export (register M26)
// ---------------------------------------------------------------------------

/// Report of one analytic-solid IGES write: the shipped text plus the entity census a caller can
/// report without re-parsing the file.
#[derive(Debug, Clone)]
struct AnalyticIgesExport {
    text: String,
    entity_count: usize,
    /// `(IGES entity type, count)` ordered by type number, e.g. `[(190, 6)]` for a box.
    type_counts: Vec<(u32, usize)>,
}

/// Minimal IGES 5.3 (80-column fixed-width) document writer for **analytic** surface records.
///
/// The existing `Iges53Exporter` only knows Type 126 (NURBS curve), 128 (NURBS surface) and 144
/// (trimmed surface), so an ordinary planar/cylindrical part — which is exactly the product's
/// claimed scope — had **zero** IGES entity records to write (register M26). This writer emits the
/// IGES simple-surface entities that map 1:1 onto the exact analytic B-Rep:
///
/// * Type 190 — Plane Surface: point on plane + unit normal;
/// * Type 192 — Right Circular Cylindrical Surface: point on axis + axis direction + radius +
///   reference direction.
///
/// Anything else is refused by [`export_analytic_solid_iges`] instead of being approximated: an
/// IGES file that silently omits faces would be worse than an explicit "this solid cannot be
/// written yet". The records are the **untrimmed** supporting surfaces of the part's faces (IGES
/// 5.3 trimming needs Type 142/144 curve-on-surface topology, which this writer does not claim);
/// the export payload says so explicitly (`igs_trimmed = false`) so no consumer mistakes it for a
/// watertight solid transfer.
struct Iges53AnalyticDoc {
    s_lines: Vec<String>,
    g_lines: Vec<String>,
    d_lines: Vec<String>,
    p_lines: Vec<String>,
}

impl Iges53AnalyticDoc {
    fn new(model_name: &str) -> Self {
        let mut doc = Self {
            s_lines: Vec::new(),
            g_lines: Vec::new(),
            d_lines: Vec::new(),
            p_lines: Vec::new(),
        };
        doc.push_s_line("AETHER-CAD Industrial IGES 5.3 Analytic Solid Export");
        let file_tag = format!("{}.igs", iges_ascii_token(model_name));
        let global = format!(
            "1H,,1H;,{},{},17HAETHER-KERNEL-1.0,32,38,6,308,15,{},1.0,2,2HMM,1,0.01,15H20261126.000000,1.0E-07,10000.0,6HAETHER,6HAETHER,11,0;",
            hollerith(&file_tag),
            hollerith("AETHER-CAD"),
            hollerith(&file_tag),
        );
        doc.push_g_line(&global);
        doc
    }

    fn push_s_line(&mut self, text: &str) {
        let idx = self.s_lines.len() + 1;
        self.s_lines
            .push(format!("{:<72}S{:07}", &text[..text.len().min(72)], idx));
    }

    fn push_g_line(&mut self, raw: &str) {
        // IGES 5.3 allows global-section records to be broken anywhere between parameters, never
        // inside one. Break at the last comma that fits, so a numeric parameter such as `1.0E-07`
        // is never split across two records.
        let mut rest = raw;
        while !rest.is_empty() {
            let mut cut = rest.len().min(72);
            if cut < rest.len() {
                if let Some(comma) = rest[..cut].rfind(',') {
                    cut = comma + 1;
                }
            }
            let chunk = &rest[..cut];
            let idx = self.g_lines.len() + 1;
            self.g_lines.push(format!("{:<72}G{:07}", chunk, idx));
            rest = &rest[cut..];
        }
    }

    fn push_p_lines(&mut self, params: &str, de_pointer: usize) -> usize {
        // Same rule for parameter data: a value must not be split across P records. Every token in
        // this writer's parameter data is separated by commas, so breaking at the last comma that
        // fits keeps each record self-contained (`190,1.0,2.0` never becomes `190,1.0,2.` + `0`).
        let mut rest = params;
        let mut count = 0;
        while !rest.is_empty() {
            let mut cut = rest.len().min(64);
            if cut < rest.len() {
                if let Some(comma) = rest[..cut].rfind(',') {
                    cut = comma + 1;
                }
            }
            let chunk = &rest[..cut];
            let p_idx = self.p_lines.len() + 1;
            self.p_lines
                .push(format!("{:<64} {:7}P{:07}", chunk, de_pointer, p_idx));
            count += 1;
            rest = &rest[cut..];
        }
        count
    }

    fn push_de_pair(&mut self, entity_type: u32, pd_start: usize, pd_count: usize, label: &str) {
        let d1_idx = self.d_lines.len() + 1;
        self.d_lines.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}",
            entity_type, pd_start, 0, 1, 0, 0, 0, 0, 0, d1_idx
        ));
        let d2_idx = self.d_lines.len() + 1;
        self.d_lines.push(format!(
            "{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}D{:07}",
            entity_type, 0, 2, pd_count, 0, "", "", label, 0, d2_idx
        ));
    }

    /// Append one entity record (parameter data + directory-entry pair). Returns its DE pointer.
    fn add_entity(&mut self, entity_type: u32, params: &str) -> usize {
        let de_pointer = self.d_lines.len() + 1;
        let pd_start = self.p_lines.len() + 1;
        let pd_count = self.push_p_lines(params, de_pointer);
        self.push_de_pair(entity_type, pd_start, pd_count, &format!("T{}", entity_type));
        de_pointer
    }

    fn finish(self) -> String {
        let mut out = String::with_capacity((self.s_lines.len() + self.g_lines.len()) * 81 + self.p_lines.len() * 81);
        for l in &self.s_lines {
            out.push_str(l);
            out.push('\n');
        }
        for l in &self.g_lines {
            out.push_str(l);
            out.push('\n');
        }
        for l in &self.d_lines {
            out.push_str(l);
            out.push('\n');
        }
        for l in &self.p_lines {
            out.push_str(l);
            out.push('\n');
        }
        let _ = writeln!(
            out,
            "S{:07}G{:07}D{:07}P{:07}{:<40}T0000001",
            self.s_lines.len(),
            self.g_lines.len(),
            self.d_lines.len(),
            self.p_lines.len(),
            ""
        );
        out
    }
}

/// IGES hollerith helper (`5HHELLO`).
fn hollerith(s: &str) -> String {
    format!("{}H{}", s.len(), s)
}

/// IGES 5.3 is an ASCII format: non-ASCII part names are folded to `_` for the global-section
/// model name instead of splitting a UTF-8 sequence across an 80-column record. `,` and `;` are
/// folded too because the global-section line packer breaks records only at parameter commas, and a
/// Hollerith payload containing a comma would otherwise be split in the middle of its text.
fn iges_ascii_token(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != ',' && c != ';' {
                c
            } else if c == ' ' {
                ' '
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.trim().is_empty() {
        "AETHER_PART".to_string()
    } else {
        cleaned
    }
}

fn iges_unit(v: nalgebra::Vector3<f64>) -> nalgebra::Vector3<f64> {
    v.try_normalize(1e-12).unwrap_or_else(nalgebra::Vector3::z)
}

fn exact_surface_kind_name(surface: &aether_kernel::exact_brep::ExactSurface3D) -> &'static str {
    use aether_kernel::exact_brep::ExactSurface3D as S;
    match surface {
        S::Plane { .. } => "Plane",
        S::Cylindrical { .. } => "Cylindrical",
        S::Conical { .. } => "Conical",
        S::Spherical { .. } => "Spherical",
        S::Toroidal { .. } => "Toroidal",
        S::BSplineSurfaceWithKnots { .. } => "BSplineSurfaceWithKnots",
    }
}

/// Write the exact analytic B-Rep as IGES Type 190 (plane) / Type 192 (cylinder) surface records.
///
/// Returns `Err` — never a partial file — when the solid is empty or carries a face surface this
/// writer does not encode yet, so the export layer can turn the gap into an explicit refusal with
/// a reason instead of shipping a silently incomplete IGES (register M26, contract D17 rule 5).
fn export_analytic_solid_iges(
    exact: &aether_kernel::exact_brep::ExactManifoldSolidBRep,
    model_name: &str,
) -> Result<AnalyticIgesExport, String> {
    use aether_kernel::exact_brep::ExactSurface3D;
    if exact.faces.is_empty() {
        return Err("the exact B-Rep has no faces, so an IGES export would contain 0 entity records".to_string());
    }
    let mut doc = Iges53AnalyticDoc::new(model_name);
    let mut counts: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
    let mut unsupported: std::collections::BTreeMap<&'static str, usize> = std::collections::BTreeMap::new();
    for face in exact.faces.values() {
        match &face.surface {
            ExactSurface3D::Plane { placement } => {
                let p = placement.location;
                let n = iges_unit(placement.axis_z);
                doc.add_entity(
                    190,
                    &format!("190,{:.7},{:.7},{:.7},{:.7},{:.7},{:.7};", p.x, p.y, p.z, n.x, n.y, n.z),
                );
                *counts.entry(190).or_insert(0) += 1;
            }
            ExactSurface3D::Cylindrical { placement, radius } => {
                let a = iges_unit(placement.axis_z);
                let mut r = placement.ref_direction_x;
                // The reference direction must be perpendicular to the axis; the exact B-Rep
                // guarantees it, but re-orthogonalising keeps the record valid even for a placement
                // built by a future coalescer that only approximately satisfies it.
                r -= a * r.dot(&a);
                let r = iges_unit(r);
                doc.add_entity(
                    192,
                    &format!(
                        "192,{:.7},{:.7},{:.7},{:.7},{:.7},{:.7},{:.7},{:.7},{:.7},{:.7};",
                        placement.location.x,
                        placement.location.y,
                        placement.location.z,
                        a.x,
                        a.y,
                        a.z,
                        radius.abs(),
                        r.x,
                        r.y,
                        r.z
                    ),
                );
                *counts.entry(192).or_insert(0) += 1;
            }
            other => *unsupported.entry(exact_surface_kind_name(other)).or_insert(0) += 1,
        }
    }
    if !unsupported.is_empty() {
        let kinds: Vec<String> = unsupported
            .iter()
            .map(|(kind, count)| format!("{count} x {kind}"))
            .collect();
        return Err(format!(
            "the analytic IGES writer encodes IGES Type 190 (plane) and Type 192 (right circular \
             cylinder) face surfaces; this solid has {} face(s) on surfaces it cannot write yet \
             ({}). No IGES file is produced rather than an incomplete one.",
            unsupported.values().sum::<usize>(),
            kinds.join(", ")
        ));
    }
    let entity_count = counts.values().sum();
    let text = doc.finish();
    Ok(AnalyticIgesExport {
        text,
        entity_count,
        type_counts: counts.into_iter().collect(),
    })
}

/// Build the manufacturing bundle's `igs` channel for the analytic build.
///
/// Order of authority (register M26): exact analytic IGES simple-surface records first, then the
/// legacy exact NURBS Type-128 patches, and finally an explicit `unavailable` reason. The function
/// never returns an empty string: a channel that cannot be written is `Value::Null` **plus** an
/// entry in `unavailable`, which the HTTP layer turns into a 501 with the kernel's own reason.
///
/// Returns `(content, nurbs_surface_count, rational_patch_count, entity_count, representation)`.
fn build_iges_channel(
    solid: &aether_kernel::brep::BRepSolid,
    part_name: &str,
    unavailable: &mut Map<String, Value>,
) -> (Value, Value, Value, Value, Value) {
    let nurbs_patches = solid.exact_brep.as_ref().map(exact_nurbs_patches).unwrap_or_default();
    if let Some(exact) = solid.exact_brep.as_ref() {
        match export_analytic_solid_iges(exact, part_name) {
            Ok(report) => {
                let entity_types: Vec<Value> = report
                    .type_counts
                    .iter()
                    .map(|(entity_type, count)| json!({ "type": entity_type, "count": count }))
                    .collect();
                let representation = json!({
                    "kind": "ANALYTIC_SURFACE_RECORDS",
                    "trimmed": false,
                    "entity_types": entity_types,
                });
                return (
                    json!(report.text),
                    json!(0usize),
                    json!(0usize),
                    json!(report.entity_count),
                    representation,
                );
            }
            Err(analytic_reason) => {
                if nurbs_patches.is_empty() {
                    unavailable.insert(
                        "igs".to_string(),
                        json!(format!(
                            "{analytic_reason} The solid's faces also carry no exact B-spline surface, so the \
                             legacy type-126/128 IGES path cannot write it either."
                        )),
                    );
                    return (Value::Null, json!(0usize), json!(0usize), json!(0usize), Value::Null);
                }
            }
        }
    }

    if nurbs_patches.is_empty() {
        unavailable.insert(
            "igs".to_string(),
            json!(
                "the kernel's IGES writer encodes exact plane/cylinder records (IGES type 190/192) and \
                   exact NURBS surfaces (type 128); the active solid has neither, because its polyhedral \
                   faces cannot be coalesced into an exact analytic B-Rep"
            ),
        );
        return (Value::Null, json!(0usize), json!(0usize), json!(0usize), Value::Null);
    }

    let mut iges = Iges53Exporter::new(part_name);
    let mut rational = 0usize;
    for (_face_id, patch) in &nurbs_patches {
        if patch.weights.iter().flatten().any(|w| (*w - 1.0).abs() > 1e-9) {
            rational += 1;
        }
        iges.add_nurbs_surface_128(
            patch.u_degree,
            patch.v_degree,
            &patch.control_points,
            &patch.u_knots,
            &patch.v_knots,
        );
    }
    let entity_count = nurbs_patches.len();
    let representation = json!({
        "kind": "NURBS_SURFACE_PATCHES",
        "trimmed": false,
        "entity_types": [{ "type": 128, "count": entity_count }],
    });
    (
        json!(iges.finish()),
        json!(entity_count),
        json!(rational),
        json!(entity_count),
        representation,
    )
}

// ---------------------------------------------------------------------------
// WP-D5 / M04–M05: STEP import (product entry)
// ---------------------------------------------------------------------------

/// One decoded `aether_import_step` payload plus the provenance label echoed in the report.
struct StepImportPayload {
    bytes: Vec<u8>,
    origin: String,
}

/// Resolve **exactly one** of `path` / `step_base64` / `step_text` into payload bytes.
///
/// A malformed argument is the caller's problem and becomes an explicit `unsupported` refusal (the
/// MCP convention for "the request cannot be honoured"), never a fabricated empty import.
fn resolve_step_import_payload(tool: &str, args: &Value) -> Result<StepImportPayload, Value> {
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let base64_text = args
        .get("step_base64")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let step_text = args
        .get("step_text")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let supplied = usize::from(path.is_some()) + usize::from(base64_text.is_some()) + usize::from(step_text.is_some());
    match supplied {
        0 => Err(tool_unsupported(
            tool,
            "no STEP payload was supplied: this tool needs exactly one of `path` (a file on this host), \
             `step_base64` (base64 bytes) or `step_text` (inline ISO 10303-21 text)",
            "pass one payload; a request without bytes cannot import a body and must not invent one",
        )),
        1 => {
            if let Some(path) = path {
                return match std::fs::read(path) {
                    Ok(bytes) => Ok(StepImportPayload {
                        bytes,
                        origin: format!("file:{path}"),
                    }),
                    Err(error) => Err(tool_unsupported(
                        tool,
                        format!("the STEP file at `{path}` could not be read: {error}"),
                        "pass a path this process can read, or send the bytes with step_base64 / step_text",
                    )),
                };
            }
            if let Some(base64_text) = base64_text {
                use base64::Engine as _;
                let encoded: String = base64_text
                    .chars()
                    .filter(|character| !character.is_whitespace())
                    .collect();
                return match base64::engine::general_purpose::STANDARD.decode(&encoded) {
                    Ok(bytes) => Ok(StepImportPayload {
                        bytes,
                        origin: "base64".to_string(),
                    }),
                    Err(error) => Err(tool_unsupported(
                        tool,
                        format!("`step_base64` is not valid base64: {error}"),
                        "encode the ISO 10303-21 bytes with standard base64 (RFC 4648 \u{a7}4), or pass `path`",
                    )),
                };
            }
            let text = step_text.expect("supplied == 1 and all three filters proved step_text is the one");
            Ok(StepImportPayload {
                bytes: text.as_bytes().to_vec(),
                origin: "text".to_string(),
            })
        }
        ambiguous => Err(tool_unsupported(
            tool,
            format!(
                "{ambiguous} STEP payloads were supplied (`path` / `step_base64` / `step_text`); exactly one is \
                 allowed, otherwise which bytes to import would be ambiguous"
            ),
            "pass exactly one of path / step_base64 / step_text",
        )),
    }
}

/// D17 representation honesty of an imported STEP payload, verified against the bytes.
///
/// The representation is classified from the entities the file really carries — never from the
/// request or from what the reader "probably did":
///
/// * `ADVANCED_FACE` present → exact `MANIFOLD_SOLID_BREP` (`AccuracyContract::exact`);
/// * only `FACE_SURFACE`/faceted geometry → `FACETED_BREP`, **degraded** with the face count;
/// * neither entity → `Unknown`, **degraded** (an unnamed representation must not be reported as
///   exact, contract D17 rule 3).
///
/// The declared schema is attached and both D17 rule 5 halves are enforced here: the structural
/// validation and the file-backed equality against the payload's own `FILE_SCHEMA`.
#[cfg(feature = "occt")]
fn imported_step_honesty(
    bytes: &[u8],
    schema: &StepSchema,
    face_count: usize,
) -> Result<RepresentationHonesty, String> {
    let text = String::from_utf8_lossy(bytes);
    let (representation, degraded_reason) = if text.contains("ADVANCED_FACE") {
        (RepresentationKind::ManifoldSolidBrep, None)
    } else if text.contains("FACE_SURFACE") {
        (
            RepresentationKind::FacetedBrep,
            Some(format!(
                "the STEP payload encodes its {face_count} faces as FACE_SURFACE (faceted) and carries no \
                 ADVANCED_FACE, so the imported body is a faceted B-rep approximation, not the exact B-rep an \
                 ADVANCED_FACE export carries"
            )),
        )
    } else {
        (
            RepresentationKind::Unknown,
            Some(format!(
                "the STEP payload carries neither ADVANCED_FACE nor FACE_SURFACE entities, so the representation \
                 of the imported {face_count}-face body cannot be named from its bytes; the body was imported but \
                 its exactness is unknown"
            )),
        )
    };
    let accuracy = match representation {
        RepresentationKind::ManifoldSolidBrep => AccuracyContract::exact(),
        _ => AccuracyContract::unknown(),
    };
    let mut honesty = match degraded_reason {
        Some(reason) => RepresentationHonesty::degraded(representation, accuracy, reason)
            .map_err(|error| format!("the import result could not carry its degradation honestly: {error}"))?,
        None => RepresentationHonesty::exact(representation, accuracy),
    };
    honesty.schema = Some(schema.clone());
    honesty
        .validate()
        .map_err(|error| format!("the import result is not a valid D17 honesty record: {error}"))?;
    honesty.validate_schema_against_step(bytes).map_err(|error| {
        format!("the import result's schema claim does not match the payload's FILE_SCHEMA: {error}")
    })?;
    Ok(honesty)
}

/// Import STEP bytes through the product entry and build the D17/geometry report.
///
/// Shared by the MCP tool and `POST /api/import/stp` (the HTTP layer passes the raw request body
/// straight in, so a caller never has to base64-encode a file it already has).
///
/// Failure policy:
/// * a **non-OCCT build** (the OCCT backend is not compiled in) is an explicit
///   [`tool_unsupported`] refusal: the analytic parser is not an import authority for third-party
///   STEP files (it silently returns wrong bodies — measured -0.083 % / +19.8 % volume on the NIST
///   samples), and this tool must never report that as a successful import (review C1);
/// * an **argument** problem is [`tool_unsupported`] (`Ok` with `supported: false`), see
///   [`resolve_step_import_payload`];
/// * an **unreadable payload** (empty bytes, no `FILE_SCHEMA`, OCCT parse failure, no solid,
///   more than one solid) is an `Err` with the reader's own reason — the JSON-RPC error / HTTP 4xx
///   the caller can act on. It never becomes a handle or an empty body.
///
/// On success the imported solid becomes the workspace's active body (`activate = true`, the
/// default): the previous program's constructive snapshots/files are cleared so no tool can mix the
/// old program with the imported geometry. `activate = false` imports the body and returns its
/// handle without touching the workspace.
pub fn import_step_bytes(
    state: &mut McpWorkspaceState,
    tool: &str,
    bytes: &[u8],
    origin: &str,
    activate: bool,
) -> Result<Value, String> {
    // Review C1 (WP-D5): a build without the OCCT backend must **refuse** the import instead of
    // running the analytic parser. The analytic parser is not an import authority for third-party
    // STEP: on the NIST samples committed under `docs/evidence/waves/WP-D5/nist_samples` it
    // silently returns a wrong body (measured volume errors -0.083 % on `nist_ctc_01` and +19.8 %
    // on `nist_ctc_04`) and the pre-review tool reported that as `supported:true/degraded:false` —
    // exactly the LIE this WP exists to remove. The product default build is OCCT
    // (`aether-app` default = ["occt"]); a non-OCCT build answers an explicit unsupported refusal
    // (review fix option (a)). The alternative — route to OCCT — is impossible here because the
    // OCCT backend is not compiled in.
    #[cfg(not(feature = "occt"))]
    {
        let _ = (state, bytes, origin, activate, tool);
        Ok(tool_unsupported(
            tool,
            "third-party STEP import requires the OCCT build: this build has no OCCT backend, and the analytic \
             STEP parser is not an import authority for third-party files (measured on the NIST samples it \
             silently rebuilds a wrong body — -0.083 % and +19.8 % volume — without any degradation marker)",
            "run the product with its default features (aether-app default = [\"occt\"] / `--features occt`), or \
             import via a channel that provides the OCCT reader",
        ))
    }
    #[cfg(feature = "occt")]
    {
        if bytes.is_empty() {
            return Err("the STEP payload is empty (0 bytes); refusing to import nothing".to_string());
        }
        // D17 rule 5: a file-backed result must report the schema the file really declares. A missing
        // FILE_SCHEMA is refused instead of guessing one.
        let schema = step_file_schema(bytes).map_err(|error| {
            format!(
                "the STEP payload carries no readable FILE_SCHEMA declaration ({error}); a file-backed import \
             result must report the schema the file really declares and a guessed schema is not allowed \
             (contract D17 rule 5)"
            )
        })?;

        // WP-D5: the authoritative reader. The generic `AutoKernel::read_step` keeps the contract
        // D16 #20 analytic-first policy for in-process bridges, but the analytic parser silently
        // rebuilds an approximating body for third-party STEP (measured volume errors +0.083 % and
        // +19.8 % on the NIST samples) and panics on some valid AP242 files; an import entry must land
        // in the real B-Rep, so it asks OCCT directly (see `AutoKernel::read_step_occt`).
        let imported = state.kernel.read_step_occt(bytes);
        let handle = imported.map_err(|error| format!("the STEP payload could not be imported: {error}"))?;

        let metrics = state.kernel.solid_metrics(handle).map_err(|error| {
            format!(
            "the imported solid (handle {handle}) cannot be measured: {error}; refusing to report an unmeasured import"
        )
        })?;
        let face_count = state
            .kernel
            .face_metadata(handle)
            .map_err(|error| {
                format!(
                    "the imported solid (handle {handle}) cannot report its faces: {error}; refusing to report a \
             topology it could not read"
                )
            })?
            .len();
        // The edge channel of an imported third-party solid can be unavailable on one edge whose
        // convex/concave sign the two-sided probe cannot decide. That is a measured limitation of the
        // metadata channel, not an unsuccessful import: report the count as null plus the reason
        // instead of a fabricated 0 (a zero would read as "a body with no edges").
        let (edge_count, edge_count_unavailable_reason) = match state.kernel.edge_metadata(handle) {
            Ok(edges) => (Some(edges.len()), None),
            Err(error) => (
                None,
                Some(format!(
                    "the imported solid's edge metadata channel is unavailable: {error}"
                )),
            ),
        };

        let honesty = imported_step_honesty(bytes, &schema, face_count)?;

        let activated = if activate {
            // The imported body replaces the active workspace geometry: a constructive snapshot list
            // that still describes a previous program would let repo tools mix the old program with
            // this body. Clearing it is the honest state (the response says so).
            state.source_code.clear();
            state.snapshots.clear();
            state.snapshot_roles.clear();
            state.snapshot_fillet_requests.clear();
            state.multi_body_aggregate = None;
            state.active_step_index = 0;
            state.last_final_handle = Some(handle);
            // WP-W10 / K1: an imported body carries no `let` name and there is no timeline to
            // truncate, so the named-solid map and any rollback archive must not survive.
            state.named_solids.clear();
            state.rollback_source = None;
            state.rollback_step = None;
            true
        } else {
            false
        };

        let edge_summary = match edge_count {
            Some(count) => format!("{count} edges"),
            None => "edges unavailable".to_string(),
        };
        let text = format!(
            "imported {} bytes from {origin}: handle {handle}, volume {:.6} mm^3, bbox [{:.6}, {:.6}, {:.6}]..[{:.6}, \
         {:.6}, {:.6}] mm, {face_count} faces, {edge_summary}; representation {:?} (degraded: {}), accuracy {:?}, \
         schema {}; activated: {activated}",
            bytes.len(),
            metrics.volume_mm3,
            metrics.bbox_min_mm[0],
            metrics.bbox_min_mm[1],
            metrics.bbox_min_mm[2],
            metrics.bbox_max_mm[0],
            metrics.bbox_max_mm[1],
            metrics.bbox_max_mm[2],
            honesty.representation,
            honesty.degraded,
            honesty.accuracy.kind,
            schema.as_str(),
        );

        Ok(tool_ok(
            tool,
            SOURCE_KERNEL,
            json!({
                "handle": handle,
                "payload_origin": origin,
                "payload_bytes": bytes.len(),
                // D17: the five mandatory representation-honesty fields, flat (contract field names).
                "representation": honesty.representation,
                "degraded": honesty.degraded,
                "degraded_reason": honesty.degraded_reason,
                "accuracy": honesty.accuracy,
                "schema": schema.as_str(),
                "schema_declaration": declared_file_schema_text(bytes),
                // Geometry and topology of the imported body, measured on the handle itself.
                "volume_mm3": metrics.volume_mm3,
                "surface_area_mm2": metrics.surface_area_mm2,
                "centroid_mm": metrics.centroid_mm,
                "bbox_min_mm": metrics.bbox_min_mm,
                "bbox_max_mm": metrics.bbox_max_mm,
                "is_watertight": metrics.is_watertight,
                "face_count": face_count,
                "edge_count": edge_count,
                "edge_count_unavailable_reason": edge_count_unavailable_reason,
                "activated": activated,
                "units": { "length": "mm", "volume": "mm^3", "area": "mm^2" },
            }),
            Some(text),
        ))
    }
}

/// The raw `FILE_SCHEMA` declaration of the payload, for evidence (the classified short name is in
/// the `schema` field; this is the declared text itself).
#[cfg(feature = "occt")]
fn declared_file_schema_text(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let start = text.find("FILE_SCHEMA")?;
    let rest = &text[start..];
    let statement_end = rest.find(';').unwrap_or(rest.len());
    Some(rest[..statement_end].trim().to_string())
}

// ---------------------------------------------------------------------------
// WP-D6 / M05-M26: 2D drawing import (DXF / IGES)
// ---------------------------------------------------------------------------
//
// The geometry readers live in `aether-kernel` (`dxf_import` / `iges_import`) and are format-level,
// not handle-level: an imported drawing is a **sketch profile**, so these tools deliberately do not
// allocate a solid handle and do not replace the workspace's active body. They answer with the
// summary a downstream extrusion or review needs — loop count, exact area, bbox, entity counts —
// and with the explicit refusal the readers produce for a payload that cannot become a profile.
//
// `aether_kernel::profile2d` computes the area in closed form over the exact lines/arcs, so
// `area_mm2` below is the drawing's area and not the area of the tessellated polygon; the polygon's
// own area is reported next to it (`tessellated_area_mm2`) so the two can never be confused.

/// One decoded drawing payload plus the provenance label echoed in the report.
struct DrawingImportPayload {
    bytes: Vec<u8>,
    origin: String,
}

/// Resolve **exactly one** of `path` / `<prefix>_text` / `<prefix>_base64` into payload bytes.
///
/// A malformed argument is the caller's problem and becomes an explicit `unsupported` refusal (the
/// MCP convention for "the request cannot be honoured"), never a fabricated empty drawing.
fn resolve_drawing_import_payload(
    tool: &str,
    args: &Value,
    format_label: &str,
    text_key: &str,
    base64_key: &str,
) -> Result<DrawingImportPayload, Value> {
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let base64_text = args
        .get(base64_key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let inline_text = args
        .get(text_key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let supplied =
        usize::from(path.is_some()) + usize::from(base64_text.is_some()) + usize::from(inline_text.is_some());
    match supplied {
        0 => Err(tool_unsupported(
            tool,
            format!(
                "no {format_label} payload was supplied: this tool needs exactly one of `path` (a file on this \
                 host), `{base64_key}` (base64 bytes) or `{text_key}` (inline text)"
            ),
            format!("pass one payload as `path`, `{base64_key}` or `{text_key}`; a request without bytes cannot import a drawing and must not invent one"),
        )),
        1 => {
            if let Some(path) = path {
                return match std::fs::read(path) {
                    Ok(bytes) => Ok(DrawingImportPayload {
                        bytes,
                        origin: format!("file:{path}"),
                    }),
                    Err(error) => Err(tool_unsupported(
                        tool,
                        format!("the {format_label} file at `{path}` could not be read: {error}"),
                        format!("pass a path this process can read, or send the bytes with `{base64_key}` or `{text_key}`"),
                    )),
                };
            }
            if let Some(base64_text) = base64_text {
                use base64::Engine as _;
                let encoded: String = base64_text.chars().filter(|character| !character.is_whitespace()).collect();
                return match base64::engine::general_purpose::STANDARD.decode(&encoded) {
                    Ok(bytes) => Ok(DrawingImportPayload {
                        bytes,
                        origin: "base64".to_string(),
                    }),
                    Err(error) => Err(tool_unsupported(
                        tool,
                        format!("`{base64_key}` is not valid base64: {error}"),
                        "encode the raw bytes with standard base64 (RFC 4648 \u{a7}4), or pass `path`",
                    )),
                };
            }
            let text = inline_text.expect("supplied == 1 and all three filters proved the inline text is the one");
            Ok(DrawingImportPayload {
                bytes: text.as_bytes().to_vec(),
                origin: "text".to_string(),
            })
        }
        ambiguous => Err(tool_unsupported(
            tool,
            format!(
                "{ambiguous} {format_label} payloads were supplied (`path` / `{base64_key}` / `{text_key}`); \
                 exactly one is allowed, otherwise which bytes to import would be ambiguous"
            ),
            format!("pass exactly one of path / {base64_key} / {text_key}"),
        )),
    }
}

/// Read an optional positive finite millimetre tolerance argument.
fn optional_tolerance_mm(tool: &str, args: &Value, key: &str, default: f64) -> Result<f64, Value> {
    match args.get(key) {
        None => Ok(default),
        Some(value) if value.is_null() => Ok(default),
        Some(value) => match value.as_f64() {
            Some(number) if number.is_finite() && number > 0.0 => Ok(number),
            _ => Err(tool_unsupported(
                tool,
                format!("`{key}` must be a finite number of millimetres > 0"),
                format!("pass e.g. {default} or omit the argument to use the documented default"),
            )),
        },
    }
}

/// The loop table shared by both import reports.
fn profile_loops_json(report: &aether_kernel::profile2d::CompositeProfile) -> Value {
    let loops: Vec<Value> = report
        .loops
        .iter()
        .map(|loop_| {
            json!({
                "index": loop_.index,
                "depth": loop_.depth,
                "is_hole": loop_.is_hole,
                "area_mm2": loop_.area_mm2,
                "signed_area_mm2": loop_.signed_area_mm2,
                "segment_count": loop_.segment_count,
                "vertex_count": loop_.vertex_count,
                "perimeter_mm": loop_.perimeter_mm,
                "chord_count": loop_.chord_count,
                "bbox_min_mm": loop_.bbox_min,
                "bbox_max_mm": loop_.bbox_max,
            })
        })
        .collect();
    let extrusion: Vec<Value> = report
        .extrusion_profiles
        .iter()
        .map(|profile| {
            json!({
                "outer_vertex_count": profile.outer.len().saturating_sub(1),
                "hole_count": profile.holes.len(),
                "hole_vertex_counts": profile.holes.iter().map(|hole| hole.len().saturating_sub(1)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "loops": loops,
        "extrusion_profiles": extrusion,
        "region_count": report.region_count,
        "hole_count": report.hole_count,
        "net_area_mm2": report.net_area_mm2,
        // The profile's own 2D box, under a distinct name: the IGES report also carries a 3D curve
        // bounding box at the top level, and the two must never overwrite each other.
        "profile_bbox_min_mm": report.bbox_min,
        "profile_bbox_max_mm": report.bbox_max,
        "closure_gap_max_mm": report.closure_gap_max_mm,
        "perimeter_mm": report.perimeter_mm,
        "chord_tolerance_mm": report.chord_tolerance_mm,
        "chord_limit_reason": report.chord_limit_reason,
    })
}

/// Build the DXF import response from payload bytes.
///
/// Shared by the MCP tool and `POST /api/import/dxf` (the HTTP layer passes the raw request body
/// straight in, so a caller never has to base64-encode a file it already has).
pub fn import_dxf_bytes(
    state: &mut McpWorkspaceState,
    tool: &str,
    bytes: &[u8],
    origin: &str,
    endpoint_tolerance_mm: f64,
    chord_tolerance_mm: f64,
    layers: Option<Vec<String>>,
) -> Result<Value, String> {
    // A drawing import produces a sketch profile, not a solid handle, so it neither reads nor
    // mutates the workspace's geometry; the unused state is dropped explicitly rather than silently.
    let _ = &state;
    let text = std::str::from_utf8(bytes).map_err(|error| {
        format!(
            "the DXF payload is not valid UTF-8 text ({error}); an ASCII DXF is text and a binary DXF must be \
             re-exported as ASCII"
        )
    })?;
    let options = aether_kernel::dxf_import::DxfImportOptions {
        endpoint_tolerance_mm,
        chord_tolerance_mm,
        layers,
    };
    let report = aether_kernel::dxf_import::import_dxf_profile_with_options(text, &options)
        .map_err(|error| format!("the DXF drawing could not be imported: {error}"))?;

    let mut degraded_reasons: Vec<String> = Vec::new();
    if report.out_of_plane_entity_count > 0 {
        degraded_reasons.push(format!(
            "{} entity/entities carried a non-zero Z coordinate and were projected onto Z = 0; the profile is the \
             drawing's projection, not its 3D geometry",
            report.out_of_plane_entity_count
        ));
    }
    if let Some(reason) = &report.profile.chord_limit_reason {
        degraded_reasons.push(reason.clone());
    }
    let degraded = !degraded_reasons.is_empty();
    let degraded_reason = if degraded {
        Some(degraded_reasons.join("; "))
    } else {
        None
    };

    let text_summary = format!(
        "imported a {:.1} x {:.1} mm DXF profile set from {origin}: {} closed loop(s) ({} outer, {} hole), exact \
         area {:.6} mm^2, bbox [{:.6}, {:.6}]..[{:.6}, {:.6}] mm, {} entity record(s), {} extrusion profile(s)",
        report.profile.bbox_max[0] - report.profile.bbox_min[0],
        report.profile.bbox_max[1] - report.profile.bbox_min[1],
        report.profile.loops.len(),
        report.profile.region_count,
        report.profile.hole_count,
        report.profile.net_area_mm2,
        report.profile.bbox_min[0],
        report.profile.bbox_min[1],
        report.profile.bbox_max[0],
        report.profile.bbox_max[1],
        report.entities.len(),
        report.profile.extrusion_profiles.len(),
    );

    let mut payload = json!({
        "format": "DXF",
        "payload_origin": origin,
        "payload_bytes": bytes.len(),
        // D17-shaped honesty: this result is a 2D sketch profile, not a B-Rep, and the exactness of
        // the area is stated explicitly rather than left to the reader.
        "profile_representation": "EXACT_LINE_AND_ARC_PROFILE",
        "degraded": degraded,
        "degraded_reason": degraded_reason,
        "accuracy": {
            "kind": "EXACT",
            "chord_tolerance_mm": report.profile.chord_tolerance_mm,
            "note": "the reported area/perimeter are integrated in closed form over the exact lines and arcs; \
                     the chord tolerance applies only to the tessellated extrusion polygons",
        },
        // Profile summary.
        "profile_count": report.profile.loops.len(),
        "region_count": report.profile.region_count,
        "hole_count": report.profile.hole_count,
        "area_mm2": report.profile.net_area_mm2,
        // A DXF drawing is 2D, so the drawing's bounding box is the profile's box.
        "bbox_min_mm": report.profile.bbox_min,
        "bbox_max_mm": report.profile.bbox_max,
        "perimeter_mm": report.profile.perimeter_mm,
        "extrusion_profile_count": report.profile.extrusion_profiles.len(),
        // Source accounting.
        "entity_counts": report.entity_counts,
        "layer_counts": report.layer_counts,
        "entity_record_count": report.entities.len(),
        "skipped_layer_entity_count": report.skipped_layer_entity_count,
        "skipped_non_geometric_count": report.skipped_non_geometric_count,
        "acad_version": report.acad_version,
        "insunits_code": report.insunits_code,
        "source_units": report.source_units,
        "units_source": report.units_source,
        "length_scale_to_mm": report.length_scale_to_mm,
        "out_of_plane_entity_count": report.out_of_plane_entity_count,
        "duplicate_segment_count": report.duplicate_segment_count,
        "arc_chord_total": report.profile.loops.iter().map(|loop_| loop_.chord_count).sum::<usize>(),
        "units": { "length": "mm", "area": "mm^2" },
        "workspace_effect": "none: a drawing import produces a sketch profile and does not allocate a solid \
                             handle or replace the active body",
    });
    let profile = profile_loops_json(&report.profile);
    if let Some(map) = payload.as_object_mut() {
        if let Some(profile_map) = profile.as_object() {
            for (key, value) in profile_map {
                map.insert(key.clone(), value.clone());
            }
        }
    }
    Ok(tool_ok(tool, SOURCE_KERNEL, payload, Some(text_summary)))
}

/// Build the IGES import response from payload bytes.
///
/// Shared by the MCP tool and `POST /api/import/igs`.
pub fn import_iges_bytes(
    state: &mut McpWorkspaceState,
    tool: &str,
    bytes: &[u8],
    origin: &str,
) -> Result<Value, String> {
    let _ = &state;
    let text = std::str::from_utf8(bytes).map_err(|error| {
        format!(
            "the IGES payload is not valid UTF-8 text ({error}); an IGES-5 file is fixed-column ASCII and a binary \
             IGES must be re-exported as ASCII"
        )
    })?;
    let report = aether_kernel::iges_import::import_iges_curves(text)
        .map_err(|error| format!("the IGES drawing could not be imported: {error}"))?;

    let mut degraded_reasons: Vec<String> = Vec::new();
    if report.not_converted_curve_count > 0 {
        degraded_reasons.push(format!(
            "{} b-spline (type 126) curve(s) were counted but not converted into profile segments; the profile \
             below therefore does not include them",
            report.not_converted_curve_count
        ));
    }
    if report.bbox_includes_control_polygons {
        degraded_reasons.push(
            "the reported bounding box includes the control polygons of type 126 curves (a conservative hull \
             bound, not the exact curve extent)"
                .to_string(),
        );
    }
    if let Some(reason) = &report.planar_profile_unavailable_reason {
        degraded_reasons.push(reason.clone());
    }
    if let Some(reason) = &report.declaration_mismatch {
        degraded_reasons.push(reason.clone());
    }
    let degraded = !degraded_reasons.is_empty();
    let degraded_reason = if degraded {
        Some(degraded_reasons.join("; "))
    } else {
        None
    };

    let mut skipped = serde_json::Map::new();
    for (entity_type, count) in &report.skipped_entity_type_counts {
        skipped.insert(entity_type.to_string(), json!(count));
    }

    let sections = json!({
        "start_records": report.sections.start_records,
        "global_records": report.sections.global_records,
        "directory_records": report.sections.directory_records,
        "parameter_records": report.sections.parameter_records,
        "terminator_records": report.sections.terminator_records,
        "declared_counts": report.sections.declared,
    });

    let area = report.area_mm2();
    let text_summary = format!(
        "imported {} IGES curve entity/entities from {origin}: {} line(s), {} circular arc(s), {} b-spline \
         curve(s); {} transformation matrix/matrices applied to {} curve(s); {} closed loop(s), area {}",
        report.curve_count,
        report.line_count,
        report.arc_count,
        report.nurbs_curve_count,
        report.transformation_count,
        report.transformed_curve_count,
        report.closed_loop_count(),
        match area {
            Some(area) => format!("{area:.6} mm^2"),
            None => "unavailable (no closed planar profile)".to_string(),
        }
    );

    let mut payload = json!({
        "format": "IGES",
        "payload_origin": origin,
        "payload_bytes": bytes.len(),
        "profile_representation": "EXACT_LINE_AND_ARC_PROFILE",
        "degraded": degraded,
        "degraded_reason": degraded_reason,
        "accuracy": {
            "kind": "EXACT",
            "note": "line and circular-arc geometry is read exactly from its IGES parameters; type 126 b-spline \
                     curves are counted but not converted (the profile representation is exact lines and arcs)",
        },
        // Curve accounting — the entity count the M05/M26 gate asserts on.
        "curve_count": report.curve_count,
        "line_count": report.line_count,
        "arc_count": report.arc_count,
        "nurbs_curve_count": report.nurbs_curve_count,
        "composite_curve_count": report.composite_curve_count,
        "composite_member_count": report.composite_member_count,
        "transformation_count": report.transformation_count,
        "transformed_curve_count": report.transformed_curve_count,
        "not_converted_curve_count": report.not_converted_curve_count,
        "skipped_entity_type_counts": skipped,
        // Geometry.
        "bbox_min_mm": report.bbox_min,
        "bbox_max_mm": report.bbox_max,
        "bbox_includes_control_polygons": report.bbox_includes_control_polygons,
        "total_length_mm": report.total_length_mm,
        "closed_loop_count": report.closed_loop_count(),
        "planar_profile_available": report.planar_profile.is_some(),
        "planar_profile_unavailable_reason": report.planar_profile_unavailable_reason,
        "open_curve_chain_count": report.open_curve_chain_count,
        "open_curve_gap_max_mm": report.open_curve_gap_max_mm,
        "duplicate_segment_count": report.duplicate_segment_count,
        // Source accounting.
        "sections": sections,
        "declaration_mismatch": report.declaration_mismatch,
        "source_units": report.source_units,
        "units_source": report.units_source,
        "length_scale_to_mm": report.length_scale_to_mm,
        "units": { "length": "mm", "area": "mm^2" },
        "workspace_effect": "none: a drawing import produces a sketch profile and does not allocate a solid \
                             handle or replace the active body",
    });
    match area {
        Some(area) => {
            payload["area_mm2"] = json!(area);
        }
        None => {
            payload["area_mm2"] = Value::Null;
        }
    }
    if let Some(profile) = &report.planar_profile {
        let profile_json = profile_loops_json(profile);
        if let (Some(map), Some(profile_map)) = (payload.as_object_mut(), profile_json.as_object()) {
            for (key, value) in profile_map {
                map.insert(key.clone(), value.clone());
            }
        }
        payload["profile_count"] = json!(profile.loops.len());
    } else {
        payload["profile_count"] = json!(0);
    }
    Ok(tool_ok(tool, SOURCE_KERNEL, payload, Some(text_summary)))
}

/// Read the optional `layers` argument of `aether_import_dxf`.
fn dxf_layer_filter(tool: &str, args: &Value) -> Result<Option<Vec<String>>, Value> {
    match args.get("layers") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => {
            let mut layers = Vec::with_capacity(items.len());
            for item in items {
                match item.as_str() {
                    Some(layer) if !layer.trim().is_empty() => layers.push(layer.to_string()),
                    _ => {
                        return Err(tool_unsupported(
                            tool,
                            "`layers` must be an array of non-empty layer names",
                            "pass e.g. [\"VISIBLE_OUTLINE\"], or omit the argument to read every layer",
                        ))
                    }
                }
            }
            if layers.is_empty() {
                return Err(tool_unsupported(
                    tool,
                    "`layers` was an empty array, which would exclude every entity",
                    "pass at least one layer name, or omit the argument to read every layer",
                ));
            }
            Ok(Some(layers))
        }
        Some(_) => Err(tool_unsupported(
            tool,
            "`layers` must be an array of layer-name strings",
            "pass e.g. [\"VISIBLE_OUTLINE\"], or omit the argument to read every layer",
        )),
    }
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

pub fn dispatch_mcp_tool(state: &mut McpWorkspaceState, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        // ------------------------------------------------------------------
        // 1. Source evaluation
        // ------------------------------------------------------------------
        "aether_apply_code_patch" => {
            // WP-D1 / M07: an optional material density travels with the evaluation, so the
            // snapshots produced below can carry mass properties. Omitting the argument keeps the
            // current assignment; null resets it to the documented default material (structural
            // steel, 7850 kg/m³), which the snapshots then label `density_source=assumed_default`.
            if let Some(value) = args.get("density_kg_m3") {
                let requested = if value.is_null() {
                    None
                } else {
                    match value.as_f64() {
                        Some(density) => Some(density),
                        None => {
                            return Ok(tool_unsupported(
                                name,
                                "density_kg_m3 must be a finite number > 0 in kg/m^3, or null to clear the assignment",
                                "pass e.g. 7850 for steel, or null to clear the workspace material",
                            ));
                        }
                    }
                };
                if let Err(reason) = state.kernel.set_mass_density_kg_m3(requested) {
                    return Ok(tool_unsupported(
                        name,
                        format!("the kernel rejected the material density: {reason}"),
                        "pass a finite density_kg_m3 > 0 in kg/m^3",
                    ));
                }
                // The mass fields of a cached snapshot depend on the material density (WP-D1/M07):
                // the incremental DAG cache is keyed by the source only, so a density change must
                // invalidate it. Otherwise a cache hit would re-serve snapshots built at the
                // previous material while `aether_mass_properties` reports the new one.
                state
                    .evaluator
                    .lock()
                    .map_err(|_| "evaluator lock poisoned".to_string())?
                    .clear_cache();
            }
            let src = args["source_code"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| state.source_code.clone());
            if src.trim().is_empty() {
                return Ok(tool_unsupported(
                    name,
                    "no .aether source code was supplied and the workspace has no loaded source",
                    "pass a non-empty source_code string",
                ));
            }
            let ast = parse_aether_module(&src).map_err(|d| d.to_string())?;
            // S02 / WP-SLIE: a program with no geometry pipeline (e.g. only comments, or nothing
            // but whitespace) used to be answered `200` with zero snapshots — a successful-looking
            // evaluation of nothing. "The model is empty" and "the model evaluated" must be
            // distinguishable, so an empty program is an explicit refusal that names the cause.
            if ast.features.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "the source declares no geometry pipeline (feature_count=0, sketch_count={}, \
                         part_count={}); an empty program is not a model and is not evaluated as one",
                        ast.sketches.len(),
                        ast.parts.len()
                    ),
                    "add at least one `let <name> = <feature>(...)` pipeline (e.g. \
                     `let b = box(dx = 10mm, dy = 10mm, dz = 10mm);`), or remove the request",
                ));
            }
            // WP-I2 / M09: a malformed tolerance or GD&T declaration fails the patch here, before
            // any consumer could silently ignore it (register M09: the tolerance used to be pure
            // metadata that nothing validated or consumed).
            ToleranceModel::from_module(&ast).map_err(|reason| format!("invalid tolerance model: {reason}"))?;
            pmi_from_module(&ast).map_err(|reason| format!("invalid PMI annotation: {reason}"))?;
            let report = state
                .evaluator
                .lock()
                .map_err(|_| "evaluator lock poisoned".to_string())?
                .evaluate(&ast, &state.kernel)?;
            let step_count = report.snapshots.len();
            let cache_hits = report.cache_hits;
            let kernel_calls = report.kernel_calls;
            let final_handle = report.final_handle;
            // WP-SLIE / register S11: a single-part program with several unconsumed root bodies is
            // a multi-body workspace. The evaluator reports every root body (no silent drop); the
            // aggregate snapshot is appended to the HTTP snapshot list by `server.rs`, while the
            // timeline state below keeps the real feature steps.
            state.multi_body_aggregate = report.multi_body;
            state.source_code = src;
            state.snapshots = report.snapshots;
            // WP-W10 / K1: a fresh evaluation is an untruncated workspace again — the archive of a
            // previous rollback no longer describes this source, and the named-body map is exactly
            // this program's `let` bodies.
            state.rollback_source = None;
            state.rollback_step = None;
            state.named_solids = report.solids;
            // S12: the audit must distinguish a manufactured part body from an auxiliary solid that
            // exists only as a boolean `tool`; the feature DAG is the only place that knows.
            state.snapshot_roles = classify_snapshot_body_roles(&ast, step_count);
            // S12/S09: the audit judges a fillet against its *request* (radius + selector), which is
            // only recoverable from the source the evaluator just ran.
            state.snapshot_fillet_requests = classify_snapshot_fillet_requests(&ast, step_count);
            state.last_final_handle = final_handle;
            state.active_step_index = step_count.saturating_sub(1);
            let audit = GeometryHealthAuditor::audit_timeline_with_context(
                &state.snapshots,
                &state.snapshot_roles,
                &state.snapshot_fillet_requests,
            );
            let issues = audit.issues;
            let mut payload = json!({
                "step_count": step_count,
                "cache_hits": cache_hits,
                "kernel_calls": kernel_calls,
                "final_handle": final_handle,
                "health_issues": issues,
                "tool_body_steps": audit.tool_body_steps,
                "not_audited_as_part": audit.not_audited_as_part,
                "fillet_checks": audit.fillet_checks,
            });
            let mut summary = format!(
                "Evaluated {} step(s) on {} ({} cache hit(s), {} kernel call(s)).",
                step_count,
                workspace_kernel_label(),
                cache_hits,
                kernel_calls
            );
            if let Some(aggregate) = &state.multi_body_aggregate {
                payload["degraded"] = json!(true);
                payload["degraded_reason"] = json!(aggregate.reason);
                payload["multi_body"] = json!({
                    "body_count": aggregate.bodies.len(),
                    "bodies": aggregate.bodies.iter().map(|body| json!({
                        "name": body.name,
                        "handle": body.handle,
                        "volume_mm3": body.volume_mm3,
                    })).collect::<Vec<_>>(),
                    "aggregate_volume_mm3": aggregate.total_volume_mm3,
                    "degraded": true,
                    "degraded_reason": aggregate.reason,
                });
                summary.push_str(&format!(
                    " The program leaves {} independent root bodies ({}); the workspace reports the \
                     aggregate {:.6} mm^3 (sum of each body), flagged degraded: a single solid handle \
                     does not represent a compound. Combine them with boolean_union to export one body.",
                    aggregate.bodies.len(),
                    aggregate
                        .bodies
                        .iter()
                        .map(|body| body.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    aggregate.total_volume_mm3
                ));
            }
            Ok(tool_ok(name, SOURCE_KERNEL, payload, Some(summary)))
        }
        "aether_inspect_ast_and_params" => {
            if state.source_code.trim().is_empty() {
                return Ok(tool_ok(
                    name,
                    SOURCE_WORKSPACE,
                    json!({ "params": [], "feature_count": 0, "source_char_count": 0, "source_loaded": false }),
                    Some("No .aether source is loaded; nothing to inspect.".to_string()),
                ));
            }
            let ast = parse_aether_module(&state.source_code)
                .map_err(|d| format!("stored source can no longer be parsed: {}", d))?;
            let params = ast.to_ui_parameters();
            let feature_count = ast.features.len();
            // WP-I2 / M09: the model snapshot's tolerance half plus the inspection table. The
            // tolerance model is validated (malformed declarations are an `Err`, never silently
            // dropped) and the inspection plan says how each band has to be measured.
            let tolerance_model = tolerance_model_of_source(&state.source_code)?;
            let pmi = pmi_from_module(&ast)?;
            let planning = inspection_plan(&tolerance_model);
            let pmi_entity_count = pmi.annotations.len() + tolerance_model.dimensional_size_pmi().len();
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "params": params,
                    "feature_count": feature_count,
                    "source_char_count": state.source_code.chars().count(),
                    "source_loaded": true,
                    "tolerance_model": {
                        "schema_version": tolerance_model.schema_version,
                        "parameter_count": tolerance_model.parameters.len(),
                        "parameters": tolerance_model.parameters,
                        "note": "one row per `@param` that declares a tolerance band; a nominal-only \
                                 parameter has no row and no PMI entity",
                    },
                    "inspection_plan": planning,
                    "pmi": {
                        "entity_count": pmi_entity_count,
                        "interpreted": pmi.interpreted,
                        "ignored": pmi.ignored,
                        "profile": "AETHER PMI subset: DATUM_FEATURE / GEOMETRIC_TOLERANCE / \
                                    DIMENSIONAL_SIZE_WITH_PATH attached to the AP242 shape representation",
                    },
                }),
                Some(format!(
                    "Parsed {} parameter(s) and {} feature pipeline(s); {} toleranced parameter(s), \
                     {} inspection row(s), {} PMI entity(ies).",
                    params.len(),
                    feature_count,
                    tolerance_model.parameters.len(),
                    planning.len(),
                    pmi_entity_count
                )),
            ))
        }
        "aether_rollback_to_feature" => {
            if state.snapshots.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    "the constructive timeline is empty, so there is no step to roll back to",
                    "call aether_apply_code_patch first",
                ));
            }
            let Some(requested) = args["step_index"].as_u64() else {
                return Ok(tool_unsupported(
                    name,
                    "step_index is required (non-negative integer)",
                    "pass step_index between 0 and the last snapshot index",
                ));
            };
            let requested = requested as usize;
            let last = state.snapshots.len() - 1;
            // S07: an out-of-range step index used to be silently clamped to the last step
            // (`requested.min(last)`); it must be an explicit error that reports both the
            // requested index and the supported range.
            if requested > last {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "step_index {requested} is out of range: the timeline has {} step(s), so the valid range is 0..={last}",
                        state.snapshots.len()
                    ),
                    format!("pass step_index between 0 and {last} (the last constructive step)"),
                ));
            }
            let feature = state.snapshots[requested].feature_name.clone();
            let span_end = state.snapshots[requested].source_span.end_byte;
            // The full source a truncation starts from: while the workspace is rolled back its own
            // `source_code` is already a prefix, so the span offsets must be applied to the archive.
            let base_source = match &state.rollback_source {
                Some(full) => full.clone(),
                None => state.source_code.clone(),
            };
            // WP-W10 / K1: `step_index == the last step` of an *untruncated* workspace is a no-op —
            // the workspace already is that timeline, so nothing is re-evaluated and nothing is
            // truncated (the reported byte count is the length of the untouched source).
            if requested == last && state.rollback_step.is_none() {
                let handle = state.last_final_handle;
                return Ok(tool_ok(
                    name,
                    SOURCE_WORKSPACE,
                    json!({
                        "requested_step_index": requested,
                        "active_step_index": requested,
                        "clamped": false,
                        "step_count": state.snapshots.len(),
                        "feature_name": feature,
                        "rolled_back": false,
                        "source_truncated_to_bytes": state.source_code.len(),
                        "source_span_end_byte": span_end,
                        "semicolon_synthesized": false,
                        "final_handle_present": handle.is_some(),
                        "final_handle": handle,
                        "volume_after_mm3": measured_final_volume_mm3(state),
                        "archived_step_volume_mm3": state.snapshots[requested].volume_after_mm3,
                        "timeline_truncated": false,
                        "note": "the workspace already ends at this step, so the request is a no-op: \
                                 the source, the timeline and the final solid are unchanged",
                    }),
                    Some(format!(
                        "Step {requested} ('{feature}') is already the last step of the workspace; nothing \
                         was rolled back and the source was not touched."
                    )),
                ));
            }
            // WP-W10 / K1: the rollback is a **timeline truncation**, not a cursor move. The step's
            // source span ends on the last token of its call (`)`), i.e. *before* the statement's
            // terminator — measured on the shipped lexer, not assumed. The truncated program is then
            // re-evaluated and *that* result becomes the workspace, so every solid-reading tool
            // (mass, export, DFM, analyst channels) answers for step N.
            let (prefix, semicolon_synthesized) = match truncated_statement(&base_source, span_end) {
                Ok(value) => value,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        format!("step {requested} cannot be turned into a source prefix: {reason}"),
                        "the rollback needs the step's source span to end on a complete statement of the \
                         loaded source; re-evaluate the model with aether_apply_code_patch and retry",
                    ))
                }
            };
            let ast = match parse_aether_module(&prefix) {
                Ok(ast) => ast,
                Err(diagnostic) => {
                    return Ok(tool_unsupported(
                        name,
                        format!(
                            "the source truncated at step {requested} does not parse ({diagnostic}); the \
                             workspace was left untouched"
                        ),
                        "the step's source span does not end on a parseable statement; roll back to a step \
                         whose statement boundary is complete, or re-apply the source",
                    ))
                }
            };
            if ast.features.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "the source truncated at step {requested} declares no geometry pipeline, so there is \
                         no solid to make the workspace's result"
                    ),
                    "roll back to a step that belongs to a `let <name> = <feature>(...)` pipeline",
                ));
            }
            let report = match state
                .evaluator
                .lock()
                .map_err(|_| "evaluator lock poisoned".to_string())?
                .evaluate(&ast, &state.kernel)
            {
                Ok(report) => report,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        format!(
                            "the source truncated at step {requested} cannot be evaluated: {reason}; the \
                             workspace was left untouched"
                        ),
                        "the truncated program must be a complete, evaluable prefix of the loaded model; \
                         roll back to a step whose statement ends a `let` pipeline",
                    ))
                }
            };
            // Honesty guard (D17): a truncation that does not *reproduce* the archived step would
            // silently roll back to a different geometry than the timeline recorded. The step list
            // must match exactly, and the replayed volume must agree with the snapshot's own
            // `volume_after_mm3` to within the 1e-6 relative budget of an fp re-derivation.
            if report.snapshots.len() != requested + 1 {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "truncating at step {requested} re-evaluated to {} step(s) instead of {}; the \
                         rollback would not land on the requested step",
                        report.snapshots.len(),
                        requested + 1
                    ),
                    "re-evaluate the model with aether_apply_code_patch (the workspace timeline and the \
                     source are out of sync) and retry the rollback",
                ));
            }
            let archived_volume = state.snapshots[requested].volume_after_mm3;
            let replayed_volume = report.snapshots[requested].volume_after_mm3;
            let divergence = (replayed_volume - archived_volume).abs();
            if divergence > 1e-6 * archived_volume.abs().max(1.0) {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "truncating at step {requested} re-evaluated to {replayed_volume:.9} mm^3 while the \
                         timeline recorded {archived_volume:.9} mm^3 for that step (|Δ| = {divergence:.9} \
                         mm^3); the replay does not reproduce the step, so it is not reported as a rollback"
                    ),
                    "re-evaluate the model with aether_apply_code_patch and retry; a step whose prefix \
                     evaluates to different geometry cannot be rolled back to honestly",
                ));
            }
            let step_count = report.snapshots.len();
            let final_handle = report.final_handle;
            let volume_after = final_handle.and_then(|handle| {
                state
                    .kernel
                    .solid_metrics(handle)
                    .ok()
                    .map(|metrics| metrics.volume_mm3)
            });
            // `rolled_back` must mean "the workspace really changed". Rolling forward to the last
            // step after an earlier truncation does change it; repeating the *same* rollback does
            // not (same prefix, same cursor), and that is reported as `rolled_back: false` instead
            // of a second success.
            let changed = state.active_step_index != requested || state.source_code != prefix;
            // A rollback to the final step puts the workspace back on its complete timeline, so the
            // truncation archive is retired: the workspace is no longer truncated.
            let at_end = requested == last;
            state.rollback_source = if at_end { None } else { Some(base_source) };
            state.rollback_step = if at_end { None } else { Some(requested) };
            state.source_code = prefix;
            state.last_final_handle = final_handle;
            state.active_step_index = requested;
            state.multi_body_aggregate = report.multi_body;
            state.named_solids = report.solids;
            debug_assert_eq!(
                state.source_code.len(),
                span_end + usize::from(semicolon_synthesized),
                "the truncated source must be exactly the step's span plus the synthesized terminator"
            );
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "requested_step_index": requested,
                    "active_step_index": requested,
                    "clamped": false,
                    "step_count": step_count,
                    "feature_name": feature,
                    "rolled_back": changed,
                    "source_truncated_to_bytes": state.source_code.len(),
                    "source_span_end_byte": span_end,
                    "semicolon_synthesized": semicolon_synthesized,
                    "final_handle_present": final_handle.is_some(),
                    "final_handle": final_handle,
                    "volume_after_mm3": volume_after,
                    "archived_step_volume_mm3": archived_volume,
                    "timeline_truncated": !at_end,
                    "note": format!(
                        "the constructive timeline was truncated to step {requested}; the workspace source \
                         now ends at that statement and the workspace's final solid is that step's result"
                    ),
                }),
                Some(format!(
                    "Rolled back to step {requested} ('{feature}'): the source was truncated to \
                     {} byte(s) and re-evaluated to {step_count} step(s); the workspace solid now measures \
                     {} mm^3.",
                    state.source_code.len(),
                    volume_after
                        .map(|v| format!("{v:.6}"))
                        .unwrap_or_else(|| "n/a".to_string())
                )),
            ))
        }
        // ------------------------------------------------------------------
        // 1b. Multi-body interference (WP-W10 / K1)
        // ------------------------------------------------------------------
        "aether_check_interference" => {
            // The named bodies of the last evaluation. `last_final_handle` only remembers one solid,
            // so this channel is addressed through `named_solids` (see the field's docs).
            if state.named_solids.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    "the workspace holds no evaluated *named* body, so no body pair can be checked for \
                     interference (a solid imported with aether_import_step carries no `let` name)",
                    "call aether_apply_code_patch with a program whose `let` bodies you want to compare, \
                     e.g. `let a = box(...); let b = box(...) |> translate(dx = 10mm);`",
                ));
            }
            let mut requested: Vec<String> = Vec::new();
            match args.get("parts") {
                None | Some(Value::Null) => {}
                Some(Value::Array(items)) => {
                    for item in items {
                        let Some(text) = item.as_str() else {
                            return Ok(tool_unsupported(
                                name,
                                "parts must be an array of `let` body names (strings)",
                                "pass e.g. [\"a\", \"b\"], or omit parts to check every named solid",
                            ));
                        };
                        if !requested.iter().any(|existing| existing == text) {
                            requested.push(text.to_string());
                        }
                    }
                }
                Some(_) => {
                    return Ok(tool_unsupported(
                        name,
                        "parts must be an array of `let` body names (strings)",
                        "pass e.g. [\"a\", \"b\"], or omit parts to check every named solid",
                    ))
                }
            }
            let mut known: Vec<String> = state.named_solids.keys().cloned().collect();
            known.sort();
            let unknown: Vec<String> = requested
                .iter()
                .filter(|candidate| !state.named_solids.contains_key(candidate.as_str()))
                .cloned()
                .collect();
            if !unknown.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "unknown `let` body name(s): {}; the workspace declares {}",
                        unknown.join(", "),
                        known.join(", ")
                    ),
                    format!(
                        "pass a subset of the declared bodies ({}), or omit `parts` to check all of them",
                        known.join(", ")
                    ),
                ));
            }
            let names: Vec<String> = if requested.is_empty() { known.clone() } else { requested };
            if names.len() < 2 {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "a single body cannot interfere with itself; declare two `let` bodies ({} named \
                         body/bodies available: {})",
                        state.named_solids.len(),
                        known.join(", ")
                    ),
                    "add a second `let` body (e.g. the same feature translated by a gap) or pass `parts` \
                     naming at least two of the declared bodies",
                ));
            }
            // Tessellate every named body through its owning backend. The triangle mesh is the
            // narrow-phase input; a body the backend cannot mesh keeps its *real* bounding box, so
            // the report degrades to its documented `partial_bbox_fallback` instead of claiming a
            // precision the workspace does not have.
            let mut parts: Vec<aether_assembly::interference::PartMesh> = Vec::with_capacity(names.len());
            let mut part_rows: Vec<Value> = Vec::with_capacity(names.len());
            let mut mesh_errors: Vec<String> = Vec::new();
            for body in &names {
                let handle = state.named_solids[body];
                let metrics = match state.kernel.solid_metrics(handle) {
                    Ok(metrics) => metrics,
                    Err(reason) => {
                        return Ok(tool_unsupported(
                            name,
                            format!(
                                "body '{body}' (handle {handle}) cannot be measured by the workspace \
                                 kernel: {reason}"
                            ),
                            "re-evaluate the model with aether_apply_code_patch; an unmeasured body is not \
                             reported as interference-free",
                        ))
                    }
                };
                let (triangles, mesh_state, mesh_error) = match state.kernel.solid_mesh(handle) {
                    Ok(mesh) => match mesh_to_triangles(&mesh) {
                        // A mesh channel that answers with zero triangles is *not* an exact mesh:
                        // the pair is then only checked on the bounding box, and that is reported.
                        Ok(triangles) if triangles.is_empty() => {
                            let reason = "the backend returned a mesh with no triangle".to_string();
                            mesh_errors.push(format!("{body}: {reason}"));
                            (Vec::new(), "bbox_only", json!(reason))
                        }
                        Ok(triangles) => (triangles, "triangle_mesh", Value::Null),
                        Err(reason) => {
                            mesh_errors.push(format!("{body}: {reason}"));
                            (Vec::new(), "bbox_only", json!(reason))
                        }
                    },
                    Err(reason) => {
                        mesh_errors.push(format!("{body}: {reason}"));
                        (Vec::new(), "bbox_only", json!(reason))
                    }
                };
                part_rows.push(json!({
                    "name": body,
                    "handle": handle,
                    "triangles": triangles.len(),
                    "bbox_min_mm": metrics.bbox_min_mm,
                    "bbox_max_mm": metrics.bbox_max_mm,
                    "mesh": mesh_state,
                    "mesh_error": mesh_error,
                }));
                parts.push(aether_assembly::interference::PartMesh::new(
                    body.clone(),
                    triangles,
                    aether_assembly::interference::Aabb {
                        min: metrics.bbox_min_mm,
                        max: metrics.bbox_max_mm,
                    },
                ));
            }
            let report = aether_assembly::interference::interference_report(&parts);
            let body_count = parts.len();
            let pair_count = report.pairs.len();
            let total_volume = report.interference_volume_mm3;
            let clearance = report.min_distance_mm;
            let accuracy = report.distance_accuracy.clone();
            let mut payload = json!({
                "part_count": body_count,
                "part_names": names,
                "parts": part_rows,
                "report": serde_json::to_value(&report)
                    .map_err(|error| format!("the interference report cannot be serialised: {error}"))?,
                "mesh_missing": mesh_errors,
                "note": "each named body is tessellated by its owning backend and the triangle meshes are \
                         compared by aether_assembly::interference::interference_report; that report's \
                         fields are passed through unchanged, and an empty `pairs` list is a clearance \
                         verdict only when report.distance_accuracy says the meshes were exact",
            });
            if !mesh_errors.is_empty() {
                // Explicitly degraded: name the bodies that fell back to their bounding box.
                payload["degraded"] = json!(true);
                payload["degraded_reason"] = json!(format!(
                    "{} body/bodies carry no triangle mesh, so their pairs were evaluated on bounding \
                     boxes only (distance_accuracy = {accuracy})",
                    mesh_errors.len()
                ));
            }
            let summary = match (pair_count, clearance) {
                (0, Some(distance)) => format!(
                    "Checked {body_count} named bodies: no interfering pair; the closest pair is \
                     {distance:.6} mm apart."
                ),
                (0, None) => {
                    format!("Checked {body_count} named bodies: no interfering pair and no body pair to measure.")
                }
                (pairs, _) => format!(
                    "Checked {body_count} named bodies: {pairs} interfering pair(s), total interference \
                     volume {total_volume:.6} mm^3."
                ),
            };
            Ok(tool_ok(name, SOURCE_KERNEL, payload, Some(summary)))
        }
        // ------------------------------------------------------------------
        // 2. Topology / measurement
        // ------------------------------------------------------------------
        "aether_query_topology_selector" => {
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to query",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            let feat = args["feature_name"].as_str().unwrap_or("");
            let sel = SemanticSelectorContract {
                domain: TopologyDomain::Faces,
                predicate: if feat.is_empty() {
                    SemanticPredicateContract::SurfaceKind(aether_contracts::SurfaceTypeTag::Any)
                } else {
                    SemanticPredicateContract::FromFeature {
                        feature_name: feat.to_string(),
                    }
                },
            };
            let handle = state
                .last_final_handle
                .ok_or_else(|| "missing solid handle".to_string())?;
            let ids = state.kernel.query_selector(handle, &sel)?;
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "selector_domain": "faces",
                    "feature_name": if feat.is_empty() { Value::Null } else { json!(feat) },
                    "matched_count": ids.len(),
                    "matched_ids": ids,
                    "solid": view.name,
                }),
                Some(format!("Selector matched {} face(s).", ids.len())),
            ))
        }
        "aether_measure_spatial_distance" => {
            // WP-18.2 / M17: face-pair minimum distance (the GUI's `context.faces.minDistance` and the
            // CLI's `measure --faces a,b`). The measurement runs on the exact drafting B-Rep of the
            // owning backend, so it answers for an OCCT-owned handle too; a backend that can only
            // bound the distance says so instead of presenting the bound as the measure.
            let face_a = args.get("face_a").and_then(Value::as_u64);
            let face_b = args.get("face_b").and_then(Value::as_u64);
            if face_a.is_some() || face_b.is_some() {
                let (Some(face_a), Some(face_b)) = (face_a, face_b) else {
                    return Ok(tool_unsupported(
                        name,
                        "face_a and face_b must both be given for a face-pair measurement",
                        "pass face_a and face_b (the dense face ids reported by \
                         aether_query_topology_selector / face_metadata)",
                    ));
                };
                let handle = state
                    .last_final_handle
                    .ok_or_else(|| "no evaluated solid is available to measure".to_string())?;
                let face_a = u32::try_from(face_a).map_err(|_| format!("face_a {face_a} does not fit a face id"))?;
                let face_b = u32::try_from(face_b).map_err(|_| format!("face_b {face_b} does not fit a face id"))?;
                let measured = state
                    .kernel
                    .min_distance_subshapes(handle, handle, &[face_a], &[face_b])
                    .map_err(|reason| {
                        // A backend that does not implement the entry (the analytic kernel in a
                        // `--no-default-features` build) is a **capability gap**, and the refusal has
                        // to name it instead of leaving the caller with a bare "not implemented".
                        // A real error (an unknown face id) keeps the kernel's own words untouched.
                        if reason.contains("not implemented") {
                            format!(
                                "the face-pair minimum distance needs a backend that carries the exact B-Rep \
                                 (contract v4.0 `min_distance_subshapes`); this build's kernel answered: {reason}"
                            )
                        } else {
                            reason
                        }
                    })?;
                return Ok(tool_ok(
                    name,
                    SOURCE_KERNEL,
                    json!({
                        "quantity": "faces.min_distance_mm",
                        "distance_mm": measured.distance_mm,
                        "point_a_mm": measured.point_a_mm,
                        "point_b_mm": measured.point_b_mm,
                        "face_a": measured.face_a,
                        "face_b": measured.face_b,
                        "method": measured.method,
                        "exact": measured.exact,
                        "error_bound_mm": measured.error_bound_mm,
                    }),
                    Some(format!(
                        "Face-pair minimum distance = {:.6} mm{}.",
                        measured.distance_mm,
                        if measured.exact {
                            String::new()
                        } else {
                            format!(" (upper bound, +{:.3} mm)", measured.error_bound_mm)
                        }
                    )),
                ));
            }
            let (Some(a), Some(b)) = (parse_point3(&args["point_a"]), parse_point3(&args["point_b"])) else {
                return Ok(tool_unsupported(
                    name,
                    "point_a and point_b must both be finite 3-element [x, y, z] arrays",
                    "pass point_a and point_b, e.g. [[0,0,0],[10,0,0]], or face_a and face_b",
                ));
            };
            let delta = b - a;
            let distance = delta.norm();
            let axis_delta = [delta.x, delta.y, delta.z];
            let dominant = ["x", "y", "z"]
                .into_iter()
                .zip(axis_delta)
                .max_by(|l, r| l.1.abs().partial_cmp(&r.1.abs()).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(label, _)| label)
                .unwrap_or("x");
            let axis_aligned = axis_delta.iter().filter(|v| v.abs() > 1e-9).count() <= 1;
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "point_a_mm": [a.x, a.y, a.z],
                    "point_b_mm": [b.x, b.y, b.z],
                    "delta_mm": axis_delta,
                    "distance_mm": distance,
                    "dominant_axis": dominant,
                    "axis_aligned": axis_aligned,
                }),
                Some(format!("Distance = {:.6} mm.", distance)),
            ))
        }
        "aether_mass_properties" => {
            // WP-D1 / M07: the product-level mass-property exit. Density comes from the call
            // argument, the workspace assignment, or — when neither exists — the documented
            // default material (structural steel, 7850 kg/m³), which the payload labels
            // `density_source=assumed_default` instead of presenting it as a measured material.
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to measure",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            let (density_kg_m3, density_source, density_note) = match args.get("density_kg_m3") {
                Some(value) if !value.is_null() => match value.as_f64() {
                    Some(density) => (density, "argument", None),
                    None => {
                        return Ok(tool_unsupported(
                            name,
                            "density_kg_m3 must be a finite number > 0 in kg/m^3",
                            "pass e.g. 7850 for steel",
                        ))
                    }
                },
                _ => resolve_workspace_density(state),
            };
            let properties = match view.metrics.mass_properties_at(density_kg_m3) {
                Ok(properties) => properties,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        reason,
                        "pass a finite density_kg_m3 > 0 in kg/m^3",
                    ))
                }
            };
            // D17 accuracy statement: say how volume/centroid/inertia were obtained instead of
            // letting the caller guess from the numbers.
            let accuracy = json!({
                "source": properties.accuracy,
                "density": match density_source {
                    "argument" => "density supplied with this call (kg/m^3)",
                    "workspace_assignment" => "density explicitly assigned to the workspace (kg/m^3)",
                    _ => "documented default material assumed (structural steel, 7850 kg/m^3) — an assumption, not a measurement",
                },
                "volume_and_centroid": match properties.accuracy {
                    MassPropertyAccuracy::AnalyticVolumeOnly => "closed-form analytic volume and centroid",
                    MassPropertyAccuracy::BrepIntegration => "real B-Rep boundary integration (OCCT BRepGProp)",
                },
                "inertia": match properties.inertia_world_origin_kg_m2 {
                    Some(_) => "real B-Rep boundary integration about the world origin (OCCT BRepGProp), kg*m^2",
                    None => "unavailable",
                },
            });
            let inertia_components = properties.inertia_world_origin_kg_m2.map(|tensor| {
                [
                    tensor[0][0],
                    tensor[1][1],
                    tensor[2][2],
                    tensor[0][1],
                    tensor[0][2],
                    tensor[1][2],
                ]
            });
            let inertia_summary = match properties.inertia_world_origin_kg_m2 {
                Some(tensor) => format!(
                    "Ixx={:.9e} Iyy={:.9e} Izz={:.9e} kg*m^2",
                    tensor[0][0], tensor[1][1], tensor[2][2]
                ),
                None => "inertia unavailable (reported as null, never as a zero matrix)".to_string(),
            };
            let text = format!(
                "mass = {:.12} kg at {:.6} kg/m^3 [density source: {density_source}] (volume {:.6} mm^3, \
                 centroid [{:.6}, {:.6}, {:.6}] mm); {inertia_summary}. accuracy: {:?}",
                properties.mass_kg,
                properties.density_kg_m3,
                properties.volume_mm3,
                properties.centroid_mm[0],
                properties.centroid_mm[1],
                properties.centroid_mm[2],
                properties.accuracy
            );
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "volume_mm3": properties.volume_mm3,
                    "centroid_mm": properties.centroid_mm,
                    "density_kg_m3": properties.density_kg_m3,
                    "density_source": density_source,
                    "density_note": density_note,
                    "mass_kg": properties.mass_kg,
                    "inertia_world_origin_kg_m2": properties.inertia_world_origin_kg_m2,
                    "inertia_components_kg_m2": inertia_components,
                    "inertia_components_order": ["Ixx", "Iyy", "Izz", "Ixy", "Ixz", "Iyz"],
                    "inertia_unavailable_reason": properties.inertia_unavailable_reason,
                    "accuracy": accuracy,
                    "units": {
                        "mass": "kg",
                        "density": "kg/m^3",
                        "length": "mm",
                        "inertia": "kg*m^2",
                    },
                }),
                Some(text),
            ))
        }
        "aether_get_spatial_anchors" => {
            // Anchors are written into this same state by the HTTP channel
            // (`POST /api/anchors`, `crates/aether-app/src/server.rs`). An empty list is a
            // real, honest answer — the tool retrieved the host-registered anchors and found
            // none — so it stays `supported: true` and never invents an anchor.
            let count = state.spatial_anchors.len();
            let content_text = if count == 0 {
                "No spatial anchors are registered on this host: register one from the workbench viewport (POST /api/anchors)."
                    .to_string()
            } else {
                format!("{} host-registered spatial anchor(s).", count)
            };
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({ "anchor_count": count, "anchors": state.spatial_anchors }),
                Some(content_text),
            ))
        }
        // ------------------------------------------------------------------
        // 3. Rendering
        // ------------------------------------------------------------------
        "aether_render_multiview_vlm_sheet" => {
            let w = args["width"].as_u64().unwrap_or(1024).clamp(64, 4096) as u32;
            let h = args["height"].as_u64().unwrap_or(1024).clamp(64, 4096) as u32;
            if let Some(snap) = active_snapshot(state) {
                let png = HeadlessVlmSheetRenderer::render_4quad_png(&snap, w, h)?;
                let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
                let mut result = tool_ok(
                    name,
                    SOURCE_KERNEL,
                    json!({
                        "width": w,
                        "height": h,
                        "snapshot_step": snap.step_index,
                        "feature_name": snap.feature_name,
                        "png_bytes": png.len(),
                    }),
                    Some(format!(
                        "Rendered the real 4-quad VLM sheet of step {} ('{}') at {}x{}.",
                        snap.step_index, snap.feature_name, w, h
                    )),
                );
                if let Some(map) = result.as_object_mut() {
                    map.insert(
                        "content".to_string(),
                        json!([{ "type": "image", "data": b64, "mimeType": "image/png" }]),
                    );
                }
                Ok(result)
            } else if args["allow_mock"].as_bool() == Some(true) {
                let snap = mock_demo_snapshot();
                let png = HeadlessVlmSheetRenderer::render_4quad_png(&snap, w, h)?;
                let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
                let mut result = tool_mock(
                    name,
                    "the workspace has no evaluated solid; the caller explicitly opted in via allow_mock=true to the deterministic placeholder box",
                    json!({
                        "width": w,
                        "height": h,
                        "mock_kernel": "DeterministicMockKernel",
                        "png_bytes": png.len(),
                    }),
                    format!("MOCK 4-quad VLM sheet (deterministic placeholder box) at {}x{}. Not derived from a user model.", w, h),
                );
                if let Some(map) = result.as_object_mut() {
                    map.insert(
                        "content".to_string(),
                        json!([{ "type": "image", "data": b64, "mimeType": "image/png" }]),
                    );
                }
                Ok(result)
            } else {
                Ok(tool_unsupported(
                    name,
                    "the workspace has no evaluated solid snapshot to render",
                    "call aether_apply_code_patch first, or pass allow_mock=true to explicitly request the marked placeholder render",
                ))
            }
        }
        "aether_render_section_cut" => {
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to section",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            let (z, z_source) = match args.get("section_z_mm").and_then(Value::as_f64) {
                Some(z) if z.is_finite() => (z, "argument"),
                Some(_) => {
                    return Ok(tool_unsupported(
                        name,
                        "section_z_mm must be a finite number",
                        "pass section_z_mm within the solid's Z range",
                    ))
                }
                None => (
                    (view.metrics.bbox_min_mm[2] + view.metrics.bbox_max_mm[2]) * 0.5,
                    "solid_bbox_midpoint",
                ),
            };
            {
                // WP-K5 / M17: the exact planar section cut is an analytic B-Rep/plane intersection.
                // In the OCCT-mode (default) build it is served through `with_analytic_solid` for
                // analytic-owned handles (contract v3 D10 clarification); an OCCT-owned handle has
                // no analytic representation and gets the explicit refusal below (never a mesh
                // slice masquerading as an exact section).
                let analytic_solid = match active_drafting_solid(state) {
                    Ok(solid) => solid,
                    Err(reason) => {
                        return Ok(drafting_solid_unavailable(
                            name,
                            "the exact planar section cut",
                            &reason,
                        ))
                    }
                };
                let solid = &analytic_solid;
                match slice_solid_at_z(solid, z) {
                    Ok(cut) => {
                        let payload = json!({
                            "section_z_mm": cut.z_mm,
                            "section_z_source": z_source,
                            "area_mm2": cut.area_mm2,
                            "perimeter_mm": cut.perimeter_mm,
                            "contour_count": cut.contours.len(),
                            "contours": cut.contours,
                            "open_polylines": cut.open_polylines,
                            "segment_count": cut.segments,
                            "coplanar_triangles": cut.coplanar_triangles,
                            "bbox_min_mm": cut.bbox_min_mm,
                            "bbox_max_mm": cut.bbox_max_mm,
                            "svg": cut.svg,
                            "solid": view.name,
                        });
                        Ok(tool_ok(
                            name,
                            SOURCE_KERNEL,
                            payload,
                            Some(format!(
                                "Section @ Z={:.3} mm: {} contour(s), area {:.3} mm2, perimeter {:.3} mm.",
                                cut.z_mm,
                                cut.contours.len(),
                                cut.area_mm2,
                                cut.perimeter_mm
                            )),
                        ))
                    }
                    Err(reason) => Ok(tool_unsupported(
                        name,
                        reason,
                        format!(
                            "pass section_z_mm strictly inside the solid Z range [{:.3}, {:.3}] mm",
                            solid.bbox_min[2], solid.bbox_max[2]
                        ),
                    )),
                }
            }
        }
        "aether_audit_geometry_health" => {
            // S12 honesty: auditing nothing is not a healthy verdict. Before this guard an empty
            // timeline answered `200` + `issue_count: 0`, which reads as "geometry is fine".
            if state.snapshots.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated constructive timeline exists, so no geometry could be audited",
                    "call aether_apply_code_patch first; an empty audit is not reported as a healthy model",
                ));
            }
            let audit = GeometryHealthAuditor::audit_timeline_with_context(
                &state.snapshots,
                &state.snapshot_roles,
                &state.snapshot_fillet_requests,
            );
            let audited = state.snapshots.len();
            let excluded = audit.not_audited_as_part.len();
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "issues": audit.issues,
                    "issue_count": audit.issues.len(),
                    "snapshots_audited": audited,
                    // S12: part-volume heuristics were skipped for these constructive tool bodies;
                    // the exclusion is stated instead of being hidden behind a short issue list.
                    "tool_body_steps": audit.tool_body_steps,
                    "not_audited_as_part": audit.not_audited_as_part,
                    // Per-fillet geometric evidence (requested vs measured radius, request fit).
                    // `status: unverifiable` is an explicit unknown, never a silent "healthy".
                    "fillet_checks": audit.fillet_checks,
                }),
                Some(format!(
                    "Audited {} snapshot(s): {} issue(s); {} construction tool body step(s) were not \
                     judged as manufactured parts; {} fillet step(s) checked against their request.",
                    audited,
                    audit.issues.len(),
                    excluded,
                    audit.fillet_checks.len()
                )),
            ))
        }
        "aether_evaluate_surface_continuity" => {
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to evaluate",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            {
                // WP-K5 / M17: G0/G1/G2 continuity is measured on analytic face surfaces and NURBS
                // patches; in the OCCT-mode (default) build those come from the scoped read-only
                // `with_analytic_solid` accessor (contract v3 D10) for analytic-owned handles.
                let analytic_solid = match active_drafting_solid(state) {
                    Ok(solid) => solid,
                    Err(reason) => {
                        return Ok(drafting_solid_unavailable(
                            name,
                            "the analytic G0/G1/G2 surface-continuity evaluation",
                            &reason,
                        ))
                    }
                };
                let solid = &analytic_solid;
                let analytic = evaluate_analytic_continuity(solid);
                let bbox_diag = {
                    let dx = solid.bbox_max[0] - solid.bbox_min[0];
                    let dy = solid.bbox_max[1] - solid.bbox_min[1];
                    let dz = solid.bbox_max[2] - solid.bbox_min[2];
                    (dx * dx + dy * dy + dz * dz).sqrt()
                };
                let (nurbs_patch_count, seams) = match &solid.exact_brep {
                    Some(exact) => {
                        let patches = exact_nurbs_patches(exact);
                        let tolerance = (bbox_diag * 1.0e-3).max(1.0e-6);
                        let seams = evaluate_nurbs_seam_continuity(exact, tolerance, 24);
                        (patches.len(), seams)
                    }
                    None => (0, Vec::new()),
                };
                if analytic.pairs_evaluated == 0 && seams.is_empty() {
                    return Ok(tool_unsupported(
                        name,
                        "the active solid exposes no evaluable seams: every adjacent edge belongs to a NURBS patch without coincident sampled seams",
                        "use a solid built from analytical faces (box / cylinder / drill / fillet) or a multi-patch NURBS loft",
                    ));
                }
                let seam_g1_max = seams.iter().map(|s| s.g1_deg).fold(0.0_f64, f64::max);
                let seam_g0_max = seams.iter().map(|s| s.g0_mm).fold(0.0_f64, f64::max);
                let seam_g2_max = seams.iter().map(|s| s.g2_per_mm).fold(0.0_f64, f64::max);
                let max_g1 = analytic.max_g1_deg.max(seam_g1_max);
                let max_g0 = analytic.max_g0_mm.max(seam_g0_max);
                let g2_values: Vec<f64> = analytic
                    .max_g2_per_mm
                    .into_iter()
                    .chain(std::iter::once(seam_g2_max))
                    .collect();
                let max_g2 = g2_values.iter().copied().fold(0.0_f64, f64::max);
                let pairs: Vec<Value> = analytic
                    .worst_pairs
                    .iter()
                    .map(|p| {
                        json!({
                            "edge_id": p.edge_id,
                            "face_a": p.face_a,
                            "face_b": p.face_b,
                            "g0_mm": p.g0_mm,
                            "g1_deg": p.g1_deg,
                            "g2_per_mm": p.g2_per_mm,
                            "convexity": p.convexity,
                        })
                    })
                    .collect();
                let seam_values: Vec<Value> = seams
                    .iter()
                    .map(|s| {
                        json!({
                            "patch_a": s.patch_a,
                            "patch_b": s.patch_b,
                            "seam_kind": s.seam_kind,
                            "matched_samples": s.matched_samples,
                            "g0_mm": s.g0_mm,
                            "g1_deg": s.g1_deg,
                            "g2_per_mm": s.g2_per_mm,
                        })
                    })
                    .collect();
                Ok(tool_ok(
                    name,
                    SOURCE_KERNEL,
                    json!({
                        "solid": view.name,
                        "max_g0_mm": max_g0,
                        "max_g1_deg": max_g1,
                        "max_g2_per_mm": max_g2,
                        "max_seam_surface_deviation_mm": analytic.max_seam_surface_deviation_mm,
                        "g0_continuous": analytic.g0_continuous && seam_g0_max < 1.0e-4,
                        "g1_continuous": max_g1 < 0.5,
                        "g2_continuous": analytic.g2_continuous && seam_g2_max < 1.0e-6,
                        "analytic": {
                            "pairs_evaluated": analytic.pairs_evaluated,
                            "skipped_edges": analytic.skipped_edges,
                            "max_g0_mm": analytic.max_g0_mm,
                            "max_g1_deg": analytic.max_g1_deg,
                            "max_g2_per_mm": analytic.max_g2_per_mm,
                            "max_seam_surface_deviation_mm": analytic.max_seam_surface_deviation_mm,
                            "pairs": pairs,
                        },
                        "nurbs": {
                            "patch_count": nurbs_patch_count,
                            "seam_count": seams.len(),
                            "seams": seam_values,
                        },
                        "g3": {
                            "evaluated": false,
                            "reason": "G3 requires third-order derivative matching across a shared patch parameterisation; the kernel stores compressed knot vectors without seam-derivative constraints, so no G3 claim is made",
                        },
                    }),
                    Some(format!(
                        "G0 max {:.3e} mm, G1 max {:.3} deg, G2 max {:.3e} 1/mm over {} analytical pair(s) and {} NURBS seam(s).",
                        max_g0, max_g1, max_g2, analytic.pairs_evaluated, seams.len()
                    )),
                ))
            }
        }
        "aether_render_zebra_and_curvature" => {
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available for curvature analysis",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            {
                // WP-K5 / M17: principal/Gaussian curvature and the NURBS patch samples need the
                // analytic surface parameterisation; in the OCCT-mode (default) build they are
                // served through `with_analytic_solid` for analytic-owned handles (contract v3
                // D10) instead of being refused for every handle.
                let analytic_solid = match active_drafting_solid(state) {
                    Ok(solid) => solid,
                    Err(reason) => {
                        return Ok(drafting_solid_unavailable(
                            name,
                            "the analytic NURBS/analytic-surface curvature analysis",
                            &reason,
                        ))
                    }
                };
                let solid = &analytic_solid;
                let patches = sample_nurbs_patch_curvatures(solid, 7);
                let analytic_faces: Vec<Value> = solid
                    .faces
                    .iter()
                    .map(|face| {
                        json!({
                            "face_id": face.face_id,
                            "surface_kind": surface_kind_name(face.surface.kind_tag()),
                            "area_mm2": face.area_mm2,
                            "principal_curvature_max_per_mm": analytic_principal_curvatures(face)
                                .map(|k| k[0].abs().max(k[1].abs())),
                            "gaussian_curvature_per_mm2": analytic_gaussian_curvature(face),
                        })
                    })
                    .collect();
                if patches.is_empty() && analytic_faces.is_empty() {
                    return Ok(tool_unsupported(
                        name,
                        "the active solid exposes neither NURBS patches nor analytical faces",
                        "evaluate a solid first",
                    ));
                }
                let patch_values: Vec<Value> = patches
                    .iter()
                    .map(|p| {
                        json!({
                            "face_id": p.face_id,
                            "samples": p.samples,
                            "gaussian_curvature_min_per_mm2": p.gaussian_min,
                            "gaussian_curvature_max_per_mm2": p.gaussian_max,
                            "mean_curvature_min_per_mm": p.mean_min,
                            "mean_curvature_max_per_mm": p.mean_max,
                            "principal_curvature_max_per_mm": p.principal_max,
                        })
                    })
                    .collect();
                Ok(tool_ok(
                    name,
                    SOURCE_KERNEL,
                    json!({
                        "solid": view.name,
                        "nurbs_patches": patch_values,
                        "nurbs_patch_count": patches.len(),
                        "analytic_faces": analytic_faces,
                        "zebra": {
                            "rasterized": false,
                            "reason": "the MCP surface exposes no raster zebra renderer; curvature is reported numerically instead of drawing stripes",
                        },
                    }),
                    Some(format!(
                        "Curvature sampled from {} NURBS patch(es) and {} analytical face(s).",
                        patches.len(),
                        solid.faces.len()
                    )),
                ))
            }
        }
        // ------------------------------------------------------------------
        // 4. NURBS fitting
        // ------------------------------------------------------------------
        "aether_fit_nurbs_from_point_cloud" => {
            if let Some(grid_value) = args.get("grid").filter(|v| !v.is_null()) {
                let Some(rows) = grid_value.as_array() else {
                    return Ok(tool_unsupported(
                        name,
                        "grid must be an array of rows of [x, y, z] points",
                        "pass grid = [[[x,y,z], ...], ...] with at least a 2x2 layout",
                    ));
                };
                let mut grid: Vec<Vec<Point3<f64>>> = Vec::with_capacity(rows.len());
                for row in rows {
                    let Some(cells) = row.as_array() else {
                        return Ok(tool_unsupported(
                            name,
                            "grid rows must be arrays of [x, y, z] points",
                            "pass a rectangular grid of finite points",
                        ));
                    };
                    let mut parsed = Vec::with_capacity(cells.len());
                    for cell in cells {
                        let Some(point) = parse_point3(cell) else {
                            return Ok(tool_unsupported(
                                name,
                                "grid contains a cell that is not a finite 3-element point",
                                "pass grid = [[[x,y,z], ...], ...]",
                            ));
                        };
                        parsed.push(point);
                    }
                    grid.push(parsed);
                }
                return match fit_bspline_surface_interp(&grid) {
                    Ok((surface, max_residual, rms_residual)) => {
                        let control_points: Vec<Vec<[f64; 3]>> = surface
                            .control_points
                            .iter()
                            .map(|row| row.iter().map(|p| [p.x, p.y, p.z]).collect())
                            .collect();
                        let nu = surface.control_points.len();
                        let nv = surface.control_points[0].len();
                        Ok(tool_ok(
                            name,
                            SOURCE_KERNEL,
                            json!({
                                "fit_kind": "surface_interpolation",
                                "u_degree": surface.u_degree,
                                "v_degree": surface.v_degree,
                                "control_point_grid": [nu, nv],
                                "control_points_mm": control_points,
                                "u_knots": surface.u_knots,
                                "v_knots": surface.v_knots,
                                "max_residual_mm": max_residual,
                                "rms_residual_mm": rms_residual,
                                "input_grid": [grid.len(), grid[0].len()],
                            }),
                            Some(format!(
                                "Fitted {}-degree x {}-degree B-spline surface ({} x {} control points) through a {} x {} grid; max residual {:.3e} mm.",
                                surface.u_degree, surface.v_degree, nu, nv, grid.len(), grid[0].len(), max_residual
                            )),
                        ))
                    }
                    Err(reason) => Ok(tool_unsupported(
                        name,
                        reason,
                        "supply a non-degenerate rectangular grid of 3D points",
                    )),
                };
            }

            let Some(raw_points) = args["points"].as_array() else {
                return Ok(tool_unsupported(
                    name,
                    "points (or grid) is required: no geometry was supplied to fit",
                    "pass points = [[x, y, z], ...] with at least 2 (4+ for a least-squares fit)",
                ));
            };
            let mut points: Vec<Point3<f64>> = Vec::with_capacity(raw_points.len());
            for raw in raw_points {
                let Some(point) = parse_point3(raw) else {
                    return Ok(tool_unsupported(
                        name,
                        "points must be finite 3-element [x, y, z] arrays",
                        "pass points = [[x, y, z], ...]",
                    ));
                };
                points.push(point);
            }
            if points.len() < 2 {
                return Ok(tool_unsupported(
                    name,
                    "a B-spline curve fit needs at least 2 points",
                    "pass at least 2 points; 4 or more for the least-squares approximation",
                ));
            }
            let requested_ctrl = args["control_points"].as_u64().map(|v| v.max(2) as usize);
            match fit_bspline_curve_lsq(&points, requested_ctrl) {
                Ok(fit) => {
                    let control_points: Vec<[f64; 3]> =
                        fit.curve.control_points.iter().map(|p| [p.x, p.y, p.z]).collect();
                    let n_ctrl = fit.curve.control_points.len();
                    Ok(tool_ok(
                        name,
                        SOURCE_KERNEL,
                        json!({
                            "fit_kind": fit.method,
                            "degree": fit.degree,
                            "n_data": fit.n_data,
                            "n_ctrl": n_ctrl,
                            "control_points_mm": control_points,
                            "weights": fit.curve.weights,
                            "knots": fit.curve.knots,
                            "params": fit.params,
                            "max_residual_mm": fit.max_residual_mm,
                            "rms_residual_mm": fit.rms_residual_mm,
                        }),
                        Some(format!(
                            "{} B-spline curve: {} data points -> {} control points (degree {}), max residual {:.3e} mm.",
                            fit.method, fit.n_data, n_ctrl, fit.degree, fit.max_residual_mm
                        )),
                    ))
                }
                Err(reason) => Ok(tool_unsupported(
                    name,
                    reason,
                    "check the point cloud for coincident or degenerate points",
                )),
            }
        }
        // ------------------------------------------------------------------
        // 5. Manufacturing analysis
        // ------------------------------------------------------------------
        "aether_check_dfm_manufacturability" => {
            let Some(snap) = active_snapshot(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated snapshot is available for DFM audit",
                    "call aether_apply_code_patch first",
                ));
            };
            let process_text = args["process"].as_str().unwrap_or("Cnc3Axis");
            let process = match process_text.trim().to_ascii_lowercase().as_str() {
                "cnc3axis" | "cnc3axis_" | "cnc" | "3axis" | "milling" => ManufacturingProcess::Cnc3Axis,
                "injectionmolding" | "injection_molding" | "molding" => ManufacturingProcess::InjectionMolding {
                    pull_direction: [0, 0, 1],
                },
                other => {
                    return Ok(tool_unsupported(
                        name,
                        format!("unknown manufacturing process '{}'", other),
                        "use process = \"Cnc3Axis\" or process = \"InjectionMolding\"",
                    ))
                }
            };
            // WP-I2 / M09 / R56: the tolerance snapshot of the loaded model participates in the
            // DFM verdict (a band narrower than the process capability is a real finding), and an
            // optional worst-case clearance request is answered from the same snapshot.
            let tolerance_model = match tolerance_model_of_state(state) {
                Ok(model) => model,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        reason,
                        "fix the tolerance declarations in the loaded source",
                    ))
                }
            };
            let violations = match DfmAuditor::audit_part_with_tolerances(
                &snap,
                process,
                dfm_role(state),
                &tolerance_model.parameters,
            ) {
                Ok(violations) => violations,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        reason,
                        "call aether_rollback_to_feature with the final part step before asking for a manufacturability verdict",
                    ))
                }
            };
            let process_name = match process {
                ManufacturingProcess::Cnc3Axis => "Cnc3Axis",
                ManufacturingProcess::InjectionMolding { .. } => "InjectionMolding",
            };
            // Every tolerance finding is reported separately as well, so a caller does not have to
            // string-match the combined `violations` list.
            let tolerance_violations: Vec<Value> = violations
                .iter()
                .filter(|violation| violation.code.starts_with("DFM-TOL"))
                .map(|violation| json!(violation))
                .collect();
            let worst_case = match parse_worst_case_request(args, &tolerance_model) {
                Ok(value) => value,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        reason,
                        "check the worst_case_clearance arguments and the model's tolerances",
                    ))
                }
            };
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "process": process_name,
                    "snapshot_step": snap.step_index,
                    "feature_name": snap.feature_name,
                    "violation_count": violations.len(),
                    "violations": violations,
                    "tolerance_violations": tolerance_violations,
                    "tolerance_count": tolerance_model.parameters.len(),
                    "tolerances": tolerance_model.parameters,
                    "tolerance_policy": tolerance_capability(process),
                    "worst_case_clearance": worst_case,
                }),
                Some(format!(
                    "DFM ({}) on step {}: {} violation(s), {} of them tolerance-band findings from {} \
                     toleranced parameter(s).",
                    process_name,
                    snap.step_index,
                    violations.len(),
                    json!(tolerance_violations).as_array().map(Vec::len).unwrap_or(0),
                    tolerance_model.parameters.len()
                )),
            ))
        }
        "aether_run_fast_fea_static" => {
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to idealise for FEA",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            let bbox_min = view.metrics.bbox_min_mm;
            let bbox_max = view.metrics.bbox_max_mm;
            let (Some(force_n), Some(e_mpa), Some(yield_mpa)) = (
                args["force_n"].as_f64(),
                args["youngs_modulus_mpa"].as_f64(),
                args["yield_strength_mpa"].as_f64(),
            ) else {
                return Ok(tool_unsupported(
                    name,
                    "force_n, youngs_modulus_mpa and yield_strength_mpa are required to compute stress and a safety factor",
                    "pass all three positive finite numbers",
                ));
            };
            if !force_n.is_finite() || !e_mpa.is_finite() || !yield_mpa.is_finite() || e_mpa <= 0.0 || yield_mpa <= 0.0
            {
                return Ok(tool_unsupported(
                    name,
                    "force_n must be finite and youngs_modulus_mpa / yield_strength_mpa must be positive",
                    "check the material and load inputs",
                ));
            }
            let poissons_ratio = args["poissons_ratio"].as_f64().unwrap_or(0.33);
            if !(poissons_ratio > -1.0 && poissons_ratio < 0.5) {
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "poissons_ratio {} is outside the physically valid (-1, 0.5) range",
                        poissons_ratio
                    ),
                    "use e.g. 0.33 for aluminium or 0.29 for steel",
                ));
            }
            let extents = [
                bbox_max[0] - bbox_min[0],
                bbox_max[1] - bbox_min[1],
                bbox_max[2] - bbox_min[2],
            ];
            let max_dim = extents.iter().copied().fold(0.0_f64, f64::max);
            let element_size = args["element_size_mm"].as_f64().unwrap_or(max_dim / 8.0);
            let Some((grid, element_size)) = derive_voxel_grid(extents, element_size) else {
                return Ok(tool_unsupported(
                    name,
                    "the active solid has a degenerate bounding box or the requested element_size_mm is not positive",
                    "evaluate a solid with non-zero extents and pass a positive element_size_mm",
                ));
            };
            let solver = FastVoxelFeaSolver {
                youngs_modulus_mpa: e_mpa,
                poissons_ratio,
                yield_strength_mpa: yield_mpa,
            };
            let result =
                solver.solve_cantilever_beam(extents[0], extents[1], extents[2], grid[0], grid[1], grid[2], force_n);
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "idealization": "linear-elastic Hex8 cantilever of the active part's axis-aligned bounding box: clamped at x = bbox_min.x, uniform force on the x = bbox_max.x face; this is an envelope idealisation, not a mesh of the B-Rep",
                    "solid": view.name,
                    "bbox_min_mm": bbox_min,
                    "bbox_max_mm": bbox_max,
                    "voxel_grid": grid,
                    "element_size_mm": element_size,
                    "inputs": {
                        "force_n": force_n,
                        "youngs_modulus_mpa": e_mpa,
                        "poissons_ratio": poissons_ratio,
                        "yield_strength_mpa": yield_mpa,
                    },
                    "max_displacement_mm": result.max_displacement_mm,
                    "max_von_mises_mpa": result.max_von_mises_mpa,
                    "min_safety_factor": result.min_safety_factor,
                    "hotspot_centroid_mm": result.hotspot_centroid_mm,
                    "solve_time_ms": result.solve_time_ms,
                    "pcg_iterations": result.pcg_iterations,
                }),
                Some(format!(
                    "FEA on the part envelope ({}x{}x{} voxels): max displacement {:.4} mm, max von Mises {:.3} MPa, safety factor {:.2}.",
                    grid[0], grid[1], grid[2],
                    result.max_displacement_mm, result.max_von_mises_mpa, result.min_safety_factor
                )),
            ))
        }
        "aether_optimize_topology_sdf" => {
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to fill with a lattice",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            let cell = args["cell_size_mm"].as_f64().unwrap_or(12.0);
            if !cell.is_finite() || cell <= 0.0 {
                return Ok(tool_unsupported(
                    name,
                    "cell_size_mm must be a positive finite number",
                    "pass e.g. cell_size_mm = 12.0",
                ));
            }
            {
                // WP-K5 / M17: the SDF lattice is carved against the envelope's analytic face
                // triangles; in the OCCT-mode (default) build they are served through
                // `with_analytic_solid` for analytic-owned handles (contract v3 D10).
                let analytic_solid = match active_drafting_solid(state) {
                    Ok(solid) => solid,
                    Err(reason) => {
                        return Ok(drafting_solid_unavailable(
                            name,
                            "the SDF lattice infill envelope (it needs the analytic B-Rep face triangles)",
                            &reason,
                        ))
                    }
                };
                let solid = &analytic_solid;
                let mesh = generate_lattice_infill_mesh(solid, LatticeKind::Gyroid, cell, 1.5, 12);
                let triangles = mesh.indices.len() / 3;
                Ok(tool_ok(
                    name,
                    SOURCE_KERNEL,
                    json!({
                        "lattice_kind": "Gyroid",
                        "cell_size_mm": cell,
                        "wall_thickness_mm": 1.5,
                        "triangle_count": triangles,
                        "vertex_count": mesh.positions.len() / 3,
                        "envelope_bbox_min_mm": view.metrics.bbox_min_mm,
                        "envelope_bbox_max_mm": view.metrics.bbox_max_mm,
                        "solid": view.name,
                    }),
                    Some(format!(
                        "Generated a Gyroid TPMS lattice inside the part bounding box ({} triangles, cell {:.1} mm).",
                        triangles, cell
                    )),
                ))
            }
        }
        // ------------------------------------------------------------------
        // 6. Assembly / mechanism
        // ------------------------------------------------------------------
        "aether_assemble_kinematic_joint" => {
            let Some(joint_text) = args["joint_kind"].as_str() else {
                return Ok(tool_unsupported(
                    name,
                    "joint_kind is required to create a typed kinematic joint",
                    "pass one of RigidWeld / Revolute / Prismatic / Cylindrical / Spherical / GearCoupling",
                ));
            };
            let Some(joint_kind) = parse_joint_kind(joint_text) else {
                return Ok(tool_unsupported(
                    name,
                    format!("unknown joint_kind '{}'", joint_text),
                    "use one of RigidWeld / Revolute / Prismatic / Cylindrical / Spherical / GearCoupling",
                ));
            };
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to derive the rigid-body bounding box",
                "call aether_apply_code_patch first",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            let bbox_min = view.metrics.bbox_min_mm;
            let bbox_max = view.metrics.bbox_max_mm;
            let body_name = args["body_name"].as_str().unwrap_or("MovingLink");
            let axis = parse_vec3_arg(&args["axis"], [0.0, 0.0, 1.0]);
            let anchor_local = parse_vec3_arg(&args["anchor_local"], [0.0, 0.0, 0.0]);

            let ground_id = state.mechanism.bodies.iter().find(|b| b.is_ground).map(|b| b.id);
            let ground_id = match ground_id {
                Some(id) => id,
                None => state.mechanism.add_body(RigidBodyPart {
                    id: 0,
                    name: "ground".into(),
                    is_ground: true,
                    bbox_local_min: bbox_min,
                    bbox_local_max: bbox_max,
                    world_origin: [0.0; 3],
                }),
            };
            let body_id = state.mechanism.add_body(RigidBodyPart {
                id: 0,
                name: body_name.to_string(),
                is_ground: false,
                bbox_local_min: bbox_min,
                bbox_local_max: bbox_max,
                world_origin: [0.0; 3],
            });
            let joint_id = state.mechanism.add_joint(AssemblyJoint {
                id: 0,
                kind: joint_kind,
                body_a: ground_id,
                body_b: body_id,
                anchor_local,
                axis,
            });
            let (dof_planar, dof_spatial) = state.mechanism.compute_grubler_kutzbach_dof();
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "body_id": body_id,
                    "body_name": body_name,
                    "joint_id": joint_id,
                    "joint_kind": format!("{:?}", joint_kind),
                    "ground_body_id": ground_id,
                    "body_bbox_min_mm": bbox_min,
                    "body_bbox_max_mm": bbox_max,
                    "body_count": state.mechanism.bodies.len(),
                    "joint_count": state.mechanism.joints.len(),
                    "dof_planar": dof_planar,
                    "dof_spatial": dof_spatial,
                }),
                Some(format!(
                    "Added body '{}' (id {}) jointed to ground by {:?}; DOF planar={} spatial={}.",
                    body_name, body_id, joint_kind, dof_planar, dof_spatial
                )),
            ))
        }
        "aether_simulate_mechanism_motion" => {
            if let Some(crank) = args["crank_len_mm"].as_f64() {
                if !crank.is_finite() || crank <= 0.0 {
                    return Ok(tool_unsupported(
                        name,
                        "crank_len_mm must be a positive finite number",
                        "pass e.g. crank_len_mm = 40.0",
                    ));
                }
                state.mechanism.crank_len_mm = crank;
            }
            if let Some(rod) = args["rod_len_mm"].as_f64() {
                if !rod.is_finite() || rod <= 0.0 {
                    return Ok(tool_unsupported(
                        name,
                        "rod_len_mm must be a positive finite number",
                        "pass e.g. rod_len_mm = 120.0",
                    ));
                }
                state.mechanism.rod_len_mm = rod;
            }
            let moving_body = state
                .mechanism
                .bodies
                .iter()
                .filter(|b| !b.is_ground)
                .map(|b| b.id)
                .next_back();
            let Some(slider_body_id) = moving_body else {
                return Ok(tool_unsupported(
                    name,
                    "the assembly has no moving body to drive",
                    "call aether_assemble_kinematic_joint first",
                ));
            };
            if state.mechanism.crank_len_mm <= 0.0 || state.mechanism.rod_len_mm <= 0.0 {
                return Ok(tool_unsupported(
                    name,
                    "crank_len_mm and rod_len_mm must be positive: the simulation cannot invent mechanism dimensions",
                    "pass crank_len_mm and rod_len_mm (or set them on a previous call)",
                ));
            }
            let steps = args["steps"].as_u64().unwrap_or(36).clamp(2, 720) as usize;
            let simulation = state
                .mechanism
                .step_crank_slider_and_detect_clash(steps, slider_body_id);
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "simulation": simulation,
                    "steps": steps,
                    "slider_body_id": slider_body_id,
                    "crank_len_mm": state.mechanism.crank_len_mm,
                    "rod_len_mm": state.mechanism.rod_len_mm,
                    "body_count": state.mechanism.bodies.len(),
                    "joint_count": state.mechanism.joints.len(),
                }),
                Some(format!(
                    "Simulated {} crank-slider step(s): stroke {:.3} mm, {} clash(es).",
                    steps,
                    simulation.slider_stroke_mm,
                    simulation.clashes.len()
                )),
            ))
        }
        // ------------------------------------------------------------------
        // 7. Standard parts
        // ------------------------------------------------------------------
        "aether_search_standard_parts" => {
            let Some(query) = args["query"].as_str() else {
                return Ok(tool_unsupported(
                    name,
                    "query is required to search the standard-parts catalogue",
                    "pass e.g. query = \"M6\" or query = \"6202\" or query = \"ISO 4762\"",
                ));
            };
            if query.trim().is_empty() {
                return Ok(tool_unsupported(
                    name,
                    "query is empty",
                    "pass e.g. query = \"M6\" or query = \"6202\"",
                ));
            }
            let limit = args["limit"].as_u64().unwrap_or(10).clamp(1, 50) as usize;
            let parts = catalog::search(query, limit);
            if parts.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    format!("the built-in standard-parts catalogue has no row matching '{}'", query),
                    "supported families: ISO 4762 socket head cap screws, ISO 4032 hex nuts, ISO 7089 plain washers, ISO 15 deep groove ball bearings (6000/6200/6300 series)",
                ));
            }
            let part_values: Vec<Value> = parts
                .iter()
                .map(|part| {
                    let dims: Map<String, Value> = part
                        .dimensions_mm
                        .iter()
                        .map(|(k, v)| ((*k).to_string(), json!(v)))
                        .collect();
                    json!({
                        "designation": part.designation,
                        "standard": part.standard,
                        "category": part.category,
                        "dimensions_mm": dims,
                        "provenance": part.provenance,
                        "aether_code": part.aether_code,
                    })
                })
                .collect();
            let designations: Vec<&str> = parts.iter().map(|p| p.designation.as_str()).collect();
            Ok(tool_ok(
                name,
                SOURCE_CATALOG,
                json!({
                    "query": query,
                    "total_matches": parts.len(),
                    "catalog_size": catalog::catalog().len(),
                    "parts": part_values,
                }),
                Some(format!(
                    "{} catalogue match(es) for '{}': {}",
                    parts.len(),
                    query,
                    designations.join(", ")
                )),
            ))
        }
        // ------------------------------------------------------------------
        // 8. Decompilation / export
        // ------------------------------------------------------------------
        "aether_decompile_step_to_dsl" => {
            let Some(snap) = active_snapshot(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated snapshot is available to decompile",
                    "call aether_apply_code_patch first",
                ));
            };
            let part_name = args["part_name"].as_str().unwrap_or("DecompiledPart");
            // Honest decompilation: the emitted DSL is re-evaluated and its volume compared with the
            // source snapshot. A private kernel/evaluator pair is used so verification solids never
            // leak into the workspace state. `decompile_snapshot_verified` refuses (instead of
            // reporting success) when the DSL cannot be re-evaluated or when generated parameter
            // names collide, because the evaluator would silently keep only the last declaration.
            let verify_kernel = WorkspaceKernel::new();
            let mut verify_evaluator = IncrementalDagEvaluator::new();
            let verified = decompile_snapshot_verified(part_name, &snap, |dsl| {
                let ast = parse_aether_module(dsl).map_err(|diagnostic| diagnostic.to_string())?;
                let report = verify_evaluator.evaluate(&ast, &verify_kernel)?;
                report
                    .snapshots
                    .last()
                    .map(|snapshot| snapshot.volume_after_mm3)
                    .ok_or_else(|| "decompiled DSL evaluated to no solid".to_string())
            });
            let report = match verified {
                Ok(report) => report,
                Err(DecompileError::DuplicateParameter {
                    name: parameter,
                    occurrences,
                }) => {
                    return Ok(tool_unsupported(
                        name,
                        format!(
                            "the recognised features cannot be emitted as a sound .aether module: parameter \
                             `{parameter}` would be declared {occurrences} times; the .aether evaluator requires \
                             unique parameter names and rejects duplicates, so the decompiled module would be invalid"
                        ),
                        "this part does not decompile without loss on the parameter-name axis; model it directly \
                         in .aether, or decompile a part whose duplicate feature families do not collide",
                    ));
                }
                Err(DecompileError::Unverifiable { reason }) => {
                    return Ok(tool_unsupported(
                        name,
                        format!(
                            "the emitted DSL could not be re-evaluated, so the round-trip volume error cannot be \
                             measured: {reason}"
                        ),
                        "no lossy/exact verdict is reported for a reconstruction that could not run; treat the \
                         decompiled DSL as unverified",
                    ));
                }
            };
            let lossy = report.lossy;
            let degraded_reason = lossy.then(|| {
                format!(
                    "the decompiled DSL rebuilds a solid with a {:+.4}% volume error ({:+.3} mm^3), above the {}% \
                     lossy threshold",
                    report.volume_error_percent, report.volume_error_mm3, report.threshold_percent
                )
            });
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "dsl": report.dsl,
                    "recognized_feature_count": report.feature_count,
                    "source_step_index": snap.step_index,
                    "source_face_count": snap.faces.len(),
                    "source_edge_count": snap.edges.len(),
                    "part_name": part_name,
                    "parameters": report.parameters,
                    "lossy": report.lossy,
                    "degraded": report.lossy,
                    "degraded_reason": degraded_reason,
                    "volume_error_mm3": report.volume_error_mm3,
                    "volume_error_percent": report.volume_error_percent,
                    "absolute_volume_error_percent": report.absolute_volume_error_percent,
                    "source_volume_mm3": report.source_volume_mm3,
                    "reconstructed_volume_mm3": report.reconstructed_volume_mm3,
                    "lossy_threshold_percent": report.threshold_percent,
                }),
                Some(format!(
                    "Recognised {} feature(s) from the active B-Rep snapshot and emitted .aether DSL; re-evaluated \
                     round trip: {:.3} mm^3 vs {:.3} mm^3 source ({:+.4}% volume error, lossy: {}).",
                    report.feature_count,
                    report.reconstructed_volume_mm3,
                    report.source_volume_mm3,
                    report.volume_error_percent,
                    report.lossy
                )),
            ))
        }
        "aether_export_manufacturing_bundle" => {
            let view = match require_active_view(
                state,
                name,
                "no evaluated solid is available to export",
                "call aether_apply_code_patch first; exporting a placeholder part is not supported",
            ) {
                Ok(view) => view,
                Err(response) => return Ok(response),
            };
            let part_name = args["part_name"].as_str().unwrap_or("AetherPart");
            let use_ap242 = args["use_ap242"].as_bool().unwrap_or(true);

            // STEP is the export authority of the handle's owning backend (contract D16 #19), so it
            // comes from the trait channel. The default build still honours `use_ap242 = false`
            // through the analytic writer; the OCCT-mode channel has no flavour argument.
            #[cfg(not(feature = "occt"))]
            let stp_content: String = if use_ap242 {
                String::from_utf8_lossy(&view.step).into_owned()
            } else {
                let Some(analytic_solid) = active_analytic_solid(state) else {
                    return Ok(tool_unsupported(
                        name,
                        "no evaluated solid is available to export",
                        "call aether_apply_code_patch first; exporting a placeholder part is not supported",
                    ));
                };
                let mut step_writer = StepPart21Writer::new(use_ap242);
                step_writer.compile_brep_solid_to_stp_string(&analytic_solid)
            };
            #[cfg(feature = "occt")]
            let stp_content: String = {
                if !use_ap242 {
                    return Ok(tool_unsupported(
                        name,
                        "the OCCT-mode workspace kernel exposes a single STEP channel (contract D16 #19: `write_step` \
                         takes no flavour argument), so `use_ap242 = false` cannot be honoured",
                        "pass use_ap242 = true; the trait channel is the only STEP authority in the OCCT-mode build",
                    ));
                }
                String::from_utf8_lossy(&view.step).into_owned()
            };

            // D04: attach the caller's part name to the serialised STEP. The bytes come from the
            // handle owner's writer (`write_step`); the analytic writer names the file after its
            // last feature and OpenCASCADE writes `Open CASCADE Shape Model` / `COMPOUND`, so the
            // export layer — the only place that knows `part_name` — retitles both backends in one
            // pass (see `aether_kernel::step_io::retitle_step_part_name`).
            let stp_content = match aether_kernel::step_io::retitle_step_part_name(&stp_content, part_name) {
                Ok(retitled) => retitled,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        format!("the exported STEP bytes cannot carry the requested part name: {reason}"),
                        "pass a non-blank part_name without control characters; an export that keeps the \
                         writer's internal name instead of the requested one is not reported as success",
                    ));
                }
            };

            let mesh = view.mesh;
            let stl_str = export_ascii_stl(part_name, &mesh);
            let three_mf = base64::engine::general_purpose::STANDARD.encode(export_3mf_bytes(part_name, &mesh));

            // WP-I2 / M09 / R56: attach the model's AP242 PMI entities (tolerance-driven
            // DIMENSIONAL_SIZE_WITH_PATH, `@geometric_tolerance` / `@datum`) to the exported STEP.
            // Both backends write geometry without a PMI channel (`write_step` has no annotation
            // argument, contract D16 #19), so the export layer appends them once for both. A model
            // without tolerated parameters / GD&T tags gets no entity — never a fabricated one.
            let pmi_attachment = (|| -> Result<(String, Value), String> {
                let mut annotations: Vec<aether_kernel::exact_brep::StepPmiAnnotation> = Vec::new();
                let mut interpreted: Vec<aether_lang::tolerance::ModelPmiTag> = Vec::new();
                let mut ignored: Vec<String> = Vec::new();
                if !state.source_code.trim().is_empty() {
                    let ast = parse_aether_module(&state.source_code).map_err(|diagnostic| {
                        format!("the loaded source can no longer be parsed for PMI: {diagnostic}")
                    })?;
                    let model = ToleranceModel::from_module(&ast)?;
                    let mapping = pmi_from_module(&ast)?;
                    interpreted = mapping.interpreted;
                    ignored = mapping.ignored;
                    annotations.extend(mapping.annotations);
                    annotations.extend(model.dimensional_size_pmi());
                }
                let annotated = attach_ap242_pmi(&stp_content, &annotations)?;
                let census = census_step_pmi(&annotated);
                let names: Vec<String> = annotations
                    .iter()
                    .map(|annotation| match annotation {
                        aether_kernel::exact_brep::StepPmiAnnotation::DatumFeature { label, .. } => {
                            format!("datum:{label}")
                        }
                        aether_kernel::exact_brep::StepPmiAnnotation::GeometricTolerance { kind, .. } => {
                            format!("geometric_tolerance:{kind}")
                        }
                        aether_kernel::exact_brep::StepPmiAnnotation::DimensionalSizeWithTolerance { name, .. } => {
                            format!("dimensional_size:{name}")
                        }
                    })
                    .collect();
                Ok((
                    annotated,
                    json!({
                        "entity_count": census.total,
                        "datum_features": census.datum_features,
                        "geometric_tolerances": census.geometric_tolerances,
                        "dimensional_sizes": census.dimensional_sizes,
                        "entities": names,
                        "interpreted_tags": interpreted,
                        "ignored_tags": ignored,
                        "profile": "AETHER PMI subset: DATUM_FEATURE / GEOMETRIC_TOLERANCE / \
                                    DIMENSIONAL_SIZE_WITH_PATH attached to the AP242 shape representation",
                        "note": "no annotation is written for a parameter without a declared tolerance",
                    }),
                ))
            })();
            let (stp_content, pmi_payload) = match pmi_attachment {
                Ok(value) => value,
                Err(reason) => {
                    return Ok(tool_unsupported(
                        name,
                        format!("the AP242 PMI entities cannot be attached to this export: {reason}"),
                        "fix the tolerance/GD&T declarations of the loaded model; an export that silently \
                         drops them would not be the AP242 PMI file it claims to be",
                    ))
                }
            };

            let mut unavailable = Map::new();
            unavailable.insert(
                "sheetmetal_dxf".to_string(),
                json!("the active solid carries no sheet-metal thickness / bend attributes, so a true flat pattern cannot be derived"),
            );

            // IGES and the analytical HLR views need the analytic `BRepSolid`. WP-K5 / M17 wires
            // them through the contract-v3 D10 read-only accessor in the OCCT-mode (default) build:
            // an analytic-owned handle produces real bytes, an OCCT-owned handle reports each
            // channel through `unavailable[channel]` (the HTTP layer turns that into an explicit
            // 501) — never an empty string that a caller could mistake for a successful export.
            // WP-I2 / M09: the drawing channel below is driven by the same model source (parameters
            // + their tolerance bands + sketch distance constraints) the HTTP drawing channel uses.
            let drawing_ast = if state.source_code.trim().is_empty() {
                None
            } else {
                parse_aether_module(&state.source_code).ok()
            };
            let (drawing_seeds, drawing_skipped) = match drawing_ast.as_ref() {
                Some(ast) => match tolerance_model_of_source(&state.source_code) {
                    Ok(model) => drawing_seeds_from_model(ast, &model),
                    Err(reason) => (Vec::new(), vec![reason]),
                },
                None => (Vec::new(), Vec::new()),
            };
            let mut drawing_channel: Option<(String, Value)> = None;
            let mut drawing_unavailable: Option<String> = None;
            // True when the owning backend has no analytic solid but does have the exact drafting
            // B-Rep (an OCCT-owned handle): only then is the 126/128/144 IGES dialect used.
            let occt_owned_handle = state.last_final_handle.is_some() && active_analytic_solid(state).is_none();

            let (
                igs_content,
                igs_surface_count,
                igs_rational_count,
                igs_entity_count,
                igs_representation,
                hlr_svg,
                hlr_dxf,
                top_view_dxf,
                hlr_segments,
            ) = match active_drafting_solid(state) {
                Ok(solid) => {
                    let solid = &solid;
                    // WP-18.2 / M17: an OCCT-owned handle has no analytic solid, but it does have the
                    // exact drafting B-Rep rebuilt from OCCT's own STEP payload, so the same channels
                    // run on it. Its IGES goes through the exact 126/128/144 writer (the analytic
                    // writer's 190/192 simple-surface dialect only exists for coalescible faces).
                    let (igs_value, igs_count, igs_rational, igs_entities, igs_kind) = if occt_owned_handle {
                        exact_iges_channel(solid, part_name, &mut unavailable)
                    } else {
                        build_iges_channel(solid, part_name, &mut unavailable)
                    };
                    let hlr_svg = AnalyticalHlrEngine::export_three_view_svg(solid);
                    let hlr_dxf = AnalyticalHlrEngine::export_three_view_dxf(solid);
                    let top_view = AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Top);
                    let top_view_dxf = hlr_projection_to_dxf(&top_view, "TOP_VIEW");
                    // WP-I2 / M09: the parametric drawing with dimension tolerance bands. A
                    // drawing whose dimensions cannot be anchored to a measured 3D quantity is
                    // reported through `unavailable` instead of being delivered with invented
                    // dimensions (the WP-D4 rule).
                    if drawing_seeds.is_empty() {
                        drawing_unavailable = Some(
                            "the loaded model declares no @param length and no planar-sketch distance \
                             constraint, so a drawing would have to invent its dimensions"
                                .to_string(),
                        );
                    } else {
                        let drawing_spec = DrawingSpec {
                            part_name: part_name.to_string(),
                            ..DrawingSpec::default()
                        };
                        let export = AnalyticalHlrEngine::export_drawing_dxf(solid, &drawing_seeds, &drawing_spec);
                        if export.dimension_report.dimensions.is_empty() {
                            drawing_unavailable = Some(format!(
                                "none of the model source dimensions could be anchored to a measured 3D \
                                 quantity (unmatched: {:?})",
                                export.dimension_report.unmatched_seeds
                            ));
                        } else {
                            let dimensions: Vec<Value> = export
                                .dimension_report
                                .dimensions
                                .iter()
                                .map(|dimension| {
                                    json!({
                                        "label": dimension.label,
                                        "kind": dimension.kind,
                                        "view": dimension.view,
                                        "value_mm": dimension.value_mm,
                                        "measured_value_mm": dimension.measured_value_mm,
                                        "residual_mm": dimension.residual_mm,
                                        "tolerance": dimension.tolerance.map(|tolerance| tolerance.format_text()),
                                        "source": dimension.source,
                                    })
                                })
                                .collect();
                            let tolerance_count = dimensions
                                .iter()
                                .filter(|dimension| dimension["tolerance"].is_string())
                                .count();
                            drawing_channel = Some((
                                export.text,
                                json!({
                                    "available": true,
                                    "dimension_count": dimensions.len(),
                                    "tolerance_dimension_count": tolerance_count,
                                    "dimensions": dimensions,
                                    "unmatched_seeds": export.dimension_report.unmatched_seeds,
                                    "skipped_sources": drawing_skipped,
                                    "note": "the DXF DIMENSION/TEXT payload carries each model tolerance \
                                             band; a parameter without a tolerance prints a bare nominal",
                                }),
                            ));
                        }
                    }
                    (
                        igs_value,
                        igs_count,
                        igs_rational,
                        igs_entities,
                        igs_kind,
                        json!(hlr_svg),
                        json!(hlr_dxf),
                        json!(top_view_dxf),
                        json!(top_view.segments.len()),
                    )
                }
                Err(drafting_error) => {
                    let drafting_reason = format!(
                        "needs the exact B-Rep of the active handle, and it is not available: {drafting_error}"
                    );
                    let analytic_reason = drafting_reason.as_str();
                    unavailable.insert("igs".to_string(), json!(format!("IGES export {analytic_reason}")));
                    unavailable.insert(
                        "hlr_svg".to_string(),
                        json!(format!("the analytical HLR SVG {analytic_reason}")),
                    );
                    unavailable.insert(
                        "hlr_dxf".to_string(),
                        json!(format!("the analytical HLR DXF {analytic_reason}")),
                    );
                    unavailable.insert(
                        "top_view_dxf".to_string(),
                        json!(format!("the analytical top-view DXF {analytic_reason}")),
                    );
                    drawing_unavailable = Some(format!("the parametric DXF drawing {analytic_reason}"));
                    (
                        Value::Null,
                        Value::Null,
                        Value::Null,
                        Value::Null,
                        Value::Null,
                        Value::Null,
                        Value::Null,
                        Value::Null,
                        Value::Null,
                    )
                }
            };

            let (drawing_dxf, drawing_summary) = match drawing_channel {
                Some((text, summary)) => (json!(text), summary),
                None => {
                    let reason = drawing_unavailable
                        .unwrap_or_else(|| "the parametric drawing channel is unavailable for this handle".to_string());
                    unavailable.insert("drawing_dxf".to_string(), json!(reason));
                    (Value::Null, json!({ "available": false, "reason": reason }))
                }
            };

            let stp_bytes = stp_content.len();
            let igs_bytes = igs_content.as_str().map(str::len).unwrap_or(0);
            let igs_entity_total = igs_entity_count.as_u64().unwrap_or(0);
            // Contract D17 (WP0.3): report the schema the exported bytes **really declare**, measured
            // from `FILE_SCHEMA`, instead of echoing the requested flavour. `ap242` above is only a
            // request; on a handle owned by OCCT the trait channel writes AP214 even though
            // `use_ap242` was true (register D01), so the honest answer has to be read back from the
            // file. `step_file_schema` never guesses and never defaults: an absent declaration
            // becomes `schema: null` plus a machine-readable `schema_error`.
            let (stp_schema, stp_schema_error) = match aether_contracts::step_file_schema(stp_content.as_bytes()) {
                Ok(schema) => (Value::String(schema.as_str().to_string()), Value::Null),
                Err(error) => (Value::Null, json!(error.to_string())),
            };
            let payload = json!({
                "part_name": part_name,
                "ap242": use_ap242,
                "schema": stp_schema,
                "schema_error": stp_schema_error,
                "schema_source": "bundle.stp FILE_SCHEMA (contract D17)",
                "solid": view.name,
                // WP-I2 / M09: what the STEP really carries as AP242 PMI, and the drawing
                // tolerance summary (the DXF itself is `bundle.drawing_dxf`).
                "pmi": pmi_payload,
                "drawing": drawing_summary,
                "bundle": {
                    "stp": stp_content,
                    "igs": igs_content,
                    "hlr_svg": hlr_svg,
                    "hlr_dxf": hlr_dxf,
                    "top_view_dxf": top_view_dxf,
                    "drawing_dxf": drawing_dxf,
                    "sheetmetal_dxf": Value::Null,
                    "stl": stl_str,
                    "three_mf_base64": three_mf,
                },
                "bundle_info": {
                    "stp_bytes": stp_bytes,
                    "igs_bytes": igs_bytes,
                    "igs_nurbs_surfaces": igs_surface_count,
                    "igs_rational_patches": igs_rational_count,
                    "igs_entity_count": igs_entity_count,
                    "igs_representation": igs_representation,
                    "hlr_segments": hlr_segments,
                    "stl_triangles": mesh.indices.len() / 3,
                },
                "unavailable": unavailable,
            });
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                payload,
                Some(format!(
                    "Exported manufacturing bundle for {} (.stp {} bytes, .igs {} bytes, {} IGES entity record(s), {} STL triangle(s)).",
                    part_name, stp_bytes, igs_bytes, igs_entity_total, mesh.indices.len() / 3
                )),
            ))
        }
        // ------------------------------------------------------------------
        // 9. Timeline / 3D Git / self-healing
        // ------------------------------------------------------------------
        "aether_play_constructive_animation" => {
            let speed = args["speed"].as_f64().unwrap_or(1.0);
            if !speed.is_finite() || speed <= 0.0 {
                return Ok(tool_unsupported(
                    name,
                    "speed must be a positive finite number",
                    "pass e.g. speed = 1.0",
                ));
            }
            state.player.is_playing = args["is_playing"].as_bool().unwrap_or(true);
            state.player.playback_speed = speed as f32;
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "is_playing": state.player.is_playing,
                    "playback_speed": state.player.playback_speed,
                    "timeline_step_count": state.snapshots.len(),
                }),
                Some(format!(
                    "Playback updated (playing = {}, speed = {}).",
                    state.player.is_playing, state.player.playback_speed
                )),
            ))
        }
        "aether_git_commit_3d_snapshot" => {
            let Some(snap) = active_snapshot(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated snapshot is available to commit",
                    "call aether_apply_code_patch first",
                ));
            };
            let branch = args["branch"].as_str().unwrap_or("main").trim().to_string();
            if branch.is_empty() {
                return Ok(tool_unsupported(
                    name,
                    "branch name is empty",
                    "pass a non-empty branch name, e.g. branch = \"main\"",
                ));
            }
            let step_index = snap.step_index;
            let volume = snap.volume_after_mm3;
            state.git_branches.insert(branch.clone(), snap);
            let branches: Vec<&String> = state.git_branches.keys().collect();
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "branch": branch,
                    "step_index": step_index,
                    "volume_after_mm3": volume,
                    "branch_count": state.git_branches.len(),
                    "branches": branches,
                }),
                Some(format!(
                    "Committed snapshot step {} to 3D branch '{}'.",
                    step_index, branch
                )),
            ))
        }
        "aether_git_visual_diff_branches" => {
            let Some(base) = args["base_branch"].as_str() else {
                return Ok(tool_unsupported(
                    name,
                    "base_branch is required",
                    "pass the two branch names previously committed with aether_git_commit_3d_snapshot",
                ));
            };
            let Some(head) = args["head_branch"].as_str() else {
                return Ok(tool_unsupported(
                    name,
                    "head_branch is required",
                    "pass the two branch names previously committed with aether_git_commit_3d_snapshot",
                ));
            };
            let (Some(base_snap), Some(head_snap)) = (
                state.git_branches.get(base).cloned(),
                state.git_branches.get(head).cloned(),
            ) else {
                let existing: Vec<&String> = state.git_branches.keys().collect();
                return Ok(tool_unsupported(
                    name,
                    format!("branch(es) '{}' / '{}' are not committed in this workspace", base, head),
                    format!("commit both branches first; existing branches: {:?}", existing),
                ));
            };
            let report = compute_3d_git_visual_diff(&base_snap, &head_snap);
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "base_branch": base,
                    "head_branch": head,
                    "base_step_index": base_snap.step_index,
                    "head_step_index": head_snap.step_index,
                    "diff": report,
                }),
                Some(format!("Computed 3D visual diff between '{}' and '{}'.", base, head)),
            ))
        }
        "aether_trigger_self_healing_loop" => {
            if state.source_code.trim().is_empty() {
                return Ok(tool_unsupported(
                    name,
                    "there is no .aether source to heal",
                    "call aether_apply_code_patch first",
                ));
            }
            // Review H1: a patch only counts when it really changes the model. WP-K4's partially
            // feasible fillet reports `fallback_value_mm == requested_value_mm` (a reduced
            // *selection*, not a reduced radius): rewriting the radius to the same number changes
            // nothing, and the old code still answered "Applied 1 patch(es)" while the audit kept
            // reporting WARN_FILLET_DEGRADED — a success-without-a-change lie. The orchestrator
            // now separates applied patches from no-ops; a run whose every patch is a no-op is an
            // explicit unsupported/no-op answer, never a success.
            let outcome = SelfHealingOrchestrator::apply_healing_patches_report(&state.source_code, &state.snapshots)?;
            let warnings_before = state.snapshots.iter().filter(|s| s.healing_warning.is_some()).count();
            if outcome.applied > 0 && !outcome.source.is_empty() {
                state.source_code = outcome.source.clone();
                let ast = parse_aether_module(&outcome.source).map_err(|d| d.to_string())?;
                let report = state
                    .evaluator
                    .lock()
                    .map_err(|_| "evaluator lock poisoned".to_string())?
                    .evaluate(&ast, &state.kernel)?;
                state.multi_body_aggregate = report.multi_body;
                state.snapshots = report.snapshots;
                state.snapshot_roles = classify_snapshot_body_roles(&ast, state.snapshots.len());
                state.snapshot_fillet_requests = classify_snapshot_fillet_requests(&ast, state.snapshots.len());
                state.last_final_handle = report.final_handle;
                state.active_step_index = state.snapshots.len().saturating_sub(1);
                // WP-W10 / K1: the healed source is a full re-evaluation, so the workspace is an
                // untruncated timeline again and the named bodies are the healed program's.
                state.rollback_source = None;
                state.rollback_step = None;
                state.named_solids = report.solids;
            } else if !outcome.noop_patches.is_empty() {
                // Nothing could be changed: report the no-op explicitly (review H1).
                let reasons: Vec<String> = outcome
                    .noop_patches
                    .iter()
                    .map(|noop| format!("step {}: {}", noop.step_index, noop.reason))
                    .collect();
                return Ok(tool_unsupported(
                    name,
                    format!(
                        "the self-healing loop changed nothing ({}/{} warning(s) are no-op patches): {}",
                        outcome.noop_patches.len(),
                        warnings_before,
                        reasons.join("; ")
                    ),
                    "the degradation is not a radius that can be reduced — change the selection (drop the \
                     skipped edges) or the requested radius instead of re-running the loop",
                ));
            }
            let warnings_after = state.snapshots.iter().filter(|s| s.healing_warning.is_some()).count();
            let noop_payload: Vec<Value> = outcome
                .noop_patches
                .iter()
                .map(|noop| {
                    json!({
                        "step_index": noop.step_index,
                        "requested_value_mm": noop.requested_value_mm,
                        "fallback_value_mm": noop.fallback_value_mm,
                        "reason": noop.reason,
                    })
                })
                .collect();
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "patches_applied": outcome.applied,
                    "noop_patches": noop_payload,
                    "warnings_before": warnings_before,
                    "warnings_after": warnings_after,
                    "patched_source": state.source_code,
                    "snapshot_count": state.snapshots.len(),
                }),
                Some(if outcome.applied == 0 {
                    "No self-healing warning needed a patch.".to_string()
                } else {
                    format!(
                        "Applied {} self-healing patch(es); {} warning(s) remain{}.",
                        outcome.applied,
                        warnings_after,
                        if outcome.noop_patches.is_empty() {
                            String::new()
                        } else {
                            format!("; {} no-op patch(es) were not counted", outcome.noop_patches.len())
                        }
                    )
                }),
            ))
        }
        // WP-D5 / M04–M05: STEP import product entry. The payload is resolved here (path read /
        // base64 / inline text) and imported by `import_step_bytes`, which is also what
        // `POST /api/import/stp` calls with its raw request body.
        "aether_import_step" => {
            let payload = match resolve_step_import_payload(name, args) {
                Ok(payload) => payload,
                Err(response) => return Ok(response),
            };
            let activate = args.get("activate").and_then(Value::as_bool).unwrap_or(true);
            import_step_bytes(state, name, &payload.bytes, &payload.origin, activate)
        }
        // WP-D6 / M05-M26: 2D drawing import (DXF / IGES). The readers are format-level, so the
        // resolved payload goes straight into the shared entry the HTTP channel also calls.
        "aether_import_dxf" => {
            let payload = match resolve_drawing_import_payload(name, args, "DXF", "dxf_text", "dxf_base64") {
                Ok(payload) => payload,
                Err(response) => return Ok(response),
            };
            let endpoint_tolerance_mm = match optional_tolerance_mm(
                name,
                args,
                "endpoint_tolerance_mm",
                aether_kernel::profile2d::DEFAULT_ENDPOINT_TOLERANCE_MM,
            ) {
                Ok(value) => value,
                Err(response) => return Ok(response),
            };
            let chord_tolerance_mm = match optional_tolerance_mm(
                name,
                args,
                "chord_tolerance_mm",
                aether_kernel::profile2d::DEFAULT_CHORD_TOLERANCE_MM,
            ) {
                Ok(value) => value,
                Err(response) => return Ok(response),
            };
            let layers = match dxf_layer_filter(name, args) {
                Ok(layers) => layers,
                Err(response) => return Ok(response),
            };
            import_dxf_bytes(
                state,
                name,
                &payload.bytes,
                &payload.origin,
                endpoint_tolerance_mm,
                chord_tolerance_mm,
                layers,
            )
        }
        "aether_import_iges" => {
            let payload = match resolve_drawing_import_payload(name, args, "IGES", "iges_text", "iges_base64") {
                Ok(payload) => payload,
                Err(response) => return Ok(response),
            };
            import_iges_bytes(state, name, &payload.bytes, &payload.origin)
        }
        // WP-I10 / M10: design table + parameter sweep. One model, one cheap summary per
        // configuration (volume / bbox / centroid / mass); a bad row is that row's own error and
        // never aborts the batch. Runs on a private kernel, so the workspace state is untouched.
        "aether_parameter_sweep" => crate::design_table::dispatch_parameter_sweep(state, name, args),
        _ => Err(format!("Unknown MCP tool '{}'", name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contract D01/D17 (WP0.3): the manufacturing bundle must carry the schema its STEP bytes
    /// really declare — not the requested flavour. `ap242` is the request; `schema` is the measured
    /// answer, and it has to equal the file's `FILE_SCHEMA`. A hard-coded "AP242" string would pass
    /// the equality only while the writer also declares AP242, which is the invariant pinned here.
    #[test]
    fn bundle_reports_the_schema_its_step_bytes_declare() {
        let mut state = McpWorkspaceState::default();
        let applied = dispatch_mcp_tool(
            &mut state,
            "aether_apply_code_patch",
            &json!({ "source_code": "let r = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);" }),
        )
        .expect("aether_apply_code_patch must dispatch");
        assert_eq!(applied["supported"], true, "{}", applied);

        let result = dispatch_mcp_tool(
            &mut state,
            "aether_export_manufacturing_bundle",
            &json!({ "part_name": "Wp03Probe" }),
        )
        .expect("aether_export_manufacturing_bundle must dispatch");
        assert_eq!(result["supported"], true, "{}", result);

        let stp = result["bundle"]["stp"].as_str().expect("STEP text");
        let declared =
            aether_contracts::step_file_schema(stp.as_bytes()).expect("the exported STEP must declare FILE_SCHEMA");
        assert_eq!(
            declared,
            aether_contracts::StepSchema::Ap242,
            "both AETHER-CAD export paths must declare AP242 (register D01); bytes start: {}",
            &stp[..stp.len().min(160)]
        );
        assert_eq!(
            result["schema"].as_str(),
            Some(declared.as_str()),
            "the bundle must report the *measured* schema, not the requested flag: {result}"
        );
        assert_eq!(
            result["ap242"], true,
            "the requested-flavour flag keeps its old meaning"
        );
        assert!(
            result["schema_source"]
                .as_str()
                .unwrap_or_default()
                .contains("FILE_SCHEMA"),
            "the payload must say where the schema came from: {result}"
        );
    }

    #[test]
    fn joint_kind_parser_accepts_aliases_and_rejects_garbage() {
        assert_eq!(parse_joint_kind("Revolute"), Some(JointKind::Revolute));
        assert_eq!(parse_joint_kind("hinge"), Some(JointKind::Revolute));
        assert_eq!(parse_joint_kind("slider"), Some(JointKind::Prismatic));
        assert_eq!(parse_joint_kind("gear_coupling"), Some(JointKind::GearCoupling));
        assert_eq!(parse_joint_kind("nonsense"), None);
    }

    #[test]
    fn voxel_grid_follows_the_part_extents() {
        let (grid, size) = derive_voxel_grid([100.0, 80.0, 50.0], 12.5).unwrap();
        assert_eq!(size, 12.5);
        assert_eq!(grid, [8, 6, 4]);
        assert!(derive_voxel_grid([100.0, 80.0, 50.0], 0.0).is_none());
        assert!(derive_voxel_grid([0.0, 80.0, 50.0], 10.0).is_none());
    }

    #[test]
    fn tool_count_and_names_are_stable() {
        let tools = list_mcp_tools();
        // 30 since WP-W10/K1 added `aether_check_interference` (the multi-body narrow phase, which
        // was library-only before). 29 since WP-D6 added `aether_import_dxf` and
        // `aether_import_iges` (2D drawing import, M05/M26). 27 after WP-D5 added
        // `aether_import_step`; 26 after WP-I10 added `aether_parameter_sweep` (design table /
        // parameter sweep, M10); 25 after WP-D1 added `aether_mass_properties`; 24 before it. The
        // assertion stays exact — the count is pinned, not approximated; adding a tool must update
        // the count and the pinned name list in the same change (see WP-D6 REPORT §4).
        assert_eq!(tools.len(), 30);
        let names: Vec<&str> = tools.iter().map(|t| t.name).collect();
        assert!(names.contains(&"aether_render_section_cut"));
        assert!(names.contains(&"aether_search_standard_parts"));
        assert!(names.contains(&"aether_mass_properties"));
        assert!(names.contains(&"aether_parameter_sweep"));
        assert!(names.contains(&"aether_import_step"));
        assert!(names.contains(&"aether_import_dxf"));
        assert!(names.contains(&"aether_import_iges"));
        assert!(names.contains(&"aether_check_interference"));
        assert_eq!(
            names.iter().collect::<std::collections::HashSet<_>>().len(),
            30,
            "tool names must be unique"
        );
    }

    #[test]
    fn fresh_workspace_stub_tools_are_unsupported_not_fabricated() {
        let mut state = McpWorkspaceState::default();
        for tool in [
            "aether_render_section_cut",
            "aether_fit_nurbs_from_point_cloud",
            "aether_evaluate_surface_continuity",
            "aether_run_fast_fea_static",
            "aether_search_standard_parts",
            "aether_check_dfm_manufacturability",
        ] {
            let result = dispatch_mcp_tool(&mut state, tool, &json!({})).unwrap();
            assert_eq!(result["supported"], false, "{} must be unsupported", tool);
            assert_eq!(result["status"], "unsupported", "{} status", tool);
            assert!(
                result["reason"].as_str().map(str::is_empty) == Some(false),
                "{} must carry a reason",
                tool
            );
            assert_eq!(result["tool"], tool);
        }
    }

    #[test]
    fn spatial_anchors_report_an_honest_list_instead_of_unsupported() {
        let mut state = McpWorkspaceState::default();

        // Negative control: zero anchors is a real answer (an empty list), not an
        // unsupported capability and not a fabricated success.
        let empty = dispatch_mcp_tool(&mut state, "aether_get_spatial_anchors", &json!({})).unwrap();
        assert_eq!(empty["supported"], true, "{}", empty);
        assert_eq!(empty["status"], "ok");
        assert_eq!(empty["source"], "workspace");
        assert_eq!(empty["tool"], "aether_get_spatial_anchors");
        assert_eq!(empty["anchor_count"], 0);
        assert_eq!(empty["anchors"].as_array().map(Vec::len), Some(0));
        assert!(
            empty.get("reason").is_none(),
            "a supported result must not carry an unsupported reason: {}",
            empty
        );
        assert!(
            empty["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("No spatial anchors"),
            "the empty state must say it is empty: {}",
            empty
        );

        // The HTTP channel writes this same store; a registered anchor must surface verbatim.
        state.spatial_anchors.push(SpatialAnchorContract {
            anchor_id: "@SpatialAnchor_01".into(),
            target_feature_name: "main_servo_bore".into(),
            picked_face_ids: vec![7],
            picked_edge_ids: vec![],
            brush_stroke_world_pts: vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]],
            local_normal: [0.0, 0.0, 1.0],
            inferred_semantic_selector: "faces(normal ~ +Z)".into(),
            user_prompt_note: "brush".into(),
        });
        let listed = dispatch_mcp_tool(&mut state, "aether_get_spatial_anchors", &json!({})).unwrap();
        assert_eq!(listed["supported"], true);
        assert_eq!(listed["anchor_count"], 1);
        assert_eq!(listed["anchors"].as_array().map(Vec::len), Some(1));
        assert_eq!(listed["anchors"][0]["anchor_id"], "@SpatialAnchor_01");
        assert_eq!(listed["anchors"][0]["picked_face_ids"], json!([7]));
    }

    // ------------------------------------------------------------------
    // WP-S12: STEP metadata authority (D04) and analytic IGES entities (M26)
    // ------------------------------------------------------------------

    const WP_S12_PART_NAME: &str = "GBX-45-HOUSING";

    fn first_string_argument(text: &str, token: &str) -> Option<String> {
        let token_at = text.find(token)?;
        let mut at = token_at + token.len();
        let bytes = text.as_bytes();
        while matches!(
            bytes.get(at),
            Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b',')
        ) {
            at += 1;
        }
        if bytes.get(at) != Some(&b'\'') {
            return None;
        }
        let mut i = at + 1;
        let mut value = String::new();
        while i < bytes.len() {
            if bytes[i] == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    value.push('\'');
                    i += 2;
                    continue;
                }
                return Some(value);
            }
            value.push(bytes[i] as char);
            i += 1;
        }
        None
    }

    fn product_id_and_name(stp: &str) -> Option<(String, String)> {
        let token_at = stp.find("PRODUCT(")?;
        let mut at = token_at + "PRODUCT(".len();
        let bytes = stp.as_bytes();
        let mut args = Vec::new();
        for _ in 0..2 {
            while matches!(bytes.get(at), Some(b' ') | Some(b',')) {
                at += 1;
            }
            if bytes.get(at) != Some(&b'\'') {
                return None;
            }
            let mut i = at + 1;
            let mut value = String::new();
            while i < bytes.len() {
                if bytes[i] == b'\'' {
                    if bytes.get(i + 1) == Some(&b'\'') {
                        value.push('\'');
                        i += 2;
                        continue;
                    }
                    break;
                }
                value.push(bytes[i] as char);
                i += 1;
            }
            args.push(value);
            at = i + 1;
        }
        if args.len() == 2 {
            Some((args[0].clone(), args[1].clone()))
        } else {
            None
        }
    }

    fn export_bundle(state: &mut McpWorkspaceState, part_name: &str) -> Value {
        dispatch_mcp_tool(
            state,
            "aether_export_manufacturing_bundle",
            &json!({ "part_name": part_name }),
        )
        .expect("aether_export_manufacturing_bundle must dispatch")
    }

    /// Contract D04: the shipped STEP carries the caller's part name in both `FILE_NAME` and
    /// `PRODUCT`, for the analytic writer (default build) and the OCCT writer (occt build, where the
    /// fillet handle is OCCT-owned). The schema declaration and the B-Rep entities are untouched.
    #[test]
    fn step_product_name_is_part_name() {
        let mut state = McpWorkspaceState::default();
        dispatch_mcp_tool(
            &mut state,
            "aether_apply_code_patch",
            &json!({ "source_code": "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);" }),
        )
        .expect("apply must dispatch");

        let result = export_bundle(&mut state, WP_S12_PART_NAME);
        assert_eq!(result["supported"], true, "{result}");
        let stp = result["bundle"]["stp"].as_str().expect("STEP text");
        assert_eq!(
            first_string_argument(stp, "FILE_NAME(").as_deref(),
            Some("GBX-45-HOUSING.stp"),
            "FILE_NAME must carry the requested part name, got {}",
            &stp[..stp.len().min(240)]
        );
        assert_eq!(
            product_id_and_name(stp),
            Some((WP_S12_PART_NAME.to_string(), WP_S12_PART_NAME.to_string())),
            "PRODUCT must carry the requested part name, got {}",
            &stp[..stp.len().min(240)]
        );
        assert!(
            !stp.contains("PRODUCT('box'") && !stp.contains("PRODUCT('drill_hole'"),
            "the writer's internal feature name must not survive inside PRODUCT"
        );
        // The retitle is metadata-only: the measured schema is still AP242.
        assert_eq!(result["schema"], "AP242", "{result}");
        assert_eq!(
            aether_contracts::step_file_schema(stp.as_bytes()).expect("FILE_SCHEMA"),
            aether_contracts::StepSchema::Ap242
        );
    }

    /// The OCCT build's fillet path is OCCT-owned (contract D2 row 11), so its STEP bytes come from
    /// the OpenCASCADE writer whose own header says `Open CASCADE Shape Model` / `COMPOUND`. The
    /// export layer must retitle exactly those bytes (register D04 lists both backends).
    #[cfg(feature = "occt")]
    #[test]
    fn step_product_name_is_part_name_on_an_occt_written_step() {
        let mut state = McpWorkspaceState::default();
        dispatch_mcp_tool(
            &mut state,
            "aether_apply_code_patch",
            &json!({
                "source_code": "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)\n    |> fillet(target = edges(convex), radius = 6.0mm);"
            }),
        )
        .expect("apply must dispatch");

        // Pre-condition: this handle's writer really is OpenCASCADE (otherwise the test proves
        // nothing about the occt path).
        let handle = state.last_final_handle.expect("a final handle");
        let raw = String::from_utf8_lossy(&state.kernel.write_step(handle).expect("write_step")).into_owned();
        assert!(
            raw.contains("Open CASCADE Shape Model") || raw.contains("PRODUCT('COMPOUND'"),
            "expected the OpenCASCADE writer's default header, got {}",
            &raw[..raw.len().min(400)]
        );

        let result = export_bundle(&mut state, WP_S12_PART_NAME);
        assert_eq!(result["supported"], true, "{result}");
        let stp = result["bundle"]["stp"].as_str().expect("STEP text");
        assert_eq!(
            first_string_argument(stp, "FILE_NAME(").as_deref(),
            Some("GBX-45-HOUSING.stp")
        );
        assert_eq!(
            product_id_and_name(stp),
            Some((WP_S12_PART_NAME.to_string(), WP_S12_PART_NAME.to_string()))
        );
        assert!(!stp.contains("Open CASCADE Shape Model"));
        assert!(!stp.contains("PRODUCT('COMPOUND'"));
    }

    /// One parsed IGES entity record: the Type number plus its numeric parameter data.
    #[derive(Debug)]
    struct ParsedIgesEntity {
        entity_type: usize,
        params: Vec<f64>,
    }

    /// Parse an IGES 5.3 file into its entity records while checking the 80-column record contract.
    ///
    /// Returns `(entities, errors)`: `errors` is empty only for a structurally sound file (every
    /// line 80 columns, DE pairs pointing at parameter data that starts with the same Type and ends
    /// with `;`).
    fn parse_iges_entities(text: &str) -> (Vec<ParsedIgesEntity>, Vec<String>) {
        let lines: Vec<&str> = text.lines().collect();
        let mut errors = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if line.len() != 80 {
                errors.push(format!(
                    "line {} has {} columns (IGES requires 80)",
                    index + 1,
                    line.len()
                ));
            }
        }
        let de_lines: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|l| l.len() == 80 && &l[72..73] == "D")
            .collect();
        let p_lines: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|l| l.len() == 80 && &l[72..73] == "P")
            .collect();
        // IGES 5.3: a global/parameter record may only be broken *between* parameters, so every
        // non-final record's data must end at a separator. A value split across two records (the
        // blind 72/64-byte chunking bug class) is caught here.
        let g_lines: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|l| l.len() == 80 && &l[72..73] == "G")
            .collect();
        for (index, line) in g_lines.iter().enumerate() {
            let data = line[0..72].trim_end();
            let last = index + 1 == g_lines.len();
            if last && !data.ends_with(';') {
                errors.push("the IGES global section must end with ';'".to_string());
            } else if !last && !data.ends_with(',') {
                errors.push(format!("global record {} splits a parameter: {data:?}", index + 1));
            }
        }
        for (index, line) in p_lines.iter().enumerate() {
            let data = line[0..64].trim_end();
            if data.is_empty() {
                errors.push(format!("parameter record {} is empty", index + 1));
            } else if !data.ends_with(',') && !data.ends_with(';') {
                errors.push(format!("parameter record {} splits a value: {data:?}", index + 1));
            }
        }
        if !de_lines.len().is_multiple_of(2) {
            errors.push(format!("odd number of directory-entry lines: {}", de_lines.len()));
        }
        let mut entities = Vec::new();
        for pair in de_lines.chunks(2) {
            if pair.len() != 2 {
                break;
            }
            let entity_type: usize = match pair[0][0..8].trim().parse() {
                Ok(value) => value,
                Err(_) => {
                    errors.push(format!("unparsable entity type in DE line {:?}", &pair[0][0..8]));
                    continue;
                }
            };
            let pd_start: usize = match pair[0][8..16].trim().parse() {
                Ok(value) => value,
                Err(_) => {
                    errors.push(format!("unparsable parameter pointer in DE line {:?}", &pair[0][8..16]));
                    continue;
                }
            };
            let pd_count: usize = match pair[1][24..32].trim().parse() {
                Ok(value) => value,
                Err(_) => {
                    errors.push(format!(
                        "unparsable parameter line count in DE line {:?}",
                        &pair[1][24..32]
                    ));
                    continue;
                }
            };
            if pd_start == 0 || pd_start > p_lines.len() || pd_start - 1 + pd_count > p_lines.len() {
                errors.push(format!(
                    "entity {entity_type} parameter pointer {pd_start}+{pd_count} outside the {} parameter lines",
                    p_lines.len()
                ));
                continue;
            }
            let mut raw = String::new();
            for line in &p_lines[pd_start - 1..pd_start - 1 + pd_count] {
                raw.push_str(&line[0..64]);
            }
            let raw = raw.trim().to_string();
            if !raw.starts_with(&format!("{entity_type},")) {
                errors.push(format!("entity {entity_type} parameter data starts with {raw:?}"));
            }
            if !raw.ends_with(';') {
                errors.push(format!("entity {entity_type} parameter data does not end with ';'"));
            }
            let body = raw
                .trim_end_matches(';')
                .split_once(',')
                .map(|(_head, tail)| tail)
                .unwrap_or("");
            let params: Vec<f64> = body
                .split(',')
                .filter(|value| !value.trim().is_empty())
                .filter_map(|value| value.trim().parse::<f64>().ok())
                .collect();
            entities.push(ParsedIgesEntity { entity_type, params });
        }
        (entities, errors)
    }

    /// Register M26: an ordinary planar/cylindrical part must produce **non-empty IGES entity
    /// records that match the part** — not a 0-byte payload and not only NURBS Type 126/128.
    #[test]
    fn iges_entity_written() {
        // ---- a 100 x 80 x 50 box: six Type-190 plane surfaces, at the box's own face planes -----
        let mut state = McpWorkspaceState::default();
        dispatch_mcp_tool(
            &mut state,
            "aether_apply_code_patch",
            &json!({ "source_code": "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);" }),
        )
        .expect("apply must dispatch");
        let result = export_bundle(&mut state, "IgesBox");
        assert_eq!(result["supported"], true, "{result}");
        let igs = result["bundle"]["igs"].as_str().unwrap_or("");
        assert!(
            !igs.is_empty(),
            "an ordinary analytic box must produce IGES bytes, unavailable = {:?}",
            result["unavailable"]
        );
        assert!(
            !result["unavailable"].get("igs").is_some(),
            "IGES must be available for a plane/cylinder part: {result}"
        );
        assert_eq!(result["bundle_info"]["igs_representation"]["trimmed"], false);
        assert_eq!(
            result["bundle_info"]["igs_representation"]["kind"],
            "ANALYTIC_SURFACE_RECORDS"
        );

        let (entity_box_entities, errors) = parse_iges_entities(igs);
        assert!(errors.is_empty(), "IGES structural errors: {errors:?}");
        assert_eq!(
            result["bundle_info"]["igs_entity_count"].as_u64().unwrap_or(0) as usize,
            entity_box_entities.len(),
            "the reported IGES entity count must equal the records in the shipped file"
        );
        assert_eq!(entity_box_entities.len(), 6, "a box has 6 exact face surfaces");
        assert!(
            entity_box_entities.iter().all(|entity| entity.entity_type == 190),
            "a planar box must be written as IGES Type 190 planes, got {:?}",
            entity_box_entities.iter().map(|e| e.entity_type).collect::<Vec<_>>()
        );
        // Content match: each plane is the supporting plane of one box face (unit normal + offset
        // along the normal), so the six unbounded planes determine the 100 x 80 x 50 box exactly.
        let expected: [([f64; 3], f64); 6] = [
            ([1.0, 0.0, 0.0], 100.0),
            ([-1.0, 0.0, 0.0], 0.0),
            ([0.0, 1.0, 0.0], 80.0),
            ([0.0, -1.0, 0.0], 0.0),
            ([0.0, 0.0, 1.0], 50.0),
            ([0.0, 0.0, -1.0], 0.0),
        ];
        for (normal, offset) in expected {
            let found = entity_box_entities.iter().any(|entity| {
                let p = &entity.params;
                p.len() >= 6
                    && (p[3] - normal[0]).abs() < 1e-6
                    && (p[4] - normal[1]).abs() < 1e-6
                    && (p[5] - normal[2]).abs() < 1e-6
                    && (p[3] * p[0] + p[4] * p[1] + p[5] * p[2] - offset).abs() < 1e-6
            });
            assert!(
                found,
                "IGES plane records must contain the box face {{normal {normal:?}, offset {offset}}}, got {:?}",
                entity_box_entities.iter().map(|e| e.params.clone()).collect::<Vec<_>>()
            );
        }

        // ---- a cylinder: two end planes + one exact Type-192 right circular cylindrical surface ---
        let mut state = McpWorkspaceState::default();
        dispatch_mcp_tool(
            &mut state,
            "aether_apply_code_patch",
            &json!({ "source_code": "let c = cylinder(radius = 20.0mm, height = 40.0mm);" }),
        )
        .expect("apply must dispatch");
        let result = export_bundle(&mut state, "IgesCylinder");
        let igs = result["bundle"]["igs"].as_str().unwrap_or("");
        assert!(!igs.is_empty(), "a cylinder must produce IGES bytes: {result}");
        let (entities, errors) = parse_iges_entities(igs);
        assert!(errors.is_empty(), "IGES structural errors: {errors:?}");
        let cylinders: Vec<&ParsedIgesEntity> = entities.iter().filter(|entity| entity.entity_type == 192).collect();
        assert_eq!(cylinders.len(), 1, "a cylinder part has exactly one cylindrical face");
        let p = &cylinders[0].params;
        assert!(p.len() >= 10, "Type 192 needs point+axis+radius+ref-dir, got {p:?}");
        assert!(
            (p[6].abs() - 20.0).abs() < 1e-6,
            "cylinder radius must be 20 mm, got {}",
            p[6]
        );
        assert!(
            (p[3] * p[3] + p[4] * p[4] + p[5] * p[5] - 1.0).abs() < 1e-6,
            "Type 192 axis must be a unit vector, got {:?}",
            &p[3..6]
        );
        assert!(
            p[3].abs() < 1e-6 && p[4].abs() < 1e-6 && (p[5].abs() - 1.0).abs() < 1e-6,
            "the cylinder axis must be +/-Z, got {:?}",
            &p[3..6]
        );
        assert_eq!(
            entities.iter().filter(|entity| entity.entity_type == 190).count(),
            2,
            "a cylinder part has two planar end caps"
        );
        assert!(
            entities
                .iter()
                .all(|entity| entity.entity_type == 190 || entity.entity_type == 192),
            "the analytic IGES writer must not claim NURBS entities for a plane/cylinder part"
        );
    }

    /// Negative control for register M26 / contract D17 rule 5: a solid the IGES writer cannot
    /// encode must become an explicit reason, never a silently empty payload, and an empty exact
    /// B-Rep must be refused instead of producing a header-only file.
    #[test]
    fn iges_refuses_unwritable_solids_instead_of_shipping_an_empty_payload() {
        use aether_kernel::exact_brep::{
            Axis2Placement3D, ExactManifoldSolidBRep, ExactSurface3D, TopoAdvancedFace, TopoShell,
        };
        use nalgebra::Vector3;
        use std::collections::BTreeMap;

        // (a) no exact B-Rep at all: the channel must report itself unavailable, not return "".
        let faceted_only = aether_kernel::brep::BRepSolid {
            name: "faceted".into(),
            vertices: Vec::new(),
            faces: Vec::new(),
            edges: Vec::new(),
            exact_brep: None,
            volume_mm3: 0.0,
            surface_area_mm2: 0.0,
            center_of_mass: [0.0; 3],
            bbox_min: [0.0; 3],
            bbox_max: [0.0; 3],
            is_watertight: false,
        };
        let mut unavailable = Map::new();
        let (content, _nurbs, _rational, entities, representation) =
            build_iges_channel(&faceted_only, "FacetedOnly", &mut unavailable);
        assert!(content.is_null(), "an unwritable solid must not ship IGES bytes");
        assert_eq!(entities, json!(0));
        assert!(representation.is_null());
        let reason = unavailable.get("igs").and_then(Value::as_str).unwrap_or("");
        assert!(
            reason.contains("IGES") || reason.contains("exact"),
            "the unavailability reason must name the IGES gap, got {reason:?}"
        );

        // (b) an exact B-Rep whose faces are surfaces this writer does not encode yet (sphere).
        let mut faces = BTreeMap::new();
        faces.insert(
            1u32,
            TopoAdvancedFace {
                id: 1,
                surface: ExactSurface3D::Spherical {
                    placement: Axis2Placement3D::new(Point3::origin(), Vector3::z(), Vector3::x()),
                    radius: 5.0,
                },
                same_sense: true,
                bounds: Vec::new(),
                provenance_feature: "sphere".into(),
                rgb_color: None,
            },
        );
        let spherical = ExactManifoldSolidBRep {
            name: "sphere".into(),
            outer_shell: TopoShell {
                id: 1,
                is_closed: true,
                face_ids: vec![1],
            },
            void_shells: Vec::new(),
            vertices: BTreeMap::new(),
            edges: BTreeMap::new(),
            faces,
            pmi_annotations: Vec::new(),
        };
        let err = export_analytic_solid_iges(&spherical, "Sphere").expect_err("sphere must be refused");
        assert!(
            err.contains("Spherical") && err.contains("190") && err.contains("192"),
            "the refusal must name the unwritable surface kind and the supported types, got {err}"
        );

        // (c) an empty exact B-Rep: refused, so the writer can never emit a header-only IGES file.
        let empty = ExactManifoldSolidBRep {
            name: "empty".into(),
            outer_shell: TopoShell {
                id: 1,
                is_closed: true,
                face_ids: Vec::new(),
            },
            void_shells: Vec::new(),
            vertices: BTreeMap::new(),
            edges: BTreeMap::new(),
            faces: BTreeMap::new(),
            pmi_annotations: Vec::new(),
        };
        let err = export_analytic_solid_iges(&empty, "Empty").expect_err("an empty B-Rep must be refused");
        assert!(err.contains("0 entity records"), "unexpected reason: {err}");
    }
}
