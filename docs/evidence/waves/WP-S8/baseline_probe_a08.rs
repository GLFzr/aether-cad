//! WP-S8 A08 proven-red case — runs (and fails) against unfixed master.
use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_parser::StepPart21Parser;
use aether_kernel::tessellator::HybridGeometryKernel;

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs().max(1e-12)
}

#[test]
fn step_roundtrip_rel_error_below_1e6() {
    let kernel = HybridGeometryKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let bore = kernel.create_cylinder(12.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore").unwrap();
    let drilled = kernel.boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drilled").unwrap();
    let tool = kernel.create_box(20.0, 20.0, 20.0, "pocket_tool").unwrap();
    let tool = kernel.translate_solid(tool, [50.0, 30.0, 15.0], "pocket_tool").unwrap();
    let handle = kernel
        .boolean_op(drilled, tool, ConstructiveOpKind::BooleanSubtract, "pocket_into_hole_wall")
        .unwrap();
    let st = kernel.get_solid(handle).unwrap();
    let in_memory = st.solid.volume_mm3;
    let step = kernel.write_step(handle).unwrap();
    let text = std::str::from_utf8(&step).unwrap();
    let parsed = StepPart21Parser::parse_stp_to_solid(text).unwrap();
    println!("validate_closed_manifold = {:?}", parsed.validate_closed_manifold());
    let reimported = tessellate_exact_brep_to_solid(&parsed);
    let relative = rel(reimported.volume_mm3, in_memory);
    println!(
        "A08 baseline: in_memory={in_memory:.6} reimported={:.6} relative={relative:.6e} watertight={}",
        reimported.volume_mm3, reimported.is_watertight
    );
    assert!(
        relative <= 1e-6,
        "STEP write+reparse changed the volume: in memory {in_memory:.6} mm^3, re-parsed {:.6} mm^3, \
         relative error {relative:.3e} > 1e-6 (register A08)",
        reimported.volume_mm3
    );
}
