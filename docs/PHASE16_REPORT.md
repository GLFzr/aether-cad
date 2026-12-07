# Phase 16 收口报告（NEXT_ROUND_PLAN_V3 · 46 个工作包）

> 本报告是本轮**唯一权威结论**：逐条对应 `docs/PHASE16_HANDOVER.md` §6.3 的六条终点判据。
> 所有数字来自仓库内已提交的实测产物（门禁 `docs/evidence/waves/*/gates.summary`、Gate-S `docs/evidence/gate_s/report_final.json`、
> 测试数 `docs/evidence/docs_gate/test_counts.json`、各 WP 的 `docs/evidence/waves/<WP>/REPORT.md` 与 `REVIEW.md`），不手写推断。
> 判据未达标的地方一律写 **未达标** 与原因，不用"基本完成"之类措辞掩盖。

## 0. 一句话结论

- **46 个工作包全部有实现交付物与独立无记忆审查**；三条构建（产品默认 OCCT / 纯解析 analytic / OCCT crate 套件）的 fmt、clippy、测试、测试名台账全绿。
- **Gate-S 诚实性仪器在真实覆盖下重测**：硬门按 D-034/D-046 口径以**产品默认构建的 S 类 lie** 为准；解析模式残余逐条披露。
- 仍**未达标**的项：见 §1 判据表里标 ❌ 的行（具体数字与原因以最终 Gate-S/门禁产物为准，本报告在收口时填入）。

## 1. HANDOVER §6.3 六条验收判据逐条状态

| # | 判据 | 状态 | 证据 / 说明 |
|---|---|---|---|
| 1 | V3 §4 的 46 个 WP 全部有 `REPORT.md` + `REVIEW.md`，审查判定"可信"或"有条件可信且条件已满足" | **TBD_FINAL** | 见 §3 交付矩阵；"有条件可信"的 WP 其条件在当前 master 上是否已满足，逐条列在矩阵"审查"列 |
| 2 | 档 1 完成判据全绿，且 `lie_count == 0`（S 类） | **TBD_FINAL** | Gate-S `report_final.json`：产品默认 S-lie 见 §4；解析残余单列 |
| 3 | 档 2/档 3 的 WP 全部执行完毕（不可行须有带证据的不可行结论 + 替代方案 + 写进能力声明） | **TBD_FINAL** | 见 §3/§5；FEA 无产品通道（D-044）、NURBS/容差/钣金的 not_covered 均写进 `docs/CAPABILITY_SCOPE.md` |
| 4 | `docs/CAPABILITY_SCOPE.md` 的解禁台账每条都有状态 | **TBD_FINAL** | 8 行逐条状态见该文件 §2；S8 仍未解禁（无 ≤0.005% 实测证据） |
| 5 | Gate-S `report_final.json` 的四个数与 `docs/PHASE16_REPORT.md` 叙述一致 | **TBD_FINAL** | 本报告 §4 与 `report_final.json` 由 `tools/docs_gate` 的 AUTO 块机器比对 |
| 6 | 默认 241 + occt 188 + 新增测试全绿，既有 178 测试名一个不少 | **TBD_FINAL** | 门禁 W7：`TESTNAME_MISSING_OCCT_IN_DEFAULT=0`、`TESTNAME_MISSING_ANALYTIC_178_IN_ANALYTIC=0`、`TESTNAME_MISSING_OCCT_CRATE_63_IN_DEFAULT=0`（口径见 D-040） |

> 说明：本报告在"最终门禁 W7 + 最终 Gate-S full"产出后，把 TBD_FINAL 全部替换为实测数字；替换前的每一个 TBD 都不算完成。

## 2. 交付方式与三条构建语义（D-032/D-041）

| 构建 | 命令 | 语义 | 门禁检查 |
|---|---|---|---|
| 产品默认（shipped） | `cargo test -j 1 --workspace` | `aether-app` 默认 features 含 `occt`，即 OCCT 产品构建 | 188 occt 名 ⊂ 默认；63 个 OCCT crate 名 ⊂ 默认 |
| 纯解析（analytic） | `cargo test -j 1 --workspace --no-default-features`（`CARGO_TARGET_DIR=G:/newcad/target/analytic`） | 无 OCCT 的库路径 | 178 个解析基线名（= W0 241 − 63 OCCT crate 名）⊂ analytic |
| OCCT crate 套件 | `cargo test -j 1 -p aether-app -p aether-kernel -p aether-kernel-occt --features occt` | OCCT 后端专项 | 独立跑绿 |

- 测试一律 `RUST_TEST_THREADS=1`（OCCT 并发 flake 已由 `OcctProcessGuard` + 串行化消除）。
- 门禁脚本 `tools/lead_gate/gates.sh <wave>`；测试名台账口径见 `docs/evidence/waves/W0/BASELINE.md` 的 D-040 勘误节。

## 3. 46 个工作包交付矩阵

> "审查"列取自各 WP 的 `docs/evidence/waves/<WP>/REVIEW.md`（独立无记忆代理）；"待复审/待审查"表示本轮修复后的复审尚未落盘，收口时更新。
> 报告链接：`docs/evidence/waves/<WP>/REPORT.md`（逐包五段：目标与范围 / 实现要点 / 证据 / 诚实边界 fixed-resolved-not_covered / 结论）。

TBD_MATRIX

## 4. Gate-S 诚实性测量：修复前 → 最终

### 4.1 版本沿革

| 版本 | 用例数 | 被测源码 | pass | refused | lie | S 类 lie | unknown | 说明 |
|---|---|---|---|---|---|---|---|---|
| v1（修复前，tag `gate-s/baseline`） | 138 | `0f8e5cc` | 49 | 4 | 78 | 48 | 7 | 仪器缺陷被审查抓出（删 3 条 LIE 用例等），返工 |
| v2（门禁返工后，tag `gate-s/baseline-v2`） | 141 | `78b17e3` | 67 | 2 | 60 | 30 | 12 | `fixed_ratio`/`resolved_ratio` 单列 M 类 refused |
| v3（K5 后三分构建，tag `gate-s/baseline-v3`） | 157 | `7da123e` | 114 | 8 | 25 | 9 | 10 | 首次按构建拆分；但产品默认只覆盖 7/63 register（D-039 缺口） |
| **final（本轮收口）** | TBD_CASES | TBD_COMMIT | TBD | TBD | TBD | TBD | TBD | 产品能力用例真实跑到产品默认构建后的最终测量 |

### 4.2 最终四数（硬门口径）

TBD_FINAL_NUMBERS

### 4.3 S 类 lie 的去向（逐条）

- **产品默认构建**：期望 0（若不为 0 则判据 2 未达标，不得收口）。
- **解析构建（库级非默认路径）**：逐条列出 case id / register id / 负责 WP / 状态（修复 / 披露 / 残余），不得声称清零（D-034）。
- v3 已知的 9 条解析 S-lie 映射（S2/S4/S7/S11 相关）在最终测量里逐条给出最新 verdict。

### 4.4 负向对照台账

`docs/evidence/gate_s/negative_controls.json`：每个被覆盖 register 条目至少 1 条负向对照（旧构建实测红 / preserved 二进制现跑 proven-red），条数 ≥ 覆盖条数；无法构造行为对照的 6 个 register（M08/M17/M22/M25/R04/D02）在 `gaps` 里逐条给出理由与加强建议（M17/M25 属契约/范围决议、其余按"只增不减"加强后重测）。

## 5. 未覆盖项与已知缺口（not_covered 汇总，如实披露）

1. **解析模式残余**：analytic 构建的 S 类 lie（逐条见 §4.3），产品默认不掩盖。
2. **R02/R03 请求级预算**：库层 wall-clock 预算 + 部分结果/错误语义已交付，产品端到端接线未完成。
3. **M16 装配/机构产品接线**：crate 层 DOF/机构可用并审查，产品 HTTP/MCP 入口仍为旧硬编码运动学。
4. **M17 OCCT-owned 句柄六只读通道**：按契约 D9/D10 单向桥设计返回 unsupported（501 语义），非静默错误。
5. **M20 性能**：同轴多孔与长特征链达标；圆盘多孔族仍超目标（失败用例保留在 WP-K11 报告）。
6. **M25 工业件**：轴承按包络件交付，无焊缝/结构分析。
7. **圆角可行性估计**：`estimate_max_safe_fillet_radius` 是 bbox/跨度代理，不是严格 rolling-ball 证明。
8. **S09 产品级自愈接线**：部分可行圆角 warning 通道在 crate 层打通，产品级仍有残余。
9. **库级能力无产品通道**：B-Rep 网格 FEA（D-044）；缝合无 HTTP/MCP 入口（WP-K9 not_covered 7）。
10. **钣金**：仅单直折弯展开；多折弯连续链/变半径/回弹/角部让位不在范围（WP-I7 not_covered）。
11. **NURBS**：SSI/通用修剪/偏置/Class-A/周期节点/多片拼接不在本轮范围（WP-K8 not_covered）。
12. **容差体系**：OCCT 逐实体容差与逐缝记账受 `cadrum` API 限制不可得（报告 `accounting=unavailable`，不填 0 谎报）。
13. **齿轮/螺纹**：以 WP-I8 报告为准（TBD_I8）。
14. **S8 解禁条件未达**：多特征链独立 STL 积分 ≤0.005% 无实测证据（台账保持未解禁）。
15. **Gate-S 覆盖**：D02/D03/M23 三个 register 无产品构建可观测证据（构造性），M21 为台账类；均已在 `coverage_triage.md` 披露。

## 6. 数字一致性与可复现

- 测试数单一数据源：`docs/evidence/docs_gate/test_counts.json`（Lead 每波门禁实测覆盖），`tools/docs_gate/check.py` 必须 PASS。
- Gate-S 最终四数：`docs/evidence/gate_s/report_final.json`；本报告 §4 与它由 AUTO 块机器比对（`tools/docs_gate/gen.py` 的 `gate-s-final` 块）。
- 测试名台账：178 / 63 / 188 三份（`docs/evidence/waves/W0/`），门禁每次校验零缺失。
- 复现命令：
  ```bash
  bash tools/lead_gate/gates.sh W7                      # 三分构建门禁
  python tools/docs_gate/check.py                        # 文档数字门禁
  python tools/gate_s/run.py --full --builds analytic,default \
      --json docs/evidence/gate_s/report_final.json      # Gate-S 最终测量
  ```

## 7. 过程记录

- 本轮经历 **4 次平台级中断**（约 40–90 分钟一次），另有 2 次多代理同时掉线；每次靠"小步 commit"保住成果，从断点续跑，无工作丢失（丢失的只有两次运行中的长日志，已重新采集）。
- 关键合并门禁事件：W6 抓到两个集成缺陷（WP-D6 fixture 被 `core.autocrlf` 转 CRLF、`aether-kernel-occt` 测试未按 feature 门控），W6b/W6c 修复后 W6d 首次 `ALL_GATES=1`（此前自 W2b 后门禁一直为红，已由 D-041 诚实更正）。
- 覆盖缺口事件：X1 的 pilot 实测证明"D-034 产品默认 S-lie=0"是 7/63 覆盖造成的假象；真实覆盖下产品默认 S-lie=6，退回修复（D-046），修复后重测。
- 决策日志：`docs/evidence/waves/LEAD_DECISIONS.md`（D-001…D-046）；合并台账：`docs/evidence/waves/LEAD_LEDGER.md`。

## 8. 结论

TBD_CONCLUSION
