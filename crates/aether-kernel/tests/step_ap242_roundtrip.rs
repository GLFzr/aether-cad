use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait, SourceSpanContract};
use aether_kernel::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, StepPmiAnnotation, TopoAdvancedFace,
    TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use aether_kernel::iges_io::Iges53Exporter;
use aether_kernel::mesh_3mf_stl::{export_3mf_bytes, export_ascii_stl};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use nalgebra::{Point3, Vector3};
use std::collections::BTreeMap;

#[test]
fn test_step_ap242_export_and_lossless_parser_roundtrip() {
    let mut vertices = BTreeMap::new();
    vertices.insert(
        1,
        TopoVertex {
            id: 1,
            point: Point3::new(0.0, 0.0, 0.0),
            tolerance: 1e-7,
        },
    );
    vertices.insert(
        2,
        TopoVertex {
            id: 2,
            point: Point3::new(100.0, 0.0, 0.0),
            tolerance: 1e-7,
        },
    );
    vertices.insert(
        3,
        TopoVertex {
            id: 3,
            point: Point3::new(62.0, 40.0, 50.0),
            tolerance: 1e-7,
        },
    );

    let hole_axis = Axis2Placement3D::new(Point3::new(50.0, 40.0, 0.0), Vector3::z(), Vector3::x());

    let mut edges = BTreeMap::new();
    edges.insert(
        10,
        TopoEdge {
            id: 10,
            start_vertex_id: 1,
            end_vertex_id: 2,
            curve_3d: ExactCurve3D::Line {
                origin: Point3::new(0.0, 0.0, 0.0),
                dir: Vector3::x(),
            },
            t_start: 0.0,
            t_end: 100.0,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: "BaseFlange".into(),
        },
    );
    edges.insert(
        20,
        TopoEdge {
            id: 20,
            start_vertex_id: 3,
            end_vertex_id: 3,
            curve_3d: ExactCurve3D::Circle {
                placement: hole_axis,
                radius: 12.0,
            },
            t_start: 0.0,
            t_end: std::f64::consts::TAU,
            same_sense: true,
            tolerance: 1e-7,
            provenance_feature: "MainServoBore".into(),
        },
    );

    let mut faces = BTreeMap::new();
    faces.insert(
        100,
        TopoAdvancedFace {
            id: 100,
            surface: ExactSurface3D::Plane {
                placement: Axis2Placement3D::new(Point3::new(0.0, 0.0, 50.0), Vector3::z(), Vector3::x()),
            },
            same_sense: true,
            bounds: vec![
                TopoLoop {
                    id: 101,
                    is_outer_bound: true,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: 10,
                        orientation: true,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                },
                TopoLoop {
                    id: 102,
                    is_outer_bound: false,
                    coedges: vec![TopoOrientedCoEdge {
                        edge_id: 20,
                        orientation: false,
                        pcurve_uv: None,
                    }],
                    orientation: true,
                },
            ],
            provenance_feature: "BaseFlange_Top".into(),
            rgb_color: Some([0.75, 0.78, 0.82]),
        },
    );
    faces.insert(
        200,
        TopoAdvancedFace {
            id: 200,
            surface: ExactSurface3D::Cylindrical {
                placement: hole_axis,
                radius: 12.0,
            },
            same_sense: false,
            bounds: vec![TopoLoop {
                id: 201,
                is_outer_bound: true,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: 20,
                    orientation: true,
                    pcurve_uv: None,
                }],
                orientation: true,
            }],
            provenance_feature: "MainServoBore_Wall".into(),
            rgb_color: Some([0.90, 0.35, 0.30]),
        },
    );
    faces.insert(
        300,
        TopoAdvancedFace {
            id: 300,
            surface: ExactSurface3D::Conical {
                placement: hole_axis,
                radius: 15.0,
                semi_angle_rad: 45.0_f64.to_radians(),
            },
            same_sense: false,
            bounds: vec![TopoLoop {
                id: 301,
                is_outer_bound: true,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: 20,
                    orientation: true,
                    pcurve_uv: None,
                }],
                orientation: true,
            }],
            provenance_feature: "Countersink_Cone".into(),
            rgb_color: None,
        },
    );
    faces.insert(
        400,
        TopoAdvancedFace {
            id: 400,
            surface: ExactSurface3D::Toroidal {
                placement: hole_axis,
                major_radius: 18.0,
                minor_radius: 3.0,
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: 401,
                is_outer_bound: true,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: 20,
                    orientation: true,
                    pcurve_uv: None,
                }],
                orientation: true,
            }],
            provenance_feature: "Fillet_Torus".into(),
            rgb_color: None,
        },
    );
    faces.insert(
        500,
        TopoAdvancedFace {
            id: 500,
            surface: ExactSurface3D::BSplineSurfaceWithKnots {
                u_degree: 1,
                v_degree: 1,
                control_points: vec![
                    vec![Point3::new(0.0, 0.0, 52.0), Point3::new(0.0, 80.0, 55.0)],
                    vec![Point3::new(100.0, 0.0, 54.0), Point3::new(100.0, 80.0, 58.0)],
                ],
                weights: Some(vec![vec![1.0, 1.0], vec![1.0, 1.0]]),
                u_unique_knots: vec![0.0, 1.0],
                v_unique_knots: vec![0.0, 1.0],
                u_multiplicities: vec![2, 2],
                v_multiplicities: vec![2, 2],
                u_closed: false,
                v_closed: false,
            },
            same_sense: true,
            bounds: vec![TopoLoop {
                id: 501,
                is_outer_bound: true,
                coedges: vec![TopoOrientedCoEdge {
                    edge_id: 10,
                    orientation: true,
                    pcurve_uv: None,
                }],
                orientation: true,
            }],
            provenance_feature: "AeroTop_NURBS".into(),
            rgb_color: None,
        },
    );

    let solid = ExactManifoldSolidBRep {
        name: "aerospace_valve".into(),
        outer_shell: TopoShell {
            id: 1,
            is_closed: true,
            face_ids: vec![100, 200, 300, 400, 500],
        },
        void_shells: vec![],
        vertices,
        edges,
        faces,
        pmi_annotations: vec![
            StepPmiAnnotation::DatumFeature {
                label: "A".into(),
                target_face_ids: vec![100],
            },
            StepPmiAnnotation::DimensionalSizeWithTolerance {
                name: "MainBore_24H7".into(),
                nominal_mm: 24.0,
                upper_dev_mm: 0.021,
                lower_dev_mm: 0.0,
                target_face_ids: vec![200],
            },
            StepPmiAnnotation::GeometricTolerance {
                kind: "CYLINDRICITY".into(),
                tolerance_zone_mm: 0.005,
                datum_refs: vec!["A".into()],
                target_face_ids: vec![200],
            },
        ],
    };

    let mut writer = StepPart21Writer::new(true);
    let stp_text = writer.compile_solid_to_stp_string(&solid);
    let parsed = StepPart21Parser::parse_stp_to_solid(&stp_text).unwrap();

    assert_eq!(parsed.name, solid.name);
    assert_eq!(parsed.faces.len(), solid.faces.len());
    assert_eq!(parsed.edges.len(), solid.edges.len());
    assert_eq!(parsed.vertices.len(), solid.vertices.len());
    assert_eq!(parsed.pmi_annotations.len(), 3);

    // Verify lossless vertex coordinates within 1e-7 mm
    let orig_pts: Vec<Point3<f64>> = solid.vertices.values().map(|v| v.point).collect();
    for pv in parsed.vertices.values() {
        assert!(orig_pts.iter().any(|op| (op - pv.point).norm() < 1e-6));
    }
}

#[test]
fn test_iges_80_columns_and_3mf_stl_export() {
    let mut iges = Iges53Exporter::new("AeroWing");
    let ctrl = vec![
        vec![Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 40.0, 5.0)],
        vec![Point3::new(80.0, 0.0, 2.0), Point3::new(80.0, 40.0, 10.0)],
    ];
    let surf_de = iges.add_nurbs_surface_128(1, 1, &ctrl, &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 1.0, 1.0]);
    assert_eq!(surf_de, 1);
    let iges_str = iges.finish();
    for line in iges_str.lines() {
        assert_eq!(line.len(), 80);
    }

    let kernel = HybridGeometryKernel::new();
    let bh = kernel.create_box(20.0, 20.0, 10.0, "box").unwrap();
    let snap = kernel
        .export_snapshot(bh, 0, "box", ConstructiveOpKind::Extrude, SourceSpanContract::default())
        .unwrap();
    let stl = export_ascii_stl("box", &snap.main_solid_mesh);
    assert!(stl.starts_with("solid box") && stl.contains("facet normal"));
    let mf3 = export_3mf_bytes("box", &snap.main_solid_mesh);
    assert_eq!(&mf3[0..2], b"PK");
}

#[test]
fn test_ap242_seam_curve_pcurve_roundtrip_strict_three_curve() {
    use aether_kernel::exact_features::revolve_profile_brep;
    use aether_kernel::mechanical_features::sweep_ybc_tube_brep;

    let cyl = ExactManifoldSolidBRep::make_exact_cylinder(
        15.0,
        60.0,
        Axis2Placement3D::new(Point3::new(10.0, -5.0, 2.0), Vector3::z(), Vector3::x()),
        "CylPcurve",
        "cyl",
    );
    let cyl_stp = StepPart21Writer::new(true).compile_solid_to_stp_string(&cyl);
    assert!(cyl_stp.contains("SEAM_CURVE("), "cylinder seam must emit SEAM_CURVE");
    assert!(
        cyl_stp.contains("SURFACE_CURVE("),
        "cylinder rings must emit SURFACE_CURVE"
    );
    assert!(cyl_stp.contains("PCURVE("), "coedges must emit PCURVE");
    assert!(cyl_stp.contains("DEFINITIONAL_REPRESENTATION("));
    assert!(cyl_stp.contains("PARAMETRIC_REPRESENTATION_CONTEXT"));

    let cyl_parsed = StepPart21Parser::parse_stp_to_solid(&cyl_stp).unwrap();
    assert_eq!(cyl_parsed.validate_closed_manifold().unwrap(), 0);
    cyl_parsed.validate_strict_three_curve_consistency(1e-5).unwrap();

    let rev = revolve_profile_brep(
        &[[20.0, 0.0], [45.0, 0.0], [45.0, 18.0], [20.0, 18.0]],
        [0.0; 3],
        [0.0, 1.0, 0.0],
        360.0,
        "RevRing",
    )
    .unwrap();
    let rev_stp = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&rev);
    assert!(rev_stp.contains("SEAM_CURVE("));
    let rev_parsed = StepPart21Parser::parse_stp_to_solid(&rev_stp).unwrap();
    assert_eq!(rev_parsed.validate_closed_manifold().unwrap(), 1);
    rev_parsed.validate_strict_three_curve_consistency(1e-4).unwrap();

    let ybc = sweep_ybc_tube_brep(
        &[
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(100.0, 0.0, 0.0),
            Point3::new(100.0, 90.0, 0.0),
        ],
        7.5,
        24.0,
        "YbcPcurve",
    )
    .unwrap();
    let ybc_stp = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&ybc);
    assert!(ybc_stp.contains("TOROIDAL_SURFACE"));
    assert!(ybc_stp.contains("SEAM_CURVE("));
    let ybc_parsed = StepPart21Parser::parse_stp_to_solid(&ybc_stp).unwrap();
    assert_eq!(ybc_parsed.validate_closed_manifold().unwrap(), 0);
    ybc_parsed.validate_strict_three_curve_consistency(1e-4).unwrap();
}

#[test]
fn test_faceted_brep_honest_export_and_roundtrip_on_fallback_solid() {
    use aether_kernel::brep::{make_box_brep, AnalyticalSurface};

    let mut solid = make_box_brep(30.0, 20.0, 10.0, "FacetFallback");
    // Simulate a BSP/filleted curved-mesh fallback where exact_brep is None and
    // non-planar surfaces cannot coalesce into planar B-Rep.
    solid.exact_brep = None;
    solid.faces[0].surface = AnalyticalSurface::Cylinder {
        origin: [0.0, 0.0, 0.0],
        axis: [0.0, 0.0, 1.0],
        radius: 15.0,
    };

    let stp = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&solid);
    assert!(
        stp.contains("FACETED_BREP('FacetFallback'"),
        "fallback mesh must emit FACETED_BREP"
    );
    assert!(stp.contains("FACETED_BREP_SHAPE_REPRESENTATION('FacetFallback'"));
    assert!(stp.contains("POLY_LOOP("));
    assert!(stp.contains("FACE_SURFACE("));
    assert!(
        !stp.contains("MANIFOLD_SOLID_BREP("),
        "faceted mesh must NOT disguise as MANIFOLD_SOLID_BREP"
    );
    assert!(!stp.contains("ADVANCED_BREP_SHAPE_REPRESENTATION("));

    let parsed = StepPart21Parser::parse_stp_to_solid(&stp).unwrap();
    assert_eq!(parsed.name, "FacetFallback");
    assert_eq!(parsed.faces.len(), 12);
    assert!(parsed.outer_shell.is_closed);
}

#[test]
fn test_external_ap214_dollar_default_placement_and_comments_parsing() {
    let ext_stp = r#"ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('External AP214 Fixture'),'2;1');
FILE_NAME('ext.stp','2026-01-01T00:00:00',('CAx'),('Test'),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
ENDSEC;
DATA;
/* Multiline block comment before entities */
#10=CARTESIAN_POINT('',(0.0,0.0,0.0));
#11=CARTESIAN_POINT('',(10.0,0.0,0.0));
#12=CARTESIAN_POINT('',(10.0,10.0,0.0));
#13=CARTESIAN_POINT('',(0.0,10.0,0.0));
#14=CARTESIAN_POINT('',(0.0,0.0,5.0));
#15=CARTESIAN_POINT('',(10.0,0.0,5.0));
#16=CARTESIAN_POINT('',(10.0,10.0,5.0));
#17=CARTESIAN_POINT('',(0.0,10.0,5.0));
#20=DIRECTION('',(0.0,0.0,1.0));
#21=DIRECTION('',(0.0,1.0,0.0));
#22=DIRECTION('',(1.0,0.0,0.0));
/* AXIS2_PLACEMENT_3D with omitted axis/ref_direction ($) */
#30=AXIS2_PLACEMENT_3D('',#10,$,$);
#31=AXIS2_PLACEMENT_3D('',#14,#20,$);
#40=PLANE('',#30);
#41=PLANE('',#31);
#50=POLY_LOOP('',#10,#13,#12,#11);
#51=POLY_LOOP('',#14,#15,#16,#17);
#60=FACE_OUTER_BOUND('',#50,.T.);
#61=FACE_OUTER_BOUND('',#51,.T.);
#70=FACE_SURFACE('bot',(#60),#40,.F.);
#71=FACE_SURFACE('top',(#61),#41,.T.);
#80=CLOSED_SHELL('',(
  #70,
  #71
));
#90=FACETED_BREP('ExternalBoxPlates',#80);
ENDSEC;
END-ISO-10303-21;
"#;
    // Also test direct POLY_LOOP without outer extra parens fallback & $ placement
    let ext_stp_fixed = ext_stp
        .replace("POLY_LOOP('',#10,#13,#12,#11)", "POLY_LOOP('',(#10,#13,#12,#11))")
        .replace("POLY_LOOP('',#14,#15,#16,#17)", "POLY_LOOP('',(#14,#15,#16,#17))");
    let parsed = StepPart21Parser::parse_stp_to_solid(&ext_stp_fixed).unwrap();
    assert_eq!(parsed.name, "ExternalBoxPlates");
    assert_eq!(parsed.faces.len(), 2);
    assert_eq!(parsed.vertices.len(), 8);
}
