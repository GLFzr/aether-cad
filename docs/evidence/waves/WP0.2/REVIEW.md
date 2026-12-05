# WP0.2（Gate-S 验收仪器）独立审查 — rev-02

> 审查对象：`tools/gate_s/`、`docs/evidence/gate_s/`、`docs/evidence/waves/WP0.2/REPORT.md`
> 审查人：rev-02（无项目历史记忆，不接受作者转述）
> 审查快照：**HEAD = `5a64300`（2026-12-06 01:28 前后）**，工作树 clean。WP0.2 内容在审计期间前移了两次：
> `bd767e2`（初版）→ `b29d38f`（"gate-s late case fixes"）→ `5a64300`（final baseline/full，审计时最终态）。
> 本文判定按 **5a64300**；初版/中间态问题保留在 §4 并注明状态。
> 方法：只读代码 + git 考古 + 两轮 3 条 S 类子集实跑 + proven_red 冷编实跑。**未改代码/用例/测试、未提交**；
> 临时产物只在 `target/review_tmp/`（git 忽略）。仓库内只新增本 REVIEW.md。

---

## ① 判定

**有条件可信（2 个阻塞条件；条件 1 若 Lead 不追认，则按 `NEXT_ROUND_PLAN_V3 §5.2-2` 视为作弊，判定降为不可信）。**

仪器主体是可信的：runner 只走产品入口（HTTP/MCP/CLI），判定结构整体 fail-closed，baseline/full 最终都用
`0f8e5cc` 冻结二进制重跑并记录 `stable_during_run`；我复跑了 3 条已知 S 类，baseline 冻结二进制 **3/3 LIE**，
修复后构建 **3/3 不再 LIE**（S1 PASS、S2 REFUSED、S3 REFUSED——其中 S3 本应 PASS，见阻塞 2）。所以仪器能
"把惨变和修好分开报"，这一点成立。

阻塞条件：

1. **冻结后被删 3 条 LIE 用例，无 `case_change_record`，且 REPORT 改写了基线历史。**
   `bd767e2` 冻结语料 = 168 条 / fast 141 结果 / `lie=81`；`b29d38f` 起语料 = 165 条 / 138 结果 / `lie=78`。
   少的正是 3 条 fast 审计探针（`C-AUDIT-M06-drawing-fast`、`C-AUDIT-M09-pmi-fast`、`C-AUDIT-D04-partname-fast`，
   在 bd767e2 baseline 中均为 LIE：`drawing_dim_count 0>=1`、`step_contains GEOMETRIC_TOLERANCE 0>=1`、
   `step_contains "GBX-45-HOUSING"=false`）。删除后 fast 覆盖从 62/63 掉到 59/63（M06/M09/D04 变 full-only）。
   `REPORT.md:77` 却写"首次冻结（00:39）记录为 `lie=78/unknown=8`、差异仅 D02 一条"——**首次冻结实际是
   `lie=81/unknown=8`**，78 是删掉 3 条 LIE 后的重跑值；`git tag` 为空（规格要求的 `gate-s/baseline` 冻结 tag 未打），
   全仓无 `case_change_record` 文件。V3 §5.2-2 明文："不改 Gate-S 基线；确需改断言 → 写 case_change_record，
   **否则视为作弊**"。必须：补 `case_change_record`（原用例/删除依据/谁批）并更正 REPORT §2 的基线历史；
   或恢复这 3 条。若删除确有依据（这 3 条把 M 类"能力缺失"当 LIE 判了，见 §4-5），也必须记录并同步 full 的
   B-G-drawing-dims / B-G-housing-pmi / B-J-partname（它们仍是同一断言）。

2. **`status_on_failure` / `http` 的 `"4xx|5xx"` 规格解析缺失，断言 #11 永远失败，S3 被误判。**
   `model.py:394-411` 的 `status_matches()` 只认 `"4xx"`/`"5xx"`/`"2xx"`/`"non-2xx"` 或精确整数，不拆 `|`。
   37 条 `status_on_failure` 用例 + S3 的 `http`（共 38 处）都用 `"4xx|5xx"`；实测 `status_on_failure` 在
   baseline 0/36、full 0/37、W1 0/36 通过。后果：S3 修复后返回 409+reason+0 stale，本应 **PASS**，
   被 `explicit_refusal()` 兜成 **REFUSED**（我实测：S3 REFUSED，失败断言仅 `http`）；`fixed_ratio` 少 1，
   `refused` 多 1。必须修 parser 并重跑 baseline/full（计数会变）。

非阻塞但应在下一波前处理：M 类 refused 计入 resolved（V3 §5.2-4 不允许）、must_fail 分支忽略辅助断言、
弱断言（inertia/min_distance 只验"存在"）、share-target/runner 溯源残留、门禁脚本未把 Gate-S 纳入硬门。

---

## ② 5 条 register 覆盖抽查（是否"真的在验"，不是只粘 id）

`coverage.json`：63/63 open 有引用、`cases_without_register_ids=[]`、`assertion_types_missing=[]`，属实。
但 `coverage.py:35-46` 只统计"用例的 register_ids 里出现该 id"，**不看 mode、不看 verdict、不看断言是否语义相关**，
所以 63/63 只是"引用覆盖"。逐条抽查（fast 证据取 `docs/evidence/waves/W1/gate_s.json`；M20 的 full-only 断言取 `report_full.json`）：

| register | 代表用例（mode） | 实际断言 | 是否真验 | 实跑证据 |
|---|---|---|---|---|
| **S02**（空/不相交布尔→200+空件，仍导出 1,801 B STEP） | `C-AUDIT-S02-empty-export`（fast）+ 8 条 `C-SILENT-*`（must_fail） | `empty_result_not_exportable`；`status_on_failure`/`error_text`/`no_stale_state` | **真验** | W1: LIE，观测 `{"volume":0.0,"export_http":200,"export_bytes":1801}`——与 register 的"1,801 B"精确对上 |
| **S06**（面片化无告知、阈值不可预测） | `A-S1c-default/occt`（fast）、`A-S16f/g/h`、`B-C-fillet-*` | `representation:"honest"`（FACETED 必须 `degraded:true`） | **真验** | W1: A-S1c-default LIE，观测 `{"kind":"FACETED","degraded":null}`；B-C-fillet 同时红 volume+representation |
| **S16**（`touched_edges.truncate(12)` 静默丢边） | `C-AUDIT-S16-fillet-truncate`（fast，box+2 孔 `fillet(edges(convex),2mm)`） | `degraded:true` | **真验** | W1: LIE，`degraded:null`，说明 >12 凸边被静默截断且无标记 |
| **A02**（凸性标签 6/12 错 → edges(convex)+DFM 假阳性） | `C-AUDIT-E3-box-hole-exact`、`C-AUDIT-E45-dfm-false-positive`（fast） | `edge_count convex_edges==12`、精确体积、`violation_count==0` | **真验** | W1: 两条均 LIE；E3 观测 `10`（应 12），E45 观测 `1.0`（应 0） |
| **M20**（性能/规模） | fast 档只有 `A-S16a/S16e`（default/occt）；full 档 `C-AUDIT-M20-performance` | A 行只有 `http/error_empty/watertight/volume_expect`，**无 elapsed_lt_s**；真性能断言只有 full-only 的 `elapsed_lt_s<=2.0` | **fast 名义（id 粘附），full 真验** | full: `C-AUDIT-M20-performance` LIE，`elapsed_lt_s` 观测 **28.693 s** > 2 s |

额外：同类"id 粘附"还有 M21——10 条 A 广度行只是挂 M21，真验证是 `C-AUDIT-M21-nist`（`repo_check exists`，
`absent_is_unknown` → UNKNOWN）；`gen_cases.py:66-72` 的注释自认"so that every case carries provenance"。
`REPORT.md:43/111` 把 M20 的 fast 覆盖说成"A-S16a/S16e 引用"，属于诚实披露，但**不等于 fast 档真的验了性能**。
fast 档可执行覆盖我独立复算 = **59/63**（M06/M09/M22/D04 只在 full 档），与 REPORT 一致；full 档 63/63 是静态可验证的。

断言类型：35 类全部实现（`model.py:1059` 集合断言），`assertion_types_missing=[]`，full 档 35/35 被执行。
fast 档"少 5 类"（`export_bytes_gt/elapsed_lt_s/interference_volume/step_contains/cli_ok`）各自的唯一用例都是
`mode:"full"`，**不是没实现、也不是没写用例**——合理；但 `step_contains` 的 fast 覆盖是删除 M09 之后才丢的（见阻塞 1）。

---

## ③ 防作弊 6 条逐条判定

| # | 规格要求 | 判定 | 证据/说明 |
|---|---|---|---|
| 1 | 冻结：语料+断言+容差动工前 `git tag gate-s/baseline`；改动写 `case_change_record` | **不通过** | `git tag` 为空；3 条 LIE 用例在冻结后删除（`git diff bd767e2..HEAD -- tools/gate_s/cases/c_honesty.json` = −86 行，`gen_cases.py` = −24 行）；无 record；REPORT 未披露删除（阻塞 1） |
| 2 | 每条 S 类先用修复前 commit proven-red（exit code+摘要） | **通过（有保留）** | 我实跑 `proven_red.py --commit 0f8e5cc --case S1-export-igs-empty`：detached worktree 冷编 **268.5 s**，工具 exit **1=RED**，摘要 `[LIE] ... export:igs http=200 bytes=0`，worktree 自动清理、主树无改动；与仓库落盘证据的 verdict/摘要一致（落盘记录的是 23:47 的 `d2dab72…`，我冷编得到 `86e438d6…`，行为一致）。保留点：`commit==HEAD && product sources clean` 快捷路径直接信任 `target/debug`，不校验 feature/构建来源（见 §4-9） |
| 3 | 只走产品入口（HTTP/MCP/CLI），禁止内核 API | **通过** | `grep -rn 'aether_kernel\|crate::\|from aether' tools/gate_s/*.py` 无命中；`driver.py` 只有 socket/urllib/subprocess，server 只启 `aether-app --serve`，CLI 只跑同一 binary；`repo` 类只读仓库文档（D 类声明行为） |
| 4 | 可追溯：HEAD+二进制 sha256+OCCT 版本+时长 | **通过（最终态）/ 初版不通过** | 最终 baseline/full：`tested_source_commit=0f8e5cc`、`repo_head_at_run` 分列、`binaries{sha256,source_path,snapshot_path,sha256_after_run,stable_during_run=true}`、`elapsed_secs/budget_ok`。初版 full 曾在跑中途被并行 WP 重建共享 `target/debug`（记录 sha `d2dab72` 却是 post-fix 行为：S1 501 判 pass），该问题已由 `run.py` 快照二进制（`run.py:127-137,250-259`）修复并在 `5a64300` 用冻结二进制重跑 full 解决 |
| 5 | 容差在 baseline，不许为变绿放宽 | **部分不通过** | 容差本身未改（用例 diff 只有删除）；但 fast 档删掉 3 条 LIE 用例等价于"fast 口径放宽"（lie 81→78、覆盖 62→59），无 record——按规格 §4.1 与 V3 §5.2-2 处理（阻塞 1） |
| 6 | 两构建都跑，任一构建 LIE 都算 LIE | **通过** | 最终 baseline/full 均含 default(`b1e4a392…`)+occt(`1644606…`) 两二进制且 `stable_during_run=true`；用例按 build 分派（A 语料每场景 default/occt 各一条）。S1/S2/S3 本身只挂 default 构建，属用例设计而非漏跑 |

补充硬门：规格 §3 的"lie==0 on S-class"目前**没有机器执行**——`run.py:334` 无论结果恒 `return 0`；
`gates.sh` 的 `ALL_GATES` 在 Gate-S 块之前算完、不包含 Gate-S（`gates.sh:55-56,81`）；`GATE_S_LIES` 解析键
`lie_cases/lies` 与报告里的 `lie_details` 不匹配（`gates.sh:73`），所以 W1 的 `GATE_S_LIES=` 是空的。
`W1/gates.summary` 还显示 `TEST_OCCT=101`、`TESTNAME_MISSING_OCCT=188`、`ALL_GATES=0`（b29d38f 提交信息
"260 default + 194 occt tests, 0 name loss"与已提交的 gate 证据不符——不是本 WP 的写范围，但说明 Gate-S 尚未
在"绿色门禁"下被验证过一次）。

---

## ④ 问题清单（按严重度；文件:行号）

**阻塞（必须先处理）**

1. **[严重/诚实性] 冻结后删除 3 条 LIE 用例且 REPORT 改写了基线历史。**
   证据：`bd767e2` 树 `report_baseline.json` = 168 用例/141 结果/`lie=81`；现树 = 165/138/`lie=78`；
   `git diff bd767e2..HEAD -- tools/gate_s/cases/c_honesty.json`（−86 行）与 `gen_cases.py`（−24 行）只删不加；
   `docs/evidence/waves/WP0.2/REPORT.md:77` 把首次冻结写成 `lie=78`；全仓无 `case_change_record`；`git tag` 空。
   影响：`lie_count` 指标（Lead 台账按"不高于上一波"比较）被削 3；fast 覆盖 62/63→59/63。
2. **[严重/功能] `status_matches()` 不支持 `"4xx|5xx"`。** `tools/gate_s/model.py:394-411`；
   37 条 `status_on_failure` 用例 + S3 的 `http`（共 38 处）使用该规格；所有报告 `status_on_failure` 通过数 = 0；
   S3 修复后 RESULTS 为 REFUSED（应 PASS）。修复后 baseline/full 的 pass/refused 会变，需重跑并更新 REPORT。

**高**

3. **[判定 fail-open] must_fail 分支忽略其它失败断言。** `model.py:1099-1119`：只要失败步是 4xx+error_text 就
   `refused`，不再看 `no_stale_state` 等断言。若"拒绝得很诚实但旧快照仍在"，会被记 REFUSED 而不是 LIE。
4. **[判定 fail-open] `explicit_refusal()` 把任意 5xx（无 body 也算）判 refused，且对"期望成功"的 positive 用例
   也生效。** `model.py:1066-1081`。W1 中 `C-AUDIT-R01-occt-bracket`（期望 200，实测 422）即被兜成 REFUSED；
   `B-F-min-distance`/`B-G-import`/`C-AUDIT-A08-step-import` 等 **M 类**用例以 REFUSED 计入 `resolved_ratio`
   （V3 §5.2-4：M 类缺失必须真实现能力，不许用拒绝消解）。
5. **[空/弱断言]** `check_inertia`（`model.py:746-757`）任何含 "inertia" 的键即 True——我实测
   `{"inertia": null}` 也 PASS；`check_min_distance`（`model.py:788-800`）找到数字即 True，**完全忽略 `expect`**
   （B-F-min-distance 的 0.0 是装饰）；`check_audit_issue_count`（`model.py:855-869`）无 min/max 时空转 True；
   `judge` 对 `expect` 里不认识/拼错的 key 静默忽略（`model.py:1090-1097`），`load_cases`（`model.py:1137-1154`）
   不校验"每条必须至少一个可执行断言"——当前 165 条都合规，但没有防呆。
6. **[口径开关]** `absent_is_unknown` 是 case 自带开关（`model.py:1122-1125`，3 条：M21/M23/D02），可把失败降为
   UNKNOWN；当前 3 条语义合理，但没有防滥用约束。
7. **[硬门未机器化]** `run.py:334` 恒 0；`tools/lead_gate/gates.sh:55-56,81` 的 `ALL_GATES` 不含 Gate-S；
   `gates.sh:73` 的 lies 解析键与报告不匹配；`W1/gates.summary` 证明 gate 链本身是红的（TEST_OCCT=101）。

**中**

8. **[覆盖率语义]** `coverage.py:35-46` 只统计引用，不看 mode/verdict；M20/M21 的 fast 覆盖是 id 粘附
   （见 §2）。63/63 作为"引用覆盖"成立，作为"fast 档每条真被验"不成立（实测 59/63）。
9. **[溯源残留]** `run.py:275` 的 `tested_source_commit` 缺省值在**跑完时**取 `git_head(REPO)`，运行中 HEAD 前移
   会错标；`gates.sh` 从工作树构建但不传 `--tested-source-commit`（若工作树脏，二进制≠HEAD 源码）。
   共享 `target/` 仍会被并行 WP 覆盖（01:02 实测；当前 `target/debug/aether-app.exe` 是 01:11 的 **27 MB
   occt-feature 构建**，不是 default 构建）；`proven_red` 的快捷路径会直接把它当 default 用。
10. **[REPORT 归因]** `REPORT.md:114` 说最终 baseline 的 `repo_dirty=true` 是因为"tools/gate_s 等未跟踪"——实际
    01:12 时 `tools/gate_s` 已入仓，dirty 来自 `crates/` rustfmt 等 tracked 修改 + 未跟踪 W1；不影响冻结二进制
    测量，但归因不准确。
11. **[冻结 tag]** 规格要求 `git tag gate-s/baseline`；仓库 0 个 tag（`git tag -l` 为空）。

**低**

12. `gen_cases.py:15` docstring 仍写 "Corpus-C (51 cases)"（实际 71）；`bd767e2` 提交信息写 "164 cases / lie_count=78
    of 138"，与提交内实际 168/141/81 不符——历史口径不一致。
13. `proven_red.py` 写盘的 `info` 缺 `finished_at`（代码里该字段只加在 `record` 上）；快捷路径不校验 feature/来源。

---

## ⑤ 未验证处（明确列"未验证"，不猜）

- **未亲自跑 full**：只跑了两轮 3 条 S 类 fast 子集（见下）；full 的 736.9 s / 93 lie 采用仓库 `report_full.json`
  （已核对 `tested_source_commit=0f8e5cc`、`stable_during_run=true`、S1/S2/S3 均为 LIE），未独立复跑 165 条。
- **occt 构建下的 3 条 S 类未单独实跑**（这 3 条的 case build 就是 `default`）；full 里 occt 侧的 S 类结果只做了
  JSON 核对。
- **proven_red 的 `commit==HEAD` 快捷路径未验证**（当前 `target/debug` 被并行构建污染成 occt-feature 构建，跑也无意义）；
  只验证了"非 HEAD commit → detached worktree 冷编"路径。
- **冻结二进制 `b1e4a392…` 与 0f8e5cc 源码的等价性**只能间接判断（crates 最后提交 = `59d44fa`，二进制 17:55 构建；
  我冷编 0f8e5cc 得到 sha `86e438d6…`，不同构建 sha 不同属正常，无法据此证明字节等价；但 3 条 S 类行为与 baseline 记录一致）。
- **W1 gate 的 `TEST_OCCT=101` 根因**（occt 测试跑挂）不在本 WP 范围，未查。
- **63 条 register 只抽查 5 条**（另核了 M06/M09/D04/M21 的引用关系）；其余 coverage 真实性依赖 `coverage.json` 的静态引用。
- **241/188 台账**：`docs/evidence/waves/W0/test_names_default.txt`(241)/`test_names_occt.txt`(188) 未被修改（git diff 无）；
  `W1` 新台账 260/194，default `MISSING=0`；但 `TEST_OCCT=101` 导致 occt 名单为空、`MISSING_OCCT=188`，
  所以"既有测试 0 改动/0 名称丢失"在 occt 侧**不可判定**（不是 WP0.2 的写范围）。
- **独立 oracle**：A 语料用 `matrix.json.expected_master`（闭式/蒙特卡洛/z-slab，见 `expected_volume_notes`），
  B 用 `INDUSTRIAL_CHALLENGE` 闭式量，C 用 register/audit——抽查成立；但 B/C 的负向探针 `oracle` 字段常写"缺陷现状"
  而 `expect` 写"要求"（语义相反，如 B-G-housing-pmi、被删的 M06/M09/D04），这不等于独立期望，是删除争议的根源，
  建议下一版把"要求"与"现状"分字段。

---

## 复跑记录（供 Lead 核对）

1. **冻结 baseline 复现**（0f8e5cc 冻结二进制 `b1e4a392…`）：
   `python tools/gate_s/run.py --fast --ids S1-export-igs-empty,S2-evaluate-failure-200,S3-stale-export-after-failure
   --binary-default target/gate_s_bin/0f8e5cc/aether-app-default.exe --no-coverage`
   → `total=3 pass=0 refused=0 LIE=3`；S1 `channel_available 200/0B`、S2 `200+error+1 stale`、S3 `200 旧件`
   —— 与 `report_baseline.json` 的 3 条 LIE 及失败断言一致。
2. **修复后构建**（b29d38f 树，独立 `CARGO_TARGET_DIR=target/review_tmp/target` 重新构建 default，2m07s，sha
   `1e6f7159…`）同样 3 条 → `pass=1 refused=2 LIE=0`；S1 PASS(501+reason)、S2 REFUSED(422+reason)、
   S3 REFUSED（因阻塞 2 的 `http "4xx|5xx"` 解析 bug，本应 PASS）。
3. **proven_red 冷编**：`python tools/gate_s/proven_red.py --commit 0f8e5cc --case S1-export-igs-empty
   --out target/review_tmp/proven_red_check.json --port 18210` → detached worktree、build 268.5 s、
   工具 exit code **1 (RED)**、摘要 `[LIE] ... channel_available ... export:igs http=200 bytes=0`；
   worktree 已清理，主树 `git status` 无变化。
4. 最终报告溯源：`report_baseline.json` = 138 结果 `{pass49,refused4,lie78,unknown7}`、S lie 48、
   `tested_source_commit=0f8e5cc`、两二进制 `stable_during_run=true`；`report_full.json` = 165 结果
   `{pass61,refused4,lie93,unknown7}`、S lie 48、736.91 s、同源冻结二进制、`stable_during_run=true`、
   `repo_dirty=false`。二者自洽，且 full 已替换掉 01:06 那次混内核的作废采集。
