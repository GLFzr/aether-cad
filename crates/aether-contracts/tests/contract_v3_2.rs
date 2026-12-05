//! Contract v3.2 (WP-K6 transforms) — the executable half of the contract appendix.
//!
//! Pins two invariants that the product code depends on:
//!
//! 1. `GeometryKernelTrait::rotate_solid` / `scale_solid` have an **explicit `Err` default**. A
//!    backend that cannot transform must refuse; a default `Ok(base_handle)` would silently return
//!    the untransformed solid and be a LIE (contract D17 #5). `DeterministicMockKernel` implements
//!    only the mandatory methods, so it exercises the default.
//! 2. `ConstructiveOpKind::Transform` exists as a *distinct* step kind and survives a serde
//!    round-trip (the snapshot is serialised to the UI / MCP boundary).

use aether_contracts::{ConstructiveOpKind, DeterministicMockKernel, GeometryKernelTrait};

#[test]
fn default_rotate_solid_is_explicit_unsupported_err() {
    let kernel = DeterministicMockKernel;
    let error = kernel
        .rotate_solid(1, [0.0, 0.0, 1.0], 90.0, "rotate")
        .expect_err("the default rotate_solid must be an explicit Err, never Ok(base_handle)");
    let lower = error.to_lowercase();
    assert!(
        lower.contains("rotate_solid"),
        "the error must name the method, got: {error}"
    );
    assert!(
        lower.contains("unsupported") || lower.contains("not implemented"),
        "the default must say it is unsupported (explicit refusal, not a silent no-op), got: {error}"
    );
}

#[test]
fn default_scale_solid_is_explicit_unsupported_err() {
    let kernel = DeterministicMockKernel;
    let error = kernel
        .scale_solid(1, 2.0, "scale")
        .expect_err("the default scale_solid must be an explicit Err, never Ok(base_handle)");
    let lower = error.to_lowercase();
    assert!(
        lower.contains("scale_solid"),
        "the error must name the method, got: {error}"
    );
    assert!(
        lower.contains("unsupported") || lower.contains("not implemented"),
        "the default must say it is unsupported (explicit refusal, not a silent no-op), got: {error}"
    );
}

#[test]
fn transform_op_kind_is_a_distinct_step_kind_and_round_trips() {
    let kind = ConstructiveOpKind::Transform;
    assert_eq!(kind, ConstructiveOpKind::Transform);
    assert_ne!(
        kind,
        ConstructiveOpKind::Extrude,
        "a transform step must not be classified as a material-adding feature"
    );
    let json = serde_json::to_string(&kind).expect("ConstructiveOpKind serialises");
    assert_eq!(json, "\"Transform\"", "the wire name of the new variant must be stable");
    let back: ConstructiveOpKind = serde_json::from_str(&json).expect("ConstructiveOpKind deserialises");
    assert_eq!(back, kind, "the transform step kind must survive a serde round-trip");
}
