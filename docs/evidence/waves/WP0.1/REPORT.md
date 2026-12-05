# WP0.1 报告 — 契约勘误 v3（D7.7 修订 / D10 澄清 / 新增 D17）

- **分支**：`task/WP0.1`（基线 `0f8e5cc`，master；**commit 1** `7c222b7` 契约 v3，**commit 2** 审查反馈修复，见 §1.2）
- **日期**：2026-12-06
- **性质**：契约文档包。只动 `docs/evidence/T15.0b_contract.md`、`crates/aether-contracts/**`、`docs/evidence/waves/WP0.1/**`；**0 行产品代码改动**。
- **交付物**：
  1. `docs/evidence/T15.0b_contract.md` §「Contract v3」（相对基线 **+118 / −0 行**，D1–D16 正文未动）
  2. `crates/aether-contracts/src/contract_v3.rs`（640 行：契约的可执行形式）
  3. `crates/aether-contracts/tests/contract_v3.rs`（592 行，**13 个**验证测试）
  4. `crates/aether-contracts/src/lib.rs`（+12 / −0 行：模块声明 + 再导出）
  5. `docs/evidence/waves/WP0.1/{REPORT.md, clause_to_test.md, 4×mutation*.log, test_run.log, workspace_check.log, ...}`（本报告 + 证据）

## 1. 做了什么（逐条对应 `NEXT_ROUND_PLAN_V3.md` §4.1 WP0.1 的动作）

| # | 动作 | 落点 | 证据 |
|---|---|---|---|
| ① | **D7.7 修订**：`EdgeParallel` 对非直线边返 `Ok(false)`、零长度边仍 `Err` | 契约 `### D7.7（v3 修订）`（三行判定表 + 双向容差 + 3 个测试名）；可执行形式 `contract_v3::edge_parallel::{EdgeStraightness, EdgeParallelContractError, evaluate_edge_parallel}` | 3 个测试 PASS（`docs/evidence/waves/WP0.1/test_run.log`） |
| ② | **D10 澄清**：`AutoKernel` 只读诊断访问器 | 契约 `### D10（v3 澄清）`（访问器签名/返回类型表 + 四条不变式 + 2 个测试名）；可执行形式 `contract_v3::diagnostics::KernelReadOnlyDiagnostics`（`fallbacks` / `backend_of` / `with_analytic_solid`） | 2 个测试 PASS |
| ③ | **新增 D17 表示诚实** | 契约 `### D17（新增）`（五字段 + 五条语义 + 8 个测试名）；可执行形式 `contract_v3::honesty::{RepresentationHonesty, RepresentationKind, AccuracyContract, AccuracyUnit, AccuracyKind, StepSchema, HonestyViolation, step_file_schema, REPRESENTATION_HONESTY_FIELDS, SNAPSHOT_HONESTY_FIELD}` | 8 个测试 PASS |
| ④ | **v3 段落格式**：版本号、日期、变更理由、对应测试名 | §「Contract v3」头部块（性质/依据/机器可检形式/变更理由/条款汇总表）+ 每节「验证测试」表；文件头追加一行 `v2 → v3 的改动` | `docs/evidence/waves/WP0.1/v3_anchors.txt` |

**关键设计决定（供 Lead 复核）**

1. **D7.7 写成可执行判定表**：`evaluate_edge_parallel(类, 无向夹角, 容差)` 把 "直线→按容差 / 非直线→`Ok(false)` / 退化→`Err`" 冻结成一个函数，两后端（WP-K1）接同一张表，避免各写一份语义后又分叉。
2. **D10 用 trait 冻结签名**：关联类型 `Backend` / `FallbackRecord` / `AnalyticSolid` 让 `aether-contracts` 不反向依赖 kernel；`with_analytic_solid` 取 `impl FnOnce(&Solid) -> R`，返回类型与借用无生命周期关联 → 引用无法逃逸，"只读访问器变两套真相"的风险（FEASIBILITY_AUDIT §C5）在类型层被掐掉。
3. **D17 低侵入落地**：只新增独立类型，**不**给 `ConstructiveStepSnapshot` 加字段（该结构有 8 处构造字面量，其中 7 处在别的 crate，本 WP write scope 不允许改）。接入点已冻结：`#[serde(default)] pub representation_honesty: Option<RepresentationHonesty>`（常量 `SNAPSHOT_HONESTY_FIELD`），交 WP-S2 / WP-S12 / WP0.3 接入。
4. **只增不改**：D1–D16 正文 0 改动；D7.7 的冲突只在 v3 段**点名替代**其 `EdgeParallel` 一半，`NormalParallel` 一半明确保留（曲面法向仍 `Err`）。

### 1.2 审查反馈修复（commit 2，独立审查 `docs/evidence/waves/WP0.1/REVIEW.md` 的 4 条低危缺陷）

| # | 反馈 | 修法 | 落点 / 测试 |
|---|---|---|---|
| 1 | 契约 L316 附近"五条通道"与实际列出的 6 项不符 | 统一改为**六条解析专属通道**（IGES / HLR / 剖面 / 连续性 / 曲率 / SDF），并注明与 V3 §4.3 WP-K5 的 **6 通道** / `six_channels_available_in_occt_mode` 一致；`contract_v3.rs` 的 trait 文档同步改为 six | `T15.0b_contract.md` L316/L342 区段；`contract_v3.rs` diagnostics 模块文档 |
| 2 | `clause_to_test.md` §4 把 3 个 plan 中不存在的测试名当成"已登记" | 改为 plan §4 **真实存在**的名字（`edge_parallel_matches_analytic_backend`、`degenerate_edge_still_errs`、`six_channels_available_in_occt_mode`、`default_build_manifold_step_for_fillet`、`baseline_changes_ledger_complete`、`fillet_fallback_reports_actual_radius`、`faceted_step_marks_degraded`、`bundle_reports_schema`），每条标 **未创建（由后续 WP 提供）**；把 `occt_mode_analytic_handle_exposes_brep_and_iges` 等 3 个 **仅见于 FEASIBILITY_AUDIT §C5 的审计建议名**单列为"未收录、不得当作已登记" | `clause_to_test.md` §4；契约 D10 "实现现状"段的验收名措辞同步修正 |
| 3 | `Percent` 未校验 `0..=100` | `validate()` 增加 Percent 上界校验：`> 100` → 新违约 `AccuracyPercentOutOfRange`（负值/非有限仍归 `AccuracyValueOutOfRange`）；契约规则 3 写明 Percent `0..=100`、Millimeter 无上限 | 新测试 `accuracy_percent_is_bounded_to_0_100` |
| 4 | 内存结果 `schema=None` 未被强制 | 新增 `RepresentationHonesty::validate_in_memory()`：无文件结果必须 `schema == None`，声称 schema 一律 `SchemaClaimedWithoutFile`（**degraded 取什么值都不例外**，比"degraded=false 时不得声称"更严格且自洽）；契约规则 4 拆成"文件半边 `validate_schema_against_step` / 内存半边 `validate_in_memory`"两种形态 | 新测试 `in_memory_result_must_not_claim_a_schema` |

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

判据来源：任务书「完成判据」4 条 + `NEXT_ROUND_PLAN_V3.md` §4.1 WP0.1 行 + 审查反馈 4 条。

| # | 判据 | 实测值 | 命令 / 证据 | 结论 |
|---|---|---|---|---|
| 1 | `T15.0b_contract.md` 有 v3 段落，三条款齐全（D7.7 修订 + D10 澄清 + D17） | `## Contract v3` @L273；`### D7.7（v3 修订）` @L286；`### D10（v3 澄清）` @L314；`### D17（新增）` @L344 | `grep -n "^## Contract v3\|^### D" docs/evidence/T15.0b_contract.md` → `v3_anchors.txt` | **通过** |
| 2 | 每条条款都列出对应测试名，且测试存在、能编译通过（`cargo test -j 1 -p aether-contracts` 绿） | 条款表共列 **13** 个测试名，全部存在于 `tests/contract_v3.rs`；**13 passed / 0 failed**（lib 0 + contract_v3 13 + doctests 0） | `cargo test -j 1 -p aether-contracts` → `test_run.log`；条款→测试全表见 `clause_to_test.md` | **通过** |
| 3 | 既有 D1–D16 条款语义未被改动（只增不删） | `docs/evidence/T15.0b_contract.md`：**+118 / −0**；`crates/aether-contracts/src/lib.rs`：**+12 / −0**；D1–D16 正文一字未动 | `git diff --numstat master...0f8e5cc` 基线口径见 `diff_numstat.txt`；全部为 `+` 行 | **通过** |
| 4 | `cargo check -j 1 --workspace` 通过（证明未破坏其它 crate） | `Finished dev profile ... in 3.25s`，`EXIT=0`（commit 2 后重跑；cargo 重检了受影响的 `aether-contracts` 及其依赖者 `aether-app` / `aether-kernel-occt`，其余 crate 命中缓存未变） | `cargo check -j 1 --workspace` → `workspace_check.log` | **通过** |
| 5 | 红线：不改产品代码 / 不放宽既有断言 / 不碰 `tools/gate_s/**` 与 `docs/evidence/waves/W0/**` | 改动只落在 2 个 tracked 文件（均为纯追加）+ 2 个 contracts 新文件 + 本 waves 目录；`aether-kernel*` / `aether-lang` / `aether-app` / `aether-mcp` / `aether-assembly` / `aether-render` 等**零改动** | `git status --short` → `changed_files.txt`（scope 过滤行输出 `(none)`） | **通过** |
| 6 | **审查反馈 4 条全部修复**（`REVIEW.md` 低危缺陷） | 六通道措辞、clause_to_test 真实测试名、Percent `0..=100` 校验、内存 schema 强制，均有代码/文档落点与测试 | 见 §1.2；新测试 2 个（13 = 11 + 2） | **通过** |
| 7 | 红线段：3 次修不过即停手 | 本 WP 未触发（首次实现后 1 个测试计数断言写错，1 次修正转绿；审查反馈 4 条一次修完） | — | 未触发 |

**附加自检**：`cargo fmt -p aether-contracts -- --check` → `EXIT=0`；`cargo clippy -j 1 -p aether-contracts --all-targets -- -D warnings` → `EXIT=0`（本 crate 自身质量门，Lead 的全 workspace 门未由本代理运行）。

## 3. proven-red

**不适用**（本 WP 是契约文档包，不是缺陷修复）：交付物是"契约条款 + 可执行形式 + 新增验证测试"，不存在"修复前该用例是红的"的对象——13 个测试全部是本次**新增**的契约冻结测试，不是对既有 bug 的负向对照。任务书明确"proven-red 不适用（契约文档包）"，Lead 已书面追认以**对抗性变异证据**替代（`docs/evidence/waves/LEAD_DECISIONS.md` D-008）。

**替代证据（证明测试不是恒真）**：对 4 条新校验各做一次变异（改 `contract_v3.rs` → 跑测试 → 按 sha256 还原 → 复绿），全部记录在 `mutation_check.log` 与逐次日志：

| 变异 | 期望变红 | 实测 | 日志 |
|---|---|---|---|
| D7.7：`NonStraight` 分支 `Ok(false)` → `Err` | `edge_parallel_curved_edge_is_false_not_error` | FAILED. 12 passed / 1 failed | `mutation1.log` |
| D17 规则 1：删掉 "degraded 必须有原因" 校验 | `representation_honesty_requires_reason_when_degraded` | FAILED. 12 passed / 1 failed | `mutation2.log` |
| D17 规则 3：删掉 Percent `> 100` 上界校验（**审查反馈 3 新增**） | `accuracy_percent_is_bounded_to_0_100` | FAILED. 12 passed / 1 failed | `mutation3.log` |
| D17 规则 4：删掉 `validate_in_memory` 的 schema 检查（**审查反馈 4 新增**） | `in_memory_result_must_not_claim_a_schema` | FAILED. 12 passed / 1 failed | `mutation4.log` |

四次变异后源文件 sha256 均与原始一致（`RESTORE=OK`，`orig=restored=50e835e2…`），随后重跑 **13/13 绿**。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

| 文件 | 变更 | 说明 |
|---|---|---|
| `docs/evidence/T15.0b_contract.md` | **+118 / −0**（相对基线） | 追加 §「Contract v3」（三条款 + 汇总表 + 测试表）+ 文件头一行 `v2 → v3 的改动`。D1–D16 正文一字未动。 |
| `crates/aether-contracts/src/lib.rs` | **+12 / −0** | `pub mod contract_v3;` + 再导出（纯追加）。 |
| `crates/aether-contracts/src/contract_v3.rs` | 新文件（640 行） | 契约可执行形式：D7.7 判定函数、D10 trait、D17 类型与校验（含 Percent 上界、`validate_in_memory`）、`StepSchema`/`FILE_SCHEMA` 扫描。 |
| `crates/aether-contracts/tests/contract_v3.rs` | 新文件（592 行） | 13 个验证测试（3 + 2 + 8）。 |
| `docs/evidence/waves/WP0.1/*` | 新/更新 | 本报告 + `clause_to_test.md` + 证据日志（含 4 份变异日志）。 |

- **既有测试**：0 修改、0 删除、0 skip/ignore（`aether-contracts` 原为 0 个测试，本次纯新增）。
- **既有断言**：0 放宽。**已知一处"既有测试与新契约冲突"**（不是本 WP 能改的）：`crates/aether-kernel-occt/tests/selector.rs::edge_parallel_on_a_circular_edge_is_an_error_not_false` 钉的是 v2 语义，与 v3 D7.7 冲突；翻转它属 WP-K1，须按 §5.2 写 `case_change_record`（见 §5）。
- **契约语义**：D1–D16 未改；D7.7 的 `EdgeParallel` 一半由 v3 段明确替代（documented supersede），`NormalParallel` 一半不变。
- **产品代码**：0 改动（`crates/aether-kernel*`、`aether-lang`、`aether-app`、`aether-mcp`、`aether-assembly`、`aether-render`、`aether-decompiler`、`aether-math` 全未动）。
- **跨 crate 编译**：`cargo check -j 1 --workspace` EXIT=0（§2 #4）。
- 注：审查报告 `docs/evidence/waves/WP0.1/REVIEW.md` 由独立审查代理 `rev-01` 写入本工作树，**不属本 WP 的 commit**（本代理未 `git add` 它），由 Lead 决定是否随合并入仓。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **D7.7 实现对齐属 WP-K1**（任务书明确要求在此标注）：`crates/aether-kernel-occt/src/selector.rs` 仍按 v2 对曲线边返 `Err`，既有测试 `edge_parallel_on_a_circular_edge_is_an_error_not_false` 钉的是被 v3 取代的旧行为；解析后端目前用中点切向直接给布尔值。WP-K1 须：按 v3 判定表改写两后端、**翻转该既有测试**（既有断言变更 → REPORT §4 理由 + Gate-S `case_change_record`）、同步 selector 注释/错误文案中 6 处旧 D7.7 引用、新增 `edge_parallel_matches_analytic_backend` / `degenerate_edge_still_errs`。**本 WP 按红线段未改产品代码，测试写成契约层单测。**
2. **D10 的真实实现由 WP-K3 承接**（Lead 已在审查反馈中转派）：`impl KernelReadOnlyDiagnostics for AutoKernel`（含 `with_analytic_solid`）属 WP-K3；六通道接线属 WP-K5（plan §4.3 `six_channels_available_in_occt_mode`，**尚未创建**）。本 WP 的两个 D10 测试只冻结访问器签名与不变式规则（用参考模型验证），**不能**在真实 `AutoKernel` 违反不变式时变红；WP-K3 必须补真实负向测试后才能宣称 D10 落地（审查 K3）。
3. **D17 尚无消费者**：本 WP 按任务书"低侵入"只加独立类型；`ConstructiveStepSnapshot` 的 `representation_honesty` 字段与 STEP 导出的 `degraded`/`schema` 标注由 **WP-S2 / WP-S12 / WP0.3** 接入。在接入前 D17 只兑现"类型存在 + 规则可校验"，不是能力变更（审查 K5）。
4. **发现一处既有契约/实现分歧（未修，仅上报）**：D2 要求 `BackendKind`/`FallbackRecord` **定义在契约 crate**，实际定义在 `crates/aether-kernel/src/auto_kernel.rs`。D10 v3 的 trait 用关联类型绕开（避免重复定义），但分歧本身仍在。若 Lead 要纠正，是一次跨 crate 迁移（独立 WP；本 WP scope 不允许）。
5. **契约文档标题仍写 v2（有意）**：为满足"只增不删"，标题行与 `v1 → v2` 说明行未改，只在文件头追加 v2→v3 一行 + 文末 §「Contract v3」。若 Lead 希望标题改成 v3，需要一行文案授权。
6. **Gate-S**：本 WP 是契约包，不产生可执行能力变更，故**无 Gate-S 用例**、未触碰 `tools/gate_s/**`；`lie_count` 基线不受影响。**proven-red 的豁免与 write scope 扩张已由 Lead 书面追认**（`LEAD_DECISIONS.md` D-007/D-008）。
