//! The watertight proxy boundary (contract D6, plan T2 step 3).
//!
//! `is_watertight` is only `Solid::sew(iter_face(), 1e-6).is_ok()` — "the faces sew into exactly
//! one closed shell". That is correct for single-shell bodies and gives a **known false negative**
//! for multi-shell bodies (a part with an inner cavity). The shelled cases need the OCCT shell
//! operation, which T3 owns and which is not reachable through the public trait yet, so they live
//! in the crate's own unit tests (`src/metrics.rs`, `mod watertight_shell_cases`). This integration
//! test covers what the public trait can build today and asserts that the false negative is
//! documented where the proxy is defined.
#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;
use aether_kernel_occt::OcctKernel;

/// A closed box must sew into one closed shell — the proxy's true-positive case.
#[test]
fn a_closed_box_is_watertight() {
    let kernel = OcctKernel::new();
    let handle = kernel.create_box(100.0, 80.0, 50.0, "box").unwrap();
    let metrics = kernel.solid_metrics(handle).unwrap();
    // Independent invariant first: a watertight claim is meaningless without a correct body.
    let relative = (metrics.volume_mm3 - 400_000.0).abs() / 400_000.0;
    assert!(
        relative < 1e-12,
        "box volume {:.15e} != 400000 (relative {relative:.3e})",
        metrics.volume_mm3
    );
    println!(
        "[T2] closed box volume_mm3 = {:.15e}, is_watertight = {}",
        metrics.volume_mm3, metrics.is_watertight
    );
    assert!(
        metrics.is_watertight,
        "a closed box must sew into exactly one closed shell"
    );
}

/// Contract D6.1: the proxy is documented as a single closed-shell heuristic that produces a
/// false negative on multi-shell bodies. Assert the declaration exists where the proxy is built —
/// a limit nobody wrote down is a limit that will be mistaken for a bug report later.
#[test]
fn the_watertight_proxy_documents_its_false_negative() {
    let source = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/metrics.rs"));
    assert!(
        source.contains("false negative") || source.contains("假阴性"),
        "src/metrics.rs must document the false-negative behaviour of the watertight proxy"
    );
    assert!(
        source.contains("single closed-shell"),
        "src/metrics.rs must state that the proxy means 'single closed-shell'"
    );
}
