# WP-D4 报告 — 2D 图纸闭环（M06 / A11）

- 分支：`task/WP-D4`（worktree `G:/newcad/.worktrees/WP-D4`）
- 提交：`1c04a74`（内核 HLR 曲线 + 尺寸源匹配 + 图纸 DXF/SVG）、`f55d282`（HTTP 图纸通道 + 摘要/拒绝）、`153f3ac`/`ef72338`（merge master）、`b0b4a27`（证据包）、`bf1dbe7`（收尾 merge master `b2cd361`，含审查修复）、`1105e37`（merge master `ce63ed1`/WP-D5，`server.rs` 一组路由冲突按“都保留”解决）；收尾再次 `git merge master`。
- 基线（proven-red 用）：master `3e489d2`（worktree `G:/newcad/.worktrees/WP-D4-red`，detached HEAD；产品代码未改，只拷入基线探针）。
- 私有构建目标：`G:/newcad/target/wt/WP-D4`（基线 `G:/newcad/target/wt/WP-D4-red`）；cargo 一律 `-j 1`。
- 证据目录：`docs/evidence/waves/WP-D4/`（REPORT.md、proven_red.json、baseline 探针与日志、after_probe、green 日志、gate_s_case_draft.json）+ `docs/evidence/gate_s/case_change_records/WP-D4.json`
- 报数（V3 §1 口径）：**`fixed = 2`**（M06 真做出能力；A11 三项主症状已修——X/Y 向孔圆/曲边原生、三视图共享比例与投影对正、标题栏与摆放一致；两项表示粒度残余见 §5-3，不在 A11 主症状内）；**`resolved = 0`**（没有用“拒绝”消解任何一条；拒绝只出现在诚实路径：无尺寸源/尺寸源锚不住时显式 409）；**`not_covered = 0`**（WP-D4 行的 5 个动作全部交付；残余限制见 §5，均非 register 条目）。

## 1. 做了什么（逐条对应 WP-D4 动作 1–5）

| # | 动作 | 落地 |
|---|---|---|
| 1 | **尺寸源定义（`@param` + 草图约束，不是手写固定尺寸）** | 内核新增 `DimensionSeed` / `DimensionSeedSource::{Parameter, SketchDistance}` / `match_dimension_seeds(solid, seeds)`：从 3D B-Rep 独立测量候选量（三向 bbox 尺寸、轴对齐平行平面间隙、圆柱面直径/半径），把每个源值在 `1e-6` 内配对到真实测量；配不上的源进 `unmatched_seeds`，**绝不发明尺寸**（残留 `residual_mm` 随结果输出）。app 侧 `drawing_seeds_from_source` 解析加载源码：`@param` 长度值（mm/cm/m/inch 归一化）+ 平面草图 `distance(...)`/`dist_line(...)` 约束；角度等非长度源进 `skipped_sources` 显式披露。`POST /api/drawing/summary` 输出每个尺寸的 `label/kind/view/value_mm/measured_value_mm/residual_mm/source`。 |
| 2 | **图纸生成：视图 + 尺寸 + 标题栏 → DXF（DIMENSION/TEXT）/SVG** | `hlr_drafting.rs` 新增 A3 图纸：front/right/top 共享**一个标准比例**、第三角投影对正（front↔top 共 X，front↔right 共 Z）+ isometric 视图；尺寸按视图语义放置（水平/垂直/直径/半径，含引线、箭头、`group 42` 实际测量值、`%%c`/`R` 文本）；标题栏 180×40 mm（PART NAME / MATERIAL / DRAWING NO / SCALE 1:n / REV / DATE / UNITS+THIRD ANGLE，另加 `DIMENSIONS FROM MODEL SOURCE`）；`DIMENSION` 实体引用匿名块，`TEXT` 为标题栏/视图标签/剖视标签。产出的是 **DXF R2000 (AC1015) 子集**：`HEADER/TABLES/BLOCKS/ENTITIES/EOF` + `LINE/CIRCLE/ELLIPSE/TEXT/DIMENSION`/匿名尺寸块；**不写**实体句柄（group 5）、owner（group 330）、子类标记（group 100）。DIMENSION 定义点用固定约定：linear（70=0）`10`=尺寸线点、`13/14`=两条尺寸界线原点；diameter（70=3）`10`=圆上一点、`15`=圆心；radius（70=4）`10`=圆上一点、`15`=圆心、`40`=引线长度；精确测量值在 `42`，来源标签在 `1001/AETHER` XDATA。DXF 与 SVG 两个通道都出（`export_drawing_dxf` / `export_drawing_svg`）；PDF 未做（任务写“若可”，见 §5）。材料取自 workspace 密度赋值（无赋值时如实写 `UNSPECIFIED (DEFAULT STRUCTURAL STEEL 7850 kg/m^3 ASSUMED FOR MASS)`），日期只有请求提供才打印，否则 `NOT SPECIFIED`。 |
| 3 | **HLR 几何修复（A11 三项主症状已修；两项表示粒度残余见 §5）** | ①**曲面边/孔口圆**：从 `exact_brep` 的 `Circle/Ellipse/BSpline` 边采样→投影→2D 圆锥拟合；**全可见/全隐藏的闭合曲线**输出原生 `CIRCLE` / `ELLIPSE`，**部分可见或侧向的曲线回退为 Polyline 弦线**（实现中没有 `ARC` 实体，也**不写** ARC）；`start == end` 的圆边不再被“零长度丢弃”。②**X/Y 向孔圆**：不再只有 Z 轴圆柱被硬编码补 CIRCLE；每个沿视线方向的孔口都出圆。③**三视图固定偏移/视图不正**：改成共享比例 + 投影对正的 `ThreeViewLayout`；现在是**严格第三角**（top 在前视图**上方**，right 在其右侧），与标题栏打印的 `THIRD ANGLE` 一致（该一致性已被测试钉住）。附带修复：边缘朝向视线的闭合曲线投影成**单条直线**（不再被掠射噪声切成可见/隐藏碎片）；圆柱面内部参数环（非零件边）过滤掉；通孔两个孔口圆在投影中重合时去重为一个（所见即所得）。 |
| 4 | **剖视：一个 section view（截面线 + 剖面线）** | 内核 `section_view_2d(solid, axis, offset)`：三角形网格平面剖切→精确 2D 截面环（外边界 + 孔），app/图纸把它放进图纸并画 **45° 剖面线**（`SECTION_HATCH`）、截面轮廓（`SECTION_VIEW`）、父视图上的 **A-A 剖切线与 A 标记**（`SECTION_LINE`）、`SECTION A-A` 标签与剖切面位置文本。剖面默认切在 `section_axis` 方向的中截面，可由请求 `section_axis`/`section_offset_mm` 指定；**A-A 剖切线目前只在 `section_axis = 2`（Z 向）时绘制**，X/Y 向剖面只出剖视图与标签、不画剖切线（§5-8）。 |
| 5 | **Gate-S 用例草案 + case_change_record（不改 tools/gate_s/**）** | `docs/evidence/waves/WP-D4/gate_s_case_draft.json`：修改 `B-G-drawing-dims`（M06，从结构上无法带尺寸的 `hlr_dxf` 改到 `drawing_dxf`、oracle 用 `drawing_dim_values_1e6` 1e-6 真值）、修改 `C-AUDIT-A11-hlr-xhole`（期望圆数 2→1，解释通孔两孔口投影重合）、新增 3 条（section 剖视、X/Y/Z 三向孔口圆、无尺寸源拒绝）。`docs/evidence/gate_s/case_change_records/WP-D4.json` 同时提出 3 个新增断言类型（`drawing_dim_values_1e6`、`dxf_contains`、`export_error_contains`）及语义。**未改 `tools/gate_s/**`**（红线）。 |

## 2. 完成判据自检（命令 + 实测值）

| 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|
| `drawing_dims_match_3d_1e6` 绿 | 4 个尺寸 = 源 `@param` = 独立重测 3D 量，最大残差 0 ≤ 1e-6；参数 L 120→150 后图纸尺寸变 150 且 120 消失。app 端经 HTTP 同样验证（`/api/export/drawing_dxf` + `/api/drawing/summary`） | `cargo test -j 1 -p aether-kernel --test wp_d4_drawing drawing_dims_match_3d_1e6` / `-p aether-app --test wp_d4_drawing_export drawing_dims_match_3d_1e6_via_http` | **通过** |
| `dxf_has_dimension_and_text` 绿 | DXF `DIMENSION`=4（group 42 实测值 120/90/40/16）、`TEXT`=20（含 PART NAME: WP-D4-TEST-PLATE / MATERIAL / SCALE / DATE）。剖视按**实体数**计：`SECTION_HATCH` LINE=20、`SECTION_VIEW` LINE=158、`SECTION_LINE` LINE=1 + TEXT=2（字符串计数为 21/159/4，多出的是 LAYER 表定义）；SVG 通道 `circle`=3 / `text`=17 | `cargo test -j 1 -p aether-kernel --test wp_d4_drawing dxf_has_dimension_and_text` / app 同名 via_http | **通过** |
| `hlr_curved_edge_correct` 绿 | Y 向通孔：正视图 1 个原生圆 r=8（圆心 30,10）；X 向：右视图 1 个 r=6；Z 向：俯视图 1 个 r=5；45° **通孔**：俯视图 2 个原生椭圆（近孔口可见 / 远孔口隐藏），半轴均为 5.656854×4.0（解析 4/cos45°、4）；正视图中斜孔投影为线、**不**伪造椭圆 | `cargo test -j 1 -p aether-kernel --test wp_d4_drawing hlr_curved_edge_correct` | **通过** |
| `section_view_exists` 绿 | Z=15 剖切（100×70 带 D10 通孔）：**2 个精确截面环**，面积 6921.8 mm²（解析 7000−π·25=6921.4602，弦高误差 0.34）；图纸 DXF 含 `SECTION A-A`、`SECTION_HATCH` LINE 实体 ≥20、`SECTION_VIEW` LINE 实体 ≥50、`SECTION_LINE` LINE 实体 ≥1 + 2 个 A 标记 TEXT | `cargo test -j 1 -p aether-kernel --test wp_d4_drawing section_view_exists` | **通过** |
| A11 投影对正（附加守卫） | 三正交视图同一 scale；front/right 共享 Z（底边同 y）；front/top 共享 X（左边同 x）；right 在 front 右侧；**top 在 front 上方（第三角）**；且标题栏 `THIRD ANGLE` 与 `TOP VIEW` 标签 y 坐标高于 `FRONT VIEW` 由同一用例断言（符号与摆位一致，不再钉死错误摆位） | `cargo test -j 1 -p aether-kernel --test wp_d4_drawing view_layout_is_projection_aligned` | **通过** |
| 四条判据都有 proven-red（基线 master 红） | 有，见 §3：基线 `3e489d2` 上 5 条基线探针全部 FAILED（exit 101）：CIRCLE=1（只有 Z 硬编码补丁）、DIMENSION=0、TEXT=0、SECTION_*=0、无标题栏/视图标签 | `cargo test -j 1 -p aether-kernel --test zz_wp_d4_baseline_probe -- --nocapture`（基线 worktree） | **通过** |
| 既有测试一个不少 | 基线 kernel 套件 92 passed（WP-D3 报告口径）；本 WP 后 `-p aether-kernel` 全绿（见日志，0 failed），新增 6 条验收 + 2 条 lib 单测（view basis）；app 新增 4 条验收；未删除/skip/ignore 任何既有测试、未改任何既有断言的期望值 | `cargo test -j 1 -p aether-kernel` / `-p aether-app` | **通过（除一条 master 预存红，见 §5）** |
| `cargo test -j 1 -p aether-kernel -p aether-render -p aether-app` | 收尾合并树（含 master `ce63ed1`/WP-D5；merge `1105e37`）**全绿：52 个测试二进制 / 264 passed / 0 failed / exit 0**（含 WP-D4 新验收 6+4），见 `full_suite_final_green.txt`（见 §5-1 关于本轮中段 master 预存红的说明） | 见日志 | **通过** |
| fmt / clippy | `cargo fmt --all -- --check` exit 0；`cargo clippy -p aether-kernel -p aether-app --all-targets -- -D warnings`（见日志） | 见证据日志 | **通过** |

日志：`acceptance_kernel_green.txt`、`acceptance_app_green.txt`、`full_suite_final_green.txt`、`full_suite_skip_green.txt`、`full_suite_unfiltered.txt`（本轮中段、含当时 master 预存红的原始记录）、`fmt_check.txt`、`clippy.txt`、`after_probe.txt`、`proven_red_baseline_3e489d2.txt`。

## 3. proven-red（基线 commit / 用例 / 修复前输出）

| 用例 | 基线 | 红型 | 退出码 | 基线证据摘要 |
|---|---|---|---|---|
| `hlr_curved_edge_correct` | master `3e489d2` | 运行期 FAIL（master 公开 API 探针） | 101 | 同一 3 孔夹具：`DXF CIRCLE=1 LINE=153`；解析预期 3 个（Y/X/Z 各一）。master 只硬编码 Z 轴圆柱（`hlr_drafting.rs:295-310`），圆边 `start==end` 被丢弃 → X/Y 孔圆缺失 |
| `drawing_dims_match_3d_1e6` | master `3e489d2` | 运行期 FAIL | 101 | `DXF DIMENSION=0`：master 无尺寸源/测量/尺寸写出，不存在能等于 3D 测量（1e-6）的尺寸值 |
| `dxf_has_dimension_and_text` | master `3e489d2` | 运行期 FAIL | 101 | `DIMENSION=0 TEXT=0`（审计 E25/E26）；part name 无处出现 |
| `section_view_exists` | master `3e489d2` | 运行期 FAIL | 101 | 图纸 DXF `SECTION_HATCH=0 SECTION_VIEW=0 SECTION_LINE=0`；唯一剖切是独立 SVG（2,870 B，ANSI31），不属于任何图纸、无剖切线 |
| 投影对正/标题栏（A11 第 3 缺陷） | master `3e489d2` | 运行期 FAIL | 101 | `DRAWING_LABELS=0 TITLE_BLOCK=0`；三视图固定偏移、每视图独立缩放 |

> 说明：基线探针只用 master 上已存在的公开 API（`export_three_view_dxf` / `export_section_cut_svg`），不是“新测试在旧代码上编译不过”式伪红；原始日志 `proven_red_baseline_3e489d2.txt` 保存了全部 5 条 FAILED 输出与退出码。

## 4. 影响面

改动产品文件（3 个）+ 新增测试（2 个）+ 证据：
`crates/aether-kernel/src/hlr_drafting.rs`（HLR 曲线恢复/视图布局/尺寸源匹配/图纸与剖面写出，+约 2,300 行）、`crates/aether-app/src/server.rs`（`/api/export/drawing_dxf|drawing_svg`、`/api/drawing/summary`、尺寸源解析、显式 409），新增 `crates/aether-kernel/tests/wp_d4_drawing.rs`（6 条）、`crates/aether-app/tests/wp_d4_drawing_export.rs`（4 条），证据 `docs/evidence/waves/WP-D4/**`、`docs/evidence/gate_s/case_change_records/WP-D4.json`。

- **未碰契约**：`aether-contracts`、`docs/evidence/T15.0b_contract.md` 零改动。
- **未碰 `tools/gate_s/**`**（Gate-S 用例只以草案+case_change_record 形式提交）。
- **未改任何既有测试/断言/容差**；新增测试不动既有期望值。
- `Cargo.toml` / `Cargo.lock` 零改动（图纸实现放在本来就有 DXF/SVG writer 的 `hlr_drafting.rs`，app 直接调用，不新增依赖）。
- `aether-render/**` 未改：2D 工程图是矢量输出（DXF/SVG 文本），不需要 wgpu 光栅层；WP-D4 行的 scope 允许但不要求改它。此决定记录在此，供 Lead 复核。
- 既有 `hlr_dxf`/`hlr_svg` 通道（MCP manufacturing bundle）自动受益（曲线恢复 + 投影对正），其旧断言（CIRCLE≥1、含 layer 名、SVG 含 `<svg>`/`stroke-dasharray`）原样通过。

## 5. 未覆盖 / 限制 / 需要 Lead 决策

1. **master 预存红测试（已由 Lead 在 master `c85be59` 修复，不属 WP-D4）**：本轮中段 `cargo test -p aether-app --test occt_capability_eval` 的 `a_shell_that_changes_nothing_is_an_error_not_a_success` 曾红——测试断言 `error.to_lowercase().contains("collaps")`（`occt_capability_eval.rs:576`），而 WP-K5 follow-up 之后内核错误文本是 `shell: impossible thickness: ...`（`healing.rs:742` / `kernel-occt/features.rs:735`）。证明其非 WP-D4 引入：`git diff master -- <这4个文件>` 为空，且 master tip 同时含两段文本。Lead 随后以 `c85be59 fix(kernel): restore 'collapse' wording ...` 在 master 修复；WP-D4 合并该提交后三 crate 套件**全绿：52 个测试二进制 / 264 passed / 0 failed**（`full_suite_final_green.txt`；259 是合并 WP-D5 前的计数，WP-D5 自带 +5 测试），无需任何 skip。
2. **审查提出的“两条未解释隐藏椭圆”——已定位为夹具 bug，不是内核泄漏**：`create_cylinder(radius, height, center, axis)` 的 `center` 是圆柱**底面中心**，原“45° 通孔”夹具从板中面开始，实际是**从板内开始的盲孔**；因此它只有 1 个真实出口椭圆，另两条 HIDDEN_DASHED 椭圆是**盲孔平底环**（真实隐藏边，中心 (50,35)/(50,15)，半轴 4.0×2.828）。已把夹具改成真正通孔（底面移到板下方、高度 200），俯视图现在给出**2 个**原生椭圆：近孔口可见 + 远孔口隐藏，与原审查中“斜孔第二出口椭圆未做”的表述一并撤销（该项不是内核缺陷）。广义内部参数环过滤（对所有闭合曲线类型、严格位于圆柱面轴向区间内部才过滤）保留，用于真正的 seam ring 泄漏。
3. **A11 表示粒度残余（2 项，不阻塞主症状）**：①球/锥/环面 silhouette 未生成（圆柱孔口/圆柱轮廓/斜孔出口已修）；②部分可见或侧向的闭合曲线回退为 Polyline 弦线，且没有 `ARC` 实体（原生实体只覆盖全可见/全隐藏闭合曲线）。
4. **剖视轮廓精度 = 交付三角网格精度**：平面剖切对平面精确；圆柱孔的切口是 32 面多边形，面积弦高误差 <0.5%（实测 6921.8 vs 解析 6921.4602）。未做基于 exact 曲线的解析切口。
5. **PDF 未实现**（任务写“若可”）：DXF 与 SVG 两个通道已交付；PDF 需要另一套字体/路径嵌入，不在本轮判据内。
6. **尺寸源边界与 provenance 风险（范围声明）**：特征参数只有在能从 3D 测量（bbox/平面间隙/圆柱半径）对应时才会出尺寸；没有 2D 挂靠的特征参数（阵列间距之外的复杂参数、角度等）在 `/api/drawing/summary` 的 `unmatched_seeds`/`skipped_sources` 里显式列出，不静默丢。**匹配只按数值**：数值撞车时会“张冠李戴”——审查实测把未使用的 `param unused_note = 40.0mm` 配到板厚 40 上并以 `unused_note` 出现在 summary（数值真实、不造假，但 provenance 可能不是设计意图）。当前以 `label` 保留源名、以 `measured_value_mm`/`residual_mm` 保证数值真实；更强的归属（按几何位置/草图实体绑定）未做。
7. **草图约束只作尺寸源，不驱动几何**：`SKETCH_AND_PARAM_PLATE` 的 plan 尺寸来自草图 `distance` 约束，但几何仍由 `box()` 生成；把 `distance(p0,p1,120.0)` 改成 130 不会改变 3D 模型（130 进 `unmatched_seeds`、拒绝出该尺寸——这是诚实的）。根因在既有 evaluator：`solve_module_sketches` 忽略求解结果（`let _res = solver.solve(...)`，`crates/aether-lang/src/evaluator.rs` 附近），超出 WP-D4 写范围。尺寸源本身是真实的（约束值被匹配到实测 3D 尺寸，residual=0），不是硬编码。
8. **`section_axis != 2` 不画 A-A 剖切线**：X/Y 向剖面只出剖视图/标签，`cut_line` 仅在 Z 向生成（默认与测试只用 Z 向）。
9. **SECTION_* 报数口径**：REPORT/after_probe 同时给出实体数与字符串出现次数；字符串计数含 LAYER 表定义（+1），因此 `21/159/4` ↔ 实体 `20/158/(1 LINE + 2 TEXT)`。判据测试已改为**按实体记录计数**（`0\nLINE\n8\n<layer>\n`），不再依赖字符串次数过阈值。
10. **Gate-S 用例面（审查意见一并记录）**：`B-G-drawing-dims` 从冻结的 `hlr_dxf` 迁到 `drawing_dxf` 是必要的（`hlr_dxf` 拿不到源码、结构上无尺寸源），但把真实语料 `gbx45_housing.aether` 换成合成小板降低了覆盖面——草案另加一条 housing 冒烟用例（只断言 ≥1 尺寸 + 2xx，数值 oracle 留给门禁 owner 实测钉值）；`C-AUDIT-A11-hlr-xhole` 的 2→1 是“通孔两孔口投影重合”的去重设计选择（基线 0 在 2/1 下都红），草案已写明 rationale，并建议后续加“圆心/半径正确”的断言类型，而不是只降计数。
