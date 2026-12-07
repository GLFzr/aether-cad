# WP-D6 报告

**WP**: WP-D6 — DXF/IGES 导入（档 2）。**register**: M05（第三方 DXF/IGES 读入能力缺失）、M26（IGES 对非 NURBS 实体不可用）。**前置**: WP-D5（已合入 master `ce63ed1`）。
**branch**: `task/WP-D6`（base `ce63ed1`；WP-D6 提交 `e99614b`、`154e0e1`；最后 `git merge master` = `5f386be6`，master `aaf2bcf`，无冲突）。

---

## 1. 做了什么（逐条对应 §4 的动作编号）

WP-D6 行 =「外部 DXF/IGES 读入」，判据 `import_dxf_profile`，scope「io 层」。四条动作逐条落地：

### 动作 1 — DXF 导入：`crates/aether-kernel/src/{profile2d,dxf_import}.rs`

* **读 ASCII DXF** 的 `ENTITIES` 段：`LINE` / `ARC` / `CIRCLE` / `LWPOLYLINE`（含 `42` bulge → 圆弧）。
  `$INSUNITS` 按图面单位换算到 mm（1 in / 2 ft / 4 mm / 5 cm / 6 m / 9 mil / 10 yd / 14 dm），
  未声明单位时记 `units_source = "assumed_mm"`（假设**显式写在结果里**，不静默）。
* **拼成可拉伸的闭合草图 profile**（`profile2d::chain_segments` → `assemble_composite`）：
  线段→按端点（1e-5 mm）串联成环；环→按**包含关系**定嵌套深度（偶数层=外轮廓、奇数层=孔），
  产出一个「外轮廓 + 孔」的挤出输入 `ExtrusionProfile`（多边形按 1e-3 mm 弦高离散，弦高与精确面积并排报告）。
* **面积用闭式积分**（Green 公式 `1/2 ∮ (x dy − y dx)`，圆弧项解析）而不是对离散多边形求面积：
  所以 r=20 的半圆报 `200π = 628.3185307179587`，离散多边形会系统性偏小，过不了 1e-6。
* **拒绝策略（这是本 WP 的重点）**：不闭合（引**实测缺口**）、自交（引**交点坐标**）、
  3 条以上线段交汇的歧义顶点、读不懂的几何实体类型（`SPLINE`/`ELLIPSE`/`POLYLINE`/`INSERT` 块引用——
  跳过即静默漏几何）、零长线段/非正半径、坏 group 对、binary DXF、无 `ENTITIES` 段 → **全部显式 `Err`**。
  注记类实体（`TEXT`/`MTEXT`/`DIMENSION`/`LEADER`/`HATCH`…）不是几何，计数并报告，不阻塞。
* **重复边折叠**：完全相同的两条曲线是同一几何。`AETHER-CAD` 自己的 HLR 俯视图导出对盒件会
  **每条轮廓边写两次**（顶面+底面投影重合），折叠并把 `duplicate_segment_count` 报出来——
  否则 8 条 LINE 会被判成 4 个歧义顶点。

### 动作 2 — IGES 导入：`crates/aether-kernel/src/iges_import.rs`

* **定列 80 列解析**：S/G/D/P/T 段、D 段成对目录项、P 段参数拼接（含 Hollerith 字符串）、T 段自称计数与实际计数对账（不一致 → `declaration_mismatch` 报告）。
* **实体**：`110` 线段、`100` 圆弧（圆心/半径/起止点/扫角，端点必须同圆到 1e-6）、
  `102` 复合曲线（成员解析+校验，悬挂指针 → `Err`）、`124` 变换矩阵（解析、刚性/相似性校验、与复合曲线的矩阵复合）。
  `126` NURBS 曲线**只计数不转换**（profile 表示是精确直线+圆弧，转成弦多边形会静默丢精度）；
  `128/144/190/192` 等曲面/实体按类型计数进 `skipped_entity_type_counts`；**整个文件没有任何曲线 → 显式 `Err`**（"导入 0 条曲线成功"正是 M26 记的 LIE）。
* **曲线 → 轮廓**：全部曲线共面（z≈0、法向±Z）时，复用同一套 `profile2d` 串环/面积/自交逻辑，
  产出与 DXF **同构**的闭合 profile（这也是「DXF 面积 == IGES 面积」是结构性质而非两份实现凑巧一致的原因）；
  非共面 → 明确写 `planar_profile_unavailable_reason`，曲线本身照常交付。
* **3D bbox 精确**：圆弧按 `centre/r/法向` 的解析极值算箱，不是 `centre ± radius` 的球包（后者会把平面图件的 Z 报成 ±r）。

### 动作 3 — 产品入口：`crates/aether-app/src/server.rs` + `crates/aether-mcp/src/tools.rs`

* `POST /api/import/dxf`、`POST /api/import/igs`（`/api/import/iges` 同义）：raw 图面字节，或
  JSON 里恰好一个 `path` / `dxf_text` / `igs_text` / `dxf_base64` / `iges_base64`（DXF 另接受
  `endpoint_tolerance_mm` / `chord_tolerance_mm` / `layers`）。空载荷/参数不合法 = 400，
  图面读不出来 = 422 + 原因。
* MCP 工具 `aether_import_dxf`、`aether_import_iges`（与 HTTP 走**同一个** `import_*_bytes` 入口，
  两条通道不可能对"导入了什么"给出不同答案）。
* **返回几何摘要**：`profile_count` / `region_count` / `hole_count` / `area_mm2` / `bbox` /
  `perimeter_mm` / `entity_counts` / `layer_counts` / `curve_count` / `line_count` / `arc_count` /
  `transformation_count` / `skipped_entity_type_counts` / 每环 `loops[]` / 挤出输入 `extrusion_profiles[]` /
  单位换算 / 退化理由。
* **诚实**：图面导入产出的是**草图 profile，不分配实体句柄、不替换 workspace 中活动实体**，
  结果里 `workspace_effect` 明写这一点；`profile_representation = "EXACT_LINE_AND_ARC_PROFILE"`，
  精确面积与离散多边形面积分开报，不当成同一件事。

### 动作 4 — Gate-S 用例草案 + case_change_record（未改 `tools/gate_s/**`）

`docs/evidence/waves/WP-D6/gate_s_cases_draft.json`（7 条用例 + 3 个新增断言 + 2 个 http step 字段）、
`docs/evidence/gate_s/case_change_records/WP-D6.json`。`git diff ce63ed1 <branch> -- tools/` 为空。

### 关于 scope 的一句说明

§4 把 WP-D6 的 scope 写成「io 层」，WP-D5 把它落在 `aether-kernel-occt/src/io.rs`。
WP-D6 把读者放在 `crates/aether-kernel`（新增 `profile2d`/`dxf_import`/`iges_import` 三个模块），
**没有改 `aether-kernel-occt/src/io.rs`**，理由：2D 图纸的草图轮廓不是 OCCT 拥有的实体几何，
OCCT 也没有"2D sketch profile"这条权威通道；放在解析层让 DXF/IGES 导入在 **OCCT 与非 OCCT 两种构建下都可用**
（`cargo test -p aether-app --no-default-features` 同样能跑这些门），并且与 WP-D5 的 STEP 导入（确实必须走 OCCT）
形成清晰分工。若 Lead 认为 scope 字样必须严格落在 `io.rs`，这是一个需要决策的点（见 §5）。

---

## 2. 完成判据自检

| # | 判据（任务书原文） | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `import_dxf_profile` 绿：自己导出的图纸 DXF 或构造的 DXF → 闭合 profile，**轮廓数/面积正确 1e-6** | 自产 HLR 俯视 DXF（100×80 盒）→ 1 环，面积 `8000.000000`；`plate_with_hole.dxf` → 2 环/1 外/1 孔，面积 `7685.840734641020390`（闭式 `8000−100π`，**delta 0.000e0** ≤ 1e-6）；`half_disc.dxf`（ARC+LINE）→ `628.3185307179587`（`200π`）；`l_shape.dxf`（LWPOLYLINE）→ `1600` 精确 | `cargo test -j 1 -p aether-app --test wp_d6_dxf_iges_import import_dxf_profile` | **通过** |
| 2 | `import_iges_curves` 绿：读 IGES 线段/圆弧 → **曲线实体数正确** | `rect_and_circle.igs` → `curve_count=10`（8×type110 + 2×type100）、`transformation_count=1`、`transformed_curve_count=4`、3 闭合环、面积 `16314.159265358979610`（`16000+100π`，**delta 0.000e0**）；`iges_text` 形式结果一致；自产 IGES（纯曲面）→ 422 `no supported curve` | `cargo test -j 1 -p aether-app --test wp_d6_dxf_iges_import import_iges_curves` | **通过** |
| 3 | `unreadable_dxf_iges_is_explicit` 绿：坏文件 → **非 2xx + 原因** | 11 个坏请求全为非 2xx + JSON 原因 + 无几何字段：开口链 422（缺口 80.000000 mm）、自交蝴蝶结 422（交点 `[5.000000, 5.000000]`）、垃圾 DXF 422、空体 400、binary DXF 422、段内 SPLINE 422（点名 SPLINE）、垃圾 IGES 4xx、纯曲面 IGES 422（点名 128）、空 IGES 400、3 种坏参数 400（"exactly one"）；seed 的 workspace 句柄未被失败请求改动 | `cargo test -j 1 -p aether-app --test wp_d6_dxf_iges_import unreadable_dxf_iges_is_explicit` | **通过** |
| 4 | 三条都有 **proven-red**（基线 master 上红：无导入入口） | 三条红都在 base `ce63ed1` 上采集：app 路由回退 → 6/6 全红（`POST /api/import/dxf` 返回 `{"error":"Not found"}`）；MCP 工具回退 → 5/5 全红（`Unknown MCP tool 'aether_import_dxf'`）；kernel 读者文件移走 → 编译红（`unresolved import aether_kernel::dxf_import`）。详见 `proven_red.json` 与 `raw/proven_red_*_baseline.log` | 见 §3 | **通过** |
| 5 | `cargo test -j 1 -p aether-kernel -p aether-app -p aether-mcp` 全绿；**既有测试一个不少** | 61 个测试二进制 / **383 passed / 0 failed / 0 ignored**（合并 master `5f386be6` 后）；测试属性数 `ce63ed1: 594 → HEAD: 650`（+56 全部为新增），`#[ignore]` 两侧都是 0，**没有删除或跳过任何既有测试**；精确工具计数按先例 27→29 并钉住两个新名字（见 §4） | `cargo test -j 1 -p aether-kernel -p aether-app -p aether-mcp`（`raw/final_suite_required_command.log`）、`raw/final_suite_merged.log` | **通过** |

补充支持性判据（都有红/绿两侧证据）：

| 判据 | 实测 | 命令 |
|---|---|---|
| `drawing_import_does_not_replace_the_workspace_body` | 成功导入后 `last_final_handle` 不变，原实体照常导出 STEP | app 套件 |
| `dxf_json_forms_and_argument_errors_are_explicit` | 0 容差 / 空 `layers` / 不匹配层的 `layers` / 读不到的 `path` 各自 422 并点名参数；1e-9 端点容差不会把 80 mm 缺口粘死 | app 套件 |
| `own_iges_export_is_refused_as_surface_only` | 自产 IGES = 190/192/128 曲面记录，无曲线 → 422 且点名 190 | app 套件 |
| kernel 套件（9 条） | 4 个 DXF fixture 的精确面积/bbox、IGES 计数+变换+面积、开口/蝴蝶结/垃圾/纯曲面拒绝、**L 形轮廓挤出体积 40000.000000000 = 面积×高度（相对 0.000e0 ≤ 1e-6）** | `cargo test -j 1 -p aether-kernel --test wp_d6_dxf_iges_import` |
| MCP 套件（5 条） | 精确 profile、IGES 计数、三种载荷形式、容差/层过滤、读不出来即 `Err` | `cargo test -j 1 -p aether-mcp --test wp_d6_import_dxf_iges` |
| fmt / clippy | `cargo fmt --all -- --check` exit 0；`cargo clippy -p aether-kernel -p aether-mcp -p aether-app --lib -- -D warnings` exit 0；**新测试目标 clippy 也 exit 0** | `raw/fmt_check.log`、`raw/fmt_clippy.log`、`raw/clippy_test_targets.log` |
| 非 OCCT 构建 | `--no-default-features` 下 app 门 **6/6**、MCP 门 **5/5** 全绿（读者不在 OCCT 层，两种构建同一行为） | `raw/green_app_nocct.log`、`raw/green_mcp_nocct.log` |

### 报数（§1 口径，三个数必须同时出现）

| 指标 | 值 | 说明 |
|---|---|---|
| **fixed** | **2** | WP-D6 自身两条能力判据真做出来并通过 1e-6：`import_dxf_profile`（DXF profile 读入+闭合+精确面积）、`import_iges_curves`（IGES 110/100/102/124 读入+计数+变换+轮廓）。 |
| **resolved** | **3** | 上两条 + `unreadable_dxf_iges_is_explicit`（坏图面在两条通道上都是显式非 2xx/`Err`，不是静默通过）。即 3/3 条任务判据全部「真做出能力」而非「用拒绝顶替」。 |
| **not_covered** | **3 项** | ① IGES `126` NURBS 曲线只计数不转几何（要转需 NURBS→圆弧/样条 profile，属档 3 WP-K8/K9）；② 非共面（3D）IGES 只交付曲线、不出 2D profile（不做 3D 曲线→面）；③ M05/M26 的**第三方基准件**维度未覆盖：WP-D6 的 DXF/IGES fixture 都是 `generate.py` 构造的（M05 要的 NIST/ABC 第三方 STEP 基准由 WP-D5 覆盖，第三方 DXF/IGES 实件本 WP 没有引入，需要 Lead 决定是否补）。 |

---

## 3. proven-red

三条判据都在 **base `ce63ed1`（master，无任何导入入口）** 上采红；协议与 WP-D5 一致：
保留新测试目标、把**产品源码**回退到 base，跑同一条门禁命令。细节与原始日志见 `proven_red.json`、`docs/evidence/waves/WP-D6/raw/proven_red_*.log`。

| # | 回退的文件 | 命令 | red | 红的表现 |
|---|---|---|---|---|
| 1 | `crates/aether-app/src/server.rs` | `cargo test -j 1 -p aether-app --test wp_d6_dxf_iges_import` | exit 101，**0 passed / 6 failed** | `POST /api/import/dxf` → `{"error":"Not found"}`（404）：路由根本不存在 |
| 2 | `crates/aether-mcp/src/{tools,server}.rs` | `cargo test -j 1 -p aether-mcp --test wp_d6_import_dxf_iges` | exit 101，**0 passed / 5 failed** | `Unknown MCP tool 'aether_import_dxf'` / `'aether_import_iges'` |
| 3 | `crates/aether-kernel/src/lib.rs` + 移走 `{profile2d,dxf_import,iges_import}.rs` | `cargo test -j 1 -p aether-kernel --test wp_d6_dxf_iges_import` | exit 101，**编译红**（4 errors） | `unresolved import aether_kernel::dxf_import` / `::iges_import` |

第 3 条是**编译红**，这一点必须说清楚、不包装成行为红：base 上既没有 DXF 解析器也没有 IGES 解析器，
集成测试没有可调用的东西。"没有入口"本身就是这个 WP 的红证据。

三条红之后均已 `git checkout HEAD -- <files>` 复原，并在同一棵树上跑出绿（§2 表）。

---

## 4. 影响面

**改动文件（我的两个提交，`git show --stat e99614b 154e0e1`）**

| 文件 | 性质 |
|---|---|
| `crates/aether-kernel/src/profile2d.rs`（新增 ~1160 行） | 2D 轮廓核心：线段/圆弧表示、串联成环、闭式面积、自交/歧义检测、嵌套深度、挤出输入 |
| `crates/aether-kernel/src/dxf_import.rs`（新增 ~900 行） | ASCII DXF 读者 |
| `crates/aether-kernel/src/iges_import.rs`（新增 ~1600 行） | 定列 IGES 读者 |
| `crates/aether-kernel/src/lib.rs`（+5 行） | 三个 `pub mod` 注册 |
| `crates/aether-app/src/server.rs`（+162 行） | 两条 HTTP 路由 + 共享 handler |
| `crates/aether-mcp/src/tools.rs`（+572/−13） | 两个工具规格 + 入口 + 共享报告构造 |
| `crates/aether-mcp/src/server.rs`（+5/−5） | **既有测试的精确工具计数**（见下） |
| `crates/aether-app/tests/wp_d6_dxf_iges_import.rs`（新增 6 条） | 产品门（含三条必需判据） |
| `crates/aether-mcp/tests/wp_d6_import_dxf_iges.rs`（新增 5 条） | MCP 门 |
| `crates/aether-kernel/tests/wp_d6_dxf_iges_import.rs`（新增 9 条） | 读者语义门 + 挤出体积门 |
| `docs/evidence/waves/WP-D6/**`（fixtures 9 个 + `generate.py` + raw 日志） | 证据 |
| `docs/evidence/gate_s/case_change_records/WP-D6.json` | Gate-S 变更记录 |
| `docs/evidence/waves/WP-D6/{proven_red.json,gate_s_cases_draft.json,REPORT.md}` | 四件套 |

**没有碰的东西（逐条核对）**
* **契约**：`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md` —— 我的提交里 0 行改动。
  本 WP 也没有新增契约字段：2D 草图 profile 不是 B-Rep，强行套 D17 的 `RepresentationKind` 会是滥用枚举，
  所以用自述字段（`profile_representation` / `degraded` / `degraded_reason` / `accuracy`）表达同一套诚实语义，
  这一点见 §5 的决策点。
* **`tools/gate_s/**`**：0 行改动（草案与 case_change_record 只在 `docs/` 下）。
* **`aether-kernel-occt/src/io.rs`**：0 行改动（见 §1 的 scope 说明）。
* **既有测试**：删除 0 条、跳过 0 条（`#[ignore]` 两侧都是 0）、放宽断言 0 条。
  唯一改动是 **2 处精确工具计数**，属于任务书明确授权的先例：

| 既有断言 | 变更 | 理由 |
|---|---|---|
| `crates/aether-mcp/src/tools.rs::tool_count_and_names_are_stable` | `assert_eq!(tools.len(), 27)` → `29`；新增钉住 `aether_import_dxf`、`aether_import_iges`（唯一性断言 27→29） | MCP 工具表是公开契约且**精确钉数**；本 WP 必须新增这 2 个导入工具，计数必然变化。断言仍**精确相等**（未放宽、未改成范围），并把两个新名字钉进名字表。先例：WP-D1 24→25、WP-I10 25→26、WP-D5 26→27。 |
| `crates/aether-mcp/src/server.rs::test_mcp_tool_list_is_stable_and_structurally_valid` | 同上 27→29，并在 `expected` 名字集合里补两个名字 | 同一张契约表的另一处钉法，必须同步，否则两处自相矛盾。 |

**新增测试数**：56 条（`profile2d` 12 + `dxf_import` 12 + `iges_import` 12 单元，kernel 集成 9、app 6、mcp 5）。
`git grep -E '^\s*#\[(tokio::)?test\]'` 计数：`ce63ed1` = 594 → `HEAD` = 650。

**全量套件**（合并 master `aaf2bcf` 后、merge `5f386be6` 的树）：
`61` 个测试二进制，**383 passed / 0 failed / 0 ignored**（`raw/final_suite_required_command.log`、`raw/final_suite_merged.log`）。
WP-D6 自身贡献 56 条全绿；其余为 master 既有测试，无回归。

---

## 5. 未解决 / 风险 / 需要 Lead 决策的点

### 需要 Lead 决策

1. **scope 字面 vs 实际落点**：§4 WP-D6 行写 scope「io 层」，我把读者放在 `crates/aether-kernel`（新增模块）而
   没有改 `aether-kernel-occt/src/io.rs`（理由见 §1 末）。如果 Lead 要求严格落在 `io.rs`，需要重新划；
   我的判断是当前落点更正确（2D 草图不归 OCCT，且两种构建都能用），但这是 Lead 的权限。
2. **Gate-S 语料是否合入**：草案要 3 个新断言类型（`profile_summary` / `profile_area` / `curve_entity_counts`）
   + 2 个 http step 字段（`body_from_file` / `body_from_step_json`）。`json`/`error_text` 的 http 侧记录
   WP-D5 已经请求过但仓库里尚未实现；**在这两个字段落地前，草案里 7 条用例跑不起来**。需要 gate-fix 排期。
3. **第三方 DXF/IGES 实件**：M05 的 note 要求第三方基准件。WP-D6 的 DXF/IGES fixture 是 `generate.py`
   **构造**的（每条期望值由脚本打印，与测试常量对账）。要不要补真实供应商 DXF/IGES 实件作为基准（档 2/3 的
   最大缺口），需要 Lead 决定是否另开 WP。我已把这点写进 §2 的 `not_covered`，不假装覆盖了。

### 风险 / 已知限制（都已显式化，不是静默行为）

| 风险 | 现状 | 影响 |
|---|---|---|
| **自产 HLR DXF 两条缺陷**：俯视图每条轮廓边写两次；HEADER 只有 `$ACADVER` 而**没有 `$INSUNITS`** | 读者已处理：重复边折叠并报 `duplicate_segment_count=4`；单位缺失报 `units_source="assumed_mm"`（不静默）。**没有去改 writer**（属 WP-D4 scope） | 用自产 DXF 做工装输入时，调用方必须知道"单位是假设的" |
| **自产 IGES 的 G 段参数位错位**：`docs/evidence/waves/WP-S12` 的 writer 把 units flag 放在参数 13 而不是 12（标准位置） | 读者**同时接受标准位与后移一位**，并在 `units_source` 里标明是否 `declared`；没有为了迁就自产文件而放弃标准 | 若以后 writer 修好，读者仍照常工作（优先标准位）。建议 WP-S12 后续修 writer |
| IGES `126` 曲线不转换 | 计数 + `not_converted_curve_count` + `degraded_reason`；bbox 含控制多边形且 `bbox_includes_control_polygons=true` | 纯 NURBS 图件无法得到精确轮廓；要做得上档 3（WP-K8/K9） |
| 非共面 IGES 不出 profile | 曲线照常交付、`planar_profile_available=false` + 原因 | 3D 图件只到曲线级 |
| 面积 oracle 与读者共用 π 常数 | 精确面积断言是「闭式常量 vs 积分结果」，矩形部分（8000）来自独立的 shoelace 项；只共用 π 因子。测试同时断言**实体计数**（不可能偶然自洽） | 这是"半独立 oracle"，已在 `proven_red.json` 的 `oracle_note` 写明，不宣称完全独立 |
| `HATCH` 被当注记跳过 | 计数报告；若某图面把轮廓**只**放在 HATCH 边界里，会得到 `no profile geometry` 错误而不是错误轮廓 | 显式失败而非静默错，可接受；要支持得另外实现 HATCH 边界路径 |
| DXF 实体类型只支持 4 种 | 其余几何类型（`SPLINE`/`ELLIPSE`/`POLYLINE`/`INSERT`…）**显式 `Err`** 并点名类型，不跳过 | 老图面（尤其含块的）不能直接导入；这是诚实代价 |
| 2D bbox 与 3D bbox 同名风险 | IGES 报告的顶层 `bbox_min_mm` 是**3D 曲线箱**，2D profile 箱单独叫 `profile_bbox_*`；DXF 只有 2D | 已在实现里发现并修掉一次键名覆盖（见 `raw/` 日志演进），此处记录以防回归 |

### 一句话结论

WP-D6 的两条能力（DXF profile 读入、IGES 曲线/轮廓读入）**真做出来了**，三条任务判据全绿且各有 base 上的红证据，
坏图面在 HTTP 与 MCP 两条通道上都是显式拒绝；不覆盖的三件事（126 转几何、3D 曲线成面、第三方 DXF/IGES 实件基准）
已逐条写进 §2 的 `not_covered`，没有拿"拒绝"充"修好"。
