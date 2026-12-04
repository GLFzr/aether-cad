//! Mesh, per-face/edge metadata and snapshot export for OCCT solids — **owned by T2m**.
//!
//! T2m maps `cadrum::Mesh` onto `TessellatedSolidContract` (contract D9.1) and builds
//! `FaceMetadataContract` / `EdgeMetadataContract` (contract D9.2). `triangle_face_ids`,
//! `face_metadata.face_id` and `edge_metadata.edge_id` must all go through the dense id mapping
//! in [`crate::topology`] — never a `u64 as u32` cast (contract D7.3).

use aether_contracts::{
    ConstructiveOpKind, ConstructiveStepSnapshot, EdgeMetadataContract, FaceMetadataContract, SourceSpanContract,
    TessellatedSolidContract,
};

use crate::OcctKernel;

pub(crate) fn solid_mesh(_kernel: &OcctKernel, _handle: u64) -> Result<TessellatedSolidContract, String> {
    Err("T2m: not implemented yet".into())
}

pub(crate) fn face_metadata(_kernel: &OcctKernel, _handle: u64) -> Result<Vec<FaceMetadataContract>, String> {
    Err("T2m: not implemented yet".into())
}

pub(crate) fn edge_metadata(_kernel: &OcctKernel, _handle: u64) -> Result<Vec<EdgeMetadataContract>, String> {
    Err("T2m: not implemented yet".into())
}

pub(crate) fn export_snapshot(
    _kernel: &OcctKernel,
    _handle: u64,
    _step_index: usize,
    _feature_name: &str,
    _op_kind: ConstructiveOpKind,
    _span: SourceSpanContract,
) -> Result<ConstructiveStepSnapshot, String> {
    Err("T2m: not implemented yet".into())
}
