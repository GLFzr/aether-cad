//! Boolean operations on OCCT solids — **owned by T2**.
//!
//! T2 implements this against `Boolean::build_vec()`; the error contract is contract D3:
//! `len == 1` succeeds, `len == 0` and `len > 1` are errors, never "take the first".

use aether_contracts::ConstructiveOpKind;

use crate::OcctKernel;

pub(crate) fn boolean_op(
    _kernel: &OcctKernel,
    _base_handle: u64,
    _tool_handle: u64,
    _op: ConstructiveOpKind,
) -> Result<u64, String> {
    Err("T2: not implemented yet".into())
}
