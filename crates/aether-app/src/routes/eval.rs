//! **Reserved** — `routes/eval.rs`, owned by **WP-18.5** (Gate-S evaluation-channel fixes).
//!
//! `POST /api/evaluate` itself stays in `server.rs`: C1 compares that route's in-process answer with
//! its over-HTTP answer byte for byte, so moving it during Wave 4 would have made the strongest
//! contract in the project depend on this wave. WP-18.5 can move it here once it owns the eval
//! channel, and the dispatcher will pick it up without another change.

use super::{Request, Response};
use crate::server::LiveAppBackend;

/// No evaluation route is claimed here yet (`server.rs` still answers `POST /api/evaluate`).
pub(crate) fn handle(_backend: &LiveAppBackend, _request: &Request<'_>) -> Option<Response> {
    None
}
