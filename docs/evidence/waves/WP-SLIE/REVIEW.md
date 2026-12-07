# WP-SLIE 独立审查报告 — 产品默认构建 6 条 Gate-S S 类 LIE 的诚实性修复

> 审查者：无记忆独立审查代理 `rev-slie`｜日期：2026-12-07
> 审查对象：master `b3dc303`（`merge task/WP-SLIE`；分支 tip `a6458ac`；产品修复 commit `2226e88`）
> 审查基线：master `b3dc303` ↔ 其后 master 追加（WP-I8 additive、W7 门禁证据、WP-K9/WP-X1 review 文档）；本文 commit 时 master tip `bb3a2ba`，`b3dc303` 之后本包 6 个产品文件未被非 additive 修改
> 环境：主工作树 `G:/newcad` 先跑 W7 最终门禁；本审所有 cargo 复跑在 W7 结束后进行（复跑 HEAD `c6e9dbf`，其产品代码/测试与 master `bb3a2ba` 逐文件相同，`git diff c6e9dbf..HEAD -- crates` 为空）；git 操作在 `G:/newcad/.worktrees/lead-master`（master）
> 红线遵守：本审**只新建本文档**，未修改任何产品代码/测试/其它证据；未 checkout/reset/stash/rebase。

---

## 1. 审查对象与基线

### 1.1 对象

WP-SLIE 是对 **产品默认（shipped OCCT）构建**在 Gate-S 真实覆盖下测得的 6 条 S 类 LIE 的诚实性返工（不在计划 46 个 WP 之内，但直接决定 Gate-S 硬门）：

| # | case | register | 本包处置 |
|---|---|---|---|
| 1 | `C-SILENT-huge_dim` | S15 | 显式拒绝（声明包络 + 原因 + 清 stale） |
| 2 | `C-SILENT-tiny_dim` | S15 | 显式拒绝（非 body 体积 + 原因 + 清 stale） |
| 3 | `C-SILENT-comments_only` | S02 | 显式拒绝（空程序不是成功求值） |
| 4 | `C-SILENT-unused_solid_dropped` | S11 | 多体聚合快照（volume=各 root 之和、degraded+reason） |
| 5 | `C-AUDIT-S11-two-let` | S11 | 同上 |
| 6 | `C-AUDIT-S16-fillet-truncate` | S16 | **不改产品代码**：产品默认无截断；按 build-semantics 移交 WP-X1 |

裁决依据（仓库内）：`docs/evidence/waves/LEAD_DECISIONS.md` D-046（多体聚合、单 root 逐字节不变、契约只增、责任划分）、D-018（must_fail 的 required-rejection 计入 PASS 的口径）、D-045（WP-X1 的语料/instrument 改动授权）；S16 改判记录在 `docs/evidence/gate_s/case_change_records/WP-X1b-s16-and-strengthenings.json`（批准人 Lead (D-039/D-045)）。

### 1.2 基线（本审核对的真实 commit）

- 合并：`b3dc303`，parents = `018024f`（当时 master）+ `a6458ac`（`task/WP-SLIE` tip）；分支从 `95bfa6c` 开，在 `4559aab` 合入 `task/WP-X1`（`--cases-dir` + pilot 语料 + instrument 扩展）；产品修复 = `2226e88`（parent `4559aab`）。
- **本包自己的产品改动** = `git diff --stat 4559aab..2226e88`：5 文件 **+859/−31**
  （`crates/aether-lang/src/evaluator.rs` +382、`crates/aether-mcp/src/tools.rs` +98、
  `crates/aether-app/src/server.rs` +17、`crates/aether-contracts/src/lib.rs` +9、
  新测试 `crates/aether-app/tests/wp_slie_lie_fixes.rs` +384；与 REPORT §4 表一致）。
- **并入 master 的实际效果** = `git diff --stat b3dc303^1..b3dc303`：**52 文件、0 删除** = 上述 6 文件 + 契约附录 + WP-SLIE 证据 + `tools/gate_s/{README,coverage,model,run,selftest_select}`（来自 X1 分支 merge）+ `docs/evidence/waves/WP-X1/pilot_corpus/*`（6 文件）。**冻结语料 `tools/gate_s/cases/**` 未被本 merge 改动**（`git diff --name-only b3dc303^1..a6458ac -- tools/gate_s/cases` 为空）。
- ⚠️ 任务指定的 `git diff --stat b3dc303^1..a6458ac` 实测为 **168 文件 +78478/−9818**，**不是**本包变更集：分支在 `4559aab` 合过 X1、而 master 已推进到 `018024f`（含 WP-K9 等），该 diff 把"master 有、分支没有"的文件显示成删除、把 X1 带入的 instrument/语料显示成修改。判断本包写范围应使用 `4559aab..2226e88`（WP 自身）与 `b3dc303^1..b3dc303`（并入 master 的效果）。REPORT 引用的个别 `git diff master -- …` 命令在最终拓扑下不可复现（见 §5 S-2/S-3），但**实质不变量成立**。
- master 之后仅追加：WP-I8 的 additive 变更（`crates/aether-contracts/src/lib.rs` +172、`evaluator.rs` +85：齿轮/螺旋/螺纹），W7 门禁日志/计数，WP-K9/WP-X1 review 文档与 X1 review F1/F2 文档修正；**本包 6 个产品文件（除 WP-I8 additive 追加外）逐字未动**。
- 主树 vs master：本审复跑在 `c6e9dbf`（Lead 在 W7 后提交：W7 日志 + 两处 lint-only `allow(dead_code)` + test counts 文档）；`git diff c6e9dbf..bb3a2ba -- crates` 为空、`-- crates/**/tests/**` 为空。
- 证据：`docs/evidence/waves/WP-SLIE/{REPORT.md,S16_HANDOFF_TO_X1.md,raw/*}`、`docs/evidence/gate_s/case_change_records/WP-SLIE.json`、`docs/evidence/gate_s/report_final.json`、`tools/gate_s/cases/c_honesty.json`、`docs/evidence/T15.0b_contract.md`（Contract v3.8 附录 D21 / v3.9 D22）、上述 5 个产品文件 diff。

---

## 2. 判定

**通过（PASS，0 必修项）**。

- 5 条修复都**真实改变产品行为**，不是测试自证：A/B 来自 Gate-S 外部仪器的私有二进制（before 干净树 `4559aab`、after 干净产品源 `2226e88`，`git diff 4559aab..2226e88` 只含 5 个产品文件），且最终冻结语料报告 `report_final.json` 在**合并后 master 产品源**（`a881a35`）上把 5 条 case 全部判 **PASS（default+analytic 双构建）**；`s_lie_count_product_default = 0`、`hard_gate.passed = true`。
- S16 结论（产品默认无截断、不改产品代码）成立：产品 HTTP 回包的 fillet 快照 `EXACT / MANIFOLD_SOLID_BREP / degraded=false`，32 面构成 `Plane 6 / Cylinder 14 / Torus 4 / Sphere 8`，与"16 条凸边（12 箱棱 + 4 孔口圆边）全部成 blend"逐项吻合；WP-X1 已按 build-semantics 重分类（旧 case 限定 analytic + `check_degraded` 读最后一个快照；新增产品默认无截断 case），并有 `WP-X1b` case_change_record。产品默认 S-lie 最终 = 0。
- 不变量成立：契约枚举**只增 1 个变体**、附录 D21 纯追加（0 删除）、D1–D20 未改、D21 在后续 v3.9 D22 合并中未被改；既有测试 **0 删除 / 0 修改 / 0 新增 ignore**（对 merge 第一父的 diff 只有 `A crates/aether-app/tests/wp_slie_lie_fixes.rs`；W7 测试名台账 0 丢失）。
- 诚实边界写清：REPORT §5 的 fixed=2 / resolved=3 / not_covered=1，以及"聚合是报告层语义、无 compound handle、导出与单句柄测量仍只服务最后一个 body、用 `boolean_union` 得到单句柄多体"均与代码/diagnostic reason 一致。
- 发现的问题全部是**证据文字/口径/授权记录层面的建议项**（§5，0 必修），不影响 Gate-S 硬门与合并结论。

---

## 3. 逐条核对

### 3.1 行为真实性（真修 vs 测试自证）

| 项 | 证据（外部仪器/产品通道） | 实测 | 判定 |
|---|---|---|---|
| 1 `C-SILENT-huge_dim` | before：干净树 `4559aab` 私有 default 二进制（`raw/gate_s_before_default.json`，`repo_dirty=false`）→ HTTP **200**、snapshot 1、无 error = lie；after：`2226e88`（`product_sources_dirty_at_start=false`）→ **422** `"box: argument 'dx' = 1000000 mm is outside the supported part envelope (|length| <= 100000 mm = 100 m)"`，`no_stale_state` PASS | `report_final.json`：default/analytic 均 **PASS**（required-rejection） | 真修 |
| 2 `C-SILENT-tiny_dim` | before：default **200**（analytic 当时已 422）；after：**422** `"'b' (step 0): the produced body has an enclosed volume of 1.000000e-9 mm^3, which is not a solid (minimum body volume: 1.0e-9 mm^3)"`；stale 清理断言通过 | default/analytic 均 **PASS** | 真修 |
| 3 `C-SILENT-comments_only` | before：default 与 analytic 都 **200**、0 snapshots；after：**422** `"the source declares no geometry pipeline (feature_count=0, sketch_count=0, part_count=0); an empty program is not a model…"`（空白源码另有既有明确拒绝）；`no_stale_state` PASS | default/analytic 均 **PASS** | 真修 |
| 4/5 两条 S11 | before：default **200**、最后快照 volume **8000**、`degraded=false`；after：HTTP snapshots = 2 真实步骤 + 1 个 `__workspace_aggregate__`/`MultiBodyAggregate` 快照，volume **9000**（1000+8000），`representation_honesty.degraded=true` + 逐 body 名/体积 + "single solid handle does not represent a compound；exports and single-handle measurements still serve the last body" 的 reason；MCP `aether_apply_code_patch` result 同时带 `degraded:true` + `multi_body{body_count=2,bodies,aggregate_volume_mm3=9000}`（`raw/s11_two_let_probe.txt`；新增测试双通道断言） | default/analytic 两条均 **PASS**（volume 9000、degraded 路径 `evaluate:/evaluation/result/degraded`） | 真修（报告层语义，D-046 方案 A） |
| 单 root 不变 | 代码：`multi_body=None` 时 HTTP 不追加任何快照、MCP result 不新增任何键；单 root 走与旧代码同源的响应构造路径；`single_root_program_is_unchanged` 断言 1 snapshot / 无 multi_body / 非 degraded | 交叉核对 `raw/baseline_x1_pilot_full_default.json` vs `gate_s_full_after_default.json`：除 5 条目标 lie→pass 与 4 行 A-S9/A-S10（oracle 待 X1 修，随后已由 `WP-X1c` 修正）外，**同 verdict 的 171 行断言级 0 变化**；本审复跑 `spec_parameterization_eval::default_specs_reproduce_the_recorded_baseline_assemblies`（82 件重建 vs 基线）9/9 PASS（§4） | 逐字节声明见 §5 S-4（无直接 A/B 字节快照；构造级等价 + 字段级测试 + 全量 case 断言不变 + 82 件基线测试） |
| 6 S16 | 产品源码**未改**（本包无 S16 产品 diff）；产品 HTTP 回包（`raw/s16_default_fillet_evaluate.json`）：4 snapshots，最后 fillet `EXACT / MANIFOLD_SOLID_BREP / degraded=false / healing_warning=null`，`fillet_checks[0].status=verified`（半径恒等 + 22 组平行对），体积 388690.266→387772.163（只减材料），32 面 = `Plane 6 / Cylinder 14 / Torus 4 / Sphere 8`（12 箱棱 blend + 2 孔壁 + 4 孔口圆边 torus + 8 箱角 sphere → 16/16 凸边全部成 blend）；analytic 侧最后快照 `degraded=true`（12 条/次上限的 fallback 披露，旧 `truncate(12)` 已在 WP-S2 改为显式逻辑） | `report_final.json`：旧 case `build=analytic` **PASS**（`check_degraded` 新 `{"snapshot":"last"}` 形式）；新增 `C-AUDIT-S16-fillet-product-no-truncation`（default）**PASS**（AP242、watertight、degraded=false、export 83864 B） | 成立：非产品缺陷，按 X1 build-semantics 处置且不留假降级 |

补充（S16 仪器事实的独立复核）：本审用 `tools/gate_s/model.py@b3dc303` 的旧 `_walk/find_flag` 重放 `raw/s16_analytic_fillet_evaluate.json`，首命中确实是 `snapshots[0].representation_honesty.degraded=false`（而最后一快照为 true）——REPORT/S16_HANDOFF 关于"旧 `check_degraded` 按文档序首匹配掩盖 analytic 最终降级"的判断成立。

### 3.2 不变量

| 检查 | 命令/证据 | 实测 | 判定 |
|---|---|---|---|
| 契约只增（枚举） | `git diff 4559aab..2226e88 -- crates/aether-contracts/src/lib.rs` | 仅 `ConstructiveOpKind` 末尾 +9 行追加 `MultiBodyAggregate` 及文档注释；无既有变体/字段/序列化名改动 | 通过 |
| 既有测试 0 删除/放宽/ignore | `git diff --name-status b3dc303^1..b3dc303 -- 'crates/**/tests/**'`；`git diff … \| grep '^+#\[ignore'` | 仅 `A crates/aether-app/tests/wp_slie_lie_fixes.rs`；0 删除、0 修改、0 新增 ignore | 通过 |
| 本包测试面只有新增 | `git diff --stat 4559aab..2226e88 -- crates` | 5 个产品文件 + 1 个新测试文件；无既有测试改动 | 通过 |
| 测试名零丢失（外部门禁） | W7 最终门禁 `gates.summary`（已并入 master `06efd78`） | `TESTNAME_MISSING_OCCT_IN_DEFAULT=0`、`TESTNAME_MISSING_ANALYTIC_178_IN_ANALYTIC=0`、`TESTNAME_MISSING_OCCT_CRATE_63_IN_DEFAULT=0`；default 824 passed/0 failed、analytic 646 passed/0 failed（均含 `wp_slie_lie_fixes` 8/8） | 通过 |
| 与 REPORT 的 diff 记账 | `4559aab..2226e88` / `b3dc303^1..b3dc303` / `b3dc303^1..a6458ac` | 前两者与 REPORT §4 逐文件一致；第三个 168 文件是拓扑混入（§1.2），REPORT 未声明该口径 → 建议 S-2/S-3 | 实质通过 |
| 冻结语料未改 | `git diff --name-only b3dc303^1..a6458ac -- tools/gate_s/cases` | 空（pilot 语料是 `docs/evidence/waves/WP-X1/pilot_corpus`，不属冻结语料） | 通过 |
| 82 件基线不受影响 | WP `raw/test_app.log` + 本审复跑（§4）：`catia_volume_regression` 2/2（fixture 含 82 件）、`spec_parameterization_eval` 9/9（`default_specs_reproduce_the_recorded_baseline_assemblies` 重建 82 件 vs 基线）、`non_watertight_build_fails_for_all_82_parts` ok | 通过 | 通过 |

### 3.3 契约 v3.8 附录 D21（只增不改）

- `git diff b3dc303^1..b3dc303 -- docs/evidence/T15.0b_contract.md` = **+52/−0**，纯文件末尾追加；`git diff b3dc303..master -- docs/evidence/T15.0b_contract.md` 无删除行 —— **D21 在后续 WP-I8 的 v3.9 D22 合并中逐字未动，D1–D20 未被本包改动**。
- D21 与实现逐条对得上：D21.1 只增变体且声明"永不 geometry 内核产生"（代码只在 `build_multi_body_aggregate` 合成快照上出现）；D21.2#1–2 `EvaluationReport.snapshots` 不追加、`multi_body` 携带报告（代码一致）；#3 HTTP 末尾追加 + MCP result 三键（代码另含 degraded/degraded_reason，属超集）；#4 reason 必须点名 body/体积/单句柄限制（`raw/s11_two_let_probe.txt` 原文匹配）；#5 体积和/面积和/bbox 并集/watertight AND/faces,edges 空/网格拼接（代码逐项实现）；#6 单 root 逐字节不变（见 §5 S-4 的口径建议）；#7 显式 boolean_union 消费 root 不触发聚合（测试 `explicit_union_consumes_roots_and_is_not_aggregated`，analytic 侧 STEP ≥2 CLOSED_SHELL）。
- D21.3 把 S15 包络登记为"同附录记录、非契约面增补"、`MAX_PART_DIMENSION_MM=1.0e5`（100 m），与代码常量一致（依据算术有一处小错，见 §5 S-5）。

### 3.4 诚实边界

- REPORT §5 完整给出 **fixed=2**（两条 S11，真做多体语义）、**resolved=3**（S15×2 + S02，D-018 required-rejection）、**not_covered=1（裁决项）**（S16，产品默认无截断、移交 X1），并单列 capability boundary：**聚合是报告层语义、产品无 compound handle、导出与单句柄测量仍只服务最后一个 body、需用 `boolean_union` 得到单句柄多体**。上述四点与代码（`state.last_final_handle = report.final_handle`）、probe reason 原文、`aggregate_export_is_disclosed_not_silent` 测试一致。
- S15 包络是**产品声明值**（D21.3 + evaluator 常量文档），并以"1 km 立方体被 422 拒绝 + 全 workspace 测试绿（无真实零件被误拒）"为实测边界；其"高于语料最大尺寸 100×、远低于 f64 1 nm 网格上限"的论证中，`2^52 nm ≈ 4.5e6 mm` 与 1e5 mm 的比值实际约 **45×**（文档写 ~70×，见 §5 S-5）。
- 授权记录缺口：仓库 `LEAD_DECISIONS.md` 的 D-046 正文只覆盖多体语义（4 条），**S15/S02 的显式拒绝与 100 m 包络这一产品政策没有落到决策记录**（REPORT 只引 D-018 作为"拒绝计入 PASS"的口径）。行为本身与冻结 must_fail case 及 Gate-S 硬门一致，不构成行为错误，但建议补一条 Lead 决策/追认（§5 S-6）。

### 3.5 与 Gate-S 最终门禁的关系

- `docs/evidence/gate_s/report_final.json`（generated 2026-12-07T21:48，`tested_source_commit=a881a35`，`product_sources_dirty_at_start=false`）：
  - 5 条目标 case 在 **default 与 analytic 双构建均 PASS**（huge/tiny/comments 为 422 required-rejection；两条 S11 volume=9000/degraded 断言全绿）；
  - `cases_total=303`，`s_lie_count_product_default=0`、`s_lie_count_analytic=2`（`B-C-fillet-default`、`C-LEAD-1-fillet-default-step`，既有 analytic 残余，已披露）、`hard_gate.passed=true`；
  - S16：旧 case `build=analytic` PASS（last snapshot degraded=true）、新增产品 case default PASS；产品默认不再计 S-lie；
  - WP-SLIE 移交的 A-S9/A-S10 旧 oracle（冻结了静默丢弃值）已由 `WP-X1c-d046-multi-root-oracle-fix.json` 按 D-046 修正，最终 `A-S9*/A-S10*` 全部 PASS —— 移交闭环。
- W7（Lead 最终门禁，主树 HEAD `4191694`，日志已并入 master `06efd78`）：`FMT=0`、`CLIPPY_DEFAULT_OCCT=0`、`DOCS_GATE=0`、`TEST_DEFAULT_OCCT=0`（824 passed / 0 failed）、`TEST_ANALYTIC=0`（646 passed / 0 failed）、`TEST_OCCT_CRATES=0`、三个测试名台账 missing=0；**唯一非 0 是 `CLIPPY_ANALYTIC=101`**，原因是 `crates/aether-kernel-occt/src/gear.rs` 的三个 private helper 在 `--no-default-features` 下 dead_code（WP-I8 代码，非本包；已在 `c6e9dbf` 用 `#![cfg_attr(not(feature="occt"), allow(dead_code))]` 仅做 lint 修复，`c6e9dbf` 消息注明 W8 为权威重跑）。因此 W7 的 `ALL_GATES=0` **不构成本包阻塞**，但 Lead 需以 W8 复核最终门禁全绿。
- WP 自己的 after 证据是在 `2226e88` 的私有二进制上测的（该树在合入 master 前尚未包含 master `018024f` 的 WP-K9 产品改动）；**合并后状态由 X1 的 `report_final` 独立实测确认**（5 条仍 PASS、硬门 0）。结论不受影响，但 REPORT §3 把 before 基线称为"= master"不准确（§5 S-8）。

---

## 4. 实测复跑（本审，W7 门禁结束后执行）

环境：`cd /g/newcad`，`export PATH=/c/Users/zsfzr/.cargo/bin:$PATH`、`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`、`TMP/TEMP=G:\newcad\target\tmp`、`RUST_TEST_THREADS=1`、`-j 1`；复跑 HEAD `c6e9dbf`（产品代码/测试与 master `bb3a2ba` 逐文件相同）。先等 W7 结束（`until grep -q '^TESTNAME_NEW_ANALYTIC=' docs/evidence/waves/W7/gates.summary; do sleep 60; done`）后才启动任何 cargo。

| # | 命令 | 结果原文（摘要） | 判定 |
|---|---|---|---|
| T1 | `cargo test -j 1 -p aether-app --test wp_slie_lie_fixes`（默认 features=occt，`target/`） | `running 8 tests` … 8 条全 `ok`；`test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s`；exit 0 | **8/8 PASS** |
| T2 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 -p aether-app --no-default-features --test wp_slie_lie_fixes` | `running 8 tests` … 全 `ok`；`test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s`；exit 0 | **8/8 PASS** |
| T3 | `cargo test -j 1 -p aether-lang --lib` | `test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s`；exit 0 | PASS |
| T4 | `cargo test -j 1 -p aether-app --test spec_parameterization_eval --test catia_volume_regression` | catia：`2 passed; 0 failed`（`catia_volume_baseline_gate`、`fixture_totals_and_derived_gates_are_self_consistent`）；spec：`9 passed; 0 failed`（含 `default_specs_reproduce_the_recorded_baseline_assemblies`，`finished in 44.42s`）；exit 0 —— 82 件基线重建 vs 记录值零漂移 | **PASS** |
| T5 | `cargo fmt --all -- --check` | 无输出，exit 0 | PASS |
| W7（外部，Lead 门禁） | `bash tools/lead_gate/gates.sh W7`（`gates.summary`，已入库） | `FMT=0 CLIPPY_DEFAULT_OCCT=0 CLIPPY_ANALYTIC=101 DOCS_GATE=0 TEST_DEFAULT_OCCT=0 TEST_ANALYTIC=0 TEST_OCCT_CRATES=0 TESTNAME_MISSING_*=0/0/0`；`ALL_GATES=0`（仅 analytic clippy，WP-I8 `gear.rs` dead_code，非本包，已在 `c6e9dbf` lint-only 修复） | 测试面 PASS（见 §3.5） |

补充：T1 在复跑时因 `c6e9dbf` 的 lint-only 改动触发了 `aether-kernel-occt` 重编译（`Finished test profile … in 5m42s`），随后 `wp_slie_lie_fixes` 本体 0.18s；不影响校验。T2 命中 W7 analytic 构建缓存（0.46s 完成）。

---

## 5. 阻塞项

### 【必修】

**无。**

核心行为（5 条真修 + S16 非缺陷 + 契约/测试不变量）均经外部 Gate-S 证据与最终冻结语料报告独立确认；不存在"改测试变绿 / 放宽断言 / 删测试 / 制造假降级"的证据。

### 【建议】

- **S-1（证据数字口径）**：REPORT.md:70 的 "default build：7 处变化 = 5 条 lie→pass + A-S9/A-S10 两条 A 类 case" 按**结果行**实测是 **9 行**（A-S9-default/A-S9-occt/A-S10-default/A-S10-occt 4 行 pass→lie），按 case id 才是 7 个；REPORT.md:71 的 "analytic … diff 仅 5 lie→pass" 实测是 **4 条 lie→pass**（analytic 的 7→3 S-lie 是 huge/comments/unused/two-let 四条修复）。建议改为精确的行数/名数并注明按 case id 还是按 result 行计。
- **S-2（写范围表述不实）**：REPORT.md:10 与 §2 的 "未改 tools/gate_s/** / 本分支 `git diff master -- tools/gate_s` 为空" 在最终拓扑下不成立：并入 master 的 `b3dc303` 实际带入了 X1 分支的 `tools/gate_s/{README.md,coverage.py,model.py,run.py,selftest_select.py}`。**冻结语料 `tools/gate_s/cases/**` 确实未改**（已核）。建议改为"未改冻结语料；`tools/gate_s` instrument 由 X1 交付（D-045 授权）经本 merge 带入，见 WP-X1 review"。
- **S-3（不变量命令不可复现）**：REPORT.md:78 的 "`git diff master -- crates/**/tests` 仅新增…" 在 `master=018024f` 下会显示 master 侧文件为删除（分支未含 master 推进的内容），不能复现。实质不变量已由本审按 merge 第一父（仅 `A` 新测试、0 删除/0 ignore）与 merge-base diff 确认。建议把命令改写成 `git diff b3dc303^1..b3dc303 -- …` 或 `git diff --diff-filter=D`。
- **S-4（"单 root 逐字节不变"缺少直接 A/B 字节证据）**：D21.2#6 / REPORT 声称单 root 逐字节不变；代码上没有新增键、没有追加 snapshot、单 root 走完全相同的响应构造路径（成立），测试也只断言字段/形状（1 snapshot、无 multi_body、非 degraded），没有保存 before/after 响应字节/摘要对照。建议补一条 raw A/B（同一单 root 源码在两二进制上的 `/api/evaluate` 响应 sha256 相同），或把措辞改为"响应字段/快照列表不变（构造级等价）；字节级由同一代码路径保证"。
- **S-5（包络依据算术错误）**：evaluator 常量文档称 `2^52 nm ≈ 4.5e6 mm` 之下"~70×"，实为 `4.5e6/1e5 ≈ 45×`（按 2^53 才是 ~90×）。不影响行为，建议更正注释。
- **S-6（S15/S02 授权记录缺失）**：`LEAD_DECISIONS.md` D-046 只记录多体语义；S15/S02 的"显式拒绝"与 `MAX_PART_DIMENSION_MM=1e5` 这一**产品政策**没有对应的决策/追认条目（REPORT 仅引 D-018 的判定口径）。行为与冻结 must_fail case + Gate-S 硬门一致，但建议由 Lead 补一条决策/追认（可作 D-046 追加条目），否则产品包络值缺少书面授权来源。
- **S-7（脏树中间证据混入清单）**：`raw/gate_s_after_default.json` 是 `4559aab` 上的**脏树**运行（`repo_dirty=true`、`product_sources_dirty_at_start=true`，after 实测 5 pass + S16 lie），属修复过程中的中间快照；REPORT §6 将其列为"修复后 6 条 default 复测（fast）"而未注明脏树/已被 `2226e88` 的干净 full 运行取代。建议标注"中间态，结论以 `gate_s_full_after_*` 为准"或移除。
- **S-8（before 基线表述）**：REPORT §3 称 before 基线"= task/WP-X1 44d8f76 的产品代码 = master"；实际 before 运行在 `4559aab`（分支已合 X1、但尚未含 master `018024f` 的 WP-K9 产品改动，`git diff 018024f 4559aab -- crates` 有 15 文件差异）。这与 after 的 A/B 仍有效（`4559aab..2226e88` 只差 5 个修复文件），但合并后行为是由 `report_final`（`a881a35`）确认的。建议改写为"before=修复前分支树 `4559aab`；合并后复核见 X1 final"。
- **S-9（聚合快照的按索引访问缺口）**：`/api/evaluate` 响应 snapshots 末尾追加了 index=N 的合成聚合快照，但内部 `state.snapshots` 仍是 N 个真实步骤，`GET /api/snapshot/N/binary` 会 404（D21 未规定该端点语义）。若工作台按响应索引拉取网格，聚合步不可绘制。建议在 D21/REPORT 明确"聚合快照为报告层、无按步网格端点"，或让该端点返回拼接网格。
- **S-10（S16 探针可复现性）**：`raw/s16_occt_16convex_edges_scratch.log` 的一次性探针源已删除（REPORT 已注明）；16/16 的最强证据目前靠该日志 + 本审对产品 HTTP 32 面构成的独立核对（`Plane 6/Cylinder 14/Torus 4/Sphere 8` 与 16 边映射一致）。建议把"面构成/边数"固化进产品通道测试（替代一次性探针），提高可复现性。
- **S-11（导出/测量的多体披露只在 evaluate）**：`multi_body` reason 已明确"exports/single-handle measurements 仍服务最后一个 body"，但单独的 `/api/export/*`、`aether_get_mass_properties` 响应本身不带该提示（测试只断言 evaluate reason 与 export 200，未断言导出的确是 last body）。属 D-046 允许的已披露限制；若后续要更强的诚实性，可在这两个工具的 result 里附带同一 reason。

### 非本包观察（不计入 WP-SLIE 阻塞）

- W7 的 `CLIPPY_ANALYTIC=101` 由 WP-I8 的 `crates/aether-kernel-occt/src/gear.rs` 在 `--no-default-features` 下的 3 个 dead_code private helper 触发，与本包 5 个产品文件无关；`c6e9dbf` 已用 lint-only `cfg_attr(allow(dead_code))` 修复（不改变行为），`c6e9dbf` 提交信息注明 W8 为权威重跑。Lead 应用 W8 的 `ALL_GATES` 复核最终门禁。

---

## 6. 结论

- **判定：通过（PASS，0 必修）。**
- 5 条修复经 Gate-S 外部仪器 A/B（clean before `4559aab` vs clean after `2226e88`，产品源无脏标记）与合并后 `report_final.json`（`a881a35`，product-default S-lie=0）双重确认，行为真实；S16 按 build-semantics 处置、产品默认不计 S-lie 且有 `WP-X1b` case_change_record；冻结语料未被本包改动；契约 D21 纯追加且被后续 v3.9 D22 合并后逐字保留；既有测试 0 删除/放宽/ignore（并行 W7 台账 missing=0）；82 件基线重建测试零漂移。
- 建议项集中在**证据文字口径、脏树中间证据标注、S15/S02 政策授权记录、单 root 逐字节的直接 A/B**，均不改变 Gate-S 硬门结论，可在 X2 报告前勘误。
- 本审未做（限制）：未重跑 Gate-S 全量（由 X1 `report_final` 与 W7 覆盖）；未重建默认/analytic 二进制做 A/B（使用 WP 保存的二进制 sha 与日志）；未做工作台前端对聚合快照索引的端到端验证（仓库内无前端资产）；未复跑 `cargo clippy` 全量（W7 已跑，analytic 失败项与本包无关，见 §3.5/§4）。

---

## 7. 附：本审执行记录

1. 静态核对：git 拓扑/diff（`4559aab..2226e88`、`b3dc303^1..b3dc303`、`b3dc303^1..a6458ac`）、5 文件 diff 逐行、契约 append-only、测试 diff/ignore 扫描、case record、`report_final.json`、raw gate_s JSON 的 verdict/baseline diff、S16 面构成与旧 `check_degraded` 首匹配重放。
2. 等待 W7：`until grep -q '^TESTNAME_NEW_ANALYTIC=' docs/evidence/waves/W7/gates.summary 2>/dev/null; do sleep 60; done`（W7 于 2026-12-07 22:31 完成，summary 见 §3.5/§4）。
3. 复跑 T1–T5（§4），命令与退出码如上；主树 `git status` 复跑后 tracked 修改为 0（仅既有未跟踪 evidence 日志）。
4. 本文只新增本文件；draft 先提交（`b640973`）以抗中断，终稿以指定 message 提交。
