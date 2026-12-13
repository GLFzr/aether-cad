//! **Reserved** — `routes/fea.rs`, owned by **WP-24.1** (CSR solver / thermal / TNP face loads).
//!
//! The asynchronous queue such a solve needs already exists: `POST /api/jobs` (`routes/session.rs`)
//! and [`crate::jobs::JobManager`] were built for exactly this, so WP-24.1 adds a job *kind* rather
//! than a second threading model.

use super::{Request, Response};
use crate::server::LiveAppBackend;

/// No FEA route is claimed yet (WP-24.1 fills this in).
pub(crate) fn handle(_backend: &LiveAppBackend, _request: &Request<'_>) -> Option<Response> {
    None
}
