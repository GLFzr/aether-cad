#!/usr/bin/env bash
# R1 attempt 2: cold Rust+C++ build, OCCT pre-extracted dir supplied via OCCT_ROOT.
# The download/extract of the OCCT tarball is isolated out (attempt 1 hung there).
set -u
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP='G:\newcad\target\tmp'
export OCCT_ROOT='G:\newcad\target\spike-occt\target\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
LOG=/g/newcad/target/review/R1_attempt2_occtroot.log
cd /g/newcad/target/r1-crate || exit 1
echo "=== R1 attempt 2 (OCCT_ROOT pre-seeded) ===" > "$LOG"
date -u +"start_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "OCCT_ROOT=$OCCT_ROOT" >> "$LOG"
echo "CC=${CC:-<unset>} CXX=${CXX:-<unset>} INCLUDE=${INCLUDE:-<unset>} LIB=${LIB:-<unset>}" >> "$LOG"
export CARGO_TARGET_DIR=G:/newcad/target/r1-cold
export CC_ENABLE_DEBUG_OUTPUT=1
cargo build -j 1 -v >> "$LOG" 2>&1
RC=$?
date -u +"end_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "EXIT=$RC" >> "$LOG"
echo "R1_ATTEMPT2_DONE rc=$RC"
