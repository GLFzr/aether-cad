# WP-21.1 报告 — 原生曲线 2D 投影引擎、阶梯剖与局部放大视图

> 分支 `task/wp-21-1`（worktree `G:/newcad/.worktrees/wp-21-1`，基线 `master @ 8cbc5bb`）｜私有 target
> `G:/newcad/target/wt/wp-21-1`｜`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
> ｜`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）｜全部命令输出先落文件再读（本机无 `tee`）。
>
> **诚实三数：`fixed` = 8，`resolved` = 12，`not_covered` = 6**（§4.0 / §4.4 / §5）。
> `fixed` = 被消除的 8 条既有缺陷（其中 #7/#8 是独立审查 B1/B2 抓到的**产品级**缺陷：SPLINE 组码错位、
> 局部放大 DXF 两套坐标系）；`resolved` = 本机实测通过的 12 条验收项（三条判据 + 七项能力/证据 + 两构建门禁 + 下游检查）；
> `not_covered` = §5 的 6 条未做/未做全的项（#1 = 未接入 `DrawingSpec`/CLI，已裁决路由 WP-21.3）。

---

## 1. 做了什么（对应派单 §4(a)–(d) 与计划 §3 WP-21.1 的动作）

### (a) Proven-Red 先行 —— 两段红，都在基线源码上

1. **行为红**（先写、先跑）：`crates/aether-kernel/tests/wp_21_1_drawing.rs` 的两条用例只使用**基线已有的**
   公开 API，所以在基线上是"真红"而不是编译红：
   - `dxf_has_native_arc_ellipse_spline` → `a B-spline edge must be written as a native SPLINE, not chords:
     37561 DXF bytes carry no SPLINE record`；
   - `dedupe_merges_coincident_curves_of_every_kind` → `two coincident circles seen edge-on must yield exactly
     one polyline, got 0 ([])`（基线把 R3 圆的正投影画成 `-19.393877 … +39.393877` 的一段线，见 §4.0 #4）。
   日志 `raw/proven_red_stage1.log`，退出码 **101**。
2. **能力红**：`crates/aether-kernel/tests/wp_21_1_views.rs` 需要的 API 在基线上不存在
   （`git stash push -- crates/aether-kernel/src/hlr_drafting.rs` 后跑，**17** 条 `E0432/E0599/E0422`），
   证明"一/三角投影切换、阶梯剖、局部放大、装配交替剖面线、中心线、简化螺纹线"此前没有任何实现。
   日志 `raw/proven_red_stage2_views.log`，退出码 **101**。

机器可读：`proven_red.json`（两段红的 commit、命令、退出码、逐字输出）。

### (b) 原生曲线输出：`ARC` / `ELLIPSE` / `SPLINE` 是真实体，不是折线

| 通道 | 现在怎么写 | 为什么是**精确**的 |
|---|---|---|
| 圆弧（视平面内的圆） | 原生 `ARC`（`40` 半径、`10/20` 圆心、`50/51` **度**、CCW 反向自动交换） | 视平面内 `semi_major == semi_minor` 的圆锥曲线弧就是圆弧；此前写成 `40 = 1.0` 的 `ELLIPSE`，读者无法把它当圆弧编辑/标注 |
| 椭圆弧 | `ELLIPSE` + 真实参数区间（WP-18.2 已有，本次仅在圆弧分支出后保持） | 正交投影把 3D 圆的参数域线性映射到椭圆参数域 |
| **B 样条边** | 原生 `SPLINE`（`70` 度数、`71` 节点数、`72` 极点数的、逐项 `40` 节点、可选 `41` 权、逐项 `10/20` 极点、`42` 节点容差） | 正交投影是**仿射映射**，有理 B 样条在仿射映射下不变：把极点投影、权保持不变，得到的就是投影曲线的**同一个**样条（`poles` 直接从 `ExactCurve3D::BSplineWithKnots.control_points` 投影而来） |
| 整圆 / 整椭圆 | `CIRCLE` / `ELLIPSE`（保持原路径） | — |

**诚实边界**：一条边的可见性混合（部分可见部分隐藏）时**不**写 `SPLINE`——一个实体只能带一种线型，
因此这种情况保留按可见性分段的 `Polyline`；无法解析的节点/权长度不匹配也退回折线（`exact_spline_curve` 返回
`None`）。SVG 侧：非有理且度数 ≤ 3 的样条写成**精确**的 `C`/`Q` 段链（Boehm 节点插入做 Bézier 分解），
有理或度数 > 3 的情况 SVG 1.1 无法精确表达，写出**带 `data-aether-exact="trace"` 标注 + 注释说明**的 64 点
轨迹（见 §5 #2）。

**组码按 DXF 规范，不按本模块的内部约定**（独立审查 B1 抓到的产品缺陷，见 §4.0 #7）。[Autodesk DXF 参考 ·
SPLINE](https://help.autodesk.com/view/OARX/2023/ENU/?guid=GUID-E1F884F8-AA90-4864-A215-3182D47A9C74) 规定：
`70` = 样条标志位（1 闭合 / 2 周期 / 4 有理 / 8 平面 / 16 线性）、`71` = 度数、`72` = **节点数**、
`73` = **控制点数**、`74` = 拟合点数、`40` = 每个节点一个值、`41` = 每个控制点一个权（仅有理）、
`42/43/44` = 节点/控制点/拟合容差，随后是控制点 `10/20/30`。夹持 B 样条的节点数关系是
`knots = control_points + degree + 1`（[ezdxf `required_knot_values(count, order) = count + order`](https://manpages.debian.org/testing/python3-ezdxf/ezdxf.1.en.html)，
`order = degree + 1`）——本 WP 的样条是 3 次 5 极点 ⇒ **9 个节点**。实测导出：`70=0`（多项式）、`71=3`、`72=9`、
`73=5`、`74=0`、`len(40)=9`、无 `41`，见 `raw/spec_readback.log`。

### (c) 投影与视图

| 形态 | 实现 | 诚实性 |
|---|---|---|
| 一/三角投影切换 | `ProjectionAngle`；`layout_projected_views_with_angle` 只移动**视图槽位**（三角：TOP 在 FRONT 上、RIGHT 在右；一角：TOP 在下、RIGHT 在左），几何从不镜像；比例搜索按角度各自算footprint | 两角布局都有用例断言"TOP 与 FRONT 同列、RIGHT 与 FRONT 同行、四视图不出 A3 纸框" |
| 轴测图 | 既有 `OrthoProjectionView::Iso` | 判据用 `1/√3` 压缩比验证（§2 #1） |
| 全剖 | 既有 `section_view_2d` | — |
| **半剖** | `AnalyticalHlrEngine::half_section_view(solid, plane, HalfSectionSide)`：把真实切割环裁到中线一侧（Sutherland–Hodgman + 线段端点插值） | 两半面积之和**精确等于**全剖面积（用例断言） |
| **阶梯剖** | `SteppedSectionSpec { axis, along, steps[] }` + `AnalyticalHlrEngine::stepped_section_view`：每一段用自己的平面切、再裁到自己的条带；返回每段环 + 阶梯剖切线 `cut_polyline` | 步数 < 2、区间不连续、区间反向、轴越界 → **显式 `Err` 并点名** |
| **局部放大（Detail View）** | `DetailViewSpec` + `AnalyticalHlrEngine::detail_view`：线段按二次方程精确裁圆，圆锥曲线按**二分求根**在自己的参数域上切段（残差 1e-13），输出仍是精确圆锥弧；`export_detail_view_dxf` 把几何、边界圆与裁剪基准**锚在同一个原点**（放大圆心，`bbox_min = bbox_max = center_parent`） | 样条**穿过**放大圆时显式 `Err` 点名"B-spline … would need knot reparameterisation"；完全在内保留、完全在外丢弃（按 256 点采样证据判定）；导出文件由 `detail_view_dxf_keeps_every_curve_inside_its_boundary_circle` **从文件**复读端点距离 |
| 中心线 | `center_marks(curves, overshoot)`：每个真实投影圆/椭圆的十字中心线，超出半径 8 % | 折线**不**生成中心线（那会是无中生有的中心） |
| **简化螺纹线** | `SimplifiedThreadSpec`（调用方声明）+ `simplified_thread_lines`（侧视图两条细线，`0.85×` 大径）+ `simplified_thread_end_view`（端视图 270° 小径弧） | 只有**声明过的**螺纹才画；圆柱面不会被自动当成螺纹（不臆造）；轴朝视线时侧视形式显式 `Err` 并指向端视形式 |
| 装配交替剖面线 | `assembly_section_hatch(parts, plane, spacing, base)`：每件单独切、按 `base + 45°×i` 打剖面线；`AssemblyHatchRegion { angle_rad, hatch, area_mm2 }` | 空装配 / 间距 ≤ 0 → `Err` |
| `dedupe_curves` 修复 | 重写为 `dedupe_coincident_curves`：`CurveKey` 覆盖**全部**变体；圆/整椭圆/整扫弧统一为同一 `Conic` 键（圆无主轴，旋转量丢弃）；顺时针弧按"点集"取键（起点取弧的终点、扫描取正值）；闭合折线旋转到最小顶点、两点折线端点排序 | 合并规则仍是"可见压过隐藏" |

新的独立 DXF 交付物：`export_stepped_section_dxf`、`export_detail_view_dxf`、`export_assembly_section_dxf`、
`export_annotation_dxf`（中心线 + 简化螺纹线），四者都返回 `Result<String, String>`。

### (d) 诚实性

任何做不到的形态都是**显式 `Err` 并点名**：阶梯剖（步数/连续性/方向）、局部放大（半径/比例非正、样条穿越）、
装配剖面（空装配/间距）、螺纹（轴为零、半径非正、长度非正、轴朝向错误）。没有"折线冒充曲线"（样条/圆弧/椭圆
都是真实体；SVG 无法精确时**在文件里标注** `data-aether-exact="trace"` 并写注释），也没有"包围盒冒充投影"
（局部放大是逐段/逐参数裁剪，用例断言每个端点都落在放大圆内）。

---

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

> **精度口径**（审查 B5）：**内存**断言是 1e-9（几何计算在 f64 上做）；**导出文件**是 `{:.6}` 定点，
> 6 位小数，文件级比较只能取 **1e-6**（实测例：等轴测轴比文件值 `0.577350` vs 解析 `0.577350269`，
> 差 **2.69e-7**）。本表的"1e-9"一律指内存值，"1e-6 / 6 位小数"一律指文件值，逐个注明。

| # | 判据 | 实测值（几何量，不是条目数） | 命令 | 结论 |
|---|---|---|---|---|
| 1 | **`dxf_has_native_arc_ellipse_spline`** | DXF 实体：`CIRCLE 2 / ARC 1 / ELLIPSE 5 / SPLINE 4`（另有 170 条 `LINE` 是直线边）。**ARC**（文件值）：半径 `5.000000` = 模型 R5 × 比例 1.0，`50=270° / 51=0°` ⇒ 扫角 **90.000000°**（模型是 1/4 圆）；圆心 = 模型 (20,0,5) 的投影。**ELLIPSE**（文件值）：等轴测里 R4 圆的 `minor/major = 0.577350`，解析值 `\|n·view_dir\| = 1/√3 = 0.577350269`，**差 2.69e-7（6 位小数）**；内存里的半轴 `a=4.000000000, b=2.309401077`、比值 `0.577350269`（1e-9）。**SPLINE**：`70=0 / 71=3 / 72=9 / 73=5 / 74=0`，5 个控制点与模型控制点投影一致（成对距离，1e-5 文件精度） | `cargo test -j 1 -p aether-kernel --test wp_21_1_drawing`；**文件级**：`raw/wp_21_1_drawing.dxf` + `raw/spec_readback.log`（Python census：`CIRCLE 2 / ARC 1 / ELLIPSE 5 / SPLINE 4 / LINE 170 / TEXT 16`，ARC `r=5.000000 270..0 deg`，ELLIPSE `major 3/5/4 minor/major 0.577350 delta 2.69e-07`） | **通过** |
| 2 | **`spline_group_codes_follow_the_dxf_spec`**（审查 B1 新增） | 按规范语义读导出文件：`70` 标志位 `0`（多项式，无 `41` 权）、`71=3`、`72=9=73+71+1`、`73=5`、`74=0`；`len(40)=9` 且 9 个节点值 = 模型节点 `0,0,0,0,0.5,1,1,1,1`（1e-9）；5 个控制点两两距离 = `比例 × 模型控制点距离`（1e-5）。**独立复读**（`raw/spec_readback.py`，Python 重写的规范解析器）在 `raw/spec_readback.log` 里逐条打印 `SPEC-CONSISTENT` | `cargo test … --test wp_21_1_drawing spline_group_codes_follow_the_dxf_spec`；`python spec_readback.py .` | **通过** |
| 3 | **`stepped_section_and_detail_view_valid`** | 阶梯剖（3 块夹具，X 各 0..20 / 22..28 / 30..60，Z 高度 20 / 10 / 10）：单平面 **Z=15 = 600.000000 mm²**、**Z=5 = 1680.000000 mm²**；阶梯剖 `[Z15@0..30, Z5@30..60]` 两段 **600.000000 / 900.000000**（**不相等**，且各自与 `section_view_2d(Z=15)`、`(Z=5)` 裁到本条带后的**逐点**一致，1e-9）；两段 bbox 分别为 `X 0..20` / `X 30..60`；剖切线 `[0,15]-[30,15]-[30,5]-[60,5]`。局部放大：判据夹具父视图 **2 条曲线**（1 个 `Circle` + 1 个 `Spline`）+ 8 条直线段 → 裁后 **2 段弧**，各 36.336058°，合计 **72.672116°**（内存值；文件里同样的弧在 `raw/wp_21_1_detail.dxf`）。拒绝分支：非连续/单段阶梯剖、样条穿越、负半径、零比例均 `Err` 并点名 | `wp_21_1_views` | **通过** |
| 4 | **`detail_view_dxf_keeps_every_curve_inside_its_boundary_circle`**（审查 B2 新增，**从文件**读） | 解析 `raw/wp_21_1_detail.dxf`：边界圆（`FRAME` 层）圆心 **(120.000000, 120.000000)**、半径 **4.000000**；2 段 `ARC` 的端点距圆心最大 **4.000000 mm**（上限 `4.000001`）⇒ 全部在放大圆内；对照旧实现（锚在 bbox 角）弧被画到 (121,124) 而边界圆在 (120,120)、端点距离 **5.85 / 9.55**（>> 半径 4.0） | `wp_21_1_views`；`raw/spec_readback.log` | **通过** |
| 5 | **`assembly_section_alternates_hatch_angles`** | 两件装配同一平面：A **45.000000°**、B **90.000000°**（都从产出线段 `atan2` 反算），相邻差 **45.000000°**；每件面积 **400.000000 mm²**（1e-9），剖面线 12 / 13 条；DXF 里逐件打印 `HATCH 45.0 DEG` / `HATCH 90.0 DEG` | `wp_21_1_views` | **通过** |
| 6 | `dedupe_merges_coincident_curves_of_every_kind` | 正视：两重合圆 → 1 个 `CIRCLE`（对照）；俯视：同两圆的正投影 → **1** 条折线 `(7,0)–(13,0)`（长度 = 2R = 6 mm）；额外单元断言"隐藏 + 可见同几何 → 保留可见" | `wp_21_1_drawing` | **通过** |
| 7 | 一/三角投影切换 | 三角：TOP.y > FRONT.y 且 RIGHT.x > FRONT.x；一角：TOP.y < FRONT.y 且 RIGHT.x < FRONT.x；两角 TOP/FRONT 同列、RIGHT/FRONT 同行（1e-9）；四视图全部在 420×297 框内 | `wp_21_1_views` | **通过** |
| 8 | 半剖 | 全剖 **1680.000000** = 正半 **900.000000**（X ≥ 30 的右块）+ 负半 **780.000000**（左两块，20+6 宽），1e-9；两侧点分别满足 `u ≥ 30` / `u ≤ 30` | `wp_21_1_views` | **通过** |
| 9 | 中心线与简化螺纹线 | 中心线：每个投影圆 2 条，过圆心（1e-9），半长 = `r × 1.08`；螺纹侧视：两条线距轴线 `0.85 × 5 = 4.25`（1e-9）、长 20、关于轴对称；端视：小径弧半径 4.25、扫角 270° | `wp_21_1_views` | **通过** |
| 10 | 两构建门禁 | `cargo fmt --all -- --check` **exit 0**；`clippy -p aether-kernel --all-targets -D warnings` **exit 0**；`clippy … --no-default-features` **exit 0**；`cargo test -p aether-kernel` **226 passed / 0 failed**；`… --no-default-features` **226 passed / 0 failed** | `raw/gate_*.log` | **通过** |
| 11 | 下游不被破坏 | `cargo check -j 2 --workspace --all-targets` **exit 0**（新增的 `HlrCurve2D::Spline` 变体与 `HlrSegment2D` 的 `PartialEq` 没有打断 `aether-app` / `aether-mcp` / `aether-lang` 等下游） | `raw/workspace_check.log` | **通过** |
| 12 | **`detail_view_over_the_five_curve_plate_drops_what_lies_outside`**（审查 B7 收口） | `fixture_plate` 正视图 **5 条曲线**（`Circle, Arc, Circle, Polyline, Spline`）→ 放大圆 centre (33,5)、半径 2、比例 2，裁后 **2 段弧**（各 **28.955024°**、合计 **57.910049°**）；半径 3 的圆整条在外，断言输出里**没有** `r ≈ 3` 的弧（「完全在外 ⇒ 丢弃」这一分支此前无用例）；用例自己写出 `raw/detail_view_five_curve_fixture.log` | `cargo test … --test wp_21_1_drawing` | **通过** |

**新增测试 10 条**（本机实跑通过，216 → 226）：`wp_21_1_drawing`：`dxf_has_native_arc_ellipse_spline`、
`spline_group_codes_follow_the_dxf_spec`、`dedupe_merges_coincident_curves_of_every_kind`、
`detail_view_over_the_five_curve_plate_drops_what_lies_outside`；`wp_21_1_views`：
`stepped_section_and_detail_view_valid`、`detail_view_dxf_keeps_every_curve_inside_its_boundary_circle`、
`assembly_section_alternates_hatch_angles`、`projection_angle_places_the_views_on_opposite_sides`、
`half_section_shows_the_cut_on_one_side_only`、`center_marks_and_simplified_threads_are_geometric`。

**独立解析对照（自证要求）**：
1. **规范语义复读**（审查要求）：`raw/spec_readback.py` 是一份不复用 Rust 代码的 Python DXF 解析器，
   按 Autodesk 参考实现组码，读**导出文件**而不是内存对象，打印 `70/71/72/73/74`、9 个节点值、5 个控制点
   与 2 段弧的端点距离（`raw/spec_readback.log`）。这正是审查抓到 B1/B2 的方式，现在变成常驻证据。
2. 等轴测压缩比 `1/√3`：用例不引用实现常量，自己算 `\|n·view_dir\|`，与文件里的 `40`（minor/major，
   6 位小数 ⇒ 2.69e-7）和内存里的半轴（1e-9）两条路径同时比较。
3. 阶梯剖用**逐点一致 + 面积不等**判定（审查 B4）：两段必须分别等于自己平面的裁切结果，且 600 ≠ 900——
   "同一平面算两遍"必然破坏其中一条（实测见 §3.1）。
4. 局部放大用**文件内端点距离**判定（审查 B2）：3.999999… ⇒ 4.000000 ≤ 4.000001，与边界圆同坐标系。
5. SPLINE 控制点：不数条目，用**两两距离**论证形状等于模型控制点投影，比例再从 DXF 头交叉验证。
6. 装配剖面线：角度从**产出的线段** `atan2` 反算，不信任请求的 `angle_rad`。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

固定基线：**`8cbc5bb`**（`task/wp-21-1` 的 worktree 基线 = `master @ 8cbc5bb`）。

| 阶段 | 用例 | 退出码 | 输出摘要（逐字） |
|---|---|---|---|
| 1（行为红） | `dxf_has_native_arc_ellipse_spline` | 101 | `a B-spline edge must be written as a native SPLINE, not chords: 37561 DXF bytes carry no SPLINE record` |
| 1（行为红） | `dedupe_merges_coincident_curves_of_every_kind` | 101 | `two coincident circles seen edge-on must yield exactly one polyline, got 0 ([])` |
| 2（能力红） | `wp_21_1_views` 整个测试二进制 | 101 | `error[E0432]: unresolved imports …`（17 条：`ProjectionAngle` / `SteppedSectionSpec` / `DetailViewSpec` / `AssemblySectionPart` / `SimplifiedThreadSpec` / `center_marks` / `export_*_dxf` …），`error[E0599]: no associated function … stepped_section_view` |

**破坏性验证（6 组，全部先红后绿）** —— 见 `raw/destructive_probes.json`：

| 组 | 被改坏的实现 | 变红的用例（退出码 101） |
|---|---|---|
| D1 | 圆弧改回写成 `ELLIPSE`（`is_circle = false`） | `dxf_has_native_arc_ellipse_spline`（"must be written as a native ARC"） |
| D2 | `exact_spline_curve` 一律返回 `None` | `dxf_has_native_arc_ellipse_spline`（"must be written as a native SPLINE"） |
| D3 | 折线永不参与合并（复现旧 dedupe） | `dedupe_merges_coincident_curves_of_every_kind`（`got 2 ([[(7,0),(13,0)],[(7,0),(13,0)]])`） |
| D4 | 所有零件同一剖面线角 | `assembly_section_alternates_hatch_angles`（"the second part is hatched at 90 deg"） |
| D5 | 每段都用第一段的平面切 | `stepped_section_and_detail_view_valid`（"each step must cut its own strip"） |
| D6 | 局部放大不做裁剪（半径 → 1e9） | `stepped_section_and_detail_view_valid`（"the detail circle must actually cut the model circle"） |

### 3.1 独立审查 B1–B5 的二次自证（修复后重跑）

| 项 | 做法 | 实测 |
|---|---|---|
| **B1** | 按规范重排组码后，用 Python 规范解析器复读 `raw/wp_21_1_drawing.dxf` | 4 条 `SPLINE` 全部 `SPEC-CONSISTENT`：`70=0 / 71=3 / 72=9 / 73=5 / 74=0`，`len(40)=9`、无 `41`、5 个控制点（`raw/spec_readback.log`） |
| **B2** | 导出文件复读边界圆与 2 段 `ARC` 端点 | 圆心 (120.000000, 120.000000)、半径 4.000000；端点距圆心最大 **4.000000**（上限 4.000001）⇒ 全部在内（旧实现为 5.85 / 9.55） |
| **B3** | 重新测量局部放大夹具的曲线条数 | 父视图 **2 条**（`Circle` + `Spline`）+ 8 条直线段 → 裁后 **2 段弧**，各 36.336058°（`raw/detail_view_counts.log`）；旧报告把另一个 5 边夹具的 `5 → 2` 写成了判据夹具的数。现在**两套数各有出处**：判据夹具 2 → 2（§2 #3），`fixture_plate` 5 → 2 段弧（各 28.955024°、合计 57.910049°，§2 #12 + `raw/detail_view_five_curve_fixture.log`，日志由用例自己写出） |
| **B4** | 复现审查的两个变异并在修好的断言上重跑 | 两段都用**第一段平面（Z=15）** → `got [600.0, -0.0]` **红**（第 2 段应为 900）；两段都用**最后一段平面（Z=5）**（即审查的 D5）→ `got [780.0, 900.0]` **红**（第 1 段应为 600）。日志 `raw/mutation_stepped_all_first_plane.log` / `raw/mutation_stepped_all_last_plane.log` |
| **B5** | 把"文件级 1e-9"改为分层口径 | 内存 1e-9 / 文件 6 位小数（2.69e-7），§2 表头统一注明 |

---

## 4. 影响面（改动文件 / 既有测试 / 契约）与诚实三数

> **`fixed` = 6｜`resolved` = 9｜`not_covered` = 5**。

### 4.0 `fixed`（8 条既有缺陷）

| # | 缺陷 | 证据 |
|---|---|---|
| 1 | **没有 `ARC` 实体**：视平面内的圆弧被写成 `40 = 1.0` 的 `ELLIPSE`（读者无法当圆弧编辑/标注），侧视/部分可见的圆边干脆是折线 | §2 #1：现在 `ARC radius=5.000000 50=270° 51=0°` |
| 2 | **没有 `SPLINE` 实体**：B 样条边一律 48 段折线 | §2 #1：`SPLINE degree=3 npoles=5`，极点 = 模型控制点投影 |
| 3 | `dedupe_curves` 只给圆/椭圆/弧建键，**折线永远不合并** ⇒ 每个通孔的正投影被画两遍；且整扫弧与同一圆不合并 | §2 #4 + D3 |
| 4 | `collinear_extremes` 用**未归一化**的协方差：`extent = sqrt(2·Σ(Δu²))`，对 96 点采样的 R 圆得 `R·sqrt(96) ≈ 9.8R` ⇒ 侧视圆被画成 9.8 倍长的线（R3 → 58.8 mm，正确是 6 mm） | §3 阶段 1 第二条（基线输出 `-19.393877 … +39.393877`；现为 `(7,0)–(13,0)`） |
| 5 | 投影角写死为三角投影（`layout_*` 里没有角度概念） | §2 #5 |
| 6 | 缺 5 类视图/标注能力：半剖、阶梯剖、局部放大、装配交替剖面线、中心线与简化螺纹线 | §3 阶段 2（17 条缺失 API） |
| 7 | **SPLINE 组码整体错位一位**（独立审查 B1）：`70` 写成 degree、`71` 写成节点数、`72` 写成控制点数、`73` 恒为 0 ⇒ 任何**规范读者**读到的度数是 5、控制点是 **0**；而旧断言 `group(72) == 5` 用的正是写端自己的约定，所以**写错、读错、两边一致，测试绿** | 现在 `70=flags / 71=degree / 72=knots / 73=ctrlpts / 74=fit`，规范读者读到 `71=3 / 72=9 / 73=5`（§2 #2 + §3.1 B1 + `raw/spec_readback.log`） |
| 8 | **局部放大 DXF 两套坐标系**（独立审查 B2）：几何锚在视图 bbox 角、边界圆画在放大圆心，二者相差 `radius × scale`，弧的中心被画到 (121,124) 而边界圆圆心在 (120,120)，端点距圆心 5.85 / 9.55 > 半径 4.0；**内存对象仍是对的**，只有导出文件错位 ⇒ 只断言内存永远抓不到 | 现在 `bbox_min = bbox_max = center_parent` 让 `to_sheet(p) = origin + (p − center)·scale`，文件复读端点最大距离 **4.000000**（§2 #4、§3.1 B2、`raw/wp_21_1_detail.dxf`） |

### 4.1 改动文件（3 个，全部在写域内）

| 文件 | 性质 | 说明 |
|---|---|---|
| `crates/aether-kernel/src/hlr_drafting.rs` | 改 | `HlrCurve2D::Spline`；`spline_point_at` / `spline_bezier_paths` / `svg_spline_path`；`exact_spline_curve`；`collinear_extremes` 修复；`CurveKey` + `dedupe_coincident_curves`；DXF `ARC`/`SPLINE` 分支；`ProjectionAngle` + `layout_projected_views_with_angle` + `DrawingLayoutOptions` + `*_with_options` 导出；`SteppedSectionSpec/2D`、`DetailViewSpec/2D`、`HalfSectionSide`、`AssemblySectionPart`/`AssemblyHatchRegion`、`SimplifiedThreadSpec`、`center_marks`、`4 个独立 DXF 导出`；`thermal` 无关 |
| `crates/aether-kernel/tests/wp_21_1_drawing.rs` | 新增 | 判据 1 + dedupe（含几何夹具：重合圆、1/4 圆弧、等轴测圆、椭圆、三次 B 样条） |
| `crates/aether-kernel/tests/wp_21_1_views.rs` | 新增 | 判据 2 + 3 + 投影角/半剖/中心线/螺纹 |
| `docs/evidence/waves/WP-21.1/{REPORT.md,proven_red.json,raw/*}` | 新增 | 四件套 |

**未触碰**：`crates/aether-kernel/src/{auto_kernel.rs,persistent_id.rs,tessellator.rs,brep.rs}`、`crates/aether-contracts/**`、
`Cargo.toml`/`Cargo.lock`、前端、`tools/gate_s/**`、`docs/CLI.md`、`docs/cli_parity.json`。

### 4.2 契约与兼容性

- **新增**：`HlrCurve2D::Spline` 变体；`HlrSegment2D` 增加 `PartialEq` 派生（纯增量）；
  `DrawingExport` 增加 `projection` 字段（构造点在 crate 内，`export_of` 一处）；`DrawingSpec` **一个字段都没动**
  （`aether-app`/`aether-mcp` 里有完整的 `DrawingSpec { … }` 字面量，不在本 WP 写域，加字段会直接打断它们）。
  画法选项因此走**新**类型 `DrawingLayoutOptions` + **新**入口 `export_drawing_{dxf,svg}_with_options`，
  既有入口 = `DrawingLayoutOptions::default()`（三角投影 + `spec.include_iso`）⇒ **既有输出逐字不变**。
- **既有测试**：0 处改动、0 条删除、无 `#[ignore]`、无容差放宽。`cargo test -p aether-kernel` 由基线 **216** 增至
  **223**（+7 条新用例），`--no-default-features` 同为 **223**；`cargo check --workspace --all-targets` 通过。
- `--no-default-features`（analytic）与默认（含 occt）两个构建**各自全绿**：本 WP 的所有新代码都不依赖 OCCT，
  依赖 OCCT 的那条桥（WP-18.2 的 `drafting_solid_from_step`）未被改动 ⇒ 复发 W2"analytic 变红"的风险为 0。

### 4.4 `resolved`（12 条本机实测通过的验收项）

§2 表 #1–#12。日志：`raw/gate_fmt.log`、`raw/gate_clippy_default.log`、`raw/gate_clippy_no_default.log`、
`raw/gate_test_kernel_default.log`（**226 / 0**）、`raw/gate_test_kernel_analytic.log`（**226 / 0**）、
`raw/workspace_check.log`、`raw/spec_readback.log`、`raw/detail_view_counts.log`、`raw/mutation_stepped_*.log`。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点（`not_covered` = 6）

| # | 项 | 性质 | 现状 / 证据 | 路由 |
|---|---|---|---|---|
| 1 | **画法选项未接入 `DrawingSpec` / CLI / MCP**：阶梯剖、局部放大、半剖、装配交替剖面线、中心线与螺纹线目前是**内核公开 API + 独立 DXF 导出**，没有出现在 `export drawing_dxf/svg` 的默认产物里 | 写域限制（不是能力缺口） | `aether-app` 的两个出图路由（`/api/export/drawing_dxf`、`/api/export/drawing_svg`）与 `aether-mcp` 的 drawing 工具都只调 `export_drawing_dxf`（默认 options），其 `ComposedDrawing` 只画 视图/尺寸/标题栏/**单平面**剖视。实测：对 `stepped_section_view`、`detail_view`、`assembly_section_hatch`、`center_marks`、`simplified_thread`、`half_section_view` 逐个 `grep` `crates/aether-app` + `crates/aether-mcp` → **0 处命中**（唯一的 `*_with_options` 命中是无关的 `import_dxf_profile_with_options`） | **WP-21.3**（Lead 2026-12-13 裁决：不授权本 WP 改 `DrawingSpec`）。交接说明见 **§5.1** |
| 2 | **SVG 无法精确表达有理/高阶样条** | 格式限制（已在文件里披露） | 非有理且度数 ≤ 3 → 精确 `C`/`Q` 链；其余写 64 点轨迹并带 `data-aether-exact="trace"` + 注释说明；同一条边在 DXF 里是精确 `SPLINE` | 无（记录在案）；若将来要 SVG 精确，需要做有理圆锥曲线的 `A` 命令特化 |
| 3 | **局部放大对"样条穿过放大圆"显式拒绝** | 未实现（诚实拒绝） | 精确子曲线需要节点重参数化；已在 `detail_view` 里点名 `B-spline … knot reparameterisation` | 下一轮若需要，单开小包（Boehm 反插入） |
| 4 | **阶梯剖各段不跨条带合并环** | 设计取舍 | 每段独立切、独立裁、独立打剖面线；相邻条带边界处两段各画自己的边（与制图习惯一致，但**不是**布尔并集） | 记录在案；若需严格并集，路由 WP-18.3 的精确布尔 |
| 5 | **`HlrCurve2D` 新增变体的下游穷尽匹配** | 兼容性提示 | 全仓 `cargo check --workspace --all-targets` 通过 ⇒ 目前没有穷尽的 `match` 被打断；将来外部 crate 若穷尽匹配需补 `Spline` 分支 | 无（记录在案） |
| 6 | **退化零面积环未显式剔除**（独立审查 B6，可选） | 边界情形 | `stepped_section_view` / `detail_view` 的环过滤只要求 `len >= 3` 个点，**没有**按面积剔除退化环（三点共线即面积 0）。本 WP 的全部夹具实测都不产生这种环（两段面积精确 600 / 900，局部放大 2 段弧各 36.336058°），但两体恰好相切或点在裁剪边界上时可能冒出一个 0 面积环并把 bbox 撑大 | 记录在案；若 WP-21.3 接线时遇到，加一层 `\|area\| < 1e-12` 剔除（并保持点数上限不变），不需要改任何公开签名 |

**需要 Lead 决策：无。** 唯一一条（§5 #1）已裁决——**不授权**给 `DrawingSpec` 加字段，交 **WP-21.3** 接产品通道；
本 WP 维持"**内核 API 可用 / 产品未接线**"状态。理由（Lead 原话要点）：① 产品通道（`routes/drawing.rs`、
`cli/delivery.rs`、`cli/ui/drawing.rs`、`export drawing_pdf`）本来就归 WP-21.3；② `aether-app`/`aether-mcp` 的
`DrawingSpec{…}` 是共享面，本波另有两路代理在跑，现在动它只制造合并面；③ "库级可用 / 产品未接线"是
`CAPABILITY_SCOPE` 已认可的状态区分，如实标注即不构成谎言。

### 5.2 两条已核实的既有状态（**不必修，勿误判为本次引入**；不计入 `not_covered`）

1. **测试运行会往 `raw/` 写 `*.dxf` 与一份计数日志**：`wp_21_1_drawing` / `wp_21_1_views` 会把导出的
   `raw/wp_21_1_drawing.dxf`、`raw/wp_21_1_detail.dxf`（以及 `raw/detail_view_five_curve_fixture.log`）落到这里。
   这是**有意的证据落盘**——独立审查 B1/B2 正是靠「用自己的解析器读真实文件」抓到问题的，所以导出物必须能被
   人读、能被人复算。写出内容是确定性的（同样的模型 ⇒ 同样的字节），重跑测试不产生差异，`git status` 保持干净。
2. **R2000 的 `100 AcDb…` 子类标记从基线起就缺**：`write_dxf_preamble` 写的是本模块自有的 DXF 子集——
   没有 group `100`（`AcDbEntity` / `AcDbSpline` …），也没有 `5` 句柄与 `330` owner 引用。这是**既有状态**，
   不是本 WP 引入的；补全它们属于 DXF 完整化（另一条包），本 WP 不动。

### 5.1 §5 #1 交接说明（WP-21.3 可直接照此接手）

#### A. 五个画法的公开 API（均为 `aether_kernel::hlr_drafting` 的 `pub` 项，签名照抄）

| 画法 | 几何 API | 或独立 DXF 交付物 |
|---|---|---|
| **阶梯剖** | `AnalyticalHlrEngine::stepped_section_view(solid: &BRepSolid, spec: &SteppedSectionSpec) -> Result<SteppedSection2D, String>` | `export_stepped_section_dxf(solid: &BRepSolid, spec: &SteppedSectionSpec, spacing_mm: f64) -> Result<String, String>` |
| **局部放大** | `AnalyticalHlrEngine::detail_view(projection: &HlrViewProjection, spec: &DetailViewSpec) -> Result<DetailView2D, String>` | `export_detail_view_dxf(projection: &HlrViewProjection, spec: &DetailViewSpec) -> Result<String, String>` |
| **半剖** | `AnalyticalHlrEngine::half_section_view(solid: &BRepSolid, plane: SectionPlane, side: HalfSectionSide) -> SectionView2D`（无 `Result`：没有拒绝分支） | 无（只有几何；由 WP-21.3 组进页面） |
| **装配交替剖面线** | `assembly_section_hatch(parts: &[AssemblySectionPart<'_>], plane: SectionPlane, spacing_mm: f64, base_angle_rad: f64) -> Result<Vec<AssemblyHatchRegion>, String>`；辅助 `assembly_hatch_angle(index: usize, base_angle_rad: f64) -> f64` | `export_assembly_section_dxf(parts: &[AssemblySectionPart<'_>], plane: SectionPlane, spacing_mm: f64) -> Result<String, String>` |
| **中心线 + 简化螺纹线** | `center_marks(curves: &[HlrCurve2D], overshoot: f64) -> Vec<(Point2<f64>, Point2<f64>)>`；`simplified_thread_lines(spec: &SimplifiedThreadSpec, basis: &ViewBasis) -> Result<Vec<(Point2<f64>, Point2<f64>)>, String>`；`simplified_thread_end_view(spec: &SimplifiedThreadSpec, basis: &ViewBasis) -> Result<HlrCurve2D, String>` | `export_annotation_dxf(projection: &HlrViewProjection, threads: &[SimplifiedThreadSpec]) -> Result<String, String>` |

参数结构与常量（照抄，可直接构造）：

```rust
pub enum SteppedDirection { U, V }
pub struct SteppedSectionStep { pub from_mm: f64, pub to_mm: f64, pub offset_mm: f64 }
pub struct SteppedSectionSpec { pub axis: usize, pub along: SteppedDirection, pub steps: Vec<SteppedSectionStep> }
pub struct SteppedSectionRegion { pub offset_mm: f64, pub from_mm: f64, pub to_mm: f64,
                                 pub loops: Vec<Vec<Point2<f64>>>, pub open_segments: Vec<(Point2<f64>, Point2<f64>)> }
pub struct SteppedSection2D { pub axis: usize, pub along: SteppedDirection, pub basis: ViewBasis,
                              pub regions: Vec<SteppedSectionRegion>, pub cut_polyline: Vec<Point2<f64>>,
                              pub bbox_min: Point2<f64>, pub bbox_max: Point2<f64> }

pub struct DetailViewSpec { pub parent: OrthoProjectionView, pub center: Point2<f64>,
                            pub radius_mm: f64, pub scale: f64, pub label: String }
pub struct DetailView2D { pub label: String, pub parent: OrthoProjectionView, pub center_parent: Point2<f64>,
                          pub radius_parent_mm: f64, pub scale: f64, pub segments: Vec<HlrSegment2D>,
                          pub curves: Vec<HlrCurve2D>, pub boundary_radius_mm: f64,
                          pub bbox_min: Point2<f64>, pub bbox_max: Point2<f64> }
impl DetailView2D { pub fn to_sheet(&self, origin: Point2<f64>, p: Point2<f64>) -> Point2<f64> }

pub enum HalfSectionSide { PositiveU, NegativeU }

pub struct AssemblySectionPart<'a> { pub name: &'a str, pub solid: &'a BRepSolid }   // ::new(name, solid)
pub struct AssemblyHatchRegion { pub part: String, pub angle_rad: f64, pub loops: Vec<Vec<Point2<f64>>>,
                                 pub hatch: Vec<(Point2<f64>, Point2<f64>)>, pub area_mm2: f64 }
pub const ADJACENT_HATCH_ANGLE_STEP_RAD: f64 = std::f64::consts::FRAC_PI_4;

pub struct SimplifiedThreadSpec { pub origin: [f64; 3], pub axis: [f64; 3], pub major_radius_mm: f64,
                                  pub length_mm: f64, pub external: bool }
impl SimplifiedThreadSpec { pub fn new(origin: [f64; 3], axis: [f64; 3], major_radius_mm: f64,
                                       length_mm: f64, external: bool) -> Result<Self, String> }
pub const SIMPLIFIED_THREAD_MINOR_DIAMETER_RATIO: f64 = 0.85;
```

投影角**已经接线**（可直接用，不需要等 `DrawingSpec` 改造）：

```rust
pub enum ProjectionAngle { FirstAngle, ThirdAngle }        // Default = ThirdAngle
pub struct DrawingLayoutOptions { pub projection: ProjectionAngle, pub include_iso: Option<bool> }  // Default = 三角 + 跟随 spec
impl AnalyticalHlrEngine {
    pub fn export_drawing_dxf_with_options(solid: &BRepSolid, seeds: &[DimensionSeed],
                                           spec: &DrawingSpec, options: &DrawingLayoutOptions) -> DrawingExport;
    pub fn export_drawing_svg_with_options(/* 同上 */) -> DrawingExport;
    pub fn three_view_layout_in_projection(solid: &BRepSolid, angle: ProjectionAngle, include_iso: bool) -> ThreeViewLayout;
    pub fn layout_views_in_projection(views: Vec<HlrViewProjection>, section_size_mm: Option<(f64, f64)>,
                                      angle: ProjectionAngle) -> ThreeViewLayout;
}
```

#### B. 它们当前**唯一**的调用路径

1. **产品通道（不经过任何新画法）**：`aether-app` 的 `POST /api/export/drawing_dxf|svg` → `server.rs::active_drawing_solid`
   → `AnalyticalHlrEngine::export_drawing_dxf`（= `…_with_options(&DrawingLayoutOptions::default())`）→
   `ComposedDrawing::compose` → 视图 / 尺寸 / 标题栏 / **单平面**剖视。`DrawingLayoutOptions.projection` 在这条路上
   **已经生效**，但 CLI/HTTP 目前没有参数能把它传进来（`DrawingSpec` 里也没有字段）。
2. **五个新画法**：只有两条路——① 上面 A 表右侧的四个**独立 DXF 入口**（各自返回整份 DXF 文本，自带 preamble、
   图层、标签，不含视图/尺寸/标题栏）；② 直接调 A 表左侧的**几何函数**，拿结构体自己排版。
   `crates/aether-app` / `crates/aether-mcp` 里对这五者的调用点数为 **0**（见 §5 #1 的 grep）。
3. 因此"库级可用 / 产品未接线"是**可核验的事实**，不是措辞：内核有几何 + 交付物，产品按钮还没有。

#### C. `DrawingSpec` 需要新增的字段（名字 / 类型 / 默认值建议）

```rust
pub struct DrawingSpec {
    // 既有 10 个字段一个都不动
    pub projection: ProjectionAngle,                  // default: ThirdAngle（= 既有行为）
    pub stepped_section: Option<SteppedSectionSpec>,  // default: None（= 既有单平面剖视）
    pub detail_views: Vec<DetailViewSpec>,            // default: Vec::new()
    pub assembly_parts: Vec<String>,                  // default: Vec::new()（空 = 单件，不交替剖面线）
    pub threads: Vec<SimplifiedThreadSpec>,           // default: Vec::new()（空 = 不画螺纹线）
    pub center_marks: Option<f64>,                    // default: None（None = 不画；Some(0.08) = 超程 8 %）
}
```

**必须同步改的完整字面量（3 处）**，其余都是 `..Default::default()`、加字段不受影响：

| 位置 | 说明 |
|---|---|
| `crates/aether-app/src/server.rs:1041`（`resolve_drawing_request`） | 10 个字段全写，末尾补 `..DrawingSpec::default()` 或逐项补默认值 |
| `crates/aether-app/src/fsec_battery.rs:4686` | 同上 |
| `crates/aether-kernel/tests/wp_d4_drawing.rs:141`（`drawing_spec()`） | 同上（内核 tests 写域） |

**不受影响**（已用 `..Default::default()`）：`crates/aether-mcp/src/tools.rs:4436`、
`crates/aether-kernel/tests/wp_i2_tolerance_pmi.rs:154`、`crates/aether-kernel/src/hlr_drafting.rs` 的内联用例、
以及本 WP 的 `wp_21_1_drawing.rs` / `wp_21_1_views.rs`。若不想动 `DrawingSpec`，等价做法是把
`stepped/detail/annotations` 也塞进 `DrawingLayoutOptions`（它已经是 `Copy` 的、只增不改），代价是 CLI 多一个参数结构。

文档面同步：`docs/CLI.md` 的 `export` 行 + `docs/cli_parity.json` 各 1–2 行（`usage_strings_match_the_binary_verbatim_once_each`
要求帮助文本与文档逐字一致）。

#### D. 接进 CLI 后应产出的机器可判断言（建议直接抄成用例）

1. **阶梯剖通道一致性（跨通道不漂移）**：`export drawing_dxf` 带
   `stepped_section = Some(SteppedSectionSpec { axis: 2, along: SteppedDirection::U,
   steps: [(0.0, 30.0, 15.0), (30.0, 60.0, 5.0)] })` 时，DXF 必须满足：
   - `STEP 1 PLANE = 15.000` / `STEP 2 PLANE = 5.000` 两条标签各 1 条，`SECTION_HATCH` 分成两组；
   - 两组剖面线**各自**落在 `0..30` 与 `30..60` 条带内（端点坐标判定）；
   - 两组环的鞋带面积**分别为 600.000000 与 900.000000 mm²**（1e-9，且**必须不相等**）——与"单平面 Z=15
     只有 600 / Z=5 有 1680"形成反证，证明是两个不同平面而不是同一平面算两遍；同时断言每段与
     `section_view_2d(Z=15)` / `(Z=5)` 裁到自己条带后**逐点**一致，任何"同一平面算两遍"都会让其中一条变红；
   - 实体多重集与 `export_stepped_section_dxf(solid, &spec, 4.0)` 的**相同**（CLI 通道不得另写一套排版）。
2. **局部放大 + 装配交替角度**：`detail_views = [DetailViewSpec { center: (11.5, 5.0), radius_mm: 2.0,
   scale: 2.0, label: "DETAIL B" }]` 时，DXF 必须有 `40 = 4.000000` 的边界 `CIRCLE` 与 `SCALE 2.00:1` 文本，
   且**所有**曲线/线段端点满足 `|p − 图心| ≤ 4.0 + 1e-9`（裁剪真的发生，不是 bbox 裁）；
   `assembly_parts = ["A", "B"]` 时，从 `SECTION_HATCH` 线段端点 `atan2` 反算的角度集合恰为 `{45°, 90°}`（1e-9），
   两件面积各 400.000000 mm²。
3. **回归护栏（必须与上面两条同时成立）**：新字段全为默认值时，`export drawing_dxf` / `export drawing_svg`
   的输出与合并进来的 `f5a5223` **逐字节相同**。`DrawingLayoutOptions::default()` 与 `spec.include_iso`
   的关系保证这一点，接 CLI 时不要顺带改默认值。

---

### 附：本报告引用的原始日志

`raw/{proven_red_stage1,proven_red_stage2_views,destructive_probe_d3,gate_fmt,gate_clippy_default,gate_clippy_no_default,gate_test_kernel_default,gate_test_kernel_analytic,workspace_check,workspace_check_analytic,baseline_build,spec_readback,detail_view_counts,mutation_stepped_all_first_plane,mutation_stepped_all_last_plane}.log`、
`raw/{wp_21_1_drawing.dxf,wp_21_1_detail.dxf}`（测试写出的导出文件）、`raw/spec_readback.py`（规范语义独立解析器）、
`raw/destructive_probes.json`、`proven_red.json`。
