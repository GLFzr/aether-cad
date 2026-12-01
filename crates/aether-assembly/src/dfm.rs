use aether_contracts::{
    ConstructiveStepSnapshot, EdgeConvexityTag, SurfaceTypeTag,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManufacturingProcess {
    Cnc3Axis,
    InjectionMolding { pull_direction: [i8; 3] },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DfmViolation {
    pub code: String,
    pub severity: String,
    pub message: String,
    pub affected_ids: Vec<u32>,
    pub auto_fix_dsl_snippet: String,
}

pub struct DfmAuditor;

impl DfmAuditor {
    pub fn audit_snapshot(
        snap: &ConstructiveStepSnapshot,
        process: ManufacturingProcess,
    ) -> Vec<DfmViolation> {
        let mut violations = Vec::new();
        match process {
            ManufacturingProcess::Cnc3Axis => {
                // DFM-CNC-001: Sharp internal vertical concave corner (tool radius clearance needed)
                let sharp_vertical_concave: Vec<u32> = snap
                    .edges
                    .iter()
                    .filter(|e| {
                        e.convexity == EdgeConvexityTag::Concave
                            && e.tangent[2].abs() > 0.85
                            && e.dihedral_angle_deg < 170.0
                    })
                    .map(|e| e.edge_id)
                    .collect();
                if !sharp_vertical_concave.is_empty() {
                    violations.push(DfmViolation {
                        code: "DFM-CNC-001".into(),
                        severity: "ERROR".into(),
                        message: format!(
                            "Detected {} sharp internal vertical concave corner(s) unreachable by cylindrical end-mill.",
                            sharp_vertical_concave.len()
                        ),
                        affected_ids: sharp_vertical_concave,
                        auto_fix_dsl_snippet:
                            "|> fillet(target = edges(concave && parallel(+Z)), radius = 3.0mm)"
                                .into(),
                    });
                }

                // DFM-CNC-002: Deep narrow pocket / hole aspect ratio > 6:1
                for f in &snap.faces {
                    if f.surface_kind == SurfaceTypeTag::Cylinder && f.is_inner_cavity {
                        if let Some(r) = f.cylinder_radius_mm {
                            let depth = (f.bbox_max_mm[2] - f.bbox_min_mm[2]).abs();
                            let diam = (r * 2.0).max(0.1);
                            if depth / diam > 6.0 {
                                violations.push(DfmViolation {
                                    code: "DFM-CNC-002".into(),
                                    severity: "WARNING".into(),
                                    message: format!(
                                        "Deep bore face #{} has aspect ratio {:.1}:1 (> 6:1).",
                                        f.face_id,
                                        depth / diam
                                    ),
                                    affected_ids: vec![f.face_id],
                                    auto_fix_dsl_snippet: format!(
                                        "// Consider increasing bore diameter above {:.1}mm or stepping drill",
                                        depth / 6.0
                                    ),
                                });
                            }
                        }
                    }
                }

                // DFM-CNC-003: 3-axis undercut (faces pointing downward inside cavity)
                let undercuts: Vec<u32> = snap
                    .faces
                    .iter()
                    .filter(|f| f.is_inner_cavity && f.normal[2] < -0.5)
                    .map(|f| f.face_id)
                    .collect();
                if !undercuts.is_empty() {
                    violations.push(DfmViolation {
                        code: "DFM-CNC-003".into(),
                        severity: "ERROR".into(),
                        message: "Detected 3-axis vertical undercut face(s) occluded from +Z spindle.".into(),
                        affected_ids: undercuts,
                        auto_fix_dsl_snippet: "// Requires 5-axis indexing or T-slot cutter".into(),
                    });
                }
            }
            ManufacturingProcess::InjectionMolding { pull_direction } => {
                let pull = [
                    pull_direction[0] as f64,
                    pull_direction[1] as f64,
                    pull_direction[2] as f64,
                ];
                let pull_len = (pull[0] * pull[0] + pull[1] * pull[1] + pull[2] * pull[2])
                    .sqrt()
                    .max(1e-12);
                let zero_draft: Vec<u32> = snap
                    .faces
                    .iter()
                    .filter(|f| f.surface_kind == SurfaceTypeTag::Plane)
                    .filter(|f| {
                        let dot = (f.normal[0] * pull[0]
                            + f.normal[1] * pull[1]
                            + f.normal[2] * pull[2])
                            / pull_len;
                        // Perpendicular to pull direction => draft angle < 1.0 deg
                        dot.abs() < 1.0_f64.to_radians().sin()
                    })
                    .map(|f| f.face_id)
                    .collect();
                if !zero_draft.is_empty() {
                    violations.push(DfmViolation {
                        code: "DFM-MOLD-001".into(),
                        severity: "WARNING".into(),
                        message: format!(
                            "{} vertical wall face(s) have < 1.0 deg draft angle along pull axis.",
                            zero_draft.len()
                        ),
                        affected_ids: zero_draft,
                        auto_fix_dsl_snippet: "|> extrude(draft = 1.5deg)".into(),
                    });
                }
            }
        }
        violations
    }
}
