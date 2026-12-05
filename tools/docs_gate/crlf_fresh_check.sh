#!/usr/bin/env bash
# WP-S13 rev-2 review B1 evidence:
#   1. materialise the committed tree in a *fresh* worktree (what merge/checkout
#      produces) and run the docs gate;
#   2. convert the two gated documents to CRLF bytes and run the gate again
#      (a CRLF worktree must still PASS);
#   3. re-materialise the documents in the current worktree with
#      `git checkout --` and run the gate a third time.
#
# Usage: bash tools/docs_gate/crlf_fresh_check.sh
# Expected: FRESH=PASS, CRLF=PASS, CHECKOUT=PASS, overall exit 0.
set -u
cd "$(dirname "$0")/../.."
REPO="$(pwd)"
FRESH="${REPO}/.worktrees/WP-S13-crlfcheck"
FAILED=0

cleanup() {
  if [ -d "$FRESH" ]; then
    git worktree remove --force "$FRESH" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

echo "########## 0) 环境 ##########"
git log --oneline -1
git check-attr text eol -- README.md docs/CAPABILITY_SCOPE.md | head -4
echo

echo "########## 1) fresh worktree（merge/checkout 实际写出的字节） ##########"
git worktree remove --force "$FRESH" >/dev/null 2>&1 || true
git worktree add --detach "$FRESH" HEAD >/dev/null 2>&1; ADD=$?
echo "worktree add exit=$ADD"
cd "$FRESH" || exit 9
python - <<'PY'
for p in ('README.md', 'docs/CAPABILITY_SCOPE.md'):
    b = open(p, 'rb').read()
    print(f"{p}: crlf={b.count(b'\r\n')} lone_lf={b.count(b'\n') - b.count(b'\r\n')}")
PY
python tools/docs_gate/check.py >/dev/null 2>&1; FRESH_CHK=$?
python tools/docs_gate/check.py | tail -2
echo "fresh check exit=$FRESH_CHK  （期望 0 = PASS）"
echo

echo "########## 2) fresh worktree 里强制 CRLF 字节 → 仍须 PASS ##########"
python - <<'PY'
for p in ('README.md', 'docs/CAPABILITY_SCOPE.md'):
    b = open(p, 'rb').read().replace(b'\r\n', b'\n').replace(b'\n', b'\r\n')
    open(p, 'wb').write(b)
for p in ('README.md', 'docs/CAPABILITY_SCOPE.md'):
    b = open(p, 'rb').read()
    print(f"{p}: crlf={b.count(b'\r\n')} lone_lf={b.count(b'\n') - b.count(b'\r\n')}")
PY
python tools/docs_gate/check.py >/dev/null 2>&1; CRLF_CHK=$?
python tools/docs_gate/check.py | tail -2
echo "CRLF check exit=$CRLF_CHK  （期望 0 = PASS）"
echo

echo "########## 3) 当前 worktree：git checkout -- 重物化后 → 仍须 PASS ##########"
cd "$REPO" || exit 9
rm -f README.md docs/CAPABILITY_SCOPE.md
git checkout -- README.md docs/CAPABILITY_SCOPE.md; CO=$?
echo "git checkout exit=$CO"
python - <<'PY'
for p in ('README.md', 'docs/CAPABILITY_SCOPE.md'):
    b = open(p, 'rb').read()
    print(f"{p}: crlf={b.count(b'\r\n')} lone_lf={b.count(b'\n') - b.count(b'\r\n')}")
PY
python tools/docs_gate/check.py >/dev/null 2>&1; CHECKOUT_CHK=$?
python tools/docs_gate/check.py | tail -2
echo "checkout check exit=$CHECKOUT_CHK  （期望 0 = PASS）"
echo

echo "########## 4) 汇总 ##########"
echo "FRESH=$FRESH_CHK CRLF=$CRLF_CHK CHECKOUT=$CHECKOUT_CHK"
[ "$ADD" -eq 0 ] && [ "$FRESH_CHK" -eq 0 ] && [ "$CRLF_CHK" -eq 0 ] && [ "$CO" -eq 0 ] && [ "$CHECKOUT_CHK" -eq 0 ] || FAILED=1
if [ "$FAILED" -eq 0 ]; then
  echo "RESULT: PASS — fresh checkout / CRLF / git checkout 三种字节状态均 PASS"
  exit 0
fi
echo "RESULT: FAIL"
exit 1
