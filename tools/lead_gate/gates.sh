#!/usr/bin/env bash
# Lead 门禁：合并前/后必跑。用法: bash tools/lead_gate/gates.sh <wave-name> [--with-gate-s]
# 产物: docs/evidence/waves/<wave-name>/gates.log + gates.json
set -u
cd /g/newcad || exit 9
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
WAVE="${1:-adhoc}"
WITH_GATE_S="${2:-}"
OUT="docs/evidence/waves/$WAVE"
mkdir -p "$OUT"
LOG="$OUT/gates.log"
: > "$LOG"

hdr() { echo "== $* ==" >> "$LOG"; }
res() { echo "$1=$2" | tee -a "$OUT/gates.summary"; echo "$1=$2"; }

: > "$OUT/gates.summary"

hdr "PROVENANCE"
{ echo "HEAD: $(git log --oneline -1)"; echo "STATUS:"; git status --porcelain; echo "DATE: $(date -Is)"; } >> "$LOG" 2>&1

hdr "FMT"
cargo fmt --all -- --check >> "$LOG" 2>&1; FMT=$?

hdr "CLIPPY"
cargo clippy -j 2 --workspace --all-targets -- -D warnings >> "$LOG" 2>&1; CLIPPY=$?

hdr "DOCS_GATE"
# WP-S13：文档自述数字必须等于实测台账（tools/docs_gate/check.py，纯 Python，无需 cargo）
python tools/docs_gate/check.py >> "$LOG" 2>&1; DOCS=$?

hdr "TEST_DEFAULT"
cargo test -j 1 --workspace >> "$LOG" 2>&1; TST=$?

hdr "TEST_DEFAULT_LIST"
cargo test -j 1 --workspace -- --list > "$OUT/list_default.now" 2>&1; TLIST=$?
grep -E ": test$" "$OUT/list_default.now" | sed 's/: test$//' | sort -u > "$OUT/test_names_default.now"

hdr "TEST_OCCT"
cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt >> "$LOG" 2>&1; OCCT=$?

hdr "TEST_OCCT_LIST"
cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt -- --list > "$OUT/list_occt.now" 2>&1; OLIST=$?
grep -E ": test$" "$OUT/list_occt.now" | sed 's/: test$//' | sort -u > "$OUT/test_names_occt.now"

hdr "TESTNAME_LEDGER_DIFF"
MISSING_D=$(comm -23 docs/evidence/waves/W0/test_names_default.txt "$OUT/test_names_default.now" 2>/dev/null)
MISSING_O=$(comm -23 docs/evidence/waves/W0/test_names_occt.txt  "$OUT/test_names_occt.now"  2>/dev/null)
NEW_D=$(comm -13 docs/evidence/waves/W0/test_names_default.txt "$OUT/test_names_default.now" 2>/dev/null | wc -l)
NEW_O=$(comm -13 docs/evidence/waves/W0/test_names_occt.txt  "$OUT/test_names_occt.now"  2>/dev/null | wc -l)
NMISS_D=$(printf '%s' "$MISSING_D" | grep -c . || true)
NMISS_O=$(printf '%s' "$MISSING_O" | grep -c . || true)
{ echo "MISSING_DEFAULT($NMISS_D):"; echo "$MISSING_D"; echo "MISSING_OCCT($NMISS_O):"; echo "$MISSING_O"; } >> "$LOG"
LEDGER=0; [ "$NMISS_D" -eq 0 ] && [ "$NMISS_O" -eq 0 ] && LEDGER=1

GATES=0
[ "$FMT" -eq 0 ] && [ "$CLIPPY" -eq 0 ] && [ "$DOCS" -eq 0 ] && [ "$TST" -eq 0 ] && [ "$OCCT" -eq 0 ] && [ "$LEDGER" -eq 1 ] && GATES=1

if [ "$WITH_GATE_S" = "--with-gate-s" ] && [ -f tools/gate_s/run.py ]; then
  hdr "BUILD_BINARIES_FOR_GATE_S"
  # Gate-S 只接受"由当前 HEAD 构建"的二进制；不重建就会测到旧二进制（本轮踩过的坑）
  cargo build -j 1 -p aether-app >> "$LOG" 2>&1; B1=$?
  CARGO_TARGET_DIR=G:/newcad/target/occt-feat cargo build -j 1 -p aether-app --features occt >> "$LOG" 2>&1; B2=$?
  res BUILD_DEFAULT "$B1"; res BUILD_OCCT "$B2"
  hdr "GATE_S_FAST"
  python tools/gate_s/run.py --fast --json "$OUT/gate_s.json" >> "$LOG" 2>&1; GS=$?
  res GATE_S_EXIT "$GS"
  if [ -f "$OUT/gate_s.json" ]; then
    python - "$OUT/gate_s.json" >> "$OUT/gates.summary" <<'PY'
import json,sys
d=json.load(open(sys.argv[1],encoding='utf-8'))
for k in ("pass","refused","lie","unknown","lie_count","lie_count_s","total","cases_total"):
    if k in d: print(f"GATE_S_{k.upper()}={d[k]}")
c=d.get("counts") or {}
for k in ("pass","refused","lie","unknown"):
    if k in c: print(f"GATE_S_COUNT_{k.upper()}={c[k]}")
lies=d.get("lie_details") or d.get("lie_cases") or d.get("lies") or []
print("GATE_S_LIES=" + ",".join((x.get("id","?") if isinstance(x,dict) else str(x)) for x in lies[:60]))
print(f"GATE_S_LIE_N={len(lies)}")
PY
  fi
  # 硬门：Gate-S 运行失败 或 任一构建失败 → 整门失败（rev-02b 指出此前 GS 未纳入 ALL_GATES）
  if [ "$GS" -ne 0 ] || [ "$B1" -ne 0 ] || [ "$B2" -ne 0 ] || [ ! -f "$OUT/gate_s.json" ]; then
    GATES=0
  fi
fi

res FMT "$FMT"; res CLIPPY "$CLIPPY"; res DOCS_GATE "$DOCS"; res TEST_DEFAULT "$TST"; res TEST_OCCT "$OCCT"
res TESTNAME_MISSING_DEFAULT "$NMISS_D"; res TESTNAME_MISSING_OCCT "$NMISS_O"
res TESTNAME_NEW_DEFAULT "$NEW_D"; res TESTNAME_NEW_OCCT "$NEW_O"
res ALL_GATES "$GATES"
echo "LOG: $LOG"
exit $((1-GATES))
