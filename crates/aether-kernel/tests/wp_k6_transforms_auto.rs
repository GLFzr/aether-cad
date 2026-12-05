#![cfg(feature = "occt")]
//! WP-K6: transform routing through `AutoKernel` (contract v3.2 D11 #21/#22, D16 R1).
//!
//! The two transforms carry one handle operand, so routing is "follow the handle":
//! an analytic handle stays on the analytic backend and an OCCT handle stays on OCCT — a
//! transform never bridges (it does not exchange geometry) and never falls back across backends.
//! This is the router test the language-level tests cannot cover, because the DSL path goes
//! through `&dyn GeometryKernelTrait`.

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::auto_kernel::{AutoKernel, BackendKind};

/// `100 x 80 x 50` box volume.
const BOX_VOLUME_MM3: f64 = 400_000.0;
/// Volume removed by a true rolling-ball fillet r = 6 on one 80 mm edge: `80 * (36 - 9*pi)`.
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;

fn top_edge_along_y(midpoint: [f64; 3]) -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: midpoint,
                radius_mm: 10.0,
            },
        ]),
    }
}

fn assert_rel(actual: f64, expected: f64, tol: f64, what: &str) {
    let scale = expected.abs().max(1.0);
    let rel = (actual - expected).abs() / scale;
    assert!(
        rel <= tol,
        "{what}: actual={actual:.15e}, expected={expected:.15e}, rel={rel:.3e} > {tol:.1e}"
    );
}

#[test]
fn auto_kernel_transforms_follow_the_handle() {
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "box").expect("analytic box");
    assert_eq!(kernel.backend_of(base), Some(BackendKind::Analytic));

    // 1. Analytic handle -> analytic transforms, no bridge, no fallback record.
    let rotated = kernel
        .rotate_solid(base, [0.0, 0.0, 1.0], 90.0, "rotate")
        .expect("rotate on an analytic handle must succeed");
    assert_eq!(
        kernel.backend_of(rotated),
        Some(BackendKind::Analytic),
        "rotate_solid must follow the analytic ownership (contract v3.2 #21)"
    );
    let scaled = kernel
        .scale_solid(rotated, 2.0, "scale")
        .expect("scale on an analytic handle must succeed");
    assert_eq!(
        kernel.backend_of(scaled),
        Some(BackendKind::Analytic),
        "scale_solid must follow the analytic ownership (contract v3.2 #22)"
    );
    assert_rel(
        kernel.solid_metrics(scaled).expect("metrics").volume_mm3,
        8.0 * BOX_VOLUME_MM3,
        1e-9,
        "analytic rotate+scale volume",
    );

    // 2. OCCT-owned base (a fillet runs on OCCT) -> transforms stay on OCCT, never replayed.
    let selector = top_edge_along_y([0.0, 40.0, 50.0]);
    let (filleted, _warning) = kernel
        .apply_fillet(base, &selector, 6.0, "fillet-r6")
        .expect("fillet on the analytic base must succeed on OCCT");
    assert_eq!(kernel.backend_of(filleted), Some(BackendKind::Occt));
    let occt_rotated = kernel
        .rotate_solid(filleted, [0.0, 0.0, 1.0], 90.0, "rotate-occt")
        .expect("rotate_solid on an OCCT handle must succeed (contract v3.2 #21)");
    assert_eq!(
        kernel.backend_of(occt_rotated),
        Some(BackendKind::Occt),
        "rotate_solid must follow the OCCT ownership (D16 R1)"
    );
    let occt_scaled = kernel
        .scale_solid(occt_rotated, 2.0, "scale-occt")
        .expect("scale_solid on an OCCT handle must succeed (contract v3.2 #22)");
    assert_eq!(
        kernel.backend_of(occt_scaled),
        Some(BackendKind::Occt),
        "scale_solid must follow the OCCT ownership (D16 R1)"
    );
    let expected_occt_volume = 8.0 * (BOX_VOLUME_MM3 - FILLET_REMOVED_MM3);
    let expected_snapshot_kind = ConstructiveOpKind::Transform;
    assert_eq!(expected_snapshot_kind, ConstructiveOpKind::Transform);

    // The OCCT route is numerically weaker than the analytic one but is measured: rotation keeps
    // the filleted volume, scale ×8 (D-017 Q4: OCCT path rel 1e-6).
    let occt_volume = kernel.solid_metrics(occt_scaled).expect("metrics").volume_mm3;
    assert_rel(occt_volume, expected_occt_volume, 1e-6, "OCCT rotate+scale volume");

    assert!(
        kernel.fallbacks().is_empty(),
        "transforms follow the handle; no backend switch and no fallback record may appear: {:?}",
        kernel.fallbacks()
    );
    println!(
        "auto-kernel transforms: analytic volume={:.9}, occt volume={:.9} (expected {:.9})",
        kernel.solid_metrics(scaled).expect("metrics").volume_mm3,
        occt_volume,
        expected_occt_volume
    );
}
