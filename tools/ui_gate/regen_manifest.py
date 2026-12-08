#!/usr/bin/env python3
"""Regenerate / verify the prebuilt Workbench UI integrity manifest (Phase 17).

The committed manifest binds the Vite production bundle in ``apps/workbench-ui/dist``
to exact SHA-256 digests. Two independent consumers read it:

* ``crates/aether-app/build.rs``  - fails the build when ``dist`` drifts from it.
* ``crates/aether-app/tests/wp_i5_offline_ui.rs`` - asserts manifest == embedded == served bytes.

Format (one line per bundle file, git-bash/coreutils style, comment lines ignored)::

    <sha256>  dist/<path relative to apps/workbench-ui>

Why this script exists: the delivery hosts do not always expose ``sha256sum`` (and
``prebuilt-integrity.sh --write`` rewrites the file losing the explanatory header).
This script is stdlib-only Python 3 and reproduces the committed bytes exactly.

Usage::

    python tools/ui_gate/regen_manifest.py --check      # verify (exit 1 on drift)
    python tools/ui_gate/regen_manifest.py --write      # rewrite after an intentional build
    python tools/ui_gate/regen_manifest.py --check --ui-root apps/workbench-ui
"""

from __future__ import annotations

import argparse
import hashlib
import sys
from pathlib import Path

DEFAULT_UI_ROOT = Path("apps/workbench-ui")
MANIFEST_NAME = "prebuilt.integrity.sha256"
BUNDLE_DIR = "dist"

DEFAULT_HEADER = """\
# AETHER-CAD Workbench prebuilt bundle integrity manifest (WP-I5)
#
# The Vite output in apps/workbench-ui/dist is force-tracked as a prebuilt artifact (the delivery
# hosts have no Node). crates/aether-app/build.rs embeds those bytes with include_bytes! and
# verifies them against this file at build time, so a byte-level change to dist that is not
# accompanied by a deliberate manifest update fails the build instead of shipping silently.
#
# Regenerate ONLY after an intentional `vite build`:
#   python tools/ui_gate/regen_manifest.py --write
# Verify any time (no Node needed):
#   python tools/ui_gate/regen_manifest.py --check
#
# (Git Bash / coreutils format: "<sha256>  dist/<path>", one line per bundle file, no spaces in
#  paths; comment lines starting with '#' are ignored.)
"""


def bundle_files(ui_root: Path) -> list[Path]:
    bundle = ui_root / BUNDLE_DIR
    if not bundle.is_dir():
        raise SystemExit(f"error: {bundle} does not exist; run `vite build` first")
    files = sorted(p for p in bundle.rglob("*") if p.is_file())
    if not files:
        raise SystemExit(f"error: {bundle} is empty; run `vite build` first")
    return files


def digest(entry_lines: list[str], ui_root: Path) -> list[str]:
    return entry_lines


def entry_lines(ui_root: Path) -> list[str]:
    lines: list[str] = []
    for path in bundle_files(ui_root):
        rel = path.relative_to(ui_root).as_posix()
        sha = hashlib.sha256(path.read_bytes()).hexdigest()
        lines.append(f"{sha}  {rel}")
    return lines


def read_manifest(manifest: Path) -> tuple[list[str], list[str]]:
    """Return (comment_header_lines, entry_lines) from a committed manifest."""
    raw = manifest.read_bytes().decode("utf-8")
    lines = [line.rstrip("\r") for line in raw.split("\n")]
    while lines and lines[-1] == "":
        lines.pop()
    header: list[str] = []
    entries: list[str] = []
    for line in lines:
        if line.startswith("#"):
            header.append(line)
        elif line.strip():
            entries.append(line)
    return header, entries


def render(header_lines: list[str], entries: list[str]) -> str:
    header = "\n".join(header_lines) if header_lines else DEFAULT_HEADER.rstrip("\n")
    return header + "\n" + "\n".join(entries) + "\n"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--ui-root", default=str(DEFAULT_UI_ROOT), help="workbench-ui root (default: apps/workbench-ui)")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="verify dist against the manifest (default)")
    mode.add_argument("--write", action="store_true", help="rewrite the manifest from the current dist")
    args = parser.parse_args(argv)

    ui_root = Path(args.ui_root)
    manifest = ui_root / MANIFEST_NAME

    computed = entry_lines(ui_root)
    if args.write:
        header: list[str] = []
        if manifest.is_file():
            header, _ = read_manifest(manifest)
        manifest.write_bytes(render(header, computed).encode("utf-8"))
        print(f"OK: wrote {len(computed)} entries to {manifest}")
        for line in computed:
            print("  " + line)
        return 0

    if not manifest.is_file():
        print(f"error: manifest not found: {manifest}", file=sys.stderr)
        return 1
    _, committed = read_manifest(manifest)
    # Order is not meaningful (it historically followed the shell glob
    # `dist/index.html dist/assets/*.js dist/assets/*.css`), so compare the entry sets and
    # reject duplicate/ambiguous lines explicitly instead of relying on line order.
    committed_set = set(committed)
    computed_set = set(computed)
    if len(committed_set) != len(committed):
        print("ERROR: duplicate entries in the committed manifest", file=sys.stderr)
        return 1
    if len(computed_set) != len(computed):
        print("ERROR: duplicate bundle digests produced from dist", file=sys.stderr)
        return 1
    if committed_set == computed_set:
        print(f"OK: dist matches manifest ({len(computed)} entries, {manifest})")
        return 0

    print("ERROR: dist drifted from the committed manifest", file=sys.stderr)
    committed_set = set(committed)
    computed_set = set(computed)
    for line in sorted(committed_set - computed_set):
        print("  manifest-only:", line, file=sys.stderr)
    for line in sorted(computed_set - committed_set):
        print("  dist-only:    ", line, file=sys.stderr)
    print("Fix: if the change is intentional run `vite build` then `--write`; otherwise restore dist.",
          file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
