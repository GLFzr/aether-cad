use aether_contracts::{ConstructiveOpKind, ConstructiveStepSnapshot};
use aether_lang::ast::{Expr, ModuleAst};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometryDiagnosticIssue {
    pub code: String,
    pub severity: String,
    pub step_index: usize,
    pub feature_name: String,
    pub message: String,
    pub suggested_fix: String,
}

/// What role the solid emitted by one constructive step plays in the evaluated module.
///
/// The distinction matters for honesty: the volume-removal heuristics below judge a
/// *manufactured part*. A solid that exists only so that a later boolean can use it as
/// `tool = ...` (the audited ring-shaped gasket-groove cutter, or a drafted cavity) is
/// *supposed* to be gutted by its own construction boolean — flagging that as a catastrophic
/// overcut is a false positive, and silently auditing it as a part would be a false "healthy".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BodyRole {
    /// The final pipeline's body, or any body that feeds it through `base = ...`.
    #[default]
    PartBody,
    /// An auxiliary solid built only to be consumed as the `tool` of a boolean operation.
    ConstructionToolBody,
}

impl BodyRole {
    pub fn is_construction_tool(self) -> bool {
        matches!(self, Self::ConstructionToolBody)
    }

    /// Stable machine-readable role tag used in tool payloads.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PartBody => "part_body",
            Self::ConstructionToolBody => "construction_tool_body",
        }
    }
}

/// A body the audit deliberately did **not** judge with part-level volume heuristics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotAuditedBody {
    pub step_index: usize,
    pub feature_name: String,
    pub role: String,
    pub reason: String,
    pub skipped_checks: Vec<String>,
}

/// Full audit result: the issues plus the explicit record of what was *not* judged as a part.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeometryAuditReport {
    pub issues: Vec<GeometryDiagnosticIssue>,
    /// Step indices whose solid is a constructive tool body rather than a manufactured part.
    pub tool_body_steps: Vec<usize>,
    /// Why those steps were not judged as part bodies (never an unstated empty audit).
    pub not_audited_as_part: Vec<NotAuditedBody>,
}

/// Classify each emitted snapshot's body role from the parsed module.
///
/// The evaluator emits exactly one snapshot per pipeline step, in declaration order, so the
/// pipeline roles expand to snapshot roles one-for-one. A pipeline is a construction tool body
/// when its emitted solid is referenced by a `tool = ...` argument somewhere, is never referenced
/// by a `base = ...` / `target = ...` argument, and is not the module's final pipeline (the
/// deliverable). Everything else keeps the [`BodyRole::PartBody`] default, so calls that cannot
/// provide roles behave exactly as before.
pub fn classify_snapshot_body_roles(module: &ModuleAst, snapshot_count: usize) -> Vec<BodyRole> {
    let mut tool_refs: HashSet<&str> = HashSet::new();
    let mut base_refs: HashSet<&str> = HashSet::new();
    for pipeline in &module.features {
        for step in &pipeline.steps {
            for arg in &step.args {
                let Expr::Ident(name, _) = &arg.value else {
                    continue;
                };
                match arg.name.as_str() {
                    "tool" => {
                        tool_refs.insert(name.as_str());
                    }
                    "base" | "target" => {
                        base_refs.insert(name.as_str());
                    }
                    _ => {}
                }
            }
        }
    }
    let final_pipeline = module.features.len().checked_sub(1);
    let mut roles = Vec::with_capacity(snapshot_count);
    for (index, pipeline) in module.features.iter().enumerate() {
        let var = pipeline.var_name.as_str();
        let is_tool_body = Some(index) != final_pipeline && tool_refs.contains(var) && !base_refs.contains(var);
        let role = if is_tool_body {
            BodyRole::ConstructionToolBody
        } else {
            BodyRole::PartBody
        };
        for _ in 0..pipeline.steps.len() {
            roles.push(role);
        }
    }
    // A caller that hands in a different snapshot count keeps the legacy "audit as a part"
    // interpretation for the steps the module does not describe instead of silently dropping them.
    roles.resize(snapshot_count, BodyRole::PartBody);
    roles
}

/// Relative tolerance for the bounding-box invariant of a convex fillet: the box must not move.
const FILLET_BBOX_TOLERANCE_RELATIVE: f64 = 1.0e-6;

/// Checks skipped for a construction tool body (see [`BodyRole`]).
const TOOL_BODY_SKIPPED_CHECKS: [&str; 1] = ["ERR_CATASTROPHIC_OVERCUT"];

pub struct GeometryHealthAuditor;

impl GeometryHealthAuditor {
    pub fn audit_timeline(snapshots: &[ConstructiveStepSnapshot]) -> Vec<GeometryDiagnosticIssue> {
        Self::audit_timeline_with_roles(snapshots, &[]).issues
    }

    /// Audit the timeline, treating the steps flagged by `roles` as construction tool bodies.
    ///
    /// Tool bodies are still checked for topology defects (watertightness, slivers, degraded
    /// warnings); only the part-level volume heuristics are skipped and recorded in
    /// [`GeometryAuditReport::not_audited_as_part`], so an empty issue list never hides the fact
    /// that a body was excluded from part judgement.
    pub fn audit_timeline_with_roles(
        snapshots: &[ConstructiveStepSnapshot],
        roles: &[BodyRole],
    ) -> GeometryAuditReport {
        let mut issues = Vec::new();
        let mut tool_body_steps = Vec::new();
        let mut not_audited_as_part = Vec::new();
        for (index, snap) in snapshots.iter().enumerate() {
            let role = roles.get(index).copied().unwrap_or_default();
            let skipped_checks: &[&str] = if role.is_construction_tool() {
                &TOOL_BODY_SKIPPED_CHECKS
            } else {
                &[]
            };
            if role.is_construction_tool() {
                tool_body_steps.push(snap.step_index);
                not_audited_as_part.push(NotAuditedBody {
                    step_index: snap.step_index,
                    feature_name: snap.feature_name.clone(),
                    role: role.as_str().to_string(),
                    reason: format!(
                        "step '{}' emits a construction tool body: the solid is consumed as the `tool` of a \
                         boolean and is never a manufactured part, so volume-removal heuristics would be false \
                         positives (register S12)",
                        snap.feature_name
                    ),
                    skipped_checks: skipped_checks.iter().map(|code| (*code).to_string()).collect(),
                });
            }

            // 1. ERR_NO_OP_BOOLEAN
            if snap.op_kind == ConstructiveOpKind::BooleanSubtract && snap.volume_delta_mm3.abs() < 1e-3 {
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
            if !skipped_checks.contains(&"ERR_CATASTROPHIC_OVERCUT")
                && snap.op_kind == ConstructiveOpKind::BooleanSubtract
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

            // 6. ERR_FILLET_BBOX_SHRINK (register S12: the audit was blind to the broken R40 body)
            //
            // A rolling-ball fillet is tangent to the faces it trims, so every original extreme
            // face still reaches its plane: an inward-only fillet **cannot pull the bounding box
            // inward**. If it does, the bevel builder consumed material beyond the fillet's reach —
            // exactly the audited `fillet(radius = 40mm)` on a 50mm-thick box, which reported
            // success, `is_watertight = true` and 0 issues while the body lost 52.2% of its volume.
            if !skipped_checks.contains(&"ERR_FILLET_BBOX_SHRINK") {
                if let Some(issue) = fillet_bbox_shrink_issue(snapshots, index) {
                    issues.push(issue);
                }
            }
        }
        GeometryAuditReport {
            issues,
            tool_body_steps,
            not_audited_as_part,
        }
    }
}

/// Build the `ERR_FILLET_BBOX_SHRINK` issue for `snapshots[index]`, when the step is a fillet and
/// its input solid (the previous step, verified by the volume hand-off) lost bounding-box extent.
fn fillet_bbox_shrink_issue(snapshots: &[ConstructiveStepSnapshot], index: usize) -> Option<GeometryDiagnosticIssue> {
    let snap = snapshots.get(index)?;
    if snap.op_kind != ConstructiveOpKind::Fillet {
        return None;
    }
    let base = snapshots.get(index.checked_sub(1)?)?;
    // Only compare against the step's real input. A >= 1e-6 relative mismatch means the previous
    // snapshot is not the solid this fillet was applied to (e.g. a manually assembled timeline), so
    // the invariant is reported as unverifiable instead of guessed.
    let handoff_tolerance = 1.0e-6 * base.volume_after_mm3.abs().max(1.0);
    if (base.volume_after_mm3 - snap.volume_before_mm3).abs() > handoff_tolerance {
        return None;
    }
    let diagonal = {
        let dx = base.bbox_max_mm[0] - base.bbox_min_mm[0];
        let dy = base.bbox_max_mm[1] - base.bbox_min_mm[1];
        let dz = base.bbox_max_mm[2] - base.bbox_min_mm[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    let tolerance = FILLET_BBOX_TOLERANCE_RELATIVE * diagonal.max(1.0);
    let axis_names = ["X", "Y", "Z"];
    let mut shrunk: Vec<(usize, f64)> = Vec::new();
    for axis in 0..3 {
        // The result's min above the base's min, or its max below the base's max, means the
        // extreme face at that side moved inward.
        let low = snap.bbox_min_mm[axis] - base.bbox_min_mm[axis];
        let high = base.bbox_max_mm[axis] - snap.bbox_max_mm[axis];
        let worst = low.max(high);
        if worst > tolerance {
            shrunk.push((axis, worst));
        }
    }
    if shrunk.is_empty() {
        return None;
    }
    let shrink_text = shrunk
        .iter()
        .map(|(axis, amount)| format!("{:.4} mm on {}", amount, axis_names[*axis]))
        .collect::<Vec<_>>()
        .join(", ");
    let removed = (snap.volume_before_mm3 - snap.volume_after_mm3).max(0.0);
    let removed_percent = if snap.volume_before_mm3.abs() > 1e-9 {
        100.0 * removed / snap.volume_before_mm3
    } else {
        0.0
    };
    let blend_radius = snap
        .faces
        .iter()
        .filter(|f| f.provenance_feature == snap.feature_name)
        .filter_map(|f| f.cylinder_radius_mm)
        .filter(|r| r.is_finite() && *r > 0.0)
        .fold(0.0_f64, f64::max);
    let radius_text = if blend_radius > 0.0 {
        format!("reported blend radius {:.3} mm", blend_radius)
    } else {
        "no measurable blend radius".to_string()
    };
    Some(GeometryDiagnosticIssue {
        code: "ERR_FILLET_BBOX_SHRINK".into(),
        severity: "ERROR".into(),
        step_index: snap.step_index,
        feature_name: snap.feature_name.clone(),
        message: format!(
            "Fillet '{}' pulled the solid's bounding box inward by {} (base [{:.4}, {:.4}, {:.4}]..[{:.4}, {:.4}, {:.4}]). A rolling-ball fillet is tangent to the faces it trims, so a valid fillet cannot shrink an extreme face; the requested radius does not fit the body ({}; volume {:.1} -> {:.1} mm^3, -{:.1}%).",
            snap.feature_name,
            shrink_text,
            base.bbox_min_mm[0],
            base.bbox_min_mm[1],
            base.bbox_min_mm[2],
            base.bbox_max_mm[0],
            base.bbox_max_mm[1],
            base.bbox_max_mm[2],
            radius_text,
            snap.volume_before_mm3,
            snap.volume_after_mm3,
            removed_percent
        ),
        suggested_fix: format!(
            "Reduce the fillet radius or split the selection: the audited engine silently cut the body instead of \
             refusing (register S09/S12). Inspect `edges(convex)` against the body's wall thickness before retrying \
             ({}).",
            radius_text
        ),
    })
}
