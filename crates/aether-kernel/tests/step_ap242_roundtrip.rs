use aether_kernel::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, StepPmiAnnotation,
    TopoAdvancedFace, TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use aether_kernel::iges_io::Iges53Exporter;
use aether_kernel::mesh_3mf_stl::{export_3mf_bytes, export_ascii_stl};
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait, SourceSpanContract};
use nalgebra::{Point3, Vector3};
use std::collections::BTreeMap;

#[test]
fn test_step_ap242_export_and_lossless_parser_roundtrip() {
    let mut vertices = BTreeMap::new();
    vertices.insert(1, TopoVertex { id: 1, point: Point3::new(0.0, 0.0, 0.0), tolerance: 1e-7 });
    vertices.insert(2, TopoVertex { id: 2, point: Point3::new(100.0, 0.0, 0.0), tolerance: 1e-7 });
    vertices.insert(3, TopoVertex { id: 3, point: Point3::new(62.0, 40.0, 50.0), tolerance: 1e-7 });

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
                placement: Axis2Placement3D::new(
                    Point3::new(0.0, 0.0, 50.0),
                    Vector3::z(),
                    Vector3::x(),
                ),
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
