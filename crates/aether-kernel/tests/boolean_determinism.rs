//! Same input ⇒ same output, to the last bit: bit-reproducibility of the exact-boolean pipeline.
//!
//! # What this binary guards
//!
//! The kernel builds geometry through a chain of `boolean_brep_fast` calls plus a chamfer pass whose
//! cutters are subtracted by the *fallback* BSP engine. Some of the bookkeeping in that chain used to
//! depend on the *iteration order of `HashMap`s*, i.e. on a hash seed that Rust randomises per
//! process. Two builds of the same input therefore emitted the same geometry with a different vertex
//! order, and — because the BSP engine picks its splitting polygon by index — a different order could
//! escalate into a genuinely different triangulation and, on numerically marginal chamfer cuts, into a
//! different volume. Measured on the Porsche 911 monocoque: 127,000 mm^3 (4.9e-4 relative) of volume
//! drift between two runs of the same binary.
//!
//! This file pins the property directly, at kernel level, on the exact chain that exhibited it:
//!
//! 1. `repeated_builds_in_one_process_are_identical` — two builds in one process (catches any
//!    *residual* state dependence: statics, caches, `thread_local`, address-order effects).
//! 2. `builds_in_fresh_processes_are_identical` — the same build in three independent processes.
//!    This is the load-bearing check: `HashMap`'s random seed is per process, so an in-process repeat
//!    can pass while two real runs differ. Nothing here re-seeds the hasher — the fix must be that no
//!    hash order can reach the output at all.
//!
//! The comparison is [`BRepFingerprint`]: bit-exact volume, vertex/face/edge counts and order-invariant
//! geometric hashes over every quantised coordinate and face centroid. Two fingerprints that match
//! mean "the same solid, in the same representation"; two that differ mean a real regression.
//!
//! # Running
//!
//! ```text
//! cargo test -j 1 -p aether-kernel --test boolean_determinism -- --nocapture
//! ```
//!
//! The spawned children are this same test binary, so no extra build or fixture is involved.

use aether_contracts::{
    ConstructiveOpKind, EdgeConvexityTag, SemanticPredicateContract, SemanticSelectorContract, TopologyDomain,
};
use aether_kernel::brep::{boolean_brep_fast, brep_fingerprint, exact_brep_fingerprint, make_box_brep, BRepSolid};
use aether_kernel::exact_features::translate_brep_solid;
use aether_kernel::healing::apply_chamfer_geometry;

/// Env var that turns a child invocation of this test binary into a fingerprint emitter.
const CHILD_ENV: &str = "AETHER_DET_REPRO_CHILD";

/// Number of independent processes the fingerprint must agree across (this one + spawned children).
const PROCESS_COUNT: usize = 3;

fn make_translated_box(dx: f64, dy: f64, dz: f64, delta: [f64; 3], tag: &str) -> BRepSolid {
    let b = make_box_brep(dx, dy, dz, tag);
    translate_brep_solid(&b, delta, tag)
}

fn k_boolean(base: BRepSolid, tool: BRepSolid, op: ConstructiveOpKind, tag: &str) -> BRepSolid {
    boolean_brep_fast(&base, &tool, op, tag, false)
        .unwrap_or_else(|e| panic!("boolean '{}' failed: {}", tag, e))
        .0
}

/// The Porsche 911 `01_Chassis_Monocoque` chain, reproduced with kernel API only.
///
/// This is the geometry whose volume drifted by 127,000 mm^3 between two runs of the same AETHER
/// binary (`cargo run -p aether-app -- --build-porsche911`). The chain is short — a floorpan box, a
/// unioned central tunnel, two unioned bulkheads, and a 10 mm chamfer on the four top convex edges —
/// and every stage is a public kernel entry point, so the defect is exercised without depending on
/// `aether-app`:
///
/// * the three unions are the exact-first path (`coalesce_solid_to_exact_brep_result`),
/// * the chamfer's four cutter subtractions are the BSP fallback path (the cutter has no exact
///   B-Rep, so `boolean_brep_with_diagnostics` reports `ERR_OPERAND_MISSING_EXACT_BREP` and falls back).
///
/// The stages are fingerprinted separately so a failure can be attributed to one of them.
fn build_monocoque_chain() -> Vec<String> {
    let mut chassis = make_translated_box(3660.0, 1120.0, 46.0, [480.0, -560.0, 120.0], "Chassis_Floor");
    let tunnel = make_translated_box(1950.0, 190.0, 120.0, [1360.0, -95.0, 160.0], "Central_Tunnel");
    chassis = k_boolean(chassis, tunnel, ConstructiveOpKind::BooleanUnion, "Chassis_Tunnel");
    for (x_off, dz, name) in [(1320.0, 150.0, "Front_Firewall"), (3050.0, 175.0, "Rear_Bulkhead")] {
        let bh = make_translated_box(85.0, 1100.0, dz, [x_off, -550.0, 162.0], name);
        chassis = k_boolean(chassis, bh, ConstructiveOpKind::BooleanUnion, name);
    }
    // The coalesced exact B-Rep is the actual product of the unions; fingerprint it directly so a
    // change in face/loop/vertex numbering is caught even when the mesh happens to come out equal.
    let union_exact = exact_brep_fingerprint(
        chassis
            .exact_brep
            .as_ref()
            .expect("the union chain must keep an exact B-Rep (that is the exact-first path)"),
    );
    let unions = brep_fingerprint(&chassis);

    let chamfered = apply_chamfer_geometry(
        &chassis,
        &SemanticSelectorContract {
            domain: TopologyDomain::Edges,
            predicate: SemanticPredicateContract::And(vec![
                SemanticPredicateContract::EdgeConvexity(EdgeConvexityTag::Convex),
                SemanticPredicateContract::AxisExtreme {
                    axis: [0.0, 0.0, -1.0],
                    top_k: 4,
                },
            ]),
        },
        10.0,
        "Chassis_Chamfer",
    )
    .expect("monocoque chamfer must succeed");

    vec![
        format!("union-exact {}", union_exact.summary()),
        format!("union-mesh {}", unions.summary()),
        format!("chamfered {}", brep_fingerprint(&chamfered).summary()),
    ]
}

/// One canonical text block describing one build, so children can be compared as text.
fn build_and_render() -> String {
    build_monocoque_chain().join("\n")
}

#[test]
fn repeated_builds_in_one_process_are_identical() {
    let first = build_and_render();
    let second = build_and_render();
    assert_eq!(
        first, second,
        "two builds in the SAME process produced different geometry/representation; \
         the pipeline has residual state dependence (a static, cache or address-order effect), \
         not just per-process hash-seed sensitivity"
    );
}

#[test]
fn builds_in_fresh_processes_are_identical() {
    if std::env::var(CHILD_ENV).is_ok() {
        // This invocation IS one of the independent processes: emit and let the parent compare.
        // The leading newline keeps the first line intact when libtest has already written its
        // `test <name> ... ` progress prefix without a newline.
        println!("\n{}", build_and_render());
        return;
    }

    let mine = build_and_render();
    println!("[process 1/{}]\n{}", PROCESS_COUNT, mine);

    let exe = std::env::current_exe().expect("test binary path");
    for idx in 2..=PROCESS_COUNT {
        let out = std::process::Command::new(&exe)
            .args([
                "--exact",
                "builds_in_fresh_processes_are_identical",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD_ENV, "1")
            .output()
            .unwrap_or_else(|e| panic!("failed to spawn fresh process {}: {}", idx, e));
        assert!(
            out.status.success(),
            "child process {} exited with {:?}\nstdout:\n{}\nstderr:\n{}",
            idx,
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // Locate the two fingerprint lines wherever they are on their line: libtest may prefix the
        // first one with its own progress text (`test <name> ... `) when it has no trailing newline.
        let mut found: Vec<String> = Vec::new();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            for slot in ["union-exact ", "union-mesh ", "chamfered "] {
                if let Some(pos) = line.find(slot) {
                    found.push(line[pos..].trim().to_string());
                }
            }
        }
        let theirs = found.join("\n");
        println!("[process {}/{}]\n{}", idx, PROCESS_COUNT, theirs);
        assert!(
            !theirs.is_empty(),
            "fresh process {} emitted no fingerprint:\n{}",
            idx,
            String::from_utf8_lossy(&out.stdout)
        );
        assert_eq!(
            mine, theirs,
            "process 1 and fresh process {} built DIFFERENT geometry from the same input. \
             This is the HashMap-iteration-order defect: per-process hash seeds must not be able \
             to reach the output.",
            idx
        );
    }
}
