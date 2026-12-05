# W0 基线（2026-12-05，HEAD 0f8e5cc）

| 门 | 命令 | 结果 |
|---|---|---|
| fmt | `cargo fmt --all -- --check` | exit 0 |
| clippy | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | exit 0 |
| 默认套件 | `cargo test -j 1 --workspace` | 0 failed；`-- --list` = 241 tests |
| occt 套件 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | 0 failed；`-- --list` = 188 tests |

冻结台账：`test_names_default.txt`（241）、`test_names_occt.txt`（188）。此后任何合并都必须包含这两份的每一条名字（允许新增，不许减少）。
原始日志：`baseline.log`、`list_default.raw`、`list_occt.raw`。
Gate-S baseline（lie_count）：由 WP0.2 产出，见 docs/evidence/gate_s/report_baseline.json。
