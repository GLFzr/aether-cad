# WP-S10 报告 — 反编译 lossy 诚实（register A09）

> 报数三件套：`fixed = 3` / `resolved = 3` / `not_covered = 1`（not_covered 见 §5：重建精度本身未提升，口径仍为 A09 coverage=partial）。
> 基线 `0f8e5cc`；分支 `task/WP-S10`；修复 commit `76e5ea7`（轮 1 库层）+ 本轮 commit（产品接线 + 确定性），见 §3/§4。写域：轮 1 = `crates/aether-decompiler/**` + 新测试 + evidence（Cargo.lock 一行 test-only 依赖边，Lead 已批）；轮 2 按 Lead 2026-12-06 裁决扩写 = `crates/aether-mcp/src/tools.rs` 的**一个**工具函数 + 新测试 + `aether-decompiler` 确定性排序 + 新测试。

## 1. 做了什么（逐条对应 V3 §4.2 WP-S10 动作 + Lead 裁决）

| 动作 | 实现 |
|---|---|
| 重建误差 >0.1% → 结果标 `lossy:true` + 实际误差（mm³/%） | 轮 1：新增 `crates/aether-decompiler/src/honesty.rs`（阈值 0.1%；`assess_reconstruction` 报有符号 mm³/%；`decompile_snapshot_verified` 注入重算，无法重算 → `Err(Unverifiable)` 而非假精确）。轮 2：**产品接线**——`aether-mcp` 的 `aether_decompile_step_to_dsl` 改用该 API，返回体带 `lossy` / `degraded` / `degraded_reason` / `volume_error_mm3` / `volume_error_percent` / `absolute_volume_error_percent` / source+reconstructed 体积 / `lossy_threshold_percent`；用私有 `WorkspaceKernel`+`IncrementalDagEvaluator` 做校验，不污染工作区状态。 |
| 重名参数 → `Err`（错误信息含重名参数名） | 轮 1：`codegen::try_generate_module` 校验参数名唯一 → `DecompileError::DuplicateParameter { name, occurrences }`；`decompile_snapshot` 在重算前传播。MCP 层映射为既有惯例 `tool_unsupported`（`status:"unsupported"`，reason 含 `hole_diam_1`，无 dsl / 无 lossy 字段），不再返回“成功”假象。 |
| 不破坏正常路径 | 无重名合法模型仍成功；精确重建（盒件）→ `lossy:false`、误差 0.000000%；MCP 侧同源。 |
| Lead 追加：确定性排序 | `recognizer` 不再直接迭代 `HashMap`：`sorted_face_ids()` 驱动 fillet/base/pocket 三处遍历，`inner_cyls` 排序，counterbore 的共享台阶候选排序；`aag::from_exact_step_solid` 按排序后的 face/edge id 遍历；`active_arcs` 按 `(edge_id, neighbor_face_id)` 排序。同一输入重复 3 次输出**逐字节相同**；bracket 重名覆盖后的重建体积钉死为 **718,036.466879 mm³（+31.7142%）**（修复前在 718,036.47 / 722,196.91 间波动）。 |
| 测试 | `crates/aether-decompiler/tests/wp_s10_decompile_honesty.rs`（4 条，轮 1）+ `tests/wp_s10_determinism.rs`（1 条，轮 2）+ `crates/aether-mcp/tests/wp_s10_mcp_decompile.rs`（2 条，轮 2：`mcp_decompile_reports_lossy`、`mcp_decompile_duplicate_params_is_refused`）。 |

## 2. 完成判据自检

| # | 判据 | 实测 | 命令 / 证据 | 结论 |
|---|---|---|---|---|
| 1 | `decompile_reports_lossy_with_error` 绿 | s01b 轴 source 123,344.080 → reconstructed 183,732.390 mm³，误差 +60,388.310 mm³（+48.9592%）→ `lossy:true`（阈值 0.1） | `cargo test -j 1 -p aether-decompiler`（6 passed） | 通过 |
| 2 | `duplicate_param_name_is_error` 绿 | 构造冲突 → `Err(DuplicateParameter{name:"hole_diam_1", occurrences:2})`；真实 bracket 复算同样 Err；拒绝时重算 0 次 | 同上 | 通过 |
| 3 | 两条都有 proven-red | 基线行为复现 exit 0（+48.9592% 无 lossy；hole_diam_1×2 静默覆盖 +32.48%）+ 基线判据测试 exit 101（E0432/E0425）；轮 2 追加 2 条 proven-red（见 §3） | `proven_red.json` 及各日志 | 通过 |
| 4 | `cargo test -j 1 -p aether-decompiler` 全绿、既有测试一个不少 | 6 passed / 0 failed（既有 1 条保留 + 新增 5 条） | `after_fix_decompiler_tests.txt`、`after_test_list_decompiler.txt` | 通过 |
| 5 | **MCP 层判据** `mcp_decompile_reports_lossy` 绿（Lead 追加） | 返回体 `lossy:true, degraded:true`，`volume_error_mm3=60388.3102750964`、`volume_error_percent=48.95922892482652`，reconstructed `183732.38983120714` vs source `123344.07955611074`；bracket → `status:"unsupported"`、reason 含 `hole_diam_1`、无 dsl/lossy | `cargo test -j 1 -p aether-mcp`（30 passed） | 通过 |
| 6 | 确定性（Lead 追加） | 同一输入 3 次 DSL 逐字节相同；重名后重建体积稳定 718,036.466879 mm³ | `after_fix_determinism_output.txt` | 通过 |
| 7 | fmt / clippy 保持绿 | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 1 -p aether-decompiler -p aether-mcp --all-targets -- -D warnings` exit 0 | `after_fix_fmt_check.txt`、`after_fix_clippy.txt` | 通过（Lead 全量门仍需自跑） |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 commit：`0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（`0f8e5cc`）；复现环境 `.worktrees/WP-S10-baseline`（detached，产品代码未改，只加新测试与 test-only `aether-lang` dev-dep）。
修复 commit：轮 1 = `76e5ea7d61d715dbba57c16764a77535131344e1`；轮 2 = `7ddc171f3832c6f2b474c0aaa3be8ae69f6be7b2`（`7ddc171`）。

1) **轮 1 行为缺陷**（诊断测试在未修复代码上 PASS = 缺陷存在）：`cargo test -j 1 -p aether-decompiler --test wp_s10_repro_diagnostic -- --nocapture` → exit 0。(a) 轴 s01b：123,344.080 → 183,732.390 mm³（+60,388.310 / +48.9592%），旧 API 只返回 String、无 lossy/误差字段；(b) bracket 参数 `hole_diam_1` 声明 2 次，静默覆盖后重建 722,196.905（另一进程 718,036.467）vs 545,147.350 mm³（+32.48%/+31.71%），无任何错误。
2) **轮 1 判据测试在基线为红**：`cargo test -j 1 -p aether-decompiler --test wp_s10_decompile_honesty` → exit 101，E0432 `could not find 'honesty'` + E0425 `cannot find function 'try_generate_aether_dsl'`。
3) **轮 2 MCP 层判据在基线为红**：`cargo test -j 1 -p aether-mcp --test wp_s10_mcp_decompile -- --nocapture` → exit **101**，`mcp_decompile_reports_lossy` 断言 `result["lossy"] == true` 失败（基线结果根本没有 `lossy` 字段，text 仍是 “Recognised 2 feature(s) … emitted .aether DSL.”，而重建误差 +48.96%）；`mcp_decompile_duplicate_params_is_refused` 也失败（基线 has support:true + 重名 DSL）。
4) **轮 2 确定性在基线为红**：`cargo test -j 1 -p aether-decompiler --test wp_s10_determinism` → exit **101**，同一进程两次识别同一 bracket 快照生成不同 DSL 字节（`hole_diam_1` 的赢家与 drill_hole 顺序随 HashMap 迭代序变化），byte-identical 断言失败。
原始日志：`proven_red_behavior_output.txt`、`proven_red_criterion_compile_output.txt`、`proven_red_mcp_output.txt`、`proven_red_determinism_output.txt`；复现源码 `proven_red_source.rs`；结构化记录 `proven_red.json`。

## 4. 影响面

- 轮 1 文件：`crates/aether-decompiler/src/honesty.rs`（新）、`src/codegen.rs`、`src/lib.rs`、`Cargo.toml`（test-only `aether-lang` dev-dep）、`tests/wp_s10_decompile_honesty.rs`（新）、`Cargo.lock`（+1 行依赖解析，Lead 已批）。
- 轮 2 文件：`crates/aether-decompiler/src/aag.rs`、`src/recognizer.rs`（确定性排序）、`tests/wp_s10_determinism.rs`（新）；`crates/aether-mcp/src/tools.rs`（**只动 `aether_decompile_step_to_dsl` 一个 arm + 其 decompiler import**，其它工具零改动）、`crates/aether-mcp/tests/wp_s10_mcp_decompile.rs`（新）。
- 既有测试：未删、未改、未跳过。decompiler 基线 1 条 → 6 条（只增不减）；mcp 基线 28 条 → 30 条（只增不减）。
- 契约：未触碰（`aether-contracts`、`T15.0b_contract.md` 未改）；kernel/lang/app 未改（MCP 只改一个函数 + import）。
- 与并行包冲突面：`tools.rs` 仅 `aether_decompile_step_to_dsl` arm 与文件顶部 decompiler import 两处 hunk，rollback 夹取的改动在另一 arm（相隔 ~1000 行），合并可自动解。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **重建精度本身仍未提升**（A09 口径 partial，`not_covered = 1`）：+48.96% 的重建误差仍在，只是被如实标注；AAG 识别精度改进不在本 WP 判据内。
2. **确定性排序是“稳定”而非“更准”**：bracket 重名覆盖后的体积钉死在 718,036.466879 mm³（+31.7142%）只是把原本随机的错值固定下来；真正的修复（不产生冲突参数名或正确识别型腔/台阶）属识别精度工作，建议另立 WP。
3. **MCP 行为变化需 Lead 知会下游**：`aether_decompile_step_to_dsl` 对含重名参数族的零件从“返回 DSL（成功）”变成 `status:"unsupported"`；这是 WP 要求的诚实化，但可能影响任何依赖旧成功语义的 Gate-S 用例/文档，需要 Lead 在 Gate-S 里确认 lie_count 只降不升。
4. **尚未做的独立复核**：按 V3 §8 需由无历史记忆的审查代理做“回滚 hunk 看测试是否变红”的破坏性验证；本报告只提供可复现命令与日志。
