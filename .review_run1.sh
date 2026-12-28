#!/usr/bin/env bash
# Reviewer reproduction script — WP-22.1 (independent, not the implementer's)
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-22-1
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
cd /g/newcad/.worktrees/wp-22-1 || exit 99
L=.review_logs
mkdir -p "$L"
declare -a NAMES EXITS
run() {
  local name="$1"; shift
  echo "### RUN $name : $* " > "$L/$name.log"
  "$@" >> "$L/$name.log" 2>&1
  local rc=$?
  echo "### EXIT $name = $rc" >> "$L/$name.log"
  NAMES+=("$name"); EXITS+=("$rc")
  echo "RESULT $name rc=$rc"
}
run fmt        cargo fmt --all -- --check
run clippy_d   cargo clippy -j 2 --workspace --all-targets -- -D warnings
run clippy_nd  cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings
run t_kernel   cargo test -j 1 -p aether-kernel-occt
run t_lang     cargo test -j 1 -p aether-lang
run t_contracts cargo test -j 1 -p aether-contracts
run t_ws       cargo test -j 1 --workspace
run t_ws_nd    cargo test -j 1 --workspace --no-default-features
echo "=== SUMMARY ==="
for i in "${!NAMES[@]}"; do echo "${NAMES[$i]}=${EXITS[$i]}"; done
