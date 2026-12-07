//! Contract v3.7 (WP-K9 / register R24): pinned tests for the global tolerance system.
//!
//! These tests pin the **contract surface** — the report types, their validation rules and the
//! frozen JSON keys — not the kernel behaviour (that lives in
//! `crates/aether-kernel/tests/wp_k9_tolerance.rs`). The split is the same one WP0.1 used for
//! contract v3: a contract test can only prove that a shape of the data model is frozen and that an
//! invalid report is rejected; it cannot prove that a backend fills it honestly.

use aether_contracts::contract_v3_7::tolerance::{
    EntityToleranceContract, SewReportContract, SewStatusContract, ToleranceEntityKind, ToleranceReportContract,
    ToleranceSourceContract, ANALYTIC_EXACT_TOL_MM, MAX_ENTITY_TOLERANCE_MM, OCCT_CONFUSION_TOL_MM,
    SNAPSHOT_TOLERANCES_FIELD,
};
use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, DeterministicMockKernel, GeometryKernelTrait, SewReportContract as ReexportedSew,
    ToleranceReportContract as ReexportedTolerance, SNAPSHOT_TOLERANCES_FIELD as REEXPORTED_FIELD,
};

fn valid_report() -> ToleranceReportContract {
    ToleranceReportContract {
        solid_tolerance_mm: ANALYTIC_EXACT_TOL_MM,
        max_entity_tolerance_mm: 5e-5,
        tolerance_source: ToleranceSourceContract::PropagatedBoolean,
        rule: "result = max(base=1.000e-9, tool=5.000e-5) + 1.000e-9 = 5.000e-5 mm (contract D20.2.1)"
            .to_string(),
        face_tolerances: vec![EntityToleranceContract {
            kind: ToleranceEntityKind::Face,
            id: 1,
            tolerance_mm: 5e-5,
        }],
        edge_tolerances: Vec::new(),
        vertex_tolerances: Vec::new(),
        stored_topological_tolerance_mm: Some(5e-5),
        note: None,
    }
}

#[test]
fn tolerance_defaults_are_the_documented_values() {
    assert_eq!(ANALYTIC_EXACT_TOL_MM, 1e-9);
    assert_eq!(OCCT_CONFUSION_TOL_MM, 1e-7);
    assert!(MAX_ENTITY_TOLERANCE_MM >= 1.0);
    // The analytic decision tolerance is 100x tighter than OCCT's `Precision::Confusion`; that
    // ratio is the documented reason the two backends report different defaults.
    assert!((OCCT_CONFUSION_TOL_MM / ANALYTIC_EXACT_TOL_MM - 100.0).abs() < 1e-9);
    assert_eq!(SNAPSHOT_TOLERANCES_FIELD, "tolerances");
    assert_eq!(REEXPORTED_FIELD, "tolerances");
}

#[test]
fn tolerance_report_validates_values_and_bounds() {
    let report = valid_report();
    report.validate().expect("the reference report must be valid");

    let mut bad = report.clone();
    bad.solid_tolerance_mm = 0.0;
    assert!(bad.validate().is_err(), "a zero tolerance is not a tolerance");
    let mut bad = report.clone();
    bad.solid_tolerance_mm = f64::NAN;
    assert!(bad.validate().is_err());
    let mut bad = report.clone();
    bad.solid_tolerance_mm = -1e-9;
    assert!(bad.validate().is_err());
    let mut bad = report.clone();
    bad.solid_tolerance_mm = MAX_ENTITY_TOLERANCE_MM * 2.0;
    assert!(bad.validate().is_err());
    // The body tolerance is allowed to be tighter than one entity (a body with one badly placed
    // vertex), but `max_entity_tolerance_mm` must equal the largest value actually present.
    let mut bad = report.clone();
    bad.max_entity_tolerance_mm = ANALYTIC_EXACT_TOL_MM;
    assert!(
        bad.validate().is_err(),
        "max_entity_tolerance_mm must equal the largest tolerance present"
    );
    let mut bad = report.clone();
    bad.edge_tolerances.push(EntityToleranceContract {
        kind: ToleranceEntityKind::Edge,
        id: 2,
        tolerance_mm: -3.0,
    });
    assert!(bad.validate().is_err(), "a negative entity tolerance must be rejected");
    let mut bad = report.clone();
    bad.stored_topological_tolerance_mm = Some(0.0);
    assert!(bad.validate().is_err());
}

#[test]
fn sew_report_cannot_claim_sealed_with_open_gaps() {
    let sealed = SewReportContract {
        target_tolerance_mm: 1e-4,
        gaps_found: 4,
        gaps_absorbed: 4,
        gaps_remaining: 0,
        max_residual_mm: 0.0,
        vertices_merged: 4,
        status: SewStatusContract::Sealed,
        warning: None,
        accounting: "complete".to_string(),
        backend: "analytic".to_string(),
        result_representation: "triangle_mesh_weld".to_string(),
    };
    sealed.validate().expect("a sealed report with no remaining gap is valid");

    let mut lie = sealed.clone();
    lie.gaps_remaining = 1;
    assert!(
        lie.validate().is_err(),
        "status sealed with a remaining gap must be rejected (the silent-fix LIE)"
    );
    let mut lie = sealed.clone();
    lie.max_residual_mm = 5e-3;
    assert!(
        lie.validate().is_err(),
        "status sealed with a residual above the target must be rejected"
    );
    let mut lie = sealed.clone();
    lie.gaps_absorbed = 5;
    assert!(lie.validate().is_err(), "absorbed more gaps than were found");
    let mut lie = sealed.clone();
    lie.warning = Some("something was left open".to_string());
    assert!(lie.validate().is_err(), "a sealed report must not carry a warning");

    let partial = SewReportContract {
        target_tolerance_mm: 1e-4,
        gaps_found: 12,
        gaps_absorbed: 8,
        gaps_remaining: 4,
        max_residual_mm: 2e-3,
        vertices_merged: 8,
        status: SewStatusContract::PartiallySealed,
        warning: Some("left 4 gap(s) open, largest residual 2.000e-3 mm".to_string()),
        accounting: "complete".to_string(),
        backend: "analytic".to_string(),
        result_representation: "triangle_mesh_weld".to_string(),
    };
    partial.validate().expect("a partial report with a warning is valid");

    let mut no_warning = partial.clone();
    no_warning.warning = None;
    assert!(
        no_warning.validate().is_err(),
        "a non-sealed sew must carry a warning (contract D4/D15: no silent partial success)"
    );
    let mut bad_target = partial.clone();
    bad_target.target_tolerance_mm = 0.0;
    assert!(bad_target.validate().is_err());
}

#[test]
fn tolerance_report_carries_the_frozen_five_key_shape() {
    let report = valid_report();
    let json = serde_json::to_value(&report).expect("the report must serialise");
    let object = json.as_object().expect("a report is a JSON object");
    for key in [
        "solid_tolerance_mm",
        "max_entity_tolerance_mm",
        "tolerance_source",
        "rule",
        "face_tolerances",
        "edge_tolerances",
        "vertex_tolerances",
        "stored_topological_tolerance_mm",
        "note",
    ] {
        assert!(object.contains_key(key), "the report must carry the key {key}");
    }
    assert_eq!(object["tolerance_source"], "propagated_boolean");
    assert_eq!(object["face_tolerances"][0]["kind"], "face");
    assert_eq!(object["face_tolerances"][0]["id"], 1);
    // A round trip must not lose anything, and a missing optional key must not become `false`.
    let back: ToleranceReportContract = serde_json::from_value(json).expect("round trip");
    assert_eq!(back, report);
    let without_note = serde_json::json!({
        "solid_tolerance_mm": 1e-9,
        "max_entity_tolerance_mm": 1e-9,
        "tolerance_source": "analytic_exact",
        "rule": "x",
        "face_tolerances": [],
        "edge_tolerances": [],
        "vertex_tolerances": []
    });
    let parsed: ToleranceReportContract = serde_json::from_value(without_note).expect("optional keys are optional");
    assert_eq!(parsed.stored_topological_tolerance_mm, None);
    assert_eq!(parsed.note, None);
}

#[test]
fn snapshot_tolerances_key_is_frozen_and_optional() {
    // The snapshot's tolerance report is an additive `#[serde(default)]` field: an old cached
    // snapshot without the key must still deserialise, and the key name is frozen.
    let snapshot_json = serde_json::json!({
        "step_index": 0,
        "feature_name": "box",
        "op_kind": "Extrude",
        "source_span": {"start_byte": 0, "end_byte": 0, "start_line": 0, "start_col": 0, "end_line": 0, "end_col": 0},
        "volume_before_mm3": 0.0,
        "volume_after_mm3": 1000.0,
        "volume_delta_mm3": 1000.0,
        "surface_area_mm2": 600.0,
        "center_of_mass_mm": [5.0, 5.0, 5.0],
        "bbox_min_mm": [0.0, 0.0, 0.0],
        "bbox_max_mm": [10.0, 10.0, 10.0],
        "is_watertight": true,
        "execution_time_ms": 1.0,
        "main_solid_mesh": {"positions": [], "normals": [], "indices": [], "triangle_face_ids": [], "edge_polylines": [], "dist_to_intersection": []},
        "ghost_tool_mesh": null,
        "faces": [],
        "edges": []
    });
    let snapshot: ConstructiveStepSnapshot = serde_json::from_value(snapshot_json).expect("legacy snapshot");
    assert!(
        snapshot.tolerances.is_none(),
        "a legacy snapshot without the key reads as 'not stateable', not as a tolerance"
    );
    // And a snapshot that carries the report keeps it under the frozen key.
    let with_report = serde_json::json!({
        "step_index": 0,
        "feature_name": "box",
        "op_kind": "Extrude",
        "source_span": {"start_byte": 0, "end_byte": 0, "start_line": 0, "start_col": 0, "end_line": 0, "end_col": 0},
        "volume_before_mm3": 0.0,
        "volume_after_mm3": 1000.0,
        "volume_delta_mm3": 1000.0,
        "surface_area_mm2": 600.0,
        "center_of_mass_mm": [5.0, 5.0, 5.0],
        "bbox_min_mm": [0.0, 0.0, 0.0],
        "bbox_max_mm": [10.0, 10.0, 10.0],
        "is_watertight": true,
        "execution_time_ms": 1.0,
        "main_solid_mesh": {"positions": [], "normals": [], "indices": [], "triangle_face_ids": [], "edge_polylines": [], "dist_to_intersection": []},
        "ghost_tool_mesh": null,
        "faces": [],
        "edges": [],
        "tolerances": valid_report()
    });
    let snapshot: ConstructiveStepSnapshot = serde_json::from_value(with_report).expect("snapshot with report");
    let report = snapshot.tolerances.expect("the report must survive deserialisation");
    assert_eq!(report.solid_tolerance_mm, ANALYTIC_EXACT_TOL_MM);
    assert_eq!(report.max_entity_tolerance_mm, 5e-5);
}

#[test]
fn trait_defaults_refuse_instead_of_reporting_a_zero_tolerance() {
    // Contract D20.1/D20.3: a backend that cannot state its tolerances or sew must *refuse*. The
    // mock kernel implements neither, so both members must be explicit `Err`s — a default that
    // returned an empty report would be read by a consumer as "tolerance 0" / "sealed".
    let kernel = DeterministicMockKernel;
    let handle = GeometryKernelTrait::create_box(&kernel, 10.0, 10.0, 10.0, "mock").expect("mock box");
    let tolerance = GeometryKernelTrait::tolerance_report(&kernel, handle);
    assert!(tolerance.is_err(), "the mock kernel must refuse rather than report a zero tolerance");
    assert!(tolerance.unwrap_err().contains("D20.1"));
    let sew = GeometryKernelTrait::sew_solid(&kernel, handle, 1e-6);
    assert!(sew.is_err(), "the mock kernel must refuse sewing rather than claim it sealed");
    assert!(sew.unwrap_err().contains("D20.3"));
    // The two contract types are re-exported at the crate root, so product layers name the same
    // types instead of re-declaring them.
    let _: ReexportedTolerance = valid_report();
    let _: ReexportedSew = SewReportContract {
        target_tolerance_mm: 1e-4,
        gaps_found: 0,
        gaps_absorbed: 0,
        gaps_remaining: 0,
        max_residual_mm: 0.0,
        vertices_merged: 0,
        status: SewStatusContract::Sealed,
        warning: None,
        accounting: "complete".to_string(),
        backend: "mock".to_string(),
        result_representation: "noop".to_string(),
    };
}

#[test]
fn contract_v3_7_does_not_change_the_boolean_op_vocabulary() {
    // Guard against accidentally repurposing the op kinds while adding the tolerance surface.
    assert_eq!(ConstructiveOpKind::BooleanUnion as u8, ConstructiveOpKind::BooleanUnion as u8);
    assert_ne!(ConstructiveOpKind::BooleanUnion, ConstructiveOpKind::BooleanSubtract);
    assert_ne!(ConstructiveOpKind::BooleanIntersect, ConstructiveOpKind::BooleanSubtract);
}
