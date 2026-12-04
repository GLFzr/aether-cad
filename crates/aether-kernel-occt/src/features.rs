//! Fillet / chamfer / shell on OCCT solids — **owned by T3**.
//!
//! T3 implements these inside a single lock scope and a single `Solid` instance: an `Edge` must
//! never be cloned out of the borrow (a clone is a *foreign* edge and `fillet_edges` then fails
//! with `"MakeFillet did not complete"`). Before T4 lands, T3 picks edges with
//! [`crate::topology::longest_top_edge_id`] and marks those sites `// TEMP-SELECTOR:`.

use aether_contracts::{SelfHealingWarningContract, SemanticSelectorContract};

use crate::OcctKernel;

pub(crate) fn apply_fillet(
    _kernel: &OcctKernel,
    _base_handle: u64,
    _selector: &SemanticSelectorContract,
    _radius_mm: f64,
) -> Result<(u64, Option<SelfHealingWarningContract>), String> {
    Err("T3: not implemented yet".into())
}

pub(crate) fn apply_chamfer(
    _kernel: &OcctKernel,
    _base_handle: u64,
    _selector: &SemanticSelectorContract,
    _distance_mm: f64,
) -> Result<u64, String> {
    Err("T3: not implemented yet".into())
}

pub(crate) fn apply_shell(
    _kernel: &OcctKernel,
    _base_handle: u64,
    _open_faces: &SemanticSelectorContract,
    _thickness_mm: f64,
) -> Result<u64, String> {
    Err("T3: not implemented yet".into())
}
