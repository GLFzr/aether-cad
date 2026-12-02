use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract,
    SourceSpanContract, TopologyDomain,
};
use aether_kernel::exact_brep::{Axis2Placement3D, ExactManifoldSolidBRep, ExactSurface3D};
use aether_kernel::hlr_drafting::{AnalyticalHlrEngine, HlrLineLayer, OrthoProjectionView};
use aether_kernel::ssi_fillet::{RollingBallFilletSolver, SurfaceSurfaceIntersector};
use aether_kernel::tessellator::HybridGeometryKernel;
use nalgebra::{Point3, Vector3, Vector4};

#[test]
fn test_exact_brep_euler_poincare_and_three_curve_consistency() {
    let box_brep = ExactManifoldSolidBRep::make_exact_box(100.0, 80.0, 50.0, "Box100", "base");
    box_brep.validate_euler_poincare(0).unwrap();
    let box_err = box_brep.validate_strict_three_curve_consistency(1e-7).unwrap();
    assert!(box_err <= 1e-7);

    let cyl_brep = ExactManifoldSolidBRep::make_exact_cylinder(
        12.0,
        50.0,
        Axis2Placement3D::new(Point3::new(50.0, 40.0, 0.0), Vector3::z(), Vector3::x()),
        "Cyl12",
        "bore",
    );
    cyl_brep.validate_euler_poincare(0).unwrap();
    let cyl_err = cyl_brep.validate_strict_three_curve_consistency(1e-7).unwrap();
    assert!(cyl_err <= 1e-7);

    // Verify missing pcurve_uv is NEVER silently skipped by validate_three_curve_consistency:
    // displacing a vertex/edge off its surface must be caught even when pcurve_uv is None.
    let mut bad_cyl = cyl_brep.clone();
    for face in bad_cyl.faces.values_mut() {
        for lp in &mut face.bounds {
            for ce in &mut lp.coedges {
                ce.pcurve_uv = None;
            }
        }
    }
    assert!(bad_cyl.validate_three_curve_consistency(1e-7).unwrap() <= 1e-7);
    assert!(bad_cyl.validate_strict_three_curve_consistency(1e-7).is_err());
    if let Some(edge) = bad_cyl.edges.get_mut(&1) {
        edge.curve_3d = aether_kernel::exact_brep::ExactCurve3D::Circle {
            placement: Axis2Placement3D::new(Point3::new(50.0, 40.0, 0.0), Vector3::z(), Vector3::x()),
            radius: 15.0,
        };
    }
    assert!(bad_cyl.validate_three_curve_consistency(1e-5).is_err());
}

#[test]
fn test_orthogonal_and_oblique_cylinder_ssi_4d_saddle_curve() {
    let s1 = ExactSurface3D::Cylindrical {
        placement: Axis2Placement3D::new(Point3::origin(), Vector3::z(), Vector3::x()),
        radius: 20.0,
    };
    let s2 = ExactSurface3D::Cylindrical {
        placement: Axis2Placement3D::new(Point3::new(0.0, -30.0, 0.0), Vector3::y(), Vector3::x()),
        radius: 10.0,
    };

    let ssi = SurfaceSurfaceIntersector {
        tolerance_3d_mm: 1e-7,
        max_newton_iters: 30,
        base_step_mm: 0.8,
    };
    // Seed near x = 10, y = sqrt(20^2 - 10^2) = 17.3205, z = 0
    // On s1 (radius 20 along Z): u = atan2(17.3205, 10) = pi/3, v = 0
    // On s2 (radius 10 along Y, X-ref=+X, Y-ref=+Z): s = 0, t = 30 + 17.3205 = 47.3205
    let seed = Vector4::new(std::f64::consts::FRAC_PI_3, 0.0, 0.0, 47.3205);
    let branch = ssi.trace_branch_from_seed(&s1, &s2, seed, 200).unwrap();
    assert!(branch.points_3d.len() > 20, "traced {} pts", branch.points_3d.len());
    assert!(branch.is_closed_loop, "saddle curve must close");
    assert!(branch.max_chordal_error_mm <= 1e-7);

    // Every traced point must satisfy both x^2 + y^2 = 20^2 and x^2 + z^2 = 10^2
    for pt in &branch.points_3d {
        let r1 = (pt.x * pt.x + pt.y * pt.y).sqrt();
        let r2 = (pt.x * pt.x + pt.z * pt.z).sqrt();
        assert!((r1 - 20.0).abs() < 1e-6, "r1={}", r1);
        assert!((r2 - 10.0).abs() < 1e-6, "r2={}", r2);
    }

    // Also test rolling-ball variable radius fillet
    let p_top = ExactSurface3D::Plane {
        placement: Axis2Placement3D::new(Point3::new(0.0, 0.0, 50.0), Vector3::z(), Vector3::x()),
    };
    let p_front = ExactSurface3D::Plane {
        placement: Axis2Placement3D::new(Point3::new(0.0, 0.0, 0.0), -Vector3::y(), Vector3::x()),
    };
    let edge_pts = vec![
        Point3::new(0.0, 0.0, 50.0),
        Point3::new(33.0, 0.0, 50.0),
        Point3::new(66.0, 0.0, 50.0),
        Point3::new(100.0, 0.0, 50.0),
    ];
    let radii = vec![2.0, 4.0, 6.0, 8.0];
    let fillet =
        RollingBallFilletSolver::solve_variable_radius_fillet(&p_top, &p_front, -1.0, -1.0, &edge_pts, &radii).unwrap();
    assert_eq!(fillet.sections.len(), 4);
    let (pt_mid, _, _, _) = fillet.surface.evaluate_d1(0.5, 0.5);
    assert!(pt_mid.z < 50.0 && pt_mid.y > 0.0);
}

#[test]
fn test_boolean_subtract_and_ghost_volume() {
    let kernel = HybridGeometryKernel::new();
    let box_h = kernel.create_box(100.0, 80.0, 50.0, "base_block").unwrap();
    let cyl_h = kernel
        .create_cylinder(10.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "main_bore")
        .unwrap();
    let sub_h = kernel
        .boolean_op(box_h, cyl_h, ConstructiveOpKind::BooleanSubtract, "main_bore")
        .unwrap();
    let snap = kernel
        .export_snapshot(
            sub_h,
            1,
            "main_bore",
            ConstructiveOpKind::BooleanSubtract,
            SourceSpanContract::default(),
        )
        .unwrap();

    assert!(snap.is_watertight, "subtracted solid must be watertight");
    let expected_cyl_vol = std::f64::consts::PI * 100.0 * 50.0;
    let expected_vol = 400_000.0 - expected_cyl_vol;
    let rel_err = (snap.volume_after_mm3 - expected_vol).abs() / expected_vol;
    assert!(
        rel_err < 0.0015,
        "volume_after={} expected={} rel_err={}",
        snap.volume_after_mm3,
        expected_vol,
        rel_err
    );
    assert!(snap.ghost_tool_mesh.is_some(), "ghost_tool_mesh must be present");
}

#[test]
fn test_zero_tnp_under_topology_mutation() {
    let kernel = HybridGeometryKernel::new();
    let selector = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::AdjacentToFaces(Box::new(SemanticSelectorContract {
                domain: TopologyDomain::Faces,
                predicate: SemanticPredicateContract::FromFeature {
                    feature_name: "main_bore".into(),
                },
            })),
        ]),
    };

    // Case 1: Box (6 faces) + 1 bore (1 face) = 7 faces
    let box1 = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let bore1 = kernel
        .create_cylinder(10.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "main_bore")
        .unwrap();
    let h1 = kernel
        .boolean_op(box1, bore1, ConstructiveOpKind::BooleanSubtract, "main_bore")
        .unwrap();
    let snap1 = kernel
        .export_snapshot(
            h1,
            0,
            "main_bore",
            ConstructiveOpKind::BooleanSubtract,
            SourceSpanContract::default(),
        )
        .unwrap();
    assert_eq!(snap1.faces.len(), 7);
    let edges1 = kernel.query_selector(h1, &selector).unwrap();
    assert!(!edges1.is_empty());

    // Case 2: Mutate base box with 5 edge notches first (face count increases from 7 to 19+)
    let mut base_mut = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
    for (idx, (cx, cy)) in [(10.0, -1.0), (40.0, -1.0), (70.0, -1.0), (15.0, 70.0), (65.0, 70.0)]
        .iter()
        .enumerate()
    {
        let slot = kernel
            .extrude_polygon(
                &[
                    [*cx, *cy],
                    [*cx + 10.0, *cy],
                    [*cx + 10.0, *cy + 11.0],
                    [*cx, *cy + 11.0],
                ],
                [0.0, 0.0, 40.0],
                [0.0, 0.0, 1.0],
                12.0,
                0.0,
                &format!("slot_{}", idx),
            )
            .unwrap();
        base_mut = kernel
            .boolean_op(
                base_mut,
                slot,
                ConstructiveOpKind::BooleanSubtract,
                &format!("slot_{}", idx),
            )
            .unwrap();
    }
    let bore2 = kernel
        .create_cylinder(10.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "main_bore")
        .unwrap();
    let h2 = kernel
        .boolean_op(base_mut, bore2, ConstructiveOpKind::BooleanSubtract, "main_bore")
        .unwrap();
    let snap2 = kernel
        .export_snapshot(
            h2,
            1,
            "main_bore",
            ConstructiveOpKind::BooleanSubtract,
            SourceSpanContract::default(),
        )
        .unwrap();
    assert!(snap2.faces.len() >= 19, "faces={}", snap2.faces.len());
    let edges2 = kernel.query_selector(h2, &selector).unwrap();
    let sum_len = |snap: &aether_contracts::ConstructiveStepSnapshot, ids: &[u32]| -> f64 {
        snap.edges
            .iter()
            .filter(|e| ids.contains(&e.edge_id))
            .map(|e| e.length_mm)
            .sum()
    };
    let len1 = sum_len(&snap1, &edges1);
    let len2 = sum_len(&snap2, &edges2);
    assert!(
        !edges2.is_empty() && (len1 - len2).abs() < 0.1,
        "Zero-TNP must match exact same bore rim perimeter (len1={:.3}, len2={:.3})",
        len1,
        len2
    );
}

#[test]
fn test_fillet_binary_search_self_healing() {
    let kernel = HybridGeometryKernel::new();
    let plate = kernel.create_box(100.0, 80.0, 6.0, "thin_plate").unwrap();
    let sel = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
    };
    let (res_h, warn) = kernel.apply_fillet(plate, &sel, 12.0, "edge_round").unwrap();
    let w = warn.expect("must emit self-healing warning when R=12 > thickness=6");
    assert!(
        w.fallback_value_mm >= 5.7 && w.fallback_value_mm <= 5.95,
        "fallback={}",
        w.fallback_value_mm
    );
    let snap = kernel
        .export_snapshot(
            res_h,
            1,
            "edge_round",
            ConstructiveOpKind::Fillet,
            SourceSpanContract::default(),
        )
        .unwrap();
    assert!(snap.is_watertight);
}

#[test]
fn test_analytical_hlr_projection() {
    let kernel = HybridGeometryKernel::new();
    let box_h = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
    // Blind hole from z=50 down to z=15
    let blind = kernel
        .create_cylinder(12.0, 35.0, [50.0, 40.0, 15.0], [0.0, 0.0, 1.0], "blind_bore")
        .unwrap();
    let part_h = kernel
        .boolean_op(box_h, blind, ConstructiveOpKind::BooleanSubtract, "blind_bore")
        .unwrap();
    let st = kernel.get_solid(part_h).unwrap();

    let front = AnalyticalHlrEngine::project_view(&st.solid, OrthoProjectionView::Front);
    assert!(front.segments.iter().any(|s| s.layer == HlrLineLayer::VisibleOutline));
    assert!(front.segments.iter().any(|s| s.layer == HlrLineLayer::HiddenDashed));
    assert!(front.segments.iter().any(|s| s.layer == HlrLineLayer::CenterAxis));

    let svg = AnalyticalHlrEngine::export_three_view_svg(&st.solid);
    assert!(svg.contains("<svg") && svg.contains("stroke-dasharray"));
    let dxf = AnalyticalHlrEngine::export_three_view_dxf(&st.solid);
    assert!(
        dxf.contains("VISIBLE_OUTLINE")
            && dxf.contains("HIDDEN_DASHED")
            && dxf.contains("CENTER_AXIS")
            && dxf.contains("\nCIRCLE\n")
    );
    let sec_svg = AnalyticalHlrEngine::export_section_cut_svg(&st.solid, 25.0);
    assert!(sec_svg.contains("<svg") && sec_svg.contains("SECTION A-A (Z = 25.00 mm)") && sec_svg.contains("ansi31"));
}

#[test]
fn test_exact_boolean_step_ap242_cylinder_preservation_and_features() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "base_plate").unwrap();
    let cyl = kernel
        .create_cylinder(12.0, 50.0, [50.0, 40.0, 0.0], [0.0, 0.0, 1.0], "center_bore")
        .unwrap();
    let drilled = kernel
        .boolean_op(base, cyl, ConstructiveOpKind::BooleanSubtract, "center_bore")
        .unwrap();

    let drilled_st = kernel.get_solid(drilled).unwrap();
    assert!(drilled_st.solid.is_watertight);
    let exact = drilled_st
        .solid
        .exact_brep
        .as_ref()
        .expect("exact_brep preserved through cylinder boolean");
    exact.validate_euler_poincare(1).unwrap();

    let stp = aether_kernel::step_io::StepPart21Writer::new(true).compile_solid_to_stp_string(exact);
    assert!(stp.contains("CYLINDRICAL_SURFACE"));
    assert!(stp.contains("FACE_BOUND"));

    // True geometric chamfer & shell volume reduction
    let top_edges = SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
            SemanticPredicateContract::AxisExtreme {
                axis: [0.0, 0.0, 1.0],
                top_k: 4,
            },
        ]),
    };
    let cham_h = kernel.apply_chamfer(base, &top_edges, 2.0, "edge_chamfer").unwrap();
    let cham_st = kernel.get_solid(cham_h).unwrap();
    assert!(cham_st.solid.is_watertight);
    assert!(
        cham_st.solid.volume_mm3 < 400_000.0 - 100.0,
        "chamfer must physically remove material: vol={}",
        cham_st.solid.volume_mm3
    );

    let top_face = SemanticSelectorContract {
        domain: TopologyDomain::Faces,
        predicate: SemanticPredicateContract::AxisExtreme {
            axis: [0.0, 0.0, 1.0],
            top_k: 1,
        },
    };
    let shell_h = kernel.apply_shell(base, &top_face, 4.0, "box_shell").unwrap();
    let shell_st = kernel.get_solid(shell_h).unwrap();
    assert!(shell_st.solid.is_watertight);
    assert!(
        shell_st.solid.volume_mm3 < 200_000.0,
        "shell must hollow interior: vol={}",
        shell_st.solid.volume_mm3
    );

    // Revolve, sweep, loft, mirror
    let rev = kernel
        .revolve_profile(
            &[[10.0, 0.0], [20.0, 0.0], [20.0, 30.0], [10.0, 30.0]],
            [0.0; 3],
            [0.0, 0.0, 1.0],
            360.0,
            "bushing",
        )
        .unwrap();
    assert!(kernel.get_solid(rev).unwrap().solid.volume_mm3 > 20_000.0);

    let swp = kernel
        .sweep_profile(
            &[[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]],
            &[[0.0, 0.0, 0.0], [0.0, 0.0, 30.0], [25.0, 0.0, 60.0]],
            "pipe_sweep",
        )
        .unwrap();
    assert!(kernel.get_solid(swp).unwrap().solid.is_watertight);

    let loft = kernel
        .loft_sections(
            &[
                vec![
                    [-10.0, -10.0, 0.0],
                    [10.0, -10.0, 0.0],
                    [10.0, 10.0, 0.0],
                    [-10.0, 10.0, 0.0],
                ],
                vec![
                    [-5.0, -5.0, 25.0],
                    [5.0, -5.0, 25.0],
                    [5.0, 5.0, 25.0],
                    [-5.0, 5.0, 25.0],
                ],
            ],
            "wing_loft",
        )
        .unwrap();
    assert!(kernel.get_solid(loft).unwrap().solid.is_watertight);

    let mir = kernel
        .mirror_solid(base, [100.0, 0.0, 0.0], [1.0, 0.0, 0.0], false, "mirror_box")
        .unwrap();
    assert!(kernel.get_solid(mir).unwrap().solid.bbox_max[0] > 199.0);
}

#[test]
fn test_class_a_surfacing_and_exact_nurbs_step_assembly() {
    use aether_kernel::class_a_surf::{
        blend_surface_fillet_g2, loft_with_guide_curves, split_solid_along_x_shutline, thicken_nurbs_surface_to_solid,
    };
    use aether_kernel::step_io::{StepAssemblyInstance, StepPart21Writer};
    use aether_math::nurbs_math::NurbsSurface3D;

    let make_bicubic_patch = |z0: f64, tilt_y: f64| -> NurbsSurface3D {
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let mut cps = Vec::with_capacity(4);
        let mut wts = Vec::with_capacity(4);
        for i in 0..4 {
            let mut row = Vec::with_capacity(4);
            let mut wrow = Vec::with_capacity(4);
            let x = i as f64 * 40.0;
            for j in 0..4 {
                let y = -30.0 + j as f64 * 20.0;
                let z = z0 + 6.0 * (1.0 - (y / 35.0).powi(2)) + tilt_y * (y / 30.0);
                row.push(Point3::new(x, y, z));
                wrow.push(1.0);
            }
            cps.push(row);
            wts.push(wrow);
        }
        NurbsSurface3D {
            u_degree: 3,
            v_degree: 3,
            control_points: cps,
            weights: wts,
            u_knots: knots.clone(),
            v_knots: knots,
        }
    };

    let master = make_bicubic_patch(100.0, 0.0);
    let slave = make_bicubic_patch(92.0, 12.0);
    let blended = blend_surface_fillet_g2(&master, &slave, 20.0).unwrap();
    assert_eq!(blended.control_points.len(), 4);

    let thick = thicken_nurbs_surface_to_solid(&master, 3.0, 8, 8, "class_a_skin").unwrap();
    assert!(thick.is_watertight, "thickened NURBS surface must be watertight");
    assert!(thick.volume_mm3 > 10_000.0);

    let sections = vec![
        vec![
            [0.0, -20.0, 0.0],
            [0.0, 20.0, 0.0],
            [0.0, 18.0, 30.0],
            [0.0, -18.0, 30.0],
        ],
        vec![
            [60.0, -25.0, 2.0],
            [60.0, 25.0, 2.0],
            [60.0, 22.0, 38.0],
            [60.0, -22.0, 38.0],
        ],
        vec![
            [120.0, -22.0, 4.0],
            [120.0, 22.0, 4.0],
            [120.0, 19.0, 34.0],
            [120.0, -19.0, 34.0],
        ],
    ];
    let guide_rails = vec![vec![[0.0, 0.0, 30.0], [60.0, 0.0, 44.0], [120.0, 0.0, 34.0]]];
    let guided = loft_with_guide_curves(&sections, &guide_rails, "guided_body").unwrap();
    assert!(guided.is_watertight);
    assert!(guided.volume_mm3 > 50_000.0);

    let split = split_solid_along_x_shutline(&guided, 60.0, 2.5, "front_fender", "door_shell").unwrap();
    assert!(split.negative_side.is_watertight);
    assert!(split.positive_side.is_watertight);
    assert!(split.negative_side.bbox_max[0] <= 59.0);
    assert!(split.positive_side.bbox_min[0] >= 61.0);

    // Exact analytical B-Rep revolve & smooth NURBS B-Rep loft via kernel + colored AP242 assembly STEP
    let kernel = HybridGeometryKernel::new();
    let rev_h = kernel
        .revolve_profile(
            &[[200.0, 0.0], [320.0, 0.0], [315.0, 120.0], [200.0, 120.0]],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            360.0,
            "tire_revolve",
        )
        .unwrap();
    let tire_solid = kernel.get_solid(rev_h).unwrap().solid.clone();
    tire_solid
        .exact_brep
        .as_ref()
        .expect("revolve must attach exact analytical B-Rep")
        .validate_euler_poincare(1)
        .unwrap();

    let loft_h = kernel.loft_sections(&sections, "hood_exact").unwrap();
    let hood_solid = kernel.get_solid(loft_h).unwrap().solid.clone();
    hood_solid
        .exact_brep
        .as_ref()
        .expect("loft must attach smooth NURBS B-Rep")
        .validate_euler_poincare(0)
        .unwrap();

    let stp_colored =
        StepPart21Writer::new(true).compile_brep_solid_to_stp_string_colored(&hood_solid, Some([0.82, 0.85, 0.89]));
    assert!(stp_colored.contains("B_SPLINE_SURFACE_WITH_KNOTS"));
    assert!(stp_colored.contains("COLOUR_RGB"));
    assert!(stp_colored.contains("STYLED_ITEM"));

    let stp_asm = StepPart21Writer::new(true).compile_assembly_to_stp_string(
        "TestCarAsm",
        &[
            StepAssemblyInstance {
                part_number: "BodyHood",
                instance_name: "BodyHood_1",
                solid: &hood_solid,
                translation_mm: [0.0, 0.0, 0.0],
                rotation_deg: [0.0, 0.0, 0.0],
                rgb: Some([0.82, 0.85, 0.89]),
            },
            StepAssemblyInstance {
                part_number: "WheelFL",
                instance_name: "WheelFL_1",
                solid: &tire_solid,
                translation_mm: [400.0, 700.0, 320.0],
                rotation_deg: [0.0, 0.0, 0.0],
                rgb: Some([0.10, 0.10, 0.11]),
            },
        ],
    );
    assert!(stp_asm.contains("NEXT_ASSEMBLY_USAGE_OCCURRENCE"));
    assert!(stp_asm.contains("ITEM_DEFINED_TRANSFORMATION"));
    assert!(stp_asm.contains("CONICAL_SURFACE"));
    assert!(stp_asm.contains("CYLINDRICAL_SURFACE"));
}

#[test]
fn test_gsd_sheet_wheel_arch_trim_hole_and_exact_thicken_step() {
    use aether_kernel::class_a_surf::{exact_thicken_sheet_to_solid, GsdSurfaceSheet};
    use aether_kernel::step_io::StepPart21Writer;

    // Gordon fender skin sculpted over 4 U-stations and 2 longitudinal guides
    let u_secs = vec![
        vec![[0.0, -900.0, 200.0], [0.0, -840.0, 420.0], [0.0, -760.0, 620.0]],
        vec![[350.0, -920.0, 120.0], [350.0, -860.0, 460.0], [350.0, -770.0, 650.0]],
        vec![[700.0, -925.0, 120.0], [700.0, -865.0, 470.0], [700.0, -775.0, 665.0]],
        vec![
            [1050.0, -910.0, 150.0],
            [1050.0, -850.0, 465.0],
            [1050.0, -765.0, 680.0],
        ],
    ];
    let crown_guide = vec![
        [0.0, -760.0, 620.0],
        [350.0, -770.0, 665.0],
        [700.0, -775.0, 680.0],
        [1050.0, -765.0, 680.0],
    ];
    let fender_sheet = GsdSurfaceSheet::from_gordon_network("FenderSkin", &u_secs, &[crown_guide], 3, 2)
        .unwrap()
        .trim_wheel_arch_cylinder([525.0, -860.0, 180.0], [0.0, 1.0, 0.0], 260.0, true)
        .trim_box_cutout([140.0, -1000.0, 390.0], [230.0, -700.0, 460.0]);

    let (front_seg, rear_seg) =
        fender_sheet.split_by_plane_gap([860.0, 0.0, 0.0], [1.0, 0.0, 0.0], 3.0, "FenderTrimmed", "DoorLead");
    let right_mirror = front_seg.mirror_y("FenderRight");

    let left_solid = exact_thicken_sheet_to_solid(&front_seg, 5.0, 14, 14, "FenderTrimmed").unwrap();
    let right_solid = exact_thicken_sheet_to_solid(&right_mirror, 5.0, 14, 14, "FenderRight").unwrap();
    let door_solid = exact_thicken_sheet_to_solid(&rear_seg, 5.0, 10, 10, "DoorLead").unwrap();

    assert!(left_solid.is_watertight);
    assert!(right_solid.is_watertight);
    assert!(door_solid.is_watertight);
    let exact_l = left_solid
        .exact_brep
        .as_ref()
        .expect("trimmed NURBS ThickSurface keeps exact_brep");
    assert!(exact_l.faces.len() >= 6);

    let stp =
        StepPart21Writer::new(true).compile_brep_solid_to_stp_string_colored(&left_solid, Some([0.74, 0.76, 0.79]));
    assert!(stp.contains("B_SPLINE_SURFACE_WITH_KNOTS"));
    assert!(stp.contains("B_SPLINE_CURVE_WITH_KNOTS"));
    assert!(stp.contains("FACE_BOUND"));
}

#[test]
fn test_mechanical_involute_gear_helix_bolt_airfoil_tube_and_sector_revolve() {
    use aether_kernel::exact_features::revolve_profile_brep;
    use aether_kernel::mechanical_features::{
        helix_spring_brep, hex_bolt_threaded_brep, involute_gear_brep, sweep_ybc_tube_brep, twisted_airfoil_blade_brep,
    };
    use aether_kernel::step_io::StepPart21Writer;

    // 1. Exact Involute Spur Gear (m=4.0, Z=18)
    let gear = involute_gear_brep(4.0, 18, 20.0, 22.0, 14.0, 5.0, "Pinion18T").unwrap();
    assert!(gear.is_watertight);
    assert!(gear.exact_brep.is_some());
    assert!(gear.volume_mm3 > 50_000.0);

    // 2. Torsion-Free 3D Helical Compression Spring
    let spring = helix_spring_brep(18.0, 2.25, 8.0, 5.0, 16, "DamperSpring").unwrap();
    assert!(spring.is_watertight);
    assert!(spring.exact_brep.is_some());

    // 3. M16 Hex Flange Bolt with true 3D Helical Thread Ridge unioned on cylinder core
    let bolt = hex_bolt_threaded_brep(24.0, 10.0, 16.0, 48.0, 24.0, 3.0, "M16_Bolt").unwrap();
    assert!(
        bolt.is_watertight,
        "Threaded bolt must stay watertight after helix boolean union"
    );
    assert!(bolt.volume_mm3 > 10_000.0);

    // 4. NACA 4-Digit Twisted Swept Titanium Fan Blade
    let blade = twisted_airfoil_blade_brep(
        215.0,
        765.0,
        155.0,
        210.0,
        0.04,
        0.09,
        14.0,
        56.0,
        42.0,
        18.0,
        true,
        "FanBladeTi",
    )
    .unwrap();
    assert!(blade.is_watertight);
    assert!(blade.exact_brep.is_some());

    // 5. YBC Toroidal-Elbow Tube
    let tube = sweep_ybc_tube_brep(
        &[
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(120.0, 0.0, 0.0),
            Point3::new(120.0, 150.0, 0.0),
            Point3::new(180.0, 150.0, 100.0),
        ],
        8.0,
        28.0,
        "FuelLine",
    )
    .unwrap();
    assert!(tube.is_watertight);
    assert!(tube.exact_brep.is_some());

    // 6. 240-deg Sectoral Cutaway Casing (Exact Partial Revolve)
    let casing = revolve_profile_brep(
        &[[778.0, 0.0], [830.0, 0.0], [820.0, 620.0], [778.0, 620.0]],
        [0.0; 3],
        [1.0, 0.0, 0.0],
        240.0,
        "CutawayCowl",
    )
    .unwrap();
    assert!(casing.is_watertight);
    assert!(
        casing.exact_brep.is_some(),
        "Sectoral revolve must retain ExactManifoldSolidBRep"
    );
    let stp = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&casing);
    assert!(stp.contains("CYLINDRICAL_SURFACE") && stp.contains("CONICAL_SURFACE"));
}

#[test]
fn test_class_a_rolling_ball_fillet_and_zebra_continuity() {
    use aether_kernel::class_a_surf::{evaluate_surface_zebra_continuity, rolling_ball_fillet_strip};
    use aether_math::nurbs_math::global_bspline_surface_interp;

    // Two orthogonal bicubic patches meeting along Y=[0..100] at (X=50, Z=50):
    // Panel A runs X in [0..50] at Z=50 (normal +Z); Panel B runs Z in [50..0] at X=50 (normal +X).
    let mut grid_a = vec![vec![Point3::origin(); 7]; 5];
    let mut grid_b = vec![vec![Point3::origin(); 7]; 5];
    for i in 0..5 {
        let u = i as f64 / 4.0;
        for j in 0..7 {
            let v = j as f64 / 6.0;
            grid_a[i][j] = Point3::new(u * 50.0, v * 100.0, 50.0);
            grid_b[i][j] = Point3::new(50.0, v * 100.0, 50.0 - u * 50.0);
        }
    }
    let surf_a = global_bspline_surface_interp(&grid_a, 3, 3).unwrap();
    let surf_b = global_bspline_surface_interp(&grid_b, 3, 3).unwrap();

    // Baseline 90-deg corner has G0=true, G1=false
    let crease_report = evaluate_surface_zebra_continuity(&surf_a, 1.0, &surf_b, 0.0, 9, 4.0);
    assert!(crease_report.g0_pass);
    assert!(!crease_report.g1_pass);
    assert!(crease_report.max_normal_angle_deg > 85.0);

    // Build rolling-ball R=12 mm fillet strip (ball center inside corner, i.e., -Z from top and -X from side)
    let fillet = rolling_ball_fillet_strip(&surf_a, &surf_b, 12.0, -1.0, -1.0, 9, 11).unwrap();
    let da_mid = fillet.evaluate_differential(0.0, 0.5);
    let db_mid = fillet.evaluate_differential(1.0, 0.5);
    assert!(
        (da_mid.point.x - 38.0).abs() < 0.5 && (da_mid.point.z - 50.0).abs() < 0.5,
        "Fillet hold-line A must contact X=38, Z=50 (got {:?})",
        da_mid.point
    );
    assert!(
        (db_mid.point.x - 50.0).abs() < 0.5 && (db_mid.point.z - 38.0).abs() < 0.5,
        "Fillet hold-line B must contact X=50, Z=38 (got {:?})",
        db_mid.point
    );

    // G3-smoothed fillet continuation meets zebra continuity threshold
    let self_report = evaluate_surface_zebra_continuity(&fillet, 0.5, &fillet, 0.5, 9, 4.0);
    assert!(self_report.g2_pass);
    assert!(self_report.max_zebra_phase_jump < 1e-6);
}

#[test]
fn test_rigid_transform_planar_annular_exact_boolean_and_ybc_spring_upgrades() {
    use aether_contracts::ConstructiveOpKind;
    use aether_kernel::brep::{boolean_brep_fast, make_box_brep, make_cylinder_brep};
    use aether_kernel::exact_features::{revolve_profile_brep, transform_brep_solid, translate_brep_solid};
    use aether_kernel::mechanical_features::{helix_spring_brep, helix_spring_closed_ground_brep, sweep_ybc_tube_brep};
    use aether_kernel::step_io::StepPart21Writer;
    use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};

    // 1. translate_brep_solid & transform_brep_solid preserve ExactManifoldSolidBRep invariants
    let b1 = make_box_brep(100.0, 50.0, 20.0, "BaseBox");
    let b2 = translate_brep_solid(
        &make_box_brep(40.0, 30.0, 40.0, "Tower"),
        [20.0, 10.0, 10.0],
        "TowerTrans",
    );
    assert!(b2.exact_brep.is_some());
    let iso = Isometry3::from_parts(
        Translation3::new(15.0, -25.0, 30.0),
        UnitQuaternion::from_axis_angle(&Vector3::z_axis(), 0.35),
    );
    let b2_rot = transform_brep_solid(&b2, &iso, "TowerRot");
    let eb = b2_rot.exact_brep.as_ref().unwrap();
    eb.validate_euler_poincare(0).unwrap();
    assert!(eb.validate_three_curve_consistency(1e-7).unwrap() <= 1e-7);

    // 2. Pure planar boolean_brep_fast preserves exact Plane B-Rep + subsequent interior Cylinder hole
    let (u, _) = boolean_brep_fast(&b1, &b2, ConstructiveOpKind::BooleanUnion, "PlnUnion", false).unwrap();
    assert!(u.is_watertight && u.exact_brep.is_some());
    u.exact_brep
        .as_ref()
        .unwrap()
        .validate_strict_three_curve_consistency(1e-5)
        .unwrap();
    let bore = make_cylinder_brep(8.0, 60.0, [40.0, 25.0, -5.0], [0.0, 0.0, 1.0], "Hole");
    let (u_holed, _) =
        boolean_brep_fast(&u, &bore, ConstructiveOpKind::BooleanSubtract, "PlnUnionHole", false).unwrap();
    assert!(u_holed.is_watertight && u_holed.exact_brep.is_some());
    u_holed
        .exact_brep
        .as_ref()
        .unwrap()
        .validate_strict_three_curve_consistency(1e-5)
        .unwrap();

    // 3. Annular disk revolve + vent hole preserves exact B-Rep (Circle outer + inner loop check)
    let rotor = revolve_profile_brep(
        &[[50.0, -10.0], [160.0, -10.0], [160.0, 10.0], [50.0, 10.0]],
        [0.0; 3],
        [0.0, 1.0, 0.0],
        360.0,
        "AnnularRotor",
    )
    .unwrap();
    rotor
        .exact_brep
        .as_ref()
        .unwrap()
        .validate_strict_three_curve_consistency(1e-5)
        .unwrap();
    let vent = make_cylinder_brep(7.5, 30.0, [110.0, -15.0, 0.0], [0.0, 1.0, 0.0], "Vent");
    let (rotor_holed, _) =
        boolean_brep_fast(&rotor, &vent, ConstructiveOpKind::BooleanSubtract, "RotorVent", false).unwrap();
    assert!(rotor_holed.is_watertight && rotor_holed.exact_brep.is_some());
    rotor_holed
        .exact_brep
        .as_ref()
        .unwrap()
        .validate_strict_three_curve_consistency(1e-5)
        .unwrap();

    // 4. Closed-and-Ground Spring & DFM-SPRING-001 guard
    let spr = helix_spring_closed_ground_brep(40.5, 6.0, 96.0, 3.5, 24, "CGSpring").unwrap();
    assert!(spr.is_watertight && spr.exact_brep.is_some());
    spr.exact_brep
        .as_ref()
        .unwrap()
        .validate_strict_three_curve_consistency(1e-4)
        .unwrap();
    assert!(helix_spring_brep(10.0, 6.5, 11.0, 4.0, 16, "Bind").is_err());

    // 5. Analytical Cylinder+Torus YBC tube & DFM-TUBE-002 guard
    let ybc = sweep_ybc_tube_brep(
        &[
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(120.0, 0.0, 0.0),
            Point3::new(120.0, 120.0, 0.0),
            Point3::new(120.0, 120.0, 100.0),
        ],
        8.0,
        28.0,
        "ExactYbc3D",
    )
    .unwrap();
    assert!(ybc.is_watertight && ybc.exact_brep.is_some());
    ybc.exact_brep.as_ref().unwrap().validate_closed_manifold().unwrap();
    ybc.exact_brep
        .as_ref()
        .unwrap()
        .validate_strict_three_curve_consistency(1e-5)
        .unwrap();
    let stp_ybc = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&ybc);
    assert!(stp_ybc.contains("TOROIDAL_SURFACE") && stp_ybc.contains("CYLINDRICAL_SURFACE"));
    assert!(sweep_ybc_tube_brep(
        &[
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(120.0, 0.0, 0.0),
            Point3::new(120.0, 120.0, 0.0)
        ],
        12.5,
        10.0,
        "TightYbc",
    )
    .is_err());
}

/// Regression guard for the Phase-2 P2.2/P2.3 ruled side-wall PCurve construction.
///
/// `exact_thicken_sheet_to_solid` builds each ruled side wall from two sampled 3D boundary
/// curves plus a degree-1-in-`v` NURBS surface, and attaches *affine* PCurves `(t, 0)`,
/// `(t, 1)`, `(0, v)` and `(1, v)` to its four CoEdges. Those affine PCurves are exact only
/// when the side-surface `u` parameter and the 3D edge `t` parameter are the same quantity.
/// Independent chord-length parameterizations produced a purely *tangential* 1.3-2.9 mm
/// three-curve violation on the long, strongly curved Class-A seat runs, which the coarse
/// 1e-2 seat tolerance would not have caught after a partial regression.
#[test]
fn test_thickened_sheet_ruled_side_wall_pcurves_are_parameter_consistent() {
    use aether_kernel::class_a_surf::{exact_thicken_sheet_to_solid, GsdSurfaceSheet};

    let seat_u_secs = vec![
        vec![
            [0.0, -210.0, 35.0],
            [0.0, -135.0, 5.0],
            [0.0, 0.0, 0.0],
            [0.0, 135.0, 5.0],
            [0.0, 210.0, 35.0],
        ],
        vec![
            [220.0, -205.0, 45.0],
            [220.0, -135.0, 12.0],
            [220.0, 0.0, 8.0],
            [220.0, 135.0, 12.0],
            [220.0, 205.0, 45.0],
        ],
        vec![
            [420.0, -200.0, 85.0],
            [420.0, -135.0, 45.0],
            [420.0, 0.0, 40.0],
            [420.0, 135.0, 45.0],
            [420.0, 200.0, 85.0],
        ],
        vec![
            [505.0, -195.0, 310.0],
            [495.0, -125.0, 310.0],
            [490.0, 0.0, 310.0],
            [495.0, 125.0, 310.0],
            [505.0, 195.0, 310.0],
        ],
        vec![
            [580.0, -145.0, 585.0],
            [575.0, -85.0, 585.0],
            [570.0, 0.0, 585.0],
            [575.0, 85.0, 585.0],
            [580.0, 145.0, 585.0],
        ],
    ];
    let seat_sheet = GsdSurfaceSheet::from_loft_sections("Seat", &seat_u_secs, 3, 3).unwrap();
    let seat = exact_thicken_sheet_to_solid(&seat_sheet, 28.0, 18, 18, "seat").unwrap();
    let brep = seat.exact_brep.as_ref().expect("thickened sheet keeps exact_brep");

    let mut ruled_coedges = 0usize;
    let mut worst = 0.0f64;
    for face in brep.faces.values() {
        // Ruled side walls are the only B-spline faces of degree 1 in v.
        let is_ruled = matches!(
            &face.surface,
            ExactSurface3D::BSplineSurfaceWithKnots { v_degree, .. } if *v_degree == 1
        );
        if !is_ruled {
            continue;
        }
        for lp in &face.bounds {
            for ce in &lp.coedges {
                let pcurve = ce
                    .pcurve_uv
                    .as_ref()
                    .expect("ruled side wall must carry an explicit PCurve");
                let edge = brep.edges.get(&ce.edge_id).expect("coedge edge exists");
                for k in 0..=64 {
                    let t = edge.t_start + (k as f64 / 64.0) * (edge.t_end - edge.t_start);
                    let (p3, _) = edge.curve_3d.evaluate_d1(t);
                    let uv = pcurve.evaluate(t);
                    let (ps, _, _, _) = face.surface.evaluate_d1(uv.x, uv.y);
                    worst = worst.max((p3 - ps).norm());
                }
                ruled_coedges += 1;
            }
        }
    }
    assert!(
        ruled_coedges >= 8,
        "expected the thickened seat to have ruled side-wall CoEdges, found {}",
        ruled_coedges
    );
    assert!(
        worst < 1e-6,
        "ruled side-wall three-curve consistency regressed: worst error {:.6e} mm >= 1e-6",
        worst
    );
}
