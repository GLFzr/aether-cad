# WP-K3 独立审查报告（R02 / R03 / R04 + 契约 v3 D10）

> 审查代理：独立审查代理（rev-k3，无项目历史记忆，非作者）。
> 对象：分支 `task/WP-K3`，worktree `G:/newcad/.worktrees/WP-K3`，HEAD `3033115`（代码提交 `4767d9a`）。
> 基线核对：任务书写的基线是 `master @ 0f8e5cc`，但当前 master 已前移到 `bd767e2` 且包含前置提交 `7c222b7`；实际 merge-base 为 `7c222b7`。因此本报告用 `git diff 7c222b7..HEAD` 隔离 WP-K3 自身改动（23 文件，+2984/−153），再用 `0f8e5cc...HEAD` 核对前置合并内容（契约只由 `7c222b7` 带入，WP-K3 两个提交未改 `aether-contracts`/`T15.0b_contract.md`，`git diff 7c222b7..HEAD -- crates/aether-contracts docs/evidence/T15.0b_contract.md` 为空）。
> 环境：Windows 10/11 + MSYS2/Git Bash；cargo 1.99.0；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K3`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；全部命令 `-j 1`、重定向到 `G:/newcad/target/wt/WP-K3/` 下文件后再读。审查期间 worktree 只做临时变异并用 `git checkout --` 还原，最终 `git status --porcelain` 为空；本文件是唯一新增文件，未改代码/测试、未提交。

## ① 判定

**有条件可信（conditionally credible）：0 个代码级阻塞项，3 个合并前置条件，2 项需 Lead 契约/流程决策。**

- 代码命中根因，不是压症状：R04 是真实的 `HashMap::remove` 释放（`crates/aether-kernel-occt/src/lib.rs:214-218`）而不是只加计数器；R02/R03 的 deadline 检查确实落在特征内 stage 边界与请求步边界上，失败时 `RequestOutcome::completed` 保留已完成句柄（`crates/aether-kernel-occt/src/budget.rs:245-307`）；D10 三个访问器真实 `&self` 且无副作用（`crates/aether-kernel/src/auto_kernel.rs:1090-1137`），M3 破坏性验证证明测试能抓到读操作改状态。
- 五处破坏性变异：M1（预算）/M2（部分结果）/M3（D10 只读）/M5（release 原语）都按预期使目标测试变红并恢复后全绿；**M4 暴露一处判据错位**：把真正的 R04 修复（`BridgedHandle::drop` 释放中间句柄）改回泄漏后，命名判据 `no_handle_growth_after_20_bridges` 仍是绿的，只有 WP-K3 额外加的 `auto_kernel_releases_bridge_intermediates_after_20_occt_first_features` 变红。即命名测试只覆盖"释放原语"，不覆盖"AutoKernel 真的调用它"。
- 合并前置条件（C1–C3，均为证据/流程而非代码缺陷）：
  - **C1（必做）**：R04 的机器判据必须绑定真正修复的测试（把 kernel 侧测试改名为 `no_handle_growth_after_20_bridges` 或让 occt 侧同名测试直接驱动 `AutoKernel`），否则 Lead 只跑同名测试时门禁会被骗过（依据：PHASE16_HANDOVER.md:319-320 "没有变红 = 这条测试证明不了任何事"）。
  - **C2（必做）**：R02/R03 在产品端到端仍未接线（`IncrementalDagEvaluator::evaluate` 与 server/MCP 未用预算 API，`crates/aether-lang/src/evaluator.rs:42-90`），本 WP 只交付内核层基础设施。相对 V3 §4.3 的 write scope 属合法推迟（evaluator/server 不在本 WP scope），但**不得据此关闭 register R02/R03**，必须记录为 partial 并派后续 WP（报告 §5.1 自己也这样要求）。
  - **C3（必做）**：四件套不完整——没有 Gate-S 用例，REPORT 缺 `fixed/resolved/not_covered` 三个数（V3 §3 `docs/NEXT_ROUND_PLAN_V3.md:69-87`）。分支基线早于 WP0.2 仪器（分支无 `tools/gate_s/`；master `bd767e2` 才有），可以按"仪器未就绪"记例外，但必须由 Lead 在门禁记录里补录两条 R 类用例或明确豁免。
- 需 Lead 决策（D1/D2）：D10 合同字面与实现有偏差（详见问题 P2-4）；改动面超出 V3 §4.3 scope 列（详见 P3-8）。

## ② 逐条判据复跑表

| # | 判据 | 命令（均 `-j 1`，同一环境） | 本次实测 | 与 REPORT 对照 |
|---|---|---|---|---|
| 1 | `no_handle_growth_after_20_bridges` | `cargo test -p aether-kernel-occt --features occt --test handle_lifecycle` | **3 passed / 0 failed**，其中 `no_handle_growth_after_20_bridges ... ok` | 一致 |
| 2 | `timeout_returns_partial_and_error`（OCCT crate） | `cargo test -p aether-kernel-occt --features occt --test request_budget` | **4 passed / 0 failed**，同名测试 ok | 一致 |
| 3 | `timeout_returns_partial_and_error`（AutoKernel） | `cargo test -p aether-kernel --features occt --test wp_k3_lifecycle_budget` | **4 passed / 0 failed**，同名测试 ok | 一致 |
| 4 | R02 `failure_returns_partial_results_and_error` | 同上两条测试二进制 | 两处均 ok | 一致 |
| 5 | D10 `impl KernelReadOnlyDiagnostics for AutoKernel` | `cargo test -p aether-kernel --features occt --test wp_k3_diagnostics` | **2 passed / 0 failed**：`auto_kernel_read_only_diagnostics_preserve_state`、`analytic_accessor_is_scoped_and_refuses_occt_handles` | 一致 |
| 6 | D10 `with_analytic_solid` | 同上 | `&self`、解析句柄交出真实 `BRepSolid`（体积 400000 相对误差 <1e-12）、OCCT/未知句柄 `None` 且闭包不执行 | 一致 |
| 7 | OCCT crate 全量 | `cargo test -p aether-kernel-occt --features occt` | **exit 0，77 passed / 0 failed / 1 ignored**（11 个二进制 + 1 doc-test） | 一致 |
| 8 | kernel 默认构建 | `cargo test -p aether-kernel` | **exit 0，12 binaries / 51 passed / 0 failed**（其中两个 WP-K3 新测试目标在默认 feature 下为 0 test） | 一致 |
| 9 | kernel `--features occt` 全量 | `cargo test -p aether-kernel --features occt` | **exit 0，12 binaries / 72 passed / 0 failed** | 一致 |
| 10 | 契约 v3 D10 前置（只读引用） | `cargo test -p aether-contracts` | **exit 0，11 passed / 0 failed** | 一致（WP0.1 前置，非本 WP 判据） |
| 11 | 无 occt 编译形状 | `cargo check -p aether-kernel-occt --no-default-features` | **exit 0** | 一致 |
| 12 | 默认构建行为零变化 | 代码检查 + 命令 8 | `aether-kernel/src/lib.rs:1-2` 仍 `#[cfg(feature="occt")] pub mod auto_kernel;`；默认路径不编译 kernel-occt/cadrum；仅多出 2 个默认下为空的测试二进制（51 passed 与历史 `docs/evidence/T11.1b.log:109` 的 51 一致） | 一致 |
| 13 | 证据真实性 | 对比报告日志与新跑日志的测试二进制哈希 | `handle_lifecycle-c40adc69b8016e87.exe`、`request_budget-9c693527600f6e9b.exe`、`wp_k3_diagnostics-c0f039e13678e50c.exe`、`wp_k3_lifecycle_budget-72312fe60fc16bd3.exe` 与 `test_run_*.log` 完全一致 → 证据日志对应同一代码状态 | 一致 |

补充核对：报告称"新增测试 20 个"（3+4+7+4+2）属实；proven-red 的 4 条基线与 `0f8e5cc` 源码现状互相印证（基线无 `handle_count`/`release_handle`，`grep -nE 'Instant|Duration|deadline|timeout|budget|cancel'` 在 `auto_kernel.rs`/`lib.rs` 零匹配，`bridge_to_occt` 返回裸 `u64`，来源 `git show 0f8e5cc:...`）。

## ③ 破坏性验证记录（全部在同一 worktree 临时变异，`git checkout --` 还原，最终 re-run 全绿）

| # | 回滚/变异 hunk | 目标测试 | 结果（预期红） | 还原后 |
|---|---|---|---|---|
| M1 | 把预算检查删空：`budget.rs:54-63 check_deadline` 改为恒 `Ok`；`budget.rs:115-117 RequestBudget::expired` 恒 `false`（同时废掉步前/步后账本检查） | `request_budget.rs::timeout_returns_partial_and_error`、`wp_k3_lifecycle_budget.rs::timeout_returns_partial_and_error` | **两处均 FAILED**（exit 101）：OCCT crate 在 `request_budget.rs:104`（refused 不含预算前缀）失败；kernel 在 `wp_k3_lifecycle_budget.rs:201` 失败 | 绿 |
| M2 | 把部分结果丢弃改回"空 Err"语义：`budget.rs:284-292`（`run_step` 的 `Err(error)` 分支）在错误分类前插入 `self.completed.clear();` | `request_budget.rs::failure_returns_partial_results_and_error`、`wp_k3_lifecycle_budget.rs::failure_returns_partial_results_and_error` | **两处均 FAILED**：`left: [] / right: [1, 2]`，分别断在 `request_budget.rs:187`、`wp_k3_lifecycle_budget.rs:272` | 绿 |
| M3 | 让只读访问器改状态：`auto_kernel.rs:1131-1134`（`with_analytic_solid` 的 Analytic 分支）插入 `let _ = self.alloc(BackendRef::Analytic(analytic), 0.0);`（改 `next_id`/句柄表） | `wp_k3_diagnostics.rs::auto_kernel_read_only_diagnostics_preserve_state` | **FAILED**（exit 101）：`wp_k3_diagnostics.rs:131` `next handle left: 8 right: 3`（"read-only accessors must not allocate a handle"） | 绿 |
| M4 | 把真正的 R04 修复改回泄漏：`auto_kernel.rs:182-188 impl Drop for BridgedHandle` 不再调用 `release_handle` | **命名判据** `handle_lifecycle.rs::no_handle_growth_after_20_bridges`；**额外测试** `wp_k3_lifecycle_budget.rs::auto_kernel_releases_bridge_intermediates_after_20_occt_first_features` | 命名判据 **仍 ok（绿）**；额外测试 **FAILED**，`wp_k3_lifecycle_budget.rs:111` `left: 2 right: 1`（iteration 0 桥中间句柄泄漏） → **命名判据对真实修复不敏感** | 绿 |
| M5 | 让 `release_handle` 只报存在不真删：`lib.rs:214-218` 改为 `self.table().get(&handle).is_some()` | **命名判据** `no_handle_growth_after_20_bridges` | **FAILED**（exit 101）：`handle_lifecycle.rs:95` `left: 3 right: 2`（中间句柄仍在表里） → 命名判据只钉住释放原语 | 绿 |

还原验证：M1–M5 全部还原后重跑 `aether-kernel-occt --features occt`（77/0/1）、`aether-kernel`（51/0/0）、`aether-kernel --features occt`（72/0/0）、`aether-contracts`（11/0/0），退出码均 0；`git status --porcelain` 空。

## ④ 问题清单（按严重度；文件:行号）

**P1-1（高，判据错位，条件 C1）**：命名判据 `no_handle_growth_after_20_bridges` 位于 `crates/aether-kernel-occt/tests/handle_lifecycle.rs:63-130`，其循环手工调用 `read_step` 后再手工 `release_handle`（`:74-99`），**不经过 `AutoKernel::bridge_to_occt`/`BridgedHandle`**；真正的 R04 修复在 `crates/aether-kernel/src/auto_kernel.rs:170-188, 421-441`。M4 证明删掉该修复后命名测试仍绿；M5 证明它只对 `release_handle` 原语敏感。R04 的真实覆盖来自额外测试 `crates/aether-kernel/tests/wp_k3_lifecycle_budget.rs:78-163`（M4 下红）。建议：把 kernel 侧测试改名/移动到判据名下，或在 occt 侧同名测试里改为驱动 `AutoKernel`，否则 Lead 门禁只跑同名测试会被骗过。

**P1-2（高，端到端缺口，条件 C2）**：R02/R03 只在内核层解决，产品路径未接线。`crates/aether-lang/src/evaluator.rs:42-46` 仍是 `evaluate(...) -> Result<EvaluationReport, String>`，内核调用一律用 `?` 提前返回（`:66, :82-90`），没有 `RequestBudget`/`RequestOutcome`；`aether-app`/`aether-mcp` 中 `grep request(|RequestBudget|_with_deadline` 零匹配；WP-K3 自身 diff 不含这些 crate。相对 V3 §4.3（`docs/NEXT_ROUND_PLAN_V3.md:129`，scope 仅 `auto_kernel.rs`）这是**合法推迟**，但 R02/R03 的 register 条目现在仍是 open，merge 不能写成 "R02/R03 fixed"；需要一个 evaluator/server WP（报告 §5.1 已请 Lead 指派）。

**P2-3（中，四件套不完整，条件 C3）**：V3 §3（`docs/NEXT_ROUND_PLAN_V3.md:69-87`）要求 Gate-S 用例 + REPORT 含 `fixed/resolved/not_covered` 三个数；本分支无 `tools/gate_s/`，REPORT 全文无这三个数（`docs/evidence/waves/WP-K3/REPORT.md` 仅 73 行、§2 无计数）。分支基线早于 WP0.2，仪器确实不可用（master `bd767e2` 才有），可由 Lead 记例外并在合并后补录 `handle_count` 收敛、`partial+timeout` 两条 Gate-S 断言。

**P2-4（中，契约字面偏差，需 Lead/契约决策 D1）**：
- `crates/aether-contracts/src/contract_v3.rs:146-149`（及 `docs/evidence/T15.0b_contract.md:329`）D10 不变式 2 写的是"闭包在 kernel 的锁持有期间运行"，而实现 `crates/aether-kernel/src/auto_kernel.rs:1096-1099, 1123-1135` 明确改为"取 `Arc<StoredSolidState>` 快照、**不持锁**运行闭包"。可观察的强不变式（引用不可逃逸、OCCT/未知→`None` 且闭包不执行、只读）全部满足，M3 也证明测试有效；但字面条款与实现不一致，且"若持锁则闭包回调写方法会自死锁"的前提不再成立。需要契约 v4 勘误（或实现改回持锁，但这会引入死锁面）。
- `AutoKernel::occt_live_handles`（`auto_kernel.rs:260-268`）是 D10 v3 "允许且只允许三个 `&self` 只读诊断访问器"（`T15.0b_contract.md:318-331`）之外的**第 4 个公有 `&self` 访问器**（虽只返回计数、不暴露句柄表）。报告 §1 第 5 行自认"计数不暴露句柄表"；建议契约 v4 明确"计数不属于句柄表暴露"或把它 `pub(crate)`/`#[cfg(test)]` 化，避免后续按字面判违约。

**P3-5（低，REPORT 事实性小瑕疵）**：
- `REPORT.md:33` "77 passed / 0 failed / 1 ignored（既有）"：该 ignored 是**本 WP 新增**的 doc-test（`crates/aether-kernel-occt/src/budget.rs:171-178` 的 ```ignore 示例），基线 0 ignored；它不是被 ignore 的测试（不掩盖失败），但"既有"表述错误。
- `REPORT.md:61` "既有测试：0 个被修改"不精确：`crates/aether-kernel-occt/src/io.rs:129` 的既有单测调用从 `read_step(&kernel, &payload)` 改为 `read_step(&kernel, &payload, None)`（机械签名更新，断言未改，无放宽）。
- `REPORT.md:29` "旧代码 40 个句柄"与探针日志（`proven_red_R04_R03_probe.log`：20 个中间句柄仍活、20 个结果为预期幸存者，共 41 个表项）口径略有出入，探针日志为准。

**P3-6（低，feature-gating 不一致）**：新增的 `crates/aether-kernel-occt/tests/handle_lifecycle.rs:1`、`crates/aether-kernel-occt/tests/request_budget.rs:1` 没有 `#![cfg(feature = "occt")]`（对比 kernel 侧测试在 `wp_k3_lifecycle_budget.rs:18`、`wp_k3_diagnostics.rs:18` 都有）；`cargo test -p aether-kernel-occt --no-default-features` 会因新文件多出 `E0599`。该命令在基线本就失败（既有 `tests/selector.rs` 无条件 import `aether_kernel_occt::selector`/`cadrum`），所以不是状态回归，但新文件应顺手 gate 掉。

**P3-7（低，文档示例是 R02 反例）**：`crates/aether-kernel-occt/src/budget.rs:171-178` 是唯一的用法示例且 ```ignore，其中 `request.run_step(...)?` 的 `?` 会在失败时丢弃请求、连带丢掉 `RequestOutcome.completed` —— 正是 R02 要修的丢部分结果模式；文档应展示 `match`/`finish()` 拿回部分结果，或提供一个可编译的 `no_run`/doctest。

**P3-8（低/流程，D2）**：改动面超出 V3 §4.3 的 scope 列（该列只写 `crates/aether-kernel/src/auto_kernel.rs`）：实际改 `aether-kernel-occt/src/{lib,features,boolean,io}.rs` + 新增 `budget.rs`。审查任务书允许 `kernel-occt/**`，且 R03 必须下沉到 OCCT 调用点，属必要扩展；但 REPORT §4 未记录 Lead 对 scope 扩大的批准，且 `features.rs` 与后续 WP-K4/WP-K5 有高冲突风险，Lead 门禁应显式记录 scope 例外与合并顺序。

**非问题的确认**（避免误伤）：
- "单个已进入的阻塞 OCCT C++ 调用不可抢占"已如实写入 `crates/aether-kernel-occt/src/budget.rs:33-39` 与 `REPORT.md:70`，全仓未发现"硬抢占/可中断"式过度声明。
- 无放宽断言/容差、无删除测试、无把既有测试改 ignore（唯一新增 ignored 是上述 doc 示例），新增测试数 20 ≥ 覆盖 K 数。
- 默认构建零行为变化：gating 未动、51 passed 不变；无新依赖（`Cargo.lock` 未改）。
- R02 部分结果在 kernel API 层确实保留（`budget.rs:284-292` + `RequestOutcome`），非空 `Err` 假装。

## ⑤ 未验证处（明确写"未验证"，不猜）

1. **proven-red 不能复跑**：`.worktrees/WP-K3-red` 已被删除，只核对了日志内容与 `0f8e5cc` 源码现状（无 release/deadline API、bridge 返回裸 `u64`、R02 的 evaluator 签名），未在基线重跑探针。
2. **R04 的 OS 级内存未测**：只证明 OCCT 句柄表收敛（`handle_count`/`occt_live_handles`）+ 释放后结果可量体积/可网格化，没有测进程 RSS 或 `cadrum::Solid` 析构后的实际内存释放。
3. **真实 83–177 s OCCT 调用的 stage 超时未实测**：`timeout_returns_partial_and_error` 的"超时"是真实 wall-clock 替身（`request_budget.rs:60-66` 等 deadline 后返回），只有 `expired_deadline_refuses_*` 覆盖"进入前已过期"；"进入昂贵 C++ 调用后不可中断"由文档声明，未用长调用验证。
4. **产品端到端 R02/R03 未运行**（evaluator/server 未接线，按代码判定，未构造端到端失败请求）。
5. **未跑 `cargo test -p aether-app --features occt`（188 基线）**：报告 §5.4 已自认未跑；本审查受"不反复全量构建"约束同样未跑。
6. **未在 master（`bd767e2`）上合并后编译验证**：只核对了 master 相对 merge-base 的 D10 契约改动是措辞变化、trait 签名未变（`crates/aether-contracts/src/contract_v3.rs:163-189`），预计合并无冲突/可编译，但未实测；`crates/aether-kernel/tests/auto_kernel.rs` 在 master 有改动而本分支未动，合并时需 Lead 实测。
7. **Gate-S 未跑**（分支无仪器）；"Lie 数是否变化"无从判断。
8. **性能回归未基准测试**：R04 每特征多一次释放、每 stage 多一次 `Instant::now()`，量级应为常数级，但无 benchmark 数据。

---

### 附：审查复跑命令（环境变量照任务书，`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-K3`）

```
cargo test -j 1 -p aether-kernel-occt --features occt      # 77 / 0 / 1
cargo test -j 1 -p aether-kernel                            # 51 / 0 / 0
cargo test -j 1 -p aether-kernel --features occt            # 72 / 0 / 0
cargo test -j 1 -p aether-contracts                         # 11 / 0 / 0
cargo check -j 1 -p aether-kernel-occt --no-default-features  # exit 0
```
