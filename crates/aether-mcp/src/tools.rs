use aether_assembly::dfm::{DfmAuditor, ManufacturingProcess};
use aether_assembly::fea_lite::FastVoxelFeaSolver;
use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, GeometryKernelTrait, SemanticPredicateContract,
    SemanticSelectorContract, SpatialAnchorContract, TopologyDomain,
};
use aether_decompiler::aag::AttributedAdjacencyGraph;
use aether_decompiler::codegen::generate_aether_dsl;
use aether_decompiler::recognizer::FeatureRecognizer;
use aether_kernel::brep::tessellate_brep_solid;
use aether_kernel::hlr_drafting::{AnalyticalHlrEngine, HlrViewProjection, OrthoProjectionView};
use aether_kernel::iges_io::Iges53Exporter;
use aether_kernel::mesh_3mf_stl::{export_3mf_bytes, export_ascii_stl};
use aether_kernel::sdf::{generate_lattice_infill_mesh, LatticeKind};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::tessellator::{HybridGeometryKernel, StoredSolidState};
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use aether_render::constructive_player::ConstructiveTimelinePlayer;
use aether_render::headless_vlm::HeadlessVlmSheetRenderer;
use aether_render::visual_diff::compute_3d_git_visual_diff;
use base64::Engine;
use nalgebra::Point3;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use std::sync::{Arc, Mutex};

use crate::catalog;
use crate::honesty::{tool_mock, tool_ok, tool_unsupported, SOURCE_CATALOG, SOURCE_KERNEL, SOURCE_WORKSPACE};
use crate::introspection::GeometryHealthAuditor;
use crate::section::slice_solid_at_z;
use crate::self_healing::SelfHealingOrchestrator;
use crate::surfaces::{
    analytic_gaussian_curvature, analytic_principal_curvatures, evaluate_analytic_continuity,
    evaluate_nurbs_seam_continuity, exact_nurbs_patches, fit_bspline_curve_lsq, fit_bspline_surface_interp,
    sample_nurbs_patch_curvatures,
};

pub struct McpWorkspaceState {
    pub source_code: String,
    pub snapshots: Vec<ConstructiveStepSnapshot>,
    pub active_step_index: usize,
    pub spatial_anchors: Vec<SpatialAnchorContract>,
    pub git_branches: HashMap<String, ConstructiveStepSnapshot>,
    pub kernel: HybridGeometryKernel,
    pub evaluator: Mutex<IncrementalDagEvaluator>,
    pub player: ConstructiveTimelinePlayer,
    pub mechanism: MechanismAssembly,
    pub last_final_handle: Option<u64>,
}

impl Default for McpWorkspaceState {
    fn default() -> Self {
        Self {
            source_code: String::new(),
            snapshots: Vec::new(),
            active_step_index: 0,
            spatial_anchors: Vec::new(),
            git_branches: HashMap::new(),
            kernel: HybridGeometryKernel::new(),
            evaluator: Mutex::new(IncrementalDagEvaluator::new()),
            player: ConstructiveTimelinePlayer::default(),
            mechanism: MechanismAssembly::default(),
            last_final_handle: None,
        }
    }
}

pub struct McpToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

pub fn list_24_mcp_tools() -> Vec<McpToolSpec> {
    let empty_obj = || json!({"type": "object", "properties": {}});
    vec![
        McpToolSpec {
            name: "aether_apply_code_patch",
            description: "Compile and evaluate .aether parametric CAD source code, run geometry health audit, and generate snapshots.",
            input_schema: json!({
                "type": "object",
                "properties": { "source_code": { "type": "string" } },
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
            description: "Set active constructive timeline cursor to step_index.",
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
            description: "Run 5-class AI spatial error and topology health audit on all timeline snapshots.",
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
    ]
}

// ---------------------------------------------------------------------------
// Workspace helpers
// ---------------------------------------------------------------------------

/// Final evaluated solid of the workspace, if any.
///
/// The MCP workspace tracks one kernel handle per evaluated timeline (the final handle); snapshot
/// lookups are separate so a rolled-back cursor does not silently change the solid a tool probes.
fn active_solid(state: &McpWorkspaceState) -> Option<Arc<StoredSolidState>> {
    let handle = state.last_final_handle?;
    state.kernel.get_solid(handle).ok()
}

fn active_snapshot(state: &McpWorkspaceState) -> Option<ConstructiveStepSnapshot> {
    state.snapshots.get(state.active_step_index).cloned()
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

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

pub fn dispatch_mcp_tool(state: &mut McpWorkspaceState, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        // ------------------------------------------------------------------
        // 1. Source evaluation
        // ------------------------------------------------------------------
        "aether_apply_code_patch" => {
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
            let report = state
                .evaluator
                .lock()
                .map_err(|_| "evaluator lock poisoned".to_string())?
                .evaluate(&ast, &state.kernel)?;
            let step_count = report.snapshots.len();
            let cache_hits = report.cache_hits;
            let kernel_calls = report.kernel_calls;
            let final_handle = report.final_handle;
            state.source_code = src;
            state.snapshots = report.snapshots;
            state.last_final_handle = final_handle;
            state.active_step_index = step_count.saturating_sub(1);
            let issues = GeometryHealthAuditor::audit_timeline(&state.snapshots);
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "step_count": step_count,
                    "cache_hits": cache_hits,
                    "kernel_calls": kernel_calls,
                    "final_handle": final_handle,
                    "health_issues": issues,
                }),
                Some(format!(
                    "Evaluated {} step(s) on HybridGeometryKernel ({} cache hit(s), {} kernel call(s)).",
                    step_count, cache_hits, kernel_calls
                )),
            ))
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
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "params": params,
                    "feature_count": feature_count,
                    "source_char_count": state.source_code.chars().count(),
                    "source_loaded": true,
                }),
                Some(format!(
                    "Parsed {} parameter(s) and {} feature pipeline(s).",
                    params.len(),
                    feature_count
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
            let active = requested.min(last);
            state.active_step_index = active;
            let feature = state.snapshots[active].feature_name.clone();
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "requested_step_index": requested,
                    "active_step_index": active,
                    "clamped": active != requested,
                    "step_count": state.snapshots.len(),
                    "feature_name": feature,
                }),
                Some(format!("Active constructive step = {} ('{}').", active, feature)),
            ))
        }
        // ------------------------------------------------------------------
        // 2. Topology / measurement
        // ------------------------------------------------------------------
        "aether_query_topology_selector" => {
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available to query",
                    "call aether_apply_code_patch first",
                ));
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
                    "solid": st.solid.name,
                }),
                Some(format!("Selector matched {} face(s).", ids.len())),
            ))
        }
        "aether_measure_spatial_distance" => {
            let (Some(a), Some(b)) = (parse_point3(&args["point_a"]), parse_point3(&args["point_b"])) else {
                return Ok(tool_unsupported(
                    name,
                    "point_a and point_b must both be finite 3-element [x, y, z] arrays",
                    "pass point_a and point_b, e.g. [[0,0,0],[10,0,0]]",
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
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available to section",
                    "call aether_apply_code_patch first",
                ));
            };
            let solid = &st.solid;
            let (z, z_source) = match args.get("section_z_mm").and_then(Value::as_f64) {
                Some(z) if z.is_finite() => (z, "argument"),
                Some(_) => {
                    return Ok(tool_unsupported(
                        name,
                        "section_z_mm must be a finite number",
                        "pass section_z_mm within the solid's Z range",
                    ))
                }
                None => ((solid.bbox_min[2] + solid.bbox_max[2]) * 0.5, "solid_bbox_midpoint"),
            };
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
                        "solid": solid.name,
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
        "aether_audit_geometry_health" => {
            let issues = GeometryHealthAuditor::audit_timeline(&state.snapshots);
            let audited = state.snapshots.len();
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "issues": issues,
                    "issue_count": issues.len(),
                    "snapshots_audited": audited,
                }),
                Some(format!("Audited {} snapshot(s): {} issue(s).", audited, issues.len())),
            ))
        }
        "aether_evaluate_surface_continuity" => {
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available to evaluate",
                    "call aether_apply_code_patch first",
                ));
            };
            let solid = &st.solid;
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
                    "solid": solid.name,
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
        "aether_render_zebra_and_curvature" => {
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available for curvature analysis",
                    "call aether_apply_code_patch first",
                ));
            };
            let solid = &st.solid;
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
                    "solid": solid.name,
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
            let violations = DfmAuditor::audit_snapshot(&snap, process);
            let process_name = match process {
                ManufacturingProcess::Cnc3Axis => "Cnc3Axis",
                ManufacturingProcess::InjectionMolding { .. } => "InjectionMolding",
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
                }),
                Some(format!(
                    "DFM ({}) on step {}: {} violation(s).",
                    process_name,
                    snap.step_index,
                    violations.len()
                )),
            ))
        }
        "aether_run_fast_fea_static" => {
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available to idealise for FEA",
                    "call aether_apply_code_patch first",
                ));
            };
            let solid = &st.solid;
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
                solid.bbox_max[0] - solid.bbox_min[0],
                solid.bbox_max[1] - solid.bbox_min[1],
                solid.bbox_max[2] - solid.bbox_min[2],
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
                    "solid": solid.name,
                    "bbox_min_mm": solid.bbox_min,
                    "bbox_max_mm": solid.bbox_max,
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
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available to fill with a lattice",
                    "call aether_apply_code_patch first",
                ));
            };
            let cell = args["cell_size_mm"].as_f64().unwrap_or(12.0);
            if !cell.is_finite() || cell <= 0.0 {
                return Ok(tool_unsupported(
                    name,
                    "cell_size_mm must be a positive finite number",
                    "pass e.g. cell_size_mm = 12.0",
                ));
            }
            let solid = &st.solid;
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
                    "envelope_bbox_min_mm": solid.bbox_min,
                    "envelope_bbox_max_mm": solid.bbox_max,
                    "solid": solid.name,
                }),
                Some(format!(
                    "Generated a Gyroid TPMS lattice inside the part bounding box ({} triangles, cell {:.1} mm).",
                    triangles, cell
                )),
            ))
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
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available to derive the rigid-body bounding box",
                    "call aether_apply_code_patch first",
                ));
            };
            let solid = &st.solid;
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
                    bbox_local_min: solid.bbox_min,
                    bbox_local_max: solid.bbox_max,
                    world_origin: [0.0; 3],
                }),
            };
            let body_id = state.mechanism.add_body(RigidBodyPart {
                id: 0,
                name: body_name.to_string(),
                is_ground: false,
                bbox_local_min: solid.bbox_min,
                bbox_local_max: solid.bbox_max,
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
                    "body_bbox_min_mm": solid.bbox_min,
                    "body_bbox_max_mm": solid.bbox_max,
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
            let mut aag = AttributedAdjacencyGraph::from_contracts(&snap.faces, &snap.edges);
            let features = FeatureRecognizer::recognize_features(&mut aag);
            let dsl = generate_aether_dsl(part_name, &features);
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                json!({
                    "dsl": dsl,
                    "recognized_feature_count": features.len(),
                    "source_step_index": snap.step_index,
                    "source_face_count": snap.faces.len(),
                    "source_edge_count": snap.edges.len(),
                    "part_name": part_name,
                }),
                Some(format!(
                    "Recognised {} feature(s) from the active B-Rep snapshot and emitted .aether DSL.",
                    features.len()
                )),
            ))
        }
        "aether_export_manufacturing_bundle" => {
            let Some(st) = active_solid(state) else {
                return Ok(tool_unsupported(
                    name,
                    "no evaluated solid is available to export",
                    "call aether_apply_code_patch first; exporting a placeholder part is not supported",
                ));
            };
            let solid = &st.solid;
            let part_name = args["part_name"].as_str().unwrap_or("AetherPart");
            let use_ap242 = args["use_ap242"].as_bool().unwrap_or(true);

            let mut step_writer = StepPart21Writer::new(use_ap242);
            let stp_content = step_writer.compile_brep_solid_to_stp_string(solid);

            // IGES: only exact NURBS faces are representable by the kernel's type-128 writer.
            let nurbs_patches = solid.exact_brep.as_ref().map(exact_nurbs_patches).unwrap_or_default();
            let (igs_content, igs_surface_count, igs_rational_count, igs_unavailable) = if nurbs_patches.is_empty() {
                (
                        Value::Null,
                        0usize,
                        0usize,
                        Some("the kernel's IGES writer supports only NURBS surface entities (type 128); the active solid has no exact NURBS faces".to_string()),
                    )
            } else {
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
                (json!(iges.finish()), nurbs_patches.len(), rational, None)
            };

            let hlr_svg = AnalyticalHlrEngine::export_three_view_svg(solid);
            let hlr_dxf = AnalyticalHlrEngine::export_three_view_dxf(solid);
            let top_view = AnalyticalHlrEngine::project_view(solid, OrthoProjectionView::Top);
            let top_view_dxf = hlr_projection_to_dxf(&top_view, "TOP_VIEW");

            let mesh = tessellate_brep_solid(solid);
            let stl_str = export_ascii_stl(part_name, &mesh);
            let three_mf = base64::engine::general_purpose::STANDARD.encode(export_3mf_bytes(part_name, &mesh));

            let mut unavailable = Map::new();
            if let Some(reason) = igs_unavailable {
                unavailable.insert("igs".to_string(), json!(reason));
            }
            unavailable.insert(
                "sheetmetal_dxf".to_string(),
                json!("the active solid carries no sheet-metal thickness / bend attributes, so a true flat pattern cannot be derived"),
            );

            let stp_bytes = stp_content.len();
            let igs_bytes = igs_content.as_str().map(str::len).unwrap_or(0);
            let payload = json!({
                "part_name": part_name,
                "ap242": use_ap242,
                "solid": solid.name,
                "bundle": {
                    "stp": stp_content,
                    "igs": igs_content,
                    "hlr_svg": hlr_svg,
                    "hlr_dxf": hlr_dxf,
                    "top_view_dxf": top_view_dxf,
                    "sheetmetal_dxf": Value::Null,
                    "stl": stl_str,
                    "three_mf_base64": three_mf,
                },
                "bundle_info": {
                    "stp_bytes": stp_bytes,
                    "igs_bytes": igs_bytes,
                    "igs_nurbs_surfaces": igs_surface_count,
                    "igs_rational_patches": igs_rational_count,
                    "hlr_segments": top_view.segments.len(),
                    "stl_triangles": mesh.indices.len() / 3,
                },
                "unavailable": unavailable,
            });
            Ok(tool_ok(
                name,
                SOURCE_KERNEL,
                payload,
                Some(format!(
                    "Exported manufacturing bundle for {} (.stp {} bytes, .igs {} bytes, {} IGES surface(s), {} STL triangle(s)).",
                    part_name, stp_bytes, igs_bytes, igs_surface_count, mesh.indices.len() / 3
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
            let (patched, count) =
                SelfHealingOrchestrator::apply_healing_patches(&state.source_code, &state.snapshots)?;
            if count > 0 && !patched.is_empty() {
                state.source_code = patched.clone();
                let ast = parse_aether_module(&patched).map_err(|d| d.to_string())?;
                let report = state
                    .evaluator
                    .lock()
                    .map_err(|_| "evaluator lock poisoned".to_string())?
                    .evaluate(&ast, &state.kernel)?;
                state.snapshots = report.snapshots;
                state.last_final_handle = report.final_handle;
                state.active_step_index = state.snapshots.len().saturating_sub(1);
            }
            Ok(tool_ok(
                name,
                SOURCE_WORKSPACE,
                json!({
                    "patches_applied": count,
                    "patched_source": state.source_code,
                    "snapshot_count": state.snapshots.len(),
                }),
                Some(format!("Applied {} self-healing patch(es).", count)),
            ))
        }
        _ => Err(format!("Unknown MCP tool '{}'", name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let tools = list_24_mcp_tools();
        assert_eq!(tools.len(), 24);
        let names: Vec<&str> = tools.iter().map(|t| t.name).collect();
        assert!(names.contains(&"aether_render_section_cut"));
        assert!(names.contains(&"aether_search_standard_parts"));
        assert_eq!(
            names.iter().collect::<std::collections::HashSet<_>>().len(),
            24,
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
}
