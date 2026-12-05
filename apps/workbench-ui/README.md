# AETHER-CAD Workbench UI (React + Vite + Tailwind)

The desktop workbench for AETHER-CAD. It talks to the Rust live-kernel server
(`crates/aether-app/src/server.rs`) over HTTP at `http://127.0.0.1:7878` by default.

## Production delivery (no Node on the user machine)

The Vite production build output in **`dist/` is checked into this repository as a prebuilt
artifact**. `crates/aether-app/build.rs` compiles every file of `dist/` into the `aether-app`
executable with `include_bytes!`, and `crates/aether-app/src/ui.rs` serves it at `/` — so the
packaged product is one self-contained binary:

```
cargo build -p aether-app --release
target/release/aether-app.exe --serve 7878 --ui        # browse to http://127.0.0.1:7878/
```

No Node, Vite, npm, package manager or network connection is used by the packaged app. A
double-click launcher lives in [`apps/desktop-shell/`](../desktop-shell/README.md).

> **The packaged app must serve the UI on `127.0.0.1:7878`.** The kernel base URL is baked into the
> bundle at Vite build time (see "Backend URL" below); serving the UI on another port loads the
> workbench but leaves it unable to reach the kernel.

### Prebuilt bundle integrity (P1/P2)

The committed `dist/` bytes are pinned twice:

* `apps/workbench-ui/prebuilt.integrity.sha256` — a committed `sha256sum` manifest and the
  independent oracle. `crates/aether-app/build.rs` verifies `dist/` against it at build time, and
  `crates/aether-app/tests/wp_i5_offline_ui.rs` asserts the same manifest, the build-time
  `(path, len, sha256)` table, the committed `dist/` file and the bytes served over HTTP all agree.
  A same-length byte change to `dist/` therefore fails the build and the tests.
* The repository `.gitattributes` pins `apps/workbench-ui/dist/** -text`, so the bundle is never
  touched by EOL conversion: blob bytes == checkout bytes == embedded bytes == HTTP bytes.

```
apps/workbench-ui/prebuilt-integrity.sh          # verify dist/ against the manifest (no Node)
apps/workbench-ui/prebuilt-integrity.sh --write  # regenerate ONLY after an intentional pnpm build
```

> `dist/` is listed in the repository `.gitignore` (Vite output) but is force-tracked because the
> delivery hosts have no Node toolchain; see
> `docs/evidence/waves/WP-I5/REPORT.md` for the full delivery-shape evidence.

## Development (requires Node)

```
pnpm install
pnpm dev              # Vite dev server, still uses the Rust kernel on 127.0.0.1:7878
pnpm build            # tsc --noEmit && vite build  ->  dist/
pnpm test             # vitest
```

After `pnpm build`, regenerate the integrity manifest
(`apps/workbench-ui/prebuilt-integrity.sh --write`) and rebuild `aether-app` to embed the new
bundle — the build fails on a manifest mismatch by design.

## Backend URL

`src/config/runtime.ts` resolves the kernel base URL from `VITE_BACKEND_URL` at build time
(default `http://127.0.0.1:7878`, no trailing slash). The value is baked into the bundle, so
**the packaged app must be served on 127.0.0.1:7878**; a non-default port requires rebuilding the
UI with the matching `VITE_BACKEND_URL` (then regenerate the manifest and rebuild `aether-app`).
