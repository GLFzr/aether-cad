//! Semantic selector evaluation over OCCT topology — **owned by T4** (contract D7).
//!
//! T4 evaluates 11 of the 12 `SemanticPredicateContract` variants, returns `Err` for
//! `FromFeature`, and uses [`crate::topology::FaceIndex`] / [`crate::topology::EdgeIndex`] for the
//! `u64 -> u32` remapping so that the ids match `face_metadata` / `edge_metadata` on the same
//! handle version (contract D7.3).

use aether_contracts::SemanticSelectorContract;

use crate::OcctKernel;

pub(crate) fn query_selector(
    _kernel: &OcctKernel,
    _handle: u64,
    _selector: &SemanticSelectorContract,
) -> Result<Vec<u32>, String> {
    Err("T4: not implemented yet".into())
}
