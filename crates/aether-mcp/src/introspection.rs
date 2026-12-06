use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeConvexityTag, EdgeMetadataContract, FaceMetadataContract,
    SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_lang::ast::{Expr, ModuleAst};
use aether_lang::evaluator::{eval_expr_scalar, parameter_env};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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

/// The request behind one `fillet(...)` step, recovered from the parsed `.aether` source.
///
/// The audit judge of a fillet result needs the *request* (radius, selector) to compare against
/// what the kernel produced. The snapshot contract carries only the result, so the request is
/// recovered from the AST at evaluation time (`radius = <literal or @param expression>` is
/// evaluated on the module's declared parameter defaults) and passed to the auditor alongside the
/// timeline. A `None` entry for a Fillet snapshot means the request could not be recovered, which
/// the audit reports explicitly as unverifiable instead of assuming the result is healthy.
#[derive(Debug, Clone, PartialEq)]
pub struct FilletRequest {
    /// Requested fillet radius in mm (evaluator base unit).
    pub requested_radius_mm: f64,
    /// True only when the selector is exactly `edges(convex)`, i.e. the whole convex edge set, so
    /// the audit can prove the tangent-contact span against the input's faces.
    pub all_convex_edges: bool,
}

/// One auditable fillet-verification record. It is part of the payload so a "pass" can never hide
/// which checks actually ran, and a skipped check is visible instead of reading as healthy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilletCheckRecord {
    pub step_index: usize,
    pub feature_name: String,
    /// `verified` | `radius_verified_span_unchecked` | `error` | `unverifiable`
    pub status: String,
    pub requested_radius_mm: Option<f64>,
    /// Smallest measured blend radius of the faces this step produced, in mm.
    pub measured_radius_mm: Option<f64>,
    /// `pass` | `fail` | `not_checked` — measured blend == requested.
    pub radius_identity: String,
    /// `pass` | `infeasible` | `not_checked` — can the requested radius fit the input's faces?
    pub contact_span: String,
    pub detail: Option<String>,
}

/// Full audit result: the issues plus the explicit record of what was *not* judged as a part.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeometryAuditReport {
    pub issues: Vec<GeometryDiagnosticIssue>,
    /// Step indices whose solid is a constructive tool body rather than a manufactured part.
    pub tool_body_steps: Vec<usize>,
    /// Why those steps were not judged as part bodies (never an unstated empty audit).
    pub not_audited_as_part: Vec<NotAuditedBody>,
    /// Per-fillet verification record: the geometric evidence behind every fillet verdict.
    pub fillet_checks: Vec<FilletCheckRecord>,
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

/// Recover the request behind every `fillet(...)` step, aligned one-for-one with the snapshots.
///
/// The radius expression is evaluated on the module's declared `@param` defaults, so both
/// `radius = 2mm` and `radius = fillet_r` are recovered exactly as the evaluator would compute
/// them. Anything the audit cannot evaluate (an undefined reference, a malformed argument) yields
/// `None`, which the auditor reports as unverifiable.
pub fn classify_snapshot_fillet_requests(module: &ModuleAst, snapshot_count: usize) -> Vec<Option<FilletRequest>> {
    let env = parameter_env(module, &HashMap::new()).ok();
    let mut requests: Vec<Option<FilletRequest>> = Vec::with_capacity(snapshot_count);
    for pipeline in &module.features {
        for step in &pipeline.steps {
            let request = if step.op_name == "fillet" {
                env.as_ref().and_then(|env| {
                    let requested_radius_mm = step
                        .args
                        .iter()
                        .find(|arg| arg.name == "radius")
                        .and_then(|arg| eval_expr_scalar(&arg.value, env).ok())
                        .filter(|radius| radius.is_finite() && *radius > 0.0)?;
                    let all_convex_edges = step
                        .args
                        .iter()
                        .find(|arg| arg.name == "target")
                        .and_then(|arg| match &arg.value {
                            Expr::Selector(selector, _) => Some(selector_is_all_convex_edges(selector)),
                            _ => None,
                        })
                        .unwrap_or(false);
                    Some(FilletRequest {
                        requested_radius_mm,
                        all_convex_edges,
                    })
                })
            } else {
                None
            };
            requests.push(request);
        }
    }
    requests.resize(snapshot_count, None);
    requests
}

/// True when a selector resolves to *every convex edge* of the input (`edges(convex)`).
fn selector_is_all_convex_edges(selector: &SemanticSelectorContract) -> bool {
    selector.domain == TopologyDomain::Edges
        && matches!(
            &selector.predicate,
            SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex)
        )
}

/// Checks skipped for a construction tool body (see [`BodyRole`]).
const TOOL_BODY_SKIPPED_CHECKS: [&str; 1] = ["ERR_CATASTROPHIC_OVERCUT"];

/// Relative tolerance for the measured-blend-radius identity check. The analytic kernel annotates
/// the radius it actually built, so a legal fillet reproduces the request to floating-point noise;
/// the audited silent shrink (R6 -> R0.49, R20 -> R7.68) is orders of magnitude coarser.
const FILLET_RADIUS_REL_TOL: f64 = 1.0e-6;

/// Relative tolerance of the request-fit inequality (`contacts * radius <= face span`).
const FILLET_FIT_REL_TOL: f64 = 1.0e-9;

/// Bounding-box hint tolerance: a fillet that moves the box inward by more than this fraction of
/// the box diagonal gets a WARNING (never an ERROR: a bbox extreme can legitimately be a sharp
/// vertex that a legal fillet rounds off — see the audited triangular-extrusion case).
const FILLET_BBOX_HINT_REL_TOL: f64 = 1.0e-6;

/// Faces whose narrowest non-degenerate bbox extent is below this are not usable as span evidence.
const FILLET_MIN_FACE_SPAN_MM: f64 = 1.0e-4;

/// A convex edge whose exterior dihedral angle is within this many degrees of flat has no corner
/// to bevel; it is left out of the request-fit proof (the span formula is singular there).
const FILLET_FIT_FLAT_EDGE_SKIP_DEG: f64 = 15.0;

pub struct GeometryHealthAuditor;

impl GeometryHealthAuditor {
    pub fn audit_timeline(snapshots: &[ConstructiveStepSnapshot]) -> Vec<GeometryDiagnosticIssue> {
        Self::audit_timeline_with_context(snapshots, &[], &[]).issues
    }

    /// Audit the timeline, treating the steps flagged by `roles` as construction tool bodies.
    pub fn audit_timeline_with_roles(
        snapshots: &[ConstructiveStepSnapshot],
        roles: &[BodyRole],
    ) -> GeometryAuditReport {
        Self::audit_timeline_with_context(snapshots, roles, &[])
    }

    /// Audit the timeline with full context.
    ///
    /// * `roles` classifies each snapshot as a manufactured part or a constructive tool body;
    /// * `fillet_requests` carries the requested radius/selector of each `fillet(...)` step, so a
    ///   Fillet result can be judged against the request instead of trusted.
    ///
    /// Tool bodies are still checked for topology defects (watertightness, slivers, degraded
    /// warnings); only the part-level volume heuristics are skipped and recorded in
    /// [`GeometryAuditReport::not_audited_as_part`], so an empty issue list never hides the fact
    /// that a body was excluded from part judgement. A Fillet step that cannot be verified is
    /// reported as `UNKNOWN_FILLET_UNVERIFIED` — never silently treated as healthy.
    pub fn audit_timeline_with_context(
        snapshots: &[ConstructiveStepSnapshot],
        roles: &[BodyRole],
        fillet_requests: &[Option<FilletRequest>],
    ) -> GeometryAuditReport {
        let mut issues = Vec::new();
        let mut tool_body_steps = Vec::new();
        let mut not_audited_as_part = Vec::new();
        let mut fillet_checks = Vec::new();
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

            // 6. Fillet-request verification (geometric evidence, register S12/S09).
            if !skipped_checks.contains(&"ERR_FILLET_RADIUS_INFEASIBLE") {
                if let Some(outcome) =
                    fillet_step_audit(snapshots, index, fillet_requests.get(index).and_then(|r| r.as_ref()))
                {
                    fillet_checks.push(outcome.record);
                    issues.extend(outcome.issues);
                }
            }
        }
        GeometryAuditReport {
            issues,
            tool_body_steps,
            not_audited_as_part,
            fillet_checks,
        }
    }
}

struct FilletStepOutcome {
    record: FilletCheckRecord,
    issues: Vec<GeometryDiagnosticIssue>,
}

/// Audit one Fillet snapshot against its recovered request and input geometry.
///
/// Evidence used (all measured from the timeline, never trusted from the feature call):
/// * **radius identity** — the blend cylinders this step produced must match the requested radius;
///   a silently shrunk blend (R6 -> R0.49, R20 -> R7.68) is an ERROR;
/// * **request fit** — when the selector is provably the whole convex edge set, a tangent contact
///   of `r` sits `r` mm from the beveled edge on each adjacent face, so a face carrying two
///   selected edges needs `2r <= span`. This is the geometric proof that a radius does not fit
///   (the R40 plate / R20 cube class) and it is computed from the *input* faces, so it does not
///   depend on the broken result;
/// * **bbox shift** — a WARNING-only hint (never an ERROR): legal fillets on bodies whose bbox
///   extreme is a sharp vertex (any polygon extrusion) legitimately move the box inward.
///
/// When the request or the input cannot be recovered the step is reported as
/// `UNKNOWN_FILLET_UNVERIFIED`, never as a silent pass.
fn fillet_step_audit(
    snapshots: &[ConstructiveStepSnapshot],
    index: usize,
    request: Option<&FilletRequest>,
) -> Option<FilletStepOutcome> {
    let snap = snapshots.get(index)?;
    if snap.op_kind != ConstructiveOpKind::Fillet {
        return None;
    }
    let mut issues = Vec::new();
    let mut record = FilletCheckRecord {
        step_index: snap.step_index,
        feature_name: snap.feature_name.clone(),
        status: "unverifiable".to_string(),
        requested_radius_mm: request.map(|request| request.requested_radius_mm),
        measured_radius_mm: None,
        radius_identity: "not_checked".to_string(),
        contact_span: "not_checked".to_string(),
        detail: None,
    };

    // Identify the step's real input: the immediately preceding snapshot, verified by the volume
    // hand-off. Anything else is not provably this fillet's input.
    let base = index
        .checked_sub(1)
        .and_then(|previous| snapshots.get(previous))
        .filter(|base| {
            let tolerance = 1.0e-6 * base.volume_after_mm3.abs().max(1.0);
            (base.volume_after_mm3 - snap.volume_before_mm3).abs() <= tolerance
        });

    // Bbox hint (WARNING only): independent of the request and always reported when measurable.
    if let Some(base) = base {
        if let Some(warning) = fillet_bbox_warning(base, snap) {
            issues.push(warning);
        }
    }

    let (Some(request), Some(base)) = (request, base) else {
        let reason = if request.is_none() {
            "the requested radius/selector of this fillet could not be recovered from the .aether source, so \
             the produced radius cannot be compared with the request"
        } else {
            "the previous timeline snapshot is not this fillet's input (volume hand-off mismatch), so the \
             blend radius and the request fit cannot be verified"
        };
        record.detail = Some(reason.to_string());
        issues.push(GeometryDiagnosticIssue {
            code: "UNKNOWN_FILLET_UNVERIFIED".into(),
            severity: "UNKNOWN".into(),
            step_index: snap.step_index,
            feature_name: snap.feature_name.clone(),
            message: format!("Fillet '{}' could not be verified: {reason}.", snap.feature_name),
            suggested_fix: "Call `aether_apply_code_patch` with the model source so the audit receives the \
                            requested radius; a fillet that cannot be checked is reported as unknown, not as \
                            healthy."
                .into(),
        });
        return Some(FilletStepOutcome { record, issues });
    };

    let requested = request.requested_radius_mm;
    let measured = new_blend_radii(base, snap);
    let Some(measured) = measured else {
        record.detail = Some("the result exposes no face metadata, so the produced blend cannot be measured".into());
        issues.push(unverified_issue(
            snap,
            "the result exposes no face metadata, so the produced blend radius cannot be measured",
        ));
        return Some(FilletStepOutcome { record, issues });
    };
    if measured.is_empty() {
        record.detail =
            Some("the result exposes no new cylindrical blend face, so the produced radius cannot be measured".into());
        issues.push(unverified_issue(
            snap,
            "the result exposes no new cylindrical blend face, so the produced radius cannot be measured",
        ));
        return Some(FilletStepOutcome { record, issues });
    }
    let smallest = measured.iter().copied().fold(f64::INFINITY, f64::min);
    record.measured_radius_mm = Some(smallest);

    // (a) measured blend radius == requested radius.
    let radius_tolerance = FILLET_RADIUS_REL_TOL * requested.abs().max(1.0) + 1e-12;
    if measured.iter().any(|radius| *radius < requested - radius_tolerance) {
        record.radius_identity = "fail".to_string();
        record.status = "error".to_string();
        let ratio = if requested > 0.0 {
            smallest / requested
        } else {
            f64::NAN
        };
        issues.push(GeometryDiagnosticIssue {
            code: "ERR_FILLET_RADIUS_NOT_BUILT".into(),
            severity: "ERROR".into(),
            step_index: snap.step_index,
            feature_name: snap.feature_name.clone(),
            message: format!(
                "Fillet '{}' requested {:.3} mm but the result's blend radius is only {:.3} mm ({:.1}% of the \
                 request); the engine reduced the radius, which the audit refuses to report as a successful \
                 fillet (register S09/S12).",
                snap.feature_name,
                requested,
                smallest,
                ratio * 100.0
            ),
            suggested_fix: format!(
                "Reduce the radius to what the geometry supports and rebuild; the produced body is not the \
                 requested fillet ({:.3} mm measured against {:.3} mm requested).",
                smallest, requested
            ),
        });
        return Some(FilletStepOutcome { record, issues });
    }
    record.radius_identity = "pass".to_string();

    // (b) the request must fit the input geometry (provable only for the whole convex edge set).
    if !request.all_convex_edges {
        record.contact_span = "not_checked".to_string();
        record.status = "radius_verified_span_unchecked".to_string();
        record.detail = Some(
            "the selector is not exactly `edges(convex)`, so the tangent-contact span of the request cannot be \
             proven against the input faces; the radius identity was verified"
                .into(),
        );
        return Some(FilletStepOutcome { record, issues });
    }
    match fillet_request_fit_violation(base, requested) {
        Some(violation) => {
            record.contact_span = "infeasible".to_string();
            record.status = "error".to_string();
            issues.push(GeometryDiagnosticIssue {
                code: "ERR_FILLET_RADIUS_INFEASIBLE".into(),
                severity: "ERROR".into(),
                step_index: snap.step_index,
                feature_name: snap.feature_name.clone(),
                message: format!(
                    "Fillet '{}' requested {:.3} mm, which cannot fit the input: face #{} is only {:.3} mm across \
                     and carries {} selected edge(s), so the feature needs {:.3} mm of tangent contact there. \
                     Executing it anyway produces a body of {:?} -> {:?} mm^3 while reporting success (the \
                     audited R40 silent shrink; register S09/S12).",
                    snap.feature_name,
                    requested,
                    violation.face_id,
                    violation.face_span_mm,
                    violation.selected_edges_on_face,
                    violation.needed_mm,
                    snap.volume_before_mm3,
                    snap.volume_after_mm3
                ),
                suggested_fix: format!(
                    "Request at most {:.3} mm, split the selection with axis/sphere filters, or thicken the part; \
                     the same radius on a wider face is accepted.",
                    violation.face_span_mm / violation.contacts
                ),
            });
        }
        None => {
            record.contact_span = "pass".to_string();
            record.status = "verified".to_string();
        }
    }
    Some(FilletStepOutcome { record, issues })
}

fn unverified_issue(snap: &ConstructiveStepSnapshot, reason: &str) -> GeometryDiagnosticIssue {
    GeometryDiagnosticIssue {
        code: "UNKNOWN_FILLET_UNVERIFIED".into(),
        severity: "UNKNOWN".into(),
        step_index: snap.step_index,
        feature_name: snap.feature_name.clone(),
        message: format!("Fillet '{}' could not be verified: {reason}.", snap.feature_name),
        suggested_fix: "A fillet that cannot be checked is reported as unknown, not as healthy; re-evaluate the \
                        model through `aether_apply_code_patch` so the request is available, or inspect the \
                        blend radius manually."
            .into(),
    }
}

/// Blend radii of the cylinders this step *added* to the input.
///
/// Count-based novelty: a radius counts as new when the result has more faces with that radius than
/// the input had. This also detects a second fillet of the same radius (the face count grows), and
/// it needs no face-id stability across booleans. Returns `None` when the result carries no face
/// metadata at all (nothing measurable).
fn new_blend_radii(base: &ConstructiveStepSnapshot, result: &ConstructiveStepSnapshot) -> Option<Vec<f64>> {
    if result.faces.is_empty() {
        return None;
    }
    let mut base_radii: Vec<f64> = base
        .faces
        .iter()
        .filter_map(|face| face.cylinder_radius_mm)
        .filter(|radius| radius.is_finite() && *radius > 0.0)
        .collect();
    let mut new_radii = Vec::new();
    for face in &result.faces {
        let Some(radius) = face
            .cylinder_radius_mm
            .filter(|radius| radius.is_finite() && *radius > 0.0)
        else {
            continue;
        };
        // Analytic blend faces carry the producing feature tag; OCCT reports no provenance and is
        // accepted as a candidate (radii that existed on the input were already de-duplicated).
        if !face.provenance_feature.is_empty() && face.provenance_feature != result.feature_name {
            continue;
        }
        let matched = base_radii
            .iter()
            .position(|base_radius| (base_radius - radius).abs() <= FILLET_RADIUS_REL_TOL * base_radius.abs().max(1.0));
        match matched {
            Some(position) => {
                base_radii.swap_remove(position);
            }
            None => new_radii.push(radius),
        }
    }
    new_radii.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    new_radii.dedup_by(|a, b| (*a - *b).abs() <= FILLET_RADIUS_REL_TOL * a.abs().max(1.0));
    Some(new_radii)
}

struct FitViolation {
    face_id: u32,
    face_span_mm: f64,
    selected_edges_on_face: usize,
    contacts: f64,
    needed_mm: f64,
}

/// Prove whether `radius` can fit the input when every convex edge is selected.
///
/// A rolling-ball fillet of radius `r` is tangent to both adjacent faces, i.e. its contact sits `r`
/// mm from the edge on each face; a face that carries two selected edges must therefore span at
/// least `2r`. This is a property of the *input* and is backend independent. It is evaluated only
/// for the `edges(convex)` selector, where the selected set is exactly the convex edge set.
fn fillet_request_fit_violation(base: &ConstructiveStepSnapshot, radius: f64) -> Option<FitViolation> {
    let selected: Vec<&EdgeMetadataContract> = base
        .edges
        .iter()
        .filter(|edge| edge.convexity == EdgeConvexityTag::Convex)
        .filter(|edge| (edge.dihedral_angle_deg - 180.0).abs() >= FILLET_FIT_FLAT_EDGE_SKIP_DEG)
        .collect();
    if selected.is_empty() {
        return None;
    }
    let mut per_face: HashMap<u32, usize> = HashMap::new();
    for edge in &selected {
        for face_id in &edge.adjacent_face_ids {
            *per_face.entry(*face_id).or_insert(0) += 1;
        }
    }
    let mut worst: Option<FitViolation> = None;
    for (face_id, count) in per_face {
        let Some(face) = base.faces.iter().find(|face| face.face_id == face_id) else {
            continue;
        };
        let Some(span) = face_min_span(face) else {
            continue;
        };
        let contacts = if count >= 2 { 2.0 } else { 1.0 };
        let needed = contacts * radius;
        if needed > span * (1.0 + FILLET_FIT_REL_TOL) + 1e-12 {
            let violation = FitViolation {
                face_id,
                face_span_mm: span,
                selected_edges_on_face: count,
                contacts,
                needed_mm: needed,
            };
            let replace = match &worst {
                Some(current) => needed - span > current.needed_mm - current.face_span_mm,
                None => true,
            };
            if replace {
                worst = Some(violation);
            }
        }
    }
    worst
}

/// Narrowest non-degenerate extent of a face's bounding box, in mm.
fn face_min_span(face: &FaceMetadataContract) -> Option<f64> {
    let mut min = f64::INFINITY;
    for axis in 0..3 {
        let extent = (face.bbox_max_mm[axis] - face.bbox_min_mm[axis]).abs();
        if extent > FILLET_MIN_FACE_SPAN_MM {
            min = min.min(extent);
        }
    }
    min.is_finite().then_some(min)
}

/// WARNING-only hint: the fillet moved the solid's bounding box inward.
///
/// This is *not* a correctness proof in either direction: a legal fillet rounds off sharp vertices,
/// which legitimately moves a polygon-extrusion bbox inward, while a broken body can also keep its
/// box. It is reported as a hint because it is cheap evidence worth a look, and the ERROR verdicts
/// come from the geometric checks above.
fn fillet_bbox_warning(
    base: &ConstructiveStepSnapshot,
    snap: &ConstructiveStepSnapshot,
) -> Option<GeometryDiagnosticIssue> {
    let diagonal = {
        let dx = base.bbox_max_mm[0] - base.bbox_min_mm[0];
        let dy = base.bbox_max_mm[1] - base.bbox_min_mm[1];
        let dz = base.bbox_max_mm[2] - base.bbox_min_mm[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    let tolerance = FILLET_BBOX_HINT_REL_TOL * diagonal.max(1.0);
    let axis_names = ["X", "Y", "Z"];
    let mut shrunk: Vec<(usize, f64)> = Vec::new();
    for axis in 0..3 {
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
    Some(GeometryDiagnosticIssue {
        code: "WARN_FILLET_BBOX_SHRINK".into(),
        severity: "WARNING".into(),
        step_index: snap.step_index,
        feature_name: snap.feature_name.clone(),
        message: format!(
            "Fillet '{}' moved the solid's bounding box inward by {}. This is a hint only, not an error: a legal \
             fillet that rounds a sharp vertex legitimately moves the box (the audited triangular extrusion does), \
             so no verdict is derived from it; the geometric request checks decide correctness.",
            snap.feature_name, shrink_text
        ),
        suggested_fix: "No action required if the fillet is legal; inspect the request checks (`ERR_FILLET_*`) \
                        and the fillet_checks record."
            .into(),
    })
}
