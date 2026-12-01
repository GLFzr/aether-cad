use crate::recognizer::RecognizedFeature;
use std::fmt::Write;

/// Emit parametric `.aether` DSL source code from AAG-recognized mechanical features.
pub fn generate_aether_dsl(part_name: &str, features: &[RecognizedFeature]) -> String {
    let mut params = String::new();
    let mut pipes = String::new();

    let mut base_dims = (100.0, 80.0, 20.0);
    for feat in features {
        if let RecognizedFeature::BaseExtrusionBlock {
            bbox_min,
            bbox_max,
            height_mm,
            ..
        } = feat
        {
            base_dims = (
                (bbox_max[0] - bbox_min[0]).abs().max(10.0),
                (bbox_max[1] - bbox_min[1]).abs().max(10.0),
                height_mm.max(1.0),
            );
        }
    }

    writeln!(
        params,
        "@param(group = \"Base\", min = 10mm, max = 500mm)\nparam base_length = {:.3}mm;",
        base_dims.0
    )
    .unwrap();
    writeln!(
        params,
        "@param(group = \"Base\", min = 10mm, max = 500mm)\nparam base_width = {:.3}mm;",
        base_dims.1
    )
    .unwrap();
    writeln!(
        params,
        "@param(group = \"Base\", min = 1mm, max = 200mm)\nparam base_height = {:.3}mm;",
        base_dims.2
    )
    .unwrap();

    writeln!(
        pipes,
        "let {} = box(dx = base_length, dy = base_width, dz = base_height)",
        part_name
    )
    .unwrap();

    let mut bore_idx = 0usize;
    let mut pat_idx = 0usize;
    let mut fillet_idx = 0usize;

    for feat in features {
        match feat {
            RecognizedFeature::CounterboredHole {
                center,
                cbore_diameter_mm,
                cbore_depth_mm,
                bore_diameter_mm,
                bore_depth_mm,
                ..
            } => {
                bore_idx += 1;
                writeln!(
                    params,
                    "@param(group = \"Counterbore\", min = 2mm, max = 150mm)\nparam cbore_diam_{} = {:.3}mm;",
                    bore_idx, cbore_diameter_mm
                )
                .unwrap();
                writeln!(
                    params,
                    "@param(group = \"Counterbore\", min = 1mm, max = 100mm)\nparam bore_diam_{} = {:.3}mm;",
                    bore_idx, bore_diameter_mm
                )
                .unwrap();
                writeln!(
                    pipes,
                    "    |> counterbore(center = [{:.3}mm, {:.3}mm, {:.3}mm], cbore_diam = cbore_diam_{}, cbore_depth = {:.3}mm, bore_diam = bore_diam_{}, bore_depth = {:.3}mm)",
                    center[0], center[1], center[2], bore_idx, cbore_depth_mm, bore_idx, bore_depth_mm
                )
                .unwrap();
            }
            RecognizedFeature::CircularHolePattern {
                count,
                pcd_mm,
                hole_diameter_mm,
                center,
                depth_mm,
                ..
            } => {
                pat_idx += 1;
                writeln!(
                    params,
                    "@param(group = \"Pattern\", min = 10mm, max = 300mm)\nparam pcd_diameter_{} = {:.3}mm;",
                    pat_idx, pcd_mm
                )
                .unwrap();
                writeln!(
                    params,
                    "@param(group = \"Pattern\", min = 1mm, max = 50mm)\nparam hole_diam_{} = {:.3}mm;",
                    pat_idx, hole_diameter_mm
                )
                .unwrap();
                writeln!(
                    pipes,
                    "    |> pattern_circular(count = {}, pcd = pcd_diameter_{}, hole_diam = hole_diam_{}, center = [{:.3}mm, {:.3}mm, {:.3}mm], depth = {:.3}mm)",
                    count, pat_idx, pat_idx, center[0], center[1], center[2], depth_mm
                )
                .unwrap();
            }
            RecognizedFeature::ThroughHole {
                center,
                diameter_mm,
                depth_mm,
                ..
            }
            | RecognizedFeature::BlindHole {
                center,
                diameter_mm,
                depth_mm,
                ..
            } => {
                bore_idx += 1;
                writeln!(
                    params,
                    "@param(group = \"Hole\", min = 1mm, max = 100mm)\nparam hole_diam_{} = {:.3}mm;",
                    bore_idx, diameter_mm
                )
                .unwrap();
                writeln!(
                    pipes,
                    "    |> drill_hole(center = [{:.3}mm, {:.3}mm, {:.3}mm], diameter = hole_diam_{}, depth = {:.3}mm)",
                    center[0], center[1], center[2], bore_idx, depth_mm
                )
                .unwrap();
            }
            RecognizedFeature::RectangularPocket {
                bbox_min,
                bbox_max,
                depth_mm,
                ..
            } => {
                writeln!(
                    pipes,
                    "    |> pocket(min = [{:.3}mm, {:.3}mm], max = [{:.3}mm, {:.3}mm], depth = {:.3}mm)",
                    bbox_min[0], bbox_min[1], bbox_max[0], bbox_max[1], depth_mm
                )
                .unwrap();
            }
            RecognizedFeature::FilletChain {
                estimated_radius_mm,
                ..
            } => {
                fillet_idx += 1;
                writeln!(
                    params,
                    "@param(group = \"Finishing\", min = 0.2mm, max = 25mm)\nparam edge_fillet_r_{} = {:.3}mm;",
                    fillet_idx, estimated_radius_mm
                )
                .unwrap();
                writeln!(
                    pipes,
                    "    |> fillet(target = edges(convex && axis_max(+Z)), radius = edge_fillet_r_{})",
                    fillet_idx
                )
                .unwrap();
            }
            RecognizedFeature::BaseExtrusionBlock { .. } => {}
        }
    }

    writeln!(pipes, ";").unwrap();
    format!("// Decompiled from STEP B-Rep via AETHER AAG Engine\n{}\n{}", params, pipes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aag::AttributedAdjacencyGraph;
    use crate::recognizer::FeatureRecognizer;
    use aether_contracts::{
        EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, SurfaceTypeTag,
    };

    #[test]
    fn test_aag_decompile_flange_with_circular_holes() {
        let mut faces = vec![
            FaceMetadataContract {
                face_id: 1,
                surface_kind: SurfaceTypeTag::Plane,
                area_mm2: 10000.0,
                centroid_mm: [0.0, 0.0, 20.0],
                normal: [0.0, 0.0, 1.0],
                bbox_min_mm: [-60.0, -60.0, 20.0],
                bbox_max_mm: [60.0, 60.0, 20.0],
                provenance_feature: "step_import".into(),
                is_inner_cavity: false,
                cylinder_radius_mm: None,
            },
            FaceMetadataContract {
                face_id: 2,
                surface_kind: SurfaceTypeTag::Plane,
                area_mm2: 10000.0,
                centroid_mm: [0.0, 0.0, 0.0],
                normal: [0.0, 0.0, -1.0],
                bbox_min_mm: [-60.0, -60.0, 0.0],
                bbox_max_mm: [60.0, 60.0, 0.0],
                provenance_feature: "step_import".into(),
                is_inner_cavity: false,
                cylinder_radius_mm: None,
            },
        ];

        let mut edges = vec![EdgeMetadataContract {
            edge_id: 1,
            length_mm: 120.0,
            midpoint_mm: [0.0, -60.0, 20.0],
            tangent: [1.0, 0.0, 0.0],
            dihedral_angle_deg: 270.0,
            convexity: EdgeConvexityTag::Convex,
            adjacent_face_ids: vec![1, 2],
        }];

        // Central counterbored hole (face 10: R=12 upper, face 11: step plane, face 12: R=6 lower)
        faces.push(FaceMetadataContract {
            face_id: 10,
            surface_kind: SurfaceTypeTag::Cylinder,
            area_mm2: 400.0,
            centroid_mm: [0.0, 0.0, 16.0],
            normal: [0.0, 0.0, 1.0],
            bbox_min_mm: [-12.0, -12.0, 12.0],
            bbox_max_mm: [12.0, 12.0, 20.0],
            provenance_feature: "step_import".into(),
            is_inner_cavity: true,
            cylinder_radius_mm: Some(12.0),
        });
        faces.push(FaceMetadataContract {
            face_id: 11,
            surface_kind: SurfaceTypeTag::Plane,
            area_mm2: 339.0,
            centroid_mm: [0.0, 0.0, 12.0],
            normal: [0.0, 0.0, 1.0],
            bbox_min_mm: [-12.0, -12.0, 12.0],
            bbox_max_mm: [12.0, 12.0, 12.0],
            provenance_feature: "step_import".into(),
            is_inner_cavity: true,
            cylinder_radius_mm: None,
        });
        faces.push(FaceMetadataContract {
            face_id: 12,
            surface_kind: SurfaceTypeTag::Cylinder,
            area_mm2: 452.0,
            centroid_mm: [0.0, 0.0, 6.0],
            normal: [0.0, 0.0, 1.0],
            bbox_min_mm: [-6.0, -6.0, 0.0],
            bbox_max_mm: [6.0, 6.0, 12.0],
            provenance_feature: "step_import".into(),
            is_inner_cavity: true,
            cylinder_radius_mm: Some(6.0),
        });
        edges.push(EdgeMetadataContract {
            edge_id: 10,
            length_mm: 75.4,
            midpoint_mm: [12.0, 0.0, 12.0],
            tangent: [0.0, 1.0, 0.0],
            dihedral_angle_deg: 90.0,
            convexity: EdgeConvexityTag::Concave,
            adjacent_face_ids: vec![10, 11],
        });
        edges.push(EdgeMetadataContract {
            edge_id: 11,
            length_mm: 37.7,
            midpoint_mm: [6.0, 0.0, 12.0],
            tangent: [0.0, 1.0, 0.0],
            dihedral_angle_deg: 270.0,
            convexity: EdgeConvexityTag::Convex,
            adjacent_face_ids: vec![11, 12],
        });

        // 6x Ø8mm holes on PCD=80mm (R_pcd = 40mm)
        for k in 0..6 {
            let ang = std::f64::consts::TAU * (k as f64) / 6.0;
            let cx = 40.0 * ang.cos();
            let cy = 40.0 * ang.sin();
            let fid = 20 + k as u32;
            faces.push(FaceMetadataContract {
                face_id: fid,
                surface_kind: SurfaceTypeTag::Cylinder,
                area_mm2: 502.6,
                centroid_mm: [cx, cy, 10.0],
                normal: [0.0, 0.0, 1.0],
                bbox_min_mm: [cx - 4.0, cy - 4.0, 0.0],
                bbox_max_mm: [cx + 4.0, cy + 4.0, 20.0],
                provenance_feature: "step_import".into(),
                is_inner_cavity: true,
                cylinder_radius_mm: Some(4.0),
            });
            edges.push(EdgeMetadataContract {
                edge_id: 20 + k as u32,
                length_mm: 25.1,
                midpoint_mm: [cx + 4.0, cy, 20.0],
                tangent: [0.0, 1.0, 0.0],
                dihedral_angle_deg: 270.0,
                convexity: EdgeConvexityTag::Convex,
                adjacent_face_ids: vec![1, fid],
            });
        }

        // 4 top fillet faces (R=3.0mm)
        for k in 0..4 {
            let fid = 40 + k as u32;
            faces.push(FaceMetadataContract {
                face_id: fid,
                surface_kind: SurfaceTypeTag::Cylinder,
                area_mm2: 120.0,
                centroid_mm: [0.0, 0.0, 19.0],
                normal: [0.7, 0.0, 0.7],
                bbox_min_mm: [-60.0, -60.0, 17.0],
                bbox_max_mm: [60.0, 60.0, 20.0],
                provenance_feature: "step_import".into(),
                is_inner_cavity: false,
                cylinder_radius_mm: Some(3.0),
            });
            edges.push(EdgeMetadataContract {
                edge_id: 50 + k as u32 * 2,
                length_mm: 110.0,
                midpoint_mm: [0.0, 0.0, 20.0],
                tangent: [1.0, 0.0, 0.0],
                dihedral_angle_deg: 180.0,
                convexity: EdgeConvexityTag::SmoothTangent,
                adjacent_face_ids: vec![1, fid],
            });
            edges.push(EdgeMetadataContract {
                edge_id: 51 + k as u32 * 2,
                length_mm: 110.0,
                midpoint_mm: [0.0, 0.0, 17.0],
                tangent: [1.0, 0.0, 0.0],
                dihedral_angle_deg: 180.0,
                convexity: EdgeConvexityTag::SmoothTangent,
                adjacent_face_ids: vec![2, fid],
            });
        }

        let mut aag = AttributedAdjacencyGraph::from_contracts(&faces, &edges);
        let recognized = FeatureRecognizer::recognize_features(&mut aag);

        assert!(recognized
            .iter()
            .any(|f| matches!(f, RecognizedFeature::BaseExtrusionBlock { .. })));
        assert!(recognized
            .iter()
            .any(|f| matches!(f, RecognizedFeature::CounterboredHole { .. })));
        assert!(recognized.iter().any(|f| matches!(
            f,
            RecognizedFeature::CircularHolePattern { count: 6, pcd_mm, .. } if (*pcd_mm - 80.0).abs() < 1e-3
        )));
        assert!(recognized.iter().any(|f| matches!(
            f,
            RecognizedFeature::FilletChain { estimated_radius_mm, .. } if (*estimated_radius_mm - 3.0).abs() < 1e-3
        )));

        let dsl = generate_aether_dsl("flange_part", &recognized);
        assert!(dsl.contains("@param"));
        assert!(dsl.contains("|> pattern_circular"));
        assert!(dsl.contains("|> counterbore"));
    }
}
