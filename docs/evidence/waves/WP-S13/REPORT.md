# WP-S13 报告（文档与自述数字，D02/D03）

- 基线：`master @ 5a64300`；分支 `task/WP-S13`；worktree `.worktrees/WP-S13`
- 范围：`docs/**`（正文文档）、`tools/docs_gate/**`（新建）、`docs/evidence/waves/WP-S13/**`（本报告与证据）
- 未改：产品代码（`crates/**`、`apps/**`、`Cargo.*`）、实测 JSON/台账（`docs/evidence/gate_s/*.json`、`docs/evidence/waves/W0|W1/**`）、`docs/evidence/plan_audit/register.json`
- Gate-S 用例映射：`C-AUDIT-D02-errata`（权威正文必须有勘误）、`C-AUDIT-D03-readme`（README 不得再自称 `75 / 82`）

## 1. 做了什么（逐条对应 V3 §4.2 WP-S13 的动作）

### 1.1 §12b 的 7 条勘误落正文（不是只在勘误表里记）

| # | 落点（2026-12-06 修订后行号） | 原文 | 改后 | 依据 |
|---|---|---|---|---|
| 1 | `docs/evidence/T15.0b_contract.md:397`（新增 `Contract v3.1 · D9.1`） | D9.1 表：`` `edge_polylines: Vec<f32>` \| `Mesh.edges: Vec<DVec3>`（NaN 分隔） \| f64→f32，保留 NaN 分隔 `` | **stride-7**：每 7 个数一条边 `[x1,y1,z1,x2,y2,z2, dense_edge_id]`；**禁止** NaN 进契约字段 | §12b #1：解析后端 / 契约自家 mock / GUI 三方都是 stride-7；钉住测试 `mesh_maps_to_the_contract_with_default_tessellation` |
| 2 | `docs/PHASE15_HANDOVER.md:345` + `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:352` | 「临时取边：用 T1 的 `topology::longest_top_edge_id`」 | **不许用**：它取全局最长边（盒上是 100 mm，切除 772.5666），验收值 618.0532894154 对应 **L=80** 的边，数学不相容；改确定性几何规则（顶面 `x=min_x` 的 80 mm 边） | §12b #2；T3 实测 `618.053289415349` |
| 3 | `docs/PHASE15_HANDOVER.md:354` + `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:317` | `And(EdgeParallel{[0,1,0]}, WithinSphere{[50,40,50], r=60})`「只罩住那一条」 | 改 `center=[0,40,50], radius=10.0`；并写明原示例会选中 **2 条**（`WithinSphere` 对边用中点距离） | §12b #3；T4 实测改后 1 条 |
| 4 | `docs/evidence/plan_review/CADRUM_API_SURVEY.md:692`（§3.3(b) 配方） | `n = n1+n2` 后 `probe = mid + n.normalize()*eps`；`convex = !contains(probe)` | **双探针**：`d = normalize(n1−n2)`，`contains(mid±d·eps)`；双双未命中=凸、双双命中=凹、一内一外=`Err` | §12b #4：`n1+n2` 方向对凸/凹都指向空腔（符号不可分）；T4 追加 `3bb2e41`，审查者 1439 角扫描 |
| 5 | `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:437`（T2m brief 测试 4） | `dihedral_angle_deg 对盒是 90°` | **270°**（外二面角 `180±bend`；90° 会让同一 DSL 在两后端凸凹语义相反） | §12b #5；解析后端 `brep.rs` 外二面角；钉住测试 `face_and_edge_metadata_are_populated` |
| 6 | `docs/evidence/T15.0b_contract.md:427`（新增 `Contract v3.1 · D15.5/D4.4`） | D15 第 5 条「空选择器必须 `Err`」 vs D4 第 4 条「封闭盒 `-2` 是 `Ok`(64384)」，未写优先级 | **公开 API 严格按 D15.5**（空选择器 `Err`）；D4.4 的封闭盒几何事实改用 `features.rs` 内部 `shell_core` 单元测试固定，不得为返回 64384 放宽公开 API | §12b #6；钉住测试 `features::tests::sealed_box_shell_with_two_mm_is_a_closed_hollow_body` / `…thirty_mm_collapses` / `empty_selector_is_an_error_not_a_silent_success` |
| 7 | `docs/evidence/T15.0b_contract.md:411`（新增 `Contract v3.1 · D7 第 5 条`）+ `docs/evidence/plan_review/CADRUM_API_SURVEY.md:710` | D7.5(b)：「对'非恰好两面相邻'的边返 `Err`」 | **1 邻面缝边 = `SmoothTangent`**（`Convex`/`Concave` 不选中它）；0 邻面仍 `Err`；两探针不一致 `Err` | §12b #7；解析后端 1 邻面分支早已是 `SmoothTangent`；逐字 `Err` 会让含缝边的体上整查询失败 → 折面圆角复活；钉住测试 `seam_edges_are_smooth_not_an_error` |

附带修正（同一勘误记录本身）：
- `docs/PHASE15_HANDOVER.md:943`：「权威文件本身有 **6** 处错误」→ **7** 处（§12b 表格本来就是 7 行）；
- §12b 表新增第 6 列「落正文（WP-S13）」，7 行逐条给出落点，避免以后又只在勘误表里记。

### 1.2 自述数字自动生成（禁止手写）

新建 `tools/docs_gate/`（纯 Python 3.12，无第三方依赖）：

| 文件 | 作用 |
|---|---|
| `evidence.py` | 只从已提交实测工件读数（测试名台账、Lead 台账、Gate-S JSON、gates.summary），派生事实并**交叉核对**；每个来源记 sha256 |
| `blocks.py` | 数字块注册表与渲染器；`<!-- AUTO:id -->…<!-- /AUTO:id -->` 标记解析（block/inline 两种排版）；Gate-S 文档类 `repo_check` 静态镜像；禁用旧自述清单 |
| `gen.py` | 从实测重写 AUTO 块（幂等；保留文件原有换行风格） |
| `check.py` | 门禁本体：块内容 == 实测渲染？必需块齐全？repo_check 通过？旧自述是否复活？PASS/FAIL + 逐行差异；`--json` 输出事实+证据 sha256 |
| `selftest.py` | 6 项负向对照（改坏数字 / 删块 / 坏标记 / 未注册块 / 重复块 / 旧 `75 / 82` 回写） |
| `acceptance.sh` | 一条命令重放本报告 §2 的全部证据（生成→PASS→JSON→负向对照 FAIL→恢复 PASS→selftest） |

数字块落点与内容（全部由脚本写入，无手写数字）：
- `README.md:19`：`AUTO:test-counts-inline` — 替换旧的 `175 Rust + 58 frontend + 51 Python tests`（旧数字既过期又不可核实）→ `默认构建 260 / OCCT 构建 194 Rust 测试（W1 台账 b29d38f；冻结基线 241 / 188，测试名缺失 0 / 0）`；
- `README.md:17`：删除误导性的装配级 `75 / 82` 表示统计（Gate-S `C-AUDIT-D03-readme` 判定原文为 LIE），改为"STEP 必须自称其表示；装配级比例不是能力统计、不再引用"；
- `README.md:20`：`7 parts` → `7 of the 82 built-in demo-assembly parts`，显式限定为**演示件**范围、不是用户模型统计；
- `docs/CAPABILITY_SCOPE.md:33` 新增 **§1.1 当前实测数字（自动生成，禁止手改）**：4 个块——`test-counts`（W0/W1 测试数与缺失/新增）、`gate-s-baseline`（fast 138 用例）、`gate-s-w1`（W1 fast）、`gate-s-full`（full 165 用例）。
- CAPABILITY_SCOPE §1 的能力声明与 5 条限制**一字未动**（WP0.4 已定稿）；README「当前能力范围」节语义未动。

### 1.3 未做的（防止越界）
- 未改任何实测 JSON/台账；未改产品代码；未删文档、未大段重写（diff 为 6 个既有文档 131+/27−，其余为新建）；
- 未接管 D03 的"工具名不副实（bundle/sheet metal/piping 宣称、decompile 名）"等**非数字**项，也未更新 CAPABILITY_SCOPE §2/§3 的 WP 状态（见 §5）。

## 2. 完成判据自检

| # | 判据（任务书） | 实测值 / 命令 | 结论 |
|---|---|---|---|
| 1 | `python tools/docs_gate/check.py` exit 0 且输出 PASS（无差异） | `RESULT: PASS — 数字块 5/5 一致，repo_check 2/2 通过，禁用旧自述 8/8 干净`；`check exit=0`（`docs_gate_acceptance.log:58-59`） | **通过** |
| 2 | 7 条勘误逐条：原文/改后/依据（文件:行号） | §1.1 表 7 行，全部为正文修订；`grep "勘误 #"` 命中 7 处修订点（handover ×2、plan ×3、survey ×2、contract v3.1 ×3 小节） | **通过** |
| 3 | 文档数字块与 `report_baseline.json` / `test_names_*.txt` 一致（脚本自动核对） | 块内容由 `gen.py` 渲染、`check.py` 逐行比对：测试数 W0=241/188（=台账行数）、W1=260/194（=台账行数、缺失 0/0、新增 +19/+6）；Gate-S baseline/full/W1 的 pass/refused/lie/S/unknown/ratio 全部取自对应 JSON 的 `counts`/`lie_count`/`lie_count_s`/`ratios`（JSON 见 `docs_gate_facts.json`，10 个证据源 sha256 在册） | **通过** |
| 4 | 故意改坏一个数字 → 脚本必须 FAIL（负向对照），恢复 | `CAPABILITY_SCOPE.md` 的 `260` 改 `261` → `RESULT: FAIL — 1 项不通过: AUTO:test-counts @ docs/CAPABILITY_SCOPE.md`，差异逐行打印（期望 260 / 文档 261），`check exit=1`；`gen.py` 恢复后 `check exit=0`（`docs_gate_acceptance.log:126-127, 180-181`） | **通过** |
| 5 | 附加：负向对照可复跑（不依赖人工改文件） | `python tools/docs_gate/selftest.py` → 6 项全被捕获，`selftest exit=0`（`…:192-193`） | **通过** |

复跑方式（一条命令重放以上全部证据）：

```bash
bash tools/docs_gate/acceptance.sh > docs/evidence/waves/WP-S13/docs_gate_acceptance.log 2>&1
# 完成后把日志规整为 LF（Windows Python 文本模式写 CRLF）；exit 0
```

## 3. proven-red / 对抗性变异（按 D-008 对文档/契约包的豁免）

本包没有"修复前跑红的可执行测试"，按 `LEAD_DECISIONS D-008` 用**对抗性变异证据**替代：

1. **修复前（基线 `5a64300`）Gate-S 实判**：`docs/evidence/gate_s/report_baseline.json` 中用例 `C-AUDIT-D03-readme` 的 verdict = **`lie`**
   （`README.md` 仍含 `75 / 82`）；修复后 `tools/docs_gate/check.py` 静态复算同一条 `repo_check` → `README.md not_contains '75 / 82' -> True`（PASS）。
2. **变异证据**（`docs/evidence/waves/WP-S13/docs_gate_acceptance.log` §4/§5）：
   - 变异：把 `docs/CAPABILITY_SCOPE.md` 的 `test-counts` 块中 `260` 改成 `261`（sha 前后可比对）；
   - 变红：`check.py` exit 1，FAIL 精确指向 `AUTO:test-counts @ docs/CAPABILITY_SCOPE.md`，并打印期望/文档差异；
   - 还原：`gen.py` 从实测重写 → exit 0，`260` 复原；
   - `selftest.py` 另证 6 类破坏（删块、坏标记、未注册块、重复块、旧自述回写、改数字）都会被捕获。
3. **D02 的"红→绿"**：`C-AUDIT-D02-errata` 的判据是"契约正文必须含勘误内容"；基线时它靠 WP0.1 的 `D17` 通过，但 §12b 的 7 条里只有 1 条（#7 的一半）真的落过正文。本包新增 `Contract v3.1`（D9.1/D7.5/D15.5 三处）+ 4 处非契约正文修订，把 7 条全部落正文；静态镜像判据 PASS。

## 4. 影响面

### 4.1 改动文件（`git diff --stat`）

```
 README.md                                          |  6 +--
 docs/CAPABILITY_SCOPE.md                           | 38 ++++++++++++++++
 docs/PHASE15_HANDOVER.md                           | 28 ++++++------
 docs/evidence/T15.0b_contract.md                   | 50 ++++++++++++++++++++++
 docs/evidence/plan_review/CADRUM_API_SURVEY.md     | 19 +++++---
 .../plans/2026-12-03-phase15a-occt-kernel.md       | 17 +++++---
 6 files changed, 131 insertions(+), 27 deletions(-)
```

新建：`tools/docs_gate/{evidence,blocks,gen,check,selftest}.py`、`acceptance.sh`、`README.md`、`.gitignore`；`docs/evidence/waves/WP-S13/{REPORT.md,docs_gate_acceptance.log,docs_gate_facts.json}`。

### 4.2 既有测试 / 实测数据
- **零改动**：`crates/**`、`apps/**`、`Cargo.*`、`docs/evidence/gate_s/*.json`、`docs/evidence/waves/W0|W1/**`、`register.json` 全部未动（`git diff --name-only` 可核；新目录之外无 `tools/` 改动）。
- **没有放宽/删除任何断言**。

### 4.3 是否触碰契约（需 Lead 注意）
**触碰了 `docs/evidence/T15.0b_contract.md`**，方式是在文末**追加** `## Contract v3.1` 三小节（D9.1/D7.5/D15.5），并加一行头部版本说明；**没有改写** D1–D16 与 v3 的任何正文（与 v3 同款"只增不改 + supersedes 点名"模式）。
理由与风险：V3 §5.2.3 写「不碰契约除非 WP 就是 WP0.1」，但 WP-S13 的动作明确要求「§12b 7 条勘误落正文」，其中 #1/#6/#7 的正文就在契约里；若不动契约，7 条只能落 4 条，D02 无法收口。**请 Lead 在 `LEAD_DECISIONS` 中追认这次契约正文追加**（建议记一条 D-0xx，并把 §5.2.3 的例外补成"文档勘误 WP 允许追加 supersedes 段"）。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **契约 v3.1 追加需追认**（见 §4.3）。若 Lead 不认可，回滚方式：删除 `T15.0b_contract.md` 的 v3.1 三小节与头部那一行即可，其余 6 条勘误不受影响。
2. **`docs/evidence/waves/W1/gates.summary` 是失败运行的残留**：它记 `TEST_OCCT=101`、`TESTNAME_MISSING_OCCT=188`，与 W1 测试名台账（194 条、缺失 0）矛盾；`check.py` 以**测试名台账**为准并打印 `[WARN]`（不阻断 PASS）。建议 Lead 在 W2 重跑 `gates.sh` 时刷新该文件（本 WP 不改实测台账）。
3. **测试数量块的时效边界**：块引用的是 **W1 台账（`b29d38f`）** 的 260/194；master 之后又合并了 WP-S3（新增测试），当前 HEAD 套件数**大于**该值。块内已显式写 commit，不冒充"HEAD 当前值"；W2 门禁后重跑 `gen.py` 即自动更新。
4. **`register.json` 的 D02/D03 仍是 `status_now: open`**：register 是审计台账（且其 title 字段存在 U+FFFD 编码损坏），本 WP 未改。建议 Lead 收口时把 D02/D03 置为 fixed + 指向本报告；另建议单开任务修 register 编码。
5. **CAPABILITY_SCOPE §2/§3 的 WP 状态过时**（如"46 个 WP 均未开工"在 W1 合并后已不成立、§3 举例的缺陷部分已修）——属 `WP-X2 能力声明重写` 的职责，本 WP 按红线只做数字与勘误，未改状态列。
6. **其余 `docs/*.md` 的历史数字未动**：`PHASE15A_REPORT` / `PHASE16_HANDOVER` / `AETHER_CAD_CAPABILITY_ASSESSMENT` 里的 241/188/25 等是其**标注了基线时点**的历史测量记录，不是当前自述；若 Lead 希望它们也随实测更新，可用同一 `tools/docs_gate` 加块（工具已支持任意文档）。
7. **README tagline "assembly/simulation toolkit" 与 §2.3「不是装配设计」的冲突**：`D-004` 已推迟到 WP-X2，本 WP 未碰。
8. **D03 的非数字部分**（工具名不副实：`bundle`/sheet metal/piping 宣称、decompile 名等）不在 WP-S13 动作内，未处理；建议归 WP-X2 或单开文档清理 WP。
