# WP-D4 独立审查（无记忆审查代理）

- 审查对象：分支 `task/WP-D4`，worktree `G:/newcad/.worktrees/WP-D4`，tip `e9dfedc`（含 master `c85be59`；master 已前进到 `b2cd361`，见问题清单末条）。
- 声称判据：`drawing_dims_match_3d_1e6`、`dxf_has_dimension_and_text`、`hlr_curved_edge_correct`、`section_view_exists`（register M06 / A11）。
- 审查环境：`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D4`、`RUST_TEST_THREADS=1`，cargo 一律 `-j 1`；本人运行日志在 `G:/newcad/target/wt/WP-D4/review_*.txt`（仓库外，未提交）。
- 红线遵守：审查期间只临时改过 1 个产品文件用于破坏性验证，4 次全部用 `git checkout --` 恢复；恢复后 `git status` 为 0 改动，最终工作区只多出本审查文件（`?? docs/evidence/waves/WP-D4/REVIEW.md`），未提交。

## ① 判定

**有条件可信**：四条判据本身是真实能力（不是放宽断言、不是画线假装尺寸），proven-red、逐条复跑、破坏性验证、产品入口独立导出全部通过；但报告自述与 A11 闭环声明有值得合并前处理的夸大/错误，另有一处图纸规范性错误。

- 阻塞项：**2 条**
  1. **投影角声明与摆放矛盾**（问题 1）：标题栏打印 `THIRD ANGLE`，但 top view 被放在 front view **下方**（第一角位置），且测试把错误摆放钉死。第三角要求 top 在 front 上方；现在这张 A3 图既不是第三角也不是第一角。这直接落在 A11「视图不正」与 M06「可下厂 DXF」的语义里，属于图纸错误，不只是文字问题。
  2. **报告自述夸大需改口径**（问题 2）：`标准 R2000 结构`、`CIRCLE/ARC/ELLIPSE`、`A11 三个缺陷都修` 三处与代码/§5 事实不符（详见问题清单），需在 REPORT 中降级为如实描述，否则 M06/A11 的 `fixed=2` 记账失真。
- 其余 7 条为合并后可跟进的非阻塞项（问题 3–9）。

## ② 判据复跑表

本人重跑（非引用代理日志）：

| 判据 | 命令 | 结果 |
|---|---|---|
| 三 crate 全套 | `cargo test -j 1 -p aether-kernel -p aether-render -p aether-app` | **51 个测试二进制 / 259 passed / 0 failed / exit 0**（与声称一致；含新增 `wp_d4_drawing` 6 条、`wp_d4_drawing_export` 4 条逐条 ok） |
| `drawing_dims_match_3d_1e6` | `cargo test -j 1 -p aether-kernel --test wp_d4_drawing drawing_dims_match_3d_1e6` | 1 passed / 0 failed |
| `dxf_has_dimension_and_text` | 同上，过滤该名 | 1 passed / 0 failed |
| `hlr_curved_edge_correct` | 同上，过滤该名 | 1 passed / 0 failed |
| `section_view_exists` | 同上，过滤该名 | 1 passed / 0 failed |
| 四条判据的 HTTP 面 | `cargo test -j 1 -p aether-app --test wp_d4_drawing_export <各名>` | 4 passed / 0 failed（含尺寸源含草图约束、无尺寸源 409） |
| fmt | `cargo fmt --all -- --check` | exit 0 |

**产品入口独立复核**（不受测试代码影响）：用默认 feature 构建的 `target/wt/WP-D4/debug/aether-app.exe --serve 7911` 走 HTTP：
- `POST /api/evaluate`（`@param L/W/T/hole_d` 的 box+drill_hole）→ `POST /api/export/drawing_dxf`：
  自解析 DXF 得 **DIMENSION=4**（group 42 = `120/90/30/20`）、**TEXT=20**（含 `PART NAME:` / `MATERIAL:` / `SCALE: 1:2` / `DATE:` / `UNITS: mm / THIRD ANGLE` / `SECTION A-A`）、CIRCLE=1（俯视 Z 孔口）+ ELLIPSE=2（等轴测）。
  换成与判据同形的 120×90×40、三轴孔夹具（Y r8 / X r6 / Z r5，seed `120/90/40/16`）：**DIMENSION=4，group 42 = [120, 90, 40, 16]，70=[0,0,0,3]，TEXT=20，CIRCLE=3** —— 与 REPORT/after_probe 报数逐项一致（`SECTION_HATCH`/`SECTION_VIEW`/`SECTION_LINE` 见问题 7 的口径说明）。
- **参数随动**：把 `param L = 120.0mm` 改成 `150.0mm` 重新 evaluate+export → group 42 变 `[150, 90, 30, 20]`，`120` 消失（尺寸确实由源码参数驱动，不是手写常量）。
- **A11 孔圆**：三轴孔模型 `hlr_dxf` → CIRCLE=3（正视 r8、侧视 r6、俯视 r5，比例 1:2 后 4/3/2.5），ELLIPSE=6（等轴测）；`hlr_dxf` 该通道本来就无 DIMENSION（0），与设计一致。
- **斜孔椭圆**：45° 孔模型 → 俯视图 1 个原生 ELLIPSE，半轴 5.656854 / 4.000000（解析 r/cos45°、r）；正/侧视该孔口投影为直线，未伪造椭圆。
- **诚实拒绝**：无 `@param`/草图距离源 → 409 且错误文本点名缺尺寸源；源码声明 `ghost=55` 但模型无此尺寸 → 409 且 `unmatched_seeds:["ghost"]`，不出图。

**proven-red 独立复核**：在基线 worktree `WP-D4-red`（detached `3e489d2`，其未跟踪探针即证据文件）重跑 `zz_wp_d4_baseline_probe` → **0 passed / 5 failed**；且 `3e489d2..c85be59` 的 `hlr_drafting.rs` 零差异，基线红成立、不是“新测试在旧代码编译不过”的伪红。

## ③ 破坏性验证记录

每次只改一处、跑对应用例、记录红，然后 `git checkout -- crates/aether-kernel/src/hlr_drafting.rs` 并确认 `git status` 干净；4 次全部恢复后复跑 6+4 条验收 → 全绿。

| # | 临时改法（hunk 位置） | 变红的用例与输出 | 恢复后 |
|---|---|---|---|
| 1 | 尺寸改成常量：`match_dimension_seeds` 内 `value_mm: seed.value_mm` → `100.0`、残差同改 | `drawing_dims_match_3d_1e6` FAILED：`dimension L residual 20` | 绿 |
| 2 | `render_dimension` 实体头 `0\nDIMENSION` → `0\nLINE`（尺寸不再输出 DIMENSION） | `dxf_has_dimension_and_text` FAILED：`must contain at least 3 native DIMENSION entities, got 0` | 绿 |
| 3 | 关闭原生曲线分支（`curve_from_samples` 的 `if all_visible || all_hidden` 置假 → 孔口圆回退弦折线） | `hlr_curved_edge_correct` FAILED：`front must show the Y-hole rim as one circle, got []`；同时 `dxf_has_dimension_and_text` 在 SVG `<circle` 处红 | 绿 |
| 4 | 去掉剖视：`ComposedDrawing::compose` 的 section 强制 `None` | `section_view_exists` FAILED：`drawing must report a section view`；dxf 用例在 `SECTION A-A` 处红 | 绿 |

结论：四条判据都用“改一处实现即红”证明了自己在验产品行为；不存在“断言写了但测不到东西”。

## ④ 问题清单

| 严重度 | 问题 | 证据/位置 |
|---|---|---|
| **阻塞 1（图纸错误）** | 自称第三角，但 top view 放在 front view **下方**（第一角位置）；right view 在右侧（第三角）。第三角要求 top 在上方，第一角要求 top 在下且 up 轴翻向；现状二者皆不是，标题栏却打印 `THIRD ANGLE`。测试把这一错误摆放钉死。 | `crates/aether-kernel/src/hlr_drafting.rs:238`（“third-angle”注释）、`:1357`（top 放 row2）、`:2554`（打印 `THIRD ANGLE`）；`crates/aether-kernel/tests/wp_d4_drawing.rs:250-253`（断言 top 在 front 下方） |
| **阻塞 2（自述失真）** | ①`标准 R2000 结构`：preamble 声明 `$ACADVER=AC1015`，但 writer 完全不写 DXF 句柄（group 5）、owner（330）、子类标记（100）（全文 grep 为 0）；直径 DIMENSION 还重复输出 group 10（`：2439` 头 + `：2465`）、把 group 40 写成半径（`：2471`，而 R2000 中 40 是引线长度），与自身注释 `：2463` 也矛盾。②`CIRCLE/ARC/ELLIPSE`：`HlrCurve2D` 根本没有 Arc 变体（`:121-141`），部分可见闭合曲线会回退成 Polyline 弦线（`:883-905`），“原生输出而不是弦折线”只对全可见边成立。③`A11 三个缺陷都修`（REPORT.md:8、:16）与 §5-2/§5-3 自认未做的两项冲突。 | REPORT.md:8、:15、:16；`hlr_drafting.rs:2629`、`:2683`（无句柄）、`:2439/:2465/:2471`、`:121-141`、`:883-905` |
| 中 | 斜孔图纸里出现两条**未解释的 HIDDEN_DASHED 椭圆**（半长轴 4.0、轴比 0.707，中心分别落在俯视 (50,35) 与正视区），不对应任何真实孔口；怀疑是倾斜圆柱面的内部椭圆参数环泄漏（`is_internal_cylinder_ring` 只对 `ExactCurve3D::Circle` 生效，`：1194-1201`），会让图里多出虚线。未验证。 | `hlr_drafting.rs:1194-1201`；产品入口 `hlr_dxf` 斜孔导出结果 |
| 低 | 尺寸源匹配**只按数值**（`match_dimension_seeds:1627-1671`）：实测把未使用的 `param unused_note = 40.0mm` 也配到了板厚 40 上并作为 “unused_note” 尺寸出现在 summary（数值真实、不造假，但 provenance 张冠李戴）。§5-6 未披露“数值撞车”风险。 | `hlr_drafting.rs:1627-1671`；产品入口实测 |
| 低 | 草图距离约束只当尺寸源，**不驱动几何**：把 `distance(p0,p1,120.0)` 改成 130 后 3D 尺寸仍 120，尺寸源 130 进 `unmatched_seeds`（拒绝出该尺寸，是诚实的）。§5-7 只披露“夹具几何用 box() 生成”，未披露“改草图约束不会改模型”。根因是既有 evaluator 忽略求解结果（WP-D4 之外）。 | `crates/aether-lang/src/evaluator.rs:886` 附近（`let _res = solver.solve(...)`） |
| 低 | `section_axis != 2` 时仍画剖视图但**不画 A-A 剖切线**（`cut_line` 仅 axis==2 才生成），默认与测试只用 Z 向，属未披露边界。 | `hlr_drafting.rs:1831-1843` |
| 低 | 报数口径该注明：REPORT/after_probe 的 `SECTION_HATCH=21`、`SECTION_VIEW=159`、`SECTION_LINE=4` 都是**字符串出现次数**（各含 LAYER 表定义 1 次）；本人用同一夹具经产品入口导出后实测**实体数**为 20 / 158 / 3。判据测试也用字符串计数（`dxf.matches("SECTION_HATCH").count() > 20`，`:323-327`），实际 20 条剖面线刚好过阈值——数值不是假的，但“剖面线 21”应写成“20 条剖面线（字符串计数 21）”并把测试改成真实体数/明确口径。 | `docs/evidence/waves/WP-D4/REPORT.md:25`、`after_probe.txt`；`crates/aether-kernel/tests/wp_d4_drawing.rs:323-327` |
| 低（Gate-S 提案） | `B-G-drawing-dims` 迁移通道合理（冻结的 `hlr_dxf` 拿不到源码，写 case_change_record、未改 `tools/gate_s/**`，流程合规），但把真实语料 `docs/challenge_exam/models/gbx45_housing.aether` 换成合成小板，覆盖面下降；`C-AUDIT-A11-hlr-xhole` 期望 2→1 可支持（去重是设计选择，基线 0 无论 2/1 都红，不是掩 defect），但确实是数值下调，建议改用“圆心/半径正确 + 去重后至少 1”而不是只降计数，并保留 housing 语料做一条附加用例。 | `docs/evidence/gate_s/case_change_records/WP-D4.json:38-96`、`:73-97` |
| 提示 | master 已到 `b2cd361`（仅 README 测试计数块），本分支只含 `c85be59`；合并前仍应 `merge master` 再跑门禁（docs-only，风险低）。 | `git log --oneline task/WP-D4..master` |

**额外检查（均通过）**：
- 未放宽/删除既有断言：`git diff master...HEAD --name-status` 只有 2 个产品文件（M）+ 2 个新测试文件（A）+ 证据；`hlr_drafting.rs` 内既有单测逐字未动（只新增 1 条 view basis 单测）；`app/server.rs` 仅删 2 行旧 import。
- 未越界：`aether-contracts`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`、`aether-render/**`、`Cargo.toml/Cargo.lock` 全部 0 改动；产品改动仅 `hlr_drafting.rs` + `app/server.rs`（Lead 已允许）。
- A11 三症状：①X 向孔圆（侧视）已修（产品入口 CIRCLE=3，每视一个）；②曲面轮廓离散：圆/椭圆孔口与圆柱轮廓已原生，但球/锥/环 silhouette 未做（§5-3 已披露）；③三视图固定偏移已修（同比例 + 对齐），但见阻塞 1 的投影角错误。
- 诚实路径：无尺寸源 / 尺寸源锚不住 → 显式 409，不出 0 尺寸图；材料无赋值时写 `UNSPECIFIED (DEFAULT STRUCTURAL STEEL ... ASSUMED FOR MASS)`；日期未提供写 `NOT SPECIFIED`（未伪造今天）。
- 既有测试未被静默弱化：全套 259 passed 中 `occt_capability_eval` 7/7（含曾预存红的 `a_shell_that_changes_nothing_is_an_error_not_a_success`），证明 §5-1 的 master 预存红确由 Lead 的 `c85be59` 修复、非 WP-D4 引入。

## ⑤ 未验证 / 明确不猜

1. **真实 CAD 读入未验证**：环境无 AutoCAD/LibreCAD/ezdxf（未联网安装）。所以 R2000 句柄/子类标记缺失、直径 DIMENSION 的 group 码、hatch/尺寸在 CAD 里的实际显示——**未验证**；阻塞 2 的判定基于 DXF 规范文本与自写解析，不是 CAD 实开。
2. **`--features occt` 的 kernel 套件（188 门禁）未跑**：按任务只跑了三 crate 默认套件；产品入口验证用的是默认 feature（含 occt）的 app 二进制。
3. **两条“幽灵”隐藏椭圆的成因未验证**：是内部参数环泄漏还是其它，未定位；也不排除是合法的隐藏内部边。
4. **§5-2 的根因表述未独立验证**：只确认“俯视只有 1 个原生椭圆”，未确认“是 exact B-Rep 缺下表面出口边”这一具体原因。
5. **“可下厂”不可机器判定**：图框/标注规范/字体/比例是否符合制图标准、标题栏字段是否满足生产要求，属主观项，本审查只核对实体与字段事实。
6. **clippy 未复跑**：只复跑 `cargo fmt --check`（exit 0）；代理 clippy 日志显示 exit 0，未独立重演。
