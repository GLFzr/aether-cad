---
name: aether-cad-spec-modeling
description: >-
  Enforce spec-driven CAD modeling, multi-stage verification, VLM/CATIA visual inspection,
  and honest deliverables using AETHER-CAD MCP tools and automated audits. Use whenever
  converting an engineering specification, manual, or BOM into .aether/Rust/STEP CAD parts
  or assemblies, exporting STEP AP242 / DXF / SVG manufacturing bundles, or auditing models
  for CATIA/Fluent/compliance readiness.
---

# AETHER-CAD 规范驱动 MCP 建模与门禁工作流

当根据设计手册、赛事规则、BOM 或接口清单开展 CAD 建模与出图时，必须按本技能固化的“契约先行 → 单件 MCP/VLM 闭环 → 五维物理装配核验 → 真软件可视化抽检”执行，**严禁仅凭 `hard_clashes == 0` 宣称总装合格**。

## 为什么必须固化本流程（FSEC 128S1P 首轮踩坑复盘）

1. **只测硬干涉 = 放行悬空与错装**：BVH 穿透 `hard_clashes=0` 无法发现悬空件（TSAL/HVD/MSD/BMS 从机）、上下装反的冷板翅片、比开孔还小的风扇、互不连通的铜排与线束。
2. **局部建模再旋转平移 = 坐标系翻车**：绕局部中心构型后平移旋转，极易把风道堵死、把 O 型圈槽露到箱外、或让底板裙边伸到 `Z=0` 主基准以下。
3. **全程不看渲染图 = 低级失真滞后暴露**：`BOX-LID-01` 退化成三角面在 CATIA 呈现破碎网格、汇流排错位短接同芯正负极耳且漏接末两芯、工程图视图出界裁剪，看一眼图即可秒杀，不看图就会全量漏过。
4. **单件与总装工具断层**：`crates/aether-mcp` 当前 29 个工具仅维护**单一工作区实体**，直接跳去写几千行过程式装配代码会丢失 MCP 闭环校验。

---

## 一、诚实工具边界与接口路由（先选路再动手）

| 层面 | 当前真实能力与入口 | 本技能强制约束 |
|---|---|---|
| **单件参数化 + 渲染 + DFM + 导出** | `aether-app --mcp-stdio`（`crates/aether-mcp`，29 工具） | **所有核心自制单件必须先走完 MCP 闭环**（构型→健康→多视图 VLM→真轴剖面→质量→Bundle 回读），再进入装配 |
| **多体装配 / 批量 BOM / 联合 STEP** | 当前需由 `aether-app` 装配模块（或后续 W10 CLI/MCP 扩展）编排 | 装配后**必须执行** [audit_spec_cad.py](./scripts/audit_spec_cad.py) 与五维物理核验，弥补单件 MCP 盲区 |
| **WebUI / CLI 双通道** | `--serve 7878 --ui`；W10 计划见 [CLI_PLAN.md](../../../docs/CLI_PLAN.md) | 遵守六状态诚实口径（`live/degraded/refused/library-only/absent/unknown`） |
| **真软件互操作抽检** | 桌面安装 CATIA V5 等目标软件 | 交互式桌面核验（多视角 + 隐盖剖切 + `.rpt` 导入率核查），不可只在无界面 Session 0 猜测 |

> 完整 29 工具清单、`~/.gemini/config/mcp_config.json` 接入模板及 MCP 后续装配扩展规格见 [mcp-tool-playbook.md](./references/mcp-tool-playbook.md)。

---

## 二、六阶段规范驱动工作流（M 必须遵守）

### Stage 0 · 规范机器化与边界体检（Spec Contract）
1. 逐条提取需求手册中的 **M（必须）/ S（推荐）/ O（可选）** 条款，固化为工程契约清单 `spec_contract.json`（参见 [spec-to-contract-checklist.md](./references/spec-to-contract-checklist.md)）。
2. 先核对能力边界（对照 [CAPABILITY_SCOPE.md](../../../docs/CAPABILITY_SCOPE.md)）：对超出当前内核/STEP 能力项（如原生 `.CATPart` 历史树、Fluent 共节点网格、沿面爬电测地线）**在开工前即明确声明 `not_covered`**，禁止用简化模型冒充达标。

### Stage 1 · 骨架、主基准与公差链冻结（Skeleton First）
1. 建立统一全局主基准（如底面 `Z=0`、左侧 `Y=0`、后端 `X=0`），冻结公差累加链与最小装配余量（必须满足 `FIT >= tol_chain`，不允许 `FIT=0` 硬塞）。
2. 禁止“先定箱体外廓再塞模组”；先算清模组/通道/风道/高压区边界并同步参数台账。

### Stage 2 · 单件逐件 MCP + VLM 闭环（Part-by-Part MCP Gate）
每新建或修改一个核心零件（尤其壳体、端板、汇流排、冷板翅片、接插件、支架），必须按顺序过以下关：
1. **基准原位建模**：按世界朝向与安装基准建立特征，禁止建在负半轴再凭记忆翻转。
2. **`aether_audit_geometry_health`**：核查水密、无退化边/碎片、圆角半径未被静默缩小。
3. **`aether_render_multiview_vlm_sheet` + 读图**：视觉确认孔位、特征面、法向朝向（如翅片齿必须朝风道、基板必须贴冷板！）。
4. **`aether_render_section_cut`**：沿**垂直于关键几何特征的轴**剖切（例：测密封槽深 4.0 需沿 X/Y 剖切槽断面，禁止仅沿 Z 水平切！），核对壁厚/槽深/穿孔贯穿。
5. **`aether_mass_properties`**：核对材料真实密度与单件几何质量（偏差 >3% 须说明）。
6. **`aether_export_manufacturing_bundle` + `aether_import_step` 回读**：关键密封/配合件必须维持 **`MANIFOLD_SOLID_BREP`**（禁止静默降级为 `FACETED_BREP`）；单件体积可控（如螺纹紧固件禁止 `> 2 MB` 吃爆 40 MB 总预算）；检查 2D SVG `viewBox` 无越界裁剪。

### Stage 3 · 子装配 → 总装“五维物理核验”（5D Physical Gate）
在 `CFG_Design`（自由态）、`CFG_Assembly`（装配态）、`CFG_Service`（检修抽拔态）BVH 0 硬干涉之外，**必须**额外通过以下 4 维核验（详见 [spec-to-contract-checklist.md](./references/spec-to-contract-checklist.md)）：
1. **防悬空与紧固配对（Anti-Float）**：包内任意零件必须与安装基体接触（间隙 $\le 0.05\text{ mm}$）或有紧固件/支架贯穿；车架外置件（如驾驶舱 TSAL）不得裸飘混入电池包外廓。
2. **电气连通与拓扑（Circuit & HV Gate）**：模组串联汇流排必须**逐节贯通且不短路同一电芯正负极**；高压铜排必须实际接入 AIR/熔断器/电流传感器穿孔/MSD 端子且满足电气间隙（≥12 mm）与爬电校验。
3. **热流道与密封闭合（Flow & Seal Gate）**：进风口→翅片间隙→冷却区→出风口形成无遮挡连续流道；箱壁禁止未封堵工艺孔；面板接插件 O 型圈槽必须落于端板板厚密封段内。
4. **命名、层级与仿真接口**：禁用布尔中间名（`*_Sub*`/`*_Union*`）和自动编号作 STEP `PRODUCT`；同层级统一 LOD；Fluent 导出件保留必需的 `cell/pos/neg` 三分体与汇流排贴合接触。

### Stage 4 · 全视角多图与真软件抽检（Visual & CATIA Inspection）
1. 导出前/导出后执行机器门禁脚本：
   `python .agents/skills/aether-cad-spec-modeling/scripts/audit_spec_cad.py --export-dir <dir> [--contract <contract.json>]`
2. 对照 [cad-visual-verification.md](./references/cad-visual-verification.md)，通过交互式桌面计划任务在 CATIA（或等价三维 CAD）中加载总装与关键子装配体，抓取**外部 7 视角 + 隐盖/隐侧板内部剖切视角 + 关键子装配特写**并逐张 `read_file` 审图。

### Stage 5 · 门禁、测试与诚实交接
- 测试断言禁止使用宽松下界（如 `>= 770` 代替 `== 777`），禁止放行未核验项为 PASS。
- 工作日志与交接文档中按事实区分 `PASS` / `FAIL(P0/P1/P2)` / `not_covered`，并附可复现命令与截图证据路径。

---

## 三、十条建模铁律（违反一条即退回）

1. **基准一体**：所有自制零件对齐全局主基准（如 `X=0/Y=0/Z=0`），禁止越出基准负向边界破坏平放支承面（如 `-25 mm` 悬垂底裙边）。
2. **零干涉 ≠ 已装配**：每个独立零件都必须“有着落、能传力、有紧固”，严禁无支架悬空盒与断头飘线。
3. **方向实体化验证**：有工作方向的零件（翅片、单向阀、接插件插口、极耳折弯）必须做“端口法向 + 渲染图”双重验证。
4. **串联电路零短路/零断路**：电芯排布与汇流排跨接必须逐串编号校验导通矩阵，不得凭偶数循环省略端头电芯。
5. **开孔必有源、孔件必同心**：箱壁每一处开孔必须与 BOM 器件（及封堵/密封件）1:1 绑定且中心对齐、外框小于安装法兰而非大于器件本身。
6. **精确 B-Rep 底线**：密封面、配合面、加工基准面严禁接受 `FACETED_BREP`；螺纹紧固件需控制多面体网格规模，避免挤占总装轻量化额度。
7. **件号即 PRODUCT 名**：STEP `PRODUCT` 名严格采用 BOM 件号（禁用 `SubPocket` / `UnionB2` / `PartNNN` / `Symmetry of`）。
8. **工程图不出框、剖面带尺寸**：三视图 SVG 必须自适应缩放至 `viewBox` 安全边距内；剖面必须选在能展示目标深度/厚度的垂直截面并带核心尺寸公差。
9. **仿真包单独保真**：输出给 Fluent/FEA 的几何（如 `THM-MOD-LOD100`）不得擅自删减传热/导电关键接触实体。
10. **如实标注日期与未覆盖项**：STEP `FILE_NAME` 使用实际生成时间，能力边界与待确认硬件输入写入 `not_covered` 台账。

## 参考资料
- [mcp-tool-playbook.md](./references/mcp-tool-playbook.md) — `aether-mcp` 29 工具使用手册、接入配置及装配 MCP 缺口路线
- [spec-to-contract-checklist.md](./references/spec-to-contract-checklist.md) — 需求手册转 `spec_contract.json` 模板与五维审核清单
- [cad-visual-verification.md](./references/cad-visual-verification.md) — 多视角 VLM 与 CATIA V5 交互式桌面截图验收规范
- [audit_spec_cad.py](./scripts/audit_spec_cad.py) — 零依赖自动化规范审计脚本（STEP 命名/B-Rep/体量/NAUO/图纸出框/BOM 质量）
