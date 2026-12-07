# WP-K4 独立审查（补审查）

> 审查代理：rev-bf1（无实现记忆的独立审查代理，非作者）。
> 审查方式：只读核对实现/测试/证据 + 在当前 master 复跑判据测试。**未修改任何产品代码、测试或其它证据**；本文件是唯一新增内容。
> 审查时 master HEAD：`167f7b1`（K8 合并后）。

## 审查对象与基线（实现 commit、合并 commit、范围）

| 项 | 内容 |
|---|---|
| WP | WP-K4「圆角可行性预检（B5c）」：逐边 max-safe 估算、超限边剔除、边号 + 建议半径的结构化诊断 |
| base commit | `4aed0b8`（WP-K4 从 master 拉出；proven-red 基线） |
| 实现 commit | `65fbaaa`（`feat(occt): per-edge fillet feasibility precheck with structured diagnosis`） |
| 证据 commit | `a3d40d4`，其后经 4 次 master 合并（`552f221`/`1d67386`/`571f1ce`/`18fa9bf`）；分支 tip `ab9e7cb` |
| 合并 commit | `e306129`（merge `ab9e7cb` 到 master；`git diff ab9e7cb e306129 -- crates/aether-kernel-occt/` 为空，合并未改产品代码） |
| V3 §4.3 scope | `crates/aether-kernel-occt/src/features.rs`（唯一产品文件） |
| 实际改动面 | `features.rs`（+442/−40）、新增 `tests/wp_k4_fillet_feasibility.rs`（2 判据）与 `tests/wp_k4_fillet_preview.rs`（1 附加）、`run_verification.sh`、本 WP 证据、`docs/evidence/gate_s/case_change_records/WP-K4.json`。**契约 0 改动**（`crates/aether-contracts/**`、`T15.0b_contract.md` 均无 WP-K4 提交） |
| 门禁卫生修复（Lead 认定，不算本 WP 缺陷） | `ae127a2` 给两个 K4 测试文件各加 1 行文件级 `#![cfg(feature = "occt")]`（`wp_k4_fillet_feasibility.rs:17`、`wp_k4_fillet_preview.rs:7`）——这两个测试文件用了 OCCT-only 的 `handle_count`/`preview_fillet_feasibility`，analytic 工作区构建（`--no-default-features --all-targets`）原本编不过；`875d667` 补齐其余 5 个 occt 集成测试文件的同类门控 |
| 审查时门禁背景 | `W6c`（HEAD `875d667`）：`FMT / CLIPPY_DEFAULT_OCCT / CLIPPY_ANALYTIC / DOCS_GATE / TEST_DEFAULT_OCCT / TEST_ANALYTIC / TEST_OCCT_CRATES` 全 `0`；`ALL_GATES=0` 仅因 `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=63`（OCCT-only 测试名被 analytic 构建有意排除，W0 台账待重采，与本 WP 无关） |

## 逐条核对表（声明 → 证据位置 → 判定）

| # | 报告/判据声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | 把解析侧 `estimate_max_safe_fillet_radius` 逻辑搬到 OCCT 并**逐边**预检：每条选中边取相邻各面最小正 bbox 边长 ×0.98、下限 0.1 mm、无面回退 1.0 mm | `crates/aether-kernel-occt/src/features.rs` `estimate_max_safe_fillet_radius` / `face_min_span_mm` / `edge_polyline_box`（常量 `FILLET_SAFE_FRACTION=0.98`、`MIN_SAFE_FILLET_RADIUS_MM=0.1`、`MIN_MEANINGFUL_FACE_EXTENT_MM=1e-4`）；与 `crates/aether-kernel/src/healing.rs` `estimate_max_safe_fillet_radius`（同公式，全局 min）逐行比对一致 | pass |
| 2 | 全部不可行 → 在 `BRepFilletAPI_MakeFillet` **之前**显式 `Err`：列出每条不可行边号 + 该边 max safe + 公共上限 + 建议半径（floor 到 0.01 mm，永不向上越界）+「No geometry was changed」；不改几何、不新增句柄 | `features.rs` `apply_fillet` 的 `plan_fillet_selection` 前置 + `FilletFeasibilityReport::failure_message`/`suggestion_code`/`floor_to_hundredth`；测试 `wp_k4_fillet_feasibility.rs:97-165`（逐条边号断言、`max safe 5.88` 断言、建议半径 `<=5.88` 断言、`No geometry was changed` 断言、`handle_count` 不变、体积不变） | pass（判据测试复跑 2/2） |
| 3 | 部分可行 → 只圆可行边，被剔除边进 `skipped_edges`；返回 `Ok((handle, Some(SelfHealingWarningContract)))`（`degraded:` reason、`offending_edge_ids`=稠密边号、建议半径、`fallback_value_mm`=请求半径不缩径） | `features.rs` `plan_fillet_selection` / `partial_warning` / `degradation_reason`；测试 `wp_k4_fillet_feasibility.rs:167-271`（`warning.offending_edge_ids == vec![rim_id]`、`degraded` 前缀、建议半径 <20、体积闭式 `block − L(r²−πr²/4)` rel 1e-6、输入句柄不变） | pass（复跑绿） |
| 4 | `FilletFeasibilityReport` 结构化只读 API `preview_fillet_feasibility`：12 边全部 5.88 mm、`skipped=12`、建议 ≤ max safe、预览不改几何/不新增句柄 | `features.rs` `preview_fillet_feasibility`；`tests/wp_k4_fillet_preview.rs`（1 test） | pass（复跑 1/1） |
| 5 | 两条判据都有 proven-red（baseline `4aed0b8` 上红，且是断言失败而非编译失败） | `raw/proven_red_wp_k4_fillet_feasibility.log`：`FAILED. 0 passed; 2 failed`、exit 101、`Fillet failed: radius=10 does not fit …`（无边号/无 max safe/无建议半径）与「部分可行也整单失败」；`proven_red.json` 记录 commit/命令/输出摘要 | pass |
| 6 | 全量套件：`cargo test -p aether-kernel-occt --features occt` = 90 passed / 0 failed / 0 ignored（16 个 test result 块）；`cargo test -p aether-kernel`（默认）= 80 passed / 0 failed | `raw/green_final_occt_full_suite.log`（16 块、求和 90）、`raw/green_final_kernel_default.log`（求和 80） | pass（数字一致；报告写 kernel「20 块」实为 21 个 test result 块，见建议 B2） |
| 7 | 既有测试一个不少：对 W1 基线（OCCT crate 63 个测试名）missing = 0，新增 23 条可解释 | `raw/test_name_diff.txt`（`W1 OCCT-crate test names: 63  current: 86` / `missing: []` / 新增清单 23 条） | pass |
| 8 | fmt / clippy `-D warnings` / `--no-default-features` 构建全绿 | `raw/green_final_fmt_check.log`（EXIT=0）、`raw/green_final_clippy.log`（EXIT=0）、`raw/green_final_no_default_features.log`（EXIT=0） | pass（注意该 check 不含 `--all-targets`，见建议 B3） |
| 9 | **诚实边界**：该 max-safe 估计是解析侧 **bbox 代理**（相邻面最小 bbox 跨度 ×0.98），不是「滚动球一定放得下」的证明；已知局限：曲面跨度用弦近似（⌀10 孔口估 9.76<10，偏保守）、凹边用同一公式、多圆角相互干涉不在估算内 | REPORT §1 动作 1 与 §5-4 明写；代码注释 `features.rs` `estimate_max_safe_fillet_radius` 文档；测试注释 `wp_k4_fillet_feasibility.rs` 头 | pass（核心披露要求满足，表述与代码一致） |
| 10 | 三个数 `fixed = 1`、`resolved = 2`、`not_covered = 3`（not_covered 指向 §5 的 1/5/6 条） | REPORT 第 10 行 + §5 开头 | pass（有口径说明；建议见 B2） |
| 11 | 产品级降级通道未接线（诚实披露）：`AutoKernel::apply_fillet_impl` 两条路径都返回 `Ok((…, None))`、`evaluator.rs` 解构 `(h, _)`，产品快照看不到 OCCT 侧部分可行的 `degraded` | REPORT §5-1（自述需 Lead 决策）；代码核对 `crates/aether-kernel/src/auto_kernel.rs`、`crates/aether-lang/src/evaluator.rs` | pass（披露充分且明确要求 Lead 决策；见建议 B1） |
| 12 | 契约/写范围：契约 0 改动，产品只动 `features.rs` | `git diff 65fbaaa ab9e7cb -- crates/aether-contracts` 为空；`git show 65fbaaa --name-only` | pass |

## 实测复跑

环境：Windows；`cargo`/`rustc` 1.99.0；`-j 1`、`RUST_TEST_THREADS=1`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；日志 `target/tmp/review_bf1/`（不入库）。树：`167f7b1`。

| # | 命令 | 实测 |
|---|---|---|
| 1 | `CARGO_TARGET_DIR=G:/newcad/target cargo test -j 1 -p aether-kernel-occt --features occt --test wp_k4_fillet_feasibility --test wp_k4_fillet_preview` | **2 passed / 0 failed**（`occt_fillet_failure_lists_edges_and_suggests_radius`、`partially_feasible_fillet_reports_skipped_edges`）+ **1 passed**（`preview_fillet_feasibility_reports_per_edge_limits`），exit 0 |
| 2 | 门禁交叉核对：`docs/evidence/waves/W6c/gates.log` | `TEST_OCCT_CRATES` 段：`wp_k4_fillet_feasibility` 2 tests ok、`wp_k4_fillet_preview` 1 test ok（`gates.log:1107-1118`）；analytic 段 `wp_k4_fillet_feasibility`（`target/analytic`）在 `875d667` 门控后为 0 test（`gates.log:2423`）；`TEST_DEFAULT_OCCT=0`、`TEST_ANALYTIC=0`、`CLIPPY_ANALYTIC=0` |
| 3 | analytic（`--no-default-features`）对 K4 不适用 | K4 是 OCCT-only 能力：无 OCCT 的 shell kernel 下无可测语义；两测试文件已由 Lead 门控为 0 test（见上） |

## 阻塞项

| 编号 | 级别 | 内容 |
|---|---|---|
| K4-B1 | 【建议】 | **产品级接线缺口需 Lead 记账**：内核层已诚实（全不可行显式 `Err` + 边级诊断；部分可行返回 `Some(degradation)`），但 `AutoKernel::apply_fillet_impl` 丢弃 warning、`evaluator.rs` 解构 `(h, _)`，产品快照仍看不到 `degraded`。REPORT §5-1 已如实披露并请 Lead 决策；建议 Lead 把 register 的 **R01/S09 记为 partial（产品级未闭环）**并派接线 WP（改 `auto_kernel.rs`/`evaluator.rs`，出本 WP scope），避免 `resolved = 2` 被读成产品级已修好。 |
| K4-B2 | 【建议】 | 报告口径小误差：判据 5 的 kernel 默认套件写「20 块」，`raw/green_final_kernel_default.log` 实为 **21 个 test result 块**（80 passed 不变，仅块数记错）；`fixed = 1` 的含义是「新增 B5c 预检+诊断能力」，建议在三个数旁直接标注该口径。 |
| K4-B3 | 【建议】 | 测试门控（已由 Lead 修复，不算本 WP 缺陷，但值得记录）：两个 K4 测试文件原缺文件级 `#![cfg(feature = "occt")]`，`--no-default-features --all-targets` 下因 OCCT-only API 报 `E0599`；已被 `ae127a2` 补齐。另：报告判据 7 的自检命令是 `cargo check -p aether-kernel-occt --no-default-features`（不编测试目标），建议后续 WP 自检改用 `--all-targets` 以提前暴露该类问题。 |
| K4-B4 | 【建议】 | 真实大件/性能未复测（REPORT §5-6 已披露：469 边真实零件与 R01 的 177 s 场景未跑，仅加了两处 `check_deadline`）；建议随 WP-K3 预算中止的集成一起补测。 |

## 结论

**可信（0 个代码级阻塞项，4 项建议；产品级接线属越 scope 缺口，报告已如实披露并请 Lead 决策）。**

理由：逐边预检的公式与解析侧 `healing.rs` 逐行一致、判据测试断言的是闭式几何与结构化诊断而非自证（全不可行/部分可行两路径都在当前 master 复跑全绿）；proven-red 是真实断言失败（exit 101）且套件数字/测试名清单与 raw 日志可逐项核对；最关键的诚实边界——「bbox 代理而非滚动球证明」及其弦近似/凹边/多圆角干涉局限——在 REPORT §5-4 与代码注释中明确写出，未发现静默放宽或过度声明。
