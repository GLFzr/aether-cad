#!/usr/bin/env bash
# DEBUG-S9 verification driver: the four acceptance suites plus the cross-process determinism proof.
# Everything lands in docs/evidence/waves/DEBUG-S9/raw/.
set -u
cd /g/newcad/.worktrees/debug-s9 || exit 1
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export CARGO_TARGET_DIR=G:/newcad/target/wt/debug-s9
export RUST_TEST_THREADS=1
RAW=docs/evidence/waves/DEBUG-S9/raw

echo "### suite1: aether-mcp --test wp_s9_honesty"
cargo test -j 1 -p aether-mcp --no-default-features --test wp_s9_honesty \
  >"$RAW/suite1_wp_s9_honesty.log" 2>&1
grep -E "^test result" "$RAW/suite1_wp_s9_honesty.log"

echo "### cross-process determinism (two independent processes, one evaluation each)"
: >"$RAW/two_process_frac.log"
for run in procA procB; do
  cargo test -q -j 1 -p aether-mcp --no-default-features --test wp_s9_determinism -- --nocapture \
    2>&1 | grep -E "^determinism probe" | sed "s/^/$run /" >>"$RAW/two_process_frac.log"
done
cat "$RAW/two_process_frac.log"

echo "### suite2: aether-mcp whole crate"
cargo test -j 1 -p aether-mcp --no-default-features >"$RAW/suite2_mcp_crate.log" 2>&1
grep -E "^test result" "$RAW/suite2_mcp_crate.log"

echo "### suite3: workspace --no-default-features"
cargo test -j 1 --workspace --no-default-features >"$RAW/suite3_workspace_nodefault.log" 2>&1
grep -E "^test result" "$RAW/suite3_workspace_nodefault.log"

echo "### suite4: workspace (default features)"
cargo test -j 1 --workspace >"$RAW/suite4_workspace_default.log" 2>&1
grep -E "^test result" "$RAW/suite4_workspace_default.log"

echo "### failures, if any"
grep -lE "^test result: FAILED" "$RAW"/suite*.log 2>/dev/null || echo "none"
