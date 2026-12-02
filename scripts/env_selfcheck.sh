#!/usr/bin/env bash
# AETHER-CAD environment self-check (T0.2).
#
# Verifies every toolchain the Phase 9-14 plan depends on, and prints one
# PASS/FAIL/SKIP line per check plus a final summary. Exit code is 0 only when
# no check FAILed (SKIPs are reported but never fail the run).
#
# Usage:
#   scripts/env_selfcheck.sh                # everything except the slow suite
#   scripts/env_selfcheck.sh --with-tests   # also run cargo test --workspace
#   scripts/env_selfcheck.sh --no-catia     # skip the CATIA COM probe
#   scripts/env_selfcheck.sh --with-tests --evidence docs/evidence/T0.2.log
#
# Environment overrides (all optional):
#   CARGO_BIN_DIR   directory holding cargo.exe   (default: ~/.cargo/bin)
#   NODE            path to node.exe
#   PNPM            path to pnpm.cjs
#   PYTHON          python for scripts/ unit tests (any 3.9+ works)
#   CATIA_PYTHON    python that has win32com + CATIA COM access
set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT" || exit 1

WITH_TESTS=0
WITH_CATIA=1
EVIDENCE=""

while [ $# -gt 0 ]; do
  case "$1" in
    --with-tests) WITH_TESTS=1 ;;
    --no-catia) WITH_CATIA=0 ;;
    --evidence) shift; EVIDENCE="${1:-}" ;;
    -h|--help)
      sed -n '2,22p' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

if [ -n "$EVIDENCE" ]; then
  mkdir -p "$(dirname "$EVIDENCE")"
  exec > >(tee "$EVIDENCE") 2>&1
fi

CARGO_BIN_DIR="${CARGO_BIN_DIR:-$HOME/.cargo/bin}"
export PATH="$CARGO_BIN_DIR:$PATH"

NODE="${NODE:-$HOME/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin/node.exe}"
PNPM="${PNPM:-$HOME/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.cjs}"
PYTHON="${PYTHON:-$HOME/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/python.exe}"
CATIA_PYTHON="${CATIA_PYTHON:-/g/tools/catia-v5-mcp-server/.venv/Scripts/python.exe}"

PASS=0
FAIL=0
SKIP=0
FAILED_CHECKS=()

report() { # status name detail
  case "$1" in
    PASS) PASS=$((PASS + 1)) ;;
    FAIL) FAIL=$((FAIL + 1)); FAILED_CHECKS+=("$2") ;;
    SKIP) SKIP=$((SKIP + 1)) ;;
  esac
  printf '%-4s  %-34s %s\n' "$1" "$2" "$3"
}

section() { printf '\n== %s ==\n' "$1"; }

section "rust toolchain"
if command -v cargo >/dev/null 2>&1; then
  CARGO_V="$(cargo --version 2>&1)"
  RUSTC_V="$(rustc --version 2>&1)"
  report PASS "cargo" "$CARGO_V"
  case "$CARGO_V" in
    *1.99.*) report PASS "cargo version pin" "matches rust-toolchain.toml (1.99.0)" ;;
    *) report FAIL "cargo version pin" "rust-toolchain.toml wants 1.99.0, got: $CARGO_V" ;;
  esac
  report PASS "rustc" "$RUSTC_V"
else
  report FAIL "cargo" "not on PATH (set CARGO_BIN_DIR or export PATH=\"\$HOME/.cargo/bin:\$PATH\")"
fi

section "git baseline"
if git rev-parse --git-dir >/dev/null 2>&1; then
  HEAD_LINE="$(git log --oneline -1 2>/dev/null)"
  report PASS "git head" "$HEAD_LINE"
  DIRTY="$(git status --porcelain=v1 2>/dev/null | wc -l | tr -d ' ')"
  if [ "$DIRTY" = "0" ]; then
    report PASS "work tree" "clean"
  else
    report FAIL "work tree" "$DIRTY uncommitted path(s) — commit or stash before a task branch"
  fi
else
  report FAIL "git" "not a git repository"
fi

section "rust static checks"
if command -v cargo >/dev/null 2>&1; then
  if cargo fmt --all -- --check >/tmp/aether_fmt_check.log 2>&1; then
    report PASS "cargo fmt" "clean"
  else
    report FAIL "cargo fmt" "differs (see /tmp/aether_fmt_check.log)"
  fi
  if cargo clippy --workspace --all-targets -- -D warnings >/tmp/aether_clippy.log 2>&1; then
    report PASS "cargo clippy" "clean (-D warnings)"
  else
    report FAIL "cargo clippy" "warnings/errors (see /tmp/aether_clippy.log)"
  fi
else
  report SKIP "cargo fmt" "cargo unavailable"
  report SKIP "cargo clippy" "cargo unavailable"
fi

section "rust tests"
if [ "$WITH_TESTS" = "1" ] && command -v cargo >/dev/null 2>&1; then
  TEST_LOG="$(mktemp)"
  if cargo test --workspace --no-fail-fast >"$TEST_LOG" 2>&1; then
    TOTAL_PASSED="$(grep -E '^test result:' "$TEST_LOG" | awk '{p+=$4} END {print p+0}')"
    TOTAL_FAILED="$(grep -E '^test result:' "$TEST_LOG" | awk '{f+=$6} END {print f+0}')"
    report PASS "cargo test --workspace" "$TOTAL_PASSED passed / $TOTAL_FAILED failed"
  else
    report FAIL "cargo test --workspace" "see $TEST_LOG"
  fi
else
  report SKIP "cargo test --workspace" "pass --with-tests to run (~4-5 min)"
fi

section "frontend"
if [ -x "$NODE" ] && [ -f "$PNPM" ]; then
  NODE_BIN_DIR="$(dirname "$NODE")"
  if PATH="$NODE_BIN_DIR:$PATH" "$NODE" "$PNPM" --dir "$REPO_ROOT/apps/workbench-ui" test >/tmp/aether_fe_test.log 2>&1; then
    FE_COUNT="$(grep -oE 'Tests +[0-9]+ passed' /tmp/aether_fe_test.log | grep -oE '[0-9]+' | head -1)"
    report PASS "vitest" "${FE_COUNT:-?} passed"
  else
    report FAIL "vitest" "see /tmp/aether_fe_test.log"
  fi
  if PATH="$NODE_BIN_DIR:$PATH" "$NODE" "$PNPM" --dir "$REPO_ROOT/apps/workbench-ui" typecheck >/tmp/aether_fe_tsc.log 2>&1; then
    report PASS "tsc --noEmit" "clean"
  else
    report FAIL "tsc --noEmit" "see /tmp/aether_fe_tsc.log"
  fi
else
  report SKIP "vitest" "node/pnpm not found (set NODE and PNPM)"
  report SKIP "tsc --noEmit" "node/pnpm not found"
fi

section "python scripts"
if [ -x "$PYTHON" ]; then
  if "$PYTHON" -m py_compile "$REPO_ROOT"/scripts/*.py >/dev/null 2>&1; then
    report PASS "py_compile scripts/*.py" "$(ls "$REPO_ROOT"/scripts/*.py 2>/dev/null | wc -l | tr -d ' ') files"
  else
    report FAIL "py_compile scripts/*.py" "syntax error"
  fi
  if PY_OUT="$("$PYTHON" -m unittest discover -s "$REPO_ROOT/scripts/tests" 2>&1)"; then
    RAN="$(printf '%s' "$PY_OUT" | grep -oE 'Ran [0-9]+ test' | grep -oE '[0-9]+')"
    report PASS "scripts unit tests" "${RAN:-?} passed"
  else
    report FAIL "scripts unit tests" "see output above"
  fi
else
  report SKIP "python scripts" "no python at \$PYTHON"
fi

section "CATIA V5 (Phase 10 prerequisite)"
if [ "$WITH_CATIA" = "0" ]; then
  report SKIP "CATIA COM probe" "--no-catia"
elif [ ! -x "$CATIA_PYTHON" ]; then
  report SKIP "CATIA COM probe" "CATIA python not found at $CATIA_PYTHON"
else
  PROBE_OUT="$("$CATIA_PYTHON" - <<'PY' 2>&1
import win32com.client
app = win32com.client.Dispatch("CATIA.Application")
print("VERSION=%s" % app.SystemService.Name)
print("DOCS=%d" % app.Documents.Count)
PY
)"
  if printf '%s' "$PROBE_OUT" | grep -q "VERSION="; then
    report PASS "CATIA COM probe" "$(printf '%s' "$PROBE_OUT" | tr '\n' ' ')"
  else
    report FAIL "CATIA COM probe" "$(printf '%s' "$PROBE_OUT" | tail -1)"
  fi
  RUNNING="$(powershell.exe -NoProfile -Command '(Get-Process CNEXT -ErrorAction SilentlyContinue | Measure-Object).Count' 2>/dev/null | tr -d '\r\n ')"
  case "$RUNNING" in
    ''|*[!0-9]*) report SKIP "CATIA process" "could not query CNEXT via powershell" ;;
    0) report SKIP "CATIA process" "no CNEXT.exe running (Dispatch will launch one)" ;;
    *) report PASS "CATIA process" "$RUNNING CNEXT.exe process(es) — never call Quit() on them" ;;
  esac
fi

section "summary"
printf 'PASS=%d  FAIL=%d  SKIP=%d\n' "$PASS" "$FAIL" "$SKIP"
if [ "$FAIL" -gt 0 ]; then
  printf 'failed checks:\n'
  for name in "${FAILED_CHECKS[@]}"; do printf '  - %s\n' "$name"; done
  exit 1
fi
exit 0
