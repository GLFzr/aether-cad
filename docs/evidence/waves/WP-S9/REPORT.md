# WP-S9 报告 — 审计/DFM/volume 字段诚实（S12/S13）

- 工作树：`G:/newcad/.worktrees/WP-S9`，分支 `task/WP-S9`
- 基线：`master @ 73a61e8454af6b2bbd1331baff39486338492b15`
- 关系：WP-S4 在 master 上无提交（`task/WP-S4` 无增量），故按任务书「自成一套」实现审计不变量；WP-D1 的 mass 字段、WP-S2 的 D17 通道在本 WP 中未改动。

## 1. 做了什么（逐条对应 §4 动作编号）

**动作 1 —— `audit_geometry_health` 对错体不再盲（S12 前半，`health_audit_flags_52pct_shrink`）**

`crates/aether-mcp/src/introspection.rs` 新增一条可证明的几何不变量 `ERR_FILLET_BBOX_SHRINK`：
滚珠圆角与它修整的面**相切**，因此合法的向内圆角**不可能把实体包围盒向内拉**。审计对每个
`op_kind == Fillet` 的步骤，取上一条快照（先用 `volume_before == 上一步 volume_after` 的 1e-6
相对容差确认它确是本步的输入件），若结果 bbox 在某轴向内收缩超过 `1e-6 × bbox 对角线`，即报
ERROR，消息带收缩量、基准 bbox、实测混合半径和体积变化百分比。

实测 R40 体（100×80×50 方盒 + `fillet(edges(convex), radius=40mm)`）：体积 400,000 →
191,313.377（−52.17%），Y 向包围盒 `[0, 80]` → `[6.213, 73.787]`（收缩 6.213 mm），旧审计 0 issue；
新审计报 `ERR_FILLET_BBOX_SHRINK`（ERROR，step 1），`aether_apply_code_patch` 的 `health_issues`
同步带出。反向守卫也测了：合法 R2 圆角、以及合法但去体积 48.7% 的 R4.9 圆角（10 mm 立方体）都不报
——不变量不是「见圆角就报」的阈值规则。

**动作 2 —— volume_before/after/delta 自洽（S13，`counterbore_volume_fields_agree`）**

`crates/aether-lang/src/evaluator.rs` 在快照导出后按**步骤级**重写体积字段：`volume_before` 取
本步真正消费的实体体积（显式 `base =` / `target =` 优先，否则 pipeline 当前句柄的体积），
`volume_delta = volume_after − volume_before`。复合特征内部会跑多次布尔（counterbore = 通孔 +
沉孔腔；pattern = 每孔一次），旧实现取的是最后一个内部布尔的句柄级 before，导致只记最后一段切削。
实测 counterbore（40×40×20 板，Ø5 通孔 + Ø10×4 沉孔）：旧 `before=31,607.301, dV=−235.619`
（漏掉通孔 392.699）；新 `before=32,000, dV=−628.3185307`（通孔 392.699082 + 沉孔环 235.619449），
且 `delta == after − before`、`before == 上一步 after`。pattern 同理：6 孔旧 dV=−502.655，新
dV=−3,015.928949。该重写按 `kernel.solid_metrics` 取体积，两后端语义一致。

**动作 3 —— DFM 假阳性清零 / 区分工具体与最终件（S12 后半，`dfm_no_false_positive_on_groove_tool`）**

- `crates/aether-mcp/src/introspection.rs`：`BodyRole { PartBody, ConstructionToolBody }` +
  `classify_snapshot_body_roles(module, count)`——由已解析的 AST 判定：某 pipeline 的实体被任意
  `tool = <name>` 引用、从未被 `base=/target=` 引用、且不是模块最后一条 pipeline ⇒ 构建工具体
  （环槽工具体正是 `boolean_subtract(base=ring_o, tool=ring_i)` 的产物）。
- `GeometryHealthAuditor::audit_timeline_with_roles`：工具体**跳过** `ERR_CATASTROPHIC_OVERCUT`
  （它自己的构造布尔本来就要削掉 97%，不是零件缺陷），但拓扑检查（水密/微面/退化警告）保留；
  payload 显式给出 `tool_body_steps` 与 `not_audited_as_part[{role, reason, skipped_checks}]`，
  **排除行为是写明的，不是静默的空审计**。
- `crates/aether-assembly/src/dfm.rs`：新增 `DfmBodyRole` 与
  `DfmAuditor::audit_snapshot_for_role`：工具体角色返回 `Err(reason)` 而不是伪造 DFM 违规或空
  「健康」清单；`audit_snapshot` 保持原样（`ManufacturedPart` 路径，语义未变）。
- `crates/aether-mcp/src/tools.rs`：`McpWorkspaceState::snapshot_roles` 在求值/自愈后重算；
  `aether_check_dfm_manufacturability` 按 active 步骤的角色，对工具体返回
  `tool_unsupported`（带 reason + hint），对最终件照常审计。

实测环槽工具体（180×110×2 外棱柱 − 178×108×2 内棱柱 = 1,152 mm³，构造切削 97.1%）：旧审计报
`ERR_CATASTROPHIC_OVERCUT (39600.0 -> 1152.0)`；新审计该步无 ERROR、该步列入 `tool_body_steps`、
DFM 指向该步时 `status: unsupported`（reason 说明是构造工具体不是零件）、回退到最后一步 DFM 仍
`supported: true`。

**动作 4 —— 「查不出」不包装成「健康」**

`aether_audit_geometry_health` 在空时间线上原返回 `200`/`supported: true`/`issue_count: 0`（读起来
就是「几何健康」）；现改为 `tool_unsupported`，reason = 没有可审计的时间线，hint 指向
`aether_apply_code_patch`。工具体的排除同样显式记录（见动作 3），不靠少列几条 issue 蒙混。

## 2. 完成判据自检

| # | 判据 | 命令 | 实测值 | 结论 |
|---|---|---|---|---|
| 1 | `health_audit_flags_52pct_shrink` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty health_audit_flags_52pct_shrink -- --exact` | 1 passed；R40 体积 −52.17%、bbox Y 内缩 6.213 mm，审计报 `ERR_FILLET_BBOX_SHRINK`（ERROR, step 1）；合法 R2 / R4.9 不报 | 通过 |
| 2 | `counterbore_volume_fields_agree` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty counterbore_volume_fields_agree -- --exact` | 1 passed；before=32,000、dV=−628.3185307 = 通孔 392.699082 + 沉孔环 235.619449，`dV == after − before` | 通过 |
| 3 | `dfm_no_false_positive_on_groove_tool` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty dfm_no_false_positive_on_groove_tool -- --exact` | 1 passed；工具体步无 ERROR、`tool_body_steps=[2,3]`、`not_audited_as_part` 含 step 3（role=construction_tool_body，skipped=ERR_CATASTROPHIC_OVERCUT）；DFM→unsupported；最终件 DFM→supported | 通过 |
| 4 | 三条判据都有 proven-red（基线 master 红） | 见 `proven_red.json` / `proven_red_output.txt` | 基线 `73a61e8`、实现回退、测试保留：5/5 FAILED（exit 101）；实现恢复：5/5 passed（exit 0） | 通过 |
| 5 | `cargo test -j 1 -p aether-mcp -p aether-assembly` 全绿；既有测试一个不少 | `cargo test -j 1 -p aether-mcp -p aether-assembly` | 合并 master 后（master `e306129`，merge `ebeb46e`）最终树：29 + 37 + 6 + 2 + 5 + 0 + 0 passed / 0 failed（`after_merge_suite.txt`）；合并前同一命令：29 + 30 + 2 + 5 passed；基线同一命令（实现回退）：28 + 30 + 2 既有全绿 + 新增 5 红 ⇒ 既有测试零删除/零 ignore，新增 6 个测试（1 个 dfm.rs 单测 + 5 个集成测试；master 侧新增的 WP-I10 测试计入 mcp lib 37/6）。 | 通过 |

> **合并 master 后的复验**：收尾执行 `git merge master`（master 前进到 `e306129`，merge commit `ebeb46e`，无冲突），并在合并树上重跑 `cargo fmt --all -- --check`（exit 0）、`cargo test -j 1 -p aether-mcp -p aether-assembly`（全绿，日志 `after_merge_suite.txt`）、`cargo test -j 1 -p aether-lang` 与 `cargo test -j 1 -p aether-app`（全绿）。master 侧 WP-I10 把 `evaluate` 重构为 `evaluate_with_overrides`，自动合并后本 WP 的步骤级体积重写位于 `evaluate_with_overrides` 内并继续通过三条判据。

补充实测（不属三条判据，但为同一类缺陷的加固）：

| 测试 | 结果 |
|---|---|
| `pattern_volume_fields_cover_every_hole`（新增） | 绿；6 孔 dV 从旧 −502.655 修为 −3,015.928949 |
| `empty_timeline_audit_is_explicitly_unsupported`（新增） | 绿；空时间线 audit 由 `supported:true` 改为 `unsupported` |
| `aether-app` 测试套件（受 audit 行为影响的上游） | `cargo test -j 1 -p aether-app`：全绿、0 failed（含 `gold_04` 仍断言到 WARN_FILLET_DEGRADED；日志 `aether_app_suite.txt`） |
| `aether-lang` 测试套件（求值器改动） | `cargo test -j 1 -p aether-lang`：全绿、0 failed（日志 `aether_lang_suite.txt`） |

**报数（规则：fixed / resolved / not_covered 同时出现）**

- 范围内条目：2（S12、S13）。
- `fixed` = **2**：S12（审计对错体盲 + 工具体假阳性两半）、S13（counterbore/pattern/跨 pipeline 的 volume 字段）在本轮默认构建判据下全部修复并有红→绿证据。
- `resolved` = **2**（同上；无「以显式拒绝冒充修复」的条目——S12/S13 都属于 S/A 类，但两条都用真实行为修复而非拒绝）。
- `not_covered` = **1**：S13 证据里的 E46（**OCCT 构建**下 OCCT-owned 句柄链 `volume_before=0`）未在 `--features occt` 构建中端到端复跑。修复位置在求值器层且按 `kernel.solid_metrics` 取真实体积（后端无关，`AutoKernel`/OCCT 路径同样会走），但本轮没有 occt 运行证据，故如实列为未覆盖。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

- 基线 commit：`73a61e8454af6b2bbd1331baff39486338492b15`（master，即本次工作树创建点）
- 方法：只回退实现文件（`git stash push -- crates/aether-assembly/src/dfm.rs crates/aether-lang/src/evaluator.rs crates/aether-mcp/src/introspection.rs crates/aether-mcp/src/tools.rs`），
  测试文件保留；跑 `cargo test -j 1 -p aether-mcp --test wp_s9_honesty -- --test-threads=1` → **exit 101、5/5 FAILED**；
  `git stash pop` 后同一命令 → **exit 0、5/5 passed**。原始日志：
  `docs/evidence/waves/WP-S9/proven_red_output.txt`、`after_fix_suite.txt`、`baseline_suite.txt`。
- 逐条修复前输出（原文摘录，完整见日志）：
  - `health_audit_flags_52pct_shrink`：`the -52.2% R40 body must be flagged by the health audit, got [] (register S12)`
  - `counterbore_volume_fields_agree`：`volume_before must equal the consuming solid's volume (32000.000000000), got 31607.300918301`
  - `dfm_no_false_positive_on_groove_tool`：`the groove tool body must not be reported with part errors, got [{"code":"ERR_CATASTROPHIC_OVERCUT","step_index":3,"severity":"ERROR",... "39600.0 -> 1152.0 mm^3"}] (register S12)`
  - 附带：`pattern_volume_fields_cover_every_hole`（97486.725877128 vs 100000）、
    `empty_timeline_audit_is_explicitly_unsupported`（`supported:true, issue_count:0` 的空审计）

## 4. 影响面

- 改动文件（5 个源文件 + 1 个新测试 + 证据）：
  - `crates/aether-lang/src/evaluator.rs`：+24 行，步骤级 volume 字段重写（动作 2）。
  - `crates/aether-mcp/src/introspection.rs`：+257/−固定行改动；新增 `BodyRole`、AST 角色分类、
    `GeometryAuditReport`、`ERR_FILLET_BBOX_SHRINK` 不变量；既有 5 类检查的 code/severity/message
    文案逐字保留。
  - `crates/aether-mcp/src/tools.rs`：+71 行；`McpWorkspaceState::snapshot_roles` 字段、apply/自愈
    后重算角色、audit payload 增加 `tool_body_steps`/`not_audited_as_part`、空时间线显式 unsupported、
    DFM 按角色分流。
  - `crates/aether-assembly/src/dfm.rs`：+136 行（含新单测）；新增 `DfmBodyRole` /
    `audit_snapshot_for_role`，`audit_snapshot` 行为不变。
  - `crates/aether-mcp/tests/wp_s9_honesty.rs`（新）：5 个集成测试。
  - `docs/evidence/waves/WP-S9/**`（proven_red.json、REPORT.md、三份原始日志）。
- **既有测试**：没有任何删除、重命名、ignore/skip、容差放宽或断言放松；既有测试计数在基线
  （28 assembly / 30 mcp lib / 2 wp_s10）与修复后（29 / 30 / 2）一一保留（多出的 1 个是新增的
  dfm.rs 单测）。唯一行为变化是对「空时间线审计」与「审计新增 ERROR 码」的改动，基线套件与
  `aether-app`/`aether-lang` 套件全绿证明无回归（`gold_04` 仍断言到 `WARN_FILLET_DEGRADED`）。
- **契约**：未触碰 `aether-contracts`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`；
  snapshot 结构体未加字段（角色只存在于 MCP 工作区状态，不进交付契约）。
- **Gate-S**：未改 `tools/gate_s/**`（红线）；按 §3 四件套提供候选用例草稿 `gate_s_cases_draft.json`（2 条：R40 健康审计、环槽工具体 DFM 拒绝），结构照 `tools/gate_s/cases/` 现有 schema（`kind: sequence` + `audit_issue_count`/`mcp_supported`），Lead 可原样并入 cases 后由 gate 跑；本 WP 未运行 gate_s。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **bbox 不变量是「充分检出」不是完备检出**：它能证明 R40 类错体必须报，但破损而不缩 bbox 的圆角
   仍可能漏。更完整的解是 WP-S4 的「实测体积减少量 = 请求圆角解析量」上下界（求值器拒绝非法 R40），
   本 WP 未实现该层（依赖 S4 分支，master 上不存在），R40 仍由审计报 ERROR 而非 Err——S4 落地后
   这里应改为双保险。
2. **E46 的 OCCT 端到端未复跑**（见 `not_covered=1`）：需要 `--features occt` 构建 + `union(a,a)`
   类用例的 `volume_delta` 实测；修复按构造覆盖该路径，但无本轮 occt 日志。
3. **自愈循环仍只修 `healing_warning`**：R40 类 `ERR_FILLET_BBOX_SHRINK` 暂不会触发自动补丁
   （S12 的「自愈对错体盲」只做了审计侧；修错体属 WP-S4）。
4. **工具体角色依赖 AST 的 `tool=`/`base=` 引用**：若用户把工具体单独存成最后一条 pipeline 的
   独立文件（EXAM §2.10 的 `b_groove` 独立评估情形），从几何上无法与零件区分，此时仍按零件审计。
   这是本 WP 的显式边界，未做几何启发式猜测（避免新的假阳性）。
5. 需 Lead 决策：无（若接受上述边界，本 WP 判据全绿；E46 occt 复跑建议并入 Lead 的 occt 门禁）。
