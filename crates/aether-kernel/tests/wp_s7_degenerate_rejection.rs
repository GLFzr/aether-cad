//! WP-S7 (S02/S15) kernel-level negative controls: degenerate bodies are refused where they are
//! produced, with a reason that names the offending parameter / edge / position.
//!
//! These complement `crates/aether-app/tests/wp_s7_degenerate_rejection.rs` (the HTTP-level
//! contract "no 200, no STEP bytes"): here the assertions are on the kernel boundary itself, so a
//! future refactor cannot restore the bug behind a different server path.

use aether_contracts::{ConstructiveOpKind, GeometryKernelTrait};
use aether_kernel::brep::build_brep_solid_from_polys;
use aether_kernel::step_io::StepPart21Writer;
use aether_kernel::tessellator::HybridGeometryKernel;

fn kernel() -> HybridGeometryKernel {
    HybridGeometryKernel::new()
}

#[test]
fn boolean_intersect_zero_gap_is_error() {
    let kernel = kernel();
    let a = kernel.create_box(20.0, 20.0, 20.0, "a").unwrap();
    let b = kernel.create_box(20.0, 20.0, 20.0, "b").unwrap();
    let b = kernel.translate_solid(b, [20.0, 0.0, 0.0], "b-touching").unwrap();
    // Both boxes are valid bodies; they share exactly one face (gap = 0), so the intersection is a
    // zero-volume contact, not a body.
    let error = kernel
        .boolean_op(a, b, ConstructiveOpKind::BooleanIntersect, "zero-gap")
        .expect_err("a zero-gap intersection must be an error, not an empty solid");
    let lowered = error.to_ascii_lowercase();
    assert!(
        lowered.contains("empty") || lowered.contains("zero"),
        "the error must say the intersection is empty/zero-volume, got: {error}"
    );
    assert!(
        lowered.contains("intersect"),
        "the error must name the intersecting operation, got: {error}"
    );
    println!("T-WP-S7-K1 zero-gap intersect -> Err: {error}");
}

#[test]
fn boolean_intersect_disjoint_is_error() {
    let kernel = kernel();
    let a = kernel.create_box(20.0, 20.0, 20.0, "a").unwrap();
    let b = kernel.create_box(20.0, 20.0, 20.0, "b").unwrap();
    let b = kernel.translate_solid(b, [100.0, 0.0, 0.0], "b-far").unwrap();
    let error = kernel
        .boolean_op(a, b, ConstructiveOpKind::BooleanIntersect, "disjoint")
        .expect_err("a disjoint intersection must be an error, not an empty solid");
    println!("T-WP-S7-K2 disjoint intersect -> Err: {error}");
}

#[test]
fn boolean_subtract_consuming_the_base_is_error() {
    let kernel = kernel();
    let base = kernel.create_box(10.0, 10.0, 10.0, "base").unwrap();
    let tool = kernel.create_box(10.0, 10.0, 10.0, "tool").unwrap();
    // The tool is the whole base: the cut removes all material. That is an empty body, not a 0 mm³
    // part, and must not be reported as a successful boolean.
    let error = kernel
        .boolean_op(base, tool, ConstructiveOpKind::BooleanSubtract, "consume")
        .expect_err("subtracting the whole base must be an error, not an empty solid");
    assert!(
        error.to_ascii_lowercase().contains("empty"),
        "the error must say the result is empty, got: {error}"
    );
    println!("T-WP-S7-K3 base-consuming subtract -> Err: {error}");
}

#[test]
fn boolean_union_of_overlapping_bodies_still_succeeds() {
    // Zero-regression control: the gate must not turn a real boolean into an error.
    let kernel = kernel();
    let a = kernel.create_box(20.0, 20.0, 20.0, "a").unwrap();
    let b = kernel.create_box(20.0, 20.0, 20.0, "b").unwrap();
    let b = kernel.translate_solid(b, [10.0, 0.0, 0.0], "b-overlap").unwrap();
    let out = kernel
        .boolean_op(a, b, ConstructiveOpKind::BooleanUnion, "overlap-union")
        .expect("a real overlap union must still succeed");
    let metrics = kernel.solid_metrics(out).expect("metrics of the union");
    // 20*20*20 + 20*20*20 - 10*20*20 = 12,000
    assert!(
        (metrics.volume_mm3 - 12_000.0).abs() < 1e-6,
        "the overlap union volume must stay 12,000 mm³, got {}",
        metrics.volume_mm3
    );
    println!("T-WP-S7-K4 overlap union -> Ok vol={:.6}", metrics.volume_mm3);
}

#[test]
fn degenerate_edge_is_rejected_with_location() {
    let kernel = kernel();
    // Vertex 1 duplicates vertex 0: edge 0 has zero length.
    let error = kernel
        .extrude_polygon(
            &[[0.0, 0.0], [0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            10.0,
            0.0,
            "dup-vertex",
        )
        .expect_err("a profile with a zero-length edge must be rejected");
    let lowered = error.to_ascii_lowercase();
    assert!(
        lowered.contains("degenerate edge") && lowered.contains("vertex 0"),
        "the error must name the degenerate edge and its vertex indices, got: {error}"
    );
    assert!(
        error.contains("0.000000"),
        "the error must carry the edge position, got: {error}"
    );
    println!("T-WP-S7-K5 zero-length edge -> Err: {error}");
}

#[test]
fn coincident_non_adjacent_vertices_are_rejected() {
    let kernel = kernel();
    // A pinched loop: vertex 4 repeats vertex 0 without being its cyclic neighbour.
    let error = kernel
        .extrude_polygon(
            &[
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 10.0],
                [5.0, 5.0],
                [10.0, 10.0],
                [0.0, 10.0],
            ],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            10.0,
            0.0,
            "pinched",
        )
        .expect_err("a pinched profile with coincident vertices must be rejected");
    let lowered = error.to_ascii_lowercase();
    assert!(
        lowered.contains("coincident") || lowered.contains("self-intersecting"),
        "the error must name the coincident/self-intersecting profile, got: {error}"
    );
    println!("T-WP-S7-K6 pinched profile -> Err: {error}");
}

#[test]
fn self_intersecting_profile_is_rejected() {
    let kernel = kernel();
    // Bow-tie: edges 0→1 and 2→3 cross at (10, 10).
    let error = kernel
        .extrude_polygon(
            &[[0.0, 0.0], [20.0, 20.0], [20.0, 0.0], [0.0, 20.0]],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            10.0,
            0.0,
            "bowtie",
        )
        .expect_err("a self-intersecting profile must be rejected");
    let lowered = error.to_ascii_lowercase();
    assert!(
        lowered.contains("self-intersecting"),
        "the error must name the self-intersection, got: {error}"
    );
    assert!(
        lowered.contains("edge"),
        "the error must name the crossing edges, got: {error}"
    );
    println!("T-WP-S7-K7 bow-tie profile -> Err: {error}");
}

#[test]
fn construction_rejects_non_positive_dimensions() {
    let kernel = kernel();
    for (label, dx) in [("zero", 0.0), ("negative", -10.0)] {
        let error = kernel
            .create_box(dx, 10.0, 10.0, "bad-box")
            .expect_err(&format!("a {label} box dimension must be rejected"));
        assert!(
            error.contains("positive"),
            "the box error must say the dimension must be positive, got: {error}"
        );
        println!("T-WP-S7-K8 box dx={label} -> Err: {error}");
    }
    for (label, radius, height) in [
        ("zero radius", 0.0, 10.0),
        ("negative radius", -10.0, 10.0),
        ("zero height", 10.0, 0.0),
        ("negative height", 10.0, -10.0),
    ] {
        let error = kernel
            .create_cylinder(radius, height, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "bad-cyl")
            .expect_err(&format!("a {label} cylinder must be rejected"));
        assert!(
            error.contains("positive"),
            "the cylinder error must say the dimension must be positive, got: {error}"
        );
        println!("T-WP-S7-K9 cylinder {label} -> Err: {error}");
    }
    let error = kernel
        .extrude_polygon(
            &[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            -10.0,
            0.0,
            "negative-distance",
        )
        .expect_err("a negative extrusion distance must be rejected");
    assert!(
        error.contains("distance"),
        "the extrude error must name the distance, got: {error}"
    );
    println!("T-WP-S7-K10 extrude distance=-10 -> Err: {error}");
    // Zero regression: the valid counterpart still builds.
    kernel
        .create_box(10.0, 10.0, 10.0, "good-box")
        .expect("a positive box must still be constructed");
    kernel
        .create_cylinder(10.0, 10.0, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "good-cyl")
        .expect("a positive cylinder must still be constructed");
}

#[test]
fn step_writer_refuses_degenerate_bodies() {
    // The exact shape the old boolean left behind: no vertices, no faces, volume 0.
    let empty = build_brep_solid_from_polys("Empty", vec![]);
    let text = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&empty);
    assert!(
        text.is_empty(),
        "the STEP writer must emit no bytes for an empty body, got {} bytes (a legal-looking \
         empty Part 21 file is exactly the audited lie)",
        text.len()
    );
    println!("T-WP-S7-K11 empty body -> {} STEP bytes", text.len());

    // A zero-size box is a zero-volume body even when a caller constructs it directly.
    let zero = aether_kernel::brep::make_box_brep(0.0, 10.0, 10.0, "Zero");
    let text = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&zero);
    assert!(
        text.is_empty(),
        "the STEP writer must emit no bytes for a zero-volume body, got {} bytes",
        text.len()
    );

    // Zero regression: a real body still compiles to a readable Part 21 file.
    let real = aether_kernel::brep::make_box_brep(20.0, 10.0, 10.0, "Real");
    let text = StepPart21Writer::new(true).compile_brep_solid_to_stp_string(&real);
    assert!(
        text.contains("ISO-10303-21;") && text.contains("MANIFOLD_SOLID_BREP"),
        "a real box must still compile to a MANIFOLD_SOLID_BREP STEP file ({} bytes)",
        text.len()
    );
    println!("T-WP-S7-K12 real body -> {} STEP bytes", text.len());
}

/// S15/WP-S7, audit review B1: on the OCCT-routed build a **validation** refusal must reach the
/// caller instead of being retried on the OCCT backend. `AutoKernel` may retry a capability
/// failure, but retrying a non-positive extent cannot succeed — and before the fix the OCCT retry
/// *did* succeed (`box(dx = -10)` came back `200` with volume +1000 and a STEP export).
#[cfg(feature = "occt")]
mod occt_routing {
    use aether_contracts::GeometryKernelTrait;
    use aether_kernel::auto_kernel::AutoKernel;

    fn assert_validation_refusal(label: &str, error: String, needles: &[&str]) {
        assert!(!error.trim().is_empty(), "{label}: the refusal must carry a reason");
        let lowered = error.to_ascii_lowercase();
        for needle in needles {
            assert!(
                lowered.contains(needle),
                "{label}: the refusal must mention '{needle}', got: {error}"
            );
        }
        println!("T-WP-S7-K13 {label} -> Err: {error}");
    }

    #[test]
    fn validation_error_is_not_masked_by_occt_fallback() {
        let kernel = AutoKernel::new();
        for dx in [0.0_f64, -10.0] {
            let error = kernel
                .create_box(dx, 10.0, 10.0, "bad-box")
                .expect_err("a non-positive box extent must be an explicit error on the OCCT route too");
            assert_validation_refusal(&format!("AutoKernel box dx={dx}"), error, &["positive"]);
        }
        for (label, radius, height) in [
            // Negative height first: this is the case where the old OCCT fallback *succeeded* (it
            // accepted a signed height and built a differently-shaped body), so a red run on the
            // pre-fix routing must show `Ok(handle)` here rather than a text mismatch.
            ("negative height", 10.0, -10.0),
            ("negative radius", -10.0, 10.0),
            ("zero height", 10.0, 0.0),
            ("zero radius", 0.0, 10.0),
        ] {
            let error = kernel
                .create_cylinder(radius, height, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], "bad-cylinder")
                .expect_err("a non-positive cylinder dimension must be an explicit error on the OCCT route too");
            assert_validation_refusal(&format!("AutoKernel cylinder {label}"), error, &["positive"]);
        }
        // The masking bug was a *successful OCCT redo*: a validation refusal must not have been
        // retried at all, so no fallback record may exist for it.
        let records = kernel.fallbacks();
        assert!(
            records.is_empty(),
            "a validation refusal must not trigger/record an OCCT fallback, got {records:?}"
        );
        println!(
            "T-WP-S7-K14 AutoKernel validation refusals recorded {} fallbacks",
            records.len()
        );

        // Zero regression: valid primitives still build through the normal analytic-first route.
        kernel
            .create_box(10.0, 10.0, 10.0, "good-box")
            .expect("a positive box must still build");
        kernel
            .create_cylinder(10.0, 10.0, [0.0; 3], [0.0, 0.0, 1.0], "good-cylinder")
            .expect("a positive cylinder must still build");
    }
}
