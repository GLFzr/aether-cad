# WP0.4（范围声明 + 解禁台账）独立审查报告

> 审查对象：WP0.4（PR 提交 `49b56c5`，合并提交 `5c59ec5`，基线 `0f8e5cc`）
> 审查快照：仓库当前 `HEAD = 23e8b48`；对照基线 `0f8e5cc` 与 WP0.4 合并态 `5c59ec5`
> 审查方式：无历史记忆独立审计（只读核验 git 历史、逐行核对 `REPORT.md`、复跑判据脚本与 `tools/docs_gate/check.py`）。**未运行 `cargo`、未修改任何产品代码/测试/既有文档**；仓库内唯一新增文件为本 `REVIEW.md`。

---

## ① 判定

**可信（0 个阻塞项；4 项非阻塞小瑕疵/说明 + 1 项 HEAD 现状交接提示归 WP-X2）。**

理由：
1. **范围严守纯文档边界**：`git diff 0f8e5cc..5c59ec5` 仅触及 `README.md`（+9/-0）、`docs/CAPABILITY_SCOPE.md`（+41/-21）、`docs/evidence/waves/WP0.4/REPORT.md`（+269/-0）3 个文件；`crates/**`、`tools/**`、`apps/**`、`Cargo.*`、`docs/NEXT_ROUND_PLAN_V3.md`、`docs/evidence/T15.0b_contract.md`、`docs/evidence/plan_audit/register.json` 均为 **0 改动**；且 `49b56c5` 与 `5c59ec5` 树对象完全一致。
2. **交付物满足 V3 §4.1 WP0.4 与 §9 第 4 条口径**：`README.md:5-12` 逐字引用 `docs/NEXT_ROUND_PLAN_V3.md` §2.3 两行原文并链接 `docs/CAPABILITY_SCOPE.md`；`docs/CAPABILITY_SCOPE.md` §2 完整收口为 8 行（`S1`–`S8`）× 四列齐全（`解禁条件` / `对应 WP` / `措辞何时改` / `当前状态`），每行均带可执行判据与“未解禁 + 具体原因”，所用 WP 编号全部命中 `V3 §4` 的 46 个 WP（缺失 0），原有 §1 限制 1–5、§3 缺陷表 4 行、§4 协议 1–3 原样保留。
3. **自检脚本与当前 HEAD 门禁均可复现通过**：在 `5c59ec5` 与当前 `HEAD`（`23e8b48`）上重跑 `REPORT.md` 内嵌的 `check_ledger.py` 均为 `exit=0, 77 PASS / 0 FAIL`；在 `HEAD` 上运行 `python tools/docs_gate/check.py` 亦全部通过（`exit=0`，数字块/必需块 8/8、repo_check 2/2、D02 勘误判据 7/7、块外数字 2/2、禁用旧自述 8/8）。
4. **争议项与基线差距诚实披露且有 Lead 裁决支撑**：将 §1 原“AP242 STEP”降调为“schema 尚未统一（OCCT 路径为 AP214）”、推迟 README tagline 冲突至 WP-X2、保留 D02/D03 自述数字交由 WP-S13 均已在 `REPORT.md` §4/§5 如实上交，并获 `docs/evidence/waves/LEAD_DECISIONS.md` D-004 正式追认；文档包免 `proven_red.json` 改附改动前基线红证据亦与 D-006 / D-008 精神一致。

---

## ② WP0.4 交付核验与 `5c59ec5` vs 后续提交边界

### 2.1 `docs/NEXT_ROUND_PLAN_V3.md` 要求对照

- **V3 §4.1 WP0.4（`:103`）**：目标“范围声明 + 解禁台账”，动作“①README 写 §2.3 声明；②建 `docs/CAPABILITY_SCOPE.md`，含 §2.3 的解禁表（每条：条件/WP/措辞时点）”，完成判据“`docs/CAPABILITY_SCOPE.md` 存在且 8 条排除各有解禁行”，scope“`README.md`、`docs/CAPABILITY_SCOPE.md`”。→ **全部满足**（`CAPABILITY_SCOPE.md` 在 `f41ff8b`/`0f8e5cc` 已建立初版，WP0.4 将其由“负责 WP + 未开始”收口为严格四列与可执行判据）。
- **V3 §9 第 4 条（`:293`）**：“`CAPABILITY_SCOPE.md` 的解禁台账每条都有状态（已解禁/未解禁 + 原因）”。→ **全部满足**（8 行均以 `**未解禁** — ...` 开头并给出原因）。
- **V3 §3 四件套（`:69-87`）**：文档包未触碰产品代码与测试（无 cargo）；未提交 `proven_red.json` 与 `tools/gate_s/cases/WP0.4_*.json`，已在 `REPORT.md` §3/§5-7 显式声明“不适用”并给出 `0f8e5cc` 等价基线红命令（与 `LEAD_DECISIONS.md` D-006、D-008 对纯文档包的豁免口径一致）。

### 2.2 当前 `HEAD (23e8b48)` 上 `README.md` 与 `docs/CAPABILITY_SCOPE.md` 的来源归属

| 文件区域 | `5c59ec5`（WP0.4）引入 | 后续 WP 引入（至 `HEAD = 23e8b48`） | `HEAD` 核验结果 |
|---|---|---|---|
| `README.md:5-12` | 新增 `## 当前能力范围（Current Capability Scope）`（逐字引用 V3 §2.3 + tagline/Project Status 非承诺说明 + 链接 `CAPABILITY_SCOPE.md`） | **无修改**（逐字节一致） | 仍含 `参数化解析单件`（1 次）与 V3 §2.3 两行原文 |
| `README.md:17,19,20` | 未改动 | **WP-S13**（`756dc0a`, `e8a5d23`）删除 `75/82` 与 `175 Rust + 58 frontend + 51 Python`，插入 `<!-- AUTO:test-counts-inline -->`；Lead（`20354e0`, `b2cd361`）重生成为 **568 / 327** | `check.py` PASS |
| `docs/CAPABILITY_SCOPE.md:1-32` | 更新页眉基线/状态取值；§1 插入 V3 §2.3 **权威原文**；补充口径将 AP242 降调为“schema 尚未统一（OCCT=AP214）”；保留 5 条限制 | **无修改**（逐字节一致） | 注意：§1 第 22 行“AP214 / WP0.3 前”与第 28–30 行限制 2–4 在 `HEAD` 已成历史态（见 §4） |
| `docs/CAPABILITY_SCOPE.md:34-82` | 不存在 | **WP-S13**（`756dc0a`, `e8a5d23`）新增 `### 1.1 当前实测数字` 与 5 个 AUTO 块（`test-counts`, `gate-s-v1-baseline`, `gate-s-v1-full`, `gate-s-v2-baseline`, `gate-s-v2-full`）；Lead（`ee45f95`, `e0abf10`）刷新 `test-counts` 至 568 / 327 | `check.py` 5/5 AUTO 块一致 PASS |
| `docs/CAPABILITY_SCOPE.md:84-97` | 不存在 | **WP-S7**（`7c932bc`, `4aed0b8`）新增 `### 1.1b 空结果 / 零间隙 / 退化几何的判定口径` | 仅新增块，未改 §2 |
| `docs/CAPABILITY_SCOPE.md:102-159` | §2（8 行四列解禁台账 `S1`–`S8`）、§3（保留 4 行 + WP0.4 状态核对引注）、§4（保留 1–3 + 第 4 条改为“未解禁”+ 新增第 5 条四列校验）、页脚 | **无修改**（§2 至文件末与 `5c59ec5` 逐字节一致） | `check_ledger.py` 77/77 PASS（全文 WP 展开由 30 增至 32，0 未匹配） |

---

## ③ `REPORT.md` 逐项核查表

| 核查项 | `REPORT.md` 声称 | 独立核验实测（git / 脚本 / 文件） | 结论 |
|---|---|---|---|
| 基线与分支提交 | 基线 `master @ 0f8e5cc`，分支 `task/WP0.4`，纯文档包 | `49b56c5^ == 0f8e5cc`；`5c59ec5` 父提交 `0f8e5cc` 与 `49b56c5`；`49b56c5^{tree} == 5c59ec5^{tree}` | 一致 |
| 改动文件范围 | 仅 `README.md`、`docs/CAPABILITY_SCOPE.md`、`docs/evidence/waves/WP0.4/REPORT.md` | `git diff --name-only 0f8e5cc..5c59ec5` 恰好此 3 文件；`crates/**`、`tools/**`、`apps/**`、`Cargo.*`、`V3`、`register.json` 均 0 行改动 | 一致 |
| 改动行数（§4 表格） | `README.md` +9；`CAPABILITY_SCOPE.md` **+50 / −21**；`REPORT.md` +269 | `git diff --numstat 0f8e5cc..5c59ec5`：`README.md` **9/0**、`CAPABILITY_SCOPE.md` **41/21**、`REPORT.md` **269/0**（`--stat` 为 62 处变更，不是 50+21=71） | **小偏差（+50 实为 +41）** |
| README 新增位置与内容（§1, §2） | `README.md:5-12` 新增 `## 当前能力范围（Current Capability Scope）`；`grep -c "参数化解析单件" == 1`；第 10/12 行匹配 | `5c59ec5` 与 `HEAD` 均在第 5 行起为该小节，第 10 行为“它不是装配设计…”，第 12 行为链接说明；出现次数 = 1 | 一致 |
| V3 §2.3 逐字一致（§2 判据 1b） | 两行原文在 `README` 与 `CAPABILITY_SCOPE` 均为 `True` | 抽取 `NEXT_ROUND_PLAN_V3.md` §2.3 两行做精确子串比对：`README = True / True`，`CAPABILITY_SCOPE = True / True` | 一致 |
| §2 台账结构与 S1 字符数（§2 判据 0/2） | 8 行 × 6 列（竖线数 7），四列齐全；S1 长度 `cond=113/wp=13/when=57/st=139`、去粗体 `st=135` | 实测 8 行（`S1`–`S8`），6 列（`#`/`暂不支持（排除项）`/`解禁条件`/`对应 WP`/`措辞何时改`/`当前状态`）；S1 实测 `cond=113, wp=13, when=57, st=139, plain_st=135` | 一致 |
| `check_ledger.py` 结果（§2） | `77 项 PASS / 0 项 FAIL`；全文 WP 展开 30 个、未匹配 0 | 提取 `REPORT.md` 内嵌脚本在 `5c59ec5` 树运行：`exit=0, PASS=77, FAIL=0`，展开 30 个、未匹配 `[]`；在 `HEAD` 运行：`exit=0, PASS=77, FAIL=0`，展开 32 个（含后续新增的 `WP-S2`/`WP-S7`）、未匹配 `[]` | 一致 |
| V3 §4 WP 编号核对（§1, §2 判据 3） | V3 §4 加粗 WP = 46 个；台账 12 个、§2 段内 20 个引用全部命中，缺失 0 | 实测 V3 §4 加粗 WP = 46 个；`对应 WP` 列去重 12 个（`WP-D2,D4,I3,I5,I6,I7,I8,I9,K7,K8,K9,K11`）；§2 段内 `WP-[SIKDX]\d+` 去重 20 个（含 `D1,D6,I1,K1,S1,S6,X1,X2`），全部在 46 个 WP 内（缺失 0）；S1–S7 测试名均与 V3 §4 逐字一致 | 一致 |
| 改动前等价红证据（§3） | `0f8e5cc` 上 `参数化解析单件`=0、`未解禁`=0、`对应 WP`=0、`\| 未开始 \|`=8 | 对 `0f8e5cc` 复核：`0 / 0 / 0 / 8` 完全一致（注：§3 命令行写的 `master:` 指合并前的 `0f8e5cc`，现须显式指定 `0f8e5cc:`） | 一致 |
| 既有内容保留（§1, §4） | §1 限制 1–5、§3 缺陷表 4 行、§4 协议 1–3 原样保留 | `0f8e5cc` 与 `5c59ec5` 逐字节比对：三段均 `True` | 一致 |
| `register.json` D02/D03（§5-1） | `D02/D03` 的 `status_now: open`、`plan_task: null` | `5c59ec5` 与 `HEAD` 的 `docs/evidence/plan_audit/register.json` 均确认 `status_now="open", plan_task=null` | 一致 |
| README tagline 位置描述（§5-2） | “**首行**仍写「assembly/simulation toolkit」” | 实际在第 1 行为 `# AETHER-CAD`，该句位于第 **3** 行（首段副标题） | **小偏差（第 3 行误写为首行）** |
| 缺口披露（§5-4, §5-7） | §2 状态基于 `0f8e5cc`（46 个 WP 均未开工）；纯文档包不适用 Gate-S / `fixed/resolved/not_covered` | 与 `0f8e5cc` 时点 `docs/PHASE16_HANDOVER.md` 一致；不虚报 Gate-S 数字 | 诚实 |

---

## ④ 非阻塞发现与后续交接提示

### 4.1 WP0.4 自身小瑕疵（均不阻塞，留档备查）

1. **`REPORT.md:245` 改动统计笔误**：表内写 `docs/CAPABILITY_SCOPE.md` 为 `+50 / −21 行`，实测 `git diff --numstat 0f8e5cc..5c59ec5` 为 **`+41 / −21 行`**（共 62 行变更）。
2. **`REPORT.md:264` 行位措辞微误**：写“首行仍写「assembly/simulation toolkit」”，实为 `README.md:3`（首行是标题 `# AETHER-CAD`）。
3. **验证脚本未入仓**：`.scratch/check_ledger.py` 为未入仓临时文件，虽然全文已内嵌 `REPORT.md:128-211` 且可完整复跑通过，但仓库中 `tools/docs_gate/check.py`（WP-S13）目前只校验 AUTO 块、禁用旧自述、块外漂移数字与 D02 勘误，**尚未把 WP0.4 的“8 行四列台账 + V3 §4 WP 编号校验”并入长期门禁**。
4. **`CAPABILITY_SCOPE.md` §2 局部措辞沿袭**：`S1` 行“解禁条件”已细化为 3 项（`nurbs_patch_volume_matches_reference` + `tolerance_propagates_through_boolean` + Gate-S ≥3 条 NURBS 用例 PASS），但“措辞何时改”仍沿用 `0f8e5cc` 的“**两条**判据都绿后”；`S8` 行“措辞何时改”写“删去 0.03% 偏差提示”，而当前 `README.md` 与 `CAPABILITY_SCOPE.md` §1 正文中并未出现 `0.03%` 字样（该数字仅见于 `V3 §2.3` 排除表与 `S8` 行自身）。

### 4.2 当前 `HEAD (23e8b48)` 的状态漂移说明（非 WP0.4 过错，归 WP-X2 收口）

WP0.4 合并于 `2026-12-06 00:40`（`5c59ec5`，早于 `WP0.3`、`WP-S1..S13`、`WP-K*`、`WP-D*`、`WP-I*` 等实现包），其台账内容仅对当时的基线 `0f8e5cc` 负责（`REPORT.md` §5-4 已明确声明“不预测别人的进度”）。截至当前 `HEAD (23e8b48)`，由于后续已合并 WP 未回写 `docs/CAPABILITY_SCOPE.md` §1/§2/§3（`docs/PHASE16_PROGRESS_REPORT.md` §4/§10 已将其统一交由未开工的 **WP-X2** 收口），以下内容在 `HEAD` 上已过时、需提醒 **WP-X2** 集中更新：

1. **§1 第 22 行**（“OCCT 路径为 AP214 … WP0.3 前不得把两条路径合并称为 AP242”）：`WP0.3`（`85dd769` / `42a3eed`）已合并并实现双构建真 AP242，`WP0.3/REVIEW.md` 条件 C3 已指出该句在合并后需更新。
2. **§1 第 28–30 行**（限制 2–4 的 `WP-S2 修复前`、`WP-S1 修复前`、`WP-D1~D5 修复前`）：对应档 1 WP 均已合入 `master`。
3. **§2 解禁台账第 S2/S3/S5/S6/S7/S8 行的“当前状态”说明**：其中描述“无提交 / 未开工”的依赖或对应 WP（如 `WP-K7`、`WP-D4`、`WP-S6`、`WP-D2`、`WP-I3`、`WP-I5`、`WP-I6`、`WP-K11`）在 `HEAD` 上均已有合并提交（例如 `WP-I3`/`WP-I5`/`WP-I6` 已有实现合入，唯 `WP-K8/K9/I7/I8/I9` 仍未合入或未开始），需由 `WP-X1` 全量复跑 Gate-S 后交 `WP-X2` 逐行核定“已解禁 / 未解禁（附具体原因或残余缺口）”。
4. **§3 状态核对引注**：明确标注为 `（WP0.4，0f8e5cc）`，仅反映基线快照，待 WP-X2 一并刷新。

---

## ⑤ 实际执行的核验命令与结果摘要

> 本次审查全程未调用 `cargo`。

| # | 命令 | 关键输出摘要 |
|---|---|---|
| 1 | `git -C g:\newcad diff --numstat 0f8e5cc..5c59ec5` | `9 0 README.md` / `41 21 docs/CAPABILITY_SCOPE.md` / `269 0 docs/evidence/waves/WP0.4/REPORT.md`（仅 3 个文档文件） |
| 2 | `git -C g:\newcad diff 49b56c5..5c59ec5 --stat` | 空输出（树对象 `49b56c5^{tree} == 5c59ec5^{tree}`） |
| 3 | `git -C g:\newcad log --oneline 0f8e5cc..HEAD -- README.md docs/CAPABILITY_SCOPE.md docs/evidence/waves/WP0.4/` | 共 9 个提交：`49b56c5`（WP0.4）→ `756dc0a`/`e8a5d23`（WP-S13）→ `7c932bc`/`4aed0b8`（WP-S7）→ `ee45f95`/`20354e0`/`e0abf10`/`b2cd361`（Lead 数字块刷新） |
| 4 | `python g:\newcad\tools\docs_gate\check.py` | `EXIT=0`；`RESULT: PASS — 数字块/必需块 8/8，repo_check 2/2，D02 勘误判据 7/7，块外数字 2/2 干净，禁用旧自述 8/8` |
| 5 | 提取 `REPORT.md` 内嵌 `check_ledger.py` 于内存分别对 `5c59ec5` 与 `HEAD` 执行 | `5c59ec5`：`exit=0, PASS=77, FAIL=0`，全文 WP 展开 30/0；`HEAD`：`exit=0, PASS=77, FAIL=0`，全文 WP 展开 32/0 |
| 6 | 基线 `0f8e5cc` 等价红证据与逐段保留核查（Python 调用 `git show`） | `0f8e5cc` 上 `参数化解析单件`=0、`未解禁`=0、`对应 WP`=0、`\| 未开始 \|`=8；`§1 限制 1–5`、`§3 4 行`、`§4 规则 1–3` 与 `5c59ec5` 逐字节一致 |
| 7 | `CAPABILITY_SCOPE.md` `5c59ec5` vs `HEAD` 段落比对 | `§1`（`### 1.1` 之前）逐字节一致；`§2..EOF` 逐字节一致；`§1.1` 与 `§1.1b` 分别来自 `WP-S13` 与 `WP-S7` |
| 8 | `register.json` 与 `V3 §4` 核查（Python 脚本） | `register.json` `D02`/`D03` 在 `5c59ec5` 与 `HEAD` 均 `status_now="open", plan_task=null`；`S1`–`S7` 所引 9 个测试标识符全部存在于 `V3 §4` |
