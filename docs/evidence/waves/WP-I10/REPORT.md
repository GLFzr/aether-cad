# WP-I10 报告（设计表 / 多配置，M10，档 2）

- 分支 `task/WP-I10`，基线 `92af7b5b0add84269c9bec23d3a12bd7353e6ac6`（创建 worktree 时的 master）
- 代码+测试提交：`dda1416d9144cfdb0dfcfe3934509757ac93e1c2`（初版）；`e074749`（审查整改：非盒判据 + 文案）
- 合并 master（三次，均无冲突；WP-I5/WP-S12 只碰了本 WP 也改的 `app/server.rs`/`mcp/tools.rs` 的不同区域，`ort` 自动合并，合并后在合并树重跑门禁）：
  1. `17ebbe972352cc8d3dbc73c348753ea9a68efc7e` ← master `4aed0b8`（WP-S7）
  2. `58f130208b695732a5f2d2d189bbbcaa1b406a8d` ← master `73a61e8`（WP-S10 round 5）
  3. `2a77a16cca8d7c4d9b9a0db0cb3a7588a4aaaae1` ← master `fe48a35`（WP-I5 UI 预构建 + WP-S12 STEP/IGES 元数据；审查 ④-0 要求）
- 环境：cargo 1.99.0、`-j 1`；target `G:/newcad/target/wt/WP-I10`；证据 `docs/evidence/waves/WP-I10/`（`proven_red.json` + `raw/*` + `probe_i10.py`）、Gate-S 草案 `gate_s_case_draft.json`、用例记录 `docs/evidence/gate_s/case_change_records/WP-I10.json`、审查报告 `REVIEW.md`

## 1. 做了什么

1. **参数覆盖 API（aether-lang）**。`crates/aether-lang/src/evaluator.rs` 新增：
   - `validate_parameter_overrides(module, overrides)`：未知参数名 → `Err`（列出已声明参数）；非有限值 → `Err`；超出**显式声明**的 `@param(min/max)` → `Err`；错误文本与 WP-S6 的默认值校验路径同构（“override value ... outside the declared min/max ... @param min/max are enforced”）。裸 `param x = ...` 的合成界仍是 UI 提示，不强制（与 S08 一致）。
   - `parameter_env(module, overrides)`：先跑 S08 默认值校验（重名/默认超界），再按声明单位换算覆盖值（mm/cm/m/in/deg/rad…，与 `@param`、UI 滑块、`rewrite_param_value` 同一约定）。
   - `IncrementalDagEvaluator::evaluate_with_overrides(module, kernel, overrides)`：单配置求值入口；`evaluate()` 保持原语义（委托给空覆盖集）。覆盖值参与 `compute_step_hash`，不同配置的缓存键不同，不会互相复用几何。
2. **设计表 + 参数扫描（aether-mcp 新模块 `design_table.rs`）**。MCP 工具 `aether_parameter_sweep`（工具总数 25→26）：
   - 设计表：JSON 行对象 `[{"w":10,"h":20}, …]`、`{"columns":[...],"rows":[[...]]}`、`{"rows":[{...}]}`、或 CSV 字符串（首行 header）；
   - 参数范围：`{"w":[10,20,30]}` / `{"w":{"min":10,"max":30,"steps":3}}` / `{"w":{"min":10,"max":30,"step":5}}`，笛卡尔积按参数名排序的确定顺序展开；
   - 一次调用逐配置求值，每配置只**返回**摘要（`volume_mm3` / `surface_area_mm2` / `centroid_mm` / `bbox_*` / `density_kg_m3` / `mass_kg` / `step_count` / `is_watertight`），不返回网格/快照（`mesh_included=false`）；默认上限 64 配置、硬上限 256，超限是显式错误而非静默截断；
   - 校验：空表 → `Err`；未知参数名（表定义缺陷）→ 整次调用 `Err`；单行值超界/非有限 → **该行自己的 `ok:false` + 原因，其余行继续求值**；`table` 与 `ranges` 同时给 → `Err`；
   - 扫描使用**私有 kernel**，不写 workspace（不改 active solid / 导出状态）。
3. **HTTP 面（aether-app）**。`POST /api/scan` 是同一工具的 HTTP 入口：批量跑完 → 200（坏行在 payload 内逐行报错）；空表 / 未知参数 / 无模型 / 非法 JSON → 400 + 明确 `error`；响应不含 MCP 文本信封。另加 2 条单测。
4. **Gate-S 用例草案 + case_change_record（不改 `tools/gate_s/**`）**。5 条 draft 用例（2 条 M 类能力 + 1 条 A 类测量来源 + 2 条 S 类诚实）+ 1 个**加性**断言提案 `sweep_summary`（读 `obs["mcp"][tool].result`，含逐配置体积闭式 oracle、逐行错误文本、`mesh_included=false`、能力缺失时 absent→UNKNOWN 的 fail-closed 规则）；`docs/evidence/gate_s/case_change_records/WP-I10.json` 记录“仅新增、不改任何既有断言/容差”。
5. **证据可复跑**。`docs/evidence/waves/WP-I10/probe_i10.py` 只用出货入口（`aether-app --mcp-stdio` 与 `aether-app --serve` + `POST /api/scan`）采集 7 条 MCP 观察 + 7 条 HTTP 观察，保存到 `raw/gate_s_probe_mcp_stdio.json`、`raw/gate_s_probe_scan_http.json`、`raw/gate_s_probe_console.txt`。
6. **审查整改（Lead 2026-12-06 审查；独立审查报告见 `REVIEW.md`）**：
   - ① **非盒判据（review ④-1，中危判据弱点）**：新增 `design_table_non_box_boolean_config_matches_closed_form` —— 设计表驱动“板 + 通孔”件（2 步管线），闭式体积 `w*60*50 − π*10²*50`（rel 1e-9），并**显式断言** `bbox 三边积 − 上报体积 = 孔体积 15707.963267948966 mm³`（容差 1e-6）；bbox 自算 / 忽略布尔减的实现必红。review 的破坏性实验（把体积换成 bbox 积，纯盒判据仍绿）在该判据下必然失败。Gate-S 草案同步新增 `WP-I10-design-table-non-box-measurement`（class A）。
   - ② **文案诚实（review ④-2）**：`design_table.rs` 的摘要说明由 “no meshes were generated” 改为 “tessellation/constructive snapshots are not **returned**；每配置仍完整求值并在内部构建含网格的快照后丢弃”，模块文档同步说明“摘要便宜在返回，不便宜在计算”；性能影响见 §5。
   - ③ **措辞（review ④-6）**：`fixed/resolved/not_covered` 改为 `fixed=1 / resolved=0 / not_covered=2` —— register.json 的 M10 仍是 `status_now:"open"`、`coverage:"none"`（登记册由计划层维护，本 WP 未改它），不能自称 resolved。
   - ④ **合并（review ④-0）**：master 三次前进（含 WP-I5 改同一文件 `app/server.rs`、WP-S12 改 `mcp/tools.rs`），逐次 `git merge master` 后在合并树重跑默认套件、`--features occt` 的 wp_i10 测试、fmt/clippy（见 §2）。

## 2. 完成判据自检（merge master 后、合并树上实测）

| # | 判据 | 实测 | 命令 | 结论 |
|---|---|---|---|---|
| 1 | `design_table_drives_5_configs` 绿（一个模型 5 组参数 → 5 个不同体积，闭式解验证） | 6 passed / 0 failed / Exit 0（整文件）；5 配置体积 16000/64000/192000/640000/2560000 mm³，逐配置相对误差 0（闭式 `w*80*h`，容差 1e-9）；mass=体积×7850e-9 kg（rel 1e-12）；bbox 对 `[0,0,0]..[w,80,h]`（1e-6）；`distinct_volume_count=5`；`mesh_included=false` | `cargo test -j 1 -p aether-mcp --test wp_i10_design_table` | 通过 |
| 2 | **非盒判据**（审查整改 ①，补“体积来自内核测量”的证明力） | 3 配置（通孔板 w=80/100/120）体积 **224292.036732051 / 284292.036732051 / 344292.03673205106 mm³**，对闭式 `w*60*50 − π*10²*50` 相对误差 **1.3e-16 / 2.0e-16 / 0**（容差 1e-9）；`distinct_volume_count=3`；每配置 `bbox 积 − 体积 = 15707.963267949 mm³ = π·10²·50`（差 3.6e-11，容差 1e-6）→ bbox 自算不可能通过 | 同上 | 通过 |
| 3 | `parameter_sweep_reports_errors_per_row`（坏行单独报错，不整批崩） | 4 行（2 好 2 坏）→ `config_count=4, ok=2, err=2`；坏行 1/3 各自带 S08 原因（点名 `'w'` 与 min/max），坏行之后的好行仍求出 192000 mm³ | 同上 | 通过 |
| 4 | 两条 required 都有 proven-red（基线 master 上红） | 基线 `92af7b5` 上 **6 条测试全红**（Exit 101，0 passed / 6 failed，panic `Unknown MCP tool 'aether_parameter_sweep'`） | 见 §3 | 通过 |
| 5 | `cargo test -j 1 -p aether-mcp -p aether-app -p aether-kernel` 全绿；既有测试一个不少 | **42 个测试二进制、203 passed / 0 failed / Exit 0**（合并树）；`git diff 92af7b5..HEAD -U0` 无删除的 `#[test]`、无新增 `#[ignore]`；本 WP 新增 12 条测试（4 模块单测 + 6 集成 + 2 HTTP 单测） | 见 §2 命令 | 通过 |
| 6 | 改动的 aether-lang 自身套件不回归 | **29 passed / 0 failed / Exit 0**（11+7+2+1+8） | `cargo test -j 1 -p aether-lang` | 通过 |
| 7 | 合并树 + `--features occt` 的 WP-I10 测试（审查 ④-0 / Lead 要求） | `aether-mcp --features occt --test wp_i10_design_table` → **6 passed / 0 failed**；`aether-app --features occt --lib api_scan` → **2 passed / 0 failed**；均 Exit 0 | 见 `raw/occt_feature_wp_i10.txt` | 通过（限本 WP 触及测试；全量 occt 门未跑，见 §5） |
| 8 | fmt 绿 | `cargo fmt --all -- --check` → Exit 0 | 见 `raw/lang_build_fmt_clippy_final2.txt` | 通过 |
| 9 | clippy 绿 | **本 WP 代码：`clippy -p aether-lang -p aether-mcp -p aether-app --lib -- -D warnings` Exit 0；`clippy -p aether-mcp --test wp_i10_design_table -- -D warnings` Exit 0**。`--all-targets` 下有一个**继承自 master 的**失败：`crates/aether-mcp/src/tools.rs:3137`（`de_lines.len() % 2 != 0`，`clippy::manual_is_multiple_of`，由 WP-S12 提交 `2c8b681` 引入，`git show master:crates/aether-mcp/src/tools.rs` 行 3099 可证），不在本 WP 改动行内、未修（属 WP-S12 范围） | 见 `raw/clippy_lib_and_wp_i10_test.txt`、`raw/lang_build_fmt_clippy_final2.txt` | 本 WP 代码通过；继承失败随审查报告上报 |
| 10 | Gate-S 用例草案 + case_change_record，不改 `tools/gate_s/**` | `gate_s_case_draft.json` 5 条（含非盒测量来源用例）+ `case_change_records/WP-I10.json`；`git status` 确认未改 `tools/gate_s/**` | —— | 通过 |

关键实测（合并树）：

```
$ cargo test -j 1 -p aether-mcp -p aether-app -p aether-kernel
（42 个 test 二进制全部 "test result: ok. N passed; 0 failed"；合计 203 passed / 0 failed；Exit 0）

$ cargo test -j 1 -p aether-mcp --test wp_i10_design_table
running 6 tests ... 6 passed; 0 failed（含 design_table_drives_5_configs、
design_table_non_box_boolean_config_matches_closed_form、parameter_sweep_reports_errors_per_row）

$ cargo test -j 1 -p aether-mcp --features occt --test wp_i10_design_table   → 6 passed / 0 failed
$ cargo test -j 1 -p aether-app --features occt --lib api_scan               → 2 passed / 0 failed
```

出货入口实测（`probe_i10.py`，默认构建，merge 后 `aether-app.exe`）：

```
design_table_5_configs      supported=True configs=5 ok=5 errors=0 distinct_vol=5 mesh=False
non_box_hole_measurement    supported=True configs=3 ok=3 errors=0 distinct_vol=3 mesh=False
    体积 224292.036732051 / 284292.036732051 / 344292.03673205106（闭式 rel ≤ 2e-16）
bad_row_isolated            supported=True configs=4 ok=2 errors=2（坏行带 S08 原因，好行继续）
POST /api/scan：200（5/2/3 配置批量）/ 400（空表、未知参数、无模型、坏 JSON）
```

## 3. proven-red

基线 `92af7b5b0add84269c9bec23d3a12bd7353e6ac6`。协议同 WP-S6 批次 2：测试先写好；红跑时把 4 个被修改的生产源（`aether-lang/src/evaluator.rs`、`aether-mcp/src/{lib,tools,server}.rs`）checkout 回基线（新测试文件保留，测试只用基线已有的 `dispatch_mcp_tool` 公共 API，因此是**行为红**而非编译红），跑完 `git checkout HEAD --` 恢复并复跑绿（6/6）。全部 Exit 101。

| 用例 | 修复前输出摘要 | 证据 |
|---|---|---|
| `design_table_drives_5_configs` | `panicked: a valid sweep request must dispatch: "Unknown MCP tool 'aether_parameter_sweep'"` | `raw/proven_red_base_92af7b5_v2.txt` |
| **`design_table_non_box_boolean_config_matches_closed_form`** | 同上（基线无 sweep 入口） | 同上 |
| `parameter_sweep_reports_errors_per_row` | 同上 | 同上 |
| `parameter_ranges_expand_to_a_cartesian_product` | 同上 | 同上 |
| `unknown_parameter_and_empty_table_are_explicit_errors` | `panicked: the error must name the unknown parameter: Unknown MCP tool 'aether_parameter_sweep'` | 同上 |
| `sweep_on_an_empty_workspace_is_an_honest_refusal` | `panicked: a missing model is a refusal, not a protocol error: "Unknown MCP tool ..."` | 同上 |

机器可读版：`proven_red.json`（每条含 commit/命令/退出码/摘要/红绿证据路径，另含 test_inventory、三次 merge 与合并树各套件计数）。

## 4. 影响面

| 文件 | 变更 |
|---|---|
| `crates/aether-lang/src/evaluator.rs` | +`validate_parameter_overrides` / `parameter_env` / `evaluate_with_overrides`（默认值校验与求值主循环重构，无行为变更） |
| `crates/aether-mcp/src/lib.rs` | +`pub mod design_table;` |
| `crates/aether-mcp/src/design_table.rs` | 新增：设计表/范围解析、逐配置求值、逐行错误、MCP 工具 dispatch；审查整改：文案改为“不返回网格/快照，但每配置仍完整求值并构建快照” |
| `crates/aether-mcp/src/tools.rs` | +工具规格 `aether_parameter_sweep` + dispatch 分支；`workspace_kernel_label` 提升为 `pub(crate)`；工具数断言 25→26（附理由注释） |
| `crates/aether-mcp/src/server.rs` | 工具清单断言 25→26 + 固定名集合加新工具 |
| `crates/aether-mcp/tests/wp_i10_design_table.rs` | 新增 **6** 条集成测试（2 条 required + **非盒测量来源** + 范围展开 + 错误语义 + 空 workspace） |
| `crates/aether-app/src/server.rs` | +`POST /api/scan` 路由（约 50 行）+ 2 条单测（与 WP-I5 的 `app/server.rs` 改动在合并树共存） |
| `docs/evidence/waves/WP-I10/**` | 新增/更新：`REPORT.md`、`proven_red.json`、`gate_s_case_draft.json`（5 条）、`probe_i10.py`、`REVIEW.md`、`raw/*`（红/绿/occt/fmt/clippy/出货探针） |
| `docs/evidence/gate_s/case_change_records/WP-I10.json` | 新增：Gate-S 加性用例记录 + `sweep_summary` 断言提案（未改 `tools/gate_s/**`） |

- **契约文件未改**（`aether-contracts`、`T15.0b_contract.md` 均未触碰）。
- **既有断言变更 2 处，均为工具清单精确计数 25→26**（不是放宽：计数仍是精确等值，且新工具名被固定进两处清单）。理由：MCP 工具清单是公开契约，增加工具必须同步计数——与 WP-D1 把 24 改成 25 的既有做法一致。
- **既有测试一个不少**：`git diff 92af7b5..HEAD -U0` 中无删除的 `#[test]`、无新增 `#[ignore]`；新增测试 12 条。
- **未越界**：`tools/gate_s/**`、其他 WP 文件未修改；合并 master 带来的 WP-I5/WP-S12 改动保持原样（未改其代码）。

## 5. 未覆盖 / 风险 / 需要 Lead 决策

- **not_covered = 2**：
  1. **全量 OCCT 门未跑**：按 Lead 要求跑了 `--features occt` 的本 WP 触及测试（mcp 6/6、app api_scan 2/2 均绿）；`-p aether-app -p aether-kernel -p aether-kernel-occt --features occt` 全量门未执行（属合并门/Lead 范围）。
  2. **未新增 DSL 设计表语法**：按任务书“DSL 或 JSON”选择 JSON/CSV 路线（`@param` 覆盖走 evaluator API），lexer/parser 未改。
- **性能影响（review ④-2，已在文案中如实声明）**：`/api/scan` / `aether_parameter_sweep` 的 payload 是摘要，但**计算不便宜**——每配置仍走 `evaluate_with_overrides` → `export_snapshot`（含 `tessellate_brep_solid`）再丢弃网格。代价 ≈ N 次完整求值 + 细分；默认 N ≤ 64、硬上限 256。若要真正“cheap”，后续可走内核 `solid_metrics`（不细分）或专门 summary 求值路径，属新 WP，未在本包实现。
- **继承的 clippy `--all-targets` 失败**：`crates/aether-mcp/src/tools.rs:3137`（WP-S12 提交 `2c8b681` 引入的测试 helper 的 `manual_is_multiple_of`）在 master 上即存在；本 WP 未修（属 WP-S12 范围），本 WP 代码的 lib clippy 与 wp_i10 测试 clippy 均绿（证据见 §2 第 9 行）。建议由 WP-S12 或 Lead 用一行 `!de_lines.len().is_multiple_of(2)` 收口。
- **需要 Lead 决策 1 项**：Gate-S 草案里的加性断言 `sweep_summary` 需由 gate-fix 在 `tools/gate_s/model.py` 实现后才能把 5 条 draft 并入语料（当前直接加载会 fail-closed 报 unknown expectation key）；`case_change_records/WP-I10.json` 已给出完整断言语义与原始观测（`raw/gate_s_probe_*.json`）。
- **fixed / resolved / not_covered**：**fixed = 1**（M10 设计表/多配置/参数扫描能力做出，且经闭式解 + **非盒测量来源判据** + 出货入口验证）；**resolved = 0**（`docs/evidence/plan_audit/register.json` 的 M10 仍 `open`/`coverage:none`，登记册由计划层维护，本 WP 不改；待 M10 关闭/覆盖由 Lead 判定）；**not_covered = 2**（同上：全量 OCCT 门、DSL 内嵌设计表语法）。
