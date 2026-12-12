#!/usr/bin/env python
"""Keep `docs/evidence/docs_gate/test_counts.json` in step with reality.

Why this exists
---------------
`tools/docs_gate/check.py` only guarantees that the numbers *inside the AUTO blocks* match
`test_counts.json`. Before this script, nothing updated the JSON itself, so the documented counts
silently aged (the 2026-12-12 status review found `819/471/644` in the docs while the workspace
actually ran 926 tests). The gate stayed green because it was checking the wrong invariant.

Usage
-----
    # after a gate run: write the measured counts (a missing --occt/--analytic keeps the old value)
    python tools/docs_gate/update_test_counts.py --default 926 --source "tools/fsec_gate.sh --full @ <sha>"

    # in CI: fail when the checked-in台账 disagrees with the run that just happened
    python tools/docs_gate/update_test_counts.py --default 926 --check

    # then refresh the AUTO blocks and verify them
    python tools/docs_gate/gen.py && python tools/docs_gate/check.py

Exit codes: 0 = written/consistent, 1 = stale under --check, 2 = bad arguments.
"""

from __future__ import annotations

import argparse
import datetime
import io
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
LEDGER = os.path.join(REPO, "docs", "evidence", "docs_gate", "test_counts.json")

#: Fields that carry a measured test count. `default` is mandatory, the other two are optional so a
#: Windows-only run does not have to pretend it measured the OCCT/analytic builds.
COUNT_FIELDS = ("default", "occt", "analytic")


def load() -> dict:
    with io.open(LEDGER, encoding="utf-8") as handle:
        return json.load(handle)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description="update/verify the single source of test counts")
    parser.add_argument("--default", type=int, help="tests measured on the default (workspace) build")
    parser.add_argument("--occt", type=int, help="tests measured with --features occt (optional)")
    parser.add_argument("--analytic", type=int, help="tests measured with --no-default-features (optional)")
    parser.add_argument("--platform", choices=("windows", "linux", "macos"),
                        help="platform the numbers were measured on (stored with them)")
    parser.add_argument("--source", help="one line saying how the numbers were measured")
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    args = parser.parse_args(argv)

    if args.default is None:
        parser.print_usage(sys.stderr)
        print("update_test_counts.py: --default is required (it is the count every gate run measures)", file=sys.stderr)
        return 2

    ledger = load()
    measured = {field: args.default if field == "default" else getattr(args, field) for field in COUNT_FIELDS}

    if args.check:
        # A cross-platform repository legitimately runs a slightly different test count per OS
        # (platform-gated tests), so the ledger records the platform it was measured on and a
        # different-platform job reports a notice instead of failing on a number it cannot reproduce.
        recorded_platform = ledger.get("platform")
        if args.platform and recorded_platform and args.platform != recorded_platform:
            print(
                f"update_test_counts.py: ledger was measured on {recorded_platform}, this run is "
                f"{args.platform}; skipping the exact-count check (measured {args.default}).",
            )
            return 0
        stale = [f"{field}: ledger {ledger.get(field)} != measured {value}" for field, value in measured.items() if value is not None and ledger.get(field) != value]
        if stale:
            print("update_test_counts.py: the checked-in test counts are stale:", file=sys.stderr)
            for row in stale:
                print("  " + row, file=sys.stderr)
            print(
                "  fix: run `python tools/docs_gate/update_test_counts.py "
                f"--default {args.default}` (add --occt/--analytic when you measured them), then "
                "`python tools/docs_gate/gen.py` and commit the regenerated docs.",
                file=sys.stderr,
            )
            return 1
        print("update_test_counts.py: counts match the measured run (" + ", ".join(f"{k}={v}" for k, v in ledger.items() if k in COUNT_FIELDS) + ")")
        return 0

    for field, value in measured.items():
        if value is not None:
            ledger[field] = value
    now = datetime.datetime.now().astimezone().replace(microsecond=0).isoformat()
    ledger["updated_at"] = now
    if args.platform:
        ledger["platform"] = args.platform
    if args.source:
        ledger["source"] = args.source
    ledger["note"] = (
        "单一数据源：由 tools/docs_gate/update_test_counts.py 在门禁/CI 里按实测计数覆盖；"
        "docs_gate 只读本文件，不自带任何测试数。"
    )

    with io.open(LEDGER, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(ledger, handle, ensure_ascii=False, indent=2, sort_keys=True)
        handle.write("\n")
    print("update_test_counts.py: wrote " + os.path.relpath(LEDGER, REPO) + " (" + ", ".join(f"{k}={ledger[k]}" for k in COUNT_FIELDS) + ")")
    return 0


if __name__ == "__main__":
    sys.exit(main())
