//! WP-21.2 · `drawing_dimensions_rebind_by_tnp_not_scalar_collision`.
//!
//! The criterion: a drawing dimension is attached to **topology** (a WP-18.3 `PersistentId`), not to
//! a number. The fixture is built so that a value match *cannot* win:
//!
//! * a 120 × 90 × 40 plate carries **two identical Ø16 bores** (left at x = 30, right at x = 90), so
//!   both dimensions carry the very same value `16.0`;
//! * one rebuild enlarges **only the left** bore to Ø20;
//! * the right dimension must still read 16 at x = 90 (it did not follow the edit), and the left
//!   dimension must still sit on the left face (x = 30) and report the re-measured 20 — a value
//!   matcher would instead slide the "left" seed onto the surviving Ø16 right bore, which is exactly
//!   the silent false association this test exists to forbid.
//!
//! Every number asserted here is a **geometric** quantity read back from the matched dimension
//! (anchor coordinates, re-measured value, residual) — never a count of matched items.
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::{AnalyticalSurface, BRepSolid};
use aether_kernel::hlr_drafting::{
    match_dimension_seeds, DimensionBinding, DimensionMeasure, DimensionSeed, DrawingDimensionKind,
};
use aether_kernel::persistent_id::{PersistentId, SolidPersistentIds};
use aether_kernel::tessellator::HybridGeometryKernel;

const PLATE_DX: f64 = 120.0;
const PLATE_DY: f64 = 90.0;
const PLATE_DZ: f64 = 40.0;

/// 120 × 90 × 40 plate with two **identical** Ø16 through bores along Z.
///
/// `left_radius` is the parameter the rebind test edits; both bores are Ø16 in the base build.
fn plate_with_two_bores(left_radius: f64, right_radius: f64) -> BRepSolid {
    plate_with_two_bores_of_length(PLATE_DX, left_radius, right_radius)
}

/// Same plate, `dx` long: the "+Z face follows the topology" test resizes this parameter.
fn plate_with_two_bores_of_length(dx: f64, left_radius: f64, right_radius: f64) -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(dx, PLATE_DY, PLATE_DZ, "plate").expect("box fixture");
    let mut handle = base;
    let bores: [(&str, f64, f64, f64); 2] = [
        ("bore_left", left_radius, 30.0, 45.0),
        ("bore_right", right_radius, 90.0, 45.0),
    ];
    for (tag, radius, cx, cy) in bores {
        let tool = kernel
            .create_cylinder(radius, PLATE_DZ + 20.0, [cx, cy, -10.0], [0.0, 0.0, 1.0], tag)
            .expect("bore tool");
        handle = kernel
            .boolean_op(handle, tool, ConstructiveOpKind::BooleanSubtract, tag)
            .expect("bore cut");
    }
    let solid = kernel.get_solid(handle).expect("final solid").solid.clone();
    assert!(solid.is_watertight, "the two-bore plate fixture must be watertight");
    solid
}

/// Plate with a single Ø16 bore on the right: the left bore is *gone* (a topology change).
fn plate_with_right_bore_only() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel
        .create_box(PLATE_DX, PLATE_DY, PLATE_DZ, "plate")
        .expect("box fixture");
    let tool = kernel
        .create_cylinder(8.0, PLATE_DZ + 20.0, [90.0, 45.0, -10.0], [0.0, 0.0, 1.0], "bore_right")
        .expect("bore tool");
    let handle = kernel
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "bore_right_cut")
        .expect("bore cut");
    kernel.get_solid(handle).expect("final solid").solid.clone()
}

/// The two Z-axis bore walls of `solid`, as `(persistent id, centre x)` sorted by `x`.
///
/// The signature of a bore wall is parameter-invariant (cylinder + axis + inner cavity + one circular
/// rim population), so this helper keeps working across the radius edit — which is the whole point.
fn bore_walls(solid: &BRepSolid) -> Vec<(PersistentId, f64)> {
    let ids = SolidPersistentIds::build(solid);
    let mut out = Vec::new();
    for face in &solid.faces {
        let AnalyticalSurface::Cylinder { axis, .. } = &face.surface else {
            continue;
        };
        let inward = axis[2].abs() > 0.999;
        if !inward || !face.is_inner_cavity {
            continue;
        }
        let Some(id) = ids.face_persistent_id(face.face_id) else {
            continue;
        };
        if out.iter().any(|(existing, _)| *existing == id) {
            continue;
        }
        out.push((id, face.centroid[0]));
    }
    out.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    out
}

/// Evidence writer: the measured rebind values are kept next to the report so the numbers can be
/// checked without re-running the test.
fn write_evidence(lines: &[String]) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-21.2/raw");
    std::fs::create_dir_all(&dir).expect("evidence directory");
    std::fs::write(dir.join("wp_21_2_rebind.log"), lines.join("\n")).expect("evidence file");
}

fn bore_seeds(left: PersistentId, right: PersistentId, left_value: f64, right_value: f64) -> Vec<DimensionSeed> {
    vec![
        DimensionSeed::parameter("bore_left", left_value)
            .with_kind(DrawingDimensionKind::Diameter)
            .at_face(left, DimensionMeasure::Diameter)
            .expect("a diameter is measured on a face"),
        DimensionSeed::parameter("bore_right", right_value)
            .with_kind(DrawingDimensionKind::Diameter)
            .at_face(right, DimensionMeasure::Diameter)
            .expect("a diameter is measured on a face"),
    ]
}

#[test]
fn drawing_dimensions_rebind_by_tnp_not_scalar_collision() {
    // ---- build A: two identical Ø16 bores ------------------------------------------------------
    let solid_a = plate_with_two_bores(8.0, 8.0);
    let walls_a = bore_walls(&solid_a);
    assert_eq!(
        walls_a.len(),
        2,
        "the fixture must keep two distinct bore walls, got {walls_a:?}"
    );
    let (id_left, x_left_a) = walls_a[0];
    let (id_right, x_right_a) = walls_a[1];
    assert!(
        (x_left_a - 30.0).abs() < 1e-6 && (x_right_a - 90.0).abs() < 1e-6,
        "the two bore walls must be centred at x = 30 / 90, got {x_left_a} / {x_right_a}"
    );
    assert_ne!(id_left, id_right, "two distinct faces must carry two distinct names");

    // Both dimensions carry the SAME value 16: a value match can never tell them apart.
    let seeds_a = bore_seeds(id_left, id_right, 16.0, 16.0);
    let report_a = match_dimension_seeds(&solid_a, &seeds_a);
    assert!(
        report_a.unmatched_seeds.is_empty() && report_a.lost_targets.is_empty(),
        "both dimensions must bind on build A: unmatched {:?} lost {:?}",
        report_a.unmatched_seeds,
        report_a.lost_targets
    );
    assert_eq!(report_a.topology_bound(), 2, "both must be bound by topology");
    let left_a = report_a
        .dimensions
        .iter()
        .find(|dimension| dimension.label == "bore_left")
        .expect("the left dimension");
    let right_a = report_a
        .dimensions
        .iter()
        .find(|dimension| dimension.label == "bore_right")
        .expect("the right dimension");
    assert_eq!(left_a.binding, DimensionBinding::Topology);
    assert_eq!(left_a.persistent_id, Some(id_left));
    assert_eq!(right_a.persistent_id, Some(id_right));
    assert_eq!(left_a.kind, DrawingDimensionKind::Diameter);
    // Geometry, not bookkeeping: the anchors are the actual bore centres.
    assert!(
        (left_a.anchor_a[0] - 30.0).abs() < 1e-6 && (right_a.anchor_a[0] - 90.0).abs() < 1e-6,
        "the anchors must be the bores' own centres, got {} and {}",
        left_a.anchor_a[0],
        right_a.anchor_a[0]
    );
    assert!((left_a.measured_value_mm - 16.0).abs() < 1e-9);
    assert!((right_a.measured_value_mm - 16.0).abs() < 1e-9);

    // ---- build B: ONLY the left bore becomes Ø20 ----------------------------------------------
    let solid_b = plate_with_two_bores(10.0, 8.0);
    // The name survives the parameter change: same id, same face.
    let ids_b = SolidPersistentIds::build(&solid_b);
    let resolved_left = ids_b
        .resolve_face(id_left)
        .expect("the left bore wall must keep its persistent id across the radius edit");
    let resolved_face = solid_b
        .faces
        .iter()
        .find(|face| face.face_id == resolved_left)
        .expect("the resolved face exists");
    assert!(
        (resolved_face.centroid[0] - 30.0).abs() < 1e-6,
        "the left name must still resolve to the LEFT bore (x = 30), got x = {}",
        resolved_face.centroid[0]
    );

    // ---- round 2a: the caller still passes the stale model values 16 / 16 ----------------------
    let report_b_stale = match_dimension_seeds(&solid_b, &seeds_a);
    let left_b = report_b_stale
        .dimensions
        .iter()
        .find(|dimension| dimension.label == "bore_left")
        .expect("the left dimension must survive the rebuild");
    let right_b = report_b_stale
        .dimensions
        .iter()
        .find(|dimension| dimension.label == "bore_right")
        .expect("the right dimension must survive the rebuild");
    assert_eq!(
        left_b.persistent_id,
        Some(id_left),
        "the left dimension must stay on its own face"
    );
    assert!(
        (left_b.anchor_a[0] - 30.0).abs() < 1e-6,
        "the left dimension must be drawn at x = 30, not slide onto the right bore (x = {})",
        left_b.anchor_a[0]
    );
    assert!(
        (left_b.measured_value_mm - 20.0).abs() < 1e-9,
        "the left bore is Ø20 after the edit, measured {}",
        left_b.measured_value_mm
    );
    assert!(
        (left_b.residual_mm - 4.0).abs() < 1e-9,
        "the stale model value 16 against the real 20 must be reported as a 4 mm residual, got {}",
        left_b.residual_mm
    );
    assert!(
        report_b_stale.stale_dimensions.contains(&"bore_left".to_string()),
        "the stale dimension must be named: {:?}",
        report_b_stale.stale_dimensions
    );
    // The other dimension did NOT follow the edit.
    assert_eq!(right_b.persistent_id, Some(id_right));
    assert!(
        (right_b.anchor_a[0] - 90.0).abs() < 1e-6,
        "the right dimension must stay at x = 90, got {}",
        right_b.anchor_a[0]
    );
    assert!(
        (right_b.measured_value_mm - 16.0).abs() < 1e-9,
        "the right bore is untouched and must still measure 16, got {}",
        right_b.measured_value_mm
    );
    assert!((right_b.residual_mm).abs() < 1e-12);
    assert!(
        !report_b_stale.stale_dimensions.contains(&"bore_right".to_string()),
        "only the edited dimension may be stale: {:?}",
        report_b_stale.stale_dimensions
    );

    // ---- round 2b: the caller re-reads the model values 20 / 16 --------------------------------
    let seeds_b = bore_seeds(id_left, id_right, 20.0, 16.0);
    let report_b = match_dimension_seeds(&solid_b, &seeds_b);
    assert!(
        report_b.stale_dimensions.is_empty(),
        "with the re-read values nothing is stale: {:?}",
        report_b.stale_dimensions
    );
    for (label, expected_x, expected_value) in [("bore_left", 30.0, 20.0), ("bore_right", 90.0, 16.0)] {
        let dimension = report_b
            .dimensions
            .iter()
            .find(|dimension| dimension.label == label)
            .unwrap_or_else(|| panic!("dimension {label} missing"));
        assert!(
            (dimension.anchor_a[0] - expected_x).abs() < 1e-6,
            "{label} must be drawn at x = {expected_x}, got {}",
            dimension.anchor_a[0]
        );
        assert!(
            (dimension.measured_value_mm - expected_value).abs() < 1e-9,
            "{label} must measure {expected_value}, got {}",
            dimension.measured_value_mm
        );
        assert!(
            dimension.residual_mm <= 1e-9,
            "{label} residual {}",
            dimension.residual_mm
        );
    }

    // ---- the value path would have swapped them: prove the two paths differ -------------------
    // Without a target the two Ø16 seeds are indistinguishable and bind by value to whatever the
    // candidate order is; with a target they bind to their own face. That difference is the fix.
    let value_only = vec![
        DimensionSeed::parameter("bore_left", 16.0).with_kind(DrawingDimensionKind::Diameter),
        DimensionSeed::parameter("bore_right", 16.0).with_kind(DrawingDimensionKind::Diameter),
    ];
    let report_value = match_dimension_seeds(&solid_b, &value_only);
    let mut evidence: Vec<String> = Vec::new();
    evidence.push(format!(
        "build A: id_left={} x={:.6} / id_right={} x={:.6} (two identical Ø16 bores)",
        id_left.to_hex(),
        x_left_a,
        id_right.to_hex(),
        x_right_a
    ));
    for (round, report) in [
        ("A seeds 16/16", &report_a),
        ("B stale 16/16", &report_b_stale),
        ("B fresh 20/16", &report_b),
    ] {
        for dimension in &report.dimensions {
            evidence.push(format!(
                "{round}: label={} binding={} id={} anchor_x={:.6} measured={:.6} model={:.6} residual={:.6} kind={:?}",
                dimension.label,
                dimension.binding.label(),
                dimension
                    .persistent_id
                    .map(|id| id.to_hex())
                    .unwrap_or_else(|| "-".to_string()),
                dimension.anchor_a[0],
                dimension.measured_value_mm,
                dimension.value_mm,
                dimension.residual_mm,
                dimension.kind
            ));
        }
        evidence.push(format!(
            "{round}: stale={:?} unmatched={:?} lost={:?}",
            report.stale_dimensions, report.unmatched_seeds, report.lost_targets
        ));
    }
    evidence.push(format!(
        "value-only control on build B: dimensions={} (labels {:?})",
        report_value.dimensions.len(),
        report_value
            .dimensions
            .iter()
            .map(|dimension| dimension.label.clone())
            .collect::<Vec<_>>()
    ));
    write_evidence(&evidence);
    assert!(
        report_value
            .dimensions
            .iter()
            .all(|dimension| dimension.binding == DimensionBinding::Value && dimension.persistent_id.is_none()),
        "a seed without a target is a value match and carries no name"
    );
    // On build B exactly one Ø16 bore is left, so the value path can only place ONE of the two
    // dimensions — the other has nothing to match. A value matcher therefore cannot reproduce the
    // TNP result, which is what makes this criterion falsifiable.
    assert_eq!(
        report_value.dimensions.len(),
        1,
        "the value path can only find the single surviving Ø16 bore: {:?}",
        report_value
            .dimensions
            .iter()
            .map(|dimension| dimension.label.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn tnp_target_that_disappears_is_reported_not_remapped() {
    let solid_a = plate_with_two_bores(8.0, 8.0);
    let walls = bore_walls(&solid_a);
    let (id_left, _) = walls[0];
    let (id_right, _) = walls[1];
    let seeds = bore_seeds(id_left, id_right, 16.0, 16.0);

    // Rebuild with the left bore deleted. WP-18.3 hashes the signature *population* into the name,
    // so deleting one of two bores invalidates BOTH names (a "one bore wall" population is not the
    // same class as a "two bore wall" population). The honest outcome is therefore: both dimensions
    // are reported lost, and **none** of them silently re-binds by value onto the surviving Ø16 bore.
    let solid_b = plate_with_right_bore_only();
    let report = match_dimension_seeds(&solid_b, &seeds);
    assert_eq!(
        report.lost_targets.len(),
        2,
        "both names must be reported lost, got {:?}",
        report.lost_targets
    );
    for (lost, expected_label, expected_id) in [
        (&report.lost_targets[0], "bore_left", id_left),
        (&report.lost_targets[1], "bore_right", id_right),
    ] {
        assert_eq!(lost.label, expected_label);
        assert_eq!(lost.persistent_id, Some(expected_id));
        assert!(
            lost.reason.contains("not present in the rebuilt solid"),
            "the refusal must say the name is gone, got `{}`",
            lost.reason
        );
    }
    // Nothing slid onto the surviving bore: the value path would have produced one Ø16 dimension
    // (the surviving bore measures exactly 16), and it produced none.
    assert!(
        report.dimensions.is_empty(),
        "a lost name must not become a value match: {:?}",
        report
            .dimensions
            .iter()
            .map(|dimension| (dimension.label.clone(), dimension.anchor_a[0]))
            .collect::<Vec<_>>()
    );
    assert!(report.unmatched_seeds.contains(&"bore_left".to_string()));
    assert!(report.unmatched_seeds.contains(&"bore_right".to_string()));
    // Control: the value path on the same rebuilt solid DOES find the surviving Ø16 bore — that is
    // exactly the false association the TNP path refuses.
    let value_only = vec![DimensionSeed::parameter("bore_right", 16.0).with_kind(DrawingDimensionKind::Diameter)];
    let value_report = match_dimension_seeds(&solid_b, &value_only);
    assert_eq!(
        value_report.dimensions.len(),
        1,
        "the control must show a value match is available on the rebuilt solid"
    );
    assert!((value_report.dimensions[0].anchor_a[0] - 90.0).abs() < 1e-6);
    let mut loss_evidence = vec![format!(
        "left bore deleted: lost={:?} dims={:?} value-only control dims={}",
        report
            .lost_targets
            .iter()
            .map(|lost| (lost.label.clone(), lost.persistent_id.map(|id| id.to_hex())))
            .collect::<Vec<_>>(),
        report
            .dimensions
            .iter()
            .map(|dimension| (dimension.label.clone(), dimension.anchor_a[0]))
            .collect::<Vec<_>>(),
        value_report.dimensions.len()
    )];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/waves/WP-21.2/raw");
    std::fs::create_dir_all(&dir).expect("evidence directory");
    std::fs::write(dir.join("wp_21_2_lost.log"), loss_evidence.pop().unwrap()).expect("evidence file");
}

#[test]
fn a_face_target_measures_the_face_itself_after_a_plate_resize() {
    // A planar face target measures the face's own extent along a world axis; resizing the plate
    // moves the measurement and keeps the name.
    let solid_a = plate_with_two_bores(8.0, 8.0);
    let ids_a = SolidPersistentIds::build(&solid_a);
    let top = solid_a
        .faces
        .iter()
        .find(|face| matches!(&face.surface, AnalyticalSurface::Plane { normal, .. } if normal[2] > 0.999))
        .expect("the +Z face");
    let id_top = ids_a.face_persistent_id(top.face_id).expect("a persistent id");
    let seed = DimensionSeed::parameter("plate_length", 120.0)
        .with_kind(DrawingDimensionKind::Horizontal)
        .at_face(id_top, DimensionMeasure::ExtentAlong { axis: 0 })
        .expect("an extent is measured on a face");
    let report_a = match_dimension_seeds(&solid_a, std::slice::from_ref(&seed));
    assert_eq!(report_a.dimensions.len(), 1);
    assert!((report_a.dimensions[0].measured_value_mm - 120.0).abs() < 1e-6);
    assert_eq!(report_a.dimensions[0].kind, DrawingDimensionKind::Horizontal);

    // Same name, longer plate (same topology: two bores, same faces): the dimension follows the
    // topology, not the old number.
    let longer = plate_with_two_bores_of_length(150.0, 8.0, 8.0);
    let report_b = match_dimension_seeds(&longer, std::slice::from_ref(&seed));
    assert_eq!(report_b.dimensions.len(), 1);
    assert!(
        (report_b.dimensions[0].measured_value_mm - 150.0).abs() < 1e-6,
        "the +Z face is 150 mm long after the resize, measured {}",
        report_b.dimensions[0].measured_value_mm
    );
    assert_eq!(report_b.dimensions[0].persistent_id, Some(id_top));
    assert!(
        report_b.stale_dimensions.contains(&"plate_length".to_string()),
        "the model still says 120 while the geometry says 150: {:?}",
        report_b.stale_dimensions
    );
}
