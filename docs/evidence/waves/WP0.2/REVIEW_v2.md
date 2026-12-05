# WP0.2 Gate-S 仪器返工复审 — rev-02b

> 审查对象：`8fffb25`（`fix(gate-s): rework per rev-02 …`）及其工作树/冻结 tag `gate-s/baseline-v2`；
> 验收清单 = `docs/evidence/waves/WP0.2/REVIEW.md`（rev-02）的 2 阻塞 + 高危 3–7 + 硬门与 tag 额外项。
> 审查人：rev-02b（无项目历史记忆，不接受作者转述）。
> 审查快照：开始时 master HEAD = **`8fffb25`**，`git status` clean；审查期间另一代理并行推进 W2
> （02:31 HEAD→`1db3c0a`；工作树出现 WP0.3 gate_s patch、`0003/0004` 记录、`report_w2_fast.json`），
> 因此**一切测量改用 tag `gate-s/baseline-v2` 冻结件 + 冻结二进制**，与被审 commit 内容一致（见 §⑥）。
> 方法：只读代码 + git 考古 + 4 轮实跑（v1/v2 冻结二进制）+ 负向对照 + 合成单测。
> 红线：未改产品代码/用例/测试，未提交；临时产物只在 `target/review_tmp/`（git 忽略），仓库内只新增本文件。

---

## ① 判定

**有条件可信（1 个阻塞条件 + 3 个记录/口径条件）。**

返工本身的核心声明全部经独立复现成立：3 条被删用例已逐字节恢复；v1 真实 `lie=81` 用冻结二进制双重复现
（v2 仪器 141/49/0/81/11；v1 仪器 141/49/4/81/7），且与 `bd767e2` 首次冻结报告（141/48/4/81/8）只差 D02 一条；
`"4xx|5xx"` 解析已生效（v1 二进制 0/36 → v2 二进制 15/36）；`must_fail` 已组合判定；M 类 refused 不再计入
`resolved_ratio`；弱断言已数值化（非只改文字）；tag 指向真实内容（`tools/gate_s` 子树与 `8fffb25` 完全一致）。
v2 报告 141 条 **逐条 verdict 与我用冻结件重跑一致（0 差异）**，负向对照 3/3 变红。

阻塞条件：

1. **`gates.sh` 硬门仍未机器化（Gate-S 失败仍可被当成功）。** `tools/lead_gate/gates.sh:55` 的 `GATES` 在
   Gate-S 块（`:58-77`）之前算完，`:81` 只汇总 `GATES`，`:83` `exit $((1-GATES))`，**Gate-S 的 `GS` 只在 `:66`
   写进 summary，不参与退出码**；`:73` 的 `GATE_S_LIES` 仍按 `lie_cases/lies` 解析，而 v2 报告键是 `lie_details`
   → 恒为空。`git diff 5a64300 8fffb25 -- tools/lead_gate/` 为空；未合并的 `task/WP-S13` 分支（`6576525`）
   的 gates.sh 同样 `GATES` 不含 Gate-S、解析键仍是 `lie_cases/lies` —— 仓库内不存在 `REWORK.md:359/375`
   声称的“Lead 并行修复（GATE_S_LIE_N/lie_details/GS exit）”。`run.py` 自身已可靠（S 类 LIE>0 → exit 1，我 3 次实跑
   均为 exit 1、1 次全绿为 exit 0），但经 `gates.sh` 的 Gate-S 红/构建失败不会让整条门禁红。

记录/口径条件（不阻塞返工可信度，但需 Lead 处置）：

2. **`must_fail` 干净 4xx→PASS 的口径变更未入 D 记录**：偏离 `GATE_S_SPEC.md:58`（该情形原文定 **REFUSED**）。
   v2 有 **14/67** 条 PASS 属“干净拒绝”，按原义应为 REFUSED：`fixed_ratio` 0.475177 → 0.375886，
   `resolved_ratio` 0.489362 不变（pass+refused 同计）。`REWORK.md:115` 称 Lead 口径，但 `LEAD_DECISIONS.md:56-62`
   （D-013）只写“修断言”，未记录该口径。
3. **`REPORT.md:77-80` 基线历史仍是错的**（把首次冻结写成 `lie=78`），未按 REVIEW §①-1 就地加 errata 指针；
   正确数只在 `REWORK.md`/`FREEZE.md`/`LEAD_LEDGER.md`/`case_change_records/0001` 里。
4. **v2 是 W1 基线、不是结算数**：测量源码 `78b17e3`，之后 master 已合入 WP-S6（`615782c`）、WP0.3（`85dd769`）、
   WP-S2（`1db3c0a`），且审查时 W2 fast 已并行产出（未跟踪 `report_w2_fast.json`：143 条/S 类 LIE 20）。W2 必须
   重建重测（正常流程，不据此判返工不可信）。

---

## ② 上一轮 2 阻塞 + 高危逐条结论

| REVIEW rev-02 条目 | 复审判定 | 独立证据（我自己跑的，不引用作者输出） |
|---|---|---|
| **①-1/④-1 阻塞：冻结后删 3 条 LIE 用例、无 record、改基线历史** | **已修（历史文档残留见 §⑤-3）** | ①语料：`git diff bd767e2 8fffb25 -- tools/gate_s/cases/` 为空；`c_honesty.json` blob = `0a82b2af…` = `bd767e2` 版本，74 条逐字节一致；3 条被删用例在。②arithmetic：`bd767e2` 首次冻结报告 = 141/48/4/**81**/8；现 v1 文件 = 138/49/4/**78**/7；差 = +3 lie、+1 pass（D02）、−1 unknown，精确对上（我复算了两个报告的 counts）。③两个 `case_change_record`（0001 恢复、0002 仪器）在，tag 内与 `8fffb25` 同 blob；`FREEZE.md` 存在且容差表与实际语料 census 逐项一致（7×1e-9/51×1e-6/2×1e-5/7×1e-4/3×1e-3/1×5e-3/2×1e-2）。④tag：`gate-s/baseline-v2`=65bda45，轻量 tag，`tools/gate_s` 子树 `b77ce9ff` = `8fffb25:tools/gate_s`，无 `__pycache__`。⑤v1 真实 lie=81 双重复现见 §③。 |
| **①-2/④-2 阻塞：`"4xx|5xx"` 解析缺失** | **已修** | `model.py:394-430` 先按 `|` 拆选言再递归（bool spec 不再当 1）；单测：`-422/"4xx|5xx"→True`、`200→False`、`500→True`、`409→True`、`"4xx" as bool→False`。端到端：v1 冻结二进制 `status_on_failure` **0/36**（实测），v2 冻结二进制 **15/36**（实测，21 条失败全是产品仍 200/无失败步的 S/A 用例）；v2 full 报告 16/37 与文件一致。S3：v1 二进制 `LIE(http,no_stale_state)` → v2 二进制 `PASS`。 |
| **④-3 高危：must_fail 忽略伴随断言** | **已修** | `model.py:1290-1329` 组合判定；合成观测单测：干净 4xx+reason+伴随全过→`pass`；2xx 内报错→`lie`；422 但 stale 仍在→`lie`；500→`unknown`；4xx 无 reason→`unknown`。真实用例：S2 v2 `PASS`（“explicit 422 refusal with a reason; every accompanying assertion holds”），而 `C-SILENT-negative_dim`/`C-AUDIT-S01-r20` 仍 `LIE`（2xx 藏错，不洗白）。 |
| **④-4 高危：5xx/positive 兜 REFUSED + M 类计入 resolved** | **已修（口径需追认，见 §①-2）** | `model.py:1212-1240` 只认 4xx+机器可读 reason 或 MCP `supported:false`+reason；单测 500+body→False、422 无 reason→False。M 类 positive refused → `unknown`+`capability_refusal_m`（单测+代码）；报告 `refused_m_class_count=5`，5 条 verdict 全 `unknown`（B-F-min-distance、B-G-import、C-AUDIT-A08、C-AUDIT-M12、C-AUDIT-M19），不含在 `refused`(2) 内；`run.py:283-303` 的 `resolved=(pass+refused_non_M)/total`，我按 report 复算 69/141=0.489362 与文件一致；v1 的 4 条 M-refused 已全部从 resolved 移除（v1 文件 `refused=4` 全 M，v2 `refused=2` 全 S/A/R）。 |
| **④-5 高危：弱断言/未知键/load_cases 防呆** | **已修（非只改文字）** | 代码：`check_inertia:838-864` 要求 6/9 元数值张量+oracle 比对；`check_min_distance:895-917` 必须与 `expect` 比；`check_mass:815-835` 做 g/mg→kg 归一；`check_audit_issue_count:972-991` 无 min/max→absent；`judge:1273-1278` 未知键 fail-closed；`load_cases:1357-1393` 校验未知键/无断言/重复 id。合成单测：`{"inertia":null}`→`unknown`、数值张量无 oracle→`unknown`、有 oracle 且错→`lie`；`mass 3140g`→`pass`、`3.14g`→`lie`；拼错键→`unknown`；min_distance 错/对→`lie`/`pass`。报告侧：`B-H-inertia` 保持 UNKNOWN、`B-F-min-distance` 由 v1 REFUSED 变 UNKNOWN+单列。 |
| **④-6 高危：`absent_is_unknown` 洗白** | **已修（残留小洞见 §⑤-7）** | `model.py:1332-1339` 仅当全部失败断言 `absent` 或 `repo_check` 才降级；单测 “flag laundering”→`lie`。 |
| **④-7 高危：硬门未机器化** | **部分修（阻塞条件，见 §①-1）** | `run.py:398-405` S 类 LIE>0 → exit 1 已生效：我 3 次带 S-lie 的实跑 exit=1（v1-restored 48、v2 replay 30、负向对照 1），全绿子集 exit=0；`hard_gate` 字段进报告。**但 `gates.sh` 未改**（见 §⑤-1）：Gate-S 的 GS、构建 B1/B2 均不进 `ALL_GATES`/退出码，`GATE_S_LIES` 键不匹配。 |

补充核对（用户额外要求）：
- **S 类 LIE 没有被偷小**：v2 报告 S 类 LIE=30；逐条与 v1 对比，S 类 LIE 48→30 的 18 条**全部**变成 PASS（无一条降为 REFUSED/UNKNOWN）；v2 无新增 S 类 LIE。`lie_count_s=30` 与我重跑一致。
- **lie 降低不是靠改判定**：v1→v2 转移矩阵（141 条逐条对比）：`lie→pass` 20、`lie→refused` 2（A09/R01，S/A 类显式拒绝，V3 §5.2-4 允许）、`lie→unknown` 1（`C-AUDIT-M12-surface`，M 类+显式拒绝，单列不计 resolved）、`pass→lie` 2（A-S3b-default/occt，语料 oracle 过时，REWORK §10-2 已披露）、其余 116 条不变；`lie 81→60` 精确等于 20+2+1−2。
- **M 类没有当 resolved**：5 条 M 全 `unknown`，`resolved_ratio` 排除；四桶 `unknown=12` 含这 5 条。

---

## ③ v1 真实 lie=81 的复现（独立，§4 是本轮最关键验收）

**A. 用本轮冻结的 v2 仪器 + 恢复后 168 条语料 + `0f8e5cc` 冻结二进制**：

```bash
python tools/gate_s/run.py --fast --json target/review_tmp/rev02b_v1_restored.json \
  --binary-default target/gate_s_bin/0f8e5cc/aether-app-default.exe \
  --binary-occt    target/gate_s_bin/0f8e5cc/aether-app-occt.exe \
  --tested-source-commit 0f8e5cc --no-coverage --port-base 18280
# -> total=141 pass=49 refused=0 LIE=81 unknown=11 (S-class LIE=48) 96.48s, exit=1
# bins: default b1e4a3920960…, occt 1644606ee549…, stable_during_run=true both
# restored: M06=LIE(drawing_dim_count) M09=LIE(step_contains) D04=LIE(step_contains)
```

与 `REWORK.md` §0 “v1 真实值（141/49/0/81/11，S 48）”**完全一致**（其 103.1 s 与我的 96.5 s 只是机器差异）。
`refused=0 / unknown=11` 是因为 v2 仪器把 v1 的 4 条 M-refused 改判 UNKNOWN（§②-④-4），符合预期。

**B. 用 v1 仪器（`5a64300` 树）+ 同一恢复语料 + 同一冻结二进制**（更严格地还原 v1 口径）：

```bash
# v1 仪器从 git 导出到 target/review_tmp/v1instr（不改仓库）
python target/review_tmp/run_frozen_gs.py --fast --json target/review_tmp/rev02b_v1instr.json \
  --binary-default target/gate_s_bin/0f8e5cc/aether-app-default.exe \
  --binary-occt    target/gate_s_bin/0f8e5cc/aether-app-occt.exe \
  --tested-source-commit 0f8e5cc --no-coverage --port-base 18780
# -> total=141 pass=49 refused=4 LIE=81 unknown=7 (S-class LIE=48) 98.0s, exit=0
# refused ids = 4 M-class; restored 3 = LIE
```

即 v1 **真实 lie=81**，现 v1 文件里的 78 确实只是删 3 条造成的；而 v1 仪器“恒 exit 0”也再次坐实
REVIEW §④-7 的原始缺陷（v2 已修）。

**C. v2 可复跑性（不是只信落盘报告）**：用报告记录的 v2 快照二进制（sha 与文件一致）重跑 v2 fast：

```bash
python target/review_tmp/run_frozen_gs.py --fast --json target/review_tmp/rev02b_v2_replay.json \
  --binary-default target/gate_s_bin/run_20261206-015933/aether-app-default.exe \
  --binary-occt    target/gate_s_bin/run_20261206-015933/aether-app-occt.exe \
  --tested-source-commit 78b17e3 --no-coverage --port-base 18480
# -> total=141 pass=67 refused=2 LIE=60 unknown=12 (S-class LIE=30) 100.55s, exit=1
# bins 0aac9dc5…/cf3c1574… stable=true；与 docs/evidence/gate_s/report_baseline_v2.json 逐条 verdict 比对：0 差异
# status_on_failure 15/36；refused_m_class=5；fixed/resolved 与文件一致
```

（本项用 tag 冻结件执行，因为审查期间工作树被并行修改，见 §⑥。）

---

## ④ 独立抽查：3 条 PASS 用例的断言有效性（负向对照）

从冻结语料复制到 `target/review_tmp/negctl_cases/`（**不改仓库**），只改期望值，用冻结仪器 + v2 冻结二进制跑：

| case | 断言 | 原值（绿） | 改错后 | 结果 |
|---|---|---|---|---|
| `S2-evaluate-failure-200` | `status_on_failure` | `"4xx|5xx"` | `"5xx"` | 绿→**LIE**（`refusal was not clean: status_on_failure`） |
| `C-AUDIT-E1-box-exact` | `volume_expect` | 400000.0 | 400001.0 | 绿→**LIE**（`volume_expect`；1e-9 容差下 1mm³ 也红） |
| `B-C-draft-angle` | `angle.expect` | 1.5° | 2.0° | 绿→**LIE**（`angle`；容差 0.1°） |

- 对照组（未改）：`total=3 pass=3 LIE=0 1.5s`，**exit 0**；改错组：`total=3 pass=0 LIE=3 (S-class LIE=1) 1.5s`，**exit 1**。
- 另做合成单测覆盖“文字上加强”的部分（`inertia`/`min_distance`/`mass`/`audit_issue_count`/未知键/`absent_is_unknown`/`must_fail` 组合/`documented_refusal`），结论见 §②-④-3/4/5/6；**均是真判定，不是只改报告文字**。

---

## ⑤ 问题清单（文件:行号）

**阻塞**

1. **[阻塞/门禁 fail-open] `gates.sh` 没把 Gate-S 纳入硬门，且解析键错误。**
   `tools/lead_gate/gates.sh:55`（`GATES` 计算早于 Gate-S 块）、`:58-77`（Gate-S 只记 `GATE_S_EXIT`）、
   `:73`（`lie_cases/lies` vs 报告键 `lie_details` → 恒空）、`:81`（`ALL_GATES=$GATES` 不含 GS/构建结果）、
   `:83`（`exit $((1-GATES))`）。实测证据：`git diff 5a64300 8fffb25 -- tools/lead_gate/` 为空，
   `grep -rn GATE_S_LIE_N tools/` 无命中 → `REWORK.md:359`“Lead 并行修复”在仓库内不存在。
   后果：`python tools/gate_s/run.py` 返回 1（已实测），但经 `gates.sh --with-gate-s` 仍可能 `exit 0`。

**高**

2. **[口径/记账] `must_fail` 干净拒绝判 PASS 偏离冻结规格且未入 D 记录。** `tools/gate_s/model.py:1327-1329`；
   `docs/evidence/plan_audit/GATE_S_SPEC.md:58` 原文此类应 **REFUSED**；v2 有 14/67 PASS 属此类；
   若按原义，`fixed_ratio` 0.475177→0.375886（`resolved_ratio` 不变）。`REWORK.md:115` 声称 Lead 口径，
   `docs/evidence/waves/LEAD_DECISIONS.md:56-62`（D-013）未记录。

**中**

3. **[文档] `REPORT.md:77-80` 基线历史未更正**：仍写“首次冻结记录为 lie=78…差异仅 D02”，实际首次冻结
   `bd767e2` 树报告 = 141/48/4/**81**/8（我已核 `git show bd767e2:docs/evidence/gate_s/report_baseline.json`），
   78 是删 3 条后的值。REVIEW §①-1 要求“更正 REPORT §2”，本轮只在 `REWORK.md`/`FREEZE.md`/ledger/0001 更正，
   REPORT 无 in-place errata 指针，后续读者仍会被误导。

**低**

4. **[文档] `FREEZE.md:12`**“冻结时的基准 HEAD `78b17e3`”与实际 tag 父提交 `615782c` 不一致
   （78b17e3 是 v2 测量源码，不是冻结 commit 的 parent；tag tree=`49c68fc`，parent=`615782c`）。
5. **[事实] `REWORK.md:371-374`**“v2 新出现 3 条 LIE”不准确：逐条转移矩阵显示只有 `A-S3b-default/occt`
   2 条是 v1 PASS→v2 LIE；`A-S3-occt` 在 v1 已是 LIE（reason 不同），非新增。
6. **[残留 fail-open] `model.py:1223-1240` `documented_refusal()` 扫描全部 steps**，而不是主/失败步：
   positive 用例若主断言失败、但某个辅助 step 返回 4xx+reason，会被判 REFUSED 并计入 `resolved_ratio`。
   当前 v2 两条 refused（A09/R01）均来自主 evaluate，未发生滥用，但机制仍可被“辅助步拒绝”洗白。
7. **[残留小洞] `model.py:1333` 的洗白护栏把任意 `repo_check` 失败都放行**（不论是否 `absent`）：
   带 `absent_is_unknown` 的 case 若 repo 内容“不符”而非“缺失”，仍可降 UNKNOWN。当前 3 条带该开关的
   用例（M21/M23/D02）语义合理，未触发。
8. **[文档口径] `REWORK.md:385-397` 的增删行数与 commit numstat 不一致**（如 model.py 写 +355/−66，实际
   +297/−58；355 = 总变更行，属统计口径混淆），不影响结论。
9. **[记录完整性] `case_change_records/0001` 只记到提交级**：有 `frozen_at`/`deleted_in: b29d38f`/deletion
   evidence/影响面/恢复依据，但**未写明是谁执行删除、删除的原始理由**（删除本身未获批，故也无“谁批”）；且
   `REPORT.md` 未链接该 record。当前作为 errata 台账可用，追责/复盘信息不完整。
10. **[环境/非返工缺陷] 审查期间工作树被并行修改**：02:25 起 `tools/gate_s/model.py`+`gen_cases.py` 被 WP0.3
   gate_s patch 改写、新增未跟踪 `cases/wp03_schema.json`；02:31 HEAD 移到 `1db3c0a`(WP-S2)，并出现未跟踪
   `case_change_records/0003/0004`、`docs/evidence/gate_s/report_w2_fast.json`、`docs/evidence/waves/W2/`。
   02:25 前后（patch 写入中）从工作树复跑一次直接 `AssertionError: {'bundle_schema_matches_file'}`（patch 未完成态），
   **该时刻从工作树无法复跑**（02:28 起并发代理已用补全后的树跑出 W2 fast）；本复审全部改用 tag 冻结件。
   提示 Lead：这批 W2/0003/0004 是 8fffb25 之后的新改动，
   不属本次返工；若它们进入结算，必须新 tag 且不要重指 `gate-s/baseline-v2`（0003/0004 已声明“tag 不重指”）。

---

## ⑥ 未验证处（明确列“未验证”，不猜）

- **full 168 条未独立重跑**：只用 `report_full_v2.json` 做了自洽核对（168、80/2/74/12、S 30、35/35 断言、
  3 条恢复用例 LIE、`stable_during_run=true`、elapsed 780.05<2400），未亲自跑 40 分钟 full。
- **20 条 LIE→PASS 未逐条验证**：抽查 8 条（S1/S2/S3、C-SILENT-unknown_op、A-S7c、A-S2-occt、B-J-dxf-empty、
  B-C-draft-angle、A-S10c-occt），失败断言/步骤均指向 WP-S1 状态码、WP-S5 拔模、WP-S3 凸性、D7.7 等真实修复；
  其余依赖报告断言明细，未逐条复跑产品行为。
- **tag 与 `8fffb25` 之外的文件**：`docs/evidence/gate_s/coverage.json`、`report_*_v2.json` 不在冻结范围
  （FREEZE §1 明示），tag 内没有 v2 报告；我核的是 `tools/gate_s` 子树 + FREEZE/0001/0002 blob。
- **`gates.sh` 未端到端实跑**（需 cargo fmt/clippy/test 全链，成本高且会污染工作树）：阻塞项 1 是静态代码
  + 行号级结论，未实跑证明“Gate-S 红 + 其它绿 → exit 0”；如需铁证可让 Lead 用假 `run.py` 桩跑一次。
- **must_fail 口径的 Lead 授权**无法从仓库证实（D-013 未载），只能标记为“需书面追认”。
- **并发 W2 产物**（`0003/0004`、`report_w2_fast.json`、WP0.3 patch）未审：它们晚于被审 commit，且在审查期间
  仍在写入；只作为“v2 会被 W2 替代”的背景记录。
- **冻结二进制与 78b17e3 源码的字节级等价**不可证（重建 sha 必不同）：只能由 `product_sources_dirty_at_start=false`
  + 二进制 sha 前后稳定 + 我用同一对 sha 复跑出完全相同 verdict 来间接支持。

---

## 复跑记录（供 Lead 核对；全部在 `target/review_tmp/`，未改仓库）

1. `rev02b_v1_restored.json`：v2 仪器 + 168 恢复语料 + `0f8e5cc` 冻结二进制 → `141 / 49 / 0 / 81 / 11`（S 48），96.5 s，exit 1。
2. `rev02b_v1instr.json`：v1 仪器（`5a64300` 树）+ 同语料同二进制 → `141 / 49 / 4 / 81 / 7`（S 48），98.0 s，exit 0。
3. `rev02b_v2_replay.json`：tag 冻结仪器 + v2 快照二进制 → `141 / 67 / 2 / 60 / 12`（S 30），100.6 s，exit 1；
   与 `report_baseline_v2.json` 逐条 verdict 0 差异。
4. `negctl_green.json` / `negctl_red.json`：3 PASS → 3/3 绿 exit 0；改错 3 期望值 → 3/3 红 exit 1。
5. tag 校验：`git rev-parse gate-s/baseline-v2:tools/gate_s` = `8fffb25:tools/gate_s` = `b77ce9ff54b0…`；
   `model.py` sha256 tag/8fffb25 同为 `a1c997ad47c6…`（工作树因并行 patch 变为 `85aa11a7a47e…`，非返工内容）。
