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

After `pnpm build`, rebuild `aether-app` to embed the new bundle.

## Backend URL

`src/config/runtime.ts` resolves the kernel base URL from `VITE_BACKEND_URL` at build time
(default `http://127.0.0.1:7878`, no trailing slash). The value is baked into the bundle, so a
non-default server port requires rebuilding the UI with the matching `VITE_BACKEND_URL`.
