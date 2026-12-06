# WP-D2 独立审查报告（REVIEW.md）

> 审查者：`rev-d2`（独立审查代理，无项目历史记忆）· 日期：2026-12-06
> 对象：分支 `task/WP-D2`（worktree `G:/newcad/.worktrees/WP-D2`），tip **5236e5f**；任务书基线 `master = 67224f2`
> ⚠ 审查时实测 `master` 已推进到 **c75b893**（WP-D3 已并入），见 P2。
> 环境：Windows / Git Bash，cargo 1.99.0，`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D2`，`cargo -j 1`，输出全部先写文件再读。
> 红线遵守：未提交；未改产品代码/测试（破坏性验证的临时 hunk 已逐字节还原并用 `git hash-object` 对 HEAD blob 复核，见 ③）。

---

## ① 判定：**有条件可信**（2 个阻塞条件 + 3 个非阻塞条件）

三条声称判据本身是**真做出来了**：代码路径正确、测试是真断言、独立复跑全绿、破坏性回注逐条变红、恢复后复绿。M01/M02 的报数口径（M01 仍 partial、无 DOF 求解器）如实，未把 partial 写成完整。但**不能按当前证据原样合并**：分支基线已过期且与新 master 冲突（P2），另有一处未披露的“静默丢弃装配声明”回归（P1）。

### 可信部分（根因证据）

1. **BOM 质量确实走 WP-D1 通道，不是自算。**
   `crates/aether-assembly/src/assembly.rs:349-354` 先 `kernel.solid_metrics(handle)` 再 `SolidMetricsContract::mass_properties_at(density)`；公式在契约里唯一实现：`crates/aether-contracts/src/lib.rs:319-325` `mass_kg = volume_mm3 × 1e-9 × density`。`assembly.rs:363-365` 只是把 `properties.volume_mm3 / properties.mass_kg` 抄进 `AssemblyPart`，没有第二套体积×密度实现。
   无材料默认 7850 且标假设：`assembly.rs:529-537` 返回 `DEFAULT_MATERIAL_DENSITY_KG_M3`（契约 `lib.rs:262`）+ `MaterialDensitySource::AssumedDefault` + note 明写 assumption；未知材料未给 `density=` 时是显式 `Err`（`assembly.rs:517-527`），不会静默按 7850 计。
   手算复核：80 000 mm³×1e-9×7850 = **0.628 kg**；20 000→**0.157 kg**；4 500→**0.035325 kg**；合计 **0.820325 kg**，与判据声称一致（测试 `wp_d2_assembly.rs:151-177` 以 1e-6 相对误差断言闭式恒等式 + 0.820325）。
   BOM 聚合（同件号 quantity/总质量、材料/密度/单位体积冲突→Err）在 `assembly.rs:543-601`；重复件号聚合由 `bom_quantity_groups_repeated_part_numbers` 覆盖。

2. **`unsatisfied_mate_reports_reason` 是“测量+原因”，没有偷偷求解。**
   构建路径（`assembly.rs:430-432`）只调 `evaluate_mate_satisfaction_with_tolerances`；其内部 `mates.rs:349-367` → `measure_mate_residuals`（`mates.rs:328-333`）**clone 一个图**再 `mate_pass(false)`（`mates.rs:404-597`），`apply=false` 时全部分支只读不写（`mate_pass` 里的旋转/平移都在 `if apply` 内），`solve_mates` 在构建路径上无调用。`assembly.rs:372-391` 只按模型声明位姿建图，不移动零件。
   残差算法与既有求解器同口径：coincident=两点距离（`mates.rs:412-422`）、offset=沿 A 法向的平面间距偏差（`mates.rs:454-487`）、angle=角度差×50 mm 杠杆（`mates.rs:558-592`，常量 `ANGLE_RESIDUAL_LENGTH_MM=50`，`mates.rs:8`）、parallel=叉积模×10 mm 杠杆（`mates.rs:488-507`）。不满足时 reason 必含约束种类/残差/容差/两个零件名并明写无 DOF solver（`mates.rs:369-397`）。
   测试 `wp_d2_assembly.rs:255-339` 覆盖：残差 40.0（1e-9）、未满足、reason 关键字、**零件 B 位姿保持 [0,0,40]**、同模型加 offset 40 mm 判满足。与“V3 不含 DOF 求解器”一致。

3. **3 件 STEP 出 3 个 MANIFOLD/3 个 CLOSED_SHELL，且逐体体积可反解；复用 WP-S11，不是另写一套。**
   `assembly.rs:194-268` 的 `export_step`：按 `at` 平移（`translate_brep_solid`）→ `boolean_brep_with_diagnostics(..., BooleanUnion)` 合成 → `validate_step_exportable_solid` → `StepPart21Writer::compile_brep_solid_to_stp_with_honesty`（`crates/aether-kernel/src/step_io.rs:666-708`）→ 精确路径走 `step_io.rs:544` 的既有写出器，其中 `step_io.rs:940-954` 调 **WP-S11 的** `partition_exact_brep_shells`（`crates/aether-kernel/src/brep.rs:2206-2241`）做到“一连通体一 CLOSED_SHELL / 一 MANIFOLD_SOLID_BREP”。本分支对 `crates/aether-kernel/**` **0 行改动**，没有复制/重写写出器。
   降级即拒绝：union 回落网格（`assembly.rs:220-229`）或写出器 `honesty.degraded`（`assembly.rs:242-251`）都返回 `Err`，不允许 faceted 冒充 exact。`body_count/shell_count` 由实际文本统计（`assembly.rs:253-254`）。
   测试 `wp_d2_assembly.rs:465-523` 断言 3/3、非降级 `ManifoldSolidBrep`，并用“逐体遮蔽后再解析”`step_body_volumes`（`:447-463`）从 STEP 字节反解体积 {1000, 3375, 8000}（1e-9）——与 10³/15³/20³ 盒一致。

4. **附加诚实性检查**
   - M01 仍 partial：REPORT §5.1（`REPORT.md:55`）明写无装配树/约束编辑/DOF 诊断/求解器，`mate` 是“测量+显式原因”，并注明“若要自动满足 mate 属 WP-I3”。未发现把 partial 说成完整。
   - `part(file=...)` 走内核 `HybridGeometryKernel::read_step`（`crates/aether-kernel/src/tessellator.rs:969-992`，`StepPart21Parser` + 空体显式拒绝），测试用引擎自己 `write_step` 出的文件做往返（`wp_d2_assembly.rs:552-598`）；错误信息明写“完整第三方 STEP 导入是 WP-D5”（`assembly.rs:483-489`）。未越权冒充 M04/D5。
   - 新增 22 条测试逐条读过，均为真断言（无 `assert!(true)`、无 ignore/smoke）：3 条 assembly 单元 + 13 条 `wp_d2_assembly.rs` + 6 条 `wp_d2_assembly_dsl.rs`，与 `test_name_ledger.txt` 的 22 条一一对应。
   - 改动面合规：`git diff master...HEAD --name-status` 仅 15 个文件，全部落在允许集（`crates/aether-lang/**`、`crates/aether-assembly/**`、`Cargo.lock`、两个新测试文件、`docs/evidence/waves/WP-D2/**`）；`crates/aether-contracts`、`crates/aether-kernel`、`crates/aether-kernel-occt`、`tools/gate_s`、`docs/evidence/T15.0b_contract.md` 均 **0 改动**。既有测试文件 0 修改/删除/ignore；全 diff 仅 3 行内容删除，全部是被替换掉的 2 行 import 与 1 行 parser 错误提示字符串，无断言被删/放宽。
   - proven-red 结构可信：`39765f1` 只加 2 个测试文件（父提交 `cd3e41b`），且该父提交 `crates/aether-assembly/src/lib.rs` 无 `pub mod assembly`、`Cargo.toml` 无 `aether-lang` 依赖、`parser.rs` 无 `part` 分支——测试引用的产品符号在修复前不存在，编译红是必然的；另有基线 parser 行为探针日志（`proven_red_baseline_probe.log`）。

### 阻塞条件（合并前必须处理）

- **B1（P1，中高）**：新 DSL 声明在既有产品入口被**静默忽略**，REPORT 未披露。parser 现在全局接受顶层 `part(...)`/`mate(...)`（`crates/aether-lang/src/parser.rs:309-315`），但产品求值入口只遍历 `module.features`（`crates/aether-lang/src/evaluator.rs:234`），从不读取 `module.parts/mates`；`/api/evaluate`（`crates/aether-app/src/server.rs:47-70` → MCP）与 MCP `aether_apply_code_patch`（`crates/aether-mcp/src/tools.rs:1102-1109`）因此会**返回成功**，而装配声明被静默丢弃。MR 之前同一输入是显式 parse error（`proven_red_baseline_probe.log` 的 `Unexpected top-level token 'part'`）。这违反“做不到必须显式错误/显式降级”的诚实红线，属本 MR 引入的回归。修法很便宜：单件求值入口对 `!module.parts.is_empty() || !module.mates.is_empty()` 显式 `Err`（提示走 `build_assembly` / 尚无装配工具），或把 `build_assembly` 接到一个 MCP/HTTP 入口；最低限度 REPORT §5 必须披露并由 Lead 明示接受。
- **B2（P2，流程/合并）**：**master 已漂移，当前不能直接合并，且 86-pass 证据已过期。** 审查时 `git rev-parse master = c75b893`（WP-D3“干涉窄相”已并入），分支只 merge 了 `67224f2`；`git merge-tree --write-tree 5236e5f c75b893` 报 **`crates/aether-assembly/src/mates.rs` content conflict**。三路 `git merge-file` 复核：冲突**只有文件头 import 块**（ours `use aether_contracts::MaterialDensitySource;` vs theirs `use crate::interference::{...}`），解冲突保留两行即可，其余 hunk 自动合并；但合并后必须重跑 `-p aether-assembly -p aether-lang`（新增 WP-D3 的 `wp_d3_interference.rs`/mates.rs 单元测试，86 这个数会变）并刷新证据。注：V3 依赖表里 D3 本是 D2 前置，REPORT §5.2 当时称 master 无 D3，现在情况已反转为“新 master 含 D3、分支未含”。

### 非阻塞条件

- **C1（P3，低-中）**：V3 §3 “四件套”第 4 件（可运行 Gate-S 用例 `cases/<WP>_*.json`）未交付：只给了 `gate_s_case_draft.json`，且 `instrumentation_status=draft_blocked`（driver 无 `assembly` op、model 无断言族）；`case_change_record` 放在 `waves/WP-D2/` 而非既有 `docs/evidence/gate_s/case_change_records/` 约定位置（受写范围限制，可理解）。报告报 `0/0/0/4` 且声明草案不计比例，是诚实的；但需 Lead/Gate-S owner（WP-X1）决定是否现在接这 4 条，否则该 WP 的 Gate-S 交付不算完成（与 WP-D1 先例不同：D1 曾用 v2 仪器在临时副本实跑 draft）。
- **C2（P4，低）**：报数口径有歧义。`REPORT.md:4` 给 `fixed=1 / resolved=1 / not_covered=1`，而同句写“在册范围 2 条：M01 partial、M02 full”。若 `fixed/resolved` 都记给 M02（full）、`not_covered` 记给 M01 剩余半，则是保守且与 WP-D1 先例一致；但三个数对应的条目没写出映射，建议补一句（M01 的已做半不要记 fixed）。三数同时出现这一形式要求已满足，未发现“把 partial 说成完整”。
- **C3（P5，低）**：`proven_red.json:3` 与 `gate_s_case_draft.json` 的 `register_ids` 含 **M07**，M07 属 WP-D1（REPORT 正文已写“不重复计入”）。建议标成“依赖引用，不计覆盖”，避免被读成 WP-D2 宣称 M07。

---

## ② 判据复跑表（本审查在 tip 5236e5f 上独立执行）

| # | 判据 | 命令（`-j 1`，CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D2） | 实测 | 退出码 |
|---|---|---|---|---|
| 1 | 全量套件 | `cargo test -j 1 -p aether-assembly -p aether-lang` | **86 passed / 0 failed**（分目标：assembly 单元 32 + `wp_d2_assembly` 13 + lang 单元 11 + `wp_d2_assembly_dsl` 6 + `wp_k2` 5 + `wp_k6` 7 + `wp_k6_contract` 2 + `wp_s11_multi_body_export` 1 + `wp_s2_fake_features` 1 + `wp_s6_param_validation` 8；doc-tests 0） | 0 |
| 2 | `three_part_assembly_bom_has_masses` | `cargo test -j 1 -p aether-assembly --test wp_d2_assembly -- --exact three_part_assembly_bom_has_masses` | `test ... ok`，1 passed / 0 failed | 0 |
| 3 | `unsatisfied_mate_reports_reason` | 同上 `-- --exact unsatisfied_mate_reports_reason` | `test ... ok`，1 passed / 0 failed | 0 |
| 4 | `assembly_step_has_one_solid_per_part` | 同上 `-- --exact assembly_step_has_one_solid_per_part` | `test ... ok`，1 passed / 0 failed | 0 |
| 5 | 底线自检（可快跑部分） | `cargo fmt --all -- --check` | 无输出 | 0 |

补充对报告的核对：
- REPORT 声称合并后 **86 passed / 0 failed**，实测一致；声称的三条判据逐条 `--exact` 绿，实测一致。
- 声称的质量 0.628/0.157/0.035325、总 0.820325 kg，手算与测试断言一致；残差 40 mm > 容差 1e-3 mm，一致；3 件 3 MANIFOLD/3 CLOSED_SHELL、体积 {1000,3375,8000}，一致。
- 声称的 proven-red：`39765f1` 的父提交缺新 API（结构核对见 ①），作者日志 `proven_red_baseline.log`（exit 101 编译红）与 `proven_red_baseline_probe.log`（parser 行为红）记录自洽（未独立复跑，见 ⑤）。
- 既有测试 0 缺失：diff 中既有测试文件零改动，新增测试 22 条与 ledger 完全对应；我复核了 `wp_d2_assembly.rs` / `wp_d2_assembly_dsl.rs` 全部断言内容，无 smoke/占位。

证据文件（本审查产生，均在 `G:/Users/zsfzr/AppData/Local/Temp/rev-d2/`，未入仓）：`full_suite.log`、`criteria_rerun.log`、`final_suite.log`、`final_criteria.log`、`destructive_A/B/C.log`。

---

## ③ 破坏性验证记录（回注→变红→还原→复绿）

三个 hunk 均在 worktree 内临时注入，**测试跑完立即还原**；还原后 `git hash-object <file>` 与 `git rev-parse HEAD:<file>` 逐字节一致（`assembly.rs`=0cf6563…，`mates.rs`=80714b9…），`git status --porcelain` 为空，再跑全量 86 passed 复绿。

| # | 被回注的 hunk（文件:行） | 破坏内容 | 对应判据 | 实测结果（红） | 还原后 |
|---|---|---|---|---|---|
| A | `crates/aether-assembly/src/assembly.rs:364` | `mass_kg: properties.mass_kg` → `mass_kg: 0.0`（伪造零质量） | `three_part_assembly_bom_has_masses` | **FAILED**（exit 101）：`wp_d2_assembly.rs:34` `closed-form mass volume × density: observed 0, expected 0.035325 (relative error 1e0 > 1e-6)` | 绿 |
| B | `crates/aether-assembly/src/mates.rs:421`（coincident 分支） | `err.norm()` → `0.0`（抹掉 mate 残差） | `unsatisfied_mate_reports_reason` | **FAILED**（exit 101）：`wp_d2_assembly.rs:264` `a 40 mm residual at 1e-3 mm tolerance is not satisfied`（残差被改成 0 → 判 satisfied） | 绿 |
| C | `crates/aether-assembly/src/assembly.rs:215` | 在 `let mut compound = positioned.remove(0);` 后插 `positioned.clear();`（不再并入其余零件 → 导出退化为单体） | `assembly_step_has_one_solid_per_part` | **FAILED**（exit 101）：`wp_d2_assembly.rs:490` `M01/M02: a three-part assembly exports THREE MANIFOLD_SOLID_BREP (one per part), got 1`（left: 1, right: 3） | 绿 |

还原后复跑：`cargo test -j 1 -p aether-assembly -p aether-lang` → **86 passed / 0 failed（exit 0）**；三条判据 `--exact` 各自 `ok`（exit 0）。**三个判据都不是“恒真测试”，各自能证明它声称的事。**

补充说明（证明力边界）：判据 1 断言的是“数字=闭式解+1e-6”，因此理论上把 `props.mass_kg` 换成同公式自算仍会绿；但“是否真走 WP-D1 通道”由代码审查确证（`assembly.rs:349-354`，且 `material_density_provenance_is_honest` 另测了钛密度场景）。判据 3 只断言 3 体+逐体体积，不直接断言零件精确位姿（见 P9）。

---

## ④ 问题清单（按严重度；文件:行号指本分支 tip 5236e5f）

**P1（阻塞，中高）装配声明在既有产品求值入口被静默丢弃。**
`crates/aether-lang/src/parser.rs:309-315` 全局接受 `part/mate`；但 `crates/aether-lang/src/evaluator.rs:234` 只遍历 `module.features`，`evaluator.rs:174-180/326-332` 也只发布 `let` 的 solids，**没有任何对 `module.parts/mates` 的拒绝或处理**。产品入口：`crates/aether-app/src/server.rs:47-70`（`/api/evaluate`）→ `crates/aether-mcp/src/tools.rs:1102-1109`（`aether_apply_code_patch`：parse→evaluate）→ 成功返回、装配声明消失。修复前该输入是显式 parse 错误（`docs/evidence/waves/WP-D2/proven_red_baseline_probe.log` 第 16 行）。建议：单件求值路径对装配模块显式 `Err`（给替代路径），或接线到 `build_assembly`；并在 REPORT §5 披露。

**P2（阻塞，流程）分支基线过期 + 与新 master 冲突。**
`git rev-parse master` 实测 **c75b893**（≠任务书 67224f2），分支 `merge-base master HEAD = 67224f2`；`git merge-tree --write-tree 5236e5f c75b893` → `crates/aether-assembly/src/mates.rs` conflict。冲突范围（三路 merge-file 复核）只有 import 块：ours `assembly/mates.rs:1` 的 `use aether_contracts::MaterialDensitySource;` vs theirs 的 `use crate::interference::{...}`，保留两行即可。合并后需重跑 assembly/lang 套件（WP-D3 新增测试会改变 86 这个数）并刷新 `REPORT.md` 的合并后证据；现有 86-pass 不覆盖合并树。

**P3（非阻塞，低-中）Gate-S 四件套第 4 件未真正交付。**
`docs/evidence/waves/WP-D2/gate_s_case_draft.json` 4 条全 `instrumentation_status=draft_blocked`（`tools/gate_s` 写范围外），仓库无 `cases/WP-D2_*.json`；`case_change_record` 放在 `waves/WP-D2/` 而非 `docs/evidence/gate_s/case_change_records/`。报告如实写 `pass/refused/lie/unknown = 0/0/0/4`、草案不计比例，未造假；但按 V3 §3 严格口径该交付未完成，需 Lead/Gate-S owner 决定。

**P4（非阻塞，低）报数映射未写清。**
`REPORT.md:4`：`fixed=1 / resolved=1 / not_covered=1` 对应“在册 2 条（M01 partial、M02 full）”。建议显式写映射（如 fixed=resolved=M02、not_covered=M01 剩余半，M01 已做半不记 fixed），否则易被读成 2 条里 fixed+resolved 重复计数。

**P5（非阻塞，低）M07 出现在本 WP 的 register_ids 里。**
`proven_red.json:3` 与 `gate_s_case_draft.json` 的 `register_ids` 含 M07（属 WP-D1）。正文已声明不重复计入，建议在 JSON 里标“仅依赖引用”。

**P6（低）offset mate 的“满足”不校验法向朝向，与求解路径语义不同。**
测量分支（`crates/aether-assembly/src/mates.rs:454-487`，`apply=false` 时只用 `na` 算 `cur_d=(ob-oa)·na`，不用 `nb`）把“同向法向、间距=目标”判为 satisfied；而同一分支 `apply=true` 会先把 `nb` 转到与 `na` 反平行。测试 `wp_d2_assembly.rs:316-329` 正是按“同向法向 + 40 mm 间距 = satisfied”写死。WP-D2 无求解器时这作为“测量口径”可接受，但 WP-I3 接求解器时 satisfaction 语义会变，建议在文档/后续 WP 里显式定义并统一。

**P7（低）同一几何源写两次时静默取最后一个，不报错。**
`crates/aether-lang/src/parser.rs:356/366/375` 的 `arg1/solid/file` 都是直接覆盖 `inline`/`file`，冲突只在 `:400-...` 同时存在 inline 与 file 时检查；`part("A", solid = a, b)` 这类“命名+位置各写一次”不会报错（后者静默覆盖前者）。`mate` 的 `arg2` 与 `type =` 同样（`parser.rs:441`）。建议对“几何源/类型被声明两次”直接报错。

**P8（低）BOM 行不带 D17 的 accuracy 字段。**
`AssemblyPart.mass_accuracy`（`crates/aether-assembly/src/assembly.rs:124-125`，来自 `mass_properties_at`）在 `build_bom`（`assembly.rs:578-592`）被丢掉；`BomItem`（`mates.rs:136-163`）只有 density_source/note，没有 `MassPropertyAccuracy`。判据不要求，但若 BOM 是产品面，D17 accuracy 声明目前只能从内部结构读到。

**P9（信息）导出零件的精确位姿未被断言。**
`wp_d2_assembly.rs:465-523` 只验证 3 体、逐体体积；`at` 平移的量/符号写错但零件仍互不相交时测试仍绿（3 体只能证明“分离”，不能证明“在声明的坐标”）。建议补一条 bbox 断言（不属于本次合并的阻塞项）。

**P10（信息）只跑了默认（解析）后端。**
WP-D2 的 assembly 构建/导出测试全部 `HybridGeometryKernel::new()` 默认后端，未跑 `--features occt`；写出器本身与后端无关，但“两后端都符合声明”这一点未验证。

**P11（信息）依赖方向与产品面。**
`crates/aether-assembly/Cargo.toml:13` 新增 `aether-lang` 依赖（无环：lang 不依赖 assembly），使 assembly 依赖 DSL/parser；同时 `build_assembly` 在非测试代码中**无其他调用者**（`grep build_assembly` 仅 tests/assembly.rs），即目前只有库入口 + DSL 语法，没有 MCP/HTTP 装配入口。REPORT 如实把 M01 记为 partial，不构成阻塞，但“产品入口”这一层实际未接。

**P12（信息）两处错误路径测试断言偏宽。**
`wp_d2_assembly.rs:616-634`（未定义 inline solid：接受 parse 错或 build 错二选一、错误文本 OR）与 `:650-659`（同时给 solid/file：只要求消息含 “solid” 或 “file”）。是真断言但偏宽松，未影响既有测试。

---

## ⑤ 无法验证处（明确写“未验证”，不猜）

1. **proven-red 未独立复跑**：只核对了提交结构与日志自洽（`39765f1` 父 `cd3e41b` 无 assembly 模块/aether-lang 依赖/parser 无 part；测试引用缺失符号→编译红），未在 `cd3e41b` 上重跑作者的两份日志（该 worktree 已不存在）。
2. **与当前 master（c75b893）合并后的树未构建/未跑测试**：本审查只做了 `merge-tree`/三路 merge-file 冲突定位（结论：仅 import 块冲突），未实际解冲突构建；因此“合并 WP-D3 后 WP-D2 测试仍绿”**未验证**。
3. **clippy 未独立复跑**：报告引用 `clippy_crates.log` / `clippy_after_merge.log`（作者记录 exit 0），本审查只复跑了 `cargo fmt --all -- --check`（exit 0）。
4. **MCP/HTTP 端到端未运行**：P1 的“静默丢弃”结论来自代码路径（parser 接受 → evaluator 只遍历 features → MCP evaluate 返回成功），未起服务实发请求复现；未跑 OCCT 特性构建、Gate-S 全量、全 workspace 测试。
5. **第三方 STEP 导入边界未验证**：`part(file=...)` 只验证了“引擎自写 STEP 往返 + 非 STEP 明确拒绝”，任意第三方 STEP 的失败模式属 WP-D5，本审查未测。
6. **材料密度 nominal 表的物理正确性未验证**：只核对了 7850 与钛 4430 的量级和来源标注，未核对手册数值的选型依据。
7. **M01/M02 的 register.json 状态未由本 WP 更新**（仍 open/partial/full）：该文件属计划层维护，本分支未改（符合红线），覆盖结论最终由 Lead 判定。
