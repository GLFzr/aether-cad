# WP-D1 报告（质量/惯量/密度，M07）

- 分支：`task/WP-D1`（worktree `G:/newcad/.worktrees/WP-D1`）
- 原始基线：`e915490`（= 当时的 master，含 WP-S1 / WP-S5）；**审查后已 merge master `8fffb25`**（合并提交 `d3c0a3d`），本报告 §2 的门禁数字全部产自合并树。
- 测试提交：`3da64d8`（只加测试与证据，产品代码仍是基线 e915490）
- 修复提交：`e51515c`；审查返工提交：本文件所在提交（B1/B2/B3 + 非阻塞项，父提交 `d3c0a3d`）
- 证据目录：`docs/evidence/waves/WP-D1/`（proven_red.json、前后日志、两构建 live HTTP 探针、Gate-S 报告、v2 仪器 draft 用例运行结果）
- 审查记录：`docs/evidence/waves/WP-D1/REVIEW.md`（Lead 审查，含 B1/B2/B3 与 N1–N7）

## 1. 做了什么（逐条对应 §4.4 WP-D1 动作 + 审查返工）

| 动作 | 落地 |
|---|---|
| 1. `ConstructiveStepSnapshot` 增加质量字段 | 新增 `density_kg_m3`、`mass_kg`、`inertia_world_origin_kg_m2`（世界原点 3×3，kg·m²）、**`inertia_components_kg_m2`（同一张量的 6 分量扁平化 `[Ixx,Iyy,Izz,Ixy,Ixz,Iyz]`，供 Gate-S 等机器断言）**、`mass_property_accuracy`、`mass_property_note`、`density_source`（全部 `#[serde(default)]`，旧快照 JSON 仍可反序列化）。转换集中在 `aether-contracts`：`mass_kg = volume_mm3 × 1e-9 × density_kg_m3`、`inertia[kg·m²] = I_unit[mm⁵] × 1e-15 × density_kg_m3`。**解析后端没有二阶矩积分器 → `inertia = null` + 明确 reason（D5：未知不等于零矩阵）**，体积是闭式精确值，质量照常精确。 |
| 2. OCCT 真 B-Rep 体积/质心/惯量 | 复用既有 `SolidMetricsContract`（cadrum/OCCT BRepGProp 的 `volume/center/area/inertia`，世界原点、单位密度 mm⁵），产品层乘密度换算到 kg / kg·m²，accuracy 标 `BrepIntegration`；解析后端标 `AnalyticVolumeOnly`。两条路径都在 `SolidMetricsContract::mass_properties_at` 一处实现，MCP 与 snapshot 共用。 |
| 3. MCP 新增工具 | `aether_mass_properties`（第 25 个工具）：返回 `volume_mm3 / centroid_mm / density_kg_m3 / density_source / mass_kg / inertia_world_origin_kg_m2 / inertia_components_kg_m2 / inertia_components_order / inertia_unavailable_reason / accuracy{source,density,volume_and_centroid,inertia} / units`；`aether_apply_code_patch` 增加可选 `density_kg_m3`（省略=沿用，null=回到默认材料；显式赋值/清空都会清 DAG 缓存，避免快照复用旧材料）。 |
| 4. snapshot 序列化 / server 响应 | 字段随 `ConstructiveStepSnapshot` 序列化，`POST /api/evaluate` 响应里的每个 snapshot 直接可见（两构建 live 探针见 §2/§3）。`crates/aether-app/src/server.rs` 未改（serde 自动带出，遵守“只加响应字段”）。 |
| 5. 单位写清 | `aether-contracts` 文档注释 + 常量 `MM3_TO_M3`、`UNIT_DENSITY_MM5_TO_KG_M2`；MCP 响应含 `units`（mass=kg、density=kg/m^3、length=mm、inertia=kg*m^2）+ 6 分量顺序说明；快照字段名自带单位。 |
| 附加：默认材料口径（B1，已获 Lead 裁决） | 无材料赋值时使用**文档化默认材料（结构钢 7850 kg/m³）**，并在 `density_source="AssumedDefault"` / `density_note` 明示“这是假设不是实测”；显式赋值 → `Assigned`。**三处自相矛盾的 “never assumes a material” 文档已全部改成与实现一致的新表述**（见 §5 B1）。 |
| 附加：Gate-S 用例（B2） | `tools/gate_s/**` 属 Lead/gate-fix 写范围，未直接修改；交付 `docs/evidence/waves/WP-D1/gate_s_case_draft.json`（带闭式惯量 oracle 的新用例）+ `docs/evidence/gate_s/case_change_records/WP-D1.json`（新增用例，非改既有断言），并已用 **v2 仪器**在临时副本上实跑该 draft：`PASS`（`gate_s_draft_case_v2_run.json`）。 |
| 附加：合并与重跑（B3） | `git merge master`（`8fffb25`）→ 合并提交 `d3c0a3d`，无冲突；在合并树上重跑默认 + OCCT 门禁（§2），并重跑与本次改动直接相关的 v2 draft 用例。 |

## 2. 完成判据自检（数字全部产自合并树 `d3c0a3d`）

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `box_100x80x50_density7850_mass_3p14kg` 绿（1e-9 rel） | `volume=400000.0 mm³`，`density=7850.0`，**`mass=3.14 kg`，rel=0.0**，centroid=[50,40,25]；`/api/evaluate` 快照同值；解析后端 inertia=null + reason；6 分量扁平字段为 null | `cargo test -j 1 -p aether-app -p aether-mcp`（默认） | **通过** |
| 2 | `inertia_world_origin_consistent` 绿（平行轴 + 闭式解） | OCCT 构建下（0.001 mm 圆角强制 OCCT 归属）：`Ixx=9.315333330166662e-3`、`Iyy=1.308333332934927e-2`、`Izz=1.716533332921290e-2`、`Ixy=-6.279999998788284e-3`、`Ixz=-3.924999998484921e-3`、`Iyz=-3.139999998788205e-3` kg·m²；闭式解 9.315333333333335e-3 / 1.308333333333334e-2 / …，最大相对误差 < 3.5e-10；平行轴 `I_world = I_cm + m(|c|²δ−ccᵀ)` 正反两向均验（反向残差 ≤1e-10 kg·m²，对称性 1e-15）；mass=3.1399999993940004 kg（rel 1.93e-10）；6 分量扁平化字段与 3×3 张量逐分量一致，且 `/api/evaluate` 快照的 6 分量与闭式解一致 | `cargo test -j 1 -p aether-app --features occt --test wp_d1_mass_properties -- --nocapture`（合并树） | **通过** |
| 3 | 两条都有 proven-red | 基线 `e915490`：默认 0 passed/3 failed、OCCT 0 passed/5 failed（两条验收用例都在其中），另有 baseline server live HTTP 探针（24 工具、无 mass 字段、Unknown tool） | 见 §3 | **通过** |
| 4 | `cargo test -j 1 -p aether-app -p aether-mcp` 全绿（合并树） | **87 passed / 0 failed**（aether-app **55** 含新增/改写的 4 条 wp_d1 测试，aether-mcp **30**，doc-tests 2；合并后 master 新增的测试也全绿） | 同左 | **通过** |
| 5 | 既有测试一个不少 + 无放宽 | 既有测试仅 2 条“精确计数断言”因新增工具由 24 改 25（见 §4），其余未动；无删除/skip/ignore，无容差变更；合并后 master 的测试全部保留 | — | **通过** |
| 6 | 解析后端无惯量必须 None/明确说明 | 默认 3 条 + OCCT 1 条负向对照：payload 中 `inertia_world_origin_kg_m2=null`、`inertia_components_kg_m2=null` + 非空 `inertia_unavailable_reason`，零矩阵/零向量永不出现 | 默认 + OCCT 两次运行 | **通过** |
| 7 | OCCT 特性门（合并树） | `-p aether-app -p aether-kernel -p aether-kernel-occt --features occt` → ****230 passed / 0 failed**（exit 0）**（含 6 条 wp_d1） | 证据 `suite_merged_occt_gate.txt` | **通过** |
| 8 | Gate-S WP 用例（B2 更正口径） | `B-H-mass` 是**真 PASS**（仪器比对 3.14 kg）；`B-H-inertia` 的 v1 PASS 是**空值假通过**（observed=null），**不再计入能力证明**，由本包新 draft 用例替代：v2 仪器上 `WP-D1-inertia-closed-form-occt` = **PASS**（闭式 6 分量，rel_tol 1e-6） | `python tools/gate_s/run.py --fast --builds occt --ids WP-D1 --binary-occt <merged occt binary> --no-coverage`（临时副本，不写 tools/gate_s） | **通过（新的数值证据）** |
| 9 | 合并树编译/测试（B3） | `cargo check -j 1 --workspace --all-targets` = 0 error（默认与 `--features occt` 各一遍）；上面 #4/#7 为合并树实跑 | 见证据日志 | **通过** |

报数（V3 §1）：**fixed = 1（M07）**，**resolved = 1**，**not_covered = 0**（M07 `coverage=full`；F02 在 15A 已 fixed，本包不重复计）。

验收数值（闭式解对照）：

- 质量：`400 000 mm³ × 1e-9 m³/mm³ × 7850 kg/m³ = 3.14 kg`；解析与 OCCT 两后端实测均 3.14（解析 rel 0.0；OCCT rel 1.93e-10，来自强制 OCCT 的 0.001 mm 圆角，非算法误差）。
- 世界原点惯量（kg·m²，盒 [0,100]×[0,80]×[0,50]、m=3.14）：
  `Ixx=m(b²+c²)/3=9.3153333333e-3`、`Iyy=m(a²+c²)/3=1.3083333333e-2`、`Izz=m(a²+b²)/3=1.7165333333e-2`、
  `Ixy=−mab/4=−6.28e-3`、`Ixz=−mac/4=−3.925e-3`、`Iyz=−mbc/4=−3.14e-3`；实测与闭式解、与“质心张量 + 平行轴”均一致（<3.5e-10 rel）。
- Live HTTP（两构建，历史证据）：解析 build 无材料赋值时快照 `mass=3.14, density=7850, density_source=AssumedDefault, inertia=null, accuracy=AnalyticVolumeOnly`；OCCT build 同一情形 `inertia` 为真实 3×3 张量；显式 2700 kg/m³ 时 `mass=1.08`；非法密度 −5 被拒绝且无 mass 字段。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- 基线：`e915490b779d387531dd10b4fd48919c3d9cceb7`；测试-only 提交：`3da64d8`；修复：`e51515c`；审查返工前的证据提交：`d4e0a41`；合并：`d3c0a3d`。
- 测试用**只依赖产品入口的 JSON-RPC/HTTP 断言**编写（不引用新 API），因此在未修复基线上可编译、可运行、并且真红。

| 构建 | 命令 | 退出码 | 摘要 |
|---|---|---|---|
| 默认 | `cargo test -j 1 -p aether-app --test wp_d1_mass_properties` | 101 | `FAILED. 0 passed; 3 failed`；三条均 `aether_mass_properties answered a JSON-RPC error ... Unknown MCP tool 'aether_mass_properties'` |
| OCCT | 同命令 + `--features occt` | 101 | `FAILED. 0 passed; 5 failed`；两条验收用例都在其中（含 `inertia_world_origin_consistent`） |
| 基线 live server | `aether-app --serve 7994` + `python probe_red.py` | 0（探针本身） | `tools/list`: 24 工具、`mass_tool_present=false`；`/api/evaluate` 快照无 `mass_kg/density_kg_m3/inertia...`（控制量 volume=400000、centroid=[50,40,25] 正常）；工具调用返回 `Unknown MCP tool` |

修复后：同一测试 默认 4 passed / OCCT 6 passed（合并树上实测）；live 探针显示 25 工具、字段齐全、数值如上。原始日志：`test_run_before_fix_default.txt`、`test_run_before_fix_occt.txt`、`live_probe_before_fix.json`、`test_run_after_fix_default.txt`、`test_run_after_fix_occt.txt`、`live_probe_after_fix_{analytic,occt}.json`。

## 4. 影响面

**改动文件（产品/测试 13 个 + 证据目录）**

| 文件 | 改动 | 理由 |
|---|---|---|
| `crates/aether-contracts/src/lib.rs` | +330 行 | 质量属性类型/常量/换算、snapshot 6+1 字段（含 6 分量扁平化）、trait `set_mass_density_kg_m3`/`mass_density_kg_m3`（默认 Err/None，不支持的 kernel 显式失败）、mock 快照字段、**B1 文档一致化**、删除死代码 `as_str`/`impl Default` |
| `crates/aether-kernel/src/tessellator.rs` | +50 | 解析 kernel 的密度状态、snapshot 填充（inertia 恒 None+reason）、默认材料披露 |
| `crates/aether-kernel/src/auto_kernel.rs` | +13 | 密度 setter/getter 路由到两后端 |
| `crates/aether-kernel-occt/src/lib.rs` / `mesh.rs` | +30 / +40 | OCCT kernel 密度状态、B-Rep 二阶矩 → kg·m²、6 分量扁平化 |
| `crates/aether-mcp/src/tools.rs` | +220 | 新工具（含 6 分量与顺序）+ 密度接线 + DAG 缓存失效 + 默认材料披露 + **B1 文档一致化** |
| `crates/aether-mcp/src/server.rs` | +22 | 工具数 24→25、名称表 +1；测试内 snapshot 字面量补齐新字段 |
| `crates/aether-app/tests/wp_d1_mass_properties.rs` | 新增 780 | 4 条默认构建 + 2 条 OCCT 构建验收/诚实测试（含 B1 文档无关的密度参数/null 重置路径，N5）；OCCT 测试加既有 `occt_lock`（N2）；OCCT 构建断言 evaluate 快照的 6 分量（B2 产品面） |
| `crates/aether-assembly/src/{dfm,fea_lite}.rs`、`crates/aether-render/src/{headless_vlm,visual_diff}.rs` | 各 +7 | **唯一越出任务书写范围的地方**：4 处 `#[cfg(test)]` 辅助函数里的 struct 字面量，Rust 加字段即必须补齐（否则 workspace 测试编译失败）；只加 `None`，零断言变更。 |
| `docs/evidence/gate_s/case_change_records/WP-D1.json` | 新增 | B2：新增用例记录（不改既有断言），供 Lead/gate-fix 在 v2 冻结后并入 |
| `docs/evidence/waves/WP-D1/gate_s_case_draft.json` | 新增 | B2：带闭式惯量 oracle 的 draft 用例（v2 仪器实跑 PASS） |

**既有测试改动（2 条，均为“精确计数断言”）**：`aether-mcp/src/server.rs::test_mcp_tool_list_is_stable_and_structurally_valid`（24→25 且名称表 +1）、`aether-mcp/src/tools.rs::tool_count_and_names_are_stable`（24→25 且断言含新工具名）。断言仍是精确相等（不是放宽）；理由=新增第 25 个 MCP 工具。**无断言放宽、无删除/skip、无容差修改。**
**契约**：未改 `docs/evidence/T15.0b_contract.md`，未改任何 D1–D16 语义；新增类型在 `aether-contracts` 内。合并后 master 已带 D17 `contract_v3`（`AccuracyContract` 等）；本包质量通道的 `MassPropertyAccuracy` 与之并存（语义不同：本包描述“体积/质心/惯量怎么算出来的”，非 D17 的通用 accuracy 契约），统一词汇留待后续 WP（见 §5 N3）。
**Gate-S / W0**：未触碰 `tools/gate_s/**`、`docs/evidence/waves/W0/**`；Gate-S 用例/记录按 Lead 指定路径以 draft + record 形式交付。

## 5. 审查阻塞项处理（B1/B2/B3）与非阻塞项

### B1（已解决）默认材料口径：接受“文档化默认 7850 + assumed_default”，文档已与实现一致
Lead 裁决接受该口径，因此把三处自相矛盾的 “never assumes a material” 全部改为准确表述：
1. `crates/aether-contracts/src/lib.rs`（`NO_DENSITY_ASSIGNED_REASON` 文档+字符串）：改为“本导出路径未收到密度时 mass 留空；产品工作区无材料赋值时使用文档化默认材料（结构钢 7850 kg/m³）并标注 `density_source=assumed_default`”。
2. `crates/aether-contracts/src/lib.rs`（`set_mass_properties` 文档）：改为“调用方传显式密度，或在无材料时传 `DEFAULT_MATERIAL_DENSITY_KG_M3` + `AssumedDefault`（产品工作区总是后者，假设在 `density_source`/`density_note` 可见）”。
3. `crates/aether-mcp/src/tools.rs`（`aether_mass_properties` 分支注释）：改为“密度来自参数、工作区赋值，或（两者都没有时）文档化默认材料，并在 payload 标 `density_source=assumed_default`，不把假设呈现为实测材料”。
另外同步修正了 `density_kg_m3` 字段文档（不再声称产品路径可为 `None`）、`aether_apply_code_patch` 的 null 语义注释、解析/OCCT kernel 密度字段文档。代码与文档现在一致；`NO_DENSITY_ASSIGNED_REASON` 仅剩 mock/直接内核路径可达，已在文档中说明。

### B2（已解决）Gate-S `B-H-inertia` 的空值假通过：撤回该计数，补闭式 oracle 用例
- 撤回：`B-H-inertia` 在 v1 仪器下 `observed=null` 仍判 PASS，**不能作为惯量能力证据**，本报告不再把它计入（原 `d4e0a41` 报告里的“UNKNOWN→PASS”表述已在本次返工中更正）。`B-H-mass` 的 PASS 是真的（仪器做了数值比对 3.14 kg）。
- 新增闭式惯量用例：`docs/evidence/waves/WP-D1/gate_s_case_draft.json` —— `WP-D1-inertia-closed-form-occt`：100×80×50 盒 + 0.001 mm 圆角强制 OCCT 归属，ρ=7850，期望 6 分量 `[Ixx,Iyy,Izz,Ixy,Ixz,Iyz] = [9.315333333333e-3, 1.3083333333333e-2, 1.7165333333333e-2, -6.28e-3, -3.925e-3, -3.14e-3]` kg·m²，`rel_tol=1e-6`；oracle 写明圆角桥接扰动上界（≤1.1e-9 rel）与为何该容差仍能拒绝空值/单位密度张量/质心张量。
- 新增用例记录：`docs/evidence/gate_s/case_change_records/WP-D1.json`（additive only，未改任何既有用例/断言/容差）。
- 证据：用 master v2 仪器（`8fffb25` 版 `tools/gate_s`）在临时副本上实跑该 draft → `PASS   all assertions hold`；输出 `gate_s_draft_case_v2_run.json` / `.txt`。运行元数据：`tested_source_commit=d3c0a3d`（合并提交）、被测二进制 sha256=`6d86bffe…`、`repo_dirty=false`、`repo_head=None`（从仓库外的临时目录运行，不写工具目录、元数据不冒充主仓 HEAD）；该二进制构建之后产品源码未再变更（之后只改文档与测试）。
- 产品面支撑：`inertia_components_kg_m2`（快照与 MCP 工具）是 6 数值向量，v2 `check_inertia` 能直接读取并与 oracle 比对；OCCT 测试里同时断言 evaluate 快照的 6 分量与闭式解一致。

### B3（已解决）合并 master 并在合并树重跑
`git merge master`（`8fffb25`，无冲突）→ 合并提交 `d3c0a3d`；`cargo check --workspace --all-targets`（默认与 `--features occt`）0 error；在合并树上重跑：
- `cargo test -j 1 -p aether-app -p aether-mcp` → **87 passed / 0 failed**（app 55 / mcp 30 / doc 2）；
- `cargo test -j 1 -p aether-app --features occt --test wp_d1_mass_properties` → **6 passed / 0 failed**；
- 全量 OCCT 特性门 `-p aether-app -p aether-kernel -p aether-kernel-occt --features occt` → ****230 passed / 0 failed**（exit 0）**。
所有证据日志：`suite_merged_default_tests.txt`、`suite_merged_occt_wp_d1.txt`、`suite_merged_occt_gate.txt`。

**第二次合并（master `7d0ed2d`，Lead 主树合并冲突后要求）：** merge 提交 `4653707`；唯一冲突 `crates/aether-kernel/src/tessellator.rs`（3 处：contracts 导入、`HybridGeometryKernel` 字段、`new()` 初始化）。解决方式=两侧全保留：master 的 D17 `representation_honesty`/`write_step_with_honesty` 与 S2/S6 守卫全部原样，WP-D1 的 `mass_density_kg_m3` 字段/初始化、`MaterialDensitySource`/`DEFAULT_MATERIAL_DENSITY_KG_M3` 导入与快照质量字段并存；`git diff master...HEAD -- crates/aether-kernel/src/tessellator.rs` 只剩 WP-D1 新增。合并树复跑：`cargo test -j 1 -p aether-app -p aether-mcp -p aether-kernel` = **153 passed / 0 failed**；OCCT wp_d1 = **6 passed / 0 failed**；`cargo fmt --all -- --check` exit 0。日志：`suite_merge2_default_tests.txt`、`suite_merge2_occt_wp_d1.txt`。

### 非阻塞项处理（N1–N7）
- **N1（red 后改语义）**：已在 §3/§5 与 `proven_red.json#test_rename_note` 明确：t（refusal）→ 新（disclosure）的改名理由与基线 red 仍只覆盖其前身；最终第 3 条测试没有独立基线 red（语义随 Lead B1 裁决变化）。
- **N2（OCCT 并行 flake）**：新测试二进制的两条 OCCT 测试已加既有约定的 `occt_lock()`；`inertia_world_origin_consistent` 与负向对照都串行。
- **N3（accuracy 反推 + 与 D17 词汇并存）**：`BrepIntegration/AnalyticVolumeOnly` 仍由“是否有张量”推导（两后端当前一一对应），保留为后续统一 D17 `AccuracyContract` 的设计债；本包不新增第二套 accuracy 字段。
- **N4（死代码）**：`MassPropertyAccuracy::as_str` 与 `impl Default for MassPropertyAccuracy` 已删除。
- **N5（覆盖缺口）**：新增 `density_argument_and_null_reset_are_honoured`：覆盖工具 `density_kg_m3` 入参（2700→1.08 kg）、非法入参拒绝（−5 无 mass）、`apply` 的 `density_kg_m3: null` 清空回默认（快照 `AssumedDefault`）。
- **N6（越界改动）**：仅 `aether-assembly`/`aether-render` 4 处 `#[cfg(test)]` 字面量补 `None`（Rust 强制），零断言变化；已在 §4 披露。
- **N7（HTTP 无法设密度）**：仍按任务书“server.rs 只加响应字段”不扩展请求体；HTTP-only 客户端的体验是“默认钢 + 显式披露”，需要显式材料时经 `POST /api/mcp`。

### 仍需 Lead 注意
1. **A-S3b 的 2 条 LIE 归属**：非 WP-D1。用基线源码 `e915490`（无 WP-D1）重建的二进制实测同一模型 volume=`1714042.7162238068`（与含 WP-D1 的二进制完全相同；证据 `baseline_volume_attribution.txt`），该差异继承自先前合入的几何改动，请归到对应 WP。
2. **Gate-S 全量数字**：v2 仪器下 WP-D1 贡献为 `B-H-mass` 真 PASS + 新 draft 用例 PASS；v1 的“B-H-inertia PASS”已撤回。全量 138 例的通过/拒绝/LIE 统计需在 v2 冻结语料上由 Lead/gate-fix 重跑后计入（旧统计见 `gate_s_fast_after_fix.json`，其中 `B-H-inertia` 的 v1 判定不可用）。
3. **格式门**：`cargo fmt` 在本合并树仍报 2 个既有文件（`crates/aether-app/tests/wp_s1_status_honesty.rs`、`crates/aether-app/src/server.rs`，非本包改动；本包改动文件已 rustfmt 干净，`fmt_check.txt`）。
4. **OCCT 并发 flake**：`aether-kernel --test auto_kernel` 在未加锁的全量并发下偶发 `STATUS_HEAP_CORRUPTION`（既有问题，单跑通过；本次合并树全量门禁见 §2 #7 结果）。若 Lead 门禁复现，属既有 flake。
