//! STEP read/write for OCCT solids — **owned by T2** (contract D11).
//!
//! `write_step` will use `Solid::write_step`; `read_step` must reject an empty `Vec` and more
//! than one solid (cadrum returns `Ok(vec![])` when the file contains no solid).

use crate::OcctKernel;

pub(crate) fn write_step(_kernel: &OcctKernel, _handle: u64) -> Result<Vec<u8>, String> {
    Err("T2: not implemented yet".into())
}

pub(crate) fn read_step(_kernel: &OcctKernel, _bytes: &[u8]) -> Result<u64, String> {
    Err("T2: not implemented yet".into())
}
