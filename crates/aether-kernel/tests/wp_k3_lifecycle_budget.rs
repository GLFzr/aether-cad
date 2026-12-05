//! WP-K3 — R02 / R03 end-to-end on the **product** kernel (`AutoKernel`).
//!
//! These tests drive the same `AutoKernel` the MCP/HTTP product path uses, with a real analytic
//! base and real OCCT-first features, and pin:
//!
//! * **R04** — 20 OCCT-first features on one analytic base must leave exactly 20 live OCCT solids
//!   (their results). The unfixed code left 40 (results + leaked bridge intermediates); the
//!   reduced `proven_red.json` in `docs/evidence/waves/WP-K3/` records that measurement at
//!   `0f8e5cc`.
//! * **R03** — a request carries a wall-clock budget; once it is exhausted no further step starts,
//!   and the request reports an explicit timeout.
//! * **R02** — when a step fails, the steps that already completed are kept as partial results
//!   together with the failure reason.
//!
//! OCCT process-global state is not safe to initialise from two threads at once, so this binary
//! serialises its tests.

#![cfg(feature = "occt")]

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use aether_contracts::{
    ConstructiveOpKind, GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::auto_kernel::{AutoKernel, BackendKind};
use aether_kernel_occt::budget::{RequestBudget, BUDGET_EXCEEDED_PREFIX};

static OCCT_TEST_LOCK: Mutex<()> = Mutex::new(());

fn occt_test_lock() -> MutexGuard<'static, ()> {
    OCCT_TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Volume removed by a true rolling-ball fillet of radius 6 on one 80 mm long edge.
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;
const BOX_VOLUME_MM3: f64 = 400_000.0;
const FILLETED_VOLUME_MM3: f64 = BOX_VOLUME_MM3 - FILLET_REMOVED_MM3;

fn assert_rel(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

/// The `80 mm` top edge of the box that runs along +Y at `x = 0, z = 50`.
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

/// Waits until `deadline` by real wall-clock time, then returns `handle`.
///
/// Stands in for one measured 83–177 s OCCT feature: the *overrun* is real wall-clock time; only
/// the duration of the geometry work is simulated. Everything that decides the request outcome
/// (the ledger, the stop-before-next-step rule, the timeout classification) is production code.
fn overrun_until_deadline(deadline: Option<Instant>, handle: u64) -> Result<u64, String> {
    let deadline = deadline.ok_or_else(|| "a budgeted request always hands its deadline to the step".to_string())?;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(handle)
}

/// V3 acceptance criterion (R04): 20 OCCT-first features through the **product** `AutoKernel` must
/// not grow the number of bridge intermediates.
///
/// This is deliberately the test that carries the acceptance name. It drives the real routing path
/// (`AutoKernel::apply_fillet` → `bridge_to_occt` → `BridgedHandle`), so reverting the actual fix —
/// the guard's `Drop` that calls `OcctKernel::release_handle` — makes this test fail: every
/// iteration would leave one bridged input in the OCCT table, and the live count would be
/// `2 * (iteration + 1)` instead of `iteration + 1` (review M4). The lower-level primitive test
/// lives under the distinct name `bridge_drop_releases_intermediate` in the OCCT crate.
#[test]
fn no_handle_growth_after_20_bridges() {
    let _serial = occt_test_lock();
    let kernel = AutoKernel::new();
    let base = kernel
        .create_box(100.0, 80.0, 50.0, "probe")
        .expect("the analytic base box must build");
    assert_eq!(
        kernel.backend_of(base),
        Some(BackendKind::Analytic),
        "the analytic backend owns a plain box"
    );
    assert_eq!(
        kernel.occt_live_handles(),
        0,
        "no OCCT solid exists before the first bridge"
    );

    for iteration in 0..20 {
        let (filleted, warning) = kernel
            .apply_fillet(base, &top_edge_selector(), 6.0, "fillet")
            .unwrap_or_else(|error| panic!("iteration {iteration}: the OCCT-first fillet must succeed: {error}"));
        assert!(
            warning.is_none(),
            "contract D15.1: an OCCT success never carries a healing warning"
        );
        assert_eq!(
            kernel.backend_of(filleted),
            Some(BackendKind::Occt),
            "iteration {iteration}: the true rolling-ball fillet is OCCT-owned"
        );
        // R04: exactly one new live OCCT solid per feature — its result. The bridged input must be
        // gone; otherwise the count would be 2 x (iteration + 1).
        let live = kernel.occt_live_handles();
        let expected_results = iteration + 1;
        assert_eq!(
            live - expected_results,
            0,
            "iteration {iteration}: {} bridge intermediate(s) leaked (live OCCT solids {live}, expected \
             only the {expected_results} result(s))",
            live - expected_results
        );
        assert_eq!(
            live, expected_results,
            "iteration {iteration}: the bridge intermediate leaked (expected {expected_results} live OCCT solid(s))"
        );
        let metrics = kernel.solid_metrics(filleted).expect("the result must be measurable");
        assert_rel(
            metrics.volume_mm3,
            FILLETED_VOLUME_MM3,
            1e-6,
            "filleted volume measured after the bridge input was released",
        );
    }

    let live_after_20 = kernel.occt_live_handles();
    assert_eq!(
        live_after_20, 20,
        "after 20 OCCT-first features the OCCT table must hold exactly the 20 results (no bridges)"
    );
    println!(
        "R04 no_handle_growth_after_20_bridges: 20 OCCT-first features through AutoKernel -> \
         {live_after_20} live OCCT solid(s) (20 results + 0 leaked bridge intermediates)"
    );

    // A *failing* OCCT-first feature must release its bridge on the error path too. `apply_chamfer`
    // has no analytic fallback (contract D15.4/D16 #12), so an OCCT refusal is final.
    let before = kernel.occt_live_handles();
    let error = kernel
        .apply_chamfer(base, &top_edge_selector(), 500.0, "bad_chamfer")
        .expect_err("a 500 mm chamfer on a 100 x 80 x 50 body must fail");
    assert!(
        error.to_lowercase().contains("chamfer"),
        "the failure must be the chamfer's own: {error}"
    );
    assert_eq!(
        kernel.occt_live_handles(),
        before,
        "the failed chamfer leaked its bridge intermediate"
    );

    // The boolean bridge path releases its analytic operand as well.
    let tool = kernel.create_box(40.0, 40.0, 60.0, "tool").expect("tool box");
    let (owner, _) = kernel
        .apply_fillet(base, &top_edge_selector(), 6.0, "owner")
        .expect("owner fillet");
    let before_boolean = kernel.occt_live_handles();
    let difference = kernel
        .boolean_op(owner, tool, ConstructiveOpKind::BooleanSubtract, "boolean")
        .expect("subtracting the analytic tool from the OCCT owner must succeed through the bridge");
    assert_eq!(kernel.backend_of(difference), Some(BackendKind::Occt));
    assert_eq!(
        kernel.occt_live_handles(),
        before_boolean + 1,
        "the boolean bridged the analytic tool and must release it; only the result may be new"
    );
}

#[test]
fn timeout_returns_partial_and_error() {
    let _serial = occt_test_lock();
    let kernel = AutoKernel::new();
    let mut request = kernel.request(RequestBudget::from_millis(400));

    // Step 1: a real analytic solid.
    let base = request
        .run_step("create_box", |_deadline| kernel.create_box(100.0, 80.0, 50.0, "probe"))
        .expect("the first step must fit the budget");

    // Step 2: a real OCCT-first feature, deadline-aware.
    let filleted = request
        .run_step("apply_fillet", |deadline| {
            kernel
                .apply_fillet_with_deadline(base, &top_edge_selector(), 6.0, "fillet", deadline)
                .map(|(handle, warning)| {
                    assert!(warning.is_none(), "contract D15.1: OCCT never self-heals");
                    handle
                })
        })
        .expect("the fillet must fit the budget");

    // Step 3: the long OCCT feature's real wall-clock overrun of the request budget.
    let overran = request
        .run_step("long_occt_feature_stand_in", |deadline| {
            overrun_until_deadline(deadline, filleted)
        })
        .expect("a step that completed still returns its result");

    // Step 4: over budget — the kernel must refuse to start it.
    let refused = request
        .run_step("apply_chamfer", |deadline| {
            kernel.apply_chamfer_with_deadline(overran, &top_edge_selector(), 1.0, "chamfer", deadline)
        })
        .expect_err("no further step may start once the request budget is exhausted");
    assert!(
        refused.contains(BUDGET_EXCEEDED_PREFIX),
        "the refusal must name the exhausted request budget, got: {refused}"
    );

    // R02/R03: partial results + explicit error, never a bare `Err`.
    let outcome = request.finish();
    assert!(outcome.timed_out, "a wall-clock overrun must be reported as a timeout");
    assert!(!outcome.cancelled);
    assert_eq!(outcome.completed.len(), 3, "all three completed steps must be kept");
    assert_eq!(outcome.completed_handles(), vec![base, filleted, overran]);
    assert_eq!(outcome.last_handle(), Some(overran));
    let error = outcome
        .error()
        .expect("a timed-out request must carry an explicit error");
    assert!(error.contains(BUDGET_EXCEEDED_PREFIX), "got: {error}");

    // The partial results are real, usable geometry.
    let metrics = kernel
        .solid_metrics(filleted)
        .expect("the completed fillet must still be usable");
    assert_rel(metrics.volume_mm3, FILLETED_VOLUME_MM3, 1e-6, "partial-result volume");
    // R04 + R03: the timeout path left exactly one OCCT-owned solid (the fillet result); no bridge.
    assert_eq!(
        kernel.occt_live_handles(),
        1,
        "the timed-out request leaked an OCCT solid"
    );
    println!(
        "R03 timeout_returns_partial_and_error: completed {} step(s), timed_out={}, error={}",
        outcome.completed.len(),
        outcome.timed_out,
        error
    );
}

#[test]
fn failure_returns_partial_results_and_error() {
    let _serial = occt_test_lock();
    let kernel = AutoKernel::new();
    let mut request = kernel.request(RequestBudget::from_millis(30_000));

    let base = request
        .run_step("create_box", |_deadline| kernel.create_box(100.0, 80.0, 50.0, "probe"))
        .expect("the box must build");
    // A second successful step, so the failure happens mid-chain (not on the first step).
    let moved = request
        .run_step("translate_solid", |_deadline| {
            kernel.translate_solid(base, [10.0, 0.0, 0.0], "move")
        })
        .expect("the translate must succeed");

    // A chamfer far larger than the body: a real OCCT failure with no analytic fallback
    // (contract D15.4/D16 #12), not a timeout. A 60 mm *fillet* would instead self-heal on the
    // analytic backend (contract D15.2) and legitimately succeed with a warning.
    let failure = request
        .run_step("apply_chamfer", |deadline| {
            kernel.apply_chamfer_with_deadline(moved, &top_edge_selector(), 500.0, "chamfer", deadline)
        })
        .expect_err("a 500 mm chamfer on a 100 x 80 x 50 body must fail");
    assert!(
        !failure.contains(BUDGET_EXCEEDED_PREFIX),
        "this must be a geometry failure, not a budget failure: {failure}"
    );

    // R02: the steps completed before the failure survive with an explicit reason.
    let outcome = request.finish();
    assert!(
        !outcome.timed_out,
        "a geometry failure must not be reported as a timeout"
    );
    assert_eq!(
        outcome.completed_handles(),
        vec![base, moved],
        "steps completed before the failure must be kept as partial results"
    );
    let error = outcome
        .error()
        .expect("the failed request must carry the backend's error");
    assert!(
        error.to_lowercase().contains("chamfer"),
        "the recorded error must be the chamfer's own diagnosis, got: {error}"
    );
    // The kept result is live geometry, and the failing feature did not leak its bridge.
    assert_rel(
        kernel
            .solid_metrics(moved)
            .expect("kept result must be usable")
            .volume_mm3,
        BOX_VOLUME_MM3,
        1e-12,
        "kept partial-result volume (translate preserves volume)",
    );
    assert_eq!(
        kernel.occt_live_handles(),
        0,
        "the failed chamfer leaked its bridge intermediate (the base was analytic)"
    );
    println!(
        "R02 failure_returns_partial_results_and_error: kept {} step(s) after the failure; error={}",
        outcome.completed.len(),
        error
    );
}

#[test]
fn occt_feature_refuses_an_expired_request_deadline_without_allocating() {
    let _serial = occt_test_lock();
    let kernel = AutoKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "probe").expect("box");
    let past = Instant::now() - Duration::from_millis(1);

    let fillet_error = kernel
        .apply_fillet_with_deadline(base, &top_edge_selector(), 6.0, "fillet", Some(past))
        .expect_err("an expired request deadline must refuse the fillet");
    assert!(fillet_error.contains(BUDGET_EXCEEDED_PREFIX), "got: {fillet_error}");

    let chamfer_error = kernel
        .apply_chamfer_with_deadline(base, &top_edge_selector(), 1.0, "chamfer", Some(past))
        .expect_err("an expired request deadline must refuse the chamfer");
    assert!(chamfer_error.contains(BUDGET_EXCEEDED_PREFIX), "got: {chamfer_error}");

    let boolean_error = kernel
        .boolean_op_with_deadline(base, base, ConstructiveOpKind::BooleanSubtract, "boolean", Some(past))
        .expect_err("an expired request deadline must refuse the boolean");
    assert!(boolean_error.contains(BUDGET_EXCEEDED_PREFIX), "got: {boolean_error}");

    assert_eq!(
        kernel.occt_live_handles(),
        0,
        "a refused OCCT-first request must not allocate a bridge intermediate or a result (R03 + R04)"
    );
    println!("R03 occt_feature_refuses_an_expired_request_deadline_without_allocating: no OCCT solid allocated");
}
