//! Boolean robustness and STEP round-trip on the OCCT backend (contract D3, D6.2, D11, D12).
//!
//! Every expected number here is analytic: two 10 mm cubes whose second copy is shifted 7 mm
//! along +x overlap in a 3 x 10 x 10 slab, so subtract is 700, intersect 300 and union 1700 mm³.
//! An `Ok` from OCCT is never taken as proof of correctness — each success is re-checked against
//! an independent value (volume, bounding box, export round-trip), per contract §6.7.
//!
//! The error strings are asserted on **stable fragments** only (contract D12): `cadrum::Error`
//! has neither `PartialEq` nor `Clone` and its `Display` concatenates several sources, so the
//! backend must translate it into its own structured `Err(String)`.
#![cfg(feature = "occt")]

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel_occt::OcctKernel;

/// Relative tolerance for exact boolean volumes (plan T2: 1e-9).
const REL_TOL: f64 = 1e-9;

fn assert_rel_eq(actual: f64, expected: f64, rel_tol: f64, what: &str) {
    let relative = (actual - expected).abs() / expected.abs();
    assert!(
        relative < rel_tol,
        "{what}: actual {actual:.15e}, expected {expected:.15e}, relative error {relative:.3e} >= {rel_tol:.1e}"
    );
}

/// Two 10 mm cubes: `a` from the origin, `b` shifted +7 mm along x (overlap 3 x 10 x 10 = 300 mm³).
fn overlapping_cubes() -> (OcctKernel, u64, u64) {
    let kernel = OcctKernel::new();
    let a = kernel.create_box(10.0, 10.0, 10.0, "a").unwrap();
    let b = kernel.create_box(10.0, 10.0, 10.0, "b").unwrap();
    let b = kernel.translate_solid(b, [7.0, 0.0, 0.0], "b-moved").unwrap();
    (kernel, a, b)
}

#[test]
fn subtract_gives_700() {
    let (kernel, a, b) = overlapping_cubes();
    let out = kernel
        .boolean_op(a, b, ConstructiveOpKind::BooleanSubtract, "cut")
        .expect("subtracting an overlapping cube must succeed");
    let metrics = kernel.solid_metrics(out).unwrap();
    println!("[T2] subtract volume_mm3 = {:.15e}", metrics.volume_mm3);
    assert_rel_eq(metrics.volume_mm3, 700.0, REL_TOL, "subtract volume_mm3");
}

#[test]
fn intersect_gives_300() {
    let (kernel, a, b) = overlapping_cubes();
    let out = kernel
        .boolean_op(a, b, ConstructiveOpKind::BooleanIntersect, "common")
        .expect("intersecting two overlapping cubes must succeed");
    let metrics = kernel.solid_metrics(out).unwrap();
    println!("[T2] intersect volume_mm3 = {:.15e}", metrics.volume_mm3);
    assert_rel_eq(metrics.volume_mm3, 300.0, REL_TOL, "intersect volume_mm3");
}

#[test]
fn union_gives_1700() {
    let (kernel, a, b) = overlapping_cubes();
    let out = kernel
        .boolean_op(a, b, ConstructiveOpKind::BooleanUnion, "fuse")
        .expect("fusing two overlapping cubes must succeed");
    let metrics = kernel.solid_metrics(out).unwrap();
    println!("[T2] union volume_mm3 = {:.15e}", metrics.volume_mm3);
    assert_rel_eq(metrics.volume_mm3, 1700.0, REL_TOL, "union volume_mm3");
}

/// Contract D3.2: the trait returns exactly one handle, so a boolean that splits the result into
/// two bodies must be a structured error — never "the first solid", never a volume-1000 success.
#[test]
fn disjoint_union_is_reported_not_silently_truncated() {
    let kernel = OcctKernel::new();
    let a = kernel.create_box(10.0, 10.0, 10.0, "a").unwrap();
    let b = kernel.create_box(10.0, 10.0, 10.0, "b").unwrap();
    let b = kernel.translate_solid(b, [20.0, 0.0, 0.0], "b-far").unwrap();

    match kernel.boolean_op(a, b, ConstructiveOpKind::BooleanUnion, "fuse-disjoint") {
        Ok(handle) => {
            // If the backend ever returns Ok here it has truncated silently: fail loudly with the
            // volume of whatever it handed back, so the defect is visible in the log.
            let volume = kernel.solid_metrics(handle).map(|m| m.volume_mm3).unwrap_or(f64::NAN);
            panic!("disjoint union must be Err, got Ok(handle={handle}) with volume {volume} (contract D3.2)");
        }
        Err(error) => {
            println!("[T2] disjoint union error = {error}");
            assert!(
                error.contains("disjoint"),
                "the error must say the result is disjoint, got: {error}"
            );
            assert!(
                error.contains('2'),
                "the error must report the number of resulting solids (2), got: {error}"
            );
        }
    }
}

/// Contract D3.3: `union(a, a)` fails inside `BOPAlgo_CellsBuilder`; the backend is the fallback
/// layer that turns it into a structured `duplicate solids` error instead of panicking. Real
/// de-duplication (return the base) belongs to `AutoKernel`.
#[test]
fn duplicate_solid_union_is_an_error_not_a_panic() {
    let kernel = OcctKernel::new();
    let a = kernel.create_box(10.0, 10.0, 10.0, "a").unwrap();

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        kernel.boolean_op(a, a, ConstructiveOpKind::BooleanUnion, "fuse-duplicate")
    }));
    let result = outcome.expect("union(a, a) must not panic (contract D3.3)");

    match result {
        Ok(handle) => panic!("union(a, a) must be a structured Err, got Ok(handle={handle})"),
        Err(error) => {
            println!("[T2] duplicate union error = {error}");
            assert!(
                error.contains("duplicate"),
                "the error must say the solids are duplicates, got: {error}"
            );
        }
    }
}

/// Contract D3: a tool that swallows the base leaves zero solids. That is `Ok(vec![])` from
/// `build_vec()`, which must become `Err` — not a volume-0 "success".
#[test]
fn subtract_that_consumes_everything_is_an_error() {
    let kernel = OcctKernel::new();
    let a = kernel.create_box(10.0, 10.0, 10.0, "a").unwrap();
    // A 100 mm cube centred on the origin strictly contains `a` ([-50,50]^3 covers [0,10]^3).
    let big = kernel.create_box(100.0, 100.0, 100.0, "big").unwrap();
    let big = kernel
        .translate_solid(big, [-50.0, -50.0, -50.0], "big-centred")
        .unwrap();
    let big_volume = kernel.solid_metrics(big).unwrap().volume_mm3;
    assert_rel_eq(big_volume, 1_000_000.0, REL_TOL, "tool volume_mm3");

    match kernel.boolean_op(a, big, ConstructiveOpKind::BooleanSubtract, "cut-all") {
        Ok(handle) => {
            let volume = kernel.solid_metrics(handle).map(|m| m.volume_mm3).unwrap_or(f64::NAN);
            panic!("a subtract that consumes the base must be Err, got Ok(handle={handle}) with volume {volume}");
        }
        Err(error) => {
            println!("[T2] consumed subtract error = {error}");
            assert!(
                error.contains("no solid"),
                "the error must say the boolean produced no solid, got: {error}"
            );
        }
    }
}

/// Contract D6.2 / D11: a box with a through bore must survive `write_step` -> `read_step` with a
/// volume relative error below 1e-12, and the STEP text must be an exact B-rep, not a faceted one.
#[test]
fn step_roundtrip_preserves_volume() {
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "plate").unwrap();
    // Through hole: r = 5, axis +Z, from z = -5 to z = 55 so both ends exit the plate cleanly.
    let bore = kernel
        .create_cylinder(5.0, 60.0, [50.0, 40.0, -5.0], [0.0, 0.0, 1.0], "bore")
        .unwrap();
    let drilled = kernel
        .boolean_op(base, bore, ConstructiveOpKind::BooleanSubtract, "drill")
        .expect("drilling a through hole must succeed");

    let before = kernel.solid_metrics(drilled).unwrap();
    // Independent invariant: 100 x 80 x 50 minus pi * 25 * 50 of material.
    let expected = 400_000.0 - std::f64::consts::PI * 25.0 * 50.0;
    assert_rel_eq(before.volume_mm3, expected, REL_TOL, "drilled volume_mm3 before export");

    let step = kernel.write_step(drilled).expect("write_step must succeed");
    println!("[T2] STEP bytes = {}", step.len());
    let text = String::from_utf8_lossy(&step).to_string();
    assert!(
        text.contains("MANIFOLD_SOLID_BREP"),
        "the STEP export must contain a MANIFOLD_SOLID_BREP entity"
    );
    assert!(
        !text.contains("FACETED_BREP"),
        "the STEP export must not contain a FACETED_BREP entity (contract D6.2)"
    );

    let reimported = kernel
        .read_step(&step)
        .expect("read_step must accept our own STEP export");
    let after = kernel.solid_metrics(reimported).unwrap();
    let relative = (after.volume_mm3 - before.volume_mm3).abs() / before.volume_mm3;
    println!(
        "[T2] roundtrip volume before = {:.15e}, after = {:.15e}, relative diff = {:.6e}",
        before.volume_mm3, after.volume_mm3, relative
    );
    assert!(
        relative < 1e-12,
        "STEP round-trip volume drift {relative:.3e} >= 1e-12 (before {:.15e}, after {:.15e})",
        before.volume_mm3,
        after.volume_mm3
    );
    // The reimported body must still be a single closed shell.
    assert!(after.is_watertight, "the reimported solid must still be watertight");
}

/// External tangency (the tool touches the base along one line) must leave the volume bit-stable:
/// the cut removes no material. Geometry matters — x = 110 is true external tangency (the base
/// spans x in [0,100] and the cylinder x in [100,120]); x = 100 would embed the tool 10 mm deep.
#[test]
fn externally_tangent_tool_leaves_volume_exactly() {
    let kernel = OcctKernel::new();
    let base = kernel.create_box(100.0, 80.0, 50.0, "base").unwrap();
    let cylinder = kernel
        .create_cylinder(10.0, 60.0, [110.0, 40.0, -5.0], [0.0, 0.0, 1.0], "tangent-tool")
        .unwrap();
    let tool_volume = kernel.solid_metrics(cylinder).unwrap().volume_mm3;
    assert_rel_eq(
        tool_volume,
        std::f64::consts::PI * 100.0 * 60.0,
        REL_TOL,
        "tangent tool volume_mm3",
    );

    let out = kernel
        .boolean_op(base, cylinder, ConstructiveOpKind::BooleanSubtract, "tangent-cut")
        .expect("subtracting an externally tangent tool must succeed");
    let metrics = kernel.solid_metrics(out).unwrap();
    let relative = (metrics.volume_mm3 - 400_000.0).abs() / 400_000.0;
    println!(
        "[T2] tangent subtract volume_mm3 = {:.15e}, relative change = {:.6e}, watertight = {}",
        metrics.volume_mm3, relative, metrics.is_watertight
    );
    assert!(
        relative < REL_TOL,
        "external tangency changed the volume: {:.15e} vs 400000 (relative {relative:.3e} >= {REL_TOL:.1e})",
        metrics.volume_mm3
    );
    assert!(
        metrics.is_watertight,
        "the tangent-cut result must still be one closed shell"
    );
}

/// Contract D11: `read_step` must not turn "the payload contains no solid" into a handle.
///
/// cadrum's reader returns `Ok(vec![])` when a STEP file parses but holds no body (it first tries
/// to sew orphan faces, then gives up silently), so an empty entity list has to be refused here.
#[test]
fn read_step_refuses_a_payload_with_no_solid() {
    let kernel = OcctKernel::new();

    // 1) Zero bytes: nothing to read at all.
    match kernel.read_step(&[]) {
        Ok(handle) => panic!("read_step(&[]) must be Err, got Ok(handle={handle})"),
        Err(error) => {
            println!("[T2] read_step(empty bytes) error = {error}");
            assert!(
                !error.contains("not implemented"),
                "the refusal must come from the OCCT backend, got the stub error: {error}"
            );
        }
    }

    // 2) A syntactically valid STEP file whose DATA section declares no solid.
    let no_solid_step = b"ISO-10303-21;\n\
HEADER;\n\
FILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\n\
ENDSEC;\n\
DATA;\n\
ENDSEC;\n\
END-ISO-10303-21;\n";
    match kernel.read_step(no_solid_step) {
        Ok(handle) => {
            let volume = kernel.solid_metrics(handle).map(|m| m.volume_mm3).unwrap_or(f64::NAN);
            panic!("a STEP payload with no solid must be Err, got Ok(handle={handle}) with volume {volume}");
        }
        Err(error) => {
            println!("[T2] read_step(no solid) error = {error}");
            assert!(
                !error.contains("not implemented"),
                "the refusal must come from the OCCT backend, got the stub error: {error}"
            );
        }
    }
}
