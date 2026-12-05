# WP-S2 报告 — 表示诚实（S05 / S06 / S09 / S10 / S16）

- 基线：`bd767e2abfed607135acb88d99cb68ec6b4c1922`（master，含 WP0.1 契约 v3 / WP-S1 / WP-S5 / WP0.2 baseline）
- 分支：`task/WP-S2`，worktree `G:/newcad/.worktrees/WP-S2`
- 提交：代码 `69a5eae`（父 `bd767e2`）；审查收尾 `d585c16`（P4 弦高公式 + P5 测试分支 + REVIEW.md）；**merge master(`8fffb25`：WP-S6 参数校验、WP-K3、WP0.3 schema、gate-s v2) → `merge` 提交**（唯一内容冲突 `evaluator.rs` 已手解，其余非本 WP 文件一律取 master 版本；见 §2 合并树复验）
- 报数（V3 §1 口径）：`fixed = 2`（S05、S06：说谎的通道被修掉，结果自述真实表示/半径/schema；剩下的能力差距已被如实标注）、`resolved = 5`（S05/S06 修好 + S09/S10/S16 显式拒绝）、`not_covered = 0`

## 1. 做了什么（逐条对应 V3 §4.2 WP-S2 的动作）

| # | 动作 | 落地 |
|---|---|---|
| 1 | **S05 圆角降级把生效半径带出来（+ D17）** | 新增 `healing::apply_fillet_with_self_healing_report()` → `FilletReport{requested/actual/max_safe/applied/skipped/warning/honesty}`。`actual_radius_mm` 取自**产出 B-Rep 的 blend 面注解**（`BRepFace.cylinder_radius_mm` + `provenance_feature`，该注解由 cutter 自己写入；**不是独立的几何反算**，见 §5-8）：它表示"这个结果里真正生效的半径"，而不是 blindly 回显请求值。D17 `RepresentationHonesty` 五字段随结果带出：`representation = FACETED_BREP`（解析圆角是 2 弦面片逼近，不是真滚动球）、`degraded = true`、`degraded_reason` 写**生效半径**与**请求半径**与弦高界、`accuracy = APPROXIMATE(N mm)`、`schema = null`（内存结果）。`SelfHealingWarningContract.fallback_value_mm` 同源取该生效半径（本 fixture 上与旧代码的"规划值"数值相同，见 §3 订正）。 |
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
| 格式 / 静态 | `cargo fmt --all -- --check` exit 0；`cargo clippy -j 1 -p aether-kernel -p aether-lang --all-targets -- -D warnings` exit 0 | 同左 | 通过 |

**最终合并树复验（master `8fffb25`，审查要求的三 crate 全量）**：

| 判据 | 实测值 | 日志 |
|---|---|---|
| `cargo test -j 1 -p aether-kernel` | **64 passed / 0 failed**（含 WP-K3/S3/S5/S6 与 5 条新增） | `green_merged_required_suite.txt` |
| `cargo test -j 1 -p aether-lang` | **20 passed / 0 failed**（含 WP-S6 参数校验 8 条 + 1 条新增） | 同上 |
| `cargo test -j 1 -p aether-mcp` | **32 passed / 0 failed**（旧 WP-S10 `pocket` 红已消失） | 同上 |
| `cargo test -j 1 -p aether-kernel --features occt` | **86 passed / 0 failed**（含 `auto_kernel` 15 条路由矩阵） | `green_merged_kernel_occt_suite.txt` |
| `cargo fmt --all -- --check` | exit 0 | 同上 |

**历史 post-merge 复验**（`git merge master` → `135bcfa`；master 已含 WP-S3 凸性修复，会改变凸/凹标签，直接关系本 WP 的 bevel 分类，因此必须复验）：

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
| `fillet_fallback_reports_actual_radius` | **编译期 FAILED** | 101 | `unresolved import aether_kernel::healing::apply_fillet_with_self_healing_report` — D17 的诊断成立：结果对象根本没有写五字段的地方。**订正**：基线 `SelfHealingWarningContract.fallback_value_mm` 本来就报 `48.0137`（与规划 `safe_r` 相同，也与面注解相同），所以本用例的红**不是"旧代码报了错数"**，而是"没有 D17 通道、没有对生效半径/面片化/弦高界的任何自述"；基线探针（`baseline_probe_1.txt`）证明的是五字段全缺，而不是数值错误 |
| `faceted_step_marks_degraded` | **编译期 FAILED** | 101 | `no method named write_step_with_honesty`（×2）+ 上一条 import 错，3 errors |

> 说明：S05 与 S06 的 D17 半边在基线上**无法编译**（新增诚实通道本身就是要交付的东西），因此另行记录了两份基线探针输出（`baseline_probe_1.txt` / `baseline_probe_2.txt`），把"基线到底在骗什么"量化到具体数字（半径、面片、边数、文件头）；S06 的行为半边用基线可编译的 `faceted_export_file_declares_degraded` 拿到了**运行期红**。

## 4. 影响面

改动文件（4 个产品文件 + 3 个新测试文件 + 证据）：
`crates/aether-kernel/src/healing.rs`、`crates/aether-kernel/src/step_io.rs`、`crates/aether-kernel/src/tessellator.rs`、`crates/aether-lang/src/evaluator.rs`；新增 `crates/aether-kernel/tests/wp_s2_honest_failures.rs`、`crates/aether-kernel/tests/wp_s2_representation_honesty.rs`、`crates/aether-lang/tests/wp_s2_fake_features.rs`；`docs/evidence/waves/WP-S2/**`。

- **没碰契约**：`aether-contracts`、`docs/evidence/T15.0b_contract.md` 零改动；D17 的五个字段直接用契约 crate 已有的 `RepresentationHonesty / AccuracyContract / RepresentationKind / StepSchema`。
- **没有改任何既有测试**：没有删除、skip、ignore、放宽断言、改容差；`--workspace` 既有测试名一个不少（kernel 59 / lang 12 / kernel+occt 74 全绿；下游 aether-app + aether-mcp + aether-assembly + aether-decompiler 108 全绿）。因此 `docs/evidence/baseline_changes/ledger.jsonl` **不需要追加行**。
- **既有语义变化（都朝诚实方向，且有测试钉住）**：
  1. `SelfHealingWarningContract.fallback_value_mm` 由"规划半径变量 `safe_r`"改为"产出 B-Rep 的面注解回读值"。**两者在这些 fixture 上数值相同**（`48.01368359375001`、`5.76154345703125`），所以 `auto_kernel::fillet_falls_back_to_...`（≈48.02±5%）与 `brep_ssi_suite::test_fillet_binary_search_self_healing`（5.7–5.95）原样通过，无需改期望值。`warning.reason` 换成与 D17 一致的文本（既有测试只打印不断言文本）。
  2. **空选择器 + 无可加工边 → `Err`**（解析内核 `apply_fillet` 原来 `Ok(base)`）。原 `AutoKernel` 侧本就要求 `Err`（D15.5，`occt_capability_eval` 期望的正是 `Err`），现在解析内核自身也一致。
  3. **> 12 条可加工边 → `Err`**：不再截断。`fillet` 与共用 builder 的 `chamfer` 都适用；既有测试里最多是 12 条（薄板 `edges(convex)`）或 4 条（`axis_max(+Z)`），未触及上限。
  4. 面片化导出 `FILE_DESCRIPTION` 增加 `[DEGRADED: ...]`；精确导出头文字不变。
  5. **P4 订正**：弦高界原先用 `arc_span = π − acos(n1·n2)`，对非 90° 凸边算错（取了两法向夹角的补角；钝法向/尖角时**低估**误差，锐法向时高估）。真实弧跨角等于两切半径夹角 = `acos(n1·n2)`（`radius_i ∥ n_i`，已用 θ=120° 数值验证），且 `deviation = r·(1 − cos(arc_span/(2·facets)))`。90° fixture（盒边）数值不变，故既有断言全部原样通过；非 90° 边现在是正确值。
  6. **P5 订正**：`edge_truncation_is_error_or_complete` 删除了原先恒 `panic!` 的不可达 Ok 分支；改为①超限 → `Err`（列边/数/上限/建议）②恰好 12 条（盒子）→ 必须成功，证明拒绝不是"整体废掉 fillet"。
- 新增公开 API（向后兼容，纯增量）：`healing::{apply_fillet_with_self_healing_report, FilletReport, AppliedBevelEdge, SkippedEdge, MAX_BEVEL_EDGES_PER_CALL, FILLET_ARC_FACETS_PER_EDGE, SKIP_REASON_NOT_PLANAR_PLANAR}`；`step_io::{StepExport, StepPart21Writer::compile_brep_solid_to_stp_with_honesty, FACETED_EXPORT_DEGRADED_MARKER}`；`tessellator::{HybridGeometryKernel::representation_honesty, write_step_with_honesty}`。`apply_fillet_with_self_healing` 旧签名保留（`porsche911.rs` 等调用方零改动）。
- 未动 `tools/gate_s/**`（红线 3）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **D17 的 snapshot 接入点没落地（需要决策）**。D17 正文写"快照结构后续加 `#[serde(default)] pub representation_honesty`，由 WP-S2/WP-S12/WP0.3 负责接入"，但 `ConstructiveStepSnapshot` 在 `aether-contracts` 内，**不在本 WP write scope**（硬加会让 kernel/occt/assembly/mcp/render 共 8 处结构体字面量编译失败）。本 WP 的做法是：诚实记录挂在**产出它的内核句柄**上（`HybridGeometryKernel::representation_honesty(handle)`、`write_step_with_honesty()`），零契约改动。**需要 Lead 决策**：快照字段由谁来接（建议 WP-S12 或 WP0.3 一次做完 + ledger 记录 8 处字面量）。
2. **AutoKernel 层未透出 honesty**。纯解析内核已带 D17；`AutoKernel::apply_fillet` 的签名（契约 D16 #11 `Result<(u64, Option<SelfHealingWarningContract>), String>`）没有 honesty 通道，OCCT 成功时按 D15.1 也确实不降级；analytic fallback 分支的记录目前只在内核侧。若要 AutoKernel 级也能读到，需要 ①的 snapshot 字段或新契约访问器（属 WP-S12/契约 v4）。
3. **Gate-S 用例未加（按 D-009 由后续统一补录）**：任务红线禁止改 `tools/gate_s/**`，所以本 WP 只交 Rust 测试与证据；Gate-S case 由后续按 D-009 统一补录（建议 case id `WP-S2-*`，覆盖上述 6 条断言）。
4. **OCCT 测试线程安全（与本 WP 无关的既有抖动）**：全量 `-p aether-kernel --features occt` 多线程跑曾出现 1 次 segfault，`--test-threads=1` 与随后两次多线程重跑均 74/74 全绿（`green_kernel_occt_suite.txt`）。建议 Lead 的 occt 门用 `--test-threads=1`。
5. **半径上界估计仍是 bbox 启发式**（`estimate_max_safe_fillet_radius`，register 说的 R6→0.49 就是它）。本 WP 只保证"降级必须说真话并报出生效半径"，**没有**改进估计精度（那是 WP-K4 的 OCCT 逐边可行性预检）。
6. **体积下界不变量未做**（WP-S4 的 `invariant_does_not_kill_concave_fillet` 等）；本 WP 按分工只做"报错/报真相"。
7. 可改进项：`faceted_export_honesty` 的 `accuracy` 目前是 `UNKNOWN`（多面体实体的弦差没有随体记录）；若 WP-S8 给 `BRepSolid` 加"产生时的弦高容差"，这里可以升级成 `APPROXIMATE(mm)`。
8. **【残余风险】未做独立的几何反算**（审查 P2，已确认）：`actual_radius_mm` 是**回读产出 B-Rep 的 blend 面注解**（`cylinder_radius_mm`，由 cutter 自己写入），不是从顶点/曲面采样反解半径。所以"报出的半径 = 几何真半径"这一步在数学上没有被独立证明；它证明的是"报告值 = 结果几何携带的值"，并且值本身不再是请求值的回显。真正独立反算在本几何上代价高（解析圆角是 2 弦面片，弧上只有 1 个精确点，2 个 rail 点还被沿弦向外扩 0.5 mm；体积被 cutter 端帽污染），本 WP 未做，**属残余风险**，建议 WP-K4/S8 在拿到真弧几何后用"点到轴距离"或体积反演补一条独立测试。
9. **【产品出口缺口】S05 目前只做到库层 + STEP 文件字节**：`HybridGeometryKernel::representation_honesty(handle)` 与 `write_step_with_honesty()` 可拿到 D17 五字段，`FILE_DESCRIPTION` 也带 `DEGRADED`；但 **snapshot/HTTP 响应/MCP JSON 里还没有 `degraded/repr/accuracy` 字段**（`ConstructiveStepSnapshot` 无此字段 + 本 WP 不改契约）→ 通过 HTTP/MCP 使用产品的消费者**目前仍看不到降级标签**。待 **WP-S12**（或 WP0.3 的 bundle schema 工作）把 snapshot 字段接上后才算产品出口诚实。
