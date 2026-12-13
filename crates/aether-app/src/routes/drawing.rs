//! **Reserved** — `routes/drawing.rs`, owned by **WP-21.3** (vector PDF / drawing sheet entry points).
//!
//! See `routes/assembly.rs` for the wiring contract: this module is already in the dispatcher table,
//! so the drawing workbench only fills in [`handle`].

use super::{Request, Response};
use crate::server::LiveAppBackend;

/// No drawing route is claimed yet (WP-21.3 fills this in).
pub(crate) fn handle(_backend: &LiveAppBackend, _request: &Request<'_>) -> Option<Response> {
    None
}
