use aether_assembly::sheetmetal_dxf::{
    FlatPatternBendLine, SheetMetalFlatPattern, SheetMetalRule,
};
use aether_kernel::exact_brep::{
    Axis2Placement3D, ExactCurve3D, ExactManifoldSolidBRep, ExactSurface3D, StepPmiAnnotation,
    TopoAdvancedFace, TopoEdge, TopoLoop, TopoOrientedCoEdge, TopoShell, TopoVertex,
};
use aether_kernel::iges_io::Iges53Exporter;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::step_parser::StepPart21Parser;
use nalgebra::{Point2, Point3, Vector3};
use std::collections::BTreeMap;

#[test]
fn test_export_iso10303_step_ap242_with_exact_analytical_surfaces_and_pmi() {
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
            provenance_feature: "BaseFlange_Extrude".into(),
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
            provenance_feature: "MainServoBore_Cut".into(),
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
            provenance_feature: "BaseFlange_TopFace".into(),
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
            provenance_feature: "MainServoBore_CylinderWall".into(),
            rgb_color: Some([0.90, 0.35, 0.30]),
        },
    );

    let solid = ExactManifoldSolidBRep {
        name: "AerospaceServoValve_AP242".into(),
        outer_shell: TopoShell {
            id: 1,
            is_closed: true,
            face_ids: vec![100, 200],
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
                name: "MainBore_Diameter_24H7".into(),
                nominal_mm: 24.0,
                upper_dev_mm: 0.021,
                lower_dev_mm: 0.000,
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
    let stp_content = writer.compile_solid_to_stp_string(&solid);

    assert!(stp_content.starts_with("ISO-10303-21;\nHEADER;"));
    assert!(stp_content.contains("FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF"));
    assert!(stp_content.contains("MANIFOLD_SOLID_BREP('AerospaceServoValve_AP242'"));
    assert!(stp_content.contains("CLOSED_SHELL("));
    assert!(stp_content.contains("ADVANCED_FACE('MainServoBore_CylinderWall'"));
    assert!(stp_content.contains("CYLINDRICAL_SURFACE('',"));
    assert!(stp_content.contains("FACE_OUTER_BOUND("));
    assert!(stp_content.contains("FACE_BOUND("));
    assert!(stp_content.contains("CIRCLE('',"));
    assert!(stp_content.contains("DATUM_FEATURE('A'"));
    assert!(stp_content.contains("GEOMETRIC_TOLERANCE('CYLINDRICITY'"));
    assert!(stp_content.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));

    let reparsed = StepPart21Parser::parse_stp_to_solid(&stp_content).unwrap();
    assert_eq!(reparsed.faces.len(), 2);
    assert_eq!(reparsed.pmi_annotations.len(), 3);
}

#[test]
fn test_export_sheetmetal_flat_pattern_laser_dxf_and_iges_128() {
    let rule = SheetMetalRule {
        thickness_mm: 2.0,
        inner_bend_radius_mm: 2.0,
        k_factor: 0.44,
        relief_width_mm: 2.0,
        relief_depth_mm: 4.0,
    };
    let ba = rule.bend_allowance(90.0);
    assert!((ba - 4.5238934).abs() < 1e-5);

    let flat = SheetMetalFlatPattern {
        part_name: "AvionicsBracket_2mm_Al5052".into(),
        rule,
        outer_contour_ccw: vec![
            Point2::new(0.0, 0.0),
            Point2::new(150.0, 0.0),
            Point2::new(150.0, 80.0),
            Point2::new(0.0, 80.0),
        ],
        inner_cutouts_cw: vec![],
        inner_circles: vec![
            (Point2::new(25.0, 40.0), 3.25),
            (Point2::new(125.0, 40.0), 3.25),
        ],
        bend_lines: vec![FlatPatternBendLine {
            start: Point2::new(45.0, 0.0),
            end: Point2::new(45.0, 80.0),
            angle_deg: 90.0,
            radius_mm: 2.0,
        }],
    };
    let dxf_str = flat.export_to_laser_dxf();
    assert!(dxf_str.contains("CUT_OUTER"));
    assert!(dxf_str.contains("BEND_UP"));
    assert!(dxf_str.contains("0\nCIRCLE\n8\nCUT_INNER"));

    let mut iges = Iges53Exporter::new("AeroWingSurface");
    let ctrl_grid = vec![
        vec![Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 50.0, 12.0)],
        vec![Point3::new(100.0, 0.0, 5.0), Point3::new(100.0, 50.0, 18.0)],
    ];
    iges.add_nurbs_surface_128(
        1,
        1,
        &ctrl_grid,
        &[0.0, 0.0, 1.0, 1.0],
        &[0.0, 0.0, 1.0, 1.0],
    );
    let iges_str = iges.finish();
    for line in iges_str.lines() {
        assert_eq!(
            line.len(),
            80,
            "Every single line in an IGES 5.3 file MUST be strictly 80 ASCII columns!"
        );
    }
}
