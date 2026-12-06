# WP-D5 报告 — STEP 导入 + 第三方基准（M04/M05/M27）

> 代理：wp-d5 · 基线 `bca6b0b`（master）· 分支 `task/WP-D5` · 日期 2026-12-06
> 提交：`b5cf896`（产品入口 + NIST 基准 + 产品门禁）、`658ff99`（MCP 门禁 + 参数解析修复）、
> **merge master `3e8ca37`**（← master `e0abf10`）、**merge master `e9f95e4`**（← master `c85be59`，
> Lead 修复 master 自带红）、**审查整改 `c5f80dc`**（C1 + 3 条瑕疵）、**merge master `fbca941`**
> （← master `b2cd361`）；所有 merge 均无文本冲突，合并后均重跑门禁。**本报告所在 commit 即最终交付树**。
> 写范围实际使用：`crates/aether-kernel/src/auto_kernel.rs`、`crates/aether-mcp/src/tools.rs`、
> `crates/aether-mcp/src/server.rs`、`crates/aether-app/src/server.rs`、新增测试两个文件、
> `docs/evidence/waves/WP-D5/**`、`docs/evidence/gate_s/case_change_records/WP-D5.json`。
> **契约零改动**（`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md` 未触碰）；
> **`tools/gate_s/**` 零改动**（用例、仪器扩展以草稿 + case_change_record 交接）。
> **既有测试零删除、零 skip**（`git diff bca6b0b..HEAD -U0 -- '*.rs' | grep '^-.*#\[test\]'` 为空，
> 无新增 `#[ignore]`）；两处**既有测试的期望值**按 §5.2-1 例外条款做了最小必要更新（26→27，见 §4，非放宽）。

## 1. 做了什么（逐条对应任务书动作编号）

### 动作 1 — 产品入口：`POST /api/import/stp` + MCP `aether_import_step`

1. **共享导入实现** `aether_mcp::tools::import_step_bytes(state, tool, bytes, origin, activate)`：
   读字节 → 校验 `FILE_SCHEMA`（D17 规则 5）→ **OCCT `read_step` 导入**（见动作 2）→
   `solid_metrics` / `face_metadata` / `edge_metadata` → 组装 D17 五字段 + 几何/拓扑报告。
   成功时把导入体设为 workspace 活动体并清空旧程序的 constructive snapshots（响应写 `activated`，
   避免"旧程序快照 + 新导入体"的混合状态）；`activate=false` 则不动 workspace。
2. **MCP 工具** `aether_import_step`（`crates/aether-mcp/src/tools.rs`）：payload 三选一
   `path`（服务器本机路径）/`step_base64`/`step_text`（恰好一个，0 个/2–3 个都是显式
   `supported:false` + reason + hint）；返回
   `handle / volume_mm3 / surface_area_mm2 / centroid_mm / bbox_min_mm / bbox_max_mm / is_watertight /
   face_count / edge_count / representation / degraded / degraded_reason / accuracy / schema /
   schema_declaration / activated`。`edge_count` 在边元数据通道不可用时返回 **null + 原因**
   （绝不伪造 0；见 §5.8）。
3. **HTTP 入口** `POST /api/import/stp`（`crates/aether-app/src/server.rs`）：
   ① raw body = ISO 10303-21 文本（与 `POST /api/export/stp` 的输出可直接对接，无需 base64）；
   ② JSON body = `{path|step_base64|step_text, activate?}`（恰好一个 payload 字段）。
   成功 200 + JSON；请求级错误 400；STEP 不可读 422 + 原因；**绝不 200 + 空件**。
4. **D17 表示诚实**：`representation` 由文件实际实体分类（`ADVANCED_FACE` → `MANIFOLD_SOLID_BREP`
   exact；仅 `FACE_SURFACE` → `FACETED_BREP` + degraded + 原因；都没有 → `Unknown` + degraded），
   `schema` 由文件 `FILE_SCHEMA` 读出（AP242/AP214/AP203/verbatim），并强制
   `RepresentationHonesty::validate()` + `validate_schema_against_step(bytes)`。

### 动作 2 — 必须落到真 B-Rep：OCCT `read_step`（新增 additive 入口）

5. **实测到的既有缺陷**（这就是为什么导入不能走 `AutoKernel::read_step` 的 analytic-first 策略）：
   解析器对第三方 STEP **不拒绝它只理解一半的文件**，而是静默重建一个"近似解析体"——
   NIST AP242 样本实测体积误差 **+0.083%**（`nist_ctc_01`）与 **+19.8%**（`nist_ctc_04`，
   14,632,624 / 20,984,858 mm³ vs CATIA/OCCT 真值 14,644,823.575 / 17,519,779.487），且结果没有任何
   `degraded` 标记；对另一个合法 AP242 文件（`nist_stc_06`）`step_parser.rs:182` **index out of bounds panic**。
6. `AutoKernel::read_step_occt(bytes)`（`crates/aether-kernel/src/auto_kernel.rs`，纯新增）：
   直接调用 OCCT `read_step` 并把 handle 记到 OCCT 后端。**契约 D16 #20 的 trait `read_step`
   语义一字未改**（先解析、失败/空则 OCCT，仍服务于进程内一方向桥）；这是**新增的产品入口**，
   不是对既有策略的重分类。**无 OCCT 的构建不做导入**：`aether_import_step` / `POST /api/import/stp`
   显式 `supported:false` + reason（review C1，见动作 6），因为无 OCCT 时唯一可用的解析器不是第三方
   STEP 的导入权威（实测静默错体）。产品默认构建 = OCCT（`aether-app` default = ["occt"]）。

### 动作 3 — 往返门

7. `POST /api/evaluate`（100×80×50 盒 + 全凸边 R6 滚动球圆角 = OCCT-owned 体）→
   `POST /api/export/stp` → `POST /api/import/stp`：体积 **393181.661776905 → 393181.661776910 mm³，
   相对 1.288e-14**（门限 1e-6）；schema=AP242、representation=MANIFOLD_SOLID_BREP、degraded=false、
   边/面数报告、is_watertight=true；把导入体再导出仍是合法 STEP（说明 handle 真可用）。

### 动作 4 — 第三方基准 ≥5 件（NIST + CATIA V5 独立参考体积）

8. 数据集：**NIST PMI STEP files**（<https://www.nist.gov/document/nist-pmi-step-files>，2024-03 版，
   14 MB zip，2026-12-06 下载）。NIST README 原文：这些文件由**不同 CAD 软件**生成且生成软件名被移除
   ——即真正的第三方 STEP，不是本项目自己的导出。提交 5 件 AP242 基准 + 1 件 AP203 schema 探针，
   全部单实体精确 B-Rep（`MANIFOLD_SOLID_BREP`/`ADVANCED_FACE`）。字节、SHA-256、NIST README 原文、
   参考体积与容差全部在 `docs/evidence/waves/WP-D5/nist_samples/`（`PROVENANCE.md`、
   `reference_volumes.json`、`NIST_README.txt`）。
9. **参考体积由 CATIA V5（独立商用 CAD，release 32 SP6）实测**：File > Open 同一文件后读质量属性
   （volume/area），原始回读见 `raw/catia_reference_measurements.json`，截图
   `raw/catia_nist_ftc11_ap203.jpg`。AETHER 内核不参与参考值。基准表（门禁实测）：

   | # | NIST 样本 | schema | CATIA V5 体积 (mm³) | 导入体积 (mm³) | 相对误差 | 容差 | 拓扑（面/边） |
   |---|---|---|---|---|---|---|---|
   | 1 | `nist_ctc_01_asme1_ap242-e1.stp` | AP242 e1 | 14 644 823.575 | 14 644 823.305613 | 1.839e-08 | 1e-5 | 117 / 322 |
   | 2 | `nist_ctc_03_asme1_ap242-e2.stp` | AP242 e2 | 332 122.9015 | 332 122.907627 | 1.845e-08 | 1e-5 | 120 / 354 |
   | 3 | `nist_ctc_04_asme1_ap242-e1.stp` | AP242 e1 | 17 519 779.4866 | 17 519 780.218756 | 4.179e-08 | 1e-5 | 483 / 1174 |
   | 4 | `nist_ftc_11_asme1_ap242-e2.stp` | AP242 e1（下载文件名含 e2，文件内部 `FILE_NAME`/`FILE_SCHEMA` 均为 e1，见 PROVENANCE ①） | 5 135.0552 | 5 135.058392 | 6.217e-07 | 1e-5 | 42 / 112 |
   | 5 | `nist_stc_06_asme1_ap242-e3.stp` | AP242 e3 | 3 323 540.4856 | 3 323 540.520294 | 1.044e-08 | 1e-5 | 144 / 370 |
   | 6 | `nist_ftc_11_asme1_rb.stp`（AP203 探针） | AP203 | 5 129.3845 | 5 129.386136 | 3.190e-07 | 1e-5 | 6 / 12 |

   上限 6.217e-7，全部 ≤1e-5；每件都报告 face/edge 数、bbox 非退化、schema 正确（第 6 件必须是
   **AP203**，不得向上取整成 AP242）。
10. **容差依据（1e-5，即 0.001%）**：参考值（CATIA V5）与导入（OCCT 8.0.1）对**同一精确 B-Rep**
    做边界积分，理论差为浮点/reader 级；1e-5 比仓库既有 CATIA 对照目录的精确 B-Rep 容差 0.5%
    （`crates/aether-app/tests/fixtures/catia_volume_baselines.json` /
    `scripts/catia_audit_common.evaluate_volume_gate`）**严 500 倍**，比本次实测最大偏差 6.217e-7
    **宽 16 倍**；容差冻结在三处（PROVENANCE.md / reference_volumes.json / 测试常量
    `NIST_VOLUME_REL_TOL`），测试互相交叉校验，改宽任何一处都会红。**未放宽任何既有容差。**

### 动作 5 — 不支持特性显式失败 + Gate-S 草稿

11. 不可读/畸形输入：空 body、非 STEP 文本、有 schema 无 solid、截断的自有导出、缺 payload 字段、
    多 payload 字段、不存在的路径、非法 JSON —— 8 例全部 4xx + JSON reason，且**没有** handle/volume，
    也**不改动**当前 workspace 体（正控制先前置：入口必须先能成功导入一件，避免"404 也算显式错误"
    的假绿；见 §3 proven-red）。
12. 多实体 STEP（D11 单 handle 契约）显式拒绝：实测 NIST `nist_ctc_02`（2 solids）、
    `nist_ftc_10`（5 solids）被 `read_step` 拒绝，未取第一个；本 WP 未提交这两件大样本。
    面片化 `nist_ftc_08_..._tg.stp` 被 OCCT reader 判为退化（负体积）而拒绝——显式不成功，见 §5.3。
13. Gate-S 用例草稿 `docs/evidence/waves/WP-D5/gate_s_cases_draft.json`（9 条：own-roundtrip 1、
    NIST 体积/拓扑 6、显式拒绝 2）+ 仪器扩展请求（`http.body_from_export`、`http` 记录 `json/error_text`、
    `import_volume` / `import_honesty` / `import_topology` 三个**新增**断言）+ 变更记录
    `docs/evidence/gate_s/case_change_records/WP-D5.json`。全部 additive，**未改 `tools/gate_s/**`**。

### 动作 6 — 审查整改（Lead review：C1 必须修 + 3 条轻微瑕疵）

14. **C1（诚实性，must-fix）**：无 OCCT 构建下 `aether_import_step` 曾把解析器对第三方 STEP 的错误体
    当成成功返回（`supported:true / degraded:false`，实测 `nist_ctc_01` −0.083%、`nist_ctc_04` +19.8%）——
    这正是本 WP 要消灭的 LIE，而旧 REPORT 对退化构建的描述与实测相反。修法按 review 选项 **(a)**：
    `import_step_bytes` 在 `#[cfg(not(feature = "occt"))]` 直接返回显式 `supported:false` + reason
    （"third-party STEP import requires the OCCT build… the analytic STEP parser is not an import
    authority for third-party files…"）+ hint，不再调用解析器；`aether_import_step` 与
    `POST /api/import/stp` 同语义（HTTP 422 + reason）。新增测试
    `non_occt_import_refuses_or_routes_to_occt`（仅非 occt 构建）：先直接测得解析器对 `nist_ctc_04`
    返回 +19.8% 错体（证明风险真实存在），再断言工具显式拒绝、不返回 handle、不激活体。
    proven-red 见 §3（旧工具下该测试失败并打印 `supported:true, volume 20984858.475012`）。
15. **瑕疵①（样本 edition 标注）**：`nist_ftc_11_asme1_ap242-e2.stp` 的下载文件名写 e2，但文件内部
    `FILE_NAME` 为 `nist_ftc_11_asme1_ap242-e1.stp`、`FILE_SCHEMA` 版本后缀 `{ 1 0 10303 442 1 1 4 }`
    也是 edition 1 的对象标识符。PROVENANCE 表格/说明、REPORT 基准表、`reference_volumes.json` 均改为
    **按文件自身声明标注（e1）并加注**；样本字节未改。
16. **瑕疵②（实体普查与描述不符）**：原 PROVENANCE "B-spline surfaces/p-curves" 与实测不符。已改为
    实测普查：5 件 AP242 为**解析曲面**（plane/cylinder/cone/sphere/torus）+ **B-spline 曲线**
    （`B_SPLINE_CURVE_WITH_KNOTS`：ctc_01 14、ctc_04 226、ftc_11 10；ctc_03/stc_06 无），并带 AP242
    语义/图形 PMI（`DATUM*`、`DIMENSIONAL_SIZE/LOCATION`、公差、`DRAUGHTING_CALLOUT`/`ANNOTATION_*`）；
    **无 B-spline surface、无 PCURVE**。
17. **瑕疵③（不可读测试的 workspace 断言）**：`unreadable_import_is_explicit` 原先只断言
    "活动 handle 存在且 ≠ 播种 handle"，未钉住正控制导入的具体 handle。现改为
    `assert_eq!(after_handle, Some(control_handle))`（同时保留 `≠ seeded_handle` 以证明正控制确实换过体），
    拒绝路径若清空/改写共享状态即红。

## 2. 完成判据自检（判据 / 实测值 / 命令 / 结论）

环境（所有命令前）：`cd /g/newcad/.worktrees/WP-D5`、`PATH+=/c/Users/zsfzr/.cargo/bin`、
`TMP/TEMP=G:\newcad\target\tmp`、`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-D5`、
`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、
`RUST_TEST_THREADS=1`、`cargo -j 1`。所有测量在**最终合并树 `e9f95e4`（master `c85be59`）**上重跑。

| # | 判据 | 实测值 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `import_own_step_roundtrip_1e6` | **PASS**：fillet 体 393181.661776905 → 393181.661776910 mm³，相对 **1.288e-14** ≤1e-6；schema AP242、MANIFOLD_SOLID_BREP、degraded=false、17 faces、edge 数有值、watertight | `cargo test -j 1 -p aether-app --test wp_d5_step_import import_own_step_roundtrip_1e6`（日志 `raw/merge_tree_app_gate.log`） | 通过 |
| 2 | `nist_benchmark_volume_within_tol` | **PASS**：5 件 NIST AP242（+1 件 AP203 探针），相对误差 1.839e-08 / 1.845e-08 / 4.179e-08 / 6.217e-07 / 1.044e-08（探针 3.190e-07），全部 ≤1e-5；每件 face/edge 数、bbox、schema、representation 断言通过；测试同时校验 fixture 的样本表/参考体积/容差与自身常量一致 | `cargo test -j 1 -p aether-app --test wp_d5_step_import nist_benchmark_volume_within_tol` | 通过 |
| 3 | `unreadable_import_is_explicit` | **PASS**：8 类不可读/畸形请求全部 4xx（400/422）+ 非空 JSON reason，非 404（入口确实被执行）、无 handle/volume；正控制导入先成功；失败后活动体不变 | `cargo test -j 1 -p aether-app --test wp_d5_step_import unreadable_import_is_explicit` | 通过 |
| 4 | 三条 required 的 proven-red | **3/3 红→绿**：基线 `bca6b0b` 上 app 门禁 0/5 通过（`POST /api/import/stp` → 404），MCP 门禁 0/5 通过（Unknown MCP tool）；证据见 §3 | 见 §3 | 通过 |
| 5 | 产品门禁全量（app，合并树） | **5 passed / 0 failed**（含 3 条 required + AP203 + payload forms） | `cargo test -j 1 -p aether-app --test wp_d5_step_import`（`raw/final_app_gate.log`） | 通过 |
| 6 | 产品门禁全量（MCP，occt，合并树） | **5 passed / 0 failed** | `cargo test -j 1 -p aether-mcp --features occt --test wp_d5_import_step`（`raw/final_mcp_gate.log`） | 通过 |
| 7 | 默认构建（无 occt）MCP 门禁 | **2 passed / 0 failed**：参数拒绝用例 + `non_occt_import_refuses_or_routes_to_occt`（C1：非 occt 构建显式拒绝，不静默错体）；正路成功用例按构建 cfg 只在 occt 套件可见 | `cargo test -j 1 -p aether-mcp --test wp_d5_import_step`（`raw/default_mcp_import_step.log`） | 通过 |
| 8 | 要求套件 `-p aether-kernel-occt -p aether-app -p aether-mcp --features occt` | **全绿**：43 个测试目标 / **252 passed / 0 failed / 0 ignored**，exit 0（最终树；merge `fbca941` ← master `b2cd361` + review `c5f80dc`） | `cargo test -j 1 -p aether-kernel-occt -p aether-app -p aether-mcp --features occt --no-fail-fast`（`raw/final_suite_occt_nff.log`） | 通过 |
| 9 | 既有测试不减少、不 skip | `git diff bca6b0b..HEAD -U0 -- '*.rs' \| grep -E '^-.*#\\[test\\]'` **空**；`grep -E '^\\+.*#\\[ignore'` **空**；两处既有计数断言 26→27（§4） | 见 §4 | 通过 |
| 10 | 新增测试数 | **11**（app 5 + mcp 6：4 条 occt-only 正路 + 1 条双构建参数用例 + 1 条 non-occt-only C1 用例） | `grep -c '#\[test\]'` 两个新文件 | 通过 |
| 11 | fmt / clippy | `cargo fmt --all -- --check` **exit 0**；`cargo clippy -p aether-kernel -p aether-mcp -p aether-app --lib -- -D warnings` **exit 0**；新增测试目标 clippy **exit 0** | `raw/fmt_clippy.log` | 通过 |

| 12 | C1 修复门禁（非 occt 构建） | **PASS**：解析器对 `nist_ctc_04` 实测 +19.8% 错体（17,519,779.4866 → 20,984,858.475012），工具此时必须 `supported:false` + reason 含 "OCCT build"/"analytic"、无 handle、不激活体；旧工具下同测试 101（`supported:true`） | `cargo test -j 1 -p aether-mcp --test wp_d5_import_step non_occt_import_refuses_or_routes_to_occt`（`raw/default_mcp_import_step.log`；proven-red `raw/proven_red_non_occt.log`） | 通过 |

### 2.1 套件结果（最终树：merge `fbca941` ← master `b2cd361` + review `c5f80dc`）

`cargo test -j 1 -p aether-kernel-occt -p aether-app -p aether-mcp --features occt --no-fail-fast`
→ **exit 0；43 个测试目标 / 252 passed / 0 failed / 0 ignored**（`raw/final_suite_occt_nff.log`）。
三条 required 判据与全部既有测试在同一合并树上同时通过。

> 过程记录（透明性）：第一次合并 master `e0abf10` 时，套件有 1 条 **master 自带红** ——
> `occt_capability_eval::a_shell_that_changes_nothing_is_an_error_not_a_success`（WP-K10 `efcde07`
> 改了 shell 报错文案，既有断言仍要求含 "collaps"；在纯 master 的独立 worktree 上复跑同样 101，
> 见 `raw/master_pre_existing_red.log`）。本 WP 未改该测试、未越界改 WP-K10 代码，上报 Lead 后由
> Lead commit `c85be59` 恢复 "collapse" 语义；merge 后 `occt_capability_eval` 7 passed / 0 failed
> （`raw/final_occt_capability.log`），整套件转绿。
> 未合 master 的 WP 分支上前述套件为 42 目标 / 251 passed / 0 failed（`raw/full_suite_occt.log`）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

协议：新测试先写好；把**生产源码**回退到基线 `bca6b0b`（新测试文件保留），跑两条门禁命令，
再 `git checkout HEAD --` 恢复并重跑绿（与 WP-I10 同协议）。回退命令与完整日志在
`raw/proven_red_app_baseline.log`、`raw/proven_red_mcp_baseline.log`，机器可读记录在 `proven_red.json`。

| 用例 | 基线命令 | 基线结果（`bca6b0b`） | 修复后（最终树） |
|---|---|---|---|
| `import_own_step_roundtrip_1e6` | `cargo test -j 1 -p aether-app --test wp_d5_step_import` | **exit 101**，5/5 failed：`POST /api/import/stp` → **404 `{"error":"Not found"}`**（无导入入口） | **5/5 passed**，rel 1.288e-14 |
| `nist_benchmark_volume_within_tol` | 同上 | **exit 101**，首个 NIST 样本导入 404 | **PASS**，5 件 ≤6.217e-7 |
| `unreadable_import_is_explicit` | 同上 | **exit 101**：正控制导入 404（入口不存在，拒绝用例无从谈起） | **PASS**，8 例 4xx + reason |
| （MCP 对应）`mcp_import_step_reports_handle_metrics_and_d17_fields` 等 5 条 | `cargo test -j 1 -p aether-mcp --features occt --test wp_d5_import_step` | **exit 101**，5/5 failed：`"Unknown MCP tool 'aether_import_step'"` | **5/5 passed** |
| `non_occt_import_refuses_or_routes_to_occt`（review C1） | `cargo test -j 1 -p aether-mcp --test wp_d5_import_step non_occt_import_refuses_or_routes_to_occt`（无 occt 构建；生产源码为 C1 修复前 `189ca58`） | **exit 101**：旧工具 `supported:true`、volume **20,984,858.475012**（+19.8%）、degraded=false，测试断言拒绝 → 红（`raw/proven_red_non_occt.log`） | **passed**：supported:false + reason + 无 handle |

说明：`unreadable_import_is_explicit` 与 MCP 不可读用例在基线"全是错误"的环境下本可误绿
（404 / unknown-tool 也是 error），因此两条都前置了**正控制**（必须先成功导入一件合法 STEP），
基线因此必红。这一点写进了测试注释与 `proven_red.json`。

## 4. 影响面（改了哪些文件、动了哪些既有测试与理由、是否触碰契约）

| 文件 | 改动 |
|---|---|
| `crates/aether-kernel/src/auto_kernel.rs` | **+25**：新增 `AutoKernel::read_step_occt`（additive 入口 + 文档说明 D16 #20 未改） |
| `crates/aether-mcp/src/tools.rs` | **+449/-16**：`aether_import_step` 工具 spec + dispatch + `import_step_bytes` / `resolve_step_import_payload` / `imported_step_honesty` / `declared_file_schema_text`（D17/schema 分类 helper 与相关 import 均 `#[cfg(feature="occt")]`，非 occt 构建只保留显式拒绝路径，review C1）；`SolidView` 文档更新；既有工具计数测试 26→27 并 pin 新名字 |
| `crates/aether-mcp/src/server.rs` | 本 WP **+5/-4**：既有工具列表测试 26→27 + expected 名单加入 `aether_import_step`（精确断言，未放宽；该文件另有 master 带入的其它测试改动，非本 WP） |
| `crates/aether-app/src/server.rs` | **+93**：`POST /api/import/stp`（raw / JSON 两种 body，400/422/200 语义） |
| `crates/aether-app/tests/wp_d5_step_import.rs` | 新增（543 行 / 5 测试）：三条 required + AP203 探针 + payload forms；review ③ 的 handle 精确相等断言 |
| `crates/aether-mcp/tests/wp_d5_import_step.rs` | 新增（370 行 / 6 测试）：MCP 工具面；4 条 occt-only 正路 + 1 条双构建参数用例 + 1 条 non-occt-only C1 用例 |
| `docs/evidence/waves/WP-D5/**` | 基准样本 6 件（5.2 MB）+ PROVENANCE + reference_volumes + CATIA 原始回读/截图 + proven_red.json + raw 日志 + Gate-S 草稿 |
| `docs/evidence/gate_s/case_change_records/WP-D5.json` | 变更记录（additive 用例 + 三个新断言 + 一个 http step 字段；PENDING Lead 批准） |

- **既有测试期望值更新（2 处，最小必要，非放宽）**：`tool_count_and_names_are_stable` 与
  `test_mcp_tool_list_is_stable_and_structurally_valid` 的 26→27，并把 `aether_import_step` 加入
  pin 名单。MCP 工具列表是公开契约且以精确数字钉住；新增任务要求的工具必然改变数字
  （WP-D1 24→25、WP-I10 25→26 同例）。断言仍为**精确相等**，不是范围/忽略。
- **契约**：零改动。`AutoKernel::read_step_occt` 是新增产品入口，不回写/不重分类
  `GeometryKernelTrait::read_step`（D16 #20 语义原样）；D17 五字段按契约类型构造并**双校验**。
- **Gate-S**：`tools/gate_s/**` 零改动；用例与仪器扩展以草稿 + case_change_record 交接。
- **master 合并**：两次 `git merge master`（`3e8ca37` ← `e0abf10`；`e9f95e4` ← `c85be59`）**均无文本冲突**；
  最终合并树 `e9f95e4` 上重跑 app/MCP 门禁（5/5、5/5 全绿）与要求的套件（全绿，§2.1）。
- 未消耗/未改动其他 WP 的文件；未提交 master（只提交 `task/WP-D5`）。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

0. **【审查整改已完成】** Lead review 的 C1（非 occt 构建静默错体 → 改为显式拒绝，新增测试 + proven-red）与三条瑕疵（①样本 edition 标注、②实体普查描述、③不可读测试 handle 精确断言）已全部修复，证据见 §1 动作 6 / §2 判据 12 / §3；C2（`read_step_occt` additive 路由）已获 D-035 追认，无需回退。

1. **【已解决，记录在案】master 自带红（非本 WP 引入）**：
   `occt_capability_eval::a_shell_that_changes_nothing_is_an_error_not_a_success` 在纯 master
   `e0abf10` 上就红（WP-K10 `efcde07` 把 shell 报错文案改为 "impossible thickness: ..."，既有断言仍要求
   含 "collaps"）；本 WP 按红线未改既有测试、未越界改 WP-K10 代码，上报后由 **Lead commit `c85be59`**
   在 `crates/aether-kernel/src/healing.rs` 恢复 "…the shell collapses (contract D4.4)" 语义并保持既有断言
   不变。本 WP 已 merge `c85be59`（`e9f95e4`）重跑：`occt_capability_eval` **7 passed / 0 failed**
   （`raw/final_occt_capability.log`），master 自带红不再存在。证据归档：
   `raw/master_pre_existing_red.log`（纯 master 上的原始红）。
2. **【建议，不阻塞】契约 v4 补一条"导入入口 = OCCT 权威"**：D16 #20 的 analytic-first 策略对
   **自有导出**成立，但对第三方 STEP 会被实测证伪（静默 +19.8% 体积 / panic）。本 WP 用 additive
   入口规避，是否把"产品级 STEP 导入必须由 OCCT reader 落地"写进契约（并注明 trait `read_step`
   仍保持 analytic-first）请 Lead 决定；本 WP 未改契约。
3. **单实体限制（契约 D11）**：多实体 STEP（NIST `ctc_02` 2 solids、`ftc_10` 5 solids）被显式拒绝，
   装配/多体 STEP 导入需要 handle-set API 或新 WP（与 WP-D6/WP-D2 相关），本 WP 未覆盖。
4. **面片化 STEP**：NIST 的 `..._tg.stp`（FACE_SURFACE 面片化）被 OCCT reader 判为退化（负体积）
   而拒绝；D17 的 `FACETED_BREP` + degraded 路径已实现，但"可读的面片 STEP"样本未取得，
   面片导入未得到正向验收（显式拒绝是诚实的，但不是能力）。
5. **PMI/语义元数据未解析**：本 WP 只验几何/体积/拓扑；AP242 semantic/graphical PMI 的导入与校验
   属 WP-I2（公差/GD&T/PMI），未覆盖。
6. **DXF/IGES 导入**：不在本 WP（WP-D6），未覆盖。
7. **性能/规模**：最大基准样本 1.9 MB、483 面；未做 100 MB 级/装配级 STEP 的吞吐与内存测试；
   导入为一次性同步调用（无流式/超时预算参数）。
8. **边元数据通道的部分不可用**：导入的第三方体在个别边上凸凹符号不可判定时
   `edge_metadata` 返回 Err；导入报告此时给 `edge_count: null` + 明确原因（绝不伪造 0）。本次 5 件
   基准都可报告边数；若后续样本命中该路径，Gate-S 的 `import_topology` 断言允许"null + 原因"。
   该限制根因在 OCCT 边凸凹探测，属拓扑通道既有能力，未在本 WP 修复（避免越界）。
9. **Windows-only 证据**：所有测量在本机 Windows + OCCT prebuilt 完成；ubuntu（WP-I4）未跑。
10. **M05/M27 的剩余口径**：M05 的 "DXF/IGES" 一半仍属 WP-D6；M27 的"导出到 CATIA/NX 的验收"
    已由 T10.2 的 82 件 CATIA 基线覆盖，本 WP 补的是**导入方向**的 CATIA 独立参考体积。

### fixed / resolved / not_covered（Gate-S 口径，范围内 3 条 register 行）

- **fixed = 1**：M04（STEP 导入产品入口：HTTP + MCP 双通道，实测可用；三条 required 判据绿）。
- **partial（计入 resolved，不计入 fixed）= 2**：
  - M05：第三方 STEP 导入 + 体积/拓扑基准已交付（5 件 NIST AP242 + AP203，CATIA V5 独立参考），
    但 register 原句含 DXF/IGES（WP-D6），故不算完整 fixed；
  - M27：导入方向已用独立商用 CAD（CATIA V5）体积做验收（消除"只有自家 parser 自证"），
    导出方向的 CATIA 验收沿用 T10.2 既有基线。
- **resolved = 3/3**：M04/M05/M27 在范围内均已有诚实的、可复现的实测行为，不再有"无入口/无第三方
  证据/无第三方 CAD 验收"的空白。
- **not_covered = 6**：多实体/装配 STEP（§5.3）、可读面片 STEP 正向验收（§5.4）、PMI/语义元数据
  （§5.5）、DXF/IGES 导入（§5.6）、大规模/流式性能（§5.7）、ubuntu/非 Windows（§5.9）。
