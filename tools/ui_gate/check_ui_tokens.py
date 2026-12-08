#!/usr/bin/env python3
"""AETHER-CAD · WP-G0 GUI token/utility gate (PATCH-R1)
=============================================================================
Offline regression gate for the two "silent Tailwind drop" defects found by the
WP-G0 review, plus the material-downgrade rules of 02 §5.3.

What it proves (no network, no browser, no dist rewrite)
--------------------------------------------------------
1. P1-1 — `text-num` / `text-body-em` really land in the *product* CSS:
   every `text-num` / `text-body-em` class used by `src/**/*.tsx` must be
   present in a Tailwind build produced from the real `tailwind.config.js`.
2. P1-2 — no `selection/…` or `fill/…` alpha utility survives in source
   without landing in CSS. `selection` and `fill` are complete colours, so
   `bg-selection/20` / `even:bg-fill/40` are silently dropped by Tailwind; the
   fix uses the pre-blended `bg-selection-tint` / `even:bg-fill-zebra` tokens.
   Every remaining alpha usage is reported with file:line and class.
3. P1-6 — the built CSS carries the real downgrade rules: the low quality tier
   removes `backdrop-filter` (not just the radius), the interaction lock falls
   back to opaque `--mat-solid-*` surfaces, and `prefers-reduced-transparency`
   routes through the same fallback.

How the CSS is produced
-----------------------
`src/styles/tailwind.css` is inlined exactly like `postcss-import` does for
Vite (tokens.css + base.css before the `@tailwind` directives), then compiled
with the repo's own Tailwind CLI into a temp directory. Nothing outside the
temp dir is written.

Exit codes
----------
0  gate green (G0-owned files clean; warnings may list other WPs' files)
1  gate red
2  gate could not run (node/Tailwind missing, build failed)

Usage
-----
    python tools/ui_gate/check_ui_tokens.py               # default: scope=all
    python tools/ui_gate/check_ui_tokens.py --scope=g0    # only WP-G0 files
    python tools/ui_gate/check_ui_tokens.py --strict      # any violation is fatal
    python tools/ui_gate/check_ui_tokens.py --keep-css out.css

`--scope=all` (the default) is the honest "the product CSS must contain every
class the source uses" check. While other WPs are still writing
`src/features/**`, `src/layout/**`, … their violations are reported separately
and only fail the run under `--strict`, so a G0 patch is never blocked by an
in-flight work package it does not own. See docs/evidence/gui_waves/WP-G0/
PATCH_R1.md for the current list.
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

# ── Layout ───────────────────────────────────────────────────────────────────
TOOLS_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOLS_DIR.parent.parent
APP_ROOT = REPO_ROOT / "apps" / "workbench-ui"
SRC_ROOT = APP_ROOT / "src"
STYLES_ROOT = SRC_ROOT / "styles"
TAILWIND_CLI = APP_ROOT / "node_modules" / "tailwindcss" / "lib" / "cli.js"
TAILWIND_CONFIG = "tailwind.config.js"

# Files owned by WP-G0 (the patch's write domain). Violations elsewhere are
# in-flight work from other WPs and are reported as warnings by default.
G0_PREFIXES = (
    "src/components/primitives/",
    "src/styles/",
    "src/design/",
    "src/i18n/",
    "src/components/AppProviders.tsx",
)

# Font steps added by PATCH-R1; must be defined *and* used.
REQUIRED_TYPE_CLASSES = ("text-num", "text-body-em")

# Classes whose group is a complete colour: an alpha modifier can never resolve.
ALPHA_CLASSES = re.compile(
    r"(?<![\w:-])"
    r"((?:[a-zA-Z-]+:)*"  # variant stack (hover:, even:, selection:, …)
    r"(?:bg|text|border|ring|outline|fill|stroke|from|via|to)"
    r"-(?:selection|fill)(?:-[a-z0-9]+)?"  # group + optional key
    r"/\d{1,3})"  # /20, /40, …
)

TYPE_CLASS = re.compile(
    r"(?<![\w:-])((?:[a-zA-Z-]+:)*(?:text-num|text-body-em))(?![-\w])"
)

# Rule-level assertions run against the built CSS (minified). Attribute
# selectors lose their quotes and `-webkit-` prefixes are dropped by the
# minifier, so every selector/property here tolerates both forms.
BUILT_CSS_ASSERTIONS: tuple[tuple[str, str], ...] = (
    (
        "text-num utility generated",
        r"\.text-num\{font-size:var\(--text-num-size\)",
    ),
    (
        "text-num is tabular by definition",
        r"\.(?:text-num|tnum)[^;{}]*\{font-variant-numeric:tabular-nums\}",
    ),
    (
        "text-body-em utility generated with weight 500",
        r"\.text-body-em\{font-size:var\(--text-body-em-size\)[^}]*font-weight:500",
    ),
    ("selection tint utility generated", r"\.bg-selection-tint\{"),
    ("zebra fill utility generated", r"\.even\\:bg-fill-zebra:nth-child"),
    ("selection tint token present", r"--selection-tint:"),
    ("zebra fill token present", r"--fill-zebra:"),
    (
        "low quality tier disables backdrop-filter",
        r':root\[data-quality="?low"?\] \.mat-\w+[^{}]*\{[^}]*(?:-webkit-)?backdrop-filter:none',
    ),
    (
        "interaction lock disables backdrop-filter",
        r':root\[data-interacting="?true"?\] \.mat-\w+[^{}]*\{[^}]*(?:-webkit-)?backdrop-filter:none',
    ),
    (
        "interaction lock swaps to an opaque material",
        r':root\[data-interacting="?true"?\]\{[^}]*--mat-thin-bg:\s*var\(--mat-solid-thin\)',
    ),
    (
        "reduced-transparency swaps to an opaque material",
        r"@media\s*\(prefers-reduced-transparency: ?reduce\)\{[^@]*--mat-thin-bg:\s*var\(--mat-solid-thin\)",
    ),
    (
        "opaque material tokens present",
        r"--mat-solid-popover:",
    ),
)


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def strip_comments(source: str) -> str:
    """Drop block comments and comment-only lines.

    Class names are documented in the file headers (including the *bad*
    patterns this gate forbids), so comments must not trip the scan.
    """
    without_blocks = re.sub(r"/\*[\s\S]*?\*/", "", source)
    kept = [
        line
        for line in without_blocks.splitlines()
        if not re.match(r"^\s*(?://|\*)", line)
    ]
    return "\n".join(kept)


def tailwind_escape(class_name: str) -> str:
    """Escape a Tailwind class the way the generated CSS selector needs it."""
    out = []
    for char in class_name:
        if char in ":/[]().%#,":
            out.append("\\" + char)
        else:
            out.append(char)
    return "".join(out)


def build_css(keep_css: Path | None) -> str:
    """Inline the styles entry and compile it with the real Tailwind config."""
    node = shutil.which("node")
    if node is None:
        print(
            "FAIL  node not found on PATH. Add the runtime bin dir, e.g.\n"
            '      export NODE_DIR="/c/Users/<you>/.dsh/dsh-runtimes/'
            'dsh-primary-runtime/dependencies/node/bin"',
            file=sys.stderr,
        )
        raise SystemExit(2)
    if not TAILWIND_CLI.is_file():
        print(f"FAIL  Tailwind CLI not found: {TAILWIND_CLI}", file=sys.stderr)
        raise SystemExit(2)

    entry = read(STYLES_ROOT / "tailwind.css")
    inlined = entry.replace('@import "./tokens.css";', read(STYLES_ROOT / "tokens.css"))
    inlined = inlined.replace('@import "./base.css";', read(STYLES_ROOT / "base.css"))
    if '@import "./' in inlined:
        print("FAIL  unresolved @import left in the Tailwind entry", file=sys.stderr)
        raise SystemExit(2)

    with tempfile.TemporaryDirectory(prefix="aether-ui-gate-") as tmp:
        tmp_dir = Path(tmp)
        input_css = tmp_dir / "entry.css"
        output_css = tmp_dir / "built.css"
        input_css.write_text(inlined, encoding="utf-8")
        command = [
            node,
            str(TAILWIND_CLI),
            "-i",
            str(input_css),
            "-o",
            str(output_css),
            "-c",
            TAILWIND_CONFIG,
            "--minify",
        ]
        try:
            completed = subprocess.run(
                command,
                cwd=APP_ROOT,
                capture_output=True,
                text=True,
                timeout=300,
            )
        except subprocess.TimeoutExpired:
            print("FAIL  Tailwind build timed out after 300 s", file=sys.stderr)
            raise SystemExit(2)
        if completed.returncode != 0:
            print("FAIL  Tailwind build failed:", file=sys.stderr)
            print(completed.stderr.strip() or completed.stdout.strip(), file=sys.stderr)
            raise SystemExit(2)
        css = read(output_css)
        if keep_css is not None:
            keep_css.write_text(css, encoding="utf-8")
    if not css.strip():
        print("FAIL  Tailwind produced an empty stylesheet", file=sys.stderr)
        raise SystemExit(2)
    return css


def is_g0(path: Path) -> bool:
    relative = path.relative_to(APP_ROOT).as_posix()
    return any(relative.startswith(prefix) for prefix in G0_PREFIXES)


def scan_source_classes(
    patterns: tuple[tuple[str, re.Pattern[str]], ...],
) -> list[tuple[Path, int, str, str, bool]]:
    """Return (file, line, class, kind, g0_owned) for every match."""
    hits: list[tuple[Path, int, str, str, bool]] = []
    for path in sorted(SRC_ROOT.rglob("*.tsx")):
        code = strip_comments(read(path))
        for kind, pattern in patterns:
            for match in pattern.finditer(code):
                line = code[: match.start()].count("\n") + 1
                hits.append((path, line, match.group(1), kind, is_g0(path)))
    return hits


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--scope",
        choices=("all", "g0"),
        default="all",
        help="'all' also counts other WPs' files as violations (default)",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="treat every violation as fatal, even outside the WP-G0 write domain",
    )
    parser.add_argument("--keep-css", type=Path, default=None, help="copy built CSS here")
    parser.add_argument(
        "--css",
        type=Path,
        default=None,
        help="assert against an existing stylesheet (e.g. a vite dist asset) "
        "instead of compiling one",
    )
    args = parser.parse_args()

    if args.css is not None:
        if not args.css.is_file():
            print(f"FAIL  stylesheet not found: {args.css}", file=sys.stderr)
            return 2
        css = args.css.read_text(encoding="utf-8")
        print(f"[0/3] using existing stylesheet: {args.css}")
    else:
        css = build_css(args.keep_css)
    violations: list[str] = []
    warnings: list[str] = []
    checked = 0

    def record(message: str, g0_owned: bool) -> None:
        """G0 files are always fatal; other write domains only under --strict."""
        if not g0_owned and args.scope == "g0":
            return
        if g0_owned or args.strict:
            violations.append(message)
        else:
            warnings.append(message)

    # ── 1. rule-level assertions against the built CSS ──────────────────────
    for label, pattern in BUILT_CSS_ASSERTIONS:
        if re.search(pattern, css) is None:
            violations.append(f"built CSS missing rule: {label} ({pattern})")
    print(f"[1/3] built CSS rules: {len(BUILT_CSS_ASSERTIONS) - len(violations)}"
          f"/{len(BUILT_CSS_ASSERTIONS)} present")

    # ── 2. font steps used by source must exist in the built CSS ────────────
    for path, line, class_name, _kind, g0_owned in scan_source_classes(
        (("font-step", TYPE_CLASS),)
    ):
        if not g0_owned and args.scope == "g0":
            continue
        checked += 1
        needle = "." + tailwind_escape(class_name)
        if needle not in css:
            record(
                f"{path.relative_to(APP_ROOT)}:{line}: {class_name} not in built CSS",
                g0_owned,
            )
    print(f"[2/3] font-step classes checked: {checked}")

    # ── 3. alpha modifiers on complete colours must not appear at all ───────
    alpha_hits = scan_source_classes((("alpha", ALPHA_CLASSES),))
    for path, line, class_name, _kind, g0_owned in alpha_hits:
        if not g0_owned and args.scope == "g0":
            continue
        needle = "." + tailwind_escape(class_name)
        if needle in css:
            continue
        record(
            f"{path.relative_to(APP_ROOT)}:{line}: {class_name} "
            "silently dropped by Tailwind",
            g0_owned,
        )
    print(f"[3/3] selection/fill alpha usages: {len(alpha_hits)}")

    # ── Report ──────────────────────────────────────────────────────────────
    if warnings:
        unique_files = sorted({w.split(":", 1)[0] for w in warnings})
        print(
            "\nWARN  alpha utilities that generate no CSS outside the WP-G0 write "
            f"domain (in-flight WPs, {len(warnings)} occurrences in "
            f"{len(unique_files)} file(s)):"
        )
        for warning in warnings:
            print(f"  warn  {warning}")
        print(
            "      These belong to other write domains. Replace them with the "
            "pre-blended\n      bg-selection-tint / even:bg-fill-zebra tokens "
            "(or add a tinted token) before\n      the G7 ui_gate run; use "
            "--strict to make them fatal."
        )

    if violations:
        print(f"\nFAIL  {len(violations)} violation(s):", file=sys.stderr)
        for violation in violations:
            print(f"  fail  {violation}", file=sys.stderr)
        return 1

    print(
        "\nOK    WP-G0 token/utility gate passed"
        f" (scope={args.scope}{', strict' if args.strict else ''})."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
