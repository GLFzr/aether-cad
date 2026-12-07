# WP-I9 raw evidence inventory

Every file here is the literal output of the command named inside it (the first line of each log
is the command, optionally followed by the tree it ran on). Nothing was hand-edited; numbers in
`REPORT.md` and `proven_red.json` are copied from these files.

| File | Command / content | Result |
|---|---|---|
| `fmt_check.log` | `cargo fmt --all -- --check` | exit 0 |
| `clippy_fea.log` | `cargo clippy -j 2 -p aether-fea --all-targets -- -D warnings` | exit 0 |
| `test_default.log` | `cargo test -j 1 -p aether-fea` | 32 passed (27 lib + 5 integration), exit 0 |
| `test_analytic.log` | `cargo test -j 1 -p aether-fea --no-default-features` | 32 passed, exit 0 |
| `acceptance_tests_nocapture.log` | `cargo test -j 1 -p aether-fea --test wp_i9_fea -- --nocapture --test-threads=1` | 5 passed; contains the full cantilever convergence table, the box/L-profile volume-conservation numbers, the sphere refusal text and the linear-vs-quadratic element comparison |
| `convergence.json` | `cargo run -j 1 -q -p aether-fea --example cantilever_convergence -- 0,8 1,16 2,16 2,32` (stdout) | serialisable benchmark report: spec, Euler–Bernoulli oracle, 4 quadratic levels + the same 4 meshes with linear tets, all mesh-quality metrics |
| `convergence.csv` | same command (stderr) | two CSV tables: quadratic acceptance levels and the linear-tet reference on identical meshes |
| `convergence_run.log` | command + exit code of the JSON/CSV generation | exit 0 |
| `prism_split_conformity.log` | `cargo run -j 1 -q -p aether-fea --example prism_split_conformity` | measured evidence for the 3-tet → 8-tet prism-split decision: the simple prism pair happens to conform with 3 tets, but the cross-section triangulations at refinement level >= 2 have `T=32 < E_interior=40`, so a conforming 3-tet split cannot exist there; the 8-tet centre split conforms and conserves 1000.000000 mm³ |
| `test_census.log` | `cargo test -j 1 -p aether-fea -- --list \| grep -c ': test$'` | 32 |
| `workspace_check_default.log` | `cargo check -j 1 --workspace` (default product build = OCCT) | exit 0, 0 warnings — the new workspace member does not break the shipped default build |
| `workspace_check_analytic.log` | `cargo check -j 1 --workspace --no-default-features` (analytic build) | exit 0 |
| `proven_red_master.log` | `cargo test -j 1 -p aether-fea --test wp_i9_fea tet_mesh_converges_on_cantilever` on base commit `ac54ed3` (detached red worktree) | exit 101: package does not exist (capability absent) |
| `proven_red_mutation_fake_convergence.log` | same test with the benchmark forced to mesh every level with `MeshOptions::new(0, 8)` | exit 101: four identical tip deflections, monotonicity assertion fails |
| `proven_red_mutation_fabricated_oracle.log` | same test with the report's I changed from `b·h³/12` to `b·h³/3` | exit 101: independent Euler–Bernoulli oracle check fails |

The two mutation logs were produced by temporarily editing `crates/aether-fea/src/benchmark.rs` on
top of `d10cd45` and reverting with `git checkout --`; the suite was re-run green afterwards.
