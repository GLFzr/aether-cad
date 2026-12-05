# WP-I10 独立审查报告（设计表 / 多配置，M10）

- 审查者：`rev-i10`（独立审查代理，无项目历史记忆；只读+临时改证，未改交付代码/测试、未提交）
- 对象：分支 `task/WP-I10`，worktree `G:/newcad/.worktrees/WP-I10`，HEAD `96f108e`
- 基线：`master@73a61e8`（任务书给定；审查开始时的 master）
- 审查时间：2026-12-06；环境：cargo 1.99.0、`-j 1`、`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-I10`、OCCT_ROOT 已设置
- 声称：`design_table_drives_5_configs`、`parameter_sweep_reports_errors_per_row` 两条绿；5 配置体积闭式解 rel 0；4 行扫描 2 好 2 坏逐行报错

## ① 判定

**有条件可信（阻塞项 0）**。在它声明的基线 `73a61e8` 上：M10 能力真实存在（不是"拒绝当修好"），两条完成判据通过，proven-red 有效，未放宽断言/删测试/碰契约/改 `tools/gate_s/**`。

两条条件（均非本 WP 的代码缺陷）：

1. **合并前必须重做一次 master 合并并重跑门禁。** 审查期间 master 已从 `73a61e8` 前进到 `851f8ee`（WP-I5 合入），且 `git diff HEAD..master` 显示 `crates/aether-app/src/server.rs`（WP-I10 也改了该文件）与 `aether-app/{build.rs,lib.rs,main.rs,sha256.rs,ui.rs}` 有变化。本报告的 176/0 只对应 `73a61e8` 基线，不能直接当作"合入当前 master 后仍绿"的证据；合并后需重跑 §8 默认套件/occt/Gate-S。
2. **判据 oracle 钉不住"体积来自内核测量"**（见 ④-1，中危、非阻塞）。生产代码经代码路径 + 带孔非盒探针证实是真测量，但判据用纯盒模型，破坏性实验把体积换成 bbox 自算仍 5/5 绿。建议把一条非盒配置补进判据或 Gate-S `sweep_summary` 用例。

## ② 判据复跑表（本审查独立执行，非引用作者日志）

| # | 判据/检查 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | `design_table_drives_5_configs` | `cargo test -j 1 -p aether-mcp --test wp_i10_design_table` | `5 passed; 0 failed; 0 ignored`，exit 0（含两条 required + 3 条 supporting） | 通过 |
| 2 | `parameter_sweep_reports_errors_per_row` | 同上（同一测试二进制） | 通过；4 行 → `config_count=4, ok_count=2, error_count=2`，volumes 16000/192000，坏行 1/3 各带 `Parameter 'w': override value 5 is outside the declared min = 10 …` / `max = 200 …` | 通过 |
| 3 | 要求套件 | `cargo test -j 1 -p aether-mcp -p aether-app -p aether-kernel` | `176 passed; 0 failed`，40 个测试目标，exit 0（与作者 `raw/full_suite_required_after_merge.txt` 逐项一致） | 通过 |
| 4 | 变更 crate 自身套件 | `cargo test -j 1 -p aether-lang` | 11+7+2+1+8 = `29 passed; 0 failed`，exit 0 | 通过 |
| 5 | 格式 | `cargo fmt --all -- --check` | exit 0 | 通过 |
| 6 | 既有测试纪律 | `git diff 73a61e8..HEAD -U0 -- '*.rs'` | 新增 `#[test]` 属性 **+11**（mcp +9 = design_table 4 + 集成 5，app +2），内核 +0；删除 `#[test]` 0；新增 `#[ignore]` 0；删除文件 0 | 通过 |
| 7 | 既有断言变更 | 同上 + `crates/aether-mcp/src/{tools,server}.rs` diff | 仅 2 处"工具清单精确计数 25→26"，且两处都把新名 `aether_parameter_sweep` 固定进期望集合（`tools.rs:2428`、`server.rs:225-273`）。精确等值未放宽，有 WP-D1 24→25 先例 | 合理 |
| 8 | 契约 / Gate-S 仪器 | `git diff 73a61e8..HEAD --stat -- crates/aether-contracts docs/T15.0b_contract.md tools/gate_s` | 空 | 未触碰 |
| 9 | 出货 HTTP 面（追加） | 起 `aether-app --serve` 后 `POST /api/scan` | 5 配置：200、2331 B、`mesh_included=false`、无 mesh/snapshot 字段；65 行表（默认上限 64）→ 400 显式 `the sweep has 65 configurations, which exceeds max_configs = 64`；同表传 `max_configs=128` → 200、65 ok。**是"全配置摘要"，不是全网格，也不是静默截断** | 通过 |
| 10 | occt-feature（作者 not_covered 项，追加） | `cargo test -j 1 -p aether-mcp --features occt --test wp_i10_design_table`；`cargo test -j 1 -p aether-app --features occt --lib api_scan` | 5 passed / 2 passed，均 exit 0（`AutoKernel` 下盒体仍走解析后端，闭式解成立） | 通过（仅限本 WP 触及测试） |

判据 1 的出货入口证据（作者 `raw/gate_s_probe_console.txt` 与 `raw/gate_s_probe_mcp_stdio.json`，我抽查一致）：`volumes=[16000.0, 64000.0, 192000.0, 640000.0, 2560000.0]`、`distinct_vol=5`、`mesh=False`、`closed_form_tol_1e-9=True`。

## ③ 破坏性验证记录

每项都：临时改生产源码 → 跑 targeted 测试 → `git checkout -- crates/aether-mcp/src/design_table.rs` 恢复。最终恢复后 5/5 绿，`git status --porcelain` 为空，HEAD 仍 `96f108e`。

| 实验 | 临时改动 | 预期 | 实测 | 说明 |
|---|---|---|---|---|
| ① 忽略行参数（等价"把 5 配置塞进同一快照"） | `design_table.rs:542` `evaluate_with_overrides(…, &overrides)` → `&HashMap::new()` | 判据红 | **FAILED：1 passed / 4 failed，exit 101**。`design_table_drives_5_configs` 在 `tests/wp_i10_design_table.rs:69` 失败：`distinct_volume_count` left=1；4 行 payload 的实际体积全为默认 `w=100,h=50` 的 400000，而 `params` 仍回显各行值 | 判据能抓"参数塞进同一快照" |
| ② 去掉逐行错误捕获（整批预校验、首个坏行即 Err） | `design_table.rs` 私有 kernel 前插入 `for row { parameter_env(module, &overrides)? }` | 逐行判据红 | **FAILED：3 passed / 2 failed，exit 101**。`parameter_sweep_reports_errors_per_row` 在 `tests/…:33` 的 `expect("a valid sweep request must dispatch")` panic：`"Parameter 'w': override value 5 is outside the declared min = 10 …"`；`design_table_drives_5_configs` 仍绿 | 判据能抓"坏行整批崩" |
| ③a 体积改成自算（bbox 三边积，泛化版"假测量"） | `design_table.rs:506` `snap.volume_after_mm3` → `(bbox_max-bbox_min)` 三边积 | — | **5 passed / 0 failed，exit 0（仍绿）** | **判据弱点**：纯盒模型下 bbox 自算 = 闭式体积，判据区分不了"内核测量"与"自算"；`source:"kernel"` 是 `tool_ok(SOURCE_KERNEL)` 静态元数据（`design_table.rs:761-764`、`honesty.rs:48`），不构成证明 |
| ③b 体积改成错误自算（0.5×bbox 积） | 同上再 ×0.5 | 判据红 | **FAILED：2 passed / 3 failed，exit 101**（`design_table_drives_5_configs`、`parameter_sweep_reports_errors_per_row`、`ranges` 均红） | 判据对"数值错误"敏感，只是对"来源"不敏感 |

**正向来源探针（补 ③a 的弱点，证明生产代码是真测量）**：用出货二进制 `G:/newcad/target/wt/WP-I10/debug/aether-app.exe --mcp-stdio`，模型为 `box(dx=w,dy=80,dz=50)` + `boolean_subtract(diameter=20mm, depth=60mm)`（中心 [50,40,0]），3 配置 `w=60/80/100`：

```
volume = 224292.03673205103 / 304292.03673205106 / 384292.036732051
bbox 三边积 = 240000 / 320000 / 400000，差 = -15707.9632679489… = -π·10²·50
```

带孔体积与 bbox 积存在可解释差值 → 体积确实来自内核 B-Rep 测量（`evaluator.rs:254` → `tessellator.rs:802` 取 `st.solid.volume_mm3`，该值由 `brep.rs:888` 的 `compute_mass_properties` 对 B-Rep 实测），不是 `w*h*80` 或 bbox 自算。代码路径也独立确认：`design_table.rs:506` 取 `snap.volume_after_mm3`；`evaluate_configurations` 每行调 `evaluate_with_overrides`（`:542`），缓存键含行参数（`evaluator.rs:231,1178`），不同参数不会复用同一快照。

## ④ 问题清单（按严重度；均已给文件:行号）

**④-0 合并注意（非本 WP 缺陷，但影响"可信"的时效）**
- 审查期间 master 由 `73a61e8` 前进到 `851f8ee`（WP-I5：`feat(ui): embed pre-built workbench bundle …`）。WP-I10 分支不含该提交；两分支都改 `crates/aether-app/src/server.rs`。合并前需重做合并、重跑门禁；本报告所有绿数只对 `73a61e8` 基线成立。

**④-1（中，非阻塞）判据无法钉住体积来源**
- 判据用纯盒模型：`crates/aether-mcp/tests/wp_i10_design_table.rs:20-39`（`closed_form_volume = w*80*h`）、`:86-94`（期望值 `:86-87`，rel 1e-9 断言 `:89-94`）；盒体的真实内核体积恰好等于 bbox 三边积，故 ③a 的 bbox 自算替换仍全绿。
- 生产代码本身是内核测量（`design_table.rs:506`、`evaluator.rs:254`、`tessellator.rs:802` / `brep.rs:888`），并有上面的带孔探针佐证；问题只在"判据证明力"。建议：判据加一条非盒配置（如带孔/布尔减）并在 `sweep_summary`/Gate-S 用例里断言带孔闭式体积。

**④-2（低，诚实性/性能）"no meshes were generated" 文案不实，且 /api/scan 内部仍逐配置做完整快照**
- 产品文案：`crates/aether-mcp/src/design_table.rs:767`（"Each entry carries volume/bbox/centroid/mass only; no meshes were generated."）。实际 `evaluate_with_overrides` 每配置都调 `kernel.export_snapshot`（`crates/aether-lang/src/evaluator.rs:254`），它先做 `tessellate_brep_solid`（`crates/aether-kernel/src/tessellator.rs:791-792`）生成 main/ghost mesh，然后被 `config_summary_json` 丢弃。准确说法是"not returned"，不是"not generated"（`design_table.rs:591` 的 `summary_note` 用词是正确的）。
- `/api/scan`（`crates/aether-app/src/server.rs:284-321`）在持有 server 锁（`:34`）下同步跑 N 个配置，N 次完整 `export_snapshot`；默认 64/硬上限 256 行（`design_table.rs:36-38`），复杂模型上是 64 次求值+细分，只有返回 payload 是"摘要"。若要真正"cheap"，可走内核 `solid_metrics`（`tessellator.rs:853-868`，不细分）或专门的 summary 求值路径。当前不构成判据失败，但性能叙述应更保守。

**④-3（低）非法 `max_configs` / `density_kg_m3` 报"unsupported"而非 Err**
- `design_table.rs:597-609`（`max_configs` 越界）、`:654-669`（非法密度）返回 `tool_unsupported`（`supported:false`+reason+hint），而未知参数/空表是 `Err`（JSON-RPC error / HTTP 400）。两者都显式不静默，但同类"非法入参"语义不一致，客户端可能把 `supported:false` 当成能力缺失。

**④-4（低）`table` 先整体解析再做 `max_configs` 上限检查**
- `design_table.rs:696`（`parse_design_table`）→ `:710-716` 才检查 `rows.len() > max_configs`。超大 JSON 表会先分配再被拒绝（ranges 路径在展开时即时检查 `:463-471`）。HTTP 面是本机服务，风险低；若作为对外 API 建议加解析期上限。

**④-5（低）私有 kernel 在单次 sweep 内保留所有配置的实体**
- `design_table.rs:735-741` 每调用新建私有 kernel，`:521-571` 逐配置累积实体/工具句柄，直到函数返回才释放。硬上限 256 封顶，无长跑内存曲线（作者 §5 已自认"风险低"）。

**④-6（低，文档措辞）REPORT 的 `resolved = 1 / register M10` 与 register.json 不符**
- `docs/evidence/waves/WP-I10/REPORT.md:109` 写"resolved = 1（register `M10` 由 coverage: none 变为有产品实现…）"；实际 `docs/evidence/plan_audit/register.json:688-701` 仍是 `status_now:"open"`、`coverage:"none"`、`fixed_evidence:""`，且本次 diff 未改 register.json（先例：已合并的 M07 也仍 open，说明登记册由计划层维护）。属表述过强，非造假。

**④-7（低，证据一致性）proven_red 的 green_command 与 green_output_summary 对不上**
- `proven_red.json:36-38`、`:54-56` 的 `green_command` 是 `cargo test … <case> -- --exact`（单测），但 summary 引用的是"5 passed（targeted file run）"；对应证据文件 `raw/targeted_green_after_merge.txt` 也是整文件 5 passed。复跑单测确实是 1 passed，建议把命令或摘要改成一致。

**④-8（低，继承性、非本 WP 引入）override 边界检查是 S08 检查的并行实现**
- 新函数 `evaluator.rs:87-131` 与 `validate_module_params`（`:21-75`）各写一套边界逻辑，只共用"值按声明单位"的约定；错误文案同构。当前语义一致（默认值校验先跑、override 再跑），但未来两处漂移的风险存在。
- 附带：parser 对 `@param(min=…, max=…)` 只取数值、丢弃字面单位（`crates/aether-lang/src/parser.rs:174-188`），所以边界按"参数声明单位"解释；默认值路径与 override 路径都如此（无回归、无测试覆盖跨单位写法）。

**④-9 越界检查（结论：可接受，非问题）**
- 代码改动 7 个文件：`aether-mcp`（新模块/tools/server/测试）、`aether-app/src/server.rs`、`aether-lang/src/evaluator.rs`。其中 evaluator 是 `@param` 求值所在 crate；计划 scope 列写"内核 + mcp"，按字面略超，但"参数覆盖 API"必须落在求值器，且不与同波其他 WP 冲突（diff 仅本 WP 文件）。
- `docs/evidence/gate_s/case_change_records/WP-I10.json` 在 `docs/evidence/gate_s/` 下，但它是 §5.2 要求的"加性 case_change_record"，先例 `WP-D1/WP-K1/WP-S6` 相同，且 0 个 `tools/gate_s/**` 文件被改。
- 未改 `aether-contracts`、`T15.0b_contract.md`、`tools/gate_s/**`；未放宽既有断言（仅工具精确计数 25→26，合理）。

## ⑤ 未验证 / 不能证明的地方

1. **Gate-S fast 未跑**（Lead 门禁职责）：4 条 draft 与 `sweep_summary` 断言尚未合入 `tools/gate_s`（`REPORT` 已说明按 fail-closed 需先实现断言），所以 **M10 目前不被 Gate-S 覆盖**，无法核对 `lie_count` 变化。
2. **完整 occt 门未跑**：只跑了本 WP 触及测试（mcp 5/5、app 2/2，`--features occt` 均绿）；`-p aether-app -p aether-kernel -p aether-kernel-occt --features occt` 全量门未执行。
3. **全 workspace 默认套件未跑**：只跑了必须的三包（176/0）与 `aether-lang`（29/0）；其他 crate 未变更，但当前 master（`851f8ee`）新增的 WP-I5 测试不在本分支。
4. **clippy 未独立复跑**：只有作者 `raw/clippy_default.txt`（`-p aether-lang -p aether-mcp -p aether-app --all-targets`，exit 0）；Lead 的 `--workspace --all-targets` 未验证。`cargo fmt --all -- --check` 我已独立复跑为绿。
5. **性能未测**：release 大 sweep、复杂模型 64 配置的实际耗时/内存未测（作者自认 not_covered）；我只测了盒体 5/65 配置的 HTTP 行为（秒级）。
6. **`/api/scan` 并发/锁行为未验证**：单请求下正确；整段 sweep 持 server 锁对并发请求（UI 轮询等）的影响未测。
7. **UI/桌面端对设计表/扫描的接入未验证**：本 WP 只做出 MCP + HTTP 面。
8. **occt 完整门与本报告条件 1**：master 前进到 `851f8ee` 后的合并树未构建/未重跑，故 176/0 不能外推到合并后。

## 附：审查期间写下的唯一文件

- 本文件。临时改证均已 `git checkout --` 恢复；`git status --porcelain` 为空（写本文件前），HEAD `96f108e` 未动，无提交。

