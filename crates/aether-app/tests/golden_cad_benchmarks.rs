use aether_app::commands::{pack_snapshot_to_binary_buffer, BinaryMeshPacketHeader};
use aether_assembly::dfm::{DfmAuditor, ManufacturingProcess};
use aether_assembly::kinematics::{AssemblyJoint, JointKind, MechanismAssembly, RigidBodyPart};
use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, GeometryKernelTrait,
    SemanticPredicateContract, SemanticSelectorContract, SourceSpanContract, SurfaceTypeTag, TopologyDomain,
};
use aether_decompiler::aag::AttributedAdjacencyGraph;
use aether_decompiler::codegen::generate_aether_dsl;
use aether_decompiler::recognizer::FeatureRecognizer;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;
use aether_lang::rewriter::BidirectionalAstRewriter;
use aether_math::nurbs_math::{enforce_g3_surface_continuity, NurbsSurface3D};
use aether_math::sketch_solver::{PlanarSketchSolver, SketchConstraint, SketchSolveStatus};
use aether_mcp::server::AetherMcpServer;
use aether_render::headless_vlm::HeadlessVlmSheetRenderer;
use aether_render::visual_diff::compute_3d_git_visual_diff;
use nalgebra::Point3;
use serde_json::json;

#[test]
fn gold_01_aerospace_hydraulic_servo_valve_pipeline() {
    let mut sketch = PlanarSketchSolver::default();
    let p0 = sketch.add_point(0.0, 0.0, true);
    let p1 = sketch.add_point(118.0, 1.0, false);
    let l1 = sketch.add_line(p0, p1);
    sketch.add_constraint(SketchConstraint::Horizontal { line: l1 });
    sketch.add_constraint(SketchConstraint::DistancePointPoint {
        p1: p0,
        p2: p1,
        dist: 120.0,
    });
    let sres = sketch.solve(20, 1e-10);
    assert_eq!(sres.status, SketchSolveStatus::Converged);

    let script = r#"
@param(group = "Body", min = 50mm, max = 250mm)
param len = 120.0mm;
let valve = box(dx = len, dy = 80.0mm, dz = 50.0mm)
    |> drill_hole(center = [60.0mm, 40.0mm, 0.0mm], diameter = 24.0mm, depth = 50.0mm)
    |> pattern_circular(count = 6, pcd = 64.0mm, hole_diam = 6.0mm, center = [60.0mm, 40.0mm, 0.0mm], depth = 50.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 2.0mm);
"#;
    let ast = parse_aether_module(script).unwrap();
    let kernel = HybridGeometryKernel::new();
    let mut eval = IncrementalDagEvaluator::new();
    let rep = eval.evaluate(&ast, &kernel).unwrap();
    assert!(rep.snapshots.iter().all(|s| s.is_watertight));
    assert!(rep.snapshots[1].ghost_tool_mesh.is_some());
}

#[test]
fn gold_02_class_a_gsd_g3_drone_wing_blending() {
    let master = NurbsSurface3D {
        u_degree: 3,
        v_degree: 3,
        control_points: (0..4)
            .map(|i| {
                (0..4)
                    .map(|j| Point3::new(i as f64 * 25.0, j as f64 * 25.0, (i as f64).sin() * 4.0))
                    .collect()
            })
            .collect(),
        weights: vec![vec![1.0; 4]; 4],
        u_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        v_knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
    };
    let mut slave = master.clone();
    for i in 0..4 {
        for j in 0..4 {
            slave.control_points[i][j].x += 75.0;
            slave.control_points[i][j].z = 0.0;
        }
    }
    enforce_g3_surface_continuity(&master, &mut slave).unwrap();
    for k in 0..=20 {
        let v = k as f64 / 20.0;
        let dm = master.evaluate_differential(1.0, v);
        let ds = slave.evaluate_differential(0.0, v);
        assert!((dm.point - ds.point).norm() < 1e-6);
        let ang = dm.normal.dot(&ds.normal).clamp(-1.0, 1.0).acos().to_degrees();
        assert!(ang < 0.005);
    }
}

#[test]
fn gold_03_zero_tnp_extreme_topology_survival() {
    let kernel = HybridGeometryKernel::new();
    let sel = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::AdjacentToFaces(Box::new(SemanticSelectorContract {
                domain: TopologyDomain::Faces,
                predicate: SemanticPredicateContract::FromFeature {
                    feature_name: "target_bore".into(),
                },
            })),
        ]),
    };

    let mut base = kernel.create_box(120.0, 100.0, 40.0, "base").unwrap();
    for k in 0..8 {
        let x0 = 5.0 + (k as f64) * 14.0;
        let slot = kernel
            .extrude_polygon(
                &[[x0, -1.0], [x0 + 6.0, -1.0], [x0 + 6.0, 12.0], [x0, 12.0]],
                [0.0, 0.0, 32.0],
                [0.0, 0.0, 1.0],
                10.0,
                0.0,
                &format!("rib_slot_{}", k),
            )
            .unwrap();
        base = kernel
            .boolean_op(
                base,
                slot,
                ConstructiveOpKind::BooleanSubtract,
                &format!("rib_slot_{}", k),
            )
            .unwrap();
    }
    let bore = kernel
        .create_cylinder(10.0, 40.0, [60.0, 50.0, 0.0], [0.0, 0.0, 1.0], "target_bore")
        .unwrap();
    let final_h = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "target_bore")
        .unwrap();
    let matched = kernel.query_selector(final_h, &sel).unwrap();
    assert!(!matched.is_empty());
}

#[test]
fn gold_04_ai_spatial_mistake_and_self_healing_loop() {
    let mut srv = AetherMcpServer::new();
    let src = r#"
let housing = box(dx = 100.0mm, dy = 80.0mm, dz = 8.0mm)
    |> fillet(target = edges(convex), radius = 20.0mm);
"#;
    // WP-S4: the AI's spatial mistake (R20 on an 8 mm plate) is now refused by the evaluator-level
    // geometric invariant instead of being silently self-healed to ~R7.7 and reported as a
    // "success with a warning". The refusal must be explicit and carry a diagnosable reason.
    let refused = srv
        .handle_jsonrpc_request(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "aether_apply_code_patch", "arguments": { "source_code": src } }
        }))
        .expect("a JSON-RPC answer");
    assert!(
        refused.get("result").is_none(),
        "the impossible fillet must not be reported as a successful patch: {refused}"
    );
    let message = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("fillet")
            && (message.contains("cannot be built")
                || message.contains("newly produced blend radius")
                || message.contains("measured material removal")),
        "the refusal must name the feature and the measured/fit mismatch, got: {message}"
    );

    // No degraded "success" may have reached the workspace audit.
    let audit = srv
        .handle_jsonrpc_request(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "aether_audit_geometry_health", "arguments": {} }
        }))
        .unwrap();
    // The refused patch leaves the workspace empty; S12's audit refuses an empty timeline
    // explicitly instead of reporting it as healthy. Either way no degraded body may be reported.
    let audit_payload = &audit["result"];
    let audit_issues = audit_payload["issues"].as_array().cloned().unwrap_or_default();
    assert!(
        !audit_issues.iter().any(|i| i["code"] == "WARN_FILLET_DEGRADED"),
        "a refused fillet must not leave a degraded body behind: {audit}"
    );

    // The self-healing loop stays callable and (honestly) has nothing to patch on a clean source.
    let clean = srv
        .handle_jsonrpc_request(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "aether_apply_code_patch",
                "arguments": { "source_code": "let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);" }
            }
        }))
        .expect("a JSON-RPC answer");
    assert!(
        clean.get("error").is_none(),
        "the control box must still evaluate: {clean}"
    );
    let heal = srv
        .handle_jsonrpc_request(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "aether_trigger_self_healing_loop", "arguments": {} }
        }))
        .unwrap();
    assert_eq!(
        heal["result"]["patches_applied"],
        json!(0),
        "a clean workspace must need no self-healing patch: {heal}"
    );
}

#[test]
fn gold_05_headless_4view_vlm_sheet() {
    let kernel = HybridGeometryKernel::new();
    let b = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let c = kernel
        .create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "bore")
        .unwrap();
    let h = kernel
        .boolean_op(b, c, ConstructiveOpKind::BooleanSubtract, "bore")
        .unwrap();
    let snap = kernel
        .export_snapshot(
            h,
            1,
            "bore",
            ConstructiveOpKind::BooleanSubtract,
            SourceSpanContract::default(),
        )
        .unwrap();
    let png = HeadlessVlmSheetRenderer::render_4quad_png(&snap, 512, 512).unwrap();
    assert_eq!(&png[0..4], &[0x89, 0x50, 0x4E, 0x47]);
}

#[test]
fn gold_06_bidirectional_ast_and_incremental_dag() {
    let src = "// Preserve comment\n@param(group=\"G\", min=10mm, max=200mm)\nparam h = 50.0mm;\nlet p = box(dx = 100.0mm, dy = 80.0mm, dz = h)\n    |> fillet(target = edges(convex), radius = 2.0mm);";
    let ast = parse_aether_module(src).unwrap();
    let kernel = HybridGeometryKernel::new();
    let mut eval = IncrementalDagEvaluator::new();
    let r1 = eval.evaluate(&ast, &kernel).unwrap();
    assert_eq!(r1.kernel_calls, 2);

    let s2 = BidirectionalAstRewriter::rewrite_step_argument(src, &ast, 1, "radius", 3.0).unwrap();
    assert!(s2.contains("// Preserve comment"));
    let ast2 = parse_aether_module(&s2).unwrap();
    let r2 = eval.evaluate(&ast2, &kernel).unwrap();
    assert_eq!(r2.cache_hits, 1);
    assert_eq!(r2.kernel_calls, 1);
}

#[test]
fn gold_07_spatial_anchor_selector_synthesis() {
    let src = "let housing = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);";
    let ast = parse_aether_module(src).unwrap();
    let updated = BidirectionalAstRewriter::append_feature_pipe(
        src,
        &ast,
        "housing",
        "|> fillet(target = edges(concave && adjacent_to(faces(from_feature(\"main_servo_bore\")))), radius = 2.5mm)",
    )
    .unwrap();
    let reparsed = parse_aether_module(&updated).unwrap();
    assert_eq!(reparsed.features[0].steps.len(), 2);
}

#[test]
fn gold_08_step_dumb_solid_aag_decompile_and_recompile() {
    let faces = vec![
        FaceMetadataContract {
            face_id: 1,
            surface_kind: SurfaceTypeTag::Plane,
            area_mm2: 8000.0,
            centroid_mm: [50.0, 40.0, 50.0],
            normal: [0.0, 0.0, 1.0],
            bbox_min_mm: [0.0, 0.0, 50.0],
            bbox_max_mm: [100.0, 80.0, 50.0],
            provenance_feature: "step".into(),
            is_inner_cavity: false,
            cylinder_radius_mm: None,
        },
        FaceMetadataContract {
            face_id: 2,
            surface_kind: SurfaceTypeTag::Plane,
            area_mm2: 8000.0,
            centroid_mm: [50.0, 40.0, 0.0],
            normal: [0.0, 0.0, -1.0],
            bbox_min_mm: [0.0, 0.0, 0.0],
            bbox_max_mm: [100.0, 80.0, 0.0],
            provenance_feature: "step".into(),
            is_inner_cavity: false,
            cylinder_radius_mm: None,
        },
    ];
    let edges = vec![EdgeMetadataContract {
        edge_id: 1,
        length_mm: 100.0,
        midpoint_mm: [50.0, 0.0, 50.0],
        tangent: [1.0, 0.0, 0.0],
        dihedral_angle_deg: 270.0,
        convexity: EdgeConvexityTag::Convex,
        adjacent_face_ids: vec![1, 2],
    }];
    let mut aag = AttributedAdjacencyGraph::from_contracts(&faces, &edges);
    let feats = FeatureRecognizer::recognize_features(&mut aag);
    let dsl = generate_aether_dsl("bearing_block", &feats);
    let ast = parse_aether_module(&dsl).unwrap();
    let kernel = HybridGeometryKernel::new();
    let mut eval = IncrementalDagEvaluator::new();
    let rep = eval.evaluate(&ast, &kernel).unwrap();
    let rel_err = (rep.snapshots[0].volume_after_mm3 - 400_000.0).abs() / 400_000.0;
    assert!(rel_err < 0.0005);
}

#[test]
fn gold_09_kinematics_clash_and_dfm_audit() {
    let mut asm = MechanismAssembly {
        crank_len_mm: 40.0,
        rod_len_mm: 120.0,
        ..Default::default()
    };
    let g = asm.add_body(RigidBodyPart {
        id: 0,
        name: "Ground".into(),
        is_ground: true,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [0.0; 3],
        world_origin: [0.0; 3],
    });
    let c = asm.add_body(RigidBodyPart {
        id: 0,
        name: "Crank".into(),
        is_ground: false,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [40.0, 4.0, 4.0],
        world_origin: [0.0; 3],
    });
    let r = asm.add_body(RigidBodyPart {
        id: 0,
        name: "Rod".into(),
        is_ground: false,
        bbox_local_min: [0.0; 3],
        bbox_local_max: [120.0, 4.0, 4.0],
        world_origin: [0.0; 3],
    });
    let s = asm.add_body(RigidBodyPart {
        id: 0,
        name: "Slider".into(),
        is_ground: false,
        bbox_local_min: [-5.0, -5.0, -5.0],
        bbox_local_max: [5.0, 5.0, 5.0],
        world_origin: [0.0; 3],
    });
    asm.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: g,
        body_b: c,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
    });
    asm.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: c,
        body_b: r,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
    });
    asm.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Revolute,
        body_a: r,
        body_b: s,
        anchor_local: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
    });
    asm.add_joint(AssemblyJoint {
        id: 0,
        kind: JointKind::Prismatic,
        body_a: g,
        body_b: s,
        anchor_local: [0.0; 3],
        axis: [1.0, 0.0, 0.0],
    });
    let sim = asm.step_crank_slider_and_detect_clash(180, s);
    assert_eq!(sim.dof_planar, 1);

    let kernel = HybridGeometryKernel::new();
    let bh = kernel.create_box(100.0, 80.0, 50.0, "b").unwrap();
    let snap = kernel
        .export_snapshot(bh, 0, "b", ConstructiveOpKind::Extrude, SourceSpanContract::default())
        .unwrap();
    let mold_viols = DfmAuditor::audit_snapshot(
        &snap,
        ManufacturingProcess::InjectionMolding {
            pull_direction: [0, 0, 1],
        },
    );
    assert!(mold_viols.iter().any(|v| v.code == "DFM-MOLD-001"));
}

#[test]
fn gold_10_3d_git_volumetric_diff_and_zero_copy_binary_ipc() {
    let kernel = HybridGeometryKernel::new();
    let b1 = kernel.create_box(100.0, 80.0, 50.0, "main_body").unwrap();
    let s1 = kernel
        .export_snapshot(
            b1,
            0,
            "main",
            ConstructiveOpKind::Extrude,
            SourceSpanContract::default(),
        )
        .unwrap();

    let b2 = kernel.create_box(100.0, 80.0, 50.0, "branch_body").unwrap();
    let hole = kernel
        .create_cylinder(15.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "weight_cut")
        .unwrap();
    let h2 = kernel
        .boolean_op(b2, hole, ConstructiveOpKind::BooleanSubtract, "weight_cut")
        .unwrap();
    let s2 = kernel
        .export_snapshot(
            h2,
            1,
            "weight_cut",
            ConstructiveOpKind::BooleanSubtract,
            SourceSpanContract::default(),
        )
        .unwrap();

    let diff = compute_3d_git_visual_diff(&s1, &s2);
    assert!(diff.removed_volume_mm3 > 0.0);

    let buf = pack_snapshot_to_binary_buffer(&s2);
    assert!(buf.len() >= std::mem::size_of::<BinaryMeshPacketHeader>());
    let hdr: &BinaryMeshPacketHeader = bytemuck::from_bytes(&buf[0..64]);
    assert_eq!(hdr.magic, 0x41455448);
    assert_eq!(hdr.has_ghost_mesh, 1);
}

// This test pins analytic-backend behaviour: it asserts the analytic-only HLR SVG/DXF export
// channels answer 200. Under `--features occt` the product path runs `AutoKernel`, whose handles
// carry no analytic B-Rep, so those two channels deliberately answer an explicit
// `501 + reason` (T5.5 §3 D-E) instead of silently returning an empty 200; that assertion is out
// of scope by design in OCCT mode. The rest of this test (evaluate / binary snapshot / STEP export)
// still passes in OCCT mode and is covered there by `occt_mcp_smoke.rs` and
// `export_roundtrip_gate.rs`. See `docs/evidence/T6.5_assertion_ownership.md` (T6.5).
#[cfg(not(feature = "occt"))]
#[test]
fn gold_11_live_http_ipc_and_exact_step_export() {
    let backend = aether_app::server::LiveAppBackend::new();
    let (st_health, _, body_health) = backend.dispatch_http("GET", "/api/health", b"");
    assert_eq!(st_health, 200);
    assert!(String::from_utf8_lossy(&body_health).contains("AETHER-KERNEL-L6"));

    let req = json!({
        "source_code": r#"
let body = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm)
    |> drill_hole(center = [50.0mm, 40.0mm, 0.0mm], diameter = 24.0mm, depth = 50.0mm);
"#
    });
    let (st_eval, _, body_eval) = backend.dispatch_http("POST", "/api/evaluate", req.to_string().as_bytes());
    assert_eq!(st_eval, 200);
    let eval_json: serde_json::Value = serde_json::from_slice(&body_eval).unwrap();
    assert_eq!(eval_json["snapshots"].as_array().unwrap().len(), 2);

    let (st_bin, _, body_bin) = backend.dispatch_http("GET", "/api/snapshot/1/binary", b"");
    assert_eq!(st_bin, 200);
    assert!(body_bin.len() >= 64);
    let hdr: &BinaryMeshPacketHeader = bytemuck::from_bytes(&body_bin[0..64]);
    assert_eq!(hdr.magic, 0x41455448);
    assert!(hdr.vertex_count > 10);

    let (st_stp, _, body_stp) = backend.dispatch_http("POST", "/api/export/stp", br#"{"part_name":"LiveValve"}"#);
    assert_eq!(st_stp, 200);
    let stp_text = String::from_utf8_lossy(&body_stp);
    assert!(stp_text.contains("CYLINDRICAL_SURFACE"));

    let (st_svg, _, body_svg) = backend.dispatch_http("POST", "/api/export/hlr_svg", b"{}");
    assert_eq!(st_svg, 200);
    assert!(String::from_utf8_lossy(&body_svg).contains("<svg"));

    let (st_dxf, _, body_dxf) = backend.dispatch_http("POST", "/api/export/hlr_dxf", b"{}");
    assert_eq!(st_dxf, 200);
    assert!(String::from_utf8_lossy(&body_dxf).contains("\nCIRCLE\n"));
}
