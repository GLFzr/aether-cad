#!/bin/bash
# WP-I8 proven-red capture. Run inside the worktree.
set -u
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP="$TMP"
export CARGO_TARGET_DIR=G:/newcad/target/WP-I8
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
BASE=db36fbc
HEAD_NOW=$(git rev-parse --short HEAD)
HOLD=/g/newcad/target/tmp/i8_hold
mkdir -p "$HOLD"

echo "=== PROVEN RED 1: implementation reverted to base $BASE (compile-time red) ==="
mv crates/aether-kernel-occt/src/gear.rs "$HOLD/gear.rs"
mv crates/aether-kernel-occt/src/gear_ffi.cpp "$HOLD/gear_ffi.cpp"
for f in crates/aether-contracts/src/lib.rs \
         crates/aether-kernel-occt/src/lib.rs \
         crates/aether-kernel-occt/build.rs \
         crates/aether-kernel/src/auto_kernel.rs \
         crates/aether-lang/src/evaluator.rs; do
  git show "$BASE:$f" > "$f"
done
cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear --no-run > /g/newcad/target/tmp/proven_red_compile.log 2>&1
echo "COMPILE_RED_EXIT=$?"
grep -E "^error\[|^error:" /g/newcad/target/tmp/proven_red_compile.log | head -8
echo "--- restoring ---"
git checkout HEAD -- crates/aether-contracts/src/lib.rs \
  crates/aether-kernel-occt/src/lib.rs crates/aether-kernel-occt/build.rs \
  crates/aether-kernel/src/auto_kernel.rs crates/aether-lang/src/evaluator.rs
mv "$HOLD/gear.rs" crates/aether-kernel-occt/src/gear.rs
mv "$HOLD/gear_ffi.cpp" crates/aether-kernel-occt/src/gear_ffi.cpp
git status --short | head -3

echo "=== PROVEN RED 2: mutation — faceted flank sampling (4 samples) must fail the criterion ==="
sed -i 's/const int flank_samples = 24;/const int flank_samples = 4;/' crates/aether-kernel-occt/src/gear_ffi.cpp
touch crates/aether-kernel-occt/src/gear_ffi.cpp
cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear involute_gear_volume_matches_closed_form -- --nocapture --test-threads=1 > /g/newcad/target/tmp/proven_red_mutation.log 2>&1
echo "MUTATION_RED_EXIT=$?"
grep -E "relative=|panicked|test result" /g/newcad/target/tmp/proven_red_mutation.log | head -6
git checkout HEAD -- crates/aether-kernel-occt/src/gear_ffi.cpp
echo "--- restored, final status ---"
git status --short | head -3
