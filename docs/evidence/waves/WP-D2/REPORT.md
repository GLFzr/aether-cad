# WP-D2 报告 — 装配入口子集 + BOM（M01/M02 的一半）

> 分支 `task/WP-D2`；基线 `master` @ `cd3e41b`；测试红提交 `39765f1`；修复提交 `4b19e26`；收尾已 `git merge master`（master 已推进到 `67224f2`/WP-S9），合并提交 `9921f6a`，合并后本套件 86 passed / 0 failed。
> 报数（NEXT_ROUND_PLAN_V3 §1 口径，必须三数同时出现）：**fixed = 1，resolved = 1，not_covered = 1**（在册范围 2 条：M01 partial、M02 full；M07 属 WP-D1，不重复计入）。
> Gate-S：本 WP 新增 **4 条草案用例**，全部 `draft_blocked`（驱动的 `assembly` op 与断言族尚未实现，属 Gate-S owner/WP-X1，WP-D2 不许改 `tools/gate_s/**`）→ pass/refused/lie/unknown = **0 / 0 / 0 / 4**；草案不进入任何 Gate-S 比例。

## 1. 做了什么（逐条对应 §4.4 WP-D2 动作）

| # | 动作（V3 §4.4 WP-D2 行） | 落地 |
|---|---|---|
| 1 | `part()`/`mate()` 四种约束 | `crates/aether-lang/src/{ast,parser}.rs` 新增顶层声明 `part("NAME", solid = <let>)` / `part("NAME", file = "<path>.stp")`（第二位置参数也接受 inline 标识符 / 文件字符串，即 `part(name, file_or_inline)`），以及 `mate("A", "B", type = "coincident|offset|angle|parallel", ...)`；`evaluator::EvaluationReport` 新增 `solids: HashMap<String,u64>` 暴露每个 `let` 的最终实心体句柄。四种约束映射到既有 `MateConstraint::{CoincidentPoints, PlaneMateDistance, AngleBetweenPlanes, ParallelAxes}`，参数（点/原点/法向/轴/距离/角度/每约束 `tol`）由 `aether-assembly` 求值，未知名参数/零方向/越界角度显式报错。**未加 DOF 求解器**（V3 明确，属 WP-I3）：`build_assembly` 只按模型声明的位姿装配，`mate` 只做测量。 |
| 2 | BOM（件号/数量/材料/质量） | 新模块 `crates/aether-assembly/src/assembly.rs`：`AssemblyBuild::bom`（`BomItem` 扩展 material/density/density_source/density_note/unit_volume_mm3/unit_mass_kg/total_mass_kg）。质量走 WP-D1 通道 `SolidMetricsContract::mass_properties_at(density)`（`mass = volume_mm3 × 1e-9 × density`）；无材料 → 文档化默认 7850 kg/m³ 且 `density_source = AssumedDefault` + `density_note` 明写“假设非实测”；同一 `part_number` 聚合为一行（quantity、total_mass = unit×qty），材料/密度/单位体积冲突 → 显式 `Err`（同一件号必须是同一零件）。材料名按文档化 nominal 密度表解析（钢/不锈钢/铝/黄铜/铜/钛），未知材料且无 `density=` → 显式 `Err`，不会静默按 7850 计。 |
| 3 | 未满足 mate → 显式原因 | `crates/aether-assembly/src/mates.rs`：`AssemblyGraph::measure_mate_residuals()`（只测量、不改位姿）、`evaluate_mate_satisfaction(_with_tolerances)()` → `MateSatisfaction { mate_index, mate_kind, part_a, part_b, residual_mm, tol_mm, satisfied, reason }`；未满足时 reason 必含约束种类、残差、容差、两个零件名，并明写“零件保持声明位姿，WP-D2 无 DOF 求解器（属 WP-I3）”。`MateConstraint::kind_name()` 提供稳定种类名。 |
| 4 | 多体导出：每零件一个 MANIFOLD_SOLID_BREP | `AssemblyBuild::export_step()`：按声明位姿平移每个零件的 B-Rep（`translate_brep_solid`，保留 exact B-Rep），依次 `boolean_brep_with_diagnostics(..., BooleanUnion)` 合成一个体，再走 WP-S11 的“一连通体一 CLOSED_SHELL / 一 MANIFOLD_SOLID_BREP”写出器。**不降级**：union 若回落网格、或写出器 `honesty.degraded`，直接 `Err`（不允许把 faceted 文件冒充 exact 装配）。返回 `{text, body_count, shell_count, honesty}`，body_count 为真实写出的体数。 |
| 5 | Gate-S 用例草案 + case_change_record | `docs/evidence/waves/WP-D2/gate_s_case_draft.json`（4 条：BOM/质量、未满足 mate 原因、3 件 3 体、单件对照）+ `case_change_record.json`（记录“只增不改、默认处置 assert、instrument 需求与 owner”）。`tools/gate_s/**`、既有 Gate-S 断言/基线 **零改动**（`git diff cd3e41b -- tools/gate_s` 为空）。 |

## 2. 完成判据自检

| 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|
| `three_part_assembly_bom_has_masses` 绿（3 件 BOM：件号/数量/质量；质量=体积×密度闭式解 1e-6） | `test three_part_assembly_bom_has_masses ... ok`；3 行（PLATE-001/POST-002/CAP-003），qty 各 1；体积 80000/20000/4500 mm³；质量 0.628 / 0.157 / 0.035325 kg；总 0.820325 kg；无材料件 `density_source=AssumedDefault`；每条 `unit_mass == unit_volume×1e-9×7850` 相对误差 ≤1e-6（实测 ~1e-16） | `cargo test -j 1 -p aether-assembly --test wp_d2_assembly -- --exact three_part_assembly_bom_has_masses` | **通过** |
| `unsatisfied_mate_reports_reason` 绿 | `... ok`；残差 40.0 mm（1e-9）、tol 1e-3 mm、`satisfied=false`、reason 含 `not satisfied`/`residual`/`coincident`/`A`/`B`/“no DOF solver”，零件 B 仍在 `[0,0,40]`；同模式下 offset 40 mm 的 mate 判 satisfied 且 `reason=None` | `cargo test -j 1 -p aether-assembly --test wp_d2_assembly -- --exact unsatisfied_mate_reports_reason` | **通过** |
| `assembly_step_has_one_solid_per_part` 绿（3 件 → 3 MANIFOLD_SOLID_BREP） | `... ok`；`MANIFOLD_SOLID_BREP=3`、`CLOSED_SHELL=3`、`honesty.degraded=false`、`representation=ManifoldSolidBrep`；从 STEP 字节逐体反解析体积 = {1000, 3375, 8000} mm³（1e-9）；单件对照仍为 1 体 | `cargo test -j 1 -p aether-assembly --test wp_d2_assembly -- --exact assembly_step_has_one_solid_per_part` | **通过** |
| 三条都有 proven-red（基线 master 上红） | 3/3：测试红提交 `39765f1` 上 `cargo test -j 1 -p aether-assembly -p aether-lang` → exit 101（`unresolved import aether_assembly::assembly` 等 3 个编译错误，能力不存在）；另在基线 `cd3e41b` 的独立 worktree 跑行为探针：同一 3 件装配模型被 parser 拒绝（`Unexpected top-level token 'part'`）→ exit 101 | 见 §3 | **通过（3/3）** |
| `cargo test -j 1 -p aether-assembly -p aether-lang` 全绿；既有测试一个不少 | 12 个测试目标全 `test result: ok`；85 passed / 0 failed（assembly 单元 31 + assembly 集成 13 + lang 单元 11 + lang 集成 30）；基线 63 条测试名 0 条缺失（`test_name_ledger.txt: missing_from_green=0`） | `cargo test -j 1 -p aether-assembly -p aether-lang` | **通过** |
| 合并 master 后回归（收尾必做） | `git merge master` 干净合并（master `67224f2`/WP-S9，`evaluator.rs` 自动合并）；合并后 86 passed / 0 failed（assembly 单元 32，多出 1 条来自 master 的 WP-S9），基线 63 条测试名 `missing_from_merged=0`；合并后 `fmt --check` exit 0、clippy `-D warnings` exit 0 | `cargo test -j 1 -p aether-assembly -p aether-lang`（`test_run_after_merge.log`） | **通过** |
| 底线自检（Lead 门禁前置） | `cargo fmt --all -- --check` → exit 0；`cargo clippy -j 2 -p aether-assembly -p aether-lang --all-targets -- -D warnings` → exit 0；`cargo check -j 1 -p aether-app -p aether-mcp -p aether-decompiler` → exit 0（下游仍编译） | 见 `fmt_check.log` / `clippy_crates.log` / `check_dependents.log` | **通过** |

证据文件（同目录）：`criteria_green.log`（三条逐条 `--exact` 绿）、`test_run_after_fix.log`（全量绿）、`proven_red_baseline.log`（红）、`proven_red_baseline_probe.log`（行为红）、`test_name_ledger.txt`、`baseline_suite_master.log`。

## 3. proven-red（commit / 用例 / 修复前输出摘要）

| 用例 | 修复前 commit | 退出码 | 修复前输出（摘要） |
|---|---|---|---|
| `three_part_assembly_bom_has_masses` | `39765f1`（仅测试提交；产品代码=master `cd3e41b`） | 101 | `error[E0432]: unresolved import aether_assembly::assembly` / `error[E0433]: cannot find module or crate aether_lang` / `error[E0432]: unresolved import aether_assembly::mates::MateSatisfaction` → 无 BOM/质量产品入口，witness 无法链接。 |
| `unsatisfied_mate_reports_reason` | `39765f1` | 101 | 同上（无 `MateSatisfaction`：基线没有任何逐约束满意度/原因通道）。 |
| `assembly_step_has_one_solid_per_part` | `39765f1` | 101 | 同上（无装配 STEP 出口；WP-S11 的体/壳分区只在 kernel 层存在，没有把 N 个定位零件写成 N 体的入口）。 |
| 行为探针（非提交，临时 worktree `cd3e41b`） | `cd3e41b`（master 原样） | 101 | `panicked: RED on baseline: an assembly module with part(...) declarations must parse: CompilerDiagnostic { message: "Unexpected top-level token 'part'", line: 6, col: 1, suggestion: "Expected @param, param, sketch, surface, or let statement." }` → 基线的 DSL 连装配入口都不存在。 |

结构化记录：`proven_red.json`。三条判据的“红”是本 WP 的 M 类能力缺失（产品入口不存在）→ 编译级红 + 行为级红双重记录；没有用“删测试/降断言”制造红或绿。

## 4. 影响面（改了哪些文件 / 既有测试 / 契约）

改动文件（合并后 `git diff --stat master..HEAD`：**10 files, +2202/−3**）：
`crates/aether-lang/src/ast.rs`、`parser.rs`、`evaluator.rs`；`crates/aether-assembly/src/assembly.rs`（新，815 行）、`mates.rs`、`lib.rs`、`Cargo.toml`；`Cargo.lock`（+1 条 `aether-assembly → aether-lang` 依赖边，无版本变化）；测试新增 `crates/aether-assembly/tests/wp_d2_assembly.rs`（761 行）、`crates/aether-lang/tests/wp_d2_assembly_dsl.rs`（192 行）。另有证据目录 `docs/evidence/waves/WP-D2/**`。

- **既有测试**：0 条被修改（`git diff cd3e41b..4b19e26 -- '*tests*'` 只涉及两个新文件；红提交后仅对新 witness 自身做过两处修正：补 `GeometryKernelTrait` import、把“同件号”用例改成不同实例名 + `part_number=`，并在 §5 记录）。0 条断言被放宽、0 条被跳过、0 条容差被改。
- **契约**：未触碰。`git diff cd3e41b -- crates/aether-contracts docs/evidence/T15.0b_contract.md` 为空；新字段只加在 `aether-assembly::mates::BomItem`（非契约结构）上，且 `serde(default)` 保持旧 JSON 反序列化兼容。
- **kernel**：0 行改动；复用 `HybridGeometryKernel::get_solid/read_step/solid_metrics`、`step_io::{validate_step_exportable_solid, StepPart21Writer}`、`brep::boolean_brep_with_diagnostics`、`exact_features::translate_brep_solid`（均为既有 pub API）。
- **tools/gate_s**：0 行改动（红线）。`aether-assembly → aether-lang` 新依赖不构成循环（lang 不依赖 assembly）。
- **收尾合并**：`master` 在本 WP 期间推进到 `67224f2`（WP-S9：`dfm.rs`/`mcp`/`evaluator.rs` 等）；`git merge master` 干净（`evaluator.rs` 自动合并），合并提交 `9921f6a`。合并后套件 86 passed / 0 failed、fmt/clippy 门通过，证据见 `test_run_after_merge.log`、`fmt_check_after_merge.log`、`clippy_after_merge.log`。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **M01 仍是 partial（not_covered 的那一半）**：WP-D2 只做 V3 划定的“入口子集 + BOM”，没有装配树/约束编辑/DOF 诊断/约束求解器（V3 明确属 WP-I3）。因此 `mate` 的行为是“测量 + 显式原因”，不是“求解到满足”：模型必须自己声明已满足的位姿；任何 unsatisfied 都会如实报告而不会偷偷移动零件。若 Lead 要求“能自动满足 mate”，那是 WP-I3，不在本 WP 判据内。
2. **任务书称 master 已含 WP-D3（干涉窄相），但实测 `master@cd3e41b` 不含**：`git merge-base --is-ancestor 837df17 master` = NOT ancestor（D3 在 `task/WP-D3` 分支）。WP-D2 的判据/代码不依赖 D3；BOM 与装配导出不输出干涉结论，也不伪造干涉字段。合并顺序请 Lead 明确：按 V3 依赖表 D3 是 D2 前置，当前 D2 分支基于无 D3 的 master。
3. **`part(file = ...)` 的边界**：走内核既有 `read_step`（本引擎自己写出的 Part 21 子集：`MANIFOLD_SOLID_BREP`/`FACETED_BREP` 的解析重建）；任意第三方 STEP 的完整导入仍是 WP-D5，失败时错误信息显式写出该边界，不会把“读不了”当“零件为空”。
4. **装配 STEP 是扁平复合体**：定位后的零件做 disjoint union 再按连通体写 `MANIFOLD_SOLID_BREP`（因此 3 个分离件 = 3 体）。若零件在装配中相接触/重叠，它们会合并成更少的连通体——这是几何真相，`AssemblyStepExport::body_count` 报告真实体数，不会伪称 N 件 N 体。AP242 产品层级装配导出（`compile_assembly_to_stp_string`）存在但本判据要求“每零件一个 MANIFOLD_SOLID_BREP / 复用 S11”，故未采用；若要层级装配文件，是另一个 WP。
5. **Gate-S 草案不能立刻运行**：需要 Gate-S owner 给 driver 加 `assembly` op、给 model.py 加 BOM/mate/装配体数量断言（`case_change_record.json` 已写清 needed_driver/assertions）。在 instrument 之前，这 4 条不得计 PASS/REFUSED。是否让 Gate-S owner（或 WP-X1）现在接这 4 条，请 Lead 决策。
6. **材料密度表是 nominal handbook 值**（已写入代码文档与 BOM 的 density_note）：只覆盖钢/不锈钢/铝/黄铜/铜/钛；未知材料必须显式 `density=`，否则 Err。若 Lead 要求更严格（例如用材料库 ID 而非名字），属 WP-I6 标准件/材料库范畴。
7. **`part(...)` 只支持 `at = [x,y,z]` 平移定位**（不支持旋转位姿）：WP-D2 子集不带旋转；`rotate=` 之类参数会被当作未知参数显式报错，不会静默忽略。若需要旋转定位，需要有意扩展（涉及装配模型/STEP 变换），建议并入 WP-I3 或另开小 WP。
