//! **Reserved** — `routes/sheetmetal.rs`, owned by the Phase-24 sheet-metal work package.
//!
//! See `routes/assembly.rs` for the wiring contract.

use super::{Request, Response};
use crate::server::LiveAppBackend;

/// No sheet-metal route is claimed yet.
pub(crate) fn handle(_backend: &LiveAppBackend, _request: &Request<'_>) -> Option<Response> {
    None
}
