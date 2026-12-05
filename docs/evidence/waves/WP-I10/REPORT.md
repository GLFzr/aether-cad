# WP-I10 报告（设计表 / 多配置，M10，档 2）

- 分支 `task/WP-I10`，基线 `92af7b5b0add84269c9bec23d3a12bd7353e6ac6`（创建 worktree 时的 master）
- 代码+测试提交：`dda1416d9144cfdb0dfcfe3934509757ac93e1c2`
- 合并 master（两次，均无冲突、均不碰本 WP 文件）：
  1. `17ebbe972352cc8d3dbc73c348753ea9a68efc7e` ← master `4aed0b8`（WP-S7 合并；`git diff --name-only 92af7b5 4aed0b8` 确认无重叠）；
  2. `58f130208b695732a5f2d2d189bbbcaa1b406a8d` ← master `73a61e8`（WP-S10 round 5 + W0/W1 证据；`git diff --name-only 4aed0b8 73a61e8` 确认无重叠，仅 `aether-mcp/tests/wp_s10_mcp_decompile.rs` 等测试/文档）。
- 环境：cargo 1.99.0、`-j 1`；target `G:/newcad/target/wt/WP-I10`；证据 `docs/evidence/waves/WP-I10/`（`proven_red.json` + `raw/*` + `probe_i10.py`）、Gate-S 草案 `gate_s_case_draft.json`、用例记录 `docs/evidence/gate_s/case_change_records/WP-I10.json`

## 1. 做了什么（逐条对应任务书动作编号）

1. **参数覆盖 API（aether-lang）**。`crates/aether-lang/src/evaluator.rs` 新增：
   - `validate_parameter_overrides(module, overrides)`：未知参数名 → `Err`（列出已声明参数）；非有限值 → `Err`；超出**显式声明**的 `@param(min/max)` → `Err`；错误文本与 WP-S6 的默认值校验路径同构（“override value ... outside the declared min/max ... @param min/max are enforced, refusing to evaluate an out-of-range value”）。裸 `param x = ...` 的合成界仍是 UI 提示，不强制（与 S08 一致）。
   - `parameter_env(module, overrides)`：先跑 S08 默认值校验（重名/默认超界），再按声明单位换算覆盖值（mm/cm/m/in/deg/rad…，与 `@param`、UI 滑块、`rewrite_param_value` 同一约定）。
   - `IncrementalDagEvaluator::evaluate_with_overrides(module, kernel, overrides)`：单配置求值入口；`evaluate()` 保持原语义（`&HashMap::new()` 委托）。覆盖值参与 `compute_step_hash`，不同配置的缓存键不同，不会互相复用几何。
2. **设计表 + 参数扫描（aether-mcp 新模块 `design_table.rs`）**。MCP 工具 `aether_parameter_sweep`（工具总数 25→26）：
   - 设计表：JSON 行对象 `[{"w":10,"h":20}, …]`、`{"columns":[...],"rows":[[...]]}`、`{"rows":[{...}]}`、或 CSV 字符串（首行 header）；
   - 参数范围：`{"w":[10,20,30]}` / `{"w":{"min":10,"max":30,"steps":3}}` / `{"w":{"min":10,"max":30,"step":5}}`，笛卡尔积按参数名排序的确定顺序展开；
   - 一次调用逐配置求值，每配置只返回摘要（`volume_mm3` / `surface_area_mm2` / `centroid_mm` / `bbox_*` / `density_kg_m3` / `mass_kg` / `step_count` / `is_watertight`），**不返回网格/快照**（`mesh_included=false` 明写）；默认上限 64 配置、硬上限 256，超限是显式错误而非静默截断；
   - 校验：空表 → `Err`；未知参数名（表定义缺陷）→ 整次调用 `Err`；单行值超界/非有限 → **该行自己的 `ok:false` + 原因，其余行继续求值**；`table` 与 `ranges` 同时给 → `Err`；
   - 扫描使用**私有 kernel**，不写 workspace（不改 active solid / 导出状态），`aether-app` 单测校验了 source/snapshots/final_handle 均为空。
3. **HTTP 面（aether-app）**。`POST /api/scan` 是同一工具的 HTTP 入口：批量跑完 → 200（坏行在 payload 内逐行报错）；空表 / 未知参数 / 无模型 / 非法 JSON → 400 + 明确 `error`；响应不含 MCP 文本信封。另加 2 条单测（`test_api_scan_returns_per_configuration_summaries`、`test_api_scan_rejects_requests_it_cannot_honour`）。
4. **Gate-S 用例草案 + case_change_record（不改 `tools/gate_s/**`）**。4 条 draft 用例（1 条 M 类能力 + 3 条 S 类诚实）+ 1 个**加性**断言提案 `sweep_summary`（读 `obs["mcp"][tool].result`，含逐配置体积闭式 oracle、逐行错误文本、`mesh_included=false`、能力缺失时 absent→UNKNOWN 的 fail-closed 规则）；`docs/evidence/gate_s/case_change_records/WP-I10.json` 记录“仅新增、不改任何既有断言/容差”，并说明加载器会先 fail-closed 要求先合入断言实现。
5. **证据可复跑**。`docs/evidence/waves/WP-I10/probe_i10.py` 只用出货入口（`aether-app --mcp-stdio` 与 `aether-app --serve` + `POST /api/scan`）采集 6 条 MCP 观察 + 6 条 HTTP 观察，保存到 `raw/gate_s_probe_mcp_stdio.json`、`raw/gate_s_probe_scan_http.json`、`raw/gate_s_probe_console.txt`。

## 2. 完成判据自检

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `design_table_drives_5_configs` 绿（一个模型 5 组参数 → 5 个不同体积，闭式解验证） | 5 passed / 0 failed / Exit 0；5 配置体积 16000/64000/192000/640000/2560000 mm³，逐配置相对误差 0（闭式 `w*80*h`，容差 1e-9）；mass=体积×7850e-9 kg（rel 1e-12）；bbox=[0,0,0]..[w,80,h]（1e-6）；`distinct_volume_count=5`；`mesh_included=false` | `cargo test -j 1 -p aether-mcp --test wp_i10_design_table` | 通过 |
| 2 | 加一条 `parameter_sweep_reports_errors_per_row`（坏行单独报错，不整批崩） | 4 行（2 好 2 坏）→ `config_count=4, ok_count=2, error_count=2`；坏行 1/3 各自带 S08 原因（点名 `'w'` 与 `min`/`max`），坏行之后的第 3 行仍求出 192000 mm³ | 同上 | 通过 |
| 3 | 两条都有 proven-red（基线 master 上红） | 基线 `92af7b5` 上 5 条测试全红（Exit 101，panic `Unknown MCP tool 'aether_parameter_sweep'`）：0 passed / 5 failed | 见 §3；`cargo test -j 1 -p aether-mcp --test wp_i10_design_table`（生产源 checkout 回基线） | 通过 |
| 4 | `cargo test -j 1 -p aether-mcp -p aether-app -p aether-kernel` 全绿；既有测试一个不少 | **176 passed / 0 failed / 40 个测试二进制 / Exit 0**（merge master 后）；`git diff 92af7b5..HEAD -U0` 无删除的 `#[test]`、无新增 `#[ignore]`；新增 11 条测试（4 模块单测 + 5 集成 + 2 HTTP 单测） | `cargo test -j 1 -p aether-mcp -p aether-app -p aether-kernel` | 通过 |
| 5 | 改动的 aether-lang 自身套件不回归 | **29 passed / 0 failed / Exit 0**（11+7+2+1+8） | `cargo test -j 1 -p aether-lang` | 通过 |
| 6 | 校验语义（任务书动作 3） | 未知参数名 → `Err`（列已声明参数）；超 `@param` min/max → `Err`（复用 S08 文案路径）；空表 → `Err`；单行超界 → 行级错误（批量继续）。出货二进制探针复核：`gate_s_probe_console.txt` | 单测 + `probe_i10.py` | 通过 |
| 7 | Gate-S 用例草案 + case_change_record，不改 `tools/gate_s/**` | `docs/evidence/waves/WP-I10/gate_s_case_draft.json`（4 条）+ `docs/evidence/gate_s/case_change_records/WP-I10.json`（加性、含 `sweep_summary` 断言语义与 fail-closed 规则）；`git status` 确认未改 `tools/gate_s/**` | —— | 通过 |
| 8 | fmt / clippy 绿 | `cargo fmt --all -- --check` Exit 0；`cargo clippy -j 1 -p aether-lang -p aether-mcp -p aether-app --all-targets -- -D warnings` Exit 0（`raw/fmt_check.txt`、`raw/clippy_default.txt`） | 见上 | 通过 |

关键命令输出摘录（merge master 后，`raw/full_suite_required_after_merge.txt`）：

```
$ cargo test -j 1 -p aether-mcp -p aether-app -p aether-kernel
... 40 个 test 二进制全部 "test result: ok. N passed; 0 failed; 0 ignored"
（合计 176 passed / 0 failed；Exit 0）

$ cargo test -j 1 -p aether-mcp --test wp_i10_design_table
running 5 tests
test design_table_drives_5_configs ... ok
test parameter_sweep_reports_errors_per_row ... ok
test parameter_ranges_expand_to_a_cartesian_product ... ok
test unknown_parameter_and_empty_table_are_explicit_errors ... ok
test sweep_on_an_empty_workspace_is_an_honest_refusal ... ok
test result: ok. 5 passed; 0 failed
```

出货入口实测（`probe_i10.py`，debug 版 `aether-app.exe`，merge 提交构建）：

```
design_table_5_configs  supported=True configs=5 ok=5 errors=0 distinct_vol=5 mesh=False
    volumes=[16000.0, 64000.0, 192000.0, 640000.0, 2560000.0] closed_form_tol_1e-9=True
bad_row_isolated        supported=True configs=4 ok=2 errors=2 mesh=False
    row 1: Parameter 'w': override value 5 is outside the declared min = 10 ...
    row 3: Parameter 'w': override value 500 is outside the declared max = 200 ...
empty_table_refused     jsonrpc_error: design table is empty: ...（不是成功返回 0 配置）
unknown_param_refused   jsonrpc_error: Unknown parameter(s) 'h': ... Declared parameters: w.
POST /api/scan: 200（5 配置）/ 200（坏行在 payload 内）/ 400（空表、未知参数、无模型、坏 JSON）
```

## 3. proven-red

基线 `92af7b5b0add84269c9bec23d3a12bd7353e6ac6`。协议同 WP-S6 批次 2：测试先写好；红跑时把 5 个被修改的生产源 checkout 回基线（新测试文件保留，测试只用基线已有的 `dispatch_mcp_tool` 公共 API，因此是**行为红**而非编译红），跑完恢复。全部 Exit 101。

| 用例 | 修复前输出摘要 | 证据 |
|---|---|---|
| `design_table_drives_5_configs` | `panicked: a valid sweep request must dispatch: "Unknown MCP tool 'aether_parameter_sweep'"` | `raw/proven_red_base_92af7b5.txt` |
| `parameter_sweep_reports_errors_per_row` | 同上（工具不存在，无逐行/批量语义可言） | 同上 |
| `parameter_ranges_expand_to_a_cartesian_product` | 同上 | 同上 |
| `unknown_parameter_and_empty_table_are_explicit_errors` | `panicked: the error must name the unknown parameter: Unknown MCP tool 'aether_parameter_sweep'` | 同上 |
| `sweep_on_an_empty_workspace_is_an_honest_refusal` | `panicked: a missing model is a refusal, not a protocol error: "Unknown MCP tool 'aether_parameter_sweep'"` | 同上 |

机器可读版：`proven_red.json`（每条含 commit/命令/退出码/摘要/红绿证据路径，另含 test_inventory 与 merge 后各套件计数）。

## 4. 影响面

| 文件 | 变更 |
|---|---|
| `crates/aether-lang/src/evaluator.rs` | +`validate_parameter_overrides` / `parameter_env` / `evaluate_with_overrides`（默认值校验与求值主循环重构，无行为变更） |
| `crates/aether-mcp/src/lib.rs` | +`pub mod design_table;` |
| `crates/aether-mcp/src/design_table.rs` | 新增：设计表/范围解析、逐配置求值、逐行错误、MCP 工具 dispatch（约 800 行含 4 条单测） |
| `crates/aether-mcp/src/tools.rs` | +工具规格 `aether_parameter_sweep` + dispatch 分支；`workspace_kernel_label` 提升为 `pub(crate)`；工具数断言 25→26（附理由注释） |
| `crates/aether-mcp/src/server.rs` | 工具清单断言 25→26 + 固定名集合加 `aether_parameter_sweep` |
| `crates/aether-mcp/tests/wp_i10_design_table.rs` | 新增 5 条集成测试（判据 2 条 + 范围展开/错误语义/空 workspace 3 条） |
| `crates/aether-app/src/server.rs` | +`POST /api/scan` 路由（约 50 行）+ 2 条单测 |
| `docs/evidence/waves/WP-I10/**` | 新增：`REPORT.md`、`proven_red.json`、`gate_s_case_draft.json`、`probe_i10.py`、`raw/*`（红/绿/fmt/clippy/出货探针） |
| `docs/evidence/gate_s/case_change_records/WP-I10.json` | 新增：Gate-S 加性用例记录 + `sweep_summary` 断言提案（未改 `tools/gate_s/**`） |

- **契约文件未改**（`aether-contracts`、`T15.0b_contract.md` 均未触碰；新工具/端点不改变既有契约字段）。
- **既有断言变更 2 处，均为工具清单精确计数 25→26**（不是放宽：计数仍是精确等值，且新工具名被固定进两处清单）。理由：MCP 工具清单本身就是公开契约，增加工具必须同步计数——与 WP-D1 把 24 改成 25 的既有做法一致（`tools.rs` 注释里保留了该历史），并在 `proven_red.json::test_inventory` 与本节记录。
- **既有测试一个不少**：`git diff 92af7b5..HEAD -U0` 中无删除的 `#[test]`、无新增 `#[ignore]`；新增测试 11 条。
- 未越界：`tools/gate_s/**`、`docs/evidence/gate_s/case_change_records/` 以外的 Gate-S 基线、其他 WP 的文件均未修改；`git diff` 范围见上表。

## 5. 未覆盖 / 风险 / 需要 Lead 决策

- **not_covered = 2**：
  1. **OCCT-feature 构建未实跑**：本 WP 代码只经 `WorkspaceKernel` 别名与 `GeometryKernelTrait` 层 API，理论上两构建同源；但验收命令是默认构建，`cargo test --features occt` 未在本 WP 的 target 上重建/运行（合并 master 后 WP-S7 的 occt 套件与 WP-I10 文件无重叠）。若 Lead 的合并门要跑 occt 套件，请以本 WP 的 `POST /api/scan` / MCP 工具两条新单测为关注点（OCCT 下 box 体积为数值积分，rel 1e-9 断言应按实测复核）。
  2. **未新增 DSL 设计表语法**：按任务书“DSL 或 JSON”选择 JSON/CSV 路线（`@param` 覆盖走 evaluator API），lexer/parser 未改。若后续 Gate-S 需要 `.aether` 内嵌 `design_table` 语句，属新 WP。
- **需要 Lead 决策 1 项**：Gate-S 草案里的加性断言 `sweep_summary` 需由 gate-fix 在 `tools/gate_s/model.py` 实现后才能把 4 条 draft 并入语料（当前直接加载会 fail-closed 报 unknown expectation key）；`case_change_records/WP-I10.json` 已给出完整断言语义与原始观测（`raw/gate_s_probe_*.json`），实现成本约 60 行。
- **风险（低）**：`aether_parameter_sweep` 每次调用新建私有 kernel；析构即释放，analytic/OCCT 两种 kernel 构造均为轻量结构体（未做长跑内存曲线，上限 256 配置内无泄漏路径）。
- **fixed / resolved / not_covered**：**fixed = 1**（M10 设计表/多配置/参数扫描能力做出且经闭式解 + 出货入口验证）；**resolved = 1**（register `M10` 由“coverage: none”变为有产品实现 + 单测 + 出货探针；Gate-S 计数待 `sweep_summary` 合入后再记）；**not_covered = 2**（同上：OCCT 构建实跑、DSL 内嵌设计表语法）。
