# 独立能力审计（无历史记忆）

> **审计员**：独立第三方。无本仓库历史记忆、不认识作者；先读代码只为**设计实验**，所有结论只采信我亲手执行的命令与原始输出。
> **对象**：`G:\newcad`（Rust 工作区，10 个 crate + 1 个 React/Vite 前端），HEAD `bbaba898d223c71d1a7bdf22baca90dcc2c9de0b`。
> **日期**：2026-12-05。
> **产物位置**：本文件为唯一交付物。我的临时探针与导出件在 `G:/newcad/target/audit-a/`（`target` 不属产品源码）：`harness.py`、`battery.py`、`housing.py`、`bool_edge.py`、`bool2.py` 及 `out_*/b_*/u_*/z_*` 导出件。
> **声明**：没有修改任何产品代码；`git status` 仅有本目录与本报告（未提交）。

---

## 0. 总评

1. **它不是工业 CAD 软件，而是一个"解析 B-Rep 参数化建模内核 + 一套现代 HTTP/MCP 外壳 + 三个写死的演示总装"的研究型原型**。单件的直孔/凸台/回转体/阵列能算到闭式解级精度（我复核到 1e-9 相对量级），解析内核拥有的几何其 STEP 也确实是 AP242 解析 B-Rep（OCCT 结果体则退成 AP214 + Open CASCADE 默认元数据）；但一旦进入**圆角/抽壳/装配/工程图/导入**，能力边界立刻暴露，且多处"看起来成功、实际是错件"。
2. **两种构建的能力不重叠，且互斥**：默认构建有 2D 出图（HLR）与 IGES 通道，但圆角/倒角/抽壳是近似、圆角件 STEP 是**面片体**；`--features occt` 有真滚动球圆角与真解析 STEP，但**所有 HLR 出图与 IGES 直接 501 禁用**，且 OCCT 失败时会**静默回退**到解析近似。**没有任何一个构建能同时给出"真 B-Rep 圆角 + 工程图"。**
3. **判定**：作为"工业 CAD 产品" **TRL 3**（概念在实验环境验证）；作为"解析几何内核/库" **TRL 4–5**；作为"带 API 的原型系统" TRL 4。置信度 **0.85**（几何量值类结论置信度高，因均有一阶不变量交叉复核；"外部 CAD 能否消费其 STEP"未验证）。
4. **类比**：几何覆盖度 ≈ 1980 年代中期实体建模内核研究原型（CSG + 解析曲面 + 隐藏线），软件工程与接口 ≈ 2020 年代水准；离"OpenSCAD 级脚本建模"的通用性还差扫掠/放样/变换的通用输入，比开源方案多了可用的 AP242 解析 STEP 导出，但缺 FreeCAD 级的装配/工程图/STEP 导入。仓库旧审计的 **C−（原型级）** 判断在本次独立复测下**仍然成立**。

---

## 1. 审计方法与可复现命令

### 1.1 两种构建（冷构建实测）

| 构建 | 命令 | 冷构建耗时 | 产物 | 依赖条件 |
|---|---|---|---|---|
| **默认（解析内核）** | `cargo build -j 1 -p aether-app` | **3m18s**（exit 0） | `target/audit-a/aether-app-analytic.exe` | `cargo tree -p aether-app \| grep -c cadrum` = **0**（不链接 OCCT） |
| **OCCT** | `cargo build -j 1 -p aether-app --features occt`（需 `OCCT_ROOT=...occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`） | **4m19s**（exit 0，含 cadrum 0.9.2 编译） | `target/audit-a/aether-app-occt.exe` | `cargo tree ... --features occt` → `cadrum v0.9.2`；`cadrum = "=0.9.2"`（crates.io 精确 pin） |

两次构建均 `-j 1`，`CARGO_TARGET_DIR=G:/newcad/target/audit-a`，互不覆盖（先复制再改 feature 重建）。

### 1.2 我实际使用的"产品真实入口"（无私有内核调用）

1. **HTTP 服务**：`aether-app --serve <port>`。`server.rs` 的全部路由只有 6 条：
   `GET /api/health`、`POST /api/evaluate`（body `{"source_code": "...", "include_mesh": bool}`）、`GET /api/snapshot/<i>/binary`、`POST /api/export/<kind>`（实测可用 kind：`stp`、`step`、`igs`、`iges`、`hlr_svg`、`hlr_dxf`、`dxf`、`stl`）、`POST /api/mcp`、`GET/POST/DELETE /api/anchors`。
2. **MCP stdio**：`aether-app --mcp-stdio`，`tools/list` = **24 个工具**（实测回包，见附录 B.9）。
3. **CLI 演示总装**：`--build-chassis` / `--build-turbofan` / `--build-porsche911`。
4. **DSL 模型**：`docs/challenge_exam/models/*.aether`（14 个；含 GBX-45 减速机箱体/端盖/轴、6 个 probe）。
5. 前端 `apps/workbench-ui`（React 19 + three.js；`tsc --noEmit` exit 0、vitest 58 tests 全绿）。

### 1.3 我用来"验伪"的独立不变量（每个"成功"都要过其中至少一条）

| 不变量 | 做法 | 为什么能证伪 |
|---|---|---|
| 闭式体积/面积/质心 | 解析公式（箱、圆柱、圆环、组合体） | 体积是最难"蒙对"的量；差 >1e-6 即代表几何错 |
| 导出网格体积 | ASCII STL 三角面片按散度定理算有符号体积 `Σ v0·(v1×v2)/6` | 导出件与内报告不一致 = 交付物说谎 |
| 网格封闭性 | 边去重计数：边界边(=1) / 非流形边(>2) / 欧拉示性数 `V−E+F` | 判断 STL 是否可打印/可 CAE；欧拉数可独立证伪拓扑 |
| 面型计数 | 从 snapshot `faces[].surface_kind` 与 STEP 实体计数（`CYLINDRICAL_SURFACE`/`SPHERICAL_SURFACE`/`TOROIDAL_SURFACE`/`B_SPLINE_SURFACE_WITH_KNOTS`/`MANIFOLD_SOLID_BREP`/`FACETED_BREP`） | 判断"解析曲面"还是"面片近似" |
| 解析真值 | 滚动球圆角 = 内箱⊕球（Steiner 公式）：`V=(a-2r)(b-2r)(c-2r)+2r·Σ内面+r²πΣ内边+4/3πr³` | 只有真滚动球能同时满足体积与面积 |
| 凸性/拓扑标签 | 边 `convexity` + `dihedral_angle_deg` 对照几何常识 | 标签错 = 选择器/DFM 必错 |
| 缩放律/线性 | FEA：力×2→位移×2、E÷2→位移×2；阵列 12/24/48 孔体积闭式解 | 判断"真算"还是"占位" |
| 逐位一致性 | 同一 DSL 在两种构建下的 volume/area/STEP 字节完全相同 ⇒ 某一后端根本没跑 | 判定静默回退 |
| 负向对照 | 非法输入（R40 圆角、不相交布尔、重复实体）必须报错或给出可诊断状态 | 判定"看起来成功其实错了" |

### 1.4 标注口径

- **[默认]**：`cargo build -p aether-app`。**[occt]**：`--features occt`。**[两者相同]**：两构建结果逐位一致（含 STEP 字节）。
- "成功"一律附量值复核；"失败"一律附**原始错误字符串**。

---

## 2. 能力矩阵

### 2.1 几何表达力

| 能力 | 默认 | occt | 实测证据（第 3 节编号） | 工业对比（SolidWorks/NX/CATIA/Creo/Fusion） |
|---|---|---|---|---|
| 箱/圆柱/棱柱拉伸 | **精确** | 相同（图元走解析） | E1：盒 100×80×50 → vol 400000.000000、area 34000.000、质心 (50,40,25)，全部闭式解级 | 等价 |
| 任意平面法向拉伸（非正交） | **可用** | 相同 | E1b：housing 的 6 条斜筋用 `normal=[0,-0.866,0.5]` 等放置，29 步成功；倾斜油孔 axis 非轴向成功 | 等价 |
| 圆柱（解析面） | **精确体积**，但拓扑脏 | 相同 | E2：vol = 196349.540849（π·625·100 精确）；但 `edges=80`（应为 2 个圆边），面 3（1 Cylinder+2 Plane） | 拓扑必须干净；这里 B-Rep 边是 tessellation 边，选择器/倒角会踩坑 |
| 布尔（交/并/差，正常相交） | **精确** | **相同**（两操作数均为解析体时解析优先、不切 OCCT；上游若是 OCCT 结果体则转 OCCT） | E3：通孔 vol 377380.532894（精确）；8 孔阵列 388690.2664、6 孔线性 384920.3553（精确）；counterbore 394188.0536（精确） | 等价（小特征） |
| 布尔：不相交 intersect / 相同体 subtract | **静默返回 0 体积空"实体"** | **显式 Err** | E4：默认 vol=0、faces=0、`watertight=false`、STL 37 B（仅头）；occt 报 `boolean produced no solid ... the tool consumed the base` | 必须报"空结果"错误 |
| 布尔：重复实体 union / 相切并 | 正确 | 与默认相同 | E4b：union(a,a)=64000（不翻倍）；相切并=72000（精确）；相切减=不变量 | 等价 |
| 回转体 | **精确** | 相同（解析专属） | E5：`revolve(10..30, h40)` vol 100530.9649 = π(900−100)·40；STEP 精确 2 CYLINDRICAL + 2 PLANE | 等价（仅绕轴矩形/多边形，无任意草图轴） |
| 扫掠 | **玩具级**：路径写死 3 点 | 相同 | E6：DSL 只收 width/height/length/bend_offset；传 `path=[...]` → `Expected a scalar expression, found a 3-vector`；直线段 vol 7680 精确；STEP 变 `FACETED_BREP`(20 PLANE) | 真实扫掠要任意 3D 路径 + 扭转/引导线 |
| 放样 | **玩具级**：截面写死 | 相同 | E7：无 sections 入参（传 `sections=` 报同上类型错）；内部固定生成 3 个矩形环；vol 报 117280.0 但导出 STL 体积 **122800.0（+4.70%）** | 真实放样要任意多截面 + 引导线 |
| 解析曲面 vs NURBS | 面 kind 标为 `NurbsFreeform`，但只有部分特征能导出成真 B-spline | 同 | E7/E8：loft 面 kind=`NurbsFreeform`，STEP 有 4 个 `B_SPLINE_SURFACE_WITH_KNOTS`（这点是真的）；但 sweep 的 4 个 `NurbsFreeform` 面 STEP 落成 20 个 PLANE | 曲面精度/可交换性远不足 |
| 多实体/多零件（单模型内） | 只能通过布尔把不相交实体塞进一个 handle | 同 | E4b：并两个不相交体 → 单一 solid、`watertight=true`、Euler=4（2 个分量）；**无"体"概念、无多 body 管理** | 多实体零件是基础能力 |

### 2.2 特征建模

| 能力 | 默认 | occt | 实测证据 | 工业对比 |
|---|---|---|---|---|
| 圆角 | **16 段折线近似（非滚动球）**；体积 −0.567%；STEP 面片体 | **真滚动球**（12 圆柱 + 8 球面）；体积与 Steiner 公式差 5e-8 | E9：默认 vol 390953.735 / 真值 393181.662（−2227.93，−0.567%）；occt 393181.662；默认 18 面（无球面）→ 面片 STEP 229,297 B；occt 26 面 → 解析 STEP 63,991 B | 工业圆角必须滚动球；这里默认构建系统性偏瘦 0.57% |
| 圆角：圆柱边缘（盘缘） | 12 个圆柱面拼的"折面环" | **仍回退到默认结果（逐位相同）** | E10：两构建 vol 均 312672.927746、area 均 28170.912、faces 均 30(18 Plane+12 Cylinder)、STEP 均 FACETED 1,296 planes /585,250 B ⇒ occt 失败后静默回退 | 盘缘圆角是极常见特征（法兰/轴肩） |
| 倒角 | **几何精确**（18 面，角落三角面数学上不需要） | **多出 8 个角面，体积 −5.33 mm³** | E11：默认 vol 398208.0000（与我用容斥原理算的精确解逐位一致）；occt 398202.6667（8 个 3.5 mm² 角面，各多切 2/3 mm³） | 两者都可接受；默认反而更精确 |
| 抽壳（简单箱体开口） | **精确** | 精确 | E12：t=3 开口向上 → vol 73068.0000 = 400000−94·74·47；area 49792.0000 = 我手工求和；11 面；两构建 STEP 均 MANIFOLD |
| 抽壳（带通孔的桥接体） | 同上（解析结果） | **静默回退到解析结果** | E13：两构建 vol 都是 **83627.32639021559**、13 面、STEP 都是 FACETED(1212 PLANE) —— 逐位相同 ⇒ occt shell 失败回退 | 压铸/注塑件抽壳必带孔；用户拿不到真 B-Rep |
| 拔模 | **角度错 √2 倍** | 相同 | E14：命令 `draft=1.5`，顶面顶点 (0.7407,0.7407,40) → 实际壁角 **1.0607°**（=1.5/√2），体积 314696.579 | 模具拔模角差 41% 是模具报废级错误 |
| 圆周/矩形阵列 | 可用；**只支持"打孔"**；count 上限 32 静默截断 | 相同 | E15：8 孔/24 孔体积精确；48 → 实际只打 32 孔（`.clamp(1,32)`）；无"阵列任意特征" | 工业阵列要阵列特征/体，且要可编辑 |
| 镜像/平移/缩放 | 只有 mirror（并集）；**无 translate/rotate/scale** | 相同 | E16：`box |> translate(dx=40)` → `Unsupported AetherScript pipeline operation 'translate'`；housing 注释自认"DSL has no rotate/transform and no trig"，靠手算坐标放 6 条筋 | 无法做装配定位/任意特征复制 |
| 筋/凸台 | 只有矩形板式"rib" | 相同 | E17：`rib` = 长方体并集（+6000 mm³ 精确），不支持沿曲壁的筋 | 远不足 |

### 2.3 参数化 / 装配 / 工程图 / 导出 / 分析

| 能力 | 默认 | occt | 实测证据 | 工业对比 |
|---|---|---|---|---|
| `@param` 解析（分组/min/max/step/公差） | **真实** | 相同 | E18：`param d = 24.0mm ±0.02mm` → `tolerance_lower=-0.02, tolerance_upper=0.02, min=5, max=40, step=0.5, unit=Millimeter` | 元数据合格 |
| 参数范围/公差校验 | **不生效** | 相同 | E18：`max=200mm` 的 `w` 改成 900 → 静默接受（vol 3,577,380.5 = 精确）；无越界错误 | 工业系统会拦/警告 |
| 改参数重生 | **精确** | 相同 | E18：w=100→120，vol 从 377380.533→457380.533（=120·80·50−π·144·50 精确） | 等价 |
| 增量重算缓存 | **真实可用** | 相同 | E19：housing 首次 11.64 s（cache=0）→ 同源 0.81 s（cache=29）；改末尾 `drain_d` 1.36 s（cache=28）；改首段 `flange_r` 10.18 s（cache=0） | 商用内核是"改哪重算哪"且毫秒级；这里是秒级 |
| 设计表 / 多配置 / 参数扫描 | **不存在** | 相同 | E20：`grep -rn "design_table\|sweep_param" crates/` 零命中；24 个 MCP 工具与 6 个 HTTP 端点都没有该能力 | 标准 CAD 功能缺失 |
| 失败恢复（自愈） | **机制存在但未触发** | 相同（触发时也是回退解析） | E21：R40 圆角（半径>半壁厚）→ 无错误、无 `healing_warning`、vol 191313.377（−52.2%）、`watertight=true`、健康审计 0 issues；`aether_trigger_self_healing_loop` → "Applied 0 patch(es)" | 必须报错 |
| 装配建模（零件+配合+DOF） | **产品入口不存在** | 相同 | E22：DSL 无多零件/配合语法；24 工具里 `aether_assemble_kinematic_joint` 只能把**包围盒刚体**挂到 ground 上（"body_bbox"），`simulate_mechanism_motion` 只做曲柄滑块；三个 82 件演示是 **写死坐标的 Rust**，且**两构建输出逐字节完全相同** | 决定性缺失 |
| BOM | 仅演示生成的 manifest 里有（33 行） | 相同 | E23：`chassis_assembly_manifest.json` 有 `bom[33]`（part_number/name/qty）；用户模型无 BOM 入口 | 决定性缺失 |
| 干涉/间隙 | **无实体-实体距离/干涉工具** | 相同 | E24：唯一的"测量"是 `aether_measure_spatial_distance(point_a, point_b)` = 两点欧氏距离；碰撞只存在于写死的总装脚本与曲柄滑块 | 决定性缺失 |
| 2D 视图（HLR 3 视图） | **有，但只是线框** | **501 禁用** | E25：`hlr_svg` 3,177 B（盒）/112,495 B（housing，1007 条 line）；`hlr_dxf` AC1027、$INSUNITS=4(mm)、3 图层（可见/虚线/中心线）、`LINE` 24 条，**无 DIMENSION/TEXT/图块/标题栏**；occt → `501 {"error":"the analytical HLR SVG requires the analytic B-Rep..."}` | 不是可下厂的图 |
| 尺寸/标题栏/GD&T | **不存在** | 不存在 | 同上 + E26：DXF 实体统计里没有 `DIMENSION`/`TEXT`/`INSERT` | 缺失 |
| STEP 导出（几何） | 简单解析体：**真 MANIFOLD_SOLID_BREP**；圆角/扫掠/抽壳+孔：**FACETED_BREP** | **真 MANIFOLD**（含圆柱/球/环面） | E9/E12/E13/E27：盒 = 6 PLANE 精确；圆柱 = 1 CYLINDRICAL+2 PLANE+6 CIRCLE；圆角默认 514 PLANE 面片/occt 12 CYL+8 SPHERE；sweep=20 PLANE 面片 | 交付级差异 |
| STEP 导出（schema/元数据） | **AP242**（AETHER 自写器：`AETHER-CAD Industrial Exact B-Rep Export` / `Faceted B-Rep Export`，固定时间戳 2026-11-26） | **随句柄所有者分叉**：解析体→AP242；OCCT 结果体→**AP214 `AUTOMOTIVE_DESIGN` + Open CASCADE 默认头**（`FILE_NAME('Open CASCADE Shape Model','1979-01-01T00:00:00',('Author'),...)`） | E48：同一 `fillet_box` 模型，默认构建出 AP242/FACETED，occt 构建出 **AP214/AUTOMOTIVE_DESIGN** | 客户通常要求 AP242/AP214 固定口径；混合 schema 会让 PLM 导入规则失效 |
| STEP 导入 | **产品入口不存在** | 同 | E28：6 个 HTTP 端点、24 个 MCP 工具均无 import；`aether_decompile_step_to_dsl` 描述自认 "No STEP file input is accepted from this tool"；trait 的 `read_step` 只在 `AutoKernel` 的单向桥（解析→OCCT）与测试中被调用，用户无法把外部 STEP 导进来 | 决定性缺失 |
| IGES | **仅 NURBS 面**（普通件 0 字节） | **501** | E29：盒/圆柱/机匣 → `/api/export/igs` = **HTTP 200 + 0 字节**（静默空）；loft → 2,997 B（8 条 type-128 记录）；occt → 501 明确原因 | IGES 通道基本不可用 |
| DXF（钣金展开） | **恒为 0 字节** | 同 | E30：`POST /api/export/dxf` → HTTP 200 + 0 B；bundle 里 `sheetmetal_dxf: null`，原因"the active solid carries no sheet-metal thickness / bend attributes" | 钣金路径不存在 |
| STL | 可用（ASCII），解析体水密 | **圆角件导出网格不水密**（8 边界边+8 非流形边，退化三角形） | E9：默认圆角 STL 0 边界边；occt 圆角 STL 2,804 三角，边界=8、非流形=8（球面/圆柱相切缝处零长边） | 3D 打印/CAE 前置检查会报错 |
| 3MF | 仅 MCP bundle 内（base64） | 同 | E29b：4,055 B zip，成员 `3D/3dmodel.model`，13 三角；HTTP 无该通道 | 可用但边缘 |
| 单位/颜色/装配层级 | mm、STYLED_ITEM、`NEXT_ASSEMBLY_USAGE_OCCURRENCE` | 同 | E31：STEP `SI_UNIT(.MILLI.,.METRE.)`；总装 STEP 73 个 NAUO、31 MANIFOLD+4 FACETED，14,744,004 B；`FILE_NAME` 时间戳写死 `2026-11-26T00:00:00` | 装配层级这块是亮点 |
| 质量属性 | 只有 vol/area/COM/bbox；**无质量、无惯量** | 同 | E32：snapshot 共 18 个字段，度量类只有 `volume_after_mm3`/`surface_area_mm2`/`center_of_mass_mm`/`bbox_min/max`（**无密度、无质量、无惯性张量、无主轴**）；`SolidMetricsContract.inertia_world_origin_unit_density` 在 OCCT 内核里算了，但**不进 snapshot、也无 MCP 工具** | 缺失（转子/配平场景直接卡死） |
| 剖切 | **有，且精确** | **unsupported** | E33：盒 z=25 剖面 area=8000.000、perimeter=360.000（精确）；occt → `supported:false`，原因明确 | 默认唯一可用；occt 无 |
| 水密性 | 代理指标（tessellation 闭合） | OCCT 真判定（但 STL 仍可能不水密） | E9：occt 圆角 B-Rep watertight=true，而它导出的 STL 有 8+8 坏边 | 声明与交付物不一致 |
| DFM | **真规则**（4 条：尖锐内竖角/深孔长径比/薄壁/拔模），但**有假阳性** | 同（同一份 snapshot 元数据） | E34：4mm×50 通孔 → `DFM-CNC-002 WARNING 12.5:1`（正确）；壁厚 1.0mm → `DFM-CNC-004`（正确）；但**普通"盒+通孔"** → `DFM-CNC-001 ERROR` "2 sharp internal vertical concave corner(s)"（**假阳性**，源于 3.3 的凸性标签 bug） | 只有启发式，无刀具可达性/装夹/成本 |
| FEA | **真 voxel Hex8 + PCG**，但只对**包围盒** | 同 | E35：200×40×20 悬臂、1000N → δ=0.47113mm（Euler-Bernoulli 0.47619，−1.06%）；F×2 → δ×2、E÷2 → δ×2 精确线性；网格 12×8×4、482 次 PCG；工具自述 "envelope idealisation, not a mesh of the B-Rep" | 不是零件级 FEA |
| 运动学/机构 | 曲柄滑块（解析）；"13 clashes" | 同 | E36：`aether_simulate_mechanism_motion(crank=40,rod=120)` → "stroke 80.000 mm, 13 clash(es)"；DOF 由 Gruebler 公式计数 | 只有教科书机构，与用户零件无关 |
| 拓扑优化/SDF | 在包围盒里生成 Gyroid 点阵 | unsupported | E37：4812 三角；occt `supported:false`（明确原因） | 占位级 |
| 健康审计 | 5 条启发式（空布尔/过切>90%/退化警告/不水密/微面） | 同 | E38：对 E21 的 R40 错体（−52% 体积）→ **0 issues**；对合法盒+孔 → 0 issues；对 0 体积空体 → 会报不水密 | 覆盖不了几何非法 |

### 2.4 接口 / 性能 / 工程

| 项 | 默认 | occt | 实测证据 | 工业对比 |
|---|---|---|---|---|
| HTTP API | 6 条路由，JSON-RPC-in-HTTP | 同 | E39 | 可用 |
| 错误诚实度 | 混合：有 501/unsupported 明确原因，也有 200+空 body、200+stale snapshots | 略好（501 更多） | E30/E40：`/api/export/igs`、`/api/export/dxf` → **200 + 0 B**；源码有语法错时 `/api/evaluate` → **HTTP 200**，body 内 `error`，而 `snapshots` 仍是**上一次成功结果**（客户端不查 `error` 会误判成功） | 工业 API 应 4xx/5xx + 无副作用 |
| MCP | 24 工具，stdio/HTTP 双通道 | 5 项解析专属工具显式 unsupported | E41：occt 下 `aether_render_section_cut`/`aether_optimize_topology_sdf`/`aether_evaluate_surface_continuity`/`aether_render_zebra_and_curvature` 及 IGES/HLR 全部 `supported:false` + 原因 | 接口面完整度不错 |
| UI | React 4,332 行；类型检查/58 单测通过 | — | E42：`tsc --noEmit` exit 0；vitest 58/58；但**aether-app 不托管前端**，必须另起 node/vite dev server；无安装包/无桌面壳 | 不是一个可交付的 CAD 客户端 |
| 单件重建性能 | 盒 0.02 s；机匣 29 步 **10.0–11.6 s** | 同（管线仍解析） | E43 | 交互设计（<0.5 s）不可行 |
| 阵列扩展性 | 12 孔 0.707 s / 24 孔 6.318 s / 48 孔 17.022 s | 同 | E43b：超线性（O(n²) 顺序布尔） | 大阵列不可用 |
| 82 件总装 | chassis 29.7 s / turbofan 4.3 s / porsche 7.9 s | **逐字节相同** | E22：unified STEP 14,744,004 B 两构建一致；demo 生成器直接调 `make_box_brep`/`boolean_brep_fast`/`StepPart21Writer`，**绕过 `GeometryKernelTrait`/AutoKernel** | "最像产品"的路径享受不到 Phase 15A 改进 |
| 测试规模 | 268 个 `#[test]`（58 个文件） | 另有 occt 套件 | E44：负向断言 35 处（13%）；体积金标断言仅 3 处；CI yml 4 个 job（ubuntu-latest，含 OCCT 下载）；Phase 15A 自述"CI 从未在 ubuntu 上实跑" | 对原型算扎实 |
| 依赖可复现 | `cadrum = "=0.9.2"`；toolchain 1.99.0 | — | E44 | 可复现性良好（但 OCCT 预编译树路径/构建强绑定环境） |

---

## 3. 关键实测（每个"成功"附量值复核，每个"失败"附原始错误）

> 全部通过 `aether-app --serve` 的 HTTP API 执行；`vol/area` 取自 `/api/evaluate` 的 `volume_after_mm3`/`surface_area_mm2`；`STL vol` 是我从 `/api/export/stl` 的三角面片独立算的；`STEP` 统计来自导出文本。

### 3.1 E1：基线精确性（成功，且能证明是"闭式解级"）

源：`let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);`

| 量 | 实测 | 闭式解 | 相对差 |
|---|---|---|---|
| volume | 400000.000000 | 100·80·50 = 400000 | 0 |
| surface area | 34000.000000 | 2(8000+5000+4000) = 34000 | 0 |
| COM | (50.000000, 40.000000, 25.000000) | (50,40,25) | 0 |
| bbox | [0,0,0]–[100,80,50] | 同 | 0 |
| faces / edges | 6 Plane / 12 | 6/12 | ✓ |
| STL | 12 三角，vol 400000.000000，边界边 0，Euler=2 | 同 | ✓ |
| STEP | 15,604 B，`MANIFOLD_SOLID_BREP`，6 `PLANE`，`AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF`，`SI_UNIT(.MILLI.,.METRE.)` | 精确 B-Rep | ✓ |

**E2 圆柱**（r=25,h=100）：`vol=196349.54084936206` 与 π·625·100=196349.54084936207 一致（差 1e-11）；**但 `surface_area=19602.6808`**，闭式解 2πr²+2πrh=**19634.9541**，差 **−0.164%** ⇒ 体积解析精确、面积却来自细分面。`faces=3`（1 Cylinder+2 Plane，正确），**`edges=80`**（正确应为 2 个圆边）⇒ B-Rep 的边是细分边，拓扑不干净。STEP 仍为精确 B-Rep（1 `CYLINDRICAL_SURFACE`+2 `PLANE`+6 `CIRCLE`）。

**E3 布尔**（盒 + Ø24 通孔）：
`vol=377380.5328941534`，闭式解 400000−π·12²·50=377380.5328941535（差 1e-10）；`area=36864.9741`（闭式解 36865.1323，−0.0004%）；`faces=7`（1 Cylinder+6 Plane）；STL 176 三角、vol 377473.4363（+0.025% 内接多边形误差）、边界边 0、**Euler V−E+F = 0 ⇒ 亏格 1（通孔）完全自洽**；STEP 精确（`B_SPLINE_CURVE` 修边 + 1 `CYLINDRICAL_SURFACE`）。
阵列/沉孔/肋：`pattern_circular(8)` vol=388690.2664（=400000−8π·3²·50，精确）；`linear_pattern(3×2)` vol=384920.3553（精确）；`counterbore` vol=394188.0536（精确）；`rib` +6000（精确）。

### 3.2 E9：圆角——默认构建"不是滚动球"，occt 是真滚动球

源：`box(100,80,50) |> fillet(target = edges(convex), radius = 6.0mm)`

真值（滚动球 = 内箱 88×68×38 与球 r=6 的 Minkowski 和，Steiner 公式）：
`V = 88·68·38 + 2·6·(88·68+68·38+38·88) + π·6²·(88+68+38) + (4/3)π·6³ = 393181.6617769`
`A = 2(88·68+68·38+38·88) + 2π(88+68+38)·6 + 4π·36 = 31590.0170397`

| | 默认 | occt | 真值 |
|---|---|---|---|
| volume | **390953.7350** | 393181.6618 | 393181.6618 |
| 体积误差 | **−2227.93（−0.567%）** | **−2e-7（5e-8 相对）** | — |
| area | 31418.6897 | 31590.0170 | 31590.0170 |
| faces | **18**（12 Cylinder + 6 Plane，**无球面**） | **26**（6 Plane + 12 Cylinder + **8 Sphere**） | 26 |
| STEP | **229,297 B，`FACETED_BREP`，514 `PLANE`，0 `CYLINDRICAL_SURFACE`** | 63,991 B，`MANIFOLD_SOLID_BREP`，12 `CYLINDRICAL_SURFACE` + 8 `SPHERICAL_SURFACE` + 6 `PLANE` | 解析 B-Rep |
| STL | 514 三角，边界边 0 | 2,804 三角，vol 393140.8613（−0.010%），**边界边 8 + 非流形边 8** | — |

默认构建的圆角**截面形状**（我从 STL 顶点独立反算）：每条棱的圆角带是一段 **17 个顶点 = 16 段折线**的近似圆（顶点半径 6.00000±6e-5，**最大弦高 = 6(1−cos 5.625°)=0.0289 mm**）；三棱交汇的角落是密三角补片，面表里**没有球面**（对照 occt 有 8 个 `SPHERICAL_SURFACE`）。这就是体积偏瘦 0.57% 的来源，也解释了为什么 STEP 只能是面片体。

**STEP schema 随"句柄所有者"分叉（重要）**：默认构建的圆角 STEP 头是 AETHER 自写器 `AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF`；而 occt 构建的真圆角 STEP 头是 **Open CASCADE 原始写出器**：
```
FILE_DESCRIPTION(('Open CASCADE Model'),'2;1');
FILE_NAME('Open CASCADE Shape Model','1979-01-01T00:00:00',('Author'),('Open CASCADE'),'Open CASCADE STEP processor 8.0',...);
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));      ← AP214，不是 AP242
```
即：**只有在解析内核拥有的几何上才有 AP242/AETHER 元数据；一旦特征结果归 OCCT（真圆角/真倒角/真抽壳/真 STEP），导出就退回 AP214 + Open CASCADE 默认作者/时间戳。** 同一句 DSL 因构建不同而交付不同 schema（E48）。

**E10 盘缘圆角**（`cylinder(D100×40) |> fillet(edges(convex), r3)`）：两构建 **volume/area/face 数/STEP 字节逐位相同**（312672.927746 / 28170.912 / 30 面 / 585,250 B 且 `FACETED_BREP` 1,296 `PLANE`）⇒ **occt 构建在这里静默回退了**。对用户没有任何提示：HTTP 200、体积正常、`watertight=true`。`AutoKernel` 内部确有 `FallbackRecord`，但 `fallbacks()` **只在测试里被调用**，MCP/HTTP/snapshot 都没有暴露通道 ⇒ 对用户是**静默降级**。

**E21 非法圆角**（`radius=40`，箱体厚 50）：
```
默认: err=None  vol=191313.3772625807  watertight=True  healing_warning=None  faces=10 (8 Cylinder+2 Plane)  bbox y=[6.213, 73.787]
occt: err=None  vol=191313.3772625807  （与默认逐位相同 ⇒ 也回退成解析错体）
`aether_trigger_self_healing_loop` → "Applied 0 self-healing patch(es)"
`aether_audit_geometry_health` → "Audited 2 snapshot(s): 0 issue(s)"
```
体积 −52.2%、外形被削掉 6.2 mm 的一圈，却报告成功且水密。这是本系统最危险的失败模式。

### 3.3 E45：布尔后"凸性标签"错一半——选择器与 DFM 的假阳性/漏选根源

源：`box(100,80,50) |> drill_hole(center=[50,40,0], diameter=24, depth=50)`

实测 15 条边（含 2 条孔口圆边 + 1 条圆柱缝边 + 12 条箱棱）。12 条箱棱**全部是凸棱**（外凸 270°），但报告：

| 边 | 相邻面 | 报告 convexity | 报告 dihedral |
|---|---|---|---|
| 4,5,6,8,11,13 | 箱面 | Convex | 270.0° |
| **7,9,10,12,14,15** | 箱面 | **Concave** | **90.0°** |
| 1,2（孔口圆边，实为凹） | 孔柱+箱面 | Convex | 270.0° |
| 3（圆柱缝边） | [1,1] | SmoothTangent | 180.0° |

同一份元数据在**两种构建下完全相同**（因为该布尔在两种构建里都由解析后端执行）。后果可复现：
- `fillet(target = edges(convex))` 在默认构建只生成 **7 个 Cylinder 圆角面且无球面/环面**（真滚动球应为 12 个圆柱 + 8 个球面 + 孔口环面），体积 374036.129；同一模型在 occt 构建得到 371727.769（29 面，含 `Torus`×2 + `Sphere`×8）⇒ 默认构建因边集选错**多留 0.62% 材料**。
- **DFM 假阳性**（两构建都报）：对"完美盒+通孔"这种最普通零件，`aether_check_dfm_manufacturability(process=Cnc3Axis)` 返回
  `DFM-CNC-001 ERROR: "Detected 2 sharp internal vertical concave corner(s) unreachable by cylindrical end-mill." affected_ids=[7,15]`
  —— 这两个 id 正是上表被错标为 Concave 的箱棱。一个正确零件被判为"不可加工"。

### 3.4 E13：抽壳在 occt 构建里的静默回退

源：`box(100,80,50) |> drill_hole(Ø24) |> shell(open_faces = faces(normal ~ +Z), thickness = 3)`

| | 默认 | occt | 判定 |
|---|---|---|---|
| volume | 83627.32639021559 | **83627.32639021559（逐位相同）** | 回退 |
| faces | 13（11 Plane + 2 Cylinder） | 13（同） | 回退 |
| STEP | 10,319 entities，`FACETED_BREP`，1,212 `PLANE` | **完全相同（FACETED，1,212 PLANE）** | 回退 |

同一构建下**简单箱体**抽壳是真 OCCT：`shell` 后 STEP 30,633 B、`MANIFOLD_SOLID_BREP`、11 `PLANE`。⇒ 一旦桥接体带孔，OCCT 抽壳失败并**无声退回解析**，用户拿到的 STEP 从"解析 B-Rep"变成"1,212 个平面片"。

### 3.5 E11：倒角（默认构建反而更精确）

| | 默认 | occt |
|---|---|---|
| volume | **398208.0000000** | 398202.6666667 |
| faces | 18 Plane | 26 Plane（多 8 个 3.5 mm² 角面） |
| STEP | `MANIFOLD_SOLID_BREP` 18 ADVANCED_FACE | `MANIFOLD_SOLID_BREP` 26 |

我用容斥原理独立求精确解：12 条棱的三角棱柱 `Σ = (c²/2)(4·100+4·80+4·50) = 1840`；8 个角各 3 对棱柱相交、每个交 `c³/3`；8 个三角柱共点、交 `c³/4`（后两项我用 4×10⁶ 点蒙特卡洛分别验到 2.668≈8/3 与 2.002≈2.0）⇒ 切除 `1840 − 24·(8/3) + 8·2 = 1792`，`V=398208` **逐位吻合默认构建**。occt 多出的 8 个角面每个多切 2/3 mm³（共 5.33），说明 OCCT 的三棱交汇处理不是 12 个半空间的严格交集。**这一项默认构建胜。**

### 3.6 E4：布尔退化情形（默认"静默产出空实体"，occt 显式报错）

| 用例 | 默认 | occt |
|---|---|---|
| 不相交 `boolean_intersect`（盒 vs 远处圆柱） | **HTTP 200，vol=0.0，faces=0，`watertight=false`，STL 37 B（仅头）** —— 当成"成功实体" | `{"code":-32000,"message":"boolean_op: the OCCT redo failed: boolean produced no solid (op=BooleanIntersect, base=1, tool=2): the tool consumed the base and the trait returns a single handle"}` |
| `subtract(a,a)`（重复实体） | 同上，vol=0 空实体 | 同样显式 Err |
| `union(a,a)` | vol=64000（正确，不翻倍） | vol=64000，但 `volume_delta` 报 64000（应为 0，见 E46） |

**E46（数据完整性）**：OCCT 拥有的句柄链上 `volume_before_mm3` 记录为 0，导致 `volume_delta_mm3` 等于最终体积而不是变化量（`union(a,a)` 第二次 dvol=64000）。4D 构造时间线在 occt 模式下不自洽。

### 3.7 E6/E7：扫掠与放样是"固定玩具"，且 STL 与体积不一致

- sweep：入参只有 width/height/length/bend_offset，内部路径写死 `[(0,0,0),(L/2,0,0),(L,bend,0)]`；传真实路径 → `Expected a scalar expression, found a 3-vector`。直线段（bend=0）vol=7680 精确（12·8·80）；STEP = `FACETED_BREP` 20 `PLANE`。
- loft：无 sections 入参；内部固定 3 个矩形环。`vol=117280.00000000067`，而**导出 STL 独立算得 122800.0（差 +4.70%）**；两者都不等于棱柱台精确值 117600（Simpson 精确）。STEP 倒是真 NURBS（4 `B_SPLINE_SURFACE_WITH_KNOTS`）。⇒ 同一零件的"报告体积"与"交付 STL"差 4.7%，对 3D 打印/CAE 是直接错件。

### 3.8 E14：拔模角差 √2 倍

`extrude(width=100, depth=80, distance=40, draft=1.5, normal=+Z)`：导出 STL 顶点（8 个）为
`(0,0,0),(0,80,0),(100,0,0),(100,80,0)` 与 `(0.7407,0.7407,40),(0.7407,79.2594,40),(99.2594,0.7407,40),(99.2594,79.2594,40)`。
每侧内缩 0.7407 mm / 40 mm ⇒ **实际拔模角 = atan(0.7407/40) = 1.0607° = 1.5°/√2**。体积 314696.579。命令写 1.5° 得到 1.06°，模具会报废（且 DFM 的拔模检查也只按"是否 <1°"判，不会发现这个系统偏差）。

### 3.9 E47：静默 no-op 的"特征"

| 语法 | 返回 | 实际情况 |
|---|---|---|
| `box |> route_tube_ybc()` | `op=TubeRouteYbc`，vol 不变 400000 | 什么都没做，但时间线里记成一个"管路线"特征 |
| `box |> unfold_dxf()` | `op=SheetMetalFlange`，vol 不变 | 什么都没做 |
| `box |> export_stp()` | `op=SheetMetalFlange`，vol 不变 | 把一个导出动作记成建模特征 |
| `sheetmetal_flange(length=120,width=80,thickness=2)` | vol=19200，6 Plane | 就是一个 120×80×2 的盒子，无折弯/无法兰/无展开 |

这些操作全部**HTTP 200 + 成功**，只有翻源码才知道是空实现（`evaluator.rs` 里 `"route_tube_ybc" | "unfold_dxf" | "export_stp" => Ok((base, op_k, ...))`）。

### 3.10 E18/E19：参数化——解析精确、范围不生效、缓存真实

- `@param` 元数据完整：`group/min/max/step/tolerance_upper/lower/unit/label/literal_span/mutability_kind` 全在。
- 改值重生精确（w 100→120：377380.533→457380.533 = 精确）。
- **范围不校验**：`max=200mm` 的参数给 900 仍成功（vol 3,577,380.5 精确）。
- 增量缓存真实：同源重算 0.81 s（29/29 cache hit）；改末尾参数 1.36 s（28 hit）；改首段参数 10.18 s（0 hit）。
- **无设计表/参数扫描/多配置**（代码与接口都零命中）。

### 3.11 E22/E23：装配与 BOM 是"演示脚本"，不是产品能力

- 三个总装（73/104/37 个实例、33/26/23 个唯一 STEP、合计 82 件）由 `chassis.rs`(3,204 行)/`turbofan_engine.rs`(1,903 行)/`porsche911.rs`(1,730 行) **写死坐标**生成，直接调用 `make_box_brep`/`make_cylinder_brep`/`boolean_brep_fast`/`StepPart21Writer`，**绕过 `GeometryKernelTrait` 与 `AutoKernel`**。
- 实测两构建的 chassis unified STEP **14,744,004 B 完全相同**；`exact_brep=31/33`、`watertight=true`、`dof_remaining=-8`、`over_constrained=true`（其自己的求解器把 4 个轮端判成过约束）。
- manifest 有 33 行 BOM 与 73 条实例位姿 —— 但这是演示脚本产物；**用户模型没有任何装配/配合/BOM 入口**。
- MCP 的装配工具只能把"活动实体的**包围盒**"当作刚体挂到 ground（回包字段就叫 `body_bbox_min_mm`/`body_bbox_max_mm`），运动学只有曲柄滑块。

### 3.12 E25：工程图是线框预览，不是可下厂的图

- `hlr_svg`（盒）：3,177 B，24 条 `<line>` + 3 个视图标题 `<text>`；**没有尺寸、没有标题栏、没有剖面线、没有公差**。
- `hlr_dxf`（盒）：2,493 B，`$ACADVER=AC1027`、`$INSUNITS=4`(mm)、3 个图层（VISIBLE_OUTLINE/HIDDEN_DASHED/CENTER_AXIS），实体只有 `LINE` 24 条；**无 `DIMENSION`/`TEXT`/`INSERT`**。
- 圆柱：`hlr_dxf` 246 `LINE` + 1 `CIRCLE` —— 曲面轮廓被离散成折线；housing：1007 条 line。
- **occt 构建：`POST /api/export/hlr_svg|hlr_dxf` → HTTP 501**
  `{"error":"the analytical HLR SVG requires the analytic B-Rep; the OCCT-mode workspace kernel (AutoKernel) exposes geometry only through GeometryKernelTrait (contract D10)","export":"hlr_svg"}`
- 结论：要真圆角就得放弃出图；要出图就只能接受面片圆角。**没有一个构建能交付"带圆角的零件 + 2D 图"。**

### 3.13 E35/E36：分析——FEA 是真算但对象是包围盒；运动学是教科书机构

FEA（盒 200×40×20，F=1000N，E=210000MPa，yield=235，element=5mm）：
`max_displacement=0.4711348 mm`（Euler-Bernoulli 悬臂 δ=FL³/(3EI)，I=40·20³/12=26666.7 ⇒ 0.47619，−1.06%）；`max_von_Mises=65.154 MPa`（解析 75.0，−13%）；`safety_factor=3.6068=235/65.154`（自洽）；`voxel_grid=[12,8,4]`、`pcg_iterations=482`。
线性缩放律检查：F×2→δ×2.0000、E÷2→δ×2.0000（精确）⇒ 是**真求解器**不是占位。但工具自述 "envelope idealisation, not a mesh of the B-Rep" ⇒ 对真实零件只是"外接盒"估算。
`min_safety_factor`、`hotspot_centroid` 等字段合理；**没有任何惯性/质量输出**。

### 3.14 E38：健康审计对"错体"是盲的

对 E21 的 R40 错体（体积 −52%、外形被削）：`aether_audit_geometry_health` → `"Audited 2 snapshot(s): 0 issue(s)"`。
五条检查（`ERR_NO_OP_BOOLEAN`、`ERR_CATASTROPHIC_OVERCUT`（仅减料）、`WARN_FILLET_DEGRADED`（需 healing_warning）、`ERR_NON_MANIFOLD`（需 watertight=false）、`WARN_ZERO_AREA_SLIVER_FACE`）都不覆盖"圆角把体削坏但 watertight 仍为 true"。

### 3.15 E39/E40：接口错误诚实度（混合）

- 诚实的一面：不可用能力一律显式 `supported:false`/501 并给原因（比静默好）；`--features occt` 下 5 个解析专属工具全部明确拒绝。
- 不诚实的一面：
  1. `POST /api/export/igs` 与 `/api/export/dxf` → **HTTP 200 + Content-Type: text/plain + 0 字节 body**（默认构建）。bundle 里其实知道原因是 "IGES writer supports only NURBS..." / "no sheet-metal attributes"，但 HTTP 通道把"不可用"压成了空 200。
  2. 源码解析失败时 `/api/evaluate` → **HTTP 200**，body 里是 `{"error":{"code":-32000,...}}`，而 `snapshots` 字段**仍是上一次成功求值的快照**（实测：先成功求 box，再提交 `let b = box(dx = nope...)` → 200 + 上一次 snapshots + error）。客户端不检查 `error` 会把旧几何当新结果。
  3. `aether_rollback_to_feature(step_index=99)` → `status:"ok","active_step_index":2`（静默钳位，不报越界）。
  4. 3.3 的 DFM 假阳性、3.2 的静默回退。

### 3.16 E43：性能与规模

| 场景 | 实测 |
|---|---|
| box 单步 | 0.021–0.026 s |
| GBX-45 机匣 29 步（首算） | **10.0–11.6 s**；同源重算 0.81 s；改末段参数 1.36 s；改首段参数 **10.18 s** |
| 48 孔阵列 | **17.0 s**（12 孔 0.707 s；24 孔 6.318 s → 超线性） |
| chassis 73 实例/33 件 | **29.7 s**（两构建相同）；unified STEP 14.7 MB；33 个 part STEP 共 28 MB |
| turbofan 104 实例/26 件 | 4.3 s；unified 15.9 MB |
| porsche 37 实例/23 件 | 7.9 s |
| 单文件最大 | housing STEP 726,242 B / 11,103 entities；STL 1.78 MB（8,252 三角） |

未测：内存峰值/OOM（无法在不装工具的情况下可靠测；未见崩溃）。

### 3.17 E44：工程质量

| 项 | 实测 |
|---|---|
| 代码规模 | Rust 约 70.6k 行（kernel 30,023 / app 15,169 / occt 7,361 / mcp 5,072 / assembly 3,948 / lang 2,679 / render 2,582 / math 1,877 / decompiler 887 / contracts 526）；前端 4,332 行 TS/TSX |
| 测试 | 268 个 `#[test]`，58 个文件；负向断言 35 处（`expect_err`/`is_err`）；体积金标断言 3 处 |
| CI | `.github/workflows/ci.yml`（11.8 KB，4 job：ubuntu fmt/clippy/test、ubuntu+OCCT、frontend tsc/vitest/build、scripts）；（仓库自述 CI 从未在 ubuntu 实跑过，我无法验证） |
| 依赖 | `cadrum = "=0.9.2"`（crates.io 精确 pin）；`rust-toolchain.toml` = 1.99.0；默认构建 `cargo tree` 无 cadrum、occt 构建有 |
| 文档/契约 | 大量 `docs/evidence/*.log`、契约 D1–D16、Phase 15A 报告；代码注释详实且**诚实标注限制**（例：`auto_kernel.rs` 明说解析 fillet 是 "2-facet prism approximation"；工具描述明说 FEA 是 envelope idealisation、undecompile 不接受 STEP） |
| 关键缺口 | 无"外部 CAD 消费 STEP"验证；无与商用内核对照的黄金样件（golden benchmarks 只有 3 个体积断言） |

---

## 4. 10 个工业场景会怎么失败（按命令 → 现象）

> 前 10 条是主场景；第 11/12 条是补充。每条都可照"附录 A"的命令复现。默认=`aether-app-analytic.exe`，occt=`aether-app-occt.exe`。

1. **减速机箱体加 R6 圆角，STEP 交下游 CAD**
   `let h = box(100,80,50) |> fillet(target = edges(convex), radius = 6.0mm);` → `/api/export/stp`
   → 默认：体积 390953.735（真值 393181.662，**轻 0.57%**），STEP 是 `FACETED_BREP`/514 个平面片（229,297 B）。下游 CAD 打开后**没有圆柱面/球面**，无法再倒角、无法做曲面偏置。
   → occt：圆角正确（393181.662、12 圆柱+8 球面），但随后 `/api/export/hlr_svg` 返回 **501**，没有工程图可交。

2. **法兰盘/轴肩的盘缘圆角**
   `cylinder(radius=50,height=40) |> fillet(target = edges(convex), radius = 3.0mm)`
   → **两种构建都**得到 30 面（18 Plane+12 Cylinder）、STEP `FACETED_BREP` 1,296 planes —— occt 静默回退；交付件仍是面片体，且没有任何提示。

3. **压铸/注塑件抽壳（带孔）**
   `box(100,80,50) |> drill_hole(Ø24) |> shell(open_faces=faces(normal ~ +Z), thickness=3)`
   → occt 构建也静默回退，STEP 变成 1,212 个平面的 `FACETED_BREP`；用户以为拿到了真 B-Rep 抽壳件。

4. **注塑件拔模 1.5°**
   `extrude(..., draft=1.5)` → 实际壁角 **1.0607°**（顶点 (0.7407,0.7407,40)）；模具厂按 1.5° 开模，实际拔模不足 30%，脱模拉伤。

5. **客户来图（STEP）加工**
   没有任何导入入口：6 个 HTTP 端点无 import、24 个 MCP 工具无 import、`aether_decompile_step_to_dsl` 明确 "No STEP file input is accepted from this tool"、CLI 无 `--import`。**卡在第一分钟。**

6. **钣金件展开下料**
   `box(...) |> unfold_dxf()` → 返回原体（vol 400000 不变、op 记 `SheetMetalFlange`，HTTP 200）；`POST /api/export/dxf` → **HTTP 200 + 0 字节**；`sheetmetal_flange(...)` 只是个盒子。**没有钣金能力。**

7. **装配干涉/间隙检查**
   没有实体-实体距离或干涉工具：唯一测量工具是 `aether_measure_spatial_distance(point_a, point_b)`（两点距离）；装配只能挂包围盒刚体。真实"轴承座与轴"的间隙算不出来。

8. **工程图下厂（带尺寸/标题栏）**
   `POST /api/export/hlr_dxf` → 只有 `LINE`（盒 24 条；圆柱 246 条 + 1 CIRCLE）、3 个图层、无 `DIMENSION`/`TEXT`/图块/标题栏；occt 构建直接 **501**。不能下厂。

9. **转子/配重：质量与惯量**
   snapshot 只有 volume/area/COM/bbox，无密度输入、无质量、无惯性张量（trait 里算了也没暴露；无 MCP 工具）。**无法做动平衡/惯量匹配。** 连 `aether_run_fast_fea_static` 也只对包围盒。

10. **误输入的圆角（用户手滑 R40）**
    `fillet(radius=40)`（箱厚 50）→ 无错误、无 warning、`watertight=true`、体积 **191313.377（−52.2%）**、外形被削掉一圈；`aether_audit_geometry_health` 报 0 issues。设计室会直接拿这个错件去报价/开模。

11. **大阵列（散热孔/减重孔）**：`pattern_circular(count=48)` 实为 32（静默截断），耗时 **17.0 s**；再改一个参数重算 10 s 级 ⇒ 交互迭代不可行。
12. **选开口面做抽壳**：`faces(axis_max(+Z))` 实际选 top_k=4 个面 ⇒ 把顶面+3 个侧面一起开掉，得到 vol=35280 的怪形（应为 73068）。语义选择器对"选一个面"的常用意图不可靠。

---

## 5. 真正做得好的地方（不是为了批判而批判）

1. **解析求值的数值精度是真的**：箱/圆柱/通孔/阵列/沉孔/回转/简单抽壳的体积与闭式解差 1e-9 量级；我算不了的倒角体积，默认构建给的 398208.000 与我用容斥原理手推的精确值逐位一致。这不是"能跑"，是"算对了"。
2. **AP242 解析 STEP 写出质量高（限解析内核拥有的几何）**：简单零件是真 `MANIFOLD_SOLID_BREP` + `ADVANCED_FACE` + `CYLINDRICAL_SURFACE`/`CIRCLE`/`B_SPLINE_SURFACE_WITH_KNOTS`，mm 单位、颜色 `STYLED_ITEM`、装配层级 `NEXT_ASSEMBLY_USAGE_OCCURRENCE`（总装 73 个）都写了；文件名/时间戳确定性（同一输入字节稳定）。这在开源/自研内核里很少见。**但注意**：一旦结果归 OCCT 所有（真圆角/真倒角/真抽壳），STEP 走 Open CASCADE 原始写出器 → AP214 + 默认作者/1979 时间戳，不再是 AP242。
3. **OCCT 接入的架构是干净的**：单一 handle 命名空间、按所有权路由、单向 STEP 桥、`FallbackRecord` 记账（虽然没暴露）、`ensure_feature_result_is_valid` 会对"OCCT 返回 Ok 但体积/包围盒/水密反常"的结果拒绝接收。这是正确方向，只是覆盖不全（R40 就漏了）。
4. **错误面整体偏诚实**：不可用能力给 `supported:false` + `reason` + `hint`；occt 下 501 带原因；mock 数据必须显式 `allow_mock:true` 且打 `source:mock`；`tool_unsupported` 有统一口径。比"静默降级"的常见原型好很多。
5. **增量重算缓存真的工作**：29 步工程件的第 2 次求值 0.81 s（29/29 命中），改末段参数 1.36 s。这是参数化 CAD 的正确骨架。
6. **分析工具不是占位**：FEA 是 voxel Hex8 + PCG，线性缩放律精确、与 Euler-Bernoulli 差 1.06%；NURBS 最小二乘拟合按工具自述为 Piegl-Tiller A9.6；实测 5 点→4 控制点、max residual 0.1132 mm；剖切面积/周长精确（8000/360）；DFM 的深孔长径比/薄壁规则能真的触发。
7. **工程纪律**：70k 行 Rust、268 个测试、契约文档、证据日志、`:decompile`/`NURBS` 等模块分开、依赖精确 pin、CI 矩阵（含 OCCT 与前端）写在仓库里。即使能力窄，代码库不是"玩具 demo"。
8. **装配演示本身是可信的工程产出**（作为演示）：73 实例/33 唯一 STEP 的悬架总装 29.7 s 生成，逐件水密、31/33 解析 B-Rep、位姿求解 residual 6e-4 mm、jounce/steer 扫掠有间隙报告——作为"验证装配/碰撞/BOM 概念"的样件是扎实的，只是**做不成产品入口**。

---

## 6. 差距清单（按"会阻塞真实项目"排序）

| # | 差距 | 严重度 | 证据 |
|---|---|---|---|
| 1 | **无装配建模入口**（用户零件无法装成产品；MCP 只有包围盒刚体+曲柄滑块；BOM/干涉只存在于写死演示） | 阻断 | E22/E23/E24 |
| 2 | **无 STEP 导入**（产品面 6 端点/24 工具均无 import） | 阻断 | E28 |
| 3 | **无带尺寸/标题栏的工程图**；且真圆角构建（occt）把出图通道 501 关掉 | 阻断 | E25/E26 |
| 4 | **圆角/倒角/抽壳的精度与表示分裂**：默认近似（−0.567% 且面片 STEP）/occt 真但盘缘与带孔抽壳静默回退到面片 | 阻断 | E9/E10/E13 |
| 5 | **布尔后凸性标签错 6/12**，直接污染 `edges(convex)` 选择与 DFM（假阳性 ERROR） | 阻断（"Zero-TNP"卖点失效） | E45/E34 |
| 6 | **无质量/惯量/密度**（转子、配平、报价重量不可用） | 高 | E32 |
| 7 | **非法/退化输入静默产出错体**（R40 圆角 −52% 仍 watertight=true；空布尔 0 体积"实体"；200+0 字节导出；失败后 stale snapshots） | 高（信任问题） | E21/E4/E30/E40 |
| 8 | **拔模角系统差 √2** | 高（模具行业直接错） | E14 |
| 9 | **DSL 表达力窄**：无 translate/rotate/scale、无任意扫掠路径/放样截面、阵列只能打孔且 count>32 静默截断、无设计表/参数扫描、参数范围不校验 | 高 | E6/E7/E16/E18/E20 |
| 10 | **性能**：29 步件首算 10–11.6 s；改首段参数 10 s；48 孔 17 s（O(n²)） | 中高（交互不可用） | E43 |
| 11 | **两构建能力互斥**：没有任何单一交付物同时具备"真 B-Rep 特征 + 工程图 + IGES"；82 件演示两构建逐字节相同（绕过新内核） | 中高（产品化障碍） | E9/E25/E22 |
| 11b | **STEP schema 随句柄所有者分叉**：OCCT 结果体导出为 AP214 + Open CASCADE 默认元数据（作者 Author、时间戳 1979-01-01），解析结果体才是 AP242；PLM 导入口径不固定 | 中高（交付口径） | E48 |
| 12 | **STL 交付不水密**（occt 圆角件 8 边界+8 非流形边）；loft 的 STL 与报告体积差 4.7% | 中（打印/CAE 前置失败） | E9/E7 |
| 13 | **前端不可交付**：aether-app 不托管 UI，需 node/vite；无安装包/桌面壳 | 中 | E42 |
| 14 | **健康审计/自愈覆盖不足**：对 −52% 错体 0 issues；healing 从未触发 | 中 | E38/E21 |
| 15 | **测试金标薄弱**：268 测试里体积金标仅 3 处、负向 35 处；无与商用 CAD 的对照件 | 中（长期质量风险） | E44 |

---

## 7. 我无法验证 / 环境限制

1. **"外部 CAD 能否消费其 STEP"未验证**：本机没有 SolidWorks/NX/CATIA/Creo/Fusion/FreeCAD，我无法把导出的 STEP 真正导入第三方。我只验证了 STEP 文本的实体/拓扑结构、单位、schema 与自洽性（`MANIFOLD_SOLID_BREP`/`ADVANCED_FACE`/`CLOSED_SHELL` 引用完整、体积与 STL 一致）。
2. **STEP 导入路径**在已发布接口上不存在（这是本条审计的**结论**而不是限制），因此历史缺陷"`read_step` 静默返回空实体"我**无法从产品入口复现**；它在 `export_roundtrip_gate` 等测试里被调用。仓库自述"解析内核读 cadrum STEP 会静默空体，OCCT 拒绝空/多实体 import"，我未独立验证。
3. **FEA/运动学只做了缩放律与线弹性解析对照**，未与 Ansys/Abaqus 或实验对照。
4. **内存/OOM 未测**：没有能在不装工具的情况下可靠测 Windows 峰值提交内存；长会话下 `AutoKernel` 自述会累积桥接孤儿句柄（未复现 OOM）。
5. **UI 只做了静态验证**（`tsc`/`vitest`/代码审阅），没有浏览器可用，无法看实际渲染/交互。
6. **CI 未实跑**：`.github/workflows/ci.yml` 存在，但本机不是 CI 环境；仓库 Phase 15A 报告自述 "CI 从未在 ubuntu 上实跑"，我无法证明或证伪。**Linux 构建未尝试**（本审计全部在 Windows）。
7. **只测了 3 个演示总装与 14 个 DSL 模型**；"用户自定义大型装配"因入口不存在而无法测试。
8. **未审计安全/许可**（cadrum/OCCT 的许可证与再分发条款未核）。

---

## 附录 A：我实际执行过的命令清单（可复现）

```bash
# ---- 0. 环境 ----
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/audit-a
mkdir -p /g/newcad/target/tmp

# ---- 1. 两种构建（冷构建实测 3m18s / 4m19s，均 exit 0）----
cargo build -j 1 -p aether-app
cp "$CARGO_TARGET_DIR/debug/aether-app.exe" "$CARGO_TARGET_DIR/aether-app-analytic.exe"
cargo build -j 1 -p aether-app --features occt
cp "$CARGO_TARGET_DIR/debug/aether-app.exe" "$CARGO_TARGET_DIR/aether-app-occt.exe"
cargo tree -p aether-app -e normal | grep -c cadrum                 # -> 0
cargo tree -p aether-app -e normal --features occt | grep cadrum    # -> cadrum v0.9.2

# ---- 2. HTTP 端到端实验（驱动脚本在 target/audit-a/）----
"$CARGO_TARGET_DIR/aether-app-analytic.exe" --serve 7931 &          # harness.py 内部自动起停
cd target/audit-a
python harness.py ./aether-app-analytic.exe g0_box g1_cyl           # 基线 + 全导出通道
python battery.py ./aether-app-occt.exe 7941 box cyl bool_hole fillet_box fillet_cyl
python battery.py ./aether-app-occt.exe 7942 chamfer_box shell_box revolve sweep loft pattern8 draft
python housing.py ./aether-app-analytic.exe 8001                    # GBX-45 机匣 29 步
python housing.py ./aether-app-occt.exe 8002
python bool_edge.py ./aether-app-analytic.exe 7961                  # 布尔退化
python bool_edge.py ./aether-app-occt.exe 7962
python bool2.py ./aether-app-analytic.exe 7971
python bool2.py ./aether-app-occt.exe 7972

# 单个模型的原始请求（我用 Python urllib 发出；下面的 curl 是等价写法，便于复核）
curl -s -X POST http://127.0.0.1:7931/api/evaluate \
     -d '{"source_code":"let b = box(dx = 100.0mm, dy = 80.0mm, dz = 50.0mm);"}' >/dev/null
curl -s -o /tmp/x.stp -w '%{http_code} %{size_download}\n' \
     -X POST http://127.0.0.1:7931/api/export/stp -d '{}'
curl -s -o /tmp/x.igs -w '%{http_code} %{size_download}\n' \
     -X POST http://127.0.0.1:7931/api/export/igs -d '{}'    # -> 200 0

# 其余 200+ 个探针（MCP 24 工具、FEA 缩放律、DFM、参数再生、剖面、回滚、git diff、
# 错误诚实度、凹性标签、R40 非法圆角、抽壳/圆角双构建对照、IGES/3MF 结构、性能计时）
# 都是用 `python - <<'EOF' ... EOF` 内联脚本调用上面同一套 HTTP/MCP 接口跑的；
# 关键回包已逐条摘录在附录 B，脚本框架见 target/audit-a/harness.py。

# ---- 3. MCP stdio ----
printf '%s\n' \
 '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
 '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
 '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"aether_apply_code_patch","arguments":{"source_code":"let b = box(dx=10mm,dy=10mm,dz=10mm);"}}}' \
 | ./target/audit-a/aether-app-analytic.exe --mcp-stdio

# ---- 4. 82 件演示总装（两构建逐字节对比）----
./target/audit-a/aether-app-analytic.exe --build-chassis     target/audit-a/exports/chassis_a
./target/audit-a/aether-app-occt.exe     --build-chassis     target/audit-a/exports/chassis_occt
./target/audit-a/aether-app-analytic.exe --build-porsche911  target/audit-a/exports/porsche_a
./target/audit-a/aether-app-analytic.exe --build-turbofan    target/audit-a/exports/turbofan_a
cmp target/audit-a/exports/chassis_a/Chassis_Suspension_Unified_Assembly.stp \
    target/audit-a/exports/chassis_occt/Chassis_Suspension_Unified_Assembly.stp   # -> identical

# ---- 5. 前端（用 DSH 自带 node/pnpm，系统 PATH 无 node）----
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
cd apps/workbench-ui
node /c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs typecheck  # exit 0
node /c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/pnpm/bin/pnpm.mjs test       # 58 passed

# ---- 6. 静态事实核对 ----
grep -rn "design_table\|sweep_param" crates/            # 零命中
grep -rn "read_step" crates/ --include=*.rs             # 仅测试/内核内部调用，无产品入口
grep -rn "translate" crates/aether-lang/src/            # 无 translate/rotate/scale 建模 op
ls crates/; wc -l crates/*/src/*.rs
```

**探针脚本说明**（均在 `G:/newcad/target/audit-a/`，非产品代码）：
- `harness.py`：HTTP 客户端（起停 server、evaluate/export/mcp/snapshot）+ STL 体积/封闭性、STEP/IGES/DXF/SVG 统计。
- `battery.py`：固定 12 个模型 × 双构建通测。
- `housing.py`：GBX-45 机匣 29 步双构建 + 出图/导出。
- `bool_edge.py` / `bool2.py`：布尔退化（不相交/重复/相切/空结果）。

---

## 附录 B：关键原始输出摘录

**B.1 默认构建圆角 STEP（FACETED_BREP 证据）**
```
FILE_DESCRIPTION(('AETHER-CAD Faceted B-Rep Export'),'2;1');
FILE_NAME('fillet.stp','2026-11-26T00:00:00',('AETHER-CAD AI Engine'),...);
FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }'));
计数: MANIFOLD_SOLID_BREP=0, FACETED_BREP=1, PLANE=514, CYLINDRICAL_SURFACE=0, ADVANCED_FACE=0, FACE_SURFACE=514
```

**B.2 occt 构建圆角 STEP（真滚动球证据 + AP214 头）**
```
FILE_DESCRIPTION(('Open CASCADE Model'),'2;1');
FILE_NAME('Open CASCADE Shape Model','1979-01-01T00:00:00',('Author'),('Open CASCADE'),'Open CASCADE STEP processor 8.0',...);
FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));
计数: MANIFOLD_SOLID_BREP=1, FACETED_BREP=0, CYLINDRICAL_SURFACE=12, SPHERICAL_SURFACE=8, PLANE=6,
      ADVANCED_FACE=26, B_SPLINE_CURVE_WITH_KNOTS=32, 总 63,991 B
（对照：默认构建同一模型的 STEP = AETHER AP242 + FACETED_BREP，229,297 B）
```

**B.3 occt 构建没有工程图**
```
POST /api/export/hlr_svg -> HTTP 501
{"error":"the analytical HLR SVG requires the analytic B-Rep; the OCCT-mode workspace kernel (AutoKernel) exposes geometry only through GeometryKernelTrait (contract D10)","export":"hlr_svg"}
POST /api/export/igs -> HTTP 501
{"error":"IGES export requires the analytic B-Rep; ...","export":"igs"}
```

**B.4 空布尔**
```
默认: HTTP 200, volume_after_mm3=0.0, faces=0, is_watertight=false, STL=37 bytes(仅头)
occt: {"code":-32000,"message":"boolean_op: the OCCT redo failed: boolean produced no solid
       (op=BooleanIntersect, base=1, tool=2): the tool consumed the base and the trait returns a single handle"}
```

**B.5 盒+通孔的边凸性（两构建相同）**
```
edge 7  len 50.0  conv Concave  dih 90.0  adj [2,6]
edge 9  len 100.0 conv Concave  dih 90.0  adj [3,7]
edge 10 len 80.0  conv Concave  dih 90.0  adj [3,4]
edge 12 len 80.0  conv Concave  dih 90.0  adj [4,5]
edge 14 len 80.0  conv Concave  dih 90.0  adj [5,6]
edge 15 len 50.0  conv Concave  dih 90.0  adj [6,7]     ← 12 条箱棱中 6 条被错标
```

**B.6 DFM 假阳性（盒+通孔，两构建都报）**
```
DFM Cnc3Axis -> 1
[{"affected_ids":[7,15],"auto_fix_dsl_snippet":"|> fillet(target = edges(concave && parallel(+Z)), radius = 3.0mm)",
  "code":"DFM-CNC-001","severity":"ERROR",
  "message":"Detected 2 sharp internal vertical concave corner(s) unreachable by cylindrical end-mill."}]
```

**B.7 非法圆角 R40 的"成功"**
```
默认: err=None vol=191313.3772625807 watertight=True healing=None  （R6 时为 390953.735，直箱 400000）
occt: 同上（逐位相同）
health audit: "Audited 2 snapshot(s): 0 issue(s)"
self-healing: "Applied 0 self-healing patch(es)"
```

**B.8 扫掠/放样是固定形状**
```
sweep(path=[[0mm,0mm,0mm],[0mm,0mm,100mm]]) -> {"code":-32000,"message":"Expected a scalar expression, found a 3-vector"}
loft(sections=[[0mm,0mm,0mm]])              -> 同上
loft vol(报告)=117280.00000000067, vol(STL 独立计算)=122800.0, 差 +4.70%
```

**B.9 MCP 工具清单（24 个）**
```
aether_apply_code_patch, aether_inspect_ast_and_params, aether_rollback_to_feature,
aether_query_topology_selector, aether_measure_spatial_distance, aether_get_spatial_anchors,
aether_render_multiview_vlm_sheet, aether_render_section_cut, aether_audit_geometry_health,
aether_evaluate_surface_continuity, aether_render_zebra_and_curvature,
aether_fit_nurbs_from_point_cloud, aether_check_dfm_manufacturability, aether_run_fast_fea_static,
aether_optimize_topology_sdf, aether_assemble_kinematic_joint, aether_simulate_mechanism_motion,
aether_search_standard_parts, aether_decompile_step_to_dsl, aether_export_manufacturing_bundle,
aether_play_constructive_animation, aether_git_commit_3d_snapshot, aether_git_visual_diff_branches,
aether_trigger_self_healing_loop
（无 import / 无 BOM / 无干涉 / 无尺寸标注 / 无设计表）
```

**B.10 失败后 stale snapshots（HTTP 200）**
```
① 先成功求值 box           -> HTTP 200, snapshots=1, volume_after_mm3=400000.0
② 再提交 "let b = box(dx = nope, dy = 1.0mm, dz = 1.0mm);"
   -> HTTP 200, snapshots 仍为 1（上一次 box 的结果！）
      evaluation={"error":{"code":-32000,"message":"Undefined parameter or solid reference 'nope'"},...}
③ 再提交 "let b = box(dx = 1mm"（语法错）
   -> HTTP 200, snapshots 仍为 1
      evaluation={"error":{"code":-32000,"message":"Syntax error at 1:21: Expected ), found '' ... Insert missing )"}}
```

**B.11 两构建 82 件总装逐字节相同**
```
chassis_a/...Unified_Assembly.stp == chassis_occt/...Unified_Assembly.stp  (14,744,004 B)
原因（代码事实）：chassis.rs / turbofan_engine.rs / porsche911.rs 直接调 make_box_brep / boolean_brep_fast /
StepPart21Writer，绕过 GeometryKernelTrait / AutoKernel。
```

**B.12 抽壳 occt 静默回退（带孔件，逐位相同）**
```
analytic: vol=83627.32639021559 faces=13(11 Plane+2 Cylinder) STEP: FACETED_BREP 1212 PLANE
occt    : vol=83627.32639021559 faces=13(11 Plane+2 Cylinder) STEP: FACETED_BREP 1212 PLANE   ← 完全相同
（对照：简单箱体抽壳在 occt 下 STEP = MANIFOLD_SOLID_BREP 11 PLANE / 30,633 B）
```

---

## 附录 C：证据索引（E-编号 → 事实与出处）

> 所有 E-编号都指向本会话真实执行的一次 HTTP/MCP/CLI 调用；导出件保存于 `G:/newcad/target/audit-a/`（文件名前缀见下）。

| ID | 事实 | 出处（导出件/回包） |
|---|---|---|
| E1 | 盒 100×80×50 体积/面积/质心/bbox 与闭式解逐位一致；STL 12 三角 watertight；STEP AP242 精确 6 PLANE | `out_box_stp.stp`、`out_box_stl.stl` |
| E1b | 任意法向拉伸可用（housing 斜筋、倾斜油孔） | `docs/challenge_exam/models/gbx45_housing.aether` 求值 29 步 |
| E2 | 圆柱 vol=πr²h 精确；area 低于闭式解 0.164%；`edges=80`（拓扑脏）；STEP 精确 1 CYL+2 PLANE | `out_cyl_stp.stp`、`out_cyl_stl.stl` |
| E3 | 通孔/8 孔阵列/6 孔线性/沉孔体积均与闭式解一致；STL Euler=0（通孔亏格） | `out_bool_*.stp/.stl`、`u_*`、`b_pattern8_*` |
| E4 | 不相交 intersect：默认 vol=0 空实体（STL 37 B）；occt 显式 Err | `be_*.stl`、`bool2.py` 输出 |
| E4b | union(a,a)=64000 不翻倍；相切并=72000；相切减不变量 | `b2_*.stl` |
| E5 | revolve vol=π(R²−r²)h=100530.9649；STEP 精确 2 CYL+2 PLANE | `u_revolve.stp` |
| E6 | sweep 路径写死；传 path 报 `Expected a scalar expression, found a 3-vector`；直线段 vol=7680；STEP FACETED 20 PLANE | `u_sweep.stp` |
| E7 | loft 无 sections 入参；报告 vol 117280 vs 导出 STL 122800（+4.70%）；STEP 4 B_SPLINE | `u_loft.stp` |
| E8 | 面 kind `NurbsFreeform` 在 STEP 里有时落成 B_SPLINE、有时落成 PLANE（sweep） | E6/E7 |
| E9 | 圆角 R6：默认 vol 390953.735（−0.567%）/18 面/面片 STEP 229,297 B；occt 393181.662（=Steiner 真值）/26 面/精确 STEP 63,991 B；occt STL 8 边界边+8 非流形边 | `z_fillet_box_r6.stp`、`b_fillet_box_*` |
| E10 | 盘缘圆角 r3：两构建 volume/area/面数/STEP 字节逐位相同 ⇒ 静默回退 | `t_/u_` 对应文件、`b_fillet_cyl_stp.stp` |
| E11 | 倒角 C2：默认 398208.0000（与我容斥精确解一致）/18 面；occt 398202.6667/26 面 | `u_chamfer_box_C2.stp`、`b_chamfer_box_stp.stp` |
| E12 | 盒抽壳 t=3 开口上：vol 73068.0000、area 49792.0000（手工可复核）；occt STEP MANIFOLD 11 PLANE | `b_shell_box_stp.stp` |
| E13 | 带孔抽壳：两构建 vol/面数/STEP 逐位相同（FACETED 1212 PLANE）⇒ occt 静默回退 | `ph_box_hole_shell.stp`、`cmp_*_hole_shell.stp` |
| E14 | draft=1.5° 实际壁角 1.0607°（顶点内缩 0.7407@40） | `draft_*.stl` 顶点表 |
| E15 | 阵列 8/24 孔体积精确；count 上限 32（48 静默截断） | 3.16 性能测试、`evaluator.rs` clamp |
| E16 | `translate` 不是 DSL op：`Unsupported AetherScript pipeline operation 'translate'` | 直接 evaluate 回包 |
| E17 | `rib` = 长方体并集 +6000 mm³ | `u_rib` 回包 |
| E18 | @param 元数据完整；范围不校验（w=900 接受）；改值精确 | `aether_inspect_ast_and_params` 回包 |
| E19 | 缓存：首算 11.64 s(cache=0)→0.81 s(29/29)；改末参 1.36 s(28)；改首参 10.18 s(0) | `gbx45_housing.aether` 重算计时 |
| E20 | 无 design table / param sweep（全仓 grep 零命中） | `grep -rn "design_table\|sweep_param" crates/` |
| E21 | R40 非法圆角：无 err/warning、vol 191313.377（−52.2%）、watertight=true、健康审计 0 issues | `aether_trigger_self_healing_loop` 回包 |
| E22 | 82 件总装为写死 Rust，绕过 trait；两构建 unified STEP 14,744,004 B 相同 | `chassis_a/`、`chassis_occt/`、`cmp` |
| E23 | BOM 仅在演示 manifest（33 行） | `chassis_a/chassis_assembly_manifest.json` |
| E24 | 无实体-实体测量：唯一测量工具是两点距离 | `tools.rs` L141–151 |
| E25 | HLR SVG/DXF 为线框：盒 24 LINE；圆柱 246 LINE+1 CIRCLE；housing 1007 line；occt 501 | `out_box_hlr_*`、`hs_her-_stp` 同目录 hlr |
| E26 | DXF 无 DIMENSION/TEXT/INSERT | `out_box_hlr_dxf.hlr_dxf` 实体统计 |
| E27 | 圆柱 STEP = 1 CYL+2 PLANE+6 CIRCLE；sweep STEP = 20 PLANE 面片 | `out_cyl_stp.stp`、`u_sweep.stp` |
| E28 | 无 STEP 导入（6 端点/24 工具/CLI 均无） | `server.rs`、`tools.rs`、`decompile` 描述 |
| E29 | IGES：普通件 200+0 B；loft 2,997 B/8 条 type-128；occt 501 | `loft_iges.igs`、`e_*.igs` |
| E29b | 3MF 仅在 MCP bundle（4,055 B zip，13 三角） | `aether_export_manufacturing_bundle` 回包 |
| E30 | `/api/export/dxf`、`/api/export/igs` → HTTP 200 + 0 B（默认构建） | 直接 curl 回包 |
| E31 | STEP 单位 mm；总装 73 NAUO/31 MANIFOLD+4 FACETED；时间戳写死 | `Chassis_Suspension_Unified_Assembly.stp` |
| E32 | snapshot 18 字段无质量/惯量；inertia 只在内核/测试 | `snapshot keys` 打印、`grep inertia` |
| E33 | 剖切 z=25：area 8000.000、perimeter 360.000；occt unsupported | `aether_render_section_cut` 回包 |
| E34 | DFM 深孔 12.5:1 与 1.0mm 薄壁正确触发；盒+孔误报 DFM-CNC-001（两构建） | `aether_check_dfm_manufacturability` 回包 |
| E35 | FEA 悬臂 δ=0.4711 vs Euler-Bernoulli 0.4762；F×2/E÷2 线性精确；voxel 12×8×4/482 PCG | `aether_run_fast_fea_static` 回包 |
| E36 | 曲柄滑块 stroke 80.000、13 clashes；Revolute DOF=1 | `aether_simulate_mechanism_motion` 回包 |
| E37 | Gyroid 点阵 4812 三角；occt unsupported | `aether_optimize_topology_sdf` 回包 |
| E38 | 健康审计 5 条启发式，对 R40 错体 0 issues | `introspection.rs` L15–109 + 回包 |
| E39 | HTTP 6 路由；导出 kind 实测可用 8 种 | `server.rs` L34–266 |
| E40 | 失败后 HTTP 200 + stale snapshots；rollback 静默钳位 | 直接回包 |
| E41 | occt 下 5 项解析专属工具 `supported:false`+原因 | MCP 回包 |
| E42 | UI `tsc` exit 0、vitest 58/58；aether-app 不托管前端 | `apps/workbench-ui` |
| E43 | 盒 0.02 s；housing 10.0–11.6 s；改首参 10.18 s | 各 evaluate 计时 |
| E43b | 12/24/48 孔 0.707/6.318/17.022 s（超线性） | `pattern` 计时 |
| E44 | 268 tests/58 文件；负向断言 35；CI 4 job；cadrum=0.9.2 | `grep -c "#\[test\]"` 等 |
| E45 | 布尔后 6/12 箱棱被标 Concave（dih 90°）；两构建相同 | box+hole snapshot edges 打印 |
| E46 | occt 链上 `volume_before=0` ⇒ `volume_delta=最终体积` | `union(a,a)` 两次 dvol=64000 |
| E47 | `route_tube_ybc`/`unfold_dxf`/`export_stp` 为静默 no-op；`sheetmetal_flange` 只是盒子 | 直接 evaluate 回包 |
| E48 | 同一模型两构建 STEP schema：AP242/FACETED vs AP214 AUTOMOTIVE_DESIGN/Open CASCADE 头 | `z_fillet_box_r6.stp` vs `b_fillet_box_stp.stp` |

---

*报告结束。所有数字均来自本次会话实际执行的命令输出；如需复核，按附录 A 的命令即可在约 8 分钟构建 + 3 分钟测试内重建。*
