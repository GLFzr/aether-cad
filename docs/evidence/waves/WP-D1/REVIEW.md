# WP-D1 独立审查（M07 质量 / 密度 / 世界原点惯量）

- 审查对象：`task/WP-D1`，branch HEAD `d4e0a41`（= 代码提交 `e51515c` + 证据提交 `d4e0a41`；两者产品代码相同，`git diff e51515c d4e0a41` 只加 docs 证据）。
- 审查者掌握的基线：分支 base `e915490`；派单时 master `78b17e3`，审查期间 master 已推进到 `615782c`（WP-S6），merge-base 仍为 `e915490`（master 领先 38 个提交）。
- 状态说明：审查开始时 HEAD 还是 `e51515c`，证据（REPORT.md 等）尚未提交、工作树是脏的；审查期间作者补交 `d4e0a41` 把证据入库，此后 `git status --porcelain` 干净。本审查全程未提交、未留下代码/测试改动（③ 中破坏性验证的临时改动均已 `git checkout --` 恢复），只新增本 REVIEW.md。
- 环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D1`、`OCCT_ROOT=...occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、cargo `-j 1`。审查时间 2026-12-06 02:0x–02:2x。

## ① 判定

**有条件可信。核心判据成立，但有 3 个阻塞条件（B1–B3），均不影响“代码实现真做了 M07”，影响的是“能否按报告口径合并/计数”。**

支撑“可信”的事实：
- 质量用**内核报告的体积**乘密度，不是自算：MCP 工具走 `view.metrics`（`crates/aether-mcp/src/tools.rs:858`）→ `crates/aether-contracts/src/lib.rs:310`；快照分别用解析/OCCT 内核的 `volume`（`crates/aether-kernel/src/tessellator.rs:408`、`crates/aether-kernel-occt/src/mesh.rs:248-251`）。
- 换算正确：`MM3_TO_M3 = 1e-9`（`lib.rs:212`）、`UNIT_DENSITY_MM5_TO_KG_M2 = 1e-15`（`lib.rs:216`）；100×80×50 mm、7850 kg/m³ → 3.14 kg 与惯量闭式解均由本人独立复算并跑绿。
- 惯量是**世界原点**：OCCT 既有 `Solid::inertia()` 已是世界原点、单位密度、含平行轴项（`crates/aether-kernel-occt/src/metrics.rs:13-16,28`，本包只乘 `1e-15·ρ`，未重写平行轴定理，符号/方向未被碰坏）；解析后端确实 `None` + 非空原因（`tessellator.rs:438`；`lib.rs:325,465`），零矩阵不出现。
- MCP 工具（`aether_mass_properties`，第 25 个工具）与 HTTP `/api/evaluate` 快照都真的带出字段（测试走真实 `POST /api/mcp`、`POST /api/evaluate`：`crates/aether-app/tests/wp_d1_mass_properties.rs:102-235`），非仅库层。
- 三条破坏性验证全部变红（见 ③），恢复后绿。

阻塞条件：
- **B1 默认材料口径未获批准，且同一提交内的文档自相矛盾**（见 ④，最严重）。
- **B2 Gate-S `B-H-inertia` PASS 是旧仪器的空值假通过**，不能当惯量能力的证据（见 ④）。
- **B3 分支基线过旧，合并树未编译/未测试**：master 已改同一批 6 个文件；`git merge-tree --write-tree master HEAD` 无文本冲突（exit 0），但所有证据都产自 `e915490` 基线上，合并后必须重跑门禁。

## ② 逐条判据复跑表

| # | 判据 | 命令 | 复跑结果 | 结论 |
|---|---|---|---|---|
| 1 | `box_100x80x50_density7850_mass_3p14kg` | `cargo test -j 1 -p aether-app -p aether-mcp`（默认；54 + 28 全绿，exit 0） | `volume=400000 mm³`、`density=7850`、`mass=3.14 kg`（rel 0.0）、`centroid=[50,40,25]`；`/api/evaluate` 快照同值；解析后端 `inertia=null` + reason | **通过** |
| 2 | `inertia_world_origin_consistent` | `cargo test -j 1 -p aether-app --features occt --test wp_d1_mass_properties -- --nocapture` | 5 passed / 0 failed；`Ixx=9.315333330166662e-3`、`Iyy=1.308333332934927e-2`、`Izz=1.716533332921290e-2`、`Ixy=-6.279999998788284e-3`、`Ixz=-3.924999998484921e-3`、`Iyz=-3.139999998788205e-3` kg·m²；与闭式解最大相对误差 ≈3.5e-10；mass=3.1399999993940004 kg（rel 1.93e-10，来自 0.001 mm 桥接圆角） | **通过** |
| 3 | 解析后端惯量诚实 `None` | 同上两命令 | 工具 `inertia_world_origin_kg_m2=null` + 非空 `inertia_unavailable_reason`；OCCT 构建下解析归属的裸盒仍为 null（负向对照 `wp_d1_mass_properties.rs:565`） | **通过** |
| 4 | 快照/MCP/HTTP 带出字段 | 同上 | `POST /api/evaluate` 快照 6 字段齐全；`POST /api/mcp` 工具返回 `volume_mm3/centroid_mm/density_kg_m3/density_source/mass_kg/inertia_world_origin_kg_m2/inertia_unavailable_reason/accuracy{source,density,volume_and_centroid,inertia}/units`（`tools.rs:907-922`） | **通过** |
| 5 | 独立复算 3.14 kg / 惯量 | 手算 | V=100·80·50=400 000 mm³=4e-4 m³；m=4e-4·7850=**3.14 kg**。世界原点：Ixx=m(b²+c²)/3=9.315333e-3、Iyy=m(a²+c²)/3=1.3083333e-2、Izz=m(a²+b²)/3=1.7165333e-2、Ixy=−mab/4=−6.28e-3、Ixz=−mac/4=−3.925e-3、Iyz=−mbc/4=−3.14e-3 kg·m²；与实测一致（≤3.5e-10） | **通过** |
| 6 | 既有测试未放宽/未删 | `git diff e915490..HEAD --name-status -- 'crates/*/tests/*'`；diff 审查 | 仅新增 `crates/aether-app/tests/wp_d1_mass_properties.rs`；无删除/skip/ignore/容差放宽；既有测试只改 2 条工具数断言 24→25（`crates/aether-mcp/src/server.rs:226-270`、`crates/aether-mcp/src/tools.rs:2234-2250`），保留精确相等 | **通过** |
| 7 | 默认构建全量 | `cargo test -j 1 -p aether-app -p aether-mcp` | aether-app **54 passed / 0 failed**（含新增 3 条），aether-mcp **28 passed / 0 failed**，exit 0 | **通过** |
| 8 | 契约文档 0 改动 | `git diff --name-only e915490..HEAD -- docs/evidence/T15.0b_contract.md` | 无改动 | **通过** |
| 9 | `#[serde(default)]` 向后兼容 | 静态审查（6 个新字段全是 `Option` + `#[serde(default)]`，`lib.rs:393-419`） | 旧快照 JSON 可反序列化（缺字段→None）；未见反序列化失败 | **通过（构造上）** |
| 10 | proven-red | 读取 `proven_red.json`、`test_run_before_fix_*.txt` | 基线 0 passed/3 failed（默认）、0 passed/5 failed（OCCT），均 `Unknown MCP tool`；但最终第 3 条测试在修复提交里被改名/改语义，red 只覆盖其前身（见 N1） | **部分通过** |
| 11 | Gate-S 两判据 | 读取 `gate_s_fast_after_fix.json` | `B-H-mass` pass（3.14）是真的；`B-H-inertia` 在默认构建以 **observed value=null** 判 pass（见 B2） | **不通过（B2）** |
| 12 | 单位/D17 accuracy | 代码+payload | 字段名和 `units` 写明 mm/kg/kg·m⁻³/kg·m²；解析=闭式体积、OCCT=B-Rep 积分均标注；但 accuracy 文档有矛盾/死代码（见 N3/N4） | **部分通过** |

## ③ 破坏性验证记录

每次只改一处，跑定向测试，记录后 `git checkout -- <file>` 恢复；结束时 `git status --porcelain` 为空，恢复后默认 3 passed / OCCT 5 passed。

| # | 植入的破坏 | 位置 | 变红的测试与输出 | 结果 |
|---|---|---|---|---|
| ① | 去掉 mm³→m³ 换算：`MM3_TO_M3 = 1e-9` → `1.0` | `crates/aether-contracts/src/lib.rs:212` | `box_100x80x50_density7850_mass_3p14kg` FAILED：`actual 3.140000000000000e9, expected 3.140000000000000e0, relative error 1.000e9 >= 1.0e-9`（exit 101） | **红** |
| ② | 把世界原点张量换成质心张量但保留世界原点字段名/accuracy：在 `mass_properties_at` 缩放后减 `m(|c|²δ−ccᵀ)` | `crates/aether-contracts/src/lib.rs:304-331`（临时 hunk） | `occt::inertia_world_origin_consistent` FAILED：`world-origin inertia[0][0] (closed form): actual 2.328833332272135e-3, expected 9.315333333333335e-3, relative error 7.500e-1 >= 1.0e-8`（exit 101） | **红** |
| ③ | 解析后端编造惯量：`inertia_world_origin_unit_density: None` → `Some([[1,0,0],[0,2,0],[0,0,3]])` | `crates/aether-kernel/src/tessellator.rs:438` | `analytic_backend_inertia_is_none_with_reason` FAILED：`the analytic backend must not fabricate an inertia tensor, got [[7.85e-12,...]]`（exit 101） | **红** |

结论：三条验收/诚实测试确实在验东西，不是空断言；实现不是“只压症状”。

## ④ 问题清单

### 阻塞项

**B1（最严重，需 Lead 明确决策）默认材料语义与同一提交的文档互相矛盾。**
- 实现：无材料时产品一律用 7850 并标注 `AssumedDefault`（`tessellator.rs:399-407`、`mesh.rs:241-252`、`tools.rs:593-603`、常量 `lib.rs:229`），因此**每个未指定材料的模型快照都会带一个“钢质量”**。
- 但同一提交的文档三处宣称“绝不假设材料”：`lib.rs:222-223`（`NO_DENSITY_ASSIGNED_REASON` 注释 "The engine never assumes a material"）、`lib.rs:429-430`（"No default material is ever assumed: without a density the fields stay `None`"）、`tools.rs:835-836`（"the engine never assumes a material"，与本函数下一行的 7850 回退直接矛盾）。
- 快照字段文档 `lib.rs:395-397` 描述的 `density_kg_m3 = None` 状态在**产品路径不可达**：两后端永远传 `Some(默认/赋值)`，`NO_DENSITY_ASSIGNED_REASON` 除 mock 外无产出（`lib.rs:443,763`）。
- 该策略是照 Gate-S 冻结 oracle `B-H-mass`（“裸 evaluate→3.14 kg”）做的折中，报告 §5.2 已上报（`REPORT.md:80`）。Lead 若不接受“文档化默认材料”，验收用例与第 3 条测试需改回拒绝语义；若接受，必须把上述三处“never assumes”文档改成“无材料时使用文档化默认值并标注 assumption”。

**B2（证据失真）`B-H-inertia` 的 PASS 是旧 Gate-S 仪器的空值假通过，不能计入能力证明。**
- `gate_s_fast_after_fix.json:7250-7264`：`"id": "B-H-inertia"`，`verdict: pass`，而 `observed: {path: "/snapshots/0/inertia_world_origin_kg_m2", value: null}`。
- 该 run 使用的仪器（主仓 master HEAD 的 `tools/gate_s/model.py:746-757`）`check_inertia` 只要求“存在 key”即 pass；gate-build 正在做的 v2 明确写 `'{"inertia": null}' must never count as a measurement` 并对“无数值 oracle”fail-closed 判 UNKNOWN（主仓工作树 `tools/gate_s/model.py:795,838-860`，尚未提交）。
- 报告却把它当通过写入 `REPORT.md:33`（`B-H-inertia UNKNOWN→PASS`）。快照里“惯量存在”只有在 OCCT 构建且 OCCT 归属体上才成立；本次 fast run 是默认构建、值为 null。
- 本包自己交付的 Gate-S 用例同样没有数值 oracle：`gate_s_cases.json:82` 只写 `"inertia": {}`，在 v2 仪器下会是 UNKNOWN。需补闭式张量 `expect` 并在 v2 仪器上重跑。
- 附带：该 Gate-S run 元数据 `repo_dirty=true`（`gate_s_fast_after_fix.json:9`），`repo_head=b625fdd` 而 `tested_source_commit=e51515c`，复跑性弱。

**B3（流程/合并风险）分支基线 `e915490` 过旧，合并树未验证。**
- 审查时 master `615782c` 已领先 38 个提交；master 与分支改了同一批文件：`crates/aether-contracts/src/lib.rs`、`aether-kernel-occt/src/lib.rs`、`aether-kernel/src/{auto_kernel,tessellator}.rs`、`aether-mcp/src/{server,tools}.rs`。
- `git merge-tree --write-tree master HEAD` exit 0（无文本冲突），但**合并后编译/测试从未跑过**；本包全部证据（54/28、5/199、Gate-S）都产自旧基地。Lead 必须在 rebase/merge 后的树上重跑默认+OCCT 门禁再计数。

### 非阻塞问题

- **N1 测试在 proven-red 之后被改语义。** 3da64d8 的 red 第 3 条是 `mass_properties_without_density_are_an_explicit_refusal`；修复提交把它改名为 `default_material_density_is_disclosed_as_an_assumption`（`wp_d1_mass_properties.rs:279-280`），语义从“无材料拒绝”变成“无材料用默认值并披露”。`proven_red.json` 的 `test_rename_note` 如实说明了这件事，但**最终第 3 条测试没有基线 red 记录**；这是 §5.2“改期望值必须 REPORT §4 写理由+证据”的灰区（理由写在了证据 JSON，不在 REPORT）。
- **N2 新增 OCCT 测试没有串行锁。** 同一测试二进制内 `inertia_world_origin_consistent`（`:439-440`）与 `occt_workspace_still_reports_analytic_inertia_as_unavailable`（`:564-565`）默认并行跑；既有约定是 `occt_lock()`（`crates/aether-app/tests/occt_capability_eval.rs:70-72`，8 处使用）。报告 §5.4（`REPORT.md:82`）自己记录了 OCCT 进程内堆损坏 flake，新测试二进制存在同类 flake 风险。
- **N3 accuracy 由“有没有张量”反推，而非后端自报。** `lib.rs:304-322`：`Some(inertia) ⇒ BrepIntegration`；将来解析后端若实现闭式惯量会被误标。且 master 的 D17 已有 `AccuracyContract/AccuracyKind`（`crates/aether-contracts/src/contract_v3.rs:229-263`），合并后质量通道将有两套 accuracy 词汇，建议后续统一。
- **N4 契约里两个小坑。** `MassPropertyAccuracy::as_str`（`lib.rs:258-264`）声称给 payload 用 lowercase tag，但实际 payload 序列化的是 CamelCase 变体，且该函数全仓无调用；`impl Default for MassPropertyAccuracy`（`lib.rs:266-273`）注释说被 `#[serde(default)]` 使用，但字段类型是 `Option<...>`，serde 用的是 `Option::default()=None`，此实现是死代码/误导。
- **N5 覆盖缺口。** `aether_mass_properties` 的 `density_kg_m3` 入参分支只在 live probe 验证（2700→1.08、-5 被拒），cargo 测试只调 `json!({})`；`aether_apply_code_patch` 的 `density_kg_m3: null` 清空分支无任何测试。
- **N6 越界改动（机械性）。** `crates/aether-assembly/src/{dfm,fea_lite}.rs`、`crates/aether-render/src/{headless_vlm,visual_diff}.rs` 各 +6 行，纯 `#[cfg(test)]` 结构体字面量补 `None`（契约加字段的编译强制），无断言变化；报告 §4 已披露（`REPORT.md:71`）。`tessellator.rs`/`auto_kernel.rs` 的密度接线超出字面“惯量计算”，但为快照带出所必需。
- **N7 HTTP 客户端无法设置密度。** `/api/evaluate` 请求体不收 density（`REPORT.md:85` 已披露）；HTTP-only 客户端只能拿“假设钢”或先经 MCP 赋值。

### 正面的确认（避免只列问题）
- 质量确实用内核体积 × 密度，单位链 `mm³→m³`、`mm⁵·kg/m³→kg·m²` 正确（`lib.rs:310,317,449,455`）。
- 世界原点惯量直接复用内核既有 `BRepGProp` 世界原点、单位密度二阶矩（`metrics.rs:13-16,28`），本包只做单位换算，没有另写平行轴逻辑，因此不存在“质心当世界原点/符号方向写反”的实现风险；②号破坏性测试证明若将来有人改成质心，测试会红。
- 解析后端 `None`+原因贯穿 `SolidMetricsContract`、快照与 MCP 工具三层，未发现零矩阵或编造值。
- 既有快照序列化未破坏（新字段全 `serde(default)` + `Option`），既有测试除 2 条工具数断言外零改动。

## ⑤ 未验证处（明确“未验证”，不猜）

1. **合并树未编译/未测试**（B3）；`merge_tree` 只证明无文本冲突，不证明编译。
2. **未复跑 Gate-S 138 例**：仪器在主仓，且该 run `repo_dirty=true`；本人只读取 `gate_s_fast_after_fix.json`/基线报告做交叉核对，未重新执行。
3. **未复跑 proven-red 基线**（e915490 上 0/3、0/5）：只核对日志、提交内容与代码路径；日志的测试集与最终测试集不完全一致（N1）。
4. **未复跑报告 §2 #8 的 OCCT 特性门 199 passed**（只跑了 `wp_d1_mass_properties` 的 5 条 + 默认 54/28）。
5. **未实测旧快照 JSON 反序列化**：结论来自 `Option + #[serde(default)]` 静态推理，仓内没有旧 payload 兼容测试。
6. **未验证 `REPORT.md:79` 的 A-S3b LIE 归属结论**（`baseline_volume_attribution.txt` 未复跑）。
7. **未验证 MCP stdio transport 路径**：测试只走 `POST /api/mcp` HTTP 通道（二者共用 dispatch，但 stdio 分支未实跑）。
8. **未验证 live probe 的 before/after 原始 JSON 是本次二进制所产**：只读了数值，未重跑 `probe_red.py` / `probe_after_fix.py`。
9. **未验证合并后 master 的 D17 `contract_v3` 与新增 `MassPropertyAccuracy` 的共存影响**（见 N3，属设计债）。
