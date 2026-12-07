# Phase 16 Lead 台账（唯一权威进度记录）

> Lead 每完成一次合并 / 每波收尾追加。任何"完成了"以此文件 + 门禁日志为准。
> **续接指引**：先读本文件 → `docs/evidence/waves/LEAD_DECISIONS.md` → `git log --oneline -15` → `git worktree list` → `tools/lead_gate/gates.sh <wave>`。
> **最新权威状态见文末「第五轮续跑（2026-12-07）」**；上文表格为历史留存。

## 基线
- 起点：`0f8e5cc`（master，工作树干净），默认 **241** / occt **188** 测试，fmt/clippy 绿。冻结测试名台账 `docs/evidence/waves/W0/test_names_{default,occt}.txt`。
- Gate-S v1（修复前，`tested_source_commit=0f8e5cc` 冻结二进制）：fast 138 cases，`pass=49 / refused=4 / lie=81→78 / unknown=7`（gate-fix 发现删了 3 条 LIE 用例，v2 已恢复）。
- Gate-S v2（返工后，HEAD dca095a，`tested_source_commit=78b17e3`）：fast **141 cases**，`pass=67 / refused=2 / lie=60 / unknown=12`，`lie_count=60`（S 类 30），`refused_m_class_count`>0 单列不计 resolved，`fixed_ratio=0.475`，`resolved_ratio=0.489`，127 s。tag `gate-s/baseline-v2`。

## 合并记录（续）

| # | 分支/提交 | WP | HEAD | 备注 |
|---|---|---|---|---|
| 10 | task/WP-S6 | WP-S6 | `615782c` | rev-s6 有条件可信→3 阻塞已修（ledger 15 行/记录/P2 负 height）；lang 77/mcp 31/occt 80 |
| 11 | task/WP0.3 | WP0.3 AP242 | `85dd769` | rev-03 可信；vendor cadrum 补丁；两构建 AP242 + 往返 1e-16 |
| 12 | task/WP-K1 | WP-K1 选择器 | `035969a` | rev-k1 可信（0 阻塞）；D7.7 v3；A10/R05 各半 |
| 13 | task/WP-S2 | WP-S2 表示诚实 | `1db3c0a` | rev-s2 有条件可信→5 条收尾已修；库层诚实（产品出口待 S12） |
| 14 | task/WP-S13 | WP-S13 文档门禁 | `7d0ed2d` | rev-13 有条件可信→CRLF/数据源/负控已修；docs_gate 接入 ci+lead gate |
| 15 | task/WP-K6 | WP-K6 变换 | `3330e66` | 3/3 判据绿；契约 v3.2 只增不改（D-017）；AutoKernel 路由已追认（D-020） |
| 16 | task/WP-D1 | WP-D1 质量惯量 | `d6d4eca` | rev-d1 有条件可信→B1/B2/B3 已修；mass 3.14kg rel0；惯量 rel 3.5e-10 |
| 17 | task/WP-S10 | WP-S10 轮4 | `30b9899` | 重名参数不再发射 DSL（诚实拒绝）；decompiler 8/mcp 32 绿 |
| 18 | task/WP-I4 | WP-I4 ubuntu | `0b5bcb2` | rev-i4 有条件可信→D-021/ledger/proven_red/顶层键已处理；WSL 262/262、Windows 9/9 |
| 19 | gate-s 返工 | WP0.2 | `4dcf2a3` | rev-02b 有条件可信→D-018 两字段/记录/fail-open 已修；W2 fast pass92/refused9/lie29/unknown13（S-lie12） |
| 20 | 门禁 | W2b | `92af7b5` | **ALL_GATES=1**：clippy/docs_gate/default/occt 全 0；测试名缺失 0；+89/+54 新测试 |

## 当前 Gate-S 权威数字（W2 fast，`docs/evidence/gate_s/report_w2_fast.json`，HEAD `7d0ed2d` + bins stable）
`total=143 pass=92 refused=9 lie=29 unknown=13`（S-lie 12），required-rejection 27 → `fixed_ratio=0.6434`，`fixed_ratio_strict=0.4545`，`resolved_ratio=0.7063`。
基线对照：v1 修复前 lie=81（S-lie 48）；v2 W1 lie=60（S-lie 30）。
> 硬门要求 S 类 lie=0；当前 12 条 S-lie 是剩余 S 类缺陷（S11/S12/S07/S08 等），由后续 WP 消除。

## 合并记录（续 2）

| # | WP | HEAD | 审查 | 备注 |
|---|---|---|---|---|
| 21 | WP-S13 文档门禁 | `7d0ed2d` | rev-13 有条件可信→修 | CRLF/数据源/负控；docs_gate 接入 ci+lead gate |
| 22 | WP-K6 变换 | `3330e66` | — | 契约 v3.2（D-017）、AutoKernel 路由（D-020） |
| 23 | WP-D1 质量惯量 | `d6d4eca` | rev-d1 有条件可信→修 | mass 3.14kg rel0；惯量 rel 3.5e-10；平台/文档一致（D-021 前身） |
| 24 | WP-S10 轮4/5 | `30b9899`,`73a61e8` | rev-s10 有条件可信 | 重名拒绝发射；occt 特性 per-backend pin |
| 25 | WP-I4 ubuntu | `0b5bcb2` | rev-i4 有条件可信→修 | WSL 262/262；平台分档 fixture（D-021）；ledger 17 行 |
| 26 | WP-S7 | `4aed0b8` | rev-s7 有条件可信→修 | occt 负值不再被回退掩盖；校验类 Err 不回退 |
| 27 | WP-S12 | `fe48a35` | rev-s12 可信→修 | part_name 两后端 + IGES 实体；B-J 残余如实记账 |
| 28 | WP-I5 | `851f8ee` | rev-i5 可信→P1/P2 修 | 离线内嵌 UI + sha256 完整性；workspace 362 tests |
| 29 | WP-I10 | `9af3f97` | rev-i10 0 阻塞→修 | 设计表/扫描 + 非盒 oracle |
| 30 | WP-K4 | `e306129` | rev-k4 有条件可信 | 逐边可行性预检；D-023/D-024（产品接线缺口记 K5） |
| 31 | WP-S8 | `084826a` | rev-s8 有条件可信 | A06/A07/A08 三通道；D-028 口径 |
| 32 | WP-S11 | `2b6ecbe` | rev-s11 可信有条件 | 2 体=2 shell；**S11 不关闭**（two-let 残余） |
| — | 待合并 | — | — | WP-K2（等 rev-k2 delta 签字）、WP-S4（审查判不可信→修复中）、WP-S9（P1 误报→修复中）、WP-D3（在跑） |

## 合并记录（续 3，2026-12-06 下半场）

| # | WP | HEAD | 审查 | 备注 |
|---|---|---|---|---|
| 33 | WP-S9 | `67224f2` | rev-s9 终审 可信 | P1/P1′ 假阳性两轮修复（几何证据判据）；M25 无关 |
| 34 | WP-D2 | `92d26d4` | rev-d2 有条件→P1/P2 修 | part/mate/BOM + 单件路径拒绝装配 DSL（防静默丢声明） |
| 35 | WP-D3 | `c75b893`,`3bc575f` | rev-d3 终审 可信 | BVH 窄相 + 包含判定 + 0.5mm 负例 |
| 36 | WP-K10 | 待合并（重审中） | rev-k10 **不可信**（ORIENTED_CLOSED_SHELL 缺 `*` → OCCT 读回崩溃） | 已修 + 真实 reparse 测试；等重审签字 |
| 37 | WP-K5 | `0c4c9f2` | rev-k5 有条件通过 | **OCCT 默认化 + 六通道 + D17 接线 + 契约 v3.4**；H1 自愈 LIE 待 follow-up |
| 38 | WP-I1 | `7da123e`,`79b76c8` | rev-i1 终审 可信 | TNP 持久 id + 身份校验（宁可丢失不错绑）|
| 39 | WP-I6 | `f47acd3` | rev-i6 有条件→修 | 63 件标准件；M25 partial 记账 |
| 40 | WP-I3 | `3e489d2` | rev-i3 有条件→修 | DOF/机构/装配树 crate 层；M16 仍 open（缺产品接线 I3b）|
| 41 | WP-K6/D1/I4/I5/I10/S8/S11/S12/S13 | 见前 | 已审 | — |

## Gate-S 权威基线（v3，2026-12-06 12:45，tag `gate-s/baseline-v3`）
**v3 fast（157 结果）**：`pass=114 / refused=8 / lie=25 / unknown=10`，S-lie=**9**，required-rejection=30，`fixed_ratio=0.726`，`fixed_ratio_strict=0.535`，`resolved=0.777`。
**按构建拆分**：analytic 25 lie / **default(产品默认 OCCT) 0 lie / occt 0 lie**。
**v3 full（184 结果）**：pass=125 / refused=9 / lie=38 / unknown=12（early freeze; 该 full 采于 K5 前口径，X1 将重跑）。
**9 条解析 S-lie 映射**：S2（B-C-fillet / C-LEAD-1 / S16-truncate）、S4（S01-r20 / fillet_too_big）、S7（huge_dim / comments_only）、S11（unused_solid_dropped / two-let）。
**裁决 D-034**：硬门以**产品默认构建**为准（0 S-lie）；解析模式 9 条逐条披露、不得声称清零。

## 测试规模
默认(产品 OCCT) 约 **486+**；analytic 约 **241+147**；occt crate 套件 315。`docs_gate/test_counts.json` 每波门禁后由 Lead 更新（最近 486/315，下次 gates 后刷新）。

## 合并记录（续 4，2026-12-06 15:00-16:00）

| # | WP | HEAD | 审查 | 备注 |
|---|---|---|---|---|
| 42 | WP-K10 | `ee474c4` | rev-k10 复审 有条件可信 0 阻塞 | STEP 实体语法修复 + 真实 reparse witness |
| 43 | WP-K5 follow-up | `4482858` | — | 自愈 no-op 诚实 + OCCT 进程串行化（flake 修复）+ 报告订正 |
| 44 | WP-S4 | `1d2ad9b` | rev-s4b 终审 **可信** | 资格化体积带 + R40 结构证据；B1 假阳性闭环 |
| 45 | (gate 修复) | `c85be59`,`b2cd361` | — | shell "collapse" 文案回归修复；README 数字块 |
| 46 | WP-D5 | `ce63ed1` | rev-d5 有条件可信→C1 已修 | STEP 导入走 OCCT 权威；NIST 5 件 vs CATIA V5 参考 |
| 47 | WP-I3 | `3e489d2` | rev-i3 有条件可信→修 | DOF/机构/装配树（crate 层）|
| 48 | WP-I6 | `f47acd3` | rev-i6 有条件可信→修 | 63 件标准件；M25 partial |
| — | 待合并 | — | — | WP-D4（角度约定修复中）、WP-K7（审查中）、WP-K11（在跑）、WP-D6（新派）|

## 收尾计划（2026-12-06 17:00 起）
1. 在跑：WP-K11（修复 1 行 cfg + M20 partial 记账）、WP-D6（DXF/IGES 导入）、WP-I2（公差/GD&T/PMI）、WP-K8（NURBS）、WP-I7（钣金）。
2. K8 合并后：派 **K9**（全局容差体系）、**I8**（齿轮/螺纹）。K9 合并后：派 **I9**（FEA）；若不可行 → 带证据的不可行结论（允许，须进 CAPABILITY_SCOPE）。
3. 全部合并后：**X1** = Gate-S `--full` 两真实构建（analytic + default OCCT）→ `report_final.json`；**X2** = README + CAPABILITY_SCOPE 8 条解禁台账逐条状态 + `docs/PHASE16_REPORT.md`（fixed/resolved/not_covered 三数 + 两组 lie 数 + 测试数）。
4. 最终验收（HANDOVER §6.3 六条）逐条核对：46 WP 有 REPORT+REVIEW、档 1 判据全绿且产品默认 S-lie=0、档 2/3 全部执行或带证据不可行、台账每条有状态、report_final 与报告一致、测试全绿且 W0 241/188 名不丢。
5. 已知深度缺口（须在报告如实列）：解析模式 9 条 S-lie（D-034）、R02/R03 端到端未接线、M16 产品接线（I3b）、S09 部分产品接线、M25 轴承/焊缝、M17 OCCT-owned 六通道 501（契约 D9/D10）、K4 估算器 bbox 代理。

## 门禁现状（最近一次全绿 @ 3e489d2 前后）
default(occt) / analytic / occt crate 三套测试均可编译通过；W4b 的 occt crate 失败为 chassis scratch 目录 flake（单独重跑通过）。最终 X1 门禁在无并发代理时跑。




## 剩余 WP（未开工/在跑）
在跑：S4（修复）、S9（修复）、D3（实现）、K2（待签字）。
未开工：K5（关键路径）、K7、K8、K9、K10、K11、D2、D4、D5、D6、I1、I2、I3、I6、I7、I8、I9、X1、X2。
依赖：K5 ← K1✓K2✓K3✓S12✓；D2 ← D1✓D3；D4/D5 ← K5；K11 ← S4；S11 残余 ← 多体句柄（需契约）；K10 ← S11✓（多壳）; I1 ← S11✓；I6/I3 ← D2；K7 ← K5；K8 ← K7；K9 ← K8；I7 ← K7+D4；I2 ← D4；D6 ← D5；I8 ← K8；I9 ← K9；X1/X2 ← 全部。



| # | 分支/提交 | WP | HEAD | 备注 |
|---|---|---|---|---|
| 0 | 基线 | — | `0f8e5cc` | 241/188 冻结 |
| 1 | task/WP0.4 | WP0.4 文档 | `5c59ec5` | 纯文档；无独立 REVIEW（见待办） |
| 2 | task/WP-S5 | WP-S5 拔模 | `604c0f5` | rev-s5 有条件可信 0 阻塞 |
| 3 | task/WP-S1 | WP-S1 状态码 | `e915490` | rev-s1 可信 |
| 4 | task/WP0.1 | WP0.1 契约 v3 | `cf30668` | rev-01 有条件可信；4 小缺陷已修（`e9bd294`） |
| 5 | WP0.2 gate-s 提交 | WP0.2 仪器 | `bd767e2`,`b29d38f`,`5a64300` | rev-02 抓出 2 阻塞 → gate-fix 返工中（未完成） |
| 6 | task/WP-S3 | WP-S3 凸性 | `29ec799` | rev-s3 有条件可信 0 阻塞；fixture 2 值重采 + 台账（D-011） |
| 7 | task/WP-K3 | WP-K3 生命周期/预算 | `78b17e3` | rev-k3 有条件可信；C1 已修（命名判据绑集成路径）；kernel+occt 测试绿 |
| 8 | task/WP-S10 | WP-S10 反编译诚实 | `dca095a` | rev-s10 有条件可信；轮 3 修跨 WP 交互（pocket→boolean_subtract）+ 新 pin + ledger |
| 9 | fmt/门禁修复 | — | `b29d38f` | fmt=0 clippy=0 默认 260/0 occt 194/0，测试名缺失 0 |
| — | docs 合并 | LEAD_DECISIONS/LEDGER/W1 | 随各合并 | |

**已合并但缺独立 REVIEW**：WP0.4（docs）。**待合并（分支已交付/审查中）**：WP-S6、WP-D1、WP-S7、WP-K1、WP0.3、WP-S13、WP-I4、WP-S2。

## 各 WP 状态（权威）

| WP | 实现 | 审查 | 合并 | 备注 |
|---|---|---|---|---|
| WP0.1 | ✅ | ✅ rev-01 有条件可信 | ✅ | contract v3 + v3.1 附录待 S13 |
| WP0.2 | ✅ 初版 | ⚠️ rev-02 有条件可信（2 阻塞） | 部分（tools 已入） | **gate-fix 返工中**：恢复 3 用例/status 断言/M 类 refused/重跑 v2/tag |
| WP0.3 | ✅ | rev-03 进行中 | ❌ | 真 AP242 成功（vendor cadrum 补丁）；待合并 |
| WP0.4 | ✅ | 缺独立审查 | ✅ | 文档包；补 REVIEW 待办 |
| WP-S1 | ✅ | ✅ rev-s1 可信 | ✅ | |
| WP-S2 | ✅ 6/6 | rev-s2 进行中 | ❌ | D17 库层诚实；snapshot 接入待 S12 |
| WP-S3 | ✅ | ✅ rev-s3 有条件可信 | ✅ | 166 边修前 79 错→0 错；fixture 重采 |
| WP-S5 | ✅ | ✅ rev-s5 有条件可信 | ✅ | 1.5°/2° 双验 |
| WP-S6 | ✅+扩 | ✅ rev-s6 有条件可信（3 阻塞） | ❌ | wp-s6 修台账冲突/记录/P2 |
| WP-S7 | ✅ | rev-s7 进行中 | ❌ | S02/S15 |
| WP-S10 | ✅ 轮3 | ✅ rev-s10 有条件可信 | ✅ | A09 + MCP 接线 + 确定性 |
| WP-K1 | ✅ | rev-k1 进行中 | ❌ | 2/2；A10 另一半归 K2、R05 另半需契约 v4 |
| WP-K3 | ✅ | ✅ rev-k3 有条件可信 | ✅ | C1 修；C2 R02/R03 端到端未接线（记缺口） |
| WP-D1 | ✅ 9/9 | rev-d1 进行中 | ❌ | mass 3.14kg rel 0；惯量 rel 3.5e-10；解析 None 诚实 |
| WP-S13 | ✅ 4/4 | rev-13 进行中 | ❌ | docs_gate + 7 条勘误 + 数字块自动生成 |
| WP-I4 | 进行中 | — | ❌ | WSL Ubuntu 实跑 CI |
| WP-K2/S4/S8/K6/S11/K10/D2/D3/D4/D5/I1/I2/I3/I5/I6/I7/I8/I9/I10/K5/K7/K8/K9/X1/X2 | 未派/未开工 | — | — | 见 V3 §4 与 §7 依赖序 |

## 关键环境事实
- RAM 31.8GB 总/16GB 可用；G: 541GB 空闲；主树 target 219GB（debug 21.4GB）。
- **Gate-S 只读 `target/debug/aether-app.exe` 与 `target/occt-feat/debug/aether-app.exe`，必须先 `cargo build -p aether-app` 两构建再跑**（gates.sh 已内置）。
- 构建加速：worktree 先 `robocopy G:\newcad\target\debug → <私有target>\debug`（约 40s），再编 workspace crate 即可（实测省 8-10 min）。
- 本机只有 `python`；禁止 `tee|tail`；cargo 一律 `-j 1`；并发构建 ≤3。
- 遗留坑：Gate-S 运行中会被并行 cargo 重建二进制污染（gate-build 已加二进制快照+sha 校验；Lead 跑门禁时尽量不同时构建）。

## 待办（Lead）
1. gate-fix 交付后：提交 tools/gate_s 返工 + 重跑门禁；把 WP0.3 的断言 patch 并入 v2 之后。
2. 审查回来即合并：S2/S7/K1/D1/S13/0.3；S6 修完后合。
3. 派 WP-K2（含 A10 top_k 另一半）、WP-S4（S2 合后）、WP-K6（S6 合后）、WP-S8（S2 合后）、WP-I10（D1 合后）、WP-I5。
4. W0/W1 REPORT.md（`docs/evidence/waves/W0/REPORT.md`、`W1/REPORT.md`）。
5. 后续波次按 V3 §7：W3 (S8/S9/S10/S12/S13/K2/K4/K5)、W4 (D2/D3/D4/D5/K11)、W5 (I1/I2/I4/I6/I10/K10)、W6 (K7/K8/K9/I3/I5/I7/I8/I9/D6)、W7 (X1/X2 + PHASE16_REPORT)。

---

# 第五轮续跑（2026-12-07）

## 已合并（实现完成、独立审查进行中）

| # | 分支 | WP | 合并提交 | 规模 | 证据 | 审查 |
|---|---|---|---|---|---|---|
| 49 | task/WP-I2 | WP-I2 公差/GD&T/PMI | `b659d03` | +7804/-16 / 10 commit | REPORT + proven_red + gate_s draft + case record + product 证据齐 | rev-i2（在跑） |
| 50 | task/WP-D6 | WP-D6 DXF/IGES 导入 | `86e688f` | +9542/-11 / 6 commit | REPORT + proven_red + gate_s draft + case record + 8 fixtures + raw 日志齐 | rev-d6（在跑） |
| 51 | task/WP-I7 | WP-I7 钣金 | `3f463bf` | +3004/-59 / 7 commit | REPORT + proven_red + case draft + raw 齐（附 WP-S4 回归线索，已由 `567fba7` 修复） | rev-i7（在跑） |

## 本轮在跑
- 门禁 **W6**（三分构建，master @`3f463bf`），日志 `docs/evidence/waves/W6/`。
- **WP-K8**（NURBS 控制网）：分支 `task/WP-K8` tip `0a1107f`，代码 2399 行已就绪，缺 REPORT/proven_red/gate_s draft/case record → wp-k8 续跑补齐（D-037）。
- **WP-K9**（全局容差体系，档 3）：impl-k9 已派。
- **WP-I9**（B-Rep 网格 FEA，档 3）：impl-i9 已派。
- 补审查：WP-K2/K4/K6（rev-bf1）、WP-S8/S11（rev-bf2）。

## 后续顺序
1. K8 证据齐 → 合并 → 跑门禁；随后派 **WP-I8**（齿轮/螺纹/螺旋，档 3，需 K8 曲面）。
2. K9/I9 交付 → 独立审查 → 合并 → 门禁。
3. **WP-X1**：Gate-S `--full` 两个真实构建（analytic + 产品默认 OCCT）→ `report_final.json`；同时修覆盖缺口（产品默认构建当前只覆盖 7/63 register 条目，需把 K 类/产品能力用例映射到 default 构建，否则 X1 的 negative-control 台账不达标）。
4. **WP-X2**：README + `docs/CAPABILITY_SCOPE.md` 8 条解禁台账逐条状态 + `docs/PHASE16_REPORT.md`（fixed/resolved/not_covered + 两组 lie 数 + 测试数）。
5. §6.3 六条逐条最终核对（含 X1/X2 自己的 REPORT+REVIEW）。

---

# 第五轮收口（2026-12-07 完成）

## 最终 master 状态（权威）

- **HEAD `1447702`**；本地 tag：`gate-s/baseline-v4` = `f6f0d67`（`tools/gate_s` tree 与 HEAD 一致）。
- **W8 门禁 `ALL_GATES=1`**：`FMT/CLIPPY_DEFAULT_OCCT/CLIPPY_ANALYTIC/DOCS_GATE/TEST_DEFAULT_OCCT/TEST_ANALYTIC/TEST_OCCT_CRATES` 全 0；测试名台账 178/63/188 零缺失（`docs/evidence/waves/W8/gates.summary`）。
- **Gate-S final（`docs/evidence/gate_s/report_final.json`）**：total 303；产品默认 family 138/15/**15 lie**/8、**S 类 lie = 0 → 硬门 PASS（D-034/D-046）**；解析 89/9/19/10、S 类残余 2（披露不清零）；`fixed=0.749175`、`strict=0.534653`、`resolved=0.828383`；register 覆盖 60/63（产品默认）/56/63（解析）/union 63/63；负向对照 157 条/59 register。
- **测试数**（`test_counts.json`）：default 819 / occt 471 / analytic 644（W8 `--list` + K9 round-2 新增 1 条 occt-gated 测试）。
- **46 个 WP 全部有 REPORT + 独立 REVIEW**（返工包 S8/K8/K9/I2/I9/K6/I8 均复审转"可信"或条件已满足）；收口返工包 WP-SLIE 审查 PASS。

## 本轮合并序列（补充）

| # | 分支/提交 | 内容 | HEAD |
|---|---|---|---|
| 52 | task/WP-SLIE | 产品默认 S 类 lie 修复（S15/S02 显式拒绝 + S11 多体聚合，契约 v3.8 D21） | `b3dc303` |
| 53 | task/WP-I8 | 齿轮/螺旋/螺纹真 B-Rep（契约 v3.9 D22），判据 rel 8.8e-7 | `a881a35` |
| 54 | task/WP-X1 | Gate-S final full + 覆盖修复 + 负向对照 + FREEZE_v4 | `5ee652a` |
| 55 | task/WP-X1 (W7/W8) | 门禁证据 + analytic clippy 卫生 + 测试数 | `87c5c7c` / `0ed1893` |
| 56 | task/WP-K9 round-2 | N1 草案 export 步 + 单面缝合运行时测试 | `2367779` |
| 57 | task/WP-I8 review fixes | 草案断言/螺纹 bbox 事实/契约编号 | `4d85cc8` + 复审 `ede3808` |
| 58 | task/WP-X2 | 能力声明重写 + PHASE16_REPORT + 机器化判据 5 | `1447702` |

## 与 §6.3 六条判据的对齐

1. 46/46 REPORT+REVIEW：✅（`docs/PHASE16_REPORT.md` §3 矩阵）
2. 档 1 判据全绿 + S 类 lie=0：✅（W8 全绿；Gate-S 产品默认 S-lie=0，解析 2 条披露）
3. 档 2/3 全部执行或带证据不可行：✅（18 项 not_covered 全带证据与替代方案）
4. CAPABILITY_SCOPE 8 行有状态：✅（6 已解禁含限定 / S1 进行中 / S8 未解禁）
5. report_final 四数与报告一致：✅ 机器化（`check_final_consistency.py` PASS）
6. 测试全绿 + 178 名不缺：✅（W8 台账 178/63/188 零缺失）

## 过程教训（写入交接）

- 门禁红必须先分诊"集成问题 vs 产品缺陷"：本轮 W6 两红均为集成问题（fixture CRLF、occt 测试未按 feature 门控），W7 唯一红为 lint 卫生。
- 覆盖不足会让"硬门通过"变成假象（D-039/D-034 教训）：D-034 的 0 是 7/63 覆盖造成的；真实覆盖后修出 6 条产品 S-lie 才归零。
- 所有 freeze 声明必须与最终报告交叉核对（F1/F2 教训：§3 语料哈希与 §5 阈值文字曾自相矛盾）。
