# Phase 16 Lead 台账（唯一权威进度记录）

> Lead 每完成一次合并 / 每波收尾追加一行。任何"完成了"以此文件 + 门禁日志为准。
> 基线：`0f8e5cc`（master，工作树干净），默认 241 / occt 188 测试，fmt/clippy 绿。
> 冻结测试名台账：`docs/evidence/waves/W0/test_names_{default,occt}.txt`（只允许增加，不允许减少）。

## 合并记录（按时间序）

| # | 分支 | WP | 合并后 HEAD | fmt | clippy | default | occt | 测试名缺失 | Gate-S lie | 备注 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | — | 基线 | `0f8e5cc` | 0 | 0 | 241 | 188 | 0 | 待 WP0.2 | 基线冻结 |
| 1 | task/WP0.4 | WP0.4 文档 | `5c59ec5` | 未跑（纯文档，`--name-only` 仅 3 个文档） | — | — | — | — | — | 审查：Lead 自查 diff 在 scope 内；独立 REVIEW 待文档批 |
| 2 | task/WP-S5 | WP-S5 拔模 | `604c0f5` | 待批跑 | | | | | | 审查 rev-s5：有条件可信（0 阻塞；条件 C1 Gate-S 用例→D-009、C2 批准留痕→D-001 已补） |
| 3 | task/WP-S1 | WP-S1 状态码 | `e915490` | 待批跑 | | | | | | 审查 rev-s1：可信（0 阻塞；破坏性验证 3 红 3 绿） |

**Gate-S 基线（WP0.2 产出，2026-12-06 00:39，HEAD `0f8e5cc` + tools 未提交）**：fast 138 用例，`pass=48 / refused=4 / lie=78 / unknown=8`，`lie_count=78`（其中 S 类 48），`fixed_ratio=0.3478`，`resolved_ratio=0.3768`，耗时 116 s（预算 360 s）。这是本轮唯一对照起点。

**W1 合并后 Gate-S（2026-12-06 01:08，HEAD `bd767e2`，二进制已重建）**：`pass=51 / refused=21 / lie=59 / unknown=7`，`lie_count=59`（S 类 30），`fixed_ratio=0.3696`，`resolved_ratio=0.5217`，耗时 104 s。变化：lie −19，refused +17，resolved +14.5pt（来自 S1 状态码诚实 + S5 拔模 + 契约 v3）。
**W1 门禁（HEAD `b29d38f`，日志 `docs/evidence/waves/W1/gates.log`）**：fmt=0 clippy=0 默认=260 passed/0 failed occt=194 passed/0 failed，测试名缺失 0（新增 19+6），`lie_count=59`。
> 坑：Gate-S 只读 `target/debug/aether-app.exe` 与 `target/occt-feat/debug/aether-app.exe`，**必须先重建二进制再跑**（本轮第一次跑用了旧二进制，lie 假性不变）。`gates.sh` 已内置重建步骤。

## 规则（Lead 自用）

1. 合并前置：`tools/lead_gate/gates.sh <wave>` 全绿 + 无记忆审查代理判定「可信/有条件可信且条件已满足」。审查不可信 → 不合并。
2. 合并方式：`git merge --no-ff task/<WP> -m "..."`，一次一个；合并后立即重跑门禁（脚本），红则 `git reset --hard HEAD~1` 回滚该合并并让原代理修。
3. 每个合并后：`git worktree remove .worktrees/<WP> --force; git branch -d task/<WP>; git worktree prune`。
4. Gate-S fast 每次合并跑（脚本 `--with-gate-s`），`lie_count` 只许降不许升；任何新增 LIE 视为该合并引入回归。
5. 报数三件套：`fixed` / `resolved` / `not_covered` 必须同时出现在每份报告中。
6. 遇以下情况停手上报用户：契约冲突、判据本身写错、同一 WP 三次修不过、不可行能力（需带证据的不可行结论）。

## 波次状态

| 波 | WP | 状态 |
|---|---|---|
| W0 | WP0.2 Gate-S、WP0.4 文档、WP0.1 勘误、WP0.3 AP242 | 进行中 |
| W1 | WP-S1、WP-S3、WP-S5、WP-S6、WP-K6、WP-D1 | WP-S3 已派 |
| W2–W7 | 见 V3 §7 | 未开始 |

## 已知环境约束（实测）

- RAM 31.8 GB 总量，实测可用仅 ~4 GB（其他进程占用）→ **同时 cargo 构建 ≤2，且尽量 1**；cargo 一律 `-j 1`，clippy `-j 2`。
- 磁盘 G: 610 GB 空闲；主树 `target/` 已 219 GB（debug 21.4 GB）。
- 无 `sccache`；无 `python3`（只有 python 3.12）；禁止 `tee|tail`（SIGPIPE）。
