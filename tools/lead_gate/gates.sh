#!/usr/bin/env bash
# Lead 门禁（WP-K5 后三分构建口径）。用法: bash tools/lead_gate/gates.sh <wave> [--with-gate-s]
# 三个构建语义：
#   1) default(occt)  —— 产品默认（aether-app 默认 features 含 occt）       target/
#   2) analytic       —— 纯解析内核（--no-default-features）               target/analytic/
#   3) occt crate 套件 —— 直接测 occt crate（--features occt）              target/
# 产物: docs/evidence/waves/<wave>/{gates.log,gates.summary,gate_s.json}
set -u
cd /g/newcad || exit 9
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1     # WP-K5 review B2：OCCT 并发 flake（0xc0000005）
WAVE="${1:-adhoc}"
WITH_GATE_S="${2:-}"
OUT="docs/evidence/waves/$WAVE"
mkdir -p "$OUT"
LOG="$OUT/gates.log"
: > "$LOG"
: > "$OUT/gates.summary"

hdr() { echo "== $* ==" >> "$LOG"; }
res() { echo "$1=$2" >> "$OUT/gates.summary"; echo "$1=$2"; }   # gate-fix: no tee (absent in some shells -> empty summary)

hdr "PROVENANCE"
{ echo "HEAD: $(git log --oneline -1)"; echo "STATUS:"; git status --porcelain; echo "DATE: $(date -Is)"; } >> "$LOG" 2>&1

hdr "FMT"
cargo fmt --all -- --check >> "$LOG" 2>&1; FMT=$?

hdr "DOCS_GATE"
python tools/docs_gate/check.py >> "$LOG" 2>&1; DOCS=$?

# ---- 1) 产品默认 = OCCT ----
export CARGO_TARGET_DIR=G:/newcad/target
hdr "CLIPPY_DEFAULT_OCCT"
cargo clippy -j 2 --workspace --all-targets -- -D warnings >> "$LOG" 2>&1; CLIPPY=$?
hdr "TEST_DEFAULT_OCCT"
cargo test -j 1 --workspace >> "$LOG" 2>&1; TST=$?
hdr "TEST_DEFAULT_OCCT_LIST"
cargo test -j 1 --workspace -- --list > "$OUT/list_default.now" 2>&1; TLIST=$?
grep -E ": test$" "$OUT/list_default.now" | sed 's/: test$//' | sort -u > "$OUT/test_names_default.now"

# ---- 2) 纯解析（analytic）----
export CARGO_TARGET_DIR=G:/newcad/target/analytic
mkdir -p "$CARGO_TARGET_DIR"
hdr "CLIPPY_ANALYTIC"
cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings >> "$LOG" 2>&1; CLIPPY_A=$?
hdr "TEST_ANALYTIC"
cargo test -j 1 --workspace --no-default-features >> "$LOG" 2>&1; TST_A=$?
hdr "TEST_ANALYTIC_LIST"
cargo test -j 1 --workspace --no-default-features -- --list > "$OUT/list_analytic.now" 2>&1; TLIST_A=$?
grep -E ": test$" "$OUT/list_analytic.now" | sed 's/: test$//' | sort -u > "$OUT/test_names_analytic.now"

# ---- 3) occt crate 套件 ----
export CARGO_TARGET_DIR=G:/newcad/target
hdr "TEST_OCCT_CRATES"
cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt >> "$LOG" 2>&1; OCCT=$?
hdr "TEST_OCCT_LIST"
cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt -- --list > "$OUT/list_occt.now" 2>&1; OLIST=$?
grep -E ": test$" "$OUT/list_occt.now" | sed 's/: test$//' | sort -u > "$OUT/test_names_occt.now"

# ---- 测试名台账（零丢失）----
# 口径（D-040，2026-12-07）：W0 的 241 默认名单里 63 条来自 aether-kernel-occt（该 crate 的 default 就是
# occt feature），它们在无 occt 的 analytic 构建里不可能运行；扣掉这 63 条剩 178 条，正是交接文档
# §6.3 第 6 条的「既有 178 测试名一个不少」。三份台账各司其职：
#   178 = test_names_analytic_baseline.txt  -> 必须全部出现在 analytic 构建
#   63  = test_names_occt_crate_w0.txt      -> 必须全部出现在产品默认(occt)构建
#   188 = test_names_occt.txt               -> 必须全部出现在产品默认(occt)构建
hdr "TESTNAME_LEDGER_DIFF"
MISSING_O=$(comm -23 docs/evidence/waves/W0/test_names_occt.txt "$OUT/test_names_default.now" 2>/dev/null | grep -c . || true)
MISSING_A178=$(comm -23 docs/evidence/waves/W0/test_names_analytic_baseline.txt "$OUT/test_names_analytic.now" 2>/dev/null | grep -c . || true)
MISSING_C63=$(comm -23 docs/evidence/waves/W0/test_names_occt_crate_w0.txt "$OUT/test_names_default.now" 2>/dev/null | grep -c . || true)
MISSING_A_INFO=$(comm -23 docs/evidence/waves/W0/test_names_default.txt "$OUT/test_names_analytic.now" 2>/dev/null | grep -c . || true)  # 未扣 63 的诊断数，不作为门
NEW_O=$(comm -13 docs/evidence/waves/W0/test_names_occt.txt "$OUT/test_names_default.now" 2>/dev/null | wc -l)
NEW_A=$(comm -13 docs/evidence/waves/W0/test_names_analytic_baseline.txt "$OUT/test_names_analytic.now" 2>/dev/null | wc -l)
NMISS_O="$MISSING_O"; NMISS_A="$MISSING_A178"; NMISS_C="$MISSING_C63"
{ echo "MISSING_OCCT_NAMES_IN_DEFAULT($NMISS_O):"; echo "$MISSING_O";
  echo "MISSING_ANALYTIC_178_IN_ANALYTIC($NMISS_A):"; echo "$MISSING_A178";
  echo "MISSING_OCCT_CRATE_63_IN_DEFAULT($NMISS_C):"; echo "$MISSING_C63";
  echo "INFO_MISSING_ANALYTIC_FROM_W0_241($MISSING_A_INFO): (diagnostic only; 63 are occt-crate tests)"; } >> "$LOG"
LEDGER=0; [ "$NMISS_O" -eq 0 ] && [ "$NMISS_A" -eq 0 ] && [ "$NMISS_C" -eq 0 ] && LEDGER=1

GATES=0
[ "$FMT" -eq 0 ] && [ "$CLIPPY" -eq 0 ] && [ "$CLIPPY_A" -eq 0 ] && [ "$DOCS" -eq 0 ] \
  && [ "$TST" -eq 0 ] && [ "$TST_A" -eq 0 ] && [ "$OCCT" -eq 0 ] && [ "$LEDGER" -eq 1 ] && GATES=1

res FMT "$FMT"; res CLIPPY_DEFAULT_OCCT "$CLIPPY"; res CLIPPY_ANALYTIC "$CLIPPY_A"
res DOCS_GATE "$DOCS"; res TEST_DEFAULT_OCCT "$TST"; res TEST_ANALYTIC "$TST_A"; res TEST_OCCT_CRATES "$OCCT"
res TESTNAME_MISSING_OCCT_IN_DEFAULT "$NMISS_O"; res TESTNAME_MISSING_ANALYTIC_178_IN_ANALYTIC "$NMISS_A"
res TESTNAME_MISSING_OCCT_CRATE_63_IN_DEFAULT "$NMISS_C"; res TESTNAME_NEW_DEFAULT "$NEW_O"; res TESTNAME_NEW_ANALYTIC "$NEW_A"

# ---- Gate-S（可选）----
if [ "$WITH_GATE_S" = "--with-gate-s" ] && [ -f tools/gate_s/run.py ]; then
  hdr "BUILD_BINARIES_FOR_GATE_S"
  export CARGO_TARGET_DIR=G:/newcad/target
  cargo build -j 1 -p aether-app >> "$LOG" 2>&1; B1=$?                                     # default = OCCT 产品构建
  export CARGO_TARGET_DIR=G:/newcad/target/analytic
  cargo build -j 1 -p aether-app --no-default-features >> "$LOG" 2>&1; B2=$?                # analytic
  res BUILD_DEFAULT_OCCT "$B1"; res BUILD_ANALYTIC "$B2"
  hdr "GATE_S_FAST"
  export CARGO_TARGET_DIR=G:/newcad/target
  python tools/gate_s/run.py --fast --json "$OUT/gate_s.json" >> "$LOG" 2>&1; GS=$?
  res GATE_S_EXIT "$GS"
  if [ -f "$OUT/gate_s.json" ]; then
    python - "$OUT/gate_s.json" >> "$OUT/gates.summary" <<'PY'
import json,sys
d=json.load(open(sys.argv[1],encoding='utf-8'))
for k in ("pass","refused","lie","unknown","lie_count","lie_count_s","cases_total","fixed_ratio","fixed_ratio_strict","resolved_ratio"):
    if k in d: print(f"GATE_S_{k.upper()}={d[k]}")
c=d.get("counts") or {}
for k in ("pass","refused","lie","unknown"):
    if k in c: print(f"GATE_S_COUNT_{k.upper()}={c[k]}")
lies=d.get("lie_details") or d.get("lie_cases") or d.get("lies") or []
print("GATE_S_LIES=" + ",".join((x.get("id","?") if isinstance(x,dict) else str(x)) for x in lies[:60]))
print(f"GATE_S_LIE_N={len(lies)}")
PY
  fi
  if [ "$GS" -ne 0 ] || [ "$B1" -ne 0 ] || [ "$B2" -ne 0 ] || [ ! -f "$OUT/gate_s.json" ]; then GATES=0; fi
fi

res ALL_GATES "$GATES"
echo "LOG: $LOG"
exit $((1-GATES))
