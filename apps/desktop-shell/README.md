# AETHER-CAD Workbench — offline launcher & desktop-shell decision (WP-I5)

This directory is the **desktop-shell substitute** for the AETHER-CAD Workbench UI. It exists
because the delivery shape is:

> one self-contained executable (`aether-app.exe`) that already contains the whole Workbench UI
> (React + Vite + Tailwind production bundle) compiled into its bytes, plus a double-click launcher
> that opens it in a chromeless browser window.

Nothing here needs Node, Vite, npm, a package manager or an internet connection.

## Quick start (end user, offline)

1. Build the executable once (needs only a Rust toolchain; no Node, no network):

   ```
   cargo build -p aether-app --release
   ```

2. Double-click **`aether-workbench.bat`** (no arguments).

   The launcher:
   * locates `target\release\aether-app.exe` (falls back to `target\debug\aether-app.exe`);
   * runs `aether-app --serve 7878 --ui --open`;
   * the binary serves the embedded UI at `http://127.0.0.1:7878/` and opens it in a
     **Edge/Chrome `--app=` window** (no address bar, own taskbar entry → looks like a desktop app);
     if no Chromium-family browser is installed it falls back to the default browser.

> **The port must be 7878.** The Workbench bundle's kernel base URL is baked in at Vite build time
> (`apps/workbench-ui/src/config/runtime.ts`: `VITE_BACKEND_URL`, default `http://127.0.0.1:7878`).
> Serving the UI on another port still loads the UI, but its kernel calls keep targeting 7878, so the
> workbench shows "Cannot reach AETHER kernel". If 7878 is busy, free it (or rebuild the UI with
> `VITE_BACKEND_URL=http://127.0.0.1:<port>` and rebuild `aether-app`); do **not** just pass another
> port. `aether-app` prints this warning explicitly when started on a non-7878 port, and the
> launcher's error message repeats it.

You can also run it headless and open the URL yourself:

```
target\release\aether-app.exe --serve 7878
# then browse to http://127.0.0.1:7878/
```

## What "embedded" means (proof)

`crates/aether-app/build.rs` walks `apps/workbench-ui/dist/**` at compile time and generates a
`include_bytes!` table; `crates/aether-app/src/ui.rs` serves those bytes at `/`. The acceptance test
`crates/aether-app/tests/wp_i5_offline_ui.rs::packaged_app_runs_offline` spawns the real executable
with **an empty `PATH`** (no `node`, `npm`, `pnpm`, `vite` anywhere) from a temporary working
directory that contains no UI bundle, then fetches `/` and every referenced asset over a real TCP
socket. It passes only if the UI bytes come from the binary.

## Desktop-shell options evaluated (and why this shape was chosen)

| Option | Verdict for this work package | Evidence |
| --- | --- | --- |
| **Embedded UI + browser `--app=` window (chosen)** | Works offline, zero new dependencies, zero new runtime | `packaged_app_runs_offline` test; Edge/Chrome present on the delivery host (`C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe`) |
| **Tauri v2 shell** (`aether-workbench.exe`) | Technically possible (WebView2 runtime 158.0.4370.45 is installed) but **out of scope for this WP**: it requires adding `tauri`, `tauri-build`, `wry`, `webview2-com` … to the workspace root `Cargo.toml`/`Cargo.lock`, which is outside the allowed write scope (`apps/**` + `crates/aether-app/**` UI-hosting wiring only), and it pulls a large dependency tree into every build. Deferred with a concrete unlock path below. | `~/.cargo/registry` contains **0** `tauri*`/`wry*`/`webview2-com*` crates; `Cargo.lock` has 243 packages, all unrelated to GUI shells |
| **Electron shell** | Rejected: requires Node/npm to fetch a ~100 MB Electron runtime, and the delivery hosts have no Node installed (`node --version` → command not found). It would also be the opposite of "packaged app runs offline". | `node`, `npm`, `pnpm` all absent from the machine |

**Unlock path for a native Tauri shell (future WP):** add a separate crate (e.g.
`apps/desktop-tauri/`) that depends on `tauri` v2, set `frontendDist` to `../workbench-ui/dist`,
reuse the same embedded-assets guarantee (Tauri bundles the dist directory into the exe), and
verify with WebView2 present. That changes the workspace lock file, so it belongs to a WP whose
write scope includes `Cargo.toml`/`Cargo.lock`.

## Rebuilding the UI bundle (maintainers only — requires Node)

`apps/workbench-ui/dist/` is a **prebuilt artifact checked into the repository** because the
delivery hosts for this work package have no Node toolchain. To regenerate it:

```
cd apps/workbench-ui
pnpm install
pnpm build            # tsc --noEmit && vite build  ->  apps/workbench-ui/dist/
cd ../..
cargo build -p aether-app --release
```

The build script detects `dist/index.html`; if the bundle is missing it embeds an explicit
"bundle not embedded" placeholder page and `packaged_app_runs_offline` fails — it never silently
ships a fake UI.
