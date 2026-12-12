#!/usr/bin/env bash
# FSEC 128S1P battery pack — staged gate runner (L0/L1/L2 checks).
#
# Usage:
#   tools/fsec_gate.sh            # audit only (fast)
#   tools/fsec_gate.sh --full     # audit + fmt + clippy + workspace tests
#   tools/fsec_gate.sh --build    # rebuild the export first, then audit
#
# Exit code: 0 only when every executed gate passes.
set -uo pipefail
cd "$(dirname "$0")/.."

PY="C:/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe"
[ -x "$PY" ] || PY="$(command -v python)"
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export OCCT_ROOT="${OCCT_ROOT:-G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD}"
export RUST_TEST_THREADS=1
unset CARGO_TARGET_DIR

FAIL=0
line() { printf '%s\n' "------------------------------------------------------------"; }

if [ "${1:-}" = "--build" ] || [ "${2:-}" = "--build" ]; then
  line; echo "[L1] rebuild export"; line
  cargo run -j 2 -p aether-app -- --build-fsec-battery 2>&1 | tail -4 || FAIL=1
fi

line; echo "[L0] spec audit --strict (P0 must be 0)"; line
"$PY" .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py \
  --export-dir exports/fsec_battery \
  --contract docs/spec_contract.json --strict > /tmp/fsec_audit.txt 2>&1
AUDIT_RC=$?
awk -F']' '/^\[/{gsub(/^\[/,"",$1);print $1}' /tmp/fsec_audit.txt | sort | uniq -c | sort -rn
echo "audit exit = $AUDIT_RC (expect 0)"
[ "$AUDIT_RC" -eq 0 ] || FAIL=1

if [ "${1:-}" = "--full" ] || [ "${2:-}" = "--full" ]; then
  line; echo "[L1] cargo fmt --check"; line
  cargo fmt --all -- --check >/dev/null 2>&1 && echo "fmt: CLEAN" || { echo "fmt: DIRTY"; FAIL=1; }

  line; echo "[L1] cargo clippy -D warnings"; line
  cargo clippy -j 2 --workspace --all-targets -- -D warnings > /tmp/fsec_clippy.txt 2>&1 \
    && echo "clippy: CLEAN" || { echo "clippy: FAILED (see /tmp/fsec_clippy.txt)"; tail -15 /tmp/fsec_clippy.txt; FAIL=1; }

  line; echo "[L1] cargo test --workspace"; line
  cargo test -j 2 --workspace > /tmp/fsec_test.txt 2>&1
  TEST_RC=$?
  grep -E "^test result" /tmp/fsec_test.txt | awk '{p+=$4; f+=$6} END {printf "tests: %d passed, %d failed\n", p, f}'
  grep -E "FAILED|panicked at" /tmp/fsec_test.txt | head -10
  [ "$TEST_RC" -eq 0 ] && echo "cargo test: PASS" || { echo "cargo test: FAIL (rc=$TEST_RC)"; FAIL=1; }

  # Test-count台账 + AUTO blocks: the numbers in docs must come from *this* run, not from the last
  # wave. `update_test_counts.py` writes the single source, `gen.py` re-renders the AUTO blocks and
  # `check.py` verifies them; a stale ledger is how 819 stayed in the docs while 926 tests ran.
  line; echo "[L1] test-count ledger + docs_gate"; line
  if [ "$TEST_RC" -eq 0 ]; then
    COUNT=$(grep -E "^test result" /tmp/fsec_test.txt | awk '{p+=$4} END {print p}')
    "$PY" tools/docs_gate/update_test_counts.py --default "$COUNT" \
      --source "tools/fsec_gate.sh --full @ $(git rev-parse --short HEAD) ($(date +%Y-%m-%d))" || FAIL=1
    "$PY" tools/docs_gate/gen.py > /dev/null 2>&1 || { echo "docs_gate gen: FAILED"; FAIL=1; }
    "$PY" tools/docs_gate/check.py > /tmp/fsec_docs_gate.txt 2>&1 || { echo "docs_gate check: FAILED"; tail -5 /tmp/fsec_docs_gate.txt; FAIL=1; }
    tail -1 /tmp/fsec_docs_gate.txt 2>/dev/null || true
  else
    echo "docs_gate: skipped (tests did not pass)"
  fi
fi

line
if [ "$FAIL" -eq 0 ]; then echo "RESULT: ALL EXECUTED GATES PASS"; else echo "RESULT: FAILED"; fi
line
exit "$FAIL"
