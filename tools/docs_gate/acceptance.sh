#!/usr/bin/env bash
# WP-S13 acceptance evidence: docs_consistency_gate self-check + negative controls.
#   bash tools/docs_gate/acceptance.sh > docs/evidence/waves/WP-S13/docs_gate_acceptance.log 2>&1
# then normalise the log to LF (Windows Python text mode emits CRLF).
#
# Expected results: gen=0, check=0, json=0, mutation check=1, restore check=0,
# CRLF check=0, selftest=0. Any other code makes the script exit nonzero.
set -u
cd "$(dirname "$0")/../.."
OUT=docs/evidence/waves/WP-S13
mkdir -p "$OUT"
export PYTHONIOENCODING=utf-8

EXPECTED_FAIL=0

echo "########## 0) 环境 ##########"
python -c "import sys; print('python', sys.version.split()[0])"
git rev-parse --short HEAD
echo

echo "########## 1) 生成数字块（从单一数据源 test_counts.json + v1/v2 Gate-S JSON） ##########"
python tools/docs_gate/gen.py; GEN=$?
echo "gen exit=$GEN"
echo

echo "########## 2) 门禁自检（期望 PASS, exit 0） ##########"
python tools/docs_gate/check.py; CHK=$?
echo "check exit=$CHK"
echo

echo "########## 3) JSON 事实快照（证据 sha256 / 渲染值 / 检查明细） ##########"
python tools/docs_gate/check.py --json "$OUT/docs_gate_facts.json" > /dev/null; JSON=$?
echo "json exit=$JSON"
python - "$OUT/docs_gate_facts.json" <<'PY'
import json
import sys
d = json.load(open(sys.argv[1], encoding='utf-8'))
print('ok =', d['ok'], '| sources =', len(d['sources']), '| checks =', len(d['checks']))
for s in d['sources']:
    print('  %-52s sha256=%s  %d B' % (s['path'], s['sha256'], s['bytes']))
PY
echo

echo "########## 4) 负向对照 A：改坏 AUTO 块内一个数字 → 必须 FAIL ##########"
python - <<'PY'
p = 'docs/CAPABILITY_SCOPE.md'
s = open(p, encoding='utf-8', newline='').read()
assert '默认构建 **262**' in s, 'mutation anchor not found'
open(p, 'w', encoding='utf-8', newline='').write(
    s.replace('默认构建 **262**', '默认构建 **263**', 1))
PY
echo "已把 docs/CAPABILITY_SCOPE.md 的 test-counts 块 262 -> 263"
grep -n "263" docs/CAPABILITY_SCOPE.md | head -2
python tools/docs_gate/check.py; MUT=$?
echo "check exit=$MUT  （期望 1 = FAIL）"
[ "$MUT" -eq 1 ] || EXPECTED_FAIL=1
echo

echo "########## 5) 恢复：gen.py 从实测重写 → 再次 PASS ##########"
python tools/docs_gate/gen.py; GEN2=$?
echo "gen exit=$GEN2"
python tools/docs_gate/check.py; CHK2=$?
echo "check exit=$CHK2  （期望 0 = PASS）"
echo

echo "########## 6) CRLF 工作树（fresh checkout 的字节）：check.py 仍须 PASS ##########"
python - <<'PY'
for p in ('README.md', 'docs/CAPABILITY_SCOPE.md'):
    raw = open(p, 'rb').read()
    open(p, 'wb').write(raw.replace(b'\r\n', b'\n').replace(b'\n', b'\r\n'))
    n_crlf = raw.replace(b'\r\n', b'\n').count(b'\n')
    print(f'{p}: 已转换为 CRLF（{n_crlf} 行）')
PY
python tools/docs_gate/check.py; CRLF=$?
echo "check exit=$CRLF  （期望 0 = PASS，CRLF 归一化生效）"
python tools/docs_gate/gen.py > /dev/null; GEN3=$?
echo "gen exit=$GEN3  （期望 0，且不再报无变化失败）"
echo "（gen.py 保留文件自身行尾，因此 CRLF 仍为 CRLF；check.py 归一化后仍 PASS）"
python - <<'PY'
for p in ('README.md', 'docs/CAPABILITY_SCOPE.md'):
    raw = open(p, 'rb').read()
    open(p, 'wb').write(raw.replace(b'\r\n', b'\n'))
print('已把两份文档恢复为 LF（仓库 .gitattributes 也强制 eol=lf）')
PY
python tools/docs_gate/check.py > /dev/null; CHK3=$?
echo "restored-LF check exit=$CHK3  （期望 0）"
echo

echo "########## 7) 负向对照 B（可复跑）：selftest 的 11 项对照 ##########"
python tools/docs_gate/selftest.py; SELF=$?
echo "selftest exit=$SELF"
echo

echo "########## 8) 结果汇总 ##########"
echo "gen=$GEN check=$CHK json=$JSON mutation=$MUT(期望1) restore=$CHK2 crlf=$CRLF selftest=$SELF restored_lf=$CHK3"
if [ "$GEN" -eq 0 ] && [ "$CHK" -eq 0 ] && [ "$JSON" -eq 0 ] && [ "$MUT" -eq 1 ] \
   && [ "$GEN2" -eq 0 ] && [ "$CHK2" -eq 0 ] && [ "$CRLF" -eq 0 ] && [ "$GEN3" -eq 0 ] \
   && [ "$SELF" -eq 0 ] && [ "$CHK3" -eq 0 ] && [ "$EXPECTED_FAIL" -eq 0 ]; then
  echo "ACCEPTANCE: PASS"
  exit 0
fi
echo "ACCEPTANCE: FAIL（见上方各步 exit）"
exit 1
