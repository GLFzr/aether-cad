# WP-21.2 报告 — TNP 尺寸关联、GD&T 符号库与 GB/ISO/ANSI 图框/BOM

> 分支 `task/wp-21-2`（worktree `G:/newcad/.worktrees/wp-21-2`，基线 `master @ d31ecfe`，实现提交 **`75a96c3`**）
> ｜私有 target `G:/newcad/target/wt/wp-21-2`｜`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
> ｜`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）｜命令输出先落文件再读（无 `tee`）。
>
> **诚实三数：`fixed` = 8，`resolved` = 12，`not_covered` = 8**（§4.0 / §4.3 / §5）。
>
> **两条判据全绿**：`drawing_dimensions_rebind_by_tnp_not_scalar_collision`（3 条用例）与
> `gdt_roughness_title_block_and_bom_in_dxf_svg`（1 条用例），外加同文件的 6 条能力/诚实性用例。
>
> **本包的核心不是"加字段"，而是把"值相同"从"同一个面"里拆出去**：`DimensionSeed` 现在按
> `PersistentId` 解析，解析不到就**报丢**，绝不回落到值匹配；没有声明 TNP 的旧路径里，一个种子若同时命中
> "特征（直径/半径）"和"包围盒（板厚/长度）"，也**拒绝绑定并点名**（这正是"⌀40 孔被画成 40 板厚"的老 bug）。

---

## 1. 做了什么（对应派单 §4(a)–(f)）

### (a) Proven-Red 先行 —— 一段行为红 + 三段能力红，都在基线源码上

| 阶段 | 方式 | 命令 | 退出码 | 逐字证据 |
|---|---|---|---|---|
| 1 | **行为红** | `cargo test -p aether-kernel --test wp_21_2_value_collision` | **101** | `a seed whose value collides across two different kinds of quantity must not bind: got [("hole_d", Vertical, 40.0)]` |
| 2 | 能力红 | `… --test wp_21_2_tnp_dimensions` | **101** | **30** 条 `E0599/E0609/E0432`（`with_kind`、`persistent_id`、`lost_targets`、`stale_dimensions`、`topology_bound`…） |
| 3 | 能力红 | `… --test wp_21_2_drawing_symbols` | **101** | **11** 条（`SheetFormat`/`BomItem`/`GdtFeatureControlFrame`/`export_drawing_dxf_with_extras`… 全部不存在） |
| 4 | 能力红 | `cargo test -p aether-lang --test wp_21_2_tolerance_symbols` | **101** | 3 条（`drafting_symbols_from_module`、`DraftingSymbols`、`GeometricCharacteristic` 不存在） |

机器可读：`proven_red.json`（基线 sha、实现 sha、命令、退出码、逐字输出）。
恢复方式：`git checkout d31ecfe -- crates/aether-kernel/src/hlr_drafting.rs crates/aether-lang/src/tolerance.rs`
（测试文件留在树里），跑完再 `git checkout HEAD -- …` 还原；探针补丁零残留（`grep AETHER_WP212` = 0）。

### (b) `DimensionSeed` 绑定 `PersistentId` —— 按名字重绑，不按数值

新增（`aether-kernel::hlr_drafting`）：

```rust
pub enum DimensionMeasure { Diameter, Radius, ExtentAlong { axis: usize }, EdgeLength }
pub struct DimensionTarget { face: Option<PersistentId>, edge: Option<PersistentId>, measure: DimensionMeasure }
pub struct DimensionSeed { …, kind: Option<DrawingDimensionKind>, target: Option<DimensionTarget> }
// 构造：DimensionSeed::parameter("bore_d", 16.0).with_kind(Diameter).at_face(id, DimensionMeasure::Diameter)?
pub enum DimensionBinding { Topology, Value }
pub struct LostDimensionTarget { label, persistent_id, reason }
// DimensionMatchReport += ambiguous_seeds / lost_targets / stale_dimensions
```

匹配语义（`match_dimension_seeds`）：

1. **有 target** → `SolidPersistentIds::resolve_face/edge(id)` 在**重建后的实体**上解析，然后**在该实体上重新测量**
   （圆柱面取 `2r`/`r`，平面面取自身 bbox 沿世界轴的长度，边取 `length_mm`）。**解析失败 = 报丢**，绝不回落到值匹配；
   重测值与模型值不一致 > 1e-6 时进 `stale_dimensions`（几何是真值，模型值过期要**说出来**而不是藏起来）。
2. **无 target** → 沿用 1e-6 值匹配，但多一条闸门：若同一个值同时命中**特征类**（`Diameter`/`Radius`）和
   **包围盒类**（`Horizontal`/`Vertical`）而调用方没有声明 `kind`，则**拒绝**进 `ambiguous_seeds` + `unmatched_seeds`。
   没有这一条，"⌀40 孔 → 40 板厚"就是静默的假关联。

### (c) 自动防重叠布局

`PlacedDimension` 增加 `text_shift`；`dimension_graphic` / `dimension_text_position` / `render_dimension` 三处共用它，
`resolve_dimension_text_overlaps` 按**固定 ± 阶梯（0, ±4, …, ±56 mm）**逐个把文字推到第一个"无冲突"位置，冲突定义为：

* 与任何**其它尺寸文字框**相交；
* 出**图框**；
* 压在**标题栏 / BOM 表**矩形上（`keep_clear`）。

文字框按**声明式度量**计算：cap height 3.0 mm、字距 `0.75 × 高度`（`TEXT_ADVANCE_RATIO`，ISO 3098 常用 0.7–0.8），
`%%c/%%p/%%d` 计 1 个字形。布局另留 **1.0 mm 净空**，所以任何更窄的读者度量都不可能发现"布局说没有的"重叠。
剩下的冲突数**如实写进** `DrawingExport::dimension_text_overlaps`（交付物必须为 0）。

### (d) 支持线性 / 角度 / 倒角 / 沉孔 / GD&T 特征控制框 / ISO 公差带 / 粗糙度 / 焊接符号

符号库放在 `hlr_drafting`（写图纸的地方；`aether-lang` 依赖 `aether-kernel`，反方向不成立），
`aether-lang/src/tolerance.rs` 做 DSL→符号映射与校验：

| 家族 | 类型 | 渲染（DXF） | 渲染（SVG） |
|---|---|---|---|
| GD&T | `GeometricCharacteristic`（ISO 1101 全 14 种）+ `MaterialCondition`（MMC/LMC/RFS）+ `GdtFeatureControlFrame` | 特征控制框：闭合外框 + 分格线，格内 `FLT` / `0.05` / `A` | 同一几何，格内用 ISO 字形 `⏥` / `⌀` / `Ⓜ` |
| 粗糙度 | `SurfaceRoughness { ra_um, rz_um, material_removal, note }` | ISO 1302 两条 60° 边（长短 2:1），去材料时闭合成三角，文字 `Ra 1.6` | 同 |
| 焊接 | `WeldType`（ISO 2553 8 种）+ `WeldingSymbol { size, length, pitch, all_around, field_weld, tail }` | 基准线 + 箭头 + 焊接符号（角焊缝=等腰直角三角）+ 尺寸/长度/间距文字 | 同 |
| ISO 公差带 | `IsoToleranceBand { letter, grade, nominal_mm }`（H/h/JS/js/G/g/F/f/K/k/N/n/P/p，IT5–IT11） | 文字 `24 H7 (+0.021/0)` | 同 |
| 倒角 | `ChamferCallout { size_mm, angle_deg }` | 引线 + `C2` / `2 x 30` | `C2` / `2 x 30°` |
| 沉孔 | `CounterboreCallout { diameter, depth, through }` | 引线 + `%%c16 DOWN 8 THRU %%c9` | `⌀16 ↧8 THRU ⌀9` |
| 角度 | `AngularCallout { degrees, ray_a_deg, ray_b_deg, arc_radius_mm }` | 两条射线 + **原生 `ARC`**（`50/51`=度）+ `45 deg` | 同一条 `A` 命令 + `45°` |

ISO 286 **是查表，不是插值**：13 个尺寸段 × IT5–IT11 的 `IT` 表 + f/g/k/n/p 的基本偏差表，孔按 ISO 286-1
的镜像规则导出（`A..H` 取 `EI = -es`，`K..ZC` 取 `ES = -ei`，`js/JS` 为 ±IT/2）；表外的一切（`24 Z9`、`600 H7`、
`24 H14`）都是**点名 `Err`**。

### (e) A0–A4 GB/ISO/ANSI 图框 + 装配 BOM 明细表

* `SheetSize`（A0 1189×841 / A1 841×594 / A2 594×420 / A3 420×297 / A4 210×297 纵向）
  × `SheetStandard`（GB/T 14689、ISO 5457、ASME Y14.1）。
* 边距：GB/ISO 左 20 mm（A0/A1 25 mm）、其余 10 mm；ANSI 左 19.05 mm（0.75 in）、其余 12.7 mm（0.5 in）。
* **图框现在真的画出来了**：`FRAME` 层的 4 条 `LINE`（此前 `to_dxf` 一条都不写，图层却已声明）。
* 标题栏打印标准号 + 图幅（`ASME Y14.1 A2`）+ 与布局**实际一致**的投影符号（`UNITS: mm / THIRD ANGLE`）。
* `AssemblyBom` / `BomItem`：位置号唯一、件名非空、数量 ≥ 1；表在标题栏**正上方**向上生长（GB/T 10609.2 的读法），
  列宽 `ITEM 12 / PART NAME 70 / QTY 14 / MATERIAL 50 / NOTE 34`（随标题栏宽度伸缩）。
  **空 BOM 不画表**（空表等于宣称装配没有零件），**装不下就 `Err`** 并提示换大图幅。

### (f) 诚实性

* `AnnotationContent::Unsupported { kind }` → `Err("annotation kind `X` is not implemented … refusing to draw an approximate symbol in its place")`。
* 每个家族先校验再画：GD&T 区间必须有限正数、基准字母合法、形位公差不得带基准、定向/定位/跳动**必须**带基准；
  Ra 必须有限正、Rz 同；焊缝尺寸/长度/间距有限正、有间距必须有长度且 `pitch >= length`；倒角 0<角度<90；
  沉孔通孔必须小于沉孔；角度值与两条射线**必须一致**（否则 `Err "rays span"`）。
* ISO 286 表外 → `Err` 点名；`GeometricCharacteristic::from_code("WAVINESS")` → `Err` 点名。

---

## 2. 完成判据自检

> **精度口径**：内存断言 1e-9；**导出文件**是 `{:.6}` 定点（6 位小数），因此**从文件坐标反算**的角度/长度
> 只能取 **1e-4 deg / 1e-5 mm**（实测：60° 读回 `59.999994°`，误差 6e-6；见 `raw/measure.log`）。

### 2.1 判据 1 —— `drawing_dimensions_rebind_by_tnp_not_scalar_collision`

夹具：`120 × 90 × 40` 板 + **两个完全相同的 ⌀16 通孔**（左 x=30、右 x=90）。两个尺寸的**数值都是 16**，
只按值匹配无法区分。重建：**只把左孔改成 ⌀20**。实测（`raw/wp_21_2_rebind.log`，由用例自己写出）：

| 轮次 | 尺寸 | 绑定 | PersistentId | 锚点 x | 重测值 | 模型值 | 残差 |
|---|---|---|---|---|---|---|---|
| A | `bore_left` | **TNP** | `537421e8ad0e7212` | **30.000000** | 16.000000 | 16 | 0 |
| A | `bore_right` | **TNP** | `1400ff4df8e0798d` | **90.000000** | 16.000000 | 16 | 0 |
| B（模型值仍 16/16） | `bore_left` | **TNP** | 同 A | **30.000000** | **20.000000** | 16 | **4.000000** |
| B（模型值仍 16/16） | `bore_right` | **TNP** | 同 A | **90.000000** | **16.000000** | 16 | **0** |
| B（重读模型 20/16） | `bore_left` | TNP | 同 A | 30.000000 | 20.000000 | 20 | 0 |
| B（重读模型 20/16） | `bore_right` | TNP | 同 A | 90.000000 | 16.000000 | 16 | 0 |

* **"编辑其一，另一个不得跟着变"**：右尺寸在三轮里 `anchor_x = 90.000000`、`measured = 16.000000`、残差 0
  **逐字不变**；只有左尺寸从 16 变成 20，且**仍在 x=30 的那个面上**。`stale_dimensions` 只含 `bore_left`。
* **名字活过了参数编辑**：左孔的 `PersistentId` 在 A、B 两件上是同一个（`537421e8ad0e7212`），`resolve_face`
  解回的面的质心 x 仍是 30（用例断言）。
* **平面面也认名字**：`ExtentAlong{axis:0}` 绑在 +Z 面上，板长 120 → 150 后同一 id 重测出 **150**、残差 30 进
  `stale_dimensions`（`raw/test_tnp2.log`）。
* **丢名字就报丢，不改嫁**：删掉左孔后**两个**名字都消失（WP-18.3 把签名**人口数**哈希进了 id：两个孔壁 ↔ 一个孔壁
  不是同一类），`lost_targets` = 2 条、`dimensions` = **0**；而同一次重建上**只按值**匹配能拿到 1 条 —— 用例把这条
  "值匹配可用"的对照也断言了（`raw/wp_21_2_lost.log`）：
  `value-only control dims=1`（而且这条被值匹配绑上的 dimension 标签是 `bore_left`，实际落在右孔上 —— 就是假关联本身）。
* **反证（destructive probe D1）**：把 target 丢弃改成纯值匹配 → 同一用例 **exit 101**：
  `both must be bound by topology (left: 0, right: 2)`、`both names must be reported lost, got []`
  （`raw/probe_d1_value_only.log`）。**只按值匹配的实现必然红**，这条是实测，不是推断。

### 2.2 判据 2 —— `gdt_roughness_title_block_and_bom_in_dxf_svg`

`A2 / ASME Y14.1` 图幅，4 条尺寸 + 1 个 GD&T 形位公差框（平面度 0.05）+ 1 个粗糙度（Ra 1.6，去材料，注 MILLED）
+ 1 个 ISO 286 带（24 H7）+ 3 行 BOM。全部数字来自**重新解析导出文件**（`raw/measure_wp_21_2.py` 与
`raw/measure.log`，与 Rust 写端零共享代码）：

| 项 | 文件实测 |
|---|---|
| 实体普查 | `LINE 325 / TEXT 44 / DIMENSION 4 / CIRCLE 1 / BLOCK 4`；分层 `FRAME 4 / TITLE_BLOCK 17 / BOM 30 / GD_T 7 / SURFACE_FINISH 5 / ANNOTATIONS 2 / DIMENSIONS 4 / SECTION_* 132 / VIEW 149` |
| 图框 | 4 条 `LINE`，bbox **(19.050, 12.700) .. (581.300, 407.300)** = A2 594×420 − ASME 边距 |
| 标题栏 | 9 条 `TEXT`，含 `ASME Y14.1 A2`（h=2.4）、`UNITS: mm / THIRD ANGLE`、`SCALE: 1:1` |
| BOM | 12 条 `LINE`，bbox **(403.500, 52.700) .. (581.300, 84.700)**，高 **32.000** = 4 行 × 8 mm，底边 **= 标题栏顶边 52.700**；5 个表头 + 13 个单元格文字（`HOUSING` / `COVER PLATE` / `M6x20 HEX BOLT` / `8` …）各出现 1 次 |
| GD&T 框 | 5 条 `LINE`（4 边 + 1 分格），bbox (40.000,120.000)..(59.600,126.000)，高 **6.000**，格内 `FLT` / `0.05` |
| 粗糙度 | `SURFACE_FINISH` 3 条线段（去材料闭合三角），顶点 **(40.000,100.000)**，两笔 **2.500000 / 5.000000 mm**、夹角 **59.999994°**、长短比 **2.000000**；文字 `Ra 1.6` / `MILLED` |
| ISO 286 带 | `24 H7 (+0.021/0)`（IT7@24 = 21 µm，H 的 EI = 0，查表所得） |
| 尺寸文字 | 4 条，**两两重叠对数 = 0**，全部在图框内、均不在标题栏/BOM 上 |
| `DIMENSION` 实体 | 4 条，`42`（actual measurement）= **120 / 90 / 40 / 16** |
| SVG | 25735 B，`viewBox="0 0 594 420"`，含 `ASME Y14.1 A2` / `Ra 1.6` / `24 H7 (+0.021/0)` / `HOUSING` / 平面度字形 **`⏥`**（ASCII 码 `FLT` 不出现 —— DXF 走 ASCII、SVG 走字形，两条通道各自完整） |

### 2.3 其它实测项

| # | 项 | 实测 |
|---|---|---|
| 1 | **防重叠**（判据 2 内 + 独立读数） | 交付文件里 4 条尺寸文字**重叠对数 0**、出框 0、压表 0；`DrawingExport::dimension_text_overlaps = 0` |
| 2 | 防重叠 checker 非空转（探针 D2） | 强制全部文字同点 + 关闭防重叠 → **exit 101**，`the anti-overlap pass must leave no conflicting dimension text (left: 2, right: 0)`（`raw/probe_d2_overlap_red.log`） |
| 3 | 角度尺寸是真圆弧 | 原生 `ARC`：圆心 (120,200)、半径 **12.000000**、`50=0 / 51=45` ⇒ 扫角 **45.000000°**；两条射线从同一顶点出发、夹角 45° |
| 4 | 倒角 / 沉孔 | `C2`、`%%c16 DOWN 8 THRU %%c9`（引线 + 文字，不画假符号） |
| 5 | 焊接符号 | 基准线 + 箭头 + **闭合三角形**：三内角含 **90.000000°**，三边 **5.000000 / 5.000000 / 7.071068**（=5√2）；文字 `FILLET 3-20` |
| 6 | 15 张图幅 | A0–A4 × GB/ISO/ANSI **15/15**：4 条 FRAME 线 = 边距推导矩形（见 `raw/wp_21_2_frames.log`），标题栏在图框内，**所有可见轮廓端点都在图框内**（比例搜索真的装得下：A4 自动降到 1:5、A3 1:2、A2 及以上 1:1） |
| 7 | 诚实拒绝 | 未知注解类型点名 `Err`（含"拒绝画近似符号"）；`WAVINESS` 点名；BOM 数量 0 / 位置号重复 / 40 行装不下 A3 → 各自点名 `Err`；`ChamferCallout(2,90)` → `not a chamfer`；`AngularCallout(30°, 0→45)` → `rays span` |
| 8 | 两构建门禁 | `cargo fmt --all -- --check` **0**；`clippy -p aether-kernel --all-targets -D warnings` **0**；`--no-default-features` **0**；`clippy -p aether-lang` **0**；`cargo test -p aether-kernel` **241 passed / 0 failed**；`--no-default-features` **241 / 0**；`cargo test -p aether-lang` **126 / 0** |

**新增测试 17 条**（kernel 9 + lang 8）：`wp_21_2_tnp_dimensions`（3）、`wp_21_2_drawing_symbols`（4）、
`wp_21_2_value_collision`（2）、`wp_21_2_tolerance_symbols`（3）、`tolerance.rs` 内联（5）。

---

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

固定基线 **`d31ecfe`**；实现 **`75a96c3`**。

| 阶段 | 用例 | 退出码 | 输出摘要（逐字） |
|---|---|---|---|
| 1（行为红） | `value_collision_between_a_bore_and_the_plate_thickness_is_refused` | 101 | `a seed whose value collides across two different kinds of quantity must not bind: got [("hole_d", Vertical, 40.0)]` |
| 2（能力红） | `wp_21_2_tnp_dimensions` 整目标 | 101 | 30 条：`E0432 unresolved imports DimensionBinding/DimensionMeasure`、`E0599 no method with_kind`、`E0609 no field lost_targets/stale_dimensions/persistent_id`、`E0599 no method topology_bound` |
| 3（能力红） | `wp_21_2_drawing_symbols` 整目标 | 101 | 11 条：`E0432` 17 个符号（`SheetFormat`/`AssemblyBom`/`GdtFeatureControlFrame`…）、`E0560 DrawingLayoutOptions has no field sheet`、`E0599 export_drawing_dxf_with_extras` |
| 4（能力红） | `wp_21_2_tolerance_symbols` 整目标 | 101 | 3 条：`drafting_symbols_from_module` / `DraftingSymbols` / `GeometricCharacteristic` 不存在 |

**破坏性验证（2 组，先红后绿，补丁已还原、零残留）** —— `proven_red.json` 的 `destructive_probes`：

| 组 | 改坏什么 | 结果 |
|---|---|---|
| D1 | 把每个种子的 target 清空（退回纯值匹配） | `wp_21_2_tnp_dimensions` **101**：`0 of 2 bound by topology`、`lost targets got []`、面目标 `dims 0` |
| D2 | 强制所有尺寸文字同点 + 关闭防重叠 pass | `wp_21_2_drawing_symbols` **101**：冲突数 `2 > 0` |

---

## 4. 影响面（改动文件 / 既有测试 / 契约）与诚实三数

### 4.0 `fixed`（8 条既有缺陷）

| # | 缺陷 | 证据 |
|---|---|---|
| 1 | **值碰撞静默假关联**：`match_dimension_seeds` 只按 1e-6 数值取第一个候选，`kind` 由候选决定 ⇒ 一个 `hole_d = 40` 的种子会被画成前视图里的"板厚 40"（`Vertical`），残差 0、无任何提示 | §2.1、阶段 1 逐字 |
| 2 | `DimensionSeed` **没有任何拓扑入口**：只能按值重新找，参数编辑后可能错绑到别的特征或静默丢失 | §2.1（TNP 三轮 + 丢名字用例） |
| 3 | **DXF 里根本没有图框**：`FRAME` 图层在 TABLES 里声明了，但 `to_dxf` 一条 `FRAME` 实体都没写（只有 SVG 画了一个 rect） | §2.2：现在 4 条 `FRAME` LINE = 边距矩形 |
| 4 | 图幅 **写死 A3**：布局、SVG `viewBox`、标题栏全部用 `A3_WIDTH_MM/A3_HEIGHT_MM` 常量，A0/A1/A2/A4 与 GB/ISO/ANSI 边距都无从表达 | §2.3 #6：15/15 组合 |
| 5 | **没有 BOM 通道**：装配图无法列零件 | §2.2 BOM 行 |
| 6 | **没有符号通道**：GD&T / 粗糙度 / 焊接 / 倒角 / 沉孔 / 角度 / ISO 286 带全部不存在，一个都不能画 | 阶段 3（17 个符号 `E0432`）+ §2.2/2.3 |
| 7 | `@geometric_tolerance(kind = "任意字符串")` 会被原样写进 AP242 `GEOMETRIC_TOLERANCE`（WP-I2 审查 B3 ①）⇒ 一个不存在的特征也能进 STEP | `pmi_from_module` 现在先过 ISO 1101 库；`SMOOTHNESS`/`WOBBLE`/`WAVINESS` 点名 `Err`（`tolerance.rs` 内联 + `wp_21_2_tolerance_symbols`） |
| 8 | 尺寸文字**没有防重叠、没有图框/标题栏净空检查**，压字/出框都不会被发现 | §2.3 #1/#2 |

### 4.1 改动文件（4 个代码 + 4 个测试 + 证据目录）

| 文件 | 性质 | 说明 |
|---|---|---|
| `crates/aether-kernel/src/hlr_drafting.rs` | 改 | `SheetSize/SheetStandard/SheetFormat`；`GeometricCharacteristic`/`MaterialCondition`/`GdtFeatureControlFrame`/`SurfaceRoughness`/`WeldType`/`WeldingSymbol`/`IsoToleranceBand`(+ISO 286 表)/`ChamferCallout`/`CounterboreCallout`/`AngularCallout`；`AnnotationContent`/`AnnotationGeometry`/`DraftingAnnotation`；`BomItem`/`AssemblyBom`/`BomTable`；`DimensionMeasure`/`DimensionTarget`/`DimensionBinding`/`LostDimensionTarget`；`match_dimension_seeds` 双路径；`cylinder_quantity` 抽取；`SheetTextBox` + 防重叠 pass；`frame_lines`/`bom_lines`/`bom_texts`/`title_block_*` 改为按图幅；`write_dxf_arc`；`export_drawing_{dxf,svg}_with_extras`；`DrawingLayoutOptions += sheet`（Copy 保持）；`DrawingExport += sheet/bom_rows/annotation_count/dimension_text_overlaps` |
| `crates/aether-lang/src/tolerance.rs` | 改 | `drafting_symbols_from_module` + `DraftingSymbols`；`frame_from_tag`/`roughness_from_tag`/`weld_from_tag`/`band_from_tag`/`bool_arg`/`unitless_number_arg`；`pmi_from_module` 的 `kind` 过 ISO 1101 库；5 条内联用例 |
| `crates/aether-kernel/tests/wp_21_2_{tnp_dimensions,drawing_symbols,value_collision}.rs` | 新增 | 9 条用例 + 证据落盘（`raw/wp_21_2_*.{log,dxf,svg}`） |
| `crates/aether-lang/tests/wp_21_2_tolerance_symbols.rs` | 新增 | 3 条用例（跨 crate 断言值来自 ISO 表/规则） |
| `docs/evidence/waves/WP-21.2/{REPORT.md,proven_red.json,raw/*}` | 新增 | 证据目录（含独立 Python 解析器 `raw/measure_wp_21_2.py` 与输出 `raw/measure.log`） |

**`crates/aether-kernel/tests/wp_21_1_views.rs`（1 行）**：`DrawingLayoutOptions` 新增 `sheet` 字段后，
该文件第 719 行的结构体字面量必须补 `sheet: Default::default()`。**只加字段，断言/容差一行未改**。

**未触碰**：`aether-contracts/**`、`aether-app/**`、`aether-mcp/**`、`Cargo.toml`/`Cargo.lock`、`tools/gate_s/**`、
前端、`persistent_id.rs`/`brep.rs`/`tessellator.rs`、`docs/CLI.md`、`docs/cli_parity.json`。

### 4.2 契约与兼容性

* **`DrawingSpec` 一个字段都没动**（Lead 在 WP-21.1 §5.1 已裁决不授权）。BOM 与符号走**新**类型 `DrawingExtras`
  与**新**入口 `export_drawing_{dxf,svg}_with_extras`（返回 `Result`，是 `(f)` 拒绝语义的落点）。
* 既有入口 `export_drawing_{dxf,svg}[_with_options]` 签名不变，内部委托 `DrawingExtras::default()`（无 BOM、无符号 ⇒
  不可能失败，故保留 `unreachable!` 说明）。
* `DrawingLayoutOptions` 只增了一个 `Copy` 字段 `sheet`（默认 A3+GB），默认行为之外的既有调用点全部走 `::default()`。
* `DimensionSeed` 只增两个 `#[serde(default)]` 字段 ⇒ 旧 JSON 反序列化不变；三个既有构造函数签名不变。
* `DimensionMatchReport` 只增 3 个 `#[serde(default)]` 字段；`MatchedDimension` 只增 3 个 `#[serde(default)]` 字段。
* **既有断言零放宽**：`git diff` 未改任何容差/期望值；`#[ignore]` 全仓仍为空；改动的既有测试只有 4.1 那一行字段补全。
* **默认输出变了，而且是有意的**：图框真的画出来了（4 条 `FRAME` 线）、A3/GB 左边距 10 → 20 mm（GB/T 14689 装订边）。
  因此 `docs/evidence/waves/WP-21.1/raw/{wp_21_1_drawing,wp_21_1_detail}.dxf` 这两个**测试副产品**会被重写成新字节 ——
  见 §5 #6（本包不提交它们的改动：那个目录不在写域内）。

### 4.3 `resolved`（12 条本机实测通过的验收项）

§2.1（判据 1）、§2.2（判据 2）、§2.3 #1–#8（防重叠 + checker 探针 + 角度圆弧 + 倒角/沉孔 + 焊接三角 + 15 图幅 +
诚实拒绝 + 两构建门禁）、§2.1 的"丢名字不改嫁"与"面目标跟随参数"各计一项。

日志：`raw/{gate_fmt,gate_clippy_default,gate_clippy_no_default,gate_clippy_lang,gate_test_kernel_default,gate_test_kernel_analytic,gate_test_lang}.log`、
`raw/wp_21_2_rebind.log`、`raw/wp_21_2_lost.log`、`raw/wp_21_2_frames.log`、`raw/measure.log`、
`raw/wp_21_2_annotation.{dxf,svg}`、`raw/proven_red_stage{1..4}_*.log`、`raw/probe_d{1,2}_*.log`。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点（`not_covered` = 8）

| # | 项 | 性质 | 现状 / 证据 | 路由 |
|---|---|---|---|---|
| 1 | **标题栏是简化 4×2 格，不是认证表格** | 未做全（诚实标注） | 边距/图幅/标准号/投影符号/比例是逐图幅真实的（§2.3 #6），但格内分区、分区代号（GB 的分区标记 `1..8/A..D`）、投影符号**图形**（现在只有文字）都没做 | 记录在案；若要做认证图框，单开小包（纯几何 + 表定义） |
| 2 | **AP242 通道仍不校验基准要求** | 未做全 | `pmi_from_module` 现在校验"特征存在"（B3 ①），但**不**校验"形位公差不得带基准/定向公差必须带基准"——因为 `crates/aether-mcp/tests/wp_i2_tolerance_pmi.rs` 用的是 `FLATNESS + datum A`，改规则会打断写域外的用例。**画图侧**（`drafting_symbols_from_module`）已严格校验 | 需 Lead 决策：是否授权改 mcp 侧用例（1 处模型字符串） |
| 3 | **TNP 解析只验名字，不验位置/尺寸** | 设计边界 | 名字本身已含签名类 + 人口数 + 次序（WP-18.3），但 `DimensionTarget` 不存锚点，所以没有 `BoundSelection::rebind` 那样的位置/尺寸复核；名字消失会报丢（§2.1），名字被"换绑"的极端情形只能靠 WP-18.3 的签名质量 | 记录在案；要更强保证就把 `BoundSelection` 的锚点塞进 `DimensionTarget`（只增字段） |
| 4 | **点焊/缝焊/塞焊只画外框** | 格式限制 | ISO 2553 的这三种符号是**实心**图形，DXF 子集没有 solid fill；现在画一个矩形框 + 工艺文字，并在 `WeldType` 分支注释里写明"不冒充" | 记录在案 |
| 5 | **DXF 通道用 ASCII 码代替 ISO 字形** | 格式限制 | DXF 用 `FLT` / `%%c` / `DOWN`，SVG 用 `⏥`/`⌀`/`↧`（§2.2 已分别断言两条通道的内容） | 记录在案 |
| 6 | **默认图幅几何变了 ⇒ WP-21.1 的两个测试副产品会被重写** | 既有状态（本包引发，但不在写域） | `docs/evidence/waves/WP-21.1/raw/{wp_21_1_drawing,wp_21_1_detail}.dxf` 由 `wp_21_1_*` 用例**无条件写出**；图框 + 边距变了 ⇒ 跑一次 `cargo test -p aether-kernel` 就会把这两个文件改成新字节。本包**没有提交**它们的改动（目录在写域外），`git status` 现在是干净的 | **需要 Lead 决定**：① 让 WP-21.1 那两条用例改为"仅在文件缺失时写出"，或 ② 由 Lead 重签这两份副产品，或 ③ 让用例写到自己的临时目录 |
| 7 | **防重叠 pass 在现有夹具上没活干** | 现状说明 | 交付文件的重叠对数 = 0（§2.2），但这是**布局本来就干净**的结果，pass 实际搬迁 0 次；checker 的非空转由探针 D2 证明（强制冲突 → 405→红） | 记录在案；若将来出现真实冲突，pass 会按 ±4 mm 阶梯搬迁 |
| 8 | **BOM 表头位置不随标准变** | 简化 | 所有标准都把表头放在**最靠近标题栏**的一行（GB/T 10609.2 的读法）；ISO 7200 / ASME 的明细栏表头习惯在上，未分叉 | 记录在案 |

**需要 Lead 决策：有（2 条）。** ① §5 #2（是否授权改 `aether-mcp` 的 1 处用例以收紧 AP242 的基准校验）；
② §5 #6（WP-21.1 副产品被重写：由谁重签 / 是否改用例的落盘策略）。

### 5.2 两条已核实的既有状态（**不计入 `not_covered`**）

1. **DXF 仍缺 R2000 的 `100 AcDb…` 子类标记**（基线起即如此，非本包引入），本包不动。
2. **`default_sheet()` 的 A3/GB 边距按 GB/T 14689 取 20 mm 装订边**，因此布局整体右移 10 mm —— 这是**修正**（旧代码对
   A3 用 10 mm 四边等距），已反映在 §4.2 的"默认输出变了"里。

---

### 附：本报告引用的原始日志

`raw/proven_red_stage{1,2,3,4}_*.log`、`raw/probe_d1_value_only.log`、`raw/probe_d2_overlap_red.log`、
`raw/gate_{fmt,clippy_default,clippy_no_default,clippy_lang,test_kernel_default,test_kernel_analytic,test_lang}.log`、
`raw/wp_21_2_rebind.log`、`raw/wp_21_2_lost.log`、`raw/wp_21_2_frames.log`、
`raw/wp_21_2_annotation.dxf`、`raw/wp_21_2_annotation.svg`、`raw/measure_wp_21_2.py`、`raw/measure.log`、
`raw/test_{tnp1,tnp2,symbols4,collision1,lang_symbols2}.log`、`proven_red.json`。
