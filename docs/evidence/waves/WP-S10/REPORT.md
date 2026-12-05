# WP-S10 报告 — 反编译 lossy 诚实（register A09）

> 报数三件套：`fixed = 2` / `resolved = 2` / `not_covered = 2`（not_covered 见 §5：① 重建精度本身；② 产品入口 aether-mcp 的接线）。
> 基线 `0f8e5cc`；分支 `task/WP-S10`；只改 `crates/aether-decompiler/**`、本 WP 新增测试、`docs/evidence/waves/WP-S10/**`（另有 Cargo.lock 一行测试依赖边，见 §4）。

## 1. 做了什么（逐条对应 V3 §4.2 WP-S10 动作）

| 动作 | 实现 |
|---|---|
| 重建误差 >0.1% → 结果标 `lossy:true` + 实际误差（mm³/%） | 新增 `crates/aether-decompiler/src/honesty.rs`：`LOSSY_VOLUME_ERROR_THRESHOLD_PERCENT = 0.1`；`Decompilation::assess_reconstruction(reconstructed_volume_mm3) -> ReconstructionAssessment`（source/reconstructed volume、`volume_error_mm3` 有符号、`volume_error_percent` 有符号、`absolute_volume_error_percent`、`lossy`、`threshold_percent`）；`decompile_snapshot_verified(part_name, snapshot, reconstruct)` 返回 `VerifiedDecompilation`（含 `lossy` 与真实误差）。重建由调用方注入（crate 不链接 DSL 求值器），无法在不真正重算体积的情况下得到 `lossy:false`；重算失败 → `Err(Unverifiable{reason})`，拒绝“无法度量却报精确”。 |
| 重名参数 → `Err`（错误信息含重名参数名） | `codegen::try_generate_module` / `try_generate_aether_dsl` 收集生成参数名并校验唯一性 → `DecompileError::DuplicateParameter { name, occurrences }`，消息含 `duplicate parameter name '<name>'` 并写明求值器会只保留最后一条声明。`honesty::decompile_snapshot` 在重算之前传播该错误（测试断言此时重建回调调用 0 次）。根因：`CircularHolePattern` 用 `pat_idx`、`ThroughHole/BlindHole` 用 `bore_idx`，两套独立计数器共享 `hole_diam_{n}` 命名空间，首个 pattern 与首个孔都生成 `hole_diam_1`；求值器 `env.insert` 静默覆盖。 |
| 不破坏正常路径 | 无重名参数的合法模型仍成功；精确重建（100×80×20 盒）→ `lossy:false`、误差 0.000000%、参数 `[base_length, base_width, base_height]`。既有 `generate_aether_dsl -> String` 行为逐字节保持不变（产品侧接线见 §5）。 |
| 测试 | 新增 `crates/aether-decompiler/tests/wp_s10_decompile_honesty.rs`（4 条）：`decompile_reports_lossy_with_error`、`duplicate_param_name_is_error`、`faithful_reconstruction_is_not_lossy`、`unverifiable_reconstruction_is_refused`。测试用 `docs/evidence/deep_test/models/` 的 s01b 轴 / s02b bracket 真实模型，并用 `aether-lang + HybridGeometryKernel` 真重算 DSL（不是假设体积）。 |

## 2. 完成判据自检

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `decompile_reports_lossy_with_error` 绿 | source 123,344.080 mm³ → reconstructed 183,732.390 mm³，误差 +60,388.310 mm³（+48.9592%）→ `lossy:true`，threshold 0.1%；与审计 N8 的 183,732.39 vs 123,344.08（+48.9%）逐位吻合 | `cargo test -j 1 -p aether-decompiler --test wp_s10_decompile_honesty decompile_reports_lossy_with_error -- --nocapture`（exit 0） | 通过 |
| 2 | `duplicate_param_name_is_error` 绿 | 构造 pattern+through-hole → `Err(DuplicateParameter{name:"hole_diam_1", occurrences:2})`；真实 bracket 快照复算同样 `Err`（名字含 `hole_diam`）；拒绝时重算回调 0 次 | `cargo test -j 1 -p aether-decompiler --test wp_s10_decompile_honesty duplicate_param_name_is_error`（exit 0） | 通过 |
| 3 | 两条都有 proven-red | 见 §3；基线行为复现 exit 0（诊断断言缺陷存在），基线判据测试 exit 101（E0432/E0425，API 不存在） | `docs/evidence/waves/WP-S10/proven_red_behavior_output.txt`、`proven_red_criterion_compile_output.txt` | 通过 |
| 4 | `cargo test -j 1 -p aether-decompiler` 全绿、既有测试一个不少 | 基线 1 条 → 修复后 5 条（既有 `codegen::tests::test_aag_decompile_flange_with_circular_holes` 保留且通过；新增 4 条），0 failed | `cargo test -j 1 -p aether-decompiler`（exit 0，见 `after_fix_crate_tests.txt`） | 通过 |
| 5 | 正常路径不回归 | 盒件 `lossy:false`、误差 0；合法参数成功 | 同判据 1 的测试文件（`faithful_reconstruction_is_not_lossy`） | 通过 |
| 6 | 静态门（自检） | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 1 -p aether-decompiler --all-targets -- -D warnings` exit 0 | 见 `after_fix_fmt_check.txt`、`after_fix_clippy.txt` | 通过（Lead 全量门仍需自跑） |

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

基线 commit：`0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（`0f8e5cc`）；修复 commit：`76e5ea7d61d715dbba57c16764a77535131344e1`（`76e5ea7`，分支 `task/WP-S10`）。复现环境 `.worktrees/WP-S10-baseline`（detached at 0f8e5cc，产品代码未改，只加新测试与 test-only `aether-lang` dev-dep）。

1) **行为缺陷复现**（诊断测试，在未修复代码上 PASS = 缺陷存在）：
   - 命令 `cargo test -j 1 -p aether-decompiler --test wp_s10_repro_diagnostic -- --nocapture`，exit **0**。
   - (a) 轴 s01b：`source volume = 123344.080 mm^3, reconstructed volume = 183732.390 mm^3, error = +60388.310 mm^3 (+48.9592%)`；旧结果面只有 `generate_aether_dsl -> String`，无 `lossy`/误差字段，MCP 侧文案仍是 “Recognised N feature(s) ... emitted .aether DSL” → +48.96% 错件被当成功。
   - (b) bracket s02b：9 条参数声明中 `hole_diam_1` 出现 **2 次**（`[("hole_diam_1", 2)]`），`generate_aether_dsl` 返回 Ok；求值器静默覆盖后重建 722,196.905（另一进程序 718,036.467）vs 真值 545,147.350 → +32.48%（+31.71%），全程无错误。
2) **判据测试在基线为红**：命令 `cargo test -j 1 -p aether-decompiler --test wp_s10_decompile_honesty`，exit **101**，`E0432 could not find 'honesty' in 'aether_decompiler'` + `E0425 cannot find function 'try_generate_aether_dsl'`（0 tests run）。
3) 原始日志与复现源码：`proven_red_behavior_output.txt`、`proven_red_criterion_compile_output.txt`、`proven_red_source.rs`；结构化记录 `proven_red.json`。

## 4. 影响面

- 改动文件：
  - `crates/aether-decompiler/src/honesty.rs`（新，约 230 行）
  - `crates/aether-decompiler/src/codegen.rs`（参数名收集 + 严格/宽松双入口；既有 `generate_aether_dsl` 输出逐字节不变）
  - `crates/aether-decompiler/src/lib.rs`（`pub mod honesty`）
  - `crates/aether-decompiler/Cargo.toml`（**test-only** dev-dependency `aether-lang`，使测试能真正重算 DSL；库本身不链接求值器）
  - `crates/aether-decompiler/tests/wp_s10_decompile_honesty.rs`（新，4 条）
  - `Cargo.lock`：+1 行（`aether-decompiler` 依赖列表新增 `aether-lang`，由 Cargo 自动生成；运行时无新增依赖）
  - `docs/evidence/waves/WP-S10/**`（proven_red.json + 8 份日志/源码）
- 既有测试：未删、未改、未跳过；既有 1 条单测保留且通过（`baseline_test_list.txt` → `after_test_list.txt` 只增不减）。
- 契约：未触碰（`aether-contracts`、`T15.0b_contract.md` 均未改）。
- 其他 crate：未改（kernel/lang/mcp/app 全部只读，仅测试链接）。
- 改动面之外的 `Cargo.lock` 一行属依赖解析的机械结果，已在 REPORT 与本行显式声明；如 Lead 要求零锁文件改动，可把 criterion 测试改为在 `crates/aether-app/tests/`（那里已有 lang 依赖）——但那会超出本 WP write scope，故未做。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **产品入口未接线（out of scope，需要后续 WP）**：`aether-mcp` 的 `aether_decompile_step_to_dsl` 仍调用旧 `generate_aether_dsl -> String`，因此**产品返回体**目前仍不会带 `lossy`/误差，也不会因重名参数报错。本次交付的是诚实化 API（`honesty::decompile_snapshot*` + `DecompilationError`）；接线需要改 `crates/aether-mcp/src/tools.rs`（1 处调用 + JSON 字段），不在本 WP 允许的写范围内。**请 Lead 决定是否追加接线 WP/由 Lead 合并时接。**
2. **重建精度本身未提升（A09 口径为 partial）**：本 WP 只做“诚实化”（标注 lossy / 拒绝重名），不修 AAG 识别精度（+48.96% 的重建误差仍在，只是被如实标注）。这与 register A09 的 coverage=partial 一致，不在本 WP 判据内。
3. **识别特征顺序不确定（风险提示，非本 WP 判据）**：`recognizer` 遍历 `HashMap`，同一模型两次进程生成的特征顺序不同，导致 (a) 反编译 DSL 的操作顺序不稳定、(b) bracket 静默覆盖后的错误体积在 +31.71%~+32.48% 间波动。重名参数本身稳定（恒 2 次）。建议后续给 recognizer 输出做确定性排序；本 WP 未改（超出写范围与判据）。
4. **尚未做的独立复核**：按 V3 §8 需由无历史记忆的审查代理做“回滚 hunk 看测试是否变红”的破坏性验证；本报告只提供自检与可复现命令。
