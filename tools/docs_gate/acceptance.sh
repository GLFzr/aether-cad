#!/usr/bin/env bash
# WP-S13 acceptance evidence: docs_consistency_gate self-check + negative control.
#   bash tools/docs_gate/acceptance.sh > docs/evidence/waves/WP-S13/docs_gate_acceptance.log 2>&1
# then normalise the log to LF (the Windows console/Python text mode emits CRLF).
set -u
cd "$(dirname "$0")/../.."
OUT=docs/evidence/waves/WP-S13
mkdir -p "$OUT"
export PYTHONIOENCODING=utf-8

echo "########## 0) 环境 ##########"
python -c "import sys; print('python', sys.version.split()[0])"
git rev-parse --short HEAD
echo

echo "########## 1) 生成数字块（从实测 JSON/台账） ##########"
python tools/docs_gate/gen.py
echo "gen exit=$?"
echo

echo "########## 2) 门禁自检（期望 PASS, exit 0） ##########"
python tools/docs_gate/check.py
echo "check exit=$?"
echo

echo "########## 3) JSON 事实快照（证据 sha256 / 渲染值 / 检查明细） ##########"
python tools/docs_gate/check.py --json "$OUT/docs_gate_facts.json" > /dev/null
echo "json exit=$?"
python - "$OUT/docs_gate_facts.json" <<'PY'
import json
import sys
d = json.load(open(sys.argv[1], encoding='utf-8'))
print('ok =', d['ok'], '| sources =', len(d['sources']), '| checks =', len(d['checks']))
for s in d['sources']:
    print('  %-52s sha256=%s  %d B' % (s['path'], s['sha256'], s['bytes']))
PY
echo

echo "########## 4) 负向对照 A：故意改坏数字 → 必须 FAIL ##########"
python - <<'PY'
p = 'docs/CAPABILITY_SCOPE.md'
s = open(p, encoding='utf-8', newline='').read()
assert '默认构建 **260**' in s, 'mutation anchor not found'
open(p, 'w', encoding='utf-8', newline='').write(
    s.replace('默认构建 **260**', '默认构建 **261**', 1))
PY
echo "已把 docs/CAPABILITY_SCOPE.md 的 test-counts 块 260 -> 261"
grep -n "261" docs/CAPABILITY_SCOPE.md | head -2
python tools/docs_gate/check.py
echo "check exit=$?  （期望 1 = FAIL）"
echo

echo "########## 5) 恢复：gen.py 从实测重写 → 再次 PASS ##########"
python tools/docs_gate/gen.py
echo "gen exit=$?"
python tools/docs_gate/check.py
echo "check exit=$?  （期望 0 = PASS）"
echo

echo "########## 6) 负向对照 B（可复跑）：selftest 的 6 项故意破坏 ##########"
python tools/docs_gate/selftest.py
echo "selftest exit=$?"
