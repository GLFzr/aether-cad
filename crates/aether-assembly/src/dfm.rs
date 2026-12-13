use aether_contracts::{ConstructiveStepSnapshot, EdgeConvexityTag, FaceMetadataContract, SurfaceTypeTag};
use aether_lang::tolerance::{ParameterTolerance, ToleranceDimension};
use serde::{Deserialize, Serialize};

/// Maximum drillable depth-to-diameter ratio for a straight 3-axis bore before
/// chip evacuation and drill wander become a problem.
const MAX_BORE_ASPECT_RATIO: f64 = 6.0;

/// Minimum recommended wall between a machined bore and the nearest parallel
/// outer face.
const MIN_WALL_THICKNESS_MM: f64 = 1.5;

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

/// What kind of body a DFM audit is pointed at.
///
/// DFM judges bodies that are **manufactured**. A solid that is built only so that a later boolean
/// can consume it as `tool = ...` — the ring-shaped gasket-groove cutter is the audited example —
/// is never manufactured, so reporting its sharp concave corners or its "undercuts" is a false
/// positive. The role is decided by the caller that owns the feature DAG; this module refuses
/// explicitly instead of inventing a verdict (and never returns an empty list as "healthy").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DfmBodyRole {
    /// A deliverable part: the full DFM rule set applies.
    #[default]
    ManufacturedPart,
    /// An auxiliary construction solid consumed as a boolean tool, not a manufactured part.
    ConstructionToolBody,
}

impl DfmBodyRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ManufacturedPart => "manufactured_part",
            Self::ConstructionToolBody => "construction_tool_body",
        }
    }
}

/// What tolerance band a manufacturing process can hold **without special measures**.
///
/// The numbers are the documented defaults of the audit (they are policy, not physics): a normal
/// 3-axis CNC shop holds a `0.1 mm` band on a milled feature, gets expensive below `0.1 mm` and
/// needs grinding/EDM/honing + full inspection below `0.02 mm`; injection moulding is coarser
/// (`0.2 mm` normal, `0.05 mm` special). They are revisited in `REPORT.md` of WP-I2 rather than
/// being hidden inside a message string.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ToleranceCapability {
    pub process: &'static str,
    /// A band narrower than this needs a precision finishing operation (cost +, still feasible).
    pub warning_below_band_mm: f64,
    /// A band narrower than this is outside the process's normal capability: grinding / EDM /
    /// honing and 100 % inspection, or loosen the tolerance.
    pub error_below_band_mm: f64,
}

/// Documented tolerance capability of a manufacturing process (see [`ToleranceCapability`]).
pub fn tolerance_capability(process: ManufacturingProcess) -> ToleranceCapability {
    match process {
        ManufacturingProcess::Cnc3Axis => ToleranceCapability {
            process: "Cnc3Axis",
            warning_below_band_mm: 0.1,
            error_below_band_mm: 0.02,
        },
        ManufacturingProcess::InjectionMolding { .. } => ToleranceCapability {
            process: "InjectionMolding",
            warning_below_band_mm: 0.2,
            error_below_band_mm: 0.05,
        },
    }
}

impl DfmAuditor {
    /// Audit one snapshot as a manufactured part (the historical, unchanged behaviour).
    pub fn audit_snapshot(snap: &ConstructiveStepSnapshot, process: ManufacturingProcess) -> Vec<DfmViolation> {
        Self::audit_part_snapshot(snap, process)
    }

    /// Role-aware entry point.
    ///
    /// Returns `Err` naming the body and the reason when it is a construction tool body: a DFM
    /// verdict for such a body would be a false positive (register S12). It never answers "no
    /// violations" for a body it did not audit.
    pub fn audit_snapshot_for_role(
        snap: &ConstructiveStepSnapshot,
        process: ManufacturingProcess,
        role: DfmBodyRole,
    ) -> Result<Vec<DfmViolation>, String> {
        match role {
            DfmBodyRole::ManufacturedPart => Ok(Self::audit_part_snapshot(snap, process)),
            DfmBodyRole::ConstructionToolBody => Err(format!(
                "the evaluated body '{}' (step {}) is a construction tool body, not a manufactured part: it \
                 exists only to be consumed as the `tool` of a boolean operation (e.g. the ring-shaped \
                 gasket-groove cutter), so a manufacturability verdict on it would be a false positive \
                 (register S12). Select the final part step before asking for a DFM audit.",
                snap.feature_name, snap.step_index
            )),
        }
    }

    /// WP-I2 / M09 / R56 — the **tolerance half of DFM**: is the declared tolerance band
    /// manufacturable by this process without an unstated special operation?
    ///
    /// This is what makes tolerance a first-class citizen instead of metadata (register M09: "±0.02
    /// only metadata, does not participate in any analysis"). Only *linear* tolerances are judged
    /// here; an angular tolerance is a different process question and stays in the inspection plan.
    ///
    /// * a parameter **without** a tolerance produces no finding;
    /// * a band narrower than [`ToleranceCapability::warning_below_band_mm`] produces
    ///   `DFM-TOL-001` (WARNING: precision finishing / cost);
    /// * a band narrower than [`ToleranceCapability::error_below_band_mm`] produces `DFM-TOL-002`
    ///   (ERROR: outside normal process capability, needs grinding/EDM/honing + 100 % inspection).
    ///
    /// The message names the parameter, the band and the capability so the finding is checkable
    /// without re-deriving the thresholds.
    pub fn audit_tolerance_feasibility(
        tolerances: &[ParameterTolerance],
        process: ManufacturingProcess,
    ) -> Vec<DfmViolation> {
        let capability = tolerance_capability(process);
        let mut violations = Vec::new();
        for tolerance in tolerances {
            if tolerance.dimension != ToleranceDimension::Linear {
                continue;
            }
            let Some(band_mm) = tolerance.band_width_mm() else {
                continue;
            };
            if !(band_mm.is_finite() && band_mm >= 0.0) {
                // A non-finite/non-positive band cannot reach this point through the validated
                // tolerance model; if a caller hand-builds one, report it instead of guessing.
                violations.push(DfmViolation {
                    code: "DFM-TOL-000".into(),
                    severity: "ERROR".into(),
                    message: format!(
                        "Tolerance '{}' has a non-physical band width ({band_mm} mm); a \
                         manufacturability verdict cannot be derived from it.",
                        tolerance.name
                    ),
                    affected_ids: vec![],
                    auto_fix_dsl_snippet: format!(
                        "// Fix the `@param` tolerance of '{}' (finite deviations, upper >= lower)",
                        tolerance.name
                    ),
                });
                continue;
            }
            if band_mm >= capability.warning_below_band_mm {
                continue;
            }
            let narrow = band_mm < capability.error_below_band_mm;
            let (code, severity, requirement) = if narrow {
                (
                    "DFM-TOL-002",
                    "ERROR",
                    format!(
                        "needs grinding / EDM / honing and 100 % inspection: the band is narrower than \
                         the {} normal capability of {:.3} mm",
                        capability.process, capability.error_below_band_mm
                    ),
                )
            } else {
                (
                    "DFM-TOL-001",
                    "WARNING",
                    format!(
                        "needs a precision finishing pass and a capability study: the band is narrower \
                         than the {} normal capability of {:.3} mm",
                        capability.process, capability.warning_below_band_mm
                    ),
                )
            };
            violations.push(DfmViolation {
                code: code.into(),
                severity: severity.into(),
                message: format!(
                    "Parameter '{}' carries {} {:?} (band {:.4} mm): {}.",
                    tolerance.name,
                    tolerance.format_deviations(),
                    tolerance.unit,
                    band_mm,
                    requirement
                ),
                affected_ids: vec![],
                auto_fix_dsl_snippet: format!(
                    "// Widen the tolerance of '{}' above {:.3} mm band to stay inside normal {} \
                     capability, or route the feature through the special process named in the message",
                    tolerance.name, capability.warning_below_band_mm, capability.process
                ),
            });
        }
        violations
    }

    /// Full part DFM audit: the geometric rules **plus** the tolerance feasibility rules.
    ///
    /// A construction tool body keeps its explicit refusal (the role check runs first), so a
    /// tolerance finding can never be the "only" output for a body that was not audited as a part.
    pub fn audit_part_with_tolerances(
        snap: &ConstructiveStepSnapshot,
        process: ManufacturingProcess,
        role: DfmBodyRole,
        tolerances: &[ParameterTolerance],
    ) -> Result<Vec<DfmViolation>, String> {
        let mut violations = Self::audit_snapshot_for_role(snap, process, role)?;
        violations.extend(Self::audit_tolerance_feasibility(tolerances, process));
        Ok(violations)
    }

    fn audit_part_snapshot(snap: &ConstructiveStepSnapshot, process: ManufacturingProcess) -> Vec<DfmViolation> {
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

                // DFM-CNC-002: Deep narrow pocket / hole aspect ratio > 6:1.
                // The depth is measured along the bore's ACTUAL axis (inferred from
                // the cylinder bbox + representative normal); using the raw bbox Z
                // extent missed every bore that was not drilled along Z.
                for f in &snap.faces {
                    if f.surface_kind == SurfaceTypeTag::Cylinder && f.is_inner_cavity {
                        if let Some(r) = f.cylinder_radius_mm {
                            let axis = cylinder_axis_index(f);
                            let depth = (f.bbox_max_mm[axis] - f.bbox_min_mm[axis]).abs();
                            let diam = (r * 2.0).max(0.1);
                            if depth / diam > MAX_BORE_ASPECT_RATIO {
                                violations.push(DfmViolation {
                                    code: "DFM-CNC-002".into(),
                                    severity: "WARNING".into(),
                                    message: format!(
                                        "Deep bore face #{} has aspect ratio {:.1}:1 (> {:.0}:1) along {}.",
                                        f.face_id,
                                        depth / diam,
                                        MAX_BORE_ASPECT_RATIO,
                                        ["X", "Y", "Z"][axis]
                                    ),
                                    affected_ids: vec![f.face_id],
                                    auto_fix_dsl_snippet: format!(
                                        "// Consider increasing bore diameter above {:.1}mm or stepping drill",
                                        depth / MAX_BORE_ASPECT_RATIO
                                    ),
                                });
                            }
                        }
                    }
                }

                // DFM-CNC-004: Thin wall / break-out between a bore and the nearest
                // parallel outer face. The wall is the true opposite-face distance
                // (plane equation) minus the bore radius, not an AABB extent.
                for f in &snap.faces {
                    if f.surface_kind != SurfaceTypeTag::Cylinder || !f.is_inner_cavity {
                        continue;
                    }
                    let Some(radius) = f.cylinder_radius_mm else {
                        continue;
                    };
                    let axis = cylinder_axis_index(f);
                    let mut min_wall = f64::INFINITY;
                    for wall_face in &snap.faces {
                        if wall_face.surface_kind != SurfaceTypeTag::Plane {
                            continue;
                        }
                        let normal = unit3(wall_face.normal);
                        // Only faces parallel to the bore axis bound the wall.
                        if normal[axis].abs() > 0.3 {
                            continue;
                        }
                        let signed = (f.centroid_mm[0] - wall_face.centroid_mm[0]) * normal[0]
                            + (f.centroid_mm[1] - wall_face.centroid_mm[1]) * normal[1]
                            + (f.centroid_mm[2] - wall_face.centroid_mm[2]) * normal[2];
                        min_wall = min_wall.min(signed.abs() - radius);
                    }
                    if min_wall.is_finite() && min_wall < MIN_WALL_THICKNESS_MM {
                        let breaches = min_wall <= 0.0;
                        violations.push(DfmViolation {
                            code: "DFM-CNC-004".into(),
                            severity: if breaches { "ERROR" } else { "WARNING" }.into(),
                            message: format!(
                                "Bore face #{} leaves only {:.2}mm of wall to the nearest parallel outer face (< {:.1}mm).",
                                f.face_id, min_wall, MIN_WALL_THICKNESS_MM
                            ),
                            affected_ids: vec![f.face_id],
                            auto_fix_dsl_snippet: format!(
                                "// Move the bore or shrink its radius by {:.2}mm to keep >= {:.1}mm wall",
                                MIN_WALL_THICKNESS_MM - min_wall,
                                MIN_WALL_THICKNESS_MM
                            ),
                        });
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
                        let dot = (f.normal[0] * pull[0] + f.normal[1] * pull[1] + f.normal[2] * pull[2]) / pull_len;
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

fn unit3(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n > 1e-12 {
        [v[0] / n, v[1] / n, v[2] / n]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// Infer the axis of a cylindrical face from its bounding box and representative
/// normal.
///
/// A cylindrical side face spans exactly `2 * radius` across every axis
/// perpendicular to the bore axis, while along the bore axis it spans the hole
/// depth. The axis is therefore the bbox dimension whose extent deviates most
/// from `2r`; directions aligned with the face normal are penalised because a
/// cylinder's normal is perpendicular to its axis (this disambiguates partial
/// and quarter cylinders).
pub fn cylinder_axis_index(face: &FaceMetadataContract) -> usize {
    let radius = face.cylinder_radius_mm.unwrap_or(0.0).abs();
    let diameter = 2.0 * radius;
    let normal = unit3(face.normal);
    let extent = [
        (face.bbox_max_mm[0] - face.bbox_min_mm[0]).abs(),
        (face.bbox_max_mm[1] - face.bbox_min_mm[1]).abs(),
        (face.bbox_max_mm[2] - face.bbox_min_mm[2]).abs(),
    ];
    let mut best_axis = 0usize;
    let mut best_score = f64::NEG_INFINITY;
    for axis in 0..3 {
        let score = (extent[axis] - diameter).abs() - 10.0 * normal[axis].abs();
        if score > best_score {
            best_score = score;
            best_axis = axis;
        }
    }
    best_axis
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_contracts::{
        ConstructiveOpKind, FaceMetadataContract, SourceSpanContract, SurfaceTypeTag, TessellatedSolidContract,
    };

    #[allow(clippy::too_many_arguments)]
    fn face(
        face_id: u32,
        surface_kind: SurfaceTypeTag,
        centroid: [f64; 3],
        normal: [f64; 3],
        bbox_min: [f64; 3],
        bbox_max: [f64; 3],
        is_inner_cavity: bool,
        cylinder_radius_mm: Option<f64>,
    ) -> FaceMetadataContract {
        FaceMetadataContract {
            face_id,
            surface_kind,
            area_mm2: 100.0,
            centroid_mm: centroid,
            normal,
            bbox_min_mm: bbox_min,
            bbox_max_mm: bbox_max,
            provenance_feature: "dfm-test".into(),
            is_inner_cavity,
            cylinder_radius_mm,
            persistent_id: None,
        }
    }

    fn snapshot(faces: Vec<FaceMetadataContract>) -> ConstructiveStepSnapshot {
        ConstructiveStepSnapshot {
            step_index: 0,
            feature_name: "dfm-test".into(),
            op_kind: ConstructiveOpKind::BooleanSubtract,
            source_span: SourceSpanContract::default(),
            volume_before_mm3: 1000.0,
            volume_after_mm3: 800.0,
            volume_delta_mm3: -200.0,
            surface_area_mm2: 500.0,
            center_of_mass_mm: [0.0; 3],
            bbox_min_mm: [0.0; 3],
            bbox_max_mm: [100.0, 40.0, 20.0],
            is_watertight: true,
            execution_time_ms: 1.0,
            main_solid_mesh: TessellatedSolidContract::default(),
            ghost_tool_mesh: None,
            faces,
            edges: vec![],
            healing_warning: None,
            density_kg_m3: None,
            mass_kg: None,
            inertia_world_origin_kg_m2: None,
            inertia_components_kg_m2: None,
            mass_property_accuracy: None,
            mass_property_note: None,
            density_source: None,
            representation_honesty: None,
            tolerances: None,
        }
    }

    fn codes(violations: &[DfmViolation]) -> Vec<&str> {
        violations.iter().map(|v| v.code.as_str()).collect()
    }

    #[test]
    fn test_deep_narrow_bore_along_x_axis_is_flagged() {
        // Bore drilled along X: depth = X extent = 40mm, diameter = 6mm.
        // The old bbox-Z heuristic measured only 6mm and reported 1:1.
        let faces = vec![face(
            1,
            SurfaceTypeTag::Cylinder,
            [20.0, 13.0, 13.0],
            [0.0, 1.0, 0.0],
            [0.0, 10.0, 10.0],
            [40.0, 16.0, 16.0],
            true,
            Some(3.0),
        )];
        let violations = DfmAuditor::audit_snapshot(&snapshot(faces), ManufacturingProcess::Cnc3Axis);
        assert!(
            violations.iter().any(|v| v.code == "DFM-CNC-002"),
            "6.7:1 X-axis bore must be flagged, got {:?}",
            codes(&violations)
        );
    }

    #[test]
    fn test_short_large_bore_along_x_axis_passes() {
        // Bore along X: depth 25mm, diameter 10mm -> 2.5:1, comfortably drillable.
        let faces = vec![face(
            1,
            SurfaceTypeTag::Cylinder,
            [12.5, 5.0, 5.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0],
            [25.0, 10.0, 10.0],
            true,
            Some(5.0),
        )];
        let violations = DfmAuditor::audit_snapshot(&snapshot(faces), ManufacturingProcess::Cnc3Axis);
        assert!(
            !violations.iter().any(|v| v.code == "DFM-CNC-002"),
            "2.5:1 bore must not be flagged, got {:?}",
            codes(&violations)
        );
    }

    #[test]
    fn test_thin_wall_between_bore_and_outer_face_is_flagged() {
        // 40 x 40 x 10 block, Z-axis bore radius 4 centred at x = 5: the bore
        // wall is only 5 - 4 = 1mm from the x = 0 outer face.
        let faces = vec![
            face(
                1,
                SurfaceTypeTag::Cylinder,
                [5.0, 20.0, 5.0],
                [1.0, 0.0, 0.0],
                [1.0, 16.0, 0.0],
                [9.0, 24.0, 10.0],
                true,
                Some(4.0),
            ),
            face(
                2,
                SurfaceTypeTag::Plane,
                [0.0, 20.0, 5.0],
                [-1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 40.0, 10.0],
                false,
                None,
            ),
            face(
                3,
                SurfaceTypeTag::Plane,
                [40.0, 20.0, 5.0],
                [1.0, 0.0, 0.0],
                [40.0, 0.0, 0.0],
                [40.0, 40.0, 10.0],
                false,
                None,
            ),
        ];
        let violations = DfmAuditor::audit_snapshot(&snapshot(faces), ManufacturingProcess::Cnc3Axis);
        assert!(
            violations.iter().any(|v| v.code == "DFM-CNC-004"),
            "1mm bore wall must be flagged, got {:?}",
            codes(&violations)
        );
        assert!(
            !violations.iter().any(|v| v.code == "DFM-CNC-002"),
            "shallow bore must not be flagged as deep, got {:?}",
            codes(&violations)
        );
    }

    #[test]
    fn test_thick_wall_bore_passes() {
        // Same block, bore radius 4 centred at x = 20 -> 16mm of wall.
        let faces = vec![
            face(
                1,
                SurfaceTypeTag::Cylinder,
                [20.0, 20.0, 5.0],
                [1.0, 0.0, 0.0],
                [16.0, 16.0, 0.0],
                [24.0, 24.0, 10.0],
                true,
                Some(4.0),
            ),
            face(
                2,
                SurfaceTypeTag::Plane,
                [0.0, 20.0, 5.0],
                [-1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 40.0, 10.0],
                false,
                None,
            ),
        ];
        let violations = DfmAuditor::audit_snapshot(&snapshot(faces), ManufacturingProcess::Cnc3Axis);
        assert!(
            !violations.iter().any(|v| v.code == "DFM-CNC-004"),
            "16mm bore wall must not be flagged, got {:?}",
            codes(&violations)
        );
    }

    /// Register S12 (audited false positive): the ring-shaped gasket-groove **tool body** was fed to
    /// the DFM audit and answered with machinability violations, as if the cutter itself were the
    /// part being manufactured. A construction tool body is not a manufactured part; the role-aware
    /// entry point must say so explicitly instead of returning violations (or an empty list that
    /// would read as "healthy").
    #[test]
    fn groove_tool_body_is_refused_instead_of_audited_as_a_part() {
        // Ring tool body: a thin rectangular ring (outer prism minus inner prism). Its inner walls
        // are cavity faces and its internal vertical corners are "sharp concave" — exactly the
        // shape that produced the DFM-CNC-001 / DFM-CNC-003 false positives on a tool.
        let ring_faces = vec![
            face(
                1,
                SurfaceTypeTag::Plane,
                [0.0, 0.0, 2.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 2.0],
                [180.0, 110.0, 2.0],
                true,
                None,
            ),
            face(
                2,
                SurfaceTypeTag::Plane,
                [0.0, 0.0, 0.0],
                [0.0, 0.0, -1.0],
                [0.0, 0.0, 0.0],
                [180.0, 110.0, 0.0],
                true,
                None,
            ),
            face(
                3,
                SurfaceTypeTag::Cylinder,
                [0.0, 55.0, 1.0],
                [1.0, 0.0, 0.0],
                [0.0, 54.0, 0.0],
                [0.0, 56.0, 2.0],
                true,
                Some(1.2),
            ),
            face(
                4,
                SurfaceTypeTag::Plane,
                [90.0, 55.0, 1.0],
                [0.0, 0.0, -1.0],
                [0.0, 0.0, 0.0],
                [180.0, 110.0, 2.0],
                true,
                None,
            ),
        ];
        let snap = snapshot(ring_faces);

        let refusal = DfmAuditor::audit_snapshot_for_role(
            &snap,
            ManufacturingProcess::Cnc3Axis,
            DfmBodyRole::ConstructionToolBody,
        )
        .expect_err("a construction tool body must be refused, not audited as a part");
        assert!(
            refusal.contains("construction tool body"),
            "the refusal must name the role: {refusal}"
        );
        assert!(
            refusal.contains("not a manufactured part"),
            "the refusal must say why a verdict would be false: {refusal}"
        );
        assert!(
            refusal.contains("S12"),
            "the refusal must cite the audited register entry: {refusal}"
        );

        // The historical manufactured-part path is untouched for the very same snapshot.
        let as_part =
            DfmAuditor::audit_snapshot_for_role(&snap, ManufacturingProcess::Cnc3Axis, DfmBodyRole::ManufacturedPart)
                .expect("a manufactured part is audited");
        assert_eq!(
            codes(&as_part),
            codes(&DfmAuditor::audit_snapshot(&snap, ManufacturingProcess::Cnc3Axis)),
            "audit_snapshot must stay the manufactured-part path"
        );
    }
}
