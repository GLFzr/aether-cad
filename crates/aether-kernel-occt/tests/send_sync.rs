//! Contract D1: the handle table must be usable from any thread.
//!
//! `cadrum::Solid` is `Send + !Sync`, so `OcctKernel` can only satisfy
//! `GeometryKernelTrait: Send + Sync` if the table is a `Mutex<HashMap<_, _>>` and no borrow of a
//! stored solid escapes the lock.
#![cfg(feature = "occt")]

use aether_contracts::GeometryKernelTrait;

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn occt_kernel_is_send_and_sync() {
    assert_send_sync::<aether_kernel_occt::OcctKernel>();
}

#[test]
fn handle_table_survives_a_thread_boundary() {
    let kernel = std::sync::Arc::new(aether_kernel_occt::OcctKernel::new());

    // 1. A handle created on a worker thread stays usable from the caller.
    let worker = std::sync::Arc::clone(&kernel);
    let handle = std::thread::spawn(move || worker.create_box(10.0, 10.0, 10.0, "thread-box").unwrap())
        .join()
        .expect("the worker thread must not panic");

    let volume = kernel.solid_metrics(handle).unwrap().volume_mm3;
    assert!(
        (volume - 1000.0).abs() < 1e-9,
        "volume of a 10 mm cube created on another thread: {volume}"
    );

    // 2. Concurrent writers get distinct handles and each handle keeps its own geometry
    //    (contract D1: the table must be shared, not racing).
    let mut workers = Vec::new();
    for index in 0..4_u32 {
        let kernel = std::sync::Arc::clone(&kernel);
        workers.push(std::thread::spawn(move || {
            let side = 10.0 + f64::from(index);
            (kernel.create_box(side, side, side, "concurrent").unwrap(), side)
        }));
    }
    let created: Vec<(u64, f64)> = workers
        .into_iter()
        .map(|worker| worker.join().expect("concurrent worker must not panic"))
        .collect();

    let mut handles: Vec<u64> = created.iter().map(|(handle, _)| *handle).collect();
    handles.sort_unstable();
    handles.dedup();
    assert_eq!(
        handles.len(),
        created.len(),
        "concurrent create_box handed out duplicate handles"
    );

    for (handle, side) in created {
        let measured = kernel.solid_metrics(handle).unwrap().volume_mm3;
        let expected = side * side * side;
        let relative = (measured - expected).abs() / expected;
        assert!(
            relative < 1e-12,
            "handle {handle}: volume {measured} differs from {expected} (relative {relative:e})"
        );
    }
}
