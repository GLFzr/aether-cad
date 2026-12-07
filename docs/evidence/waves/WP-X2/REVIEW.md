# WP-X2 独立审查（能力声明重写 + Phase 16 收口报告）

> 审查代理：无实现记忆的独立审查（rev-x2）。只写本文件 `docs/evidence/waves/WP-X2/REVIEW.md`；
> 未修改任何产品代码/测试/语料/其它证据，未执行 `git checkout/reset/stash/rebase`。
> 审查方式：独立 parse `report_final.json` 逐数对账 + 复跑文档门禁 + 工具破坏性测试（临时副本，不碰仓库文件）+
> 逐 WP 核对 `REVIEW.md` 实际结论 + 台账四列/README/§5 交叉核对。
> **轮次说明**：第 1 轮（基线交付 commit `64d7a9c`）结论为**有条件可信**（6 条【必修】见 §4）；第 2 轮复核（对象：合入 master 的最终包 `1447702`，worktree `lead-master` HEAD `179bdfd`）见 §6；第 3 轮最终签署（master `52da368`）见 §6.7。**最终判定：可信（六条判据证据链闭合；M1–M6、R1/R2 均已核实关闭）。**

## 1. 审查对象与基线

| 项 | 值 |
|---|---|
| 仓库 / 工作树 | `G:\newcad\.worktrees\WP-X2`（分支 `task/WP-X2`） |
| 审查对象（交付 commit） | `64d7a9c`（`docs(x2): Phase 16 close-out report + capability statement rewrite + 8-row ledger final states`，2026-12-07 22:09:34 +0800） |
| 该 commit 的 master 基线 | 父提交 `edb104e` = merge master `8bc369a`（含 `report_final.json` / I8 / SLIE 合并） |
| 计划位置 | `docs/NEXT_ROUND_PLAN_V3.md:170`（§4.6 WP-X2 行）；终点判据 `docs/PHASE16_HANDOVER.md` §6.3（4/5 条） |
| 交付物 | `README.md`、`docs/CAPABILITY_SCOPE.md`、`docs/PHASE16_REPORT.md`、`tools/docs_gate/{gen_final_block.py,check_final_consistency.py}`、`docs/evidence/waves/WP-X2/{REPORT.md,raw/*}` |
| 数据源 | `docs/evidence/gate_s/report_final.json`（sha256 `e011ee1c…`，WP-X1 独立审查已复核同一 sha）、`docs/evidence/docs_gate/test_counts.json`、各 WP `REPORT.md`/`REVIEW.md`、`docs/evidence/gate_s/{negative_controls,report_baseline,report_baseline_v2,report_baseline_v3,report_full_v3}.json` |
| 审查时 master 进展 | 审查期间 Lead 在 master 合入 `e74c949`/`503f4d2`/`bb08608`（WP-X1 REVIEW 草稿逐步更新）与 `b640973`（WP-SLIE REVIEW 草稿）；WP-X2 分支尚未合并这些提交，合并时需 rebase/merge |
| 终审门禁 W7 状态 | 审查开始时主树 `G:/newcad` 正在跑 W7（21:54 起），到本文件定稿时 `docs/evidence/waves/W7/gates.summary` 仍为空（**未完成**）；审查未并发跑任何 cargo/Gate-S |
| 审查时间 | 2026-12-07 22:10–（Asia/Shanghai） |

## 2. 逐条核对表（按任务书 6 项必核）

| # | 必核项 | 结论 | 证据/说明 |
|---|---|---|---|
| 1 | 数字一致性（判据 5） | **四数/比值/覆盖全部一致（判据 5 通过）**；但 §4.3 有 2 处与 JSON/v3 产物不一致（M4），历史 v3 行 1 处来源标注错误（B1） | `check.py` PASS、`check_final_consistency.py` PASS；独立 parse JSON 复算与 §4.2 AUTO 块/§4.1 final 行/§8 一致；§4.3 的两处问题见 §3.1 标 ❌ 行 |
| 2 | 台账四列齐全 | **通过** | 8 行 × 6 列（# / 排除项 / 解禁条件 / 对应 WP / 措辞何时改 / 当前状态）全部非空；WP 编号全部可在 V3 §4 找到；S1=进行中、S3 写明螺纹/变位齿轮体积 `not_covered`、S8=未解禁+原因、S2/S4/S5/S6/S7=已解禁+限定，见 §3.2 |
| 3 | README 诚实性 | **基本通过，有 2 处未披露缺口（M5/M6）** | 与 CAPABILITY_SCOPE §1 口径一致；未发现把块外 not_covered 写成已支持（除钣金产品通道，见 M6）；测试数只在 AUTO 块（`docs_gate` 实测会抓块外 728，FAIL）；"12 crates + 2 apps" 与实际 `crates/`=12、`apps/`=2 一致 |
| 4 | 46 WP 矩阵 | **行数/编号通过；审查结论列 5 行 stale（M3）、判据 1 声明不成立（M1）** | 46 行、顺序与 V3 §4 完全一致；抽查 S8/K8/K9/I2/I9/K6/D6/I7/S11/K2/K4 的实际 REVIEW 结论：S8/K8/K9/I2/I9 已复审"可信"而矩阵仍写"复审中/修复中"；WP-I8/WP-X1 无 REVIEW 文件 |
| 5 | §5 not_covered 与 §4.3 两组 lie | **数字分开、2 条残余/15 条非 S 对账通过；§4.3 逐条列表错误（M4）；§5 遗漏 K10 残余（M5）** | 产品默认 S-lie 0 / 解析 2 分开口径正确；15 条非 S lie 与 WP-X1 REPORT §3.6 逐行一致（6A/7M/1D/1R）；§5 共 18 项、抽查 I7/K8/K9/I8/K11/I9/K5/I3/I6/K4/S8 与各 REPORT 对齐；K10 两项残余缺陷未列 |
| 6 | 工具正确性 | **通过** | `gen_final_block.py` 只从 `report_final.json` 渲染（改 JSON → 渲染跟随；无手写数字）；`--dry-run` 幂等 `[unchanged]`；缺 report/缺字段 → 非 0 退出；`check_final_consistency.py` 对文档篡改（138→139）与 JSON 篡改均 FAIL；唯一不足是未接入门禁脚本（B4） |

## 3. 实测

### 3.1 数字核对（独立 parse `report_final.json`，不引用报告生成器）

| 指标 | JSON 独立复算 | §4.2 AUTO 块 | §4.1 final 行 / §4.3 / §8 | 判定 |
|---|---|---|---|---|
| 结果总数 | `cases_total=303`；`counts` 四桶和 = 303 | 303 | 303 | ✅ |
| 全量四桶 | pass **227** / refused **24** / lie **34** / unknown **18** | 227/24/34/18 | 227/24/34/18 | ✅ |
| 产品默认 family（default 125 + occt 51） | 结果 **176**；pass **138** / refused **15** / lie **15** / unknown **8** | 138/15/15/8 | 138/15/15/8；§8"176 条" | ✅ |
| 产品默认 S 类 lie | `s_lie_count_product_default = 0`；`hard_gate.passed = true` | **0 → PASS** | 0 → PASS | ✅ |
| 解析构建 | 结果 127；pass **89** / refused **9** / lie **19** / unknown **10**；S-lie **2** | 89/9/19/10，S=2 | 89/9/19/10，S=2 | ✅ |
| 解析 2 条残余 | `B-C-fillet-default`、`C-LEAD-1-fillet-default-step`（均 analytic=lie、default=pass） | 同名两条 | §4.3 同名两条 | ✅ |
| 解析 2 条残余的 register 映射 | 两条的 `register_ids` 均为 **S05, S06**（`lie_details`；WP-X1 REPORT §3.7 同） | 同名两条 | §4.3 表格写 **S02** | ❌ 映射错误（M4b） |
| register 覆盖 | open 63；default **60** / analytic **56** / union **63**；default 缺 D02/D03/M23 | 60/56/63 | §5.15 60/63、union 63/63；§8 同 | ✅ |
| 比值 | `fixed_ratio 0.749175`、`fixed_ratio_strict 0.534653`、`resolved_ratio 0.828383` | 0.7492/0.5347/0.8284 | §4.1 仅"157 条/59 register"，比值在 AUTO 块 | ✅ |
| 被测源码/语料/时间 | `a881a358b0a4…`、`4394d1108401…`、`2026-12-07T21:48:22+0800` | 同名 | — | ✅ |
| v1 历史行 | `report_baseline.json`：138 例 / `0f8e5cc` / 49/4/78/48/7 | — | §4.1 v1 行同 | ✅ |
| v2 历史行 | `report_baseline_v2.json`：141 例 / `78b17e3` / 67/2/60/30/12 | — | §4.1 v2 行同 | ✅ |
| v3 历史行 | 157 例 / **`df80327`** / 114/8/25/9/10（`report_baseline_v3.json`）；`7da123e` 是 `report_full_v3.json`（184 例 / 125/9/38/9/12）与冻结 tag 的源码 | — | §4.1 v3 行写 `7da123e` | ❌ 来源混用（B1） |
| 负向对照 | 157 条 / 59 register / 4 gaps；146 frozen+10 fresh+1 replay | — | §4.1 final 行、§4.4 同 | ✅ |
| post-fix 验证 | 7 条（5 产品 S-lie + S16 + M12） | — | §4.4"5 条 + S16 + M12" | ✅ |
| 15 条产品默认非 S lie | 类别计数 6A/7M/1D/1R = 15；与 WP-X1 REPORT §3.6 逐行一致 | — | §4.3"6/7/1/1"、§5 | ✅ |
| §5 条数 | 编号 1–18 | — | 18 项 | ✅ |
| §4.3"9 条 v3 解析 S-lie → 7 条消除" | v3 9 条清单见 `report_baseline_v3.json`；final 仍 lie 的为 `B-C-fillet-default`、`C-LEAD-1-fillet-default-step`，即 9−2=7 条被消除 | — | 列出的条目集合与 v3 清单不符（见 M4） | ⚠️ 数字对、清单错 |

### 3.2 台账（`docs/CAPABILITY_SCOPE.md` §2）

- 8 行、每行 6 列齐全；解禁条件全部是可判定判据（测试名 / Gate-S 字段 / 数值阈值）；
- "对应 WP" 全部存在于 V3 §4，含前置（S2→I7/K7/D4、S3→I8/K8、S4→I9/K9、S5→I3/D2、S7→I6/D2、S8→K11/K9）；
- "措辞何时改" 8 行全部指向 WP-X2 重写能力声明；
- 状态：S1 **进行中**（判据已绿、Gate-S NURBS 语料未安装，未写已解禁）✅；S2/S4/S5/S6/S7 已解禁+限定 ✅；
  S3 已解禁+限定且明确写"螺纹体积口径 `not_covered`、变位齿轮体积口径 `not_covered`、`thread=\"M8\"` 不再走光孔" ✅；
  S8 **未解禁**+原因（无 ≤0.005% 实测证据）✅。

### 3.3 复跑命令与输出摘要

```
$ python tools/docs_gate/check.py
RESULT: PASS — 数字块/必需块 8/8，repo_check 5/5，D02 勘误判据 7/7，块外数字 2/2 干净，禁用旧自述 8/8   (exit 0)
（仓库 raw/docs_gate_check.log 的 PASS 行与本机复跑一致）

$ python tools/docs_gate/check_final_consistency.py
[PASS] docs/PHASE16_REPORT.md gate-s-final block == docs/evidence/gate_s/report_final.json   (exit 0)

$ python tools/docs_gate/gen_final_block.py --dry-run
[unchanged] docs\PHASE16_REPORT.md   (exit 0)  → 幂等
```

**工具破坏性测试**（全部在 `/tmp` 临时副本执行，仓库文件未动）：

| 测试 | 结果 |
|---|---|
| 删除临时副本的 `report_final.json` | `gen_final_block.py` exit 1（missing …）；`check_final_consistency.py` exit 1 |
| 删除 JSON 的 `counts_by_build.analytic` | `gen_final_block.py` exit 1（missing fields: analytic）；check exit 1 |
| 文档 AUTO 块数字 138→139 | check exit 1，`[FAIL] … gate-s-final block drifted` |
| JSON 的 default pass 138→140、fixed_ratio 改值 | `gen --dry-run` 输出 `[updated]` 且渲染跟随 JSON（证明无硬编码数字）；check exit 1 |
| `docs_gate` 块外数字策略（内存注入） | 往 README AUTO 块外注入 `728` → `scan_outside_numbers` 报 `README.md FAIL 728 line 93` |

### 3.4 46 WP 矩阵 / 审查结论核对

- 机器解析：**46 行**，WP 编号集合与顺序与 `NEXT_ROUND_PLAN_V3.md` §4 的 46 个 WP **完全一致**（无缺/无多/顺序同）。
- 抽查（任务书指定 11 个 + 补充）：各 `REVIEW.md` 的**最终**结论 vs 矩阵"审查"列：
  - `WP-S8`：REVIEW `§结论` = **可信（附剩余建议，B1/B2 已复核关闭）**；矩阵 = "有条件可信（B1/B2 修复后复审中）" → **不一致**
  - `WP-K8`：REVIEW 第 2 轮结论 = **可信**；矩阵 = "有条件可信（B-1/B-2 修复后复审中）" → **不一致**
  - `WP-K9`：REVIEW §10.7 = **可信（PASS）**；矩阵 = "有条件可信（3 必修修复中）" → **不一致**
  - `WP-I2`：REVIEW §7 = **可信（阻塞项 0）**；矩阵 = "有条件可信（B1/B2 修复后复审中）" → **不一致**
  - `WP-I9`：REVIEW §11 = **可信（B1/B2 已修复并复核通过）**；矩阵 = "有条件可信（B1/B2 修复后复审中）" → **不一致**
  - `WP-K6` = 可信（B1 已修）✅；`WP-D6` = 可信 ✅；`WP-I7` = 有条件可信（0 必修，条件为文档/证据层）≈ 矩阵 ✅；
    `WP-S11` = 可信 ✅；`WP-K2` = 可信 ✅；`WP-K4` = 可信 ✅。
  - `WP-I8`：**无 `REVIEW.md`**（`git log --all -- docs/evidence/waves/WP-I8/REVIEW.md` 为空；master 与 I8 worktree 均无）→ 矩阵写"待审查"；但 §1/§8 却声称 46/46 已审（M1）。
  - `WP-X1`：审查时 REVIEW 仅随 master 进展落盘（`e74c949`→`503f4d2`→`bb08608` 草稿；结论"满足完成判据，建议修 F1/F2 后签字"，F1/F2 尚未修）；WP-X2 分支尚未含该文件。

### 3.5 交付面核对（docs-only 包）

`git diff --name-only 8bc369a..64d7a9c`：只有 `README.md`、`docs/CAPABILITY_SCOPE.md`、`docs/PHASE16_REPORT.md`、
`docs/evidence/waves/WP-X2/**`、`tools/docs_gate/{gen_final_block.py,check_final_consistency.py}` 共 10 个文件；
**未触碰** `crates/**`、`apps/**`、`tools/gate_s/**`、`vendor/**`、契约与既有测试（`git diff --name-only 8bc369a..HEAD | grep -E '^(crates|apps|tools/gate_s|vendor)'` 为空）。
符合 WP-X2 scope=docs 的边界。

### 3.6 README / 能力声明

- `README.md` "当前能力范围"与 `CAPABILITY_SCOPE.md` §1 权威原文口径一致（参数化单件建模 + 装配入口子集 + 可自校验多格式交付；三种构建语义；FEA 库级；不做大装配/Class-A/接触类 FEA；人工核验）。
- `not_covered` 项没有被写成已支持（螺纹/变位齿轮体积、NURBS SSI/修剪、多折弯、M17 通道、M20 圆盘族、R02/R03、M16 等均在 Known Boundaries）。
- 测试数 `728/422` 只出现在 `AUTO:test-counts-inline` 块内（块外注入会被 docs_gate 抓，见 §3.3）；`12 crates + 2 apps` 与目录一致。
- 未披露缺口：K10 两项残余缺陷（M5）、I7 的 DSL/产品通道未接线（M6）。

## 4. 阻塞项

### 【必修】（合并前必须处理）

- **M1｜判据 1 的 ✅ 与"46/46 有独立 REVIEW"声明不成立。**
  §1 第 1 行与 §8 第 1 点写"46/46 有 REPORT + 独立 REVIEW，唯一未签的是 WP-X2"。审查实测（交付 commit `64d7a9c` 及其可达 refs）：
  `docs/evidence/waves/` 下 43 个 WP 有 REVIEW（含 X2 本文件共 44）；**WP-I8 无任何 REVIEW**（`git log --all`、master、I8 worktree 均无），
  WP-X1 的 REVIEW 只在审查期间由 Lead 合入 master 的草稿里（且其 F1/F2 必修尚未修）。
  README 第 20 行"每个 WP 都有实现报告 + 独立无记忆审查"同样失实。修法：待 I8/X1 的 REVIEW 落盘并签字后再维持 ✅；
  否则在 §1/§8/README 如实写成"44/46 已签，I8/X1 待签"，并把 §3 矩阵 I8/X1 行与之一致。
- **M2｜判据 6 的 ✅ 引用了当时不存在的产物。**
  §1 第 6 行/§8 第 6 点以"最终门禁 W7（`docs/evidence/waves/W7/gates.summary`）：FMT/CLIPPY/TEST 全 0、TESTNAME_MISSING_*=0"为证据；
  但该文件在交付 commit 时不存在（W7 21:54 起跑、commit 22:09、本审查结束时 `gates.summary` 仍为 0 字节；仓库内已提交的同类证据是 W6d `ALL_GATES=1`）。
  修法：W7 完成后用真实 `gates.summary` 回填并提交该证据（或改引 W6d 并注明"W7 进行中"）；若 W7 任一相位非 0，判据 6 改 ❌。
- **M3｜§3 矩阵 5 行审查结论与各自 `REVIEW.md` 的最终结论矛盾。**
  `WP-S8`/`WP-K8`/`WP-K9`/`WP-I2`/`WP-I9` 的 REVIEW 均已在复审后给出"可信"（见 §3.4 行号/结论），矩阵仍写"修复后复审中/修复中"；
  这与 §1"本轮返工的 WP-S8/K8/K9/I2/I9/K6 等均已复审转'可信'…逐条见 §3 矩阵"直接冲突（矩阵不是该结论的证据）。
  修法：按 REVIEW 更新这 5 行为"可信（复审已落盘）"（K9 附 N1 草案待修注记），或删掉 §1/§8 的"逐条见 §3 矩阵"。
- **M4｜§4.3 两处与 JSON/v3 产物不符。**
  **(a) "v3 的 9 条解析 S-lie 中 7 条已在本轮消除"的逐条清单错误。**
  `report_baseline_v3.json` 的 9 条 S-lie 为：`B-C-fillet-default`、`C-SILENT-huge_dim`、`C-SILENT-fillet_too_big`、
  `C-SILENT-comments_only`、`C-SILENT-unused_solid_dropped`、`C-LEAD-1-fillet-default-step`、`C-AUDIT-S01-r20`、
  `C-AUDIT-S11-two-let`、`C-AUDIT-S16-fillet-truncate`；final 仍 lie 的 2 条即前两个，故被消除的 7 条应含
  `C-SILENT-fillet_too_big` 与 `C-AUDIT-S01-r20`。但报告 bullet 列表把**不是 v3 S-lie** 的 `C-SILENT-tiny_dim` 列了两次，
  却漏掉上述两条——"7 条"算术对，但"逐条"不成立。修法：按 JSON 的 9→2 重列 7 条；tiny_dim 作为 WP-SLIE 修复项另述，M12 单列。
  **(b) 2 条解析 S 残余的 register 列写错。** §4.3 残余表格写 `register = S02`；`report_final.json` 的 `lie_details`（以及 WP-X1 REPORT §3.7）
  对两条都是 **`register_ids = ["S05","S06"]` → WP-S2**。S02 是空件/零间隙类，与折面近似的表示/体积断言（S05/S06）不是一回事。修法：把该列改成 S05/S06。
- **M5｜WP-K10 的两项残余缺陷未进 §5（违反 CAPABILITY_SCOPE §3 自己的收口规则）。**
  `WP-K10/REPORT.md §5-6/§5-7` 明确列 `not_covered=7`，其中两项是**既有残余缺陷**：①局部壁厚不可行的闭合抽壳仍返回 `Ok`（10 mm 圆筒 t=5/6 体积 38463.89/44203.83，既非原体也非合法常数壁厚壳）；②"壳的壳"再抽壳在 `brep.rs:461` debug panic。
  `CAPABILITY_SCOPE.md §3` 明文："凡仍未关闭的……一律列在 PHASE16_REPORT §5 not_covered，不并入 §2 能力声明。" 但 §5 与 README Known Boundaries 均无这两项。
  修法：把这两项写进 §5（建议新列或并入"已知缺陷"），README/CAPABILITY_SCOPE §3 同步；或给出为何不列的 Lead 裁决与证据。
- **M6｜WP-I7 的"DSL/产品通道未接线"未进 §5/能力声明，README 把钣金列进产品能力。**
  `WP-I7/REPORT.md §5-2` 的 `not_covered` 第 1 项：`sheetmetal_flange`/`unfold_dxf` 在 DSL 仍是显式 `Err`，HTTP/MCP 无入口，能力仅在 `aether-assembly` 公共 API 可测。
  README 第 15 行把"钣金单直折弯与展开图 DXF"列在"装配/工业化"产品能力里、未限定"crate/assembly API 级"；`CAPABILITY_SCOPE §2 S2` 的已解禁措辞也未提通道；§5 第 10 条只写了多折弯/回弹等，未写通道缺口。
  修法：与 FEA/S5 的披露口径一致，在 README/§2 S2/§5 明确"钣金 = crate/assembly API 级，DSL/HTTP 未接线（WP-I7 not_covered#1）"。

### 【建议】（不阻塞，但建议随本包一并改）

- **B1｜§4.1 v3 行的"被测源码"与计数来源混用**：157/114/8/25/9/10 来自 `report_baseline_v3.json`（`tested_source_commit=df80327`），
  行内却写 `7da123e`（那是 `report_full_v3.json`/冻结 tag 的源码）。另建议在 §4.1 每行标 `fast/full` 档（v1–v3 为 fast，final 为 full），避免不同档数字并排。
- **B2｜错误交叉引用（"WP-X1 REPORT §2.3"）**：PHASE16 §5.16 与 CAPABILITY_SCOPE S1 均写"已在 WP-X1 REPORT §2.3 披露"，但 `WP-X1/REPORT.md` 只有 §2.1/§2.2，没有 §2.3，
  全文件也没有"草案未安装"的披露（该说法同样出现在 master 的 `FREEZE_v4.md §3`，属同一个坏引用）。实际披露在 `FREEZE_v4 §3`（"其他 WP 草案用例（D6/I2/I7/K8/K9/I9）：未安装"）
  与各 WP 自身报告（`WP-K8/REPORT §3.7`、`WP-K9/REPORT §4 #8`、`WP-D6/REPORT §2 动作4/§5`、`WP-I9/REPORT §4.3/§5`）。改引用到这些位置，或给 WP-X1 REPORT 补一个真实的 §2.3。
- **B3｜WP-K10 矩阵行"有条件可信（0 阻塞复审）"缺复审落盘**：`WP-K10/REVIEW.md` 只有首轮"不可信（P0）"；修复 commit `0b70baf` 的 green 日志在 `WP-K10/raw/`，但 REVIEW.md 未追加复审结论。
  建议补一行复审签字（或矩阵注明"P0 已由 0b70baf 修复，Lead 复核未落盘"）。
- **B4｜`check_final_consistency.py` 未接入门禁**：`tools/lead_gate/gates.sh`、`tools/docs_gate/acceptance.sh` 均未调用它；判据 5 目前靠人工命令。建议并入 docs gate 或 W7 门禁，让"机器比对"常态生效。
- **B5｜§5 是策划过的 18 项摘要，不是 46 WP not_covered 的全集**：例如 WP-D6 的 3 项（IGES 126 曲线不转几何、非共面只出曲线、第三方 DXF/IGES 实件未引入）与 WP-D5 的"面片 STEP 导入未取得正样本"未列。
  建议在 §5 抬头注明"主要 not_covered 摘要（逐 WP 全量见各 REPORT §4）"，或补列这两包。
- **B6｜台账小项**：`CAPABILITY_SCOPE` §0/§4 说"已解禁必须附判据绿与报告链接"，8 行均只有 WP 编号/数字、没有 `REPORT.md` 路径链接；
  另 S1 行"措辞何时改：两条判据都绿后"与其解禁条件三项（含 Gate-S ≥3 条 NURBS 用例 PASS）不完全对应，建议统一。
- **B7｜§6 引用了错误的生成器**：PHASE16 §6 写"本报告 §4 与它由 AUTO 块机器比对（`tools/docs_gate/gen.py` 的 `gate-s-final` 块）"，但 `gen.py` 中无 `gate-s-final`（grep 0 命中）；该块实际由 `tools/docs_gate/gen_final_block.py` 渲染、`check_final_consistency.py` 校验。建议改成正确工具名并补上 checker 命令。
- **B9｜§4.3 的 15 条非 S lie 未在 PHASE16_REPORT 内逐条列出**：报告只给"产品默认 15 条非 S / A 类 6 / M 类 7 / D 类 1 / R 类 1"的类别计数与举例，
  并写"逐条见 WP-X1 REPORT §3.6 与本节 §5"；但 §5 是能力缺口清单，不含这 15 条逐条映射。WP-X1 REPORT §3.6 确有完整 15 行（本审已逐行对账），
  因此披露链成立；若要求"收口报告自足"，建议把 15 行内联到 §4.3（或给出明确路径链接）。同理 §5 的 18 项已内联，两类清单的呈现口径不一致。
- **B8｜§0 第 3 条是未收口的骨架句**：§0 写"仍**未达标**的项：见 §1 判据表里标 ❌ 的行（具体数字与原因以最终 Gate-S/门禁产物为准，本报告在收口时填入）"，但 §1 当前 6 行全 ✅、没有 ❌ 行，"收口时填入"也是旧草稿措辞。建议改为如实的"本轮残余与 18 项 not_covered 见 §5；HANDOVER 六条判据见 §1"。


## 5. 结论

**有条件可信。**

理由（正面）：
- 判据 5（本包的核心完成判据）**机器化且真实通过**：`check.py` / `check_final_consistency.py` 均 PASS，我独立 parse `report_final.json` 复算的
  total 303、产品默认 family 138/15/15/8（S-lie 0）、解析 89/9/19/10（S-lie 2）、ratios、register 覆盖 60/56/63、157/59 负向对照、
  15 条非 S lie 与 §5 的 18 项均与报告叙述一致；产品默认 S-lie 0 与解析残余 2 分开披露，未混用；
- 台账 8 行四列齐全、WP 编号全部在 V3 §4 存在、状态取值正确（S1 进行中 / S8 未解禁）；
- README 能力声明与 CAPABILITY_SCOPE §1 一致，未把主要 not_covered 写成已支持；"12 crates + 2 apps"、测试数单一数据源均核实；
- 46 WP 矩阵行数、编号、顺序与 V3 §4 完全一致；工具幂等、失败关闭、对文档/JSON 篡改均能 FAIL。

不满足"可信"的原因（条件）：
1. **M1**：判据 1 的 ✅ 与"46/46 有独立 REVIEW"在交付 commit 时不成立（WP-I8 无 REVIEW，WP-X1 仅草稿且 F1/F2 未修，README 同声称）；
2. **M2**：判据 6 引用尚未产出的 W7 摘要；
3. **M3**：§3 矩阵 5 行审查结论 stale，与 §1/§8 自相矛盾；
4. **M4**：§4.3 与 JSON/v3 产物不符——(a)"逐条"清单错（算术 7 对、条目集合错）、(b) 2 条残余的 register 列写成 S02（应为 S05/S06）；
5. **M5/M6**：K10 残余缺陷与 I7 产品通道缺口未进 §5/能力声明，违反本包自定的收口规则。

以上 6 项均为**文档/证据层**、无需改产品代码；M1/M2 依赖 I8 审查与 W7 最终门禁落盘。
建议 Lead 在 W7 绿 + I8 REVIEW 签字后合并本包，并按 M1–M6 更新（可由 WP-X2 原代理或 Lead 小步修），随后本节可改判"可信"。

## 6. 复审轮 2（2026-12-07 深夜，对象：master `1447702`）

### 6.1 复审基线

| 项 | 值 |
|---|---|
| 仓库 / 分支 | `G:\newcad\.worktrees\lead-master`，`master` |
| 交付包合并 commit | `1447702`（merge `task/WP-X2` into master） |
| worktree HEAD | `179bdfd`（`docs(lead): round-5 close-out ledger`；相对 `1447702` 仅 `LEAD_LEDGER.md` +39 行，不影响本包审查对象） |
| 最终门禁 | `docs/evidence/waves/W8/gates.summary`：**`ALL_GATES=1`**（`FMT=0`、`CLIPPY_DEFAULT_OCCT=0`、`CLIPPY_ANALYTIC=0`、`DOCS_GATE=0`、`TEST_DEFAULT_OCCT=0`、`TEST_ANALYTIC=0`、`TEST_OCCT_CRATES=0`、`TESTNAME_MISSING_OCCT_IN_DEFAULT=0`、`TESTNAME_MISSING_ANALYTIC_178_IN_ANALYTIC=0`、`TESTNAME_MISSING_OCCT_CRATE_63_IN_DEFAULT=0`）；W8 日志（`gates.log`/`list_*.now`/`test_names_*.now`）已入库 |
| Gate-S 冻结 tag | `gate-s/baseline-v4` = `f6f0d67`（冻结 commit，**不是 master 祖先**，符合 FREEZE_v4 §8）；`gate-s/baseline-v4:tools/gate_s` tree = `86dc90c0…` = `HEAD:tools/gate_s` tree（实测相等） |
| 相关独立审查 | WP-I8 二审 `ede3808`（**可信**，B1–B4 关闭）；WP-X1 `bb3a2ba`（**PASS**，F1/F2 已由 `ed5527c` 修复，见其 REVIEW §5）；WP-SLIE `8218109`（**PASS**，0 必修）；WP-X2 = 本文件 |
| 46 WP REVIEW 覆盖 | `docs/evidence/waves/WP-*/REVIEW.md` 共 **47** 个（46 个 WP 全部有 REVIEW + WP-SLIE 返工包 1 个）；审查提交 I8/X1/SLIE 均在 master 历史内 |
| 测试数 | `docs/evidence/docs_gate/test_counts.json`：default **819** / occt **471** / analytic **644**（来源 W8 `--list` @ `87c5c7c` + 最终 master 并入的 1 条 occt-gated 新测试；README/CAPABILITY_SCOPE 的 AUTO 块由 `check.py` 校验一致） |

### 6.2 首轮 6 条【必修】处置核实（逐条）

| 必修 | Lead 处置 | 本审核实 | 判定 |
|---|---|---|---|
| **M1**（46/46 审查声明） | I8 二审 `ede3808` 落盘；X1 审查 `bb3a2ba` + F1/F2 `ed5527c`；§1 行 1/§8/矩阵改写 | 46/46 WP 均有 REVIEW 文件（47 含 SLIE）；I8 终判"可信"（二审）、X1 终判"PASS，0 阻塞"、SLIE "PASS，0 必修"；§1 行 1、§8 第 1 点、§3 矩阵均已更新 | **关闭** |
| **M2**（判据 6 引用不存在的 W7 summary） | 改为 W8：`W8/gates.summary` = `ALL_GATES=1`；§6 复现命令改 W8 | `W8/gates.summary` 实测 `ALL_GATES=1` 且全部相位 0、三条 TESTNAME_MISSING=0；§1 行 6 与 §6 已引用 W8 | **部分关闭**：§1 表注（"门禁 `W7/gates.summary`"）与 §8 第 6 点（"最终门禁 W7 … 全 0"）仍写 W7，而 **W7 的 `gates.summary` 实测 `ALL_GATES=0`（`CLIPPY_ANALYTIC=101`）** → 见 R1 |
| **M3**（矩阵五行"复审中"） | S8/K8/K9/I2/I9 改终判"可信"；I8 行"可信（二审 ede3808）" | 逐行比对 `REVIEW.md`：S8=可信（B1/B2 复核关闭）、K8=可信（第 2 轮）、K9=可信（§10.7 PASS）、I2=可信（阻塞项 0）、I9=可信（B1/B2 已修）、I8=可信（二审）；矩阵与 REVIEW 一致 | **关闭** |
| **M4**（§4.3 清单/register 错误） | 重写为"v3 九条解析 S-lie 逐条表 + 最终只剩 2 条（`B-C-fillet-default`、`C-LEAD-1-fillet-default-step`，register S05,S06）"，补 tiny_dim(S15) 由 SLIE 修复说明 | 新表 9 行逐条比对 `report_baseline_v3.json` 的 9 条 S-lie：case id 与 register 全部一致（B-C S05,S06 / huge_dim S15 / fillet_too_big S01,S09 / comments_only S02 / unused_solid_dropped S11 / C-LEAD S05,S06 / S01-r20 S01,S09 / S11-two-let S11 / S16 S16）；final 仍 lie 的 2 条与 `report_final.json` `lie_details` 一致（register 已是 S05,S06）；9−2=7 条"已消除"与 final results 逐条 PASS 一致；tiny_dim(S15) 产品默认修复说明与 WP-SLIE 报告一致 | **关闭**（第 8/9 行归因提法见 R7 建议） |
| **M5**（K10 残余未进 §5） | §5 新增第 19 项 | 第 19 项内容与 `WP-K10/REPORT.md §5-6/§5-7` 一致（局部壁厚不可行仍 Ok、壳的壳再抽壳 panic） | **关闭**（README/CAP §3 同步见 R6 可选项） |
| **M6**（钣金通道未披露） | §5 新增第 20 项；README 与 CAPABILITY_SCOPE S2 加"库 API 级" | §5.20 在位；README"装配/工业化"行已加"**库 API 级，DSL/HTTP 产品通道未接线**"；CAPABILITY_SCOPE S2 已加"当前只经 assembly crate 的库 API 提供（DSL/HTTP 产品通道未接线）"（与 WP-I7 not_covered#1 一致） | **关闭** |

### 6.3 首轮建议项（B1–B9）处置

| 建议 | 处置 | 判定 |
|---|---|---|
| B1 §4.1 v3 行源码/档位 | Lead 称"标注为 report_baseline_v3.json 记录值" | **未修**：仍写 `7da123e`，而 `report_baseline_v3.json` 的 `tested_source_commit=df80327`（详见 R3） |
| B2 错误交叉引用"WP-X1 REPORT §2.3" | PHASE16 §5.16 → `FREEZE_v4 §3` | **部分**：PHASE16 §5.16 已改对；`docs/CAPABILITY_SCOPE.md` S1 行仍写"WP-X1 REPORT §2.3 已披露"（R4） |
| B3 K10 矩阵"复审"未落盘 | 未改 | 仍适用（R5/R8） |
| B4 `check_final_consistency.py` 未接门禁 | 未改（`tools/lead_gate/gates.sh`/`acceptance.sh` 仍无调用） | 仍适用（R8） |
| B5 §5 是精选非全集 | 未改（仍无 D6/D5 项，且无"摘要"抬头） | 仍适用（R8） |
| B6 台账行缺报告链接 / S1 措辞条件 | 未改 | 仍适用（R8） |
| B7 §6 误引 `gen.py` | 已改为 `gen_final_block.py` 渲染 + `check_final_consistency.py` 校验 | **已修** |
| B8 §0 骨架句 | §0 已改为"未达标/未解禁项不存在于 §1…已知边界列在 §4/§5" | **已修**（但其中"18 项"计数需随 §5 更新，见 R2） |
| B9 15 条非 S lie 未逐条列 | 新增 §5 第 21 项 | **已修**：第 21 项含全部 15 条（A6/M7/D1/R1），程序比对与 `report_final.json` 的 15 条产品默认 lie 集合完全一致 |

### 6.4 本轮新发现（剩余问题）

**必须修（均为文字/计数同步，不涉及产品、测量或证据内容）：**

- **R1【必修】判据 6 的旧 W7 引用未清理干净，且引用对象是"红"的门禁。**
  `docs/PHASE16_REPORT.md:25`（§1 表注："门禁 `docs/evidence/waves/W7/gates.summary`"）与
  `docs/PHASE16_REPORT.md:204`（§8 第 6 点："最终门禁 W7 的三分构建…fmt、clippy、测试全 0"）仍指向 W7。
  实测 W7 的 `gates.summary` 为 **`ALL_GATES=0`（`CLIPPY_ANALYTIC=101`）**——该句目前是**把红门禁写成全绿**。
  修法：两处改为 **W8**（`ALL_GATES=1`，§1 行 6/§6 已引用 W8，口径一致）。
- **R2【必修】"18 项 not_covered"与 §5 实际 21 项不一致。**
  §5 已扩为 **1–21 共 21 项**（19=K10、20=I7、21=15 条非 S lie），但以下仍写"18 项"：
  `docs/PHASE16_REPORT.md:12`（§0）、`:201`（§8 第 3 点"§5 共 18 项"）、`:206`（§8 末段）；
  `docs/evidence/waves/WP-X2/REPORT.md:30`、`:57`、`:69`（本包证据报告）。修法：统一改为"21 项"（或"21 条，其中 19–21 为收口期补列"）。

**建议（不阻塞）：**

- **R3**：§4.1 v3 行仍写 `7da123e`；该行 157/114/8/25/9/10 来自 `report_baseline_v3.json`（`tested_source_commit=df80327`，fast），而 `7da123e` 是 `report_full_v3.json`（184 例/125/9/38/9/12）与冻结 tag 源码。建议改为 `df80327` 并标 `fast` 档，或改用 full 行；§4.1 每行宜标 fast/full。
- **R4**：`docs/CAPABILITY_SCOPE.md` S1 行仍写"（WP-X1 REPORT §2.3 已披露）"；WP-X1 REPORT 无 §2.3。改为 `FREEZE_v4.md §3`（与 PHASE16 §5.16 一致）。
- **R5**：§3 矩阵 `WP-X2` 行仍为"待审查（本报告）"。本文件即独立复审签署，建议改为"可信（rev-x2 复审，见 REVIEW.md §6）"；同时 §3 表注"待审查=复审尚未落盘"随之对 46 行不再触发。（K10 行的"0 阻塞复审"仍缺 REVIEW 内复审落盘，属 B3 的延续，可注明 Lead 复核依据。）
- **R6**（可选）：M5 的"README/CAPABILITY_SCOPE §3 同步"未做；§5 第 19 项已满足 CAPABILITY_SCOPE §3 的"未关闭项必须列 §5"规则，故不阻塞。
- **R7**：§4.3 第 8/9 行把 `C-SILENT-fillet_too_big`/`C-AUDIT-S01-r20` 的消除归因为"WP-S4/WP-S9"；`docs/evidence/waves/LEAD_LEDGER.md:69` 的 9 条映射为 **S4**（S01-r20/fillet_too_big），且 WP-S9 报告未提及该两案（WP-S4 REPORT 明确提到 fillet_too_big 的 R20 硬接触门）。建议改为"WP-S4"并引 S4 REPORT。
- **R8**（延续 B4/B5/B6）：`check_final_consistency.py` 仍未接入 `tools/lead_gate/gates.sh`/`acceptance.sh`；§5 仍是无"摘要"抬头的 21 项精选（D6 的 3 项、D5 的面片 STEP 导入缺口仍未列）；台账 8 行仍无 `REPORT.md` 路径链接。均为可选改进。

### 6.5 复审实测（命令 + 输出摘要）

```
$ cd G:/newcad/.worktrees/lead-master
$ python tools/docs_gate/check.py
RESULT: PASS — 数字块/必需块 8/8，repo_check 5/5，D02 勘误判据 7/7，块外数字 2/2 干净，禁用旧自述 8/8   (exit 0)

$ python tools/docs_gate/check_final_consistency.py
[PASS] docs/PHASE16_REPORT.md gate-s-final block == docs/evidence/gate_s/report_final.json   (exit 0)

$ python tools/docs_gate/gen_final_block.py --dry-run
[unchanged] docs\PHASE16_REPORT.md   (exit 0)

$ cat docs/evidence/waves/W8/gates.summary
…（全部相位 0、TESTNAME_MISSING_*=0）… ALL_GATES=1

$ git rev-parse gate-s/baseline-v4:tools/gate_s   # = git rev-parse HEAD:tools/gate_s
86dc90c0bae956aad2d4988a50507603d1079fca

$ cat docs/evidence/gate_s/FREEZE_v4.md | grep '4394d110\|5 → '
- 语料 SHA-256：`4394d11084012b33…`（+ 旧草稿值 3f20c7e9… 作废说明）   ← F1 已修
| `C-AUDIT-R04-handle-growth` | `max_growth` 5 → **2**   ← F2 已修
```

独立复核脚本结果：§5 编号 1–21（21 项）；§5.21 含全部 15 条产品默认 lie 且与 `report_final.json` 集合一致；
§4.3 表 9 行 case id/register 与 `report_baseline_v3.json` 一致；46/46 WP 有 REVIEW（47 文件含 SLIE）；
`report_final.json` 四数仍与 §4.2 AUTO 块一致（`check_final_consistency.py` PASS 即机器证明）。

### 6.6 复审结论

> 中间结论记录（已被 §6.7 最终签署取代）：当时仅剩 R1/R2；二者已由 `52da368` 修复，见 §6.7。

**有条件可信（仅剩 R1/R2 两处文字/计数同步；修完即可转「可信」）。**

- **已关闭**：M1（46/46 审查成立：I8 `ede3808` 二审可信、X1 `bb3a2ba` PASS 且 F1/F2 已修、SLIE PASS；46/46 WP 有 REVIEW）、
  M3（矩阵五行已与 REVIEW 终判一致）、M4（§4.3 九条表与 v3 JSON 逐条一致、2 条残余 register 已改 S05,S06）、
  M5（§5.19）、M6（§5.20 + README/CAP S2"库 API 级"）；建议项 B7/B8/B9 已修；W8 `ALL_GATES=1`、tag v4 tree 相等、
  FREEZE_v4 F1/F2 已修、docs_gate `check.py` 与 `check_final_consistency.py` 均 PASS、测试数 819/471/644 已同步。
- **未关闭**：M2 只差**两处旧 W7 引用**（其中 §8 第 6 点把 `ALL_GATES=0` 的 W7 写成"全 0"，属假绿，必须改）；
  另 §5 扩到 21 项后 **6 处"18 项"计数**未同步（R2）。两项均为纯文字/引用，不改变任何数字、能力或证据；修完 R1/R2 后本审即可改判 **可信**。

### 6.7 最终签署（对象：master `52da368`，2026-12-07 深夜）

> 本节取代 §6.6 的中间结论：R1/R2 已在 `52da368` 修复，R3/R4/R7/R8 亦已处理；**本审最终判定：可信**。

| 项 | 修复前状态 | `52da368` 实测 | 判定 |
|---|---|---|---|
| **R1** W7→W8 | §1 表注、§8 第 6 点引用 W7（而 W7=`ALL_GATES=0`） | `grep -n 'W7' docs/PHASE16_REPORT.md` → **0 条**；两处均已改 W8；`W8/gates.summary`=`ALL_GATES=1`，全部相位 0、三条 `TESTNAME_MISSING=0` | **关闭** |
| **R2** 18→21 项 | 6 处"18 项" | `grep -rn '18 项'` 于 `PHASE16_REPORT`/`WP-X2/REPORT` → **0 条**；"21 项"在 PHASE16 §0/§8-3/§8 末段 + WP-X2 REPORT 三处共 6 处；§5 编号实测 **1–21** | **关闭** |
| **R3** §4.1 v3 源码 | 写 `7da123e`（实为 full 源码） | 改为 **`df80327`** 并注明"见 `report_baseline_v3.json` 的 `tested_source_commit`"；与 artifact 一致（157/114/8/25/9/10） | **关闭** |
| **R4** CAP S1 交叉引用 | "WP-X1 REPORT §2.3" | S1 已改"（`FREEZE_v4.md` §3 已披露）"；`grep 'WP-X1 REPORT §2.3'` 于 CAPABILITY_SCOPE/PHASE16 → **0 条** | **关闭** |
| **R7** §4.3 第 8/9 行归因 | "WP-S4/WP-S9" | 第 8 行改为"WP-S4 轮内修复…"；**残余小项 R7′**：同句"（S09 项见 WP-S9）"仍不准确——`WP-S9/REPORT.md` 对 `S09`/`S01`/`fillet_too_big` **0 命中**（其主题是 S12/S13），`WP-S4/REPORT.md` 明确 S09 + fillet_too_big 的 R20 硬接触门；建议改"（S09 项见 WP-S4）"或删除该从句。不阻塞（仅一处归因措辞） | **基本关闭（R7′ 建议）** |
| **R8** checker 未接门禁 | 未说明 | §6 已补注"该一致性检查目前是收口命令…尚未并入 `gates.sh` 自动门禁（未来可接）" | **关闭** |

其他复核（与 §6.1–§6.5 相同，未因 `52da368` 改变）：

- 最终门禁 W8 `gates.summary` = **`ALL_GATES=1`**；`gate-s/baseline-v4`=`f6f0d67` 的 `tools/gate_s` tree = `86dc90c0…` = `HEAD:tools/gate_s` tree（实测相等）；
- `report_final.json` 四数/比值/覆盖仍与 §4.2 AUTO 块一致：`check_final_consistency.py` **PASS**；`check.py` **PASS**（数字块 8/8、repo_check 5/5、D02 7/7、块外数字 2/2、禁用旧自述 8/8）；`gen_final_block.py --dry-run` `[unchanged]`；
- §5 仍为 1–21（21 项），§5.21 的 15 条与 `report_final.json` 集合一致；46/46 WP 有 REVIEW；测试数 819/471/644 与 AUTO 块一致。

**签署后待办（Lead；不影响本审结论）：**

1. **R5**：§3 矩阵 `WP-X2` 行由"待审查（本报告）"改为 **"可信（rev-x2 复审签署，`REVIEW.md` §6.7）"**——Lead 已承诺据本签署更新；§1 判据 1 的 WP-X2 部分由此签署满足。
2. **R7′**（建议）：§4.3 第 8 行"（S09 项见 WP-S9）"改为"（S09 项见 WP-S4）"或删除。
3. R6 可选未做（README/CAPABILITY_SCOPE §3 的 K10 残余同步）。

**最终判定：可信（trustworthy）。**

理由：HANDOVER §6.3 六条判据的证据链已在最终 master 上闭合——46/46 WP 有 REPORT + 独立无记忆 REVIEW（含 I8 二审 `ede3808`、X1 `bb3a2ba` PASS、WP-X2 由本审签署）；Gate-S 最终四数由 AUTO 块与 `report_final.json` 机器一致（产品默认 S-lie=0 硬门 PASS，解析残余 2 条分开披露、未声称清零）；最终门禁 **W8 `ALL_GATES=1`**；台账 8 行状态齐全（S1 进行中 / S8 未解禁 / 其余带限定已解禁）；测试数与测试名台账单一数据源一致；README/CAPABILITY_SCOPE 的能力声明诚实性经两轮修正（钣金"库 API 级"、K10 残余与 I7 通道进 §5、15 条非 S lie 逐条列出），未发现 not_covered 被写成已支持。

首轮 M1–M6 与次轮 R1/R2 均已逐项核实关闭；剩余仅 R5（签署后由 Lead 更新的矩阵文字）与 R7′（一处归因建议），均不涉及产品行为、测量数据、证据内容或能力声明。**WP-X2 可信，可合并/发布。**
