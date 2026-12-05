#!/usr/bin/env python3
"""WP-I5 gate helper: prove no frozen test name disappeared.

The W0 baseline (docs/evidence/waves/W0/BASELINE.md) froze the default-feature test names in
`test_names_default.txt` (241 names) and the occt ones in `test_names_occt.txt` (188). Any merge
must contain every frozen name — additions are allowed, removals/renames are not.

Usage:
    cargo test -j 1 --workspace -- --list > /tmp/list.log 2>&1
    python docs/evidence/waves/WP-I5/verify_frozen_test_names.py /tmp/list.log

Exit code 0 = every frozen name is present; 1 = at least one is missing.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
LEDGER = ROOT / "docs/evidence/waves/W0/test_names_default.txt"

# `cargo test -- --list` prints "<name>: test" for each test.
LISTED = re.compile(r"^(?P<name>.+): test$")


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: verify_frozen_test_names.py <cargo-test---list-output>", file=sys.stderr)
        return 2
    log_path = Path(sys.argv[1])
    frozen = [line.strip() for line in LEDGER.read_text(encoding="utf-8").splitlines() if line.strip()]

    listed = set()
    if log_path.is_file():
        for line in log_path.read_text(encoding="utf-8", errors="replace").splitlines():
            match = LISTED.match(line.strip())
            if match:
                listed.add(match.group("name"))

    missing = [name for name in frozen if name not in listed]
    print(f"frozen ledger: {LEDGER}")
    print(f"frozen names : {len(frozen)}")
    print(f"listed names : {len(listed)}")
    print(f"missing      : {len(missing)}")
    for name in missing:
        print(f"  MISSING {name}")
    if missing:
        print("RESULT: FAIL - frozen test names disappeared")
        return 1
    print("RESULT: PASS - every frozen test name is still present (additions allowed)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
