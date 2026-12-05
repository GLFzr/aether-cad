# WP-S2 报告 — 表示诚实（S05 / S06 / S09 / S10 / S16）

- 基线：`bd767e2abfed607135acb88d99cb68ec6b4c1922`（master，含 WP0.1 契约 v3 / WP-S1 / WP-S5 / WP0.2 baseline）
- 分支：`task/WP-S2`，worktree `G:/newcad/.worktrees/WP-S2`
- 提交：代码 `69a5eae5ad2a509f8931ce1c756f3cd406467bd2`；证据/文档 `c61c522`、`2d73d39`；**merge master(`5a64300`，含 WP-S3 凸性修复 + WP0.2 gate-s) → `135bcfa`**（零文件重叠、零冲突，见 §2 post-merge 复验）
- 报数（V3 §1 口径）：`fixed = 2`（S05、S06：说谎的通道被修掉，结果自述真实表示/半径/schema；剩下的能力差距已被如实标注）、`resolved = 5`（S05/S06 修好 + S09/S10/S16 显式拒绝）、`not_covered = 0`

## 1. 做了什么（逐条对应 V3 §4.2 WP-S2 的动作）

| # | 动作 | 落地 |
|---|---|---|
| 1 | **S05 圆角降级报真实半径** | 新增 `healing::apply_fillet_with_self_healing_report()` → `FilletReport{requested/actual/max_safe/applied/skipped/warning/honesty}`。`actual_radius_mm` **从产出的 B-Rep 上实测**（`BRepFace.cylinder_radius_mm` + `provenance_feature`），不是回显请求值；D17 `RepresentationHonesty` 五字段随结果带出：`representation = FACETED_BREP`（解析圆角是 2 弦面片逼近，不是真滚动球）、`degraded = true`、`degraded_reason` 同时写**实测半径**与**请求半径**与弦高界、`accuracy = APPROXIMATE(N mm)`、`schema = null`（内存结果）。旧的 `SelfHealingWarningContract.fallback_value_mm` 也改为实测半径，`reason` 与 D17 一致。 |
| 2 | **S09 凹边 no-op → Err** | 解析 bevel 引擎只切可证凸/可加工边。选择器命中 0 条边 → `Err`（D15.5）；命中但**没有一条可加工**（凹/反折、退化、近相切、边缺失）→ `Err` 逐条列 edge id + 原因 + `Suggestion`（指向 OCCT 后端或收窄选择器）。绝不返回 `Ok(base)` 静默 no-op。体积下界不变量留给 WP-S4（未越界）。 |
| 3 | **S16 `truncate(12)` → Err** | 删除 `touched_edges.truncate(12)`。`classify_bevel_edges()` 只分类不丢边；`> MAX_BEVEL_EDGES_PER_CALL(12)` → `Err` 列出「共 N 条 / 上限 12 / 本会被丢弃的边 id 列表 / 拆分建议」。fillet 与共用 builder 的 chamfer 都走这条门，静默丢弃在两条路径上都不再可能。 |
| 4 | **S10 假特征 → 显式 Err** | `evaluator.rs`：`route_tube_ybc` / `unfold_dxf` / `export_stp`（原来把输入体原样返回）与 `sheetmetal_flange`（原来是纯盒子）统一改为 `Err`，含 `NOT IMPLEMENTED by this kernel (register S10)`、该 op 实际缺什么、以及可行的替代路径。 |
| 5 | **S06 面片化必须标 degraded** | `step_io`：新增 `compile_brep_solid_to_stp_with_honesty() -> StepExport{text, honesty}` 与常量 `FACETED_EXPORT_DEGRADED_MARKER`。有精确 B-Rep → `MANIFOLD_SOLID_BREP` + `degraded=false` + `accuracy=EXACT`；无精确 B-Rep → 仍写真实 `FACETED_BREP`，同时 ①`FILE_DESCRIPTION` 带 `[DEGRADED: exact analytic B-Rep unavailable, FACETED_BREP approximation]`（只有文件可看的消费者也能看见）②D17 `degraded=true` + 阈值原因（哪几条面是曲面/不可合并、写了多少三角面片）③`schema` 由**实际产出的字节** `step_file_schema()` 反读，可用 `validate_schema_against_step()` 核验。 |
| 6 | **合法路径不回归** | 精确路径仍 `Ok` 且字段为精确表示（`ManifoldSolidBrep` / `degraded=false` / `EXACT` / `schema=AP242`，由 `faceted_step_marks_degraded` 的 control 段钉住）。`-p aether-kernel`、`-p aether-lang`、`-p aether-kernel --features occt` 全绿。 |

## 2. 完成判据自检

| 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|
| `fillet_fallback_reports_actual_radius` | PASSED；请求 60.000 → 实测 **48.013684**，D17 reason 同时含 `48.014` / `60.000`，`accuracy = APPROXIMATE 3.6548 mm`，`representation=FACETED_BREP`，`validate_in_memory=Ok` | `cargo test -j 1 -p aether-kernel --test wp_s2_representation_honesty` | 通过 |
| `concave_fillet_noop_is_error` | PASSED；L 形体 12 条 concave-tagged 边 → `Err`（含 concave/not a convex/Suggestion/OCCT/12 selected），基体体积不变 | `cargo test -j 1 -p aether-kernel --test wp_s2_honest_failures` | 通过 |
| `fake_feature_is_rejected` | PASSED；4 个 op 全部 `Err`（含 op 名 / NOT IMPLEMENTED / Suggestion）；真实特征 `chamfer(edges(convex))` 仍 Ok | `cargo test -j 1 -p aether-lang --test wp_s2_fake_features` | 通过 |
| `faceted_step_marks_degraded` | PASSED；FACETED_BREP 文件头含 DEGRADED，`degraded=true`、reason 含阈值原因、`schema=AP242` 经 `validate_schema_against_step` 核验；精确 control 仍 `MANIFOLD_SOLID_BREP`/`degraded=false`/`EXACT` | `cargo test -j 1 -p aether-kernel --test wp_s2_representation_honesty` | 通过 |
| `edge_truncation_is_error_or_complete`（S16） | PASSED；八角棱柱 24 条可加工边 → `Err`（含 S16 / 24 / 上限 12 / 会丢的 12 个 edge id / Suggestion） | `cargo test -j 1 -p aether-kernel --test wp_s2_honest_failures` | 通过 |
| 附加：`faceted_export_file_declares_degraded` | PASSED；基线段运行期红→绿（见 §3） | 同上 | 通过 |
| `cargo test -j 1 -p aether-kernel` | **59 passed / 0 failed**（12 个二进制，含 5 条新增；无删除/ignore/放宽） | 同左 | 通过 |
| `cargo test -j 1 -p aether-lang` | **12 passed / 0 failed**（3 个二进制，含 1 条新增） | 同左 | 通过 |
| `cargo test -j 1 -p aether-kernel --features occt` | **74 passed / 0 failed**（13 个二进制；`auto_kernel` 路由矩阵全绿，含钉 `fallback_value_mm≈48.02` 的 `fillet_falls_back_to_analytic_self_healing_when_occt_errors`） | 同左 | 通过 |
| 下游 crate 无回归（主动加固） | `cargo test -j 1 -p aether-app -p aether-mcp -p aether-assembly -p aether-decompiler` → **108 passed / 0 failed** | 同左 | 通过 |
| 全 workspace 可编译 | `cargo test -j 1 --workspace --no-run` exit 0（所有 target 编译通过） | 同左 | 通过 |
| 格式 / 静态 | `cargo fmt -p aether-kernel -p aether-lang -- --check` exit 0；`cargo clippy -j 1 -p aether-kernel -p aether-lang --all-targets -- -D warnings` exit 0 | 同左 | 通过 |

**post-merge 复验**（`git merge master` → `135bcfa`；master 已含 WP-S3 凸性修复，会改变凸/凹标签，直接关系本 WP 的 bevel 分类，因此必须复验）：

| 判据 | 实测值 | 日志 |
|---|---|---|
| 5 条验收测试在合并树上 | wp_s2_honest_failures 3 + wp_s2_representation_honesty 2 + wp_s2_fake_features 1 全绿（`wp_s3_convexity` 同时绿） | `green_postmerge_wp_s2_tests.txt` |
| `cargo test -j 1 -p aether-kernel -p aether-lang` | **60 + 12 passed / 0 failed** | `green_postmerge_kernel_lang_suite.txt` |
| `cargo test -j 1 -p aether-kernel --features occt` | **76 passed / 0 failed** | `green_postmerge_kernel_occt_suite.txt` |
| `cargo test -j 1 -p aether-app -p aether-mcp` | **79 passed / 0 failed** | `green_postmerge_app_mcp_suites.txt` |

（合并前、在 `bd767e2` 基线上：kernel 59 / lang 12 / kernel+occt 74 / 下游 4 crate 108，全绿；差值来自 master 新增的 WP-S3 测试。）

日志：`docs/evidence/waves/WP-S2/green_*.txt`。原始输出见对应文件。

## 3. proven-red

基线 `bd767e2`（`.worktrees/WP-S2-red`，**只**拷入三个新测试文件，产品代码未改） → 详见 `proven_red.json` 与 `proven_red_baseline_*.txt`。

| 用例 | 基线结果 | 退出码 | 基线证据摘要 |
|---|---|---|---|
| `concave_fillet_noop_is_error` | **运行期 FAILED** | 101 | 凹边选择器 12 条边 → 基线返回 `(4, None)`：`Ok(handle=4)`、`dV=0` 静默 no-op |
| `edge_truncation_is_error_or_complete` | **运行期 FAILED** | 101 | 24 条选择边 → 基线 `Ok`，实际只产出 18 个倒角面（`truncate(12)` 静默丢弃） |
| `faceted_export_file_declares_degraded` | **运行期 FAILED** | 101 | 基线文件头 `FILE_DESCRIPTION(('AETHER-CAD Faceted B-Rep Export'),'2;1')`，无任何降级标记 |
| `fake_feature_is_rejected` | **运行期 FAILED** | 101 | 4 个未实现 op 全部“求值成功” |
| `fillet_fallback_reports_actual_radius` | **编译期 FAILED** | 101 | `unresolved import aether_kernel::healing::apply_fillet_with_self_healing_report` — D17 的诊断成立：结果对象根本没有写五字段的地方。量化证据（`baseline_probe_1.txt`）：请求 60 → 实际 48.0137，而唯一出口是 `fallback_value_mm`，`representation/degraded/accuracy/schema` 全缺 |
| `faceted_step_marks_degraded` | **编译期 FAILED** | 101 | `no method named write_step_with_honesty`（×2）+ 上一条 import 错，3 errors |

> 说明：S05 与 S06 的 D17 半边在基线上**无法编译**（新增诚实通道本身就是要交付的东西），因此另行记录了两份基线探针输出（`baseline_probe_1.txt` / `baseline_probe_2.txt`），把"基线到底在骗什么"量化到具体数字（半径、面片、边数、文件头）；S06 的行为半边用基线可编译的 `faceted_export_file_declares_degraded` 拿到了**运行期红**。

## 4. 影响面

改动文件（4 个产品文件 + 3 个新测试文件 + 证据）：
`crates/aether-kernel/src/healing.rs`、`crates/aether-kernel/src/step_io.rs`、`crates/aether-kernel/src/tessellator.rs`、`crates/aether-lang/src/evaluator.rs`；新增 `crates/aether-kernel/tests/wp_s2_honest_failures.rs`、`crates/aether-kernel/tests/wp_s2_representation_honesty.rs`、`crates/aether-lang/tests/wp_s2_fake_features.rs`；`docs/evidence/waves/WP-S2/**`。

- **没碰契约**：`aether-contracts`、`docs/evidence/T15.0b_contract.md` 零改动；D17 的五个字段直接用契约 crate 已有的 `RepresentationHonesty / AccuracyContract / RepresentationKind / StepSchema`。
- **没有改任何既有测试**：没有删除、skip、ignore、放宽断言、改容差；`--workspace` 既有测试名一个不少（kernel 59 / lang 12 / kernel+occt 74 全绿；下游 aether-app + aether-mcp + aether-assembly + aether-decompiler 108 全绿）。因此 `docs/evidence/baseline_changes/ledger.jsonl` **不需要追加行**。
- **既有语义变化（都朝诚实方向，且有测试钉住）**：
  1. `SelfHealingWarningContract.fallback_value_mm` 由"规划半径"改为"实测半径"。实际两者在这些 fixture 上相同（`48.01368359375001`、`5.76154345703125`），所以 `auto_kernel::fillet_falls_back_to_...`（≈48.02±5%）与 `brep_ssi_suite::test_fillet_binary_search_self_healing`（5.7–5.95）原样通过，无需改期望值。`warning.reason` 换成与 D17 一致的文本（既有测试只打印不断言文本）。
  2. **空选择器 + 无可加工边 → `Err`**（解析内核 `apply_fillet` 原来 `Ok(base)`）。原 `AutoKernel` 侧本就要求 `Err`（D15.5，`occt_capability_eval` 期望的正是 `Err`），现在解析内核自身也一致。
  3. **> 12 条可加工边 → `Err`**：不再截断。`fillet` 与共用 builder 的 `chamfer` 都适用；既有测试里最多是 12 条（薄板 `edges(convex)`）或 4 条（`axis_max(+Z)`），未触及上限。
  4. 面片化导出 `FILE_DESCRIPTION` 增加 `[DEGRADED: ...]`；精确导出头文字不变。
- 新增公开 API（向后兼容，纯增量）：`healing::{apply_fillet_with_self_healing_report, FilletReport, AppliedBevelEdge, SkippedEdge, MAX_BEVEL_EDGES_PER_CALL, FILLET_ARC_FACETS_PER_EDGE, SKIP_REASON_NOT_PLANAR_PLANAR}`；`step_io::{StepExport, StepPart21Writer::compile_brep_solid_to_stp_with_honesty, FACETED_EXPORT_DEGRADED_MARKER}`；`tessellator::{HybridGeometryKernel::representation_honesty, write_step_with_honesty}`。`apply_fillet_with_self_healing` 旧签名保留（`porsche911.rs` 等调用方零改动）。
- 未动 `tools/gate_s/**`（红线 3）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **D17 的 snapshot 接入点没落地（需要决策）**。D17 正文写"快照结构后续加 `#[serde(default)] pub representation_honesty`，由 WP-S2/WP-S12/WP0.3 负责接入"，但 `ConstructiveStepSnapshot` 在 `aether-contracts` 内，**不在本 WP write scope**（硬加会让 kernel/occt/assembly/mcp/render 共 8 处结构体字面量编译失败）。本 WP 的做法是：诚实记录挂在**产出它的内核句柄**上（`HybridGeometryKernel::representation_honesty(handle)`、`write_step_with_honesty()`），零契约改动。**需要 Lead 决策**：快照字段由谁来接（建议 WP-S12 或 WP0.3 一次做完 + ledger 记录 8 处字面量）。
2. **AutoKernel 层未透出 honesty**。纯解析内核已带 D17；`AutoKernel::apply_fillet` 的签名（契约 D16 #11 `Result<(u64, Option<SelfHealingWarningContract>), String>`）没有 honesty 通道，OCCT 成功时按 D15.1 也确实不降级；analytic fallback 分支的记录目前只在内核侧。若要 AutoKernel 级也能读到，需要 ①的 snapshot 字段或新契约访问器（属 WP-S12/契约 v4）。
3. **Gate-S 用例未加**：任务红线禁止改 `tools/gate_s/**`，所以本 WP 只交 Rust 测试与证据；请 `gate-build`/Lead 把上述 6 条断言登记进 Gate-S（建议 case id `WP-S2-*`）。
4. **OCCT 测试线程安全（与本 WP 无关的既有抖动）**：全量 `-p aether-kernel --features occt` 多线程跑曾出现 1 次 segfault，`--test-threads=1` 与随后两次多线程重跑均 74/74 全绿（`green_kernel_occt_suite.txt`）。建议 Lead 的 occt 门用 `--test-threads=1`。
5. **半径上界估计仍是 bbox 启发式**（`estimate_max_safe_fillet_radius`，register 说的 R6→0.49 就是它）。本 WP 只保证"降级必须说真话并报实测半径"，**没有**改进估计精度（那是 WP-K4 的 OCCT 逐边可行性预检）。
6. **体积下界不变量未做**（WP-S4 的 `invariant_does_not_kill_concave_fillet` 等）；本 WP 按分工只做"报错/报真相"。
7. 可改进项：`faceted_export_honesty` 的 `accuracy` 目前是 `UNKNOWN`（多面体实体的弦差没有随体记录）；若 WP-S8 给 `BRepSolid` 加"产生时的弦高容差"，这里可以升级成 `APPROXIMATE(mm)`。
