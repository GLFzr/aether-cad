# WP-S10 报告 — 反编译 lossy 诚实（register A09）

> **报数三件套（统计对象：register A09 在本 WP 中分解出的 5 个可判据动作 + 1 个超出范围项）**：
> `fixed = 5`（lossy 标注 / 重名参数 Err / MCP 产品接线 / 确定性输出 / pocket 生成器可求值）· `resolved = 5` · `not_covered = 1`（重建精度本身，A09 coverage 仍为 partial）。
> 基线 `0f8e5cc`；合树 `f5fe4b3`（master）→ `1c1e1f0`（merge，**不含** WP-S10）；修复 commits：轮 1 `76e5ea7`、轮 2 `7ddc171`、轮 3（本报告，审查 follow-up + 合树修复）`893dee6`。
> 写域：轮 1 `crates/aether-decompiler/**` + 新测试 + evidence（Cargo.lock 一行 test-only 边，Lead 已批）；轮 2 按 Lead 裁决扩写 `crates/aether-mcp/src/tools.rs` 的**一个**工具函数 + 新测试 + `aag.rs/recognizer.rs` 确定性排序；轮 3 为审查 follow-up：`codegen.rs`、`honesty.rs`、测试、ledger、evidence（未新增写域）。

## 1. 做了什么（逐条对应 V3 §4.2 WP-S10 动作 + Lead 裁决 + 审查 follow-up）

| 动作 | 实现 |
|---|---|
| 重建误差 >0.1% → 标 `lossy:true` + 实际误差（mm³/%） | `honesty.rs`：阈值 0.1%，`assess_reconstruction` 报有符号 mm³/%；`decompile_snapshot_verified` 由调用方注入真实重算。MCP 的 `aether_decompile_step_to_dsl` 用私有 `WorkspaceKernel`+`IncrementalDagEvaluator` 真重算后返回 `lossy/degraded/degraded_reason/volume_error_mm3/volume_error_percent/absolute.../source+reconstructed/threshold`。 |
| 重名参数 → `Err`（含参数名） | `codegen::try_generate_module` 基于生成参数名向量检测冲突 → `DecompileError::DuplicateParameter{name,occurrences}`；`decompile_snapshot` 在重算前传播；MCP 映射为 `tool_unsupported`（reason 含 `hole_diam_1`，无 dsl/lossy）。 |
| 不破坏正常路径 | 盒件精确重建 `lossy:false` 误差 0.000000%；合法参数成功；无 pocket 模型旧 API 字节不变。 |
| Lead 追加：产品接线 | 见上 MCP 行；只改 `tools.rs` 一个 arm + 顶部 import，其它 23 个工具零改动。 |
| Lead 追加：确定性 | `recognizer` 按 `sorted_face_ids()` 遍历 fillet/base/pocket、`inner_cyls` 排序、counterbore 共享台阶候选排序；`aag::from_exact_step_solid` 排序 key；`active_arcs` 按 `(edge_id, neighbor_face_id)` 排序；同输入 3 次 DSL 逐字节相同。 |
| **合树修复（轮 3，根因非测试期望）** | 合入 WP-S3 后精确布尔边标签正确 → 轴 keyway / bracket 型腔被识别为 `RectangularPocket`；旧 `codegen` 发射 `\|> pocket(...)`，而 `aether-lang` 明确不支持该操作 → 整份 DSL 不可求值（合树红：`Unverifiable { pocket }`）。修法：**生成器支持**——先 `let pocket_tool_N = extrude(...)`（跨 pocket bbox，z 向长度即切深），主链 `\|> boolean_subtract(tool = pocket_tool_N)`；退化零体积 pocket 为 no-op。这是能力修复，不是改期望值。 |
| 审查 P3（低危） | `assess_reconstruction` 改为 `Result`：source 非有限或 ≤0、reconstructed 非有限或 <0 → `Unverifiable`（不可判定，绝不当 exact）；可判定的 reconstructed=0 → `lossy`（−100%）。`decompile_snapshot_verified` 传播拒绝；MCP 映射 `unsupported`。 |
| 审查 P4（低危） | 删除“调用方无法绕过”的过度声明，改为准确表述：本库层不能强制真实测量，产品 MCP 路径负责重算。 |
| 账目 | `docs/evidence/baseline_changes/ledger.jsonl` 追加 3 行（s01b 体积、bracket pin、MCP percent），why 写明“WP-S3 凸性修复改变 decompiler 输入快照 → pocket 被识别 → 支持的 subtract 发射”，附因果证据路径。 |

## 2. 完成判据自检

| # | 判据 | 实测 | 命令 / 证据 | 结论 |
|---|---|---|---|---|
| 1 | `decompile_reports_lossy_with_error` | 合树内核：source 123,344.080 → reconstructed 183,092.390 mm³，误差 +59,748.310 mm³（+48.4404%）→ `lossy:true` | `cargo test -j 1 -p aether-decompiler`（8 passed） | 通过 |
| 2 | `duplicate_param_name_is_error` | 合成冲突 → `Err(DuplicateParameter{name:"hole_diam_1", occurrences:2})`；bracket 复算同样 Err；拒绝时重算 0 次 | 同上 | 通过 |
| 3 | `mcp_decompile_reports_lossy` | payload `lossy=true, degraded=true`，`volume_error_mm3=59748.3102750964`、`volume_error_percent=48.44035521617084`、reconstructed `183092.38983120714` vs source `123344.07955611074`；bracket → `status:"unsupported"`、reason 含 `hole_diam_1`、无 dsl/lossy | `cargo test -j 1 -p aether-mcp`（30 passed） | 通过 |
| 4 | 确定性 | 3 次逐字节相同；bracket 重名覆盖重建稳定 694,036.466879 mm³（+27.3117%） | `after_fix_determinism_output.txt` | 通过 |
| 5 | **合树判据（轮 3 根因修复）**：pocket 必须可求值 | `pocket_features_emit_supported_dsl`：pocket 件 DSL 含 `boolean_subtract(tool = pocket_tool_1)`、不含 `\|> pocket(`，重算得到真实体积（s01_shaft 182,974.845 mm³ / +49.0818%，lossy） | `after_fix_honesty_output.txt` | 通过 |
| 6 | **审查 P3 边界**：不可判定 ≠ exact | source=0/NaN、reconstructed=NaN/inf/负 → 全部 `Unverifiable`；reconstructed=0 → lossy(−100%)；volume=0 快照经产品入口 → `Unverifiable` | `undecidable_source_or_reconstruction_is_not_reported_as_exact` | 通过 |
| 7 | 既有测试一个不少、套件全绿 | decompiler 1（基线）→ 8（+7）；mcp 28（基线）→ 30（+2）；0 failed | `after_test_list_decompiler.txt`、`after_test_list_mcp.txt` | 通过 |
| 8 | 交叉套件 | `cargo test -j 1 -p aether-app`：14 个目标共 51 passed / 0 failed（含 `gold_08_step_dumb_solid_aag_decompile_and_recompile`） | `after_fix_app_tests.txt` | 通过 |
| 9 | fmt / clippy | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 1 -p aether-decompiler -p aether-mcp --all-targets -- -D warnings` exit 0 | `after_fix_fmt_check.txt`、`after_fix_clippy.txt` | 通过 |

## 3. proven-red（commit / 用例 / 修复前输出摘要）

基线 commit `0f8e5ccdecff03f51742d91dc9ffdd4d13b8ea69`（轮 1/2 证据）：
1) **轮 1 行为**（诊断测试在未修复代码上 PASS = 缺陷存在）：`cargo test -j 1 -p aether-decompiler --test wp_s10_repro_diagnostic -- --nocapture` exit 0；s01b 123,344.080→183,732.390 mm³（+48.9592%）旧 API 无 lossy/误差字段；bracket `hole_diam_1` 声明 2 次、静默重建 722,196.905/718,036.467 vs 545,147.350 mm³，无报错。
2) **轮 1 判据测试基线红**：`wp_s10_decompile_honesty` exit 101（E0432 无 `honesty`、E0425 无 `try_generate_aether_dsl`）。
3) **轮 2 MCP 判据基线红**：`wp_s10_mcp_decompile` exit 101（基线结果无 `lossy` 字段、+48.96% 仍报“Recognised … emitted DSL”）。
4) **轮 2 确定性基线红**：`wp_s10_determinism` exit 101（同进程两次识别同一快照生成不同 DSL 字节）。
5) **轮 3 合树红（Lead 实测 + 本代理复现）**：合并 master `f5fe4b3` 后（merge commit `1c1e1f0`，产品代码尚未修）运行 `cargo test -j 1 -p aether-decompiler -p aether-mcp` → exit **101**，`decompile_reports_lossy_with_error` FAILED：`Unverifiable { reason: "decompiled DSL does not evaluate: Unsupported AetherScript pipeline operation 'pocket'" }`。日志 `merged_tree_proven_red_output.txt`；诊断 `merged_tree_diagnosis_before_fix.txt`（3 特征含 RectangularPocket + 不可求值 DSL）与 `merged_tree_diagnosis_after_fix.txt`（支持的 subtract DSL + 183,092.389831 mm³）。修复后同一命令 exit 0（8 + 30 passed）。
6) **审查 P3**：pre-fix `honesty.rs:101-110` 对 `|source|<=EPSILON`（含 source=0/NaN）强制 `volume_error_percent=0.0` 只查有限性 → `lossy=false`（假 exact）；现由 `undecidable_source_or_reconstruction_is_not_reported_as_exact` 钉住 `Unverifiable`。
7) 独立审查报告原件：`REVIEW.md`（审查方交付，判定“有条件可信，0 阻塞”；本报告据此完成 P3/P4/P6）。

## 4. 影响面

- 轮 1：`crates/aether-decompiler/src/honesty.rs`（新）、`codegen.rs`、`lib.rs`、`Cargo.toml`（test-only `aether-lang` dev-dep）、`tests/wp_s10_decompile_honesty.rs`、`Cargo.lock`（+1 行）。
- 轮 2：`crates/aether-decompiler/src/{aag,recognizer}.rs`、`tests/wp_s10_determinism.rs`；`crates/aether-mcp/src/tools.rs`（**仅** `aether_decompile_step_to_dsl` arm + import）、`crates/aether-mcp/tests/wp_s10_mcp_decompile.rs`。
- 轮 3：`crates/aether-decompiler/src/codegen.rs`（pocket 生成）、`honesty.rs`（fail-closed Result + 文档）、两个测试文件的合并内核 pin 与新增回归/边界测试、`docs/evidence/baseline_changes/ledger.jsonl`（+3 行）、evidence 全套。
- 既有测试：未删、未改、未跳过（decompiler 1→8、mcp 28→30、app 51 passed 全绿；日志 `after_test_list_*.txt`）。
- 契约/内核/求值器：未改；合并 master 带来的内核修复属他 WP（WP-S3），本 WP 只消费其输出。
- 同时合入 master `f5fe4b3`（merge commit `1c1e1f0`），解决交互后两套判据在合并树复绿。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **重建精度本身未提升**（`not_covered = 1`，A09 coverage 仍 partial）：s01b 仍 +48.44%、bracket 仍 +27.31%；本 WP 只保证“误差被真实测量并标注 lossy / 拒绝重名”，不提升 AAG 识别精度。
2. **基座 box 的 0-based 放置限制（新发现，非本 WP 判据）**：decompiler 生成的 base box 从原点开始，而 pocket bbox 用零件实际坐标，导致 s01b 的 keyway 工具只与重建实体重叠 640/1280 mm³。体积差已被 lossy 如实计入；修复属“重建精度/坐标系”工作，建议另立 WP。
3. **occt 运行时语义未测**：本分支只做默认构建全绿；`--features occt` 的 `AutoKernel` 重算未运行（合并前审查的编译检查通过）。
4. **Gate-S 记账（Lead 侧）**：MCP 对重名件由“成功”变 `unsupported`，冻结用例 `C-AUDIT-A09-decompile` 的裁决会变化（审查 §④-P2），需在 Gate-S 台账确认 `lie_count` 只降不升，并按“诚实 lossy”口径补录 WP-S10 用例。
5. **未做**：审查 P7/P8 建议的跨进程字节比对与更多模型的重复运行回归、MCP `lossy:false` 精确件的 MCP 级测试（低危，未在裁决范围）。
