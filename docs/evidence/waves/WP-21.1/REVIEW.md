# WP-21.1 独立审查（REVIEW）

> **结论：有条件可信（conditional pass）。** 几何引擎与判据本身经独立实测为真；但 **B1**（SPLINE 组码错位）、
> **B2**（局部放大 DXF 边界圆错位）是交付物代码缺陷，**B3/B5** 是报告数字偏差，**B4** 是判据自证强度不足
> （另 **B6** 小问题）—— 这些修完才可签"可信"（详见 §5）。**被审 HEAD = `1d60fb2`**（= `f5a5223` + Lead 裁决的 doc 交接增量
> `1d60fb2`，仅 `REPORT.md` `+128/−4`，代码/断言零改动，已复核）；基线 `8cbc5bb`；分支 `task/wp-21-1`。
>
> 审查方式：**独立无记忆**。不采信报告里的数值，自写临时探针（`tests/zz_review_probe.rs`，仅本次审查期间存在，
> 已删除，源码留档 `raw/review_probe_source.txt`）导出 DXF/结构体，再用**自写 Python DXF 解析器**
> （`raw/review_probe_source.txt` 下半）独立量半径、角度、轴比、极点、面积、`atan2`。证据：
> `raw/review_independent_parse.log`、`raw/review_mutations.log`、`raw/review_baseline_proven_red.log`。

---

## 1. 写域与红线（全绿）

| 检查 | 结果 |
|---|---|
| `git diff --name-only 8cbc5bb..HEAD` | 18 个文件，全部落在 `crates/aether-kernel/src/hlr_drafting.rs`、`crates/aether-kernel/tests/**`、`docs/evidence/waves/WP-21.1/**` |
| `aether-contracts` / `aether-app` / `aether-mcp` / `auto_kernel.rs` / `persistent_id.rs` / `tessellator.rs` / `brep.rs` / `Cargo.*` / 前端 / `tools/gate_s/**` | **零改动**（grep 命中 0） |
| 既有断言放宽 | **无**。`git diff \| grep -E "^\-.*(assert\|EPS\|tol\|1e-)"` 仅 1 行（`semi_minor / semi_major.max(1e-12)`），逐行确认是 ELLIPSE 分支重构时被同值 `write!` 替换，非断言 |
| `#\[ignore\]` | `grep -rn "#\[ignore\]" crates/aether-kernel/tests/` → 空 |
| `f5a5223..1d60fb2` | 仅 `REPORT.md`（`+128/−4`），未碰 `REVIEW.md`、未动代码 |

## 2. 现场复跑（本机实测，输出先落文件再读）

| 门禁 | 命令 | 结果 |
|---|---|---|
| fmt | `cargo fmt --all -- --check` | **0** |
| clippy 默认 | `cargo clippy -j 2 -p aether-kernel --all-targets -- -D warnings` | **0**（`touch` 源码强制重编后仍是 `Checking aether-kernel … Finished`，非缓存假绿） |
| clippy analytic | `… --no-default-features …` | **0**（同上，强制重编） |
| kernel 测试（默认） | `cargo test -j 1 -p aether-kernel` | **223 passed / 0 failed**（1 ignored 是基线 `brep.rs` doctest，未改动） |
| kernel 测试（analytic） | `… --no-default-features` | **223 passed / 0 failed** |
| 下游 | `cargo check -j 2 --workspace --all-targets` | **0** |

**Proven-red 复核（独立）**：把 `hlr_drafting.rs` 退回 `8cbc5bb` 后跑 `--test wp_21_1_drawing`，**2/2 行为红**，
退出码 **101**，报错逐字与 `REPORT.md §3` 一致（`37561 DXF bytes carry no SPLINE record`、
`got 0 ([])`）⇒ 阶段 1 的 proven-red 是**真的行为红**，不是编译红。

## 3. 独立几何核验（自解析产出 DXF）

夹具沿用判据里的 `fixture_plate()`（2 个重合 R3 圆、R5 四分之一弧、R4 圆、6×3 椭圆、3 次 B 样条）。
默认 `export_drawing_dxf` → 20945 B，`scale_denominator=1`、4 视图。

**实体普查（我的解析器，不是报告）**：`CIRCLE 2 / ARC 1 / ELLIPSE 5 / SPLINE 4 / LINE 170 / TEXT 16`。
与声称一致。

### 3.1 ARC —— 真圆、真 90°、圆心=模型投影 ✓

| 量 | 文件实测 | 模型侧独立计算 |
|---|---|---|
| `40` 半径 | `5.000000` | 模型 R5 × 比例 1.0 = 5.0 |
| `50`/`51` | `270.000000` / `0.000000` | 扫角 `(0−270) mod 360 = 90.000000°`（度，不是弧度） |
| `10`/`20` 圆心 | `(163.786797, 66.000000)` | 由 R3 `CIRCLE` 反解 `T=(143.786797, 61.0)`、`s=1.0`，模型 (20,0,5) 正投影 = `(163.786797, 66.000000)`，**误差 0** |
| 端点 | 270°→`(163.786797, 61.0)`；0°→`(168.786797, 66.0)` | 模型 (20,0,0)、(25,0,5) 的投影，逐点相等 |

DXF 的 `ARC` 恒为 50→51 逆时针；本实体 270→360 与模型"0→−90 顺时针"是**同一段点集**，方向处理正确。

### 3.2 ELLIPSE —— 轴比随视角变化，不是写死常数 ✓

| 视角 | 实体 | `40`（min/maj） | 解析值 | 偏差 |
|---|---|---|---|---|
| FRONT（圆正对） | **CIRCLE**，无 ELLIPSE | — | 1.0（圆） | — |
| ISO（等轴测） | R4 圆 → 大轴 4.000000 | `0.577350` | `1/√3 = 0.5773502691896258` | `2.69e-7`（文件 6 位小数） |
| **斜 45°（自建 basis `view_dir=(0,1,1)/√2`）** | R4 圆 → 大轴 4.000000 | **`0.707107`** | `1/√2 = 0.7071067811865476` | `2.2e-7` |
| 同上 | 6×3 椭圆（法向 +Z） | `0.353553` | `0.5×0.7071` | — |

⇒ 换视角后轴比 **0.577350 → 0.707107**，跟着 `|n·view_dir|` 变，证明不是硬编码常数。
内存里的精确值 `a=4.000000000, b=2.309401077` 比值 `0.577350269` 与 `1/√3` 在 1e-9 内（见 §5 B5：**文件**只有 6 位小数）。

### 3.3 SPLINE —— 极点逐点命中，但**头部组码非标准**（见 B1）

- 4 条 `SPLINE` = 同一模型边在 4 个视图里的投影（各视图一条），合理。
- 正视图那条：`70=3 / 71=9 / 72=5 / 73=0`，`40` 节点 9 个 `[0,0,0,0,0.5,1,1,1,1]`，
  无 `41` 权（非有理），`10/20` 极点 5 个。
- **极点与模型控制点投影逐点一致**（各差 `0.000e+00`）：

| # | 模型控制点 | 视图投影 | DXF 极点 | 差 |
|---|---|---|---|---|
| 0 | (2,0,8) | (2,8) | (145.786797, 69.000000) | 0 |
| 1 | (6,0,12) | (6,12) | (149.786797, 73.000000) | 0 |
| 2 | (12,0,4) | (12,4) | (155.786797, 65.000000) | 0 |
| 3 | (18,0,12) | (18,12) | (161.786797, 73.000000) | 0 |
| 4 | (22,0,8) | (22,8) | (165.786797, 69.000000) | 0 |

（`T=(143.786797,61.0)`、`s=1.0` 由 R3 圆独立反解，未用写端算术。）

### 3.4 阶梯剖 —— 确实是**两个不同平面** ✓（关键反证通过）

| 证据 | 实测 |
|---|---|
| 两段 `offset_mm` | `15.0` / `5.0` |
| 每段环几何 | 第 1 段环 = `section_view_2d(Z=15).loops` **逐点相同**；第 2 段环 = `section_view_2d(Z=5).loops[1]` 逐点相同 |
| 面积（鞋带，我的代码） | 第 1 段 **900.000000000**；第 2 段 **900.000000000**（其中一条 5 点退化环面积 0，见 B6） |
| 对照单平面 | Z=15 → 900.000000；Z=5 → 1800.000000 |
| 剖切迹 `cut_polyline` | `[(0,15),(30,15),(30,5),(60,5)]` |
| 独立 DXF 标签 | `STEP 1 PLANE = 15.000` / `STEP 2 PLANE = 5.000`（两个不同 z 值） |

**决定性反证（我自己加的判别夹具，报告里没有）**：把高块改窄（高块 x 0..20 高 20，矮块 x 20..60 高 10），
条带仍是 `0..30 / 30..60`。此时"真阶梯"与"同一个 Z=5 算两遍"**面积不同**：

- 实测 `offset=15` 段 = **600.000000**（x 0..20，即 Z=15 的真实截面）
- 若实现用了 Z=5 两遍，该段会是 900（x 0..30）
- `offset=5` 段 = 900（x 30..60）

⇒ 实现 `Self::section_view_2d(solid, spec.axis, step.offset_mm)` **每段用自己的平面**，不是同一平面算两遍。

### 3.5 局部放大 —— 真裁剪、扫角随半径变 ✓（但 DXF 边界圆位置错，见 B2）

| 项 | 实测 |
|---|---|
| 父视图曲线 | **2**（`CIRCLE r=3` + `SPLINE`；另有 8 条 segments）—— 不是报告说的 5，见 B3 |
| 裁后 | **2 段 `Arc`**，各在半轴 3.000000000 的圆上 |
| 扫角 | `1.268367681648` rad = `2·acos(7.25/9)` = `1.2683676816480816`（差 <1e-12）；两段对称 `0..36.336°`、`323.664..360°` |
| 端点内包 | 端点距图心 `1.9999…` ≤ 2.0（1e-9 内） |
| **换半径** | `r=2.5` → 扫角 `1.963530713157` = `2·acos(5/9)` = `1.9635307131572455`（跟随变化，非常数） |
| 换比例 | `scale=3` → `boundary_radius_mm = 6.0`，扫角不变（几何在父视图 mm 域，比例只影响边界/出图），设计一致 |
| 边界半径 | `2.0 mm × 2 = 4.000000`（DXF 里 `CIRCLE r=4.000000`） |

### 3.6 装配交替剖面线 —— 实测 45°/90°，差 45° ✓

- DXF 文本：`PART A HATCH 45.0 DEG` / `PART B HATCH 90.0 DEG`。
- 从**产出线段** `atan2` 反算（mod 180）：直方图 `{45.0°: 16 段, 90.0°: 13 段}` —— 只有两个方向，差 **45.000000°**。
- 面积（我的夹具 A=40×30、B=40×10）：1200.000000 / 400.000000，与各自几何一致。

## 4. 破坏性验证（5 组，亲手做；每组后 `git checkout --` 还原）

| 组 | 改坏什么 | 用例 | 退出码 | 结果 |
|---|---|---|---|---|
| D1 | `is_circle = false`（ARC 退回 ELLIPSE） | `dxf_has_native_arc_ellipse_spline` | **101** | 红 ✓（`no ARC`） |
| D2 | 每段都用第 1 段平面（Z=15） | `stepped_section_and_detail_view_valid` | **101** | 红 ✓（`region areas [900.0, 0.0]`） |
| D2′ | **每段都用第 2 段平面（Z=5）** | 同上 | **0** | **绿 —— 用例抓不到"同一平面算两遍"**（见 B4） |
| D3 | 局部放大不裁剪（`radius = 1e9`） | 同上 | **101** | 红 ✓（边界/F 断言） |
| D4 | 所有件同一剖面角 | `assembly_section_alternates_hatch_angles` | **101** | 红 ✓ |

每组还原后 `git status --short` 干净（仅审查期临时探针，删除后全干净）。

## 5. 缺陷与偏差（签"可信"前需处理）

### B1（阻塞）`SPLINE` 头部组码与 DXF 定义**错位一位**

`hlr_drafting.rs` 写的是 `70=degree, 71=#knots, 72=#poles, 73=0`；DXF（AC1015 及之后）的 SPLINE 定义是
**`70`=标志位（1 闭合/2 周期/4 有理/8 平面/16 线性）、`71`=度数、`72`=节点数、`73`=控制点数、`74`=拟合点数**
（[Autodesk DXF Reference — SPLINE](https://help.autodesk.com/cloudhelp/2016/JPN/AutoCAD-DXF/files/GUID-E1F884F8-AA90-4864-A215-3182D47A9C74.htm)、
[ezdxf `AcDbSpline` 定义](https://github.com/mozman/ezdxf/blob/1866744803e5b6a02ae16db456707970922a0e2e/src/ezdxf/entities/spline.py)）。
本文件（`$ACADVER=AC1015`）实际写成 `70=3`（被读成"闭合+周期"）、`71=9`（被读成度数 9）、`72=5`（被读成 5 个节点，
后面却跟 9 个 `40`）、`73=0`（**0 个控制点**）⇒ 任何真正解析 SPLINE 的读者（ezdxf / LibreCAD / QCAD / FreeCAD）
会拒绝或读成空曲线。

同一分支里 `40`（节点）、`41`（权）、`42`（节点容差）、`10/20/30`（极点）都是对的；**只有 4 个计数/标志槽整体错位**。

因此判据 1 里 `group(72) == 5`（`wp_21_1_drawing.rs:271`）断言的是**写端自己的约定**，不是 DXF 的
"控制点数"，等于用同一条错位规则给自己作证。`REPORT.md §1` 表格也把 `70 度数、71 节点数、72 极点数` 当规范写下。

补充语境（非本 WP 引入）：整个 DXF writer 从基线起就**不带 R2000 的 `100 AcDb…` 子类标记**（`grep -c AcDb` 基线/HEAD 皆为 0），
文件本就是"简化版伪 R2000"。`ARC`/`ELLIPSE`/`CIRCLE` 的组码是对的（只有 SPLINE 错位），所以宽松读者能读前三个、读不了样条。

**建议**：`70=0`（或按有理/闭合置位）、`71=degree`、`72=knots.len()`、`73=poles.len()`、`74=0`；判据改为
"按 DXF 定义取 `71/72/73` 校验"，并加一条"用外部读者或本仓 `dxf_import` 之外的独立解析器能读到 5 个控制点"的护栏。

### B2（阻塞）`export_detail_view_dxf` 的边界圆画在视图原点，不在放大图心

`origin=(120,120)`、`bbox_min = 图心 − 半径`、`scale = 2` ⇒ `to_sheet(图心) = (124,124)`，但边界圆写死在
`(120,120)`。实测 DXF：边界 `CIRCLE c=(120,120) r=4`，而两段 `ARC c=(121,124) r=6`，端点距边界圆心
**5.850273 / 9.545032 mm**（远超 4.0） ⇒ 交付的 DXF 里"放大圆"与"被裁剪的弧"**对不上**，图上是一个圆去切两段
落在外面的弧。（`scale=1` 时同样偏 `(r,r)`，不只是 scale≠1 的问题。）

内存结构 `DetailView2D` 的端点确实都在半径内（§3.5），但**交付物**不满足判据 2 的"端点 ≤ 半径"。
现有用例只断言 `detail_dxf.contains("DETAIL B")` / `SCALE 2.00:1`，没有几何断言 ⇒ 未覆盖。

**建议**：边界圆中心改用 `view.to_sheet(detail.center_parent)`（或令 `origin` 与 `bbox_min` 自洽），
并加"DXF 里所有 ARC/线段端点到边界圆心的距离 ≤ `boundary_radius_mm` + 1e-9"的断言。

### B3（报告偏差）"局部放大 5 父曲线 → 2 段弧" —— 实测父视图只有 **2** 条曲线

判据夹具 `detail_part()`（`wp_21_1_views.rs:124-188`）只有 2 条精确边（201 圆、202 样条）⇒ 父视图
`curves.len() == 2`，裁剪后 2 段弧。`REPORT.md §2 #2` 与 `raw/measured_values.log`（`parent curves 5 -> detail curves 2`）
写的 5 与本提交的用例夹具不符（5 是**另一套**夹具/去重后的数）。数字须改，或说明是哪套夹具。

### B4（用例强度）阶梯剖用例抓不到"同一平面算两遍"（D2′ 绿）

`stepped_part()` 的高块与矮块**都是 30×30 footprint**，所以条带 `0..30` 在 Z=15 与 Z=5 下截面完全相同
⇒ 只需第 2 段用 Z=5，"两段各 900"就成立，用例（面积 + 条带内包 + 迹线，全部来自 spec）照过。
实现本身是对的（§3.4 判别夹具证明），但**判据自证不了**它。

**建议**：把夹具换成"高块比条带窄"（如本审查的 20 宽高块），或直接断言
`region[0].loops == section_view_2d(Z=15) 的条带裁剪`（逐点）。

### B5（措辞）`ELLIPSE` 的"1e-9"是内存值，不是文件值

DXF 的 `40` 只写 6 位小数：`0.577350`，与 `1/√3` 差 **2.69e-7**；用例容差也是 `1e-6`（与文件一致）。
`REPORT.md §2 #1` 的"从 DXF 里量出的 41 … 逐位相等（1e-9）"应改为"内存 1e-9 / 文件 6 位小数 2.7e-7"。

### B6（小）阶梯剖第 2 段带一条**退化零面积环**

`[(30,30),(30,30),(30,7.5),(30,0),(30,0)]`（5 点共线）通过了 `lp.len() >= 3` 过滤，会被写进 DXF
（`SECTION_VIEW` 21 条线里含零长段）。不影响面积/断言，属观感与下游稳健性问题。

## 6. REPORT 诚实性 / "库级可用、产品未接线"

- **三数 `fixed=6 / resolved=9 / not_covered=5`**：名实相符。#4.0 六条、#4.4 九条（= §2 表 9 行）、§5 五条，
  逐条能对上证据；`not_covered` 5 项都带"性质 / 现状 / 建议路由"，其中 #1 是写域外、#3 是诚实拒绝、#4 是设计取舍。
  但 `resolved` 里 #1/#2 的**具体数值**受 B1/B3/B5 影响，"通过"结论可留、数字须改。
- **"五种新画法只有内核 API + 独立 DXF，未接 `DrawingSpec`/CLI" —— 确认为真**（我自己 grep）：
  `stepped_section_view / SteppedSectionSpec / DetailViewSpec / detail_view / half_section_view /
  HalfSectionSide / assembly_section_hatch / AssemblySectionPart / AssemblyHatchRegion / center_marks /
  simplified_thread_lines / simplified_thread_end_view / SimplifiedThreadSpec / export_stepped_section_dxf /
  export_detail_view_dxf / export_assembly_section_dxf / export_annotation_dxf / ProjectionAngle /
  DrawingLayoutOptions / three_view_layout_in_projection / layout_views_in_projection / assembly_hatch_angle /
  ADJACENT_HATCH_ANGLE_STEP_RAD / SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO` 在 `crates/aether-app` +
  `crates/aether-mcp` 中调用点**全部为 0**；产品路径只调 `export_drawing_dxf` / `export_drawing_svg`
  （`server.rs:467/1077/1079`、`fsec_battery.rs:4697/4702`、`tools.rs:4440`），走 `DrawingLayoutOptions::default()`。
  ⇒ 状态标注"**库级可用 / 产品未接线**"成立，不是措辞。`§5.1` 的 3 处完整 `DrawingSpec` 字面量
  （`server.rs:1041`、`fsec_battery.rs:4686`、`wp_d4_drawing.rs:141`）与 3 处 `..Default::default()` 也已核对属实。

## 7. 签发

**有条件可信。** 判据 1/2/3 的几何量、两构建门禁、写域红线、proven-red、破坏性红→绿均**独立实测成立**；
但 B1（SPLINE 组码错位，直接影响判据 1 的"原生实体"可用性）与 B2（局部放大 DXF 边界圆错位，直接影响判据 2
的交付物）是**代码缺陷**，B3/B5 是**报告数字偏差**，B4 是**判据自证强度不足**。这四项修完可升"可信"。

---

## 核销（closure）— 被审 HEAD `a6b3410`

复核方式与首轮相同：**同一套自写探针 + 自写 Python DXF 解析器在 `a6b3410` 上重跑**（探针用完即删，
`git status` 干净），不采信实现方的 `spec_readback`/日志数值。

| 项 | 结论 | 我的独立实测 |
|---|---|---|
| **B1** SPLINE 组码 | **关闭** | `70=0 / 71=3 / 72=9 / 73=5 / 74=0`，`len(40)=9`、`len(10)=5` ⇒ **规范语义下控制点数 = 5**，且 `72 = 73+71+1 = 5+3+1`。三条互不依赖的路径同值：我的探针重新导出的文件、仓内提交的 `raw/wp_21_1_drawing.dxf`、我的解析器。判据已从 `group(72)` 改为 `group(70)=标志 / group(73)=控制点数`，新增 `spline_group_codes_follow_the_dxf_spec` 按规范读并断言节点数关系 |
| **B2** 局部放大坐标系 | **关闭** | 边界圆（`FRAME` 层）`(120.000000, 120.000000) r=4.000000`，两段弧 `(117.000000, 120.000000) r=6.000000`，端点距圆心最大 **4.000000023**。锚点改为 `bbox_min = bbox_max = center_parent` ⇒ `to_sheet(p)=origin+(p−center)·scale`，两个对象终于同坐标系 |
| **B3** 夹具数字 | **关闭（分写）** | 判据夹具：父视图 **2 条曲线**（`Circle`+`Spline`）+ 8 段直线 → **2 段弧**，各 `36.336058°`、合计 `72.672116°`（与仓内 `raw/detail_view_counts.log` 一致）。5 曲线那一套确为 `fixture_plate` 正视图（我实测 5 条：`CIRCLE/ARC/CIRCLE/POLYLINE/SPLINE` + 8 段），但"5→2"这一步仓内**没有对应日志或用例**，现在只是一句口径、已不再冒充判据数字 |
| **B4** 阶梯剖自证强度 | **关闭** | 我亲手做的 D5 变异（两段都用 Z=5）现在 **红**：exit **101**，`step 1 (Z = 15, strip X 0..30) must cut only the tall block = 600 mm^2, got [780.0, 900.0]`（`wp_21_1_views.rs:320`）。新夹具 3 块（x 0..20 / 22..28 / 30..60，高 20/10/10）让 600≠900 成立，另加逐点参照（自写 Sutherland–Hodgman）与两段 bbox `0..20` / `30..60` |
| **B5** 精度措辞 | **关闭** | 已分层：文件 `0.577350` / 内存 `0.577350269` / 差 `2.69e-7`；我实测文件值一致 |
| **B6** 退化环 | 已转 `not_covered` #6 | — |

**关于 1e-6 余量的判断（B2）**：接受。它量的不是几何，而是**6 位小数读回**的量化误差 —— 文件里 `r`、`θ`
各只保留 6 位，反推重建的灵敏度是 ±1.4e-6 mm（`r` 半 ulp 5e-7，`θ` 半 ulp `0.5e-6 deg = 8.7e-9 rad × 6`），
而实测外溢仅 **2.3e-8**，比量化上限小约 60 倍；解析上交点在圆上（父视图端点 `(12.4166667, 6.7775608)` 到
`(11.5,5)` = `2.0000000000000004`）。若要更严，把 `40/50/51` 写 9 位小数，或直接比解析交点。

**三数**：`8 / 11 / 6` 与 §4.0（8 行）、§4.4（11 行）、§5（6 行）逐一对应。**门禁**（干净树、探针已删）：
`fmt=0`；`clippy` **0/0**（`touch` 强制重编）；`cargo test -p aether-kernel` **225/225**、
`--no-default-features` **225/225**，两条新用例在列。**写域**：修复提交 15 个文件全在
`hlr_drafting.rs` / `crates/aether-kernel/tests/**` / `docs/evidence/waves/WP-21.1/**`；无断言放宽
（容差仍 1e-9，数值随夹具改：半剖 `1680 = 900 + 780`）。

**结论：B1–B5 全部核销，阻塞项 0。** 三项遗留均为记录级、不影响判据：
(i) 测试运行时写 `docs/evidence/waves/WP-21.1/raw/*.dxf`（确定性，跑完 `git status` 仍干净）；
(ii) `5 → 2` 口径缺日志，建议删掉或补测；
(iii) 整份 DXF 仍无 R2000 的 `100 AcDb…` 子类标记（基线 `8cbc5bb` 起即为 0 处，非本 WP 引入）。
