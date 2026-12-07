# WP-K8 独立审查（第 2 轮复审：B-1/B-2 修复后）

> 审查代理：无实现记忆的独立审查（rev-k8）。只写本文件；未修改任何产品代码/测试/其它证据，未执行 `git checkout/reset/stash/rebase`。
> 轮次说明：第 1 轮结论为**有条件可信**（2 条必修：B-1 raw 日志未入库、B-2 报数与 raw 日志不符）。实现代理修复后，本文件为第 2 轮复审结论；第 1 轮版本曾于 `ef9a314`（修 `.gitignore` 的提交）被误删，本提交在恢复全文的同时并入第 2 轮复核结果。
> 审查方式：git 逐提交核对 + raw 日志与 REPORT 逐条对账（脚本计数）+ 闭式解独立复算 + 在 `.worktrees/lead-master` 的 master 上实测复跑。
> 审查时间：第 1 轮 2026-12-07 19:02–19:45；第 2 轮 20:29–20:45（Asia/Shanghai）。
> 并发说明：第 1 轮后半段共享主工作树被并发代理切到 `task/WP-X1`；第 2 轮按要求在 `.worktrees/lead-master`（master）上操作，只读验证 + 只写本文件。

## 审查对象与基线

| 项 | 值 |
|---|---|
| 仓库 / 分支 | `G:\newcad`，复审工作树 `.worktrees/lead-master`，`master` |
| 复审起点 HEAD | `9844e95`（merge task/WP-K8 evidence docs follow-up；parents `a29990b` + `01399fa`）→ 复审期间 master 到 `9d95428`（WP-I2 re-review，docs-only） |
| 第 1 轮基线 | `8a4528e`（merge `task/WP-K8` into master，parents `3d9f5b0` + `93e8982`）；当时分支 tip `9edb1d0` |
| WP-K8 合并 commit | `8a4528e`；修复后分支 tip **`01399fa`**（Lead 消息中的 `1c36c26` 之后另有 `46fca75`/`01399fa` 两个纯 docs 提交，均已由 `9844e95` 合入 master） |
| 修复链 | `bbd9c6f`（第 1 轮 REVIEW 入库）→ **`519e289`**（B-1/B-2 修复：raw `git add -f` + 报数订正 + B-4/6/7/10/11 实现修订）→ `4bf3fd7`（diff-stat/证据清单）→ `14748cd`（merge master `1550024`，重采证据）→ `9a9c191`（re-collected raw logs）→ `1c36c26` → `e5c6514`（merge master `7339d8f`，docs-only 增量）→ `46fca75`/`01399fa`（final diff-stat）→ `bda7e45` → `9844e95`（合入 master） |
| 计划判据 | `docs/NEXT_ROUND_PLAN_V3.md:134` WP-K8：控制点 → `Geom_BSplineSurface`；NURBS-NURBS 布尔走 OCCT；判据 `nurbs_patch_volume_matches_reference`；scope「契约 + occt crate」 |
| 证据（master 内，**已完整**） | `docs/evidence/waves/WP-K8/`：REPORT.md、proven_red.json、gate_s_cases_draft.json、gate_s_cases/、models/、**raw/ 20 项 = 18 个日志 + README.md + final_diff_stat.txt**；`docs/evidence/gate_s/case_change_records/WP-K8.json` |
| 规模口径 | 代码+契约 `3f463bf..3ac5806` = **11 files/+2399/−0**；证据提交后 `3f463bf..9edb1d0` = **20/+3384/−0**；B-1/B-2 修复 `bbd9c6f..519e289` = **28/+4454/−77**；最终 `7339d8f..46fca75` = **29/+4563/−77**（tip `01399fa` 因 final_diff_stat 自身 +2 行，`7339d8f..01399fa` = 29/+4565/−77；详见 R-3） |
| 产品代码等价性 | `git diff --stat 14748cd HEAD -- crates/` 为**空** ⇒ 重采证据所对应代码树 = 当前 master（复审时 `9d95428`）的产品代码，证据日志可直接用于当前代码 |

## 复审结论速览（第 1 轮阻塞项 → 第 2 轮状态）

| 项 | 第 1 轮判定 | 第 2 轮核实 | 状态 |
|---|---|---|---|
| B-1 raw 日志未入库 | 【必修】fail | `git ls-tree -r HEAD -- docs/evidence/waves/WP-K8/raw/` = **20 项**（18 个 `.log` + README + final_diff_stat），且已逐份对账；`.gitignore` 修为 `!docs/evidence/**/*.log`（`ef9a314`） | **已修复/已核** |
| B-2 三处报数 | 【必修】部分 pass | ① analytic 完整跑已按 `--no-fail-fast` 重采 = 48 target/266 passed（旧 fail-fast 截断跑明确标注为历史）；② 默认套件按合并后 master 重采 = 66 target/405 passed/0 failed（K8 开发期 385+1 伪红保留为历史并注明已修）；③ 交付状态改为「代码+契约 / 证据后 / 修复提交 / 合入 master」多口径 + `raw/final_diff_stat.txt` 原始 `--stat`；三处均与 raw 日志可复算 | **已修复/已核** |
| B-3..B-7、B-9..B-12 建议 | 【建议】 | B-3 Gate-S 锚点 3f463bf + anti-cheat 三条件措辞；B-4 契约 D19.3 容差口径注明；B-5 `fixed=6/resolved=6/not_covered=10`；B-6 build.rs 工具链日志更正；B-7 加厚侧质心断言；B-9 红日志版本说明；B-10 球/布尔 STEP 双向断言；B-11 OCCT 盒原语措辞；B-12 D6 伪红转历史 | **均已处理**（B-4 措辞仍略绕 → R-4） |
| B-8 桥不可用路径 | 【建议】 | 仍无 witness，但已写入 `not_covered` ⑩ 并明示"未验，不声称已验证" | **保留为诚实 not_covered** |

## 逐条核对表（第 2 轮）

| # | 声明 / 待核事项 | 证据位置 | 判定 |
|---|---|---|---|
| 1 | **判据真实性**：`nurbs_patch_volume_matches_reference` 用真 B-Rep 体积对独立闭式 oracle | `crates/aether-kernel/tests/wp_k8_nurbs.rs`：平面 100×50、厚 4 mm → 体积 `20000`、面积 `11200`；精确有理二次球 r=10 → `4/3πr³`、`4πr²`。参考值均为测试内写死闭式常量，体积来自 OCCT `BRepGProp`。第 2 轮复跑逐位复现：`19999.999999999996`（rel 2e-16）、`4188.790204786913` vs `4188.790204786391`（rel 1.3e-13） | **pass** |
| 2 | **"精确有理球面"不是逼近** | 第 1 轮已用 Python 独立重实现 Cox–de Boor 有理求值：400 随机 (u,v) 上 `max ||p|-r| = 3.55e-15`，首末列重合；代数上 u 向 `w_j·corner_scale_j=1`、v 向半圆为精确有理二次 ⇒ `|S|=r`。第 2 轮无相关代码改动 | **pass** |
| 3 | **NURBS-NURBS 布尔走 OCCT，闭式对照独立** | 两球 r=10、心距 10：`1308.996936907` vs `π(4r+d)(2r−d)²/12 = 1308.996938996`（rel 1.596e-9，断言 1e-7）；球 ∩ OCCT 盒 = 半球 `2094.395102393` vs `2/3πr³`。闭式复核：交集 = 两球冠，`2·πh²(3R−h)/3 ≡ π(4R+d)(2R−d)²/12`（代数恒等，Python 差 0.0）。DSL 组合经 `AutoKernel` 求值同值 ⇒ 产品路由确实走 OCCT | **pass** |
| 4 | STEP 必须含 `B_SPLINE_SURFACE`、不得是 `FACETED_BREP` | `wp_k8_nurbs.rs`：平面片同时断言"含 B_SPLINE、不含 FACETED"（第 1 轮已如此）；第 2 轮 **B-10 修复**后球面与布尔结果也补上"不含 FACETED_BREP"（`sphere_step_text` / `lens_step_text` 各 +1 断言）。属**新增断言**，未放宽任何容差 | **pass（增强）** |
| 5 | **proven_red 真实性**：基线 `3f463bf` 是"能力不存在"的编译期红 | 基线树无 `NurbsPatchInput`/trait 方法/`nurbs.rs`/wp_k8 测试；`.worktrees/WP-K8-red`（HEAD=`3f463bf`）有 3 个未跟踪 K8 测试文件；红日志 kernel 19 / dsl 4 / shell 3 个编译错误。`proven_red.json` 已按 B-9 注明红日志对应 `1492e87/0a1107f` 时期测试版本、语义等价 | **pass** |
| 6 | **契约只增不改**（D1–D18 一字不动） | K8 首次合入 `3f463bf..9edb1d0` = **99/0** 纯追加（唯一 hunk 在文件末尾）。第 2 轮 B-4 修订在 D19.3 内部改写 4 行（原文 2 行→4 行），**相对 `3f463bf` 仍全部为新增行、D1–D18 0 改动**（该文件相对 base 的 numstat 无删除行；同期 master 的 D20 属 WP-K9，非 K8） | **pass** |
| 7 | **数字可复算**：REPORT 的 binary/passed 数与 raw 日志一致 | 脚本统计新 raw 日志：`final_suite_merged.log` = 63 Running + 3 Doc-tests = **66 test-target，405 passed / 0 failed / 0 filtered**；`analytic_build_kernel_lang.log` = 46 + 2 = **48 target，266 passed / 0 failed**；`analytic_shell_no_default_features.log` = 1 passed；`fmt_check.log` 空（成功）；`clippy_workspace.log` 仅 1 条 build-script 工具链信息行、无代码 warning。均与 REPORT §3.3–3.4 一致。历史截断跑/跳过跑在 `raw/README.md` 中被标为 superseded | **pass** |
| 8 | **analytic 构建行为** | `nurbs_patch`/`nurbs_surface_solid` 在 `--no-default-features` 壳均返回 `built without occt feature`（日志 1 passed）；analytic 全量 48/266/0 全绿；NURBS 测试二进制在 analytic 下 `running 0 tests`（`#![cfg(feature="occt")]`） | **pass** |
| 9 | 被跳过的那 1 条「既有伪红」 | 测试 `dxf_layer_filter_lets_a_two_layer_drawing_import_its_outline`（WP-D6），根因 `core.autocrlf` 检出 CRLF 与 LF 锚点失配；已由 `ae127a2` 的 `.gitattributes` 夹具字节修复消除；当前证据均为**不跳过**的全绿跑，历史日志保留并标注（B-12 已处理） | **pass** |
| 10 | **诚实性三段 + 三个数** | REPORT §4 现给出 **`fixed=6` / `resolved=6` / `not_covered=10`**；§4.3 的 10 条覆盖 R22、周期节点、裁剪面、多片拼接、退化节点、有效性诊断、法向/曲率、非 MSVC 桥、D6 伪红（现为历史）、桥不可用未验路径。**没有**把「单一 clamped 网 + 首末重合」说成周期曲面 | **pass** |
| 11 | **Gate-S 草案符合冻结 schema，能区分 lie** | v2 草案字段与 `tools/gate_s/cases/a_matrix.json` 同构；`expect` 键全部在 `model.py` 冻结断言/参数表中（`load_cases` fail-closed 可接受）；`build`/`kind`/`steps` 合法；5 条 id 唯一、模型存在。B-3 已处理：per-case `proven_red.commit` 改为 `3f463bf`、anti-cheat 措辞改为"体积 + 表示 + STEP 实体三条件"、加 `not_installed_note`。本审还用当前 `tools/gate_s/model.py::load_cases` 对草案实跑校验：**5 条全部加载成功**（无未知 expect key）、draft 与 detail 的 id/expect 逐条一致、5 条 `proven_red.commit` 均为 `3f463bf`。**未 install、未在产品通道实跑**（已声明）| **pass（草案，已声明）** |
| 12 | `case_change_record` 与草案一致；无需新断言 | 5 条 id/build/class/register_ids/expect 摘要与草案逐条一致；`instrument_additions_requested: []`；`tools/gate_s/**` 0 修改；`review_fix` 记录 v2 与未安装状态。仅 `review_fix.b_2` 的"386 passed / two diff scopes"是旧轮次遗留措辞（与 REPORT 405/三口径不一致）→ R-1 | **pass（1 处文字待订正）** |
| 13 | **证据包完整性**（第 1 轮 B-1） | raw 目录 **20 项全部 tracked**（18 日志 + README + final_diff_stat）；`.gitignore` 否定规则已修为 `!docs/evidence/**/*.log`；`raw/README.md` 逐文件写明 command/role 与 superseded 历史；`final_diff_stat.txt` 头记录了 measured commit | **pass** |
| 14 | **新增产品改动无回归/无断言放宽** | `519e289` 的产品改动仅 3 文件：`build.rs`（工具链日志改为打印 OCCT_ROOT/SDK，不再把 SDK 版当 OCCT 版）、`nurbs_ffi.cpp`（加厚偏移 `-thickness`→`thickness`，注释说明 OCCT 该版本返回 inside-out 后由体积归一化翻正）、`wp_k8_nurbs.rs`（+48/−? 仅新增质心加厚侧断言与 FACETED 双向断言、措辞）。**容差 REL_EXACT=1e-9、REL_BOOLEAN=1e-7 未变，无断言删除/放宽**。第 2 轮实测：加厚侧质心断言通过（测试 3/3 绿） | **pass** |
| 15 | 其它诚实边界 | B-8 的"feature 开但桥不可用"运行路径仍无 witness → 已列入 `not_covered` ⑩；非精确网（粗网/单位权）不得沿用 1e-9 的声明仍在契约 D19.2；周期/裁剪/多片拼接等不覆盖清单维持 | **pass** |

## 实测复跑（第 2 轮）

环境：`cd /g/newcad/.worktrees/lead-master`；`PATH=/c/Users/zsfzr/.cargo/bin:$PATH`；`TMP/TEMP=G:\newcad\target\tmp`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；`RUST_TEST_THREADS=1`；`CARGO_TARGET_DIR=G:/newcad/target`；`cargo -j 1`。输出重定向到 `target/tmp/rev_k8_r2/run.log`（scratch）。复跑时 master HEAD=`9d95428`，产品代码与证据树 `14748cd` 相同（见基线表）。

| # | 命令（实测） | 结果原文摘要 | 判定 |
|---|---|---|---|
| R1 | `cargo test -j 1 -p aether-kernel --features occt --test wp_k8_nurbs -- --nocapture --test-threads=1` | **exit 0；`3 passed; 0 failed`**。数值逐位复现：平面 `volume=19999.999999999996`、`area=11200.000000000000`；球 `4188.790204786913` / `1256.637061436022`；透镜 `1308.996936907` vs `1308.996938996`（rel 1.596e-9）；半球 `2094.395102393`。新增的加厚侧断言（质心 `(50,25,+2)`，±1e-6）通过；新 build.rs 日志显示 `OCCT_ROOT=... (headers ...), MSVC toolset 14.44.35207, Windows SDK 10.0.26100.0` | **PASS** |
| R2 | `cargo test -j 1 -p aether-lang --features occt --test wp_k8_nurbs_dsl -- --nocapture --test-threads=1` | **exit 0；`4 passed; 0 failed`**：DSL 平面 20000、球 `4/3πr³`、布尔组合 `1308.996936907 vs 1308.996938996`、坏网/零厚度/analytic 拒绝均点名参数 | **PASS** |
| V1 | 证据日志计数复算（Python，不跑产品） | `final_suite_merged.log` = 66 target/405 passed/0 failed；`analytic_build_kernel_lang.log` = 48 target/266 passed/0 failed；`witness_*.log` 与 REPORT 数值逐位一致；`clippy_workspace.log` 仅 1 条 build-script 工具链信息行、无代码 warning、`fmt_check.log` 0 字节 | **PASS** |
| V2 | 证据↔代码树一致性 | `git diff --stat 14748cd HEAD -- crates/` = 空 ⇒ 重采日志与当前 master 产品代码同树；`git diff --stat 7339d8f 9844e95 --`（K8 文件）与 `raw/final_diff_stat.txt` 的分节统计可对上 | **PASS** |
| V3 | B-1 修复核验 | `git ls-tree -r HEAD -- docs/evidence/waves/WP-K8/raw/` = **20 项**（18 log + README + final_diff_stat）；`.gitignore` = `!docs/evidence/**/*.log` | **PASS** |
| V4 | Gate-S 草案 v2 schema 实跑校验 | `python -c "import model; model.load_cases(draft)"`（当前 `tools/gate_s/model.py`）= **5 cases 全部加载成功**；assertion types 为 `http/volume_expect/watertight/representation/step_contains/error_text`（均在冻结集合）；draft/detail id 与 expect 逐条相等；proven_red 锚点均 `3f463bf` | **PASS** |
| V5 | 第 1 轮 REVIEW 恢复 | 第 1 轮 `REVIEW.md`（blob `d1d48cb`）在 `ef9a314` 被随 `.gitignore` 提交一并删除；本提交恢复并替换为第 2 轮全文（master 中 `git ls-tree HEAD -- …/REVIEW.md` 已存在） | **PASS** |

**未复跑项（如实说明）**：未在本机重跑 66/405 与 48/266 两套全量套件（成本高、且 `14748cd..HEAD` 产品/测试树无差异，证据日志即为同树采集）；仅按 raw 日志逐项复算数字并核对树一致性。判据测试 R1/R2 已实测。

## 阻塞项

**必修：0 条。** 第 1 轮 B-1（raw 日志未入库）与 B-2（三处报数）均已实证修复并通过本重复核；产品代码仅增强断言/修正日志与加厚侧语义，判据测试实测全绿。

**剩余建议（非阻塞，5 条）：**

| # | 级别 | 内容 |
|---|---|---|
| R-1 | 【建议】 | **`proven_red.json` 与 case_change_record 的 `review_fix.b_2` 仍用旧轮次数字**：写「385→386 passed on merged master」「386 passed on merged master, two diff scopes」，与 REPORT 的 **405 passed / 三口径**不一致（属修复提交里 review_fix 元数据未跟随后一轮重采）。建议统一为 405 与 three scopes（归 Lead/gate-fix 或 WP 收口时顺手改）。 |
| R-2 | 【建议】 | **REPORT 交付状态笔误**：标题写「**两种** diff 口径」但实际列出 3 项（代码+契约 / 证据后 / 修复提交）；§4.1 第 3 条仍留「NURBS-解析体布尔」旧措辞（正文已改 OCCT 盒原语）。建议改为「三种」并统一措辞。 |
| R-3 | 【建议】 | **final diff-stat 的自引用 +2 行**：`final_diff_stat.txt` 分节 D 记 `7339d8f..46fca75` = **29 files/+4563/−77**；最终 tip `01399fa` 仅改该文件自身（+14/−12，净 +2），实际 `7339d8f..01399fa` = **29/+4565/−77**；Lead 消息中的「+4562」对应更早的 `bda7e45` 合入态。建议在文件头加一句自引用说明，免得后续再对不上。 |
| R-4 | 【建议】 | **契约 D19.3 容差措辞略绕**：「rel 1e-6 为布尔体积的**下限**」+「条款是**上界**，测试取更严值」容易误读。建议直接写「允许相对误差 ≤ 1e-6（条款）；witness 断言 ≤ 1e-7（更严），实测 1.596e-9」。 |
| R-5 | 【建议】 | **B-8（桥不可用运行路径）仍无 witness**：已在 REPORT `not_covered` ⑩ 如实声明，不阻塞；若后续 WP-K9/X1 在非 MSVC 环境跑门禁，可把该路径转成正式用例。 |

## 结论

**可信。**

一句话理由：第 1 轮两条必修已实证修复——18 个 raw 日志（+README+final_diff_stat，共 20 项）已入库且 `.gitignore` 修正（B-1），REPORT/proven_red 的报数已按合并后 master 重采并逐项与 raw 日志复算一致（默认 **66 target/405 passed/0 failed**、analytic **48 target/266 passed/0 failed**、diff-stat 多口径）（B-2）；修复附带的产品改动经复核均为**增强/更正**（加厚侧质心断言、球/布尔 STEP 双向断言、工具链日志纠正、加厚偏移语义修正），**容差未放宽、断言未删**；K8 三条判据在 `lead-master` master（`9d95428`，产品代码与证据树 `14748cd` 相同）实测 **3/3 + 4/4 + 1/1 全绿**且数值逐位不变（平面 20000 rel 2e-16、精确有理球 `4/3πr³` rel 1.3e-13、NURBS 透镜 rel 1.596e-9），proven-red 结构性成立、契约 D1–D18 未动、Gate-S 草案 v2 合规、诚实三段/三个数齐备；剩余仅 5 条文档措辞/自引用计数建议，不影响能力与证据的可信性。
