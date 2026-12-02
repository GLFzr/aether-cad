//! Shared helpers for the `aether-app` integration suites.
//!
//! This module is included with `#[path = "support/mod.rs"] mod support;` from
//! the individual integration-test crates: `cargo` only turns top-level
//! `tests/*.rs` files into test binaries, so a subdirectory module is compiled
//! into each suite instead of becoming a target of its own.

use std::path::{Path, PathBuf};

/// Scratch directory that is unique per process **and** per call, and that
/// removes itself when dropped (including during a panic unwinding out of a
/// failing test).
///
/// The chassis suite used to export into the fixed path
/// `<%TEMP%>/aether_cad_chassis_test_eval`, and the capability suite wrote its
/// SSI probes into the fixed path `<%TEMP%>/aether_cad_ssi_probes`. Two
/// `cargo test` processes running concurrently on one machine (two git
/// worktrees, or a second run started while the first is still going) then race
/// on exactly the same files and the loser dies with a sharing violation:
/// `write 01_Main_Floorpan_Tunnel.stp: 拒绝访问 (os error 5)`.
///
/// Uniqueness comes from the pid, the wall-clock nanoseconds and a per-process
/// sequence counter, so neither two processes nor two threads can collide.
pub struct ScratchDir(PathBuf);

impl ScratchDir {
    pub fn new(tag: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Self(std::env::temp_dir().join(format!("{}-{}-{}-{}", tag, std::process::id(), nanos, seq)))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        // Best-effort cleanup: a failure here must never mask a test result, and
        // the directory only ever holds regenerated build artefacts.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
