#!/usr/bin/env bash
# WP-I5 — prebuilt Workbench UI bundle integrity (no Node required).
#
# The Vite output in dist/ is force-tracked as a prebuilt artifact. `crates/aether-app/build.rs`
# embeds it byte-for-byte and verifies it against `prebuilt.integrity.sha256`; a byte-level change
# without a manifest update fails the build (and the WP-I5 tests) instead of shipping silently.
#
# Usage (run from this directory, or anywhere — it cd's to its own directory):
#   ./prebuilt-integrity.sh            # verify dist/ against the committed manifest (exit 1 on drift)
#   ./prebuilt-integrity.sh --write    # regenerate the manifest (ONLY after an intentional `pnpm build`)
set -uo pipefail
cd "$(dirname "$0")" || exit 1

manifest="prebuilt.integrity.sha256"
files=(dist/index.html dist/assets/*.js dist/assets/*.css)

case "${1:-}" in
    --write)
        # shellcheck disable=SC2086
        sha256sum "${files[@]}" >"$manifest"
        echo "wrote $manifest"
        exit 0
        ;;
    "")
        if [ ! -f "$manifest" ]; then
            echo "ERROR: $manifest is missing" >&2
            exit 1
        fi
        report=$(grep -v '^[[:space:]]*#' "$manifest" | sha256sum -c - 2>&1)
        status=$?
        if [ "$status" -ne 0 ]; then
            printf '%s\n' "$report" >&2
            echo "ERROR: the prebuilt bundle drifted from $manifest" >&2
            echo "       (intentional rebuild? run: ./prebuilt-integrity.sh --write and rebuild aether-app)" >&2
            exit 1
        fi
        echo "OK: dist matches $manifest"
        exit 0
        ;;
    *)
        echo "usage: $0 [--write]" >&2
        exit 2
        ;;
esac
