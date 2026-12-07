//! WP-K9 / register R24 — global tolerance system, product-level criteria (contract v3.7 D20).
//!
//! The required criterion is `tolerance_propagates_through_boolean`: two operands with different
//! declared tolerances go through a boolean and the result's tolerance must be the documented
//! `max(base, tool) + ANALYTIC_EXACT_TOL_MM` — measured, not asserted from a constant — and the
//! same tolerance must be part of the *decision* the boolean makes, not just a stored field
//! (`boolean_outcome_depends_on_the_declared_tolerance`).
//!
//! These tests live in `aether-kernel/tests/` so they run in **both** build families: the analytic
//! library build (the default for `aether-kernel`) and the `--features occt` build. Nothing here is
//! gated on the OCCT feature: the tolerance model is kernel-level geometry, not a backend capability.

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::{make_box_brep, BRepFace, BRepSolid};
use aether_kernel::tessellator::HybridGeometryKernel;
use aether_kernel::tolerance::{
    boolean_with_tolerance, find_gaps, sew_solid, EntityKind, GapKind, SewStatus, ToleranceModel, ToleranceSource,
    ANALYTIC_EXACT_TOL_MM, OCCT_CONFUSION_TOL_MM,
};

fn box_100_80_50() -> BRepSolid {
    make_box_brep(100.0, 80.0, 50.0, "wp_k9")
}

// ---------------------------------------------------------------------------
// The required criterion
// ---------------------------------------------------------------------------

#[test]
fn tolerance_propagates_through_boolean() {
    // Two operands with different declared tolerances. The analytic default is 1e-9 mm; the tool is
    // declared to be a coarse part (5e-5 mm — a realistic milled-feature number).
    let fine = ToleranceModel::analytic_default();
    let coarse = ToleranceModel::declared(5e-5);
    assert_eq!(fine.decision_tolerance_mm(), 1e-9);
    assert_eq!(coarse.decision_tolerance_mm(), 5e-5);

    let base = box_100_80_50(); // 100 x 80 x 50, volume 400000
    let tool = make_box_brep(60.0, 40.0, 60.0, "wp_k9_tool"); // spans z 0..60 through the base

    let (result, report) = boolean_with_tolerance(
        &base,
        &tool,
        ConstructiveOpKind::BooleanSubtract,
        "tolerance_propagates_through_boolean",
        &fine,
        &coarse,
    )
    .expect("subtracting a box from a box must succeed");

    // ---- the measured numbers -------------------------------------------------------------
    let expected = 5e-5 + ANALYTIC_EXACT_TOL_MM; // max(1e-9, 5e-5) + one round-off step
    assert_eq!(report.decision_tolerance_mm, 5e-5);
    assert_eq!(report.base_model.solid_tolerance_mm, 1e-9);
    assert_eq!(report.tool_model.solid_tolerance_mm, 5e-5);
    assert_eq!(report.result_model.source, ToleranceSource::PropagatedBoolean);
    assert!(
        (report.result_model.solid_tolerance_mm - expected).abs() < 1e-18,
        "propagated tolerance must be max(1e-9, 5e-5) + 1e-9 = {expected:.12e}, got {:.12e}",
        report.result_model.solid_tolerance_mm
    );
    // The rule is *max*, never *min*: the result must not report the fine operand's tolerance.
    assert!(report.result_model.solid_tolerance_mm > 4.9e-5);
    assert!(
        report.result_model.solid_tolerance_mm < 5.1e-5,
        "the rule must not add the operands (5e-5 + 5e-5 would be 1e-4)"
    );
    // The report states the rule it applied, with the measured operands in it.
    assert!(report.rule.contains("D20.2.1"), "rule text: {}", report.rule);

    // The propagation is visible in the geometry record too: the result's stored vertex/edge
    // tolerances are raised from the legacy 1e-7 record to the propagated value.
    let exact = result
        .exact_brep
        .as_ref()
        .expect("a planar box-box boolean keeps its exact B-Rep");
    assert!(
        report.stored_entities_updated > 0,
        "the reported model must reach the B-Rep record"
    );
    let stored: Vec<f64> = exact.vertices.values().map(|v| v.tolerance).collect();
    assert!(!stored.is_empty());
    for value in &stored {
        assert!(
            (*value - expected).abs() < 1e-18,
            "every stored vertex tolerance must be the propagated {expected:.12e}, got {value:.12e}"
        );
    }

    // ---- chaining: tolerances accumulate one round-off step per operation, never reset ---------
    let second_tool = make_box_brep(20.0, 20.0, 70.0, "wp_k9_tool2");
    let (_result2, report2) = boolean_with_tolerance(
        &result,
        &second_tool,
        ConstructiveOpKind::BooleanSubtract,
        "tolerance_propagates_through_boolean_chain",
        &report.result_model,
        &fine,
    )
    .expect("the second boolean must succeed");
    let expected2 = expected + ANALYTIC_EXACT_TOL_MM;
    assert!(
        (report2.result_model.solid_tolerance_mm - expected2).abs() < 1e-18,
        "a chain must grow by one round-off step: expected {expected2:.12e}, got {:.12e}",
        report2.result_model.solid_tolerance_mm
    );
    assert!(report2.result_model.solid_tolerance_mm > report.result_model.solid_tolerance_mm);
}

// ---------------------------------------------------------------------------
// The tolerance participates in the decision (not a stored-only field)
// ---------------------------------------------------------------------------

#[test]
fn boolean_outcome_depends_on_the_declared_tolerance() {
    // Two boxes that differ by 5e-4 mm in x: 100 x 80 x 50 vs 100.0005 x 80 x 50. The union of the
    // two is the larger box, volume 400000 + 80*50*5e-4 = 400002 mm^3. The offset is above the BSP
    // plane-classification epsilon (1e-4 mm) on purpose, so the *geometry* can tell the two apart;
    // what the tolerance decides is whether the operation is asked to care.
    let base = box_100_80_50();
    let tool = make_box_brep(100.0005, 80.0, 50.0, "wp_k9_tool_0p5um");

    // At a 1e-3 mm declaration the tool is the base within tolerance -> tolerance-relative no-op.
    let coarse = ToleranceModel::declared(1e-3);
    let (coarse_result, coarse_report) = boolean_with_tolerance(
        &base,
        &tool,
        ConstructiveOpKind::BooleanUnion,
        "coarse",
        &coarse,
        &coarse,
    )
    .expect("the coarse union must succeed");
    assert!(
        coarse_report.duplicate_operand,
        "5e-4 mm apart must be a duplicate at a 1e-3 mm declaration (bbox delta {:.3e})",
        coarse_report.operand_bbox_delta_mm
    );
    assert!((coarse_report.operand_bbox_delta_mm - 5e-4).abs() < 1e-12);
    assert!(
        coarse_report.warning.is_some(),
        "a tolerance-relative no-op must say so, never be silent"
    );
    assert!(
        (coarse_result.volume_mm3 - 400_000.0).abs() < 1e-6,
        "the no-op result is the base body, volume 400000, got {:.6}",
        coarse_result.volume_mm3
    );

    // At a 1e-9 mm declaration the same pair is *not* the same part, and the union is a real op.
    let fine = ToleranceModel::analytic_default();
    let (fine_result, fine_report) =
        boolean_with_tolerance(&base, &tool, ConstructiveOpKind::BooleanUnion, "fine", &fine, &fine)
            .expect("the fine union must succeed");
    assert!(
        !fine_report.duplicate_operand,
        "5e-4 mm apart is a real difference at a 1e-9 mm declaration"
    );
    assert!(
        (fine_result.volume_mm3 - 400_002.0).abs() < 1e-2,
        "the real union is the larger box, volume 400002, got {:.6}",
        fine_result.volume_mm3
    );

    // The two runs differ by exactly the authored 0.02 mm^3: the tolerance decided the outcome.
    let delta = (fine_result.volume_mm3 - coarse_result.volume_mm3).abs();
    assert!(
        (delta - 2.0).abs() < 1e-2,
        "tightening 1e-3 -> 1e-9 mm must change the boolean result by 2 mm^3, measured {delta:.6}"
    );
}

// ---------------------------------------------------------------------------
// Transform rules through the kernel's own handles
// ---------------------------------------------------------------------------

#[test]
fn tolerance_survives_transform_and_scales_with_scale() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "wp_k9_box").expect("create_box");
    let created = kernel
        .tolerance_model(handle)
        .expect("a created body must carry a model");
    assert_eq!(created.solid_tolerance_mm, ANALYTIC_EXACT_TOL_MM);
    assert_eq!(created.source, ToleranceSource::AnalyticExact);

    // A rigid translation is an isometry: the tolerance is preserved bit for bit.
    let moved = kernel
        .translate_solid(handle, [10.0, -5.0, 2.5], "wp_k9_move")
        .expect("translate");
    let moved_model = kernel.tolerance_model(moved).expect("moved body model");
    assert_eq!(moved_model.solid_tolerance_mm, created.solid_tolerance_mm);
    assert_eq!(moved_model.source, ToleranceSource::PreservedIsometry);

    // A rotation is an isometry too.
    let rotated = kernel
        .rotate_solid(moved, [0.0, 0.0, 1.0], 30.0, "wp_k9_rotate")
        .expect("rotate");
    let rotated_model = kernel.tolerance_model(rotated).expect("rotated body model");
    assert_eq!(rotated_model.solid_tolerance_mm, created.solid_tolerance_mm);

    // A scale multiplies it by the factor.
    let scaled = kernel.scale_solid(handle, 2.5, "wp_k9_scale").expect("scale");
    let scaled_model = kernel.tolerance_model(scaled).expect("scaled body model");
    assert_eq!(
        scaled_model.solid_tolerance_mm,
        created.solid_tolerance_mm * 2.5,
        "a tolerance is a length: scaling by 2.5 must scale it by 2.5"
    );
    assert_eq!(scaled_model.source, ToleranceSource::Scaled);

    // Unknown handles are reported as unknown, never as a zero tolerance.
    assert!(kernel.tolerance_model(9_999).is_none());
    assert!(!kernel.set_tolerance_model(9_999, created.clone()));
}

#[test]
fn tolerance_propagates_through_the_kernel_boolean_handle() {
    // The same rule through the product handle path (`GeometryKernelTrait::boolean_op`), so the
    // propagation is not a property of the free function only.
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "wp_k9_base").expect("base");
    let tool = kernel.create_box(60.0, 40.0, 60.0, "wp_k9_tool").expect("tool");
    let base_model = kernel.tolerance_model(base).expect("base model");
    let tool_model = kernel.tolerance_model(tool).expect("tool model");
    assert_eq!(base_model.solid_tolerance_mm, ANALYTIC_EXACT_TOL_MM);
    assert_eq!(tool_model.solid_tolerance_mm, ANALYTIC_EXACT_TOL_MM);

    let result = kernel
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "wp_k9_bool")
        .expect("the kernel boolean must succeed");
    let result_model = kernel.tolerance_model(result).expect("result model");
    // Both operands are the analytic default, so the rule adds exactly one round-off step.
    let expected = ANALYTIC_EXACT_TOL_MM + ANALYTIC_EXACT_TOL_MM;
    assert!(
        (result_model.solid_tolerance_mm - expected).abs() < 1e-18,
        "kernel boolean result tolerance must be {expected:.3e}, got {:.3e}",
        result_model.solid_tolerance_mm
    );
    assert_eq!(result_model.source, ToleranceSource::PropagatedBoolean);
}

// ---------------------------------------------------------------------------
// Sewing / healing through the kernel handle
// ---------------------------------------------------------------------------

#[test]
fn sew_reports_absorbed_remaining_and_max_residual() {
    let kernel = HybridGeometryKernel::new();
    let handle = kernel
        .create_box(100.0, 80.0, 50.0, "wp_k9_sew_box")
        .expect("create_box");

    // A closed body has nothing to sew: the report must say so instead of inventing a repair.
    let (sealed_handle, sealed) = kernel
        .sew_solid_report(handle, 1e-6)
        .expect("sewing a closed box cannot fail");
    assert_eq!(sealed.gaps_found, 0);
    assert_eq!(sealed.gaps_absorbed, 0);
    assert_eq!(sealed.gaps_remaining, 0);
    assert_eq!(sealed.max_residual_mm, 0.0);
    assert_eq!(sealed.status, SewStatus::Sealed);
    assert!(sealed.warning.is_none());
    assert_eq!(sealed.backend, "analytic");
    let sewn_solid = kernel.get_solid(sealed_handle).expect("sewn handle");
    assert!(sewn_solid.solid.is_watertight);

    // A body with a real 5e-5 mm seam: absorbed at a 1e-4 mm target, refused at 1e-6 mm.
    let gapped = seam_box(5e-5);
    assert_eq!(find_gaps(&gapped).len(), 4, "four seam edges on the split box rim");

    let (sewn, absorbed_report, model) = sew_solid(&gapped, 1e-4).expect("sewing at 1e-4");
    assert_eq!(absorbed_report.gaps_found, 4);
    assert_eq!(absorbed_report.gaps_absorbed, 4);
    assert_eq!(absorbed_report.gaps_remaining, 0);
    assert!((absorbed_report.max_residual_mm).abs() < 1e-18);
    assert_eq!(absorbed_report.status, SewStatus::Sealed);
    assert!(
        (model.solid_tolerance_mm - 5e-5).abs() < 1e-12,
        "the absorbed tolerance must be the measured 5e-5 mm residual, not the 1e-4 target"
    );
    assert!(sewn.is_watertight);

    let (_open, refused_report, _) = sew_solid(&gapped, 1e-6).expect("sewing at 1e-6 must not error");
    assert_eq!(refused_report.gaps_absorbed, 0);
    assert_eq!(refused_report.gaps_remaining, 4);
    assert!((refused_report.max_residual_mm - 5e-5).abs() < 1e-12);
    assert_eq!(refused_report.status, SewStatus::NotSealed);
    assert!(
        refused_report.warning.is_some(),
        "a failed sew must warn, never silently succeed"
    );

    // Bad targets are caller errors, not silent no-ops.
    assert!(kernel.sew_solid_report(handle, 0.0).is_err());
    assert!(kernel.sew_solid_report(handle, -1.0).is_err());
    assert!(kernel.sew_solid_report(handle, f64::NAN).is_err());
    assert!(kernel.sew_solid_report(9_999, 1e-4).is_err());
}

// ---------------------------------------------------------------------------
// Tolerance-driven equivalence judgements
// ---------------------------------------------------------------------------

#[test]
fn tolerance_drives_point_and_edge_face_equivalence() {
    let fine = ToleranceModel::analytic_default();
    let coarse = ToleranceModel::declared(1e-5);

    // Point coincidence: a 5e-7 mm offset is a different point at 1e-9, the same point at 1e-5.
    let a = [10.0, 20.0, 30.0];
    let b = [10.0 + 5e-7, 20.0, 30.0];
    assert!(!fine.points_coincide(a, b));
    assert!(coarse.points_coincide(a, b));

    // Edge-belongs-to-face: the admissible residual is the SUM of the two entity tolerances
    // (each end may be `tol` away from ideal), so 6.5e-6 passes and 7.5e-6 fails on 3e-6 + 4e-6.
    let model = fine
        .clone()
        .with_entity_tolerance(EntityKind::Edge, 7, 3e-6)
        .with_entity_tolerance(EntityKind::Face, 2, 4e-6);
    assert!(model.edge_belongs_to_face(7, 2, 6.5e-6));
    assert!(!model.edge_belongs_to_face(7, 2, 7.5e-6));
    // An entity the model says nothing about falls back to the body value, it does not become 0.
    assert_eq!(model.entity_tolerance_mm(EntityKind::Edge, 8), fine.solid_tolerance_mm);

    // The documented OCCT default is reported as such, and is 100x the analytic default.
    let occt = ToleranceModel::occt_default();
    assert_eq!(occt.decision_tolerance_mm(), OCCT_CONFUSION_TOL_MM);
    assert_eq!(occt.solid_tolerance_mm, 1e-7);
}

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/// A 100 x 80 x 50 box split at z = 25 into two open slabs `gap_mm` apart, so the body has four open
/// seam edges (one per side of the rectangle) and is a genuinely unsewn body.
fn seam_box(gap_mm: f64) -> BRepSolid {
    let lower = clipped_box(0.0, 25.0, true, false, "k9_lower");
    let upper = clipped_box(25.0 + gap_mm, 50.0 + gap_mm, false, true, "k9_upper");
    combine("k9_split_box", vec![lower, upper])
}

/// A 100 x 80 slab between `z0` and `z1`. `open_top` / `open_bottom` drop the corresponding cap so
/// that rim is an open boundary.
fn clipped_box(z0: f64, z1: f64, open_top: bool, open_bottom: bool, tag: &str) -> BRepSolid {
    let full = make_box_brep(100.0, 80.0, 50.0, tag);
    let mut vertices = full.vertices.clone();
    for vertex in &mut vertices {
        let t = vertex[2] / 50.0;
        vertex[2] = z0 + (z1 - z0) * t;
    }
    let mut faces: Vec<BRepFace> = full.faces.clone();
    faces.retain(|face| match &face.surface {
        aether_kernel::brep::AnalyticalSurface::Plane { normal, .. } => {
            if normal[2] > 0.5 {
                !open_top
            } else if normal[2] < -0.5 {
                !open_bottom
            } else {
                true
            }
        }
        _ => true,
    });
    rebuild(tag, vertices, faces)
}

fn combine(name: &str, parts: Vec<BRepSolid>) -> BRepSolid {
    let mut vertices: Vec<[f64; 3]> = Vec::new();
    let mut faces: Vec<BRepFace> = Vec::new();
    let mut vertex_base = 0usize;
    let mut face_id = 1u32;
    for part in parts {
        vertices.extend(part.vertices.iter().copied());
        for mut face in part.faces {
            face.face_id = face_id;
            face_id += 1;
            for tri in &mut face.triangles {
                for index in tri.iter_mut() {
                    *index += vertex_base;
                }
            }
            faces.push(face);
        }
        vertex_base = vertices.len();
    }
    for vertex in &mut vertices {
        for value in vertex.iter_mut() {
            *value = (*value * 1e6).round() / 1e6;
        }
    }
    rebuild(name, vertices, faces)
}

/// Minimal triangle-soup rebuild used only to build fixtures: no hidden welding (the kernel's own
/// `build_brep_solid_from_polys` welds at 1e-4 mm, which would make a "remaining gap" fixture
/// silently sealed before the test even ran).
fn rebuild(name: &str, vertices: Vec<[f64; 3]>, faces: Vec<BRepFace>) -> BRepSolid {
    use aether_kernel::brep::{compute_mass_properties, validate_triangle_mesh_manifold};
    let mut clean: Vec<BRepFace> = Vec::new();
    for mut face in faces {
        face.triangles
            .retain(|tri| tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2]);
        if !face.triangles.is_empty() {
            clean.push(face);
        }
    }
    let (volume, area, com, bmin, bmax) = compute_mass_properties(&vertices, &clean);
    let (boundary, non_manifold, misoriented) = validate_triangle_mesh_manifold(&clean);
    let is_watertight = boundary == 0 && non_manifold == 0 && misoriented == 0 && !clean.is_empty() && volume > 0.0;
    BRepSolid {
        name: name.to_string(),
        vertices,
        faces: clean,
        edges: Vec::new(),
        exact_brep: None,
        volume_mm3: volume,
        surface_area_mm2: area,
        center_of_mass: com,
        bbox_min: bmin,
        bbox_max: bmax,
        is_watertight,
    }
}

/// Every gap the kernel reports must be a real seam: `find_gaps` on the fixture must name both sides
/// so a caller can locate the defect.
#[test]
fn reported_gaps_carry_both_half_edges() {
    let gapped = seam_box(5e-5);
    let gaps = find_gaps(&gapped);
    let seams: Vec<&aether_kernel::tolerance::GapRecord> =
        gaps.iter().filter(|gap| gap.kind == GapKind::SeamGap).collect();
    assert_eq!(seams.len(), 4);
    for seam in &seams {
        assert!((seam.residual_mm - 5e-5).abs() < 1e-12);
        assert_ne!(seam.half_edge_a, seam.half_edge_b);
        // The two half-edges are ~100 mm or ~80 mm apart along the rim, joined only by the gap.
        let a = seam.half_edge_a;
        let b = seam.half_edge_b;
        // The mate closes the gap point-for-point in the opposite direction: a.start matches
        // b.end, a.end matches b.start, each within the residual.
        let span = ((b[1][0] - a[0][0]).powi(2) + (b[1][1] - a[0][1]).powi(2) + (b[1][2] - a[0][2]).powi(2)).sqrt();
        assert!(
            span < 1e-3,
            "a seam's mate must sit on the same rim position, got {span:.6}"
        );
    }
    assert!(!gapped.is_watertight);
}
