# WP-K3 报告（OCCT 生命周期 / 预算：R02 / R03 / R04 + 契约 v3 D10）

> 分支：`task/WP-K3`（基线 `0f8e5cc`，前置合并 `7c222b7` = WP0.1 契约 v3，Lead 已批准）。
> 代码+证据提交：`4767d9a`（`feat(kernel): WP-K3 …`）。
> 证据目录：`docs/evidence/waves/WP-K3/`。proven-red 探针在独立 worktree `.worktrees/WP-K3-red`（detached at `0f8e5cc`，只加未跟踪探针文件）实跑。

## 1. 做了什么（逐条对应 V3 §4.3 WP-K3 动作 + Lead 补充 D10）

| # | 动作 | 落地 | 文件 |
|---|---|---|---|
| 1 | **R04 桥接句柄收敛** | `OcctKernel::handle_count()` / `release_handle()`（唯一能在 kernel 析构前释放 `cadrum::Solid` 的入口）；`AutoKernel` 的每一步桥都用 RAII guard `BridgedHandle` 持有中间句柄，`Drop` 时释放——成功、`Err`、panic 展开三条路径都不再泄漏。四条桥全部覆盖：`apply_fillet` / `apply_chamfer` / `apply_shell` / `boolean_op`（含「一个操作数 OCCT 拥有、另一个解析拥有」的 `BooleanOperand::{Owned,Bridged}` 分支）。测试在释放中间句柄**之后**再量结果体积/网格，证明 OCCT 引用计数语义下结果不被输入生命周期影响。 | `crates/aether-kernel-occt/src/lib.rs`、`crates/aether-kernel/src/auto_kernel.rs` |
| 2 | **R03 请求级 wall-clock 预算** | 新模块 `aether-kernel-occt::budget`：`RequestBudget`（绝对 `Instant` deadline + limit）、`BudgetedRequest`（每步前/后检查 + 完成步骤账本）、`RequestOutcome`、`CompletedStep`、`BUDGET_EXCEEDED_PREFIX`；`check_deadline()`。OCCT 长操作有 deadline 版本：`apply_fillet/chamfer/shell_with_deadline`、`boolean_op_with_deadline`、`write_step/read_step_with_deadline`，在**解析/选面之后、昂贵 OCCT 调用之前**的 stage 边界检查（`BRepFilletAPI_MakeFillet` / `BRepFilletAPI_MakeChamfer` / `BRepOffsetAPI_MakeThickSolid` / BOPAlgo / STEP 读写）。`AutoKernel` 提供 `request(budget)` 与四个 `*_with_deadline` 入口，桥内部也把 deadline 传给 STEP 读写与后续 OCCT 调用。超时/取消时**不开始下一步**，账本保留已完成句柄并带明确错误（不是空 `Err`、不是假装成功）。 | `crates/aether-kernel-occt/src/budget.rs`、`features.rs`、`boolean.rs`、`io.rs`、`lib.rs`、`crates/aether-kernel/src/auto_kernel.rs` |
| 3 | **R02 失败返回部分结果 + 错误** | `BudgetedRequest::run_step`：某步 `Err` → 记错误并停止请求，**此前完成的步骤全部留在 `RequestOutcome::completed`**，错误文本原样带出（含 OCCT 自身诊断）；`finish()` 返回 `completed / error / timed_out / cancelled`。已完成的 handle 仍可 `solid_metrics` / `solid_mesh`（测试实测体积）。 | 同上 |
| 4 | **默认构建不受影响** | `auto_kernel` 仍整体 `#[cfg(feature = "occt")]`；`budget` 模块不依赖 `cadrum`，`--no-default-features` 也可编译（`cargo check -p aether-kernel-occt --no-default-features` exit 0）；`cargo test -p aether-kernel`（无 occt）全绿。 | — |
| 5 | **契约 v3 D10 真实实现**（Lead 补充） | `impl KernelReadOnlyDiagnostics for AutoKernel`：`type Backend = BackendKind`、`type FallbackRecord = FallbackRecord`、`type AnalyticSolid = BRepSolid`；三个访问器全部 `&self`、只读、不分配句柄、不追加日志：`fallbacks()`（日志快照）、`backend_of()`（归属）、`with_analytic_solid()`（仅 Analytic 句柄在作用域内交出 `&BRepSolid`；OCCT/未知 → `None` 且**闭包不执行**）。另加 `occt_live_handles()`（**只返回计数，不暴露句柄表**，用于 R04 收敛验收；符合 D10 v3 不变式 4）。未提供其他暴露句柄表的访问器。 | `crates/aether-kernel/src/auto_kernel.rs` |

**新增测试 20 个**（V3 §3 要求 ≥ 覆盖 K 数，本 WP 覆盖 K=2 条命名判据 + D10 两条）：

- `crates/aether-kernel-occt/tests/handle_lifecycle.rs`（3）：`no_handle_growth_after_20_bridges`、`release_handle_removes_the_solid_and_is_idempotent`、`a_bridged_intermediate_can_be_released_before_the_result_is_queried`
- `crates/aether-kernel-occt/tests/request_budget.rs`（4）：`timeout_returns_partial_and_error`、`failure_returns_partial_results_and_error`、`expired_deadline_refuses_the_expensive_feature_without_allocating`、`cancel_stops_the_request_and_keeps_partial_results`
- `crates/aether-kernel-occt/src/budget.rs` 单元测试（7）
- `crates/aether-kernel/tests/wp_k3_lifecycle_budget.rs`（4）：`auto_kernel_releases_bridge_intermediates_after_20_occt_first_features`、`timeout_returns_partial_and_error`、`failure_returns_partial_results_and_error`、`occt_feature_refuses_an_expired_request_deadline_without_allocating`
- `crates/aether-kernel/tests/wp_k3_diagnostics.rs`（2）：`auto_kernel_read_only_diagnostics_preserve_state`、`analytic_accessor_is_scoped_and_refuses_occt_handles`

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|
| `no_handle_growth_after_20_bridges` 绿 | `ok`（20 次 bridge→fillet→release 循环后 OCCT 表只剩 base；旧代码 40 个句柄，其中 20 个是泄漏的桥） | `cargo test -j 1 -p aether-kernel-occt --features occt` | **通过** |
| `timeout_returns_partial_and_error` 绿 | 两个 crate 各有一条同名测试，均 `ok`：400 ms 预算，前 3 步完成后真实 wall-clock 超时，第 4 步被拒；`completed.len()==3`、`timed_out==true`、`error` 含 `request budget exceeded`，已完成结果仍可量体积 | `cargo test -j 1 -p aether-kernel-occt --features occt`；`cargo test -j 1 -p aether-kernel --features occt` | **通过** |
| 两条都有 proven-red（修复前红） | 见 §3：R04 探针 20/20 泄漏（exit 101）；R02 探针整份评估 0 部分结果（exit 101）；R03 无预算 API（grep 精确证据 + 行为探针）；4 个验收测试二进制在 `0f8e5cc` 上**无法编译**（E0599，exit 101） | 见 §3 命令 | **通过** |
| `cargo test -j 1 -p aether-kernel` 全绿（默认构建不回归） | `12 binaries, 51 passed, 0 failed`，exit 0 | `cargo test -j 1 -p aether-kernel` | **通过** |
| 补充：OCCT crate 全量 | `11 binaries, 77 passed, 0 failed, 1 ignored（既有）`，exit 0 | `cargo test -j 1 -p aether-kernel-occt --features occt` | **通过** |
| 补充：kernel `--features occt` 全量 | `12 binaries, 72 passed, 0 failed`，exit 0 | `cargo test -j 1 -p aether-kernel --features occt` | **通过** |
| 补充：无 occt 编译形状 | `cargo check -p aether-kernel-occt --no-default-features` exit 0 | 同左 | **通过** |
| D10 真实实现测试（非 mock） | `auto_kernel_read_only_diagnostics_preserve_state`：5 轮读取后 fallback 日志不变、OCCT 表大小不变、下一次分配的 handle 仍是 3（`next_id` 未被读操作触碰）；OCCT/未知句柄返回 `None` 且闭包不执行 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k3_diagnostics` | **通过** |
| D10 `with_analytic_solid` | 已提供（契约要求）；解析句柄交出真实 `BRepSolid`（体积 400000 相对误差 <1e-12），OCCT 句柄 `None` 且闭包不执行；无「不提供」项 | 同上 | **通过** |
| Gate-S 用例 | `tools/gate_s/` 不在本 WP write scope / 本分支（由 WP0.2 仪器负责），未新增 `cases/WP-K3_*.json`；本 WP 的机器证据由上述 3 条命令 + `proven_red.json` 承担 | — | **不适用（见 §5）** |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

修复前 commit：`0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（探针在 `.worktrees/WP-K3-red` detached 在该 commit 上实跑；产品代码未改，仅加未跟踪探针文件）。

| 缺陷 | 探针/用例 | 命令 | exit | 修复前输出摘要 |
|---|---|---|---|---|
| R04 | `probe_bridge_intermediates_are_never_released` | `cargo test -j 1 -p aether-kernel-occt --test probe_k3_red -- --nocapture --test-threads=1` | **101** | `20 OCCT-first features took 0.134 s`；`after 20 bridges, 20/20 bridge intermediates are still live`（桥句柄 `[2,4,…,40]`，结果 `[3,5,…,41]`）；`assert_eq!(alive,0)` → left 20 / right 0；0f8e5cc 公共面无 release/delete/GC |
| R03 | `probe_no_request_budget_or_cancel_api` + API grep | 同上 | 0（absence 探针本身通过）+ grep | 20 步 OCCT 链 `0.123 s` 全程无中断点；`grep -nE 'Instant|Duration|deadline|timeout|budget|cancel'` 在 `auto_kernel.rs`/`lib.rs` **零匹配**；AutoKernel 固有公共方法只有 `new/fallbacks/backend_of`，OcctKernel 只有 `new` |
| R02 | `probe_failed_evaluation_discards_completed_steps` | `cargo test -j 1 -p aether-lang --features occt --test probe_k3_red -- --nocapture --test-threads=1` | **101** | 第 1 步真圆角完成后第 2 步失败：`Chamfer failed: distance=40 does not fit …`；`Err` 不带任何部分结果（`EvaluationReport` 只在 Ok 路径存在；kernel 层无 partial/checkpoint 通道）；刻意断言失败 `R02 red: a failed evaluation lost every completed step` |
| R02/R03/R04/D10 | 4 个验收测试二进制在基线 `--no-run` | `cargo test … <test file> --no-run`（见 `proven_red_acceptance_tests_api_absent.log`） | **101 ×4** | `E0599: no method named handle_count / release_handle / request / apply_fillet_with_deadline on OcctKernel`；`E0599: no method named boolean_op_with_deadline / occt_live_handles on AutoKernel`；`aether_contracts::contract_v3` 在 0f8e5cc 不存在 → 验收测试 red-by-construction |

完整 stdout：`proven_red_R04_R03_probe.log`、`proven_red_R02_probe.log`、`R03_api_absence_grep.log`、`proven_red_acceptance_tests_api_absent.log`。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

**改动文件（5 改 5 新）**：

- 改：`crates/aether-kernel-occt/src/lib.rs`（handle 生命周期 + deadline 入口 + `pub mod budget`）、`features.rs` / `boolean.rs` / `io.rs`（deadline 参数与 stage 检查）、`crates/aether-kernel/src/auto_kernel.rs`（RAII 桥、请求 API、D10 impl）
- 新：`crates/aether-kernel-occt/src/budget.rs`、`crates/aether-kernel-occt/tests/handle_lifecycle.rs`、`crates/aether-kernel-occt/tests/request_budget.rs`、`crates/aether-kernel/tests/wp_k3_lifecycle_budget.rs`、`crates/aether-kernel/tests/wp_k3_diagnostics.rs`
- 证据：`docs/evidence/waves/WP-K3/**`

**既有测试**：0 个被修改、0 个被删除、0 个被跳过，容差/断言未放宽；`auto_kernel.rs` 的路由语义未改（trait 方法体抽成带 `deadline` 的私有 impl，trait 侧一律传 `None`）。行为变化只有两处，且都是缺陷修复：①桥中间句柄在操作结束时释放（不再累积）；②新增的 `*_with_deadline` 入口在 deadline 已过时拒绝启动——既有调用方不传 deadline（`None`），行为完全不变。

**契约**：未修改 `aether-contracts` / `T15.0b_contract.md`。本分支**前置合并了 WP0.1 的契约提交 `7c222b7`**（Lead 已批准），用于让 `impl KernelReadOnlyDiagnostics for AutoKernel` 能对着真实 trait 编译；合并只带入 `contract_v3.rs`、其测试与文档，内容一字未改。**建议 Lead 先合 WP0.1 再合 WP-K3**（合并顺序已与 Lead 确认）。

**默认构建**：`auto_kernel` 仍仅 `occt` feature 编译；`aether-kernel` 默认 51 passed；`aether-kernel-occt --no-default-features` 可编译。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **预算 API 尚未接进产品路径（重要，需 Lead 决策后续归属）**：`AutoKernel::request` / `*_with_deadline` 已可用且有测试，但 `IncrementalDagEvaluator::evaluate`（`crates/aether-lang/src/evaluator.rs`）与 HTTP/MCP 请求处理（`crates/aether-app/src/server.rs`、`crates/aether-mcp/src/tools.rs`）都**不在本 WP write scope**，仍按老路径直接调 trait、失败即 `?` 丢弃已完成步骤。因此「83–177 s 整份评估被请求预算打断/失败保留部分结果」在**产品端到端**尚未生效——R02/R03 在内核层已解决并机器验收，端到端接线需要一个 server/evaluator 的 WP（建议并入 WP-S1 的后继或 WP-K5/K11 的 server 面）。这是本 WP 最重要的未覆盖面，请 Lead 指派，不要把它当已完成。
2. **单个阻塞型 OCCT C++ 调用不可抢占**：cadrum 不暴露 interrupt/progress hook，`BRepFilletAPI_MakeFillet` 等一旦进入无法从中途取消。本 WP 的预算是*请求级*：步间 + 特征内 stage 边界检查；已进入的单次 C++ 调用会跑完，超时在下一次检查点被报告（`budget` 模块文档已写明，未假装硬抢占）。
3. **D10 的五个解析专属通道接线未做**：`with_analytic_solid` 只提供只读句柄，IGES/HLR/剖面/连续性/曲率/SDF 的实际接线与负向验收 `occt_owned_handle_accessor_returns_none_and_channel_stays_501` 属 **WP-K5**（契约 D10 明写）；本 WP 只完成 D10 的 trait 真实实现 + 不变式测试。
4. **未跑 `cargo test -p aether-app --features occt`（188 条基线）**：受本机 OCCT 构建成本与「不要反复全量重建」约束，交给 Lead 门禁（V3 §8）。风险判断：桥中间句柄只在 AutoKernel 内部释放，AutoKernel 公开语义未变，预期无回归，但门禁仍需实测。
5. **Gate-S 用例未产出**：`tools/gate_s/` 由 WP0.2 独占且不在本 WP scope/分支，未越界新增 `cases/WP-K3_*.json`；本 WP 证据以命名测试 + `proven_red.json` 为准，等 WP0.2 合并后可由 Lead 补录两条 R 类断言（`handle_count` 收敛、`partial+timeout` 语义）。
