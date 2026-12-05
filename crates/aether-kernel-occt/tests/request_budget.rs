//! R02 / R03 — request-level wall-clock budget and partial-result ledger on the OCCT kernel.
//!
//! The independent exam measured 83–177 s OCCT evaluations that failed with **0 snapshots**
//! (register R02/R03). Two behaviours are pinned here at the backend that owns the long operations:
//!
//! * **R03** — a [`BudgetedRequest`] carries a wall-clock [`RequestBudget`]; the deadline-aware
//!   operations refuse to start the expensive OCCT stage once the deadline has passed, and a step
//!   that overruns the budget ends the request with an explicit timeout error instead of letting
//!   the caller burn more time.
//! * **R02** — when a step fails (or the budget runs out) the completed steps are **kept** in
//!   [`RequestOutcome::completed`] together with the explicit error. A bare `Err` that discards
//!   completed work is exactly the defect.
//!
//! The overrun in [`timeout_returns_partial_and_error`] is real wall-clock time; what is simulated
//! is only the duration of one OCCT feature (a genuine 83–177 s call does not belong in a unit
//! test). Everything else — the box, the true rolling-ball fillet, the failure, the deadline
//! checks inside `OcctKernel` — is the production path.
//!
//! OCCT process-global state is not thread-safe to initialise from two tests at once, so this
//! binary serialises its tests.

#![cfg(feature = "occt")]

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use aether_contracts::{GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
use aether_kernel_occt::budget::{RequestBudget, BUDGET_EXCEEDED_PREFIX, REQUEST_CANCELLED_PREFIX};
use aether_kernel_occt::OcctKernel;

static OCCT_TEST_LOCK: Mutex<()> = Mutex::new(());

fn occt_test_lock() -> MutexGuard<'static, ()> {
    OCCT_TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Volume removed by a true rolling-ball fillet of radius 6 on one 80 mm edge.
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;
const FILLETED_VOLUME_MM3: f64 = 400_000.0 - FILLET_REMOVED_MM3;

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
/// Stands in for one measured 83–177 s OCCT feature: the *overrun* is real, only the duration of
/// the geometry work is simulated. The budget logic under test (the ledger, the "stop before the
/// next step" rule and the timeout classification) is the production code.
fn overrun_until_deadline(deadline: Option<Instant>, handle: u64) -> Result<u64, String> {
    let deadline = deadline.ok_or_else(|| "a budgeted request always hands its deadline to the step".to_string())?;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(handle)
}

#[test]
fn timeout_returns_partial_and_error() {
    let _serial = occt_test_lock();
    let kernel = OcctKernel::new();
    let mut request = kernel.request(RequestBudget::from_millis(400));

    // Step 1: a real solid.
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

    // Step 3: the long OCCT feature — real wall-clock overrun of the request budget.
    let overran = request
        .run_step("long_occt_feature_stand_in", |deadline| {
            overrun_until_deadline(deadline, filleted)
        })
        .expect("a step that completed still returns its result");

    // Step 4: the request is over budget, so it must be refused *before* it starts.
    let refused = request
        .run_step("apply_chamfer", |deadline| {
            kernel.apply_chamfer_with_deadline(overran, &top_edge_selector(), 1.0, "chamfer", deadline)
        })
        .expect_err("no further step may start once the request budget is exhausted");
    assert!(
        refused.contains(BUDGET_EXCEEDED_PREFIX),
        "the refusal must name the exhausted request budget, got: {refused}"
    );

    // R02/R03: partial results + explicit error, never an empty failure.
    let outcome = request.finish();
    assert!(outcome.timed_out, "a wall-clock overrun must be reported as a timeout");
    assert!(!outcome.cancelled);
    assert_eq!(
        outcome.completed.len(),
        3,
        "the three steps that completed must be kept as partial results"
    );
    assert_eq!(outcome.completed_handles(), vec![base, filleted, overran]);
    assert_eq!(outcome.last_handle(), Some(overran));
    let error = outcome
        .error()
        .expect("a timed-out request must carry an explicit error");
    assert!(error.contains(BUDGET_EXCEEDED_PREFIX), "got: {error}");

    // The partial results are real, live geometry — not placeholders.
    let metrics = kernel
        .solid_metrics(filleted)
        .expect("the completed fillet must still be usable");
    let relative = (metrics.volume_mm3 - FILLETED_VOLUME_MM3).abs() / FILLETED_VOLUME_MM3;
    assert!(
        relative < 1e-6,
        "partial-result volume {:.9} vs {:.9}",
        metrics.volume_mm3,
        FILLETED_VOLUME_MM3
    );
    // The OCCT backend owns the base box (step 1) and the fillet result (step 2): 2 solids. The
    // timeout path must not add a bridged intermediate on top of them.
    assert_eq!(
        kernel.handle_count(),
        2,
        "the timeout path leaked an OCCT solid (expected exactly base + fillet result)"
    );
    println!(
        "R03 timeout_returns_partial_and_error: completed {} step(s), timed_out={}, error={}",
        outcome.completed.len(),
        outcome.timed_out,
        outcome.error().unwrap()
    );
}

#[test]
fn failure_returns_partial_results_and_error() {
    let _serial = occt_test_lock();
    let kernel = OcctKernel::new();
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

    // A rolling-ball fillet with a radius far larger than the body: a real OCCT failure, not a
    // timeout (the straight box edges resolve normally; the fillet itself cannot fit).
    let failure = request
        .run_step("apply_fillet", |deadline| {
            kernel
                .apply_fillet_with_deadline(moved, &top_edge_selector(), 60.0, "fillet", deadline)
                .map(|(handle, _warning)| handle)
        })
        .expect_err("a 60 mm fillet on a 100 x 80 x 50 body must fail");
    assert!(
        !failure.contains(BUDGET_EXCEEDED_PREFIX),
        "this is a geometry failure, not a budget failure: {failure}"
    );

    // R02: the completed steps survive the failure.
    let outcome = request.finish();
    assert!(
        !outcome.timed_out,
        "a geometry failure must not be reported as a timeout"
    );
    assert_eq!(outcome.completed_handles(), vec![base, moved]);
    let error = outcome
        .error()
        .expect("a failed request must carry the backend's error");
    assert!(
        error.to_lowercase().contains("fillet"),
        "the recorded error must be the fillet's own diagnosis, got: {error}"
    );
    // The kept handles are live results, and the failing step did not leak a bridged input.
    let metrics = kernel
        .solid_metrics(moved)
        .expect("the completed translate must still be usable");
    assert!(
        (metrics.volume_mm3 - 400_000.0).abs() < 1e-6,
        "translate must preserve the volume"
    );
    // base + moved are the two live solids; the failed fillet bridged `moved` and must have
    // released the bridge again.
    assert_eq!(
        kernel.handle_count(),
        2,
        "the failed fillet leaked its bridge intermediate"
    );
    println!(
        "R02 failure_returns_partial_results_and_error: kept {} step(s) after the failure; error={}",
        outcome.completed.len(),
        error
    );
}

#[test]
fn expired_deadline_refuses_the_expensive_feature_without_allocating() {
    let _serial = occt_test_lock();
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "probe").expect("box");
    let before = kernel.handle_count();
    let past = Instant::now() - Duration::from_millis(1);

    let fillet_error = kernel
        .apply_fillet_with_deadline(base, &top_edge_selector(), 6.0, "fillet", Some(past))
        .expect_err("an expired request deadline must refuse the fillet");
    assert!(fillet_error.contains(BUDGET_EXCEEDED_PREFIX), "got: {fillet_error}");

    let chamfer_error = kernel
        .apply_chamfer_with_deadline(base, &top_edge_selector(), 1.0, "chamfer", Some(past))
        .expect_err("an expired request deadline must refuse the chamfer");
    assert!(chamfer_error.contains(BUDGET_EXCEEDED_PREFIX), "got: {chamfer_error}");

    let write_error = kernel
        .write_step_with_deadline(base, Some(past))
        .expect_err("an expired request deadline must refuse the STEP writer (the bridge's first half)");
    assert!(write_error.contains(BUDGET_EXCEEDED_PREFIX), "got: {write_error}");

    assert_eq!(
        kernel.handle_count(),
        before,
        "a refused feature must not allocate a result or a bridge intermediate (R04 + R03)"
    );
    println!("R03 expired_deadline_refuses_the_expensive_feature_without_allocating: no handle allocated");
}

#[test]
fn cancel_stops_the_request_and_keeps_partial_results() {
    let _serial = occt_test_lock();
    let kernel = OcctKernel::new();
    let mut request = kernel.request(RequestBudget::from_millis(30_000));
    let base = request
        .run_step("create_box", |_deadline| kernel.create_box(10.0, 20.0, 30.0, "probe"))
        .expect("the box must build");
    request.cancel();
    let refused = request
        .run_step("apply_fillet", |deadline| {
            kernel
                .apply_fillet_with_deadline(base, &top_edge_selector(), 1.0, "fillet", deadline)
                .map(|(handle, _warning)| handle)
        })
        .expect_err("a cancelled request must not start another step");
    assert!(refused.contains(REQUEST_CANCELLED_PREFIX), "got: {refused}");
    let outcome = request.finish();
    assert!(outcome.cancelled);
    assert_eq!(outcome.completed_handles(), vec![base]);
    println!(
        "R03 cancel_stops_the_request_and_keeps_partial_results: kept {} step(s)",
        outcome.completed.len()
    );
}
