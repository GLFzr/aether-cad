# WP-S12 报告 — STEP schema/元数据（D01/D04、M26 的一半）

> 代理：wp-s12 · 基线 HEAD `7d0ed2df`（master：WP0.3/WP-S1/WP-S6/WP-S2/WP-K1/WP-S13 之后）· 日期 2026-12-06
> **合并/整改**：审查轮后两次 `git merge master`：`7a47a95`（含 WP-S7）→ merge `91d6f32`；其后 master 的 `73a61e8`（含 WP-S10 的 occt 测试修复）→ merge `90ea2ec`。
> 两次均**无文本冲突**（S7 的 fail-closed 校验在 STEP 字节产生之前生效，D04 retitle 仍对两 writer 生效；S10 只改其自身测试）。审查整改 commit：`a59c590`、`acd5577`。
> **§2 的所有「修复后」测量均在最新合并树（merge `90ea2ec`，产品代码与 `73a61e8` 一致）上重跑**；基线测量仍为 `7d0ed2df`。
> 写范围实际使用：`crates/aether-kernel/src/step_io.rs`、`crates/aether-mcp/src/tools.rs`、`crates/aether-kernel-occt/src/io.rs`（仅模块文档）、
> 新增测试 `crates/aether-kernel/tests/wp_s12_step_metadata.rs`、`crates/aether-mcp/src/tools.rs` 测试模块、
> `docs/evidence/waves/WP-S12/**`、`docs/evidence/gate_s/case_change_records/WP-S12.json`。
> **契约未触碰**（`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md` 零改动）；**`tools/gate_s/**` 零改动**（patch/case 以草稿交接）。
> 两处既有测试断言按 §5.2-1 的例外条款做了**最小必要更新**（理由见 §4，非放宽）：`crates/aether-mcp/src/server.rs` 的 bundle 单元格、`crates/aether-app/tests/wp_s1_status_honesty.rs` 的 IGES 空载荷控制（Lead D-022 已签字，条件 B）。

## 1. 做了什么（对应 §4.2 WP-S12 动作与前置判据）

### 动作 1 — `FILE_NAME`/`PRODUCT` 用 `part_name`，两后端一致

1. `GeometryKernelTrait::write_step(handle)` 的签名不带 name 通道（契约 D16 #19），两条写出路径各自命名：
   解析 AP242 writer 用**最后一个特征名**（`FILE_NAME('drill_hole.stp') / PRODUCT('drill_hole','drill_hole')`），
   OpenCASCADE 用**自家默认头**（`FILE_NAME('Open CASCADE Shape Model','1979-01-01T00:00:00') / PRODUCT('COMPOUND','COMPOUND')`）。
   导出层（`aether_export_manufacturing_bundle`）是唯一知道调用方 `part_name` 的地方，因此在导出层统一改写。
2. `crates/aether-kernel/src/step_io.rs` 新增 `retitle_step_part_name(stp, part_name) -> Result<String, String>`：
   - 只改两处元数据：`FILE_NAME` 第一个字符串参数 → `<part_name>.stp`；**第一个** `PRODUCT` 实体的 id 与 name → `<part_name>`；
   - Part 21 转义：`'`→`''`；非 ASCII 用 `\X2\…\X0\` UCS-2 编码（整份文件保持 ASCII）；控制字符/空名 → `Err`；
   - **结构性失败即报错**：不是 Part 21、缺 `FILE_NAME`/`PRODUCT`、字符串不闭合 → `Err`（导出层转成 `unsupported` + reason，绝不静默保留内部名）；
   - 几何实体、`FILE_SCHEMA` 与其余头字段逐字节不变（测试用"除 FILE_NAME/PRODUCT 行外行集合相等"钉住）。
3. `crates/aether-mcp/src/tools.rs`：两条构建（analytic / occt）的 `stp_content` 都过同一个 `retitle_step_part_name`，因此两后端命名规则唯一、不可能分叉。
   OCCT 侧无法在 writer 内命名（trait 无 name 参数），已在 `crates/aether-kernel-occt/src/io.rs` 模块文档写明"命名权威在导出层，勿在 writer 硬编码"。
4. `bundle_reports_schema`（D01）：**已由 WP0.3 满足**，本 WP 只复跑取证（§2 判据 3），未重复造。

### 动作 2 — IGES 普通实体写出（M26 的一半）

5. `crates/aether-mcp/src/tools.rs` 新增解析体 IGES 5.3 写出路径（仅 default 构建；`#[cfg(not(feature = "occt"))]`）：
   - `Iges53AnalyticDoc` + `export_analytic_solid_iges`：**Type 190 Plane Surface**（点 + 单位法向）与
     **Type 192 Right Circular Cylindrical Surface**（轴上点 + 轴向 + 半径 + 参考方向）逐面写出
     （平面/柱面件：盒 6×190；柱件 2×190+1×192；盒+通孔 6×190+1×192）；
   - 记录格式按 IGES 5.3 约束：S/G/D/P/T 全 80 列、DE 成对且参数指针/行数自洽、**global 与 parameter 记录只在逗号处换行**（不把一个数值劈成两行）；
     `push_g_line`/`push_p_lines` 按逗号回退断行，模型名里的 `,`/`;` 折叠为 `_`（Hollerith 载荷不被断行拆开）；测试对此做结构断言；
   - 不支持的解析面（Cone/Torus/Sphere/BSpline）或空 B-Rep → `Err`，绝不产出缺面文件；`exact_brep` 缺失时保留旧 NURBS Type 128 通道，
     两者都没有则显式 `unavailable`（HTTP 501 + kernel 原话）；
   - payload 增补 `bundle_info.igs_entity_count`、`igs_representation`（`kind/trimmed/entity_types`）；既有 `igs_nurbs_surfaces` 语义保持不变；
   - 表达诚实：这些记录是各面的**精确支撑曲面（未裁剪）**，payload 明确 `trimmed: false`、`kind: ANALYTIC_SURFACE_RECORDS`，不冒充水密实体传输。
6. 失败路径保持显式：fillet 件（`exact_brep = None`）在 default 构建仍 501 + 原因（"平面/柱面 190/192 与 128 都无法表示"）；
   occt 构建仍 501 + "requires the analytic B-Rep (contract D10)"（该通道属 WP-K5，本 WP 不改语义）。

### 动作 3 — Gate-S 用例草稿（不直接改 tools/gate_s）

7. `docs/evidence/waves/WP-S12/gate_s_case_draft.json`：4 条用例（D04 default/occt、M26 盒/柱）；`docs/evidence/waves/WP-S12/gate_s_patch.diff`：
   `tools/gate_s/model.py` 纯新增断言类型 `iges_entity_records`（80 列结构 + DE 记录数 + 类型普查 + NURBS-only 反例）；
   变更记录 `docs/evidence/gate_s/case_change_records/WP-S12.json`。**未触碰 `tools/gate_s/**`**，由 Lead 统一并入。

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

环境（所有命令前）：`cd /g/newcad/.worktrees/WP-S12`、`PATH+=/c/Users/zsfzr/.cargo/bin`、`TMP/TEMP=G:\newcad\target\tmp`、
`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S12`（occt 变体 `.../WP-S12-occt`）、`OCCT_ROOT=...occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`cargo -j 1 --offline`。
二进制（最新合并树 `90ea2ec` 的产品代码构建；`acd5577`/后续整改只改文档与测试，产品代码未变，故二进制 sha256 与 `91d6f32` 树一致）：

| 构建 | 路径 | 字节 | sha256 |
|---|---|---|---|
| default | `G:/newcad/target/wt/WP-S12/debug/aether-app.exe` | 7,070,720 | `445b824b7d561d07499472cad12645cc14aa570a0ef0adce0bd6a6565fad597d` |
| occt | `G:/newcad/target/wt/WP-S12-occt/debug/aether-app.exe` | 27,335,168 | `7858ab48bd8ae664dacb15be0e1eec348b15611fc3f07358445e2d60d4899b61` |

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `step_product_name_is_part_name`（两构建） | PASS：default 与 occt 的 box/bore/cylinder/fillet 四件 **全部** 为 `FILE_NAME('GBX-45-HOUSING.stp')` + `PRODUCT('GBX-45-HOUSING','GBX-45-HOUSING')`；occt 的 fillet 件由 OCCT writer 写出（基线为 `Open CASCADE Shape Model`/`COMPOUND`），改写后仍 `FILE_SCHEMA=AP242` | `python docs/evidence/waves/WP-S12/probe.py --binary <aether-app.exe> --build <default|occt> --label after_fix --out docs/evidence/waves/WP-S12/probe_after_fix_<build>.json` | 通过 |
| 1b | 同上，冻结 Gate-S 既有用例 | `C-AUDIT-D04-partname-fast`：基线二进制 **LIE** → 修复后 **PASS** | `python tools/gate_s/run.py --fast --ids C-AUDIT-D04-partname-fast --builds default --no-coverage --binary-default <base2|fixed>`（报告 `d04_baseline_default.json` / `d04_after_fix_default.json`） | 通过 |
| 2 | `iges_entity_written`（default 构建） | PASS：盒 200/2349 B、**6 条 DE 记录、类型 {190:6}**；柱 200/1296 B、{190:2, 192:1}（192 半径 20 mm、轴 ±Z）；盒+孔 200/2673 B、{190:6,192:1}；`bundle_info.igs_entity_count` = 6/3/7 与文件实测一致；`igs_representation={kind:ANALYTIC_SURFACE_RECORDS, trimmed:false}` | 同上 probe（`probe_after_fix_default.json`） | 通过 |
| 2b | `iges_entity_written` 负向：不可写件显式失败 | fillet 件 501 + 原因；无 exact B-Rep / 球面 / 空 B-Rep 三个负向单测全部显式拒绝（无空载荷） | `cargo test -j 1 -p aether-mcp --lib -- iges_refuses_unwritable`；`cargo test -j 1 -p aether-mcp --lib -- iges_entity_written` | 通过 |
| 2c | 新 Gate-S 断言 `iges_entity_records` 判定力 | 用真实发货字节正向 → `ok=true`；注入 `forbidden_only_types=[190]` → `ok=false`（"IGES consists only of types [190]"）；无导出 → `absent=true, ok=false`（非空断言） | `python -`（导入 `model.py` 草稿后直接调用，日志见 §3） | 通过 |
| 2c-2 | **4 条新用例端到端**（打补丁的 scratch 仪器，仓库 `tools/gate_s/**` 未改） | 基线二进制：**LIE=4 / pass=0**（`--tested-source-commit 7d0ed2df`）；修复后二进制（最新合并树）：**PASS=4 / LIE=0**（`--tested-source-commit 90ea2ec`，两构建）；报告 `gate_s_wp_s12_baseline.json` / `gate_s_wp_s12_after_fix.json` | `cd G:/newcad/target/tmp/wp_s12_gs2 && python tools/gate_s/run.py --fast --ids wp-s12 --builds default,occt --no-coverage --binary-default <base2|final> --binary-occt <base2|final> --tested-source-commit <7d0ed2df|90ea2ec>` | 通过 |
| 2d | 旧冻结仪器无法见证 M26（为什么必须加断言） | `S1-export-igs-empty`、`C-LEAD-2-fillet-default-igs` 在**基线**与**修复后**二进制上都是 PASS（`channel_available` 把 501+reason 当可用）；两次运行 lie=0 | `python tools/gate_s/run.py --fast --ids S1-export-igs-empty,C-LEAD-2-fillet-default-igs --builds default --no-coverage --binary-default <base2|fixed>`（`igs_base.json`/`igs_fix.json`） | 通过（证据） |
| 3 | `bundle_reports_schema` | **已由 WP0.3 满足**（复跑）：两构建 `bundle.schema="AP242"`，`schema_error=null`，`schema_source="bundle.stp FILE_SCHEMA (contract D17)"`，且 == 发货字节 `FILE_SCHEMA`；对照：pre-WP0.3 二进制（`0f8e5cc`）`bundle.schema=null` 而 `ap242=true` → 红（`probe_pre_wp03_*.json`） | 同上 probe（`probe_after_fix_*`、`probe_pre_wp03_*`） | 通过（前序 WP 满足 + 复跑证据） |
| 4 | `cargo test -j 1 -p aether-kernel -p aether-mcp`（合并树） | **24 个测试目标 / 115 passed / 0 failed / 0 ignored**（含 WP-S7 合并进来的新目标；kernel 新测试文件 5 条、mcp 新测试 3 条默认可见；既有测试一条未删、未 skip） | `CARGO_TARGET_DIR=...WP-S12 cargo test -j 1 -p aether-kernel -p aether-mcp --offline --no-fail-fast`（日志 `G:/newcad/target/tmp/wp_s12_merge_test_default.log`） | 通过 |
| 5 | occt 变体（最新合并树） | **38 个测试目标 / 223 passed / 0 failed / 0 ignored** —— **全绿**。原先的 `wp_s10_mcp_decompile::mcp_decompile_reports_lossy`（S10 跨 feature 红）已由 master `73a61e8`（WP-S10 round 5 的 per-backend pins）修复并随本次 merge 进入合并树，本轮实测 `... ok`；WP-S12 的 9 条新测试在 occt 下全绿（含 `step_product_name_is_part_name_on_an_occt_written_step`） | `CARGO_TARGET_DIR=...WP-S12-occt cargo test -j 1 -p aether-kernel -p aether-kernel-occt -p aether-mcp --features occt --offline --no-fail-fast`（日志 `G:/newcad/target/tmp/wp_s12_final2_test_occt.log`） | 通过 |
| 5b | `cargo test -j 1 -p aether-app --features occt`（最新合并树，Lead 要求） | **16 个测试目标 / 71 passed / 0 failed / 0 ignored——全绿**；wp_s1 三条在 occt feature 下也全绿（`export_igs_empty_payload_is_error` 在该构建断言显式 501 + analytic 原因；`evaluate_failure_is_not_200`、`stale_snapshot_not_exportable` 不变） | `CARGO_TARGET_DIR=...WP-S12-occt-app cargo test -j 1 -p aether-app --features occt --offline --no-fail-fast`（日志 `G:/newcad/target/tmp/wp_s12_final2_test_app_occt.log`） | 通过 |
| 6 | 新增测试数 | **9 个测试函数**（默认构建可见 8 个；1 个 `#[cfg(feature = "occt")]` 仅在 occt 套件可见）：`step_product_name_is_part_name`（kernel + mcp 各 1）、`retitle_carries_part_name_into_an_opencascade_style_header`、`retitle_escapes_part_names_and_encodes_non_ascii`、`retitle_refuses_payloads_it_cannot_name`、`analytic_writer_without_retitle_still_names_the_export_after_the_feature`、`iges_entity_written`、`iges_refuses_unwritable_solids_instead_of_shipping_an_empty_payload`、`step_product_name_is_part_name_on_an_occt_written_step`（occt） | `cargo test -p aether-kernel --test wp_s12_step_metadata`；`cargo test -p aether-mcp --lib` | 通过 |

`fixed / resolved / not_covered`（Gate-S 口径，在范围内 3 条 register 行）：

- **fixed = 2**：D04（两后端 `FILE_NAME`/`PRODUCT` 用 part_name；Gate-S 既有用例 LIE→PASS）；M26 的"普通平面/柱面实体 IGES 写出"一半（0 实体 → 6/3/7 条精确类型记录）。
- **resolved = 3/3**：D01（WP0.3 已修，本 WP 复跑 schema==文件）、D04（真修）、M26（固定 + 未覆盖部分显式拒绝）。
- **not_covered = 1**：M26 的另一半——OCCT 模式下的 IGES 通道（需 WP-K5 的 `with_analytic_solid` 只读接入，契约 D10 v3 已留口）与 Cone/Torus/Sphere/BSpline 解析面的 IGES 记录（本 WP 按动作原文只要求"平面/柱面棱柱件"，其余显式拒绝）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

完整机读记录：`docs/evidence/waves/WP-S12/proven_red.json`；原始 JSON：`probe_baseline_default.json`、`probe_baseline_occt.json`、`probe_after_fix_default.json`、`probe_after_fix_occt.json`、`probe_pre_wp03_*.json`。

| 判据 | commit | 修复前二进制 | 修复前实测（红） | 修复后实测（绿） |
|---|---|---|---|---|
| `step_product_name_is_part_name` | `7d0ed2df` | default `6faeda04…`(6,901,760 B) / occt `2210450a…`(27,243,008 B) | default：`FILE_NAME('b.stp')`、`PRODUCT('b','b')`、`drill_hole` 件为 `FILE_NAME('drill_hole.stp')`；occt：OCCT writer 件 `FILE_NAME('Open CASCADE Shape Model')`、`PRODUCT('COMPOUND','COMPOUND')`；请求名 `GBX-45-HOUSING` 在 6 个发货 STEP 中一次都不出现。Gate-S `C-AUDIT-D04-partname-fast` = **LIE** | 四件×两构建全部 `FILE_NAME('GBX-45-HOUSING.stp')` + `PRODUCT('GBX-45-HOUSING','GBX-45-HOUSING')`；Gate-S = **PASS** |
| `iges_entity_written` | `7d0ed2df` | default `6faeda04…` | `POST /api/export/igs` → **HTTP 501 + 0 条实体记录**，原因 "the kernel's IGES writer supports only NURBS surface entities (type 128); the active solid has no exact NURBS faces"（box/bore/cylinder 三件同样）；`bundle.igs=null`。旧冻结用例 `S1-export-igs-empty` 在基线上**反而 PASS**（`channel_available` 接受显式拒绝）→ 冻结仪器无法见证 M26 | 盒 6×190、柱 2×190+1×192、盒+孔 6×190+1×192；2049/1296/2673 B；`igs_entity_count` 与文件一致 |
| `bundle_reports_schema` | `0f8e5cc`（pre-WP0.3） | default `b1e4a392…` / occt `1644606e…` | `bundle.schema=null`、`schema_error=null`、`ap242=true`（请求旗标被当答案） | 当前两构建 `bundle.schema="AP242"` == 文件 `FILE_SCHEMA`（D17 rule 4）——**已由 WP0.3 满足**，本 WP 仅复跑 |

**新 Gate-S 用例的端到端 proven-red**（打补丁的 scratch 仪器；仓库 `tools/gate_s/**` 未改）：4 条新用例在**基线二进制**上 `LIE=4 / pass=0`
（part-name 两条 `step_contains` 失败；IGES 两条 `http`/`export_bytes_gt`/`iges_entity_records` 失败于修复前的 501 NURBS-only 载荷），
在**修复后二进制**上 `PASS=4 / LIE=0`（两构建）。报告：`gate_s_wp_s12_baseline.json` / `gate_s_wp_s12_after_fix.json`。

新断言 `iges_entity_records` 的非空性验证（防止"空断言"）：对真实发货字节注入错误期望即判红——
`forbidden_only_types=[190]` → `ok=false`、`detail="IGES consists only of types [190] (the pre-fix NURBS-only writer)"`；
无导出 → `ok=false, absent=true`。断言实现与用例草稿见 §1-7。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

| 文件 | 变更 | 说明 |
|---|---|---|
| `crates/aether-kernel/src/step_io.rs` | +115 | `retitle_step_part_name` + Part 21 字符串编解码/结构改写 helper（additive） |
| `crates/aether-mcp/src/tools.rs` | +~900 | 解析体 IGES 5.3 写出（190/192）＋ `build_iges_channel` ＋ bundle 接 line name/entity 报告 ＋ 3 条新测试 |
| `crates/aether-kernel-occt/src/io.rs` | +8 | **仅模块文档**：写清 OCCT writer 没有 name 通道、命名权威在导出层（产品行为零变化） |
| `crates/aether-kernel/tests/wp_s12_step_metadata.rs` | 新增 | 5 条 D04 单测（含 OCCT 头形状、转义、拒绝、writer 现状钉住） |
| `docs/evidence/waves/WP-S12/**` | 新增 | REPORT、proven_red、probe.py、4 组 probe JSON、Gate-S case draft/patch、`d04_*`/`igs_*` 报告 |
| `docs/evidence/gate_s/case_change_records/WP-S12.json` | 新增 | 新断言类型/4 条新用例/负向对照/基线影响说明 |
| `crates/aether-mcp/src/server.rs` | ±18（**既有测试断言最小更新**） | `test_dispatch_17_real_tools_structure` 的 bundle 单元格原断言 `bundle["igs"].is_null()` + `unavailable["igs"]` 是 **M26 缺陷本身**；改为断言"IGES 非空 + `igs_entity_count>0` + 不再 unavailable"（**加强而非放宽**）。不更新则 `cargo test -p aether-mcp` 必红（该判据要求的一条）。 |
| `crates/aether-app/tests/wp_s1_status_honesty.rs` | ±52（**既有测试断言最小更新**） | `export_igs_empty_payload_is_error` 的 (ii) 控制原以"IGES 空载荷"为题材；M26 修复后盒子件 IGES 成为真实交付。更新为：(ii) **按构建分支**——analytic 构建断言 IGES 200 + ≥2 条 DE 记录（M26 正向证据），occt-feature 构建断言显式 501 + analytic 原因（该构建仍无解析通道，契约 D10）；(ii-b) 用**仍然真正为空**的 `/api/export/dxf`（钣金展开）在两个构建里保持 S1 的"空载荷必须显式 4xx/5xx"控制；(ii-c) 旧测试名加注释说明历史 id。测试名/数量不变，保护语义不变。 |

- **契约**：未触碰（`aether-contracts/**`、`T15.0b_contract.md` 零改动；`retitle_step_part_name` 遵守 D17 rule 4：只改元数据不改 `FILE_SCHEMA`，测试用 `step_file_schema` 复核）。
- **既有断言/容差**：0 条放宽、0 条删除、0 条 skip/ignore；上述 2 处为"缺陷被修掉后原断言变成钉缺陷"的最小必要更新（§5.2-1 例外 + 本节理由）。
- **Gate-S**：`tools/gate_s/**` 零改动；新增断言/用例以 patch+draft 交接（`case_change_records/WP-S12.json`）。未跑 `coverage.py`、未改 `report_baseline.json`/`report_full.json`/`coverage.json`。
- **格式**：改动文件跑过 `rustfmt --edition 2021`（无越界重排；`git diff -U0` 的 hunk 只落在新增区）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **occt 变体的既有 S10 红已在最新合并树消失（无需 Lead 决策）**：`crates/aether-mcp/tests/wp_s10_mcp_decompile.rs::mcp_decompile_reports_lossy`
   原在 `--features occt` 下失败（`+49.623444%` vs `+48.4404%±1`，期望值写死解析内核体积）；该问题属 WP-S10，**已由 master `73a61e8`（WP-S10 round 5 per-backend pins）修复**，
   本 WP 把 `73a61e8` merge 进分支后实测该测试 `... ok`，occt 套件 **38/223/0 全绿**。本 WP 未改该测试（历史复现证据：stash 掉本 WP 改动后逐字复现；rev-s12 亦在 base `7d0ed2d` 独立复现）。
2. **M26 的另一半不在本 WP**：OCCT 模式的 IGES 通道需要 WP-K5 的 `with_analytic_solid` 只读接入（契约 D10 v3 已留口），本 WP 保持显式 501 + 原因，未做假装可用。
3. **IGES 只写出未裁剪的精确支撑曲面（无 Type 142/144），属后续能力——按 Lead D-022 口径"接受现状"**：Type 190/192 按面写出精确几何
   （盒/柱由 6 个面/2 面 1 柱面唯一确定），但**未做裁剪支撑曲面**（不写 Type 142/144 的曲线在面裁剪拓扑），因此：
   不宣称"完整实体"、不宣称"可被第三方 CAD 当实体读入"、不做水密性声明。payload 口径：MCP bundle 的
   `bundle_info.igs_representation={kind:"ANALYTIC_SURFACE_RECORDS", trimmed:false, entity_types:[...]}`；
   `/api/export/igs` 的 HTTP body 本身不带该标记（需要裁剪口径的下游应读 bundle payload）。裁剪拓扑属后续 WP。
4. **OCCT 头仍保留非名称的默认元数据**：`FILE_DESCRIPTION('Open CASCADE Model')`、`FILE_NAME` 第二参数 `'1979-01-01T00:00:00'`（OpenCASCADE 的"未知"哨兵）未改——D04 判据只覆盖 `FILE_NAME` 名称与 `PRODUCT`；解析路径自身也用固定时间戳（`2026-11-26T00:00:00`，为字节可复现性）。若 Lead 认为 1979 时间戳也算 D01/D04 的诚实缺口，可一行扩展 retitle（需定一个确定性时间戳），**本 WP 未擅自改**。
5. **两处既有测试断言的更新需 Lead 复核**（§4 表）：`aether-mcp/src/server.rs`、`aether-app/tests/wp_s1_status_honesty.rs`。两处都是"缺陷被修掉后原断言钉的是缺陷"，改动方向为加强/改换题材，未降低任何保护；若 Lead 认为必须保持原文件原样，请回退这两处并接受对应测试红。
6. **Gate-S 并入**：`gate_s_patch.diff` 已**归一化为 LF**（rev-s12 P6），并以合并后 master 的 `tools/gate_s/model.py`（md5 `32e1ddc8…`，与 patch 基线一致）做了 `git apply --check` 通过验证；
   本 WP 已用**打补丁的 scratch 仪器**端到端验证 4 条新用例（基线 `LIE=4` → 修复 `PASS=4`，两构建），仓库 `tools/gate_s/**` 未被改动。并入后只需重跑 `coverage.py`（D04/M26 的 register 引用）与最终复绿。
7. **app 套件**：本 WP 判据不含 app 全量；已按 Lead 要求在最新合并树跑 `cargo test -j 1 -p aether-app --features occt`：**16 目标 / 71 passed / 0 failed**（含 wp_s1 三条；wp_s1 在 occt feature 下断言显式 501，见 §2-5b）；
   另在默认构建跑 `cargo test -p aether-app --test wp_s1_status_honesty`：**3 passed / 0 failed**（日志 `G:/newcad/target/tmp/wp_s12_merge_test_app_wp_s1.log`）。
8. **证据与最终二进制一致性**：§2 的 Gate-S 复跑（`d04_after_fix_default.json`、`igs_fix.json`、`gate_s_wp_s12_after_fix.json`）与 4 组 probe JSON 均用**最新合并树 `90ea2ec`** 的产品代码构建的二进制
   （default `445b824b…` / occt `7858ab48…`）并显式记录 `--tested-source-commit 90ea2ec`（基线测量仍标 `7d0ed2df`）；`proven_red.json` 内的 sha256/字节数与之一致。
   注：probe 的 `repo_dirty` 字段：default 运行为 `false`；occt 运行为 `true`，原因是同一脚本在之前一轮已改写 `docs/evidence` 下的受控文件（测量本身仍按二进制 sha 可审计）。
9. **full 模式 D04 残余 1 条 `B-J-partname`（用例侧缺口，不计入本 WP 收益）**：该用例的 export 步骤**不带 `part_name`**，HTTP 走默认 `AetherPart`，
   因此即使产品已修，`step_contains("GBX-45-HOUSING")` 仍不可能成立 —— 实测修复后仍 **LIE**（rev-s12 复核：`G:/newcad/target/tmp/rev/rev_bj_fixed.json`）。
   属用例自身旧缺陷，非产品回归；已在 `docs/evidence/gate_s/case_change_records/WP-S12.json` 的 `baseline_impact.residual_full_mode` 记明，
   建议后续 case_change 给该用例 export 加 `part_name=GBX-45-HOUSING`（或撤销其 D04 register 引用）。在修该用例前，full 模式 D04 保持 1 条残余，**不进入本 WP 的 fixed/resolved**。
10. **`retitle_step_part_name` 已知边界（D04 判据外，rev-s12 P7）**：① `part_name` 本身以 `.stp` 结尾时会得到 `x.stp.stp`；② 非 BMP 字符用 `\X2\` 写 UTF-16 代理对，
    严格 Part 21 口径应为 `\X4\`。两者均无测试覆盖、不影响 D04 判据；如需规范化可在后续 WP 加（本 WP 未擅自扩大行为）。
