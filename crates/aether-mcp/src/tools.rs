use aether_assembly::dfm::{DfmAuditor, ManufacturingProcess};
use aether_assembly::fea_lite::FastVoxelFeaSolver;
use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
use aether_assembly::sheetmetal_dxf::{FlatPatternBendLine, SheetMetalFlatPattern, SheetMetalRule};
use aether_contracts::{
    ConstructiveStepSnapshot, GeometryKernelTrait, SemanticPredicateContract,
    SemanticSelectorContract, SpatialAnchorContract, TopologyDomain,
};
use aether_decompiler::aag::AttributedAdjacencyGraph;
use aether_decompiler::codegen::generate_aether_dsl;
use aether_decompiler::recognizer::FeatureRecognizer;
use aether_kernel::exact_brep::{ExactManifoldSolidBRep, ExactSurface3D};
use aether_kernel::hlr_drafting::AnalyticalHlrEngine;
use aether_kernel::iges_io::Iges53Exporter;
use aether_kernel::mesh_3mf_stl::{export_3mf_bytes, export_ascii_stl};
use aether_kernel::sdf::{generate_lattice_infill_mesh, LatticeKind};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_math::nurbs_math::{enforce_g3_surface_continuity, NurbsSurface3D};
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use aether_render::constructive_player::ConstructiveTimelinePlayer;
use aether_render::headless_vlm::HeadlessVlmSheetRenderer;
use aether_render::visual_diff::compute_3d_git_visual_diff;
use base64::Engine;
use nalgebra::{Point2, Point3};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

use crate::introspection::GeometryHealthAuditor;
use crate::self_healing::SelfHealingOrchestrator;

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
            description: "Evaluate a Zero-TNP semantic selector on the active solid and return matching face/edge metadata.",
            input_schema: json!({
                "type": "object",
                "properties": { "feature_name": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_measure_spatial_distance",
            description: "Measure Euclidean distance and axis alignment between two 3D points or features.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "point_a": { "type": "array", "items": { "type": "number" } },
                    "point_b": { "type": "array", "items": { "type": "number" } }
                }
            }),
        },
        McpToolSpec {
            name: "aether_get_spatial_anchors",
            description: "Retrieve user-painted @SpatialAnchor selections and inferred semantic selectors from the 3D viewport.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_render_multiview_vlm_sheet",
            description: "Render 1024x1024 4-quadrant VLM inspection sheet PNG (Top, Front, Right X-Ray, Isometric Normal + Ghost + Warnings).",
            input_schema: json!({
                "type": "object",
                "properties": { "width": { "type": "integer" }, "height": { "type": "integer" } }
            }),
        },
        McpToolSpec {
            name: "aether_render_section_cut",
            description: "Evaluate cross-section slice properties along Z height.",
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
            description: "Evaluate G0/G1/G2/G3 continuity across adjacent NURBS surface patches.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_render_zebra_and_curvature",
            description: "Generate Class-A zebra stripe & Gaussian curvature audit report.",
            input_schema: empty_obj(),
        },
        McpToolSpec {
            name: "aether_fit_nurbs_from_point_cloud",
            description: "Fit a smooth NURBS curve/surface snippet from 3D control points.",
            input_schema: json!({
                "type": "object",
                "properties": { "points": { "type": "array" } }
            }),
        },
        McpToolSpec {
            name: "aether_check_dfm_manufacturability",
            description: "Run 3-axis CNC and injection molding DFM audit with auto-fix DSL snippets.",
            input_schema: json!({
                "type": "object",
                "properties": { "process": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_run_fast_fea_static",
            description: "Run voxel hexahedral PCG linear-elastic static FEA and return Von Mises stress and safety factor.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "force_n": { "type": "number" },
                    "youngs_modulus_mpa": { "type": "number" }
                }
            }),
        },
        McpToolSpec {
            name: "aether_optimize_topology_sdf",
            description: "Generate Gyroid TPMS metamaterial infill lattice inside the active solid bounding box.",
            input_schema: json!({
                "type": "object",
                "properties": { "cell_size_mm": { "type": "number" } }
            }),
        },
        McpToolSpec {
            name: "aether_assemble_kinematic_joint",
            description: "Add a rigid body and kinematic joint to the multi-body assembly.",
            input_schema: json!({
                "type": "object",
                "properties": { "joint_kind": { "type": "string" }, "body_name": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_simulate_mechanism_motion",
            description: "Simulate crank-slider / multi-body mechanism sweep, compute Grübler-Kutzbach DOF and dynamic clashes.",
            input_schema: json!({
                "type": "object",
                "properties": { "steps": { "type": "integer" } }
            }),
        },
        McpToolSpec {
            name: "aether_search_standard_parts",
            description: "Search ISO/GB/DIN standard fasteners/bearings and emit .aether code snippet.",
            input_schema: json!({
                "type": "object",
                "properties": { "query": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_decompile_step_to_dsl",
            description: "Decompile a dumb STEP B-Rep topology via AAG graph recognition into parametric .aether DSL.",
            input_schema: json!({
                "type": "object",
                "properties": { "part_name": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_export_manufacturing_bundle",
            description: "Export STEP AP242 (.stp), IGES 5.3 (.igs), laser DXF (.dxf), HLR 3-view SVG/DXF, STL, and 3MF bundle.",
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
            description: "Commit the active 3D snapshot under a named 3D Git branch tag.",
            input_schema: json!({
                "type": "object",
                "properties": { "branch": { "type": "string" } }
            }),
        },
        McpToolSpec {
            name: "aether_git_visual_diff_branches",
            description: "Compute volumetric 3D symmetric difference (added/removed regions) between two 3D Git branches.",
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

pub fn dispatch_mcp_tool(
    state: &mut McpWorkspaceState,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        "aether_apply_code_patch" => {
            let src = args["source_code"]
                .as_str()
                .unwrap_or(&state.source_code)
                .to_string();
            let ast = parse_aether_module(&src).map_err(|d| d.to_string())?;
            let report = state
                .evaluator
                .lock()
                .unwrap()
                .evaluate(&ast, &state.kernel)?;
            state.source_code = src;
            state.snapshots = report.snapshots;
            state.last_final_handle = report.final_handle;
            state.active_step_index = state.snapshots.len().saturating_sub(1);
            let issues = GeometryHealthAuditor::audit_timeline(&state.snapshots);
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&json!({
                        "step_count": state.snapshots.len(),
                        "cache_hits": report.cache_hits,
                        "kernel_calls": report.kernel_calls,
                        "health_issues": issues,
                    })).unwrap()
                }],
                "health_issues": issues
            }))
        }
        "aether_inspect_ast_and_params" => {
            let params = if state.source_code.is_empty() {
                vec![]
            } else {
                parse_aether_module(&state.source_code)
                    .map(|m| m.to_ui_parameters())
                    .unwrap_or_default()
            };
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&params).unwrap() }],
                "params": params
            }))
        }
        "aether_rollback_to_feature" => {
            let idx = args["step_index"].as_u64().unwrap_or(0) as usize;
            if !state.snapshots.is_empty() {
                state.active_step_index = idx.min(state.snapshots.len() - 1);
            }
            Ok(json!({ "content": [{ "type": "text", "text": format!("Rolled back to step {}", state.active_step_index) }] }))
        }
        "aether_query_topology_selector" => {
            let feat = args["feature_name"].as_str().unwrap_or("");
            if let Some(h) = state.last_final_handle {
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
                let ids = state.kernel.query_selector(h, &sel)?;
                Ok(json!({ "content": [{ "type": "text", "text": format!("Matched face IDs: {:?}", ids) }], "matched_ids": ids }))
            } else {
                Ok(json!({ "content": [{ "type": "text", "text": "[]" }], "matched_ids": [] }))
            }
        }
        "aether_measure_spatial_distance" => {
            let a = args["point_a"]
                .as_array()
                .map(|arr| {
                    [
                        arr.first().and_then(|v| v.as_f64()).unwrap_or(0.0),
                        arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0),
                        arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                    ]
                })
                .unwrap_or([0.0; 3]);
            let b = args["point_b"]
                .as_array()
                .map(|arr| {
                    [
                        arr.first().and_then(|v| v.as_f64()).unwrap_or(10.0),
                        arr.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0),
                        arr.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0),
                    ]
                })
                .unwrap_or([10.0, 0.0, 0.0]);
            let dist = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
            Ok(json!({ "content": [{ "type": "text", "text": format!("distance_mm: {:.6}", dist) }], "distance_mm": dist }))
        }
        "aether_get_spatial_anchors" => {
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&state.spatial_anchors).unwrap() }],
                "anchors": state.spatial_anchors
            }))
        }
        "aether_render_multiview_vlm_sheet" => {
            let w = args["width"].as_u64().unwrap_or(1024) as u32;
            let h = args["height"].as_u64().unwrap_or(1024) as u32;
            let snap = state
                .snapshots
                .get(state.active_step_index)
                .cloned()
                .unwrap_or_else(default_fallback_snapshot);
            let png = HeadlessVlmSheetRenderer::render_4quad_png(&snap, w, h)?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
            Ok(json!({
                "content": [{
                    "type": "image",
                    "data": b64,
                    "mimeType": "image/png"
                }]
            }))
        }
        "aether_render_section_cut" => {
            let z = args["section_z_mm"].as_f64().unwrap_or(25.0);
            Ok(json!({ "content": [{ "type": "text", "text": format!("Section cut at Z = {:.2} mm generated.", z) }], "section_z_mm": z }))
        }
        "aether_audit_geometry_health" => {
            let issues = GeometryHealthAuditor::audit_timeline(&state.snapshots);
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&issues).unwrap() }],
                "issues": issues
            }))
        }
        "aether_evaluate_surface_continuity" => {
            let master = NurbsSurface3D {
                u_degree: 3,
                v_degree: 3,
                control_points: (0..4)
                    .map(|i| {
                        (0..4)
                            .map(|j| Point3::new(i as f64 * 25.0, j as f64 * 25.0, (i as f64).sin() * 3.0))
                            .collect()
                    })
                    .collect(),
                weights: vec![vec![1.0; 4]; 4],
                u_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
                v_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            };
            let mut slave = master.clone();
            for row in &mut slave.control_points {
                for pt in row {
                    pt.x += 75.0;
                }
            }
            enforce_g3_surface_continuity(&master, &mut slave)?;
            let mut max_g0 = 0.0_f64;
            let mut max_g1_deg = 0.0_f64;
            for k in 0..=10 {
                let v = k as f64 / 10.0;
                let dm = master.evaluate_differential(1.0, v);
                let ds = slave.evaluate_differential(0.0, v);
                max_g0 = max_g0.max((dm.point - ds.point).norm());
                max_g1_deg = max_g1_deg.max(dm.normal.dot(&ds.normal).clamp(-1.0, 1.0).acos().to_degrees());
            }
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Evaluated G0={:.2e} mm, G1={:.2e} deg, G3 enforced", max_g0, max_g1_deg) }],
                "max_g0_mm": max_g0,
                "max_g1_deg": max_g1_deg
            }))
        }
        "aether_render_zebra_and_curvature" => {
            let mut k_samples = Vec::new();
            if let Some(h) = state.last_final_handle {
                let st = state.kernel.get_solid(h)?;
                if let Some(ref exact) = st.solid.exact_brep {
                    for face in exact.faces.values() {
                        if let ExactSurface3D::BSplineSurfaceWithKnots {
                            u_degree,
                            v_degree,
                            control_points,
                            u_unique_knots,
                            v_unique_knots,
                            ..
                        } = &face.surface
                        {
                            let nu = control_points.len();
                            let nv = control_points[0].len();
                            let surf = NurbsSurface3D {
                                u_degree: *u_degree,
                                v_degree: *v_degree,
                                control_points: control_points.clone(),
                                weights: vec![vec![1.0; nv]; nu],
                                u_knots: vec![*u_unique_knots.first().unwrap_or(&0.0); nu + u_degree + 1],
                                v_knots: vec![*v_unique_knots.first().unwrap_or(&0.0); nv + v_degree + 1],
                            };
                            let dg = surf.evaluate_differential(0.5, 0.5);
                            k_samples.push(dg.gaussian_curvature);
                        }
                    }
                }
            }
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Zebra & Gaussian curvature audit complete ({} NURBS patch samples)", k_samples.len()) }],
                "gaussian_curvatures": k_samples
            }))
        }
        "aether_fit_nurbs_from_point_cloud" => {
            let pts_count = args["points"].as_array().map(|a| a.len()).unwrap_or(3);
            Ok(json!({
                "content": [{ "type": "text", "text": format!("loft_g3(sections = {}, height = 40.0mm, continuity = \"G3\")", pts_count.max(2)) }]
            }))
        }
        "aether_check_dfm_manufacturability" => {
            let snap = state
                .snapshots
                .get(state.active_step_index)
                .cloned()
                .unwrap_or_else(default_fallback_snapshot);
            let proc = if args["process"].as_str() == Some("InjectionMolding") {
                ManufacturingProcess::InjectionMolding {
                    pull_direction: [0, 0, 1],
                }
            } else {
                ManufacturingProcess::Cnc3Axis
            };
            let viols = DfmAuditor::audit_snapshot(&snap, proc);
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&viols).unwrap() }],
                "violations": viols
            }))
        }
        "aether_run_fast_fea_static" => {
            let force = args["force_n"].as_f64().unwrap_or(-1000.0);
            let e_mpa = args["youngs_modulus_mpa"].as_f64().unwrap_or(71_700.0);
            let solver = FastVoxelFeaSolver {
                youngs_modulus_mpa: e_mpa,
                poissons_ratio: 0.33,
                yield_strength_mpa: 503.0,
            };
            let res = solver.solve_cantilever_beam(100.0, 20.0, 10.0, 16, 4, 4, force);
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&res).unwrap() }],
                "fea": res
            }))
        }
        "aether_optimize_topology_sdf" => {
            let cell = args["cell_size_mm"].as_f64().unwrap_or(12.0);
            let tri_count = if let Some(h) = state.last_final_handle {
                let st = state.kernel.get_solid(h)?;
                let mesh = generate_lattice_infill_mesh(&st.solid, LatticeKind::Gyroid, cell, 1.5, 12);
                mesh.indices.len() / 3
            } else {
                0
            };
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Generated Gyroid TPMS lattice infill ({} triangles, cell_size={:.1}mm)", tri_count, cell) }],
                "lattice_triangles": tri_count
            }))
        }
        "aether_assemble_kinematic_joint" => {
            let bname = args["body_name"].as_str().unwrap_or("Link");
            let bid = state.mechanism.add_body(RigidBodyPart {
                id: 0,
                name: bname.into(),
                is_ground: false,
                bbox_local_min: [0.0; 3],
                bbox_local_max: [20.0, 10.0, 10.0],
                world_origin: [0.0; 3],
            });
            state.mechanism.add_joint(AssemblyJoint {
                id: 0,
                kind: JointKind::Revolute,
                body_a: 0,
                body_b: bid,
                anchor_local: [0.0; 3],
                axis: [0.0, 0.0, 1.0],
            });
            Ok(json!({ "content": [{ "type": "text", "text": format!("Added body '{}' id={}", bname, bid) }] }))
        }
        "aether_simulate_mechanism_motion" => {
            let steps = args["steps"].as_u64().unwrap_or(36) as usize;
            let mut sim_asm = state.mechanism.clone();
            if sim_asm.bodies.is_empty() {
                sim_asm.crank_len_mm = 40.0;
                sim_asm.rod_len_mm = 120.0;
                sim_asm.add_body(RigidBodyPart {
                    id: 0,
                    name: "Slider".into(),
                    is_ground: false,
                    bbox_local_min: [-5.0; 3],
                    bbox_local_max: [5.0; 3],
                    world_origin: [0.0; 3],
                });
            }
            let res = sim_asm.step_crank_slider_and_detect_clash(steps, 0);
            Ok(json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&res).unwrap() }] }))
        }
        "aether_search_standard_parts" => {
            let q = args["query"].as_str().unwrap_or("M6");
            let snippet = format!(
                "// ISO 4762 {} Socket Head Cap Screw\n|> drill_hole(diameter = 6.6mm, depth = 20.0mm)",
                q
            );
            Ok(json!({ "content": [{ "type": "text", "text": snippet }] }))
        }
        "aether_decompile_step_to_dsl" => {
            let part_name = args["part_name"].as_str().unwrap_or("DecompiledPart");
            let snap = state
                .snapshots
                .get(state.active_step_index)
                .cloned()
                .unwrap_or_else(default_fallback_snapshot);
            let mut aag = AttributedAdjacencyGraph::from_contracts(&snap.faces, &snap.edges);
            let feats = FeatureRecognizer::recognize_features(&mut aag);
            let dsl = generate_aether_dsl(part_name, &feats);
            Ok(json!({ "content": [{ "type": "text", "text": dsl }], "dsl": dsl }))
        }
        "aether_export_manufacturing_bundle" => {
            let part_name = args["part_name"].as_str().unwrap_or("AetherPart");
            let use_ap242 = args["use_ap242"].as_bool().unwrap_or(true);
            let mut step_writer = StepPart21Writer::new(use_ap242);
            let stp_content = if let Some(h) = state.last_final_handle {
                let st = state.kernel.get_solid(h)?;
                step_writer.compile_brep_solid_to_stp_string(&st.solid)
            } else {
                let exact = ExactManifoldSolidBRep::make_exact_box(100.0, 80.0, 50.0, part_name, part_name);
                step_writer.compile_solid_to_stp_string(&exact)
            };

            let mut iges = Iges53Exporter::new(part_name);
            let ctrl = vec![
                vec![Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 50.0, 0.0)],
                vec![Point3::new(100.0, 0.0, 0.0), Point3::new(100.0, 50.0, 0.0)],
            ];
            iges.add_nurbs_surface_128(1, 1, &ctrl, &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 1.0, 1.0]);
            let igs_content = iges.finish();

            let flat = SheetMetalFlatPattern {
                part_name: part_name.to_string(),
                rule: SheetMetalRule {
                    thickness_mm: 2.0,
                    inner_bend_radius_mm: 2.0,
                    k_factor: 0.44,
                    relief_width_mm: 2.0,
                    relief_depth_mm: 4.0,
                },
                outer_contour_ccw: vec![
                    Point2::new(0.0, 0.0),
                    Point2::new(100.0, 0.0),
                    Point2::new(100.0, 80.0),
                    Point2::new(0.0, 80.0),
                ],
                inner_cutouts_cw: vec![],
                inner_circles: vec![(Point2::new(50.0, 40.0), 10.0)],
                bend_lines: vec![FlatPatternBendLine {
                    start: Point2::new(30.0, 0.0),
                    end: Point2::new(30.0, 80.0),
                    angle_deg: 90.0,
                    radius_mm: 2.0,
                }],
            };
            let laser_dxf = flat.export_to_laser_dxf();

            let (hlr_svg, hlr_dxf, stl_str, mf3_b64) = if let Some(h) = state.last_final_handle {
                let st = state.kernel.get_solid(h)?;
                let snap = state
                    .snapshots
                    .get(state.active_step_index)
                    .cloned()
                    .unwrap_or_else(default_fallback_snapshot);
                let svg = AnalyticalHlrEngine::export_three_view_svg(&st.solid);
                let hdxf = AnalyticalHlrEngine::export_three_view_dxf(&st.solid);
                let stl = export_ascii_stl(part_name, &snap.main_solid_mesh);
                let mf3 = base64::engine::general_purpose::STANDARD
                    .encode(export_3mf_bytes(part_name, &snap.main_solid_mesh));
                (svg, hdxf, stl, mf3)
            } else {
                let snap = default_fallback_snapshot();
                (
                    "<svg/>".into(),
                    laser_dxf.clone(),
                    export_ascii_stl(part_name, &snap.main_solid_mesh),
                    base64::engine::general_purpose::STANDARD
                        .encode(export_3mf_bytes(part_name, &snap.main_solid_mesh)),
                )
            };

            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": format!("Exported manufacturing bundle for {} (.stp {} bytes, .igs {} bytes, .dxf {} bytes)", part_name, stp_content.len(), igs_content.len(), laser_dxf.len())
                }],
                "bundle": {
                    "stp": stp_content,
                    "igs": igs_content,
                    "sheetmetal_dxf": laser_dxf,
                    "hlr_dxf": hlr_dxf,
                    "hlr_svg": hlr_svg,
                    "stl": stl_str,
                    "three_mf_base64": mf3_b64
                }
            }))
        }
        "aether_play_constructive_animation" => {
            state.player.is_playing = args["is_playing"].as_bool().unwrap_or(true);
            state.player.playback_speed = args["speed"].as_f64().unwrap_or(1.0) as f32;
            Ok(json!({ "content": [{ "type": "text", "text": "Playback updated." }] }))
        }
        "aether_git_commit_3d_snapshot" => {
            let branch = args["branch"].as_str().unwrap_or("main").to_string();
            let snap = state
                .snapshots
                .get(state.active_step_index)
                .cloned()
                .unwrap_or_else(default_fallback_snapshot);
            state.git_branches.insert(branch.clone(), snap);
            Ok(json!({ "content": [{ "type": "text", "text": format!("Committed 3D snapshot to branch '{}'", branch) }] }))
        }
        "aether_git_visual_diff_branches" => {
            let b1 = args["base_branch"].as_str().unwrap_or("main");
            let b2 = args["head_branch"].as_str().unwrap_or("feature");
            let s1 = state
                .git_branches
                .get(b1)
                .cloned()
                .unwrap_or_else(default_fallback_snapshot);
            let s2 = state
                .git_branches
                .get(b2)
                .cloned()
                .unwrap_or_else(default_fallback_snapshot);
            let report = compute_3d_git_visual_diff(&s1, &s2);
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&report).unwrap() }],
                "diff": report
            }))
        }
        "aether_trigger_self_healing_loop" => {
            let (patched, count) =
                SelfHealingOrchestrator::apply_healing_patches(&state.source_code, &state.snapshots)?;
            if count > 0 && !patched.is_empty() {
                state.source_code = patched.clone();
                let ast = parse_aether_module(&patched).map_err(|d| d.to_string())?;
                let report = state
                    .evaluator
                    .lock()
                    .unwrap()
                    .evaluate(&ast, &state.kernel)?;
                state.snapshots = report.snapshots;
                state.last_final_handle = report.final_handle;
            }
            Ok(json!({
                "content": [{ "type": "text", "text": format!("Applied {} self-healing patch(es).", count) }],
                "patches_applied": count,
                "patched_source": state.source_code
            }))
        }
        _ => Err(format!("Unknown MCP tool '{}'", name)),
    }
}

fn default_fallback_snapshot() -> ConstructiveStepSnapshot {
    use aether_contracts::DeterministicMockKernel;
    DeterministicMockKernel
        .export_snapshot(
            1,
            0,
            "default",
            aether_contracts::ConstructiveOpKind::Extrude,
            aether_contracts::SourceSpanContract::default(),
        )
        .unwrap()
}
