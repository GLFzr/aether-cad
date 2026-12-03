#!/usr/bin/env bash
# R1b: can cadrum build WITHOUT a preseeded OCCT_ROOT (i.e. download the prebuilt tarball)?
# Hard cap 600s. Records whether it downloads/extracts/compiles or hangs.
set -u
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP='G:\newcad\target\tmp'
LOG=/g/newcad/target/review/R1b_download.log
cd /g/newcad/target/r1-crate || exit 1
echo "=== R1b: cold build WITHOUT OCCT_ROOT (download path) ===" > "$LOG"
date -u +"start_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "OCCT_ROOT=${OCCT_ROOT:-<unset>}" >> "$LOG"
rm -rf /g/newcad/target/r1-cold3
export CARGO_TARGET_DIR=G:/newcad/target/r1-cold3
T0=$(date +%s)
timeout 600 cargo build -j 1 -v >> "$LOG" 2>&1
RC=$?
T1=$(date +%s)
date -u +"end_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "elapsed_s=$((T1-T0))" >> "$LOG"
echo "EXIT=$RC  (124 = killed by 600s timeout)" >> "$LOG"
echo "--- occt asset dirs created under target/r1-cold3 ---" >> "$LOG"
find /g/newcad/target/r1-cold3 -maxdepth 3 -name 'occt-*' -o -maxdepth 3 -name '*OCCT*' 2>/dev/null >> "$LOG"
echo "--- last 30 log lines ---" >> "$LOG"
tail -30 "$LOG" >> /dev/null 2>&1 || true
echo "R1B_DONE rc=$RC elapsed=$((T1-T0))s"
