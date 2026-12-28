#!/usr/bin/env bash
# Reviewer destructive tests. Each group: degrade -> expect RED -> restore -> expect GREEN.
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export CARGO_TARGET_DIR=G:/newcad/target/wt/wp-22-1
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export RUST_TEST_THREADS=1
cd /g/newcad/.worktrees/wp-22-1 || exit 99
L=.review_logs; mkdir -p "$L"
CPP=crates/aether-kernel-occt/src/surfacing_ffi.cpp
BR=crates/aether-kernel-occt/build.rs

restore() { git checkout -- "$CPP" "$BR"; }
t() { # name, args...
  local name="$1"; shift
  "$@" > "$L/d_$name.log" 2>&1
  local rc=$?
  echo "RESULT $name rc=$rc"
  grep -E "^test result:|error\[|^error:|not built|panicked at|^test .* FAILED|could not compile|LNK[0-9]+" "$L/d_$name.log" | head -6
  return 0
}

echo "########## GROUP 1: variable-radius law -> equal radius ##########"
sed -i 's/builder\.Add(radii\[begin\], radii\[begin + 1\], edge);/builder.Add(radii[begin], radii[begin], edge);/' "$CPP"
grep -n "builder.Add(radii\[begin\], radii\[begin\], edge);" "$CPP" || echo "PATCH1 DID NOT APPLY"
t g1_red cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing variable_radius_fillet_measures_a_linear_radius_law -- --nocapture
restore
t g1_green cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing variable_radius_fillet_measures_a_linear_radius_law -- --nocapture

echo "########## GROUP 2: watertight patch -> open, not closed ##########"
sed -i '723s/if (close_solid != 0) {/if (false \&\& close_solid != 0) {/' "$CPP"
grep -n "false && close_solid" "$CPP" || echo "PATCH2 DID NOT APPLY"
t g2_red cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing filling_closes_an_n_sided_hole_watertight -- --nocapture
restore
t g2_green cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing filling_closes_an_n_sided_hole_watertight -- --nocapture

echo "########## GROUP 3(i): C++ breaks, shipped build.rs -> must build, entries Err ##########"
sed -i '1i #error forced_review_failure' "$CPP"
t g3i_red cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing variable_radius_fillet_measures_a_linear_radius_law -- --nocapture
echo "--- did the build still produce a binary? (no link error above = guarded) ---"

echo "########## GROUP 3(ii): same, but cfg set unconditionally -> must FAIL ##########"
sed -i '85a\    println!("cargo:rustc-cfg=has_surfacing_ffi");' "$BR"
sed -n '83,88p' "$BR"
t g3ii_red cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing --no-run
restore

echo "########## FINAL RESTORE CHECK ##########"
t final_green cargo test -j 1 -p aether-kernel-occt --test wp_22_1_surfacing
git status --short
echo "DESTRUCTIVE DONE"
