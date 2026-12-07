# WP-K8 raw evidence inventory

Every file here backs a number or a claim in `../REPORT.md` and `../proven_red.json`. All of them are
tracked by git with `git add -f` because `.gitignore` has `*.log` and its negation
`!docs/evidence/*.log` only covers one directory level (review B-1). They are deliberately forced in
rather than widening `.gitignore` (outside this WP's write scope).

Environment for every cargo run (logs re-collected after `git merge master` → `1550024`, branch merge commit `14748cd`; the later merge to `7339d8f`, commit `e5c6514`, added only 3 docs files and no code, so these logs still describe the current code tree): `cargo 1.99.0` / `rustc 1.99.0`, `-j 1`, `RUST_TEST_THREADS=1`,
`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K8` (analytic build: `G:/newcad/target/WP-K8-analytic`),
`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`.

## Current evidence (final code, merged master `bbd9c6f`)

| log | command / role |
|---|---|
| `witness_kernel_nurbs.log` | `cargo test -p aether-kernel --features occt --test wp_k8_nurbs -- --nocapture --test-threads=1` → 3 passed; carries the planar/sphere volume+area, the boolean lens volume and the refusal messages |
| `witness_lang_dsl.log` | `cargo test -p aether-lang --features occt --test wp_k8_nurbs_dsl -- --nocapture --test-threads=1` → 4 passed (incl. the Gate-S draft boolean composition) |
| `final_suite_merged.log` | required command `cargo test -j 1 --no-fail-fast -p aether-kernel -p aether-kernel-occt --features occt -p aether-lang` → 66 test-target / 405 passed / 0 failed (merged master `1550024`; nothing skipped) |
| `analytic_build_kernel_lang.log` | `cargo test -j 1 --no-fail-fast -p aether-kernel -p aether-lang` (no occt feature) → 48 test-target / 266 passed / 0 failed |
| `analytic_shell_no_default_features.log` | `cargo test -p aether-kernel-occt --no-default-features --test nurbs_shell_without_occt -- --nocapture` → 1 passed, `built without occt feature` |
| `clippy_workspace.log` | `cargo clippy -j 1 --workspace --all-targets -- -D warnings` → exit 0 |
| `fmt_check.log` | `cargo fmt --all -- --check` → exit 0 |
| `bridge_selftest.log` | standalone `cl /DAETHER_NURBS_FFI_SELFTEST src/nurbs_ffi.cpp` self-test: planar 200 mm³ exact, exact rational sphere 4/3πr³ rel 0.0 |
| `proven_red_kernel_baseline.log` | red: `wp_k8_nurbs` on pristine master `3f463bf` → 19 compile errors (no contract struct / trait methods) |
| `proven_red_dsl_baseline.log` | red: `wp_k8_nurbs_dsl` on pristine master `3f463bf` → no `ConstructiveOpKind::NurbsPatch/NurbsSurface` |
| `proven_red_shell_baseline.log` | red: `nurbs_shell_without_occt` on pristine master `3f463bf` → no `NurbsPatchInput` / trait methods |
| `master_preexisting_dxf_failure.log` | history (B-12): WP-D6 `dxf_layer_filter…` failing on pristine master `3f463bf` at K8 time (CRLF checkout artifact) |
| `dxf_preexisting_isolated_failure.log` | history: same WP-D6 failure in isolation on the K8 tree |
| `dxf_preexisting_crlf_diagnosis_lf_fixture.log` | history: same test passes with an LF fixture (fixture was restored; no WP-D6 file was modified) |
| `pre_merge_2026-12-06_final_suite.log` | history: pre-master-merge full suite from the first K8 session (kept for traceability) |

## Superseded / historical (kept for traceability, not used as current evidence)

| log | why superseded |
|---|---|
| `final_suite_merged_first_attempt.log` | first K8-era suite run that hit the WP-D6 pseudo-red before it was fixed in master |
| `final_suite_merged_green.log` | K8-era run with the one pre-existing WP-D6 failure skipped; the current suite is fully green without any skip |
| `analytic_build_kernel_lang_excluding_preexisting.log` | K8-era analytic skip run; superseded by the full `analytic_build_kernel_lang.log` |

`final_diff_stat.txt` records the exact `git diff --stat` / `--numstat` of the branch tip against
`3f463bf`, generated from the tip commit (see its own header for the measured commit).
