# WP-I8 独立审查（齿轮 / 螺纹 / 螺旋真几何，档 3 / register S3）

> 审查代理：无记忆独立审查（rev-i8）。**只写本文件**；未修改任何产品代码/测试/其它证据，未执行 `git checkout/reset/stash/rebase`。
> 审查方式：git 逐差核对 + REPORT/proven-red/raw 日志逐条对账 + **独立 Python 复算 oracle**（不调用产品代码）+ 在**产品代码与 master 相同的树**上实测复跑 + **产品 HTTP 通道独立取证**（evaluate/export，非 cargo）+ 用**冻结 Gate-S 仪器**对草案做函数级验证。
> 审查时间：2026-12-07 21:55–22:57（Asia/Shanghai）。
> 并发说明：审查期间主树 `G:\newcad` 正在跑 Lead 的 **W7 最终门禁**（21:54–22:33，结果见 §4 R6），随后 Lead 修复 W7 的 analytic-clippy 红（`c6e9dbf`）并启动 **W8** 权威复跑。本审的 git/证据核对在 `.worktrees/lead-master`（master）只读进行；cargo 复跑只在 W7 默认测试阶段结束（target 释放）后执行；探测脚本与自测日志放 `target/tmp/rev_i8/`（不入库）。

## 1. 审查对象与基线

| 项 | 值 |
|---|---|
| 仓库 / 分支 | `G:\newcad`，`master`；本审只读工作树 `.worktrees/lead-master` |
| WP-I8 合并 commit | **`00ee897`**（`merge task/WP-I8 final`；parents `a881a35`（master，含 WP-SLIE/WP-K8） + `e81ddd5`（分支最终 tip）） |
| 分支最终 tip | **`e81ddd5`**（`docs(wp-i8): post-merge re-run evidence…`；parent `8465e55` = merge master `018024f`） |
| 首次合入 master | `a881a35`（parents `b3dc303` + `8465e55`） |
| 本审提交时 master HEAD | `3850a0f`（docs-only；其祖先链含 `06efd78`（merge task/WP-X1，带 W7 证据 + analytic clippy hygiene）、`5ee652a`（WP-X1 final merge）、`00ee897`（本 WP 合并））。WP-I8 相关文件自 `00ee897` 起**唯一差异 = `c6e9dbf` 的 `gear.rs` +1 行 `allow(dead_code)`**（W7 后 lint 卫生修复，经 `06efd78` 进 master）；其余 0 diff。 |
| 计划判据 | `docs/NEXT_ROUND_PLAN_V3.md:161` WP-I8：`involute_gear_volume_matches_closed_form`，scope「内核」，前置 WP-K8 |
| 台账解禁条件 | `docs/CAPABILITY_SCOPE.md:114` S3：判据绿 + 相对误差 ≤1e-6 + 几何为真曲面（非折面近似） |
| 契约 | `docs/evidence/T15.0b_contract.md` 文末 **Contract v3.9 附录（D22）** |
| 证据 | `docs/evidence/waves/WP-I8/{REPORT.md, proven_red.json, gate_s_cases_draft.json, models/*.aether, raw/*}`；`docs/evidence/gate_s/case_change_records/WP-I8.json` |
| 规模（干净口径） | `018024f..e81ddd5` = **31 files / +4371 / −37**；`b3dc303..a881a35` = **31 files / +4354 / −37**（同一文件集：contracts、kernel-occt 两文件、kernel/lang 接线、两组测试、证据 + 根脚本 `capture_proven_red.sh`）。第二次合并 `a881a35..00ee897` = 8 files / +43 / −29（**只证据刷新**：REPORT/proven_red/8 份 raw 日志）。 |
| 规模（任务书给的 `db36fbc..e81ddd5`） | 221 files / +43197 / −272 —— **不是干净 scope 口径**：`db36fbc` 是 WP-I8 分支上的 merge commit（`f8d5e35`+`167f7b1`），早于随后并入该分支的 master 状态（WP-I9/K6/K8/K9/K11/I2 等），因此该区间必然包含其它 WP 的文件。干净口径见上一行（本审据此判越界）。 |
| 产品代码等价性 | `git diff --stat 4191694 5ee652a -- crates/ tools/` = **空** ⇒ W7 门禁构建所用的主树（`task/WP-X1`）产品代码 = `master 5ee652a`；`git diff --stat e81ddd5 00ee897 -- crates/` = 5 files / +859/−31（WP-SLIE 的 server/evaluator/mcp/contracts 增量）⇒ **证据日志的树（`e81ddd5`）缺 SLIE 产品改动，最终 master 含之**；本审在=master 产品代码的树上复跑判据，数字与证据逐位一致（见 §4 R2/R8）⇒ 证据对最终树有效。 |

## 2. 逐条核对表（对应审查任务 6 项）

| # | 待核事项 | 核对方式与证据 | 判定 |
|---|---|---|---|
| 1 | **判据真实性**：`involute_gear_volume_matches_closed_form` 的 oracle 独立、数字可复现、不是实现几何反算 | ① oracle 在 `crates/aether-kernel/tests/wp_i8_gear.rs:121-224` 内**独立重写**齿廓定义：16 点 Gauss-Legendre 按定义积分（滚参数代换）+ Green 定理闭式互校，`REL_ORACLE=1e-12`；② 本审用 Python **独立复算**：numeric=1226.105699609540807、closed=1226.105699609541489，互差 **5.56e-16**；再用本审自己的 Simpson 积分（不抄测试代码路径）得 1226.105699609543 → 期望体积 12261.056996095429 vs 测试 12261.056996095409（差 1.6e-15）；带孔 case 同法差 1.4e-15；③ 测试**不调用**实现侧闭式（`involute_gear_volume`/`helical_solid_volume`/`metric_thread_volume` 在 `crates/` 内 0 调用点，仅定义）；④ 实测复跑 8.806e-7 / 8.369e-7 逐位复现（§4 R2）；⑤ 产品路由 HTTP evaluate 得 12261.046199087868，与直接 OCCT 调用同名数字（测试断言 1e-9） | **pass** |
| 2 | **真曲面证据**：STEP 3,969,541 B 含真曲线实体、无折面；快照 MANIFOLD+degraded:false | ① 复跑打印 `3969541 bytes, B_SPLINE_CURVE_WITH_KNOTS=1259, CIRCLE=160, LINE=1701, faceted=false`（§4 R2 原文）；② 本审**另走产品 HTTP 导出**独立取证：STEP 3,969,535 B（6 字节 header 差异，实体计数完全相同）——`B_SPLINE_CURVE_WITH_KNOTS=1259`、`CIRCLE(=160`、`LINE(=1701`、`SURFACE_OF_LINEAR_EXTRUSION=240`、`MANIFOLD_SOLID_BREP=1`、`CLOSED_SHELL=1`、`FACETED_BREP=0`，文件头 AP242；③ 同一产品 evaluate 的快照 `representation_honesty = {representation:"MANIFOLD_SOLID_BREP", degraded:false}` | **pass** |
| 3 | **负向对照与变异**：折面 2.006e-3、flank_samples 24→4 的 8.152e-5 是否真实 | ① 复跑 `faceted_flank_polygon_fails_the_criterion`：faceted 4-sample volume=12236.462198、truth=12261.056996、**rel=2.006e-3**；历史 `mechanical_features::involute_gear_brep` 实测同为 2.006e-3；本审 Python 独立复算折面多边形 = 2.0059e-3；② 变异红日志（`raw/proven_red_mutation.log`）是真实 cargo 跑：编译 1m01s 后在 `wp_i8_gear.rs:42` panic，`actual=1.226005750100366e4 expected=1.226105699609541e4 relative=8.152e-5 > 1e-6`，算术自洽；本审估算 4 段折线齿面亏 9.7e-4，5 点三次插值约低一个量级 → 8e-5 量级合理。**未重放变异**（需改产品源码，超出本审只读红线）。 | **pass（日志/算术可信；变异未重放）** |
| 4 | **诚实边界**：fixed/resolved/not_covered 与螺纹、变位齿轮、齿根 trochoid、斜齿/内齿、螺旋真圆截面等 | REPORT §4 五段齐全：`fixed` 7 条、`resolved` 5 行、`not_covered` 7 条；螺纹体积**不主张**（§4.3-2、§5）、变位齿轮体积**不主张**（§4.3-1、§5）、齿根 trochoid/根切、斜齿/人字齿/内齿/齿条、齿轮修形、真圆截面螺旋、OCCT 非自适应质量属性通用边界均逐条列出并给替代路径；螺旋真圆截面缺口 7.1e-4 本审复算吻合（96 边形）。**但**：§4.3-2 的“z 端面外溢（−0.45..5.44 对 [0,5]）”是**测量口径错误**——见 §3 B3。 | **基本 pass，1 处事实错误（必修 B3）** |
| 5 | **契约只增不改 + 编号** | `git diff --shortstat 018024f..5ee652a -- docs/evidence/T15.0b_contract.md` = **+143 / −0**（纯追加：v3.8 D21 49 行 + v3.9 D22 93 行 + 1 空行）；顺序 v3.7 D20（K9）→ v3.8 D21（SLIE）→ v3.9 D22（I8）正确；D1–D19（含 K9 的 D20、SLIE 的 D21）**0 行删改**；WP-K9 REPORT 的 D20 引用仍为 D20（未被误改）。**但**：v3.9 附录 `T15.0b_contract.md:1108` 的“编号说明”写“**v3.9 D22 已由 WP-K9（全局容差体系）占用**”——K9 实际是 v3.7 D20，句子自相矛盾；且 I8 代码注释仍有 6+ 处写 “Contract v3.7 (D20)” 指代本 WP（见 B4）。 | **只增不改 pass；编号说明/注释 有必修 B4** |
| 6 | **越界/回归** | 干净 scope 31 文件均在 contracts/occt/kernel/lang/两组测试/证据（+ 根脚本 `capture_proven_red.sh`）；**未改** `tools/gate_s/**`、`docs/CAPABILITY_SCOPE.md`、其它 WP 文件；`Cargo.toml`/`Cargo.lock` 未动；既有测试**0 删除/0 放宽/0 `#[ignore]`**（新增 diff 中无 `#[ignore]`，删除行仅 `build.rs` 重构 37 行）；`build.rs` 由“单源编译”改为“nurbs_ffi.cpp + gear_ffi.cpp 两 TU 归档”，失败时写 compile log 并 fail-closed，未动 NURBS 语义。**回归**：WP-I8 的 `gear.rs` 让 **analytic（`--no-default-features`）构建的 clippy 门禁变红**（见 B1）。 | **scope pass；1 条 lint 级回归（必修 B1）** |

补充核对（Gate-S 草案 / proven-red / 证据质量）见 §3、§5；本审另用**冻结 Gate-S 仪器**实跑验证草案：`model.load_cases` 加载 6 条成功，但 **3 条用例的 `expect` 规格在冻结仪器下会判红**（B2）。

## 3. 阻塞项

### 【必修】（Lead 签字 / S3 解禁前必须处理；B1 为产品代码，B2–B4 为证据/契约文档）

**B1｜产品代码：被审合并 `00ee897` 使 analytic 构建 clippy 门禁变红（Lead 的 W7 门禁因此 `ALL_GATES=0`；修复已由 Lead 做在 `c6e9dbf` 并经 `06efd78` 进 master，本审复跑确认消解）**
- 现象：`crates/aether-kernel-occt/src/gear.rs` 的 `gear_parameters`/`helical_parameters`/`thread_parameters`（`pub(crate)`，只被 `#[cfg(feature="occt")]` 的 `kernel_*_solid` 调用）在 `--no-default-features` 下成为 dead code。
- 证据：主树 Lead 门禁 `docs/evidence/waves/W7/gates.summary`（`c6e9dbf` 入库）：`CLIPPY_ANALYTIC=101`，`ALL_GATES=0`，其余三套测试/名称台账全绿；`W7/gates.log` 的 `CLIPPY_ANALYTIC` 段原文：`error: function gear_parameters is never used (gear.rs:301)`、`helical_parameters (313)`、`thread_parameters (324)`、`error: could not compile aether-kernel-occt (lib) due to 3 previous errors`。本审核对 `00ee897` 的该文件只有 item 级 `allow(dead_code)`（46/338 行），无模块级豁免。
- 修复（`c6e9dbf`，`task/WP-X1`，作者 GLFzr，2026-12-07 22:35，提交说明“lint hygiene only, no behaviour”）：`gear.rs` 顶部 +1 行 `#![cfg_attr(not(feature = "occt"), allow(dead_code))]`；同提交还修了 K9 测试常量并在 W7 证据入库后刷新 test counts。
- 本审验证：在含该修复的树上跑 W7 的**原命令** `CARGO_TARGET_DIR=target/analytic cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings` → **exit 0**；先 `cargo clean -p aether-kernel-occt` 强制重编后仍 exit 0。
- 状态 / 要求：该修复已进入 **master tip**（`c6e9dbf` → merge `06efd78`，本审时 master HEAD `3850a0f`），但仍须以 Lead 的 **W8 权威门禁** `CLIPPY_ANALYTIC=0` 收口；WP-I8 的 REPORT/§3.4 应补记“默认 occt 构建 clippy 绿 ≠ workspace analytic clippy 绿；analytic clippy 红已由 W7 后 hygiene 提交修复”，避免把 “clippy exit 0” 读成全构建口径。

**B2｜Gate-S 草案 3 条用例的 `expect` 规格与冻结仪器不兼容（合入 `tools/gate_s/cases/` 必红）**
用冻结的 `tools/gate_s/model.py` 实测（本审 Python 直接调用，未跑产品）：
1. `WP-I8-S3-involute-gear-standard` 的 `step_contains` 写成 **list-of-dicts**（`[{entity,min},{entity,min}]`，草案 52–61 行）。冻结 `check_step_contains` 对 `list` 的语义是“**必需子串**列表”（`model.py:1205-1207`），会把 dict 的 `str()` 拿去搜 STEP 文本 → 本审用含 60 条 `B_SPLINE_CURVE_WITH_KNOTS` + 60 条 `CIRCLE(` 的合成 STEP 实测：**`ok=False`**（`detail="required STEP substrings"`）。冻结仪器一个 `step_contains` 只能表达一个 `{entity,min}`；要同时断言两类计数须拆成两条 case（或降为子串存在性列表）。
2. `WP-I8-S3-gear-bad-teeth-refused` 与 `WP-I8-S3-gear-analytic-refused` 写 `"http": 4`（草案 87、220 行）。冻结 `status_matches` 对 `int` 是**精确码比较**（`code == spec`，`model.py:497-498`）；真实拒绝是 4xx（如 422），`4 != 422`。本审用 `model.judge` 合成观测实测：两案均判 **lie**（`http False`）；既有 must_fail 用例的写法是省略 `http` 或写 `"4xx"`。应改为 `"4xx"`（或用 `"4xx|5xx"`）。
3. 顺带：草案 67 行与 case_change_record:34 的 oracle 文字“numeric 与 closed-form 路径实测 1.2e-8 一致”不实——真实互校是 `REL_ORACLE=1e-12`、实测 **5.56e-16**；“1.2e-8”是另一件事（自适应 vs 定义级积分差，§4.3-1）。应改为 `1e-12`（或 5.6e-16）。
- 修法：修草案 + `case_change_record`（id/expect 结构不变），本审可用冻结 `model.load_cases`/`check_*` 复跑验证。

**B3｜证据事实错误：螺纹“z 端面外溢（−0.45..5.44 对 [0,5]）”不是几何外溢，是 OCCT `Bnd_Box` 的保守包围盒**
- REPORT §4.3-2（`WP-I8/REPORT.md:203-207`）、`wp_i8_gear.rs:709-716` 的注释均把 witness 打印的 `metrics.bbox_min_mm/max_mm[2]` 当作几何 z 范围，并据此把“端面外溢”写进螺纹 `not_covered` 的根因。
- 本审产品通道实测（`/api/evaluate` thread_m8，`include_mesh=true`）：同一快照 `bbox_min/max[2] = [-0.452751158, 5.439730325]`，但**主实体网格 2464 个顶点 z ∈ [−0.000000000, 5.000000000]**，**0 个顶点越界**；独立导出的 STEP 里 `CARTESIAN_POINT` z 极值 ±0.582959（B 样条**控制点**极点包络，修剪面真实几何仍在 [0,5]）。即：cadrum 的 `bounding_box()` = OCCT `BRepBndLib::Add`（对修剪 B 样条面用极点/保守界），不是实体真实范围。
- 结论不变：螺纹体积对 naive ISO 闭式偏 8.463e-3 是**真实的体积口径问题**（端部相位/沟槽几何与 naive 闭式不对齐），`not_covered` 结论正确；但**理由**要改为“产品 bbox 为保守 Bnd_Box；真实几何 z∈[0,5]；体积偏差来自端部相位/沟槽与 naive 闭式口径”。witness 打印文案应标 “bbox (Bnd_Box, conservative)”，不要写 “z extent/端面外溢”。

**B4｜契约编号说明与代码注释的编号一致性（文档层）**
1. `docs/evidence/T15.0b_contract.md:1108`：“**v3.9 D22 已由 WP-K9（全局容差体系）占用**、v3.8 D21 已由 WP-SLIE 登记，故本附录取 v3.9 D22” —— 事实错误且自相矛盾（K9 = **v3.7 D20**；I8 自己才是 v3.9 D22）。应改为 “v3.7 D20 已由 WP-K9…占用、v3.8 D21 已由 WP-SLIE…登记，故本附录取 v3.9 D22”。
   （本审已核：三段顺序正确、D1–D19 0 改动、WP-K9 的 D20 引用未被误改；缺陷只在这一句“说明”和下面第 2 点的注释。）
2. WP-I8 自己的代码注释仍写旧编号 “Contract v3.7 (D20)”：至少 `crates/aether-contracts/src/lib.rs:413,418-419,423,429,882`、`crates/aether-kernel-occt/src/lib.rs:502`、`crates/aether-kernel/src/auto_kernel.rs:1025`、`crates/aether-lang/src/evaluator.rs:2708`。应统一为 v3.9 D22（或注明“原 v3.7 D20，重编号为 v3.9 D22”）。注意 K9 容差条款的 “v3.7 D20.1/D20.3” 引用是**正确**的，不要一起改。

### 【建议】（非阻塞）

| # | 内容 |
|---|---|
| S1 | **证据可复现性**：`raw/fmt_check.log` 为 **0 字节**（刷新后既无输出也无退出码）；合并后刷新的 raw 日志丢了 `FINAL_*_EXIT=0` 戳且无 `TREE=<sha>`。建议每份日志首行写 `TREE=<commit> <cmd>`、末行写 `EXIT=<n>`（fmt 至少写一行 `FMT_EXIT=0`），否则“fmt/clippy 绿”只能靠间接推断。 |
| S2 | **陈旧注释/数字**：REPORT §2.3（`REPORT.md:53`）“192 采样点 × 6 片”与实现/契约的 **24 采样**不符；`gear_ffi.cpp:515,618-626` 仍说 “96-span 曲线”与 `convert_extrusion_faces_to_bspline`（该函数不存在，实际机制是 `split_lateral_faces` 把同一 B 样条拉伸面按 u 切成 6 片）；`wp_i8_gear.rs:524-525` 注释仍写变位齿轮 “~1.8e-6”，实测打印为 8.910e-7（REPORT 已写“另配置 1.8e-6”，注释未跟上）。 |
| S3 | **越界但无害的新增文件**：`capture_proven_red.sh`（仓库根，44 行，WP-I8 证据采集脚本）不在任务书列的 scope 内（contracts/occt/kernel/lang/证据），属 additive 工具。建议移到 `tools/` 或在 `raw/README` 说明归属；不影响本 WP 结论。 |
| S4 | **proven_red 基线表述**：`proven_red.json` 称 `db36fbc` 是 “master at the last merge before WP-I8”，实际是**分支上的** merge commit（parents `f8d5e35` + `167f7b1`）。建议改为“分支 merge base（内容=WP-K8 合并后的 master）”。 |
| S5 | **台账更新（Lead/X2 负责，本 WP 正确未改）**：`docs/CAPABILITY_SCOPE.md:114` S3 行仍为“未解禁 — WP-I8 属档 3、无提交”。解禁措辞建议只主张“**齿轮判据通过（测量口径见 D22.4.3）+ 螺旋真几何**；螺纹体积 `not_covered`”，不要写成“任意实体体积 ≤1e-6”。 |
| S6 | **STEP 字节口径**：REPORT 的“3,969,541 B”是 test-route（`kernel.write_step`）；产品 `/api/export/stp` 实测 3,969,535 B（同实体计数、6 字节 header 差）。建议 REPORT 注明口径，避免 Gate-S 侧对不上。 |
| S7 | **测量口径的残余风险（披露已足够，但解禁时要复述）**：判据 8.8e-7 余量仅 12%，且 REPORT 自述“另配置 1.8e-6”；齿轮靠“同曲面切 6 片”把 OCCT 非自适应积分压进 1e-6（D22.4.3 已披露）。这不是判据造假（几何未变、oracle 独立），但解禁文本不应把 1e-6 推广到任意多跨度 B 样条实体。 |
| S8 | **`proven_red.json` 的耗时字段未随最终树刷新**：`green_output_summary` 写 “5/5 passed in **89.91 s**”、DSL `elapsed_s: **693.29**`，而最终 raw 日志为 **89.19 s / 683.48 s**（REPORT §3.4b 也用后者）。数字（体积/rel）逐位一致，仅耗时口径不一致；建议同步或注明“旧一轮耗时”。 |

## 4. 实测复跑

环境：`cd /g/newcad`；`export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"`；`TMP/TEMP=G:\newcad\target\tmp`；`OCCT_ROOT=G:\newcad\target\occt-prebuilt\occt-8_0_1_rev4-x86_64_pc_windows_msvc_MD`；`RUST_TEST_THREADS=1`；`CARGO_TARGET_DIR=G:/newcad/target`；`cargo -j 1`。输出重定向到 `target/tmp/rev_i8/*.log`（scratch，不入库）。**W7 默认测试阶段（`TEST_DEFAULT_OCCT`）结束后才开始 cargo 复跑**；W7 的 analytic 阶段用 `target/analytic`，与本反复跑的 `target/` 不共享锁。树口径：R1–R4 时主树 HEAD=`4191694`（产品代码与 master `5ee652a` **逐字节相同**，见 §1）；R5/R7 时主树 HEAD=`c6e9dbf`（相对 master 仅 `gear.rs` +1 行 `allow(dead_code)`、1 个 K9 测试常量、证据/台账改动，**无行为变化**）；R8 用 21:39 构建的 `aether-app.exe`（产品代码=master）。

| # | 命令（实测） | 结果原文摘要 | 判定 |
|---|---|---|---|
| R1 | `cargo fmt --all -- --check` | **exit 0**（无输出） | PASS |
| R2 | `cargo test -j 1 -p aether-kernel --features occt --test wp_i8_gear -- --nocapture --test-threads=1` | **exit 0；`5 passed; 0 failed`（91.68s）**。原文：`gear m=2 z=20 x=0 b=10: volume=12261.046199087868 expected=12261.056996095409 rel=8.806e-7`；`gear STEP: 3969541 bytes, B_SPLINE_CURVE_WITH_KNOTS=1259, CIRCLE=160, LINE=1701, faceted=false`；`m=2 z=24 … rel=8.369e-7`；`faceted 4-sample…rel=2.006e-3`；`helix … rel=2.686e-7`；`thread … rel=8.463e-3`、`removes 17.021%`、`z extent: [-0.452751, 5.439730]` | PASS（数字逐位复现） |
| R3 | `cargo test -j 1 -p aether-kernel --no-default-features --test wp_i8_gear_analytic -- --test-threads=1`（另以 `--nocapture` 复跑取数） | **exit 0；`2 passed; 0 failed`（0.00s；compile 1m10s）**；`--nocapture` 原文：`historical faceted demo: volume=12236.462198 closed form=12261.056996 rel=2.006e-3` | PASS |
| R4 | `cargo clippy -j 1 -p aether-kernel-occt --all-targets -- -D warnings` | **exit 0**（`Finished dev profile … in 4.87s`，无代码 warning） | PASS |
| R5 | `cargo test -j 1 -p aether-lang --features occt --test wp_i8_gear_dsl -- --nocapture --test-threads=1` | **exit 0；`4 passed; 0 failed`（672.15s；另等待 W8 构建锁约 3 min、编译 3m52s）**。原文：`DSL helix volume=10651.561437229 expected=10651.564297733`；`DSL gear volume=12261.046199088 expected=12261.056996095`；`DSL thread volume=208.548362716 plain cylinder=251.327412287`；`dsl_rejects_bad_gear_specifications ... ok` | PASS（逐位复现） |
| R6 | **Lead W7 门禁**（主树，非本审发起；`docs/evidence/waves/W7/gates.summary`） | `FMT=0 CLIPPY_DEFAULT_OCCT=0 DOCS_GATE=0 TEST_DEFAULT_OCCT=0 TEST_ANALYTIC=0 TEST_OCCT_CRATES=0`，`TESTNAME_MISSING_*` 全 0，**`CLIPPY_ANALYTIC=101`**，`ALL_GATES=0` | **红（WP-I8 部分原因，见 B1；已由 c6e9dbf 修）** |
| R7 | 修复树上的 W7 原 clippy 命令：`CARGO_TARGET_DIR=target/analytic cargo clippy -j 2 --workspace --no-default-features --all-targets -- -D warnings`（先 `cargo clean -p aether-kernel-occt`） | **exit 0**（重编 `aether-kernel-occt` 后 `Finished … in 1.93s`） | PASS（B1 修复验证） |
| R8 | **产品 HTTP 通道独立取证**（`aether-app.exe --serve`，evaluate/export；非 cargo、非测试断言） | gear：`volume_after_mm3=12261.046199087868`、`MANIFOLD_SOLID_BREP`、`degraded=false`；STEP 3,969,535 B，`B_SPLINE_CURVE_WITH_KNOTS=1259 / CIRCLE(=160 / LINE(=1701 / SURFACE_OF_LINEAR_EXTRUSION=240 / MANIFOLD_SOLID_BREP=1 / FACETED_BREP=0`。thread：volume=208.548362716、bbox z=[−0.452751,5.439730]、**mesh 2464 顶点 z∈[−0.000000,5.000000]（0 越界）**、STEP 极值 z=±0.582959（控制点） | PASS（并据此定 B3） |
| R9 | **oracle 独立复算**（Python 重写定义，不调用产品代码） | 数字 vs 闭式：5.56e-16（z20）/1.37e-16（z24）；独立 Simpson：12261.056996095429（差 1.6e-15）；折面 2.0059e-3；96 边形面积亏 7.138e-4；螺纹 naive ISO=206.798286212（与实测差 8.463e-3） | PASS |
| R10 | **冻结 Gate-S 仪器校验草案**（Python 调 `tools/gate_s/model.py`） | `load_cases`：6 条全部加载（无未知 expect key）；`check_step_contains(gear_case)`（合成 STEP 含 60 条两类实体）→ **ok=False**；`judge` 两个 `http:4` 的 must_fail 案 → **lie**（详见 B2） | 草案 3 条须修（B2） |

**未复跑项（如实说明）**：① 两条 proven-red 未重放（需临时改产品源码，超出“只写 REVIEW.md”红线；改以日志原文 + 源码存在性 + 算术自洽核对）；② 未运行 Gate-S 本体（语料未合入，且 W8 门禁在跑；只做冻结仪器函数级验证）；③ 未重跑全量 workspace（Lead 的 W7 已跑三套：三测试套全绿、名称台账 0 缺；唯一红是 `CLIPPY_ANALYTIC=101`，其日志中的 3 条 dead-code 均为 WP-I8 `gear.rs`；Lead 的修复提交 `c6e9dbf` 同时还修了 1 个 K9 测试常量。B1 用定向命令复跑验证修复）；④ 未逐字节哈希 test-route 的 STEP（该 STEP 不落盘），改为产品通道独立导出计数 + 测试打印双重核对；⑤ 本审结束时 Lead 的 **W8 权威门禁**已在主树启动（`docs/evidence/waves/W8/`，`TEST_DEFAULT_OCCT` 阶段进行中），其最终结果不在本审范围内。

### R5 结果（DSL 复跑）

`cd /g/newcad`；主树 HEAD=`c6e9dbf`（相对被审合并 `00ee897`，`crates/` 只多 `gear.rs` 的 lint 修复 1 行，无行为变化）；命令见 R5；日志 `target/tmp/rev_i8/dsl_witness.log`。结果 **exit 0、`4 passed; 0 failed; finished in 672.15s`**，四个用例的打印数字与 `raw/dsl_witness.log`（683.48s）逐位一致。该套件耗时约 11.2 min，与 REPORT §3.3“约 11.5 min、不进快速门”的口径一致；因此本审按任务书授权把它放在最后跑一次，未把它计入快速复跑。

## 5. 结论

**有条件可信。**

理由：
1. **判据成立且可复现**：`involute_gear_volume_matches_closed_form` 的 oracle 是测试内**独立重写的定义 + 16 点 Gauss-Legendre 定义积分 + Green 闭式互校**（本审独立复算互差 5.6e-16、与自写 Simpson 差 1.6e-15），**没有**用实现几何反算；两次复跑逐位复现 **8.806e-7 / 8.369e-7 ≤ 1e-6**；产品路由（HTTP evaluate）与直接 OCCT 调用同值。折面负向对照 **2.006e-3** 真实（测试/历史 demo/本审 Python 三方一致），变异红 8.152e-5 的日志与算术可信（未重放）。
2. **真曲面成立**：产品通道导出的 STEP 含 **1259 条 `B_SPLINE_CURVE_WITH_KNOTS`、160 `CIRCLE`、1701 `LINE`、240 个拉伸面**，`MANIFOLD_SOLID_BREP=1`、`FACETED_BREP=0`；快照 `MANIFOLD_SOLID_BREP + degraded:false`。**没有**折面替身路径（analytic 后端显式拒绝，2/2 绿）。
3. **诚实边界基本成立**：fixed/resolved/not_covered 三段齐全，螺纹/变位齿轮体积**均未被说成通过**；但螺纹“z 端面外溢”的**证据理由**是 bbox 测量口径错误（B3）、Gate-S 草案 3 条规格会在冻结仪器下判红（B2）、契约附录编号说明与代码注释仍混用旧 D20（B4）、并有一条产品代码 lint 回归使 Lead 的 W7 门禁变红（B1，已由 Lead `c6e9dbf` 修复、本审复跑验证）。
4. **无越界**：31 文件干净 scope，未动 `tools/gate_s/**`、`CAPABILITY_SCOPE`、其它 WP；既有测试 0 删除/放宽。
5. **S3 解禁建议**：**齿轮判据 + 真曲面条件成立（可解禁“渐开线齿轮真几何/体积判据”，测量口径按 D22.4.3 披露）**；螺旋真几何成立（附加判据 2.686e-7）；**螺纹只解禁“真几何/非光孔”，体积 `not_covered`**。B1 的修复已在 master tip（`06efd78` 带入 `c6e9dbf`），只待 **W8 权威门禁收口 + WP-I8 REPORT 补记**；**B2/B3/B4 须在证据/契约侧订正**（不触及产品代码，不影响判据成立性）。

一句话：**能力与判据可信、数字可复算、真曲面证据充分；但证据包（Gate-S 草案、螺纹 bbox 事实、契约编号）与一条 analytic-clippy 产品回归须先按 §3【必修】收口，才可作为 Lead 签字与 S3 解禁依据。**
