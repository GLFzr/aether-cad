//! WP-21.2 · a **scalar collision** must be refused, never silently resolved.
//!
//! This file deliberately uses only the pre-existing public surface of `match_dimension_seeds`
//! (`dimensions`, `unmatched_seeds`, `candidate_count`, `tolerance_mm`), so it is a **behavioural**
//! red on the pre-WP-21.2 baseline rather than a compile error: on the baseline a Ø40 bore on a
//! 40 mm thick plate produced a dimension that measured the plate thickness, with residual 0 and no
//! warning — the "value happens to be equal" false association this work package exists to remove.
//!
//! After WP-21.2 the same call produces **no** dimension and names the seed in `unmatched_seeds`,
//! and a second test proves the ordinary, unambiguous path is unchanged.
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::BRepSolid;
use aether_kernel::hlr_drafting::{match_dimension_seeds, DimensionSeed};
use aether_kernel::tessellator::HybridGeometryKernel;

/// 120 × 90 × 40 plate with a Ø40 through bore along Z at (60, 45).
///
/// The bore diameter (40) and the plate thickness (40) are the **same number**: a value matcher
/// cannot tell `hole_d = 40` from `T = 40`.
fn plate_with_a_bore_matching_its_thickness() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    let tool = kernel
        .create_cylinder(20.0, 60.0, [60.0, 45.0, -10.0], [0.0, 0.0, 1.0], "bore")
        .expect("bore tool");
    let handle = kernel
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "bore_cut")
        .expect("bore cut");
    kernel.get_solid(handle).expect("solid").solid.clone()
}

/// 120 × 90 × 40 plate with a Ø16 through bore along Z at (60, 45): no value collides.
fn plate_with_a_distinct_bore() -> BRepSolid {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(120.0, 90.0, 40.0, "plate").expect("box");
    let tool = kernel
        .create_cylinder(8.0, 60.0, [60.0, 45.0, -10.0], [0.0, 0.0, 1.0], "bore")
        .expect("bore tool");
    let handle = kernel
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "bore_cut")
        .expect("bore cut");
    kernel.get_solid(handle).expect("solid").solid.clone()
}

#[test]
fn value_collision_between_a_bore_and_the_plate_thickness_is_refused() {
    let solid = plate_with_a_bore_matching_its_thickness();
    let seeds = vec![DimensionSeed::parameter("hole_d", 40.0)];
    let report = match_dimension_seeds(&solid, &seeds);
    assert!(
        !report.dimensions.is_empty() || !report.unmatched_seeds.is_empty(),
        "control: the matcher must answer something"
    );
    // A Ø40 bore on a 40 mm plate: the number 40 is both the bore diameter and the plate thickness.
    // Binding either one silently is a false association (the drawing would dimension a hole as the
    // plate thickness), so the seed must be refused and named.
    assert!(
        report.dimensions.is_empty(),
        "a seed whose value collides across two different kinds of quantity must not bind: got {:?}",
        report
            .dimensions
            .iter()
            .map(|dimension| (dimension.label.clone(), dimension.kind, dimension.measured_value_mm))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        report.unmatched_seeds,
        vec!["hole_d".to_string()],
        "the refused seed must be named in unmatched_seeds"
    );
    assert!(
        report.candidate_count > 1,
        "the fixture must really carry several measured quantities (candidates = {})",
        report.candidate_count
    );
}

#[test]
fn an_unambiguous_seed_still_binds_by_value() {
    // The ordinary path must keep working: no two quantities share a value, so every seed binds and
    // every dimension is 1e-6-exact against the re-measured 3D geometry.
    let solid = plate_with_a_distinct_bore();
    let seeds = vec![
        DimensionSeed::parameter("L", 120.0),
        DimensionSeed::parameter("W", 90.0),
        DimensionSeed::parameter("T", 40.0),
        DimensionSeed::parameter("hole_d", 16.0),
    ];
    let report = match_dimension_seeds(&solid, &seeds);
    assert!(
        report.unmatched_seeds.is_empty(),
        "an unambiguous drawing must bind every seed, unmatched: {:?}",
        report.unmatched_seeds
    );
    assert_eq!(report.dimensions.len(), 4, "{:?}", report.dimensions);
    for dimension in &report.dimensions {
        assert!(
            dimension.residual_mm <= 1e-6,
            "dimension {} residual {}",
            dimension.label,
            dimension.residual_mm
        );
    }
    let bore = report
        .dimensions
        .iter()
        .find(|dimension| dimension.label == "hole_d")
        .expect("the bore dimension");
    assert!(
        matches!(bore.kind, aether_kernel::hlr_drafting::DrawingDimensionKind::Diameter),
        "a Ø16 bore must be drawn as a diameter, got {:?}",
        bore.kind
    );
    assert!((bore.measured_value_mm - 16.0).abs() < 1e-9);
}
