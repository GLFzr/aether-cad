#!/usr/bin/env python
"""WP-K5 `baseline_changes_ledger_complete` — standalone audit for the Lead gate.

The default feature switch (`crates/aether-app` default = ["occt"], register M18) changes the
default workspace suite. This script cross-checks three files before a merge:

  docs/evidence/waves/WP-K5/baseline_manifest.json       (the declared changed-suite audit)
  docs/evidence/waves/WP-K5/raw/*_test_names_default.txt (pre/post suite name lists)
  docs/evidence/baseline_changes/ledger.jsonl            (the single legal rebaseline outlet)

and fails (exit 1) when:

  * a pre-change default test name disappeared without a declared change **and** a WP-K5 ledger
    row naming it;
  * a changed test declared in the manifest has no WP-K5 ledger row naming it;
  * one of the frozen 241 pre-WP test names is gone from the default suite and the ledger;
  * a post-change addition is not accounted for as an addition in the manifest (a rename must not
    masquerade as an addition);
  * the declared counts disagree with the name lists;
  * a WP-K5 ledger row is missing a required field, or its `why`/`evidence` is empty.

Usage (from the repository root, the same way the Lead runs the gates):

    python docs/evidence/waves/WP-K5/verify_baseline_ledger.py

Exit code 0 = PASS, 1 = FAIL (every failing check is printed).
"""
import json
import sys
from pathlib import Path

REQUIRED_LEDGER_FIELDS = [
    "wp",
    "date",
    "file",
    "key",
    "old",
    "new",
    "why",
    "proven_red_commit",
    "evidence",
]


def read_names(path):
    return {line.strip() for line in Path(path).read_text(encoding="utf-8").splitlines() if line.strip()}


def read_jsonl(path):
    rows = []
    for number, line in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), start=1):
        line = line.strip()
        if not line:
            continue
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError as error:
            raise SystemExit(f"FAIL: {path}:{number}: malformed JSONL ({error})")
    return rows


def main() -> int:
    root = Path(__file__).resolve().parents[4]
    manifest = json.loads((root / "docs/evidence/waves/WP-K5/baseline_manifest.json").read_text(encoding="utf-8"))
    pre = read_names(root / "docs/evidence/waves/WP-K5/raw/pre_change_test_names_default.txt")
    post = read_names(root / "docs/evidence/waves/WP-K5/raw/post_change_test_names_default.txt")
    frozen = read_names(root / "docs/evidence/waves/W0/test_names_default.txt")
    ledger = read_jsonl(root / "docs/evidence/baseline_changes/ledger.jsonl")

    failures = []
    wp_k5_rows = [row for row in ledger if row.get("wp") == "WP-K5"]
    if not wp_k5_rows:
        failures.append("no WP-K5 ledger row exists (the default-feature switch itself must be recorded)")

    for index, row in enumerate(wp_k5_rows):
        for field in REQUIRED_LEDGER_FIELDS:
            if field not in row:
                failures.append(f"WP-K5 ledger row #{index} is missing field `{field}`")
        if not str(row.get("why", "")).strip():
            failures.append(f"WP-K5 ledger row #{index} has an empty `why`")
        if not str(row.get("evidence", "")).strip():
            failures.append(f"WP-K5 ledger row #{index} has an empty `evidence`")

    def mentions_test(test):
        return any(test in str(row.get("key", "")) for row in wp_k5_rows)

    changed = manifest.get("changed_tests", [])
    declared_changed = {entry.get("test") for entry in changed}

    disappeared = sorted(pre - post)
    for test in disappeared:
        if test not in declared_changed:
            failures.append(f"disappeared test `{test}` is not declared in the manifest")
        elif not mentions_test(test):
            failures.append(f"disappeared test `{test}` has no WP-K5 ledger row naming it")

    for name in sorted(frozen):
        if name not in post and not mentions_test(name):
            failures.append(f"frozen pre-WP test name `{name}` is missing from the default suite and the ledger")

    for entry in changed:
        name = entry.get("test", "")
        if not name:
            failures.append(f"changed_tests entry without a test name: {entry}")
            continue
        if not mentions_test(name):
            failures.append(f"changed test `{name}` has no WP-K5 ledger row naming it")
        file = entry.get("file", "")
        if file and not (root / file).exists():
            failures.append(f"changed test `{name}` names a missing file: {file}")
        if not str(entry.get("why", "")).strip():
            failures.append(f"changed test `{name}` has an empty `why`")

    accounted = set()
    for collection in (
        "new_tests_this_wp",
        "occt_gated_tests_now_in_the_default_suite",
        "restored_gated_tests",
        # additions from other work packages merged into this branch after the pre-change baseline
        "additions_from_other_merged_wps",
    ):
        accounted.update(manifest.get(collection, []))
    for name in sorted(post - pre):
        if name not in accounted and not mentions_test(name):
            failures.append(
                f"new default-suite test `{name}` is not accounted for as an addition in the manifest"
            )

    for name in manifest.get("removed_tests", []):
        if not mentions_test(name):
            failures.append(f"manifest removed_tests names `{name}` but no WP-K5 ledger row does")

    counts = manifest.get("counts", {})
    expected_counts = {
        "pre_default": len(pre),
        "post_default": len(post),
        "disappeared": len(disappeared),
        "changed_tests": len(changed),
    }
    for key, expected in expected_counts.items():
        if counts.get(key) != expected:
            failures.append(f"manifest counts.{key} = {counts.get(key)!r}, expected {expected}")

    if failures:
        print(f"FAIL: baseline_changes_ledger_complete ({len(failures)} problem(s))")
        for problem in failures:
            print(f"  - {problem}")
        return 1

    print(
        "PASS: baseline_changes_ledger_complete "
        f"(pre={len(pre)} post={len(post)} disappeared={len(disappeared)} "
        f"changed={len(changed)} wp_k5_ledger_rows={len(wp_k5_rows)})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
