# WP-I7 独立审查

> 审查者：独立审查代理 rev-i7（无实现记忆；只以仓库证据、闭环复跑与独立交叉验证为据）
> 日期：2026-12-07 18:20–19:05（+08:00）｜审查对象：merge `3f463bf`｜复跑基线：master `875d667`
> 环境：`CARGO_TARGET_DIR=G:/newcad/target`、`OCCT_ROOT=…/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`RUST_TEST_THREADS=1`、`cargo -j 1`、PATH/TMP 与仓库门禁脚本一致
> 红线遵守：本审只新增本文件；未修改产品代码/测试/其它证据，未做 checkout/reset/stash/rebase。为独立验证展开图 DXF 曾在 `target/tmp` 建一次性脚手架（已删除）；终态 `git status` 除 Lead 正在产出的未跟踪门禁目录 `docs/evidence/waves/W6b|W6c/` 外无本审产生的改动。

## 审查对象与基线

- **合并提交**：`3f463bf`（"merge task/WP-I7 into master"），`+3004/−59` / 20 文件。分支 `task/WP-I7` 的 7 个 first-parent commit：`7643b96`（精确 L 折弯 B-Rep）→ `40cf507`（真 K 因子展开 + shop DXF + flange API）→ `551ea14`（merge master `5841352`）→ `b3042da`（proven-red + green 日志）→ `037601f`（rustfmt/REPORT/Gate-S 草案）→ `17ed047`（merge master `26bde6c`，含 `567fba7`）→ `7465c16`（clippy 修复 + REPORT 更新）。与任务书"7 个 commit、+3004 行"一致。
- **计划判据**：`docs/NEXT_ROUND_PLAN_V3.md:160`（任务书称第 153 行；当前文件实际第 160 行，判据名/scope 列一致）`sheetmetal_unfold_matches_closed_form`，scope `assembly crate`。
- **proven-red 基线**：master `5841352`；修复判据提交 `40cf507`。
- **实际写入范围**：`crates/aether-assembly/src/{sheetmetal,sheetmetal_3d,sheetmetal_dxf}.rs` + **新增 `crates/aether-kernel/src/sheetmetal.rs`（879 行）** 并在 `crates/aether-kernel/src/lib.rs` 注册 + 两个集成测试文件；未触碰 `aether-contracts`/`aether-app`/`tools/gate_s`（`git diff 86e688f 3f463bf --stat` 核对，无 `tools/`、无 `aether-contracts`、无 `crates/aether-app/src`）。内核模块超出计划所写 scope，报告 §4 已披露（见 B5）。
- **复跑基线**：`875d667`（本审复跑时的 master）。`git diff 3f463bf..875d667 -- crates/aether-assembly crates/aether-kernel/src crates/aether-kernel/tests crates/aether-app/src apps` 为空；其后 master 只多了 Lead 的门禁修复提交（`.gitattributes`、`tools/lead_gate/gates.sh`、`aether-kernel-occt/tests/*` 的 feature 门控），WP-I7 产品代码未被后续提交改动。
- **proven-red 真实性**：基线 worktree 只拷入判据测试文件、不动产品代码。我用 `git show 5841352:…` 逐项核对测试引用 API 在基线均已存在（`BRepSolid.{exact_brep,volume_mm3,surface_area_mm2,is_watertight,faces}`、`SheetMetalRule` 5 字段、`build_folded_3d_base`/`unfold_to_flat_pattern`/`export_to_laser_dxf`、`StepPart21Writer::new`/`compile_brep_solid_to_stp_string`、`AnalyticalSurface::Cylinder`、`SheetMetalFlatPattern` 字段），故基线红是运行期断言失败（`proven_red_baseline_wp_i7_sheetmetal.txt`：exit 101，2 passed / 3 failed），不是编译错误——"只拷测试文件"的 proven-red 成立。

## 逐条核对表（声明 → 证据位置 → 判定）

| # | 核对项 | 声明（实现/报告） | 证据位置 | 判定 |
|---|---|---|---|---|
| 1 | 判据真实性（闭式解独立交叉验证） | 展开长 `L = leg_a + leg_b + BA`，`BA = θ(r+Kt)`（DIN 6935 / ISO 10135）；测试用独立闭式公式 | 测试 `crates/aether-assembly/tests/wp_i7_sheetmetal.rs:50-53`（**硬编码** `FRAC_PI_2*(2.5+0.42*2.0)`，不调用库函数）、`:69`、`:73-87`（实测取展开轮廓 Y 跨度）；第二组 135°/K=0.33 `:110-131`；折弯几何闭式 `crates/aether-kernel/src/sheetmetal.rs:150-175`；独立几何交叉验证 `:840-855`（精确镶嵌器的 Gauss/散度积分体积 vs 闭式，1e-9） | **成立**（表面积/质心未被独立几何验证，见 §①） |
| 2 | 数字可复算 | BA 5.246459731494954、展开 130.246459731494951、V 20879.645943005144、S 21721.637091580273、STEP 31632 B、DXF 5935 B/3×DIMENSION | REPORT §2/§3 对照 `green_wp_i7_sheetmetal*.txt`、`proven_red.json`；本审复跑逐项同值；独立 Python 重算同值；DXF 用**独立解析器**反读（见 §②） | **成立** |
| 3 | 回归嫌疑（WP-S4） | master `5841352` 红、`567fba7` 修复、当前全绿 | `master_regression_5841352_wp_s4_failed.txt` / `preWP-K11_aaf2bcf_wp_s4_green.txt`；`git show -1 --parents 5841352` = merge(`aaf2bcf`,`178f41e`)；`git show --stat 567fba7`；W6b `TEST_DEFAULT_OCCT=0`（`wp_s4_invariants` 12/12）；本审复跑 10/10 | **排除（非 WP-I7；修复已在 master）** |
| 4 | 诚实性（fixed/resolved/not_covered） | fixed=3、resolved=1、not_covered=3 | `REPORT.md:6-8`、§5；`proven_red.json` | **形式成立；未支持项清单不完整、能力口径偏宽（B3）** |
| 5 | Gate-S 草案 schema / 聚合 / 判 lie / case_change_record | 3 条草案 + case_change_record，声明 blocked | `docs/evidence/waves/WP-I7/cases/wp_i7_sheetmetal.json`、`docs/evidence/gate_s/case_change_records/WP-I7.json`、`tools/gate_s/model.py:1486-1493` | **草案不可加载（与"blocked"声明一致）；record 需补全（B2）** |
| 6 | 实测复跑（默认 + analytic） | 判据测试 + 默认套件 | 本审命令与输出见"实测复跑"节；W6b `TEST_DEFAULT_OCCT=0`；W6c `TEST_ANALYTIC=0`（analytic 全绿，含本 WP 5/5 + 4/4） | **成立** |
| 7 | 许可证/来源（第三方数据/模板） | 自造 | `git show --stat 86e688f 3f463bf` 只新增源码/证据；DXF 为手写生成器（`sheetmetal_dxf.rs`），无模板/fixture；无外部资产/二进制 | **成立（无第三方内容）** |

### ① 判据真实性：闭式解与独立交叉验证

- **公式独立**：判据测试自己写闭式（`reference_bend_allowance()` 硬编码 `FRAC_PI_2*(2.5+0.42*2.0)`，`expected_developed = 100 + 25 + ba`），**没有调用** `SheetMetalRule::bend_allowance` 或 `SheetMetalBendSpec::bend_allowance_mm`；被测展开长度取返回的展开轮廓 bbox 的 Y 跨度，不是回读被测函数。第二组换 K=0.33 且角度 135°，排除"恰好对上某一个常数"。
- **几何独立**：折弯体的体积闭式不是被"复述"——`exact_tessellator` 对每个解析面做积分（平面用精确环面积，曲面用 `gauss_curved_uv_tri_volume`，`crates/aether-kernel/src/exact_tessellator.rs:1917-1922,2041-2045`），内核单测把该**几何积分体积**与闭式比到 1e-9（`sheetmetal.rs:840-855`）。如果 B-Rep 的直边/圆弧长度与 spec 不一致，该体积就会偏离。因此"体积=闭式"有真实几何背书。
- **强度折扣（不构成造假，但需知道）**：`build_l_bend_solid` 把 `solid.volume_mm3/surface_area_mm2/center_of_mass` **覆盖**为闭式（`crates/aether-kernel/src/sheetmetal.rs:699-703`），`build_exact_single_bend` 又重述一次（`crates/aether-assembly/src/sheetmetal_3d.rs:108-112`）。所以 assembly 级对照（`tests/wp_i7_sheetmetal.rs:188-201`）本质是"闭式 vs 闭式"，真正的几何验证在内核单测，且**只验体积，未验表面积/质心**。
- **本审追加的独立验证**：用 WP-D6 的独立 DXF 解析器（不同工作包实现，`aether_kernel::dxf_import`）反读 WP-I7 生成的展开图 DXF：AC1015、`$INSUNITS=4`(mm, declared)；`CUT_OUTER` 层过滤后得到 **1 个闭合环**，bbox `[0,−30.24646]…[80,100]`（展开长 130.24646 = 闭式）、面积 **10419.7168 mm²**、周长 420.49292、闭合残差 **0**。即"展开长度"同时也由**出货 DXF 的几何**独立证实，不只依赖内存轮廓。不做层过滤时解析器按预期拒绝（折弯线/尺寸线是开放链，属图纸注记而非轮廓），行为一致。

### ② 数字可复算

- 所有关键数字都在本审复跑输出中逐位重现（§实测复跑表）：BA=5.246459731494954、展开=130.246459731494951、第二组=132.445574589007805、V=20879.645943005、S=21721.637091580、STEP 31632 B（MANIFOLD=1/FACETED=0/CYLINDRICAL=2/ADVANCED_FACE=10）、DXF 5935 B（DIMENSION=3、BEND LINE=1、bend 层 LINE=3）；用 Python 按闭式独立重算得到同样的位数（含旧式错误值 125.74645973149495，与 proven-red 实测一致，短 4.5 mm=r+t）。
- 独立 DXF 反读（§①末条）给出 80×130.24646 的外形与 10419.7168 mm² 面积，把"展开长度"落到出货几何上。

### ③ WP-S4 回归核查（重点）

- **归属**：`5841352` 是 merge commit，parents = `aaf2bcf`（WP-K11 合入前的 master，`preWP-K11_aaf2bcf_wp_s4_green.txt` 显示 `wp_s4_invariants` 10/10 绿）与 `178f41e`（WP-K11 tip）。该合并的唯一增量就是 WP-K11，因此 chamfer 体积测量回归（实测 19.086 mm³ vs 闭式 200，见 `master_regression_5841352_wp_s4_failed.txt`）由 **WP-K11 的布尔/镶嵌复用改动**引入，不是 WP-I7。
- **修复**：`567fba7 fix(kernel): guard WP-K11 boolean tessellation reuse so internal bounds stay unchanged on >16.2mm arcs`（`tessellator.rs` +66/−8）在 master 上，且是 `26bde6c` 的父、由 `17ed047` 合入 WP-I7 分支，最终 `3f463bf` 已含该修复（`git merge-base --is-ancestor 567fba7 3f463bf` = true）。
- **当前状态**：W6b 门禁（master `ae127a2`）`TEST_DEFAULT_OCCT=0`，其中 `wp_s4_invariants` **12 passed / 0 failed**；本审在 `875d667` 复跑 `cargo test -p aether-lang --test wp_s4_invariants` = **10 passed / 0 failed**（纯 Rust 配置下 2 个 `#[cfg(feature="occt")]` 用例被跳过；含此前红的 `chamfer_volume_change_sign_is_correct`）。→ **WP-S4 当前无红**。
- **证据卫生缺陷（B1）**：已入库的 `suite_summary_lang_after_merge.txt` 第 11–12 行仍记录 `chamfer_volume_change_sign_is_correct ... FAILED`（该摘要是分支 tip `551ea14` 合入"带病的" master `5841352` 时的，早于 `567fba7`）；REPORT §2 第 5 行的"0 failed"绿色声明引用 `wp_i7_postmerge.log`，而该日志只存在于**未入库**的 `target/tmp/wp_i7_postmerge.log`（UTF-16LE，61740 B；52 条 `test result:` 全为 0 failed，含 `wp_s4_invariants` 10/10）。REPORT §5.1 已解释修复，但证据包本身无法自证。→ 见 B1。

### ④ 诚实性：fixed / resolved / not_covered

- 形式齐备：`REPORT.md:6-8` 明列 **fixed=3 / resolved=1 / not_covered=3**，§5 给出 3 条未覆盖并附风险。3 条 not_covered 全部属实：DSL/产品通道未接线（`crates/aether-lang/src/evaluator.rs:2376-2384` 仍显式 `Err`）、Gate-S 不可执行、多折弯精确 B-Rep 未做。
- **但能力口径偏宽**："钣金能力已真实落地"（§1 标题/给 Lead 的一句话）需限定为**单直折弯**：
  - 产品级 API `sheetmetal_flange(thickness, length, r, θ, K)` 是**对称 L 件**（两腿均 `length`、带宽=`length`，`crates/aether-assembly/src/sheetmetal.rs:17-21,107-134`），不能表达独立两腿/带宽/孔；精确路径只对"1 个折弯且无孔"生效（`sheetmetal_3d.rs:45-47`），多折弯/带孔仍走 loft。
  - **未写清的未支持项**：回弹（springback）未建模；变半径折弯不支持（每折弯单一半径）；`SheetMetalRule.relief_width_mm/relief_depth_mm` 字段存在但展开/DXF **完全未使用**（即无角部让位），`flat_pattern_of` 还把 relief 置 0；180° 折弯通过参数校验但精确几何未测；**多折弯展开轮廓始终是外接矩形**（`unfold_to_flat_pattern` 固定 4 角点，`sheetmetal_3d.rs:275-287`），故"K 因子展开对多折弯同样成立"只是每折弯的 BA 算术，不是真实多折弯展开。
- 语义变更披露：`EdgeFlangeSpec.length_mm` 由"含折弯外形长"改为"切点到翼缘端直边"，REPORT §4 明列"需审查"；旧测试对该数值不敏感（我核过唯一外部调用 `crates/aether-app/tests/capability_boundary_eval.rs` 只断言 bbox_z>20，仍绿）。

### ⑤ Gate-S 草案是否符合 schema / 聚合逻辑

- 用 `tools/gate_s/model.py` 的 loader 实测：`model.load_cases('docs/evidence/waves/WP-I7/cases')` → `ValueError: … unknown expectation key(s): sheetmetal_unfold_matches_closed_form`。逐案：case1 已知断言 **0**/未知 1；case2 已知 `step_contains`/未知 6（`step_forbids, step_surface_count, solid_cylinder_radii_mm, volume_closed_form_mm3, surface_area_closed_form_mm2, rel_tol`）；case3 已知 0/未知 4（`dxf_dimension_count, dxf_bend_line_count, dxf_bend_line_label, dxf_bytes_gt`）。`steps` 用的是 `op: "plumbing_note"`，driver 无此 op。→ **草案当前不可加载**；这与草案自述（`channel_status=blocked_on_product_channel`、record 写"DRAFT / blocked on a product channel"）以及"未改 `tools/gate_s/**`"红线一致，不是造假。且 loader 是 **fail-closed**（未知键直接抛错），不存在"静默通过"的 lie 风险。
- **case_change_record 一致性**：ids、期望值（130.24645973149495 / 20879.645943005144 / 21721.637091580273）、标注 `BEND LINE UP 90.0 DEG R2.5` 与草案逐项一致；`no_existing_case_changed` 的两条（`C-AUDIT-S10-unfold`、`B-J-dxf-empty`）确未被 WP-I7 改动。
- **record 不完整（B2）**：`assertion_kinds_needed` 只列了 4 项（`sheetmetal_unfold_matches_closed_form`、`dxf_dimension_count`、`dxf_bend_line_count`、"step_surface_count + step_forbids"），草案实际需要 **11 个**仪器不认识的 expect 键（上述 11 个，含 `rel_tol`）才能加载；激活清单不完整。
- **判 lie 强度**：草案的头部断言是"产品上报的展开长 vs 闭式值"——谎报实现可以回填这个数；比 cargo 判据测试（量的是轮廓几何）弱。建议激活时改为**从 DXF/轮廓几何测**展开长（本审已证明可用仓库自己的 `dxf_import` 做到），`dxf_dimension_count` 也宜配合 DXF 结构校验（现在只数 `0\nDIMENSION\n` 子串）。现有 Gate-S 对 M13 的覆盖只有拒绝型用例（`C-AUDIT-S10-unfold`、`B-J-dxf-empty`），确实不能见证新能力——not_covered #3 的措辞准确。

## 实测复跑（含 WP-S4 回归核查结论）

环境统一：`export PATH=/c/Users/zsfzr/.cargo/bin:$PATH; TMP=target\tmp; OCCT_ROOT=…/occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD; RUST_TEST_THREADS=1; CARGO_TARGET_DIR=G:/newcad/target`，全部 `cargo -j 1`；复跑时 HEAD=`875d667`。

| 命令 | 关键结果 |
|---|---|
| `cargo test -j 1 -p aether-assembly --test wp_i7_sheetmetal -- --nocapture` | **5 passed / 0 failed**。BA=5.246459731494954；developed 闭式=130.246459731494951，实测=130.246459731494951；第二组 132.445574589007805（同值）；圆柱面 [2.5, 4.5]；V=20879.645943005、S=21721.637091580；STEP `MANIFOLD_SOLID_BREP=1, FACETED_BREP=0, CYLINDRICAL_SURFACE=2, ADVANCED_FACE=10, bytes=31632`；DXF 5935 B、DIMENSION=3、BEND LINE=1、bend 层 LINE=3 |
| `cargo test -j 1 -p aether-assembly --test wp_i7_sheetmetal_feature` | **4 passed / 0 failed**（`unfold_dxf` 上报 130.246459731494951） |
| `cargo test -j 1 -p aether-kernel --lib sheetmetal` | **3 passed / 0 failed**（BA 闭式、精确 B-Rep 体积=闭式、非法参数 Err） |
| `cargo test -j 1 -p aether-assembly --no-default-features --test wp_i7_sheetmetal` / `…_feature` | **5/5、4/4**（analytic 配置；W6b 的 `cargo test --workspace --no-default-features` 中同为 5/5、4/4） |
| `cargo test -j 1 -p aether-lang --test wp_s4_invariants` | **10 passed / 0 failed**（含 `chamfer_volume_change_sign_is_correct`） |
| 独立 DXF 反读（`aether_kernel::dxf_import`，临时脚手架已删） | AC1015 / units=mm(declared)；CUT_OUTER 1 closed loop；bbox `[0,−30.24646]…[80,100]`、area 10419.7168、perimeter 420.49292、closure_gap=0；无层过滤时按预期拒绝（开放链） |

**数字复算（Python 独立算出，与实现/日志逐位一致）**：`BA=π/2·(2.5+0.42·2)=5.2464597314949541`；`L=100+25+BA=130.24645973149495`；`BA₂=0.75π·(2.5+0.33·2)=7.4455745890078102`、`L₂=132.4455745890078`；`A=2·125+(π/4)(4.5²−2.5²)=260.9955742875643`、`V=A·80=20879.645943005144`、`S=2A+80·(200+50+4+(π/2)·7)=21721.637091580273`；旧式 `100+(25−2.5−2)+BA=125.74645973149495`（=proven-red 实测，短 4.5 mm）。DXF 面积 10419.7168=80·130.24646。

**W6 / W6b / W6c 门禁上下文（均非 WP-I7 引入）**：
- W6（HEAD `3f463bf`）：`TEST_DEFAULT_OCCT` 红 = WP-D6 的 `l_shape.dxf` fixture 在 `core.autocrlf=true` 下被检出为 CRLF，而 `wp_d6_dxf_iges_import.rs:372` 用 LF 锚点做 `replace`（我核到 `git ls-files --eol` 当时为 `i/lf w/crlf`）；`TEST_ANALYTIC` 红 = `aether-kernel-occt` 集成测试未 feature 门控（`wp_k4_fillet_preview.rs` 等 E0599）。两者都不在 WP-I7 的改动面内；Lead 已在 `ae127a2` 修复（fixtures `-text`、8 个 occt 测试加 `#![cfg(feature="occt")]`、`gates.sh` 的 tee 问题），并保留 W6 红日志作 triage。
- W6b（HEAD `ae127a2`）：`FMT=0, CLIPPY_DEFAULT_OCCT=0, CLIPPY_ANALYTIC=0, DOCS_GATE=0, TEST_DEFAULT_OCCT=0, TEST_OCCT_CRATES=0`；**默认套件含本 WP `wp_i7_sheetmetal` 5/5、`wp_i7_sheetmetal_feature` 4/4、`wp_s4_invariants` 12/12**。`TEST_ANALYTIC=101` 仅因 `aether-kernel-occt/tests/fatal_defects.rs` 仍缺 `#![cfg(feature="occt")]`（analytic 下 12 failed，且 cargo fail-fast 使其后 `aether-lang` 等未跑 → `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=49`）；这仍是同一类门禁集成缺陷，Lead 已在 `875d667` 补齐并重跑 W6c。
- W6c（HEAD `875d667`，Lead 补齐剩余 occt 测试 feature 门控后的重跑，已出摘要）：`FMT=0, CLIPPY_DEFAULT_OCCT=0, CLIPPY_ANALYTIC=0, DOCS_GATE=0, TEST_DEFAULT_OCCT=0, TEST_ANALYTIC=0, TEST_OCCT_CRATES=0` —— **三套构建全绿，WP-S4 与 WP-I7 在 analytic 名单内也全部通过**。`ALL_GATES=0` 仅因 `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=63`：W0 冻结的 241 个"解析名"里有 63 个是 `aether-kernel-occt` 的集成测试名，被这次 feature 门控后不再出现在 analytic 构建（`TESTNAME_MISSING_OCCT_IN_DEFAULT=0`，它们在默认构建仍在跑）——属**门禁台账口径**问题，不是测试失败，也不是 WP-I7 引入。

## 阻塞项

**B1【建议】证据包内部矛盾 / 绿色声明不可从证据包复现。** `suite_summary_lang_after_merge.txt:11-12` 仍是修复前的 WP-S4 FAILED 摘要（tip `551ea14` 合入带病 master `5841352` 时），而 REPORT §2 第 5 行的"0 failed"引用未入库的 `target/tmp/wp_i7_postmerge.log`。产品/回归状态本身没问题（W6b 与本审复跑均绿），但审计者无法仅凭 wave 证据包复核。建议：把 post-fix 复跑日志入库（或改引 W6b/W6c），并在旧摘要处加一行"pre-567fba7/已过时"注解。

**B2【建议】Gate-S `case_change_record` 的激活清单不完整。** `assertion_kinds_needed` 只列 4 类，草案实际需要 11 个仪器未知的 expect 键（`sheetmetal_unfold_matches_closed_form, step_forbids, step_surface_count, solid_cylinder_radii_mm, volume_closed_form_mm3, surface_area_closed_form_mm2, rel_tol, dxf_dimension_count, dxf_bend_line_count, dxf_bend_line_label, dxf_bytes_gt`）；另 `steps.op="plumbing_note"` 非 runner 可执行 op。建议在 WP0.2 激活前把清单补全，并把"展开长"断言改为从 DXF/轮廓几何测量（本审已演示可行），避免"回填数字"式谎言。

**B3【建议】REPORT 未支持项与能力口径需收敛。** not_covered 只写 3 条，遗漏：回弹、变半径折弯、角部让位（`relief_*` 字段未使用）、180°/hem、以及"多折弯展开轮廓只是外接矩形（非真实展开）"；且"钣金能力已真实落地"应明确限定为"单直折弯、仅库 API、无产品/DSL 通道；精确 B-Rep 仅单折弯无孔件；`sheetmetal_flange` 为对称 L（带宽=腿长）"。

**B4【建议】覆盖与独立验证缺口（不阻塞判据）。** 精确单折弯路径只测了 `edge_index=0` 正角（`-90°` 的 flip 分支与 edge 1/2/3 仅经 loft 路径间接覆盖）；表面积/质心的闭式没有被独立几何通道验证（体积有）；`leg_b=0`（`validate` 允许）与 `θ=180°` 的精确几何边界未测。建议补 1–2 条邻角/邻边测试并在 REPORT 声明验证边界。

**B5【建议】scope 记录。** 计划 scope 写 `assembly crate`，实际新增 `aether-kernel` 模块（879 行）；未改契约/未新增 trait 方法，风险低，但建议 Lead 在台账/D-036 记录中确认"内核新增模块"的追认口径。

**必修项：0 条。** 未发现"改测试变绿/放宽断言/删测试/伪造数值"；判据测试、kernel 单测、独立 DXF 反读、WP-S4 复跑与门禁默认套件一致支持声明。

## 结论

**有条件可信。** 判据 `sheetmetal_unfold_matches_closed_form` 由"测试内独立闭式公式 + 第二组 135°/K=0.33 + 独立 Gauss 几何体积 + 本审独立 DXF 反读"多方交叉成立，BA/展开长/体积/面积/STEP/DXF 计数逐位可复算，proven-red 为真红，WP-S4 回归已确认由 WP-K11 引入且被 `567fba7` 修复、当前全绿；条件是按 B1–B3 补齐证据包注解、Gate-S 激活清单与"单折弯"能力口径（均为文档/证据层，不需改产品代码），并入 WP-X2 台账前复核。
