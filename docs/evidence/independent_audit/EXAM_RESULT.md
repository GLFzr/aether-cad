# HTC-180 注塑外壳考题 · 独立实测报告

> 考生：独立审计员（无本仓库历史记忆），同时是出题人。
> 考题：同目录 `INDUSTRIAL_EXAM.md`（HTC180 手持终端下壳 / 上盖 / PCB，两板模，PC/ABS）。
> 对象：`G:\newcad` 的 `aether-app`，**两种构建分别实测**：
> `[默认]` = `cargo build -j 1 -p aether-app`；`[occt]` = `--features occt`。
> 方法：只用产品入口（`--serve` 的 `POST /api/evaluate`、`/api/export/*`、`/api/mcp`）。
> 不用产品库内部调用。全部模型/脚本/原始输出见 `models/`、`tools/`、`evidence/`；
> 原始大件（STEP/STL）在 `G:/newcad/target/audit-b/out/`。
> 独立验算：STL 散度定理积分（体积/质心/惯量/2-流形）、闭式解特征体积链、STEP Part-21 实体普查、剖切轮廓几何分析。
> **没有修改任何产品代码。**

---

## 0. 一句话结论

**今天用这个软件做这道题，会卡在"把模型变成能发模的数据"这一步（第 6 步工程交付），
而几何建模本身在第 1–5 步是可以做完的：30 步、2.3 s、体积与闭式解差 0.0025%。**
具体地：

* `[默认]` 能把三件建出来、体积/质心/水密全部对得上；但**图纸要求的 R6 圆角被自动降级成 R0.49 折面**、
  **内圆角 R0.8 被静默丢弃**、**拔模只有 1.06°（要求 1.5°）**，最终 **STEP 是 9,840 个平面的面片体**、
  **二视图 0 个尺寸**、**质量表没有惯量**。数据"看起来成功"，供应商拿到的是不能参数化、不能做模具补面的面片。
* `[occt]` 能把单个零件的真圆角做对（滚动球圆角体积与 Minkowski 闭式解**逐位相同**），
  但**同一套带圆角堆栈的真实零件直接崩**：下壳 83–177 s 后 **0 个快照、无导出**（圆角选择器在闭合圆边上报错 /
  OCCT 圆角 469 条边装不下），上盖 1.5 s 同样报错；能跑的"无圆角下壳"也要 **88.3 s**（默认构建 1.5 s 的 59 倍）。
* 损失：**一次模具厂 DFM 复核 + 一轮 T0 试模**（因为缺陷不是"报错"，而是"通过"）。若强行交付，
  供应商按 R0.49 / 1.06° 开模，密封槽、BOSS 与配合面全部按错误数据加工。

**卡点排序（按"交付物能不能用"）：**
1. `[默认]` 圆角 → 折面 + 降级（R6→0.49，内圆角 0），STEP 退化为面片；
2. `[默认]` 拔模 → 实测 1.06°（要求 1.5°），且是**系统性 cos45° 错误**（可补偿，但参数不再是图纸值）；
3. `[默认]` 2D 图 → 0 尺寸、0 文字、只有线；`igs`/钣金 `dxf` 返回 HTTP 200 + 0 字节；
4. `[默认]` 质量属性 → 无密度/质量/惯量入口（惯量只能自己从 STL 积分）；
5. `[occt]` 真实零件圆角堆栈 → 整份模型评估中止（0 快照），无部分结果；
6. `[occt]` 性能 → 88 s/件（59×），且每步线性增长到 8.4 s。

---

## 1. 评分表（设计室口径：通过＝能直接发模/发客户）

| 维度 | 考核内容 | `[默认]` | `[occt]` | 关键实测证据 |
|---|---|---|---|---|
| **D1 几何表达力** | 多级特征树、拔模面、密封环槽、锥面 BOSS、X 轴向孔 | **部分** | **部分** | 三件 30/17/5 步建成；下壳 V=96,220.443 vs 闭式链 96,221.306（**−0.0009%**）；密封槽 1.200 宽×0.9 深、唇边/腔体间隙 0.296 均可从剖切复算。但**锥面 BOSS 只能靠 revolve 造**，revolve 的 STEP 天生是面片（见 §3.3）；且非 Z 向特征只能靠 `drill_hole(axis=)`。 |
| **D2 特征（圆角/拔模/抽壳/阵列）** | R3/R4/R6/R0.8、1.5° 拔模、DFM | **失败** | **失败（更糟：建不出来）** | 下壳 `fillet(radius=6)` → **fallback 0.4889**（警告）；实测 4 角面积减少 0.280 mm²，与 R0.489 两段折面模型预测 0.280 逐位一致；内圆角 `dV=0.000`（F/E 不变）=**静默空操作**。上盖 R4→**0.1416**。拔模实测 **1.0608°**（1.5° 名义）。`[occt]`：R6 圆角单件探针正确（393,181.662 = Minkowski 闭式解），但真实零件 0 快照崩溃。 |
| **D3 参数化重生** | 3 组变体 + 参数驱动 | **通过（有警告）** | **失败** | `[默认]` wall=2.8 → 93,178.636（预测 −3,051.2，实测 −3,030.9，0.7%）；draft=2.0 → 95,891.770（预测 −311.3，实测 −317.8）；height=34 → 102,862.142（预测 +6,657.0，实测 +6,652.6，**0.07%**）；全部 30 步、水密。`[occt]` 基准模型就 0 快照。 |
| **D4 公差与 DFM** | F1–F9（壁厚/拔模/内圆角/BOSS 壁/筋/槽壁/无倒扣） | **失败** | **失败** | `InjectionMolding` 审计只有 1 类规则：**"N 个竖直面拔模 <1.0°"**（下壳 22 面、上盖 20 面）。它**放过了 1.06° 的拔模不足**（阈值 1°，图纸要求 1.5°）、**看不见 R0.49 的假圆角与丢失的内圆角**、**不查壁厚/BOSS 壁/筋厚/倒扣**。下壳另报 1 条 `ERR_CATASTROPHIC_OVERCUT` 假阳性（把"环槽工具体"当零件特征）。壁厚 1.8 mm（低于 F1 的 2.2）与槽宽 3.0（切断内壁）都能"水密通过"（§3.7）。 |
| **D5 装配与干涉** | A1–A6、R7（名义=0，注入 0.5 mm >0 且量级对） | **通过（有重大限制）** | **失败** | `[默认]` 三对干涉：名义 **0.000 / 0.000 / 0.000**；注入唇边 −0.5 mm → **248.032 mm³**（手算 248.43，**−0.16%**）；粗注入 −2.8 mm → 1,828.556。**它真的抓出过我设计里的一处真冲突**（PCB 底面 7.7 与 6 mm 高筋顶 9.0 → 296.392 mm³）。限制：没有装配模型（无配合/DOF/BOM），只能把三份源码拼进一个文件求交；没有实体-实体距离；空交集报 `watertight=false`。`[occt]`：下壳建不出，装配无从谈起。 |
| **D6 工程交付** | T2 STEP AP242 解析、T3 二视图带尺寸、T4 质量表 | **失败** | **部分（单体）/失败（整套）** | `[默认]` 下壳 STEP：AP242 但 **`FACETED_BREP`=1、`ADVANCED_FACE`=0、`PLANE`=9,840、`CYLINDRICAL`=0、`CONICAL`=0、`PCURVE`=0**，4.4 MB；**拔模 BOSS 的圆锥面变成 40 个平面**。上盖的解析体 `hull+唇边并集`（26 面/326 PCURVE）在加显示窗+4 沉孔后退化为 **7,844 平面/3.65 MB**，再加圆角变 **8,240 平面/3.84 MB**（更早一版无台肩的上盖曾是 37 面/160 KB 解析体）。二视图：SVG 6,508 条线 + **3 个文字**（只有视图标题）；HLR DXF 6,508 LINE + 6 CIRCLE + **0 个 `DIMENSION`、0 个 `TEXT`**。质量：快照有体积/面积/质心，**无密度/质量/惯量**。`[occt]` 无圆角下壳 STEP 是**真解析 B-Rep（AP214、524 面、7 圆柱）**，但**不是 AP242**、产品名退成 `COMPOUND`；带圆角的真实零件建不出。 |
| **D7 可验证性** | R1/R2 + 独立复核 | **部分** | **部分** | 独立 STL 积分：下壳 9,214 三角面，体积 96,220.461 vs 内核 96,220.443（**+0.00002%**），质心 (90.2118, 55.0000, 8.2514)，闭合 2-流形、非流形边 0；上盖/PCB 同理。体积链 24 个特征逐个对账，19 个 <1e-6。**但**：内核不提供惯量（`[默认]`），STEP 不能回读校验（无 `read_step` 产品入口），所以惯量/往返必须外挂（本报告用 STL 积分）。 |
| **D8 鲁棒性** | 极端参数、失败恢复 | **部分** | **部分** | 5 组极端参数（wall=1.8、draft=0、height=20、groove_w=3.0）全部"成功"：30 步、`watertight=true`、只有同样的 2 条圆角警告。**没有任何 DRC**：wall=1.8 低于最小壁厚、groove_w=3.0 直接把内壁切穿（z=29.5 剖面从 4 条轮廓变 2 条，面积 988.8→505.3），仍报水密成功。失败恢复：`[occt]` 失败时是整份 0 快照，没有部分结果可回退。 |
| **D9 性能** | 单件 ≤30 s | **通过** | **失败** | `[默认]`：下壳 30 步 **2.35 s**（基线 28 步 1.49 s）、上盖 0.39 s、PCB 0.06 s、装配 55 步 3.46 s；剖切 0.16–0.25 s；面连续性工具 6.8–7.0 s（偏慢）。`[occt]`：无圆角下壳 **88.3 s（59×）**，逐步骤 0.1→**8,446 ms**；带圆角下壳 83 s 后失败；重排特征序 177 s 后失败。 |
| **D10 过程真实性** | 迭代、变更、可追溯 | **部分** | **失败** | 我作为设计师确实迭代了 ~12 轮（密封槽、唇边、PCB/筋 Z 链、沉孔 Z 语义、工具体顺序），软件支持 `let`+`@param`+回滚工具；但**每次迭代都要靠我自己算体积/剖面积才知道对错**，软件给的 `volume_delta` 在 `counterbore` 上还是错的（见 §3.6），且没有一次"这个特征做错了"的主动提示（除了圆角降级警告）。 |

**评分口径**：`通过` = 该维度产物可直接发模/发客户；`部分` = 要人工补一步或要返工，但路径存在；`失败` = 产物不能用或"看起来能用但是错的"。

---

## 2. 逐维度实测（命令 / 原始输出 / 判定）

### 2.0 环境与驱动

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/audit-b
cargo build -j 1 -p aether-app && cp target/audit-b/debug/aether-app.exe target/audit-b/aether-app-analytic.exe
cargo build -j 1 -p aether-app --features occt && cp target/audit-b/debug/aether-app.exe target/audit-b/aether-app-occt.exe
# 冷构建 2m59s（默认）、约 4m（occt）
```

驱动脚本 `tools/driver.py` 只调产品 HTTP 接口：
`POST /api/evaluate {"source_code":...}` → `POST /api/export/<kind>` → `POST /api/mcp`。

```bash
python tools/driver.py --exe aether-app-analytic.exe --port 7961 \
  --src models/htc180_base.aether --out out/default_base \
  --exports stp,stl,hlr_svg,hlr_dxf,dxf,igs --mcp tools/calls_base.json --no-mesh
```

原始输出（下壳生产模型，`[默认]`）：

```
[evaluate] 30 steps, 2346 ms, error=None
   0 extrude     Extrude          V=    589179.603 dV=  589179.603 wt=T F=  6 E=  12    0.2ms
   2 boolean_subtract BooleanSubtract V= 95422.905 dV= -493756.698 wt=T F= 11 E=  34    0.9ms
  13 boolean_union BooleanUnion    V=     95569.800 dV=     146.895 wt=T F= 13 E= 166    2.0ms
  17 boolean_union BooleanUnion    V=     96550.658 dV=     540.174 wt=T F= 19 E= 763    9.1ms
  20 boolean_subtract BooleanSubtract V= 96961.829 dV=    -669.177 wt=T F= 32 E=1539   23.7ms
  21 drill_hole    BooleanSubtract V=     96942.275 dV=     -19.554 wt=T F= 34 E=1628   33.0ms
  25 drill_hole    BooleanSubtract V=     96849.118 dV=     -34.494 wt=T F= 38 E=2077   48.7ms
  27 drill_hole    BooleanSubtract V=     96583.594 dV=    -231.031 wt=T F= 40 E=2422   49.9ms
  ...
  28 fillet        Fillet          V=     96209.583 dV=     -10.860 wt=T F= 59 E=2719  386.3ms  WARN: radius 6.00 -> 0.49
  29 fillet        Fillet          V=     96209.583 dV=       0.000 wt=T F= 59 E=2719    0.3ms  WARN: radius 0.80 -> 0.48
```

---

### 2.1 D1 几何表达力 —— `[默认]` 部分 / `[occt]` 部分

**做法**：下壳 = 拔模外形 − 拔模内腔 + 4 个锥面 BOSS + 3 条筋 − 矩形密封环槽 − 4 盲底孔 − 2 底面过孔 − 1 侧向 Ø10（轴向 +X）；上盖 = 拔模浅盒 + 底板台肩 + 悬挂唇边 + 4 沉孔 + 90×50 显示窗 − 2 处圆角。

**闭式解对账**（`tools/verify_base_volume.py`，把 kernel 的**角平分线拔模**模型算进去）：

```
a_eff = 0.01851624 -> effective draft 1.0608 deg (drawing asks 1.5000 deg)
outer drafted prism           589179.6033
cavity drafted prism         -493756.6984   (kernel step2: -493756.6984, 0.0000%)
boss frustum x4                 590.0019   (kernel x4: 587.5788, -0.41%)
rib prism x3                   1197.0561   (kernel x3: 1197.0561, 0.0000%)
gasket groove                  -608.8608   (kernel: -608.8608, 0.0000%)
boss pilot x4                   -78.2172   (kernel: -78.2172, 0.0000%)
floor hole x2                   -68.9876   (kernel: -68.9876, 0.0000%)
side gland D10                 -231.0310   (kernel: -231.0310, 0.0000%)
TRUE-CONE chain = 96221.3064   |  40-GON chain = 96222.8663  |  kernel = 96220.4430
kernel vs true-cone chain: -0.00090% ；kernel vs 40-gon chain: -0.00252%
```

**判定：部分。**
- 几何表达力本身够用：**多级布尔树、拔模面、环槽、锥面 BOSS、X 轴向孔、非 Z 向切除**都能表达，体积链 24 个特征逐项吻合（19 项 <1e-6，4 个 BOSS 因 40 边形代理低 0.41%）。
- 缺口：① 球/圆环/NURBS 面没有用户入口（只能吃解析体）；② 锥面 BOSS 只能 `revolve`（而 revolve 的 STEP 是面片，见 §3.3）；③ 无旋转/平移算子，60° 均布特征要手算标架（我这次恰好都是正交特征才没写 6 段手算代码）；④ 草图点只吃字面量，无法参数化轮廓。

### 2.2 D2 特征 —— `[默认]` 失败 / `[occt]` 失败

**（a）圆角：不是圆角，是两段折面，还会被静默降级。**

探针 `models/p_fillet_box.aether`（100×80×50，R6，全凸边）：

```
[evaluate] 2 steps, 17 ms
   1 fillet  Fillet  V=390953.735  dV=-9046.265  F=18  E=274
```
`[occt]` 同一模型：
```
   1 fillet  Fillet  V=393181.662  dV=-6818.338  F=26  E=56   (24.4 ms)
```
独立验算：`[occt]` 值 393,181.662 **恰好等于**"内盒 (88,68,38) ⊕ 半径 6 球"的 Minkowski/Steiner 闭式解
`88·68·38 + 2(88·68+68·38+38·88)·6 + π(88+68+38)·36 + (4/3)π·216 = 393181.662`。
`[默认]` 少 2,228 mm³（−0.567%），因为它的"圆角"是 3 点折线（2 段）沿边切出来的倒棱。

剖切复算（`aether_render_section_cut`，z=25）：

```
corner bl: 38 pts ；radius from corner centre: min=5.546218 max=6.000000
2 straight run(s) detected:
  run 0: (0.0000,6.0000)->(1.7574,1.7574) len=4.5922 dir=-67.50 deg
  run 1: (1.7574,1.7574)->(6.0000,0.0000) len=4.5922 dir=-22.50 deg
径向最大偏差 = -0.453782 mm（理想圆弧应为 0）
```
→ 截面是两条直线（−67.5° / −22.5°），不是 R6 圆弧；与"顶点沿角平分线取弧中点"的两段折面模型**逐位一致**。
截面积也吻合：实测 7,957.823 vs 两段折面模型 `8000−4·(2.637·(6/3)²)=7957.83`；理想 R6 = 7,969.10。

**真实零件上更糟**（下壳，R6 名义）：

```
28 fillet Fillet V=96209.583 dV=-10.860 ... WARN {'requested_value_mm': 6.0,
  'fallback_value_mm': 0.48888745117187504,
  'reason': 'Requested fillet radius 6.00mm exceeds geometric wall/face span (0.50mm); binary-search degraded to 0.49mm'}
```
实测 z=10 截面：外形面积 1,673.879 → 1,673.599（Δ0.280 mm²）；两段折面 R=0.489 的四角去除量
`4·R²·(2.637/9) = 0.280` —— **R6 要求实际做出来是 R0.49（12 倍偏小）**，而且整件已被降级（不是局部）。

上盖 R4 更夸张：`fallback_value_mm 0.1416`（28 倍偏小）。
R40 过大的圆角（Lead 独立验证）在两种构建下都返回体积 191,313.377（−52.2%）、`watertight=true`、**无警告** —— 已不是圆角。

**（b）内圆角：完全不做，且是静默的。**

探针 `models/p_concave_fillet.aether`（盒 + 型腔，4 条凹竖边 R5）：
```
[默认]  3 fillet Fillet V=267200.000 dV=0.000 F=11 E=30     <- 空操作
[occt]  3 fillet Fillet V=267672.124 dV=+472.124 F=15 E=40  <- 理想值 4·R²(1−π/4)·22 = 472.12
```
读源码确认根因（`crates/aether-kernel/src/healing.rs`）：
`filter(|e| edge_set.contains(&e.edge_id) && e.convexity == EdgeConvexityTag::Convex && ...)` —
**只处理凸边**；凹边永远被过滤掉，返回原实体，不报错。
真实零件上：下壳 `fillet(edges(concave), 0.8)` → `dV=0.000`、F/E 不变（只留一条 `WARN ... degraded`，内容自相矛盾：既说降级到 0.48，又什么都没做）。

**（c）拔模：系统性 cos45° 错误（角平分线偏移）。**

探针 `models/p_draft_box.aether`（100×80×40，draft=1.5°），剖切：

```
z= 2.000 width=99.9259   z=10.000 width=99.6297
z=20.000 width=99.2594   z=38.000 width=98.5928
```
每侧斜率 `(99.9259−98.5928)/2/36 = 0.018517` → **实际拔模 1.0608°**。
读源码确认（`brep.rs::extrude_polygon_brep`）：`draft_offset = distance·tan(draft)`，然后每个顶点沿**顶点角平分线**位移 —— 矩形截面上每个面只内收 `offset·cos45°`，所以实际角度是 `atan(tan(1.5°)·cos45°)=1.0608°`。

**补：可补偿吗？可以，但参数就不是图纸值了。**
`models/p_draft_comp.aether`（draft=2.1211°，即 `atan(tan(1.5°)/cos45°)`）：
```
z=10.0 width=99.4762  -> per-side slope (100-99.4762)/2/10 = 0.02619 = tan(1.5°)  ✓
```
**（d）抽壳 / 倒角（旁证）**
- 抽壳：`box 100×80×50 |> shell(3, 开顶)` V=**73,068.000**，z=25 剖面 面积 **1,044.000** / 周长 **696.000**，与闭式解逐位相同（`[默认]`/`[occt]` 都是）。对拔模体抽壳 V=52,501.986，z=20 面积 867.738 vs 简单等距模型 868.5（−0.09%）——**简单件可用**。
- 倒角：`box |> chamfer(2)` V=398,208.000（−1,792），STEP 仍是 **`MANIFOLD_SOLID_BREP`（18 面、312 `PCURVE`）** —— **倒角不破坏解析 STEP，圆角会**。

**判定：D2 `[默认]` 失败；`[occt]` 失败（真实零件直接崩，见 §2.8/§3.4）。**

### 2.3 D3 参数化 —— `[默认]` 通过 / `[occt]` 失败

```bash
python tools/sweep.py --exe aether-app-analytic.exe --src models/htc180_base.aether --port 7810 \
  --out out/sweep_base --set wall=2.8 --set draft_deg=2.0 --set height=34.0
```
```
baseline    steps=30 V=  96209.583 wt=True err=None warns=2 total_step_ms=770
wall=2.8    steps=30 V=  93178.636 wt=True err=None warns=2 total_step_ms=775
draft_deg=2.0 steps=30 V= 95891.770 wt=True err=None warns=2 total_step_ms=761
height=34.0 steps=30 V= 102862.142 wt=True err=None warns=2 total_step_ms=819
```
对照闭式解（拔模按 kernel 的 a_eff）：

| 变体 | 实测量 | 闭式预测 | 偏差 |
|---|---|---|---|
| wall=2.8 | −3,030.947 | −3,051.198 | 0.67% |
| draft=2.0 | −317.813 | −311.326 | 2.1% |
| height=34 | +6,652.559 | +6,657.011 | **0.066%** |

全部 30 步、水密、无特征脱附。**警告只有 2 条圆角降级**（说明降级在每一代里重复发生）。

**判定：通过（但是"几何重建正确"，不是"图纸特征正确"——圆角/拔模缺陷随参数一起重生）。**
`[occt]` 无数据：基准模型即 0 快照（§2.8）。

### 2.4 D4 公差与 DFM —— 两种构建都失败

`aether_check_dfm_manufacturability(process="InjectionMolding")`：

```
下壳(基线)  violation_count=1  DFM-MOLD-001  "14 vertical wall face(s) have < 1.0 deg draft angle along pull axis."
下壳(带圆角) violation_count=1  DFM-MOLD-001  "22 vertical wall face(s) ..."
上盖        violation_count=1  DFM-MOLD-001  "20 vertical wall face(s) ..."
```
被点名的面 = 密封槽的 8 个槽壁（无拔模）+ 筋端面 + 唇边/窗口壁。**它没点名的是：**
1. 主外壁/内壁拔模只有 **1.06°**（图纸 1.5°，阈值 1.0° 恰好放过）；
2. 外圆角 R6 实际 **R0.49**、内圆角 R0.8 **不存在**（DFM 根本不查半径）；
3. **壁厚、BOSS 壁厚、筋厚、倒扣** 一个都不查；
4. 工具无法区分"零件本体"与"工具体"，把环槽的构造布尔报成 `ERR_CATASTROPHIC_OVERCUT` 假阳性。

极端参数验证"没有 DRC"（`out/sweep_extreme`）：
```
wall=1.8    V= 78034.196  wt=True   (F1 要求 ≥2.2)
groove_w=3.0 V= 95777.252 wt=True   (槽宽=壁厚，切穿内壁)
```
`groove_w=3.0` 的剖切 z=29.5：**轮廓从 4 条变成 2 条**（内壁消失），面积 988.835→505.340 —— 零件已破，
`is_watertight` 仍为 true，DFM 仍只报同样 1 条拔模。

**判定：失败。DFM 报告不能作为发模依据（漏检关键项 + 假阳性）。**

### 2.5 D5 装配与干涉 —— `[默认]` 通过（有重大限制）/ `[occt]` 失败

DSL 没有装配语法，只能把三件源码拼进一个文件（`tools/build_asm.py` 生成 `htc180_asm.aether`），
再用 `boolean_intersect` 求交当作干涉体积。

```bash
python tools/driver.py --exe aether-app-analytic.exe --src models/htc180_asm.aether --out out/default_asm --no-mesh
```
```
48 boolean_intersect BooleanIntersect V=0.000  (BASE ∩ COVER)
49 boolean_intersect BooleanIntersect V=0.000  (BASE ∩ PCB)
50 boolean_intersect BooleanIntersect V=0.000  (COVER ∩ PCB)
```
注入缺陷 `lip_inset 3.8→3.30`（单边 −0.5 mm）：

```
52 boolean_intersect BooleanIntersect V=248.032  dV=-95961.551  F=14 E=487
```
手算：唇边 27.6≤z≤30.0 段，单边重叠 `3+a(z−2.5)−3.30` 积分 0.4488 mm² × 周长 553.6 mm = **248.43 mm³**；
实测 **248.032（−0.16%）**。粗注入（lip_inset=1.0，穿过 2.8 mm）→ 1,828.556 mm³。

**它抓出过一处真实冲突**（我的初版设计）：PCB 放在 BOSS 顶（z=7.5+0.2），而筋高 6 mm → 筋顶 z=9.0 穿板：
`BASE ∩ PCB = 296.392 mm³`；软件如实报出，我据此把筋降到 4.8 mm。

**限制（为什么只给"通过（有重大限制）"）**：
- 没有装配模型/配合/DOF/BOM；三件必须在同一份源码里"拼"；
- 没有实体-实体最小间隙（`aether_measure_spatial_distance` 只吃两个显式点）；
- 空交集返回 `watertight=false` 的空实体（不是错误，但容易被下游当成"坏件"）；
- 名义间隙（唇边 0.296、PCBA 0.2）只能用**两个单件的剖切轮廓**分别量出来再相减，没有直接量距离的入口。

`[occt]`：下壳带圆角建不出（§2.8），装配无数据。

### 2.6 D6 工程交付 —— `[默认]` 失败 / `[occt]` 部分

**T2 STEP（`tools/step_census.py`，独立 Part-21 普查）：**

| 模型 | 构建 | schema | `MANIFOLD_SOLID_BREP` | `FACETED_BREP` | `ADVANCED_FACE` | `PLANE` | `CYL` | `CONE` | `PCURVE` | 体积 |
|---|---|---|---|---|---|---|---|---|---|---|
| 下壳基线 | `[默认]` | AP242 | **0** | **1** | 0 | 9,214 | 0 | 0 | 0 | 4.4 MB |
| 下壳带圆角 | `[默认]` | AP242 | 0 | 1 | 0 | 9,840 | 0 | 0 | 0 | 4.6 MB |
| 上盖（更早一版，单内腔+窗+沉孔，无台肩/无圆角） | `[默认]` | AP242 | **1** | 0 | **37** | 29 | **8** | 0 | 168 | 160,007 B |
| 上盖（当前版：底板台肩+窗+沉孔，**未加圆角**） | `[默认]` | AP242 | 0 | 1 | 0 | **7,844** | 0 | 0 | 0 | 3.65 MB |
| 上盖（当前版 + 圆角） | `[默认]` | AP242 | 0 | 1 | 0 | 8,240 | 0 | 0 | 0 | 3.84 MB |
| 下壳基线 | `[occt]` | **AP214** | **1** | 0 | **524** | 517 | **7** | **0** | 2,474 | 1.80 MB |

要点：
1. **一个 `revolve` 特征就把整件的解析 STEP 判死**（§3.3 的逐步二分实测），锥面 BOSS 只能靠 revolve；
2. **上盖的降级不是圆角单独造成的**：逐步二分显示 `hull + 唇边并集` 仍是解析体（26 面/326 `PCURVE`），
   加上显示窗与 4 个沉孔后变成 **FACETED / 7,844 平面 / 3.65 MB**；再加两个圆角只增加 396 个平面（→8,240）。
   更早一版上盖（单内腔、无底板台肩）在同样的窗+沉孔下仍是 **37 面 / 160,007 B 解析体**
   —— 所以**降级是"布尔链累计复杂度 + 窄台阶/窄槽"的联合效应，不是一个特征单独触发**；
   唯一能确定的单点触发是 `revolve` 原语（见 §3.3 第 1 条）。
3. `[occt]` 有真解析体，但 schema 是 **AP214**（考题要求 AP242），产品名 `COMPOUND`、`FILE_NAME('Open CASCADE Shape Model')`；
   默认构建的文件名/产品名是**最后一个特征名** `drill_hole`（不是 `HTC180-BASE`）；
4. 两种构建都**没有尺寸/公差实体**（`DIMENSIONAL_SIZE=0`、`GEOMETRIC_TOLERANCE=0`）。

**T3 二视图（`/api/export/hlr_svg`、`/api/export/hlr_dxf`）：**

```
下壳 SVG: 713,375 B / <line> 6,508 / <text> 3 / <circle> 0
下壳 HLR DXF: 597,896 B / LINE 6,508 / CIRCLE 6 / DIMENSION 0 / TEXT 0
上盖 SVG: 35,396 B / line 320 / text 3
```
→ **0 个尺寸、0 个文字（除 3 个视图标题）、0 个图框**。`POST /api/export/dxf`（钣金展开）返回 **HTTP 200 + 0 字节**；
`POST /api/export/igs` 在 `[默认]` 下同样 **HTTP 200 + 0 字节**（导出包 `unavailable` 里写了原因，但 HTTP 层把空串当成功发出去）；
`[occt]` 下这两个通道返回 **501 + 明确原因**。

**T4 质量属性：**
快照给 `volume_after_mm3 / surface_area_mm2 / center_of_mass_mm`（精确）；**没有密度、质量、惯量入口**。
`SolidMetricsContract.inertia_world_origin_unit_density` 只存在于库契约，`[默认]` 后端恒为 `None`，
而且没有任何 MCP 工具把它暴露出来。本报告的惯量是我自己从 STL 用散度定理积出来的（见 §2.7）。

**判定：`[默认]` 失败；`[occt]` 部分（单体解析 STEP 有，但不是 AP242、无图无质量表，且真实零件建不出）。**

### 2.7 D7 可验证性 —— 部分（体积/质心可信，惯量与回读要外挂）

```bash
python tools/stl_analyze.py out/default_base/part.stl
```
```
triangles 9840 ；degenerate 0 ；closed_2manifold true ；non_manifold_edges 0 ；boundary_edges 0
volume 96209.596  (kernel 96209.583 -> +0.000014%)
centroid (90.2118, 55.0000, 8.2503)
inertia(centroidal, unit density) Ixx=1.5563e8 Iyy=3.4814e8 Izz=4.8779e8  Ixy=-9.547e8→修正后 1.23
```
（说明：我第一版 STL 惯量脚本把 `cy` 质心累加器与顶点坐标混用，三角形盒子标定 650,000/500,000/250,000 不通过；
修正后盒子精确、下壳非对角项回到物理量级——**这条也进入"过程真实性"**。）

三个件的体积/质心/水密/2-流形全部独立复核一致（见 §1 表）；24 个特征的 ΔV 逐个对账。
**但**：`[默认]` 不提供惯量、不提供 STEP 回读（产品入口没有 `read_step`/导入），所以
"体积/质心/面积/水密"是可验证的，"惯量/STEP 往返"必须自己写外挂（本报告已给出方法）。

### 2.8 D8 鲁棒性 —— 部分

- **参数极端**：见 §2.4，全部"成功"，包括设计上不允许的 wall=1.8 与切穿内壁的 groove_w=3.0。
  软件没有 DRC，也没有"几何有效但设计无效"的任何提示。
- **失败恢复**：`[occt]` 下真实零件失败时是**整份评估 0 快照**（HTTP 200，`snapshots: []`，
  错误在 `evaluation.error`），没有"跑到哪一步"的部分结果，也没有可回退的检查点；
  而且失败前已经烧掉 83–177 s。
- 好的一面：`[默认]` 从不崩溃；圆角降级给 `WARN_FILLET_DEGRADED`；OCCT 失败给明确错误字符串
  （`EdgeParallel: ... closed or degenerate`、`Fillet failed: radius=0.8 does not fit ... 469 edge(s)`）。

### 2.9 D9 性能 —— `[默认]` 通过 / `[occt]` 失败

| 模型 | 步骤 | `[默认]` | `[occt]` |
|---|---|---|---|
| 下壳基线 | 28 | 1.49 s | **88.27 s** |
| 下壳生产（含圆角） | 30 | 2.35 s | **83.1 s → 失败（0 快照）** |
| 下壳（重排圆角顺序） | 30 | — | **177.1 s → 失败** |
| 上盖（含圆角） | 17 | 0.39 s | **1.56 s → 失败** |
| PCB | 5 | 0.06 s | — |
| 装配（三件+3 相交） | 55 | 3.46 s | — |
| 剖切（下壳，2,422 边） | 1 | 0.16–0.25 s | **不支持（unsupported）** |
| 面连续性评估 | 1 | 6.8–7.0 s | — |

`[occt]` 逐步骤耗时：`[0.1, 0, 1, 0.4, ..., 1.5, 3.2, 5.7, 5.3, 5.5, 5.6, 6.1, 6.2, 6.4, 7.6, 8.2, 8.2, 8.1, 8.4]` s
—— 线性增长到 **8.4 s/步**，因为第一次"解析 B-Rep 丢失"的布尔会触发 `DegradedResult → 在 OCCT 上重做`，
此后整个实体由 OCCT 拥有。**设计迭代不可用。**

### 2.10 D10 过程真实性 —— `[默认]` 部分 / `[occt]` 失败

我的真实迭代（不是事后编排）：
1. 先做探针（圆角/拔模/抽壳/凹圆角/锥面）确认参数化建模可行；
2. 建下壳基线 → 发现 4 个 BOSS 底孔 `dV=0`（孔起点在 BOSS 顶上），健康审计**没有报**（`ERR_NO_OP_BOOLEAN` 只看零件的 `BooleanSubtract` 步骤——它报了，我确认了，见下）；
3. 密封槽用"环 = 两棱柱相减"构造 → 健康审计把它误报成 `ERR_CATASTROPHIC_OVERCUT`；
4. 上盖第一版：`counterbore` 的沉孔被放到 z=6.4（绝对坐标）而不是 36.6，`dV` 还是 0 —— 靠**剖切**才发现；
5. 唇边第一版是**悬浮实体**（没接到上盖壁），靠 OCCT 的桥接错误 `STEP payload contains more than one solid (2)` 才发现；
6. PCB 与筋冲突 → 用装配求交抓出来；
7. 圆角/拔模缺陷靠剖切轮廓面积拟合才定量。

**软件在这条链里帮到的**：`volume_after`、剖切轮廓、DFM 的一条拔模规则、健康审计的 2 条圆角降级警告。
**帮不到的**：任何"这个特征做错了"的主动判断；`counterbore` 的 `volume_delta` 还是错的（见 §3.6），
我一度按它得出"沉孔没切"的错误结论，后来用 `volume_before/after` 才发现是字段 bug。

---

## 3. 失败点诊断（哪一步 / 什么错误 / 能否绕开 / 代价）

### 3.1 圆角（`[默认]`）：两段折面 + 上限 12 条边 + 只做凸边 + 自动降级

| 项 | 内容 |
|---|---|
| 触发 | `model |> fillet(target=edges(convex), radius=6)` |
| 现象 | 体积 390,953.735（真值 393,181.662）；截面两段直线 −67.5°/−22.5°；径向偏差 0.454 mm |
| 根因 | `healing.rs::build_edge_bevel_cutter`：`let arc_steps = if is_fillet { 2 } else { 1 };`（圆弧被 2 段折线代替）；`build_chamfer_or_fillet_geometry` 里 `e.convexity == Convex` 过滤凹边、`touched_edges.truncate(12)` 截断、`is_watertight && volume>1` 才接受，失败静默跳过 |
| 真实零件表现 | R6 → fallback **0.4889**（"wall/face span 0.50 mm"），R0.8 内圆角 → `dV=0` 且 F/E 不变 |
| 绕开 | 无。只能用 `[occt]`，但 `[occt]` 在真实零件上崩（§3.4）。或把图纸改成"倒棱/小圆角"，但倒棱不是模具圆角 |
| 代价 | 交付物降级为面片 STEP；应力集中/脱模拉伤；模具要按错误半径补面 |

### 3.2 拔模（两种构建）：`tan` 乘到角平分线上，实际角度 ×cos45

| 项 | 内容 |
|---|---|
| 触发 | `extrude(..., draft=1.5)` |
| 现象 | 实测 1.0608°（要求 1.5°）；四侧面每侧内收 0.0185×z 而不是 0.0262×z |
| 根因 | `brep.rs::extrude_polygon_brep`：顶点沿**角平分线**位移 `draft_offset=distance·tan(draft)`；矩形角平分线与面法向夹角 45°，实际面内收 `offset·cos45` |
| 绕开 | **可以，且是精确的**：矩形截面填 `draft = atan(tan(1.5°)/cos45°) = 2.1211°`，实测每侧斜率回到 `tan(1.5°)`。但参数不再等于图纸值，非矩形/圆形截面没有单一补偿角，且 `revolve`/`cylinder` 根本没有拔模入口 |
| 代价 | 参数表失真（图纸 1.5°、模型 2.12°）；换了截面就失效；DFM 审计仍按 1.0° 阈值放过 |

### 3.3 解析 STEP 丢失（`[默认]`）：revolve 与窄槽布尔都会打断精确表示

逐步二分（`tools/bisect_exact_step.py`，对同一份源码按 `let` 前缀求值并导出 STEP）：

```
 1 b_outer        steps=1   MSB=1 FACETED=0 PLANE=6     PCURVE=24
 3 b_hull         steps=3   MSB=1 FACETED=0 PLANE=11    PCURVE=68
 4 b_boss_a=revolve(...)    MSB=0 FACETED=1 PLANE=160   PCURVE=0    <- 单个 revolve 原语就是面片
13 b_groove       steps=13  MSB=1 FACETED=0 PLANE=10    PCURVE=72   (独立工具体)
14 b_core         steps=20  MSB=0 FACETED=1 PLANE=4348  PCURVE=0    <- 装配后丢失
15 最终           steps=28  MSB=0 FACETED=1 PLANE=9214  PCURVE=0
```
进一步控制变量（`models/p_v1..v6`，全部 `[默认]`、只用解析原语）：

| 变体 | 内容 | STEP |
|---|---|---|
| v1 | 拔模壳 + 1 条筋 | MSB=1，15 面，解析 ✓ |
| v2 | 拔模壳 + 1 个圆柱 BOSS | MSB=1，13 面，1 圆柱 ✓ |
| v3 | 拔模壳 + 4 圆柱 BOSS + 1 筋 | MSB=1，23 面，4 圆柱 ✓ |
| **v4** | v3 + **密封环槽（环 = 两棱柱相减）** | **MSB=0，FACETED，888 平面** ✗ |
| **v6** | v3 + 密封槽改成 **4 条独立直槽** | **MSB=0，FACETED，796 平面** ✗ |

结论：
1. **`revolve` 原语本身没有解析 STEP 表示**（160 个平面），任何含锥面 BOSS 的零件都必然是面片；
2. **即使把 BOSS 改成圆柱（放弃拔模），窄密封槽的布尔也会让整件退化为面片**（v4/v6）；
3. 没有警告、没有 `unavailable` 标记、导出 HTTP 200。**设计师只有自己去数 STEP 实体才知道交付物已经降级。**

### 3.4 OCCT 构建在真实零件上崩（两种失败模式）

**(a) 选择器在闭合圆边上报错（整份评估中止）：**

```
[evaluate] 0 steps, 83057 ms, error=None
{"code":-32000,"message":"EdgeParallel: edge 2038704336672 is closed or degenerate (its endpoints coincide) —
  a full circular edge is curved and has no single direction (contract D7.7)"}
[export] stp http=-501 ... "the OCCT-mode workspace kernel produced no bytes for this export channel"
```
触发链：`[occt]` 下第一次布尔结果丢失 `exact_brep` → `AutoKernel` 记录 `DegradedResult` 并在 **OCCT 上重做**
（`auto_kernel.rs` 306–335 行）→ 此后实体由 OCCT 拥有 → `fillet(target=edges(convex && parallel(+Z)))` 在 OCCT 的
**真圆边**上求切向失败 → 整个 `evaluate` 中止，0 快照。
上盖同样：`[evaluate] 0 steps, 1564 ms` + 同一错误。

**(b) 重排特征顺序后：OCCT 圆角本身装不下 469 条内边：**

```
[evaluate] 0 steps, 177079 ms
{"code":-32000,"message":"Fillet failed: radius=0.8 does not fit the local geometry on 469 edge(s):
  BRepFilletAPI_MakeFillet did not complete"}
```

**能否绕开**：
- 删掉 `parallel(+Z)` 选择器 / 把圆角提前到只有外壁时做 → 仍死在内圆角 469 条边；
- 只做外圆角、内圆角不做 → 零件可建，但违反 F3（内圆角 ≥0.5）与图纸 R0.8；
- 把内圆角拆成几次、每次显式给定边 → DSL 没有"按坐标/名称选边"的稳定选择器（只有 convex/concave/parallel/from_feature），**无法表达"只倒这 8 条"**；
- 代价：要么接受 `[默认]` 的假圆角，要么放弃内圆角，要么这个零件在 `[occt]` 下根本不能交付。

### 3.5 `[occt]` 性能与通道互斥

- 88.3 s/件（默认 1.5 s 的 **59×**），逐步骤线性增长到 8.4 s；原因同上：一次 `DegradedResult` 之后所有布尔都走 OCCT，且**单向桥**（解析→OCCT）每次都要写/读 STEP。
- `[occt]` 下 `aether_render_section_cut` 一律 `unsupported`（即使实体是解析拥有），
  所以"用剖切复核壁厚/圆角/拔模"这条验证路径在 `[occt]` 下被整条切断；`hlr_svg/hlr_dxf/igs` 也 501。
- **两套能力不重叠**：`[默认]` 有 HLR/IGES/剖切但没有真圆角与解析 STEP；`[occt]` 有真圆角/解析 STEP 但没有工程图、剖切、IGES。

### 3.6 数据字段 bug：`counterbore` 的 `volume_delta` 与 `volume_before/after` 不一致

最小复现（`models/p_cbore_wa.aether`，60×40×8 板在 z=30.2..38.2，D3.4 通孔 + D6.4×1.6 沉孔）：

```
 2 counterbore BooleanSubtract V=19090.421 dV=  -36.945
```
但 `volume_before=19200.000`、`volume_after=19090.421` → 实际切除 **109.579**（= π·1.7²·8 + π(3.2²−1.7²)·1.6 = 72.632+36.945）。
`dV` 只记了 `counterbore` 内部**第二个**布尔（沉孔腔）的差，漏掉通孔。
**影响**：任何按时间线做体积对账/成本估算的自动化都会少算通孔，且没有任何提示。

### 3.7 无设计规则检查（DRC）

- 壁厚 1.8 mm（F1 要求 ≥2.2）：`watertight=true`，30 步，无警告；
- 密封槽宽 3.0 = 壁厚 3.0：内壁被切穿（剖切 4 条轮廓 → 2 条，面积 988.835→505.340），`watertight=true`，只有同样的 1 条拔模 DFM；
- 拔模 0°：同样"成功"。
- 结论：软件把"建模成功"与"设计有效"混为一谈；`InjectionMolding` DFM 只做了一次点积（`normal·pull < sin(1°)`）。

### 3.8 其它诚实性问题

| 现象 | 证据 |
|---|---|
| `igs` / 钣金 `dxf` 返回 **HTTP 200 + 0 字节**（`[默认]`） | `[export] igs http=200 bytes=0`；导出包 `unavailable` 里有原因，但 HTTP 层没转成错误 |
| STEP 产品名丢失 | `FILE_NAME('drill_hole.stp')`、`PRODUCT('drill_hole')`；请求 `part_name` 未生效；`[occt]` 是 `COMPOUND` |
| 健康审计假阳性 | 环槽工具体被报 `ERR_CATASTROPHIC_OVERCUT`（36,059.7→1,285.4 mm³） |
| 空交集 | 返回 `watertight=false` 的 0 面空实体，不是可区分的"无干涉"状态 |
| 圆角元数据与几何不符 | 面元数据仍写 `Cylinder, r=0.49`（[默认] fillet 后为折面）；此前已知的 R40 破碎实体仍 `watertight=true`、0 issue（Lead 独立验证） |
| 完全覆盖式布尔 | `[默认]` 返回 HTTP 200 + 空实体（0 面），只有 stderr 的 "Watertight warning"（Lead 独立验证） |

---

## 4. 能力边界：做到哪一步停下

用这道题的流程表示：

```
[1] 多级参数化建模 ............ 做到（[默认] 30 步 / 2.3 s；体积对账 0.0025%）
[2] 非正交/多向特征 .......... 做到（X 向 Ø10 贯穿孔；拔模面）
[3] 参数化重生（3 变体） ...... 做到（30 步全水密，体积趋势 0.07–2%）
[4] 圆角 ..................... 【停】[默认] R6→R0.49 折面、内圆角静默丢失；[occt] 真实零件崩
[5] 拔模 ..................... 【停】1.5°→1.06°（系统性；可 2.1211° 补偿但参数失真）
[6] DFM 校核 ................. 【停】只有"拔模<1°"一条，漏检壁厚/半径/BOSS/筋/倒扣，含假阳性
[7] 装配干涉 ................. 做到（[默认] 名义 0 / 注入 248.032 vs 手算 248.43），但无装配模型/距离
[8] STEP AP242 解析 .......... 【停】[默认] FACETED_BREP（9,840 平面）；[occt] AP214 + 真实零件建不出
[9] 2D 视图（有尺寸） ........ 【停】0 DIMENSION / 0 TEXT
[10] 质量属性（密度/惯量） ... 【停】无密度/质量/惯量入口；惯量只能外挂 STL 积分
[11] 性能 ................... [默认] 做到（2.3 s）；[occt] 【停】88 s 且生产件跑不完
```

**一句话**：**它能做到"把一个单件几何建对、把体积/质心/水密算准"，停在"把零件变成可发模的工程数据"之前。**
中间没有任何一步是"报错不让你走"——最危险的是第 4/5/8 步是**带警告通过**：
圆角降级有 warning，但降到 R0.49 仍然"成功"；STEP 面片化**连警告都没有**。

---

## 5. 降级后可交付的范围（题目不变，哪些要求换成什么才能发）

按"改一个要求就能立刻交付"排序，每条给出**实测依据**：

| # | 原要求 | 降级为 | 能交付到什么程度 | 实测依据 |
|---|---|---|---|---|
| 1 | R6/R4 真圆角 | **倒棱 0.5（或 ≤0.49 圆角）** | 单件 STEP 可保持解析；但已不是模具圆角 | §2.2；`[默认]` 自动去到的就是 R0.49；倒角探针 STEP 仍 `MSB=1/18 面/312 PCURVE` |
| 2 | 内圆角 R0.8 | **去掉**（直角内棱） | 可以建模/水密；需 CAE 接受应力集中 | §2.2(b) `dV=0` |
| 3 | 拔模 1.5° | **图纸改 1.06°**，或模型写 **2.1211°**（并接受参数表与图纸不一致） | 剖切实测 1.0608° / 补偿后=1.5° | §2.2(c)、§3.2 |
| 4 | STEP AP242 + 解析 B-Rep | **接受 `FACETED_BREP` 面片 STEP**（供应商仅做 NC/审阅/3D 打印） | 文件可读、水密、尺寸对；不能参数化、不能做模具补面 | §2.6 下壳 9,840 平面 4.6 MB |
| 5 | STEP 必须是 AP242 | **接受 AP214（`[occt]` 且零件无圆角堆栈）** | 真解析 B-Rep（524 面/7 圆柱） | §2.6 `[occt]` 下壳基线 |
| 6 | 2D 图带尺寸公差 | **只交 3D 视图线框**（0 尺寸），尺寸另出 PDF/手标 | 视图几何正确（6,508 条线） | §2.6 SVG/DXF |
| 7 | 质量表含惯量 | **只交体积/质心/表面积**（快照直接给），惯量用 STL 外挂积分 | 体积/质心精确 | §2.7 |
| 8 | 拔模 BOSS 的锥面 | **BOSS 改直柱**（放弃拔模），或接受面片 STEP | 直柱 BOSS 体积精确（v3 前缀仍是解析 STEP）；但整件仍会因密封槽/窗+沉孔的累计布尔退化成面片 | `p_v2/p_v3` 解析；`nobossdraft` 仍 3,268 平面；上盖无圆角仍 7,844 平面 |
| 9 | 长边/短边密封槽 | **改成"矩形槽 4 条独立直槽"** | 体积正确（v6 实测），但 STEP 仍面片 | §3.3 v6 |
| 10 | 一套参数化模型驱动全件 | **改成三份独立单件模型 + 手工同轴**（保留 `@param` 单件参数化） | 单件参数化重生可用 | §2.3 |
| 11 | 装配干涉（含间隙） | **只查"干涉体积"，不查最小间隙**；三件拼进一个源文件 | 名义 0 / 注入 248.03 可用 | §2.5 |
| 12 | 单件重建 ≤30 s | `[默认]` 保持；**禁用 `[occt]`**（或只对无圆角堆栈的简单件用） | 2.3 s | §2.9 |

**能"整包交付"的最近组合（我的判断）**：
`[默认]` + 圆角降级/取消 + 拔模按 2.1211° 补偿 + 接受面片 STEP + 只交 3D 线框与体积/质心。
这个组合**几何正确、体积可复算、装配干涉可查**，但**不能作为"可直接开模的解析数据"**，
只能作为**设计评审/报价/NC 初加工**的数据包。

---

## 6. 复现方式

### 6.1 文件

```
docs/evidence/independent_audit/
├── INDUSTRIAL_EXAM.md          # 考题（任务书）
├── EXAM_RESULT.md              # 本报告
├── models/                     # 全部 .aether（三件 + 装配 + 25 个探针）
│   ├── htc180_base_a.aether    # 下壳解析基线（无圆角）——体积对账用
│   ├── htc180_base.aether      # 下壳生产版（= 基线 + R6 外圆角 + R0.8 内圆角）
│   ├── htc180_cover.aether     # 上盖（含底板台肩/唇边/沉孔/显示窗/圆角）
│   ├── htc180_pcb.aether       # PCB
│   ├── htc180_asm.aether       # 三件拼装（tools/build_asm.py 生成）
│   ├── htc180_asm_inj*.aether  # 注入过盈变体
│   └── p_*.aether              # 能力探针（圆角/拔模/抽壳/凹圆角/锥面/沉孔/过渡精确性…）
├── tools/                      # driver.py / collect.py / stl_analyze.py / step_census.py /
│                               # section_diag.py / sweep.py / verify_base_volume.py /
│                               # bisect_exact_step.py / build_asm.py / build_production.py
└── evidence/                   # SUMMARY.json + 各模型 report.json/mcp_*.json + sweep/bisect 原始结果
```

### 6.2 命令（最小可复跑）

```bash
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'; export TEMP="$TMP"
export OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'
export CARGO_TARGET_DIR=G:/newcad/target/audit-b
cd G:/newcad

# 1) 两种构建
cargo build -j 1 -p aether-app && cp target/audit-b/debug/aether-app.exe target/audit-b/aether-app-analytic.exe
cargo build -j 1 -p aether-app --features occt && cp target/audit-b/debug/aether-app.exe target/audit-b/aether-app-occt.exe

# 2) 建模 + 导出 + 审计（默认构建）
python target/audit-b/tools/driver.py --exe target/audit-b/aether-app-analytic.exe --port 7961 \
  --src target/audit-b/models/htc180_base.aether --out target/audit-b/out/repro_base \
  --exports stp,stl,hlr_svg,hlr_dxf,dxf,igs --mcp target/audit-b/tools/calls_base.json --no-mesh

# 3) 独立验算
python target/audit-b/tools/stl_analyze.py target/audit-b/out/repro_base/part.stl
python target/audit-b/tools/step_census.py target/audit-b/out/repro_base/part.stp
python target/audit-b/tools/verify_base_volume.py target/audit-b/out/default_base_a/report.json

# 4) 参数扫掠 / 极端参数
python target/audit-b/tools/sweep.py --exe target/audit-b/aether-app-analytic.exe \
  --src target/audit-b/models/htc180_base.aether --port 7810 --out target/audit-b/out/repro_sweep \
  --set wall=2.8 --set draft_deg=2.0 --set height=34.0

# 5) 装配/干涉（先重新生成 asm）
python target/audit-b/tools/build_asm.py
python target/audit-b/tools/driver.py --exe target/audit-b/aether-app-analytic.exe --port 7962 \
  --src target/audit-b/models/htc180_asm_inj.aether --out target/audit-b/out/repro_asm_inj --no-mesh

# 6) OCCT 构建对照（下壳基线；约 90 s）
python target/audit-b/tools/driver.py --exe target/audit-b/aether-app-occt.exe --port 7963 \
  --src target/audit-b/models/htc180_base_a.aether --out target/audit-b/out/repro_occt --exports stp,stl --no-mesh
```

### 6.3 关键数字的独立验算口径

- **体积**：`stl_analyze.py` 用散度定理 `V=Σ(v0×v1)·v2/6`；与内核差 ≤ 1e-4 相对量级。
- **闭式解**：`verify_base_volume.py`，拔模按 kernel 的角平分线模型 `a_eff=tan(draft)·cos45`；
  圆柱切除按实测的 40 边形代理 `0.5·40·r²·sin(2π/40)·h`。
- **STEP**：`step_census.py`，只做 Part-21 实体关键字计数，不依赖任何 CAD 库。
- **剖切**：`aether_render_section_cut` 的 `contours` 点列 → `section_diag.py` 拟合直线段/圆角半径；再用面积/周长交叉验证（例如两段折面 R0.489 的预测去除面积 0.280 mm² 与实测 0.280 一致）。
- **惯量**：`stl_analyze.py` 四面体二阶矩；已用 10×20×30 标准盒标定（650,000/500,000/250,000，误差 0）。

---

## 附录 A：两种构建的"互斥能力"速查

| 能力 | `[默认]` | `[occt]` |
|---|---|---|
| 真滚动球圆角 | ✗（两段折面，R6→R0.49） | ✓（单件/简单件精确；真实堆栈崩溃） |
| 内（凹）圆角 | ✗ 静默 no-op | ✓ 单件精确（472.124 vs 472.12） |
| STEP 解析 B-Rep | ✗（圆角/锥面/窄槽后都是 FACETED） | ✓（AP214，无 CONE） |
| AP242 | ✓（但可能是面片） | ✗（AP214） |
| HLR 二视图 / IGES | ✓（但 0 尺寸；IGES 200+0 字节） | ✗ 501 |
| 精确剖切 | ✓ | ✗ unsupported |
| 惯量 | ✗ None | ✓ 库契约有，产品 API 未暴露 |
| 单件重建 30 步 | 2.35 s | 88 s（简单件）/ 失败（生产件） |
| 装配干涉 | ✓（拼源码求交） | ✗（零件建不出） |

> 补充（Lead 独立验证）：`--features occt` 对仓库里 82 件的 CLI 写死总装（chassis 33 件等）**零影响**，
> chassis 的 STEP 与默认构建逐字节相同 —— 说明 OCCT 特性只改写了 fillet/chamfer/shell/惯量/STEP 这几条通道，
> **没有改变"解析布尔"这条主路径**；本题里 `[occt]` 的差异全部来自附件圆角与"解析结果丢 exact_brep 后转 OCCT 重做"。


## 附录 B：本报告的自我更正（过程真实性）

1. 一开始按 `volume_delta` 判断 `counterbore` "没切" → 实为字段 bug，`volume_after−before` 才是切除量（§3.6）。
2. 一开始以为"fillet 之后的装配求交恒为 0（静默假阴性）" → 实际是截断的终端输出漏了第 48 步；重跑后
   `[默认]` 干涉**工作正常**（248.032 vs 248.43）。这条更正反而说明：**不能只看命令成功/失败，要独立算**。
3. 第一版 STL 惯量脚本把质心累加器 `cy` 与顶点坐标混用，盒子标定不通过 → 修正后精确（§2.7）。
4. 第一版上盖唇边是**悬浮实体**（没接壁），是 `[occt]` 的桥接错误 `more than one solid (2)` 帮我发现；
   改成底板台肩后才成为单实体。这也说明"命令成功"不等于"零件是一个实体"。
