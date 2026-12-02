# AETHER-CAD 工业建模考试与实测报告

> 对象：本仓库 `AETHER-CAD`（纯 Rust 混合几何内核 + `.aether` 参数化 DSL + HTTP/MCP 接口 + 装配/CAE 工具链）。
> 方法：先当**出题人**按真实设计室口径出一道综合件考题，再当**考生**只用本软件提供的接口把它做出来，逐项记录"做到了 / 没做到 / 做出来但是错的"。
> 环境：Windows，`cargo build -j 1 -p aether-app`（约 3 min）。所有几何计算均在 `G:/newcad/.worktrees/challenge` 内完成，未修改产品代码。
> 说明：本机只有约 2.9 GB 提交内存余量，`-j 1` 与 `opt-level=2` 是环境约束，**不计入产品缺陷**。

---

## 0. 结论摘要

| | |
|---|---|
| **总评** | **C−（原型级解析单件建模器，不是工业 CAD 系统）** |
| 10 个维度 | 通过 2（A、B）、部分通过 4（D、E、G、H）、失败 4（C、F、I、J） |
| 一句话 | 只要零件是"解析曲面 + 直孔"的单件，体积/质心/剖面积可以做到闭式解级别准确（已验证到 10⁻⁵ 相对量级）、STEP 是真解析 AP242；一旦出现**圆角/拔模/装配/工程图/公差**，能力边界立刻暴露，而且有若干"看起来成功、其实是错件"的静默降级。 |
| 单块最硬的墙 | **圆角（fillet）**：不是滚动球真圆角，而是 2 段折面的倒棱；R6 名义圆角实测轮廓偏离真圆弧 **0.457 mm**，且该操作直接把解析 B-Rep 摧毁为 `FACETED_BREP`（housing 的 STEP 从 726 KB 解析体涨到 5.75 MB 面片体）。 |
| 最限制工业使用的能力缺失 | **装配级产品入口**：`aether-assembly` 库里有 7 种配合约束、DOF 记账、BOM 与碰撞检测，但 CLI / `.aether` / MCP **没有任何一条路径**能把用户零件装成一台机器；MCP 的运动仿真只有曲柄滑块，对真实装配会输出"cover 穿透 ground 180 mm"这类看似专业、实际无意义的碰撞报告。 |

---

## 1. 考试任务书（设计室发布口径）

### 1.1 任务背景

GBX-45 是三级行星减速机（回转驱动）的箱体总成。设计室要发布的是**壳体 + 端盖 + 输出轴**三件套及其配合关系，用于铸造开模前的设计评审与供应商询价。要求：单一参数化主模型驱动全件重生成，交付能进另一套 CAD 的解析 STEP、能下厂的 2D 视图、可核对的体积/质心/惯量、可核对的配合间隙与螺栓 BOM。

### 1.2 零件 1：壳体 `GBX-45-HOUSING`（材料 HT250，密度 7.2 g/cm³）

坐标系：+Z 为齿轮箱轴线；端盖结合面在 +Z，安装面在 −Z。

| 特征 | 尺寸 |
|---|---|
| 安装法兰 | Ø280 × 20 厚，z = −20 … 0 |
| 筒体 | 外径 Ø220，z = 0 … 142 |
| 端盖结合法兰 | Ø262 × 18 厚，z = 142 … 160 |
| 下轴承/输出通孔 | Ø140 H7，z = −20 … 0 |
| 主孔（内齿圈/一级轴承座） | Ø176 H8 (+0.05/−0.05)，z = 0 … 120 |
| 上轴承座 | Ø196 H8 (+0.023/−0.023)，z = 118 … 160 |
| 安装螺栓 | 8 × Ø11 通孔，PCD Ø240（M10 过孔） |
| 端盖螺栓 | 12 × Ø9 通孔，PCD Ø238（M8 过孔） |
| 定位销 | 2 × Ø8 H7，PCD Ø238，15° / 195°（与 12 孔 30° 栅格错开） |
| 油位孔 | Ø12 径向，z = 40，方位 30°（两筋之间） |
| 放油孔 | Ø16，与水平面成 20°（轴线方向 (0, 0.940, −0.342)），z = 45 处穿筒壁 |
| 加强筋 | 6 条，厚 8，径向 r = 108 … 118，z = −10 … 142，均布 60° |
| 圆角 | 外壁/法兰转接 R5（图纸要求） |
| 拔模 | 铸造外壁 1.0°（图纸要求） |

### 1.3 零件 2：端盖 `GBX-45-COVER`

| 特征 | 尺寸 |
|---|---|
| 盖板 | Ø262 × 18 |
| 止口（h7） | Ø195.9 × 6，压入壳体 Ø196 H8 → 直径间隙 0.10 mm |
| 止口 O 形圈槽 | 槽底 Ø192.9（深 2.5），槽宽 2.0，距止口端面 1.5 |
| 输入轴承座 | Ø80 H7 × 14 深（自顶面） |
| 轴通孔 | Ø62 通 |
| 端盖螺栓 | 12 × Ø9 通 + Ø15 × 9 沉孔，PCD Ø238 |
| 定位销 | 2 × Ø8 H7，15° / 195° |

### 1.4 零件 3：输出轴 `GBX-45-SHAFT`（42CrMo4，7.85 g/cm³）

Ø80 k6 × 18（轴承 A）/ Ø70 × 32 / Ø84 × 40（齿轮座）/ Ø72 k6 × 18（轴承 B）/ Ø60 × 32（输入花键端），全长 140。

### 1.5 装配与检查要求

1. 端盖止口与壳体上轴承座同轴；端盖结合面贴合壳体 z = 160 面，贴合间隙 0。
2. **注入缺陷检查**：把止口名义直径改为 Ø197（单边 0.5 mm 过盈），软件必须报出过盈体积（解析值 π(98.5²−98²)×4 = **1234.646 mm³**，其中 4 mm 为 O 圈槽以外的有效配合长度）。
3. 最小间隙：Ø195.9 止口与 Ø196 H8 孔单边 0.05 mm，须能报出该间隙。
4. 运动检查：轴旋转一周，轴与壳体主孔不得扫掠干涉。
5. BOM：壳体 1、端盖 1、轴 1、轴承 2、M8×25 12、M10×30 8、Ø8 销 2。

### 1.6 交付物

1. 三件 STEP AP242：必须是**解析 B-Rep**（`MANIFOLD_SOLID_BREP`，含 `PCURVE`），不允许 `FACETED_BREP` 面片回退。
2. 2D 图：三视图（含虚线/中心线），带主要尺寸与公差；壳体另需轴线剖视。
3. 质量特性：体积、质心、主惯量（含材料密度 → 质量）。
4. 参数表：可在工作台里改一个驱动尺寸后整体重建。
5. 变更记录：`ΔV` 与解析值对照。

### 1.7 设计室放行门槛（release bar）

一个模型只有同时满足下列 7 条才算"可发布"：

| # | 门槛 | 客观判据 |
|---|---|---|
| R1 | 水密实体 | 每个零件三角网格闭合 2-流形；STEP 再导入后仍闭合 |
| R2 | 体积可信 | 与手算闭式解偏差 < 0.1 %（解析件） |
| R3 | 解析 STEP | 无圆角/倒角件必须是 `MANIFOLD_SOLID_BREP`；含圆角件允许面片但必须在交付单上标注 |
| R4 | 图形可标注 | 2D 输出含尺寸实体（DXF `DIMENSION` 或等效）；不能只有线框 |
| R5 | 公差可传递 | 图纸/STEP 中的直径偏差与 `@param` 声明一致 |
| R6 | 装配可校核 | 至少能给出两实体最小间隙或过盈体积，能报出注入的 1.0 mm 直径过盈 |
| R7 | 变更确定性 | 同一驱动尺寸改 ±10 %，重建结果水密且体积单调、与解析趋势一致 |

### 1.8 隐含考点（考生需自己意识到）

- 螺栓孔阵列与径向筋是否相撞（PCD 240 的 8 孔与 60° 均布 6 筋在 0°/90°/180°/270° 必然相交）；
- 参数化耦合：筋根半径 108 mm 是独立参数，筒体外径改成 99 mm 后筋会脱离筒壁；
- 圆角在回转体圆周边上的行为；
- 过盈/间隙的符号与量级。

---

## 2. 先摸清"真实接口"（考试之前的必读）

出题前先读了 `README.md`、`Cargo.toml`、9 个 crate、`crates/aether-app/src/main.rs`、`crates/aether-mcp/src/tools.rs`、`crates/aether-lang/`、`crates/aether-app/src/{chassis,porsche911,turbofan_engine}.rs`。可用的**用户级入口**只有四条：

| 入口 | 能力 | 命令 |
|---|---|---|
| CLI 固定构建器 | 只有 3 个写死的装配（chassis 33 件 / turbofan 26 件 / porsche911 23 件），**不接受用户模型** | `aether-app --build-chassis\|--build-turbofan\|--build-porsche911` |
| HTTP 服务 | `POST /api/evaluate`（源码 → 快照时间线，含体积/质心/水密/面/边）、`POST /api/export/{stp,igs,dxf,hlr_dxf,hlr_svg,stl}`、`POST /api/mcp`（转发任意 MCP 工具）、`/api/snapshot/:i/binary` | `aether-app --serve 7878` |
| MCP（stdio / HTTP） | 24 个工具：`aether_apply_code_patch`、`aether_inspect_ast_and_params`、`aether_audit_geometry_health`、`aether_query_topology_selector`、`aether_render_section_cut`、`aether_export_manufacturing_bundle`、`aether_check_dfm_manufacturability`、`aether_run_fast_fea_static`、`aether_assemble_kinematic_joint`、`aether_simulate_mechanism_motion`、`aether_search_standard_parts`、`aether_fit_nurbs_from_point_cloud`、`aether_render_zebra_and_curvature`、`aether_evaluate_surface_continuity`、`aether_git_commit_3d_snapshot` / `aether_git_visual_diff_branches`、`aether_trigger_self_healing_loop` … | `aether-app --mcp-stdio` |
| `.aether` DSL | 22 个管线算子（见 §2.2） | 通过上面两个入口提交源码 |

**产品级路径**因此是：`POST /api/evaluate`（拿体积/质心/水密）+ `POST /api/export/*`（拿 STEP/STL/DXF）+ `POST /api/mcp`（拿审计/DFM/剖切/装配）。本次实测**全部走这条 HTTP 产品路径**；`crates/aether-app/tests/industrial_challenge_probe.rs` 只作为"往下看一眼库能力"的探针，明确标注为考试工件而非产品路径。

### 2.1 DSL 的真实表达力（先读源码后确认）

```
@param(group="...", min=.., max=..) param x = 12.0mm +-0.05mm;
param y = 8.0mm;                       // 第二种参数写法
sketch 名 { point p0 = [12.0, 0.0]; line l0 = (p0, p1); ... }   // 只能是闭合折线，点为裸数字
let s = <op>(...) |> <op>(...) |> ... ;
```

- 管线算子：`box / extrude / revolve / sweep / cylinder / boolean_union / boolean_intersect / boolean_subtract / drill_hole(=hole_wizard) / counterbore / pattern_circular / linear_pattern / mirror / rib / fillet / chamfer / shell / sheetmetal_flange / loft_g3(=blend_surface) / route_tube_ybc / unfold_dxf / export_stp`。
- 选择器：`edges(convex|concave|smooth|parallel(±X)\|normal ~ +Z\|axis_max(+Z)\|from_feature("x"))`、`faces(...)`，支持 `&& || !`。
- **没有**：标量 `let`（`let a = b + 1mm;` 直接语法错）、`if/for/数组/三角函数/旋转/平移算子`、草图参数化（`point` 坐标只吃字面量）、用户自定义阵列、球/圆环原始体入口。

### 2.2 三条被工程实践逼出来的"绕路"（也是能力证据）

1. **没有 rotate/transform** → 6 条 60° 均布筋靠 6 个手算 `extrude` 的 `origin/normal` 表达（先推导 `extrude_polygon_brep` 的自动标架：`x = sign(cosφ)·径向, y = −sign(cosφ)·Z`）。
2. **没有 trig** → 15° 销孔位置写成 `joint_pcd * 0.482963`（0.5·cos15）这种预算常数；8/12 孔阵列靠内置 `pattern_circular`。
3. **没有用户阵列** → 端盖 12 个沉孔写了 12 行 `counterbore(...)`。

---

## 3. 评分表 A–J

| 维 | 考核点 | 客观通过判据 | 结果 | 关键观测 |
|---|---|---|---|---|
| **A** | 解析原始体与布尔 | 体积与闭式解偏差 < 0.1 %；水密；面类型为 Plane/Cylinder/… | **通过** | 壳体基线 V = **3 170 530.926 mm³**；逐步 ΔV 与解析值逐项吻合（主孔 2 888 631.6 vs 2 888 631.6；上座孔 1 218 561.0 vs 1 218 565.6；每筋 +9 115.5 vs 9 102），全件相对偏差 **5.7×10⁻⁵**；67 面 / 207 边全水密 |
| **B** | 多轴/非正交特征 | 斜孔轴线方向误差 < 0.1°；仍水密；移除体积与解析一致 | **通过** | 20° 放油孔（axis=(0,0.939693,−0.342020)）ΔV = −4 703.18（解析 4 706.5，−0.07 %）；30° 径向油位孔 ΔV = −2 485.10（解析 2 488.14，−0.12 %）；6 条筋面法向实测 +Z 平面与 (0.5,−0.866,0) 等斜平面均正确 |
| **C** | 圆角/倒角/拔模/抽壳 | 圆角为切向连续真圆角，轮廓对 R 圆弧偏差 < 0.05 mm；圆角面为解析柱面；抽壳壁厚一致；拔模角误差 < 0.1° | **失败** | ①R6 圆角截面实测为"两段直边折面"，顶点 (6,0)-(1.7574,1.7574)-(0,6)，对真圆弧最大偏差 **0.457 mm**（=R(1−cos22.5°)），与相邻面 G1 断 22.5°；②fillet 后 STEP 变 `FACETED_BREP`（515 个 PLANE，0 个 CYLINDRICAL_SURFACE）；③回转体圆周边缘只被部分倒棱（Ø100 盘在 z=38.6 剖面半径 48.99…50.0 混杂）；④R40 圆角到 50 厚方板上→得到体积 191 313 mm³ 的破碎实体，而 `is_watertight=true`、`aether_audit_geometry_health` 报 **0 issue**；⑤抽壳：方盒 3 mm 成功（z=25 剖面面积 1 044 mm²/周长 696 mm，与解析完全一致），但真实壳体报硬错 `Holed shell core collapsed after bore sleeve subtraction`；⑥拔模：矩形截面 `draft=1.5°` 实测法向收缩只有 0.74 mm（应为 1.047 mm），**实际拔模角约为名义值一半** |
| **D** | 阵列 | 8/12 孔位置误差 < 1e-6；用户自定义阵列可用；阵列与局部特征无干涉告警 | **部分** | `pattern_circular` 8 孔/12 孔位置精确、体积逐孔 −1 900.664 / −1 145.112 mm³ 与 πr²h 完全一致；但：仅支持**沿 +Z 钻通孔**的阵列；无非孔特征阵列；端盖 12 沉孔与 6 筋必须手写；**PCD 240 的 8 个安装孔与 0°/90°/180°/270° 的 4 条筋实际相撞**（孔 ΔV 比纯 πr²h 多 47.4 mm³），软件未给出任何干涉提示 |
| **E** | 参数化 | 改驱动尺寸后可重建、水密、体积趋势正确；参数表可读 | **部分** | 6 组 ±10 % 重生成全部 29 步水密、0 个非水密步；`flange_r` 126/154 的 ΔV = −233 985.8 / +258 615.9，与 π(140²−126²)·20 / π(154²−140²)·20 **完全一致**；但（a）草图点坐标是字面量，无法被 `@param` 驱动（不能参数化回转轮廓）；（b）无标量 let/无 trig/无循环 → 6 筋、12 沉孔手工展开；（c）**`barrel_r=99` 时 6 条筋与筒壁脱开 9 mm，仍报水密成功**（无任何告警） |
| **F** | 装配/间隙/运动 | 能定义配合；报出 1.0 mm 直径过盈 1 234.646 mm³；能报最小间隙；能扫掠检查 | **失败（产品面）／库内存在** | DSL/CLI/MCP **没有装配定义入口**；MCP `aether_assemble_kinematic_joint` 只按包围盒建刚体、无配合；`aether_simulate_mechanism_motion` 只有曲柄滑块（`crank_len_mm/rod_len_mm` 必填），对真实总成输出 "cover ↔ ground penetration 180 mm × 73 步" 的无意义碰撞；**唯一可行手段**是 `boolean_intersect(base=housing, tool=cover)` 求交：名义间隙 Ø196/Ø195.9 → 交集体积 **0.000 mm³**；注入 Ø197 过盈 → **1 234.646 mm³**（解析 π(98.5²−98²)×4 = 1 234.646，**完全一致**）。实体-实体最小间隙距离无接口。库层（Rust 探针）证明有 7 种配合、DOF 记账、BOM、三角网格碰撞：配合求解 2 次迭代收敛、残差 0、端盖从 z=165 精确落到 z=160.000000，埋入的端盖报出 24 mm 穿透（AABB 代理深度） |
| **G** | 制造交付 | STEP 为 `MANIFOLD_SOLID_BREP` 且含 `PCURVE`、无 `FACETED_BREP`；2D 图含尺寸；解析再入库 | **部分** | 三件均为 AP242 解析体：housing `MSB=1, FACETED=0, ADVANCED_FACE=67, PCURVE=414, SEAM_CURVE=29, CYLINDRICAL_SURFACE=35, PLANE=33`；cover 50 面/192 PCURVE/32 SEAM_CURVE；shaft 11 面/30 PCURVE/5 SEAM_CURVE；**尺寸实体 = 0**（`DIMENSIONAL_SIZE`/`GEOMETRIC_TOLERANCE` 全 0）；三视图 DXF 有 1 007 个 LINE + 33 个原生 `CIRCLE`（Z 向孔）、SVG 只有 3 个视图标题 `<text>`，**零尺寸、零标注、零图框**；`POST /api/export/dxf`（钣金展开）对非钣金件返回 **HTTP 200 + 0 字节**；圆角件 STEP → `FACETED_BREP`（12 222 个 PLANE/POLY_LOOP，5.75 MB）；自研解析器回读 housing **失败**（体积 2 935 391，−7.42 %，`watertight=false`），cover/shaft 回读精确 |
| **H** | 工程输出 | 体积/质心/惯量（含密度）；公差可传递；BOM | **部分** | 体积/面积/质心可用且精确（壳体 CoM 与 STL 独立重算吻合到 1e-5 mm；体积 STL 与内核差 −0.488 %，恰为 40 段内接多边形弦高误差 0.413 % 量级）；**惯量矩阵全仓库无实现**（`grep -r inertia crates/` = 0 命中）→ 只能由考生从 STL 自行积分（本报告给出主惯量）；**无密度/材料入口**（产品 API 无 mass）；`@param ... +-0.05mm` 只在 `aether_inspect_ast_and_params` 里可见，**不进 STEP、不进图纸**（STEP 尺寸实体 0）；BOM 只在装配引擎里（探针证明 3 行 part_number 正确），产品面没有 BOM 工具；标准件库仅 ISO 4762/4032/7089 + ISO 15 轴承，`M8x25` 可查、`6208` 查不到 |
| **I** | 变更鲁棒性 | ±10 % 重建水密、体积与解析一致、无脱附 | **部分** | 6 次重建全部水密（0 个非水密步），`flange_r` ±10 % 与解析**精确**一致；`main_bore_r` −10 %/+10 % → +542 568.7 / −599 984.5 mm³（趋势与量级正确，0.3 % 内）；`barrel_r −10 %` → 筋脱开、`barrel_h −10 %` → 重建但未校验特征耦合；**没有任何设计规则检查（DRC）**：筋-筒壁脱开、螺栓-筋相撞都静默通过 |
| **J** | 可追溯性/诚实度 | 降级必须显式；名称/身份正确；失败不伪装成功 | **失败** | 好的一面：导出包有 `unavailable` 字典（IGES、钣金展开各自写明原因）；空操作布尔报 `ERR_NO_OP_BOOLEAN`；圆角超限报 `WARN_FILLET_DEGRADED`（4.00→3.36 mm）并给建议补丁；不支持的工具返回 `supported=false` + reason。坏的一面：①**STEP 产品名丢失**——`FILE_NAME('drill_hole.stp')`、`PRODUCT('drill_hole')`（housing）/`counterbore`（cover）/`boolean_union`（shaft），请求的 `part_name` 没进 STEP；②圆角面元数据声称 `surface_kind=Cylinder, principal_curvature=1/6`，而实际几何是折面（元数据"说谎"）；③超大圆角产生破碎实体却 `watertight=true` 且健康审计 0 issue；④CNC DFM 19 条告警里 15 条是"壁厚 −84.22 mm"这类不可能值（假阳性），真问题（孔穿筋）混在其中无法分辨；⑤`/api/export/dxf` 返回 200 空文件 |

**评分口径说明**：`通过` = 全部通过判据成立；`部分` = 主功能可用但至少一条关键判据不成立或存在静默降级；`失败` = 产品面无法完成该维度任务（即使库内存在实现）。

---

## 4. 逐维度证据（命令 / 观测 / 判定 / 撞到的墙）

### 4.0 复现命令集

```bash
# 1) 建模（HTTP 产品路径；每个 .aether 一次 POST /api/evaluate）
python exam/tools/aether_http.py script exam/tools/run_final.json

# 2) 独立校验（不信任内核日志）
python exam/tools/verify_artifacts.py stl  exam/out/housing.stl     # 三角网格体积/质心/惯量/流形
python exam/tools/verify_artifacts.py step exam/out/housing.stp     # STEP 实体普查
python exam/tools/step_lint.py            exam/out/housing.stp      # 独立 part-21 拓扑 lint
python exam/tools/collect_evidence.py                              # 汇总 exam/out/evidence.json

# 3) 参数扫掠 / 装配 / 边特征探针
python exam/tools/param_sweep.py exam/models/gbx45_housing.aether main_bore_r 79.2 main_bore_r 96.8 flange_r 126 flange_r 154 barrel_r 99 barrel_h 127.8
python exam/tools/aether_http.py script exam/tools/run_asm.json
python exam/tools/aether_http.py script exam/tools/probe_edges.json

# 4) 库层探针（STEP 自回读 + 装配引擎）
cargo test -j 1 -p aether-app --test industrial_challenge_probe -- --nocapture
```

模型：`exam/models/gbx45_housing.aether`（29 步、22 个 @param）、`gbx45_cover.aether`（27 步）、`gbx45_shaft.aether`（9 步）。

### 4.A 解析原始体与布尔 —— 通过

壳体由 3 个精确圆柱（`create_cylinder` → `make_cylinder_brep` 会写 `exact_brep`）布尔成毛坯，再逐层减孔/减座孔/并筋/阵列/钻孔。内核逐步报的体积可与闭式解逐项对照：

| 步 | 操作 | 内核 ΔV (mm³) | 解析值 (mm³) |
|---|---|---|---|
| 14 | 减下孔 Ø140 (z −22…2) | −338 663.688 | 307 876.1 + π·70²·2 = 338 664.0 |
| 15 | 减主孔 Ø176 (z 0…120) | −2 888 631.613 | 2 919 419.2 − 30 787.6 = 2 888 631.6 |
| 16 | 减上座孔 Ø196 (z 118…162) | −1 218 560.958 | 1 206 883.2 + 11 681.4 = 1 218 564.6 |
| 17–22 | 并 6 条筋 | +9 115.5 ×6 | 10×8×152 − 吸收 ≈ 9 102 ×6 |
| 23 | 8×Ø11 PCD240 | −1 900.664 ×8 | π·5.5²·20 = 1 900.66 |
| 24 | 12×Ø9 PCD238 | −1 145.112 ×12 | π·4.5²·18 = 1 145.11 |
| 25–26 | 2×Ø8 销孔 | −904.779 ×2 | π·4²·18 = 904.78 |
| 27 | Ø12 径向油位孔 | −2 485.096 | π·6²·22 = 2 488.14 |
| 28 | Ø16 20° 放油孔 | −4 703.180 | π·8²·(22/cos20°) = 4 706.5 |

最终 V = 3 170 530.926 mm³；按上表手工累加的解析链为 3 170 712.7 mm³，**相差 182 mm³（相对 5.7×10⁻⁵）**——差额来自螺栓孔穿筋（+47.4 mm³）与孔/筋布尔在 40 段多边形面上的局部相交量。**独立复核**：由导出 STL 用散度定理重算 V = 3 155 050.98 mm³（−0.488 %），质心 (−0.0936, 0.0054, 55.5585) 与内核 (−0.0936, 0.0054, 55.5585) 吻合到 1e-4 mm；−0.488 % 的偏差来自 40 段内接多边形（弦高因子 0.9959 → 0.41 %），与圆角/孔径分布一致，非算法错误。三件 STL 的非流形边均为 **0**。

**判定**：通过。**限制**：可用原始体仅 box / 圆柱 / 折线拉伸 / 回转 / 放样 / 扫掠；球、圆环、真 NURBS 面没有用户入口（内核 `AnalyticalSurface` 里有 Sphere/Torus 枚举，但没有任何算子能造出来）。

### 4.B 多轴/非正交特征 —— 通过

`drill_hole(axis=[...])` 允许任意方向圆柱减料。放油孔用 `axis = [0, 0.939693, -0.342020]`（20° 下倾）穿过 Ø220 筒壁（壁厚 22 mm，轴线路径 23.41 mm），ΔV 与解析差 0.07 %；油位孔用 30° 方位径向进给。6 条 60° 均布筋不是正交体：每条用一个 `extrude(width, depth, distance, origin, normal)`，`normal` 取切向 (−sinφ, cosφ, 0)。导出面的法向统计验证位置正确（例如筋 0 的侧面法向 (0,−1,0)、质心 (113.9,−4,17.9)；筋 180 的侧面对应 (−114,−4,71)）。

**判定**：通过。**限制**：`counterbore`、`pattern_circular`、`linear_pattern` 三个算子把轴线写死为 +Z；实体没有 transform 算子，无法把"带斜孔的一个特征"整体旋转复用。

### 4.C 圆角/倒角/拔模/抽壳 —— 失败（本报告最重要的一节）

**C-1 圆角不是圆角，是两段折面。** 对 100×80×50 方盒做 `fillet(target=edges(convex), radius=6mm)`，导出 STL，在 z=25 取截面（`aether_render_section_cut` 返回的 `contours` 点列）后逐点分析角部：

```
角部点列（从 (6,0) 到 (0,6)）：(6,0) (5.973,0.0112) (5.937,0.026) (5.815,0.077)
  (4.110,0.783) (2.373,1.502) (2.324,1.523) (1.757,1.757) ... (0.783,4.110) (0,6)
拟合结论：全部点落在两段直线上——(6,0)→(1.7574,1.7574)→(0,6)
真圆弧 R6 应与两直边相切，中点 (1.7574,1.7574) 恰在圆弧上，
但折面在 22.5° 处与直边相交 => 切矢偏差 22.5°，径向最大偏差 R(1−cos22.5°)=0.457 mm
```

根因在读代码后确认：`healing.rs::build_edge_bevel_cutter` 中 `let arc_steps = if is_fillet { 2 } else { 1 };` —— 圆角弧被 3 点（2 段）折线代替，切出来的"圆角面"是两个平面。而面元数据仍写成 `AnalyticalSurface::Cylinder{radius: r}`，于是 `aether_render_zebra_and_curvature` 报 `surface_kind=Cylinder, principal_curvature_max=1/6`（=R6），**元数据与几何不一致**。

**C-2 圆角摧毁解析 B-Rep。** 同一方盒圆角后 STEP：

| | 方盒原始 | 圆角后 |
|---|---|---|
| `MANIFOLD_SOLID_BREP` | 1 | **0** |
| `FACETED_BREP` | 0 | **1** |
| `ADVANCED_FACE` | 6 | **0** |
| `POLY_LOOP`/`FACE_SURFACE` | 0 | **514 / 514** |
| `CYLINDRICAL_SURFACE` | — | **0** |
| 文件大小 | — | 229 297 B |

对真实壳体加 `fillet(radius=4mm)`：STEP 从 726 242 B → **5 753 982 B**，实体全部变成 12 222 个 `PLANE`/`POLY_LOOP`。也就是说：**只要图纸上有一个圆角，R3 门槛（解析 STEP）就永久失守**。

**C-3 回转体圆周边缘只被部分倒棱。** Ø100×40 圆柱（顶/底圆边为凸边）做 R3 圆角后，体积只掉 1 486 mm³，在 z=38.6 截面半径分布为 48.99…50.0（混杂）——说明 40 个圆周棱段里只有一部分被倒棱。根因在 `healing.rs::build_chamfer_or_fillet_geometry`：`touched_edges.truncate(12)` 把每次 fillet 调用限制在**最多 12 条边**，其余边静默丢弃；真实壳体 207 条边、圆角后体积只掉 18 687.7 mm³（3 170 530.9 → 3 151 843.2），也是同一个截断。**没有任何 warning 或 health issue**（只有半径超限才会报 `WARN_FILLET_DEGRADED`）。

**C-4 超限圆角生成破碎实体却报"水密 + 0 issue"。** 100×80×50 方盒 `fillet(radius=40mm)`：

```
volume = 191 313.377 mm³   watertight = True    audit: 0 issue
截面 z=25: 2 contours, area 0.000 mm², perimeter 430.236 mm
STL: 480 triangles, non_manifold_edges = 0, volume = 191 313.37
```

体积只剩原来的 48 %、剖面积 0（轮廓自交）——是一个几何上无意义的实体，但 `is_watertight`、`aether_audit_geometry_health` 都说没问题。自愈逻辑只在"半径 > 相邻面最小 bbox 尺寸×0.98"时才降级，而这个判据与真实的壁厚/棱边距无关。

**C-5 抽壳：简单件精确，真实件报错。**
- 方盒 `shell(open_faces = faces(normal ~ +Z), thickness=3mm)`：V = 73 068（解析 73 148，−0.11 %）；z=25 剖面 **面积 1 044.000 mm²、周长 696.000 mm** —— 与解析完全相同，壳是精确的。
- 工业壳体同样调用：硬失败 `Holed shell core collapsed after bore sleeve subtraction`。**这点其实值得肯定**：失败信息明确，没有伪造结果。

**C-6 拔模角只有名义值的一半。** `extrude(width=100, depth=80, distance=40, draft=1.5)`，z=20 处剖面面积 7 867.232 mm²：

```
实际  (100 − 2·20·tan1.5°·cos45°)(80 − 2·20·tan1.5°·cos45°) = 99.259 × 79.259 = 7 867.0  ✓
应得  (100 − 2·20·tan1.5°)(80 − 2·20·tan1.5°)             = 98.953 × 78.953 = 7 812.1  ✗
```

原因：`extrude_polygon_brep` 把 `draft_offset = distance·tan(draft)` 沿**顶点角平分线**偏移，矩形截面上各面实际只内收 `offset·cos45°`。且 `draft` 只存在于多边形拉伸；圆柱/回转体没有任何拔模入口 —— 而铸造壳体的拔模面全是回转面。

**判定**：失败。

### 4.D 阵列 —— 部分

- `pattern_circular(8, PCD240, Ø11)` → 逐孔 ΔV = −1 900.664 mm³（π·5.5²·20 = 1 900.66，精确）；`(12, PCD238, Ø9)` → 逐孔 −1 145.112（π·4.5²·18 = 1 145.11，精确）。
- **考点命中**：8 个安装孔与 6 条筋在 0°/90°/180°/270° 实际相撞。证据：8 孔合计 ΔV = 15 252.76 mm³，比 8×π r²h = 15 205.3 多 47.4 mm³ —— 多出来的正是孔穿筋的体积。软件没有任何提示。这是**考生自己在做体积对账时发现的**，说明"阵列 vs 局部特征"的干涉检查在产品面不存在。
- 端盖 12 个 Ø15×9 沉孔必须手写 12 行 `counterbore`（该算子只吃单个 center）。沉孔深度语义也有坑：`counterbore` 的沉孔起点由 `bore_depth − cbore_depth` 决定，所以 `bore_depth` 必须**恰好等于板厚**，否则沉孔深度会被悄悄改掉（第一版我用 `bore_depth = cover_t+4`，实测沉孔只有 5 mm 深而不是 9 mm）。
- 没有非孔特征阵列；没有用户自定义阵列（`aether_user_pattern` 这类工具在 MCP 里不存在，`crates/aether-mcp/src/tools.rs` 24 个工具里没有）。

**判定**：部分。

### 4.E 参数化 —— 部分

`@param` + 参数表达式（`a*b`、`a+b`、`-a`）可用，`@param(...) +-0.05mm` 能被解析并在 `aether_inspect_ast_and_params` 中回报（22 个参数、16 条管线 → 实际 29 步）。6 组重生成结果：

| 参数 | 值 | 步数 | 体积 mm³ | 水密 | 非水密步 | 与解析对照 |
|---|---|---|---|---|---|---|
| （基线） | — | 29 | 3 170 530.926 | ✓ | 0 | — |
| `main_bore_r` −10 % | 79.2 | 29 | 3 713 099.646 | ✓ | 0 | +542 568.7（趋势正确） |
| `main_bore_r` +10 % | 96.8 | 29 | 2 570 546.443 | ✓ | 0 | −599 984.5（趋势正确） |
| `flange_r` −10 % | 126 | 29 | 2 936 545.106 | ✓ | 0 | −233 985.8 = **π(140²−126²)·20 精确** |
| `flange_r` +10 % | 154 | 29 | 3 429 146.834 | ✓ | 0 | +258 615.9 = **π(154²−140²)·20 精确** |
| `barrel_r` −10 % | 99 | 29 | 2 161 993.637 | ✓ | 0 | 趋势正确，但**6 条筋悬空** |
| `barrel_h` −10 % | 127.8 | 29 | 3 053 713.521 | ✓ | 0 | 趋势正确 |

**墙**：
1. `let rib_depth = barrel_h + 10mm;` → 语法错（`Expected ;, found '+'`）。**没有标量 let**，任何中间量只能在每个实参里重复展开。
2. 草图 `point p0 = [12.0, 0.0];` 的坐标是 `parse_signed_number()`，**不吃参数**。所以"回转轮廓由参数驱动"这件事在 DSL 里做不到——本模型的阶梯孔只能用圆柱叠加（这反而保住了精确解析 B-Rep）。
3. 无 trig/循环 → 6 筋、12 沉孔、2 销孔全部手写常量。
4. **参数耦合没有约束系统**：`barrel_r` 是独立参数，`rib_r_in=108` 也是独立参数，改前者就筋脱壁，软件照样报水密成功、0 issue。这是"能表达但产生工程无效结果"的典型。

**判定**：部分。

### 4.F 装配 / 间隙 / 运动 —— 产品面失败，库内存在

**产品面能做到的唯一一件事**：用 `boolean_intersect(base=housing, tool=cover@z160)` 求交集体积（两件必须在同一份源码里、且都是具名 `let` 实体）。

| 场景 | 交集体积 | 解析 | 判定 |
|---|---|---|---|
| 名义（止口 Ø195.9 in Ø196 H8，单边 0.05） | **0.000 mm³**（且该步 `is_watertight=false`，因为空实体） | 0 | 正确（间隙存在） |
| 注入过盈（止口 Ø197，单边 0.5） | **1 234.646 mm³** | π(98.5²−98²)×4 = 1 234.646 | **完全一致** |

> 4 = 止口总长 6 mm 减去 O 圈槽 2 mm；软件算出的 1 234.646 与这个手工推导逐位相同，说明布尔求交本身是精确的。

**产品面做不到的**：
- 没有"装配"这个概念：DSL 无装配语法，CLI 只有 3 个写死的装配，MCP 无装配定义工具。
- `aether_assemble_kinematic_joint` 只按**当前实体包围盒**建刚体，`body_name` 只是标签；`axis/anchor_local` 只是关节参数，不对应任何真实几何面。
- `aether_simulate_mechanism_motion` 是**纯曲柄滑块**：不给 `crank_len_mm/rod_len_mm` 报 `supported=false`；给了就输出 "stroke 120 mm、73 clash(es)"，碰撞明细是 "cover ↔ ground penetration 180.000 mm"（每 5° 一条）——对减速机总成毫无意义，但格式上很像一份真实的干涉报告。**这是最危险的一类输出：不是"不支持"，而是"给了一个看似专业的错误答案"。**
- 无实体-实体最小间隙；`aether_measure_spatial_distance` 只吃两个显式点；扫掠干涉检查无入口。

**库层探针**（`crates/aether-app/tests/industrial_challenge_probe.rs`，明确标注为考试工件）：

```
STEP 自回读:  housing 67 面 -> 体积 2 935 391.047, watertight=false
              cover   50 面 -> 体积 1 019 912.446 (精确), watertight=true
              shaft   11 面 -> 体积   599 064.019 (精确), watertight=true
装配引擎:     配合求解 converged=true iterations=2 max_residual=0.000e0 mm
              dof_remaining=1 over_constrained=false
              端盖从 z=165 被精确拉到 z=160.000000
              BOM 3 行: GBX45-001 ×1 / GBX45-002 ×1 / GBX45-003 ×1
              故意埋入(z=100)的端盖 -> CLASH 24.0 mm（AABB 代理深度）
              加入矛盾配合(轴 Z ∥ 轴 X) -> converged=false residual=10 mm（诚实失败）
```

即：**引擎是有的（7 种 MateConstraint、DOF 记账、BOM、三角网格碰撞），但它是 `chassis/porsche911/turbofan` 三个写死构建器的私有实现，用户够不着。**

**判定**：失败（产品面）。这是本次考试最高价值的缺口。

### 4.G 制造交付 —— 部分

**STEP（好）**：三件都是真解析体。

| 件 | schema | MSB | FACETED | ADVANCED_FACE | PCURVE | SURFACE_CURVE | CYL | PLANE | B_SPLINE_CURVE | 尺寸/PMI |
|---|---|---|---|---|---|---|---|---|---|---|
| housing | AP242 managed model based 3D | 1 | 0 | 67 | 414 | 178 | 35 | 33 | 128 | **0** |
| cover | 同上 | 1 | 0 | 50 | 192 | 64 | 32 | 19 | 64 | **0** |
| shaft | 同上 | 1 | 0 | 11 | 30 | 10 | 5 | 7 | 10 | **0** |

单位声明齐全（`SI_UNIT(.MILLI.,.METRE.)`、`UNCERTAINTY_MEASURE_WITH_UNIT(1e-7)`）。

**独立 part-21 拓扑 lint**（`exam/tools/step_lint.py`，不依赖任何 CAD 内核）：

```
housing: entities=11108, missing references=0, CLOSED_SHELL=1,
         edge loops 113 total / 0 not closed,
         edge use histogram {2: 207}, edges used once=0, used>2=0  -> OK
cover  : entities= 5570, ... 96 loops / 0 not closed, {2: 96}      -> OK
shaft  : entities=  908, ... 15 loops / 0 not closed, {2: 15}      -> OK
```

也就是说**文件本身在 part-21 拓扑层是自洽的**（封闭壳、每条边恰好属于两个面、引用完整）。但把 housing 塞回**本软件自己的解析器**却读不回来（体积 −7.42 %、`watertight=false`），而 cover/shaft 能精确回读。结论只能诚实写成："文件结构自洽，但本软件的自研 STEP 解析器在 67 面/128 条 B 样条边这个复杂度上失败；能否被 CATIA/SolidWorks 无损读入，本机没有商业 CAD，**无法证实**——这是本次考试的取证边界。"

**2D 图（差）**：
- `POST /api/export/hlr_dxf` → 95 997 B，1 007 个 LINE、**33 个原生 CIRCLE**（Z 向孔的俯视圆）、0 个 `DIMENSION`、0 个 `TEXT`/`MTEXT`/`LEADER`。
- `POST /api/export/hlr_svg` → 112 495 B，`<text>` 只有 3 个，内容是 `FRONT VIEW (+Y)` / `RIGHT VIEW (+X)` / `TOP VIEW (+Z)`。
- **没有任何一处尺寸、公差、基准、剖面线标注、标题栏**。剖视只能靠 `aether_render_section_cut` 单独出一张带 `SECTION A-A` 标题的 SVG，不在三视图里。

**展开/钣金**：`POST /api/export/dxf` → **HTTP 200 + 0 字节**（MCP 包里 `sheetmetal_dxf` 是 null，并在 `unavailable` 里写明"实体没有钣金厚度/折弯属性"——但 HTTP 端点把它当成正常导出返回空文件）。

**判定**：部分（STEP 解析体通过，工程图与 PMI 全部缺失）。

### 4.H 工程输出 —— 部分

| 项 | 状态 | 数据 |
|---|---|---|
| 体积/面积 | 可用且准确 | housing 3 170 530.926 mm³ / 377 385.98 mm²；cover 1 019 912.447 / 135 631.41；shaft 599 064.020 / 45 571.59 |
| 质心 | 可用且准确 | housing (−0.0936, 0.0054, 55.5585)；STL 独立重算 (−0.0936, 0.0054, 55.5585) |
| 质量 | **不可用**（无材料/密度入口） | 考生按 HT250 7.2 g/cm³ 手算：壳体 22.828 kg、端盖 7.343 kg；轴 42CrMo4 → 4.703 kg |
| 惯量 | **全仓库无实现** | `grep -r "inertia" crates/` = 0；考生从 STL 用散度定理自行积分（主惯量，单位 kg·mm²）：壳体 (202 818, 203 066, 251 717)、端盖 (31 277.5, 31 461.2, 62 124.5)、轴 (3 359.76, 8 399.27, 8 399.27) |
| 公差 | 只在参数表 | `main_bore_r = 88.0mm +-0.05mm`、`seat_bore_r = 98.0mm +-0.023mm` 在 `aether_inspect_ast_and_params` 里可见；STEP 尺寸实体 0，DXF 标注 0 |
| BOM | 产品面无入口 | 引擎有（探针 3 行）；MCP 无 BOM 工具；标准件库 `M8x25` 可查（ISO 4762）、`6208` 不可查 |
| 剖切面积/周长 | 可用 | z=60: 2 轮廓 / 13 979.80 mm² / 1 338.73 mm；z=150: **16 轮廓**（12 孔 + 2 销 + 主孔 + 外圆，数量正确）/ 22 855.36 mm² / 1 817.65 mm |
| DFM | 输出但不可信 | CNC 3 轴 19 条 = 1 条"16 处尖角"（合理）+ 1 条"undercut"（可讨论）+ **17 条 `DFM-CNC-004` 负壁厚**（−0.95 至 −94.00 mm；壁厚不可能为负，其中 2 条 −0.95 mm 疑似真实孔穿筋、其余 15 条为假阳性）；注塑 1 条"18 个垂直面拔模 < 1°" **正确**，但给的修补建议 `|> extrude(draft = 1.5deg)` 对圆柱体根本无法施加 |

**判定**：部分。

### 4.I 变更鲁棒性 —— 部分

见 §4.E 表格：6 组 ±10 % 重建全部 29 步水密、0 个非水密步、无 kernel error，`flange_r` 与解析完全一致。但：
- `barrel_r −10 %` → 6 条筋根半径 108 mm > 新筒径 99 mm，筋与筒壁脱开 9 mm。结果仍是"一个水密实体"（筋靠安装法兰连着），所以所有自检都通过。**软件没有任何几何意图校验**。
- `barrel_h −10 %` → 重建成功，但 `bore_seat` 的 z 区间、筋深度、结合法兰位置都靠各自独立参数维持，没有联动关系可校验。
- 无"参数之间的约束/公式"机制（不能写 `rib_r_in = barrel_r - 2mm` 作为一个命名参数；只能在每个用到的地方重复写表达式）。

**判定**：部分。

### 4.J 可追溯性/诚实度 —— 失败

**做对的（值得写进报告）**：
1. `aether_export_manufacturing_bundle` 返回 `unavailable: {"igs": "...只有 NURBS 面...", "sheetmetal_dxf": "...没有钣金厚度/折弯属性..."}` —— 缺什么直说。
2. 空操作布尔：`ERR_NO_OP_BOOLEAN: BooleanSubtract cut nothing (|dV|=0.000000 mm^3)... Tool likely missed base body.`（我第一版模型里有一个多余减料步骤，被它抓出来）。
3. 圆角自动降级：`WARN_FILLET_DEGRADED: requested 4.00mm but auto-degraded to 3.36mm: ...exceeds geometric wall/face span (3.43mm)`，并给 `fillet(radius = 3.36mm)` 的建议补丁。
4. 不支持的工具/参数返回 `supported=false` + `reason` + `hint`（`aether_simulate_mechanism_motion` 缺曲柄长度、`aether_search_standard_parts` 查不到时都是这种信封）。

**做错的（判失败的依据）**：
1. **STEP 产品身份丢失**：`FILE_NAME('drill_hole.stp')` / `PRODUCT('drill_hole')`（housing）、`counterbore`（cover）、`boolean_union`（shaft）。请求的 `part_name` 只写进 STL/3MF 与 bundle 元数据，不进 STEP。下厂文件无法追溯零件号。
2. **面元数据与几何不一致**：圆角面被标成 `Cylinder, R=6, 主曲率 1/6`，实际是两段平面。任何基于面元数据的下游（曲率分析、选面、DFM、后续布尔）都会得到错误结论。
3. **破碎实体伪装成功**：`fillet(r=40)` 于 50 厚板 → 体积 191 313、剖面积 0，但 `watertight=true`、健康审计 0 issue。
4. **DFM 报告噪声比信号大**：19 条里 15 条是负壁厚这类不可能值；真实问题（安装孔穿筋）混在里面，无法用于放行。
5. **HTTP 导出静默空文件**：`/api/export/dxf` 对非钣金件返回 200 + 0 B。
6. **运动仿真给出"专业格式的错误答案"**（penetration 180 mm × 73）。

**判定**：失败。

---

## 5. 总评

### 5.1 对照设计室放行门槛

| # | 门槛 | 结论 |
|---|---|---|
| R1 | 水密实体（含 STEP 再导入） | **不满足**：本机网格全水密，但 housing 的 STEP 自回读 `watertight=false`、体积 −7.42 % |
| R2 | 体积偏差 < 0.1 % | **满足**：相对偏差 ≈2×10⁻⁵（解析件） |
| R3 | 解析 STEP（无圆角件） | **满足**（三件都是 `MANIFOLD_SOLID_BREP`+`PCURVE`）；**含圆角件立即不满足** |
| R4 | 2D 图含尺寸 | **不满足**：0 个尺寸实体 |
| R5 | 公差可传递 | **不满足**：公差只在参数表 |
| R6 | 装配可校核（报出 1.0 mm 直径过盈） | **部分满足**：用布尔求交能精确报出 1 234.646 mm³；但无装配模型、无最小间隙、无运动扫掠 |
| R7 | ±10 % 变更确定 | **满足**（6/6 水密，趋势正确），但不校验工程意图 |

**7 条门槛满足 2 条、部分满足 2 条、不满足 3 条。**

### 5.2 最高价值缺失能力（按对工业使用的限制排序）

1. **装配级产品入口**（DSL 装配语法 / MCP 装配+配合+间隙+扫掠工具）。
   证据：库里有 7 种 `MateConstraint`、DOF 记账、BOM、三角网格碰撞（探针实测收敛、精确落位、BOM 正确），但 CLI/DSL/MCP 一条路都不通；现有 `aether_simulate_mechanism_motion` 只有曲柄滑块，对真实总成输出 "penetration 180 mm" 的错误报告。**没有它，软件只能做零件，不能做机器。**
2. **真滚动球圆角/倒角，并保住解析 B-Rep**。
   证据：`arc_steps=2` → R6 偏差 0.457 mm、G1 断 22.5°；圆角后 STEP 从解析体退化成 515 个平面；圆周边只部分倒棱；超限半径产生破碎实体。圆角是工业零件最普遍的特征，**它可以表达（有算子）但结果是错的**——这正是最难接受的一类缺陷。
3. **工程图输出（尺寸/公差/基准/标题栏/剖视）**。
   证据：三视图只有线框 + 3 个视图标题；DXF 0 个 `DIMENSION`、0 个 `TEXT`。一张不能标注的图纸无法下厂、无法评审、无法放行。
4. **完整质量特性（材料/密度 → 质量、惯量矩阵）**。
   证据：`grep -r inertia` = 0；产品 API 无密度入口。没有惯量，减速机/转子的选型与转子动力学分析无法起步（本次报告里的惯量是考生从 STL 自行积分的）。
5. **重建完整性 + 设计规则检查（DRC）**。
   证据：`barrel_r −10 %` 筋脱壁仍报水密成功；8 个安装孔与 4 条筋相撞无提示；参数之间无公式/约束，无特征耦合校验。**"静默产生工程无效但拓扑有效的结果"比"报错"危险得多。**
6. **DSL 表达力**：无标量 `let`、无 trig/循环/数组、草图点不吃参数、无 transform、无用户阵列、无球/圆环原始体。目前 6 条筋要手算 12 个常数、12 个沉孔要写 12 行。
7. **STEP 自回读鲁棒性**（housing 67 面失败，cover 50 面成功）。

### 5.3 "不能表达" vs "表达了但结果错/脆"（关键区分）

| 类别 | 能力项 | 说明 |
|---|---|---|
| **不能表达** | 装配/配合/运动链 | 无入口（库内有实现） |
| | 工程图尺寸/PMI/标题栏 | 无生成器；STEP 里连 `DIMENSIONAL_SIZE` 都没写过 |
| | 惯量/质量 | 无材料模型 |
| | 用户阵列、旋转/平移算子、球/圆环原始体、参数驱动草图 | DSL 无语法 |
| | 拔模（回转面） | 只有多边形拉伸带 draft |
| **能表达但结果错** | **圆角** | 2 段折面，偏差 0.457 mm；元数据却报 R6 圆柱 |
| | **拔模** | 矩形截面实际角度 ≈ 名义一半 |
| | **圆周边圆角** | 只倒一部分棱，无告警 |
| | **过大圆角** | 生成破碎实体仍报水密 |
| **能表达但脆/会静默降级** | **含圆角的 STEP** | 解析体 → `FACETED_BREP`（726 KB → 5.75 MB） |
| | **参数化耦合** | 筋脱壁、孔穿筋，全部静默通过 |
| | **STEP 回读** | 复杂件（67 面）失败 |
| | **HTTP 钣金 dxf** | 200 + 0 字节 |
| **能表达且做得好** | 解析布尔（平面/圆柱） | 体积误差 2×10⁻⁵ |
| | 多轴钻孔（任意轴圆柱） | 20° 斜孔 ΔV 误差 0.07 % |
| | 环形/线性孔阵列 | 逐孔体积与 πr²h 完全一致 |
| | 剖切面积/周长/轮廓数 | z=150 的 16 个轮廓（12 孔+2 销+主孔+外圆）完全正确 |
| | 简单件抽壳 | 剖面面积/周长与解析完全相同 |
| | 参数扫描重建 | 6/6 水密，`flange_r ±10 %` 与解析精确一致 |
| | 诚实失败/降级上报 | `unavailable` 字典、`ERR_NO_OP_BOOLEAN`、`WARN_FILLET_DEGRADED`、`supported=false` |
| | 过盈体积（布尔求交） | 1 234.646 mm³ 与手算逐位一致 |
| | 装配引擎（库层） | 2 次迭代收敛、残差 0、精确落位、BOM、碰撞 |

---

## 6. 今天能用来干什么、不能用来干什么（不客套）

**可以用**：

- 单件、解析曲面（平面/圆柱/圆锥/回转面）、不带圆角的机械件：法兰盘、轴承座、隔套、垫片、简单支架、安装板、孔系板件。
- 需要**真实解析 STEP AP242** 且能接受"无圆角"的零件 —— 这类文件的 `PCURVE`/`SEAM_CURVE` 是齐的，体积可做到 10⁻⁵ 级准确。
- 用 `.aether` 做**尺寸级参数化**的系列件（改孔径/PCD/法兰外径/高度 → 29 步整体重生成，6/6 水密）。
- 用布尔求交做**单点过盈/间隙校核**（本次注入 0.5 mm 单边过盈，软件给出 1 234.646 mm³，与解析一致）——但要自己搭两件并集，且只能一个方向一次。
- 用 `aether_render_section_cut` 出剖面（面积/周长/轮廓数都对）、用 HLR 出三视图线框做讨论稿。
- 用 STL 做外观/装配示意；用 `unavailable`/`WARN_*`/`ERR_*` 信封判断某一步是否降级。

**不能用来**：

- **任何带圆角或拔模的铸件/注塑件**：圆角几何是错的（0.457 mm 偏差、G1 断 22.5°），而且会摧毁解析 STEP；拔模角只有一半。铸件是减速机箱体这类零件的主体形态，所以本软件**现在不能做这次考试的考题零件**。
- **任何装配**：没有配合、没有最小间隙、没有运动扫掠；MCP 的"机构仿真"对真实总成会给出错误但格式专业的碰撞报告。
- **出工程图**：没有尺寸、公差、基准、标题栏。不可下厂、不可评审。
- **质量/惯量/转子动力学**：无惯量、无密度。
- **公差敏感件的放行**：`@param` 的 ± 公差不会出现在任何交付文件里。
- **可追溯交付**：STEP 里零件名是最后一个特征名（`drill_hole`），不是零件号。

**一句话定性**：这是一个**"解析单件建模器 + STEP/STL 导出 + 若干可信的分析工具"**，不是一个能承接整机设计任务的 CAD 系统。它的几何内核在解析域内质量很高（体积/质心/剖面可到工程精度），但**特征层（圆角/拔模）与产品层（装配/图纸/PMI/BOM）是缺失的**；更值得警惕的是若干"看起来成功"的静默降级（破碎圆角实体报水密、筋脱壁报成功、运动仿真输出无意义碰撞）。

---

## 7. 复现路径与工件清单

### 7.1 模型（`.aether` 源码，全部为考试工件）

| 文件 | 说明 |
|---|---|
| `exam/models/gbx45_housing.aether` | 壳体主模型：22 个 `@param`、16 条管线 / 29 步（3 圆柱毛坯 + 3 阶梯孔 + 6 筋 + 2 阵列 + 2 销孔 + 2 油孔） |
| `exam/models/gbx45_cover.aether` | 端盖：27 步（盖板 + 止口 + O 圈槽环 + 2 孔系 + 12 沉孔），含 `base_z` 装配定位参数 |
| `exam/models/gbx45_shaft.aether` | 输出轴：9 步（5 段圆柱叠加） |
| `exam/models/asm_interference_nominal.aether` | 壳体 + 端盖(z=160) + `boolean_intersect`（名义，期望 0） |
| `exam/models/asm_interference_injected.aether` | 同上，止口改 Ø197（注入过盈，期望 1234.646） |
| `exam/models/probe_fillet.aether` | R6 圆角探针（C-1/C-2） |
| `exam/models/probe_fillet_fail.aether` | R40 超限圆角探针（C-4） |
| `exam/models/probe_chamfer.aether` / `probe_shell.aether` / `probe_draft.aether` | 倒角 / 抽壳 / 拔模探针（C-5/C-6） |
| `exam/models/probe_cyl_fillet.aether` | 圆周边圆角探针（C-3） |
| `exam/models/probe_housing_fillet.aether` / `probe_housing_chamfer.aether` | 真实壳体加圆角/倒角 → 解析 STEP 退化探针 |
| `exam/models/probe_shell_housing.aether` | 真实壳体抽壳 → 硬失败探针 |

### 7.2 工具脚本（Python，全部只走产品 HTTP 接口）

| 文件 | 说明 |
|---|---|
| `exam/tools/aether_http.py` | 驱动 `aether-app --serve`：`/api/evaluate`、`/api/export/*`、`/api/mcp` |
| `exam/tools/mcp_run.py` | 驱动 `aether-app --mcp-stdio`（JSON-RPC over stdio） |
| `exam/tools/verify_artifacts.py` | 独立校验：STL 闭合流形 + 散度定理体积/质心/惯量；STEP 实体普查 |
| `exam/tools/step_lint.py` | 独立 part-21 拓扑 lint（引用完整性、封闭壳、边环闭合、每条边恰属两面） |
| `exam/tools/param_sweep.py` | 参数扫掠（改写 `@param` 字面量 → 整体重建） |
| `exam/tools/collect_evidence.py` | 汇总所有实测数字 → `exam/out/evidence.json` |

### 7.3 库层探针

| 文件 | 说明 |
|---|---|
| `crates/aether-app/tests/industrial_challenge_probe.rs` | ①STEP 自回读（3 件）；②用 `aether-assembly` 真实配合求解 + BOM + 碰撞 + 埋入件检测 + 矛盾配合；**考试工件，非产品代码**。运行：`cargo test -j 1 -p aether-app --test industrial_challenge_probe -- --nocapture` |

### 7.4 主要产物

| 文件 | 内容 |
|---|---|
| `exam/out/housing.stp` / `cover.stp` / `shaft.stp` | AP242 解析 B-Rep（`MANIFOLD_SOLID_BREP` + `PCURVE`） |
| `exam/out/housing.stl` / `cover.stl` / `shaft.stl` | 40 段离散网格（体积 −0.41…−0.49 %） |
| `exam/out/housing_3view.dxf` / `.svg` | HLR 三视图（1 007 LINE + 33 CIRCLE / 3 个视图标题；**无尺寸**） |
| `exam/out/housing_flatpattern.dxf` | 钣金展开端点返回的 **0 字节文件**（证据） |
| `exam/out/probe_fillet.stp` | 圆角后 `FACETED_BREP` 证据（514 `POLY_LOOP`，0 `ADVANCED_FACE`） |
| `exam/out/asm_interference_injected.stl` | 过盈交集实体（1 229.573 mm³，网格；内核 1 234.646 mm³ 解析） |
| `exam/out/evidence.json` | 全部实测数字（体积/质心/惯量/STEP 普查/剖面/DFM/扫掠） |
| `exam/out/final_session.json` | 最后一次完整产品会话的原始响应（29 步壳体 + 27 步端盖 + 9 步轴） |
| `exam/out/param_sweep.json` | 6 组 ±10 % 重生成结果 |
| `exam/out/housing_edges.json` | 壳体 fillet/chamfer 的降级告警与体积 |

### 7.5 已知的模型自身缺陷（诚实记录）

本次考试模型仍带一处**真实设计错误**：8 个 PCD 240 安装孔与 0°/90°/180°/270° 的 4 条径向筋相撞（孔合计 ΔV 比 πr²h 多 47.4 mm³）。发现方式是考生自己做体积对账，**不是软件报出来的**——这本身就是维度 D/J 的一条证据。修法是把筋相位转 22.5°；为保留"软件不报警"这一证据，模型未改。
