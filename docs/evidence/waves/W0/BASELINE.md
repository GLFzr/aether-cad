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

## 台账口径勘误（D-040，2026-12-07，Lead gate-fix）

W0 的「默认套件 241」是 `cargo test --workspace` 的名字集合；其中 **63 条来自 `aether-kernel-occt`**（该 crate 的 `default = ["occt"]`），它们在 `--no-default-features`（analytic）构建里按定义不可能运行。因此：

| 台账文件 | 条数 | 门禁含义 |
|---|---|---|
| `test_names_default.txt` | 241 | W0 原始默认套件（历史记录） |
| `test_names_occt.txt` | 188 | 必须全部出现在**产品默认(occt)**构建 |
| `test_names_occt_crate_w0.txt` | 63 | 241 中属于 aether-kernel-occt 的子集；必须全部出现在产品默认构建 |
| `test_names_analytic_baseline.txt` | 178 | **= 241 − 63**，即交接文档 §6.3 第 6 条的「既有 178 测试名一个不少」；必须全部出现在 analytic 构建 |

推导证据（可复现）：`cargo test -j 1 -p aether-kernel-occt --features occt -- --list` = 93 名；W0 241 中不在 analytic（W6c）里的 63 名 **全部** 落在这 93 名内（差集为空）。
门禁脚本 `tools/lead_gate/gates.sh` 自本日起同时校验 178 / 63 / 188 三份台账；未扣 63 的 241→analytic 差集只作诊断输出，不再当门。
