# WP-S9 独立审查报告（REVIEW）

- 审查对象：分支 `task/WP-S9`，worktree `G:/newcad/.worktrees/WP-S9`，HEAD `d4bcf22`（分支 tip，无后续提交）
- 对比基线：`master @ e306129`；`git merge-base master HEAD == e306129`，即 HEAD 已完整包含 master，`git diff master...HEAD` 只含 WP-S9 改动
- 报告/证据：`docs/evidence/waves/WP-S9/{REPORT.md,proven_red.json,...}`（作者基线写的是 `73a61e8`，为 worktree 创建点；master 此后前进到 `e306129`，已 merge 为 `ebeb46e`）
- 审查人：rev-s9（独立审查代理，未参与实现）
- 审查方式：读 diff/源码 + 在合并树上复跑判据 + 三次破坏性回滚 + 额外最小复现探针（探针在仓外 `G:/newcad/target/tmp/s9probe`，未进仓）
- 红线遵守：只新增本文件；未改代码/测试、未提交；结束时 `git status` 除本文件外干净，HEAD 仍为 `d4bcf22`

## ① 判定

**有条件可信。** 三条完成判据都真实绿、proven-red 真实、无既有测试删改、契约 0 改动；但本 WP 新增的 `ERR_FILLET_BBOX_SHRINK` 不变量存在**可复现的合法几何假阳性**，且 REPORT 对不变量的普适性表述与个别证据文字不实。条件如下（C1 为阻塞级）：

- **C1（阻塞级，合并前处理）**：修复/收窄 `ERR_FILLET_BBOX_SHRINK` 的触发条件，或把它降级为 WARNING 并在 message/REPORT 明示“bbox 极值由顶点/斜边给出时合法圆角也会内缩”；并补一条“多边形拉伸体 + 合法圆角不被误报”的回归用例。证据见④-P1。
- **C2（流程）**：Lead 显式接受写范围扩大：实际改了 `crates/aether-mcp/src/introspection.rs`（+254/−3）与 `crates/aether-mcp/src/tools.rs`（+63/−8），超出 `NEXT_ROUND_PLAN_V3.md:117` 声明的 scope（`honesty.rs`、`dfm.rs`）；`evaluator.rs`（+39）超出计划行但属于本次审查任务书允许的“轻量 hunk”。`honesty.rs` 实际 **0 改动**——审查任务书“honesty.rs +44 行”的前提与分支不符。已验证 `aether-contracts`、`docs/evidence/T15.0b_contract.md`、`tools/gate_s/**` 零改动。
- **C3（证据文字）**：合并前修正 REPORT 的失实/不精确表述：`REPORT.md:5` 称“`task/WP-S4` 无增量”不成立（`git show 0ce7fa6`：S4 实现提交 2026-12-06 04:18 已存在于 `task/WP-S4`，只是未合 master；REPORT 写于 04:45）；`REPORT.md:107-110` 行数（evaluator 写 +24、实际 +39；introspection 写 +257、实际 +254/−3）；`crates/aether-mcp/src/tools.rs:232` 工具描述仍写 “5-class”，代码已有 6 类检查（`introspection.rs:164-265`）。

若 Lead 的合并标准是“不得引入新的假阳性”，则 C1 修好前本 WP 应视为**不可信**（判据本身仍绿，但工具输出会在合法模型上报 ERROR，与 S12“假阳性清零”的目标相悖）。

## ② 判据复跑表

环境：`cd /g/newcad/.worktrees/WP-S9`；`PATH=/c/Users/zsfzr/.cargo/bin`；`CARGO_TARGET_DIR=G:/newcad/target/wt/WP-S9`；`TMP/TEMP=G:/newcad/target/tmp`；`OCCT_ROOT=...`；全部 `-j 1`、输出重定向后读取。

| # | 命令/判据 | 实测 | exit |
|---|---|---|---|
| 1 | `cargo test -j 1 -p aether-mcp -p aether-assembly` | `aether-assembly` 29 passed/0 failed；`aether-mcp` lib 37/0；`wp_i10_design_table` 6/0；`wp_s10_mcp_decompile` 2/0；`wp_s9_honesty` 5/0；doc-tests 0/0 | 0 |
| 2 | `health_audit_flags_52pct_shrink`（`--test wp_s9_honesty ... -- --exact`） | 1 passed；R40 体 −52.1716%，审计报 `ERR_FILLET_BBOX_SHRINK`（ERROR，step 1），apply 的 `health_issues` 同带；合法 R2 / R4.9 不报 | 0 |
| 3 | `counterbore_volume_fields_agree`（同上） | 1 passed；`before=32000`、`dV=−628.3185307`＝通孔 392.6990817+沉孔环 235.6194490，`dV==after−before` | 0 |
| 4 | `dfm_no_false_positive_on_groove_tool`（同上） | 1 passed；工具体步无 ERROR、`tool_body_steps` 含 step 3、`not_audited_as_part` 明确 role/skipped；DFM→`unsupported`；回退最终件→`supported` | 0 |
| 5 | 补充：`cargo test -j 1 -p aether-lang` / `-p aether-app` | 全绿（lang 多套件 11/7/2/1/8…；app 全部 0 failed），与前两套件 exit 0 | 0 |
| 6 | 补充：`cargo fmt --all -- --check` | 空输出 | 0 |

与 REPORT 对数：合并树计数 `29+37+6+2+5+0+0`、0 failed 与 `after_merge_suite.txt` 一致。既有测试比对：`git diff master...HEAD` 中测试相关只有**新增** `crates/aether-mcp/tests/wp_s9_honesty.rs`（378 行）与 `dfm.rs` 内新增 1 个单测；无既有测试被删/改/`ignore`/放宽容差（删除行仅来自实现文件 11 行）。

## ③ 破坏性验证记录

每次改动后 `cargo test` 日志均出现 `Compiling aether-*`，证明红/绿来自重新编译而非复用旧产物；实验后 `git checkout -- <file>` 恢复，`git status` 干净。

| 实验 | 临时改动 | 预期 | 实测 | 恢复后 |
|---|---|---|---|---|
| ① R40 判定永不报警 | `introspection.rs:261` 条件改为 `if false && !skipped_checks.contains(...)` | `health_audit_flags_52pct_shrink` 红 | **FAILED**（panic at `wp_s9_honesty.rs:81`：`the -52.2% R40 body must be flagged ... got []`），exit 101 | 恢复+全绿 |
| ② dV 退回“只算沉孔环” | `evaluator.rs:276` 的 composite 列表去掉 `"counterbore"`（回到 kernel 内部最后一次布尔的 before） | `counterbore_volume_fields_agree` 红 | **FAILED**（panic at `wp_s9_honesty.rs:173`：`(32000.000000000), got 31607.300918301`，即旧实现少算通孔 392.699），exit 101 | 恢复+全绿 |
| ③ 去掉工具体豁免 | `introspection.rs:100` 分类条件追加 `&& false`（全部按 PartBody） | `dfm_no_false_positive_on_groove_tool` 红 | **FAILED**（panic at `wp_s9_honesty.rs:283`：恢复出 `ERR_CATASTROPHIC_OVERCUT 39600.0 -> 1152.0`，与 S12 审计现场一致），exit 101 | 恢复+全绿 |

恢复后再次跑完整套件（`full_suite_restored.txt`）：`Compiling aether-mcp ... Finished`，29+37+6+2+5 passed / 0 failed，exit 0；`wp_s9_honesty` 5/5 绿。三条判据的破坏性敏感性成立，不是同义反复。

## ④ 问题清单（按严重度）

**P1（阻塞级）新增 bbox 不变量对合法圆角误报（工具引入新的假阳性）**
- 代码：`crates/aether-mcp/src/introspection.rs:254-265`（第 6 类检查）、`:299-307`（任一轴 bbox 内缩即报）、`:340-361`（message 断言“合法圆角不可能内缩极值面/请求半径不适用”）。
- 最小复现（仓外探针，走 shipped `dispatch_mcp_tool`）：
  源码 `sketch tri { p0=[0,0]; p1=[40,0]; p2=[20,30]; 三条 line }`＋`extrude(sketch=tri, distance=20mm) |> fillet(target=edges(convex), radius=2mm)`。
  结果：`apply supported=true`；`volume 12000 → 11634.452 mm³（−3.04%）`、snapshot 实测混合半径 `2.000 mm`（无降级 warning）；但 `audit issue_count=1`，报
  `ERR_FILLET_BBOX_SHRINK ... pulled the solid's bounding box inward by 1.9737 mm on X, 1.6056 mm on Y ... the requested radius does not fit the body`。
  该体圆角切除量 365.5 mm³ 与闭式解（3 条竖直棱 R2≈167.7 + 上下周边≈192.5，合计≈360）同量级，属合法 rolling-ball 圆角；−3.0% 体积、bbox 内缩是因为三角形拉伸体的 X/Y 极值本来就落在**顶点**上，圆角把顶点倒圆合法地把极值向内挪。
- 根因：不变量“合法的向内圆角不可能把 bbox 向内拉”只对“bbox 极值由平面/切面给出”的体（box/cylinder）成立；对任意多边形拉伸体（DSL 一等能力 `extrude(sketch=...)`，仓内 `docs/evidence/deep_test/models/p03_sketch_poly.aether` 即有）不成立。
- 影响：合法零件在 `aether_apply_code_patch.health_issues` 与 `aether_audit_geometry_health` 都出现一条 ERROR；agent/用户会被引导去“修”不存在的问题；Gate-S/语料若含此类模型，`audit_issue_count` 基线可能漂移（未跑 Gate-S，见⑤）。
- 现有测试盲区：`wp_s9_honesty.rs:44-51` 的测试文档与 REPORT.md:12-16 把该不变量写成普适结论，回归只覆盖 box（R2/R4.9），没有多边形/斜边极值体。
- 修复方向（择一）：由 `edges()` 选择/基础体判定把检查限定在“bbox 极值的支撑面未被圆角移走”的体；或按每个极值顶点的二面角给出合法内缩上限；或把 bbox 内缩与“体积切除超过该半径的闭式上界”联合判据（WP-S4 的思路）；最低限度降级 WARNING 并修正文案/REPORT 的普适表述。

**P2（中）写范围超出计划 scope**
- `crates/aether-mcp/src/introspection.rs`（+254/−3）、`crates/aether-mcp/src/tools.rs`（+63/−8）不在 `docs/NEXT_ROUND_PLAN_V3.md:117` 的 scope（`crates/aether-mcp/src/honesty.rs`、`crates/aether-assembly/src/dfm.rs`）内；`evaluator.rs`（+39）不在计划行内但本次任务书允许。改动内容本身都在 WP-S9 主题内（审计/DFM/volume 字段），无契约/Gate-S 改动；需 Lead 明确接受，或据此更新计划 scope 口径。

**P3（中）“查不出”仍有一条静默通道**
- `introspection.rs:283-289`：`fillet_bbox_shrink_issue` 在“上一条快照体积对不上本步 `volume_before`”时直接 `return None`；注释写“reported as unverifiable”，但 payload/报告里**没有任何不可核验记录**，等价于该步健康。当前 MCP 求值流里 `fillet` 只消费同 pipeline 当前 handle，正常情况下 handoff 恒成立，因此现产品路径基本不可达；但 `GeometryHealthAuditor::audit_timeline` 是公开 API，手工时间线会静默跳过。
- `introspection.rs:111`：角色数量与 snapshot 数不匹配时静默 `resize(..., PartBody)`（当前两个调用点都传一致长度，实际不可达）。
- 空时间线已正确 `unsupported`（`tools.rs:1554-1561`），工具体排除也显式给出 `tool_body_steps`/`not_audited_as_part`，这两点与 REPORT 声称一致。

**P4（中）REPORT/证据文字失实或不精确**
- `REPORT.md:5` “`task/WP-S4` 无增量”不成立：`task/WP-S4` 有实现提交 `0ce7fa6 feat(invariants)...`（04:18）及后续 docs/merge 提交，只是未合 master（已核对 `git log master --grep=WP-S4` 为空）。§5.1 “S4 未落地、本 WP 不自带求值器层不变量”的主体结论仍成立。
- `REPORT.md:107-110` 行数与实际 diff 不符（evaluator +24 vs 实际 +39；introspection +257 vs +254/−3）。
- `tools.rs:232` 工具描述仍称 “5-class”，实际 6 类（新增 `ERR_FILLET_BBOX_SHRINK`）。
- `REPORT.md:68` 写 `tool_body_steps=[2,3]`，但测试只断言“含 step 3”；分类代码推出 [2,3] 正确，但该具体值未由测试钉住（低风险）。

**P5（低）DFM role 判定的边界**
- `introspection.rs:74-112` 的角色分类基于 AST 的 `tool=`/`base=` 引用（结构判定，非几何启发式，方向正确），但规则包含“最后一条 pipeline 恒为零件”“只被 `tool=` 引用才排除”；被 `base=` 引用的构造中间体（如 `ring_o`）仍按零件审计，而单独存成最后一条 pipeline 的工具体会按零件审计（REPORT §5.4 已披露后者）。`DfmAuditor::audit_snapshot` 保留旧路径，仓内 `aether-app/tests/golden_cad_benchmarks.rs:354`、`fea_lite.rs:826` 仍走旧入口（不经过 MCP 角色），DFM 豁免只在 MCP 层生效——与 REPORT “audit_snapshot 语义未变”一致，但“DFM 假阳性清零”只对 MCP 工具面成立。
- 新 ERROR 码不参与自愈（REPORT §5.3 已披露）；R40 仍以“审计报 ERROR”而非“求值拒绝”，双保险依赖未合并的 WP-S4（REPORT §5.1 已披露）。

## ⑤ 未验证处（明确不猜）

1. **OCCT 后端**：未跑 `--features occt`；REPORT 自报 `not_covered=1`（E46：OCCT 句柄链 `volume_before=0`）在本次审查中同样**未验证**。默认构建的判据与全部套件已验证。
2. **Gate-S**：本 WP 未运行 Gate-S（只交候选用例草稿）；P1 的假阳性对 Gate-S 基线/pass/lie 的影响**未验证**（草稿中的 R40/工具体两例本身不受 P1 影响）。
3. **P1 的语料级影响**：除最小三角形拉伸复现外，未对仓内带圆角的复杂模型（如 `docs/challenge_exam/models/probe_housing_fillet.aether`）跑完评估——解析内核下 >10 min 未完成，已中止；因此“现有语料是否已有合法模型被误报”**未验证**（最小复现已足以证明不变量前提不成立）。
4. **WP-S4 双保险的合成状态**：已确认 master 无 S4 提交、`git merge-tree --write-tree task/WP-S9 task/WP-S4` 文本合并干净（exit 0）；S4 用 `kernel.solid_metrics` 独立取体积，不依赖本 WP 重写的 snapshot 字段，语义耦合预计低；但两分支合并后的门禁与“双保险”实际行为**未验证**（未合并、未提交）。
5. **消费者面**：只验证了 MCP 两个 payload 与既有套件；`volume_before/delta` 的其他下游（成本/3D git diff/前端）未逐一核对，`ERR_FILLET_BBOX_SHRINK` 对 Gate-S/前端展示的影响未验证。
6. 未做 clippy（REPORT 只声称 fmt 通过、未声称 clippy 绿；本次审查同样未跑 clippy）。

## 附：审查中确认的正面项

- R40 判定依据是**独立几何量**：上一步 `bbox_min/max`（来自 B-Rep 顶点 `compute_mass_properties`，`crates/aether-kernel/src/brep.rs:1197-1230`）与实际 `volume` 手递校验（`introspection.rs:286-307`），不读取其它模块旗标；`volume_delta` 只用于文案数值。
- counterbore/pattern 的 dV 在**求值器层**按“被消费实体”实测重写（`evaluator.rs:257-294`），是 S13 旧值（只记最后一次内部布尔）的正确层位；破坏性实验②证明该 hunk 是判据必需，且只改 snapshot 字段、未改几何语义。
- 工具体识别是 AST 结构判定 + payload 显式排除记录，不是静默少报；DFM 对工具体 `unsupported`（带 reason+hint），最终件仍 `supported`。
- 既有测试零删除/零放宽；契约 0 改动；HEAD 未提交其它内容。

---

# 第二轮复审（P1 修复后；2026-12-06）

- 对象更新：tip `82e6b9c`（`4aad691` 修复 + `411d1c6` merge master `20354e0` + 证据 `82e6b9c`）；worktree 干净，HEAD `82e6b9c`；第一轮 REVIEW.md 已随分支提交（`82e6b9c` 内含本文件）。
- 审查方式：读新 diff（`introspection.rs` +661/−13、`tools.rs` +97、测试 589 行 8 个）+ 合并树复跑 + 四次破坏性回滚 + 仓外探针（`G:/newcad/target/tmp/s9probe`，走 shipped `dispatch_mcp_tool`，未进仓）。
- **判定（第二轮）：有条件可信，1 个阻塞项（P1′）。** 第一轮 P1（`ERR_FILLET_BBOX_SHRINK` 对合法多边形拉伸圆角误报）已修复并有回归钉住；R40 改用「请求半径 vs 实测混合半径 + 请求贴合输入面」几何证据，UNKNOWN 显式化落地；但替换后的 `ERR_FILLET_RADIUS_INFEASIBLE` 仍有**可复现的合法几何误报**：面跨度取 face 的 bbox 最小投影，斜置侧面（梯形/菱形拉伸）会被低估，引擎精确成型了请求半径的合法体仍被报 ERROR。修 span 计算并补回归后可签「可信」。

## ①② 判据复跑与破坏性验证（第二轮）

环境同第一轮；每次破坏后 `cargo` 均重新编译（日志有 `Compiling aether-mcp`），恢复后全绿。

| 项 | 命令/改动 | 实测 |
|---|---|---|
| 全量 | `cargo test -j 1 -p aether-mcp -p aether-assembly` | 29 + 37 + 6 + 2 + 8 passed / 0 failed，exit 0（与 REPORT `after_merge_round2_suite.txt` 一致） |
| 判据 1-3 | `health_audit_flags_52pct_shrink` / `counterbore_volume_fields_agree` / `dfm_no_false_positive_on_groove_tool`（`--exact`） | 各 1 passed；R40 −52.17% → `ERR_FILLET_RADIUS_INFEASIBLE`（ERROR，step 1，radius_identity=pass 40.000、contact_span=infeasible）+ `WARN_FILLET_BBOX_SHRINK`（WARNING） |
| 新增 1 | `legit_polygon_extrusion_fillet_not_flagged` | 1 passed；三角拉伸 r2：−3.046%、bbox 内缩 1.9737/1.6056 mm、0 ERROR / 0 ERR_*、`fillet_checks` verified（2.000/span pass） |
| 新增 2 | `fillet_radius_reduction_is_flagged` | 1 passed；R20→7.681 报 `ERR_FILLET_RADIUS_NOT_BUILT`（ERROR），`WARN_FILLET_DEGRADED` 保留，radius_identity=fail |
| 新增 3 | `unverifiable_fillet_is_reported_as_unknown` | 1 passed；context-free `audit_timeline()` 报 `UNKNOWN_FILLET_UNVERIFIED`（severity UNKNOWN），MCP 路径 verified |
| 上游 | `cargo test -j 1 -p aether-app`；`fmt`；`clippy -p aether-mcp -p aether-assembly -p aether-lang --all-targets -- -D warnings` | 全绿 0 failed / fmt exit 0 / clippy exit 0（自跑，与 `aether_app_round2_suite.txt`、`fmt_round2.txt`、`clippy_round2.txt` 一致） |
| 破坏 E1 | `introspection.rs:682` 条件加 `false`（请求贴合检查失效） | `health_audit_flags_52pct_shrink` **FAILED**（`wp_s9_honesty.rs:111`：`got [WARN_FILLET_BBOX_SHRINK]`），exit 101 → 恢复后绿 |
| 破坏 E2 | `introspection.rs:503` 半径同一性条件加 `false` | `fillet_radius_reduction_is_flagged` **FAILED**（`:294`：无 `ERR_FILLET_RADIUS_NOT_BUILT`，只剩 WARN 类 + `ERR_FILLET_RADIUS_INFEASIBLE`），exit 101 → 恢复后绿 |
| 破坏 E3 | `fillet_bbox_warning` 的 code/severity 改回 `ERR_FILLET_BBOX_SHRINK`/`ERROR`（第一轮判据） | `legit_polygon_extrusion_fillet_not_flagged` **FAILED**（`:246`，复现第一轮 P1 原文，bbox 1.9737/1.6056 mm），exit 101 → 恢复后绿 |
| 破坏 E4 | 不可核验分支 `return Some(FilletStepOutcome{..})` → `return None`（不再产出 UNKNOWN） | `unverifiable_fillet_is_reported_as_unknown` **FAILED**（`:337`：`got []`），exit 101 → 恢复后绿 |
| 恢复 | `git checkout -- crates/aether-mcp/src/introspection.rs` + 全量套件 | 29/37/6/2/8 绿、0 failed，exit 0；`git status` 仅本文件（追加） |

## ③ 探针证据（仓外，走 shipped `dispatch_mcp_tool`）

- R40（100×80×50 + `fillet(edges(convex), 40)`）：audit 报 `ERR_FILLET_RADIUS_INFEASIBLE`（radius_identity=pass(40.000)、contact_span=infeasible）+ `WARN_FILLET_BBOX_SHRINK`；与测试一致，几何证据而非 bbox 决定 ERROR。✅
- 三角拉伸 r2 / r8：0 ERROR，`fillet_checks=verified`（2.000/8.000，span pass）；菱形拉伸 r3：verified、0 ERROR。第一轮 P1 已修。✅
- **P1′（阻塞，合法几何误报）**：梯形拉伸（底 1000 / 顶 800 / 高 1000，拉伸 500；4 侧面共 12 条凸边，未超引擎 12 边上限）`fillet(edges(convex), r=51)`：apply supported=true、实测混合半径 **51.000**（无降级 WARN，体积 450,000,000→443,046,181），audit 却报
  `ERR_FILLET_RADIUS_INFEASIBLE: ... face #2 is only 100.000 mm across and carries 4 selected edge(s), so the feature needs 102.000 mm of tangent contact there`。
  该面是斜面侧壁，实际面内尺寸 1005×500 mm，100 mm 只是其 bbox 在 X 向的投影；2r=102 ≤ 500 且 ≤ 1005，贴合可行。对照 r=49：verified、无 ERROR——在 50 mm 处出现不连续误报（引擎对 49/51 都精确成型）。菱形拉伸（对角线 80×40）r=13 同样被报 `face #3 is only 20.000 mm`（斜面 bbox 投影），而该面实际为 44.72×30，2r=26 可行、引擎实测 13.000。❌
- 其它：diamond r20/r25、triangle r10.5/r11 被正确报 `ERR_FILLET_RADIUS_NOT_BUILT` 或 `ERR_FILLET_RADIUS_INFEASIBLE`（含强降级），说明新判据主体有效。

## ④ 问题清单（第二轮，按严重度）

**P1′（阻塞级）`ERR_FILLET_RADIUS_INFEASIBLE` 的「面跨度」是 bbox 投影，不是面内切触跨度**
- 代码：`crates/aether-mcp/src/introspection.rs:656-700`（`fillet_request_fit_violation`）、`:702-712`（`face_min_span` 取面 bbox 最小非退化边长）、`:556-568`（message 断言「face 只有 X mm 宽」）；`:408-414` 的注释与 `REPORT.md:18` 称其为 “geometric proof / 可证明”。
- 复现：上述梯形 r=51（apply 成功、实测 51.000、无降级）→ 误报 ERROR；菱形 r=13 同理。旧的第一轮 P1（bbox ERROR）已修，但这是同一类「合法体被审计判错」的新假阳性，且 reports 的「可证明」表述过强。
- 修复方向：不要用 face bbox 投影；对每条被选边，在面平面内算它与「对面/相邻被选边」的真实距离（平行边取线距，相邻边按二面角几何），或只在可证明的平行边对上启用；同时把三角回归扩展到梯形/菱形拉伸（现有 `legit_polygon_extrusion_fillet_not_flagged` 只覆盖三角，恰好三角的 bbox 投影≈min(面宽) 未暴露问题）。
- 影响：合法梯形/菱形等斜置面拉伸体在 `aether_apply_code_patch.health_issues` 与 `aether_audit_geometry_health` 都会出现 ERROR；Gate-S/语料若含此类模型会响。

**P2′（低）新判据的反向不完备**：非矩形顶/底面用 bbox min 跨度会高估真实最小宽度（分析上可漏报不可行请求）；另 `edges(convex && parallel(+Z))` 等选择器只做半径同一性检查（`radius_verified_span_unchecked` 显式记录）。与 REPORT §5.1 的边界披露方向一致，但不应表述为「可证明」。

**P3′（低）降级半径政策**：引擎显式降级（带 `WARN_FILLET_DEGRADED`）的请求现在同时产生 `ERR_FILLET_RADIUS_NOT_BUILT`（apply payload 从 WARN 升级出 ERROR）。这是本 WP 有意的判据（测试 `fillet_radius_reduction_is_flagged` 钉住），但属「披露过的降级是否仍算错误」的政策选择，Lead 需确认；REPORT 动作 1.2 已写明。

**P4′（低）新 severity `UNKNOWN` 与计数语义**：`issues` 里新增 `severity: "UNKNOWN"`，`issue_count` 把它计入；`WARN_FILLET_BBOX_SHRINK` 会让「多边形拉伸 + 合法圆角」模型 `audit_issue_count` +1（REPORT §4 已提示 Gate-S 基线需复核）。下游按 ERROR/WARNING 过滤的消费者与 Gate-S 基线需要确认。

**P5′（低）测试的条件兼容**：`health_audit_flags_52pct_shrink` 与 `fillet_radius_reduction_is_flagged` 在 `apply` 返回 unsupported 时提前 return（为未来 WP-S4 求值器拒绝做兼容；REPORT §5.3 披露）。本分支 apply 均 supported、主路径已实际执行；但若将来求值器先拒绝，这两条测试不再检查审计层，需 Lead 知晓。

**P6′（未验证，同第一轮）**：OCCT 后端（`new_blend_radii` 对 OCCT 面可能无 provenance/无圆柱标注 → UNKNOWN 或测量不到；REPORT `not_covered=1` 只覆盖 E46，本条未覆盖）；Gate-S 未跑（含新 WARN/UNKNOWN 的基线漂移风险）；S4 合入后双保险行为（`git merge-tree --write-tree task/WP-S9 task/WP-S4` 文本 clean，exit 0，S4 tip 已到 `7401e33`；语义合并未验证）；复杂语料（`probe_housing_fillet.aether` 解析内核 >10 min 未完成，已中止）。

**P7′（流程，已如实披露）**：写范围仍超 `NEXT_ROUND_PLAN_V3.md:117` 的 scope（`introspection.rs`、`tools.rs`；`evaluator.rs` 轻量 hunk 本任务书允许）；`honesty.rs` 实际 0 改动；REPORT §4 已列出并请 Lead 显式接受——本项非技术阻塞。

## ⑤ 第二轮结论

- 第一轮 P1（bbox ERROR 误报合法多边形圆角）已修复：`ERR_FILLET_BBOX_SHRINK` 删除、降为 `WARN_FILLET_BBOX_SHRINK`；三角/菱形合法圆角 0 ERROR；破坏 E3 证明旧判据会红、新回归有效。
- R40 不再靠 bbox：由「实测混合半径 == 请求半径 + 面跨度装不下 2r」判定 `ERR_FILLET_RADIUS_INFEASIBLE`（实测 40.000、face 50 mm、needs 80 mm；破坏 E1 证其必要性）；UNKNOWN 路径（坏请求/坏 hand-off）显式化（破坏 E4 证其必要性）。
- 三条原判据、P1 回归、UNKNOWN 测试、全量套件、app、fmt、clippy 全部绿；第二轮 proven-red（旧判据 4/8 红、恢复 8/8 绿）自洽；REPORT 的 S4/honesty.rs/行数/“5-class” 失实已订正；契约 0 改动、无既有测试删改。
- **阻塞项 1 条（P1′）**：新 `ERR_FILLET_RADIUS_INFEASIBLE` 对斜置面用 bbox 投影当跨度，合法梯形/菱形拉伸圆角被误报 ERROR（引擎实测半径等于请求、无降级）。修 span 计算（面内真实切触距离）并补梯形/菱形回归后，可签「可信」；若 Lead 选择保留启发式，则必须在 REPORT §5 明示「非证明、斜置面可能误报」，并按「有条件可信」接受。
- 本轮红线：只追加本文件；未改代码/测试、未提交；4 次临时改动均已 `git checkout` 恢复；探针在仓外 `G:/newcad/target/tmp/s9probe`。
