# WP-S9 报告 — 审计/DFM/volume 字段诚实（S12/S13）

- 工作树：`G:/newcad/.worktrees/WP-S9`，分支 `task/WP-S9`
- 基线：worktree 创建点 `master @ 73a61e8`；收尾已 `git merge master`（master `cd3e41b`，merge `c2432a4`，无冲突），终态以合并树为准
- WP-S4 关系（更正）：`task/WP-S4` **有**实现提交 `0ce7fa6 feat(invariants): evaluator-level fillet/chamfer geometric invariants`（2026-12-06 04:18），只是**未合入 master**。本 WP 未依赖/未 import 该未合并代码（避免分支依赖），而是在审计层按同一判据「自成一套」：请求半径 vs 实测生效半径、请求半径 vs 输入面切触跨度（与 `0ce7fa6` 的 request-fit 同一几何原理）；S4 合入后其求值器 `Err` 与本审计 ERROR 构成双保险，本 WP 测试对「求值器先行拒绝」做了条件兼容。
- WP-D1 的 mass 字段、WP-S2 的 D17 通道在本 WP 中未改动。
- 两轮独立审查记录在 `REVIEW.md`：第一轮 P1（bbox 误报多边形拉伸合法圆角）已修；第二轮 P1′（面跨度用 face-bbox 投影低估斜置面）已在本轮修复并钉住回归。

## 1. 做了什么（逐条对应 §4 动作编号）

**动作 1 —— `audit_geometry_health` 对错体不再盲、且不对合法圆角误报（S12 前半，`health_audit_flags_52pct_shrink` / `legit_polygon_extrusion_fillet_not_flagged` / `slanted_face_fillet_not_flagged`）**

判据历经两轮误报修复，最终形态是**几何证据**（`crates/aether-mcp/src/introspection.rs`）：

1. **请求恢复**：`classify_snapshot_fillet_requests(module, count)` 从已解析 AST 恢复每个 `fillet(...)` 步的请求——`radius` 经 `parameter_env`（@param 默认值）+ `eval_expr_scalar` 求值（字面量与参数引用都可恢复），`target` 判定是否恰为 `edges(convex)`；按快照一对一对齐存入 `McpWorkspaceState::snapshot_fillet_requests`，求值/自愈后重算。
2. **实测半径 vs 请求半径**：`new_blend_radii` 用「结果面数 vs 输入面数」的半径计数差识别本步新增混合圆柱面；实测半径 < 请求 − 1e-6 相对容差时按**权威 severity 单报**：
   - 引擎已披露降级（`healing_warning` 存在）⇒ 只保留 `WARN_FILLET_DEGRADED`（WARNING），fillet 记录 `status: degraded` / `radius_identity: fail`，**不再重复报 ERROR**；
   - 静默减径（无 warning）⇒ `ERR_FILLET_RADIUS_NOT_BUILT`（ERROR）。
3. **请求贴合输入（可证明时）**：仅对 `edges(convex)` 选择集，在**面平面内**证明：承载 ≥2 条被选边的平面，只取**切向平行的边对**（`|t1·t2| ≥ 1−1e-6`），跨度 = 两条边线沿面内法向 `t1×face_normal` 的**真实线距**（过边中点）；`2r > 线距` ⇒ `ERR_FILLET_RADIUS_INFEASIBLE`（ERROR）。非平行边对（顶点处由顶点混合处理）与曲面面不产生跨度断言；无可证明边对时记录 `contact_span: not_provable` / `status: radius_verified_span_unchecked`（部分核验，不冒充健康）。R40 体靠「50 mm 高的侧面装不下 2×40=80 mm 切触」判定；斜置面用面内线距（梯形 500/1005 mm、菱形 30/44.72 mm）而不再用 bbox 投影（100/20 mm 的误读）。
4. **bbox 内缩只作提示**：`WARN_FILLET_BBOX_SHRINK`（WARNING，message 明确「合法倒圆尖锐顶点也会内缩，不据此下结论」），不存在 `ERR_FILLET_BBOX_SHRINK`。
5. **不可核验 = 显式 UNKNOWN**：请求无法恢复、上一步不是本步输入（体积 hand-off 不匹配）、结果无可测混合面时，报 `UNKNOWN_FILLET_UNVERIFIED`（severity `UNKNOWN`，带原因），绝不静默当健康。payload 含 `fillet_checks[{step_index, status, requested_radius_mm, measured_radius_mm, radius_identity, contact_span, detail}]`。

实测：R40 → `ERR_FILLET_RADIUS_INFEASIBLE`（ERROR, step 1，radius_identity=pass(40.000)、contact_span=infeasible）+ bbox 提示；三角形拉伸 r2（−3.046%、bbox 内缩 1.97/1.61 mm，合法）→ 0 ERROR、记录 verified；梯形拉伸 r51（斜侧面 1005×500，旧判据误报 100 mm）→ 0 ERROR、记录 verified（实测 51.000）；菱形拉伸 r13（斜侧面 44.72×30，旧判据误报 20 mm）→ 0 ERROR、记录 verified（实测 13.000）；合法 R2 / 合法 R4.9（去体积 48.7%）均无 ERROR。

**动作 2 —— volume_before/after/delta 自洽（S13，`counterbore_volume_fields_agree`）**

`crates/aether-lang/src/evaluator.rs` 在快照导出后按**步骤级**重写体积字段：`volume_before` 取本步真正消费的实体体积（显式 `base =` / `target =` 优先；复合特征取 pipeline 当前句柄；句柄级 before 为占位 0 的 E46 路径也在此修正），`volume_delta = volume_after − volume_before`。复合特征内部会跑多次布尔（counterbore = 通孔 + 沉孔腔；pattern = 每孔一次），旧实现取最后一个内部布尔的句柄级 before，导致只记最后一段切削。实测 counterbore（40×40×20 板，Ø5 通孔 + Ø10×4 沉孔）：旧 `before=31,607.301, dV=−235.619`（漏掉通孔 392.699）；新 `before=32,000, dV=−628.3185307`（通孔 392.699082 + 沉孔环 235.619449），且 `delta == after − before`、`before == 上一步 after`。pattern：6 孔 dV 从 −502.655 修为 −3,015.928949。

**动作 3 —— DFM 假阳性清零 / 区分工具体与最终件（S12 后半，`dfm_no_false_positive_on_groove_tool`）**

- `introspection.rs`：`BodyRole { PartBody, ConstructionToolBody }` + `classify_snapshot_body_roles`——AST 判定：某 pipeline 的实体被任意 `tool = <name>` 引用、从未被 `base=/target=` 引用、且不是模块最后一条 pipeline ⇒ 构建工具体（环槽工具体正是 `boolean_subtract(base=ring_o, tool=ring_i)` 的产物）。
- `GeometryHealthAuditor::audit_timeline_with_context`：工具体**跳过** `ERR_CATASTROPHIC_OVERCUT`（构造布尔本来就要削掉 97%，不是零件缺陷），拓扑检查保留；payload 显式给出 `tool_body_steps` 与 `not_audited_as_part[{role, reason, skipped_checks}]`。
- `crates/aether-assembly/src/dfm.rs`：新增 `DfmBodyRole` / `DfmAuditor::audit_snapshot_for_role`：工具体角色返回 `Err(reason)`，`audit_snapshot` 保持原样（`ManufacturedPart` 路径语义不变）。
- `tools.rs`：`aether_check_dfm_manufacturability` 按 active 步骤角色，对工具体返回 `tool_unsupported`（reason+hint），对最终件照常审计。

实测环槽工具体（180×110×2 外棱柱 − 178×108×2 内棱柱 = 1,152 mm³，构造切削 97.1%）：旧审计报 `ERR_CATASTROPHIC_OVERCUT (39600.0 -> 1152.0)`；新审计该步无 ERROR、该步列入 `tool_body_steps`、DFM 指向该步 `status: unsupported`、回退到最后一步 DFM 仍 `supported: true`。

**动作 4 —— 「查不出」不包装成「健康」**

- 空时间线 audit 原返回 `200`/`supported: true`/`issue_count: 0`（读起来就是「健康」），现改为 `tool_unsupported`（reason+hint）。
- 无法核验的 fillet 步骤报 `UNKNOWN_FILLET_UNVERIFIED`（不再静默跳过）；工具体排除显式记录；`fillet_checks` 明示每步检查覆盖。
- `aether_audit_geometry_health` 工具描述从过时的 `"Run 5-class ..."` 更新为对所有检查类别的如实列举（含 fillet 请求核验、bbox 提示、UNKNOWN）。

## 2. 完成判据自检

环境：`cd /g/newcad/.worktrees/WP-S9`；`PATH` 含 cargo；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S9`；`TMP/TEMP=G:/newcad/target/tmp`；`OCCT_ROOT=...`；全部 `-j 1`、输出先重定向再读。

| # | 判据 | 命令 | 实测值 | 结论 |
|---|---|---|---|---|
| 1 | `health_audit_flags_52pct_shrink` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty health_audit_flags_52pct_shrink -- --exact` | 1 passed；R40 −52.17% → `ERR_FILLET_RADIUS_INFEASIBLE`（ERROR, step1，面内平行边线距 50 mm vs 2r=80 mm）+ `WARN_FILLET_BBOX_SHRINK`（WARNING）；合法 R2/R4.9 无 ERROR | 通过 |
| 2 | `counterbore_volume_fields_agree` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty counterbore_volume_fields_agree -- --exact` | 1 passed；before=32,000、dV=−628.3185307 = 通孔 392.699082 + 沉孔环 235.619449，`dV == after − before` | 通过 |
| 3 | `dfm_no_false_positive_on_groove_tool` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty dfm_no_false_positive_on_groove_tool -- --exact` | 1 passed；工具体步无 ERROR、`tool_body_steps` 含 step 3、`not_audited_as_part` role/skipped 明确；DFM→unsupported；最终件 DFM→supported | 通过 |
| 4 | P1 回归 `legit_polygon_extrusion_fillet_not_flagged` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty legit_polygon_extrusion_fillet_not_flagged -- --exact` | 1 passed；三角拉伸 r2：−3.046%、bbox 内缩 1.9737/1.6056 mm（复现旧误报触发条件），0 ERROR / 0 ERR_*，记录 verified（2.000 mm） | 通过 |
| 5 | **P1′ 回归** `slanted_face_fillet_not_flagged` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty slanted_face_fillet_not_flagged -- --exact` | 1 passed；梯形拉伸 r51（旧判据误报「face #4 仅 100.000 mm、需 102.000」）→ 0 ERROR、verified（实测 51.000）；菱形拉伸 r13（旧判据误报 20 mm）→ 0 ERROR、verified（实测 13.000） | 通过 |
| 6 | 降级半径单报 `fillet_radius_reduction_is_flagged` | 同上 `-- --exact` | 1 passed；R20→7.681 仅 `WARN_FILLET_DEGRADED`（无重复 ERROR），记录 `status: degraded / radius_identity: fail`；静默减径仍走 `ERR_FILLET_RADIUS_NOT_BUILT` | 通过 |
| 7 | 不可核验路径（P3） `unverifiable_fillet_is_reported_as_unknown` | 同上 `-- --exact` | 1 passed；无请求上下文的 `audit_timeline()` 报 `UNKNOWN_FILLET_UNVERIFIED`（severity UNKNOWN），MCP 路径 verified | 通过 |
| 8 | 三条判据 proven-red（三轮） | 见 `proven_red.json` / `proven_red_round2.json` / `proven_red_round3.json` | 基线 `73a61e8`（第一轮）5/5 FAILED；旧判据 `d4bcf22`（第二轮）4/8 FAILED；旧判据 `82e6b9c`（第三轮）2/9 FAILED（含 P1′ 回归）；恢复后各全绿 | 通过 |
| 9 | `cargo test -j 1 -p aether-mcp -p aether-assembly` 全绿；既有测试一个不少 | `cargo test -j 1 -p aether-mcp -p aether-assembly` | 合并 master `cd3e41b` 后：29 + 37 + 6 + 2 + 9 + 0 + 0 passed / 0 failed（`after_merge_round3_suite.txt`）；基线同命令（实现回退）：28 + 30 + 2 全绿 + 新增红；无既有测试删除/改名/ignore/放宽 | 通过 |
| 10 | `fmt` / `clippy` | `cargo fmt --all -- --check`；`cargo clippy -j 1 -p aether-mcp -p aether-assembly -p aether-lang --all-targets -- -D warnings` | 均 exit 0（`fmt_round3.txt`、`clippy_round3.txt`） | 通过 |

补充：`pattern_volume_fields_cover_every_hole`（6 孔 dV −3,015.928949）、`aether-app` 套件（合并树全绿 0 failed，`aether_app_round3_suite.txt`）、`aether-lang` / `wp_i10` / `wp_s10` 全绿。

**报数（规则：fixed / resolved / not_covered 同时出现）**

- 范围内条目：2（S12、S13）。
- `fixed` = **2**：S12（审计对错体盲 + 工具体假阳性 + 两轮合法几何误报修复 + 不可核验显式化）、S13（counterbore/pattern/跨 pipeline 的 volume 字段）在默认构建判据下全部修复，均有红→绿或回归证据。
- `resolved` = **2**（同上；无「以拒绝冒充修复」的条目）。
- `not_covered` = **1**：S13 证据里的 E46（**OCCT 构建**下 OCCT-owned 句柄链 `volume_before=0`）未在 `--features occt` 构建中端到端复跑；修复在求值器层按 `kernel.solid_metrics` 取真实体积（后端无关），但本轮无 occt 运行证据。另：请求贴合的「体积减少量闭式上下界」（S4 第二半）未复现（见 §5）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

**第一轮（S12/S13 原始缺陷，基线 master `73a61e8`）**：只回退实现、保留测试 → `--test wp_s9_honesty` = exit 101、5/5 FAILED；恢复 5/5 passed。日志 `proven_red_output.txt`。
- `health_audit_flags_52pct_shrink`：`the -52.2% R40 body must be flagged by the health audit, got [] (register S12)`
- `counterbore_volume_fields_agree`：`volume_before must equal the consuming solid's volume (32000.000000000), got 31607.300918301`
- `dfm_no_false_positive_on_groove_tool`：`got [{"code":"ERR_CATASTROPHIC_OVERCUT","step_index":3,...,"39600.0 -> 1152.0 mm^3"}]`
- 附带：pattern（97486.725877128 vs 100000）、空审计（`supported:true, issue_count:0`）

**第二轮（P1 回归，旧判据 = tip `d4bcf22`，审查 ④-P1）**：回退 `introspection.rs`+`tools.rs` 到第一轮 → exit 101、**4/8 FAILED**；恢复 8/8。日志 `proven_red_round2_output.txt` / `proven_red_round2.json`。
- `legit_polygon_extrusion_fillet_not_flagged`：`a legal polygon-extrusion fillet must not be an ERROR, got [ERR_FILLET_BBOX_SHRINK ... 1.9737 mm on X, 1.6056 mm on Y ... requested radius does not fit the body]`
- 另：R40（旧码用 bbox 而非 fit）、半径降级（旧策略）、不可核验（旧静默）各 1 条。

**第三轮（P1′ 回归，旧判据 = tip `82e6b9c`，审查第二轮 ④-P1′）**：只回退 `introspection.rs` 到第二轮 → exit 101、**2/9 FAILED**；恢复 9/9。日志 `proven_red_round3_output.txt` / `proven_red_round3.json`。
- `slanted_face_fillet_not_flagged`：`trapezoid R51: a legal slanted-face fillet must not be an ERROR, got [..., ERR_FILLET_RADIUS_INFEASIBLE "face #4 is only 100.000 mm across and carries 4 selected edge(s), so the feature needs 102.000 mm ... volume 450000000.0 -> 443046181.23305225 mm^3"]`（审查 P1′ 原文复现）
- `fillet_radius_reduction_is_flagged`：`a disclosed reduction must not be duplicated as an ERROR`（旧策略重复报 WARN+ERROR）
- 该轮其余 7 项在旧判据下也通过（与 P1′ 改动无关）。

## 4. 影响面

**写范围（相对计划 scope 的更正，供 Lead 显式接受）**

| 文件 | 实际改动（vs master `cd3e41b`） | 说明 |
|---|---|---|
| `crates/aether-assembly/src/dfm.rs` | +136 | 计划 scope 内：`DfmBodyRole` / `audit_snapshot_for_role` + 1 个单测 |
| `crates/aether-mcp/src/introspection.rs` | +736 / −13 | **超出计划行**（计划写 `honesty.rs`）；审计、角色分类、请求恢复本就在此既有模块 |
| `crates/aether-mcp/src/tools.rs` | +97 | **超出计划行**：工作区两个内部字段、apply/自愈后重算、audit/DFM payload 接线、工具描述更新 |
| `crates/aether-lang/src/evaluator.rs` | +39 | **超出计划行**（轻量 hunk）：S13 缺陷根因在求值器步骤级 before 体积；备选 MCP 层补偿更脆。审查任务书允许「相关模块轻量 hunk」 |
| `crates/aether-mcp/tests/wp_s9_honesty.rs` | +680（新） | 9 个集成测试（含 P1、P1′ 回归、降级单报、不可核验） |
| `docs/evidence/waves/WP-S9/**` | 新 | REPORT / 审查 REVIEW.md（两轮）/ proven_red ×3 / 原始日志 / Gate-S 用例草稿 |
| `crates/aether-mcp/src/honesty.rs` | **0** | 更正：任务书前提「honesty.rs 有改动」不成立；MCP 诚实信封模块未改 |

**其它**
- **既有测试**：无删除/重命名/ignore/skip/容差放宽/断言放松。基线（实现回退）既有 28 assembly / 30 mcp lib / 2 wp_s10 全绿；合并 master 后 29 / 37 / 6 / 2 / 9 全绿（新测试全部新增；`dfm.rs` 新增 1 个单测）。
- **契约**：未触碰 `aether-contracts`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`；snapshot 结构体未加字段（角色/请求只存在于 MCP 工作区状态）。
- **行为变化（有意，均在审计/DFM 工具面）**：新增 `ERR_FILLET_RADIUS_NOT_BUILT` / `ERR_FILLET_RADIUS_INFEASIBLE` / `WARN_FILLET_BBOX_SHRINK` / `UNKNOWN_FILLET_UNVERIFIED`；披露的降级保持单条 WARN（权威 severity）；空时间线 audit → unsupported；DFM 工具体 → unsupported；`tools.rs` 描述从 `"5-class"` 更新为如实列举。
- **Gate-S（Lead 统一处理）**：未改 `tools/gate_s/**`；候选用例草稿 `gate_s_cases_draft.json`（R40 健康审计、环槽工具体 DFM 拒绝）。注意：`WARN_FILLET_BBOX_SHRINK`（多边形拉伸合法圆角）与 `UNKNOWN_FILLET_UNVERIFIED` 会让相关模型的 `audit_issue_count` +1；`audit_issue_count` 用例若覆盖此类模型，基线需由 Lead 复核（gate 侧统一处理）。
- **合并**：收尾 `git merge master`（master `cd3e41b`，merge `c2432a4`，无冲突），合并树上重跑 fmt/clippy/两套件/app 全绿。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **请求贴合检查的覆盖边界**：只对 `edges(convex)` 且输入含**平面面 + 平行被选边对**时给出跨度证明（这是唯一可证明 `2r` 反压的场景）；非平行边对（顶点混合）、曲面面、其它选择器记为 `radius_verified_span_unchecked` / `contact_span: not_provable`（显式部分核验，不冒充健康）。S4 的「体积减少量闭式上下界」本轮未复现，因此「半径正确、选择器不可证明」的错体仍可能漏（显式边界）。
2. **两轮误报的教训已固化**：bbox 只做 WARNING；面跨度必须取面内真实线距（P1′ 回归 `slanted_face_fillet_not_flagged` 钉住梯形 51/菱形 13，旧判据红）。
3. **降级半径策略**：披露降级 = 单条 `WARN_FILLET_DEGRADED`（权威），静默减径 = `ERR_FILLET_RADIUS_NOT_BUILT`；这样既不重复报，也保持既有 `gold_04` 断言不变。若 Lead 希望降级也升级 ERROR，会与既有断言冲突，需要 case_change_record 决策。
4. **S4 合入后的兼容性**：测试对「求值器先行拒绝 R40/降级圆角」做了条件兼容（拒绝时断言拒绝原因），合并不因 `apply` 变 Err 而红；届时审计的 fit ERROR 对 R40 可能不可达（双保险）。
5. **E46 的 OCCT 端到端未复跑**（`not_covered=1`）：需 `--features occt` 构建 + `union(a,a)` 类用例 `volume_delta` 实测；建议并入 Lead 的 occt 门禁。
6. **自愈循环仍只修 `healing_warning`**，不自动修新 ERROR/UNKNOWN（S12 的「自愈对错体盲」只做审计侧；修错体属 WP-S4）。
7. **工具体角色判定依赖 AST `tool=`/`base=` 引用**：工具体单独存成最后一条 pipeline 时无法与零件区分（显式边界，不做几何猜测以免新假阳性）。
