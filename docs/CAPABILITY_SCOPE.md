# 能力范围与解禁台账（CAPABILITY SCOPE）

> **这份文件回答两件事**：
> ① 现在对外**只敢声称**什么能力（写进 README 的措辞以此为准）；
> ② 每一条"暂不支持"**什么时候、靠哪个工作包**解禁（用户要求：范围先接受，但必须写清后续怎么优化掉）。
>
> **维护者**：每完成一个 WP，由该 WP 代理更新对应行状态；Lead 在波次收尾时复核。
> **基线**：`master @ f41ff8b`（Phase 15A 之后、Phase 16 之前）；台账由 WP0.4 在 `master @ 0f8e5cc` 上按 V3 §2.3/§4 复核并收口。**状态取值**：未解禁（必须附原因） / 进行中（必须附已开工 WP 与证据） / 已解禁（必须附判据绿与报告链接） / 已验证不可行（须附证据 + Lead 复核）。

---

## 1. 当前对外能力声明（README 用这段，改措辞前先改本文件）

**权威原文**（`docs/NEXT_ROUND_PLAN_V3.md` §2.3；README 的「当前能力范围」小节逐字引用，两处口径必须一致）：

> AETHER-CAD 当前是**参数化解析单件建模 + 可自校验 STEP 导出**工具：对无自由曲面的棱柱/回转件可把体积/质心算到闭式解级，并导出可复现 STEP。
> 它不是装配设计、工程图或 NURBS 曲面工具，交付前需人工核验。

**补充口径**（只许细化上一段，不许扩大）：

> 对无自由曲面的棱柱/回转类零件，可把体积/质心/面积算到闭式解级（相对误差 1e-15~1e-8），并导出可复现的 STEP——
> schema 尚未统一：OCCT 路径为 **AP214**，解析路径的 schema 以导出 bundle 的 `schema` 字段实测为准（WP0.3 收口），WP0.3 前**不得**把两条路径合并称为 AP242（见 §3「D 契约不实」）；
> 直孔、沉孔、多边形拉伸/回转、布尔、阵列、抽壳（无孔）可用。已知边界见 §2。

**5 条限制**（本文件为唯一权威来源；README 目前只在「Known / Remaining Boundaries」写出其中一部分，WP-X2 能力声明重写时统一补齐）：

1. 圆角/倒角在默认构建是**折面近似**，真 B-Rep 圆角需 `--features occt`（且真实零件可能失败）；
2. 面片化的 STEP **不带 degraded 标记**（WP-S2 修复前），下游无法自动识别；
3. 失败不总反映在 HTTP 状态码（WP-S1 修复前），调用方必须自己校验载荷；
4. 无装配入口、无尺寸图纸、无 STEP 导入、无质量/惯量出口（WP-D1~D5 修复前）；
5. 不支持 NURBS/自由曲面、钣金、齿轮螺纹、B-Rep 网格 FEA、大装配（见 §2 台账）。


### 1.1 当前实测数字（自动生成，禁止手改）

> 本小节由 `tools/docs_gate/gen.py` 从仓库内**已提交的实测台账/JSON** 自动生成，由 `tools/docs_gate/check.py` 校验（验收命令：`python tools/docs_gate/check.py` 必须 PASS）。
> **不要手改这里的数字**：实测变了 → 重跑门禁并更新证据台账 → 重跑生成器。**会漂移的已知数字**在块外出现即判 FAIL（`tools/docs_gate/outside_numbers.json`）；其余块外数字目前仅人工复核，不得当作"已自动核实"。
> **数据源（单一来源，不混用）**：测试数 = `docs/evidence/docs_gate/test_counts.json`（Lead 每波更新）；Gate-S = 修复前 `report_baseline.json`/`report_full.json`（v1）与冻结后的 `report_baseline_v2.json`/`report_full_v2.json`（v2；见 `docs/evidence/gate_s/FREEZE.md`）。两组分开标注，不把 v1 的 lie 数当"当前验收基线"。

<!-- AUTO:test-counts -->
**测试数量（自动生成，禁止手改；单一数据源 `docs/evidence/docs_gate/test_counts.json`，由 Lead 每波门禁更新）**

- 默认构建 **818** / OCCT 构建 **470**
- 来源：`Lead gate W7 --list @ 4191694 (final master product code a881a35 + WP-X1/SLIE/I8): default=product OCCT 818, occt crate suite 470, analytic(no-default-features) 644`；更新于 `2026-12-07T22:40:00+08:00`
- 说明：Lead 每波门禁后用 cargo test -- --list 实测覆盖本文件（单一数据源）；docs_gate 只读本文件，不再自带任何测试数。
<!-- /AUTO:test-counts -->

**修复前基线 v1**（本轮唯一对照起点；不是当前状态）：

<!-- AUTO:gate-s-v1-baseline -->
**Gate-S 修复前基线 v1（fast）（自动生成，禁止手改；数据源 `docs/evidence/gate_s/report_baseline.json`）**

- 修复前基线 v1：fast 档、**138** 条用例；被测源码 `0f8e5cc`（工作树含未提交改动）；生成于 `2026-12-06T01:12:35+0800`
- pass **49** / refused **4** / lie **78**（其中 S 类 **48**）/ unknown **7**
- fixed_ratio **0.3551**、resolved_ratio **0.3841**
<!-- /AUTO:gate-s-v1-baseline -->

<!-- AUTO:gate-s-v1-full -->
**Gate-S 修复前基线 v1（full）（自动生成，禁止手改；数据源 `docs/evidence/gate_s/report_full.json`）**

- 修复前基线 v1：full 档、**165** 条用例；被测源码 `0f8e5cc`；生成于 `2026-12-06T01:25:36+0800`
- pass **61** / refused **4** / lie **93**（其中 S 类 **48**）/ unknown **7**
- fixed_ratio **0.3697**、resolved_ratio **0.3939**
<!-- /AUTO:gate-s-v1-full -->

**当前 v2 基线**（`gate-s/baseline-v2` 冻结后的最新实测）：

<!-- AUTO:gate-s-v2-baseline -->
**Gate-S 当前 v2 基线（fast，冻结 tag `gate-s/baseline-v2`）（自动生成，禁止手改；数据源 `docs/evidence/gate_s/report_baseline_v2.json`）**

- 当前 v2 基线：fast 档、**141** 条用例；被测源码 `78b17e3`（工作树含未提交改动）；生成于 `2026-12-06T02:01:40+0800`
- pass **67** / refused **2** / lie **60**（其中 S 类 **30**）/ unknown **12**
- fixed_ratio **0.4752**、resolved_ratio **0.4894**
<!-- /AUTO:gate-s-v2-baseline -->

<!-- AUTO:gate-s-v2-full -->
**Gate-S 当前 v2 基线（full，冻结 tag `gate-s/baseline-v2`）（自动生成，禁止手改；数据源 `docs/evidence/gate_s/report_full_v2.json`）**

- 当前 v2 基线：full 档、**168** 条用例；被测源码 `78b17e3`（工作树含未提交改动）；生成于 `2026-12-06T02:14:59+0800`
- pass **80** / refused **2** / lie **74**（其中 S 类 **30**）/ unknown **12**
- fixed_ratio **0.4762**、resolved_ratio **0.4881**
<!-- /AUTO:gate-s-v2-full -->

### 1.1b 空结果 / 零间隙 / 退化几何的判定口径（WP-S7，S02/S15）

- **空结果不是成功**：`boolean_intersect` 的两实体不相交、或只以**零间隙**相切时，交集不包含
  任何封闭体积。AETHER-CAD 把这种结果作为**显式错误**（`Err` + 原因 + 两个操作数体积）返回，
  不返回"体积 0 的空实体"，也不导出 STEP/STL/IGES；`boolean_subtract` 把 base 全部吃掉同理。
  "过盈检查"语义（想要 0 体积而不是失败）目前没有专用 API，不得依赖空交集表达。
- **判定是体积阈值，不是距离容差**：一个构造结果/布尔结果是否算"实体"，由**封闭体积**阈值
  决定——默认 `DEFAULT_MIN_SOLID_VOLUME_MM3 = 1e-9 mm³`，可用环境变量
  `AETHER_MIN_SOLID_VOLUME_MM3`（mm³，正、有限）覆盖。零间隙求交被拒是因为交集封闭体积 ≈ 0，
  **不是**因为比较了某个间隙距离容差。内核构造/布尔入口与 STEP 写入器共用同一个阈值
  （`aether_kernel::step_io::min_solid_volume_mm3()`），不存在"内核接受、导出拒绝"的分裂。
- **负/零尺寸、退化边、自交 profile**：在构造层即返回显式 `Err`（带参数名 / 边号 / 坐标），
  不会生成实体，也不会进入导出通道。OCCT 路由遵守同一规则：**校验错误不回退到另一后端**
  （否则 `box(dx = -10)` 会在 OCCT 回退里变成 +1000 mm³ 的"成功"实体）。


---

## 2. 解禁台账（8 条；每条四列齐全：解禁条件 / 对应 WP / 措辞何时改 / 当前状态）

> **四列是硬要求**（WP0.4 收口口径）：
> ① **解禁条件**必须是可判定判据（测试名 / Gate-S 字段 / 数值阈值），不许写"后续优化"这类空话；
> ② **对应 WP** 必须是 `docs/NEXT_ROUND_PLAN_V3.md` §4 中真实存在的编号（WP0.1–0.4 / WP-S1–S13 / WP-K1–K11 / WP-D1–D6 / WP-I1–I10 / WP-X1–X2，共 46 个）；
> ③ **措辞何时改**必须指向具体动作（本表统一落在 WP-X2「能力声明重写」）；
> ④ **当前状态**必须写"未解禁 + 原因"（或"进行中 + 证据"、"已解禁 + 报告"，取值见 §4）。

| # | 暂不支持（排除项） | 解禁条件 | 对应 WP | 措辞何时改 | 当前状态 |
|---|---|---|---|---|---|
| S1 | **NURBS / 自由曲面**、NURBS-NURBS 求交 | `nurbs_patch_volume_matches_reference` 绿 + `tolerance_propagates_through_boolean` 绿 + Gate-S 有 ≥3 条 NURBS 用例 PASS | WP-K8 + WP-K9 | 两条判据都绿后，WP-X2 重写 README 能力声明时删去"不是 NURBS 曲面工具"里的 NURBS 一项 | **未解禁** — 两条判据均无提交（复核时点 `0f8e5cc`，Phase 16 交接明示 46 个 WP 一个都未开始）；且 NURBS-NURBS 通用修剪、torus/NURBS 抽壳仍未实现（README「Known / Remaining Boundaries」） |
| S2 | **钣金**（折弯 / K 因子 / 展开图） | `sheetmetal_unfold_matches_closed_form` 绿 + 展开图 DXF 含 DIMENSION（`dxf_has_dimension_and_text` 绿） | WP-I7（前置 WP-K7、WP-D4） | 两项都绿后，WP-X2 重写能力声明时加入钣金 | **未解禁** — WP-I7 属档 3、无提交；前置 WP-K7（曲面图元）与 WP-D4（2D 图纸闭环）也未开工 |
| S3 | **齿轮 / 螺纹 / 螺旋**真几何 | `involute_gear_volume_matches_closed_form` 绿，相对误差 ≤1e-6，且几何为真曲面（非折面近似） | WP-I8（前置 WP-K8 曲面内核） | 该判据绿后，WP-X2 重写能力声明时加入齿轮/螺纹 | **未解禁** — WP-I8 属档 3、无提交；当前 `thread="M8"` 走光孔路径（S 类缺陷，由 WP-S6 改成显式 `Err` + 替代路径提示），真螺纹几何尚不存在 |
| S4 | **B-Rep 网格 FEA** | `tet_mesh_converges_on_cantilever` 绿 + 与解析算例交叉验证 ≤2% | WP-I9（前置 WP-K9 容差体系） | 两项都绿后，WP-X2 重写能力声明时加入 FEA | **未解禁** — WP-I9 属档 3、无提交；`aether-assembly` 现有 voxel FEA 与 B-Rep 四面体网格 FEA 不是同一能力，不得用它充当解禁证据 |
| S5 | **装配树 / DOF / 机构运动学** | `dof_solver_converges_3parts` 绿 + 3 件以上装配 DOF 诊断有报告 | WP-I3（前置 WP-D2 装配入口） | 该判据绿后，WP-X2 重写能力声明时加入装配/机构 | **未解禁** — 当前无装配入口（本文件 §1 限制 4）；WP-D2（装配入口子集 + BOM，**不含** DOF 求解器）与 WP-I3 均无提交 |
| S6 | **桌面壳 / 安装包 / 前端交付** | `packaged_app_runs_offline` 绿（有安装包 + 离线可用） | WP-I5 | 该判据绿后，WP-X2 重写能力声明时把"交付方式"写成可下载安装包 | **未解禁** — 仓库只有 `apps/**` 前端与 HTTP/MCP 服务，无安装包、无离线交付；WP-I5 属档 3、无提交 |
| S7 | **标准件 / 型材库** | `standard_parts_catalog_50` 绿（≥50 件可装配） | WP-I6（前置 WP-D2） | 该判据绿后，WP-X2 重写能力声明时加入标准件库 | **未解禁** — 无标准件库（WP-I6 计划新建 crate）；"可装配"还依赖 WP-D2 的 mate 约束，两者均无提交 |
| S8 | **多特征布尔链 0.03% 偏差** | 多特征链独立 STL 积分对照 ≤0.005%（与 WP-K11 的 N 元布尔、WP-K9 的容差体系同批验收） | WP-K11 + WP-K9 | 该判据绿后，WP-X2 重写能力声明时删去 0.03% 偏差提示 | **未解禁** — 0.03% 级偏差是本轮承认的现状（V3 §2.3 排除项）；WP-K11 与 WP-K9 均无提交，≤0.005% 无实测证据 |

**说明**：

1. 以上 8 条是**本轮对外声明的临时排除**，不是"永远不做"：V3 §0 已定"全量纳入、只分档不删项"，档 3（WP-K8/K9、WP-I3、WP-I5、WP-I7、WP-I8、WP-I9、WP-D6）只决定先后，不决定做不做；
2. 每条都**必须有 WP 编号**，没有 WP 的排除项 = 台账缺陷，Lead 必须补；本表 8 行的 WP 编号已对照 V3 §4 的 46 个 WP 做机器核对（命令与输出见 `docs/evidence/waves/WP0.4/REPORT.md` §2 判据 2/3）；
3. 状态只允许四种取值（未解禁+原因 / 进行中+证据 / 已解禁+报告 / 已验证不可行+证据），写"暂不支持"却不写原因视为**未收口**（验收口径：V3 §9 第 4 条）。

---

## 3. 不属于"排除"、而是"缺陷"的条目（不要混进 §2）

以下不是能力缺失，是**已查出的错误行为**，必须修好或改成显式拒绝，**不许**写进能力声明当挡箭牌：

| 类别 | 例子 | 负责 WP |
|---|---|---|
| S 静默错误 | 圆角 R6 静默降级成 R0.49；凹边圆角 dV=0；`thread="M8"` 给光孔；失败后旧快照仍可导出 | WP-S1/S2/S6 |
| A 算法错误 | 拔模角只有标称的 70.7%（√2）；布尔后凸性标签错 6/12 | WP-S5/S3 |
| R 崩溃/超时 | OCCT 在真实零件上 83–177 s 后 0 快照；50 孔 99 s | WP-K3/K4/K11 |
| D 契约不实 | OCCT 路径 AP214 却按 AP242 宣传；STEP 产品名错误 | WP0.3/S12 |

> **状态核对（WP0.4，`0f8e5cc`）**：本节 4 类的 WP 编号（WP-S1/S2/S5/S3/S6、WP-K3/K4/K11、WP0.3、WP-S12）均已对照 V3 §4 的 46 个 WP 确认存在；
> 截至复核时点**没有任何一条已解禁**（46 个 WP 均未开工，Phase 16 交接明示），故本节保持"open"，不并入 §2 能力声明当挡箭牌。

---

## 4. 状态更新协议（给代理）

1. 完成某 WP 后，在该 WP 的 `REPORT.md` §4 写明"更新了 CAPABILITY_SCOPE 的哪几行"。
2. 只有**判据绿了**才能把状态改成"已解禁"；只改了代码没验证 → 保持"进行中"。
3. 若判定"已验证不可行"（例如某个 OCCT 能力在本项目条件下确实做不到），必须：
   - 附可复跑的证据（命令 + 输出）；
   - 给出替代方案（用户怎么做才能绕过）；
   - 由 Lead 复核后才允许写"已验证不可行"。
4. Lead 在每波收尾时核对：台账行数（8）不变、每行都有 WP、没有"未解禁"却已对外宣传的行。
5. **四列校验**：新增/改动台账行必须同时满足"四列齐全 + WP 编号在 V3 §4 存在 + 状态带原因"，否则视为未收口；
   核对方法与输出见 `docs/evidence/waves/WP0.4/REPORT.md` §2（可复跑，不需要 cargo）。

---

*本文件由 Phase 15A Lead 在 `f41ff8b` 建立，供 Phase 16 全体代理维护；WP0.4 在 `0f8e5cc` 上按 V3 §2.3/§4 收口解禁台账（四列齐全 + 8 行 + WP 编号机器核对）。*
