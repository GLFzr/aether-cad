# 能力范围与解禁台账（CAPABILITY SCOPE）

> **这份文件回答两件事**：
> ① 现在对外**只敢声称**什么能力（写进 README 的措辞以此为准）；
> ② 每一条"暂不支持"**什么时候、靠哪个工作包**解禁（用户要求：范围先接受，但必须写清后续怎么优化掉）。
>
> **维护者**：每完成一个 WP，由该 WP 代理更新对应行状态；Lead 在波次收尾时复核。
> **基线**：`master @ f41ff8b`（Phase 15A 之后、Phase 16 之前）；台账由 WP0.4 在 `master @ 0f8e5cc` 上按 V3 §2.3/§4 复核并收口。**状态取值**：未解禁（必须附原因） / 进行中（必须附已开工 WP 与证据） / 已解禁（必须附判据绿与报告链接） / 已验证不可行（须附证据 + Lead 复核）。

---

## 1. 当前对外能力声明（Phase 16 收口版，README 用这段，改措辞前先改本文件）

**权威原文**（Phase 16 收口版；README 的「当前能力范围」小节按此措辞改写，两处口径必须一致）：

> AETHER-CAD 是**参数化单件建模 + 装配入口子集 + 可自校验多格式交付**的 CAD 内核与 AI 原生工作台：
> 产品默认构建走 OCCT（真 B-Rep 圆角/抽壳/布尔/NURBS），纯解析内核可作为库路径把无自由曲面棱柱/回转件的体积/质心/面积算到闭式解级；
> 支持 STEP/DXF/IGES 导入导出、2D 图纸、质量/惯量、标准件库、装配入口子集（mate + BOM + 干涉 + DOF/机构）、DFM、公差/GD&T/PMI、钣金单直折弯、TNP 持久 ID、NURBS 控制网输入、全局容差体系，以及标准渐开线齿轮/螺旋扫掠/真螺旋牙螺纹几何（齿轮与螺纹的限定见 §2 S3）；
> B-Rep 网格 FEA 为**库级**能力（无产品通道）。它不是大装配、Class-A 自由曲面或接触/塑性/屈曲/模态 FEA 工具，交付前仍需人工核验。

**补充口径**（只许细化上一段，不许扩大）：

> 三种构建语义（D-032）：**产品默认** = `aether-app` 默认 features 含 `occt`（shipped product）；**analytic** = `--no-default-features` 纯解析库路径；**occt crate 套件** = `--features occt`。
> Gate-S 硬门以**产品默认构建**的 S 类 lie 为准（D-034/D-046），解析模式残余逐条披露、不得声称清零（见 `docs/PHASE16_REPORT.md`）。
> 部分成功必须带 `degraded`/warning（契约 D15）；构造/布尔/导出共用同一最小实体体积阈值（§1.1b）；任何"无法建成真 B-Rep"的交付必须显式写 `FACETED_BREP`，不得冒充实 B-Rep。

**5 条限制（Phase 16 收口版；本文件为唯一权威来源）**：

1. **解析模式的残余**：analytic（库级非默认路径）仍有 Gate-S S 类残余；产品默认构建按真实覆盖结算，两组数字分别写进 `docs/PHASE16_REPORT.md`，不得混用。
2. **产品接线缺口**：R02/R03 请求级预算端到端、M16 装配/机构产品入口、M17 OCCT-owned 句柄六只读通道（契约 D9/D10 单向桥）、S09 部分可行圆角产品级 warning 仍有未接线部分——按"库级可用 / 产品未接线"如实区分，见 §2 台账与 PHASE16_REPORT §5。
3. **性能**：同轴多孔与长特征链已达标；圆盘多孔族仍超目标（失败用例保留在 WP-K11 报告，不隐藏）。
4. **估计器与工业件**：圆角最大安全半径是 bbox/跨度代理而非严格 rolling-ball 证明；轴承按包络件交付，无焊缝/结构分析。
5. **能力边界**：不做大装配、Class-A 自由曲面（SSI/通用修剪/偏置）、接触/塑性/屈曲/模态/动力 FEA；钣金只支持单直折弯展开；B-Rep 网格 FEA 仅库级；NURBS 周期节点/裁剪面/多片拼接不在本轮范围。

### 1.1 当前实测数字（自动生成，禁止手改）

> 本小节由 `tools/docs_gate/gen.py` 从仓库内**已提交的实测台账/JSON** 自动生成，由 `tools/docs_gate/check.py` 校验（验收命令：`python tools/docs_gate/check.py` 必须 PASS）。
> **不要手改这里的数字**：实测变了 → 重跑门禁并更新证据台账 → 重跑生成器。**会漂移的已知数字**在块外出现即判 FAIL（`tools/docs_gate/outside_numbers.json`）；其余块外数字目前仅人工复核，不得当作"已自动核实"。
> **数据源（单一来源，不混用）**：测试数 = `docs/evidence/docs_gate/test_counts.json`（Lead 每波更新）；Gate-S = 修复前 `report_baseline.json`/`report_full.json`（v1）与冻结后的 `report_baseline_v2.json`/`report_full_v2.json`（v2；见 `docs/evidence/gate_s/FREEZE.md`）。两组分开标注，不把 v1 的 lie 数当"当前验收基线"。

<!-- AUTO:test-counts -->
**测试数量（自动生成，禁止手改；单一数据源 `docs/evidence/docs_gate/test_counts.json`，由 Lead 每波门禁更新）**

- 默认构建 **819** / OCCT 构建 **471**
- 来源：`Lead gate W8 --list (ALL_GATES=1) @ 87c5c7c; final master adds 1 occt-gated test (WP-K9 round-2 occt_refuses_to_sew_single_face_closed_bodies, green in its report) => default 819 / occt 471 / analytic 644`；更新于 `2026-12-07T23:15:00+08:00`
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
| S1 | **NURBS / 自由曲面**、NURBS-NURBS 求交 | `nurbs_patch_volume_matches_reference` 绿 + `tolerance_propagates_through_boolean` 绿 + Gate-S 有 ≥3 条 NURBS 用例 PASS | WP-K8 + WP-K9 | 两条判据都绿后，WP-X2 重写 README 能力声明时删去"不是 NURBS 曲面工具"里的 NURBS 一项 | **进行中（判据已绿，Gate-S 语料未安装）** — 两条判据均已绿并合并（WP-K8：平面片 rel 2e-16、精确有理球 rel 1.3e-13、NURBS 布尔透镜 rel 1.6e-9；WP-K9：`tolerance_propagates_through_boolean` 通过，`NURBS` 面走同一默认容差规则）；**但 Gate-S 侧要求的 ≥3 条 NURBS 用例未安装**——K8 草案 5 条需新的 NURBS 提取/体积断言、K9 草案需 `snapshot_tolerances` 断言，二者均未进冻结仪器（`FREEZE_v4.md` §3 已披露），因此本条**不标已解禁**。已知边界：SSI/通用修剪/偏置/Class-A/周期节点/多片拼接不在范围 |
| S2 | **钣金**（折弯 / K 因子 / 展开图） | `sheetmetal_unfold_matches_closed_form` 绿 + 展开图 DXF 含 DIMENSION（`dxf_has_dimension_and_text` 绿） | WP-I7（前置 WP-K7、WP-D4） | 两项都绿后，WP-X2 重写能力声明时加入钣金 | **已解禁（限定范围）** — 两项判据均绿（WP-I7 展开闭式 130.246459731494951 与独立闭式一致；WP-D4 DXF 尺寸/文字断言通过）。**措辞限定**：仅「单直折弯 + 展开长度/K 因子 + 展开图 DXF（CUT_OUTER）」，且当前只经 **assembly crate 的库 API** 提供（DSL/HTTP 产品通道未接线，WP-I7 报告 not_covered）；多折弯连续链、变半径、回弹、角部让位不在范围 |
| S3 | **齿轮 / 螺纹 / 螺旋**真几何 | `involute_gear_volume_matches_closed_form` 绿，相对误差 ≤1e-6，且几何为真曲面（非折面近似） | WP-I8（前置 WP-K8 曲面内核） | 该判据绿后，WP-X2 重写能力声明时加入齿轮/螺纹 | **已解禁（限定：标准渐开线齿轮）** — WP-I8 判据 `involute_gear_volume_matches_closed_form` 实测 rel **8.8e-7**（m=2 z=20 b=10，独立 Gauss-Legendre+Green 定理 oracle）与 8.4e-7（带孔），STEP 含 `B_SPLINE_CURVE_WITH_KNOTS`/`CIRCLE`/`LINE`、**无 `FACETED_BREP`**（真曲面非折面）；螺旋真扫掠体体积 rel 2.7e-7。**限定措辞**：螺纹为真螺旋牙几何但**体积口径 `not_covered`**（端部相位未与 ISO 端部对齐，rel 8.5e-3）；**变位齿轮体积口径 `not_covered`**（OCCT 非自适应 GProp 对多跨度 B-Spline 修剪面欠积分）；斜齿/内齿/齿条/齿根 trochoid/修形不在范围。`thread="M8"` 不再走光孔（WP-S6 显式拒绝 → WP-I8 真几何） |
| S4 | **B-Rep 网格 FEA** | `tet_mesh_converges_on_cantilever` 绿 + 与解析算例交叉验证 ≤2% | WP-I9（前置 WP-K9 容差体系） | 两项都绿后，WP-X2 重写能力声明时加入 FEA | **已解禁（库级）** — 判据绿：4 个嵌套网格挠度 0.187460→0.190411 mm 单调收敛，最细级对 Euler-Bernoulli 闭式解误差 3.41e-4（远优于 ≤2%），网格体积守恒最差 4.7e-14；WP-K9 容差体系已合并。**措辞限定**：`aether-fea` 为库级能力、无 HTTP/MCP 产品通道（D-044），且仅线性小变形静力 |
| S5 | **装配树 / DOF / 机构运动学** | `dof_solver_converges_3parts` 绿 + 3 件以上装配 DOF 诊断有报告 | WP-I3（前置 WP-D2 装配入口） | 该判据绿后，WP-X2 重写能力声明时加入装配/机构 | **已解禁（crate 层）** — `dof_solver_converges_3parts` 与 3+ 件 DOF 诊断（WP-I3 报告）均绿；独立审查通过。**披露**：M16 产品 HTTP/MCP 接线仍为旧硬编码运动学（库级可用、产品入口未接线，见 §1 限制 2） |
| S6 | **桌面壳 / 安装包 / 前端交付** | `packaged_app_runs_offline` 绿（有安装包 + 离线可用） | WP-I5 | 该判据绿后，WP-X2 重写能力声明时把"交付方式"写成可下载安装包 | **已解禁（离线自包含交付）** — `packaged_app_runs_offline` 绿：Workbench UI bundle 以 `include_bytes!` 嵌入 `aether-app`，带 sha256 完整性清单，`env -i PATH=''` 下离线验证通过。**措辞限定**：不是系统级安装包（MSI/dmg），是"单二进制 + 嵌入前端资源的离线交付" |
| S7 | **标准件 / 型材库** | `standard_parts_catalog_50` 绿（≥50 件可装配） | WP-I6（前置 WP-D2） | 该判据绿后，WP-X2 重写能力声明时加入标准件库 | **已解禁** — `standard_parts_catalog_50` 绿（63 件标准件目录、闭式偏差最差 4.012e-15），装配入口（WP-D2）已合并；独立审查通过 |
| S8 | **多特征布尔链 0.03% 偏差** | 多特征链独立 STL 积分对照 ≤0.005%（与 WP-K11 的 N 元布尔、WP-K9 的容差体系同批验收） | WP-K11 + WP-K9 | 该判据绿后，WP-X2 重写能力声明时删去 0.03% 偏差提示 | **未解禁** — WP-K11 已把同轴多孔/长特征链性能与 N 元布尔交付、WP-K9 容差体系已合并，但"多特征链独立 STL 积分对照 ≤0.005%"**没有实测证据**（0.03% 级偏差仍在，见 WP-K11/WP-S8 报告），不得声称解禁 |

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

> **Phase 16 收口核对**：本节 4 类缺陷的负责 WP 均已交付并经独立无记忆审查；逐条的修复/残余状态由各 WP 的 `REPORT.md §4`（fixed / resolved / not_covered）与 Gate-S 最终报告共同核对，汇总见 `docs/PHASE16_REPORT.md`。凡仍未关闭的（如解析模式残余 S 类、M20 圆盘多孔族、M17 六通道、S09 产品级自愈）一律列在 PHASE16_REPORT §5 not_covered，**不并入 §2 能力声明当挡箭牌**。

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
