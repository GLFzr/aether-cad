# WP-K3 报告（OCCT 生命周期 / 预算：R02 / R03 / R04 + 契约 v3 D10）

> 分支：`task/WP-K3`（基线 `0f8e5cc`，前置合并 `7c222b7` = WP0.1 契约 v3，Lead 已批准）。
> 代码提交：`4767d9a`（初版）；**审查修复提交：`d372d49`**（C1 判据改挂集成路径 + io/doc/gate 小修）。
> 证据目录 `docs/evidence/waves/WP-K3/`（本报告、`proven_red.json`、独立审查 `REVIEW.md`、全部原始 log）。
> proven-red 探针在独立 worktree `.worktrees/WP-K3-red`（detached at `0f8e5cc`，只加未跟踪探针文件）实跑。

## 1. 做了什么（逐条对应 V3 §4.3 WP-K3 动作 + Lead 补充 D10）

| # | 动作 | 落地 | 文件 |
|---|---|---|---|
| 1 | **R04 桥接句柄收敛** | `OcctKernel::handle_count()` / `release_handle()`（唯一能在 kernel 析构前释放 `cadrum::Solid` 的入口）；`AutoKernel` 的每条桥都用 RAII guard `BridgedHandle` 持有中间句柄，`Drop` 释放——成功、`Err`、panic 展开三条路径都不泄漏。覆盖 `apply_fillet` / `apply_chamfer` / `apply_shell` / `boolean_op`（含「一个操作数 OCCT 拥有 + 一个解析拥有」的 `BooleanOperand::{Owned,Bridged}` 分支）。测试在释放中间句柄**之后**再量结果体积/网格，证明 OCCT 引用计数语义下结果不受输入生命周期影响。 | `crates/aether-kernel-occt/src/lib.rs`、`crates/aether-kernel/src/auto_kernel.rs` |
| 2 | **R03 请求级 wall-clock 预算** | 新模块 `aether-kernel-occt::budget`：`RequestBudget`（绝对 `Instant` deadline + limit）、`BudgetedRequest`（步前/步后检查 + 完成步骤账本）、`RequestOutcome`、`CompletedStep`、`check_deadline()`。OCCT 长操作有 deadline 版本：`apply_fillet/chamfer/shell_with_deadline`、`boolean_op_with_deadline`、`read_step/write_step_with_deadline`，在**解析/选面之后、昂贵 OCCT 调用之前**的 stage 边界检查（`BRepFilletAPI_MakeFillet/MakeChamfer`、`BRepOffsetAPI_MakeThickSolid`、BOPAlgo、STEP 读写）。`AutoKernel` 提供 `request(budget)` 与四个 `*_with_deadline` 入口；桥内部把 deadline 传给 STEP 读写与后续 OCCT 调用。超时/取消时**不开始下一步**，账本保留已完成句柄并带明确错误（不是空 `Err`、不是假装成功）。 | `crates/aether-kernel-occt/src/budget.rs`、`features.rs`、`boolean.rs`、`io.rs`、`lib.rs`、`crates/aether-kernel/src/auto_kernel.rs` |
| 3 | **R02 失败返回部分结果 + 错误** | `BudgetedRequest::run_step`：某步 `Err` → 记错误并停止请求，**此前完成的步骤全部留在 `RequestOutcome::completed`**，错误文本原样带出；`finish()` 返回 `completed / error / timed_out / cancelled`。已完成 handle 仍可 `solid_metrics` / `solid_mesh`（测试实测体积）。 | 同上 |
| 4 | **默认构建不受影响** | `auto_kernel` 仍整体 `#[cfg(feature = "occt")]`；`budget` 模块不依赖 `cadrum`，`--no-default-features` 可编译（exit 0）；`cargo test -p aether-kernel`（无 occt）51 passed。 | — |
| 5 | **契约 v3 D10 真实实现**（Lead 补充） | `impl KernelReadOnlyDiagnostics for AutoKernel`：`type Backend = BackendKind`、`type FallbackRecord = FallbackRecord`、`type AnalyticSolid = BRepSolid`；三个 `&self` 只读访问器：`fallbacks()`（日志快照）、`backend_of()`（归属）、`with_analytic_solid()`（仅 Analytic 句柄在作用域内交出 `&BRepSolid`；OCCT/未知 → `None` 且**闭包不执行**）。另加 `occt_live_handles()`（只返回计数，不暴露句柄表）供 R04 判据使用。未提供其他暴露句柄表的访问器。 | `crates/aether-kernel/src/auto_kernel.rs` |

**C1 审查修复（判据错位）**：V3 判据名 `no_handle_growth_after_20_bridges` 现在挂在 **AutoKernel 集成测试**（`crates/aether-kernel/tests/wp_k3_lifecycle_budget.rs`）上——它真实经过 `AutoKernel::apply_fillet → bridge_to_occt → BridgedHandle`，因此**回退真修复（`BridgedHandle::drop`）会让该命名判据变红**（M4 实测见 §2）。原 OCCT 层的释放原语测试改名为 `bridge_drop_releases_intermediate`。

**新增测试 20 个 + 1 个新 doctest**（V3 §3 要求 ≥ 覆盖 K 数；本 WP 覆盖 K=2 条命名判据 + D10 两条）：

- `crates/aether-kernel-occt/tests/handle_lifecycle.rs`（3）：`bridge_drop_releases_intermediate`、`release_handle_removes_the_solid_and_is_idempotent`、`a_bridged_intermediate_can_be_released_before_the_result_is_queried`
- `crates/aether-kernel-occt/tests/request_budget.rs`（4）：`timeout_returns_partial_and_error`、`failure_returns_partial_results_and_error`、`expired_deadline_refuses_the_expensive_feature_without_allocating`、`cancel_stops_the_request_and_keeps_partial_results`
- `crates/aether-kernel-occt/src/budget.rs` 单元测试（7）+ 1 个**可运行 doctest**（R02 用法示例，展示失败后取回 `RequestOutcome::completed`）
- `crates/aether-kernel/tests/wp_k3_lifecycle_budget.rs`（4）：`no_handle_growth_after_20_bridges`（判据名在本处）、`timeout_returns_partial_and_error`、`failure_returns_partial_results_and_error`、`occt_feature_refuses_an_expired_request_deadline_without_allocating`
- `crates/aether-kernel/tests/wp_k3_diagnostics.rs`（2）：`auto_kernel_read_only_diagnostics_preserve_state`、`analytic_accessor_is_scoped_and_refuses_occt_handles`

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|
| `no_handle_growth_after_20_bridges` 绿（**C1 后：AutoKernel 集成路径**） | `ok`；20 次 OCCT-first 特征后 `20 live OCCT solid(s) (20 results + 0 leaked bridge intermediates)` | `cargo test -j 1 -p aether-kernel --features occt --test wp_k3_lifecycle_budget` | **通过** |
| **C1 回退验证（M4）** | 回退 `BridgedHandle::drop` 里的 `release_handle` 调用 → **同名判据红**：`iteration 0: 1 bridge intermediate(s) leaked (live OCCT solids 2, expected only the 1 result(s))`，`left: 1 / right: 0`，exit **101**；恢复修复后同一测试 `ok`，exit **0** | 见 `m4_revert_red.log` / `m4_restore_green.log` | **通过** |
| `timeout_returns_partial_and_error` 绿 | 两个 crate 各一条同名测试均 `ok`：400 ms 预算、前 3 步完成后真实 wall-clock 超时、第 4 步被拒；`completed.len()==3`、`timed_out==true`、`error` 含 `request budget exceeded`，已完成结果仍可量体积 | `cargo test -j 1 -p aether-kernel-occt --features occt`；`cargo test -j 1 -p aether-kernel --features occt` | **通过** |
| `failure_returns_partial_results_and_error`（R02） | 两 crate 各一条均 `ok`：失败前完成步骤的 handle 保留且可量体积，错误文本为后端原诊断 | 同上 | **通过** |
| 两条命名判据都有 proven-red（修复前红） | 见 §3：R04 探针 20/20 泄漏（exit 101）；R02 探针整份评估 0 部分结果（exit 101）；R03 无预算/取消 API（grep 精确证据 + 行为探针）；4 个验收测试二进制在 `0f8e5cc` **无法编译**（E0599×4） | 见 §3 | **通过** |
| `cargo test -j 1 -p aether-kernel` 全绿（默认构建不回归） | `12 binaries, 51 passed, 0 failed`，exit 0 | `cargo test -j 1 -p aether-kernel` | **通过** |
| OCCT crate 全量 | `11 binaries, 78 passed, 0 failed, 0 ignored`（含 1 个新 doctest；原 ignored 示例已改为可运行），exit 0 | `cargo test -j 1 -p aether-kernel-occt --features occt` | **通过** |
| kernel `--features occt` 全量 | `12 binaries, 72 passed, 0 failed`，exit 0 | `cargo test -j 1 -p aether-kernel --features occt` | **通过** |
| 无 occt 编译形状 | `cargo check -p aether-kernel-occt --no-default-features` exit 0 | 同左 | **通过** |
| D10 真实实现测试（非 mock） | `auto_kernel_read_only_diagnostics_preserve_state`：5 轮读取后 fallback 日志/OCCT 表大小不变，下一次分配 handle 仍=3（`next_id` 未被读操作触碰）；OCCT/未知句柄 → `None` 且闭包不执行 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k3_diagnostics` | **通过** |
| D10 `with_analytic_solid` | 已提供（契约要求）：解析句柄交出真实 `BRepSolid`（体积 400000，相对误差 <1e-12）；OCCT 句柄 `None` 且闭包不执行 | 同上 | **通过** |
| **Gate-S 用例 + 三数（C3）** | Gate-S 用例：分支无 `tools/gate_s/`（WP0.2 仪器晚于本分支基线），**由 D-009 补录**两条 R 类断言（`handle_count` 收敛、`partial+timeout` 语义）。三数：**`fixed = 1`（R04：完整修复，回退即红）；`resolved = 2`（R02/R03：内核层语义已实现并机器验收，产品端到端未接线 → register 保持 open）；`not_covered = 1`（evaluator/server 端到端请求预算接线，跨 R02/R03 的同一缺口）** | — | **部分（按 C3 记例外）** |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

修复前 commit：`0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（探针在 `.worktrees/WP-K3-red` detached 在该 commit 上实跑；产品代码未改，仅加未跟踪探针文件）。

| 缺陷 | 探针/用例 | 命令 | exit | 修复前输出摘要 |
|---|---|---|---|---|
| R04 | `probe_bridge_intermediates_are_never_released` | `cargo test -j 1 -p aether-kernel-occt --test probe_k3_red -- --nocapture --test-threads=1` | **101** | `20 OCCT-first features took 0.134 s`；`after 20 bridges, 20/20 bridge intermediates are still live`（桥句柄 `[2,4,…,40]`，结果 `[3,5,…,41]`，base=1 → 表内共 41 个 solid，其中 20 个是应释放的桥中间句柄）；`assert_eq!(alive,0)` → left 20 / right 0；0f8e5cc 公共面无 release/delete/GC |
| R03 | `probe_no_request_budget_or_cancel_api` + API grep | 同上 | 0（absence 探针本身通过）+ grep | 20 步 OCCT 链 `0.123 s` 全程无中断点；`grep -nE 'Instant|Duration|deadline|timeout|budget|cancel'` 在 `auto_kernel.rs`/`lib.rs` **零匹配**；AutoKernel 固有公共方法只有 `new/fallbacks/backend_of`，OcctKernel 只有 `new` |
| R02 | `probe_failed_evaluation_discards_completed_steps` | `cargo test -j 1 -p aether-lang --features occt --test probe_k3_red -- --nocapture --test-threads=1` | **101** | 第 1 步真圆角完成后第 2 步失败：`Chamfer failed: distance=40 does not fit …`；`Err` 不带任何部分结果（`EvaluationReport` 只在 Ok 路径存在；kernel 层无 partial/checkpoint 通道）；刻意断言失败 `R02 red: a failed evaluation lost every completed step` |
| R02/R03/R04/D10 | 4 个验收测试二进制在基线 `--no-run` | `cargo test … <test file> --no-run` | **101 ×4** | `E0599: no method named handle_count / release_handle / request / apply_fillet_with_deadline on OcctKernel`；`E0599: no method named boolean_op_with_deadline / occt_live_handles on AutoKernel`；`aether_contracts::contract_v3` 在 0f8e5cc 不存在 → 验收测试 red-by-construction |

补充（审查 C1 的回退验证 M4）：在**修复后**代码上把真修复回退，命名判据 `no_handle_growth_after_20_bridges` 变红（exit 101，`iteration 0: 1 bridge intermediate(s) leaked`），恢复后绿——证明该命名判据对真实修复敏感。完整 stdout：`proven_red_*.log`、`R03_api_absence_grep.log`、`m4_revert_red.log`、`m4_restore_green.log`。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

**改动文件（相对 `7c222b7`）**：

- 改：`crates/aether-kernel-occt/src/{lib,features,boolean,io}.rs`、`crates/aether-kernel/src/auto_kernel.rs`
- 新：`crates/aether-kernel-occt/src/budget.rs`、`crates/aether-kernel-occt/tests/{handle_lifecycle,request_budget}.rs`、`crates/aether-kernel/tests/{wp_k3_lifecycle_budget,wp_k3_diagnostics}.rs`
- 证据：`docs/evidence/waves/WP-K3/**`（含独立审查 `REVIEW.md`）

**超出 V3 §4.3 scope 列的文件（Lead 决策记录 D-012 已追认，不回滚）**：V3 §4.3 的 scope 列只写 `crates/aether-kernel/src/auto_kernel.rs`；实际还改了 `aether-kernel-occt/src/{lib,features,boolean,io}.rs` 并新增 `budget.rs` + 4 个测试文件 + 证据目录。理由：R04 的释放原语与 R03 的 deadline 检查必须下沉到 OCCT 调用点（`BRepFilletAPI`/BOPAlgo/STEP 读写）才有意义，无法只在 `auto_kernel.rs` 完成。`features.rs` 与后续 WP-K4/WP-K5 有冲突风险，合并顺序请 Lead 按 D-012 记录执行。

**既有测试**：**0 个被修改**（审查指出的 `io.rs` 单测机械签名改动已消除：`read_step/write_step` 保持原签名，deadline 版本是新增的 `read_step_with_deadline/write_step_with_deadline`）、0 个被删除、0 个被 skip/ignore（原 `budget.rs` 的 ignored 示例已改为**可运行 doctest**，crate 的 ignored 数回到 0）；容差/断言未放宽。行为变化只有缺陷修复：①桥中间句柄在操作结束时释放；②新增 `*_with_deadline` 入口在 deadline 已过时拒绝启动（既有调用方传 `None`，行为不变）。

**契约**：未修改 `aether-contracts` / `T15.0b_contract.md`；本分支前置合并 WP0.1 的契约提交 `7c222b7`（只带入 `contract_v3.rs`、其测试与文档，内容一字未改）。**建议先合 WP0.1 再合 WP-K3。**

**默认构建**：`auto_kernel` 仍仅 `occt` feature 编译；`aether-kernel` 默认 51 passed；`aether-kernel-occt --no-default-features` 可编译；无新依赖（`Cargo.lock` 未改）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **R02/R03 端到端未接线（C2，register 不得关闭）**：`AutoKernel::request` / `*_with_deadline` 已可用且有测试，但 `IncrementalDagEvaluator::evaluate`（`crates/aether-lang/src/evaluator.rs:42-46`，内核调用一律 `?` 提前返回）与 HTTP/MCP 请求处理（`crates/aether-app/src/server.rs`、`crates/aether-mcp/src/tools.rs`）都**不在本 WP write scope**，仍按老路径直接调 trait、失败即丢弃已完成步骤。**因此「不得据此关闭 register R02/R03，后续 WP 接线」**——产品端到端仍会出现「83–177 s 烧完 + 0 快照」。请 Lead 指派 server/evaluator 侧 WP（建议并入 WP-S1 后继或 WP-K5 的 server 面）。
2. **C3 Gate-S 用例**：三数 `fixed=1 / resolved=2 / not_covered=1`（口径见 §2）；Gate-S 用例**由 D-009 补录**（本分支无 `tools/gate_s/`，非本 WP scope）。
3. **D10 契约字面偏差（审查 P2-4，Lead 决策 D1，本 WP 不擅自改契约）**：① 契约 D10 v3 不变式 2 写「闭包在 kernel 锁持有期间运行」，实现对 `BRepSolid` 取 `Arc<StoredSolidState>` 快照、**不持锁**运行闭包（可观察强不变式——引用不可逃逸、OCCT/未知→`None` 且闭包不执行、只读——全部满足；且避免了闭包回调写方法自死锁的隐患），建议契约 v4 勘误；② `occt_live_handles()` 是「允许且只允许三个诊断访问器」之外的第 4 个公有 `&self` 访问器（只返回计数、不暴露句柄表，判据需要用），建议契约 v4 明确豁免或后续 test-only 化。
4. **单个已进入的阻塞 OCCT C++ 调用不可抢占**：cadrum 无 interrupt/progress hook；本预算是请求级（步间 + 特征内 stage 边界），一旦进入单次 C++ 调用会跑完，超时在下一次检查点报告（`budget` 模块文档已如实写明，未声明硬抢占）。
5. **未验证项（如实记录，未猜）**：① 未跑 `cargo test -p aether-app --features occt`（188 基线）→ Lead 门禁；`aether-kernel/tests/auto_kernel.rs` 在 master `bd767e2` 有改动而本分支未动，合并后需实测。② 未测 OS 级 RSS / `cadrum::Solid` 析构后的实际内存回收，只证明句柄表收敛 + 释放后结果仍可量体积/网格。③ 未用真实 83–177 s OCCT 调用验证 stage 超时（超时用真实 wall-clock 替身），"进入 C++ 调用后不可中断"仅为文档声明。④ 无性能 benchmark（每特征多一次释放、每 stage 多一次 `Instant::now()`，预期常数级）。
