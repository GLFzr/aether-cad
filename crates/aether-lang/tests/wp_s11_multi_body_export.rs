//! WP-S11 end-to-end: a model whose two `let` solids are united while **disjoint** must leave the
//! product STEP channel as two bodies — one `MANIFOLD_SOLID_BREP` with its own `CLOSED_SHELL` per
//! connected body (register S11).
//!
//! This is the same model the frozen Gate-S audit case `C-AUDIT-S11-disjoint-shells` evaluates
//! (`docs/evidence/deep_test/models/s10b_union_disjoint.aether`: two disjoint 40 mm cubes,
//! 128,000 mm³ total). The kernel-level witnesses live in
//! `crates/aether-kernel/tests/wp_s11_multi_body_shells.rs`; this test proves the DSL ->
//! evaluator -> kernel -> `write_step` product path carries the partition through unchanged.

use aether_kernel::tessellator::HybridGeometryKernel;
use aether_lang::evaluator::IncrementalDagEvaluator;
use aether_lang::parser::parse_aether_module;

/// Two disjoint 40 mm cubes (one box, one extruded square 100 mm away) merged by `boolean_union`.
const S10B_UNION_DISJOINT_MODEL: &str = r#"
let a = box(dx = 40.0mm, dy = 40.0mm, dz = 40.0mm);
let b = extrude(width = 40.0mm, depth = 40.0mm, distance = 40.0mm,
                origin = [100mm, 0mm, 0mm], normal = [0mm, 0mm, 1mm]);
let both = boolean_union(base = a, tool = b);
"#;

#[test]
fn two_disjoint_lets_united_export_two_shells_end_to_end() {
    let module = parse_aether_module(S10B_UNION_DISJOINT_MODEL).expect("the s10b union model must parse");
    let kernel = HybridGeometryKernel::new();
    let report = IncrementalDagEvaluator::new()
        .evaluate(&module, &kernel)
        .expect("the union of two disjoint `let` solids must evaluate");
    let handle = report.final_handle.expect("the model must produce a final solid");

    let volume = report
        .snapshots
        .last()
        .expect("the union step must be snapshotted")
        .volume_after_mm3;
    assert!(
        (volume - 128_000.0).abs() / 128_000.0 <= 1e-9,
        "the union of two disjoint 40 mm cubes is 128,000 mm^3 in memory, got {volume}"
    );

    let (bytes, honesty) = kernel
        .write_step_with_honesty(handle)
        .expect("a two-body union must export STEP");
    let text = String::from_utf8(bytes).expect("STEP output is UTF-8");
    assert!(
        !honesty.degraded,
        "a union of two disjoint planar boxes exports as exact MANIFOLD_SOLID_BREP, not a degraded mesh: {:?}",
        honesty.degraded_reason
    );

    let manifolds = text.matches("MANIFOLD_SOLID_BREP(").count();
    let shells = text.matches("CLOSED_SHELL(").count();
    assert_eq!(
        manifolds, 2,
        "S11: the product STEP channel must write TWO MANIFOLD_SOLID_BREP for two disjoint bodies, got {manifolds}"
    );
    assert_eq!(
        shells, 2,
        "S11: each body keeps its own CLOSED_SHELL; the two disjoint face sets must not share one shell, got {shells}"
    );
}
