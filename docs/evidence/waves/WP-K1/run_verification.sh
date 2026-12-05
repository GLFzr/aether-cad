#!/usr/bin/env bash
# WP-K1 final verification runs (post-fix, post-fmt). Run from the WP-K1 worktree.
# Every command writes its full log under docs/evidence/waves/WP-K1/.
set -u

export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
mkdir -p "$TMP"
OUT=docs/evidence/waves/WP-K1/raw

run() {
  local name="$1"; shift
  local target="$1"; shift
  echo "=== $name: CARGO_TARGET_DIR=$target $*"
  CARGO_TARGET_DIR="$target" "$@" > "$OUT/$name.log" 2>&1
  echo "$name=$?"
}

# Required completion criteria -------------------------------------------------
run final_wp_k1_kernel_occt G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-kernel --features occt --test wp_k1_selector
run final_wp_k1_named_edge_parallel G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-kernel --features occt --test wp_k1_selector edge_parallel_matches_analytic_backend
run final_wp_k1_occt G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-kernel-occt --test wp_k1_selector
run final_wp_k1_named_degenerate_default G:/newcad/target/wt/WP-K1 \
  cargo test -j 1 -p aether-kernel --test wp_k1_selector degenerate_edge_still_errs
run final_wp_k1_named_degenerate_occt G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-kernel-occt --test wp_k1_selector degenerate_edge_still_errs
run final_full_default G:/newcad/target/wt/WP-K1 \
  cargo test -j 1 -p aether-kernel
run final_full_kernel_occt G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-kernel --features occt
run final_full_occt G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-kernel-occt --features occt

# Neighbouring crates that consume the selector (regression check, not a WP-K1
# completion criterion; recorded so the Lead can see the blast radius). ---------
run final_lang_default G:/newcad/target/wt/WP-K1 \
  cargo test -j 1 -p aether-lang
run final_lang_occt G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-lang --features occt
run final_app_default G:/newcad/target/wt/WP-K1 \
  cargo test -j 1 -p aether-app
run final_app_occt G:/newcad/target/occt-feat-wp-k1 \
  cargo test -j 1 -p aether-app --features occt
