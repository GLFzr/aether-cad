# WP-K8 独立审查

> 审查代理：无实现记忆的独立审查（rev-k8）。只写本文件；未修改任何产品代码/测试/其它证据，未执行 `git checkout/reset/stash/rebase`。
> 审查方式：git 逐提交核对 + 证据与 raw 日志逐条对账 + 闭式解独立复算（Python）+ 实测复跑（默认 occt 构建与 analytic 构建）。
> 审查时间：2026-12-07 19:02–19:45（Asia/Shanghai）。审查期间 master 从 `8a4528e` 前进到 `721b65a`（`167f7b1` D-040..D-043 → `84c0387` merge WP-I9 → `9931347` gitattributes 字节固定 → `8609d58` D-044/D-045 → `721b65a` merge WP-K6-fix；其中 8609d58 之后只增 K6 证据/文档）。**产品 crate 树 `aether-{contracts,kernel,kernel-occt,lang}` 从 `8a4528e` 到 `721b65a` 的 `git diff --stat` 为空**（只增了独立 `crates/aether-fea` 与文档/门禁/证据）。
> 并发说明：审查后半段共享主工作树被另一个并发代理切到 `task/WP-X1`（gate_s 改动）；本文件最终以 **master（父提交 `721b65a`）**入库（不动工作树、不 checkout/reset），因此下文"当前 master"指产品代码等价于 WP-K8 合并时 `8a4528e` 的 master。

## 审查对象与基线

| 项 | 值 |
|---|---|
| 仓库 / 分支 | `G:\newcad`（`/g/newcad`），`master` |
| 审查起点 HEAD | `8a4528e`（merge `task/WP-K8` into master，parents `3d9f5b0` + `93e8982`） |
| 审查期间 master | `167f7b1`（D-040..D-043，1 file +23）→ `84c0387` merge WP-I9 → `9931347` gitattributes 字节固定 → `8609d58`（D-044/D-045）→ **`721b65a`**（merge WP-K6-fix）。K8 相关产品/契约文件与证据文件在 `8a4528e..721b65a` 间 `git diff` 为 **0** |
| WP-K8 分支 tip | `9edb1d0`（证据包 + DSL 布尔组合 witness + clippy 清理；11 files **+995/−10**） |
| 分支实现提交 | `1492e87`（11 files +2306）、`0a1107f`（7 files +207/−114）、分支内 master 合并 `9331d0b`/`fc40d8d`/`3ac5806`；合并入 master 的二级父提交是 `93e8982`（`9edb1d0` + master `3d9f5b0`） |
| 实际合入规模 | `git diff 3d9f5b0 8a4528e --numstat` = **20 files +3384/−0**（含证据）；代码+契约（`git diff 3f463bf 3ac5806`）= **11 files +2399/−0** |
| 计划判据 | `docs/NEXT_ROUND_PLAN_V3.md:134` WP-K8：目标「控制点 → `Geom_BSplineSurface`；NURBS-NURBS 布尔走 OCCT」，前置 WP-K7，判据 `nurbs_patch_volume_matches_reference`，scope「契约 + occt crate」 |
| 证据（master 内） | `docs/evidence/waves/WP-K8/{REPORT.md,proven_red.json,gate_s_cases_draft.json,gate_s_cases/wp_k8_nurbs.json,models/*.aether}` + `docs/evidence/gate_s/case_change_records/WP-K8.json` |
| 证据（**master 内缺失**） | `docs/evidence/waves/WP-K8/raw/*.log`：REPORT/proven_red 引用其中 16 个 raw 日志，raw 目录共 18 个文件，merge 中**一个都没有**（见 B-1）。实现者工作树 `.worktrees/WP-K8/docs/evidence/waves/WP-K8/raw/` 中有这 18 个未跟踪文件，本审在该处读取并与 REPORT 对账 |

**实际改动面**（`git diff --numstat 3d9f5b0 8a4528e` 逐文件核对）：`aether-contracts/src/lib.rs +60`；`aether-kernel-occt/{build.rs +341, src/lib.rs +41, src/nurbs.rs +405, src/nurbs_ffi.cpp +511, tests/nurbs_shell_without_occt.rs +51}`；`aether-kernel/{src/auto_kernel.rs +25, tests/wp_k8_nurbs.rs +477}`；`aether-lang/{src/evaluator.rs +203, tests/wp_k8_nurbs_dsl.rs +207}`；`docs/evidence/T15.0b_contract.md +99`；证据/Gate-S 草案/case_change_record 若干。`Cargo.lock` 0 变化（build.rs 只用 `std`，无新 crate 依赖）；`tools/gate_s/**` 0 变化。

**scope 说明**：计划写「契约 + occt crate」，实现另改 `aether-kernel/src/auto_kernel.rs`（路由）与 `aether-lang/src/evaluator.rs`（DSL 可达性/R21）；Lead D-037/D-042 已把「kernel/lang 接线」计入该 WP 授权范围，属**已追认的 scope 扩展**，不计隐瞒。

## 逐条核对表（声明 → 证据 → 判定）

| # | 声明 / 待核事项 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | **判据真实性**：`nurbs_patch_volume_matches_reference` 用真 B-Rep 体积对独立闭式 oracle，不是空转/自证 | `crates/aether-kernel/tests/wp_k8_nurbs.rs:143-246`：平面 100×50 bilinear 网厚 4 mm，断言 `volume = 100*50*4`、`area = 2*5000+2*150*4`；精确有理二次球 r=10（9×5 网、角点权 `√2/2`），断言 `4/3πr³`、`4πr²`；体积来自 `kernel.solid_metrics`（OCCT `BRepGProp`），参考值是测试内写死的闭式常量。**独立复算**：平面 case `19999.999999999996` vs 20000（差值 4e-12 mm³，rel 2e-16）、球 `4188.790204786913` vs `4188.790204786391`（rel 1.25e-13），均与日志逐位一致 | **pass** |
| 2 | **"精确有理球面"不是逼近**：该控制网是否真是球的精确有理表示（若只是逼近，1e-9 容差不成立） | 本审用 Python 独立重实现 Cox–de Boor 有理张量积求值：在 400 个随机 (u,v) 上 `max ||p|-r| = 3.55e-15`；首末列控制点/权重逐点重合（闭合约定成立）。代数上：u 向 `w_j·corner_scale_j = 1` 使固定 v 的 u 曲线是半径 `ρ(v)` 的精确圆，v 向是 (ρ,z) 半圆的精确有理二次表示 ⇒ `|S|=r`。contract D19.2 的「全参数域 3.6e-15」属实 | **pass** |
| 3 | **NURBS-NURBS 布尔走 OCCT，闭式对照独立** | `wp_k8_nurbs.rs:249-323`：两精确 NURBS 球 r=10、心距 10 求交 → `1308.996936907` vs `π(4r+d)(2r−d)²/12 = 1308.996938996`（rel 1.596e-9，断言 1e-7）；NURBS 球 ∩ 盒 = 半球 `2094.395102393` vs `2/3πr³`。**闭式独立复核**：两球交集 = 两个球冠，冠高 h=R−d/2，`2·πh²(3R−h)/3 = π(4R+d)(2R−d)²/12`（代数恒等，Python 复算差 0.0）。布尔经 `OcctKernel::boolean_op`；DSL 组合 witness 经 `AutoKernel` 求值也得到同一透镜体积 ⇒ 产品路由（AutoKernel）对 NURBS 操作数确实走 OCCT | **pass** |
| 4 | STEP 必须含 `B_SPLINE_SURFACE`、不得是 `FACETED_BREP` | `wp_k8_nurbs.rs:172-182` 平面片同时断言 `contains("B_SPLINE_SURFACE")` 且 `!contains("FACETED_BREP")`；球面 `:228-232`、布尔结果 `:287-291` 断言含 `B_SPLINE_SURFACE`。因体是「OCCT 建 → STEP 写 → cadrum 读回 → 再导出」，该断言同时证明 STEP 往返没把自由曲面降级。注：球/透镜只断言"含"，未断言"不含 FACETED_BREP"（B-10 建议） | **pass** |
| 5 | **proven_red 真实性**：基线 `3f463bf` 上确实是"能力不存在"的编译期红 | `git show 3f463bf:crates/aether-contracts/src/lib.rs` 无 `NurbsPatchInput`/trait 方法；`git ls-tree 3f463bf` 无 `nurbs.rs`/`wp_k8_*` 测试；`.worktrees/WP-K8-red`（`git -C … rev-parse HEAD` = `3f463bf`）确有 3 个未跟踪 K8 测试文件；raw 红日志显示 `error: could not compile …`（kernel 19 errors / dsl 4 / shell 3），cargo 编译失败的 exit 101 标准成立。**独立核对**：3 份测试文件只增不改，基线树结构性无该能力 | **pass**（红日志用的是 rustfmt 前测试版本，行号与最终文件不同；语义等价，见 B-9） |
| 6 | **契约只增不改**：T15.0b Contract v3.6 附录必须纯追加，D1–D18 一字不动 | `git diff --numstat 3f463bf 9edb1d0 -- docs/evidence/T15.0b_contract.md` = **99/0**；唯一 hunk `@@ -785,3 +785,102 @@`（文件末尾追加），既有 D1–D18 与 v3.0–v3.5.1 文本 0 改动。附录编号 D19.1–D19.6，additive 默认 `Err`，与实现一致 | **pass** |
| 7 | **数字可复算**：REPORT 的 binary/passed 数与 raw 日志一致 | 用脚本统计 raw 日志：`final_suite_merged.log` = 62 个 `Running` + 3 个 `Doc-tests` = **65 个 test-target，385 passed / 1 failed**（与 REPORT §3.3 一致）；`final_suite_merged_green.log` = 65 target / **385 passed / 0 failed / 1 filtered**（一致）；`analytic_build_kernel_lang_excluding_preexisting.log` = **47 个 test-target，246 passed**（一致）。**但**：① REPORT §3.3 写 analytic 完整跑「**10** binary / 111 passed / 1 failed」，raw 日志实为 **11** 个 target，且该命令无 `--no-fail-fast`，是遇首个失败 target 即停的**截断**跑，不是"完整跑"；② REPORT §5 与 `proven_red.json` 写不支持套件「**384** passed」，raw 日志（与 REPORT §3.3 自身）是 **385** passed + 1 filtered；③ REPORT 交付状态写「`git diff --stat 3f463bf..HEAD` = 11 files/+2399」，该数只对应证据提交前的 `3ac5806`（代码+契约），分支 tip `9edb1d0` 实为 **20 files/+3384**（含证据），merge 到 master 的增量同为 20 files/+3384 | **部分 pass → 必修 B-2** |
| 8 | **analytic 构建行为**：无 occt 时显式 `built without occt feature` refusal，不是静默成功/采样替身 | `nurbs_shell_without_occt.rs`：shell 下 `nurbs_patch`/`nurbs_surface_solid` 均返回 `built without occt feature`。本审复跑 `-p aether-kernel-occt --no-default-features --test nurbs_shell_without_occt` = **1 passed**（两份 target 目录各跑一次）；analytic 全量套件（`-p aether-kernel -p aether-lang`，无 occt feature）**exit 0**（计数见 §实测复跑）。`nurbs.rs` 在 `not(all(feature="occt", has_nurbs_ffi))` 时返回显式 Err；build.rs 无工具链时只 warning、不 emit cfg | **pass** |
| 9 | 被跳过的那 1 条「既有伪红」是什么、是否与 K8 相关、当前 master 是否已绿 | 测试名 `crates/aether-kernel/tests/wp_d6_dxf_iges_import.rs::dxf_layer_filter_lets_a_two_layer_drawing_import_its_outline`（WP-D6，非 K8）。根因：`core.autocrlf=true` 且 `3f463bf` 时 `.gitattributes` 尚无 `docs/evidence/waves/**/fixtures/** -text`，LF blob 被检出成 CRLF，测试的 `"0\nENDSEC\n0\nEOF\n"` 锚点失配（实现者 raw 日志 `master_preexisting_dxf_failure.log` / `dxf_preexisting_crlf_diagnosis_lf_fixture.log` 记录了这一诊断）。该规则由 **gate-fix `ae127a2`** 加入（非 K8）。**本审实测当前 master**：该测试 `ok`（1 passed，8 filtered out），当前工作树 fixture CR 计数 0 ⇒ **已绿，K8 的"跳过"在当前 master 不再必要** | **pass**（K8 无需背锅；REPORT 的 not_covered ⑨ 可更新） |
| 10 | **诚实性**：REPORT 必须有 fixed / resolved / not_covered 三段；not_covered 是否覆盖 R22、周期节点、裁剪面、多片拼接、退化节点、法向/曲率、非 MSVC 平台桥 | `REPORT.md` §4.1/§4.2/§4.3 三段齐备；§4.3 共 9 条，逐条覆盖：①R22（SSI/裁剪/偏置/Class-A）②周期节点 ③裁剪面 ④多片拼接 ⑤退化节点向量 ⑥几何有效性诊断 ⑦NURBS 法向/曲率通道 ⑧非 Windows-MSVC 平台桥 ⑨既有 WP-D6 伪红。**没有**把「单一 clamped 网 + 首末重合」说成周期曲面——REPORT 明说「只接受 clamped，OCCT 内部 periodic 约定不暴露」，代码 `Geom_BSplineSurface(..., false, false)` 也是非周期 | **pass**（三段只列条目、未给"三个数"，见 B-5） |
| 11 | **Gate-S 草案符合冻结 schema**，且断言能区分 lie | 对照 `tools/gate_s/cases/a_matrix.json` 与 `tools/gate_s/model.py`：case 级字段（id/corpus/class/build/mode/kind/steps/expect/register_ids/title/oracle）同构；`expect` 用到的 `http`/`volume_expect`/`volume_rel_tol`/`watertight`/`representation`/`step_contains`/`must_fail`/`error_text` **全部**在 `model.py` 的断言/参数表中，无未知 key（`load_cases` fail-closed 会直接 raise）；`build` 值 `default`/`analytic` 与 `run.py:83` 的识别值一致；`kind: sequence` + `export stp` 与 `a_matrix.json` 同构；case id 唯一、模型文件存在。**区分 lie 能力**：体积 oracle 是闭式常量（非内核回读）→ 挡"体积自证"；`representation=MANIFOLD` 挡降级；`step_contains B_SPLINE_SURFACE` 挡折面/平面替身；`must_fail + error_text` 挡"坏网被修复后照样成功"。**结构性合规** | **pass**（草案未安装、未实跑；`watertight`/`representation` 在产品 export 上是否成立未验；见 B-3） |
| 12 | `case_change_record` 与草案一致；是否声明无需新断言 | `docs/evidence/gate_s/case_change_records/WP-K8.json`：5 条 case 的 id/build/class/register_ids/expect 摘要与草案逐条一致；`assertion_types_used` 全在冻结集合内；`instrument_additions_requested: []`、`existing_cases_modified: []`、`tolerances_modified: []`——与 `git diff … -- tools/gate_s` 为空一致 | **pass**（草案 `proven_red.commit` 记 `5841352` 与本 WP 基线 `3f463bf` 不一致，见 B-3） |
| 13 | 未被本 WP 修改的既有测试/契约/工具：既有测试一个不少、不删不跳过 | merge 只新增测试文件，不改既有测试；`Cargo.lock` 0 变化；`tools/gate_s/**` 0 变化；契约 99/0 纯追加。K8 自己新增的测试无 `#[ignore]`、无过滤。新增测试名已进 W6d 台账：`docs/evidence/waves/W6d/test_names_default.now` 含 `nurbs_patch_volume_matches_reference` / `nurbs_boolean_through_occt` / `invalid_nurbs_input_is_error` / `dsl_*`，W6d `gates.summary` = `ALL_GATES=1`（门禁自己的记录，非本审重跑） | **pass** |
| 14 | **证据包完整性**：REPORT 引用的 raw 日志是否随 merge 入库 | **否**。`git ls-tree -r 8a4528e -- docs/evidence/waves/WP-K8/` 只有 REPORT/proven_red/gate_s*/models，**没有 `raw/` 目录**；`.gitignore` 的 `*.log` 命中 `docs/evidence/waves/WP-K8/raw/*.log`，而否定规则只有 `!docs/evidence/*.log`（只救一级），所以 `git add` 默认把 18 个 raw 日志静默丢掉；它们只存在于实现者工作树 `.worktrees/WP-K8/.../raw/`（未跟踪、被忽略）。REPORT §3「全部 raw 日志在 docs/evidence/waves/WP-K8/raw/」在 master 交付物上**不成立** | **fail → 必修 B-1** |
| 15 | 其它诚实性边界：厚度方向 `+du × +dv`、桥不可用路径、非精确网 | ① `+du×+dv` 侧：代码注释称 `-thickness` 放在 +normal 侧，但测试只断言体积/面积/球 bbox，**没有断言材料在曲面哪一侧**（平面片加厚后 z 范围应可区分）→ B-7；② "occt feature 开但原生桥不可用"的运行时拒绝路径无 witness（仅代码可见）→ B-8；③ 非精确（粗网/单位权）球面逼近路径未提供，REPORT/contract 已声明不得沿用 1e-9，属诚实声明 | **pass（3 条建议）** |

## 实测复跑

统一环境（与任务书一致）：`export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"; TMP/TEMP='G:\newcad\target\tmp'; OCCT_ROOT='G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD'; RUST_TEST_THREADS=1; cargo -j 1`。默认构建 `CARGO_TARGET_DIR=G:/newcad/target`，analytic 构建 `CARGO_TARGET_DIR=G:/newcad/target/analytic`。全量套件输出重定向到 `G:/newcad/target/tmp/rev_k8/*.log`（scratch 目录，非证据入库）。

| # | 命令（实测） | 结果原文摘要 | 判定 |
|---|---|---|---|
| R1 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k8_nurbs -- --nocapture --test-threads=1` | `test result: ok. 3 passed; 0 failed`。首手数值逐位复现：`planar patch: volume=19999.999999999996 (ref 20000), area=11200.000000000000`；`exact rational sphere: volume=4188.790204786913 (ref 4188.790204786391), area=1256.637061436022 (ref 1256.637061435917)`；`NURBS x NURBS lens: volume=1308.996936907 reference=1308.996938996 relative=1.596e-9`；`NURBS x analytic half ball: volume=2094.395102393 reference=2094.395102393`；13 类非法输入全部 Err 且点名参数 | **PASS** |
| R2 | `cargo test -j 1 -p aether-lang --features occt --test wp_k8_nurbs_dsl -- --nocapture --test-threads=1` | `test result: ok. 4 passed; 0 failed`：DSL 平面/球/布尔组合均 ok，组合体积 `1308.996936907 vs 1308.996938996`；坏节点向量/零厚度/analytic 拒绝均为求值 Err 且点名参数 | **PASS** |
| R3 | `cargo test -j 1 -p aether-kernel-occt --no-default-features --test nurbs_shell_without_occt -- --nocapture` | `test result: ok. 1 passed`；`shell nurbs_patch -> built without occt feature`、`shell nurbs_surface_solid -> built without occt feature` | **PASS** |
| R4 | `CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 --no-default-features -p aether-kernel-occt --test nurbs_shell_without_occt -- --nocapture` | 同上：`1 passed`，两条 `built without occt feature`（analytic target 目录同样成立） | **PASS** |
| R5 | `cargo test -j 1 -p aether-kernel --test wp_d6_dxf_iges_import dxf_layer_filter` | 当前 master：`test dxf_layer_filter_lets_a_two_layer_drawing_import_its_outline ... ok`，`1 passed; 0 failed; 8 filtered out` ⇒ 所谓"既有失败"在当前 master 已绿 | **PASS** |
| R6 | 默认构建全量要求命令：`cargo test -j 1 --no-fail-fast -p aether-kernel -p aether-kernel-occt --features occt -p aether-lang`（审查时 master `8609d58`，`target/tmp/rev_k8/default_suite.log`；产品 crate 与最终 master `721b65a` 无差异） | **exit 0；62 Running + 3 Doc-tests = 65 test-target，386 passed / 0 failed / 0 ignored / 0 filtered。** 与 K8 raw 日志的"65 target / 385 passed + 1 failed"结构一致：唯一的 1 failed 就是 D6 那条，当前 master 已修 ⇒ 385+1=386。WP-K8 的 `wp_k8_nurbs`（3 tests）与 `wp_k8_nurbs_dsl`（4 tests）均 ok | **PASS** |
| R7 | analytic 全量：`CARGO_TARGET_DIR=G:/newcad/target/analytic cargo test -j 1 --no-fail-fast -p aether-kernel -p aether-lang`（`target/tmp/rev_k8/analytic_suite.log`） | **exit 0；45 Running + 2 Doc-tests = 47 test-target，247 passed / 0 failed / 0 filtered。** 与 K8 raw 日志"47 target / 246 passed + 1 filtered（跳过 D6 伪红）"一致：当前 master D6 已绿 ⇒ 246+1=247。其中 `wp_k8_nurbs`/`wp_k8_nurbs_dsl` 两个测试二进制在 analytic 构建下 `running 0 tests`（`#![cfg(feature="occt")]`），符合"NURBS 能力在解析构建下不编译" | **PASS** |
| R8 | `cargo fmt --all -- --check` | `fmt exit=0`（无输出） | **PASS** |
| R9 | 闭式/精确性独立复算（Python，不调用被测代码） | 球网 `max ||p|-r| = 3.55e-15`；首末列重合 True；透镜公式 `π(4R+d)(2R-d)²/12 == 2×球冠积分` 差 0.0，数值 `1308.996938995747` | **PASS** |

**计数对账（raw 日志 vs REPORT）**：

| 套件 | raw 日志实测（脚本统计） | REPORT 声称 | 判定 |
|---|---|---|---|
| 默认完整跑 | 65 test-target（62 Running + 3 Doc-tests），385 passed / 1 failed | 65 binary，385 passed / 1 failed | 一致 |
| 默认跳过 D6 伪红 | 65 test-target，385 passed / 0 failed / 1 filtered | 65 binary，385 passed / 0 failed /（1 filtered） | 一致 |
| analytic 完整跑 | **11** test-target，111 passed / 1 failed（fail-fast 截断） | **10** binary，111 passed / 1 failed | 二进制数差 1，且"完整跑"表述不准（B-2） |
| analytic 跳过 D6 | 47 test-target，246 passed / 0 failed / 1 filtered | 47 binary，246 passed / 0 failed | 一致 |
| 结论/`proven_red.json` | 385 passed + 1 filtered | 写 384 passed | 差 1（B-2） |

**clippy**：REPORT 声称 `cargo clippy -j 1 --workspace --all-targets -- -D warnings` exit 0，raw 日志显示 41.84s、`Finished dev profile`、无 warning（但该日志未入库，B-1；本审未重跑全 workspace clippy，只重跑 fmt）。

## 阻塞项（每条标注【必修】/【建议】）

**必修 2 条（均为证据/文档层面；能力本身经复跑为真）：**

| # | 级别 | 内容 |
|---|---|---|
| B-1 | 【必修】 | **raw 日志未随 merge 入库，REPORT/proven_red 引用的 16 个证据文件在 master 中不存在**（raw 目录共 18 个文件，另有 2 个未被引用的历史日志也没入库）。`git ls-tree -r 8a4528e -- docs/evidence/waves/WP-K8/` 无 `raw/`（`git ls-tree -r master` 同样没有，截至 `721b65a` 仍未修）；`.gitignore` 的 `*.log` 命中了这些文件，而否定规则 `!docs/evidence/*.log` 只覆盖一级子目录，导致 `git add` 静默丢弃。REPORT §3 开头「全部 raw 日志在 `docs/evidence/waves/WP-K8/raw/`」对交付物不成立，而报告每个数字都以这些日志为证据。**修法**：把实现者工作树里的 18 个 raw 日志（本审逐份读过，内容自洽）`git add -f docs/evidence/waves/WP-K8/raw/*.log` 入库（或把 `.gitignore` 否定规则改为 `!docs/evidence/**/*.log` 后重加；`9931347` 的 `.gitattributes` 只固定**已跟踪**证据文件的字节，不能把未跟踪文件捡回来；WP-K6-fix 的 raw 日志就是这样入库的，可作先例）；这是 Lead D-037「证据包完整」与 D-043 WP-I2-B2「raw 日志未入库 → 重新采集入库」的同一口径。 |
| B-2 | 【必修】 | **REPORT / proven_red 的报数与 raw 日志不一致（3 处）**：① `REPORT.md:164` analytic 完整跑写「10 binary」，raw 日志实为 **11** 个 test-target，且无 `--no-fail-fast` 时是遇首个失败即停，应写「11 target（在 D6 目标处截断）」或补 `--no-fail-fast` 重跑；② `REPORT.md:271` 结论与 `proven_red.json:157` 写「384 passed」，raw 日志（及 REPORT §3.3 自己）是 **385 passed + 1 filtered**；③ `REPORT.md:278` 写「`git diff --stat 3f463bf..HEAD` = 11 files/+2399」，该数只对应 `3ac5806`（代码+契约、证据提交前），分支 tip `9edb1d0` / 合入 master 的增量是 **20 files/+3384**（含证据；本审 `git diff --numstat` 复核）。属文档口径/笔误，不改变判据真实性，但按计划 §1「报数规则」必须在收口前改正（可只改 REPORT/proven_red 文本）。 |

**建议 10 条：**

| # | 级别 | 内容 |
|---|---|---|
| B-3 | 【建议】 | **Gate-S 草案两处证据口径**：① `gate_s_cases_draft.json` 每条 case 的 `proven_red.commit` 都写 `5841352`（旧 master），与本 WP proven-red 基线 `3f463bf` 不一致；`5841352` 上能力确实不存在，但锚点应改成 `3f463bf`（或写明"结构缺失在任何 pre-K8 提交都成立"）。② 草案是 DRAFT、未 install/未实跑，`watertight: true`、`representation: "MANIFOLD"`、`step_contains` 在产品 `/api/evaluate`→`/api/export/stp` 通道上是否成立未验；`nurbs_sphere_exact` 用 rel 1e-6（witness 是 1e-9）虽已声明理由，但 anti-cheat 注里"sampled/interpolated stand-in 必导出 FACETED_BREP"过强——足够密的插值 B-spline 仍是 `B_SPLINE_SURFACE`，该 case 单靠自己不能区分"精确控制网"与"高精度插值替身"；真正判死的是 witness 的 1e-9 + 代码审查。建议 install 时补一条非球面控制网（或 bbox/中点）探针，并把 anti-cheat 措辞改为"体积+表示+STEP 实体三条件"。 |
| B-4 | 【建议】 | **契约 D19.3 与测试容差不一致**：契约写布尔 `rel 1e-6`，测试 `REL_BOOLEAN = 1e-7`（更严）且 REPORT 也写 1e-7。建议把契约改成 1e-7 或注明"测试断言比本条款更严"。 |
| B-5 | 【建议】 | **fixed/resolved/not_covered 三段没有给"三个数"**：计划 §1 要求「三个数必须同时出现」，REPORT §4 只有三段列表（§4.1 六项、§4.2 六行、§4.3 九项）。建议补一行 `fixed=6 / resolved=6 / not_covered=9`（按报告自身条目），避免口径争议。 |
| B-6 | 【建议】 | **build.rs 日志把 Windows SDK 版本写成 OCCT 版本**：`cargo:warning=… NURBS bridge built against OCCT {sdk_version} SDK headers`，实际打印的是 `10.0.26100.0`（Windows 10 SDK），不是 OCCT（OCCT_ROOT 是 8.0.1 rev4）。该文本出现在每份 witness 日志首行，建议改成打印 `OCCT_ROOT` 或 OCCT 版本，别让证据读者误判工具链。 |
| B-7 | 【建议】 | **`+du × +dv` 加厚侧未验**：契约 D19 说开放片在 `+du × +dv` 侧加厚，C++ 注释说 `-thickness` 是 +normal 侧，但测试只断言体积/面积/球 bbox，没有断言平面片加厚后材料在曲面哪一侧。建议给平面 case 加一条 bbox 断言（例如 z∈[0,4] 而非 [-4,0]），把方向语义钉住。 |
| B-8 | 【建议】 | **"occt feature 开但原生桥不可用"的拒绝路径无 witness**：`nurbs.rs` 的 `build_through_occt` 有显式 Err 分支，REPORT 表格也列了该行为，但本机 build.rs 总能编出桥，这条路径没有测试（需非 MSVC/缺 SDK 环境）。建议在 CI/文档里列为未验路径，或用一个可控 env 模拟。 |
| B-9 | 【建议】 | **proven-red 红日志用的是 rustfmt 前测试文件版本**：红日志行号（如 dsl `:107`）与最终测试文件对不上；实现提交 `1492e87` 的测试 433/168 行 vs 最终 477/207 行，差异是 `0a1107f` 的 clippy 清理（报告称"无断言变化"）。建议 REPORT §3.6 注明红日志对应的测试版本，避免后人误判"红日志对不上代码"（与 WP-D6 B-8 同类）。 |
| B-10 | 【建议】 | **布尔/球 STEP 未断言"不含 FACETED_BREP"**：只有平面片同时断言"含 B_SPLINE、不含 FACETED"；球与透镜只断言含 B_SPLINE。OCCT B-Rep 导出出现 FACETED_BREP 的概率极低，但为对称性建议三处都断言"不含"。 |
| B-11 | 【建议】 | **"NURBS × 解析盒"命名**：测试里盒子是 `OcctKernel::create_box`（OCCT 盒原语），不是解析后端持有/构造的体；REPORT/契约称"解析体"有歧义。建议改称"OCCT 盒原语"或"闭式参数盒"，避免读成跨内核布尔。 |
| B-12 | 【建议】 | **not_covered ⑨ 可更新**：既有 WP-D6 伪红已由 gate-fix `ae127a2` 修掉，当前 master 上该测试已绿（R5 复跑）。REPORT 仍把"跳过 1 条既有失败"作为 required suite 的口径；建议在收口记录里注明"该口径已过时，当前 master 全绿"，以免后续门禁沿用"跳过"读法。 |

## 结论

**有条件可信。**

一句话理由：判据能力本身经本审在最新 master（`721b65a`；K8 相关产品 crate 与 K8 合并时 `8a4528e` 无差异）上独立复跑为真——默认要求套件 **65 target / 386 passed / 0 failed**（K8 时代 385 passed + 1 条现已在 master 修复的 D6 伪红）、analytic **47 target / 247 passed / 0 failed**、K8 判据 **3/3 + 4/4 + 1/1** 全绿，平面 `20000` rel 2e-16、精确有理球 `4/3πr³` rel 1.3e-13、NURBS-NURBS 透镜 `1308.996936907` vs 闭式 `1308.996938996` rel 1.596e-9；球网由本审独立复算 `max ||p|-r|=3.55e-15`，证明是精确有理表示而非逼近；透镜闭式与两球冠积分独立核对恒等；proven-red 在 `3f463bf` 结构性成立（无 struct/方法/模块、编译失败）；契约 99/0 纯追加；Gate-S 草案结构合规且 `case_change_record` 一致；fmt 干净、analytic 构建 `built without occt feature` 成立。但**证据包不完整**——REPORT/proven_red 引用的 16 个 raw 日志（raw 目录 18 个）全部没随 merge 入库（B-1），且 REPORT/proven_red 有 3 处与 raw 日志对不上的报数（B-2）。在 B-1/B-2 修复（raw 日志 `git add -f` 入库 + 报数改正）前，判定为**有条件可信**；两者均为证据/文档层修复，不涉及产品代码，也不改变"能力为真"的结论。
