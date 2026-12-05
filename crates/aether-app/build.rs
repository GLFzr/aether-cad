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

    let mut generated = String::new();
    generated.push_str(
        "// @generated by crates/aether-app/build.rs (WP-I5) — do not edit by hand.\n\
         //\n\
         // One entry per file of the prebuilt `apps/workbench-ui/dist` bundle, embedded with\n\
         // `include_bytes!` so the packaged binary hosts the workbench with no Node/Vite/network.\n\n\
         /// One embedded file of the prebuilt Workbench UI bundle.\n\
         #[derive(Debug, Clone, Copy)]\n\
         pub struct EmbeddedUiAsset {\n\
         \x20   /// URL path relative to the web root, e.g. `assets/index-B52g5LG4.js`.\n\
         \x20   pub path: &'static str,\n\
         \x20   /// HTTP `Content-Type` for this asset.\n\
         \x20   pub mime: &'static str,\n\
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
        generated.push_str(&format!(
            "    EmbeddedUiAsset {{ path: \"index.html\", mime: \"text/html; charset=utf-8\", \
             bytes: include_bytes!({:?}) }},\n",
            placeholder_path.to_string_lossy().replace('\\', "/")
        ));
    }
    for (url_path, abs) in &files {
        generated.push_str(&format!(
            "    EmbeddedUiAsset {{ path: {:?}, mime: {:?}, bytes: include_bytes!({:?}) }},\n",
            url_path,
            mime_for(url_path),
            abs.to_string_lossy().replace('\\', "/")
        ));
    }
    generated.push_str("];\n");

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
