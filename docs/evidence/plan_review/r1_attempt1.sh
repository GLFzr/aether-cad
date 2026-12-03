#!/usr/bin/env bash
# R1 attempt 1: cold build of cadrum in a clean target dir, plain shell env.
set -u
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP='G:\newcad\target\tmp'
LOG=/g/newcad/target/review/R1_attempt1.log
cd /g/newcad/target/r1-crate || exit 1
echo "=== R1 attempt 1 ===" > "$LOG"
date -u +"start_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "cwd=$(pwd)" >> "$LOG"
echo "CC=${CC:-<unset>} CXX=${CXX:-<unset>} INCLUDE=${INCLUDE:-<unset>} LIB=${LIB:-<unset>}" >> "$LOG"
export CARGO_TARGET_DIR=G:/newcad/target/r1-cold
cargo build -j 1 >> "$LOG" 2>&1
RC=$?
date -u +"end_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "EXIT=$RC" >> "$LOG"
echo "R1_ATTEMPT1_DONE rc=$RC"
