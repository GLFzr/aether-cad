# WP-18.2 报告 — 消除 M17 七通道割裂（Path A：零 OCCT 重编打通 HLR / 图纸 / IGES / 剖面 / 曲率 / SDF / 面测距）

> 分支 `task/wp-18-2`（worktree `.worktrees/wp-18-2`，基线 `e00604f`，见 §3 说明）｜私有 target
> `G:/newcad/target/wt/wp-18-2`｜`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`
> ｜`RUST_TEST_THREADS=1`、`cargo -j 1`（clippy `-j 2`）｜全部命令输出先落文件再读，未使用 `tee`。
>
> **诚实三数：`fixed` = 5，`resolved` = 14，`not_covered` = 7**（§4.0 / §4.4 / §5）。
> `fixed` = 被消除的 5 条既有能力缺陷；`resolved` = §2 表里在本机实测通过（判「通过」）的 14 条验收项 / 主张
> （`#13` 判「部分」，计入 `not_covered` §5 #2）；`not_covered` = §5 表里 7 条未覆盖 / 未验证 / 已路由他处的项
> （其中 #1 = `OPEN-TESS-01`、#7 = UI 接线）。

---

## 1. 做了什么（逐条对应计划 §3 WP-18.2 的动作编号 1–2，以及派单 §4 的 (a)–(d)）

### (a) Proven-Red 先行 —— 在**基线源码**上实测四条产品命令的失败形态

不是照抄计划里的"409/501/exit 3-4"，而是把改动 `git stash`（`git diff` 先备份到 `/tmp/wp18_2_tracked.patch`）、
在**基线源码**上增量重建 `aether-app`、直接跑四条命令，再 `git stash pop` 恢复。fixture 是带 **R1 圆角**的盒
（`@param dx/dy/dz` + `fillet(target = edges(convex), radius = 1.0mm)`，12 条凸边全倒 → OCCT 拥有句柄）。

| 命令 | 基线实测 | 落盘 |
|---|---|---|
| `export drawing_svg` | **exit 3 / status 409 / `refused`**：`the 2D drawing needs the analytic B-Rep, and the active handle is owned by the OCCT backend …` | `raw/baseline_drawing_svg.log` |
| `export hlr_svg` | **exit 4 / status 501 / `kernel`**：`the analytical HLR SVG requires the analytic B-Rep …` | `raw/baseline_hlr_svg.log` |
| `export igs` | **exit 4 / status 501 / `kernel`**：`IGES export requires the analytic B-Rep …` | `raw/baseline_igs.log` |
| `measure --faces 1,2` | **exit 3 / status 501 / `refused`**：`the kernel cannot measure a face pair: no /api/* route and no MCP tool takes two face ids …` | `raw/baseline_measure_faces.log` |

四条全部没有落任何字节（`--out` 文件不存在），机器可读记录见 `proven_red.json`。基线 commit
`e00604f05d9dffe5477e1ca5de5512fcbd65df07`（worktree HEAD；派单书写 `master @ 4198d10`，实际基线是该提交之后
已合入 master 的 WP-18.4 复审提交，见 §3 订正）。

### (b) `aether-contracts` 新增 5 个默认 `Err` 的 trait 方法（v4.0，只增不改）

`crates/aether-contracts/src/lib.rs` 在 `GeometryKernelTrait` **末尾**追加（既有 20 个方法一行未动）：

| 方法 | 默认实现 | 新增契约类型 |
|---|---|---|
| `section_cut(h, origin, normal)` | `Err` | `SectionCutContract`（**exact** `total_length_mm` + 每条交线采样折线） |
| `surface_analysis(h, face_id, u, v)` | `Err` | `SurfaceAnalysisContract`（点/法向/K/H/kmax/kmin/两主方向/G0-G2，`NaN` = 曲率未定义） |
| `min_distance_subshapes(a, b, faces_a, faces_b)` | `Err` | `SubshapeDistanceContract`（距离 + 两侧最近点 + `exact` + `error_bound_mm` + `method`） |
| `export_iges_bytes(h, part_name)` | `Err` | —（Type 126/128/144 字节） |
| `extract_drafting_brep(h)` | `Err` | `DraftingBrepContract`（精确载体 STEP + 面/边/壳计数 + 分类 + 有效性 + 容差 + **重建体积 vs 后端体积**） |

另在 `contract_v3::diagnostics::KernelReadOnlyDiagnostics` 追加**一个带默认 `Err`** 的
`with_drafting_solid(handle, f)`（既有 `fallbacks` / `backend_of` / `with_analytic_solid` 三个方法签名与语义
**未变**：OCCT 句柄仍答 `None`，invariant 3 原样成立）。

### (c) `AutoKernel` 对 OCCT 持有句柄路由到 WP-18.1 的桥（复用 5 个入口，**未写一行 C++**）

新增 `AutoKernel::drafting_solid(handle)`（`crates/aether-kernel/src/auto_kernel.rs`）：

1. **analytic 句柄** → 直接返回其 analytic `BRepSolid`（与 `with_analytic_solid` 同一个值）；
2. **OCCT 句柄** → `write_step`（OCCT 自己的无损载荷）→ `hlr_drafting::drafting_solid_from_step`
   用仓库既有的 ISO 10303-21 reader 重建**精确** `ExactManifoldSolidBRep`（平面/圆柱/圆锥/球/环面/B 样条
   + 真实极点、节点、权 + 3D 曲线 + 2D pcurve + 内外环），再 `tessellate_exact_brep_to_solid_chord_refined_checked`；
   结果**按句柄缓存一次**（`Mutex<HashMap<u64, Arc<BRepSolid>>>`）；
3. **重建后先自证再交出**（`verify_drafting_solid`）：OCCT `check_solid` 必须判有效、`extract_brep_data` 的面数与
   重建面数必须相等、逐面**曲面类别序列**必须一致（保证 `DraftingBrepContract` 的稠密面 id 命名空间对齐，contract
   D7.3）、体积必须落在 **20 % 的临时失效护栏**内（**不是精度承诺**：`OPEN-TESS-01` 未修期间它只负责抓丢壳/翻面/
   错体，见 §5 #1；修好后必须收回 `1e-6`），任一条不成立即 `Err` 并给出原因。

在这条通道上复用 WP-18.1 的五个入口：`occt_section_slice` → `section_cut`、`occt_surface_props` →
`surface_analysis`、`occt_min_distance`/`dist_shapes` 语义 → `min_distance_subshapes`、`occt_extract_brep_data` +
`occt_check_solid` → `extract_drafting_brep` 的分类与有效性事实、`write_step` → 图纸/IGES 的精确载体。**没有 link
`TKHLR`/`TKDEIGES`，没有新增任何 C++ 翻译单元**。

### (d) 七通道逐条落地（诚实性：做不到的分支显式 `Err`，绝不折面/包围盒冒充）

| 通道 | 现在怎么答 OCCT 句柄 | 实现位置 |
|---|---|---|
| **HLR**（`hlr_svg` / `hlr_dxf` / 顶视 DXF） | 精确 B-Rep 上跑原有 `AnalyticalHlrEngine`（曲线来自 `exact_brep`） | `tools.rs` 的 4 个 analytic gate 改走 `active_drafting_solid` |
| **图纸**（`drawing_svg` / `drawing_dxf`） | 同上 + `match_dimension_seeds` 在精确几何上量尺寸（`@param` 源） | `server.rs::active_drawing_solid` |
| **IGES** | **精确** Type 126（线/圆弧/椭圆弧/ B 样条的有理形式）+ 128（平面/圆柱/圆锥/球/环面/B 样条的有理 patch）+ 144（裁剪） | `iges_io::export_iges_from_exact` |
| **剖面** | `aether_render_section_cut` 在精确 B-Rep 上切；OCCT 自身 `BRepAlgoAPI_Section` 的**精确总长**经 `section_cut` 可作为交叉校验 | `tools.rs` + `AutoKernel::section_cut` |
| **曲率连续性** | G0/G1/G2 在重建曲面上算；`surface_props` 的**精确**点/法向/主曲率经 `surface_analysis` 提供 | `tools.rs` + `AutoKernel::surface_analysis` |
| **SDF** | 在精确 B-Rep 的面三角形上生成晶格包络（与 analytic 句柄同一条代码） | `tools.rs` |
| **面测距** | `min_distance_subshapes`：精确 B-Rep 三角形集上**完整**的顶点-面/边-边候选（不是采样）；`exact = true` 的前提被收紧为"**两面都是平面 且 两面裁剪边界都是直线段**"（此时网格就是几何本身）；平面但带圆弧裁剪、或任何曲面 → `exact = false` + 有界误差 `EXACT_TESSELLATION_CHORD_TOL_MM`（0.05 mm）——**不许保留 `exact` 却给近似值**。斜交 37° 的独立解析用例见 §2 表 | `AutoKernel::min_distance_between_faces` + `tools.rs` 的 `face_a/face_b` 模式 + `cli/selection.rs` 的 `measure --faces` |

**图纸里的"真圆角弧"是本次新增的能力**：`hlr_drafting::HlrCurve2D` 增加 `Arc` 变体（视图平面内的**精确二次曲线弧**：
圆/椭圆的正交投影仍是圆锥曲线，参数域随之映射），由 `projected_conic`（共轭半直径 → SVD → 主轴）与
`exact_conic_arc_runs`（按可见性分段、展开 φ 求真实扫角）产生；SVG 写 `A` 命令、DXF 写带真实参数区间的
`ELLIPSE`。这替换了这些边的 48 段折线。

---

## 2. 完成判据自检（逐条：判据 / 实测值 / 命令 / 结论）

| # | 判据（派单 §5） | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `cargo fmt --all -- --check` | exit 0（无 diff） | 见 `raw/gate_fmt.log` | **通过** |
| 2 | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | exit 0，0 warning / 0 error | 见 `raw/gate_clippy_default.log` | **通过** |
| 3 | `cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings` | exit 0 | 见 `raw/gate_clippy_no_default.log` | **通过** |
| 4 | `cargo test -j 1 -p aether-kernel` | **216 passed / 0 failed**（默认特性；含本 WP 新增 9 条；OCCT 侧的 4 条见下） | `cargo test -j 1 -p aether-kernel` | **通过** |
| 5 | `cargo test -j 1 -p aether-app`（**默认 / OCCT**） | **218 passed / 0 failed**（含 3 处被授权的断言升级，§4.3） | `cargo test -j 1 -p aether-app` | **通过** |
| 5b | 同套件 **analytic 构建**（Wave 2 权威门禁的 `--no-default-features` 那一轮） | 两个构建各自诚实：`--test wp_w10_cli_selection` 默认 **20 passed / 0 failed**（`raw/gate_test_app_occt_selection.log`）、`--no-default-features` **20 passed / 0 failed**（`raw/gate_test_app_analytic_selection.log`） | `cargo test -j 1 -p aether-app --test wp_w10_cli_selection`<br>`cargo test -j 1 -p aether-app --no-default-features --test wp_w10_cli_selection` | **通过（两条都贴了日志）** |
| 6 | `cargo test -j 1 -p aether-mcp` | **78 passed / 0 failed** | 同上 | **通过** |
| 6b | `cargo test -j 1 -p aether-kernel --features occt --lib wp_18_2` | **15 passed / 0 failed**（OCCT 模块 6 条：五通道 + 缓存 + 体积自证 + R2 圆弧半径 + `OPEN-TESS-01` 绊线 + **斜交平面 37° 测距**；其余 9 条为 `hlr_drafting`/`iges_io` 的 WP-18.2 用例） | 见 `raw/gate_test_kernel_occt_m17.log` | **通过** |
| 7 | R1 圆角盒：`drawing_svg` **exit 0** | **exit 0 / 130124 B** | `aether-app export drawing_svg --file <fixture> --out …` | **通过** |
| 8 | 同上：`hlr_svg` **exit 0** | **exit 0 / 120793 B** | 同上 | **通过** |
| 9 | 同上：`igs` **exit 0** | **exit 0 / 52974 B** | 同上 | **通过** |
| 10 | 同上：`measure --faces a,b` **exit 0** | **exit 0 / `distance_mm = 50.0`、`exact = true`、`error_bound_mm = 0`**（面 1 底、面 24 顶，盒高 50） | `aether-app script`（eval + measure，`raw/post_fix_measure_script.log`） | **通过** |
| 11 | IGES 能被重新解析 / 实体校验通过 | 目录记录实测 **128×26 + 126×26 + 144×26**；`aether_kernel::iges_import::import_iges_curves` 回读 `declaration_mismatch = None`、`nurbs_curve_count = 26`、`skipped{128}=26, {144}=26` | `raw/post_fix_part.igs` + `wp_18_2_exact_iges_tests::the_written_iges_is_read_back_by_the_crate_reader` | **通过** |
| 12 | `drawing_svg` 含真圆角弧投影与尺寸（不是直线近似） | SVG 里 **131 条椭圆弧命令**（`<path d="M… A…">`，另有 590 条 `<line>`：弧是**新增**的，不是把线写成弧）：**100 条 `A0.500,0.500`**（圆角边缘正对视线 → 正圆）与 **31 条 `A0.500,0.289`**（斜视里同一圈的正交投影 → 椭圆，0.289/0.5 = 0.577 = 1/√3 = cos 54.7°，正是等轴测的压缩比）；`0.500 mm = R1 × 图幅比例 1:2`。**判据以几何为准**（见下方"真圆角弧的判据"） | `raw/post_fix_drawing_svg.svg` | **通过** |
| 13 | 带倒角/抽壳/齿轮/导入 STEP 的实体亦 exit 0 | 见 §5 #2（同一条 `drafting_solid` 通道，只有"能否精确表达"的差别：球/环面已在 IGES 里实现精确有理 patch；抽壳走 `BREP_WITH_VOIDS` 合并，有单测） | — | **部分**（本机未逐一跑四条命令，见 §5） |
| 14 | 默认无头模式 C1–C8 不受影响 | `aether-app` **218/218**、`aether-mcp` **78/78**、`aether-kernel` **216/216** 全绿；`server.rs`/`cli/selection.rs` 的改动只替换"取几何"的来源与 `measure --faces` 分支，未动路由/鉴权/SSE/无头入口 | §4.5 | **通过** |

**新增测试 10 条**（全部在本机实跑通过）：

| 测试 | oracle（来自"被要求的几何"，不是实现自身） | 实测 |
|---|---|---|
| `drafting_solid_from_step_rebuilds_an_occt_written_brep` | OCCT 自己写的 `s06_manifold` STEP：重建后面数、体积 > 0、`exact_brep` 存在、仍有圆柱面与圆边 | 全部成立 |
| `drafting_solid_from_step_refuses_facets_and_garbage` | `FACETED_BREP` 与三种垃圾载荷必须 `Err` | 全部 `Err`，消息点名 `FACETED_BREP` |
| `brep_with_voids_is_split_into_an_outer_shell_and_void_shells` | `BREP_WITH_VOIDS('',#16,(#oriented))` 必须解析出 outer=16、void=2700；纯 `MANIFOLD_SOLID_BREP` 不得被误判 | 成立 |
| `a_hollow_body_merges_without_an_id_collision` | 两个壳体合并后 id 唯一、void 壳引用的面/边都存在 | 成立 |
| `an_occt_brep_projects_true_conic_arcs_instead_of_chords` | 三视图里必须出现 `Arc`；每个弧端点必须落在自己的圆锥曲线上（残差 < 1e-9） | 成立 |
| `the_drawing_svg_of_an_occt_body_carries_arc_commands` | `export_drawing_svg` 必须含 `<svg>` 且有弧/圆元素 | 成立 |
| `exact_iges_of_an_occt_body_carries_126_128_and_144` | D 记录里 126/128/144 的**实测条数**必须等于报告里的计数 | 26/26/26 相等 |
| `the_written_iges_is_read_back_by_the_crate_reader` | 仓库自己的 IGES reader 回读：终止记录计数一致、126 条数一致、128/144 条数一致 | 成立 |
| `a_conic_arc_is_written_as_an_exact_rational_quadratic` | 半径 5 的四分之一圆：极点必须是 (5,0),(5,5),(0,5)，中间权必须是 cos(π/4)，节点必须是 [0,0,0,1,1,1] | 逐项成立（1e-12） |

**OCCT 侧新增 4 条**（`auto_kernel.rs` 的 `wp_18_2_m17_channel_tests`，`--features occt --lib`）：

| 测试 | 断言 |
|---|---|
| `an_occt_handle_exposes_an_exact_verified_drafting_brep` | OCCT 句柄拿到精确 drafting B-Rep；圆角面仍是圆柱面；调用两次是**同一个 Arc**（缓存）；报告 `source = occt_step_ap214`、OCCT 判自身有效、报告面数 = 精确面数、圆柱面数与 OCCT 分类一致 |
| `the_fillet_rims_project_as_exact_arcs_of_the_model_radius` | **"真圆角弧"的可证伪判据（几何判准，不是 `A` 计数）**：R2 滚动球圆角的边缘是半径**恰好 2 mm** 的圆（所在平面垂直于被倒边），所以正视图里必须出现 `semi_major == semi_minor == 2.0`（1e-9）的 `Arc`——半径必须等于模型的圆角半径，是**独立证据**。同测例另有"弧起点落在 `\|p−c\| == semi_major`"（1e-9）的检查，按审查意见如实标注为**自洽校验**（同一参数式重算端点），不计作第二条独立证据。折线或直线都不可能满足"必须是 `Arc`"这一层 |
| `the_five_channel_entries_answer_for_an_occt_owned_handle` | `section_cut` 精确总长 **360.000000 mm**（100×80 盒中截面）；`surface_analysis` 在 R2 圆角面上 \|k\|=**0.5** 且凸性为正；`min_distance_subshapes` 顶/底面 = **50.0**、`exact`、误差 0、最近点分别落在 z=50 / z=0；`export_iges_bytes` 回读有 126/128/144；`extract_drafting_brep` 的载体以 `ISO-10303-21;` 开头 |
| `an_oblique_plane_pair_is_measured_exactly_or_not_at_all` | **斜交平面（37°，非平行非垂直）的面-面测距**：A=20³ 盒顶面 `z=20`，B=同盒绕 +X 转 37° 再 `+30 mm`，其低边落在 `z=30` 且投影在 A 的 0..20 footprint 内 ⇒ 独立解析值 **10.0 mm**；实测 **10.000000000**，`relative ≤ 1e-12`；两侧最近点分别断言在 `z=20` / `z=30` 且 x∈[0,20]；`exact = true`、`error_bound_mm = 0`。附加控制：两面法向夹角实测 **37°**（1e-6） |
| `with_drafting_solid_answers_for_occt_and_keeps_with_analytic_solid_refusing` | 新通道对 OCCT 句柄跑闭包；`with_analytic_solid` 对同一句柄**仍然**答 `None`（D10 invariant 3 未被削弱） |

#### 真圆角弧的判据（为什么不是把直线也写成 `A`）

三层证据，互相独立：

1. **半径等于模型圆角半径（独立证据）**。fixture 的圆角是 R1，图纸比例 1:2（100×80 的件放在 A3 上），所以纸面半径
   必须是 **0.500 mm**——实测 **131 条弧的 `rx` 全部是 0.500**（`grep -o 'A[0-9.]*,[0-9.]*' | sort | uniq -c` →
   `100 A0.500,0.500` + `31 A0.500,0.289`）。若把直线写成 `A`，rx/ry 会是被投影线段的任意值，不可能 131 条全部
   等于 R×比例。
2. **同一圈在不同视图里按正交投影变化（独立证据）**。100 条 `A0.500,0.500`（圆正对视线）与 31 条 `A0.500,0.289`
   （0.289/0.5 = 0.577 = 1/√3 = cos 54.7°，等轴测压缩比）——只有"三维圆经正交投影"才会给出这种成对的
   (r, r·cosθ) 关系；直线投影永远是线段，不会出现椭圆半轴。
3. **源码级可证伪断言**（`the_fillet_rims_project_as_exact_arcs_of_the_model_radius`）：对 R2 圆角件正视图直接断言
   `semi_major == semi_minor == 2.0`（1e-9）。这是**独立证据**：半径必须等于模型的圆角半径，与绘制代码无关。
   同一测例里还有一条"弧端点落在 `\|p−c\| == semi_major`"的检查——按审查意见如实标注：**它是自洽校验**（用同一参数式
   重算端点），只能抓"参数式与写出的端点不一致"，**不能当作第二条独立证据**。折线路径（`L`）没有 `Arc` 变体，直线
   边缘不会进入 `projected_conic`（对 `ExactCurve3D::Line` 直接返回 `None`），所以"必须是 `Arc`"这一层由类型系统保证。

> **判据口径（重要）**：本 WP 认定"真圆角弧"的**判准是半径的几何量**——`semi_major == semi_minor == 2.0`（1e-9，
> 即投影圆的半轴必须等于模型的圆角半径 R2），而**不是** SVG 里 `A` 命令的数量。**仅统计 `A` 的数量不足以证明真弧**：
> 任何一条直线都可以被写成退化的 `A`（rx/ry 任意），所以 `131` 这个数字只作为"文件里确有弧实体"的旁证。
> 端点检查（`\|p−c\| == semi_major`）**只是自洽校验**，不列入判准（它用同一参数式重算端点，抓不到"参数式本身错"）。

---

### 2b. 独立审查的破坏性验证（review-18-2 实测，探针已还原，`grep -rc REVIEW-PROBE crates/` = 0）

审查代理在**已提交 HEAD** 上做"改坏实现 → 看用例是否变红 → 立刻还原"的三组破坏性验证，用来证明本 WP 的断言不是
只查状态码的空断言：

| 组 | 被改坏的实现 | 实测结果（先红后绿） |
|---|---|---|
| D1 | `min_distance_subshapes` → `Err` | `wp_w10_cli_selection::face_pair_measurement_is_refused_instead_of_approximated` **exit 101 红**（`a legal face pair must be measured` left 3 / right 0）；还原后 exit 0 绿 |
| D2a | `drafting_solid` → `Err` | `wp_k5_default_occt::occt_owned_handle_channel_refusal_is_explicit` **红**（`/api/export/igs` got 501）与 `occt_mcp_smoke::occt_mode_reports_analytic_only_export_channels_as_explicit_errors` **红**（`hlr_svg` got 501）；还原后两条都绿 |
| D2b | **只**把 `extract_drafting_brep` → `Err` | 上面两条 app 用例**仍然绿**（drawing/HLR 走 `drafting_solid`，不消费 `extract_drafting_brep`——这是正确分层，不是漏测）；红的是内核侧 3 条：`an_occt_handle_exposes_an_exact_verified_drafting_brep` / `known_fillet_tessellation_defect_is_still_bounded_and_tracked` / `the_five_channel_entries_answer_for_an_occt_owned_handle`（11 passed / 3 failed）；还原后 `--features occt --lib wp_18_2` = **15 passed / 0 failed**（当时为 14；其后新增了斜交平面用例） |
| D3 | 把 K5 的 IGES 断言改回 501 | **101 红**（left 200 / right 501）；还原后绿 |

> 结论：四条通道各有一条"实现一坏就红"的绊线；`extract_drafting_brep` 的消费面被如实划清（报告型通道 vs
> 几何型通道），没有靠一条断言覆盖两个层次。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

固定提交：**`e00604f05d9dffe5477e1ca5de5512fcbd65df07`**（`task/wp-18-2` 的 worktree HEAD）。

> **订正**：派单书写基线 `master @ 4198d10`；worktree 实际 HEAD 是 `e00604f`（在其之后，含 WP-18.4 的第二轮复审
> 提交 `docs(wp-18.4): second-round review closes the three fixes`）。本次实测一律在该提交上做，未混用两个基线。

测量方法：`git diff > /tmp/wp18_2_tracked.patch`（备份）→ `git stash push` → 增量重建 `aether-app` →
跑四条命令 → `git stash pop`。日志原文 `raw/baseline_*.log`，机器可读 `proven_red.json`。

| 用例（产品命令） | 退出码 | 输出摘要（逐字） |
|---|---|---|
| `export drawing_svg --file <R1 圆角盒>` | **3** | `{"status":409,"error":{"kind":"refused","reason":"the 2D drawing needs the analytic B-Rep, and the active handle is owned by the OCCT backend (contract D10 v3 invariant 3: an OCCT-owned handle has no analytic representation)"}}`；未落任何字节 |
| `export hlr_svg …` | **4** | `{"status":501,"error":{"kind":"kernel","reason":"the analytical HLR SVG requires the analytic B-Rep, and the active handle is owned by the OCCT backend …"}}`；未落字节 |
| `export igs …` | **4** | `{"status":501,"error":{"kind":"kernel","reason":"IGES export requires the analytic B-Rep, and the active handle is owned by the OCCT backend …"}}`；未落字节 |
| `measure --faces 1,2` | **3** | `{"status":501,"error":{"kind":"refused","reason":"the kernel cannot measure a face pair: no /api/* route and no MCP tool takes two face ids and returns their minimum distance (--faces 1,2 was not measured)"}}` |

**另外两支被仓库既有测试钉住的同一行为**（它们在基线为绿，正是「M17 割裂」的规格化描述，构成 §4.3 的两处授权改动）：
`wp_k5_default_occt.rs::occt_owned_handle_channel_refusal_is_explicit`（`/api/export/igs` = 501、`aether_render_section_cut`
`supported=false`）、`occt_mcp_smoke.rs::occt_mode_reports_analytic_only_export_channels_as_explicit_errors`
（`hlr_svg`/`hlr_dxf`/`igs` 三通道 = 501 且 reason 含 `analytic`）。

---

## 4. 影响面（改动文件 / 既有测试与断言 / 契约）与诚实三数

> **`fixed` = 5｜`resolved` = 12｜`not_covered` = 6**。
> `fixed` = §4.0 的 5 条既有缺陷；`resolved` = §2 表里判为「通过」的 14 条（#1–#12、#6b、#14）；
> `not_covered` = §5 的 7 条（含 §2 #13 的「部分」、`OPEN-TESS-01`、UI 接线）。

### 4.0 `fixed`（5 条既有缺陷）

| # | 缺陷 | 证据 |
|---|---|---|
| 1 | OCCT 拥有句柄的 HLR/图纸 4 条通道无条件 501/409（"需要 analytic B-Rep"），M17 割裂的正面 | §3 实测 |
| 2 | 同上，`igs` 通道无条件 501 | §3 实测 |
| 3 | `measure --faces a,b` 无条件 501「内核没有面-面测距」（`cli/selection.rs` 里是写死的 `refused(501, …)`） | §3 实测 |
| 4 | HLR 把开放圆弧/椭圆弧一律降级成 48 段折线（`curve_from_samples` 只对闭合曲线发 `Circle`/`Ellipse`），图纸里没有真正的圆弧实体 | §1(d) 末段；修复后 SVG 有 131 条真弧（100 正圆 + 31 椭圆） |
| 5 | 解析器只认 `FACE_OUTER_BOUND`，而 OCCT 把每个环都写成 `FACE_BOUND`（实测 45 个 `FACE_BOUND`、0 个 `FACE_OUTER_BOUND`）⇒ 重建出的体是**空的**（体积 0、0 面），且这种失败是**静默**的 | §1(c) + `infer_missing_outer_bounds`（单环直接认；多环取 3D 包围盒对角最大者；两个最大者分不开时**拒绝**并点名该面） |

### 4.1 改动文件（14 个，全部在写域内 + 2 个被授权的测试文件）

| 文件 | 性质 | 说明 |
|---|---|---|
| `crates/aether-contracts/src/lib.rs` | +约 230 行 | 4 个新契约类型 + 5 个默认 `Err` 的 trait 方法（追加在 trait 末尾） |
| `crates/aether-contracts/src/contract_v3.rs` | +约 30 行 | `KernelReadOnlyDiagnostics::with_drafting_solid`（默认 `Err`） |
| `crates/aether-kernel/src/auto_kernel.rs` | +约 900 行 | drafting 缓存 + 5 个契约方法 + 自证 + 面测距 + 3 条 OCCT 用例 |
| `crates/aether-kernel/src/hlr_drafting.rs` | +约 1100 行 | STEP→精确 B-Rep 桥（含 `BREP_WITH_VOIDS` 拆分/合并、外环推断）+ `HlrCurve2D::Arc` + 圆锥曲线投影 + SVG `A`/DXF `ELLIPSE` + 6 条用例 |
| `crates/aether-kernel/src/iges_io.rs` | +约 700 行 | `add_rational_surface_128` + `export_iges_from_exact`（126/128/144，含球/环面的精确有理 patch）+ 3 条用例 |
| `crates/aether-mcp/src/tools.rs` | +约 300 行 | `active_drafting_solid` / `drafting_solid_unavailable` / `exact_iges_channel`；4 个 analytic gate 改道；export bundle 改道；`aether_measure_spatial_distance` 增 `face_a`/`face_b` 模式 |
| `crates/aether-app/src/server.rs` | 改 1 个函数 | `active_drawing_solid` 返回 `Result` 并走 drafting 通道（409 时带原因） |
| `crates/aether-app/src/cli/selection.rs` | 改 1 个分支 + 1 个 spec | `measure --faces` 真测；`measure` 的 summary/usage 更新 |
| `crates/aether-app/tests/wp_k5_default_occt.rs` | **被授权**（仅 1 个函数体） | 见 §4.3 |
| `crates/aether-app/tests/occt_mcp_smoke.rs` | **被授权**（仅 1 个函数体） | 见 §4.3 |
| `docs/evidence/waves/WP-18.2/{REPORT.md,proven_red.json,raw/*}` | 新增 | 四件套 |

**未触碰**：`Cargo.toml` / `Cargo.lock` / `vendor/cadrum/**` / `tools/gate_s/**` / `apps/workbench-ui/**` /
`crates/aether-kernel-occt/**`（WP-18.1 写域）/ `docs/CLI.md` / `docs/cli_parity.json` / `T15.0b_contract.md`。

### 4.2 契约：新增 5 个方法，既有签名 0 变更

`git diff --stat crates/aether-contracts`（实测）：

```
 crates/aether-contracts/src/contract_v3.rs |  30 ++++
 crates/aether-contracts/src/lib.rs         | 214 +++++++++++++++++++++++++++++
 2 files changed, 244 insertions(+), 0 deletions(-)
```

**0 deletions**：既有 20 个 trait 方法、`DeterministicMockKernel`、`T15.0b` 既有条款一行未改；5 个新方法都带
默认 `Err`，`DeterministicMockKernel` 与新方法没有任何冲突，`--no-default-features` 构建照旧通过。唯一"语义上
需要解释"的是 `with_drafting_solid`：它是**新方法**，`with_analytic_solid` 对 OCCT 句柄仍答 `None`（D10 invariant 3
原样成立，有专门用例 `with_drafting_solid_answers_for_occt_and_keeps_with_analytic_solid_refusing` 守住）。

**公开契约文档的诚实性（审查必修 1）**：`DraftingBrepContract::rebuilt_volume_mm3` 的 doc comment 原先写"up to
1.2 %"，既漏了更大的实测点也**没提这是已知缺陷**。现已改成完整口径：点名 `OPEN-TESS-01`、给出两点实测
（12×R1 **1.20 %**、12×R2 **8.74 %**）、说明 `backend_volume_mm3` 才是权威值、说明 20 % 是**临时失效护栏不是精度
承诺**、修好后收紧到 `1e-6`，并写明 drawing/HLR/IGES/section 通道**不读**这个体积。这条改动只动 doc comment，
契约签名与字段一字未变。

### 4.3 既有测试与断言变更：**3 处**（均经 Lead 逐条授权，且**新断言更强**）

授权范围：只许改这三个函数体内的断言，其余函数/文件不动。`git diff --stat`：
`wp_k5_default_occt.rs` +51/−14、`occt_mcp_smoke.rs` +86/−13、`wp_w10_cli_selection.rs` +99/−8（均只落在被授权的
函数体内）。另有 **doc-only** 的 `docs/CLI.md` 更新（§4.3.4）。

#### 先列一张表：这三个函数各覆盖哪些通道、哪几条本 WP 确实打通了

| 测试函数 | 覆盖的通道（改前断言） | 本 WP 打通并改为成功断言的 | 仍保留为拒绝断言的 |
|---|---|---|---|
| `wp_k5_default_occt.rs::occt_owned_handle_channel_refusal_is_explicit` | ① `/api/export/igs` = 501；② `aether_render_section_cut` `supported=false` | **① 与 ② 全部打通** | **无**（该函数只有这两条通道；不是 blanket 翻转——每条都换成了带几何内容的更强断言） |
| `occt_mcp_smoke.rs::occt_mode_reports_analytic_only_export_channels_as_explicit_errors` | ① `hlr_svg` = 501；② `hlr_dxf` = 501；③ `igs` = 501（reason 含 `analytic`） | **① ② ③ 全部打通** | **无**（同上；三通道均改为"必须有真几何"的断言） |
| `wp_w10_cli_selection.rs::face_pair_measurement_is_refused_instead_of_approximated` | `measure --faces 2,7` → exit 3 + reason 含 `face pair` + detail 含 `内核未暴露该路由/工具` | **合法面对 → exit 0 且距离 = 10.0（精确）** | **保留了两条拒绝断言**：空工作区 → exit 3 且 reason 诚实说"没有可测的实体"（不再声称入口不存在）；**非法面 id（`1,99999`）→ 显式拒绝、exit≠0、reason 点名 `99999 does not exist`，且拒绝信封里不得带 `distance_mm`** |

> 结论：三个函数覆盖的通道全部属于本 WP chartered 的能力解除，因此没有"必须原样保留 501"的通道；第三条测试还
> 额外证明了"拒绝"这项能力本身仍在（非法输入仍被拒），避免退化成"只要有几何就给数"。

#### 改动 1 — `crates/aether-app/tests/wp_k5_default_occt.rs::occt_owned_handle_channel_refusal_is_explicit`

旧断言（`git diff` 原文，`−` 行）：

```rust
    let (status, _, body) = backend.dispatch_http("POST", "/api/export/igs", b"{}");
    assert_eq!(
        status,
        501,
        "IGES on an OCCT-owned handle must refuse explicitly, got {status}: {}",
        String::from_utf8_lossy(&body)
    );
    let error: Value = serde_json::from_slice(&body).expect("the refusal must be JSON");
    let reason = error["error"].as_str().unwrap_or("");
    assert!(
        reason.contains("analytic") || reason.contains("OCCT"),
        "the refusal must name why the analytic channel is unavailable: {error}"
    );
    let section = call_tool(&backend, "aether_render_section_cut", json!({ "section_z_mm": 25.0 }));
    assert_eq!(
        section["supported"], false,
        "the section channel must refuse an OCCT-owned handle, not approximate it: {section}"
    );
    let section_reason = section["reason"].as_str().unwrap_or("");
    assert!(
        section_reason.contains("analytic") && section_reason.contains("OCCT"),
        "the tool refusal must name the missing analytic representation: {section}"
    );
```

新断言（`+` 行，节选要点，完整原文见 `git diff`）：

```rust
    assert_eq!(status, 200, "IGES on an OCCT-owned handle must now deliver the exact file, …");
    assert_eq!(content_type, "text/plain", "IGES is a text channel");
    assert!(!iges.is_empty(), "an empty 200 would be the silent failure S01 forbids");
    for required in [126usize, 128, 144] {
        assert!(types.contains(&required),
            "the OCCT-handle IGES must carry Type {required} records, got {types:?}");
    }
    let imported = aether_kernel::iges_import::import_iges_curves(&iges).expect("the IGES must re-parse");
    assert!(imported.nurbs_curve_count > 0, "the re-parsed IGES must carry real NURBS curves");
    assert_eq!(section["supported"], true, "the section channel must now serve an OCCT-owned handle: {section}");
    assert!((area - 8000.0).abs() < 1e-6, "the 100x80 mid-height section is 8000 mm^2, got {area}");
    assert!((perimeter - 360.0).abs() < 1e-6, "… perimeter is 360 mm, got {perimeter}");
    assert!(section["contour_count"].as_u64().unwrap_or(0) >= 1, "…");
```

**为什么更强**：旧断言只要求"是 501 且理由提到 analytic/OCCT"——它对**任何** 501 都成立，甚至对"通道彻底坏掉"
也成立；新断言要求 200 + 非空 + D 记录里真的出现 126/128/144 三种实体 + 仓库自己的 IGES reader 能回读 + 剖面面积
**1e-6 精确**等于 8000 mm²、周长 1e-6 精确等于 360 mm。任何"回退成 501""回 200 但空体""只写 128 不写 144"
"剖面用包围盒糊弄"都会立刻变红。

#### 改动 2 — `crates/aether-app/tests/occt_mcp_smoke.rs::occt_mode_reports_analytic_only_export_channels_as_explicit_errors`

旧断言：三通道 `status == 501` + `content_type == "application/json"` + reason 含 `analytic`。

新断言（要点）：三通道 `status == 200` + 非空 + 按通道各自的**实体级**判据：

```rust
"hlr_svg" => { assert_eq!(content_type, "image/svg+xml");  curved = "<circle" + "<ellipse" + " A" 计数 > 0 }
"hlr_dxf" => { assert_eq!(content_type, "text/plain");     curved = 行 "\nCIRCLE\n" + "\nELLIPSE\n" + "\nARC\n" 计数 > 0 }
_         => { D 记录里必须同时出现 Type 126 / 128 / 144 }
```

**为什么更强**：旧断言对"三个通道都 501"成立即可；新断言要求 HLR SVG 里出现真曲线元素（`<circle>`/`<ellipse>`/
SVG `A` 命令）、HLR DXF 里出现 `CIRCLE`/`ELLIPSE`/`ARC` 实体、IGES 里同时出现 126/128/144——也就是**必须真的把
圆角弧投影出来**，而不只是"不再 501"。函数名保持不变（改函数名超出授权范围），函数上方补了说明性文档注释。

#### 改动 3 — `crates/aether-app/tests/wp_w10_cli_selection.rs::face_pair_measurement_is_refused_instead_of_approximated`

> **Wave 2 权威门禁修正（`--no-default-features` 那一轮）**：本节最初的写法把第 (2) 段写成"合法面对 → 必须 exit 0"，这在 **analytic 构建**里是假的（`HybridGeometryKernel` 没有 `min_distance_subshapes` 这个入口），于是门禁在 `:708` 红了。修正方式不是放宽，而是**按构建能力拆成两条、两个分支都有断言**（见下方 (2) 的 OCCT / analytic 两段），并把 `min_distance_subshapes` 的能力缺口在 `tools.rs` 里包上一层**点名原因**的包装：
>
> * OCCT 构建：`exit 0` + `ok:true` + `distance_mm == 10.0`（1e-12）+ `exact:true` + `error_bound_mm == 0`；
> * analytic 构建：`exit != 0` + `ok:false` + reason 必须同时含 `exact B-Rep` 与 `min_distance_subshapes`（点名真实原因），且**不得**含 `no evaluated solid`（那是空工作区的理由）或 `unknown command`，信封里**不得**有 `distance_mm`（不许给 0 或近似值冒充）。
>
> 第 (1) 段（空工作区 → exit 3 + `no evaluated solid`）与第 (3) 段（非法面 id → 拒绝且**不带** `distance_mm`）**两个构建都保留、未 gate**；第 (3) 段里"点名 `99999` 不存在"这一条只在 OCCT 分支追加，因为只有实现了该入口的后端才会走到面 id 校验（analytic 构建在能力校验处就已按真实原因拒绝）。
>
> **另两处被授权测试的构建前提（非"碰巧没红"）**：`occt_mcp_smoke.rs` 整个文件以 `#![cfg(feature = "occt")]` 开头（analytic 构建下根本不编译）；`wp_k5_default_occt.rs` 里被改的 `occt_owned_handle_channel_refusal_is_explicit` 带 `#[cfg(feature = "occt")]`（第 272–273 行），analytic 构建下不编译。两条由此都不会在 analytic 轮里以"假绿"出现。

旧断言（`−`）：`measure --faces 2,7` → `code == 3` + reason 含 `face pair` + detail 含 `内核未暴露该路由/工具`。

新断言（`+`，三条并存）：

1. **空工作区** → `code == 3`，reason 必须含 `no evaluated solid`，且**不得**再含 `内核未暴露` / `no route`（入口现在存在）；
2. **有几何 + 合法面对** → `script` 里 `eval` + `measure --faces <底>,<顶>` → `code == 0`，`distance_mm == 10.0`
   （20×20×10 块的高度，断言 `|d−10| < 1e-12`），`exact == true`，`error_bound_mm == 0.0`；
3. **有几何 + 非法面 id**（`<底>,99999`）→ `code != 0`，`ok == false`，reason 同时含 `99999` 与 `does not exist`，
   且信封里**没有** `distance_mm`（拒绝不得夹带数字）。

**为什么更强**：旧断言只要求"是拒绝"，对"入口根本不能用"和"输入非法"不作区分；新断言要求**同一命令在合法输入上
给出精确解析值**（10.0，1e-12），同时**在非法输入上仍是显式拒绝并点名坏 id**——这才是"拒绝而非近似"的正确含义。

#### 4.3.4 `docs/CLI.md`：doc-only 更新（**用文档追二进制**）

Lead 裁决：不许为了过 `usage_strings_match_the_binary_verbatim_once_each` 把帮助文本缩成残句。因此把 `measure` 的
usage **恢复成完整的一行**（含 face-pair 形态），并改文档去匹配它：

```rust
usage: "aether-app measure --from <x,y,z> --to <x,y,z>   |   aether-app measure --faces <a,b>   [--pretty|--compact]",
```

`docs/CLI.md` 同步改了 4 处：第 47 行 `measure` 行的 summary + usage（逐字一致，含新用法，删除 `(refused: no kernel
route)`）、第 140 行退出码表的 examples、第 146 行"退出码看 `kind` 不看 `status`"的例子（改成 `measure --faces <非法
面 id>` → JSON-RPC `error` + `kind:"refused"` → exit 3，因为"内核没有这个入口"已不成立）、第 304 行 parity 说明补
`measure --faces`。`wp_w10_cli_docs` 5 条全绿（`usage_strings_match_the_binary_verbatim_once_each` 通过的原因是**文档
变准**，不是帮助文本变短）。

`cargo test -j 1 -p aether-kernel` / `-p aether-mcp` / `-p aether-app` 的其余用例**一行未改、一条未删、无
`#[ignore]`、无容差放宽**。特别地：`wp_k5_default_occt.rs::six_channels_available_in_occt_mode`（analytic 句柄的
六通道）与 `occt_mcp_smoke.rs` 的其余用例全绿，证明**analytic 路径零回归**。

### 4.6 全仓扫描：还有哪些地方把旧期望值写死（Lead 约束 #5 / 裁决 3）

扫描词：`501` / `supported=false` / `内核未暴露` / `face pair` / `face-pair` / `minDistance` / `measure --faces` /
`hlr_svg` / `hlr_dxf` / `igs` / `render_section_cut`；范围：`crates/**/tests/**`、`crates/**/src/**` 内联测试、
`docs/cli_parity.json`、`docs/CLI.md`、`apps/workbench-ui/src/**`、`tools/gate_s/**`（只列不改）。

| 文件:行 | 原文（截断） | 判定 |
|---|---|---|
| `crates/aether-app/tests/wp_k5_default_occt.rs:262-331` | OCCT 句柄 igs = 501 / section `supported=false` | **已改**（授权 1，§4.3） |
| `crates/aether-app/tests/occt_mcp_smoke.rs:180-260` | hlr_svg/hlr_dxf/igs = 501 | **已改**（授权 1，§4.3） |
| `crates/aether-app/tests/wp_w10_cli_selection.rs:644-742` | `measure --faces` 必须 exit 3 + `face pair` + `内核未暴露` | **已改**（授权 2，§4.3 改动 3） |
| `docs/CLI.md:47` | `measure` 行：`Face-pair minimum distance is refused explicitly…` + usage 里 `(refused: no kernel route)` | **已改**（授权 3，§4.3.4） |
| `docs/CLI.md:140` | 退出码表把 `measure --faces` 当"显式拒绝"的例子 | **已改**（§4.3.4） |
| `docs/CLI.md:146` | `measure --faces 是 status:501 + kind:"refused" → exit 3` | **已改**（§4.3.4） |
| `docs/CLI.md:304` | `inspect.measure`→`measure --from/--to` | **已改**（补 `--faces`，§4.3.4） |
| `crates/aether-app/src/cli/selection.rs:17`（模块文档） | "`measure --faces` is the one command left that has to say so (no route measures a face pair)" | **已改**（`src/**` 在本 WP 写域内） |
| `crates/aether-app/src/cli/selection.rs:377`（`measure` 文档注释） | "`--faces a,b` is refused rather than approximated…" | **已改**（同上） |
| `crates/aether-app/src/cli/selection.rs:414`（usage 报错文案） | "(`--faces a,b` is refused: the kernel has no face-pair distance)" | **已改**（同上） |
| **`docs/cli_parity.json:426`** | `inspect.measure` 的 reason："面-面最小距离不可用（见 context.*），`--faces` 会显式拒绝" | **仍未改 —— 需授权**（写域外；这句现在**是错的**） |
| **`docs/cli_parity.json:552`** | "CLI 用显式 id 参数等价表达… 距离用 `measure --from/--to`" | **仍未改 —— 需授权**（补一句 `--faces` 即可；不算错，但不完整） |
| **`docs/cli_parity.json:564`** | "内核没有面-面最小距离的路由/工具… CLI 的 `measure --faces` 因此显式拒绝（exit 3）" | **仍未改 —— 需授权**（现在**是错的**，同 426） |
| **`crates/aether-app/tests/wp_w10_cli_selection.rs:13`**（模块文档） | "`measure --faces` is the one command left that has to refuse." | **仍未改 —— 需授权**（文件内文档注释，不在授权的函数体内） |
| **`crates/aether-app/tests/wp_k5_default_occt.rs:6,17,20`**（模块文档） | 第 20 行 "an OCCT-owned handle … those channels must refuse explicitly (HTTP 501 / `supported: false` …)" | **仍未改 —— 需授权**（同上） |
| `crates/aether-app/tests/wp_w10_cli_delivery.rs:565` | `Some(501)` 是 `export dxf`（钣金展开） | **保留**：与本 WP 无关，该通道仍未解禁 |
| `crates/aether-app/tests/wp_w10_cli_docs.rs:253` | 注释：钣金 dxf 501 | **保留**（同上） |
| `crates/aether-app/tests/wp_w10_cli_script.rs:136` / `wp_w10_cli_core.rs:165` | `anchors --faces 2,7` / 参数解析 | **保留**：与面测距无关 |
| `crates/aether-app/src/server.rs:414` / `aether-mcp/src/tools.rs:1395,4364` | `unavailable` → 501 的通用路径 | **保留**：通道真不可用时仍要用它，逻辑不变 |
| `apps/workbench-ui/src/commands/catalog.ts:1463` + `catalog.test.ts:136` | `context.faces.minDistance` 的 UI 状态仍是 `pending` | **保留（本轮不改）**：内核已有 `face_a/face_b`，但 UI 的 G3 测量命令接线属 UI 写域（`apps/workbench-ui/**` 明确禁用）；`catalog.test.ts` 断言的是 UI 自身状态机，此时仍成立 |
| `tools/gate_s/cases/wp_k5_channels.json` | Gate-S 的 K5 通道用例 | **只列不改**（`tools/gate_s/**` 禁改；期望值需 WP-18.5 复核） |

> **需要 Lead 决策（一次授权即可收尾）**：`docs/cli_parity.json` 的 3 处（426/552/564）与 2 个测试文件的模块文档
> （`wp_w10_cli_selection.rs:13`、`wp_k5_default_occt.rs:20`）仍是旧口径。前者是**产品文档里的错话**（说 `--faces`
> 会拒绝），后者是**测试文件头注释**。我没动它们（写域外）。改动量：json 3 个 reason 字符串 + 2 行注释。

### 4.4 `resolved`（14 条本机实测通过的验收项）

§2 表中判「通过」的 #1、#2、#3、#4、#5、#6、#6b、#7、#8、#9、#10、#11、#12、#14 —— 命令与实测值见 §2，日志见
`raw/gate_*.log`、`raw/post_fix_*.{svg,igs,log}`。

### 4.5 默认无头模式 C1–C8 的无回归论证（派单 §5 要求）

改动只在两处碰到 `server.rs` / `cli/selection.rs`：

1. `server.rs::active_drawing_solid`：**只**被 `resolve_drawing_request` 调用（`POST /api/export/drawing_dxf|svg`）；
   返回类型从 `Option` 变成 `Result`，成功路径在 analytic 句柄上返回**同一个** `BRepSolid`，失败路径的 409
   文案带上了原因。无头模式（`dispatch_http`）的路由表、鉴权、SSE、锁粒度、端口/会话发现代码零改动。
2. `cli/selection.rs::measure`：只把 `--faces` 分支从"写死 501"换成"调 MCP 工具"，`--from/--to` 分支与退出码
   映射表（0/2/3/4/5）零改动；`measure` 的 `usage` **恢复成完整的一行**（`--from/--to | --faces`，与
   `docs/CLI.md` 逐字一致，见 §4.3.4）。

证据：`cargo test -j 1 -p aether-app` 全绿（含 `wp_w10_cli_core` / `wp_w10_cli_delivery` / `wp_w10_cli_docs` /
`golden_cad_benchmarks` / `spec_parameterization_eval` / `occt_mcp_smoke` 其余用例），且 `--no-default-features`
的 `clippy` 与 `aether-kernel`/`aether-mcp` 默认套件全绿。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点（`not_covered` = 7）

| # | 项 | 性质 | 证据 / 现状 | 建议路由 |
|---|---|---|---|---|
| 1 | **`OPEN-TESS-01`（Lead 已立独立跟踪项）**：滚动球圆角的三面交汇处（球面角片）在本仓库的精确细分器里被错误裁剪，导致重建体的散度积分体积偏低 | **已知缺陷 + 绊线（非本 WP 写域）** | 实测两点：① 100×80×50、12 边全 R1：OCCT **399803.905545** vs 重建 **395004.335091**（**1.2005 %**）；② 20×20×10、12 边全 R2：OCCT **3839.032405** vs 重建 **3503.471298**（**8.7408 %**）；**单条边** R2 圆角（无球面角片）两者**完全相同**：**399931.327412 = 399931.327412**（相对误差 0）。⇒ `exact_tessellator` 对**被裁剪球面**的三角化有问题（不在本 WP 写域）。处置：`verify_drafting_solid` 的 **20 % 是临时失效护栏，不是精度承诺**；`rebuilt_volume_mm3` / `backend_volume_mm3` 两个字段**都对外公开**（`DraftingBrepContract`）；新增**绊线用例 `known_fillet_tessellation_defect_is_still_bounded_and_tracked`**（`auto_kernel.rs`，OCCT 侧）断言缺陷**仍然存在**（R1 相对误差 **> 1e-3**、R2 **> 1e-2**）且两个体积字段都可见——**修好那天这条测试必须变红**，据此把护栏收回 `1e-6` 并关闭 `OPEN-TESS-01`；曲线/曲面/IGES/平面区剖面**不读这个体积** | **`OPEN-TESS-01`**：单开工作包修 `aether-kernel::exact_tessellator`，修完收紧护栏到 `1e-6` |
| 2 | **倒角/抽壳/齿轮/导入 STEP 四类实体的四条命令未逐一实跑** | `not_covered` | 通道是同一条 `drafting_solid` → `exact_brep` 路径，且 `BREP_WITH_VOIDS`（抽壳）有单测；但本机只对 R1 盒做了端到端四条命令 | 建议 Lead 在 Wave 2 门禁脚本里补 4 条 fixture |
| 3 | **HLR 遮挡（QI）仍用三角形射线**，不是 OCCT 的 `IntCurvesFace_ShapeIntersector` | 设计取舍（诚实披露） | 曲线/曲面是精确的（`exact_brep`）；可见/隐藏判定在 0.05 mm 弦差网格上做射线，与 analytic 句柄走的是**同一条** QI 代码。计划 §4(c) 提到 `IntCurvesFace_ShapeIntersector`，但 WP-18.1 的 5 个入口里没有它，本 WP 按"不写 C++"约束不新增 FFI | 若要 OCCT 原生遮挡，需 WP-18.1 追加一个 FFI 入口（下一轮） |
| 4 | **`docs/cli_parity.json` 的 3 处旧口径 + 2 个测试文件的模块文档** | `not_covered`（**写域外，已按 Lead 约束 #5 一次性列出**，见 §4.6） | `cli_parity.json:426/564` 仍说"`--faces` 会显式拒绝"（**这句话现在是错的**）；`:552` 不完整；`wp_w10_cli_selection.rs:13` 与 `wp_k5_default_occt.rs:20` 的模块注释仍写"必须拒绝"。`docs/CLI.md` 本身已在授权下改成与二进制一致（§4.3.4） | **需要 Lead 授权一次**：json 3 个 reason 字符串 + 2 行注释 |
| 5 | **B 样条裁剪面在 IGES 里没有 144** | 设计取舍（诚实披露） | 单条复合曲线（126）只能表达"线+圆锥曲线"段；遇到 B 样条裁剪边时，该面写 128 + 各边 126，但**不写 144**，并在 `unavailable["igs_trim"]` 里点名。R1 盒的 26 个面全部有 144 | 后续若需要完整 141/142/143 拓扑，属新 WP |
| 6 | **`HlrCurve2D::Arc` 是 `pub` 枚举的新变体** | 兼容性提示 | 仓库内只有 `hlr_drafting` 与 `aether-kernel/tests/wp_d4_drawing.rs` 使用该枚举（后者只构造 `Circle`/`Ellipse`，非穷尽匹配不受影响）；已实测全仓 clippy/test 绿。若下游有穷尽 `match`，需要加一条 `Arc` 分支 | 无（记录在案） |
| 7 | **UI 的 `context.faces.minDistance` 仍是 `pending`** | 能力交接（非内核缺口） | 内核自本 WP 起已具备面-面最小距离（`min_distance_subshapes` + MCP `aether_measure_spatial_distance.face_a/face_b` + CLI `measure --faces`）；`apps/workbench-ui` 的 G3 测量命令接线属前端写域，本 WP 禁改 | **WP-20.4 / WP-23.3 之一**（内核对齐，UI 待接） |

**需要 Lead 决策的还有两条（非 `not_covered`，属交接口径）**

1. **曲率符号口径**：`surface_analysis` 直接沿用 WP-18.1 FIX-A 的口径（`normal` 背离材料；`kmax/kmin/H` 为工程号
   凸正腔负；`K` 与朝向无关），**不要二次取反**（已在 `wp_18_2_m17_channel_tests` 里用 R2 凸圆角 `+0.5` 钉住）。
2. **`drafting_solid` 的体积自证阈值 = 20 %（临时失效护栏，不是精度承诺）**：`OPEN-TESS-01` 未修期间，这个 20 %
   只用于抓丢壳/翻面/错体（那类错误是数十个百分点），实测的既有缺陷是 **1.2005 %** 与 **8.7408 %**；`1e-6` 才是
   修好后的目标值。同时把实测对写进契约事实（`rebuilt_volume_mm3` / `backend_volume_mm3` 两个字段都**对外可见**），
   并由绊线用例 `known_fillet_tessellation_defect_is_still_bounded_and_tracked` 在修好那天**强制变红**，据此收紧护栏
   并关闭 `OPEN-TESS-01`。**四个要素（临时护栏 / 非精度承诺 / `OPEN-TESS-01` / 修好收回 `1e-6`）在同一段里写死**，
   代码注释与本文档口径一致。

---

### 附：本报告引用的原始日志

`raw/baseline_{drawing_svg,hlr_svg,igs,measure_faces}.log`、`raw/post_fix_{drawing_svg.svg,hlr.svg,part.igs,measure_script.log}`、
`raw/fixture_r1_box.aether`、`raw/gate_{fmt,clippy_default,clippy_no_default,test_kernel,test_mcp,test_app}.log`。
