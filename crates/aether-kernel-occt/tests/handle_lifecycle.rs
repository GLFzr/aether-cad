//! R04 — OCCT handle lifecycle: a bridge intermediate must not outlive the operation that made it.
//!
//! Register R04 ("OCCT 桥接中间句柄不回收：每次 OCCT-first 特征泄漏 1 个 `cadrum::Solid`") is the
//! defect these tests pin. The public lifecycle is two methods on [`OcctKernel`]:
//! `handle_count()` (diagnostic: how many solids the table owns right now) and
//! `release_handle()` (the only way to free a `cadrum::Solid` before the kernel is dropped).
//!
//! The key sequence is exactly what `AutoKernel::bridge_to_occt` performs for every OCCT-first
//! feature on an analytic base: `write_step` (the analytic side) → `read_step` (the bridge
//! allocation) → the OCCT feature → release the bridge input → keep the result. Repeating it 20
//! times must not grow the table beyond the 20 results; on the unfixed code every iteration left
//! one orphan, which `docs/evidence/waves/WP-K3/proven_red.json` records (20/20 alive at
//! `0f8e5cc`).
//!
//! OCCT process-global state is not safe to initialise from two threads at once (the Phase 15A
//! smoke test aborted with `STATUS_HEAP_CORRUPTION` on a parallel harness), so this binary
//! serialises its tests.
//!
//! # Acceptance-test naming (review C1)
//!
//! The V3 acceptance name `no_handle_growth_after_20_bridges` belongs to the **AutoKernel
//! integration** test in `crates/aether-kernel/tests/wp_k3_lifecycle_budget.rs`: that is the test
//! that goes through `AutoKernel::bridge_to_occt`/`BridgedHandle`, so reverting the real R04 fix
//! (the guard's `Drop`) makes the named test red. This file keeps the lower-level primitive test
//! under the distinct name `bridge_drop_releases_intermediate`.

#![cfg(feature = "occt")]

use std::sync::{Mutex, MutexGuard};

use aether_contracts::{GeometryKernelTrait, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain};
use aether_kernel_occt::OcctKernel;

static OCCT_TEST_LOCK: Mutex<()> = Mutex::new(());

fn occt_test_lock() -> MutexGuard<'static, ()> {
    OCCT_TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Volume removed by a true rolling-ball fillet of radius 6 on one 80 mm long edge:
/// `L * (r^2 - pi*r^2/4) = 80 * (36 - 9*pi) = 618.0532894154...` mm^3.
const FILLET_REMOVED_MM3: f64 = 618.053_289_415_403_4;
/// `100 x 80 x 50` box volume.
const BOX_VOLUME_MM3: f64 = 400_000.0;
/// Volume of that box after the one fillet.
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

#[test]
fn bridge_drop_releases_intermediate() {
    let _serial = occt_test_lock();
    let kernel = OcctKernel::new();
    assert_eq!(kernel.handle_count(), 0, "a new kernel owns no solids");
    let base = kernel.create_box(100.0, 80.0, 50.0, "probe").expect("base box");
    let payload = kernel.write_step(base).expect("STEP payload for the bridge");
    assert_eq!(kernel.handle_count(), 1, "only the base box exists before any bridge");

    for iteration in 0..20 {
        // 1) The bridge allocation: this is the handle that used to leak.
        let bridged = kernel
            .read_step(&payload)
            .unwrap_or_else(|error| panic!("iteration {iteration}: the bridge must read its own STEP: {error}"));
        assert_eq!(
            kernel.handle_count(),
            2,
            "iteration {iteration}: the bridge must own exactly one intermediate while it is alive"
        );

        // 2) The OCCT-first feature on the bridged body.
        let (filleted, warning) = kernel
            .apply_fillet(bridged, &top_edge_selector(), 6.0, "fillet")
            .unwrap_or_else(|error| panic!("iteration {iteration}: the rolling-ball fillet must succeed: {error}"));
        assert!(warning.is_none(), "contract D15.1: OCCT never self-heals");
        assert_eq!(kernel.handle_count(), 3, "iteration {iteration}: result handle missing");

        // 3) Release the intermediate: the table must fall back to base + result.
        assert!(
            kernel.release_handle(bridged),
            "iteration {iteration}: the bridged intermediate must exist in the table"
        );
        assert_eq!(
            kernel.handle_count(),
            2,
            "iteration {iteration}: R04 — the bridge intermediate leaked into the OCCT table"
        );

        // 4) The result must stay valid after its input is gone: OCCT shapes are reference-counted
        //    handles, so a released input may not invalidate the feature result.
        let metrics = kernel
            .solid_metrics(filleted)
            .unwrap_or_else(|error| panic!("iteration {iteration}: the result must survive the release: {error}"));
        assert_rel(
            metrics.volume_mm3,
            FILLETED_VOLUME_MM3,
            1e-6,
            "result volume measured after the bridge input was released",
        );

        assert!(
            kernel.release_handle(filleted),
            "iteration {iteration}: result must be in the table"
        );
        assert_eq!(
            kernel.handle_count(),
            1,
            "iteration {iteration}: only the base may remain"
        );
    }

    println!(
        "R04 bridge_drop_releases_intermediate: after 20 bridge+fillet+release cycles the OCCT table \
         holds {} solid(s) (the base box); every intermediate was reclaimed",
        kernel.handle_count()
    );
    assert_eq!(kernel.handle_count(), 1);
}

#[test]
fn release_handle_removes_the_solid_and_is_idempotent() {
    let _serial = occt_test_lock();
    let kernel = OcctKernel::new();
    let base = kernel.create_box(10.0, 20.0, 30.0, "probe").expect("box");
    assert_eq!(kernel.handle_count(), 1);
    assert!(kernel.release_handle(base), "an existing handle must be releasable");
    assert_eq!(kernel.handle_count(), 0);
    assert!(
        !kernel.release_handle(base),
        "releasing an already released handle reports `false`, never panics"
    );
    assert!(
        kernel.solid_metrics(base).is_err(),
        "a released handle must be unknown, not silently resolved"
    );
    assert_eq!(kernel.handle_count(), 0);
    println!("R04 release_handle: releasing twice is a no-op, released handle is no longer resolvable");
}

#[test]
fn a_bridged_intermediate_can_be_released_before_the_result_is_queried() {
    let _serial = occt_test_lock();
    // Same contract as the loop above, isolated so a regression names the single-step case.
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "probe").expect("base box");
    let payload = kernel.write_step(base).expect("STEP payload");
    let bridged = kernel.read_step(&payload).expect("bridge");
    let (filleted, _warning) = kernel
        .apply_fillet(bridged, &top_edge_selector(), 6.0, "fillet")
        .expect("fillet");
    assert!(
        kernel.release_handle(bridged),
        "the bridge intermediate must be releasable"
    );
    assert_eq!(kernel.handle_count(), 2, "base + result only; the bridge is gone");
    let mesh = kernel
        .solid_mesh(filleted)
        .expect("the result must still tessellate after the release");
    assert!(!mesh.indices.is_empty(), "the result must still carry geometry");
    println!(
        "R04 single bridge: released the intermediate, result still measures/tessellates ({} triangles)",
        mesh.indices.len() / 3
    );
}
