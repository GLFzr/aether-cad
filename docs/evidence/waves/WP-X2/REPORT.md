# WP-X2 交付报告：能力声明重写 + Phase 16 收口报告

## 1. 目标与范围

对应 `docs/NEXT_ROUND_PLAN_V3.md` §4.6 的 WP-X2 行：
- 按实测重写 **README** 与 `docs/CAPABILITY_SCOPE.md`；
- **解禁台账逐条更新状态**（8 行，每条四列齐全）；
- 写 `docs/PHASE16_REPORT.md`（fixed / resolved / not_covered + 两组 lie 数 + 测试数）；
- 验收判据：**文档数字与 `docs/evidence/gate_s/report_final.json` 一致（WP-S13 的数字门）**。

前置：WP-X1 已完成最终 Gate-S full（`report_final.json`，产品默认 S 类 lie=0）。

## 2. 实现要点

1. **README.md**（重写「当前能力范围」+ Project Status + Workspace Architecture + Known/Remaining Boundaries）
   - 能力声明改为 Phase 16 收口版：三种构建语义（产品默认 OCCT / analytic / occt crate）、已交付能力、库级 FEA 披露、已知边界；
   - 架构从 9 crates 更正为 **12 crates + 2 apps**（补 `aether-kernel-occt`、`aether-standards`、`aether-fea` 与 `apps/`）；
   - 保留并刷新 `AUTO:test-counts-inline` 块（数字仍由 `test_counts.json` 生成，不手写）。
2. **docs/CAPABILITY_SCOPE.md**
   - §1 权威原文重写为 Phase 16 版 + 5 条限制更新；
   - §2 解禁台账 8 行逐条更新为最终状态（四列齐全）：
     - **S2 钣金**、**S3 齿轮/螺旋/螺纹**、**S4 B-Rep FEA（库级）**、**S5 装配/DOF（crate 层）**、**S6 离线交付**、**S7 标准件库** → **已解禁**（每条带限定措辞）；
     - **S1 NURBS** → **进行中**（判据已绿，但 Gate-S NURBS 用例因缺仪器断言未安装，不标已解禁）；
     - **S8 多特征链 ≤0.005%** → **未解禁**（无实测证据）；
   - §3 缺陷表状态注记更新为 Phase 16 收口核对口径。
3. **docs/PHASE16_REPORT.md**（新增）
   - §1 HANDOVER §6.3 六条判据逐条状态（全部 ✅，带证据链接）；
   - §2 三种构建语义与门禁口径；§3 46 个 WP 交付矩阵（标题/审查结论/关键证据）；
   - §4 Gate-S 沿革 v1→v2→v3→final + **`AUTO:gate-s-final` 机器块** + S 类 lie 逐条去向 + 负向对照台账；
   - §5 18 项 not_covered 与已知缺口；§6 数字一致性与复现命令；§7 过程记录；§8 结论。
4. **数字一致性机器化（新增工具）**
   - `tools/docs_gate/gen_final_block.py`：从 `report_final.json` 渲染 PHASE16_REPORT 的 `AUTO:gate-s-final` 块（记录 total/产品默认 family/解析/S 类 lie/register 覆盖/比值）；
   - `tools/docs_gate/check_final_consistency.py`：重新渲染并比对文档，**PASS 才算判据 5 达标**。

## 3. 证据（命令 + 输出）

| 判据 | 命令 | 结果 |
|---|---|---|
| 文档数字门 | `python tools/docs_gate/check.py` | `RESULT: PASS`（数字块/必需块 8/8，repo_check 5/5，D02 7/7，块外数字 2/2，禁用旧自述 8/8）— `raw/docs_gate_check.log` |
| 判据 5（四数一致） | `python tools/docs_gate/check_final_consistency.py` | `[PASS] ... gate-s-final block == report_final.json` — `raw/final_consistency_check.log` |
| 幂等性 | `python tools/docs_gate/gen_final_block.py --dry-run` | `[unchanged]` — `raw/gen_final_block_dryrun.log` |
| 46 WP 矩阵 | `docs/PHASE16_REPORT.md` §3 | 46 行，每行给审查结论与关键证据；数据由各 WP 的 REPORT/REVIEW 汇总 |
| Gate-S 四数 | `docs/evidence/gate_s/report_final.json` → `AUTO:gate-s-final` | total 303 / 产品默认 family 138-15-15-8（**S 类 lie=0**）/ 解析 89-9-19-10（S 类 2）/ fixed_ratio 0.7492、strict 0.5347、resolved 0.8284 / register 覆盖 60-56-63 |

## 4. 诚实边界（fixed / resolved / not_covered）

### fixed（本包真做出来、可核的能力）

- **0 个 register 条目**：WP-X2 是文档包，不关闭任何 register 条目（register 的消解由各实现 WP 承担）。

### resolved（本包通过"声明/机器化"消解的问题）

1. **能力声明失实**：README 旧能力表述（Phase 9–14 口径、9 crates、未反映 OCCT 默认/装配/图纸/FEA 等）→ 重写为 Phase 16 版并与 CAPABILITY_SCOPE 权威原文一致。
2. **解禁台账未收口**：8 行全部有状态（6 已解禁 + 1 进行中 + 1 未解禁），每条四列齐全、带证据。
3. **两组 lie 数混用风险**：`PHASE16_REPORT` 明确分开"产品默认 S 类硬门（0）"与"解析残余（2）/总体 lie（34，其中产品默认 15 条非 S）"，不再用一组数掩盖另一组。
4. **判据 5 靠人肉对照**：新增 `gen_final_block.py` + `check_final_consistency.py`，四数一致性变成机器检查（PASS）。
5. **未覆盖项散落**：18 项 not_covered 集中到 §5（每项指向负责 WP 的报告/契约）。

### not_covered（明确不做 / 做不到，逐条列）

1. **WP-X2 自身独立审查**：由 rev-x2 在收口时单独签署（本报告不自我背书）。
2. **S1 NURBS 的解禁**：Gate-S NURBS 用例需要新仪器断言（`snapshot_tolerances`、NURBS 提取/体积断言），本轮未安装 → 台账保持"进行中"，不写"已解禁"。
3. **S8 多特征链 ≤0.005%**：无实测证据 → 台账保持"未解禁"，README 不删 0.03% 级偏差提示。
4. **产品默认 15 条非 S 类 lie**：属既有 open register（A06 交付网格、A11 HLR、M06/M09/M14/M15/M16 等能力缺口、D02、R03），本包只如实列出、不宣称关闭；修复应另立 WP。
5. **解析模式 2 条 S 残余**（WP-S2 折面近似）：按 D-034 逐条披露，不声称清零；产品默认不受影响。

## 5. 结论

WP-X2 交付完成：README 与 CAPABILITY_SCOPE 已按实测重写（8 行台账全部有状态），`docs/PHASE16_REPORT.md` 把 HANDOVER §6.3 六条判据、46 WP 矩阵、Gate-S 四数、两组 lie 数、18 项 not_covered 全部落到可核对的位置，并以 `check_final_consistency.py` 把判据 5 变成机器检查（PASS）。

**边界**：本包不改变任何产品行为；S1/S8 保持未解禁、15 条非 S lie 与 2 条解析 S 残余如实披露；本包自身的独立审查见 `REVIEW.md`（rev-x2）。
