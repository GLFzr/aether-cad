use aether_contracts::{ConstructiveOpKind, ConstructiveStepSnapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometryDiagnosticIssue {
    pub code: String,
    pub severity: String,
    pub step_index: usize,
    pub feature_name: String,
    pub message: String,
    pub suggested_fix: String,
}

pub struct GeometryHealthAuditor;

impl GeometryHealthAuditor {
    pub fn audit_timeline(snapshots: &[ConstructiveStepSnapshot]) -> Vec<GeometryDiagnosticIssue> {
        let mut issues = Vec::new();
        for snap in snapshots {
            // 1. ERR_NO_OP_BOOLEAN
            if snap.op_kind == ConstructiveOpKind::BooleanSubtract
                && snap.volume_delta_mm3.abs() < 1e-3
            {
                let z_mid = 0.5 * (snap.bbox_min_mm[2] + snap.bbox_max_mm[2]);
                issues.push(GeometryDiagnosticIssue {
                    code: "ERR_NO_OP_BOOLEAN".into(),
                    severity: "ERROR".into(),
                    step_index: snap.step_index,
                    feature_name: snap.feature_name.clone(),
                    message: format!(
                        "BooleanSubtract '{}' cut nothing (|dV|={:.6} mm^3). Base bbox Z=[{:.1}, {:.1}]. Tool likely missed base body.",
                        snap.feature_name,
                        snap.volume_delta_mm3.abs(),
                        snap.bbox_min_mm[2],
                        snap.bbox_max_mm[2]
                    ),
                    suggested_fix: format!(
                        "Align tool Z center toward base Z midpoint ({:.1} mm).",
                        z_mid
                    ),
                });
            }

            // 2. ERR_CATASTROPHIC_OVERCUT
            if snap.op_kind == ConstructiveOpKind::BooleanSubtract
                && snap.volume_before_mm3 > 1e-3
                && (-snap.volume_delta_mm3) > 0.90 * snap.volume_before_mm3
            {
                issues.push(GeometryDiagnosticIssue {
                    code: "ERR_CATASTROPHIC_OVERCUT".into(),
                    severity: "ERROR".into(),
                    step_index: snap.step_index,
                    feature_name: snap.feature_name.clone(),
                    message: format!(
                        "BooleanSubtract '{}' removed >90% of base volume ({:.1} -> {:.1} mm^3).",
                        snap.feature_name, snap.volume_before_mm3, snap.volume_after_mm3
                    ),
                    suggested_fix: "Reduce tool cutter dimensions or check boolean direction.".into(),
                });
            }

            // 3. WARN_FILLET_DEGRADED
            if let Some(ref warn) = snap.healing_warning {
                issues.push(GeometryDiagnosticIssue {
                    code: "WARN_FILLET_DEGRADED".into(),
                    severity: "WARNING".into(),
                    step_index: snap.step_index,
                    feature_name: snap.feature_name.clone(),
                    message: format!(
                        "Fillet '{}' requested {:.2}mm but auto-degraded to {:.2}mm: {}",
                        snap.feature_name, warn.requested_value_mm, warn.fallback_value_mm, warn.reason
                    ),
                    suggested_fix: warn.suggested_code_patch.clone(),
                });
            }

            // 4. ERR_NON_MANIFOLD_OR_OPEN_SHELL
            if !snap.is_watertight {
                issues.push(GeometryDiagnosticIssue {
                    code: "ERR_NON_MANIFOLD_OR_OPEN_SHELL".into(),
                    severity: "ERROR".into(),
                    step_index: snap.step_index,
                    feature_name: snap.feature_name.clone(),
                    message: format!("Step '{}' produced a non-watertight open shell.", snap.feature_name),
                    suggested_fix: "Verify closed sketch profiles and non-tangent boolean overlaps.".into(),
                });
            }

            // 5. WARN_ZERO_AREA_SLIVER_FACE
            let slivers: Vec<u32> = snap
                .faces
                .iter()
                .filter(|f| f.area_mm2 < 0.01)
                .map(|f| f.face_id)
                .collect();
            if !slivers.is_empty() {
                issues.push(GeometryDiagnosticIssue {
                    code: "WARN_ZERO_AREA_SLIVER_FACE".into(),
                    severity: "WARNING".into(),
                    step_index: snap.step_index,
                    feature_name: snap.feature_name.clone(),
                    message: format!(
                        "Detected {} degenerate sliver face(s) (<0.01 mm^2): {:?}",
                        slivers.len(),
                        slivers
                    ),
                    suggested_fix: "Offset coplanar tool face by +0.05mm to avoid tangent sliver.".into(),
                });
            }
        }
        issues
    }
}
