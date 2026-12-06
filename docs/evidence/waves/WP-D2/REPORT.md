# WP-D2 报告 — 装配入口子集 + BOM（M01/M02 的一半）

> 分支 `task/WP-D2`（final tip `5be67b5`）；基线 `master` @ `cd3e41b`；测试红提交 `39765f1`；修复提交 `4b19e26`；**审查修订 2**：P1 guard 测试红 `5018cdd` → 修复 `7352abd`，合并新 master `3bc575f`（WP-D3）= 合并提交 `1817148`，合并后全量 **110 passed / 0 failed**；fmt 修复 `5be67b5`。
> 报数（NEXT_ROUND_PLAN_V3 §1 口径，必须三数同时出现）：**fixed = 1，resolved = 1，not_covered = 1**。映射写清：fixed 与 resolved **都只记 M02**（BOM 产品出口做出来了，同一个条目只算一次）；not_covered = **M01 的剩余部分**（装配树/约束编辑/DOF 诊断，属 WP-I3；M01 已做的入口子集不记 fixed）；**M07 属 WP-D1，仅作为质量通道依赖引用，不计覆盖**。
> Gate-S：本 WP 新增 **4 条草案用例**，状态 **pending_gate_owner_assembly_op**（待 gate owner 接 `assembly` op；驱动的 op/断言族尚未实现，WP-D2 不许改 `tools/gate_s/**`）→ pass/refused/lie/unknown = **0 / 0 / 0 / 4**；草案不进入任何 Gate-S 比例。

## 1. 做了什么（逐条对应 §4.4 WP-D2 动作）

| # | 动作（V3 §4.4 WP-D2 行） | 落地 |
|---|---|---|
| 1 | `part()`/`mate()` 四种约束 | `crates/aether-lang/src/{ast,parser}.rs` 新增顶层声明 `part("NAME", solid = <let>)` / `part("NAME", file = "<path>.stp")`（第二位置参数也接受 inline 标识符 / 文件字符串，即 `part(name, file_or_inline)`），以及 `mate("A", "B", type = "coincident|offset|angle|parallel", ...)`；`evaluator::EvaluationReport` 新增 `solids: HashMap<String,u64>` 暴露每个 `let` 的最终实心体句柄。四种约束映射到既有 `MateConstraint::{CoincidentPoints, PlaneMateDistance, AngleBetweenPlanes, ParallelAxes}`，参数（点/原点/法向/轴/距离/角度/每约束 `tol`）由 `aether-assembly` 求值，未知名参数/零方向/越界角度显式报错。**未加 DOF 求解器**（V3 明确，属 WP-I3）：`build_assembly` 只按模型声明的位姿装配，`mate` 只做测量。 |
| 2 | BOM（件号/数量/材料/质量） | 新模块 `crates/aether-assembly/src/assembly.rs`：`AssemblyBuild::bom`（`BomItem` 扩展 material/density/density_source/density_note/unit_volume_mm3/unit_mass_kg/total_mass_kg）。质量走 WP-D1 通道 `SolidMetricsContract::mass_properties_at(density)`（`mass = volume_mm3 × 1e-9 × density`）；无材料 → 文档化默认 7850 kg/m³ 且 `density_source = AssumedDefault` + `density_note` 明写“假设非实测”；同一 `part_number` 聚合为一行（quantity、total_mass = unit×qty），材料/密度/单位体积冲突 → 显式 `Err`（同一件号必须是同一零件）。材料名按文档化 nominal 密度表解析（钢/不锈钢/铝/黄铜/铜/钛），未知材料且无 `density=` → 显式 `Err`，不会静默按 7850 计。 |
| 3 | 未满足 mate → 显式原因 | `crates/aether-assembly/src/mates.rs`：`AssemblyGraph::measure_mate_residuals()`（只测量、不改位姿）、`evaluate_mate_satisfaction(_with_tolerances)()` → `MateSatisfaction { mate_index, mate_kind, part_a, part_b, residual_mm, tol_mm, satisfied, reason }`；未满足时 reason 必含约束种类、残差、容差、两个零件名，并明写“零件保持声明位姿，WP-D2 无 DOF 求解器（属 WP-I3）”。`MateConstraint::kind_name()` 提供稳定种类名。 |
| 4 | 多体导出：每零件一个 MANIFOLD_SOLID_BREP | `AssemblyBuild::export_step()`：按声明位姿平移每个零件的 B-Rep（`translate_brep_solid`，保留 exact B-Rep），依次 `boolean_brep_with_diagnostics(..., BooleanUnion)` 合成一个体，再走 WP-S11 的“一连通体一 CLOSED_SHELL / 一 MANIFOLD_SOLID_BREP”写出器。**不降级**：union 若回落网格、或写出器 `honesty.degraded`，直接 `Err`（不允许把 faceted 文件冒充 exact 装配）。返回 `{text, body_count, shell_count, honesty}`，body_count 为真实写出的体数。 |
| 5 | Gate-S 用例草案 + case_change_record | `docs/evidence/waves/WP-D2/gate_s_case_draft.json`（4 条：BOM/质量、未满足 mate 原因、3 件 3 体、单件对照，状态 `pending_gate_owner_assembly_op`）+ `case_change_record.json`（记录“只增不改、默认处置 assert、instrument 需求与 owner、register 记账映射”）。`tools/gate_s/**`、既有 Gate-S 断言/基线 **零改动**（`git diff master -- tools/gate_s` 为空）。 |
| 6 | **审查 P1/B1 修复：单件入口不得静默丢弃装配声明** | `crates/aether-lang/src/evaluator.rs`：单件求值入口 `evaluate` / `evaluate_with_overrides`（`/api/evaluate` → MCP `aether_apply_code_patch`、design tables 都走这里）现在对 `!module.parts.is_empty() \|\| !module.mates.is_empty()` 显式 `Err`，错误点名 “assembly DSL requires the assembly entry” + `aether_assembly::assembly::build_assembly`，并说明 HTTP/MCP 装配入口尚未接线（WP-D2 只交付库入口）；新增 `IncrementalDagEvaluator::evaluate_assembly_inputs()` 作为**唯一**允许装配模块的求值入口，`build_assembly` 改用它。修复前同一输入返回 Ok 并静默丢弃 `part/mate`（回归 + LIE），修复后显式拒绝。 |

## 2. 完成判据自检

| 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|
| `three_part_assembly_bom_has_masses` 绿（3 件 BOM：件号/数量/质量；质量=体积×密度闭式解 1e-6） | `test three_part_assembly_bom_has_masses ... ok`；3 行（PLATE-001/POST-002/CAP-003），qty 各 1；体积 80000/20000/4500 mm³；质量 0.628 / 0.157 / 0.035325 kg；总 0.820325 kg；无材料件 `density_source=AssumedDefault`；每条 `unit_mass == unit_volume×1e-9×7850` 相对误差 ≤1e-6（实测 ~1e-16） | `cargo test -j 1 -p aether-assembly --test wp_d2_assembly -- --exact three_part_assembly_bom_has_masses` | **通过** |
| `unsatisfied_mate_reports_reason` 绿 | `... ok`；残差 40.0 mm（1e-9）、tol 1e-3 mm、`satisfied=false`、reason 含 `not satisfied`/`residual`/`coincident`/`A`/`B`/“no DOF solver”，零件 B 仍在 `[0,0,40]`；同模式下 offset 40 mm 的 mate 判 satisfied 且 `reason=None` | `cargo test -j 1 -p aether-assembly --test wp_d2_assembly -- --exact unsatisfied_mate_reports_reason` | **通过** |
| `assembly_step_has_one_solid_per_part` 绿（3 件 → 3 MANIFOLD_SOLID_BREP） | `... ok`；`MANIFOLD_SOLID_BREP=3`、`CLOSED_SHELL=3`、`honesty.degraded=false`、`representation=ManifoldSolidBrep`；从 STEP 字节逐体反解析体积 = {1000, 3375, 8000} mm³（1e-9）；单件对照仍为 1 体 | `cargo test -j 1 -p aether-assembly --test wp_d2_assembly -- --exact assembly_step_has_one_solid_per_part` | **通过** |
| **审查 P1**：`assembly_dsl_on_single_part_path_is_rejected` 绿（red→green） | `... ok`；`evaluate` 与 `evaluate_with_overrides` 对含 `part(...)`/`mate(...)` 的模块均返回 `Err`，错误含 “assembly DSL requires the assembly entry” 并点名 `build_assembly`；纯单件模型仍正常求值（同文件控制用例 `plain_single_part_model_still_evaluates_on_single_part_path` 绿）。修复前该用例红（见 §3） | `cargo test -j 1 -p aether-lang --test wp_d2_single_part_guard -- --exact assembly_dsl_on_single_part_path_is_rejected` | **通过** |
| 三条原判据都有 proven-red（基线 master 上红） | 3/3：测试红提交 `39765f1` 上 `cargo test -j 1 -p aether-assembly -p aether-lang` → exit 101（`unresolved import aether_assembly::assembly` 等 3 个编译错误，能力不存在）；另在基线 `cd3e41b` 的独立 worktree 跑行为探针：同一 3 件装配模型被 parser 拒绝（`Unexpected top-level token 'part'`）→ exit 101；审查 P1 另有运行级红（`5018cdd`，见 §3） | 见 §3 | **通过（3/3 + P1）** |
| `cargo test -j 1 -p aether-assembly -p aether-lang` 全绿；既有测试一个不少 | 合并 master（`3bc575f`/WP-D3）后的最终树：13 个测试目标全 `test result: ok`；**110 passed / 0 failed**（含 master 的 WP-D3 测试与 P1 guard）；基线 63 条测试名 **0 条缺失**（`test_name_ledger.txt: missing_from_green=0`） | `cargo test -j 1 -p aether-assembly -p aether-lang`（`test_run_after_merge.log`，HEAD `5be67b5`） | **通过** |
| 合并 master 后回归（审查 P2，收尾必做） | `git merge master`（master `3bc575f` = WP-D3 干涉窄相）：唯一冲突是 `crates/aether-assembly/src/mates.rs` 文件头 import 块（ours `MaterialDensitySource` vs theirs `crate::interference::...`），**保留双方**后编译/测试通过；合并提交 `1817148`。合并后 110 passed / 0 failed，`fmt --check` exit 0、clippy `-D warnings` exit 0 | `cargo test -j 1 -p aether-assembly -p aether-lang`；`cargo fmt --all -- --check`；`cargo clippy -j 2 -p aether-assembly -p aether-lang --all-targets -- -D warnings` | **通过** |
| 底线自检（Lead 门禁前置） | `cargo fmt --all -- --check` → exit 0；`cargo clippy -j 2 -p aether-assembly -p aether-lang --all-targets -- -D warnings` → exit 0（合并前还跑过 `cargo check -j 1 -p aether-app -p aether-mcp -p aether-decompiler` → exit 0） | 见 `fmt_check_after_merge.log` / `clippy_after_merge.log` / `check_dependents.log` | **通过** |

证据文件（同目录）：`criteria_green.log`（三条判据 + P1 guard 逐条 `--exact` 绿）、`test_run_after_merge.log`（合并树全量绿，HEAD `5be67b5`）、`proven_red_baseline.log`（三条编译红）、`proven_red_baseline_probe.log`（行为红）、`proven_red_p1_single_part_guard.log`（P1 运行级红）、`test_name_ledger.txt`、`baseline_suite_master.log`、`REVIEW.md`（独立审查报告）。

## 3. proven-red（commit / 用例 / 修复前输出摘要）

| 用例 | 修复前 commit | 退出码 | 修复前输出（摘要） |
|---|---|---|---|
| `three_part_assembly_bom_has_masses` | `39765f1`（仅测试提交；产品代码=master `cd3e41b`） | 101 | `error[E0432]: unresolved import aether_assembly::assembly` / `error[E0433]: cannot find module or crate aether_lang` / `error[E0432]: unresolved import aether_assembly::mates::MateSatisfaction` → 无 BOM/质量产品入口，witness 无法链接。 |
| `unsatisfied_mate_reports_reason` | `39765f1` | 101 | 同上（无 `MateSatisfaction`：基线没有任何逐约束满意度/原因通道）。 |
| `assembly_step_has_one_solid_per_part` | `39765f1` | 101 | 同上（无装配 STEP 出口；WP-S11 的体/壳分区只在 kernel 层存在，没有把 N 个定位零件写成 N 体的入口）。 |
| 行为探针（非提交，临时 worktree `cd3e41b`） | `cd3e41b`（master 原样） | 101 | `panicked: RED on baseline: an assembly module with part(...) declarations must parse: CompilerDiagnostic { message: "Unexpected top-level token 'part'", line: 6, col: 1, suggestion: "Expected @param, param, sketch, surface, or let statement." }` → 基线的 DSL 连装配入口都不存在。 |
| **审查 P1**：`assembly_dsl_on_single_part_path_is_rejected` | `5018cdd`（P1 见证测试提交；产品代码=当时 tip `5236e5f`） | 101 | 运行级红（测试可编译并执行）：`P1 LIE: the single-part evaluation path returned Ok for a part(...) model (1 snapshot(s), final_handle=Some(1)) and silently dropped the assembly declarations; it must return an explicit Err pointing at the assembly entry`；`evaluate_with_overrides` 同样返回 Ok。→ 审查 P1/B1 属实：新 parser 接受的装配声明在既有单件产品入口被静默丢弃。修复后该用例绿（`7352abd`）。 |

结构化记录：`proven_red.json`。三条原判据的“红”是本 WP 的 M 类能力缺失（产品入口不存在）→ 编译级红 + 行为级红双重记录；审查 P1 的红是**运行级**（测试通过但产品行为错），是本修订最关键的一条：修复前单件入口返回成功却丢声明。没有用“删测试/降断言”制造红或绿。

## 4. 影响面（改了哪些文件 / 既有测试 / 契约）

改动文件（最终 `git diff --stat master..HEAD` @ `5be67b5`：**16 files, +2752/−3**，另加 `docs/evidence/waves/WP-D2/**` 证据目录）：
`crates/aether-lang/src/ast.rs`、`parser.rs`、`evaluator.rs`（含 P1 guard + `evaluate_assembly_inputs`）；`crates/aether-assembly/src/assembly.rs`（新）、`mates.rs`、`lib.rs`、`Cargo.toml`；`Cargo.lock`（`aether-assembly → aether-lang` 依赖边）；测试新增 `crates/aether-assembly/tests/wp_d2_assembly.rs`、`crates/aether-lang/tests/wp_d2_assembly_dsl.rs`、`crates/aether-lang/tests/wp_d2_single_part_guard.rs`（P1 审查新增）。

- **既有测试**：0 条被修改。WP-D2 新增 witness 文件内做过 3 处自身修正（补 `GeometryKernelTrait` import、同件号用例改用不同实例名 + `part_number=`、`cargo fmt`），均在提交历史中可见；既有测试文件与既有断言 0 改动、0 放宽、0 skip、0 容差变更。
- **契约**：未触碰。`git diff master -- crates/aether-contracts docs/evidence/T15.0b_contract.md` 为空；新字段只加在 `aether-assembly::mates::BomItem`（非契约结构）上，且 `serde(default)` 保持旧 JSON 反序列化兼容。
- **kernel**：0 行改动；复用 `HybridGeometryKernel::get_solid/read_step/solid_metrics`、`step_io::{validate_step_exportable_solid, StepPart21Writer}`、`brep::boolean_brep_with_diagnostics`、`exact_features::translate_brep_solid`（均为既有 pub API）。
- **tools/gate_s**：0 行改动（红线）。`aether-assembly → aether-lang` 新依赖不构成循环（lang 不依赖 assembly）。
- **收尾合并（审查 P2）**：`master` 已到 `3bc575f`（WP-D3 干涉窄相）；`git merge master` 唯一冲突是 `crates/aether-assembly/src/mates.rs` 文件头 import 块，**保留双方**（`MaterialDensitySource` + `crate::interference::{...}`）后合并，合并提交 `1817148`。合并后 110 passed / 0 failed、fmt/clippy 门通过，证据见 `test_run_after_merge.log`、`fmt_check_after_merge.log`、`clippy_after_merge.log`。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **M01 仍是 partial（not_covered 的那一半）**：WP-D2 只做 V3 划定的“入口子集 + BOM”，没有装配树/约束编辑/DOF 诊断/约束求解器（V3 明确属 WP-I3）。因此 `mate` 的行为是“测量 + 显式原因”，不是“求解到满足”：模型必须自己声明已满足的位姿；任何 unsatisfied 都会如实报告而不会偷偷移动零件。若 Lead 要求“能自动满足 mate”，那是 WP-I3，不在本 WP 判据内。
2. **WP-D3 依赖已闭环（审查 P2）**：初版分支基线 `cd3e41b` 确实不含 D3（当时 `837df17` 不是 master 祖先），本修订已把新 master `3bc575f`（含 WP-D3 干涉窄相）合并进来（`1817148`，唯一冲突为 `mates.rs` import 块，保留双方），合并树 110 passed / 0 failed。WP-D2 自身不使用 D3 的干涉结论，BOM/装配导出不输出干涉字段、也不伪造。
3. **`part(file = ...)` 的边界**：走内核既有 `read_step`（本引擎自己写出的 Part 21 子集：`MANIFOLD_SOLID_BREP`/`FACETED_BREP` 的解析重建）；任意第三方 STEP 的完整导入仍是 WP-D5，失败时错误信息显式写出该边界，不会把“读不了”当“零件为空”。
4. **装配 STEP 是扁平复合体**：定位后的零件做 disjoint union 再按连通体写 `MANIFOLD_SOLID_BREP`（因此 3 个分离件 = 3 体）。若零件在装配中相接触/重叠，它们会合并成更少的连通体——这是几何真相，`AssemblyStepExport::body_count` 报告真实体数，不会伪称 N 件 N 体。AP242 产品层级装配导出（`compile_assembly_to_stp_string`）存在但本判据要求“每零件一个 MANIFOLD_SOLID_BREP / 复用 S11”，故未采用；若要层级装配文件，是另一个 WP。
5. **Gate-S 草案状态 = `pending_gate_owner_assembly_op`（审查 C1）**：需要 gate owner 给 driver 加 `assembly` op、给 model.py 加 BOM/mate/装配体数量断言（`case_change_record.json` 已写清 needed_driver/assertions 与 register 记账映射）。在 instrument 之前，这 4 条不得计 PASS/REFUSED/比例。是否现在接这 4 条，请 Lead 决策。
6. **材料密度表是 nominal handbook 值**（已写入代码文档与 BOM 的 density_note）：只覆盖钢/不锈钢/铝/黄铜/铜/钛；未知材料必须显式 `density=`，否则 Err。若 Lead 要求更严格（例如用材料库 ID 而非名字），属 WP-I6 标准件/材料库范畴。
7. **`part(...)` 只支持 `at = [x,y,z]` 平移定位**（不支持旋转位姿）：WP-D2 子集不带旋转；`rotate=` 之类参数会被当作未知参数显式报错，不会静默忽略。若需要旋转定位，需要有意扩展（涉及装配模型/STEP 变换），建议并入 WP-I3 或另开小 WP。
8. **审查 P1 已修复并披露（本修订）**：单件求值入口对装配模块显式 `Err`（`assembly_dsl_on_single_part_path_is_rejected`，红 `5018cdd` → 绿 `7352abd`），`build_assembly` 走唯一允许装配输入的 `evaluate_assembly_inputs`；错误文本明确说 HTTP/MCP 装配入口尚未接线（这也是审查 P11 的事实：当前只有库入口 + DSL，没有 `/api/assembly` 或 MCP assembly tool）。**没有**声称存在尚不存在的产品端点。
9. **审查非阻塞项（P6–P12）未在本次合并门内修复，已如实登记**：P6 offset mate 的“满足”口径（测量只用 A 法向，未校验 B 法向朝向；与 WP-I3 求解语义不同）；P7 parser 对“同一几何源/类型写两次”目前后者静默覆盖（`part("A", solid=a, b)`、`mate(... type="x", "y")`），建议后续小修；P8 BOM 行未携带 D17 `mass_accuracy`（仅内部 `AssemblyPart` 有）；P9 装配 STEP 测试未断言零件精确位姿（只断言体数/体积）；P10 只跑默认解析后端、未跑 `--features occt`；P11 见上（无 HTTP/MCP 装配入口）；P12 两处错误路径断言偏宽。以上均非合并阻塞，Lead 可按需转成后续 WP/小修。
