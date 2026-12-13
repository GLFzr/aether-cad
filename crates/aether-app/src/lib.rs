pub mod chassis;
pub mod cli;
pub mod commands;
pub mod fsec_battery;
pub mod fsec_battery_5d;
/// WP-19.1: the asynchronous job queue behind `POST /api/jobs` (`/api/health` must stay < 5 ms).
pub mod jobs;
pub mod porsche911;
pub mod pose_export;
/// WP-19.1: the modular HTTP routes of the live control surface (session/UI/edit/sketch + reserved
/// slots for the Phase 20–24 workbenches).
pub mod routes;
pub mod server;
/// WP-19.1: the session hub — documents, the unified Undo/Redo stack, the SSE bus and the GUI mirror.
pub mod session_hub;
/// WP-I5: dependency-free SHA-256 shared with `build.rs` for the embedded-UI integrity table.
pub mod sha256;
pub mod turbofan_engine;
/// WP-I5: embedded offline hosting of the prebuilt Workbench UI.
pub mod ui;
