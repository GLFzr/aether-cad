# 《下一轮工作计划》覆盖深度审查（独立第三方）

> **审查对象**：`docs/NEXT_ROUND_PLAN.md`（238 行，18 个任务 B1–B9 / C1–C5 / D1–D4；文末标 `master @ 9201ab6`，但当前 HEAD `e601ff1` 已把 B8/B9 折入（`b0d5e8a`），本审查按 HEAD 版本）。
> **审查者**：独立第三方，无本仓库历史记忆、不认识作者；只读产品代码与文档，未修改任何产品代码。
> **交付物**：本报告 + `docs/evidence/plan_audit/register.json`（冻结的原子缺陷登记表，72 条 = 63 条在分母 + 9 条 Phase 15A 已修）。
> **一句话**：计划把最紧急的"5 条静默错误 + 2 条算法 bug"抓得很准（B1 覆盖 3/5 条静默错误、B2 覆盖 R40/空布尔、B3/B4 覆盖拔模与凸性，均基本可判 full），但**对"已查出的全部问题"只做到严格 27.0% / 宽松 58.7% 的覆盖**；`90%` 在"全部原子缺陷"这个诚实口径下**不可达**，即使把单轮能做的全部补上也只有 79.4%。

---

## 一页结论（先看这 25 行）

### A. 覆盖率三个数（严格 = 任务动作能证明修掉根因且验收可自动证明；分母 = 63 条开放原子缺陷）

| 口径 | 只做 15B | 15B+15C | 全部 18 任务 |
|---|---|---|---|
| **严格 full（推荐口径）** | **12/63 = 19.0%** | **16/63 = 25.4%** | **17/63 = 27.0%** |
| 含 partial（"碰到了"） | 24/63 = 38.1% | 31/63 = 49.2% | 37/63 = 58.7% |
| 半权（full + 0.5×partial） | 18.0/63 = 28.6% | 24.5/63 = 38.9% | 27.0/63 = 42.9% |
| 加权（critical×5 / high×3 / medium×2 / low×1） | 23.8% / 41.4% | 32.6% / 60.2% | 33.7% / 66.3%（前严格/后含 partial） |

### B. 分类覆盖（完整表见 §4）

| class | 条目 | 严格 full | 含 partial | 未 full 的条目 |
|---|---|---|---|---|
| **S 静默错误（信任杀手）** | 16 | **7 (43.8%)** | 12 (75.0%) | 9 条：S05/S06/S07/S08/S09（partial）+ S10/S12/S13/S16（无任务） |
| A 算法错误 | 11 | 3 (27.3%) | 5 (45.5%) | 8 条，其中 6 条无任务 |
| M 能力缺失 | 27 | 5 (18.5%) | 14 (59.3%) | 12 条无任务 + 1 条计划显式排除 |
| R 崩溃/鲁棒 | 5 | 1 (20.0%) | 3 (60.0%) | 2 条无任务 |
| D 契约/文档 | 4 | 1 (25.0%) | 1 (25.0%) | 3 条无任务 |

- **uncovered（无任何任务）= 26 条 / 63 = 41.3%**（25 条 none + 1 条 out_of_scope）；**未被 full 覆盖 = 46 条 = 73.0%**。
- **S 类的严格覆盖 43.8% 是五类里最高的，但它是分母里最贵的一类**：5 条 S 只有"部分动作"（S05–S09）、4 条 S 完全没任务（S10/S12/S13/S16）；5 条"静默错误"里 4 条（R40、空布尔、空载荷、旧快照）进了 B1/B2 的验收，**第 5 条（圆柱边圆角静默回退）只有 B7 的测试、没有任务改行为**——测试会红而无人认领。

### C. 90% 判定：**不可达**（按原计划 27.0%；乐观上限 58.7%）

- 分子怎么算：分母 63；严格分子 = 17（S 7 + A 3 + M 5 + R 1 + D 1）。
- 即使把 20 条 partial 全部升为 full、并把 25 条 none 中所有"单轮可能"的 13 条全部补上，上限 = 17+20+13 = **50/63 = 79.4%**；剩 13 条单轮不可能（A04/A05/M10/M11/M12/M13/M14/M15/M16/M18/M19/M25 + M22 显式后置）。
- 让 90% 成立的唯一算术：**分母先缩到 ≤50（写范围声明排除 13 条多轮项）＋ 新增约 28 条 full 动作（≈+45–60 人日）使 ≥45/50**。这不是"口径微调"，是改计划。

### D. 必须新增的 5 件事（否则 90% 无意义；详见 §6）

1. **B10 静默降级显式化**：OCCT 回退、面片化、半径自动降级、凹边 no-op、圆角 12 边截断、假特征 → 统一 `degraded:true+reason` 或 `Err`（覆盖 S05/S06/S09/S10/S16，5 条 S 全是信任问题）。
2. **B11 交付一致性门**：报告体积 = 导出 STL 体积 = STEP 往返体积（同容差），面片率/面类型必须与元数据一致（覆盖 S06/A06/A07/A08）。
3. **C6 图纸几何正确性 + C7 装配窄相**：HLR 曲线丢失/投影对正（A11）＋ 任意三角对求交与实体距离、平板互穿 1/50 mm 负向用例（M03/M01）。
4. **D5 OCCT 默认化 + 全 5 项解析通道**：兑现 §0 的"OCCT 必须成为默认"（M18）＋ 剖切/连续性/曲率/SDF 一并回补（M17）＋ 实体 IGES（M26）。
5. **修订 4 处验收口径 + 写范围声明**：B2 从"deep_test 所有错结果"改为枚举案例；D1 加"跨重建 PersistentId 集合不变"；D2 加 AP242 PMI 计数；D3 给数值阈值；把 13 条多轮不可能项移出单轮分母并写进计划。

### E. 最严重的 3 个"计划以为覆盖了其实没有"（详见 §5/§6）

1. **圆角"降级/空操作"（S09）**：B2 的不变量只写了"体积减少量的**上界**"，而 R6→R0.49、R4→0.14、凹边 `dV=0` 都是"少切/没切"——全部落在这个上界内，**一个都抓不到**；而它恰是注塑考题里"把 R0.49 数据发给模具厂"的那一条。
2. **干涉窄相（M03）**：C2 只写"输出干涉体积报告（含最小间隙）"，没有写"修 `mates.rs` 的判据/实现 BVH 三角对求交"；验收是"3 件以上装配出 BOM+干涉体积"，**不覆盖"平板互穿 1 mm / 50 mm 检出 0"这个已知主导形态**，旧检测器可原样复用。
3. **"OCCT 成为默认"（M18）**：§0 第 3 条结论与 §10 完成口径都写"OCCT 必须成为默认且不崩"；但 18 个任务里**没有一个改默认 feature**，B5/C5 的验收全部是 `--features occt`——用户默认构建仍然拿面片圆角，计划的目标与任务清单自相矛盾。

---

## §1 方法

### 1.1 来源（9 份，全部读完）

| # | 来源 | 行数 | 本审查读到的缺陷型记录 |
|---|---|---|---|
| 1 | `docs/evidence/independent_audit/CAPABILITY_AUDIT.md` | 690 | E1–E48 实测 + §6 差距清单 15 项 + §0 TRL 判定 |
| 2 | `docs/INDUSTRIAL_AUDIT.md` | 656 | G1–G14 + P0-1/P0-2/P0-3 + P1-4..P1-7 + P2-8..P2-13 + §6 工时占比 |
| 3 | `docs/evidence/independent_audit/EXAM_RESULT.md` | 652 | 10 步卡点 + D1–D10 评分 + §3.1–§3.8 缺陷 |
| 4 | `docs/evidence/independent_audit/LEAD_PROBES.md` | 101 | 5 条静默错误 + 两构建互斥 + world 2 零影响 |
| 5 | `docs/evidence/deep_test/DEEP_TEST_MATRIX.md` + `DEEP_TEST_SUMMARY.md` + `matrix.json` | 502+47+9198 | 16 类场景 + §17.B 24 条"看起来成功其实错了" + N1–N8 + 鲁棒性 25 组（matrix.json `rows` 实测 66 条） |
| 6 | `docs/AETHER_CAD_CAPABILITY_ASSESSMENT.md` | 310 | P0-1..P0-9、P1-1..P1-6、P2-1..P2-6、§2.2 五条静默错误 |
| 7 | `docs/PHASE15_HANDOVER.md` §12b/§12c | 985（读 §12b L939–951、§12c L959–972） | 7 条契约勘误 + P1–E 七条深层缺陷 |
| 8 | `docs/evidence/plan_review/FOLLOWUP_REVIEW.md` | 279 | P1–P7 + 第二轮 13 行文档不一致 + 残余风险 |
| 9 | `docs/PHASE15A_REPORT.md` + `docs/PHASE15A_WORK_ARCHIVE.md` | 183+265 | Phase 15A 已修 3 条致命 + 7 条计划外缺陷 + 6 条自引入并修复 |

### 1.2 去重规则（"同一根因算一条"）

- **同一根因、不同触发案例**合并：如"去料变加料"把倒角 `+54.79`、铸件 R12 `+204.95`、圆柱边倒角少切 `36.8` 合并为 A03（根因：特征结果无体积方向/量值不变量）。
- **同一根因、不同后端**合并：如"面片化无告知"把 12 孔阈值、实心回转、镜像、窄槽等多种触发合并为 S06（根因：解析表示丢失 + 无降级告知）。
- **不同根因但同症状**不合并：如 S03（空载荷 200+0B，HTTP 层说谎）与 M26（IGES writer 只支持 NURBS，能力缺失）分开——前者修 HTTP 契约，后者修 writer。
- **已修 vs 未修**分开：已修条目进 `fixed_in_15A`，**不计入分母**，在 §2 单独列出（9 条）。
- **被后续证据推翻的记录剔除**（不算分母，避免用假问题注水）：
  - `INDUSTRIAL_AUDIT:C8`"增量缓存 0 命中"——被更晚的 `CAPABILITY_AUDIT:E19`（同源重算 29/29 命中、0.81 s）与 `DEEP_TEST:§14`（0.224 s→0.005 s）推翻；
  - `INDUSTRIAL_AUDIT:§5.12` README"57 MANIFOLD+25 FACETED"与`175 tests`——版本时点差异，15A 后实测 75+7 / 241 tests，本审查按 15A 后口径记 D03；
  - `CAPABILITY_AUDIT:E11` OCCT 倒角多切 5.33 mm³——审计自述"两者都可接受，默认反而更精确"，不记为缺陷。
- **非缺陷/纯定位类差距不记原子条目**（在 §2 汇总一行说明）：PDM/PLM、CAM、多用户/权限、安装包商业许可、cadrum 单人维护风险、3MF 仅 MCP 通道、渲染画质、环境 OOM 未测、audit 自身无法验证项。

### 1.3 分母定义

**分母 = 63 条**：来自 9 份来源的"开放或部分开放"原子缺陷（`status_now ∈ {open, partial}`）。
**9 条 `fixed_in_15A` 被排除**（见 §2.2），判据从严：必须有可复跑的测试名或 gate 日志，**不采信"报告说修了"**。

### 1.4 "已解决（full）"的操作性定义（三选一不成立就降级）

1. **负向对照**：修复前红 / 修复后绿，且测试名可复跑；
2. **文档化探针复跑**：按来源给出的命令/模型重跑，不再复现，且量值可独立复核；
3. **不引入新的静默降级**：不许用"放宽断言/删除能力/新增 200+空体"换取绿灯。

满足上述后，`full` 还要求：**任务动作必须证明修掉根因**，且**验收标准能自动证明它**。只覆盖症状、只覆盖一个案例、或验收含不可机检的主观项 → 判 `partial`，并在 §4 写"缺什么"。

### 1.5 本审查的读法（避免误读）

- 覆盖数按**任务动作+验收**判定，**不按计划自己的口号/§10 总验收**判定；计划 §10 的"EXAM_RESULT 所有错结果都变成显式错误"是**总目标**，不是可执行动作，不能拿来给 B2 记 full（B2 的动作不足以覆盖该清单，见 S09/A04/A05）。
- `out_of_scope` 只用于**计划明确后置/排除**的条目（M22 82 件迁移，`NEXT_ROUND_PLAN:§8`），不与 `none` 混计。

---

## §2 登记表总览

### 2.1 原子条目数

- 登记表 **72 条**：`fixed_in_15A` 9 条（不计分母）+ 开放 63 条（分母）。
- 开放 63 条的来源分布（一条可引用多源）：CAPABILITY_AUDIT 41 条、INDUSTRIAL_AUDIT 24 条、EXAM_RESULT 20 条、LEAD_PROBES 10 条、DEEP_TEST 24 条、ASSESSMENT 20 条、HANDOVER 10 条、FOLLOWUP_REVIEW 3 条（去重前合计约 220 条记录）。

### 2.2 class × severity 矩阵（分母 63 条）

| class | critical | high | medium | low | 合计 |
|---|---|---|---|---|---|
| S 静默错误 | 4 | 9 | 3 | 0 | **16** |
| A 算法错误 | 0 | 7 | 4 | 0 | **11** |
| M 能力缺失 | 5 | 11 | 9 | 2 | **27** |
| R 崩溃/鲁棒 | 1 | 1 | 2 | 1 | **5** |
| D 契约/文档 | 0 | 1 | 2 | 1 | **4** |
| **合计** | **10** | **29** | **20** | **4** | **63** |

加权分母 = 10×5 + 29×3 + 20×2 + 4×1 = **181**。

### 2.3 `fixed_in_15A` 清单（9 条，已从分母剔除，逐条给证明）

| ID | 条目 | 证明（可复跑测试名 / gate 日志） |
|---|---|---|
| F01 | 抽壳件导出写出未抽壳原体（盒 8.03×、圆柱 5.37×，且标 `MANIFOLD_SOLID_BREP`） | `T6` 往返 6 组合最大 **8.308e-11**（门限 1e-9）；负向对照"换父体"相对差 **7.033419** 被抓；测试 `the_gate_would_have_caught_the_un_shelled_export`；抽壳 STEP 体积 49,792（`PHASE15A_REPORT:§3`） |
| F02 | 内核无惯量张量（`grep -r inertia` = 0） | OCCT 内核：盒 `Ixx=1.1866666667e9`、平移 +1000 后 `Iyy=4.4166666667e11`（世界原点/单位密度）；解析后端诚实 `None`（`T3.log`、`PHASE15A_REPORT:§3`） |
| F03 | `edge_metadata` 遇 0 长度边毒死整个 `/api/evaluate` | T3b per-edge 容错；回归 `fatal_defects`（长度 0/切线 0/中点取起点）（`HANDOVER:§12c(P2)`） |
| F04 | OCCT fillet/chamfer 返回 Ok 但体积/bbox 非法（48k 输入出 78k） | T3b 三条不变量（体积不增/bbox 不超/水密不退）；`fatal_defects` 12 passed（`HANDOVER:§12c(P3)`） |
| F05 | shell "changed nothing" 在 STEP 桥接体不触发（t=-40 → Ok 349,629.63） | 分轴几何前条件；回归 `open_top_shell_feasibility_is_per_axis`：t=2/30/35/39 Ok、t=40 Err（`FOLLOWUP_REVIEW` 第二轮 PASS） |
| F06 | STEP 桥缝边 → `EdgeConvexity` 整查询 Err → 带孔件圆角回退折面 | `seam_edges_are_smooth_not_an_error`；`capability_boundary_eval` 在 `--features occt` 下 live 通过（`HANDOVER:§12c(C)`） |
| F07 | （15A 自引入并修）凹圆角被体积不变量误杀（合法 `gain=42.92` 变 Err） | `concave_fillet_adds_material_and_is_not_rejected`；`gain=42.920367320534`（`WORK_ARCHIVE:§4.3#3`） |
| F08 | （15A 自引入并修）抽壳单轴前条件误杀合法开顶壳体（t=30/35/39） | t=30→384,000 / 35→395,500 / 39→399,516 精确；t=40 仍 Err（`FOLLOWUP_REVIEW` P1→第二轮 PASS） |
| F09 | （15A 自引入并修）整文件 `cfg` 门停掩盖 OCCT 产品管线故障 | 门停撤销后 `capability_boundary_eval` 1 passed（7.62–7.77 s）（`WORK_ARCHIVE:§4.3#2`） |

> 为什么单列这 9 条：**证明分母没有靠删条目达标**。反过来，本审查也没有把"报告说修了但没测试名"的条目放进 fixed（例如"圆角折面"只修了 OCCT 路径，默认构建仍折面 → 计入 S06/S09/A03，不记为已修）。

---

## §3 覆盖矩阵（63 行；✓=full ◐=partial ✗=无任务 ⊘=计划显式排除）

| ID | class/sev | 缺陷（一句话） | 计划任务 | 覆盖 | 为什么（full 要求动作证明根因 + 验收可自动；否则写缺什么） |
|---|---|---|---|---|---|
| S01 | S/critical | R40/R20 非法圆角静默削坏实体（−52.2%/−88%） | B2 | ✓ | 体积上下界 + `R40` 案例必须变 `Err`，负向测试可复跑 |
| S02 | S/critical | 空/零间隙布尔→200+空实体，仍导出 1,801 B "合法"STEP | B1/B2/B8 | ✓ | 三条负向测试（空载荷/空布尔/零间隙）+ 非 2xx |
| S03 | S/high | 导出空载荷 200+0 字节（igs 普通件、dxf 恒 0） | B1 | ✓ | payload 空或 `unavailable` 非空→4xx/5xx |
| S04 | S/critical | 求值失败仍 200 + 旧快照，旧件继续可导出（25/25） | B1 | ✓ | 失败→非 2xx + 清空/标 stale，MCP 走 JSON-RPC error |
| S05 | S/high | OCCT 静默回退解析折面（盘缘圆角/带孔抽壳，逐字节相同） | B7 | ◐ | **只写了负向测试，没有任务负责改行为**——B2 体积界对"合法回退"不敏感，B5 只管崩溃/选择器；测试会红而无人认领 |
| S06 | S/high | 面片化无告知 + 阈值不可预测 + 面元数据与几何不符 | B2/B6 | ◐ | B2 只加体积/bbox 不变量，B6 只统一 schema；**没有"FACETED 必须显式失败或带 degraded 标记"的动作/验收** |
| S07 | S/high | 静默夹取（pattern 48→32、linear→16、chamfer safe_d、rollback 99→2） | B9 | ◐ | 几何参数/数量夹取覆盖；**rollback 越界钳位与 chamfer safe_d 不在动作/6 条验收案例** |
| S08 | S/medium | 非几何输入校验（未知单位按 mm、重名参数、min/max 不生效、非 ASCII） | B9 | ◐ | B9 只点名"重名参数→报错"；单位语义与 @param 声明界未列 |
| S09 | S/critical | 圆角不按请求执行：凹边 `dV=0` no-op；R6→R0.49、R4→0.14 仍成功 | B2 | ◐ | **B2 只有"体积减少量上界"，对"少切/没切"不敏感**；验收无"实测半径/壁角=请求值" |
| S10 | S/high | 假特征静默 no-op（`route_tube_ybc`/`unfold_dxf`/`export_stp`/`sheetmetal_flange`） | — | ✗ | 无任务；B9"不支持语义显式拒绝"只点名 thread |
| S11 | S/high | 多体语义缺失 + STEP 拓扑损坏（两 let 只导最后；N 体恒 1 CLOSED_SHELL） | B8 | ✓ | 2/10/100 体的 CLOSED_SHELL/ADVANCED_FACE 计数验收 |
| S12 | S/high | 健康审计/自愈对错体盲 + 假阳性（R40 0 issues；工具体 overcut 误报） | — | ✗ | 只修"产生错体的特征"（B2），不要求审计工具本身能识别错体 |
| S13 | S/medium | `volume_delta`/`volume_before` 字段不实（counterbore 少算通孔；OCCT 链 before=0） | — | ✗ | 无任务覆盖时间线自洽性 |
| S14 | S/medium | `thread="M8"` → Ø9 光孔（静默语义降级） | B9 | ✓ | 实现螺纹或显式 `Err`/unsupported，已列入 6 案例 |
| S15 | S/high | 负/零/自交非法几何被接受并可导出（vol −1000；vol 0 仍 MANIFOLD） | B2/B9 | ✓ | ≤0→Err + `watertight` 不得由 true 变 false |
| S16 | S/high | 圆角只处理前 12 条边（`truncate(12)`）静默丢弃其余 | — | ✗ | 无任务；B2 上界对"少倒几条"不敏感 |
| A01 | A/high | 拔模角系统差 √2（1.5°→1.0607°，2°→1.414°） | B3 | ✓ | 实测壁角 1.5°±0.01° + 体积闭式解 |
| A02 | A/high | 布尔后凸性标签 6/12 错 → 选错边 + DFM 假阳性 | B4 | ✓ | box+hole 的 `edges(convex)`=12 + DFM 不误报 |
| A03 | A/high | 去料变加料/少切（+54.79 / +204.95 / −36.8 且面片化） | B2 | ✓ | 下/上界把错结果变成 `Err`（不要求几何正确，符合计划口径） |
| A04 | A/medium | 多特征布尔链系统性偏大（+0.032% / +0.015~0.018% / +0.035%） | — | ✗ | 计划 §0.1 自己写"需修"但**无任务**；B2 松界抓不到 0.03% |
| A05 | A/high | 相切布尔不可靠（+0.71% 静默错/非流形；occt shared-by-3-faces） | — | ✗ | 无任务；B2 松界抓不到 |
| A06 | A/high | 报告体积≠交付 STL（loft −9.4%；loft +4.70%；齿轮 +0.93%） | — | ✗ | 无"报告体积 vs 网格体积"门 |
| A07 | A/medium | 固定 40 段细分/无弦高容差（面积 −0.164%、STL −0.41%、r500 偏差 1.54 mm） | — | ✗ | 无任务；D1 不涉及网格容差 |
| A08 | A/high | STEP 写读往返不稳定（型腔切进孔壁 +1.6147%） | — | ✗ | 15A 往返门只覆盖 6 个简单组合；B6 只统一 schema |
| A09 | A/medium | 反向工程重建错件（bracket +31.7%、轴 +48.9%） | B9 | ◐ | 只做 `lossy` 标注（诚实化），不改重建精度；验收=标注而非误差门 |
| A10 | A/high | 选择器语义错（`faces(axis_max)` top_k=4 开掉顶+3 侧；无法按坐标/名称选边） | — | ✗ | B5 只修闭环/退化边不选中；top_k 语义与选择器表达力无任务 |
| A11 | A/medium | HLR/DXF 几何丢失与视图不正（X 向孔圆缺失、曲线离散、视图固定偏移） | C3 | ◐ | C3 在 HLR 上加尺寸/标题栏/DXF，**不修 HLR 边丢失与投影对正**；验收不覆盖 X 向孔圆 |
| M01 | M/critical | 无装配建模产品入口（无零件树/配合/DOF；joint=bbox 刚体；求解器不收敛） | C2 | ◐ | C2 只做 4 种配合子集 + BOM + 干涉；无装配树/DOF 诊断；验收 3 件 |
| M02 | M/high | 无 BOM 产品出口（仅演示 manifest 33 行） | C2 | ✓ | 动作明确输出 BOM（件号/数量/材料/质量） |
| M03 | M/critical | 无干涉窄相/实体距离（平板互穿 1 mm 与 50 mm 都 0 检出） | C2 | ◐ | **C2 只写"输出干涉体积报告"，没写修检测器**；验收 3 件装配不覆盖平板互穿 |
| M04 | M/critical | 无 STEP 导入产品入口（6 端点/24 工具/CLI 均无） | C4 | ✓ | `POST /api/import/stp` + MCP + 自产件往返 1e-6 |
| M05 | M/high | 第三方 STEP/DXF/IGES 读入能力缺失（只读自己子集） | C4 | ◐ | 验收对象是**自产** STEP；第三方基准件没有 |
| M06 | M/critical | 无带尺寸/标题栏工程图与可下厂 DXF（0 DIMENSION/0 TEXT） | C3 | ✓ | 3D 约束映射尺寸 + 标题栏 + DXF + 尺寸值 1e-6；唯一主观项"可读"建议改机检 |
| M07 | M/high | 无质量/密度/惯量产品出口 | C1 | ✓ | snapshot + MCP + 3.14 kg（1e-6）+ 平移后 Iyy 对照 |
| M08 | M/high | 无 TNP（面/边 id 是内存地址） | D1 | ◐ | 验收仅"改参数特征树不崩"，**证明不了 id 稳定**；工业级 TNP 多轮 |
| M09 | M/high | 无公差/GD&T 模型与 AP242 PMI | D2 | ◐ | 无 AP242 PMI 数据链路、公差传播、检验表；验收不含 PMI 实体计数 |
| M10 | M/medium | 无设计表/参数扫描/多配置/参数覆盖 API | — | ✗ | 18 任务无 DSL/设计表条目 |
| M11 | M/high | DSL 表达力窄（无 translate/rotate/scale、if/for、跨 let、草图参数化、任意 sweep/loft） | — | ✗ | 无 DSL 任务；C2 只加装配算子 |
| M12 | M/critical | 无曲面建模（球/锥/环面图元、NURBS 输入、NURBS-NURBS 布尔） | — | ✗ | 计划完全未提；audit 判定"自研不可行，多年" |
| M13 | M/high | 钣金能力缺失（flange=平板、unfold no-op、dxf 0 B） | — | ✗ | B1 只把 0 字节变显式错误，不产生能力 |
| M14 | M/medium | 齿轮/花键/螺旋真几何无入口（involute=285 平面；无 helix） | — | ✗ | 只通过 B9 拒绝 thread |
| M15 | M/medium | FEA 只做包围盒理想化，不是 B-Rep 网格 | — | ✗ | 无任务 |
| M16 | M/medium | 机构运动学只有写死曲柄滑块 | — | ✗ | 无任务 |
| M17 | M/high | OCCT 模式解析通道缺失（剖切/G0-G2/曲率/SDF/IGES/HLR）→ 两构建互斥 | C5 | ◐ | C5 只列 IGES/HLR **2/5 项**；剖切/连续性/曲率/SDF 不在动作/验收 |
| M18 | M/high | "OCCT 必须成为默认"无任务承接（默认构建仍面片圆角） | — | ✗ | §0/§10 写了目标，18 任务无一个改默认 feature |
| M19 | M/medium | 前端不可交付（不托管 UI、无安装包、未浏览器验证） | — | ✗ | 无 UI/交付形态任务 |
| M20 | M/high | 性能与规模（29 步 10–11.6 s；48 孔 17 s；50 孔 99 s/48 MB/372 MB；occt 88 s） | D3 | ◐ | **D3 无量化目标**：§10 只写"大件性能达标"，不可自动证明 |
| M21 | M/medium | 验证体系薄弱（体积金标 3 处、无 NIST/ABC、无商用 CAD 交叉校验） | B7 | ◐ | B7 只要求 ≥18 条负向对照，无第三方基准 |
| M22 | M/low | 82 件总装写死并绕过 trait（world 2 零收益） | — | ⊘ | `NEXT_ROUND_PLAN:§8` 明确后置到 15D/后续，属计划主动排除 |
| M23 | M/medium | CI 未在 ubuntu 实跑 / Linux 资产未验证 | D4 | ✓ | ubuntu 实跑 CI + Linux OCCT 资产验证 |
| M24 | M/high | DFM/DRC 规则太薄 + 假阳性（注塑 1 条规则；不查壁厚/BOSS/筋/倒扣/贯通） | B4 | ◐ | B4 只修凸性导致的假阳性；规则覆盖与 DRC 无任务 |
| M25 | M/low | 标准件/型材库不足（无 RHS；轴承仅包络） | — | ✗ | 无任务 |
| M26 | M/medium | IGES 对非 NURBS 实体不可用（writer 只 type 126/128） | B1/C5 | ◐ | B1 只把 0 字节变显式错误；C5 只回补通道，不补 writer 能力 |
| M27 | M/medium | 无第三方 CAD 对导出 STEP 的验收（只自校验/自 parser） | B6/C4 | ◐ | B6 允许"第二套 parser"、C4 用自产件——都足以自洽而不证明第三方可读 |
| R01 | R/critical | OCCT 真实零件崩溃（EdgeParallel closed；Fillet 469 edges；83–177 s 后 0 快照） | B5 | ✓ | 可中止+明确错误/建议半径+<15 s；崩溃→显式失败即修好（能力另见 M01/M17） |
| R02 | R/medium | 失败无部分结果/检查点，失败前烧 83–177 s | B5 | ◐ | B5 第 3 条只要求"可中止+明确错误"，无部分结果/请求级超时验收 |
| R03 | R/low | 服务器无源码/请求体大小限制、无服务端超时/取消 | — | ✗ | 无任务 |
| R04 | R/medium | OCCT 桥接中间句柄不回收（每次泄漏 1 个 Solid） | — | ✗ | 15A 登记未修，本轮计划无条目 |
| R05 | R/high | OCCT 选择器在闭环圆边、曲面法向处整查询失败（NormalParallel curved face） | B5 | ◐ | B5 第 1 条覆盖 EdgeParallel/EdgeConvexity；NormalParallel/曲面未列 |
| D01 | D/high | STEP schema 分叉（解析 AP242；OCCT AP214 + Open CASCADE 默认头） | B6 | ✓ | 两种构建都 AP242 + schema 断言（需同时断言实体，防"只改头"） |
| D02 | D/medium | 权威文件 7 处错误仅 errata 记录、正文未改 | — | ✗ | 无任务改契约/计划/交接正文 |
| D03 | D/medium | 自述数字/报告/注释脱节 + 工具名不副实（README/T11.log/selector 文档/§0/report） | — | ✗ | B7 是测试门，不产生文档一致性门 |
| D04 | D/low | STEP 产品名/`part_name` 丢失（drill_hole；occt=COMPOUND） | — | ✗ | 无任务（可在 B6 顺手做，计划未写） |

---

## §4 覆盖率算术（全部数字可由 `register.json` 复算，见附录）

### 4.1 总体（分母 63）

| 指标 | 值 |
|---|---|
| covered(full) / total | **17 / 63 = 27.0%** |
| covered(full+partial) / total | 37 / 63 = **58.7%** |
| 半权 full+0.5partial | 27.0 / 63 = 42.9% |
| 加权（181）full | 61 / 181 = **33.7%** |
| 加权 full+partial | 116 / 181 = **66.3%** |
| 加权半权 | 90.5 / 181 = 50.0% |
| 无任何任务（none+out） | 26 / 63 = **41.3%** |
| 未被 full 覆盖 | 46 / 63 = **73.0%** |

### 4.2 按 class（S 是信任杀手，单独强调）

| class | 条目 | full | partial | none | out | 严格 | 含 partial |
|---|---|---|---|---|---|---|---|
| **S 静默错误** | 16 | **7** | 5 | 4 | 0 | **43.8%** | 75.0% |
| A 算法错误 | 11 | 3 | 2 | 6 | 0 | 27.3% | 45.5% |
| M 能力缺失 | 27 | 5 | 11 | 10 | 1 | 18.5% | 59.3% |
| R 崩溃/鲁棒 | 5 | 1 | 2 | 2 | 0 | 20.0% | 60.0% |
| D 契约/文档 | 4 | 1 | 0 | 3 | 0 | 25.0% | 25.0% |

**S 类单列**：7 条 full（S01/S02/S03/S04/S11/S14/S15）里只有 S01/S02/S03/S04 属于"5 条静默错误"清单；**S05（静默回退）、S06（面片化无告知）、S09（圆角降级）三条最贴近真实交付的 S 全部只有 partial**，S10/S12/S13/S16 四条零任务。S 类的"含 partial 75%"是被 5 条 partial 抬上去的，**真实可交付的解决率按 full 只有 43.8%**。

### 4.3 按 Phase（三个数，回答"只做 15B / 只做 15B+15C / 全做完"）

| 口径 | 15B（B1–B9） | 15B+15C（+C1–C5） | 全部（+D1–D4） |
|---|---|---|---|
| 严格 full | **19.0%**（12/63） | **25.4%**（16/63） | **27.0%**（17/63） |
| 含 partial | 38.1%（24/63） | 49.2%（31/63） | 58.7%（37/63） |
| 半权 | 28.6% | 38.9% | 42.9% |
| 加权严格 | 23.8% | 32.6% | 33.7% |
| 加权含 partial | 41.4% | 60.2% | 66.3% |

> 注：15D 只把 4 条 K 从"无任务"变成"partial/full"（M08/M09/M20 partial + M23 full），因此"15B+15C → 全部"的严格覆盖只涨 **1.6 个百分点**，而工时涨 **25–38 天（占 46.7%）**。这是 90% 算术里最关键的一条。

### 4.4 按 severity

| sev | 条目 | full | partial | none | out | 严格 | 含 partial |
|---|---|---|---|---|---|---|---|
| critical | 10 | 6 | 3 | 1 | 0 | 60.0% | **90.0%** |
| high | 29 | 9 | 10 | 10 | 0 | 31.0% | 65.5% |
| medium | 20 | 2 | 7 | 11 | 0 | 10.0% | 45.0% |
| low | 4 | 0 | 0 | 3 | 1 | 0% | 0% |

critical 的"含 partial 90.0%"是本报告里唯一正好 90% 的格子——它由 3 条 partial（M01 装配入口、M03 干涉窄相、M17 OCCT 通道）凑出，**这 3 条恰好是"能不能真正交付"的主缺口**；把它当"解决"是不诚实的（见 §6.3）。

### 4.5 uncovered 清单（26 条，按 severity 排序）

- **critical（1）**：M12 无曲面建模（NURBS/球锥环/NURBS 布尔）。
- **high（10）**：S10 假特征 no-op、S12 健康审计盲/假阳性、S16 圆角 12 边截断、A05 相切布尔、A06 报告体积≠STL、A08 STEP 往返 +1.61%、A10 选择器语义、M11 DSL 表达力、M13 钣金、M18 OCCT 未默认。
- **medium（11）**：S13 volume 字段不实、A04 布尔链偏差、A07 40 段细分、M10 设计表、M14 齿轮/螺旋、M15 FEA 包围盒、M16 机构、M19 前端不可交付、R04 OCCT 句柄泄漏、D02 契约勘误未落正文、D03 自述数字/注释脱节。
- **low（3）**：M25 标准件/型材库、R03 无大小限制/超时、D04 STEP 产品名。
- **out_of_scope（1）**：M22 82 件 world 2（计划 §8 明确后置）。

### 4.6 partial 清单（20 条，逐条写"缺什么"）

| ID | 计划任务 | 缺什么 |
|---|---|---|
| S05 | B7 | 缺"回退必须显式化"的行为任务（B7 只写测试） |
| S06 | B2/B6 | 缺 `degraded` 标记与"FACETED 即失败/标注"验收 |
| S07 | B9 | 缺 rollback 越界、chamfer `safe_d` 的显式错误 |
| S08 | B9 | 缺未知单位、@param min/max、非 ASCII 的校验口径 |
| S09 | B2 | 缺**下界**不变量（实测半径/体积减少量 = 请求值） |
| A09 | B9 | 缺重建精度门（只标 `lossy`，不保证正确） |
| A11 | C3 | 缺 HLR 几何修复（曲面边/非 Z 孔圆/投影对正） |
| M01 | C2 | 缺零件树/DOF/约束编辑与求解器收敛验收 |
| M03 | C2 | 缺"检测器修好"的动作与平板互穿负向用例 |
| M05 | C4 | 缺第三方 STEP/DXF/IGES 基准件与体积门 |
| M08 | D1 | 缺"跨重建 PersistentId 集合不变"的机检口径 |
| M09 | D2 | 缺 AP242 PMI 链路、公差传播、检验表 |
| M17 | C5 | 缺剖切/连续性/曲率/SDF 4 项（只 IGES/HLR） |
| M20 | D3 | 缺量化阈值（29 步/48 孔/50 孔/响应体积） |
| M21 | B7 | 缺第三方基准（NIST/ABC/商用 CAD 对照） |
| M24 | B4 | 缺规则覆盖（壁厚/BOSS/筋/倒扣/贯通槽）与 DRC |
| M26 | B1/C5 | 缺实体 IGES 实现（只诚实化 0 字节） |
| M27 | B6/C4 | 缺第三方 CAD/OCCT 读入验收 |
| R02 | B5 | 缺部分结果/检查点/请求级超时 |
| R05 | B5 | 缺曲面法向（NormalParallel）与整查询失败策略 |

---

## §5 反向检查：哪些任务不对应任何 K 条目？

### 5.1 结论：18/18 个任务都至少映射到 1 条 K，"零映射任务"为 0

| 任务 | full 条数 | partial 条数 | 说明 |
|---|---|---|---|
| B1 | 3（S02/S03/S04） | 1（M26） | 信任门，映射扎实 |
| B2 | 4（S01/S02/S15/A03） | 2（S06/S09） | 计划里最强的一条 |
| B3 | 1（A01） | 0 | 单点修，干净 |
| B4 | 1（A02） | 1（M24） | 只修假阳性，规则覆盖没有 |
| B5 | 1（R01） | 2（R02/R05） | 崩溃修好，选择器/部分结果只 partial |
| B6 | 1（D01） | 2（S06/M27） | schema 统一，面片化不归它 |
| B7 | **0** | 2（S05/M21） | **只产测试，不产修复**——这是"计划以为覆盖"的机制来源 |
| B8 | 2（S02/S11） | 0 | 多体语义 + 拓扑，干净 |
| B9 | 2（S14/S15） | 3（S07/S08/A09） | 参数校验，覆盖面好 |
| C1 | 1（M07） | 0 | 性价比最高，符合计划自评 |
| C2 | 1（M02） | 2（M01/M03） | BOM full；装配入口/干涉只 partial |
| C3 | 1（M06） | 1（A11） | 图纸最小闭环 full；HLR 几何不归它 |
| C4 | 1（M04） | 2（M05/M27） | 入口 full；第三方兼容只 partial |
| C5 | **0** | 2（M17/M26） | 只回补 2/5 通道 |
| D1 | **0** | 1（M08） | 只有"不崩"验收 |
| D2 | **0** | 1（M09） | 只有"参与"，无 PMI/传播 |
| D3 | **0** | 1（M20） | 无量化阈值 |
| D4 | 1（M23） | 0 | CI 实跑，干净 |

所以"计划 60% 工时投在不对应任何缺陷的任务上"这个假设**不成立**；90% 的问题另有三个来源：

1. **26 条 K 完全没有任务**（41.3% 分母）——不是"任务跑了偏"，是"分母没被排进计划"；
2. **15D 工时/覆盖比失真**：15D 占 25–38 天（总 53–82 天的 **46.7%**），只把 **4 条 K（6.3%）** 从无任务变成 partial/full（其中 1 条 full）。D1/D2 单轮不可能，D3 无验收阈值，等于把近一半预算投到"单轮拿不到可验收结果"的地方；
3. **4 个目标写在计划里但没有任何任务承接**：
   - §0 "OCCT 必须成为默认" → M18（无任务）；
   - §1 约束 2 "不许再引入新的静默降级" → S05/S06/S09/S10（B1 只管 HTTP 层，B7 只写测试）；
   - §10 15B 验收 "EXAM_RESULT 里所有错结果/静默夹取都变成显式错误" → 该清单里的 S09（R6→0.49）、A04、A05、S16 都没有动作；
   - B8 "先定多体语义" → 这是开放设计决策，不是可验收动作（B8 后半段可验收）。

### 5.2 反面证据：计划自己承认的"判定用语"与任务清单不匹配

`NEXT_ROUND_PLAN:§0.1` 把"拔模+多特征布尔链 0.015–0.035% 系统偏差"写成"可接受但需修"，但 18 个任务里没有一条接它（A04 判 none）。同理 §0.1 把 N5 面片化"归入 B2/B6"，但 B2/B6 的动作都不包含"降级告知"（S06 只 partial）。**计划的"归入"列不等于任务的"动作"列**——这是本次审查判 partial 最多的一类理由。

---

## §6 90% 可达性结论（最重要）

### 6.1 按计划原样执行，预计解决率

- **分母**：63 条开放原子缺陷（§1.3）。
- **分子（严格）**：17 条 full —— S 7 + A 3 + M 5 + R 1 + D 1。
- **预计解决率 = 17/63 = 27.0%**；乐观上限（把 partial 也算"碰到"）= 37/63 = **58.7%**；半权 42.9%；加权严格 33.7%。
- 分阶段：只做 15B = 19.0%；15B+15C = 25.4%；全做完 = 27.0%（15D 只 +1.6 pt）。

### 6.2 要达 90% 必须新增哪些动作（可执行动作级，不是"加强测试"）

按投入产出排序（建议插入现计划波次）：

1. **B10 静默降级显式化（0.5–1 天 + 测试）**：`AutoKernel` 的 fallback、解析表示丢失（FACETED）、圆角二进制降级（R6→0.49）、凹边 no-op、`truncate(12)`、假特征统一返回 `degraded:true/reason` 或 `Err`；6 条负向用例。覆盖 S05/S06/S09/S10/S16（5 条 S，全部 high+）。
2. **B11 交付一致性门（1–2 天）**：同一模型 `snapshot.volume` = STL 散度积分体积 = STEP 重解析体积（1e-6）；`FACETED_BREP` 必须带原因标记；面 `surface_kind` 与几何一致。覆盖 S06/A06/A07/A08。
3. **B12 布尔精度与退化门（2–3 天）**：多特征链偏差 ≤0.005%（独立 STL 积分对照）；相切/共面/重复实体专用用例；空/零间隙必须 `Err`。覆盖 A04/A05。
4. **B13 诊断诚实性（1–2 天）**：`audit_geometry_health` 复用 B2 不变量并加 −52% 负向用例；`volume_before/after/delta` 自洽；DFM 假阳性清零。覆盖 S12/S13 与 M24 的一部分。
5. **C6 图纸几何正确性（2–3 天）**：HLR/DXF 修曲面边与 X 向孔圆、三视图投影对正；出图验收增加"DIMENSION 数 ≥ 视图特征数、数值 1e-6、无零长度边"。覆盖 A11 并强化 M06。
6. **C7 装配窄相 + 实体距离（3–5 天）**：BVH + 三角形对求交、最小间隙；验收加"平板互穿 1 mm/50 mm 必须检出、0.5 mm 间隙必须 0"。覆盖 M03，强化 M01。
7. **C8 第三方导入基准（2–3 天）**：NIST/ABC 或供应商 STEP 各 ≥5 件 + 体积/拓扑门；CATIA 脚本纳入验收。覆盖 M05/M27。
8. **D5 OCCT 默认化 + 全 5 项解析通道（3–5 天）**：默认 feature=occt；剖切/连续性/曲率/SDF 一并回补；实体 IGES。覆盖 M18/M17/M26。
9. **D6 参数化表达力（3–5 天）**：translate/rotate/scale、跨 `let` 串接、`if/for`、草图参数点；设计表/参数覆盖 API。覆盖 M11/M10。
10. **D7 文档与元数据（1–2 天）**：§12b 7 条勘误落正文；自述数字 CI 生成；STEP `FILE_NAME/PRODUCT` 用 `part_name`。覆盖 D02/D03/D04。
11. **修订 4 处验收口径（0.5 天）**：B2 的"所有错结果"改为枚举 13 条案例；D1 加"3 次重建 PersistentId 集合不变"；D2 加"STEP PMI 实体计数 ≥N"；D3 给数值阈值（29 步 ≤2 s、48 孔 ≤2 s、50 孔 ≤10 s、`/api/evaluate` ≤5 MB）。
12. **写范围声明（0.5 天，必须由 Lead 批准）**：把 13 条单轮不可能项移出"单轮分母"并写进计划 §范围，而不是留在分母里等 90% 自动成立。
13. **加一波资源**：以上 1–12 估算 **+45–60 人日**（≈ 再一个 15B+15C 的规模）。若不加资源，90% 只能靠缩分母。

### 6.3 单轮内不可能解决的条目（单列，给出处置建议）

**判据**：需要 NURBS 内核、多年工程、第三方基准/外部 CAD、或与已选内核绑定不可解，**且计划没有也不该在单轮内排**。

| ID | 条目 | 为什么单轮不可能 | 建议处置 |
|---|---|---|---|
| M12 | 无曲面建模（NURBS/球锥环/NURBS-NURBS 布尔） | audit 明确"自研不可行，需集成 OCCT/Parasolid，多年" | **显式排除出单轮分母 + 范围声明**（否则 90% 数学上无解） |
| M11 | DSL 完整表达力（控制流/跨 let/任意 sweep/loft） | G12 估 3–6 人月；单轮最多 translate/rotate/scale + 跨 let | 排除完整项，只做 D6 子集 |
| M13 | 钣金（折弯/K 因子/展开/展开图） | 需独立钣金内核 + 图纸，> 1 人年 | 排除 + 范围声明 |
| M14 | 齿轮/花键/螺旋真几何 | 需渐开线/螺旋曲面建模，依赖 M12 | 排除 + 范围声明 |
| M15 | B-Rep 网格 FEA | 需网格生成 + 求解器，独立产品线 | 排除 + 范围声明 |
| M16 | 通用机构运动学 | 需装配树/DOF（M01）+ 多轮 | 排除 |
| M19 | 桌面壳/安装包/UI 交付 | 产品化工程，与几何无关 | 排除 |
| M25 | 标准件/型材库 | 数据工程，非内核 | 排除 |
| M10 | 设计表/多配置 | G12 3–6 人月；单轮可只做参数覆盖 API | 部分排除（保留 API 子项） |
| M18 | OCCT 默认化 | 依赖 C5 全 5 项 + D4 CI + Linux 资产，单轮可行性存疑（本审查判 no） | 移入 D5，与 C5 合并排期 |
| A04 | 多特征布尔链 0.03% 偏差 | 需重写解析布尔/收紧合并器（依赖 M12 底座） | 接受 <90% 或标"已知偏差" |
| A05 | 相切布尔鲁棒 | 需全局容差体系（G6，6–12 人月） | 接受或显式拒绝相切输入 |
| M22 | 82 件 world 2 迁移 | 计划 §8 已主动后置 | 已 out_of_scope，保持 |

> 处置二选一（必须明确写，不能含糊）：**（a）显式排除出单轮分母 + 在计划里写范围声明**；或 **（b）接受单轮 <90%**。本审查建议 (a)，因为把 13 条多轮项留在分母却既不做也不声明，本质是"用分母注水"——最终 90% 一定靠改口径凑出来。

### 6.4 明确回答：90% 在什么口径下可达？该口径诚实吗？

- **口径 A（唯一诚实且可执行的）**：分母 = 63 − 13（多轮项显式排除）= **50 条**；单轮把 20 条 partial 全部升 full（+20）并把 25 条 none 中单轮可做的 13 条补上（+13），加现有 17 = **50/50 = 100%**，90% 自然可达（只需 ≥45/50）。**代价**：新增 12 组动作（+45–60 人日）+ 范围声明。这个口径诚实，但**不是"按原计划执行"**，而是"计划扩 1.6 倍后"。
- **口径 B（不诚实）**：把分母换成计划自列的 13 条（§0 的 5 条 + §0.1 的 8 条）→ 13/13 = 100%。这是**自选分母**，且其中 S09/A04/A05/S16 根本没有任务（见 §5.2），实际连 13 条都覆盖不了 full。
- **口径 C（不诚实）**：只看 10 条 critical 且把 3 条 partial 当"解决" → 9/10 = 90.0%。这 3 条 partial 是 M01（无装配入口）、M03（干涉窄相坏）、M17（OCCT 少 5 项通道）——**恰好是"能不能交付"的三个主缺口**，把它们算"解决"等于用口径抹掉最贵的部分。
- **口径 D（按原计划 + 全缺陷口径）**：27.0%（严格）/ 58.7%（乐观）。**不可达 90%**。

**结论（不加修饰）**：按现行 18 任务 53–82 天的计划，对"全部已查出的问题"的严格解决率是 **27.0%**；乐观口径也只有 **58.7%**。`90%` **在诚实口径下不可达**；可达的唯一路径是**改计划**：写范围声明排除 13 条多轮项（分母 63→50），并新增 §6.2 的 1–12 动作（约 +45–60 人日）。如果 Lead 决定不改计划，就应当在计划里把目标从"90%"改成"15B 完成时 13 条关键缺陷清零 + 严格覆盖率 ~27%"，并说明理由——**这比用口径凑 90% 诚实。**

---

## 附录 A：关键引用（文件:行）

- 计划任务与验收：`docs/NEXT_ROUND_PLAN.md:67-135`（B1–B9）、`:141-169`（C1–C5）、`:177-180`（D1–D4）、`:232-234`（§10 验收口径）、`:16`（"OCCT 必须成为默认"）、`:59-61`（工时 14–22 / 14–22 / 25–38 天）。
- 五条静默错误：`docs/evidence/independent_audit/LEAD_PROBES.md:10-60`；`docs/AETHER_CAD_CAPABILITY_ASSESSMENT.md:118-130`；`docs/evidence/deep_test/DEEP_TEST_SUMMARY.md:30-36`。
- 圆角降级/no-op：`docs/evidence/independent_audit/EXAM_RESULT.md:125-178`；`docs/INDUSTRIAL_AUDIT.md:412-425`。
- 干涉窄相：`docs/INDUSTRIAL_AUDIT.md:391-410`。
- 多体/拓扑：`docs/evidence/deep_test/DEEP_TEST_MATRIX.md:230-243`。
- 凸性标签：`docs/evidence/independent_audit/CAPABILITY_AUDIT.md:203-220`。
- 拔模 √2：`docs/evidence/independent_audit/CAPABILITY_AUDIT.md:259-263`；`EXAM_RESULT.md:180-195`。
- 距离清单：`docs/evidence/independent_audit/CAPABILITY_AUDIT.md:404-423`；`docs/INDUSTRIAL_AUDIT.md:545-564`（G1–G14）。
- 15A 已修证明：`docs/PHASE15A_REPORT.md:108-115`、`:131-157`；`docs/evidence/T6.log`、`T3.log`、`T3b.log`、`T11_final_gates.log`、`plan_review/FOLLOWUP_REVIEW.md`。
- 契约勘误与深层缺陷：`docs/PHASE15_HANDOVER.md:939-951`（§12b）、`:959-972`（§12c）。

## 附录 B：复算命令（本机只有 `python`，没有 `python3`）

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export PYTHONIOENCODING=utf-8

# 0) 来源行数 / matrix.json 记录数
wc -l docs/NEXT_ROUND_PLAN.md docs/evidence/independent_audit/CAPABILITY_AUDIT.md \
      docs/INDUSTRIAL_AUDIT.md docs/evidence/independent_audit/EXAM_RESULT.md \
      docs/evidence/independent_audit/LEAD_PROBES.md docs/evidence/deep_test/DEEP_TEST_MATRIX.md \
      docs/evidence/deep_test/DEEP_TEST_SUMMARY.md docs/AETHER_CAD_CAPABILITY_ASSESSMENT.md \
      docs/PHASE15_HANDOVER.md docs/evidence/plan_review/FOLLOWUP_REVIEW.md \
      docs/PHASE15A_REPORT.md docs/PHASE15A_WORK_ARCHIVE.md
python -c "import json;m=json.load(open('docs/evidence/deep_test/matrix.json',encoding='utf-8'));print('rows',len(m['rows']))"   # -> rows 66

# 1) 登记表自检 + 覆盖率复算（分母 63 / 加权 181）
python - <<'PY'
import json
E=json.load(open('docs/evidence/plan_audit/register.json',encoding='utf-8'))
W={"critical":5,"high":3,"medium":2,"low":1}
D=[e for e in E if e['status_now']!='fixed_in_15A']
F=[e for e in E if e['status_now']=='fixed_in_15A']
c=lambda s:len([e for e in D if e['coverage']==s])
print('entries',len(E),'denominator',len(D),'fixed',len(F))
print('full/partial/none/out',c('full'),c('partial'),c('none'),c('out_of_scope'))
f=[e for e in D if e['coverage']=='full']; p=[e for e in D if e['coverage']=='partial']
Wt=sum(W[e['sev']] for e in D)
print('strict %.1f%% loose %.1f%% weighted %.1f%% weighted-loose %.1f%%'%(
 100*len(f)/len(D),100*(len(f)+len(p))/len(D),
 100*sum(W[e['sev']] for e in f)/Wt,
 100*(sum(W[e['sev']] for e in f)+sum(W[e['sev']] for e in p))/Wt))
PY
# -> entries 72 denominator 63 fixed 9
# -> full/partial/none/out 17 20 25 1
# -> strict 27.0% loose 58.7% weighted 33.7% weighted-loose 66.3%

# 2) 核对"计划原文是否真的没有默认 feature 切换"
grep -n "默认" docs/NEXT_ROUND_PLAN.md      # 只有"默认 178 全绿 / 默认构建也要"等，无 "默认 feature=occt"
grep -n "features occt" docs/NEXT_ROUND_PLAN.md

# 3) 核对 fixed_in_15A 的测试名/日志
grep -rn "the_gate_would_have_caught_the_un_shelled_export\|concave_fillet_adds_material_and_is_not_rejected\|open_top_shell_feasibility_is_per_axis\|seam_edges_are_smooth_not_an_error" crates/ | head
ls docs/evidence/T6.log docs/evidence/T3.log docs/evidence/T3b.log docs/evidence/T11_final_gates.log
```

## 附录 C：本审查未纳入原子表的记录（防止"用删条目达标"）

以下类别**不计入分母**，理由写在括号里（不是缺陷，或无法归因，或属产品定位）：

1. 商业/定位类：PDM/PLM、CAM、多用户/权限、安装包与许可、cadrum 单人维护风险、OCCT LGPL 再分发（产品/法务定位，非几何缺陷）。
2. 通道/格式边缘：3MF 只在 MCP bundle（可用但无 HTTP 通道）、渲染画质、GPU 离屏（未评估）、标准件目录只有 ISO 紧固件（并入 M25）。
3. 审计环境限制：内存/OOM 未测、第三方 CAD 无实机（→ 记为 M27 验证缺口而非缺陷）、CATIA 会话未驱动、release 性能未测。
4. 已被 15A 修复的 9 条（F01–F09，§2.3 单列）。
5. 自引入并已修的两条测试门停问题中只保留 F09（其余并入 F07/F08 的修复记录）。

> 如果你是从"90% 怎么算"翻到这里的：请注意分母是 **63**，不是 72；9 条已修条目单列在 §2.3，任何把它们重新塞回分母或偷偷删掉的做法都会改变算术，本报告两种都拒绝。
