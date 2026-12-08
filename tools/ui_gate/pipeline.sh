#!/usr/bin/env bash
# AETHER-CAD · Phase-17 GUI delivery pipeline (frontend -> embedded exe)
# =============================================================================
# Usage:
#   tools/ui_gate/pipeline.sh              # tsc + vitest + build + manifest + exe + offline gate
#   tools/ui_gate/pipeline.sh --ui-only    # skip the Rust steps (fast inner loop)
#   tools/ui_gate/pipeline.sh --check      # verify manifest only (no build)
#
# Why this script exists (research 04_ui_build_toolchain.md):
#  - node/npm/pnpm are not on PATH on the delivery host: use the DSH bundled runtimes.
#  - `apps/workbench-ui/dist` is a force-tracked prebuilt artifact bound by a SHA-256
#    manifest; changing src without rebuilding dist ships a stale UI silently.
#  - rebuilding the exe without OCCT_ROOT silently drops the NURBS C++ bridge.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

NODE_DIR="${NODE_DIR:-/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin}"
PNPM="${PNPM:-/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs}"
CARGO="${CARGO:-/c/Users/zsfzr/.cargo/bin/cargo.exe}"
export OCCT_ROOT="${OCCT_ROOT:-G:\\newcad\\target\\occt-prebuilt\\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD}"
export PATH="$NODE_DIR:$PATH"
# The product binary must land in target/release (the desktop launcher + shortcut point there).
# An inherited CARGO_TARGET_DIR (e.g. target/analytic from the three-build gate) would silently
# send it elsewhere, so clear it unless the caller explicitly overrides this script.
unset CARGO_TARGET_DIR

UI_DIR="apps/workbench-ui"
MANIFEST="$UI_DIR/prebuilt.integrity.sha256"
started=$(date +%s)

step() { printf '\n=== %s ===\n' "$1"; }
elapsed() { echo "  ($(( $(date +%s) - started ))s total)"; }

if [[ "${1:-}" == "--check" ]]; then
  step "manifest check"
  python tools/ui_gate/regen_manifest.py --check
  exit 0
fi

step "tsc --noEmit"
node "$PNPM" --dir "$UI_DIR" exec tsc --noEmit
elapsed

step "vitest run"
node "$PNPM" --dir "$UI_DIR" exec vitest run
elapsed

step "vite build (writes $UI_DIR/dist)"
node "$PNPM" --dir "$UI_DIR" exec vite build
elapsed

step "regenerate integrity manifest"
python tools/ui_gate/regen_manifest.py --write
python tools/ui_gate/regen_manifest.py --check
elapsed

if [[ "${1:-}" == "--ui-only" ]]; then
  echo
  echo "OK: UI-only pipeline finished. Commit dist + manifest (git add -f $UI_DIR/dist)."
  exit 0
fi

step "cargo build -p aether-app --release (embeds dist)"
"$CARGO" build -p aether-app --release > /tmp/aether_gui_cargo_build.log 2>&1 || {
  tail -40 /tmp/aether_gui_cargo_build.log >&2
  exit 1
}
tail -5 /tmp/aether_gui_cargo_build.log
if grep -q "NURBS bridge not built" /tmp/aether_gui_cargo_build.log; then
  echo "ERROR: NURBS bridge was not built - OCCT_ROOT is wrong or missing. Refusing to ship." >&2
  exit 1
fi
elapsed

step "offline packaging gate (wp_i5_offline_ui, 8 tests)"
"$CARGO" test --release -p aether-app --test wp_i5_offline_ui
elapsed

echo
echo "OK: pipeline finished. Binary: target/release/aether-app.exe"
echo "Smoke: target/release/aether-app.exe --serve 7878 --ui   (then open http://127.0.0.1:7878/)"
