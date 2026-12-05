//! Embeds the prebuilt AETHER-CAD Workbench UI into the `aether-app` binary.
//!
//! # Why this exists (WP-I5)
//!
//! The workbench ships as a React + Vite + Tailwind single-page app under
//! `apps/workbench-ui`. Requirements for the packaged product are that a user can double-click /
//! launch `aether-app --serve <port>` and open the UI **offline** — no Node, no Vite dev server,
//! no npm registry, no CDN. The `apps/workbench-ui/dist/` directory is the Vite production build
//! output; this build script walks it and generates a Rust module with one `include_bytes!` entry
//! per file, so the whole UI (HTML + content-hashed JS/CSS) is compiled into the executable.
//!
//! # Offline/prebuilt-assets policy
//!
//! `apps/workbench-ui/dist` is a *prebuilt* artifact checked into the repo (see
//! `.gitignore` note in `docs/evidence/waves/WP-I5/REPORT.md`): the delivery hosts for this work
//! package have no Node toolchain, so rebuilding the bundle on the build machine is not possible.
//! If `dist/` is missing, the build still succeeds but embeds an explicit placeholder page, and the
//! `packaged_app_runs_offline` test fails loudly rather than silently pretending the real UI was
//! packaged. Regenerating the real bundle needs Node (`pnpm install && pnpm build` in
//! `apps/workbench-ui`) — documented in `apps/workbench-ui/README` and the WP-I5 report.
//!
//! Nothing here reads the environment or the network: a fresh checkout plus a Rust toolchain is
//! enough to produce a fully self-contained binary.

use std::path::{Path, PathBuf};

/// Dependency-free SHA-256 shared with the crate (`crate::sha256`): every embedded asset gets a
/// build-time `(len, sha256)` fingerprint so the packaged bytes can be verified against the
/// committed `apps/workbench-ui/dist` bytes without trusting a same-source length comparison.
mod sha256 {
    include!("src/sha256.rs");
}

/// Extension → `Content-Type` mapping used for both the generated table and the HTTP layer.
fn mime_for(path: &str) -> &'static str {
    let ext = path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Recursively collect `(url_path, absolute_path)` for every regular file under `dir`.
fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    // Deterministic order: the generated table must not depend on filesystem enumeration order.
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_files(root, &path, out);
        } else if file_type.is_file() {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let rel_url = rel
                .components()
                .filter_map(|c| c.as_os_str().to_str())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel_url, path));
        }
    }
}

/// Minimal, honest page used only when `apps/workbench-ui/dist` is absent.
const PLACEHOLDER_INDEX_HTML: &str = r#"<!doctype html>
<html lang="en" class="dark">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>AETHER-CAD Workbench UI (bundle not embedded)</title>
  </head>
  <body>
    <main id="root">
      <h1>AETHER-CAD Workbench UI is not embedded in this build</h1>
      <p>The React bundle was missing at <code>apps/workbench-ui/dist</code> when this binary was
      compiled. Rebuild it with Node (<code>pnpm install &amp;&amp; pnpm build</code>) and rebuild
      <code>aether-app</code>. The HTTP API is still served normally.</p>
    </main>
  </body>
</html>
"#;

/// One bundle file with the exact bytes' length and SHA-256 fingerprint.
struct AssetRow {
    url_path: String,
    abs: PathBuf,
    len: usize,
    sha256_hex: String,
}

/// Parse a `sha256sum`-style integrity manifest into `(bundle-relative path, sha256 hex)` pairs.
///
/// Accepted line format: `<sha256>  dist/<path>` (Git Bash / coreutils; a leading `*` binary-mode
/// marker is tolerated). `#` comment lines and blank lines are ignored.
fn parse_integrity_manifest(text: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(digest), Some(path)) = (parts.next(), parts.next()) else {
            continue;
        };
        let path = path.strip_prefix('*').unwrap_or(path);
        let Some(relative) = path.strip_prefix("dist/") else {
            continue;
        };
        entries.push((relative.to_string(), digest.to_ascii_lowercase()));
    }
    entries
}

/// Fail the build when the committed prebuilt bundle and its integrity manifest disagree.
///
/// This is what makes a one-byte, same-length edit of `apps/workbench-ui/dist` observable: the
/// manifest is authored deliberately (never regenerated by the build), so the build refuses to embed
/// a bundle it cannot vouch for.
fn verify_integrity_manifest(manifest_dir: &Path, rows: &[AssetRow]) {
    let path = manifest_dir.join("../../apps/workbench-ui/prebuilt.integrity.sha256");
    println!("cargo:rerun-if-changed={}", path.display());
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!(
            "cargo:warning=WP-I5: {} is missing; the prebuilt UI bundle is embedded without an \
             independent integrity check. Restore the committed manifest (see apps/workbench-ui/README.md).",
            path.display()
        );
        return;
    };
    let entries = parse_integrity_manifest(&text);
    let mut problems: Vec<String> = Vec::new();
    for row in rows {
        match entries.iter().find(|(entry_path, _)| entry_path == &row.url_path) {
            None => problems.push(format!(
                "asset '{}' is not covered by the manifest (sha256 {})",
                row.url_path, row.sha256_hex
            )),
            Some((_, expected)) if expected != &row.sha256_hex => problems.push(format!(
                "asset '{}' sha256 is {} on disk but {} in the manifest",
                row.url_path, row.sha256_hex, expected
            )),
            Some(_) => {}
        }
    }
    for (entry_path, _) in &entries {
        if !rows.iter().any(|row| &row.url_path == entry_path) {
            problems.push(format!(
                "manifest lists '{}' but the bundle no longer contains it",
                entry_path
            ));
        }
    }
    if !problems.is_empty() {
        panic!(
            "WP-I5: prebuilt Workbench UI integrity manifest mismatch ({}):\n  {}\n\
             The committed bundle and apps/workbench-ui/prebuilt.integrity.sha256 disagree. If the UI \
             was intentionally rebuilt with Node, regenerate the manifest:\n  \
             cd apps/workbench-ui && pnpm build && sha256sum dist/index.html dist/assets/*.js \
             dist/assets/*.css > prebuilt.integrity.sha256",
            path.display(),
            problems.join("\n  ")
        );
    }
}

fn main() {
    // Re-run when the prebuilt bundle changes (this is the only input to the generated module).
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../apps/workbench-ui/dist");

    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set for build scripts"));
    let ui_root = manifest_dir.join("../../apps/workbench-ui/dist");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set for build scripts"));

    let bundle_present = ui_root.join("index.html").is_file();
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if bundle_present {
        collect_files(&ui_root, &ui_root, &mut files);
    }
    println!("cargo:rerun-if-changed={}", ui_root.display());
    for (_, abs) in &files {
        println!("cargo:rerun-if-changed={}", abs.display());
    }

    // The placeholder page must exist on disk for `include_bytes!`; write it into OUT_DIR rather
    // than the source tree so a read-only checkout still builds.
    let placeholder_path = out_dir.join("ui_placeholder_index.html");
    if !bundle_present {
        std::fs::write(&placeholder_path, PLACEHOLDER_INDEX_HTML).expect("write placeholder UI page into OUT_DIR");
    }

    // Read every bundle file once: its exact bytes, length and SHA-256 fingerprint.
    let rows: Vec<AssetRow> = files
        .iter()
        .map(|(url_path, abs)| {
            let bytes =
                std::fs::read(abs).unwrap_or_else(|error| panic!("read UI asset {} failed: {error}", abs.display()));
            let sha256_hex = sha256::hex(&bytes);
            AssetRow {
                url_path: url_path.clone(),
                abs: abs.clone(),
                len: bytes.len(),
                sha256_hex,
            }
        })
        .collect();

    // The committed manifest is the independent oracle for "the prebuilt bundle was not tampered
    // with": it is NOT regenerated by this build, so changing a dist byte without deliberately
    // updating the manifest fails here (and therefore makes `cargo test` red) instead of shipping.
    if bundle_present {
        verify_integrity_manifest(&manifest_dir, &rows);
    }

    let mut generated = String::new();
    generated.push_str(
        "// @generated by crates/aether-app/build.rs (WP-I5) — do not edit by hand.\n\
         //\n\
         // One entry per file of the prebuilt `apps/workbench-ui/dist` bundle, embedded with\n\
         // `include_bytes!` so the packaged binary hosts the workbench with no Node/Vite/network.\n\
         // `len`/`sha256_hex` are computed by the build script from the same file bytes that\n\
         // `include_bytes!` embeds, so tests can prove served bytes == committed dist bytes.\n\n\
         /// One embedded file of the prebuilt Workbench UI bundle.\n\
         #[derive(Debug, Clone, Copy)]\n\
         pub struct EmbeddedUiAsset {\n\
         \x20   /// URL path relative to the web root, e.g. `assets/index-B52g5LG4.js`.\n\
         \x20   pub path: &'static str,\n\
         \x20   /// HTTP `Content-Type` for this asset.\n\
         \x20   pub mime: &'static str,\n\
         \x20   /// Exact byte length of the embedded file.\n\
         \x20   pub len: usize,\n\
         \x20   /// Lowercase hex SHA-256 of the embedded file bytes (build-time fingerprint).\n\
         \x20   pub sha256_hex: &'static str,\n\
         \x20   /// Exact file bytes as produced by the Vite production build.\n\
         \x20   pub bytes: &'static [u8],\n\
         }\n\n",
    );
    let present = bundle_present;
    generated.push_str(&format!(
        "/// True when a real `apps/workbench-ui/dist` bundle was embedded (false = placeholder only).\n\
         pub const UI_BUNDLE_PRESENT: bool = {present};\n\
         /// Directory the bundle was read from, relative to the crate root (diagnostics only).\n\
         pub const UI_BUNDLE_SOURCE: &str = \"apps/workbench-ui/dist\";\n\n\
         /// Every embedded UI asset, ordered by URL path for deterministic lookup.\n\
         pub static UI_ASSETS: &[EmbeddedUiAsset] = &[\n"
    ));

    if !present {
        let placeholder_sha = sha256::hex(PLACEHOLDER_INDEX_HTML.as_bytes());
        generated.push_str(&format!(
            "    EmbeddedUiAsset {{ path: \"index.html\", mime: \"text/html; charset=utf-8\", \
             len: {}, sha256_hex: {:?}, bytes: include_bytes!({:?}) }},\n",
            PLACEHOLDER_INDEX_HTML.len(),
            placeholder_sha,
            placeholder_path.to_string_lossy().replace('\\', "/")
        ));
    }
    let mut fingerprint_lines: Vec<String> = Vec::new();
    for row in &rows {
        fingerprint_lines.push(format!("{}\0{}\0{}", row.url_path, row.len, row.sha256_hex));
        generated.push_str(&format!(
            "    EmbeddedUiAsset {{ path: {:?}, mime: {:?}, len: {}usize, sha256_hex: {:?}, \
             bytes: include_bytes!({:?}) }},\n",
            row.url_path,
            mime_for(&row.url_path),
            row.len,
            row.sha256_hex,
            row.abs.to_string_lossy().replace('\\', "/")
        ));
    }
    generated.push_str("];\n");

    // One aggregate fingerprint over the ordered (path, len, sha256) rows: handy for a single
    // "which bundle is packaged" value in reports and for cross-machine comparisons.
    let aggregate_sha = sha256::hex(fingerprint_lines.join("\n").as_bytes());
    generated.push_str(&format!(
        "/// Aggregate fingerprint of the embedded bundle: SHA-256 over the ordered\n\
         /// `(path, len, sha256)` rows of [`UI_ASSETS`].\n\
         pub const UI_BUNDLE_SHA256: &str = {:?};\n",
        aggregate_sha
    ));

    let dest = out_dir.join("workbench_ui_assets.rs");
    std::fs::write(&dest, generated).expect("write generated Workbench UI asset table");
    if !present {
        // Only warn when the real bundle is missing: a packaged build without the Workbench UI is a
        // real (visible) warning, while a normal build stays silent.
        println!(
            "cargo:warning=WP-I5: apps/workbench-ui/dist was not found — this binary serves the \
             'UI bundle not embedded' placeholder page. Rebuild the UI with Node \
             (pnpm install && pnpm build in apps/workbench-ui) and rebuild aether-app."
        );
    }
}
