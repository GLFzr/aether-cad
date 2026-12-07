# WP-D6 独立审查

> 审查代理：无实现记忆的独立审查（rev-d6）。只写本文件；未修改任何产品代码/测试/其它证据，未执行 `git checkout/reset/stash/rebase`。
> 审查方式：git 逐提交核对 + 证据 raw 日志逐条对账 + fixture/闭式值独立复算 + 实测复跑（在后台门禁 W6b 结束后）。

## 审查对象与基线（commit、分支、范围、审查时间）

| 项 | 值 |
|---|---|
| 仓库 / 分支 | `G:\newcad`（`/g/newcad`），`master` |
| 审查基线 HEAD | `ae127a2`（W6 红灯 triage：`.gitattributes` 固定 importer fixture 字节 + occt 测试 feature gate；`git show --stat` 显示不含任何 WP-D6 产品/测试改动）。审查期间 master 前进到 `875d667`（只给 `crates/aether-kernel-occt/tests/{fatal_defects,watertight,wp_k6_transforms,wp_k7_surface_primitives,wp_s3_box_hole_convexity}.rs` 补 `#![cfg(feature="occt")]`，同样不触及 WP-D6 任何文件） |
| WP-D6 合并 commit | `86e688f`（merge `task/WP-D6` into master；parents `b659d03` + `db077a5`），41 files, **+9542 / −11** |
| WP-D6 分支 | `task/WP-D6`，base `ce63ed1`（WP-D5 STEP import，= `e99614b` 的父提交）；WP-D6 自身提交 `e99614b`（三个 reader 模块 + 36 单测）、`154e0e1`（HTTP/MCP 入口 + 11 个产品门 + fixtures）、`dc5d3e0`（REPORT/proven_red/Gate-S 草案/case_change_record），另有 3 个 master 合并提交（`5f386be`/`b632219`/`db077a5`），合计 6 个 |
| 计划判据 | `docs/NEXT_ROUND_PLAN_V3.md:148`（任务书所指 171 行实为 WP-I7；WP-D6 行在 148）：「外部 DXF/IGES 读入」，判据 `import_dxf_profile`，scope「io 层」 |
| 证据 | `docs/evidence/waves/WP-D6/{REPORT.md,proven_red.json,gate_s_cases_draft.json,fixtures/,raw/*.log}`、`docs/evidence/gate_s/case_change_records/WP-D6.json` |
| 审查时间 | 2026-12-07 18:17–18:58（Asia/Shanghai） |

**实际改动面**（`git show --numstat 86e688f` 逐文件核对）：新增 `crates/aether-kernel/src/{profile2d,dxf_import,iges_import}.rs`（1163/904/1601 行）、`lib.rs` +5；`crates/aether-app/src/server.rs` +162；`crates/aether-mcp/src/tools.rs` +574/−7、`server.rs` +6/−4；三个新测试文件（app 513 行 / kernel 250 行 / mcp 287 行）；证据与 Gate-S 草案。
**未触碰**（逐条 `git diff` 验证为空）：`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`、`crates/aether-kernel-occt/src/io.rs`。

**关于 scope 的已知偏离**：计划写「io 层」，实现落在 `crates/aether-kernel`（新增模块）而非 `aether-kernel-occt/src/io.rs`。REPORT §1 末 / §5-1 已显式列为需 Lead 决策项，理由（2D 草图不是 OCCT 拥有的 B-Rep，放解析层使 OCCT/非 OCCT 两种构建都可用）成立——属**已声明偏离**，不计隐瞒。

## 逐条核对表（声明 → 证据位置 → 判定）

| # | 声明 / 待核事项 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | **判据真实性**：`import_dxf_profile` 真的断言 DXF 轮廓被正确导入（几何/拓扑/面积），不是空转/自证 | `crates/aether-app/tests/wp_d6_dxf_iges_import.rs:120`。自产 TOP-view DXF（100×80 盒）→ `profile_count=1`、`region_count=1`、`area=8000±1e-6`、`bbox=[0,0]..[100,80]`、`entity_record_count=8`、`duplicate_segment_count=4`、`units_source="assumed_mm"`、`extrusion_profile_count=1`；`plate_with_hole.dxf` → 2 环/1 外/1 孔、`area=8000−100π±1e-6`（绝对）、`entity_counts.LINE=4/CIRCLE=1`、`$INSUNITS=4 declared`；`half_disc.dxf` → `200π±1e-6`；`l_shape.dxf` → `1600` 精确；`dxf_text` JSON 形式同值。**独立复算**：4 个 fixture 逐字节看过，手算 L 形 shoelace=1600、plate=100×80 减 r10 圆、half_disc=ARC 0..180° r20+LINE、开口链缺口=80 mm；`8000−100π`/`200π` 用 Python `.15f` 复算与测试常量逐位一致。断言同时钉状态码 200 + `content_type=application/json`，**不是"没报错即成功"** | **pass** |
| 2 | `import_iges_curves` 真的断言 IGES 曲线/变换/面积 | 同文件 `:238`：`curve_count=10`、`line_count=8`、`arc_count=2`、`transformation_count=1`、`transformed_curve_count=4`、`closed_loop_count=3`、`area=16000+100π±1e-6`、3D bbox 与 2D profile bbox 分开断言；自产 IGES（纯曲面）→ 422 且点名 190。**独立复算**：直接解析 `rect_and_circle.igs` 的 D 段 = 8×type110 + 2×type100 + 1×type124，D=22/P=11 与 T 段自称 `D0000022P0000011` 一致，4 条线 DE 变换指针=1；`16000+100π` 复算一致 | **pass** |
| 3 | `unreadable_dxf_iges_is_explicit` 真的断言显式拒绝（非 2xx + 原因 + 无几何），不把"拒绝"当"通过" | 同文件 `:328`：5 类 DXF 坏件 + 段内 SPLINE + 3 类 IGES 坏件 + 3 组坏参数，全部 400/422、JSON 带非空 `error`、且响应里**不存在** `area_mm2`/`profile_count` 字段；seed 的 `last_final_handle` 未被任何失败请求改动。`dxf_json_forms...` 另断言 0 容差/空 `layers`/不匹配 `layers`/读不到 `path` 各自点名参数 | **pass** |
| 4 | **proven_red 真实性**：红基线是实现之前的 commit、红日志与报告叙述一致 | `proven_red.json` + `raw/proven_red_*_baseline.log`：base `ce63ed1` 上 app **0 passed / 6 failed**（`POST /api/import/dxf` → 404 `{"error":"Not found"}`）、mcp **0 passed / 5 failed**（`Unknown MCP tool 'aether_import_dxf'`）、kernel **编译红** 4×E0432/E0433。**独立核对**：`git rev-parse e99614b^` = `ce63ed1`；`git show ce63ed1:crates/aether-app/src/server.rs` 中 `api/import/dxf` 出现 **0** 次，`aether-mcp/src/tools.rs` 中 `aether_import_dxf` **0** 次，`aether-kernel/src/lib.rs` 中 `dxf_import`/`profile2d` 各 **0** 次——base 上确实无入口、无模块，红是结构性成立 | **pass**（红日志版本备注见 B-8） |
| 5 | **数字可复算**：REPORT 每个数字对得上 raw 日志或可复跑 | 测试属性数 `594`（`ce63ed1`）→ `650`（`154e0e1`），`+56`；逐文件新增 `12+12+12+9+6+5=56` 全部用 `git grep` 复核一致；`raw/final_suite_merged.log` = **383 passed / 0 failed / 0 ignored**；`green_app_measured.log` 面积 `7685.840734641020390`、`16314.159265358979610`、delta `0.000e0`；`green_kernel_measured.log` 体积 `40000.000000000` mm³ = 面积×高、relative `0.000e0`——以上三组数值我用 `--nocapture` 本机复跑逐字一致（见 §实测复跑）。3 处口径不精确见 B-2/B-3/B-4 | **pass** |
| 6 | **诚实性**：REPORT 必须有 fixed / resolved / not_covered 三段 | `REPORT.md` §2 报数表：**fixed=2**（DXF profile、IGES curves）、**resolved=3**（+ 显式拒绝）、**not_covered=3**（① IGES 126 只计数不转几何；② 非共面 IGES 不出 2D profile；③ 无第三方 DXF/IGES 实件基准，需 Lead 决策）。三段齐备，not_covered 没有拿"拒绝"充"修好" | **pass** |
| 7 | 不支持/受限输入显式拒绝并给原因，不静默返回空 | DXF：非支持实体（SPLINE/ELLIPSE/POLYLINE/INSERT）→ `Err` 点名类型（`dxf_import.rs:201-252`，单测 `unsupported_geometric_entity_is_refused_instead_of_skipped`）；无 ENTITIES 段/空体/binary DXF → `Err`；只有注记实体 → `Err`"no profile geometry"。IGES：无任何曲线 → `Err` 并列出实际类型（`iges_import.rs:568-579`）；纯曲面 fixture → 422 点名 128；垃圾 IGES → 4xx。部分成功（126 未转换 / 非共面 / out-of-plane / T 段对账不符）→ `degraded=true` + `degraded_reason`（`aether-mcp/src/tools.rs:1803-1819,1911-1937`） | **pass**（受限路径无测试，见 B-5） |
| 8 | **契约语义**（T15.0b D4/D15，部分成功必须带 warning） | WP-D6 未改契约（0 行）；部分成功用自述字段 `profile_representation`/`degraded`/`degraded_reason`/`accuracy`（D17 形状）表达，语义上等价于 D15.1/D-024 的"部分成功必须带 warning"。REPORT §4 已声明这是 Lead 决策点，但**交叉引用悬空**（说"见 §5"，§5 无此条）→ B-6 | **pass（文档瑕疵）** |
| 9 | **Gate-S 用例草案**：符合冻结 schema、能区分 lie | 7 条用例的 case 级字段与 `tools/gate_s/cases/a_matrix.json` 同构（id/corpus/class/build/mode/kind/steps/expect/register_ids/title/oracle + `must_fail`）；`expect` 里 `http`/`bbox_tol_mm`/`error_text` 是 `model.py` 已有断言。**但** `profile_summary`/`profile_area`/`curve_entity_counts` 三个断言与 `body_from_file`/`body_from_step_json` 两个 http step 字段在冻结 `tools/gate_s/**` 中不存在（`model.py:23-74`、`driver.py` 只认 `step["body"]`），`model.py::load_cases` 对未知 expect key 直接 `raise`（fail-closed，不会静默放行）→ 草案在 instrument 落地前**不可运行**。REPORT §5.2 已显式声明并请求 gate-fix 排期。**区分 lie 的能力**：`profile_area` 用绝对 1e-6 对闭式常量，我复算弦多边形（r=10 / r=20，弦高 1e-3）分别少报 **0.0416 / 0.0833 mm² = 容差的 4.2×10⁴ / 8.3×10⁴ 倍**，任何"用离散多边形充精确面积"的实现必红；`curve_entity_counts` 按类型精确计数，静默丢实体必红 | **pass（不可运行，已声明）→ B-7** |
| 10 | `case_change_record` 与草案一致 | `docs/evidence/gate_s/case_change_records/WP-D6.json`：7 条 id、expect 摘要、6 项 instrument 新增请求与草案逐条一致；`no_existing_case_touched=true` 与 `git diff ce63ed1 db077a5 -- tools/gate_s` 为空一致 | **pass** |
| 11 | 既有测试一个不少、断言不放宽、不跳过 | WP-D6 自身提交只新增测试文件；唯一既有断言改动是 MCP 工具计数 `27→29`（`tools.rs::tool_count_and_names_are_stable`、`server.rs::test_mcp_tool_list_is_stable_and_structurally_valid`），仍是**精确相等**并把 `aether_import_dxf`/`aether_import_iges` 钉进名字表（未改成范围/未删断言）；`#[ignore]` 两侧均 0；WP-D6 代码内无 TODO/FIXME/unimplemented | **pass** |
| 12 | 两条产品通道同一入口（HTTP 与 MCP 不会给出不同答案） | `crates/aether-app/src/server.rs:656-673` 的 `handle_drawing_import` 直接调用 `aether_mcp::tools::{import_dxf_bytes,import_iges_bytes}`；`handle_tcp_connection` 调用的正是测试用的 `LiveAppBackend::dispatch_http`（`server.rs:1097`）——测试确实走发货通道，不是影子实现 | **pass** |
| 13 | 判据测试非空转/非自证 | 成功路径必须 200 + JSON + 逐字段几何断言；面积 oracle 是测试里写死的闭式常量（非读者回读）；四个 fixture 的几何/计数已独立复算（见 #1/#2）。唯一"半自证"点是圆弧面积与实现共用 π 因子，`proven_red.json` 的 `oracle_note` 已声明，且同时断言实体普查（不可能偶然自洽） | **pass** |
| 14 | W6 门禁红灯（`unreadable_dxf_iges_is_explicit`）是否属 WP-D6 缺陷 | 根因：`core.autocrlf=true` + `.gitattributes` 当时未覆盖 importer fixtures → LF blob 被检出成 CRLF，测试 `text.replace("0\nENDSEC\n0\nEOF\n", …)` 锚点失配。属**仓库集成/工作树字节问题**，已由 `ae127a2` 用 `docs/evidence/waves/**/fixtures/** -text` 固化字节修复；当前工作树 fixture CR 计数=0，W6b 门禁该测试 `ok`，我复跑 6/6 绿。按 Lead 口径不计入 WP-D6 阻塞项 | **pass**（记入 B-1） |

## 实测复跑（命令 + 结果摘要）

统一环境：`export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"`；`TMP/TEMP=G:\newcad\target\tmp`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；`RUST_TEST_THREADS=1`；`CARGO_TARGET_DIR=G:/newcad/target`；`cargo -j 1`；输出先重定向到 `target/tmp/rev_*.log` 再读。**先等后台 W6b 门禁结束（`docs/evidence/waves/W6b/gates.summary` 出现 `ALL_GATES=`）后才跑 cargo**。

| # | 命令（实测） | 结果原文摘要 | 判定 |
|---|---|---|---|
| R1 | `cargo test -j 1 -p aether-kernel --test wp_d6_dxf_iges_import` | exit 0；`running 9 tests` → **9 passed; 0 failed; 0 ignored**（`dxf_plate_with_hole_fixture_has_two_loops_and_exact_area`、`dxf_half_disc_arc_area_is_exact`、`dxf_l_shape_lwpolyline_area_is_exact`、`dxf_open_chain_and_bowtie_are_refused`、`dxf_layer_filter_…`、`iges_fixture_curve_counts_and_transform`、`iges_surfaces_only_and_garbage_are_refused`、`imported_plate_profile_carries_its_hole_into_the_extrusion_form`、`imported_profile_extrudes_to_area_times_height`） | **PASS** |
| R2 | `cargo test -j 1 -p aether-app --test wp_d6_dxf_iges_import` | exit 0；`running 6 tests` → **6 passed; 0 failed; 0 ignored**，含三条必需判据 `import_dxf_profile` / `import_iges_curves` / `unreadable_dxf_iges_is_explicit` 全 `ok` | **PASS** |
| R3 | `cargo test -j 1 -p aether-mcp --test wp_d6_import_dxf_iges` | exit 0；`running 5 tests` → **5 passed; 0 failed; 0 ignored** | **PASS** |
| R4 | `cargo test -j 1 -p aether-app --test wp_d6_dxf_iges_import -- --nocapture` | exit 0；首手数值：`[WP-D6] plate-with-hole area 7685.840734641020390 mm^2 vs closed form 7685.840734641020390 (delta 0.000e0)`；`[WP-D6] IGES area 16314.159265358979610 mm^2 vs closed form 16314.159265358979610 (delta 0.000e0)`；6 passed | **PASS** |
| R5 | `cargo test -j 1 -p aether-kernel --test wp_d6_dxf_iges_import -- --nocapture` | exit 0；`[WP-D6] L-shape extrusion: volume 40000.000000000 mm^3, area x height 40000.000000000 mm^3, relative 0.000e0`；9 passed | **PASS** |
| R6 | **analytic 构建**：`CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-app --no-default-features --test wp_d6_dxf_iges_import` | exit 0；**6 passed; 0 failed**（复用门禁的 analytic 构建目录，避免污染默认 target；命令中已显式记录该 target 目录） | **PASS** |
| R7 | **analytic 构建**：`CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-mcp --no-default-features --test wp_d6_import_dxf_iges` | exit 0；**5 passed; 0 failed** | **PASS** |

**后台门禁交叉核对（Lead 的 W6b，非本审命令，HEAD 同为 `ae127a2`）**：`docs/evidence/waves/W6b/gates.summary` = `FMT=0 CLIPPY_DEFAULT_OCCT=0 CLIPPY_ANALYTIC=0 DOCS_GATE=0 TEST_DEFAULT_OCCT=0 TEST_ANALYTIC=101 TEST_OCCT_CRATES=0 … ALL_GATES=0`。其中默认 OCCT 全量套件 **727 passed / 0 failed / 0 ignored（109 个测试二进制）**，WP-D6 三个测试目标全绿（app 6/6、kernel 9/9、mcp 5/5）；analytic 相位里 WP-D6 的 app 6/6、kernel 9/9 也绿。
`TEST_ANALYTIC=101` 的红**与 WP-D6 无关**：是 `crates/aether-kernel-occt/tests/fatal_defects.rs` 12 条测试在 `--no-default-features` 下 `unwrap()` 到 `"built without occt feature"`（`ae127a2` 只给另外 8 个 occt 测试补了 `#![cfg(feature="occt")]`，漏了它）；该 crate WP-D6 0 行改动。analytic 相位因 cargo 遇首个失败目标即停，故 mcp 的 WP-D6 测试没在门禁里跑到——我用 R7 单独补测，5/5 绿。审查期间 `875d667` 已补齐 `fatal_defects.rs` 等 5 个文件的 `#![cfg(feature="occt")]`（自称 `--workspace --no-default-features => EXIT 0`），本审未复跑该 workspace 命令，见 B-9。

**R1–R7 的执行树**：WP-D6 相关文件在 `ae127a2` 与 `875d667` 之间无任何差异（`875d667` 只改 `crates/aether-kernel-occt/tests/` 5 个文件），故 R1–R7 对 `86e688f` 合入的 WP-D6 内容等价。

**证据日志可复现性备注**：`raw/final_suite_merged.log` 与 `raw/final_suite_required_command.log` 只带 worktree 路径（`G:\newcad\.worktrees\WP-D6`）与 target 路径，未内嵌 git sha；`proven_red.json` 用文字声明被测树 = `5f386be`。日志内容自洽（383/0/0 与 61 个 `test result:` 块、58 个二进制一致），但**证据格式本身不能密码学绑定到 sha**（属全项目证据格式共性，非本包伪造）。

## 阻塞项（每条标注【必修】或【建议】）

**必修：0 条。** 三条任务判据在最新 master 上全部实测绿，proven-red 结构性成立，数字可复算，诚实性三段齐备，Gate-S 草案与 case_change_record 一致。以下 10 条均为【建议】（不影响"能力为真"的结论，但建议在 WP-X1/后续门禁前处理）。

| # | 级别 | 内容 |
|---|---|---|
| B-1 | 【建议】 | **测试对行尾敏感（已修，需保持）**：`crates/aether-app/tests/wp_d6_dxf_iges_import.rs:368` 与 `crates/aether-kernel/tests/wp_d6_dxf_iges_import.rs:104` 用 `text.replace("0\nENDSEC\n0\nEOF\n", …)` 做 fixture 注入，依赖工作树字节为 LF。`core.autocrlf=true` 曾把 fixture 检出成 CRLF，导致 `unreadable_dxf_iges_is_explicit` 在 W6 门禁红（仓库集成问题，非实现缺陷）；`ae127a2` 已用 `.gitattributes`（`docs/evidence/waves/**/fixtures/** -text`）固化字节，当前 6/6 绿。建议后续新增 fixture 一律沿用该规则，或把测试改成先 `replace("\r\n","\n")` 再做锚点，避免同类问题复发。 |
| B-2 | 【建议】 | **"测试二进制数"口径不准**：`raw/final_suite_merged.log` 的 61 个 `test result:` 块 = **58 个测试二进制 + 3 个 doc-test 块**（`grep "^     Running "` = 58）；`proven_red.json` 的 pre-merge "58 binaries" 同样是块数（实际 55 二进制 + 3 doc-test）。`383 passed / 0 failed / 0 ignored` 本身正确。建议报告改称"58 个测试二进制 + 3 个 doc-test 块"或统一称"61 个 test target"。 |
| B-3 | 【建议】 | **REPORT §4 两处 +/− 与 numstat 不符**：`aether-mcp/src/tools.rs` 实际 **+574/−7**（报告写 +572/−13），`server.rs` 实际 **+6/−4**（报告写 +5/−5）；两者合计 581 / 10 与报告的总量一致，属拆分笔误。其余行数（app `server.rs` +162、`lib.rs` +5、三个新模块 1163/904/1601）与 numstat 一致。 |
| B-4 | 【建议】 | **REPORT §2 判据 3 写"11 个坏请求"，实测 12 个**：5 类 DXF 坏件 + 段内 SPLINE + 3 类 IGES 坏件 + 3 组坏参数 = 12（报告自己的列举也是 12 项）。 |
| B-5 | 【建议】 | **部分成功（`degraded=true`）路径无测试**：126 只计数不转换、非共面不出 profile、DXF out-of-plane 投影、IGES T 段对账不符四条路径实现里都有（`tools.rs:1803-1819/1911-1937`、`iges_import.rs:680-700`），但现有测试只断言 `degraded==false`，**没有一条断言 `degraded==true` + `degraded_reason` 非空**。契约 D15.1/D-024"部分成功必须带 warning"在本 WP 是"实现有、未验证"。建议补 1 条 126-only IGES（或非共面 IGES）的 `degraded` 断言。 |
| B-6 | 【建议】 | **REPORT §4 交叉引用悬空 + 契约字段决策未入 §5**：§4 写"用自述字段表达同一套诚实语义，这一点见 §5 的决策点"，但 §5「需要 Lead 决策」只有 scope / Gate-S 语料 / 第三方实件三条，没有"是否新增契约字段"这条。建议补进 §5（Lead 需明确：2D 草图 profile 不进 D17 `RepresentationKind` 是否追认）。 |
| B-7 | 【建议】 | **Gate-S 草案在冻结 instrument 落地前不可运行（已声明）**：3 个断言类型（`profile_summary`/`profile_area`/`curve_entity_counts`）+ 2 个 http step 字段（`body_from_file`/`body_from_step_json`）在 `tools/gate_s/**` 中不存在；`load_cases` fail-closed（未知 expect key 直接 raise）、`driver.py` 只认 `step["body"]`。REPORT §5.2 已声明并请求 gate-fix 排期，`case_change_record` 与草案逐条一致。建议 gate-fix 落地后把这 7 条并入冻结语料并实跑出 pass/lie（断言设计本身经复算能判死"弦多边形充面积"与"静默丢实体"两类 lie）。 |
| B-8 | 【建议】 | **proven_red 红日志是 rustfmt 之前的测试文件版本**：红日志在 `154e0e1` 的测试文件上采集，行号与最终文件对不上（如 app 红日志 `:412` 现为 `:460`）。我用"去注释 + 去空白后的 token 流"比对 `154e0e1` 与 `db077a5` 三个测试文件：app 差 1 个字符（rustfmt 给元组补的尾逗号）、kernel 差 1 个字符（同理）、mcp 完全相同 → **断言语义零变化**，红证据对最终测试仍有效。建议 REPORT §3 注明红日志对应的测试文件版本，避免后人误判"红日志对不上代码"。 |
| B-9 | 【建议】 | **W6b analytic 门禁红在别处（审查期间已被 `875d667` 修掉，需复验）**：本审基线 `ae127a2` 上 `crates/aether-kernel-occt/tests/fatal_defects.rs` 12 条测试在 `--no-default-features` 下 `unwrap()` 到 `"built without occt feature"`，导致 `TEST_ANALYTIC=101`、`ALL_GATES=0`，并因 cargo 遇首个失败即停而使 analytic 相位后续包（含 mcp 的 WP-D6 测试）未跑到。该 crate 与 WP-D6 无关（0 行改动）；审查期间 `875d667` 已给 `fatal_defects.rs` 等 5 个文件补 `#![cfg(feature="occt")]` 并自称 `cargo test --workspace --no-default-features => EXIT 0`。建议 Lead 在下一轮门禁（W6c）里复验该结论；WP-D6 自己的 analytic 测试本审已单独验证绿（R6/R7）。 |
| B-10 | 【建议】 | **第三方 DXF/IGES 实件基准未覆盖（已声明）**：M05 的 register note 要求第三方基准件；WP-D6 的 9 个 fixture 全部由 `generate.py` 构造（我已独立复核 4 个关键 fixture 的几何与闭式值）。REPORT §2 `not_covered` ③ 已显式声明，不假装覆盖。是否补第三方实件需 Lead 决策。 |

## 结论

**可信。**

一句话理由：三条判据所在的 `crates/aether-app/tests/wp_d6_dxf_iges_import.rs` 在最新 master（`ae127a2`；审查期间 `875d667` 只动 `aether-kernel-occt` 测试、不触及 WP-D6）上实测 **6/6 绿**（`import_dxf_profile` / `import_iges_curves` / `unreadable_dxf_iges_is_explicit` 全 `ok`），kernel 9/9、mcp 5/5、analytic 下 app 6/6 与 mcp 5/5 也全绿；断言是逐字段几何/面积（绝对 1e-6 对闭式常量，独立复算逐位一致）而非空转；proven-red 在 base `ce63ed1` 上结构性成立（base 无路由/无工具/无模块）；REPORT 的 fixed/resolved/not_covered 三段齐备、部分成功走 `degraded`+原因而非静默；未改契约、未改 `tools/gate_s/**`、未删/跳过既有测试；唯一 W6 门禁红灯是 `core.autocrlf` 的仓库集成问题且已由 `ae127a2` 修复并复验绿——因此能力为真、证据可信，10 条建议项不改变该结论。
