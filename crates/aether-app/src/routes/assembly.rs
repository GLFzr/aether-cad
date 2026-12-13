//! **Reserved** — `routes/assembly.rs`, owned by **WP-23.1** (`aether-assembly` entry points).
//!
//! WP-19.1 creates this file so the wave that adds the assembly workbench only has to fill in
//! [`handle`]: the dispatcher already calls it (`routes/mod.rs`, `MODULES`), the token check, the
//! status-code vocabulary and the `Request`/`Response` shapes are already there.
//!
//! Returning `None` is the contract: "this module does not own that path", and the next module in
//! the table (or `server.rs`) gets its turn. It must never return a fabricated 200.

use super::{Request, Response};
use crate::server::LiveAppBackend;

/// No assembly route is claimed yet (WP-23.1 fills this in).
pub(crate) fn handle(_backend: &LiveAppBackend, _request: &Request<'_>) -> Option<Response> {
    None
}
