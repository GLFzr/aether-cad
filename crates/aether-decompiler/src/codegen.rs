use crate::honesty::DecompileError;
use crate::recognizer::RecognizedFeature;
use std::fmt::Write;

/// A generated `.aether` module and the parameter names it declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedModule {
    pub dsl: String,
    pub parameters: Vec<String>,
}

/// Emit parametric `.aether` DSL source code from AAG-recognized mechanical features.
///
/// Legacy unchecked entry point: it keeps the historical behaviour of returning a string even
/// when the generated parameter names collide. Such output is no longer evaluable — the `.aether`
/// evaluator requires unique parameter names and rejects duplicates (WP-S6) — so callers that can
/// propagate errors must use [`try_generate_module`] (or the honesty surface in
/// [`crate::honesty`]), which refuses duplicate parameter names instead of emitting an invalid
/// module.
pub fn generate_aether_dsl(part_name: &str, features: &[RecognizedFeature]) -> String {
    finish(&build_module(part_name, features))
}

/// Emit the DSL, refusing parameter names that would be declared more than once.
pub fn try_generate_aether_dsl(part_name: &str, features: &[RecognizedFeature]) -> Result<String, DecompileError> {
    try_generate_module(part_name, features).map(|module| module.dsl)
}

/// Emit the DSL together with its declared parameter names; duplicates are an error.
pub fn try_generate_module(part_name: &str, features: &[RecognizedFeature]) -> Result<GeneratedModule, DecompileError> {
    let built = build_module(part_name, features);
    for (index, name) in built.parameter_names.iter().enumerate() {
        if built.parameter_names[..index].contains(name) {
            let occurrences = built.parameter_names.iter().filter(|other| *other == name).count();
            return Err(DecompileError::DuplicateParameter {
                name: name.clone(),
                occurrences,
            });
        }
    }
    Ok(GeneratedModule {
        dsl: finish(&built),
        parameters: built.parameter_names,
    })
}

struct BuiltModule {
    params: String,
    parameter_names: Vec<String>,
    pipes: String,
}

fn finish(built: &BuiltModule) -> String {
    format!(
        "// Decompiled from STEP B-Rep via AETHER AAG Engine\n{}\n{}",
        built.params, built.pipes
    )
}

fn build_module(part_name: &str, features: &[RecognizedFeature]) -> BuiltModule {
    let mut params = String::new();
    let mut parameter_names: Vec<String> = Vec::new();
    let mut pipes = String::new();
    // Auxiliary solids (currently only pocket cutting tools) must be declared before the main
    // pipeline; the main pipeline then references them through `boolean_subtract(tool = ...)`.
    let mut auxiliary_solids = String::new();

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
    parameter_names.push("base_length".to_string());
    writeln!(
        params,
        "@param(group = \"Base\", min = 10mm, max = 500mm)\nparam base_width = {:.3}mm;",
        base_dims.1
    )
    .unwrap();
    parameter_names.push("base_width".to_string());
    writeln!(
        params,
        "@param(group = \"Base\", min = 1mm, max = 200mm)\nparam base_height = {:.3}mm;",
        base_dims.2
    )
    .unwrap();
    parameter_names.push("base_height".to_string());

    writeln!(
        pipes,
        "let {} = box(dx = base_length, dy = base_width, dz = base_height)",
        part_name
    )
    .unwrap();

    let mut bore_idx = 0usize;
    let mut pat_idx = 0usize;
    let mut fillet_idx = 0usize;
    let mut pocket_idx = 0usize;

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
                parameter_names.push(format!("cbore_diam_{bore_idx}"));
                writeln!(
                    params,
                    "@param(group = \"Counterbore\", min = 1mm, max = 100mm)\nparam bore_diam_{} = {:.3}mm;",
                    bore_idx, bore_diameter_mm
                )
                .unwrap();
                parameter_names.push(format!("bore_diam_{bore_idx}"));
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
                parameter_names.push(format!("pcd_diameter_{pat_idx}"));
                writeln!(
                    params,
                    "@param(group = \"Pattern\", min = 1mm, max = 50mm)\nparam hole_diam_{} = {:.3}mm;",
                    pat_idx, hole_diameter_mm
                )
                .unwrap();
                parameter_names.push(format!("hole_diam_{pat_idx}"));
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
                parameter_names.push(format!("hole_diam_{bore_idx}"));
                writeln!(
                    pipes,
                    "    |> drill_hole(center = [{:.3}mm, {:.3}mm, {:.3}mm], diameter = hole_diam_{}, depth = {:.3}mm)",
                    center[0], center[1], center[2], bore_idx, depth_mm
                )
                .unwrap();
            }
            RecognizedFeature::RectangularPocket { bbox_min, bbox_max, .. } => {
                // `.aether` has no `pocket` pipeline operation (the evaluator rejects it as an
                // unsupported operation, which would make the whole emitted module unevaluable and
                // every pocket-bearing part "unverifiable"). Emit an equivalent *supported*
                // sequence instead: an extrusion tool spanning the recognised pocket's bounding
                // box, subtracted from the base solid. The pocket's z extent is exactly the cut
                // depth, so the removed volume is the same.
                let dx = (bbox_max[0] - bbox_min[0]).abs();
                let dy = (bbox_max[1] - bbox_min[1]).abs();
                let dz = (bbox_max[2] - bbox_min[2]).abs();
                if dx.is_finite() && dy.is_finite() && dz.is_finite() && dx > 1e-9 && dy > 1e-9 && dz > 1e-9 {
                    pocket_idx += 1;
                    writeln!(
                        auxiliary_solids,
                        "let pocket_tool_{} = extrude(width = {:.3}mm, depth = {:.3}mm, distance = {:.3}mm, origin = [{:.3}mm, {:.3}mm, {:.3}mm], normal = [0mm, 0mm, 1mm]);",
                        pocket_idx, dx, dy, dz, bbox_min[0], bbox_min[1], bbox_min[2]
                    )
                    .unwrap();
                    writeln!(pipes, "    |> boolean_subtract(tool = pocket_tool_{})", pocket_idx).unwrap();
                }
                // A degenerate (zero-extent) pocket removes no material, so there is nothing to
                // cut; dropping it cannot change the reconstructed volume.
            }
            RecognizedFeature::FilletChain {
                estimated_radius_mm, ..
            } => {
                fillet_idx += 1;
                writeln!(
                    params,
                    "@param(group = \"Finishing\", min = 0.2mm, max = 25mm)\nparam edge_fillet_r_{} = {:.3}mm;",
                    fillet_idx, estimated_radius_mm
                )
                .unwrap();
                parameter_names.push(format!("edge_fillet_r_{fillet_idx}"));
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

    let pipes = if auxiliary_solids.is_empty() {
        pipes
    } else {
        format!("{auxiliary_solids}{pipes}")
    };

    BuiltModule {
        params,
        parameter_names,
        pipes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aag::AttributedAdjacencyGraph;
    use crate::recognizer::FeatureRecognizer;
    use aether_contracts::{EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract, SurfaceTypeTag};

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
                persistent_id: None,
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
                persistent_id: None,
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
            persistent_id: None,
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
            persistent_id: None,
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
            persistent_id: None,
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
            persistent_id: None,
        });
        edges.push(EdgeMetadataContract {
            edge_id: 10,
            length_mm: 75.4,
            midpoint_mm: [12.0, 0.0, 12.0],
            tangent: [0.0, 1.0, 0.0],
            dihedral_angle_deg: 90.0,
            convexity: EdgeConvexityTag::Concave,
            adjacent_face_ids: vec![10, 11],
            persistent_id: None,
        });
        edges.push(EdgeMetadataContract {
            edge_id: 11,
            length_mm: 37.7,
            midpoint_mm: [6.0, 0.0, 12.0],
            tangent: [0.0, 1.0, 0.0],
            dihedral_angle_deg: 270.0,
            convexity: EdgeConvexityTag::Convex,
            adjacent_face_ids: vec![11, 12],
            persistent_id: None,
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
                persistent_id: None,
            });
            edges.push(EdgeMetadataContract {
                edge_id: 20 + k as u32,
                length_mm: 25.1,
                midpoint_mm: [cx + 4.0, cy, 20.0],
                tangent: [0.0, 1.0, 0.0],
                dihedral_angle_deg: 270.0,
                convexity: EdgeConvexityTag::Convex,
                adjacent_face_ids: vec![1, fid],
                persistent_id: None,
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
                persistent_id: None,
            });
            edges.push(EdgeMetadataContract {
                edge_id: 50 + k as u32 * 2,
                length_mm: 110.0,
                midpoint_mm: [0.0, 0.0, 20.0],
                tangent: [1.0, 0.0, 0.0],
                dihedral_angle_deg: 180.0,
                convexity: EdgeConvexityTag::SmoothTangent,
                adjacent_face_ids: vec![1, fid],
                persistent_id: None,
            });
            edges.push(EdgeMetadataContract {
                edge_id: 51 + k as u32 * 2,
                length_mm: 110.0,
                midpoint_mm: [0.0, 0.0, 17.0],
                tangent: [1.0, 0.0, 0.0],
                dihedral_angle_deg: 180.0,
                convexity: EdgeConvexityTag::SmoothTangent,
                adjacent_face_ids: vec![2, fid],
                persistent_id: None,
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
