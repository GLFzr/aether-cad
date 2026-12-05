# 《AETHER-CAD 能力介绍》逐条证据对照

> **用途**：`docs/PROGRAM_CAPABILITY_INTRO.md` 里每一句"能/不能/多准/差多远"，在这里都能查到出处。
> **读法**：一行一个论断。左列是主文档的章节号，中列是那句话，右列是**实测证据的出处与原始数字**。
> **约定**：
> - `AUDIT E##` = `docs/evidence/independent_audit/CAPABILITY_AUDIT.md` 的编号证据（第三方无记忆审计，690 行）。
> - `EXAM §` = `docs/evidence/independent_audit/EXAM_RESULT.md`（真实注塑外壳考题实测，652 行）。
> - `EXAM_SPEC §` = `docs/evidence/independent_audit/INDUSTRIAL_EXAM.md`（考题任务书）。
> - `LEAD §` = `docs/evidence/independent_audit/LEAD_PROBES.md`（两构建对照探针）。
> - `CHAL §` = `docs/INDUSTRIAL_CHALLENGE.md`（更早一轮减速机考试，541 行）。
> - `ASSESS §` = `docs/AETHER_CAD_CAPABILITY_ASSESSMENT.md`（已统合评估）。
> - `PHASE15A §` = `docs/PHASE15A_REPORT.md`。
> - **`RENDER`** = 本文作者本次**现场新跑**的截图实验（见文末附录，可复现）。
> - **`DEEP`** = `docs/evidence/deep_test/` 独立深度测试（16 类工业场景 / 66 次建模 / 25 组错误输入）；
>   摘要见 `DEEP_TEST_SUMMARY.md`（47 行），逐场景证据见 `DEEP_TEST_MATRIX.md`（502 行）。

---

## 0. 定位与总体判断

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §0 / §1 | "用文字下指令的建模台"——用 `.aether` 文本源码通过 HTTP 提交即可建模 | AUDIT §1.2（产品入口只有 4 条：`POST /api/evaluate`、`/api/export/*`、`/api/mcp`、CLI）；ASSESS §1 |
| §0 | "体积能准到 0.0009%" | EXAM §2.1：真实下壳 V=96,220.443 vs 闭式链 96,221.306 → **−0.00090%** |
| §0 | "它算数极好、但不会画施工图" | 综述：AUDIT §0.1–0.2 + EXAM §0 + ASSESS §0 |
| §0 | 成熟度"第 2 级、半步踩进第 3 级" | 由主文档 §4.2 的判据表逐项映射：AUDIT §0.3 给"工业 CAD 产品 TRL 3"；ASSESS §0 同样结论；本文据此落到 5 级尺子上 |

---

## 1. 它是什么

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §1.2 | 示例代码 `box(...) \|> shell(...)` 是真实可跑的语法 | RENDER：`p_shell_box.aether` 实测出图（图 1）；AUDIT E12 给出同一模型的体积 73,068.0000 |
| §1.2 | 抽壳壁厚均匀、体积"一位不差" | AUDIT E12：盒抽壳 t=3 体积 73,068.0000 = 400000−94·74·47；面积 49,792.0000 与手工求和一致；两构建 STEP 均 `MANIFOLD_SOLID_BREP` |
| §1.3 | 有 24 个工具接口、可被程序/AI 调用 | AUDIT B.9（24 工具完整清单）；AUDIT E41 |
| §1.3 | 本文截图是脚本自动生成的（零鼠标） | RENDER：`target/tmp/render_shots.py` 全程只有 HTTP `POST`，无 GUI |

---

## 2. 能做什么

### §2.1 能做出零件

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §2.1 | 方块/圆柱/圆锥/拉伸精确 | AUDIT E1（盒 100×80×50：vol 400000.000000、area 34000.000、COM (50,40,25)，与闭式解差 0）；AUDIT E2（圆柱 vol=π·625·100 差 1e-11） |
| §2.1 | 挖孔/开槽/沉孔 | AUDIT E3：Ø24 通孔 vol=377380.532894（差 1e-10）；`counterbore` 394188.0536 精确 |
| §2.1 | 回转体 | AUDIT E5：`revolve(10..30,h40)` vol 100530.9649 = π(900−100)·40 精确 |
| §2.1 | 凸台/筋/圆角/倒角 | AUDIT E17（rib=+6000 mm³ 精确）；E9/E11（圆角/倒角，圆角有缺陷见 §3.1） |
| §2.1 | 抽壳 | AUDIT E12 精确；RENDER 图 1 |
| §2.1 | 环状/矩形阵列 | AUDIT E3：8 孔阵列 388690.2664、6 孔线性 384920.3553（均精确）；E15 有 count≤32 截断限制 |
| §2.1 | 29 步减速机箱体能建出来 | CHAL §4.A：壳体 29 步、V=3,170,530.926、67 面 207 边全水密、相对偏差 5.7×10⁻⁵；RENDER 图 2 |

### §2.2 能算准数

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §2.2 | 体积/面积/重心/包围盒精确 | AUDIT E1、E2（面积有 −0.164% 例外，来自细分面）；AUDIT §2.3「质量属性：体积/质心精确」 |
| §2.2 | 真实注塑外壳 30 步误差 0.0009% | EXAM §2.1（同 §0 引用）：`kernel vs true-cone chain: -0.00090%` |
| §2.2 | 剖切面积/周长精确 | AUDIT E33：盒 z=25 剖面 area=8000.000、perimeter=360.000；EXAM §2.2 用剖切反推圆角半径 |
| §2.2 | 逐步体积变化可对账 | EXAM §2.0 原始输出（30 步逐步 V/dV 打印）；CHAL §4.A 逐特征 ΔV 对账表 |
| §2.2 | "0.0009% ≈ 一吨差 9 克" | 换算：0.0009% × 1,000,000 g = 9 g（复算） |
| §2.2 | ⚠ 圆形面是 40 段折线，体积偏小约 0.4% | EXAM §2.1：`40-GON chain = 96222.8663`，内核 96220.4430 → −0.0025%；CHAL §4.A：STL 独立重算 −0.488%（弦高因子 0.9959 → 0.41%）；RENDER 图 3 正视图可见竖条纹 |
| §2.2 | ⚠ 不给重量/惯量 | AUDIT E32：snapshot 18 字段只有 volume/area/COM/bbox，无密度/质量/惯量；`inertia` 只在内核/测试里 |

### §2.3 能导出文件

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §2.3 | STEP 简单件是标准答案 | AUDIT E1：15,604 B、`MANIFOLD_SOLID_BREP`、6 `PLANE`、AP242、mm 单位 |
| §2.3 | STEP 带圆角会降级成面片 | AUDIT E9：默认构建圆角件 229,297 B、`FACETED_BREP`、514 `PLANE`、0 `CYLINDRICAL_SURFACE`；EXAM §2.6 下壳 9,840 平面 4.4 MB |
| §2.3 | STL 可用 | AUDIT E1（12 三角、水密、vol 400000） |
| §2.3 | SVG/DXF 只有线、没尺寸 | AUDIT E25/E26：DXF 只有 `LINE` 24 条、3 图层、无 `DIMENSION`/`TEXT`/`INSERT` |
| §2.3 | 3MF 藏在接口里 | AUDIT E29b：3MF 仅在 MCP bundle 内（4,055 B zip） |
| §2.3 | 降级不提示 | EXAM §3.3：`revolve` 原语本身无解析表示（160 平面），布尔后整件退化，**导出 HTTP 200，无警告、无 unavailable 标记** |

### §2.4 能看/切/比

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §2.4 | 剖切精确 | AUDIT E33（8000.000 / 360.000）；EXAM §2.2 用它定量测出"圆角其实不是圆弧" |
| §2.4 | 干涉体积精确（248.032 vs 手算 248.43） | EXAM §2.5：注入 0.5 mm 过盈 → **248.032 mm³**，手算 248.43（**−0.16%**）；另一例 CHAL §4.F：1,234.646 mm³ 与解析**逐位一致** |
| §2.4 | 干涉真的抓出过设计冲突 | EXAM §2.5：PCB 底面 7.7 vs 6mm 筋顶 9.0 → **296.392 mm³**，设计师据此把筋降到 4.8 mm |
| §2.4 | DFM 部分可用（深孔/薄壁） | AUDIT E34：4mm×50 通孔报 `DFM-CNC-002 12.5:1`（正确）；壁厚 1.0mm 报 `DFM-CNC-004`（正确） |
| §2.4 | DFM 会误报 | AUDIT E34/E45：普通"盒+通孔"报 `DFM-CNC-001 ERROR` 假阳性（源于凸性标签错） |
| §2.4 | FEA 真算但只按包围盒 | AUDIT E35：δ=0.47113 vs Euler-Bernoulli 0.47619（−1.06%）；F×2→δ×2、E÷2→δ×2 精确；工具自述 "envelope idealisation, not a mesh of the B-Rep" |
| §2.4 | 健康检查覆盖不全 | AUDIT E38：对 −52% 错体报 0 issues |
| §2.4 | 四宫格视图可用 | RENDER：8/8 零件成功出图 |

### §2.5 能被程序调用

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §2.5 | 24 个工具接口 | AUDIT B.9 清单 |
| §2.5 | 截图由脚本调用生成 | RENDER 附录 |

---

### §2.6 16 类工业场景体检表（`DEEP`）

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §2.6 | **通过 1 / 部分 9 / 失败 6** | DEEP `MATRIX` §0.3 结论表 + 统计行：16 类中通过 1（参数化）、部分 9、失败 6（铸件、钣金、装配、工程图、鲁棒性、规模） |
| §2.6 | 唯一完全过关：参数化/系列化，15/15 体积误差 0 | DEEP `MATRIX` §14：L=80..200 × T=5..20 共 **15/15 次 rel_err = 0.00e+00**；孔径扫描 3/3 精确 |
| §2.6 | 轴类/板件/支架：数极准，但加倒角就坏 | DEEP `MATRIX` §1（阶梯轴 122,734.5163 vs 闭式 122,734.5163，**3.2e-15**）、§2（夹具板 545,147.3503，**−2.1e-16**；加 2 mm 倒角 → 体积 **+54.79**） |
| §2.6 | 注塑件：拔模只有 70.7%，倒扣滑块不看 | DEEP `MATRIX` §4：体积 32,837.35（40 M 采样 MC 32,825.93±1.1，**+0.035%**）；实际拔模 1.06°（标称 1.5°/√2）；无倒扣识别/滑块/冷却/翘曲分析 |
| §2.6 | 阀块交叉孔偏大 0.032%，默认版本变三角片 | DEEP `MATRIX` §6：默认 886,926.3609 vs 精确 886,642.1113（**+284.25 mm³ / +0.032%**）、STEP FACETED 3.1 MB；occt 886,642.1119 精确 MANIFOLD 61 KB |
| §2.6 | 叶轮/齿轮/型材：能建但缺扭转翼型、螺纹、型材库、焊缝 | DEEP `MATRIX` §7（叶轮 252,247.3266 vs 闭式 **+1e-8**；loft 自报体积 **−9.4%**）、§8（齿轮 285 平面 + 1 圆柱 + **0 B 样条**；`thread=` 只是孔径映射）、§9（框架精确，但无型材库/焊缝/BOM） |
| §2.6 | 交换/分析：简单件真货，常见特征变三角片；无重量惯量 | DEEP `MATRIX` §12.1（阈值：210×110×20 板 **8 孔 MANIFOLD 102,453 B → 12 孔 FACETED 2,380,719 B**；200×150×50 板 40 孔仍 MANIFOLD 456,548 B）、§13（snapshot 18 字段无 mass/density/inertia） |
| §2.6 | 铸件：拔模角错 30%，大圆角方向反了 | DEEP `MATRIX` §3：命令 2° 实测 **1.414°**；R12 圆角体积 **+204.95**（真滚动球应去 ≈10,300），STEP FACETED 3,009,733 B；occt 报 `convex/concave sign is undecidable` |
| §2.6 | 钣金：折弯/展开是空操作，展开文件 0 字节 | DEEP `MATRIX` §5：`unfold_dxf` 静默空操作；`/api/export/dxf` 恒 **0 字节**；`sheetmetal_flange` 只是平板 |
| §2.6 | 装配：写两个零件只导出最后一个；多零件结构坏 | DEEP `MATRIX` §10：两个 `let` → 只导出最后一个（vol 64,000 而非 128,000）；N=2/10/100 分离体并集 → STEP 恒 **1 CLOSED_SHELL / 6 ADVANCED_FACE / 6 PLANE**，而 ORIENTED_EDGE 依次 **32/96/816** |
| §2.6 | 工程图：0 尺寸 / 0 公差 / 0 标题栏 | DEEP `MATRIX` §11：HLR DXF `LINE×286 + CIRCLE×8`，`DIMENSION=0 / TEXT=0 / INSERT=0`；STEP 内 PMI 实体计数全 0 |
| §2.6 | 鲁棒性：25 组错误输入全报成功 | DEEP `MATRIX` §15：25/25 语义错误 → **HTTP 200**；负尺寸 → vol **−1000**；R20 圆角 on 10 mm 盒 → **118.54** 报成功 |
| §2.6 | 规模：50 孔 99 秒、48 MB（全载荷 372 MB） | DEEP `MATRIX` §16：50 孔板 **98.79 s**、轻载荷 **48.15 MB**、全载荷 **372.41 MB**、STEP **26.6 MB FACETED**；`pattern_circular` clamp 32、`linear_pattern` clamp 16 |
| §2.6 | 锋利边界：无圆角、无拔模、孔 ≤8–12、单实体、只导几何 | DEEP `SUMMARY` 末行原文；分项依据同上各行 + DEEP `MATRIX` §18 边界总结表 |
| §2.6 | 失败后导出仍给上一件（15,604 B） | DEEP `MATRIX` §15 状态污染段：先导出 baseline（STEP 15,604 B）→ 25 组失败全过程中 `/api/export/stp` 始终返回 15,604 B 旧模型 |
| §2.6 | 倒角把去料变加料（+54.79） | DEEP `MATRIX` §2：加 2 mm 倒角 vol **545,202.14（+54.79）**，解析应 **−≈220**；STEP FACETED 832,546 B |
| §2.6 | 参数被悄悄改（48→32、100000→16、M8→Ø9） | DEEP `MATRIX` §15 / §17.B16–17：`pattern_circular` 48→**32**、`linear_pattern` 100000→**16×1**、`count=−3`→1；`thread="M8"` → **Ø9.0 间隙孔（无螺纹）** |
| §2.6 | 精度三层：1e-15~1e-8 / 0.015–0.035% / 面片化或 0.5–10% | DEEP `MATRIX` §0.3 末段几何精度分层原文 + §17.B2（多孔布尔链 +0.0146%~+0.0182%）、§17.B3（注塑件 +0.035%） |

---

## 3. 不能做什么

### §3.1 圆角不是圆角

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.1 | 体积比真圆角少 0.567% | AUDIT E9：默认 390,953.735 vs Steiner 闭式真值 393,181.662 → **−2,227.93（−0.567%）**；EXAM §2.2 同数 |
| §3.1 | 截面是两段直线，不是圆弧 | EXAM §2.2 剖切分析：`run 0: (0,6)->(1.7574,1.7574) dir=-67.5°`、`run 1: ... dir=-22.5°`，**径向最大偏差 0.454 mm** |
| §3.1 | "圆柱面"其实是平面拼的 | AUDIT E9：默认 18 面（12 Cylinder + 6 Plane，**0 球面**）；EXAM §3.1 根因 `arc_steps = if is_fillet { 2 } else { 1 }` |
| §3.1 | 图 4 是斜面、图 5 是真圆弧 | RENDER 图 4（默认构建 `probe_fillet`）vs 图 5（`--features occt` 同模型） |
| §3.1 | occt 版真圆角正确 | AUDIT E9：occt 393,181.662，与 Minkowski 闭式解差 **5e-8**；26 面含 12 圆柱 + **8 球面**；STEP 63,991 B `MANIFOLD_SOLID_BREP` |
| §3.1 | 一吨差 5.7 公斤 | 换算：0.567% × 1000 kg = 5.67 kg（复算） |

### §3.2 拔模角小 1.4 倍

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.2 | 写 1.5° 实际 1.0607° | AUDIT E14：顶点 (0.7407,0.7407,40) → 实际 **1.0607° = 1.5°/√2**；EXAM §2.2(c) 剖切实测 `z=2→99.9259`、`z=38→98.5928` → 斜率 0.018517 → **1.0608°** |
| §3.2 | 36mm 高、顶面每边本该缩 0.94 实际 0.67 | 换算：36·tan(1.5°)=0.9426；36·tan(1.0607°)=0.6667（复算） |
| §3.2 | 可以"骗"过去：填 2.12° 得到 1.5° | EXAM §2.2(c)：`p_draft_comp.aether` 填 2.1211° → 实测每侧斜率回到 tan(1.5°)；同时指出"参数表失真、非矩形截面失效" |

### §3.3 出不了工程图

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.3 | SVG 6508 条线、3 个文字 | EXAM §2.6：下壳 SVG 713,375 B / `<line>` **6,508** / `<text>` **3** |
| §3.3 | DXF 0 尺寸 0 文字 0 图框 | EXAM §2.6：DXF `LINE 6,508 / CIRCLE 6 / DIMENSION 0 / TEXT 0`；AUDIT E26 同 |
| §3.3 | occt 版把出图关掉（501） | AUDIT B.3：`POST /api/export/hlr_svg -> HTTP 501`，原因原文"the analytical HLR SVG requires the analytic B-Rep..." |
| §3.3 | "真圆角与图纸二选一" | LEAD §1 表格 + AUDIT §0.2 结论："没有任何一个构建能同时给出真 B-Rep 圆角 + 工程图" |

### §3.4 读不进别人的文件

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.4 | 没有任何导入入口 | AUDIT E28：6 个 HTTP 端点、24 个 MCP 工具、CLI 均无 import；`aether_decompile_step_to_dsl` 描述自认 "No STEP file input is accepted from this tool" |

### §3.5 不能装配

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.5 | 求交是准的（248.032） | 同 §2.4（EXAM §2.5） |
| §3.5 | 没有配合关系 | AUDIT E22：DSL 无多零件/配合语法；`aether_assemble_kinematic_joint` 只能把**包围盒刚体**挂到 ground（字段名 `body_bbox_min_mm`） |
| §3.5 | 没有最小间隙 | AUDIT E24：唯一测量工具 `aether_measure_spatial_distance` = 两点欧氏距离 |
| §3.5 | 没有 BOM | AUDIT E23：BOM 只在演示 manifest（33 行），用户模型无入口 |
| §3.5 | 82 件演示是写死坐标 | AUDIT E22：chassis.rs/turbofan/porsche911 直接调自由函数，绕过 trait；两构建输出**逐字节相同**（14,744,004 B） |

### §3.6 算不出重量和惯量

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.6 | 无密度/质量/惯量 | AUDIT E32（同 §2.2） |
| §3.6 | 内核里算了但没接出来 | AUDIT E32：`SolidMetricsContract.inertia_world_origin_unit_density` 在 OCCT 内核里算了，但不进 snapshot、无 MCP 工具；PHASE15A §3 确认已修「完全没有惯量」，但仍在库层 |

### §3.7 做错了不报错（核心）

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.7 第 1 行 | R40 圆角 → 成功、水密、0 issues、体积 −52.2% | AUDIT E21：`err=None vol=191313.377 watertight=True healing=None`（直箱 400000）、`audit → 0 issue`、`self-healing → Applied 0 patch(es)`；EXAM §2.2 同 |
| §3.7 第 2 行 | 不相交求交 → 200 + 空实体 | AUDIT E4：默认 `vol=0.0, faces=0, watertight=false, STL 37 B`；occt 反而显式 `Err` |
| §3.7 第 3 行 | 导出 0 字节却 200 | AUDIT E30：`/api/export/igs`、`/api/export/dxf` → **HTTP 200 + 0 字节** |
| §3.7 第 4 行 | 源码写错仍 200 + 返回旧快照 | AUDIT E40 / B.10：提交语法错 → HTTP 200，`snapshots` 仍是**上一次成功结果** |
| §3.7 第 5 行 | occt 带孔抽壳静默回退 | AUDIT E13：两构建 vol 均 **83627.32639021559**、13 面、STEP 均 FACETED 1212 PLANE —— **逐位相同** ⇒ 回退 |

### §3.8 真实复杂零件会卡住

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.8 | 默认：30 步 2.3s 建出，但圆角降级 R0.49、内圆角丢失、STEP 面片 | EXAM §2.0（`28 fillet ... WARN radius 6.00 -> 0.49`、`29 fillet dV=0.000`）；EXAM §2.6（9,840 PLANE / 4.4 MB） |
| §3.8 | R6→R0.49 是"小 12 倍" | 6 / 0.488887 ≈ 12.3（复算，原始 fallback 值见 EXAM §2.2） |
| §3.8 | occt：单件 88 秒（59×） | EXAM §2.9：下壳基线 `[默认] 1.49 s / [occt] 88.27 s`（88.27/1.49 ≈ 59.2） |
| §3.8 | occt：真实件 83 秒后失败无结果 | EXAM §2.0/§3.4：`[evaluate] 0 steps, 83057 ms` + `EdgeParallel: ... closed or degenerate`；重排特征序 177 s 后另一次失败 |
| §3.8 | 本文现场复现 85.9 s 失败 | **RENDER**：`occt_htc180_base` → `EVAL FAIL after 85.9s` + 同一 `EdgeParallel` 错误（本次独立复现） |

### §3.9 / §3.10 图本身的问题与出图记录

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §3.9 图 6 | 立体图被"工具体"叠成一团 | **RENDER** 图 6 目视：正视/俯视干净，立体图有大量黄色线框（构造过程体未隐藏） |
| §3.9 图 7 | 薄板在正/侧视图跑出画框 | **RENDER** 图 7 目视 |
| §3.10 | 默认版 8/8 出图 | **RENDER** 附录：8 个模型全部 OK（182KB–284KB PNG） |
| §3.10 | occt 版光板出图、真实件 85.9s 失败 | **RENDER** 附录：`occt_probe_fillet` OK 0.1s、`occt_box` OK 0.1s、`occt_htc180_base` **FAIL 85.9s** |

---

## 4. 成熟度与差距

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §4.2 | **第 2 级中段**（原「半步进第 3 级」已收回） | 收回依据：DEEP `MATRIX` §0.3「通过 1 / 部分 9 / 失败 6」，且 25/25 错误返回成功（§15）；原始 TRL 判断见 AUDIT §0.3、ASSESS §0 |
| §4.3 | 6 件明确的事，前 3 件是"修"后 3 件是"造" | 修：AUDIT §6 差距 #7（静默错误）、#4（圆角/拔模精度）、#8（拔模 √2）；造：AUDIT §6 差距 #3（工程图）、#2（STEP 导入）、#1（装配入口） |
| §4.3 | 工程图 / STEP 导入/装配 三件「从无到有」 | AUDIT §6 表中这三项严重度均标 **「阻断」** |
| §4.3 | 另有两件中等的事：规模、可预测性 | 规模 DEEP `MATRIX` §16（50 孔 98.79 s / 48 MB）；可预测性 DEEP `MATRIX` §12.1（8 孔精确、12 孔面片化；40 孔反而精确） |
| §4.4 | 几何覆盖度 ≈ 1980 年代研究原型，工程/接口 ≈ 2020 年代 | AUDIT §0.4 原文类比 |
| §4.4 | 7 万行代码 / 268 个测试 | AUDIT E44：Rust 70,124 行（kernel 30,023 / app 15,169 / occt 7,361 / mcp 5,072 …）；268 个 `#[test]` |

---

## 5. 今天谁能用

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §5.1 报价 | 体积乘密度可报价；圆角件偏轻 0.57%、需留余量 | 体积精度见 §2.2；0.567% 偏差见 AUDIT E9 |
| §5.2 评审 | 干涉求交 248.032 vs 248.43（0.16%） | EXAM §2.5 |
| §5.2 评审 | 真的抓出过 PCB 与筋冲突 296.392 mm³ | EXAM §2.5 |
| §5.1 报价（新增限制） | 只对「无圆角、无拔模、孔少、单件」成立 | DEEP `MATRIX` §0.3（通过 1 / 部分 9 / 失败 6）+ §3/§4 拔模与圆角偏差 |
| §5.2 评审（新增限制） | 零间隙求交返回 vol 0 空壳 + 1,801 B 空文件，与「求交失败」不可区分 | DEEP `MATRIX` §10：「名义 0.1 mm 间隙 → 默认 vol 0.0（另一次 −1.0），并导出 1,801 B 的空 FACETED STEP」；occt 显式报错 |
| §5.3 教学 | 改参数重生：末尾 1.36 s / 开头 10.18 s | AUDIT E19：首算 11.64 s → 同源 0.81 s（29/29 命中）；改末参 1.36 s；改首参 **10.18 s** |
| §5.3 教学 | 参数化重生 3 组变体全水密 | EXAM §2.3：wall=2.8 / draft=2.0 / height=34 全部 30 步、水密、体积趋势与闭式解差 0.066%–2.1% |
| §5.4 自动化 | 24 工具可被脚本调用 | AUDIT B.9；RENDER |

---

## 6. 下一步

| 文档位置 | 论断 | 证据 / 依据 |
|---|---|---|
| 方向一 | 5 种"做错了还说成功" | AUDIT §2.2「五条静默错误」表（圆角超限 / 空布尔 / 0 字节导出 / 失败返回旧快照 / 静默回退） |
| 方向二 | 圆角"另一个版本已经做对了" | AUDIT E9（occt 与闭式解差 5e-8）；**RENDER 图 5** 现场证据 |
| 方向二 | 拔模 1.414 倍是一个公式错位 | EXAM §3.2：`draft_offset = distance·tan(draft)` 沿**顶点角平分线**偏移，矩形面只内收 `offset·cos45°` |
| 方向三 | 补 STEP 导入 | AUDIT E28 |
| 方向三 | 补装配 | AUDIT E22/E23/E24 |
| 方向三 | 补重量/惯量（内核已算，没接出来） | AUDIT E32；PHASE15A §3（惯量已在 OCCT 内核实现，`Ixx=1.1866666667e9`） |
| 方向四 | 让"真圆角 + 图"不再打架 | LEAD §1；AUDIT §0.2；ASSESS §3 P1-6 |

---

## 7. "真正厉害的地方"的证据

| 文档位置 | 论断 | 证据 |
|---|---|---|
| §7.1 | 倒角体积与手推精确解**逐位一致** | AUDIT E11：默认 398,208.0000；审计员用容斥原理独立求解 1792 切除 → V=398208 **逐位吻合**；occt 反而多切 5.33 mm³（8 个角面） |
| §7.1 | 体积能对到 1e-9 | AUDIT E1/E2/E3（差 0 / 1e-11 / 1e-10）；EXAM §2.1 |
| §7.2 | 增量重算缓存真实 | AUDIT E19（同 §5.3） |
| §7.3 | STEP 写出质量高、字节确定 | AUDIT §5.2：真 `MANIFOLD_SOLID_BREP` + `ADVANCED_FACE` + `CYLINDRICAL_SURFACE`/`CIRCLE`/`B_SPLINE`，mm 单位、`STYLED_ITEM` 颜色、73 个 `NEXT_ASSEMBLY_USAGE_OCCURRENCE` 装配层级、固定时间戳（字节稳定） |
| §7.4 | 两套引擎按能力路由 | PHASE15A §2.3（`AutoKernel` D16 20 行路由矩阵：解析优先 / OCCT-first / 跟随句柄）；ASSESS §1.1 |
| §7.5 | 7 万行 / 268 测试 / 契约文档 / 注释主动写明限制 | AUDIT E44 + §5.7；PHASE15A §1 门禁（241 passed / 188 passed / 25 passed） |
| §7.5 | 注释明说"受力分析只是包围盒估算" | AUDIT E35 工具自述；AUDIT §5.7 |
| §7.6 | 演示总装 82 件、73 实例、逐件水密、残差 6e-4 | AUDIT §5.8；E22（chassis 33 件/73 实例，`exact_brep=31/33`，unified STEP 14.7 MB） |
| §7.7 | 部分失败是诚实的（501 + 原因） | AUDIT B.3（501 带完整原因字符串）；E41（occt 下 5 项工具 `supported:false` + reason） |

---

## 附录：本文现场新增的实验（`RENDER`）——可复现

**目的**：给主文档配**真实截图**，并当场复核"两种构建的差别"与"复杂件能不能出图"。

**环境**：Windows，`G:\newcad`，预编译二进制（无需构建）。

```bash
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"

# 默认构建（解析内核）
./target/audit-a/aether-app-analytic.exe --serve 8011

# OCCT 构建
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
./target/audit-b/aether-app-occt.exe --serve 8012
```

**方法**：只走产品 HTTP 入口，不碰内部函数。
1. `POST /api/evaluate`，body `{"source_code": "<.aether 源码>"}`
2. `POST /api/mcp`，`tools/call` → `aether_render_multiview_vlm_sheet`，参数 `width/height = 1200`
3. 从回包里取 base64 PNG 解码存盘

**脚本**（本次工件，非产品代码）：
- `target/tmp/render_shots.py`（默认构建，8 个模型）
- `target/tmp/render_occt.py`（OCCT 构建，3 个模型）
- 结果：`target/tmp/render_report.json`、`target/tmp/render_occt_report.json`

**结果汇总**：

| # | 模型 | 构建 | 结果 | PNG 字节 |
|---|---|---|---|---|
| 1 | `challenge_exam/models/probe_fillet.aether` | 默认 | ✅ | 182,335 |
| 2 | `independent_audit/models/p_shell_box.aether` | 默认 | ✅ | 169,134 |
| 3 | `independent_audit/models/p_revolve_boss.aether` | 默认 | ✅ | 233,637 |
| 4 | `independent_audit/models/p_cbore.aether` | 默认 | ✅ | 144,470 |
| 5 | `independent_audit/models/p_chamfer_box.aether` | 默认 | ✅ | 165,974 |
| 6 | `challenge_exam/models/gbx45_housing.aether` | 默认 | ✅ | 283,965 |
| 7 | `independent_audit/models/htc180_base.aether` | 默认 | ✅ | 219,587 |
| 8 | `independent_audit/models/htc180_cover.aether` | 默认 | ✅ | 196,828 |
| 9 | `challenge_exam/models/probe_fillet.aether` | **occt** | ✅（0.1 s） | 224,635 |
| 10 | 内联 `box(100,80,50)` | **occt** | ✅（0.1 s） | 147,804 |
| 11 | `independent_audit/models/htc180_base.aether` | **occt** | ❌ **85.9 s 后失败** | — |

失败原文（`occt_htc180_base`）：
```
EdgeParallel: edge 2806992721888 is closed or degenerate (its endpoints coincide)
— a full circular edge is curved and has no single direction (contract D7.7)
```

> 这与 `EXAM_RESULT.md` §3.4 记录的失败模式**完全一致**（该报告为 83,057 ms；本次 85.9 s），
> 属**独立复现**，不是引用。

---

## 附录 B：未采用的素材

| 素材 | 状态 | 原因 |
|---|---|---|
| `docs/evidence/deep_test/` | 初稿时**只有空目录**；深度测试完成后**已补入 §2.6 并据此下调 §4.2** | 见 `DEEP` 约定与 §2.6 证据块 |
| `docs/AETHER_CAD_ASSESSMENT.md`（260 行，旧版） | 未引用 | 已有更新的 `AETHER_CAD_CAPABILITY_ASSESSMENT.md`（264 行），避免重复口径 |
| `docs/PHASE15_HANDOVER.md` / `PHASE15A_WORK_ARCHIVE.md` | 仅间接引用 | 属工程交接文档，非能力证据 |

---

## 附录 C：一句话自查（给想快速核实的人）

如果只想抽查 5 条，建议抽这 5 条（最容易被质疑的）：

1. **"体积准到 0.0009%"** → 打开 `EXAM_RESULT.md` 搜 `-0.00090%`。
2. **"圆角不是圆角、体积少 0.567%"** → `CAPABILITY_AUDIT.md` 搜 `E9`，或 `EXAM_RESULT.md` 搜 `0.454`。
3. **"R40 圆角削掉一半还说成功"** → `CAPABILITY_AUDIT.md` 搜 `191313`。
4. **"出图 0 个尺寸"** → `EXAM_RESULT.md` 搜 `DIMENSION 0`。
5. **"两种构建的圆角不一样"** → 直接看本文图 4 与图 5（同一模型、肉眼可辨）。
6. **"16 类只有 1 类过关"** → `DEEP_TEST_SUMMARY.md` 第 14 行的表 + 第 16 行计数。
7. **"25 组错误全报成功"** → `DEEP_TEST_MATRIX.md` §15（25 组表）+ §15 状态污染段。
