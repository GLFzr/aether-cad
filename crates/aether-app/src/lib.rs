pub mod chassis;
pub mod cli;
pub mod commands;
pub mod fsec_battery;
pub mod fsec_battery_5d;
pub mod porsche911;
pub mod pose_export;
pub mod server;
/// WP-I5: dependency-free SHA-256 shared with `build.rs` for the embedded-UI integrity table.
pub mod sha256;
pub mod turbofan_engine;
/// WP-I5: embedded offline hosting of the prebuilt Workbench UI.
pub mod ui;
