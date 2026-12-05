//! WP-K3 — contract v3 **D10** real implementation: `AutoKernel`'s read-only diagnostics.
//!
//! The contract (`docs/evidence/T15.0b_contract.md` §「Contract v3」· D10, machine form
//! `aether_contracts::contract_v3::diagnostics::KernelReadOnlyDiagnostics`) freezes three `&self`
//! accessors and four invariants. The contract crate can only test them against a mock (it does not
//! depend on the kernel), so this file pins the **real** `AutoKernel` implementation:
//!
//! * `fallbacks` / `backend_of` / `with_analytic_solid` are callable through the trait and return
//!   the same answers when repeated (invariant 1: read-only).
//! * `with_analytic_solid` runs the closure only for an analytic-owned handle, hands it the real
//!   `BRepSolid`, and the borrow cannot escape the closure (invariant 2).
//! * an OCCT-owned or unknown handle answers `None` **without running the closure** — never a
//!   re-parsed approximation (invariant 3).
//! * the three accessors are the only read surface added; the state they describe is not changed by
//!   reading it (invariant 4: a fresh handle allocation after the reads proves `next_id` was not
//!   touched, and the OCCT table size proves no result/bridge was allocated).

#![cfg(feature = "occt")]

use std::sync::{Mutex, MutexGuard};

use aether_contracts::contract_v3::diagnostics::KernelReadOnlyDiagnostics;
use aether_contracts::{GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
use aether_kernel::auto_kernel::{AutoKernel, BackendKind};

static OCCT_TEST_LOCK: Mutex<()> = Mutex::new(());

fn occt_test_lock() -> MutexGuard<'static, ()> {
    OCCT_TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

const BOX_VOLUME_MM3: f64 = 400_000.0;

fn top_edge_selector() -> SemanticSelectorContract {
    SemanticSelectorContract {
        domain: TopologyDomain::Edges,
        predicate: SemanticPredicateContract::And(vec![
            SemanticPredicateContract::EdgeParallel {
                axis: [0.0, 1.0, 0.0],
                angle_tol_deg: 0.5,
            },
            SemanticPredicateContract::WithinSphere {
                center: [0.0, 40.0, 50.0],
                radius_mm: 10.0,
            },
        ]),
    }
}

#[test]
fn auto_kernel_read_only_diagnostics_preserve_state() {
    let _serial = occt_test_lock();
    let kernel = AutoKernel::new();
    let base = kernel
        .create_box(100.0, 80.0, 50.0, "probe")
        .expect("analytic base box");
    let (filleted, warning) = kernel
        .apply_fillet(base, &top_edge_selector(), 6.0, "fillet")
        .expect("OCCT-first fillet");
    assert!(warning.is_none());
    // AutoKernel allocates from 1: base = 1, fillet result = 2.
    assert_eq!(base, 1);
    assert_eq!(filleted, 2);

    let fallbacks_before = KernelReadOnlyDiagnostics::fallbacks(&kernel);
    let occt_solids_before = kernel.occt_live_handles();
    assert_eq!(
        KernelReadOnlyDiagnostics::backend_of(&kernel, base),
        Some(BackendKind::Analytic)
    );
    assert_eq!(
        KernelReadOnlyDiagnostics::backend_of(&kernel, filleted),
        Some(BackendKind::Occt)
    );
    assert!(fallbacks_before.is_empty(), "a clean fillet records no fallback");

    // Invariant 1: repeated reads return the same answers and append nothing.
    for round in 0..5 {
        assert_eq!(
            KernelReadOnlyDiagnostics::fallbacks(&kernel),
            fallbacks_before,
            "round {round}: reading the fallback log changed it"
        );
        assert_eq!(
            KernelReadOnlyDiagnostics::backend_of(&kernel, base),
            Some(BackendKind::Analytic)
        );
        assert_eq!(
            KernelReadOnlyDiagnostics::backend_of(&kernel, filleted),
            Some(BackendKind::Occt)
        );
        assert_eq!(KernelReadOnlyDiagnostics::backend_of(&kernel, 999_999), None);

        // Invariant 2: the analytic body is handed over inside the closure and its value is exact.
        let volume = KernelReadOnlyDiagnostics::with_analytic_solid(&kernel, base, |solid| solid.volume_mm3);
        let volume = volume.expect("an analytic-owned handle must expose its B-Rep");
        let relative = (volume - BOX_VOLUME_MM3).abs() / BOX_VOLUME_MM3;
        assert!(
            relative < 1e-12,
            "round {round}: analytic box volume {volume:.9} vs {BOX_VOLUME_MM3:.9}"
        );

        // Invariant 3: an OCCT-owned handle answers `None` and the closure must not run.
        let mut closure_ran = false;
        let refused = KernelReadOnlyDiagnostics::with_analytic_solid(&kernel, filleted, |_solid| {
            closure_ran = true;
            "must not run"
        });
        assert!(
            refused.is_none(),
            "an OCCT-owned handle has no analytic representation (contract D9)"
        );
        assert!(!closure_ran, "the closure must not run for an OCCT-owned handle");

        // Unknown handle: same refusal, no closure.
        let mut unknown_ran = false;
        let unknown = KernelReadOnlyDiagnostics::with_analytic_solid(&kernel, 999_999, |_solid| {
            unknown_ran = true;
        });
        assert!(unknown.is_none());
        assert!(!unknown_ran, "the closure must not run for an unknown handle");
    }

    // Invariant 1/4: the reads inserted/removed nothing — same log, same OCCT table size, and the
    // next allocation continues the sequence at 3 (proving `next_id` was not touched).
    assert_eq!(KernelReadOnlyDiagnostics::fallbacks(&kernel), fallbacks_before);
    assert_eq!(kernel.occt_live_handles(), occt_solids_before);
    let after = kernel
        .create_box(1.0, 1.0, 1.0, "after_reads")
        .expect("box after the diagnostics");
    assert_eq!(after, 3, "read-only accessors must not allocate a handle");
    assert_eq!(
        KernelReadOnlyDiagnostics::backend_of(&kernel, base),
        Some(BackendKind::Analytic),
        "the earlier handle is still analytic-owned after the reads"
    );
    println!(
        "D10 auto_kernel_read_only_diagnostics_preserve_state: 5 read rounds, fallback log {:#?}, \
         OCCT table {} -> {} solid(s), next handle 3",
        fallbacks_before,
        occt_solids_before,
        kernel.occt_live_handles()
    );
}

#[test]
fn analytic_accessor_is_scoped_and_refuses_occt_handles() {
    let _serial = occt_test_lock();
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "probe").expect("box");
    let (filleted, _warning) = kernel
        .apply_fillet(base, &top_edge_selector(), 6.0, "fillet")
        .expect("fillet");

    // The borrowed reference stays inside the closure: the result is owned data (a String copy),
    // and the generic `R` has no lifetime tie to `&BRepSolid` (contract D10 v3 invariant 2).
    let feature_name: Option<String> = KernelReadOnlyDiagnostics::with_analytic_solid(&kernel, base, |solid| {
        // Copy out two scalars; nothing borrowed escapes.
        format!("faces={} volume={:.1}", solid.faces.len(), solid.volume_mm3)
    });
    let feature_name = feature_name.expect("analytic handle must be readable");
    assert!(
        feature_name.starts_with("faces="),
        "unexpected analytic summary: {feature_name}"
    );

    // OCCT-owned handle: no analytic representation, closure must not run (invariant 3).
    let mut occt_closure_ran = false;
    assert!(
        KernelReadOnlyDiagnostics::with_analytic_solid(&kernel, filleted, |_solid| {
            occt_closure_ran = true;
        })
        .is_none()
    );
    assert!(!occt_closure_ran);

    // The OCCT backend still owns the result and still measures it (the refusal is not data loss).
    assert_eq!(
        KernelReadOnlyDiagnostics::backend_of(&kernel, filleted),
        Some(BackendKind::Occt)
    );
    assert!(
        kernel
            .solid_metrics(filleted)
            .expect("OCCT result stays measurable")
            .volume_mm3
            > 0.0
    );
    println!("D10 analytic_accessor_is_scoped_and_refuses_occt_handles: {feature_name}");
}
