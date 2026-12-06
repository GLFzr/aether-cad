# WP-S9 报告 — 审计/DFM/volume 字段诚实（S12/S13）

- 工作树：`G:/newcad/.worktrees/WP-S9`，分支 `task/WP-S9`
- 基线：worktree 创建点 `master @ 73a61e8`；收尾已 `git merge master`（master `20354e0`，merge `411d1c6`，无冲突），终态以合并树为准
- WP-S4 关系（更正）：`task/WP-S4` **有**实现提交 `0ce7fa6 feat(invariants): evaluator-level fillet/chamfer geometric invariants`（2026-12-06 04:18），只是**未合入 master**。本 WP 未依赖/未 import 该未合并代码（避免分支依赖），而是在审计层按同一判据「自成一套」：请求半径 vs 实测生效半径、请求半径 vs 输入面跨度（`0ce7fa6` 的 request-fit 同一几何原理）；S4 合入后其求值器 `Err` 与本审计 ERROR 构成双保险，本 WP 测试对「求值器先行拒绝」做了条件兼容。
- WP-D1 的 mass 字段、WP-S2 的 D17 通道在本 WP 中未改动。

## 1. 做了什么（逐条对应 §4 动作编号）

**动作 1 —— `audit_geometry_health` 对错体不再盲，且不再对合法圆角误报（S12 前半，`health_audit_flags_52pct_shrink` / `legit_polygon_extrusion_fillet_not_flagged`）**

第一轮曾用「合法向内圆角不可能把 bbox 向内拉」作为 ERROR 判据；独立审查（`REVIEW.md` ④-P1）证明该前提对**多边形拉伸体**不成立：三角形拉伸 40×30×20 + `fillet(edges(convex), r=2)` 是合法圆角（实测混合半径 2.000 mm、体积 −3.04%、无降级警告），但 bbox 的 X/Y 极值本来是**尖锐顶点**，合法圆角把顶点倒圆必然使 bbox 内缩 1.9737/1.6056 mm —— 旧判据报 ERROR「requested radius does not fit the body」，是工具自身引入的假阳性。

本轮把判据改为**几何证据**（`crates/aether-mcp/src/introspection.rs`）：

1. **请求恢复**：`classify_snapshot_fillet_requests(module, count)` 从已解析 AST 恢复每个 `fillet(...)` 步的请求——`radius` 用 `parameter_env`（@param 默认值）+ `eval_expr_scalar` 求值（字面量与参数引用都可恢复），`target` 判定是否恰为 `edges(convex)`（可证明的「全部凸边」选择集）；结果按快照一对一对齐，存入 `McpWorkspaceState::snapshot_fillet_requests`，求值/自愈后重算。
2. **实测半径 vs 请求半径**：`new_blend_radii` 用「结果面数 vs 输入面数」按半径计数差识别本步新增的混合圆柱面，实测半径 < 请求 − 1e-6 相对容差 ⇒ `ERR_FILLET_RADIUS_NOT_BUILT`（ERROR）。这覆盖静默缩径（R20→7.681、R6→R0.49 类）。
3. **请求贴合输入**：当选择器恰为 `edges(convex)` 时，滚珠圆角在每条相邻面上有相距 r 的切触点，因此承载 2 条被选边的面必须满足 `2r ≤ 面跨度`（面跨度取该面 bbox 最小非退化边长，与 S4 `0ce7fa6` 的 request-fit 同一判据）；违反 ⇒ `ERR_FILLET_RADIUS_INFEASIBLE`（ERROR）。R40 体正是靠此判定：50 mm 高的侧面装不下 `2×40=80 mm` 切触（实测体积 400,000→191,313.377，−52.17%）。
4. **bbox 内缩只作提示**：`WARN_FILLET_BBOX_SHRINK`（WARNING，message 明确写「合法倒圆尖锐顶点也会内缩，不据此下结论」），**不再**存在 `ERR_FILLET_BBOX_SHRINK`。
5. **不可核验 = 显式 UNKNOWN**：请求无法恢复、上一步不是本步输入（体积 hand-off 不匹配）、结果无可测混合面时，报 `UNKNOWN_FILLET_UNVERIFIED`（severity `UNKNOWN`，带原因），绝不静默当健康。审计 payload 新增 `fillet_checks[{step_index, status, requested_radius_mm, measured_radius_mm, radius_identity, contact_span, detail}]`，把「哪些检查真的跑了」写清楚。

实测：R40 → `ERR_FILLET_RADIUS_INFEASIBLE`（ERROR, step 1，radius_identity=pass(40.000)、contact_span=infeasible）+ WARN bbox；三角形拉伸 r2 → **0 ERROR / 0 ERR_***，记录 `verified`（radius 2.000 / span pass）；合法 R2、合法 R4.9（去体积 48.7% 的 10 mm 圆角立方体）均无 ERROR。

**动作 2 —— volume_before/after/delta 自洽（S13，`counterbore_volume_fields_agree`）**

`crates/aether-lang/src/evaluator.rs` 在快照导出后按**步骤级**重写体积字段：`volume_before` 取本步真正消费的实体体积（显式 `base =` / `target =` 优先；复合特征取 pipeline 当前句柄；句柄级 before 为占位 0 的 E46 路径也在此修正），`volume_delta = volume_after − volume_before`。复合特征内部会跑多次布尔（counterbore = 通孔 + 沉孔腔；pattern = 每孔一次），旧实现取最后一个内部布尔的句柄级 before，导致只记最后一段切削。实测 counterbore（40×40×20 板，Ø5 通孔 + Ø10×4 沉孔）：旧 `before=31,607.301, dV=−235.619`（漏掉通孔 392.699）；新 `before=32,000, dV=−628.3185307`（通孔 392.699082 + 沉孔环 235.619449），且 `delta == after − before`、`before == 上一步 after`。pattern：6 孔 dV 从 −502.655 修为 −3,015.928949。

**动作 3 —— DFM 假阳性清零 / 区分工具体与最终件（S12 后半，`dfm_no_false_positive_on_groove_tool`）**

- `introspection.rs`：`BodyRole { PartBody, ConstructionToolBody }` + `classify_snapshot_body_roles`——AST 判定：某 pipeline 的实体被任意 `tool = <name>` 引用、从未被 `base=/target=` 引用、且不是模块最后一条 pipeline ⇒ 构建工具体（环槽工具体正是 `boolean_subtract(base=ring_o, tool=ring_i)` 的产物）。
- `GeometryHealthAuditor::audit_timeline_with_context`：工具体**跳过** `ERR_CATASTROPHIC_OVERCUT`（构造布尔本来就要削掉 97%，不是零件缺陷），拓扑检查（水密/微面/退化警告）保留；payload 显式给出 `tool_body_steps` 与 `not_audited_as_part[{role, reason, skipped_checks}]`。
- `crates/aether-assembly/src/dfm.rs`：新增 `DfmBodyRole` / `DfmAuditor::audit_snapshot_for_role`：工具体角色返回 `Err(reason)`（reason 说明不是制造零件），`audit_snapshot` 保持原样（`ManufacturedPart` 路径语义不变）。
- `tools.rs`：`aether_check_dfm_manufacturability` 按 active 步骤角色，对工具体返回 `tool_unsupported`（reason+hint），对最终件照常审计。

实测环槽工具体（180×110×2 外棱柱 − 178×108×2 内棱柱 = 1,152 mm³，构造切削 97.1%）：旧审计报 `ERR_CATASTROPHIC_OVERCUT (39600.0 -> 1152.0)`；新审计该步无 ERROR、该步列入 `tool_body_steps`、DFM 指向该步 `status: unsupported`、回退到最后一步 DFM 仍 `supported: true`。

**动作 4 —— 「查不出」不包装成「健康」**

- 空时间线 audit 原返回 `200`/`supported: true`/`issue_count: 0`（读起来就是「健康」），现改为 `tool_unsupported`（reason+hint）。
- 无法核验的 fillet 步骤报 `UNKNOWN_FILLET_UNVERIFIED`（不再静默跳过，见动作 1.5）；工具体排除显式记录；`fillet_checks` 明示每步检查覆盖。
- `aether_audit_geometry_health` 工具描述从过时的 `"Run 5-class ..."` 更新为对所有检查类别的如实列举（含 fillet 请求核验、bbox 提示、UNKNOWN）。

## 2. 完成判据自检

环境：`cd /g/newcad/.worktrees/WP-S9`；`PATH` 含 cargo；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S9`；`TMP/TEMP=G:/newcad/target/tmp`；`OCCT_ROOT=...`；全部 `-j 1`、输出先重定向再读。

| # | 判据 | 命令 | 实测值 | 结论 |
|---|---|---|---|---|
| 1 | `health_audit_flags_52pct_shrink` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty health_audit_flags_52pct_shrink -- --exact` | 1 passed；R40 −52.17% → `ERR_FILLET_RADIUS_INFEASIBLE`（ERROR, step1，切触证据 2×40mm 对 50mm 面）+ `WARN_FILLET_BBOX_SHRINK`（WARNING）；合法 R2/R4.9 无 ERROR | 通过 |
| 2 | `counterbore_volume_fields_agree` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty counterbore_volume_fields_agree -- --exact` | 1 passed；before=32,000、dV=−628.3185307 = 通孔 392.699082 + 沉孔环 235.619449，`dV == after − before` | 通过 |
| 3 | `dfm_no_false_positive_on_groove_tool` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty dfm_no_false_positive_on_groove_tool -- --exact` | 1 passed；工具体步无 ERROR、`tool_body_steps` 含 step 3、`not_audited_as_part` role/skipped 明确；DFM→unsupported；最终件 DFM→supported | 通过 |
| 4 | **P1 回归** `legit_polygon_extrusion_fillet_not_flagged` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty legit_polygon_extrusion_fillet_not_flagged -- --exact` | 1 passed；三角拉伸 r2：−3.046%、bbox 内缩 1.9737/1.6056 mm（复现旧误报触发条件），0 ERROR / 0 ERR_*，fillet 记录 verified（2.000mm / span pass） | 通过 |
| 5 | 不可核验路径（P3） `unverifiable_fillet_is_reported_as_unknown` | `cargo test -j 1 -p aether-mcp --test wp_s9_honesty unverifiable_fillet_is_reported_as_unknown -- --exact` | 1 passed；无请求上下文的 `audit_timeline()` 报 `UNKNOWN_FILLET_UNVERIFIED`（severity UNKNOWN），MCP 路径正常 verified | 通过 |
| 6 | 三条判据 proven-red | 见 `proven_red.json` / `proven_red_round2.json` | 基线 `73a61e8`（第一轮）：5/5 FAILED；旧判据 tip `d4bcf22`（第二轮，实现回退）：4/8 FAILED 含 P1 回归；恢复后 8/8 passed | 通过 |
| 7 | `cargo test -j 1 -p aether-mcp -p aether-assembly` 全绿；既有测试一个不少 | `cargo test -j 1 -p aether-mcp -p aether-assembly` | 合并 master `20354e0` 后：29 + 37 + 6 + 2 + 8 + 0 + 0 passed / 0 failed（`after_merge_round2_suite.txt`）；基线同命令（实现回退）：28 + 30 + 2 既有全绿 + 新增红；新增合并后无既有测试删除/改名/ignore/放宽 | 通过 |
| 8 | `fmt` / `clippy` | `cargo fmt --all -- --check`；`cargo clippy -j 1 -p aether-mcp -p aether-assembly -p aether-lang --all-targets -- -D warnings` | 均 exit 0（`fmt_round2.txt`、`clippy_round2.txt`） | 通过 |

补充实测：

| 测试/套件 | 结果 |
|---|---|
| `fillet_radius_reduction_is_flagged`（本轮新增） | 绿；R20→7.681 降级报 `ERR_FILLET_RADIUS_NOT_BUILT`（ERROR），`WARN_FILLET_DEGRADED` 保留，记录 radius_identity=fail |
| `pattern_volume_fields_cover_every_hole`（第一轮新增） | 绿；6 孔 dV −3,015.928949 |
| `aether-app` 套件（受 audit 行为影响的上游） | 合并树上 `cargo test -j 1 -p aether-app` 全绿 0 failed（`aether_app_round2_suite.txt`） |
| `aether-lang` / 既有 `wp_i10` / `wp_s10` | 全绿 0 failed |

**报数（规则：fixed / resolved / not_covered 同时出现）**

- 范围内条目：2（S12、S13）。
- `fixed` = **2**：S12（审计对错体盲 + 工具体假阳性 + 本轮 P1 误报修复 + 不可核验显式化）、S13（counterbore/pattern/跨 pipeline 的 volume 字段）在默认构建判据下全部修复，均有红→绿或回归证据。
- `resolved` = **2**（同上；无「以拒绝冒充修复」的条目）。
- `not_covered` = **1**：S13 证据里的 E46（**OCCT 构建**下 OCCT-owned 句柄链 `volume_before=0`）未在 `--features occt` 构建中端到端复跑；修复在求值器层按 `kernel.solid_metrics` 取真实体积（后端无关），但本轮无 occt 运行证据。另：本轮审计层只复现了 S4 的 radius-identity + request-fit；S4 的「体积减少量闭式上下界」未复现（见 §5）。

## 3. proven-red（commit sha / 用例名 / 修复前输出摘要）

**第一轮（S12/S13 原始缺陷，基线 master `73a61e8`）**：只回退实现文件、保留测试 → `cargo test -j 1 -p aether-mcp --test wp_s9_honesty -- --test-threads=1` = exit 101、5/5 FAILED；恢复 = 5/5 passed。日志 `proven_red_output.txt`。
- `health_audit_flags_52pct_shrink`：`the -52.2% R40 body must be flagged by the health audit, got [] (register S12)`
- `counterbore_volume_fields_agree`：`volume_before must equal the consuming solid's volume (32000.000000000), got 31607.300918301`
- `dfm_no_false_positive_on_groove_tool`：`got [{"code":"ERR_CATASTROPHIC_OVERCUT","step_index":3,"severity":"ERROR",... "39600.0 -> 1152.0 mm^3"}]`
- 附带：pattern（97486.725877128 vs 100000）、空审计（`supported:true, issue_count:0`）

**第二轮（P1 回归，旧判据 = 第一轮 tip `d4bcf22`，审查 `REVIEW.md` ④-P1）**：`git stash push -- crates/aether-mcp/src/introspection.rs crates/aether-mcp/src/tools.rs`（判据回退到 bbox ERROR），保留本轮测试 → exit 101、**4/8 FAILED**；`git stash pop` 后 8/8 passed。日志 `proven_red_round2_output.txt`、`proven_red_round2.json`。
- `legit_polygon_extrusion_fillet_not_flagged`：`a legal polygon-extrusion fillet must not be an ERROR, got [ERR_FILLET_BBOX_SHRINK ... 1.9737 mm on X, 1.6056 mm on Y ... requested radius does not fit the body]`（审查 P1 原文复现）
- `health_audit_flags_52pct_shrink`：`the infeasible R40 fillet must be flagged by the geometric fit check, got [ERR_FILLET_BBOX_SHRINK ...]`
- `fillet_radius_reduction_is_flagged`：`the silently reduced blend radius must be an ERROR, got [WARN_FILLET_DEGRADED, ERR_FILLET_BBOX_SHRINK]`
- `unverifiable_fillet_is_reported_as_unknown`：`an unverifiable fillet must be an explicit UNKNOWN, got []`
- 该轮 counterbore/pattern/dfm/empty 四项在旧判据下也通过（与 P1 改动无关），见 round2 证据 `unchanged_red_green_entries`。

## 4. 影响面

**写范围（相对计划 scope 的更正，供 Lead 显式接受）**

| 文件 | 实际改动 | 说明 |
|---|---|---|
| `crates/aether-assembly/src/dfm.rs` | +136 | 计划 scope 内：`DfmBodyRole` / `audit_snapshot_for_role` + 1 个单测 |
| `crates/aether-mcp/src/introspection.rs` | +661 / −13 | **超出计划行**（计划写 `honesty.rs`）；审计与角色/请求分类本就在此既有模块，放这里而不是 `honesty.rs` |
| `crates/aether-mcp/src/tools.rs` | +97 | **超出计划行**：工作区状态两个内部字段、apply/自愈后重算、audit/DFM payload 接线、工具描述更新 |
| `crates/aether-lang/src/evaluator.rs` | +39 | **超出计划行**（轻量 hunk）：S13 缺陷根因在求值器的步骤级 before 体积；备选是在 MCP 层补偿（更脆）。审查任务书允许「相关模块轻量 hunk」 |
| `crates/aether-mcp/tests/wp_s9_honesty.rs` | +589（新） | 8 个集成测试（含 P1 回归、不可核验、降级半径） |
| `docs/evidence/waves/WP-S9/**` | 新 | REPORT/REVIEW 引用/proven_red(×2)/原始日志/Gate-S 用例草稿 |
| `crates/aether-mcp/src/honesty.rs` | **0** | 更正：任务书前提「honesty.rs 有改动」不成立；MCP 诚实信封模块未改，审计逻辑在既有 `introspection.rs` |

**其它**
- **既有测试**：无删除/重命名/ignore/skip/容差放宽/断言放松。基线（实现回退）同命令既有 28 assembly / 30 mcp lib / 2 wp_s10 全绿；合并 master 后 29 / 37 / 6 / 2 / 8 全绿（新测试全部为新增；`dfm.rs` 新增 1 个单测）。
- **契约**：未触碰 `aether-contracts`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**`；snapshot 结构体未加字段（角色/请求只存在于 MCP 工作区状态）。
- **行为变化（有意，且都在审计/DFM 工具面）**：新增 `ERR_FILLET_RADIUS_NOT_BUILT` / `ERR_FILLET_RADIUS_INFEASIBLE` / `WARN_FILLET_BBOX_SHRINK` / `UNKNOWN_FILLET_UNVERIFIED`；空时间线 audit → unsupported；DFM 工具体 → unsupported；工具描述从 `"5-class"` 改为如实列举。
- **Gate-S**：未改 `tools/gate_s/**`；候选用例草稿 `gate_s_cases_draft.json`（R40 健康审计、环槽工具体 DFM 拒绝）待 Lead 并入。注意：`WARN_FILLET_BBOX_SHRINK` 会让「含多边形拉伸+合法圆角」模型的 `audit_issue_count` 基线 +1（诚实提示，但 Gate-S 基线需 Lead 复核）。
- **合并**：收尾 `git merge master`（master `20354e0`，merge `411d1c6`，无冲突），合并树上重跑 fmt/clippy/两套件/app 全绿。

## 5. 未解决 / 风险 / 需要 Lead 决策的点

1. **请求贴合检查只对可证明的 `edges(convex)` 生效**：其它选择器（如 `edges(convex && parallel(+Z))`）只做「实测半径 == 请求半径」核验，跨度检查记 `radius_verified_span_unchecked`（显式，不当作健康）；S4 的「体积减少量闭式上下界」本轮未复现，因此「半径正确但选择器不可证明」的错体仍可能漏（这是显式边界，不是静默放行）。
2. **P1 修复方式**：bbox 内缩已降级为 WARNING；`legit_polygon_extrusion_fillet_not_flagged` 钉住回归（旧判据红、新判据绿）。若 Lead 要求「bbox 连 WARNING 都不要」，可去掉该提示（但会失去一条廉价线索）。
3. **S4 合入后的兼容性**：测试对「求值器先行拒绝 R40/降级圆角」做了条件兼容（拒绝时断言拒绝原因），合并 S4 后不会因 `apply` 变 Err 而红；届时审计的 fit ERROR 对 R40 可能不可达（双保险），`ERR_FILLET_RADIUS_NOT_BUILT` 仍用于半径不符的结果。
4. `new_blend_radii` 用「面数/半径计数差」识别本步新增混合面：若某步不产生可测混合面（自由曲面/无 provenance 的后端），记为 `unverifiable`（显式 UNKNOWN），不是通过。
5. **E46 的 OCCT 端到端未复跑**（`not_covered=1`）：需 `--features occt` 构建 + `union(a,a)` 类用例 `volume_delta` 实测；建议并入 Lead 的 occt 门禁。
6. **自愈循环仍只修 `healing_warning`**，不自动修新 ERROR/UNKNOWN（S12 的「自愈对错体盲」只做了审计侧；修错体属 WP-S4）。
7. **工具体角色判定依赖 AST `tool=`/`base=` 引用**：工具体单独存成最后一条 pipeline 时无法与零件区分（显式边界，不做几何猜测以免新假阳性）。
