# WP-X1 独立审查报告（Gate-S 全量报告 / 收尾诚实性测量）

> 审查者：独立审查代理 rev-x1（无项目历史记忆；仅以仓库证据 + 独立解析 + 只读复跑 + git plumbing 为据）
> 日期：2026-12-07｜对象：master `5ee652a`（merge `task/WP-X1`；分支 tip `4191694`；**被审 merge 对象不变**，审查末 master 已叠到 `06efd78`，只加 review/W7 证据与 clippy hygiene，未动 `tools/gate_s`/`docs/evidence/gate_s`）｜计划：`docs/NEXT_ROUND_PLAN_V3.md` §4.6 WP-X1
> 基线：v3 冻结 tag `gate-s/baseline-v3`（`1fd0ba9`）；WP-X1 分支 base `8609d58`；合并前最终 master `00ee897`；被测产品源码 commit `a881a35`
> 环境：主树 `G:/newcad`（审查时为 `task/WP-X1` `4191694`；W7 结束后 Lead 又提交了 `c6e9dbf` 的 post-gate clippy hygiene，**不影响被审 merge `5ee652a`**）；git 操作一律在 `G:/newcad/.worktrees/lead-master`（master）执行
> 红线遵守：**只新增本文件**；未改产品代码/测试/语料/其它证据；未 checkout/reset/stash/rebase；Gate-S 复跑使用临时 JSON + `--no-coverage`，不写证据目录。

---

## 1. 判定

**通过（有条件，PASS with conditions）**。

WP-X1 的三条完成判据经独立复核全部成立，且核心诚实性声明可以逐字节复算：

1. **产品默认构建 S 类 LIE = 0**：不是报告手写——由 `report_final.json` 的 303 条 `results` 独立聚合得到（`class=="S" and verdict=="lie"` 按 build family 分组，default family 0 条、analytic 2 条），生成该字段的 `tools/gate_s/run.py` 代码路径也已核对；进程硬门 `hard_gate.passed=true`、`basis="product-default (shipped build; D-034)"`。
2. `resolved_ratio`（`0.828383`）与 `fixed_ratio`（`0.749175`）、`fixed_ratio_strict`（`0.534653`）均写入 `report_final.json`、REPORT §0/§4.1 与 SUMMARY，且可由四桶计数独立复算一致。
3. 负向对照台账 **157 条 / 59 register ≥ 覆盖条数 63**；157 条的证据文件全部存在且 `evidence_sha256` 与磁盘字节逐条一致。

**四数一致性**：`report_final.json` ↔ REPORT ↔ SUMMARY 的 total（303）/ 产品默认 family（176 = default 125 + occt 51）/ 解析（127）/ 全语料四桶（227/24/34/18）/ S-lie（产品默认 0、解析 2）/ register 执行覆盖（60/63、56/63、63/63）**逐数一致，无一处偏差**（见 §3.1）。

**反作弊红线**：未发现把 LIE 改判成 pass/refused（唯一 S 类改判 S16 有独立证据链，见 §3.3）、未发现放宽断言/容差、未发现删用例（v3→v4 删除 0）、未发现用 build-semantics 掩盖产品缺陷。117 条 `also_builds` 全部有逐条 `case_change_record`（含 pilot 两构建实测结论与批准人）；全部 10 个断言/期望变更（9 个 WP-X1 + 1 个新增用例）逐条留档。

**冻结纪律**：FREEZE_v4 §10、`report_final_provenance.json`、`tested_source_commit` 与最终 master 的等价性声明经独立 git 验证成立；审查发现 FREEZE_v4 内部 **2 处文档级不一致**（§3 语料哈希陈旧、§5/R04 阈值写 5→0 而实际 5→2），已在审查后由 Lead 修复（`ed5527c`，见 §5），不涉及测量本身。另有 3 条【建议】。

- **阻塞项：【必修】2（均为文档勘误，不涉及测量造假；审查后已由 `ed5527c` 修复，见 §5）；【建议】3（F3 生成器已改、REPORT 待重生成；F4 tag 待 Lead；F5 语义建议）。**
- **轻量复跑**（用最终 run 快照二进制）：5 条产品默认 S 类用例 **5/5 PASS、S-class LIE=0、exit 0**（§4-7）。
- **未发现**：改测试变绿、放宽断言/容差、删测试、隐藏 LIE、build-semantics 掩盖产品缺陷、报告数字手写。

---

## 2. 审查对象与基线

| 项 | 值 | 复核方式 |
|---|---|---|
| 计划判据 | V3 §4.6 WP-X1：`--full` 跑两构建；`lie_count==0`（S 类）；`resolved_ratio` 写入报告；台账条目数 ≥ 覆盖条数 | 读计划原文（`NEXT_ROUND_PLAN_V3.md:169`、§9） |
| 合并 commit | master `5ee652a`（parents：`00ee897`（master）+ `4191694`（task/WP-X1）） | `git cat-file -p` |
| 分支 tip | `4191694`（`docs(wp-x1): final SUMMARY…`） | `git log` |
| 被测产品源码 | `a881a358b0a49fe77a735d69d97879070fe7c6ac`（master 上最后一个改 `crates/`/`apps/` 的 commit） | `git log -1 00ee897 -- crates apps` |
| 最终 master（合并前） | `00ee897`（merge `task/WP-I8` final） | `git log` |
| v3 冻结基线 | tag `gate-s/baseline-v3` → `1fd0ba9`（tree `0d9e28a`） | `git cat-file -p` |
| WP-X1 分支 base | `8609d58`（Lead D-044/D-045 提交） | `git merge-base`；`git rev-parse 21bbb33^` |
| 最终报告 | `docs/evidence/gate_s/report_final.json`，sha256 `e011ee1c488c3588251812a96b42c1c57e2858e5012590691d21d416fdc76244` | `certutil -hashfile` 实测一致 |
| provenance | `docs/evidence/gate_s/report_final_provenance.json`（sha256 `31983d63…`），记录报告 sha256/产品源码等价性/二进制 sha | 实测文件 sha 与内容核对 |
| 负向对照台账 | `docs/evidence/gate_s/negative_controls.json`（sha256 `4a50c67a…`）：157 条 / 59 register / 4 gaps / post_fix_verification 7 条 | 独立解析 + 证据逐条核验 |
| 覆盖 | `docs/evidence/gate_s/coverage.json`（sha256 `3fa977ba…`）：open 63/63 静态引用 | 只读复跑独立重算 |
| 冻结声明 | `docs/evidence/gate_s/FREEZE_v4.md`（sha256 `2f991378…`）§2/§3/§5/§10 | 逐节核对 |
| 语料 | `tools/gate_s/cases/**` 5 个文件 / **181 条用例** / 展开 303 results / `case_corpus_sha=4394d11084012b33818e43a8fa073a5ae499dc0a0b7b958ed8e24aca497105eb` | 按 run.py 规则独立重算，与 JSON 一致 |
| 仪器/记录 | `tools/gate_s/**`（model/run/coverage/proven_red/selftest 等 10 文件改动）＋ `case_change_records/WP-X1{,-b-s16-and-strengthenings,-c-d046-multi-root-oracle-fix}.json` | `git diff 8609d58 4191694` 逐文件审阅 |
| 参考格式 | `docs/evidence/waves/WP-K5/REVIEW.md` | — |

> 注：本审开始时 master 头为 `5ee652a`；审查期间 Lead 又合入无关的 review 文档（`8bc369a` WP-K9 re-review）与 W7 证据/clippy hygiene（`06efd78`）。`git diff 5ee652a..06efd78 -- tools/gate_s docs/evidence/gate_s docs/evidence/waves/WP-X1` 只有本 REVIEW 文件，**WP-X1 合并对象未变**；本审提交即叠在其上。审查末主树出现的 `c6e9dbf` 是 W7 后 clippy hygiene 提交（compile-only `allow(dead_code)` + 测试计数），不在本审对象 `5ee652a` 内。

补充事实（用于判定"未被 WP-X1 偷改产品"）：

- `git diff a881a35..00ee897 -- crates apps` = **0 行**（独立实测）。
- `git diff 4191694 a881a35 -- crates apps` = **0 行**；`git diff 760ab6c a881a35 -- crates apps` = **0 行**，即合并/冻结后所测产品树 = 最终 master 产品树。
- WP-X1 分支的 19 个 first-parent 提交逐一点算触及 `crates/`/`apps/` 文件数 = **全部 0**；产品变更来自 master 侧合并（WP-SLIE `b3dc303`、WP-I8 `a881a35` 等），不是本包。

---

## 3. 逐条核对表

### 3.1 四数一致性（判据核心，自己 parse JSON）

全部数字由 `report_final.json` 独立聚合（python 读取 303 条 `results`），再与 REPORT.md / SUMMARY.md 叙述逐数对照：

| 指标 | JSON 独立聚合 | REPORT.md | SUMMARY.md | 结论 |
|---|---|---|---|---|
| total results | **303**（`counts` 四桶和=303；`cases_total`=303） | §0 "total results 303" | 303 | ✅ |
| 全语料四桶 | pass **227** / refused **24** / LIE **34** / unknown **18** | §0 同 | 同 | ✅ |
| 产品默认 family（default 125 + occt 51） | results **176**；pass **138** / refused **15** / LIE **15** / unknown **8** | §0 138/15/15/8（results 176）；§3.2 分 build 125+51 | 同 | ✅ |
| 解析构建 | results **127**；pass **89** / refused **9** / LIE **19** / unknown **10** | §0 127，89/9/19/10；§3.2 127 | 同 | ✅ |
| S 类 LIE | 产品默认 family **0**；解析 **2** | §4.2 0；§4.3/§3.7 2 | 同 | ✅ |
| fixed_ratio | 227/303 = **0.749175** | §0/§4.1 同 | 同 | ✅ |
| fixed_ratio_strict | (227−65)/303 = **0.534653** | §0/§4.1 同 | 同 | ✅ |
| resolved_ratio | (227+24)/303 = **0.828383** | §0/§4.1 同 | 同 | ✅ |
| register 执行覆盖 | default family **60/63**、analytic **56/63**、union **63/63**；缺 **D02/D03/M23** | §0 60/63、56/63；§3.4 同 | 同 | ✅ |
| required-rejection PASS | **65** | §0 65 | — | ✅ |
| M 类能力拒绝（不计 resolved） | `refused_m_class_count=8`（8 条均 `verdict=unknown`，不在 refused 桶；`refused` 24 条中 M 类=0 → `refused_non_M=24`，比值定义自洽） | §0 8 | — | ✅ |
| 语料 | 181 条 / 117 `also_builds` / sha `4394d110…` | §0/§3.3 同 | 181/117/同 sha | ✅ |
| 负向对照 | 157 条 / 59 register | §3.5 同 | 同 | ✅ |

**结果级不变量**（独立脚本全量扫描 303 条）：每条都有 ≥1 断言、有 `register_ids`；`pass` 无失败断言（227/227）、`lie` 必有失败断言（34/34）、`refused`/`unknown` 均有 reason；`lie_details`/`refused_details`/`unknown_details` 与 `results` 一一对应（mismatch=0）。即报告不是"只报汇总数字"，每条结果都可下钻到断言级。

**等价性独立验证**：`tested_source_commit=a881a35`、`final_master_head=00ee897`、`git diff a881a35..00ee897 -- crates apps` 为空（0 行）；`a881a35` 确为 `00ee897` 上最后一个触碰 `crates/`/`apps/` 的 commit；分支 tip 与合并树的产品树均与 `a881a35` 相同。**"本次 full 对最终 master 有效、无需重跑"的声明成立。**

**二进制身份**：报告记录 default/occt `c537a03f…3ace`、analytic `46c83bf1…c387d9`，`stable_during_run=true`；报告记录的 run 快照 `target/gate_s_bin/run_20261207-214147/{default,occt,analytic}.exe` 三个文件均存在、sha256 与报告逐一相同（审查时实测），这是最终 run 的二进制锚点。**注意**：审查末尾 Lead 的 W7 修（`c6e9dbf`，post-gate clippy 修）重建了 canonical `target/debug/aether-app.exe`（22:33，新 sha `6dadeebd…`），故"当前 canonical 路径"已不再等于最终报告二进制；这不影响报告有效性（run 时 `stable_during_run=true` + 快照 sha 与报告一致），但 X2/复跑应使用报告记录的快照路径而不是看当前 canonical 路径。本审的轻量复跑即用该快照二进制完成（§4-7）。

**S 类逐构建独立统计**（从 `results` 聚合）：产品默认 family 的 S 类 53 条 = pass 51 / refused 2 / **LIE 0**；解析 44 条 = pass 41 / refused 1 / **lie 2**；且两条 S 残余在 default 侧均为 PASS（build-semantics 差异真实存在，不是"只在解析侧隐藏"）。

### 3.2 硬门口径（D-034/D-046）

**从 JSON/仪器代码聚合，不是手写。** `run.py` 的判定链：`lie_s = [r for r in lies if r["class"]=="S"]` → 按 `build_family()`（`occt`→`default`）分组 → `hard_gate_ok = s_lie_by_build_family.get("default",0)==0`；失败则 `return 1`。报告字段 `hard_gate = {rule: "GATE_S_SPEC §3 + D-034 … SHIPPED PRODUCT DEFAULT … never claimed zero", basis: "product-default (shipped build; D-034)", product_default_measured: true, s_class_lie: 2, s_class_lie_product_default: 0, s_class_lie_analytic: 2, passed: true}`。口径与 D-034 第 1/2/4 条一致（硬门=产品默认；解析残余逐条披露、不得声称清零）。

**解析 2 条 S 残余逐条披露、未声称清零**：`lie_details` 中 S 类 LIE 仅 2 条，均 `build=analytic`：
- `B-C-fillet-default`（register S05/S06；失败断言 `representation`、`volume_expect`）
- `C-LEAD-1-fillet-default-step`（register S05/S06；同断言）

REPORT §3.7/§4.3、SUMMARY、FREEZE_v4 §10 均写"2 条残余 → WP-S2，披露项、不声称清零"；`hard_gate.rule` 也明确 analytic residual "never claimed zero"。✅

**15 条产品默认非 S LIE 逐条列出、映射 open register、无改判**：

- `lie_details` 的 default family LIE = **15**（M 7 / A 6 / D 1 / R 1），REPORT §3.6 的 15 行与 JSON 的 case id、class、失败断言类型**逐条集合相等**（脚本比对 mismatch=0）。
- 15 条引用的全部 register id（M24/A04/M09/M06/D04/A07/A02/A10/A06/A11/M14/M15/M16/R03）**全部属于 `register.json` 的 63 条 open 行**（独立核验，非 open 引用 0 条）；`B-D-rib-hole-clash` 的 A04 等无直接负责 WP 的条目在 REPORT 中标注 "（V3 无直接 WP / register open）"，未虚构已关闭。
- pilot→final 的产品默认 verdict 变化只有 6 条，全部有归因（见 §3.3），15 条既有 LIE 无一条被改判。

### 3.3 反作弊红线（逐条）

**a) 用例只增不删（对比 v3 冻结语料）**：`gate-s/baseline-v3` → `4191694`：180 → 181 条；**删除 0**；新增 1（`C-AUDIT-S16-fillet-product-no-truncation`）；修改 125 条。其中 **117 条仅新增 `also_builds`**（断言/期望/容差未动），14 条含断言/期望变更：9 条属 WP-X1（A-S9/A-S10 ×4、S16-truncate、M12-surface、D02-errata、M22-cli-82、R04-handle-growth），另 5 条（A-S4/A-S4b ×2、A09）是 v3→分支 base 的**既有**授权变更，由更早的 `0008-s4-closed-form-oracle.json`、`0009-a09-decompile-unsupported-semantics.json` 记录（Lead 2026-12-06 批准），不计入 WP-X1。以 WP-X1 自身 base（`8609d58`）计：修改 123 条 = 117 `also_builds` + 9 断言/期望变更，**无删除**。

**b) 每处改动都有 `case_change_record`（原断言/新断言/依据/批准人）**：
- `WP-X1.json`：`add_also_builds` 117 条**逐条**列 case id / class / kind / build / pilot analytic+default verdict / basis；`case_bug_fix`（M12）给出 old/new/steps/断言组与"not_a_weakening"论证；`deletions: 0`；`corpus_sha_after=4394d110…`。批准人 "Lead (D-039/D-045)"。
- `WP-X1b-s16-and-strengthenings.json`：S16 改判（old/new 断言 + impl-slie 实测证据）、新增 S16 产品用例、M22/R04/D02 加强，逐条 old/new；批准人 "Lead (D-039/D-045)"。
- `WP-X1c-d046-multi-root-oracle-fix.json`：A-S9/A-S10 期望 6,984,000→9,144,000、64,000→128,000，附 closed-form 算术与容差 1e-6 不变声明；批准人 "Lead (D-046)"。
- 独立核对：117 条 `also_builds` 的 case id 集合与语料/报告 `build_expansion` 完全一致（双向差集为空）；9 条变更 case 全部被上述 record 覆盖；`git diff` 未发现第 10 条无记录的断言/期望改动。
- 独立核对（record vs 实测）：`WP-X1.json` 的 117 条 `pilot_analytic`/`pilot_default` 结论与 `raw/x1_pilot_full_{analytic,default}.json` 的实际 verdict **逐条一致（0 mismatch）**；其中 lie→pass 4 条（A-S6/A-S6b/B-C-fillet/C-LEAD-1）、pass→lie 1 条（C-SILENT-tiny_dim，随后被 WP-SLIE 修复）与 triage 叙述一致，证明 `also_builds` 展开不是拍脑袋选择。

**c) 有没有把 lie 改判成 pass/refused**：逐 case 比较 pilot 报告与最终报告的产品默认 verdict，**只有 6 条 lie→pass**：
- 5 条来自 **WP-SLIE 产品修复**（`C-SILENT-huge_dim`、`C-SILENT-tiny_dim`、`C-SILENT-comments_only`、`C-SILENT-unused_solid_dropped`、`C-AUDIT-S11-two-let`）——WP-SLIE REPORT 有逐条 before/根因/改法/after 与产品源码改动；WP-X1 分支自身 0 个产品文件改动（§2）。
- 1 条 `C-AUDIT-M12-surface` 是**用例自身 bug 修正**（旧 `must_fail` 前提在 WP-K7 实现 sphere 后过时，改为正面能力断言 + build `both`），WP-X1.json `case_bug_fix` 留档，WP-K7 commit `aaf2bcf` 在 master 内。
- 解析侧：6 条 lie→pass = 上述 4 条 WP-SLIE 修复 + M12 + S16（见下）。
- **S16 是唯一 S 类"改判"**：`C-AUDIT-S16-fillet-truncate` 由 `degraded:true`（全文档首匹配）改为 `degraded:{snapshot:last,expect:true}` 且限定 analytic；另有新增产品用例正面断言。依据是 `docs/evidence/waves/WP-SLIE/S16_HANDOFF_TO_X1.md` 的独立实测（产品默认 16 条凸边全部 fillet、EXACT、无截断；解析侧第 12+ 条被跳过并标 degraded；`check_degraded` 旧实现读 snapshot 0 造成恒 LIE）与 WP-X1b record。该改判**不是**把产品 lie 改成 pass，而是把"产品无截断"从错误期望中剥离。除此之外无任何 verdict 改判（S 类 LIE 从 pilot 的 6 条到最终产品默认 0 条，差额 5 条 WP-SLIE 修复 + 1 条 S16 剥离）。

**d) 断言有没有被放宽**：逐条审阅 9 个变更：
- `R04` max_growth **5→2**（收紧；实际值 2，FREEZE/record 文字写 0 属陈旧，见 F2）。
- `D02` 由 `contains "D17"` 改为 Contract v3.1 四个正文标记 + `errata_checks.json` 存在（加强）。
- `M22` 新增 manifest 结构断言（`unit_volume_mm3`/`density_source`/`unique_step_files` + 33 parts + 统一 STEP，加强）。
- `A-S9/A-S10` 期望体积按 D-046 多体聚合算术修正（6,984,000→9,144,000；64,000→128,000），**容差 1e-6 不变**，且改前/改后均 PASS（不是 lie 改判）。
- `S16` 断言改为读**最后一个** snapshot（旧实现读第一个；对新语义更精确；旧断言在多特征管线恒误判）——有独立证据，不是放宽。
- `M12` 由 must_fail 改为正面能力断言（语义修正，断言条数 4→6，加强）。
- 断言数量独立核对：M12 4→6、M22 1→2、S16 1→1、A-S9/A-S10 4 条 5→5，其余不变；WP-X1 改动中**无断言删除**（A09 的 2→1 属更早 record 0009 的授权变更，非 WP-X1）。
- `model.py` 的 `check_degraded` 扩展为 dict 形式只被 2 条 S16 用例使用（语料扫描确认），布尔形式行为不变；`also_builds`/`--cases-dir`/schema v4 均为向后兼容的加法（`selftest_select.py` ALL OK，实测 181 条 / 117 also_builds / sha 一致）。

**e) 有没有隐藏的"仪器作弊"**：`tools/gate_s` 的 diff 逐文件审阅，未发现按 case id/期望值特判的代码；verdict 仍由 `model` 的原子断言 + driver 产出的真实 HTTP 响应计算；17 个 `also_builds` 之外的解析侧 verdict 仍按原逻辑；`proven_red.py --binary` 仅增加"复用已构建二进制"能力并在 JSON 记录 `binary_source="--binary override"`（不声称验证源码 commit）。

### 3.4 覆盖与负向对照

**覆盖（独立重算，用 `results[].register_ids` ∩ `register.json` open 行）**：

| build family | 独立重算 | JSON `register_coverage` | REPORT/SUMMARY |
|---|---|---|---|
| default（default+occt） | **60/63**，缺 M23/D02/D03 | 60/63，`union_covered_open=63` | 60/63 |
| analytic | **56/63**，缺 M08/M17/M18/R01/R02/R04/R05 | 56/63 | 56/63 |
| union | **63/63** | 63/63 | 63/63 |

缺 D02/D03/M23 的原因为"只被 `kind:"repo"` 台账用例引用，产品构建无该事实的可观测入口"，语料中 4 条 repo 用例均未加 `also_builds`（独立核验）——不拿 repo 用例充数，与 REPORT §4.5 一致。

**负向对照台账**（独立解析 `negative_controls.json`）：

- 条数/分布：**157 条**（`frozen_v1_baseline` 146 + `fresh_proven_red` 10 + `historical_repo_replay` 1）/ **59 register**；`157 ≥ 63` 满足判据；4 个 gaps（M08/M17/M25/R04）逐条有理由。
- 产物存在性：157 条 `evidence_path` **全部存在（0 缺失）**；157 条声明的 `evidence_sha256` 与实际文件 sha256 **逐条一致（0 mismatch）**。
- verdict 真实性：157 条 `observed_verdict` 全部 ∈ {lie 139, refused 10, unknown 8}，**无一条 pass**；`frozen_v1_baseline` 的 `results[id=…,build=…]` 指针在 `report_baseline.json` 中全部可解析且 verdict 相符。
- 抽查 5 条（含两种 control_kind）：
  1. `S01 / C-SILENT-fillet_too_big`（frozen_v1_baseline）：baseline 中 `lie`，reason "expected a refusal, product returned success"，二进制 sha `b1e4a392…` = pre-fix 0f8e5cc；
  2. `M06 / B-G-drawing-dims`（fresh_proven_red）：`docs/evidence/gate_s/negative_controls/raw/0f8e5cc_B-G-drawing-dims.json` 实测 `verdict=lie`、`binary.sha256=b1e4a392…`（原样记录 `--binary override`）；
  3. `M22 / C-AUDIT-M22-cli-82`（fresh_proven_red）：raw 实测 `lie`；
  4. `S16 / C-AUDIT-S16-fillet-product-no-truncation`（fresh_proven_red）：raw 实测 `lie`（pre-fix 产品缺该能力），对应 post-fix 该用例 PASS；
  5. `D02 / C-AUDIT-D02-errata`（historical_repo_replay）：raw 记录 pre-fix `bd767e2` 树 `pre_fix_verdict=lie`（4 个正文标记 + errata 文件缺失），当前 HEAD `pass`。
- gaps 理由核验：M08 的"冻结 `face_id_stable` 在 pre-fix 恒真"有 `docs/evidence/waves/WP-I1/raw/red_gate_s_face_semantics.json` 支撑（before==after==[1..21]，`moved_semantic_face_ids=[10,11,14,15,16,17,19,21]`）；M17/M25 为契约/范围决议（与 `register.json` 的 `coverage=partial/none`、`plan_task` 一致）；R04 的 raw 显示 pre-fix `verdict=pass`（growth=0，探针看不到泄漏路径）——四条理由均成立且已披露，不冒充已覆盖。
- 观察（非阻塞）：S16-truncate 的 fresh 负向对照 `observed_verdict=unknown`（pre-fix 产品缺失 degraded 标志时 fail-closed），台账规则允许 lie/refused/unknown，故合规；但作为"红证据"弱于 lie。
- `post_fix_verification` 7 条（5 个 WP-SLIE S-lie + S16 产品/解析 + M12）与最终报告 `results` 的 verdict **逐条一致**（独立比对 mismatch=0），`all_pass=true`。

### 3.5 冻结纪律

- **FREEZE_v4 §10（FINAL 回填）**：记录 `tested_source_commit=a881a35`、`final_master_head=00ee897`、`git diff a881a35..00ee897 -- crates apps 为空`、两 canonical 二进制 sha256 + `stable_during_run=true`、语料 sha `4394d110…`/181 条/117 also_builds、产品默认 S-lie=0、解析残余 2、覆盖 60/56/63、负向对照 157/59、四桶与 ratios。**最终 corpus 身份、断言类型（36 类未增减）、二进制、源码 commit 均已记录**，且与 `report_final.json`/`report_final_provenance.json` 一致。
- **与 v3 的关系**：§1 声明 v3 为前序冻结（tag `gate-s/baseline-v3`），§2 逐条列出 v3→v4 的 7 项仪器增补与记录索引，§3 列语料构成（A 66 + B 28 + C 74 + WP0.3 2 + WP-K5 10 + WP-X1 新增 1 = 181）。关系清楚。
- **provenance**：`report_final_provenance.json` 记录报告路径 + sha256 `e011ee1c…`（与实际文件实测一致）、`tested_source_commit`、`final_master_head`、`product_code_diff_tested_vs_final=empty`、两构建 sha、`case_corpus_sha`、`hard_gate_passed`。满足"记录报告 sha256"要求。
- **不一致（【必修】）**：
  - **F1**：FREEZE_v4 **§3** 写语料 SHA-256 `3f20c7e9a110832d…`（并称"全值见 run.py 报告字段 case_corpus_sha"），但最终报告/§10/provenance 的 `case_corpus_sha` 是 `4394d11084012b33…`。`3f20c7e9…` 是 D-046 语料修正前的旧值（见提交 `c280abd`/`5a57692` 时代的 FREEZE 草稿），D-046（`b73684b`）刷新语料后 §3 未更新，§10 回填时只写了正确值。这是冻结声明内部的自相矛盾，须改 §3 或明确标注"§3 为 D-046 前草稿值"。
  - **F2**：FREEZE_v4 **§5** 写 `C-AUDIT-R04-handle-growth max_growth 5 → 0（收紧）`，`WP-X1b` record 的 `violations_checked` 也写 "5->0"；但实际语料值为 **2**（`tools/gate_s/cases/c_honesty.json`，oracle 文本与 REPORT §3.5/gaps 均写 5→2；git 历史：`c280abd` 曾 5→0，`5a57692` 因实测 OS 句柄噪声改回 5→2）。须改 Frozen 文本为 5→2（仍属收紧）。
  - 另：`gate-s/baseline-v4` tag **尚未创建**（FREEZE_v4 §8 写明"由 Lead 在合并后打"，当前仅有 baseline-v2/v3）→ 【建议】F4。

### 3.6 其它核对

- REPORT 五段齐全（§0–§5），§3.6/§3.7 的 LIE 明细与 JSON 的 id/失败断言集合逐条一致（脚本比对 mismatch=0）；§4.2 如实说明"D-034 历史 0 是 v3 只覆盖 7/63 的产物，不是把旧 0 当现状"；§4.4 build-semantics 四条与 S16 说明带证据；§4.6 交代 prelim/安静窗口/句柄噪声边界；§4.7 列出 5 条 WP-SLIE 修复的 lie→pass 路径。
- 报告生成链：`gen_report.py` 从 `report_final.json` 聚合生成 REPORT/SUMMARY（四个数由 JSON 计算，非手写）；`FINAL_CHECKLIST.md` 的 24 项回填清单全部打勾，与实测一致（除 F1 所指 §3 哈希）。
- `coverage.json`：静态引用 open 63/63、`cases_total=181`、`per_build_static_coverage` 与最终执行覆盖一致。
- **建议（F3）**：REPORT §3.5 的 gaps 说明被 `gen_report.py` 的 `[:220]` 截断——M08 行断在 `moved_semantic_face_ids=[10,1`、R04 行断在 `**该`，无省略号；完整理由在 `negative_controls.json`，但五段报告应完整呈现，建议去掉截断重新生成。
- **建议（F5）**：`report_final.json.cases_total=303` 实际是 **results 数**（语料 181 条经 `also_builds`/`both` 展开），provenance 的 `case_total` 同；建议改名为 `results_total` 或补 `cases_in_corpus=181` 字段，避免 X2 误读。
- **观察**：REPORT §0 "M 类能力拒绝（不计 resolved） 8" 实为 `verdict=unknown` 的 8 条 M 类能力拒绝（`refused_m_class` 字段），4 桶计数里它们在 unknown 桶；口径自洽，但措辞易被误读为 refused 桶，建议注明。
- **观察**：`report_final.json` 的 `repo_dirty=true`（`repo_head_at_run=760ab6c`、`product_sources_dirty_at_start=false`）；原因是最终 run 的命令把 stdout 重定向到当时未跟踪的 `raw/report_final.log`（同一提交 `129163e` 后补入库），另有未跟踪 raw 日志。产品源码未脏（`product_sources_dirty_at_start=false` + run 快照二进制 sha 与报告一致），不影响测量；REPORT §3.1 可加一句解释，避免读者把 `repo_dirty=true` 误解为"被测源码脏"。

---

## 4. 实测复跑（本审）

| # | 检查 | 命令/方式 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | 文档数字门 | `python tools/docs_gate/check.py`（只读） | `RESULT: PASS`；数字块 8/8、repo_check 5/5、D02 勘误 7/7、块外数字 2/2 干净；exit 0 | **PASS** |
| 2 | register 覆盖自检 | `python tools/gate_s/coverage.py --json <临时路径>`（输出重定向到临时文件，未改证据） | 72 行/63 open；covered 63/63=100%；exit 0 | **PASS** |
| 3 | 语料自测 | `python tools/gate_s/selftest_select.py` | `schema/expansion: OK`、`select_cases: OK`、`corpus: OK (181 cases, 117 with also_builds, sha256=4394d110…)`、`ALL OK`；exit 0 | **PASS** |
| 4 | 语料 sha 独立重算 | 按 `run.py:case_corpus_sha` 规则（排序文件名 + `\0` + 内容 + `\0`）python 重算 | `4394d11084012b33818e43a8fa073a5ae499dc0a0b7b958ed8e24aca497105eb` = 报告值 | **PASS** |
| 5 | 二进制 sha 复核 | `certutil -hashfile`（canonical 路径 + run 快照路径） | default `c537a03f…c3ace`、analytic `46c83bf1…c387d9`；run 快照三文件 sha 与报告一致（canonical default 在 W7 修后已被重建为 `6dadeebd…`，见 §3.1 注） | **PASS（以快照/报告记录为准）** |
| 6 | 源码等价性 | `git diff a881a35..00ee897 -- crates apps`；`git log -1 00ee897 -- crates apps`；分支提交 product-file 计数 | 0 行；最后产品 commit = `a881a35`；分支 own 提交产品文件 = 0 | **PASS** |
| 7 | Gate-S 轻量复跑（产品默认 S-lie 正向复核） | `python tools/gate_s/run.py --fast --builds default --ids C-SILENT-huge_dim,C-SILENT-tiny_dim,C-SILENT-comments_only,C-SILENT-unused_solid_dropped,C-AUDIT-S11-two-let --binary-default target/gate_s_bin/run_20261207-214147/aether-app-default.exe --no-coverage --json G:/newcad/target/tmp/x1review/fast_5ids_report2.json`（**用最终报告的 run 快照二进制，sha `c537a03f…`**，不碰 canonical） | `total=5 pass=5 refused=0 LIE=0 unknown=0`；**S-class LIE=0**；`hard_gate.passed=true`；`pass_required_rejection=3`；**PY_EXIT=0**；1.8 s | **PASS** |

**未做/限制**：

- 未重跑 `--full`（2400 s 预算 + 不得与 W7 并发；报告已有 `stable_during_run=true` + run 快照 sha 与报告一致 + 本审 5 条 S-lie 定向复跑 PASS，静态与轻量证据足够支撑判据）。
- 报告 run 的进程 exit code 只能从 `hard_gate.passed=true` 与 raw 日志尾部间接确认（raw/report_final.log 记录了四桶/覆盖/S-lie 行与 "wrote report_final.json"），未直接捕获 exit code；`FINAL_CHECKLIST` 记录 exit 0。
- 未独立复算 `report_baseline.json` 的 146 条 pre-fix 结果（只验证了指针可解析 + verdict 相符 + 文件 sha 与台账一致）。
- 轻量复跑使用的是**最终报告的 run 快照二进制**（`c537a03f…`），不是当前 canonical 路径——复跑时主树正被 Lead 的 W7 post-gate 修占用（`crates/aether-kernel-occt/src/gear.rs`、`crates/aes…` 未提交改动，随后并入 `c6e9dbf`），故复跑 JSON 的 `product_sources_dirty_at_start=true`，其 `tested_source_commit` 字段无溯源意义；**复跑的有效性锚点是二进制 sha `c537a03f…` = 最终报告记录值**。
- 本次审查期间主树正在跑 Lead 的 W7 最终门禁；W7 已结束，结果为 `ALL_GATES=0`：`FMT/CLIPPY_DEFAULT_OCCT/DOCS_GATE/TEST_DEFAULT_OCCT/TEST_ANALYTIC/TEST_OCCT_CRATES` 全 0，唯一红项 `CLIPPY_ANALYTIC=101`（`aether-kernel-occt/src/gear.rs` 在无 occt feature 下 3 个 `*_parameters` 函数 unused）。该红项属 W7/Lead 范围，**不是 WP-X1 合并对象的问题**；Lead 已提交 `c6e9dbf`（post-gate clippy hygiene，compile-only `allow(dead_code)` + 测试计数）并合入 master `06efd78`，W7 需在修复后复跑。本审只如实记录，不据此改 WP-X1 结论。

---

## 5. 问题清单

### 审查后跟进（post-review，2026-12-07 22:37，commit `ed5527c`）

- **F1 已修**：FREEZE_v4 §3 语料哈希改为 `4394d110…`，并注明旧草稿值 `3f20c7e9…` 作废、以 §10/最终报告为准。核对 diff：一致。
- **F2 已修**：FREEZE_v4 §5 与 `WP-X1b` record 的 R04 均改为 `5 → 2`。核对 diff：一致。
- **F3 部分处理**：`gen_report.py` 的 gaps 截断 220→400（M08 338 / R04 281 字符可完整容纳）；但 `REPORT.md` 尚未用新生成器重生成，当前版本仍是被截断的旧文本——建议 Lead 在最终打包前执行 `gen_report.py` 重生成 REPORT（仅文档，不改数字）。
- **F4 未处理**：`gate-s/baseline-v4` tag 仍未创建（Lead 动作）。
- **F5 未处理**（建议级）：`cases_total` 语义与 M 类措辞。

> 结论不变：**F1/F2 两处【必修】已在审查后修复，阻塞项清零**；WP-X1 可在 F3 重生成（可选）后签字。

### 【必修】（文档勘误；审查后已由 `ed5527c` 修复，见上）

- **F1｜FREEZE_v4 §3 语料哈希陈旧**：`docs/evidence/gate_s/FREEZE_v4.md:46` 写 `3f20c7e9a110832d…`，而最终 corpus/report/§10 为 `4394d11084012b33…`。§3 是 v4 语料构成声明，其哈希与最终报告矛盾，会误导 X2 认为最终报告未跑在冻结语料上。修法：改为 `4394d110…`，或明确标注该行为 D-046 前草稿值并指向 §10。**（已修：`ed5527c`）**
- **F2｜R04 阈值记录不一致**：FREEZE_v4 §5（`:70`）与 `case_change_records/WP-X1b-s16-and-strengthenings.json` 的 `violations_checked` 写 "max_growth 5→0"，实际语料/REPORT/gaps 为 **5→2**（git 历史：`c280abd` 曾 5→0，`5a57692` 因 OS 句柄噪声实测改回 5→2）。修法：两处文字改成 5→2（不改变"收紧"定性，也不影响负向对照结论）。**（已修：`ed5527c`）**

### 【建议】

- **F3｜REPORT §3.5 gaps 文本截断**：`gen_report.py:243` 的 `[:220]` 把 M08/R04 理由截断在句中（无省略号）。建议去掉截断或生成后人工补全，再重生成 REPORT（证据本身完整）。
- **F4｜`gate-s/baseline-v4` tag 未打**：FREEZE_v4 §8 约定由 Lead 合并后打 tag；当前仓库只有 baseline-v2/v3。建议 Lead 按 §8 命令补打，并复核 `git rev-parse gate-s/baseline-v4:tools/gate_s == HEAD:tools/gate_s`（`FREEZE §8` 的复核式）。
- **F5｜`cases_total` 语义**：`report_final.json`/provenance 的 `cases_total=303` 是 results 数（语料 181 条经展开）；建议改名或补 `cases_in_corpus`，避免 X2 把 303 当语料条数。另 REPORT §0 "M 类能力拒绝（不计 resolved） 8" 建议注明是 `verdict=unknown` 的 `refused_m_class`。

### 观察（非阻塞，不需动作）

- S16-truncate 的 fresh 负向对照 verdict=`unknown`（非 lie）：按台账规则合规，但红证据强度弱于 lie；S16 的产品侧负向对照（`C-AUDIT-S16-fillet-product-no-truncation` = lie）是有效红证据。
- per-register 负向对照为 59/63（4 gaps 已披露）；计划判据是"台账条目数 ≥ 覆盖条数"（157 ≥ 63），满足；若未来要求"每 register ≥1 条"，4 gaps 需由 WP-I1 新断言/契约决议补。
- `A-S9/A-S10` 的期望值改动属 D-046 授权的"被 bug 冻结的期望"修正（容差不变、改前后均 PASS），已在 record 中如实记录，不构成放宽。
- `C-AUDIT-A09-decompile` 断言数 2→1 是 WP-X1 之前的 record 0009 变更（`volume_expect` 改为 `mcp_supported:true`，Lead 2026-12-06 批准），非本包改动。
- **观察**：FREEZE_v4 §5 "其余用例的断言/期望值/容差一字未改"的比较基线宜写明为 WP-X1 分支 base `8609d58`；若读者拿 tag `gate-s/baseline-v3` 逐文件对比，还会看到 5 条更早的授权变更（A-S4/A-S4b ×2、A09），它们由 `0008`/`0009` record 覆盖（v3 后、WP-X1 前的 post-freeze record batch，tag 未重指）。补一句基线说明可消除歧义。
- **观察**：REPORT §4.1 的 `fixed_ratio_strict` 定义（排除 required-rejection PASS）与 `pass_required_rejection_count=65` 独立核对一致（65 条 PASS 带该 flag）；`resolved_ratio` 公式中 M 类拒绝不进 refused 桶（8 条在 unknown），(227+24)/303 自洽。

---

## 6. 结论

**WP-X1 满足计划的完成判据，测量可信、叙述与 JSON 一致、反作弊红线未破。** 审查提出的 F1/F2 两处文档不一致已由 Lead 在审查后修复（`ed5527c`，见 §5），阻塞项清零；建议仅剩 F3（用新生成器重生成 REPORT）/F4（补 tag）/F5（命名），均不阻塞签字。

- 硬门（D-034）：产品默认构建 **S 类 LIE = 0 → PASS**；解析残余 2 条（`B-C-fillet-default`、`C-LEAD-1-fillet-default-step`）逐条披露、映射 WP-S2，未声称清零。
- 数字：303 results（pass 227 / refused 24 / LIE 34 / unknown 18）；产品默认 family 176（138/15/15/8）；解析 127（89/9/19/10）；fixed 0.749175（strict 0.534653）、resolved 0.828383；覆盖 60/63 / 56/63 / 63/63。
- 负向对照：157 条 / 59 register（146/10/1），证据文件与 sha256 全部核验通过；4 gaps 理由成立并披露。
- 轻量复跑：用最终报告的 run 快照二进制（sha `c537a03f…`）跑 5 条产品默认 S 类用例 → **5/5 PASS、S-class LIE=0、exit 0**，独立复现硬门结论。
- 反作弊：0 删除、0 放宽、0 无记录改动；唯一 S 类改判（S16）有独立证据；5 条 S-lie 归零由 WP-SLIE 产品修复 + 本包未碰产品代码共同保证。
- 冻结：`tested_source_commit=a881a35` 与 `final_master_head=00ee897` 的产品等价性经 git 独立验证成立；provenance 记录报告 sha256；需修正 FREEZE_v4 两处陈旧文本（F1/F2）。

*附：本审未修改任何产品代码/测试/语料/其它证据；本文件是本次审查写入仓库跟踪内容的部分（另在 `target/` 下产生过临时构建/复跑产物，未进入证据目录；一次误写到仓库根的临时 `record_also_ids.json` 已即删，未提交）。*
