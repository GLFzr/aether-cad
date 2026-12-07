# WP-D6 独立审查

> 审查代理：无实现记忆的独立审查（rev-d6）。只写本文件，未改任何产品代码/测试/其它证据。
> 状态：**草稿**——静态审查已完成；「实测复跑」一节待后台 W6b 门禁释放构建机后补齐（届时 amend 本文件）。

## 审查对象与基线（commit、分支、范围、审查时间）

| 项 | 值 |
|---|---|
| 仓库 / 分支 | `G:\newcad`（`/g/newcad`），`master` |
| 审查基线 HEAD | `ae127a2`（W6 红灯 triage 修复：`.gitattributes` 固定 importer fixture 字节 + occt 测试 feature gate；不含任何 WP-D6 产品/测试改动） |
| WP-D6 合并 commit | `86e688f`（merge `task/WP-D6` into master；parents `b659d03` + `db077a5`），`git show --stat` = 41 files, **+9542 / −11** |
| WP-D6 分支 | `task/WP-D6`；base `ce63ed1`（= `e99614b` 的父提交，WP-D5 STEP import）；WP-D6 自身提交 `e99614b`（readers）、`154e0e1`（产品入口+门）、`dc5d3e0`（证据），另有 3 个 master 合并提交（`5f386be`、`b632219`、`db077a5`），合计 6 个 |
| 计划判据 | `docs/NEXT_ROUND_PLAN_V3.md:148`（任务书写的 171 行实为 WP-I7 行；WP-D6 行在 148）：动作「外部 DXF/IGES 读入」，判据 `import_dxf_profile`，scope「io 层」 |
| 证据 | `docs/evidence/waves/WP-D6/{REPORT.md,proven_red.json,gate_s_cases_draft.json,fixtures/,raw/*.log}`、`docs/evidence/gate_s/case_change_records/WP-D6.json` |
| 审查时间 | 2026-12-07 18:17–（Asia/Shanghai） |

**实际改动面（`git show --stat 86e688f` 与逐提交核对）**：新增 `crates/aether-kernel/src/{profile2d,dxf_import,iges_import}.rs`（1063/897/1519 → 合并后 1163/904/1601 行）、`lib.rs` +5；`crates/aether-app/src/server.rs` +162；`crates/aether-mcp/src/tools.rs` +581/−13、`server.rs` +10/−10；三个新测试文件（app 6 / kernel 9 / mcp 5）；证据与 Gate-S 草案。**未改**：`crates/aether-contracts/**`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`、`crates/aether-kernel-occt/src/io.rs`（`git diff ce63ed1 db077a5 -- <这些路径>` 为空 / WP-D6 自身提交为空）。

## 逐条核对表（声明 → 证据位置 → 判定）

| # | 声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | 判据 `import_dxf_profile` 真的断言 DXF 轮廓被正确导入（几何/拓扑/面积） | `crates/aether-app/tests/wp_d6_dxf_iges_import.rs:120`：自产 TOP-view DXF → `profile_count=1`、`area=8000±1e-6`、`bbox=[0,0]..[100,80]`、`entity_record_count=8`、`duplicate_segment_count=4`、`units_source=assumed_mm`；`plate_with_hole.dxf` → 2 环/1 外/1 孔、面积 `8000−100π`（绝对 1e-6）、`entity_counts.LINE=4/CIRCLE=1`、`$INSUNITS=4 declared`；`half_disc.dxf` → `200π`；`l_shape.dxf` → `1600` 精确；`dxf_text` 形式同值 | **pass** |
| 2 | 判据 `import_iges_curves` 真的断言 IGES 曲线/变换/面积 | 同上 `:238`：`curve_count=10`、`line_count=8`、`arc_count=2`、`transformation_count=1`、`transformed_curve_count=4`、`closed_loop_count=3`、面积 `16000+100π±1e-6`、3D bbox 与 2D profile bbox 分开断言；自产 IGES（纯曲面）→ 422 且点名 190 | **pass** |
| 3 | 判据 `unreadable_dxf_iges_is_explicit` 真的断言显式拒绝（非 2xx + 原因 + 无几何） | 同上 `:328`：5 类 DXF 坏件 + 段内 SPLINE + 3 类 IGES 坏件 + 3 组坏参数全部 400/422，JSON 带非空 `error`，且 `area_mm2`/`profile_count` 字段**不存在**；seed 的 `last_final_handle` 未被改动 | **pass** |
| 4 | proven_red：红基线在实现之前的 commit 上采集 | `proven_red.json` + `raw/proven_red_*_baseline.log`：base `ce63ed1` 上 app **0 passed / 6 failed**（`POST /api/import/dxf` → 404 `Not found`）、mcp **0/5**（`Unknown MCP tool 'aether_import_dxf'`）、kernel **编译红** 4×E0432/E0433。独立核对：`git rev-parse e99614b^` = `ce63ed1`；`git show ce63ed1:<server.rs/tools.rs/lib.rs>` 中 `api/import/dxf` / `aether_import_dxf` / `dxf_import` / `profile2d` 出现次数均为 **0** | **pass** |
| 5 | 数字可复算（行数/用例数/体积/误差） | `594`（`ce63ed1`）→ `650`（`154e0e1`）测试属性数，`+56`；逐文件新增 `12+12+12+9+6+5=56` 全部复核一致；`final_suite_merged.log` 383 passed / 0 failed / 0 ignored；`green_app_measured.log` 面积 `7685.840734641020390`、`16314.159265358979610`、delta `0.000e0`；`green_kernel_measured.log` 体积 `40000.000000000` = 面积×高、relative `0.000e0`——用 Python 独立复算 `.15f` 与闭式常量逐位一致 | **pass（1 处口径不精确，见阻塞项 B-2）** |
| 6 | 诚实性：REPORT 有 fixed / resolved / not_covered 三段 | `REPORT.md` §2 报数表：fixed=2、resolved=3、not_covered=3（① IGES 126 只计数不转几何；② 非共面 IGES 不出 2D profile；③ 无第三方 DXF/IGES 实件基准，需 Lead 决策）。三段齐备且 not_covered 没有拿"拒绝"充"修好" | **pass** |
| 7 | 不支持/受限输入显式拒绝并给原因，不静默返回空 | DXF：非支持实体（SPLINE/ELLIPSE/POLYLINE/INSERT）→ `Err` 点名类型（`dxf_import.rs:201-252`，单测 `unsupported_geometric_entity_is_refused_instead_of_skipped`）；无 ENTITIES 段/空体/binary DXF → `Err`。IGES：无任何曲线 → `Err` 并列出实际持有的类型（`iges_import.rs:568-579`）；纯曲面 fixture → 422 点名 128；垃圾 IGES → 4xx。部分成功（126 未转换、非共面、out-of-plane、T 段对账不符）走 `degraded=true` + `degraded_reason`（`aether-mcp/src/tools.rs:1803-1819,1911-1937`），不是静默 | **pass（受限路径无测试，见 B-3）** |
| 8 | 契约 D4/D15 语义（部分成功必须带 warning） | WP-D6 未碰契约；部分成功用自述字段 `profile_representation` / `degraded` / `degraded_reason` / `accuracy` 表达（D17 形状），语义上等价于"部分成功带 warning"。但 REPORT §4 写"这一点见 §5 的决策点"，§5 实际只有 scope / Gate-S 语料 / 第三方实件三条，**交叉引用悬空** | **pass（文档瑕疵见 B-4）** |
| 9 | Gate-S 用例草案符合冻结 schema、能区分 lie | `gate_s_cases_draft.json`：7 条用例的 case 级字段与 `tools/gate_s/cases/a_matrix.json` 同构（id/corpus/class/build/mode/kind/steps/expect/register_ids/title/oracle + `must_fail`）；`expect` 中 `http`/`bbox_tol_mm`/`error_text` 均为 `model.py` 已有类型。**但** `profile_summary`/`profile_area`/`curve_entity_counts` 三个断言类型与 `body_from_file`/`body_from_step_json` 两个 http step 字段在冻结 `tools/gate_s/**` 中不存在（`model.py:23-74`、`driver.py` 仅认 `step["body"]`）；`load_cases()` 对未知 expect key 直接 `raise ValueError`（fail-closed，不会静默放行），故草案在 instrument 落地前**不可运行**——REPORT §5.2 已显式声明并请求 gate-fix 排期。区分 lie 的能力：`profile_area` 用绝对 1e-6 对闭式常量（r=20 半圆的弦多边形按 1e-3 弦高会少报 ~8e-2 mm²，远大于容差），`curve_entity_counts` 按类型精确计数，能判死"弦多边形充精确面积"和"静默丢实体"两类作弊 | **pass（不可运行，已声明；见 B-5）** |
| 10 | case_change_record 与草案一致 | `docs/evidence/gate_s/case_change_records/WP-D6.json` 的 7 条 id、expect 摘要、6 项 instrument 新增请求与草案逐条一致；`no_existing_case_touched=true` 与 `git diff ce63ed1 db077a5 -- tools/gate_s` 为空一致 | **pass** |
| 11 | 既有测试一个不少、断言不放宽 | WP-D6 自身提交只新增测试文件；唯一既有断言改动是 MCP 工具计数 `27→29`（`tools.rs::tool_count_and_names_are_stable`、`server.rs::test_mcp_tool_list_is_stable_and_structurally_valid`），仍为**精确相等**并把两个新名字钉进名字表；`#[ignore]` 两侧均为 0；WP-D6 代码内无 TODO/FIXME/unimplemented | **pass** |
| 12 | 两条产品通道行为一致（HTTP 与 MCP 同一入口） | `crates/aether-app/src/server.rs:656-673` 的 `handle_drawing_import` 直接调用 `aether_mcp::tools::{import_dxf_bytes,import_iges_bytes}`；`handle_tcp_connection` 调用的就是测试用的 `LiveAppBackend::dispatch_http`（`server.rs:1097`），测试确实走发货通道 | **pass** |
| 13 | 判据测试非空转/非自证 | 成功路径必须 `status==200` + `content_type==application/json` + 逐字段几何断言（不是"没报错"）；面积 oracle 是测试里写死的闭式常量，非读者回读；`plate`/`half_disc`/`l_shape`/`rect_and_circle` 四个 fixture 已独立复算（手算 shoelace=1600；`8000−100π`、`200π`、`16000+100π` 与 Python `.15f` 逐位一致；IGES 目录段独立解析出 8×110 + 2×100 + 1×124、D=22/P=11 与 T 段自称一致、4 条线引用变换 1）。唯一"半自证"点是圆弧面积共用 π 因子，`proven_red.json` 的 `oracle_note` 已声明，且同时断言实体普查（不可能偶然自洽） | **pass** |
| 14 | W6 门禁红灯（`unreadable_dxf_iges_is_explicit`）是否属 WP-D6 缺陷 | 根因：`core.autocrlf=true` 且 `.gitattributes` 当时未覆盖 importer fixtures → LF blob 被检出为 CRLF，测试里 `text.replace("0\nENDSEC\n0\nEOF\n", …)` 锚点失配。属**仓库集成/工作树字节问题**，已由 `ae127a2` 用 `docs/evidence/waves/**/fixtures/** -text` 固化字节修复，工作树现为 LF（`l_shape.dxf`/`plate_with_hole.dxf` CR 计数均为 0）。按 Lead 口径不计入 WP-D6 阻塞项 | **pass（记入 B-1 建议）** |

## 实测复跑（命令 + 结果摘要）

> 待后台 W6b 门禁（`docs/evidence/waves/W6b/gates.summary`）结束后补测并 amend。环境：`PATH` 加 `~/.cargo/bin`，`TMP/TEMP=G:\newcad\target\tmp`，`OCCT_ROOT=…occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`，`RUST_TEST_THREADS=1`，`CARGO_TARGET_DIR=G:/newcad/target`，`cargo -j 1`。

（PENDING）

## 阻塞项（每条标注【必修】或【建议】）

（PENDING，随实测补全）

## 结论

（PENDING，随实测补全）
