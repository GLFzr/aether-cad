# WP-K6 独立审查（补审查）

> 审查代理：rev-bf1（无实现记忆的独立审查代理，非作者）。
> 审查方式：只读核对实现/测试/证据 + 在当前 master 复跑判据测试。**未修改任何产品代码、测试或其它证据**；本文件是唯一改动内容。
> 审查时 master HEAD：`167f7b1`（K8 合并后）。**复审：2026-12-07，按 Lead 指令复核实现代理的补正提交 `2038842`（证据层，已由 `721b65a` 合入 master），复审时 master `bbd9c6f`。**

## 审查对象与基线（实现 commit、合并 commit、范围）

| 项 | 内容 |
|---|---|
| WP | WP-K6「变换（M11 子集）」：DSL `translate` / `rotate` / `scale` + `GeometryKernelTrait` 两个新方法（两后端实现） |
| fork point | `8fffb25`（`master@8fffb25`，Contract v3.2 之前） |
| 受阻记录 | `ad41e0a`（stop-and-report：trait 定义在契约 crate，红线 2 要求停手上报；Lead 以 **D-017** 追认方案 A 后解冻） |
| 实现 commit | `1e6258c`（实现 + 证据同一提交：contracts/trait/两后端/evaluator/tests/REPORT/proven_red） |
| 合并 commit | `3330e66`（merge `task/WP-K6` 到 master；`git diff 1e6258c 3330e66` 的产品/测试内容即 master 侧改动，K6 自身改动未被改写） |
| 补正 commit | `2038842`（`docs(wp-k6): add fixed/resolved/not_covered and raw evidence`；13 个文件 **全部在 `docs/evidence/`**，+840/−11；未改产品/测试）；合并 commit `721b65a`（`merge task/WP-K6-fix into master`） |
| V3 §4.3 scope | `crates/aether-lang/**`、`crates/aether-kernel/src/tessellator.rs`、`crates/aether-kernel-occt/src/lib.rs` |
| D-017 授权追加 | `crates/aether-contracts/src/lib.rs`（+2 默认 `Err` 方法、+`ConstructiveOpKind::Transform`）、`docs/evidence/T15.0b_contract.md`（Contract v3.2 附录，只增不改）、`crates/aether-kernel/src/exact_features.rs`、`crates/aether-kernel-occt/src/primitives.rs`、parser/AST/lexer（实际不需要改） |
| 超出 D-017 逐字列表 | `crates/aether-kernel/src/auto_kernel.rs`（+38 行路由）——REPORT §4.3 已自述并请 Lead/审查确认（本审查意见见建议 B4） |
| 契约 | Contract v3.2 附录（`T15.0b_contract.md:450-486`）：D11 方法集 20→22、单位/角度制/容差/诚实条款、`ConstructiveOpKind::Transform`；机器可检形式 `crates/aether-contracts/tests/contract_v3_2.rs` |
| 审查时门禁背景 | `W6c`（HEAD `875d667`）：`FMT / CLIPPY_DEFAULT_OCCT / CLIPPY_ANALYTIC / DOCS_GATE / TEST_DEFAULT_OCCT / TEST_ANALYTIC / TEST_OCCT_CRATES` 全 `0`；`ALL_GATES=0` 仅因 `TESTNAME_MISSING_ANALYTIC_IN_ANALYTIC=63`（OCCT-only 测试名被 analytic 构建有意排除，W0 台账待重采，与本 WP 无关）。**复审时最新门禁 `W6d`：`ALL_GATES=1`**——上述七项全 `0`，且三份测试名台账 `MISSING_*` 全 `0`（`docs/evidence/waves/W6d/gates.summary`，读于 2026-12-07 19:48）。K6 测试在 W6c/W6d 中均 ok：`wp_k6_transforms`（lang）7 tests、`wp_k6_transforms_contract` 2 tests、`wp_k6_transforms`（OCCT crate）3 tests、`wp_k6_transforms_auto` 1 test；analytic 下 OCCT-only 两个目标为 0 test（`875d667` 门控）。 |

## 逐条核对表（声明 → 证据位置 → 判定）

| # | 报告/判据声明 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | DSL `translate/rotate/scale` 三算子：`translate(dx,dy,dz)`（含位置参数）、`rotate(axis="x"|"y"|"z", angle=度)`、`scale(factor)`；步类型 `ConstructiveOpKind::Transform`、`feature_name` 保留算子名 | `crates/aether-lang/src/evaluator.rs` `execute_call_on_kernel` 的三个分支 + `transform_base`/`get_scalar_at`/`get_text_at`/`rotation_axis_vector`；测试 `wp_k6_transforms.rs` 7 条、`wp_k6_transforms_contract.rs::transform_steps_are_classified_as_transform` | pass（复跑 7 + 2） |
| 2 | 非法输入显式 `Err`（不静默）：`scale` factor≤0/非有限、`rotate` 未知轴/非有限角、非有限 `translate` delta、无 base solid；每个负向测试配合法近邻 | 上述 evaluator 分支 + tests `non_positive_or_non_finite_scale_is_error` / `unknown_rotation_axis_is_error` / `transform_without_a_solid_is_error`（均含合法近邻 `scale(1.0)`、`rotate(angle=0)`） | pass（复跑绿） |
| 3 | 契约只增不改：trait +2 方法（默认显式 `Err`，不是 `Ok(base_handle)`）、`ConstructiveOpKind::Transform` 变体 | `crates/aether-contracts/src/lib.rs:693-712`（默认实现 `Err("…unsupported by this kernel…")`）；`crates/aether-contracts/tests/contract_v3_2.rs` 3 tests（`default_rotate_solid_is_explicit_unsupported_err`、`default_scale_solid_is_explicit_unsupported_err`、`Transform` serde 往返） | pass（复跑 3/3） |
| 4 | 解析后端：`rotate` 用 `UnitQuaternion`+`Isometry3` 并**保留 `exact_brep`**（等距变换）；`scale` 绕**世界原点**、按类别缩放顶点/解析面参数、`exact_brep = None`（D17 表示诚实，不把未缩放解析体当缩放结果） | `crates/aether-kernel/src/exact_features.rs` `rotate_brep_solid`（约 L1879）/`scale_brep_solid`（约 L1915，`out.exact_brep = None`）；`crates/aether-kernel/src/tessellator.rs` 委托 | pass（代码核对；判据测试覆盖 bbox/体积/面积/质量闭式） |
| 5 | OCCT 后端：`Solid::rotate(origin, axis, rad)` / `Solid::scale(origin, factor)`，返回新 handle；`--no-default-features` 的 shell kernel 显式 `BUILT_WITHOUT_OCCT` | `crates/aether-kernel-occt/src/primitives.rs` `rotate_solid`/`scale_solid`；`crates/aether-kernel-occt/src/lib.rs` trait impl（约 L475/L485）与 shell kernel（约 L777/L787） | pass（OCCT 测试 3 条复跑绿） |
| 6 | AutoKernel 路由：跟随 base handle 归属（解析→解析、OCCT→OCCT），transform 不跨后端、不造桥、不写 `FallbackRecord` | `crates/aether-kernel/src/auto_kernel.rs` `rotate_solid`/`scale_solid`（约 L1176/L1193）；测试 `wp_k6_transforms_auto.rs`（解析/OCCT 归属 + `fallbacks().is_empty()`） | pass（复跑 1/1） |
| 7 | 判据真实断言（非空转/自证）：`translate_then_measure_is_exact`（bbox/centroid 精确到 1e-9、体积 rel 1e-12、水密）；`rotate_preserves_volume`（90° bbox 手算 + 37°/180° 体积 rel 1e-12 + 质心到 z 轴距离不变）；`scale_sets_bbox`（factor=2：体积 ×8、面积 ×4、bbox ×2、mass 25.12 kg；factor=0.5 反向） | `crates/aether-lang/tests/wp_k6_transforms.rs` 三条判据（闭式期望值） | pass（复跑 7/7） |
| 8 | 精度口径披露：解析路径 rel 1e-12、OCCT 路径 rel 1e-6（GProp/`BRepBuilderAPI_Transform` 数值差），解析容差**不得**放宽到 OCCT 容差 | REPORT §2 判据 2/7、§4.2；`T15.0b_contract.md:484`（v3.2 §6）；两条测试文件头注释 | pass（口径写清且测试分别按 1e-12 / 1e-6 断言） |
| 9 | 三条判据有 proven-red：fork-point 产品代码上 `0 passed; 7 failed`、exit 101，原因是 evaluator 对三算子 `Unsupported AetherScript pipeline operation '<op>'` | `proven_red.json`（`pre_fix_product_commit=8fffb25`、`exit_code=101`、`result_line`、7 条 failure message）；**补正后**原始日志 `raw/proven_red_lang_0p7f.log`（0 passed / 7 failed；panic 行号 333/382 与定版测试文件逐行一致）；REPORT §3 | pass（原始日志与机读记录一致；测试文件 sha256 记录值不可复核，见 B7） |
| 10 | 套件数字：`cargo test -p aether-lang -p aether-kernel` = 87 passed（21 binaries）；`cargo test -p aether-kernel-occt --features occt` = 84 passed（13 binaries）；fmt/clippy 全 workspace 通过 | **补正后** `raw/tests_lang_kernel_default_87p0f.log`（21 个 `test result: ok`、求和 87/0）、`raw/tests_kernel_occt_84p0f.log`（13 个、84/0）、`raw/criteria_lang_7p0f.log`（7/0 且含 `translate:`/`rotate:`/`scale:` 实测值）、`raw/criteria_occt_3p0f.log`（3/0）、`raw/criteria_auto_kernel_1p0f.log`（1/0）、`raw/contract_v3_2_3p0f.log`（3/0）、`raw/clippy_workspace_all_targets_0w.log`（Finished、无 warning）、`raw/fmt_all_check_fix_branch.log`（补采，exit 0）；`raw/README.md` 说明冻结口径与「当前 master 不可复现」原因 | pass（逐文件复核计数一致；fmt 为 2026-12-07 补采并已注明口径） |
| 11 | 三个数 `fixed / resolved / not_covered` | **补正后** REPORT 首行补正块 + §6：`fixed = 0`、`resolved = 3`、`not_covered = 8`（N1–N8）；给定义/分母（在范围内 register 条目 = 1，M11）/不宣称边界（不宣称 M11 修好；条目级 resolved=0；`resolved=3` 是按 Lead 指定判据口径并注明 V3 §1 原义差异） | pass（三数齐、口径诚实、无过度声明） |
| 12 | Gate-S 用例 + `case_change_record` | **补正后** `gate_s_cases/wp_k6_cases_draft.json`（5 条：analytic 3 + occt 1 + 非法 1）+ `docs/evidence/gate_s/case_change_records/WP-K6.json`（`kind=draft_only`、`files_modified_in_gate_s=[]`）；REPORT §5-4 已删除 D-009 豁免并更正引用 | pass（草案 + 登记合规；正式并入 `tools/gate_s/cases/` 归 WP-X1 = REPORT N5；`tools/gate_s/**` 未改） |
| 13 | 既有测试 0 修改/0 删除/0 放宽、`baseline_changes/ledger.jsonl` 无条目 | `git show 1e6258c --name-only`：测试只新增 5 个文件、未改既有测试；`grep -n 'K6' docs/evidence/baseline_changes/ledger.jsonl` 为空；补正 commit `2038842 --name-only` 全部为 `docs/evidence/**` | pass |
| 14 | `ConstructiveOpKind` 新变体无穷尽 match 破坏 | `boolean.rs` `clauses_for` 与 `brep.rs` `match op` 均带 `_ => Err(...)` 兜底（提交时 `brep.rs` 约 L2001/L2096）；当前 workspace 编译/clippy 通过（W6c/W6d `CLIPPY_DEFAULT_OCCT=0`、`CLIPPY_ANALYTIC=0`） | pass |
| 15 | 改动文件计数 | REPORT §4.1 已勘误为 **8 个改动文件**（7 代码 + 1 契约文档）+ 5 个新增测试 | pass（B5① 已关闭） |
| 16 | 补正不夹带：只改证据层，不重写既有声明 | `git show 2038842 --name-only` 13 个文件全部 `docs/evidence/**`；`git diff 8609d58 master -- docs/evidence/waves/WP-K6/REPORT.md` 为**纯增量**（补正块、raw 引用、§5-4/§5-7/§6，无删除既有诚实披露） | pass |

## 实测复跑

环境：Windows；`cargo`/`rustc` 1.99.0；`-j 1`、`RUST_TEST_THREADS=1`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；日志 `target/tmp/review_bf1/`（不入库）。树：`167f7b1`；K6 五个测试文件与 merge `3330e66` 相比只有 Lead 门禁卫生提交 `875d667` 给 `crates/aether-kernel-occt/tests/wp_k6_transforms.rs` 加的 1 行文件级 `#![cfg(feature = "occt")]`，断言未变。

| # | 命令 | 实测 |
|---|---|---|
| 1 | `CARGO_TARGET_DIR=G:/newcad/target cargo test -j 1 -p aether-lang --test wp_k6_transforms --test wp_k6_transforms_contract` | **7 passed / 0 failed**（三条判据 + 位置参数 + 2 条非法输入）+ **2 passed / 0 failed**（Transform 归类、kernel NaN/零轴守卫），exit 0 |
| 2 | `cargo test -j 1 -p aether-contracts --test contract_v3_2` | **3 passed / 0 failed**，exit 0 |
| 3 | `cargo test -j 1 -p aether-kernel-occt --features occt --test wp_k6_transforms` | **3 passed / 0 failed**，exit 0 |
| 4 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k6_transforms_auto` | **1 passed / 0 failed**，exit 0 |
| 5 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-lang --no-default-features --test wp_k2_local_selectors --test wp_k6_transforms --test wp_k6_transforms_contract` | wp_k6：**7 + 2 passed / 0 failed**，exit 0（解析后端/无 OCCT 配置） |
| 6 | 门禁交叉核对：`docs/evidence/waves/W6c/gates.log` / `W6d/gates.summary` | W6c：K6 四个测试目标全 ok（`wp_k6_transforms` 7、`wp_k6_transforms_contract` 2、OCCT crate 3、auto 1），`TEST_DEFAULT_OCCT=0`、`TEST_ANALYTIC=0`、`TEST_OCCT_CRATES=0`；**W6d：`ALL_GATES=1`（七项门禁全 0，三分台账 missing 全 0）** |

**复审复核（2026-12-07，补正 `2038842`）**：

| # | 复核项 | 方法 | 结果 |
|---|---|---|---|
| R1 | 三数是否真齐、口径是否诚实 | 读补正版 REPORT（首行 + §6 + §6.1）；对照 `register.json` 的 M11（class M / `status_now=open` / `single_round_possible=no`） | 三数齐（首行与 §6 同时出现）；`fixed=0` 与 M11 open 一致；`resolved=3` 为 Lead 指定判据口径且**显式写明** V3 §1 原义差异与条目级 resolved=0；`not_covered=8`（N1–N8）逐条真实且不虚增未声明的能力域；分母（M11 一条）写明；**不宣称 M11 修好**。口径诚实。 |
| R2 | raw 日志是否可复核 | 对 9 个日志逐个 `grep -c "test result"` + 求和；检查 criteria 日志含实测输出行；检查 proven-red 日志 panic 行号与定版测试文件对应 | 21 块/87 passed、13 块/84 passed、criteria 7/3/1、contract 3/0 全部与 REPORT 一致；criteria 日志含 `translate:`/`rotate:`/`scale:` 实测值（与独立复跑值一致）；proven-red 日志 0 passed/7 failed，panic 行 333/382 与定版测试文件（`fn non_positive…`@328、`fn transform_without…`@379）逐行吻合；fmt 日志为补采且 README 已注明口径；clippy 日志 `Finished` 无 warning。**可复核。** |
| R3 | Gate-S 草案是否可用 | 用 `tools/gate_s/model.py` 的 `assertion_types_in` + `EXPECT_PARAMS`/`ALL_ASSERTION_TYPES` 校验 5 条草案的 `expect` 键 | 5 条全部命中已注册断言类型，0 未知键（`http`/`watertight`/`volume_expect`/`bbox_tol_mm`/`status_on_failure`/`error_text`/`no_stale_state`）；`case_change_record` 为 `draft_only` 且 `files_modified_in_gate_s=[]`（红线 3 未破）。 |
| R4 | 补正是否只动证据层 | `git show 2038842 --name-only`；`git diff 8609d58 master -- docs/evidence/waves/WP-K6/REPORT.md` | 13 个文件全部 `docs/evidence/**`；REPORT 差异为纯增量、无删除既有诚实披露；`proven_red.json` 未改（其中 sha256 记录值仍为旧值，见 B7）。 |
| R5 | 合并路径 | `git log` / `git merge-base --is-ancestor` | `2038842` 经 `721b65a` 合入 master；master 现为 `bbd9c6f`。 |

注 1：本轮 analytic 首跑曾因 `target/analytic` 中 K8 合并前的陈旧 `aether-contracts` rlib 报 `E0425 NurbsPatchInput`；K8 合并后重建即通过（上表第 5 行）。该现象与 K6 无关，已排除。
注 2：复审复核所需命令仅 `grep`/`awk`/只读 `python`（`model.py` 导入）与 `git show`，未 checkout/reset/stash/rebase，未改动任何文件。

## 阻塞项

| 编号 | 级别 | 状态 | 内容 |
|---|---|---|---|
| K6-B1 | **【必修】** | **已修复（复核通过）** | REPORT 缺 `fixed / resolved / not_covered`。补正 `2038842` 已在首行 + §6/§6.1 补齐 `fixed=0 / resolved=3 / not_covered=8`，并给出定义、分母（M11 一条）、不宣称边界（不宣称 M11 修好；条目级 resolved=0；`resolved=3` 的 Lead 口径与 V3 §1 原义差异写明）。复核见 R1：口径诚实、无过度声明、无静默降级。 |
| K6-B2 | 【建议】 | **已修复** | 证据缺 raw 日志。补正新增 `raw/` 9 个日志 + `raw/README.md`（命令/环境/tree/commit/冻结口径与"为什么当前 master 不能复现同样计数"），复核见 R2 全部一致；fmt 日志为 2026-12-07 补采并已注明。 |
| K6-B3 | 【建议】 | **已处理（草案 + 登记）** | Gate-S 缺失且 D-009 引用不当。补正新增 5 条草案 + `case_change_record`（`draft_only`），并用 `model.py` 校验断言类型合法（R3）；D-009 豁免引用已在 REPORT §5-4 更正删除。正式并入 `tools/gate_s/cases/` 与 fast 对照归 Gate-S owner / WP-X1（REPORT N5，红线 3 下合规）。 |
| K6-B4 | 【建议】 | **仍开放（需 Lead 决策）** | D-017 未逐字授权的 `auto_kernel.rs`（+38 行）需 Lead 追认。补正未涉及（仍为证据层）；审查确认它是「两后端都实现」判据在产品路径上的最小必要条件（`AutoKernel` 是 OCCT feature 下 evaluator 实际持有的 `&dyn GeometryKernelTrait`；不路由则 OCCT 句柄的 rotate/scale 落到默认 `Err`），形式与既有 `translate_solid`/`mirror_solid` 一致，不跨后端、不造桥、不写 `FallbackRecord`；建议 Lead 以 D-0xx 追认，而不是回退。 |
| K6-B5 | 【建议】 | ① **已修复**；② **已如实登记** | ①「9 个改动」已勘误为 **8 个改动文件**（REPORT §4.1，已复核）。② transform 缺省参数静默取默认（`rotate`→axis="z"/angle=0、`scale()`→factor=1.0、`translate()`→delta=0，拼错参数名被忽略，可静默 no-op）——补正轮禁止改产品/测试，已作为 **not_covered N4**（REPORT §5-7、§6.1）如实登记并建议 Lead 决定是否开契约 v3.2 修订；处理方式诚实（不是隐藏）。 |
| K6-B6 | 【建议】 | **已修复** | proven-red 层级限制。REPORT §3 已显式写明：fork-point 上 `rotate_solid`/`scale_solid` 不存在 ⇒ kernel/OCCT 级测试不可编译、不存在 kernel 级 proven-red；只声称 DSL 级红（可在 fork-point 复现），OCCT/AutoKernel 绿测仅是契约变更后新增覆盖。 |
| K6-B7 | 【建议】（新，低风险证据注记） | **开放** | ① REPORT §2 判据 4 与 `proven_red.json` 记录测试文件 sha256 `05ac3cca…`，但定版测试文件（`1e6258c` 起、经 `3330e66` 合入 master 且此后未变）的 sha256 实为 **`72e661b2…`**（git blob/LF）或 **`97074189…`**（Windows CRLF 工作树），两者皆不等于记录值；而 raw red 日志的 panic 行号（333/382）与定版文件逐行吻合 ⇒ **日志本身可信、仅该哈希无法复核**，建议改为记录 git blob sha256 或注明采集口径。② `case_change_record.created_at` 记 `2026-12-07T19:50:00+08:00`，晚于补正 commit 时间 `19:43:31` 约 7 分钟，属记录时间戳小瑕疵（不影响内容）。 |

## 结论

**可信（B1 已修，附复核说明）。**

理由：原「有条件可信」的唯一硬性合规阻塞（K6-B1：REPORT 缺 V3 强制三段报数）已由证据层补正 commit `2038842`（经 `721b65a` 合入 master）修复，且复核口径诚实——`fixed=0` 与 register M11 仍 `open` 一致、`resolved=3` 明确限定为 Lead 指定的判据口径并声明**不宣称 M11 修好/条目级 resolved=0**、`not_covered=8`（N1–N8）逐条真实、分母写明；`raw/` 9 个日志逐文件复核与 REPORT 数字一致（21 块/87 passed、13 块/84 passed、criteria 7/3/1、contract 3/0、proven-red 0/7、clippy 0 warning、fmt exit 0），Gate-S 5 条草案经 `model.py` 校验合法并登记 `draft_only`，补正只动 `docs/evidence/**`、REPORT 为纯增量。代码与判据测试的独立复跑结论不变（三条闭式判据、两后端 + AutoKernel 路由、契约默认 `Err`、非法输入拒绝全绿；解析 1e-12 / OCCT 1e-6 容差口径未放宽）。仍留给 Lead 的开放项只有 B4（AutoKernel +38 行追认，属决策非缺陷）与 B7（低风险证据注记，不影响代码/判据可信）。
