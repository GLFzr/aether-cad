#!/usr/bin/env bash
# WP-K4 (B5c) verification: reproduces every green log in docs/evidence/waves/WP-K4/raw/.
#
# Usage:  bash docs/evidence/waves/WP-K4/run_verification.sh
# Output: writes fresh logs next to this script (raw/), exit code 0 iff every command succeeded.
set -u
cd "$(dirname "$0")/../../../.." || exit 1
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K4
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
RAW=docs/evidence/waves/WP-K4/raw
mkdir -p "$RAW"
status=0
run() { # run <log-name> <command...>
    local log="$RAW/$1"
    shift
    "$@" >"$log" 2>&1
    local code=$?
    echo "EXIT=$code" >>"$log"
    echo "[$( [ $code -eq 0 ] && echo PASS || echo FAIL )] $log (exit $code)"
    [ $code -eq 0 ] || status=1
}

run green_fmt_check.log cargo fmt --all -- --check
run green_clippy_occt.log cargo clippy -j 1 -p aether-kernel-occt --all-targets --features occt -- -D warnings
run green_wp_k4_tests.log cargo test -j 1 -p aether-kernel-occt --features occt \
    --test wp_k4_fillet_feasibility --test wp_k4_fillet_preview
run green_occt_full_suite.log cargo test -j 1 -p aether-kernel-occt --features occt
run green_kernel_default_suite.log cargo test -j 1 -p aether-kernel
run green_occt_no_default_features.log cargo check -j 1 -p aether-kernel-occt --no-default-features
exit $status
