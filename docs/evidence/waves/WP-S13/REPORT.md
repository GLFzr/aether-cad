# WP-S13 报告（文档与自述数字，D02/D03）

- 基线：`master @ 8fffb25`（含 gate-s v2 冻结 / WP-K3 / WP-S6 / WP-S10 / WP0.3），分支 `task/WP-S13`
- 范围：`docs/**`、`tools/docs_gate/**`（新建）、`docs/evidence/waves/WP-S13/**`、`docs/evidence/docs_gate/**`（新建）、根 `.gitattributes`、`.github/workflows/ci.yml`、`tools/lead_gate/gates.sh`（仅加一处 docs gate 调用与失败标记，Lead 已批准）
- 未改：产品代码（`crates/**`、`apps/**`、`Cargo.*`）、实测 JSON/台账（`docs/evidence/gate_s/*.json`、`docs/evidence/waves/W0|W1/**`）、`tools/gate_s/**`（冻结语料）、`docs/evidence/plan_audit/register.json`
- Gate-S 用例映射：`C-AUDIT-D02-errata`、`C-AUDIT-D03-readme`；7 条勘误的**强机器判据**在本包 `tools/docs_gate/errata_checks.json`（Gate-S 语料冻结，不改）

## 0. rev-2 修订（响应独立审查 rev-13：2 阻塞 + 3 重要，全部关闭）

| 审查项 | 问题 | 修复（rev-2） |
|---|---|---|
| **B1** CRLF | `core.autocrlf=true` 且无 `.gitattributes` → fresh checkout 的 `CAPABILITY_SCOPE.md` 是 CRLF，`check.py` 4 块全 FAIL 且 `gen.py` 认为"无变化"，Lead 主树不可复现 exit 0 | ① 所有文档按**字节读取后 CRLF→LF 归一**再比对（`blocks.normalize_newlines`/`read_doc`；`diff_text` 对"仅行尾不同"给明确提示）；② 新增根 `.gitattributes`（`*.md text eol=lf` + `tools/docs_gate/* text eol=lf`）；③ `acceptance.sh` 增加 CRLF 工作树步骤；④ `selftest.py` 增加 CRLF 正/负控制。验证见 §2 判据 5/6 |
| **B2** 数字过时/数据源 | 块绑定 W1 台账与 v1 report，合并瞬间即过期；Gate-S 已冻结 v2 却仍把 v1 当"验收基线" | 改为**单一数据源**：① 新建 `docs/evidence/docs_gate/test_counts.json`（`default/occt/source/updated_at`，Lead 每波更新）；② Gate-S 改读 `report_baseline_v2.json`/`report_full_v2.json`（v2 冻结 tag `gate-s/baseline-v2`）；③ 文档块**分两组**标注「修复前基线 v1」/「当前 v2 基线」，不再混；④ `evidence.py` 删除 W0/W1 台账与 v1-W1 硬编码路径，只读上述 6 个来源；⑤ 数字台账比 Gate-S 报告旧 → WARN |
| **M1** D02 判据太弱 | Gate-S `C-AUDIT-D02-errata` 只查 `"D17"`（恒真）；v3.1 契约对它的描述不实 | 新增 `tools/docs_gate/errata_checks.json`：**7 条勘误各一条**「文件 + 关键短语」判据，`check.py` 强制（`D02 勘误判据 7/7`）；同时修正契约 v3.1 里那句不实描述（`T15.0b_contract.md:395`） |
| **M2** 块外手写数字 | README 追加手写 `270/210` 仍 PASS | 新增 `tools/docs_gate/outside_numbers.json` + `check.py` 扫描：会漂移的数字（当前块的 case/pass/lie/S、`test_counts.json` 两值、历史值 241/188/260/194/59）在 AUTO 块外出现即 **FAIL**（README/CAPABILITY_SCOPE）；并修正 CAP §1.1 的"一律禁用"过度声明 |
| **M3** 未接 CI/门禁 | "CI 自动生成"名不副实 | `.github/workflows/ci.yml` 的 `scripts-check` 加 `python tools/docs_gate/check.py`；`tools/lead_gate/gates.sh` 加 `DOCS_GATE`（失败进 `GATES`/`ALL_GATES` 并写 `DOCS_GATE=1`） |
| M4 dirty 冒充干净 commit | v1/v2 报告 `repo_dirty=true` 却渲染"被测源码 `<commit>`" | dirty 时渲染 `被测源码 <commit>（工作树含未提交改动）` |
| M5 交叉核对硬编码 0 | W1 核对把期望缺失写死 0 | rev-2 已删除 W0/W1 台账交叉核对（单一数据源），该问题随之消失 |
| M6 D4.4 措辞不精确 | 把 64384 说成"D4.4 要求" | 改为"D4 **事实段**记录 64384；D4.4 决策是失败判据=塌陷/自交" |
| M7 D7.5 表漏 ≥3 邻面 | 只列 0/1/2 | 补 `≥3（非流形）→ Err`（与 `selector.rs` 实现一致） |
| M8 survey 残留错误阈值 | "`length<0.5` 两法向抵消" | 改为实测判据 `|n1−n2|≤1e-9` 或 `n1·n2>1−1e-9`（共面/180°）→ `SmoothTangent` |
| M9 D9.1 措辞不准 | 说"转换 `Mesh.edges`"，实现是重建 | 改为"从 `iter_edge()` 重新遍历重建 stride-7；契约只约束结果布局" |
| M11 acceptance 未 `-e`/不汇总 | 单步失败不影响退出码 | `acceptance.sh` 逐步记录 exit 并汇总，任何非预期 exit → `ACCEPTANCE: FAIL` |

未关闭/留待 Lead：M10（README 删除的 3 组历史统计数字属取舍，见 §5）、M12（`register.json` D02/D03 仍 open）、M13（W1 `gates.summary` 残留，已不再被读取）。

## 1. 做了什么（逐条对应 V3 §4.2 WP-S13 的动作）

### 1.1 §12b 的 7 条勘误落正文（不是只在勘误表里记）

| # | 落点（rev-2 后行号） | 原文 | 改后 | 依据 |
|---|---|---|---|---|
| 1 | `docs/evidence/T15.0b_contract.md:397`（新增 `Contract v3.1 · D9.1`） | D9.1 表：`` `edge_polylines`（NaN 分隔）→ 保留 NaN 分隔 `` | **stride-7**：每 7 个数一条边 `[x1,y1,z1,x2,y2,z2, dense_edge_id]`；**禁止** NaN 进契约字段（M9：结果布局约束，OCCT 侧从 `iter_edge()` 重建） | §12b #1；钉住测试 `mesh_maps_to_the_contract_with_default_tessellation`、`export_snapshot_works_for_an_occt_solid` |
| 2 | `docs/PHASE15_HANDOVER.md:345` + `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:352` | 「临时取边：用 T1 的 `topology::longest_top_edge_id`」 | **不许用**（它取全局最长 100 mm 边，验收值 618.0532894154 对应 **L=80** 的边，数学不相容）；改确定性几何规则（顶面 `x=min_x` 的 80 mm 边） | §12b #2；T3 实测 `618.053289415349` |
| 3 | `docs/PHASE15_HANDOVER.md:354` + plan`:317` | `WithinSphere{[50,40,50], r=60}`「只罩住那一条」 | 改 `center=[0,40,50], radius=10.0`；写明原示例会选中 **2 条**（对边用中点距离） | §12b #3；T4 实测改后 1 条 |
| 4 | `docs/evidence/plan_review/CADRUM_API_SURVEY.md:692` | `n = n1+n2` 单探针 | **双探针** `d = normalize(n1−n2)`，`contains(mid±d·eps)`：双双未命中=凸、双双命中=凹、不一致=`Err` | §12b #4；T4 追加 `3bb2e41`，1439 角扫描 |
| 5 | `docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md:437` | 盒 `dihedral = 90°` | **270°**（外二面角 `180±bend`） | §12b #5；`face_and_edge_metadata_are_populated` |
| 6 | `docs/evidence/T15.0b_contract.md:428`（v3.1） | D15.5 空选择器 `Err` vs D4 事实段封闭盒 `-2`=`Ok`(64384)，未写优先级 | **公开 API 严格按 D15.5**；D4 事实段的 64384 用 `features.rs` 内部 `shell_core` 单元测试固定 | §12b #6；`features::tests::sealed_box_shell_*`、`empty_selector_is_an_error_not_a_silent_success` |
| 7 | `docs/evidence/T15.0b_contract.md:411`（v3.1）+ `CADRUM_API_SURVEY.md:710` | D7.5(b)「非恰好两面相邻 → `Err`」 | **1 邻面缝边 = `SmoothTangent`**（`Convex`/`Concave` 不选中）；0 邻面 `Err`；≥3 邻面 `Err` | §12b #7；`seam_edges_are_smooth_not_an_error` |

附带修正：`docs/PHASE15_HANDOVER.md:943`「6 处错误」→**7 处**；§12b 表新增第 6 列「落正文（WP-S13）」，7 行逐条给出落点。
**机器判据**：`tools/docs_gate/errata_checks.json` 对 7 条各配「文件 + 关键短语」，`check.py` 逐条强制（M1）。

### 1.2 自述数字自动生成（禁止手写）

`tools/docs_gate/`（纯 Python 3.12，无第三方依赖）：`evidence.py`（单一数据源加载 + 自洽校验）、`blocks.py`（块注册/渲染/repo_check 镜像/勘误判据/块外数字扫描/CRLF 归一）、`gen.py`（幂等生成）、`check.py`（门禁本体，`--json` 出事实+证据 sha256）、`selftest.py`（11 项对照）、`acceptance.sh`（一条命令重放全部证据）、`errata_checks.json`、`outside_numbers.json`、`.gitignore`、`README.md`。

**数据源（单一，不混用）**：
- 测试数量 **只** 读 `docs/evidence/docs_gate/test_counts.json`（Lead 每波更新；当前 `default=262 / occt=197`，`source`/`updated_at` 写明来源与未复测事实）；
- Gate-S 修复前 v1 读 `report_baseline.json`/`report_full.json`；当前 v2 读 `report_baseline_v2.json`/`report_full_v2.json`（tag `gate-s/baseline-v2`，见 `FREEZE.md`）。

文档落点：
- `README.md:19`：`AUTO:test-counts-inline` → `默认构建 262 / OCCT 构建 197`（替代旧 `175 Rust + 58 frontend + 51 Python`）；
- `README.md:17`：删除误导性装配级 `75 / 82` 表示统计（Gate-S `C-AUDIT-D03-readme` 原判 LIE）；
- `README.md:20`：`7 parts` → `7 of the 82 built-in demo-assembly parts`（显式限定演示件范围）；
- `docs/CAPABILITY_SCOPE.md:33` **§1.1**：5 个块分成 `test-counts` + 「修复前基线 v1」（fast/full）+「当前 v2 基线」（fast/full）。

### 1.3 接入 CI 与 Lead 门禁
- `.github/workflows/ci.yml`（`scripts-check` job，Python 3.12 已有）新增 `python tools/docs_gate/check.py` 步骤；
- `tools/lead_gate/gates.sh` 新增 `hdr "DOCS_GATE"` / `python tools/docs_gate/check.py` / `res DOCS_GATE "$DOCS"`，并把 `DOCS` 并入 `GATES` 判定（失败 → `ALL_GATES=0`、脚本 exit 1）。

## 2. 完成判据自检

| # | 判据 | 实测值 / 命令 | 结论 |
|---|---|---|---|
| 1 | `python tools/docs_gate/check.py` exit 0 + PASS | `RESULT: PASS — 数字块/必需块 8/8，repo_check 2/2，D02 勘误判据 7/7，块外数字 2/2 干净，禁用旧自述 8/8`；`check exit=0`（`docs_gate_acceptance.log`） | **通过** |
| 2 | 7 条勘误逐条：原文/改后/依据 | §1.1 表 7 行；`errata_checks.json` 7 条机器判据全绿；修订点 `grep "勘误 #"` = handover ×2、plan ×3、survey ×2 + 契约 v3.1 ×3 小节 | **通过** |
| 3 | 数字块 == 实测（脚本自动核对） | 块内容由 `gen.py` 从 `test_counts.json` + v1/v2 JSON 渲染，`check.py` 逐行比对；`--json` 记录 6 个来源 sha256；v1/v2 两组分别标注，无混用 | **通过** |
| 4 | 改坏一个数字 → FAIL；恢复 → PASS | `CAPABILITY_SCOPE` 的 `262`→`263`：`FAIL — AUTO:test-counts`（逐行期望 262 / 文档 263），`exit 1`；`gen.py` 恢复后 `exit 0` | **通过** |
| 5 | **CRLF 工作树必须 PASS（B1）** | fresh checkout 字节（CRLF）下 `check.py exit 0`；`acceptance.sh` §6；`selftest.py`「CRLF 文档字节应通过」「CRLF+改坏数字被捕获」 | **通过** |
| 6 | `git checkout -- .` 后仍 PASS | ① 当前 worktree：`rm README.md docs/CAPABILITY_SCOPE.md && git checkout -- …` 重物化后 `check.py exit 0`；② 全新 worktree（`git worktree add --detach HEAD`）：checkout 字节 LF（`.gitattributes` 生效）→ `check.py exit 0`；③ 同一 fresh worktree 强制 CRLF（58/142 行）→ 仍 `check.py exit 0`。证据 `docs/evidence/waves/WP-S13/docs_gate_crlf_fresh.log`（`bash tools/docs_gate/crlf_fresh_check.sh` 可复跑） | **通过** |
| 7 | 块外手写漂移数字被抓（M2） | README 追加 `260/194` → `FAIL 块外自述数字 @ README.md`；`selftest.py` 第 7 项 | **通过** |
| 8 | D02 强判据（M1） | 删除 `Contract v3.1` 短语 → `FAIL D02 勘误 errata-1`；`selftest.py` 第 8 项 | **通过** |
| 9 | 接入 CI + Lead 门禁（M3） | `ci.yml` 新增 docs gate 步骤；`gates.sh` 输出 `DOCS_GATE` 且并入 `ALL_GATES` | **通过（静态接线，CI 未实跑）** |

复跑：`bash tools/docs_gate/acceptance.sh`（逐步 exit 汇总，任一非预期即 `ACCEPTANCE: FAIL`）。

## 3. proven-red / 对抗性变异（按 D-008 文档/契约包豁免）

1. **修复前 Gate-S 实判**：`report_baseline.json` 中 `C-AUDIT-D03-readme` verdict = **`lie`**（README 仍含 `75 / 82`）；修复后静态复算同一 `repo_check` → `not_contains '75 / 82' -> True`（PASS）。
2. **变异证据**（`docs/evidence/waves/WP-S13/docs_gate_acceptance.log`）：
   - 改 `262`→`263` → `check.py exit 1`，FAIL 精确指向 `AUTO:test-counts`，打印期望/现状；`gen.py` 重写 → `exit 0`；
   - CRLF 工作树 → `check.py exit 0`；CRLF + 改数字 → `exit 1`；
   - `selftest.py` 11 项对照（3 正控制 + 8 负控制：改数字、CRLF+改数字、删块、坏标记、未注册块、重复块、旧 `75 / 82` 回写、块外手写数字、删勘误短语）全部按预期。
3. **D02 的"红→绿"**：Gate-S `C-AUDIT-D02-errata` 只查 `D17`（恒真，弱）；本包围 7 条勘误各建独立机器判据（`errata_checks.json`），并修正契约里对该用例的不实描述——D02 的正文修订由这 7 条判据持续守护。

## 4. 影响面

### 4.1 改动文件
- 既有文档：`README.md`、`docs/CAPABILITY_SCOPE.md`、`docs/PHASE15_HANDOVER.md`、`docs/evidence/T15.0b_contract.md`、`docs/evidence/plan_review/CADRUM_API_SURVEY.md`、`docs/superpowers/plans/2026-12-03-phase15a-occt-kernel.md`；
- 新建：`tools/docs_gate/**`（9 个文件）、`docs/evidence/docs_gate/test_counts.json`、`docs/evidence/waves/WP-S13/**`；
- 接线（Lead 已批准）：根 `.gitattributes`、`.github/workflows/ci.yml`、`tools/lead_gate/gates.sh`；
- **零改动**：`crates/**`、`apps/**`、`Cargo.*`、`docs/evidence/gate_s/*.json`、`docs/evidence/waves/W0|W1/**`、`tools/gate_s/**`（冻结语料）、`register.json`。

### 4.2 既有测试 / 实测数据
- 没有放宽/删除任何断言；没有改任何实测 JSON/台账。

### 4.3 是否触碰契约
在 `T15.0b_contract.md` **文末追加** `## Contract v3.1`（+头部一行版本说明），**未改写** D1–D16 与 v3 正文（同 v3 的"只增不改 + supersedes 点名"模式）。理由：WP-S13 动作要求「§12b 7 条勘误落正文」，其中 #1/#6/#7 的正文在契约里。**请 Lead 追认**；回滚方式：删 v3.1 三小节与头部那一行，其余 4 条勘误不受影响。

## 5. 未解决 / 风险 / 需要 Lead 决策

1. **契约 v3.1 追加需追认**（§4.3）。
2. **`test_counts.json` 当前 262/197 是 Lead 给定值，未由 cargo `--list` 复测**：本机审查期间有 3 个 cargo 并存（超"同机 ≤2 构建"），故未抢占构建。`source` 字段已如实标注；**合并/W2 门禁时请用实测覆盖本文件并重跑 `gen.py`**（届时 262/197 之下的 `check.py` 会自动红→gen 后绿，这正是门禁该有的行为）。
3. **Gate-S v2 报告自身 `repo_dirty=true`**：文档块渲染为「被测源码 `78b17e3`（工作树含未提交改动）」，不冒充干净 commit（M4）。
4. **CI 未实跑**：`ci.yml` 新增步骤只做静态接线验证；ubuntu runner 的 `python` 与本地 3.12 行为一致（脚本无第三方依赖、显式 UTF-8）。
5. **README 删除的 3 组历史统计数字**（`7,352 PCURVE / 3,437 SURFACE_CURVE / 239 SEAM_CURVE`、`58 frontend`、`51 Python`）：理由是无已提交的实测台账可自动核对（M10 提示的信息取舍，请 Lead 确认）；`BANNED_LITERALS` 保证它们不会无声回归。
6. **`register.json` D02/D03 仍 `status_now: open`**（审计台账，本 WP 未改；且其 title 有 U+FFFD 编码损坏）。建议 Lead 收口时回填 fixed + 指向本报告（M12）。D03 的非数字项（工具名不副实等）仍归 WP-X2。
7. **CAPABILITY_SCOPE §2/§3 的 WP 状态过时**（如"46 个 WP 均未开工"已不成立）——属 `WP-X2 能力声明重写`，本 WP 按红线只做数字与勘误。
8. **W1 `gates.summary` 残留**（`TEST_OCCT=101` 等）不再被 `docs_gate` 读取（单一数据源），无需处理；W2 重跑 `gates.sh` 时会自然刷新。
