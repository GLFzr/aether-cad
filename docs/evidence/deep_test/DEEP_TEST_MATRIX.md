# AETHER-CAD 工程场景覆盖地图（全量广度深度测试）

> **测试者**：独立深度测试工程师（无历史记忆，本轮只采信自己执行的命令与原始输出）
> **对象**：`G:\newcad`（Rust 工作区，`aether-app` HTTP 产品接口；**未修改任何产品代码**）
> **日期**：2026-12-05
> **交付物**：本文件 + `DEEP_TEST_SUMMARY.md` + `matrix.json` + `models/`（74 个 `.aether`：33 个矩阵件 + 41 个边界探针）+ `tools/`（可复跑脚本）+ `raw/`（各阶段原始 JSON）+ `samples/`（关键导出件）
> **一句话**：单件解析几何（拉伸/回转/布尔/直孔）能算到闭式解级精度；一旦进入**拔模+圆角、多孔阵列、交叉深孔、装配、工程图、钣金、齿轮/螺纹、外部交换**，能力边界立刻出现，且**大量失败是 HTTP 200 + 静默错误/静默降级**。

---

## 0. 总览

### 0.1 环境与入口（照抄）

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/deep-c

G:/newcad/target/audit-a/aether-app-analytic.exe --serve <port>   # [默认] 解析内核
G:/newcad/target/audit-a/aether-app-occt.exe     --serve <port>   # [occt] OpenCASCADE
```

只用产品真实入口：`POST /api/evaluate`（`{"source_code","include_mesh"}`）、`GET /api/snapshot/<i>/binary`、
`POST /api/export/{stp,igs,stl,dxf,hlr_svg,hlr_dxf}`、`POST /api/mcp`（JSON-RPC `tools/call`，24 个工具）。
驱动脚本：`tools/dt.py`（HTTP 客户端 + STEP/STL/DXF/SVG 解析器 + 独立核算）、`tools/final_run.py`（矩阵/鲁棒/性能/扫描/分析）、`tools/verify_math.py`（闭式/数值期望值）。
**可复跑**：`python tools/gen_models.py && python tools/gen_models2.py && python tools/final_run.py all`（约 25 分钟，最大模型 99 s）。

### 0.2 判定口径

- **通过**：关键特征在两种构建下都得到可交换/可复核的结果，且独立量值与内核自报一致（<1e-6 相对）。
- **部分**：几何能建但存在明确降级/偏差（如 STEP 面片化、体积偏差 >0.1%、缺关键分析）。
- **失败**：该类工程对象的核心特征**无法正确表达**，或"成功返回"的交付物不可用。
- 每个 `Ok`/HTTP 200 都必须用**独立量值**复核：闭式体积/面积、多边形 shoelace、40M 采样蒙特卡洛、STL 散度定理积分、STEP 实体计数与引用完整性、跨构建逐字节比对。

### 0.3 16 类场景结论表

| # | 场景 | 代表件 | 默认构建 | occt 构建 | 关键数字 | 判定 |
|---|---|---|---|---|---|---|
| 1 | 机加工回转件 | `s01_shaft`（5 段轴+键槽+退刀槽+中心孔+M8 底孔，18 步） | 体积精确、MANIFOLD、130 KB STEP | 与默认逐字节相同 | vol 122,734.5163 vs 闭式 122,734.5163（**+3e-15**） | **部分**（单草图回转/圆边倒角降级） |
| 2 | 机加工棱柱件 | `s02b_bracket`（200×150×25，台阶/型腔/2×Ø18 减轻孔/2×Ø10H7/4×Ø11） | 体积精确、MANIFOLD、123 KB STEP | 与默认逐字节相同 | vol 545,147.3503 vs 闭式 545,147.3503（**−2e-16**） | **部分**（加 2 mm 倒角→面片化+体积反向） |
| 3 | 铸件 | `s03b_cast`（2° 拔模+3 mm 余量+砂芯+Ø60H7） | 无圆角时精确、MANIFOLD | 与默认逐字节相同 | vol 1,736,537.3206 vs 拔模积分 1,736,537.32（**+0**） | **失败**（拔模角实际 1.414°=2°/√2；R12 圆角体积错 ~10,500 mm³ 且面片化；occt 直接报错） |
| 4 | 注塑件 | `s04_injection`（120×90×26，壁 1.6，1.5° 拔模，4 筋/4 BOSS/侧窗/倒扣，29 步） | MANIFOLD、270 KB、71 面（63 平面+8 圆柱） | 与默认逐字节相同 | vol 32,837.35；40 M 采样 MC 32,825.93±1.1（**+0.035%**） | **部分**（几何通过，拔模实际 1.06°；倒扣/滑块无分析） |
| 5 | 钣金件 | `s05_sheetmetal`（2 mm 折弯件+4×M6） | 只是两块板；MANIFOLD | 相同 | `unfold_dxf` 为**静默空操作**；`/api/export/dxf` 恒 **0 字节** | **失败** |
| 6 | 液压阀块/歧管 | `s06b_manifold_ref`（3 向互穿 Ø20 深孔） | 体积 **+284.25 mm³（+0.032%）**、STEP 面片化 3.1 MB | 体积精确、MANIFOLD 61 KB AP214 | 精确值 886,642.1113（z 切片积分）；默认 886,926.3609 | **部分** |
| 7 | 旋转机械曲面 | `s07_impeller`（8 直叶片半开式叶轮） | MANIFOLD、146 KB | 与默认逐字节相同 | vol 252,247.3266 vs 闭式 252,247.3239（**+1e-8**） | **部分**（直叶片可；扭转/翼型不可；loft 体积自报 −9.4% 错） |
| 8 | 齿轮/花键/螺纹 | `s08_gear`（20 齿、280 点折线渐开线近似） | MANIFOLD 1.0 MB，**285 平面 + 1 圆柱，0 B 样条** | 与默认逐字节相同 | vol 22,089.2911 = shoelace×20−孔−键槽（**+4e-9**）；STL 体积 22,294.69（**+0.93% 不一致**） | **部分**（仅折线近似；螺纹/螺旋/真渐开线无入口） |
| 9 | 型材框架/焊接 | `s09_frame`+`s09_frame_gusset`（2 柱 1 梁+三角筋板） | MANIFOLD、62–78 KB | 与默认逐字节相同 | 6,984,000 / 7,024,500 vs 闭式 **精确（−3e-16）** | **部分**（无型材库/焊缝/BOM/结构分析） |
| 10 | 装配体 | `s10*`（间隙/过盈/多体） | 无装配入口；间隙求交返回 vol 0 的"空实体" | 间隙求交显式报错；过盈体积精确 | 过盈 94.4363 = π(25.1²−25²)×6（**+8e-14**）；多体并 STEP 拓扑损坏 | **失败** |
| 11 | 工程图 | `s02b_bracket` 出图 | HLR 线框 SVG 31 KB / DXF 27 KB，**0 尺寸 0 文本 0 标注** | HLR/SVG/DXF → **HTTP 501** | DXF 实体仅 `LINE`×286 + `CIRCLE`×8；无 `DIMENSION/TEXT/INSERT` | **失败** |
| 12 | 交换格式 | 全矩阵 STEP/IGES/STL/DXF/3MF | 简单件 AP242 真 B-Rep（含 PCURVE） | OCCT 实算件退 AP214 | 见 §12：**12 孔平板即从 MANIFOLD 102 KB 变 FACETED 2.38 MB**；IGES 只有 NURBS 面件有字节；无导入 | **部分** |
| 13 | 分析 | 质量属性/截面/DFM/FEA/干涉 | 体积/面积/质心/包围盒；无质量/惯量 | 截面/连续性不可用（显式） | 截面 Ø25 圆面积 **−0.41%**（40 边形）；FEA 包围盒理想化，比 Euler-Bernoulli **−4.6%** | **部分** |
| 14 | 参数化/系列化 | `s14_plate`：5×3 扫描 + 孔径扫描 | 15/15 体积 **精确（0 误差）** | 相同 | L=80..200、T=5..20、hole=5..20：全部 rel_err=0.00e+00 | **通过**（无设计表/无参数覆盖 API/越界不校验） |
| 15 | 鲁棒性/错误处理 | 25 组非法输入 | **25/25 语义错误仍 HTTP 200**；失败后保留旧快照 | 部分失败显式化 | 负尺寸→vol −1000；R20 圆角→118.5 mm³ "成功"；失败后仍导出上一件 STEP 15,604 B | **失败** |
| 16 | 性能/规模 | 50 孔板 / 29 步箱体 / 100 立方体 | 50 孔：**98.8 s、48.1 MB 轻载荷、372.4 MB 全载荷** | 50 孔：285 KB MANIFOLD | 29 步箱体全载荷 **22.17 MB**；pattern 静默截断 32/16 | **失败**（>32 孔） |

**统计**：16 类中 **通过 1**（参数化）、**部分 9**、**失败 6**（铸件、钣金、装配、工程图、鲁棒性、规模）。
**几何精度分层**：闭式解级（拉伸/布尔/直孔/多边形）→ 精确到 1e-15~1e-8；拔模/492 个特征的布尔链 → 0.015–0.035% 系统偏差；圆角/扫掠/放样/回转体 → 面片化或 0.5–10% 量级偏差。

---

## 1. 机加工回转件（阶梯轴）

**模型** `models/s01_shaft.aether`：D25/D30/D25/D35/D28 五段（堆叠圆柱）、键槽 8×4×40、退刀槽 Ø26×2、两端中心孔 Ø5、M8 底孔 Ø6.8×13 —— 18 步。
参考件 `s01b_shaft_ref`（无孔，闭式核验）、`s01c_shaft_revolve`（单草图回转，测 STEP 边界）。

**命令**：`python tools/probe.py models/s01_shaft.aether models/s01b_shaft_ref.aether models/s01c_shaft_revolve.aether`

| 项 | [默认] | [occt] |
|---|---|---|
| `/api/evaluate` | 200，243 KB，0.35 s，18 步 | 逐字节相同的体积/面积/面数 |
| 末步体积 | **122,734.51633353469** | 同左（Δ=0） |
| 独立闭式值 | **122,734.5163335343**（πΣr²h − 键槽 − 退刀槽 − 孔） | rel err **3.2e-15** |
| STEP | 129,661 B，**MANIFOLD_SOLID_BREP**，AP242，15 PLANE + 8 CYLINDRICAL，PCURVE 74 / SURFACE_CURVE 29 / SEAM 8 | **逐字节相同** |
| STL | 1,660 三角，水密，体积 121,996.87（−0.60%，圆柱 40 边形内接所致） | 相同 |
| HLR | SVG 9,748 B；DXF 125 LINE + 8 CIRCLE | **501** |

**边界探针**：
1. **单草图整体回转**（`s01c`，最自然的车削件表达）：体积仍精确 65,258.2098（闭式 65,258.2），但 STEP = **FACETED_BREP**，720 个 PLANE / 322,435 B。对照：环状回转体（剖面 r>0，360°）是 `MANIFOLD` 2 圆柱；**实心回转体（剖面触轴 r=0）必然退面片**。两种构建逐字节相同（occt 未接管）。
2. **圆棱倒角**（`p18_chamfer_end`：Ø25×100 圆柱倒 2 mm）：默认体积 48,843.5378；解析应为 48,806.72（两端各 140.33 mm³）→ **少切 36.8 mm³（倒角量只做了 86.9%）**，STEP 面片化 487 KB/1084 PLANE；occt 直接报错：
   `NormalParallel: face 2052660801008 is curved (Cylinder { radius: 12.5 }); its outward normal varies over the face`。
3. `fillet` 圆柱端边（`p20`）：两构建结果**逐字节相同**（557,817 B FACETED）→ occt 静默回退解析近似。

**判定：部分**。失败模式：① 实心回转体 STEP 面片化；② 圆形棱边 chamfer/fillet 不可用（默认算错且面片化，occt 报选择器错误）。

---

## 2. 机加工棱柱件（夹具板 / 支架）

**模型** `s02b_bracket_nochamfer.aether`：200×150×25，台阶面（x>120 去顶 10）、封闭型腔 60×40×10、2×Ø18 减轻孔、2×Ø10 H7 定位销孔、4×Ø11 螺栓过孔（15 步）。
`s02_bracket.aether` 追加 2 mm 垂直棱倒角。

| 项 | [默认] | [occt] |
|---|---|---|
| 无倒角体积 | **545,147.3502999656** | 同左（逐字节） |
| 独立闭式值 | **545,147.3502999657**（板−台阶−腔−2 减轻−2 销−4 螺栓，注意台阶区孔深 15） | rel err **−2.1e-16** |
| 无倒角 STEP | 123,433 B，**MANIFOLD**，AP242，13 PLANE + 8 CYL，PCURVE 108，悬挂引用 **0**，`SI_UNIT(.MILLI.,.METRE.)` | **逐字节相同** |
| 无倒角 STL | 1,348 三角，水密（边界边/非流形边=0），体积 545,147.35 | 相同 |
| **加 2 mm 倒角** | vol **545,202.14（+54.79）**；解析应为 **−≈220 mm³**（2 mm×4 直角棱×合计 ≈110 mm 棱长）；STEP **FACETED 832,546 B / 1,834 PLANE** | **ERROR**：`EdgeParallel: edge 2753084173552 is closed or degenerate (its endpoints coincide) — a full circular edge is curved and has no single direction` |

**其它边界**：把 2 个减轻孔放在与型腔**相切**的位置（`p22` 之前版本）→ 默认体积 533,508.27（真值 529,737.8，**+0.71% 静默错**）且 STEP 非流形；occt 报 `edge_metadata: edge ... is shared by 3 faces`。即**相切布尔**在两构建都不可靠。

**DFM**（`aether_check_dfm_manufacturability`，`Cnc3Axis`）：1 条 ERROR `DFM-CNC-001`，受影响面 5 个"尖角内竖直角柱面"——模型只有 4 个型腔直角 ⇒ 至少有 1 个可疑假阳性（与已知凸性标签问题一致）。

**判定：部分**。失败模式：倒角既产生**体积方向错误**又面片化，且 occt 因选择器在闭环圆边上崩溃；相切特征静默错。

---

## 3. 铸件（带拔模、大圆角、加工余量、砂芯孔）

**模型** `s03b_cast_nofillet.aether`：200×150 坯，2° 拔模，顶部 3 mm 加工余量（机加工后成品高 80），砂芯腔 120×80×50，Ø60 H7 通孔，4×Ø13 法兰孔，2×Ø8 销孔。
`s03_cast.aether` 追加 4 条竖棱 R12 铸造圆角。

| 项 | [默认] | [occt] |
|---|---|---|
| 无圆角体积 | **1,736,537.320567639** | 同左（逐字节相同） |
| 独立值 | **1,736,537.32**（拔模棱柱积分 k=tan(2°)/√2，减去余量/砂芯/孔，见 §17-B7） | **0.00e+00** |
| 无圆角 STEP | 105,619 B，MANIFOLD，AP242，11 PLANE + 7 CYL | 逐字节相同 |
| **加 R12** | vol **1,736,742.267（+204.95）**；真滚动球 R12 应**去除 ≈10,300 mm³**（4 棱×R²(1−π/4)×≈83）⇒ 体积误差约 **10,500 mm³ / 0.6%，且方向相反**；STEP **FACETED 3,009,733 B / 6,452 PLANE** | **ERROR**：`the two adjacent faces meet at 22.491 deg but the convex/concave sign is undecidable without the two-sided probe` |

**拔模角实测**（`tools/dbg_draft.py`）：`extrude(draft=2°, 200×150×83)` 体积 2,430,927.01；按 k=tan(2°)/√2 的积分 2,430,919.5（3e-6 吻合）。顶面每边内缩 2.049 mm @z=83 ⇒ 实际壁面拔模 **atan(2.049/83)=1.414° = 2°/√2**。**命令 2°，得到 1.414°**（√2 关系，非 45° 方向）。注塑 1.5° → 1.0607°，已贴近 DFM 的 1.0° 阈值。

**判定：失败**。失败模式：① 拔模角系统性只有标称值的 70.7%；② 铸件大圆角在默认构建给出错误体积且面片化，occt 因凸凹性判定失败而整体失败。

---

## 4. 注塑件（薄壁 + 筋 + BOSS + 倒扣/滑块位）

**模型** `models/s04_injection.aether`：120×90×26，壁 1.6 / 底 1.5，1.5° 拔模；4 条 0.8×4.0 筋；4 个 Ø6 拔模 BOSS + Ø2.9 底孔；2 个侧窗（滑块抽芯位）；1 个外倒扣（需斜顶）；29 步。修正后的正确特征顺序：**先抽壳再加筋/BOSS**（若顺序反了，筋与 BOSS 会被型腔整体切掉——第一版即如此，作为反例保留在 `raw` 记录中：当时 25 面、无圆柱面、体积 30,678）。

| 项 | [默认] | [occt] |
|---|---|---|
| 体积 | **32,837.35059230334** | 完全相同（逐字节） |
| 面 | 71 = **63 Plane + 8 Cylinder**（4 BOSS 外圆 + 4 底孔，结构上证明特征存在） | 同 |
| STEP | 270,909 B，**MANIFOLD**，AP242，63 PLANE + 8 CYL，PCURVE 216 | 逐字节相同 |
| STL | 1,608 三角，水密，体积 32,834.95（−0.007%），Euler=−2（含内腔，合理） | 同 |
| HLR | SVG 74,694 B | 501 |
| 独立核验 | 40 M 点蒙特卡洛（精确 CSG 内点判定）：32,825.93±1.1 → 内核 **+0.035%（+11.4 mm³）** | — |

**拔模/模具分析**：
- 实际拔模 1.06°（标称 1.5°/√2）。DFM `InjectionMolding`：10 个竖壁面 `<1.0°`（1.5° 件）vs 16 个（0° 件）——**内外壁被正确识别为有拔模，0° 的筋/侧窗被标出**；但阈值 1.0° 与 √2 误差叠加，标称 <1.5° 的零件会被误判。
- **没有**倒扣识别、滑块/斜顶可行性、冷却/翘曲、熔接线、材料收缩率、壁厚均匀性分析；`s04b`（0° 拔模）几何仍"成功"。

**判定：部分**（几何表现好，但模具工程分析缺失，且拔模量只有 70.7%）。

---

## 5. 钣金件

**模型** `models/s05_sheetmetal.aether`：先 `sheetmetal_flange(120,80,2)`，再用两块板拼假 L 折弯 + 4×M6，最后 `|> unfold_dxf()`。

- `sheetmetal_flange` 实测就是 **一块平板 box**：19,200 mm³ = 120×80×2（精确）。**没有折弯半径、K 因子、折弯线、展开长度、材料方向**。
- 假折弯件：vol 33,326.3044 = 解析值（19,200+14,400−4×π×3.3²×2 = 33,326.3044）**精确**；STEP MANIFOLD 65,050 B；但这是"两块实心板"，不是钣金语义。
- `unfold_dxf` 在流水线里**静默空操作**：该步 `op_kind` 记为 `SheetMetalFlange`、体积不变（33,326.30444801921 → 33,326.30444801921），没有展开件产生。
- `POST /api/export/dxf`：**HTTP 200 + 0 字节**（默认与 occt 均如此）。
- MCP bundle 元数据反而诚实：`unavailable.sheetmetal_dxf = "the active solid carries no sheet-metal thickness / bend attributes..."` —— 即 bundle 里写明"没有"，HTTP 通道却给 200 空体。

**判定：失败**。

---

## 6. 液压阀块 / 歧管（多向交叉深孔）

**参考模型** `s06b_manifold_ref`：120×100×80 块 + 3 个互相垂直的 Ø20 通/盲孔（X 向 y=30,z=40；Y 向 x=70,z=40；Z 向 x=70,y=30，z=36..81）。
**完整模型** `s06_manifold`：再加深 Ø8×70（L/D=8.75）交叉钻、2×SAE 堵头沉孔 Ø30/Ø18、4×M8 螺纹底孔 Ø6.8。

| 项 | [默认] | [occt] |
|---|---|---|
| 参考件体积 | **886,926.3609179527** | **886,642.1118883853** |
| 独立精确值 | **886,642.1113068**（按 z 切片对两条全宽带 + 圆面积解析积分） | rel err **+5.9e-7** ✅ |
| 默认偏差 | **+284.25 mm³ = +0.032%（错）** | — |
| 参考件 STEP | **FACETED 3,114,843 B / 6,590 PLANE** | **MANIFOLD 61,234 B，AP214，6 PLANE + 5 CYL** |
| 完整件体积 | 831,420.4751 | 830,909.3330（Δ511.1 = 0.061%） |
| 完整件 STEP | **FACETED 8,617,476 B / 18,084 PLANE**，eval 3.29 s，响应 4.33 MB | **MANIFOLD 158,780 B**，AP214，13 PLANE + 15 CYL，eval 1.62 s，228 KB |
| STL | 18,084 三角（与默认自报体积一致），水密 | 水密 |
| DFM(CNC) | 0 违规（Ø8×70，L/D=8.75 未报警；阈值约 >10:1） | — |

**判定：部分**。occt 构建对交叉孔是**精确+真 B-Rep**；默认构建体积错 0.03% 且交付面片体（8.6 MB），完全不可用于下游 CAM。

---

## 7. 旋转机械曲面件（叶轮/叶盘/螺旋桨/蜗壳）

**近似可建**：`s07_impeller`（半开式，Ø180，8 片**直**径向叶片 58×6×30，轮毂 Ø60×20，后盖板 Ø180×5，Ø25 通孔）。

- vol **252,247.32660495516**；闭式 252,247.3239（π·900·20 + π·8100·5 + 8×(58·6·30 − 58·6·1) − π·156.25·25）→ **+1.1e-8**。
- STEP **MANIFOLD** 146,778 B，43 PLANE + 3 CYL，AP242；STL 608 三角水密；两种构建**逐字节相同**。

**真实曲面件不可建**（边界）：
1. `loft_g3` 只有 3 个**写死矩形截面**（`width/depth/height/taper`），无截面列表、无引导线、无截面旋转/扭转。实测 `s07b`：自报体积 **116,544**，而导出 STL 体积 **128,640**；用三截面棱柱体公式独立算得 **128,640.0**（两段相似矩形锥台 88,920 + 39,720）⇒ **自报体积偏低 9.4%（静默）**。
2. `sweep` 路径写死 3 点（`length` + `bend_offset`），无法给 3D 路径/扭转/引导线。
3. 内核确实有 `twisted_airfoil_blade_brep` / `build_exact_blisk_brep` / `sweep_ybc_tube_brep`，但**只被 `turbofan_engine.rs` 硬编码示例调用**；DSL 写 `twisted_airfoil_blade(...)` → `Unsupported AetherScript pipeline operation 'twisted_airfoil_blade'`。用户无入口。

**判定：部分**（直叶片近似可建；真实叶轮/螺旋桨/蜗壳 = 失败）。

---

## 8. 齿轮 / 花键 / 螺纹

**齿轮（折线近似）** `s08_gear`：m=2、z=20、压力角 20°，用 **280 点折线**逼近渐开线轮廓，挤出 20，Ø12 孔 + 4×2 键槽。

- vol **22,089.291128770183**；独立值 = 折线 shoelace 面积 1,222.0140547×20 − π·36·20 − 键槽 89.043 = **22,089.2910** → **+4.2e-9** ✅
- STEP **MANIFOLD** 1,005,965 B，**285 PLANE + 1 CYLINDRICAL，B_SPLINE=0** ⇒ 齿面全是平面（折线弦面），**没有渐开线曲面**；两种构建逐字节相同。
- **交付件不一致**：导出 STL 体积 **22,294.6921（+0.93%，+205.4 mm³）**，与 API 自报体积不符（同一模型 `blank` 段两者一致到 1e-8，说明是"孔+键槽"相交区域的网格化问题）。

**螺纹** `s08b_thread`：`drill_hole(thread = "M8", ...)` 实测生成 **Ø9.0 圆柱**（M8 通孔/间隙孔尺寸），不是 M8 底孔 6.8；无任何螺旋几何。
- vol 70,001.3188 = 60×60×20 − π·4.5²·20 − π·3.4²·20（**+0**）；STEP 37,756 B，2 CYL，0 B 样条；无 thread/helix 实体。`helix` 类操作名 → `Unsupported ... pipeline operation`。
- 内核有 `involute_gear_brep` / `helix_spring_brep` / `hex_bolt_threaded_brep`，同样**只被硬编码总装调用**，DSL 无入口。

**花键** `s08c_spline`（8 齿直边）：vol 10,950.56722861674 = shoelace×15 **精确（+0）**，MANIFOLD 34 PLANE。

**判定：部分**（直边花键/折线齿轮可近似；真渐开线、螺旋、螺纹 = 失败）。

---

## 9. 型材框架 / 焊接结构

- `s09c_tube_rhs`（RHS 40×40×2×1000，外盒−内盒）：vol **304,000.0000** = (40²−36²)×1000 **精确**，MANIFOLD 31,879 B。
- `s09_frame`（2 柱 60×60×600 + 横梁 860×60×60，30 mm 搭接）：vol **6,984,000.0000**；闭式 2·2,160,000+3,096,000−2·216,000 = **6,984,000**（−2.7e-16）。
- `s09_frame_gusset`（+2 块三角形筋板 10 厚）：vol **7,024,500.0000** = 6,984,000 + 50,000 − 9,500（筋板与柱重叠）**精确（−5.3e-16）**；17 PLANE MANIFOLD。
- 两种构建逐字节相同；STL 全水密。

**边界**：`aether_search_standard_parts("RHS 40x40x2")` → **unsupported**（目录只有 ISO 紧固件/轴承，且轴承条目自述 "Boundary envelope only: races and rolling elements are not modelled"）；无角钢/工字钢/方管截面库、无焊缝属性、无 BOM、无结构分析（FEA 只做包围盒）。方管=外盒−内盒，没有标准圆角/壁厚公差。

**判定：部分**。

---

## 10. 装配体（重点："有没有产品入口"）

**结论：没有产品入口。** 4 组实验：

1. **多零件声明** `s10a`：`let part_a = box(40³); let part_b = extrude(...@x=100);` → 最终导出**只有最后一个**：vol 64,000（=40³），**part_a 被静默丢弃**。没有 body/part 概念、没有零件树。
2. **多实体并** `s10b`：disjoint union → vol 128,000、水密、单个 MANIFOLD 实体（2 个壳）；但**多体 STEP 拓扑损坏**：
   - N=2/10/100 个分离立方体并集：体积与 STL 都正确（N×1000），但 STEP 恒为 **1 CLOSED_SHELL / 6 ADVANCED_FACE / 6 PLANE**，而 ORIENTED_EDGE 依次 32/96/816 增长（6 个面里塞进几百条边）；快照 `faces` 也恒为 6（100 个体只报 6 个面）⇒ 选择器/DFM/出图只看得到 1 个实体。
   - 同样拓扑的 `box + extrude` 并（`s10b`）却报 12 面/12 PLANE ——**同一拓扑不同构造路径元数据不一致**。
3. **间隙/干涉**：
   - 名义 0.1 mm 间隙（孔 Ø50 H7 + 止口 Ø49.8 + 轴 Ø49.6）→ 求交：默认 **vol 0.0（另一次实测 −1.0），faces=0，watertight=false，HTTP 200**，并导出 **1,801 B 的空 FACETED STEP**；occt 显式报错 `boolean produced no solid ... the tool consumed the base`。**"过盈检查通过"与"求交器坏掉"在默认构建里无法区分。**
   - 真过盈 0.2 mm：vol **94.43627516691868**；闭式 π(25.1²−25²)×6 = **94.4362751669** → **+8e-14**，两种构建一致、MANIFOLD。
4. **MCP 装配工具**：`aether_assemble_kinematic_joint` 的 body 来自"活动实体的包围盒"（返回 `body_bbox_min/max`），即**刚体=包围盒**；`aether_simulate_mechanism_motion` 是**写死的曲柄滑块**（crank 40/rod 80/steps 12 → stroke 80、`min_clearance_mm: null`、clashes 空），与模型几何无关；无配合/约束/自由度求解入口，无实体-实体距离/干涉体积工具，bundle 无 BOM（keys: hlr_dxf/hlr_svg/igs/sheetmetal_dxf/stl/stp/three_mf_base64/top_view_dxf）。

**判定：失败**。

---

## 11. 工程图（能不能出可下厂的图）

对 `s02b_bracket`（21 面机加工件）出图：

| 通道 | [默认] | [occt] |
|---|---|---|
| `/api/export/hlr_svg` | **200**，30,969 B；`<line>`×286，`<text>`×3（只有 "FRONT VIEW (+Y)" 等视图标题），0 圆/0 路径 | **501** `the analytical HLR SVG requires the analytic B-Rep...` |
| `/api/export/hlr_dxf` | **200**，27,409 B；AC1027、$INSUNITS=4(mm)、3 图层；实体 **LINE×286 + CIRCLE×8**；`DIMENSION=0 / TEXT=0 / INSERT=0` | **501** |
| 剖视 `aether_render_section_cut` | 面积 27,437.6 mm²（解析 27,427.0，**+0.04%**）、周长 1,126.8（解析 1,127.25，**−0.04%**）、9 条轮廓，带剖面线 SVG 14,986 B，无尺寸 | **unsupported**（显式原因） |
| 四视图 `aether_render_multiview_vlm_sheet` | 1024×1024 PNG 126,164 B（Top/Front/Right-XRay/Iso 四象限渲染，带网格底），**无尺寸/无标题栏/无技术说明** | 相同 |

**可下厂图要素清点**：尺寸标注 0、公差/GD&T 0、基准 0、标题栏 0、BOM 表 0、视图数量 3（HLR 线框）、剖视有（仅栅格/SVG 剖面线）、表面粗糙度 0。STEP 里也没有任何 PMI 语义实体（DIMENSIONAL/TOLERANCE/DATUM 计数全 0，见 §12）。

**判定：失败**。

---

## 12. 交换格式（把导出件当外部消费者用）

### 12.1 STEP

| 检查项 | 实测 |
|---|---|
| 真 B-Rep 件（s02b） | 123,433 B，`MANIFOLD_SOLID_BREP`×1，AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF；21 ADVANCED_FACE / 1 CLOSED_SHELL；PCURVE **108**、SURFACE_CURVE 46、SEAM_CURVE 8、CIRCLE 32、LINE 114、B_SPLINE_CURVE 16；**悬挂引用 0**；`SI_UNIT(.MILLI.,.METRE.)` |
| 面片件 | `FACETED_BREP`，`ADVANCED_FACE=0`、PCURVE=0（POLY_LOOP），PLANE 数=三角面数（如 S6 8.6 MB/18,084） |
| **面片化阈值（新发现）** | 210×110×20 平板：**8 孔 → MANIFOLD 102,453 B**；**12 孔 → FACETED 2,380,719 B**；16 孔 4,959,659 B；50 孔 26,599,507 B。同族 200×150×50 板 40 孔 → **仍 MANIFOLD 456,548 B**。即"是否精确"取决于零件比例/孔数/合并器校验，**用户无法预测** |
| schema | 解析路径 → **AP242**；occt 实算路径 → **AP214 `AUTOMOTIVE_DESIGN`** + Open CASCADE 头（`FILE_NAME('Open CASCADE Shape Model','1979-01-01T00:00:00',...)`）。同一次会话内两种 schema 混合出现（S16b：默认 AP242，occt AP214） |
| PMI | **0**（AP242 但无 DIMENSIONAL/GEOMETRIC_TOLERANCE/DATUM 实体）→ 不能当"带 GD&T 的 AP242"用 |
| 装配层级 | 单件 NAUO=0；用户模型无装配导出路径（CLI 演示总装的 STEP 有 NAUO，但不是产品入口） |
| 确定性 | 两次独立进程导出同一模型 sha256 相同；occt 圆角路径亦然 ✅ |

### 12.2 IGES / STL / 3MF / DXF

| 格式 | 实测 |
|---|---|
| **IGES** | 只有含真 NURBS 面的 `loft` 件有内容：2,997 B，8 条 type-**128**（NURBS 曲面）记录，S/G/D/T 段齐；**其余所有件 `/api/export/igs` = HTTP 200 + 0 字节**（默认）/ **501**（occt）。bundle 元数据诚实写明 "the kernel's IGES writer supports only NURBS surface entities (type 128)" |
| **STL** | ASCII、可水密；但圆柱按 40 边形内接 → 圆柱类体积偏小（Ø25 轴 −0.41%）；齿轮件 +0.93%（见 §8）；occt 的 B-Rep 网格在 S6 上 +0.02% |
| **3MF** | 仅存在于 MCP bundle（base64，4,077 B zip，成员 `[Content_Types].xml / _rels/.rels / 3D/3dmodel.model`，12 三角、unit=millimeter）→ **纯面片**，无 B-Rep、无颜色 |
| **DXF** | `/api/export/dxf` 恒 **0 字节 200**；可用的只有 HLR DXF（LINE/CIRCLE，无尺寸/文本/图块） |
| **导入** | **不存在**。6 个 HTTP 端点、24 个 MCP 工具均无 STEP/IGES/STL 导入；`aether_decompile_step_to_dsl` 自述 "No STEP file input is accepted from this tool"，且实测**反向生成错误**：对 bracket 生成 6 个"特征"（把 4 个角孔臆造成 `pattern_circular(pcd=222.036)`、出现重名参数 `hole_diam_1` 两次、丢失台阶与型腔），重建体积 **718,036.47（真值 545,147.35，+31.7%）**；对阶梯轴只识别 2 个特征并重建为 `box+fillet`，体积 **183,732.39（真值 123,344.08，+48.9%）** |

**判定：部分**（简单解析件是真 B-Rep 且结构合法；常见特征面片化、无导入、无 PMI）。

---

## 13. 分析能力

| 能力 | 实测 | 判定 |
|---|---|---|
| 质量属性 | snapshot 共 18 字段：`volume_after_mm3`、`surface_area_mm2`、`center_of_mass_mm`、`bbox_min/max`、`is_watertight`…；**没有 mass、没有 density、没有惯量张量、没有主轴、没有回转半径** | 缺 |
| 截面 | 盒 z=25：面积 30,000.000 / 周长 700.000（**精确**）；4 孔板：+0.005%/−0.017%；Ø25 圆柱：面积 **−0.41%**、周长 −0.10%（40 边形）；阶梯轴 z=60：456.23 vs 解析 460.62（**−0.95%**）；`open_polylines=0` | 部分 |
| DFM | CNC 3 轴 + 注塑两条规则集；bracket 报 5 个尖角内竖角（4 真 + 1 疑假阳）；歧管深孔 L/D=8.75 **未报警**；注塑拔模检测有效但受 √2 影响（1.5° 标称实测 1.06°，距 1.0° 阈值仅 0.06°） | 部分 |
| FEA | 明确自述"包围盒悬臂理想化，不是 B-Rep 网格"：200×150×25 盒、1000 N、12×12×5 Hex8、PCG 500 次 → δ=0.06205 mm；Euler-Bernoulli 0.06502（**−4.6%**）；F×2→δ×2 精确（0.03102/0.06205/0.12409）；9×9×9 → 0.06147 | 部分 |
| 干涉体积 | 只有 DSL `boolean_intersect`：正干涉精确（§10），零干涉静默空实体 | 失败 |
| 拓扑优化 | `aether_optimize_topology_sdf` = 在包围盒里生成 Gyroid TPMS 晶格（3,816 三角），不是结构优化 | 名义存在 |
| 曲面连续性/斑马 | `aether_evaluate_surface_continuity` 可用（G0 1.9e-14mm、G1 90°、G2 0）；`aether_render_zebra_and_curvature` 只采样，**斑马条纹自述不可用** | 部分 |

---

## 14. 参数化 / 系列化

**扫描**（`s14_plate`：V = L·W·T − π r² T，L/W/T/hole 全参数化）：

- 5 个 L（80/100/120/150/200）× 3 个 T（5/10/20）= **15/15 次重建体积与闭式解完全一致（rel err = 0.00e+00）**，单次 0.006–0.032 s。
- 孔径 5/10/20 mm → 3/3 **精确**。
- 返回的 `parameters` 元数据完整：group/min/max/step/unit + `±` 公差解析（`param d = 24mm ±0.02mm` → tolerance_lower/upper）。
- 增量缓存有效：bracket 首次 0.224 s → 同源重复 0.005 s。

**边界**：
- `/api/evaluate` **没有参数覆盖字段**（只收 `source_code`/`include_mesh`），改参数必须重发源码。
- 无设计表/多配置/"系列零件"概念（`tools/list` 24 个工具里没有）。
- `@param` 的 min/max **不生效**：`min=10,max=100` 的 w 改成 900 → status ok，vol 360,000（不报错不警告）。
- 重名参数静默后者覆盖（两个 `param w` → 用 20）。

**判定：通过**（重建正确性满分），产品化能力缺设计表。

---

## 15. 鲁棒性 / 错误处理（重点）

**协议层**：缺 `source_code` → **400** `{"error":"Missing string field 'source_code'"}`；非法 JSON → **400**。这两条诚实。

**语义/几何层（25 组）**：全部 **HTTP 200**，错误只藏在内层 JSON-RPC `evaluation.error`（仅"纯注释源码"一例 status=ok 且 0 快照）：

| 输入 | HTTP | 状态 | 结果 |
|---|---|---|---|
| 空源码 / 纯注释 | 200 | unsupported / ok | 0 快照；`/api/export/stp` → 200 + **0 字节** |
| 乱码 / 缺分号 / 括号不闭合 / 未知 op | 200 | error | 错误文本清楚（`Syntax error at 1:1: Unexpected top-level token 'this'`），但**快照/导出保留上一件** |
| 负尺寸 `box(-10,10,10)` | 200 | **ok** | vol **−1000**（负体积被接受） |
| 零尺寸 / `distance=0` | 200 | **ok** | vol 0 "成功" |
| 1e6 mm 立方 | 200 | **ok** | vol 1e18 |
| 未知单位 `10furlong` | 200 | **ok** | 当 10 mm 处理 |
| 自交多边形（蝴蝶结） | 200 | **ok** | vol 0 的"实体" |
| R20 圆角 on 10 mm 立方 | 200 | **ok** | vol **118.54**（原 1000，−88%）无错误无警告 |
| `shell(thickness=8)` on 10 mm 盒 | 200 | error | 报 `Shell offset thickness collapsed...`（诚实）但仍是 200 + 旧快照 |
| pattern count=−3 / 48 / 100000 | 200 | ok | 静默截断/夹取：−3→1 孔；48→**32** 孔；linear 100000→**16×1** |
| 重名参数 / 参数越界 | 200 | ok | 静默覆盖 / 静默接受 |
| 未定义变量 | 200 | error | 报错，但旧快照仍在 |
| Unicode 标识符（`param 宽`） | 200 | error | `Syntax error at 1:1: Unexpected character 'å'` —— 不支持非 ASCII 标识符，但仍是 200 |

**状态污染（最严重）**：先成功导出 baseline（STEP 15,604 B）→ 25 组失败全过程中 `/api/export/stp` **始终返回 15,604 B 的旧模型**；失败响应里的 `snapshots` 也是旧模型。**"重建失败"与"导出成功"在 HTTP 层完全不可区分**。之后重新给合法源码可恢复（11×22×33=7,986 ✓）。
**MCP 空状态**是诚实的：无快照时 `aether_check_dfm_manufacturability` 返回 `supported:false` + "no evaluated snapshot is available ... Hint: call aether_apply_code_patch first"。

**补充实验**（`raw/robust_extra.json`）：
- **源码体积无限制**：1 MB / 5 MB 注释包裹的同一模型都被接受（0.05 s / 0.16 s，vol 1000 正确），没有请求体/源码长度限制。
- **客户端超时/中断**：对 3.5 s 的歧管模型设 1.2 s 客户端超时 → 客户端 `TimeoutError`；服务器 health 仍 200，随后立即重建 30×40×50 盒得 60,000（正确）——**中断不污染后续状态**（但也没有服务端超时/取消机制）。

**判定：失败**。

---

## 16. 性能 / 规模

| 模型 | 步数 | `include_mesh=false` 载荷 / 用时 | `include_mesh=true` 载荷 / 用时 | STEP |
|---|---|---|---|---|
| 100×80×50 盒 | 1 | 8.6 KB / 0.001 s | 12.1 KB / 0.001 s | 15.6 KB MANIFOLD |
| 阶梯轴 | 18 | 243 KB / 0.35 s | 4.16 MB / 0.13 s | 130 KB MANIFOLD |
| 平板（15 步） | 15 | 181 KB / 0.22 s | 3.00 MB / 0.12 s | 123 KB MANIFOLD |
| **29 步箱体（28 孔）** | 29 | 504 KB / **12.09 s** | **22.17 MB** / 0.68 s | 324 KB MANIFOLD |
| **50 孔板（显式 50 步）** | 51 | **48.15 MB / 98.79 s** | **372.41 MB** / 13.09 s | **26.6 MB FACETED** |
| 50 孔板（linear_pattern） | 2 | 1.24 MB / 46.22 s | 6.07 MB | 8.24 MB FACETED |
| 圆阵列 48（实际 32） | 2 | 55.6 KB / 22.01 s | 1.80 MB | 366 KB MANIFOLD |
| 20 筋板 | 41 | 1.51 MB / 0.37 s | 3.46 MB | 742 KB MANIFOLD |
| 歧管 | 14 | 4.33 MB / 3.56 s | 50.43 MB / 1.54 s | 8.62 MB FACETED |
| 100 分离立方体并 | 200 | 4.06 MB / 0.61 s | 9.65 MB | 421 KB（**拓扑损坏**，见 §10） |

- **响应体积**：29 步即 22.17 MB（与"24 MB"提示一致）；50 孔件即使 `include_mesh=false` 仍 48 MB —— 因为每个快照都带完整 `faces[]`/`edges[]` 元数据（每孔 40 条边 + 收敛后的 55,580 个三角面描述）。
- **时间**：50 孔 98.8 s（另一侧 46 s/22 s 的 pattern 路径更慢），属"分钟级单件重建"。
- **内存**：处理完 50 孔后服务进程工作集 ~304 MB；连续 5 次歧管重建 +7 MB（增长不显著）。
- **静默规模上限**：`pattern_circular` clamp 32、`linear_pattern` 每向 clamp 16；超过后**不报错**，几何数量与用户意图不符。

**判定：失败**（>32 孔即不可用；但小件性能与缓存正常）。

---

## 17. 交叉维度汇总

### 17.A 两种构建差异（同一模型、同一命令）

| 模型 | [默认] | [occt] | 差异性质 |
|---|---|---|---|
| `s02b_bracket`（无倒角） | MANIFOLD 123,433 B / AP242 | **逐字节相同** | 解析路径成功时 occt 不参与 |
| `s02`（+2 mm 倒角） | 545,202.14 / FACETED 832 KB | **ERROR**（选择器在闭环圆边上崩溃） | occt 更"诚实"但直接失败 |
| `s03`（+R12 圆角） | 1,736,742.27 / FACETED 3.0 MB | **ERROR**（22.491° 凸凹不可判） | 同上 |
| `s03b`（无圆角） | 1,736,537.3206 / MANIFOLD | 逐字节相同 | — |
| `s06b`（交叉孔） | 886,926.36（**+284.25 错**）/ FACETED 3.1 MB | **886,642.1119（精确）** / MANIFOLD 61 KB / AP214 | occt 实算，默认解析错 |
| `s06`（歧管） | 831,420.48 / FACETED 8.6 MB | 830,909.33 / MANIFOLD 159 KB | 同上 |
| `s16b`（50 孔） | 442,445.69（+0.018%）/ FACETED **26.6 MB** | 442,365.05（精确）/ MANIFOLD 285 KB | 同上 |
| 圆角箱（100×80×50, R6） | 390,953.74 / FACETED（面片） | 393,181.66 / **MANIFOLD 12 CYL + 8 SPHERE** | 真滚动球仅在 occt |
| 箱+孔+R3 圆角 | 382,844.50 / FACETED | 382,292.32 / MANIFOLD 13 CYL | 同上 |
| shell(盒+通孔) | 82,275.73 / FACETED | **逐字节相同**（FACETED） | occt 失败后**静默回退到解析**（无警告） |
| HLR SVG/DXF、IGES、剖视 | 可用（或 200+0 字节） | **501 / unsupported（显式原因）** | occt 缺 2D 通道 |
| STEP schema | AP242（自写器） | 实算体 **AP214 AUTOMOTIVE_DESIGN** | schema 分裂 |
| 确定性 | 两次进程同 sha256 | 两次进程同 sha256 | ✅ |

**要点**：两构建**能力互斥**——真 B-Rep 圆角/交叉孔只在 occt；2D 出图/IGES 只在默认。且 occt 在常见选择器（`parallel(+Z)` 遇闭环圆边、拔模棱边圆角）上会**整体失败**，不是"自动更好"。

### 17.B "看起来成功其实错了"新发现（每条都有独立量值）

1. **交叉深孔体积错**：默认 886,926.36 vs 精确 886,642.11（**+284.25 mm³，+0.032%**），occt 精确。
2. **多孔布尔链系统性偏大**：210×110×20 板 33 孔 +0.0146%、40 孔 +0.0178%、50 孔 +0.0182%；occt 全部精确。
3. **注塑件体积偏大 0.035%**（40 M 采样 MC 32,825.93±1.1 vs 内核 32,837.35，差 11.4 mm³ = 10σ；而内核自报体积与其自身 STL 只差 0.007%）。偏差方向与 §17-B2 一致（解析布尔链偏大），但未能归因到单一特征，列为待复核小偏差。
4. **拔模角只有 70.7%**：命令 2° → 实测 1.414°；命令 1.5° → 1.0607°（用顶面内缩 2.049 mm @83 mm 高度反算，并按体积积分复核 3e-6）。
5. **多体并 STEP 拓扑损坏**：N 个分离体 → 恒 1 CLOSED_SHELL / 6 ADVANCED_FACE / 6 PLANE，ORIENTED_EDGE 却随 N 增长（32/96/816）；体积与 STL 正确、快照 `faces` 恒 6。同一拓扑用 `box+extrude` 则报 12 面 —— 元数据随构造路径不一致。
6. **多零件静默丢件**：两个 `let` 只导出最后一个（64,000 而非 128,000）。
7. **失败后旧件继续可导出**：22 组失败全部仍能 200 + 上一件 STEP；调用方无法区分。
8. **零/空结果当成功**：零间隙求交默认 vol 0.0/−1 + 空 STEP 1,801 B（HTTP 200）；纯注释源码 → 0 快照 + 0 字节 STEP 200。
9. **倒角加料**：带孔板倒 2 mm，体积 **+54.79**（应为 −≈220），STEP 面片化 832 KB。
10. **铸件 R12 圆角方向反了**：+204.95（应 −≈10,300），面片化 3.0 MB；occt 直接报错。
11. **实心回转体 STEP 面片化**：单草图阶梯轴体积精确但 STEP 720 PLANE/322 KB（环状回转体才精确）。
12. **放样体积自报错 9.4%**：`loft_g3` 报 116,544，网格/独立棱柱体公式 128,640（另一次 taper=0.65 时差 4.7%）。
13. **齿轮 STL 与 API 体积不一致**：自报 22,089.29（独立 shoelace 复核正确），导出 STL 22,294.69（**+0.93%**）。
14. **反向工程重建错件**：可读回的特征 DSL 重建 +31.7%（bracket）/+48.9%（轴）。
15. **圆角/抽壳静默降级**：`shell(盒+通孔)`、`fillet(圆柱端边)` 在两构建下结果逐字节相同（occt 回退解析），无警告；`healing_warning=null`。
16. **静默夹取**：pattern_circular 48→32、linear 100000→16×1、count −3→1。
17. **`thread="M8"` 得到 Ø9.0 间隙孔**（无螺纹，也不是 6.8 底孔）。
18. **负尺寸被接受**：`box(-10,...)` → 体积 −1000，status ok。
19. **R20 圆角 on 10 mm 盒**：118.54 mm³ "成功"（−88% 体积）。
20. **`unfold_dxf` 空操作"成功"**；`/api/export/dxf` 恒 0 字节 200。
21. **IGES 空载荷**：非 NURBS 件 200+0 字节（bundle 元数据里却诚实写明不可用）。
22. **参数 min/max 不生效**（900 > max 100 静默接受）；重名参数静默后者生效。
23. **面片化阈值不可预测**：210×110×20 板 8 孔精确、12 孔面片化；200×150×50 板 40 孔仍精确。
24. **`unfold_dxf`/`route_tube_ybc`/`export_stp` 在流水线中返回原实体**（op_kind 记成 SheetMetalFlange），属假成功。

### 17.C 错误是否诚实

| 层 | 行为 | 评价 |
|---|---|---|
| HTTP 协议 | 缺字段/坏 JSON → 400 + 明确 error | 诚实 |
| `/api/evaluate` 语义 | 25/25 → **200**，错误在 `evaluation.error`（code −32000） | 不诚实（状态码不反映失败） |
| 错误文本 | 多数具体（"Syntax error at 3:60..."、"Shell offset thickness collapsed..."），带 suggestion | 好 |
| 失败后状态 | 不清空：旧快照 + 旧导出继续 | 危险 |
| `/api/export/igs` | 默认 200+0 字节；occt 501+原因 | 默认不诚实 |
| `/api/export/dxf` | 恒 200+0 字节 | 不诚实 |
| `/api/export/stp` 空件 | 200 + 1,801 B "合法"STEP | 不诚实 |
| MCP 工具 | 无快照/不支持时 `supported:false` + reason + hint | 诚实 |
| occt 不可用通道 | 501 + 原因 | 诚实 |
| 几何近似 | `healing_warning` 全 null，无"降级"标记；STEP 面片化是唯一线索 | 不诚实 |

### 17.D 文档/自述 vs 实测

1. README："82 个演示零件中 75/82 导出真 MANIFOLD，7/82 诚实声明 FACETED"。**实测用户模型路径面片化普遍**：带倒角板、R12 铸件、交叉孔阀块、shell+孔、12 孔以上平板、实心回转体全部 FACETED。该统计只对三个硬编码总装成立，**不代表 .aether 用户模型的交付质量**。
2. README/架构："aether-assembly: assembly mate solver, mechanism kinematics, voxel FEA, DFM checks, 3D sheet metal & piping"。**产品入口实测**：mate solver 无入口（关节只接包围盒刚体），mechanism 是写死曲柄滑块，3D sheet metal 是平板 + 空操作 `unfold_dxf`，piping 的 `route_tube_ybc` 返回原实体。
3. `aether_export_manufacturing_bundle`（"manufacturing bundle"）：只含 stp/igs/stl/3mf/hlr_svg/hlr_dxf/top_view_dxf/sheetmetal_dxf，**无尺寸、无公差、无 BOM、无工艺**。
4. `aether_decompile_step_to_dsl`：名称暗示 STEP 导入，描述承认 "No STEP file input is accepted"；实测输出重建错误（+32%/+49%）。
5. README："Determinism — byte-identical STEP across independent build processes" → **实测成立**（默认与 occt 各 2 进程 sha256 相同）✅。
6. README："BSP booleans with 0.1 µm seam-weld tolerance" → 相切布尔在两构建下产生非流形/报错，0.1 µm 级别焊缝不可依赖。

---

## 18. "能做到哪一步停下"——边界总结

| 能力 | 能稳定做到 | 明确的停止点（实测） |
|---|---|---|
| 拉伸/布尔/直孔/多边形 | 平面棱柱、任意平面法向拉伸、圆柱孔、多边形（含凹多边形）挤出；体积/面积闭式级精确（1e-15~1e-8）；STEP 真 MANIFOLD（AP242 + PCURVE） | 相切布尔；>8–12 孔的板可能面片化；倒角/圆角触发面片化 |
| 回转体 | 环状/管状 360° 与任意角度回转精确；堆叠圆柱做的阶梯轴精确 MANIFOLD | 剖面触轴的实心回转体 → STEP 面片化；圆形棱边倒角/圆角不可用 |
| 拔模 | 体积/几何按 **tan(draft)/√2** 生效（可精确核算） | 标称角只有 70.7%；拔模棱边圆角在 occt 不可判凸凹而整体失败 |
| 圆角/倒角 | 平面直棱圆角在 occt 是真滚动球（可用）；倒角在默认构建部分正确 | 默认构建圆角是折线近似（box R6：−0.567%）；重塑件/圆柱棱/带孔件倒角算错且面片化；occt 遇闭环圆边选择器直接失败 |
| 抽壳 | 简单盒开口精确（73,068.0，两构建一致） | 带通孔的抽壳两构建都静默回退 FACETED |
| 注塑件 | 薄壁+筋+BOSS+侧窗+倒扣几何可建成 MANIFOLD（71 面，AP242） | 拔模 1.06°/1.5°；无倒扣/滑块/冷却/翘曲分析；DFM 阈值受 √2 影响 |
| 钣金 | `sheetmetal_flange` 只是 2 mm 平板 | 无折弯/K 因子/展开；`unfold_dxf` 空操作；DXF 恒 0 字节 |
| 齿轮/花键/螺纹 | 折线近似的齿轮/直边花键可建（体积精确、MANIFOLD） | 无渐开线曲面（285 平面/0 B 样条）；无螺旋/螺纹几何；`thread=` 只是孔径映射 |
| 交叉孔/阀块 | occt 构建：体积精确 + MANIFOLD + AP214 | 默认构建：体积 +0.03% 错 + FACETED 8.6 MB；无流道/最小壁厚/交叉孔 CFD |
| 叶轮/叶片 | 直叶片+轮毂+盖板的近似叶轮可建（精确 MANIFOLD） | 无扭转/翼型/引导线/截面旋转；loft 体积自报错 9.4%；内核叶轮函数无 DSL 入口 |
| 型材/焊接 | 方管/框架/筋板都能以实体布尔精确建模 | 无型材库/焊缝/BOM/结构分析；标准件库只有 ISO 紧固件与轴承包络 |
| 装配 | 单个"零件"内可并多个不相交实体（体积正确） | 无装配模型：只导出最后一个 let；多体 STEP 拓扑损坏；无配合/干涉体/距离/BOM；关节=包围盒刚体+写死曲柄滑块 |
| 工程图 | 默认构建能出 HLR 线框 SVG/DXF、剖面 SVG、四视图 PNG | 无尺寸/公差/GD&T/标题栏/BOM；occt 构建 2D 全 501 |
| 交换 | 简单解析件的 AP242 真 B-Rep（含 PCURVE）可交付；STEP 确定性成立；3MF 面片可用 | 常见特征面片化（12 孔即触发）、AP214/AP242 分裂、无 PMI、IGES 仅 NURBS、无任何导入 |
| 分析 | 体积/面积/质心/包围盒/水密；截面（平面件精确，圆柱 −0.4%）；DFM 启发式；包围盒 FEA | 无质量/密度/惯量/主轴；无 B-Rep 网格 FEA；无实体距离/干涉体积工具；无配合公差分析 |
| 参数化 | 参数重建精确（15/15 误差 0）；缓存有效 | 无参数覆盖 API、无设计表/多配置、min/max 不校验 |
| 错误处理 | 语法/协议错误文本具体；MCP 空状态诚实 | 语义错误全 200；失败后保留旧件；负/零/自交/超大参数静默接受；静默夹取 |
| 规模 | 单件 <30 步、<~30 孔、<1 MB 载荷可用 | 50 孔：99 s / 48 MB 轻载荷 / 372 MB 全载荷；>32 孔 pattern 静默截断；大件 STEP 面片化爆炸（26.6 MB） |

**本文结论**：AETHER-CAD 在"**解析几何 + 参数化单件**"上是一套可核验的内核（多项指标到闭式解级），作为**工业 CAD 产品**则停在：**任何需要真 B-Rep 圆角/拔模、装配、工程图、钣金、齿轮螺纹、外部交换、规模化的工程场景**。其最危险之处不是"做不到"，而是**做不到时仍以 HTTP 200 + 可导出文件的形式返回**（旧件、空件或面片件），把失败成本转嫁给下游。

---

## 附录 A：判定与量值来源

- 每类代表件的 `evaluate` 体积、面数、STEP/STL/DXF/SVG 统计均来自 `raw/matrix_raw.json`（66 条 build×model 记录）；汇总在 `matrix.json`。
- 独立期望值：`tools/verify_math.py`（闭式 + 数值积分 + 40 M 采样 MC），逐项见 `matrix.json.rows[].expected_volume / rel_error`。
- 鲁棒性：`raw/robustness.json`（25 组）；性能：`raw/perf.json`；参数扫描：`raw/sweep.json`；MCP 明细：`raw/mcp_detail.json`。
- 关键导出件样本：`samples/`（s01/s02b/s06occt 的 STEP、空件 STEP、loft IGES、HLR DXF、multiview PNG）。

## 附录 B：复跑

```bash
cd G:/newcad/target/deep-c
python tools/gen_models.py && python tools/gen_models2.py   # 生成 33 个模型
python tools/final_run.py matrix      # 66 次 evaluate + 6 种导出 × 2 构建（约 15 min）
python tools/final_run.py robust      # 25 组错误输入 + 状态污染（约 1 min）
python tools/final_run.py perf        # 10 个规模件（约 6 min，50 孔占 2 min）
python tools/final_run.py sweep       # 18 次参数扫描（约 1 min）
python tools/final_run.py analysis    # 质量属性/FEA/截面/3MF（约 1 min）
python tools/build_matrix.py          # 生成 matrix.json（含独立期望值核对）
```
